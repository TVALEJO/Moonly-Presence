//! Protocolo IPC local de Discord sobre una tubería con nombre.
//! Cada mensaje: opcode (u32 LE) + longitud (u32 LE) + JSON en UTF-8.
use serde_json::{Value, json};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Pipes::PeekNamedPipe;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
const MAX_MESSAGE: usize = 1 << 20;

#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    /// Reintentar no serviría de nada.
    pub fatal: bool,
}

impl Error {
    fn lost(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            fatal: false,
        }
    }
}

impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::lost("Discord cerró la conexión.")
    }
}

#[derive(Debug, PartialEq)]
pub enum Event {
    Ready { user: String },
    Accepted,
    Rejected(String),
}

pub fn encode(op: u32, data: &Value) -> Vec<u8> {
    let body = data.to_string();
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend(op.to_le_bytes());
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body.as_bytes());
    out
}

/// Un mensaje puede llegar partido o pegado a otro.
#[derive(Default)]
pub struct Decoder {
    buffer: Vec<u8>,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    pub fn next(&mut self) -> Result<Option<(u32, Value)>, Error> {
        let Some(head) = self.buffer.first_chunk::<8>() else {
            return Ok(None);
        };
        let [a, b, c, d, e, f, g, h] = *head;
        let op = u32::from_le_bytes([a, b, c, d]);
        let length = u32::from_le_bytes([e, f, g, h]) as usize;
        if length > MAX_MESSAGE {
            return Err(Error::lost("Discord envió una respuesta no válida."));
        }
        let Some(body) = self.buffer.get(8..8 + length) else {
            return Ok(None);
        };
        let data = serde_json::from_slice(body)
            .map_err(|_| Error::lost("Discord envió una respuesta no válida."))?;
        self.buffer.drain(..8 + length);
        Ok(Some((op, data)))
    }
}

/// Conexión sin bloqueo: `poll` solo lee lo que ya ha llegado. Con un único hilo se evita
/// que una lectura pendiente bloquee las escrituras en la misma tubería.
pub struct Client {
    pipe: File,
    decoder: Decoder,
    nonce: u64,
}

impl Client {
    pub fn connect(client_id: &str) -> Result<Self, Error> {
        let paths = match std::env::var("MOONLY_PIPE") {
            Ok(path) => vec![path],
            Err(_) => (0..10)
                .map(|i| format!(r"\\.\pipe\discord-ipc-{i}"))
                .collect(),
        };
        let pipe = paths
            .iter()
            .find_map(|path| OpenOptions::new().read(true).write(true).open(path).ok())
            .ok_or_else(|| Error::lost("No encuentro Discord. Abre la app de escritorio."))?;
        let mut client = Self {
            pipe,
            decoder: Decoder::default(),
            nonce: 0,
        };
        client.send(HANDSHAKE, &json!({ "v": 1, "client_id": client_id }))?;
        Ok(client)
    }

    pub fn set_activity(&mut self, activity: &Value) -> Result<(), Error> {
        self.nonce += 1;
        let message = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": self.nonce.to_string(),
        });
        self.send(FRAME, &message)
    }

    pub fn poll(&mut self) -> Result<Option<Event>, Error> {
        loop {
            while let Some((op, data)) = self.decoder.next()? {
                if let Some(event) = self.handle(op, &data)? {
                    return Ok(Some(event));
                }
            }
            let available = self.available()?;
            if available == 0 {
                return Ok(None);
            }
            let mut chunk = vec![0; available];
            let read = self.pipe.read(&mut chunk)?;
            self.decoder.push(&chunk[..read]);
        }
    }

    fn send(&mut self, op: u32, data: &Value) -> Result<(), Error> {
        Ok(self.pipe.write_all(&encode(op, data))?)
    }

    fn available(&self) -> Result<usize, Error> {
        let mut available = 0;
        // SAFETY: el identificador pertenece a `self.pipe` y sigue abierto.
        unsafe {
            PeekNamedPipe(
                HANDLE(self.pipe.as_raw_handle()),
                None,
                0,
                None,
                Some(&mut available),
                None,
            )
        }
        .map_err(|_| Error::lost("Discord cerró la conexión."))?;
        Ok(available as usize)
    }

    fn handle(&mut self, op: u32, data: &Value) -> Result<Option<Event>, Error> {
        let text = |value: &Value| value.as_str().unwrap_or("error desconocido").to_owned();
        match op {
            PING => self.send(PONG, data).map(|()| None),
            CLOSE if data["code"] == 4000 => Err(Error {
                message: "Discord no reconoce ese ID de aplicación.".into(),
                fatal: true,
            }),
            CLOSE => Err(Error::lost(text(&data["message"]))),
            FRAME => Ok(match data["evt"].as_str() {
                Some("READY") => {
                    let user = &data["data"]["user"];
                    let name = user["global_name"].as_str().or(user["username"].as_str());
                    Some(Event::Ready {
                        user: name.unwrap_or("Discord").to_owned(),
                    })
                }
                Some("ERROR") => Some(Event::Rejected(text(&data["data"]["message"]))),
                _ => (data["cmd"] == "SET_ACTIVITY").then_some(Event::Accepted),
            }),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_split_and_joined_messages() {
        let mut bytes = encode(1, &json!({ "a": "ñ†" }));
        bytes.extend(encode(3, &json!({ "b": 2 })));
        let mut decoder = Decoder::default();
        let mut seen = Vec::new();
        for byte in &bytes {
            decoder.push(&[*byte]);
            seen.extend(decoder.next().unwrap());
        }
        decoder.push(&bytes);
        while let Some(message) = decoder.next().unwrap() {
            seen.push(message);
        }
        let pair = [(1, json!({ "a": "ñ†" })), (3, json!({ "b": 2 }))];
        assert_eq!(seen, [pair.clone(), pair].concat());
    }

    #[test]
    fn rejects_absurd_lengths() {
        let mut decoder = Decoder::default();
        decoder.push(&[1, 0, 0, 0, 255, 255, 255, 255]);
        assert!(decoder.next().is_err());
    }
}
