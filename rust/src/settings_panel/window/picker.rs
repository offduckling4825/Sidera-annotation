//! HSV and HEX edit a draft. Nothing is persisted before Apply.
use super::*;
use tiny_skia::{GradientStop, LinearGradient, Paint, Point, SpreadMode};

fn has_recent(app: &App) -> bool {
    !app.settings_ui.recent.is_empty()
}
fn chip_height(w: i32) -> i32 {
    if w < 334 {
        86
    } else {
        40
    }
}
pub(super) fn height(v: &View, w: i32) -> i32 {
    let fields = if w >= 340 { 58 } else { 125 };
    let group = 26 + chip_height(w);
    let recent = if has_recent(v.app) { group + 16 } else { 0 };
    let error = if v.s().editor.as_ref().is_some_and(|e| !e.error.is_empty()) { 22 } else { 0 };
    plane_h(w) + 49 + fields + error + 16 + group + recent + 23
}
fn plane_h(w: i32) -> i32 {
    if w >= 340 {
        202
    } else {
        155
    }
}
fn gradient(v: &mut View, r: R, colors: &[tiny_skia::Color], vertical: bool) {
    let stops = colors
        .iter()
        .enumerate()
        .map(|(i, c)| GradientStop::new(i as f32 / (colors.len() - 1) as f32, *c))
        .collect();
    let end = if vertical {
        Point::from_xy(r.x as f32, bottom(r) as f32)
    } else {
        Point::from_xy(right(r) as f32, r.y as f32)
    };
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(r.x as f32, r.y as f32),
        end,
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        v.ctx.pm.fill_rect(
            tiny_skia::Rect::from_xywh(r.x as f32, r.y as f32, r.w as f32, r.h as f32).unwrap(),
            &Paint { shader, ..Default::default() },
            v.ctx.tr,
            None,
        );
    }
}
pub(super) fn draw(v: &mut View, b: R) {
    let s = &v.app.settings_ui;
    let picker = s.picker.as_ref().unwrap();
    let p = v.p;
    let sw = if b.w >= 340 { 49 } else { 39 };
    let plane = box_at(b.x, b.y, b.w - sw - 12, plane_h(b.w));
    v.hit(Action::Pick(PickerHit::Field), plane);
    let hue = state::hsv(picker.hue, 1.0, 1.0);
    gradient(v, plane, &[c(0xffffff), c(hue)], false);
    gradient(v, plane, &[alpha(0, 0), c(0)], true);
    v.ctx.stroke_round(plane, 3.0, p.border(), 1.0);
    let x = plane.x as f32 + picker.saturation * (plane.w - 1) as f32;
    let y = plane.y as f32 + (1.0 - picker.value) * (plane.h - 1) as f32;
    v.ctx.fill_circle(x, y, 8.8, alpha(0, 84));
    v.ctx.fill_circle(x, y, 7.9, c(0xffffff));
    v.ctx.fill_circle(x, y, 5.9, c(picker.rgb()));
    let pair = box_at(right(b) - sw, b.y, sw, plane.h);
    v.ctx.fill_round(pair, 4.0, c(v.app.theme.accent.rgb()));
    v.ctx.fill_round(box_at(pair.x, middle(pair), sw, pair.h / 2), 4.0, c(picker.rgb()));
    v.ctx.fill_round(box_at(pair.x, middle(pair), sw, 6), 0.0, c(picker.rgb()));
    v.ctx.stroke_round(pair, 4.0, p.border(), 1.0);
    let bar = box_at(b.x, bottom(plane) + 7, b.w, 38);
    let r = centered(bar, b.w, 12);
    gradient(
        v,
        r,
        &[c(0xff0000), c(0xffff00), c(0x00ff00), c(0x00ffff), c(0x0000ff), c(0xff00ff), c(0xff0000)],
        false,
    );
    let a = Action::Pick(PickerHit::Hue);
    v.hit(a, bar);
    let x = bar.x + 10 + ((bar.w - 20) as f32 * picker.hue).round() as i32;
    v.ctx.fill_circle(x as f32, middle(bar) as f32, 11.0, alpha(0, 58));
    v.ctx.fill_circle(x as f32, middle(bar) as f32, 10.0, c(0xffffff));
    v.ctx.fill_circle(x as f32, middle(bar) as f32, 7.0, c(hue));

    let wide = b.w >= 340;
    let y = bottom(bar) + 4;
    let mut x = b.x;
    let n = if wide { 4 } else { 2 };
    let gap = 8;
    let field = (b.w - (n - 1) * gap - if wide { 20 } else { 0 }) / n;
    for (i, (target, title, unit)) in [
        (Target::Hex, "HEX", ""),
        (Target::Hue, v.tr("色相", "Hue"), "°"),
        (Target::Saturation, v.tr("饱和度", "Saturation"), "%"),
        (Target::Brightness, v.tr("明度", "Brightness"), "%"),
    ]
    .into_iter()
    .enumerate()
    {
        if i % n as usize == 0 {
            x = b.x
        }
        let y = y + (i as i32 / n) * 67;
        let w = if i == 0 && wide {
            field + 20
        } else if (i + 1) % n as usize == 0 {
            right(b) - x
        } else {
            field
        };
        let area = box_at(x, y + 23, w, 34);
        v.label(box_at(x, y, w, 18), title, 12.0, p.ink);
        let editor = s.editor.as_ref().filter(|e| e.target == target);
        v.field(area, editor.is_some(), editor.is_some_and(|e| !e.error.is_empty()));
        v.hit(Action::Pick(PickerHit::Edit(target)), centered(area, w, 44));
        v.value(box_at(x + 9, area.y, w - if i == 0 { 15 } else { 28 }, area.h), target);
        if i != 0 {
            v.center(box_at(right(area) - 23, area.y, 19, area.h), unit, 12.0, p.muted)
        }
        x += w + gap;
    }
    let mut y = y + if wide { 58 } else { 125 } + 16;
    if let Some(editor) = s.editor.as_ref().filter(|e| !e.error.is_empty()) {
        v.label(box_at(b.x, y - 10, b.w, 18), &editor.error, 12.0, p.danger);
        y += 22;
    }
    for recent in [false, true] {
        if recent && !has_recent(v.app) {
            break;
        }
        let label = if recent {
            v.tr("最近使用的颜色", "Recent colors")
        } else {
            v.tr("预设颜色", "Preset colors")
        };
        v.label(box_at(b.x, y, b.w, 18), label, 13.0, p.ink);
        let h = chip_height(b.w);
        colors(v, box_at(b.x, y + 26, b.w, h), true, recent);
        y += 26 + h + 16;
    }
}

pub(in crate::settings_panel::window) fn colors(v: &mut View, r: R, draft: bool, recent: bool) {
    let s = &v.app.settings_ui;
    let current = if draft { s.picker.as_ref().map_or(0, |p| p.rgb()) } else { v.app.theme.accent.rgb() };
    let cols = if r.h > 60 { 4 } else { 8 };
    let step = (r.w + 6) as f32 / cols as f32;
    let height = (r.h + 6) / (8 / cols);
    for (i, accent) in PRESETS.iter().copied().enumerate() {
        let (a, rgb) = if recent {
            let Some(&rgb) = s.recent.get(i) else { break };
            (Action::Pick(PickerHit::Recent(i)), rgb)
        } else if draft {
            (Action::Pick(PickerHit::Preset(i)), accent.rgb())
        } else {
            (Action::Set(SetHit::Accent(accent)), accent.rgb())
        };
        let x = r.x + (step * (i as i32 % cols) as f32).round() as i32;
        let y = r.y + height * (i as i32 / cols);
        let b = box_at(x, y, step.floor() as i32 - 6, height - 6);
        v.hit(a, inset(b, -3));
        let face = inset(b, if v.down(a) { 2 } else { 0 });
        v.ctx.fill_round(face, 4.0, c(rgb));
        v.ctx.stroke_round(face, 4.0, alpha(v.p.ink, 38), 1.0);
        if current == rgb {
            v.ctx.stroke_round(inset(face, -2), 5.0, c(v.p.accent), 1.5);
            glyphs::draw(v.ctx, centered(face, 16, 16), "check", theme::on_color(c(rgb)));
        } else if v.hot(a) > 0.0 {
            v.ctx.stroke_round(inset(face, -2), 5.0, alpha(v.p.ink, (v.hot(a) * 128.0) as u8), 1.0)
        }
    }
}
