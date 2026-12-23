use super::*;
use std::os::windows::ffi::OsStrExt;
type H = usize;
#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut H, input: *const H, out: H) -> i32;
    fn GdiplusShutdown(token: H);
    fn GdipLoadImageFromFile(name: *const u16, image: *mut H) -> i32;
    fn GdipDisposeImage(image: H) -> i32;
    fn GdipGetImageWidth(image: H, w: *mut u32) -> i32;
    fn GdipGetImageHeight(image: H, h: *mut u32) -> i32;
    fn GdipCreateBitmapFromScan0(
        w: i32,
        h: i32,
        stride: i32,
        fmt: i32,
        bytes: *mut u32,
        bmp: *mut H,
    ) -> i32;
    fn GdipGetImageGraphicsContext(image: H, g: *mut H) -> i32;
    fn GdipSetInterpolationMode(g: H, mode: i32) -> i32;
    fn GdipDrawImageRectI(g: H, image: H, x: i32, y: i32, w: i32, h: i32) -> i32;
    fn GdipDeleteGraphics(g: H) -> i32;
}
struct Session(H, H, H, H);
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            if self.3 != 0 {
                GdipDeleteGraphics(self.3);
            }
            if self.2 != 0 {
                GdipDisposeImage(self.2);
            }
            if self.1 != 0 {
                GdipDisposeImage(self.1);
            }
            GdiplusShutdown(self.0);
        }
    }
}
#[derive(PartialEq)]
pub struct Image {
    pub path: PathBuf,
    pub pixels: Vec<u32>,
}
pub unsafe fn load(path: PathBuf) -> Result<Arc<Image>, String> {
    let pixels = decode(&path, 1920, 1080)?.2;
    Ok(Arc::new(Image { path, pixels }))
}
pub unsafe fn decode(
    path: &std::path::Path,
    width: i32,
    height: i32,
) -> Result<(usize, usize, Vec<u32>), String> {
    if !export::local_path(&path) || !path.canonicalize().is_ok_and(|p| export::local_path(&p)) {
        return Err("Choose a local wallpaper file.".into());
    }
    let mut token = 0;

    let input = [1usize, 0, 0];
    if GdiplusStartup(&mut token, input.as_ptr(), 0) != 0 {
        return Err("Windows image service unavailable.".into());
    }
    let mut s = Session(token, 0, 0, 0);
    let (mut w, mut h) = (0, 0);
    let url: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    if GdipLoadImageFromFile(url.as_ptr(), &mut s.1) != 0
        || GdipGetImageWidth(s.1, &mut w) != 0
        || GdipGetImageHeight(s.1, &mut h) != 0
        || w == 0
        || h == 0
        || w as u64 * h as u64 > 64000000
    {
        return Err("Wallpaper unavailable. Choose a PNG, JPEG or BMP up to 64 MP.".into());
    }
    let alpha = width == 0;
    let (width, height) = if alpha {
        let scale = (4096. / w.max(h) as f64).min(1.);
        (
            ((w as f64 * scale).round() as i32).max(1),
            ((h as f64 * scale).round() as i32).max(1),
        )
    } else {
        (width, height)
    };
    let mut pixels = vec![if alpha { 0 } else { 0x101115u32 }; (width * height) as usize];
    let scale = (width as f64 / w as f64).max(height as f64 / h as f64);
    let (a, b) = (
        (scale * w as f64).ceil() as i32,
        (scale * h as f64).ceil() as i32,
    );
    if GdipCreateBitmapFromScan0(
        width,
        height,
        width * 4,
        if alpha { 0xe200b } else { 0x22009 },
        pixels.as_mut_ptr(),
        &mut s.2,
    ) != 0
        || GdipGetImageGraphicsContext(s.2, &mut s.3) != 0
        || GdipSetInterpolationMode(s.3, 7) != 0
        || GdipDrawImageRectI(s.3, s.1, (width - a) / 2, (height - b) / 2, a, b) != 0
    {
        return Err("Could not render this wallpaper.".into());
    }
    drop(s);
    Ok((width as usize, height as usize, pixels))
}
pub fn scaled(image: &Image, w: usize, h: usize) -> Vec<u32> {
    if (w, h) == (1920, 1080) {
        return image.pixels.clone();
    }
    (0..w * h)
        .map(|i| image.pixels[(i / w * 1080 / h) * 1920 + (i % w) * 1920 / w])
        .collect()
}
pub fn blur(src: &[u32], amount: usize, out: &mut [u32]) {
    let w = if out.len() == 1920 * 1080 { 1920 } else { 1280 };
    let h = out.len() / w;
    let radius = (amount.min(100) * w / 1200).max(1);
    let mut temp = vec![0; out.len()];
    pass(src, &mut temp, w, h, radius);
    pass(&temp, out, h, w, radius);
}
fn pass(src: &[u32], dst: &mut [u32], n: usize, lines: usize, r: usize) {
    let pack = |v: u32| {
        let p = v as u64;
        (p & 255) | ((p & 0xff00) << 12) | ((p & 0xff0000) << 24)
    };
    for i in 0..lines {
        let row = &src[i * n..][..n];
        let mut sum: u64 = row[..r].iter().copied().map(pack).sum();
        for x in 0..n {
            if x > r {
                sum -= pack(row[x - r - 1]);
            }
            if x + r < n {
                sum += pack(row[x + r]);
            }
            let d = ((x + r + 1).min(n) - x.saturating_sub(r)) as u32;
            let channel = |shift: u32| ((sum >> shift) & 0xfffff) as u32 / d;
            dst[x * lines + i] = channel(0) | (channel(20) << 8) | (channel(40) << 16);
        }
    }
}

pub fn same(a: &std::path::Path, b: &std::path::Path) -> bool {
    a == b || a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}
#[derive(Default)]
pub struct Gallery {
    pub page: usize,
    paths: Vec<PathBuf>,
    pub tiles: Vec<Option<Vec<u32>>>,
    pending: Option<Receiver<(usize, Vec<u32>)>>,
}
impl Gallery {
    pub fn refresh(&mut self) {
        self.paths.clear();
        self.tiles.clear();
        self.pending = None;
    }
    pub fn prepare(&mut self, library: &[PathBuf]) {
        let start = (self.page * 20).min(library.len());
        let files = &library[start..(start + 20).min(library.len())];
        if self.paths == files {
            return;
        }
        self.refresh();
        self.paths = files.to_vec();
        self.tiles.resize(files.len(), None);
        if files.is_empty() {
            return;
        }
        let paths = self.paths.clone();
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .spawn(move || {
                for (i, p) in paths.iter().enumerate() {
                    let pixels = unsafe { decode(p, 144, 144) }
                        .map(|v| v.2)
                        .unwrap_or_default();
                    if tx.send((i, pixels)).is_err() {
                        break;
                    }
                }
            })
            .is_ok()
        {
            self.pending = Some(rx);
        } else {
            for slot in &mut self.tiles {
                *slot = Some(vec![]);
            }
        }
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        let mut changed = false;
        loop {
            match rx.try_recv() {
                Ok((i, pixels)) => {
                    self.tiles[i] = Some(pixels);
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                    break;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
#[test]
fn imported_wallpaper_blur_preserves_original() {
    let mut scene = scene::Scene::default();
    let mut pixels = vec![0; 1920 * 1080];
    for row in pixels.chunks_exact_mut(1920) {
        row[960..].fill(0xffffff);
    }
    scene.image = Some(Arc::new(Image {
        path: PathBuf::new(),
        pixels,
    }));
    scene.id = 40;
    scene.blur = 0;
    for preset in [Preset::Hd30, Preset::Full60] {
        scene.rebuild(preset);
        let edge = preset.dims().0 / 2;
        let original = scene.bg.clone();
        assert_eq!(original[edge - 1], 0);
        assert!(scene.set_blur(100));
        assert!(scene.bg[edge - 1] > 0 && scene.bg[edge] < 0xffffff);
        assert_eq!(original[edge - 1], 0);
        assert!(scene.set_blur(0));
        assert_eq!(scene.bg, original);
    }
}
