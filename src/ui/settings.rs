use super::*;

fn narrow(d: &Canvas) -> bool {
    d.sx < 0.83
}
unsafe fn card(d: &Canvas, top: i32, bottom: i32) {
    round(d, Rect(443, top, 1314, bottom), BG, 16);
}
unsafe fn heading(d: &Canvas, y: i32, title: &str) {
    label(d, Rect(471, y, 1288, y + 32), title, 19, TEXT, false);
}
unsafe fn detail(d: &Canvas, y: i32, text: &str) {
    label(d, Rect(471, y, 1288, y + 29), text, 16, DIM, false);
}
unsafe fn divider(d: &Canvas, y: i32) {
    fill(d, Rect(471, y, 1286, y + 1), BTN);
}
unsafe fn radio(d: &Canvas, x: i32, y: i32, selected: bool) {
    let (x, y) = (x as f32, y as f32);
    d.circle(x, y, 9., if selected { SKY } else { DIM }, 1.7);
    if selected {
        d.circle(x, y, 5., SKY, 0.);
    }
}
impl App {
    unsafe fn switch_row(
        &mut self,
        d: &Canvas,
        y: i32,
        id: usize,
        title: &str,
        description: &str,
        on: bool,
    ) {
        let r = Rect(460, y, 1296, y + 84);
        self.buttons.push((r, id));
        if self.hover == id {
            round(d, r, PANEL, 11);
        }
        label(d, Rect(471, y + 8, 1108, y + 40), title, 18, TEXT, false);
        label(
            d,
            Rect(471, y + 40, 1118, y + 73),
            description,
            16,
            DIM,
            false,
        );
        label(
            d,
            Rect(1120, y + 18, 1209, y + 66),
            if on { "On" } else { "Off" },
            15,
            if on { SKY } else { DIM },
            true,
        );
        round(
            d,
            Rect(1220, y + 27, 1280, y + 57),
            if on { SKY } else { DIM },
            15,
        );
        d.circle(if on { 1265. } else { 1235. }, (y + 42) as f32, 11., BG, 0.);
    }
    pub(super) unsafe fn general_settings(&mut self, d: &Canvas) {
        let compact = narrow(d);
        card(d, 155, if compact { 380 } else { 355 });
        round(d, Rect(471, 180, 517, 226), ACTIVE, 12);
        d.stroke(
            &[
                (481., 195.),
                (491., 195.),
                (495., 199.),
                (507., 199.),
                (507., 213.),
                (481., 213.),
                (481., 195.),
            ],
            1.9,
            SKY,
        );
        d.stroke(&[(481., 202.), (507., 202.)], 1.7, SKY);
        label(
            d,
            Rect(533, 175, 1284, 205),
            "Export folder",
            19,
            TEXT,
            false,
        );
        label(
            d,
            Rect(533, 205, 1284, 235),
            "Save to device writes your MP4 or GIF here.",
            16,
            DIM,
            false,
        );
        self.folder_row(d, Rect(471, 248, 1286, 294));
        let top = if compact { 314 } else { 302 };
        self.btn(d, 5005, Rect(471, top, 648, top + 42), "Open folder", BTN);
        self.btn(
            d,
            5213,
            Rect(660, top, 855, top + 42),
            "Change folder",
            ACTIVE,
        );
        let y = if compact { 399 } else { 375 };
        card(d, y, y + 154);
        heading(d, y + 18, "After you press Stop");
        detail(
            d,
            y + 58,
            "The original recording and audio stay in a private recovery cache.",
        );
        detail(
            d,
            y + 94,
            "Only an explicit export creates a file in your export folder.",
        );
    }
    pub(super) unsafe fn recording_settings(&mut self, d: &Canvas) {
        let compact = narrow(d);
        let bottom = if compact { 440 } else { 349 };
        card(d, 155, bottom);
        heading(d, 175, "Recording quality");
        detail(d, 210, "Applies to the next recording.");
        for (i, (id, p, size, rate)) in [
            (5007, Preset::Full60, "1080p", "60 fps"),
            (5008, Preset::Full30, "1080p", "30 fps"),
            (5013, Preset::Hd30, "720p", "30 fps"),
        ]
        .into_iter()
        .enumerate()
        {
            let selected = self.prefs.preset == p;
            let x = if compact { 471 } else { 471 + i as i32 * 275 };
            let y = if compact { 252 + i as i32 * 58 } else { 252 };
            let w = if compact { 815 } else { 263 };
            let h = if compact { 50 } else { 70 };
            self.btn(
                d,
                id,
                Rect(x, y, x + w, y + h),
                "",
                if selected { ACTIVE } else { BTN },
            );
            radio(d, x + 26, y + h / 2, selected);
            label(
                d,
                Rect(x + 51, y, x + 151, y + h),
                size,
                18,
                if selected { SKY } else { TEXT },
                false,
            );
            label(
                d,
                Rect(x + w - 112, y, x + w - 12, y + h),
                rate,
                16,
                DIM,
                true,
            );
        }
        let y = bottom + 17;
        card(d, y, y + 231);
        let duck = self.prefs.studio.ducking;
        self.switch_row(
            d,
            y + 9,
            5022,
            "Audio ducking",
            "Mic speech lowers System Audio in preview and MP4.",
            duck.enabled,
        );
        divider(d, y + 99);
        label(
            d,
            Rect(471, y + 111, 960, y + 164),
            "Reduction",
            17,
            TEXT,
            false,
        );
        self.btn(d, 5023, Rect(1065, y + 116, 1111, y + 159), "−", BTN);
        label(
            d,
            Rect(1115, y + 116, 1236, y + 159),
            &format!("{} dB", duck.db),
            18,
            SKY,
            true,
        );
        self.btn(d, 5024, Rect(1240, y + 116, 1286, y + 159), "+", BTN);
        detail(
            d,
            y + 181,
            "Choose both inputs in the mini bar. Track sliders stay unchanged.",
        );
    }
    pub(super) unsafe fn motion_settings(&mut self, d: &Canvas) {
        card(d, 155, 469);
        let settings = [
            (
                5009,
                "Zoom on click",
                "Focus new recordings on the points you click.",
                !self.prefs.no_auto,
            ),
            (
                5010,
                "Cinematic by default",
                "Use a slower transition for new zooms.",
                self.prefs.slow,
            ),
            (
                5011,
                "Smooth cursor",
                "Soften pointer movement in new recordings.",
                !self.prefs.smooth_off,
            ),
        ];
        for (i, (id, title, body, on)) in settings.into_iter().enumerate() {
            let y = 168 + i as i32 * 101;
            if i > 0 {
                divider(d, y - 9);
            }
            self.switch_row(d, y, id, title, body, on);
        }
        card(d, 487, 604);
        self.switch_row(
            d,
            503,
            5907,
            "Reduce motion",
            "Limit interface animations. Video effects stay unchanged.",
            self.prefs.studio.reduced,
        );
    }
    pub(super) unsafe fn workspace_settings(&mut self, d: &Canvas) {
        let s = &self.prefs.studio;
        let (name, saved) = s.current();
        let name = name.to_owned();
        let modified = s.layout != saved;
        let custom = s.active > 0;
        let naming = self.dialog.naming.clone();
        let compact = narrow(d);
        card(d, 155, 385);
        heading(d, 175, "Active workspace");
        if modified {
            round(d, Rect(1100, 173, 1286, 207), ACTIVE, 16);
            label(
                d,
                Rect(1100, 173, 1286, 207),
                "Unsaved changes",
                14,
                SKY,
                true,
            );
        }
        round(d, Rect(471, 226, 1286, 285), PANEL, 11);
        for (id, x, sign) in [(5710, 478, -1.), (5711, 1233, 1.)] {
            self.btn(d, id, Rect(x, 233, x + 46, 278), "", BTN);
            let u = (x + 23) as f32;
            d.stroke(
                &[
                    (u - sign * 3., 248.),
                    (u + sign * 4., 255.),
                    (u - sign * 3., 262.),
                ],
                2.,
                TEXT,
            );
        }
        label(d, Rect(535, 226, 1221, 285), &name, 18, TEXT, true);
        if let Some(text) = naming {
            round(d, Rect(471, 306, 966, 361), ACTIVE, 10);
            label(
                d,
                Rect(484, 306, 952, 361),
                &if text.is_empty() {
                    "Workspace name".to_string()
                } else {
                    format!("{text}│")
                },
                17,
                TEXT,
                false,
            );
            self.btn(d, 5716, Rect(980, 306, 1125, 361), "Save", ACTIVE);
            self.btn(d, 5717, Rect(1137, 306, 1286, 361), "Cancel", BTN);
        } else {
            self.btn(d, 5712, Rect(471, 310, 618, 358), "Save", ACTIVE);
            self.btn(d, 5713, Rect(630, 310, 792, 358), "Save as", BTN);
            if custom {
                self.btn(d, 5718, Rect(1096, 310, 1286, 358), "Delete preset", BTN);
            }
        }
        card(d, 403, if compact { 656 } else { 601 });
        heading(d, 424, "Restore layout");
        detail(
            d,
            462,
            "Restore the inspector width and timeline height without changing clips.",
        );
        for (k, title) in ["Reset to saved", "Restore default"].iter().enumerate() {
            let x = if compact { 471 } else { 471 + k as i32 * 263 };
            let y = if compact { 512 + k as i32 * 60 } else { 519 };
            self.btn(
                d,
                5714 + k,
                Rect(x, y, if compact { 1286 } else { x + 251 }, y + 48),
                title,
                BTN,
            );
        }
    }
    pub(super) unsafe fn language_settings(&mut self, d: &Canvas) {
        let compact = narrow(d);
        card(d, 155, if compact { 680 } else { 565 });
        heading(d, 175, "Interface language");
        detail(d, 211, "Untranslated text appears in English.");
        let cols = if compact { 1 } else { 2 };
        for (i, name) in locale::NAMES.iter().enumerate() {
            let x = 471 + (i % cols) as i32 * 414;
            let y = 255 + (i / cols) as i32 * if compact { 51 } else { 71 };
            let w = if compact { 815 } else { 401 };
            let h = if compact { 44 } else { 59 };
            let selected = i == self.prefs.studio.language;
            self.btn(
                d,
                5750 + i,
                Rect(x, y, x + w, y + h),
                "",
                if selected { ACTIVE } else { PANEL },
            );
            radio(d, x + 26, y + h / 2, selected);
            label(
                d,
                Rect(x + 53, y, x + w - 20, y + h),
                name,
                18,
                if selected { SKY } else { TEXT },
                false,
            );
        }
    }
}
