//! Windows: a window, an OpenGL 3.3 context and sound, straight from the system libraries.
#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]
use crate::{audio, Ev, Key};
use std::ffi::{c_char, c_void, CString};
use std::ptr::{null, null_mut};
type H = *mut c_void; type LP = isize; type WP = usize;

#[repr(C)] struct WNDCLASSW { style: u32, proc_: unsafe extern "system" fn(H, u32, WP, LP) -> LP, ce: i32, we: i32, inst: H, icon: H, cursor: H, bg: H, menu: *const u16, name: *const u16 }
#[repr(C)] #[derive(Default, Clone, Copy)] struct RECT { l: i32, t: i32, r: i32, b: i32 }
#[repr(C)] struct MSG { h: H, m: u32, w: WP, l: LP, time: u32, x: i32, y: i32, private: u32 }
#[repr(C)] struct MONITORINFO { size: u32, mon: RECT, work: RECT, flags: u32 }
#[repr(C)] struct PFD { size: u16, ver: u16, flags: u32, kind: u8, color: u8, rest: [u8; 13], depth: u8, stencil: u8, aux: u8, layer: u8, res: u8, masks: [u32; 3] }
#[repr(C)] struct WAVEFORMATEX { tag: u16, ch: u16, rate: u32, bps: u32, align: u16, bits: u16, extra: u16 }
#[repr(C)] struct WAVEHDR { data: *mut u8, len: u32, rec: u32, user: usize, flags: u32, loops: u32, next: *mut c_void, res: usize }

#[link(name = "user32")] extern "system" {
    fn RegisterClassW(c: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(ex: u32, cls: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: H, menu: H, inst: H, p: *mut c_void) -> H;
    fn DefWindowProcW(h: H, m: u32, w: WP, l: LP) -> LP;
    fn PeekMessageW(m: *mut MSG, h: H, a: u32, b: u32, rm: u32) -> i32;
    fn TranslateMessage(m: *const MSG) -> i32;
    fn DispatchMessageW(m: *const MSG) -> LP;
    fn GetDC(h: H) -> H;
    fn GetClientRect(h: H, r: *mut RECT) -> i32;
    fn GetWindowRect(h: H, r: *mut RECT) -> i32;
    fn ShowWindow(h: H, c: i32) -> i32;
    fn LoadCursorW(i: H, n: *const u16) -> H;
    fn SetCapture(h: H) -> H;
    fn ReleaseCapture() -> i32;
    fn IsIconic(h: H) -> i32;
    fn GetForegroundWindow() -> H;
    fn SetProcessDPIAware() -> i32;
    fn MonitorFromWindow(h: H, f: u32) -> H;
    fn GetMonitorInfoW(m: H, i: *mut MONITORINFO) -> i32;
    fn SetWindowLongPtrW(h: H, i: i32, v: isize) -> isize;
    fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, hh: i32, f: u32) -> i32;
    fn MessageBoxW(h: H, t: *const u16, c: *const u16, f: u32) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
}
#[link(name = "gdi32")] extern "system" {
    fn ChoosePixelFormat(dc: H, p: *const PFD) -> i32;
    fn SetPixelFormat(dc: H, i: i32, p: *const PFD) -> i32;
    fn SwapBuffers(dc: H) -> i32;
    fn GetDeviceCaps(dc: H, i: i32) -> i32;
}
#[link(name = "opengl32")] extern "system" {
    fn wglCreateContext(dc: H) -> H;
    fn wglDeleteContext(c: H) -> i32;
    fn wglMakeCurrent(dc: H, c: H) -> i32;
    fn wglGetProcAddress(n: *const c_char) -> *const c_void;
}
#[link(name = "kernel32")] extern "system" {
    fn GetModuleHandleW(n: *const u16) -> H;
    fn GetProcAddress(m: H, n: *const c_char) -> *const c_void;
}
#[link(name = "winmm")] extern "system" {
    fn waveOutOpen(h: *mut H, dev: u32, f: *const WAVEFORMATEX, cb: usize, inst: usize, fl: u32) -> u32;
    fn waveOutPrepareHeader(h: H, w: *mut WAVEHDR, n: u32) -> u32;
    fn waveOutWrite(h: H, w: *mut WAVEHDR, n: u32) -> u32;
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn alert(s: &str) { unsafe { MessageBoxW(null_mut(), wide(s).as_ptr(), wide("Every word is a world").as_ptr(), 0x10); } }

// Only the window's own thread touches this queue.
thread_local! { static EVENTS: std::cell::RefCell<Vec<Ev>> = const { std::cell::RefCell::new(Vec::new()) }; }
fn push(e: Ev) { EVENTS.with(|q| q.borrow_mut().push(e)) }

unsafe extern "system" fn wndproc(h: H, m: u32, w: WP, l: LP) -> LP {
    let xy = || ((l & 0xffff) as i16 as f64, ((l >> 16) & 0xffff) as i16 as f64);
    match m {
        0x10 => push(Ev::Quit),                       // WM_CLOSE
        0x14 => return 1,                             // WM_ERASEBKGND
        0x102 => if let Some(c) = char::from_u32(w as u32) { if !c.is_control() { push(Ev::Char(c)) } }, // WM_CHAR
        0x100 | 0x101 => {                            // WM_KEYDOWN, WM_KEYUP
            let k = match w { 0x25 => Key::Left, 0x26 => Key::Up, 0x27 => Key::Right, 0x28 => Key::Down, 0x08 => Key::Back, 0x0D => Key::Enter, 0x1B => Key::Esc, 0x09 => Key::Tab, 0x70 => Key::F1, 0x71 => Key::F2, 0x72 => Key::F3, 0x7A => Key::F11, _ => return DefWindowProcW(h, m, w, l) };
            push(Ev::Key(k, m == 0x100, l & (1 << 30) != 0));
        }
        0x200 => { let (x, y) = xy(); push(Ev::Move(x, y)) }
        0x201 => { SetCapture(h); let (x, y) = xy(); push(Ev::Move(x, y)); push(Ev::Button(true)) }
        0x202 => { ReleaseCapture(); push(Ev::Button(false)) }
        0x20A => push(Ev::Wheel((w >> 16) as u16 as i16 as f64 / 120.0)),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

pub struct Window { h: H, dc: H, gl: H, full: bool, old: RECT }
impl Window {
    pub fn new(title: &str) -> Result<Window, String> { unsafe {
        SetProcessDPIAware();
        let (cls, inst) = (wide("EveryWord"), GetModuleHandleW(null()));
        let wc = WNDCLASSW { style: 0x20, proc_: wndproc, ce: 0, we: 0, inst, icon: null_mut(), cursor: LoadCursorW(null_mut(), 32512 as *const u16), bg: null_mut(), menu: null(), name: cls.as_ptr() };
        if RegisterClassW(&wc) == 0 { return Err("Windows would not register the window.".into()) }
        let (sw, sh) = (GetSystemMetrics(0), GetSystemMetrics(1));
        let (w, hh) = (sw * 4 / 5, sh * 4 / 5);
        let h = CreateWindowExW(0, cls.as_ptr(), wide(title).as_ptr(), 0x00CF0000, (sw - w) / 2, (sh - hh) / 2, w, hh, null_mut(), null_mut(), inst, null_mut());
        if h.is_null() { return Err("Windows would not open a window.".into()) }
        let dc = GetDC(h);
        let pfd = PFD { size: 40, ver: 1, flags: 0x25, kind: 0, color: 32, rest: [0; 13], depth: 0, stencil: 0, aux: 0, layer: 0, res: 0, masks: [0; 3] };
        let i = ChoosePixelFormat(dc, &pfd);
        if i == 0 || SetPixelFormat(dc, i, &pfd) == 0 { return Err("No suitable display format was found.".into()) }
        let first = wglCreateContext(dc);
        if first.is_null() || wglMakeCurrent(dc, first) == 0 { return Err("OpenGL would not start.".into()) }
        let make = wglGetProcAddress(c"wglCreateContextAttribsARB".as_ptr());
        if (make as usize).wrapping_add(1) <= 4 { return Err("Windows has no graphics driver with OpenGL 3.3. Install the driver from NVIDIA, AMD or Intel.".into()) }
        let make: extern "system" fn(H, H, *const i32) -> H = std::mem::transmute(make);
        let gl = make(dc, null_mut(), [0x2091, 3, 0x2092, 3, 0x9126, 1, 0].as_ptr());
        if gl.is_null() { return Err("The graphics driver does not offer OpenGL 3.3. Please update it.".into()) }
        wglMakeCurrent(dc, gl);
        wglDeleteContext(first);
        ShowWindow(h, 5);
        Ok(Window { h, dc, gl, full: false, old: RECT::default() })
    } }
    pub fn proc_address(&self, n: &str) -> *const c_void { unsafe {
        let c = CString::new(n).unwrap();
        let p = wglGetProcAddress(c.as_ptr());
        // some drivers answer 1, 2, 3 or -1 for "not here"; the oldest functions live in opengl32 itself
        if (p as usize).wrapping_add(1) <= 4 { GetProcAddress(GetModuleHandleW(wide("opengl32.dll").as_ptr()), c.as_ptr()) } else { p }
    } }
    pub fn swap_interval(&self, n: i32) { let p = self.proc_address("wglSwapIntervalEXT"); if !p.is_null() { unsafe { let f: extern "system" fn(i32) -> i32 = std::mem::transmute(p); f(n); } } }
    pub fn refresh(&self) -> f64 { let r = unsafe { GetDeviceCaps(self.dc, 116) }; if r < 30 { 60.0 } else { r as f64 } }
    pub fn poll(&mut self) -> Vec<Ev> { unsafe {
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, null_mut(), 0, 0, 1) != 0 { TranslateMessage(&m); DispatchMessageW(&m); }
        EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
    } }
    pub fn size(&self) -> (i32, i32) { let mut r = RECT::default(); unsafe { GetClientRect(self.h, &mut r) }; (r.r.max(1), r.b.max(1)) }
    pub fn hidden(&self) -> bool { unsafe { IsIconic(self.h) != 0 } }
    pub fn focused(&self) -> bool { unsafe { GetForegroundWindow() == self.h } }
    pub fn swap(&self) { unsafe { SwapBuffers(self.dc); } }
    pub fn is_full(&self) -> bool { self.full }
    pub fn toggle_full(&mut self) { unsafe {
        self.full = !self.full;
        let r = if self.full {
            GetWindowRect(self.h, &mut self.old);
            let mut i = MONITORINFO { size: 40, mon: RECT::default(), work: RECT::default(), flags: 0 };
            GetMonitorInfoW(MonitorFromWindow(self.h, 2), &mut i); i.mon
        } else { self.old };
        SetWindowLongPtrW(self.h, -16, if self.full { 0x9000_0000 } else { 0x10CF_0000 });
        SetWindowPos(self.h, null_mut(), r.l, r.t, r.r - r.l, r.b - r.t, 0x20 | 0x4);
    } }
}
impl Drop for Window { fn drop(&mut self) { unsafe { wglMakeCurrent(null_mut(), null_mut()); wglDeleteContext(self.gl); } } }

pub fn play(mut s: audio::Synth) {
    std::thread::spawn(move || unsafe {
        let f = WAVEFORMATEX { tag: 1, ch: 2, rate: audio::RATE as u32, bps: audio::RATE as u32 * 4, align: 4, bits: 16, extra: 0 };
        let mut h = null_mut();
        if waveOutOpen(&mut h, u32::MAX, &f, 0, 0, 0) != 0 { return } // no sound device: stay silent
        const N: usize = 2048;
        let n = std::mem::size_of::<WAVEHDR>() as u32;
        let mut bufs: Vec<Vec<i16>> = (0..4).map(|_| vec![0; N]).collect();
        let mut hdr: Vec<WAVEHDR> = bufs.iter_mut().map(|b| WAVEHDR { data: b.as_mut_ptr() as *mut u8, len: N as u32 * 2, rec: 0, user: 0, flags: 0, loops: 0, next: null_mut(), res: 0 }).collect();
        let hp = hdr.as_mut_ptr(); // the driver flips the "done" flag behind our back, so always go through this pointer
        for i in 0..4 { waveOutPrepareHeader(h, hp.add(i), n); s.fill(&mut bufs[i]); waveOutWrite(h, hp.add(i), n); }
        loop { for i in 0..4 {
            while std::ptr::read_volatile(&raw const (*hp.add(i)).flags) & 1 == 0 { std::thread::sleep(std::time::Duration::from_millis(5)) }
            s.fill(&mut bufs[i]);
            if waveOutWrite(h, hp.add(i), n) != 0 { return }
        } }
    });
}
