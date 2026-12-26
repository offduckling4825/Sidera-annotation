//! Optional, read-only slide geometry. No navigation events, ACKs or command retries.
use super::{now_ms, query_sid, WpsBridge, WpsShared};
use crate::ui::R;
use crate::toolbar::Coverage;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod alpha;

const SETTLE: Duration = Duration::from_millis(140);
// WPP may answer before a fly-in finishes and report a different click shortly afterwards.
const STEP_RECHECK: Duration = Duration::from_millis(400);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_BOXES: usize = 128;
const MAX_TIME_MS: u32 = 600_000;

// The add-in sends geometry once per click, even for an automatic sequence.
// A zero end means that the object remains visible until the next click.
#[derive(Debug)]
struct Region {
    bounds: [f64; 4],
    start: u32,
    end: u32,
}

impl Region {
    fn visible(&self, elapsed: u32) -> bool {
        self.start <= elapsed && (self.end == 0 || elapsed < self.end)
    }
}

#[derive(Debug)]
pub(crate) struct Layout {
    width: f64,
    height: f64,
    boxes: Vec<Region>,
    uncertain: Vec<Region>,
    pictures: Vec<Picture>,
    transitions: Vec<u32>,
}

#[derive(Debug)]
struct Picture {
    region: Region,
    slot: usize,
    mask: Option<alpha::Mask>,
}

impl Layout {
    // All coordinates are tenths of a point. Only clipped rectangles are accepted.
    fn parse(data: &str) -> Option<Self> {
        fn number(s: &str) -> Option<f64> {
            s.parse::<u32>().ok().filter(|n| *n <= 1_000_000).map(f64::from)
        }
        if data.len() > 4096 { return None; }
        let mut rows = data.split(';');
        let (w, h) = rows.next()?.split_once(',')?;
        let (width, height) = (number(w)?, number(h)?);
        if width == 0.0 || height == 0.0 { return None; }
        let mut boxes = Vec::new();
        let mut uncertain = Vec::new();
        let mut pictures: Vec<Picture> = Vec::new();
        let mut transitions = Vec::new();
        for row in rows {
            if boxes.len() + uncertain.len() + pictures.len() >= MAX_BOXES { return None; }
            let (start, end, row) = if let Some(timed) = row.strip_prefix('t') {
                let (range, row) = timed.split_once(':')?;
                let (from, to) = range.split_once(',')?;
                let start = from.parse::<u32>().ok()?;
                let end = to.parse::<u32>().ok()?;
                if start.max(end) > MAX_TIME_MS || (start == 0 && end == 0)
                    || (end != 0 && start >= end) { return None; }
                if start != 0 { transitions.push(start); }
                if end != 0 { transitions.push(end); }
                (start, end, row)
            } else { (0, 0, row) };
            // An unsupported effect with a known footprint only makes that
            // region uncertain. A definite overlap always wins.
            let (slot, row) = if let Some(image) = row.strip_prefix('p') {
                let (slot, bounds) = image.split_once(':')?;
                let n = number(slot)? as usize;
                if n >= 4 || pictures.iter().any(|p| p.slot == n) { return None; }
                (Some(n), bounds)
            } else { (None, row) };
            let local_unknown = row.starts_with('~');
            let row = row.strip_prefix('~').unwrap_or(row);
            let mut values = row.split(',');
            let mut next = || number(values.next()?);
            let (x, y, r, b) = (next()?, next()?, next()?, next()?);
            if values.next().is_some() || r <= x || b <= y || r > width || b > height { return None; }
            let region = Region { bounds: [x, y, r, b], start, end };
            match (slot, local_unknown) {
                (None, false) => boxes.push(region),
                (None, true) => uncertain.push(region),
                (Some(slot), false) => pictures.push(Picture { region, slot, mask: None }),
                (Some(_), true) => return None,
            }
        }
        transitions.sort_unstable();
        transitions.dedup();
        Some(Self { width, height, boxes, uncertain, pictures, transitions })
    }

    fn is_partial(&self) -> bool {
        !self.uncertain.is_empty() || self.pictures.iter().any(|p| p.mask.is_none())
    }

    #[cfg(test)]
    pub(crate) fn coverage(&self, w: i32, h: i32, rails: [R; 2]) -> [Coverage; 2] {
        self.coverage_at(w, h, rails, MAX_TIME_MS)
    }

    pub(crate) fn coverage_at(&self, w: i32, h: i32, rails: [R; 2], elapsed: u32) -> [Coverage; 2] {
        let scale = (w as f64 / self.width).min(h as f64 / self.height);
        let ox = (w as f64 - self.width * scale) * 0.5;
        let oy = (h as f64 - self.height * scale) * 0.5;
        rails.map(|rail| {
            let hits = |region: &Region| {
                if !region.visible(elapsed) { return false; }
                let [l, t, r, b] = region.bounds;
                let dx = (ox + scale * r).min((rail.x + rail.w) as f64)
                    - (ox + scale * l).max(rail.x as f64);
                let dy = (oy + scale * b).min((rail.y + rail.h) as f64)
                    - (oy + scale * t).max(rail.y as f64);
                // Ignore a hairline at the edge of an otherwise empty rail.
                dx >= 1.0 && dy >= 1.0 && dx * dy >= 16.0
            };
            let image_hits = |pic: &Picture| {
                if !hits(&pic.region) { return false; }
                let Some(mask) = &pic.mask else { return true };
                let [l, t, r, b] = pic.region.bounds;
                let x = |v| ((f64::from(v) - ox) / scale - l) / (r - l);
                let y = |v| ((f64::from(v) - oy) / scale - t) / (b - t);
                mask.intersects([x(rail.x), y(rail.y), x(rail.x + rail.w), y(rail.y + rail.h)])
            };
            if self.boxes.iter().any(hits) || self.pictures.iter().any(image_hits) { Coverage::Covered }
            else if self.uncertain.iter().any(hits) { Coverage::Unknown }
            else { Coverage::Clear }
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Frame {
    position: i32,
    page: i32,
    click: i32,
    doc: i32,
    deck: i32,
}

// Completed layouts live for the current show. A pause drops only the
// in-flight request, including its temporary image directory.
const CACHE_LIMIT: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayoutMode { Off, Paused, Active }

// Keep the slide position and the geometry from the very same request.
// A new WPS event can arrive between the UI event drain and this read.
pub(crate) struct SlideLayout {
    pub position: i32,
    pub step: i32,
    pub elapsed_ms: u32,
    pub pending: bool,
    pub layout: Option<Arc<Layout>>,
}

// A click index is also the cache key. Keep its clock outside the cache so a
// new forward visit plays again, while a backstep restores the completed state.
struct Playback {
    frame: Frame,
    started: Option<Instant>,
}

impl Playback {
    fn visit(previous: Option<&Self>, frame: Frame, now: Instant) -> Self {
        let started = match previous {
            Some(old) if old.frame == frame => old.started,
            Some(old) if old.frame.position == frame.position && old.frame.click > frame.click => None,
            Some(old) if old.frame.position > frame.position && frame.click > 0 => None,
            _ => Some(now),
        };
        Self { frame, started }
    }

    fn sample(&self, layout: Option<&Layout>, now: Instant) -> (i32, u32) {
        let elapsed = self.started.map_or(MAX_TIME_MS, |start|
            now.saturating_duration_since(start).as_millis().min(u128::from(MAX_TIME_MS)) as u32);
        // Each rectangle has at most two visibility changes. This ordinal is
        // local to the toolbar. WPS commands, page notes and cache retain click.
        let phase = layout.map_or(0, |l| l.transitions.partition_point(|&ms| ms <= elapsed));
        const STRIDE: i32 = (2 * MAX_BOXES + 1) as i32;
        let step = self.frame.click.checked_mul(STRIDE).and_then(|i| i.checked_add(phase as i32));
        (step.filter(|&s| s >= 0).unwrap_or(-1), elapsed)
    }
}

struct CachedLayout {
    frame: Frame,
    layout: Arc<Layout>,
}

struct Request {
    frame: Frame,
    step_changed: bool,
    ready: Instant,
    sent: Option<Instant>,
    attempts: u8,
    complete: bool,
    result: Option<Arc<Layout>>,
    scratch: Option<alpha::Scratch>,
}

#[derive(Default)]
pub(super) struct Tracker {
    pub(super) allow_masks: bool,
    serial: u64,
    sid: String,
    current: Option<Request>,
    playback: Option<Playback>,
    recent: std::collections::VecDeque<CachedLayout>,
}

impl Tracker {
    pub(super) fn pause(&mut self) {
        self.current = None;
    }

    pub(super) fn clear(&mut self) {
        self.pause();
        self.playback = None;
        self.sid.clear();
        self.recent.clear();
    }

    // Keep track of the owner even when the whiteboard has no active request.
    pub(super) fn check_session(&mut self, sid: &str, doc: i32, deck: i32) {
        if self.sid.is_empty() { return; }
        let previous = self.current.as_ref().map(|r| r.frame)
            .or_else(|| self.playback.as_ref().map(|p| p.frame))
            .or_else(|| self.recent.back().map(|entry| entry.frame));
        if self.sid != sid || previous.is_some_and(|f| f.doc != doc || f.deck != deck) {
            self.clear();
        }
    }

    fn cached(&mut self, frame: Frame) -> Option<Arc<Layout>> {
        let index = self.recent.iter().position(|entry| entry.frame == frame)?;
        let entry = self.recent.remove(index)?;
        let result = entry.layout.clone();
        self.recent.push_back(entry);
        Some(result)
    }

    fn remember(&mut self, frame: Frame, result: Option<Arc<Layout>>) {
        let Some(layout) = result else { return };
        if frame.doc <= 0 || frame.click < 0 || layout.is_partial() { return; }
        if self.recent.len() == CACHE_LIMIT { self.recent.pop_front(); }
        self.recent.push_back(CachedLayout { frame, layout });
    }
}

impl WpsShared {
    fn layout_frame(&self) -> Option<Frame> {
        let source = self.sources.get(&self.primary)?;
        let now = now_ms();
        if self.whiteboard || !self.connected || self.real_pos <= 0 || source.pos != self.real_pos
            || source.passive || now - self.last_seen > 3000 || now - source.seen > 6000
            || self.primary == "legacy" {
            return None;
        }
        Some(Frame {
            position: self.real_pos,
            page: self.page_index,
            click: source.click.and_then(|v| i32::try_from(v).ok()).unwrap_or(-1),
            doc: source.doc,
            deck: self.deck_epoch,
        })
    }

    fn update_layout(&mut self, mode: LayoutMode, now: Instant) -> Option<Arc<Layout>> {
        if mode == LayoutMode::Off || !self.connected || self.real_pos <= 0 {
            self.layout.clear();
            return None;
        }
        // WPS may report a temporary negative position during a transition.
        // Only a confirmed end/disconnect should discard the rest of the show.
        let Some(frame) = (mode == LayoutMode::Active).then(|| self.layout_frame()).flatten() else {
            self.layout.pause();
            return None;
        };
        self.layout.check_session(&self.primary, frame.doc, frame.deck);
        let mut step_changed = false;
        if let Some(req) = &mut self.layout.current {
            if req.frame == frame {
                if req.sent.is_some_and(|sent| now.saturating_duration_since(sent) > RESPONSE_TIMEOUT) {
                    req.scratch = None;
                }
                return req.result.clone();
            }
            // Match the whole frame except the click. A new page, document
            // or session must never inherit this animation-specific retry.
            step_changed = frame.click >= 0 && req.frame.click >= 0
                && frame == Frame { click: frame.click, ..req.frame };
        }
        let result = self.layout.cached(frame);
        self.layout.playback = Some(Playback::visit(self.layout.playback.as_ref(), frame, now));
        if self.layout.sid.is_empty() { self.layout.sid.clone_from(&self.primary); }
        self.layout.serial = self.layout.serial.wrapping_add(1);
        self.layout.current = Some(Request {
            frame,
            step_changed,
            ready: now + SETTLE,
            sent: None,
            attempts: 0,
            complete: result.is_some(),
            result: result.clone(),
            scratch: None,
        });
        result
    }

    pub(super) fn layout_request(&mut self, sid: Option<&str>, now: Instant) -> Option<String> {
        let req = self.layout.current.as_ref()?;
        if req.complete || req.attempts >= 2 || now < req.ready || sid != Some(&self.layout.sid)
            || self.primary != self.layout.sid || !self.queue.is_empty() || req.frame != self.layout_frame()?
            || req.sent.is_some_and(|sent| now.saturating_duration_since(sent) < RESPONSE_TIMEOUT) {
            return None;
        }
        let req = self.layout.current.as_mut()?;
        // Retries own a fresh export directory. A late answer must never
        // consume the retry's files or complete it using stale rectangles.
        if req.attempts > 0 {
            self.layout.serial = self.layout.serial.wrapping_add(1);
        }
        req.sent = Some(now);
        req.attempts += 1;
        let f = req.frame;
        let mut cmd = format!("LAYOUT {} {} {} {} {}", self.layout.serial, f.position, f.page, f.click, f.doc);
        if self.layout.allow_masks {
            req.scratch = alpha::Scratch::new();
            if let Some(ref dir) = req.scratch {
                cmd.push(' ');
                cmd.push_str(dir.token());
            }
        }
        Some(cmd)
    }

    // Accept a reply only for the active window, document, slide and animation step.
    // This endpoint must never refresh a heartbeat or advance the event sequence.
    fn pending_layout(&mut self, query: &str) -> Option<&mut Request> {
        let sid = query_sid(query)?;
        let value = |prefix: &str| query.split('&').find_map(|q| q.strip_prefix(prefix));
        let serial = value("id=")?.parse::<u64>().ok()?;
        let frame = self.layout_frame()?;
        let req = self.layout.current.as_mut()?;
        if serial != self.layout.serial || self.primary != sid || self.layout.sid != sid || req.frame != frame
            || req.complete || req.sent?.elapsed() > RESPONSE_TIMEOUT {
            return None;
        }
        Some(req)
    }

    fn finish_layout(&mut self, query: &str, parsed: Option<Layout>) -> Option<()> {
        let req = self.pending_layout(query)?;
        if parsed.is_none() && req.step_changed && req.attempts == 1 {
            // Stay pending, without reusing the previous rectangles. A newer
            // click supersedes this read. Otherwise use the one remaining
            // attempt, with a fresh serial, after the transition settles.
            req.sent = None;
            req.ready = Instant::now() + STEP_RECHECK;
            return Some(());
        }
        let frame = req.frame;
        let result = parsed.map(Arc::new);
        req.result = result.clone();
        req.complete = true;
        self.layout.remember(frame, result);
        Some(())
    }

    #[cfg(test)]
    fn receive_layout(&mut self, query: &str) -> Option<()> {
        self.finish_layout(query, parse_reply(query)?)
    }
}

fn parse_reply(query: &str) -> Option<Option<Layout>> {
    let data = query.split('&').find_map(|q| q.strip_prefix("data="))?;
    if data == "unknown" { Some(None) } else { Layout::parse(data).map(Some) }
}

// The HTTP worker decodes images off the navigation lock. Check the session
// and slide again afterwards, as either may have changed during PNG decoding.
pub(super) fn receive(shared: &std::sync::Mutex<WpsShared>, query: &str) -> Option<()> {
    let mut result = parse_reply(query)?;
    let mut state = shared.lock().unwrap();
    let scratch = state.pending_layout(query)?.scratch.take();
    if let (Some(dir), Some(layout)) = (scratch, &mut result) {
        if !layout.pictures.is_empty() {
            // Unlink all exports before unlocking. Even a simultaneous tray
            // quit can now leave at most anonymous file handles in this worker.
            let files: Vec<_> = layout.pictures.iter().map(|pic| dir.detach(pic.slot)).collect();
            drop(dir);
            drop(state);
            for (pic, file) in layout.pictures.iter_mut().zip(files) {
                pic.mask = file.and_then(alpha::Mask::from_file);
            }
            state = shared.lock().unwrap();
        }
    }
    state.finish_layout(query, result)
}

impl WpsBridge {
    /// Explicit shutdown paths use process::exit, which skips destructors.
    pub fn clear_layout(&self) {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).layout.clear();
    }

    pub(crate) fn slide_layout(&self, mode: LayoutMode) -> Option<SlideLayout> {
        let mut state = self.shared.lock().unwrap();
        let now = Instant::now();
        let layout = state.update_layout(mode, now);
        let req = state.layout.current.as_ref()?;
        // A missing add-in reply must not freeze the rails indefinitely.
        let pending = !req.complete && now < req.ready + RESPONSE_TIMEOUT * 2;
        let (step, elapsed_ms) = state.layout.playback.as_ref()?.sample(layout.as_deref(), now);
        Some(SlideLayout { position: req.frame.position, step, elapsed_ms, pending, layout })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wps::{handle_line, next_message};
    use std::sync::Mutex;

    const LEFT: R = R { x: 4, y: 307, w: 56, h: 466 };
    const RIGHT: R = R { x: 1860, ..LEFT };

    use Coverage::{Clear, Covered, Unknown};
    use LayoutMode::{Active, Off, Paused};

    #[test]
    fn automatic_sequence_changes_only_at_boundaries_and_replays_on_forward_visit() {
        use crate::toolbar::{PresentationFade, SlideCoverage::Ready};
        let layout = Layout::parse("9600,5400;t500,950:0,2000,280,3100;9250,2000,9600,3100").unwrap();
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        let frame = Frame { position: 4, page: 4, click: 1, doc: 1, deck: 1 };
        let first = Playback::visit(None, frame, now);
        let mut fade = PresentationFade::default();
        let mut tick = |ms| {
            let (step, elapsed) = first.sample(Some(&layout), at(ms));
            let sides = layout.coverage_at(1920, 1080, [LEFT, RIGHT], elapsed);
            fade.advance(Some(Ready(4, step, sides)), [false; 2], at(ms));
            (fade.opacity(false) * 255.0).round() as u8
        };
        assert_eq!([tick(0), tick(499), tick(500), tick(949)], [255, 255, 115, 115]);
        assert_eq!([tick(950), tick(1100), tick(1250)], [115, 185, 255]);
        let resume = Playback::visit(Some(&first), frame, at(1300));
        assert_eq!(resume.sample(Some(&layout), at(1600)).1, 1600);
        let next = Playback::visit(Some(&first), Frame { click: 2, ..frame }, at(1800));
        let back = Playback::visit(Some(&next), frame, at(2000));
        assert_eq!(back.sample(Some(&layout), at(2001)).1, MAX_TIME_MS);
        let start = Playback::visit(Some(&back), Frame { click: 0, ..frame }, at(2200));
        let forward = Playback::visit(Some(&start), frame, at(2300));
        assert_eq!(forward.sample(Some(&layout), at(2500)).1, 200);
    }

    #[test]
    fn timed_boxes_respect_masks_uncertainty_and_the_wire_limits() {
        let layout = Layout::parse("9600,5400;t300,0:p0:0,2000,280,3100;t0,600:~9250,2000,9600,3100").unwrap();
        let at = |ms| layout.coverage_at(1920, 1080, [LEFT, RIGHT], ms);
        assert_eq!(at(299), [Clear, Unknown]);
        assert_eq!(at(300), [Covered, Unknown]);
        assert_eq!(at(600), [Covered, Clear]);
        for bad in ["0,0", "50,50", "500,5", "0,600001", "-1,5", "123", "1,2,3"] {
            assert!(Layout::parse(&format!("100,100;t{bad}:1,1,20,20")).is_none());
        }
    }

    #[test]
    fn known_content_wins_over_local_uncertainty() {
        let layout = Layout::parse("9600,5400;~0,2000,9600,3100;9250,2000,9600,3100").unwrap();
        assert!(layout.is_partial());
        assert_eq!(layout.coverage(1920, 1080, [LEFT, RIGHT]), [Unknown, Covered]);
        let layout = Layout::parse("9600,5400;~0,2000,200,3100").unwrap();
        assert_eq!(layout.coverage(1920, 1080, [LEFT, RIGHT]), [Unknown, Clear]);
        assert!(Layout::parse("9600,5400;~~0,2000,200,3100").is_none());
    }

    #[test]
    fn project_independently_and_exclude_letterboxing() {
        let hit = |data| Layout::parse(data).unwrap().coverage(1920, 1080, [LEFT, RIGHT]);
        assert_eq!(hit("9600,5400;100,1836,1408,2364"), [Covered, Clear]);
        assert_eq!(hit("9600,5400;8840,2200,9560,2920"), [Clear, Covered]);
        assert_eq!(hit("9600,5400;0,2000,360,2900;8840,2200,9560,2920"), [Covered, Covered]);
        assert_eq!(hit("9600,5400;4050,1836,5550,2196"), [Clear, Clear]);
        assert_eq!(hit("7200,5400;0,2010,2440,2550;6500,2370,7200,3070"), [Clear, Clear]);
        let layout = Layout::parse("9600,5400;0,2000,360,2900").unwrap();
        assert_eq!(layout.coverage(1920, 1080, [R { y: 700, ..LEFT }, RIGHT]), [Clear, Clear]);
        assert_eq!(layout.coverage(1280, 720, [LEFT, R { x:1220, ..RIGHT }]), [Covered, Clear]);
    }
    #[test]
    fn invalid_geometry_never_means_an_empty_page() {
        for invalid in ["", "0,5400", "NaN,100", "1,2;", "100,100;-1,0,2,2",
            "100,100;0,0,101,20", "100,100;2,3,2,9", "100,100;1,2,3,4,5",
            "100,100;p4:1,1,2,2", "100,100;p0:1,1,2,2;p0:3,3,4,4",
            "100,100;p0:~1,1,2,2", "100,100;p../0:1,1,2,2"] {
            assert!(Layout::parse(invalid).is_none(), "{invalid}");
        }
        assert!(Layout::parse(&format!("100,100{}", ";1,2,3,4".repeat(129))).is_none());
        assert!(Layout::parse("9600,5400").unwrap().boxes.is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_alpha_inside_the_rail_counts_and_reprojection_reuses_it() {
        let Some(dir) = alpha::Scratch::new() else { return };
        let mut picture = tiny_skia::Pixmap::new(64, 64).unwrap();
        for row in picture.pixels_mut().chunks_exact_mut(64) {
            row[32..].fill(tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, 255).unwrap());
        }
        let path = format!("/dev/shm/sidera-layout-{}/0.png", dir.token());
        picture.save_png(&path).unwrap();
        let start = Instant::now();
        let mut state = cached_show(start);
        state.layout.clear();
        state.update_layout(Active, start - SETTLE);
        state.layout_request(Some("main"), start).unwrap();
        state.layout.current.as_mut().unwrap().scratch = Some(dir);
        let shared = Mutex::new(state);
        receive(&shared, "sid=main&id=2&data=9600,5400;p0:0,1800,2000,3500").unwrap();
        assert!(!std::path::Path::new(&path).exists());
        let mut state = shared.into_inner().unwrap();
        let layout = revisit(&mut state, Instant::now());
        assert_eq!(layout.coverage(1920, 1080, [LEFT, RIGHT]), [Clear, Clear]);
        assert_eq!(layout.coverage(1920, 1080, [R {x:240, ..LEFT}, RIGHT]), [Covered, Clear]);
        let missing = Layout::parse("9600,5400;p0:0,1800,2000,3500").unwrap();
        assert!(missing.is_partial());
        assert_eq!(missing.coverage(1920, 1080, [LEFT, RIGHT]), [Covered, Clear]);
    }

    #[test]
    fn geometry_is_opt_in_targeted_and_lower_priority_than_navigation() {
        let shared = Arc::new(Mutex::new(WpsShared::default()));
        handle_line(&shared, "EVENT SlideShowBegin pos=2 page=4 total=9 click=0 doc=7 deck=8 sid=main");
        let start = Instant::now();
        let ready = start + SETTLE;
        let mut s = shared.lock().unwrap();
        s.connected = true;
        s.last_seen = now_ms();
        let events = s.events.len();
        assert!(s.update_layout(Off, start).is_none());
        assert!(s.layout_request(Some("main"), ready).is_none());
        s.update_layout(Active, start);
        assert!(s.layout_request(Some("main"), start).is_none());
        assert!(s.layout_request(Some("duplicate"), ready).is_none());
        s.queue.push_back((now_ms(), Some("main".into()), "NEXT".into()));
        assert!(s.layout_request(Some("main"), ready).is_none());
        assert_eq!(next_message(&mut s, Some("main")).as_deref(), Some("NEXT"));
        assert_eq!(s.layout_request(Some("main"), ready).as_deref(), Some("LAYOUT 1 2 4 0 7"));
        assert!(s.receive_layout("sid=duplicate&id=1&data=9600,5400").is_none());
        assert!(s.receive_layout("sid=main&id=1&data=9600,5400;0,2000,360,2900").is_some());
        assert!(s.layout_request(Some("main"), ready + RESPONSE_TIMEOUT).is_none());
        assert_eq!(s.update_layout(Active, ready).unwrap().boxes.len(), 1);
        assert_eq!(s.events.len(), events);
        assert_eq!(s.real_pos, 2);
        assert!(s.sequences.is_empty());
        assert!(s.queue.is_empty());
        drop(s);
        handle_line(&shared, "EVENT SlideShowNextClick pos=2 page=4 total=9 click=1 doc=7 deck=8 sid=main");
        let mut s = shared.lock().unwrap();
        assert!(s.update_layout(Active, ready).is_none());
        assert_eq!(s.events.len(), events);
        assert_eq!(s.layout_request(Some("main"), ready+SETTLE).as_deref(), Some("LAYOUT 2 2 4 1 7"));
        assert!(s.receive_layout("sid=main&id=1&data=9600,5400").is_none());
        s.update_layout(Off, ready);
        assert!(s.receive_layout("sid=main&id=2&data=9600,5400").is_none());
        assert!(s.layout_request(Some("main"), ready+SETTLE).is_none());
    }

    #[test]
    fn stale_and_unsupported_replies_cannot_change_the_show() {
        let shared = Arc::new(Mutex::new(WpsShared::default()));
        let now = Instant::now();
        let start = now - SETTLE;
        handle_line(&shared, "EVENT SlideShowBegin pos=1 click=0 sid=active");
        {
            let mut s = shared.lock().unwrap();
            s.connected = true;
            s.last_seen = now_ms();
            s.update_layout(Active, start);
            assert!(s.layout_request(Some("active"), now).is_some());
        }
        handle_line(&shared, "EVENT SlideShowNextSlide pos=2 click=0 sid=active");
        {
            let mut s = shared.lock().unwrap();
            assert!(s.receive_layout("sid=active&id=1&data=9600,5400").is_none());
            s.update_layout(Active, start);
            assert!(s.layout_request(Some("active"), now).is_some());
            assert!(s.receive_layout("sid=active&id=2&data=unknown").is_some());
            assert!(s.update_layout(Active, now).is_none());
            assert!(s.layout_request(Some("active"), now + RESPONSE_TIMEOUT).is_none());
            assert_eq!(s.real_pos, 2);
            assert_eq!(s.command_failed_until, 0);
        }
        handle_line(&shared, "EVENT SlideShowEnd pos=-1 click=-1 sid=active");
        let mut s = shared.lock().unwrap();
        assert!(s.update_layout(Active, now).is_none());
        assert!(s.layout.current.is_none());
    }

    fn cached_show(now: Instant) -> WpsShared {
        let shared = Arc::new(Mutex::new(WpsShared::default()));
        handle_line(&shared, "EVENT SlideShowBegin pos=1 page=3 total=9 click=0 doc=7 deck=8 sid=main");
        let mut s = Arc::try_unwrap(shared).ok().unwrap().into_inner().unwrap();
        s.connected = true;
        s.last_seen = now_ms();
        assert!(s.update_layout(Active, now - SETTLE).is_none());
        assert!(s.layout_request(Some("main"), now).is_some());
        s.receive_layout("sid=main&id=1&data=9600,5400;0,2000,360,2900").unwrap();
        s
    }

    fn revisit(s: &mut WpsShared, now: Instant) -> Arc<Layout> {
        s.sources.get_mut("main").unwrap().click = Some(1);
        assert!(s.update_layout(Active, now).is_none());
        s.sources.get_mut("main").unwrap().click = Some(0);
        s.update_layout(Active, now).expect("return to the earlier step immediately")
    }

    #[test]
    fn transient_unknown_between_animation_steps_never_reaches_the_rails() {
        let bridge = WpsBridge::from_listener(std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap());
        let now = Instant::now();
        let mut state = cached_show(now);
        state.sources.get_mut("main").unwrap().click = Some(8);
        state.update_layout(Active, now - SETTLE);
        state.layout_request(Some("main"), now).unwrap();
        let body = "9600,5400;220,156,9381,5196";
        state.receive_layout(&format!("sid=main&id=2&data={body}")).unwrap();
        let known = state.update_layout(Active, now).unwrap();
        assert_eq!(known.coverage(1920, 1080, [LEFT, RIGHT]), [Covered; 2]);

        // WPP can report step 7, answer unknown, then report the cached
        // step 8 again about 150 ms later. Neither rail should wake up.
        state.sources.get_mut("main").unwrap().click = Some(7);
        state.update_layout(Active, now - SETTLE);
        state.layout_request(Some("main"), now).unwrap();
        *bridge.shared.lock().unwrap() = state;
        receive(&bridge.shared, "sid=main&id=3&data=unknown").unwrap();
        let waiting = bridge.slide_layout(Active).unwrap();
        assert!(waiting.pending && waiting.layout.is_none());
        assert!(receive(&bridge.shared, "sid=main&id=3&data=9600,5400").is_none());
        let mut state = bridge.shared.lock().unwrap();
        state.sources.get_mut("main").unwrap().click = Some(8);
        let back = state.update_layout(Active, now + Duration::from_millis(150)).unwrap();
        assert!(Arc::ptr_eq(&known, &back));
        assert!(state.layout_request(Some("main"), now + RESPONSE_TIMEOUT).is_none());
    }

    #[test]
    fn a_stable_step_gets_one_recheck_and_navigation_still_has_priority() {
        for second in ["9600,5400", "unknown"] {
            let now = Instant::now();
            let mut s = cached_show(now);
            s.sources.get_mut("main").unwrap().click = Some(1);
            s.update_layout(Active, now - SETTLE);
            s.layout_request(Some("main"), now).unwrap();
            s.receive_layout("sid=main&id=2&data=unknown").unwrap();
            let retry = s.layout.current.as_ref().unwrap().ready;
            assert!(retry >= now + STEP_RECHECK);
            assert!(s.layout_request(Some("main"), retry - Duration::from_millis(1)).is_none());
            s.queue.push_back((now_ms(), Some("main".into()), "NEXT".into()));
            assert_eq!(next_message(&mut s, Some("main")).as_deref(), Some("NEXT"));
            assert_eq!(s.layout_request(Some("main"), retry).as_deref(), Some("LAYOUT 3 1 3 1 7"));
            assert!(s.receive_layout("sid=main&id=2&data=9600,5400").is_none());
            s.receive_layout(&format!("sid=main&id=3&data={second}")).unwrap();
            assert!(s.layout.current.as_ref().unwrap().complete);
            assert_eq!(s.update_layout(Active, retry).is_some(), second != "unknown");
            assert_eq!(s.layout.recent.len(), if second == "unknown" { 1 } else { 2 });
            assert!(s.layout_request(Some("main"), retry + RESPONSE_TIMEOUT).is_none());
        }
    }

    #[test]
    fn page_changes_and_definite_step_results_do_not_wait_for_a_recheck() {
        let now = Instant::now();
        for (page, data) in [(4, "unknown"), (3, "9600,5400"), (3, "9600,5400;~0,1800,400,3500")] {
            let mut s = cached_show(now);
            s.page_index = page;
            s.sources.get_mut("main").unwrap().click = Some(1);
            s.update_layout(Active, now - SETTLE);
            s.layout_request(Some("main"), now).unwrap();
            s.receive_layout(&format!("sid=main&id=2&data={data}")).unwrap();
            assert!(s.layout.current.as_ref().unwrap().complete);
            assert_eq!(s.update_layout(Active, now).is_some(), page == 3);
            assert!(s.layout_request(Some("main"), now + RESPONSE_TIMEOUT).is_none());
        }
    }

    #[test]
    fn a_timed_out_reply_cannot_finish_the_retry() {
        let now = Instant::now();
        let mut state = cached_show(now);
        state.layout.clear();
        state.update_layout(Active, now - SETTLE);
        assert!(state.layout_request(Some("main"), now).unwrap().starts_with("LAYOUT 2 "));
        let retry = now + RESPONSE_TIMEOUT;
        assert!(state.layout_request(Some("main"), retry).unwrap().starts_with("LAYOUT 3 "));
        assert!(state.receive_layout("sid=main&id=2&data=unknown").is_none());
        state.receive_layout("sid=main&id=3&data=9600,5400").unwrap();
        assert!(state.update_layout(Active, retry).unwrap().boxes.is_empty());
    }

    #[test]
    fn a_revisit_never_schedules_a_refresh_even_after_a_long_lesson() {
        let now = Instant::now();
        let mut s = cached_show(now);
        let first = s.update_layout(Active, now).unwrap();
        s.page_index = 4;
        assert!(s.update_layout(Active, now).is_none());
        let later = now + Duration::from_secs(3600);
        s.page_index = 3;
        assert!(Arc::ptr_eq(&s.update_layout(Active, later).unwrap(), &first));
        assert!(Arc::ptr_eq(&revisit(&mut s, later), &first));
        s.queue.push_back((now_ms(), Some("main".into()), "PREV".into()));
        assert_eq!(next_message(&mut s, Some("main")).as_deref(), Some("PREV"));
        for delay in [1, 5, 300, 3600] {
            let at = later + Duration::from_secs(delay);
            assert!(s.layout_request(Some("main"), at).is_none());
            assert!(Arc::ptr_eq(&s.update_layout(Active, at).unwrap(), &first));
        }
        assert!(s.receive_layout("sid=main&id=5&data=unknown").is_none());
    }

    #[test]
    fn incomplete_answers_and_timeouts_are_not_cached() {
        let now = Instant::now();
        for reply in [Some("unknown"), Some("9600,5400;~0,2000,360,2900"), None] {
            let mut s = cached_show(now);
            s.page_index = 4;
            s.update_layout(Active, now - SETTLE);
            s.layout_request(Some("main"), now).unwrap();
            if let Some(data) = reply {
                s.receive_layout(&format!("sid=main&id=2&data={data}")).unwrap();
                assert!(s.update_layout(Active, now).is_none_or(|layout| layout.is_partial()));
            } else {
                assert!(s.layout_request(Some("main"), now + RESPONSE_TIMEOUT).is_some());
                assert!(s.layout_request(Some("main"), now + RESPONSE_TIMEOUT * 2).is_none());
            }
            assert_eq!(s.layout.recent.len(), 1);
            s.page_index = 3;
            assert!(s.update_layout(Active, now).is_some());
            s.page_index = 4;
            assert!(s.update_layout(Active, now).is_none());
            assert!(s.layout_request(Some("main"), now + SETTLE).is_some());
        }
    }

    #[test]
    fn pausing_cancels_pending_reads_and_resumes_at_the_current_step() {
        let now = Instant::now();
        let mut s = cached_show(now);
        let first = s.update_layout(Active, now).unwrap();
        s.sources.get_mut("main").unwrap().click = Some(1);
        s.update_layout(Active, now - SETTLE);
        s.layout_request(Some("main"), now).unwrap();
        s.whiteboard = true;
        assert!(s.update_layout(Paused, now).is_none());
        assert!(s.update_layout(Active, now).is_none());
        assert!(s.layout.current.is_none());
        assert!(s.layout_request(Some("main"), now + RESPONSE_TIMEOUT).is_none());
        assert!(s.receive_layout("sid=main&id=2&data=9600,5400").is_none());
        s.whiteboard = false;
        // Focus can lag behind the whiteboard's exit by one foreground poll.
        assert!(s.update_layout(Paused, now).is_none());
        assert!(s.update_layout(Active, now).is_none());
        assert!(s.receive_layout("sid=main&id=2&data=9600,5400").is_none());
        assert!(s.layout_request(Some("main"), now + SETTLE).is_some());
        s.receive_layout("sid=main&id=3&data=9600,5400").unwrap();
        s.update_layout(Paused, now);
        s.sources.get_mut("main").unwrap().click = Some(0);
        assert!(Arc::ptr_eq(&s.update_layout(Active, now).unwrap(), &first));
        assert!(s.layout_request(Some("main"), now + RESPONSE_TIMEOUT).is_none());
        assert_eq!(s.layout.recent.len(), 2);
    }

    #[test]
    fn whiteboard_button_keeps_both_pages_and_resumes_the_latest_wps_position() {
        use crate::{handle_btn, exit_whiteboard, tick, Btn, Ip, Timers};
        let (rt, mut app, _) = crate::navigation_tests::fixture(true);
        app.toolbar_fade = crate::app::ToolbarFade::Smart;
        app.wps_debug = true;
        let mut ip = Ip::default();
        let mut timers = Timers::new();
        let mut bridge = Some(WpsBridge::from_listener(std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap()));
        let shared = bridge.as_ref().unwrap().shared.clone();
        let now = Instant::now();
        *shared.lock().unwrap() = cached_show(now);
        tick(&rt, &mut app, &mut ip, &mut bridge, &mut timers, false);
        handle_line(&shared, "EVENT SlideShowNextSlide pos=2 page=4 total=9 click=0 doc=7 deck=8 sid=main");
        tick(&rt, &mut app, &mut ip, &mut bridge, &mut timers, false);
        {
            let mut s = shared.lock().unwrap();
            s.layout_request(Some("main"), Instant::now() + SETTLE).unwrap();
            s.receive_layout("sid=main&id=2&data=9600,5400;9250,2000,9600,3100").unwrap();
        }
        handle_btn(&rt, &mut app, bridge.as_ref(), Btn::Whiteboard, false);
        assert!(app.whiteboard);
        tick(&rt, &mut app, &mut ip, &mut bridge, &mut timers, false);
        handle_line(&shared, "EVENT SlideShowNextSlide pos=1 page=3 total=9 click=0 doc=7 deck=8 sid=main");
        tick(&rt, &mut app, &mut ip, &mut bridge, &mut timers, false);
        {
            let s = shared.lock().unwrap();
            assert!(s.layout.current.is_none());
            assert_eq!(s.layout.recent.len(), 2);
        }
        exit_whiteboard(&rt, &mut app, &mut ip, bridge.as_ref());
        assert!(!app.whiteboard);
        tick(&rt, &mut app, &mut ip, &mut bridge, &mut timers, false);
        let layout = bridge.as_ref().unwrap().slide_layout(Active).unwrap().layout.unwrap();
        assert_eq!(layout.coverage(1920, 1080, [LEFT, RIGHT]), [Covered, Clear]);
        assert_eq!(app.current_slide, 1);
        handle_btn(&rt, &mut app, bridge.as_ref(), Btn::Whiteboard, false);
        tick(&rt, &mut app, &mut ip, &mut bridge, &mut timers, false);
        app.toolbar_fade = crate::app::ToolbarFade::Off;
        tick(&rt, &mut app, &mut ip, &mut bridge, &mut timers, false);
        assert!(shared.lock().unwrap().layout.recent.is_empty());
    }

    #[test]
    fn cached_layouts_never_outlive_their_session() {
        let now = Instant::now();
        for change in 0..5 {
            let mut s = cached_show(now);
            s.update_layout(Paused, now);
            match change {
                0 => s.deck_epoch += 1,
                1 => s.sources.get_mut("main").unwrap().doc += 1,
                2 => {
                    s.primary = "other".into();
                    let source = s.sources.remove("main").unwrap();
                    s.sources.insert(s.primary.clone(), source);
                }
                3 => s.connected = false,
                _ => s.whiteboard = true,
            }
            let mode = if change == 4 { Off } else { Active };
            assert!(s.update_layout(mode, now).is_none());
            assert!(s.layout.recent.is_empty());
        }
        for event in [
            "SlideShowEnd pos=-1 click=-1",
            "SlideShowBegin pos=1 page=3 total=9 click=0 doc=7 deck=8",
            "SlideShowState pos=1 page=3 total=9 click=0 doc=9 deck=8",
            "SlideShowState pos=1 page=3 total=9 click=0 doc=7 deck=9",
        ] {
            let mut s = cached_show(now);
            s.whiteboard = true;
            s.update_layout(Paused, now);
            let shared = Arc::new(Mutex::new(s));
            handle_line(&shared, &format!("EVENT {event} sid=main"));
            assert!(shared.lock().unwrap().layout.recent.is_empty(), "{event}");
        }
    }

    #[test]
    fn a_transient_negative_position_does_not_end_the_cache_session() {
        let now = Instant::now();
        let shared = Arc::new(Mutex::new(cached_show(now)));
        handle_line(&shared, "EVENT SlideShowState pos=-1 click=-1 sid=main");
        assert!(shared.lock().unwrap().update_layout(Active, now).is_none());
        handle_line(&shared, "EVENT SlideShowState pos=1 page=3 total=9 click=0 doc=7 deck=8 sid=main");
        assert!(shared.lock().unwrap().update_layout(Active, now).is_some());
    }

    #[test]
    fn cache_is_bounded_by_recency_without_using_unknown_frame_ids() {
        let mut tracker = Tracker::default();
        let frame = |position| Frame { position, page: position, click: 0, doc: 7, deck: 8 };
        let result = Some(Arc::new(Layout::parse("9600,5400").unwrap()));
        for key in [Frame { doc: -1, ..frame(1) }, Frame { click: -1, ..frame(1) }] {
            tracker.remember(key, result.clone());
        }
        assert!(tracker.recent.is_empty());
        for pos in 1..=64 { tracker.remember(frame(pos), result.clone()); }
        assert!(tracker.cached(frame(1)).is_some());
        tracker.remember(frame(65), result);
        assert_eq!(tracker.recent.len(), 64);
        assert!(tracker.cached(frame(2)).is_none());
        assert!(tracker.cached(frame(1)).is_some());
    }
}
