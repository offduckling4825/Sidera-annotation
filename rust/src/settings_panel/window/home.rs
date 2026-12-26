use super::*;
use Action::Set;

// Keep only a 2x thumbnail between frames. Area averaging preserves the pen stroke.
fn startup_thumbnail() -> &'static Pixmap {
    static THUMBNAIL: std::sync::OnceLock<Pixmap> = std::sync::OnceLock::new();
    THUMBNAIL.get_or_init(|| {
        let art = crate::splash_paint::artwork();
        let size = crate::page_cache::preview_size(art.width(), art.height(), 280, 112);
        crate::page_cache::reduced_ink(&art, size).unwrap_or(art)
    })
}

pub(super) fn draw(v: &mut View, area: R) -> i32 {
    let app = v.app;
    let s = &app.settings_ui;
    let p = v.p;
    let wide = v.f.bounds.w >= 928;
    let hero = if wide { 103 } else { 153 };
    let art = startup_thumbnail();
    let width = (56 * art.width() / art.height()) as i32;
    let thumb = box_at(area.x, area.y + if wide { 20 } else { 16 }, width + 6, 62);
    let appearance = Action::Navigate(Entry::Theme);
    v.hit(appearance, thumb);
    if v.visible(thumb) {
        v.ctx.fill_round(thumb, 4.0, c(0x141414));
        v.image(inset(thumb, 3), art);
        if v.hot(appearance) > 0.0 {
            v.ctx.stroke_round(thumb, 4.0, alpha(p.accent, (v.hot(appearance) * 240.0) as u8), 2.0)
        }
    }
    let x = right(thumb) + 13;
    let intro = box_at(x, thumb.y, (right(area) - x).min(150), 21);
    v.bold(intro, "Sidera", 15.0, p.ink);
    v.label(R { y: bottom(intro), h: 18, ..intro }, crate::app::VERSION, 12.0, p.muted);
    let about = box_at(x, thumb.y + 39, 118, 24);
    let a = Action::Navigate(Entry::Version);
    v.hit(a, box_at(x, about.y - 5, 118, 36));
    v.label(about, v.tr("关于 Sidera", "About Sidera"), 13.0, theme::mix(p.accent, p.muted, v.hot(a) * 0.3));
    let render = app.render_info.borrow();
    let backend = if render.contains("Vulkan") {
        "Vulkan"
    } else if render.contains("OpenGL") || render.contains("GLES") {
        "OpenGL"
    } else if render.contains("DX12") {
        "DX12"
    } else {
        "CPU"
    };
    let pair_width = if wide { ((right(area) - right(intro) - 7) / 2).min(213) } else { area.w / 2 };
    let start = right(area) - pair_width * 2;
    let link = Action::Navigate(Entry::Wps);
    for (i, (item, a, value)) in [
        (Entry::Wps, link, rows::connection(app)),
        (Entry::Renderer, Action::Navigate(Entry::Renderer), backend),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = box_at(start + i as i32 * pair_width, area.y + if wide { 22 } else { 94 }, pair_width, 55);
        v.hit(a, rect);
        v.subtle(a, rect);
        v.glyph(box_at(rect.x + 6, rect.y, 23, rect.h), item.icon(), 23, p.ink);
        let width = rect.w - 43;
        let label = if item == Entry::Wps && width < 106 {
            "WPS"
        } else if item == Entry::Renderer && width < 125 {
            v.tr("显卡渲染", "Graphics")
        } else {
            item.label(s)
        };
        v.label(box_at(rect.x + 36, rect.y + 7, width, 20), label, 14.0, p.ink);
        let detail = if s.english() && width < 102 && value == "Waiting for WPS" { "Waiting" } else { value };
        v.label(box_at(rect.x + 36, rect.y + 28, width, 19), detail, 12.0, p.muted);
    }
    let col = if wide { (area.w - 10) / 2 } else { area.w };
    let left = box_at(area.x, area.y + hero, col, area.h);
    let mut y = left.y;
    let mut recent = s.fluent.recent.clone();
    for tab in [Tab::Appearance, Tab::General, Tab::Developer, Tab::Addins, Tab::Experimental] {
        if !recent.contains(&tab) {
            recent.push(tab)
        }
    }
    let suggestions = recent[..3]
        .iter()
        .map(|&tab| {
            let (icon, help) = match tab {
                Tab::Appearance => {
                    ("paint", v.tr("显示模式、主题色和工具栏", "Color mode, accent color and toolbars"))
                }
                Tab::General => (
                    "sys",
                    v.tr("启动、渲染、进程屏蔽和缓存", "Startup, rendering, process blocking and cache"),
                ),
                Tab::Developer => ("touch", v.tr("手掌擦除和轻点判定", "Palm erasing and tap limits")),
                Tab::Addins => ("plug", v.tr("WPS 联动和加载项登记", "WPS status and add-in registration")),
                _ => ("labs", v.tr("兼容模式书写和放映淡化", "Pen input and slide show fading")),
            };
            (tab, icon, wrap(v.fonts, help, 12.0, col - 109))
        })
        .collect::<Vec<_>>();
    let rows = suggestions.iter().map(|a| rec_height(&a.2)).sum::<i32>();
    y += card(
        v,
        left,
        v.tr("推荐设置", "Recommended settings"),
        v.tr("最近使用的和常用的设置", "Recent and commonly used settings"),
        rows,
    );
    for (tab, icon, detail) in suggestions {
        y += link_row(
            v,
            R { y, ..left },
            Set(SetHit::Shortcut(tab)),
            icon,
            copy::localized(s, copy::title(tab)),
            &detail,
            "",
        );
    }
    y += 10;
    let size = Entry::Scale;
    let id = SliderId::Scale;
    let size_h = if col < 306 || s.english() && col < 322 { 112 } else { 86 };
    let timer = [Entry::Icons, Entry::Timer];
    let block = row_heights(v, left, &timer) + 60 + size_h;
    y += card(
        v,
        R { y, ..left },
        v.tr("工具栏", "Toolbars"),
        v.tr(
            "画笔和橡皮擦的设置面板会随工具栏一起缩放。",
            "The pen and eraser panels resize with the toolbars.",
        ),
        block,
    );
    let x = left.x + 20;
    let full = col - 40;
    let nw = v.number_width(id);
    let b = box_at(x + full - nw, y + size_h - 83, nw, 40);
    v.label(
        box_at(x, y, if size_h == 112 { full } else { full - nw - 4 }, if size_h == 112 { 22 } else { 42 }),
        size.label(s),
        14.0,
        p.ink,
    );
    let range = box_at(x, bottom(b), full, 35);
    if v.visible(R { y, h: size_h, ..left }) {
        v.numeric(size, id, R { y, h: size_h, ..left }, Some(range), b)
    }
    y += size_h;
    for e in timer {
        y += rows::row(v, R { y, ..left }, e, true);
    }
    let pos = if app.sidebar_startup_position == 50 {
        v.tr("居中", "Center").to_string()
    } else {
        format!("{}%", app.sidebar_startup_position)
    };
    y += link_row(
        v,
        R { y, ..left },
        Action::Navigate(Entry::Position),
        "margins",
        Entry::Position.label(s),
        &[],
        &pos,
    );
    let second = if wide { box_at(area.x + col + 10, left.y, col, left.h) } else { R { y: y + 10, ..left } };
    let mut row = second.y;
    let show = [Entry::Fade, Entry::Cache, Entry::PreviewPages];
    let block = row_heights(v, second, &show) + 60;
    row += card(
        v,
        second,
        v.tr("幻灯片放映", "Slide shows"),
        v.tr("管理放映时的工具栏和页面预览。", "Manage toolbars and page previews during a presentation."),
        block,
    );
    for e in show {
        row += rows::row(v, R { y: row, ..second }, e, true);
    }
    row += link_row(
        v,
        R { y: row, ..second },
        Set(SetHit::Shortcut(Tab::Addins)),
        "plug",
        Entry::Wps.label(s),
        &[],
        rows::connection(app),
    );
    row += 10;
    let chips = if full >= 274 { 48 } else { 90 };
    let block = chips + 60 + row_heights(v, second, &[Entry::Theme]);
    row += card(
        v,
        R { y: row, ..second },
        v.tr("外观", "Appearance"),
        v.tr("选择主题色", "Choose your accent color"),
        block,
    );
    details::colors(v, box_at(second.x + 20, row, full, chips - 9), false, false);
    row += chips;
    row += rows::row(v, R { y: row, ..second }, Entry::Theme, true);
    row += link_row(
        v,
        R { y: row, ..second },
        Set(SetHit::ThemeAccent),
        "accent",
        v.tr("自定义主题色", "Custom accent color"),
        &[],
        "",
    );
    y = y.max(row) + 20;
    let mut x = area.x;
    for (entry, h) in [
        (Entry::Process, SetHit::ProcessBlock),
        (Entry::Logs, SetHit::Logs),
        (Entry::Diagnostics, SetHit::SysInfo),
    ] {
        let label = entry.label(s);
        let width = v.width(label, 14.0) + 28;
        if x + width > right(area) {
            x = area.x;
            y += 40;
        }
        let r = box_at(x, y, width, 40);
        let a = Set(h);
        v.hit(a, r);
        let ink = theme::mix(p.accent, p.muted, v.hot(a) * 0.32);
        v.glyph(R { w: 17, ..r }, entry.icon(), 17, ink);
        v.label(R { x: x + 26, w: width - 26, ..r }, label, 14.0, ink);
        x += width + 20;
    }
    y - area.y + 63
}

fn card(v: &mut View, r: R, title: &str, sub: &str, body: i32) -> i32 {
    let width = r.w - 42;
    let lines = wrap(v.fonts, sub, 14.0, width);
    let titles = wrap(v.fonts, title, 20.0, width);
    let head = (20 + 28 * titles.len() as i32 + 6 + 20 * lines.len() as i32 + 16).max(100);
    let box_r = R { h: head + body, ..r };
    if v.visible(box_r) {
        v.card(box_r, None);
        let mut y = r.y + 20;
        for l in &titles {
            v.bold(box_at(r.x + 21, y, width, 28), l, 20.0, v.p.ink);
            y += 28
        }
        v.lines(box_at(r.x + 21, y + 6, width, head), &lines, 14.0, 20, v.p.muted);
    }
    head
}
fn rec_height(lines: &[String]) -> i32 {
    if lines.is_empty() {
        60
    } else {
        70.max(42 + 16 * lines.len() as i32)
    }
}
fn link_row(v: &mut View, r: R, a: Action, icon: &str, label: &str, lines: &[String], status: &str) -> i32 {
    let h = rec_height(lines);
    let b = R { h, ..r };
    if !v.visible(b) {
        return h;
    }
    v.hit(a, b);
    v.rule(r.x + 1, r.y, r.w - 2);
    v.subtle(a, b);
    let p = v.p;
    let pad = if r.w < 350 { 14 } else { 21 };
    v.glyph(box_at(r.x + pad, r.y, 23, h), icon, 23, p.ink);
    v.glyph(box_at(right(r) - pad - 17, r.y, 17, h), "right", 17, p.ink);
    let x = r.x + pad + 36;
    let w = r.w - 2 * pad - 65;
    let sw = v.width(status, 13.0);
    let stacked = v.width(label, 14.0) + sw + 6 > w && sw > 0;
    let y = middle(b) - 10 - 8 * lines.len() as i32 - if stacked { 9 } else { 0 };
    v.label(box_at(x, y, if stacked { w } else { w - sw }, 20), label, 14.0, p.ink);
    v.lines(box_at(x, y + 20, w, h), lines, 12.0, 16, p.muted);
    v.label(
        box_at(if stacked { x } else { x + w - sw }, y + if stacked { 19 } else { 0 }, sw, 20),
        status,
        13.0,
        p.muted,
    );
    h
}
fn row_heights(v: &mut View, r: R, list: &[Entry]) -> i32 {
    // Measure with exactly the same font and column widths, outside the viewport.
    list.iter().map(|&e| rows::row(v, R { y: -10000, ..r }, e, true)).sum()
}
