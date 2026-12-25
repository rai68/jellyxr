//! JellyXR's own mouse pointer, drawn in code (no cursor theme needed: inside
//! gamescope X11 apps otherwise get the bare X server "X" cursor).
//! The cursor is set on the window; the embedded video inherits it.

use gtk::gdk;
use gtk::prelude::*;
use gtk::glib;

/// (id, label, colour) of the cursor colours offered in Settings.
pub const COLORS: &[(&str, &str, &str)] = &[
    ("blue", "Blue", "#00A4DC"),
    ("white", "White", "#FFFFFF"),
    ("pink", "Pink", "#FF4FA3"),
    ("purple", "Purple", "#A970FF"),
    ("green", "Green", "#3DDC84"),
    ("yellow", "Yellow", "#FFD23F"),
    ("orange", "Orange", "#FF8A3D"),
    ("red", "Red", "#FF5252"),
];

pub const STYLES: &[(&str, &str)] = &[("dot", "Dot"), ("ring", "Ring"), ("arrow", "Arrow"), ("system", "System")];

pub const SIZES: &[(&str, &str)] = &[("14", "Small"), ("28", "Medium"), ("48", "Large")];

fn rgb(id: &str) -> (f64, f64, f64) {
    let hex = COLORS.iter().find(|c| c.0 == id).map(|c| c.2).unwrap_or("#00A4DC");
    let v = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) as f64 / 255.0;
    (v(1), v(3), v(5))
}

/// Coverage of a shape at a pixel: smooth 1 px edge (signed distance `d`, negative inside).
fn cover(d: f64) -> f64 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Distance from point p to segment a–b.
fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

/// Signed distance to a closed polygon (negative inside; even-odd rule).
fn poly_dist(p: (f64, f64), v: &[(f64, f64)]) -> f64 {
    let mut d = f64::MAX;
    let mut inside = false;
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        d = d.min(seg_dist(p, a, b));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

/// Draw the cursor: returns the texture and its hotspot.
pub fn texture(style: &str, color: &str, size: i32) -> (gdk::Texture, i32, i32) {
    let s = size.clamp(12, 96);
    let px = (s + 8) as usize; // room for the shadow
    let (r, g, b) = rgb(color);
    let mut buf = vec![0u8; px * px * 4];
    let c = px as f64 / 2.0;
    let sf = s as f64;
    let arrow = style == "arrow";
    // arrow: tip at (3,3), pointing up-left
    let o = 3.0;
    // notched pointer, tip at top-left
    let pt = |x: f64, y: f64| (o + sf * x, o + sf * y);
    let shape = [pt(0.0, 0.0), pt(0.30, 0.98), pt(0.46, 0.46), pt(0.98, 0.30)];
    let arrow_cov = |p: (f64, f64), inset: f64| cover(poly_dist(p, &shape) + inset);
    for y in 0..px {
        for x in 0..px {
            let p = (x as f64 + 0.5, y as f64 + 0.5);
            // (shape colour coverage, white outline coverage, shadow coverage)
            let (fill, edge, shadow) = match style {
                "ring" => {
                    let d = ((p.0 - c).powi(2) + (p.1 - c).powi(2)).sqrt();
                    let (ro, ri) = (sf / 2.0, sf / 2.0 - (sf * 0.16).max(2.5));
                    let ring = cover(d - ro + 1.0) * cover(ri + 1.0 - d);
                    let outline = cover(d - ro - 0.5) * cover(ri - 0.5 - d) - ring;
                    let shadow = cover(d - ro - 2.5) * cover(ri - 2.5 - d) * 0.35;
                    (ring, outline.max(0.0), shadow)
                }
                _ if arrow => {
                    let fill = arrow_cov(p, 1.6);
                    let shadow = arrow_cov((p.0 - 1.5, p.1 - 2.0), -1.5) * 0.4;
                    (fill, (arrow_cov(p, 0.0) - fill).max(0.0), shadow)
                }
                _ => {
                    let d = ((p.0 - c).powi(2) + (p.1 - c).powi(2)).sqrt();
                    let rad = sf / 2.0;
                    let dot = cover(d - rad + 2.0);
                    let outline = cover(d - rad) - dot;
                    let shadow = cover(d - rad - 2.5) * 0.35;
                    (dot, outline.max(0.0), shadow)
                }
            };
            // composite: shadow (black), then white outline, then colour (straight alpha)
            let mut a = shadow;
            let (mut cr, mut cg, mut cb) = (0.0, 0.0, 0.0);
            let over = |src: (f64, f64, f64), sa: f64, dst: (f64, f64, f64), da: f64| -> ((f64, f64, f64), f64) {
                let oa = sa + da * (1.0 - sa);
                if oa <= 0.0 {
                    return ((0.0, 0.0, 0.0), 0.0);
                }
                let mix = |s: f64, d: f64| (s * sa + d * da * (1.0 - sa)) / oa;
                ((mix(src.0, dst.0), mix(src.1, dst.1), mix(src.2, dst.2)), oa)
            };
            let (fill_rgb, edge_rgb) = ((r, g, b), (1.0, 1.0, 1.0));
            let ((r1, g1, b1), a1) = over(edge_rgb, edge, (cr, cg, cb), a);
            (cr, cg, cb, a) = (r1, g1, b1, a1);
            let ((r2, g2, b2), a2) = over(fill_rgb, fill, (cr, cg, cb), a);
            (cr, cg, cb, a) = (r2, g2, b2, a2);
            let i = (y * px + x) * 4;
            buf[i] = (cr * 255.0).round() as u8;
            buf[i + 1] = (cg * 255.0).round() as u8;
            buf[i + 2] = (cb * 255.0).round() as u8;
            buf[i + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    let tex = gdk::MemoryTexture::new(
        px as i32,
        px as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(buf),
        px * 4,
    );
    let (hx, hy) = if arrow { (3, 3) } else { (px as i32 / 2, px as i32 / 2) };
    (tex.upcast(), hx, hy)
}

/// The cursor for the window, or None for "system" (the display's own pointer).
pub fn make(style: &str, color: &str, size: i32) -> Option<gdk::Cursor> {
    if style == "system" {
        return gdk::Cursor::from_name("default", None);
    }
    let (tex, hx, hy) = texture(style, color, size);
    Some(gdk::Cursor::from_texture(&tex, hx, hy, None))
}
