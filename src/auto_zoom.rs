use super::*;
pub type Settings = std::collections::BTreeMap<usize, (f32, bool)>;
#[derive(Clone, Copy, PartialEq)]
pub struct Anchor {
    pub index: usize,
    pub tick: usize,
    pub joins_next: bool,
}
impl Zoom {
    pub fn ramp(&self) -> usize {
        if self.cinematic {
            48
        } else {
            12
        }
    }
    pub fn ease(&self, t: f32) -> f32 {
        let t = t.clamp(0., 1.);
        if self.cinematic {
            t * t * t * (10. + t * (6. * t - 15.))
        } else {
            t * t * (3. - 2. * t)
        }
    }
}
impl Clip {
    pub fn build_clicks(&mut self, enabled: bool, slow: bool) {
        self.automatic.clear();
        let end = self.frames.len();
        if end == 0 {
            self.clicks.clear();
            return;
        }
        let step = self.preset.step();
        let (w, h) = self.preset.dims();
        self.clicks
            .retain(|(_, (x, y))| (0.0..w as f32).contains(x) && (0.0..h as f32).contains(y));
        for (t, _) in &mut self.clicks {
            *t = (*t).min(end - 1) / step * step;
        }
        self.clicks.sort_by_key(|v| v.0);
        if enabled {
            for (index, &(tick, _)) in self.clicks.iter().enumerate() {
                if self.clicks.get(index + 1).is_none_or(|v| v.0 != tick) {
                    self.automatic.insert(index, (1.8, slow));
                }
            }
        }
        self.map_clicks();
    }
    pub fn map_clicks(&mut self) {
        self.zooms.retain(|z| z.anchor.is_none());
        if self.automatic.is_empty() {
            return;
        }
        let mut spans: Vec<(usize, usize, usize)> = Vec::new();
        for piece in &self.audio.lanes.video {
            if piece.visual.is_some() {
                continue;
            }
            if let Some((start, end, offset)) = spans.last_mut() {
                if *end == piece.start && *offset + (*end - *start) == piece.offset {
                    *end = piece.end;
                    continue;
                }
            }
            spans.push((piece.start, piece.end, piece.offset));
        }
        let mut generated: Vec<Zoom> = Vec::new();
        for (start, end, offset) in spans {
            let from = self.clicks.partition_point(|v| v.0 < offset);
            let until = self.clicks.partition_point(|v| v.0 < offset + end - start);
            let mut previous: Option<usize> = None;
            for (&index, &(factor, cinematic)) in self.automatic.range(from..until) {
                let (time, point) = self.clicks[index];
                let tick = start + (time - offset);
                let n = self.zooms.partition_point(|z| z.start <= tick);
                let lo = if n == 0 {
                    start
                } else {
                    self.zooms[n - 1].end().max(start)
                };
                let hi = self.zooms.get(n).map_or(end, |z| z.start.min(end));
                if tick < lo || tick >= hi {
                    continue;
                }
                let mut z = Zoom {
                    start: tick,
                    len: 1,
                    click: Some(point),
                    manual: None,
                    factor,
                    cinematic,
                    anchor: Some(Anchor {
                        index,
                        tick,
                        joins_next: false,
                    }),
                };
                z.start = tick.saturating_sub(z.ramp()).max(lo);
                if let Some(j) = previous {
                    let prev = &mut generated[j];
                    if prev.end() > z.start && prev.start >= lo {
                        prev.len = tick - prev.start;
                        prev.anchor.as_mut().unwrap().joins_next = true;
                        z.start = tick;
                    }
                }
                z.len = (tick + 120 - z.ramp()).min(hi) - z.start;
                previous = Some(generated.len());
                generated.push(z);
            }
        }
        self.zooms.extend(generated);
        self.zooms.sort_by_key(|z| z.start);
    }
    pub fn zoom_index(&self, t: usize) -> Option<usize> {
        if self.audio.lanes.zoom_hidden {
            return None;
        }
        let i = self
            .zooms
            .partition_point(|z| z.start <= t)
            .checked_sub(1)?;
        (self.zooms[i].end() > t).then_some(i)
    }
    pub fn click_camera(&self, t: usize) -> Option<(f32, f32, f32)> {
        let i = self.zoom_index(t)?;
        let z = &self.zooms[i];
        if z.manual.is_some() {
            return None;
        }
        let mut focus = z.click?;
        let mut factor = z.factor;
        let scale = if let Some(event) = z.anchor.filter(|a| a.tick >= z.start && a.tick < z.end())
        {
            let next = self.zooms.get(i + 1).filter(|q| {
                event.joins_next && q.start == z.end() && q.manual.is_none() && q.anchor.is_some()
            });
            let blend = if t < event.tick {
                z.ease((t - z.start) as f32 / (event.tick - z.start) as f32)
            } else if let Some(next) = next {
                let span = (z.end() - event.tick).min(next.ramp());
                let u = next.ease(t.saturating_sub(z.end() - span) as f32 / span as f32);
                let target = next.click?;
                focus = (
                    focus.0 + (target.0 - focus.0) * u,
                    focus.1 + (target.1 - focus.1) * u,
                );
                factor += (next.factor - factor) * u;
                1.
            } else {
                let last = z.end().saturating_sub(self.preset.step()).max(event.tick);
                let span = (last - event.tick).min(z.ramp());
                if span == 0 {
                    1.
                } else {
                    z.ease(last.saturating_sub(t) as f32 / span as f32)
                }
            };
            1. + (factor - 1.) * blend
        } else if z.len <= self.preset.step() {
            factor
        } else {
            z.camera(t, self.center()).2
        };
        let area = self.source();
        let (w, h) = self.preset.dims();
        let (u, v) = self.visible_center(t);
        let axis = |a: usize, n: usize, total: usize, shift: f32, center: f32, aim: f32| {
            let size = n as f32;
            let base = (a as f32 - shift * size).clamp(0., (total - n) as f32);
            let travel = size * (1. - 1. / factor);
            let final_delta = (center - base - size * aim / factor).clamp(0., travel);
            let delta = if travel > 0. {
                final_delta * size * (1. - 1. / scale) / travel
            } else {
                0.
            };
            base + delta - a as f32 / scale
        };
        Some((
            axis(area.x, area.w, w, self.framing.position.0, focus.0, u),
            axis(area.y, area.h, h, self.framing.position.1, focus.1, v),
            scale,
        ))
    }
}
impl App {
    pub fn reconcile_clicks(&mut self, old: &Edit) {
        let timing = |p: &Piece| (p.start, p.end, p.offset, p.visual.is_some());
        let changed = !self.clip.audio.lanes.video.iter().map(timing).eq(old
            .lanes
            .video
            .iter()
            .map(timing));
        if !changed && old.zooms == self.clip.zooms {
            return;
        }
        let selected = self
            .clip
            .zooms
            .get(self.selected)
            .map(|z| (z.anchor.map(|a| a.index), z.start));
        let clip = self.clip();
        let same_count = old.zooms.len() == clip.zooms.len();
        for (i, z) in clip.zooms.iter_mut().enumerate() {
            let Some(a) = z.anchor else { continue };
            if z.manual.is_some()
                || same_count
                    && old.zooms[i].anchor == z.anchor
                    && (z.start, z.len) != (old.zooms[i].start, old.zooms[i].len)
            {
                clip.automatic.remove(&a.index);
                z.anchor = None;
            } else {
                clip.automatic.insert(a.index, (z.factor, z.cinematic));
            }
        }
        clip.map_clicks();
        self.selected = selected
            .and_then(|(key, t)| {
                self.clip.zooms.iter().position(|z| match key {
                    Some(k) => z.anchor.is_some_and(|a| a.index == k),
                    None => z.start == t,
                })
            })
            .unwrap_or(self.selected)
            .min(self.clip.zooms.len().saturating_sub(1));
        self.preview = None;
    }
}
