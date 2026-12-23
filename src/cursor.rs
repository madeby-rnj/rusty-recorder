use super::*;

const ARROW: &[Point] = &[
    (0., 0.),
    (19., 17.),
    (11., 17.),
    (16., 26.),
    (11., 28.),
    (6., 19.),
    (0., 25.),
    (0., 0.),
];
const POINTER: &[Point] = &[(0., 0.), (24., 12.), (12., 15.), (7., 26.), (0., 0.)];

pub struct Style {
    path: &'static [Point],
    pub fill: u32,
    pub outline: u32,
}
impl Style {
    pub fn new(index: usize) -> Self {
        Self {
            path: match index % 4 {
                2 => &[],
                3 => POINTER,
                _ => ARROW,
            },
            fill: [
                0xffffff, 0x16161a, 0x9da2b3, 0x16161a, 0x0784f5, 0xff705a, 0x0784f5, 0x9960ff,
            ][index],
            outline: if index == 0 { 0x040406 } else { 0xf5f5f7 },
        }
    }
    pub unsafe fn swatch(&self, d: &canvas::Canvas, x: f32, y: f32) {
        if self.path.is_empty() {
            d.circle(x, y, 11., self.outline, 0.);
            d.circle(x, y, 9.6, self.fill, 0.);
        } else {
            let (cx, cy) = if self.path.len() == POINTER.len() {
                (10., 12.)
            } else {
                (9., 13.)
            };
            let points: Vec<_> = self
                .path
                .iter()
                .map(|(a, b)| (a + x - cx, b + y - cy))
                .collect();
            d.polygon(&points, self.fill);
            d.stroke(&points, 1.65, self.outline);
            for &(a, b) in &points[1..] {
                d.circle(a, b, 0.825, self.outline, 0.);
            }
        }
    }
    fn distance(&self, x: f32, y: f32) -> f32 {
        if self.path.is_empty() {
            return (x * x + y * y).sqrt() - 10.3;
        }
        let mut inside = false;
        let mut distance = f32::INFINITY;
        for edge in self.path.windows(2) {
            let (ax, ay) = edge[0];
            let (bx, by) = edge[1];
            let (dx, dy) = (bx - ax, by - ay);
            let (u, v) = (x - ax, y - ay);
            let t = ((u * dx + v * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
            distance = distance.min((u - t * dx).powi(2) + (v - t * dy).powi(2));
            if (ay > y) != (by > y) && u < dx * v / dy {
                inside = !inside
            }
        }
        if inside {
            -distance.sqrt()
        } else {
            distance.sqrt()
        }
    }
    fn draw(&self, pixels: &mut [u32], stride: usize, area: Area, (x, y): Point, scale: f32) {
        let circle = self.path.is_empty();
        let stroke = (scale * if circle { 0.7 } else { 0.825 }).max(0.6);
        let pad = stroke + 1.;
        let start = if circle { -11. * scale - pad } else { -pad };
        let end = if circle {
            11. * scale + pad
        } else {
            28. * scale + pad
        };
        let left = area.x.max((x + start).floor() as usize);
        let top = area.y.max((y + start).floor() as usize);
        let right = (area.x + area.w).min((x + end).ceil() as usize);
        let bottom = (area.y + area.h).min((y + end).ceil() as usize);
        for row in top..bottom {
            for col in left..right {
                let dist = self.distance(
                    (col as f32 + 0.5 - x) / scale,
                    (row as f32 + 0.5 - y) / scale,
                ) * scale;
                if dist >= stroke + 0.5 {
                    continue;
                }
                let p = &mut pixels[row * stride + col];
                let edge = scene::mix(*p, self.outline, 0.5 + stroke - dist);
                *p = scene::mix(edge, self.fill, 0.5 - stroke - dist);
            }
        }
    }
}
pub struct Pointer {
    pub position: Point,
    pub pressed: bool,
}
impl Clip {
    pub fn draw_cursor(&self, pixels: &mut [u32], pointer: Option<Pointer>) {
        let Some(pointer) = pointer else { return };
        let src = self.source();
        let dest = self.destination();
        let sx = dest.w as f32 / src.w as f32;
        let sy = dest.h as f32 / src.h as f32;
        let (a, b) = pointer.position;
        let point = (
            dest.x as f32 + (a - src.x as f32) * sx,
            dest.y as f32 + (b - src.y as f32) * sy,
        );
        let size = (0.7 + self.scene.size as f32 / 45.) * self.preset.dims().1 as f32 / 1080.
            * sx.min(sy)
            * if pointer.pressed { 0.78 } else { 1. };
        Style::new(self.scene.cursor).draw(pixels, self.output().0, dest, point, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_has_smooth_edges_and_distinct_fills() {
        for k in 0..8 {
            let style = Style::new(k);
            let mut pixels = vec![0x3d4441; 64 * 64];
            let area = Area {
                x: 0,
                y: 0,
                w: 64,
                h: 64,
            };
            style.draw(&mut pixels, 64, area, (17.25, 18.5), 1.25);
            assert!(pixels.contains(&style.fill));
            assert!(pixels.contains(&style.outline));
            assert!(pixels
                .iter()
                .any(|p| ![style.fill, style.outline, 0x3d4441].contains(p)));
            if k % 4 == 2 {
                assert_eq!(pixels[18 * 64 + 17], style.fill);
            } else {
                assert_ne!(pixels[18 * 64 + 17], 0x3d4441);
            }
        }
    }
}
