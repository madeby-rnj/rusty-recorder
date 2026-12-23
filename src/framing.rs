use super::*;
pub const RATIOS: [(&str, usize, usize); 12] = [
    ("Auto", 0, 0),
    ("16:10", 16, 10),
    ("10:16", 10, 16),
    ("16:9", 16, 9),
    ("3:2", 3, 2),
    ("4:3", 4, 3),
    ("5:4", 5, 4),
    ("1:1", 1, 1),
    ("4:5", 4, 5),
    ("3:4", 3, 4),
    ("2:3", 2, 3),
    ("9:16", 9, 16),
];
pub const SOCIAL: [(&str, usize, usize); 8] = [
    ("X Post", 1600, 900),
    ("X Cover", 1500, 500),
    ("YouTube Banner", 2560, 1440),
    ("YouTube Thumbnail", 1280, 720),
    ("YouTube Video", 1920, 1080),
    ("Instagram Post", 1080, 1080),
    ("Instagram Portrait", 1080, 1350),
    ("Instagram Story", 1080, 1920),
];
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Ratio(usize),
    Social(usize),
    Custom(usize, usize),
}
impl Default for Output {
    fn default() -> Self {
        Self::Ratio(3)
    }
}
#[derive(Default, Clone, PartialEq)]
pub struct Framing {
    pub output: Output,
    pub crop: [usize; 4],
    pub position: Point,
}
#[derive(Clone, Copy)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}
impl Area {
    pub fn uv(self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.x as f32) / self.w as f32,
            (y - self.y as f32) / self.h as f32,
        )
    }
    pub fn point(self, u: f32, v: f32) -> (f32, f32) {
        (
            self.x as f32 + u * self.w as f32,
            self.y as f32 + v * self.h as f32,
        )
    }
}

#[derive(Clone, Copy, Default)]
pub struct CropDraft {
    pub margins: [usize; 4],
    pub anchor: (i32, i32, [usize; 4]),
}
impl CropDraft {
    pub fn area(m: [usize; 4], (w, h): (usize, usize)) -> Area {
        let [l, t, r, b] = m;
        let px = |n: usize, v: usize| (n * v + 5000) / 10000;
        let (x, y) = (px(w, l), px(h, t));
        Area {
            x,
            y,
            w: w - x - px(w, r),
            h: h - y - px(h, b),
        }
    }
    fn set(&mut self, k: usize, value: i32) {
        self.margins[k] = value.clamp(0, 9000 - self.margins[k ^ 2] as i32) as usize;
    }
    fn drag(&mut self, id: usize, x: i32, y: i32, Rect(l, t, r, b): Rect) {
        let (ox, oy, m) = self.anchor;
        let dx = (x - ox) * 10000 / (r - l).max(1);
        let dy = (y - oy) * 10000 / (b - t).max(1);
        self.margins = m;
        if id == 5168 {
            for (k, d) in [dx, dy].into_iter().enumerate() {
                let n = d.clamp(-(m[k] as i32), m[k + 2] as i32);
                self.margins[k] = (m[k] as i32 + n) as usize;
                self.margins[k + 2] = (m[k + 2] as i32 - n) as usize;
            }
        } else {
            let mask = [1, 2, 4, 8, 3, 6, 12, 9][id - 5160];
            for (k, d) in [dx, dy, -dx, -dy].into_iter().enumerate() {
                if mask & (1 << k) != 0 {
                    self.set(k, m[k] as i32 + d);
                }
            }
        }
    }
}
impl App {
    pub fn draft_action(&mut self, id: usize, x: i32, y: i32) -> bool {
        let Some(d) = self.draft.as_mut() else {
            return false;
        };
        match id {
            5105 => d.margins = [0; 4],
            5106..=5109 => d.set(id - 5106, (x - 92).clamp(0, 268) * 9000 / 268),
            5160..=5168 => d.drag(id, x, y, self.bounds),
            5151 | 5152 => {
                let margins = d.margins;
                if id == 5151 {
                    let f = &mut self.clip().framing;
                    if f.crop != margins {
                        f.crop = margins;
                        f.position = (0., 0.);
                    }
                }
                self.draft = None;
                self.preview = None;
                self.status = if id == 5151 {
                    "Crop applied."
                } else {
                    "Crop cancelled."
                }
                .into();
            }
            7 | 8 | 23 | 24 | 5303..=5304 | 5401 | 5403 | 5216 => return false,
            _ => self.status = "Apply or cancel the crop first.".into(),
        }
        true
    }
}
impl Clip {
    pub fn source(&self) -> Area {
        CropDraft::area(self.framing.crop, self.preset.dims())
    }
    pub fn output(&self) -> (usize, usize) {
        match self.framing.output {
            Output::Custom(w, h) => (w, h),
            Output::Social(i) => {
                let (_, w, h) = SOCIAL[i];
                (w, h)
            }
            Output::Ratio(0) => {
                let a = self.source();
                (a.w & !1, a.h & !1)
            }
            Output::Ratio(i) => {
                let (_, w, h) = RATIOS[i];
                let n = self.preset.dims().1 / w.min(h);
                (w * n, h * n)
            }
        }
    }
    pub fn destination(&self) -> Area {
        let (width, height) = self.output();
        let src = self.source();
        let w = width - 2 * (self.scene.pad * width / 200);
        let h = height - 2 * (self.scene.pad * height / 200);
        let (w, h) = if w * src.h > h * src.w {
            ((h * src.w / src.h).max(1), h)
        } else {
            (w, (w * src.h / src.w).max(1))
        };
        Area {
            x: (width - w) / 2,
            y: (height - h) / 2,
            w,
            h,
        }
    }
    pub fn bounded_position(&self, i: usize, position: Point) -> Point {
        let (x, y, scale) = self.zoom_camera(i);
        let area = self.source();
        let (w, h) = self.preset.dims();
        let bound = |value: f32, offset: f32, start: usize, size: usize, total: usize| {
            let upper = (offset * scale + start as f32) / size as f32;
            let travel = (total as f32 * scale - size as f32) / size as f32;
            value.clamp((upper - travel).min(0.), upper.max(0.))
        };
        (
            bound(position.0, x, area.x, area.w, w),
            bound(position.1, y, area.y, area.h, h),
        )
    }
    pub fn camera(&self, i: usize) -> (f32, f32, f32) {
        if let Some(camera) = self.click_camera(i) {
            return camera;
        }
        let (x, y, scale) = self.zoom_camera(i);
        let (dx, dy) = self.bounded_position(i, self.framing.position);
        let area = self.source();
        (
            x - dx * area.w as f32 / scale,
            y - dy * area.h as f32 / scale,
            scale,
        )
    }
    pub fn compose(&self, mut src: Vec<u32>, pointer: Option<cursor::Pointer>) -> Vec<u32> {
        let (width, height) = self.output();
        let (sw, sh) = self.preset.dims();
        let area = self.source();
        let Area { x, y, w, h } = self.destination();
        if (w, h) == (sw, sh) && (width, height) == (sw, sh) && area.w == sw && area.h == sh {
            self.draw_cursor(&mut src, pointer);
            return src;
        }
        let mut out = vec![0; width * height];
        for j in y..y + h {
            let sy = area.y + (j - y) * area.h / h;
            for i in x..x + w {
                out[j * width + i] = src[sy * sw + area.x + (i - x) * area.w / w];
            }
        }
        self.draw_cursor(&mut out, pointer);
        self.paint_background(&mut out);
        out
    }
    pub fn paint_background(&self, out: &mut [u32]) {
        let (width, height) = self.output();
        let (sw, sh) = self.preset.dims();
        let Area { x, y, w, h } = self.destination();
        let rounded = self.scene.pad != 0;
        if !rounded && w == width && h == height {
            return;
        }
        for j in 0..height {
            let b = ((j as i32 - height as i32 / 2).abs() - h as i32 / 2 + 8).max(0);
            let inside = (y..y + h).contains(&j);
            let spans = if !inside || (rounded && b > 8) {
                [0..width, 0..0]
            } else if rounded {
                let radius = (w / 2).saturating_sub(8);
                [0..width / 2 - radius, width / 2 + radius..width]
            } else {
                [0..x, x + w..width]
            };
            let row = &self.scene.bg[(j * sh / height) * sw..][..sw];
            for span in spans {
                for i in span {
                    let a = ((i as i32 - width as i32 / 2).abs() - w as i32 / 2 + 8).max(0);
                    let d2 = a * a + b * b;
                    if inside && (x..x + w).contains(&i) && d2 <= 64 {
                        continue;
                    }
                    let pixel = row[i * sw / width];
                    out[j * width + i] = if d2 >= 34 * 34 {
                        pixel
                    } else {
                        let dist = (d2 as f32).sqrt() - 8.;
                        scene::mix(
                            pixel,
                            0x000512,
                            self.scene.shadow as f32 / 100. * (1. - dist / 26.).max(0.).powi(2),
                        )
                    };
                }
            }
        }
    }
}
impl App {
    pub fn reposition_preview(&mut self, x: i32, y: i32) {
        let (start_x, start_y, (dx, dy)) = self.pan_origin;
        let Rect(l, t, r, b) = self.bounds;
        let dest = self.clip.destination();
        let (w, h) = self.clip.output();
        let u = (x - start_x) as f32 * w as f32 / (r - l) as f32 / dest.w as f32;
        let v = (y - start_y) as f32 * h as f32 / (b - t) as f32 / dest.h as f32;
        let position = self.clip.bounded_position(self.at, (dx + u, dy + v));
        self.clip().framing.position = position;
    }
    pub fn dimension_key(&mut self, key: usize) {
        let Some((axis, mut value)) = self.dimension.take() else {
            return;
        };
        match key {
            27 => return,
            13 => {
                let (w, h) = self.clip.output();
                let (w, h) = if axis == 0 { (value, h) } else { (w, value) };
                if w >= 64
                    && h >= 64
                    && w % 2 == 0
                    && h % 2 == 0
                    && w.max(h) <= 2560
                    && w * h <= 2560 * 1440
                {
                    self.clip().framing.output = Output::Custom(w, h);
                    self.preview = None;
                    self.status = "Output size updated.".into();
                    return;
                }
                self.status = "Use even dimensions from 64 to 2560, up to 3,686,400 pixels.".into();
            }
            8 => value /= 10,
            48..=57 | 96..=105 if value < 1000 => value = value * 10 + key % 48,
            _ => {}
        }
        self.dimension = Some((axis, value))
    }
}
