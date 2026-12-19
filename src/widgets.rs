//! Custom-painted widgets that give the app its own look.

use eframe::egui::{
    self, pos2, vec2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Pos2, Rect,
    Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui,
};

use crate::theme::*;

/// Linear interpolation between two colors.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// Same color with a new alpha (straight alpha, converted by egui).
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Rounded card container used for every section.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::NONE
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            add(ui)
        })
        .inner
}

/// Small uppercase section label.
pub fn overline(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(font_semibold(10.5))
            .color(TEXT_DIM),
    );
}

/// Secondary button built on egui's `Button` with our palette.
pub fn secondary_button(ui: &mut Ui, label: &str, enabled: bool, width: f32, height: f32) -> Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .font(font_medium(13.0))
            .color(if enabled { TEXT } else { TEXT_DIM }),
    )
    .fill(if enabled { ELEVATED } else { FIELD_BG })
    .stroke(Stroke::new(
        1.0_f32,
        if enabled { BORDER_STRONG } else { BORDER },
    ))
    .corner_radius(CornerRadius::same(9))
    .min_size(vec2(width, height));
    let resp = ui.add_enabled(enabled, btn);
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Frameless text button for tertiary actions.
pub fn link_button(ui: &mut Ui, label: &str) -> Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .font(font_medium(12.5))
            .color(ACCENT_HOVER),
    )
    .frame(false);
    let resp = ui.add(btn);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Small pill showing tool status (green/red dot + label).
pub fn status_pill(ui: &mut Ui, dot: Color32, text: String, tooltip: Option<String>) -> Response {
    let font = font_medium(12.0);
    let galley = ui.painter().layout_no_wrap(text, font, TEXT);
    let width = 12.0 + 7.0 + 6.0 + galley.size().x + 12.0;
    let height = 28.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(14), FIELD_BG);
    p.rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.0_f32, BORDER),
        StrokeKind::Inside,
    );
    p.circle_filled(pos2(rect.min.x + 15.5, rect.center().y), 3.5, dot);
    p.galley(
        pos2(
            rect.min.x + 12.0 + 7.0 + 6.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        TEXT,
    );
    if let Some(tip) = tooltip {
        resp.on_hover_text(tip)
    } else {
        resp
    }
}

/// Segmented control. Returns `true` when the selection changed.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
    height: f32,
) -> bool {
    let mut changed = false;
    Frame::NONE
        .fill(ELEVATED)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            ui.horizontal(|ui| {
                for (val, label) in options {
                    let selected = *current == *val;
                    let text_w = {
                        let g = ui
                            .painter()
                            .layout_no_wrap((*label).to_owned(), font_semibold(13.0), TEXT);
                        g.size().x
                    };
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(text_w + 34.0, height), Sense::click());
                    let hov = ui
                        .ctx()
                        .animate_bool_with_time(resp.id.with("seg"), resp.hovered(), 0.1);
                    let p = ui.painter();
                    if selected {
                        p.rect_filled(rect, CornerRadius::same(8), ACCENT_SOFT);
                        p.rect_stroke(
                            rect,
                            CornerRadius::same(8),
                            Stroke::new(1.0_f32, with_alpha(ACCENT, 130)),
                            StrokeKind::Inside,
                        );
                    } else if hov > 0.0 {
                        p.rect_filled(
                            rect,
                            CornerRadius::same(8),
                            with_alpha(Color32::WHITE, (10.0 * hov) as u8),
                        );
                    }
                    let color = if selected {
                        Color32::WHITE
                    } else {
                        lerp_color(TEXT_MUTED, TEXT, hov)
                    };
                    let g = p.layout_no_wrap((*label).to_owned(), font_semibold(13.0), color);
                    let pos = rect.center() - g.size() / 2.0;
                    p.galley(pos, g, color);
                    if resp.clicked() && !selected {
                        *current = *val;
                        changed = true;
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                }
            });
        });
    changed
}

/// Primary call-to-action button with painted download icon.
pub fn primary_button(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    width: f32,
    height: f32,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let painter = ui.painter_at(rect.expand(8.0));
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hov"), hovered, 0.12);
    let radius = (height * 0.28).round().clamp(8.0, 20.0) as u8;
    let corner = CornerRadius::same(radius);

    if enabled {
        let glow = lerp_color(ACCENT, ACCENT_HOVER, t);
        painter.rect_filled(
            rect.expand(3.0),
            CornerRadius::same(radius + 3),
            with_alpha(glow, if hovered { 42 } else { 22 }),
        );
    }

    let bg = if !enabled {
        ELEVATED
    } else if pressed {
        ACCENT_PRESSED
    } else {
        lerp_color(ACCENT, ACCENT_HOVER, t)
    };
    painter.rect_filled(rect, corner, bg);

    if enabled && response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(radius + 2),
            Stroke::new(1.5_f32, ACCENT_HOVER),
            StrokeKind::Outside,
        );
    }

    let text_color = if enabled { Color32::WHITE } else { TEXT_DIM };
    let galley = painter.layout_no_wrap(label.to_owned(), font_semibold(14.0), text_color);
    let icon_w = 16.0;
    let gap = 8.0;
    let total = icon_w + gap + galley.size().x;
    let start_x = rect.center().x - total / 2.0;
    let cy = rect.center().y;
    let ix = start_x + icon_w / 2.0;
    let stroke = Stroke::new(1.9_f32, text_color);
    // Down arrow
    painter.line_segment([pos2(ix, cy - 7.0), pos2(ix, cy + 1.5)], stroke);
    painter.line_segment([pos2(ix - 4.0, cy - 2.0), pos2(ix, cy + 2.5)], stroke);
    painter.line_segment([pos2(ix + 4.0, cy - 2.0), pos2(ix, cy + 2.5)], stroke);
    // Tray
    painter.line_segment([pos2(ix - 6.0, cy + 6.0), pos2(ix + 6.0, cy + 6.0)], stroke);

    painter.galley(
        pos2(
            start_x + icon_w + gap,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        text_color,
    );

    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Outlined button in a custom color (used for Cancel).
pub fn outline_button(
    ui: &mut Ui,
    label: &str,
    color: Color32,
    width: f32,
    height: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hov"), hovered, 0.12);
    let radius = CornerRadius::same((height * 0.28).round().clamp(8.0, 20.0) as u8);
    let p = ui.painter();

    if pressed {
        p.rect_filled(rect, radius, with_alpha(color, 55));
    } else if t > 0.0 {
        p.rect_filled(rect, radius, with_alpha(color, (20.0 * t) as u8));
    }
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(1.1_f32, with_alpha(color, 190)),
        StrokeKind::Inside,
    );

    // Small "stop" square icon
    let icon_color = if hovered { Color32::WHITE } else { color };
    let galley = p.layout_no_wrap(label.to_owned(), font_semibold(13.5), color);
    let icon_w = 10.0;
    let gap = 8.0;
    let total = icon_w + gap + galley.size().x;
    let start_x = rect.center().x - total / 2.0;
    let cy = rect.center().y;
    let sq = Rect::from_center_size(pos2(start_x + icon_w / 2.0, cy), vec2(9.0, 9.0));
    p.rect_filled(sq, CornerRadius::same(2), icon_color);
    p.galley(
        pos2(start_x + icon_w + gap, cy - galley.size().y / 2.0),
        galley,
        if hovered { Color32::WHITE } else { color },
    );

    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Custom rounded progress bar. `None` renders an indeterminate animation.
pub fn progress_bar(ui: &mut Ui, fraction: Option<f32>, height: f32, time: f64) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    let outer_r = CornerRadius::same((height / 2.0).round() as u8);
    p.rect_filled(rect, outer_r, Color32::from_rgb(0x0D, 0x12, 0x1B));
    p.rect_stroke(
        rect,
        outer_r,
        Stroke::new(1.0_f32, BORDER),
        StrokeKind::Inside,
    );

    let inner = rect.shrink(3.0);
    let inner_r = CornerRadius::same(((height - 6.0) / 2.0).max(1.0).round() as u8);
    match fraction {
        Some(f) => {
            let f = f.clamp(0.0, 1.0);
            if f > 0.0 {
                let w = (inner.width() * f).max(inner.height());
                let bar = Rect::from_min_size(inner.min, vec2(w.min(inner.width()), inner.height()));
                p.rect_filled(bar, inner_r, ACCENT);
                if f < 0.999 {
                    let head = pos2(bar.max.x - inner.height() / 2.0, inner.center().y);
                    p.circle_filled(head, inner.height() / 2.0, ACCENT_HOVER);
                }
            }
        }
        None => {
            let w = inner.width() * 0.28;
            let t = ((time * 0.9) % 1.0) as f32;
            let x = inner.min.x + (inner.width() + w) * t - w;
            let left = x.max(inner.min.x);
            let right = (x + w).min(inner.max.x);
            if right > left {
                let bar = Rect::from_min_max(pos2(left, inner.min.y), pos2(right, inner.max.y));
                p.rect_filled(bar, inner_r, with_alpha(ACCENT, 200));
            }
        }
    }
    resp
}

/// The app mark: rounded gradient-ish square with a play glyph.
pub fn logo(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    let r = (size * 0.28) as u8;
    p.rect_filled(
        rect.expand(2.5),
        CornerRadius::same(r + 2),
        with_alpha(ACCENT, 36),
    );
    p.rect_filled(rect, CornerRadius::same(r), ACCENT);
    // Delicate inner highlight for depth
    p.rect_stroke(
        rect.shrink(0.75),
        CornerRadius::same(r.saturating_sub(1)),
        Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 55)),
        StrokeKind::Inside,
    );
    // Play triangle
    let c = rect.center();
    let s = size;
    let pts = vec![
        pos2(c.x - s * 0.13, c.y - s * 0.20),
        pos2(c.x - s * 0.13, c.y + s * 0.20),
        pos2(c.x + s * 0.22, c.y),
    ];
    p.add(Shape::convex_polygon(pts, Color32::WHITE, Stroke::NONE));
}

/// Painter-drawn circular status badge.
pub fn badge(ui: &mut Ui, size: f32, bg: Color32, fg: Color32, kind: BadgeKind) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let r = size / 2.0;
    p.circle_filled(c, r, bg);
    let stroke = Stroke::new((size * 0.09).max(1.6), fg);
    match kind {
        BadgeKind::Check => {
            p.line_segment(
                [pos2(c.x - r * 0.42, c.y + r * 0.02), pos2(c.x - r * 0.10, c.y + r * 0.32)],
                stroke,
            );
            p.line_segment(
                [pos2(c.x - r * 0.10, c.y + r * 0.32), pos2(c.x + r * 0.44, c.y - r * 0.30)],
                stroke,
            );
        }
        BadgeKind::Cross => {
            let d = r * 0.32;
            p.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], stroke);
            p.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], stroke);
        }
        BadgeKind::Alert => {
            p.line_segment(
                [pos2(c.x, c.y - r * 0.42), pos2(c.x, c.y + r * 0.08)],
                stroke,
            );
            p.circle_filled(pos2(c.x, c.y + r * 0.34), stroke.width * 0.65, fg);
        }
    }
}

#[derive(Clone, Copy)]
pub enum BadgeKind {
    Check,
    Cross,
    Alert,
}

/// Small inline spinner dot pattern fallback not needed; egui::Spinner is used.
pub fn stat_block(ui: &mut Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            RichText::new(label)
                .font(font_semibold(10.0))
                .color(TEXT_DIM),
        );
        ui.label(RichText::new(value).font(font_medium(13.0)).color(TEXT));
    });
}

/// Helper to center a widget text and return the font used for labels.
pub fn label_font(size: f32) -> FontId {
    font_medium(size)
}

/// Paint a simple chevron-down (used by custom combo if needed).
pub fn chevron_down(p: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let s = Stroke::new(1.6_f32, color);
    let w = size * 0.5;
    let h = size * 0.28;
    p.line_segment(
        [
            pos2(center.x - w, center.y - h),
            pos2(center.x, center.y + h),
        ],
        s,
    );
    p.line_segment(
        [
            pos2(center.x + w, center.y - h),
            pos2(center.x, center.y + h),
        ],
        s,
    );
}
