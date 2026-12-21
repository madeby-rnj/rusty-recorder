use super::*;
pub enum AudioChoice {
    Off,
    Mute,
    Enable(audio::Endpoint),
}
pub(super) struct Picker {
    hwnd: Handle,
    index: usize,
    choices: Vec<Option<AudioChoice>>,
}
impl Bar {
    unsafe fn dismiss_picker(&mut self) {
        if let Some(menu) = self.menu.take() {
            DestroyWindow(menu.hwnd);
        }
        self.tip_for = -1;
    }
    pub unsafe fn audio_error(&mut self, i: usize) {
        self.dismiss_picker();
        if let Some((h, _)) = self.notice.take() {
            DestroyWindow(h);
        }
        if self.tip != 0 {
            DestroyWindow(self.tip);
            self.tip = 0;
        }
        let mut r = Rect::default();
        GetWindowRect(self.sound[i], &mut r);
        if let Some(Rect(x, y, right, bottom)) = self.tip_rect(r) {
            let text = format!("{} unavailable • Off • Video continues", audio::NAMES[i]);
            let h = CreateWindowExW(
                0x080000a8,
                wide("STATIC").as_ptr(),
                wide(&text).as_ptr(),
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
            if h != 0 {
                if exclude_control_window(h) {
                    ShowWindow(h, 8);
                    self.notice = Some((h, Instant::now()));
                } else {
                    DestroyWindow(h);
                }
            }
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
        if self.menu.as_ref().is_some_and(|m| GetFocus() != m.hwnd) {
            self.dismiss_picker();
        }
    }
    pub unsafe fn live_menu(&mut self, i: usize) {
        self.dismiss_picker();
        if let Some((h, _)) = self.notice.take() {
            DestroyWindow(h);
        }
        if self.tip != 0 {
            DestroyWindow(self.tip);
            self.tip = 0;
        }
        let mut rows = Vec::new();
        let label = audio::NAMES[i];
        if let Some(device) = &self.devices[i] {
            let action = if AudioIcon::read(self.sound[i]) == AudioIcon::Muted {
                "Unmute"
            } else {
                "Mute"
            };
            rows.push((format!("Off   •   Stop {label}"), Some(AudioChoice::Off)));
            rows.push((
                format!("{action}   •   {}", device.name),
                Some(AudioChoice::Mute),
            ));
        } else {
            let Ok(devices) = audio::devices(i) else {
                self.audio_error(i);
                return;
            };
            if devices.is_empty() {
                self.audio_error(i);
                return;
            }
            rows.push((format!("{label}   •   Keep off"), None));
            for d in devices {
                let prefix = if i == 0 {
                    "On • All output audio"
                } else {
                    "On • Microphone"
                };
                rows.push((
                    format!("{prefix}   •   {}", d.name),
                    Some(AudioChoice::Enable(d)),
                ));
            }
        }
        let mut rect = Rect::default();
        GetWindowRect(self.sound[i], &mut rect);
        let Some(work) = placement::work_area(rect) else {
            return;
        };
        let dpi = GetDpiForWindow(self.root) as i32;
        let width = (460 * dpi / 96).min(work.2 - work.0);
        let h = CreateWindowExW(
            0x88,
            wide("LISTBOX").as_ptr(),
            wide(label).as_ptr(),
            0x80a00100,
            0,
            0,
            width,
            1,
            self.root,
            0,
            GetModuleHandleW(0),
            0,
        );
        if h == 0 {
            self.audio_error(i);
            return;
        }
        if !exclude_control_window(h) {
            DestroyWindow(h);
            self.audio_error(i);
            return;
        }
        SendMessageW(h, 0x30, GetStockObject(17) as usize, 0);
        let mut choices = Vec::new();
        for (title, item) in rows {
            let index = SendMessageW(h, 0x180, 0, wide(&title).as_ptr() as isize);
            if index != choices.len() as isize {
                DestroyWindow(h);
                self.audio_error(i);
                return;
            }
            choices.push(item);
        }
        let row = SendMessageW(h, 0x1a1, 0, 0).max(16) as i32;
        let height = (row * choices.len().min(10) as i32 + 6).min(work.3 - work.1);
        let top = if rect.3 + height + 6 <= work.3 {
            rect.3 + 5
        } else {
            (rect.1 - height - 5).max(work.1)
        };
        let left = ((rect.0 + rect.2 - width) / 2).clamp(work.0, work.2 - width);
        self.menu = Some(Picker {
            hwnd: h,
            index: i,
            choices,
        });
        SetWindowPos(h, 0, left, top, width, height, 0x44);
        SetForegroundWindow(h);
        SetFocus(h);
    }
    pub unsafe fn live_menu_message(&self, msg: &Msg) -> bool {
        self.menu.as_ref().is_some_and(|m| m.hwnd == msg.hwnd)
    }
    pub unsafe fn take_choice(&mut self, msg: &Msg) -> Option<(usize, AudioChoice)> {
        let menu = self.menu.as_mut()?;
        let h = menu.hwnd;
        let index = match (msg.id, msg.w) {
            (0x100, 27) | (0x10, _) => -1,
            (0x100, 13) => SendMessageW(h, 0x188, 0, 0),
            (0x202, _) => {
                DispatchMessageW(msg);
                let hit = SendMessageW(h, 0x1a9, 0, msg.l);
                if hit >> 16 != 0 || hit != SendMessageW(h, 0x188, 0, 0) {
                    -1
                } else {
                    hit
                }
            }
            _ => {
                DispatchMessageW(msg);
                return None;
            }
        };
        let result = menu
            .choices
            .get_mut(index as usize)
            .and_then(Option::take)
            .map(|choice| (menu.index, choice));
        self.dismiss_picker();
        result
    }
}
