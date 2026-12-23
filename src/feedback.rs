use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
const CANCEL: usize = usize::MAX;
#[derive(Default)]
pub struct Progress(AtomicUsize);
impl Progress {
    pub fn frame(&self, n: usize) -> bool {
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                (v < CANCEL - 1).then_some(n)
            })
            .is_ok()
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed) == CANCEL
    }
    fn cancel(&self) {
        let _ = self
            .0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                (v < CANCEL - 1).then_some(CANCEL)
            });
    }
    pub fn finish(&self) -> bool {
        self.frame(CANCEL - 1)
    }
}
#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, flags: u32) -> i32;
}
pub struct Pending {
    rx: Receiver<SavedFile>,
    progress: Arc<Progress>,
    total: usize,
    pub percent: usize,
    pub motion: bool,
    refresh: Instant,
}
impl Pending {
    pub fn new(rx: Receiver<SavedFile>, total: usize) -> Self {
        let mut enabled = 0;
        let motion =
            unsafe { SystemParametersInfoW(0x1042, 0, &mut enabled, 0) != 0 && enabled != 0 };
        Self {
            rx,
            progress: Default::default(),
            total,
            percent: 0,
            motion,
            refresh: Instant::now(),
        }
    }
}
pub type SavedFile = Result<PathBuf, String>;
#[derive(Default)]
pub enum FileJob {
    #[default]
    Idle,
    Writing(Pending),
    Finished(SavedFile, Instant),
}
impl FileJob {
    pub fn start(&mut self, dir: PathBuf, clip: Clip) {
        let (tx, rx) = mpsc::channel();
        let p = Pending::new(rx, clip.output_frames());
        let progress = p.progress.clone();
        *self = Self::Writing(p);
        if let Err(e) = std::thread::Builder::new().spawn(move || {
            let result = storage::save_named(&dir, &clip, "Take", &storage::stamp(), &progress);
            if result.is_ok() {
                if let Some(folder) = &clip.scratch {
                    folder.saved();
                }
            }
            drop(clip);
            let _ = tx.send(result);
        }) {
            *self = Self::Finished(Err(format!("Cannot start encoder. {e}")), Instant::now());
        }
    }
    pub fn cancel(&self) {
        if let Self::Writing(p) = self {
            p.progress.cancel();
        }
    }
    pub fn pending(&self) -> bool {
        matches!(self, Self::Writing(_))
    }
    pub fn poll(&mut self, hold: bool) -> bool {
        match self {
            Self::Writing(p) => {
                let result = match p.rx.try_recv() {
                    Ok(result) => result,
                    Err(mpsc::TryRecvError::Empty) => {
                        if p.refresh.elapsed().as_millis() < 100 || p.progress.cancelled() {
                            return false;
                        }
                        p.refresh = Instant::now();
                        let value = p.progress.0.load(Ordering::Relaxed).min(p.total) * 100
                            / p.total.max(1);
                        return std::mem::replace(&mut p.percent, value) != value;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        Err("Encoder interrupted. Try saving again.".into())
                    }
                };
                *self = if p.progress.cancelled() {
                    Self::Idle
                } else {
                    Self::Finished(result, Instant::now())
                };
                true
            }
            Self::Finished(Ok(_), when) if !hold && when.elapsed().as_secs() >= 12 => {
                *self = Self::Idle;
                true
            }
            _ => false,
        }
    }
    pub fn label(&self) -> Option<String> {
        match self {
            Self::Idle => None,
            Self::Writing(p) if p.progress.cancelled() => Some("Cancelling...".into()),
            Self::Writing(_) => Some("Exporting…".into()),
            Self::Finished(Ok(path), _) => Some(format!(
                "Export saved   •   {}",
                path.file_name().unwrap_or_default().to_string_lossy()
            )),
            Self::Finished(Err(e), _) => Some(format!(
                "Export failed   •   {}",
                e.lines().next().unwrap_or("See details.")
            )),
        }
    }
    pub unsafe fn inspect(&mut self, h: Handle) {
        let Self::Finished(result, _) = self else {
            return;
        };
        let problem=match result{
            Ok(path)=>path.parent().and_then(|p|storage::open_dir(h,p).err()),
            Err(e)=>Some(format!("{e}\n\nYour editable take is still open. Check your folder and free space, then try Export again.")),
        };
        if let Some(text) = problem {
            MessageBoxW(
                h,
                wide(&text).as_ptr(),
                wide("Rusty Recorder • File details").as_ptr(),
                0x30,
            );
        }
        if result.is_err() {
            *self = Self::Idle;
        }
    }
}
