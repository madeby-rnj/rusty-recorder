// Media Foundation sink writer. COM interface indices include inherited methods.
use super::*;
type Ptr = *mut std::ffi::c_void;
type Status = Result<(), i32>;
#[link(name = "mfplat")]
extern "system" {
    fn MFCreateAttributes(attr: *mut Ptr, n: u32) -> i32;
    fn MFCreateFile(access: u32, open: u32, flags: u32, path: *const u16, out: *mut Ptr) -> i32;
    fn MFStartup(version: u32, flags: u32) -> i32;
    fn MFShutdown() -> i32;
    fn MFCreateMediaType(out: *mut Ptr) -> i32;
    fn MFCreateMemoryBuffer(len: u32, out: *mut Ptr) -> i32;
    fn MFCreateSample(out: *mut Ptr) -> i32;
}
#[link(name = "mfreadwrite")]
extern "system" {
    fn MFCreateSourceReaderFromURL(path: *const u16, attrs: Ptr, out: *mut Ptr) -> i32;
    fn MFCreateSourceReaderFromByteStream(stream: Ptr, attrs: Ptr, out: *mut Ptr) -> i32;
    fn MFCreateSinkWriterFromURL(url: *const u16, stream: Ptr, attrs: Ptr, out: *mut Ptr) -> i32;
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: Ptr, flags: u32) -> i32;
    fn CoUninitialize();
}
struct Com(Ptr);
macro_rules! method {
 ($o:expr,$slot:expr,$($ty:ty => $arg:expr),*) => {{
 let obj=$o.0;
 let f:unsafe extern "system" fn(Ptr,$($ty),*)->i32=std::mem::transmute(*(*(obj as *const *const Ptr)).add($slot));
 check(f(obj,$($arg),*))
 }}
}
fn check(hr: i32) -> Status {
    if hr < 0 {
        Err(hr)
    } else {
        Ok(())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            let _ = method!(self, 2,);
        }
    }
}
#[repr(C)]
#[derive(PartialEq)]
struct Guid(u32, u16, u16, [u8; 8]);
const fn guid(v: u128) -> Guid {
    Guid(
        (v >> 96) as _,
        (v >> 80) as _,
        (v >> 64) as _,
        (v as u64).to_be_bytes(),
    )
}
unsafe fn media(output: bool, clip: &Clip) -> Result<Com, i32> {
    let (width, height) = clip.output();
    let fps = clip.fps();
    let mut p = std::ptr::null_mut();
    // Only wrap a successfully created COM object.
    check(MFCreateMediaType(&mut p))?;
    let m = Com(p);
    let video = guid(0x73646976_0000_0010_8000_00aa00389b71);
    let subtype = guid(if output {
        0x34363248_0000_0010_8000_00aa00389b71
    } else {
        0x00000016_0000_0010_8000_00aa00389b71
    });
    method!(m,24,*const Guid=>&guid(0x48eba18e_f8c9_4687_bf11_0a74c9f96a8f),*const Guid=>&video)?;
    method!(m,24,*const Guid=>&guid(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5),*const Guid=>&subtype)?;
    for (key, value) in [
        (
            0x1652c33d_d6b2_4012_b834_72030849a37d,
            ((width as u64) << 32) | height as u64,
        ),
        (
            0xc459a2e8_3d2c_4e44_b132_fee5156c7bb0,
            ((fps as u64) << 32) | 1,
        ),
        (0xc6376a1e_8d0a_4027_be45_6d9a0ad39bb6, 1u64 << 32 | 1),
    ] {
        method!(m,22,*const Guid=>&guid(key),u64=>value)?;
    }
    method!(m,21,*const Guid=>&guid(0xe2724bb8_e676_4806_b4b2_a8d6efb44ccd),u32=>2)?;
    if output {
        method!(m,21,*const Guid=>&guid(0x20332624_fb0d_4d9e_bd0d_cbf6786c102e),u32=>(width*height*fps/3).clamp(2000000,80000000) as u32)?;
    } else {
        method!(m,21,*const Guid=>&guid(0x644b4e48_1e02_4516_b0eb_c01ca9d49ac6),u32=>(width*4) as _)?;
    }
    Ok(m)
}
unsafe fn encode(path: &[u16], clip: &Clip, progress: &Progress) -> Status {
    let null = std::ptr::null_mut();
    let mut p = null;
    check(MFCreateSinkWriterFromURL(path.as_ptr(), null, null, &mut p))?;
    let writer = Com(p);
    let mut stream = 0;
    let fps = clip.fps();
    let out = media(true, clip)?;
    let input = media(false, clip)?;
    method!(writer,3,Ptr=>out.0,*mut u32=>&mut stream)?;
    let mut sound = 0;
    if clip.audio.audible() {
        let aac = audio_type(true)?;
        method!(writer,3,Ptr=>aac.0,*mut u32=>&mut sound)?;
        let pcm = audio_type(false)?;
        method!(writer,4,u32=>sound,Ptr=>pcm.0,Ptr=>null)?;
    }
    method!(writer,4,u32=>stream,Ptr=>input.0,Ptr=>null)?;
    method!(writer, 5,)?;
    for i in 0..clip.output_frames() {
        let pixels = clip
            .render(clip.output_tick(i))
            .map_err(|_| 0x8007001eu32 as i32)?;
        let time = |j: usize| (j as i128 * 10_000_000 / fps as i128) as i64;
        write_sample(&writer, stream, &pixels, time(i), time(i + 1))?;
        if clip.audio.audible() {
            let first = i * audio::RATE / fps;
            let last = ((i + 1) * audio::RATE / fps)
                .min((clip.end_tick() - clip.trim.0) * (audio::RATE / FPS));
            let pcm = clip
                .audio
                .mix(clip.trim.0 * (audio::RATE / FPS) + first, last - first)
                .map_err(|_| 0x8007001eu32 as i32)?;
            write_sample(
                &writer,
                sound,
                &pcm,
                time(i),
                (last as i128 * 10_000_000 / audio::RATE as i128) as i64,
            )?;
        }
        if !progress.frame(i + 1) {
            return Err(0x80004004u32 as i32);
        }
    }
    method!(writer, 11,)
}
pub fn save(path: &std::path::Path, clip: &Clip, progress: &Progress) -> Status {
    use std::os::windows::ffi::OsStrExt;
    let url: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        check(CoInitializeEx(std::ptr::null_mut(), 0))?;
        let result = check(MFStartup(0x20070, 0)).and_then(|_| {
            let r = encode(&url, clip, progress);
            MFShutdown();
            r
        });
        CoUninitialize();
        result
    }
}

unsafe fn write_sample<T>(writer: &Com, stream: u32, data: &[T], start: i64, end: i64) -> Status {
    let mut p = std::ptr::null_mut();
    let null: Ptr = std::ptr::null_mut();
    let n = std::mem::size_of_val(data) as u32;
    check(MFCreateMemoryBuffer(n, &mut p))?;
    let buf = Com(p);
    let mut dst = std::ptr::null_mut();
    method!(buf,3,*mut *mut u8=>&mut dst,*mut u32=>null.cast(),*mut u32=>null.cast())?;
    std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), dst, n as usize);
    method!(buf, 4,)?;
    method!(buf,6,u32=>n)?;
    check(MFCreateSample(&mut p))?;
    let sample = Com(p);

    method!(sample,36,i64=>start)?;
    method!(sample,38,i64=>end-start)?;
    method!(sample,42,Ptr=>buf.0)?;
    method!(writer,6,u32=>stream,Ptr=>sample.0)?;
    Ok(())
}
unsafe fn audio_type(output: bool) -> Result<Com, i32> {
    let mut p = std::ptr::null_mut();
    check(MFCreateMediaType(&mut p))?;
    let m = Com(p);
    let major = guid(0x73647561_0000_0010_8000_00aa00389b71);
    let subtype = guid(if output {
        0x00001610_0000_0010_8000_00aa00389b71
    } else {
        0x00000001_0000_0010_8000_00aa00389b71
    });
    method!(m,24,*const Guid=>&guid(0x48eba18e_f8c9_4687_bf11_0a74c9f96a8f),*const Guid=>&major)?;
    method!(m,24,*const Guid=>&guid(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5),*const Guid=>&subtype)?;
    for (key, v) in [
        (0x37e48bf5_645e_4c5b_89de_ada9e29b696a, 2u32),
        (0x5faeeae7_0290_4c31_9e8a_c534f68d9dba, audio::RATE as u32),
        (0xf2deb57f_40fa_4764_aa33_ed4f2d1ff669, 16),
        (
            0x1aab75c8_cfef_451c_ab95_ac034b8e1731,
            if output {
                20000
            } else {
                audio::RATE as u32 * 4
            },
        ),
    ] {
        method!(m,21,*const Guid=>&guid(key),u32=>v)?;
    }
    if !output {
        method!(m,21,*const Guid=>&guid(0x322de230_9eeb_43bd_ab7a_ff412251541d),u32=>4)?;
    }
    Ok(m)
}

#[link(name = "kernel32")]
extern "system" {
    fn GetDriveTypeW(root: *const u16) -> u32;
}
pub fn decode_audio(path: &std::path::Path, folder: &std::path::Path) -> Result<Sound, String> {
    decode_pcm(path, folder, None)
}
pub fn extract_audio(layer: &visual::Layer, folder: &std::path::Path) -> Result<Sound, String> {
    let source = layer.source.as_ref().ok_or("Select a video layer.")?;
    let meta = source
        .path
        .metadata()
        .map_err(|_| "Source video missing. Restore the original file.")?;
    if meta.len() != source.len || meta.modified().ok() != source.modified {
        return Err("Source video changed. Reimport it before extracting audio.".into());
    }
    let mut s = decode_pcm(&source.path, folder, Some((source.timestamp, layer.ticks)))?;
    s.file
        .set_len((layer.ticks * (audio::RATE / FPS) * 4) as u64)
        .map_err(|_| "Cannot cache the extracted audio. Check free space.")?;
    s.peaks.resize(layer.ticks, 0);
    Ok(s)
}
fn decode_pcm(
    path: &std::path::Path,
    folder: &std::path::Path,
    align: Option<(i64, usize)>,
) -> Result<Sound, String> {
    use std::{
        io::Write,
        os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    };
    if !local_path(path)
        || !local_path(folder)
        || !path.canonicalize().is_ok_and(|p| local_path(&p))
        || !folder.canonicalize().is_ok_and(|p| local_path(&p))
    {
        return Err("Choose a local audio file and check local app storage.".into());
    }
    let invalid = "No readable audio stream. Choose another local file.";
    if !path.is_file() {
        return Err(invalid.into());
    }
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(0x04000000)
        .open(folder.join(format!(".import-{}.tmp", storage::stamp())))
        .map_err(|e| format!("Audio cache unavailable. {e}"))?;
    let mut peaks = Vec::new();
    let mut frames = 0usize;
    let mut peak = 0;
    let url: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let result = unsafe {
        let null = std::ptr::null_mut();
        check(CoInitializeEx(null, 0)).map_err(|_| "Windows audio initialization failed.")?;
        let status = check(MFStartup(0x20070, 0)).and_then(|_| {
            let r = read_sound(&url, |time, bytes| {
                let mut bytes = bytes;
                if let Some((epoch, ticks)) = align {
                    let max = ticks * (audio::RATE / FPS);
                    let target = (((time as i128 - epoch as i128) * audio::RATE as i128
                        + 5_000_000)
                        .div_euclid(10_000_000)) as i64;
                    if target >= max as i64 {
                        return Ok(false);
                    }
                    if target < frames as i64 {
                        let skip = (frames as i64 - target).min((bytes.len() / 4) as i64) as usize;
                        bytes = &bytes[skip * 4..];
                    } else if target > frames as i64 {
                        let new = target as usize;
                        if new / (audio::RATE / FPS) > peaks.len() {
                            if frames % (audio::RATE / FPS) != 0 {
                                peaks.push(peak);
                                peak = 0;
                            }
                            peaks.resize(new / (audio::RATE / FPS), 0);
                        }
                        std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(new as u64 * 4))
                            .map_err(|_| 0x80070070u32 as i32)?;
                        frames = new;
                    }
                    bytes = &bytes[..bytes.len().min((max - frames) * 4)];
                }

                file.write_all(bytes).map_err(|_| 0x80070070u32 as i32)?;
                for frame in bytes.chunks_exact(4) {
                    for b in frame.chunks_exact(2) {
                        peak = peak.max(i16::from_le_bytes([b[0], b[1]]).unsigned_abs());
                    }
                    frames += 1;
                    if frames % (audio::RATE / FPS) == 0 {
                        peaks.push(peak);
                        peak = 0;
                    }
                }
                Ok(true)
            });
            MFShutdown();
            r
        });
        CoUninitialize();
        status
    };
    let storage_error = "Cannot cache audio. Check free space on the local app drive.";
    result.map_err(|e| {
        if e as u32 == 0x80070070 {
            storage_error.to_string()
        } else if align.is_some() {
            format!("No readable audio in this video (0x{e:08X}). The layer stays silent.")
        } else {
            format!("Windows cannot read this audio (0x{e:08X}). Check the file or convert it to PCM WAV.")
        }
    })?;
    if frames == 0 {
        return Err(invalid.into());
    }
    if frames % (audio::RATE / FPS) != 0 {
        peaks.push(peak);
        file.write_all(&vec![
            0;
            4 * (audio::RATE / FPS - frames % (audio::RATE / FPS))
        ])
        .map_err(|_| storage_error)?;
    }
    Ok(Sound {
        file: Arc::new(file),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        peaks,
    })
}
unsafe fn read_sound(
    url: &[u16],
    mut write: impl FnMut(i64, &[u8]) -> Result<bool, i32>,
) -> Status {
    let null = std::ptr::null_mut();
    let mut p = null;
    let reader = open_reader(url, false)?;
    let stream = 0xfffffffdu32;
    let pcm = audio_type(false)?;
    method!(reader,4,u32=>0xfffffffe,i32=>0)?;
    method!(reader,4,u32=>stream,i32=>1)?;
    method!(reader,7,u32=>stream,Ptr=>null,Ptr=>pcm.0)?;
    loop {
        let mut flags = 0u32;
        let mut sample = null;
        let mut time = 0i64;
        method!(reader,9,u32=>stream,u32=>0,Ptr=>null,*mut u32=>&mut flags,*mut i64=>&mut time,*mut Ptr=>&mut sample)?;
        let sample = (!sample.is_null()).then(|| Com(sample));
        if flags & 1 != 0 {
            return Err(0x80004005u32 as i32);
        }
        if flags & 0x30 != 0 {
            let fmt = current_type(&reader, stream)?;
            verify_subtype(&fmt, 1)?;
            for (key, expected) in [
                (0x37e48bf5_645e_4c5b_89de_ada9e29b696a, 2),
                (0x5faeeae7_0290_4c31_9e8a_c534f68d9dba, audio::RATE as u32),
                (0xf2deb57f_40fa_4764_aa33_ed4f2d1ff669, 16),
            ] {
                let mut value = 0;
                method!(fmt,7,*const Guid=>&guid(key),*mut u32=>&mut value)?;
                if value != expected {
                    return Err(BAD_FORMAT);
                }
            }
        }
        if let Some(sample) = sample {
            method!(sample,41,*mut Ptr=>&mut p)?;
            let buf = Com(p);
            let mut bytes = std::ptr::null_mut::<u8>();
            let mut len = 0u32;
            method!(buf,3,*mut *mut u8=>&mut bytes,Ptr=>null,*mut u32=>&mut len)?;
            let result = if len == 0 {
                Ok(true)
            } else if bytes.is_null() || len % 4 != 0 {
                Err(-1)
            } else {
                write(time, std::slice::from_raw_parts(bytes, len as usize))
            };
            method!(buf, 4,)?;
            if !result? {
                return Ok(());
            }
        }
        if flags & 2 != 0 {
            return Ok(());
        }
    }
}

pub fn local_path(path: &std::path::Path) -> bool {
    let drive = match path.components().next() {
        Some(std::path::Component::Prefix(p)) => match p.kind() {
            std::path::Prefix::Disk(d) | std::path::Prefix::VerbatimDisk(d) => d,
            _ => return false,
        },
        _ => return false,
    };
    matches!(
        unsafe { GetDriveTypeW([drive as u16, 58, 92, 0].as_ptr()) },
        2 | 3 | 5 | 6
    )
}

unsafe fn attributes() -> Result<Com, i32> {
    let mut p = std::ptr::null_mut();
    check(MFCreateAttributes(&mut p, 2))?;
    Ok(Com(p))
}
unsafe fn open_reader(url: &[u16], advanced: bool) -> Result<Com, i32> {
    let attrs = if advanced {
        let a = attributes()?;
        method!(a,21,*const Guid=>&guid(0x0f81da2c_b537_4672_a8b2_a681b17307a3),u32=>1)?;
        Some(a)
    } else {
        None
    };
    let options = attrs.as_ref().map_or(std::ptr::null_mut(), |a| a.0);
    let mut reader = std::ptr::null_mut();
    if MFCreateSourceReaderFromURL(url.as_ptr(), options, &mut reader) >= 0 {
        return Ok(Com(reader));
    }

    let null = std::ptr::null_mut();
    let mut p = null;
    check(MFCreateFile(1, 0, 0, url.as_ptr(), &mut p))?;
    let bytes = Com(p);
    check(MFCreateSourceReaderFromByteStream(bytes.0, options, &mut p))?;
    Ok(Com(p))
}
pub fn decode_video(
    path: &std::path::Path,
    folder: &std::path::Path,
) -> Result<visual::Layer, String> {
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt};
    if !local_path(path)
        || !path.canonicalize().is_ok_and(|p| local_path(&p))
        || !path.is_file()
        || !folder.canonicalize().is_ok_and(|p| local_path(&p))
    {
        return Err("Choose a local video file.".into());
    }
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(0x04000000)
        .open(folder.join(format!(".layer-{}.tmp", storage::stamp())))
        .map_err(|e| format!("Video cache unavailable. {e}"))?;
    let wide_path =
        |p: &std::path::Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let mut stage = "Initialize Windows media";
    let result = unsafe {
        check(CoInitializeEx(std::ptr::null_mut(), 0))
            .map_err(|_| "Windows video initialization failed.")?;
        let r = check(MFStartup(0x20070, 0)).and_then(|_| {
            let v = read_video(&wide_path(path), &wide_path(folder), &mut file, &mut stage);
            MFShutdown();
            v
        });
        CoUninitialize();
        r
    };
    let (width, height, times, ticks, timestamp) = result.map_err(|e| {
        let message = match e as u32 {
            0x80070070 => "Video cache full. Free space on the cache drive or use a shorter clip.",
            0x80070005 | 0x80070020 => {
                "File access denied. Check permissions or close the other editor."
            }
            0xc00d36b3 => "No video stream was found.",
            0xc00d36c4 => "Unsupported container or unreadable file. Try a local MP4.",
            0xc00d5212 | 0xc00d36b4 | 0xc00d6d60 => {
                "Unsupported codec or output format. Try H.264 8-bit MP4."
            }
            _ => "Windows could not read this clip.",
        };
        format!("{stage} (0x{e:08X}). {message}")
    })?;
    let meta = path.metadata().map_err(|_| "Source video unavailable.")?;
    Ok(visual::Layer {
        source: Some(visual::MediaSource {
            path: path.to_owned(),
            timestamp,
            len: meta.len(),
            modified: meta.modified().ok(),
        }),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        width,
        height,
        ticks,
        pixels: visual::Pixels::Video(file, times),
    })
}
const BAD_FORMAT: i32 = 0xc00d36b4u32 as i32;
const VIDEO: u32 = 0xfffffffc;
const NV12: u32 = 0x3231564e;
unsafe fn current_type(reader: &Com, stream: u32) -> Result<Com, i32> {
    let mut p = std::ptr::null_mut();
    method!(reader,6,u32=>stream,*mut Ptr=>&mut p)?;
    Ok(Com(p))
}
unsafe fn verify_subtype(fmt: &Com, code: u32) -> Status {
    let mut kind = guid(0);
    method!(fmt,10,*const Guid=>&guid(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5),*mut Guid=>&mut kind)?;
    if kind != guid((code as u128) << 96 | 0x0000_0010_8000_00aa00389b71) {
        return Err(BAD_FORMAT);
    }
    Ok(())
}
#[derive(Clone, Copy)]
struct VideoFormat {
    w: usize,
    h: usize,
    stride: usize,
}
unsafe fn video_format(reader: &Com) -> Result<VideoFormat, i32> {
    let fmt = current_type(reader, VIDEO)?;
    verify_subtype(&fmt, NV12)?;
    let mut packed = 0u64;
    method!(fmt,8,*const Guid=>&guid(0x1652c33d_d6b2_4012_b834_72030849a37d),*mut u64=>&mut packed)?;
    let (w, h) = ((packed >> 32) as usize, packed as u32 as usize);
    if !(2..=4096).contains(&w) || !(2..=4096).contains(&h) || w % 2 != 0 || h % 2 != 0 {
        return Err(BAD_FORMAT);
    }
    let mut stride = 0u32;
    let _ = method!(fmt,7,*const Guid=>&guid(0x644b4e48_1e02_4516_b0eb_c01ca9d49ac6),*mut u32=>&mut stride);
    Ok(VideoFormat {
        w,
        h,
        stride: stride as usize,
    })
}
unsafe fn video_reader(
    url: &[u16],
    advanced: bool,
    stage: &mut &'static str,
) -> Result<(Com, VideoFormat), i32> {
    *stage = "Open local video";
    let reader = open_reader(url, advanced)?;
    *stage = "Select video stream";
    method!(reader,4,u32=>0xfffffffe,i32=>0)?;
    method!(reader,4,u32=>VIDEO,i32=>1)?;
    *stage = "Configure decoder";
    let mut p = std::ptr::null_mut();
    check(MFCreateMediaType(&mut p))?;
    let video = Com(p);
    method!(video,24,*const Guid=>&guid(0x48eba18e_f8c9_4687_bf11_0a74c9f96a8f),*const Guid=>&guid(0x73646976_0000_0010_8000_00aa00389b71))?;
    method!(video,24,*const Guid=>&guid(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5),*const Guid=>&guid(0x3231564e_0000_0010_8000_00aa00389b71))?;
    if let Err(err) = method!(reader,7,u32=>VIDEO,Ptr=>std::ptr::null_mut(),Ptr=>video.0) {
        if advanced {
            return Err(err);
        }
        drop(reader);
        return video_reader(url, true, stage);
    }
    *stage = "Read NV12 format (even dimensions up to 4096)";
    let format = video_format(&reader)?;
    Ok((reader, format))
}
fn index_frames(
    mut entries: Vec<(i64, usize, i64)>,
) -> Result<(Vec<(u64, usize)>, usize, i64), i32> {
    entries.sort_by_key(|v| v.0);
    let first = entries.first().ok_or(0xc00d36b3u32 as i32)?.0;
    let mut end = 0u64;
    let mut times = Vec::with_capacity(entries.len());
    for (stamp, slot, duration) in entries {
        let time = stamp.checked_sub(first).ok_or(BAD_FORMAT)? as u64;
        let duration = if duration > 0 {
            duration as u64
        } else {
            times.last().map_or(
                333333,
                |(prev, _)| if time > *prev { time - *prev } else { 333333 },
            )
        };
        end = end.max(time.checked_add(duration).ok_or(BAD_FORMAT)?);
        times.push((time, slot));
    }
    let ticks = (end as u128 * FPS as u128)
        .saturating_sub(FPS as u128 / 2)
        .div_ceil(10_000_000)
        .max(1) as usize;
    Ok((times, ticks, first))
}
unsafe fn read_video(
    url: &[u16],
    folder: &[u16],
    file: &mut std::fs::File,
    stage: &mut &'static str,
) -> Result<(usize, usize, Vec<(u64, usize)>, usize, i64), i32> {
    use std::io::Write;
    let null = std::ptr::null_mut();
    let (reader, mut format) = video_reader(url, false, stage)?;
    let stream = VIDEO;
    let mut entries = Vec::new();
    let mut data = Vec::new();
    let mut budget = 0u64;
    let disk = 0x80070070u32 as i32;
    loop {
        let mut flags = 0u32;
        let mut timestamp = 0i64;
        let mut sample = null;
        *stage = "Decode video frame";
        method!(reader,9,u32=>stream,u32=>0,Ptr=>null,*mut u32=>&mut flags,*mut i64=>&mut timestamp,*mut Ptr=>&mut sample)?;
        let sample = (!sample.is_null()).then(|| Com(sample));
        if flags & 1 != 0 {
            return Err(0x80004005u32 as i32);
        }
        if flags & 0x30 != 0 {
            *stage = "Update decoded video format";
            let updated = video_format(&reader)?;
            if !entries.is_empty() && (format.w, format.h) != (updated.w, updated.h) {
                *stage = "Resolution changed mid-clip";
                return Err(BAD_FORMAT);
            }
            format = updated;
        }
        if let Some(sample) = sample {
            let mut duration = 0i64;
            let _ = method!(sample,37,*mut i64=>&mut duration);
            data.resize(format.w * format.h * 3 / 2, 0u8);
            *stage = "Check video cache space";
            if budget < data.len() as u64 {
                let mut free = 0;
                if cache::GetDiskFreeSpaceExW(folder.as_ptr(), &mut free, 0, 0) == 0 {
                    return Err(0x80070000u32 as i32
                        | std::io::Error::last_os_error().raw_os_error().unwrap_or(31));
                }
                budget = free.saturating_sub(256 << 20).min(64 << 20);
                if budget < data.len() as u64 {
                    return Err(disk);
                }
            }
            *stage = "Read NV12 rows";
            read_plane(&sample, &mut data, format)?;
            *stage = "Write video cache";
            file.write_all(&data)
                .map_err(|e| 0x80070000u32 as i32 | e.raw_os_error().unwrap_or(29))?;
            budget -= data.len() as u64;
            entries.push((timestamp, entries.len(), duration));
        }
        if flags & 2 != 0 {
            break;
        }
    }
    *stage = "Index video timestamps";
    let (times, ticks, first) = index_frames(entries)?;
    Ok((format.w, format.h, times, ticks, first))
}
fn pack_rows(src: &[u8], out: &mut [u8], format: VideoFormat) -> Status {
    let VideoFormat { w, h, stride } = format;
    let rows = h + h / 2;
    if out.len() != w * rows {
        return Err(BAD_FORMAT);
    }
    if src.len() == out.len() {
        out.copy_from_slice(src);
        return Ok(());
    }
    let (pitch, lines) = if stride >= w && stride * rows == src.len() {
        (stride, h)
    } else if let Some(lines) = [h.next_multiple_of(16), h.next_multiple_of(32)]
        .into_iter()
        .find(|&n| stride >= w && stride * (n + n / 2) == src.len())
    {
        (stride, lines)
    } else if src.len() % rows == 0 && src.len() / rows >= w {
        (src.len() / rows, h)
    } else if stride >= w && stride * (rows - 1) + w <= src.len() && src.len() < stride * rows {
        (stride, h)
    } else {
        return Err(BAD_FORMAT);
    };
    for (i, row) in out.chunks_exact_mut(w).enumerate() {
        let start = if i < h { i } else { i - h + lines } * pitch;
        row.copy_from_slice(&src[start..start + w]);
    }
    Ok(())
}
unsafe fn read_plane(sample: &Com, data: &mut [u8], format: VideoFormat) -> Status {
    let null = std::ptr::null_mut();
    let mut p = null;
    method!(sample,41,*mut Ptr=>&mut p)?;
    let buf = Com(p);
    let mut ptr = null;
    if method!(buf,0,*const Guid=>&guid(0x7dc9d5f9_9ed9_44ec_9bbf_0600bb589fbb),*mut Ptr=>&mut ptr)
        .is_ok()
    {
        let plane = Com(ptr);
        let mut len = 0u32;
        if method!(plane,7,*mut u32=>&mut len).is_ok()
            && len as usize == data.len()
            && method!(plane,8,*mut u8=>data.as_mut_ptr(),u32=>len).is_ok()
        {
            return Ok(());
        }
    }
    let mut bytes = std::ptr::null_mut::<u8>();
    let mut n = 0u32;
    method!(buf,3,*mut *mut u8=>&mut bytes,Ptr=>null,*mut u32=>&mut n)?;
    let result = if bytes.is_null() {
        Err(BAD_FORMAT)
    } else {
        pack_rows(std::slice::from_raw_parts(bytes, n as usize), data, format)
    };
    method!(buf, 4,)?;
    result
}
pub mod device;

#[cfg(test)]
#[test]
fn nv12_padding_and_timestamp_order() {
    let mut packed = [0; 12];
    let format = VideoFormat {
        w: 4,
        h: 2,
        stride: 8,
    };
    let bytes = [
        1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0, 9, 10, 11, 12, 0, 0, 0, 0,
    ];
    pack_rows(&bytes, &mut packed, format).unwrap();
    assert_eq!(packed, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    let mut padded = vec![0; 8 * 24];
    padded[..16].copy_from_slice(&bytes[..16]);
    padded[128..132].copy_from_slice(&bytes[16..20]);
    pack_rows(&padded, &mut packed, format).unwrap();
    assert_eq!(&packed[8..], &[9, 10, 11, 12]);
    assert!(pack_rows(&bytes[..11], &mut packed, format).is_err());
    let (frames, ticks, first) = index_frames(vec![
        (900000, 0, 500000),
        (-100000, 1, 500000),
        (400000, 2, 500000),
    ])
    .unwrap();
    assert_eq!(first, -100000);
    assert_eq!(ticks, 9);
    assert_eq!(frames, [(0, 1), (500000, 2), (1000000, 0)]);
    assert!(index_frames(vec![]).is_err());
}
