//! Perfiles guardados en %APPDATA%\Moonly Presence\perfiles.json.
use crate::model::Profiles;
use std::path::{Path, PathBuf};
use std::{fs, io};

const FILE: &str = "perfiles.json";
/// Nombre con el que se publicó la primera versión.
const OLD_NAME: &str = "Nexo Presence";

/// `MOONLY_DATA` permite usar otra carpeta en las pruebas.
pub fn folder() -> PathBuf {
    std::env::var_os("MOONLY_DATA").map_or_else(
        || PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Moonly Presence"),
        PathBuf::from,
    )
}

/// Lee los perfiles; la primera vez importa los de la versión antigua.
pub fn load(folder: &Path) -> Profiles {
    let file = folder.join(FILE);
    let old = folder.with_file_name(OLD_NAME).join(FILE);
    let source = if file.exists() { &file } else { &old };
    let Ok(text) = fs::read_to_string(source) else {
        return Profiles::default();
    };
    match serde_json::from_str::<Profiles>(&text) {
        Ok(data) => data.repaired(),
        Err(_) => {
            // Un archivo dañado se aparta en vez de sobrescribirlo.
            if source == &file {
                let _ = fs::rename(
                    &file,
                    folder.join(format!("perfiles.{}.bak", crate::activity::now_ms())),
                );
            }
            Profiles::default()
        }
    }
}

/// Escribe en un temporal y lo renombra, para no dejar nunca el archivo a medias.
pub fn save(folder: &Path, data: &Profiles) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let temp = folder.join("perfiles.json.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(data)?)?;
    fs::rename(temp, folder.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("moonly-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("Moonly Presence")).unwrap();
        path
    }

    #[test]
    fn saves_and_loads() {
        let base = temp("guardar");
        let folder = base.join("Moonly Presence");
        let mut data = Profiles::default();
        data.create("Juegos †", Default::default());
        save(&folder, &data).unwrap();
        assert_eq!(load(&folder), data);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn imports_old_profiles_once() {
        let base = temp("importar");
        let folder = base.join("Moonly Presence");
        fs::create_dir(base.join(OLD_NAME)).unwrap();
        fs::write(
            base.join(OLD_NAME).join(FILE),
            r#"{"current":"Viejo","profiles":{"Viejo":{"name":"Hola"}}}"#,
        )
        .unwrap();
        assert_eq!(load(&folder).form().name, "Hola");
        save(&folder, &Profiles::default()).unwrap();
        assert_eq!(load(&folder).current, "Principal");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn keeps_a_copy_of_damaged_files() {
        let base = temp("roto");
        let folder = base.join("Moonly Presence");
        fs::write(folder.join(FILE), "{").unwrap();
        assert_eq!(load(&folder), Profiles::default());
        let names: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|f| f.unwrap().file_name())
            .collect();
        assert!(names.len() == 1 && names[0].to_string_lossy().ends_with(".bak"));
        fs::remove_dir_all(base).unwrap();
    }
}
