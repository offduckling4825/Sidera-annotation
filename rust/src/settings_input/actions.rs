use super::*;

fn start_modal(app: &mut App, replace: bool) {
    let u = &mut app.settings_ui.fluent;
    u.close_popups();
    u.hover(None);
    u.restore_focus = u.focused.take();
    u.closed_by_accept = false;
    u.replacing = replace;
    u.scroll_to(Zone::Dialog, 0, false);
    if !replace {
        u.scroll_to(Zone::List, 0, false);
    }
    u.process_msg.clear();
    u.log_cache.get_mut().take();
    // Input queued before the modal's first frame must not reach the page.
    *u.map.get_mut() = Default::default();
}

fn navigate(app: &mut App, tab: Tab, item: Option<Entry>, record: bool) {
    let s = &mut app.settings_ui;
    let gate = match tab {
        Tab::Developer if !s.developer_unlocked => Some(Dialog::Developer),
        Tab::Addins if !s.fluent.addins_unlocked => Some(Dialog::Addins),
        _ => None,
    };
    if let Some(dialog) = gate {
        s.show_dialog(dialog);
        s.fluent.pending = item;
        start_modal(app, false);
        return;
    }
    if s.tab != tab {
        if record {
            s.fluent.history.push(s.tab);
            if s.fluent.history.len() > 64 {
                s.fluent.history.remove(0);
            }
        }
        s.fluent.last_tab = Some(s.tab);
        s.select(tab);
        app.settings_page = 0;
        *s.fluent.map.get_mut() = Default::default();
    }
    s.fluent.select_target(tab, item);
}

fn setting(rt: &Rt, app: &mut App, h: SetHit) {
    if let SetHit::Tab(tab) | SetHit::Shortcut(tab) = h {
        navigate(app, tab, None, true);
        return;
    }
    let replace = h == SetHit::ClearLog && app.show_diag;
    let was_modal = win::modal(app);
    app.settings_ui.fluent.close_popups();
    if h == SetHit::Logs {
        let lines = crate::diag_log::tail(400);
        app.settings_ui.fluent.log_empty = lines.is_empty();
        let text = if lines.is_empty() {
            app.settings_ui.tr("暂无日志", "No log entries yet.").into()
        } else {
            lines.join("\n")
        };
        crate::show_inspector(app, crate::settings_state::Inspector::Logs, text);
    } else {
        crate::handle_settings_hit(rt, app, h);
    }
    if h == SetHit::GpuRender {
        app.settings_ui.fluent.graphics_edited = true;
    }
    if h == SetHit::PenTapEnabled {
        app.settings_ui.fluent.tap_at = now_ms();
    }
    if (!was_modal || replace) && win::modal(app) {
        start_modal(app, replace);
    }
}

fn choose(rt: &Rt, app: &mut App, c: Choice, i: usize) {
    let u = &mut app.settings_ui.fluent;
    u.menu = None;
    u.hover(None);
    u.focused = u.restore_focus.take();
    if c.selected(app) == i {
        return;
    }
    match c {
        Choice::Theme => {
            if let Some(&choice) = [Preference::System, Preference::Light, Preference::Dark].get(i) {
                setting(rt, app, SetHit::Theme(choice));
            }
        }
        Choice::Language => {
            setting(rt, app, SetHit::Language(if i == 0 { Language::Chinese } else { Language::English }))
        }
        Choice::Backend => {
            if let Some(&backend) = [RenderBackend::Auto, RenderBackend::OpenGl, RenderBackend::Vulkan].get(i)
            {
                app.render_backend = backend;
                app.settings_ui.fluent.graphics_edited = true;
                app::save_settings(app);
                app.settings_ui.notify(
                    app.settings_ui
                        .tr("渲染后端已切换，重启后生效", "Restart Sidera to use the new graphics API."),
                );
            }
        }
    }
}

fn process(rt: &Rt, app: &mut App, hit: ProcessHit) {
    use ProcessHit as H;
    app.settings_ui.fluent.process_msg.clear();
    if hit == H::Add {
        let value = app.process_input.trim();
        if value.is_empty() || app.process_rules.len() >= 64 {
            return;
        }
        if app.process_rules.iter().any(|r| r == value) {
            app.settings_ui.fluent.process_msg =
                app.settings_ui.tr("已添加此规则。", "This rule has already been added.").into();
            return;
        }
    }
    crate::process_action(rt, app, hit);
    match hit {
        H::Scan | H::View(_) => app.settings_ui.fluent.scroll_to(Zone::List, 0, false),
        H::Add => {
            let u = &app.settings_ui.fluent;
            if let Some(a) = u.map.borrow().area(Zone::List) {
                let height = if a.viewport.w < 406 { 74 } else { 56 };
                u.scroll_to(
                    Zone::List,
                    (height * app.process_rules.len() as i32 - a.viewport.h).max(0),
                    false,
                );
            }
        }
        _ => {}
    }
}

fn pick(rt: &Rt, app: &mut App, h: PickerHit) {
    let color = match h {
        PickerHit::Edit(t) => {
            crate::open_value_input(rt, app, t);
            return;
        }
        PickerHit::Preset(i) => settings_panel::PRESETS.get(i).map(|a| a.rgb()),
        PickerHit::Recent(i) => app.settings_ui.recent.get(i).copied(),
        _ => None,
    };
    if let Some(rgb) = color {
        app.settings_ui.picker = Some(ColorDraft::new(rgb));
    }
}

pub(super) fn activate(rt: &Rt, app: &mut App, a: Action) {
    if app.settings_ui.fluent.position.is_some() {
        if matches!(a, Action::Accept | Action::Cancel) {
            leave_desktop(rt, app, a == Action::Accept);
        }
        return;
    }
    match a {
        Action::Set(h) => setting(rt, app, h),
        Action::Navigate(e) | Action::Result(e) => {
            if e == Entry::Quit {
                setting(rt, app, SetHit::Quit)
            } else {
                navigate(app, e.tab(), Some(e), true);
            }
        }
        Action::ToggleMenu(c) => {
            let selected = c.selected(app);
            let u = &mut app.settings_ui.fluent;
            u.restore_focus = u.focused.take();
            u.menu = Some(c);
            u.menu_index = selected;
            u.menu_at = now_ms();
        }
        Action::Choose(c, i) => choose(rt, app, c, i),
        Action::Back => {
            if app.settings_ui.fluent.drawer {
                app.settings_ui.fluent.set_drawer(false);
            } else {
                let tab = app.settings_ui.fluent.history.pop().unwrap_or(Tab::Home);
                navigate(app, tab, None, false);
            }
        }
        Action::Drawer => {
            let u = &mut app.settings_ui.fluent;
            u.set_drawer(!u.drawer);
        }
        Action::Minimize | Action::Maximize =>
        {
            #[cfg(unix)]
            if let Some(w) = &app.settings_ui.window {
                if a == Action::Minimize {
                    w.minimize()
                } else {
                    w.toggle_maximize()
                }
            }
        }
        Action::Close => app.settings_ui.closing_at = now_ms(),
        Action::Find | Action::ClearFind => {
            let u = &mut app.settings_ui.fluent;
            if a == Action::ClearFind {
                u.query.clear();
                u.match_index = 0;
                u.select_query = false;
            }
            u.searching = true;
            u.search_at = now_ms();
        }
        Action::Step(id, dir) => step(app, id, dir),
        Action::Preview => enter_desktop(rt, app),
        Action::Process(h) => process(rt, app, h),
        Action::Pick(h) => pick(rt, app, h),
        Action::Accept | Action::Cancel if win::modal(app) => {
            app.settings_ui.fluent.closed_by_accept = a == Action::Accept;
            app.settings_ui.overlay_closing_at = now_ms();
        }
        Action::Dismiss => {
            let u = &mut app.settings_ui.fluent;
            u.close_popups();
            u.focused = u.restore_focus.take();
            u.hover(None);
        }
        _ => {}
    }
}

/// Finish one dialog after its exit transition. A confirmation over the log
/// viewer must not dismiss or reset the viewer when the user cancels.
pub(crate) fn finish_dialog(rt: &Rt, app: &mut App, wps: Option<&WpsBridge>) {
    let s = &mut app.settings_ui;
    s.overlay_closing_at = 0;
    let u = &mut s.fluent;
    u.hover(None);
    u.press = None;
    u.focused = u.restore_focus.take();
    let accept = std::mem::take(&mut u.closed_by_accept);
    let item = u.pending.take();
    *u.map.get_mut() = Default::default();
    if let Some(dialog) = s.dialog.take() {
        if accept {
            match dialog {
                Dialog::Developer | Dialog::Addins => {
                    let target = if dialog == Dialog::Developer {
                        s.developer_unlocked = true;
                        Tab::Developer
                    } else {
                        u.addins_unlocked = true;
                        Tab::Addins
                    };
                    navigate(app, target, item, true);
                }
                Dialog::Register | Dialog::Remove | Dialog::ClearLogs => {
                    s.dialog = Some(dialog);
                    crate::handle_dialog(rt, app, DialogHit::Continue);
                    start_modal(app, true);
                    app.settings_ui.fluent.scroll_to(Zone::List, 0, false);
                    app.settings_ui.fluent.log_empty = dialog == Dialog::ClearLogs;
                }
            }
        } else if app.show_diag {
            u.replacing = true;
            s.overlay_at = now_ms();
        }
    } else if let Some(picker) = s.picker.take() {
        if accept {
            let rgb = picker.rgb();
            let accent =
                settings_panel::PRESETS.into_iter().find(|v| v.rgb() == rgb).unwrap_or(Accent::Custom(rgb));
            crate::save_theme_selection(app, crate::ui_theme::Theme { accent, ..app.theme });
        }
    } else if app.confirm_quit {
        app.confirm_quit = false;
        if accept {
            if let Some(bridge) = wps {
                bridge.clear_layout();
            }
            crate::process_block::stop_daemon();
            std::process::exit(0);
        }
    } else if app.process_block_open {
        crate::set_process_keyboard(rt, app, false);
        app.process_block_open = false;
        app.settings_open = true;
    } else if app.show_diag {
        app.show_diag = false;
        u.log_cache.get_mut().take();
    }
    crate::apply_input_shape(rt, app);
    rt.redraw_preferences(app, false);
}
