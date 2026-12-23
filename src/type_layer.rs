use super::*;
use std::{cell::RefCell, io};

#[derive(Clone, PartialEq, Eq)]
pub struct Typography {
    pub caption: bool,
    pub body: String,
    pub face: String,
    pub size: i32,
    pub weight: i32,
    pub italic: bool,
    pub underline: bool,
    pub color: u32,
    pub align: usize,
    pub leading: i32,
    pub tracking: i32,
    pub outline: bool,
    pub background: bool,
    pub shadow: bool,
}
impl Typography {
    pub fn new(body: String, caption: bool) -> Self {
        Self {
            body,
            caption,
            face: "Segoe UI".into(),
            size: if caption { 38 } else { 58 },
            weight: 600,
            italic: false,
            underline: false,
            color: 0xffffff,
            align: 1,
            leading: 4,
            tracking: 0,
            outline: false,
            background: caption,
            shadow: !caption,
        }
    }
    pub fn layer(self) -> Arc<visual::Layer> {
        let name = format!(
            "{} · {}",
            if self.caption { "CC" } else { "Text" },
            self.body
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(48)
                .collect::<String>()
        );
        Arc::new(visual::Layer {
            source: None,
            name,
            width: 1200,
            height: HEIGHT_PX,
            ticks: 0,
            pixels: visual::Pixels::Type(self),
        })
    }
    pub fn piece(self, start: usize, end: usize) -> Piece {
        let mut p = Piece::new(start, end, None);
        if self.caption {
            p.fx.set(effects::Y, 0, 32);
        }
        p.visual = Some(self.layer());
        p
    }
}
pub const HEIGHT_PX: usize = 720;
impl Piece {
    pub fn typography(&self) -> Option<&Typography> {
        if let visual::Pixels::Type(t) = &self.visual.as_ref()?.pixels {
            Some(t)
        } else {
            None
        }
    }
    pub fn panel(&self) -> usize {
        if let Some(t) = self.typography() {
            if t.caption {
                11
            } else {
                10
            }
        } else if self.camera.is_some() {
            12
        } else {
            8
        }
    }
}
fn stamp(s: &str, step: usize) -> Option<usize> {
    let (a, b) = s.trim().split_once(',')?;
    let mut parts = a.split(':');
    let mut read = || {
        let n = parts.next()?;
        (n.len() == 2 && n.bytes().all(|v| v.is_ascii_digit()))
            .then(|| n.parse::<usize>().ok())
            .flatten()
    };
    let (h, m, s) = (read()?, read()?, read()?);
    if m > 59
        || s > 59
        || parts.next().is_some()
        || b.len() != 3
        || !b.bytes().all(|v| v.is_ascii_digit())
    {
        return None;
    }
    let ms = ((h * 60 + m) * 60 + s) * 1000 + b.parse::<usize>().ok()?;
    Some(((ms * FPS + 500 * step) / (1000 * step)) * step)
}
pub fn subtitles(data: &str, step: usize, duration: usize) -> Result<Vec<Piece>, String> {
    let text = data
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut lines = text.lines().peekable();
    let mut cues = Vec::new();
    let mut end = 0;
    while let Some(mut timing) = lines.next() {
        if timing.trim().is_empty() {
            continue;
        }
        let bad = || format!("Check the timing or text of subtitle {}.", cues.len() + 1);
        if timing.trim().bytes().all(|v| v.is_ascii_digit()) {
            timing = lines.next().ok_or_else(bad)?;
        }
        let (left, right) = timing.split_once("-->").ok_or_else(bad)?;
        let (a, b) = (
            stamp(left, step).ok_or_else(bad)?,
            stamp(right, step).ok_or_else(bad)?,
        );
        let body = lines
            .by_ref()
            .take_while(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if body.is_empty()
            || body.contains('\0')
            || body.contains("-->")
            || body.encode_utf16().count() > 4096
            || a >= b
            || a < end
        {
            return Err(bad());
        }
        if b > duration {
            return Err("Subtitle timing extends past the end of this timeline.".into());
        }
        end = b;
        cues.push(Typography::new(body, true).piece(a, b));
    }
    if cues.is_empty() {
        return Err("No timed subtitles found.".into());
    }
    Ok(cues)
}

#[repr(C)]
#[derive(Default)]
struct LogFont {
    height: i32,
    width: i32,
    esc: i32,
    angle: i32,
    weight: i32,
    italic: u8,
    underline: u8,
    strike: u8,
    charset: u8,
    precision: u8,
    clip: u8,
    quality: u8,
    pitch: u8,
    face: [u16; 32],
}
#[derive(Default, PartialEq, Clone, Copy)]
pub enum Menu {
    #[default]
    Closed,
    Fonts,
    Color,
    Weight,
}
#[derive(Default)]
pub struct Tools {
    pub menu: Menu,
    pub advanced: bool,
    pub query: String,
    fonts: Vec<String>,
    pub matches: Vec<usize>,
    pub first: usize,
    pub resize: Option<(f64, f64, f64, i32)>,
}
pub const WEIGHTS: [&str; 9] = [
    "Thin",
    "Extra light",
    "Light",
    "Regular",
    "Medium",
    "Semibold",
    "Bold",
    "Extra bold",
    "Black",
];
impl Tools {
    pub fn search(&mut self, q: String) {
        self.query = q;
        let needle = self.query.trim().to_lowercase();
        self.matches = self
            .fonts
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.to_lowercase().contains(&needle).then_some(i))
            .collect();
        self.first = 0;
    }
    pub fn family(&self, row: usize) -> Option<&str> {
        self.matches
            .get(self.first + row)
            .map(|&i| self.fonts[i].as_str())
    }
    pub unsafe fn list(&mut self) -> Result<(), String> {
        unsafe extern "system" fn collect(
            f: *const LogFont,
            _metric: isize,
            _kind: u32,
            data: isize,
        ) -> i32 {
            let names = &mut *(data as *mut Vec<String>);
            let face = (*f).face;
            let end = face.iter().position(|&c| c == 0).unwrap_or(face.len());
            if end > 0 && face[0] != 64 {
                names.push(String::from_utf16_lossy(&face[..end]));
            }
            1
        }
        let dc = GetDC(0);
        if dc == 0 {
            return Err("Unable to read installed fonts.".into());
        }
        let mut request = LogFont {
            charset: 1,
            ..Default::default()
        };
        self.fonts.clear();
        EnumFontFamiliesExW(
            dc,
            &mut request,
            collect,
            &mut self.fonts as *mut _ as isize,
            0,
        );
        ReleaseDC(0, dc);
        if self.fonts.is_empty() {
            return Err("No installed font families were available.".into());
        }
        self.fonts.sort_by_cached_key(|s| s.to_lowercase());
        self.fonts.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        self.search(String::new());
        Ok(())
    }
}
pub fn rgb(s: &str) -> Option<u32> {
    let s = s.trim().strip_prefix('#').unwrap_or(s.trim());
    (s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateFontIndirectW(f: *const LogFont) -> Handle;
    fn SetTextColor(dc: Handle, rgb: u32) -> u32;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn SetTextCharacterExtra(dc: Handle, n: i32) -> i32;
    fn EnumFontFamiliesExW(
        dc: Handle,
        request: *mut LogFont,
        callback: unsafe extern "system" fn(*const LogFont, isize, u32, isize) -> i32,
        data: isize,
        flags: u32,
    ) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn DrawTextW(dc: Handle, s: *const u16, n: i32, r: *mut Rect, f: u32) -> i32;
}
impl Typography {
    fn font(&self) -> LogFont {
        let mut f = LogFont {
            height: -self.size,
            weight: self.weight,
            italic: self.italic.into(),
            underline: self.underline.into(),
            charset: 1,
            quality: 4,
            ..Default::default()
        };
        for (dst, v) in f.face.iter_mut().take(31).zip(self.face.encode_utf16()) {
            *dst = v
        }
        f
    }
}
thread_local! {static CACHE:RefCell<Vec<(Typography,Arc<Bitmap>)>>=const{RefCell::new(Vec::new())};}
pub struct Bitmap {
    pub span: (usize, usize),
    pub pixels: Vec<u32>,
    pub height: usize,
}
pub fn render(t: &Typography) -> io::Result<Arc<Bitmap>> {
    CACHE.with(|cache| {
        if let Some((_, image)) = cache.borrow().iter().find(|(key, _)| key == t) {
            return Ok(image.clone());
        }
        let image = Arc::new(unsafe { raster(t)? });
        let mut entries = cache.borrow_mut();
        if entries.len() == 8 {
            entries.remove(0);
        }
        entries.push((t.clone(), image.clone()));
        Ok(image)
    })
}
unsafe fn raster(t: &Typography) -> io::Result<Bitmap> {
    const W: usize = 1200;
    let dc = CreateCompatibleDC(0);
    if dc == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut ptr = std::ptr::null_mut();
    let info = [
        40,
        W as i32,
        -(HEIGHT_PX as i32),
        0x200001,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    let bmp = CreateDIBSection(dc, info.as_ptr(), 0, &mut ptr, 0, 0);
    let font = CreateFontIndirectW(&t.font());
    let result = (|| {
        if bmp == 0
            || font == 0
            || ptr.is_null()
            || SelectObject(dc, bmp) == 0
            || SelectObject(dc, font) == 0
        {
            return Err(io::Error::last_os_error());
        }
        SetBkMode(dc, 1);
        SetTextColor(dc, 0xffffff);
        SetTextCharacterExtra(dc, t.tracking);
        ptr.write_bytes(0, W * HEIGHT_PX);
        let height = layout(dc, t, true)?;
        GdiFlush();

        let mask = std::slice::from_raw_parts(ptr, W * height);
        let mut out = vec![0; mask.len()];
        let (mut left, mut right) = (W, 0);
        for (i, &c) in mask.iter().enumerate() {
            if c & 255 > 0 {
                left = left.min(i % W);
                right = right.max(i % W)
            }
        }
        if t.background && left <= right {
            for row in out.chunks_exact_mut(W) {
                row[left.saturating_sub(14)..(right + 15).min(W)].fill(0xc0101014)
            }
        }
        for (i, &c) in mask.iter().enumerate() {
            let a = c & 255;
            if a == 0 {
                continue;
            }
            let (x, y) = (i % W, i / W);
            if t.shadow && x + 3 < W && y + 4 < height {
                out[i + 4 * W + 3] = 0xa0000000;
            }
            if t.outline && x >= 2 && x + 2 < W && y >= 2 && y + 2 < height {
                for dy in y - 2..=y + 2 {
                    out[dy * W + x - 2..=dy * W + x + 2].fill(0xff090910);
                }
            }
        }
        for (dst, &c) in out.iter_mut().zip(mask) {
            let a = c & 255;
            if a == 0 {
                continue;
            }
            let fg = 0xff000000 | t.color;
            let channel =
                |n: u32| (((fg >> n & 255) * a + (*dst >> n & 255) * (255 - a) + 127) / 255) << n;
            *dst = channel(0) | channel(8) | channel(16) | channel(24);
        }
        Ok(Bitmap {
            span: if left <= right {
                (left.saturating_sub(14), (right + 15).min(W))
            } else {
                (0, W)
            },
            pixels: out,
            height,
        })
    })();
    DeleteDC(dc);
    DeleteObject(bmp);
    DeleteObject(font);
    result
}

unsafe fn layout(dc: Handle, t: &Typography, draw: bool) -> io::Result<usize> {
    const W: usize = 1200;
    let flags = t.align as u32 | 0x10 | 0x800 | 0x2000;
    let mut top = 14;
    for line in t.body.split('\n') {
        let line = wide(if line.is_empty() { " " } else { line });
        let mut rect = Rect(20, top, W as i32 - 20, HEIGHT_PX as i32);
        let height = DrawTextW(dc, line.as_ptr(), -1, &mut rect, flags | 0x400);
        if height <= 0 || top + height + 14 > HEIGHT_PX as i32 || rect.2 - rect.0 > W as i32 - 40 {
            return Err(io::Error::other(
                "Text exceeds the canvas. Reduce size or split the cue.",
            ));
        }
        rect = Rect(20, top, W as i32 - 20, top + height);
        if draw && DrawTextW(dc, line.as_ptr(), -1, &mut rect, flags) == 0 {
            return Err(io::Error::other("Could not draw text."));
        }
        top += height + t.leading;
    }
    Ok((top - t.leading + 14) as usize)
}
pub fn fit_subtitles(cues: &mut [Piece]) -> Result<(), String> {
    unsafe {
        let dc = CreateCompatibleDC(0);
        if dc == 0 {
            return Err("Cannot measure caption text.".into());
        }
        let result = (|| {
            for (i, p) in cues.iter_mut().enumerate() {
                let mut t = p.typography().unwrap().clone();
                loop {
                    let font = CreateFontIndirectW(&t.font());
                    if font == 0 {
                        return Err("Cannot load the caption font.".into());
                    }
                    let previous = SelectObject(dc, font);
                    let fits = previous != 0 && layout(dc, &t, false).is_ok();
                    SelectObject(dc, previous);
                    DeleteObject(font);
                    if fits {
                        break;
                    }
                    if t.size <= 14 {
                        return Err(format!(
                            "Split subtitle {} into shorter cues before importing.",
                            i + 1
                        ));
                    }
                    t.size -= 2;
                }
                if t.size != p.typography().unwrap().size {
                    p.visual = Some(t.layer())
                }
            }
            Ok(())
        })();
        DeleteDC(dc);
        result
    }
}

#[cfg(test)]
#[test]
fn local_font_search_and_color_input() {
    let mut tools = Tools {
        fonts: vec!["Arial".into(), "Segoe UI".into(), "Segoe UI Light".into()],
        ..Default::default()
    };
    tools.search(" seGOe ".into());
    assert_eq!(tools.family(1), Some("Segoe UI Light"));
    tools.search("Light".into());
    assert_eq!(tools.family(0), Some("Segoe UI Light"));
    assert_eq!(tools.family(1), None);
    assert_eq!(rgb("#00feAB"), Some(0x00feab));
    assert_eq!(rgb("FfFfFf"), Some(0xffffff));
    assert_eq!(rgb("00g234"), None);
    assert_eq!(rgb("#fff"), None);
}
