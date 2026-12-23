//! Diálogos de perfiles: crear, renombrar, eliminar, importar y recibir.
use super::App;
use super::widgets::{edit, muted, primary, tile};
use crate::model::{Form, Kind};
use crate::{customrp, share, templates, theme};
use eframe::egui::{
    self, Align, Context, CornerRadius, Frame, Id, Layout, Margin, Modal, RichText, ScrollArea,
    Stroke, Ui,
};
use std::path::Path;

pub(super) enum Dialog {
    Create {
        name: String,
        template: usize,
    },
    Rename(String),
    Remove,
    Import {
        code: String,
        error: Option<String>,
    },
    /// Perfil que llega de fuera: se enseña antes de añadirlo.
    Receive {
        name: String,
        form: Box<Form>,
    },
}

impl Dialog {
    pub(super) fn create() -> Self {
        Self::Create {
            name: String::new(),
            template: 0,
        }
    }

    pub(super) fn import() -> Self {
        Self::Import {
            code: String::new(),
            error: None,
        }
    }
}

#[derive(Default)]
struct Answer {
    accepted: bool,
    /// Sustituye al diálogo actual.
    next: Option<Dialog>,
}

impl App {
    pub(super) fn open_dialog(&mut self, dialog: Dialog) {
        self.dialog = Some(dialog);
        self.dialog_opened = true;
    }

    fn receive(&self, name: &str, form: Form) -> Dialog {
        Dialog::Receive {
            name: self.data.unique_name(name),
            form: Box::new(form),
        }
    }

    fn read_code(&self, code: &str) -> Dialog {
        match share::read(code) {
            Ok((name, form)) => self.receive(&name, form),
            Err(error) => Dialog::Import {
                code: code.trim().chars().take(2000).collect(),
                error: Some(error.into()),
            },
        }
    }

    fn read_file(&self, file: &Path, name: &str) -> Dialog {
        match customrp::read(file) {
            Ok(form) => self.receive(name, form),
            Err(error) => Dialog::Import {
                code: String::new(),
                error: Some(format!("No se pudo importar: {error}.")),
            },
        }
    }

    pub(super) fn dropped_files(&mut self, ctx: &Context) {
        let file = ctx.input(|input| {
            let mut files = input.raw.dropped_files.iter();
            files.next().map(|file| file.path().to_path_buf())
        });
        if let Some(file) = file {
            let dialog = self.read_file(&file, &stem(&file));
            self.open_dialog(dialog);
        }
    }

    pub(super) fn dialogs(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let just_opened = std::mem::take(&mut self.dialog_opened);
        let mut answer = Answer::default();
        let mut cancelled = false;
        let frame = Frame::new()
            .fill(theme::PANEL)
            .stroke(Stroke::new(1.0, theme::LINE))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(24));
        let response = Modal::new(Id::unique("dialogo"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(480.0);
                let title = match &dialog {
                    Dialog::Create { .. } => "Nuevo perfil".to_owned(),
                    Dialog::Rename(_) => "Renombrar perfil".to_owned(),
                    Dialog::Remove => format!("¿Eliminar el perfil «{}»?", self.data.current),
                    Dialog::Import { .. } => "Importar un perfil".to_owned(),
                    Dialog::Receive { .. } => "¿Añadir este perfil?".to_owned(),
                };
                let title = ui.label(RichText::new(title).font(theme::bold(18.0)));
                ui.add_space(6.0);
                if !matches!(dialog, Dialog::Remove | Dialog::Import { .. }) {
                    ui.label(muted("Nombre"));
                }
                let mut valid = true;
                let action = match &mut dialog {
                    Dialog::Create { name, template } => {
                        valid =
                            self.name_input(ui, name, false, just_opened, title.id, &mut answer);
                        self.template_picker(ui, name, template);
                        "Crear perfil"
                    }
                    Dialog::Rename(name) => {
                        valid = self.name_input(ui, name, true, just_opened, title.id, &mut answer);
                        "Renombrar"
                    }
                    Dialog::Remove => {
                        let rules = self.settings.rules.iter();
                        let used = rules
                            .filter(|rule| rule.profile == self.data.current)
                            .count();
                        ui.label(RichText::new("No se puede deshacer.").color(theme::MUTED));
                        if used > 0 {
                            ui.label(muted("También se quitarán sus reglas automáticas."));
                        }
                        "Eliminar"
                    }
                    Dialog::Import { code, error } => {
                        answer.next = self.import_fields(ui, code, error.as_deref(), just_opened);
                        ""
                    }
                    Dialog::Receive { name, form } => {
                        valid = self.name_input(ui, name, false, false, title.id, &mut answer);
                        summary(ui, form);
                        "Añadir perfil"
                    }
                };
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !action.is_empty() {
                        answer.accepted |= ui.add_enabled(valid, primary(action)).clicked();
                    }
                    cancelled = ui.button("Cancelar").clicked();
                });
            });
        if let Some(next) = answer.next {
            self.open_dialog(next);
        } else if answer.accepted {
            self.accept(dialog);
        } else if !cancelled && !response.should_close() {
            self.dialog = Some(dialog);
        }
    }

    fn accept(&mut self, dialog: Dialog) {
        let old = self.data.current.clone();
        let rules = &mut self.settings.rules;
        let before = rules.clone();
        match dialog {
            Dialog::Create { name, template } => {
                let form = templates::all().into_iter().nth(template);
                let form = form.map(|(_, _, form)| form).unwrap_or_default();
                self.data.create(name.trim(), form);
            }
            Dialog::Receive { name, form } => self.data.create(name.trim(), *form),
            Dialog::Rename(name) => {
                self.data.rename(name.trim());
                if self.base_name == old {
                    self.base_name = self.data.current.clone();
                }
                for rule in rules.iter_mut().filter(|rule| rule.profile == old) {
                    rule.profile = self.data.current.clone();
                }
            }
            Dialog::Remove => {
                self.data.remove_current();
                rules.retain(|rule| rule.profile != old);
            }
            Dialog::Import { .. } => {}
        }
        let rules_changed = *rules != before;
        self.profile_changed();
        if rules_changed {
            self.save_failed |= self.settings.save(&self.folder).is_err();
        }
    }

    /// Devuelve si el nombre vale.
    fn name_input(
        &self,
        ui: &mut Ui,
        name: &mut String,
        renaming: bool,
        focus: bool,
        label: Id,
        answer: &mut Answer,
    ) -> bool {
        let input = ui.add(edit(name)).labelled_by(label);
        if focus {
            input.request_focus();
        }
        let error = self.data.name_error(name.trim(), renaming);
        if let (Some(error), false) = (error, name.is_empty()) {
            ui.label(RichText::new(error).small().color(theme::ERROR));
        }
        answer.accepted |= error.is_none()
            && input.lost_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Enter));
        error.is_none()
    }

    fn template_picker(&self, ui: &mut Ui, name: &mut String, template: &mut usize) {
        ui.add_space(4.0);
        ui.label(muted("Plantilla"));
        let list = templates::all();
        let before = *template;
        ui.columns(2, |columns| {
            for (index, (title, help, _)) in list.iter().enumerate() {
                if tile(&mut columns[index % 2], title, help, *template == index).clicked() {
                    *template = index;
                }
            }
        });
        // Propone el nombre de la plantilla mientras no se haya escrito otro.
        if *template != before
            && (name.is_empty() || *name == self.data.unique_name(list[before].0))
        {
            *name = match *template {
                0 => String::new(),
                index => self.data.unique_name(list[index].0),
            };
        }
    }

    fn import_fields(
        &self,
        ui: &mut Ui,
        code: &mut String,
        error: Option<&str>,
        focus: bool,
    ) -> Option<Dialog> {
        let mut next = None;
        ui.label(muted(
            "Desde CustomRP. También puedes arrastrar un archivo .crp a la ventana.",
        ));
        ui.horizontal(|ui| {
            if let Some(file) = &self.customrp
                && ui.button("Traer lo que tengo en CustomRP").clicked()
            {
                next = Some(self.read_file(file, "CustomRP"));
            }
            if ui.button("Elegir archivo .crp").clicked()
                && let Some(file) = rfd::FileDialog::new()
                    .add_filter("CustomRP", &["crp"])
                    .pick_file()
            {
                next = Some(self.read_file(&file, &stem(&file)));
            }
        });
        ui.add_space(6.0);
        let label = ui.label(muted("Con un código de Moonly Presence"));
        let input = ui
            .add(edit(code).hint_text(muted("Pega aquí el código")))
            .labelled_by(label.id);
        if focus {
            input.request_focus();
        }
        if ui
            .add_enabled(!code.trim().is_empty(), egui::Button::new("Ver perfil"))
            .clicked()
        {
            next = Some(self.read_code(code));
        }
        if let Some(error) = error {
            ui.label(RichText::new(error).small().color(theme::ERROR));
        }
        next
    }
}

fn stem(file: &Path) -> String {
    file.file_stem().map_or_else(
        || "Importado".into(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Contenido del perfil recibido, sin cargar ninguna de sus imágenes.
fn summary(ui: &mut Ui, form: &Form) {
    ui.label(muted(
        "Revisa sus textos y enlaces: es lo que verán los demás en tu perfil.",
    ));
    let kind = match form.kind {
        Kind::Playing => "Jugando",
        Kind::Listening => "Escuchando",
        Kind::Watching => "Viendo",
        Kind::Competing => "Compitiendo",
    };
    let rows = [
        ("Tipo", kind),
        ("Nombre", &form.name),
        ("Detalles", &form.details),
        ("Enlace de detalles", &form.details_url),
        ("Estado", &form.state),
        ("Enlace de estado", &form.state_url),
        ("Frases", &form.phrases),
        ("Imagen grande", &form.large_image),
        ("Texto de la grande", &form.large_text),
        ("Enlace de la grande", &form.large_url),
        ("Imagen pequeña", &form.small_image),
        ("Texto de la pequeña", &form.small_text),
        ("Enlace de la pequeña", &form.small_url),
        ("Primer botón", &form.button1_label),
        ("Enlace del primero", &form.button1_url),
        ("Segundo botón", &form.button2_label),
        ("Enlace del segundo", &form.button2_url),
    ];
    ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
        for (label, value) in rows {
            if !value.trim().is_empty() {
                let value: String = value.trim().chars().take(600).collect();
                ui.label(muted(label));
                ui.add(egui::Label::new(value).wrap());
            }
        }
    });
}
