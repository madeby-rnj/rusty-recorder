use super::*;
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::fs::{FileExt, OpenOptionsExt},
    sync::Mutex,
    thread,
};
mod preview;
mod wasapi;
pub use preview::Playback;
pub const NAMES: [&str; 2] = ["System Audio", "Microphone"];
pub const RATE: usize = 48000;
const TICK: usize = RATE / FPS;
#[derive(Clone)]
pub struct Endpoint {
    pub id: Vec<u16>,
    pub name: String,
}
pub use wasapi::devices;
#[derive(Clone, Default)]
pub struct Tracks {
    files: [Option<Arc<File>>; 2],
    pub exclude: [bool; 2],
}
impl Tracks {
    pub fn finish_tracks(&mut self) {
        for track in &mut self.files {
            if track
                .as_ref()
                .is_some_and(|file| file.metadata().is_ok_and(|m| m.len() == 0))
            {
                *track = None;
            }
        }
    }
    pub fn present(&self, i: usize) -> bool {
        self.files[i].is_some()
    }
    pub fn enabled(&self, i: usize) -> bool {
        self.present(i) && !self.exclude[i]
    }
    pub fn audible(&self) -> bool {
        self.enabled(0) || self.enabled(1)
    }
    pub fn mix(&self, first: usize, count: usize) -> io::Result<Vec<i16>> {
        let mut mixed = vec![0i16; count * 2];
        let gain = if self.enabled(0) && self.enabled(1) {
            2
        } else {
            1
        };
        for i in 0..2 {
            if !self.enabled(i) {
                continue;
            }
            let f = self.files[i].as_ref().unwrap();
            let mut bytes = vec![0; count * 4];
            let mut offset = 0;
            while offset < bytes.len() {
                let n = f.seek_read(&mut bytes[offset..], (first * 4 + offset) as u64)?;
                if n == 0 {
                    break;
                }
                offset += n;
            }
            for (out, b) in mixed.iter_mut().zip(bytes.chunks_exact(2)) {
                *out += i16::from_le_bytes([b[0], b[1]]) / gain;
            }
        }
        Ok(mixed)
    }
}
#[derive(Default)]
struct Gate {
    events: Vec<(u64, bool)>,
    stop: Option<u64>,
}
impl Gate {
    fn muted(&self, t: u64) -> bool {
        self.stop.is_some_and(|at| t >= at)
            || self
                .events
                .partition_point(|e| e.0 <= t)
                .checked_sub(1)
                .is_some_and(|j| self.events[j].1)
    }
}
struct Sink {
    file: Arc<File>,
    gate: Arc<Mutex<Gate>>,
    epoch: u64,
    end: usize,
    run: Option<(i64, usize, usize)>,
}
impl Sink {
    fn packet(
        &mut self,
        at: u64,
        rate: usize,
        frames: usize,
        read: impl Fn(usize, usize) -> f32,
    ) -> io::Result<()> {
        let pos = ((at as i128 - self.epoch as i128) * RATE as i128 / 10_000_000) as i64;
        if rate == 0 || frames == 0 {
            return Ok(());
        }
        let (base, consumed, _) = self
            .run
            .filter(|&(base, consumed, previous_rate)| {
                previous_rate == rate
                    && pos.abs_diff(base + (consumed * RATE).div_ceil(rate) as i64) <= 8
            })
            .unwrap_or((pos, 0, rate));
        let begin = base + (consumed * RATE).div_ceil(rate) as i64;
        let last = (base + ((consumed + frames) * RATE).div_ceil(rate) as i64).max(0) as usize;
        let first = self.end.max(begin.max(0) as usize);
        self.run = Some((base, consumed + frames, rate));
        if last <= first {
            return Ok(());
        }
        let mut bytes = Vec::with_capacity((last - first) * 4);
        let gate = self.gate.lock().unwrap();
        for j in first..last {
            let src = ((j as i64 - base) as usize * rate).saturating_sub(consumed * RATE);
            let k = (src / RATE).min(frames - 1);
            let frac = (src % RATE) as f32 / RATE as f32;
            let t = self.epoch + (j as u128 * 10_000_000 / RATE as u128) as u64;
            let mute = gate.muted(t) || gate.muted(at + (k as u64 * 10_000_000 / rate as u64));
            for c in 0..2 {
                let value = if mute {
                    0.
                } else {
                    let a = read(k, c);
                    let next = (k + 1).min(frames - 1);
                    let b = if gate.muted(at + next as u64 * 10_000_000 / rate as u64) {
                        a
                    } else {
                        read(next, c)
                    };
                    a + (b - a) * frac
                };
                bytes.extend_from_slice(&((value.clamp(-1., 1.) * 32767.) as i16).to_le_bytes());
            }
        }
        drop(gate);
        let mut written = 0;
        while written < bytes.len() {
            let n = self
                .file
                .seek_write(&bytes[written..], (first * 4 + written) as u64)?;
            if n == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            written += n;
        }
        self.end = last;
        Ok(())
    }
}
#[link(name = "kernel32")]
extern "system" {
    fn QueryPerformanceCounter(v: *mut i64) -> i32;
    fn QueryPerformanceFrequency(v: *mut i64) -> i32;
}
fn now() -> u64 {
    let (mut t, mut f) = (0, 0);
    unsafe {
        QueryPerformanceFrequency(&mut f);
        QueryPerformanceCounter(&mut t);
    }
    (t as i128 * 10_000_000 / f as i128) as u64
}
struct Worker {
    gate: Arc<Mutex<Gate>>,
    thread: thread::JoinHandle<Result<(), String>>,
}
#[derive(Default)]
pub struct Session {
    workers: [Option<Worker>; 2],
    epoch: u64,
}
impl Session {
    pub fn new(start: Instant) -> Self {
        Self {
            epoch: now().saturating_sub((start.elapsed().as_nanos() / 100) as u64),
            workers: Default::default(),
        }
    }
    pub fn enable(
        &mut self,
        i: usize,
        endpoint: Endpoint,
        folder: &std::path::Path,
        tracks: &mut Tracks,
    ) -> Result<(), String> {
        let name = NAMES[i];
        if self.workers[i].is_some() {
            return Err(format!("{name} already active"));
        }
        let file = match &tracks.files[i] {
            Some(file) => file.clone(),
            None => Arc::new(
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .share_mode(0)
                    .custom_flags(0x04000000)
                    .open(folder.join(format!(".audio-{i}-{}.tmp", storage::stamp())))
                    .map_err(|e| format!("{name} storage error. {e}"))?,
            ),
        };
        let gate = Arc::new(Mutex::new(Gate::default()));
        let enabled = now();
        let mut sink = Sink {
            file: file.clone(),
            gate: gate.clone(),
            epoch: self.epoch,
            end: ((enabled.saturating_sub(self.epoch) as u128 * RATE as u128).div_ceil(10_000_000))
                as usize,
            run: None,
        };
        let thread = thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                wasapi::run(i, &endpoint, &mut sink)
                    .map_err(|e| format!("{name} unavailable. Check device and permissions. {e}"))
            })
            .map_err(|e| format!("{name} could not start. {e}"))?;
        self.workers[i] = Some(Worker { gate, thread });
        tracks.files[i] = Some(file);
        Ok(())
    }
    pub fn toggle(&self, i: usize) -> Option<bool> {
        let mut gate = self.workers[i].as_ref()?.gate.lock().unwrap();
        let t = now();
        let mute = !gate.muted(t);
        gate.events.push((t, mute));
        Some(mute)
    }
    pub fn ended(&self, i: usize) -> bool {
        self.workers[i]
            .as_ref()
            .is_some_and(|w| w.thread.is_finished())
    }
    pub fn off(&mut self, i: usize) -> Result<(), String> {
        let Some(w) = self.workers[i].take() else {
            return Ok(());
        };
        w.gate.lock().unwrap().stop.get_or_insert_with(now);
        w.thread
            .join()
            .unwrap_or_else(|_| Err(format!("{} worker stopped", NAMES[i])))
    }
    pub fn finish(&mut self) -> Option<String> {
        let end = now();
        for w in self.workers.iter().flatten() {
            w.gate.lock().unwrap().stop = Some(end);
        }
        let errors: Vec<_> = (0..2).filter_map(|i| self.off(i).err()).collect();
        (!errors.is_empty()).then(|| errors.join(" • "))
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.finish();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_device_stops_without_a_default() {
        let root = std::env::current_dir()
            .unwrap()
            .join(".build/qa77")
            .join(storage::stamp());
        std::fs::create_dir_all(&root).unwrap();
        let mut session = Session::new(Instant::now());
        let mut tracks = Tracks::default();
        session
            .enable(
                1,
                Endpoint {
                    id: wide("RustyRecorder-NoSuchEndpoint"),
                    name: "Unavailable".into(),
                },
                &root,
                &mut tracks,
            )
            .unwrap();
        let start = Instant::now();
        while !session.ended(1) {
            assert!(start.elapsed().as_secs() < 5);
            thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(session
            .off(1)
            .unwrap_err()
            .contains("Microphone unavailable"));
        assert!(!session.ended(1));
        tracks.finish_tracks();
        assert!(!tracks.audible());
        assert!(tracks.mix(0, 4800).unwrap().iter().all(|&s| s == 0));
    }
    #[test]
    fn endpoint_metadata_only() {
        for kind in 0..2 {
            let list = devices(kind).unwrap();
            assert!(list
                .iter()
                .all(|d| d.id.len() > 1 && d.id.last() == Some(&0)));
            println!("{} active endpoints for {}", list.len(), NAMES[kind]);
        }
    }
    #[test]
    fn tones_and_trim() {
        let root = std::env::current_dir()
            .unwrap()
            .join(".build/qa77")
            .join(storage::stamp());
        std::fs::create_dir_all(&root).unwrap();
        println!("Audio fixture {}", root.display());
        let mut a = App::default();
        a.clip().set_preset(Preset::Hd30);
        a.clip().framing.output = Output::Custom(320, 180);
        let mut cache = cache::Cache::new(&root, Preset::Hd30).unwrap();
        for (at, len, color) in [
            (0, 120, 0x101010),
            (120, 12, 0xffffff),
            (132, 108, 0x101010),
        ] {
            let pic = cache.store(&vec![color; 1280 * 720]).unwrap();
            a.clip().frames = cache.append(&pic, at, len, None).unwrap();
        }
        let mut tracks = Tracks::default();
        for i in 0..2 {
            let file = Arc::new(
                OpenOptions::new()
                    .create_new(true)
                    .read(true)
                    .write(true)
                    .custom_flags(0x04000000)
                    .open(root.join(format!("{i}.pcm")))
                    .unwrap(),
            );
            tracks.files[i] = Some(file.clone());
            let mute = if i == 0 { 10_000_000 } else { 25_000_000 };
            let gate = Gate {
                events: vec![(mute, true), (mute + 5_000_000, false)],
                stop: None,
            };
            let mut sink = Sink {
                file,
                gate: Arc::new(Mutex::new(gate)),
                epoch: 0,
                end: 0,
                run: None,
            };
            let rate = if i == 0 { 48000 } else { 44100 };
            let freq = if i == 0 { 440. } else { 880. };
            for packet in 0..400 {
                sink.packet(packet * 100000, rate, rate / 100, |f, _| {
                    let t = packet as f32 / 100. + f as f32 / rate as f32;
                    let tone = if (2.0..2.2).contains(&t) { 1760. } else { freq };
                    (std::f32::consts::TAU * tone * t).sin() * 0.65
                })
                .unwrap();
            }
        }
        a.clip().audio = tracks;
        a.at = 30;
        unsafe {
            a.action(0, 5500, 0, 0);
        }
        a.at = 208;
        unsafe {
            a.action(0, 5501, 0, 0);
        }
        assert_eq!(a.clip.output_frames(), 90);
        assert_eq!(a.clip.output_tick(0), 30);
        for (case, exclude) in [
            ("both", [false, false]),
            ("system", [false, true]),
            ("mic", [true, false]),
            ("off", [true, true]),
        ] {
            a.clip().audio.exclude = exclude;
            for i in 0..2 {
                if !exclude[i] && exclude[1 - i] {
                    let mute = if i == 0 { RATE } else { RATE * 5 / 2 };
                    assert!(a
                        .clip
                        .audio
                        .mix(mute, RATE / 2)
                        .unwrap()
                        .iter()
                        .all(|v| *v == 0));
                }
            }
            storage::save_named(&root, &a.clip, case, "trim", &Progress::default()).unwrap();
        }
        a.clip().audio.exclude = [false, false];
        a.clip().encoding.gif = true;
        storage::save_named(&root, &a.clip, "silent", "trim", &Progress::default()).unwrap();
    }
}

#[cfg(test)]
#[test]
fn irregular_44100_packets_keep_a_continuous_48k_clock() {
    let path = std::env::temp_dir().join(format!("rusty-packet-{}.pcm", storage::stamp()));
    let file = Arc::new(
        OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .custom_flags(0x04000000)
            .open(&path)
            .unwrap(),
    );
    let mut sink = Sink {
        file,
        gate: Default::default(),
        epoch: 0,
        end: 0,
        run: None,
    };
    let mut frames = 0usize;
    let mut pcm = Vec::new();
    for packet in 0..700 {
        let n = [128, 119, 137][packet % 3];
        sink.packet((frames as u64 * 10000000) / 44100, 44100, n, |f, _| {
            let phase = std::f64::consts::TAU * 1100. * (frames + f) as f64 / 44100.;
            (phase.sin() * 0.65) as f32
        })
        .unwrap();
        frames += n;
    }
    assert_eq!(sink.end, (frames * RATE).div_ceil(44100));
    pcm.resize(sink.end * 4, 0);
    let mut offset = 0;
    while offset < pcm.len() {
        let n = sink
            .file
            .seek_read(&mut pcm[offset..], offset as u64)
            .unwrap();
        assert_ne!(n, 0, "unexpected end of test PCM");
        offset += n;
    }
    let wave: Vec<i16> = pcm
        .chunks_exact(4)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();
    assert_eq!(wave.len(), sink.end);
    assert!(wave
        .windows(2)
        .all(|w| (w[0] as i32 - w[1] as i32).abs() < 6600));
}
