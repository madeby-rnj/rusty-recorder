use super::*;
use scene::mix;
const BG: u32 = 0x080809;
const PANEL: u32 = 0x19191d;
const BTN: u32 = 0x27272a;
const BLUE: u32 = 0x0784f5;
const ACTIVE: u32 = 0x13283d;
const SKY: u32 = 0x61b3ff;
const TEXT: u32 = 0xf5f5f7;
const DIM: u32 = 0xa1a4af;
const RED: u32 = 0xff394a;
use canvas::Canvas;
unsafe fn fill(d: &Canvas, r: Rect, c: u32) {
    d.box_at(r, c, 0)
}
unsafe fn round(d: &Canvas, r: Rect, c: u32, k: i32) {
    d.box_at(r, c, k)
}
unsafe fn label(d: &Canvas, r: Rect, t: &str, size: i32, c: u32, center: bool) {
    d.text(r, t, size, c, center)
}
unsafe fn image(d: &Canvas, r: Rect, p: &[u32], w: i32, h: i32, k: i32) {
    d.bitmap(r, p, w, h, k)
}
unsafe fn cursor(d: &Canvas, x: i32, y: i32, k: usize) {
    let c = [
        0xffffff, 0x16161a, 0x9da2b3, 0x16161a, BLUE, 0xff705a, BLUE, 0x9960ff,
    ][k];
    if k % 4 == 2 {
        d.circle(x as f32, y as f32, 11., TEXT, 0.);
        d.circle(x as f32, y as f32, 9.6, c, 0.);
        return;
    }
    let path = if k % 4 == 3 {
        vec![(-10., -12.), (14., 0.), (2., 3.), (-3., 14.), (-10., -12.)]
    } else {
        vec![
            (-9., -13.),
            (10., 4.),
            (2., 4.),
            (7., 13.),
            (2., 15.),
            (-3., 6.),
            (-9., 12.),
            (-9., -13.),
        ]
    };
    let points: Vec<_> = path
        .iter()
        .map(|(a, b)| (a + x as f32, b + y as f32))
        .collect();
    d.polygon(&points, c);
    d.stroke(&points, 1.65, if k == 0 { 0x040406 } else { TEXT });
}
fn time(i: usize) -> String {
    format!(
        "{:02}:{:02}.{:02}",
        i / FPS / 60,
        i / FPS % 60,
        i % FPS * 100 / FPS
    )
}
impl App {
    unsafe fn btn(&mut self, d: &Canvas, id: usize, r: Rect, t: &str, c: u32) {
        self.buttons.push((r, id));
        let hover = if id < 30 {
            self.glows[id]
        } else {
            (self.hover == id) as i32 as f32
        };
        round(d, r, mix(c, 0xffffff, 0.09 * hover), 10);
        if id == 21 {
            let x = (r.0 + r.2) as f32 / 2.;
            let y = (r.1 + r.3) as f32 / 2.;
            let pts = [
                (x - 6., y - 8.),
                (x + 8., y + 1.),
                (x + 2., y + 2.),
                (x + 6., y + 8.),
                (x + 3., y + 10.),
                (x - 1., y + 4.),
                (x - 4., y + 8.),
                (x - 6., y - 8.),
            ];
            if self.tab == 1 {
                d.polygon(&pts, SKY);
            }
            d.stroke(&pts, 1.2, if self.tab == 1 { SKY } else { TEXT });
            return;
        }
        if (71..=74).contains(&id) {
            let x = (r.0 + r.2) as f32 / 2.;
            let y = (r.1 + r.3) as f32 / 2.;
            let col = if c == ACTIVE { SKY } else { DIM };
            if id == 74 {
                for i in 0..8 {
                    let (a, b) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    d.stroke(
                        &[(x + a * 6., y + b * 6.), (x + a * 13., y + b * 13.)],
                        2.,
                        col,
                    );
                }
                return;
            }
            d.circle(x, y, 11., col, if id == 72 { 0. } else { 1.5 });
            if id == 73 {
                d.circle(x, y, 5., col, 1.5);
            }
            return;
        }

        label(
            d,
            r,
            t,
            if t.starts_with('@') {
                if id < 4 {
                    14
                } else {
                    18
                }
            } else {
                14
            },
            if c == ACTIVE || c == 0x091e32 {
                SKY
            } else {
                TEXT
            },
            true,
        );
    }
    unsafe fn slider(&mut self, d: &Canvas, id: usize, y: i32, name: &str, v: usize, max: usize) {
        label(d, Rect(92, y, 270, y + 25), name, 15, TEXT, false);
        label(
            d,
            Rect(309, y, 370, y + 25),
            &format!("{v}%"),
            14,
            DIM,
            true,
        );
        let x = 92 + (268 * v / max) as i32;
        self.buttons.push((Rect(84, y + 23, 369, y + 58), id));
        round(d, Rect(92, y + 34, 360, y + 46), BTN, 7);
        round(
            d,
            Rect(92, y + 34, x.max(105), y + 46),
            if self.hover == id { SKY } else { BLUE },
            7,
        );
        let k = if self.drag == id { 10 } else { 8 };
        let x = x.clamp(100, 352);
        d.circle(x as f32, (y + 40) as f32, k as f32, TEXT, 0.);
    }
    unsafe fn toggle(&mut self, d: &Canvas, id: usize, y: i32, t: &str, on: bool) {
        label(d, Rect(92, y, 311, y + 30), t, 15, TEXT, false);
        self.buttons.push((Rect(90, y, 360, y + 30), id));
        round(
            d,
            Rect(318, y + 4, 360, y + 26),
            if on { BLUE } else { BTN },
            11,
        );
        let x = 330. + 18. * self.switches[id - 25];
        d.circle(x, (y + 15) as f32, 9., TEXT, 0.);
    }
    unsafe fn settings(&mut self, d: &Canvas) {
        for (i, name) in ["General", "Recording", "Motion", "Shortcuts"]
            .iter()
            .enumerate()
        {
            let x = 92 + (i % 2) as i32 * 137;
            let y = 140 + (i / 2) as i32 * 43;
            self.btn(
                d,
                5001 + i,
                Rect(x, y, x + 131, y + 36),
                name,
                if self.section == i { ACTIVE } else { BTN },
            );
        }
        self.btn(
            d,
            5015,
            Rect(234, 87, 360, 123),
            "About / Updates",
            if self.section == 4 { ACTIVE } else { BTN },
        );
        let title = [
            "Storage",
            "Recording",
            "Motion",
            "Shortcuts",
            "About and updates",
        ][self.section];
        label(d, Rect(92, 243, 360, 275), title, 17, TEXT, false);
        match self.section {
            4 => {
                let ready = updates::OFFICIAL.is_some();
                label(
                    d,
                    Rect(92, 277, 360, 303),
                    &format!("Installed version   {}", updates::VERSION),
                    15,
                    TEXT,
                    false,
                );
                self.btn(d, 5016, Rect(92, 311, 360, 347), "Check for updates", BLUE);
                let msg = if !self.updates.status.is_empty() {
                    self.updates.status
                } else if ready {
                    "Manual check available"
                } else {
                    "Official repository not set."
                };
                label(d, Rect(92, 350, 360, 379), msg, 14, SKY, false);
                let auto = if ready && self.prefs.automatic {
                    "Check on startup   ·   On"
                } else {
                    "Check on startup   ·   Off"
                };
                for (id, y, t) in [
                    (5017, 384, auto),
                    (5018, 488, "Release notes"),
                    (5019, 532, "View source on GitHub"),
                ] {
                    let r = Rect(92, y, 360, y + 36);
                    if ready {
                        self.btn(d, id, r, t, BTN)
                    } else {
                        self.buttons.push((r, id));
                        round(d, r, BTN, 8);
                        label(d, r, t, 14, DIM, true);
                    }
                }
                label(
                    d,
                    Rect(92, 425, 360, 449),
                    "Checks release tags on GitHub.",
                    14,
                    DIM,
                    false,
                );
                label(
                    d,
                    Rect(92, 449, 360, 473),
                    "No automatic downloads.",
                    14,
                    DIM,
                    false,
                );
                let ink = if ready { TEXT } else { DIM };
                d.circle(124., 550., 10., ink, 0.);
                d.polygon(
                    &[
                        (118., 545.),
                        (122., 546.),
                        (126., 546.),
                        (130., 545.),
                        (130., 549.),
                        (131., 551.),
                        (129., 554.),
                        (126., 555.),
                        (127., 560.),
                        (121., 560.),
                        (122., 555.),
                        (119., 554.),
                        (117., 551.),
                        (118., 549.),
                    ],
                    BTN,
                );
                d.stroke(&[(116., 554.), (118., 556.), (122., 557.)], 1.4, BTN);
                if ready
                    && self.updates.available.is_some()
                    && !self.updates.notice
                    && self.recording.is_none()
                {
                    self.btn(d, 5020, Rect(92, 578, 360, 614), "Download now", BLUE);
                } else {
                    let r = Rect(92, 578, 360, 614);
                    round(d, r, BTN, 8);
                    label(d, r, "Download now", 14, DIM, true);
                }
            }
            0 => {
                label(
                    d,
                    Rect(92, 283, 360, 310),
                    "Original recordings folder",
                    15,
                    DIM,
                    false,
                );
                let path = self.prefs.folder.display().to_string();
                let chars: Vec<_> = path.chars().collect();
                let limit = ((d.sx / d.unit * 30.) as usize).max(27);
                let mut lines = Vec::new();
                let mut rest = chars.as_slice();
                while !rest.is_empty() {
                    let mut end = rest.len().min(limit);
                    if end < rest.len() {
                        if let Some(k) = rest[..end].iter().rposition(|c| *c == '\\') {
                            if k >= 6 {
                                end = k + 1
                            }
                        }
                    }
                    lines.push(rest[..end].iter().collect::<String>());
                    rest = &rest[end..];
                }
                if lines.len() > 7 {
                    lines.splice(3..lines.len() - 3, ["…".into()]);
                }
                for (j, row) in lines.iter().enumerate() {
                    let y = 316 + j as i32 * 21;
                    label(d, Rect(92, y, 364, y + 21), row, 13, TEXT, false);
                }
                if path.is_empty() {
                    label(
                        d,
                        Rect(92, 316, 364, 343),
                        "Choose a writable folder",
                        14,
                        RED,
                        false,
                    );
                }
                self.btn(d, 5005, Rect(92, 474, 219, 512), "Open folder", BTN);
                self.btn(d, 5006, Rect(226, 474, 360, 512), "Change folder", BLUE);
                label(
                    d,
                    Rect(92, 531, 365, 557),
                    "New takes save here on Stop.",
                    14,
                    DIM,
                    false,
                );
                label(
                    d,
                    Rect(92, 557, 365, 583),
                    "Existing files stay where they are.",
                    14,
                    DIM,
                    false,
                );
                label(
                    d,
                    Rect(92, 583, 365, 609),
                    if self.prefs.export_folder.is_some() {
                        "Exports use a separate folder."
                    } else {
                        "Exports follow this folder."
                    },
                    14,
                    DIM,
                    false,
                );
            }
            1 => {
                label(
                    d,
                    Rect(92, 292, 360, 318),
                    "Recording quality",
                    15,
                    TEXT,
                    false,
                );
                for (i, (id, preset, title)) in [
                    (5007, Preset::Full60, "1080p   /   60 fps"),
                    (5008, Preset::Full30, "1080p   /   30 fps"),
                    (5013, Preset::Hd30, "720p   /   30 fps"),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 331 + 46 * i as i32;
                    self.btn(
                        d,
                        id,
                        Rect(92, y, 360, y + 38),
                        title,
                        if self.prefs.preset == preset {
                            ACTIVE
                        } else {
                            BTN
                        },
                    );
                }
                label(
                    d,
                    Rect(92, 475, 360, 505),
                    "New size starts on the next take.",
                    14,
                    DIM,
                    false,
                );
                label(
                    d,
                    Rect(92, 507, 360, 537),
                    "Choose audio in the mini bar",
                    14,
                    DIM,
                    false,
                );
            }
            2 => {
                for (i, (name, value)) in [
                    ("Zoom on click", !self.prefs.no_auto),
                    ("Cinematic by default", self.prefs.slow),
                    ("Smooth cursor", !self.prefs.smooth_off),
                ]
                .iter()
                .enumerate()
                {
                    let y = 295 + i as i32 * 61;
                    label(d, Rect(92, y, 291, y + 36), name, 14, TEXT, false);
                    self.btn(
                        d,
                        5009 + i,
                        Rect(296, y, 360, y + 36),
                        if *value { "On" } else { "Off" },
                        if *value { ACTIVE } else { BTN },
                    );
                }
                label(
                    d,
                    Rect(92, 494, 360, 520),
                    "Applies to new takes and zooms.",
                    14,
                    DIM,
                    false,
                );
                label(
                    d,
                    Rect(92, 523, 360, 550),
                    "Pointer motion never steers zoom.",
                    14,
                    DIM,
                    false,
                );
            }
            _ => {
                self.btn(
                    d,
                    5012,
                    Rect(92, 291, 360, 329),
                    if self.prefs.shortcuts_off {
                        "Editor shortcuts off"
                    } else {
                        "Editor shortcuts on"
                    },
                    if self.prefs.shortcuts_off {
                        BTN
                    } else {
                        ACTIVE
                    },
                );
                for (i, (key, action)) in [
                    ("Space", "Play / pause"),
                    ("←   →", "Step one frame"),
                    ("Home", "Rewind"),
                    ("Delete", "Delete selected zoom"),
                    ("Esc", "Stop in editor"),
                    ("Ctrl Shift F8", "Stop globally *"),
                ]
                .iter()
                .enumerate()
                {
                    let y = 346 + i as i32 * 39;
                    label(d, Rect(92, y, 199, y + 30), key, 14, SKY, false);
                    label(d, Rect(194, y, 366, y + 30), action, 14, TEXT, false);
                }
                label(
                    d,
                    Rect(92, 592, 367, 617),
                    "* When available during capture",
                    13,
                    DIM,
                    false,
                );
            }
        }
    }
    unsafe fn zoom_panel(&mut self, d: &Canvas) {
        let Some(z) = self.clip.zooms.get(self.selected).cloned() else {
            label(
                d,
                Rect(92, 174, 360, 209),
                "No zoom selected",
                17,
                TEXT,
                false,
            );
            label(
                d,
                Rect(92, 220, 360, 249),
                "Record a click or add a zoom",
                14,
                DIM,
                false,
            );
            label(
                d,
                Rect(92, 249, 360, 277),
                "at the playhead.",
                14,
                DIM,
                false,
            );
            if !self.clip.frames.is_empty() {
                self.btn(d, 10, Rect(92, 302, 360, 342), "+ Add zoom", BLUE);
            }
            return;
        };
        label(
            d,
            Rect(92, 128, 360, 154),
            &format!("{}   –   {}", time(z.start), time(z.end())),
            14,
            SKY,
            false,
        );
        label(d, Rect(92, 167, 360, 193), "Mode", 15, TEXT, false);
        for j in 0..2 {
            let x = 92 + j * 137;
            self.btn(
                d,
                11 + j as usize,
                Rect(x, 197, x + 131, 230),
                if j == 0 { "Auto" } else { "Manual" },
                if z.manual.is_some() == (j == 1) {
                    ACTIVE
                } else {
                    BTN
                },
            );
        }
        label(
            d,
            Rect(92, 233, 366, 259),
            if z.manual.is_some() {
                "Click preview to set focus"
            } else {
                "Locked to recorded click"
            },
            13,
            DIM,
            false,
        );
        label(d, Rect(92, 269, 360, 293), "Magnification", 15, TEXT, false);
        for (j, &factor) in AMOUNTS.iter().enumerate() {
            let x = 92 + (j % 3) as i32 * 91;
            let y = 300 + (j / 3) as i32 * 40;
            self.btn(
                d,
                34 + j,
                Rect(x, y, x + 85, y + 34),
                &format!("{factor}×"),
                if factor == z.factor { ACTIVE } else { BTN },
            );
        }
        label(d, Rect(92, 393, 360, 419), "Preset", 15, TEXT, false);
        for j in 0..2 {
            let x = 92 + j * 137;
            self.btn(
                d,
                13 + j as usize,
                Rect(x, 427, x + 131, 461),
                if j == 0 { "Focused" } else { "Cinematic" },
                if z.cinematic == (j == 1) { ACTIVE } else { BTN },
            );
        }
        label(
            d,
            Rect(92, 479, 360, 507),
            "Drag the ends to adjust timing.",
            13,
            DIM,
            false,
        );
        self.btn(d, 9, Rect(92, 538, 360, 575), "Delete Zoom", BTN);
        self.btn(d, 15, Rect(92, 585, 360, 622), "Clear All Zooms", 0x501827);
    }

    unsafe fn panel(&mut self, d: &Canvas) {
        round(d, Rect(66, 71, 382, 651), PANEL, 26);
        for (k, icon) in ["@\u{eb9f}", "@\u{e7c9}", "@\u{e71e}"].iter().enumerate() {
            let y = 85 + k as i32 * 49;
            self.btn(
                d,
                20 + k,
                Rect(16, y, 52, y + 38),
                icon,
                if self.tab == k { 0x091e32 } else { BG },
            );
        }
        label(
            d,
            Rect(92, 87, 280, 122),
            [
                "Scene",
                "Cursor",
                "Zoom",
                "Settings",
                "Ratio",
                "Crop",
                "Export sizes",
                "Export",
            ][self.tab],
            19,
            TEXT,
            false,
        );
        self.btn(
            d,
            5000,
            Rect(16, 590, 52, 628),
            "@\u{e713}",
            if self.tab == 3 { ACTIVE } else { BG },
        );
        if self.tab < 2 {
            self.btn(d, 28, Rect(299, 88, 360, 120), "Reset", BTN);
        }
        match self.tab {
            0 => {
                for k in 0..2 {
                    let x = 92 + k as i32 * 137;
                    self.btn(
                        d,
                        80 + k,
                        Rect(x, 144, x + 131, 179),
                        ["Wallpapers", "Colors"][k],
                        if self.paper_tab == k { ACTIVE } else { BTN },
                    );
                }
                for k in 0..20 {
                    let x = 92 + (k % 5) as i32 * 55;
                    let y = 193 + (k / 5) as i32 * 48;
                    let r = Rect(x, y, x + 48, y + 40);
                    self.buttons.push((r, 40 + k));
                    if self.clip.scene.id == k + self.paper_tab * 20 || self.hover == 40 + k {
                        round(
                            d,
                            Rect(x - 3, y - 3, x + 51, y + 43),
                            if self.clip.scene.id == k + self.paper_tab * 20 {
                                BLUE
                            } else {
                                DIM
                            },
                            10,
                        );
                    }
                    if self.paper_tab == 0 {
                        image(d, r, &self.thumbs[k], 96, 72, 8);
                    } else {
                        round(d, r, scene::PALETTE[k][1], 8);
                    }
                }
                self.slider(d, 30, 399, "Padding", self.clip.scene.pad, 36);
                self.slider(d, 31, 476, "Blur", self.clip.scene.blur, 100);
                self.slider(d, 32, 553, "Shadow", self.clip.scene.shadow, 100);
            }
            1 => {
                self.toggle(d, 25, 141, "Show cursor", self.clip.scene.visible);
                for k in 0..8 {
                    let x = 92 + (k % 4) as i32 * 69;
                    let y = 188 + (k / 4) as i32 * 69;
                    let c = if self.clip.scene.cursor == k {
                        ACTIVE
                    } else {
                        BTN
                    };
                    self.btn(d, 60 + k, Rect(x, y, x + 61, y + 61), "", c);
                    cursor(d, x + 30, y + 30, k);
                }
                self.slider(d, 33, 335, "Cursor size", self.clip.scene.size, 100);
                label(d, Rect(92, 410, 342, 440), "Click effects", 16, TEXT, false);
                let names =
                    std::array::from_fn::<_, 5, _>(|k| IconButtons::name(70 + k, false).unwrap());
                for (k, t) in names.iter().enumerate() {
                    let x = 92 + k as i32 * 55;
                    self.btn(
                        d,
                        70 + k,
                        Rect(x, 448, x + 48, 495),
                        t,
                        if self.clip.scene.effect == k {
                            ACTIVE
                        } else {
                            BTN
                        },
                    );
                }
                let effect = if (70..=74).contains(&self.hover) {
                    self.hover - 70
                } else {
                    self.clip.scene.effect
                };
                label(d, Rect(92, 498, 360, 530), names[effect], 14, SKY, true);
                self.toggle(d, 26, 536, "Scale on click", self.clip.scene.pulse);
                self.toggle(d, 27, 584, "Hide when idle", self.clip.scene.hide);
            }
            2 => self.zoom_panel(d),
            4 => {
                let (w, h) = self.clip.output();
                for (k, title) in ["Width", "Height"].iter().enumerate() {
                    let x = 92 + 137 * k as i32;
                    label(d, Rect(x, 128, x + 131, 155), title, 14, DIM, false);
                    let input = self.dimension.filter(|(axis, _)| *axis == k);
                    let t = match input {
                        Some((_, 0)) => "Type pixels".into(),
                        Some((_, v)) => format!("{v}|"),
                        None => [w, h][k].to_string(),
                    };
                    self.btn(
                        d,
                        5103 + k,
                        Rect(x, 158, x + 131, 198),
                        &t,
                        if input.is_some() { ACTIVE } else { BTN },
                    );
                }
                for (k, (name, _, _)) in RATIOS.iter().enumerate() {
                    let x = 92 + (k % 3) as i32 * 91;
                    let y = 221 + (k / 3) as i32 * 54;
                    self.btn(
                        d,
                        5110 + k,
                        Rect(x, y, x + 85, y + 46),
                        name,
                        if self.clip.framing.output == Output::Ratio(k) {
                            ACTIVE
                        } else {
                            BTN
                        },
                    );
                }
                self.btn(d, 5102, Rect(92, 456, 360, 499), "Social export sizes", BTN);
                label(
                    d,
                    Rect(92, 514, 360, 548),
                    "Auto follows the cropped source.",
                    14,
                    DIM,
                    false,
                );
                label(
                    d,
                    Rect(92, 550, 360, 580),
                    "Press Enter to apply a size.",
                    14,
                    DIM,
                    false,
                );
            }
            5 => {
                self.btn(d, 5105, Rect(292, 88, 360, 121), "Reset", BTN);
                for (k, name) in ["Left", "Top", "Right", "Bottom"].iter().enumerate() {
                    self.slider(
                        d,
                        5106 + k,
                        153 + k as i32 * 87,
                        name,
                        self.clip.framing.crop[k],
                        45,
                    );
                }
                let area = self.clip.source();
                label(
                    d,
                    Rect(92, 510, 360, 547),
                    &format!("Source   {} × {} px", area.w, area.h),
                    15,
                    SKY,
                    false,
                );
                self.btn(
                    d,
                    5140,
                    Rect(92, 553, 360, 592),
                    if self.reposition {
                        "Reposition • Drag picture"
                    } else {
                        "Reposition"
                    },
                    if self.reposition { ACTIVE } else { BTN },
                );
                self.btn(d, 5141, Rect(92, 600, 360, 637), "Reset position", BTN);
            }
            6 => {
                for (k, (name, w, h)) in SOCIAL.iter().enumerate() {
                    let y = 136 + k as i32 * 55;
                    self.btn(
                        d,
                        5130 + k,
                        Rect(86, y, 364, y + 46),
                        "",
                        if self.clip.framing.output == Output::Social(k) {
                            ACTIVE
                        } else {
                            BTN
                        },
                    );
                    label(d, Rect(96, y, 248, y + 46), name, 14, TEXT, false);
                    label(
                        d,
                        Rect(245, y, 360, y + 46),
                        &format!("{w} × {h}"),
                        13,
                        DIM,
                        true,
                    );
                }
                self.btn(d, 5100, Rect(92, 588, 360, 629), "Back to Ratio", BTN);
            }
            7 => {
                let opts = self.options;
                let (w, h) = opts.dims(&self.clip);
                let fps = opts.fps(&self.clip);
                for (k, t) in ["MP4", "GIF"].iter().enumerate() {
                    let x = 92 + 137 * k as i32;
                    self.btn(
                        d,
                        5200 + k,
                        Rect(x, 133, x + 131, 171),
                        t,
                        if opts.gif == (k == 1) { ACTIVE } else { BTN },
                    );
                }
                for (k, (name, _, _)) in SIZES.iter().enumerate() {
                    let x = 92 + (k % 2) as i32 * 137;
                    let y = 183 + (k / 2) as i32 * 39;
                    let (a, b) = Options { size: k, ..opts }.dims(&self.clip);
                    self.btn(
                        d,
                        5202 + k,
                        Rect(x, y, x + 131, y + 35),
                        if k == 0 { "Current" } else { name },
                        if k == opts.size { ACTIVE } else { BTN },
                    );
                    if k == opts.size {
                        label(
                            d,
                            Rect(228, 260, 368, 298),
                            &format!("{a} × {b}"),
                            14,
                            SKY,
                            true,
                        );
                    }
                }
                label(d, Rect(92, 300, 360, 324), "Frame rate", 14, TEXT, false);
                for (k, t) in ["Auto", "24", "30", "60"].iter().enumerate() {
                    let x = 92 + k as i32 * 68;
                    self.btn(
                        d,
                        5207 + k,
                        Rect(x, 326, x + 64, 359),
                        t,
                        if opts.rate == k { ACTIVE } else { BTN },
                    );
                }
                label(
                    d,
                    Rect(92, 362, 360, 385),
                    &format!("{w} × {h}   /   {fps} fps"),
                    15,
                    SKY,
                    false,
                );
                let src = self.clip.source();
                let warning = opts.warning(&self.clip);

                let dst = self.clip.destination();
                let up = dst.w * w / self.clip.output().0 > src.w
                    || dst.h * h / self.clip.output().1 > src.h;
                let repeat = fps > FPS / self.clip.preset.step();
                let note = if !warning.is_empty() {
                    warning
                } else if up && repeat {
                    "Upscaled • Repeated frames"
                } else if up {
                    "Upscaled from source"
                } else if repeat {
                    "Includes repeated frames"
                } else if opts.gif {
                    "256 colors • Silent GIF"
                } else if self.clip.audio.audible() {
                    "Local MP4 • AAC audio"
                } else {
                    "Local video • No audio"
                };
                label(d, Rect(92, 385, 360, 409), note, 13, DIM, false);
                label(
                    d,
                    Rect(92, 412, 360, 439),
                    if self.prefs.export_folder.is_some() {
                        "Export folder"
                    } else {
                        "Export folder • Same as recordings"
                    },
                    14,
                    TEXT,
                    false,
                );
                self.btn(d, 5213, Rect(92, 535, 221, 570), "Change folder", BTN);
                self.btn(d, 5214, Rect(226, 535, 360, 570), "Use recordings", BTN);
                let ready = warning.is_empty()
                    && !self.export.pending()
                    && !self.clip.frames.is_empty()
                    && self.recording.is_none();
                self.btn(
                    d,
                    if self.export.pending() { 5216 } else { 5212 },
                    Rect(92, 578, 360, 626),
                    if self.export.pending() {
                        "Cancel export"
                    } else if self.clip.frames.is_empty() {
                        "Record a take first"
                    } else {
                        "Save to device"
                    },
                    if ready { BLUE } else { BTN },
                );
            }
            _ => self.settings(d),
        }
    }
    pub unsafe fn draw(&mut self, h: Handle) {
        let screen = GetDC(h);
        let (_, _, width, height) = viewport(h);
        let dc = buffer(screen, width, height);
        let Some(mut canvas) = self.canvas.take().or_else(|| Canvas::new()) else {
            ReleaseDC(h, screen);
            return;
        };
        if dc == 0 || !canvas.begin(dc, width, height) {
            ReleaseDC(h, screen);
            return;
        }
        let d = &canvas;
        self.buttons.clear();
        fill(d, Rect(0, 0, WIDTH, HEIGHT), BG);
        let (width, height) = self.clip.preset.dims();
        let rec = self.recording.is_some();
        let count = self.clip.frames.len();
        fill(d, Rect(0, 56, WIDTH, 57), 0x252529);
        label(d, Rect(52, 0, 174, 56), "Rusty Recorder", 15, TEXT, false);
        label(d, Rect(172, 0, 188, 56), "/", 18, 0x575962, true);
        self.btn(d, 2, Rect(192, 11, 224, 45), "@\u{e76b}", BG);
        let name = self
            .sources
            .get(self.source)
            .map(|s| s.name.as_str())
            .unwrap_or("Choose source in Mini bar");
        label(d, Rect(231, 0, 492, 56), name, 14, TEXT, false);
        self.btn(d, 3, Rect(496, 11, 528, 45), "@\u{e76c}", BG);
        self.btn(d, 1, Rect(537, 11, 571, 45), "@\u{e72c}", BG);
        for (k, enabled) in [!self.history.undo.is_empty(), !self.history.redo.is_empty()]
            .into_iter()
            .enumerate()
        {
            let x = 584 + k as i32 * 43;
            let r = Rect(x, 10, x + 39, 46);
            let id = 93 + k;
            self.buttons.push((r, id));
            if self.hover == id {
                round(d, r, BTN, 8);
            }
            label(
                d,
                r,
                if k == 0 { "@\u{e7a7}" } else { "@\u{e7a6}" },
                18,
                if enabled && !rec { TEXT } else { 0x55555a },
                true,
            );
        }
        self.btn(d, 95, Rect(674, 11, 760, 45), "Mini bar", PANEL);
        label(
            d,
            Rect(816, 0, 932, 56),
            if rec {
                "RECORDING"
            } else if self.prefs.preset == Preset::Hd30 {
                "1280 × 720"
            } else {
                "1920 × 1080"
            },
            14,
            if rec { RED } else { DIM },
            true,
        );
        self.btn(
            d,
            29,
            Rect(935, 11, 1011, 45),
            if self.prefs.preset.step() == 2 {
                "30 fps"
            } else {
                "60 fps"
            },
            PANEL,
        );
        self.btn(
            d,
            4,
            Rect(1026, 10, 1128, 46),
            if self.countdown.is_some() {
                "    Cancel"
            } else if rec {
                "    Stop"
            } else {
                "    Record"
            },
            if rec { 0x501827 } else { BTN },
        );
        if rec {
            round(d, Rect(1049, 24, 1057, 32), RED, 2)
        } else {
            d.circle(1049., 28., 4.3, 0xff485e, 0.)
        }
        self.btn(
            d,
            6,
            Rect(1139, 10, 1268, 46),
            if self.export.pending() {
                "Exporting…"
            } else {
                "     Export"
            },
            BLUE,
        );
        if !self.export.pending() {
            label(d, Rect(1149, 10, 1175, 46), "@\u{e74e}", 14, TEXT, true);
        }
        for (j, icon) in [
            "@\u{e921}",
            if IsZoomed(h) != 0 {
                "@\u{e923}"
            } else {
                "@\u{e922}"
            },
            "@\u{e8bb}",
        ]
        .iter()
        .enumerate()
        {
            let x = 1296 + j as i32 * 48;
            let r = Rect(x, 0, x + 48, 56);
            self.buttons.push((r, 90 + j));
            if self.hover == 90 + j {
                fill(d, r, if j == 2 { 0xc63140 } else { BTN });
            }
            label(d, r, icon, 12, TEXT, true);
        }
        self.panel(d);
        let (ow, oh) = self.clip.output();
        self.btn(
            d,
            5100,
            Rect(680, 65, 770, 99),
            "Ratio",
            if self.tab == 4 { ACTIVE } else { BTN },
        );
        label(
            d,
            Rect(777, 65, 1035, 99),
            &format!(
                "{}    /    {ow} × {oh}",
                match self.clip.framing.output {
                    Output::Ratio(i) => RATIOS[i].0,
                    Output::Social(i) => SOCIAL[i].0,
                    _ => "Custom",
                }
            ),
            14,
            DIM,
            true,
        );
        self.btn(
            d,
            5101,
            Rect(1042, 65, 1132, 99),
            "Crop",
            if self.tab == 5 { ACTIVE } else { BTN },
        );
        if count > 0 && !rec {
            for (id, x, w, t) in [
                (5500, 409, 70, "Set In"),
                (5501, 485, 78, "Set Out"),
                (5502, 569, 101, "Reset trim"),
            ] {
                self.btn(d, id, Rect(x, 65, x + w, 99), t, BTN);
            }
            for i in 0..2 {
                if self.clip.audio.present(i) {
                    let x = 1144 + i as i32 * 138;
                    let on = self.clip.audio.enabled(i);
                    let label = format!(
                        "{}  {}",
                        if i == 0 { "System" } else { "Mic" },
                        if on { "On" } else { "Off" }
                    );
                    self.btn(
                        d,
                        5503 + i,
                        Rect(x, 65, x + 132, 99),
                        &label,
                        if on { ACTIVE } else { BTN },
                    );
                }
            }
        }
        let ratio = ow as f32 / oh as f32;
        let pw = (972f32).min(476. * ratio * d.sy / d.sx);
        let ph = pw / ratio * d.sx / d.sy;
        let (a, b) = ((pw / 2.).round() as i32, (ph / 2.).round() as i32);
        let preview = Rect(906 - a, 345 - b, 906 + a, 345 + b);
        self.bounds = preview;
        if count > 0 {
            let tick = self.clip.sample_at(self.at);
            if self.preview.as_ref().map(|p| p.0) != Some(tick) {
                self.preview = self.clip.render(tick).ok().map(|p| (tick, p));
            }
            if let Some((_, pixels)) = &self.preview {
                image(d, preview, pixels, ow as i32, oh as i32, 5);
            } else {
                self.status = "Unable to read recording cache".into();
            }
        } else {
            image(
                d,
                preview,
                &self.clip.scene.bg,
                width as i32,
                height as i32,
                12,
            );
            let inset = (self.clip.scene.pad as i32).max(6);
            let dx = a * inset / 100;
            let dy = b * inset / 100;
            round(
                d,
                Rect(906 - a + dx, 345 - b + dy, 906 + a - dx, 345 + b - dy),
                0x101115,
                9,
            );
            round(d, Rect(877, 253, 935, 311), ACTIVE, 18);
            label(d, Rect(877, 253, 935, 311), "@\u{e7f4}", 26, SKY, true);
            label(
                d,
                Rect(558, 325, 1254, 366),
                "Ready to record",
                25,
                TEXT,
                true,
            );
            label(
                d,
                Rect(555, 370, 1257, 401),
                "Choose a window above and press Record.",
                15,
                DIM,
                true,
            );
        }
        if count > 0 && !rec {
            if self.tab == 5 && self.reposition {
                let dst = self.clip.destination();
                let x = |u: usize| preview.0 + (preview.2 - preview.0) * u as i32 / ow as i32;
                let y = |v: usize| preview.1 + (preview.3 - preview.1) * v as i32 / oh as i32;
                self.buttons.push((
                    Rect(x(dst.x), y(dst.y), x(dst.x + dst.w), y(dst.y + dst.h)),
                    5142,
                ));
            }
            self.btn(d, 10, Rect(505, 605, 621, 645), "+ Add zoom", BTN);
            if self.tab == 2 && self.playing.is_none() {
                if let Some(z) = self.clip.zooms.get(self.selected) {
                    if let Some((px, py)) = z.manual {
                        self.buttons.push((preview, 18));
                        let (ox, oy, scale) = self.clip.camera(self.at);
                        let (u, v) = self.clip.source().uv((px - ox) * scale, (py - oy) * scale);
                        let (x, y) = self.clip.destination().point(u, v);
                        let fx = preview.0 as f32 + x / ow as f32 * (preview.2 - preview.0) as f32;
                        let fy = preview.1 as f32 + y / oh as f32 * (preview.3 - preview.1) as f32;
                        if self.at >= z.start
                            && self.at < z.end()
                            && (0.0..=1.).contains(&u)
                            && (0.0..=1.).contains(&v)
                        {
                            d.circle(fx, fy, 10., TEXT, 1.5);
                            d.circle(fx, fy, 4., BLUE, 0.);
                        }
                    }
                }
            }
        }
        self.btn(d, 8, Rect(409, 605, 497, 645), "Rewind", BG);
        self.btn(d, 23, Rect(816, 605, 858, 645), "@\u{e892}", BG);
        self.btn(d, 24, Rect(954, 605, 996, 645), "@\u{e893}", BG);
        label(d, Rect(705, 600, 811, 650), &time(self.at), 14, SKY, true);
        label(d, Rect(1001, 600, 1107, 650), &time(count), 14, DIM, true);
        let play = Rect(882, 601, 930, 649);
        self.buttons.push((play, 5));
        d.circle(906., 625., 21., mix(TEXT, SKY, self.glows[5] * 0.35), 0.);
        if self.playing.is_some() {
            for x in [900, 908] {
                round(d, Rect(x, 618, x + 4, 632), BG, 2);
            }
        } else {
            d.polygon(&[(901., 617.), (914., 625.), (901., 633.)], BG);
        }
        if count > 0 {
            self.btn(
                d,
                22,
                Rect(1291, 606, 1416, 644),
                &format!(
                    "{}  {}",
                    self.clip.zooms.len(),
                    if self.clip.zooms.len() == 1 {
                        "zoom"
                    } else {
                        "zooms"
                    }
                ),
                PANEL,
            );
        }
        let track = self.track();
        let pos = |i: usize| track.x(i);
        if count > 0 && !rec {
            for (id, x, w, t) in [
                (5300, 1110, 43, "−"),
                (5301, 1158, 65, "Fit"),
                (5302, 1228, 43, "+"),
            ] {
                self.btn(d, id, Rect(x, 606, x + w, 644), t, BTN);
            }
        }
        let strip = Rect(24, 700, 1416, 760);
        self.buttons.push((Rect(24, 658, 1416, 810), 7));
        if let Some(bar) = track.bar() {
            round(d, Rect(24, 652, 1416, 661), BTN, 4);
            round(
                d,
                bar,
                if self.drag == 5303 || self.hover == 5303 {
                    SKY
                } else {
                    DIM
                },
                4,
            );
            self.buttons.push((Rect(24, 646, 1416, 668), 5303));
        }
        round(d, strip, if count == 0 { PANEL } else { 0x405575 }, 10);
        if count > 0 {
            for j in 0..16 {
                let edge = Track::LEFT + (Track::RIGHT - Track::LEFT) * j / 16;
                let x = edge + 2;
                let tick = track.tick(edge);
                let slot = &mut self.filmstrip[j as usize];
                if slot.as_ref().map(|p| p.0) != Some(tick) {
                    *slot = self.clip.frames.thumbnail(tick).ok().map(|p| (tick, p));
                }
                if let Some((_, thumb)) = slot {
                    image(d, Rect(x, 702, (x + 86).min(1414), 758), thumb, 192, 108, 5);
                }
            }
            if self.clip.trim != Default::default() {
                for (tick, edge) in [(self.clip.trim.0, "IN"), (self.clip.end_tick(), "OUT")] {
                    let x = pos(tick);
                    if (Track::LEFT..=Track::RIGHT).contains(&x) {
                        fill(d, Rect(x - 1, 700, x + 2, 760), SKY);
                        let l = if edge == "IN" { x } else { x - 42 };
                        round(d, Rect(l, 700, l + 42, 722), ACTIVE, 4);
                        label(d, Rect(l, 700, l + 42, 722), edge, 12, TEXT, true);
                    }
                }
            }
            let step = track.ruler();
            let first = track.tick(Track::LEFT) / step * step;
            let last = track.tick(Track::RIGHT);
            for j in (first..=last).step_by(step) {
                let x = pos(j);
                if !(Track::LEFT..=Track::RIGHT - 46).contains(&x) {
                    continue;
                }
                fill(d, Rect(x, 687, x + 1, 696), DIM);
                label(
                    d,
                    Rect(x + 5, 671, x + 54, 694),
                    &if j % FPS == 0 {
                        format!("{}s", j / FPS)
                    } else {
                        format!("{:.2}s", j as f32 / FPS as f32)
                    },
                    13,
                    DIM,
                    false,
                );
            }
            for (k, z) in self.clip.zooms.iter().enumerate() {
                let x = pos(z.start);
                let r = pos(z.end());
                if r <= Track::LEFT || x >= Track::RIGHT {
                    continue;
                }
                let rect = Rect(x.max(Track::LEFT), 770, r.min(Track::RIGHT), 806);
                let id = ZOOM_BASE + 3 * k;
                self.buttons.push((rect, id));
                round(d, rect, if k == self.selected { BLUE } else { 0x184d88 }, 8);
                if !rec {
                    let grip = ((r - x) / 2).clamp(1, 16);
                    let left = if k == 0 {
                        x - 8
                    } else {
                        (x - 8).max((pos(self.clip.zooms[k - 1].end()) + x + 1) / 2)
                    };
                    let right = self
                        .clip
                        .zooms
                        .get(k + 1)
                        .map_or(r + 8, |next| (r + 8).min((r + pos(next.start) + 1) / 2));
                    if x >= Track::LEFT {
                        self.buttons.push((Rect(left, 765, x + grip, 811), id + 1));
                    }
                    if r <= Track::RIGHT {
                        self.buttons.push((Rect(r - grip, 765, right, 811), id + 2));
                    }
                    for (edge, u) in [(x, x + grip / 2), (r, r - grip / 2)] {
                        if !(Track::LEFT..=Track::RIGHT).contains(&edge) {
                            continue;
                        }
                        round(
                            d,
                            Rect(u - 1, 778, u + 1, 798),
                            if k == self.selected { TEXT } else { DIM },
                            1,
                        );
                    }
                }
                if rect.2 - rect.0 > 65 {
                    label(d, rect, &format!("{}×", z.factor), 14, TEXT, true);
                }
            }
            let x = pos(self.at);
            if (Track::LEFT..=Track::RIGHT).contains(&x) {
                fill(d, Rect(x, 674, x + 2, 810), RED);
                d.circle(x as f32 + 1., 673., 7.5, RED, 0.);
            }
        } else {
            label(
                d,
                strip,
                "Your recording timeline will appear here",
                14,
                DIM,
                true,
            );
        }
        if let Some(reason) = &self.capture_error {
            round(d, Rect(420, 111, 1390, 145), 0x501827, 7);
            label(d, Rect(433, 111, 1380, 145), reason, 14, TEXT, false);
        }
        let mut notices = Vec::new();
        for (i, (name, job)) in [("Recording", &self.saving), ("Export", &self.export)]
            .into_iter()
            .enumerate()
        {
            if let Some(text) = job.label(name) {
                let x = 24 + notices.len() as i32 * 700;
                let failure = matches!(job, FileJob::Finished(Err(_), _));
                let color = if failure {
                    0xff9099
                } else if job.pending() {
                    TEXT
                } else {
                    SKY
                };
                let mut left = x;
                match job {
                    FileJob::Writing(p) => {
                        if p.motion {
                            round(d, Rect(x, 822, x + 78, 828), BTN, 3);
                            let w = (78 * p.percent / 100) as i32;
                            if w > 1 {
                                round(d, Rect(x, 822, x + w, 828), SKY, 3);
                            }
                            left += 88;
                        }
                        let info = if p.percent == 100 {
                            "Finishing…".into()
                        } else {
                            format!("{}% of frames", p.percent)
                        };
                        label(
                            d,
                            Rect(left + 168, 810, x + 548, 840),
                            &info,
                            14,
                            DIM,
                            false,
                        );
                    }
                    FileJob::Finished(Ok(_), _) => {
                        let f = x as f32;
                        d.stroke(&[(f, 825.), (f + 5., 830.), (f + 15., 819.)], 2.4, SKY);
                        left += 24;
                    }
                    _ => {}
                }
                label(d, Rect(left, 810, x + 548, 840), &text, 14, color, false);
                if !job.pending() {
                    let id = 5400 + i + if failure { 2 } else { 0 };
                    let r = Rect(x + 553, 811, x + 686, 839);
                    self.buttons.push((r, id));
                    round(d, r, if self.hover == id { ACTIVE } else { BTN }, 7);
                    label(
                        d,
                        r,
                        if failure { "Details" } else { "Open folder" },
                        14,
                        TEXT,
                        true,
                    );
                }
                notices.push(text);
            }
        }
        if notices.is_empty() && !rec && self.updates.notice {
            let message = format!(
                "Update available  {}",
                self.updates.available.as_deref().unwrap_or_default()
            );
            label(d, Rect(24, 810, 330, 840), &message, 14, SKY, false);
            self.btn(d, 5020, Rect(335, 811, 500, 839), "Download now", BLUE);
            self.btn(d, 5021, Rect(508, 811, 610, 839), "Dismiss", BTN);
            notices.push(message);
        }
        if notices.is_empty() {
            label(d, Rect(24, 810, 1390, 840), &self.status, 13, DIM, false);
        }
        self.file_status.update(h, &notices.join("    "));
        let focus = self.icons.focus_id();
        let id = if focus != 0 { focus } else { self.hover };
        if let Some(tip) = IconButtons::name(id, self.playing.is_some()) {
            if let Some((r, _)) = self.buttons.iter().find(|v| v.1 == id) {
                if focus != 0 {
                    let (l, t, r, b) = (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
                    d.stroke(&[(l, t), (r, t), (r, b), (l, b), (l, t)], 1.6, SKY);
                }
                if self.drag == 0 {
                    let x = ((r.0 + r.2) / 2 - 90).clamp(6, 1254);
                    let y = if r.1 < 65 { r.3 + 5 } else { r.1 - 39 };
                    let tip_box = Rect(x, y, x + 180, y + 34);
                    round(d, tip_box, BTN, 7);
                    label(d, tip_box, tip, 14, TEXT, true);
                }
            }
        }
        if canvas.end() {
            draw_logo(dc, canvas.sx, canvas.sy);
            self.icons.sync(
                h,
                &self.buttons,
                canvas.sx,
                canvas.sy,
                self.playing.is_some(),
                !self.history.undo.is_empty(),
                !self.history.redo.is_empty(),
                rec,
            );
            self.path_box.update(
                h,
                if self.tab == 7 {
                    Some(self.prefs.destination())
                } else {
                    None
                },
                canvas.sx,
                canvas.sy,
            );
            self.path_box.protect(screen);
            present(h, screen);
            self.canvas = Some(canvas);
        }
        ReleaseDC(h, screen);
    }
}
