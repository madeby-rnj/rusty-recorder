use super::*;
#[link(name = "user32")]
extern "system" {
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn SendMessageW(h: Handle, msg: u32, w: usize, l: isize) -> isize;
}
#[link(name = "gdi32")]
extern "system" {
    fn SetTextColor(dc: Handle, c: u32) -> u32;
    fn SetBkColor(dc: Handle, c: u32) -> u32;
    fn CreateFontW(
        height: i32,
        width: i32,
        esc: i32,
        angle: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        precision: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        name: *const u16,
    ) -> Handle;
}
pub const FIELD: usize = 7280;
const UPDATE: u32 = 0x8016;
const BLUR: u32 = 0x8017;
pub unsafe fn paint(dc: Handle) -> Handle {
    SetTextColor(dc, locale::color(0xf5f5f7).swap_bytes() >> 8);
    SetBkColor(dc, locale::color(0x27272a).swap_bytes() >> 8);
    theme_brush(dc, 0x27272a)
}
pub unsafe fn change(parent: Handle, notify: usize, child: Handle) {
    match notify {
        0x300 => {
            PostMessageW(parent, UPDATE, 0, child);
        }
        0x200 => {
            PostMessageW(parent, BLUR, 0, child);
        }
        _ => {}
    }
}
#[derive(Default)]
pub struct Inline {
    pub requested: bool,
    pub field: usize,
    child: Handle,
    font: Handle,
    size: i32,
    index: usize,
    original: Option<Arc<visual::Layer>>,
    before: Option<Edit>,
}
impl Inline {
    pub fn active(&self) -> bool {
        self.child != 0
    }
}
impl App {
    pub unsafe fn sync_inline(&mut self, h: Handle, sx: f32, sy: f32) {
        if !self.inline.requested && !self.inline.active() {
            return;
        }
        let field = self.inline.field.max(7205);
        let Some((rect, _)) = self.buttons.iter().find(|(_, id)| *id == field).copied() else {
            self.finish_inline(h, false);
            return;
        };
        let Some((true, k)) = self.selection.active else {
            self.finish_inline(h, false);
            return;
        };
        if self.locked_piece()
            || self.selection.context.is_some()
            || self.dialog.open
            || self.removal.is_some()
            || rect.3 - rect.1 < if field == 7205 { 54 } else { 30 }
        {
            self.finish_inline(h, false);
            return;
        }
        let (x, y, w, b) = (
            ((rect.0 + 9) as f32 * sx).round() as i32,
            ((rect.1 + 7) as f32 * sy).round() as i32,
            ((rect.2 - rect.0 - 18) as f32 * sx).round() as i32,
            ((rect.3 - rect.1 - 14) as f32 * sy).round() as i32,
        );
        let create = self.inline.requested;
        if create {
            self.inline.requested = false;
            let Some(p) = self.selected_piece() else {
                return;
            };
            let Some(t) = p.typography() else { return };
            let body = match field {
                7316 => self.letters.query.clone(),
                7319 => format!("#{:06X}", t.color),
                _ => t.body.replace('\n', "\r\n"),
            };
            let original = p.visual.clone();
            let child = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide(&body).as_ptr(),
                if field == 7205 {
                    0x50011044
                } else {
                    0x50010080
                },
                x,
                y,
                w,
                b,
                h,
                FIELD as isize,
                GetModuleHandleW(0),
                0,
            );
            if child == 0 {
                self.status = "Cannot open the inline text field.".into();
                return;
            }
            self.inline = Inline {
                child,
                field,
                index: k,
                original,
                before: Some(Edit::capture(&self.clip)),
                ..Default::default()
            };
            SendMessageW(
                child,
                0xc5,
                match field {
                    7316 => 64,
                    7319 => 7,
                    _ => 8192,
                },
                0,
            );
        } else if self.inline.index != k {
            self.finish_inline(h, false);
            return;
        }
        let child = self.inline.child;
        let size = (16. * sy).round().max(11.) as i32;
        if self.inline.size != size {
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide(if locale::font() == studio::FONTS[0] {
                    "Segoe UI"
                } else {
                    locale::font()
                })
                .as_ptr(),
            );
            if font != 0 {
                SendMessageW(child, 0x30, font as usize, 0);
                if self.inline.font != 0 {
                    DeleteObject(self.inline.font);
                }
                self.inline.font = font;
                self.inline.size = size;
            }
        }
        SetWindowPos(child, 0, x, y, w, b, 0x10);
        if create {
            SetFocus(child);
            SendMessageW(child, 0xb1, 0, -1);
        }
        RedrawWindow(child, 0, 0, 0x105);
    }
    unsafe fn preview_words(&mut self) {
        let Some(original) = &self.inline.original else {
            return;
        };
        let visual::Pixels::Type(initial) = &original.pixels else {
            return;
        };
        let k = self.inline.index;
        if self.selection.active != Some((true, k)) {
            return;
        }
        let mut b = [0u16; 8193];
        let n = GetWindowTextW(self.inline.child, b.as_mut_ptr(), 8193);
        let body = String::from_utf16_lossy(&b[..n as usize]).replace("\r\n", "\n");
        if self.inline.field == 7316 {
            if self.letters.query != body {
                self.letters.search(body);
            }
            return;
        }
        if self.inline.field == 7319 {
            if let Some(color) = type_layer::rgb(&body) {
                if self
                    .selected_piece()
                    .and_then(|p| p.typography())
                    .is_some_and(|t| t.color == color)
                {
                    return;
                }
                let mut t = initial.clone();
                t.color = color;
                self.clip().audio.lanes.music[k].visual = Some(if color == initial.color {
                    original.clone()
                } else {
                    t.layer()
                });
                self.preview = None;
                self.status = "Text color updated.".into();
            } else {
                self.status = "Enter six hexadecimal digits, for example #7AB6FF.".into();
            }
            return;
        }
        if body.trim().is_empty() {
            self.status = "Enter text or press Esc to restore the original.".into();
            return;
        }
        if body.encode_utf16().count() > 4096 {
            self.status = "Text exceeds 4,096 characters. Split it into layers.".into();
            return;
        }
        let Some(p) = self.selected_piece() else {
            return;
        };
        if p.typography().is_none_or(|t| t.body == body) {
            return;
        }
        let visual = if body == initial.body {
            original.clone()
        } else {
            let mut t = initial.clone();
            t.body = body;
            if let Err(e) = type_layer::render(&t) {
                self.status = e.to_string();
                return;
            }
            t.layer()
        };
        self.clip().audio.lanes.music[k].visual = Some(visual);
        self.preview = None;
        self.status = "Editing text   •   Ctrl + Enter to finish   •   Esc to revert".into();
    }
    pub unsafe fn finish_inline(&mut self, h: Handle, revert: bool) {
        self.inline.requested = false;
        if !self.inline.active() {
            return;
        }
        if !revert {
            self.preview_words();
        }
        let state = std::mem::take(&mut self.inline);
        if GetFocus() == state.child {
            SetFocus(h);
        }
        DestroyWindow(state.child);
        if state.font != 0 {
            DeleteObject(state.font);
        }
        if state.field == 7316 {
            if revert {
                self.letters.menu = type_layer::Menu::Closed;
            }
            return;
        }
        if revert {
            if let Some(p) = self.clip().audio.lanes.music.get_mut(state.index) {
                p.visual = state.original;
            }
            self.preview = None;
            self.status = "Text edit cancelled.".into();
        } else if let Some(edit) = state.before {
            self.commit_edit(edit);
            if self.status.starts_with("Editing text") {
                self.status = "Text updated.".into();
            }
        }
    }
    pub unsafe fn inline_message(&mut self, h: Handle, msg: &Msg) -> bool {
        if matches!(msg.id, UPDATE | BLUR) {
            if self.inline.active() && msg.l == self.inline.child {
                if msg.id == UPDATE {
                    self.preview_words();
                } else if GetFocus() != self.inline.child {
                    self.finish_inline(h, false);
                }
                self.draw(h);
            }
            return true;
        }
        if !self.inline.active() {
            return false;
        }
        if msg.hwnd == self.inline.child {
            if msg.id == 0x100
                && (matches!(msg.w, 9 | 27)
                    || msg.w == 13 && (self.inline.field != 7205 || GetKeyState(17) < 0))
            {
                let choose = msg.w == 13 && self.inline.field == 7316;
                self.finish_inline(h, msg.w == 27);
                if choose && self.letters.family(0).is_some() {
                    self.action(h, 7320, 0, 0);
                }
                self.draw(h);
            } else {
                if msg.id == 0x100 && msg.w == 65 && GetKeyState(17) < 0 {
                    SendMessageW(msg.hwnd, 0xb1, 0, -1);
                    return true;
                }
                TranslateMessage(msg);
                DispatchMessageW(msg);
            }
            return true;
        }
        if matches!(msg.id, 0x201 | 0x204 | 0x8003 | 0x20a | 0x20e) {
            self.finish_inline(h, false);
        }
        false
    }
}
