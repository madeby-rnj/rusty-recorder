pub const ZOOM_BASE: usize = 10000;
use super::*;
#[derive(Default, Clone, Copy)]
pub struct Timeline {
    pub percent: i32,
    pub extent: usize,
    pub guide: Option<(usize, Instant)>,
    start: usize,
}
#[derive(Clone, Copy)]
pub struct Track {
    start: usize,
    span: usize,
    pub count: usize,
}
impl Track {
    pub const LEFT: i32 = 132;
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
        Some(Rect(x(self.start), 805, x(self.start + self.span), 812))
    }
}
impl App {
    pub fn scroll_timeline(&mut self, steps: i32, horizontal: bool, zoom: bool) {
        let t = self.track();
        if zoom {
            self.adjust_view(5304, studio::VIEW_LEFT + self.timeline.percent + steps * 5);
        } else if horizontal {
            self.timeline.start = t
                .start
                .saturating_add_signed(t.delta(-steps * 110))
                .min(t.count.saturating_sub(t.span));
        } else {
            let n = self.clip.audio.lanes.music.last().map_or(0, |p| p.row + 1);
            self.selection.first = self
                .selection
                .first
                .saturating_add_signed(-steps as isize)
                .min(n.saturating_sub(self.tracks_layout().visible));
        }
    }
    pub fn track(&self) -> Track {
        if matches!(self.drag, 5600..=5605) {
            if let Some((_, _, view, _)) = &self.selection.origin {
                return *view;
            }
        }
        let count = self.clip.duration().max(self.timeline.extent);
        let span = ((count as f64
            / (count as f64 / 12.)
                .max(1.)
                .powf(self.timeline.percent as f64 / 100.))
        .round() as usize)
            .max(12)
            .min(count)
            .max(1);
        Track {
            start: self.timeline.start.min(count.saturating_sub(span)),
            span,
            count,
        }
    }
    pub fn reveal_playhead(&mut self) {
        let t = self.track();
        if self.at < t.start || self.at >= t.start + t.span {
            self.timeline.start = self
                .at
                .saturating_sub(t.span / 4)
                .min(t.count.saturating_sub(t.span));
        } else {
            self.timeline.start = t.start;
        }
    }
    pub fn zoom_anchor(&self) -> (usize, usize, usize) {
        let t = self.track();
        let a = if (t.start..t.start + t.span).contains(&self.at) {
            self.at
        } else {
            t.start + t.span / 2
        };
        (a, a - t.start, t.span)
    }
    pub fn adjust_view(&mut self, id: usize, x: i32) {
        let old = self.track();
        if old.count == 0 {
            return;
        }
        match id {
            5304 => {
                let (at, offset, span_before) =
                    self.view_anchor.unwrap_or_else(|| self.zoom_anchor());
                self.timeline.percent = (x - studio::VIEW_LEFT).clamp(0, 100);
                let span = self.track().span;
                self.timeline.start = at
                    .saturating_sub((offset * span + span_before / 2) / span_before)
                    .min(old.count - span);
            }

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

#[derive(Clone, Copy, PartialEq)]
pub enum Moving {
    Zoom(usize),
    Piece(bool, usize),
    Playhead,
}
impl Track {
    const fn close(self, distance: f64, scale: f64) -> bool {
        distance.abs() * Self::WIDTH as f64 * scale <= 8. * self.span as f64
    }
    fn snap(
        self,
        raw: f64,
        range: (usize, usize),
        unit: usize,
        len: usize,
        scale: f64,
        targets: impl Iterator<Item = usize>,
    ) -> Option<(usize, usize)> {
        let mut best = None;
        for tick in targets {
            if tick < self.start || tick > self.start + self.span {
                continue;
            }
            for offset in [0, len] {
                let Some(aim) = tick.checked_sub(offset) else {
                    continue;
                };
                let value = aim.saturating_add(unit / 2) / unit * unit;
                if value < range.0 || value > range.1 {
                    continue;
                }
                let error = (aim as f64 - raw).abs();
                if !self.close(error, scale)
                    || !self.close(value as f64 - raw, scale)
                    || !self.close(aim.abs_diff(value) as f64, scale)
                {
                    continue;
                }
                let rank = (error, tick, value);
                if best.is_none_or(|prev| rank < prev) {
                    best = Some(rank);
                }
            }
        }
        best.map(|(_, tick, value)| (value, tick))
    }
}
impl App {
    pub fn magnet(
        &mut self,
        subject: Moving,
        raw: f64,
        free: usize,
        bounds: (usize, usize),
        unit: usize,
        len: usize,
    ) -> usize {
        self.timeline.guide = None;
        if !self.prefs.studio.magnet {
            return free;
        }
        let lanes = &self.clip.audio.lanes;
        let skip = if let Moving::Piece(e, k) = subject {
            lanes.group((e, k))
        } else {
            vec![]
        };
        let skip = &skip;
        let edges = lanes
            .markers
            .iter()
            .copied()
            .chain(
                self.clip
                    .zooms
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| subject != Moving::Zoom(*k))
                    .flat_map(|(_, z)| [z.start, z.end()]),
            )
            .chain([true, false].into_iter().flat_map(|extra| {
                lanes
                    .lane(extra)
                    .iter()
                    .enumerate()
                    .filter(move |(k, _)| !skip.contains(&(extra, *k)))
                    .flat_map(|(_, p)| [p.start, p.end])
            }));
        let scale = self.canvas.as_ref().map_or(1., |d| d.sx as f64);
        if let Some((value, tick)) = self.track().snap(raw, bounds, unit, len, scale, edges) {
            self.timeline.guide = Some((tick, Instant::now()));
            value
        } else {
            free
        }
    }
    pub fn seek_pointer(&mut self, x: i32, cut: bool) -> usize {
        let t = self.track();
        let unit = self.clip.preset.step();
        let raw = t.start as f64 + (x - Track::LEFT) as f64 * t.span as f64 / Track::WIDTH as f64;
        let end = self.clip.duration().saturating_sub(1);
        let free = self.clip.sample_at(t.tick(x).min(end));
        let mut bounds = (0, end);
        let mut subject = Moving::Playhead;
        if cut {
            let Some((extra, k)) = self.selection.active else {
                return free;
            };
            let Some(p) = self.selected_piece() else {
                return free;
            };
            bounds = (p.start + 1, p.end.saturating_sub(1));
            subject = Moving::Piece(extra, k);
        }
        self.magnet(subject, raw, free, bounds, unit, 0)
    }
}
impl Track {
    pub fn displaced(self, original: usize, dx: i32) -> f64 {
        original as f64 + dx as f64 * self.span as f64 / Self::WIDTH as f64
    }
}
#[cfg(test)]
#[test]
fn snap_geometry() {
    let t = Track {
        start: 100,
        span: 1284,
        count: 3000,
    };
    let test = |raw, unit, len, scale| {
        t.snap(
            raw,
            (130, 500),
            unit,
            len,
            scale,
            [99, 129, 501, 210, 200].into_iter(),
        )
    };
    assert_eq!(test(205., 1, 0, 1.), Some((200, 200)));
    assert_eq!(test(205., 1, 0, 2.), None);
    assert_eq!(test(158., 1, 50, 1.), Some((160, 210)));
    assert_eq!(test(129., 1, 0, 1.), None);
    assert_eq!(test(500., 1, 0, 1.), None);
    assert_eq!(
        t.snap(201., (0, 500), 2, 0, 1., [201].into_iter()),
        Some((202, 201))
    );
    let z = Track { span: 128, ..t };
    assert_eq!(z.snap(201., (0, 500), 1, 0, 1., [200].into_iter()), None);
}

#[cfg(test)]
const _: () = {
    let normal = Track {
        start: 0,
        span: 1284,
        count: 3000,
    };
    assert!(normal.close(8., 1.));
    assert!(!normal.close(8.1, 1.));
    assert!(normal.close(-4., 2.));
    assert!(!normal.close(5., 2.));
    let zoom = Track {
        start: 100,
        span: 642,
        count: 3000,
    };
    assert!(zoom.close(4., 1.));
    assert!(!zoom.close(4.1, 1.));
};
