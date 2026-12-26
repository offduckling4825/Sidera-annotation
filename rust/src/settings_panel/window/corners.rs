//! Shape the outside of the settings window without masking the entire frame.
#[cfg(unix)]
use super::R;
use tiny_skia::{BlendMode, FillRule, Paint, PathBuilder, Pixmap, Transform};

pub(crate) const RADIUS: f32 = 8.0;

fn radius(w: i32, h: i32, scale: f32) -> f32 {
    (RADIUS * scale).min(w.min(h) as f32 * 0.5)
}

/// Erase just the four wedges after drawing the title bar, dialogs and ripples.
pub(crate) fn clip(frame: &mut Pixmap, scale: f32) {
    let (w, h) = (frame.width() as i32, frame.height() as i32);
    let r = radius(w, h, scale);
    let mut path = PathBuilder::new();
    path.move_to(0.0, 0.0);
    path.line_to(r, 0.0);
    path.quad_to(0.0, 0.0, 0.0, r);
    path.close();
    let Some(corner) = path.finish() else { return };
    let paint = Paint { blend_mode: BlendMode::DestinationOut, ..Default::default() };
    for (x, sx) in [(0.0, 1.0), (w as f32, -1.0)] {
        for (y, sy) in [(0.0, 1.0), (h as f32, -1.0)] {
            let tr = Transform::from_translate(x, y).pre_scale(sx, sy);
            frame.fill_path(&corner, &paint, FillRule::Winding, tr, None);
        }
    }
}

/// X11 bounding shapes and Wayland input regions use integer rectangles.
/// Sample the same quadratic as the painted border at each scanline centre.
#[cfg(unix)]
pub(crate) fn bands(w: i32, h: i32, scale: f32, mut add: impl FnMut(R)) {
    let r = radius(w, h, scale);
    let mut y = 0;
    while (y as f32 + 0.5) < r {
        // x = r (1-t)², y = r t².
        let x = (r.sqrt() - (y as f32 + 0.5).sqrt()).powi(2).round() as i32;
        if x == 0 {
            break;
        }
        for row in [y, h - y - 1] {
            add(R { x, y: row, w: w - 2 * x, h: 1 });
        }
        y += 1;
    }
    add(R { x: 0, y, w, h: h - 2 * y });
}
