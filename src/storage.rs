use super::*;
use std::{
    fs, io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
    },
    path::Path,
};
type P = *mut std::ffi::c_void;
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(p: P, mode: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(clsid: *const Guid, p: P, ctx: u32, iid: *const Guid, out: *mut P) -> i32;
    fn CoTaskMemFree(p: P);
}
#[link(name = "shell32")]
extern "system" {
    fn SHCreateItemFromParsingName(path: *const u16, ctx: P, iid: *const Guid, item: *mut P)
        -> i32;
    fn ShellExecuteW(
        h: Handle,
        op: *const u16,
        path: *const u16,
        params: usize,
        dir: usize,
        show: i32,
    ) -> isize;
}
#[link(name = "kernel32")]
extern "system" {
    fn SetFileAttributesW(path: *const u16, attrs: u32) -> i32;
    fn MoveFileW(from: *const u16, to: *const u16) -> i32;
}
fn path16(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
struct Obj(P);
macro_rules! method{($o:expr,$n:expr $(,$t:ty=>$a:expr)*)=>{{
 let p=$o.0;let f:unsafe extern "system" fn(P,$($t),*)->i32=std::mem::transmute(*(*(p as *const *const P)).add($n));
 f(p,$($a),*)
}}}
impl Drop for Obj {
    fn drop(&mut self) {
        unsafe {
            method!(self, 2);
        }
    }
}
fn check(hr: i32) -> Result<(), String> {
    if hr < 0 {
        Err(format!("Picker error 0x{hr:08X}"))
    } else {
        Ok(())
    }
}
pub unsafe fn pick(h: Handle, initial: &Path, title: &str) -> Result<Option<PathBuf>, String> {
    picker(h, Some(initial), title, Filter::Folder)
}
pub unsafe fn pick_sound(h: Handle) -> Result<Option<PathBuf>, String> {
    picker(h, None, "Import local audio", Filter::Audio)
}
pub unsafe fn pick_image(h: Handle) -> Result<Option<PathBuf>, String> {
    picker(h, None, "Import wallpaper", Filter::Image)
}
pub unsafe fn pick_visual(h: Handle, video: bool) -> Result<Option<PathBuf>, String> {
    if video {
        picker(h, None, "Add video overlay", Filter::Video)
    } else {
        picker(h, None, "Add image overlay", Filter::Image)
    }
}
pub unsafe fn pick_subtitles(h: Handle) -> Result<Option<PathBuf>, String> {
    picker(h, None, "Import UTF-8 subtitles", Filter::Subtitles)
}
enum Filter {
    Subtitles,
    Video,
    Folder,
    Image,
    Audio,
    Keys,
}
unsafe fn picker(
    h: Handle,
    initial: Option<&Path>,
    title: &str,
    kind: Filter,
) -> Result<Option<PathBuf>, String> {
    let null = std::ptr::null_mut();
    check(CoInitializeEx(null, 2))?;
    let r = (|| {
        let mut p = null;
        check(CoCreateInstance(
            &Guid(
                0xdc1c5a9c,
                0xe88a,
                0x4dde,
                [0xa5, 0xa1, 0x60, 0xf8, 0x2a, 0x20, 0xae, 0xf7],
            ),
            null,
            1,
            &Guid(
                0xd57c7288,
                0xd4ad,
                0x4768,
                [0xbe, 0x02, 0x9d, 0x96, 0x95, 0x32, 0xd9, 0x60],
            ),
            &mut p,
        ))?;
        let dlg = Obj(p);
        let mut opts = 0;
        check(method!(dlg,10,*mut u32=>&mut opts))?;
        check(
            method!(dlg,9,u32=>opts|if initial.is_some(){0x20}else{0x1000}|0x40|0x800|0x02000000|8),
        )?;
        check(method!(dlg,17,*const u16=>wide(locale::tr(title)).as_ptr()))?;
        if initial.is_none() {
            let image = matches!(kind, Filter::Image);
            let label = wide(if matches!(kind, Filter::Subtitles) {
                "SubRip subtitles (UTF-8)"
            } else if matches!(kind, Filter::Video) {
                "Video files"
            } else if matches!(kind, Filter::Keys) {
                "Keyboard shortcuts (XML)"
            } else if image {
                "Images (PNG, JPG, BMP)"
            } else {
                "Audio files"
            });
            let pattern = wide(if matches!(kind, Filter::Subtitles) {
                "*.srt"
            } else if matches!(kind, Filter::Video) {
                "*.mp4;*.m4v;*.mov;*.wmv;*.avi;*.mkv;*.webm"
            } else if matches!(kind, Filter::Keys) {
                "*.kys;*.xml"
            } else if image {
                "*.png;*.jpg;*.jpeg;*.bmp"
            } else {
                "*.wav;*.mp3;*.aac;*.m4a;*.m4b;*.flac;*.ogg;*.oga;*.opus;*.wma;*.aif;*.aiff;*.aifc;*.alac;*.mp4;*.webm;*.mp2;*.amr;*.ac3"
            });
            let all = wide("All files");
            let any = wide("*.*");
            let filter = [label.as_ptr(), pattern.as_ptr(), all.as_ptr(), any.as_ptr()];
            check(method!(dlg,4,u32=>if image{1}else{2},*const *const u16=>filter.as_ptr()))?;
        }
        if let Some(start) = initial
            .into_iter()
            .flat_map(|dir| dir.ancestors())
            .find(|dir| dir.is_dir())
        {
            let mut item = null;
            check(SHCreateItemFromParsingName(
                path16(start).as_ptr(),
                null,
                &Guid(
                    0x43826d1e,
                    0xe718,
                    0x42ee,
                    [0xbc, 0x55, 0xa1, 0xe2, 0x61, 0xc3, 0x7b, 0xfe],
                ),
                &mut item,
            ))?;
            let folder = Obj(item);
            check(method!(dlg,12,P=>folder.0))?;
        }
        let hr = method!(dlg,3,Handle=>h);
        if hr as u32 == 0x800704c7 {
            return Ok(None);
        }
        check(hr)?;
        check(method!(dlg,20,*mut P=>&mut p))?;
        let item = Obj(p);
        let mut ptr: *mut u16 = std::ptr::null_mut();
        check(method!(item,5,u32=>0x80058000,*mut *mut u16=>&mut ptr))?;
        let mut n = 0;
        while *ptr.add(n) != 0 {
            n += 1;
        }
        let path = std::ffi::OsString::from_wide(std::slice::from_raw_parts(ptr, n));
        CoTaskMemFree(ptr.cast());
        Ok(Some(PathBuf::from(path)))
    })();
    CoUninitialize();
    r
}
pub(super) unsafe fn browse(h: Handle, url: &str) -> bool {
    ShellExecuteW(h, wide("open").as_ptr(), wide(url).as_ptr(), 0, 0, 1) > 32
}
pub unsafe fn open_dir(h: Handle, p: &Path) -> Result<(), String> {
    if !p.is_dir() || ShellExecuteW(h, wide("open").as_ptr(), path16(p).as_ptr(), 0, 0, 1) <= 32 {
        Err(format!("Cannot open {}", p.display()))
    } else {
        Ok(())
    }
}
pub fn stamp() -> String {
    format!(
        "{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        std::process::id()
    )
}
pub fn validate(dir: &Path) -> Result<(), String> {
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(format!(
            "Folder unavailable. Choose another folder.\n{}",
            dir.display()
        ));
    }
    let r = fs::OpenOptions::new()
        .access_mode(0x6)
        .custom_flags(0x02000000)
        .open(dir)
        .map(drop);
    r.map_err(|e| {
        format!(
            "Cannot write here. Choose another folder.\n{}\n{e}",
            dir.display()
        )
    })
}
#[derive(Clone, Default)]
pub struct Preferences {
    pub studio: studio::Studio,
    pub folder: PathBuf,
    pub export_folder: Option<PathBuf>,
    pub preset: Preset,
    pub automatic: bool,
    pub seen: String,
    pub slow: bool,
    pub no_auto: bool,
    pub shortcuts_off: bool,
    pub smooth_off: bool,
}
const EDITOR_KEYS_VERSION: &str = "editor-keys-v2";
impl Preferences {
    pub fn destination(&self) -> &Path {
        self.export_folder.as_deref().unwrap_or(&self.folder)
    }
    fn config() -> io::Result<PathBuf> {
        let root = std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?;
        Ok(PathBuf::from(root)
            .join("Rusty Recorder")
            .join("preferences-v1.txt"))
    }
    pub fn load() -> io::Result<Self> {
        let file = Self::config()?;
        match fs::read_to_string(&file) {
            Ok(text) => Self::decode(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let folder = file.with_file_name("Recordings");
                fs::create_dir_all(&folder)?;
                let prefs = Self {
                    folder,
                    ..Default::default()
                };
                prefs.save()?;
                Ok(prefs)
            }
            Err(e) => Err(e),
        }
    }
    fn decode(text: &str) -> io::Result<Self> {
        let mut l = text.lines();
        let folder = PathBuf::from(l.next().unwrap_or_default());
        if !folder.is_absolute() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut flag = || l.next() == Some("1");
        let half = flag();
        let slow = flag();
        let no_auto = flag();
        let shortcuts_off = flag() && text.lines().next_back() == Some(EDITOR_KEYS_VERSION);
        let smooth_off = flag();
        let hd = flag();
        let export_folder = l.next().filter(|s| !s.is_empty()).map(PathBuf::from);
        if export_folder.as_ref().is_some_and(|p| !p.is_absolute()) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            folder,
            export_folder,
            automatic: l.next() == Some("1"),
            seen: l.next().unwrap_or_default().to_owned(),
            studio: studio::Studio::parse(l),
            preset: if hd {
                Preset::Hd30
            } else if half {
                Preset::Full30
            } else {
                Preset::Full60
            },
            slow,
            no_auto,
            shortcuts_off,
            smooth_off,
        })
    }
    fn encode(&self) -> io::Result<String> {
        let mut s = self
            .folder
            .to_str()
            .ok_or(io::ErrorKind::InvalidData)?
            .to_owned();
        for v in [
            self.preset.step() == 2,
            self.slow,
            self.no_auto,
            self.shortcuts_off,
            self.smooth_off,
            self.preset == Preset::Hd30,
        ] {
            s.push('\n');
            s.push(if v { '1' } else { '0' });
        }
        s.push('\n');
        if let Some(folder) = &self.export_folder {
            s.push_str(folder.to_str().ok_or(io::ErrorKind::InvalidData)?);
        }
        s.push_str(&format!("\n{}\n{}", self.automatic as u8, self.seen));
        self.studio.encode(&mut s);
        s.push('\n');
        s.push_str(EDITOR_KEYS_VERSION);
        Ok(s)
    }
    pub fn save(&self) -> io::Result<()> {
        let file = Self::config()?;
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension(stamp());
        let s = self.encode()?;
        if file.exists() {
            let backup = file.with_extension("txt.bak");
            if !backup.exists() {
                fs::copy(&file, backup)?;
            }
        }
        fs::write(&tmp, s)?;
        fs::rename(tmp, file)
    }
}

#[derive(Clone)]
pub struct Scratch(Arc<SessionDir>);
struct SessionDir {
    dir: PathBuf,
    lease: Option<fs::File>,
    saved: std::sync::atomic::AtomicBool,
}
const LEASE: &str = "recording-v1";
pub const PCM: [&str; 2] = ["system.pcm", "mic.pcm"];
impl Drop for SessionDir {
    fn drop(&mut self) {
        if !self.saved.load(std::sync::atomic::Ordering::Acquire) {
            match self.dir.join("index").metadata() {
                Ok(m) if m.len() == 0 => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                _ => return,
            }
        }
        for file in [
            "index",
            "data",
            "clicks",
            PCM[0],
            PCM[1],
        ] {
            let _ = fs::remove_file(self.dir.join(file));
        }
        for index in 0.. {
            let [video, xy] = camera::parts(index);
            let path = self.dir.join(video);
            if !path.is_file() {
                break;
            }
            let _ = fs::remove_file(self.dir.join(xy));
            let _ = fs::remove_file(path);
        }
        drop(self.lease.take());
        let _ = fs::remove_file(self.dir.join(LEASE));
        let _ = fs::remove_dir(&self.dir);
    }
}
impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0.dir
    }
}
impl Scratch {
    fn root() -> io::Result<PathBuf> {
        Ok(Preferences::config()?.with_file_name("Cache"))
    }
    pub fn new(preset: Preset) -> io::Result<Self> {
        Self::create(&Self::root()?, preset)
    }
    pub fn create(root: &Path, preset: Preset) -> io::Result<Self> {
        use io::Write;
        fs::create_dir_all(root)?;
        let dir = root.join(format!("session-{}", stamp()));
        fs::create_dir(&dir)?;
        let mut lease = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(dir.join(LEASE))?;
        lease.write_all(match preset {
            Preset::Full60 => b"RR1F60",
            Preset::Full30 => b"RR1F30",
            Preset::Hd30 => b"RR1H30",
        })?;
        lease.sync_all()?;
        Ok(Self(Arc::new(SessionDir {
            dir,
            lease: Some(lease),
            saved: Default::default(),
        })))
    }
    pub fn part(&self, name: &str) -> io::Result<fs::File> {
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(self.as_ref().join(name))
    }
    pub fn saved(&self) {
        self.0
            .saved
            .store(true, std::sync::atomic::Ordering::Release);
    }
    pub fn unsaved(&self) -> bool {
        !self.0.saved.load(std::sync::atomic::Ordering::Acquire)
    }
    pub fn interrupted() -> Vec<(Self, Preset)> {
        let Ok(entries) = Self::root().and_then(fs::read_dir) else {
            return vec![];
        };
        entries
            .flatten()
            .filter_map(|entry| Self::resume(entry.path()).ok())
            .collect()
    }
    pub fn resume(dir: PathBuf) -> io::Result<(Self, Preset)> {
        use io::Read;
        if !dir
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with("session-"))
            || !dir.symlink_metadata()?.is_dir()
            || dir.join("index").metadata()?.len() == 0
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut lease = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(dir.join(LEASE))?;
        let mut header = [0; 6];
        lease.read_exact(&mut header)?;
        let preset = match &header {
            b"RR1F60" => Preset::Full60,
            b"RR1F30" => Preset::Full30,
            b"RR1H30" => Preset::Hd30,
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        Ok((
            Self(Arc::new(SessionDir {
                dir,
                lease: Some(lease),
                saved: Default::default(),
            })),
            preset,
        ))
    }
    pub fn recover(self, preset: Preset) -> io::Result<Clip> {
        let frames = cache::Frames::reopen(self.as_ref(), preset)?;
        let audio = audio::Tracks::reopen(self.as_ref(), frames.len())?;
        let path = self.as_ref().join("clicks");
        let mut clip = Clip {
            frames,
            audio,
            scratch: Some(self),
            ..Default::default()
        };
        clip.set_preset(preset);
        clip.init_recording();
        if path.try_exists()? {
            for b in fs::read(path)?.chunks_exact(16) {
                let t = u64::from_le_bytes(b[..8].try_into().unwrap()) as usize;
                let x = f32::from_le_bytes(b[8..12].try_into().unwrap());
                let y = f32::from_le_bytes(b[12..].try_into().unwrap());
                if !clip.frames.is_empty() && x.is_finite() && y.is_finite() {
                    clip.clicks.push((t, (x, y)));
                }
            }
        }
        Ok(clip)
    }
}
struct Staging {
    dir: PathBuf,
    file: Option<PathBuf>,
}
impl Staging {
    fn create(dir: &Path, ext: &str) -> io::Result<Self> {
        let stage = dir.join(format!(".rusty-{}", stamp()));
        fs::create_dir(&stage)?;
        let mut owned = Self {
            dir: stage,
            file: None,
        };
        if unsafe { SetFileAttributesW(path16(&owned.dir).as_ptr(), 2) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let file = owned.dir.join(format!("output.{ext}"));
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)?;
        owned.file = Some(file);
        Ok(owned)
    }
}
impl Drop for Staging {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(&self.dir);
    }
}
pub(crate) fn save_named(
    dir: &Path,
    clip: &Clip,
    base: &str,
    id: &str,
    progress: &Progress,
) -> SavedFile {
    let ext = if clip.encoding.gif { "gif" } else { "mp4" };
    let path = dir.join(format!("{base}-{id}.{ext}"));

    if path.try_exists().map_err(|e| e.to_string())? {
        return Err("Filename already exists. Save again for a new name.".into());
    }
    let cache = Scratch::root().map_err(|e| e.to_string())?;
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let mut stage = Staging::create(&cache, ext)
        .map_err(|e| format!("Cannot stage output in the private cache. {e}"))?;
    let temp = stage.file.as_ref().unwrap();
    let result = if clip.encoding.gif {
        gif::save(&temp, clip, progress)
            .map_err(|e| format!("GIF write failed. Check disk space. {e}"))
    } else {
        export::save(&temp, clip, progress).map_err(|hr| {
            format!("MP4 failed (0x{hr:08X}). Try HD at 30 fps and check free space.")
        })
    };
    result?;
    if fs::metadata(temp).map_err(|e| e.to_string())?.len() == 0 {
        return Err("The encoder produced an empty file.".into());
    }
    if !progress.finish() {
        return Err("Cancelled".into());
    }
    if unsafe { MoveFileW(path16(temp).as_ptr(), path16(&path).as_ptr()) } == 0 {
        let error = io::Error::last_os_error();
        let complete = stage.file.take().unwrap();
        return Err(format!(
            "Could not move the completed file. Recover it at {}. {error}",
            complete.display()
        ));
    }
    stage.file = None;
    Ok(path)
}

#[link(name = "xmllite")]
extern "system" {
    fn CreateXmlReader(id: *const Guid, out: *mut P, allocator: P) -> i32;
}
#[link(name = "shlwapi")]
extern "system" {
    fn SHCreateMemStream(data: *const u8, size: u32) -> P;
}
unsafe fn read_bindings(data: &[u8]) -> Result<Vec<(String, String, bool)>, String> {
    let stream = Obj(SHCreateMemStream(data.as_ptr(), data.len() as u32));
    if stream.0.is_null() {
        std::mem::forget(stream);
        return Err("Cannot open this preset.".into());
    }
    let mut raw = std::ptr::null_mut();
    let iid = Guid(
        0x7279fc81,
        0x709d,
        0x4095,
        [0xb6, 0x3d, 0x69, 0xfe, 0x4b, 0x0d, 0x90, 0x30],
    );
    check(CreateXmlReader(&iid, &mut raw, std::ptr::null_mut()))?;
    let xml = Obj(raw);
    check(method!(xml,3,P=>stream.0))?;
    let value = |slot: usize| -> Result<String, String> {
        let mut p: *const u16 = std::ptr::null();
        let mut n = 0u32;
        check(method!(xml,slot,*mut *const u16=>&mut p,*mut u32=>&mut n))?;
        if n == 0 || p.is_null() {
            return Ok(String::new());
        }
        Ok(
            String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize))
                .trim()
                .to_ascii_lowercase(),
        )
    };
    let mut entries = Vec::new();
    let mut item = None;
    let mut field = String::new();
    loop {
        let mut node = 0u32;
        let hr = method!(xml,6,*mut u32=>&mut node);
        if hr == 1 {
            break;
        }
        if hr != 0 || node == 10 {
            return Err(
                "Choose a compatible XML shortcut preset. Binary presets are unsupported.".into(),
            );
        }
        match node {
            1 => {
                field = value(14)?;
                if field == "item" || field.starts_with("item.") || field == "shortcut" {
                    if item.is_some() {
                        return Err("Nested shortcut entries are unsupported.".into());
                    }
                    if method!(xml, 20) == 0 {
                        item = Some((field.clone(), String::new(), String::new(), false));
                    }
                }
            }
            3 | 4 => {
                if let Some((_, cmd, key, modified)) = &mut item {
                    let v = value(16)?;
                    match field.as_str() {
                        "commandname" | "command" => cmd.push_str(&v),
                        "virtualkey" | "key" => key.push_str(&v),
                        _ if field.contains("modifier")
                            || matches!(
                                field.as_str(),
                                "ctrl" | "shift" | "alt" | "control" | "meta"
                            ) =>
                        {
                            *modified |= !matches!(v.as_str(), "false" | "0" | "none")
                        }
                        _ => {}
                    }
                }
            }
            15 => {
                if item
                    .as_ref()
                    .is_some_and(|(name, _, _, _)| *name == value(14).unwrap_or_default())
                {
                    let (_, c, k, m) = item.take().unwrap();
                    entries.push((c, k, m));
                }
                field.clear();
            }
            _ => {}
        }
    }
    Ok(entries)
}
pub unsafe fn import_keys(h: Handle, current: [usize; 12]) -> Result<Option<[usize; 12]>, String> {
    use std::io::Read;
    let Some(path) = picker(h, None, "Import keyboard shortcuts", Filter::Keys)? else {
        return Ok(None);
    };
    if !export::local_path(&path) || !path.canonicalize().is_ok_and(|p| export::local_path(&p)) {
        return Err("Choose a local shortcut preset.".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(4194305).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > 4194304 {
        return Err("Choose a nonempty XML shortcut preset up to 4 MB.".into());
    }
    let entries = read_bindings(&bytes)?;
    if entries.is_empty() {
        return Err(
            "No compatible shortcut entries found. Use XML items with commandname and virtualkey."
                .into(),
        );
    }
    let mut wanted = [None; 12];
    let mut skipped = 0;
    let mut conflicts = 0;
    for (c, k, modified) in entries {
        let id = c.strip_prefix("cmd.").unwrap_or(&c);
        let i = match id {
            "playstop" | "playtoggle" | "playpause" => 0,
            "stepback" | "previousframe" => 1,
            "stepforward" | "nextframe" => 2,
            "rewind" => 3,
            "delete" | "clear" => 4,
            "addedit" | "split" => 5,
            "importaudio" => 6,
            "markin" | "mark.in" => 7,
            "markout" | "mark.out" => 8,
            "addmarker" | "marker.add" => 9,
            "razortool" | "tool.razor" | "razor" => 10,
            "selectiontool" | "tool.selection" | "selection" => 11,
            _ => {
                skipped += 1;
                continue;
            }
        };
        let key = if k.len() == 1 && k.as_bytes()[0].is_ascii_alphabetic() {
            k.as_bytes()[0].to_ascii_uppercase() as usize
        } else {
            k.parse().unwrap_or(0)
        };
        if modified || !studio::allowed(key) {
            skipped += 1;
            continue;
        }
        if wanted[i].is_some() && wanted[i] != Some(key) {
            conflicts += 1;
            continue;
        }
        wanted[i] = Some(key);
    }
    loop {
        let mut changed = false;
        for i in 0..12 {
            if let Some(k) = wanted[i] {
                if (0..12).any(|j| i != j && wanted[j].unwrap_or(current[j]) == k) {
                    wanted[i] = None;
                    conflicts += 1;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut result = current;
    let mut summary =
        format!("Unmapped or unsupported: {skipped}    Conflicts skipped: {conflicts}\n");
    for (i, key) in wanted.into_iter().enumerate() {
        if let Some(k) = key {
            result[i] = k;
            summary += &format!(
                "\n{}    {} → {}",
                studio::ACTIONS[i],
                studio::key_name(current[i]),
                studio::key_name(k)
            );
        }
    }
    if result == current {
        return Err(format!("No changes. {summary}"));
    }
    summary += "\n\nApply these shortcuts to Rusty Recorder?";
    Ok((MessageBoxW(
        h,
        wide(&summary).as_ptr(),
        wide("Preview keyboard shortcuts").as_ptr(),
        0x124,
    ) == 6)
        .then_some(result))
}

#[cfg(test)]
#[test]
fn upgrade_enables_legacy_keys_and_preserves_new_opt_out() {
    let mut prefs = Preferences::default();
    prefs.folder = PathBuf::from(r"C:\Recordings");
    prefs.shortcuts_off = true;
    prefs.studio.keys[0] = 80;
    prefs.studio.keys.swap(10, 11);
    prefs
        .studio
        .saved
        .push(("My workspace".into(), studio::Layout::default()));
    let text = prefs.encode().unwrap();
    let legacy = text.rsplit_once('\n').unwrap().0;
    let mut upgraded = Preferences::decode(legacy).unwrap();
    assert!(!upgraded.shortcuts_off);
    assert_eq!(upgraded.studio.keys, prefs.studio.keys);
    assert_eq!(upgraded.studio.saved, prefs.studio.saved);
    upgraded.shortcuts_off = true;
    let reopened = Preferences::decode(&upgraded.encode().unwrap()).unwrap();
    assert!(reopened.shortcuts_off);
    assert_eq!(reopened.studio.keys, prefs.studio.keys);
    upgraded.shortcuts_off = false;
    assert!(
        !Preferences::decode(&upgraded.encode().unwrap())
            .unwrap()
            .shortcuts_off
    );
}

#[cfg(test)]
#[test]
fn single_export_path_preserves_old_destination() {
    let mut prefs = Preferences::default();
    prefs.folder = PathBuf::from(r"C:\Earlier folder");
    for choice in [None, Some(PathBuf::from(r"D:\Edited clips"))] {
        prefs.export_folder = choice.clone();
        let legacy = prefs.encode().unwrap();
        let loaded = Preferences::decode(&legacy).unwrap();
        assert_eq!(
            loaded.destination(),
            choice.as_deref().unwrap_or(&prefs.folder)
        );
        assert_eq!(loaded.export_folder, choice);
        assert_eq!(loaded.folder, prefs.folder);
        assert_eq!(
            Preferences::decode(&loaded.encode().unwrap())
                .unwrap()
                .destination(),
            prefs.destination()
        );
    }
}
