use super::*;

#[derive(Default)]
#[repr(C)]
pub(super) struct MonitorInfo {
    size: u32,
    pub bounds: Rect,
    work: Rect,
    flags: u32,
    pub device: [u16; 32],
}
#[link(name = "user32")]
extern "system" {
    fn MonitorFromRect(rect: *const Rect, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
}
pub(super) unsafe fn monitor_info(monitor: Handle) -> Option<MonitorInfo> {
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        ..Default::default()
    };
    (monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0).then_some(info)
}
pub(super) unsafe fn work_area(rect: Rect) -> Option<Rect> {
    let work = monitor_info(MonitorFromRect(&rect, 2))?.work;
    (work.2 > work.0 && work.3 > work.1).then_some(work)
}
#[derive(Clone, Copy)]
struct Layout {
    work: Rect,
    width: i32,
    height: i32,
}
impl Layout {
    const CUTS: [i32; 10] = [0, 32, 80, 266, 316, 366, 416, 466, 588, 638];
    const WIDTH: i32 = Self::CUTS[Self::CUTS.len() - 1];
    fn new(work: Rect, dpi: u32) -> Self {
        let scale = (dpi.max(1) as f64 / 96.)
            .min((work.2 - work.0) as f64 / Self::WIDTH as f64)
            .min((work.3 - work.1) as f64 / 52.);
        Self {
            work,
            width: (Self::WIDTH as f64 * scale).round() as i32,
            height: (52. * scale).round() as i32,
        }
    }
    fn edge(self, i: usize) -> i32 {
        (Self::CUTS[i] * self.width + Self::WIDTH / 2) / Self::WIDTH
    }
    fn constrain(self, x: i32, y: i32) -> Rect {
        let x = x.clamp(self.work.0, self.work.2 - self.width);
        let y = y.clamp(self.work.1, self.work.3 - self.height);
        Rect(x, y, x + self.width, y + self.height)
    }
    fn follow(self, point: [i32; 2], anchor: Point) -> Rect {
        self.constrain(
            point[0] - (anchor.0 * self.height as f32).round() as i32,
            point[1] - (anchor.1 * self.height as f32).round() as i32,
        )
    }
}
impl Bar {
    pub(super) unsafe fn initial(h: Handle, previous: Option<Rect>) -> Option<Rect> {
        let mut r = Rect::default();
        GetWindowRect(h, &mut r);
        if let Some(rect) = previous {
            if MonitorFromRect(&rect, 0) != 0 {
                return Some(rect);
            }
        }
        let work = work_area(previous.unwrap_or(r))?;
        let layout = Layout::new(work, GetDpiForWindow(h));
        let (x, y) = previous.map_or(
            (
                (work.0 + work.2 - layout.width) / 2,
                work.3 - layout.height * 2,
            ),
            |p| (p.0, p.1),
        );
        Some(layout.constrain(x, y))
    }
    pub(super) unsafe fn layout(&mut self, pointer: Option<[i32; 2]>) {
        let mut current = Rect::default();
        if GetWindowRect(self.root, &mut current) == 0 {
            return;
        }
        let target = pointer.map_or(current, |[x, y]| Rect(x, y, x + 1, y + 1));
        let Some(work) = work_area(target) else {
            return;
        };
        let layout = Layout::new(work, GetDpiForWindow(self.root));
        let rect = match (pointer, self.anchor) {
            (Some(point), Some(anchor)) => layout.follow(point, anchor),
            _ => layout.constrain(current.0, current.1),
        };
        let resized = self.size != (layout.width, layout.height);
        if current != rect {
            SetWindowPos(
                self.root,
                0,
                rect.0,
                rect.1,
                layout.width,
                layout.height,
                0x14,
            );
        }
        if resized {
            self.size = (layout.width, layout.height);
            let radius = layout.height * 28 / 52;
            let region =
                CreateRoundRectRgn(0, 0, layout.width + 1, layout.height + 1, radius, radius);
            if region != 0 && SetWindowRgn(self.root, region, 1) == 0 {
                DeleteObject(region);
            }
            for (i, child) in std::iter::once(self.grip)
                .chain(self.controls())
                .enumerate()
            {
                let x = layout.edge(i);
                SetWindowPos(child, 0, x, 0, layout.edge(i + 1) - x, layout.height, 0x14);
            }
        }
        if resized || current != rect {
            self.tip_for = -1;
        }
    }
    pub(super) unsafe fn end_move(&mut self) {
        self.anchor = None;
        if self.grip != 0 && GetCapture() == self.grip {
            ReleaseCapture();
        }
    }
    pub(crate) unsafe fn movement(&mut self, msg: &Msg) -> bool {
        if self.root == 0 {
            return false;
        }
        if self.anchor.is_some() && GetCapture() != self.grip {
            self.anchor = None;
        }
        if msg.hwnd == self.root && msg.id == 0x8004 {
            self.clear_popups();
            let mut p = [0; 2];
            let point = if self.anchor.is_some() && GetCursorPos(&mut p) != 0 {
                Some(p)
            } else {
                None
            };
            self.layout(point);
            return true;
        }
        if msg.hwnd != self.grip {
            return false;
        }
        let mut point = [msg.l as i16 as i32, (msg.l >> 16) as i16 as i32];
        match msg.id {
            0x201 => {
                self.clear_popups();
                let height = self.size.1.max(1) as f32;
                SetCapture(self.grip);
                if GetCapture() == self.grip {
                    self.anchor = Some((point[0] as f32 / height, point[1] as f32 / height));
                    self.update_tip();
                }
                pan_cursor();
            }
            0x200 | 0x202 => {
                pan_cursor();
                if self.anchor.is_some() {
                    if msg.id == 0x202 || msg.w & 1 != 0 {
                        MapWindowPoints(self.grip, 0, &mut point, 1);
                        self.layout(Some(point));
                    }
                    if msg.id == 0x202 || msg.w & 1 == 0 {
                        self.end_move();
                    }
                }
            }
            _ => return false,
        }
        true
    }
    pub(super) unsafe fn tip_rect(&self, control: Rect, chars: i32) -> Option<Rect> {
        let work = work_area(control)?;
        let unit = GetDpiForWindow(self.root) as i32;
        let w = (unit * (chars * 8 + 20).clamp(64, 320) / 96).min(work.2 - work.0);
        let h = (unit * 28 / 96).min(work.3 - work.1);
        let x = ((control.0 + control.2 - w) / 2).clamp(work.0, work.2 - w);
        let y = if control.3 + 5 + h <= work.3 {
            control.3 + 5
        } else {
            (control.1 - 5 - h).max(work.1)
        };
        Some(Rect(x, y, x + w, y + h))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn work_area_edges_and_scaled_grab() {
        for (work, dpi, width, height) in [
            (Rect(0, 0, 1366, 728), 96, 638, 52),
            (Rect(-1920, -80, 0, 960), 120, 798, 65),
            (Rect(38, 0, 1536, 800), 144, 957, 78),
            (Rect(-480, 0, -120, 600), 192, 360, 29),
        ] {
            let layout = Layout::new(work, dpi);
            assert_eq!((layout.width, layout.height), (width, height));
            assert_eq!((layout.edge(0), layout.edge(9)), (0, width));
            for i in 0..9 {
                assert!(layout.edge(i) < layout.edge(i + 1));
            }
            let anchor = (0.25, 0.5);
            let a = layout.follow([-8000, -8000], anchor);
            let b = layout.follow([8000, 8000], anchor);
            assert_eq!((a.0, a.1), (work.0, work.1));
            assert_eq!((b.2, b.3), (work.2, work.3));
            let start = layout.follow([work.0 + 120, work.1 + 100], anchor);
            assert_eq!(start.1 + (height as f32 * 0.5).round() as i32, work.1 + 100);
        }
    }
    #[test]
    fn hidden_bar_keeps_controls_and_position() {
        unsafe {
            SetProcessDpiAwarenessContext(-4);
            let mut bar = Bar::default();
            let dummy = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("Test source").as_ptr(),
                0x80000000,
                12,
                12,
                320,
                200,
                0,
                0,
                GetModuleHandleW(0),
                0,
            );
            assert_ne!(dummy, 0);
            bar.create(dummy).unwrap();
            let handles = bar.controls();
            assert!(!handles.contains(&bar.grip));
            let source = Source::window(dummy, std::process::id(), "Test source".into());
            let mut r = Rect::default();
            GetWindowRect(bar.root, &mut r);
            let area = work_area(r).unwrap();
            let anchor = (0.25, 0.5);
            for active in [false, true] {
                bar.set_state(Some(&source), active);
                assert_eq!(IsWindowVisible(bar.root), 0);
                assert_eq!(IsWindowEnabled(bar.source) != 0, !active);
                assert_ne!(IsWindowEnabled(bar.record), 0);
                assert_eq!(IsWindowEnabled(bar.webcam) != 0, !active);
                if active {
                    bar.elapsed(0);
                    assert_eq!(IsWindowEnabled(bar.webcam), 0);
                    assert!(bar.sound.iter().all(|&button| IsWindowEnabled(button) != 0));
                    bar.open_menu(bar.webcam, true, Some(&source));
                    assert!(bar.menu.is_none() && bar.lens.scan.is_none());
                    let shape = bar.lens.style.shape;
                    bar.webcam_choice(Choice::Style(0));
                    assert_eq!(bar.lens.style.shape, shape);
                    assert!(bar.camera_title().contains("Locked"));
                    assert_eq!(IsWindowEnabled(bar.source), 0);
                }
                assert_eq!(&handles[2..5], &[bar.sound[0], bar.sound[1], bar.webcam]);
                assert!(!bar.lens.enabled());
                let top = if active { area.1 + 110 } else { area.1 + 205 };
                let left = if active { area.0 + 90 } else { area.0 + 190 };
                bar.anchor = Some(anchor);
                bar.layout(Some([left, top]));
                GetWindowRect(bar.root, &mut r);
                assert_eq!(
                    (r.0, r.1),
                    (
                        left - (bar.size.1 as f32 * 0.25).round() as i32,
                        top - (bar.size.1 as f32 * 0.5).round() as i32
                    )
                );
                let mut edge = r.0;
                for child in std::iter::once(bar.grip).chain(bar.controls()) {
                    let mut bounds = Rect::default();
                    GetWindowRect(child, &mut bounds);
                    assert_eq!((bounds.0, bounds.1, bounds.3), (edge, r.1, r.3));
                    edge = bounds.2;
                }
                assert_eq!(edge, r.2);
                assert_eq!(handles, bar.controls());
                let msg = Msg {
                    hwnd: bar.record,
                    id: 0x201,
                    ..Msg::default()
                };
                assert!(!bar.movement(&msg));
                assert!(bar.anchor.is_none());
            }
            bar.close();
            bar.create(dummy).unwrap();
            let mut reopened = Rect::default();
            GetWindowRect(bar.root, &mut reopened);
            assert!(reopened == r);
            bar.close();
            DestroyWindow(dummy);
        }
    }
}
