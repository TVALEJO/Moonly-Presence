//! Colores del eclipse de Moonly Presence y tipografía de Windows.
//! La luz del sol es la acción, el lila claro es lo elegido y el violeta es la noche de fondo.
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::path::PathBuf;

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Interior de la luna.
pub const NIGHT: Color32 = rgb(12, 7, 26);
pub const PANEL: Color32 = rgb(25, 15, 47);
/// Panel sobre el cielo: deja adivinar las nubes sin estorbar a la lectura.
pub const GLASS: Color32 = Color32::from_rgba_premultiplied(17, 9, 33, 226);
/// Chapa de los textos sueltos sobre el cielo.
pub const PLATE: Color32 = Color32::from_rgba_premultiplied(13, 7, 27, 190);
pub const INPUT: Color32 = rgb(35, 23, 62);
pub const RAISED: Color32 = rgb(66, 46, 108);
pub const HOVER: Color32 = rgb(45, 30, 79);
pub const CLEAR: Color32 = Color32::TRANSPARENT;
pub const LINE: Color32 = rgb(54, 37, 89);
pub const TEXT: Color32 = rgb(243, 237, 251);
pub const SOFT: Color32 = rgb(214, 201, 235);
pub const MUTED: Color32 = rgb(175, 160, 203);
pub const FAINT: Color32 = rgb(122, 103, 158);
/// Lila claro: lo elegido, siempre con texto oscuro.
pub const SELECTED: Color32 = rgb(229, 215, 251);
pub const ON_SELECTED: Color32 = rgb(38, 20, 72);
pub const ON_SELECTED_SOFT: Color32 = rgb(88, 66, 128);
/// Violeta de la marca: interruptores encendidos.
pub const ACCENT: Color32 = rgb(128, 82, 240);
pub const ACCENT_TEXT: Color32 = rgb(203, 178, 255);
pub const MOON: Color32 = rgb(240, 232, 255);
/// Luz del sol: la acción que toca en cada pantalla.
pub const SUN: Color32 = rgb(255, 172, 128);
pub const ON_SUN: Color32 = rgb(60, 20, 38);
/// Azulejos de cada función.
pub const VIOLET: Color32 = rgb(126, 84, 236);
pub const ROSE: Color32 = rgb(214, 74, 134);
pub const BLUE: Color32 = rgb(56, 112, 224);
pub const TEAL: Color32 = rgb(18, 138, 132);
pub const AMBER: Color32 = rgb(196, 104, 30);
pub const BLURPLE: Color32 = rgb(88, 101, 242);
pub const ERROR: Color32 = rgb(255, 143, 156);
pub const OK: Color32 = rgb(111, 207, 151);
pub const WAIT: Color32 = rgb(232, 183, 92);
/// Colores aproximados de Discord.
pub const CARD: Color32 = rgb(43, 45, 49);
pub const CARD_RAISED: Color32 = rgb(69, 71, 78);
pub const CARD_MUTED: Color32 = rgb(181, 184, 194);

pub fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        for (kind, size) in [
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Small, 12.5),
            (TextStyle::Monospace, 13.0),
        ] {
            style.text_styles.insert(kind, FontId::proportional(size));
        }
        style.text_styles.insert(TextStyle::Heading, bold(16.0));
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.interact_size.y = 36.0;

        let visuals = &mut style.visuals;
        visuals.panel_fill = CLEAR;
        visuals.window_fill = PANEL;
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.menu_corner_radius = CornerRadius::same(10);
        visuals.window_stroke = Stroke::new(1.0, LINE);
        visuals.extreme_bg_color = INPUT;
        visuals.override_text_color = Some(TEXT);
        visuals.hyperlink_color = ACCENT_TEXT;
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = Stroke::new(1.5, ACCENT_TEXT);
        let widgets = &mut visuals.widgets;
        for widget in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            widget.corner_radius = CornerRadius::same(10);
            widget.bg_stroke = Stroke::new(1.0, LINE);
            widget.fg_stroke = Stroke::new(1.0, TEXT);
            widget.expansion = 0.0;
        }
        widgets.inactive.weak_bg_fill = INPUT;
        widgets.inactive.bg_fill = INPUT;
        widgets.hovered.weak_bg_fill = HOVER;
        widgets.hovered.bg_fill = HOVER;
        widgets.active.weak_bg_fill = RAISED;
        widgets.open.weak_bg_fill = INPUT;
        widgets.hovered.bg_stroke.color = FAINT;
    });
}

/// Segoe UI, con los símbolos de Windows como respaldo para nombres decorados.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let folder = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
        .join("Fonts");
    let mut available = |name: &str, file: &str| {
        let Ok(bytes) = std::fs::read(folder.join(file)) else {
            return false;
        };
        fonts
            .font_data
            .insert(name.to_owned(), FontData::from_owned(bytes).into());
        true
    };
    let regular = available("segoe", "segoeui.ttf");
    let bold = available("segoe-bold", "seguisb.ttf");
    let symbols = available("segoe-symbols", "seguisym.ttf");
    // Windows 11 y, si no está, la de Windows 10: comparten los mismos códigos.
    let icons = available("iconos", "SegoeIcons.ttf") || available("iconos", "segmdl2.ttf");

    let mut fallback = fonts.families[&FontFamily::Proportional].clone();
    if symbols {
        fallback.insert(0, "segoe-symbols".into());
    }
    if regular {
        fallback.insert(0, "segoe".into());
    }
    fonts
        .families
        .insert(FontFamily::Proportional, fallback.clone());
    let mut signs = fallback.clone();
    if icons {
        signs.insert(0, "iconos".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("icons".into()), signs);
    if bold {
        fallback.insert(0, "segoe-bold".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), fallback);
    fonts
}
