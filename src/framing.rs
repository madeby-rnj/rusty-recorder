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
impl Clip {
    pub fn source(&self) -> Area {
        let (w, h) = self.preset.dims();
        let [l, t, r, b] = self.framing.crop;
        let x = w * l / 100;
        let y = h * t / 100;
        Area {
            x,
            y,
            w: w - x - w * r / 100,
            h: h - y - h * b / 100,
        }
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
        let (x, y, scale) = self.zoom_camera(i);
        let (dx, dy) = self.bounded_position(i, self.framing.position);
        let area = self.source();
        (
            x - dx * area.w as f32 / scale,
            y - dy * area.h as f32 / scale,
            scale,
        )
    }
    pub fn compose(&self, src: Vec<u32>) -> Vec<u32> {
        let (width, height) = self.output();
        let (sw, sh) = self.preset.dims();
        let area = self.source();
        let Area { x, y, w, h } = self.destination();
        if (w, h) == (sw, sh) && (width, height) == (sw, sh) && area.w == sw && area.h == sh {
            return src;
        }
        let mut out = vec![0; width * height];
        for j in 0..height {
            let inside = (y..y + h).contains(&j);
            let sy = area.y + j.saturating_sub(y) * area.h / h;
            for i in 0..width {
                let index = j * width + i;
                let a = (i as i32 - width as i32 / 2).abs() - w as i32 / 2 + 8;
                let b = (j as i32 - height as i32 / 2).abs() - h as i32 / 2 + 8;
                if inside
                    && (x..x + w).contains(&i)
                    && (self.scene.pad == 0 || a.max(0).pow(2) + b.max(0).pow(2) <= 64)
                {
                    out[index] = src[sy * sw + area.x + (i - x) * area.w / w];
                } else {
                    let dist = ((a.max(0).pow(2) + b.max(0).pow(2)) as f32).sqrt() - 8.;
                    out[index] = scene::mix(
                        self.scene.bg[(j * sh / height) * sw + i * sw / width],
                        0x000512,
                        self.scene.shadow as f32 / 100. * (1. - dist / 26.).max(0.).powi(2),
                    );
                }
            }
        }
        out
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
