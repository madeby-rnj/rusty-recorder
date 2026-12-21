use super::*;
pub type Handle = isize;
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
    fn IsWindowVisible(h: Handle) -> i32;
    pub fn IsIconic(h: Handle) -> i32;
    fn GetWindowTextW(h: Handle, out: *mut u16, n: i32) -> i32;
    pub fn GetWindowThreadProcessId(h: Handle, pid: *mut u32) -> u32;
    pub fn GetClientRect(h: Handle, r: *mut Rect) -> i32;
    fn PrintWindow(h: Handle, dc: Handle, flags: u32) -> i32;
    fn GetCursorPos(pt: *mut [i32; 2]) -> i32;
    pub fn ScreenToClient(h: Handle, pt: *mut [i32; 2]) -> i32;
    pub fn GetKeyState(key: i32) -> i16;
    pub fn GetAsyncKeyState(key: i32) -> i16;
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

    fn CreateDIBSection(
        dc: Handle,
        info: *const i32,
        usage: u32,
        p: *mut *mut u32,
        file: Handle,
        offset: u32,
    ) -> Handle;
    fn GdiFlush() -> i32;
}
// Only the recorder's own top-level control windows are marked. Never apply this
// to the captured source or to the main editor window.
const EXCLUDE_FROM_CAPTURE: u32 = 0x11;

unsafe fn exclude_control_window(h: Handle) -> bool {
    let mut applied = 0;
    h != 0
        && SetWindowDisplayAffinity(h, EXCLUDE_FROM_CAPTURE) != 0
        && GetWindowDisplayAffinity(h, &mut applied) != 0
        && applied == EXCLUDE_FROM_CAPTURE
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
// The editor owns this backing store on the UI thread.
pub static mut VIEW: Handle = 0;
unsafe extern "system" fn proc(h: Handle, id: u32, w: usize, l: isize) -> isize {
    match id {
        0x138 if GetDlgItem(h, 5215) == l && l != 0 => {
            SetTextColor(w as Handle, 0xf7f5f5);
            SetBkColor(w as Handle, 0x2a2727);
            static BRUSH: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
            *BRUSH.get_or_init(|| CreateSolidBrush(0x2a2727))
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
            if v < 56 && (u < 172 || (u >= 762 && u < 816)) {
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
            PostQuitMessage(0);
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
    let style = 0x10cf0000;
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
pub unsafe fn sources() -> Vec<Source> {
    unsafe extern "system" fn visit(h: Handle, p: isize) -> i32 {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid != std::process::id()
            && IsWindowVisible(h) != 0
            && GetWindow(h, 4) == 0
            && IsIconic(h) == 0
        {
            let mut s = [0; 512];
            let n = GetWindowTextW(h, s.as_mut_ptr(), 512);
            if n > 0 {
                (*(p as *mut Vec<Source>)).push(Source::window(
                    h,
                    pid,
                    String::from_utf16_lossy(&s[..n as usize]),
                ));
            }
        }
        1
    }
    let mut v: Vec<Source> = Vec::new();
    EnumWindows(visit, &mut v as *mut _ as isize);
    if let Some(arg) =
        std::env::args().find_map(|s| s.strip_prefix("--window-pid=").map(str::to_owned))
    {
        v.retain(
            |s| matches!(s.target,Target::Window{pid,..} if Some(pid)==arg.parse::<u32>().ok()),
        );
    }
    v
}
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
unsafe fn pointer(target: Target, Rect(x, y, w, b): Rect, preset: Preset) -> Option<Point> {
    let (width, height) = preset.dims();
    let mut pt = [0; 2];
    if GetCursorPos(&mut pt) == 0 {
        return None;
    }
    let pt = target.local(pt)?;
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
    pub index: usize,
    pub frames: cache::Frames,
    pub fresh: bool,
    pub changed: bool,
    pub gpu: bool,
    pub mouse: Option<Point>,
    pub clicked: bool,
}
pub struct Worker {
    pub rx: Receiver<Result<Sample, String>>,
    cancel: Arc<std::sync::atomic::AtomicBool>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel()
    }
}
impl Worker {
    pub fn cancel(&self) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Release);
    }
}
pub fn record(
    src: Source,
    start: Instant,
    preset: Preset,
    folder: PathBuf,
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
    std::thread::spawn(move || unsafe {
        let timer = timeBeginPeriod(1) == 0;
        let run = || -> Result<(), String> {
            let mut cache = cache::Cache::new(&folder, preset).map_err(|e| e.to_string())?;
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
            let mut pressed = GetAsyncKeyState(1) < 0;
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
                let down = GetAsyncKeyState(1) < 0;
                let clicked = down && !pressed && mouse.is_some();
                pressed = down;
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
                        index,
                        frames,
                        fresh,
                        changed,
                        mouse,
                        clicked,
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
    Worker { rx, cancel }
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
    let size = (32. * sx.min(sy)).round() as i32;
    DrawIconEx(
        dc,
        (29. * sx) as i32 - size / 2,
        (28. * sy) as i32 - size / 2,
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
pub use live_menu::AudioChoice;
#[derive(Default)]
pub struct Bar {
    pub grip: Handle,
    counting: bool,
    menu: Option<live_menu::Picker>,
    notice: Option<(Handle, Instant)>,
    pub sound: [Handle; 2],
    pub devices: [Option<audio::Endpoint>; 2],
    size: (i32, i32),
    anchor: Option<Point>,
    previous: Option<Rect>,
    pub dismiss: Handle,
    tip: Handle,
    tip_for: Handle,
    hot: Handle,
    pub root: Handle,
    pub source: Handle,
    pub record: Handle,
    pub home: Handle,
}
#[link(name = "user32")]
extern "system" {
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        h: Handle,
        rect: usize,
    ) -> u32;
    fn DestroyMenu(menu: Handle) -> i32;
    fn GetWindowRect(h: Handle, r: *mut Rect) -> i32;
    fn EnableWindow(h: Handle, on: i32) -> i32;
}
impl Bar {
    pub unsafe fn close(&mut self) {
        if self.root != 0 {
            self.end_move();
            let mut rect = Rect::default();
            let previous = (GetWindowRect(self.root, &mut rect) != 0).then_some(rect);
            DestroyWindow(self.root);
            *self = Self {
                previous,
                ..Self::default()
            };
        }
    }
    unsafe fn create(&mut self, h: Handle) -> bool {
        let Some(Rect(x, y, r, b)) = Self::initial(h, self.previous) else {
            return false;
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
            return false;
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
        self.sound = [button(6), button(7)];
        self.home = button(1);
        self.source = button(2);
        self.record = button(3);
        self.dismiss = button(4);
        if self.grip == 0 || self.controls().contains(&0) {
            self.close();
            return false;
        }
        SetWindowTextW(self.grip, wide("Drag to move mini bar").as_ptr());
        SetWindowTextW(self.home, wide("Home").as_ptr());
        self.layout(None);
        true
    }
    pub unsafe fn show(&mut self, h: Handle, source: Option<&Source>, active: bool) -> bool {
        if self.root == 0 && !self.create(h) {
            return false;
        }
        // Apply and verify before displaying the countdown or opening a capture
        // session. Older Windows may silently substitute an opaque black region.
        if active && !exclude_control_window(self.root) {
            self.close();
            return false;
        }
        self.set_state(source, active);
        ShowWindow(self.root, if active { 4 } else { 5 });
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
        self.counting = false;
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
    pub unsafe fn countdown_label(&mut self, step: u8) {
        if self.root != 0 {
            self.counting = true;
            self.tip_for = -1;
            for h in self.sound {
                EnableWindow(h, 0);
            }
            SetWindowTextW(self.record, wide(&format!("{}  Cancel", step)).as_ptr());
            InvalidateRect(self.record, 0, 0);
        }
    }
    pub unsafe fn pick(&self, items: &[Source]) -> Option<usize> {
        let menu = CreatePopupMenu();
        if menu == 0 {
            return None;
        }
        for (i, s) in items.iter().enumerate() {
            let kind = if s.target.window().is_some() {
                "Window"
            } else {
                "Full Screen"
            };
            let title = format!("{kind}   •   {}", s.name.replace('&', "&&"));
            AppendMenuW(menu, 0, i + 1, wide(&title).as_ptr());
        }
        let mut r = Rect::default();
        GetWindowRect(self.source, &mut r);
        SetForegroundWindow(self.root);
        let n = TrackPopupMenu(menu, 0x100, r.0, r.3, 0, self.root, 0);
        DestroyMenu(menu);
        (n as usize).checked_sub(1).filter(|i| *i < items.len())
    }
}
pub unsafe fn pan_cursor() {
    SetCursor(LoadCursorW(0, 32646));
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
    let focus = GetFocus() == item.hwnd;
    let bg = 0x19191d;
    let fg = if enabled { 0xf5f5f7 } else { 0x93939f };
    d.box_at(Rect(0, 0, right + 2, 53), bg, 0);
    if focus {
        d.box_at(Rect(3, 5, right - 3, 47), 0x61b3ff, 12);
    }
    let live = IsWindowEnabled(GetDlgItem(h, 2)) == 0;
    let fill = if item.id == 3 && enabled {
        match (live, hot) {
            (true, true) => 0xff4555,
            (true, false) => 0xe52b42,
            (false, true) => 0x42303a,
            _ => 0x30242b,
        }
    } else if hot {
        0x36363e
    } else {
        bg
    };
    d.box_at(Rect(5, 7, right - 5, 45), fill, 10);
    let mid = right as f32 * 0.5;
    match item.id {
        5 => {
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
        6 | 7 => {
            let state = AudioIcon::read(item.hwnd);
            let ink = match state {
                AudioIcon::On => 0x69dfb3,
                AudioIcon::Muted => 0xffbe77,
                AudioIcon::Off => {
                    if hot {
                        fg
                    } else {
                        0xb1b3bf
                    }
                }
            };
            let x = mid.round() as i32;
            let m = x as f32;
            if item.id == 6 {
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
        3 => {
            if live {
                d.box_at(Rect(16, 21, 26, 31), 0xffffff, 2);
            } else {
                d.circle(24., 26., 6., if enabled { 0xff4357 } else { fg }, 0.);
            }
            d.text(
                Rect(31, 0, right - 9, 52),
                if live { &title } else { "Record" },
                14,
                fg,
                true,
            );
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
    pub fn controls(&self) -> [Handle; 6] {
        [
            self.home,
            self.source,
            self.sound[0],
            self.sound[1],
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
            .unwrap_or(if forward { 5 } else { 0 });
        for j in 1..=6 {
            let next = controls[(i + j * if forward { 1 } else { 5 }) % 6];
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
        if target == self.tip_for {
            return;
        }
        self.tip_for = target;
        if self.tip != 0 {
            DestroyWindow(self.tip);
            self.tip = 0;
        }
        if target == 0 {
            return;
        }
        let live = IsWindowEnabled(self.source) == 0;
        let full_title;
        let text = if target == self.grip {
            "Drag to move"
        } else if target == self.home {
            "Home • Show editor"
        } else if target == self.source {
            let mut title = [0; 256];
            let n = GetWindowTextW(self.source, title.as_mut_ptr(), 256);
            full_title = format!(
                "{} • {}",
                if live { "Locked" } else { "Source" },
                String::from_utf16_lossy(&title[..n as usize])
            );
            &full_title
        } else if let Some(i) = self.sound.iter().position(|v| *v == target) {
            let state = AudioIcon::read(target);
            let hint = if !live {
                if i == 0 {
                    "All sound on output"
                } else {
                    "Select device"
                }
            } else if IsWindowEnabled(target) == 0 {
                "Locked"
            } else if state == AudioIcon::Off {
                if i == 0 {
                    "All sound on output"
                } else {
                    "Select device"
                }
            } else if state == AudioIcon::Muted {
                "Unmute or turn off"
            } else {
                "Mute or turn off"
            };
            full_title = format!("{} • {hint}", state.name(i));
            &full_title
        } else if self.counting {
            "Cancel countdown"
        } else if target == self.record {
            if live {
                "Stop and save"
            } else {
                "Start recording"
            }
        } else if live {
            "Stop and return"
        } else {
            "Close mini bar"
        };
        let mut r = Rect::default();
        GetWindowRect(target, &mut r);
        let Some(Rect(x, y, right, bottom)) = self.tip_rect(r) else {
            return;
        };
        self.tip = CreateWindowExW(
            0x080000a8,
            wide("STATIC").as_ptr(),
            wide(text).as_ptr(),
            0x80000201,
            x,
            y,
            right - x,
            bottom - y,
            self.root,
            0,
            GetModuleHandleW(0),
            0,
        );
        if self.tip != 0 {
            if exclude_control_window(self.tip) {
                ShowWindow(self.tip, 8);
            } else {
                DestroyWindow(self.tip);
                self.tip = 0;
            }
        }
    }
}
#[derive(Default)]
pub struct IconButtons {
    items: Vec<(usize, Handle)>,
    layout: Vec<(usize, Rect, bool, &'static str)>,
}
#[link(name = "user32")]
extern "system" {
    fn MapWindowPoints(from: Handle, to: Handle, p: *mut [i32; 2], count: u32) -> i32;
    fn GetDlgItem(h: Handle, id: i32) -> Handle;
}
impl IconButtons {
    pub fn name(id: usize, playing: bool) -> Option<&'static str> {
        Some(match id {
            1 => "Refresh window list",
            2 => "Previous window",
            3 => "Next window",
            5 => {
                if playing {
                    "Pause"
                } else {
                    "Play"
                }
            }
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
            5015 => "About and updates",
            5016 => "Check for updates",
            5017 => "Check on startup",
            5018 => "Release notes",
            5019 => "View source on GitHub",
            5020 => "Download now",
            5021 => "Dismiss update",
            5212 => "Save to device",
            5216 => "Cancel export",
            5213 => "Change export folder",
            5214 => "Use recordings folder",
            5300 => "Zoom out timeline",
            5302 => "Zoom in timeline",
            5500 => "Set trim start here",
            5501 => "Set trim end here",
            5502 => "Reset trim",
            5503 => "Include system audio",
            5504 => "Include microphone",
            5400 => "Open recordings folder",
            5401 => "Open export folder",
            5402 => "Recording error details",
            5403 => "Export error details",
            _ => return None,
        })
    }
    pub unsafe fn sync(
        &mut self,
        h: Handle,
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
            if id == 22 && r.0 > 100 {
                continue;
            }
            let enabled = match id {
                5017..=5020 => !rec && super::updates::OFFICIAL.is_some(),
                90..=92 => true,
                93 => undo && !rec,
                94 => redo && !rec,
                _ => !rec,
            };
            let px = |x: i32| (x as f32 * sx).round() as i32;
            let py = |y: i32| (y as f32 * sy).round() as i32;
            layout.push((id, Rect(px(r.0), py(r.1), px(r.2), py(r.3)), enabled, name));
        }
        if layout == self.layout {
            return;
        }
        self.items.retain(|(id, child)| {
            if layout.iter().any(|v| v.0 == *id) {
                true
            } else {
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
    }
    pub unsafe fn translate(&self, h: Handle, msg: &mut Msg) {
        if matches!(msg.id, 0x200..=0x202) && self.items.iter().any(|v| v.1 == msg.hwnd) {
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

#[link(name = "gdi32")]
extern "system" {
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn SetBkColor(dc: Handle, color: u32) -> u32;
    fn GetStockObject(id: i32) -> Handle;
}
#[link(name = "user32")]
extern "system" {
    fn SendMessageW(h: Handle, id: u32, w: usize, l: isize) -> isize;
}
#[derive(Default)]
pub struct PathBox {
    hwnd: Handle,
    path: PathBuf,
    rect: Rect,
}
#[link(name = "gdi32")]
extern "system" {
    fn ExcludeClipRect(dc: Handle, x: i32, y: i32, right: i32, bottom: i32) -> i32;
}
impl PathBox {
    pub unsafe fn protect(&self, dc: Handle) {
        if self.hwnd != 0 {
            let Rect(x, y, w, h) = self.rect;
            ExcludeClipRect(dc, x, y, x + w, y + h);
        }
    }
    pub unsafe fn focused(&self) -> bool {
        self.hwnd != 0 && GetFocus() == self.hwnd
    }

    pub fn handles(&self, msg: &Msg) -> bool {
        self.hwnd != 0 && msg.hwnd == self.hwnd && !(msg.id == 0x100 && msg.w == 9)
    }
    pub unsafe fn update(&mut self, h: Handle, path: Option<&std::path::Path>, sx: f32, sy: f32) {
        let Some(path) = path else {
            if self.hwnd != 0 {
                DestroyWindow(self.hwnd);
                *self = Self::default();
            }
            return;
        };
        let rect = Rect(
            (92. * sx) as i32,
            (441. * sy) as i32,
            (268. * sx) as i32,
            (88. * sy) as i32,
        );
        if self.hwnd == 0 {
            self.hwnd = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide("").as_ptr(),
                0x50200844,
                rect.0,
                rect.1,
                rect.2,
                rect.3,
                h,
                5215,
                GetModuleHandleW(0),
                0,
            );
            SendMessageW(self.hwnd, 0x30, GetStockObject(17) as usize, 1);
        }
        if self.rect != rect {
            self.rect = rect;
            SetWindowPos(self.hwnd, 0, rect.0, rect.1, rect.2, rect.3, 0x14);
        }
        if self.path != path {
            self.path = path.into();
            SetWindowTextW(self.hwnd, wide(&path.to_string_lossy()).as_ptr());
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
    pub unsafe fn choose_audio(&mut self, i: usize) {
        let list = audio::devices(i);
        let menu = CreatePopupMenu();
        if menu == 0 {
            return;
        }
        let info = if i == 0 {
            "Records all sound on this Windows output, including other apps"
        } else {
            "Records this microphone only"
        };
        AppendMenuW(menu, 3, 0, wide(info).as_ptr());
        AppendMenuW(menu, 0x800, 0, std::ptr::null());
        AppendMenuW(
            menu,
            if self.devices[i].is_none() { 8 } else { 0 },
            1,
            wide("Off").as_ptr(),
        );
        let devices = match list {
            Ok(v) if !v.is_empty() => v,
            other => {
                let err = other
                    .err()
                    .unwrap_or_else(|| "No active device found".into());
                AppendMenuW(menu, 3, 0, wide(&err).as_ptr());
                Vec::new()
            }
        };
        for (j, item) in devices.iter().enumerate() {
            let selected = self.devices[i].as_ref().is_some_and(|d| d.id == item.id);
            AppendMenuW(
                menu,
                if selected { 8 } else { 0 },
                j + 2,
                wide(&format!("On   •   {}", item.name.replace('&', "&&"))).as_ptr(),
            );
        }
        let mut r = Rect::default();
        GetWindowRect(self.sound[i], &mut r);
        SetForegroundWindow(self.root);
        let choice = TrackPopupMenu(menu, 0x100, r.0, r.3, 0, self.root, 0) as usize;
        DestroyMenu(menu);
        if choice == 0 {
            return;
        }
        self.devices[i] = choice.checked_sub(2).and_then(|j| devices.get(j).cloned());
        self.set_audio(i, false);
    }
}
