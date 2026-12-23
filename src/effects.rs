use super::*;
use std::collections::BTreeMap;

pub const X: usize = 0;
pub const Y: usize = 1;
pub const SCALE: usize = 2;
pub const OPACITY: usize = 3;
pub const LEVEL: usize = 8;
pub const PAN: usize = 9;
pub const NAMES: [&str; 10] = [
    "Position X",
    "Position Y",
    "Scale",
    "Opacity",
    "Crop left",
    "Crop top",
    "Crop right",
    "Crop bottom",
    "Clip volume",
    "Balance",
];
pub fn bounds(i: usize) -> (i32, i32) {
    match i {
        X | Y | PAN => (-100, 100),
        SCALE => (1, 300),
        4..=7 => (0, 99),
        _ => (0, 100),
    }
}
#[derive(Clone, PartialEq)]
pub struct Effects {
    base: [i32; 10],
    pub keys: BTreeMap<(usize, usize), i32>,
}
const NEUTRAL: [i32; 10] = [0, 0, 100, 100, 0, 0, 0, 0, 100, 0];
impl Default for Effects {
    fn default() -> Self {
        Self {
            base: NEUTRAL,
            keys: Default::default(),
        }
    }
}
impl Effects {
    pub fn overlay() -> Self {
        let mut v = Self::default();
        v.base[SCALE] = 40;
        v
    }
    pub fn value(&self, i: usize, t: usize) -> f64 {
        if self.keys.is_empty() {
            return self.base[i] as f64;
        }
        let left = self.keys.range((i, 0)..=(i, t)).next_back();
        let right = self.keys.range((i, t)..=(i, usize::MAX)).next();
        match (left, right) {
            (Some((&(_, a), &x)), Some((&(_, b), &y))) if a < b => {
                x as f64 + (y - x) as f64 * (t - a) as f64 / (b - a) as f64
            }
            (Some((_, &v)), _) | (_, Some((_, &v))) => v as f64,
            _ => self.base[i] as f64,
        }
    }
    pub fn animated(&self, i: usize) -> bool {
        self.keys.range((i, 0)..=(i, usize::MAX)).next().is_some()
    }
    pub fn set(&mut self, i: usize, t: usize, v: i32) {
        let (min, max) = bounds(i);
        let v = v.clamp(min, max);
        if self.animated(i) {
            self.keys.insert((i, t), v);
        } else {
            self.base[i] = v;
        }
    }
    pub fn toggle(&mut self, i: usize, t: usize) {
        if let Some(v) = self.keys.remove(&(i, t)) {
            if !self.animated(i) {
                self.base[i] = v;
            }
        } else {
            self.keys.insert((i, t), self.value(i, t).round() as i32);
        }
    }
}
impl Piece {
    pub fn local(&self, t: usize) -> usize {
        self.offset + t.clamp(self.start, self.end - 1) - self.start
    }
    pub fn effect(&self, i: usize, t: usize) -> i32 {
        self.fx.value(i, self.local(t)).round() as i32
    }
    pub fn set_effect(&mut self, i: usize, t: usize, v: i32) {
        self.fx.set(i, self.local(t), v);
    }
    pub fn property(&self, selected: usize) -> usize {
        if self.sound.is_some() {
            selected.clamp(LEVEL, PAN)
        } else if selected >= LEVEL {
            X
        } else {
            selected
        }
    }
    pub fn key_times(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        self.fx
            .keys
            .range((i, self.offset)..(i, self.offset + self.end - self.start))
            .map(|(&(_, t), _)| self.start + t - self.offset)
    }
    pub fn key_x(&self, t: usize, step: usize) -> i32 {
        let span = (self.end - self.start).saturating_sub(step).max(1);
        100 + (252 * t.saturating_sub(self.start).min(span) / span) as i32
    }
}
impl App {
    pub fn inspector_limit(&self) -> i32 {
        if matches!(self.tab, 10 | 11)
            && self.selected_piece().is_some_and(|p| p.panel() == self.tab)
        {
            let extent = match self.letters.menu {
                type_layer::Menu::Fonts => 676,
                type_layer::Menu::Color => 593,
                type_layer::Menu::Weight => 618,
                type_layer::Menu::Closed => {
                    (if self.letters.advanced { 820 } else { 650 })
                        + if self.tab == 11 { 40 } else { 0 }
                }
            };
            return (extent - self.prefs.studio.layout.y).max(0);
        }
        if self.tab == 8
            && (!self.selection.advanced || self.selected_piece().is_none_or(|p| p.sound.is_some()))
        {
            0
        } else {
            self.prefs.studio.layout.scroll_limit(self.tab)
        }
    }
    pub fn effects_action(&mut self, id: usize, x: i32) {
        if !matches!(self.tab, 10 | 11) || !matches!(id,7030..=7033|7040..=7043) {
            self.tab = 8;
        }
        let Some(key) = self.selection.active else {
            return;
        };
        let Some(p) = self.selected_piece() else {
            return;
        };
        let i = p.property(if matches!(id, 7000..=7049 | 7060..=7069) {
            (id - 7000) % 10
        } else {
            self.selection.property
        });
        let at = self.at.clamp(p.start, p.end - 1);
        let step = if p.sound.is_some() {
            1
        } else {
            self.clip.preset.step()
        };
        let v = p.effect(i, at);
        let t = p.local(at);
        let locked = self.locked_piece();
        let keys = p.key_times(i).collect::<Vec<_>>();
        let (start, end) = (p.start, p.end);
        let last = start + (end - start - 1) / step * step;
        self.selection.property = i;
        if matches!(id,7030..=7039|7050..=7052) {
            self.selection.key_focus = true;
        }
        if id == 7050 || id == 7051 {
            let time = if id == 7050 {
                keys.into_iter().rev().find(|&k| k < at)
            } else {
                keys.into_iter().find(|&k| k > at)
            };
            if let Some(k) = time {
                self.at = k;
            }
            return;
        }
        if id == 7052 {
            let seek = start
                + (((x - 100).clamp(0, 252) as usize * ((last - start) / step) + 126) / 252) * step;
            if self.selection.key_drag.is_none() {
                let p = self.selected_piece().unwrap();
                let near = keys
                    .into_iter()
                    .min_by_key(|&k| p.key_x(k, step).abs_diff(x))
                    .filter(|&k| p.key_x(k, step).abs_diff(x) <= 6);
                self.at = near.unwrap_or(seek);
                self.selection.key_drag = Some((x, near));
                return;
            }
            let (down, origin) = self.selection.key_drag.unwrap();
            if let Some(from) = origin {
                if locked {
                    return;
                }
                let delta =
                    ((x - down) as f64 * ((last - start) / step) as f64 / 252.).round() as isize;
                let dest = from
                    .saturating_add_signed(delta * step as isize)
                    .clamp(start, last);
                let current = self.at;
                let p = &mut self.clip().audio.lanes.lane_mut(key.0)[key.1];
                let dst = (i, p.local(dest));
                let src = (i, p.local(current));
                if !p.fx.keys.contains_key(&dst) {
                    if let Some(value) = p.fx.keys.remove(&src) {
                        p.fx.keys.insert(dst, value);
                        self.at = dest;
                    }
                }
            } else {
                self.at = seek;
            }
            return;
        }
        self.at = at;
        if (7000..7010).contains(&id) {
            return;
        }
        if locked {
            self.status = "Unlock this track to edit effects.".into();
            return;
        }
        let p = &mut self.clip().audio.lanes.lane_mut(key.0)[key.1];
        let (min, max) = bounds(i);
        match id {
            7010..=7019 => p.fx.set(i, t, v - 1),
            7020..=7029 => p.fx.set(i, t, v + 1),
            7030..=7039 => p.fx.toggle(i, t),
            7040..=7049 => p.fx.set(
                i,
                t,
                min + ((x - 98).clamp(0, 256) * (max - min) + 128) / 256,
            ),
            7060..=7069 => {
                p.fx.keys.retain(|&(property, _), _| property != i);
                p.fx.base[i] = NEUTRAL[i];
                self.status = format!("{} reset. Undo restores its keyframes.", NAMES[i]);
            }
            7053 => {
                p.fx = if p.visual.is_some() && key.0 {
                    Effects::overlay()
                } else {
                    Effects::default()
                }
            }
            _ => return,
        }
        self.preview = None;
    }
}
