use super::*;
use Action::Set;
use Entry::*;

pub(super) fn reset_hint(app: &App, id: SliderId) -> String {
    let spec = value_input::spec(app, Target::Setting(id));
    let default = match id {
        SliderId::Alpha => id.default_value() * 100.0 / 255.0,
        SliderId::Scale => id.default_value() * 100.0,
        _ => id.default_value(),
    };
    let space = if matches!(spec.unit, "%" | "×") { "" } else { " " };
    let unit = if id == SliderId::PreviewPages && app.settings_ui.english() { "slides" } else { spec.unit };
    let value = format!("{:.*}{space}{unit}", spec.digits, default);
    if app.settings_ui.english() {
        format!("Reset to {value}")
    } else {
        format!("恢复默认值（{value}）")
    }
}

pub(super) fn connection(app: &App) -> &'static str {
    if app.wps_connected {
        app.settings_ui.tr("已连接", "Connected")
    } else {
        app.settings_ui.tr("等待连接", "Waiting for WPS")
    }
}
fn title(v: &mut View, r: R, zh: &'static str, en: &'static str) -> i32 {
    v.bold(R { h: 20, ..r }, v.tr(zh, en), 14.0, v.p.ink);
    28
}
#[cfg(unix)]
fn hint(v: &mut View, r: R, msg: &str) -> i32 {
    let lines = wrap(v.fonts, msg, 13.0, r.w - 4);
    v.lines(box_at(r.x + 2, r.y + 4, r.w - 4, r.h), &lines, 13.0, 18, v.p.muted);
    lines.len() as i32 * 18 + 4
}
fn note(v: &mut View, r: R, msg: &str, warning: bool) -> i32 {
    let p = v.p;
    let lines = wrap(v.fonts, msg, 13.0, r.w - 60);
    let h = lines.len() as i32 * 18 + 28;
    let b = R { h, ..r };
    if v.visible(b) {
        v.ctx.fill_round(b, 7.0, if warning { c(p.pair(0xfff4ce, 0x433519)) } else { p.subtle(0.8) });
        v.ctx.stroke_round(b, 7.0, p.border(), 1.0);
        v.glyph(
            R { x: r.x + 16, w: 18, ..b },
            if warning { "warn" } else { "notice" },
            18,
            if warning { p.pair(0x9d5d00, 0xffcf61) } else { p.accent },
        );
        v.lines(box_at(r.x + 45, r.y + 14, r.w - 60, h), &lines, 13.0, 18, p.ink);
    }
    h
}
pub(super) fn content(v: &mut View, area: R) -> i32 {
    let app = v.app;
    let s = &app.settings_ui;
    if s.tab == Tab::Home {
        return super::home::draw(v, area);
    }
    let mut y = area.y + 12;
    macro_rules! at {
        () => {
            R { y, ..area }
        };
    }
    macro_rules! group{($zh:expr,$en:expr,$($item:expr),+)=>{{
        y+=title(v,at!(),$zh,$en);
        $(if $item.available(app){y+=row(v,at!(),$item,false)+4;})+
    }}}
    match s.tab {
        Tab::Appearance => {
            y += row(v, at!(), Theme, false) + 4;
            y += row(v, at!(), AccentColor, false) + 17;
            group!("工具栏", "Toolbars", Alpha, Scale, Position, Fade, Icons);
            return y - area.y + 10;
        }
        Tab::General => {
            group!("启动与工具栏", "Startup and toolbars", Autostart, StartupDelay, AutoExpand);
            y += 19;
            group!("渲染", "Rendering", Renderer);
            if app.render_info.borrow().starts_with("CPU") && !app.render_compat && !s.fluent.graphics_edited
            {
                y += note(
                    v,
                    at!(),
                    s.tr(
                        "显卡渲染不可用，已改用 CPU。",
                        "GPU rendering is unavailable. Sidera is using the CPU.",
                    ),
                    true,
                ) + 4;
            }
            y += row(v, at!(), Cpu, false) + 4;
            if both_backends(app) {
                y += row(v, at!(), Gpu, false) + 4;
            }
            if app.render_compat
                || s.fluent.graphics_edited
                || app.render_backend != crate::app::RenderBackend::Auto
            {
                let api = if app.render_compat {
                    "CPU"
                } else if both_backends(app) && Choice::Backend.selected(app) > 0 {
                    Choice::Backend.options(s)[Choice::Backend.selected(app)]
                } else {
                    s.tr("自动选择", "Automatic")
                };
                let msg = if s.english() {
                    format!("Restart Sidera to apply the selection ({api}).")
                } else {
                    format!("重启 Sidera 后生效。渲染方式已设为“{api}”。")
                };
                y += note(v, at!(), &msg, false) + 4;
            }
            y += 19;
            group!("课堂工具", "Classroom tools", Process, Cache, PreviewPages, Timer);
            y += 19;
            group!("语言", "Language", Entry::Language);
        }
        Tab::Addins => {
            y+=note(v,at!(),s.tr("操作前请保存课件并完全退出 WPS。修改完成后，重新打开 WPS。","Save your slides and quit WPS completely before making changes. Reopen WPS when finished."),true)+23;
            group!("WPS 演示", "WPS Presentation", Wps, Register, Remove);
        }
        Tab::Experimental => {
            group!("设置", "Settings", Window);
            #[cfg(unix)]
            {
                y += 19;
                group!("兼容模式", "Compatibility mode", ReduceWait, SkipRedraw);
                y += hint(
                    v,
                    at!(),
                    s.tr(
                        "仅适用于 X11 和 XWayland，不需要开启渲染兼容模式。",
                        "Only for X11 and XWayland. CPU rendering is not required.",
                    ),
                ) + 4;
            }
            y += 19;
            group!("WPS 放映", "WPS slide shows", SmartFade);
        }
        Tab::Developer => {
            group!("手掌擦除", "Palm erasing", Threshold, EraseScale);
            y += 19;
            group!("画笔设置", "Pen settings", IgnoreTap);
            if app.pen_tap.enabled {
                let begin = y;
                let fade = elapsed(s.fluent.tap_at, ENTER);
                let mut draw = |v: &mut View| {
                    for item in [PenTapTime, PenTapFinger, PenTapPointer] {
                        y += row(v, at!(), item, false) + 4;
                    }
                };
                if fade < 1.0 && begin < bottom(v.clip) {
                    let r = box_at(area.x, begin, area.w, bottom(v.clip) - begin);
                    v.layer(r, fade, 1.0, |v| draw(v));
                } else {
                    draw(v)
                }
            }
        }
        Tab::About => {
            y += about(v, at!()) + 23;
            group!("项目与许可", "Project and license", License, Repository);
            y += 19;
            group!("诊断与日志", "Diagnostics and logs", Logs, Diagnostics);
        }
        Tab::Home => unreachable!(),
    }
    y - area.y + 28
}

fn about(v: &mut View, r: R) -> i32 {
    let p = v.p;
    let x = r.x + 5;
    let height = 94;
    v.logo(box_at(x, r.y + 10, 76, 76));
    v.bold(box_at(x + 94, r.y + 16, r.w - 105, 32), v.tr("Sidera · 星罗", "Sidera"), 22.0, p.ink);
    v.label(
        box_at(x + 94, r.y + 53, r.w - 100, 22),
        &format!("{} {}", v.tr("版本", "Version"), crate::app::VERSION),
        14.0,
        p.muted,
    );
    v.anchor(Version, R { h: height, ..r });
    let mut y = r.y + height + 20;
    y += title(v, R { y, ..r }, "项目成员", "Credits");
    let who = [
        (v.tr("项目作者", "Author"), "Carl_Jin"),
        (v.tr("贡献者 · 功能与兼容性开发", "Contributor · Features and compatibility"), "Gary_6Stones"),
        (v.tr("教程与体验顾问", "Tutorial & UX advisor"), "ofkuyu"),
    ];
    let h = if r.w < 440 { 66 } else { 46 };
    let card = box_at(r.x, y, r.w, h * 3);
    v.card(card, None);
    for (i, (role, name)) in who.into_iter().enumerate() {
        let y = y + h * i as i32;
        if i > 0 {
            v.rule(r.x + 1, y, r.w - 2)
        }
        let single = h == 46;
        let split = (r.w * 6 / 10).max(270).min(r.w - 135);
        let area =
            box_at(r.x + 18, y, if single { split - 22 } else { r.w - 36 }, if single { h } else { 35 });
        let lines = wrap(v.fonts, role, 14.0, area.w);
        v.lines(centered(area, area.w, lines.len() as i32 * 18), &lines, 14.0, 18, p.muted);
        let value = if single {
            box_at(r.x + split, y, r.w - split - 15, h)
        } else {
            box_at(r.x + 18, y + 30, r.w - 36, 27)
        };
        v.label(value, name, 14.0, p.ink);
    }
    v.anchor(Credits, card);
    bottom(card) - r.y
}

pub(super) fn row(v: &mut View, r: R, item: Entry, brief: bool) -> i32 {
    let app = v.app;
    let p = v.p;
    let s = &app.settings_ui;
    let slider = item.slider();
    let toggle = item.toggle(app);
    let choice = match item {
        Theme => Some(Choice::Theme),
        Entry::Language => Some(Choice::Language),
        Gpu => Some(Choice::Backend),
        _ => None,
    };
    let label = match item {
        License => "GNU GPL v3",
        Repository => s.tr("GitHub 仓库", "GitHub repository"),
        _ => item.label(s),
    };
    let info;
    let help = if brief {
        ""
    } else if item == Renderer {
        info = app.render_info.borrow().replace('（', " (").replace('）', ")");
        &info
    } else if item == Fade && app.toolbar_fade == ToolbarFade::Smart {
        s.tr(
            "放映时闲置 6 秒后整栏变淡。开启后会关闭智能淡化。",
            "Fade the entire toolbar after 6 seconds of inactivity. This turns off smart fading.",
        )
    } else if item == IgnoreTap && !app.pen_tap.enabled {
        s.tr(
            "轻点画布会关闭画笔面板并留下笔迹。",
            "Tapping the canvas closes pen settings and leaves a mark.",
        )
    } else {
        item.help(s)
    };
    let action = match item {
        AccentColor => Some(Set(SetHit::ThemeAccent)),
        Process => Some(Set(SetHit::ProcessBlock)),
        Logs => Some(Set(SetHit::Logs)),
        Diagnostics => Some(Set(SetHit::SysInfo)),
        License => Some(Set(SetHit::License)),
        Repository => Some(Set(SetHit::Repository)),
        _ => None,
    };
    let compact = r.w < 526;
    let pad = if brief {
        if r.w < 350 {
            15
        } else {
            22
        }
    } else if r.w < 366 {
        12
    } else if v.f.bounds.w <= 840 {
        14
    } else {
        16
    };
    let gap = if compact {
        12
    } else if slider.is_some() {
        14
    } else {
        16
    };
    let icon = if brief || r.w <= 365 && slider.is_some() { 0 } else { 24 + gap };
    let x = r.x + pad + icon;
    let width = r.w - pad * 2 - icon;
    let slot_width = if let Some(id) = slider {
        let n = v.number_width(id);
        if brief {
            n
        } else {
            ((r.w - 2 * pad) * 60 / 100).max(n + 62)
        }
    } else if toggle.is_some() {
        if r.w < 330 {
            40
        } else {
            74
        }
    } else if let Some(ch) = choice {
        match ch {
            Choice::Theme => 122,
            Choice::Backend if s.english() => 183,
            _ => 156,
        }
    } else {
        match item {
            AccentColor => 115,
            Register | Remove => {
                if s.english() {
                    135
                } else {
                    83
                }
            }
            Process => {
                if s.english() {
                    64
                } else {
                    78
                }
            }
            Wps => v.width(connection(app), 14.0),
            _ if action.is_some() => 18,
            _ => 0,
        }
    };
    let unit_min = if s.english() { 135 } else { 106 };
    let mut stack = slider.is_some()
        && !brief
        && (r.w <= 525 && (!(414..=525).contains(&r.w) || !matches!(item, Alpha | Scale)));
    if width - slot_width - gap < unit_min && toggle.is_none() && slot_width >= 80 {
        stack = true
    }
    if brief && slider.is_some() {
        stack = width - slot_width - gap < if s.english() { 85 } else { 56 };
    }
    let trailing = if stack {
        if slider.is_some() && !brief {
            width
        } else {
            slot_width.min(width)
        }
    } else {
        slot_width
    };
    let tw = if stack || slot_width == 0 { width } else { width - trailing - gap };
    let mut lead = wrap(v.fonts, label, 14.0, tw);
    if lead.is_empty() {
        lead.push(String::new())
    }
    let body = wrap(v.fonts, help, 12.0, tw);
    let preview = item == Position && !brief;
    let preview_label = v.tr("预览", "Preview");
    let preview_w = v.width(preview_label, 12.0);
    let preview_start = if preview { body.last().map_or(0, |l| v.width(l, 12.0)) + 12 } else { 0 };
    let extra_preview = preview && preview_start + preview_w > tw;
    let title_h = lead.len() as i32 * 20;
    let copy_h = title_h
        + if body.is_empty() { 0 } else { 1 + body.len() as i32 * 16 }
        + if extra_preview { 18 } else { 0 };
    let split_range = stack && !brief && slider.is_some() && trailing < 224;
    let controls_h = if split_range { 77 } else { 40 };
    let vpad = if stack && item == Position { 8 } else { 12 };
    let error = slider
        .and_then(|id| s.editor.as_ref().filter(|e| e.target == Target::Setting(id) && !e.error.is_empty()));
    let text_height = if stack {
        copy_h + controls_h + 5 + vpad * 2
    } else {
        (copy_h + 26).max(if brief { 60 } else { 64 })
    };
    let h = text_height + if error.is_some() { 20 } else { 0 };
    let b = R { h, ..r };
    if v.visible(b) {
        if brief {
            v.rule(r.x + 1, r.y, r.w - 2);
            if let Some(a) = action {
                v.subtle(a, b)
            }
        } else {
            v.card(b, action)
        }
        if let Some(a) = action {
            v.hit(a, b)
        }
        let start_y = if stack { r.y + vpad } else { r.y + (text_height - copy_h) / 2 };
        if icon > 0 {
            v.glyph(box_at(r.x + pad, start_y, 24, copy_h), item.icon(), 23, p.ink);
        }
        v.lines(box_at(x, start_y, tw, title_h), &lead, 14.0, 20, p.ink);
        v.lines(box_at(x, start_y + title_h + 1, tw, copy_h), &body, 12.0, 16, p.muted);
        if preview {
            let a = Action::Preview;
            let left = if extra_preview { x } else { x + preview_start };
            let z = box_at(left, start_y + copy_h - 17, preview_w, 17);
            let h = if stack { 30 } else { 40.min(2 * (r.y + text_height - middle(z))) };
            v.hit(a, centered(z, (preview_w + 22).max(44), h));
            v.label(z, preview_label, 12.0, theme::mix(p.accent, p.muted, 0.3 * v.hot(a)));
        }
        let slot = box_at(
            right(r) - pad - trailing,
            if stack { start_y + copy_h + 5 } else { r.y + (text_height - controls_h) / 2 },
            trailing,
            controls_h,
        );
        if let Some((hit, on)) = toggle {
            let a = Set(hit);
            v.hit(a, b);
            v.toggle(a, slot, on);
        } else if let Some(id) = slider {
            let bw = v.number_width(id);
            let numbers = box_at(right(slot) - bw, bottom(slot) - 40, bw, 40);
            let bar = if brief {
                None
            } else if split_range {
                Some(box_at(slot.x, slot.y, slot.w, 36))
            } else {
                Some(box_at(slot.x, slot.y, numbers.x - slot.x - 14, 40))
            };
            v.numeric(item, id, b, bar, numbers);
            if let Some(err) = error {
                let w = v.width(&err.error, 12.0).min(r.w - 2 * pad);
                v.label(box_at(right(b) - pad - w, bottom(b) - 24, w, 18), &err.error, 12.0, p.danger);
            }
        } else if let Some(choice) = choice {
            v.combo(slot, choice)
        } else {
            match item {
                AccentColor => {
                    let rgb = app.theme.accent.rgb();
                    let patch = box_at(slot.x, middle(slot) - 11, 22, 22);
                    v.ctx.fill_round(patch, 3.0, c(rgb));
                    v.ctx.stroke_round(patch, 3.0, alpha(p.ink, 40), 1.0);
                    v.label(box_at(slot.x + 30, slot.y, 68, slot.h), &format!("#{rgb:06X}"), 13.0, p.ink);
                    v.glyph(R { x: right(slot) - 17, w: 17, ..slot }, "right", 17, p.ink);
                }
                Wps => v.center(slot, connection(app), 14.0, p.muted),
                Register => {
                    v.button(Set(SetHit::WpsRegister), slot, v.tr("重新登记", "Register again"), false, true)
                }
                Remove => v.button(Set(SetHit::WpsRemove), slot, v.tr("清除登记", "Unregister"), false, true),
                Process => {
                    v.label(
                        R { w: slot.w - 24, ..slot },
                        if app.process_block_enabled {
                            v.tr("已启用", "On")
                        } else {
                            v.tr("未启用", "Off")
                        },
                        14.0,
                        p.muted,
                    );
                    v.glyph(R { x: right(slot) - 17, w: 17, ..slot }, "right", 17, p.ink);
                }
                Diagnostics | Logs => v.glyph(slot, "right", 17, p.ink),
                Repository | License => v.glyph(slot, "launch", 17, p.ink),
                _ => {}
            }
        }
    }
    if !brief {
        v.anchor(item, b)
    }
    h
}
