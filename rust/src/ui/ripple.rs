//! Paint-only feedback. All tiles in a frame sample the same elapsed time.
use super::{alpha, App, Ctx, R};
use tiny_skia::Stroke;

const WAVE_MS: i64 = 580;
const DELAY_MS: i64 = 180;
const REACH: i32 = 42;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Ripple {
    start: Option<i64>,
    elapsed: i64,
}

impl Ripple {
    pub(crate) fn start(&mut self, now: i64) {
        self.start = Some(now);
        self.elapsed = 0;
    }

    pub(crate) fn active(&self) -> bool { self.start.is_some() }

    /// Return true once more on completion to erase the last visible frame.
    pub(crate) fn advance(&mut self, now: i64) -> bool {
        let Some(start) = self.start else { return false };
        let elapsed = now - start;
        if elapsed >= WAVE_MS + DELAY_MS {
            self.start = None;
        } else if elapsed - self.elapsed < 16 {
            return false;
        }
        self.elapsed = elapsed;
        true
    }

    pub(crate) fn bounds(r: R) -> R { expand(r, REACH + 5) }

    fn waves(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        [0, DELAY_MS].into_iter().filter_map(|delay| {
            let t = (self.elapsed - delay) as f32 / WAVE_MS as f32;
            let opacity = (1.0 - t) * if delay == 0 { 1.0 } else { 0.8 };
            (0.0..1.0).contains(&t).then_some((t, opacity))
        })
    }

    fn draw(&self, ctx: &mut Ctx, r: R, radius: f32, from: i32, to: i32) {
        if !self.active() { return; }
        let accent = ctx.palette.accent;
        for (t, opacity) in self.waves() {
            let d = from + ((to - from) as f32 * t * (2.0 - t)).round() as i32;
            let outline = expand(r, d);
            let curve = (radius + d as f32 * 0.7).max(3.0);
            ctx.stroke_round(outline, curve, alpha(accent, (48.0 * opacity) as u8), 7.0);
            ctx.stroke_round(outline, curve, alpha(accent, (220.0 * opacity) as u8), 2.0);
        }
    }

    fn draw_settings_frame(&self, ctx: &mut Ctx, panel: Option<R>, radius: f32) {
        // An overlay can expand into the desktop. A native window ends at
        // its client edge, so send the same two crests into the window.
        let (x, y, w, h, travel) = if let Some(r) = panel {
            let room = r.x.min(r.y).clamp(8, REACH);
            (r.x as f32, r.y as f32, r.w as f32, r.h as f32, room as f32)
        } else {
            // Use the actual buffer, including the last pixel at fractional scales.
            let w = ctx.pm.width() as f32 / ctx.tr.sx;
            let h = ctx.pm.height() as f32 / ctx.tr.sy;
            let reach = (w.min(h) * 0.045).clamp(24.0, 36.0);
            (0.0, 0.0, w, h, -reach)
        };
        let Some(edge) = super::rounded_path(x, y, w, h, radius) else { return };
        // The widest outer stroke must fit in the 5 px margin in bounds().
        let layers = if panel.is_some() {
            [(10.0, 40.0), (6.0, 65.0), (2.8, 235.0)]
        } else {
            [(16.0, 28.0), (8.0, 58.0), (2.6, 118.0)]
        };
        let mut rim = 0.0_f32;
        for (t, opacity) in self.waves() {
            rim = rim.max(opacity * (1.0 - t));
            let d = travel * t * (1.6 - 0.6 * t);
            let (width, height) = (w + 2.0 * d, h + 2.0 * d);
            if width <= 0.0 || height <= 0.0 { continue; }
            let curve = radius + d.max(0.0) * 0.7;
            let Some(wave) = super::rounded_path(x - d, y - d, width, height, curve) else { continue };
            // Soften the inner crest as it crosses caption buttons and text.
            let opacity = opacity * (1.0 + (d + 8.0) / 28.0).clamp(0.45, 1.0);
            for (width, strength) in layers {
                let intensity = (strength * opacity) as u8;
                if intensity == 0 { continue; }
                let paint = super::solid(alpha(ctx.palette.accent, intensity));
                let stroke = Stroke { width, ..Default::default() };
                ctx.pm.stroke_path(&wave, &paint, &stroke, ctx.tr, None);
            }
        }
        let paint = super::solid(alpha(ctx.palette.accent, (235.0 * rim) as u8));
        let stroke = Stroke { width: 5.0, ..Default::default() };
        ctx.pm.stroke_path(&edge, &paint, &stroke, ctx.tr, None);
    }
}

fn expand(r: R, d: i32) -> R {
    R { x: r.x - d, y: r.y - d, w: r.w + 2 * d, h: r.h + 2 * d }
}

pub(super) fn draw_settings(app: &App, ctx: &mut Ctx) {
    let ripple = &app.settings_ui.ripple;
    if !ripple.active() || !app.preferences_visible() { return; }
    if app.settings_ui.modern {
        let radius = if app.settings_ui.fluent.maximized || cfg!(windows) { 0.0 } else {
            crate::settings_panel::window::corners::RADIUS
        };
        ripple.draw_settings_frame(ctx, None, radius);
    } else if app.settings_ui.window_size().is_some() {
        ripple.draw_settings_frame(ctx, None, 14.0);
    } else {
        let r = if app.process_block_open { super::process_block_rect(app) } else { super::settings_rect(app) };
        ripple.draw_settings_frame(ctx, Some(r), 14.0);
    }
}

pub(super) fn draw_toolbar(app: &App, ctx: &mut Ctx, right: bool, progress: f32) {
    if !app.toolbar_ripple.active() || (app.avoid_active && !app.settings_open) { return; }
    // Follow the visible housing, including a moving or fully tucked handle.
    let mut r = if progress < 0.5 {
        super::expanded_sidebar_rect(app, right)
    } else {
        super::sidebar_tab_face(app, right)
    };
    let shift = if progress < 0.5 { (r.w + 4) as f32 * progress }
        else { (r.w + 2) as f32 * (1.0 - progress) };
    r.x += shift.round() as i32 * if right { 1 } else { -1 };
    app.toolbar_ripple.draw(ctx, r, (r.w as f32 * 0.27).min(17.0), 2, REACH);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{Pixmap, Transform};

    #[test]
    fn window_sends_two_distinct_crests_from_the_edge_and_restarts_cleanly() {
        let mut ripple = Ripple::default();
        let profile = |ripple: &Ripple| {
            let mut pm = Pixmap::new(1024, 764).unwrap();
            let mut ctx = Ctx { pm: &mut pm, tr: Transform::identity(), palette: crate::ui_theme::DARK };
            ripple.draw_settings_frame(&mut ctx, None, 8.0);
            (0..48).map(|x| pm.pixel(x, 382).unwrap().alpha()).collect::<Vec<_>>()
        };
        ripple.start(0);
        let start = profile(&ripple);
        assert!(start[0] > 200 && start[10..].iter().all(|&a| a == 0));
        ripple.advance(120);
        let single = profile(&ripple);
        assert!(single[10] > 80 && single[23] == 0);
        ripple.advance(300);
        let pair = profile(&ripple);
        assert!(pair[10] > pair[16] + 35 && pair[23] > pair[16] + 20);
        assert!(pair[40..].iter().all(|&a| a == 0));
        ripple.start(310);
        assert_eq!(profile(&ripple), start);
    }
}
