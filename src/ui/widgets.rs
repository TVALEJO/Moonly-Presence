//! Piezas propias de la interfaz.
use crate::theme;
use eframe::egui::{
    Align, Align2, Button, Color32, ComboBox, CornerRadius, Frame, Id, Layout, Margin, Painter,
    Pos2, Rect, Response, RichText, Role, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use std::f32::consts::PI;

/// Glifos de la fuente de iconos de Windows.
pub(super) mod icon {
    pub const ADD: &str = "\u{E710}";
    pub const AUTOMATIC: &str = "\u{E945}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const IMPORT: &str = "\u{E8B5}";
    pub const SHARE: &str = "\u{E72D}";
    pub const RENAME: &str = "\u{E8AC}";
    pub const DELETE: &str = "\u{E74D}";
    pub const UP: &str = "\u{E74A}";
    pub const DOWN: &str = "\u{E74B}";
    pub const GAME: &str = "\u{E7FC}";
    pub const TEXTS: &str = "\u{E8D2}";
    pub const PHRASES: &str = "\u{E8F2}";
    pub const IMAGES: &str = "\u{E8B9}";
    pub const BUTTONS: &str = "\u{E71B}";
    pub const TIME: &str = "\u{E823}";
    pub const DISCORD: &str = "\u{E8D7}";
    pub const PRIORITY: &str = "\u{E734}";
    pub const WINDOW: &str = "\u{E737}";
    pub const UPDATES: &str = "\u{E895}";
}

pub(super) fn muted(text: &str) -> RichText {
    RichText::new(text).small().color(theme::MUTED)
}

/// La acción principal de cada pantalla.
pub(super) fn primary(text: &str) -> Button<'_> {
    Button::new(
        RichText::new(text)
            .font(theme::bold(14.0))
            .color(theme::ON_SUN),
    )
    .fill(theme::SUN)
    .stroke(Stroke::NONE)
}

pub(super) fn edit(text: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(text)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(11, 9))
}

/// Tarjeta que agrupa controles.
pub(super) fn group() -> Frame {
    Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

fn focus_ring(ui: &Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            CornerRadius::same(radius),
            Stroke::new(1.5, theme::ACCENT_TEXT),
            StrokeKind::Inside,
        );
    }
}

/// Botón con solo un icono; el nombre sale al pasar el ratón y para lectores de pantalla.
pub(super) fn icon_button(ui: &mut Ui, enabled: bool, icon: &str, label: &str) -> Response {
    let button = Button::new(RichText::new(icon).font(theme::icons(15.0)))
        .frame_when_inactive(false)
        .min_size(Vec2::splat(34.0));
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = vec2(9.0, 8.0);
            ui.add_enabled(enabled, button)
        })
        .inner;
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    response.on_hover_text(label)
}

/// Mini logo de una función: azulejo de color con su icono.
pub(super) fn badge(painter: &Painter, center: Pos2, side: f32, sign: &str, color: Color32) {
    let area = Rect::from_center_size(center, Vec2::splat(side));
    painter.rect_filled(area, CornerRadius::same((side * 0.3) as u8), color);
    painter.text(
        center,
        Align2::CENTER_CENTER,
        sign,
        theme::icons(side * 0.56),
        Color32::WHITE,
    );
}

/// Fondo y color de texto de algo que se puede elegir.
fn choice(selected: bool, hovered: bool) -> (Color32, Color32) {
    match (selected, hovered) {
        (true, _) => (theme::SELECTED, theme::ON_SELECTED),
        (_, true) => (theme::HOVER, theme::TEXT),
        _ => (theme::INPUT, theme::SOFT),
    }
}

/// Perfil: el punto es un sol si es el que se está mostrando en Discord.
pub(super) fn chip(ui: &mut Ui, text: &str, selected: bool, live: bool) -> Response {
    let font = theme::bold(13.5);
    let short: String = text.chars().take(24).collect();
    let short = if short == text { short } else { short + "…" };
    let galley = ui.painter().layout_no_wrap(short, font, theme::TEXT);
    let size = vec2(galley.size().x + 44.0, 36.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, text));
    let (fill, color) = choice(selected, response.hovered());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(18), fill);
    let dot = pos2(rect.left() + 18.0, rect.center().y);
    if live {
        painter.circle_filled(dot, 7.0, theme::SUN.gamma_multiply(0.35));
        painter.circle_filled(dot, 4.5, if selected { theme::AMBER } else { theme::SUN });
    } else {
        painter.circle_stroke(dot, 4.0, Stroke::new(1.5, color.gamma_multiply(0.6)));
    }
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley_with_override_text_color(pos2(rect.left() + 30.0, top), galley, color);
    focus_ring(ui, &response, 18);
    response
}

/// Página de la app, sobre el cielo.
pub(super) fn page(
    ui: &mut Ui,
    sign: &str,
    color: Color32,
    text: &str,
    selected: bool,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::bold(13.5), theme::TEXT);
    let size = vec2(galley.size().x + 52.0, 38.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, text));
    let (fill, ink) = match choice(selected, response.hovered()) {
        (theme::INPUT, ink) => (theme::PLATE, ink),
        both => both,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(12), fill);
    badge(
        painter,
        pos2(rect.left() + 21.0, rect.center().y),
        24.0,
        sign,
        color,
    );
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley_with_override_text_color(pos2(rect.left() + 40.0, top), galley, ink);
    focus_ring(ui, &response, 12);
    response
}

/// Apartado del perfil: su azulejo encima del nombre y un punto si dentro hay algo que corregir.
pub(super) fn tab(
    ui: &mut Ui,
    width: f32,
    (sign, color): (&str, Color32),
    text: &str,
    selected: bool,
    problem: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 66.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Tab, ui.is_enabled(), selected, text));
    let (fill, ink) = choice(selected, response.hovered());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(12), fill);
    badge(
        painter,
        pos2(rect.center().x, rect.top() + 24.0),
        26.0,
        sign,
        color,
    );
    painter.text(
        pos2(rect.center().x, rect.bottom() - 15.0),
        Align2::CENTER_CENTER,
        text,
        theme::bold(12.5),
        ink,
    );
    if problem {
        let dot = rect.right_top() + vec2(-12.0, 12.0);
        painter.circle_filled(dot, 6.0, theme::GLASS);
        painter.circle_filled(dot, 4.0, theme::ERROR);
    }
    focus_ring(ui, &response, 12);
    response
}

/// Pocas opciones, todas a la vista.
pub(super) fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    ui.label(muted(label));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), theme::INPUT);
    let width = (rect.width() - 6.0) / options.len() as f32;
    for (index, (option, text)) in options.iter().enumerate() {
        let min = rect.min + vec2(3.0 + width * index as f32, 3.0);
        let cell = Rect::from_min_size(min, vec2(width, rect.height() - 6.0));
        let id = ui.scope_id().with((label, index));
        let response = ui.interact(cell, id, Sense::click());
        let selected = value == option;
        response.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, text)
        });
        let painter = ui.painter();
        if selected {
            painter.rect_filled(cell, CornerRadius::same(8), theme::SELECTED);
        }
        let (font, color) = if selected {
            (theme::bold(13.0), theme::ON_SELECTED)
        } else if response.hovered() {
            (eframe::egui::FontId::proportional(13.0), theme::TEXT)
        } else {
            (eframe::egui::FontId::proportional(13.0), theme::MUTED)
        };
        painter.with_clip_rect(cell.intersect(ui.clip_rect())).text(
            cell.center(),
            Align2::CENTER_CENTER,
            text,
            font,
            color,
        );
        focus_ring(ui, &response, 6);
        if response.clicked() {
            *value = *option;
        }
    }
    ui.add_space(6.0);
}

pub(super) fn select<T: PartialEq + Copy>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    let label_response = ui.label(muted(label));
    let text = options
        .iter()
        .find(|(option, _)| option == value)
        .map_or("", |(_, text)| text);
    ComboBox::from_id_salt(label)
        .width(ui.available_width())
        .selected_text(text)
        .show_ui(ui, |ui| {
            for (option, text) in options {
                ui.selectable_value(value, *option, *text);
            }
        })
        .response
        .labelled_by(label_response.id);
    ui.add_space(6.0);
}

/// Interruptor con su explicación; toda la fila responde. Devuelve si ha cambiado.
pub(super) fn option(ui: &mut Ui, value: &mut bool, title: &str, help: &str) -> bool {
    let width = ui.available_width();
    let text_width = (width - 64.0).max(80.0);
    let painter = ui.painter();
    let title_text = painter.layout(
        title.to_owned(),
        eframe::egui::FontId::proportional(14.0),
        theme::TEXT,
        text_width,
    );
    let help_text = painter.layout(
        help.to_owned(),
        eframe::egui::FontId::proportional(12.5),
        theme::MUTED,
        text_width,
    );
    let height = title_text.size().y + 3.0 + help_text.size().y;
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(width, height.max(26.0)), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *value, title));
    let below = rect.min + vec2(0.0, title_text.size().y + 3.0);
    let on = ui.ctx().animate_bool_responsive(response.id, *value);
    let painter = ui.painter();
    painter.galley(rect.min, title_text, theme::TEXT);
    painter.galley(below, help_text, theme::MUTED);
    let track =
        Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), vec2(40.0, 22.0));
    let fill = theme::RAISED.lerp_to_gamma(theme::ACCENT, on);
    painter.rect_filled(track, CornerRadius::same(11), fill);
    let x = track.left() + 11.0 + 18.0 * on;
    let knob = theme::MUTED.lerp_to_gamma(theme::MOON, on);
    painter.circle_filled(pos2(x, track.center().y), 7.5, knob);
    if response.has_focus() || response.hovered() {
        let color = if response.has_focus() {
            theme::ACCENT_TEXT
        } else {
            theme::FAINT
        };
        painter.rect_stroke(
            track,
            CornerRadius::same(11),
            Stroke::new(1.5, color),
            StrokeKind::Outside,
        );
    }
    response.changed()
}

/// Grupo de interruptores con título.
pub(super) fn section<R>(
    ui: &mut Ui,
    (sign, color): (&str, Color32),
    title: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    heading(ui, sign, color, title, 15.0);
    ui.add_space(4.0);
    let result = group()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 16.0;
            add(ui)
        })
        .inner;
    ui.add_space(16.0);
    result
}

/// Título con su azulejo delante.
pub(super) fn heading(ui: &mut Ui, sign: &str, color: Color32, title: &str, size: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        let side = size + 11.0;
        let (area, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        badge(ui.painter(), area.center(), side, sign, color);
        ui.label(RichText::new(title).font(theme::bold(size)));
    });
}

/// Opción grande con título y explicación.
pub(super) fn tile(ui: &mut Ui, title: &str, help: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
    response
        .widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, title));
    let (fill, line) = match (selected, response.hovered()) {
        (true, _) => (theme::SELECTED, theme::SELECTED),
        (false, true) => (theme::HOVER, theme::FAINT),
        _ => (theme::INPUT, theme::LINE),
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        fill,
        Stroke::new(1.0, line),
        StrokeKind::Inside,
    );
    let (ink, soft) = if selected {
        (theme::ON_SELECTED, theme::ON_SELECTED_SOFT)
    } else {
        (theme::TEXT, theme::MUTED)
    };
    let inner = rect.shrink2(vec2(12.0, 9.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    let painter = child.painter().with_clip_rect(rect);
    painter.text(inner.min, Align2::LEFT_TOP, title, theme::bold(13.5), ink);
    let help = painter.layout(
        help.to_owned(),
        eframe::egui::FontId::proportional(12.0),
        soft,
        inner.width(),
    );
    painter.galley(inner.min + vec2(0.0, 19.0), help, soft);
    child.advance_cursor_after_rect(inner);
    focus_ring(ui, &response, 8);
    response
}

/// Zona de la vista previa que lleva a sus campos.
pub(super) fn hotspot(ui: &mut Ui, area: Rect, label: &str) -> bool {
    let area = area.expand(4.0);
    let response = ui.interact(area, Id::unique(("zona", label)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            area,
            CornerRadius::same(8),
            Stroke::new(1.5, theme::ACCENT_TEXT),
            StrokeKind::Inside,
        );
    }
    response
        .on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}

/// Luna en su fase: 0 es nueva y 1 es llena.
pub(super) fn moon(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    phase: f32,
    night: eframe::egui::Color32,
) {
    painter.circle_stroke(center, radius, Stroke::new(1.5, theme::FAINT));
    if phase <= 0.01 {
        return;
    }
    if phase >= 0.99 {
        painter.circle_filled(center, radius, theme::MOON);
        return;
    }
    let arc = |scale: f32, from: f32| {
        (0..=24).map(move |step| {
            let angle = from + PI * step as f32 / 24.0;
            center + vec2(angle.cos() * radius * scale, angle.sin() * radius)
        })
    };
    let right = arc(1.0, -PI / 2.0).collect();
    painter.add(Shape::convex_polygon(right, theme::MOON, Stroke::NONE));
    // La elipse que separa la luz de la sombra.
    let width = (1.0 - 2.0 * phase).abs();
    if width > 0.02 {
        let color = if phase < 0.5 { night } else { theme::MOON };
        let points = arc(width, -PI / 2.0).chain(arc(width, PI / 2.0)).collect();
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }
}
