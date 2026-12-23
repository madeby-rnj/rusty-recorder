use super::*;

#[derive(Clone, Copy, PartialEq)]
pub struct Join {
    pub mix: bool,
    pub before: usize,
    pub after: usize,
}
impl Join {
    pub fn name(self) -> &'static str {
        if self.mix {
            "Cross Dissolve"
        } else {
            "Fade"
        }
    }
    pub fn seconds(self) -> f64 {
        (self.before + self.after) as f64 / FPS as f64
    }
}
#[derive(Default)]
pub struct Selection {
    pub selected: Option<usize>,
    pub target: Option<(usize, Join)>,
    pub seconds: Option<String>,
    edge: Option<(i32, Join)>,
}

impl Selection {
    pub fn end_drag(&mut self) {
        self.edge = None;
        self.target = None;
    }
}
impl Clip {
    fn limits(&self, k: usize, mix: bool) -> Option<(usize, usize)> {
        let lanes = &self.audio.lanes;
        let a = lanes.video.get(k)?;
        let b = lanes.video.get(k + 1)?;
        let step = self.preset.step();
        let used_left = k
            .checked_sub(1)
            .and_then(|i| lanes.joins.get(&i))
            .map_or(0, |j| j.after);
        let used_right = lanes.joins.get(&(k + 1)).map_or(0, |j| j.before);
        let mut left = (a.end - a.start).saturating_sub(used_left);
        let mut right = (b.end - b.start).saturating_sub(used_right);
        if mix {
            if a.end != b.start {
                return None;
            }
            left = left.min(b.offset);
            right = right.min(
                a.source_length(self.frames.len())?
                    .saturating_sub(a.offset + (a.end - a.start)),
            );
        }
        let (l, r) = (left / step * step, right / step * step);
        let valid = if mix {
            l + r >= 3 * step
        } else {
            l.min(r) >= 2 * step
        };
        valid.then_some((l, r))
    }
    pub fn fit_join(&self, k: usize, mix: bool, ticks: usize) -> Option<Join> {
        let (l, r) = self.limits(k, mix)?;
        let s = self.preset.step();
        let total = ((ticks + s / 2) / s * s).clamp(if mix { 3 * s } else { 4 * s }, l + r);
        let before = (total / (2 * s) * s).clamp(total.saturating_sub(r), l);
        Some(Join {
            mix,
            before,
            after: total - before,
        })
    }
    fn limited(&self, k: usize, mut j: Join) -> Option<Join> {
        let (l, r) = self.limits(k, j.mix)?;
        let s = self.preset.step();
        j.before = j.before.min(l) / s * s;
        j.after = j.after.min(r) / s * s;
        if j.mix {
            if j.before + j.after < 3 * s {
                return self.fit_join(k, true, 3 * s);
            }
        } else {
            j.before = j.before.max(2 * s);
            j.after = j.after.max(2 * s);
        }
        Some(j)
    }
    pub fn transition_frame(&self, t: usize) -> std::io::Result<Vec<u32>> {
        let lanes = &self.audio.lanes;
        let k = lanes.video.partition_point(|p| p.end <= t);
        let current = lanes.video.get(k).filter(|p| p.contains(t));
        let Some(p) = current else {
            return self.video_frame(t, None, t);
        };
        let step = self.preset.step();
        for index in [k.checked_sub(1), Some(k)].into_iter().flatten() {
            let Some(&j) = lanes.joins.get(&index) else {
                continue;
            };
            let Some(j) = self.limited(index, j) else {
                continue;
            };
            let a = &lanes.video[index];
            let b = &lanes.video[index + 1];
            let start = a.end - j.before;
            let end = b.start + j.after;
            if t < start || t >= end {
                continue;
            }
            if j.mix {
                let weight = (t - start) as f32 / (end - start - step) as f32;
                let mut first = self.video_frame(t, Some(a), a.offset + (t - a.start))?;
                let second = self.video_frame(t, Some(b), (b.offset - j.before) + (t - start))?;
                for (x, y) in first.iter_mut().zip(second) {
                    *x = scene::mix(*x, y, weight);
                }
                return Ok(first);
            }
            let weight = if t < a.end {
                (t - start) as f32 / (j.before - step) as f32
            } else {
                1. - (t - b.start) as f32 / (j.after - step) as f32
            };
            let mut pixels = self.video_frame(t, Some(p), p.local(t))?;
            for x in &mut pixels {
                *x = scene::mix(*x, 0, weight);
            }
            return Ok(pixels);
        }
        self.video_frame(t, Some(p), p.local(t))
    }
}

impl App {
    pub fn reconcile_joins(&mut self) {
        if self.clip.audio.lanes.joins.is_empty() {
            return;
        }
        let joins = self.clip.audio.lanes.joins.clone();
        for (k, j) in joins {
            match self.clip.limited(k, j) {
                Some(v) if v == j => {}
                Some(v) => {
                    self.clip().audio.lanes.joins.insert(k, v);
                }
                None => {
                    self.clip().audio.lanes.joins.remove(&k);
                }
            }
        }
    }
    pub fn selected_join(&self) -> Option<(usize, Join)> {
        let k = self.selection.transition.selected?;
        Some((k, *self.clip.audio.lanes.joins.get(&k)?))
    }
    fn select_join(&mut self, k: usize) {
        self.selection.active = None;
        self.tab = 9;
        self.selection.transition.selected = Some(k);
        self.selection.transition.seconds = None;
    }
    fn set_join(&mut self, k: usize, j: Join) {
        self.clip().audio.lanes.joins.insert(k, j);
        self.select_join(k);
        self.preview = None;
        self.status = format!(
            "{}  •  {:.2} s   /   Video only. Audio timing unchanged.",
            j.name(),
            j.seconds()
        );
    }
    pub fn drop_join(&mut self) {
        if self.clip.audio.lanes.video_lock {
            return;
        }
        if let Some((k, j)) = self.selection.transition.target.take() {
            self.set_join(k, j);
            self.at = self
                .clip
                .sample_at(self.clip.audio.lanes.video[k].end - j.before);
            self.reveal_playhead();
        } else {
            self.status = if self.drag == 7102 {
                "Mix needs touching clips and unused footage. Trim an end, then close the gap."
            } else {
                "Drop Fade between two V1 clips. Leave at least two frames on each side."
            }
            .into();
        }
    }
    pub fn join_action(&mut self, id: usize, x: i32, y: i32) {
        if id == 7100 {
            self.tab = 9;
            self.selection.active = None;
            self.inspector_scroll = 0;
            return;
        }
        if (7103..=7105).contains(&id) && self.selection.transition.edge.is_none() {
            let track = self.track();
            let lanes = &self.clip.audio.lanes;
            let found = lanes.joins.iter().rev().find(|&(&k, &j)| {
                let (l, r) = self.join_pixels(track, k, j);
                x >= l && x < r
            });
            let Some((&k, &j)) = found else {
                return;
            };
            self.select_join(k);
            self.selection.transition.edge = Some((x, j));
        }
        if self.clip.audio.lanes.video_lock {
            self.status = "Unlock V1 to edit transitions.".into();
            return;
        }
        match id {
            7101 | 7102 => {
                let layout = self.tracks_layout();
                let track = self.track();
                let mix = id == 7102;
                self.selection.transition.target = None;
                if !(layout.video..layout.audio).contains(&y)
                    || !(Track::LEFT..Track::RIGHT).contains(&x)
                {
                    return;
                }
                self.selection.transition.target = self
                    .clip
                    .audio
                    .lanes
                    .video
                    .windows(2)
                    .enumerate()
                    .filter_map(|(k, p)| {
                        let distance = (track.x(p[0].end) - x).max(x - track.x(p[1].start)).max(0);
                        if distance > 18 {
                            return None;
                        }
                        Some((distance, k, self.clip.fit_join(k, mix, FPS / 2)?))
                    })
                    .min_by_key(|v| v.0)
                    .map(|(_, k, j)| (k, j));
            }
            7104 | 7105 => {
                let Some((down, mut j)) = self.selection.transition.edge else {
                    return;
                };
                let Some((k, _)) = self.selected_join() else {
                    return;
                };
                let s = self.clip.preset.step();
                let delta = self.track().delta(x - down);
                let (v, d) = if id == 7104 {
                    (&mut j.before, -delta)
                } else {
                    (&mut j.after, delta)
                };
                *v = ((*v).saturating_add_signed(d) + s / 2) / s * s;
                if let Some(v) = self.clip.limited(k, j) {
                    self.set_join(k, v);
                }
            }
            7106 if self.selected_join().is_some() => {
                self.selection.transition.seconds = Some(String::new())
            }
            7107 => {
                if let Some((k, _)) = self.selected_join() {
                    self.clip().audio.lanes.joins.remove(&k);
                    self.selection.transition = Default::default();
                    self.preview = None;
                    self.status = "Removed transition. Clips unchanged.".into();
                }
            }
            _ => {}
        }
    }
    pub fn join_key(&mut self, key: usize) {
        let Some(text) = self.selection.transition.seconds.as_mut() else {
            return;
        };
        match key {
            27 => self.selection.transition.seconds = None,
            8 => {
                text.pop();
            }
            48..=57 | 96..=105 if text.len() < 8 => {
                text.push((48 + if key >= 96 { key - 96 } else { key - 48 }) as u8 as char)
            }
            110 | 188 | 190 if !text.contains('.') => text.push('.'),
            13 => {
                let Ok(n) = text.parse::<f64>() else {
                    self.status = "Enter a duration in seconds.".into();
                    return;
                };
                if n <= 0. {
                    self.status = "Enter a positive duration.".into();
                    return;
                }
                self.selection.transition.seconds = None;
                if self.clip.audio.lanes.video_lock {
                    return;
                }
                if let Some((k, j)) = self.selected_join() {
                    if let Some(v) = self
                        .clip
                        .fit_join(k, j.mix, (n * FPS as f64).round() as usize)
                    {
                        let old = Edit::capture(&self.clip);
                        self.set_join(k, v);
                        self.commit_edit(old);
                    }
                }
            }
            _ => {}
        }
    }
    pub fn join_pixels(&self, track: Track, k: usize, j: Join) -> (i32, i32) {
        let video = &self.clip.audio.lanes.video;
        let left = track.x(video[k].end.saturating_sub(j.before));
        let right = track.x(video[k + 1].start + j.after);
        let mid = (left + right) / 2;
        (left.min(mid - 12), right.max(mid + 12))
    }
}
