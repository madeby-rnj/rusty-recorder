use super::*;
use std::fs::File;
use std::io;
use std::os::windows::fs::FileExt;
const ROWS: usize = 8;

fn bytes(p: &[u32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(p.as_ptr().cast(), p.len() * 4) }
}

pub fn read(file: &File, mut pos: u64, mut dst: &mut [u8]) -> io::Result<()> {
    while !dst.is_empty() {
        let n = file.seek_read(dst, pos)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        pos += n as u64;
        dst = &mut dst[n..];
    }
    Ok(())
}
fn write(file: &File, mut pos: u64, mut src: &[u8]) -> io::Result<()> {
    while !src.is_empty() {
        let n = file.seek_write(src, pos)?;
        if n == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        pos += n as u64;
        src = &src[n..];
    }
    Ok(())
}
#[derive(Clone, Default)]
pub struct Frames {
    files: Option<Arc<Files>>,
    len: usize,
}
struct Files {
    data: File,
    index: File,
    preset: Preset,
}
const ENTRY: usize = 24;
impl Frames {
    pub fn reopen(dir: &std::path::Path, preset: Preset) -> io::Result<Self> {
        let index = File::open(dir.join("index"))?;
        let data = File::open(dir.join("data"))?;
        let step = preset.step();
        let len = index.metadata()?.len() as usize / ENTRY / step * step;
        let mut frames = Self {
            files: Some(Arc::new(Files {
                data,
                index,
                preset,
            })),
            len,
        };
        while frames.len > 0 {
            match frames.pixels(frames.len - step, false) {
                Ok(_) => return Ok(frames),
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => frames.len -= step,
                Err(e) => return Err(e),
            }
        }
        Err(io::ErrorKind::UnexpectedEof.into())
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn clear(&mut self) {
        *self = Self::default()
    }
    fn entry(&self, i: usize) -> io::Result<(&Files, u64, Option<Point>, usize)> {
        if i >= self.len {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let files = self.files.as_deref().ok_or(io::ErrorKind::NotFound)?;
        let mut b = [0; ENTRY];
        read(&files.index, (i * ENTRY) as u64, &mut b)?;
        let pos = u64::from_le_bytes(b[..8].try_into().unwrap());
        let x = f32::from_le_bytes(b[8..12].try_into().unwrap());
        let y = f32::from_le_bytes(b[12..16].try_into().unwrap());
        let since = u64::from_le_bytes(b[16..].try_into().unwrap()) as usize;
        Ok((files, pos, x.is_finite().then_some((x, y)), since))
    }
    pub fn thumbnail(&self, i: usize) -> io::Result<Vec<u32>> {
        let (files, pos, _, _) = self.entry(i)?;
        let mut v = vec![0; 192 * 108];
        let buf =
            unsafe { std::slice::from_raw_parts_mut(v.as_mut_ptr().cast::<u8>(), v.len() * 4) };
        read(&files.data, pos, buf)?;
        Ok(v)
    }
    pub fn pixels(&self, i: usize, hide: bool) -> io::Result<(Vec<u32>, Option<Point>)> {
        let (files, pos, cursor, since) = self.entry(i)?;
        let (width, height) = files.preset.dims();
        let mut offsets = vec![0u64; height / ROWS];
        let buf = unsafe {
            std::slice::from_raw_parts_mut(offsets.as_mut_ptr().cast::<u8>(), offsets.len() * 8)
        };
        read(&files.data, pos + 192 * 108 * 4, buf)?;
        let cursor = cursor.filter(|_| !hide || i.saturating_sub(since) < 72);
        let block = width * ROWS;
        let mut v = vec![0u32; block * offsets.len()];
        let mut i = 0;
        while i < offsets.len() {
            let start = i;
            i += 1;
            while i < offsets.len() && offsets[i] == offsets[i - 1] + (block * 4) as u64 {
                i += 1;
            }
            let mut offset = offsets[start];
            let mut dest = unsafe {
                std::slice::from_raw_parts_mut(
                    v.as_mut_ptr().add(start * block).cast::<u8>(),
                    (i - start) * block * 4,
                )
            };
            while !dest.is_empty() {
                let n = files.data.seek_read(dest, offset)?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                offset += n as u64;
                dest = &mut dest[n..];
            }
        }
        Ok((v, cursor))
    }
}

pub struct Picture {
    pos: u64,
    pub changed: bool,
}
#[link(name = "kernel32")]
extern "system" {
    pub fn GetDiskFreeSpaceExW(
        path: *const u16,
        free: *mut u64,
        total: usize,
        available: usize,
    ) -> i32;
}
pub struct Cache {
    frames: Frames,
    last: [u8; ENTRY],
    last_pos: u64,
    cursor: Option<Point>,
    since: usize,
    folder: Vec<u16>,
    budget: u64,
    end: u64,
    previous: Vec<u32>,
    offsets: Vec<u64>,
    width: usize,
}
impl Cache {
    #[cfg(test)]
    pub fn new(folder: &std::path::Path, preset: Preset) -> io::Result<Self> {
        use std::os::windows::fs::OpenOptionsExt;
        let id = storage::stamp();
        let open = |part: &str| {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .share_mode(0)
                .custom_flags(0x04000000)
                .open(folder.join(format!(".capture-{id}-{part}.tmp")))
        };
        Self::from_files(
            folder,
            Files {
                data: open("data")?,
                index: open("index")?,
                preset,
            },
        )
    }
    pub fn capture(folder: &storage::Scratch, preset: Preset) -> io::Result<Self> {
        Self::from_files(
            folder.as_ref(),
            Files {
                data: folder.part("data")?,
                index: folder.part("index")?,
                preset,
            },
        )
    }
    fn from_files(folder: &std::path::Path, files: Files) -> io::Result<Self> {
        use std::os::windows::ffi::OsStrExt;
        let preset = files.preset;
        let files = Arc::new(files);
        Ok(Self {
            frames: Frames {
                files: Some(files),
                len: 0,
            },
            last: [0; ENTRY],
            last_pos: 0,
            cursor: None,
            since: 0,
            folder: folder.as_os_str().encode_wide().chain([0]).collect(),
            budget: 0,
            end: 0,
            previous: Vec::new(),
            width: preset.dims().0,
            offsets: vec![0; preset.dims().1 / ROWS],
        })
    }

    pub fn check_space(&mut self, index: usize) -> io::Result<()> {
        let (w, h) = self.frames.files.as_ref().unwrap().preset.dims();
        let burst = (w * h * 4 + 100000) as u64;
        if self.budget >= burst {
            self.budget -= burst;
            return Ok(());
        }
        let mut free = 0;
        if unsafe { GetDiskFreeSpaceExW(self.folder.as_ptr(), &mut free, 0, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let reserve = (index as u64 / FPS as u64 + 1)
            .saturating_mul((w * h / self.frames.files.as_ref().unwrap().preset.step() * 3) as u64)
            .saturating_add(64 << 20);
        self.budget = free.saturating_sub(reserve).min(64 << 20);
        if self.budget < burst {
            return Err(io::Error::other(
                "Low disk space. Free space or export to another drive.",
            ));
        }
        self.budget -= burst;
        Ok(())
    }
    pub fn append(
        &mut self,
        picture: &Picture,
        at: usize,
        step: usize,
        cursor: Option<Point>,
    ) -> io::Result<Frames> {
        let end = at
            .checked_add(step)
            .filter(|v| *v < usize::MAX / 1024)
            .ok_or(io::ErrorKind::InvalidInput)?;
        if self.cursor != cursor {
            self.cursor = cursor;
            self.since = at
        }
        let (x, y) = cursor.unwrap_or((f32::NAN, f32::NAN));
        let mut entry = [0u8; ENTRY];
        entry[..8].copy_from_slice(&picture.pos.to_le_bytes());
        entry[8..12].copy_from_slice(&x.to_le_bytes());
        entry[12..16].copy_from_slice(&y.to_le_bytes());
        entry[16..].copy_from_slice(&(self.since as u64).to_le_bytes());
        let file = &self.frames.files.as_ref().unwrap().index;
        let mut pos = self.frames.len;
        if pos == 0 {
            self.last = entry;
        }
        while pos < at {
            let n = (at - pos).min(4096);
            write(file, (pos * ENTRY) as u64, &self.last.repeat(n))?;
            pos += n;
        }
        write(file, (at * ENTRY) as u64, &entry.repeat(step))?;
        self.last = entry;
        self.frames.len = end;
        Ok(self.frames.clone())
    }
    pub fn store(&mut self, src: &[u32]) -> io::Result<Picture> {
        let block = self.width * ROWS;
        let old = self.end;
        let mut i = 0;
        while i < self.offsets.len() {
            let same = |j: usize| {
                self.previous.get(j * block..(j + 1) * block)
                    == Some(&src[j * block..(j + 1) * block])
            };
            if same(i) {
                i += 1;
                continue;
            }
            let start = i;
            while i < self.offsets.len() && !same(i) {
                self.offsets[i] = self.end;
                self.end += (block * 4) as u64;
                i += 1;
            }
            let data = bytes(&src[start * block..i * block]);
            write(
                &self.frames.files.as_ref().unwrap().data,
                self.offsets[start],
                data,
            )?;
        }
        if old == self.end {
            return Ok(Picture {
                pos: self.last_pos,
                changed: false,
            });
        }
        if self.previous.is_empty() {
            self.previous = src.to_vec()
        } else {
            self.previous.copy_from_slice(src)
        }
        let mut thumb = Vec::with_capacity(192 * 108);
        for y in 0..108 {
            for x in 0..192 {
                thumb.push(
                    src[(y * self.offsets.len() * ROWS / 108) * self.width + x * self.width / 192],
                );
            }
        }

        let file = &self.frames.files.as_ref().unwrap().data;
        self.last_pos = self.end;
        write(file, self.end, bytes(&thumb))?;
        self.end += thumb.len() as u64 * 4;
        let buf = unsafe {
            std::slice::from_raw_parts(self.offsets.as_ptr().cast::<u8>(), self.offsets.len() * 8)
        };
        write(file, self.end, buf)?;
        self.end += buf.len() as u64;
        Ok(Picture {
            changed: true,
            pos: self.last_pos,
        })
    }
}
