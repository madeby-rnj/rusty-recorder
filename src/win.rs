use super::*;
pub type Handle = isize;
mod wording;
pub use wording::Inline;
pub mod lens;
type Proc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;
#[repr(C)]
struct Class {
    style: u32,
    proc: Proc,
    extra: i32,
    win: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    brush: Handle,
    menu: usize,
    name: *const u16,
}
#[repr(C)]
#[derive(Default)]
pub struct Msg {
    pub hwnd: Handle,
    pub id: u32,
    pub w: usize,
    pub l: isize,
    time: u32,
    x: i32,
    y: i32,
    private: u32,
}
#[repr(C)]
#[derive(Default, Clone, Copy, PartialEq)]
pub struct Rect(pub i32, pub i32, pub i32, pub i32);
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(class: *const Class) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: usize,
    ) -> Handle;
    fn DefWindowProcW(h: Handle, id: u32, w: usize, l: isize) -> isize;
    fn SetCursor(cursor: Handle) -> Handle;
    fn SetWindowDisplayAffinity(h: Handle, affinity: u32) -> i32;
    fn GetWindowDisplayAffinity(h: Handle, affinity: *mut u32) -> i32;
    fn DrawIconEx(
        dc: Handle,
        x: i32,
        y: i32,
        icon: Handle,
        w: i32,
        h: i32,
        frame: u32,
        brush: Handle,
        flags: u32,
    ) -> i32;
    fn LoadIconW(instance: Handle, name: usize) -> Handle;
    fn LoadCursorW(instance: Handle, name: usize) -> Handle;
    fn AdjustWindowRect(rect: *mut Rect, style: u32, menu: i32) -> i32;
    pub fn GetMessageW(msg: *mut Msg, h: Handle, min: u32, max: u32) -> i32;
    pub fn DispatchMessageW(msg: *const Msg) -> isize;
    pub fn SetTimer(h: Handle, id: usize, ms: u32, proc: usize) -> usize;
    pub fn SetWindowTextW(h: Handle, s: *const u16) -> i32;
    pub fn MessageBoxW(h: Handle, msg: *const u16, title: *const u16, flags: u32) -> i32;
    pub fn GetDC(h: Handle) -> Handle;
    pub fn ReleaseDC(h: Handle, dc: Handle) -> i32;
    fn EnumWindows(callback: unsafe extern "system" fn(Handle, isize) -> i32, arg: isize) -> i32;
    pub fn IsWindowVisible(h: Handle) -> i32;
    pub fn IsIconic(h: Handle) -> i32;
    fn GetWindowTextW(h: Handle, out: *mut u16, n: i32) -> i32;
    pub fn GetWindowThreadProcessId(h: Handle, pid: *mut u32) -> u32;
    pub fn GetClientRect(h: Handle, r: *mut Rect) -> i32;
    fn PrintWindow(h: Handle, dc: Handle, flags: u32) -> i32;
    fn GetCursorPos(pt: *mut [i32; 2]) -> i32;
    pub fn ScreenToClient(h: Handle, pt: *mut [i32; 2]) -> i32;
    pub fn GetKeyState(key: i32) -> i16;
    pub fn GetForegroundWindow() -> Handle;
    pub fn SetForegroundWindow(h: Handle) -> i32;
    fn GetWindow(h: Handle, cmd: u32) -> Handle;
    fn PostQuitMessage(code: i32);
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: usize) -> Handle;
}
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(dc: Handle) -> Handle;
    pub fn CreateCompatibleBitmap(dc: Handle, w: i32, h: i32) -> Handle;
    pub fn DeleteDC(dc: Handle) -> i32;
    pub fn SelectObject(dc: Handle, obj: Handle) -> Handle;
    pub fn DeleteObject(obj: Handle) -> i32;
    pub fn StretchBlt(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: Handle,
        a: i32,
        b: i32,
        c: i32,
        d: i32,
        rop: u32,
    ) -> i32;
    pub fn SetStretchBltMode(dc: Handle, mode: i32) -> i32;

    pub fn CreateDIBSection(
        dc: Handle,
        info: *const i32,
        usage: u32,
        p: *mut *mut u32,
        file: Handle,
        offset: u32,
    ) -> Handle;
    pub fn GdiFlush() -> i32;
}
// Only the recorder's own top-level control windows are marked. Never apply this
// to the captured source or to the main editor window.
const EXCLUDE_FROM_CAPTURE: u32 = 0x11;

unsafe fn exclude_control_window(h: Handle) -> Result<(), String> {
    if h == 0 {
        return Err("No control window.".into());
    }
    if SetWindowDisplayAffinity(h, EXCLUDE_FROM_CAPTURE) == 0 {
        return Err(format!(
            "Capture exclusion failed. {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut applied = 0;
    if GetWindowDisplayAffinity(h, &mut applied) == 0 {
        return Err(format!(
            "Cannot verify capture exclusion. {}",
            std::io::Error::last_os_error()
        ));
    }
    if applied != EXCLUDE_FROM_CAPTURE {
        return Err(format!(
            "Windows returned capture mode {applied:#x} instead of 0x11."
        ));
    }
    Ok(())
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
// The editor owns this backing store on the UI thread.
pub static mut VIEW: Handle = 0;
unsafe extern "system" fn proc(h: Handle, id: u32, w: usize, l: isize) -> isize {
    match id {
        0x14 => {
            if VIEW != 0 && BACK.0 > 0 {
                present(h, w as Handle);
            } else {
                paint_base(h, w as Handle, 0x080809);
            }
            1
        }
        0x1a => {
            PostMessageW(h, 0x8009, 0, 0);
            0
        }
        0x2b if VIEW != 0 => {
            let draw = &*(l as *const DrawItem);
            let mut p = [0, 0];
            MapWindowPoints(draw.hwnd, h, &mut p, 1);
            BitBlt(
                draw.dc,
                0,
                0,
                draw.rect.2,
                draw.rect.3,
                VIEW,
                p[0],
                p[1],
                0xcc0020,
            );
            1
        }
        0x133 => wording::paint(w as Handle),
        0x111 if w & 0xffff == wording::FIELD => {
            wording::change(h, w >> 16, l);
            0
        }
        0x111 if l != 0 && w >> 16 == 0 => {
            PostMessageW(h, 0x8003, w, 0);
            0
        }
        0x83 if w != 0 => {
            if IsZoomed(h) != 0 {
                let dpi = GetDpiForWindow(h);
                let edge = GetSystemMetricsForDpi(32, dpi) + GetSystemMetricsForDpi(92, dpi);
                let r = &mut *(l as *mut Rect);
                r.0 += edge;
                r.1 += edge;
                r.2 -= edge;
                r.3 -= edge;
            }
            0
        }
        0x24 => {
            let a = l as *mut i32;
            *a.add(6) = 960;
            *a.add(7) = 620;
            0
        }
        0x2e0 => {
            let r = &*(l as *const Rect);
            SetWindowPos(h, 0, r.0, r.1, r.2 - r.0, r.3 - r.1, 0x14);
            0
        }
        0x84 => {
            let mut pt = [l as i16 as i32, (l >> 16) as i16 as i32];
            ScreenToClient(h, &mut pt);
            let (_, _, width, height) = viewport(h);
            let [x, y] = pt;
            if IsZoomed(h) == 0 {
                let col = if x < 6 {
                    0
                } else if x >= width - 6 {
                    2
                } else {
                    1
                };
                let row = if y < 6 {
                    0
                } else if y >= height - 6 {
                    2
                } else {
                    1
                };
                if row != 1 || col != 1 {
                    return [[13, 12, 14], [10, 1, 11], [16, 15, 17]][row][col];
                }
            }
            let u = x * WIDTH / width;
            let v = y * HEIGHT / height;
            if v < 56 && (u < 194 || (345..530).contains(&u)) {
                2
            } else {
                1
            }
        }
        0x318 if VIEW != 0 => {
            present(h, w as Handle);
            0
        }
        2 => {
            PostQuitMessage(0);
            0
        }
        0x10 => {
            PostMessageW(h, EDITOR_CLOSE, 0, 0);
            0
        }
        _ => DefWindowProcW(h, id, w, l),
    }
}
pub unsafe fn open() -> Handle {
    let name = wide("Rusty Recorder");
    let instance = GetModuleHandleW(0);
    let class = Class {
        style: 3,
        proc,
        extra: 0,
        win: 0,
        instance,
        icon: LoadIconW(instance, 1),
        cursor: LoadCursorW(0, 32512),
        brush: 0,
        menu: 0,
        name: name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 {
        return 0;
    }
    let style = 0x00cf0000;
    let mut r = Rect(0, 0, WIDTH, HEIGHT);
    AdjustWindowRect(&mut r, style, 0);
    CreateWindowExW(
        0,
        name.as_ptr(),
        name.as_ptr(),
        style,
        i32::MIN,
        i32::MIN,
        r.2 - r.0,
        r.3 - r.1,
        0,
        0,
        instance,
        0,
    )
}
mod target;
pub use target::*;
pub unsafe fn geometry(h: Handle, preset: Preset) -> Option<Rect> {
    let mut r = Rect::default();
    if IsIconic(h) != 0 || GetClientRect(h, &mut r) == 0 {
        return None;
    }
    fit_capture(r.2, r.3, preset)
}
fn fit_capture(w: i32, h: i32, preset: Preset) -> Option<Rect> {
    let (width, height) = preset.dims();
    if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
        return None;
    }
    let r = Rect(0, 0, w, h);
    let s = (width as f32 / r.2 as f32).min(height as f32 / r.3 as f32);
    let (w, b) = (
        (s * r.2 as f32).round() as i32,
        (s * r.3 as f32).round() as i32,
    );
    Some(Rect(
        (width as i32 - w) / 2,
        (height as i32 - b) / 2,
        r.2,
        r.3,
    ))
}
mod clicks;
unsafe fn pointer(target: Target, rect: Rect, preset: Preset) -> Option<Point> {
    let mut pt = [0; 2];
    if GetCursorPos(&mut pt) == 0 {
        return None;
    }
    map_point(target.local(pt)?, rect, preset)
}
fn map_point(pt: [i32; 2], Rect(x, y, w, b): Rect, preset: Preset) -> Option<Point> {
    let (width, height) = preset.dims();
    if !(0..w).contains(&pt[0]) || !(0..b).contains(&pt[1]) {
        return None;
    }
    Some((
        x as f32 + pt[0] as f32 * (width as i32 - 2 * x) as f32 / w as f32,
        y as f32 + pt[1] as f32 * (height as i32 - 2 * y) as f32 / b as f32,
    ))
}
// Capture the selected client only. Never fall back to copying screen pixels.
struct Surface {
    preset: Preset,
    a: Handle,
    b: Handle,
    bmp: Handle,
    dib: Handle,
    p: *mut u32,
    w: i32,
    h: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.a);
            DeleteDC(self.b);
            DeleteObject(self.bmp);
            DeleteObject(self.dib);
        }
    }
}
impl Surface {
    unsafe fn new(w: i32, h: i32, preset: Preset) -> Option<Self> {
        let (width, height) = preset.dims();
        let info = [
            40,
            width as i32,
            -(height as i32),
            0x200001,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        let screen = GetDC(0);
        if screen == 0 {
            return None;
        }
        let mut p = std::ptr::null_mut();
        let s = Self {
            preset,
            a: CreateCompatibleDC(screen),
            b: CreateCompatibleDC(screen),
            bmp: CreateCompatibleBitmap(screen, w, h),
            dib: CreateDIBSection(screen, info.as_ptr(), 0, &mut p, 0, 0),
            p,
            w,
            h,
        };
        ReleaseDC(0, screen);
        if s.a == 0 || s.b == 0 || s.bmp == 0 || s.dib == 0 || p.is_null() {
            return None;
        }
        SelectObject(s.a, s.bmp);
        SelectObject(s.b, s.dib);
        std::ptr::write_bytes(p, 0, width * height);
        SetStretchBltMode(s.b, 3);
        Some(s)
    }
    unsafe fn read(&mut self, hwnd: Handle, x: i32, y: i32) -> Option<&[u32]> {
        let (width, height) = self.preset.dims();
        let exact = self.w == width as i32 && self.h == height as i32;
        if PrintWindow(hwnd, if exact { self.b } else { self.a }, 3) == 0 {
            return None;
        }
        if !exact
            && StretchBlt(
                self.b,
                x,
                y,
                width as i32 - 2 * x,
                height as i32 - 2 * y,
                self.a,
                0,
                0,
                self.w,
                self.h,
                0xcc0020,
            ) == 0
        {
            return None;
        }
        GdiFlush();
        Some(std::slice::from_raw_parts(self.p, width * height))
    }
}
#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
    fn timeEndPeriod(ms: u32) -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn GetWindowDpiAwarenessContext(h: Handle) -> isize;
    fn SetThreadDpiAwarenessContext(c: isize) -> isize;
    pub fn SetProcessDpiAwarenessContext(context: isize) -> i32;
}
pub struct Sample {
    pub frames: cache::Frames,
    pub fresh: bool,
    pub changed: bool,
    pub gpu: bool,
}
pub struct Worker {
    clicks: Option<Result<clicks::Log, String>>,
    pub rx: Receiver<Result<Sample, String>>,
    cancel: Arc<std::sync::atomic::AtomicBool>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel()
    }
}
impl Worker {
    pub fn drain_clicks(&mut self, out: &mut Vec<(usize, Point)>) -> Result<(), String> {
        match self.clicks.as_mut() {
            Some(Ok(log)) => log.flush(out),
            Some(Err(_)) => Err(self.clicks.take().unwrap().err().unwrap()),
            None => Ok(()),
        }
    }
    pub fn cancel(&self) {
        if let Some(Ok(log)) = &self.clicks {
            log.stop();
        }
        self.cancel
            .store(true, std::sync::atomic::Ordering::Release);
    }
}
pub fn record(
    src: Source,
    start: Instant,
    preset: Preset,
    folder: storage::Scratch,
    smooth: bool,
) -> Worker {
    let step = preset.step();
    use std::{
        sync::atomic::{AtomicBool, Ordering},
        time::Duration,
    };
    let (tx, rx) = mpsc::sync_channel(120);
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let snap = Arc::new(AtomicBool::new(false));
    let clicks = Some(clicks::Log::start(
        &folder,
        src.target,
        start,
        preset,
        snap.clone(),
    ));
    std::thread::spawn(move || unsafe {
        let timer = timeBeginPeriod(1) == 0;
        let run = || -> Result<(), String> {
            let mut cache = cache::Cache::capture(&folder, preset).map_err(|e| e.to_string())?;
            let target = src.target;
            target.geometry(preset)?;
            let mut gpu = match wgc::Capture::new(target, preset) {
                Ok(c) => Some(c),
                Err(hr) => {
                    let hwnd=target.window().ok_or_else(||format!("Display capture could not start (0x{hr:08X}). Check your selected monitor."))?;
                    SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd));
                    None
                }
            };
            let mut surface: Option<Surface> = None;
            let mut next = 0;
            let mut previous = None;
            let mut previous_picture = None;
            while !flag.load(Ordering::Acquire) {
                let wait = Duration::from_secs_f64(next as f64 / FPS as f64)
                    .saturating_sub(start.elapsed());
                if !wait.is_zero() {
                    std::thread::sleep(wait);
                }
                let index = clock(start) / step * step;
                if flag.load(Ordering::Acquire) {
                    break;
                }
                cache
                    .check_space(index)
                    .map_err(|e| format!("Capture storage error. {e}"))?;
                let rect = target.geometry(preset)?;
                if let Some(g) = gpu.as_mut() {
                    let mut result = g.poll(target, rect, step);
                    for _ in 0..3 {
                        if result != Ok(false) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(1));
                        result = g.poll(target, rect, step);
                    }
                    match result {
                        Ok(true) => {
                            g.last = Some(Arc::new(
                                cache.store(g.pixels()).map_err(|e| e.to_string())?,
                            ))
                        }
                        Ok(false) if g.last.is_some() => {}
                        Ok(false) if index < FPS => {
                            std::thread::sleep(Duration::from_millis(2));
                            continue;
                        }
                        _ => {
                            gpu = None;
                            let hwnd = target.window().ok_or(
                                "Display capture interrupted. Check your selected monitor.",
                            )?;
                            SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd));
                            continue;
                        }
                    }
                }
                let Rect(x, y, w, h) = rect;
                if gpu.is_none() && surface.as_ref().is_none_or(|s| s.w != w || s.h != h) {
                    surface = Surface::new(w, h, preset);
                }
                let mouse = pointer(target, Rect(x, y, w, h), preset);
                let clicked = snap.swap(false, Ordering::AcqRel);
                let picture = if let Some(g) = &gpu {
                    g.last.as_ref().unwrap().clone()
                } else {
                    let pixels = surface
                        .as_mut()
                        .and_then(|s| s.read(target.window()?, x, y))
                        .ok_or("Window capture failed")?;
                    Arc::new(
                        cache
                            .store(pixels)
                            .map_err(|e| format!("Local cache error: {e}"))?,
                    )
                };
                let cursor = match (previous, mouse) {
                    (Some((a, b)), Some((x, y))) if smooth && !clicked => {
                        Some((a * 0.72 + x * 0.28, b * 0.72 + y * 0.28))
                    }
                    _ => mouse,
                };
                previous = cursor;
                let frames = cache
                    .append(&picture, index, step, cursor)
                    .map_err(|e| format!("Capture index error. {e}"))?;
                let fresh = previous_picture
                    .as_ref()
                    .is_none_or(|p| !Arc::ptr_eq(p, &picture));
                let changed = fresh && picture.changed;
                previous_picture = Some(picture);
                if tx
                    .send(Ok(Sample {
                        gpu: gpu.is_some(),
                        frames,
                        fresh,
                        changed,
                    }))
                    .is_err()
                {
                    break;
                }
                next = index + step;
            }
            Ok(())
        };
        if let Err(e) = run() {
            let _ = tx.send(Err(e));
        }
        if timer {
            timeEndPeriod(1);
        }
    });
    Worker { rx, cancel, clicks }
}

#[link(name = "user32")]
extern "system" {
    pub fn GetCapture() -> Handle;
    pub fn SetCapture(h: Handle) -> Handle;
    pub fn ReleaseCapture() -> i32;
    pub fn ShowWindow(h: Handle, n: i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn BitBlt(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: Handle,
        a: i32,
        b: i32,
        rop: u32,
    ) -> i32;
}
#[link(name = "user32")]
extern "system" {
    pub fn IsZoomed(h: Handle) -> i32;
    pub fn PostMessageW(h: Handle, id: u32, w: usize, l: isize) -> i32;
    fn GetSystemMetricsForDpi(index: i32, dpi: u32) -> i32;
    fn GetDpiForWindow(h: Handle) -> u32;
    fn SetWindowPos(
        h: Handle,
        after: Handle,
        x: i32,
        y: i32,
        w: i32,
        height: i32,
        flags: u32,
    ) -> i32;
}
static mut BACK: (i32, i32, Handle) = (0, 0, 0);
pub unsafe fn viewport(h: Handle) -> (i32, i32, i32, i32) {
    let mut r = Rect::default();
    GetClientRect(h, &mut r);
    (0, 0, r.2.max(1), r.3.max(1))
}
pub unsafe fn buffer(screen: Handle, w: i32, h: i32) -> Handle {
    if VIEW == 0 {
        VIEW = CreateCompatibleDC(screen);
    }
    if BACK.0 != w || BACK.1 != h {
        let bmp = CreateCompatibleBitmap(screen, w, h);
        if bmp == 0 {
            return 0;
        }
        SelectObject(VIEW, bmp);
        if BACK.2 != 0 {
            DeleteObject(BACK.2);
        }
        BACK = (w, h, bmp);
    }
    VIEW
}
pub unsafe fn draw_logo(dc: Handle, sx: f32, sy: f32) {
    draw_brand(dc, sx, sy, 29., 28., 32.);
}
pub unsafe fn draw_brand(dc: Handle, sx: f32, sy: f32, x: f32, y: f32, edge: f32) {
    let size = (edge * sx.min(sy)).round() as i32;
    DrawIconEx(
        dc,
        (x * sx) as i32 - size / 2,
        (y * sy) as i32 - size / 2,
        LoadIconW(GetModuleHandleW(0), 1),
        size,
        size,
        0,
        0,
        3,
    );
}
pub unsafe fn present(_h: Handle, d: Handle) {
    BitBlt(d, 0, 0, BACK.0, BACK.1, VIEW, 0, 0, 0xcc0020);
}

#[link(name = "user32")]
extern "system" {
    pub fn DestroyWindow(h: Handle) -> i32;

    pub fn RegisterHotKey(h: Handle, id: i32, mods: u32, key: u32) -> i32;
    pub fn UnregisterHotKey(h: Handle, id: i32) -> i32;
}
mod live_menu;
mod placement;
pub use live_menu::{AudioChoice, Choice};
#[derive(Default)]
pub struct Bar {
    pub lens: lens::Lens,
    elapsed: Option<u64>,
    pub failure: String,
    pub grip: Handle,
    pub timer: Handle,
    pub delay: live_menu::Delay,
    counter: Handle,
    menu: Option<live_menu::Picker>,
    notice: Option<(Handle, Instant)>,
    starting_notice: bool,
    pub sound: [Handle; 2],
    pub webcam: Handle,
    pub devices: [Option<audio::Endpoint>; 2],
    size: (i32, i32),
    anchor: Option<Point>,
    previous: Option<Rect>,
    pub dismiss: Handle,
    tip: Handle,
    tip_for: Handle,
    tip_since: Option<Instant>,
    hot: Handle,
    pub root: Handle,
    pub source: Handle,
    pub record: Handle,
    pub home: Handle,
}
#[link(name = "user32")]
extern "system" {
    fn GetWindowRect(h: Handle, r: *mut Rect) -> i32;
    fn EnableWindow(h: Handle, on: i32) -> i32;
}
impl Bar {
    pub unsafe fn elapsed(&mut self, seconds: u64) {
        if self.record == 0 || self.elapsed == Some(seconds) {
            return;
        }
        self.elapsed = Some(seconds);
        let value = polish::elapsed(seconds);
        SetWindowTextW(self.record, wide(&format!("Stop • {value}")).as_ptr());
        InvalidateRect(self.record, 0, 0);
    }
    pub unsafe fn spotlight(&self, control: isize) {
        if self.root == 0 {
            return;
        }
        SetWindowLongPtrW(self.root, -21, control);
        for v in self.controls() {
            InvalidateRect(v, 0, 0);
        }
    }
    pub unsafe fn close(&mut self) {
        if self.root != 0 {
            self.lens.stop();
            self.hide_countdown();
            self.clear_popups();
            self.end_move();
            let mut rect = Rect::default();
            let previous = (GetWindowRect(self.root, &mut rect) != 0).then_some(rect);
            DestroyWindow(self.root);
            *self = Self {
                previous,
                delay: self.delay,
                ..Self::default()
            };
        }
    }
    unsafe fn create(&mut self, h: Handle) -> Result<(), String> {
        let Some(Rect(x, y, r, b)) = Self::initial(h, self.previous) else {
            return Err("Unable to locate the monitor work area.".into());
        };
        let instance = GetModuleHandleW(0);
        let name = wide("RustyRecorderBar");
        static CLASS: std::sync::Once = std::sync::Once::new();
        CLASS.call_once(|| {
            let class = Class {
                style: 3,
                proc: bar_proc,
                extra: 0,
                win: 0,
                instance,
                icon: LoadIconW(instance, 1),
                cursor: LoadCursorW(0, 32512),
                brush: CreateSolidBrush(0x1d1919),
                menu: 0,
                name: name.as_ptr(),
            };
            RegisterClassW(&class);
        });

        self.root = CreateWindowExW(
            0x88,
            name.as_ptr(),
            wide("Rusty Recorder • Mini bar").as_ptr(),
            0x82000000,
            x,
            y,
            r - x,
            b - y,
            0,
            0,
            instance,
            0,
        );
        if self.root == 0 {
            return Err(format!(
                "Window creation failed. {}",
                std::io::Error::last_os_error()
            ));
        }
        let button = |id| {
            CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("").as_ptr(),
                if id == 5 { 0x5000000b } else { 0x5001000b },
                0,
                0,
                1,
                1,
                self.root,
                id,
                instance,
                0,
            )
        };
        self.grip = button(5);
        self.timer = button(8);
        self.sound = [button(6), button(7)];
        self.webcam = button(9);
        self.home = button(1);
        self.source = button(2);
        self.record = button(3);
        self.dismiss = button(4);
        if self.grip == 0 || self.controls().contains(&0) {
            return Err("A mini bar control could not be created.".into());
        }
        SetWindowTextW(self.grip, wide("Drag to move mini bar").as_ptr());
        SetWindowTextW(self.home, wide("Home").as_ptr());
        self.layout(None);
        Ok(())
    }
    pub unsafe fn show(&mut self, h: Handle, source: Option<&Source>, active: bool) -> bool {
        self.failure.clear();
        self.clear_popups();
        let created = if self.root == 0 {
            self.create(h)
        } else {
            Ok(())
        };
        if let Err(reason) = created
            .and_then(|_| exclude_control_window(self.root))
            .and_then(|_| self.lens.check())
        {
            self.close();
            self.failure = format!("Mini bar unavailable. {reason}");
            if IsIconic(h) != 0 {
                ShowWindow(h, 9);
            }
            return false;
        }
        self.elapsed = None;
        self.set_state(source, active);
        reveal(self.root, if active { 4 } else { 5 });
        if !active {
            SetForegroundWindow(self.root);
        }
        true
    }
    unsafe fn set_state(&mut self, source: Option<&Source>, active: bool) {
        SetWindowTextW(
            self.dismiss,
            wide(if active {
                "Stop and return to editor"
            } else {
                "Close mini bar"
            })
            .as_ptr(),
        );
        self.update_delay();
        EnableWindow(self.timer, (!active) as i32);
        EnableWindow(self.webcam, (!active) as i32);
        self.sync_webcam();
        for i in 0..2 {
            self.set_audio(i, false);
            EnableWindow(self.sound[i], 1);
        }
        let name = source
            .map_or("Choose source", |s| s.name.as_str())
            .chars()
            .take(64)
            .collect::<String>();
        SetWindowLongPtrW(
            self.source,
            -21,
            source.is_some_and(|v| v.target.window().is_none()) as isize,
        );
        SetWindowTextW(self.source, wide(&name).as_ptr());
        EnableWindow(self.source, (!active) as i32);
        SetWindowTextW(
            self.record,
            wide(if active { "Stop • REC" } else { "● Record" }).as_ptr(),
        );
        EnableWindow(self.record, source.is_some() as i32);

        self.tip_for = -1;
        for v in self.controls() {
            InvalidateRect(v, 0, 0);
        }
    }
}
pub unsafe fn razor_cursor() {
    SetCursor(LoadCursorW(0, 32515));
}
pub unsafe fn pan_cursor() {
    SetCursor(LoadCursorW(0, 32646));
}
pub unsafe fn crop_cursor(id: usize) {
    SetCursor(LoadCursorW(
        0,
        [
            32644, 32645, 32644, 32645, 32642, 32643, 32642, 32643, 32646,
        ][id - 5160],
    ));
}
pub unsafe fn trim_cursor(active: bool) {
    SetCursor(LoadCursorW(0, if active { 32644 } else { 32512 }));
}
#[repr(C)]
struct DrawItem {
    kind: u32,
    id: u32,
    item: u32,
    action: u32,
    state: u32,
    hwnd: Handle,
    dc: Handle,
    rect: Rect,
    data: usize,
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(x: i32, y: i32, w: i32, h: i32, a: i32, b: i32) -> Handle;
    fn CreateSolidBrush(color: u32) -> Handle;
}
#[link(name = "user32")]
extern "system" {
    fn SetWindowRgn(h: Handle, r: Handle, paint: i32) -> i32;
    fn GetFocus() -> Handle;
    pub fn SetFocus(h: Handle) -> Handle;
    fn IsWindowEnabled(h: Handle) -> i32;
    fn InvalidateRect(h: Handle, r: usize, erase: i32) -> i32;
}
unsafe fn hovered(h: Handle) -> bool {
    let mut p = [0; 2];
    let mut r = Rect::default();
    GetCursorPos(&mut p) != 0
        && GetWindowRect(h, &mut r) != 0
        && (r.0..r.2).contains(&p[0])
        && (r.1..r.3).contains(&p[1])
}
unsafe extern "system" fn bar_proc(h: Handle, id: u32, w: usize, l: isize) -> isize {
    if let Some(answer) = overlay_background(h, id, w) {
        return answer;
    }
    if matches!(id, 0x2e0 | 0x7e | 0x1a) {
        PostMessageW(h, 0x8004, 0, 0);
        return 0;
    }
    if id == 0x10 {
        PostMessageW(h, 0x8002, 0, 0);
        return 0;
    }
    if id != 0x2b {
        return DefWindowProcW(h, id, w, l);
    }
    let item = &*(l as *const DrawItem);
    let Some(mut d) = canvas::Canvas::new() else {
        return 0;
    };
    let Rect(_, _, width, height) = item.rect;
    if !d.begin(item.dc, width, height) {
        return 0;
    }
    let u = height as f32 / 52.;
    d.unit = u;
    d.sx = u;
    d.sy = u;
    let right = (width as f32 / u).round() as i32;
    let mut buf = [0; 128];
    let n = GetWindowTextW(item.hwnd, buf.as_mut_ptr(), 128);
    let title = String::from_utf16_lossy(&buf[..n as usize]);
    let enabled = IsWindowEnabled(item.hwnd) != 0;
    let hot = enabled && hovered(item.hwnd);
    let focus = GetFocus() == item.hwnd || GetWindowLongPtrW(h, -21) == item.id as isize;
    let bg = 0x19191d;
    let fg = if enabled { 0xf5f5f7 } else { 0x93939f };
    d.box_at(Rect(0, 0, right + 2, 53), bg, 0);
    if focus {
        d.box_at(Rect(3, 5, right - 3, 47), 0x61b3ff, 12);
    }
    let live = IsWindowEnabled(GetDlgItem(h, 2)) == 0;
    let fill = if item.id == 3 && enabled {
        match (live, hot) {
            (true, _) => locale::button_fill(locale::DANGER, hot as u8 as f32),
            (false, true) => 0x42303a,
            _ => 0x30242b,
        }
    } else if hot {
        0x36363e
    } else {
        bg
    };
    d.box_at(Rect(5, 7, right - 5, 45), fill, 10);
    let fg = if item.id == 3 && enabled && live {
        locale::ON_DANGER
    } else {
        fg
    };
    let mid = right as f32 * 0.5;
    match item.id {
        5 => {
            if locale::christmas() {
                polish::star(&d, mid, 11., 4.);
            }
            for y in [19., 26., 33.] {
                for x in [mid - 2., mid + 4.] {
                    d.circle(x, y, 1.75, if hot { 0x61b3ff } else { 0xa1a4af }, 0.);
                }
            }
        }
        1 => {
            d.stroke(&[(mid - 9., 26.), (mid, 18.), (mid + 9., 26.)], 1.7, fg);
            d.stroke(
                &[
                    (mid - 7., 25.),
                    (mid - 7., 34.),
                    (mid - 2., 34.),
                    (mid - 2., 28.),
                    (mid + 2., 28.),
                    (mid + 2., 34.),
                    (mid + 7., 34.),
                    (mid + 7., 25.),
                ],
                1.7,
                fg,
            );
            d.box_at(Rect(right - 1, 15, right, 37), 0x404046, 0);
        }
        2 => {
            d.stroke(
                &[(16., 20.), (32., 20.), (32., 31.), (16., 31.), (16., 20.)],
                1.5,
                fg,
            );
            d.stroke(&[(21., 34.), (27., 34.)], 1.5, fg);
            d.text(
                Rect(42, 6, right - 24, 24),
                if GetWindowLongPtrW(item.hwnd, -21) == 1 {
                    if live {
                        "DISPLAY   •   LOCKED"
                    } else {
                        "FULL SCREEN"
                    }
                } else if live {
                    "WINDOW   •   LOCKED"
                } else {
                    "WINDOW"
                },
                11,
                0xa1a4af,
                false,
            );
            d.text(Rect(42, 23, right - 24, 46), &title, 14, 0xf5f5f7, false);
            if enabled {
                let x = right as f32 - 20.;
                d.stroke(&[(x - 4., 24.), (x, 28.), (x + 4., 24.)], 1.6, fg);
            }
        }
        6 | 7 | 9 => {
            let state = AudioIcon::read(item.hwnd);
            let ink = match state {
                AudioIcon::On => 0x69dfb3,
                AudioIcon::Muted => 0xffbe77,
                AudioIcon::Off => {
                    if hot {
                        fg
                    } else {
                        0xa1a4af
                    }
                }
            };
            let x = mid.round() as i32;
            let m = x as f32;
            if item.id == 9 {
                let ink = if enabled { ink } else { fg };
                d.box_at(Rect(x - 12, 18, x + 4, 32), ink, 4);
                d.box_at(Rect(x - 10, 20, x + 2, 30), fill, 2);
                d.stroke(
                    &[(m + 4., 23.), (m + 10., 19.), (m + 10., 31.), (m + 4., 27.)],
                    1.8,
                    ink,
                );
            } else if item.id == 6 {
                d.box_at(Rect(x - 11, 17, x + 10, 32), ink, 3);
                d.box_at(Rect(x - 9, 19, x + 8, 30), fill, 1);
                d.stroke(
                    &[(m - 1., 32.), (m - 1., 35.), (m + 4., 35.), (m - 6., 35.)],
                    1.8,
                    ink,
                );
            } else {
                d.box_at(Rect(x - 5, 14, x + 3, 29), ink, 4);
                d.box_at(Rect(x - 3, 16, x + 1, 27), fill, 2);
                d.stroke(
                    &[
                        (m - 9., 24.),
                        (m - 9., 26.),
                        (m - 8., 29.),
                        (m - 6., 31.),
                        (m - 3., 32.5),
                        (m + 1., 32.5),
                        (m + 4., 31.),
                        (m + 6., 29.),
                        (m + 7., 26.),
                        (m + 7., 24.),
                    ],
                    1.8,
                    ink,
                );
                d.stroke(&[(m - 1., 33.), (m - 1., 37.)], 1.8, ink);
                d.stroke(&[(m - 5., 37.), (m + 3., 37.)], 1.8, ink);
            }
            if item.id == 9 && !enabled {
                d.circle(mid - 9., 33., 8., fill, 0.);
                d.box_at(Rect(x - 12, 27, x - 6, 35), fg, 3);
                d.box_at(Rect(x - 10, 29, x - 8, 34), fill, 1);
                d.box_at(Rect(x - 14, 32, x - 4, 39), fg, 2);
                d.circle(mid - 9., 35., 1., fill, 0.);
            }
            let badge = GetWindowLongPtrW(item.hwnd, -21);
            if item.id == 9 && matches!(badge, 3 | 4) {
                let b = m + 9.;
                d.circle(b, 34., 7., fill, 0.);
                let color = if badge == 3 { 0xffbe77 } else { 0xff9099 };
                d.circle(b, 34., 5.5, color, 1.6);
                if badge == 3 {
                    d.stroke(&[(b, 31.), (b, 34.), (b + 2., 35.)], 1.6, color);
                } else {
                    d.stroke(&[(b, 31.), (b, 34.)], 1.6, color);
                    d.circle(b, 36.5, 1., color, 0.);
                }
            } else {
                match state {
                    AudioIcon::Muted => {
                        let line = [(m - 12., 14.), (m + 10., 37.)];
                        d.stroke(&line, 5., fill);
                        d.stroke(&line, 2.2, ink);
                    }
                    AudioIcon::Off | AudioIcon::On => {
                        let b = m + 9.;
                        d.circle(b, 34., 7., fill, 0.);
                        if state == AudioIcon::On {
                            d.circle(b, 34., 5.5, ink, 0.);
                            d.stroke(&[(b - 3., 34.), (b - 0.6, 36.), (b + 3., 32.)], 1.65, bg);
                        } else {
                            d.circle(b, 34., 5., ink, 1.45);
                            d.stroke(&[(b - 2.6, 34.), (b + 2.6, 34.)], 1.5, ink);
                        }
                    }
                }
            }
        }
        8 => {
            let seconds = GetWindowLongPtrW(item.hwnd, -21);
            let ink = if enabled && seconds > 0 { 0x69baff } else { fg };
            live_menu::clock_icon(&d, mid, 26., ink);
            d.text(Rect(0, 19, right, 35), &seconds.to_string(), 10, ink, true);
        }
        3 => {
            if live && title == "Cancel" {
                d.stroke(&[(17., 22.), (25., 30.)], 1.8, fg);
                d.stroke(&[(25., 22.), (17., 30.)], 1.8, fg);
            } else if live {
                d.box_at(Rect(16, 21, 26, 31), fg, 2);
            } else {
                d.circle(24., 26., 6., if enabled { 0xff4357 } else { fg }, 0.);
            }
            if let Some(t) = title.strip_prefix("Stop • ").filter(|s| s.contains(':')) {
                d.text(Rect(30, 6, right - 8, 24), "Stop", 12, fg, true);
                d.text(
                    Rect(30, 22, right - 8, 45),
                    t,
                    if t.len() > 8 { 12 } else { 14 },
                    fg,
                    true,
                );
            } else {
                d.text(
                    Rect(31, 0, right - 9, 52),
                    if live { &title } else { "Record" },
                    14,
                    fg,
                    true,
                );
            }
        }
        _ => {
            d.box_at(Rect(0, 15, 1, 37), 0x404046, 0);
            for v in [-6., 6.] {
                d.stroke(&[(mid - 6., 26. + v), (mid + 6., 26. - v)], 1.7, fg);
            }
        }
    }
    d.end();
    1
}
impl Bar {
    pub fn controls(&self) -> [Handle; 8] {
        [
            self.home,
            self.source,
            self.sound[0],
            self.sound[1],
            self.webcam,
            self.timer,
            self.record,
            self.dismiss,
        ]
    }
    pub unsafe fn focus_next(&self) {
        let controls = self.controls();
        let forward = GetKeyState(16) >= 0;
        let i = controls
            .iter()
            .position(|v| *v == GetFocus())
            .unwrap_or(if forward { controls.len() - 1 } else { 0 });
        for j in 1..=controls.len() {
            let next =
                controls[(i + j * if forward { 1 } else { controls.len() - 1 }) % controls.len()];
            if IsWindowEnabled(next) != 0 {
                SetFocus(next);
                break;
            }
        }
    }
    pub unsafe fn update_tip(&mut self) {
        if self.root == 0 {
            return;
        }
        self.poll_menu();
        if self.menu.is_some() || self.notice.is_some() {
            return;
        }
        let controls = self.controls();
        let hot = controls
            .into_iter()
            .chain([self.grip])
            .find(|v| hovered(*v))
            .unwrap_or(0);
        if self.hot != hot {
            for v in [self.hot, hot] {
                if v != 0 {
                    InvalidateRect(v, 0, 0);
                }
            }
            self.hot = hot;
        }
        let target = if self.anchor.is_some() {
            0
        } else if controls.contains(&GetFocus()) && hot == 0 {
            GetFocus()
        } else {
            hot
        };
        let target = if target == self.record || target == self.source {
            0
        } else {
            target
        };
        if target != self.tip_for {
            self.tip_for = target;
            self.tip_since = (target != 0).then(Instant::now);
            if self.tip != 0 {
                DestroyWindow(self.tip);
                self.tip = 0;
            }
            return;
        }
        if !self
            .tip_since
            .is_some_and(|start| start.elapsed().as_millis() >= HINT_DELAY)
        {
            return;
        }
        self.tip_since = None;
        let live = IsWindowEnabled(self.source) == 0;
        let full_title;
        let text = if target == self.grip {
            "Drag to move"
        } else if target == self.home {
            "Home • Show editor"
        } else if let Some(i) = self.sound.iter().position(|v| *v == target) {
            full_title = AudioIcon::read(target).name(i);
            &full_title
        } else if target == self.webcam {
            full_title = self.camera_title();
            &full_title
        } else if target == self.timer {
            full_title = format!("Countdown • {}", self.delay.label());
            &full_title
        } else if self.counter != 0 {
            "Cancel countdown"
        } else if live && self.elapsed.is_none() {
            "Cancel recording start"
        } else if live {
            "Stop and return"
        } else {
            "Close mini bar"
        };
        self.tip = self.hint(target, locale::tr(text)).unwrap_or(0);
    }
}
const HINT_DELAY: u128 = 550;
#[derive(Default)]
pub struct IconButtons {
    pub hint: usize,
    waiting: Option<(usize, Instant)>,
    items: Vec<(usize, Handle)>,
    layout: Vec<(usize, Rect, bool, &'static str)>,
}
#[link(name = "user32")]
extern "system" {
    fn MapWindowPoints(from: Handle, to: Handle, p: *mut [i32; 2], count: u32) -> i32;
    fn GetDlgItem(h: Handle, id: i32) -> Handle;
}
impl IconButtons {
    pub unsafe fn poll_hint(&mut self, hover: usize) -> bool {
        let focus = self.focus_id();
        let id = if focus != 0 { focus } else { hover };
        let icon = matches!(id,1|5|8|20..=24|60..=67|71..=74|90..=94|5000|5021|5215|5401|5403|5612..=5613|5617..=5618|5702|5710..=5711|5730..=5735|5780|5820..=5841|5900..=5901|5908|5910..=5913|5950|7010..=7039|7050..=7052|7054|7200..=7202|7311..=7315|7317..=7318|7210..=7211|7060..=7069|6000..=6199);
        let id = if icon
            && self
                .items
                .iter()
                .any(|&(k, h)| k == id && (focus != 0 || hovered(h)))
        {
            id
        } else {
            0
        };
        if id == self.hint {
            self.waiting = None;
            return false;
        }
        if let Some((key, start)) = self.waiting {
            if key == id {
                if start.elapsed().as_millis() < HINT_DELAY {
                    return false;
                }
                self.hint = id;
                self.waiting = None;
                return true;
            }
        }
        self.waiting = (id != 0).then(|| (id, Instant::now()));
        std::mem::take(&mut self.hint) != 0
    }
    pub fn name(id: usize, playing: bool) -> Option<&'static str> {
        Some(match id {
            1 => "Refresh window list",
            4 => "Record or stop",
            6 => "Export",
            95 => "Mini bar • choose source",
            5900 => "Appearance • change theme",
            5901 => "Help and keyboard shortcuts",
            5902 => "Start walkthrough",
            5903 => "Skip walkthrough",
            5904 => "Previous step",
            5905 => "Next step",
            5906 => "Finish walkthrough",
            5907 => "Reduce motion",
            5908 => "Reset framing",

            2 => "Previous window",
            3 => "Next window",
            5 => {
                if playing {
                    "Pause"
                } else {
                    "Play"
                }
            }
            8 => "Rewind to trim start",
            20 => "Scene",
            21 => "Cursor",
            22 => "Zoom",
            23 => "Previous frame",
            24 => "Next frame",
            60..=67 => [
                "White arrow",
                "Dark arrow",
                "Circle",
                "Triangle",
                "Blue arrow",
                "Coral arrow",
                "Blue circle",
                "Violet triangle",
            ][id - 60],
            70..=74 => ["Off", "Ring", "Filled dot", "Double ring", "Radial burst"][id - 70],
            90 => "Minimize",
            91 => "Maximize or restore",
            92 => "Close editor",
            93 => "Undo   Ctrl+Z",
            94 => "Redo   Ctrl+Y",
            5000 => "Settings",
            5001..=5005 => [
                "General",
                "Recording",
                "Motion",
                "Shortcuts",
                "Open export folder",
            ][id - 5001],
            5007..=5013 => [
                "1080p 60",
                "1080p 30",
                "Zoom on click",
                "Cinematic by default",
                "Smooth cursor",
                "Editor shortcuts",
                "720p 30",
            ][id - 5007],
            5702 => "Close settings",
            5703 => "Workspace",
            5704 => "Appearance",
            5705 => "Language",
            5718 => "Delete custom workspace",
            5710..=5717 => [
                "Previous workspace",
                "Next workspace",
                "Save",
                "Save as",
                "Reset to saved",
                "Restore default",
                "Save workspace",
                "Cancel",
            ][id - 5710],
            5720..=5726 => studio::THEMES[id - 5720],
            5740..=5744 => studio::THEMES[id - 5740 + 7],
            5760..=5765 => studio::FONTS[id - 5760],
            5766 => "Reset interface font",
            5730..=5735 => ["Blue", "Violet", "Teal", "Rose", "Amber", "Indigo"][id - 5730],
            5930..=5941 => studio::ACTIONS[id - 5930],
            5910 => "Selection tool",
            5911 => "Razor tool • click a clip to split",
            5912 => "Toggle marker at playhead",
            5913 => "Toggle timeline snapping",
            6000 => "Show or hide video",
            6001 => "Lock or unlock video",
            6002 => "Show or hide zoom effects",
            6003 => "Lock or unlock zoom effects",
            6004..=6099 if id % 2 == 0 => "Mute or unmute audio track",
            6004..=6099 => "Lock or unlock audio track",
            5951 => "Apply Premiere-style defaults",
            5952 => "Import compatible keyboard shortcuts",
            5950 => "Reset shortcuts",
            5750..=5779 if id - 5750 < locale::NAMES.len() => locale::NAMES[id - 5750],
            5820..=5839 => "Select imported wallpaper",
            5840 => "Previous wallpapers",
            5841 => "Next wallpapers",
            5780 => "Import wallpaper",
            5215 => "Show full path",

            5015 => "About and updates",
            5016 => "Check for updates",
            5017 => "Check on startup",
            5018 => "Release notes",
            5019 => "View source on GitHub",
            5020 => "Download now",
            5021 => "Dismiss update",
            5022 => "Toggle audio ducking",
            5023 => "Decrease ducking reduction",
            5024 => "Increase ducking reduction",
            5025 => "Microsoft Store",
            5026 => "Rusty Recorder website",
            5027 => "GitHub releases",
            5101 => "Crop original video",
            5151 => "Apply crop",
            5152 => "Cancel crop",
            5153 => "Edit crop",
            5212 => "Save to device",
            5216 => "Cancel export",
            5213 => "Change export folder",
            5214 => "Use recordings folder",
            5304 => "Timeline zoom • arrows adjust, Home fits",
            5630 => "Unlink",
            5631 => "Link",
            5632 => "Extract audio",
            7000..=7009 => effects::NAMES[id - 7000],
            7010..=7019 => "Decrease value",
            7020..=7029 => "Increase value",
            7030..=7039 => "Add or remove keyframe",
            7050 => "Previous keyframe",
            7051 => "Next keyframe",
            7052 => "Seek or drag keyframes",
            7053 => "Reset all clip effects and clear keyframes",
            7060..=7069 => "Reset this property and clear its keyframes",
            5633 => "Clip volume, left and right arrows",
            5634 => "Track volume, left and right arrows",
            5617 => "Previous tracks",
            5618 => "Next tracks",
            5610 => "Add local media",
            5620 => "Add image overlay",
            5621 => "Add video overlay",
            7100 => "Transitions",
            7101 => "Drag Fade to a cut or gap on V1",
            7102 => "Drag Cross Dissolve to a cut on V1",
            7106 => "Duration in seconds. Enter to apply",
            7107 => "Remove transition",
            7055 => "Show or hide advanced effects",
            7200 => "Text layers",
            7201 => "Timed captions",
            5942 => "Fixed shortcuts",
            5943 => "Configurable shortcuts",
            7202 => "Webcam",
            7300..=7305 => [
                "Font size",
                "Red",
                "Green",
                "Blue",
                "Line spacing",
                "Letter spacing",
            ][id - 7300],
            7310..=7319 => [
                "Show appearance and spacing",
                "Text color",
                "Font weight",
                "Align left",
                "Center text",
                "Align right",
                "Search font families",
                "Previous fonts",
                "Next fonts",
                "Edit hex color",
            ][id - 7310],
            7320..=7327 => "Select font",
            7328 => "Done",
            7330..=7338 => type_layer::WEIGHTS[id - 7330],
            7219 => "Cycle text style",
            7282 => "Stay in editor",
            7283 => "Leave editor",
            7284 => "Start new take",
            7270 => "Cancel removal",
            7271 => "Confirm removal",
            7203..=7206 => [
                "Add text layer",
                "Add timed caption",
                "Edit text",
                "Search installed fonts",
            ][id - 7203],
            7210 => "Italic",
            7211 => "Underline",
            7213..=7215 => ["Text stroke", "Text background", "Text shadow"][id - 7213],
            7220..=7235 => [
                "Import UTF-8 SubRip captions",
                "Import webcam video",
                "Change webcam shape",
                "Decrease inset",
                "Increase inset",
                "Top left",
                "Top right",
                "Bottom left",
                "Bottom right",
                "Center",
                "Decrease scale",
                "Increase scale",
                "Decrease opacity",
                "Increase opacity",
                "Start at playhead",
                "End at playhead",
            ][id - 7220],
            7260 => "Move layer up",
            7261 => "Move layer down",
            7054 => "Effect Controls",
            6104..=6199 if id % 2 == 0 => "Show or hide layer",
            6104..=6199 => "Lock or unlock layer",
            5611 => "Import audio from device",
            5612 => "Split selected clip at playhead",
            5613 => "Delete selected item",
            5614 => "Mute or unmute selected clip",
            5500 => "Set trim start here",
            5501 => "Set trim end here",
            5502 => "Reset trim",
            5401 => "Open export folder",
            5403 => "Export error details",
            _ => return None,
        })
    }
    pub unsafe fn sync(
        &mut self,
        h: Handle,
        prefs: &storage::Preferences,
        buttons: &[(Rect, usize)],
        sx: f32,
        sy: f32,
        playing: bool,
        undo: bool,
        redo: bool,
        rec: bool,
    ) {
        let mut layout = Vec::new();
        for &(r, id) in buttons {
            let Some(name) = Self::name(id, playing) else {
                continue;
            };
            let name = match id {
                5009 => {
                    if prefs.no_auto {
                        "Zoom on click, off"
                    } else {
                        "Zoom on click, on"
                    }
                }
                5010 => {
                    if prefs.slow {
                        "Cinematic by default, on"
                    } else {
                        "Cinematic by default, off"
                    }
                }
                5011 => {
                    if prefs.smooth_off {
                        "Smooth cursor, off"
                    } else {
                        "Smooth cursor, on"
                    }
                }
                5907 => {
                    if prefs.studio.reduced {
                        "Reduce motion, on"
                    } else {
                        "Reduce motion, off"
                    }
                }
                5022 => {
                    if prefs.studio.ducking.enabled {
                        "Audio ducking, on"
                    } else {
                        "Audio ducking, off"
                    }
                }
                5750..=5757 if id - 5750 == prefs.studio.language => [
                    "English, selected",
                    "മലയാളം, selected",
                    "हिन्दी, selected",
                    "தமிழ், selected",
                    "Español, selected",
                    "Français, selected",
                    "العربية, selected",
                    "Deutsch, selected",
                ][id - 5750],
                5007 if prefs.preset == Preset::Full60 => "1080p 60 fps, selected",
                5008 if prefs.preset == Preset::Full30 => "1080p 30 fps, selected",
                5013 if prefs.preset == Preset::Hd30 => "720p 30 fps, selected",
                _ => name,
            };
            if id == 22 && r.0 > 100 {
                continue;
            }
            let enabled = match id {
                5017..=5020 => !rec && super::updates::repository_for(id).is_some(),
                4 | 90..=92 => true,
                93 => undo && !rec,
                94 => redo && !rec,
                _ => !rec,
            };
            let px = |x: i32| (x as f32 * sx).round() as i32;
            let py = |y: i32| (y as f32 * sy).round() as i32;
            layout.push((
                id,
                Rect(px(r.0), py(r.1), px(r.2), py(r.3)),
                enabled,
                locale::tr(name),
            ));
        }
        if layout == self.layout {
            return;
        }
        self.items.retain(|(id, child)| {
            if layout.iter().any(|v| v.0 == *id) {
                true
            } else {
                if GetFocus() == *child {
                    SetFocus(h);
                }
                DestroyWindow(*child);
                false
            }
        });
        for &(id, r, enabled, name) in &layout {
            let child = if let Some(&(_, child)) = self.items.iter().find(|v| v.0 == id) {
                SetWindowPos(child, 0, r.0, r.1, r.2 - r.0, r.3 - r.1, 0x14);
                SetWindowTextW(child, wide(name).as_ptr());
                child
            } else {
                let child = CreateWindowExW(
                    0x20,
                    wide("BUTTON").as_ptr(),
                    wide(name).as_ptr(),
                    0x5001000b,
                    r.0,
                    r.1,
                    r.2 - r.0,
                    r.3 - r.1,
                    h,
                    id as isize,
                    GetModuleHandleW(0),
                    0,
                );
                if child == 0 {
                    continue;
                }
                self.items.push((id, child));
                child
            };
            EnableWindow(child, enabled as i32);
        }
        self.layout = layout;
        if let Some(&(_, child)) = self.items.iter().find(|v| v.0 == 7282) {
            SetFocus(child);
        }
    }
    pub fn owns(&self, hwnd: Handle) -> bool {
        self.items.iter().any(|v| v.1 == hwnd)
    }
    pub unsafe fn font_names(&self, tools: &type_layer::Tools) {
        for &(id, child) in &self.items {
            if (7320..=7327).contains(&id) {
                if let Some(name) = tools.family(id - 7320) {
                    let mut buf = [0; 33];
                    let n = GetWindowTextW(child, buf.as_mut_ptr(), 33);
                    if !buf[..n as usize].iter().copied().eq(name.encode_utf16()) {
                        SetWindowTextW(child, wide(name).as_ptr());
                        NotifyWinEvent(0x800c, child, -4, 0);
                    }
                }
            }
        }
    }
    pub unsafe fn translate(&self, h: Handle, msg: &mut Msg) {
        if matches!(msg.id, 0x200..=0x202 | 0x204) && self.owns(msg.hwnd) {
            let mut p = [msg.l as i16 as i32, (msg.l >> 16) as i16 as i32];
            MapWindowPoints(msg.hwnd, h, &mut p, 1);
            msg.l = ((p[1] as isize) << 16) | (p[0] as u16 as isize);
            msg.hwnd = h;
        }
    }
    pub unsafe fn focus_id(&self) -> usize {
        let focus = GetFocus();
        self.items.iter().find(|v| v.1 == focus).map_or(0, |v| v.0)
    }
    pub unsafe fn tab(&self) {
        let n = self.items.len();
        let reverse = GetKeyState(16) < 0;
        let at = self
            .items
            .iter()
            .position(|v| v.1 == GetFocus())
            .unwrap_or(if reverse { 0 } else { n.saturating_sub(1) });
        for i in 1..=n {
            let v = self.items[if reverse {
                (at + n - i) % n
            } else {
                (at + i) % n
            }]
            .1;
            if IsWindowEnabled(v) != 0 {
                SetFocus(v);
                break;
            }
        }
    }
}

#[derive(Default)]
pub struct FileStatus {
    hwnd: Handle,
    text: String,
}
#[link(name = "user32")]
extern "system" {
    fn NotifyWinEvent(event: u32, h: Handle, object: i32, child: i32);
}
impl FileStatus {
    pub unsafe fn update(&mut self, h: Handle, text: &str) {
        if text == self.text {
            return;
        }
        if self.hwnd == 0 {
            self.hwnd = CreateWindowExW(
                0x20,
                wide("STATIC").as_ptr(),
                wide("").as_ptr(),
                0x5000000d,
                0,
                0,
                1,
                1,
                h,
                0,
                GetModuleHandleW(0),
                0,
            );
        }
        if self.hwnd != 0 {
            let (_, _, w, b) = viewport(h);
            SetWindowPos(
                self.hwnd,
                0,
                24 * w / WIDTH,
                810 * b / HEIGHT,
                548 * w / WIDTH,
                29 * b / HEIGHT,
                0x14,
            );
            SetWindowTextW(self.hwnd, wide(text).as_ptr());
            NotifyWinEvent(0x800c, self.hwnd, -4, 0);
            self.text = text.into();
        }
    }
}

#[cfg(test)]
mod take_tests;

#[link(name = "user32")]
extern "system" {
    fn GetWindowLongPtrW(h: Handle, index: i32) -> isize;
    fn SetWindowLongPtrW(h: Handle, index: i32, value: isize) -> isize;
}
#[derive(Clone, Copy, PartialEq)]
#[repr(isize)]
enum AudioIcon {
    Off = 0,
    On = 1,
    Muted = 2,
}
impl AudioIcon {
    unsafe fn read(h: Handle) -> Self {
        match GetWindowLongPtrW(h, -21) {
            1 => Self::On,
            2 => Self::Muted,
            _ => Self::Off,
        }
    }
    fn name(self, i: usize) -> String {
        let state = match self {
            Self::Off => "Off",
            Self::On => "On",
            Self::Muted => "Muted",
        };
        format!("{} • {state}", audio::NAMES[i])
    }
}
impl Bar {
    unsafe fn camera_title(&self) -> String {
        if IsWindowEnabled(self.webcam) == 0 {
            let state = if self.lens.failure.is_some() {
                "Unavailable"
            } else if self.lens.live() {
                "On"
            } else if self.lens.enabled() {
                "Starting"
            } else {
                "Off"
            };
            return format!("Webcam • {state} • Locked for this take");
        }
        if let Some(error) = &self.lens.failure {
            format!("Webcam • {error} • Retry")
        } else if self.lens.live() {
            format!("Webcam • On • {}", self.lens.name())
        } else if self.lens.enabled() {
            format!("Webcam • Starting • {}", self.lens.name())
        } else {
            "Webcam • Off".into()
        }
    }
    pub unsafe fn sync_webcam(&mut self) {
        self.tip_for = -1;
        let badge = if self.lens.failure.is_some() {
            4
        } else if self.lens.live() {
            1
        } else if self.lens.enabled() {
            3
        } else {
            0
        };
        SetWindowLongPtrW(self.webcam, -21, badge);
        SetWindowTextW(self.webcam, wide(&self.camera_title()).as_ptr());
        NotifyWinEvent(0x800c, self.webcam, -4, 0);
        InvalidateRect(self.webcam, 0, 0);
    }
    pub unsafe fn set_audio(&mut self, i: usize, muted: bool) {
        self.tip_for = -1;
        let state = if self.devices[i].is_none() {
            AudioIcon::Off
        } else if muted {
            AudioIcon::Muted
        } else {
            AudioIcon::On
        };
        let h = self.sound[i];
        SetWindowLongPtrW(h, -21, state as isize);
        SetWindowTextW(h, wide(&state.name(i)).as_ptr());
        NotifyWinEvent(0x800c, h, -4, 0);
        InvalidateRect(h, 0, 0);
    }
}

pub unsafe fn soften(dc: Handle, w: i32, h: i32) {
    let tmp = CreateCompatibleDC(dc);
    if tmp == 0 {
        return;
    }
    let (a, b) = ((w / 9).max(1), (h / 9).max(1));
    let bmp = CreateCompatibleBitmap(dc, a, b);
    if bmp != 0 {
        let old = SelectObject(tmp, bmp);
        SetStretchBltMode(tmp, 4);
        if StretchBlt(tmp, 0, 0, a, b, dc, 0, 0, w, h, 0xcc0020) != 0 {
            let mode = SetStretchBltMode(dc, 4);
            StretchBlt(dc, 0, 0, w, h, tmp, 0, 0, a, b, 0xcc0020);
            SetStretchBltMode(dc, mode);
        }
        SelectObject(tmp, old);
        DeleteObject(bmp);
    }
    DeleteDC(tmp);
}

#[link(name = "user32")]
extern "system" {
    fn RedrawWindow(h: Handle, r: usize, region: Handle, flags: u32) -> i32;
    fn FillRect(dc: Handle, r: *const Rect, brush: Handle) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(index: i32) -> Handle;
    fn SetDCBrushColor(dc: Handle, c: u32) -> u32;
}
unsafe fn theme_brush(dc: Handle, c: u32) -> Handle {
    let rgb = locale::color(c);
    SetDCBrushColor(dc, rgb.swap_bytes() >> 8);
    GetStockObject(18)
}
unsafe fn paint_base(h: Handle, dc: Handle, c: u32) {
    let mut r = Rect::default();
    GetClientRect(h, &mut r);
    FillRect(dc, &r, theme_brush(dc, c));
}
unsafe fn overlay_background(h: Handle, id: u32, w: usize) -> Option<isize> {
    let dc = w as Handle;
    match id {
        0x14 => {
            paint_base(h, dc, 0x19191d);
            Some(1)
        }
        0x135 | 0x138 => Some(theme_brush(dc, 0x19191d)),
        _ => None,
    }
}
unsafe fn reveal(h: Handle, mode: i32) {
    if IsWindowVisible(h) == 0 {
        let dc = GetDC(h);
        if dc != 0 {
            paint_base(h, dc, 0x19191d);
            ReleaseDC(h, dc);
        }
    }
    ShowWindow(h, mode);
    RedrawWindow(h, 0, 0, 0x185);
}
pub unsafe fn present_header(h: Handle, r: Rect) {
    let dc = GetDC(h);
    if dc != 0 {
        BitBlt(dc, r.0, r.1, r.2 - r.0, r.3 - r.1, VIEW, r.0, r.1, 0xcc0020);
        ReleaseDC(h, dc);
    }
}
