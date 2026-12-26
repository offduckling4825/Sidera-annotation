//! Fluent controls. Values remain in user-facing units until committed by
//! the input handler. The canvas, in particular, stores alpha as a byte.
use super::*;

impl View<'_, '_> {
    pub(super) fn toggle(&mut self, a: Action, r: R, on: bool) {
        let p = self.p;
        let control = a.control(self.app).expect("toggle control");
        let hot = self.hot(a);
        let down = self.down(a);
        let s = box_at(right(r) - 40, middle(r) - 10, 40, 20);
        let pos = self.s().toggle_value(control, on);
        let from = self.s().toggle.filter(|(hit, _, _)| *hit == control);
        let fill = if let Some((_, v, start)) = from {
            v + ((on as u8) as f32 - v) * elapsed(start, EXIT)
        } else {
            pos
        };
        let text = if on { self.tr("开", "On") } else { self.tr("关", "Off") };
        let fw = self.width(text, 14.0);
        if r.w >= fw + 49 {
            self.label(box_at(s.x - 10 - fw, s.y, fw, s.h), text, 14.0, p.ink);
        }
        self.ctx.fill_round(s, 10.0, alpha(p.ink, if down { 18 } else { (6.0 + 9.0 * hot) as u8 }));
        self.ctx.stroke_round(s, 10.0, alpha(p.muted, (255.0 * (1.0 - fill)) as u8), 1.0);
        self.ctx.fill_round(
            s,
            10.0,
            alpha(p.accent, (fill * if down { 204.0 } else { 255.0 - 25.0 * hot }) as u8),
        );
        let h = if down { 14 } else { 12 + (2.0 * hot).round() as i32 };
        let w = if down { 17 } else { h };
        let x = s.x + 10 + (20.0 * pos).round() as i32 - w / 2
            + if down {
                if on {
                    -2
                } else {
                    1
                }
            } else {
                0
            };
        self.ctx.fill_round(
            box_at(x, middle(s) - h / 2, w, h),
            h as f32 / 2.0,
            c(theme::mix(p.muted, p.on, fill)),
        );
    }
    pub(super) fn combo(&mut self, r: R, ch: Choice) {
        let a = Action::ToggleMenu(ch);
        let p = self.p;
        let btn = centered(r, r.w, 32);
        let options = ch.options(self.s());
        let current = options[ch.selected(self.app)];
        self.hit(a, r);
        self.ctx.fill_round(
            btn,
            4.0,
            alpha(
                0xffffff,
                if p.dark {
                    if self.down(a) {
                        8
                    } else {
                        15
                    }
                } else {
                    190
                },
            ),
        );
        self.ctx.stroke_round(btn, 4.0, alpha(p.ink, 25), 1.0);
        self.subtle(a, btn);
        self.label(box_at(btn.x + 12, btn.y, btn.w - 40, btn.h), current, 14.0, p.ink);
        let g = if self.u().menu == Some(ch) { "up" } else { "down" };
        self.glyph(
            box_at(right(btn) - 25, btn.y + if self.down(a) { 2 } else { 0 }, 15, btn.h),
            g,
            15,
            p.muted,
        );
    }
    pub(super) fn slider(&mut self, a: Action, r: R, value: f32) -> R {
        self.hit(a, r);
        let p = self.p;
        let t = value.clamp(0.0, 1.0);
        let track = box_at(r.x + 9, middle(r) - 2, r.w - 18, 4);
        let x = track.x + (track.w as f32 * t).round() as i32;
        let y = middle(track);
        self.ctx.fill_round(box_at(r.x, y - 2, r.w, 4), 2.0, c(p.pair(0x87878c, 0xa0a0a4)));
        self.ctx.fill_round(box_at(r.x, y - 2, x - r.x, 4), 2.0, c(p.accent));
        self.knob(a, x, y, p.accent);
        track
    }
    pub(super) fn knob(&mut self, a: Action, x: i32, y: i32, rgb: u32) {
        let active = self.u().press.and_then(|p| p.hit).is_some_and(|h| h.action == a);
        let d = if active || self.down(a) { 5.0 } else { 6.0 + self.hot(a) };
        let (x, y) = (x as f32, y as f32);
        self.ctx.fill_circle(x, y + 0.6, 10.0, alpha(0, 48));
        self.ctx.fill_circle(x, y, 9.0, c(self.p.pair(0xffffff, 0x494949)));
        self.ctx.fill_circle(x, y, d, c(rgb));
    }
    pub(super) fn field(&mut self, r: R, focused: bool, error: bool) {
        let p = self.p;
        self.ctx.fill_round(
            r,
            4.0,
            if focused { c(p.fill) } else { alpha(0xffffff, if p.dark { 15 } else { 184 }) },
        );
        self.ctx.stroke_round(r, 4.0, p.line(), 1.0);
        let n = if error || focused { 2 } else { 1 };
        self.ctx.fill_round(
            box_at(r.x + 2, bottom(r) - n, r.w - 4, n),
            0.0,
            c(if error {
                p.danger
            } else if focused {
                p.accent
            } else {
                p.muted
            }),
        );
    }
    pub(super) fn value(&mut self, r: R, target: Target) {
        let p = self.p;
        let Some(editor) = self.app.settings_ui.editor.as_ref().filter(|e| e.target == target) else {
            self.label(r, &value_input::value_text(self.app, target), 14.0, p.ink);
            return;
        };
        // Numeric and HEX editors are ASCII, so the caret is also a byte index.
        let mut start = 0;
        while start < editor.cursor && self.width(&editor.text[start..editor.cursor], 14.0) > r.w - 1 {
            start += 1
        }
        let mut end = editor.text.len();
        while end > start && self.width(&editor.text[start..end], 14.0) > r.w {
            end -= 1
        }
        let text = &editor.text[start..end];
        if editor.selected {
            self.ctx.fill_round(box_at(r.x, middle(r) - 10, self.width(text, 14.0), 20), 1.0, c(p.accent));
        } else {
            let caret = self.width(&editor.text[start..editor.cursor], 14.0);
            self.ctx.fill_round(box_at(r.x + caret, middle(r) - 9, 1, 18), 0.0, c(p.ink));
        }
        self.label(r, text, 14.0, if editor.selected { p.on } else { p.ink });
    }
    pub(super) fn spin(&mut self, r: R, id: SliderId) -> (R, R) {
        let p = self.p;
        let target = Target::Setting(id);
        let spec = value_input::spec(self.app, target);
        let a = Action::Set(SetHit::EditSlider(id));
        let reset = Action::Set(SetHit::ResetSlider(id));
        let b = box_at(right(r) - 32, middle(r) - 20, 32, 40);
        let spin = box_at(r.x, middle(r) - 17, r.w - 38, 34);
        let edit = box_at(spin.x, middle(r) - 20, spin.w - 60, 40);
        let editor = self.app.settings_ui.editor.as_ref().filter(|e| e.target == target);
        self.hit(a, edit);
        self.hit(reset, b);
        self.field(spin, editor.is_some(), editor.is_some_and(|e| !e.error.is_empty()));
        self.value(box_at(edit.x + 9, spin.y, edit.w - 34, spin.h), target);
        let uw = self.width(spec.unit, 12.0);
        self.label(box_at(right(edit) - uw - 5, spin.y, uw, spin.h), spec.unit, 12.0, p.muted);
        for (step, enabled) in [(-1, spec.value > spec.min), (1, spec.value < spec.max)] {
            let h = Action::Step(id, step);
            let r = box_at(right(edit) + if step > 0 { 30 } else { 0 }, edit.y, 30, edit.h);
            if enabled {
                self.hit(h, r);
                self.subtle(h, centered(r, 28, 30))
            }
            self.glyph(
                R { y: r.y - if self.down(h) { step * 2 } else { 0 }, ..r },
                if step > 0 { "up" } else { "down" },
                14,
                if enabled { p.ink } else { theme::mix(p.ink, p.base, 0.6) },
            );
        }
        self.subtle(reset, centered(b, 32, 32));
        self.glyph(b, "returnval", 18, p.ink);
        (edit, b)
    }
    pub(super) fn number_width(&self, id: SliderId) -> i32 {
        let unit = value_input::spec(self.app, Target::Setting(id)).unit;
        168 + (self.width(unit, 12.0) - 13).max(0)
    }
    pub(super) fn numeric(&mut self, item: Entry, id: SliderId, row: R, range: Option<R>, buttons: R) {
        let (badge, reset) = self.spin(buttons, id);
        if let Some(hit) = range {
            let spec = value_input::spec(self.app, Target::Setting(id));
            let step = if spec.digits == 0 { 1.0 } else { 0.1 };
            let track = self.slider(Action::Slide(id), hit, (spec.value - spec.min) / (spec.max - spec.min));
            if let Some(hit) = intersect(hit, self.clip) {
                self.map.sliders.push(SliderDef {
                    id,
                    row,
                    track,
                    hit,
                    badge,
                    reset,
                    min: spec.min,
                    max: spec.max,
                    value: spec.value,
                    step,
                    label: item.label(&self.app.settings_ui),
                    signed: spec.digits > 0,
                });
            }
        }
    }
}
