use super::*;
impl App {
    pub fn zoom_action(&mut self, id: usize, x: i32, y: i32) {
        self.preview = None;
        let count = self.clip.duration();
        if count == 0 {
            return;
        }
        self.tab = 2;
        // Retain the mouse-down offset so grabbing inside a handle cannot jump the edge.
        let (down, original) = self.trim_origin;
        let delta = self.track().delta(x - down);
        let frame = original.saturating_add_signed(delta).min(count);
        if id == 10 {
            let at = self.at;
            if count - at < 3 || self.clip.zooms.iter().any(|z| z.start.abs_diff(at) < 3) {
                self.status =
                    "Move the playhead at least three frames from another zoom start or the end."
                        .into();
                return;
            }
            let lanes = &self.clip.audio.lanes;
            let source = lanes.source_tick(at);
            let click = if lanes.present(at) && lanes.primary(at).is_none_or(|p| p.visual.is_none())
            {
                self.clip
                    .clicks
                    .iter()
                    .filter(|(t, _)| {
                        lanes
                            .primary(at)
                            .is_none_or(|p| *t >= p.offset && *t < p.offset + (p.end - p.start))
                    })
                    .min_by_key(|(t, _)| t.abs_diff(source))
                    .map(|e| e.1)
            } else {
                None
            };
            let slow = self.prefs.slow;
            let k = self.clip().add(at, click, slow, true);
            let z = &mut self.clip().zooms[k];
            z.len = z.len.min(count - at);
            self.selected = k;
            self.status = "Manual zoom added. Click the preview to place its focus.".into();
        }
        if id >= ZOOM_BASE {
            let k = (id - ZOOM_BASE) / 3;
            if k >= self.clip.zooms.len() {
                return;
            }
            self.selected = k;
            let edge = (id - ZOOM_BASE) % 3;
            if self.drag == id {
                let lo = if k == 0 {
                    0
                } else {
                    self.clip.zooms[k - 1].end()
                };
                let hi = self.clip.zooms.get(k + 1).map_or(count, |z| z.start);
                let z = &self.clip.zooms[k];
                let end = z.end();
                let len = z.len;
                let (min, max) = match edge {
                    0 => (lo, hi.saturating_sub(len)),
                    1 => (lo, end.saturating_sub(3)),
                    _ => (z.start + 3, hi),
                };
                if min > max {
                    return;
                }
                let free = frame.clamp(min, max);
                let value = if x == down {
                    self.timeline.guide = None;
                    free
                } else {
                    self.magnet(
                        Moving::Zoom(k),
                        self.track().displaced(original, x - down),
                        free,
                        (min, max),
                        1,
                        if edge == 0 { len } else { 0 },
                    )
                };
                let z = &mut self.clip().zooms[k];
                match edge {
                    0 => {
                        z.start = value;
                        return;
                    }
                    1 => {
                        z.start = value;
                        z.len = end - value;
                    }
                    _ => z.len = value - z.start,
                }
            }
        }
        let k = self.selected;
        let Some(current) = self.clip.zooms.get(k).cloned() else {
            return;
        };
        if id == 18 {
            if current.manual.is_none() {
                return;
            }
            let Rect(l, t, r, b) = self.bounds;
            let (width, height) = self.clip.output();
            let point = (
                (x - l) as f32 * width as f32 / (r - l) as f32,
                (y - t) as f32 * height as f32 / (b - t) as f32,
            );
            let Some((px, py)) = self.clip.effect_point(self.at, point, true) else {
                self.status = "Choose a visible point inside the clip.".into();
                return;
            };
            let (u, v) = self.clip.destination().uv(px, py);
            if !(0.0..=1.).contains(&u) || !(0.0..=1.).contains(&v) {
                self.status = "Choose a point inside the recording.".into();
                return;
            }
            let (ox, oy, scale) = self.clip.camera(self.at);
            let (px, py) = self.clip.source().point(u, v);
            let p = (ox + px / scale, oy + py / scale);
            self.clip().zooms[k].manual = Some(p);
            self.status = format!("Fixed manual focus at {:.0}, {:.0}", p.0, p.1);
        }
        let center = self.clip.center();
        let z = &mut self.clip().zooms[k];
        match id {
            11 if z.click.is_some() => z.manual = None,
            11 => {
                self.status = "Auto requires a recorded click. Use Manual for this take.".into();
                return;
            }
            12 => {
                z.manual = Some(z.manual.or(z.click).unwrap_or(center));
            }
            13 | 14 => z.cinematic = id == 14,
            34..=39 => z.factor = AMOUNTS[id - 34],
            _ => {}
        }
        let mid = z
            .anchor
            .filter(|_| z.manual.is_none())
            .map_or(z.start + z.len / 2, |a| a.tick);
        if id != 18 || self.at < current.start || self.at >= current.end() {
            self.at = mid.min(count - 1);
        }
        if id == 11 {
            self.status = "Auto uses the recorded click, even when the cursor moves.".into();
        }
        if id == 12 {
            self.status = "Click the preview to place the fixed focal point.".into();
        }
    }
    pub unsafe fn storage_error(&mut self, h: Handle, error: String) {
        self.dialog.open = true;
        SetFocus(h);
        self.section = 0;
        self.status = error.lines().next().unwrap_or("Storage error").into();
        MessageBoxW(
            h,
            wide(&error).as_ptr(),
            wide("Rusty Recorder • Storage").as_ptr(),
            0x10,
        );
    }
    pub fn set_destination(&mut self, choice: Option<PathBuf>) -> Result<(), String> {
        let mut p = self.prefs.clone();
        p.export_folder = choice;
        storage::validate(p.destination())?;
        p.save()
            .map_err(|e| format!("Could not save the folder selection. {e}"))?;
        self.prefs = p;
        self.export = FileJob::Idle;
        self.status = "Export folder updated. Choose Save to device to start.".into();
        Ok(())
    }
    pub unsafe fn settings_action(&mut self, h: Handle, id: usize) {
        let mut p = self.prefs.clone();
        match id {
            5000 => {
                self.dialog.open = true;
                SetFocus(h);
                self.section = 0;
                return;
            }
            5001..=5004 => {
                self.dialog.naming = None;
                self.dialog.binding = None;
                self.section = id - 5001;
                return;
            }
            5015 => {
                self.dialog.naming = None;
                self.dialog.binding = None;
                self.section = 4;
                return;
            }
            5016 => {
                self.updates.check();
                return;
            }
            5017 if updates::OFFICIAL.is_some() => p.automatic ^= true,
            5018..=5020 | 5025..=5027 => {
                self.updates.open(h, id);
                return;
            }
            5022 => p.studio.ducking.enabled ^= true,
            5023 => p.studio.ducking.db = (p.studio.ducking.db - 3).max(3),
            5024 => p.studio.ducking.db = (p.studio.ducking.db + 3).min(24),
            5021 => {
                self.updates.notice = false;
                if let Some(t) = &self.updates.available {
                    p.seen = t.clone();
                } else {
                    return;
                }
            }
            5005 => {
                if let Err(e) = storage::open_dir(h, p.destination()) {
                    self.status = e;
                }
                return;
            }
            5007 => p.preset = Preset::Full60,
            5008 => p.preset = Preset::Full30,
            5013 => p.preset = Preset::Hd30,
            5009 => p.no_auto ^= true,
            5010 => p.slow ^= true,
            5011 => p.smooth_off ^= true,
            5012 => p.shortcuts_off ^= true,
            29 => {
                p.preset = if p.preset == Preset::Full60 {
                    Preset::Full30
                } else {
                    Preset::Full60
                }
            }
            _ => return,
        }
        if let Err(e) = p.save() {
            self.storage_error(
                h,
                format!("Unable to save settings. No changes applied.\n{e}"),
            );
            return;
        }
        if matches!(id, 5022..=5024) {
            self.playing = None;
            self.clip().audio.ducking = p.studio.ducking;
        }
        if self.clip.frames.is_empty() {
            self.clip().set_preset(p.preset);
            self.preview = None;
        }
        self.prefs = p;
        self.status =
            if self.clip.preset != self.prefs.preset && matches!(id, 29 | 5007 | 5008 | 5013) {
                "Quality changes on the next recording. Use Export to resize this take."
            } else {
                "Settings saved on this PC."
            }
            .into();
    }
}
