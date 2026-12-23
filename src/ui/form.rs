//! Campos del perfil, repartidos en pestañas.
use super::widgets::{edit, group, icon, muted, segmented, select};
use crate::activity::{Errors, Field};
use crate::live::VARIABLES;
use crate::model::{Display, Every, Form, Kind, PhraseField, TimeMode};
use crate::theme;
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{Align, Color32, Id, Margin, RichText, TextEdit, Ui, vec2};

const PORTAL: &str = "https://discord.com/developers/applications";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Section {
    Texts,
    Phrases,
    Images,
    Buttons,
    Time,
    Discord,
}

impl Section {
    pub(super) const ALL: [(Self, &'static str); 6] = [
        (Self::Texts, "Textos"),
        (Self::Phrases, "Frases"),
        (Self::Images, "Imágenes"),
        (Self::Buttons, "Botones"),
        (Self::Time, "Tiempo"),
        (Self::Discord, "ID de Discord"),
    ];

    pub(super) fn badge(self) -> (&'static str, Color32) {
        match self {
            Self::Texts => (icon::TEXTS, theme::VIOLET),
            Self::Phrases => (icon::PHRASES, theme::ROSE),
            Self::Images => (icon::IMAGES, theme::TEAL),
            Self::Buttons => (icon::BUTTONS, theme::BLUE),
            Self::Time => (icon::TIME, theme::AMBER),
            Self::Discord => (icon::DISCORD, theme::BLURPLE),
        }
    }

    pub(super) fn of(field: Field) -> Self {
        match field {
            Field::ClientId => Self::Discord,
            Field::Name
            | Field::Details
            | Field::DetailsUrl
            | Field::State
            | Field::StateUrl
            | Field::PartySize
            | Field::PartyMax => Self::Texts,
            Field::Phrases => Self::Phrases,
            Field::TimeStart | Field::TimeEnd => Self::Time,
            Field::LargeImage
            | Field::LargeText
            | Field::LargeUrl
            | Field::SmallImage
            | Field::SmallText
            | Field::SmallUrl => Self::Images,
            Field::Button1Label | Field::Button1Url | Field::Button2Label | Field::Button2Url => {
                Self::Buttons
            }
        }
    }
}

/// Último sitio donde se escribió, para insertar allí los textos vivos.
#[derive(Clone, Copy)]
pub(super) struct Caret {
    field: Field,
    id: Id,
    index: usize,
}

pub(super) struct Fields<'a> {
    pub errors: &'a Errors,
    /// Campo al que hay que llevar el cursor.
    pub focus: &'a mut Option<Field>,
    pub caret: &'a mut Option<Caret>,
    /// La prioridad máxima fija el tipo de actividad.
    pub fixed_kind: bool,
}

/// Campos donde funcionan los textos vivos.
fn live_text(form: &mut Form, field: Field) -> Option<&mut String> {
    Some(match field {
        Field::Name => &mut form.name,
        Field::Details => &mut form.details,
        Field::State => &mut form.state,
        Field::Phrases => &mut form.phrases,
        _ => return None,
    })
}

impl Fields<'_> {
    fn text(&mut self, ui: &mut Ui, label: &str, field: Field, value: &mut String) {
        self.hinted(ui, label, field, value, "");
    }

    fn hinted(
        &mut self,
        ui: &mut Ui,
        label: &str,
        field: Field,
        value: &mut String,
        hint: &'static str,
    ) {
        let hint = RichText::new(hint).color(theme::FAINT);
        self.input(ui, label, field, edit(value).hint_text(hint));
    }

    fn input(&mut self, ui: &mut Ui, label: &str, field: Field, input: TextEdit) {
        let label = ui.label(muted(label));
        let error = self.errors.get(&field);
        let input = ui
            .scope(|ui| {
                if error.is_some() {
                    let widgets = &mut ui.visuals_mut().widgets;
                    widgets.inactive.bg_stroke.color = theme::ERROR;
                    widgets.hovered.bg_stroke.color = theme::ERROR;
                }
                ui.add(input)
            })
            .inner
            .labelled_by(label.id);
        if let Some(error) = error {
            ui.label(RichText::new(error).small().color(theme::ERROR));
        }
        if *self.focus == Some(field) {
            *self.focus = None;
            input.request_focus();
            input.scroll_to_me(Some(Align::Center));
        }
        if input.has_focus()
            && let Some(range) =
                TextEditState::load(ui.ctx(), input.id).and_then(|state| state.cursor.char_range())
        {
            *self.caret = Some(Caret {
                field,
                id: input.id,
                index: range.primary.index.0,
            });
        }
        ui.add_space(6.0);
    }

    /// Botones que insertan un texto vivo donde estaba el cursor.
    fn variables(&mut self, ui: &mut Ui, form: &mut Form, default: Field) {
        ui.label(muted("Añadir un texto que cambia solo"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(10.0, 4.0);
            ui.spacing_mut().interact_size.y = 28.0;
            for (name, help) in VARIABLES {
                let text = RichText::new(name).size(13.0).color(theme::ACCENT_TEXT);
                if ui.button(text).on_hover_text(help).clicked() {
                    self.insert(ui, form, name, default);
                }
            }
        });
        ui.add_space(6.0);
    }

    fn insert(&mut self, ui: &Ui, form: &mut Form, name: &str, default: Field) {
        let here = self.caret.filter(|caret| {
            Section::of(caret.field) == Section::of(default)
                && live_text(form, caret.field).is_some()
        });
        let field = here.map_or(default, |caret| caret.field);
        let Some(text) = live_text(form, field) else {
            return;
        };
        let index = here.map_or(usize::MAX, |caret| caret.index);
        let index = index.min(text.chars().count());
        let byte = text
            .char_indices()
            .nth(index)
            .map_or(text.len(), |(byte, _)| byte);
        text.insert_str(byte, name);
        if let Some(caret) = here {
            let end = CCursor::new(index + name.chars().count());
            let mut state = TextEditState::load(ui.ctx(), caret.id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::one(end)));
            state.store(ui.ctx(), caret.id);
        }
        *self.focus = Some(field);
    }

    pub(super) fn show(&mut self, ui: &mut Ui, f: &mut Form, section: Section) {
        match section {
            Section::Texts => self.texts(ui, f),
            Section::Phrases => self.phrases(ui, f),
            Section::Images => self.images(ui, f),
            Section::Buttons => self.buttons(ui, f),
            Section::Time => self.time(ui, f),
            Section::Discord => self.discord(ui, f),
        }
    }

    fn texts(&mut self, ui: &mut Ui, f: &mut Form) {
        self.text(ui, "Nombre", Field::Name, &mut f.name);
        two(ui, |a, b| {
            self.text(a, "Detalles", Field::Details, &mut f.details);
            self.hinted(
                b,
                "Enlace de detalles",
                Field::DetailsUrl,
                &mut f.details_url,
                "https:// (opcional)",
            );
        });
        two(ui, |a, b| {
            self.text(a, "Estado", Field::State, &mut f.state);
            self.hinted(
                b,
                "Enlace de estado",
                Field::StateUrl,
                &mut f.state_url,
                "https:// (opcional)",
            );
        });
        self.variables(ui, f, Field::Details);
        // Con la prioridad máxima se enseña el tipo real, sin perder el elegido.
        let mut competing = Kind::Competing;
        ui.add_enabled_ui(!self.fixed_kind, |ui| {
            segmented(
                ui,
                "Tipo de actividad",
                if self.fixed_kind {
                    &mut competing
                } else {
                    &mut f.kind
                },
                &[
                    (Kind::Playing, "Jugando"),
                    (Kind::Listening, "Escuchando"),
                    (Kind::Watching, "Viendo"),
                    (Kind::Competing, "Compitiendo"),
                ],
            );
        });
        if self.fixed_kind {
            ui.label(muted(
                "Lo fija la prioridad máxima para quedar por encima de los juegos. Se cambia en Ajustes.",
            ));
            ui.add_space(6.0);
        }
        segmented(
            ui,
            "Texto junto a tu nombre en la lista de miembros",
            &mut f.display,
            &[
                (Display::Name, "Nombre"),
                (Display::Details, "Detalles"),
                (Display::State, "Estado"),
            ],
        );
        two(ui, |a, b| {
            self.text(
                a,
                "Personas en el grupo",
                Field::PartySize,
                &mut f.party_size,
            );
            self.text(b, "Máximo del grupo", Field::PartyMax, &mut f.party_max);
        });
    }

    fn phrases(&mut self, ui: &mut Ui, f: &mut Form) {
        let input = TextEdit::multiline(&mut f.phrases)
            .desired_width(f32::INFINITY)
            .desired_rows(5)
            .margin(Margin::symmetric(11, 9));
        self.input(
            ui,
            "Escribe una frase por línea y se irán turnando",
            Field::Phrases,
            input,
        );
        self.variables(ui, f, Field::Phrases);
        two(ui, |a, b| {
            select(
                a,
                "Se muestran en lugar de",
                &mut f.phrases_in,
                &[
                    (PhraseField::Details, "Detalles"),
                    (PhraseField::State, "Estado"),
                ],
            );
            select(
                b,
                "Cambiar cada",
                &mut f.phrases_every,
                &[
                    (Every::Seconds15, "15 segundos"),
                    (Every::Seconds30, "30 segundos"),
                    (Every::Minute1, "1 minuto"),
                    (Every::Minutes5, "5 minutos"),
                ],
            );
        });
    }

    fn images(&mut self, ui: &mut Ui, f: &mut Form) {
        ui.label(muted(
            "Pega el enlace de una imagen o escribe el nombre de un recurso subido a tu app de Discord.",
        ));
        ui.add_space(4.0);
        two(ui, |a, b| {
            self.hinted(
                a,
                "Imagen grande",
                Field::LargeImage,
                &mut f.large_image,
                "https://",
            );
            self.text(a, "Texto de la grande", Field::LargeText, &mut f.large_text);
            self.hinted(
                a,
                "Enlace de la grande",
                Field::LargeUrl,
                &mut f.large_url,
                "https:// (opcional)",
            );
            self.hinted(
                b,
                "Imagen pequeña",
                Field::SmallImage,
                &mut f.small_image,
                "https://",
            );
            self.text(
                b,
                "Texto de la pequeña",
                Field::SmallText,
                &mut f.small_text,
            );
            self.hinted(
                b,
                "Enlace de la pequeña",
                Field::SmallUrl,
                &mut f.small_url,
                "https:// (opcional)",
            );
        });
    }

    fn buttons(&mut self, ui: &mut Ui, f: &mut Form) {
        two(ui, |a, b| {
            self.text(
                a,
                "Texto del primero",
                Field::Button1Label,
                &mut f.button1_label,
            );
            self.hinted(
                b,
                "Enlace del primero",
                Field::Button1Url,
                &mut f.button1_url,
                "https://",
            );
        });
        two(ui, |a, b| {
            self.text(
                a,
                "Texto del segundo",
                Field::Button2Label,
                &mut f.button2_label,
            );
            self.hinted(
                b,
                "Enlace del segundo",
                Field::Button2Url,
                &mut f.button2_url,
                "https://",
            );
        });
        ui.label(muted(
            "Es normal que tú no puedas pulsarlos en tu propio perfil: los ven y los usan los demás.",
        ));
    }

    fn time(&mut self, ui: &mut Ui, f: &mut Form) {
        select(
            ui,
            "Contar desde",
            &mut f.time_mode,
            &[
                (TimeMode::Connection, "La última conexión"),
                (TimeMode::Update, "La última actualización"),
                (TimeMode::App, "Que abrí Moonly Presence"),
                (TimeMode::Clock, "Medianoche (muestra tu hora local)"),
                (TimeMode::Custom, "Fechas personalizadas"),
                (TimeMode::None, "No mostrar tiempo"),
            ],
        );
        if f.time_mode == TimeMode::Custom {
            two(ui, |a, b| {
                self.hinted(
                    a,
                    "Inicio",
                    Field::TimeStart,
                    &mut f.time_start,
                    "2026-12-31 18:30",
                );
                self.hinted(
                    b,
                    "Final",
                    Field::TimeEnd,
                    &mut f.time_end,
                    "2026-12-31 20:00",
                );
            });
        }
    }

    fn discord(&mut self, ui: &mut Ui, f: &mut Form) {
        self.hinted(
            ui,
            "ID de aplicación",
            Field::ClientId,
            &mut f.client_id,
            "Entre 17 y 20 números",
        );
        group().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 0.0;
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new("Cómo conseguirlo").font(theme::bold(14.0)));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.label("1.  Entra en el ");
                ui.hyperlink_to("portal de Discord", PORTAL);
                ui.label(" y pulsa «New Application».");
            });
            ui.label("2.  Ponle el nombre que quieras que se vea en tu perfil.");
            ui.label("3.  Copia su «Application ID» y pégalo aquí arriba.");
        });
    }
}

fn two(ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut Ui)) {
    ui.spacing_mut().item_spacing.x = 14.0;
    ui.columns(2, |columns| {
        let [a, b] = columns else { return };
        a.spacing_mut().item_spacing.x = 8.0;
        b.spacing_mut().item_spacing.x = 8.0;
        add(a, b);
    });
    ui.spacing_mut().item_spacing.x = 8.0;
}
