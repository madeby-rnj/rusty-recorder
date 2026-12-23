//! Windows Direct2D / DirectWrite renderer. All geometry is converted to
//! physical client pixels before rasterization. No scaled UI framebuffer.
use super::*;
use std::{cell::RefCell, collections::HashMap};
type P = *mut std::ffi::c_void;
const NULL: P = std::ptr::null_mut();
#[repr(C)]
struct Id(u32, u16, u16, [u8; 8]);
#[link(name = "d2d1")]
extern "system" {
    fn D2D1CreateFactory(t: u32, id: *const Id, options: P, out: *mut P) -> i32;
}
#[link(name = "dwrite")]
extern "system" {
    fn DWriteCreateFactory(t: u32, id: *const Id, out: *mut P) -> i32;
}
#[repr(C)]
#[derive(Clone, Copy)]
struct XY(f32, f32);
#[repr(C)]
struct Size(u32, u32);
struct Com(P);
macro_rules! call{($o:expr,$n:expr,$ret:ty $(,$ty:ty=>$v:expr)*)=>{{
 let obj=$o.0;
 let f:unsafe extern "system" fn(P,$($ty),*)->$ret=std::mem::transmute(*(*(obj as *const *const P)).add($n));
 f(obj,$($v),*)
}}}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            call!(self, 2, u32);
        }
    }
}
type Formats = RefCell<HashMap<(i32, bool, bool, bool, &'static str), Com>>;
pub struct Canvas {
    factory: Com,
    rt: Com,
    fonts: Com,
    brush: Com,
    formats: Formats,
    pub sx: f32,
    pub sy: f32,
    pub unit: f32,
}
impl Canvas {
    pub unsafe fn new() -> Option<Self> {
        let mut p = NULL;
        let factory_id = Id(
            0x06152247,
            0x6f50,
            0x465a,
            [0x92, 0x45, 0x11, 0x8b, 0xfd, 0x3b, 0x60, 0x07],
        );
        let write_id = Id(
            0xb859ee5a,
            0xd838,
            0x4b5b,
            [0xa2, 0xe8, 0x1a, 0xdc, 0x7d, 0x93, 0xdb, 0x48],
        );
        if D2D1CreateFactory(0, &factory_id, NULL, &mut p) < 0 {
            return None;
        }
        let factory = Com(p);
        if DWriteCreateFactory(0, &write_id, &mut p) < 0 {
            return None;
        }
        let fonts = Com(p);
        let props = [0u32, 87, 3, 96f32.to_bits(), 96f32.to_bits(), 0, 0];
        if call!(factory,16,i32,*const u32=>props.as_ptr(),*mut P=>&mut p) < 0 {
            return None;
        }
        let rt = Com(p);
        if call!(rt,8,i32,*const f32=>[1f32;4].as_ptr(),P=>NULL,*mut P=>&mut p) < 0 {
            return None;
        }
        Some(Self {
            factory,
            rt,
            fonts,
            brush: Com(p),
            formats: Default::default(),
            sx: 1.,
            sy: 1.,
            unit: 1.,
        })
    }
    pub unsafe fn begin(&mut self, dc: Handle, w: i32, h: i32) -> bool {
        if call!(self.rt,57,i32,Handle=>dc,*const Rect=>&Rect(0,0,w,h)) < 0 {
            return false;
        }
        self.sx = w as f32 / WIDTH as f32;
        self.sy = h as f32 / HEIGHT as f32;
        let u = self.sx.min(self.sy);
        if u != self.unit {
            self.formats.get_mut().clear();
        }
        self.unit = u;
        call!(self.rt, 48, ());
        call!(self.rt,34,(),u32=>2);
        true
    }
    pub unsafe fn begin_strip(&self, dc: Handle, r: Rect) -> bool {
        if call!(self.rt,57,i32,Handle=>dc,*const Rect=>&r) < 0 {
            return false;
        }
        call!(self.rt, 48, ());
        true
    }
    pub unsafe fn shift(&self, x: i32, y: i32) {
        call!(self.rt,30,(),*const f32=>[1.,0.,0.,1.,x as f32*self.sx,y as f32*self.sy].as_ptr());
    }
    pub unsafe fn clip_panel(&self, r: Rect) {
        call!(self.rt,45,(),*const f32=>self.rect(r).as_ptr(),u32=>1);
    }
    pub unsafe fn unclip(&self) {
        call!(self.rt, 46, ());
    }
    pub unsafe fn cover(&self, r: Rect, pixels: &[u32], w: i32, h: i32) {
        let scale =
            ((r.2 - r.0) as f32 * self.sx / w as f32).max((r.3 - r.1) as f32 * self.sy / h as f32);
        let width = (scale * w as f32 / self.sx).ceil() as i32;
        let height = (scale * h as f32 / self.sy).ceil() as i32;
        let x = (r.0 + r.2 - width) / 2;
        let y = (r.1 + r.3 - height) / 2;
        self.clip_panel(r);
        self.bitmap(Rect(x, y, x + width, y + height), pixels, w, h, 0);
        self.unclip();
    }
    pub unsafe fn end(&self) -> bool {
        call!(self.rt,49,i32,P=>NULL,P=>NULL) >= 0
    }
    unsafe fn color(&self, c: u32) -> P {
        let c = locale::color(c);
        let a = [
            ((c >> 16) & 255) as f32 / 255.,
            ((c >> 8) & 255) as f32 / 255.,
            (c & 255) as f32 / 255.,
            1.,
        ];
        call!(self.brush,8,(),*const f32=>a.as_ptr());
        self.brush.0
    }
    fn rect(&self, r: Rect) -> [f32; 4] {
        [
            (r.0 as f32 * self.sx).round(),
            (r.1 as f32 * self.sy).round(),
            (r.2 as f32 * self.sx).round(),
            (r.3 as f32 * self.sy).round(),
        ]
    }
    pub unsafe fn polygon(&self, points: &[(f32, f32)], color: u32) {
        let mut p = NULL;
        if points.len() < 3 || call!(self.factory,10,i32,*mut P=>&mut p) < 0 {
            return;
        }
        let shape = Com(p);
        if call!(shape,17,i32,*mut P=>&mut p) < 0 {
            return;
        }
        let sink = Com(p);
        let xy: Vec<_> = points
            .iter()
            .map(|&(x, y)| XY(x * self.sx, y * self.sy))
            .collect();
        call!(sink,5,(),XY=>xy[0],u32=>0);
        call!(sink,6,(),*const XY=>xy[1..].as_ptr(),u32=>(xy.len()-1)as u32);
        call!(sink,8,(),u32=>1);
        if call!(sink, 9, i32) >= 0 {
            call!(self.rt,23,(),P=>shape.0,P=>self.color(color),P=>NULL);
        }
    }
    pub unsafe fn stroke(&self, points: &[(f32, f32)], weight: f32, c: u32) {
        let b = self.color(c);
        for p in points.windows(2) {
            call!(self.rt,15,(),XY=>XY(p[0].0*self.sx,p[0].1*self.sy),XY=>XY(p[1].0*self.sx,p[1].1*self.sy),P=>b,f32=>weight*self.unit,P=>NULL);
        }
    }
    pub unsafe fn circle(&self, x: f32, y: f32, r: f32, c: u32, weight: f32) {
        let e = [x * self.sx, y * self.sy, r * self.unit, r * self.unit];
        if weight == 0. {
            call!(self.rt,21,(),*const f32=>e.as_ptr(),P=>self.color(c));
        } else {
            call!(self.rt,20,(),*const f32=>e.as_ptr(),P=>self.color(c),f32=>weight*self.unit,P=>NULL);
        }
    }
    pub unsafe fn dim(&self, r: Rect) {
        if r.2 > r.0 && r.3 > r.1 {
            call!(self.brush,8,(),*const f32=>[0.01,0.02,0.035,0.66].as_ptr());
            call!(self.rt,17,(),*const f32=>self.rect(r).as_ptr(),P=>self.brush.0);
        }
    }
    pub unsafe fn box_at(&self, r: Rect, c: u32, k: i32) {
        let [x, y, a, b] = self.rect(r);
        if k == 0 {
            call!(self.rt,17,(),*const f32=>[x,y,a.max(x+1.),b.max(y+1.)].as_ptr(),P=>self.color(c));
            return;
        }
        let radius = (k as f32 * self.unit).min((a - x).min(b - y) * 0.5);
        call!(self.rt,19,(),*const f32=>[x,y,a,b,radius,radius].as_ptr(),P=>self.color(c));
    }
    pub unsafe fn font_sample(&self, r: Rect, name: &str, ink: u32) {
        let mut p = NULL;
        let size = (17. * self.unit).max(11.);
        if call!(self.fonts,15,i32,*const u16=>wide(name).as_ptr(),P=>NULL,u32=>400,u32=>0,u32=>5,f32=>size,*const u16=>wide("en-US").as_ptr(),*mut P=>&mut p)
            < 0
        {
            return;
        }
        let fmt = Com(p);
        call!(fmt,4,i32,u32=>2);
        call!(fmt,5,i32,u32=>1);
        call!(self.rt,27,(),*const u16=>wide("Aa").as_ptr(),u32=>2,P=>fmt.0,*const f32=>self.rect(r).as_ptr(),P=>self.color(ink),u32=>2,u32=>0);
    }
    pub unsafe fn text(&self, r: Rect, t: &str, size: i32, c: u32, center: bool) {
        if t.is_empty() {
            return;
        }
        let icon = t.starts_with('@');
        let mut formats = self.formats.borrow_mut();
        let rtl = locale::rtl(locale::tr(t));
        let face = if icon {
            "Segoe Fluent Icons"
        } else {
            locale::font()
        };
        let key = (size, icon, center, rtl, face);
        if !formats.contains_key(&key) {
            let mut p = NULL;
            let family = wide(face);
            let weight = if icon {
                400
            } else if size >= 15 {
                600
            } else {
                500
            };
            let px = (size as f32 * self.unit).round().max(10.);
            if call!(self.fonts,15,i32,*const u16=>family.as_ptr(),P=>NULL,u32=>weight,u32=>0,u32=>5,f32=>px,*const u16=>wide("en-US").as_ptr(),*mut P=>&mut p)
                < 0
            {
                return;
            }
            let f = Com(p);
            if rtl {
                call!(f,6,i32,u32=>1);
            }
            call!(f,3,i32,u32=>if center{2}else{0});
            call!(f,4,i32,u32=>2);
            call!(f,5,i32,u32=>1);
            formats.insert(key, f);
        }
        let t = locale::tr(t);
        let s = wide(t.trim_start_matches('@'));
        call!(self.rt,27,(),*const u16=>s.as_ptr(),u32=>(s.len()-1)as u32,P=>formats[&key].0,*const f32=>self.rect(r).as_ptr(),P=>self.color(c),u32=>2,u32=>0);
    }
    pub unsafe fn bitmap(&self, r: Rect, src: &[u32], w: i32, h: i32, k: i32) {
        if src.len() != (w * h) as usize {
            return;
        }
        let mut p = NULL;
        let props = [87u32, 3, 96f32.to_bits(), 96f32.to_bits()];
        if call!(self.rt,4,i32,Size=>Size(w as u32,h as u32),*const u32=>src.as_ptr(),u32=>w as u32*4,*const u32=>props.as_ptr(),*mut P=>&mut p)
            < 0
        {
            return;
        }
        let bm = Com(p);
        let [x, y, a, b] = self.rect(r);
        if k == 0 {
            call!(self.rt,26,(),P=>bm.0,*const f32=>[x,y,a,b].as_ptr(),f32=>1.,u32=>1,P=>NULL);
            return;
        }
        let (u, v) = ((a - x) / w as f32, (b - y) / h as f32);
        let scale = u.max(v);
        let tr = if k < 0 {
            [
                1.,
                scale,
                0.,
                0.,
                scale,
                (x + a - w as f32 * scale) * 0.5,
                (y + b - h as f32 * scale) * 0.5,
            ]
        } else {
            [1., u, 0., 0., v, x, y]
        };
        if call!(self.rt,7,i32,P=>bm.0,P=>NULL,*const f32=>tr.as_ptr(),*mut P=>&mut p) < 0 {
            return;
        }
        let brush = Com(p);
        let radius = k.abs() as f32 * self.unit;
        call!(self.rt,19,(),*const f32=>[x,y,a,b,radius,radius].as_ptr(),P=>brush.0);
    }
}
