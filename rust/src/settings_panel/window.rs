//! Experimental settings window. Only this view uses the scrollable layout.
//! Keep a clipped hit map of the frame actually presented to the user: a
//! long label, a partial row or a translated drawer affects input and ink alike.
use super::*;
use state::{Inspector, Language, ProcessView};
use std::cell::{Cell, RefCell};
use ui::{ProcessHit, SettingsLayout};

#[path = "window/copy.rs"]
pub(crate) mod copy;
#[path = "window/corners.rs"]
pub(crate) mod corners;
#[path = "window/details.rs"]
pub(super) mod details;
#[path = "window/glyphs.rs"]
mod glyphs;
#[path = "window/home.rs"]
mod home;
#[path = "window/lists.rs"]
mod lists;
#[path = "window/paint.rs"]
mod paint;
#[path = "window/picker.rs"]
mod picker;
#[path = "window/preview.rs"]
pub(crate) mod preview;
#[path = "window/rows.rs"]
mod rows;
#[path = "window/shell.rs"]
mod shell;
#[cfg(test)]
#[path = "window/tests.rs"]
mod tests;
#[path = "window/widgets.rs"]
mod widgets;
pub(crate) use copy::Entry;
pub(super) use paint::draw;
use paint::View;

/// Keep English words intact. Retain character wrapping for CJK and for
/// long unbroken strings such as file paths and log entries.
pub(super) fn wrap(fonts: &Fonts, value: &str, px: f32, width: i32) -> Vec<String> {
    let limit = width.max(1) as f32;
    let mut lines = Vec::new();
    for paragraph in value.lines() {
        let mut line = String::new();
        let mut used = 0.0;
        // Fonts measures by adding glyph advances. Measure each run once so
        // long log messages and Chinese descriptions stay cheap during motion.
        for word in paragraph.split_inclusive(' ') {
            let word_width = fonts.text_width(word.trim_end(), px);
            let latin = word.is_ascii() && word_width <= limit;
            if latin && !line.is_empty() && used + word_width > limit {
                lines.push(line.trim_end().to_owned());
                line.clear();
                used = 0.0;
            }
            if latin {
                line.push_str(word);
                used += word_width + if word.ends_with(' ') { fonts.text_width(" ", px) } else { 0.0 };
                continue;
            }
            for ch in word.chars() {
                let advance = fonts.text_width(ch.encode_utf8(&mut [0; 4]), px);
                if !line.is_empty() && used + advance > limit {
                    lines.push(line.trim_end().to_owned());
                    line.clear();
                    used = 0.0;
                }
                if line.is_empty() && ch == ' ' {
                    continue;
                }
                line.push(ch);
                used += advance;
            }
        }
        lines.push(line.trim_end().to_owned());
    }
    lines
}

pub(crate) const NAV: i64 = 600;
pub(crate) const ENTER: i64 = 250;
pub(crate) const FADE: i64 = 167;
pub(crate) const EXIT: i64 = 83;
pub(crate) fn elapsed(start: i64, duration: i64) -> f32 {
    if start == 0 {
        1.0
    } else {
        ((now_ms() - start) as f32 / duration as f32).clamp(0.0, 1.0)
    }
}
/// Evaluate a WinUI timing curve by inverting its horizontal component.
fn curve(t: f32, a: f32, b: f32, d: f32, e: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    let at = |u: f32, x: f32, y: f32| u * (3.0 * (1.0 - u) * ((1.0 - u) * x + u * y) + u * u);
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..13 {
        let u = (lo + hi) / 2.0;
        if at(u, a, d) < t {
            lo = u
        } else {
            hi = u
        }
    }
    at((lo + hi) / 2.0, b, e)
}
fn entrance(t: f32) -> f32 {
    curve(t, 0.0, 0.0, 0.0, 1.0)
}
fn exit(t: f32) -> f32 {
    curve(t, 1.0, 0.0, 1.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zone {
    Main,
    Rail,
    Dialog,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Theme,
    Backend,
    Language,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    Set(SetHit),
    Navigate(Entry),
    ToggleMenu(Choice),
    Choose(Choice, usize),
    Back,
    Drawer,
    Minimize,
    Maximize,
    Close,
    Find,
    ClearFind,
    Result(Entry),
    Slide(SliderId),
    Step(SliderId, i32),
    Preview,
    Position,
    DragSample(bool),
    Process(ProcessHit),
    Pick(PickerHit),
    Accept,
    Cancel,
    Scroll(Zone),
    Track(Zone),
    Dismiss,
}

impl Action {
    pub(crate) fn control(self, app: &App) -> Option<ui::Control> {
        use ui::Control as C;
        Some(match self {
            Self::Set(h) => C::Setting(h),
            Self::Slide(id) => C::Slider(id),
            Self::Process(p) => C::Process(p),
            Self::Pick(p) => C::Picker(p),
            Self::Accept | Self::Cancel if app.settings_ui.dialog.is_some() => {
                C::Dialog(if self == Self::Accept { DialogHit::Continue } else { DialogHit::Cancel })
            }
            Self::Accept | Self::Cancel if app.settings_ui.picker.is_some() => {
                C::Picker(if self == Self::Accept { PickerHit::Apply } else { PickerHit::Cancel })
            }
            _ => return None,
        })
    }
    pub(crate) fn focusable(self) -> bool {
        !matches!(self, Self::Scroll(_) | Self::Track(_) | Self::Dismiss | Self::DragSample(_))
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub action: Action,
    /// Logical bounds before clipping (needed to invert a slider or picker).
    pub rect: R,
    pub visible: R,
    pub zone: Option<Zone>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScrollArea {
    pub zone: Zone,
    pub viewport: R,
    pub max: i32,
    pub thumb: R,
}
#[derive(Default)]
pub(crate) struct Regions {
    pub hits: Vec<Hit>,
    pub areas: Vec<ScrollArea>,
    pub sliders: Vec<SliderDef>,
    pub modal: Option<R>,
    pub anchors: Vec<(Entry, R)>,
}
impl Regions {
    pub(crate) fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        self.hits.iter().rev().copied().find(|h| h.visible.contains(x, y))
    }
    pub(crate) fn find(&self, action: Action) -> Option<Hit> {
        self.hits.iter().rev().copied().find(|h| h.action == action)
    }
    pub(crate) fn area(&self, zone: Zone) -> Option<ScrollArea> {
        self.areas.iter().copied().find(|a| a.zone == zone)
    }
    fn isolate(&mut self) {
        self.hits.clear();
        self.areas.clear();
        self.sliders.clear();
    }
}

#[derive(Default, Clone, Copy)]
struct Offset {
    from: i32,
    to: i32,
    at: i64,
}
impl Offset {
    fn current(self) -> i32 {
        self.from + ((self.to - self.from) as f32 * state::ease(self.at, 140)).round() as i32
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Press {
    pub hit: Option<Hit>,
    pub origin: (i32, i32),
    pub offset: i32,
    pub zone: Option<Zone>,
    pub moved: bool,
    pub position: u8,
}

impl Press {
    /// Follow the captured slider even if the pointer leaves its track.
    pub(crate) fn previews_sidebars(self) -> bool {
        matches!(
            self.hit.map(|h| h.action),
            Some(Action::Slide(SliderId::Alpha | SliderId::Scale))
        )
    }
}

#[derive(Default)]
pub(crate) struct WindowUi {
    pub map: RefCell<Regions>,
    offsets: [Cell<Offset>; 4],
    pub history: Vec<Tab>,
    pub recent: Vec<Tab>,
    pub drawer: bool,
    pub drawer_at: i64,
    pub drawer_from: f32,
    pub addins_unlocked: bool,
    pub pending: Option<Entry>,
    pub highlight: Option<(Entry, i64)>,
    pub scrolling_to: Cell<Option<Entry>>,
    pub menu: Option<Choice>,
    pub menu_at: i64,
    pub menu_index: usize,
    pub searching: bool,
    pub query: String,
    pub search_at: i64,
    pub match_index: usize,
    pub select_query: bool,
    pub hover: Option<Action>,
    pub was_hover: Option<Action>,
    pub hover_at: i64,
    pub press: Option<Press>,
    pub focused: Option<Action>,
    pub restore_focus: Option<Action>,
    pub position: Option<u8>,
    pub log_empty: bool,
    pub process_msg: String,
    pub graphics_edited: bool,
    pub maximized: bool,
    pub replacing: bool,
    pub closed_by_accept: bool,
    pub tip_at: i64,
    pub last_tab: Option<Tab>,
    pub tap_at: i64,
    // Reuse clipped surfaces. No pixel buffer is retained after closing.
    surfaces: [RefCell<Option<Pixmap>>; 4],
    background: RefCell<Option<(bool, Pixmap)>>,
    pub log_cache: RefCell<Option<details::Lines>>,
}
impl WindowUi {
    pub(crate) fn animating(&self, now: i64) -> bool {
        let active = |start: i64, duration| start > 0 && now - start <= duration + 24;
        active(self.drawer_at, ENTER)
            || active(self.hover_at, FADE)
            || active(self.search_at, FADE)
            || active(self.menu_at, FADE)
            || active(self.tap_at, ENTER)
            || self.offsets.iter().any(|o| active(o.get().at, 140))
            || self.highlight.is_some_and(|(_, at)| active(at, 1650))
            || self.scrolling_to.get().is_some()
            || (self.tip_at > 0 && now - self.tip_at >= 610 && active(self.tip_at, 850))
    }
    pub(crate) fn drawer_progress(&self) -> f32 {
        if self.drawer {
            self.drawer_from + (1.0 - self.drawer_from) * entrance(elapsed(self.drawer_at, ENTER))
        } else {
            self.drawer_from * (1.0 - curve(elapsed(self.drawer_at, FADE), 0.7, 0.0, 1.0, 0.5))
        }
    }
    pub(crate) fn set_drawer(&mut self, open: bool) {
        if self.drawer != open {
            self.drawer_from = self.drawer_progress();
            self.drawer = open;
            self.drawer_at = now_ms();
        }
    }
    pub(crate) fn offset(&self, z: Zone) -> i32 {
        self.offsets[z as usize].get().current()
    }
    pub(crate) fn target(&self, z: Zone) -> i32 {
        self.offsets[z as usize].get().to
    }
    pub(crate) fn scroll_to(&self, z: Zone, y: i32, smooth: bool) {
        self.offsets[z as usize].set(Offset {
            from: self.offset(z),
            to: y.max(0),
            at: if smooth { now_ms() } else { 0 },
        });
    }
    pub(crate) fn scroll(&self, z: Zone, delta: i32, smooth: bool) {
        if let Some(a) = self.map.borrow().area(z) {
            let v = self.target(z).saturating_add(delta).clamp(0, a.max);
            self.scroll_to(z, v, smooth)
        }
    }
    pub(crate) fn hover(&mut self, a: Option<Action>) {
        if self.hover != a {
            self.was_hover = self.hover;
            self.hover = a;
            self.hover_at = now_ms();
            self.tip_at = if a.is_some() { self.hover_at } else { 0 };
        }
    }
    pub(crate) fn close_popups(&mut self) {
        self.menu = None;
        self.searching = false;
        self.query.clear();
        self.match_index = 0;
        self.select_query = false;
        self.set_drawer(false);
    }
    pub(crate) fn select_target(&mut self, tab: Tab, item: Option<Entry>) {
        self.close_popups();
        self.scroll_to(Zone::Main, 0, false);
        self.scrolling_to.set(item);
        self.highlight = item.map(|v| (v, now_ms()));
        self.hover(None);
        self.focused = None;
        if !matches!(tab, Tab::Home | Tab::About) {
            self.recent.retain(|&t| t != tab);
            self.recent.insert(0, tab);
            self.recent.truncate(3);
        }
    }
}

pub(crate) fn desktop_preview(app: &App) -> Option<preview::Desktop> {
    preview::Desktop::new(app)
}
pub(crate) fn modal(app: &App) -> bool {
    let s = &app.settings_ui;
    app.process_block_open || app.show_diag || app.confirm_quit || s.dialog.is_some() || s.picker.is_some()
}
fn box_at(x: i32, y: i32, w: i32, h: i32) -> R {
    R { x, y, w: w.max(1), h: h.max(1) }
}
fn right(r: R) -> i32 {
    r.x + r.w
}
fn bottom(r: R) -> i32 {
    r.y + r.h
}
fn middle(r: R) -> i32 {
    r.y + r.h / 2
}
fn centered(r: R, w: i32, h: i32) -> R {
    box_at(r.x + (r.w - w) / 2, r.y + (r.h - h) / 2, w, h)
}
fn intersect(a: R, b: R) -> Option<R> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (w, h) = (right(a).min(right(b)) - x, bottom(a).min(bottom(b)) - y);
    (w > 0 && h > 0).then_some(R { x, y, w, h })
}

#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub bounds: R,
    pub body: R,
    pub rail: i32,
    pub header: R,
    pub compact: bool,
    pub nav_width: i32,
}
impl Frame {
    pub(crate) fn new(app: &App) -> Self {
        let bounds = rect(app);
        let (w, h) = (bounds.w, bounds.h);
        let compact = w < 700;
        let nav_width = if compact { 300.min(w - 44) } else { (w * 285 / 1000).clamp(239, 300) };
        let rail = if compact { 0 } else { nav_width };
        let pad = if !compact {
            24
        } else if w < 520 {
            14
        } else {
            (w * 453 / 10000).clamp(12, 28)
        };
        let left = if compact { pad } else { 16 };
        let cw = (w - rail - left - pad).clamp(1, 1100);
        let x = rail + left + (w - rail - left - pad - cw).max(0) / 2;
        let top = if h < 475 { 88 } else { 104 };
        let header = box_at(x, 48, cw, top - 48);
        let body = box_at(x, top, cw, h - top);
        Self { bounds, body, rail, header, compact, nav_width }
    }
    pub(crate) fn search(self, focused: bool) -> R {
        let w = self.bounds.w;
        let sw = if w < 460 {
            if focused {
                w - 24
            } else {
                40
            }
        } else {
            (w * 44 / 100).min(w - 292).min(508)
        };
        box_at((w - sw) / 2, 8, sw, 32)
    }
    pub(crate) fn draggable(self, x: i32, y: i32, focused: bool) -> bool {
        (0..48).contains(&y)
            && x >= if self.compact { 110 } else { 54 }
            && (y >= 32 || x < self.bounds.w - 138)
            && !self.search(focused).contains(x, y)
    }
}
pub(super) fn content_rect(app: &App) -> R {
    Frame::new(app).body
}
pub(super) fn tab_rect(app: &App, index: usize) -> R {
    let tab = Tab::ALL.get(index).copied().unwrap_or(Tab::Home);
    app.settings_ui
        .fluent
        .map
        .borrow()
        .find(Action::Set(SetHit::Tab(tab)))
        .map(|h| h.visible)
        .unwrap_or(box_at(-2, -2, 1, 1))
}
pub(super) fn layout(app: &App) -> SettingsLayout {
    SettingsLayout { rows: copy::entries(app.settings_ui.tab).len(), page: 0, pages: 1, stride: 68 }
}
pub(super) fn sliders(app: &App) -> Vec<SliderDef> {
    app.settings_ui.fluent.map.borrow().sliders.clone()
}
pub(super) fn controls(app: &App) -> Vec<(SetHit, R)> {
    app.settings_ui
        .fluent
        .map
        .borrow()
        .hits
        .iter()
        .filter_map(|h| if let Action::Set(hit) = h.action { Some((hit, h.visible)) } else { None })
        .collect()
}
pub(crate) fn control_at(app: &App, x: i32, y: i32) -> Option<ui::Control> {
    app.settings_ui.fluent.map.borrow().hit(x, y)?.action.control(app)
}
