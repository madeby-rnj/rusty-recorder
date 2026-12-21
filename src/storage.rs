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
        Err(format!("Folder picker error 0x{hr:08X}"))
    } else {
        Ok(())
    }
}
pub unsafe fn pick(h: Handle, initial: &Path, title: &str) -> Result<Option<PathBuf>, String> {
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
        check(method!(dlg,9,u32=>opts|0x20|0x40|0x800|0x02000000|8))?;
        check(method!(dlg,17,*const u16=>wide(title).as_ptr()))?;
        if let Some(start) = initial.ancestors().find(|dir| dir.is_dir()) {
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
    let r = (|| -> io::Result<()> {
        use io::Write;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .custom_flags(0x04000000)
            .open(dir.join(format!(".rusty-{}.tmp", stamp())))?;
        file.write_all(b"test")?;
        file.sync_all()
    })();
    r.map_err(|e| {
        format!(
            "Cannot write here. Choose another folder.\n{}\n{e}",
            dir.display()
        )
    })
}
#[derive(Clone, Default)]
pub struct Preferences {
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
            Ok(text) => {
                let mut l = text.lines();
                let folder = PathBuf::from(l.next().unwrap_or_default());
                if !folder.is_absolute() {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let mut flag = || l.next() == Some("1");
                let half = flag();
                let slow = flag();
                let no_auto = flag();
                let shortcuts_off = flag();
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
    pub fn save(&self) -> io::Result<()> {
        let file = Self::config()?;
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension(stamp());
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
pub(crate) fn save_named(
    dir: &Path,
    clip: &Clip,
    base: &str,
    id: &str,
    progress: &Progress,
) -> SavedFile {
    let ext = if clip.encoding.gif { "gif" } else { "mp4" };
    let path = dir.join(format!("{base}-{id}.{ext}"));
    let temp = dir.join(format!(".pending-{id}.{ext}"));
    if path.try_exists().map_err(|e| e.to_string())? {
        return Err("Filename already exists. Save again for a new name.".into());
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = if clip.encoding.gif {
        gif::save(&temp, clip, progress)
            .map_err(|e| format!("GIF write failed. Check disk space. {e}"))
    } else {
        export::save(&temp, clip, progress).map_err(|hr| {
            format!("MP4 failed (0x{hr:08X}). Try HD at 30 fps and check free space.")
        })
    };
    if let Err(reason) = result {
        let _ = fs::remove_file(temp);
        return Err(reason);
    }
    if !progress.finish() {
        let _ = fs::remove_file(temp);
        return Err("Cancelled".into());
    }
    if unsafe { MoveFileW(path16(&temp).as_ptr(), path16(&path).as_ptr()) } == 0 {
        let error = io::Error::last_os_error();
        return Err(format!("Could not finish saving {}. Check the folder and recover the temporary file if needed. {error}",temp.display()));
    }
    Ok(path)
}
