#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    #[default]
    Full60,
    Full30,
    Hd30,
}
impl Preset {
    pub fn dims(self) -> (usize, usize) {
        match self {
            Self::Hd30 => (1280, 720),
            _ => (1920, 1080),
        }
    }
    pub fn step(self) -> usize {
        match self {
            Self::Full60 => 1,
            _ => 2,
        }
    }
}
pub const FPS: usize = 60;

pub type Point = (f32, f32);
#[derive(Clone, PartialEq)]
pub struct Zoom {
    pub start: usize,
    pub len: usize,
    pub click: Option<Point>,
    pub manual: Option<Point>,
    pub factor: f32,
    pub cinematic: bool,
}
pub const AMOUNTS: [f32; 6] = [1.25, 1.5, 1.8, 2.2, 3.5, 5.0];
impl Zoom {
    pub fn end(&self) -> usize {
        self.start + self.len
    }
    pub fn camera(&self, i: usize, center: Point) -> (f32, f32, f32) {
        if i < self.start || i >= self.end() {
            return (0., 0., 1.);
        }
        let edge = (i - self.start).min(self.end() - i - 1);
        let ramp = (if self.cinematic { 48 } else { 12 })
            .min((self.len - 1) / 2)
            .max(1);
        let t = (edge as f32 / ramp as f32).min(1.);
        let blend = if self.cinematic {
            t * t * t * (10. + t * (6. * t - 15.))
        } else {
            t * t * (3. - 2. * t)
        };
        let scale = 1. + (self.factor - 1.) * blend;
        let (a, b) = self.manual.or(self.click).unwrap_or(center);
        (a * (1. - 1. / scale), b * (1. - 1. / scale), scale)
    }
}
#[derive(Default, Clone)]
pub struct Clip {
    pub audio: crate::audio::Tracks,
    pub trim: (usize, Option<usize>),
    pub encoding: crate::Options,
    pub framing: crate::framing::Framing,
    pub preset: Preset,
    pub scene: crate::scene::Scene,
    pub clicks: Vec<(usize, Point)>,
    pub frames: crate::cache::Frames,
    pub zooms: Vec<Zoom>,
}
impl Clip {
    pub fn sample_at(&self, tick: usize) -> usize {
        tick - tick % self.preset.step()
    }
    pub fn set_preset(&mut self, preset: Preset) {
        if self.preset.dims() != preset.dims() {
            self.scene.rebuild(preset);
        }
        self.preset = preset;
    }
    pub fn center(&self) -> Point {
        let (width, height) = self.preset.dims();
        (width as f32 / 2., height as f32 / 2.)
    }
    pub fn add(&mut self, i: usize, click: Option<Point>, cinematic: bool, manual: bool) -> usize {
        let k = self.zooms.partition_point(|z| z.start < i);
        if k > 0 {
            let prev = &mut self.zooms[k - 1];
            prev.len = prev.len.min(i - prev.start);
        }
        let end = self.zooms.get(k).map_or(i + 120, |z| z.start.min(i + 120));
        self.zooms.insert(
            k,
            Zoom {
                start: i,
                len: end.saturating_sub(i).max(1),
                click,
                manual: manual.then(|| self.center()),
                factor: 1.8,
                cinematic,
            },
        );
        k
    }
    pub fn zoom_camera(&self, i: usize) -> (f32, f32, f32) {
        self.zooms
            .iter()
            .find(|z| i >= z.start && i < z.end())
            .map_or((0., 0., 1.), |z| z.camera(i, self.center()))
    }
    pub fn render(&self, i: usize) -> std::io::Result<Vec<u32>> {
        let (width, height) = self.preset.dims();
        let relative = height as f32 / 1080.;

        let (x, y, scale) = self.camera(i);
        let (data, cursor) = self.frames.pixels(i, self.scene.hide)?;
        let mut out = if scale == 1. && x == 0. && y == 0. {
            data
        } else {
            let mut buf = vec![0; width * height];
            for row in 0..height {
                let base = ((y + row as f32 / scale) as usize).min(height - 1) * width;
                for col in 0..width {
                    buf[row * width + col] =
                        data[base + ((x + col as f32 / scale) as usize).min(width - 1)];
                }
            }
            buf
        };

        let s = &self.scene;
        let click = self
            .clicks
            .iter()
            .rev()
            .find(|(t, _)| *t <= i && i - *t < 32);
        if let Some((t, (a, b))) = click {
            let u = i.abs_diff(*t) as f32 / 32.;
            let (cx, cy) = (((a - x) * scale) as i32, ((b - y) * scale) as i32);
            if s.effect > 0 {
                for dy in -72..=72 {
                    for dx in -72..=72 {
                        let (px, py) = (cx + dx, cy + dy);
                        if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                            continue;
                        }
                        let r = ((dx * dx + dy * dy) as f32).sqrt() / relative;
                        let rad = 20. + 48. * u;
                        if match s.effect {
                            1 => (r - rad).abs() < 2.,
                            2 => r < rad,
                            4 => {
                                let (a, b) =
                                    (dx.abs() as f32 / relative, dy.abs() as f32 / relative);
                                r >= rad * 0.58
                                    && r <= rad
                                    && (a.min(b) < 2. || (a - b).abs() < 2.8)
                            }
                            _ => (r - rad).abs() < 2. || (r - rad * 0.6).abs() < 1.5,
                        } {
                            let p = &mut out[py as usize * width + px as usize];
                            *p = crate::scene::mix(
                                *p,
                                0x56baff,
                                (1. - u) * if s.effect == 2 { 0.55 } else { 1. },
                            );
                        }
                    }
                }
            }
        }
        if let Some((a, b)) = cursor.filter(|_| s.visible) {
            let size = 2.
                * relative
                * (0.7 + s.size as f32 / 45.)
                * if s.pulse && click.is_some_and(|(t, _)| i - *t < 12) {
                    0.78
                } else {
                    1.
                };
            let off = if s.cursor % 4 == 2 { 9. * size } else { 0. };
            for dy in 0..(23. * size) as i32 {
                for dx in 0..(20. * size) as i32 {
                    let (px, py) = (
                        ((a - x) * scale - off) as i32 + dx,
                        ((b - y) * scale - off) as i32 + dy,
                    );
                    if px >= 0 && py >= 0 && px < width as i32 && py < height as i32 {
                        if let Some(c) = crate::scene::pointer_pixel(
                            s.cursor,
                            dx as f32 / size,
                            dy as f32 / size,
                        ) {
                            out[py as usize * width + px as usize] = c;
                        }
                    }
                }
            }
        }
        Ok(self.compose(out))
    }
}
