use super::*;
use std::io::{self, Write};
struct Codes {
    bytes: Vec<u8>,
    bits: u32,
    used: u32,
}
impl Codes {
    fn push(&mut self, code: u32, width: u32) {
        self.bits |= code << self.used;
        self.used += width;
        while self.used >= 8 {
            self.bytes.push(self.bits as u8);
            self.bits >>= 8;
            self.used -= 8;
        }
    }
}
fn compress(pixels: &[u32], table: &mut [u16]) -> Vec<u8> {
    let mut codes = Codes {
        bytes: Vec::new(),
        bits: 0,
        used: 0,
    };
    let mut next = 258;
    let mut width = 9;
    codes.push(256, width);
    table.fill(0);
    let color = |p: u32| ((p >> 16) & 224) | ((p >> 11) & 28) | ((p >> 6) & 3);
    let mut prefix = color(pixels[0]);
    for &p in &pixels[1..] {
        let c = color(p);
        let index = ((prefix << 8) | c) as usize;
        if table[index] != 0 {
            prefix = table[index] as u32;
            continue;
        }
        codes.push(prefix, width);
        if next == 1 << width && width < 12 {
            width += 1;
        }
        if next < 4096 {
            table[index] = next as u16;
            next += 1;
        } else {
            codes.push(256, width);
            table.fill(0);
            next = 258;
            width = 9;
        }
        prefix = c;
    }
    codes.push(prefix, width);
    if next == 1 << width && width < 12 {
        width += 1;
    }
    codes.push(257, width);
    if codes.used != 0 {
        codes.bytes.push(codes.bits as u8);
    }
    codes.bytes
}
pub fn save(path: &std::path::Path, clip: &Clip, progress: &Progress) -> io::Result<()> {
    let mut file = io::BufWriter::new(std::fs::OpenOptions::new().write(true).open(path)?);
    let (w, h) = clip.output();
    let size = [w as u8, (w >> 8) as u8, h as u8, (h >> 8) as u8];
    file.write_all(b"GIF89a")?;
    file.write_all(&size)?;
    file.write_all(&[247, 0, 0])?;
    for n in 0..256u32 {
        file.write_all(&[
            ((n >> 5) * 255 / 7) as u8,
            (((n >> 2) & 7) * 255 / 7) as u8,
            ((n & 3) * 85) as u8,
        ])?;
    }
    file.write_all(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0")?;
    let fps = clip.fps();
    let time = |i: usize| (i * 100 + fps / 2) / fps;
    let mut table = vec![0; 4096 * 256];
    for i in 0..clip.output_frames() {
        let pixels = clip.render(clip.output_tick(i))?;
        file.write_all(&[
            33,
            249,
            4,
            4,
            (time(i + 1) - time(i)) as u8,
            0,
            0,
            0,
            44,
            0,
            0,
            0,
            0,
        ])?;
        file.write_all(&size)?;
        file.write_all(&[0, 8])?;
        for block in compress(&pixels, &mut table).chunks(255) {
            file.write_all(&[block.len() as u8])?;
            file.write_all(block)?;
        }
        file.write_all(&[0])?;
        if !progress.frame(i + 1) {
            return Err(io::ErrorKind::Interrupted.into());
        }
    }
    file.write_all(&[59])?;
    file.flush()
}
