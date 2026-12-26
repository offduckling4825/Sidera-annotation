//! The app bar, adaptive navigation and content viewport. Narrow windows
//! share the same seven pages through a transient drawer.
use super::*;
use crate::app::RenderBackend;
use Action::{Set, ToggleMenu};

pub(super) fn page(v: &mut View) {
    let f = v.f;
    let p = v.p;
    let s = &v.app.settings_ui;
    let u = &s.fluent;
    let title = copy::localized(s, copy::title(s.tab));
    let title_size = if f.bounds.w < 460 || f.header.h < 50 { 24.0 } else { 28.0 };
    let fade = elapsed(s.tab_at, FADE);
    let draw_title = |v: &mut View| v.bold(f.header, title, title_size, p.ink);
    if fade < 1.0 {
        v.layer(f.header, 0.1 + 0.9 * fade, 1.0, draw_title)
    } else {
        draw_title(v)
    }
    let dy = (28.0 * (1.0 - entrance(elapsed(s.tab_at, ENTER)))).round() as i32;
    let offset = u.offset(Zone::Main);
    let mut total = 0;
    v.layer(f.body, 0.01 + fade * 0.99, 1.0, |child| {
        child.zone = Some(Zone::Main);
        let viewport = R { y: f.body.y + dy - offset, ..f.body };
        total = rows::content(child, viewport);
    });
    let area = R { x: f.rail, w: f.bounds.w - f.rail, ..f.body };
    v.scrollbar(Zone::Main, area, total, f.bounds.w - 5);
    if let Some(entry) = u.scrolling_to.take() {
        if let Some((_, r)) = v.map.anchors.iter().find(|(e, _)| *e == entry) {
            if r.y - dy < f.body.y + 10 || bottom(*r) - dy > bottom(f.body) - 10 {
                let goal = middle(*r) - dy - middle(f.body) + offset;
                u.scroll_to(Zone::Main, goal.clamp(0, (total - f.body.h).max(0)), true)
            }
        }
    }
    let progress = if f.compact { u.drawer_progress() } else { 1.0 };
    if f.compact && u.drawer {
        v.map.isolate();
        v.hit(Action::Dismiss, f.bounds);
    }
    if progress > 0.0 {
        let dx = ((progress - 1.0) * f.nav_width as f32).round() as i32;
        let rail = box_at(dx, 48, f.nav_width, f.bounds.h - 48);
        if f.compact {
            v.ctx.fill_round(box_at(dx + 3, 0, f.nav_width, f.bounds.h), 7.0, alpha(0, 12));
            v.ctx.fill_round(box_at(dx, 0, f.nav_width, f.bounds.h), 7.0, c(p.base));
            if u.drawer {
                v.hit(Action::Drawer, rail);
            }
        }
        let mut height = 0;
        v.layer(rail, 1.0, 1.0, |child| {
            child.zone = Some(Zone::Rail);
            height = navigation(child, rail);
        });
        v.scrollbar(Zone::Rail, rail, height, right(rail) - 4);
    }
    bar(v);
}

fn navigation(v: &mut View, rail: R) -> i32 {
    let p = v.p;
    let s = &v.app.settings_ui;
    let u = &s.fluent;
    let compact = v.f.compact;
    let y = rail.y - u.offset(Zone::Rail);
    let left = if !compact {
        13
    } else if v.f.bounds.w < 460 {
        12
    } else {
        18
    };
    let width = rail.w - left - if compact { 3 } else { 5 };
    let avatar = if !compact {
        56
    } else if v.f.bounds.w < 520 {
        50
    } else {
        60
    };
    let profile = box_at(rail.x + left + if compact { 1 } else { 3 }, y + 11, width - 3, avatar);
    let a = Set(SetHit::Shortcut(Tab::About));
    v.hit(a, profile);
    v.subtle(a, profile);
    v.logo(box_at(profile.x, profile.y, avatar, avatar));
    let name = box_at(profile.x + avatar + 12, middle(profile) - 18, profile.w - avatar - 15, 20);
    v.bold(name, "Sidera", 14.0, p.ink);
    v.label(R { y: bottom(name), h: 16, ..name }, crate::app::VERSION, 12.0, p.ink);
    let top = bottom(profile) + if compact { 26 } else { 19 };
    let x = rail.x + left;
    let current = |tab| Tab::WINDOW.iter().position(|t| *t == tab).unwrap_or(0) as i32;
    for (i, tab) in Tab::WINDOW.into_iter().enumerate() {
        let r = box_at(x, top + i as i32 * 40, width, 36);
        if !v.visible(r) {
            continue;
        }
        let a = Set(SetHit::Tab(tab));
        v.hit(a, R { y: r.y - 2, h: 40, ..r });
        if tab == s.tab {
            v.ctx.fill_round(
                r,
                4.0,
                p.subtle(if v.down(a) {
                    0.85
                } else if v.hot(a) > 0.5 {
                    0.69
                } else {
                    1.0
                }),
            );
        } else {
            v.subtle(a, r)
        }
        let glyph = ["house", "computer", "brush", "apps", "flask", "code", "info"][i];
        glyphs::nav(v.ctx, box_at(x + 10, r.y + 8, 20, 20), glyph);
        v.label(
            box_at(x + 43, r.y, width - 48, r.h),
            copy::localized(s, copy::title(tab)),
            14.0,
            if v.down(a) { p.muted } else { p.ink },
        );
    }
    // The leading edge stretches over the first third, then the other
    // edge catches up. This also works for non-adjacent and upward moves.
    let dest = top + current(s.tab) * 40 + 10;
    let prev = top + current(u.last_tab.unwrap_or(s.tab)) * 40 + 10;
    let t = if compact { 1.0 } else { elapsed(s.tab_at, NAV) };
    let stretch = curve((t * 3.0).min(1.0), 0.9, 0.1, 1.0, 0.2);
    let shrink = curve(((t * 3.0 - 1.0) * 0.5).max(0.0), 0.1, 0.9, 0.2, 1.0);
    let edge = |q: f32| prev + ((dest - prev) as f32 * q).round() as i32;
    let (a, b) = (edge(stretch), edge(shrink));
    let press = if v.down(Set(SetHit::Tab(s.tab))) { 3 } else { 0 };
    v.ctx.fill_round(box_at(x, a.min(b) + press, 3, 16 + (a - b).abs() - press * 2), 1.5, c(p.accent));
    let bottom_pad = if compact { 20 } else { 18 };
    let footer = (y + rail.h - bottom_pad - 76).max(top + 276 + 39);
    v.rule(x + 8, footer - 10, width - 19);
    let lang = if s.english() { Language::Chinese } else { Language::English };
    for (i, (a, g, label)) in [
        (Set(SetHit::Language(lang)), "lang2", v.tr("English", "简体中文")),
        (Set(SetHit::Quit), "quit", v.tr("退出 Sidera", "Quit Sidera")),
    ]
    .into_iter()
    .enumerate()
    {
        let r = box_at(x, footer + i as i32 * 40, width - 5, 36);
        v.hit(a, R { y: r.y - 2, h: 40, ..r });
        v.subtle(a, r);
        v.glyph(R { x: r.x + 10, w: 19, ..r }, g, 19, p.ink);
        v.label(R { x: r.x + 43, w: r.w - 50, ..r }, label, 14.0, p.ink);
    }
    footer - y + 76 + bottom_pad
}

fn bar(v: &mut View) {
    let f = v.f;
    let p = v.p;
    let s = &v.app.settings_ui;
    let u = &s.fluent;
    let w = f.bounds.w;
    let hidden = u.searching && w < 460;
    if !hidden {
        let back = u.drawer || s.tab != Tab::Home || !u.history.is_empty();
        for (i, (a, name, size, enabled)) in
            [(Action::Back, "backwin", 17, back), (Action::Drawer, "barswin", 16, f.compact)]
                .into_iter()
                .enumerate()
        {
            if i == 1 && !f.compact {
                break;
            }
            let r = box_at(5 + i as i32 * 40, 8, 40, 32);
            if enabled {
                v.hit(a, R { y: 4, h: 40, ..r });
                v.subtle(a, r);
            }
            v.glyph(r, name, size, if enabled { p.ink } else { theme::mix(p.ink, p.base, 0.6) });
        }
        let tx = if f.compact {
            if w < 460 {
                89
            } else {
                99
            }
        } else {
            59
        };
        let label = v.tr("设置", "Settings");
        if tx + v.width(label, 12.0) < f.search(false).x - 1 || u.drawer {
            v.label(box_at(tx, 0, 70, 48), label, 12.0, p.ink);
        }
        #[cfg(not(windows))]
        for (i, (a, g)) in [
            (Action::Close, "close"),
            (Action::Maximize, if u.maximized { "restore" } else { "maximize" }),
            (Action::Minimize, "minimize"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = box_at(w - 46 * (i as i32 + 1) - 2, 0, 46, 32);
            v.hit(a, r);
            let t = v.hot(a);
            let down = v.down(a);
            if i == 0 {
                v.ctx.fill_round(r, 0.0, alpha(0xc42b1c, (t * if down { 218.0 } else { 255.0 }) as u8))
            } else {
                v.ctx.fill_round(r, 0.0, p.subtle(t * if down { 1.0 } else { 1.55 }));
            }
            v.glyph(
                r,
                g,
                12,
                if i == 0 && t > 0.0 {
                    0xffffff
                } else if down {
                    p.muted
                } else {
                    p.ink
                },
            );
        }
    }
    if !f.compact || !u.drawer {
        search_field(v);
    }
}
fn search_field(v: &mut View) {
    let p = v.p;
    let u = &v.app.settings_ui.fluent;
    let r = v.f.search(u.searching);
    let a = Action::Find;
    v.hit(a, r);
    if r.w <= 44 {
        v.subtle(a, r);
        v.glyph(r, "search", 17, p.ink);
        return;
    }
    let border = if u.searching { p.accent } else { p.muted };
    v.ctx.fill_round(
        r,
        4.0,
        if u.searching { c(p.fill) } else { alpha(0xffffff, if p.dark { 17 } else { 186 }) },
    );
    if !u.searching {
        v.subtle(a, r)
    }
    v.ctx.stroke_round(r, 4.0, p.border(), 1.0);
    v.ctx.fill_round(box_at(r.x + 2, bottom(r) - 1, r.w - 4, 1), 0.0, c(border));
    if u.searching {
        let w = ((r.w - 4) as f32 * entrance(elapsed(u.search_at, FADE))) as i32;
        v.ctx.fill_round(box_at(r.x + (r.w - w) / 2, bottom(r) - 2, w, 2), 1.0, c(p.accent));
    }
    v.glyph(box_at(r.x + 11, r.y, 17, r.h), "search", 17, p.muted);
    let text = box_at(r.x + 37, r.y, r.w - 69, r.h);
    if u.query.is_empty() {
        v.label(text, v.tr("查找设置", "Find a setting"), 14.0, p.muted);
    } else {
        let mut query = u.query.as_str();
        while v.width(query, 14.0) > text.w && !query.is_empty() {
            query = &query[query.chars().next().unwrap().len_utf8()..]
        }
        if u.select_query {
            v.ctx.fill_round(R { w: v.width(query, 14.0), ..centered(text, text.w, 21) }, 1.0, c(p.accent));
        }
        v.label(text, query, 14.0, if u.select_query { p.on } else { p.ink });
        let b = box_at(right(r) - 31, r.y + 2, 28, 28);
        v.hit(Action::ClearFind, b);
        v.subtle(Action::ClearFind, b);
        v.glyph(b, "x", 17, p.ink);
    }
    if u.searching && !u.select_query {
        let x = text.x + v.width(&u.query, 14.0).min(text.w);
        v.ctx.fill_round(box_at(x, r.y + 7, 1, 18), 0.0, c(p.ink));
    }
}

impl Choice {
    pub(crate) fn selected(self, app: &App) -> usize {
        match self {
            Self::Theme => match app.theme.preference {
                Preference::System => 0,
                Preference::Light => 1,
                Preference::Dark => 2,
            },
            Self::Language => usize::from(app.settings_ui.english()),
            Self::Backend => match app.render_backend {
                RenderBackend::Auto => 0,
                RenderBackend::OpenGl => 1,
                RenderBackend::Vulkan => 2,
            },
        }
    }
    pub(crate) fn options(self, s: &state::State) -> Vec<&'static str> {
        match self {
            Self::Theme => vec![s.tr("跟随系统", "System"), s.tr("浅色", "Light"), s.tr("深色", "Dark")],
            Self::Language => vec!["简体中文", "English"],
            Self::Backend => vec![s.tr("自动（GL 优先）", "Auto (OpenGL first)"), "OpenGL", "Vulkan"],
        }
    }
}
fn options(v: &mut View, choice: Choice) {
    let Some(anchor) = v.map.find(ToggleMenu(choice)).map(|h| h.visible) else { return };
    let s = &v.app.settings_ui;
    let u = &s.fluent;
    let p = v.p;
    let opts = choice.options(s);
    let selected = choice.selected(v.app);
    let h = opts.len() as i32 * 36 + 8;
    let y = (if bottom(anchor) + h < v.f.bounds.h - 6 { bottom(anchor) } else { anchor.y - h }).max(4);
    let r = box_at(anchor.x, y, anchor.w, h);
    v.map.isolate();
    v.hit(Action::Dismiss, v.f.bounds);
    let y = (6.0 * (1.0 - entrance(elapsed(u.menu_at, FADE)))) as i32;
    let r = R { y: r.y - y, ..r };
    v.layer(inset(r, -15), elapsed(u.menu_at, EXIT), 1.0, |v| {
        v.shadow(r, false);
        v.ctx.fill_round(r, 7.0, c(p.popup));
        v.ctx.stroke_round(r, 7.0, p.line(), 1.0);
        for (i, opt) in opts.into_iter().enumerate() {
            let row = box_at(r.x + 4, r.y + 4 + i as i32 * 36, r.w - 8, 36);
            let a = Action::Choose(choice, i);
            v.hit(a, row);
            if i == selected || u.menu_index == i {
                v.ctx.fill_round(row, 4.0, p.subtle(1.0))
            }
            v.subtle(a, row);
            if i == selected {
                v.ctx.fill_round(box_at(row.x, row.y + 10, 3, 16), 1.5, c(p.accent))
            }
            v.label(inset(row, 10), opt, 14.0, p.ink);
        }
    })
}

fn results(v: &mut View) {
    let p = v.p;
    let u = &v.app.settings_ui.fluent;
    let bar = v.f.search(true);
    let results = copy::matches(v.app);
    let limit = ((v.f.bounds.h - 60) / 54).clamp(1, 5) as usize;
    let h = results.len().min(limit).max(1) as i32 * 54 + 8;
    let w = bar.w.max(332.min(v.f.bounds.w - 24));
    let area = box_at((v.f.bounds.w - w) / 2, bottom(bar) + 3, w, h);
    v.map.isolate();
    v.hit(Action::Dismiss, v.f.bounds);
    v.hit(Action::Find, bar);
    v.hit(Action::ClearFind, box_at(right(bar) - 31, bar.y + 2, 28, 28));
    v.shadow(area, false);
    v.ctx.fill_round(area, 7.0, c(p.popup));
    v.ctx.stroke_round(area, 7.0, p.line(), 1.0);
    if results.is_empty() {
        v.center(area, v.tr("找不到相关设置。", "No settings found."), 14.0, p.muted);
        return;
    }
    let first = u.match_index.saturating_sub(limit - 1);
    for (i, &e) in results.iter().enumerate().skip(first).take(limit) {
        let r = box_at(area.x + 4, area.y + 4 + (i - first) as i32 * 54, w - 8, 54);
        let a = Action::Result(e);
        v.hit(a, r);
        if i == u.match_index {
            v.ctx.fill_round(r, 4.0, p.subtle(1.0))
        } else {
            v.subtle(a, r)
        }
        v.glyph(box_at(r.x + 12, r.y, 20, r.h), e.icon(), 20, p.ink);
        v.label(box_at(r.x + 44, r.y + 6, r.w - 52, 22), e.label(v.s()), 14.0, p.ink);
        v.label(
            box_at(r.x + 44, r.y + 28, r.w - 52, 18),
            copy::localized(v.s(), copy::title(e.tab())),
            12.0,
            p.muted,
        );
    }
}

pub(super) fn popups(v: &mut View) {
    let s = &v.app.settings_ui;
    let u = &s.fluent;
    if let Some(choice) = u.menu {
        options(v, choice);
        return;
    }
    if u.searching && !u.query.trim().is_empty() {
        results(v);
        return;
    }
    let now = now_ms();
    if s.toast_until > now {
        let p = v.p;
        let w = (v.width(&s.toast, 14.0) + 62).clamp(215.min(v.f.bounds.w - 22), v.f.bounds.w - 22);
        let lines = wrap(v.fonts, &s.toast, 14.0, w - 58);
        let height = lines.len() as i32 * 20 + 26;
        let fade = elapsed(s.toast_until - 2200, FADE).min((s.toast_until - now) as f32 / 167.0);
        let b = box_at(
            (v.f.bounds.w - w) / 2,
            v.f.bounds.h - 22 - height + (10.0 * (1.0 - fade)) as i32,
            w,
            height,
        );
        v.layer(inset(b, -16), fade, 1.0, |v| {
            v.shadow(b, false);
            v.ctx.fill_round(b, 8.0, c(p.dialog));
            v.ctx.stroke_round(b, 8.0, p.line(), 1.0);
            v.glyph(box_at(b.x + 14, b.y, 20, height), "notice", 19, p.accent);
            v.lines(box_at(b.x + 44, b.y + 13, w - 58, height - 26), &lines, 14.0, 20, p.ink);
        });
        return;
    }
    if u.tip_at == 0 || now - u.tip_at < 620 || u.press.is_some() {
        return;
    }
    let Some(a) = u.hover else { return };
    let label = match a {
        Action::Close => v.tr("关闭", "Close").to_string(),
        Action::Minimize => v.tr("最小化", "Minimize").into(),
        Action::Maximize => {
            if u.maximized { v.tr("还原", "Restore down") } else { v.tr("最大化", "Maximize") }.into()
        }
        Action::Back => v.tr("返回", "Back").into(),
        Action::Drawer => v.tr("导航", "Navigation").into(),
        Action::Set(SetHit::ResetSlider(id)) => rows::reset_hint(v.app, id),
        _ => return,
    };
    let Some(r) = v.map.find(a).map(|h| h.visible) else { return };
    let w = v.width(&label, 12.0) + 20;
    let top = if bottom(r) + 40 > v.f.bounds.h { r.y - 34 } else { bottom(r) + 4 };
    let b = box_at((right(r) - w).clamp(4, (v.f.bounds.w - w - 4).max(4)), top, w, 29);
    v.shadow(b, false);
    v.ctx.fill_round(b, 5.0, c(v.p.popup));
    v.ctx.stroke_round(b, 5.0, v.p.border(), 1.0);
    v.center(b, &label, 12.0, v.p.ink);
}
