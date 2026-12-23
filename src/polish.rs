use super::*;
use canvas::Canvas;
#[derive(Default)]
pub struct Polish {
    pub step: Option<usize>,
    pub transition: Option<Instant>,
    pub snow: i32,
    last: Option<Instant>,
    pub blur: Option<usize>,
    pub last_blur: Option<Instant>,
}
pub fn elapsed(s: u64) -> String {
    if s >= 3600 {
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
pub const STEPS: &[(isize, usize, &str, &str, &str)] = &[
    (
        1,
        95,
        "Your recording bar",
        "Drag the grip to move the bar. Home opens this editor.",
        "During this tour the recording controls are only highlighted.",
    ),
    (
        2,
        95,
        "Choose a source",
        "Choose an open window or a display for Full Screen.",
        "Check the source title before recording.",
    ),
    (
        6,
        95,
        "Computer audio",
        "Choose the playback device you want to capture.",
        "Leave it off for silent system sound.",
    ),
    (
        7,
        95,
        "Microphone",
        "Select a microphone to include narration.",
        "The two audio inputs are independent.",
    ),
    (
        8,
        95,
        "Countdown",
        "Choose 3, 5 or 10 seconds to get ready.",
        "No delay starts capture immediately.",
    ),
    (
        3,
        4,
        "Record and stop",
        "Record starts the take. The clock shows elapsed recording time.",
        "Press Stop or Ctrl+Shift+F8 to return here.",
    ),
    (
        0,
        5500,
        "Trim the timeline",
        "Seek to a frame and set In or Out to limit the take.",
        "Reset trim restores the full range.",
    ),
    (
        0,
        5101,
        "Crop and frame",
        "Drag the preview edges in Crop, then apply your changes.",
        "Ratio changes the output shape. Reset framing restores both.",
    ),
    (
        0,
        10,
        "Camera zoom",
        "Add a zoom at the playhead. Drag its body to move it.",
        "Pull either end to adjust timing. The timeline slider changes only the view.",
    ),
    (
        0,
        5610,
        "Add local audio",
        "Use Add to choose audio files on this PC.",
        "Move each clip, trim its ends and adjust its volume independently.",
    ),
    (
        0,
        5612,
        "Split a clip",
        "Select a clip and move the playhead inside it before splitting.",
        "Undo and Redo let you revisit edits.",
    ),
    (
        0,
        5700,
        "Make room",
        "Drag the side or timeline divider to resize panels.",
        "Save and restore layouts in Settings under Workspace.",
    ),
    (
        0,
        5900,
        "Appearance",
        "Pick a theme here, including Christmas.",
        "Turn on Reduce motion in Settings under Motion for still decorations.",
    ),
    (
        0,
        5000,
        "Preferences",
        "Set your recording folder, capture quality and language here.",
        "Recording quality and export size are independent.",
    ),
    (
        0,
        5901,
        "Keyboard shortcuts",
        "Review editor keys here. Wheel scrolls tracks, Shift pans and Ctrl zooms.",
        "You can replay this walkthrough at any time.",
    ),
    (
        0,
        6,
        "Save your edit",
        "Choose MP4 with audio or a silent GIF and check the destination.",
        "Wait for Export saved before closing your project.",
    ),
];
impl App {
    pub unsafe fn polish_action(&mut self, h: Handle, id: usize) {
        if self.draft.is_some() || self.drag != 0 {
            return;
        }
        let mut s = self.prefs.studio.clone();
        match id {
            5900 | 5901 => {
                self.playing = None;
                self.selection.menu = false;
                self.section = if id == 5900 { 6 } else { 3 };
                self.dialog = studio::Dialog {
                    open: true,
                    ..Default::default()
                };
                SetFocus(h);
            }
            5907 => {
                s.reduced ^= true;
                self.apply_studio(s);
            }
            5908 => {
                self.playing = None;
                self.clip().framing = Default::default();
                self.preview = None;
                self.reposition = false;
                self.dimension = None;
            }
            5903 | 5906 => {
                self.polish.step = None;
                self.polish.transition = None;
                self.bar.close();
                SetFocus(h);
                s.toured = true;
                self.apply_studio(s);
            }
            5902 | 5904 | 5905 => {
                let n = match (id, self.polish.step) {
                    (5902, _) => 0,
                    (5904, Some(i)) => i.saturating_sub(1),
                    (5905, Some(i)) => i + 1,
                    _ => return,
                };
                if n >= STEPS.len() {
                    self.polish_action(h, 5906);
                    return;
                }
                self.dialog = Default::default();
                self.playing = None;
                self.dimension = None;
                self.selection.menu = false;
                self.polish.step = Some(n);
                self.polish.transition = (!s.reduced).then(Instant::now);
                let control = STEPS[n].0;
                if control == 0 {
                    self.bar.close();
                } else if self.bar.root != 0
                    || self.bar.show(h, self.sources.get(self.source), false)
                {
                    self.bar.spotlight(control);
                }
                SetForegroundWindow(h);
                SetFocus(h);
            }
            _ => {}
        }
    }
    pub unsafe fn animate_header(&mut self, h: Handle) -> bool {
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
            return false;
        }
        if let Some(t) = self.polish.transition {
            if t.elapsed().as_millis() >= 200 {
                self.polish.transition = None;
            }
            return true;
        }
        if self.prefs.studio.theme != 3
            || self.prefs.studio.reduced
            || self.dialog.open
            || self.polish.step.is_some()
            || self.playing.is_some()
            || self.recording.is_some()
            || self.countdown.is_some()
            || self.export.pending()
            || self.drag != 0
            || self.last_snow_recent()
        {
            return false;
        }
        self.polish.last = Some(Instant::now());
        self.polish.snow = (self.polish.snow + 1) % 2808;
        if let Some(d) = &self.canvas {
            let r = Rect(
                (350. * d.sx).round() as i32,
                0,
                (520. * d.sx).round() as i32,
                (55. * d.sy).round() as i32,
            );
            if d.begin_strip(VIEW, r) {
                snow(d, 0, self.polish.snow);
                if d.end() {
                    present_header(h, r);
                }
            }
        }
        false
    }
    fn last_snow_recent(&self) -> bool {
        self.polish
            .last
            .is_some_and(|t| t.elapsed().as_millis() < 90)
    }
}
pub unsafe fn star(d: &Canvas, x: f32, y: f32, size: f32) {
    for i in 0..3 {
        let (a, b) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        d.stroke(
            &[(x - a * size, y - b * size), (x + a * size, y + b * size)],
            1.25,
            0xffe8ae,
        );
    }
}
pub unsafe fn snow(d: &Canvas, left: i32, t: i32) {
    d.box_at(Rect(left, 0, left + 170, 55), 0x080809, 0);
    for i in 0..16 {
        let y = (i * 23 + t * (1 + i % 2)) % 52;
        let x = left + 9 + (i * 73 + y / 5) % 151;
        d.circle(
            x as f32,
            y as f32 + 1.,
            if i % 3 == 1 { 1.6 } else { 0.95 },
            0xd9f4fb,
            0.,
        );
    }
    star(d, (left + 33) as f32, 25., 6.);
    star(d, (left + 140) as f32, 18., 4.);
}
pub unsafe fn holly(d: &Canvas, left: i32, top: i32) {
    d.box_at(Rect(left, top, left + 51, top + 4), 0xe1f6fa, 2);
    d.box_at(Rect(left + 7, top, left + 13, top + 8), 0xe1f6fa, 3);
    let (x, y) = ((left + 51) as f32, (top + 2) as f32);
    for sign in [-1., 1.] {
        d.polygon(
            &[
                (x, y),
                (x + sign * 7., y - 7.),
                (x + sign * 16., y - 8.),
                (x + sign * 11., y - 1.),
            ],
            0x48b693,
        );
    }
    for (a, b) in [(-3., 0.), (3., 0.), (0., 4.)] {
        d.circle(x + a, y + b, 2.9, 0xf05058, 0.);
    }
}

#[cfg(test)]
#[test]
fn recording_clock() {
    for (s, label) in [
        (0, "00:00"),
        (59, "00:59"),
        (60, "01:00"),
        (3599, "59:59"),
        (3600, "01:00:00"),
        (360001, "100:00:01"),
    ] {
        assert_eq!(elapsed(s), label);
    }
}
