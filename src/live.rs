//! Textos vivos: variables como `{hora}` y frases que rotan.
use crate::automatic;
use crate::model::{Form, PhraseField};
use chrono::{DateTime, Local};
use std::collections::BTreeSet;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Sessions,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback,
};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

/// Nombre y explicación, para enseñarlas en la app.
pub const VARIABLES: [(&str, &str); 7] = [
    ("{juego}", "programa que activó el perfil automático"),
    ("{canción}", "lo que suena en Spotify, el navegador…"),
    ("{artista}", "quién lo canta"),
    ("{hora}", "hora actual"),
    ("{fecha}", "día de hoy"),
    ("{cpu}", "uso del procesador"),
    ("{ram}", "uso de la memoria"),
];
const EVERY: Duration = Duration::from_secs(5);
const MAX: usize = 128;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub apps: BTreeSet<String>,
    pub song: String,
    pub artist: String,
    pub cpu: Option<u8>,
    pub ram: Option<u8>,
}

/// Lo que hace falta mirar; el resto ni se consulta.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub apps: bool,
    pub media: bool,
    pub system: bool,
    /// Algo cambia con el tiempo: reglas por hora, frases o `{hora}`.
    pub clock: bool,
}

impl Needs {
    pub fn any(self) -> bool {
        self != Self::default()
    }

    pub fn add_form(&mut self, form: &Form) {
        let texts = [
            &form.name,
            &form.details,
            &form.state,
            &form.large_text,
            &form.small_text,
            &form.phrases,
        ];
        let uses = |names: &[&str]| {
            texts
                .iter()
                .any(|text| names.iter().any(|name| text.contains(name)))
        };
        self.media |= uses(&["{canción}", "{cancion}", "{artista}"]);
        self.system |= uses(&["{cpu}", "{ram}"]);
        self.clock |= uses(&["{hora}", "{fecha}"]) || !form.phrases.trim().is_empty();
    }
}

fn expand(text: &str, facts: &Facts, game: &str, now: DateTime<Local>) -> String {
    if !text.contains('{') {
        return text.to_owned();
    }
    let percent = |value: Option<u8>| value.map_or(String::new(), |value| format!("{value} %"));
    let values = [
        ("{juego}", game.to_owned()),
        ("{canción}", facts.song.clone()),
        ("{cancion}", facts.song.clone()),
        ("{artista}", facts.artist.clone()),
        ("{hora}", now.format("%H:%M").to_string()),
        ("{fecha}", now.format("%d/%m/%Y").to_string()),
        ("{cpu}", percent(facts.cpu)),
        ("{ram}", percent(facts.ram)),
    ];
    // Un solo recorrido: el título de una canción nunca se interpreta como variable.
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        if let Some((name, value)) = values.iter().find(|(name, _)| rest.starts_with(name)) {
            out.push_str(value);
            rest = &rest[name.len()..];
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    fit(out.trim())
}

/// Ajusta el texto a los límites de Discord, que cuenta en unidades UTF-16.
fn fit(text: &str) -> String {
    let length = text.encode_utf16().count();
    if length < 2 {
        return String::new();
    }
    if length <= MAX {
        return text.to_owned();
    }
    let mut used = 1;
    let mut out: String = text
        .chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= MAX
        })
        .collect();
    out.push('…');
    out
}

pub fn phrases(form: &Form) -> Vec<&str> {
    form.phrases
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

/// Formulario listo para enviar, con las variables y la frase que toca.
pub fn resolve(
    form: &Form,
    facts: &Facts,
    game: &str,
    elapsed: Duration,
    now: DateTime<Local>,
) -> Form {
    let mut out = form.clone();
    let list = phrases(form);
    if !list.is_empty() {
        let turn = elapsed.as_secs() / form.phrases_every.seconds();
        let phrase = list[turn as usize % list.len()].to_owned();
        match form.phrases_in {
            PhraseField::Details => out.details = phrase,
            PhraseField::State => out.state = phrase,
        }
        out.phrases.clear();
    }
    for text in [
        &mut out.name,
        &mut out.details,
        &mut out.state,
        &mut out.large_text,
        &mut out.small_text,
    ] {
        *text = expand(text, facts, game, now);
    }
    out
}

// ---------- Lectura en segundo plano ----------

pub struct Sampler {
    facts: Arc<Mutex<(u64, Facts)>>,
    needs: Sender<Needs>,
    current: Needs,
}

impl Sampler {
    /// `changed` se llama después de cada lectura.
    pub fn start(changed: impl Fn() + Send + 'static) -> Self {
        let facts = Arc::new(Mutex::new((0, Facts::default())));
        let (sender, receiver) = channel::<Needs>();
        let shared = facts.clone();
        std::thread::spawn(move || {
            let mut needs = Needs::default();
            let mut cpu = CpuMeter::default();
            loop {
                // Si no hay nada que mirar, el hilo duerme.
                let message = if needs.any() {
                    receiver.recv_timeout(EVERY)
                } else {
                    receiver.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                match message {
                    Ok(next) => needs = next,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let mut new = Facts::default();
                if needs.apps {
                    new.apps = automatic::running();
                }
                if needs.media {
                    (new.song, new.artist) = playing().unwrap_or_default();
                }
                if needs.system {
                    // La primera medida necesita dos lecturas.
                    new.cpu = cpu.read().or_else(|| {
                        std::thread::sleep(Duration::from_millis(300));
                        cpu.read()
                    });
                    new.ram = ram();
                }
                let mut slot = shared.lock().unwrap_or_else(PoisonError::into_inner);
                *slot = (slot.0 + 1, new);
                drop(slot);
                changed();
            }
        });
        Self {
            facts,
            needs: sender,
            current: Needs::default(),
        }
    }

    pub fn set_needs(&mut self, needs: Needs) {
        if self.current != needs {
            self.current = needs;
            let _ = self.needs.send(needs);
        }
    }

    /// Número de lectura y lo leído.
    pub fn facts(&self) -> (u64, Facts) {
        self.facts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Título y artista de lo que suena ahora, según los controles multimedia de Windows.
fn playing() -> windows::core::Result<(String, String)> {
    let session = Sessions::RequestAsync()?.join()?.GetCurrentSession()?;
    if session.GetPlaybackInfo()?.PlaybackStatus()? != Playback::Playing {
        return Ok(Default::default());
    }
    let media = session.TryGetMediaPropertiesAsync()?.join()?;
    Ok((
        media.Title()?.to_string_lossy(),
        media.Artist()?.to_string_lossy(),
    ))
}

#[derive(Default)]
struct CpuMeter {
    last: Option<(u64, u64)>,
}

impl CpuMeter {
    /// Uso desde la lectura anterior.
    fn read(&mut self) -> Option<u8> {
        let (mut idle, mut kernel, mut user) = Default::default();
        // SAFETY: las tres estructuras viven durante la llamada.
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        let ticks =
            |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
        // El tiempo del núcleo ya incluye el de inactividad.
        let (idle, total) = (ticks(idle), ticks(kernel) + ticks(user));
        let (last_idle, last_total) = self.last.replace((idle, total))?;
        let spent = total.saturating_sub(last_total);
        (spent > 0).then(|| (100 - (idle.saturating_sub(last_idle) * 100 / spent).min(100)) as u8)
    }
}

fn ram() -> Option<u8> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: la estructura lleva su tamaño y vive durante la llamada.
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    Some(status.dwMemoryLoad.min(100) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Every;
    use chrono::TimeZone;

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 23, 18, 5, 0).unwrap()
    }

    fn facts() -> Facts {
        Facts {
            song: "{hora} †".into(),
            artist: "Ana".into(),
            cpu: Some(7),
            ..Facts::default()
        }
    }

    fn text(text: &str) -> String {
        expand(text, &facts(), "MW4", now())
    }

    #[test]
    fn replaces_variables_once() {
        assert_eq!(
            text("{juego} · {hora} · {fecha}"),
            "MW4 · 18:05 · 23/12/2026"
        );
        assert_eq!(
            text("{canción} / {cancion} de {artista}"),
            "{hora} † / {hora} † de Ana"
        );
        assert_eq!(text("CPU {cpu}, RAM {ram}"), "CPU 7 %, RAM");
        assert_eq!(text("{otra} {"), "{otra} {");
        assert_eq!(text("{ram}"), "");
    }

    #[test]
    fn result_fits_in_discord() {
        let facts = Facts {
            song: "😀".repeat(200),
            ..Facts::default()
        };
        let out = expand("{canción}", &facts, "", now());
        assert!(out.encode_utf16().count() <= MAX && out.ends_with('…'));
    }

    #[test]
    fn phrases_take_turns() {
        let form = Form {
            details: "fijo".into(),
            state: "normal".into(),
            phrases: "uno\n\n dos {juego}\ntres".into(),
            phrases_in: PhraseField::State,
            phrases_every: Every::Seconds15,
            ..Form::default()
        };
        let state =
            |seconds| resolve(&form, &facts(), "MW4", Duration::from_secs(seconds), now()).state;
        assert_eq!(
            [state(0), state(14), state(15), state(30), state(45)],
            ["uno", "uno", "dos MW4", "tres", "uno"]
        );
        assert_eq!(
            resolve(&form, &facts(), "", Duration::ZERO, now()).details,
            "fijo"
        );
    }

    #[test]
    fn only_looks_at_what_is_used() {
        let mut needs = Needs::default();
        needs.add_form(&Form {
            details: "Hola".into(),
            ..Form::default()
        });
        assert!(!needs.any());
        needs.add_form(&Form {
            state: "{canción}".into(),
            ..Form::default()
        });
        assert_eq!(
            needs,
            Needs {
                media: true,
                ..Needs::default()
            }
        );
    }

    #[test]
    fn reads_the_computer() {
        let mut meter = CpuMeter::default();
        assert_eq!(meter.read(), None);
        std::thread::sleep(Duration::from_millis(200));
        assert!(meter.read().is_some_and(|cpu| cpu <= 100));
        assert!(ram().is_some_and(|ram| ram > 0));
    }
}
