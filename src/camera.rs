use super::*;
use export::device::Frame;
use std::{
    fs::File,
    io::{self, Write},
    thread,
};
pub fn parts(index: usize) -> [String; 2] {
    let stem = if index == 0 {
        "webcam".to_owned()
    } else {
        format!("webcam-{index}")
    };
    [format!("{stem}.nv12"), format!("{stem}.xy")]
}
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub shape: usize,
    pub padding: usize,
    pub scale: i32,
    pub x: i32,
    pub y: i32,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            shape: 3,
            padding: 3,
            scale: 25,
            x: 50,
            y: 50,
        }
    }
}
impl Style {
    pub fn name(self) -> &'static str {
        ["Rectangle", "Square", "Rounded", "Circle"][self.shape]
    }
    pub fn crop(self, w: usize, h: usize) -> (usize, usize) {
        if self.shape % 2 == 1 {
            (w.min(h), w.min(h))
        } else {
            (w, h)
        }
    }
    pub fn radius(self, (w, h): (usize, usize)) -> usize {
        match self.shape {
            2 => w.min(h) / 6,
            3 => w.min(h) / 2,
            _ => 0,
        }
    }
    pub fn inside(self, x: usize, y: usize, (w, h): (usize, usize)) -> bool {
        let r = self.radius((w, h));
        let dx = r.saturating_sub(x.min(w - 1 - x));
        let dy = r.saturating_sub(y.min(h - 1 - y));
        dx * dx + dy * dy <= r * r
    }
}
impl Style {
    pub fn apply(self, fx: &mut effects::Effects) {
        fx.set(effects::SCALE, 0, self.scale);
        fx.set(effects::X, 0, self.x);
        fx.set(effects::Y, 0, self.y);
    }
}
impl Piece {
    pub fn set_camera(&mut self, s: Style) {
        self.camera = Some(s);
        s.apply(&mut self.fx);
    }
}
pub struct Recorder {
    start: Instant,
    send: mpsc::SyncSender<(u64, Frame, Style)>,
    writer: thread::JoinHandle<io::Result<()>>,
    cutoff: mpsc::Sender<u64>,
    last: Option<u64>,
    pub dropped: usize,
}
const HEADER: u64 = 32;
impl Recorder {
    pub fn new(
        scratch: &storage::Scratch,
        start: Instant,
        (w, h): (usize, usize),
        s: Style,
    ) -> io::Result<Self> {
        let mut index = 0;
        let (mut file, mut motion) = loop {
            let [video, xy] = parts(index);
            if scratch.as_ref().join(&video).try_exists()? {
                index += 1;
                continue;
            }
            match scratch.part(&video) {
                Ok(file) => break (file, scratch.part(&xy)?),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => index += 1,
                Err(e) => return Err(e),
            }
        };
        for v in [
            0x31434d52,
            w as i32,
            h as i32,
            s.shape as i32,
            s.padding as i32,
            s.scale,
            s.x,
            s.y,
        ] {
            file.write_all(&v.to_le_bytes())?
        }
        let (send, rx) = mpsc::sync_channel::<(u64, Frame, Style)>(4);
        let folder = wide(&scratch.as_ref().to_string_lossy());
        let (cutoff, end) = mpsc::channel::<u64>();
        let writer = thread::Builder::new().spawn(move || {
            let mut budget = 0u64;
            let mut previous = (s.x, s.y);
            for (tick, f, style) in rx {
                let len = f.data.len() as u64 + 8;
                if budget < len {
                    let mut free = 0;
                    if unsafe { cache::GetDiskFreeSpaceExW(folder.as_ptr(), &mut free, 0, 0) } == 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                    budget = free.saturating_sub(256 << 20).min(32 << 20);
                    if budget < len {
                        return Err(io::Error::other("Low disk space"));
                    }
                }
                if (f.w, f.h) != (w, h) {
                    return Err(io::Error::other("Camera format changed"));
                }
                file.write_all(&tick.to_le_bytes())?;
                file.write_all(&f.data)?;
                if previous != (style.x, style.y) {
                    motion.write_all(&tick.to_le_bytes())?;
                    motion.write_all(&[style.x as i8 as u8, style.y as i8 as u8])?;
                    previous = (style.x, style.y);
                }
                budget -= len;
            }
            if let Ok(tick) = end.recv() {
                motion.write_all(&tick.to_le_bytes())?;
                motion.write_all(&[127, 127])?;
            }
            file.sync_data()?;
            motion.sync_data()
        })?;
        Ok(Self {
            start,
            send,
            writer,
            cutoff,
            last: None,
            dropped: 0,
        })
    }
    pub fn push(&mut self, frame: Frame, style: Style) -> Result<(), String> {
        let Some(dt) = frame.time.checked_duration_since(self.start) else {
            return Ok(());
        };
        let tick = (dt.as_secs_f64() * FPS as f64).round() as u64;
        if self.last.is_some_and(|t| t >= tick) {
            return Ok(());
        }
        match self.send.try_send((tick, frame, style)) {
            Ok(()) => self.last = Some(tick),
            Err(mpsc::TrySendError::Full(_)) => self.dropped += 1,
            Err(_) => return Err("Webcam cache write failed. Check available storage.".into()),
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn finish(self) -> Result<(), String> {
        self.seal(Instant::now()).finish()
    }
    pub fn seal(self, stop: Instant) -> Closing {
        let end =
            (stop.saturating_duration_since(self.start).as_secs_f64() * FPS as f64).ceil() as u64;
        if let Some(last) = self.last {
            let _ = self.cutoff.send(end.max(last + 1));
        }
        Closing {
            worker: self.writer,
            empty: self.last.is_none(),
            dropped: self.dropped,
        }
    }
}
pub struct Closing {
    worker: thread::JoinHandle<io::Result<()>>,
    empty: bool,
    dropped: usize,
}
impl Closing {
    pub fn done(&self) -> bool {
        self.worker.is_finished()
    }
    pub fn finish(self) -> Result<(), String> {
        self.worker
            .join()
            .map_err(|_| "Webcam writer interrupted.")?
            .map_err(|e| format!("Webcam storage error: {e}"))?;
        if self.empty {
            return Err("No webcam frames received during the take.".into());
        }
        if self.dropped > 0 {
            return Err(format!(
                "Webcam cache busy. {} camera frames skipped.",
                self.dropped
            ));
        }
        Ok(())
    }
}
pub struct Frames {
    file: File,
    len: u64,
    count: u64,
}
impl Frames {
    fn tick(&self, i: u64) -> io::Result<u64> {
        let mut b = [0; 8];
        cache::read(&self.file, HEADER + i * self.len, &mut b)?;
        Ok(u64::from_le_bytes(b))
    }
    pub fn read(&self, t: usize, out: &mut Vec<u8>) -> io::Result<bool> {
        let (mut a, mut b) = (0, self.count);
        while a < b {
            let mid = a + (b - a) / 2;
            if self.tick(mid)? <= t as u64 {
                a = mid + 1
            } else {
                b = mid
            }
        }
        if a == 0 {
            return Ok(false);
        }
        out.resize(self.len as usize - 8, 0);
        cache::read(&self.file, HEADER + (a - 1) * self.len + 8, out)?;
        Ok(true)
    }
}
impl Clip {
    pub fn attach_camera(&mut self) -> io::Result<()> {
        let Some(dir) = &self.scratch else {
            return Ok(());
        };
        let folder = dir.as_ref().to_owned();
        let row = self.audio.lanes.music.last().map_or(0, |p| p.row + 1);
        let mut error = None;
        for index in 0.. {
            let [video, xy] = parts(index);
            let path = folder.join(video);
            if !path.try_exists()? {
                break;
            }
            if let Err(e) = self.attach_segment(path, folder.join(xy), row) {
                error.get_or_insert(e);
            }
        }
        error.map_or(Ok(()), Err)
    }
    fn attach_segment(
        &mut self,
        path: std::path::PathBuf,
        motion: std::path::PathBuf,
        row: usize,
    ) -> io::Result<()> {
        let file = File::open(path)?;
        let mut header = [0u8; 32];
        cache::read(&file, 0, &mut header)?;
        let mut fields = [0i32; 8];
        for (dst, b) in fields.iter_mut().zip(header.chunks_exact(4)) {
            *dst = i32::from_le_bytes(b.try_into().unwrap())
        }
        let [0x31434d52, w @ 2..=1920, h @ 2..=1080, shape @ 0..=3, pad @ 0..=25, scale @ 1..=100, x, y] =
            fields
        else {
            return Err(io::Error::other("Invalid webcam header"));
        };
        if w % 2 != 0 || h % 2 != 0 {
            return Err(io::Error::other("Invalid camera size"));
        }
        let len = (w * h * 3 / 2 + 8) as u64;
        let count = (file.metadata()?.len() - HEADER) / len;
        if count == 0 {
            return Ok(());
        }
        let frames = Frames { file, len, count };
        let step = self.preset.step();
        let start = (frames.tick(0)? as usize).div_ceil(step) * step;
        let end = (frames.tick(count - 1)? as usize)
            .saturating_add(4)
            .min(self.frames.len())
            / step
            * step;
        if start >= end {
            return Ok(());
        }
        let mut p = Piece::new(start, end, None);
        p.offset = start;
        p.row = row;
        p.set_camera(Style {
            shape: shape as usize,
            padding: pad as usize,
            scale,
            x,
            y,
        });
        if motion.try_exists()? {
            use std::io::Read;
            let mut moves = io::BufReader::new(File::open(motion)?);
            let mut record = [0u8; 10];
            let mut prev = [x, y];
            loop {
                match moves.read_exact(&mut record) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                    Err(e) => return Err(e),
                }
                let tick = u64::from_le_bytes(record[..8].try_into().unwrap()) as usize;
                if record[8..] == [127, 127] {
                    if tick < end {
                        p.end = tick.div_ceil(step) * step;
                    }
                    break;
                }
                if tick >= end {
                    break;
                }
                let at = (tick / step * step).max(start);
                for (i, effect) in [effects::X, effects::Y].into_iter().enumerate() {
                    let next = (record[8 + i] as i8 as i32).clamp(-50, 50);
                    if prev[i] != next {
                        if at > start {
                            p.fx.keys.entry((effect, at - step)).or_insert(prev[i]);
                        }
                        p.fx.keys.insert((effect, at), next);
                        prev[i] = next;
                    }
                }
            }
        }
        if p.end <= start {
            return Ok(());
        }
        p.visual = Some(Arc::new(visual::Layer {
            source: None,
            name: "Webcam".into(),
            width: w as usize,
            height: h as usize,
            ticks: p.end,
            pixels: visual::Pixels::Capture(frames),
        }));
        self.audio.lanes.music.push(p);
        Ok(())
    }
}
