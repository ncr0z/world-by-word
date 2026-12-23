//! Linux: the same window through X11 and GLX, loaded at run time. Sound is Windows-only for now.
#![allow(non_snake_case)]
use crate::{audio, Ev, Key};
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
type P = *mut c_void;
extern "C" { fn dlopen(n: *const c_char, f: c_int) -> P; fn dlsym(h: P, n: *const c_char) -> *const c_void; }
macro_rules! lib { ($s:ident $file:literal $($n:ident($($t:ty),*) $(-> $r:ty)?;)*) => {
    struct $s { $($n: unsafe extern "C" fn($($t),*) $(-> $r)?,)* }
    impl $s { fn load() -> Result<$s, String> { unsafe {
        let h = dlopen($file.as_ptr(), 2); if h.is_null() { return Err(format!("{:?} is missing.", $file)) }
        Ok($s { $($n: { let p = dlsym(h, CString::new(stringify!($n)).unwrap().as_ptr()); if p.is_null() { return Err(concat!("Missing ", stringify!($n)).into()) } std::mem::transmute_copy(&p) },)* })
    } } }
} }
#[repr(C)] struct Visual { visual: P, id: c_ulong, screen: c_int, depth: c_int, class: c_int, r: c_ulong, g: c_ulong, b: c_ulong, cs: c_int, bits: c_int }
#[repr(C)] struct Attrs { bg_pix: c_ulong, bg: c_ulong, bpix: c_ulong, border: c_ulong, bg_: c_int, wg: c_int, bs: c_int, planes: c_ulong, pixel: c_ulong, save: c_int, mask: c_long, noprop: c_long, over: c_int, cmap: c_ulong, cursor: c_ulong }
lib! { X c"libX11.so.6"
    XOpenDisplay(*const c_char) -> P; XDefaultRootWindow(P) -> c_ulong; XDefaultScreen(P) -> c_int; XCreateColormap(P, c_ulong, P, c_int) -> c_ulong;
    XCreateWindow(P, c_ulong, c_int, c_int, c_uint, c_uint, c_uint, c_int, c_uint, P, c_ulong, *mut Attrs) -> c_ulong; XMapWindow(P, c_ulong) -> c_int; XStoreName(P, c_ulong, *const c_char) -> c_int;
    XPending(P) -> c_int; XNextEvent(P, *mut c_long) -> c_int; XLookupString(*mut c_long, *mut c_char, c_int, *mut c_ulong, P) -> c_int; XInternAtom(P, *const c_char, c_int) -> c_ulong; XSetWMProtocols(P, c_ulong, *mut c_ulong, c_int) -> c_int;
}
lib! { G c"libGL.so.1"
    glXChooseFBConfig(P, c_int, *const c_int, *mut c_int) -> *mut P; glXGetVisualFromFBConfig(P, P) -> *mut Visual; glXMakeCurrent(P, c_ulong, P) -> c_int; glXSwapBuffers(P, c_ulong); glXGetProcAddressARB(*const c_char) -> *const c_void;
}
pub struct Window { x: X, g: G, d: P, w: c_ulong, size: (i32, i32), focus: bool }
pub fn alert(s: &str) { eprintln!("{s}") }
impl Window {
    pub fn new(title: &str) -> Result<Window, String> { unsafe {
        let (x, g) = (X::load()?, G::load()?);
        let d = (x.XOpenDisplay)(std::ptr::null()); if d.is_null() { return Err("No X display.".into()) }
        let mut n = 0;
        let cfg = (g.glXChooseFBConfig)(d, (x.XDefaultScreen)(d), [0x8012, 1, 5, 1, 8, 8, 9, 8, 10, 8, 0].as_ptr(), &mut n);
        if cfg.is_null() || n == 0 { return Err("No OpenGL display format.".into()) }
        let v = &*(g.glXGetVisualFromFBConfig)(d, *cfg); let root = (x.XDefaultRootWindow)(d);
        let mut a: Attrs = std::mem::zeroed(); a.cmap = (x.XCreateColormap)(d, root, v.visual, 0); a.mask = 0x1 | 0x2 | 0x4 | 0x8 | 0x40 | 0x20000 | 0x200000;
        let w = (x.XCreateWindow)(d, root, 0, 0, 1280, 760, 0, v.depth, 1, v.visual, 0x2800, &mut a);
        (x.XStoreName)(d, w, CString::new(title).unwrap().as_ptr());
        let mut del = (x.XInternAtom)(d, c"WM_DELETE_WINDOW".as_ptr(), 0); (x.XSetWMProtocols)(d, w, &mut del, 1); (x.XMapWindow)(d, w);
        let make: extern "C" fn(P, P, P, c_int, *const c_int) -> P = std::mem::transmute((g.glXGetProcAddressARB)(c"glXCreateContextAttribsARB".as_ptr()));
        let c = make(d, *cfg, std::ptr::null_mut(), 1, [0x2091, 3, 0x2092, 3, 0x9126, 1, 0].as_ptr());
        if c.is_null() || (g.glXMakeCurrent)(d, w, c) == 0 { return Err("OpenGL 3.3 would not start.".into()) }
        Ok(Window { x, g, d, w, size: (1280, 760), focus: true })
    } }
    pub fn proc_address(&self, n: &str) -> *const c_void { unsafe { (self.g.glXGetProcAddressARB)(CString::new(n).unwrap().as_ptr()) } }
    pub fn swap_interval(&self, _: i32) {}
    pub fn refresh(&self) -> f64 { 60.0 }
    pub fn poll(&mut self) -> Vec<Ev> { unsafe {
        let mut out = vec![];
        while (self.x.XPending)(self.d) > 0 {
            let mut e = [0 as c_long; 24]; (self.x.XNextEvent)(self.d, e.as_mut_ptr());
            let i = e.as_ptr() as *const c_int; let at = |b: usize| *i.add(b / 4);
            match at(0) {
                2 | 3 => {
                    let (down, mut b, mut k) = (at(0) == 2, [0 as c_char; 8], 0);
                    let n = (self.x.XLookupString)(e.as_mut_ptr(), b.as_mut_ptr(), 8, &mut k, std::ptr::null_mut());
                    let key = match k { 0xff51 => Key::Left, 0xff52 => Key::Up, 0xff53 => Key::Right, 0xff54 => Key::Down, 0xff08 => Key::Back, 0xff0d => Key::Enter, 0xff1b => Key::Esc, 0xff09 => Key::Tab, 0xffbe => Key::F1, 0xffbf => Key::F2, 0xffc0 => Key::F3, 0xffc8 => Key::F11, _ => { if down && n == 1 && b[0] >= 32 { out.push(Ev::Char(b[0] as u8 as char)) } continue } };
                    out.push(Ev::Key(key, down, false));
                }
                4 | 5 => { out.push(Ev::Move(at(64) as f64, at(68) as f64)); match (at(84), at(0) == 4) { (1, d) => out.push(Ev::Button(d)), (4, true) => out.push(Ev::Wheel(1.0)), (5, true) => out.push(Ev::Wheel(-1.0)), _ => {} } }
                6 => out.push(Ev::Move(at(64) as f64, at(68) as f64)),
                9 => self.focus = true, 10 => self.focus = false,
                22 => self.size = (at(56), at(60)),
                33 => out.push(Ev::Quit),
                _ => {}
            }
        }
        out
    } }
    pub fn size(&self) -> (i32, i32) { self.size }
    pub fn hidden(&self) -> bool { false }
    pub fn focused(&self) -> bool { self.focus }
    pub fn swap(&self) { unsafe { (self.g.glXSwapBuffers)(self.d, self.w) } }
    pub fn is_full(&self) -> bool { false }
    pub fn toggle_full(&mut self) {}
}
pub fn play(_: audio::Synth) {}
