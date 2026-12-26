use super::*;
use tiny_skia::{Color, GradientStop, Paint, Point, RadialGradient, SpreadMode};

#[derive(Clone, Copy)]
pub(super) struct Skin {
    pub dark: bool,
    pub ink: u32,
    pub muted: u32,
    pub accent: u32,
    pub on: u32,
    pub fill: u32,
    pub popup: u32,
    pub dialog: u32,
    pub base: u32,
    pub danger: u32,
}
impl Skin {
    fn new(app: &App) -> Self {
        let dark = app.theme.dark();
        let palette = app.palette();
        let select = |light, d| if dark { d } else { light };
        Self {
            dark,
            ink: select(0x191919, 0xffffff),
            muted: select(0x5f5f64, 0xcdcdd2),
            accent: palette.accent,
            on: if palette.on_accent == 0 { 0x121212 } else { 0xffffff },
            fill: select(0xffffff, 0x383838),
            popup: select(0xf9f9fa, 0x2c2c2c),
            dialog: select(0xf9f9fb, 0x2d2e30),
            base: select(0xf3f3f3, 0x202020),
            danger: select(0xa32c1e, 0xff99a4),
        }
    }
    pub fn pair(self, light: u32, dark: u32) -> u32 {
        if self.dark {
            dark
        } else {
            light
        }
    }
    pub fn line(self) -> Color {
        alpha(0, if self.dark { 64 } else { 16 })
    }
    pub fn border(self) -> Color {
        alpha(0, if self.dark { 34 } else { 14 })
    }
    pub fn surface(self) -> Color {
        alpha(0xffffff, if self.dark { 12 } else { 184 })
    }
    pub fn subtle(self, t: f32) -> Color {
        alpha(if self.dark { 0xffffff } else { 0 }, (t * if self.dark { 15.0 } else { 9.0 }).round() as u8)
    }
}

pub(super) struct View<'a, 'p> {
    pub app: &'a App,
    pub fonts: &'a Fonts,
    pub icon: Option<&'a Pixmap>,
    pub ctx: &'a mut Ctx<'p>,
    pub map: &'a mut Regions,
    pub f: Frame,
    pub p: Skin,
    pub clip: R,
    pub zone: Option<Zone>,
    depth: usize,
}
impl<'a, 'p> View<'a, 'p> {
    pub(super) fn desktop(
        app: &'a App,
        fonts: &'a Fonts,
        ctx: &'a mut Ctx<'p>,
        map: &'a mut Regions,
    ) -> Self {
        let f = Frame::new(app);
        Self {
            app,
            fonts,
            ctx,
            map,
            f,
            icon: None,
            clip: box_at(0, 0, app.screen_w, app.screen_h),
            zone: None,
            depth: 0,
            p: Skin::new(app),
        }
    }
    pub fn s(&self) -> &state::State {
        &self.app.settings_ui
    }
    pub fn u(&self) -> &WindowUi {
        &self.app.settings_ui.fluent
    }
    pub fn tr(&self, zh: &'static str, en: &'static str) -> &'static str {
        self.s().tr(zh, en)
    }
    pub fn visible(&self, r: R) -> bool {
        intersect(r, self.clip).is_some()
    }
    pub fn hit(&mut self, action: Action, r: R) {
        if let Some(visible) = intersect(r, self.clip) {
            self.map.hits.push(Hit { action, rect: r, visible, zone: self.zone });
        }
    }
    pub fn hot(&self, action: Action) -> f32 {
        let u = self.u();
        let q = elapsed(u.hover_at, EXIT);
        if u.hover == Some(action) {
            q
        } else if u.was_hover == Some(action) {
            1.0 - q
        } else {
            0.0
        }
    }
    pub fn down(&self, action: Action) -> bool {
        self.u().press.is_some_and(|p| !p.moved && p.hit.is_some_and(|h| h.action == action))
            && self.u().hover == Some(action)
    }
    pub fn subtle(&mut self, a: Action, r: R) {
        let t = if self.down(a) { 0.65 } else { self.hot(a) };
        if t > 0.0 {
            self.ctx.fill_round(r, 4.0, self.p.subtle(t));
        }
    }
    pub fn card(&mut self, r: R, action: Option<Action>) {
        let p = self.p;
        let mut color = p.surface();
        if let Some(a) = action {
            let t = self.hot(a);
            if t > 0.0 {
                let level = if self.down(a) {
                    if p.dark {
                        12
                    } else {
                        202
                    }
                } else if p.dark {
                    20
                } else {
                    238
                };
                let from = if p.dark { 12.0 } else { 184.0 };
                color = alpha(0xffffff, (from + (level as f32 - from) * t) as u8);
            }
        }
        self.ctx.fill_round(r, 8.0, color);
        self.ctx.stroke_round(r, 8.0, p.border(), 1.0);
    }
    pub fn rule(&mut self, x: i32, y: i32, w: i32) {
        self.ctx.fill_round(box_at(x, y, w, 1), 0.0, self.p.line());
    }
    pub fn shadow(&mut self, r: R, large: bool) {
        let n = if large { 20 } else { 9 };
        for i in (1..=n).rev() {
            let mut b = inset(r, -i);
            b.y += if large { 6 + i / 3 } else { 3 };
            self.ctx.fill_round(b, 8.0 + i as f32, alpha(0, if large { (1 + (n - i) / 3) as u8 } else { 6 }));
        }
    }
    pub fn glyph(&mut self, r: R, name: &str, size: i32, rgb: u32) {
        glyphs::draw(self.ctx, centered(r, size, size), name, c(rgb));
    }
    pub fn logo(&mut self, r: R) {
        // Use the original rounded square, including its transparent edges.
        if let Some(image) = self.icon {
            self.image(r, image);
        }
    }
    pub fn image(&mut self, r: R, image: &Pixmap) {
        let tr = self
            .ctx
            .tr
            .pre_translate(r.x as f32, r.y as f32)
            .pre_scale(r.w as f32 / image.width() as f32, r.h as f32 / image.height() as f32);
        self.ctx.pm.draw_pixmap(
            0,
            0,
            image.as_ref(),
            &PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() },
            tr,
            None,
        );
    }
    pub fn width(&self, value: &str, size: f32) -> i32 {
        self.fonts.text_width(value, size).ceil() as i32
    }
    pub fn label(&mut self, r: R, value: &str, px: f32, rgb: u32) {
        self.type_line(r, value, px, rgb, false)
    }
    pub fn bold(&mut self, r: R, value: &str, px: f32, rgb: u32) {
        self.type_line(r, value, px, rgb, true)
    }
    fn type_line(&mut self, r: R, value: &str, px: f32, rgb: u32, strong: bool) {
        if !self.visible(r) || value.is_empty() {
            return;
        }
        let trimmed;
        let value = if self.width(value, px) > r.w {
            trimmed = fitted(self.fonts, value, px, r.w);
            &trimmed
        } else {
            value
        };
        let y = middle(r) as f32 + px * 0.36;
        let x = r.x as f32;
        self.ctx.text(self.fonts, value, x, y, px, c(rgb));
        if strong {
            let strength = if px >= 20.0 { 216 } else { 112 };
            self.ctx.text(self.fonts, value, x + 1.0 / self.ctx.tr.sx, y, px, alpha(rgb, strength));
        }
    }
    pub fn center(&mut self, r: R, value: &str, px: f32, rgb: u32) {
        let width = self.width(value, px).min(r.w);
        self.label(centered(r, width, r.h), value, px, rgb);
    }
    pub fn lines(&mut self, area: R, lines: &[String], px: f32, line: i32, rgb: u32) {
        for (i, s) in lines.iter().enumerate() {
            self.label(box_at(area.x, area.y + i as i32 * line, area.w, line), s, px, rgb);
        }
    }
    pub fn button(&mut self, a: Action, r: R, label: &str, primary: bool, enabled: bool) {
        let p = self.p;
        if enabled {
            self.hit(a, r)
        }
        let rect = centered(r, r.w, 32.min(r.h));
        let down = self.down(a);
        let hot = self.hot(a);
        let back = if !enabled {
            alpha(p.ink, 10)
        } else if primary {
            alpha(p.accent, if down { 204 } else { (255.0 - 25.0 * hot) as u8 })
        } else if p.dark {
            alpha(0xffffff, if down { 8 } else { (15.0 + 6.0 * hot) as u8 })
        } else {
            alpha(0xffffff, if down { 77 } else { (192.0 - 64.0 * hot) as u8 })
        };
        self.ctx.fill_round(rect, 4.0, back);
        self.ctx.stroke_round(
            rect,
            4.0,
            if primary && enabled { alpha(0, 24) } else { alpha(p.ink, 22) },
            1.0,
        );
        let ink = if !enabled {
            theme::mix(p.ink, p.base, 0.55)
        } else if primary {
            p.on
        } else if down {
            p.muted
        } else {
            p.ink
        };
        self.center(rect, label, 14.0, ink);
    }
    /// Composite a bounded layer in physical pixels. The transform used
    /// inside keeps all child coordinates in the logical window space.
    pub fn layer(&mut self, clip: R, opacity: f32, zoom: f32, draw: impl FnOnce(&mut View<'_, '_>)) {
        let Some(clip) = intersect(clip, self.clip) else { return };
        let tr = self.ctx.tr;
        let x = (clip.x as f32 * tr.sx + tr.tx).round() as i32;
        let y = (clip.y as f32 * tr.sy + tr.ty).round() as i32;
        let w = (right(clip) as f32 * tr.sx + tr.tx).round() as i32 - x;
        let h = (bottom(clip) as f32 * tr.sy + tr.ty).round() as i32 - y;
        if w <= 0 || h <= 0 {
            return;
        }
        let cache = &self.app.settings_ui.fluent.surfaces[self.depth];
        let prior = cache.take().filter(|v| v.width() == w as u32 && v.height() == h as u32);
        let Some(mut tile) = prior.or_else(|| Pixmap::new(w as u32, h as u32)) else { return };
        tile.fill(Color::TRANSPARENT);
        let mut local =
            Ctx { pm: &mut tile, tr: tr.post_translate(-x as f32, -y as f32), palette: self.ctx.palette };
        draw(&mut View {
            app: self.app,
            fonts: self.fonts,
            icon: self.icon,
            ctx: &mut local,
            map: self.map,
            f: self.f,
            p: self.p,
            clip,
            zone: self.zone,
            depth: self.depth + 1,
        });
        let dx = x as f32 + (1.0 - zoom) * w as f32 * 0.5;
        let dy = y as f32 + (1.0 - zoom) * h as f32 * 0.5;
        let dest = Transform::from_translate(dx, dy).pre_scale(zoom, zoom);
        let quality =
            if zoom == 1.0 { tiny_skia::FilterQuality::Nearest } else { tiny_skia::FilterQuality::Bilinear };
        self.ctx.pm.draw_pixmap(
            0,
            0,
            tile.as_ref(),
            &PixmapPaint { opacity: opacity.clamp(0.0, 1.0), quality, ..Default::default() },
            dest,
            None,
        );
        cache.replace(Some(tile));
    }
    pub fn scrollbar(&mut self, z: Zone, viewport: R, total: i32, x: i32) {
        let max = (total - viewport.h).max(0);
        let ui = &self.app.settings_ui.fluent;
        let y = ui.offset(z).min(max);
        if ui.target(z) > max || ui.offset(z) > max {
            ui.scroll_to(z, y, false)
        }
        let height = ((viewport.h as f32 * viewport.h as f32 / total.max(1) as f32).round() as i32)
            .clamp(24.min(viewport.h), viewport.h);
        let top = viewport.y + (y as f64 / max.max(1) as f64 * (viewport.h - height) as f64).round() as i32;
        let thumb = box_at(x - 5, top, 6, height);
        self.map.areas.push(ScrollArea { zone: z, viewport, max, thumb });
        if max == 0 {
            return;
        }
        let a = Action::Scroll(z);
        let hot = self.hot(a).max(self.hot(Action::Track(z)));
        let size = if hot > 0.5 { 6 } else { 4 };
        self.hit(Action::Track(z), box_at(x - 9, viewport.y, 12, viewport.h));
        self.hit(a, box_at(x - 9, top, 12, height));
        self.ctx.fill_round(centered(thumb, size, height), 3.0, alpha(self.p.ink, (72.0 + 68.0 * hot) as u8));
    }
    pub fn anchor(&mut self, item: Entry, r: R) {
        self.map.anchors.push((item, r));
        if let Some((e, t)) = self.u().highlight.filter(|(e, _)| *e == item) {
            let _ = e;
            let d = elapsed(t, 1650);
            if d < 1.0 {
                let q = (d * 7.0).min(1.0).min((1.0 - d) * 3.0);
                self.ctx.stroke_round(inset(r, 1), 7.0, alpha(self.p.accent, (220.0 * q) as u8), 2.0);
            }
        }
    }
}

fn background(view: &mut View) {
    let ctx = &mut view.ctx;
    let (w, h) = (ctx.pm.width(), ctx.pm.height());
    let dark = view.p.dark;
    let mut bg = view.app.settings_ui.fluent.background.borrow_mut();
    if !bg.as_ref().is_some_and(|(d, pm)| *d == dark && pm.width() == w && pm.height() == h) {
        let Some(mut pm) = Pixmap::new(w, h) else { return };
        pm.fill(c(view.p.pair(0xf6f5f9, 0x1f2022)));
        // Two soft elliptical washes are independent of the monitor wallpaper.
        for (x, y, rx, ry, color, opacity) in [
            (
                1.0,
                0.95,
                0.92 * 0.85,
                0.78 * 0.85,
                view.p.pair(0xeddef1, 0x361447),
                if dark { 108 } else { 96 },
            ),
            (
                0.47,
                0.63,
                1.03 * 0.83,
                0.81 * 0.83,
                view.p.pair(0xdbe6fa, 0x171d50),
                if dark { 148 } else { 107 },
            ),
        ] {
            let w = w as f32;
            let h = h as f32;
            let gradient = Transform::from_translate(x * w, y * h).pre_scale(rx * w, ry * h);
            if let Some(shader) = RadialGradient::new(
                Point::from_xy(0.0, 0.0),
                Point::from_xy(0.0, 0.0),
                1.0,
                vec![GradientStop::new(0.0, alpha(color, opacity)), GradientStop::new(1.0, alpha(color, 0))],
                SpreadMode::Pad,
                gradient,
            ) {
                pm.fill_rect(
                    tiny_skia::Rect::from_xywh(0.0, 0.0, w, h).unwrap(),
                    &Paint { shader, ..Default::default() },
                    Transform::identity(),
                    None,
                );
            }
        }
        *bg = Some((dark, pm));
    }
    if let Some((_, pm)) = bg.as_ref() {
        ctx.pm.data_mut().copy_from_slice(pm.data())
    }
}

pub(in crate::settings_panel) fn draw(app: &App, fonts: &Fonts, ctx: &mut Ctx, icon: Option<&Pixmap>) {
    let s = &app.settings_ui;
    let f = Frame::new(app);
    let mut map = Regions::default();
    let mut v = View {
        app,
        fonts,
        ctx,
        icon,
        f,
        p: Skin::new(app),
        map: &mut map,
        clip: f.bounds,
        zone: None,
        depth: 0,
    };
    background(&mut v);
    let render = |v: &mut View| {
        shell::page(v);
        if modal(app) {
            v.map.isolate();
            details::modal(v);
        } else {
            shell::popups(v);
        }
        if let Some(a) = s.fluent.focused {
            if let Some(h) = v.map.find(a) {
                v.ctx.stroke_round(inset(h.visible, 1), 4.0, c(v.p.ink), 1.0);
            }
        }
    };
    let exit = elapsed(s.closing_at, FADE);
    if s.closing_at > 0 {
        v.layer(f.bounds, 1.0 - exit, 1.0 - 0.03 * exit, render)
    } else if elapsed(s.opened_at, ENTER) < 1.0 {
        let t = entrance(elapsed(s.opened_at, ENTER));
        v.layer(f.bounds, elapsed(s.opened_at, FADE), 0.97 + 0.03 * t, render)
    } else {
        render(&mut v)
    }
    if !s.fluent.maximized && !cfg!(windows) {
        v.ctx.stroke_round(f.bounds, corners::RADIUS, alpha(v.p.ink, if v.p.dark { 21 } else { 37 }), 1.0);
    }
    s.fluent.map.replace(map);
}
