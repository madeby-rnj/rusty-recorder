// Media Foundation sink writer. COM interface indices include inherited methods.
use super::*;
type Ptr = *mut std::ffi::c_void;
type Status = Result<(), i32>;
#[link(name = "mfplat")]
extern "system" {
    fn MFStartup(version: u32, flags: u32) -> i32;
    fn MFShutdown() -> i32;
    fn MFCreateMediaType(out: *mut Ptr) -> i32;
    fn MFCreateMemoryBuffer(len: u32, out: *mut Ptr) -> i32;
    fn MFCreateSample(out: *mut Ptr) -> i32;
}
#[link(name = "mfreadwrite")]
extern "system" {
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
