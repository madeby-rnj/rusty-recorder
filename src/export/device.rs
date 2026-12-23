use super::*;
use std::{ptr::null_mut as null, sync::mpsc::SyncSender, thread};
#[link(name = "mf")]
extern "system" {
    fn MFEnumDeviceSources(attr: Ptr, list: *mut *mut Ptr, count: *mut u32) -> i32;
    fn MFCreateDeviceSource(attr: Ptr, source: *mut Ptr) -> i32;
}
#[link(name = "mfreadwrite")]
extern "system" {
    fn MFCreateSourceReaderFromMediaSource(src: Ptr, attr: Ptr, out: *mut Ptr) -> i32;
}
#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(ptr: Ptr);
}
const LINK: Guid = guid(0x58f0aad8_22bf_4f8a_bb3d_d2c4978c6e2f);
#[derive(Clone, PartialEq)]
pub struct Device {
    pub name: String,
    link: Vec<u16>,
}
pub struct Frame {
    pub time: Instant,
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}
fn runtime<T>(f: impl FnOnce() -> Result<T, i32>) -> Result<T, String> {
    unsafe {
        check(CoInitializeEx(null(), 0)).map_err(|_| "Camera initialization failed.")?;
        let r = check(MFStartup(0x20070, 0)).and_then(|_| {
            let v = f();
            MFShutdown();
            v
        });
        CoUninitialize();
        r.map_err(|hr| match hr as u32 {
            0x80070005 => "Camera access denied (80070005).".into(),
            0x800700aa | 0x80070020 => "Camera busy. Close other apps.".into(),
            0xc00d3704 => "Start failed (C00D3704).".into(),
            _ => format!("Failed ({:08X}).", hr),
        })
    }
}
unsafe fn filter() -> Result<Com, i32> {
    let a = attributes()?;
    method!(a,24,*const Guid=>&guid(0xc60ac5fe_252a_478f_a0ef_bc8fa5f7cad3),*const Guid=>&guid(0x8ac3587a_4ae7_42d8_99e0_0a6013eef90f))?;
    Ok(a)
}
unsafe fn string(obj: &Com, id: &Guid) -> Result<Vec<u16>, i32> {
    let mut s = null::<u16>();
    let mut n = 0;
    method!(obj,13,*const Guid=>id,*mut *mut u16=>&mut s,*mut u32=>&mut n)?;
    if s.is_null() {
        return Err(-1);
    }
    let v = std::slice::from_raw_parts(s, n as usize).to_vec();
    CoTaskMemFree(s.cast());
    Ok(v)
}
pub type Scan = Receiver<Result<Vec<Device>, String>>;
pub fn list() -> Result<Scan, String> {
    let (send, recv) = mpsc::channel();
    thread::Builder::new()
        .spawn(move || {
            let result = runtime(|| unsafe {
                let a = filter()?;
                let mut list = null();
                let mut n = 0;
                check(MFEnumDeviceSources(a.0, &mut list, &mut n))?;
                let mut out = Vec::new();
                for i in 0..n {
                    let obj = Com(*list.add(i as usize));
                    if let (Ok(name), Ok(mut link)) = (
                        string(&obj, &guid(0x60d0e559_52f8_4fa2_bbce_acdb34a8ec01)),
                        string(&obj, &LINK),
                    ) {
                        if !link.is_empty() {
                            link.push(0);
                            out.push(Device {
                                name: String::from_utf16_lossy(&name),
                                link,
                            });
                        }
                    }
                }
                CoTaskMemFree(list.cast());
                Ok(out)
            });
            let _ = send.send(result);
        })
        .map_err(|e| e.to_string())?;
    Ok(recv)
}
unsafe fn size(fmt: &Com) -> Result<(usize, usize), i32> {
    let mut packed = 0;
    method!(fmt,8,*const Guid=>&guid(0x1652c33d_d6b2_4012_b834_72030849a37d),*mut u64=>&mut packed)?;
    let (w, h) = ((packed >> 32) as usize, packed as u32 as usize);
    if !(2..=1920).contains(&w) || !(2..=1080).contains(&h) || w % 2 != 0 || h % 2 != 0 {
        return Err(BAD_FORMAT);
    }
    Ok((w, h))
}
const YUY2: u32 = u32::from_le_bytes(*b"YUY2");
unsafe fn camera_format(r: &Com) -> Result<(VideoFormat, bool), i32> {
    let fmt = current_type(r, VIDEO)?;
    let (w, h) = size(&fmt)?;
    if verify_subtype(&fmt, YUY2).is_ok() {
        let mut stride = 0u32;
        let _ = method!(fmt,7,*const Guid=>&guid(0x644b4e48_1e02_4516_b0eb_c01ca9d49ac6),*mut u32=>&mut stride);
        return Ok((
            VideoFormat {
                w,
                h,
                stride: stride as usize,
            },
            true,
        ));
    }
    Ok((video_format(r)?, false))
}
fn unpack_yuy2(bytes: &[u8], out: &mut [u8], format: VideoFormat) -> Status {
    let VideoFormat { w, h, stride } = format;
    let pitch = if bytes.len() == 2 * w * h {
        2 * w
    } else if stride >= 2 * w && stride * (h - 1) + 2 * w <= bytes.len() {
        stride
    } else if bytes.len() % h == 0 {
        bytes.len() / h
    } else {
        return Err(BAD_FORMAT);
    };
    if pitch < 2 * w || out.len() != w * h * 3 / 2 {
        return Err(BAD_FORMAT);
    }
    let (y, uv) = out.split_at_mut(w * h);
    for row in (0..h).step_by(2) {
        let a = &bytes[row * pitch..];
        let b = &bytes[(row + 1) * pitch..];
        for x in 0..w {
            y[row * w + x] = a[x * 2];
            y[(row + 1) * w + x] = b[x * 2];
            uv[row / 2 * w + x] = ((a[x * 2 + 1] as u16 + b[x * 2 + 1] as u16 + 1) / 2) as u8;
        }
    }
    Ok(())
}
unsafe fn copy_yuy2(sample: &Com, out: &mut [u8], format: VideoFormat) -> Status {
    let mut p = null();
    method!(sample,41,*mut Ptr=>&mut p)?;
    let buf = Com(p);
    let mut bytes = null::<u8>();
    let mut n = 0u32;
    method!(buf,3,*mut *mut u8=>&mut bytes,Ptr=>null(),*mut u32=>&mut n)?;
    let result = if bytes.is_null() {
        Err(BAD_FORMAT)
    } else {
        unpack_yuy2(std::slice::from_raw_parts(bytes, n as usize), out, format)
    };
    method!(buf, 4,)?;
    result
}
unsafe fn reader(src: &Com) -> Result<(Com, (VideoFormat, bool)), i32> {
    let a = attributes()?;
    method!(a,21,*const Guid=>&guid(0x0f81da2c_b537_4672_a8b2_a681b17307a3),u32=>1)?;
    let mut p = null();
    check(MFCreateSourceReaderFromMediaSource(src.0, a.0, &mut p))?;
    let r = Com(p);
    method!(r,4,u32=>VIDEO,i32=>1)?;
    let mut modes = Vec::new();
    let mut failure = BAD_FORMAT;
    for i in 0..256 {
        if let Err(hr) = method!(r,5,u32=>VIDEO,u32=>i,*mut Ptr=>&mut p) {
            if i == 0 {
                return Err(hr);
            }
            break;
        }
        let fmt = Com(p);
        if let Ok((w, h)) = size(&fmt) {
            let mut fps = 0;
            let _ = method!(fmt,8,*const Guid=>&guid(0xc459a2e8_3d2c_4e44_b132_fee5156c7bb0),*mut u64=>&mut fps);
            let rate = (fps >> 32) / (fps as u32).max(1) as u64;
            let conversion = if verify_subtype(&fmt, NV12).is_ok() {
                0
            } else if verify_subtype(&fmt, YUY2).is_ok() {
                60
            } else {
                180
            };
            modes.push((
                conversion + w.abs_diff(640) + h.abs_diff(400) + rate.abs_diff(30) as usize * 5,
                fmt,
            ));
        }
    }
    modes.sort_by_key(|m| m.0);
    check(MFCreateMediaType(&mut p))?;
    let video = Com(p);
    method!(video,24,*const Guid=>&guid(0x48eba18e_f8c9_4687_bf11_0a74c9f96a8f),*const Guid=>&guid(0x73646976_0000_0010_8000_00aa00389b71))?;
    method!(video,24,*const Guid=>&guid(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5),*const Guid=>&guid(0x3231564e_0000_0010_8000_00aa00389b71))?;
    for (_, fmt) in modes {
        if let Err(hr) = method!(r,7,u32=>VIDEO,Ptr=>null(),Ptr=>fmt.0) {
            failure = hr;
            continue;
        }
        if verify_subtype(&fmt, NV12).is_err() && verify_subtype(&fmt, YUY2).is_err() {
            if let Err(hr) = method!(r,7,u32=>VIDEO,Ptr=>null(),Ptr=>video.0) {
                failure = hr;
                continue;
            }
        }
        match camera_format(&r) {
            Ok(format) => return Ok((r, format)),
            Err(hr) => failure = hr,
        }
    }
    Err(failure)
}
unsafe fn stream(
    src: &Com,
    send: &SyncSender<Frame>,
    stage: &mut &'static str,
    delivered: &mut bool,
) -> Status {
    *stage = "Configure webcam video";
    let (r, (mut format, mut yuy2)) = reader(src)?;
    loop {
        let mut flags = 0;
        let mut stamp = 0;
        let mut p = null();
        *stage = "Read webcam frame";
        method!(r,9,u32=>VIDEO,u32=>0,Ptr=>null(),*mut u32=>&mut flags,*mut i64=>&mut stamp,*mut Ptr=>&mut p)?;
        let sample = (!p.is_null()).then(|| Com(p));
        if flags & 1 != 0 {
            return Err(0x80004005u32 as i32);
        }
        if flags & 0x30 != 0 {
            *stage = "Update webcam format";
            let (updated, packed) = camera_format(&r)?;
            yuy2 = packed;
            if *delivered && (updated.w, updated.h) != (format.w, format.h) {
                *stage = "Webcam resolution changed";
                return Err(BAD_FORMAT);
            }
            format = updated;
        }
        if let Some(sample) = sample {
            let time = Instant::now();
            let VideoFormat { w, h, .. } = format;
            let mut data = vec![0; w * h * 3 / 2];
            *stage = "Copy webcam frame";
            if yuy2 {
                copy_yuy2(&sample, &mut data, format)?;
            } else {
                read_plane(&sample, &mut data, format)?;
            }
            *delivered = true;
            if let Err(mpsc::TrySendError::Disconnected(_)) =
                send.try_send(Frame { time, w, h, data })
            {
                return Ok(());
            }
        }
        if flags & 2 != 0 {
            return Ok(());
        }
    }
}
pub struct Feed {
    pub frames: Receiver<Frame>,
    pub result: Receiver<Result<(), String>>,
    _stop: mpsc::Sender<()>,
}
impl Device {
    pub fn open(self) -> Result<Feed, String> {
        let (send, frames) = mpsc::sync_channel(3);
        let (done, result) = mpsc::channel();
        let (stop, mut cancel) = mpsc::channel::<()>();
        thread::Builder::new()
            .spawn(move || {
                static CAMERA: std::sync::Mutex<()> = std::sync::Mutex::new(());
                let waiting = Instant::now();
                let _guard = loop {
                    match CAMERA.try_lock() {
                        Ok(guard) => break guard,
                        Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
                        Err(std::sync::TryLockError::WouldBlock) => {
                            if waiting.elapsed().as_secs() >= 5 {
                                let _ = done.send(Err(
                                    "Previous camera still closing. Retry shortly.".into(),
                                ));
                                return;
                            }
                            if cancel.recv_timeout(std::time::Duration::from_millis(20))
                                != Err(mpsc::RecvTimeoutError::Timeout)
                            {
                                return;
                            }
                        }
                    }
                };
                let mut stage = "Open webcam";
                let status = runtime(|| unsafe {
                    let mut delivered = false;
                    let mut delays = [150, 350, 650].into_iter();
                    loop {
                        stage = "Open webcam";
                        let result =
                            attempt(&self.link, &mut cancel, &send, &mut stage, &mut delivered);
                        let Err(hr) = result else {
                            return result;
                        };
                        if !transient(hr, delivered) {
                            return result;
                        }
                        let Some(ms) = delays.next() else {
                            return result;
                        };
                        if cancel.recv_timeout(std::time::Duration::from_millis(ms))
                            != Err(mpsc::RecvTimeoutError::Timeout)
                        {
                            return Ok(());
                        }
                    }
                });
                let _ = done.send(status.map_err(|e| format!("{stage} • {e}")));
            })
            .map_err(|e| e.to_string())?;
        Ok(Feed {
            frames,
            result,
            _stop: stop,
        })
    }
}

fn transient(hr: i32, delivered: bool) -> bool {
    !delivered && matches!(hr as u32, 0x800700aa | 0x80070020 | 0xc00d3704)
}
unsafe fn attempt(
    link: &[u16],
    cancel: &mut Receiver<()>,
    send: &SyncSender<Frame>,
    stage: &mut &'static str,
    delivered: &mut bool,
) -> Status {
    let a = filter()?;
    method!(a,25,*const Guid=>&LINK,*const u16=>link.as_ptr())?;
    let mut p = null();
    if cancel.try_recv() == Err(mpsc::TryRecvError::Disconnected) {
        return Ok(());
    }
    check(MFCreateDeviceSource(a.0, &mut p))?;
    let src = Com(p);
    if cancel.try_recv() == Err(mpsc::TryRecvError::Disconnected) {
        let _ = method!(src, 12,);
        return Ok(());
    }
    let raw = p as usize;
    thread::scope(|scope| {
        let (finish, finished) = mpsc::channel::<()>();
        let watch = thread::Builder::new().spawn_scoped(scope, move || {
            if CoInitializeEx(null(), 0) < 0 {
                return;
            }
            while matches!(
                cancel.recv_timeout(std::time::Duration::from_millis(40)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) && matches!(finished.try_recv(), Err(mpsc::TryRecvError::Empty))
            {}
            let source = std::mem::ManuallyDrop::new(Com(raw as Ptr));
            let _ = method!(source, 12,);
            CoUninitialize();
        });
        if watch.is_err() {
            let _ = method!(src, 12,);
            return Err(-1);
        }
        let r = stream(&src, send, stage, delivered);
        let _ = finish.send(());
        r
    })
}
#[cfg(test)]
#[test]
fn retry_only_before_first_frame_on_transient_device_errors() {
    for code in [0x800700aau32, 0x80070020, 0xc00d3704] {
        assert!(transient(code as i32, false));
        assert!(!transient(code as i32, true));
    }
    assert!(!transient(0x80070005u32 as i32, false));
    assert!(!transient(BAD_FORMAT, false));
}

#[cfg(test)]
#[test]
fn padded_camera_rows_become_nv12() {
    let format = VideoFormat {
        w: 2,
        h: 2,
        stride: 6,
    };
    let mut frame = [0; 6];
    let bytes = [16, 120, 17, 130, 0, 0, 18, 124, 19, 132];
    unpack_yuy2(&bytes, &mut frame, format).unwrap();
    assert_eq!(frame, [16, 17, 18, 19, 122, 131]);
    assert!(unpack_yuy2(&bytes[..7], &mut frame, format).is_err());
}
