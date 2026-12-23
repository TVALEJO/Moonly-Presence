//! Plantillas para empezar un perfil. El ID y las imágenes los pone cada persona.
use crate::model::{Every, Form, Kind, PhraseField, TimeMode};

/// Nombre, para qué sirve y formulario.
pub fn all() -> Vec<(&'static str, &'static str, Form)> {
    vec![
        ("En blanco", "Empieza desde cero.", Form::default()),
        (
            "Jugando",
            "El juego que abras, con una regla en Automático.",
            Form {
                details: "{juego}".into(),
                state: "En partida".into(),
                time_mode: TimeMode::Update,
                ..Form::default()
            },
        ),
        (
            "Programando",
            "Frases de programación que van rotando.",
            Form {
                details: "Programando".into(),
                phrases: "Escribiendo código\nBuscando un error\nProbando los cambios".into(),
                phrases_in: PhraseField::State,
                ..Form::default()
            },
        ),
        (
            "En directo",
            "Para tus directos: pon tu canal en el botón.",
            Form {
                kind: Kind::Watching,
                details: "En directo ahora".into(),
                state: "Pásate a saludar".into(),
                time_mode: TimeMode::Update,
                ..Form::default()
            },
        ),
        (
            "Escuchando música",
            "La canción y el artista que suenan en tu PC.",
            Form {
                kind: Kind::Listening,
                details: "{canción}".into(),
                state: "{artista}".into(),
                time_mode: TimeMode::None,
                ..Form::default()
            },
        ),
        (
            "Estudiando",
            "Frases tranquilas y la hora actual.",
            Form {
                details: "Estudiando".into(),
                phrases: "No molestar, por favor\nRepasando apuntes\nAquí son las {hora}".into(),
                phrases_in: PhraseField::State,
                phrases_every: Every::Minute1,
                ..Form::default()
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{self, Times};

    #[test]
    fn every_template_is_valid() {
        let times = Times {
            now: 1,
            updated_at: 1,
            connected_at: 1,
            app_started_at: 1,
        };
        for (name, _, form) in all() {
            let form = Form {
                client_id: "123456789012345678".into(),
                ..form
            };
            assert!(activity::build(&form, times).is_ok(), "{name}");
        }
    }
}
