use super::*;

/// The two native settings surfaces receive evdev key codes (X11 offset 8).
/// Map navigation only in this window, leaving canvas shortcuts alone.
#[cfg(unix)]
pub(crate) fn navigation_key(code: u32, mods: u32) -> Option<Key> {
    Some(match code {
        15 => Key::Tab(mods & 1 != 0),
        103 => Key::Up,
        108 => Key::Down,
        104 => Key::PageUp,
        109 => Key::PageDown,
        33 if mods & 4 != 0 => Key::Find,
        105 if mods & 8 != 0 => Key::Back,
        _ => return None,
    })
}

fn search(rt: &Rt, app: &mut App, key: Key) {
    let u = &mut app.settings_ui.fluent;
    if matches!(key, Key::Up | Key::Down | Key::Enter | Key::Tab(_)) {
        let results = win::copy::matches(app);
        if results.is_empty() {
            return;
        }
        let last = results.len() - 1;
        let u = &mut app.settings_ui.fluent;
        let i = u.match_index.min(last);
        match key {
            Key::Up | Key::Tab(true) => u.match_index = i.checked_sub(1).unwrap_or(last),
            Key::Down | Key::Tab(false) => u.match_index = (i + 1) % results.len(),
            _ => activate(rt, app, Action::Result(results[i])),
        }
        return;
    }
    if u.select_query && matches!(key, Key::Character(_) | Key::Backspace | Key::Delete | Key::Paste) {
        u.query.clear();
        u.select_query = false;
    }
    match key {
        Key::SelectAll => u.select_query = true,
        Key::Backspace => {
            u.query.pop();
        }
        Key::Character(ch) if !ch.is_control() && u.query.chars().count() < 96 => u.query.push(ch),
        Key::Paste => {
            if let Some(text) = crate::clipboard::get_text() {
                let space = 96usize.saturating_sub(u.query.chars().count());
                u.query.extend(text.chars().filter(|ch| !ch.is_control()).take(space))
            }
        }
        _ => u.select_query = false,
    }
    u.match_index = 0;
}

fn cycle(app: &mut App, reverse: bool) {
    let u = &mut app.settings_ui.fluent;
    let map = u.map.borrow();
    let list = map.hits.iter().filter(|h| h.action.focusable()).collect::<Vec<_>>();
    if list.is_empty() {
        return;
    }
    let next = match list.iter().position(|h| Some(h.action) == u.focused) {
        Some(i) if reverse => (i + list.len() - 1) % list.len(),
        Some(i) => (i + 1) % list.len(),
        None if reverse => list.len() - 1,
        None => 0,
    };
    let hit = list[next];
    u.focused = Some(hit.action);
    if let Some(a) = hit.zone.and_then(|z| map.area(z)) {
        let top = hit.rect.y - a.viewport.y;
        let delta = if top < 0 { top - 4 } else { (top + hit.rect.h - a.viewport.h + 4).max(0) };
        if delta != 0 {
            u.scroll(a.zone, delta, true);
        }
    }
}

fn scroll_key(app: &App, key: Key) {
    let u = &app.settings_ui.fluent;
    let map = u.map.borrow();
    let zone = if win::modal(app) {
        if map.area(Zone::List).is_some_and(|a| a.max > 0) {
            Zone::List
        } else {
            Zone::Dialog
        }
    } else if u.drawer {
        Zone::Rail
    } else {
        Zone::Main
    };
    if let Some(a) = map.area(zone) {
        let page = (a.viewport.h - 40).max(20);
        let delta = match key {
            Key::Up => -48,
            Key::Down => 48,
            Key::PageUp => -page,
            Key::PageDown => page,
            Key::Home => -a.max,
            Key::End => a.max,
            _ => 0,
        };
        u.scroll(zone, delta, true);
    }
}

pub(crate) fn key(rt: &Rt, app: &mut App, key: Key) -> bool {
    let s = &mut app.settings_ui;
    if s.closing_at != 0 || s.overlay_closing_at != 0 {
        return true;
    }
    let u = &mut s.fluent;
    if u.position.is_some() {
        if key == Key::Escape {
            leave_desktop(rt, app, false);
        }
        return true;
    }
    if app.process_input_active {
        u.process_msg.clear();
        match key {
            Key::Enter => activate(rt, app, Action::Process(ProcessHit::Add)),
            Key::Tab(reverse) => {
                crate::set_process_keyboard(rt, app, false);
                cycle(app, reverse);
            }
            _ => return false, // text editing is shared with the original panel
        }
    } else if matches!(key, Key::Escape | Key::Back) {
        if u.searching || u.menu.is_some() || u.drawer {
            activate(rt, app, Action::Dismiss);
        } else if win::modal(app) {
            activate(rt, app, Action::Cancel);
        } else if key == Key::Back {
            activate(rt, app, Action::Back);
        }
        // Escape never closes the settings window.
    } else if let Some(choice) = u.menu {
        let n = choice.options(s).len();
        let u = &mut app.settings_ui.fluent;
        let i = u.menu_index;
        match key {
            Key::Up | Key::Tab(true) => u.menu_index = (i + n - 1) % n,
            Key::Down | Key::Tab(false) => u.menu_index = (i + 1) % n,
            Key::Enter | Key::Character(' ') => activate(rt, app, Action::Choose(choice, i)),
            _ => {}
        }
    } else if u.searching {
        search(rt, app, key);
    } else if let Key::Tab(reverse) = key {
        cycle(app, reverse);
    } else if let Some(Action::Slide(id)) =
        u.focused.filter(|_| matches!(key, Key::Left | Key::Right | Key::Up | Key::Down))
    {
        step(app, id, if matches!(key, Key::Up | Key::Right) { 1 } else { -1 });
    } else if matches!(key, Key::Enter | Key::Character(' ')) {
        let focused = u.focused.filter(|a| u.map.borrow().find(*a).is_some());
        if let Some(action) = focused {
            activate(rt, app, action);
        } else if key == Key::Enter && win::modal(app) {
            let s = &app.settings_ui;
            let safe = s.picker.is_some() || matches!(s.dialog, Some(Dialog::Addins | Dialog::Developer));
            activate(rt, app, if safe { Action::Accept } else { Action::Cancel });
        }
    } else if key == Key::Find && !win::modal(app) {
        app.settings_ui.fluent.set_drawer(false);
        activate(rt, app, Action::Find);
    } else {
        scroll_key(app, key);
    }
    rt.redraw_preferences(app, false);
    true
}
