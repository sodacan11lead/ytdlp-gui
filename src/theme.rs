//! Dark theme, bundled fonts and shared visual constants.

use eframe::egui::style::{WidgetVisuals, Widgets};
use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow,
    Stroke, TextStyle, Visuals,
};
use std::sync::Arc;

// ---------------------------------------------------------------- palette
pub const BG: Color32 = Color32::from_rgb(0x0B, 0x0E, 0x14);
pub const HEADER_BG: Color32 = Color32::from_rgb(0x0E, 0x12, 0x1A);
pub const CARD_BG: Color32 = Color32::from_rgb(0x12, 0x17, 0x22);
pub const FIELD_BG: Color32 = Color32::from_rgb(0x0C, 0x10, 0x18);
pub const ELEVATED: Color32 = Color32::from_rgb(0x1A, 0x21, 0x2E);
pub const ELEVATED_HOVER: Color32 = Color32::from_rgb(0x23, 0x2C, 0x3E);
pub const BORDER: Color32 = Color32::from_rgb(0x21, 0x29, 0x38);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x2D, 0x38, 0x4D);

pub const TEXT: Color32 = Color32::from_rgb(0xE8, 0xEC, 0xF4);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8E, 0x99, 0xAE);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x5D, 0x69, 0x80);

pub const ACCENT: Color32 = Color32::from_rgb(0x63, 0x82, 0xFF);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x7B, 0x96, 0xFF);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0x4C, 0x69, 0xE8);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x1D, 0x28, 0x49);

pub const SUCCESS: Color32 = Color32::from_rgb(0x3D, 0xD6, 0x8C);
pub const SUCCESS_SOFT: Color32 = Color32::from_rgb(0x12, 0x33, 0x2A);
pub const WARNING: Color32 = Color32::from_rgb(0xF5, 0xB8, 0x4B);
pub const WARNING_SOFT: Color32 = Color32::from_rgb(0x36, 0x2B, 0x14);
pub const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
pub const DANGER_SOFT: Color32 = Color32::from_rgb(0x3A, 0x1C, 0x22);

// ---------------------------------------------------------------- fonts
const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

pub fn font_body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let custom: [(&str, &'static [u8]); 5] = [
        ("Inter", INTER_REGULAR),
        ("InterMedium", INTER_MEDIUM),
        ("InterSemiBold", INTER_SEMIBOLD),
        ("InterBold", INTER_BOLD),
        ("JetBrainsMono", JETBRAINS_MONO),
    ];
    for (name, bytes) in custom {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut prop = vec!["Inter".to_string()];
    prop.extend(default_prop.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, prop);

    let mut mono = vec!["JetBrainsMono".to_string()];
    mono.extend(default_mono.iter().cloned());
    fonts.families.insert(FontFamily::Monospace, mono);

    for (family, primary) in [
        ("medium", "InterMedium"),
        ("semibold", "InterSemiBold"),
        ("bold", "InterBold"),
    ] {
        let mut list = vec![primary.to_string()];
        list.extend(default_prop.iter().cloned());
        fonts
            .families
            .insert(FontFamily::Name(family.into()), list);
    }

    ctx.set_fonts(fonts);
}

fn build_visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.dark_mode = true;
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = CARD_BG;
    v.extreme_bg_color = FIELD_BG;
    v.faint_bg_color = Color32::from_rgb(0x0F, 0x14, 0x1D);
    v.code_bg_color = FIELD_BG;
    v.hyperlink_color = ACCENT_HOVER;
    v.error_fg_color = DANGER;
    v.warn_fg_color = WARNING;

    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0, ACCENT);

    v.window_corner_radius = CornerRadius::same(12);
    v.window_stroke = Stroke::new(1.0, BORDER_STRONG);
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    v.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    v.menu_corner_radius = CornerRadius::same(10);
    v.window_highlight_topmost = true;

    let radius = CornerRadius::same(9);
    let widget = |bg: Color32, stroke: Color32, fg: Color32| WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, stroke),
        corner_radius: radius,
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    };

    v.widgets = Widgets {
        noninteractive: widget(CARD_BG, BORDER, TEXT),
        inactive: widget(ELEVATED, BORDER_STRONG, TEXT),
        hovered: widget(ELEVATED_HOVER, Color32::from_rgb(0x44, 0x55, 0x7A), Color32::WHITE),
        active: widget(ACCENT_SOFT, ACCENT, Color32::WHITE),
        open: widget(ELEVATED, BORDER_STRONG, TEXT),
    };

    v
}

/// Apply fonts, palette and spacing to the egui context.
pub fn install(ctx: &Context) {
    install_fonts(ctx);

    let mut style = (*ctx.style()).clone();
    style.visuals = build_visuals();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.interact_size = egui::vec2(44.0, 36.0);
    style.spacing.combo_width = 120.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;

    style.text_styles = [
        (TextStyle::Heading, font_semibold(22.0)),
        (TextStyle::Body, font_body(14.0)),
        (TextStyle::Button, font_medium(13.5)),
        (TextStyle::Small, font_body(11.5)),
        (TextStyle::Monospace, font_mono(12.0)),
    ]
    .into();

    ctx.set_style(style);
}
