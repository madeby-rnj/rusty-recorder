pub const VIEW_LEFT: i32 = 1158;
use super::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layout {
    pub x: i32,
    pub y: i32,
}
impl Default for Layout {
    fn default() -> Self {
        Self { x: 390, y: 652 }
    }
}
impl Layout {
    pub fn bounded(x: i32, y: i32) -> Self {
        Self {
            x: x.clamp(380, 520),
            y: y.clamp(510, 675),
        }
    }
    pub const fn inspector_shift(self) -> i32 {
        (self.x - 390) / 2
    }
    pub const fn columns(self) -> i32 {
        if self.x - 120 < 270 {
            4
        } else {
            5
        }
    }
    pub const fn gallery_extra(self) -> i32 {
        if self.columns() == 4 {
            46
        } else {
            0
        }
    }
    pub const fn tile(self, index: i32) -> Rect {
        let cols = self.columns();
        let gap = if cols == 4 { 14 } else { 7 };
        let start = 92 + (268 - cols * 48 - (cols - 1) * gap) / 2;
        let x = start + (index % cols) * (48 + gap);
        let y = 189 + (index / cols) * 46;
        Rect(x, y, x + 48, y + 38)
    }
    pub const fn content_right(self) -> i32 {
        self.x - 18
    }
    pub const fn scroll_limit(self, tab: usize) -> i32 {
        let delta = 650 + if tab == 0 { self.gallery_extra() } else { 0 } - self.y;
        if delta > 0 {
            delta
        } else {
            0
        }
    }
    pub fn center(self) -> i32 {
        (self.x + 1440) / 2
    }
    pub fn preview(self, dims: (usize, usize), sx: f32, sy: f32) -> Rect {
        let ratio = dims.0 as f32 * sy / (dims.1 as f32 * sx);
        let width = ((1440 - self.x - 48) as f32).min((self.y - 174) as f32 * ratio);
        let height = width / ratio;
        let (x, y) = (self.center(), (self.y + 42) / 2);
        let (a, b) = (
            ((width / 2.).round() as i32).max(1),
            ((height / 2.).round() as i32).max(1),
        );
        Rect(x - a, y - b, x + a, y + b)
    }
    pub fn tracks(self, rows: usize) -> TracksLayout {
        let motion = self.y + 48;
        let video = motion + 27;
        let visible = rows.min(((804 - video - 25) / 26).max(1) as usize);
        let audio = video + (804 - video - visible as i32 * 26).clamp(25, 63);
        TracksLayout {
            motion,
            video,
            audio,
            visible,
            above: 0,
        }
    }
}
#[derive(Clone, Copy)]
pub struct TracksLayout {
    pub motion: i32,
    pub video: i32,
    pub audio: i32,
    pub visible: usize,
    pub above: usize,
}
impl TracksLayout {
    pub fn row(self, i: usize) -> i32 {
        if i < self.above {
            self.motion + 27 + i as i32 * 26
        } else {
            self.audio + (i - self.above) as i32 * 26
        }
    }
    pub fn index(self, y: i32) -> usize {
        if y < self.video {
            (y - self.motion - 27).max(0) as usize / 26
        } else {
            self.above + (y - self.audio).max(0) as usize / 26
        }
    }
}
pub const DEFAULT_KEYS: [usize; 12] = [32, 37, 39, 36, 46, 83, 65, 73, 79, 77, 67, 86];
pub const ACTIONS: [&str; 12] = [
    "Play / pause",
    "Previous frame",
    "Next frame",
    "Rewind",
    "Delete selected",
    "Split",
    "Import audio",
    "Mark In",
    "Mark Out",
    "Toggle marker",
    "Razor tool",
    "Selection tool",
];
pub const FONTS: [&str; 6] = [
    "Segoe UI Variable Text",
    "Segoe UI",
    "Calibri",
    "Tahoma",
    "Verdana",
    "Arial",
];
pub const THEMES: [&str; 12] = [
    "Dark",
    "Light",
    "System default",
    "Christmas",
    "Midnight",
    "Forest",
    "Custom",
    "Sakura",
    "Lavender Cloud",
    "Matcha",
    "Peach Soda",
    "Arctic Night",
];
pub const ACCENTS: [u32; 6] = [0x096cd6, 0x8750dc, 0x007965, 0xbc365e, 0xab530c, 0x4663c7];
pub fn key_name(k: usize) -> String {
    match k {
        32 => "Space".into(),
        37 => "←".into(),
        39 => "→".into(),
        36 => "Home".into(),
        46 => "Delete".into(),
        _ => char::from_u32(k as u32).unwrap_or('?').to_string(),
    }
}
pub fn allowed(k: usize) -> bool {
    matches!(k,32|36|37|39|46|48..=57|65..=90)
}
#[derive(Clone)]
pub struct Studio {
    pub layout: Layout,
    pub saved: Vec<(String, Layout)>,
    pub active: usize,
    pub theme: usize,
    pub ui_font: usize,
    pub accent: usize,
    pub language: usize,
    pub keys: [usize; 12],
    pub wall: PathBuf,
    pub library: Vec<PathBuf>,
    pub reduced: bool,
    pub toured: bool,
    pub magnet: bool,
    pub ducking: audio::Ducking,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            saved: vec![],
            active: 0,
            theme: 0,
            ui_font: 0,
            accent: 0,
            language: 0,
            keys: DEFAULT_KEYS,
            wall: PathBuf::new(),
            library: Vec::new(),
            reduced: false,
            toured: false,
            magnet: false,
            ducking: Default::default(),
        }
    }
}
impl Studio {
    pub fn default_workspace(&mut self) {
        self.active = 0;
        self.layout = Layout::default();
    }
    pub fn encode(&self, out: &mut String) {
        out.push_str(&format!(
            "\nstudio1\n{} {} {} {} {} {}\n{}\n{}",
            self.layout.x,
            self.layout.y,
            self.active,
            self.theme,
            self.accent,
            self.language,
            self.wall.display(),
            self.keys.map(|k| k.to_string()).join(" ")
        ));
        out.push_str(&format!(
            "\npolish {} {}",
            self.reduced as u8, self.toured as u8
        ));
        out.push_str(if self.magnet {
            "\nmagnet 1"
        } else {
            "\nmagnet 0"
        });
        out.push_str(&format!(
            "\nducking3 {} {}",
            self.ducking.enabled as u8, self.ducking.db
        ));
        out.push_str(&format!("\nui_font {}", self.ui_font));
        for file in &self.library {
            out.push_str(&format!("\nwallpaper\t{}", file.display()));
        }
        for (name, l) in &self.saved {
            out.push_str(&format!("\n{} {} {}", l.x, l.y, name));
        }
    }
    pub fn parse<'a>(mut lines: impl Iterator<Item = &'a str>) -> Self {
        let mut s = Self::default();
        if lines.next() != Some("studio1") {
            return s;
        }
        let nums = |t: &str| {
            t.split_whitespace()
                .filter_map(|n| n.parse::<usize>().ok())
                .collect::<Vec<_>>()
        };
        if let [x, y, i, t, a, l] = nums(lines.next().unwrap_or("")).as_slice() {
            s.layout = Layout::bounded(*x as i32, *y as i32);
            s.active = *i;
            s.theme = (*t).min(THEMES.len() - 1);
            s.accent = (*a).min(ACCENTS.len() - 1);
            s.language = (*l).min(locale::NAMES.len() - 1);
        }
        s.wall = PathBuf::from(lines.next().unwrap_or(""));
        let keys = nums(lines.next().unwrap_or(""));
        if matches!(keys.len(), 7 | 12)
            && keys
                .iter()
                .enumerate()
                .all(|(i, &k)| allowed(k) && !keys[..i].contains(&k))
        {
            s.keys[..keys.len()].copy_from_slice(&keys);
            for i in keys.len()..s.keys.len() {
                if s.keys[..i].contains(&s.keys[i]) {
                    s.keys[i] = (65..=90).find(|k| !s.keys.contains(k)).unwrap();
                }
            }
        }
        for line in lines {
            if let Some(v) = line.strip_prefix("ui_font ") {
                s.ui_font = v
                    .parse::<usize>()
                    .ok()
                    .filter(|i| *i < FONTS.len())
                    .unwrap_or(0);
                continue;
            }
            if let Some(v) = line
                .strip_prefix("ducking3 ")
                .or_else(|| line.strip_prefix("ducking2 "))
                .or_else(|| line.strip_prefix("ducking "))
            {
                if let Some((on, strength)) = v.split_once(' ') {
                    if let Some(db) = strength.parse::<u8>().ok().filter(|v| (3..=24).contains(v)) {
                        s.ducking = audio::Ducking {
                            enabled: line.starts_with("ducking ") || on != "0",
                            db: if db == 12 && !line.starts_with("ducking3 ") { audio::Ducking::default().db } else { db },
                        };
                    }
                }
                continue;
            }
            if let Some(v) = line.strip_prefix("magnet ") {
                s.magnet = v == "1";
                continue;
            }
            if let Some(flags) = line.strip_prefix("polish ") {
                if let Some((a, b)) = flags.split_once(' ') {
                    s.reduced = a == "1";
                    s.toured = b == "1";
                }
                continue;
            }

            if let Some(p) = line.strip_prefix("wallpaper\t") {
                s.remember(PathBuf::from(p));
                continue;
            }

            let mut v = line.splitn(3, ' ');
            if let (Some(x), Some(y), Some(n)) = (
                v.next().and_then(|n| n.parse().ok()),
                v.next().and_then(|n| n.parse().ok()),
                v.next(),
            ) {
                s.saved.push((n.into(), Layout::bounded(x, y)));
            }
        }
        if !s.wall.as_os_str().is_empty() {
            s.remember(s.wall.clone());
        }
        s.active = s.active.min(s.saved.len());
        s
    }
    pub fn remember(&mut self, path: PathBuf) -> usize {
        if let Some(i) = self.library.iter().position(|p| wallpaper::same(p, &path)) {
            return i;
        }
        let index = self.library.len();
        self.library.push(path);
        index
    }
    fn delete_active(&mut self) {
        if let Some(index) = self.active.checked_sub(1) {
            self.saved.remove(index);
            self.default_workspace();
        }
    }
    pub fn restore_saved(&mut self, last: usize) {
        if self.active == 0 && last <= self.saved.len() {
            self.active = last;
        }
        self.layout = self.current().1;
    }
    pub fn current(&self) -> (&str, Layout) {
        if self.active == 0 {
            ("Default", Layout::default())
        } else {
            let (n, l) = &self.saved[self.active - 1];
            (n, *l)
        }
    }
}
pub enum Removal {
    Leave { new_take: bool, recover: bool, quit: bool },
    Wallpaper(PathBuf),
    Workspace(usize, String),
}
#[derive(Default)]
pub struct Dialog {
    pub fixed_keys: bool,
    pub open: bool,
    pub naming: Option<String>,
    pub binding: Option<usize>,
    pub divider: Option<(i32, i32, Layout)>,
}
impl App {
    pub fn apply_studio(&mut self, s: Studio) -> bool {
        let mut p = self.prefs.clone();
        p.studio = s;
        if let Err(e) = p.save() {
            self.status = format!("Unable to save preferences. {e}");
            return false;
        }
        self.prefs = p;
        locale::apply(&self.prefs.studio);
        self.status = "Settings saved on this PC.".into();
        true
    }
    pub unsafe fn studio_action(&mut self, h: Handle, id: usize, x: i32, y: i32) {
        if !matches!(id, 5930..=5941) {
            self.dialog.binding = None;
        }
        if !matches!(id, 5716 | 5717) {
            self.dialog.naming = None;
        }
        let mut s = self.prefs.studio.clone();
        match id {
            5700 | 5701 => {
                if let Some((ox, oy, l)) = self.dialog.divider {
                    self.prefs.studio.layout = if id == 5700 {
                        Layout::bounded(l.x + x - ox, l.y)
                    } else {
                        Layout::bounded(l.x, l.y + y - oy)
                    };
                }
                return;
            }
            5702 => {
                self.dialog = Dialog::default();
                SetFocus(h);
                return;
            }
            5703..=5705 => {
                self.section = id - 5703 + 5;
                self.dialog.binding = None;
                self.dialog.naming = None;
                return;
            }
            5710 | 5711 => {
                let n = s.saved.len() + 1;
                s.active = if id == 5710 {
                    (s.active + n - 1) % n
                } else {
                    (s.active + 1) % n
                };
                s.layout = s.current().1;
            }
            5712 if s.active > 0 => s.saved[s.active - 1].1 = s.layout,
            5712 | 5713 => {
                self.dialog.naming = Some(String::new());
                SetFocus(h);
                return;
            }
            5714 => s.restore_saved(self.last_layout),
            5718 if s.active != 0 => {
                self.removal = Some(Removal::Workspace(s.active, s.current().0.to_owned()));
                SetFocus(h);
                return;
            }
            5715 => s.default_workspace(),
            5716 => {
                let Some(name) = self.dialog.naming.as_ref() else {
                    return;
                };
                let name = name.trim();
                if name.is_empty()
                    || name.eq_ignore_ascii_case("Default")
                    || s.saved.iter().any(|(n, _)| n.eq_ignore_ascii_case(name))
                {
                    self.status = "Enter a unique workspace name.".into();
                    return;
                }
                s.saved.push((name.to_owned(), s.layout));
                s.active = s.saved.len();
                self.dialog.naming = None;
            }
            5717 => {
                self.dialog.naming = None;
                return;
            }
            5720..=5726 => s.theme = id - 5720,
            5740..=5744 => s.theme = id - 5740 + 7,
            5760..=5765 => s.ui_font = id - 5760,
            5766 => s.ui_font = 0,
            5730..=5735 => {
                s.theme = 6;
                s.accent = id - 5730;
            }
            5942 | 5943 => {
                self.dialog.fixed_keys = id == 5942;
                return;
            }
            5930..=5941 => {
                self.dialog.binding = Some(id - 5930);
                self.status="Press a letter, number, Space, Home, Delete or a horizontal arrow. Esc cancels.".into();
                SetFocus(h);
                return;
            }
            5952 => match storage::import_keys(h, s.keys) {
                Ok(Some(keys)) => s.keys = keys,
                Ok(None) => return,
                Err(e) => {
                    self.status = e;
                    return;
                }
            },
            5950 | 5951 => {
                s.keys = DEFAULT_KEYS;
                self.dialog.binding = None;
            }
            5750..=5779 if id - 5750 < locale::NAMES.len() => s.language = id - 5750,
            5780 | 5820..=5839 => {
                let choice = if id == 5780 {
                    storage::pick_image(h)
                } else {
                    Ok(s.library.get(self.gallery.page * 20 + id - 5820).cloned())
                };
                match choice.and_then(|p| p.map(|f| wallpaper::load(f)).transpose()) {
                    Ok(Some(img)) => {
                        let k = s.remember(img.path.clone());
                        s.library[k] = img.path.clone();
                        s.wall = img.path.clone();
                        if self.apply_studio(s) {
                            self.gallery.page = k / 20;
                            self.paper_tab = 0;
                            if id == 5780 {
                                self.gallery.refresh();
                            }
                            self.set_image(img);
                            if self.clip.scene.pad == 0 {
                                self.clip().scene.pad = 8;
                            }
                            self.status = "Wallpaper applied.".into();
                        }
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
                return;
            }
            5840 | 5841 => {
                let last = s.library.len().div_ceil(20);
                self.gallery.page = if id == 5840 {
                    self.gallery.page.checked_sub(1).unwrap_or(last)
                } else {
                    (self.gallery.page + 1) % (last + 1)
                };
                return;
            }
            5215 => {
                let p = self.prefs.destination();
                let message = p.to_string_lossy();
                MessageBoxW(
                    h,
                    wide(&message).as_ptr(),
                    wide("Full path • Ctrl+C to copy").as_ptr(),
                    0x40,
                );
                return;
            }
            _ => return,
        }
        if self.apply_studio(s) && matches!(id, 5710..=5716) {
            let active = self.prefs.studio.active;
            if active != 0 {
                self.last_layout = active;
            }
            self.dialog.divider = None;
            self.inspector_scroll = 0;
            self.selection.first = 0;
            self.preview = None;
            if matches!(id, 5714 | 5715) {
                self.status = format!("Restored {} layout.", self.prefs.studio.current().0);
                self.dialog = Dialog::default();
                SetFocus(h);
            }
        }
    }
    pub unsafe fn ask_wallpaper(&mut self, h: Handle, tile: usize) {
        if let Some(path) = self.prefs.studio.library.get(self.gallery.page * 20 + tile) {
            self.removal = Some(Removal::Wallpaper(path.clone()));
            SetFocus(h);
        }
    }
    pub unsafe fn finish_removal(&mut self, h: Handle, confirmed: bool) {
        let Some(item) = self.removal.take() else {
            return;
        };
        SetFocus(h);
        if !confirmed {
            return;
        }
        let mut s = self.prefs.studio.clone();
        let path = match item {
            Removal::Leave { new_take, quit, .. } => {
                if new_take {
                    self.begin_take(h);
                } else if quit {
                    self.exit_confirmed = true;
                } else {
                    self.return_to_bar(h);
                }
                return;
            }
            Removal::Workspace(active, name) => {
                if active == 0 || active != s.active || s.current().0 != name {
                    return;
                }
                s.delete_active();
                if self.apply_studio(s) {
                    self.last_layout = 0;
                    self.inspector_scroll = 0;
                    self.selection.first = 0;
                    self.preview = None;
                    self.status = "Workspace deleted. Default restored.".into();
                }
                return;
            }
            Removal::Wallpaper(path) => path,
        };
        s.library.retain(|p| !wallpaper::same(p, &path));
        if wallpaper::same(&s.wall, &path) {
            s.wall.clear();
        }
        let page = self.gallery.page.min(s.library.len().div_ceil(20));
        if !self.apply_studio(s) {
            return;
        }
        self.gallery.refresh();
        self.gallery.page = page;
        if self
            .clip
            .scene
            .image
            .as_ref()
            .is_some_and(|img| wallpaper::same(&img.path, &path))
        {
            let c = self.clip();
            c.scene.image = None;
            c.scene.id = 0;
            c.scene.rebuild(c.preset);
            self.preview = None;
        }
        self.status = "Removed from Wallpapers. Original file kept.".into();
    }
    pub fn set_image(&mut self, img: Arc<wallpaper::Image>) {
        let c = self.clip();
        c.scene.id = 40;
        c.scene.image = Some(img);
        c.scene.rebuild(c.preset);
        self.preview = None;
    }
    pub unsafe fn dialog_key(&mut self, h: Handle, m: &Msg) {
        let k = m.w;
        if m.id == 0x102 {
            if let Some(n) = &mut self.dialog.naming {
                if let Some(c) = char::from_u32(k as u32).filter(|c| !c.is_control()) {
                    if n.chars().count() < 32 {
                        n.push(c);
                    }
                }
            }
            return;
        }
        if k == 27 {
            if self.dialog.naming.take().is_none() && self.dialog.binding.take().is_none() {
                self.studio_action(h, 5702, 0, 0);
            }
            return;
        }
        if let Some(n) = &mut self.dialog.naming {
            match k {
                8 => {
                    n.pop();
                }
                13 => self.studio_action(h, 5716, 0, 0),
                _ => {
                    TranslateMessage(m);
                }
            }
            return;
        }
        if let Some(index) = self.dialog.binding {
            if matches!(k, 16..=18) {
                return;
            }
            if !allowed(k) || Modifiers::current() != Modifiers::Plain {
                self.status = "Reserved key. Use an unmodified editor key.".into();
                return;
            }
            let mut s = self.prefs.studio.clone();
            if let Some(i) = s.keys.iter().position(|v| *v == k).filter(|&i| i != index) {
                self.status = format!("Already assigned to {}", locale::tr(ACTIONS[i]));
                return;
            }
            s.keys[index] = k;
            self.dialog.binding = None;
            self.apply_studio(s);
            return;
        }
        if k == 9 {
            self.icons.tab();
        } else if matches!(k, 13 | 32) && m.l & (1 << 30) == 0 {
            let id = self.icons.focus_id();
            if id != 0 {
                self.action(h, id, 0, 0);
            }
        }
    }
}
#[link(name = "user32")]
extern "system" {
    fn TranslateMessage(m: *const Msg) -> i32;
}
#[derive(Clone, Copy, PartialEq)]
pub enum Modifiers {
    Plain,
    Control,
    ControlShift,
    Other,
}
impl Modifiers {
    pub unsafe fn current() -> Self {
        if [18, 91, 92].into_iter().any(|k| GetKeyState(k) < 0) {
            return Self::Other;
        }
        match (GetKeyState(17) < 0, GetKeyState(16) < 0) {
            (false, false) => Self::Plain,
            (true, false) => Self::Control,
            (true, true) => Self::ControlShift,
            (false, true) => Self::Other,
        }
    }
}

#[cfg(test)]
const _: () = {
    let mut x = 380;
    while x <= 520 {
        let mut y = 510;
        while y <= 675 {
            let l = Layout { x, y };
            let dx = l.inspector_shift();
            assert!(84 + dx >= 74 && 366 + dx <= l.content_right());
            assert!(l.content_right() < x - 15 && x - 12 < x - 7);
            let tile = l.tile(19);
            assert!(tile.2 + dx + 3 <= l.content_right() && tile.3 + 3 < 369 + l.gallery_extra());
            assert!(611 + l.gallery_extra() - l.scroll_limit(0) <= y - 8);
            assert!(637 - l.scroll_limit(5) <= y - 8);
            let cx = (x + 1440) / 2;
            let inner = if cx > 920 { 1036 - cx } else { 116 };
            assert!(x + 271 < cx - inner - 94 && cx + inner + 133 < 1175);
            y += if y == 510 { 142 } else { 23 };
        }
        x += 1;
    }
};

#[cfg(test)]
#[test]
fn workspace_snapshot_and_removal_are_independent() {
    let mut s = Studio::default();
    let a = Layout::bounded(488, 557);
    let b = Layout::bounded(385, 630);
    s.saved = vec![("Wide".into(), a), ("Compact".into(), b)];
    s.keys.swap(0, 1);
    let bindings = s.keys;
    s.active = 1;
    s.layout = b;
    s.restore_saved(2);
    assert_eq!(s.layout, a);
    s.default_workspace();
    s.delete_active();
    assert_eq!(s.saved.len(), 2);
    s.restore_saved(1);
    assert_eq!(s.layout, a);
    s.delete_active();
    assert_eq!(s.current(), ("Default", Layout::default()));
    assert_eq!(s.saved, vec![("Compact".to_string(), b)]);
    assert_eq!(s.keys, bindings);
}
