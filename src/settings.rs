//! Ajustes de la app, guardados junto a los perfiles en ajustes.json.
use crate::automatic::Rule;
use crate::model::{Form, Kind};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{fs, io};

const FILE: &str = "ajustes.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Cerrar la ventana la oculta en la bandeja en vez de salir.
    pub close_to_tray: bool,
    pub connect_on_open: bool,
    /// Instalar las versiones nuevas sin preguntar mientras está en la bandeja.
    pub auto_update: bool,
    pub top_priority: bool,
    /// Cambiar de perfil según las reglas; manda la primera que se cumple.
    pub automatic: bool,
    pub rules: Vec<Rule>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            connect_on_open: false,
            auto_update: true,
            top_priority: true,
            automatic: true,
            rules: Vec::new(),
        }
    }
}

impl Settings {
    pub fn load(folder: &Path) -> Self {
        fs::read_to_string(folder.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        let temp = folder.join("ajustes.json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temp, folder.join(FILE))
    }

    pub fn active_rules(&self) -> &[Rule] {
        if self.automatic { &self.rules } else { &[] }
    }

    /// Tipo que se envía a Discord. Al elegir qué actividad enseña, Discord compara primero el
    /// tipo: Compitiendo > En directo > Jugando > Escuchando y Viendo. Los juegos son «Jugando»,
    /// así que Compitiendo queda siempre por encima. Entre dos «Jugando» gana la más reciente,
    /// y por eso un juego puede quitarla una y otra vez.
    pub fn kind(&self, form: &Form) -> Kind {
        if self.top_priority {
            Kind::Competing
        } else {
            form.kind
        }
    }

    pub fn outgoing(&self, form: &Form) -> Form {
        Form {
            kind: self.kind(form),
            ..form.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_values_use_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"closeToTray":false}"#).unwrap();
        assert_eq!(
            settings,
            Settings {
                close_to_tray: false,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn top_priority_only_changes_the_kind() {
        let form = Form {
            name: "Hola".into(),
            ..Form::default()
        };
        let mut settings = Settings::default();
        assert_eq!(
            settings.outgoing(&form),
            Form {
                kind: Kind::Competing,
                ..form.clone()
            }
        );
        settings.top_priority = false;
        assert_eq!(settings.outgoing(&form), form);
    }
}
