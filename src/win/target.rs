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
    pub(super) unsafe fn countdown_bounds(self) -> Option<Rect> {
        let monitor = match self {
            Self::Window { hwnd, .. } => MonitorFromWindow(hwnd, 0),
            Self::Display { monitor, .. } => monitor,
        };
        placement::monitor_info(monitor).map(|info| info.bounds)
    }
    pub unsafe fn geometry(self, preset: Preset) -> Result<Rect, String> {
        match self {
            Self::Window { hwnd, pid } => {
                let mut live = 0;
                GetWindowThreadProcessId(hwnd, &mut live);
                if live == 0 || live != pid {
                    return Err("Window closed".into());
                }
                if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || !wgc::uncloaked(hwnd) {
                    return Err("Restore the selected window or choose another window.".into());
                }
                geometry(hwnd, preset).ok_or_else(|| {
                    "Window size unsupported. Resize it or choose another window.".into()
                })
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
#[link(name = "user32")]
extern "system" {
    fn GetShellWindow() -> Handle;
    fn GetDesktopWindow() -> Handle;
    fn GetClassNameW(hwnd: Handle, out: *mut u16, size: i32) -> i32;
    fn GetWindowTextLengthW(hwnd: Handle) -> i32;
    pub(super) fn MonitorFromWindow(hwnd: Handle, flags: u32) -> Handle;
}
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn QueryFullProcessImageNameW(
        process: Handle,
        flags: u32,
        path: *mut u16,
        size: *mut u32,
    ) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
}
const WS_CHILD: u32 = 0x40000000;
const WS_POPUP: u32 = 0x80000000;
const WS_CAPTION: u32 = 0x00c00000;
const WS_THICKFRAME: u32 = 0x00040000;
const WS_SYSMENU: u32 = 0x00080000;
const WS_EX_TOOLWINDOW: u32 = 0x80;
const WS_EX_APPWINDOW: u32 = 0x40000;
const WS_EX_NOACTIVATE: u32 = 0x08000000;
const GW_OWNER: u32 = 4;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

unsafe fn app_label(pid: u32) -> Option<String> {
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if process == 0 {
        return None;
    }
    let mut path = [0; 1024];
    let mut len = path.len() as u32;
    let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
    CloseHandle(process);
    if ok == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&path[..len as usize]);
    Some(
        std::path::Path::new(&path)
            .file_stem()?
            .to_string_lossy()
            .into_owned(),
    )
}
fn normal_window(style: u32, ex: u32, owned: bool, fullscreen: bool) -> bool {
    if style & WS_CHILD != 0 || ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 {
        return false;
    }
    if ex & WS_EX_APPWINDOW != 0 {
        return true;
    }
    !owned
        && (style & WS_POPUP == 0
            || style & WS_CAPTION == WS_CAPTION
            || style & (WS_THICKFRAME | WS_SYSMENU) != 0
            || fullscreen)
}
fn user_class(class: &str) -> bool {
    !matches!(
        class,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "Shell_InputSwitchTopLevelWindow"
            | "Windows.UI.Input.InputSite.WindowClass"
            | "MultitaskingViewFrame"
            | "TaskSwitcherWnd"
            | "XamlExplorerHostIslandWindow"
            | "tooltips_class32"
            | "#32768"
            | "#32769"
            | "IME"
            | "MSCTFIME UI"
            | "Rusty Recorder"
            | "RustyRecorderBar"
            | "RustyRecorderChoices"
    )
}
unsafe fn window_source(hwnd: Handle, pid: u32, app: &str) -> Option<Source> {
    if hwnd == GetShellWindow() || hwnd == GetDesktopWindow() {
        return None;
    }
    let monitor = MonitorFromWindow(hwnd, 0);
    if monitor == 0 {
        return None;
    }
    let style = GetWindowLongPtrW(hwnd, -16) as u32;
    let ex = GetWindowLongPtrW(hwnd, -20) as u32;
    let owned = GetWindow(hwnd, GW_OWNER) != 0;
    let fullscreen = if style & WS_POPUP != 0 {
        let mut r = Rect::default();
        GetWindowRect(hwnd, &mut r) != 0
            && placement::monitor_info(monitor).is_some_and(|m| m.bounds == r)
    } else {
        false
    };
    if !normal_window(style, ex, owned, fullscreen) {
        return None;
    }
    let mut class = [0; 256];
    let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
    if len <= 0 {
        return None;
    }
    let class = String::from_utf16_lossy(&class[..len as usize]);
    if !user_class(&class) {
        return None;
    }
    if class == "#32770" && ex & WS_EX_APPWINDOW == 0 && style & WS_THICKFRAME == 0 {
        return None;
    }
    let app_name = app.to_ascii_lowercase();
    if matches!(
        app_name.as_str(),
        "shellexperiencehost"
            | "startmenuexperiencehost"
            | "searchhost"
            | "searchapp"
            | "textinputhost"
            | "lockapp"
            | "widgets"
            | "widgetservice"
            | "systemsettingsbroker"
            | "sihost"
            | "dwm"
            | "ctfmon"
            | "runtimebroker"
    ) {
        return None;
    }
    if app_name == "explorer" && !matches!(class.as_str(), "CabinetWClass" | "ExploreWClass") {
        return None;
    }
    let mut affinity = 0;
    if GetWindowDisplayAffinity(hwnd, &mut affinity) != 0 && affinity != 0 {
        return None;
    }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return None;
    }
    let mut buf = vec![0; len as usize + 1];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
    if n <= 0 {
        return None;
    }
    let text = String::from_utf16_lossy(&buf[..n as usize]);
    let title = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return None;
    }
    let label = match app_name.as_str() {
        "explorer" => "File Explorer",
        "applicationframehost" | "" => "",
        _ => app,
    };
    let name = if label.is_empty() || title.to_lowercase().contains(&label.to_lowercase()) {
        title
    } else {
        format!("{title}  ·  {label}")
    };
    let source = Source::window(hwnd, pid, name);
    source.target.geometry(Preset::Hd30).ok()?;
    Some(source)
}
pub unsafe fn sources() -> Vec<Source> {
    struct Inventory {
        filter: Option<Option<u32>>,
        apps: std::collections::HashMap<u32, String>,
        items: Vec<Source>,
    }
    unsafe extern "system" fn visit(h: Handle, data: isize) -> i32 {
        let list = &mut *(data as *mut Inventory);
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == 0
            || pid == std::process::id()
            || list.filter.is_some_and(|v| v != Some(pid))
            || IsWindowVisible(h) == 0
            || IsIconic(h) != 0
        {
            return 1;
        }
        let app = list
            .apps
            .entry(pid)
            .or_insert_with(|| app_label(pid).unwrap_or_default());
        if let Some(source) = window_source(h, pid, app) {
            list.items.push(source);
        }
        1
    }
    let mut list = Inventory {
        filter: std::env::args()
            .find_map(|arg| arg.strip_prefix("--window-pid=").map(|p| p.parse().ok())),
        apps: Default::default(),
        items: Vec::new(),
    };
    EnumWindows(visit, &mut list as *mut _ as isize);
    list.items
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
    fn window_picker_styles() {
        let normal = WS_CAPTION | WS_THICKFRAME | WS_SYSMENU;
        assert!(normal_window(normal, 0, false, false));
        assert!(normal_window(WS_POPUP, WS_EX_APPWINDOW, false, false));
        assert!(normal_window(WS_POPUP, 0, false, true));
        assert!(!normal_window(WS_POPUP, 0, false, false));
        assert!(!normal_window(normal, 0, true, false));
        assert!(!normal_window(
            normal | WS_CHILD,
            WS_EX_APPWINDOW,
            false,
            false
        ));
        for style in [WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW] {
            assert!(!normal_window(
                normal,
                style | WS_EX_APPWINDOW,
                false,
                false
            ));
        }
        for class in [
            "WorkerW",
            "Progman",
            "Shell_TrayWnd",
            "Rusty Recorder",
            "RustyRecorderChoices",
        ] {
            assert!(!user_class(class));
        }
        assert!(user_class("CabinetWClass"));
        assert!(user_class("ApplicationFrameWindow"));
    }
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
