#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod download;
mod model;
mod theme;
mod tools;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ytdlp-gui")
            .with_app_id("ytdlp-gui")
            .with_inner_size([1060.0, 820.0])
            .with_min_inner_size([880.0, 660.0])
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "ytdlp-gui",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

/// Procedurally generated window icon: rounded indigo square with a play glyph.
fn app_icon() -> egui::IconData {
    const SIZE: u32 = 128;
    let mut rgba: Vec<u8> = Vec::with_capacity((SIZE * SIZE * 4) as usize);

    let aa = 1.0 / SIZE as f32;
    let margin = 0.03_f32;
    let radius = 0.24_f32;
    let half = 0.5 - margin;

    // Play triangle vertices (clockwise).
    let a = (0.365_f32, 0.285_f32);
    let b = (0.365_f32, 0.715_f32);
    let c = (0.715_f32, 0.500_f32);

    for y in 0..SIZE {
        for x in 0..SIZE {
            let u = (x as f32 + 0.5) / SIZE as f32;
            let v = (y as f32 + 0.5) / SIZE as f32;
            let v = v.clamp(0.0, 1.0);

            // Signed distance to the rounded square.
            let qx = (u - 0.5).abs() - (half - radius);
            let qy = (v - 0.5).abs() - (half - radius);
            let dist = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt()
                + qx.max(qy).min(0.0)
                - radius;
            let cover = (0.5 - dist / aa).clamp(0.0, 1.0);
            if cover <= 0.0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            // Vertical gradient #6E8BFF -> #4C63E6.
            let t = v;
            let br = lerp_u8(0x6E, 0x4C, t);
            let bg = lerp_u8(0x8B, 0x63, t);
            let bb = lerp_u8(0xFF, 0xE6, t);

            // Play glyph coverage.
            let inside = point_in_triangle(u, v, a, b, c);
            let d_edge = dist_segment(u, v, a, b)
                .min(dist_segment(u, v, b, c))
                .min(dist_segment(u, v, c, a));
            let tri = if inside {
                (0.5 + d_edge / aa).clamp(0.0, 1.0)
            } else {
                (0.5 - d_edge / aa).clamp(0.0, 1.0)
            };

            let r = lerp_u8(br, 255, tri);
            let g = lerp_u8(bg, 255, tri);
            let bl = lerp_u8(bb, 255, tri);
            let alpha = (cover * 255.0).round().clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[r, g, bl, alpha]);
        }
    }

    egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (bx - ax) * (py - ay) - (by - ay) * (px - ax)
}

fn point_in_triangle(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let d1 = edge(a.0, a.1, b.0, b.1, px, py);
    let d2 = edge(b.0, b.1, c.0, c.1, px, py);
    let d3 = edge(c.0, c.1, a.0, a.1, px, py);
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

fn dist_segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let vx = b.0 - a.0;
    let vy = b.1 - a.1;
    let wx = px - a.0;
    let wy = py - a.1;
    let len2 = vx * vx + vy * vy;
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
    };
    let dx = px - (a.0 + vx * t);
    let dy = py - (a.1 + vy * t);
    (dx * dx + dy * dy).sqrt()
}
