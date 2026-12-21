use super::*;
#[derive(Default, Clone, Copy)]
pub struct Options {
    pub gif: bool,
    pub size: usize,
    pub rate: usize,
}
pub const RATES: [usize; 4] = [0, 24, 30, 60];
pub const SIZES: [(&str, usize, usize); 5] = [
    ("Current", 0, 0),
    ("HD", 1280, 720),
    ("FHD", 1920, 1080),
    ("QHD", 2560, 1440),
    ("4K", 3840, 2160),
];
impl Options {
    pub fn dims(self, clip: &Clip) -> (usize, usize) {
        let (w, h) = clip.output();
        if self.size == 0 {
            return (w, h);
        }
        let (_, long, short) = SIZES[self.size];
        let scale = (long as f64 / w.max(h) as f64).min(short as f64 / w.min(h) as f64);
        let even = |n: usize| ((n as f64 * scale / 2.).round() as usize * 2).max(2);
        (even(w), even(h))
    }
    pub fn fps(self, clip: &Clip) -> usize {
        if self.rate == 0 {
            FPS / clip.preset.step()
        } else {
            RATES[self.rate]
        }
    }
    pub fn warning(self, clip: &Clip) -> &'static str {
        let (w, h) = self.dims(clip);
        if w.min(h) < 64 {
            return "Choose a less extreme ratio.";
        }
        if self.gif && self.fps(clip) > 30 {
            return "For GIF, select 24 or 30 fps.";
        }
        ""
    }
}
impl Clip {
    pub fn fps(&self) -> usize {
        self.encoding.fps(self)
    }
    pub fn end_tick(&self) -> usize {
        self.trim
            .1
            .unwrap_or(self.frames.len())
            .min(self.frames.len())
    }
    pub fn output_frames(&self) -> usize {
        ((self.end_tick() - self.trim.0) * self.fps()).div_ceil(FPS)
    }
    pub fn output_tick(&self, i: usize) -> usize {
        self.sample_at(self.trim.0 + i * FPS / self.fps())
    }
}
