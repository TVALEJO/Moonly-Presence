//! Ventana principal.
use crate::activity::{self, Errors, Field, Times, now_ms};
use crate::cloak::Cloak;
use crate::images::{Images, Preview};
use crate::model::{Display, Form, Kind, Profiles, TimeMode};
use crate::service::{Link, Service, Status};
use crate::settings::Settings;
use crate::updater::{self, Update, Updater};
use crate::{install, store, theme};
use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, ComboBox, Context, CornerRadius, Frame, Id, Layout,
    Margin, Modal, Panel, Rect, Response, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui,
    UiBuilder, Vec2, ViewportCommand, vec2,
};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const SAVE_DELAY: Duration = Duration::from_millis(400);
const PORTAL: &str = "https://discord.com/developers/applications";

/// Avisos de la bandeja y de otras instancias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum External {
    Show,
    Quit,
}

enum Dialog {
    Create(String),
    Rename(String),
    Remove,
}

pub struct App {
    folder: PathBuf,
    data: Profiles,
    settings: Settings,
    settings_open: bool,
    /// Último formulario enviado a Discord.
    sent: Option<Form>,
    errors: Errors,
    /// Primer campo incorrecto, para llevar allí el cursor.
    focus: Option<Field>,
    dialog: Option<Dialog>,
    dialog_opened: bool,
    dirty_since: Option<Instant>,
    save_failed: bool,
    images: Images,
    service: Option<Service>,
    updater: Updater,
    update_error: Option<String>,
    auto_start: bool,
    installed: bool,
    hidden: bool,
    cloak: Option<Cloak>,
    painted: bool,
    app_started_at: i64,
    external: Receiver<External>,
    /// Mantiene el icono de la bandeja mientras vive la app.
    tray: Option<Box<dyn std::any::Any>>,
}

pub struct Start {
    pub folder: PathBuf,
    pub settings: Settings,
    pub hidden: bool,
    /// Presente si arranca oculta.
    pub cloak: Option<Cloak>,
    pub connect: bool,
    pub installed: bool,
    pub external: Receiver<External>,
    pub tray: Option<Box<dyn std::any::Any>>,
}

impl App {
    pub fn new(ctx: &Context, start: Start) -> Self {
        theme::apply(ctx);
        let folder = start.folder;
        let app_started_at = now_ms();
        let repaint = || {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        let mut app = Self {
            data: store::load(&folder),
            folder,
            settings: start.settings,
            settings_open: false,
            sent: None,
            errors: Errors::new(),
            focus: None,
            dialog: None,
            dialog_opened: false,
            dirty_since: None,
            save_failed: false,
            images: Images::default(),
            service: Some(Service::start(app_started_at, repaint())),
            updater: if start.installed {
                Updater::start(repaint())
            } else {
                Updater::disabled()
            },
            update_error: None,
            auto_start: start.installed && install::auto_start(),
            installed: start.installed,
            hidden: start.hidden,
            cloak: start.cloak,
            painted: false,
            app_started_at,
            external: start.external,
            tray: start.tray,
        };
        app.save();
        if start.connect {
            app.connect();
            // Si falta algún dato, se abre la ventana para corregirlo.
            if !app.errors.is_empty() {
                app.show_window(ctx);
            }
        }
        app
    }

    fn status(&self) -> Status {
        self.service
            .as_ref()
            .map(Service::status)
            .unwrap_or_default()
    }

    fn save(&mut self) {
        self.dirty_since = None;
        self.save_failed = store::save(&self.folder, &self.data).is_err();
    }

    fn connect(&mut self) {
        let now = now_ms();
        let times = Times {
            now,
            connected_at: now,
            app_started_at: self.app_started_at,
        };
        self.errors = activity::build(self.data.form(), times)
            .err()
            .unwrap_or_default();
        self.focus = self.errors.keys().next().copied();
        if let (true, Some(service)) = (self.errors.is_empty(), &self.service) {
            let form = self.settings.outgoing(self.data.form());
            self.sent = Some(self.data.form().clone());
            if matches!(service.status().link, Link::On { .. }) {
                service.update(form)
            } else {
                service.connect(form)
            }
        }
    }

    fn show_window(&mut self, ctx: &Context) {
        self.hidden = false;
        self.cloak = None;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn quit(&mut self) -> ! {
        self.save();
        // Se cierran por orden: así Discord retira la presencia y el icono desaparece.
        self.service = None;
        self.tray = None;
        std::process::exit(0)
    }

    fn apply_update(&mut self, file: &std::path::Path) {
        let args: &[&str] = match (self.status().wanted(), self.hidden) {
            (true, true) => &[install::HIDDEN],
            (true, false) => &[install::CONNECT],
            (false, true) => &[install::TRAY],
            (false, false) => &[],
        };
        match install::apply_update(file, args) {
            Ok(()) => self.quit(),
            Err(error) => self.update_error = Some(format!("No se pudo actualizar: {error}")),
        }
    }

    /// Se ejecuta también con la ventana oculta.
    pub fn background(&mut self, ctx: &Context) {
        if self.cloak.is_some() && self.painted {
            if ctx.input(|input| input.viewport().visible()) == Some(false) {
                self.cloak = None;
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                ctx.request_repaint();
            }
        }
        while let Ok(event) = self.external.try_recv() {
            match event {
                External::Show => self.show_window(ctx),
                External::Quit => self.quit(),
            }
        }
        if !self.hidden && ctx.input(|input| input.viewport().close_requested()) {
            if !self.settings.close_to_tray {
                self.quit();
            }
            self.save();
            self.hidden = true;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        if let Some(since) = self.dirty_since {
            match SAVE_DELAY.checked_sub(since.elapsed()) {
                Some(left) => ctx.request_repaint_after(left),
                None => self.save(),
            }
        }
        // En la bandeja se actualiza sola, sin molestar a nadie.
        if self.hidden
            && self.settings.auto_update
            && self.update_error.is_none()
            && let Update::Ready { version, file } = self.updater.state()
            && updater::first_attempt(&version)
        {
            self.apply_update(&file);
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.painted = true;
        let status = self.status();
        Panel::bottom("conexion")
            .frame(
                Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(Margin::symmetric(26, 12)),
            )
            .show(ui, |ui| self.connection_bar(ui, &status));
        Panel::right("lateral")
            .exact_size(330.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(Margin::same(20)),
            )
            .show(ui, |ui| self.side(ui, &status));
        Panel::top("perfiles")
            .frame(
                Frame::new()
                    .fill(theme::BACKGROUND)
                    .inner_margin(Margin::symmetric(26, 14)),
            )
            .show(ui, |ui| self.profile_bar(ui));
        CentralPanel::default()
            .frame(Frame::new().fill(theme::BACKGROUND))
            .show(ui, |ui| {
                if self.settings_open {
                    ScrollArea::vertical()
                        .id_salt("ajustes")
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            Frame::new()
                                .inner_margin(Margin::symmetric(26, 18))
                                .show(ui, |ui| self.settings_page(ui));
                        });
                    return;
                }
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(26, 18))
                        .show(ui, |ui| {
                            let before = self.data.form().clone();
                            let fixed_kind = self.settings.top_priority;
                            form(
                                ui,
                                self.data.form_mut(),
                                &self.errors,
                                &mut self.focus,
                                fixed_kind,
                            );
                            if *self.data.form() != before {
                                self.dirty_since = Some(Instant::now());
                                // Los avisos se revisan mientras se corrige, sin añadir otros nuevos.
                                let now = now_ms();
                                let times = Times {
                                    now,
                                    connected_at: now,
                                    app_started_at: self.app_started_at,
                                };
                                let current = activity::build(self.data.form(), times)
                                    .err()
                                    .unwrap_or_default();
                                self.errors.retain(|field, _| current.contains_key(field));
                            }
                        });
                });
            });
        self.dialogs(ui.ctx());
        // El contador de la vista previa avanza cada segundo.
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }

    fn profile_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if self.settings_open {
                if ui.button("Volver").clicked() {
                    self.settings_open = false;
                }
                ui.label(RichText::new("Ajustes").font(theme::bold(16.0)));
                return;
            }
            let label = ui.label("Perfil");
            let buttons = 390.0;
            let mut selected = self.data.current.clone();
            ComboBox::from_id_salt("perfil")
                .width((ui.available_width() - buttons).max(120.0))
                .selected_text(&selected)
                .truncate()
                .show_ui(ui, |ui| {
                    for name in self.data.profiles.keys() {
                        ui.selectable_value(&mut selected, name.clone(), name);
                    }
                })
                .response
                .labelled_by(label.id);
            if selected != self.data.current {
                self.data.current = selected;
                self.profile_changed();
            }
            if ui.button("Nuevo").clicked() {
                self.open_dialog(Dialog::Create(String::new()));
            }
            if ui.button("Renombrar").clicked() {
                self.open_dialog(Dialog::Rename(self.data.current.clone()));
            }
            if ui
                .add_enabled(self.data.profiles.len() > 1, Button::new("Eliminar"))
                .clicked()
            {
                self.open_dialog(Dialog::Remove);
            }
            if ui.button("Ajustes").clicked() {
                self.settings_open = true;
            }
        });
    }

    fn profile_changed(&mut self) {
        self.errors.clear();
        self.save();
    }

    fn open_dialog(&mut self, dialog: Dialog) {
        self.dialog = Some(dialog);
        self.dialog_opened = true;
    }

    fn dialogs(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let just_opened = std::mem::take(&mut self.dialog_opened);
        let mut accepted = false;
        let mut cancelled = false;
        let frame = Frame::new()
            .fill(theme::PANEL)
            .stroke(Stroke::new(1.0, theme::LINE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(20));
        let response = Modal::new(Id::unique("dialogo"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                let (title, action, renaming) = match &dialog {
                    Dialog::Create(_) => {
                        ("Nombre del perfil nuevo".to_owned(), "Crear perfil", false)
                    }
                    Dialog::Rename(_) => ("Nuevo nombre del perfil".to_owned(), "Renombrar", true),
                    Dialog::Remove => (
                        format!("¿Eliminar el perfil «{}»?", self.data.current),
                        "Eliminar",
                        false,
                    ),
                };
                let title = ui.label(RichText::new(title).font(theme::bold(15.0)));
                let mut valid = true;
                match &mut dialog {
                    Dialog::Create(name) | Dialog::Rename(name) => {
                        let input = ui.add(edit(name)).labelled_by(title.id);
                        if just_opened {
                            input.request_focus();
                        }
                        let error = self.data.name_error(name.trim(), renaming);
                        valid = error.is_none();
                        if let (Some(error), false) = (error, name.is_empty()) {
                            ui.label(RichText::new(error).small().color(theme::ERROR));
                        }
                        accepted = valid
                            && input.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    }
                    Dialog::Remove => {
                        ui.label(RichText::new("No se puede deshacer.").color(theme::MUTED));
                    }
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    accepted |= ui.add_enabled(valid, primary(action)).clicked();
                    cancelled = ui.button("Cancelar").clicked();
                });
            });
        if accepted {
            match &dialog {
                Dialog::Create(name) => self.data.create(name.trim()),
                Dialog::Rename(name) => self.data.rename(name.trim()),
                Dialog::Remove => self.data.remove_current(),
            }
            self.profile_changed();
        } else if !cancelled && !response.should_close() {
            self.dialog = Some(dialog);
        }
    }

    fn side(&mut self, ui: &mut Ui, status: &Status) {
        ui.heading("Vista previa");
        ui.add_space(4.0);
        self.card(ui, status);
        ui.label(muted("Aproximada: Discord puede mostrarla algo distinta."));
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| self.version(ui));
    }

    /// Estado y botones, siempre a la vista en la parte inferior.
    fn connection_bar(&mut self, ui: &mut Ui, status: &Status) {
        let (color, text) = match &status.link {
            Link::Off => (theme::MUTED, "Desconectado".to_owned()),
            Link::Connecting => (theme::WAIT, "Conectando…".to_owned()),
            Link::Retrying => (
                theme::WAIT,
                "Sin conexión. Reintento cada 10 segundos.".to_owned(),
            ),
            Link::On { user, .. } => (theme::OK, format!("Conectado como {user}")),
        };
        let connected = matches!(status.link, Link::On { .. });
        // Altura fija: si ocupara todo el espacio libre, el panel crecería sin parar.
        let row = vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            // Se resalta la acción que toca en cada momento.
            let button = |text, main| {
                if main {
                    primary(text)
                } else {
                    Button::new(text)
                }
            };
            if ui
                .add_enabled(connected, button("Actualizar presencia", connected))
                .clicked()
            {
                self.save();
                self.connect();
            }
            if ui
                .add_enabled(status.wanted(), Button::new("Desconectar"))
                .clicked()
                && let Some(service) = &self.service
            {
                service.disconnect();
            }
            if ui
                .add_enabled(!status.wanted(), button("Conectar", !status.wanted()))
                .clicked()
            {
                self.save();
                self.connect();
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.5, color);
                ui.add(egui::Label::new(text).truncate());
            });
        });
        let failures = [
            status.error.as_deref(),
            self.save_failed
                .then_some("No se pudieron guardar los datos en el disco."),
            self.update_error.as_deref(),
        ];
        for error in failures.into_iter().flatten() {
            ui.label(RichText::new(error).small().color(theme::ERROR));
        }
    }

    fn settings_page(&mut self, ui: &mut Ui) {
        let before = self.settings.clone();
        let settings = &mut self.settings;
        ui.heading("Prioridad");
        option(
            ui,
            &mut settings.top_priority,
            "Prioridad máxima sobre los juegos",
            "Tu presencia se queda por encima de cualquier juego o launcher. Para conseguirlo, Discord la muestra como «Compitiendo».",
        );
        section(ui, "Ventana e inicio");
        option(
            ui,
            &mut settings.close_to_tray,
            "Al cerrar, seguir en la bandeja",
            "Si lo desactivas, la X cierra la app del todo y tu presencia desaparece.",
        );
        option(
            ui,
            &mut settings.connect_on_open,
            "Conectar al abrir la app",
            "Activa el último perfil que usaste.",
        );
        ui.add_enabled_ui(self.installed, |ui| {
            let help = if self.installed {
                "Arranca en la bandeja y activa el último perfil que usaste."
            } else {
                "Disponible cuando la app está instalada."
            };
            if option(ui, &mut self.auto_start, "Iniciar con Windows", help) {
                let _ = install::set_auto_start(self.auto_start);
                self.auto_start = install::auto_start();
            }
        });
        section(ui, "Actualizaciones");
        option(
            ui,
            &mut settings.auto_update,
            "Instalar las actualizaciones automáticamente",
            "Se instalan mientras la app está en la bandeja. Si lo desactivas, te avisará con un botón.",
        );

        if self.settings != before {
            self.save_failed = self.settings.save(&self.folder).is_err();
            // El cambio de prioridad se nota al momento, sin enviar cambios a medio escribir.
            if self.settings.top_priority != before.top_priority
                && let (Some(sent), Some(service)) = (&self.sent, &self.service)
                && service.status().wanted()
            {
                service.update(self.settings.outgoing(sent));
            }
        }
    }

    fn version(&mut self, ui: &mut Ui) {
        match self.updater.state() {
            Update::None => {
                ui.label(muted(&format!("Versión {}", install::VERSION)));
            }
            Update::Downloading(version) => {
                ui.label(muted(&format!("Descargando la versión {version}…")));
            }
            Update::Ready { version, file } => {
                let width = vec2(ui.available_width(), 36.0);
                if ui
                    .add_sized(width, Button::new("Reiniciar y actualizar"))
                    .clicked()
                {
                    let _ = updater::first_attempt(&version);
                    self.apply_update(&file);
                }
                ui.label(muted(&format!("La versión {version} está lista.")));
            }
        }
    }

    // ---------- Vista previa ----------

    fn card(&mut self, ui: &mut Ui, status: &Status) {
        let form = self.data.form().clone();
        let (large, small) = (form.large_image.trim(), form.small_image.trim());
        self.images.refresh(ui.ctx(), &[large, small]);
        let kind = match self.settings.kind(&form) {
            Kind::Playing => "Jugando",
            Kind::Listening => "Escuchando",
            Kind::Watching => "Viendo",
            Kind::Competing => "Compitiendo",
        };
        Frame::new()
            .fill(theme::CARD)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(kind).font(theme::bold(12.5)));
                ui.horizontal_top(|ui| {
                    if !large.is_empty() || !small.is_empty() {
                        let (area, _) = ui.allocate_exact_size(Vec2::splat(76.0), Sense::hover());
                        let big = Rect::from_min_size(area.min, Vec2::splat(72.0));
                        self.picture(ui, large, big, 8);
                        if !small.is_empty() {
                            let badge = Rect::from_min_max(area.max - Vec2::splat(26.0), area.max);
                            ui.painter()
                                .circle_filled(badge.center(), 16.0, theme::CARD);
                            self.picture(ui, small, badge, 13);
                        }
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let mut line = |text: RichText| ui.add(egui::Label::new(text).truncate());
                        let name = if form.name.trim().is_empty() {
                            "Nombre de tu app"
                        } else {
                            form.name.trim()
                        };
                        line(RichText::new(name).font(theme::bold(14.0)));
                        let party = match (form.party_size.trim(), form.party_max.trim()) {
                            ("" | "0", _) | (_, "" | "0") => String::new(),
                            (size, max) => format!("({size} de {max})"),
                        };
                        let state = format!("{} {party}", form.state.trim());
                        for text in [form.details.trim(), state.trim()] {
                            if !text.is_empty() {
                                line(RichText::new(text).size(13.0));
                            }
                        }
                        if let Some(time) = self.time_text(&form, status) {
                            line(RichText::new(time).size(13.0).color(theme::OK));
                        }
                    });
                });
                for label in [form.button1_label.trim(), form.button2_label.trim()] {
                    if !label.is_empty() {
                        Frame::new()
                            .fill(theme::CARD_RAISED)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(6))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.label(RichText::new(label).size(13.0))
                                });
                            });
                    }
                }
            });
    }

    /// Dibuja la imagen si es un enlace; si es el nombre de un recurso, muestra el nombre.
    fn picture(&mut self, ui: &mut Ui, value: &str, area: Rect, radius: u8) {
        let radius = CornerRadius::same(radius);
        let is_link = value.starts_with("https://") || value.starts_with("http://");
        let text = if is_link {
            match self.images.get(ui.ctx(), value) {
                Preview::Ready(texture) => {
                    egui::Image::new((texture.id(), area.size()))
                        .corner_radius(radius)
                        .paint_at(ui, area);
                    return;
                }
                Preview::Failed => "No carga",
                Preview::Waiting(_) | Preview::Loading => "…",
            }
        } else {
            value
        };
        ui.painter().rect_filled(area, radius, theme::CARD_RAISED);
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(area.shrink(3.0))
                .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
        );
        inner.set_clip_rect(area.intersect(ui.clip_rect()));
        inner.add(egui::Label::new(RichText::new(text).size(11.0)).truncate());
    }

    fn time_text(&self, form: &Form, status: &Status) -> Option<String> {
        let now = now_ms();
        if form.time_mode == TimeMode::Custom {
            return match (
                activity::parse_local(&form.time_start),
                activity::parse_local(&form.time_end),
            ) {
                (_, Some(end)) => Some(format!("Quedan {}", clock(end - now))),
                (Some(start), None) => Some(clock(now - start)),
                (None, None) => None,
            };
        }
        let connected_at = if let Link::On { since, .. } = status.link {
            since
        } else {
            now
        };
        let start = match form.time_mode {
            TimeMode::Update => status.updated_at.unwrap_or(now),
            mode => activity::start_time(
                mode,
                Times {
                    now,
                    connected_at,
                    app_started_at: self.app_started_at,
                },
            )?,
        };
        Some(clock(now - start))
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.background(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

fn clock(ms: i64) -> String {
    let total = (ms / 1000).max(0);
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn muted(text: &str) -> RichText {
    RichText::new(text).small().color(theme::MUTED)
}

fn primary(text: &str) -> Button<'_> {
    Button::new(
        RichText::new(text)
            .font(theme::bold(14.0))
            .color(Color32::WHITE),
    )
    .fill(theme::ACCENT)
}

fn edit(text: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(text)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(10, 8))
}

// ---------- Formulario ----------

struct Fields<'a> {
    errors: &'a Errors,
    focus: &'a mut Option<Field>,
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
        let label = ui.label(muted(label));
        let error = self.errors.get(&field);
        let input = ui
            .scope(|ui| {
                if error.is_some() {
                    let widgets = &mut ui.visuals_mut().widgets;
                    widgets.inactive.bg_stroke.color = theme::ERROR;
                    widgets.hovered.bg_stroke.color = theme::ERROR;
                }
                ui.add(edit(value).hint_text(muted(hint)))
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
        ui.add_space(4.0);
    }
}

fn select<T: PartialEq + Copy>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
) -> Response {
    let label_response = ui.label(muted(label));
    let text = options
        .iter()
        .find(|(option, _)| option == value)
        .map_or("", |(_, text)| text);
    let response = ComboBox::from_id_salt(label)
        .width(ui.available_width())
        .selected_text(text)
        .show_ui(ui, |ui| {
            for (option, text) in options {
                ui.selectable_value(value, *option, *text);
            }
        })
        .response
        .labelled_by(label_response.id);
    ui.add_space(4.0);
    response
}

/// Casilla con una explicación debajo. Devuelve si ha cambiado.
fn option(ui: &mut Ui, value: &mut bool, label: &str, help: &str) -> bool {
    let changed = ui.checkbox(value, label).changed();
    let indent = Margin {
        left: 24,
        ..Margin::ZERO
    };
    Frame::new()
        .inner_margin(indent)
        .show(ui, |ui| ui.add(egui::Label::new(muted(help)).wrap()));
    ui.add_space(8.0);
    changed
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
    ui.heading(title);
}

fn form(ui: &mut Ui, f: &mut Form, errors: &Errors, focus: &mut Option<Field>, fixed_kind: bool) {
    let mut fields = Fields { errors, focus };
    ui.heading("Aplicación");
    fields.text(ui, "ID de aplicación", Field::ClientId, &mut f.client_id);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(muted("Es el «Application ID» de tu app en el "));
        ui.hyperlink_to(
            RichText::new("portal de Discord")
                .small()
                .color(ui.visuals().hyperlink_color),
            PORTAL,
        );
        ui.label(muted("."));
    });

    section(ui, "Actividad");
    ui.columns(2, |c| {
        // Con la prioridad máxima se enseña el tipo real, sin perder el elegido.
        let mut competing = Kind::Competing;
        c[0].add_enabled_ui(!fixed_kind, |ui| {
            select(
                ui,
                "Tipo",
                if fixed_kind {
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
        if fixed_kind {
            c[0].label(muted(
                "Fijado por la prioridad máxima. Se cambia en Ajustes.",
            ));
        }
        select(
            &mut c[1],
            "Texto junto a tu nombre",
            &mut f.display,
            &[
                (Display::Name, "Nombre"),
                (Display::Details, "Detalles"),
                (Display::State, "Estado"),
            ],
        );
    });
    fields.text(ui, "Nombre", Field::Name, &mut f.name);
    ui.columns(2, |c| {
        fields.text(&mut c[0], "Detalles", Field::Details, &mut f.details);
        fields.text(
            &mut c[1],
            "Enlace de detalles",
            Field::DetailsUrl,
            &mut f.details_url,
        );
    });
    ui.columns(2, |c| {
        fields.text(&mut c[0], "Estado", Field::State, &mut f.state);
        fields.text(
            &mut c[1],
            "Enlace de estado",
            Field::StateUrl,
            &mut f.state_url,
        );
    });
    ui.columns(2, |c| {
        fields.text(
            &mut c[0],
            "Personas en el grupo",
            Field::PartySize,
            &mut f.party_size,
        );
        fields.text(
            &mut c[1],
            "Máximo del grupo",
            Field::PartyMax,
            &mut f.party_max,
        );
    });

    section(ui, "Tiempo");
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
        ui.columns(2, |c| {
            fields.hinted(
                &mut c[0],
                "Inicio",
                Field::TimeStart,
                &mut f.time_start,
                "2026-12-31 18:30",
            );
            fields.hinted(
                &mut c[1],
                "Final",
                Field::TimeEnd,
                &mut f.time_end,
                "2026-12-31 20:00",
            );
        });
    }

    section(ui, "Imágenes");
    ui.label(muted(
        "Usa el enlace de una imagen o el nombre de un recurso subido a tu app de Discord.",
    ));
    ui.columns(2, |c| {
        fields.text(
            &mut c[0],
            "Imagen grande",
            Field::LargeImage,
            &mut f.large_image,
        );
        fields.text(
            &mut c[0],
            "Texto de la grande",
            Field::LargeText,
            &mut f.large_text,
        );
        fields.text(
            &mut c[0],
            "Enlace de la grande",
            Field::LargeUrl,
            &mut f.large_url,
        );
        fields.text(
            &mut c[1],
            "Imagen pequeña",
            Field::SmallImage,
            &mut f.small_image,
        );
        fields.text(
            &mut c[1],
            "Texto de la pequeña",
            Field::SmallText,
            &mut f.small_text,
        );
        fields.text(
            &mut c[1],
            "Enlace de la pequeña",
            Field::SmallUrl,
            &mut f.small_url,
        );
    });

    section(ui, "Botones");
    ui.columns(2, |c| {
        fields.text(
            &mut c[0],
            "Texto del primero",
            Field::Button1Label,
            &mut f.button1_label,
        );
        fields.text(
            &mut c[0],
            "Enlace del primero",
            Field::Button1Url,
            &mut f.button1_url,
        );
        fields.text(
            &mut c[1],
            "Texto del segundo",
            Field::Button2Label,
            &mut f.button2_label,
        );
        fields.text(
            &mut c[1],
            "Enlace del segundo",
            Field::Button2Url,
            &mut f.button2_url,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// El primer fotograma solo carga las fuentes; la app se crea en el segundo.
    fn harness(folder: PathBuf) -> Harness<'static, Option<App>> {
        let mut ready = false;
        let mut harness = Harness::builder()
            .with_size(vec2(1040.0, 1500.0))
            .build_ui_state(
                move |ui, app: &mut Option<App>| {
                    if !std::mem::replace(&mut ready, true) {
                        theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let app = app.get_or_insert_with(|| {
                        let (_, external) = std::sync::mpsc::channel();
                        let folder = folder.clone();
                        App::new(
                            ui.ctx(),
                            Start {
                                settings: Settings::load(&folder),
                                folder,
                                hidden: false,
                                cloak: None,
                                connect: false,
                                installed: false,
                                external,
                                tray: None,
                            },
                        )
                    });
                    app.background(ui.ctx());
                    app.show(ui);
                },
                None,
            );
        harness.run_steps(4);
        harness
    }

    fn temp(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("moonly-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn wrong_id_is_explained_and_not_sent() {
        let folder = temp("id");
        let mut h = harness(folder.clone());
        h.get_by_label("Conectar").click();
        h.run_steps(4);
        let message = "El ID son entre 17 y 20 números.";
        h.get_by_label(message);
        let app = h.state().as_ref().unwrap();
        assert_eq!(app.status(), Status::default());

        // El campo tiene el cursor: al corregirlo desaparece el aviso y se guarda.
        h.event(egui::Event::Text("123456789012345678".into()));
        h.run_steps(4);
        assert!(h.query_by_label(message).is_none());
        std::thread::sleep(SAVE_DELAY);
        h.run_steps(2);
        assert_eq!(store::load(&folder).form().client_id, "123456789012345678");
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn settings_are_saved_and_the_buttons_stay_visible() {
        let folder = temp("ajustes");
        let mut h = harness(folder.clone());
        for label in ["Conectar", "Desconectar", "Actualizar presencia"] {
            h.get_by_label(label);
        }
        h.get_by_label("Compitiendo");
        h.get_by_label("Ajustes").click();
        h.run_steps(4);
        h.get_by_label("Al cerrar, seguir en la bandeja").click();
        h.run_steps(2);
        h.get_by_label("Prioridad máxima sobre los juegos").click();
        h.run_steps(2);
        let expected = Settings {
            close_to_tray: false,
            top_priority: false,
            ..Settings::default()
        };
        assert_eq!(Settings::load(&folder), expected);
        h.get_by_label("Conectar");
        h.get_by_label("Jugando");
        h.get_by_label("Volver").click();
        h.run_steps(4);
        h.get_by_label("Perfil");
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn errors_do_not_push_the_buttons_away() {
        let folder = temp("errores");
        let mut h = harness(folder.clone());
        let before = h.get_by_label("Conectar").rect();
        h.state_mut().as_mut().unwrap().update_error = Some("Un error".into());
        h.run_steps(30);
        h.get_by_label("Un error");
        let after = h.get_by_label("Conectar").rect();
        assert!(
            (before.top() - after.top()).abs() < 40.0,
            "{before:?} -> {after:?}"
        );
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn creates_and_removes_a_profile() {
        let folder = temp("perfiles");
        let mut h = harness(folder.clone());
        h.get_by_label("Nuevo").click();
        h.run_steps(4);
        h.event(egui::Event::Text("Juegos".into()));
        h.run_steps(3);
        h.get_by_label("Crear perfil").click();
        h.run_steps(4);
        assert_eq!(store::load(&folder).current, "Juegos");

        h.get_by_label("Eliminar").click();
        h.run_steps(4);
        h.get_by_label("¿Eliminar el perfil «Juegos»?");
        h.get_all_by_label("Eliminar").last().unwrap().click();
        h.run_steps(4);
        assert_eq!(store::load(&folder).profiles.len(), 1);
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn formats_time() {
        assert_eq!(
            [clock(-5), clock(65_000), clock(3_661_000)],
            ["0:00", "1:05", "1:01:01"]
        );
    }
}
