//! Cómo se ve la presencia en Discord. Cada parte lleva a sus campos.
use super::form::Section;
use super::widgets::{hotspot, icon, muted};
use super::{App, Page, clock};
use crate::activity::{self, Times, now_ms};
use crate::images::Preview;
use crate::model::{Display, Form, Kind, TimeMode};
use crate::service::{Link, Status};
use crate::theme;
use eframe::egui::{
    self, Align, Align2, CornerRadius, Frame, Label, Layout, Margin, Rect, RichText, Sense, Ui,
    UiBuilder, Vec2, vec2,
};

const CARD_WIDTH: f32 = 350.0;

impl App {
    pub(super) fn previews(&mut self, ui: &mut Ui, status: &Status) {
        let form = self.preview();
        let kind = self.settings.kind(&form);
        let mut go = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            let left = (ui.available_width() - CARD_WIDTH - 24.0).clamp(180.0, 480.0);
            ui.allocate_ui_with_layout(vec2(left, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(left);
                ui.label(muted("En la lista de miembros"));
                member(ui, &form, kind, status, &mut go);
                ui.add_space(8.0);
                ui.label(muted(
                    "Pulsa una parte de la vista previa para editarla. Discord puede mostrarla algo distinta.",
                ));
            });
            ui.allocate_ui_with_layout(
                vec2(CARD_WIDTH, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(CARD_WIDTH);
                    ui.label(muted("En tu perfil"));
                    self.card(ui, &form, kind, status, &mut go);
                },
            );
        });
        if let Some(section) = go {
            self.page = Page::Profile;
            self.section = section;
        }
    }

    fn card(
        &mut self,
        ui: &mut Ui,
        form: &Form,
        kind: Kind,
        status: &Status,
        go: &mut Option<Section>,
    ) {
        let (large, small) = (form.large_image.trim(), form.small_image.trim());
        self.images.refresh(ui.ctx(), &[large, small]);
        let title = match kind {
            Kind::Playing => "Jugando",
            Kind::Listening => "Escuchando",
            Kind::Watching => "Viendo",
            Kind::Competing => "Compitiendo",
        };
        Frame::new()
            .fill(theme::CARD)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    Label::new(
                        RichText::new(title)
                            .font(theme::bold(12.0))
                            .color(theme::CARD_MUTED),
                    )
                    .selectable(false),
                );
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let (area, _) = ui.allocate_exact_size(Vec2::splat(76.0), Sense::hover());
                    let big = Rect::from_min_size(area.min, Vec2::splat(72.0));
                    self.picture(ui, large, big, 8);
                    if !small.is_empty() {
                        let badge = Rect::from_min_max(area.max - Vec2::splat(26.0), area.max);
                        ui.painter()
                            .circle_filled(badge.center(), 16.0, theme::CARD);
                        self.picture(ui, small, badge, 13);
                    }
                    if hotspot(ui, area, "Editar las imágenes") {
                        *go = Some(Section::Images);
                    }
                    ui.vertical(|ui| self.card_texts(ui, form, status, go));
                });
                let buttons = [form.button1_label.trim(), form.button2_label.trim()];
                let mut area = Rect::NOTHING;
                for label in buttons.into_iter().filter(|label| !label.is_empty()) {
                    let size = vec2(ui.available_width(), 30.0);
                    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(6), theme::CARD_RAISED);
                    let mut inner = ui.new_child(
                        UiBuilder::new()
                            .max_rect(rect.shrink2(vec2(10.0, 0.0)))
                            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
                    );
                    inner.add(
                        Label::new(RichText::new(label).size(13.0))
                            .truncate()
                            .selectable(false),
                    );
                    area = area.union(rect);
                }
                if area.is_positive() && hotspot(ui, area, "Editar los botones") {
                    *go = Some(Section::Buttons);
                }
            });
    }

    fn card_texts(&self, ui: &mut Ui, form: &Form, status: &Status, go: &mut Option<Section>) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let line = |ui: &mut Ui, text: RichText| {
            ui.add(Label::new(text).truncate().selectable(false)).rect
        };
        let name = form.name.trim();
        let name = if name.is_empty() {
            RichText::new("Nombre de tu app").color(theme::CARD_MUTED)
        } else {
            RichText::new(name)
        };
        let mut texts = line(ui, name.font(theme::bold(14.5)));
        let party = match (form.party_size.trim(), form.party_max.trim()) {
            ("" | "0", _) | (_, "" | "0") => String::new(),
            (size, max) => format!("({size} de {max})"),
        };
        let state = format!("{} {party}", form.state.trim());
        for text in [form.details.trim(), state.trim()] {
            if !text.is_empty() {
                texts = texts.union(line(ui, RichText::new(text).size(13.0)));
            }
        }
        texts.max.x = ui.max_rect().right();
        if let Some(time) = self.time_text(form, status) {
            ui.add_space(2.0);
            let mut time = line(ui, RichText::new(time).size(13.0).color(theme::OK));
            time.max.x = time.max.x.max(time.min.x + 60.0);
            if hotspot(ui, time.shrink2(vec2(0.0, 3.0)), "Editar el tiempo") {
                *go = Some(Section::Time);
            }
        }
        if hotspot(ui, texts, "Editar los textos") {
            *go = Some(Section::Texts);
        }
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
        if text.is_empty() {
            ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                icon::GAME,
                theme::icons(30.0),
                theme::CARD_MUTED,
            );
            return;
        }
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(area.shrink(3.0))
                .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
        );
        inner.set_clip_rect(area.intersect(ui.clip_rect()));
        inner.add(
            Label::new(RichText::new(text).size(11.0))
                .truncate()
                .selectable(false),
        );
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
                    updated_at: now,
                    connected_at,
                    app_started_at: self.app_started_at,
                },
            )?,
        };
        Some(clock(now - start))
    }
}

/// Texto que Discord pone bajo el nombre en la lista de miembros.
pub(super) fn member_line(form: &Form, kind: Kind) -> String {
    let chosen = match form.display {
        Display::Name => &form.name,
        Display::Details => &form.details,
        Display::State => &form.state,
    };
    let text = [chosen, &form.name]
        .into_iter()
        .map(|text| text.trim())
        .find(|text| !text.is_empty())
        .unwrap_or("tu app");
    match kind {
        Kind::Playing => format!("Jugando a {text}"),
        Kind::Listening => format!("Escuchando {text}"),
        Kind::Watching => format!("Viendo {text}"),
        Kind::Competing => format!("Compitiendo en {text}"),
    }
}

fn member(ui: &mut Ui, form: &Form, kind: Kind, status: &Status, go: &mut Option<Section>) {
    let user = match &status.link {
        Link::On { user, .. } => user.as_str(),
        _ => "Tú",
    };
    let frame = Frame::new()
        .fill(theme::CARD)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                let painter = ui.painter();
                painter.circle_filled(rect.center(), 17.0, theme::CARD_RAISED);
                let initial = user.chars().next().unwrap_or(' ').to_uppercase();
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    initial,
                    theme::bold(14.0),
                    theme::TEXT,
                );
                let dot = rect.max - Vec2::splat(4.0);
                painter.circle_filled(dot, 7.0, theme::CARD);
                painter.circle_filled(dot, 4.5, theme::OK);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let mut line =
                        |text: RichText| ui.add(Label::new(text).truncate().selectable(false));
                    line(RichText::new(user).font(theme::bold(13.5)));
                    line(
                        RichText::new(member_line(form, kind))
                            .size(12.0)
                            .color(theme::CARD_MUTED),
                    );
                });
            });
        });
    if hotspot(
        ui,
        frame.response.rect.shrink(4.0),
        "Editar el texto de la lista",
    ) {
        *go = Some(Section::Texts);
    }
}
