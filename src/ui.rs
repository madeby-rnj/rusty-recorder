use super::*;
mod settings;
mod typography;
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
        if matches!(c, BLUE | locale::DANGER) {
            round(
                d,
                Rect(r.0 - 1, r.1 - 1, r.2 + 1, r.3 + 1),
                if c == BLUE { SKY } else { TEXT },
                11,
            );
        }
        round(d, r, locale::button_fill(c, hover), 10);
        if matches!(id, 1 | 93 | 94 | 5900 | 5901 | 5950 | 5908) {
            let x = (r.0 + r.2) as f32 / 2.;
            let y = (r.1 + r.3) as f32 / 2.;
            let ink = if id == 93 && self.history.undo.is_empty()
                || id == 94 && self.history.redo.is_empty()
                || self.recording.is_some()
            {
                DIM
            } else if self.hover == id || c == ACTIVE {
                SKY
            } else {
                TEXT
            };
            let line = |pts: &[(f32, f32)]| {
                d.stroke(
                    &pts.iter().map(|(a, b)| (x + a, y + b)).collect::<Vec<_>>(),
                    1.7,
                    ink,
                )
            };
            match id {
                5901 => {
                    line(&[(-11., -7.), (11., -7.), (11., 7.), (-11., 7.), (-11., -7.)]);
                    for a in -2..=2 {
                        for b in [-3., 0.] {
                            d.circle(x + a as f32 * 4., y + b, 0.85, ink, 0.);
                        }
                    }
                    line(&[(-5., 4.), (5., 4.)]);
                }
                5900 => {
                    d.circle(x, y, 4.5, ink, 1.7);
                    for i in 0..8 {
                        let (a, b) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                        line(&[(7. * a, 7. * b), (10. * a, 10. * b)]);
                    }
                }
                93 | 94 => {
                    let k = if id == 93 { 1. } else { -1. };
                    line(&[(-3. * k, -9.), (-9. * k, -3.), (-3. * k, 3.)]);
                    line(&[
                        (-9. * k, -3.),
                        (2. * k, -3.),
                        (6. * k, -2.),
                        (8. * k, 1.),
                        (8. * k, 5.),
                        (6. * k, 8.),
                    ]);
                }
                _ => {
                    let arc = (0..=20)
                        .map(|i| {
                            let (a, b) = (i as f32 * 0.256 - 0.85).sin_cos();
                            (8. * a, -8. * b)
                        })
                        .collect::<Vec<_>>();
                    line(&arc);
                    line(&[(-6., -10.), (-6., -5.), (-1., -5.)]);
                    if id == 5908 {
                        line(&[(-3., -2.), (3., -2.), (3., 2.), (-3., 2.), (-3., -2.)]);
                    }
                }
            }
            return;
        }
        if matches!(id,5910..=5913|6000..=6199) {
            let x = ((r.0 + r.2) / 2) as f32;
            let y = ((r.1 + r.3) / 2) as f32;
            let ink = if c == ACTIVE {
                SKY
            } else if c == BLUE || self.hover == id {
                TEXT
            } else {
                0xb3b7c4
            };
            let line = |pts: &[(f32, f32)]| {
                for p in pts.windows(2) {
                    d.stroke(
                        &[(x + p[0].0, y + p[0].1), (x + p[1].0, y + p[1].1)],
                        1.6,
                        ink,
                    );
                }
                for &(u, v) in pts {
                    d.circle(x + u, y + v, 0.8, ink, 0.);
                }
            };
            match id {
                5910 => line(&[
                    (-6., -8.),
                    (8., 0.),
                    (1., 1.),
                    (5., 7.),
                    (2., 9.),
                    (-2., 3.),
                    (-6., 7.),
                    (-6., -8.),
                ]),
                5911 => {
                    line(&[
                        (-9., 2.),
                        (2., -9.),
                        (4., -7.),
                        (6., -7.),
                        (7., -6.),
                        (7., -4.),
                        (9., -2.),
                        (-2., 9.),
                        (-4., 7.),
                        (-6., 7.),
                        (-7., 6.),
                        (-7., 4.),
                        (-9., 2.),
                    ]);
                    line(&[(-4., 4.), (4., -4.)]);
                    d.circle(x, y, 1.8, ink, 1.5);
                }
                5912 => {
                    line(&[
                        (-6., -8.),
                        (6., -8.),
                        (6., 2.),
                        (0., 8.),
                        (-6., 2.),
                        (-6., -8.),
                    ]);
                    d.circle(x, y - 2., 1.8, ink, 1.5);
                }
                5913 => {
                    line(&[
                        (-7., -7.),
                        (-7., 1.),
                        (-6., 4.5),
                        (-3.5, 7.),
                        (0., 8.),
                        (3.5, 7.),
                        (6., 4.5),
                        (7., 1.),
                        (7., -7.),
                        (3., -7.),
                        (3., 1.),
                        (2., 3.),
                        (0., 4.),
                        (-2., 3.),
                        (-3., 1.),
                        (-3., -7.),
                        (-7., -7.),
                    ]);
                    for u in [-7., 3.] {
                        line(&[(u, -3.), (u + 4., -3.)]);
                    }
                }
                _ if id % 2 == 1 => {
                    line(&[
                        (-5., -1.),
                        (5., -1.),
                        (6., 0.),
                        (6., 6.),
                        (5., 7.),
                        (-5., 7.),
                        (-6., 6.),
                        (-6., 0.),
                        (-5., -1.),
                    ]);
                    line(&[
                        (-4., -1.),
                        (-4., -4.),
                        (-3., -6.5),
                        (0., -8.),
                        (3., -6.5),
                        (4., -4.),
                        (4., if c == ACTIVE { -1. } else { -3.5 }),
                    ]);
                    line(&[(0., 2.), (0., 4.)]);
                }
                _ if id < 6004 || id >= 6104 => {
                    line(&[
                        (-9., 0.),
                        (-7., -2.5),
                        (-4., -4.5),
                        (0., -5.5),
                        (4., -4.5),
                        (7., -2.5),
                        (9., 0.),
                        (7., 2.5),
                        (4., 4.5),
                        (0., 5.5),
                        (-4., 4.5),
                        (-7., 2.5),
                        (-9., 0.),
                    ]);
                    d.circle(x, y, 2.65, ink, 1.5);
                    if c == ACTIVE {
                        line(&[(-7., 7.), (7., -7.)]);
                    }
                }
                _ => {
                    line(&[
                        (-8., -3.),
                        (-5., -3.),
                        (0., -7.),
                        (0., 7.),
                        (-5., 3.),
                        (-8., 3.),
                        (-8., -3.),
                    ]);
                    if c == ACTIVE {
                        line(&[(4., -2.), (8., 2.)]);
                        line(&[(4., 2.), (8., -2.)]);
                    } else {
                        line(&[(3., -3.), (4., 0.), (3., 3.)]);
                        line(&[(6., -5.), (8., -2.), (8., 2.), (6., 5.)]);
                    }
                }
            }
            return;
        }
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
            if c == locale::DANGER {
                locale::ON_DANGER
            } else if c == ACTIVE || c == 0x091e32 {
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
            Rect(299, y, 360, y + 25),
            &format!("{v}%"),
            14,
            DIM,
            true,
        );
        let x = if id == 31 {
            scene::blur_x(v)
        } else {
            92 + (268 * v / max) as i32
        };
        self.buttons.push((Rect(84, y + 23, 360, y + 58), id));
        round(d, Rect(92, y + 34, 360, y + 46), BTN, 7);
        if id != 31 || v > 0 {
            round(
                d,
                Rect(92, y + 34, x.max(105), y + 46),
                if self.hover == id { TEXT } else { SKY },
                7,
            );
        }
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
            if on { SKY } else { DIM },
            11,
        );
        let x = 330. + 18. * self.switches[id - 25];
        d.circle(x, (y + 15) as f32, 9., BG, 0.);
    }

    unsafe fn folder_row(&mut self, d: &Canvas, r: Rect) {
        let path = self.prefs.destination().display().to_string();
        let n = ((r.2 - r.0 - 42) / 9) as usize;
        let text = if path.chars().count() > n {
            format!(
                "{}…{}",
                path.chars().take(4).collect::<String>(),
                path.chars()
                    .skip(path.chars().count() - n + 5)
                    .collect::<String>()
            )
        } else {
            path
        };
        let id = 5215;
        self.btn(d, id, r, "", if self.hover == id { ACTIVE } else { BTN });
        label(
            d,
            Rect(r.0 + 11, r.1, r.2 - 27, r.3),
            &text,
            14,
            TEXT,
            false,
        );
        label(d, Rect(r.2 - 28, r.1, r.2, r.3), "…", 16, SKY, true);
    }
    unsafe fn shortcuts_panel(&mut self, d: &Canvas, studio: &studio::Studio) {
        self.btn(d, 5902, Rect(704, 88, 853, 126), "Replay tour", BTN);
        fill(d, Rect(872, 95, 873, 119), BTN);
        self.btn(d, 5951, Rect(892, 88, 1047, 126), "Premiere-style", BTN);
        self.btn(d, 5952, Rect(1056, 88, 1172, 126), "Import…", BTN);
        self.btn(d, 5950, Rect(1181, 88, 1221, 126), "", BTN);

        let cap = |right: i32, y: i32, key: &str, active: bool| {
            let width = match key {
                "←" | "→" => 30,
                _ => (key.chars().count() as i32 * 8 + 16).max(27),
            };
            let r = Rect(right - width, y + 4, right, y + 28);
            round(d, r, if active { BLUE } else { BTN }, 6);
            label(d, r, key, 13, TEXT, true);
            right - width - 5
        };
        let fixed_tab = self.dialog.fixed_keys;
        for (i, title) in ["Fixed shortcuts", "Configurable"].iter().enumerate() {
            let x = 468 + i as i32 * 186;
            let selected = fixed_tab == (i == 0);
            self.btn(
                d,
                5942 + i,
                Rect(x, 175, x + 177, 215),
                title,
                if selected { ACTIVE } else { PANEL },
            );
            if selected {
                round(d, Rect(x + 24, 211, x + 153, 214), SKY, 2);
            }
        }
        label(
            d,
            Rect(979, 175, 1180, 215),
            "Editor shortcuts",
            15,
            DIM,
            false,
        );
        self.btn(
            d,
            5012,
            Rect(1188, 175, 1289, 215),
            if self.prefs.shortcuts_off {
                "Off"
            } else {
                "On"
            },
            if self.prefs.shortcuts_off {
                BTN
            } else {
                ACTIVE
            },
        );
        fill(d, Rect(468, 643, 1289, 644), BTN);
        label(
            d,
            Rect(468, 650, 1290, 686),
            "Magnet   •   Use the timeline magnet to snap clips to markers and edges.",
            14,
            DIM,
            false,
        );
        let groups = [
            ("Recording & editing", "Playback", [0, 1, 2, 3]),
            ("Navigation", "Editing", [11, 10, 5, 4]),
            ("Timeline", "Timeline", [7, 8, 9, 6]),
        ];
        let fixed: [(&str, &[&str]); 12] = [
            ("Stop recording", &["Ctrl", "Shift", "F8"]),
            ("Undo", &["Ctrl", "Z"]),
            ("Redo", &["Ctrl", "Y"]),
            ("Redo alternate", &["Ctrl", "Shift", "Z"]),
            ("Move focus", &["Tab"]),
            ("Confirm", &["Enter"]),
            ("Cancel or stop", &["Esc"]),
            ("Tour back / next", &["←", "→"]),
            ("Scroll tracks", &["Wheel"]),
            ("Pan timeline", &["Shift", "Wheel"]),
            ("Pan horizontally", &["Horizontal scroll"]),
            ("Zoom timeline", &["Ctrl", "Wheel"]),
        ];
        let focus = self.icons.focus_id();
        for (g, (left, right, indices)) in groups.into_iter().enumerate() {
            let top = 228 + g as i32 * 137;
            label(
                d,
                Rect(470, top, 1289, top + 29),
                if fixed_tab { left } else { right },
                15,
                SKY,
                false,
            );
            for (j, k) in indices.into_iter().enumerate() {
                let x = 468 + (j % 2) as i32 * 418;
                let y = top + 32 + (j / 2) as i32 * 48;
                let r = Rect(x, y, x + 402, y + 43);
                let id = 5930 + k;
                let editing = !fixed_tab && self.dialog.binding == Some(k);
                let hot = !fixed_tab && (editing || self.hover == id || focus == id);
                round(d, r, if hot { ACTIVE } else { PANEL }, 9);
                let (name, keys) = fixed[g * 4 + j];
                label(
                    d,
                    Rect(x + 14, y, x + 225, y + 43),
                    if fixed_tab { name } else { studio::ACTIONS[k] },
                    15,
                    TEXT,
                    false,
                );
                if fixed_tab {
                    let mut end = x + 388;
                    for key in keys.iter().rev() {
                        end = cap(end, y + 5, key, false);
                    }
                } else {
                    self.buttons.push((r, id));
                    let key = studio::key_name(studio.keys[k]);
                    cap(
                        x + 355,
                        y + 5,
                        if editing { "Press a key" } else { &key },
                        editing,
                    );
                    label(
                        d,
                        Rect(x + 360, y, x + 397, y + 43),
                        "@",
                        14,
                        if hot { SKY } else { DIM },
                        true,
                    );
                }
            }
        }
    }
    unsafe fn settings(&mut self, d: &Canvas) {
        use studio::*;
        self.buttons.clear();
        d.dim(Rect(0, 0, 1440, 840));
        round(d, Rect(72, 49, 1368, 791), PANEL, 26);
        if locale::christmas() {
            polish::holly(d, 122, 48);
            polish::star(d, 1262., 104., 8.);
        }
        label(d, Rect(115, 80, 427, 132), "Settings", 27, TEXT, false);
        self.btn(d, 5702, Rect(1284, 80, 1330, 126), "×", BTN);
        let items = [
            (5001, 0, "General"),
            (5002, 1, "Recording"),
            (5003, 2, "Motion"),
            (5703, 5, "Workspace"),
            (5704, 6, "Appearance"),
            (5705, 7, "Language"),
            (5004, 3, "Shortcuts"),
            (5015, 4, "About and updates"),
        ];
        for (i, (id, k, name)) in items.into_iter().enumerate() {
            let y = 162 + i as i32 * 63;
            self.btn(
                d,
                id,
                Rect(106, y, 371, y + 51),
                "",
                if self.section == k { ACTIVE } else { PANEL },
            );
            if self.section == k {
                round(d, Rect(109, y + 13, 113, y + 38), BLUE, 2);
            }
            label(
                d,
                Rect(132, y, 366, y + 51),
                name,
                17,
                if self.section == k { SKY } else { TEXT },
                false,
            );
        }
        fill(d, Rect(397, 88, 398, 745), BTN);
        let title = items.iter().find(|i| i.1 == self.section).unwrap().2;
        label(d, Rect(447, 82, 1224, 130), title, 24, TEXT, false);
        if matches!(self.section, 3 | 6) {
            round(d, Rect(441, 155, 1317, 694), BG, 18);
        }
        let line = |y, t: &str| label(d, Rect(475, y, 1282, y + 36), t, 16, TEXT, false);
        let studio = self.prefs.studio.clone();
        match self.section {
            0 => self.general_settings(d),
            1 => self.recording_settings(d),
            2 => self.motion_settings(d),
            3 => self.shortcuts_panel(d, &studio),
            4 => {
                round(d, Rect(443, 152, 1314, 264), BG, 17);
                round(d, Rect(463, 171, 537, 245), BTN, 16);
                label(
                    d,
                    Rect(558, 167, 814, 211),
                    "Rusty Recorder",
                    26,
                    TEXT,
                    false,
                );
                round(d, Rect(814, 175, 920, 205), ACTIVE, 15);
                label(
                    d,
                    Rect(814, 175, 920, 205),
                    &format!("v{}", updates::VERSION),
                    15,
                    SKY,
                    true,
                );
                label(
                    d,
                    Rect(558, 209, 1290, 242),
                    "Screen recording and editing on this PC",
                    16,
                    DIM,
                    false,
                );
                let available = updates::OFFICIAL.is_some();
                let y = if available { 472 } else { 410 };
                round(d, Rect(443, 280, 1314, y - 16), BG, 17);
                d.circle(486., 320., 12., SKY, 1.8);
                d.stroke(&[(486., 313.), (486., 320.), (492., 324.)], 1.9, SKY);
                label(d, Rect(517, 300, 1280, 339), "Updates", 19, TEXT, false);
                let status = if !self.updates.status.is_empty() {
                    self.updates.status
                } else if available {
                    "Manual check available"
                } else {
                    updates::CHECKS_UNAVAILABLE
                };
                label(d, Rect(517, 340, 1294, 378), status, 16, DIM, false);
                if available {
                    self.btn(d, 5016, Rect(468, 392, 701, 435), "Check for updates", BLUE);
                    self.btn(
                        d,
                        5017,
                        Rect(713, 392, 1023, 435),
                        if self.prefs.automatic {
                            "Check on startup   ·   On"
                        } else {
                            "Check on startup   ·   Off"
                        },
                        BTN,
                    );
                    if self.updates.available.is_some() {
                        self.btn(d, 5020, Rect(1035, 392, 1285, 435), "Download now", BLUE);
                    }
                } else {
                    label(
                        d,
                        Rect(899, 300, 1280, 340),
                        "Automatic downloads are off",
                        15,
                        SKY,
                        true,
                    );
                }
                label(
                    d,
                    Rect(449, y, 1000, y + 37),
                    "Official links",
                    18,
                    TEXT,
                    false,
                );
                for (k, (id, title)) in [
                    (5025, "Microsoft Store"),
                    (if available { 5018 } else { 5027 }, "GitHub releases"),
                    (5019, "View source on GitHub"),
                    (5026, "Website"),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 445 + (k % 2) as i32 * 438;
                    let top = y + 49 + (k / 2) as i32 * 74;
                    self.btn(d, id, Rect(x, top, x + 426, top + 61), "", BTN);
                    label(
                        d,
                        Rect(x + 60, top, x + 374, top + 61),
                        title,
                        16,
                        TEXT,
                        false,
                    );
                    let (u, v) = ((x + 31) as f32, (top + 30) as f32);
                    let line = |a: &[(f32, f32)]| {
                        d.stroke(
                            &a.iter().map(|(x, y)| (u + x, v + y)).collect::<Vec<_>>(),
                            1.8,
                            SKY,
                        )
                    };
                    match k {
                        0 => {
                            line(&[(-9., -5.), (9., -5.), (10., 10.), (-10., 10.), (-9., -5.)]);
                            line(&[(-4., -3.), (-4., -9.), (0., -11.), (4., -9.), (4., -3.)]);
                        }
                        1 => {
                            line(&[
                                (-10., -10.),
                                (0., -10.),
                                (11., 1.),
                                (1., 11.),
                                (-10., 0.),
                                (-10., -10.),
                            ]);
                            d.circle(u - 4., v - 4., 1.6, SKY, 0.);
                        }
                        2 => {
                            d.circle(u, v, 11., TEXT, 0.);
                            d.polygon(
                                &[
                                    (u - 7., v - 6.),
                                    (u - 3., v - 5.),
                                    (u + 3., v - 5.),
                                    (u + 7., v - 6.),
                                    (u + 7., v - 2.),
                                    (u + 8., v + 1.),
                                    (u + 6., v + 4.),
                                    (u + 3., v + 5.),
                                    (u + 3., v + 11.),
                                    (u - 3., v + 11.),
                                    (u - 3., v + 5.),
                                    (u - 6., v + 4.),
                                    (u - 8., v + 1.),
                                    (u - 7., v - 2.),
                                ],
                                BTN,
                            );
                        }
                        _ => {
                            d.circle(u, v, 10., SKY, 1.7);
                            line(&[(-10., 0.), (10., 0.)]);
                            line(&[
                                (0., -10.),
                                (-4., -4.),
                                (-4., 4.),
                                (0., 10.),
                                (4., 4.),
                                (4., -4.),
                                (0., -10.),
                            ]);
                        }
                    }
                    line(&[(358., 6.), (371., -7.)]);
                    line(&[(360., -7.), (371., -7.), (371., 4.)]);
                }
                label(
                    d,
                    Rect(449, y + 189, 1306, y + 222),
                    "Links open in your browser.",
                    14,
                    DIM,
                    false,
                );
            }
            5 => self.workspace_settings(d),
            6 => {
                line(169, "Theme");
                for (k, name) in THEMES.iter().enumerate() {
                    let x = 465 + (k % 4) as i32 * 209;
                    let y = 209 + (k / 4) as i32 * 64;
                    let id = if k < 7 { 5720 + k } else { 5740 + k - 7 };
                    let selected = studio.theme == k;
                    if selected {
                        round(d, Rect(x - 2, y - 2, x + 198, y + 57), SKY, 12);
                    }
                    self.btn(
                        d,
                        id,
                        Rect(x, y, x + 196, y + 55),
                        "",
                        if selected { ACTIVE } else { BTN },
                    );
                    let colors = locale::palette(k, studio.accent);
                    for (offset, index) in [(17, 0), (27, 4), (37, 5)] {
                        d.circle((x + offset) as f32, (y + 27) as f32, 8., colors[index], 0.);
                    }
                    label(d, Rect(x + 52, y, x + 192, y + 55), name, 14, TEXT, false);
                }
                line(408, "Custom accent");
                for (k, &c) in ACCENTS.iter().enumerate() {
                    let x = 858 + k as i32 * 72;
                    self.btn(
                        d,
                        5730 + k,
                        Rect(x, 405, x + 61, 445),
                        "",
                        if studio.theme == 6 && studio.accent == k {
                            TEXT
                        } else {
                            BTN
                        },
                    );
                    round(d, Rect(x + 4, 409, x + 57, 441), c, 7);
                }
                fill(d, Rect(470, 463, 1287, 464), BTN);
                line(475, "Interface font");
                self.btn(d, 5766, Rect(1150, 475, 1287, 510), "Reset font", BTN);
                for (k, name) in studio::FONTS.iter().enumerate() {
                    let x = 465 + (k % 3) as i32 * 278;
                    let y = 520 + (k / 3) as i32 * 51;
                    self.btn(
                        d,
                        5760 + k,
                        Rect(x, y, x + 265, y + 43),
                        "",
                        if studio.ui_font == k { ACTIVE } else { BTN },
                    );
                    d.font_sample(Rect(x + 8, y, x + 51, y + 43), name, SKY);
                    label(
                        d,
                        Rect(x + 57, y, x + 257, y + 43),
                        if k == 0 {
                            "Default • Segoe UI Variable"
                        } else {
                            name
                        },
                        if k == 0 { 13 } else { 15 },
                        if studio.ui_font == k { SKY } else { TEXT },
                        false,
                    );
                }
                label(
                    d,
                    Rect(474, 630, 1288, 676),
                    "Preview    Aa  0123     മലയാളം     हिन्दी     தமிழ்     العربية",
                    17,
                    TEXT,
                    false,
                );
            }
            _ => self.language_settings(d),
        }
        label(d, Rect(447, 711, 1316, 758), &self.status, 14, SKY, false);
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
        let layout = self.prefs.studio.layout;
        if self.inspector_tab != self.tab {
            self.letters.menu = type_layer::Menu::Closed;
            self.inspector_scroll = 0;
            self.inspector_tab = self.tab;
        }
        self.inspector_scroll = self.inspector_scroll.min(self.inspector_limit());
        round(d, Rect(66, 65, layout.x - 8, layout.y - 5), PANEL, 19);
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
        self.btn(
            d,
            5000,
            Rect(16, layout.y - 62, 52, layout.y - 24),
            "@\u{e713}",
            if self.tab == 3 { ACTIVE } else { BG },
        );
        if !self.clip.frames.is_empty() {
            self.btn(
                d,
                7054,
                Rect(16, 232, 52, 270),
                "FX",
                if self.tab == 8 { ACTIVE } else { BTN },
            );
        }
        if !self.clip.frames.is_empty() {
            for (i, name) in ["T", "CC", "@\u{e714}"].iter().enumerate() {
                let y = 281 + 49 * i as i32;
                self.btn(
                    d,
                    7200 + i,
                    Rect(16, y, 52, y + 38),
                    name,
                    if self.tab == 10 + i { ACTIVE } else { BTN },
                );
            }
        }
        let panel = self.buttons.len();
        let dx = layout.inspector_shift();
        let scroll = self.inspector_scroll;
        d.clip_panel(Rect(74, 70, layout.content_right(), layout.y - 8));
        d.shift(dx, -scroll);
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
                "Effect Controls",
                "Transitions",
                "Text",
                "Captions",
                "Webcam",
            ][self.tab],
            19,
            TEXT,
            false,
        );
        if self.tab < 2 {
            self.btn(d, 28, Rect(299, 88, 360, 120), "Reset", BTN);
        }
        match self.tab {
            10..=12 => self.layers_panel(d),
            8 => self.effect_panel(d),
            9 => self.transition_panel(d),
            0 => {
                for k in 0..2 {
                    let x = 92 + k as i32 * 111;
                    self.btn(
                        d,
                        80 + k,
                        Rect(x, 144, x + 105, 179),
                        ["Wallpapers", "Colors"][k],
                        if self.paper_tab == k { ACTIVE } else { BTN },
                    );
                }
                self.btn(d, 5780, Rect(316, 144, 360, 179), "+", BTN);
                let library = &self.prefs.studio.library;
                let images = self.paper_tab == 0;
                let count = if images { library.len() } else { 0 };
                let pages = count.div_ceil(20) + 1;
                let page = if images {
                    self.gallery.page.min(pages - 1)
                } else {
                    0
                };
                if images {
                    self.gallery.prepare(library);
                }
                let extra = layout.gallery_extra();
                for k in 0..20 {
                    let index = page * 20 + k;
                    if index >= count + 20 {
                        break;
                    }
                    let (id, selected) = if index < count {
                        (
                            5820 + k,
                            self.clip
                                .scene
                                .image
                                .as_ref()
                                .is_some_and(|img| wallpaper::same(&img.path, &library[index])),
                        )
                    } else {
                        (
                            40 + index - count,
                            self.clip.scene.id == index - count + self.paper_tab * 20,
                        )
                    };
                    let r = layout.tile(k as i32);
                    let Rect(x, y, _, _) = r;
                    self.buttons.push((r, id));
                    if selected || self.hover == id {
                        round(
                            d,
                            Rect(x - 3, y - 3, x + 51, y + 41),
                            if selected { SKY } else { DIM },
                            10,
                        );
                    }
                    if index < count {
                        match self.gallery.tiles[k].as_ref() {
                            Some(p) if !p.is_empty() => d.bitmap(r, p, 144, 144, -7),
                            other => {
                                round(d, r, BTN, 6);
                                label(d, r, if other.is_some() { "!" } else { "…" }, 15, DIM, true);
                            }
                        }
                    } else if images {
                        d.bitmap(r, &self.thumbs[index - count], 96, 72, -7);
                    } else {
                        round(d, r, scene::PALETTE[index][1], 7);
                    }
                }
                if pages > 1 {
                    self.btn(d, 5840, Rect(92, 369 + extra, 136, 396 + extra), "‹", BTN);
                    label(
                        d,
                        Rect(138, 369 + extra, 314, 396 + extra),
                        &format!("{}  /  {}", page + 1, pages),
                        13,
                        DIM,
                        true,
                    );
                    self.btn(d, 5841, Rect(316, 369 + extra, 360, 396 + extra), "›", BTN);
                }
                self.slider(d, 30, 399 + extra, "Padding", self.clip.scene.pad, 36);
                self.slider(
                    d,
                    31,
                    476 + extra,
                    "Blur",
                    self.polish.blur.unwrap_or(self.clip.scene.blur),
                    100,
                );
                self.slider(d, 32, 553 + extra, "Shadow", self.clip.scene.shadow, 100);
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
                    cursor::Style::new(k).swatch(d, (x + 30) as f32, (y + 30) as f32);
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
                if let Some(draft) = self.draft {
                    label(
                        d,
                        Rect(92, 130, 360, 159),
                        "Drag edges or move the box",
                        15,
                        TEXT,
                        false,
                    );
                    for (k, name) in ["Left", "Top", "Right", "Bottom"].iter().enumerate() {
                        self.slider(
                            d,
                            5106 + k,
                            173 + k as i32 * 73,
                            name,
                            (draft.margins[k] + 50) / 100,
                            90,
                        );
                    }
                    let area = CropDraft::area(draft.margins, self.clip.preset.dims());
                    label(
                        d,
                        Rect(92, 464, 360, 504),
                        &format!("Selection    {} × {} px", area.w, area.h),
                        15,
                        SKY,
                        false,
                    );
                    self.btn(d, 5152, Rect(92, 523, 218, 568), "Cancel", BTN);
                    self.btn(d, 5151, Rect(228, 523, 360, 568), "Apply", BLUE);
                    label(
                        d,
                        Rect(92, 578, 360, 613),
                        "Enter to apply   /   Esc to cancel",
                        14,
                        DIM,
                        false,
                    );
                } else {
                    let area = self.clip.source();
                    label(
                        d,
                        Rect(92, 145, 360, 182),
                        &format!("Source   {} × {} px", area.w, area.h),
                        15,
                        SKY,
                        false,
                    );
                    if self.clip.frames.is_empty() {
                        label(
                            d,
                            Rect(92, 200, 360, 240),
                            "Record a take to crop it",
                            15,
                            DIM,
                            false,
                        );
                    } else {
                        self.btn(d, 5153, Rect(92, 200, 360, 244), "Edit crop", BLUE);
                    }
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
                            Rect(228, 260, 360, 298),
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
                self.folder_row(d, Rect(92, 443, 360, 485));
                self.btn(d, 5213, Rect(92, 494, 221, 531), "Change folder", BTN);
                self.btn(d, 5214, Rect(226, 494, 360, 531), "Use recordings", BTN);
                let ready = warning.is_empty()
                    && !self.export.pending()
                    && !self.clip.frames.is_empty()
                    && self.recording.is_none();
                self.btn(
                    d,
                    if self.export.pending() { 5216 } else { 5212 },
                    Rect(92, 545, 360, 593),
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
            _ => {}
        }
        d.shift(0, 0);
        d.unclip();
        let mut n = 0;
        self.buttons.retain_mut(|(r, _)| {
            n += 1;
            if n <= panel {
                return true;
            }
            *r = Rect(
                (r.0 + dx).max(74),
                (r.1 - scroll).max(70),
                (r.2 + dx).min(layout.content_right()),
                (r.3 - scroll).min(layout.y - 8),
            );
            r.3 - r.1 >= 12
        });
        if self.inspector_limit() > 0 {
            let h = layout.y - 96;
            let grip = h * h / (h + self.inspector_limit());
            let top = 81 + scroll * (h - grip) / self.inspector_limit();
            round(
                d,
                Rect(layout.x - 15, top, layout.x - 12, top + grip),
                DIM,
                1,
            );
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
        let count = self.clip.duration();
        fill(d, Rect(0, 56, WIDTH, 57), 0x252529);
        let guide = self.polish.step.is_some();
        label(d, Rect(52, 0, 193, 56), "Rusty Recorder", 16, TEXT, false);
        for (i, id) in [1, 93, 94].into_iter().enumerate() {
            let x = 202 + 45 * i as i32;
            self.btn(d, id, Rect(x, 9, x + 38, 47), "", BG);
        }
        if locale::christmas() && !rec && self.countdown.is_none() {
            polish::snow(d, 350, self.polish.snow);
            polish::holly(d, 100, 64);
        }
        if !self.prefs.studio.toured
            && !rec
            && !guide
            && self.draft.is_none()
            && self.countdown.is_none()
        {
            self.btn(d, 5902, Rect(536, 11, 666, 45), "Take a tour", ACTIVE);
            self.btn(d, 5903, Rect(672, 11, 731, 45), "Skip", BG);
        }
        self.btn(
            d,
            5901,
            Rect(758, 9, 798, 47),
            "",
            if self.dialog.open && self.section == 3 {
                ACTIVE
            } else {
                BG
            },
        );
        self.btn(
            d,
            5900,
            Rect(807, 9, 847, 47),
            "",
            if self.dialog.open && self.section == 6 {
                ACTIVE
            } else {
                BG
            },
        );
        self.btn(d, 95, Rect(858, 10, 1008, 46), "Mini bar", PANEL);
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
                fill(d, r, if j == 2 { locale::DANGER } else { BTN });
            }
            label(
                d,
                r,
                icon,
                12,
                if j == 2 && self.hover == 92 {
                    locale::ON_DANGER
                } else {
                    TEXT
                },
                true,
            );
        }
        let layout = self.prefs.studio.layout;
        self.panel(d);
        let cx = layout.center();
        let left = layout.x + 10;
        let compact = layout.x > 433;
        let inner = (1036 - cx).min(116);
        let (ow, oh) = self.clip.output();
        self.btn(
            d,
            5100,
            Rect(cx - inner - 94, 65, cx - inner - 5, 99),
            "Ratio",
            if self.tab == 4 { ACTIVE } else { BTN },
        );
        label(
            d,
            Rect(cx - inner, 65, cx + inner, 99),
            &if compact {
                format!("{ow} × {oh}")
            } else {
                format!(
                    "{}    /    {ow} × {oh}",
                    match self.clip.framing.output {
                        Output::Ratio(i) => RATIOS[i].0,
                        Output::Social(i) => SOCIAL[i].0,
                        _ => "Custom",
                    }
                )
            },
            14,
            DIM,
            true,
        );
        self.btn(
            d,
            5101,
            Rect(cx + inner + 5, 65, cx + inner + 94, 99),
            "Crop",
            if self.tab == 5 { ACTIVE } else { BTN },
        );
        self.btn(
            d,
            5908,
            Rect(cx + inner + 99, 65, cx + inner + 133, 99),
            "",
            BTN,
        );
        if (count > 0 || guide) && !rec {
            for (id, x, w, t) in [
                (5500, 409, 70, "Set In"),
                (5501, 485, 78, "Set Out"),
                (5502, 569, 101, "Reset trim"),
            ] {
                self.btn(
                    d,
                    id,
                    Rect(left + x - 409, 65, left + x - 409 + w, 99),
                    t,
                    BTN,
                );
            }
        }
        let (ow, oh) = if self.draft.is_some() {
            (width, height)
        } else {
            (ow, oh)
        };
        let preview = layout.preview((ow, oh), d.sx, d.sy);
        self.bounds = preview;
        if count > 0 {
            let tick = self.clip.sample_at(self.at);
            if self.preview.as_ref().map(|p| p.0) != Some(tick) {
                self.preview = if self.draft.is_some() {
                    self.clip.primary_pixels(tick, true).map(|p| p.0)
                } else {
                    self.clip.render(tick)
                }
                .ok()
                .map(|p| (tick, p));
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
            let dx = (preview.2 - preview.0) * inset / 200;
            let dy = (preview.3 - preview.1) * inset / 200;
            round(
                d,
                Rect(
                    preview.0 + dx,
                    preview.1 + dy,
                    preview.2 - dx,
                    preview.3 - dy,
                ),
                0x101115,
                9,
            );
            d.shift(cx - 906, (layout.y + 42) / 2 - 345);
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
                "Choose a source in the mini bar, then press Record.",
                15,
                DIM,
                true,
            );
        }
        d.shift(0, 0);
        if count > 0 && !rec {
            if let Some(draft) = self.draft {
                let Rect(x, y, u, v) = preview;
                let area = CropDraft::area(draft.margins, (width, height));
                let edge = |a: i32, b: i32, q: usize, n: usize| {
                    a + (((b - a) as usize * q + n / 2) / n) as i32
                };
                let (l, t, r, b) = (
                    edge(x, u, area.x, width),
                    edge(y, v, area.y, height),
                    edge(x, u, area.x + area.w, width),
                    edge(y, v, area.y + area.h, height),
                );
                for outside in [
                    Rect(x, y, u, t),
                    Rect(x, b, u, v),
                    Rect(x, t, l, b),
                    Rect(r, t, u, b),
                ] {
                    d.dim(outside);
                }
                self.buttons.push((Rect(l, t, r, b), 5168));
                for line in [
                    Rect(l, t, r, t + 2),
                    Rect(l, b - 2, r, b),
                    Rect(l, t, l + 2, b),
                    Rect(r - 2, t, r, b),
                ] {
                    fill(d, line, BLUE);
                }
                for (k, rect) in [
                    Rect(l - 10, t, l + 10, b),
                    Rect(l, t - 10, r, t + 10),
                    Rect(r - 10, t, r + 10, b),
                    Rect(l, b - 10, r, b + 10),
                ]
                .into_iter()
                .enumerate()
                {
                    self.buttons.push((rect, 5160 + k));
                }
                let (cx, cy) = ((l + r) / 2, (t + b) / 2);
                for (k, (a, b, dx, dy)) in [
                    (l, cy, 4, 12),
                    (cx, t, 12, 4),
                    (r, cy, 4, 12),
                    (cx, b, 12, 4),
                    (l, t, 6, 6),
                    (r, t, 6, 6),
                    (r, b, 6, 6),
                    (l, b, 6, 6),
                ]
                .into_iter()
                .enumerate()
                {
                    let id = 5160 + k;
                    if k >= 4 {
                        self.buttons
                            .push((Rect(a - 11, b - 11, a + 11, b + 11), id));
                    }
                    round(
                        d,
                        Rect(a - dx - 1, b - dy - 1, a + dx + 1, b + dy + 1),
                        ACTIVE,
                        4,
                    );
                    round(
                        d,
                        Rect(a - dx, b - dy, a + dx, b + dy),
                        if self.hover == id || self.drag == id {
                            SKY
                        } else {
                            TEXT
                        },
                        3,
                    );
                }
            } else if self.tab == 5 && self.reposition {
                let dst = self.clip.destination();
                let x = |u: usize| preview.0 + (preview.2 - preview.0) * u as i32 / ow as i32;
                let y = |v: usize| preview.1 + (preview.3 - preview.1) * v as i32 / oh as i32;
                self.buttons.push((
                    Rect(x(dst.x), y(dst.y), x(dst.x + dst.w), y(dst.y + dst.h)),
                    5142,
                ));
            }

            if self.tab == 2 && self.playing.is_none() && self.clip.audio.lanes.visible(self.at) {
                if let Some(z) = self.clip.zooms.get(self.selected) {
                    if let Some((px, py)) = z.manual {
                        self.buttons.push((preview, 18));
                        let (ox, oy, scale) = self.clip.camera(self.at);
                        let (u, v) = self.clip.source().uv((px - ox) * scale, (py - oy) * scale);
                        if let Some((x, y)) = self.clip.effect_point(
                            self.at,
                            self.clip.destination().point(u, v),
                            false,
                        ) {
                            let fx =
                                preview.0 as f32 + x / ow as f32 * (preview.2 - preview.0) as f32;
                            let fy =
                                preview.1 as f32 + y / oh as f32 * (preview.3 - preview.1) as f32;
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
        }
        if !rec
            && self.draft.is_none()
            && self.playing.is_none()
            && !(self.tab == 5 && self.reposition)
            && !self.locked_piece()
        {
            if let Some(p) = self.selected_piece().filter(|p| {
                self.selection.active.is_some_and(|k| k.0)
                    && p.contains(self.at)
                    && !self.clip.audio.lanes.row_state(p.row).muted
            }) {
                if let Some(v) = &p.visual {
                    let align = p.typography().map(|t| t.align);
                    let Rect(a, b, c, e) = v.rect(p, self.at, ow, oh);
                    if a < c && b < e {
                        let x = |i: i32| preview.0 + (preview.2 - preview.0) * i / ow as i32;
                        let y = |i: i32| preview.1 + (preview.3 - preview.1) * i / oh as i32;
                        let r = Rect(x(a), y(b), x(c), y(e));
                        self.buttons.push((r, 5627));
                        let (l, t, r, b) = (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
                        d.stroke(&[(l, t), (r, t), (r, b), (l, b), (l, t)], 1.4, SKY);
                        if let Some(alignment) = align {
                            let cx = if alignment == 0 { l } else { r };
                            let hit =
                                Rect(cx as i32 - 8, b as i32 - 8, cx as i32 + 8, b as i32 + 8);
                            self.buttons.push((hit, 7340));
                            d.circle(cx, b, 6., SKY, 0.);
                            d.circle(cx, b, 3.5, TEXT, 0.);
                        }
                    }
                }
            }
        }
        let cy = layout.y - 29;
        let row = |x: i32, w: i32| Rect(x, cy - 19, x + w, cy + 19);
        self.btn(d, 8, row(left, 40), "", BG);
        let (fx, fy) = (left as f32, cy as f32);
        d.stroke(&[(fx + 11., fy - 8.), (fx + 11., fy + 8.)], 2., TEXT);
        d.polygon(
            &[(fx + 14., fy), (fx + 28., fy - 8.), (fx + 28., fy + 8.)],
            TEXT,
        );
        let mid = cx + 7;
        self.btn(d, 23, row(mid - 69, 35), "@\u{e892}", BG);
        self.btn(d, 24, row(mid + 34, 35), "@\u{e893}", BG);
        label(d, row(mid - 153, 82), &time(self.at), 14, SKY, true);
        label(d, row(mid + 71, 82), &time(count), 14, DIM, true);
        self.buttons
            .push((Rect(mid - 22, cy - 22, mid + 22, cy + 22), 5));
        let (face, symbol) = locale::playback(self.glows[5]);
        d.circle(mid as f32, cy as f32, 20., face, 0.);
        if self.playing.is_some() {
            for x in [mid - 6, mid + 2] {
                round(d, Rect(x, cy - 8, x + 4, cy + 8), symbol, 2);
            }
        } else {
            let m = mid as f32;
            d.polygon(
                &[(m - 5., fy - 8.), (m + 9., fy), (m - 5., fy + 8.)],
                symbol,
            );
        }
        if count > 0 {
            self.btn(
                d,
                22,
                row(1326, 102),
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
        if (count > 0 || guide) && !rec {
            self.btn(d, 10, row(left + 45, 85), "+ Zoom", BTN);
            self.btn(
                d,
                5610,
                row(left + 135, 68),
                "+ Add",
                if self.selection.menu { ACTIVE } else { BTN },
            );
            self.btn(d, 5612, row(left + 209, 37), "", BTN);
            for dy in [-6., 6.] {
                d.circle(fx + 220., fy + dy, 3.3, TEXT, 1.5);
                d.stroke(&[(fx + 223., fy + dy), (fx + 237., fy - dy)], 1.6, TEXT);
            }
            self.btn(d, 5613, row(left + 252, 37), "@\u{e74d}", BTN);
            let pct = self.timeline.percent;
            let x = studio::VIEW_LEFT + pct;
            self.buttons.push((row(studio::VIEW_LEFT - 8, 116), 5304));
            round(
                d,
                Rect(studio::VIEW_LEFT, cy - 2, studio::VIEW_LEFT + 100, cy + 2),
                DIM,
                2,
            );
            if pct > 0 {
                round(d, Rect(studio::VIEW_LEFT, cy - 2, x, cy + 2), SKY, 2);
            }
            round(
                d,
                Rect(x - 6, cy - 6, x + 6, cy + 6),
                if self.drag == 5304 || self.hover == 5304 {
                    SKY
                } else {
                    TEXT
                },
                3,
            );
            label(
                d,
                row(studio::VIEW_LEFT + 110, 50),
                &format!("{pct}%"),
                14,
                if pct == 0 { DIM } else { SKY },
                true,
            );
        }
        let tracks = self.tracks_layout();
        let tl = self.buttons.len();
        let order = self.clip.audio.lanes.order();
        self.selection.first = self
            .selection
            .first
            .min(order.len().saturating_sub(tracks.visible));
        let dy = tracks.motion - 700;
        let video = tracks.video - dy;
        let motion_end = tracks.motion - dy + 25;
        d.shift(0, dy);

        let bottom = tracks.audio - dy - 3;
        let floor = 804 - dy;
        let strip = Rect(Track::LEFT, video, 1416, bottom);
        self.buttons.push((Rect(Track::LEFT, 658, 1416, floor), 7));
        if let Some(bar) = track.bar() {
            round(d, Rect(Track::LEFT, bar.1 - dy, 1416, bar.3 - dy), BTN, 4);
            round(
                d,
                Rect(bar.0, bar.1 - dy, bar.2, bar.3 - dy),
                if self.drag == 5303 || self.hover == 5303 {
                    SKY
                } else {
                    DIM
                },
                4,
            );
            self.buttons
                .push((Rect(Track::LEFT, floor, 1416, floor + 9), 5303));
        }
        round(d, strip, if count == 0 { PANEL } else { 0x405575 }, 10);
        if count > 0 {
            for j in 0..16 {
                let edge = Track::LEFT + (Track::RIGHT - Track::LEFT) * j / 16;
                let x = edge + 2;
                let cell_end =
                    (Track::LEFT + (Track::RIGHT - Track::LEFT) * (j + 1) / 16).min(1414);
                let tick = track.tick((edge + cell_end) / 2);
                let lanes = &self.clip.audio.lanes;
                let key = (
                    lanes.primary(tick).map_or(1, |p| p.family),
                    lanes.source_tick(tick),
                );
                if !lanes.present(tick) {
                    continue;
                }
                let (x, cell_end) = lanes.primary(tick).map_or((x, cell_end), |p| {
                    (x.max(track.x(p.start)), cell_end.min(track.x(p.end)))
                });
                if cell_end <= x {
                    continue;
                }
                let slot = &mut self.filmstrip[j as usize];
                if slot.as_ref().map(|p| p.0) != Some(key) {
                    *slot = self.clip.thumbnail(tick).ok().map(|p| (key, p));
                }
                if let Some((_, thumb)) = slot {
                    d.cover(Rect(x, video + 2, cell_end, bottom - 2), thumb, 192, 108);
                }
            }
            if !rec {
                self.draw_lanes(d, track, tracks, dy, &order);
                self.draw_joins(d, track, video, bottom);
                fill(d, Rect(10, bottom + 1, 1416, bottom + 2), 0x51515a);
            }
            if self.clip.trim != Default::default() {
                for (tick, edge) in [(self.clip.trim.0, "IN"), (self.clip.end_tick(), "OUT")] {
                    let x = pos(tick);
                    if (Track::LEFT..=Track::RIGHT).contains(&x) {
                        fill(d, Rect(x - 1, video, x + 2, bottom), SKY);
                        let l = if edge == "IN" { x } else { x - 42 };
                        round(d, Rect(l, video, l + 42, video + 22), ACTIVE, 4);
                        label(d, Rect(l, video, l + 42, video + 22), edge, 12, TEXT, true);
                    }
                }
            }
            let step = track.ruler();
            let first = track.tick(Track::LEFT) / step * step;
            let last = track.tick(Track::RIGHT);
            for j in (first..=last).step_by(step) {
                let x = pos(j);
                if !(Track::LEFT..=Track::RIGHT - 62).contains(&x) {
                    continue;
                }
                fill(d, Rect(x, 687, x + 1, 696), DIM);
                label(
                    d,
                    Rect(x + 5, 682, x + 62, 699),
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
            for &tick in self.clip.audio.lanes.markers.range(first..=last) {
                let x = pos(tick) as f32;
                if x >= Track::LEFT as f32 {
                    d.polygon(
                        &[
                            (x - 5., 685.),
                            (x + 5., 685.),
                            (x + 5., 692.),
                            (x, 699.),
                            (x - 5., 692.),
                        ],
                        0xffb846,
                    );
                }
            }
            for (k, z) in self.clip.zooms.iter().enumerate() {
                let x = pos(z.start);
                let r = pos(z.end());
                if r <= Track::LEFT || x >= Track::RIGHT {
                    continue;
                }
                let top = tracks.motion - dy;
                let rect = Rect(x.max(Track::LEFT), top, r.min(Track::RIGHT), motion_end);
                let id = ZOOM_BASE + 3 * k;
                self.buttons.push((rect, id));
                round(d, rect, if k == self.selected { BLUE } else { 0x184d88 }, 8);
                if !rec {
                    let grip = ((r - x) / 3).clamp(1, 16);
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
                        self.buttons
                            .push((Rect(left, top, x + grip, motion_end), id + 1));
                    }
                    if r <= Track::RIGHT {
                        self.buttons
                            .push((Rect(r - grip, top, right, motion_end), id + 2));
                    }
                    for (edge, u) in [(x, x + grip / 2), (r, r - grip / 2)] {
                        if !(Track::LEFT..=Track::RIGHT).contains(&edge) {
                            continue;
                        }
                        round(d, Rect(u - 1, top + 7, u + 1, motion_end - 6), TEXT, 1);
                    }
                }
                if rect.2 - rect.0 > 65 {
                    label(d, rect, &format!("{}×", z.factor), 14, TEXT, true);
                }
            }
            let x = pos(self.at);
            if (Track::LEFT..=Track::RIGHT).contains(&x) {
                let y = 690;
                fill(d, Rect(x, y, x + 2, floor), RED);
                d.circle(x as f32 + 1., y as f32, 6., RED, 0.);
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
        if !rec && count > 0 {
            for (id, x, active) in [
                (5910, 9, !self.selection.razor),
                (5911, 39, self.selection.razor),
                (5913, 99, self.prefs.studio.magnet),
                (5912, 69, self.clip.audio.lanes.markers.contains(&self.at)),
            ] {
                self.btn(
                    d,
                    id,
                    Rect(x, 657, x + 27, 681),
                    "",
                    if active { BLUE } else { PANEL },
                );
            }
            for i in 0..tracks.visible + 2 {
                let lanes = &self.clip.audio.lanes;
                let visual = i >= 2 && lanes.visual_row(order[self.selection.first + i - 2]);
                let (top, end, name, off, locked) = match i {
                    0 => (
                        video,
                        bottom,
                        "V1".to_owned(),
                        lanes.hidden,
                        lanes.video_lock,
                    ),
                    1 => (
                        tracks.motion - dy,
                        motion_end,
                        "Zoom".to_owned(),
                        lanes.zoom_hidden,
                        lanes.zoom_lock,
                    ),
                    _ => {
                        let row = order[self.selection.first + i - 2];
                        let state = lanes.row_state(row);
                        let y = tracks.row(i - 2) - dy;
                        (y, y + 24, lanes.label(row), state.muted, state.locked)
                    }
                };
                let y = (top + end) / 2;
                round(d, Rect(10, top, 124, end), PANEL, 5);
                label(
                    d,
                    Rect(11, top, 59, end),
                    &name,
                    12,
                    if locked { SKY } else { TEXT },
                    true,
                );
                for (j, on) in [off, locked].into_iter().enumerate() {
                    let x = 60 + j as i32 * 31;
                    self.btn(
                        d,
                        (if visual { 6100 } else { 6000 }) + i * 2 + j,
                        Rect(x, y - 11, x + 29, y + 11),
                        "",
                        if on { ACTIVE } else { BTN },
                    );
                }
            }
            if let Some(last) = self
                .clip
                .audio
                .lanes
                .music
                .last()
                .map(|p| p.row)
                .filter(|&n| n >= tracks.visible)
            {
                let start = self.selection.first;
                round(d, Rect(1204, 657, 1416, 681), PANEL, 6);
                self.btn(d, 5617, Rect(1206, 658, 1242, 680), "↑", BTN);
                label(
                    d,
                    Rect(1244, 658, 1376, 680),
                    &format!("{}–{} / {}", start + 1, start + tracks.visible, last + 1),
                    14,
                    TEXT,
                    true,
                );
                self.btn(d, 5618, Rect(1378, 658, 1414, 680), "↓", BTN);
            }
            if let Some((tick, _)) = self.timeline.guide {
                let x = track.x(tick);
                if (Track::LEFT..=Track::RIGHT).contains(&x) {
                    fill(d, Rect(x - 1, 697, x + 1, floor), 0x42e8be);
                    d.circle(x as f32, 698., 3., 0x42e8be, 0.);
                }
            }
            d.shift(left - 409, cy - 625);
            if self.selection.menu {
                round(d, Rect(550, 389, 805, 598), BTN, 14);
                round(d, Rect(551, 390, 804, 597), PANEL, 13);
                for (j, (id, title)) in [
                    (5611, "Audio…"),
                    (5620, "Image overlay…"),
                    (5621, "Video overlay…"),
                    (7100, "Transitions"),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 397 + j as i32 * 49;
                    self.btn(
                        d,
                        id,
                        Rect(558, y, 797, y + 45),
                        "",
                        if self.hover == id { ACTIVE } else { PANEL },
                    );
                    let y0 = y as f32 + 22.;
                    if j == 0 {
                        d.stroke(
                            &[
                                (577., y0 + 6.),
                                (577., y0 - 6.),
                                (590., y0 - 9.),
                                (590., y0 + 3.),
                            ],
                            1.7,
                            SKY,
                        );
                        for (x, y) in [(574., y0 + 6.), (587., y0 + 3.)] {
                            d.circle(x, y, 3., SKY, 0.);
                        }
                    } else {
                        d.stroke(
                            &[
                                (573., y0 - 7.),
                                (592., y0 - 7.),
                                (592., y0 + 7.),
                                (573., y0 + 7.),
                                (573., y0 - 7.),
                            ],
                            1.5,
                            SKY,
                        );
                        if id == 7100 {
                            d.stroke(
                                &[
                                    (573., y0 - 7.),
                                    (592., y0 + 7.),
                                    (592., y0 - 7.),
                                    (573., y0 + 7.),
                                ],
                                1.5,
                                SKY,
                            );
                        } else if j == 1 {
                            d.circle(578., y0 - 3., 1.5, SKY, 0.);
                            d.stroke(
                                &[
                                    (574., y0 + 6.),
                                    (581., y0),
                                    (584., y0 + 2.),
                                    (588., y0 - 2.),
                                    (592., y0 + 3.),
                                ],
                                1.5,
                                SKY,
                            );
                        } else {
                            d.polygon(&[(580., y0 - 4.), (587., y0), (580., y0 + 4.)], SKY);
                        }
                    }
                    label(d, Rect(605, y, 795, y + 45), title, 14, TEXT, false);
                }
            }
        }
        d.shift(0, 0);
        for (r, id) in &mut self.buttons[tl..] {
            let (x, y) = if matches!(*id, 5611 | 5620 | 5621 | 7100) {
                (left - 409, cy - 625)
            } else {
                (0, dy)
            };
            *r = Rect(r.0 + x, r.1 + y, r.2 + x, r.3 + y);
        }
        if !rec && self.draft.is_none() {
            let (x, y) = (layout.x, layout.y);
            for (id, hit, bar) in [
                (
                    5700,
                    Rect(x - 7, 65, x + 7, y - 7),
                    Rect(x - 2, y / 2 - 26, x + 2, y / 2 + 26),
                ),
                (
                    5701,
                    Rect(18, y - 4, 1422, y + 3),
                    Rect(680, y - 2, 760, y + 1),
                ),
            ] {
                self.buttons.push((hit, id));
                round(
                    d,
                    bar,
                    if self.hover == id || self.drag == id {
                        SKY
                    } else {
                        DIM
                    },
                    2,
                );
            }
        }
        if let Some(reason) = &self.capture_error {
            round(d, Rect(layout.x + 18, 111, 1390, 145), 0x501827, 7);
            label(
                d,
                Rect(layout.x + 31, 111, 1380, 145),
                reason,
                14,
                TEXT,
                false,
            );
        }
        let mut notices = Vec::new();
        let job = &self.export;
        if let Some(text) = job.label() {
            let x = 24;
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
                let id = if failure { 5403 } else { 5401 };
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
        if self.dialog.open {
            if !canvas.end() {
                ReleaseDC(h, screen);
                return;
            }
            let (_, _, cw, ch) = viewport(h);
            soften(dc, cw, ch);
            if !canvas.begin(dc, cw, ch) {
                ReleaseDC(h, screen);
                return;
            }
            self.settings(&canvas);
        }
        let d = &canvas;
        if let Some(n) = self.polish.step {
            let (_, target, title, a, b) = polish::STEPS[n];
            let total = polish::STEPS.len();
            self.file_status
                .update(h, &format!("Step {} of {total}. {title}. {a} {b}", n + 1));
            let Rect(l, t, r, bottom) = self
                .buttons
                .iter()
                .find(|v| v.1 == target)
                .map(|v| v.0)
                .unwrap_or(Rect(858, 10, 1008, 46));
            for area in [
                Rect(0, 0, 1440, t - 4),
                Rect(0, bottom + 4, 1440, 840),
                Rect(0, t - 4, l - 4, bottom + 4),
                Rect(r + 4, t - 4, 1440, bottom + 4),
            ] {
                d.dim(area);
            }
            let (l, t, r, bottom) = (
                (l - 4) as f32,
                (t - 4) as f32,
                (r + 4) as f32,
                (bottom + 4) as f32,
            );
            d.stroke(&[(l, t), (r, t), (r, bottom), (l, bottom), (l, t)], 2., SKY);
            self.buttons.clear();
            let y = 204
                + self.polish.transition.map_or(0, |t| {
                    (16. * (1. - t.elapsed().as_secs_f32() * 5.).max(0.).powi(2)) as i32
                });
            round(d, Rect(428, y, 1092, y + 233), PANEL, 18);
            label(
                d,
                Rect(456, y + 17, 1050, y + 44),
                &format!("RUSTY RECORDER     /     {} of {total}", n + 1),
                13,
                SKY,
                false,
            );
            label(d, Rect(456, y + 48, 1062, y + 86), title, 23, TEXT, false);
            label(d, Rect(456, y + 91, 1072, y + 120), a, 15, TEXT, false);
            label(d, Rect(456, y + 122, 1072, y + 151), b, 15, DIM, false);
            self.btn(d, 5903, Rect(456, y + 171, 546, y + 210), "Skip", BTN);
            if n > 0 {
                self.btn(d, 5904, Rect(834, y + 171, 938, y + 210), "Back", BTN);
            }
            let done = n + 1 == total;
            self.btn(
                d,
                if done { 5906 } else { 5905 },
                Rect(948, y + 171, 1062, y + 210),
                if done { "Done" } else { "Next" },
                BLUE,
            );
        }
        if let Some((x, y)) = self.selection.context {
            let actions = self.context_actions();
            let h = actions.len() as i32 * 40 + 12;
            let l = x.clamp(10, 1200);
            let t = (y - h).clamp(66, 830 - h);
            self.buttons.clear();
            round(d, Rect(l - 1, t - 1, l + 216, t + h + 1), DIM, 11);
            round(d, Rect(l, t, l + 215, t + h), PANEL, 10);
            for (i, (id, title)) in actions.into_iter().enumerate() {
                let top = t + 6 + i as i32 * 40;
                let r = Rect(l + 6, top, l + 209, top + 38);
                self.buttons.push((r, id));
                if self.hover == id {
                    round(d, r, BTN, 6);
                }
                label(
                    d,
                    Rect(l + 18, top, l + 202, top + 38),
                    title,
                    15,
                    TEXT,
                    false,
                );
            }
        }
        let focus = self.icons.focus_id();
        let id = if focus != 0 { focus } else { self.hover };
        if let Some(tip) = IconButtons::name(id, self.playing.is_some()) {
            if let Some((r, _)) = self.buttons.iter().find(|v| v.1 == id) {
                if focus != 0 {
                    let (l, t, r, b) = (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
                    let ring = [(l, t), (r, t), (r, b), (l, b), (l, t)];
                    d.stroke(&ring, 4., BG);
                    d.stroke(&ring, 1.8, SKY);
                }
                if self.drag == 0
                    && !self.selection.menu
                    && self.selection.context.is_none()
                    && self.icons.hint == id
                    && self.polish.step.is_none()
                    && !(id == 22 && r.0 > 100)
                {
                    let mut tip = locale::tr(tip);
                    let with_key;
                    if matches!(id, 5910..=5912) && !self.prefs.shortcuts_off {
                        with_key = format!(
                            "{tip}   •   {}",
                            studio::key_name(self.prefs.studio.keys[11 - (id - 5910)])
                        );
                        tip = &with_key;
                    }
                    let filename;
                    if (5820..=5839).contains(&id) {
                        let k = id - 5820;
                        if let Some(p) = self.prefs.studio.library.get(self.gallery.page * 20 + k) {
                            filename = format!(
                                "{}{} • Right-click to remove",
                                if self.gallery.tiles[k].as_ref().is_some_and(|v| v.is_empty()) {
                                    "Unavailable • "
                                } else {
                                    ""
                                },
                                p.file_name().unwrap_or_default().to_string_lossy()
                            );
                            tip = &filename;
                        }
                    }
                    let w = (tip.chars().count() as i32 * 8 + 20).clamp(56, 340);
                    let x = ((r.0 + r.2) / 2 - w / 2).clamp(6, 1434 - w);
                    let y = if r.1 < 40 { r.3 + 7 } else { r.1 - 35 };
                    let tip_box = Rect(x, y, x + w, y + 28);
                    round(d, tip_box, BTN, 7);
                    label(d, tip_box, tip, 13, TEXT, true);
                }
            }
        }
        if let Some(removal) = &self.removal {
            let leave = matches!(removal, studio::Removal::Leave { .. });
            let (heading, name, body, confirm) = match removal {
                studio::Removal::Leave { new_take, recover, .. } => (
                    if *new_take {
                        "Start a new take?"
                    } else {
                        "Leave the editor?"
                    },
                    if *recover {
                        "The original recording and audio stay in the recovery cache."
                    } else {
                        "Leaving releases the cached original."
                    }
                    .into(),
                    if *recover {
                        "Restart and open Home to recover the original."
                    } else {
                        "Your exported files will remain available."
                    },
                    if *new_take {
                        "Start new take"
                    } else {
                        "Leave editor"
                    },
                ),
                studio::Removal::Wallpaper(path) => (
                    "Remove wallpaper?",
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    "The original image will stay on your device.",
                    "Remove",
                ),
                studio::Removal::Workspace(_, name) => (
                    "Delete workspace?",
                    name.clone(),
                    "The editor will use Default. Your other presets and clips stay intact.",
                    "Delete",
                ),
            };
            if !canvas.end() {
                ReleaseDC(h, screen);
                return;
            }
            let (_, _, cw, ch) = viewport(h);
            soften(dc, cw, ch);
            if !canvas.begin(dc, cw, ch) {
                ReleaseDC(h, screen);
                return;
            }
            let d = &canvas;
            self.buttons.clear();
            if leave {
                d.dim(Rect(0, 0, 1440, 840));
                round(d, Rect(407, 275, 1033, 565), BTN, 22);
                round(d, Rect(408, 276, 1032, 564), PANEL, 21);
                round(d, Rect(440, 303, 486, 349), ACTIVE, 13);
                d.stroke(
                    &[(465., 315.), (453., 315.), (453., 337.), (465., 337.)],
                    2.,
                    SKY,
                );
                d.stroke(&[(459., 326.), (475., 326.)], 2., SKY);
                d.stroke(&[(469., 320.), (475., 326.), (469., 332.)], 2., SKY);
                label(d, Rect(502, 303, 1000, 349), heading, 24, TEXT, false);
                label(
                    d,
                    Rect(440, 358, 1000, 390),
                    "Unsaved edits will be lost.",
                    18,
                    TEXT,
                    false,
                );
                label(d, Rect(440, 396, 1000, 425), &name, 16, DIM, false);
                label(d, Rect(440, 425, 1000, 454), body, 16, DIM, false);
                let proceed = if matches!(removal, studio::Removal::Leave { new_take: true, .. }) {
                    7284
                } else {
                    7283
                };
                let focus = self.icons.focus_id();
                for (id, x, title, color) in [
                    (7282, 636, "Stay in editor", BTN),
                    (proceed, 824, confirm, locale::DANGER),
                ] {
                    if focus == id || id == 7282 && focus != proceed {
                        round(d, Rect(x - 3, 480, x + 179, 534), SKY, 13);
                    }
                    self.btn(d, id, Rect(x, 483, x + 176, 531), "", color);
                    label(
                        d,
                        Rect(x, 483, x + 176, 531),
                        title,
                        16,
                        if id == proceed {
                            locale::ON_DANGER
                        } else {
                            TEXT
                        },
                        true,
                    );
                }
            } else {
                round(d, Rect(417, 283, 1023, 557), 0x44444d, 21);
                round(d, Rect(418, 284, 1022, 556), PANEL, 20);
                label(d, Rect(450, 303, 990, 351), heading, 24, TEXT, false);
                round(d, Rect(450, 364, 990, 409), BTN, 9);
                label(d, Rect(466, 364, 974, 409), &name, 16, TEXT, false);
                label(d, Rect(450, 418, 990, 459), body, 15, DIM, false);
                self.btn(d, 7270, Rect(710, 481, 842, 526), "Cancel", BTN);
                self.btn(d, 7271, Rect(852, 481, 990, 526), confirm, locale::DANGER);
            }
        }
        if canvas.end() {
            if !self.dialog.open && self.removal.is_none() {
                draw_logo(dc, canvas.sx, canvas.sy);
            } else if self.dialog.open && self.section == 4 && self.removal.is_none() {
                draw_brand(dc, canvas.sx, canvas.sy, 500., 208., 58.);
            }
            self.icons.sync(
                h,
                &self.prefs,
                &self.buttons,
                canvas.sx,
                canvas.sy,
                self.playing.is_some(),
                !self.history.undo.is_empty(),
                !self.history.redo.is_empty(),
                rec,
            );
            if self.letters.menu == type_layer::Menu::Fonts {
                self.icons.font_names(&self.letters);
            }
            present(h, screen);
            self.sync_inline(h, canvas.sx, canvas.sy);
            self.canvas = Some(canvas);
        }
        ReleaseDC(h, screen);
    }
}

impl App {
    unsafe fn draw_lanes(
        &mut self,
        d: &Canvas,
        track: Track,
        tracks: studio::TracksLayout,
        dy: i32,
        order: &[usize],
    ) {
        let bottom = tracks.audio - dy - 3;
        for line in 0..=tracks.visible {
            let music = line > 0;
            let y = tracks.row(line.saturating_sub(1)) - dy;

            let list = self.clip.audio.lanes.lane(music);
            if music && list.is_empty() {
                continue;
            }
            let (top, base, id) = if music {
                (y, y + 24, 5603)
            } else {
                (tracks.video - dy, bottom, 5600)
            };
            let mut prev = Track::LEFT;
            for (k, p) in list.iter().enumerate() {
                if music && p.row != order[self.selection.first + line - 1] {
                    continue;
                }
                let (x, r) = (track.x(p.start), track.x(p.end));
                let (l, u) = (x.max(Track::LEFT), r.min(Track::RIGHT));
                if l > prev {
                    fill(d, Rect(prev, top, l.min(Track::RIGHT), base), BG);
                }
                prev = prev.max(u);
                if l >= u {
                    continue;
                }
                let selected = self.selection.active == Some((music, k));
                let linked = p.linked && self.clip.audio.lanes.group((music, k)).len() > 1;
                let c = if selected {
                    SKY
                } else if music {
                    0x31bcaa
                } else {
                    DIM
                };
                let rect = Rect(l, top, u, base);
                self.buttons.push((rect, id));
                if !music && u - l > 115 {
                    let end = (l + 260).min(u - 36);
                    round(d, Rect(l + 14, top + 2, end, base - 2), 0x14223a, 4);
                    label(
                        d,
                        Rect(l + 18, top + 2, end - 3, base - 2),
                        p.visual.as_ref().map_or("Recording", |v| v.name.as_str()),
                        12,
                        TEXT,
                        false,
                    );
                }
                if let Some(v) = p.visual.as_ref().filter(|_| music) {
                    round(
                        d,
                        rect,
                        if self.clip.audio.lanes.row_state(p.row).muted {
                            BTN
                        } else {
                            0x493765
                        },
                        5,
                    );
                    if u - l > 80 {
                        label(
                            d,
                            Rect(l + 15, top, u - 15, base),
                            &format!("{}   •   {}", time(p.end - p.start), v.name),
                            13,
                            TEXT,
                            false,
                        );
                    }
                }
                if let Some(sound) = &p.sound {
                    let muted = p.muted || self.clip.audio.lanes.row_state(p.row).muted;
                    round(d, rect, if muted { BTN } else { 0x103936 }, 5);
                    for a in (l..u).step_by(3) {
                        let from = track.tick(a).clamp(p.start, p.end - 1);
                        let to = track.tick(a + 3).clamp(from + 1, p.end);
                        let slice =
                            &sound.peaks[p.offset + from - p.start..p.offset + to - p.start];
                        let h = 1 + slice
                            .iter()
                            .step_by(slice.len().div_ceil(12))
                            .max()
                            .copied()
                            .unwrap_or(0) as i32
                            * 12
                            / 32768;
                        fill(
                            d,
                            Rect(a, y + 12 - h.min(11), (a + 1).min(u), y + 12 + h.min(11)),
                            if muted { DIM } else { 0x39aa99 },
                        );
                    }
                    if u - l > 155 {
                        let end = (l + 340).min(u - 50);
                        round(d, Rect(l + 9, y + 2, end, y + 22), 0x102627, 4);
                        label(
                            d,
                            Rect(l + 14, y + 2, end - 2, y + 22),
                            &format!(
                                "{}  {}   {}",
                                self.clip.audio.lanes.label(p.row),
                                time(p.end - p.start),
                                sound.name
                            ),
                            13,
                            TEXT,
                            false,
                        );
                    }
                }
                for y in [top, base - 2] {
                    fill(d, Rect(l, y, u, y + 2), c);
                }
                if linked && u - l > 55 {
                    let m = (u - 27) as f32;
                    let v = ((base + top) / 2) as f32;
                    for a in [-3., 3.] {
                        d.circle(m + a, v, 4., TEXT, 1.4);
                    }
                }
                let grip = ((r - x) / 3).clamp(1, 15);
                for (i, a, b) in [(1, x, x + grip), (2, r - grip, r)] {
                    if a < Track::LEFT || b > Track::RIGHT {
                        continue;
                    }
                    self.buttons.push((Rect(a, top, b, base), id + i));
                    fill(d, Rect(a, top, b, base), BG);
                    round(
                        d,
                        Rect(a + 1, top + 2, (b - 1).max(a + 2), base - 2),
                        if selected { BLUE } else { BTN },
                        3,
                    );
                    if grip >= 5 {
                        round(
                            d,
                            Rect(a + grip / 2 - 1, top + 7, a + grip / 2 + 1, base - 7),
                            TEXT,
                            1,
                        );
                    }
                }
            }
            if prev < Track::RIGHT {
                fill(d, Rect(prev, top, Track::RIGHT, base), BG);
            }
        }
    }
}

impl App {
    unsafe fn layers_panel(&mut self, d: &Canvas) {
        let row = |a: &mut Self, y: i32, items: &[(usize, &str, bool)]| {
            let width = 274 / items.len() as i32;
            for (j, &(id, name, on)) in items.iter().enumerate() {
                let x = 92 + j as i32 * width;
                a.btn(
                    d,
                    id,
                    Rect(x, y, x + width - 6, y + 33),
                    name,
                    if on { ACTIVE } else { BTN },
                );
            }
        };
        match self.tab {
            10 => row(self, 132, &[(7203, "+ Add text", false)]),
            11 => row(
                self,
                132,
                &[(7204, "+ Caption", false), (7220, "Import SRT", false)],
            ),
            _ => row(self, 132, &[(7221, "Import webcam video", false)]),
        }
        let Some(p) = self
            .selected_piece()
            .cloned()
            .filter(|p| p.panel() == self.tab)
        else {
            for (i, t) in (match self.tab {
                10 => [
                    "Add text at the playhead.",
                    "Select its track to style it.",
                    "Drag in the preview to position.",
                ],
                11 => [
                    "Add a cue or import UTF-8 SRT.",
                    "Select each cue to edit it.",
                    "Drag its edges to change timing.",
                ],
                _ => [
                    "Use the mini bar camera icon",
                    "or import footage above.",
                    "Select its track to adjust framing.",
                ],
            })
            .iter()
            .enumerate()
            {
                let y = 181 + i as i32 * 28;
                label(d, Rect(92, y, 360, y + 26), t, 14, DIM, false);
            }
            return;
        };
        let mut y = 174;
        if let Some(t) = p.typography() {
            let field = Rect(92, 174, 360, 238);
            self.buttons.push((field, 7205));
            round(
                d,
                field,
                if ((self.inline.active() || self.inline.requested) && self.inline.field <= 7205)
                    || self.hover == 7205
                {
                    SKY
                } else {
                    DIM
                },
                10,
            );
            round(d, Rect(93, 175, 359, 237), BTN, 9);
            if self.inline.field > 7205 || !self.inline.active() && !self.inline.requested {
                label(
                    d,
                    Rect(103, 178, 350, 207),
                    t.body.lines().next().unwrap_or(""),
                    15,
                    TEXT,
                    false,
                );
                label(
                    d,
                    Rect(103, 207, 350, 233),
                    "Click to edit text",
                    12,
                    DIM,
                    false,
                );
            }
            return self.typography_panel(d, &p, t);
        } else if let Some(s) = p.camera {
            row(self, y, &[(7222, s.name(), false)]);
            row(
                self,
                213,
                &[
                    (7223, &format!("Inset {}% −", s.padding), false),
                    (7224, "Inset +", false),
                ],
            );
            row(
                self,
                252,
                &[(7225, "Top left", false), (7226, "Top right", false)],
            );
            row(
                self,
                291,
                &[(7227, "Bottom left", false), (7228, "Bottom right", false)],
            );
            row(self, 330, &[(7229, "Center", false)]);
            y = 373;
        }
        row(self, y, &[(7230, "Size −", false), (7231, "Size +", false)]);
        row(
            self,
            y + 39,
            &[(7232, "Opacity −", false), (7233, "Opacity +", false)],
        );
        row(
            self,
            y + 78,
            &[(7260, "Move up", false), (7261, "Move down", false)],
        );
        label(
            d,
            Rect(92, y + 118, 360, y + 146),
            "Drag in preview to position",
            14,
            DIM,
            false,
        );
    }
    unsafe fn effect_panel(&mut self, d: &Canvas) {
        let Some(p) = self.selected_piece().cloned() else {
            label(
                d,
                Rect(92, 138, 360, 174),
                "Select a clip on the timeline",
                15,
                DIM,
                false,
            );
            label(
                d,
                Rect(92, 179, 360, 207),
                "Drag a clip to move it.",
                14,
                TEXT,
                false,
            );
            label(
                d,
                Rect(92, 208, 360, 236),
                "Drag either end to trim it.",
                14,
                TEXT,
                false,
            );
            return;
        };
        let audio = p.sound.is_some();
        let prop = p.property(self.selection.property);
        let at = self.at.clamp(p.start, p.end - 1);
        let locked = self.locked_piece();
        let name = p
            .sound
            .as_ref()
            .map(|s| s.name.as_str())
            .or_else(|| p.visual.as_ref().map(|s| s.name.as_str()))
            .unwrap_or("Recording");
        let lane = if self.selection.active.unwrap().0 {
            self.clip.audio.lanes.label(p.row)
        } else {
            "V1".to_owned()
        };
        label(
            d,
            Rect(92, 119, 360, 144),
            &format!("{lane}   {name}"),
            13,
            DIM,
            false,
        );
        if locked {
            label(d, Rect(292, 87, 360, 122), "Locked", 13, SKY, true);
        } else {
            self.btn(d, 7053, Rect(280, 88, 360, 118), "Reset all", BTN);
        }
        let advanced = self.selection.advanced;
        self.btn(
            d,
            7055,
            Rect(92, 148, 360, 176),
            if advanced {
                "Hide advanced controls"
            } else if audio {
                "Show keyframes"
            } else {
                "Show crop and keyframes"
            },
            BTN,
        );
        if advanced {
            let step = if audio { 1 } else { self.clip.preset.step() };
            self.btn(d, 7050, Rect(92, 179, 119, 206), "‹", BTN);
            self.btn(d, 7051, Rect(333, 179, 360, 206), "›", BTN);
            label(
                d,
                Rect(120, 179, 332, 206),
                &format!("{}   {}", effects::NAMES[prop], time(at - p.start)),
                13,
                SKY,
                true,
            );
            let strip = Rect(92, 212, 360, 241);
            round(d, strip, BG, 5);
            self.buttons.push((strip, 7052));
            fill(d, Rect(100, 226, 352, 227), BTN);
            let head = p.key_x(at, step);
            fill(d, Rect(head - 1, 214, head + 1, 239), RED);
            for t in p.key_times(prop) {
                let a = p.key_x(t, step) as f32;
                d.polygon(
                    &[(a - 5., 226.), (a, 220.), (a + 5., 226.), (a, 232.)],
                    if t == at { TEXT } else { SKY },
                );
            }
        }
        let props = if audio {
            8..10
        } else if advanced {
            0..8
        } else {
            0..4
        };
        for (j, i) in props.enumerate() {
            let y = if advanced {
                244 + 49 * j as i32
            } else {
                190 + 61 * j as i32
            };
            let value = p.effect(i, at);
            let (lo, hi) = effects::bounds(i);
            let keyed = p.fx.keys.contains_key(&(i, p.local(at)));
            let active = advanced && i == prop;
            label(
                d,
                Rect(92, y, 183, y + 25),
                effects::NAMES[i],
                13,
                if active { SKY } else { TEXT },
                false,
            );
            if advanced {
                self.buttons.push((Rect(92, y, 183, y + 25), 7000 + i));
            }
            self.btn(d, 7010 + i, Rect(184, y, 208, y + 25), "−", BTN);
            let number = match i {
                effects::PAN if value == 0 => "Center".to_string(),
                effects::PAN => format!("{} {}", if value < 0 { "L" } else { "R" }, value.abs()),
                _ => format!("{value}%"),
            };
            label(d, Rect(209, y, 262, y + 25), &number, 13, TEXT, true);
            self.btn(d, 7020 + i, Rect(263, y, 287, y + 25), "+", BTN);
            if advanced {
                self.btn(
                    d,
                    7030 + i,
                    Rect(292, y, 320, y + 25),
                    if keyed { "◆" } else { "◇" },
                    if keyed {
                        BLUE
                    } else if p.fx.animated(i) {
                        ACTIVE
                    } else {
                        BTN
                    },
                );
            } else if p.fx.animated(i) {
                label(d, Rect(292, y, 320, y + 25), "◆", 13, SKY, true);
            }
            let reset = Rect(330, y, 360, y + 25);
            if !locked {
                self.btn(d, 7060 + i, reset, "↺", BTN);
            } else {
                label(d, reset, "↺", 15, DIM, true);
            }
            self.effect_slider(
                d,
                if i == effects::LEVEL { 5633 } else { 7040 + i },
                y + 36,
                value,
                lo,
                hi,
            );
        }
        if audio {
            let row = self.clip.audio.lanes.row_state(p.row);
            fill(d, Rect(92, 347, 360, 348), BTN);
            label(
                d,
                Rect(92, 359, 355, 387),
                &format!("{lane} track volume     {}%", row.gain),
                14,
                TEXT,
                false,
            );
            self.effect_slider(d, 5634, 401, row.gain as i32, 0, 100);
            if p.muted || row.muted {
                label(
                    d,
                    Rect(92, 424, 360, 450),
                    if row.muted {
                        "Track muted"
                    } else {
                        "Clip muted"
                    },
                    13,
                    SKY,
                    false,
                );
            }
        }
    }
    unsafe fn effect_slider(&mut self, d: &Canvas, id: usize, y: i32, v: i32, lo: i32, hi: i32) {
        self.buttons.push((Rect(92, y - 9, 360, y + 10), id));
        round(d, Rect(98, y - 2, 354, y + 2), BTN, 2);
        let x = 98 + ((v - lo) * 256 + (hi - lo) / 2) / (hi - lo);
        let zero = if lo < 0 { 226 } else { 98 };
        if x != zero {
            round(d, Rect(x.min(zero), y - 2, x.max(zero), y + 2), SKY, 2);
        }
        d.circle(x as f32, y as f32, 5., SKY, 0.);
    }
}

impl App {
    unsafe fn transition_panel(&mut self, d: &Canvas) {
        let locked = self.clip.audio.lanes.video_lock;
        label(
            d,
            Rect(92, 128, 360, 156),
            if locked {
                "Unlock V1 to edit transitions"
            } else {
                "Drag onto a join between V1 clips"
            },
            14,
            SKY,
            false,
        );
        for (id, y, name) in [
            (7101, 164, "Fade through black"),
            (7102, 244, "Cross Dissolve (Mix)"),
        ] {
            self.btn(
                d,
                id,
                Rect(92, y, 360, y + 40),
                name,
                if self.drag == id { BLUE } else { BTN },
            );
        }
        for (y, msg) in [
            (206, "Cuts or gaps. Empty gaps stay black."),
            (286, "Touching clips need spare footage."),
            (308, "Trim an end, then close the gap."),
            (333, "Audio stays in place."),
        ] {
            label(d, Rect(92, y, 360, y + 22), msg, 13, DIM, false);
        }
        if let Some((k, j)) = self.selected_join() {
            let v = &self.clip.audio.lanes.video;
            let gap = v[k + 1].start - v[k].end;
            label(
                d,
                Rect(92, 365, 360, 395),
                &format!("{}   •   {}", j.name(), time(v[k].end)),
                15,
                TEXT,
                false,
            );
            label(
                d,
                Rect(92, 399, 226, 436),
                if gap > 0 {
                    "Fade time (s)"
                } else {
                    "Duration (s)"
                },
                14,
                TEXT,
                false,
            );
            let editing = self.selection.transition.seconds.clone();
            let value = editing
                .as_ref()
                .map_or_else(|| format!("{:.3}", j.seconds()), |s| format!("{s}|"));
            self.btn(
                d,
                7106,
                Rect(227, 399, 360, 436),
                &value,
                if editing.is_some() { ACTIVE } else { BTN },
            );
            label(
                d,
                Rect(92, 440, 360, 470),
                if editing.is_some() {
                    "Enter to apply   •   Esc to cancel"
                } else if gap > 0 {
                    "Excludes the empty gap."
                } else {
                    "Drag either edge or type seconds."
                },
                13,
                DIM,
                false,
            );
            self.btn(d, 7107, Rect(92, 482, 360, 521), "Remove transition", BTN);
        } else {
            label(
                d,
                Rect(92, 367, 360, 400),
                "Select a transition to edit its length.",
                13,
                DIM,
                false,
            );
        }
    }
    unsafe fn draw_joins(&mut self, d: &Canvas, track: Track, top: i32, bottom: i32) {
        let lanes = &self.clip.audio.lanes;
        let base = (top + 17).min(bottom - 5);
        for (&k, &j) in &lanes.joins {
            let (x, r) = self.join_pixels(track, k, j);
            let (l, u) = (x.max(Track::LEFT), r.min(Track::RIGHT));
            if l >= u {
                continue;
            }
            let selected = self.tab == 9 && self.selection.transition.selected == Some(k);
            let rect = Rect(l, top, u, base);
            round(d, rect, if selected { BLUE } else { ACTIVE }, 3);
            if u - l > 45 {
                label(d, rect, if j.mix { "Mix" } else { "Fade" }, 12, TEXT, true);
            }
            self.buttons.push((rect, 7103));
            if x >= Track::LEFT && u - l >= 8 {
                fill(d, Rect(l + 2, top + 2, l + 4, base - 2), TEXT);
                self.buttons.push((Rect(l, top, l + 7, base), 7104));
            }
            if r <= Track::RIGHT && u - l >= 8 {
                fill(d, Rect(u - 4, top + 2, u - 2, base - 2), TEXT);
                self.buttons.push((Rect(u - 7, top, u, base), 7105));
            }
        }
        if matches!(self.drag, 7101 | 7102) && !lanes.video_lock {
            for (k, pair) in lanes.video.windows(2).enumerate() {
                if self.clip.fit_join(k, self.drag == 7102, FPS / 2).is_none() {
                    continue;
                }
                let selected = self
                    .selection
                    .transition
                    .target
                    .is_some_and(|(n, _)| n == k);
                let l = (track.x(pair[0].end) - 9).max(Track::LEFT);
                let r = (track.x(pair[1].start) + 9).min(Track::RIGHT);
                if r <= l {
                    continue;
                }
                let ink = if selected { 0x31bcaa } else { SKY };
                if selected {
                    round(d, Rect(l, top, r, bottom), ink, 4);
                } else {
                    round(d, Rect(l, top, r, bottom), BG, 4);
                    fill(d, Rect(l, top, r, top + 4), ink);
                }
                if r - l > 12 {
                    label(
                        d,
                        Rect(l, top, r, bottom),
                        "+",
                        16,
                        if selected { BG } else { TEXT },
                        true,
                    );
                }
            }
        }
    }
}
