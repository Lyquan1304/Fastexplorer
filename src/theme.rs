//! Look & feel: macOS-inspired palette and "liquid glass" surfaces.

use egui::epaint::{Mesh, Shadow};
use egui::{pos2, vec2, Color32, Context, CornerRadius, Frame, LayerId, Margin, Rect, Shape, Stroke};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU8, Ordering};

static ACCENT: AtomicU8 = AtomicU8::new(0);
static GLASS: AtomicBool = AtomicBool::new(true);
static OS_BLUR: AtomicBool = AtomicBool::new(false);
/// 0 = none, otherwise 0xFF000000 | rgb: accent colour from user.json.
static CUSTOM_ACCENT: AtomicU32 = AtomicU32::new(0);
/// 0 = default, otherwise 1 + glass card alpha (0..=255) from user.json.
static CARD_ALPHA: AtomicU16 = AtomicU16::new(0);

/// Apply the theme section of user.json (None = built-in look).
pub fn set_custom(accent: Option<[u8; 3]>, opacity_pct: Option<u8>) {
    let a = accent.map_or(0, |[r, g, b]| 0xFF00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32);
    CUSTOM_ACCENT.store(a, Ordering::Relaxed);
    let o = opacity_pct.map_or(0, |p| 1 + (p.min(100) as u16 * 255 / 100));
    CARD_ALPHA.store(o, Ordering::Relaxed);
}

pub const ACCENT_NAMES: [(&str, &str); 7] = [
    ("Xanh dương", "Blue"),
    ("Tím", "Purple"),
    ("Hồng", "Pink"),
    ("Đỏ", "Red"),
    ("Cam", "Orange"),
    ("Xanh lá", "Green"),
    ("Xám than", "Graphite"),
];

pub fn set_accent(i: u8) {
    ACCENT.store(i.min(6), Ordering::Relaxed);
}
pub fn set_glass(on: bool) {
    GLASS.store(on, Ordering::Relaxed);
}
pub fn set_os_blur(on: bool) {
    OS_BLUR.store(on, Ordering::Relaxed);
}
pub fn glass() -> bool {
    GLASS.load(Ordering::Relaxed)
}
/// True when the OS itself blurs what is behind the (transparent) window.
pub fn os_blur() -> bool {
    OS_BLUR.load(Ordering::Relaxed) && glass()
}

/// Apple system colours.
pub fn accent_of(dark: bool, idx: u8) -> Color32 {
    let (d, l) = match idx {
        1 => ((191, 90, 242), (175, 82, 222)),
        2 => ((255, 55, 95), (255, 45, 85)),
        3 => ((255, 69, 58), (255, 59, 48)),
        4 => ((255, 159, 10), (255, 149, 0)),
        5 => ((50, 215, 75), (40, 205, 65)),
        6 => ((152, 152, 157), (142, 142, 147)),
        _ => ((10, 132, 255), (0, 122, 255)),
    };
    let (r, g, b) = if dark { d } else { l };
    Color32::from_rgb(r, g, b)
}

pub fn accent(dark: bool) -> Color32 {
    let c = CUSTOM_ACCENT.load(Ordering::Relaxed);
    if c != 0 {
        return Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    }
    accent_of(dark, ACCENT.load(Ordering::Relaxed))
}

/// Fill of the floating cards (sidebar, file area, preview).
pub fn card_fill(dark: bool) -> Color32 {
    let ca = CARD_ALPHA.load(Ordering::Relaxed);
    if ca > 0 && glass() {
        let a = (ca - 1) as u8;
        return if dark { Color32::from_rgba_unmultiplied(30, 30, 36, a) } else { Color32::from_rgba_unmultiplied(255, 255, 255, a) };
    }
    match (glass(), dark) {
        (true, true) => Color32::from_rgba_unmultiplied(30, 30, 36, if os_blur() { 170 } else { 205 }),
        (true, false) => Color32::from_rgba_unmultiplied(255, 255, 255, if os_blur() { 185 } else { 215 }),
        (false, true) => Color32::from_rgb(36, 36, 40),
        (false, false) => Color32::from_rgb(252, 252, 254),
    }
}

pub fn card_stroke(dark: bool) -> Stroke {
    match (glass(), dark) {
        (true, true) => Stroke::new(1.0, Color32::from_white_alpha(52)),
        (true, false) => Stroke::new(1.0, Color32::from_white_alpha(210)),
        (false, true) => Stroke::new(1.0, Color32::from_white_alpha(30)),
        (false, false) => Stroke::new(1.0, Color32::from_black_alpha(36)),
    }
}

/// Subtle fill for pills (address bar, search field, segmented control).
pub fn pill_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_white_alpha(if glass() { 30 } else { 24 })
    } else {
        Color32::from_black_alpha(if glass() { 24 } else { 18 })
    }
}

pub fn hover_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_white_alpha(34)
    } else {
        Color32::from_black_alpha(26)
    }
}

pub fn zebra_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_white_alpha(11)
    } else {
        Color32::from_black_alpha(10)
    }
}

pub fn card_frame(dark: bool, outer: Margin, inner: Margin) -> Frame {
    let mut f = Frame::new()
        .fill(card_fill(dark))
        .stroke(card_stroke(dark))
        .corner_radius(CornerRadius::same(14))
        .outer_margin(outer)
        .inner_margin(inner);
    if !glass() {
        f = f.shadow(Shadow { offset: [0, 2], blur: 12, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 28 }) });
    }
    f
}

/// Soft wallpaper-like backdrop, used when the OS does not blur for us.
pub fn paint_backdrop(ctx: &Context, rect: Rect, dark: bool) {
    let p = ctx.layer_painter(LayerId::background());
    let (a, b, c, d) = if dark {
        (
            Color32::from_rgb(14, 18, 36),
            Color32::from_rgb(34, 20, 56),
            Color32::from_rgb(12, 30, 48),
            Color32::from_rgb(26, 16, 40),
        )
    } else {
        (
            Color32::from_rgb(206, 222, 252),
            Color32::from_rgb(244, 218, 240),
            Color32::from_rgb(214, 238, 248),
            Color32::from_rgb(250, 232, 220),
        )
    };
    let mut m = Mesh::default();
    m.colored_vertex(rect.left_top(), a);
    m.colored_vertex(rect.right_top(), b);
    m.colored_vertex(rect.right_bottom(), d);
    m.colored_vertex(rect.left_bottom(), c);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
    let w = rect.width();
    let h = rect.height();
    let blobs = [
        (pos2(rect.left() + w * 0.18, rect.top() + h * 0.2), h * 0.7, accent_of(dark, 0), 90),
        (pos2(rect.left() + w * 0.82, rect.top() + h * 0.3), h * 0.6, accent_of(dark, 1), 80),
        (pos2(rect.left() + w * 0.55, rect.top() + h * 0.95), h * 0.7, accent_of(dark, 2), 60),
    ];
    for (center, r, col, alpha) in blobs {
        let alpha = if dark { alpha } else { alpha / 2 };
        let c0 = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha);
        let mut m = Mesh::default();
        m.colored_vertex(center, c0);
        let n = 40;
        for i in 0..=n {
            let t = i as f32 / n as f32 * std::f32::consts::TAU;
            m.colored_vertex(center + vec2(t.cos(), t.sin()) * r, Color32::TRANSPARENT);
        }
        for i in 1..=n {
            m.add_triangle(0, i, i + 1);
        }
        p.add(Shape::mesh(m));
    }
}
