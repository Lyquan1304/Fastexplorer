//! Vector icons painted with egui primitives (no icon font needed).

use crate::fsx::Kind;
use egui::{epaint::PathStroke, pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Back,
    Forward,
    Up,
    Refresh,
    Plus,
    Close,
    Search,
    Menu,
    Home,
    Desktop,
    Downloads,
    Documents,
    Pictures,
    Music,
    Videos,
    Drive,
    Usb,
    Network,
    Star,
    Cut,
    Copy,
    Paste,
    Rename,
    Trash,
    NewFolder,
    Sort,
    Folder,
    Check,
    ThisPc,
    ViewList,
    ViewGrid,
    ViewGallery,
    ViewColumns,
    Preview,
    Info,
    Undo,
    Redo,
    Zip,
    Command,
}

fn line(p: &Painter, a: Pos2, b: Pos2, s: Stroke) {
    p.line_segment([a, b], s);
}

fn poly(p: &Painter, pts: Vec<Pos2>, s: Stroke) {
    p.add(Shape::line(pts, PathStroke::new(s.width, s.color)));
}

pub fn folder(p: &Painter, r: Rect) {
    let w = r.width();
    let h = r.height();
    let back = Color32::from_rgb(58, 142, 230);
    let front = Color32::from_rgb(104, 196, 252);
    let tab = Rect::from_min_size(r.min + vec2(0.0, h * 0.12), vec2(w * 0.45, h * 0.3));
    p.rect_filled(tab, CornerRadius::same(2), back);
    let body_back = Rect::from_min_max(r.min + vec2(0.0, h * 0.26), r.max - vec2(0.0, h * 0.1));
    p.rect_filled(body_back, CornerRadius::same(2), back);
    let body = Rect::from_min_max(r.min + vec2(0.0, h * 0.4), r.max - vec2(0.0, h * 0.08));
    p.rect_filled(body, CornerRadius::same(2), front);
    // soft highlight along the top edge of the front panel
    let hl = Rect::from_min_size(body.min + vec2(1.0, 0.0), vec2(body.width() - 2.0, (h * 0.07).max(1.0)));
    p.rect_filled(hl, CornerRadius::same(1), Color32::from_white_alpha(120));
}

pub fn kind_color(k: Kind) -> Color32 {
    match k {
        Kind::Image => Color32::from_rgb(52, 185, 110),
        Kind::Video => Color32::from_rgb(150, 90, 220),
        Kind::Audio => Color32::from_rgb(235, 90, 150),
        Kind::Archive => Color32::from_rgb(235, 150, 40),
        Kind::Document => Color32::from_rgb(64, 130, 235),
        Kind::Code => Color32::from_rgb(30, 170, 175),
        Kind::Exec => Color32::from_rgb(110, 120, 140),
        _ => Color32::from_rgb(140, 148, 160),
    }
}

pub fn file(p: &Painter, r: Rect, kind: Kind, dark: bool) {
    let w = r.width() * 0.78;
    let page = Rect::from_center_size(r.center(), vec2(w, r.height()));
    let fill = if dark { Color32::from_gray(205) } else { Color32::from_gray(252) };
    let edge = if dark { Color32::from_gray(120) } else { Color32::from_gray(170) };
    let fold = page.height() * 0.28;
    let pts = vec![
        page.left_top(),
        pos2(page.right() - fold, page.top()),
        pos2(page.right(), page.top() + fold),
        page.right_bottom(),
        page.left_bottom(),
        page.left_top(),
    ];
    p.add(Shape::convex_polygon(pts.clone(), fill, PathStroke::new(1.0, edge)));
    let c = kind_color(kind);
    let band = Rect::from_min_max(
        pos2(page.left() + 1.5, page.bottom() - page.height() * 0.34),
        pos2(page.right() - 1.5, page.bottom() - 1.5),
    );
    p.rect_filled(band, CornerRadius::same(1), c);
    let s = Stroke::new(1.0, c.gamma_multiply(0.7));
    let y0 = page.top() + page.height() * 0.3;
    for i in 0..2 {
        let y = y0 + i as f32 * page.height() * 0.14;
        line(p, pos2(page.left() + 2.5, y), pos2(page.right() - 3.5 - i as f32 * 2.0, y), s);
    }
}

pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let s = Stroke::new((r * 0.16).max(1.3), color);
    match icon {
        Icon::Back | Icon::Forward => {
            let d = if icon == Icon::Back { -1.0 } else { 1.0 };
            line(p, pos2(c.x - d * r * 0.6, c.y), pos2(c.x + d * r * 0.6, c.y), s);
            poly(
                p,
                vec![
                    pos2(c.x + d * r * 0.05, c.y - r * 0.55),
                    pos2(c.x + d * r * 0.6, c.y),
                    pos2(c.x + d * r * 0.05, c.y + r * 0.55),
                ],
                s,
            );
        }
        Icon::Up => {
            line(p, pos2(c.x, c.y + r * 0.6), pos2(c.x, c.y - r * 0.6), s);
            poly(
                p,
                vec![
                    pos2(c.x - r * 0.55, c.y - r * 0.05),
                    pos2(c.x, c.y - r * 0.6),
                    pos2(c.x + r * 0.55, c.y - r * 0.05),
                ],
                s,
            );
        }
        Icon::Refresh => {
            let rad = r * 0.6;
            let pts: Vec<Pos2> = (0..=22)
                .map(|i| {
                    let a = -0.3 + i as f32 / 22.0 * 5.0;
                    pos2(c.x + rad * a.cos(), c.y + rad * a.sin())
                })
                .collect();
            let end = *pts.last().unwrap();
            poly(p, pts, s);
            poly(
                p,
                vec![pos2(end.x - r * 0.1, end.y - r * 0.5), end, pos2(end.x + r * 0.5, end.y - r * 0.1)],
                s,
            );
        }
        Icon::Plus => {
            line(p, pos2(c.x - r * 0.6, c.y), pos2(c.x + r * 0.6, c.y), s);
            line(p, pos2(c.x, c.y - r * 0.6), pos2(c.x, c.y + r * 0.6), s);
        }
        Icon::Close => {
            let k = r * 0.5;
            line(p, pos2(c.x - k, c.y - k), pos2(c.x + k, c.y + k), s);
            line(p, pos2(c.x - k, c.y + k), pos2(c.x + k, c.y - k), s);
        }
        Icon::Search => {
            p.circle_stroke(pos2(c.x - r * 0.12, c.y - r * 0.12), r * 0.5, s);
            line(p, pos2(c.x + r * 0.25, c.y + r * 0.25), pos2(c.x + r * 0.7, c.y + r * 0.7), s);
        }
        Icon::Menu => {
            for dy in [-0.5, 0.0, 0.5] {
                line(p, pos2(c.x - r * 0.6, c.y + dy * r), pos2(c.x + r * 0.6, c.y + dy * r), s);
            }
        }
        Icon::Home => {
            poly(
                p,
                vec![
                    pos2(c.x - r * 0.75, c.y - r * 0.05),
                    pos2(c.x, c.y - r * 0.75),
                    pos2(c.x + r * 0.75, c.y - r * 0.05),
                ],
                s,
            );
            poly(
                p,
                vec![
                    pos2(c.x - r * 0.5, c.y - r * 0.15),
                    pos2(c.x - r * 0.5, c.y + r * 0.7),
                    pos2(c.x + r * 0.5, c.y + r * 0.7),
                    pos2(c.x + r * 0.5, c.y - r * 0.15),
                ],
                s,
            );
        }
        Icon::Desktop | Icon::ThisPc => {
            let m = Rect::from_center_size(pos2(c.x, c.y - r * 0.12), vec2(r * 1.6, r * 1.1));
            p.rect_stroke(m, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            line(p, pos2(c.x, m.bottom()), pos2(c.x, m.bottom() + r * 0.35), s);
            line(p, pos2(c.x - r * 0.4, c.y + r * 0.75), pos2(c.x + r * 0.4, c.y + r * 0.75), s);
        }
        Icon::Downloads => {
            line(p, pos2(c.x, c.y - r * 0.7), pos2(c.x, c.y + r * 0.3), s);
            poly(
                p,
                vec![pos2(c.x - r * 0.45, c.y - r * 0.15), pos2(c.x, c.y + r * 0.3), pos2(c.x + r * 0.45, c.y - r * 0.15)],
                s,
            );
            poly(
                p,
                vec![pos2(c.x - r * 0.7, c.y + r * 0.2), pos2(c.x - r * 0.7, c.y + r * 0.7), pos2(c.x + r * 0.7, c.y + r * 0.7), pos2(c.x + r * 0.7, c.y + r * 0.2)],
                s,
            );
        }
        Icon::Documents => {
            let m = Rect::from_center_size(c, vec2(r * 1.3, r * 1.7));
            p.rect_stroke(m, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            for dy in [-0.3, 0.1, 0.5] {
                line(p, pos2(m.left() + r * 0.25, c.y + dy * r), pos2(m.right() - r * 0.25, c.y + dy * r), s);
            }
        }
        Icon::Pictures => {
            let m = Rect::from_center_size(c, vec2(r * 1.7, r * 1.4));
            p.rect_stroke(m, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            poly(p, vec![pos2(m.left(), m.bottom() - 2.0), pos2(c.x - r * 0.2, c.y - r * 0.1), pos2(c.x + r * 0.2, c.y + r * 0.3), pos2(c.x + r * 0.45, c.y), pos2(m.right(), m.bottom() - 2.0)], s);
        }
        Icon::Music => {
            p.circle_stroke(pos2(c.x - r * 0.3, c.y + r * 0.5), r * 0.3, s);
            line(p, pos2(c.x, c.y + r * 0.5), pos2(c.x, c.y - r * 0.7), s);
            line(p, pos2(c.x, c.y - r * 0.7), pos2(c.x + r * 0.5, c.y - r * 0.4), s);
        }
        Icon::Videos => {
            let m = Rect::from_center_size(c, vec2(r * 1.7, r * 1.3));
            p.rect_stroke(m, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            p.add(Shape::convex_polygon(
                vec![pos2(c.x - r * 0.2, c.y - r * 0.35), pos2(c.x + r * 0.35, c.y), pos2(c.x - r * 0.2, c.y + r * 0.35)],
                color,
                PathStroke::NONE,
            ));
        }
        Icon::Drive | Icon::Usb | Icon::Network => {
            let m = Rect::from_center_size(c, vec2(r * 1.8, r * 1.0));
            p.rect_stroke(m, CornerRadius::same(3), s, egui::StrokeKind::Inside);
            p.circle_filled(pos2(m.right() - r * 0.3, c.y), r * 0.1, color);
            line(p, pos2(m.left() + r * 0.25, c.y), pos2(m.left() + r * 0.8, c.y), s);
        }
        Icon::Star => {
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                    let rad = if i % 2 == 0 { r * 0.85 } else { r * 0.38 };
                    pos2(c.x + rad * a.cos(), c.y + rad * a.sin())
                })
                .collect();
            p.add(Shape::closed_line(pts, PathStroke::new(s.width, s.color)));
        }
        Icon::Cut => {
            p.circle_stroke(pos2(c.x - r * 0.4, c.y + r * 0.5), r * 0.25, s);
            p.circle_stroke(pos2(c.x + r * 0.4, c.y + r * 0.5), r * 0.25, s);
            line(p, pos2(c.x - r * 0.3, c.y + r * 0.3), pos2(c.x + r * 0.35, c.y - r * 0.75), s);
            line(p, pos2(c.x + r * 0.3, c.y + r * 0.3), pos2(c.x - r * 0.35, c.y - r * 0.75), s);
        }
        Icon::Copy => {
            let a = Rect::from_min_size(pos2(c.x - r * 0.7, c.y - r * 0.55), vec2(r * 1.0, r * 1.2));
            let b = Rect::from_min_size(pos2(c.x - r * 0.3, c.y - r * 0.8), vec2(r * 1.0, r * 1.2));
            p.rect_stroke(a, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            p.rect_stroke(b, CornerRadius::same(2), s, egui::StrokeKind::Inside);
        }
        Icon::Paste => {
            let m = Rect::from_center_size(pos2(c.x, c.y + r * 0.1), vec2(r * 1.4, r * 1.6));
            p.rect_stroke(m, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            let clip = Rect::from_center_size(pos2(c.x, m.top()), vec2(r * 0.7, r * 0.35));
            p.rect_filled(clip, CornerRadius::same(2), color);
        }
        Icon::Rename => {
            let m = Rect::from_center_size(c, vec2(r * 1.8, r * 1.0));
            p.rect_stroke(m, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            line(p, pos2(c.x - r * 0.1, c.y - r * 0.6), pos2(c.x - r * 0.1, c.y + r * 0.6), s);
        }
        Icon::Trash => {
            line(p, pos2(c.x - r * 0.7, c.y - r * 0.5), pos2(c.x + r * 0.7, c.y - r * 0.5), s);
            line(p, pos2(c.x - r * 0.2, c.y - r * 0.75), pos2(c.x + r * 0.2, c.y - r * 0.75), s);
            poly(
                p,
                vec![pos2(c.x - r * 0.5, c.y - r * 0.5), pos2(c.x - r * 0.4, c.y + r * 0.8), pos2(c.x + r * 0.4, c.y + r * 0.8), pos2(c.x + r * 0.5, c.y - r * 0.5)],
                s,
            );
        }
        Icon::NewFolder => {
            folder(p, Rect::from_center_size(pos2(c.x - r * 0.1, c.y + r * 0.05), vec2(r * 1.6, r * 1.3)));
            line(p, pos2(c.x + r * 0.55, c.y - r * 0.75), pos2(c.x + r * 0.55, c.y - r * 0.15), s);
            line(p, pos2(c.x + r * 0.25, c.y - r * 0.45), pos2(c.x + r * 0.85, c.y - r * 0.45), s);
        }
        Icon::Sort => {
            for (i, w) in [1.4, 1.0, 0.6].iter().enumerate() {
                let y = c.y + (i as f32 - 1.0) * r * 0.55;
                line(p, pos2(c.x - r * 0.7, y), pos2(c.x - r * 0.7 + r * w, y), s);
            }
        }
        Icon::Folder => folder(p, Rect::from_center_size(c, vec2(r * 1.8, r * 1.5))),
        Icon::ViewList => {
            for dy in [-0.55f32, 0.0, 0.55] {
                p.circle_filled(pos2(c.x - r * 0.65, c.y + dy * r), r * 0.1, color);
                line(p, pos2(c.x - r * 0.3, c.y + dy * r), pos2(c.x + r * 0.7, c.y + dy * r), s);
            }
        }
        Icon::ViewGrid => {
            for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let m = Rect::from_center_size(pos2(c.x + dx * r * 0.42, c.y + dy * r * 0.42), vec2(r * 0.68, r * 0.68));
                p.rect_stroke(m, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            }
        }
        Icon::ViewGallery => {
            let big = Rect::from_center_size(pos2(c.x, c.y - r * 0.28), vec2(r * 1.7, r * 1.05));
            p.rect_stroke(big, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            for dx in [-0.62f32, 0.0, 0.62] {
                let m = Rect::from_center_size(pos2(c.x + dx * r, c.y + r * 0.72), vec2(r * 0.46, r * 0.4));
                p.rect_stroke(m, CornerRadius::same(1), s, egui::StrokeKind::Inside);
            }
        }
        Icon::ViewColumns => {
            let m = Rect::from_center_size(c, vec2(r * 1.8, r * 1.5));
            p.rect_stroke(m, CornerRadius::same(3), s, egui::StrokeKind::Inside);
            for dx in [-0.3f32, 0.3] {
                line(p, pos2(c.x + dx * r, m.top()), pos2(c.x + dx * r, m.bottom()), s);
            }
        }
        Icon::Preview => {
            let m = Rect::from_center_size(c, vec2(r * 1.8, r * 1.5));
            p.rect_stroke(m, CornerRadius::same(3), s, egui::StrokeKind::Inside);
            line(p, pos2(c.x + r * 0.3, m.top()), pos2(c.x + r * 0.3, m.bottom()), s);
        }
        Icon::Info => {
            p.circle_stroke(c, r * 0.8, s);
            line(p, pos2(c.x, c.y - r * 0.05), pos2(c.x, c.y + r * 0.4), s);
            p.circle_filled(pos2(c.x, c.y - r * 0.35), r * 0.09, color);
        }
        Icon::Undo | Icon::Redo => {
            let d = if icon == Icon::Undo { -1.0 } else { 1.0 };
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + d * (i as f32 / 14.0) * 3.0 * -1.0;
                    pos2(c.x + r * 0.55 * a.cos(), c.y + r * 0.1 + r * 0.5 * a.sin())
                })
                .collect();
            poly(p, pts, s);
            poly(p, vec![pos2(c.x + d * r * 0.1, c.y - r * 0.75), pos2(c.x - d * r * 0.35, c.y - r * 0.4), pos2(c.x + d * r * 0.1, c.y - r * 0.05)], s);
        }
        Icon::Zip => {
            let m = Rect::from_center_size(c, vec2(r * 1.3, r * 1.7));
            p.rect_stroke(m, CornerRadius::same(2), s, egui::StrokeKind::Inside);
            for i in 0..4 {
                let y = m.top() + r * 0.2 + i as f32 * r * 0.38;
                let x = if i % 2 == 0 { c.x - r * 0.12 } else { c.x + r * 0.12 };
                line(p, pos2(x - r * 0.12, y), pos2(x + r * 0.12, y), s);
            }
        }
        Icon::Command => {
            let m = Rect::from_center_size(c, vec2(r * 1.4, r * 1.4));
            p.rect_stroke(m, CornerRadius::same(3), s, egui::StrokeKind::Inside);
            poly(p, vec![pos2(c.x - r * 0.3, c.y - r * 0.25), pos2(c.x, c.y), pos2(c.x - r * 0.3, c.y + r * 0.25)], s);
            line(p, pos2(c.x + r * 0.05, c.y + r * 0.3), pos2(c.x + r * 0.35, c.y + r * 0.3), s);
        }
        Icon::Check => {
            poly(p, vec![pos2(c.x - r * 0.6, c.y), pos2(c.x - r * 0.15, c.y + r * 0.5), pos2(c.x + r * 0.65, c.y - r * 0.5)], s);
        }
    }
}
