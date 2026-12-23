//! Datos que rellena la persona. El JSON es el mismo que usaban las versiones anteriores.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Playing,
    Listening,
    Watching,
    Competing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Display {
    #[default]
    Name,
    Details,
    State,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimeMode {
    #[default]
    Connection,
    Update,
    App,
    Clock,
    Custom,
    None,
}

/// Campo que ocupan las frases que rotan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhraseField {
    #[default]
    Details,
    State,
}

/// Discord limita los cambios: 15 segundos es lo mínimo seguro.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Every {
    Seconds15,
    #[default]
    Seconds30,
    Minute1,
    Minutes5,
}

impl Every {
    pub fn seconds(self) -> u64 {
        match self {
            Self::Seconds15 => 15,
            Self::Seconds30 => 30,
            Self::Minute1 => 60,
            Self::Minutes5 => 300,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Form {
    pub client_id: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub display: Display,
    pub name: String,
    pub details: String,
    pub details_url: String,
    pub state: String,
    pub state_url: String,
    pub party_size: String,
    pub party_max: String,
    /// Una frase por línea; vacío si no se usan.
    pub phrases: String,
    pub phrases_in: PhraseField,
    pub phrases_every: Every,
    pub time_mode: TimeMode,
    pub time_start: String,
    pub time_end: String,
    pub large_image: String,
    pub large_text: String,
    pub large_url: String,
    pub small_image: String,
    pub small_text: String,
    pub small_url: String,
    #[serde(rename = "button1Label")]
    pub button1_label: String,
    #[serde(rename = "button1Url")]
    pub button1_url: String,
    #[serde(rename = "button2Label")]
    pub button2_label: String,
    #[serde(rename = "button2Url")]
    pub button2_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profiles {
    pub current: String,
    pub profiles: BTreeMap<String, Form>,
}

impl Default for Profiles {
    fn default() -> Self {
        let current = "Principal".to_owned();
        Self {
            profiles: BTreeMap::from([(current.clone(), Form::default())]),
            current,
        }
    }
}

impl Profiles {
    /// Garantiza que el perfil actual existe.
    pub fn repaired(mut self) -> Self {
        if !self.profiles.contains_key(&self.current) {
            match self.profiles.keys().next() {
                Some(first) => self.current = first.clone(),
                None => return Self::default(),
            }
        }
        self
    }

    pub fn form(&self) -> &Form {
        &self.profiles[&self.current]
    }

    pub fn form_mut(&mut self) -> &mut Form {
        self.profiles.entry(self.current.clone()).or_default()
    }

    /// Error que impide usar `name`; `renaming` permite conservar el nombre actual.
    pub fn name_error(&self, name: &str, renaming: bool) -> Option<&'static str> {
        if name.is_empty() {
            Some("Escribe un nombre.")
        } else if name.chars().count() > 40 {
            Some("Usa 40 caracteres como máximo.")
        } else if self.profiles.contains_key(name) && !(renaming && name == self.current) {
            Some("Ya existe un perfil con ese nombre.")
        } else {
            None
        }
    }

    /// Nombre libre parecido a `name`, de 40 caracteres como máximo.
    pub fn unique_name(&self, name: &str) -> String {
        let name: String = name.trim().chars().take(40).collect();
        let base: String = name.chars().take(36).collect();
        std::iter::once(name)
            .chain((2..).map(|number| format!("{} {number}", base.trim())))
            .find(|name| !name.is_empty() && !self.profiles.contains_key(name))
            .unwrap_or_default()
    }

    /// Añade un perfil y lo selecciona. Si no trae ID, usa el del perfil actual.
    pub fn create(&mut self, name: &str, mut form: Form) {
        if form.client_id.trim().is_empty() {
            form.client_id = self.form().client_id.clone();
        }
        self.profiles.insert(name.to_owned(), form);
        self.current = name.to_owned();
    }

    pub fn rename(&mut self, name: &str) {
        if let Some(form) = self.profiles.remove(&self.current) {
            self.profiles.insert(name.to_owned(), form);
            self.current = name.to_owned();
        }
    }

    pub fn remove_current(&mut self) {
        if self.profiles.len() > 1 {
            self.profiles.remove(&self.current);
            *self = std::mem::take(self).repaired();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_profiles_from_previous_versions() {
        let json = r#"{"current":"Uno","profiles":{"Uno":{"clientId":"1","type":"watching",
            "timeMode":"app","button1Label":"Web","partySize":"2"},"Dos":{}}}"#;
        let data: Profiles = serde_json::from_str(json).unwrap();
        let form = data.form();
        assert_eq!((form.kind, form.time_mode), (Kind::Watching, TimeMode::App));
        assert_eq!(
            (form.button1_label.as_str(), form.party_size.as_str()),
            ("Web", "2")
        );
        let saved = serde_json::to_string(&data).unwrap();
        assert!(saved.contains("\"button1Label\":\"Web\"") && saved.contains("\"detailsUrl\""));
    }

    #[test]
    fn manages_profiles() {
        let mut data = Profiles::default();
        data.form_mut().client_id = "9".into();
        data.create("Juegos", Form::default());
        assert_eq!(
            (data.current.as_str(), data.form().client_id.as_str()),
            ("Juegos", "9")
        );
        assert!(data.name_error("Principal", false).is_some());
        assert!(data.name_error("Juegos", true).is_none());
        assert_eq!(data.unique_name("Juegos"), "Juegos 2");
        assert_eq!(data.unique_name("Otro"), "Otro");
        data.rename("Trabajo");
        assert!(!data.profiles.contains_key("Juegos"));
        data.remove_current();
        data.remove_current();
        assert_eq!(
            (data.current.as_str(), data.profiles.len()),
            ("Principal", 1)
        );
    }
}
