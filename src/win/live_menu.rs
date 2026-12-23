use super::*;

pub enum AudioChoice {
    Off,
    Mute,
    Enable(audio::Endpoint),
}
pub enum Choice {
    Camera(Option<export::device::Device>),
    Style(usize),
    Audio(usize, AudioChoice),
    Delay(u8),
    Source(Source),
}
#[derive(Clone, Copy, Default)]
pub struct Delay(Option<u8>);
impl Delay {
    pub fn seconds(self) -> u8 {
        self.0.unwrap_or(3)
    }
    pub fn label(self) -> String {
        match self.seconds() {
            0 => "No delay".into(),
            n => format!("{n} sec"),
        }
    }
}
struct Row {
    title: String,
    icon: isize,
    selected: bool,
    choice: Option<Choice>,
}
impl Row {
    fn new(title: impl Into<String>, icon: isize, selected: bool, choice: Choice) -> Self {
        Self {
            title: title.into(),
            icon,
            selected,
            choice: Some(choice),
        }
    }
}
pub(super) struct Picker {
    hwnd: Handle,
    anchor: Handle,
    rows: Vec<Row>,
    buttons: Vec<Handle>,
    more: Handle,
    offset: usize,
    hot: Handle,
}
const OFF: isize = 1;
const SPEAKER: isize = 2;
const MIC: isize = 3;
const CLOCK: isize = 4;
const DISPLAY: isize = 5;
const WINDOW: isize = 6;
const SELECTED: isize = 16;
const BLUE: u32 = 0x69baff;
const PANEL: u32 = 0x19191d;
const MORE: usize = 101;
const HEADER: usize = 100;
const HINT: usize = 102;
const COUNT: usize = 103;
#[link(name = "user32")]
extern "system" {
    fn SetLayeredWindowAttributes(h: Handle, key: u32, alpha: u8, flags: u32) -> i32;
    fn UpdateWindow(h: Handle) -> i32;
}
#[derive(Clone, Copy, PartialEq)]
enum Popup {
    Menu,
    Hint,
    Countdown,
}

const CHOOSE: u32 = 0x8006;

pub(super) unsafe fn clock_icon(d: &canvas::Canvas, x: f32, y: f32, color: u32) {
    d.circle(x, y + 1., 8., color, 1.6);
    d.stroke(&[(x - 3., y - 10.), (x + 3., y - 10.)], 1.7, color);
    d.stroke(&[(x, y - 10.), (x, y - 7.)], 1.6, color);
    d.stroke(&[(x + 5., y - 5.), (x + 7., y - 7.)], 1.6, color);
}
unsafe fn icon(d: &canvas::Canvas, id: isize, x: f32, y: f32, ink: u32, fill: u32) {
    let line = |points: &[(f32, f32)]| d.stroke(points, 1.65, ink);
    let (i, j) = (x as i32, y as i32);
    match id {
        OFF => {
            d.circle(x, y, 8., ink, 1.6);
            line(&[(x - 5., y + 5.), (x + 5., y - 5.)]);
        }
        SPEAKER => {
            d.polygon(
                &[
                    (x - 9., y - 3.),
                    (x - 5., y - 3.),
                    (x, y - 7.),
                    (x, y + 7.),
                    (x - 5., y + 3.),
                    (x - 9., y + 3.),
                ],
                ink,
            );
            for r in [4., 8.] {
                line(&[
                    (x + r * 0.65, y - r * 0.75),
                    (x + r * 0.92, y - r * 0.4),
                    (x + r, y),
                    (x + r * 0.92, y + r * 0.4),
                    (x + r * 0.65, y + r * 0.75),
                ]);
            }
        }
        MIC => {
            d.box_at(Rect(i - 4, j - 10, i + 4, j + 3), ink, 4);
            d.box_at(Rect(i - 2, j - 8, i + 2, j + 1), fill, 2);
            line(&[
                (x - 7., y - 2.),
                (x - 7., y),
                (x - 5., y + 4.),
                (x - 2., y + 5.),
                (x + 2., y + 5.),
                (x + 5., y + 4.),
                (x + 7., y),
                (x + 7., y - 2.),
            ]);
            line(&[(x, y + 5.), (x, y + 9.)]);
            line(&[(x - 4., y + 9.), (x + 4., y + 9.)]);
        }
        CLOCK => {
            clock_icon(d, x, y, ink);
            line(&[(x, y - 4.), (x, y + 1.), (x + 3., y + 3.)]);
        }
        _ => {
            d.box_at(Rect(i - 9, j - 7, i + 9, j + 6), ink, 3);
            d.box_at(Rect(i - 7, j - 5, i + 7, j + 4), fill, 1);
            if id == DISPLAY {
                line(&[(x, y + 5.), (x, y + 8.)]);
                line(&[(x - 5., y + 8.), (x + 5., y + 8.)]);
            } else {
                line(&[(x - 7., y - 2.), (x + 7., y - 2.)]);
            }
        }
    }
}
unsafe extern "system" fn popup_proc(h: Handle, id: u32, w: usize, l: isize) -> isize {
    if let Some(answer) = overlay_background(h, id, w) {
        return answer;
    }
    match id {
        0x111 if l != 0 && w >> 16 == 0 => {
            PostMessageW(h, CHOOSE, w, 0);
            return 0;
        }
        0x10 | 0x2e0 | 0x7e | 0x1a => {
            PostMessageW(h, CHOOSE, 0, 0);
            return 0;
        }
        0x2b => {}
        _ => return DefWindowProcW(h, id, w, l),
    }
    let item = &*(l as *const DrawItem);
    let Some(mut d) = canvas::Canvas::new() else {
        return 0;
    };
    let Rect(_, _, w, b) = item.rect;
    if !d.begin(item.dc, w, b) {
        return 0;
    }
    let unit = GetWindowLongPtrW(h, -21).max(1) as f32 / 1000.;
    d.sx = unit;
    d.sy = unit;
    d.unit = unit;
    let width = (w as f32 / unit).round() as i32;
    let height = (b as f32 / unit).round() as i32;
    let mut buf = [0; 1024];
    let n = GetWindowTextW(item.hwnd, buf.as_mut_ptr(), 1024);
    let title = String::from_utf16_lossy(&buf[..n as usize]);
    d.box_at(Rect(0, 0, width + 2, height + 2), PANEL, 0);
    let flags = GetWindowLongPtrW(item.hwnd, -21);
    let selected = flags & SELECTED != 0;
    let hot = hovered(item.hwnd);
    let focus = GetFocus() == item.hwnd;
    let ink = if selected || hot || focus {
        BLUE
    } else {
        0xececf2
    };
    if item.id as usize == COUNT {
        d.box_at(Rect(0, 0, width + 2, height + 2), 0x090b10, 0);
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        d.circle(cx, cy, 88., 0x262c37, 1.6);
        d.circle(cx, cy, 83., 0x489fff, 2.);
        d.text(
            Rect(0, 13, width, height - 37),
            &title,
            if title.len() == 2 { 90 } else { 104 },
            0xffffff,
            true,
        );
        d.text(
            Rect(0, height - 62, width, height - 38),
            "GET READY",
            12,
            0x8acaff,
            true,
        );
    } else if item.id as usize == HINT {
        let limit = ((width - 12) / 7).max(10) as usize;
        let caption = if title.chars().count() > limit {
            format!("{}…", title.chars().take(limit - 1).collect::<String>())
        } else {
            title
        };
        d.text(Rect(4, 0, width - 4, height), &caption, 13, 0xe1e6ef, true);
    } else if item.id as usize == HEADER {
        let (title, note) = title.split_once('\n').unwrap_or((&title, ""));
        d.text(Rect(11, 1, width - 6, 25), title, 13, 0xb3b7c4, false);
        d.text(
            Rect(11, 24, width - 6, height - 4),
            note,
            13,
            0xa5a9b7,
            false,
        );
    } else {
        let fill = match (selected, hot || focus) {
            (true, true) => 0x1a3a59,
            (true, false) => 0x142d46,
            (false, true) => 0x202e40,
            _ => PANEL,
        };
        if focus {
            d.box_at(Rect(0, 1, width, height - 1), BLUE, 12);
        }
        d.box_at(Rect(1, 2, width - 1, height - 2), fill, 11);
        if item.id as usize == MORE {
            d.text(Rect(4, 0, width - 4, height), &title, 13, BLUE, true);
        } else {
            let mid = height as f32 / 2.;
            icon(&d, flags & 15, 23., mid, ink, fill);
            let limit = ((width - 79) / 9).max(10) as usize;
            let count = title.chars().count();
            if count > limit {
                let first = title.chars().take(limit).collect::<String>();
                let rest = title.chars().skip(limit);
                let second = if count > limit * 2 {
                    format!(
                        "{}…{}",
                        rest.take(limit - 10).collect::<String>(),
                        title.chars().skip(count - 9).collect::<String>()
                    )
                } else {
                    rest.collect()
                };
                d.text(
                    Rect(45, 2, width - 30, height / 2 + 1),
                    &first,
                    14,
                    ink,
                    false,
                );
                d.text(
                    Rect(45, height / 2 - 1, width - 30, height - 2),
                    &second,
                    13,
                    if selected { BLUE } else { 0xb4b9c6 },
                    false,
                );
            } else {
                d.text(Rect(45, 0, width - 30, height), &title, 15, ink, false);
            }
            if selected {
                let x = width as f32 - 19.;
                d.stroke(
                    &[(x - 5., mid), (x - 1., mid + 4.), (x + 6., mid - 4.)],
                    2.,
                    BLUE,
                );
            }
        }
    }
    d.end();
    1
}
unsafe fn popup(parent: Handle, title: &str, rect: Rect, unit: f32, kind: Popup) -> Option<Handle> {
    let class = wide("RustyRecorderChoices");
    let instance = GetModuleHandleW(0);
    static REGISTER: std::sync::Once = std::sync::Once::new();
    REGISTER.call_once(|| {
        let wc = Class {
            style: 3,
            proc: popup_proc,
            extra: 0,
            win: 0,
            instance,
            icon: 0,
            cursor: LoadCursorW(0, 32512),
            brush: CreateSolidBrush(0x1d1919),
            menu: 0,
            name: class.as_ptr(),
        };
        RegisterClassW(&wc);
    });

    let Rect(x, y, right, bottom) = rect;
    let width = right - x;
    let height = bottom - y;
    let hwnd = CreateWindowExW(
        match kind {
            Popup::Menu => 0x88,
            Popup::Hint => 0x080000a8,
            Popup::Countdown => 0x080800a8,
        },
        class.as_ptr(),
        wide(title).as_ptr(),
        0x82000000,
        x,
        y,
        width,
        height,
        parent,
        0,
        instance,
        0,
    );
    if hwnd == 0 {
        return None;
    }
    if (kind == Popup::Countdown && SetLayeredWindowAttributes(hwnd, 0, 222, 2) == 0)
        || exclude_control_window(hwnd).is_err()
    {
        DestroyWindow(hwnd);
        return None;
    }
    SetWindowLongPtrW(hwnd, -21, (unit * 1000.).round() as isize);
    let radius = (unit
        * match kind {
            Popup::Hint => 17.,
            Popup::Menu => 34.,
            Popup::Countdown => 64.,
        })
    .round() as i32;
    let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius, radius);
    if region != 0 && SetWindowRgn(hwnd, region, 1) == 0 {
        DeleteObject(region);
    }
    Some(hwnd)
}
impl Picker {
    fn owns(&self, h: Handle) -> bool {
        h != 0 && (h == self.hwnd || h == self.more || self.buttons.contains(&h))
    }
    unsafe fn refresh(&self) {
        for (index, &button) in self.buttons.iter().enumerate() {
            let row = &self.rows[self.offset + index];
            SetWindowLongPtrW(
                button,
                -21,
                row.icon | if row.selected { SELECTED } else { 0 },
            );
            SetWindowTextW(button, wide(&row.title).as_ptr());
            InvalidateRect(button, 0, 0);
        }
        if self.more != 0 {
            let title = format!(
                "{}–{} of {}    •    {}",
                self.offset + 1,
                self.offset + self.buttons.len(),
                self.rows.len(),
                if self.offset + self.buttons.len() == self.rows.len() {
                    "Back to top ↑"
                } else {
                    "More ↓"
                }
            );
            SetWindowTextW(self.more, wide(&title).as_ptr());
            InvalidateRect(self.more, 0, 0);
        }
    }
    unsafe fn focus(&mut self, index: usize) {
        let index = index.min(self.rows.len() - 1);
        let first = self.offset;
        self.offset = self
            .offset
            .min(index)
            .max((index + 1).saturating_sub(self.buttons.len()));
        if first != self.offset {
            self.refresh();
        }
        SetFocus(self.buttons[index - self.offset]);
    }
    unsafe fn open(
        anchor: Handle,
        parent: Handle,
        title: &str,
        note: &str,
        rows: Vec<Row>,
    ) -> Option<Self> {
        if rows.is_empty() {
            return None;
        }
        let instance = GetModuleHandleW(0);
        let mut r = Rect::default();
        GetWindowRect(anchor, &mut r);
        let work = placement::work_area(r)?;
        let gap = 6;
        let above = r.1 - work.1 - gap;
        let below = work.3 - r.3 - gap;
        let available = above.max(below);
        if available < 100 {
            return None;
        }
        let logical = if note.is_empty() { 284 } else { 404 };
        let unit = (GetDpiForWindow(anchor) as f32 / 96.)
            .min((work.2 - work.0) as f32 / logical as f32)
            .min(available as f32 / 166.);
        let px = |n: i32| (unit * n as f32).round() as i32;
        let pad = px(10);
        let width = px(logical);
        let header = px(if note.is_empty() { 30 } else { 49 });
        let row = px(if note.is_empty() { 42 } else { 48 });
        let room = (available - 2 * pad - header).max(row);
        let more = if rows.len() > (room / row).min(8) as usize {
            px(34)
        } else {
            0
        };
        let count = rows.len().min(((room - more) / row).clamp(1, 8) as usize);
        let height = pad * 2 + header + row * count as i32 + more;
        let x = ((r.0 + r.2 - width) / 2).clamp(work.0, work.2 - width);
        let y = if below >= height {
            r.3 + gap
        } else {
            r.1 - gap - height
        };
        let hwnd = popup(
            parent,
            title,
            Rect(x, y, x + width, y + height),
            unit,
            Popup::Menu,
        )?;
        let button = |id: usize, y: i32, height: i32| {
            CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("").as_ptr(),
                0x5000000b,
                pad,
                y,
                width - 2 * pad,
                height,
                hwnd,
                id as Handle,
                instance,
                0,
            )
        };
        let heading = button(HEADER, pad, header);
        let buttons: Vec<_> = (0..count)
            .map(|j| button(j + 1, pad + header + j as i32 * row, row))
            .collect();
        let more_button = if more > 0 {
            button(MORE, height - pad - more, more)
        } else {
            0
        };
        if heading == 0 || buttons.contains(&0) || (more > 0 && more_button == 0) {
            DestroyWindow(hwnd);
            return None;
        }
        SetWindowTextW(heading, wide(&format!("{title}\n{note}")).as_ptr());
        EnableWindow(heading, 0);
        let initial = rows.iter().position(|v| v.selected).unwrap_or(0);
        let mut menu = Self {
            hwnd,
            anchor,
            rows,
            buttons,
            more: more_button,
            offset: 0,
            hot: 0,
        };
        menu.refresh();
        reveal(hwnd, 5);
        SetForegroundWindow(hwnd);
        menu.focus(initial);
        Some(menu)
    }
}
impl Bar {
    pub(super) unsafe fn dismiss_picker(&mut self) {
        if let Some(m) = self.menu.take() {
            DestroyWindow(m.hwnd);
        }
        self.tip_for = -1;
    }
    pub(super) unsafe fn clear_popups(&mut self) {
        self.starting_notice = false;
        self.dismiss_picker();
        if let Some((h, _)) = self.notice.take() {
            DestroyWindow(h);
        }
        if self.tip != 0 {
            DestroyWindow(self.tip);
            self.tip = 0;
        }
    }
    pub(super) unsafe fn poll_menu(&mut self) {
        if self
            .notice
            .is_some_and(|(_, start)| start.elapsed().as_secs() >= 5)
        {
            if let Some((h, _)) = self.notice.take() {
                DestroyWindow(h);
            }
        }
        if let Some(scan) = &self.lens.scan {
            let result = match scan.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Camera list interrupted. Reopen to retry.".into()))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.lens.scan = None;
                match result {
                    Ok(devices) => self.lens.devices = devices,
                    Err(e) => self.lens.scan_error = Some(e),
                }
                if self
                    .menu
                    .as_ref()
                    .is_some_and(|m| m.anchor == self.webcam && m.owns(GetFocus()))
                {
                    self.webcam_menu();
                }
            }
        }
        if let Some(menu) = &mut self.menu {
            if !menu.owns(GetFocus()) {
                self.dismiss_picker();
                return;
            }
            let hot = menu
                .buttons
                .iter()
                .copied()
                .chain([menu.more])
                .find(|v| *v != 0 && hovered(*v))
                .unwrap_or(0);
            if hot != menu.hot {
                for button in [hot, menu.hot] {
                    if button != 0 {
                        InvalidateRect(button, 0, 0);
                    }
                }
                menu.hot = hot;
            }
        }
    }
    pub unsafe fn open_menu(&mut self, anchor: Handle, live: bool, source: Option<&Source>) {
        let toggle = self.menu.as_ref().is_some_and(|m| m.anchor == anchor);
        self.clear_popups();
        if toggle || self.counter != 0 || IsWindowEnabled(anchor) == 0 {
            return;
        }
        let mut rows = Vec::new();
        let title;
        let mut note = String::new();
        if anchor == self.timer && !live {
            title = "COUNTDOWN DELAY";
            for seconds in [0, 3, 5, 10] {
                rows.push(Row::new(
                    Delay(Some(seconds)).label(),
                    CLOCK,
                    self.delay.seconds() == seconds,
                    Choice::Delay(seconds),
                ));
            }
        } else if anchor == self.webcam && !live {
            if !self.lens.enabled() && self.lens.scan.is_none() {
                self.lens.scan_error = None;
                match export::device::list() {
                    Ok(scan) => self.lens.scan = Some(scan),
                    Err(e) => self.lens.scan_error = Some(e),
                }
            }
            self.webcam_menu();
            return;
        } else if anchor == self.source && !live {
            title = "RECORDING SOURCE";
            note = "Select a window or a full display".into();
            for item in choices() {
                let icon = if item.target.window().is_some() {
                    WINDOW
                } else {
                    DISPLAY
                };
                let selected = source.is_some_and(|s| s.target == item.target);
                rows.push(Row::new(
                    item.name.clone(),
                    icon,
                    selected,
                    Choice::Source(item),
                ));
            }
        } else if let Some(i) = self.sound.iter().position(|h| *h == anchor) {
            title = if i == 0 {
                "COMPUTER AUDIO"
            } else {
                "MICROPHONE"
            };
            note = if i == 0 {
                "Includes all apps on this output"
            } else {
                "Select a microphone to record it"
            }
            .into();
            let icon = if i == 0 { SPEAKER } else { MIC };
            let selected = self.devices[i].as_ref();
            rows.push(Row::new(
                "Off",
                OFF,
                selected.is_none(),
                Choice::Audio(i, AudioChoice::Off),
            ));
            if let Some(endpoint) = selected.filter(|_| live) {
                let action = if AudioIcon::read(anchor) == AudioIcon::Muted {
                    "Unmute"
                } else {
                    "Mute"
                };
                note = "Turn off before changing devices".into();
                rows.push(Row::new(
                    format!("{action}  ·  {}", endpoint.name),
                    icon,
                    true,
                    Choice::Audio(i, AudioChoice::Mute),
                ));
            } else {
                match audio::devices(i) {
                    Ok(devices) if !devices.is_empty() => {
                        for endpoint in devices {
                            let active = selected.is_some_and(|d| d.id == endpoint.id);
                            rows.push(Row::new(
                                endpoint.name.clone(),
                                icon,
                                active,
                                Choice::Audio(i, AudioChoice::Enable(endpoint)),
                            ));
                        }
                    }
                    _ => note = "No active device. Check Windows sound settings.".into(),
                }
            }
        } else {
            return;
        }
        self.menu = Picker::open(anchor, self.root, title, &note, rows);
    }
    pub unsafe fn live_menu_message(&self, msg: &Msg) -> bool {
        self.menu.as_ref().is_some_and(|m| m.owns(msg.hwnd))
    }
    pub unsafe fn take_choice(&mut self, msg: &Msg) -> Option<Choice> {
        let m = self.menu.as_mut()?;
        let focus = m.offset + m.buttons.iter().position(|v| *v == GetFocus()).unwrap_or(0);
        let n = m.rows.len();
        let count = m.buttons.len();
        let index = match (msg.id, msg.w) {
            (CHOOSE, 0) | (0x100, 27) | (0x10, _) => None,
            (CHOOSE, MORE) => {
                m.offset = if m.offset + count == n {
                    0
                } else {
                    (m.offset + count).min(n - count)
                };
                m.refresh();
                m.focus(m.offset);
                return None;
            }
            (CHOOSE, j) if (1..=count).contains(&j) => Some(m.offset + j - 1),
            (0x100, 13 | 32) if msg.l & (1 << 30) == 0 => Some(focus),
            (0x100, 9 | 38 | 40 | 33 | 34 | 35 | 36) => {
                let index = match msg.w {
                    36 => 0,
                    35 => n - 1,
                    33 => focus.saturating_sub(count),
                    34 => (focus + count).min(n - 1),
                    38 => (focus + n - 1) % n,
                    9 if GetKeyState(16) < 0 => (focus + n - 1) % n,
                    _ => (focus + 1) % n,
                };
                m.focus(index);
                return None;
            }
            (0x20a, _) => {
                let down = ((msg.w >> 16) as i16) < 0;
                m.offset = if down {
                    (m.offset + 1).min(n - count)
                } else {
                    m.offset.saturating_sub(1)
                };
                m.refresh();
                m.focus(focus.clamp(m.offset, m.offset + count - 1));
                return None;
            }
            (0x100 | 0x101, 13 | 32) => return None,
            _ => {
                DispatchMessageW(msg);
                return None;
            }
        };
        let result = index
            .and_then(|v| m.rows.get_mut(v))
            .and_then(|r| r.choice.take());
        let anchor = m.anchor;
        self.dismiss_picker();
        SetFocus(anchor);
        result
    }
    pub unsafe fn set_delay(&mut self, seconds: u8) {
        self.delay = Delay(Some(seconds));
        self.update_delay();
    }
    pub(super) unsafe fn update_delay(&self) {
        SetWindowLongPtrW(self.timer, -21, self.delay.seconds() as isize);
        SetWindowTextW(
            self.timer,
            wide(&format!("Countdown • {}", self.delay.label())).as_ptr(),
        );
        InvalidateRect(self.timer, 0, 0);
    }

    pub(super) unsafe fn hint(&self, anchor: Handle, text: &str) -> Option<Handle> {
        let mut r = Rect::default();
        GetWindowRect(anchor, &mut r);
        let rect = self.tip_rect(r, text.chars().count() as i32)?;
        let unit = GetDpiForWindow(self.root) as f32 / 96.;
        let hwnd = popup(self.root, text, rect, unit, Popup::Hint)?;
        let child = CreateWindowExW(
            0,
            wide("BUTTON").as_ptr(),
            wide(text).as_ptr(),
            0x5800000b,
            0,
            0,
            rect.2 - rect.0,
            rect.3 - rect.1,
            hwnd,
            HINT as Handle,
            GetModuleHandleW(0),
            0,
        );
        if child == 0 {
            DestroyWindow(hwnd);
            return None;
        }
        reveal(hwnd, 8);
        Some(hwnd)
    }
    pub unsafe fn clear_camera_notice(&mut self) {
        if self.starting_notice {
            if let Some((h, _)) = self.notice.take() {
                DestroyWindow(h);
            }
            self.starting_notice = false;
        }
    }
    unsafe fn show_camera_start(&mut self) {
        self.webcam_notice("Starting webcam…");
        self.starting_notice = true;
    }
    pub unsafe fn webcam_notice(&mut self, text: &str) {
        self.clear_popups();
        self.notice = self.hint(self.webcam, text).map(|h| (h, Instant::now()));
    }
    pub unsafe fn webcam_menu(&mut self) {
        if IsWindowEnabled(self.webcam) == 0 {
            return;
        }
        self.clear_popups();
        let mut rows = vec![Row::new(
            "Off",
            DISPLAY,
            !self.lens.enabled() && self.lens.failure.is_none(),
            Choice::Camera(None),
        )];
        let note = if let Some(e) = &self.lens.failure {
            if let Some(d) = self.lens.selected.clone() {
                rows.push(Row::new(
                    format!("Retry · {}", d.name),
                    WINDOW,
                    false,
                    Choice::Camera(Some(d)),
                ));
            }
            e.clone()
        } else if self.lens.enabled() {
            if self.lens.live() {
                format!("{} • Drag preview to position", self.lens.name())
            } else {
                format!("Starting {}…", self.lens.name())
            }
        } else if let Some(err) = &self.lens.scan_error {
            err.clone()
        } else if self.lens.scan.is_some() {
            "Looking for webcams…".into()
        } else if self.lens.devices.is_empty() {
            "No webcams available".into()
        } else {
            "Select a camera to enable live video".into()
        };
        for (i, d) in self.lens.devices.iter().enumerate() {
            let selected = self.lens.selected.as_ref() == Some(d);
            if selected && self.lens.failure.is_some() {
                continue;
            }
            rows.push(Row::new(
                format!("{} · {}", i + 1, d.name),
                WINDOW,
                self.lens.live() && selected,
                Choice::Camera(Some(d.clone())),
            ));
        }
        if self.lens.live() {
            let s = self.lens.style;
            for (i, title) in [
                format!("Shape · {}", s.name()),
                format!("Smaller · {}%", s.scale),
                "Larger".into(),
                format!("Less inset · {}%", s.padding),
                "More inset".into(),
                "Center".into(),
                "Bottom right".into(),
            ]
            .into_iter()
            .enumerate()
            {
                rows.push(Row::new(title, DISPLAY, false, Choice::Style(i)))
            }
        }
        self.menu = Picker::open(self.webcam, self.root, "WEBCAM", &note, rows);
    }
    pub unsafe fn webcam_choice(&mut self, choice: Choice) {
        if IsWindowEnabled(self.webcam) == 0 {
            return;
        }
        self.lens.failure = None;
        let result = match choice {
            Choice::Camera(Some(d))
                if self.lens.enabled() && self.lens.selected.as_ref() == Some(&d) =>
            {
                Ok(())
            }
            Choice::Camera(Some(d)) => {
                let r = self.lens.enable(self.root, d);
                if r.is_ok() {
                    self.show_camera_start();
                }
                r
            }
            Choice::Camera(None) => {
                self.lens.stop();
                self.webcam_notice("Webcam off");
                Ok(())
            }
            Choice::Style(i) => {
                let s = &mut self.lens.style;
                match i {
                    0 => s.shape = (s.shape + 1) % 4,
                    1 => s.scale = (s.scale - 5).max(10),
                    2 => s.scale = (s.scale + 5).min(65),
                    3 => s.padding = s.padding.saturating_sub(1),
                    4 => s.padding = (s.padding + 1).min(15),
                    5 => {
                        s.x = 0;
                        s.y = 0;
                    }
                    _ => {
                        s.x = 50;
                        s.y = 50;
                    }
                }
                self.webcam_menu();
                return;
            }
            _ => return,
        };
        if let Err(e) = result {
            self.lens.stop();
            self.lens.failure = Some(e.clone());
            self.webcam_notice(&e);
        }
        self.sync_webcam();
    }
    pub unsafe fn audio_error(&mut self, i: usize) {
        self.clear_popups();
        let text = format!("{} unavailable • Off • Video continues", audio::NAMES[i]);
        self.notice = self.hint(self.sound[i], &text).map(|h| (h, Instant::now()));
    }
}

impl Bar {
    unsafe fn lock_start_controls(&mut self) {
        self.tip_for = -1;
        for button in self.sound {
            EnableWindow(button, 0);
        }
        SetWindowTextW(self.record, wide("Cancel").as_ptr());
        SetWindowTextW(self.dismiss, wide("Cancel recording start").as_ptr());
        InvalidateRect(self.record, 0, 0);
    }
    pub unsafe fn wait_for_camera(&mut self) {
        self.lock_start_controls();
        self.show_camera_start();
    }
    pub unsafe fn hide_countdown(&mut self) -> bool {
        if self.counter == 0 {
            return true;
        }
        ShowWindow(self.counter, 0);
        if DestroyWindow(self.counter) == 0 {
            return false;
        }
        self.counter = 0;
        true
    }
    pub unsafe fn countdown_label(&mut self, target: Target, step: u8) -> bool {
        let Some(Rect(l, t, r, b)) = target.countdown_bounds() else {
            return false;
        };
        let center = ((l + r) / 2, (t + b) / 2);
        if self.counter == 0 {
            let rect = Rect(
                center.0 - 104,
                center.1 - 104,
                center.0 + 104,
                center.1 + 104,
            );
            let Some(hwnd) = popup(
                self.root,
                "Rusty Recorder countdown",
                rect,
                1.,
                Popup::Countdown,
            ) else {
                return false;
            };
            self.counter = hwnd;
            let number = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("").as_ptr(),
                0x5800000b,
                0,
                0,
                208,
                208,
                hwnd,
                COUNT as Handle,
                GetModuleHandleW(0),
                0,
            );
            if number == 0 {
                return false;
            }
            self.lock_start_controls();
            SetForegroundWindow(self.root);
            SetFocus(self.record);
        }
        let hwnd = self.counter;
        let number = GetDlgItem(hwnd, COUNT as i32);
        if number == 0 || exclude_control_window(hwnd).is_err() {
            return false;
        }
        let unit = (GetDpiForWindow(hwnd) as f32 / 96.).min((r - l).min(b - t) as f32 / 208.);
        let side = (208. * unit).round() as i32;
        let radius = (64. * unit).round() as i32;
        SetWindowLongPtrW(hwnd, -21, (unit * 1000.).round() as isize);
        if SetWindowPos(
            hwnd,
            -1,
            center.0 - side / 2,
            center.1 - side / 2,
            side,
            side,
            0x10,
        ) == 0
            || SetWindowPos(number, 0, 0, 0, side, side, 0x14) == 0
        {
            return false;
        }
        let region = CreateRoundRectRgn(0, 0, side + 1, side + 1, radius, radius);
        if region != 0 && SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
        }
        if SetWindowTextW(number, wide(&step.to_string()).as_ptr()) == 0 {
            return false;
        }
        reveal(hwnd, 8);
        InvalidateRect(number, 0, 0);
        UpdateWindow(number);
        IsWindowVisible(hwnd) != 0
    }
}
