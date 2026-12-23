#![windows_subsystem = "windows"]
mod audio;
mod auto_zoom;
mod cache;
mod camera;
mod canvas;
mod cursor;
mod editor;
mod effects;
mod feedback;
mod layers;
mod locale;
mod polish;
mod studio;
mod type_layer;
mod updates;
mod visual;
mod wallpaper;
use feedback::*;
mod pieces;
use pieces::*;
mod timeline;
mod transitions;
use timeline::*;
mod gif;
mod history;
mod options;
use history::*;
use options::*;
mod framing;
use framing::*;
mod export;
mod model;
mod scene;
mod storage;
mod ui;
mod wgc;
mod win;
use model::*;
use std::{
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
    time::Instant,
};
use win::*;
const EDITOR_CLOSE: u32 = 0x800a;
const WIDTH: i32 = 1440;
const HEIGHT: i32 = 840;
#[derive(Default)]
struct App {
    updates: updates::Updates,
    icons: IconButtons,
    timeline: Timeline,
    view_anchor: Option<(usize, usize, usize)>,
    selection: Selection,
    scroll_origin: (i32, usize),
    history: History,
    options: Options,
    dimension: Option<(usize, usize)>,
    prefs: storage::Preferences,
    section: usize,
    bounds: Rect,
    bar: Bar,
    hotkey: bool,
    file_status: FileStatus,
    dialog: studio::Dialog,
    inline: Inline,
    letters: type_layer::Tools,
    removal: Option<studio::Removal>,
    exit_confirmed: bool,
    last_layout: usize,
    polish: polish::Polish,
    canvas: Option<canvas::Canvas>,
    tab: usize,
    hover: usize,
    drag: usize,
    draft: Option<CropDraft>,
    reposition: bool,
    pan_origin: (i32, i32, Point),
    wheel: i32,
    trim_origin: (i32, usize),
    thumbs: Vec<Vec<u32>>,
    filmstrip: [Option<((usize, usize), Vec<u32>)>; 16],
    received: usize,
    paper_tab: usize,
    gallery: wallpaper::Gallery,
    inspector_scroll: i32,
    inspector_tab: usize,
    glows: [f32; 30],
    switches: [f32; 3],
    preview: Option<(usize, Vec<u32>)>,
    sources: Vec<Source>,
    source: usize,
    clip: Arc<Clip>,
    at: usize,
    selected: usize,
    recording: Option<Instant>,
    audio: audio::Session,
    countdown: Option<PendingStart>,
    playing: Option<audio::Playback>,
    samples: usize,
    changes: usize,
    gpu: bool,
    pending: Option<Worker>,
    export: FileJob,
    capture_error: Option<String>,
    status: String,
    buttons: Vec<(Rect, usize)>,
}
#[derive(Clone, Copy)]
enum PendingStart {
    Delay(Instant, u8),
    Camera(Instant),
}
fn countdown_step(seconds: u8, elapsed: std::time::Duration) -> Option<u8> {
    let passed = elapsed.as_secs();
    if passed >= seconds as u64 {
        None
    } else {
        Some(seconds - passed as u8)
    }
}
#[cfg(test)]
#[test]
fn countdown_choices() {
    use std::time::Duration;
    for delay in [0, 3, 5, 10] {
        for second in 0..delay {
            assert_eq!(
                countdown_step(delay, Duration::from_secs(second as u64)),
                Some(delay - second)
            );
        }
        assert_eq!(
            countdown_step(delay, Duration::from_secs(delay as u64)),
            None
        );
    }
    for (ms, step) in [
        (0, Some(3)),
        (999, Some(3)),
        (1000, Some(2)),
        (2000, Some(1)),
        (2999, Some(1)),
        (3000, None),
    ] {
        assert_eq!(countdown_step(3, Duration::from_millis(ms)), step);
    }
}
fn clock(s: Instant) -> usize {
    (s.elapsed().as_secs_f64() * FPS as f64) as usize
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum KeyRoute {
    Pass,
    Consumed,
    Disabled,
    Action(usize),
}
impl App {
    fn editor_ready(&self) -> bool {
        self.recording.is_none()
            && self.countdown.is_none()
            && self.draft.is_none()
            && self.dimension.is_none()
            && !self.clip.frames.is_empty()
            && self.polish.step.is_none()
            && self.removal.is_none()
            && !self.inline.active()
            && !self.dialog.open
            && self.drag == 0
            && self.selection.context.is_none()
            && !self.selection.menu
            && !(self.tab == 9 && self.selection.transition.seconds.is_some())
    }
    fn editor_key(&self, msg: &Msg, mods: studio::Modifiers, focus: usize) -> KeyRoute {
        use KeyRoute::*;
        if !self.editor_ready() || !matches!(msg.id, 0x100..=0x102) {
            return Pass;
        }
        let repeat = msg.l & (1 << 30) != 0;
        let command = match (mods, msg.w) {
            (studio::Modifiers::Control, 90) => 93,
            (studio::Modifiers::Control, 89) | (studio::Modifiers::ControlShift, 90) => 94,
            (studio::Modifiers::Plain, key) => {
                if matches!(focus, 5304 | 5633 | 5634) && matches!(key, 36 | 37 | 39) {
                    return Pass;
                }
                let Some(index) = self.prefs.studio.keys.iter().position(|&v| v == key) else {
                    return Pass;
                };
                if self.prefs.shortcuts_off {
                    return if key == 32 && focus != 0 || msg.id != 0x100 {
                        Pass
                    } else if repeat {
                        Consumed
                    } else {
                        Disabled
                    };
                }
                match index {
                    0 => 5,
                    1 => 23,
                    2 => 24,
                    3 => 8,
                    4 => 5613,
                    5 => 5612,
                    6 => 5611,
                    7 => 5500,
                    8 => 5501,
                    9 => 5912,
                    10 => 5911,
                    11 => 5910,
                    _ => return Consumed,
                }
            }
            _ => return Pass,
        };
        if msg.id != 0x100 || repeat && !matches!(command, 23 | 24) {
            Consumed
        } else {
            Action(command)
        }
    }
    fn razor_target(&self, hit: usize) -> bool {
        self.selection.razor
            && matches!(hit, 5600..=5605)
            && self.draft.is_none()
            && self.recording.is_none()
    }
    unsafe fn pointer_for(&self, target: usize) {
        let edge = matches!(target, 5601 | 5602 | 5604 | 5605 | 7104 | 7105)
            || target >= ZOOM_BASE && (target - ZOOM_BASE) % 3 != 0;
        if self.razor_target(target) {
            razor_cursor();
        } else if target == 7340 {
            crop_cursor(
                if self
                    .selected_piece()
                    .and_then(Piece::typography)
                    .is_some_and(|t| t.align == 0)
                {
                    5165
                } else {
                    5164
                },
            );
        } else if matches!(target, 5700 | 5701) {
            crop_cursor(target - 5700 + 5160);
        } else if (5160..=5168).contains(&target) {
            crop_cursor(target);
        } else if matches!(target, 5600 | 5603 | 7052 | 7101..=7103 | 5627 | 5142)
            || target >= ZOOM_BASE && !edge
        {
            pan_cursor();
        } else {
            trim_cursor(edge);
        }
    }
    fn preview_blur(&mut self) -> bool {
        let Some(value) = self.polish.blur else {
            return false;
        };
        if value != self.clip.scene.blur
            && self
                .polish
                .last_blur
                .is_none_or(|t| t.elapsed().as_millis() >= 65)
        {
            self.apply_blur(value);
            self.polish.last_blur = Some(Instant::now());
            return true;
        }
        false
    }
    fn apply_blur(&mut self, blur: usize) {
        if self.clip().scene.set_blur(blur) {
            if self
                .clip
                .audio
                .lanes
                .music
                .iter()
                .any(|p| p.visual.is_some() && p.contains(self.at))
            {
                self.preview = None;
                return;
            }
            if self
                .clip
                .audio
                .lanes
                .primary(self.at)
                .is_some_and(|p| p.fx != effects::Effects::default())
            {
                self.preview = None;
                return;
            }
            if let Some((tick, pixels)) = &mut self.preview {
                if self.clip.audio.lanes.visible(*tick) {
                    self.clip.paint_background(pixels);
                }
            }
        }
    }
    fn clip(&mut self) -> &mut Clip {
        Arc::get_mut(&mut self.clip).unwrap()
    }
    fn stop(&mut self, h: Handle, label: &str) {
        if let Some(worker) = &self.pending {
            worker.cancel();
        }
        self.bar.lens.stop();
        if let Some(e) = self.audio.finish() {
            self.capture_error = Some(format!("Audio error • {e}"));
        }
        if let Err(e) = self.bar.lens.collect(true) {
            self.capture_error = Some(match self.capture_error.take() {
                Some(existing) => format!("{existing} • {e}"),
                None => e,
            });
        }
        self.recording = None;
        unsafe {
            self.bar.close();
            if IsIconic(h) != 0 || IsWindowVisible(h) == 0 {
                ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
            }
            SetForegroundWindow(h);
            SetFocus(h);
            if self.hotkey {
                UnregisterHotKey(h, 1);
                self.hotkey = false;
            }
        }
        if let Some(error) = self.drain() {
            if self.capture_error.is_none() {
                self.capture_error = Some(format!("Capture stopped • {error}"));
            }
        }
        self.pending = None;
        self.at = 0;
        let len = self.clip.frames.len();
        if len > 0 {
            self.clip().audio.finish_tracks(len);
            self.clip().init_recording();
            if let Err(e) = self.clip().attach_camera() {
                self.capture_error = Some(format!("Cannot open webcam cache. {e}"));
            }
            self.selection.active = Some((false, 0));
        }
        let (enabled, slow) = (!self.prefs.no_auto, self.prefs.slow);
        self.clip().build_clicks(enabled, slow);
        self.selected = 0;
        self.preview = None;
        self.status = if len > 0 {
            format!(
                "{label}   •   Not exported. Original in recovery cache.   /   {}   /   {:.1} captures/s   /   {:.1} changed frames/s   /   {} repeated slots",
                if self.gpu {
                    "Graphics Capture"
                } else {
                    "PrintWindow"
                },
                self.samples as f64 * FPS as f64 / len as f64,
                self.changes as f64 * FPS as f64 / len as f64,(len/self.clip.preset.step()).saturating_sub(self.samples)
            )
        } else {
            label.into()
        };
        unsafe {
            SetWindowTextW(h, wide("Rusty Recorder").as_ptr());
        }
    }
    unsafe fn offer_recovery(&mut self, h: Handle) {
        if !self.clip.frames.is_empty() {
            return;
        }
        for (session, preset) in storage::Scratch::interrupted() {
            let text=format!("Open this unexported recording in the editor?\n{}\n\nChoose No to keep it for later.",session.as_ref().display());
            if MessageBoxW(
                h,
                wide(&text).as_ptr(),
                wide("Recover recording").as_ptr(),
                0x124,
            ) != 6
            {
                continue;
            }
            match session.recover(preset) {
                Ok(mut take) => {
                    if let Err(e) = take.attach_camera() {
                        self.capture_error =
                            Some(format!("Screen recovered. Webcam cache unreadable. {e}"));
                    }
                    take.audio.ducking = self.prefs.studio.ducking;
                    take.build_clicks(!self.prefs.no_auto, self.prefs.slow);
                    self.clip = Arc::new(take);
                    self.selection = Selection::default();
                    self.selection.active = Some((false, 0));
                    self.tab = 8;
                    self.at = 0;
                    self.preview = None;
                    self.status = "Recovered original. Choose Export to save a file.".into();
                    SetFocus(h);
                }
                Err(e) => {
                    self.status = format!("Cannot recover this recording. The cache was kept. {e}")
                }
            }
            break;
        }
    }
    unsafe fn release_take(&mut self) {
        self.playing = None;
        self.history = Default::default();
        self.selection = Default::default();
        self.timeline = Default::default();
        self.letters = Default::default();
        self.view_anchor = None;
        self.draft = None;
        self.reposition = false;
        self.preview = None;
        self.filmstrip = Default::default();
        self.export = FileJob::Idle;
        self.file_status = Default::default();
        self.clip = Default::default();
        let preset = self.prefs.preset;
        self.clip().set_preset(preset);
        if !self.prefs.studio.wall.as_os_str().is_empty() {
            if let Ok(img) = wallpaper::load(self.prefs.studio.wall.clone()) {
                self.set_image(img);
                self.clip().scene.pad = 8;
            }
        }
        self.at = 0;
        self.selected = 0;
        self.tab = 0;
        self.inspector_scroll = 0;
        self.capture_error = None;
        self.status = "Select a visible window. Capture stays on this PC.".into();
    }
    unsafe fn return_to_bar(&mut self, h: Handle) {
        if self.bar.root == 0 && !self.bar.show(h, self.sources.get(self.source), false) {
            self.status = self.bar.failure.clone();
            self.draw(h);
            return;
        }
        if self.polish.step.take().is_some() {
            self.polish.transition = None;
            self.bar.spotlight(0);
        }
        ShowWindow(h, 0);
        SetForegroundWindow(self.bar.root);
        if !self.clip.frames.is_empty() {
            self.release_take();
        }
    }
    unsafe fn ask_leave(&mut self, h: Handle, new_take: bool, quit: bool) {
        self.playing = None;
        self.selection.context = None;
        self.letters.menu = type_layer::Menu::Closed;
        self.removal = Some(studio::Removal::Leave {
            new_take,
            quit,
            recover: self
                .clip
                .scratch
                .as_ref()
                .is_some_and(storage::Scratch::unsaved),
        });
        if IsIconic(h) != 0 || IsWindowVisible(h) == 0 {
            ShowWindow(h, 9);
        }
        SetForegroundWindow(h);
        SetFocus(h);
    }
    unsafe fn begin_take(&mut self, h: Handle) {
        let seconds = self.bar.delay.seconds();
        if seconds == 0 && !self.bar.lens.enabled() {
            self.start_recording(h);
            return;
        }
        if !self.bar.show(h, self.sources.get(self.source), true) {
            self.status = self.bar.failure.clone();
            return;
        }
        if seconds == 0 {
            self.await_camera();
            return;
        }
        if !self.show_count(h, seconds) {
            return;
        }
        self.countdown = Some(PendingStart::Delay(Instant::now(), seconds));
        self.status = format!("Recording starts in {seconds} seconds.");
    }
    fn drain(&mut self) -> Option<String> {
        let worker = self.pending.as_mut()?;
        if let Err(e) = worker.drain_clicks(&mut Arc::get_mut(&mut self.clip).unwrap().clicks) {
            self.capture_error = Some(e);
        }
        loop {
            let rx = &self.pending.as_ref()?.rx;
            let item = if self.recording.is_none() {
                match rx.recv_timeout(std::time::Duration::from_millis(250)) {
                    Ok(v) => v,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                    Err(_) => return Some("Video capture did not finish draining in time.".into()),
                }
            } else {
                match rx.try_recv() {
                    Ok(item) => item,
                    Err(mpsc::TryRecvError::Empty) => return None,
                    Err(_) => {
                        return Some(
                            "Capture worker disconnected. Check your source and storage.".into(),
                        )
                    }
                }
            };
            let sample = match item {
                Ok(v) => v,
                Err(e) => return Some(e),
            };
            self.gpu = sample.gpu;
            self.received += 1;
            self.samples += sample.fresh as usize;
            self.changes += sample.changed as usize;
            self.clip().frames = sample.frames;
            self.at = self.clip.frames.len() - 1;
        }
    }
    unsafe fn live_audio(&mut self, i: usize, choice: AudioChoice) {
        let result = match choice {
            AudioChoice::Mute => {
                if let Some(muted) = self.audio.toggle(i) {
                    self.bar.set_audio(i, muted);
                }
                return;
            }
            AudioChoice::Off => {
                self.bar.devices[i] = None;
                self.audio.off(i)
            }
            AudioChoice::Enable(endpoint) => {
                let clip = Arc::get_mut(&mut self.clip).unwrap();
                let result = clip
                    .scratch
                    .as_ref()
                    .ok_or_else(|| "Recording cache unavailable.".to_string())
                    .and_then(|folder| {
                        self.audio
                            .enable(i, endpoint.clone(), folder, &mut clip.audio)
                    });
                self.bar.devices[i] = result.is_ok().then_some(endpoint);
                result
            }
        };
        self.bar.set_audio(i, false);
        if let Err(reason) = result {
            self.status = reason;
            self.bar.audio_error(i);
        }
    }
    unsafe fn refresh_selection(&mut self, target: Target) -> bool {
        let mut items = if target.window().is_some() {
            sources()
        } else {
            choices()
        };
        items.retain(|s| s.target.window().is_some() || s.target == target);
        let index = items.iter().position(|s| s.target == target);
        self.source = index.unwrap_or(items.len());
        self.sources = items;
        if index.is_none() {
            self.capture_error =
                Some("Source unavailable. Restore it and select it again in the mini bar.".into());
        }
        index.is_some()
    }
    unsafe fn start_recording(&mut self, h: Handle) {
        let Some(target) = self.sources.get(self.source).map(|s| s.target) else {
            return;
        };
        if !self.refresh_selection(target) {
            self.bar.close();
            ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
            return;
        }
        if !self.bar.show(h, self.sources.get(self.source), true) {
            self.status = self.bar.failure.clone();
            return;
        }
        let source = &self.sources[self.source];
        if let Err(reason) = source.target.geometry(self.prefs.preset) {
            self.bar.close();
            ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
            self.capture_error = Some(reason);
            return;
        }
        let scratch = match storage::Scratch::new(self.prefs.preset) {
            Ok(dir) => dir,
            Err(e) => {
                self.bar.close();
                ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
                self.capture_error = Some(format!(
                    "Cannot start recording. Check local app storage. {e}"
                ));
                return;
            }
        };
        if source.target.window().is_none() && IsWindowVisible(h) != 0 {
            ShowWindow(h, 6);
        }
        let start = Instant::now();
        if let Err(e) = self.bar.lens.begin(&scratch, start) {
            self.cancel_countdown(h, &e);
            self.capture_error = Some(e);
            return;
        }
        self.audio = audio::Session::new(start);
        let previous = self.clip().scratch.replace(scratch.clone());
        self.clip().audio = Default::default();
        self.clip().audio.ducking = self.prefs.studio.ducking;
        for i in 0..2 {
            if let Some(device) = self.bar.devices[i].clone() {
                self.live_audio(i, AudioChoice::Enable(device));
            }
        }
        self.clip().trim = Default::default();
        self.hotkey = RegisterHotKey(h, 1, 0x4006, 0x77) != 0;
        let preset = self.prefs.preset;
        self.preview = None;
        self.clip().set_preset(preset);
        self.history = History::default();
        self.selection = Selection::default();
        self.timeline = Timeline::default();
        self.wheel = 0;
        self.export = FileJob::Idle;
        self.clip().frames.clear();
        self.clip().clicks.clear();
        self.clip().automatic.clear();
        self.clip().zooms.clear();
        self.at = 0;
        self.selected = 0;
        self.filmstrip = Default::default();
        self.received = 0;
        self.samples = 0;
        self.changes = 0;
        self.capture_error = None;
        self.recording = Some(start);
        self.bar.elapsed(0);
        self.pending = Some(record(
            self.sources[self.source].clone(),
            start,
            preset,
            scratch,
            !self.prefs.smooth_off,
        ));
        drop(previous);
        self.status = if self.hotkey {
            "Recording   /   Ctrl + Shift + F8 to stop"
        } else {
            "Recording   /   Use floating Stop"
        }
        .into();
        SetWindowTextW(h, wide("● REC   |   Rusty Recorder").as_ptr());
        if let Some(hwnd) = self.sources[self.source].target.window() {
            SetForegroundWindow(hwnd);
        }
    }
    unsafe fn await_camera(&mut self) {
        self.countdown = Some(PendingStart::Camera(Instant::now()));
        self.status = "Starting webcam…".into();
        self.bar.wait_for_camera();
    }
    unsafe fn cancel_countdown(&mut self, h: Handle, reason: &str) {
        self.countdown = None;
        self.bar.close();
        ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
        self.status = reason.into();
    }
    unsafe fn show_count(&mut self, h: Handle, step: u8) -> bool {
        if let Some(source) = self.sources.get(self.source) {
            if source.target.geometry(self.prefs.preset).is_ok()
                && self.bar.countdown_label(source.target, step)
            {
                return true;
            }
        }
        self.cancel_countdown(
            h,
            "Recording cancelled. Check the source and Windows capture exclusion.",
        );
        false
    }
    unsafe fn tick(&mut self, h: Handle) -> bool {
        if let Err(e) = self.bar.lens.collect(false) {
            self.bar.webcam_notice(&e);
            self.capture_error = Some(e);
        }
        let was_live = self.bar.lens.live();
        let camera = self.bar.lens.poll(
            self.sources.get(self.source).map(|s| s.target),
            self.bar.root,
        ).and_then(|()| match self.countdown {
            Some(PendingStart::Camera(_)) if !self.bar.lens.enabled() =>
                Err("Webcam disconnected. Select the camera again.".into()),
            Some(PendingStart::Camera(t)) if t.elapsed().as_secs() >= 8 =>
                Err("No fresh webcam frame. Select the camera again.".into()),
            _ => Ok(()),
        });
        if let Err(e) = camera {
            self.bar.lens.stop();
            self.bar.lens.failure = Some(e.clone());
            if self.countdown.is_some() {
                if (IsWindowVisible(h) == 0 || IsIconic(h) != 0)
                    && self.bar.hide_countdown()
                    && self.bar.show(h, self.sources.get(self.source), false)
                {
                    self.countdown = None;
                    self.status = e.clone();
                    self.bar.webcam_notice(&e);
                } else {
                    self.cancel_countdown(h, &e);
                }
            } else {
                self.bar.sync_webcam();
                self.bar.webcam_notice(&e);
            }
            self.capture_error = Some(e);
            return true;
        }
        if !was_live && self.bar.lens.live() {
            self.bar.sync_webcam();
            self.bar.clear_camera_notice();
        }
        if let Some(PendingStart::Camera(requested)) = self.countdown {
            if self.bar.lens.ready(requested) {
                self.countdown = None;
                self.start_recording(h);
                return true;
            }
            return false;
        }
        if let Some(PendingStart::Delay(started, last)) = self.countdown {
            if let Some(step) = countdown_step(self.bar.delay.seconds(), started.elapsed()) {
                if step != last {
                    if !self.show_count(h, step) {
                        return true;
                    }
                    self.countdown = Some(PendingStart::Delay(started, step));
                }
            } else {
                self.countdown = None;
                if !self.bar.hide_countdown() {
                    self.cancel_countdown(h, "Recording cancelled. Unable to close the countdown.");
                    return true;
                }
                if self.bar.lens.enabled() && !self.bar.lens.ready(started) {
                    self.await_camera();
                } else {
                    self.start_recording(h);
                }
                return true;
            }
        }
        if let Some(start) = self.recording {
            self.bar.elapsed(start.elapsed().as_secs());
        }
        if self.drag == 31 && self.preview_blur() {
            return true;
        }
        if self.drag == 0
            && self
                .timeline
                .guide
                .is_some_and(|(_, t)| t.elapsed().as_millis() > 380)
        {
            self.timeline.guide = None;
            return true;
        }
        let hold =
            matches!(self.icons.focus_id(), 5401 | 5403) || matches!(self.hover, 5401 | 5403);
        let exporting = self.export.pending();
        let changed = self.gallery.poll()
            | self.poll_import()
            | (self.recording.is_none() && self.updates.poll(&mut self.prefs))
            | self.export.poll(hold);
        if exporting && !self.export.pending() {
            self.status = match &self.export {
                FileJob::Finished(Ok(path), _) => format!("Export saved   •   {}", path.display()),
                FileJob::Finished(Err(_), _) => "Export failed. Original retained.".into(),
                _ => "Export cancelled. Original retained.".into(),
            };
        }
        if changed {
            return true;
        }
        if self.playing.is_some() {
            return self.advance_playback();
        }
        if self.recording.is_none() {
            return false;
        }
        for i in 0..2 {
            if self.audio.ended(i) {
                self.live_audio(i, AudioChoice::Off);
            }
        }
        let before = self.at;
        if let Some(error) = self.drain() {
            self.capture_error = Some(format!("Capture stopped • {error}"));
            self.stop(h, &error);
            return true;
        }
        self.at / 6 != before / 6
    }
    fn advance_playback(&mut self) -> bool {
        if let Some(player) = self.playing.as_mut() {
            let Ok(tick) = player.tick(&self.clip) else {
                self.playing = None;
                self.status = "Audio playback stopped. Check the output device.".into();
                return true;
            };
            let n = self.clip.sample_at(tick);
            if n >= self.clip.end_tick() {
                self.playing = None;
                return true;
            }
            if n != self.at {
                self.at = n;
                self.reveal_playhead();
                return true;
            }
        }
        false
    }
    fn delete_command(&self) -> Option<usize> {
        if self.tab == 9 && self.selected_join().is_some() {
            return Some(7107);
        }
        if self.tab == 8 && self.selection.advanced && self.selection.key_focus {
            let p = self.selected_piece()?;
            let prop = p.property(self.selection.property);
            return (p.contains(self.at) && p.fx.keys.contains_key(&(prop, p.local(self.at))))
                .then_some(7030 + prop);
        }
        if self.selected_piece().is_some() {
            return Some(5613);
        }
        (self.tab == 2 && self.selected < self.clip.zooms.len()).then_some(9)
    }
    unsafe fn action(&mut self, h: Handle, id: usize, x: i32, y: i32) {
        if self.removal.is_some() {
            if matches!(id, 7270 | 7271 | 7282 | 7283 | 7284) {
                self.finish_removal(h, matches!(id, 7271 | 7283 | 7284));
            }
            return;
        }
        let id = if id == 5613 {
            let Some(command) = self.delete_command() else {
                self.status = "Select a clip, zoom, transition or keyframe to delete.".into();
                return;
            };
            command
        } else {
            id
        };
        let x = if matches!(id,30..=33|5106..=5109|7000..=7053|5633..=5634|7300..=7305)
            && (x != 0 || self.drag == id)
        {
            x - self.prefs.studio.layout.inspector_shift()
        } else {
            x
        };
        let track = self.drag == 0
            && self.recording.is_none()
            && matches!(id,9..=15|18|25..=28|30..=39|40..=74|5105..=5137|5141|5151|5500..=5502|5630..=5631|5633..=5634|5612..=5614|5780|5820..=5839|5908|5912|6000..=6199|7000..=7053|7060..=7069|7107|7203..=7220|7222..=7261|7300..=7338);
        let before = track.then(|| Edit::capture(&self.clip));
        self.perform(h, id, x, y);
        if let Some(edit) = before {
            self.commit_edit(edit);
        }
    }
    unsafe fn perform(&mut self, h: Handle, id: usize, x: i32, y: i32) {
        self.selection.context = None;
        if !matches!(id,7206|7301..=7303|7311..=7312|7316..=7338) {
            self.letters.menu = type_layer::Menu::Closed;
        }
        match id {
            90 => {
                ShowWindow(h, 6);
                return;
            }
            91 => {
                ShowWindow(h, if IsZoomed(h) != 0 { 9 } else { 3 });
                return;
            }
            92 => {
                PostMessageW(h, 0x10, 0, 0);
                return;
            }
            _ => {}
        }
        if self.export.pending() && matches!(id, 4 | 5212..=5214) {
            self.status = "Export in progress. You can continue editing.".into();
            return;
        }
        if self.recording.is_some() {
            if id == 4 {
                self.stop(h, "Stopped. Review the timeline before exporting.");
            }
            return;
        }
        if self.countdown.is_some() {
            if id == 4 {
                self.cancel_countdown(h, "Recording cancelled.");
            }
            return;
        }
        if self.polish.step.is_some() && !matches!(id, 5903..=5906) {
            return;
        }
        if matches!(id, 5900..=5908) {
            self.polish_action(h, id);
            return;
        }
        if self.dialog.open
            && !matches!(id, 5930..=5953)
            && !matches!(id,5001..=5020|5022..=5027|5213..=5215|5702..=5779)
        {
            return;
        }
        if matches!(id, 5780 | 5820..=5839) {
            self.playing = None;
        }
        if matches!(id,5930..=5953| 5700..=5780 | 5820..=5841 | 5215) {
            self.studio_action(h, id, x, y);
            return;
        }
        if matches!(id, 28 | 40..=59) && !self.prefs.studio.wall.as_os_str().is_empty() {
            let mut s = self.prefs.studio.clone();
            s.wall.clear();
            if !self.apply_studio(s) {
                return;
            }
        }
        if id != 5610 {
            self.selection.menu = false;
        }
        if self.draft_action(id, x, y) {
            return;
        }
        if matches!(id,4|9..=17|25..=28|30|32..=33|40..=74|5100..=5150) {
            self.preview = None;
        }
        if (5303..=5304).contains(&id) {
            self.adjust_view(id, x);
            return;
        }
        if self.clip.audio.lanes.zoom_lock && (matches!(id,9..=15|18|34..=39) || id >= ZOOM_BASE)
            || self.clip.audio.lanes.video_lock && matches!(id, 5500..=5502)
        {
            self.status = "Unlock this track before editing.".into();
            return;
        }
        if id == 5913 {
            let mut prefs = self.prefs.studio.clone();
            prefs.magnet ^= true;
            let on = prefs.magnet;
            if self.apply_studio(prefs) {
                self.timeline.guide = None;
                self.status = if on { "Snapping on" } else { "Snapping off" }.into();
            }
            return;
        }
        let playing = self.playing.take().is_some();
        let count = self.clip.duration();
        match id {
            4 if self.selection.importing.is_some()=>self.status="Wait for media import to finish.".into(),
            7300..=7305 if self.drag==0&&x==0=>{},
            7200..=7220|7222..=7261|7300..=7338=>{
                self.playing=None;
                if let Err(reason)=self.layer_command(h,id,x){self.status=reason;}
            },
            7100..=7107=>self.join_action(id,x,y),
            7054=>self.tab=8,
            7055=>{self.selection.key_focus=false;self.selection.advanced^=true;self.inspector_scroll=0;},
            7052 if self.drag!=7052=>{},
            7000..=7053|7060..=7069=>{
                self.effects_action(id,x);
                self.reveal_playhead();
            },
            5630..=5632=>self.edit_link(id),
            5633|5634 if x!=0||self.drag==id=>{self.set_volume(id,x);self.reveal_playhead();},
            5910|5911=>{
                self.selection.razor=id==5911;
                if matches!(self.hover,5600..=5605){self.pointer_for(self.hover);}
            },
 5912 if count>0=>{let at=self.clip.sample_at(self.at);let markers=&mut self.clip().audio.lanes.markers;if !markers.insert(at){markers.remove(&at);}}
            6000..=6199=>self.track_control(id),
            5600..=5605 if self.drag==id=>self.drag_piece(id,x),
 5617=>self.selection.first=self.selection.first.saturating_sub(1),5618=>self.selection.first+=1,
 5610=>self.selection.menu^=true,
 5611|5620|5621|7221=>self.import_media(h,id),
 5627|7340=>self.layer_action(id,x,y),
 5212 if self.selection.importing.is_some()=>self.status="Wait for media import to finish before exporting.".into(),
 5612..=5614=>self.edit_piece(id),
 5500 if self.at<self.clip.end_tick()=>self.clip().trim.0=self.clip.sample_at(self.at),
 5501 if self.at>=self.clip.trim.0&&count>0=>self.clip().trim.1=Some((self.clip.sample_at(self.at)+self.clip.preset.step()).min(count)),
 5502=>self.clip().trim=Default::default(),
            5216=>{self.export.cancel();self.status="Export cancelled.".into();},
            5401|5403=>self.export.inspect(h),
            95=>{
 if self.bar.show(h,self.sources.get(self.source),false){ShowWindow(h,6);}else{self.status=self.bar.failure.clone();}
 },
 93|94=>self.travel(id==94),
6=>self.tab=7,
5200|5201=>self.options.gif=id==5201,
5202..=5206=>self.options.size=id-5202,
5207..=5210=>self.options.rate=id-5207,
5101|5153 if count>0=>{
 self.tab=5;self.reposition=false;self.preview=None;
 self.draft=Some(CropDraft{margins:self.clip.framing.crop,..Default::default()});
 self.status="Drag edges to crop or move the box. Enter applies, Esc cancels.".into();
}
5100..=5102 => self.tab=id-5100+4,
5103..=5104=>{self.dimension=Some((id-5103,0)); self.status="Type pixels, then Enter to apply or Esc to cancel.".into();},
5105=>{let f=&mut self.clip().framing;f.crop=[0;4];f.position=(0.,0.);},
5140=>{self.reposition ^= true;self.status=if self.reposition {"Drag the picture to reposition it. Crop or zoom to allow movement."}else{"Reposition off."}.into();},
5141=>self.clip().framing.position=(0.,0.),
5142 if self.drag==5142=>self.reposition_preview(x,y),

5110..=5121=>self.clip().framing.output=Output::Ratio(id-5110),
5130..=5137=>self.clip().framing.output=Output::Social(id-5130),
5000..=5027 | 29 =>self.settings_action(h,id),
 10..=14|18|34..=39|ZOOM_BASE.. =>{self.selection.active=None;self.zoom_action(id,x,y)},
 15 if count>0&&!self.clip.zooms.is_empty()=>{
 if MessageBoxW(h,wide("Clear all zooms from this take? The recording and saved files will stay intact.").as_ptr(),wide("Clear All Zooms").as_ptr(),0x134)==6{
 self.clip().zooms.clear();self.clip().automatic.clear();self.selected=0;self.status="Zooms cleared. Recording retained.".into();
 }}
            20..=22 => {self.tab = id - 20;if id==22{self.selection.active=None;}},
            23 | 24 if count > 0 => {
                self.at = if id == 23 {
                    self.at.saturating_sub(self.clip.preset.step())
                } else {
                    (self.at + self.clip.preset.step()).min(count - 1)
                };
                self.reveal_playhead();
            }
            25 => self.clip().scene.visible ^= true,
            26 => self.clip().scene.pulse ^= true,
            27 => self.clip().scene.hide ^= true,
            28 => { let clip=self.clip(); clip.scene=Default::default(); if clip.preset==Preset::Hd30 {clip.scene.rebuild(clip.preset);} },
            31 => {
                let blur=scene::blur_value(x);
                if self.drag==31{self.polish.blur=Some(blur);self.preview_blur();return;}
                self.apply_blur(blur);
            }
            30|32|33 => {
                let v = (x - 92).clamp(0, 268) as usize;
                let s = &mut self.clip().scene;
                match id {
                    30 => s.pad = v * 36 / 268,
                    32 => s.shadow = v * 100 / 268,
                    _ => s.size = v * 100 / 268,
                }
            }
            40..=59 => {
                let mode = self.paper_tab;
                let preset=self.clip.preset;
                let s = &mut self.clip().scene;
                s.image=None;
                s.id = id - 40 + mode * 20;
                if mode==0 && s.pad==0{s.pad=8;}
                s.rebuild(preset);
            }
            60..=67 => self.clip().scene.cursor = id - 60,
            70..=74 => self.clip().scene.effect = id - 70,
            80..=81 => self.paper_tab = id - 80,
            1 => {
                if let Some(selected)=self.sources.get(self.source){
                    self.refresh_selection(selected.target);
                }else{
                    self.sources=sources();
                    self.source=self.sources.len();
                }
            }
            2 | 3 if !self.sources.is_empty() => {
                self.sources.retain(|v|v.target.window().is_some());
 let n=self.sources.len();
 self.source=if n==0{0}else if self.source>=n{if id==2{n-1}else{0}}else{(self.source+if id==2{n-1}else{1})%n};
            }
            4 if self.sources.get(self.source).is_none() => {
                self.status="Choose a source in the mini bar before recording.".into();
            }
            4 if count>0 => self.ask_leave(h,true,false),
            4 => self.begin_take(h),
            5 if count > 0 && !playing => {
                if self.at<self.clip.trim.0||self.at + self.clip.preset.step() >= self.clip.end_tick() {
                    self.at = self.clip.trim.0;
                }
                match audio::Playback::new(self.clip.sample_at(self.at),&self.clip){
 Ok(p)=>self.playing=Some(p),
 Err(_)=>self.status="Cannot play audio. Check your Windows output device.".into()
 }
            }
            5213|5214=>{
                let result=if id==5214 {self.set_destination(None)} else{
                    match storage::pick(h,self.prefs.destination(),"Choose export folder"){
                        Ok(Some(path))=>self.set_destination(Some(path)),
                        Ok(None)=>return,
                        Err(reason)=>Err(reason)
                    }
                };
                if let Err(reason)=result{self.status=reason.clone();self.export=FileJob::Finished(Err(reason),Instant::now());}
            }
            5212 if count > 0 => {
                let warning=self.options.warning(&self.clip);
                if !warning.is_empty(){self.status=warning.into();return;}
                let dir=self.prefs.destination().to_owned();
                if let Err(reason)=storage::validate(&dir){
                    self.export=FileJob::Finished(Err(reason),Instant::now());
                    return;
                }
                let mut clip=(*self.clip).clone();
                let (w,h)=self.options.dims(&clip);
                clip.framing.output=Output::Custom(w,h);
                clip.encoding=self.options;
                self.export.start(dir,clip);
            }
            7 if count > 0 => {
                self.at=self.seek_pointer(x,false);
                if let Some((k, _)) = self
                    .clip
                    .zooms
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, z)| z.start.abs_diff(self.at))
                {
                    self.selected = k;
                }
            }
            8 if count > 0 => {
                self.at = self.clip.trim.0;
                self.reveal_playhead();
            }
            9 if !self.clip.zooms.is_empty() => {
                let k = self.selected.min(self.clip.zooms.len() - 1);
                let removed = self.clip().zooms.remove(k);
                if let Some(a) = removed.anchor {
                    self.clip().automatic.remove(&a.index);
                }
                self.selected = k.saturating_sub(1);self.status="Zoom deleted. Recording retained.".into();
            }
            _=>{}
        }
    }
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let h = open();
        if h == 0 {
            return;
        }
        let mut a = App {
            sources: sources(),
            status: "Select a visible window. Capture stays on this PC.".into(),
            ..App::default()
        };
        match storage::Preferences::load() {
            Ok(p) => {
                a.clip().set_preset(p.preset);
                a.prefs = p;
                a.prefs.studio.default_workspace();
                if a.prefs.automatic && updates::OFFICIAL.is_some() {
                    a.updates.check();
                }
            }
            Err(e) => a.storage_error(
                h,
                format!("Unable to load storage settings. Choose a folder before recording.\n{e}"),
            ),
        }
        locale::apply(&a.prefs.studio);
        if !a.prefs.studio.wall.as_os_str().is_empty() {
            a.gallery.page = a
                .prefs
                .studio
                .library
                .iter()
                .position(|p| wallpaper::same(p, &a.prefs.studio.wall))
                .unwrap_or(0)
                / 20;
            match wallpaper::load(a.prefs.studio.wall.clone()) {
                Ok(img) => {
                    a.set_image(img);
                    a.clip().scene.pad = 8;
                }
                Err(e) => a.status = e,
            }
        }
        a.switches = [1., 1., 0.];
        a.thumbs = (0..20).map(|i| scene::paper(i, 96, 72)).collect();
        if a.dialog.open || !a.bar.show(h, a.sources.get(a.source), false) {
            if !a.bar.failure.is_empty() {
                a.status = a.bar.failure.clone();
            }
            ShowWindow(h, 3);
        }
        SetTimer(h, 1, 16, 0);
        let mut msg = Msg::default();
        loop {
            let mut quit = false;
            loop {
                if GetMessageW(&mut msg, 0, 0, 0) <= 0 {
                    a.bar.close();
                    return;
                }
                if msg.hwnd == h && msg.id == EDITOR_CLOSE {
                    break;
                }
                if a.inline_message(h, &msg) {
                    continue;
                }
                let mut redraw = false;
                if a.drag != 0 && GetCapture() != h {
                    a.finish_drag();
                    trim_cursor(false);
                }
                if a.bar.lens.message(&msg) {
                    continue;
                }
                if a.bar.live_menu_message(&msg) {
                    if let Some(choice) = a.bar.take_choice(&msg) {
                        match choice {
                            Choice::Camera(_) | Choice::Style(_)
                                if a.recording.is_none() && a.countdown.is_none() =>
                            {
                                a.bar.webcam_choice(choice)
                            }
                            Choice::Audio(i, action) if a.recording.is_some() => {
                                a.live_audio(i, action)
                            }
                            Choice::Audio(i, action) if a.countdown.is_none() => {
                                a.bar.devices[i] = match action {
                                    AudioChoice::Enable(endpoint) => Some(endpoint),
                                    AudioChoice::Off => None,
                                    AudioChoice::Mute => continue,
                                };
                                a.bar.set_audio(i, false);
                            }
                            Choice::Delay(n) if a.recording.is_none() && a.countdown.is_none() => {
                                a.bar.set_delay(n)
                            }
                            Choice::Source(chosen)
                                if a.recording.is_none() && a.countdown.is_none() =>
                            {
                                if a.refresh_selection(chosen.target) {
                                    a.capture_error = None;
                                }
                                if !a.bar.show(h, a.sources.get(a.source), false) {
                                    ShowWindow(h, 3);
                                }
                                if IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
                                    a.draw(h);
                                }
                            }
                            _ => {}
                        }
                    }
                    continue;
                }
                if a.polish.step.is_some()
                    && a.bar.root != 0
                    && (msg.hwnd == a.bar.root
                        || msg.hwnd == a.bar.grip
                        || a.bar.controls().contains(&msg.hwnd))
                    && matches!(msg.id, 0x201 | 0x202 | 0x10 | 0x8002 | 0x100)
                {
                    SetFocus(h);
                    continue;
                }
                if a.bar.movement(&msg) {
                    continue;
                }
                if a.bar.root != 0
                    && (msg.hwnd == a.bar.grip
                        || msg.hwnd == a.bar.root
                        || a.bar.controls().contains(&msg.hwnd))
                {
                    if msg.id == 0x100 && msg.w == 9 {
                        a.bar.focus_next();
                        continue;
                    }
                    if matches!(msg.id, 0x201 | 0x10 | 0x8002)
                        || (msg.id == 0x100
                            && matches!(msg.w, 13 | 32 | 27)
                            && msg.l & (1 << 30) == 0)
                    {
                        if msg.id == 0x8002
                            || msg.id == 0x10
                            || (msg.id == 0x100 && msg.w == 27)
                            || msg.hwnd == a.bar.dismiss
                        {
                            if a.countdown.is_some() {
                                a.action(h, 4, 0, 0);
                            } else if a.recording.is_some() {
                                a.stop(h, "Stopped");
                            } else if msg.id == 0x100 && msg.w == 27 {
                                a.bar.close();
                                ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
                                SetForegroundWindow(h);
                            } else {
                                quit = true;
                                break;
                            }
                            a.draw(h);
                            continue;
                        }
                        if msg.hwnd == a.bar.home {
                            if IsIconic(h) != 0 || IsWindowVisible(h) == 0 {
                                ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
                            }
                            SetForegroundWindow(h);
                            if a.recording.is_none() && a.countdown.is_none() {
                                a.bar.close();
                                SetFocus(h);
                                a.offer_recovery(h);
                            }
                        } else if msg.hwnd == a.bar.record {
                            if a.recording.is_none() && a.countdown.is_none() && a.bar.lens.failure.is_some() {
                                a.bar.webcam_menu();
                                continue;
                            }
                            if a.recording.is_none()
                                && (!a.clip.frames.is_empty() || a.export.pending())
                            {
                                ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
                                SetForegroundWindow(h);
                            }
                            a.action(h, 4, 0, 0);
                            if a.recording.is_none()
                                && a.countdown.is_none()
                                && (IsIconic(h) != 0 || IsWindowVisible(h) == 0)
                            {
                                ShowWindow(h, if IsWindowVisible(h) == 0 { 3 } else { 9 });
                                a.bar.close();
                            }
                        } else if a.countdown.is_none()
                            && (a.bar.sound.contains(&msg.hwnd)
                                || msg.hwnd == a.bar.source
                                || (msg.hwnd == a.bar.webcam && a.recording.is_none())
                                || msg.hwnd == a.bar.timer)
                        {
                            a.bar.open_menu(
                                msg.hwnd,
                                a.recording.is_some(),
                                a.sources.get(a.source),
                            );
                        }
                        if IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
                            a.draw(h);
                        }
                    } else {
                        DispatchMessageW(&msg);
                    }
                    continue;
                }
                if a.bar.root != 0
                    && a.polish.step.is_none()
                    && a.recording.is_none()
                    && a.countdown.is_none()
                    && IsWindowVisible(h) != 0
                    && IsIconic(h) == 0
                {
                    a.bar.close();
                }
                a.icons.translate(h, &mut msg);
                let editor_message =
                    matches!(msg.id, 0x100..=0x102) && (msg.hwnd == h || a.icons.owns(msg.hwnd));
                let mods = if editor_message {
                    studio::Modifiers::current()
                } else {
                    studio::Modifiers::Other
                };
                let route = if editor_message {
                    a.editor_key(&msg, mods, a.icons.focus_id())
                } else {
                    KeyRoute::Pass
                };
                match msg.id {
                    _ if route != KeyRoute::Pass => {
                        if let KeyRoute::Action(id) = route {
                            SetFocus(h);
                            a.action(h, id, 0, 0);
                            redraw = true;
                        } else if route == KeyRoute::Disabled {
                            a.status =
                                "Editor shortcuts are off. Enable them in Settings → Shortcuts."
                                    .into();
                            redraw = true;
                        }
                    }
                    0x100
                        if msg.w == 27
                            && a.letters.menu != type_layer::Menu::Closed
                            && !a.dialog.open =>
                    {
                        a.letters.menu = type_layer::Menu::Closed;
                        a.inspector_scroll = 0;
                        redraw = true;
                    }
                    0x100 if a.removal.is_some() => {
                        if msg.l & (1 << 30) == 0 {
                            match msg.w {
                                9 => a.icons.tab(),
                                8 | 27 => a.finish_removal(h, false),
                                13 | 32 => a.finish_removal(
                                    h,
                                    matches!(a.icons.focus_id(), 7271 | 7283 | 7284),
                                ),
                                _ => {}
                            }
                        }
                        redraw = true;
                    }
                    0x102 | 0x204 | 0x20a | 0x20e if a.removal.is_some() => {}
                    0x100 if a.polish.step.is_some() => {
                        if msg.l & (1 << 30) == 0 {
                            let id = a.icons.focus_id();
                            match msg.w {
                                9 => a.icons.tab(),
                                27 => a.action(h, 5903, 0, 0),
                                37 => a.action(h, 5904, 0, 0),
                                13 | 32 if matches!(id, 5903..=5906) => a.action(h, id, 0, 0),
                                13 | 32 | 39 => a.action(h, 5905, 0, 0),
                                _ => {}
                            }
                            redraw = true;
                        }
                    }
                    0x20a | 0x20e if a.polish.step.is_some() || a.selection.context.is_some() => {}
                    0x100 | 0x102 if a.dialog.open => {
                        a.dialog_key(h, &msg);
                        redraw = true;
                    }
                    0x20a | 0x20e if a.dialog.open => {}
                    0x8009 => {
                        locale::apply(&a.prefs.studio);
                        redraw = true;
                    }
                    0x8003 => {
                        if IconButtons::name(msg.w, false).is_some() {
                            a.action(h, msg.w, 0, 0);
                            redraw = true;
                        }
                    }
                    0x312 if msg.w == 1 && a.recording.is_some() => {
                        a.stop(h, "Stopped");
                        redraw = true;
                    }
                    0x113 => {
                        if a.polish.step.is_none() {
                            a.bar.update_tip();
                        }
                        redraw = a.tick(h);
                        redraw |= a.animate_header(h);
                        if IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
                            redraw |= a.icons.poll_hint(a.hover);
                        }
                        let sc = &a.clip.scene;
                        for (f, on) in a.switches.iter_mut().zip([sc.visible, sc.pulse, sc.hide]) {
                            let target = if on { 1. } else { 0. };
                            if (*f - target).abs() > 0.005 {
                                *f += 0.34 * (target - *f);
                                redraw |= a.tab == 1;
                            } else {
                                *f = target;
                            }
                        }
                        for i in 1..30 {
                            let t = if a.hover == i { 1. } else { 0. };
                            let f = &mut a.glows[i];
                            if (*f - t).abs() > 0.02 {
                                *f += 0.32 * (t - *f);
                                redraw = true;
                            }
                        }
                    }
                    0x20a | 0x20e if a.recording.is_none() && a.drag == 0 => {
                        let mut pt = [msg.l as i16 as i32, (msg.l >> 16) as i16 as i32];
                        let (_, _, w, b) = viewport(h);
                        if ScreenToClient(h, &mut pt) == 0 {
                            continue;
                        }
                        let layout = a.prefs.studio.layout;
                        if (0..layout.x).contains(&(pt[0] * WIDTH / w))
                            && (56..layout.y).contains(&(pt[1] * HEIGHT / b))
                        {
                            a.inspector_scroll = (a.inspector_scroll
                                - ((msg.w >> 16) as i16 as i32) / 2)
                                .clamp(0, a.inspector_limit());
                            redraw = true;
                        } else if !a.clip.frames.is_empty()
                            && (0..Track::RIGHT).contains(&(pt[0] * WIDTH / w))
                            && (a.prefs.studio.layout.y..811).contains(&(pt[1] * HEIGHT / b))
                        {
                            a.wheel += (msg.w >> 16) as i16 as i32;
                            let steps = a.wheel / 120;
                            a.wheel %= 120;
                            if steps != 0 {
                                let horizontal = msg.id == 0x20e;
                                a.scroll_timeline(
                                    if horizontal { -steps } else { steps },
                                    horizontal || GetKeyState(16) < 0,
                                    !horizontal && GetKeyState(17) < 0,
                                );
                            }
                            redraw = steps != 0;
                        }
                    }
                    0x202 | 0x215 => {
                        if a.drag != 0 {
                            if msg.id == 0x202 && matches!(a.drag, 7101..=7105) {
                                let (ox, oy, w, b) = viewport(h);
                                a.action(
                                    h,
                                    a.drag,
                                    (msg.l as i16 as i32 - ox) * WIDTH / w,
                                    ((msg.l >> 16) as i16 as i32 - oy) * HEIGHT / b,
                                );
                                if matches!(a.drag, 7101 | 7102) {
                                    a.drop_join();
                                }
                            } else if msg.id == 0x202 && (a.drag == 31 || a.drag >= 100) {
                                let (_, _, w, b) = viewport(h);
                                a.action(
                                    h,
                                    a.drag,
                                    (msg.l as i16 as i32) * WIDTH / w,
                                    ((msg.l >> 16) as i16 as i32) * HEIGHT / b,
                                );
                            }
                            a.finish_drag();
                            trim_cursor(false);
                            ReleaseCapture();
                            redraw = true;
                        }
                    }
                    0x201 | 0x200 | 0x204 => {
                        let (ox, oy, w, b) = viewport(h);
                        let (x, y) = (
                            (msg.l as i16 as i32 - ox) * WIDTH / w,
                            ((msg.l >> 16) as i16 as i32 - oy) * HEIGHT / b,
                        );
                        let hit = a
                            .buttons
                            .iter()
                            .rev()
                            .find(|(r, _)| x >= r.0 && x < r.2 && y >= r.1 && y < r.3)
                            .map_or(0, |v| v.1);
                        let hit = if msg.id == 0x201
                            && matches!(hit, 0 | 5627)
                            && a.editor_ready()
                            && a.playing.is_none()
                            && !(a.tab == 5 && a.reposition)
                            && a.select_text_at(x, y)
                        {
                            5627
                        } else {
                            hit
                        };
                        if msg.id == 0x204 {
                            if a.drag == 0
                                && a.recording.is_none()
                                && a.countdown.is_none()
                                && !a.dialog.open
                                && a.draft.is_none()
                                && a.polish.step.is_none()
                            {
                                a.selection.context = None;
                                a.selection.menu = false;
                                if (5820..=5839).contains(&hit) {
                                    a.playing = None;
                                    a.ask_wallpaper(h, hit - 5820);
                                } else if matches!(hit, 5600..=5605) {
                                    a.playing = None;
                                    a.selection.active = None;
                                    let at = a.at;
                                    a.begin_piece(hit, x, y);
                                    a.at = at;
                                    a.selection.origin = None;
                                    if a.selection.active.is_some() {
                                        a.selection.context = Some((x, y));
                                    }
                                    SetFocus(h);
                                }
                                a.draw(h);
                            }
                            continue;
                        }
                        if msg.id == 0x201
                            && a.selection.context.take().is_some()
                            && !matches!(hit, 5630..=5632 | 5612..=5614 | 7205 | 7260..=7261)
                        {
                            a.draw(h);
                            continue;
                        }
                        a.pointer_for(if a.drag != 0 { a.drag } else { hit });
                        if hit != a.hover {
                            redraw = true;
                            a.hover = hit;
                        }
                        if msg.id == 0x201 {
                            if !matches!(hit, 5610 | 5611 | 5620 | 5621 | 7100) && a.selection.menu
                            {
                                a.selection.menu = false;
                                redraw = true;
                            }
                            if hit != 7106 {
                                a.selection.transition.seconds = None;
                            }
                            a.dimension = None;
                            if GetForegroundWindow() == h {
                                SetFocus(h);
                                redraw = true;
                            }
                        }
                        if msg.id == 0x201 && hit != 0 {
                            if a.razor_target(hit) {
                                a.selection.active = None;
                                a.begin_piece(hit, x, y);
                                a.selection.origin = None;
                                a.at = a.seek_pointer(x, true);
                                a.action(h, 5612, x, y);
                            } else {
                                if (a.draft.is_none()
                                    || matches!(hit,7|5106..=5109|5160..=5168|5303..=5304))
                                    && (matches!(hit, 7 | 30..=33 | 5106..=5109 | 5160..=5168 | 7040..=7049 | 7300..=7305 | 7340 | 7052 | 7101..=7105 | 5627 | 5633..=5634 | 5142 | 5303..=5304 | 5600..=5605 | 5700..=5701)
                                        || hit >= ZOOM_BASE)
                                    && a.recording.is_none()
                                {
                                    if (5600..=5605).contains(&hit) {
                                        a.begin_piece(hit, x, y);
                                    }
                                    if matches!(hit, 5700 | 5701) {
                                        a.dialog.divider = Some((x, y, a.prefs.studio.layout));
                                    }
                                    if hit == 7340 {
                                        a.begin_text_resize(x, y);
                                    }
                                    if hit == 5627 {
                                        a.selection.placement = a.selected_piece().map(|p| {
                                            (
                                                x,
                                                y,
                                                p.effect(effects::X, a.at),
                                                p.effect(effects::Y, a.at),
                                            )
                                        });
                                    }
                                    if hit == 5142 {
                                        a.pan_origin = (
                                            x,
                                            y,
                                            a.clip.bounded_position(a.at, a.clip.framing.position),
                                        );
                                    }
                                    if hit >= ZOOM_BASE {
                                        let z = &a.clip.zooms[(hit - ZOOM_BASE) / 3];
                                        a.trim_origin = (
                                            x,
                                            if (hit - ZOOM_BASE) % 3 != 2 {
                                                z.start
                                            } else {
                                                z.end()
                                            },
                                        );
                                    }
                                    if hit == 5304 {
                                        a.view_anchor = Some(a.zoom_anchor());
                                    }
                                    if hit == 5303 {
                                        a.begin_scroll(x);
                                    }
                                    if let Some(d) = &mut a.draft {
                                        d.anchor = (x, y, d.margins);
                                    }
                                    if !matches!(hit, 7 | 5303..=5304 | 5700..=5701 | 5106..=5109 | 5160..=5168)
                                    {
                                        a.history.dragging = Some(Edit::capture(&a.clip));
                                    }
                                    a.drag = hit;
                                    SetCapture(h);
                                }
                                a.action(h, hit, x, y);
                            }
                            redraw = true;
                        } else if msg.id == 0x200 && msg.w & 1 != 0 && a.drag != 0 {
                            a.action(h, a.drag, x, y);
                            redraw = true;
                        }
                    }
                    0x100 if a.drag != 0 => {}
                    0x100 if a.tab == 9 && a.selection.transition.seconds.is_some() => {
                        a.join_key(msg.w);
                        redraw = true;
                    }
                    0x100 if a.selection.context.is_some() => {
                        let id = a.icons.focus_id();
                        match msg.w {
                            9 => a.icons.tab(),
                            27 => a.selection.context = None,
                            13 | 32 if matches!(id, 5630..=5632 | 5612..=5614 | 7205 | 7260..=7261) => {
                                a.action(h, id, 0, 0)
                            }
                            _ => {}
                        }
                        redraw = true;
                    }
                    0x100
                        if mods == studio::Modifiers::Plain
                            && matches!(a.icons.focus_id(), 5633 | 5634)
                            && matches!(msg.w, 37 | 39 | 36 | 35) =>
                    {
                        let id = a.icons.focus_id();
                        if let Some(gain) = a.volume(id) {
                            let v = match msg.w {
                                36 => 0,
                                35 => 100,
                                37 => gain.saturating_sub(1),
                                _ => (gain + 1).min(100),
                            };
                            a.action(
                                h,
                                id,
                                a.prefs.studio.layout.inspector_shift()
                                    + 98
                                    + ((v * 256 + 50) / 100) as i32,
                                0,
                            );
                            redraw = true;
                        }
                    }
                    0x100 if a.selection.menu && matches!(msg.w, 27 | 13 | 32) => {
                        if msg.w == 27 {
                            a.selection.menu = false;
                        } else if msg.l & (1 << 30) == 0 {
                            let key = a.icons.focus_id();
                            a.action(
                                h,
                                if matches!(key, 5620 | 5621 | 7100) {
                                    key
                                } else {
                                    5611
                                },
                                0,
                                0,
                            );
                        }
                        redraw = true;
                    }
                    0x100
                        if mods == studio::Modifiers::Plain
                            && a.icons.focus_id() == 5304
                            && matches!(msg.w, 37 | 39 | 36 | 35 | 13 | 32) =>
                    {
                        let v = match msg.w {
                            37 => a.timeline.percent - 1,
                            39 => a.timeline.percent + 1,
                            35 => 100,
                            _ => 0,
                        };
                        a.adjust_view(5304, studio::VIEW_LEFT + v);
                        redraw = true;
                    }
                    0x100
                        if a.draft.is_some()
                            && (msg.w == 27 || msg.w == 13 && a.icons.focus_id() == 0) =>
                    {
                        a.action(h, if msg.w == 27 { 5152 } else { 5151 }, 0, 0);
                        redraw = true;
                    }
                    0x100 if a.dimension.is_some() => {
                        let before = Edit::capture(&a.clip);
                        a.dimension_key(msg.w);
                        a.commit_edit(before);
                        redraw = true;
                    }
                    0x100 if msg.w == 9 => {
                        a.icons.tab();
                        redraw = true;
                    }
                    0x100
                        if mods == studio::Modifiers::Plain
                            && matches!(msg.w, 13 | 32)
                            && a.icons.focus_id() != 0 =>
                    {
                        let id = a.icons.focus_id();
                        if msg.l & (1 << 30) == 0 {
                            a.action(h, id, 0, 0);
                            redraw = true;
                        }
                    }
                    0x100
                        if msg.w == 27
                            && a.icons.focus_id() != 0
                            && a.recording.is_none()
                            && a.countdown.is_none() =>
                    {
                        SetFocus(h);
                        redraw = true;
                    }
                    0x100 if msg.w == 27 && a.countdown.is_some() => {
                        a.action(h, 4, 0, 0);
                        redraw = true;
                    }
                    0x100 if msg.w == 27 && a.recording.is_some() => {
                        a.stop(h, "Recording stopped");
                        redraw = true;
                    }
                    _ => {
                        DispatchMessageW(&msg);
                        redraw = msg.id == 15 || msg.id == 0x2e0;
                    }
                }
                if a.exit_confirmed {
                    break;
                }
                if redraw
                    && a.recording.is_none()
                    && !(a.tab == 8 && a.selected_piece().is_some_and(|p| p.sound.is_some()))
                {
                    a.at = a.clip.sample_at(a.at);
                }
                if redraw && IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
                    a.draw(h);
                }
            }
            if a.exit_confirmed {
                a.bar.close();
                break;
            }
            if a.inline.active() {
                a.finish_inline(h, false);
                a.draw(h);
                continue;
            }
            if a.removal.is_some() {
                a.finish_removal(h, false);
                a.draw(h);
                continue;
            }
            if a.dialog.open {
                a.studio_action(h, 5702, 0, 0);
                a.draw(h);
                continue;
            }
            if a.countdown.is_some() || a.recording.is_some() {
                if a.bar.root != 0 {
                    ShowWindow(h, 0);
                }
                continue;
            }
            if quit && (a.export.pending() || a.selection.importing.is_some() || !a.clip.frames.is_empty()) {
                a.bar.close();
                ShowWindow(h, 9);
                SetForegroundWindow(h);
            }
            if a.selection.importing.is_some() {
                a.status = "Wait for media import to finish before closing.".into();
                a.draw(h);
                continue;
            }
            if a.export.pending() {
                a.status = "Cancel the export or wait until it finishes before closing.".into();
                a.draw(h);
                continue;
            }
            if !a.clip.frames.is_empty() {
                a.ask_leave(h, false, quit);
                a.draw(h);
                continue;
            }
            if quit {
                a.bar.close();
                break;
            }
            a.return_to_bar(h);
        }
    }
}
#[cfg(test)]
mod file_tests;
