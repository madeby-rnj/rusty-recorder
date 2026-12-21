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
pub fn paper(id: usize, blur: f32, w: usize, h: usize) -> Vec<u32> {
    if id >= 20 {
        return vec![PALETTE[id - 20][1]; w * h];
    }
    let [a, b, c] = PALETTE[id];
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
            let ridge = (1. - blur)
                * (0.27 * (-(f.sin() * 6.).abs()).exp()
                    + 0.13 * (f * 3.).cos()
                    + 0.075 * (f * 6.).sin());
            let t = base + ridge;
            pixels.push(if t < 0.55 {
                mix(a, b, t / 0.55)
            } else {
                mix(b, c, (t - 0.55) / 0.45)
            });
        }
    }
    pixels
}
#[derive(Clone, PartialEq)]
pub struct Scene {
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
}
impl Default for Scene {
    fn default() -> Self {
        let (width, height) = Preset::default().dims();
        Self {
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
            bg: Arc::new(paper(0, 0.34, width, height)),
        }
    }
}
impl Scene {
    pub fn rebuild(&mut self, preset: Preset) {
        let (width, height) = preset.dims();
        self.bg = Arc::new(paper(self.id, self.blur as f32 / 100., width, height));
    }
}
pub fn pointer_pixel(style: usize, x: f32, y: f32) -> Option<u32> {
    let inside = |a: f32, b: f32| match style % 4 {
        2 => (a - 9.).powi(2) + (b - 9.).powi(2) < 73.,
        3 => a >= 0. && b >= 0. && a + b * 0.5 < 18. && b + a * 0.5 < 18. && a.min(b) < 7.,
        _ => {
            a >= 0.
                && b >= 0.
                && ((a < 0.93 * b + 0.6 && b <= 14. && a <= 13. && b < 19. - a)
                    || (b >= 11. && b <= 21. && (a - 0.43 * b).abs() < 2.3))
        }
    };
    if !inside(x, y) {
        return None;
    }
    let edge =
        !inside(x - 1.2, y) || !inside(x + 1.2, y) || !inside(x, y - 1.2) || !inside(x, y + 1.2);
    Some(if edge {
        if style == 0 {
            0x0a0b10
        } else {
            0xffffff
        }
    } else {
        [
            0xffffff, 0x141416, 0xb8bdce, 0x151519, 0x158cff, 0xff6951, 0x208aff, 0x935cff,
        ][style]
    })
}
