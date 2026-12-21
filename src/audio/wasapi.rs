use super::*;
use std::{ffi::c_void, ptr::null_mut};
type P = *mut c_void;
type R<T> = Result<T, String>;
#[repr(C)]
#[derive(PartialEq, Eq)]
struct Id(u32, u16, u16, [u8; 8]);
const fn id(v: u128) -> Id {
    Id(
        (v >> 96) as _,
        (v >> 80) as _,
        (v >> 64) as _,
        (v as u64).to_be_bytes(),
    )
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: P, mode: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(class: *const Id, outer: P, ctx: u32, iid: *const Id, obj: *mut P) -> i32;
    fn CoTaskMemFree(p: P);
    fn PropVariantClear(p: *mut Variant) -> i32;
}
#[repr(C)]
struct Variant {
    kind: u16,
    pad: [u16; 3],
    text: *mut u16,
    extra: usize,
}
#[repr(C)]
struct Key(Id, u32);
struct Com(P);
struct Apt;
impl Drop for Apt {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
fn check(hr: i32) -> R<i32> {
    if hr < 0 {
        Err(format!("Windows audio error 0x{hr:08X}"))
    } else {
        Ok(hr)
    }
}
macro_rules! call{
 ($o:expr,$slot:expr $(,$t:ty=>$v:expr)*)=>{{
 let ptr=$o.0;
 let f:unsafe extern "system" fn(P,$($t),*)->i32=std::mem::transmute(*(*(ptr as *const *const P)).add($slot));
 check(f(ptr,$($v),*))
 }}
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            let _ = call!(self, 2);
        }
    }
}
unsafe fn init() -> R<(Apt, Com)> {
    check(CoInitializeEx(null_mut(), 0))?;
    let apt = Apt;
    let mut p = null_mut();
    check(CoCreateInstance(
        &id(0xbcde0395_e52f_467c_8e3d_c4579291692e),
        null_mut(),
        1,
        &id(0xa95664d2_9614_4f35_a746_de8db63617e6),
        &mut p,
    ))?;
    Ok((apt, Com(p)))
}
unsafe fn wide_slice<'a>(s: *const u16) -> &'a [u16] {
    let mut len = 0;
    while *s.add(len) != 0 {
        len += 1
    }
    std::slice::from_raw_parts(s, len)
}
pub fn devices(kind: usize) -> R<Vec<Endpoint>> {
    thread::spawn(move||unsafe{
 let (_apt,en)=init()?;
 let mut p=null_mut();
 call!(en,3,u32=>kind as u32,u32=>1,*mut P=>&mut p)?;
 let list=Com(p);
 let mut count=0u32;
 call!(list,3,*mut u32=>&mut count)?;
 let mut result=Vec::new();
 for j in 0..count{
 call!(list,4,u32=>j,*mut P=>&mut p)?;
 let dev=Com(p);
 let mut key=null_mut();
 call!(dev,5,*mut *mut u16=>&mut key)?;
 let mut identity=wide_slice(key).to_vec();identity.push(0);CoTaskMemFree(key.cast());
 call!(dev,4,u32=>0,*mut P=>&mut p)?;
 let props=Com(p);
 let mut v:Variant=std::mem::zeroed();
 call!(props,5,*const Key=>&Key(id(0xa45c254e_df1c_4efd_8020_67d146a850e0),14),*mut Variant=>&mut v)?;
 let name=if v.kind==31&&!v.text.is_null(){String::from_utf16_lossy(wide_slice(v.text))}else{format!("Device {}",j+1)};
 PropVariantClear(&mut v);
 result.push(Endpoint{id:identity,name});
 }
 Ok(result)
 }).join().map_err(|_|"Unable to list audio devices".to_string())?
}
struct Format {
    channels: usize,
    rate: usize,
    stride: usize,
    float: bool,
}
impl Format {
    unsafe fn parse(p: P) -> R<Self> {
        let b = p.cast::<u8>();
        let word = |i: usize| b.add(i).cast::<u16>().read_unaligned() as usize;
        let channels = word(2);
        let rate = b.add(4).cast::<u32>().read_unaligned() as usize;
        let tag = match word(0) {
            0xfffe if word(16) >= 22 => {
                let sub = b.add(24).cast::<Id>().read_unaligned();
                if sub == id(0x00000003_0000_0010_8000_00aa00389b71) {
                    3
                } else if sub == id(0x00000001_0000_0010_8000_00aa00389b71) {
                    1
                } else {
                    0
                }
            }
            other => other,
        };
        if !(1..=32).contains(&channels)
            || !(8000..=384000).contains(&rate)
            || !matches!((tag, word(14)), (3, 32) | (1, 16 | 24 | 32))
            || word(12) != channels * word(14) / 8
        {
            return Err("Unsupported device format.".into());
        }
        Ok(Self {
            channels,
            rate,
            stride: word(14) / 8,
            float: tag == 3,
        })
    }
    fn sample(&self, data: &[u8], frame: usize, ch: usize) -> f32 {
        let pos = (frame * self.channels + ch.min(self.channels - 1)) * self.stride;
        let src = &data[pos..pos + self.stride];
        if self.float {
            f32::from_le_bytes(src.try_into().unwrap())
        } else {
            let mut bytes = [0; 4];
            bytes[4 - self.stride..].copy_from_slice(src);
            i32::from_le_bytes(bytes) as f32 / 2147483648.
        }
    }
}
#[derive(Default)]
struct PacketClock {
    anchor: Option<(u64, u64)>,
    previous_end: u64,
}
impl PacketClock {
    fn packet_time(&mut self, pos: u64, frames: u32, rate: usize, timestamp: Option<u64>) -> Option<u64> {
        if self.anchor.is_none() || pos < self.previous_end {
            self.anchor = timestamp.map(|t| (pos, t));
        }
        let (base, start) = self.anchor?;
        let predicted = start.saturating_add(
            ((pos.saturating_sub(base) as u128 * 10_000_000) / rate as u128) as u64,
        );
        self.previous_end = pos.saturating_add(frames as u64);
        // Real gaps are preserved by the device-frame position. Re-anchor on a large
        // device clock correction; ordinary timestamp jitter is not an audio gap.
        if let Some(at) = timestamp.filter(|at| at.abs_diff(predicted) > 200_000) {
            self.anchor = Some((pos, at));
            Some(at)
        } else {
            Some(predicted)
        }
    }
}
#[cfg(test)]
#[test]
fn packet_clock_ignores_small_jitter_and_preserves_real_gaps() {
    let mut clock = PacketClock::default();
    assert_eq!(clock.packet_time(0, 480, 48000, Some(1_000_000)), Some(1_000_000));
    assert_eq!(clock.packet_time(480, 480, 48000, Some(1_104_500)), Some(1_100_000));
    assert_eq!(clock.packet_time(1440, 480, 48000, Some(1_297_000)), Some(1_300_000));
    assert_eq!(clock.packet_time(1920, 480, 48000, None), Some(1_400_000));
    assert_eq!(clock.packet_time(0, 480, 48000, Some(2_000_000)), Some(2_000_000));
}
pub(super) fn run(kind: usize, endpoint: &Endpoint, sink: &mut Sink) -> R<()> {
    unsafe {
        let (_apt, en) = init()?;
        let mut p = null_mut();
        call!(en,5,*const u16=>endpoint.id.as_ptr(),*mut P=>&mut p)?;
        let dev = Com(p);
        call!(dev,3,*const Id=>&id(0x1cb9ad4c_dbfa_4c32_b178_c2f568a703b2),u32=>23,P=>null_mut(),*mut P=>&mut p)?;
        let client = Com(p);
        call!(client,8,*mut P=>&mut p)?;
        let format = Format::parse(p);
        let flags = if kind == 0 { 0x20000 } else { 0 };
        let init = format.and_then(|fmt| {
            call!(client,3,u32=>0,u32=>flags,i64=>2_000_000,i64=>0,P=>p,P=>null_mut()).map(|_| fmt)
        });
        CoTaskMemFree(p);
        let fmt = init?;
        call!(client,14,*const Id=>&id(0xc8adbd64_e71e_48a0_a4de_185c395cd317),*mut P=>&mut p)?;
        let capture = Com(p);
        if sink.gate.lock().unwrap().stop.is_some() {
            return Ok(());
        }
        call!(client, 10)?;
        let mut ending = false;
        let mut packet_clock = PacketClock::default();
        loop {
            let stop = sink.gate.lock().unwrap().stop.is_some();
            if stop && !ending {
                call!(client, 11)?;
                ending = true;
            }
            let mut n = 0u32;
            call!(capture,5,*mut u32=>&mut n)?;
            if n == 0 {
                if ending {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(4));
                continue;
            }
            let mut flags = 0u32;
            let mut at = 0u64;
            let mut pos = 0u64;
            let hr = call!(capture,3,*mut P=>&mut p,*mut u32=>&mut n,*mut u32=>&mut flags,*mut u64=>&mut pos,*mut u64=>&mut at)?;
            if hr == 0x8890001 {
                continue;
            }
            let timestamp = (flags & 4 == 0 && at != 0 && at <= now() + 10_000_000).then_some(at);
            let audio_time = if n != 0 {
                packet_clock.packet_time(pos, n, fmt.rate, timestamp)
            } else {
                timestamp
            };
            let packet = if audio_time.is_none() {
                Err("Device supplied an invalid timestamp.".into())
            } else if flags & 2 != 0 || n == 0 {
                Ok(())
            } else if p.is_null() {
                Err("No audio data.".into())
            } else {
                let data = std::slice::from_raw_parts(
                    p.cast::<u8>(),
                    n as usize * fmt.channels * fmt.stride,
                );
                sink.packet(audio_time.unwrap(), fmt.rate, n as usize, |f, c| {
                    if fmt.channels <= 2 {
                        return fmt.sample(data, f, c);
                    }
                    let mut value = fmt.sample(data, f, c);
                    let mut weight = 1.;
                    for ch in 2..fmt.channels {
                        if ch == 2 || ch % 2 == c {
                            value += 0.707 * fmt.sample(data, f, ch);
                            weight += 0.707;
                        }
                    }
                    value / weight
                })
                .map_err(|e| e.to_string())
            };
            call!(capture,4,u32=>n)?;
            packet?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mix_format_reads_pcm_and_float() {
        for (tag, bits, data) in [
            (1, 16, vec![0, 64]),
            (1, 24, vec![0, 0, 64]),
            (1, 32, vec![0, 0, 0, 64]),
            (3, 32, 0.5f32.to_le_bytes().to_vec()),
        ] {
            let format = [tag as u16, 1, 44100, 0, 0, 0, bits / 8, bits, 0];
            let fmt = unsafe { Format::parse(format.as_ptr() as P) }.unwrap();
            assert_eq!(fmt.rate, 44100);
            for c in 0..2 {
                assert_eq!(fmt.sample(&data, 0, c), 0.5)
            }
        }
    }
}

#[cfg(test)]
#[test]
fn loopback_timing_rejects_packet_jitter_without_losing_frames() {
    for rate in [44100usize, 48000usize] {
        let mut clock = PacketClock::default();
        let mut frames = 0u64;
        for i in 0..1000 {
            let n = [128u32, 119, 137][i % 3];
            let nominal = 1_000_000 + frames * 10_000_000 / rate as u64;
            let jitter = if i % 2 == 0 { 0 } else { 3600 };
            assert_eq!(clock.packet_time(frames, n, rate, Some(nominal+jitter)), Some(nominal));
            frames += n as u64;
        }
        frames += 33;
        let nominal = 1_000_000 + frames * 10_000_000 / rate as u64;
        assert_eq!(clock.packet_time(frames, 128, rate, Some(nominal + 5000)), Some(nominal));
    }
}