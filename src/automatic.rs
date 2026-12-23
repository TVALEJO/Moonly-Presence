//! Reglas que cambian de perfil según los programas abiertos o la hora.
//! Solo se leen los nombres de los procesos; nunca se abren ni se tocan.
use chrono::NaiveTime;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::BOOL;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Trigger {
    /// Mientras el programa está abierto. `name` es lo que muestra `{juego}`.
    App {
        exe: String,
        #[serde(default)]
        name: String,
    },
    /// Entre dos horas; puede pasar de medianoche.
    Hours { from: String, to: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub profile: String,
    pub when: Trigger,
}

fn normal_exe(exe: &str) -> String {
    let exe = exe.trim().to_lowercase();
    if exe.is_empty() || exe.ends_with(".exe") {
        exe
    } else {
        exe + ".exe"
    }
}

pub fn parse_time(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text.trim(), "%H:%M").ok()
}

impl Rule {
    pub fn matches(&self, apps: &BTreeSet<String>, now: NaiveTime) -> bool {
        match &self.when {
            Trigger::App { exe, .. } => apps.contains(&normal_exe(exe)),
            Trigger::Hours { from, to } => match (parse_time(from), parse_time(to)) {
                (Some(from), Some(to)) if from <= to => from <= now && now < to,
                (Some(from), Some(to)) => now >= from || now < to,
                _ => false,
            },
        }
    }

    pub fn error(&self) -> Option<&'static str> {
        match &self.when {
            Trigger::App { exe, .. } if exe.trim().is_empty() => Some("Elige un programa."),
            Trigger::Hours { from, to } => match (parse_time(from), parse_time(to)) {
                (Some(from), Some(to)) if from == to => Some("Las dos horas son iguales."),
                (Some(_), Some(_)) => None,
                _ => Some("Escribe las horas así: 18:30"),
            },
            Trigger::App { .. } => None,
        }
    }

    /// Texto para `{juego}`.
    pub fn game(&self) -> &str {
        match &self.when {
            Trigger::App { exe, name } if name.trim().is_empty() => {
                exe.trim().trim_end_matches(".exe").trim_end_matches(".EXE")
            }
            Trigger::App { name, .. } => name.trim(),
            Trigger::Hours { .. } => "",
        }
    }
}

/// Manda la primera regla de la lista que se cumple.
pub fn active<'a>(
    rules: impl IntoIterator<Item = &'a Rule>,
    apps: &BTreeSet<String>,
    now: NaiveTime,
) -> Option<&'a Rule> {
    rules.into_iter().find(|rule| rule.matches(apps, now))
}

fn processes() -> HashMap<u32, String> {
    let mut found = HashMap::new();
    // SAFETY: la estructura lleva su tamaño y la instantánea se cierra al terminar.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            found.insert(
                entry.th32ProcessID,
                String::from_utf16_lossy(&entry.szExeFile[..end]),
            );
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    found
}

/// Nombres, en minúsculas, de todos los programas en marcha.
pub fn running() -> BTreeSet<String> {
    processes()
        .into_values()
        .map(|name| name.to_lowercase())
        .collect()
}

/// Programas con ventana, para elegirlos de una lista.
pub fn with_window() -> Vec<String> {
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` apunta al conjunto creado abajo, vivo durante toda la enumeración.
        unsafe {
            if IsWindowVisible(window).as_bool() && GetWindowTextLengthW(window) > 0 {
                let mut id = 0;
                GetWindowThreadProcessId(window, Some(&mut id));
                (*(data.0 as *mut BTreeSet<u32>)).insert(id);
            }
        }
        true.into()
    }
    let mut ids = BTreeSet::<u32>::new();
    // SAFETY: la función solo usa el puntero mientras dura esta llamada.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut ids as isize)) };
    let mut names = processes();
    // Ni la propia app ni las ventanas internas de Windows sirven para una regla.
    let me = std::env::current_exe().unwrap_or_default();
    let me = me
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    names.retain(|_, name| {
        let name = name.to_lowercase();
        name != me
            && ![
                "explorer.exe",
                "applicationframehost.exe",
                "textinputhost.exe",
            ]
            .contains(&name.as_str())
    });
    let mut list: Vec<_> = ids.iter().filter_map(|id| names.get(id).cloned()).collect();
    list.sort_by_key(|name| name.to_lowercase());
    list.dedup();
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> NaiveTime {
        parse_time(text).unwrap()
    }

    fn app(exe: &str, profile: &str) -> Rule {
        Rule {
            profile: profile.into(),
            when: Trigger::App {
                exe: exe.into(),
                name: String::new(),
            },
        }
    }

    fn hours(from: &str, to: &str) -> Rule {
        Rule {
            profile: "Noche".into(),
            when: Trigger::Hours {
                from: from.into(),
                to: to.into(),
            },
        }
    }

    #[test]
    fn first_matching_rule_wins() {
        let rules = [
            app("COD", "MW4"),
            app("obs64.exe", "Directo"),
            hours("22:00", "06:00"),
        ];
        let apps = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
        let pick = |names, time| active(&rules, &apps(names), at(time)).map(|r| r.profile.as_str());
        assert_eq!(pick(&["obs64.exe", "cod.exe"], "12:00"), Some("MW4"));
        assert_eq!(pick(&["obs64.exe"], "23:00"), Some("Directo"));
        assert_eq!(pick(&[], "23:00"), Some("Noche"));
        assert_eq!(pick(&[], "05:59"), Some("Noche"));
        assert_eq!(pick(&["code.exe"], "06:00"), None);
    }

    #[test]
    fn explains_wrong_rules() {
        assert!(app(" ", "A").error().is_some());
        assert!(hours("25:00", "3").error().is_some());
        assert!(hours("10:00", "10:00").error().is_some());
        assert!(hours("9:30", "10:00").error().is_none());
    }

    #[test]
    fn sees_this_process() {
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_string_lossy().to_lowercase();
        // Windows puede recortar los nombres muy largos.
        assert!(
            running()
                .iter()
                .any(|name| me.starts_with(name.trim_end_matches(".exe")))
        );
    }
}
