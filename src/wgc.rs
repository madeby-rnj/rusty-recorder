use super::*;
type P = *mut std::ffi::c_void;
type R<T> = Result<T, i32>;
const NIL: P = std::ptr::null_mut();
#[repr(C)]
struct Id(u32, u16, u16, [u8; 8]);
fn id(n: u128) -> Id {
    Id(
        (n >> 96) as _,
        (n >> 80) as _,
        (n >> 64) as _,
        (n as u64).to_be_bytes(),
    )
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Size(i32, i32);
#[repr(C)]
struct Mapping {
    data: *const u8,
    pitch: u32,
    depth: u32,
}
#[link(name = "combase")]
extern "system" {
    fn RoInitialize(mode: u32) -> i32;
    fn RoUninitialize();
    fn WindowsCreateString(s: *const u16, len: u32, out: *mut P) -> i32;
    fn WindowsDeleteString(s: P) -> i32;
    fn RoGetActivationFactory(s: P, g: *const Id, out: *mut P) -> i32;
}
#[link(name = "d3d11")]
extern "system" {
    fn D3D11CreateDevice(
        a: P,
        ty: u32,
        sw: P,
        flags: u32,
        levels: P,
        n: u32,
        sdk: u32,
        dev: *mut P,
        level: P,
        ctx: *mut P,
    ) -> i32;
    fn CreateDirect3D11DeviceFromDXGIDevice(dx: P, out: *mut P) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(h: Handle, attr: u32, r: P, n: u32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn ClientToScreen(h: Handle, p: *mut [i32; 2]) -> i32;
}
pub(super) unsafe fn uncloaked(hwnd: Handle) -> bool {
    const DWMWA_CLOAKED: u32 = 14;
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        std::ptr::from_mut(&mut cloaked).cast(),
        4,
    ) >= 0
        && cloaked == 0
}
fn ok(hr: i32) -> R<()> {
    if hr < 0 {
        Err(hr)
    } else {
        Ok(())
    }
}
struct Obj(P);
macro_rules! call{($obj:expr,$slot:expr,$ret:ty $(,$ty:ty=>$a:expr)*)=>{{
 let p=$obj.0;
 let f:unsafe extern "system" fn(P,$($ty),*)->$ret=std::mem::transmute(*(*(p as *const *const P)).add($slot));
 f(p,$($a),*)
}}}
impl Obj {
    unsafe fn query(&self, i: u128) -> R<Obj> {
        let mut p = NIL;
        ok(call!(self,0,i32,*const Id=>&id(i),*mut P=>&mut p))?;
        Ok(Obj(p))
    }
    unsafe fn close(&self) {
        if let Ok(c) = self.query(0x30d5a829_7fa4_4026_83bb_d75bae4ea99e) {
            call!(c, 6, i32);
        }
    }
}
impl Drop for Obj {
    fn drop(&mut self) {
        unsafe {
            call!(self, 2, u32);
        }
    }
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}
unsafe fn factory(name: &str, i: u128) -> R<Obj> {
    let s = wide(name);
    let mut text = NIL;
    let mut p = NIL;
    ok(WindowsCreateString(
        s.as_ptr(),
        s.len() as u32 - 1,
        &mut text,
    ))?;
    let hr = RoGetActivationFactory(text, &id(i), &mut p);
    WindowsDeleteString(text);
    ok(hr)?;
    Ok(Obj(p))
}
pub struct Capture {
    preset: Preset,
    session: Obj,
    pool: Obj,
    ctx: Obj,
    stage: Obj,
    size: Size,
    buf: Vec<u32>,
    pub last: Option<Arc<cache::Picture>>,
    _apt: Apartment,
}
impl Drop for Capture {
    fn drop(&mut self) {
        unsafe {
            self.session.close();
            self.pool.close();
        }
    }
}
impl Capture {
    pub unsafe fn new(target: Target, preset: Preset) -> R<Self> {
        let (width, height) = preset.dims();
        ok(RoInitialize(1))?;
        let apt = Apartment;
        let interop = factory(
            "Windows.Graphics.Capture.GraphicsCaptureItem",
            0x3628e81b_3cac_4c60_b7f4_23ce0e0c3356,
        )?;
        let mut p = NIL;
        let (slot, handle) = match target {
            Target::Window { hwnd, .. } => (3, hwnd),
            Target::Display { monitor, .. } => (4, monitor),
        };
        ok(
            call!(interop,slot,i32,Handle=>handle,*const Id=>&id(0x79c3f95b_31f7_4ec2_a464_632ef5d30760),*mut P=>&mut p),
        )?;
        let item = Obj(p);
        let mut size = Size::default();
        ok(call!(item,7,i32,*mut Size=>&mut size))?;
        if size.0 <= 0 || size.1 <= 0 || size.0 > 8192 || size.1 > 8192 {
            return Err(-1);
        }
        let mut context = NIL;
        ok(D3D11CreateDevice(
            NIL,
            1,
            NIL,
            32,
            NIL,
            0,
            7,
            &mut p,
            NIL,
            &mut context,
        ))?;
        let dev = Obj(p);
        let ctx = Obj(context);
        let dx = dev.query(0x54ec77fa_1377_44e6_8c32_88fd5f44c84c)?;
        ok(CreateDirect3D11DeviceFromDXGIDevice(dx.0, &mut p))?;
        let device = Obj(p);
        let desc = [
            size.0 as u32,
            size.1 as u32,
            1,
            1,
            87,
            1,
            0,
            3,
            0,
            0x20000,
            0,
        ];
        ok(call!(dev,5,i32,*const u32=>desc.as_ptr(),P=>NIL,*mut P=>&mut p))?;
        let stage = Obj(p);
        let statics = factory(
            "Windows.Graphics.Capture.Direct3D11CaptureFramePool",
            0x589b103f_6bbc_5df5_a991_02e28b3b66d5,
        )?;
        ok(call!(statics,6,i32,P=>device.0,i32=>87,i32=>3,Size=>size,*mut P=>&mut p))?;
        let pool = Obj(p);
        ok(call!(pool,10,i32,P=>item.0,*mut P=>&mut p))?;
        let session = Obj(p);
        let cursor = session.query(0x2c39ae40_7d2e_5044_804e_8b6799d4cf9e)?;
        ok(call!(cursor,7,i32,bool=>false))?;
        ok(call!(session, 6, i32))?;
        Ok(Self {
            session,
            pool,
            ctx,
            stage,
            size,
            preset,
            buf: vec![0; width * height],
            last: None,
            _apt: apt,
        })
    }
    pub unsafe fn poll(&mut self, target: Target, Rect(x, y, w, b): Rect, step: usize) -> R<bool> {
        let mut latest = None;
        for _ in 0..if step == 1 { 1 } else { 3 } {
            let mut p = NIL;
            ok(call!(self.pool,7,i32,*mut P=>&mut p))?;
            if p.is_null() {
                break;
            }
            if let Some(old) = latest.replace(Obj(p)) {
                old.close();
            }
        }
        let Some(frame) = latest else {
            return Ok(false);
        };
        let mut p = NIL;
        let mut sz = Size::default();
        ok(call!(frame,8,i32,*mut Size=>&mut sz))?;
        if (sz.0, sz.1) != (self.size.0, self.size.1) {
            return Err(-2);
        }
        ok(call!(frame,6,i32,*mut P=>&mut p))?;
        let surface = Obj(p);
        let access = surface.query(0xa9b3d012_3df2_4ee3_b8d1_8695f457d3c1)?;
        ok(
            call!(access,3,i32,*const Id=>&id(0x6f15aaf2_d208_4e89_9ab4_489535d34f9c),*mut P=>&mut p),
        )?;
        let tex = Obj(p);
        call!(self.ctx,47,(),P=>self.stage.0,P=>tex.0);
        drop(tex);
        drop(access);
        drop(surface);
        frame.close();
        let (ox, oy) = if let Some(h) = target.window() {
            let mut rect = Rect::default();
            let mut point = [0; 2];
            ok(DwmGetWindowAttribute(
                h,
                9,
                std::ptr::from_mut(&mut rect).cast(),
                16,
            ))?;
            if ClientToScreen(h, &mut point) == 0 || w > sz.0 || b > sz.1 {
                return Err(-3);
            }
            let ox = (point[0] - rect.0).clamp(0, sz.0 - w) as usize;
            let oy = (point[1] - rect.1).clamp(0, sz.1 - b) as usize;
            (ox, oy)
        } else {
            if (w, b) != (sz.0, sz.1) {
                return Err(-3);
            }
            (0, 0)
        };
        let mut map = Mapping {
            data: std::ptr::null(),
            pitch: 0,
            depth: 0,
        };
        ok(call!(self.ctx,14,i32,P=>self.stage.0,u32=>0,u32=>1,u32=>0,*mut Mapping=>&mut map))?;
        let (width, height) = self.preset.dims();
        let dw = width - 2 * x as usize;
        let dh = height - 2 * y as usize;
        if map.pitch < sz.0 as u32 * 4 || map.data.is_null() {
            call!(self.ctx,15,(),P=>self.stage.0,u32=>0);
            return Err(-4);
        }
        for row in 0..dh {
            let src = std::slice::from_raw_parts(
                map.data
                    .add((oy + row * b as usize / dh) * map.pitch as usize)
                    .cast::<u32>()
                    .add(ox),
                w as usize,
            );
            let start = (y as usize + row) * width + x as usize;
            let dst = &mut self.buf[start..start + dw];
            if dw == src.len() {
                dst.copy_from_slice(src)
            } else {
                for j in 0..dw {
                    dst[j] = src[j * w as usize / dw];
                }
            }
        }
        call!(self.ctx,15,(),P=>self.stage.0,u32=>0);
        Ok(true)
    }
    pub fn pixels(&self) -> &[u32] {
        &self.buf
    }
}
