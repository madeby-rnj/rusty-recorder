use super::*;
use type_layer::Typography;
impl Lanes {
    pub fn neighbor(&self, row: usize, up: bool) -> Option<usize> {
        let rows = self.order();
        let pos = rows.iter().position(|&v| v == row)?;
        let next = *rows.get(if up { pos.checked_sub(1)? } else { pos + 1 })?;
        self.visual_row(next).then_some(next)
    }
    pub fn raise(&mut self, index: usize, up: bool) -> Result<usize, String> {
        let piece = self
            .music
            .get(index)
            .filter(|p| p.visual.is_some())
            .ok_or("Select an overlay.")?;
        let (row, start) = (piece.row, piece.start);
        let next = self.neighbor(row, up).ok_or("No adjacent overlay.")?;
        if self.row_state(row).locked || self.row_state(next).locked {
            return Err("Unlock both layers before reordering.".into());
        }
        let (a, b) = (self.rows.remove(&row), self.rows.remove(&next));
        if let Some(v) = a {
            self.rows.insert(next, v);
        }
        if let Some(v) = b {
            self.rows.insert(row, v);
        }
        for p in &mut self.music {
            if p.row == row {
                p.row = next
            } else if p.row == next {
                p.row = row
            }
        }
        self.music.sort_by_key(|p| (p.row, p.start));
        Ok(self
            .music
            .iter()
            .position(|p| p.row == next && p.start == start)
            .unwrap())
    }
}
impl App {
    fn show_layer(&mut self, index: usize) {
        let p = &self.clip.audio.lanes.music[index];
        self.at = p.start;
        self.tab = p.panel();
        self.selection.active = Some((true, index));
        let pos = self
            .clip
            .audio
            .lanes
            .order()
            .iter()
            .position(|&row| row == p.row)
            .unwrap_or(0);
        self.selection.first = (pos + 1).saturating_sub(self.tracks_layout().visible);
        self.selection.key_focus = false;
        self.inspector_scroll = 0;
        self.sync_duration();
    }
    pub unsafe fn layer_command(&mut self, h: Handle, id: usize, x: i32) -> Result<(), String> {
        if (7200..=7202).contains(&id) {
            self.tab = 10 + id - 7200;
            self.inspector_scroll = 0;
            return Ok(());
        }
        let duration = self.clip.duration();
        if duration == 0 {
            return Err("Record a take first.".into());
        }
        let step = self.clip.preset.step();
        let at = self.clip.sample_at(self.at.min(duration - 1));
        if matches!(id, 7203 | 7204 | 7220) {
            let caption = id != 7203;
            let mut clips = if id == 7220 {
                let Some(path) = storage::pick_subtitles(h)? else {
                    return Ok(());
                };
                let mut data = String::new();
                use std::io::Read;
                let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
                file.take(8388609)
                    .read_to_string(&mut data)
                    .map_err(|_| "Use a UTF-8 SubRip file.")?;
                if data.len() > 8388608 {
                    return Err(
                        "Split this subtitle file into smaller parts (8 MiB import limit).".into(),
                    );
                }
                let mut cues = type_layer::subtitles(&data, step, duration)?;
                type_layer::fit_subtitles(&mut cues)?;
                cues
            } else {
                let body = if caption { "Caption" } else { "Your text" }.to_string();
                let style = Typography::new(body, caption);
                type_layer::render(&style).map_err(|e| e.to_string())?;
                vec![style.piece(
                    at,
                    (at + if caption { 3 * FPS } else { 5 * FPS }).min(duration),
                )]
            };
            let lanes = &mut self.clip().audio.lanes;
            let mut row = lanes.music.last().map_or(0, |p| p.row + 1);
            if id == 7204 {
                if let Some(last) = lanes.music.iter().rev().find(|p| {
                    p.typography().is_some_and(|t| t.caption) && !lanes.row_state(p.row).locked
                }) {
                    if at >= last.end {
                        row = last.row;
                    }
                }
            }
            let first = clips[0].start;
            let count = clips.len();
            for piece in &mut clips {
                piece.row = row
            }
            lanes.music.append(&mut clips);
            lanes.music.sort_by_key(|p| (p.row, p.start));
            let index = lanes
                .music
                .iter()
                .position(|p| p.start == first && p.row == row)
                .unwrap();
            self.show_layer(index);
            self.inline.field = 7205;
            self.inline.requested = id != 7220;
            self.status =
                format!("Added {count}. Drag either edge on the timeline to adjust timing.");
            return Ok(());
        }
        let Some((true, k)) = self.selection.active else {
            return Err("Select an overlay on the timeline.".into());
        };
        if self.locked_piece() {
            return Err("Unlock the layer first.".into());
        }
        if id == 7260 || id == 7261 {
            let index = self.clip().audio.lanes.raise(k, id == 7260)?;
            self.selection.active = Some((true, index));
            let lanes = &self.clip.audio.lanes;
            let pos = lanes
                .order()
                .iter()
                .position(|&row| row == lanes.music[index].row)
                .unwrap_or(0);
            self.selection.first = (pos + 1).saturating_sub(self.tracks_layout().visible);
            self.preview = None;
            self.status = "Layer order updated.".into();
            return Ok(());
        }
        let mut piece = self.selected_piece().cloned().ok_or("Select an overlay.")?;
        if piece.visual.is_none() {
            return Err("Select a visual layer.".into());
        }
        match id {
            7205
            | 7206
            | 7210
            | 7211
            | 7213..=7215
            | 7219
            | 7300..=7305
            | 7310..=7328
            | 7330..=7338 => {
                use type_layer::Menu;
                let value = |low, high| low + ((x - 98).clamp(0, 256) * (high - low) + 128) / 256;
                let mut t = piece
                    .typography()
                    .cloned()
                    .ok_or("Select text or a caption.")?;
                match id {
                    7205 => {
                        if !piece.contains(self.at) {
                            self.at = piece.start;
                            self.preview = None;
                        }
                        self.tab = piece.panel();
                        self.inspector_scroll = 0;
                        self.letters.menu = Menu::Closed;
                        self.inline.field = 7205;
                        self.inline.requested = true;
                        return Ok(());
                    }
                    7219 => {
                        (t.outline, t.background, t.shadow) =
                            match (t.outline, t.background, t.shadow) {
                                (false, false, false) => (false, false, true),
                                (false, false, true) => (true, false, false),
                                (true, false, false) => (false, true, false),
                                _ => (false, false, false),
                            }
                    }
                    7206 | 7311 | 7312 => {
                        let target = match id {
                            7206 => Menu::Fonts,
                            7311 => Menu::Color,
                            _ => Menu::Weight,
                        };
                        self.inspector_scroll = 0;
                        if self.letters.menu == target {
                            self.letters.menu = Menu::Closed;
                            return Ok(());
                        }
                        if target == Menu::Fonts {
                            self.letters.list()?;
                            self.inline.requested = true;
                            self.inline.field = 7316;
                        }
                        self.letters.menu = target;
                        return Ok(());
                    }
                    7328 => {
                        self.letters.menu = Menu::Closed;
                        self.inspector_scroll = 0;
                        return Ok(());
                    }
                    7316 | 7319 => {
                        if id == 7319 && !piece.contains(self.at) {
                            self.at = piece.start;
                            self.preview = None;
                        }
                        self.inline.field = id;
                        self.inline.requested = true;
                        self.inspector_scroll = 0;
                        return Ok(());
                    }
                    7317 | 7318 => {
                        let n = self.letters.matches.len();
                        self.letters.first = if id == 7317 {
                            self.letters.first.saturating_sub(8)
                        } else {
                            (self.letters.first + 8).min(n.saturating_sub(1) / 8 * 8)
                        };
                        return Ok(());
                    }
                    7320..=7327 => {
                        t.face = self
                            .letters
                            .family(id - 7320)
                            .ok_or("Select an installed font.")?
                            .to_owned();
                        self.letters.menu = Menu::Closed;
                        self.inspector_scroll = 0;
                    }
                    7330..=7338 => {
                        t.weight = (id - 7329) as i32 * 100;
                        self.letters.menu = Menu::Closed;
                        self.inspector_scroll = 0;
                    }
                    7310 => {
                        self.letters.advanced ^= true;
                        if self.letters.advanced {
                            self.inspector_scroll = self.inspector_limit();
                        }
                        return Ok(());
                    }
                    7313..=7315 => t.align = id - 7313,
                    7300 => t.size = value(8, 160),
                    7301..=7303 => {
                        let shift = (7303 - id) * 8;
                        t.color = (t.color & !(255 << shift)) | ((value(0, 255) as u32) << shift);
                    }
                    7304 => t.leading = value(0, 48),
                    7305 => t.tracking = value(0, 12),
                    7210 => t.italic ^= true,
                    7211 => t.underline ^= true,
                    7213 => t.outline ^= true,
                    7214 => t.background ^= true,
                    7215 => t.shadow ^= true,
                    _ => unreachable!(),
                }
                if piece.typography() == Some(&t) {
                    return Ok(());
                }
                if !piece.contains(self.at) {
                    self.at = piece.start;
                    self.preview = None;
                }
                type_layer::render(&t).map_err(|e| e.to_string())?;
                piece.visual = Some(t.layer());
            }
            7222..=7229 => {
                let mut cam = piece.camera.ok_or("Select webcam footage.")?;
                match id {
                    7222 => cam.shape = (cam.shape + 1) % 4,
                    7223 | 7224 => {
                        cam.padding = (cam.padding as i32 + if id == 7223 { -1 } else { 1 })
                            .clamp(0, 25) as usize
                    }
                    7225..=7228 => {
                        piece.set_effect(effects::X, at, if id % 2 == 1 { -50 } else { 50 });
                        piece.set_effect(effects::Y, at, if id < 7227 { -50 } else { 50 });
                    }
                    _ => {
                        piece.set_effect(effects::X, at, 0);
                        piece.set_effect(effects::Y, at, 0);
                    }
                }
                piece.camera = Some(cam);
            }
            7230..=7233 => {
                let prop = if id < 7232 {
                    effects::SCALE
                } else {
                    effects::OPACITY
                };
                piece.set_effect(
                    prop,
                    at,
                    piece.effect(prop, at) + if id % 2 == 0 { -5 } else { 5 },
                );
            }
            7234 | 7235 => {
                if piece.typography().is_none() {
                    return Err("Select text or a caption.".into());
                }
                let lanes = &self.clip.audio.lanes;
                if lanes.group((true, k)).len() > 1 {
                    return Err("Trim linked media using its timeline handles.".into());
                }
                if id == 7234 {
                    if at >= piece.end
                        || lanes.music[..k]
                            .last()
                            .is_some_and(|q| q.row == piece.row && q.end > at)
                    {
                        return Err(
                            "Start must be before the end and clear of the previous cue.".into(),
                        );
                    }
                    piece.trim_start(at);
                } else {
                    if at + step <= piece.start
                        || lanes
                            .music
                            .get(k + 1)
                            .is_some_and(|q| q.row == piece.row && q.start < at + step)
                    {
                        return Err("End must follow the start and precede the next cue.".into());
                    }
                    piece.end = at + step;
                }
            }
            _ => return Ok(()),
        }
        self.clip().audio.lanes.music[k] = piece;
        self.sync_duration();
        self.status = "Layer updated.".into();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timed_captions_and_order() {
        let mut lanes = Lanes::default();
        lanes.music=type_layer::subtitles("\u{feff}1\r\n00:00:00,500 --> 00:00:01,500\r\nHello\r\nലോകം\r\n\r\n2\r\n00:00:02,000 --> 00:00:03,000\r\nThere",2,180).unwrap();
        assert_eq!(lanes.music.len(), 2);
        assert!(
            !lanes.music[0].contains(29)
                && lanes.music[0].contains(30)
                && !lanes.music[0].contains(90)
        );
        assert!(type_layer::subtitles("00:00:05,000 --> 00:00:03,000\nX", 2, 600).is_err());
        let mut title = Typography::new("Title".into(), false).piece(0, 120);
        title.row = 1;
        lanes.music.push(title);
        lanes.rows.entry(0).or_default().muted = true;
        lanes.rows.entry(1).or_default().locked = true;
        assert!(lanes.raise(0, true).is_err());
        lanes.rows.get_mut(&1).unwrap().locked = false;
        assert_eq!(lanes.raise(0, true).unwrap(), 1);
        assert!(lanes.row_state(1).muted);
        assert_eq!(lanes.music[2].start, 120);
        assert_eq!(lanes.music[1].typography().unwrap().body, "Hello\nലോകം");
    }
}
