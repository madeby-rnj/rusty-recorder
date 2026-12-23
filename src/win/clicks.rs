use super::*;
use std::{
    cell::{Cell, RefCell},
    fs::File,
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[repr(C)]
struct Mouse {
    point: [i32; 2],
    data: u32,
    flags: u32,
    time: u32,
    extra: usize,
}
#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(
        kind: i32,
        proc: unsafe extern "system" fn(i32, usize, isize) -> isize,
        module: Handle,
        thread: u32,
    ) -> Handle;
    fn CallNextHookEx(h: Handle, code: i32, w: usize, l: isize) -> isize;
    fn UnhookWindowsHookEx(h: Handle) -> i32;
    fn WindowFromPoint(pt: i64) -> Handle;
    fn GetAncestor(h: Handle, flag: u32) -> Handle;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetTickCount() -> u32;
}
struct Events {
    target: Target,
    start: Instant,
    preset: Preset,
    pending: Vec<(usize, Point)>,
    snap: Arc<AtomicBool>,
}
thread_local! {static EVENTS:RefCell<Option<Events>>=const{RefCell::new(None)};}
fn event_tick(elapsed: Duration, now: u32, stamp: u32, step: usize) -> Option<usize> {
    let delay = Duration::from_millis((now.wrapping_sub(stamp) as i32).max(0) as u64);
    let dt = elapsed.checked_sub(delay)?;
    Some((dt.as_nanos() * FPS as u128 / 1_000_000_000) as usize / step * step)
}
unsafe fn point(target: Target, preset: Preset, pt: [i32; 2]) -> Option<Point> {
    let hit = WindowFromPoint((pt[1] as i64) << 32 | pt[0] as u32 as i64);
    let root = GetAncestor(hit, 2);
    let (local, rect) = match target {
        Target::Display {
            bounds: Rect(l, t, r, b),
            ..
        } => {
            let local = target.local(pt)?;
            let mut affinity = 0;
            if root != 0
                && GetWindowDisplayAffinity(root, &mut affinity) != 0
                && affinity == EXCLUDE_FROM_CAPTURE
            {
                return None;
            }
            (local, fit_capture(r - l, b - t, preset)?)
        }
        Target::Window { hwnd, pid } => {
            let mut live = 0;
            if root != hwnd || GetWindowThreadProcessId(hwnd, &mut live) == 0 || live != pid {
                return None;
            }
            let mut local = pt;
            if ScreenToClient(hwnd, &mut local) == 0 {
                return None;
            }
            (local, geometry(hwnd, preset)?)
        }
    };
    map_point(local, rect, preset)
}
unsafe extern "system" fn mouse(code: i32, w: usize, l: isize) -> isize {
    if code == 0 && w == 0x201 && l != 0 {
        let event = &*(l as *const Mouse);
        EVENTS.with(|slot| {
            let Ok(mut guard) = slot.try_borrow_mut() else {
                return;
            };
            let Some(q) = guard.as_mut() else { return };
            let now = GetTickCount();
            let Some(tick) = event_tick(q.start.elapsed(), now, event.time, q.preset.step()) else {
                return;
            };
            if let Some(p) = point(q.target, q.preset, event.point) {
                q.pending.push((tick, p));
                q.snap.store(true, Ordering::Release);
            }
        });
    }
    CallNextHookEx(0, code, w, l)
}
pub(super) struct Log {
    hook: Cell<Handle>,
    file: File,
    local: std::marker::PhantomData<std::rc::Rc<()>>,
}
impl Log {
    pub(super) fn start(
        folder: &storage::Scratch,
        target: Target,
        start: Instant,
        preset: Preset,
        snap: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let file = folder
            .part("clicks")
            .map_err(|e| format!("Click metadata unavailable. {e}"))?;
        if EVENTS.with(|slot| slot.borrow().is_some()) {
            return Err("Click capture already active.".into());
        }
        let hook = unsafe { SetWindowsHookExW(14, mouse, GetModuleHandleW(0), 0) };
        if hook == 0 {
            return Err(format!(
                "Windows click capture unavailable. {}",
                std::io::Error::last_os_error()
            ));
        }
        EVENTS.with(|slot| {
            *slot.borrow_mut() = Some(Events {
                target,
                start,
                preset,
                pending: Vec::new(),
                snap,
            })
        });
        Ok(Self {
            hook: Cell::new(hook),
            file,
            local: Default::default(),
        })
    }
    pub(super) fn stop(&self) {
        let hook = self.hook.replace(0);
        if hook != 0 {
            unsafe {
                UnhookWindowsHookEx(hook);
            }
        }
    }
    pub(super) fn flush(&mut self, out: &mut Vec<(usize, Point)>) -> Result<(), String> {
        let mut points = EVENTS
            .with(|slot| {
                slot.borrow_mut()
                    .as_mut()
                    .map(|q| std::mem::take(&mut q.pending))
            })
            .unwrap_or_default();
        if points.is_empty() {
            return Ok(());
        }
        let mut bytes = Vec::with_capacity(points.len() * 16);
        for (tick, (x, y)) in &mut points {
            if let Some((prev, _)) = out.last() {
                *tick = (*tick).max(*prev);
            }
            out.push((*tick, (*x, *y)));
            bytes.extend((*tick as u64).to_le_bytes());
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
        }
        self.file
            .write_all(&bytes)
            .map_err(|e| format!("Click metadata error. {e}"))
    }
}
impl Drop for Log {
    fn drop(&mut self) {
        self.stop();
        EVENTS.with(|slot| *slot.borrow_mut() = None);
    }
}
#[cfg(test)]
#[test]
fn queued_down_events_use_their_own_clock_and_coordinates() {
    let elapsed = Duration::from_millis(220);
    let ticks = [80, 97, 153].map(|stamp| event_tick(elapsed, 200, stamp, 2));
    assert_eq!(ticks, [Some(6), Some(6), Some(10)]);
    assert_eq!(event_tick(elapsed, 4, u32::MAX - 15, 1), Some(12));
    assert_eq!(event_tick(Duration::from_millis(8), 100, 80, 2), None);
    let preset = Preset::Hd30;
    let target = Target::Display {
        monitor: 0,
        device: [0; 32],
        bounds: Rect(-2160, -600, 0, 3240),
    };
    let local = target.local([-1080, 1320]).unwrap();
    assert_eq!(
        map_point(local, fit_capture(2160, 3840, preset).unwrap(), preset),
        Some((640., 360.))
    );
    for scale in [1, 2, 3] {
        let rect = fit_capture(400 * scale, 300 * scale, preset).unwrap();
        assert_eq!(
            map_point([100 * scale, 75 * scale], rect, preset),
            Some((400., 180.))
        );
        assert!(map_point([-1, 0], rect, preset).is_none());
    }
}
