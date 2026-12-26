use super::*;

fn window(w: i32, h: i32) -> App {
    let mut app = App::new(Pixmap::new(w as u32, h as u32).unwrap(), w, h);
    app.settings_open = true;
    app.settings_ui.modern = true;
    app.settings_ui.preferences.enabled = true;
    app.settings_ui.start_page();
    app.render_backends.set(3);
    app
}

fn draw_window(app: &App, fonts: &Fonts, pixels: &mut Pixmap) {
    ui::draw_settings_window(app, fonts, None, pixels, 1.0);
    let map = app.settings_ui.fluent.map.borrow();
    let bounds = Frame::new(app).bounds;
    for hit in &map.hits {
        let r = hit.visible;
        assert!(r.x >= 0 && r.y >= 0 && right(r) <= right(bounds) && bottom(r) <= bottom(bounds), "{hit:?}");
        assert!(!matches!(
            hit.action,
            Action::Set(SetHit::Done | SetHit::InspectorPage(_) | SetHit::SettingsPage(_))
                | Action::Process(ProcessHit::Done | ProcessHit::ScrollUp | ProcessHit::ScrollDown)
        ));
        if matches!(hit.action, Action::Track(_) | Action::Dismiss | Action::Drawer) {
            continue;
        }
        let (x, y) = (r.x + r.w / 2, middle(r));
        if let Some(top) = map.hit(x, y) {
            assert_eq!(
                top.action,
                hit.action,
                "{:?} {:?} {hit:?} behind {top:?}",
                app.settings_ui.tab,
                (bounds.w, bounds.h)
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn settings_corners_follow_the_scaled_frame_and_restore_after_maximize() {
    let mut app = window(360, 340);
    let fonts = Fonts::load();
    for scale in [1.0, 1.25, 2.0] {
        let w = (360.0 * scale) as u32;
        let h = (340.0 * scale) as u32;
        let mut pm = Pixmap::new(w, h).unwrap();
        for maximized in [false, true, false] {
            app.settings_ui.fluent.maximized = maximized;
            ui::draw_settings_window(&app, &fonts, None, &mut pm, scale);
            for x in [0, w - 1] {
                for y in [0, h - 1] {
                    assert_eq!(pm.pixel(x, y).unwrap().alpha(), if maximized { 255 } else { 0 });
                }
            }
            assert_eq!(pm.pixel(w / 2, 0).unwrap().alpha(), 255);
            assert_eq!(pm.pixel(w - 1, h / 2).unwrap().alpha(), 255);
        }
        let mut bands = Vec::new();
        corners::bands(w as i32, h as i32, scale, |b| bands.push(b));
        let mut antialiased = false;
        for y in 0..=(corners::RADIUS * scale) as i32 {
            for x in 0..=(corners::RADIUS * scale) as i32 {
                let alpha = pm.pixel(x as u32, y as u32).unwrap().alpha();
                antialiased |= (1..255).contains(&alpha);
                if alpha == 0 || alpha == 255 {
                    assert_eq!(bands.iter().any(|b| b.contains(x, y)), alpha == 255);
                }
            }
        }
        assert!(antialiased);
    }
}

#[test]
fn settings_ripple_starts_at_the_physical_frame_even_over_a_dialog() {
    let fonts = Fonts::load();
    for (scale, w, h, maximized) in [(1.0, 360, 340, false), (1.25, 451, 425, false), (2.0, 720, 680, true)] {
        let mut app = window(360, 340);
        app.settings_ui.fluent.maximized = maximized;
        app.settings_open = false;
        app.process_block_open = true;
        let mut pm = Pixmap::new(w, h).unwrap();
        ui::draw_settings_window(&app, &fonts, None, &mut pm, scale);
        let base = pm.clone();
        app.settings_ui.ripple.start(0);
        for elapsed in [0, 120, 300, 380] {
            app.settings_ui.ripple.advance(elapsed);
            ui::draw_settings_window(&app, &fonts, None, &mut pm, scale);
            for inset in [0, 16, 34] {
                let d = (inset as f32 * scale) as u32;
                let visible = inset == 0;
                for (x, y) in [(d, h / 2), (w - 1 - d, h / 2), (w / 2, d), (w / 2, h - 1 - d)] {
                    assert_eq!(pm.pixel(x, y) != base.pixel(x, y), visible,
                        "unexpected ripple at {x},{y} after {elapsed} ms, scale {scale}");
                }
            }
            if maximized {
                assert!(ui::ripple::settings_window_halo(&app, w, h, scale).is_none());
                // At the screen boundary the crests travel out of the last
                // ten logical pixels. Nothing should sweep across the title.
                if elapsed <= 120 {
                    let strength = |inset: f32| {
                        let x = (inset * scale) as u32;
                        let p = pm.pixel(x, h / 2).unwrap();
                        let b = base.pixel(x, h / 2).unwrap();
                        u32::from(p.red().abs_diff(b.red())) + u32::from(p.green().abs_diff(b.green()))
                            + u32::from(p.blue().abs_diff(b.blue()))
                    };
                    // Compare the two crests' positions, ignoring the soft glow.
                    if elapsed == 0 {
                        assert!(strength(10.0) > strength(6.0));
                    } else {
                        assert!(strength(6.0) > strength(10.0));
                    }
                }
            } else {
                let (halo, pad) = ui::ripple::settings_window_halo(&app, w, h, scale).unwrap();
                let pad = pad as u32;
                let (cx, cy) = (pad + w / 2, pad + h / 2);
                assert_eq!(halo.pixel(cx, cy).unwrap().alpha(), 0);
                let profile = |d| [(pad - 1 - d, cy), (pad + w + d, cy),
                    (cx, pad - 1 - d), (cx, pad + h + d)]
                    .map(|(x,y)| halo.pixel(x, y).unwrap().alpha());
                let outermost = (0..pad).rev().find(|&d| profile(d).iter().all(|&a| a > 10)).unwrap();
                let expected = match elapsed { 0 => 0.0, 120 => 12.8, 300 => 28.0, _ => 33.2 };
                assert!((outermost as f32 / scale - expected).abs() <= 5.0);
                assert_eq!(profile(pad - 1), [0; 4]);
            }
            assert_eq!(pm.pixel(0, 0).unwrap().alpha(), base.pixel(0, 0).unwrap().alpha());
        }
        assert!(app.settings_ui.ripple.advance(800));
        assert!(ui::ripple::settings_window_halo(&app, w, h, scale).is_none());
        ui::draw_settings_window(&app, &fonts, None, &mut pm, scale);
        assert_eq!(pm.data(), base.data());
    }
}

#[test]
fn home_shows_the_full_startup_art_in_the_appearance_shortcut() {
    let app = window(360, 340);
    let mut pixels = Pixmap::new(720, 680).unwrap();
    ui::draw_settings_window(&app, &Fonts::load(), None, &mut pixels, 2.0);
    let map = app.settings_ui.fluent.map.borrow();
    let link = map.find(Action::Navigate(Entry::Theme)).unwrap();
    let image = inset(link.visible, 3);
    let art = crate::splash_paint::artwork();
    assert_eq!(image.w as u32 * art.height(), image.h as u32 * art.width());
    let size = tiny_skia::IntSize::from_wh(2 * image.w as u32, 2 * image.h as u32).unwrap();
    let expected = crate::page_cache::reduced_ink(&art, size).unwrap();
    // Ignore the translucent corners where the thumbnail blends into its frame.
    for y in 0..size.height() {
        for x in 0..size.width() {
            let ink = expected.pixel(x, y).unwrap();
            if ink.alpha() == 255 {
                assert_eq!(pixels.pixel(2 * image.x as u32 + x, 2 * image.y as u32 + y), Some(ink));
            }
        }
    }
}

#[test]
fn toolbar_fade_search_keeps_the_old_names_without_an_extra_switch() {
    let mut app = window(1024, 764);
    for (query, entry) in [
        ("定时淡化工具栏", Entry::Fade),
        ("放映时淡化工具栏", Entry::Fade),
        ("Timed toolbar fading", Entry::Fade),
        ("智能淡化工具栏", Entry::SmartFade),
        ("工具栏分层透明", Entry::SmartFade),
        ("Layered transparency", Entry::SmartFade),
    ] {
        app.settings_ui.fluent.query = query.into();
        assert_eq!(copy::matches(&app), [entry], "{query}");
    }
}

#[test]
fn every_page_scrolls_without_a_pager_or_done_button() {
    let fonts = Fonts::load();
    for (w, h, language) in
        [(1024, 764, Language::Chinese), (360, 340, Language::English), (736, 540, Language::Chinese)]
    {
        let mut app = window(w, h);
        app.settings_ui.preferences.language = language;
        app.pen_tap.enabled = true;
        let mut pixels = Pixmap::new(w as u32, h as u32).unwrap();
        for tab in Tab::WINDOW {
            app.settings_ui.tab = tab;
            let u = &app.settings_ui.fluent;
            u.scroll_to(Zone::Main, 0, false);
            let mut seen = vec![];
            loop {
                draw_window(&app, &fonts, &mut pixels);
                let map = u.map.borrow();
                let area = map.area(Zone::Main).unwrap();
                assert_eq!(bottom(area.viewport), h, "unexpected footer at {w}x{h}, {tab:?}");
                seen.extend(map.hits.iter().map(|h| h.action));
                let current = u.offset(Zone::Main);
                if current >= area.max {
                    break;
                }
                let next = (current + (area.viewport.h - 60).max(30)).min(area.max);
                u.scroll_to(Zone::Main, next, false);
            }
            let check = |a: Action| assert!(seen.contains(&a), "{a:?} missing at {w}x{h}, {tab:?}");
            for &entry in copy::entries(tab) {
                if !entry.available(&app) {
                    continue;
                }
                if let Some(id) = entry.slider() {
                    check(Action::Slide(id));
                    check(Action::Set(SetHit::ResetSlider(id)));
                    check(Action::Set(SetHit::EditSlider(id)));
                }
                if let Some((hit, _)) = entry.toggle(&app) {
                    check(Action::Set(hit));
                }
            }
            match tab {
                Tab::Appearance => {
                    check(Action::Preview);
                    check(Action::ToggleMenu(Choice::Theme));
                    check(Action::Set(SetHit::ThemeAccent));
                }
                Tab::General => {
                    check(Action::ToggleMenu(Choice::Backend));
                    check(Action::ToggleMenu(Choice::Language));
                    check(Action::Set(SetHit::ProcessBlock));
                }
                Tab::About => {
                    for h in [SetHit::License, SetHit::Repository, SetHit::Logs, SetHit::SysInfo] {
                        check(Action::Set(h));
                    }
                }
                Tab::Addins => {
                    for h in [SetHit::WpsRegister, SetHit::WpsRemove] {
                        check(Action::Set(h));
                    }
                }
                _ => {}
            }
        }
    }
}

#[test]
fn dialogs_isolate_controls_and_keep_the_footer_visible() {
    use crate::settings_state::Dialog;
    let fonts = Fonts::load();
    for (w, h) in [(360, 340), (1024, 764)] {
        let mut app = window(w, h);
        app.settings_ui.preferences.language = Language::English;
        let mut pm = Pixmap::new(w as u32, h as u32).unwrap();
        for dialog in [Dialog::Developer, Dialog::Addins, Dialog::Register, Dialog::Remove, Dialog::ClearLogs]
        {
            app.settings_ui.dialog = Some(dialog);
            draw_window(&app, &fonts, &mut pm);
            let map = app.settings_ui.fluent.map.borrow();
            assert!(
                map.modal.is_some()
                    && map.find(Action::Cancel).is_some()
                    && map.find(Action::Accept).is_some()
            );
            assert!(map.find(Action::Find).is_none());
        }
        app.settings_ui.dialog = None;
        app.settings_ui.picker = Some(state::ColorDraft::new(0x221199));
        app.settings_ui.recent = vec![0x123456, 0x111111, 0x55ffcc];
        draw_window(&app, &fonts, &mut pm);
        let u = &app.settings_ui.fluent;
        assert!(u.map.borrow().find(Action::Pick(PickerHit::Field)).is_some());
        let end = u.map.borrow().area(Zone::Dialog).unwrap().max;
        u.scroll_to(Zone::Dialog, end, false);
        draw_window(&app, &fonts, &mut pm);
        assert!(u.map.borrow().find(Action::Pick(PickerHit::Recent(0))).is_some());
        assert!(u.map.borrow().find(Action::Accept).is_some());
        app.settings_ui.picker = None;
        app.show_diag = true;
        app.settings_ui.inspector = Inspector::Logs;
        app.diag_text = "Long log line\n".repeat(400);
        u.scroll_to(Zone::Dialog, 0, false);
        draw_window(&app, &fonts, &mut pm);
        assert!(u.map.borrow().area(Zone::List).unwrap().max > 100);
        assert!(u.map.borrow().find(Action::Set(SetHit::ClearLog)).is_some());
        app.show_diag = false;
        app.settings_open = false;
        app.process_block_open = true;
        app.settings_ui.process_view = ProcessView::Rules;
        app.process_rules = (0..64).map(|i| format!("process-{i}")).collect();
        app.settings_ui.opened_at = now_ms();
        draw_window(&app, &fonts, &mut pm);
        let end = u.map.borrow().area(Zone::Dialog).unwrap().max;
        u.scroll_to(Zone::Dialog, end, false);
        draw_window(&app, &fonts, &mut pm);
        let end = u.map.borrow().area(Zone::List).unwrap().max;
        u.scroll_to(Zone::List, end, false);
        draw_window(&app, &fonts, &mut pm);
        assert!(u.map.borrow().find(Action::Process(ProcessHit::Rule(63))).is_some());
        assert!(u.map.borrow().find(Action::Cancel).is_some());
    }
}

#[test]
fn english_wrapping_keeps_words_and_readable_units() {
    let mut app = window(1000, 686);
    app.settings_ui.preferences.language = Language::English;
    let fonts = Fonts::load();
    let sentence = "Move farther to keep the stroke.";
    let lines = wrap(&fonts, sentence, 14.0, 104);
    assert_eq!(lines.join(" "), sentence);
    assert!(lines.iter().all(|line| fonts.text_width(line, 14.0) <= 104.0));
    assert_eq!(value_input::spec(&app, Target::Setting(SliderId::AutoExpand)).unit, "min");
    assert_eq!(value_input::spec(&app, Target::Page).unit, "页");
    let mut editor = value_input::Editor::new(&app, Target::Setting(SliderId::Scale));
    editor.insert("999");
    app.settings_ui.editor = Some(editor);
    assert!(value_input::parse(&app).unwrap_err().starts_with("Enter"));
}
