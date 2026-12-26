//! Paint-only feedback. All tiles in a frame sample the same elapsed time.
use super::{alpha, App, Ctx, R};
use tiny_skia::{Pixmap, Stroke, Transform};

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

    fn draw_settings_waves(&self, ctx: &mut Ctx, frame: [f32; 4], radius: f32, travel: std::ops::Range<f32>) {
        let [x, y, w, h] = frame;
        for (t, opacity) in self.waves() {
            let d = travel.start + (travel.end - travel.start) * t * (1.6 - 0.6 * t);
            let (width, height) = (w + 2.0 * d, h + 2.0 * d);
            if width <= 0.0 || height <= 0.0 { continue; }
            let curve = radius + d.max(0.0) * 0.7;
            let Some(wave) = super::rounded_path(x - d, y - d, width, height, curve) else { continue };
            // Leave five pixels beyond the last crest for the widest stroke.
            for (width, strength) in [(10.0, 40.0), (6.0, 65.0), (2.8, 235.0)] {
                let intensity = (strength * opacity) as u8;
                if intensity == 0 { continue; }
                let paint = super::solid(alpha(ctx.palette.accent, intensity));
                let stroke = Stroke { width, ..Default::default() };
                ctx.pm.stroke_path(&wave, &paint, &stroke, ctx.tr, None);
            }
        }
    }

    fn draw_rim(&self, ctx: &mut Ctx, frame: [f32; 4], radius: f32) {
        let [x, y, w, h] = frame;
        let Some(edge) = super::rounded_path(x, y, w, h, radius) else { return };
        let rim = self.waves().map(|(t, opacity)| opacity * (1.0 - t)).fold(0.0, f32::max);
        let paint = super::solid(alpha(ctx.palette.accent, (235.0 * rim) as u8));
        let stroke = Stroke { width: 5.0, ..Default::default() };
        ctx.pm.stroke_path(&edge, &paint, &stroke, ctx.tr, None);
    }
}

/// Transparent decoration outside a native settings window. Keep the original
/// pixel dimensions at fractional scale, including the last row and column.
/// The returned inset is in buffer pixels, not input coordinates.
pub(crate) fn settings_window_halo(app: &App, width: u32, height: u32, scale: f32) -> Option<(Pixmap, i32)> {
    let ripple = &app.settings_ui.ripple;
    if !ripple.active() || !app.preferences_visible() || app.settings_ui.fluent.maximized { return None; }
    let pad = ((REACH + 6) as f32 * scale).round() as i32;
    let (w, h) = (width as i32 + pad * 2, height as i32 + pad * 2);
    if !crate::app::valid_geometry(w, h, 1.0) { return None; }
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    let tr = Transform::from_scale(scale, scale).post_translate(pad as f32, pad as f32);
    let mut ctx = Ctx { pm: &mut pm, tr, palette: app.palette() };
    let frame = [0.0, 0.0, width as f32 / scale, height as f32 / scale];
    let radius = if app.settings_ui.modern { crate::settings_panel::window::corners::RADIUS } else { 0.0 };
    ripple.draw_settings_waves(&mut ctx, frame, radius, 0.0..REACH as f32);
    Some((pm, pad))
}

fn expand(r: R, d: i32) -> R {
    R { x: r.x - d, y: r.y - d, w: r.w + 2 * d, h: r.h + 2 * d }
}

pub(super) fn draw_settings(app: &App, ctx: &mut Ctx) {
    let ripple = &app.settings_ui.ripple;
    if !ripple.active() || !app.preferences_visible() { return; }
    if app.settings_ui.modern || app.settings_ui.window_size().is_some() {
        let frame = [0.0, 0.0, ctx.pm.width() as f32 / ctx.tr.sx, ctx.pm.height() as f32 / ctx.tr.sy];
        let radius = if !app.settings_ui.modern || app.settings_ui.fluent.maximized || cfg!(windows) { 0.0 } else {
            crate::settings_panel::window::corners::RADIUS
        };
        // At a screen boundary the exterior is clipped. Travel towards the
        // edge within a narrow strip instead of sweeping across the controls.
        if app.settings_ui.fluent.maximized || cfg!(windows) {
            ripple.draw_settings_waves(ctx, frame, radius, -10.0..2.0);
        }
        ripple.draw_rim(ctx, frame, radius);
    } else {
        let r = if app.process_block_open { super::process_block_rect(app) } else { super::settings_rect(app) };
        let frame = [r.x as f32, r.y as f32, r.w as f32, r.h as f32];
        ripple.draw_settings_waves(ctx, frame, 14.0, 0.0..r.x.min(r.y).clamp(8, REACH) as f32);
        ripple.draw_rim(ctx, frame, 14.0);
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

    #[test]
    fn window_sends_two_distinct_crests_from_the_edge_and_restarts_cleanly() {
        let mut ripple = Ripple::default();
        let profile = |ripple: &Ripple| {
            let mut pm = Pixmap::new(1120, 860).unwrap();
            let mut ctx = Ctx { pm: &mut pm, tr: Transform::identity(), palette: crate::ui_theme::DARK };
            ripple.draw_settings_waves(&mut ctx, [48.0, 48.0, 1024.0, 764.0], 8.0, 0.0..REACH as f32);
            (0..48).map(|x| pm.pixel(47 - x, 430).unwrap().alpha()).collect::<Vec<_>>()
        };
        ripple.start(0);
        let start = profile(&ripple);
        assert!(start[0] > 200 && start[10..].iter().all(|&a| a == 0));
        ripple.advance(120);
        let single = profile(&ripple);
        assert!(single[12] > 150 && single[23] == 0);
        ripple.advance(300);
        let pair = profile(&ripple);
        assert!(pair[12] > pair[19] + 100 && pair[27] > pair[19] + 80);
        assert!(pair[40..].iter().all(|&a| a == 0));
        ripple.start(310);
        assert_eq!(profile(&ripple), start);
    }
}
