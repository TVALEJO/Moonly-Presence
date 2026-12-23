//! Perfiles dentro de un código para copiar y pegar: JSON reducido, comprimido y en base64.
use crate::model::Form;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Permite reconocer el código a simple vista.
const PREFIX: &str = "moonly:";
const MAX_CODE: usize = 16 * 1024;
const MAX_DATA: usize = 64 * 1024;

#[derive(Serialize, Deserialize)]
struct Shared {
    v: u32,
    n: String,
    f: Map<String, Value>,
}

pub fn code(name: &str, form: &Form) -> String {
    let fields = |form: &Form| match serde_json::to_value(form) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    // Solo viajan los campos rellenos.
    let empty = fields(&Form::default());
    let mut f = fields(form);
    f.retain(|key, value| empty.get(key) != Some(value));
    let json = serde_json::to_vec(&Shared {
        v: 1,
        n: name.to_owned(),
        f,
    })
    .unwrap_or_default();
    format!(
        "{PREFIX}{}",
        URL_SAFE_NO_PAD.encode(miniz_oxide::deflate::compress_to_vec(&json, 9))
    )
}

/// Acepta el código con o sin su prefijo.
pub fn read(text: &str) -> Result<(String, Form), &'static str> {
    const WRONG: &str = "Ese código no es de un perfil de Moonly Presence. Cópialo entero.";
    let text = text.trim();
    if text.len() > MAX_CODE {
        return Err(WRONG);
    }
    let code = text.strip_prefix(PREFIX).unwrap_or(text);
    let bytes = URL_SAFE_NO_PAD.decode(code).map_err(|_| WRONG)?;
    let json =
        miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes, MAX_DATA).map_err(|_| WRONG)?;
    let shared: Shared = serde_json::from_slice(&json).map_err(|_| WRONG)?;
    if shared.v != 1 {
        return Err("Este perfil necesita una versión más nueva de Moonly Presence.");
    }
    let form = serde_json::from_value(Value::Object(shared.f)).map_err(|_| WRONG)?;
    let name: String = shared
        .n
        .chars()
        .filter(|c| !c.is_control())
        .take(40)
        .collect();
    let name = name.trim();
    Ok((
        if name.is_empty() {
            "Compartido".into()
        } else {
            name.to_owned()
        },
        form,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    #[test]
    fn survives_the_round_trip() {
        let form = Form {
            client_id: "123456789012345678".into(),
            kind: Kind::Watching,
            name: "†NEXO BYTE†".into(),
            phrases: "uno\ndos".into(),
            button1_label: "Web".into(),
            ..Form::default()
        };
        let shared = code("Mi perfil ñ", &form);
        assert!(shared.len() < 400, "{shared}");
        let bare = shared.strip_prefix(PREFIX).unwrap();
        for text in [shared.as_str(), bare, &format!("  {shared}\n")] {
            assert_eq!(read(text).unwrap(), ("Mi perfil ñ".into(), form.clone()));
        }
    }

    #[test]
    fn rejects_other_things() {
        for text in ["", "hola", "https://example.com/", "moonly:%%%"] {
            assert!(read(text).is_err(), "{text}");
        }
        // Una bomba de descompresión se corta en el límite.
        let bomb = miniz_oxide::deflate::compress_to_vec(&vec![b' '; 5_000_000], 9);
        assert!(read(&URL_SAFE_NO_PAD.encode(bomb)).is_err());
    }
}
