//! Colores del logo de Moonly y tipografía de Windows.
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::path::PathBuf;

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const BACKGROUND: Color32 = rgb(14, 13, 20);
pub const PANEL: Color32 = rgb(22, 20, 32);
pub const INPUT: Color32 = rgb(32, 29, 46);
pub const LINE: Color32 = rgb(54, 49, 76);
pub const TEXT: Color32 = rgb(240, 238, 250);
pub const MUTED: Color32 = rgb(172, 166, 196);
pub const ACCENT: Color32 = rgb(104, 72, 238);
pub const ERROR: Color32 = rgb(255, 143, 156);
pub const OK: Color32 = rgb(111, 207, 151);
pub const WAIT: Color32 = rgb(232, 183, 92);
/// Fondo aproximado de la tarjeta de Discord.
pub const CARD: Color32 = rgb(43, 45, 49);
pub const CARD_RAISED: Color32 = rgb(69, 71, 78);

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
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = 34.0;

        let visuals = &mut style.visuals;
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0, LINE);
        visuals.extreme_bg_color = INPUT;
        visuals.override_text_color = Some(TEXT);
        visuals.hyperlink_color = rgb(176, 158, 255);
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = Stroke::new(1.5, rgb(176, 158, 255));
        let widgets = &mut visuals.widgets;
        for widget in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            widget.corner_radius = CornerRadius::same(6);
            widget.bg_stroke = Stroke::new(1.0, LINE);
            widget.fg_stroke = Stroke::new(1.0, TEXT);
            widget.expansion = 0.0;
        }
        widgets.inactive.weak_bg_fill = INPUT;
        widgets.inactive.bg_fill = INPUT;
        widgets.hovered.weak_bg_fill = rgb(44, 40, 63);
        widgets.hovered.bg_fill = rgb(44, 40, 63);
        widgets.active.weak_bg_fill = rgb(56, 51, 80);
        widgets.open.weak_bg_fill = INPUT;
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
    if bold {
        fallback.insert(0, "segoe-bold".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), fallback);
    fonts
}
