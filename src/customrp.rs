//! Importa los datos de CustomRP: sus archivos .crp y lo que tenga puesto ahora.
use crate::model::{Display, Form, Kind, TimeMode};
use chrono::NaiveDateTime;
use roxmltree::Document;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Configuración más reciente de CustomRP en este equipo.
pub fn installed() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("maximmax42");
    let folders = |path: &Path| {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
    };
    folders(&root)
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("CustomRP"))
        })
        .flat_map(|path| folders(&path).collect::<Vec<_>>())
        .map(|path| path.join("user.config"))
        .filter(|file| file.is_file())
        .max_by_key(|file| file.metadata().and_then(|data| data.modified()).ok())
}

pub fn read(file: &Path) -> Result<Form, String> {
    let size = fs::metadata(file).map_err(|error| error.to_string())?.len();
    if size > 1024 * 1024 {
        return Err("el archivo es demasiado grande".into());
    }
    let text = fs::read_to_string(file).map_err(|error| error.to_string())?;
    parse(&text).ok_or_else(|| "no es un archivo de CustomRP".into())
}

fn parse(text: &str) -> Option<Form> {
    let document = Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    let root = document.root_element();
    // Los .crp usan <ID>valor</ID>; la configuración, <setting name="id"><value>valor</value>.
    let values: HashMap<String, String> = if root.has_tag_name("Preset") {
        let nodes = root.children().filter(|node| node.is_element());
        nodes
            .map(|node| {
                (
                    node.tag_name().name().to_lowercase(),
                    node.text().unwrap_or("").to_owned(),
                )
            })
            .collect()
    } else {
        let nodes = document
            .descendants()
            .filter(|node| node.has_tag_name("setting"));
        nodes
            .filter_map(|node| {
                let value = node.children().find(|child| child.has_tag_name("value"))?;
                Some((
                    node.attribute("name")?.to_lowercase(),
                    value.text().unwrap_or("").to_owned(),
                ))
            })
            .collect()
    };
    if !values.contains_key("id") {
        return None;
    }
    let get = |key: &str| {
        values
            .get(key)
            .map(|value| value.trim().to_owned())
            .unwrap_or_default()
    };
    let count = |key: &str| {
        Some(get(key))
            .filter(|value| value != "0")
            .unwrap_or_default()
    };
    let on = |key: &str| get(key).eq_ignore_ascii_case("true");
    Some(Form {
        client_id: get("id"),
        kind: match get("type").as_str() {
            "2" => Kind::Listening,
            "3" => Kind::Watching,
            "5" => Kind::Competing,
            _ => Kind::Playing,
        },
        display: match get("display").as_str() {
            "1" => Display::State,
            "2" => Display::Details,
            _ => Display::Name,
        },
        name: get("name"),
        details: get("details"),
        details_url: get("detailsurl"),
        state: get("state"),
        state_url: get("stateurl"),
        party_size: count("partysize"),
        party_max: count("partymax"),
        time_mode: match get("timestamps").as_str() {
            "1" => TimeMode::App,
            "2" => TimeMode::Clock,
            "3" => TimeMode::Custom,
            "4" => TimeMode::Update,
            _ => TimeMode::Connection,
        },
        time_start: date(&get("customtimestamp")),
        time_end: if on("customtimestampendenabled") {
            date(&get("customtimestampend"))
        } else {
            String::new()
        },
        large_image: get("largekey"),
        large_text: get("largetext"),
        large_url: get("largeurl"),
        small_image: get("smallkey"),
        small_text: get("smalltext"),
        small_url: get("smallurl"),
        button1_label: get("button1text"),
        button1_url: get("button1url"),
        button2_label: get("button2text"),
        button2_url: get("button2url"),
        ..Form::default()
    })
}

/// Los .crp guardan fechas ISO, quizá con zona; la configuración, mes/día/año.
fn date(text: &str) -> String {
    let local = text.get(..19).unwrap_or(text);
    ["%Y-%m-%dT%H:%M:%S", "%m/%d/%Y %H:%M:%S"]
        .iter()
        .find_map(|format| NaiveDateTime::parse_from_str(local, format).ok())
        .map(|date| date.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_presets() {
        let form = parse(
            r#"<?xml version="1.0" encoding="utf-8"?>
            <Preset xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><ID>123</ID><Type>3</Type><Display>2</Display>
            <Name>†Hola†</Name><Details>A &amp; B</Details><DetailsURL /><PartySize>1</PartySize><PartyMax>4</PartyMax>
            <Timestamps>3</Timestamps><CustomTimestamp>2026-12-02T17:06:37.123-05:00</CustomTimestamp>
            <CustomTimestampEndEnabled>false</CustomTimestampEndEnabled><CustomTimestampEnd>2026-12-02T18:06:37</CustomTimestampEnd>
            <LargeKey>logo</LargeKey><Button1Text>Web</Button1Text><Button1URL>https://example.com</Button1URL></Preset>"#,
        )
        .unwrap();
        assert_eq!(
            (form.client_id.as_str(), form.kind, form.display),
            ("123", Kind::Watching, Display::Details)
        );
        assert_eq!(
            (form.name.as_str(), form.details.as_str()),
            ("†Hola†", "A & B")
        );
        assert_eq!(
            (form.time_mode, form.time_start.as_str()),
            (TimeMode::Custom, "2026-12-02 17:06:37")
        );
        assert_eq!((form.time_end.as_str(), form.party_max.as_str()), ("", "4"));
        assert_eq!(
            (form.large_image.as_str(), form.button1_url.as_str()),
            ("logo", "https://example.com")
        );
    }

    #[test]
    fn reads_the_settings_file() {
        let form = parse(
            r#"<configuration><userSettings><CustomRPC.Properties.Settings>
            <setting name="id" serializeAs="String"><value>456</value></setting>
            <setting name="partySize" serializeAs="String"><value>0</value></setting>
            <setting name="timestamps" serializeAs="String"><value>4</value></setting>
            <setting name="customTimestamp" serializeAs="String"><value>12/02/2026 17:06:37</value></setting>
            </CustomRPC.Properties.Settings></userSettings></configuration>"#,
        )
        .unwrap();
        assert_eq!(
            (form.client_id.as_str(), form.party_size.as_str()),
            ("456", "")
        );
        assert_eq!(
            (form.time_mode, form.time_start.as_str()),
            (TimeMode::Update, "2026-12-02 17:06:37")
        );
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse("hola").is_none());
        assert!(parse("<otro><ID>1</ID></otro>").is_none());
    }
}
