//! Events for the experimental settings window. All coordinates here are
//! logical, local to the window except during desktop placement.
use crate::{
    app::{self, now_ms, App, RenderBackend},
    settings_panel::{
        self,
        window::{self as win, Action, Choice, Entry, Hit, Press, Zone},
    },
    settings_state::{ColorDraft, Dialog, DialogHit, Language, PickerHit, Tab},
    ui::{ProcessHit, SetHit, SliderId, R},
    ui_theme::{Accent, Preference},
    value_input::{self, Key, Target},
    Rt, WpsBridge,
};

mod actions;
mod keys;
#[cfg(test)]
mod tests;
use actions::activate;
pub(super) use actions::finish_dialog;
pub(super) use keys::key;
#[cfg(unix)]
pub(super) use keys::navigation_key;

fn desktop_dirty(rt: &Rt, app: &App, rails: bool) {
    // Opacity and size are passive previews: keep the slider's native grab
    // and leave the desktop click-through. Only placement has desktop input.
    if rails {
        rt.redraw_sidebar_previews(app);
    }
    if let Some(d) = win::desktop_preview(app) {
        // Keep the implicit grab on the same input surface while dragging.
        // Some XWayland desktops remap it on every region change.
        if app.settings_ui.fluent.press.is_none() && rails {
            crate::apply_input_shape(rt, app);
        }
        rt.redraw_overlay(app, d.panel);
    } else {
        rt.redraw_preferences(app, false);
    }
}

fn desktop_changed(rt: &Rt, app: &App, preview: bool) {
    #[cfg(unix)]
    if let Some(window) = &app.settings_ui.window {
        window.set_preview(preview);
    }
    #[cfg(windows)]
    let _ = preview;
    crate::apply_input_shape(rt, app);
    rt.redraw_overlay(app, R { x: 0, y: 0, w: app.screen_w, h: app.screen_h });
    if !preview {
        rt.redraw_preferences(app, false);
    }
}

fn enter_desktop(rt: &Rt, app: &mut App) {
    let u = &mut app.settings_ui.fluent;
    u.close_popups();
    u.hover(None);
    u.press = None;
    u.focused = None;
    u.position = Some(app.sidebar_startup_position);
    desktop_changed(rt, app, true);
}

pub(super) fn leave_desktop(rt: &Rt, app: &mut App, apply: bool) {
    let u = &mut app.settings_ui.fluent;
    let Some(position) = u.position.take() else { return };
    u.hover(None);
    u.press = None;
    u.focused = None;
    if apply {
        app.set_sidebar_startup_position(position);
        app::save_settings(app);
    }
    desktop_changed(rt, app, false);
}

fn hit(app: &App, x: i32, y: i32) -> Option<Hit> {
    if let Some(d) = win::desktop_preview(app) {
        d.hit(x, y)
    } else {
        app.settings_ui.fluent.map.borrow().hit(x, y)
    }
}

fn zone_at(app: &App, x: i32, y: i32, dir: i32) -> Option<Zone> {
    let u = &app.settings_ui.fluent;
    if u.position.is_some() {
        return None;
    }
    let map = u.map.borrow();
    // The inner list gets first refusal. Continue scrolling the container
    // when a list has reached the end, including in a short landscape window.
    map.areas
        .iter()
        .find(|a| {
            a.max > 0
                && a.viewport.contains(x, y)
                && (dir <= 0 || u.target(a.zone) < a.max)
                && (dir >= 0 || u.target(a.zone) > 0)
        })
        .map(|a| a.zone)
}

pub(super) fn scroll(rt: &Rt, app: &mut App, x: i32, y: i32, pages: f64) {
    let s = &app.settings_ui;
    if !pages.is_finite()
        || pages == 0.0
        || s.fluent.press.is_some()
        || s.closing_at > 0
        || s.overlay_closing_at > 0
    {
        return;
    }
    let dy = (pages * 65.0).round() as i32;
    let Some(zone) = zone_at(app, x, y, dy) else { return };
    let u = &mut app.settings_ui.fluent;
    u.hover(None);
    u.scroll(zone, dy, true);
    rt.redraw_preferences(app, false);
}

fn number(app: &mut App, id: SliderId, value: f32) {
    let spec = value_input::spec(app, Target::Setting(id));
    let unit = 10f32.powi(spec.digits as i32);
    let display = (value.clamp(spec.min, spec.max) * unit).round() / unit;
    let raw = match id {
        SliderId::Alpha => display * 255.0 / 100.0,
        SliderId::Scale => display / 100.0,
        _ => display,
    };
    crate::apply_slider(app, id, raw);
}

fn step(app: &mut App, id: SliderId, direction: i32) {
    let spec = value_input::spec(app, Target::Setting(id));
    number(app, id, spec.value + direction as f32 / 10f32.powi(spec.digits as i32));
    app::save_settings(app);
}

fn drag(app: &mut App, press: Press, x: i32, y: i32) -> bool {
    let Some(Hit { action, rect: r, .. }) = press.hit else { return false };
    let fraction = |delta: i32, width: i32| (delta as f32 / width.max(1) as f32).clamp(0.0, 1.0);
    match action {
        Action::Slide(id) => {
            let s = value_input::spec(app, Target::Setting(id));
            number(app, id, s.min + (s.max - s.min) * fraction(x - r.x - 9, r.w - 18));
        }
        Action::Position => {
            app.settings_ui.fluent.position = Some((fraction(x - r.x - 9, r.w - 18) * 100.0).round() as u8)
        }
        Action::DragSample(_) => {
            if let Some(d) = win::desktop_preview(app).filter(|d| d.travel > 0) {
                let shift = (y - press.origin.1) as f32 * 100.0 / d.travel as f32;
                app.settings_ui.fluent.position =
                    Some((press.position as f32 + shift).round().clamp(0.0, 100.0) as u8);
            }
        }
        Action::Pick(PickerHit::Field | PickerHit::Hue) => {
            if let Some(c) = &mut app.settings_ui.picker {
                if action == Action::Pick(PickerHit::Field) {
                    c.saturation = fraction(x - r.x, r.w - 1);
                    c.value = 1.0 - fraction(y - r.y, r.h - 1);
                } else {
                    c.hue = fraction(x - r.x - 10, r.w - 20);
                }
            }
        }
        Action::Scroll(zone) | Action::Track(zone) => {
            let u = &app.settings_ui.fluent;
            if let Some(a) = u.map.borrow().area(zone) {
                let travel = (a.viewport.h - a.thumb.h).max(1);
                let (start, dy) = if action == Action::Scroll(zone) {
                    (press.offset, y - press.origin.1)
                } else {
                    (0, y - a.viewport.y - a.thumb.h / 2)
                };
                u.scroll_to(
                    zone,
                    (start + (dy as f32 * a.max as f32 / travel as f32).round() as i32).clamp(0, a.max),
                    false,
                );
            }
        }
        _ => return false,
    }
    true
}

pub(super) fn press(rt: &Rt, app: &mut App, x: i32, y: i32) {
    if app.settings_ui.fluent.press.is_some() {
        return;
    }
    let hit = hit(app, x, y);
    let a = hit.map(|h| h.action);
    if let Some(e) = &app.settings_ui.editor {
        let target = match a {
            Some(Action::Set(SetHit::EditSlider(id))) => Some(Target::Setting(id)),
            Some(Action::Pick(PickerHit::Edit(t))) => Some(t),
            _ => None,
        };
        if Some(e.target) == target {
            return;
        }
        let cancel = matches!(a, Some(Action::Cancel | Action::Close));
        crate::value_input_key(rt, app, if cancel { Key::Escape } else { Key::Enter });
        if app.settings_ui.editor.is_some() {
            return;
        }
    }
    if app.process_input_active && a != Some(Action::Process(ProcessHit::Input)) {
        crate::set_process_keyboard(rt, app, false);
    }
    let zone = match a {
        Some(Action::Scroll(z) | Action::Track(z)) => Some(z),
        _ => zone_at(app, x, y, 0),
    };
    let u = &mut app.settings_ui.fluent;
    if u.searching && u.query.trim().is_empty() && !matches!(a, Some(Action::Find | Action::ClearFind)) {
        u.searching = false;
        u.query.clear();
    }
    u.focused = None;
    u.hover(a);
    u.tip_at = 0;
    let press = Press {
        hit,
        origin: (x, y),
        offset: zone.map_or(0, |z| u.offset(z)),
        zone,
        moved: false,
        position: u.position.unwrap_or(0),
    };
    if let Some(z) = zone {
        u.scroll_to(z, press.offset, false);
    }
    u.press = Some(press);
    drag(app, press, x, y);
    let moved = app.settings_ui.fluent.position.is_some_and(|value| value != press.position);
    desktop_dirty(rt, app, moved || press.previews_sidebars());
}

pub(super) fn motion(rt: &Rt, app: &mut App, x: i32, y: i32) {
    let a = hit(app, x, y).map(|h| h.action);
    let toolbar = (app.sidebar_alpha, app.sb_scale);
    let u = &mut app.settings_ui.fluent;
    let position = u.position;
    if let Some(mut p) = u.press {
        if x == -1 && y == -1 && position.is_none() {
            u.hover(None);
            rt.redraw_preferences(app, false);
            return;
        }
        if !drag(app, p, x, y) {
            let dy = p.origin.1 - y;
            if !p.moved && dy.abs() > 5 {
                if let Some(z) = zone_at(app, p.origin.0, p.origin.1, dy) {
                    p.zone = Some(z);
                    p.offset = app.settings_ui.fluent.offset(z);
                    p.moved = true;
                }
            }
            let u = &mut app.settings_ui.fluent;
            u.press = Some(p);
            if p.moved {
                if let Some(z) = p.zone {
                    if let Some(area) = u.map.borrow().area(z) {
                        u.scroll_to(z, (p.offset + dy).clamp(0, area.max), false);
                    }
                }
                u.hover(None);
            } else {
                u.hover(a);
            }
        }
    } else {
        if u.hover == a {
            return;
        }
        u.hover(a);
    }
    let rails = toolbar != (app.sidebar_alpha, app.sb_scale) || position != app.settings_ui.fluent.position;
    desktop_dirty(rt, app, rails);
}

pub(super) fn release(rt: &Rt, app: &mut App, x: i32, y: i32) {
    let Some(p) = app.settings_ui.fluent.press.take() else { return };
    let before = app.settings_ui.fluent.position;
    let action = p.hit.map(|h| h.action);
    if drag(app, p, x, y) {
        if matches!(action, Some(Action::Slide(_))) {
            app::save_settings(app);
        }
    } else if let Some(a) = action.filter(|a| !p.moved && hit(app, x, y).is_some_and(|h| h.action == *a)) {
        activate(rt, app, a);
    }
    let after = app.settings_ui.fluent.position;
    if before.is_some() == after.is_some() {
        let moved = before != after;
        if !moved && matches!(action, Some(Action::Position | Action::DragSample(_))) {
            crate::apply_input_shape(rt, app);
        }
        desktop_dirty(rt, app, moved || p.previews_sidebars());
    }
}

pub(super) fn cancel_gesture(rt: &Rt, app: &mut App) {
    let u = &mut app.settings_ui.fluent;
    u.hover(None);
    let Some(press) = u.press.take() else { return };
    if let Some(Action::Slide(id)) = press.hit.map(|h| h.action) {
        // A cancelled capture has no final slider event to realign a folded rail.
        if id == SliderId::Scale && app.collapsed {
            app.align_sidebar();
        }
        app::save_settings(app);
        if press.previews_sidebars() {
            rt.redraw_sidebar_previews(app);
        }
    }
}
