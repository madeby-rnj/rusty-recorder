#![windows_subsystem = "windows"]
mod audio;
mod cache;
mod canvas;
mod editor;
mod feedback;
mod updates;
use feedback::*;
mod timeline;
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
const WIDTH: i32 = 1440;
const HEIGHT: i32 = 840;
#[derive(Default)]
struct App {
    updates: updates::Updates,
    icons: IconButtons,
    timeline: Timeline,
    scroll_origin: (i32, usize),
    history: History,
    options: Options,
    dimension: Option<(usize, usize)>,
    prefs: storage::Preferences,
    section: usize,
    bounds: Rect,
    bar: Bar,
    hotkey: bool,
    saving: FileJob,
    file_status: FileStatus,
    path_box: PathBox,
    canvas: Option<canvas::Canvas>,
    tab: usize,
    hover: usize,
    drag: usize,
    reposition: bool,
    pan_origin: (i32, i32, Point),
    wheel: i32,
    trim_origin: (i32, usize),
    thumbs: Vec<Vec<u32>>,
    filmstrip: [Option<(usize, Vec<u32>)>; 16],
    received: usize,
    paper_tab: usize,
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
    countdown: Option<(Instant, u8)>,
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
fn countdown_step(elapsed: std::time::Duration) -> Option<u8> {
    match elapsed.as_secs() {
        0 => Some(3),
        1 => Some(2),
        2 => Some(1),
        _ => None,
    }
}
#[cfg(test)]
#[test]
fn countdown_has_three_visible_steps() {
    use std::time::Duration;
    for (ms, step) in [
        (0, Some(3)),
        (999, Some(3)),
        (1000, Some(2)),
        (2000, Some(1)),
        (2999, Some(1)),
        (3000, None),
    ] {
        assert_eq!(countdown_step(Duration::from_millis(ms)), step);
    }
}
fn clock(s: Instant) -> usize {
    (s.elapsed().as_secs_f64() * FPS as f64) as usize
}
impl App {
    fn clip(&mut self) -> &mut Clip {
        Arc::get_mut(&mut self.clip).unwrap()
    }
    fn stop(&mut self, h: Handle, label: &str) {
        if let Some(worker) = &self.pending {
            worker.cancel();
        }
        if let Some(e) = self.audio.finish() {
            self.capture_error = Some(format!("Audio error • {e}"));
        }
        self.clip().audio.finish_tracks();
        self.recording = None;
        unsafe {
            self.bar.close();
            if IsIconic(h) != 0 {
                ShowWindow(h, 9);
            }
            SetForegroundWindow(h);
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
        self.clip().zooms.retain(|z| z.start < len);
        for z in &mut self.clip().zooms {
            z.len = z.len.min(len - z.start);
        }
        self.selected = 0;
        self.preview = None;
        self.status = if len > 0 {
            format!(
                "{label}   /   Export to save   /   {}   /   {:.1} captures/s   /   {:.1} changed frames/s   /   {} repeated slots",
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
    fn drain(&mut self) -> Option<String> {
        loop {
            let item = match self.pending.as_ref()?.rx.try_recv() {
                Ok(item) => item,
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(_) if self.recording.is_none() => return None,
                Err(_) => {
                    return Some(
                        "Capture worker disconnected. Check your source and storage.".into(),
                    )
                }
            };
            let sample = match item {
                Ok(v) => v,
                Err(e) => return Some(e),
            };
            let n = sample.index;
            let cur = sample.mouse;
            if sample.clicked {
                if let Some(p) = cur {
                    if !self.prefs.no_auto {
                        let cinematic = self.prefs.slow;
                        self.selected = self.clip().add(n, Some(p), cinematic, false);
                    }
                    self.clip().clicks.push((n, p));
                }
            }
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
                let tracks = &mut Arc::get_mut(&mut self.clip).unwrap().audio;
                let result = self
                    .audio
                    .enable(i, endpoint.clone(), &self.prefs.folder, tracks);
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
    unsafe fn start_recording(&mut self, h: Handle) {
        if !self.bar.show(h, self.sources.get(self.source), true) {
            self.status = "Unable to keep recording controls out of the capture. Recording did not start.".into();
            return;
        }
        let source = &self.sources[self.source];
        if let Err(reason) = source.target.geometry(self.prefs.preset) {
            self.bar.close();
            ShowWindow(h, 9);
            self.capture_error = Some(reason);
            return;
        }
        if source.target.window().is_none() {
            ShowWindow(h, 6);
        }
        let start = Instant::now();
        self.audio = audio::Session::new(start);
        self.clip().audio = Default::default();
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
        self.timeline = Timeline::default();
        self.wheel = 0;
        self.saving = FileJob::Idle;
        self.export = FileJob::Idle;
        self.clip().frames.clear();
        self.clip().clicks.clear();
        self.clip().zooms.clear();
        self.at = 0;
        self.selected = 0;
        self.filmstrip = Default::default();
        self.received = 0;
        self.samples = 0;
        self.changes = 0;
        self.capture_error = None;
        self.recording = Some(start);
        self.pending = Some(record(
            self.sources[self.source].clone(),
            start,
            preset,
            self.prefs.folder.clone(),
            !self.prefs.smooth_off,
        ));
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
    unsafe fn tick(&mut self, h: Handle) -> bool {
        if let Some((started, last)) = self.countdown {
            if let Some(step) = countdown_step(started.elapsed()) {
                if step != last {
                    self.countdown = Some((started, step));
                    self.bar.countdown_label(step);
                }
            } else {
                self.countdown = None;
                self.start_recording(h);
                return true;
            }
        }
        let hold =
            matches!(self.icons.focus_id(), 5400..=5403) || matches!(self.hover, 5400..=5403);
        let changed = (self.recording.is_none() && self.updates.poll(&mut self.prefs))
            | self.saving.poll(hold)
            | self.export.poll(hold);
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
                return true;
            }
        }
        false
    }
    unsafe fn action(&mut self, h: Handle, id: usize, x: i32, y: i32) {
        let track = self.drag == 0
            && self.recording.is_none()
            && matches!(id,9..=15|18|25..=28|30..=39|40..=74|5105..=5137|5141|5500..=5502);
        let before = track.then(|| Edit::capture(&self.clip));
        self.perform(h, id, x, y);
        if let Some(edit) = before {
            self.commit_edit(edit);
        }
    }
    unsafe fn perform(&mut self, h: Handle, id: usize, x: i32, y: i32) {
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
                self.countdown = None;
                self.bar.close();
                ShowWindow(h, 9);
                self.status = "Recording cancelled.".into();
            }
            return;
        }
        if matches!(id,4|9..=17|25..=28|30..=33|40..=74|5100..=5150) {
            self.preview = None;
        }
        if (5300..=5303).contains(&id) {
            self.adjust_view(id, x);
            return;
        }
        let playing = self.playing.take().is_some();
        let count = self.clip.frames.len();
        match id {
            5500 if self.at<self.clip.end_tick()=>self.clip().trim.0=self.at,
 5501 if self.at>=self.clip.trim.0&&count>0=>self.clip().trim.1=Some((self.at+self.clip.preset.step()).min(count)),
 5502=>self.clip().trim=Default::default(),
 5503|5504=>self.clip().audio.exclude[id-5503]^=true,
            5216=>{self.export.cancel();self.status="Export cancelled.".into();},
            5400|5402=>self.saving.inspect(h),
            5401|5403=>self.export.inspect(h),
            95=>{
 if self.bar.show(h,self.sources.get(self.source),false){ShowWindow(h,6);}
 },
 93|94=>self.travel(id==94),
6=>self.tab=7,
5200|5201=>self.options.gif=id==5201,
5202..=5206=>self.options.size=id-5202,
5207..=5210=>self.options.rate=id-5207,
5100..=5102 => self.tab=id-5100+4,
5103..=5104=>{self.dimension=Some((id-5103,0)); self.status="Type pixels, then Enter to apply or Esc to cancel.".into();},
5105=>{let f=&mut self.clip().framing;f.crop=[0;4];f.position=(0.,0.);},
5140=>{self.reposition ^= true;self.status=if self.reposition {"Drag the picture to reposition it. Crop or zoom to allow movement."}else{"Reposition off."}.into();},
5141=>self.clip().framing.position=(0.,0.),
5142 if self.drag==5142=>self.reposition_preview(x,y),
5106..=5109=>self.clip().framing.crop[id-5106]=((x-92).clamp(0,268)*45/268) as usize,
5110..=5121=>self.clip().framing.output=Output::Ratio(id-5110),
5130..=5137=>self.clip().framing.output=Output::Social(id-5130),
5000..=5021 | 29 =>self.settings_action(h,id),
 10..=14|18|34..=39|ZOOM_BASE.. =>self.zoom_action(id,x,y),
 15 if count>0&&!self.clip.zooms.is_empty()=>{
 if MessageBoxW(h,wide("Clear all zooms from this take? The recording and saved files will stay intact.").as_ptr(),wide("Clear All Zooms").as_ptr(),0x134)==6{
 self.clip().zooms.clear();self.selected=0;self.status="Zooms cleared. Recording retained.".into();
 }}
            20..=22 => self.tab = id - 20,
            23 | 24 if count > 0 => {
                self.at = if id == 23 {
                    self.at.saturating_sub(self.clip.preset.step())
                } else {
                    (self.at + self.clip.preset.step()).min(count - 1)
                };
            }
            25 => self.clip().scene.visible ^= true,
            26 => self.clip().scene.pulse ^= true,
            27 => self.clip().scene.hide ^= true,
            28 => { let clip=self.clip(); clip.scene=Default::default(); if clip.preset==Preset::Hd30 {clip.scene.rebuild(clip.preset);} },
            30..=33 => {
                let v = (x - 92).clamp(0, 268) as usize;
                let preset=self.clip.preset;
                let s = &mut self.clip().scene;
                match id {
                    30 => s.pad = v * 36 / 268,
                    31 => {
                        s.blur = v * 100 / 268;
                        s.rebuild(preset)
                    }
                    32 => s.shadow = v * 100 / 268,
                    _ => s.size = v * 100 / 268,
                }
            }
            40..=59 => {
                let mode = self.paper_tab;
                let preset=self.clip.preset;
                let s = &mut self.clip().scene;
                s.id = id - 40 + mode * 20;
                s.rebuild(preset);
            }
            60..=67 => self.clip().scene.cursor = id - 60,
            70..=74 => self.clip().scene.effect = id - 70,
            80..=81 => self.paper_tab = id - 80,
            1 => {
                let old=self.sources.get(self.source).map(|s|s.target);
                self.sources=sources();
                self.source=self.sources.iter().position(|s|Some(s.target)==old).unwrap_or(0);
            }
            2 | 3 if !self.sources.is_empty() => {
                self.sources.retain(|v|v.target.window().is_some());
 let n=self.sources.len();
 self.source=if n==0{0}else if self.source>=n{if id==2{n-1}else{0}}else{(self.source+if id==2{n-1}else{1})%n};
            }
            4 if !self.sources.is_empty() => {
 if self.saving.pending(){self.status="Wait for the recording to finish saving.".into();return;}
 if let Err(e)=storage::validate(&self.prefs.folder){self.storage_error(h,e);return;}

                if count > 0
                    && MessageBoxW(
                        h,
                        wide("Replace this take? Export first to keep it.").as_ptr(),
                        wide("New take").as_ptr(),
                        0x134,
                    ) != 6
                {
                    return;
                }
                if !self.bar.show(h,self.sources.get(self.source),true) {
                    self.status = "Unable to keep recording controls out of the capture. Recording did not start.".into();
                    return;
                }
                self.bar.countdown_label(3);
                self.countdown = Some((Instant::now(), 3));
                self.status = "Recording starts in 3 seconds.".into();
            }
            5 if count > 0 && !playing => {
                if self.at<self.clip.trim.0||self.at + self.clip.preset.step() >= self.clip.end_tick() {
                    self.at = self.clip.trim.0;
                }
                match audio::Playback::new(self.at,&self.clip){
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
                if let Err(reason)=result{self.export=FileJob::Finished(Err(reason),Instant::now());}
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
                self.export.start(dir,clip,"Take");
            }
            7 if count > 0 => {
                self.at = self.track().tick(x);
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
            }
            9 if !self.clip.zooms.is_empty() => {
                let k = self.selected;
                self.clip().zooms.remove(k);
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
                if a.prefs.automatic && updates::OFFICIAL.is_some() {
                    a.updates.check();
                }
            }
            Err(e) => a.storage_error(
                h,
                format!("Unable to load storage settings. Choose a folder before recording.\n{e}"),
            ),
        }
        a.switches = [1., 1., 0.];
        a.thumbs = (0..20).map(|i| scene::paper(i, 0., 96, 72)).collect();
        ShowWindow(h, 3);
        SetTimer(h, 1, 16, 0);
        let mut msg = Msg::default();
        loop {
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                let mut redraw = false;
                if a.drag != 0 && GetCapture() != h {
                    a.finish_drag();
                    trim_cursor(false);
                }
                if a.bar.live_menu_message(&msg) {
                    if let Some((i, choice)) = a.bar.take_choice(&msg) {
                        a.live_audio(i, choice);
                    }
                    continue;
                }
                if a.bar.movement(&msg) {
                    continue;
                }
                if a.bar.root != 0
                    && [
                        a.bar.grip,
                        a.bar.root,
                        a.bar.source,
                        a.bar.sound[0],
                        a.bar.sound[1],
                        a.bar.record,
                        a.bar.home,
                        a.bar.dismiss,
                    ]
                    .contains(&msg.hwnd)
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
                            } else {
                                a.bar.close();
                                ShowWindow(h, 9);
                                SetForegroundWindow(h);
                            }
                            a.draw(h);
                            continue;
                        }
                        if msg.hwnd == a.bar.home {
                            if IsIconic(h) != 0 {
                                ShowWindow(h, 9);
                            }
                            SetForegroundWindow(h);
                            if a.recording.is_none() && a.countdown.is_none() {
                                a.bar.close();
                            }
                        } else if msg.hwnd == a.bar.record {
                            if a.recording.is_none()
                                && (!a.clip.frames.is_empty()
                                    || a.saving.pending()
                                    || a.export.pending())
                            {
                                ShowWindow(h, 9);
                                SetForegroundWindow(h);
                            }
                            a.action(h, 4, 0, 0);
                            if a.recording.is_none() && a.countdown.is_none() && IsIconic(h) != 0 {
                                ShowWindow(h, 9);
                                a.bar.close();
                            }
                        } else if let Some(i) = a.bar.sound.iter().position(|v| *v == msg.hwnd) {
                            if a.recording.is_some() {
                                a.bar.live_menu(i);
                            } else if a.countdown.is_none() {
                                a.bar.choose_audio(i);
                            }
                        } else if msg.hwnd == a.bar.source
                            && a.recording.is_none()
                            && a.countdown.is_none()
                        {
                            let mut items = choices();
                            if let Some(i) = a.bar.pick(&items) {
                                let chosen = items[i].clone();
                                items.retain(|v| v.target.window().is_some());
                                if chosen.target.window().is_none() {
                                    items.push(chosen.clone());
                                }
                                a.source = items
                                    .iter()
                                    .position(|v| v.target == chosen.target)
                                    .unwrap();
                                a.sources = items;
                                a.bar.show(h, a.sources.get(a.source), false);
                            }
                        }
                        if IsIconic(h) == 0 {
                            a.draw(h);
                        }
                    } else {
                        DispatchMessageW(&msg);
                    }
                    continue;
                }
                if a.bar.root != 0
                    && a.recording.is_none()
                    && a.countdown.is_none()
                    && IsIconic(h) == 0
                {
                    a.bar.close();
                }
                if a.path_box.handles(&msg) {
                    DispatchMessageW(&msg);
                    continue;
                }
                a.icons.translate(h, &mut msg);
                match msg.id {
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
                        a.bar.update_tip();
                        redraw = a.tick(h);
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
                    0x20a if a.recording.is_none() && a.drag == 0 && !a.clip.frames.is_empty() => {
                        let mut pt = [msg.l as i16 as i32, (msg.l >> 16) as i16 as i32];
                        let (_, _, w, b) = viewport(h);
                        if ScreenToClient(h, &mut pt) != 0
                            && (Track::LEFT..Track::RIGHT).contains(&(pt[0] * WIDTH / w))
                            && (658..811).contains(&(pt[1] * HEIGHT / b))
                        {
                            a.wheel += (msg.w >> 16) as i16 as i32;
                            let steps = a.wheel / 120;
                            a.wheel %= 120;
                            a.playing = None;
                            a.at =
                                a.at.saturating_add_signed((-steps * 6) as isize)
                                    .min(a.clip.frames.len() - 1);
                            redraw = steps != 0;
                        }
                    }
                    0x202 | 0x215 => {
                        if a.drag != 0 {
                            if msg.id == 0x202 && a.drag >= 100 {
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
                    0x201 | 0x200 => {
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
                        let edge = |v: usize| v >= ZOOM_BASE && (v - ZOOM_BASE) % 3 != 0;
                        if hit == 5142 || a.drag == 5142 {
                            pan_cursor()
                        } else {
                            trim_cursor(edge(hit) || edge(a.drag));
                        }
                        if hit != a.hover {
                            redraw = true;
                            a.hover = hit;
                        }
                        if msg.id == 0x201 {
                            a.dimension = None;
                            if a.icons.focus_id() != 0 || a.path_box.focused() {
                                SetFocus(h);
                                redraw = true;
                            }
                        }
                        if msg.id == 0x201 && hit != 0 {
                            if (matches!(hit, 7 | 30..=33 | 5106..=5109 | 5142 | 5303) || edge(hit))
                                && a.recording.is_none()
                            {
                                if hit == 5142 {
                                    a.pan_origin = (
                                        x,
                                        y,
                                        a.clip.bounded_position(a.at, a.clip.framing.position),
                                    );
                                }
                                if edge(hit) {
                                    let z = &a.clip.zooms[(hit - ZOOM_BASE) / 3];
                                    a.trim_origin = (
                                        x,
                                        if (hit - ZOOM_BASE) % 3 == 1 {
                                            z.start
                                        } else {
                                            z.end()
                                        },
                                    );
                                }
                                if hit == 5303 {
                                    a.begin_scroll(x);
                                }
                                if !matches!(hit, 7 | 5303) {
                                    a.history.dragging = Some(Edit::capture(&a.clip));
                                }
                                a.drag = hit;
                                SetCapture(h);
                            }
                            a.action(h, hit, x, y);
                            redraw = true;
                        } else if msg.id == 0x200 && msg.w & 1 != 0 && a.drag != 0 {
                            a.action(h, a.drag, x, y);
                            redraw = true;
                        }
                    }
                    0x100 if a.drag != 0 => {}
                    0x100 if a.dimension.is_some() => {
                        let before = Edit::capture(&a.clip);
                        a.dimension_key(msg.w);
                        a.commit_edit(before);
                        redraw = true;
                    }
                    0x100
                        if matches!(msg.w, 89 | 90)
                            && GetKeyState(17) < 0
                            && !a.prefs.shortcuts_off =>
                    {
                        a.travel(msg.w == 89 || GetKeyState(16) < 0);
                        redraw = true;
                    }
                    0x100 if msg.w == 9 => {
                        a.icons.tab();
                        redraw = true;
                    }
                    0x100 if matches!(msg.w, 13 | 32) && a.icons.focus_id() != 0 => {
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
                    0x100 if msg.w == 32 && !a.prefs.shortcuts_off => {
                        a.action(h, 5, 0, 0);
                        redraw = true;
                    }
                    0x100 if !a.prefs.shortcuts_off && matches!(msg.w, 37 | 39 | 36 | 46) => {
                        let id = match msg.w {
                            37 => 23,
                            39 => 24,
                            36 => 8,
                            _ if a.tab == 2 => 9,
                            _ => 0,
                        };
                        if id != 0 {
                            a.action(h, id, 0, 0);
                            redraw = true;
                        }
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
                if redraw && a.recording.is_none() {
                    a.at = a.clip.sample_at(a.at);
                }
                if redraw && IsIconic(h) == 0 {
                    a.draw(h);
                }
            }
            if a.countdown.is_some() {
                a.action(h, 4, 0, 0);
                a.draw(h);
                continue;
            }
            if a.recording.is_some() {
                a.stop(h, "Stopped");
                a.draw(h);
                continue;
            }
            if a.saving.pending() {
                a.status = "Finishing the local recording. Close again after saving.".into();
                a.draw(h);
                continue;
            }
            if a.export.pending() {
                a.status = "Cancel the export or wait until it finishes before closing.".into();
                a.draw(h);
                continue;
            }
            if !a.clip.frames.is_empty() {
                if MessageBoxW(h,wide("Closing discards the editable take. Saved files stay on disk. Close anyway?").as_ptr(),wide("Rusty Recorder").as_ptr(),0x134)!=6{
 // Resume the message loop without losing the take.
 continue;
 }
            }
            break;
        }
    }
}
#[cfg(test)]
mod file_tests;
