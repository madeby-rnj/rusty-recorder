pub const ZOOM_BASE:usize=10000;
use super::*;
#[derive(Default, Clone, Copy)]
pub struct Timeline {
    level: u32,
    start: usize,
}
#[derive(Clone, Copy)]
pub struct Track {
    start: usize,
    span: usize,
    count: usize,
}
impl Track {
    pub const LEFT: i32 = 24;
    pub const RIGHT: i32 = 1416;
    const WIDTH: i32 = Self::RIGHT - Self::LEFT;
    pub fn x(self, i: usize) -> i32 {
        (Self::LEFT as i128
            + ((i as i128 - self.start as i128) * Self::WIDTH as i128)
                .div_euclid(self.span as i128))
        .clamp(-1_000_000_000, 1_000_000_000) as i32
    }
    pub fn tick(self, x: i32) -> usize {
        (self.start as i128
            + ((x - Self::LEFT) as i128 * self.span as i128).div_euclid(Self::WIDTH as i128))
        .clamp(0, self.count.saturating_sub(1) as i128) as usize
    }
    pub fn ruler(self) -> usize {
        let unit = self.span.div_ceil(20);
        [6, 15, FPS, 120, 300, 600, 900, 1800, 3600]
            .into_iter()
            .find(|v| *v >= unit)
            .unwrap_or_else(|| unit.div_ceil(3600) * 3600)
    }
    pub fn delta(self, dx: i32) -> isize {
        (dx as f64 * self.span as f64 / Self::WIDTH as f64).round() as isize
    }
    pub fn bar(self) -> Option<Rect> {
        if self.span >= self.count {
            return None;
        }
        let x =
            |i: usize| Self::LEFT + (Self::WIDTH as u128 * i as u128 / self.count as u128) as i32;
        Some(Rect(x(self.start), 652, x(self.start + self.span), 661))
    }
}
impl App {
    pub fn track(&self) -> Track {
        let count = self.clip.frames.len();
        let span = (count.div_ceil(1 << self.timeline.level))
            .max(12)
            .min(count)
            .max(1);
        Track {
            start: self.timeline.start.min(count.saturating_sub(span)),
            span,
            count,
        }
    }
    pub fn adjust_view(&mut self, id: usize, x: i32) {
        let old = self.track();
        if old.count == 0 {
            return;
        }
        match id {
            5300 | 5302 => {
                let at = if (old.start..old.start + old.span).contains(&self.at) {
                    self.at
                } else {
                    old.start + old.span / 2
                };
                let offset = at - old.start;
                if id == 5300 {
                    self.timeline.level = self.timeline.level.saturating_sub(1)
                } else if old.span > 12 {
                    self.timeline.level = (self.timeline.level + 1).min(6)
                }
                let span = self.track().span;
                self.timeline.start = at
                    .saturating_sub((offset * span + old.span / 2) / old.span)
                    .min(old.count - span);
            }
            5301 => self.timeline = Timeline::default(),
            5303 => {
                let (down, origin) = self.scroll_origin;
                let dt =
                    ((x - down) as f64 * old.count as f64 / Track::WIDTH as f64).round() as isize;
                self.timeline.start = origin.saturating_add_signed(dt).min(old.count - old.span);
            }
            _ => {}
        }
    }
    pub fn begin_scroll(&mut self, x: i32) {
        let track = self.track();
        if let Some(bar) = track.bar() {
            let start = if (bar.0..bar.2).contains(&x) {
                track.start
            } else {
                (((x - Track::LEFT).max(0) as usize * track.count / Track::WIDTH as usize)
                    .saturating_sub(track.span / 2))
                .min(track.count - track.span)
            };
            self.scroll_origin = (x, start);
        }
    }
}
