//! Independently scrollable, clipped detail lists. Long logs are wrapped
//! once per width and only rows intersecting the current viewport are drawn.
use super::*;
use Action::Process;
use ProcessHit as H;
struct Line {
    top: i32,
    height: i32,
    name: Vec<String>,
    value: Vec<String>,
}
pub(crate) struct Lines {
    key: (i32, state::Inspector, u64),
    height: i32,
    data: Vec<Line>,
}
fn border(v: &mut View, r: R) {
    v.ctx.fill_round(r, 6.0, if v.p.dark { alpha(0x121214, 150) } else { alpha(0xffffff, 150) });
    v.ctx.stroke_round(r, 6.0, v.p.line(), 1.0);
}
pub(super) fn inspector(v: &mut View, b: R) {
    use std::hash::{Hash, Hasher};
    let s = &v.app.settings_ui;
    let log = s.inspector == Inspector::Logs;
    let note = if log {
        v.tr("最多显示最近 400 行记录。", "Up to 400 recent lines.")
    } else {
        v.tr("共享前请移除个人路径和课件信息。", "Remove personal paths and slide details before sharing.")
    };
    let labels = wrap(v.fonts, note, 13.0, b.w);
    v.lines(b, &labels, 13.0, 19, v.p.muted);
    let top = labels.len() as i32 * 19 + 12;
    let list = box_at(b.x, b.y + top, b.w, b.h - top - 14);
    border(v, list);
    let view = inset(list, 1);
    let narrow = list.w < 364;
    let w = if log || narrow { view.w - 36 } else { (view.w * 35 / 100).min(186) };
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    v.app.diag_text.hash(&mut hash);
    let key = (view.w, s.inspector, hash.finish());
    let mut cache = s.fluent.log_cache.borrow_mut();
    if cache.as_ref().is_none_or(|a| a.key != key) {
        let mut height = 0;
        let data = v
            .app
            .diag_text
            .lines()
            .map(|raw| {
                let (header, body) = if log { ("", raw) } else { raw.split_once(": ").unwrap_or(("", raw)) };
                let name = wrap(v.fonts, header, 13.0, if narrow { w } else { w - 18 });
                let value = wrap(v.fonts, body, 13.0, if log || narrow { w } else { view.w - w - 31 });
                let lines = if narrow { name.len() + value.len() } else { name.len().max(value.len()) };
                let h = lines.max(1) as i32 * 19 + if log { 12 } else { 20 };
                let row = Line { top: height, height: h, name, value };
                height += h;
                row
            })
            .collect();
        *cache = Some(Lines { key, height, data });
    }
    let lines = cache.as_ref().unwrap();
    let offset = s.fluent.offset(Zone::List).min((lines.height - view.h).max(0));
    v.layer(view, 1.0, 1.0, |v| {
        v.zone = Some(Zone::List);
        let first = lines.data.partition_point(|r| r.top + r.height <= offset);
        for l in &lines.data[first..] {
            let y = view.y + l.top - offset;
            if y >= bottom(view) {
                break;
            }
            let y_text = y + if log { 6 } else { 10 };
            let label = box_at(view.x + 14, y_text, w, l.height);
            if !log {
                v.lines(label, &l.name, 13.0, 19, v.p.muted);
            }
            let value = if narrow || log {
                R { y: y_text + l.name.len() as i32 * 19, ..label }
            } else {
                box_at(view.x + 12 + w, y_text, view.w - w - 31, l.height)
            };
            v.lines(value, &l.value, 13.0, 19, v.p.ink);
            v.rule(view.x, y + l.height - 1, view.w);
        }
    });
    v.scrollbar(Zone::List, view, lines.height, right(view) - 4);
}
fn instructions(v: &View, w: i32) -> Vec<String> {
    wrap(
        v.fonts,
        v.tr(
            "开启后，匹配的程序会暂停响应。关闭屏蔽后会尝试恢复。",
            "Pause matching apps. Turn blocking off to try to resume them.",
        ),
        12.0,
        w - if w < 355 { 52 } else { 88 },
    )
}
fn process_form(v: &View, w: i32) -> i32 {
    let extra = if v.u().process_msg.is_empty() { 0 } else { 22 };
    39 + instructions(v, w).len() as i32 * 16 + if w < 408 { 86 } else { 44 } + extra + 58
}
pub(super) fn process_height(v: &View, w: i32) -> i32 {
    process_form(v, w) + if w < 408 { 309 } else { 332 }
}
pub(super) fn process_min(v: &View, w: i32) -> i32 {
    process_form(v, w) + 100
}
pub(super) fn process(v: &mut View, b: R) {
    let app = v.app;
    let p = v.p;
    let s = &app.settings_ui;
    let small = b.w < 408;
    let instructions = instructions(v, b.w);
    let h = 34 + instructions.len() as i32 * 16;
    let sw = R { h, ..b };
    let a = Process(H::Enable);
    v.hit(a, sw);
    v.toggle(
        a,
        box_at(right(b) - if b.w < 355 { 40 } else { 76 }, b.y, if b.w < 355 { 40 } else { 76 }, h),
        app.process_block_enabled,
    );
    v.label(
        box_at(b.x, b.y + 6, b.w - 78, 20),
        v.tr("暂停匹配的进程", "Pause matching processes"),
        14.0,
        p.ink,
    );
    v.lines(R { y: b.y + 29, ..b }, &instructions, 12.0, 16, p.muted);
    let line = box_at(b.x, bottom(sw) + 7, if small { b.w } else { b.w - 166 }, 35);
    let error = !s.fluent.process_msg.is_empty();
    v.hit(Process(H::Input), centered(line, line.w, 41));
    v.field(line, app.process_input_active, error);
    let mut input = app.process_input.as_str();
    while !input.is_empty() && v.width(input, 14.0) > line.w - 25 {
        input = &input[input.chars().next().unwrap().len_utf8()..]
    }
    let value = inset(line, 10);
    if input.is_empty() {
        v.label(value, v.tr("按进程名或完整路径添加", "Enter a name or full path"), 13.0, p.muted)
    } else {
        v.label(value, input, 14.0, p.ink)
    }
    if app.process_input_active {
        v.ctx.fill_round(box_at(value.x + v.width(input, 14.0), line.y + 8, 1, 19), 0.0, c(p.ink));
    }
    let bw = if small { (b.w - 8) / 2 } else { 75 };
    let mut y = if small { bottom(line) + 5 } else { line.y - 3 };
    let paste = box_at(right(b) - 2 * bw - 8, y, bw, 41);
    v.button(Process(H::Paste), paste, v.tr("粘贴", "Paste"), false, true);
    v.button(
        Process(H::Add),
        R { x: right(b) - bw, ..paste },
        v.tr("添加", "Add"),
        false,
        !app.process_input.trim().is_empty() && app.process_rules.len() < 64,
    );
    y += 46;
    if error {
        v.label(box_at(b.x, y, b.w, 19), &s.fluent.process_msg, 12.0, p.danger);
        y += 22
    }
    let refresh = if b.w >= 344 {
        100
    } else if s.english() {
        66
    } else {
        58
    };
    let tabs = (b.w - refresh - 6).min(194);
    let running = s.process_view == ProcessView::Running;
    for (i, (kind, text, n)) in [
        (ProcessView::Rules, v.tr("已添加", "Added"), app.process_rules.len()),
        (ProcessView::Running, v.tr("运行中", "Running"), app.process_scan.len()),
    ]
    .into_iter()
    .enumerate()
    {
        let action = Process(H::View(kind));
        let r = box_at(b.x + i as i32 * tabs / 2, y, tabs / 2, 40);
        v.hit(action, r);
        v.subtle(action, r);
        let name = format!("{text}  {n}");
        let size = if v.width(&name, 14.0) > r.w - 4 { 12.0 } else { 14.0 };
        v.center(r, &name, size, p.ink);
        if s.process_view == kind {
            v.ctx.fill_round(box_at(r.x + r.w / 2 - 10, bottom(r) - 3, 20, 3), 1.5, c(p.accent))
        }
    }
    v.button(
        Process(H::Scan),
        box_at(right(b) - refresh, y, refresh, 40),
        if small { v.tr("刷新", "Refresh") } else { v.tr("刷新列表", "Refresh") },
        false,
        true,
    );
    y += 47;
    let limit = app.process_rules.len() >= 64;
    let list = box_at(b.x, y, b.w, bottom(b) - y - if limit { 34 } else { 12 });
    if limit {
        v.label(
            box_at(b.x, bottom(list) + 5, b.w, 20),
            v.tr("已达到 64 条规则上限", "64-rule limit reached"),
            12.0,
            p.muted,
        )
    }
    v.ctx.fill_round(list, 7.0, p.surface());
    v.ctx.stroke_round(list, 7.0, p.border(), 1.0);
    let viewport = inset(list, 1);
    let count = if running { app.process_scan.len() } else { app.process_rules.len() };
    let height = if small { 74 } else { 56 };
    let total = height * count as i32;
    let offset = s.fluent.offset(Zone::List).min((total - viewport.h).max(0));
    v.layer(viewport, 1.0, 1.0, |v| {
        v.zone = Some(Zone::List);
        if count == 0 {
            let msg = if running {
                v.tr("未找到运行中的程序", "No running apps found")
            } else {
                v.tr("还没有添加程序", "No apps added")
            };
            let detail = v.tr(
                "从“运行中”点选程序，或输入进程名或路径。",
                "Select a running process or enter a name or path.",
            );
            let lines = wrap(v.fonts, detail, 12.0, viewport.w - 24);
            v.center(R { y: viewport.y - 16, ..viewport }, msg, 14.0, p.ink);
            for (i, t) in lines.iter().enumerate() {
                v.center(
                    box_at(viewport.x + 12, middle(viewport) + 4 + i as i32 * 17, viewport.w - 24, 17),
                    t,
                    12.0,
                    p.muted,
                )
            }
        }
        let first = (offset / height) as usize;
        let end = count.min(((offset + viewport.h) / height + 1) as usize);
        for i in first..end {
            let r = box_at(viewport.x, viewport.y + height * i as i32 - offset, viewport.w, height);
            process_item(v, r, i, running, small, limit)
        }
    });
    v.scrollbar(Zone::List, viewport, total, right(viewport) - 4);
}
fn process_item(v: &mut View, r: R, i: usize, running: bool, small: bool, limit: bool) {
    let app = v.app;
    let p = v.p;
    let s = &app.settings_ui;
    let (name, detail, hit, applied, alive) = if running {
        let proc = &app.process_scan[i];
        let applies = app.process_rules.iter().any(|rule| crate::process_block::matches(rule, proc));
        (proc.name.as_str(), format!("PID {}  ·  {}", proc.pid, proc.exe), H::Proc(i), applies, true)
    } else {
        let rule = &app.process_rules[i];
        let alive = app.process_scan.iter().any(|p| crate::process_block::matches(rule, p));
        (
            rule.as_str(),
            if rule.contains('/') {
                v.tr("完整路径", "Full path")
            } else {
                v.tr("进程名", "Process name")
            }
            .to_string(),
            H::Rule(i),
            true,
            alive,
        )
    };
    let action = Process(hit);
    if applied || !limit {
        v.hit(action, r);
        v.subtle(action, r);
    }
    let x = r.x + if small { 10 } else { 46 };
    if !small {
        v.glyph(box_at(r.x + 12, r.y, 21, r.h), "window", 21, p.ink)
    }
    let bw = if s.english() && applied {
        77
    } else if small {
        48
    } else {
        69
    };
    let button = box_at(right(r) - bw - 12, middle(r) - 15, bw, 30);
    let status = if !applied {
        ""
    } else if running {
        v.tr("已添加", "Added")
    } else if alive {
        v.tr("运行中", "Running")
    } else {
        v.tr("未运行", "Not running")
    };
    let sw = if small { 0 } else { v.width(status, 12.0) + 10 };
    let w = button.x - x - 9 - sw;
    let lines = wrap(v.fonts, &detail, 11.5, w);
    let n = lines.len().min(if small { 2 } else { 1 });
    let y = middle(r) - (21 + 17 * n as i32) / 2;
    v.label(box_at(x, y, w, 21), name, 14.0, p.ink);
    if n <= 1 {
        v.label(box_at(x, y + 22, w, 17), &detail, 11.5, p.muted)
    } else {
        v.lines(box_at(x, y + 22, w, 34), &lines[..n], 11.5, 17, p.muted)
    }
    if sw > 0 {
        v.label(box_at(button.x - sw, r.y, sw - 5, r.h), status, 12.0, p.muted)
    }
    v.ctx.fill_round(button, 4.0, p.surface());
    v.ctx.stroke_round(button, 4.0, alpha(p.ink, 29), 1.0);
    let verb = if applied { v.tr("移除", "Remove") } else { v.tr("添加", "Add") };
    v.center(button, verb, 13.0, if !applied && limit { p.muted } else { p.ink });
    v.rule(r.x, bottom(r) - 1, r.w);
}
