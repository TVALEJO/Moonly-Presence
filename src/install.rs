//! El mismo ejecutable se instala, se reemplaza al actualizarse y se desinstala.
use crate::instance::{self, Guard, Signal};
use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};
use std::time::Duration;
use std::{env, fs, io};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, IPersistFile,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_YESNO, MESSAGEBOX_STYLE,
    MessageBoxW,
};
use windows::core::{GUID, HSTRING, Interface};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

pub const NAME: &str = "Moonly Presence";
pub const VERSION: &str = match option_env!("MOONLY_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};
/// Arranca en la bandeja y conecta.
pub const HIDDEN: &str = "--hidden";
/// Arranca en la bandeja sin conectar.
pub const TRAY: &str = "--tray";
/// Arranca con la ventana abierta y conecta.
pub const CONNECT: &str = "--connect";
/// Viene de una actualización: espera a que se cierre la versión anterior.
pub const UPDATED: &str = "--updated";
pub const UNINSTALL: &str = "--uninstall";
pub const QUIET: &str = "--quiet";

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL_ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const KEY: &str = "MoonlyPresence";
const OLD_RUN: &str = "Nexo Presence";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn folder() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("Programs")
        .join(NAME)
}

fn target() -> PathBuf {
    folder().join(format!("{NAME}.exe"))
}

fn previous() -> PathBuf {
    folder().join(format!("{NAME}.old.exe"))
}

pub fn is_installed() -> bool {
    let same = |a: &Path, b: &Path| Some(fs::canonicalize(a).ok()? == fs::canonicalize(b).ok()?);
    env::current_exe()
        .ok()
        .and_then(|exe| same(&exe, &target()))
        .unwrap_or(false)
}

fn message(text: &str, style: MESSAGEBOX_STYLE) -> bool {
    // SAFETY: las cadenas viven durante la llamada.
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(NAME), style) == IDYES }
}

// ---------- Instalación ----------

/// Instala este ejecutable para el usuario actual y abre la app.
pub fn install(quiet: bool) -> ! {
    match try_install() {
        Ok(()) => {
            let opened = Command::new(target()).spawn();
            exit(i32::from(opened.is_err()))
        }
        Err(error) => {
            if !quiet {
                message(
                    &format!("No se pudo instalar {NAME}.\n\n{error}"),
                    MB_ICONERROR,
                );
            }
            exit(1)
        }
    }
}

fn stop_running() -> io::Result<Guard> {
    instance::send(Signal::Quit);
    Guard::acquire(Duration::from_secs(10)).ok_or_else(|| {
        io::Error::other("Cierra la app desde el icono de la bandeja y vuelve a intentarlo.")
    })
}

fn try_install() -> io::Result<()> {
    let _guard = stop_running()?;
    let first_time = !target().exists();
    let auto_start = auto_start() || run_value(OLD_RUN).is_some();

    fs::create_dir_all(folder())?;
    let staged = folder().join("nuevo.exe");
    fs::copy(env::current_exe()?, &staged)?;
    swap(&staged)?;

    remove_electron_version();
    register()?;
    set_auto_start(auto_start)?;
    create_shortcut(&FOLDERID_Programs)?;
    if first_time {
        create_shortcut(&FOLDERID_Desktop)?;
    }
    Ok(())
}

/// Windows permite renombrar un ejecutable en uso, pero no sobrescribirlo.
fn swap(new: &Path) -> io::Result<()> {
    let _ = fs::remove_file(previous());
    let replaced = target().exists();
    if replaced {
        fs::rename(target(), previous())?;
    }
    fs::rename(new, target()).inspect_err(|_| {
        if replaced {
            let _ = fs::rename(previous(), target());
        }
    })
}

/// Sustituye la app instalada y abre la versión nueva, que espera a que esta termine.
pub fn apply_update(new: &Path, args: &[&str]) -> io::Result<()> {
    let staged = folder().join("nuevo.exe");
    fs::copy(new, &staged)?;
    swap(&staged)?;
    let opened = Command::new(target()).arg(UPDATED).args(args).spawn();
    if let Err(error) = opened {
        fs::remove_file(target())?;
        fs::rename(previous(), target())?;
        return Err(error);
    }
    Ok(())
}

/// Tareas de la primera ejecución tras actualizar.
pub fn finish_update() {
    let _ = register();
    let _ = fs::remove_dir_all(crate::updater::downloads());
}

/// Borra el ejecutable anterior. Puede seguir en uso unos instantes mientras se cierra.
pub fn clean_previous() {
    std::thread::spawn(|| {
        for _ in 0..20 {
            if !previous().exists() || fs::remove_file(previous()).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

fn register() -> io::Result<()> {
    let exe = target().display().to_string();
    let (key, _) =
        RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"{UNINSTALL_ROOT}\{KEY}"))?;
    key.set_value("DisplayName", &NAME)?;
    key.set_value("DisplayVersion", &VERSION)?;
    key.set_value("DisplayIcon", &exe)?;
    key.set_value("Publisher", &"TVALEJO")?;
    key.set_value("InstallLocation", &folder().display().to_string())?;
    key.set_value("UninstallString", &format!("\"{exe}\" {UNINSTALL}"))?;
    key.set_value(
        "QuietUninstallString",
        &format!("\"{exe}\" {UNINSTALL} {QUIET}"),
    )?;
    key.set_value(
        "EstimatedSize",
        &((fs::metadata(target())?.len() / 1024) as u32),
    )?;
    key.set_value("NoModify", &1u32)?;
    key.set_value("NoRepair", &1u32)
}

// ---------- Versión anterior, hecha con Electron ----------

/// Carpeta y desinstalador de la versión con Electron, si está instalada.
fn electron_version() -> Option<(PathBuf, PathBuf)> {
    let root = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(UNINSTALL_ROOT)
        .ok()?;
    root.enum_keys()
        .flatten()
        .filter(|key| key != KEY)
        .find_map(|key| {
            let command: String = root
                .open_subkey(key)
                .ok()?
                .get_value("UninstallString")
                .ok()?;
            let exe = PathBuf::from(command.strip_prefix('"')?.split('"').next()?);
            let folder = exe.parent()?.to_path_buf();
            let ours = ["nexo-presence", "moonly-presence"]
                .iter()
                .any(|name| folder.file_name() == Some(OsStr::new(name)));
            // Solo la de esta misma carpeta de programas.
            let sibling = folder.parent() == self::folder().parent();
            (ours && sibling && exe.is_file()).then_some((folder, exe))
        })
}

/// Los perfiles no se tocan: su desinstalador los conserva.
fn remove_electron_version() {
    let Some((folder, uninstaller)) = electron_version() else {
        return;
    };
    // `_?=` hace que el desinstalador NSIS no se relance en segundo plano, y así se puede esperar.
    let done = Command::new(&uninstaller)
        .raw_arg(format!("/currentuser /S _?={}", folder.display()))
        .status();
    if done.is_ok_and(|status| status.success()) {
        let _ = fs::remove_file(uninstaller);
        // Solo borra la carpeta si quedó vacía.
        let _ = fs::remove_dir(folder);
    }
}

// ---------- Accesos directos ----------

fn known_folder(id: &GUID) -> windows::core::Result<PathBuf> {
    // SAFETY: Windows reserva la cadena y aquí se libera después de copiarla.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as *const _));
        Ok(PathBuf::from(text?))
    }
}

fn shortcut(id: &GUID) -> windows::core::Result<PathBuf> {
    Ok(known_folder(id)?.join(format!("{NAME}.lnk")))
}

fn create_shortcut(place: &GUID) -> io::Result<()> {
    let create = || -> windows::core::Result<()> {
        let file = shortcut(place)?;
        // SAFETY: llamadas COM normales con cadenas que viven durante cada llamada.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(target().as_path()))?;
            link.SetWorkingDirectory(&HSTRING::from(folder().as_path()))?;
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(file.as_path()), true)
        }
    };
    create().map_err(io::Error::other)
}

// ---------- Inicio con Windows ----------

fn run_value(name: &str) -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .ok()?
        .get_value(name)
        .ok()
}

pub fn auto_start() -> bool {
    run_value(NAME).is_some()
}

pub fn set_auto_start(enabled: bool) -> io::Result<()> {
    let run =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_READ | KEY_WRITE)?;
    let _ = run.delete_value(OLD_RUN);
    if enabled {
        run.set_value(NAME, &format!("\"{}\" {HIDDEN}", target().display()))
    } else {
        run.delete_value(NAME).or_else(|error| match error.kind() {
            io::ErrorKind::NotFound => Ok(()),
            _ => Err(error),
        })
    }
}

// ---------- Desinstalación ----------

pub fn uninstall(quiet: bool) -> ! {
    let question =
        format!("¿Desinstalar {NAME}?\n\nTus perfiles se conservan por si la vuelves a instalar.");
    if !quiet && !message(&question, MB_YESNO | MB_ICONQUESTION) {
        exit(0);
    }
    match try_uninstall() {
        Ok(()) => {
            if !quiet {
                message(&format!("{NAME} se ha desinstalado."), MB_ICONINFORMATION);
            }
            exit(0)
        }
        Err(error) => {
            if !quiet {
                message(
                    &format!("No se pudo desinstalar {NAME}.\n\n{error}"),
                    MB_ICONERROR,
                );
            }
            exit(1)
        }
    }
}

fn try_uninstall() -> io::Result<()> {
    let _guard = stop_running()?;
    set_auto_start(false)?;
    for place in [&FOLDERID_Programs, &FOLDERID_Desktop] {
        if let Ok(file) = shortcut(place) {
            let _ = fs::remove_file(file);
        }
    }
    // Este ejecutable está en uso: se aparta a la carpeta temporal y se borra al terminar.
    let leftover = env::temp_dir().join(format!("moonly-presence-{}.exe", std::process::id()));
    fs::rename(target(), &leftover)?;
    let _ = fs::remove_file(previous());
    let _ = fs::remove_dir(folder());
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(format!(r"{UNINSTALL_ROOT}\{KEY}"));
    let _ = Command::new("cmd")
        .raw_arg(format!(
            "/d /c \"ping -n 4 127.0.0.1 >nul & del /f \"{}\"\"",
            leftover.display()
        ))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    Ok(())
}
