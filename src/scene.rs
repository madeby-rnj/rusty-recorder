use super::*;
pub const PALETTE: [[u32; 3]; 20] = [
    [0x061149, 0x1964da, 0x9cf3ff],
    [0x220f45, 0x943afb, 0xffbacb],
    [0x021d27, 0x00898c, 0xb7ffe1],
    [0x31082d, 0xe83560, 0xffd97c],
    [0x161822, 0x444755, 0xe7edf0],
    [0x171751, 0x766cff, 0xffbffc],
    [0x370b20, 0xfe641e, 0xffef88],
    [0x132b35, 0x366ba3, 0xffdfba],
    [0x081137, 0x0046dd, 0x5dedfd],
    [0x260f4d, 0xf2449e, 0xffca73],
    [0x11342b, 0x71b738, 0xfef88b],
    [0x280636, 0x7039dd, 0x23deee],
    [0x370a1c, 0xd31544, 0xff9e76],
    [0x070e34, 0x116697, 0xf0daef],
    [0x17161d, 0x876d6f, 0xf8dbcb],
    [0x111218, 0x111218, 0x111218],
    [0x294eea; 3],
    [0xb7c6ff; 3],
    [0xff9f77; 3],
    [0xeaeef5; 3],
];
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = (t.clamp(0., 1.) * 256.) as u32;
    let m = |k: u32| ((((a >> k) & 255) * (256 - t) + ((b >> k) & 255) * t) >> 8) << k;
    m(0) | m(8) | m(16)
}
fn pattern(id: usize, w: usize, h: usize) -> Vec<(f32, f32)> {
    if id >= 15 {
        return Vec::new();
    }
    let n = id as f32;
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32;
            let v = y as f32 / h as f32;
            let wave =
                (u * 4.8 + n * 1.7 + v * 1.1).sin() * 0.18 + (u * 2.8 - v * 2.2 + n).cos() * 0.16;
            let f = (v + wave) * 5.4 + u * 1.2 + n;
            let base = 0.46 + 0.28 * f.cos() + 0.17 * (u * 4. + v * 3. + n).sin();
            let ridge = 0.27 * (-(f.sin() * 6.).abs()).exp()
                + 0.13 * (f * 3.).cos()
                + 0.075 * (f * 6.).sin();
            pixels.push((base, ridge));
        }
    }
    pixels
}
fn colorize(id: usize, terms: &[(f32, f32)], pixels: &mut [u32]) {
    let [a, b, c] = PALETTE[id % 20];
    if terms.is_empty() {
        pixels.fill(b);
        return;
    }
    let ramp: [u32; 514] = std::array::from_fn(|i| {
        if i < 257 {
            mix(a, b, i as f32 / 256.)
        } else {
            mix(b, c, (i - 257) as f32 / 256.)
        }
    });
    for (pixel, &(base, ridge)) in pixels.iter_mut().zip(terms) {
        let t = base + ridge;
        let index = if t < 0.55 {
            (t / 0.55 * 256.).clamp(0., 256.) as usize
        } else {
            257 + ((t - 0.55) / 0.45 * 256.).clamp(0., 256.) as usize
        };
        *pixel = ramp[index];
    }
}
pub fn paper(id: usize, w: usize, h: usize) -> Vec<u32> {
    let mut pixels = vec![0; w * h];
    colorize(id, &pattern(id, w, h), &mut pixels);
    pixels
}
#[derive(Clone, PartialEq)]
pub struct Scene {
    pub image: Option<Arc<wallpaper::Image>>,
    pub id: usize,
    pub pad: usize,
    pub blur: usize,
    pub shadow: usize,
    pub cursor: usize,
    pub size: usize,
    pub effect: usize,
    pub visible: bool,
    pub pulse: bool,
    pub hide: bool,
    pub bg: Arc<Vec<u32>>,
    sharp: Arc<Vec<u32>>,
}
impl Default for Scene {
    fn default() -> Self {
        let mut scene = Self {
            image: None,
            id: 0,
            pad: 0,
            blur: 34,
            shadow: 65,
            cursor: 0,
            size: 30,
            effect: 1,
            visible: true,
            pulse: true,
            hide: false,
            bg: Arc::default(),
            sharp: Arc::default(),
        };
        scene.rebuild(Preset::default());
        scene
    }
}
pub const BLUR_LEFT: i32 = 100;
pub const BLUR_SPAN: i32 = 252;
pub fn blur_value(x: i32) -> usize {
    (((x - BLUR_LEFT).clamp(0, BLUR_SPAN) * 100 + BLUR_SPAN / 2) / BLUR_SPAN) as usize
}
pub fn blur_x(value: usize) -> i32 {
    BLUR_LEFT + (value as i32 * BLUR_SPAN + 50) / 100
}
impl Scene {
    pub fn rebuild(&mut self, preset: Preset) {
        let (width, height) = preset.dims();
        self.sharp = match &self.image {
            Some(img) => Arc::new(wallpaper::scaled(img, width, height)),
            None => Arc::new(paper(self.id, width, height)),
        };
        self.bg = Arc::default();
        self.repaint()
    }
    fn repaint(&mut self) {
        if self.blur == 0 || (self.image.is_none() && self.id >= 15) {
            self.bg = self.sharp.clone();
            return;
        }
        if Arc::ptr_eq(&self.bg, &self.sharp) {
            self.bg = Arc::default();
        }
        let pixels = Arc::make_mut(&mut self.bg);
        pixels.resize(self.sharp.len(), 0);
        wallpaper::blur(&self.sharp, self.blur, pixels);
    }
    pub fn set_blur(&mut self, blur: usize) -> bool {
        if self.blur == blur {
            return false;
        }
        self.blur = blur;
        if self.image.is_none() && self.id >= 15 {
            return false;
        }
        self.repaint();
        true
    }
    pub fn settings(&self) -> Self {
        Self {
            bg: Arc::default(),
            sharp: Arc::default(),
            ..self.clone()
        }
    }
    pub fn restore(&mut self, mut saved: Self, preset: Preset) {
        if saved.id == self.id && saved.image == self.image {
            self.set_blur(saved.blur);
            saved.bg = self.bg.clone();
            saved.sharp = self.sharp.clone();
        } else {
            saved.rebuild(preset)
        }
        *self = saved;
    }
}
