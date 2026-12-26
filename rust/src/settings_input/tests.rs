use super::*;
use crate::{navigation_tests::fixture, settings_state::Inspector, ui, Ip};

fn session(w: i32, h: i32) -> (Rt, App) {
    let (rt, mut app, _) = fixture(false);
    app.configure_geometry(w, h, 1.0);
    app.settings_open = true;
    app.settings_ui.modern = true;
    app.settings_ui.preferences.enabled = true;
    app.settings_ui.start_page();
    (rt, app)
}
fn render(rt: &Rt, app: &mut App) {
    app.settings_ui.tab_at = 0;
    app.settings_ui.overlay_at = 0;
    let mut pm = tiny_skia::Pixmap::new(app.screen_w as u32, app.screen_h as u32).unwrap();
    ui::draw_settings_window(app, &rt.fonts, None, &mut pm, 1.0);
}
fn rect(app: &App, action: Action) -> R {
    app.settings_ui.fluent.map.borrow().find(action).unwrap_or_else(|| panic!("missing {action:?}")).visible
}
fn tap(rt: &Rt, app: &mut App, a: Action) {
    render(rt, app);
    let r = rect(app, a);
    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
    press(rt, app, x, y);
    release(rt, app, x, y);
}
fn finish(rt: &Rt, app: &mut App) {
    assert_ne!(app.settings_ui.overlay_closing_at, 0);
    finish_dialog(rt, app, None);
    assert_eq!(app.settings_ui.closing_at, 0);
}
#[test]
fn escape_cancels_only_the_topmost_layer() {
    let (rt, mut app) = session(1024, 764);
    let theme = app.theme.accent.rgb();
    tap(&rt, &mut app, Action::Set(SetHit::Tab(Tab::Appearance)));
    tap(&rt, &mut app, Action::Set(SetHit::ThemeAccent));
    tap(&rt, &mut app, Action::Pick(PickerHit::Edit(Target::Hex)));
    for ch in "e5484d".chars() {
        crate::text_input_key(&rt, &mut app, Key::Character(ch));
    }
    assert!(crate::text_input_key(&rt, &mut app, Key::Escape));
    assert!(app.settings_ui.editor.is_none() && app.settings_ui.picker.is_some());
    tap(&rt, &mut app, Action::Pick(PickerHit::Preset(1)));
    assert_eq!(app.settings_ui.picker.as_ref().unwrap().rgb(), settings_panel::PRESETS[1].rgb());
    key(&rt, &mut app, Key::Escape);
    finish(&rt, &mut app);
    assert!(app.settings_ui.picker.is_none());
    assert_eq!(app.theme.accent.rgb(), theme);
    tap(&rt, &mut app, Action::ToggleMenu(Choice::Theme));
    key(&rt, &mut app, Key::Escape);
    assert!(app.settings_ui.fluent.menu.is_none());
    key(&rt, &mut app, Key::Find);
    key(&rt, &mut app, Key::Escape);
    assert!(!app.settings_ui.fluent.searching);
    key(&rt, &mut app, Key::Escape);
    assert_eq!(app.settings_ui.closing_at, 0);
    assert!(app.settings_open);
}

#[test]
fn keyboard_search_honours_navigation_warnings_and_localization() {
    let (rt, mut app) = session(640, 480);
    for (q, dialog, tab) in [
        ("手掌识别阈值", Dialog::Developer, Tab::Developer),
        ("register the add-in", Dialog::Addins, Tab::Addins),
    ] {
        key(&rt, &mut app, Key::Find);
        for c in q.chars() {
            key(&rt, &mut app, Key::Character(c));
        }
        assert_eq!(win::copy::matches(&app)[0].tab(), tab);
        key(&rt, &mut app, Key::Enter);
        assert_eq!(app.settings_ui.dialog, Some(dialog));
        assert_eq!(app.settings_ui.tab, Tab::Home);
        tap(&rt, &mut app, Action::Accept);
        finish(&rt, &mut app);
        assert_eq!(app.settings_ui.tab, tab);
        assert_eq!(app.settings_ui.fluent.scrolling_to.get().unwrap().tab(), tab);
        key(&rt, &mut app, Key::Back);
        assert_eq!(app.settings_ui.tab, Tab::Home);
    }
    assert!(app.settings_ui.fluent.addins_unlocked);
    assert!(!app.settings_ui.addins_unlocked);
    activate(&rt, &mut app, Action::Drawer);
    app.settings_ui.fluent.drawer_at = 0;
    assert!(app.settings_ui.fluent.drawer);
    tap(&rt, &mut app, Action::Set(SetHit::Tab(Tab::General)));
    assert!(!app.settings_ui.fluent.drawer);
    assert_eq!(app.settings_ui.tab, Tab::General);
    activate(&rt, &mut app, Action::Choose(Choice::Language, 1));
    assert!(app.settings_ui.english());
    app.settings_ui.modern = false;
    assert!(!app.settings_ui.english());
}

#[test]
fn toolbar_fade_is_exclusive_across_home_appearance_and_experiments() {
    use crate::app::ToolbarFade::{Off, Smart, Timed};
    let (rt, mut app) = session(1120, 980);
    assert_eq!(app.toolbar_fade, Off);
    for (tab, hit, expected) in [
        (Tab::Home, SetHit::FadeToolbarDuringShow, Timed),
        (Tab::Experimental, SetHit::SmartToolbarFade, Smart),
        (Tab::Appearance, SetHit::FadeToolbarDuringShow, Timed),
        (Tab::Home, SetHit::FadeToolbarDuringShow, Off),
        (Tab::Experimental, SetHit::SmartToolbarFade, Smart),
        (Tab::Experimental, SetHit::SmartToolbarFade, Off),
    ] {
        if app.settings_ui.tab != tab {
            tap(&rt, &mut app, Action::Set(SetHit::Tab(tab)));
        }
        tap(&rt, &mut app, Action::Set(hit));
        assert_eq!(app.toolbar_fade, expected, "{tab:?} {hit:?}");
    }
}

#[test]
fn toolbar_previews_follow_the_pressed_slider_until_release_or_cancel() {
    let (rt, mut app) = session(1120, 980);
    let strips = [false, true].map(|right| ui::sidebar_preview_strip(&app, right));
    let edges_dirty = || strips.iter().all(|strip| rt.dirty.borrow().contains(strip));
    for (tab, id) in [
        (Tab::Home, SliderId::Scale),
        (Tab::Appearance, SliderId::Alpha),
        (Tab::Appearance, SliderId::Scale),
    ] {
        app.settings_ui.tab = tab;
        render(&rt, &mut app);
        let r = rect(&app, Action::Slide(id));
        let y = r.y + r.h / 2;
        assert!(!app.previewing_sidebars());
        rt.begin_batch();
        press(&rt, &mut app, r.x + r.w - 1, y);
        assert!(app.previewing_sidebars() && edges_dirty());
        assert!(win::desktop_preview(&app).is_none());
        rt.begin_batch();
        motion(&rt, &mut app, r.x - 20, y + 80);
        assert!(app.previewing_sidebars() && edges_dirty());
        if id == SliderId::Alpha {
            assert_eq!(app.sidebar_alpha, 31);
        } else {
            assert_eq!(app.sb_scale, 0.5);
        }
        rt.begin_batch();
        if tab == Tab::Home {
            cancel_gesture(&rt, &mut app);
        } else {
            release(&rt, &mut app, r.x, y);
        }
        assert!(!app.previewing_sidebars() && edges_dirty());
    }
    let position = rect(&app, Action::Slide(SliderId::Position));
    rt.begin_batch();
    press(&rt, &mut app, position.x, position.y);
    assert!(!app.previewing_sidebars() && !edges_dirty());
    release(&rt, &mut app, position.x, position.y);
}

#[test]
fn preview_cache_pages_share_input_limits_and_reset_across_home_and_general() {
    let (rt, mut app) = session(1120, 1080);
    let id = SliderId::PreviewPages;
    assert_eq!(app.preview_cache_pages, 5);
    tap(&rt, &mut app, Action::Set(SetHit::EditSlider(id)));
    for ch in "10".chars() {
        crate::text_input_key(&rt, &mut app, Key::Character(ch));
    }
    crate::text_input_key(&rt, &mut app, Key::Enter);
    assert_eq!(app.preview_cache_pages, 10);
    step(&mut app, id, 1);
    assert_eq!(app.preview_cache_pages, 10);
    tap(&rt, &mut app, Action::Set(SetHit::Tab(Tab::General)));
    tap(&rt, &mut app, Action::Step(id, -1));
    assert_eq!(app.preview_cache_pages, 9);
    tap(&rt, &mut app, Action::Set(SetHit::ResetSlider(id)));
    assert_eq!(app.preview_cache_pages, 5);
}

#[test]
fn typing_slider_and_stepper_use_the_same_units() {
    let (rt, mut app) = session(1024, 764);
    app.settings_ui.tab = Tab::Appearance;
    tap(&rt, &mut app, Action::Set(SetHit::EditSlider(SliderId::Scale)));
    for ch in "142".chars() {
        crate::text_input_key(&rt, &mut app, Key::Character(ch));
    }
    crate::text_input_key(&rt, &mut app, Key::Enter);
    assert!(!app.settings_ui.editor.as_ref().unwrap().error.is_empty());
    crate::text_input_key(&rt, &mut app, Key::SelectAll);
    for ch in "108".chars() {
        crate::text_input_key(&rt, &mut app, Key::Character(ch));
    }
    crate::text_input_key(&rt, &mut app, Key::Enter);
    assert_eq!(app.sb_scale, 1.08);
    tap(&rt, &mut app, Action::Step(SliderId::Scale, 1));
    assert_eq!(app.sb_scale, 1.09);
    let r = rect(&app, Action::Slide(SliderId::Alpha));
    let y = r.y + r.h / 2;
    press(&rt, &mut app, r.x, y);
    assert_eq!(app.sidebar_alpha, 31);
    motion(&rt, &mut app, r.x + r.w, y);
    release(&rt, &mut app, r.x + r.w, y);
    assert_eq!(app.sidebar_alpha, 255);
    step(&mut app, SliderId::EraseScale, -1);
    assert!((8..=25).contains(&app.large_erase_scale10));
}

#[test]
fn vertical_drag_scrolls_and_does_not_toggle_a_row() {
    let (rt, mut app) = session(600, 420);
    app.settings_ui.tab = Tab::Experimental;
    render(&rt, &mut app);
    let r = rect(&app, Action::Set(SetHit::SettingsWindow));
    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
    press(&rt, &mut app, x, y);
    motion(&rt, &mut app, x, y - 25);
    release(&rt, &mut app, x, y - 25);
    assert!(app.settings_ui.preferences.enabled);
    assert_eq!(app.settings_ui.fluent.offset(Zone::Main), 25);
    scroll(&rt, &mut app, x, y, 0.5);
    assert!(app.settings_ui.fluent.target(Zone::Main) > 25);
    assert_eq!(app.settings_page, 0);
}

#[test]
fn clearing_log_confirmation_returns_to_the_same_scroll_position() {
    let (rt, mut app) = session(800, 580);
    app.settings_ui.tab = Tab::About;
    crate::show_inspector(&mut app, Inspector::Logs, "Test message\n".repeat(125));
    app.settings_ui.fluent.scroll_to(Zone::List, 327, false);
    tap(&rt, &mut app, Action::Set(SetHit::ClearLog));
    assert_eq!(app.settings_ui.dialog, Some(Dialog::ClearLogs));
    assert!(app.settings_ui.fluent.replacing);
    key(&rt, &mut app, Key::Escape);
    finish(&rt, &mut app);
    assert!(app.show_diag);
    assert_eq!(app.settings_ui.fluent.offset(Zone::List), 327);
    assert_eq!(app.diag_text.lines().count(), 125);
    key(&rt, &mut app, Key::Escape);
    finish(&rt, &mut app);
    assert!(!app.show_diag && app.settings_open);
}

#[test]
fn desktop_drag_on_a_wide_touchscreen_does_not_draw_or_navigate() {
    use crate::{handle_touch, TouchKind};
    let (rt, mut app) = session(2258, 1300);
    let mut ip = Ip::default();
    app.mode = 1;
    let page = app.current_slide;
    app.set_sidebar_startup_position(20);
    let anchor = app.sb_y;
    enter_desktop(&rt, &mut app);
    let d = win::desktop_preview(&app).unwrap();
    let x = d.rails[1].x + 12;
    let y = d.rails[1].y + 15;
    assert!(x > 1024);
    assert!(crate::over_ui(&app, x, y));
    handle_touch(&rt, &mut app, &mut ip, None, 42, x, y, TouchKind::Begin, 10.0);
    handle_touch(&rt, &mut app, &mut ip, None, 42, x, y + 310, TouchKind::Update, 10.0);
    handle_touch(&rt, &mut app, &mut ip, None, 42, x, y + 310, TouchKind::End, 0.0);
    assert!(app.settings_ui.fluent.position.unwrap() > 20);
    assert!(!app.is_drawing && !app.page_has_ink);
    assert_eq!(app.current_slide, page);
    assert_eq!(app.sb_y, anchor);
    crate::open_settings(&rt, &mut app);
    assert!(app.settings_ui.fluent.position.is_none());
    assert_eq!(app.sidebar_startup_position, 20);
}
