//! Valida el formulario y lo convierte en la actividad que espera Discord.
use crate::model::{Display, Form, Kind, TimeMode};
use chrono::{Local, NaiveDateTime, NaiveTime, TimeZone};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    ClientId,
    Name,
    Details,
    DetailsUrl,
    State,
    StateUrl,
    PartySize,
    PartyMax,
    Phrases,
    TimeStart,
    TimeEnd,
    LargeImage,
    LargeText,
    LargeUrl,
    SmallImage,
    SmallText,
    SmallUrl,
    Button1Label,
    Button1Url,
    Button2Label,
    Button2Url,
}

pub type Errors = BTreeMap<Field, String>;

/// Momentos de referencia, en milisegundos Unix.
#[derive(Clone, Copy, Debug)]
pub struct Times {
    pub now: i64,
    pub updated_at: i64,
    pub connected_at: i64,
    pub app_started_at: i64,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Fecha local, con o sin segundos, y con «T» o espacio.
pub fn parse_local(text: &str) -> Option<i64> {
    let text = text.trim().replace('T', " ");
    let date = ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"]
        .iter()
        .find_map(|format| NaiveDateTime::parse_from_str(&text, format).ok())?;
    Some(
        Local
            .from_local_datetime(&date)
            .earliest()?
            .timestamp_millis(),
    )
}

pub fn start_of_day(now: i64) -> i64 {
    Local
        .timestamp_millis_opt(now)
        .single()
        .and_then(|date| {
            Local
                .from_local_datetime(&date.date_naive().and_time(NaiveTime::MIN))
                .earliest()
        })
        .map_or(now, |date| date.timestamp_millis())
}

/// Inicio del contador, salvo en los modos personalizado y sin tiempo.
pub fn start_time(mode: TimeMode, times: Times) -> Option<i64> {
    match mode {
        TimeMode::Connection => Some(times.connected_at),
        TimeMode::Update => Some(times.updated_at),
        TimeMode::App => Some(times.app_started_at),
        TimeMode::Clock => Some(start_of_day(times.now)),
        TimeMode::Custom | TimeMode::None => None,
    }
}

fn is_url(text: &str) -> bool {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        !rest.starts_with(['/', '?', '#', ':'])
            && !rest.is_empty()
            && !text.contains(char::is_whitespace)
    })
}

#[derive(Default)]
struct Builder {
    errors: Errors,
}

impl Builder {
    fn error(&mut self, field: Field, message: impl Into<String>) {
        self.errors.insert(field, message.into());
    }

    fn text(&mut self, field: Field, value: &str, min: usize, max: usize) -> Option<String> {
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        // Discord cuenta en unidades UTF-16.
        if !(min..=max).contains(&value.encode_utf16().count()) {
            self.error(field, format!("Usa entre {min} y {max} caracteres."));
        }
        Some(value.to_owned())
    }

    fn url(&mut self, field: Field, value: &str, max: usize) -> Option<String> {
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        if !is_url(value) || value.len() > max {
            self.error(field, "Escribe un enlace completo, con https://");
        }
        Some(value.to_owned())
    }

    fn number(&mut self, field: Field, value: &str) -> u32 {
        let value = value.trim();
        if value.is_empty() {
            return 0;
        }
        value.parse().unwrap_or_else(|_| {
            self.error(field, "Escribe un número.");
            0
        })
    }
}

fn put(map: &mut Map<String, Value>, key: &str, value: Option<String>) {
    if let Some(value) = value {
        map.insert(key.to_owned(), Value::String(value));
    }
}

pub fn build(form: &Form, times: Times) -> Result<Value, Errors> {
    let mut b = Builder::default();
    let id = form.client_id.trim();
    if !(17..=20).contains(&id.len()) || !id.bytes().all(|c| c.is_ascii_digit()) {
        b.error(Field::ClientId, "El ID son entre 17 y 20 números.");
    }

    let mut out = Map::new();
    let kind = match form.kind {
        Kind::Playing => 0,
        Kind::Listening => 2,
        Kind::Watching => 3,
        Kind::Competing => 5,
    };
    let display = match form.display {
        Display::Name => 0,
        Display::State => 1,
        Display::Details => 2,
    };
    out.insert("type".into(), json!(kind));
    out.insert("status_display_type".into(), json!(display));
    put(&mut out, "name", b.text(Field::Name, &form.name, 2, 128));
    put(
        &mut out,
        "details",
        b.text(Field::Details, &form.details, 2, 128),
    );
    put(
        &mut out,
        "details_url",
        b.url(Field::DetailsUrl, &form.details_url, 256),
    );
    put(&mut out, "state", b.text(Field::State, &form.state, 2, 128));
    put(
        &mut out,
        "state_url",
        b.url(Field::StateUrl, &form.state_url, 256),
    );

    let size = b.number(Field::PartySize, &form.party_size);
    let max = b.number(Field::PartyMax, &form.party_max);
    if size > 0 && max >= size {
        out.insert(
            "party".into(),
            json!({ "id": "moonly-presence", "size": [size, max] }),
        );
    } else if (size > 0 || max > 0)
        && !b.errors.contains_key(&Field::PartySize)
        && !b.errors.contains_key(&Field::PartyMax)
    {
        if size == 0 {
            b.error(Field::PartySize, "El grupo necesita al menos 1 persona.");
        } else {
            b.error(Field::PartyMax, "Debe ser igual o mayor que el grupo.");
        }
    }

    let wrong = |line: &str| {
        let line = line.trim();
        !line.is_empty() && !(2..=128).contains(&line.encode_utf16().count())
    };
    if form.phrases.lines().any(wrong) {
        b.error(
            Field::Phrases,
            "Cada frase necesita entre 2 y 128 caracteres.",
        );
    }

    if form.time_mode == TimeMode::Custom {
        let mut date = |field, text: &str| {
            let parsed = parse_local(text);
            if parsed.is_none() && !text.trim().is_empty() {
                b.error(field, "Usa el formato 2026-12-31 18:30");
            }
            parsed
        };
        let start = date(Field::TimeStart, &form.time_start);
        let end = date(Field::TimeEnd, &form.time_end);
        let mut stamps = Map::new();
        if let Some(start) = start {
            stamps.insert("start".into(), json!(start));
        }
        if let Some(end) = end {
            stamps.insert("end".into(), json!(end));
            if start.is_some_and(|start| end <= start) {
                b.error(Field::TimeEnd, "El final debe ser posterior al inicio.");
            }
        }
        if form.time_start.trim().is_empty() && form.time_end.trim().is_empty() {
            b.error(Field::TimeStart, "Escribe al menos una fecha.");
        }
        out.insert("timestamps".into(), Value::Object(stamps));
    } else if let Some(start) = start_time(form.time_mode, times) {
        out.insert("timestamps".into(), json!({ "start": start }));
    }

    let mut assets = Map::new();
    let sides = [
        (
            "large",
            Field::LargeImage,
            &form.large_image,
            Field::LargeText,
            &form.large_text,
            Field::LargeUrl,
            &form.large_url,
        ),
        (
            "small",
            Field::SmallImage,
            &form.small_image,
            Field::SmallText,
            &form.small_text,
            Field::SmallUrl,
            &form.small_url,
        ),
    ];
    for (side, image_field, image, text_field, text, url_field, url) in sides {
        let image = b.text(image_field, image, 1, 256);
        let text = b.text(text_field, text, 2, 128);
        let url = b.url(url_field, url, 256);
        if image.is_some() {
            put(&mut assets, &format!("{side}_image"), image);
            put(&mut assets, &format!("{side}_text"), text);
            put(&mut assets, &format!("{side}_url"), url);
        } else if text.is_some() || url.is_some() {
            b.error(image_field, "Falta la imagen para este texto o enlace.");
        }
    }
    if !assets.is_empty() {
        out.insert("assets".into(), Value::Object(assets));
    }

    let mut buttons = Vec::new();
    for (label_field, label, url_field, url) in [
        (
            Field::Button1Label,
            &form.button1_label,
            Field::Button1Url,
            &form.button1_url,
        ),
        (
            Field::Button2Label,
            &form.button2_label,
            Field::Button2Url,
            &form.button2_url,
        ),
    ] {
        match (
            b.text(label_field, label, 1, 32),
            b.url(url_field, url, 512),
        ) {
            (Some(label), Some(url)) => buttons.push(json!({ "label": label, "url": url })),
            (Some(_), None) => b.error(url_field, "El botón necesita un enlace."),
            (None, Some(_)) => b.error(label_field, "El botón necesita un texto."),
            (None, None) => {}
        }
    }
    if !buttons.is_empty() {
        out.insert("buttons".into(), Value::Array(buttons));
    }

    if b.errors.is_empty() {
        Ok(Value::Object(out))
    } else {
        Err(b.errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMES: Times = Times {
        now: 5000,
        updated_at: 4000,
        connected_at: 3000,
        app_started_at: 1000,
    };

    fn valid() -> Form {
        Form {
            client_id: "123456789012345678".into(),
            ..Form::default()
        }
    }

    #[test]
    fn builds_full_activity() {
        let form = Form {
            kind: Kind::Watching,
            display: Display::Details,
            name: "Moonly".into(),
            details: "Detalle".into(),
            state: "Estado".into(),
            party_size: "1".into(),
            party_max: "4".into(),
            large_image: "logo".into(),
            large_text: "Mi logo".into(),
            button1_label: "Web".into(),
            button1_url: "https://example.com".into(),
            ..valid()
        };
        assert_eq!(
            build(&form, TIMES).unwrap(),
            json!({
                "type": 3, "status_display_type": 2, "name": "Moonly", "details": "Detalle",
                "state": "Estado", "party": { "id": "moonly-presence", "size": [1, 4] },
                "timestamps": { "start": 3000 },
                "assets": { "large_image": "logo", "large_text": "Mi logo" },
                "buttons": [{ "label": "Web", "url": "https://example.com" }],
            })
        );
    }

    #[test]
    fn reports_every_wrong_field() {
        let form = Form {
            client_id: "abc".into(),
            details: "x".into(),
            state_url: "javascript:alert(1)".into(),
            party_size: "5".into(),
            party_max: "2".into(),
            phrases: "bien\n\nx".into(),
            time_mode: TimeMode::Custom,
            small_text: "sin imagen".into(),
            button1_label: "Web".into(),
            button2_url: "https://example.com".into(),
            ..Form::default()
        };
        let fields: Vec<_> = build(&form, TIMES).unwrap_err().into_keys().collect();
        assert_eq!(
            fields,
            [
                Field::ClientId,
                Field::Details,
                Field::StateUrl,
                Field::PartyMax,
                Field::Phrases,
                Field::TimeStart,
                Field::SmallImage,
                Field::Button1Url,
                Field::Button2Label,
            ]
        );
    }

    #[test]
    fn custom_dates() {
        let mut form = Form {
            time_mode: TimeMode::Custom,
            time_start: "2026-12-02T17:06:37".into(),
            time_end: "2026-12-02 18:06:37".into(),
            ..valid()
        };
        let stamps = build(&form, TIMES).unwrap()["timestamps"].clone();
        assert_eq!(
            stamps["end"].as_i64().unwrap() - stamps["start"].as_i64().unwrap(),
            3_600_000
        );
        form.time_end = "mañana".into();
        assert!(
            build(&form, TIMES)
                .unwrap_err()
                .contains_key(&Field::TimeEnd)
        );
        form.time_end = "2026-12-01 10:00".into();
        assert!(
            build(&form, TIMES)
                .unwrap_err()
                .contains_key(&Field::TimeEnd)
        );
    }

    #[test]
    fn no_time() {
        let form = Form {
            time_mode: TimeMode::None,
            ..valid()
        };
        assert!(build(&form, TIMES).unwrap().get("timestamps").is_none());
    }
}
