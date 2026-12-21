use super::*;
use std::collections::VecDeque;
use std::mem::size_of;
#[repr(C)]
struct Header {
    data: *const i16,
    size: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: usize,
    reserved: usize,
}
#[repr(C)]
struct Position {
    kind: u32,
    value: u32,
    extra: u32,
}
#[link(name = "winmm")]
extern "system" {
    fn waveOutOpen(
        h: *mut usize,
        id: u32,
        format: *const u16,
        cb: usize,
        instance: usize,
        flags: u32,
    ) -> u32;
    fn waveOutPrepareHeader(h: usize, header: *mut Header, n: u32) -> u32;
    fn waveOutWrite(h: usize, header: *mut Header, n: u32) -> u32;
    fn waveOutUnprepareHeader(h: usize, header: *mut Header, n: u32) -> u32;
    fn waveOutGetPosition(h: usize, pos: *mut Position, n: u32) -> u32;
    fn waveOutReset(h: usize) -> u32;
    fn waveOutClose(h: usize) -> u32;
}
const SIZE: u32 = size_of::<Header>() as u32;
struct Buffer {
    header: Box<Header>,
    _samples: Vec<i16>,
}
struct Output {
    handle: usize,
    queue: VecDeque<Buffer>,
    first: usize,
    next: usize,
    last: usize,
    played: usize,
}
impl Output {
    fn open(first: usize, last: usize) -> Result<Self, ()> {
        let mut h = 0;
        let bytes = RATE * 4;
        let format = [
            1u16,
            2,
            RATE as u16,
            0,
            bytes as u16,
            (bytes >> 16) as u16,
            4,
            16,
            0,
        ];
        if unsafe { waveOutOpen(&mut h, u32::MAX, format.as_ptr(), 0, 0, 0) } != 0 {
            return Err(());
        }
        Ok(Self {
            handle: h,
            queue: VecDeque::new(),
            first,
            next: first,
            last,
            played: 0,
        })
    }
    unsafe fn tick(&mut self, audio: &Tracks) -> Result<usize, ()> {
        let mut p = Position {
            kind: 2,
            value: 0,
            extra: 0,
        };
        if waveOutGetPosition(self.handle, &mut p, size_of::<Position>() as u32) != 0 || p.kind != 2
        {
            return Err(());
        }
        self.played += p.value.wrapping_sub(self.played as u32) as usize;
        while let Some(b) = self.queue.front_mut() {
            if std::ptr::read_volatile(&b.header.flags) & 1 == 0 {
                break;
            }
            if waveOutUnprepareHeader(self.handle, &mut *b.header, SIZE) != 0 {
                return Err(());
            }
            self.queue.pop_front();
        }
        while self.queue.len() < 4 && self.next < self.last {
            let frames = (self.last - self.next).min(RATE / 20);
            let samples = audio.mix(self.next, frames).map_err(|_| ())?;
            let mut header: Box<Header> = Box::new(std::mem::zeroed());
            header.data = samples.as_ptr();
            header.size = (frames * 4) as u32;
            if waveOutPrepareHeader(self.handle, &mut *header, SIZE) != 0 {
                return Err(());
            }
            let result = waveOutWrite(self.handle, &mut *header, SIZE);
            self.queue.push_back(Buffer {
                header,
                _samples: samples,
            });
            if result != 0 {
                return Err(());
            }
            self.next += frames;
        }
        Ok(if self.queue.is_empty() {
            self.last / TICK
        } else {
            (self.first + self.played) / TICK
        })
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.handle);
            for mut b in self.queue.drain(..) {
                if waveOutUnprepareHeader(self.handle, &mut *b.header, SIZE) != 0 {
                    std::mem::forget(b)
                }
            }
            waveOutClose(self.handle);
        }
    }
}
pub struct Playback {
    started: Instant,
    base: usize,
    output: Option<Output>,
}
impl Playback {
    pub fn new(base: usize, clip: &Clip) -> Result<Self, ()> {
        let mut output = None;
        if clip.audio.audible() {
            let mut device = Output::open(base * TICK, clip.end_tick() * TICK)?;
            unsafe {
                device.tick(&clip.audio)?;
            }
            output = Some(device);
        }
        Ok(Self {
            started: Instant::now(),
            base,
            output,
        })
    }
    pub fn tick(&mut self, clip: &Clip) -> Result<usize, ()> {
        match self.output.as_mut() {
            Some(device) => unsafe { device.tick(&clip.audio) },
            None => Ok(self.base + clock(self.started)),
        }
    }
}
