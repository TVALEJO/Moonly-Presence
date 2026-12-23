//! Cómo se ve la presencia en Discord. Cada parte lleva a sus campos.
use super::form::Section;
use super::widgets::{hotspot, icon};
use super::{App, Page, clock};
use crate::activity::{self, Times, now_ms};
use crate::images::Preview;
use crate::model::{Display, Form, Kind, TimeMode};
use crate::service::{Link, Status};
use crate::theme;
use eframe::egui::{
    self, Align, Align2, CornerRadius, Frame, Label, Layout, Margin, Pos2, Rect, RichText, Sense,
    Ui, UiBuilder, Vec2, pos2, vec2,
};

impl App {
    pub(super) fn previews(&mut self, ui: &mut Ui, status: &Status) {
        let form = self.preview();
        let kind = self.settings.kind(&form);
        let mut go = None;
        // La luna crece con la ventana y deja sitio a la tarjeta de debajo.
        let height = (ui.available_height() - 214.0).clamp(200.0, 330.0);
        let size = vec2(ui.available_width(), height);
        let (stage, _) = ui.allocate_exact_size(size, Sense::hover());
        let radius = (height * 0.36).min(108.0);
        let center = stage.center() - vec2(0.0, 6.0);
        self.moon = (center, radius);
        member(ui, center, radius, &form, kind, status, &mut go);
        self.card(ui, &form, kind, status, &mut go);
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

/// Tu avatar y tu línea de la lista de miembros, dentro de la luna.
fn member(
    ui: &mut Ui,
    center: Pos2,
    radius: f32,
    form: &Form,
    kind: Kind,
    status: &Status,
    go: &mut Option<Section>,
) {
    let user = match &status.link {
        Link::On { user, .. } => user.as_str(),
        _ => "Tú",
    };
    let width = radius * 1.56;
    let painter = ui.painter();
    let face = center - vec2(0.0, radius * 0.40);
    let size = radius * 0.27;
    painter.circle_filled(face, size, theme::RAISED);
    let initial = user.chars().next().unwrap_or(' ').to_uppercase();
    painter.text(
        face,
        Align2::CENTER_CENTER,
        initial,
        theme::bold(size * 0.95),
        theme::TEXT,
    );
    let dot = face + Vec2::splat(size * 0.72);
    painter.circle_filled(dot, size * 0.34, theme::NIGHT);
    let color = if matches!(status.link, Link::On { .. }) {
        theme::OK
    } else {
        theme::FAINT
    };
    painter.circle_filled(dot, size * 0.22, color);

    let mut area = Rect::from_center_size(face, Vec2::splat(size * 2.0));
    let mut top = face.y + size + 8.0;
    let mut text = |text: &str, font, color, rows| {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
        job.halign = Align::Center;
        job.wrap.max_rows = rows;
        job.wrap.break_anywhere = rows == 1;
        let galley = ui.painter().layout_job(job);
        let height = galley.size().y;
        ui.painter().galley(pos2(center.x, top), galley, color);
        area = area.union(Rect::from_center_size(
            pos2(center.x, top + height / 2.0),
            vec2(width, height),
        ));
        top += height + 2.0;
    };
    text(user, theme::bold(16.0), theme::TEXT, 1);
    let line = member_line(form, kind);
    text(&line, egui::FontId::proportional(12.5), theme::SOFT, 2);
    if hotspot(ui, area, "Editar el texto de la lista") {
        *go = Some(Section::Texts);
    }
}
