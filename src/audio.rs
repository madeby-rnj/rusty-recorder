use super::*;
use std::{fs::File, io, os::windows::fs::FileExt, sync::Mutex, thread};
#[cfg(test)]
use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
mod ducking;
pub use ducking::Ducking;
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
    pub ducking: Ducking,
    pub lanes: Lanes,
    files: [Option<Arc<File>>; 2],
    peaks: [Arc<Mutex<Vec<u16>>>; 2],
}
impl Tracks {
    pub fn reopen(dir: &std::path::Path, len: usize) -> io::Result<Self> {
        let mut tracks = Self::default();
        for (i, name) in storage::PCM.iter().enumerate() {
            let path = dir.join(name);
            if path.try_exists()? {
                use std::io::Read;
                let mut file = File::open(path)?;
                let mut peaks = Vec::new();
                let mut buffer = vec![0; TICK * 4 * 64];
                let mut remaining = file.metadata()?.len().min((len * TICK * 4) as u64) as usize;
                while remaining > 0 {
                    let n = remaining.min(buffer.len());
                    file.read_exact(&mut buffer[..n])?;
                    peaks.extend(buffer[..n].chunks(TICK * 4).map(|tick| {
                        tick.chunks_exact(2)
                            .map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs())
                            .max()
                            .unwrap_or(0)
                    }));
                    remaining -= n;
                }
                tracks.peaks[i] = Arc::new(Mutex::new(peaks));
                tracks.files[i] = Some(Arc::new(file));
            }
        }
        tracks.finish_tracks(len);
        Ok(tracks)
    }
    pub fn finish_tracks(&mut self, len: usize) {
        for channel in 0..2 {
            let Some(file) = self.files[channel].take() else {
                continue;
            };
            if len == 0 || file.metadata().is_ok_and(|m| m.len() == 0) {
                continue;
            }
            let mut peaks = std::mem::take(&mut *self.peaks[channel].lock().unwrap());
            peaks.resize(len, 0);
            let sound = Arc::new(Sound {
                file,
                name: NAMES[channel].into(),
                peaks,
            });
            let mut p = Piece::new(0, len, Some(sound));
            p.row = self.lanes.music.len();
            p.family = 1;
            p.channel = Some(channel);
            p.linked = true;

            self.lanes.music.push(p);
        }
    }
    #[cfg(test)]
    pub fn channel_row(&self, i: usize) -> Option<usize> {
        self.lanes
            .music
            .iter()
            .find(|p| p.channel == Some(i))
            .map(|p| p.row)
    }
    fn active(&self, p: &Piece) -> bool {
        let row = self.lanes.row_state(p.row);
        p.sound.is_some()
            && !p.muted
            && !row.muted
            && (p.fx.animated(effects::LEVEL) || p.effect(effects::LEVEL, p.start) > 0)
            && row.gain != 0
    }
    pub fn audible(&self) -> bool {
        self.lanes.music.iter().any(|p| self.active(p))
    }
    fn accumulate(
        &self,
        first: usize,
        count: usize,
        mic_only: bool,
        duck: Option<&ducking::Envelope>,
    ) -> io::Result<(Vec<i64>, Vec<usize>)> {
        let mut mixed = vec![0i64; count * 2];
        let mut voices = vec![0usize; count];
        for p in self
            .lanes
            .music
            .iter()
            .filter(|p| p.end * TICK > first && p.start * TICK < first + count)
        {
            if (mic_only && p.channel != Some(1)) || !self.active(p) {
                continue;
            }
            let Some(s) = &p.sound else { continue };
            let start = first.max(p.start * TICK);
            let end = (first + count).min(p.end * TICK);
            let mut bytes = vec![0; (end - start) * 4];
            let base = (p.offset * TICK + start - p.start * TICK) * 4;
            let mut n = 0;
            while n < bytes.len() {
                let read = s.file.seek_read(&mut bytes[n..], (base + n) as u64)?;
                if read == 0 {
                    if p.channel.is_some() {
                        break;
                    }
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                n += read;
            }
            let track_gain = self.lanes.row_state(p.row).gain as f64 / 100.;
            let mut i = 0;
            while i < end - start {
                let source = base / 4 + i;
                let tick = source / TICK;
                let sub = source % TICK;
                let n = (TICK - sub).min(end - start - i);
                let level = p.fx.value(effects::LEVEL, tick);
                let dl = (p.fx.value(effects::LEVEL, tick + 1) - level) / TICK as f64;
                let pan = p.fx.value(effects::PAN, tick);
                let dp = (p.fx.value(effects::PAN, tick + 1) - pan) / TICK as f64;
                for j in 0..n {
                    let frac = (sub + j) as f64;
                    let gain = track_gain * (level + dl * frac) / 100.;
                    let balance = (pan + dp * frac) / 100.;
                    let frame = start - first + i + j;
                    let gain = if p.channel == Some(0) {
                        gain * duck.map_or(1., |d| d.gain(first + frame))
                    } else {
                        gain
                    };
                    voices[frame] += 1;
                    for c in 0..2 {
                        let b = (i + j) * 4 + c * 2;
                        let v = i16::from_le_bytes([bytes[b], bytes[b + 1]]);
                        let channel = if c == 0 {
                            1. - balance.max(0.)
                        } else {
                            1. + balance.min(0.)
                        };
                        mixed[frame * 2 + c] += (v as f64 * gain * channel).round() as i64;
                    }
                }
                i += n;
            }
        }
        Ok((mixed, voices))
    }
    pub fn mix(&self, first: usize, count: usize) -> io::Result<Vec<i16>> {
        let envelope = ducking::Envelope::new(self, first, count)?;
        let (mixed, voices) = self.accumulate(first, count, false, envelope.as_ref())?;
        let mut out = Vec::with_capacity(mixed.len());
        for (pair, n) in mixed.chunks_exact(2).zip(voices) {
            let peak = pair[0].abs().max(pair[1].abs());
            let excess = peak - 24576;
            if n > 1 && excess > 0 {
                let limited = 24576 + excess * 8191 / (excess + 8191);
                out.extend(pair.iter().map(|v| (v * limited / peak) as i16));
            } else {
                out.extend(
                    pair.iter()
                        .map(|&v| v.clamp(i16::MIN as i64, i16::MAX as i64) as i16),
                );
            }
        }
        Ok(out)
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
    peaks: Arc<Mutex<Vec<u16>>>,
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
        let mut peaks = self.peaks.lock().unwrap();
        if peaks.len() < last.div_ceil(TICK) {
            peaks.resize(last.div_ceil(TICK), 0);
        }
        for (i, b) in bytes.chunks_exact(2).enumerate() {
            let peak = &mut peaks[(first + i / 2) / TICK];
            *peak = (*peak).max(i16::from_le_bytes([b[0], b[1]]).unsigned_abs());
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
        folder: &storage::Scratch,
        tracks: &mut Tracks,
    ) -> Result<(), String> {
        let name = NAMES[i];
        if self.workers[i].is_some() {
            return Err(format!("{name} already active"));
        }
        let file = match &tracks.files[i] {
            Some(file) => file.clone(),
            None => Arc::new(
                folder
                    .part(storage::PCM[i])
                    .map_err(|e| format!("{name} storage error. {e}"))?,
            ),
        };
        tracks.files[i] = Some(file.clone());
        let gate = Arc::new(Mutex::new(Gate::default()));
        let enabled = now();
        let mut sink = Sink {
            peaks: tracks.peaks[i].clone(),
            file,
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
                &storage::Scratch::create(&root, Preset::Hd30).unwrap(),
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
        tracks.finish_tracks(0);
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
                peaks: tracks.peaks[i].clone(),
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
        tracks.finish_tracks(a.clip.frames.len());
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
            for (row, muted) in exclude.into_iter().enumerate() {
                a.clip().audio.lanes.rows.entry(row).or_default().muted = muted;
            }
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
        a.clip().audio.lanes.rows.clear();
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
        peaks: Default::default(),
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
