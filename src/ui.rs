//! Ventana principal.
mod auto;
mod dialogs;
mod form;
mod preview;
mod widgets;

use crate::activity::{self, Errors, Field, Times, now_ms};
use crate::cloak::Cloak;
use crate::images::Images;
use crate::live::Sampler;
use crate::model::{Form, Profiles};
use crate::service::{Link, Service, Status};
use crate::settings::Settings;
use crate::sky::Sky;
use crate::updater::{self, Update, Updater};
use crate::{customrp, install, share, store, theme};
use auto::Live;
use dialogs::Dialog;
use eframe::egui::{
    self, Align, Button, CentralPanel, Context, CornerRadius, Frame, Layout, Margin, Panel, Pos2,
    Rect, RichText, ScrollArea, Sense, Stroke, TextureHandle, Ui, UiBuilder, Vec2, ViewportCommand,
    pos2, vec2,
};
use form::{Caret, Fields, Section};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use widgets::{chip, heading, icon, icon_button, moon, muted, option, page, primary, section, tab};

/// Ancho de la columna del cielo.
const SIDE: f32 = 370.0;
const SAVE_DELAY: Duration = Duration::from_millis(400);

/// Avisos de la bandeja y de otras instancias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum External {
    Show,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Page {
    Profile,
    Automatic,
    Settings,
}

pub struct App {
    folder: PathBuf,
    data: Profiles,
    settings: Settings,
    page: Page,
    section: Section,
    caret: Option<Caret>,
    logo: Option<TextureHandle>,
    sky: Sky,
    /// Centro y radio de la luna que enmarca tu avatar.
    moon: (Pos2, f32),
    /// Hay que llevar a la vista el perfil elegido.
    reveal: bool,
    /// Nombre del perfil que conectó la persona.
    base_name: String,
    /// Perfil que conectó la persona; vuelve cuando no manda ninguna regla.
    base: Option<Form>,
    live: Option<Live>,
    sampler: Sampler,
    /// Programas con ventana, para elegirlos en una regla.
    programs: Vec<String>,
    /// Configuración de CustomRP, si está en este equipo.
    customrp: Option<PathBuf>,
    notice: Option<(String, Instant)>,
    opened: Instant,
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
            page: Page::Profile,
            section: Section::Texts,
            caret: None,
            logo: logo(ctx),
            sky: Sky::new(),
            moon: (pos2(SIDE / 2.0, 200.0), 96.0),
            reveal: true,
            base_name: String::new(),
            base: None,
            live: None,
            sampler: Sampler::start(repaint()),
            programs: Vec::new(),
            customrp: customrp::installed(),
            notice: None,
            opened: Instant::now(),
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
        // Lo primero que hace falta es el ID.
        if app.data.form().client_id.trim().is_empty() {
            app.section = Section::Discord;
        }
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
        self.errors = self.check(self.data.form(), now_ms());
        self.focus = self.errors.keys().next().copied();
        if self.errors.is_empty() {
            self.activate();
        } else {
            self.page = Page::Profile;
            if let Some(field) = self.focus {
                self.section = Section::of(field);
            }
        }
    }

    fn check(&self, form: &Form, now: i64) -> Errors {
        let times = Times {
            now,
            updated_at: now,
            connected_at: now,
            app_started_at: self.app_started_at,
        };
        activity::build(form, times).err().unwrap_or_default()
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
        self.automate(ctx);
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
        self.dropped_files(ui.ctx());
        let status = self.status();
        self.paint_sky(ui, &status);
        let clear = |x, y| Frame::new().inner_margin(Margin::symmetric(x, y));
        Panel::top("cabecera")
            .show_separator_line(false)
            .frame(clear(20, 12))
            .show(ui, |ui| self.header(ui));
        Panel::left("cielo")
            .exact_size(SIDE)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin {
                left: 20,
                right: 0,
                top: 4,
                bottom: 20,
            }))
            .show(ui, |ui| self.side(ui, &status));
        CentralPanel::default()
            .frame(Frame::new().inner_margin(Margin {
                left: 20,
                right: 20,
                top: 4,
                bottom: 20,
            }))
            .show(ui, |ui| {
                Frame::new()
                    .fill(theme::GLASS)
                    .corner_radius(CornerRadius::same(18))
                    .show(ui, |ui| self.sheet(ui, &status));
            });
        self.dialogs(ui.ctx());
        self.toast(ui.ctx());
        // El contador de la vista previa avanza cada segundo.
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }

    /// Perfil que se ve ahora en Discord.
    fn in_use(&self, status: &Status) -> Option<&str> {
        if !status.wanted() {
            return None;
        }
        Some(
            self.active_rule()
                .map_or(self.base_name.as_str(), |(rule, _)| rule.profile.as_str()),
        )
    }

    fn paint_sky(&mut self, ui: &Ui, status: &Status) {
        let area = ui.max_rect();
        let light = match status.link {
            Link::Off => 0.0,
            Link::Retrying => 0.15,
            Link::Connecting => 0.5,
            Link::On { .. } => 1.0,
        };
        self.sky.paint(ui, area, self.moon, light);
    }

    /// Logo, nombre y versión en el centro; las páginas, a la derecha.
    fn header(&mut self, ui: &mut Ui) {
        let row = vec2(ui.available_width(), 52.0);
        let (area, _) = ui.allocate_exact_size(row, Sense::hover());
        let mut right = ui.new_child(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::right_to_left(Align::Center)),
        );
        for (target, sign, color, text) in [
            (Page::Settings, icon::SETTINGS, theme::VIOLET, "Ajustes"),
            (Page::Automatic, icon::AUTOMATIC, theme::AMBER, "Automático"),
        ] {
            if page(&mut right, sign, color, text, self.page == target).clicked() {
                self.page = target;
            }
        }
        let mut left = ui.new_child(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let version = self.version(&mut left);

        let painter = ui.painter();
        let name = painter.layout_no_wrap(install::NAME.into(), theme::bold(17.0), theme::TEXT);
        let small = egui::FontId::proportional(12.5);
        let version = painter.layout_no_wrap(version, small, theme::SOFT);
        let text = name.size().x.max(version.size().x);
        let left = area.center().x - (text + 54.0) / 2.0;
        if let Some(logo) = &self.logo {
            let place =
                Rect::from_center_size(pos2(left + 21.0, area.center().y), Vec2::splat(42.0));
            egui::Image::new((logo.id(), place.size())).paint_at(ui, place);
        }
        let top = area.center().y - (name.size().y + version.size().y) / 2.0;
        let below = top + name.size().y;
        painter.galley(pos2(left + 54.0, top), name, theme::TEXT);
        painter.galley(pos2(left + 54.0, below), version, theme::SOFT);
    }

    /// Columna abierta al cielo: lo que ven los demás y los botones de conexión.
    fn side(&mut self, ui: &mut Ui, status: &Status) {
        Panel::bottom("conexion")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(theme::GLASS)
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::same(16)),
            )
            .show(ui, |ui| self.connection_bar(ui, status));
        ScrollArea::vertical()
            .id_salt("vista previa")
            .auto_shrink(false)
            .show(ui, |ui| self.previews(ui, status));
    }

    /// Hoja de trabajo: perfiles arriba y debajo la página elegida.
    fn sheet(&mut self, ui: &mut Ui, status: &Status) {
        ui.set_min_size(ui.available_size());
        Frame::new()
            .inner_margin(Margin {
                left: 16,
                right: 16,
                top: 14,
                bottom: 10,
            })
            .show(ui, |ui| {
                self.profiles(ui, status);
                if self.page == Page::Profile {
                    ui.add_space(4.0);
                    self.tabs(ui);
                }
            });
        ScrollArea::vertical()
            .id_salt((self.page, self.section))
            .auto_shrink(false)
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin {
                        left: 20,
                        right: 20,
                        top: 6,
                        bottom: 18,
                    })
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(860.0));
                        match self.page {
                            Page::Profile => self.editor(ui),
                            Page::Automatic => self.automatic_page(ui),
                            Page::Settings => self.settings_page(ui),
                        }
                    });
            });
    }

    /// Todos los perfiles a mano; el punto encendido es el que se ve en Discord.
    fn profiles(&mut self, ui: &mut Ui, status: &Status) {
        let in_use = self.in_use(status).map(str::to_owned);
        let mut selected = None;
        let row = vec2(ui.available_width(), 38.0);
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if self.page == Page::Profile {
                self.profile_actions(ui);
            }
            if icon_button(ui, true, icon::IMPORT, "Importar").clicked() {
                self.open_dialog(Dialog::import());
            }
            if icon_button(ui, true, icon::ADD, "Nuevo perfil").clicked() {
                self.open_dialog(Dialog::create());
            }
            ui.add_space(6.0);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ScrollArea::horizontal()
                    .id_salt("perfiles")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for name in self.data.profiles.keys() {
                            let live = in_use.as_deref() == Some(name);
                            let current = self.page == Page::Profile && *name == self.data.current;
                            let chip = chip(ui, name, current, live);
                            if chip.clicked() {
                                selected = Some(name.clone());
                            }
                            if current && self.reveal {
                                chip.scroll_to_me(None);
                                self.reveal = false;
                            }
                        }
                    });
            });
        });
        if let Some(name) = selected {
            self.page = Page::Profile;
            if name != self.data.current {
                self.data.current = name;
                self.profile_changed();
            }
        }
    }

    fn profile_actions(&mut self, ui: &mut Ui) {
        let several = self.data.profiles.len() > 1;
        if icon_button(ui, several, icon::DELETE, "Eliminar perfil").clicked() {
            self.open_dialog(Dialog::Remove);
        }
        if icon_button(ui, true, icon::RENAME, "Renombrar perfil").clicked() {
            self.open_dialog(Dialog::Rename(self.data.current.clone()));
        }
        if icon_button(ui, true, icon::SHARE, "Compartir perfil").clicked() {
            ui.ctx()
                .copy_text(share::code(&self.data.current, self.data.form()));
            let notice =
                "Código copiado. Quien lo reciba lo pega en Importar. Incluye tu ID de aplicación.";
            self.notice = Some((notice.into(), Instant::now()));
        }
    }

    fn tabs(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let count = Section::ALL.len() as f32;
            let width = ((ui.available_width() - 6.0 * (count - 1.0)) / count).floor();
            for (section, text) in Section::ALL {
                let problem = self
                    .errors
                    .keys()
                    .any(|field| Section::of(*field) == section);
                let selected = self.section == section;
                if tab(ui, width, section.badge(), text, selected, problem).clicked() {
                    self.section = section;
                }
            }
        });
    }

    fn editor(&mut self, ui: &mut Ui) {
        let before = self.data.form().clone();
        let mut fields = Fields {
            errors: &self.errors,
            focus: &mut self.focus,
            caret: &mut self.caret,
            fixed_kind: self.settings.top_priority,
        };
        // Cada perfil tiene sus propios cursores e historial para deshacer.
        ui.push_id(self.data.current.clone(), |ui| {
            fields.show(ui, self.data.form_mut(), self.section);
        });
        if *self.data.form() != before {
            self.dirty_since = Some(Instant::now());
            // Los avisos se revisan mientras se corrige, sin añadir otros nuevos.
            let current = self.check(self.data.form(), now_ms());
            self.errors.retain(|field, _| current.contains_key(field));
        }
    }

    /// Aviso breve que no mueve nada de sitio.
    fn toast(&mut self, ctx: &Context) {
        let Some((text, since)) = &self.notice else {
            return;
        };
        if since.elapsed() > Duration::from_secs(8) {
            self.notice = None;
            return;
        }
        egui::Area::new(egui::Id::unique("aviso"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .anchor(egui::Align2::CENTER_BOTTOM, vec2(SIDE / 2.0, -36.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(theme::RAISED)
                    .stroke(Stroke::new(1.0, theme::FAINT))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(560.0);
                        ui.label(text);
                    });
            });
    }

    fn profile_changed(&mut self) {
        self.reveal = true;
        self.errors.clear();
        self.caret = None;
        self.save();
    }

    /// Explica qué se está enviando, bajo el estado de la conexión.
    fn status_detail(&self, status: &Status) -> (String, bool) {
        match &status.link {
            Link::Off => ("Tu presencia no se está mostrando.".into(), false),
            Link::Connecting => ("Buscando la app de Discord.".into(), false),
            Link::Retrying => ("Reintento cada 10 segundos.".into(), false),
            Link::On { .. } => {
                if let Some(text) = self.active_notice() {
                    return (text, true);
                }
                if self.base_name != self.data.current {
                    let text = format!("Se muestra «{}», no el que estás viendo.", self.base_name);
                    return (text, true);
                }
                let pending = self.base.as_ref() != Some(self.data.form());
                let text = if pending {
                    "Tienes cambios sin enviar."
                } else {
                    "Tu presencia está al día."
                };
                (text.into(), pending)
            }
        }
    }

    /// Estado y botones, siempre a la vista en la parte inferior.
    fn connection_bar(&mut self, ui: &mut Ui, status: &Status) {
        let connected = matches!(status.link, Link::On { .. });
        let text = match &status.link {
            Link::Off => "Desconectado".to_owned(),
            Link::Connecting => "Conectando…".to_owned(),
            Link::Retrying => "Sin conexión con Discord".to_owned(),
            Link::On { user, .. } => format!("Conectado como {user}"),
        };
        let (detail, pending) = self.status_detail(status);
        // La luna crece mientras conecta y está llena al conectar.
        let target = match status.link {
            Link::Off => 0.0,
            Link::Retrying => 0.18,
            Link::Connecting => 0.5,
            Link::On { .. } => 1.0,
        };
        let phase = ui
            .ctx()
            .animate_value_with_time(egui::Id::unique("fase"), target, 0.6);
        ui.horizontal(|ui| {
            let (space, _) = ui.allocate_exact_size(vec2(26.0, 38.0), Sense::hover());
            moon(ui.painter(), space.center(), 11.0, phase, theme::PANEL);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let text = RichText::new(text).font(theme::bold(14.5));
                ui.add(egui::Label::new(text).truncate());
                ui.add(egui::Label::new(muted(&detail)).truncate());
            });
        });
        ui.add_space(6.0);
        // Se resalta la acción que toca en cada momento.
        let button = |text, main| {
            if main {
                primary(text)
            } else {
                Button::new(text)
            }
        };
        let half = vec2((ui.available_width() - 8.0) / 2.0, 38.0);
        ui.horizontal(|ui| {
            let main = !status.wanted();
            let connect = button("Conectar", main).min_size(half);
            if ui.add_enabled(main, connect).clicked() {
                self.save();
                self.connect();
            }
            let disconnect = Button::new("Desconectar").min_size(half);
            if ui.add_enabled(status.wanted(), disconnect).clicked()
                && let Some(service) = &self.service
            {
                service.disconnect();
            }
        });
        let wide = vec2(ui.available_width(), 38.0);
        let update = button("Actualizar presencia", connected && pending).min_size(wide);
        ui.vertical_centered(|ui| {
            if ui.add_enabled(connected, update).clicked() {
                self.save();
                self.connect();
            }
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
        heading(ui, icon::SETTINGS, theme::VIOLET, "Ajustes de la app", 19.0);
        ui.add_space(10.0);
        section(ui, (icon::PRIORITY, theme::ROSE), "Prioridad", |ui| {
            option(
                ui,
                &mut settings.top_priority,
                "Prioridad máxima sobre los juegos",
                "Tu presencia se queda por encima de cualquier juego o launcher. Para conseguirlo, Discord la muestra como «Compitiendo».",
            )
        });
        section(ui, (icon::WINDOW, theme::BLUE), "Ventana e inicio", |ui| {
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
        });
        section(ui, (icon::UPDATES, theme::TEAL), "Actualizaciones", |ui| {
            option(
                ui,
                &mut settings.auto_update,
                "Instalar las actualizaciones automáticamente",
                "Se instalan mientras la app está en la bandeja. Si lo desactivas, te avisará con un botón.",
            )
        });

        if self.settings != before {
            self.save_failed = self.settings.save(&self.folder).is_err();
            // El cambio de prioridad se nota al momento, sin enviar cambios a medio escribir.
            if self.settings.top_priority != before.top_priority
                && let Some(live) = &mut self.live
            {
                live.next_at = Instant::now();
            }
        }
    }

    /// Texto de la versión; si hay otra lista, añade el botón para instalarla.
    fn version(&mut self, ui: &mut Ui) -> String {
        match self.updater.state() {
            Update::None => format!("Versión {}", install::VERSION),
            Update::Downloading(version) => format!("Descargando la {version}…"),
            Update::Ready { version, file } => {
                if ui.add(primary("Reiniciar y actualizar")).clicked() {
                    let _ = updater::first_attempt(&version);
                    self.apply_update(&file);
                }
                format!("Versión {version} lista")
            }
        }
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

fn logo(ctx: &Context) -> Option<TextureHandle> {
    let logo = image::load_from_memory(include_bytes!("../assets/icon.png")).ok()?;
    let logo = logo.resize(96, 96, image::imageops::FilterType::Lanczos3);
    let size = [logo.width() as usize, logo.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, logo.to_rgba8().as_raw());
    Some(ctx.load_texture("logo", pixels, egui::TextureOptions::LINEAR))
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
        h.get_by_label("Principal").click();
        h.run_steps(4);
        h.get_by_label("Jugando");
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
        h.get_by_label("Nuevo perfil").click();
        h.run_steps(4);
        h.event(egui::Event::Text("Juegos".into()));
        h.run_steps(3);
        h.get_by_label("Crear perfil").click();
        h.run_steps(4);
        assert_eq!(store::load(&folder).current, "Juegos");

        h.get_by_label("Eliminar perfil").click();
        h.run_steps(4);
        h.get_by_label("¿Eliminar el perfil «Juegos»?");
        h.get_by_label("Eliminar").click();
        h.run_steps(4);
        assert_eq!(store::load(&folder).profiles.len(), 1);
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn rules_follow_their_profile() {
        let folder = temp("reglas");
        let mut h = harness(folder.clone());
        h.get_by_label("Automático").click();
        h.run_steps(4);
        h.get_by_label("Añadir regla").click();
        h.run_steps(4);
        h.get_by_label("Elige un programa.");
        assert_eq!(Settings::load(&folder).rules[0].profile, "Principal");
        h.state_mut().as_mut().unwrap().page = Page::Profile;
        h.run_steps(4);
        h.get_by_label("Renombrar perfil").click();
        h.run_steps(4);
        h.event(egui::Event::Text(" 2".into()));
        h.run_steps(3);
        h.get_by_label("Renombrar").click();
        h.run_steps(4);
        let name = store::load(&folder).current;
        assert_ne!(name, "Principal");
        assert_eq!(Settings::load(&folder).rules[0].profile, name);
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn creates_a_profile_from_a_template() {
        let folder = temp("plantilla");
        let mut h = harness(folder.clone());
        h.get_by_label("Nuevo perfil").click();
        h.run_steps(4);
        h.get_by_label("Escuchando música").click();
        h.run_steps(4);
        h.get_by_label("Crear perfil").click();
        h.run_steps(4);
        let data = store::load(&folder);
        assert_eq!(data.current, "Escuchando música");
        assert_eq!(data.form().details, "{canción}");
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_code_is_shown_before_adding_it() {
        let folder = temp("codigo");
        let form = Form {
            name: "Compartida".into(),
            button1_url: "https://example.com/visible".into(),
            ..Form::default()
        };
        let mut h = harness(folder.clone());
        h.get_by_label("Importar").click();
        h.run_steps(4);
        h.event(egui::Event::Text(share::code("Principal", &form)));
        h.run_steps(3);
        h.get_by_label("Ver perfil").click();
        h.run_steps(4);
        h.get_by_label("https://example.com/visible");
        assert_eq!(store::load(&folder).profiles.len(), 1);
        h.get_by_label("Añadir perfil").click();
        h.run_steps(4);
        let data = store::load(&folder);
        assert_eq!(data.current, "Principal 2");
        assert_eq!(data.form().name, "Compartida");
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_preview_leads_to_its_fields() {
        let folder = temp("vista");
        let mut h = harness(folder.clone());
        h.get_by_label("Editar las imágenes").click();
        h.run_steps(4);
        h.get_by_label("Imagen grande");
        drop(h);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn live_texts_are_inserted_at_the_cursor() {
        let folder = temp("insertar");
        let mut h = harness(folder.clone());
        h.get_by_label("Textos").click();
        h.run_steps(4);
        // Sin haber escrito nada van a los detalles, y el cursor queda detrás.
        h.get_by_label("{canción}").click();
        h.run_steps(4);
        h.event(egui::Event::Text(" ñ".into()));
        h.run_steps(3);
        h.get_by_label("{hora}").click();
        h.run_steps(4);
        let form = h.state().as_ref().unwrap().data.form().clone();
        assert_eq!(form.details, "{canción} ñ{hora}");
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
