//! Startup artwork: a restrained starfield crossed by one calligraphic brush stroke.
use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, Pixmap,
    Point, RadialGradient, Shader, SpreadMode, Stroke, Transform,
};
use crate::launch::{Detail, Launch, CARD_HEIGHT, CARD_WIDTH, INTRO_SECONDS};
use crate::text::Fonts;
use crate::ui::{Ctx, R};
use crate::ui_theme::{self as theme, alpha, c};

const CARD_RADIUS: f32 = 18.0;
const INSET: i32 = 30;
const TRACK: R = R { x: INSET, y: 246, w: CARD_WIDTH - 2 * INSET, h: 4 };
const STATUS: R = R { x: INSET - 1, y: 256, w: TRACK.w + 2, h: 31 };
/// One brush sweep across the upper visual area: start, two controls, end.
const BRUSH: [(f32, f32); 4] = [(116.0, 190.0), (208.0, 176.0), (268.0, 50.0), (444.0, 74.0)];
const GOLD: u32 = 0xE8C687;
const IVORY: u32 = 0xF6ECD7;
const COOL_STAR: u32 = 0xDDEBFF;
const WARM_STAR: u32 = 0xFFEBCB;
const TRACK_BG: u32 = 0x1C2B40;
const STATUS_INK: u32 = 0xD9E5F2;
const MUTED_INK: u32 = 0x91A5BE;

struct Star {
    x: f32,
    y: f32,
    size: f32,
    alpha: f32,
    phase: f32,
    speed: f32,
    warm: bool,
}

struct Dust {
    u: f32,
    offset: f32,
    lift: f32,
    size: f32,
    phase: f32,
    warm: bool,
}

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

/// Keep one physical-resolution surface per display. During the short intro
/// the card is repainted each frame; afterwards only changed status/track
/// frames are redrawn.
pub(crate) struct Card {
    pub(crate) pixels: Pixmap,
    background: Pixmap,
    transform: Transform,
    palette: theme::Palette,
    stars: Vec<Star>,
    dust: Vec<Dust>,
    intro: Option<f32>,
    filled: Option<i32>,
    detail: Option<Detail>,
}

impl Card {
    pub(crate) fn new(_fonts: &Fonts, _icon: Option<&Pixmap>, w: u32, h: u32, palette: theme::Palette) -> Self {
        let pixels = Pixmap::new(w.max(1), h.max(1)).unwrap();
        let scale = (pixels.width() as f32 / CARD_WIDTH as f32)
            .min(pixels.height() as f32 / CARD_HEIGHT as f32)
            .max(0.01);
        let transform = Transform::from_scale(scale, scale);
        let mut background = Pixmap::new(w.max(1), h.max(1)).unwrap();
        draw_background(&mut background, transform);

        let mut rng = Rng(0x5EED_3474);
        let mut stars = Vec::with_capacity(56);
        for _ in 0..54 {
            stars.push(Star {
                x: 20.0 + rng.next() * (CARD_WIDTH as f32 - 40.0),
                y: 16.0 + rng.next() * 214.0,
                size: 0.45 + rng.next().powi(2) * 1.20,
                alpha: 0.32 + rng.next() * 0.62,
                phase: rng.next() * std::f32::consts::TAU,
                speed: 0.65 + rng.next() * 1.5,
                warm: rng.next() < 0.18,
            });
        }
        let mut dust = Vec::with_capacity(28);
        for i in 0..26 {
            dust.push(Dust {
                u: 0.07 + (i as f32 / 26.0) * 0.86 + (rng.next() - 0.5) * 0.035,
                offset: (rng.next() - 0.5) * 24.0,
                lift: 7.0 + rng.next() * 24.0,
                size: 0.45 + rng.next() * 1.05,
                phase: rng.next() * std::f32::consts::TAU,
                warm: rng.next() < 0.42,
            });
        }
        Self { pixels, background, transform, palette, stars, dust,
            intro: None, filled: None, detail: None }
    }

    pub(crate) fn update(&mut self, fonts: &Fonts, launch: &Launch) {
        let filled = (launch.progress() * TRACK.w as f32).round() as i32;
        let detail = launch.detail();
        let intro = launch.intro();
        if self.intro == Some(intro) && self.filled == Some(filled) && self.detail == Some(detail) {
            return;
        }
        self.intro = Some(intro);
        self.filled = Some(filled);
        self.detail = Some(detail);
        self.render_frame(fonts, launch, intro, filled);
    }

    fn render_frame(&mut self, fonts: &Fonts, launch: &Launch, intro: f32, filled: i32) {
        self.pixels.data_mut().copy_from_slice(self.background.data());
        let time = intro * INTRO_SECONDS;
        let mut ctx = Ctx { palette: self.palette, pm: &mut self.pixels, tr: self.transform };

        // Stars: very restrained twinkling, then a stable final constellation.
        let star_alpha = smooth(0.0, 0.22, intro);
        for star in &self.stars {
            let twinkle = 0.72 + 0.28 * (time * star.speed + star.phase).sin();
            let a = (star.alpha * twinkle * star_alpha).clamp(0.0, 1.0);
            if a <= 0.01 { continue; }
            let rgb = if star.warm { WARM_STAR } else { COOL_STAR };
            if star.size > 0.95 {
                ctx.fill_circle(star.x, star.y, star.size * 3.4, alpha(rgb, (17.0 * a) as u8));
            }
            ctx.fill_circle(star.x, star.y, star.size, alpha(rgb, (255.0 * a) as u8));
        }

        // One ivory brush stroke traces across the sky; warm glow and drifting
        // dust give the painting motion without adding busy decoration.
        let stroke = smooth(0.16, 0.78, intro);
        if stroke > 0.0 {
            if let Some(path) = brush_ribbon(stroke, 4.4) {
                fill_path(&mut ctx, &path, alpha(GOLD, 26));
            }
            if let Some(path) = brush_ribbon(stroke, 1.2) {
                fill_path(&mut ctx, &path, alpha(GOLD, 46));
            }
            if let Some(path) = brush_ribbon(stroke, 0.0) {
                fill_path(&mut ctx, &path, c(IVORY));
            }
        }
        for dust in &self.dust {
            let local = ((stroke - dust.u * 0.88) / 0.22).clamp(0.0, 1.0);
            if local <= 0.0 { continue; }
            let appear = local * local * (3.0 - 2.0 * local);
            let (x, y) = brush_point(dust.u);
            let (tx, ty) = brush_tangent(dust.u);
            let (nx, ny) = (-ty, tx);
            let drift = dust.lift * appear;
            let px = x + nx * dust.offset;
            let py = y + ny * dust.offset - drift;
            let twinkle = 0.62 + 0.38 * (time * 1.5 + dust.phase).sin();
            let rgb = if dust.warm { WARM_STAR } else { COOL_STAR };
            ctx.fill_circle(px, py, dust.size + 2.2, alpha(rgb, (18.0 * appear * twinkle) as u8));
            ctx.fill_circle(px, py, dust.size, alpha(rgb, (205.0 * appear * twinkle) as u8));
        }
        if stroke > 0.0 && stroke < 0.999 {
            let (x, y) = brush_point(stroke);
            ctx.fill_circle(x, y, 9.5, alpha(GOLD, 24));
            ctx.fill_circle(x, y, 4.1, alpha(IVORY, 92));
            ctx.fill_circle(x, y, 1.9, c(0xFFF9EC));
        }

        // A small four-point spark settles where the brush ends.
        let spark = smooth(0.78, 1.0, stroke);
        if spark > 0.0 {
            let (x, y) = brush_point(1.0);
            let pulse = 0.86 + 0.14 * (time * 2.1).sin();
            let r = 10.5 * spark * pulse;
            ctx.fill_circle(x, y, r * 1.5, alpha(GOLD, (17.0 * spark) as u8));
            let ink = alpha(IVORY, (225.0 * spark) as u8);
            ctx.stroke_line((x - r, y), (x + r, y), ink, 1.2);
            ctx.stroke_line((x, y - r), (x, y + r), ink, 1.2);
            let d = r * 0.34;
            ctx.stroke_line((x - d, y - d), (x + d, y + d), alpha(IVORY, (150.0 * spark) as u8), 0.9);
            ctx.stroke_line((x - d, y + d), (x + d, y - d), alpha(IVORY, (150.0 * spark) as u8), 0.9);
            ctx.fill_circle(x, y, 2.1 * spark, c(0xFFFBF0));
        }

        // Brand and footer announce the application after the stroke begins.
        let brand = smooth(0.54, 0.86, intro);
        if brand > 0.0 {
            let old_palette = ctx.palette;
            ctx.palette = theme::LIGHT;
            let title = "Sidera · 星罗";
            let size = 18.0;
            let width = fonts.text_width(title, size);
            let mark = 15.0;
            let gap = 8.0;
            let total = mark + gap + width;
            let left = (CARD_WIDTH as f32 - total) / 2.0;
            let ink = alpha(IVORY, (255.0 * brand) as u8);
            // Small quiet four-point mark instead of a large logo.
            let mx = left + mark / 2.0;
            let my = 205.0;
            let mr = 5.2 * brand;
            ctx.stroke_line((mx - mr, my), (mx + mr, my), alpha(GOLD, (235.0 * brand) as u8), 1.1);
            ctx.stroke_line((mx, my - mr), (mx, my + mr), alpha(GOLD, (235.0 * brand) as u8), 1.1);
            ctx.fill_circle(mx, my, 1.4 * brand, alpha(IVORY, (230.0 * brand) as u8));
            let baseline = my + size * 0.35;
            ctx.text(fonts, title, left + mark + gap, baseline, size, ink);
            ctx.palette = old_palette;
        }
        let footer = smooth(0.34, 0.68, intro);
        if footer > 0.0 {
            let scale = self.transform.sx.max(0.1);
            let size = ((11.0 * scale).round().max(9.0) / scale).min(18.0);
            let ink = alpha(MUTED_INK, (225.0 * footer) as u8);
            ctx.text(fonts, "项目作者 Carl_Jin", INSET as f32, 313.0, size, ink);
            let credits = "定制开发 Gary_6Stones · 教程与体验顾问 ofkuyu";
            let right = (CARD_WIDTH - INSET) as f32 - fonts.text_width(credits, size);
            ctx.text(fonts, credits, right, 313.0, size, ink);
        }

        let ink = alpha(IVORY, (235.0 * smooth(0.05, 0.5, intro)) as u8);
        ctx.fill_round(TRACK, 2.0, c(TRACK_BG));
        if filled > 0 {
            ctx.fill_round(R { w: filled.min(TRACK.w), ..TRACK }, 2.0, c(GOLD));
            if filled < TRACK.w {
                let hx = (TRACK.x + filled) as f32;
                ctx.fill_circle(hx, (TRACK.y + TRACK.h / 2) as f32, 4.0, alpha(GOLD, 40));
            }
        }
        ctx.fill_round(STATUS, 0.0, alpha(0x080F1B, 175));
        ctx.text(fonts, &launch.status_line(), INSET as f32, 277.0, 15.0,
            alpha(status_rgb(), (ink.alpha() * 255.0) as u8));
    }
}

fn status_rgb() -> u32 { STATUS_INK }

fn smooth(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn fill_path(ctx: &mut Ctx, path: &tiny_skia::Path, color: tiny_skia::Color) {
    let paint = Paint { shader: Shader::SolidColor(color), anti_alias: true, ..Default::default() };
    ctx.pm.fill_path(path, &paint, FillRule::Winding, ctx.tr, None);
}

fn rounded_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<tiny_skia::Path> {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn draw_background(pm: &mut Pixmap, transform: Transform) {
    let w = CARD_WIDTH as f32;
    let h = CARD_HEIGHT as f32;
    let Some(path) = rounded_path(0.0, 0.0, w, h, CARD_RADIUS) else { return; };
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(w * 0.32, h),
        vec![
            GradientStop::new(0.0, c(0x0A1629)),
            GradientStop::new(0.48, c(0x0C1B2F)),
            GradientStop::new(1.0, c(0x060A13)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        pm.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }
    if let Some(shader) = RadialGradient::new(
        Point::from_xy(250.0, 112.0),
        Point::from_xy(250.0, 112.0),
        320.0,
        vec![
            GradientStop::new(0.0, alpha(0x2F7896, 76)),
            GradientStop::new(0.46, alpha(0x18415B, 34)),
            GradientStop::new(1.0, alpha(0x0B1A2B, 0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        pm.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }
    if let Some(shader) = RadialGradient::new(
        Point::from_xy(444.0, 74.0),
        Point::from_xy(444.0, 74.0),
        150.0,
        vec![
            GradientStop::new(0.0, alpha(0xC79A55, 46)),
            GradientStop::new(0.42, alpha(0x8A6538, 20)),
            GradientStop::new(1.0, alpha(0x060A13, 0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        pm.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }
    let mut border = Paint::default();
    border.anti_alias = true;
    border.set_color(alpha(0x8FAEC9, 62));
    let stroke = Stroke { width: 1.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    pm.stroke_path(&path, &border, &stroke, transform, None);
}

fn brush_point(t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let [p0, p1, p2, p3] = BRUSH;
    (
        u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0,
        u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1,
    )
}

fn brush_tangent(t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let [p0, p1, p2, p3] = BRUSH;
    let dx = 3.0 * u * u * (p1.0 - p0.0) + 6.0 * u * t * (p2.0 - p1.0) + 3.0 * t * t * (p3.0 - p2.0);
    let dy = 3.0 * u * u * (p1.1 - p0.1) + 6.0 * u * t * (p2.1 - p1.1) + 3.0 * t * t * (p3.1 - p2.1);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    (dx / len, dy / len)
}

fn brush_width(t: f32) -> f32 {
    0.95 + 4.5 * (std::f32::consts::PI * t).sin().max(0.0).powf(0.72)
}

fn brush_ribbon(progress: f32, expand: f32) -> Option<tiny_skia::Path> {
    if progress <= 0.0 { return None; }
    let progress = progress.clamp(0.0, 1.0);
    let samples = ((56.0 * progress).ceil() as usize).max(2);
    let mut left = Vec::with_capacity(samples + 1);
    let mut right = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let t = progress * i as f32 / samples as f32;
        let (x, y) = brush_point(t);
        let (tx, ty) = brush_tangent(t);
        let half = (brush_width(t) * 0.5 + expand).max(0.2);
        left.push((x - ty * half, y + tx * half));
        right.push((x + ty * half, y - tx * half));
    }
    let mut pb = PathBuilder::new();
    pb.move_to(left[0].0, left[0].1);
    for &(x, y) in &left[1..] { pb.line_to(x, y); }
    for &(x, y) in right.iter().rev() { pb.line_to(x, y); }
    pb.close();
    pb.finish()
}

pub(crate) fn activity_bounds(card: R) -> R {
    let sx = card.w as f32 / CARD_WIDTH as f32;
    let sy = card.h as f32 / CARD_HEIGHT as f32;
    let left = ((TRACK.x - 2) as f32 * sx).floor() as i32;
    let top = ((TRACK.y - 2) as f32 * sy).floor() as i32;
    let right = ((TRACK.x + TRACK.w + 2) as f32 * sx).ceil() as i32;
    let bottom = ((STATUS.y + STATUS.h + 1) as f32 * sy).ceil() as i32;
    R { x: card.x + left, y: card.y + top, w: right - left, h: bottom - top }
}

pub fn draw(fonts: &Fonts, icon: Option<&Pixmap>, launch: &Launch, w: u32, h: u32, palette: theme::Palette) -> Pixmap {
    let mut card = Card::new(fonts, icon, w, h, palette);
    card.update(fonts, launch);
    card.pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::LinkState;
    use std::time::{Duration, Instant};

    fn frame_at(fonts: &Fonts, start: Instant, ms: u64) -> Card {
        let mut launch = Launch::begin("GNOME".into(), true, true, start);
        launch.report_link(LinkState::Waiting, start);
        launch.advance_at(start + Duration::from_millis(ms));
        let mut card = Card::new(fonts, None, 560, 332, theme::LIGHT);
        card.update(fonts, &launch);
        card
    }

    #[test]
    fn starry_startup_animates_then_settles_and_keeps_a_continuous_track() {
        let fonts = Fonts::load();
        let start = Instant::now();
        let early = frame_at(&fonts, start, 120);
        let mid = frame_at(&fonts, start, 520);
        let mut settled = frame_at(&fonts, start, 1400);
        assert!(early.pixels.data() != mid.pixels.data(), "the brush stroke must animate");
        assert!(mid.pixels.data() != settled.pixels.data(), "brand and spark settle after the stroke");
        let mut launch = Launch::begin("GNOME".into(), true, true, start);
        launch.report_link(LinkState::Waiting, start);
        launch.advance_at(start + Duration::from_millis(1400));
        let before = settled.pixels.data().to_vec();
        settled.update(&fonts, &launch);
        assert_eq!(settled.pixels.data(), before.as_slice());
        // Rounded corners stay transparent, the interior is an opaque dark sky.
        assert_eq!(settled.pixels.pixel(0, 0).unwrap().alpha(), 0);
        assert!(settled.pixels.pixel(280, 120).unwrap().alpha() > 180);
        let y = (TRACK.y + TRACK.h / 2) as u32;
        for x in TRACK.x + 2..TRACK.x + TRACK.w - 2 {
            assert_eq!(settled.pixels.pixel(x as u32, y).unwrap(), c(GOLD).to_color_u8().premultiply());
        }
    }
}
