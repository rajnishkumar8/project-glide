//! Original atmospheric twilight backdrop painted procedurally with egui.
//! Zero external image assets, instant startup, crisp at any DPI scale.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};

/// Paints a smooth vertical gradient, subtle stars, and three layered mountain silhouettes.
pub fn paint_sky(ui: &egui::Ui, rect: Rect, dark: bool) {
    let painter = ui.painter_at(rect);

    // 1. Multi-stop vertical twilight gradient
    let (top, mid, bot) = if dark {
        (
            Color32::from_rgb(9, 20, 34),
            Color32::from_rgb(16, 40, 62),
            Color32::from_rgb(20, 56, 74),
        )
    } else {
        (
            Color32::from_rgb(214, 232, 246),
            Color32::from_rgb(228, 241, 249),
            Color32::from_rgb(240, 247, 250),
        )
    };
    let bands = 16;
    let h = rect.height() / bands as f32;
    for i in 0..bands {
        let t = (i as f32 + 0.5) / bands as f32;
        let color = if t < 0.5 {
            lerp_color(top, mid, t * 2.0)
        } else {
            lerp_color(mid, bot, (t - 0.5) * 2.0)
        };
        let band = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + i as f32 * h - 0.5),
            Pos2::new(rect.right(), rect.top() + (i + 1) as f32 * h + 0.5),
        );
        painter.rect_filled(band, 0.0, color);
    }

    // 2. Subtle starfield (dark mode only)
    if dark {
        let stars: [(f32, f32, f32, u8); 22] = [
            (0.08, 0.12, 1.1, 140),
            (0.15, 0.24, 0.9, 100),
            (0.22, 0.09, 1.2, 165),
            (0.29, 0.18, 0.8, 90),
            (0.36, 0.07, 1.0, 120),
            (0.42, 0.21, 0.9, 80),
            (0.48, 0.11, 1.3, 175),
            (0.55, 0.17, 0.8, 95),
            (0.61, 0.08, 1.1, 150),
            (0.67, 0.22, 1.0, 110),
            (0.73, 0.13, 0.9, 130),
            (0.79, 0.06, 1.2, 160),
            (0.85, 0.19, 0.8, 95),
            (0.91, 0.10, 1.1, 145),
            (0.12, 0.34, 0.8, 70),
            (0.26, 0.31, 0.9, 65),
            (0.44, 0.29, 0.8, 60),
            (0.58, 0.33, 0.9, 70),
            (0.74, 0.28, 0.8, 65),
            (0.89, 0.32, 0.9, 75),
            (0.04, 0.21, 1.0, 105),
            (0.95, 0.25, 1.0, 110),
        ];
        for (fx, fy, rad, alpha) in stars {
            let pos = Pos2::new(
                rect.left() + rect.width() * fx,
                rect.top() + rect.height() * fy,
            );
            painter.circle_filled(pos, rad, Color32::from_rgba_unmultiplied(210, 238, 250, alpha));
        }
    }

    // 3. Soft horizon glow behind the ridge
    let glow_center = Pos2::new(rect.center().x, rect.top() + rect.height() * 0.72);
    let glow_color = if dark {
        Color32::from_rgba_unmultiplied(45, 212, 191, 20)
    } else {
        Color32::from_rgba_unmultiplied(45, 212, 191, 28)
    };
    painter.circle_filled(glow_center, rect.width() * 0.42, glow_color);

    // 4. Three layered mountain ridges
    let (far, mid_ridge, near) = if dark {
        (
            Color32::from_rgba_unmultiplied(24, 52, 74, 215),
            Color32::from_rgba_unmultiplied(15, 36, 54, 235),
            Color32::from_rgba_unmultiplied(9, 22, 34, 250),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(180, 206, 224, 180),
            Color32::from_rgba_unmultiplied(155, 188, 210, 190),
            Color32::from_rgba_unmultiplied(132, 170, 196, 170),
        )
    };

    paint_ridge(
        &painter,
        rect,
        &[
            (0.0, 0.74),
            (0.11, 0.62),
            (0.22, 0.69),
            (0.35, 0.56),
            (0.49, 0.66),
            (0.62, 0.54),
            (0.75, 0.65),
            (0.87, 0.58),
            (1.0, 0.71),
        ],
        far,
    );
    paint_ridge(
        &painter,
        rect,
        &[
            (0.0, 0.80),
            (0.14, 0.68),
            (0.27, 0.76),
            (0.42, 0.65),
            (0.56, 0.74),
            (0.71, 0.63),
            (0.84, 0.73),
            (1.0, 0.79),
        ],
        mid_ridge,
    );
    paint_ridge(
        &painter,
        rect,
        &[
            (0.0, 0.88),
            (0.18, 0.78),
            (0.34, 0.85),
            (0.52, 0.76),
            (0.68, 0.84),
            (0.86, 0.77),
            (1.0, 0.86),
        ],
        near,
    );
}

fn paint_ridge(painter: &egui::Painter, rect: Rect, profile: &[(f32, f32)], fill: Color32) {
    let bottom = rect.bottom() + 1.0;
    for seg in profile.windows(2) {
        let [(x0, y0), (x1, y1)] = [seg[0], seg[1]];
        let p0 = Pos2::new(rect.left() + rect.width() * x0 - 0.5, rect.top() + rect.height() * y0);
        let p1 = Pos2::new(rect.left() + rect.width() * x1 + 0.5, rect.top() + rect.height() * y1);
        let p2 = Pos2::new(p1.x, bottom);
        let p3 = Pos2::new(p0.x, bottom);
        painter.add(Shape::convex_polygon(vec![p0, p1, p2, p3], fill, Stroke::NONE));
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

/// Paints Glide's crisp two-wing vector emblem at `size`.
pub fn paint_logo(ui: &mut egui::Ui, size: Vec2, primary: Color32, accent: Color32) {
    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let sx = size.x / 28.0;
    let sy = size.y / 24.0;
    let pt = |x: f32, y: f32| Pos2::new(r.left() + x * sx, r.top() + y * sy);
    ui.painter().add(Shape::convex_polygon(
        vec![pt(0.0, 11.0), pt(27.0, 1.0), pt(10.0, 15.0)],
        primary,
        Stroke::NONE,
    ));
    ui.painter().add(Shape::convex_polygon(
        vec![pt(10.0, 17.0), pt(27.0, 1.0), pt(15.0, 24.0)],
        accent,
        Stroke::NONE,
    ));
}

/// Paints a smooth animated horizontal bar meter for live voice input.
pub fn paint_voice_bars(ui: &mut egui::Ui, level: f32, active: bool, accent: Color32, muted: Color32) {
    let size = Vec2::new(72.0, 22.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let bars = 12;
    let step = rect.width() / bars as f32;
    let t = ui.input(|i| i.time) as f32;
    for i in 0..bars {
        let phase = (i as f32 * 0.65 + t * 9.0).sin().abs();
        let envelope = 1.0 - ((i as f32 / (bars - 1) as f32) - 0.5).abs() * 1.4;
        let h_frac = if active {
            (0.18 + (level * 0.95 + phase * 0.25) * envelope.max(0.35)).clamp(0.18, 1.0)
        } else {
            0.16
        };
        let bh = rect.height() * h_frac;
        let cx = rect.left() + step * (i as f32 + 0.5);
        let bar = Rect::from_center_size(Pos2::new(cx, rect.center().y), Vec2::new(3.0, bh));
        let col = if active { accent } else { muted };
        ui.painter().rect_filled(bar, 2.0, col);
    }
}
