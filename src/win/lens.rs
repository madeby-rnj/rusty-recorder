use super::*;
use export::device::{Device, Feed, Frame};
#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        bits: *const u32,
        info: *const i32,
        mode: u32,
        rop: u32,
    ) -> i32;
}
struct Preview {
    at: Instant,
    size: Option<(usize, usize)>,
}
impl Preview {
    fn opening(at: Instant) -> Self {
        Self { at, size: None }
    }
    fn displayed(&mut self, frame: &Frame) {
        self.at = frame.time;
        self.size = Some((frame.w, frame.h));
    }
    fn ready(&self, requested: Instant, now: Instant) -> bool {
        self.size.is_some()
            && self.at >= requested
            && now.saturating_duration_since(self.at).as_secs() < 1
    }
    fn check_timeout(&self, now: Instant) -> Result<(), String> {
        if now.saturating_duration_since(self.at).as_secs() < 8 {
            Ok(())
        } else if self.size.is_none() {
            Err("No image in 8s. Check camera access and retry.".into())
        } else {
            Err("Camera stalled. Reconnect and retry.".into())
        }
    }
}
#[derive(Default)]
pub struct Lens {
    pub style: camera::Style,
    pub selected: Option<Device>,
    pub devices: Vec<Device>,
    pub scan: Option<export::device::Scan>,
    pub scan_error: Option<String>,
    pub failure: Option<String>,
    closing: Option<camera::Closing>,
    hwnd: Handle,
    feed: Option<(Feed, Preview)>,
    bounds: Rect,
    drag: Option<[i32; 2]>,
    writer: Option<camera::Recorder>,
    region: Option<(i32, i32, usize)>,
    image: Vec<u32>,
}
impl Lens {
    pub fn name(&self) -> &str {
        self.selected.as_ref().map_or("", |d| d.name.as_str())
    }
    pub fn enabled(&self) -> bool {
        self.feed.is_some()
    }
    pub fn live(&self) -> bool {
        self.feed.as_ref().is_some_and(|(_, p)| p.size.is_some())
    }
    pub fn ready(&self, requested: Instant) -> bool {
        self.feed
            .as_ref()
            .is_some_and(|(_, p)| p.ready(requested, Instant::now()))
    }
    pub unsafe fn check(&self) -> Result<(), String> {
        if self.enabled() {
            exclude_control_window(self.hwnd)?
        }
        Ok(())
    }
    pub unsafe fn enable(&mut self, owner: Handle, device: Device) -> Result<(), String> {
        self.stop();
        if self.selected.is_none() {
            self.style.padding = 0;
        }
        self.selected = Some(device.clone());
        let name = wide("RustyRecorderWebcam");
        let instance = GetModuleHandleW(0);
        static REGISTER: std::sync::Once = std::sync::Once::new();
        REGISTER.call_once(|| {
            let class = Class {
                style: 0,
                proc: DefWindowProcW,
                extra: 0,
                win: 0,
                instance,
                icon: 0,
                cursor: LoadCursorW(0, 32646),
                brush: 0,
                menu: 0,
                name: name.as_ptr(),
            };
            RegisterClassW(&class);
        });
        self.hwnd = CreateWindowExW(
            0x08000088,
            name.as_ptr(),
            wide("Webcam • Drag to position").as_ptr(),
            0x80000000,
            0,
            0,
            1,
            1,
            owner,
            0,
            instance,
            0,
        );
        exclude_control_window(self.hwnd)?;
        self.feed = Some((device.open()?, Preview::opening(Instant::now())));
        Ok(())
    }
    pub fn stop(&mut self) {
        let stop = Instant::now();
        if let (Some((feed, _)), Some(writer)) = (&self.feed, &mut self.writer) {
            for _ in 0..3 {
                let Ok(frame) = feed.frames.try_recv() else {
                    break;
                };
                if writer.push(frame, self.style).is_err() {
                    break;
                }
            }
        }

        self.feed = None;
        self.region = None;
        self.drag = None;
        if self.hwnd != 0 {
            unsafe {
                DestroyWindow(self.hwnd);
            }
            self.hwnd = 0;
        }
        if let Some(writer) = self.writer.take() {
            self.closing = Some(writer.seal(stop));
        }
    }
    pub fn collect(&mut self, wait: bool) -> Result<(), String> {
        if wait || self.closing.as_ref().is_some_and(camera::Closing::done) {
            if let Some(writer) = self.closing.take() {
                return writer.finish();
            }
        }
        Ok(())
    }
    pub unsafe fn begin(&mut self, dir: &storage::Scratch, start: Instant) -> Result<(), String> {
        if let Some((feed, preview)) = &self.feed {
            self.check()?;
            check_feed(feed)?;
            let size = preview
                .size
                .ok_or("Webcam preview was lost. Select the camera again.")?;
            self.writer = Some(
                camera::Recorder::new(dir, start, size, self.style)
                    .map_err(|e| format!("Cannot store webcam video. {e}"))?,
            );
        }
        Ok(())
    }
    pub unsafe fn message(&mut self, msg: &Msg) -> bool {
        if self.hwnd == 0 || msg.hwnd != self.hwnd {
            return false;
        }
        let mut p = [0; 2];
        GetCursorPos(&mut p);
        let mut r = Rect::default();
        GetWindowRect(self.hwnd, &mut r);
        match msg.id {
            0x201 => {
                SetCapture(self.hwnd);
                self.drag = Some([p[0] - r.0, p[1] - r.1]);
            }
            0x200 | 0x202 if GetCapture() == self.hwnd => {
                if let Some([dx, dy]) = self.drag {
                    let Rect(l, t, x, b) = self.bounds;
                    let pos = |v: i32, n: i32| {
                        ((v as f64 / n.max(1) as f64 * 100.).round() as i32 - 50).clamp(-50, 50)
                    };
                    self.style.x = pos(p[0] - dx - l, x - l - r.2 + r.0);
                    self.style.y = pos(p[1] - dy - t, b - t - r.3 + r.1);
                }
                if msg.id == 0x202 {
                    ReleaseCapture();
                    self.drag = None;
                }
            }
            0x10 => {}
            _ => {
                DispatchMessageW(msg);
            }
        }
        true
    }
    pub unsafe fn poll(&mut self, target: Option<Target>, owner: Handle) -> Result<(), String> {
        let Some((feed, _)) = &self.feed else {
            return Ok(());
        };
        let mut next = None;
        for _ in 0..3 {
            let Ok(f) = feed.frames.try_recv() else { break };
            if let Some(prev) = next.replace(f) {
                if let Some(w) = &mut self.writer {
                    w.push(prev, self.style)?
                }
            }
        }
        if let Some(frame) = next {
            self.display(&frame, target, owner)?;
            self.feed.as_mut().unwrap().1.displayed(&frame);
            if let Some(w) = &mut self.writer {
                w.push(frame, self.style)?
            }
        }
        let (feed, preview) = self.feed.as_ref().unwrap();
        check_feed(feed)?;
        preview.check_timeout(Instant::now())
    }
    unsafe fn display(
        &mut self,
        f: &Frame,
        target: Option<Target>,
        owner: Handle,
    ) -> Result<(), String> {
        let area = target
            .and_then(|target| target.countdown_bounds())
            .or_else(|| {
                placement::monitor_info(target::MonitorFromWindow(owner, 2)).map(|info| info.bounds)
            })
            .ok_or("No camera preview display.")?;
        let Rect(l, t, r, b) = area;
        let s = self.style;
        let (sw, sh) = s.crop(f.w, f.h);
        let Rect(x, y, right, bottom) = visual::webcam_bounds(s, (sw, sh), area);
        let (w, h) = (right - x, bottom - y);
        let p = s.padding as i32 * (r - l).min(b - t) / 100;
        self.bounds = Rect(l + p, t + p, r - p, b - p);
        let mut old = Rect::default();
        GetWindowRect(self.hwnd, &mut old);
        let reshape = self.region != Some((w, h, s.shape));
        if reshape {
            let arc = (2 * s.radius((w as usize, h as usize))) as i32;
            let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, arc, arc);
            if region == 0 || SetWindowRgn(self.hwnd, region, 0) == 0 {
                DeleteObject(region);
                return Err("Cannot shape camera preview.".into());
            }
            self.region = Some((w, h, s.shape));
        }
        if reshape || old != Rect(x, y, x + w, y + h) || IsWindowVisible(self.hwnd) == 0 {
            if SetWindowPos(self.hwnd, -1, x, y, w, h, 0x50) == 0 {
                return Err("Cannot position webcam preview.".into());
            }
            SetWindowPos(owner, -1, 0, 0, 0, 0, 0x13);
        }
        self.image.resize(sw * sh, 0);
        for j in 0..sh {
            for i in 0..sw {
                self.image[j * sw + i] =
                    visual::nv12(&f.data, f.w, f.h, i + (f.w - sw) / 2, j + (f.h - sh) / 2);
            }
        }
        let info = [40, sw as i32, -(sh as i32), 0x200001, 0, 0, 0, 0, 0, 0];
        let dc = GetDC(self.hwnd);
        if dc == 0 {
            return Err("Webcam preview closed.".into());
        }
        let n = StretchDIBits(
            dc,
            0,
            0,
            w,
            h,
            0,
            0,
            sw as i32,
            sh as i32,
            self.image.as_ptr(),
            info.as_ptr(),
            0,
            0xcc0020,
        );
        ReleaseDC(self.hwnd, dc);
        if n <= 0 {
            return Err("Cannot draw camera preview.".into());
        }
        Ok(())
    }
}
fn check_feed(feed: &Feed) -> Result<(), String> {
    match feed.result.try_recv() {
        Ok(Err(e)) => Err(e),
        Ok(Ok(())) => Err("Webcam ended. Select the camera again.".into()),
        Err(mpsc::TryRecvError::Disconnected) => {
            Err("Camera worker interrupted. Select the camera again.".into())
        }
        Err(mpsc::TryRecvError::Empty) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn each_start_needs_a_recent_frame_from_its_own_preview() {
        let initial = Instant::now();
        for i in 0..3 {
            let open = initial + Duration::from_secs(10 * i);
            let mut preview = Preview::opening(open);
            let requested = open + Duration::from_millis(50);
            let shown = requested + Duration::from_millis(3500);
            assert!(!preview.ready(requested, shown));
            assert!(preview.check_timeout(shown).is_ok());
            assert!(preview
                .check_timeout(open + Duration::from_secs(8))
                .is_err());
            let mut frame = Frame {
                time: open,
                w: 2,
                h: 2,
                data: vec![0; 6],
            };
            preview.displayed(&frame);
            assert!(!preview.ready(requested, requested));
            frame.time = shown;
            preview.displayed(&frame);
            assert!(preview.ready(requested, shown));
            assert!(!preview.ready(requested, shown + Duration::from_secs(1)));
            assert!(preview
                .check_timeout(shown + Duration::from_secs(8))
                .is_err());
        }
    }
}
