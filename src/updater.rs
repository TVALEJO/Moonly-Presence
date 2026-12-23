//! Busca versiones nuevas en GitHub, las descarga y comprueba su huella SHA-256.
use crate::{install, store};
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Se puede cambiar solo al compilar, para probar actualizaciones sin publicarlas.
const SOURCE: &str = match option_env!("MOONLY_UPDATES") {
    Some(url) => url,
    None => "https://api.github.com/repos/TVALEJO/Moonly-Presence/releases/latest",
};
pub const ASSET: &str = "Moonly-Presence-Instalador.exe";
const EVERY: Duration = Duration::from_secs(4 * 60 * 60);
const RETRY: Duration = Duration::from_secs(10 * 60);
const MAX_SIZE: u64 = 200 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Update {
    #[default]
    None,
    Downloading(Version),
    Ready {
        version: Version,
        file: PathBuf,
    },
}

#[derive(Debug, PartialEq, Eq)]
struct Release {
    version: Version,
    url: String,
    sha256: String,
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Extrae el instalador si la versión publicada es más nueva que `current`.
fn newer(release: &Value, current: &Version) -> Option<Release> {
    let version = Version::parse(release["tag_name"].as_str()?.trim_start_matches('v')).ok()?;
    if version <= *current {
        return None;
    }
    let asset = release["assets"]
        .as_array()?
        .iter()
        .find(|asset| asset["name"] == ASSET)?;
    Some(Release {
        version,
        url: asset["browser_download_url"].as_str()?.to_owned(),
        // Sin huella no hay forma de verificar la descarga, así que no se instala.
        sha256: asset["digest"]
            .as_str()?
            .strip_prefix("sha256:")?
            .to_ascii_lowercase(),
    })
}

pub fn agent(https_only: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(https_only)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(15 * 60)))
        .user_agent("Moonly-Presence")
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                // La lista propia de ureq no reconoce la cadena de sitios como los de Vercel.
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let mut file = File::open(path)?;
    let mut chunk = [0; 64 * 1024];
    loop {
        match file.read(&mut chunk)? {
            0 => {
                return Ok(hasher
                    .finalize()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect());
            }
            read => hasher.update(&chunk[..read]),
        }
    }
}

fn download(agent: &ureq::Agent, release: &Release, folder: &Path) -> Result<PathBuf> {
    let file = folder.join(format!("Moonly-Presence-{}.exe", release.version));
    if hash_file(&file).is_ok_and(|hash| hash == release.sha256) {
        return Ok(file);
    }
    // Descargas anteriores que ya no hacen falta.
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder)?;
    let partial = file.with_extension("part");
    let mut response = agent.get(&release.url).call()?;
    let mut out = File::create(&partial)?;
    io::copy(
        &mut response.body_mut().with_config().limit(MAX_SIZE).reader(),
        &mut out,
    )?;
    out.flush()?;
    drop(out);
    if hash_file(&partial)? != release.sha256 {
        fs::remove_file(&partial)?;
        return Err("la huella de la descarga no coincide".into());
    }
    fs::rename(partial, &file)?;
    Ok(file)
}

pub fn downloads() -> PathBuf {
    store::folder().join("Actualizaciones")
}

pub struct Updater {
    state: Arc<Mutex<Update>>,
}

impl Updater {
    /// Un updater que no hace nada, para copias sin instalar.
    pub fn disabled() -> Self {
        Self {
            state: Arc::default(),
        }
    }

    pub fn start(changed: impl Fn() + Send + 'static) -> Self {
        let updater = Self::disabled();
        let state = updater.state.clone();
        std::thread::spawn(move || {
            let set = |update| {
                *state.lock().unwrap_or_else(PoisonError::into_inner) = update;
                changed();
            };
            let agent = agent(SOURCE.starts_with("https://"));
            loop {
                let wait = match check(&agent, &set) {
                    // Con una versión lista no hay nada más que buscar hasta reiniciar.
                    Ok(true) => return,
                    Ok(false) => EVERY,
                    Err(_) => {
                        set(Update::None);
                        RETRY
                    }
                };
                std::thread::sleep(wait);
            }
        });
        updater
    }

    pub fn state(&self) -> Update {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn check(agent: &ureq::Agent, set: &impl Fn(Update)) -> Result<bool> {
    let text = agent.get(SOURCE).call()?.body_mut().read_to_string()?;
    let Some(release) = newer(
        &serde_json::from_str(&text)?,
        &Version::parse(install::VERSION)?,
    ) else {
        return Ok(false);
    };
    set(Update::Downloading(release.version.clone()));
    let file = download(agent, &release, &downloads())?;
    set(Update::Ready {
        version: release.version,
        file,
    });
    Ok(true)
}

/// Evita un bucle de reinicios si una versión no llega a aplicarse: solo se instala
/// sola una vez; después hace falta pulsar el botón.
pub fn first_attempt(version: &Version) -> bool {
    let file = store::folder().join("ultima-actualizacion.txt");
    let version = version.to_string();
    if fs::read_to_string(&file).is_ok_and(|last| last == version) {
        return false;
    }
    fs::write(file, version).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, name: &str, digest: Value) -> Value {
        json!({ "tag_name": tag, "assets": [{ "name": name, "digest": digest, "browser_download_url": "https://x/y" }] })
    }

    #[test]
    fn only_offers_newer_verifiable_versions() {
        let current = Version::new(0, 9, 0);
        let digest = json!("sha256:AB");
        let found = newer(&release("v0.10.0", ASSET, digest.clone()), &current).unwrap();
        assert_eq!(
            (found.version, found.sha256.as_str()),
            (Version::new(0, 10, 0), "ab")
        );
        assert!(newer(&release("v0.9.0", ASSET, digest.clone()), &current).is_none());
        assert!(newer(&release("v0.8.9", ASSET, digest.clone()), &current).is_none());
        assert!(newer(&release("v1.0.0", "otro.exe", digest.clone()), &current).is_none());
        assert!(newer(&release("v1.0.0", ASSET, Value::Null), &current).is_none());
        assert!(newer(&release("prueba", ASSET, digest), &current).is_none());
    }

    #[test]
    fn hashes_files() {
        let file = std::env::temp_dir().join(format!("moonly-huella-{}", std::process::id()));
        fs::write(&file, "abc").unwrap();
        assert_eq!(
            hash_file(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        fs::remove_file(file).unwrap();
    }
}
