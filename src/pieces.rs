use super::*;
use std::fs::File;
#[derive(Debug)]
pub struct Sound {
    pub file: Arc<File>,
    pub name: String,
    pub peaks: Vec<u16>,
}
impl PartialEq for Sound {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
#[derive(Clone, PartialEq)]
pub struct Piece {
    pub row: usize,
    pub start: usize,
    pub end: usize,
    pub offset: usize,
    pub sound: Option<Arc<Sound>>,
    pub visual: Option<Arc<visual::Layer>>,
    pub camera: Option<camera::Style>,
    pub fx: effects::Effects,
    pub muted: bool,
    pub channel: Option<usize>,
    pub family: usize,
    pub linked: bool,
}
impl Piece {
    pub fn new(start: usize, end: usize, sound: Option<Arc<Sound>>) -> Self {
        Self {
            row: 0,
            start,
            end,
            offset: 0,
            sound,
            visual: None,
            camera: None,
            fx: Default::default(),
            muted: false,
            channel: None,
            family: 0,
            linked: false,
        }
    }
    fn same_source_range(&self, other: &Self) -> bool {
        self.family != 0
            && self.family == other.family
            && self.offset == other.offset
            && self.end - self.start == other.end - other.start
    }
    pub fn trim_start(&mut self, value: usize) {
        if self.offset + value < self.start {
            let shift = self.start - self.offset - value;
            self.fx.keys = std::mem::take(&mut self.fx.keys)
                .into_iter()
                .map(|((i, t), v)| ((i, t + shift), v))
                .collect();
            self.offset = 0;
        } else {
            self.offset = self.offset + value - self.start;
        }
        self.start = value;
    }
    pub fn source_length(&self, recorded: usize) -> Option<usize> {
        if let Some(s) = &self.sound {
            return Some(s.peaks.len());
        }
        if let Some(v) = &self.visual {
            return matches!(
                v.pixels,
                visual::Pixels::Video(..) | visual::Pixels::Capture(..)
            )
            .then_some(v.ticks);
        }
        Some(recorded)
    }
    pub fn contains(&self, t: usize) -> bool {
        self.start <= t && t < self.end
    }
}
#[derive(Clone, Copy, PartialEq)]
pub struct RowState {
    pub muted: bool,
    pub locked: bool,
    pub gain: usize,
}
impl Default for RowState {
    fn default() -> Self {
        Self {
            muted: false,
            locked: false,
            gain: 100,
        }
    }
}
#[derive(Clone, PartialEq, Default)]
pub struct Lanes {
    pub video: Vec<Piece>,
    pub joins: std::collections::BTreeMap<usize, transitions::Join>,
    pub music: Vec<Piece>,
    pub video_defined: bool,
    pub hidden: bool,
    pub zoom_hidden: bool,
    pub video_lock: bool,
    pub zoom_lock: bool,
    pub markers: std::collections::BTreeSet<usize>,
    pub rows: std::collections::BTreeMap<usize, RowState>,
}
impl Lanes {
    pub fn order(&self) -> Vec<usize> {
        let mut visuals = Vec::new();
        let mut audio = Vec::new();
        let mut last = None;
        for p in &self.music {
            if last == Some(p.row) {
                continue;
            }
            last = Some(p.row);
            if p.visual.is_some() {
                visuals.push(p.row);
            } else {
                audio.push(p.row);
            }
        }
        visuals.reverse();
        visuals.extend(audio);
        visuals
    }
    pub fn label(&self, row: usize) -> String {
        let visual = self.visual_row(row);
        let n = self
            .music
            .iter()
            .take_while(|p| p.row < row)
            .filter(|p| p.visual.is_some() == visual)
            .map(|p| p.row)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if visual {
            format!("V{}", n + 2)
        } else {
            format!("A{}", n + 1)
        }
    }
    pub fn primary(&self, t: usize) -> Option<&Piece> {
        self.video
            .get(self.video.partition_point(|p| p.end <= t))
            .filter(|p| p.contains(t))
    }
    pub fn source_tick(&self, t: usize) -> usize {
        self.primary(t).map_or(t, |p| p.local(t))
    }
    pub fn group(&self, key: (bool, usize)) -> Vec<(bool, usize)> {
        let Some(p) = self.lane(key.0).get(key.1) else {
            return vec![];
        };
        if !p.linked || p.family == 0 {
            return vec![key];
        }
        let mut group = vec![];
        for extra in [false, true] {
            for (i, v) in self.lane(extra).iter().enumerate() {
                if v.linked && p.same_source_range(v) && v.start == p.start {
                    group.push((extra, i));
                }
            }
        }
        group
    }
    pub fn locked(&self, key: (bool, usize)) -> bool {
        if !key.0 {
            return self.video_lock;
        }
        self.music
            .get(key.1)
            .is_none_or(|p| self.row_state(p.row).locked)
    }
    fn compact_rows(&mut self) {
        let mut map = std::collections::BTreeMap::new();
        let mut states = std::collections::BTreeMap::new();
        for p in &mut self.music {
            let next = map.len();
            let row = *map.entry(p.row).or_insert(next);
            if let Some(v) = self.rows.get(&p.row) {
                states.insert(row, *v);
            }
            p.row = row;
        }
        self.rows = states;
    }
    pub fn visual_row(&self, row: usize) -> bool {
        self.music
            .iter()
            .any(|p| p.row == row && p.visual.is_some())
    }
    pub fn row_state(&self, row: usize) -> RowState {
        self.rows.get(&row).copied().unwrap_or_default()
    }
    pub fn visible(&self, t: usize) -> bool {
        !self.hidden && self.present(t)
    }
    pub fn present(&self, t: usize) -> bool {
        !self.video_defined || self.primary(t).is_some()
    }
    pub fn lane(&self, music: bool) -> &[Piece] {
        if music {
            &self.music
        } else {
            &self.video
        }
    }
    pub fn lane_mut(&mut self, music: bool) -> &mut Vec<Piece> {
        if music {
            &mut self.music
        } else {
            &mut self.video
        }
    }
}
pub enum Imported {
    Extra(Piece),
    Extracted(Piece, Arc<visual::Layer>),
}
#[derive(Default)]
pub struct Selection {
    pub transition: transitions::Selection,
    pub placement: Option<(i32, i32, i32, i32)>,
    pub property: usize,
    pub advanced: bool,
    pub key_focus: bool,
    pub key_drag: Option<(i32, Option<usize>)>,
    pub razor: bool,
    pub context: Option<(i32, i32)>,

    pub first: usize,
    pub active: Option<(bool, usize)>,
    pub origin: Option<(i32, Piece, Track, (bool, usize))>,
    pub menu: bool,
    pub importing: Option<Receiver<Result<Imported, String>>>,
}
impl App {
    pub fn locked_piece(&self) -> bool {
        self.selection
            .active
            .is_some_and(|k| self.clip.audio.lanes.locked(k))
    }
    pub fn selected_piece(&self) -> Option<&Piece> {
        let (music, k) = self.selection.active?;
        self.clip.audio.lanes.lane(music).get(k)
    }
    pub fn track_control(&mut self, id: usize) {
        let id = if id >= 6100 { id - 100 } else { id };
        let first = self.selection.first;
        let lanes = &mut self.clip().audio.lanes;
        match id {
            6000 => lanes.hidden ^= true,
            6001 => lanes.video_lock ^= true,
            6002 => lanes.zoom_hidden ^= true,
            6003 => lanes.zoom_lock ^= true,
            _ => {
                let Some(&row) = lanes.order().get(first + (id - 6004) / 2) else {
                    return;
                };
                let state = lanes.rows.entry(row).or_default();
                if id % 2 == 0 {
                    state.muted ^= true;
                } else {
                    state.locked ^= true;
                }
            }
        }
        self.preview = None;
    }
    pub fn tracks_layout(&self) -> studio::TracksLayout {
        let lanes = &self.clip.audio.lanes;
        let order = lanes.order();
        let mut t = self.prefs.studio.layout.tracks(order.len());
        let start = self
            .selection
            .first
            .min(order.len().saturating_sub(t.visible));
        let overlays = order
            .iter()
            .skip(start)
            .take(t.visible)
            .take_while(|&&row| lanes.visual_row(row))
            .count();
        t.video += 26 * overlays as i32;
        t.audio += 26 * overlays as i32;
        t.above = overlays;
        t
    }
    pub fn begin_piece(&mut self, id: usize, x: i32, y: i32) {
        let track = self.track();
        let music = id >= 5603;
        let side = (id - 5600) % 3;
        let list = self.clip.audio.lanes.lane(music);
        let layout = self.tracks_layout();
        let order = self.clip.audio.lanes.order();
        let row = order.get(self.selection.first + layout.index(y)).copied();
        let Some((k, p)) = list.iter().enumerate().find(|(_, p)| {
            (!music || Some(p.row) == row) && track.x(p.start) <= x && x < track.x(p.end)
        }) else {
            return;
        };
        if self.selection.active != Some((music, k)) {
            self.inspector_scroll = 0;
        }
        self.selection.transition = Default::default();
        self.selection.key_focus = false;
        self.selection.active = Some((music, k));
        if !p.contains(self.at) {
            self.at = self.clip.sample_at(p.start);
            self.preview = None;
        }
        self.selection.origin = Some((x, p.clone(), track, (music, k)));
        self.tab = p.panel();
        if side == 0 && !music {
            self.at = self.clip.sample_at(track.tick(x).clamp(p.start, p.end - 1));
        }
        self.status = if !music {
            "Drag to move. Cross a clip midpoint to reorder. Drag either end to trim."
        } else if p.visual.is_some() {
            "Drag the layer in the preview. Use the timeline edges to trim."
        } else {
            "Audio selected. Drag to move or trim the edges."
        }
        .into();
    }
    pub fn drag_piece(&mut self, id: usize, x: i32) {
        let Some((down, original, t, key)) = self.selection.origin.clone() else {
            return;
        };
        let side = (id - 5600) % 3;
        if !key.0 && side == 0 {
            if let Some(snapshot) = self
                .history
                .dragging
                .as_ref()
                .map(|edit| edit.lanes.clone())
            {
                self.clip().audio.lanes = snapshot;
                self.selection.active = Some(key);
                self.preview = None;
                self.timeline.guide = None;
                let list = &self.clip.audio.lanes.video;
                let mut target = key.1;
                while target + 1 < list.len()
                    && x >= t.x((list[target + 1].start + list[target + 1].end) / 2)
                {
                    target += 1;
                }
                while target > 0 && x < t.x((list[target - 1].start + list[target - 1].end) / 2) {
                    target -= 1;
                }
                if target != key.1 && x != down {
                    match self.clip().audio.lanes.reorder(key.1, target) {
                        Ok(()) => {
                            self.selection.active = Some((false, target));
                            let moved = &self.clip.audio.lanes.video[target];
                            self.at = self.clip.sample_at(
                                moved.start
                                    + t.tick(down)
                                        .saturating_sub(original.start)
                                        .min(moved.end - moved.start - 1),
                            );
                            self.status =
                                "Reordered V1 and its linked audio. Other tracks stay in place."
                                    .into();
                        }
                        Err(e) => self.status = e.into(),
                    }
                    return;
                }
            }
        }
        let lanes = &self.clip.audio.lanes;
        let group = lanes.group(key);
        if group.iter().any(|&q| lanes.locked(q)) {
            self.status = "Unlock linked tracks or unlink first.".into();
            return;
        }
        let source_len = self.clip.frames.len();
        let primary = group.iter().any(|k| !k.0);
        let available = group
            .iter()
            .map(|&(extra, i)| {
                let p = &lanes.lane(extra)[i];
                p.source_length(source_len).unwrap_or(t.count)
            })
            .max()
            .unwrap_or(0);
        let count = t
            .count
            .saturating_add(available.max(original.end - original.start));
        let unit = if group.iter().any(|&(e, i)| lanes.lane(e)[i].sound.is_none()) {
            self.clip.preset.step()
        } else {
            1
        };
        let n = original.end - original.start;
        let mut lo = 0;
        let mut hi = count;
        for &(e, i) in &group {
            let list = lanes.lane(e);
            let p = &list[i];
            let left = if i > 0 && list[i - 1].row == p.row {
                list[i - 1].end
            } else {
                0
            };
            let right = list
                .get(i + 1)
                .filter(|q| q.row == p.row)
                .map_or(count, |q| q.start);
            match side {
                0 => {
                    lo = lo.max(left);
                    hi = hi.min(right.saturating_sub(n));
                }
                1 => {
                    lo = lo.max(left);
                    if p.source_length(source_len).is_some() {
                        lo = lo.max(p.start.saturating_sub(p.offset));
                    }
                    hi = hi.min(original.end.saturating_sub(unit));
                }
                _ => {
                    lo = lo.max(original.start + unit);
                    hi = hi.min(right);
                    if let Some(len) = p.source_length(source_len) {
                        hi = hi.min(p.start + len.saturating_sub(p.offset));
                    }
                }
            }
        }
        let lo = lo.div_ceil(unit) * unit;
        let hi = hi / unit * unit;
        if lo > hi {
            return;
        }
        let dx = x - down;
        let origin = if side == 2 {
            original.end
        } else {
            original.start
        };
        let delta = (t.delta(dx) as f64 / unit as f64).round() as isize * unit as isize;
        let free = origin.saturating_add_signed(delta).clamp(lo, hi);
        let value = if dx == 0 {
            self.timeline.guide = None;
            free
        } else {
            self.magnet(
                Moving::Piece(key.0, key.1),
                t.displaced(origin, dx),
                free,
                (lo, hi),
                unit,
                if side == 0 { n } else { 0 },
            )
        };
        let lanes = &mut self.clip().audio.lanes;
        let mut overlay = false;
        for (e, i) in group {
            let p = &mut lanes.lane_mut(e)[i];
            overlay |= p.visual.is_some();
            match side {
                0 => {
                    p.start = value;
                    p.end = value + n;
                }
                1 => p.trim_start(value),
                _ => p.end = value,
            }
        }
        if overlay || primary {
            let p = &lanes.lane(key.0)[key.1];
            let (l, r) = (p.start, p.end);
            let at = if side == 1 {
                l
            } else if side == 2 {
                r - 1
            } else if !key.0 {
                l + t.tick(down).saturating_sub(original.start).min(n - 1)
            } else {
                self.at.clamp(l, r - 1)
            };
            self.at = self.clip.sample_at(at);
        }
        self.preview = None;
    }
    pub fn edit_piece(&mut self, id: usize) {
        let Some(key) = self.selection.active else {
            self.status = "Select a clip first.".into();
            return;
        };
        let at = self.clip.sample_at(self.at);
        let lanes = &self.clip.audio.lanes;
        let Some(p) = lanes.lane(key.0).get(key.1) else {
            return;
        };
        let mut group = if id >= 5614 {
            vec![key]
        } else {
            lanes.group(key)
        };
        if group.iter().any(|&q| lanes.locked(q)) {
            self.status = "Unlock linked tracks or unlink first.".into();
            return;
        }
        if id == 5612 && !(p.start < at && at < p.end) {
            self.status = "Move the playhead inside the selected clip to split.".into();
            return;
        }
        let mut selected = key;
        if id == 5612 {
            selected.1 += group
                .iter()
                .filter(|&&(e, i)| e == key.0 && i <= key.1)
                .count();
        }
        let lanes = &mut self.clip().audio.lanes;
        group.sort_unstable();
        for (e, i) in group.into_iter().rev() {
            if !e && matches!(id, 5612 | 5613) {
                lanes.joins = std::mem::take(&mut lanes.joins)
                    .into_iter()
                    .filter_map(|(k, j)| {
                        if id == 5612 {
                            Some((k + usize::from(k >= i), j))
                        } else if k == i || k + 1 == i {
                            None
                        } else {
                            Some((k - usize::from(k > i), j))
                        }
                    })
                    .collect();
            }
            let list = lanes.lane_mut(e);
            let p = &mut list[i];
            match id {
                5612 => {
                    let mut tail = p.clone();
                    tail.offset += at - p.start;
                    tail.start = at;
                    p.end = at;
                    list.insert(i + 1, tail);
                }
                5613 => {
                    list.remove(i);
                }
                5614 if p.sound.is_some() => p.muted ^= true,
                _ => {}
            }
        }
        if id == 5613 {
            lanes.compact_rows();
            self.selection.active = None;
            self.timeline.extent = 0;
            self.sync_duration();
            self.status = "Removed without ripple. Undo restores the clips.".into();
        }
        if id == 5612 {
            self.selection.key_focus = false;
            self.selection.active = Some(selected);
            self.status = "Split at the playhead.".into();
        }
        self.preview = None;
    }
    pub unsafe fn import_media(&mut self, h: Handle, id: usize) {
        self.selection.menu = false;
        if self.selection.importing.is_some() {
            self.status = "Media import is in progress.".into();
            return;
        }
        let choice = if id == 5611 {
            storage::pick_sound(h)
        } else {
            storage::pick_visual(h, id != 5620)
        };
        let path = match choice {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let Some(folder) = self.clip.scratch.clone() else {
            self.status = "No active recording cache.".into();
            return;
        };
        let (tx, rx) = mpsc::channel();
        let count = self.clip.duration();
        let step = self.clip.preset.step();
        let start = self.clip.sample_at(self.at);
        if start >= count {
            return;
        }
        if std::thread::Builder::new()
            .spawn(move || {
                let piece = if id == 5611 {
                    export::decode_audio(&path, folder.as_ref()).map(|s| {
                        let mut p = Piece::new(
                            start,
                            (start + s.peaks.len()).min(count),
                            Some(Arc::new(s)),
                        );
                        p.set_effect(effects::LEVEL, start, 75);
                        Imported::Extra(p)
                    })
                } else {
                    let source = if id == 5620 {
                        visual::Layer::image(&path, count)
                    } else {
                        export::decode_video(&path, folder.as_ref())
                    };
                    source.map(|mut v| {
                        v.ticks = v.ticks.div_ceil(step) * step;
                        let duration = if id == 5620 { FPS * 5 } else { v.ticks };
                        let layer = Arc::new(v);
                        let mut p = Piece::new(start, (start + duration).min(count), None);
                        p.fx = effects::Effects::overlay();
                        if id == 7221 {
                            p.set_camera(camera::Style::default());
                        }
                        p.visual = Some(layer);
                        Imported::Extra(p)
                    })
                };
                let _ = tx.send(piece);
            })
            .is_err()
        {
            self.status = "Unable to start the media decoder.".into();
            return;
        }
        self.selection.importing = Some(rx);
        self.status = "Reading local media…".into();
    }
    #[cfg(test)]
    pub fn append_primary(&mut self, mut p: Piece, audio: Result<Sound, String>) {
        let lanes = &self.clip.audio.lanes;
        if lanes.video_lock || p.end == 0 {
            self.status = "Video not appended. Check the file and unlock V1.".into();
            return;
        }
        let before = Edit::capture(&self.clip);
        let start = lanes.video.last().map_or(0, |q| q.end);
        let k = lanes.video.len();
        p.end += start;
        p.start = start;
        p.family = lanes.next_family();
        p.linked = true;
        let lanes = &mut self.clip().audio.lanes;
        let message = match audio {
            Ok(s) => {
                let mut a = Piece::new(start, p.end, Some(Arc::new(s)));
                a.family = p.family;
                a.linked = true;
                a.row = lanes.music.last().map_or(0, |q| q.row + 1);
                lanes.music.push(a);
                "Appended to V1 with linked audio.".to_string()
            }
            Err(e) => format!("Appended to V1 without audio. {e}"),
        };
        lanes.video_defined = true;
        lanes.video.push(p);
        self.selection.key_focus = false;
        self.selection.active = Some((false, k));
        self.selection.first = self
            .clip
            .audio
            .lanes
            .order()
            .len()
            .saturating_sub(self.tracks_layout().visible);
        self.playing = None;
        self.timeline.extent = 0;
        self.at = start;
        self.tab = self.selected_piece().map_or(8, Piece::panel);
        self.sync_duration();
        self.status = if self.clip.trim.1.is_some() {
            format!("{message} Reset trim to include the full sequence.")
        } else {
            message
        };
        self.commit_edit(before);
    }
    pub fn poll_import(&mut self) -> bool {
        if self.drag != 0 {
            return false;
        }
        let Some(rx) = &self.selection.importing else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Err("Media decoder stopped.".into()),
        };
        self.selection.importing = None;
        let (mut piece, extracting) = match result {
            Ok(Imported::Extra(p)) => (p, None),
            Ok(Imported::Extracted(p, layer)) => (p, Some(layer)),
            Err(e) => {
                self.status = e;
                return true;
            }
        };
        if let Some(layer) = extracting {
            let lanes = &self.clip.audio.lanes;
            let found = [false, true].into_iter().any(|extra| {
                lanes.lane(extra).iter().enumerate().any(|(i, p)| {
                    p.family == piece.family
                        && p.start == piece.start
                        && p.end == piece.end
                        && p.offset == piece.offset
                        && p.visual.as_ref().is_some_and(|v| Arc::ptr_eq(v, &layer))
                        && !lanes.locked((extra, i))
                })
            });
            if !found || lanes.has_audio_for(&piece) {
                self.status =
                    "Layer changed or locked during extraction. Select it and try again.".into();
                return true;
            }
        }
        let before = Edit::capture(&self.clip);
        let list = &self.clip.audio.lanes.music;
        let k = list.len();
        let row = list.last().map_or(0, |p| p.row + 1);
        if piece.end <= piece.start {
            self.status = "No usable media at this position.".into();
            return true;
        }
        self.playing = None;
        if let Some(layer) = &piece.visual {
            if matches!(layer.pixels, visual::Pixels::Video(..)) {
                piece.family = self.clip.audio.lanes.next_family();
                piece.linked = true;
            }
            self.at = piece.start;
            self.preview = None;
            self.status = format!(
                "{} • Drag in preview to position. Later layers appear on top.",
                if matches!(layer.pixels, visual::Pixels::Video(..)) {
                    "Video · Right-click the clip to extract audio"
                } else {
                    "Image"
                }
            );
        } else if let Some(s) = &piece.sound {
            self.status = format!(
                "{} • {}",
                if piece.family != 0 {
                    "Audio extracted and linked"
                } else {
                    "Audio added"
                },
                s.name
            );
        }
        piece.row = row;
        self.clip().audio.lanes.music.push(piece);
        let pos = self
            .clip
            .audio
            .lanes
            .order()
            .iter()
            .position(|&r| r == row)
            .unwrap_or(0);
        self.selection.first = (pos + 1).saturating_sub(self.tracks_layout().visible);
        self.selection.key_focus = false;
        self.selection.active = Some((true, k));
        self.tab = self.selected_piece().map_or(8, Piece::panel);
        self.sync_duration();
        self.commit_edit(before);
        true
    }
}

impl Lanes {
    pub fn reorder(&mut self, from: usize, to: usize) -> Result<(), &'static str> {
        let lo = from.min(to);
        let hi = from.max(to);
        let mut order: Vec<_> = (lo..=hi).collect();
        let moved = order.remove(from - lo);
        order.insert(to - lo, moved);
        let mut start = self.video[lo].start;
        let mut moves = Vec::new();
        for (slot, index) in order.into_iter().enumerate() {
            let group = self.group((false, index));
            if group.iter().any(|&k| self.locked(k)) {
                return Err("Unlock the affected video and linked audio tracks to reorder.");
            }
            let duration = self.video[index].end - self.video[index].start;
            moves.push((group, start, start + duration));
            start += duration;
            if lo + slot < hi {
                start += self.video[lo + slot + 1].start - self.video[lo + slot].end;
            }
        }
        let mut candidate = self.clone();
        for (group, start, end) in moves {
            for (e, k) in group {
                let p = &mut candidate.lane_mut(e)[k];
                p.start = start;
                p.end = end;
            }
        }
        let position = |index: usize| {
            if index == from {
                to
            } else if (lo..=hi).contains(&index) {
                if from < to {
                    index - 1
                } else {
                    index + 1
                }
            } else {
                index
            }
        };
        candidate.joins = self
            .joins
            .iter()
            .filter_map(|(&k, &j)| {
                let left = position(k);
                (position(k + 1) == left + 1).then_some((left, j))
            })
            .collect();
        candidate.video.sort_by_key(|p| p.start);
        candidate.music.sort_by_key(|p| (p.row, p.start));
        if candidate
            .music
            .windows(2)
            .any(|a| a[0].row == a[1].row && a[0].end > a[1].start)
        {
            return Err("Reorder blocked by another clip on the linked audio track.");
        }
        *self = candidate;
        Ok(())
    }
    fn next_family(&self) -> usize {
        self.video
            .iter()
            .chain(&self.music)
            .map(|p| p.family)
            .max()
            .unwrap_or(1)
            .max(1)
            + 1
    }
    fn has_audio_for(&self, p: &Piece) -> bool {
        self.music.iter().any(|v| {
            v.sound.is_some()
                && v.family == p.family
                && v.offset < p.offset + p.end - p.start
                && p.offset < v.offset + v.end - v.start
        })
    }
    fn partners(&self, key: (bool, usize)) -> Vec<(bool, usize)> {
        let Some(p) = self.lane(key.0).get(key.1) else {
            return vec![];
        };
        if p.family == 0 {
            return vec![];
        }
        let mut out = vec![];
        for e in [false, true] {
            for (i, v) in self.lane(e).iter().enumerate() {
                if p.same_source_range(v) && p.sound.is_some() != v.sound.is_some() {
                    out.push((e, i));
                }
            }
        }
        if p.sound.is_some() && out.len() > 1 {
            out.retain(|&(e, i)| self.lane(e)[i].start == p.start);
        }
        out
    }
    fn link_targets(&self, key: (bool, usize), link: bool) -> Vec<(bool, usize)> {
        let p = &self.lane(key.0)[key.1];
        self.partners(key)
            .into_iter()
            .filter(|&(e, i)| {
                let q = &self.lane(e)[i];
                let audio = if p.sound.is_some() { p } else { q };
                audio.linked != link && (link || p.start == q.start)
            })
            .collect()
    }
}
impl App {
    pub fn volume(&self, id: usize) -> Option<usize> {
        let p = self.selected_piece()?;
        p.sound.as_ref()?;
        Some(if id == 5633 {
            p.effect(effects::LEVEL, self.at) as usize
        } else {
            self.clip.audio.lanes.row_state(p.row).gain
        })
    }
    pub fn set_volume(&mut self, id: usize, x: i32) {
        let Some(key @ (true, k)) = self.selection.active else {
            return;
        };
        if self.volume(id).is_none() || self.clip.audio.lanes.locked(key) {
            return;
        }
        if id == 5633 {
            self.effects_action(7048, x);
        } else {
            let lanes = &mut self.clip().audio.lanes;
            let row = lanes.music[k].row;
            lanes.rows.entry(row).or_default().gain =
                (((x - 98).clamp(0, 256) * 100 + 128) / 256) as usize;
        }
    }
    pub fn context_actions(&self) -> Vec<(usize, &'static str)> {
        let Some(key) = self.selection.active else {
            return vec![];
        };
        let Some(p) = self.selected_piece() else {
            return vec![];
        };
        let lanes = &self.clip.audio.lanes;
        let mut actions = Vec::new();
        if p.family != 0 {
            if lanes.group(key).len() > 1 {
                actions.push((5630, "Unlink"));
            }
            let targets = lanes.link_targets(key, true);
            if !targets.is_empty() {
                let moved = targets
                    .iter()
                    .any(|&(e, i)| lanes.lane(e)[i].start != p.start);
                actions.push((
                    5631,
                    if moved {
                        "Align audio and link"
                    } else {
                        "Link"
                    },
                ));
            }
            if p.visual.is_some() && !lanes.has_audio_for(p) {
                actions.push((5632, "Extract audio"));
            }
        }
        if p.sound.is_some() {
            actions.push((5614, if p.muted { "Unmute clip" } else { "Mute clip" }));
        }
        if key.0 && p.visual.is_some() {
            if p.typography().is_some() {
                actions.push((7205, "Edit text"));
            }
            if lanes.neighbor(p.row, true).is_some() {
                actions.push((7260, "Move layer up"));
            }
            if lanes.neighbor(p.row, false).is_some() {
                actions.push((7261, "Move layer down"));
            }
        }
        actions.push((5612, "Split at playhead"));
        actions.push((5613, "Delete clip"));
        actions
    }
    pub fn edit_link(&mut self, id: usize) {
        let Some(key) = self.selection.active else {
            return;
        };
        let Some(p) = self.selected_piece().cloned() else {
            return;
        };
        if p.family == 0 || self.locked_piece() {
            self.status = "Select an unlocked clip from the same source.".into();
            return;
        }
        let lanes = &self.clip.audio.lanes;
        if id == 5632 {
            let Some(layer) = p.visual.clone() else {
                return;
            };
            let Some(folder) = self.clip.scratch.clone() else {
                return;
            };
            if self.selection.importing.is_some() || lanes.has_audio_for(&p) {
                self.status = "Audio already extracted or import busy.".into();
                return;
            }
            let source = layer.clone();
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .spawn(move || {
                    let result = export::extract_audio(&source, folder.as_ref()).map(|audio| {
                        let mut track = Piece::new(p.start, p.end, Some(Arc::new(audio)));
                        track.family = p.family;
                        track.offset = p.offset;

                        track.linked = true;
                        Imported::Extracted(track, layer)
                    });
                    let _ = tx.send(result);
                })
                .is_err()
            {
                self.status = "Cannot start audio extraction.".into();
                return;
            }
            self.selection.importing = Some(rx);
            self.status = "Extracting local video audio…".into();
            return;
        }
        let link = id == 5631;
        let peers = lanes.link_targets(key, link);
        if peers.is_empty() {
            self.status = "Match the original audio and video source ranges to link.".into();
            return;
        }
        if peers.iter().any(|&k| lanes.locked(k)) {
            self.status = "Unlock both tracks before linking or unlinking.".into();
            return;
        }
        let (video, targets) = if p.sound.is_some() {
            let (e, i) = peers[0];
            (&lanes.lane(e)[i], vec![key])
        } else {
            (&p, peers)
        };
        let (start, end) = (video.start, video.end);
        let mut rows = std::collections::BTreeSet::new();
        for &(_, i) in &targets {
            let audio = &lanes.music[i];
            if !rows.insert(audio.row)
                || lanes
                    .music
                    .iter()
                    .enumerate()
                    .any(|(j, q)| i != j && q.row == audio.row && q.start < end && q.end > start)
            {
                self.status = "Make room on the audio track before linking.".into();
                return;
            }
        }
        let lanes = &mut self.clip().audio.lanes;
        for (_, i) in targets {
            let audio = &mut lanes.music[i];
            audio.start = start;
            audio.end = end;
            audio.linked = link;
        }
        lanes.music.sort_by_key(|a| (a.row, a.start));
        if link && p.sound.is_some() {
            self.selection.active = lanes
                .music
                .iter()
                .position(|a| a.row == p.row && a.start == start)
                .map(|k| (true, k));
        }
        self.sync_duration();
        self.status = if id == 5631 {
            "Linked. Split, trim and delete together."
        } else {
            "Unlinked. Edit each clip independently."
        }
        .into();
    }
}
