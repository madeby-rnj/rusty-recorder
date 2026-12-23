use super::*;
use type_layer::{Menu, Typography, WEIGHTS};

unsafe fn swatch(d: &Canvas, r: Rect, color: u32) {
    d.bitmap(r, &[color | 0xff000000; 16], 4, 4, 0);
}
impl App {
    unsafe fn font_list(&mut self, d: &Canvas, t: &Typography) {
        let input = Rect(92, 287, 360, 324);
        self.buttons.push((input, 7316));
        round(d, input, if self.inline.active() { SKY } else { BTN }, 9);
        round(d, Rect(93, 288, 359, 323), BTN, 8);
        if !self.inline.active() {
            let q = &self.letters.query;
            label(
                d,
                Rect(102, 287, 350, 324),
                if q.is_empty() {
                    "Search installed fonts"
                } else {
                    q
                },
                14,
                if q.is_empty() { DIM } else { TEXT },
                false,
            );
        }
        let n = self.letters.matches.len();
        if n == 0 {
            label(
                d,
                Rect(96, 340, 356, 379),
                "No matching fonts",
                14,
                DIM,
                true,
            );
        }
        for i in 0..8 {
            let Some(family) = self.letters.family(i) else {
                break;
            };
            let id = 7320 + i;
            let y = 331 + i as i32 * 34;
            let r = Rect(92, y, 360, y + 33);
            self.buttons.push((r, id));
            let selected = family.eq_ignore_ascii_case(&t.face);
            if selected || self.hover == id || self.icons.focus_id() == id {
                round(d, r, if selected { ACTIVE } else { BTN }, 7);
            }
            label(
                d,
                Rect(100, y, 305, y + 33),
                family,
                14,
                if selected { SKY } else { TEXT },
                false,
            );
            d.font_sample(Rect(312, y, 357, y + 33), family, DIM);
        }
        let start = self.letters.first;
        if start > 0 {
            self.btn(d, 7317, Rect(92, 610, 135, 643), "‹", BTN);
        }
        if start + 8 < n {
            self.btn(d, 7318, Rect(317, 610, 360, 643), "›", BTN);
        }
        label(
            d,
            Rect(136, 610, 316, 643),
            &format!("{} / {}", start / 8 + 1, n.div_ceil(8).max(1)),
            13,
            DIM,
            true,
        );
    }
    unsafe fn text_color(&mut self, d: &Canvas, t: &Typography) {
        label(d, Rect(93, 286, 223, 322), "Text color", 15, TEXT, false);
        let r = Rect(230, 286, 360, 322);
        self.buttons.push((r, 7319));
        round(d, r, BTN, 8);
        if !self.inline.active() {
            label(d, r, &format!("#{:06X}", t.color), 15, TEXT, true);
        }
        swatch(d, Rect(94, 334, 358, 364), t.color);
        for (i, title) in ["Red", "Green", "Blue"].iter().enumerate() {
            let shift = 16 - i * 8;
            let v = (t.color >> shift) & 255;
            let y = 373 + i as i32 * 54;
            label(d, Rect(93, y, 220, y + 24), title, 14, TEXT, false);
            label(d, Rect(290, y, 358, y + 24), &v.to_string(), 14, TEXT, true);
            let base = t.color & !(255 << shift);
            let pixels: [u32; 256] =
                std::array::from_fn(|j| 0xff000000 | base | ((j as u32) << shift));
            d.bitmap(Rect(98, y + 30, 354, y + 39), &pixels, 256, 1, 0);
            self.buttons.push((Rect(92, y + 23, 360, y + 47), 7301 + i));
            let x = 98. + v as f32 * 256. / 255.;
            d.circle(x, y as f32 + 34., 7., BG, 0.);
            d.circle(x, y as f32 + 34., 5., TEXT, 0.);
        }
        self.btn(d, 7328, Rect(92, 540, 360, 573), "Done", ACTIVE);
    }
    unsafe fn text_slider(
        &mut self,
        d: &Canvas,
        y: i32,
        id: usize,
        name: &str,
        value: i32,
        max: i32,
    ) {
        label(d, Rect(92, y, 254, y + 24), name, 14, TEXT, false);
        label(
            d,
            Rect(270, y, 360, y + 24),
            &format!("{value} px"),
            14,
            DIM,
            true,
        );
        self.effect_slider(d, id, y + 34, value, if id == 7300 { 8 } else { 0 }, max);
    }
    pub(super) unsafe fn typography_panel(&mut self, d: &Canvas, p: &Piece, t: &Typography) {
        let menu = self.letters.menu;
        self.btn(
            d,
            7206,
            Rect(92, 245, 311, 279),
            "",
            if menu == Menu::Fonts { ACTIVE } else { BTN },
        );
        label(d, Rect(103, 245, 281, 279), &t.face, 14, TEXT, false);
        d.stroke(&[(288., 260.), (293., 265.), (298., 260.)], 1.6, DIM);
        self.btn(
            d,
            7311,
            Rect(317, 245, 360, 279),
            "",
            if menu == Menu::Color { ACTIVE } else { BTN },
        );
        swatch(d, Rect(326, 253, 351, 271), t.color);
        if menu == Menu::Fonts {
            return self.font_list(d, t);
        }
        if menu == Menu::Color {
            return self.text_color(d, t);
        }
        let weight = ((t.weight + 50) / 100).clamp(1, 9) as usize - 1;
        self.btn(
            d,
            7312,
            Rect(92, 286, 193, 318),
            "",
            if menu == Menu::Weight { ACTIVE } else { BTN },
        );
        label(d, Rect(99, 286, 175, 318), WEIGHTS[weight], 13, TEXT, false);
        d.stroke(&[(177., 300.), (181., 304.), (185., 300.)], 1.4, DIM);
        for (j, (id, active)) in [(7210, t.italic), (7211, t.underline)]
            .into_iter()
            .enumerate()
        {
            let x = 199 + 32 * j as i32;
            self.btn(
                d,
                id,
                Rect(x, 286, x + 30, 318),
                "",
                if active { ACTIVE } else { BTN },
            );
            let m = x as f32 + 15.;
            let c = if active { SKY } else { TEXT };
            if j == 0 {
                for (a, b, y) in [(-2., 6., 296.), (-6., 2., 308.)] {
                    d.stroke(&[(m + a, y), (m + b, y)], 1.5, c);
                }
                d.stroke(&[(m + 2., 296.), (m - 2., 308.)], 1.9, c);
            } else {
                d.stroke(
                    &[
                        (m - 5., 295.),
                        (m - 5., 302.),
                        (m - 3., 305.),
                        (m, 306.),
                        (m + 3., 305.),
                        (m + 5., 302.),
                        (m + 5., 295.),
                    ],
                    1.6,
                    c,
                );
                d.stroke(&[(m - 6., 309.), (m + 6., 309.)], 1.5, c);
            }
        }
        for i in 0..3 {
            let x = 266 + i as i32 * 32;
            let on = t.align == i;
            self.btn(
                d,
                7313 + i,
                Rect(x, 286, x + 30, 318),
                "",
                if on { ACTIVE } else { BTN },
            );
            for j in 0..4 {
                let extra = if j % 2 == 0 { 0 } else { 6 };
                let l = (x + 7 + extra * i as i32 / 2) as f32;
                let y = (296 + 4 * j) as f32;
                d.stroke(
                    &[(l, y), (l + 16. - extra as f32, y)],
                    1.5,
                    if on { SKY } else { TEXT },
                );
            }
        }
        if menu == Menu::Weight {
            for (j, name) in WEIGHTS.iter().enumerate() {
                let y = 324 + 31 * j as i32;
                self.btn(
                    d,
                    7330 + j,
                    Rect(92, y, 360, y + 29),
                    name,
                    if j == weight { ACTIVE } else { BTN },
                );
            }
            return;
        }
        self.text_slider(d, 324, 7300, "Font size", t.size, 160);
        fill(d, Rect(92, 375, 360, 376), BTN);
        label(d, Rect(92, 379, 360, 404), "Transform", 15, TEXT, false);
        let at = self.at.clamp(p.start, p.end - 1);
        for (j, i) in [effects::SCALE, effects::X, effects::Y, effects::OPACITY]
            .into_iter()
            .enumerate()
        {
            let y = 408 + j as i32 * 45;
            let v = p.effect(i, at);
            let (lo, hi) = effects::bounds(i);
            label(
                d,
                Rect(92, y, 231, y + 23),
                effects::NAMES[i],
                14,
                TEXT,
                false,
            );
            label(
                d,
                Rect(232, y, 322, y + 23),
                &format!("{v}%"),
                14,
                DIM,
                true,
            );
            let keyed = p.fx.keys.contains_key(&(i, p.local(at)));
            self.btn(
                d,
                7030 + i,
                Rect(330, y, 360, y + 24),
                if keyed { "◆" } else { "◇" },
                if keyed {
                    BLUE
                } else if p.fx.animated(i) {
                    ACTIVE
                } else {
                    BTN
                },
            );
            self.effect_slider(d, 7040 + i, y + 33, v, lo, hi);
        }
        let mut y = 593;
        if t.caption {
            self.btn(d, 7234, Rect(92, y, 222, y + 33), "Start here", BTN);
            self.btn(d, 7235, Rect(229, y, 360, y + 33), "End here", BTN);
            y += 40;
        }
        self.btn(
            d,
            7310,
            Rect(92, y, 360, y + 34),
            "Appearance & spacing",
            BTN,
        );
        let dir = if self.letters.advanced { -1. } else { 1. };
        let mid = y as f32 + 17.;
        d.stroke(
            &[
                (336., mid - 2. * dir),
                (341., mid + 3. * dir),
                (346., mid - 2. * dir),
            ],
            1.6,
            DIM,
        );
        if self.letters.advanced {
            y += 42;
            let look = match (t.outline, t.background, t.shadow) {
                (false, false, false) => "Plain",
                (false, false, true) => "Shadow",
                (true, false, false) => "Outline",
                (false, true, false) => "Boxed",
                _ => "Custom",
            };
            self.btn(
                d,
                7219,
                Rect(92, y, 360, y + 32),
                &format!("Style   ·   {look}"),
                BTN,
            );
            y += 38;
            for (j, (name, on)) in [
                ("Stroke", t.outline),
                ("Fill", t.background),
                ("Shadow", t.shadow),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 92 + 91 * j as i32;
                self.btn(
                    d,
                    7213 + j,
                    Rect(x, y, x + 85, y + 31),
                    name,
                    if on { ACTIVE } else { BTN },
                );
            }
            self.text_slider(d, y + 37, 7304, "Line spacing", t.leading, 48);
            self.text_slider(d, y + 85, 7305, "Letter spacing", t.tracking, 12);
        }
    }
}
