//! Native settings windows, sharing one renderer and input path.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tiny_skia::{IntRect, Pixmap};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, CreateGCAux,
    CreateWindowAux, EventMask, Gcontext, PropMode, StackMode, WindowClass,
};
use x11rb::protocol::{randr, shape, xproto, Event};
use x11rb::wrapper::ConnectionExt as _;

use crate::{app::App, ui, x11::{XResult, X11}, Ip, Rt, WpsBridge};
use crate::settings_wayland::WaylandWindow;
use crate::settings_panel::window as layout;

/// Shared client-side title bar. Never start a system move on a search
/// field, window button, open menu or modal scrim.
#[derive(Default)]
pub(crate) struct Chrome {
    frame: Option<layout::Frame>,
    previous: Option<(i64,i32,i32)>,
}
impl Chrome {
    pub(crate) fn update(&mut self,app:&App) {
        let u=&app.settings_ui.fluent;
        self.frame=(app.settings_ui.modern && !layout::modal(app) && !u.searching
            && u.menu.is_none() && !u.drawer).then(||layout::Frame::new(app));
    }
    pub(crate) fn title(&mut self,x:i32,y:i32)->Option<bool>{
        if !self.frame.is_some_and(|f|f.draggable(x,y,false)){
            self.previous=None;return None;
        }
        let now=crate::app::now_ms();
        let double=self.previous.take().is_some_and(|(t,a,b)|now-t<=400&&(x-a).abs()<5&&(y-b).abs()<5);
        if !double{self.previous=Some((now,x,y));}
        Some(double)
    }
}

pub(crate) enum Window {
    X11(Box<X11Window>),
    Wayland(Box<WaylandWindow>),
}

pub(crate) enum WindowEvent {
    Close,
    Resized,
    FocusLost,
    Key(crate::value_input::Key),
    Press(i32, i32),
    Release(i32, i32),
    Motion(i32, i32),
    Scroll(i32, i32, f64),
}

impl Window {
    #[cfg(test)]
    pub(crate) fn check_halo(&self, active: bool) {
        match self {
            Self::Wayland(window) => window.check_halo(active),
            Self::X11(window) => {
                let supported = window.supports_halo() && !window.maximized.get();
                assert_eq!(window.halo.get().is_some(), supported && active);
                if let Some((id, _)) = window.halo.get() {
                    let conn = &window.x11.conn;
                    let input = shape::get_rectangles(conn, id, shape::SK::INPUT).unwrap().reply().unwrap();
                    assert!(input.rectangles.is_empty());
                    let geo = conn.get_geometry(id).unwrap().reply().unwrap();
                    let (w, h) = window.size.get();
                    assert!(geo.width > w && geo.height > h);
                    let pos = conn.translate_coordinates(window.id, id, 0, 0).unwrap().reply().unwrap();
                    assert_eq!(i32::from(pos.dst_x) * 2, i32::from(geo.width - w));
                    assert_eq!(i32::from(pos.dst_y) * 2, i32::from(geo.height - h));
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn presented(&self, title: &str) -> bool {
        match self {
            Self::Wayland(window) => window.presented(title),
            Self::X11(window) => {
                let property = window
                    .x11
                    .conn
                    .get_property(false, window.id, window.net_name, window.utf8, 0, 128)
                    .unwrap()
                    .reply()
                    .unwrap();
                property.value == title.as_bytes() && window.frame.borrow().is_some()
            }
        }
    }

    pub(crate) fn open(rt: &Rt, app: &App) -> XResult<Rc<Self>> {
        if !rt.backend.as_any().is::<crate::x11::X11Plat>() {
            match WaylandWindow::open(app) {
                Ok(window) => return Ok(Rc::new(Self::Wayland(Box::new(window)))),
                Err(error) => log::info!("原生设置窗口不可用：{error}"),
            }
        }
        Ok(Rc::new(Self::X11(Box::new(X11Window::open(app, rt.backend.device_pixel_ratio())?))))
    }

    pub(crate) fn raise(&self) {
        match self {
            Self::X11(window) => window.raise(),
            Self::Wayland(window) => window.activate(),
        }
    }

    pub(crate) fn set_preview(&self,active:bool){
        match self {
            Self::X11(w)=>w.set_preview(active),
            Self::Wayland(w)=>w.set_preview(active),
        }
    }

    pub(crate) fn minimize(&self) {
        match self {
            Self::X11(w)=>w.send_to_manager(w.iconify,[3,0,0,0,0]),
            Self::Wayland(w)=>w.minimize(),
        }
    }

    pub(crate) fn toggle_maximize(&self) {
        match self {
            Self::X11(w)=>w.toggle_maximize(),
            Self::Wayland(w)=>w.toggle_maximize(),
        }
    }

    fn maximized(&self)->bool {
        match self {
            Self::X11(w)=>w.maximized.get(),
            Self::Wayland(w)=>w.maximized(),
        }
    }

    pub(crate) fn logical_size(&self) -> (i32, i32) {
        match self {
            Self::X11(window) => window.logical_size(),
            Self::Wayland(window) => window.logical_size(),
        }
    }

    pub(crate) fn invalidate(&self) {
        match self {
            Self::X11(window) => window.dirty.set(true),
            Self::Wayland(window) => window.invalidate(),
        }
    }

    pub(crate) fn paint(&self, rt: &Rt, app: &App) {
        if app.settings_ui.fluent.position.is_some() {return}
        match self {
            Self::X11(window) => window.paint(rt, app),
            Self::Wayland(window) => window.paint(rt, app),
        }
    }

    fn events(&self) -> XResult<Vec<WindowEvent>> {
        match self {
            Self::X11(window) => window.events(),
            Self::Wayland(window) => window.events(),
        }
    }
}

pub(crate) struct X11Window {
    x11: X11,
    id: u32,
    title: Cell<&'static str>,
    net_name: Atom,
    utf8: Atom,
    gc: Gcontext,
    size: Cell<(u16, u16)>,
    scale: f64,
    protocols: Atom,
    delete: Atom,
    wm_state: Atom,
    net_wm_state: Atom,
    hidden: Atom,
    iconify: Atom,
    moveresize: Atom,
    maximize: [Atom;2],
    maximized: Cell<bool>,
    modern: bool,
    shaped: bool,
    mapped: Cell<bool>,
    halo: Cell<Option<(u32, Gcontext)>>,
    preview: Cell<bool>,
    chrome: RefCell<Chrome>,
    depth: u8,
    dirty: Cell<bool>,
    dumped: Cell<bool>,
    frame: RefCell<Option<Pixmap>>,
}

/// Screen area of the monitor containing the pointer, in physical pixels.
fn pointer_monitor(x11: &X11) -> Option<(i32, i32, i32, i32)> {
    let pointer = xproto::query_pointer(&x11.conn, x11.root).ok()?.reply().ok()?;
    let (px, py) = (i32::from(pointer.root_x), i32::from(pointer.root_y));
    let reply = randr::get_monitors(&x11.conn, x11.root, true).ok()?.reply().ok()?;
    let monitor = reply.monitors.iter().find(|monitor| {
        let (x, y) = (i32::from(monitor.x), i32::from(monitor.y));
        px >= x && px < x + i32::from(monitor.width)
            && py >= y && py < y + i32::from(monitor.height)
    }).or_else(|| reply.monitors.first())?;
    Some((i32::from(monitor.x), i32::from(monitor.y),
        i32::from(monitor.width), i32::from(monitor.height)))
}

impl X11Window {
    fn open(app: &App, scale: f64) -> XResult<Self> {
        let x11 = X11::connect()?;
        let scale = crate::x11::normalize_scale(scale);
        let pixels = |logical: i32| (f64::from(logical) * scale).round() as i32;
        let (mon_x, mon_y, mon_w, mon_h) = pointer_monitor(&x11)
            .unwrap_or((0, 0, x11.width, x11.height));
        let (w, h) = app.settings_ui.default_size();
        let width = pixels(w).min((mon_w - 40).max(1)).max(1);
        let height = pixels(h).min((mon_h - 72).max(1)).max(1);
        log::info!(
            "[SETTINGS] X11 scale={scale:.3} monitor={mon_w}x{mon_h}@({mon_x},{mon_y}) physical={width}x{height} logical={:.0}x{:.0}",
            f64::from(width) / scale, f64::from(height) / scale
        );
        crate::diag_log::info(&format!(
            "设置窗口：原生 X11 scale={scale:.3} physical={width}x{height} logical={:.0}x{:.0}",
            f64::from(width) / scale, f64::from(height) / scale
        ));
        let window_x = (mon_x + (mon_w - width) / 2).clamp(i16::MIN as i32, i16::MAX as i32);
        let window_y = (mon_y + (mon_h - height) / 2).clamp(i16::MIN as i32, i16::MAX as i32);
        let id = x11.conn.generate_id()?;
        let gc = x11.conn.generate_id()?;
        let atom = |name: &[u8]| -> XResult<Atom> {
            Ok(x11.conn.intern_atom(false, name)?.reply()?.atom)
        };
        let protocols = atom(b"WM_PROTOCOLS")?;
        let delete = atom(b"WM_DELETE_WINDOW")?;
        let wm_state = atom(b"WM_STATE")?;
        let net_wm_state = atom(b"_NET_WM_STATE")?;
        let hidden = atom(b"_NET_WM_STATE_HIDDEN")?;
        let net_name = atom(b"_NET_WM_NAME")?;
        let net_type = atom(b"_NET_WM_WINDOW_TYPE")?;
        let window_type = atom(if app.settings_ui.modern {
            b"_NET_WM_WINDOW_TYPE_NORMAL"
        } else {
            b"_NET_WM_WINDOW_TYPE_DIALOG"
        })?;
        let net_pid = atom(b"_NET_WM_PID")?;
        let net_icon = atom(b"_NET_WM_ICON")?;
        let bypass = atom(b"_NET_WM_BYPASS_COMPOSITOR")?;
        let utf8 = atom(b"UTF8_STRING")?;
        // The settings window is fully opaque. Using the root visual avoids
        // compositor effects that some desktops (e.g. UKUI) apply to ARGB
        // windows and makes the 1:1 pixel mapping unambiguous.
        let (visual, depth) = {
            let screen = &x11.conn.setup().roots[x11.screen_num];
            (screen.root_visual, screen.root_depth)
        };
        x11.conn.create_window(
            depth, id, x11.root,
            window_x as i16, window_y as i16,
            width as u16, height as u16, 0, WindowClass::INPUT_OUTPUT, visual,
            &CreateWindowAux::new()
                .background_pixel(0xff000000 | app.palette().paper)
                .border_pixel(0)
                .event_mask(EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY
                    | EventMask::PROPERTY_CHANGE
                    | EventMask::FOCUS_CHANGE | EventMask::KEY_PRESS | EventMask::BUTTON_PRESS
                    | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION | EventMask::LEAVE_WINDOW),
        )?.check()?;
        x11.conn.create_gc(gc, id, &CreateGCAux::new())?.check()?;
        x11.conn.change_property8(PropMode::REPLACE, id, AtomEnum::WM_NAME,
            AtomEnum::STRING, b"Sidera Settings")?.check()?;
        x11.conn.change_property8(PropMode::REPLACE, id, net_name, utf8,
            app.settings_ui.title().as_bytes())?.check()?;
        x11.conn.change_property8(PropMode::REPLACE, id, AtomEnum::WM_CLASS,
            AtomEnum::STRING, b"sidera\0Sidera\0")?.check()?;
        x11.conn.change_property32(PropMode::REPLACE, id, protocols, AtomEnum::ATOM, &[delete])?.check()?;
        x11.conn.change_property32(PropMode::REPLACE, id, net_type, AtomEnum::ATOM, &[window_type])?.check()?;
        x11.conn.change_property32(PropMode::REPLACE, id, net_pid, AtomEnum::CARDINAL, &[std::process::id()])?.check()?;
        if let Some(icon) = crate::ui_icons::app_icon(48) {
            let mut data = Vec::with_capacity(2 + 48 * 48);
            data.extend([48u32, 48u32]);
            for px in icon.data().chunks_exact(4) {
                let alpha = u32::from(px[3]);
                let unpremultiply = |channel: u8| if alpha == 0 { 0 } else {
                    ((u32::from(channel) * 255 + alpha / 2) / alpha).min(255)
                };
                data.push((alpha << 24) | (unpremultiply(px[0]) << 16)
                    | (unpremultiply(px[1]) << 8) | unpremultiply(px[2]));
            }
            x11.conn.change_property32(PropMode::REPLACE, id, net_icon, AtomEnum::CARDINAL, &data)?.check()?;
        }
        // ICCCM PMinSize. Settings reflow at this size, including the palette and dialogs.
        let mut hints = [0; 18];
        hints[0] = 1 << 4;
        hints[5] = pixels(360).min(width) as u32;
        hints[6] = pixels(340).min(height) as u32;
        x11.conn.change_property32(PropMode::REPLACE, id, AtomEnum::WM_NORMAL_HINTS,
            AtomEnum::WM_SIZE_HINTS, &hints)?.check()?;
        // UKUI/KWin can scale or blur managed ARGB/dialog windows during
        // compositing. The settings window is fully opaque, so ask the
        // compositor to bypass it whenever the desktop supports the hint.
        if std::env::var_os("SIDERA_SETTINGS_KEEP_COMPOSITOR").is_none() {
            x11.conn.change_property32(PropMode::REPLACE, id, bypass,
                AtomEnum::CARDINAL, &[2])?.check()?;
            crate::diag_log::info("设置窗口：请求合成器 bypass（_NET_WM_BYPASS_COMPOSITOR=2）");
        }
        let modern=app.settings_ui.modern;
        if modern {
            let motif=atom(b"_MOTIF_WM_HINTS")?;
            x11.conn.change_property32(PropMode::REPLACE,id,motif,motif,&[2,0,0,0,0])?.check()?;
        }
        let iconify=atom(b"WM_CHANGE_STATE")?;
        let moveresize=atom(b"_NET_WM_MOVERESIZE")?;
        let maximize=[atom(b"_NET_WM_STATE_MAXIMIZED_HORZ")?,atom(b"_NET_WM_STATE_MAXIMIZED_VERT")?];
        let shaped = modern && x11.shape_available();
        let window = Self {
            x11, id, gc, size: Cell::new((width as u16, height as u16)), scale,
            title: Cell::new(app.settings_ui.title()), net_name, utf8,
            protocols, delete, wm_state, net_wm_state, hidden, depth, dirty: Cell::new(true),
            iconify,moveresize,maximize,modern,maximized:Cell::new(false),preview:Cell::new(false),chrome:RefCell::default(),
            shaped, mapped: Cell::new(false), halo: Cell::new(None), dumped: Cell::new(false),
            frame: RefCell::new(None),
        };
        window.update_shape()?;
        window.x11.conn.map_window(id)?.check()?;
        window.x11.conn.flush()?;
        Ok(window)
    }

    fn update_shape(&self) -> XResult<()> {
        if !self.shaped { return Ok(()); }
        let conn = &self.x11.conn;
        if self.maximized.get() {
            shape::mask(conn, shape::SO::SET, shape::SK::BOUNDING, self.id, 0, 0, x11rb::NONE)?;
        } else {
            let (w, h) = self.size.get();
            let mut rects = Vec::new();
            layout::corners::bands(w.into(), h.into(), self.scale as f32, |r| {
                rects.push(xproto::Rectangle {
                    x: r.x as i16, y: r.y as i16, width: r.w as u16, height: r.h as u16,
                });
            });
            shape::rectangles(conn, shape::SO::SET, shape::SK::BOUNDING,
                xproto::ClipOrdering::UNSORTED, self.id, 0, 0, &rects)?;
        }
        Ok(())
    }

    fn send_to_manager(&self,code:Atom,data:[u32;5]){
        let event=ClientMessageEvent::new(32,self.id,code,data);
        let _=self.x11.conn.send_event(false,self.x11.root,
            EventMask::SUBSTRUCTURE_REDIRECT|EventMask::SUBSTRUCTURE_NOTIFY,event);
        let _=self.x11.conn.flush();
    }

    fn toggle_maximize(&self){
        self.send_to_manager(self.net_wm_state,[2,self.maximize[0],self.maximize[1],1,0]);
    }

    fn frame_press(&self,x:i32,y:i32,rx:i16,ry:i16)->bool{
        let (w,h)=self.logical_size();
        let edge=|v:i32,n:i32|if self.maximized.get(){0}else if v<4{-1}else if v>=n-4{1}else{0};
        let direction=match (edge(x,w),edge(y,h)){
            (-1,-1)=>0,(0,-1)=>1,(1,-1)=>2,(1,0)=>3,(1,1)=>4,(0,1)=>5,(-1,1)=>6,(-1,0)=>7,
            _=>match self.chrome.borrow_mut().title(x,y){
                Some(true)=>{self.toggle_maximize();return true;}
                Some(false)=>8,
                None=>return false,
            }
        };
        let _=self.x11.conn.ungrab_pointer(x11rb::CURRENT_TIME);
        self.send_to_manager(self.moveresize,[rx as u32,ry as u32,direction,1,1]);
        true
    }

    fn set_preview(&self,active:bool){
        if self.preview.replace(active)==active{return}
        if active{
            self.hide_halo();
            let _=self.x11.conn.unmap_window(self.id);
            let _=self.x11.conn.flush();
        }else{
            self.dirty.set(true);
            self.raise();
        }
    }

    /// Minimised/withdrawn classic settings behave like a closed window: while the
    /// native window exists the overlay deliberately refuses all input, so an
    /// iconified window would leave the sidebar permanently unusable.
    fn is_iconified(&self) -> bool {
        let iconic = || -> Option<u32> {
            let reply = xproto::get_property(&self.x11.conn, false, self.id,
                self.wm_state, AtomEnum::ANY, 0, 2).ok()?.reply().ok()?;
            let state = reply.value32()?.next();
            state
        };
        if iconic() == Some(3) { // IconicState
            return true;
        }
        let hidden = || -> Option<bool> {
            let reply = xproto::get_property(&self.x11.conn, false, self.id,
                self.net_wm_state, AtomEnum::ATOM, 0, 16).ok()?.reply().ok()?;
            let hidden = reply.value32()?.any(|atom| atom == self.hidden);
            Some(hidden)
        };
        hidden() == Some(true)
    }

    fn dump_settings_png(pm: &Pixmap, path: &str) {
        let mut rgba = Vec::with_capacity(pm.data().len());
        for px in pm.pixels() {
            let alpha = u32::from(px.alpha());
            let un = |c: u8| {
                if alpha == 0 { return 0; }
                ((u32::from(c) * 255 + alpha / 2).checked_div(alpha).unwrap_or(0)).min(255) as u8
            };
            rgba.extend_from_slice(&[un(px.red()), un(px.green()), un(px.blue()), px.alpha()]);
        }
        if let Some(img) = image::RgbaImage::from_raw(pm.width(), pm.height(), rgba) {
            match img.save(path) {
                Ok(()) => crate::diag_log::info(&format!("设置窗口画面已导出：{path}")),
                Err(error) => crate::diag_log::warn(&format!("导出设置窗口失败：{error}")),
            }
        }
    }

    fn raise(&self) {
        if self.modern && !self.preview.get(){let _=self.x11.conn.map_window(self.id);}
        let _ = self.x11.conn.configure_window(self.id, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        let event = ClientMessageEvent::new(32, self.id, self.x11.net_active_window, [1, 0, 0, 0, 0]);
        let _ = self.x11.conn.send_event(false, self.x11.root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, event);
        let _ = self.x11.conn.flush();
    }

    fn logical(&self, pixels: i16) -> i32 {
        (f64::from(pixels) / self.scale).floor() as i32
    }

    fn logical_size(&self) -> (i32, i32) {
        let (width, height) = self.size.get();
        let logical = |size| (f64::from(size) / self.scale).round().max(1.0) as i32;
        (logical(width), logical(height))
    }

    fn paint(&self, rt: &Rt, app: &App) {
        if !self.dirty.replace(false) {
            return;
        }
        self.chrome.borrow_mut().update(app);
        let title = app.settings_ui.title();
        if self.title.replace(title) != title {
            let _ = self.x11.conn.change_property8(PropMode::REPLACE, self.id, self.net_name,
                self.utf8, title.as_bytes());
        }
        let (width, height) = self.size.get();
        if !crate::app::valid_geometry(i32::from(width), i32::from(height), 1.0) {
            return;
        }
        let mut cache = self.frame.borrow_mut();
        let resize = cache.as_ref().is_none_or(|frame|
            frame.width() != u32::from(width) || frame.height() != u32::from(height));
        if resize { *cache = Pixmap::new(width.into(), height.into()); }
        let Some(frame) = cache.as_mut() else { return };
        ui::draw_settings_client(app, &rt.fonts, rt.icon.as_ref(), frame, self.scale as f32);
        if !self.dumped.replace(true) {
            if let Some(path) = std::env::var_os("SIDERA_DUMP_SETTINGS") {
                Self::dump_settings_png(frame, &path.to_string_lossy());
            }
        }
        let _ = self.upload(self.id, self.gc, frame, self.depth);
        if let Err(error) = self.paint_halo(app, width, height) {
            self.hide_halo();
            log::warn!("无法绘制设置窗口外侧波纹：{error}");
        }
    }

    fn upload(&self, id: u32, gc: Gcontext, frame: &Pixmap, depth: u8) -> XResult<()> {
        // Respect the server's request limit for both window and decoration.
        let (width, height) = (frame.width(), frame.height());
        let limit = self.x11.conn.maximum_request_bytes().saturating_sub(64);
        let rows = (limit / (width as usize * 4)).max(1);
        if rows >= height as usize {
            return self.x11.put_pixmap_depth(id, gc, frame, 0, 0, depth);
        }
        for y in (0..height).step_by(rows) {
            let lines = (height - y).min(rows as u32);
            let rect = IntRect::from_xywh(0, y as i32, width, lines).unwrap();
            if let Some(strip) = frame.clone_rect(rect) {
                self.x11.put_pixmap_depth(id, gc, &strip, 0, y as i32, depth)?;
            }
        }
        Ok(())
    }

    fn hide_halo(&self) {
        if let Some((id, gc)) = self.halo.take() {
            let _ = self.x11.conn.free_gc(gc);
            self.x11.destroy_window(id);
        }
    }

    fn supports_halo(&self) -> bool {
        // Rootless XWayland is composited by Wayland even on desktops that
        // do not advertise an X11 compositing manager selection.
        self.x11.argb_depth == 32 && (self.x11.is_xwayland || self.x11.has_compositor())
            && (self.shaped || self.x11.shape_available())
    }

    // The settings client stays opaque. Only the temporary decoration uses
    // ARGB. Give it an empty input shape before mapping it, even on XWayland.
    fn paint_halo(&self, app: &App, width: u16, height: u16) -> XResult<()> {
        if !self.mapped.get() || self.preview.get() || self.maximized.get()
            || !app.settings_ui.ripple.active() || !self.supports_halo() {
            self.hide_halo();
            return Ok(());
        }
        let Some((pm, pad)) = ui::ripple::settings_window_halo(app, width.into(), height.into(), self.scale as f32) else {
            self.hide_halo();
            return Ok(());
        };
        let conn = &self.x11.conn;
        let pos = conn.translate_coordinates(self.id, self.x11.root, 0, 0)?.reply()?;
        let (x, y) = (i32::from(pos.dst_x) - pad, i32::from(pos.dst_y) - pad);
        let (id, gc) = match self.halo.get() {
            Some((id, gc)) => {
                conn.configure_window(id, &ConfigureWindowAux::new().x(x).y(y)
                    .width(pm.width()).height(pm.height()))?;
                (id, gc)
            }
            None => {
                let (id, gc) = (conn.generate_id()?, conn.generate_id()?);
                conn.create_window(32, id, self.x11.root, x as i16, y as i16,
                    pm.width().try_into()?, pm.height().try_into()?, 0, WindowClass::INPUT_OUTPUT,
                    self.x11.argb_visual, &CreateWindowAux::new().background_pixel(0)
                        .border_pixel(0).colormap(self.x11.cmap).override_redirect(1u32))?.check()?;
                conn.create_gc(gc, id, &CreateGCAux::new())?;
                self.halo.set(Some((id, gc)));
                self.x11.set_input_shape(id, &[], false)?;
                conn.change_property32(PropMode::REPLACE, id, AtomEnum::WM_TRANSIENT_FOR,
                    AtomEnum::WINDOW, &[self.id])?;
                conn.map_window(id)?;
                (id, gc)
            }
        };
        self.upload(id, gc, &pm, 32)
    }

    fn events(&self) -> XResult<Vec<WindowEvent>> {
        use WindowEvent::*;
        let mut events = Vec::new();
        let previous = (self.size.get(), self.maximized.get());
        for _ in 0..128 {
            let Some(event) = self.x11.conn.poll_for_event()? else { break };
            let event = match event {
                Event::ClientMessage(event) if event.type_ == self.protocols
                    && event.data.as_data32()[0] == self.delete => Close,
                Event::DestroyNotify(_) => Close,
                // Iconify/withdraw is reported as UnmapNotify plus a WM_STATE or
                // _NET_WM_STATE_HIDDEN update. Treat it as closing so the
                // overlay's input region is restored for the sidebar.
                Event::MapNotify(_) => {
                    self.mapped.set(true);
                    self.dirty.set(true);
                    continue;
                }
                Event::UnmapNotify(_) => {
                    self.mapped.set(false);
                    self.hide_halo();
                    if !self.modern && self.is_iconified() { Close } else { continue }
                }
                Event::PropertyNotify(event) if event.atom == self.wm_state
                    || event.atom == self.net_wm_state => {
                    if self.modern {
                        if self.preview.get() || event.atom!=self.net_wm_state {continue}
                        let reply=self.x11.conn.get_property(false,self.id,self.net_wm_state,AtomEnum::ATOM,0,32)?.reply()?;
                        let states:Vec<_>=reply.value32().into_iter().flatten().collect();
                        let maximized=self.maximize.iter().all(|atom|states.contains(atom));
                        if self.maximized.replace(maximized)==maximized{continue}
                        Resized
                    }else if self.is_iconified() {Close} else {continue}
                }
                Event::ConfigureNotify(event) => {
                    let size = (event.width, event.height);
                    if self.size.replace(size) == size { continue; }
                    self.dirty.set(true);
                    Resized
                }
                Event::Expose(_) => { self.dirty.set(true); continue; }
                Event::FocusOut(_) => FocusLost,
                Event::KeyPress(event) => {
                    let nav=if self.modern{
                        crate::settings_input::navigation_key(u32::from(event.detail).saturating_sub(8),u16::from(event.state).into())
                    }else{None};
                    let Some(key)=nav.or_else(||self.x11.text_key(event.detail,event.state)) else {continue};
                    Key(key)
                }
                Event::ButtonPress(event) => {
                    let (x, y) = (self.logical(event.event_x), self.logical(event.event_y));
                    match event.detail {
                        1 if self.modern && self.frame_press(x,y,event.root_x,event.root_y)=>continue,
                        1 => Press(x, y),
                        4 => Scroll(x, y, -1.0),
                        5 => Scroll(x, y, 1.0),
                        _ => continue,
                    }
                }
                Event::ButtonRelease(event) if event.detail == 1 =>
                    Release(self.logical(event.event_x), self.logical(event.event_y)),
                Event::MotionNotify(event) =>
                    Motion(self.logical(event.event_x), self.logical(event.event_y)),
                Event::LeaveNotify(_) => Motion(-1, -1),
                _ => continue,
            };
            let closing = matches!(event, Close);
            events.push(event);
            if closing { break; }
        }
        if previous != (self.size.get(), self.maximized.get()) && !matches!(events.last(), Some(Close)) {
            self.update_shape()?;
        }
        Ok(events)
    }
}

fn finish_gesture(rt: &Rt, app: &mut App, ip: &mut Ip) {
    if app.settings_ui.modern { crate::settings_input::cancel_gesture(rt, app); }
    if ip.slider.take().is_some() {
        crate::app::save_settings(app);
    }
    ip.pending_ui = None;
    ip.panel_scroll = None;
    ip.picker_drag = None;
    app.press = None;
}

pub(crate) fn close(rt: &Rt, app: &mut App, ip: &mut Ip) {
    if app.settings_ui.window.take().is_none() {
        return;
    }
    finish_gesture(rt, app, ip);
    *app.settings_ui.fluent=Default::default();
    app.settings_ui.modern = false;
    app.settings_open = false;
    app.process_block_open = false;
    app.process_input_active = false;
    app.confirm_quit = false;
    app.show_diag = false;
    app.settings_ui.editor = None;
    app.settings_ui.picker = None;
    app.settings_ui.dialog = None;
    app.settings_ui.closing_at = 0;
    app.settings_ui.overlay_closing_at = 0;
    crate::apply_input_shape(rt, app);
    rt.redraw_full(app);
}

/// Returns true when a settings window supplied input to this display's App.
pub(crate) fn poll(rt: &Rt, app: &mut App, ip: &mut Ip, wps: Option<&WpsBridge>) -> bool {
    let Some(window) = app.settings_ui.window.clone() else { return false };
    let events = match window.events() {
        Ok(events) => events,
        Err(error) => {
            log::warn!("设置窗口连接已断开：{error}");
            close(rt, app, ip);
            return false;
        }
    };
    let mut input = false;
    for event in events {
        if app.settings_ui.fluent.position.is_some() && !matches!(event,WindowEvent::Close){continue;}
        match event {
            WindowEvent::Close => {
                close(rt, app, ip);
                break;
            }
            WindowEvent::Resized => {
                finish_gesture(rt, app, ip);
                if app.settings_ui.modern{
                    let compact=layout::Frame::new(app).compact;
                    let u=&mut app.settings_ui.fluent;
                    u.maximized=window.maximized();
                    u.menu=None;
                    if !compact{u.set_drawer(false);}
                    window.invalidate();
                    continue;
                }
                app.settings_page=ui::settings_layout(app).page;
                if app.settings_ui.editor.as_ref().is_some_and(|editor|
                    crate::value_input::target_rect(app, editor.target).is_none()) {
                    app.settings_ui.editor = None;
                }
                if app.process_input_active && !ui::process_block_controls(app).iter()
                    .any(|(hit, _)| *hit == ui::ProcessHit::Input) {
                    app.process_input_active = false;
                }
                window.invalidate();
            }
            WindowEvent::FocusLost => {
                if app.settings_ui.modern {
                    app.settings_ui.fluent.menu=None;
                    app.settings_ui.fluent.focused=None;
                }
                finish_gesture(rt, app, ip);
                window.invalidate();
            }
            WindowEvent::Key(key) => input |= crate::text_input_key(rt, app, key),
            WindowEvent::Press(x, y) => {
                crate::on_press(rt, app, ip, wps, x, y, 1);
                input = true;
            }
            WindowEvent::Release(x, y) => {
                crate::on_release(rt, app, ip, wps, x, y, 1);
                input = true;
            }
            WindowEvent::Motion(x, y) => {
                crate::on_motion(rt, app, ip, x, y);
                input = true;
            }
            WindowEvent::Scroll(x, y, pages) => crate::on_scroll(rt, app, ip, x, y, pages),
        }
    }
    // The frame flush paints once after input, animation and theme updates.
    input
}
