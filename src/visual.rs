use super::*;
use std::{fs::File, io};
pub enum Pixels {
    Still(Vec<u32>),
    Type(type_layer::Typography),
    Capture(camera::Frames),
    Video(File, Vec<(u64, usize)>),
}
pub struct MediaSource {
    pub path: PathBuf,
    pub timestamp: i64,
    pub len: u64,
    pub modified: Option<std::time::SystemTime>,
}
pub struct Layer {
    pub source: Option<MediaSource>,
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub ticks: usize,
    pub pixels: Pixels,
}
impl PartialEq for Layer {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
#[derive(Clone, Copy)]
struct Transform {
    bounds: Rect,
    visible: Rect,
    opacity: u32,
}
pub fn webcam_bounds(s: camera::Style, src: (usize, usize), area: Rect) -> Rect {
    let Rect(l, t, r, b) = area;
    let dest = ((r - l).max(1) as usize, (b - t).max(1) as usize);
    let mut fx = effects::Effects::default();
    s.apply(&mut fx);
    let mut tr = Transform::new(src, dest, &fx, 0);
    tr.inset(s.padding, dest.0, dest.1, &fx, 0, true);
    let Rect(x, y, right, bottom) = tr.bounds;
    Rect(l + x, t + y, l + right, t + bottom)
}
impl Transform {
    fn new(src: (usize, usize), dest: (usize, usize), fx: &effects::Effects, t: usize) -> Self {
        let (w, h) = (dest.0 as f64, dest.1 as f64);
        let ratio = (w / src.0 as f64).min(h / src.1 as f64) * fx.value(effects::SCALE, t) / 100.;
        let width = (src.0 as f64 * ratio).round().max(1.) as i32;
        let height = (src.1 as f64 * ratio).round().max(1.) as i32;
        let x = ((w - width as f64) / 2. + w * fx.value(effects::X, t) / 100.).round() as i32;
        let y = ((h - height as f64) / 2. + h * fx.value(effects::Y, t) / 100.).round() as i32;
        let crop = |i, n: i32| (n as f64 * fx.value(i, t) / 100.).round() as i32;
        let visible = Rect(
            (x + crop(4, width)).max(0),
            (y + crop(5, height)).max(0),
            (x + width - crop(6, width)).min(w as i32),
            (y + height - crop(7, height)).min(h as i32),
        );
        Self {
            bounds: Rect(x, y, x + width, y + height),
            visible,
            opacity: (fx.value(effects::OPACITY, t) * 255.).round() as u32,
        }
    }
    fn inset(
        &mut self,
        pad: usize,
        w: usize,
        h: usize,
        fx: &effects::Effects,
        t: usize,
        relative: bool,
    ) {
        let p = (pad * w.min(h) / 100) as i32;
        let Rect(x, y, r, b) = self.bounds;
        let (width, height) = (r - x, b - y);
        let place = |i, n: i32, len: i32, v: i32| {
            let space = n - len - 2 * p;
            if space < 0 {
                return v;
            }
            if relative {
                p + ((fx.value(i, t) / 100. + 0.5).clamp(0., 1.) * space as f64).round() as i32
            } else {
                v.clamp(p, p + space)
            }
        };
        let l = place(effects::X, w as i32, width, x);
        let top = place(effects::Y, h as i32, height, y);
        let crop = |i, n: i32| (fx.value(i, t) * n as f64 / 100.).round() as i32;
        self.bounds = Rect(l, top, l + width, top + height);
        self.visible = Rect(
            (l + crop(4, width)).max(0),
            (top + crop(5, height)).max(0),
            (l + width - crop(6, width)).min(w as i32),
            (top + height - crop(7, height)).min(h as i32),
        );
    }
    fn paint(
        &self,
        source: (usize, usize),
        stride: usize,
        out: &mut [u32],
        pixel: impl Fn(usize, usize) -> u32,
    ) {
        let Rect(x, y, r, b) = self.bounds;
        let Rect(l, top, right, bottom) = self.visible;
        let opacity = self.opacity;
        if opacity == 0 || l >= right || top >= bottom {
            return;
        }
        for j in top..bottom {
            let sy = (j - y) as usize * source.1 / (b - y) as usize;
            for i in l..right {
                let sx = (i - x) as usize * source.0 / (r - x) as usize;
                let src = pixel(sx, sy);
                let alpha = src >> 24;
                if alpha == 0 {
                    continue;
                }
                let dst = &mut out[j as usize * stride + i as usize];
                if alpha == 255 && opacity == 25500 {
                    *dst = src & 0xffffff;
                    continue;
                }
                let inv = 255 * 25500 - alpha * opacity;
                let blend = |s: u32| {
                    ((((src >> s) & 255) * opacity * 255 + ((*dst >> s) & 255) * inv + 3251250)
                        / 6502500)
                        .min(255)
                };
                *dst = blend(0) | (blend(8) << 8) | (blend(16) << 16);
            }
        }
    }
}
impl Clip {
    pub fn visible_center(&self, t: usize) -> Point {
        let Some(p) = self.audio.lanes.primary(t) else {
            return (0.5, 0.5);
        };
        let dims = self.output();
        let tr = Transform::new(dims, dims, &p.fx, p.local(t));
        let Rect(x, y, r, b) = tr.bounds;
        let Rect(l, top, right, bottom) = tr.visible;
        let d = self.destination();
        let midpoint = |start, end, a, b, extent: usize, origin: usize, size: usize| {
            let uv = |v: i32| {
                ((v - start) as f32 * extent as f32 / (end - start) as f32 - origin as f32)
                    / size as f32
            };
            let lo = uv(a).max(0.);
            let hi = uv(b).min(1.);
            if hi > lo {
                (lo + hi) * 0.5
            } else {
                0.5
            }
        };
        (
            midpoint(x, r, l, right, dims.0, d.x, d.w),
            midpoint(y, b, top, bottom, dims.1, d.y, d.h),
        )
    }
    pub fn effect_point(&self, t: usize, point: Point, inverse: bool) -> Option<Point> {
        let Some(p) = self.audio.lanes.primary(t) else {
            return Some(point);
        };
        let dims = self.output();
        let tr = Transform::new(dims, dims, &p.fx, p.local(t));
        let Rect(x, y, r, b) = tr.bounds;
        let Rect(l, top, right, bottom) = tr.visible;
        let scale = (
            ((r - x) as f32 / dims.0 as f32),
            ((b - y) as f32 / dims.1 as f32),
        );
        let (u, v) = if inverse {
            point
        } else {
            (x as f32 + point.0 * scale.0, y as f32 + point.1 * scale.1)
        };
        if tr.opacity == 0
            || u < l as f32
            || v < top as f32
            || u >= right as f32
            || v >= bottom as f32
        {
            return None;
        }
        Some(if inverse {
            ((u - x as f32) / scale.0, (v - y as f32) / scale.1)
        } else {
            (u, v)
        })
    }
}
pub fn primary(p: &Piece, source: usize, dims: (usize, usize), pixels: Vec<u32>) -> Vec<u32> {
    let tr = Transform::new(dims, dims, &p.fx, source);
    let Rect(l, y, r, b) = tr.visible;
    if l == 0
        && y == 0
        && r == dims.0 as i32
        && b == dims.1 as i32
        && tr.bounds.0 == 0
        && tr.bounds.1 == 0
        && tr.bounds.2 == r
        && tr.bounds.3 == b
        && tr.opacity == 25500
    {
        return pixels;
    }
    let mut out = vec![0; pixels.len()];
    tr.paint(dims, dims.0, &mut out, |x, y| {
        pixels[y * dims.0 + x] | 0xff000000
    });
    out
}
pub const fn timestamp(tick: usize) -> u64 {
    ((tick as u128 * 10_000_000 + FPS as u128 / 2) / FPS as u128) as u64
}
impl Layer {
    pub fn image(path: &std::path::Path, ticks: usize) -> Result<Self, String> {
        let (width, height, pixels) = unsafe { wallpaper::decode(path, 0, 0) }
            .map_err(|_| "Cannot load this local image. Choose a PNG, JPEG or BMP up to 64 MP.")?;
        Ok(Self {
            source: None,
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            width,
            height,
            ticks,
            pixels: Pixels::Still(pixels),
        })
    }
    pub fn rect(&self, p: &Piece, t: usize, w: usize, h: usize) -> Rect {
        let Ok((tr, (width, _))) = self.transform(p, t, w, h) else {
            return Rect::default();
        };
        let mut r = tr.visible;
        if let Pixels::Type(style) = &self.pixels {
            if let Ok(image) = type_layer::render(style) {
                let x =
                    |i: usize| tr.bounds.0 + (tr.bounds.2 - tr.bounds.0) * i as i32 / width as i32;
                r.0 = r.0.max(x(image.span.0));
                r.2 = r.2.min(x(image.span.1));
            }
        }
        r
    }
    fn transform(
        &self,
        p: &Piece,
        t: usize,
        w: usize,
        h: usize,
    ) -> io::Result<(Transform, (usize, usize))> {
        let size = if let Pixels::Type(style) = &self.pixels {
            (1200, type_layer::render(style)?.height)
        } else if let Some(style) = p.camera {
            style.crop(self.width, self.height)
        } else {
            (self.width, self.height)
        };
        let mut tr = Transform::new(size, (w, h), &p.fx, p.local(t));
        if let Some(style) = p.camera {
            tr.inset(style.padding, w, h, &p.fx, p.local(t), true);
        }
        if let Pixels::Type(style) = &self.pixels {
            if style.caption {
                tr.inset(2, w, h, &p.fx, p.local(t), false);
            }
        }
        Ok((tr, size))
    }
    pub fn frame(&self, source: usize, w: usize, h: usize) -> io::Result<Vec<u32>> {
        let mut out = vec![0; w * h];
        self.composite(source, &effects::Effects::default(), w, h, &mut out)?;
        Ok(out)
    }
    pub fn draw(
        &self,
        p: &Piece,
        tick: usize,
        w: usize,
        h: usize,
        out: &mut [u32],
    ) -> io::Result<()> {
        let (tr, size) = self.transform(p, tick, w, h)?;
        self.paint(tr, size, p.local(tick), p.camera, w, out)
    }
    fn composite(
        &self,
        t: usize,
        fx: &effects::Effects,
        w: usize,
        h: usize,
        out: &mut [u32],
    ) -> io::Result<()> {
        let tr = Transform::new((self.width, self.height), (w, h), fx, t);
        self.paint(tr, (self.width, self.height), t, None, w, out)
    }
    fn paint(
        &self,
        tr: Transform,
        size: (usize, usize),
        t: usize,
        camera: Option<camera::Style>,
        w: usize,
        out: &mut [u32],
    ) -> io::Result<()> {
        if let Pixels::Type(style) = &self.pixels {
            let bitmap = type_layer::render(style)?;
            tr.paint(size, w, out, |x, y| bitmap.pixels[y * size.0 + x]);
            return Ok(());
        }
        let mut buffer = Vec::new();
        if let Pixels::Video(file, times) = &self.pixels {
            let ns = timestamp(t);
            let index = times[times.partition_point(|&(t, _)| t <= ns).saturating_sub(1)].1;
            let len = self.width * self.height * 3 / 2;
            buffer.resize(len, 0u8);
            cache::read(file, index as u64 * len as u64, &mut buffer)?;
        }
        if let Pixels::Capture(frames) = &self.pixels {
            if !frames.read(t, &mut buffer)? {
                return Ok(());
            }
        }
        tr.paint(size, w, out, |x, y| {
            if camera.is_some_and(|s| !s.inside(x, y, size)) {
                return 0;
            }
            let (x, y) = (
                x + (self.width - size.0) / 2,
                y + (self.height - size.1) / 2,
            );
            let index = y * self.width + x;
            match &self.pixels {
                Pixels::Still(pixels) => pixels[index],
                Pixels::Type(_) => unreachable!(),
                Pixels::Capture(..) | Pixels::Video(..) => {
                    nv12(&buffer, self.width, self.height, x, y)
                }
            }
        });
        Ok(())
    }
}
impl App {
    pub fn select_text_at(&mut self, x: i32, y: i32) -> bool {
        let Rect(l, t, r, b) = self.bounds;
        if !(l..r).contains(&x) || !(t..b).contains(&y) {
            return false;
        }
        let (w, h) = self.clip.output();
        let (x, y) = ((x - l) * w as i32 / (r - l), (y - t) * h as i32 / (b - t));
        let lanes = &self.clip.audio.lanes;
        for (i, p) in lanes.music.iter().enumerate().rev() {
            let Some(v) = &p.visual else { continue };
            let state = lanes.row_state(p.row);
            if state.muted || !p.contains(self.at) || p.effect(effects::OPACITY, self.at) == 0 {
                continue;
            }
            let Rect(a, b, c, d) = v.rect(p, self.at, w, h);
            if (a..c).contains(&x) && (b..d).contains(&y) {
                if state.locked || p.typography().is_none() {
                    return false;
                }
                self.selection.active = Some((true, i));
                self.selection.key_focus = false;
                self.selection.transition = Default::default();
                self.tab = p.panel();
                self.inspector_scroll = 0;
                let pos = lanes
                    .order()
                    .iter()
                    .position(|&row| row == p.row)
                    .unwrap_or(0);
                self.selection.first = (pos + 1).saturating_sub(self.tracks_layout().visible);
                return true;
            }
        }
        false
    }
    pub fn begin_text_resize(&mut self, x: i32, y: i32) {
        self.letters.resize = None;
        let Some(p) = self.selected_piece().filter(|p| p.typography().is_some()) else {
            return;
        };
        let (w, h) = self.clip.output();
        let Ok((tr, _)) = p.visual.as_ref().unwrap().transform(p, self.at, w, h) else {
            return;
        };
        let Rect(l, t, r, b) = self.bounds;
        let cx = l as f64 + (tr.bounds.0 + tr.bounds.2) as f64 * (r - l) as f64 / (2. * w as f64);
        let cy = t as f64 + (tr.bounds.1 + tr.bounds.3) as f64 * (b - t) as f64 / (2. * h as f64);
        let distance = (x as f64 - cx).hypot(y as f64 - cy).max(1.);
        self.letters.resize = Some((cx, cy, distance, p.effect(effects::SCALE, self.at)));
    }
    pub fn layer_action(&mut self, id: usize, x: i32, y: i32) {
        if self.locked_piece() {
            self.status = "Unlock this layer before editing.".into();
            return;
        }
        let Some((true, k)) = self.selection.active else {
            return;
        };
        let Rect(l, t, r, b) = self.bounds;
        let anchor = self.selection.placement;
        let resize = self.letters.resize;
        let at = self.at;
        let p = &mut self.clip().audio.lanes.music[k];
        if p.visual.is_none() {
            return;
        }
        match id {
            7340 => {
                if let Some((cx, cy, distance, scale)) = resize {
                    let ratio = (x as f64 - cx).hypot(y as f64 - cy) / distance;
                    p.set_effect(effects::SCALE, at, (scale as f64 * ratio).round() as i32);
                }
            }
            5627 => {
                if let Some((ox, oy, sx, sy)) = anchor {
                    let (mut dx, mut dy) = (r - l, b - t);
                    if let (Some(cam), Some(v)) = (p.camera, &p.visual) {
                        let Rect(a, b, c, d) =
                            v.rect(p, at, dx.max(1) as usize, dy.max(1) as usize);
                        let pad = 2 * cam.padding as i32 * dx.min(dy) / 100;
                        if dx > c - a + pad {
                            dx -= c - a + pad
                        }
                        if dy > d - b + pad {
                            dy -= d - b + pad
                        }
                    }
                    p.set_effect(
                        effects::X,
                        at,
                        sx + ((x - ox) as f64 * 100. / dx.max(1) as f64).round() as i32,
                    );
                    p.set_effect(
                        effects::Y,
                        at,
                        sy + ((y - oy) as f64 * 100. / dy.max(1) as f64).round() as i32,
                    );
                }
            }
            _ => return,
        }
        self.preview = None;
    }
}

#[cfg(test)]
const _: () = {
    assert!(timestamp(0) == 0);
    assert!(timestamp(4) == 666667);
    assert!(timestamp(FPS) == 10000000);
};
#[cfg(test)]
#[test]
fn transparent_layer_stays_inside_frame() {
    let layer = Layer {
        source: None,
        name: String::new(),
        width: 2,
        height: 1,
        ticks: 60,
        pixels: Pixels::Still(vec![0, 0xff112233]),
    };
    let mut p = Piece::new(0, 60, None);
    p.set_effect(effects::X, 0, 25);
    p.set_effect(effects::Y, 0, 38);
    p.set_effect(effects::SCALE, 0, 50);
    let mut out = vec![0x445566; 64];
    layer.draw(&p, 0, 8, 8, &mut out).unwrap();
    for i in 0..64 {
        assert_eq!(
            out[i],
            if i / 8 >= 6 && i % 8 >= 6 {
                0x112233
            } else {
                0x445566
            }
        );
    }
}

pub fn nv12(buffer: &[u8], w: usize, h: usize, x: usize, y: usize) -> u32 {
    let index = y * w + x;
    let off = w * h + (y / 2) * w + (x & !1);
    let a = 298 * (buffer[index] as i32 - 16);
    let u = buffer[off] as i32 - 128;
    let v = buffer[off + 1] as i32 - 128;
    let channel = |v: i32| ((a + v + 128) >> 8).clamp(0, 255) as u32;
    0xff000000 | channel(459 * v) << 16 | channel(-55 * u - 136 * v) << 8 | channel(541 * u)
}
