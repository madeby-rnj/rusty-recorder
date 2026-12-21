use super::*;
#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    Window {
        hwnd: Handle,
        pid: u32,
    },
    Display {
        monitor: Handle,
        device: [u16; 32],
        bounds: Rect,
    },
}
#[derive(Clone)]
pub struct Source {
    pub target: Target,
    pub name: String,
}
impl Source {
    pub fn window(hwnd: Handle, pid: u32, name: String) -> Self {
        Self {
            target: Target::Window { hwnd, pid },
            name,
        }
    }
}
impl Target {
    pub fn window(self) -> Option<Handle> {
        match self {
            Self::Window { hwnd, .. } => Some(hwnd),
            Self::Display { .. } => None,
        }
    }
    pub unsafe fn geometry(self, preset: Preset) -> Result<Rect, String> {
        match self {
            Self::Window { hwnd, pid } => {
                let mut live = 0;
                GetWindowThreadProcessId(hwnd, &mut live);
                if live == 0 || live != pid {
                    return Err("Window closed".into());
                }
                geometry(hwnd, preset).ok_or_else(|| "Restore the selected window".into())
            }
            Self::Display {
                monitor,
                bounds,
                device,
            } => {
                let info = placement::monitor_info(monitor)
                    .filter(|v| v.device == device && v.bounds == bounds)
                    .ok_or("Display changed or disconnected. Select the display again.")?;
                let Rect(x, y, r, b) = info.bounds;
                fit_capture(r - x, b - y, preset).ok_or_else(|| "Display size unsupported".into())
            }
        }
    }
    pub fn local(self, pt: [i32; 2]) -> Option<[i32; 2]> {
        match self {
            Self::Display {
                bounds: Rect(x, y, r, b),
                ..
            } => {
                ((x..r).contains(&pt[0]) && (y..b).contains(&pt[1])).then(|| [pt[0] - x, pt[1] - y])
            }
            Self::Window { hwnd, .. } => unsafe {
                let mut p = pt;
                (GetForegroundWindow() == hwnd && ScreenToClient(hwnd, &mut p) != 0).then_some(p)
            },
        }
    }
}
#[link(name = "user32")]
extern "system" {
    fn EnumDisplayMonitors(
        dc: Handle,
        clip: usize,
        callback: unsafe extern "system" fn(Handle, Handle, *const Rect, isize) -> i32,
        data: isize,
    ) -> i32;
}
pub unsafe fn choices() -> Vec<Source> {
    let mut items = sources();
    if std::env::args().any(|s| s.starts_with("--window-pid=")) {
        return items;
    }
    unsafe extern "system" fn visit(
        monitor: Handle,
        _: Handle,
        _: *const Rect,
        data: isize,
    ) -> i32 {
        if let Some(info) = placement::monitor_info(monitor) {
            let device = info.device;
            let bounds = info.bounds;
            let Rect(x, y, r, b) = bounds;
            let id = String::from_utf16_lossy(
                &device[..device.iter().position(|v| *v == 0).unwrap_or(32)],
            );
            let number = id.trim_start_matches(r"\\.\DISPLAY");
            let name = format!("Display {number}  •  {} × {}", r - x, b - y);
            (*(data as *mut Vec<Source>)).push(Source {
                target: Target::Display {
                    monitor,
                    device,
                    bounds,
                },
                name,
            });
        }
        1
    }
    EnumDisplayMonitors(0, 0, visit, &mut items as *mut _ as isize);
    items
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_display_coordinates() {
        let target = Target::Display {
            monitor: 0,
            device: [0; 32],
            bounds: Rect(-1920, -120, 0, 960),
        };
        assert!(target.window().is_none());
        assert_eq!(target.local([-1920, -120]), Some([0, 0]));
        assert_eq!(target.local([-1, 959]), Some([1919, 1079]));
        assert_eq!(target.local([0, 10]), None);
        assert!(unsafe { target.geometry(Preset::Hd30) }.is_err());
        assert!(fit_capture(1080, 1920, Preset::Hd30) == Some(Rect(437, 0, 1080, 1920)));
    }
}
