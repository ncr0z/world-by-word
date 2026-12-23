//! Every word is a world: type a word, get a planet, fly down to it.
#![cfg_attr(not(any(windows, feature_check_win)), allow(dead_code))]
#![cfg_attr(windows, windows_subsystem = "windows")]
mod audio;
mod gl;
mod themes;
mod ui;
mod world;
#[cfg(any(windows, feature_check_win))]
#[path = "win.rs"]
mod sys;
#[cfg(not(any(windows, feature_check_win)))]
#[path = "x11.rs"]
mod sys;

use gl::*;
use std::f64::consts::PI;
use std::ptr::null;
use std::time::{Duration, Instant};
use std::sync::{atomic::Ordering, Arc, Mutex};
use world::{Kind, Rng, World};

pub enum Ev { Char(char), Key(Key, bool, bool), Move(f64, f64), Button(bool), Wheel(f64), Quit }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Left, Right, Up, Down, Back, Enter, Esc, Tab, F1, F2, F3, F11 }

type V = [f64; 3];
fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn mul(a: V, k: f64) -> V { a.map(|v| v * k) }
fn add(a: V, b: V, k: f64) -> V { [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k] }
fn len(a: V) -> f64 { dot(a, a).sqrt() }
fn norm(a: V) -> V { let l = len(a); mul(a, 1.0 / if l > 0.0 { l } else { 1.0 }) }
fn ease(t: f64) -> f64 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }
fn mix(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }

const HS: i32 = 1024; // height map: 1024 x 1024 on each of six faces
const CS: usize = 128; // the coarse copy the processor keeps, to stay above ground
struct Tier { name: &'static str, cap: f64, px: f64, ms: f64 } // ms = graphics card time allowed per frame
const TIERS: [Tier; 3] = [Tier { name: "saver", cap: 0.7, px: 1.0e6, ms: 2.5 }, Tier { name: "balanced", cap: 1.0, px: 2.6e6, ms: 6.0 }, Tier { name: "high", cap: 1.5, px: 6.5e6, ms: 11.0 }];
const WORDS: &str = "aurora thunder mango saffron winter volcano mississippi monsoon velvet lullaby tokyo dinosaur midnight honey atlantis bubblegum moon jungle sahara kaleidoscope firefly christmas ocean dragon level himalaya nostalgia lavender hurricane banana radar";

struct Flight { t: f64, secs: f64, u0: V, f0: V, u1: V, f1: V, c0: f64, c1: f64, th0: f64, dth: f64, up: bool }
struct Cam { u: V, f: V, h: f64, target: f64, ground: f64, alt: f64, mx: f64, my: f64, pitch: f64, sun: f64, speed: f64, fly: Option<Flight>, idle: f64 }
impl Cam {
    fn near(&self) -> f64 { let x = (self.h.ln() - 0.035f64.ln()) / (1.1f64.ln() - 0.035f64.ln()); let k = 1.0 - x.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
    fn orth(&mut self) { self.u = norm(self.u); self.f = norm(add(self.f, self.u, -dot(self.f, self.u))) }
    fn go(&mut self, d: V, a: f64) { self.u = add(mul(self.u, a.cos()), d, a.sin()); self.orth() }
    fn lon(&self) -> f64 { self.u[2].atan2(self.u[0]) }
    fn hour(&self) -> f64 { (12.0 + (self.lon() - self.sun) * 12.0 / PI).rem_euclid(24.0) }
    fn set_hour(&mut self, h: f64) { self.sun = self.lon() - (h - 12.0) * PI / 12.0; if let Some(f) = &mut self.fly { f.th0 = self.sun; f.dth = 0.0 } }
}
fn sun_dir(t: f64) -> V { let d = 0.24f64; [d.cos() * t.cos(), d.sin(), d.cos() * t.sin()] }

/// Coarse terrain heights, read back from the graphics card after each bake.
struct Heights { face: Vec<Vec<f32>>, wet: f64 }
impl Heights {
    fn at(&self, d: V) -> f64 {
        if self.face.is_empty() { return 0.0 }
        let [x, y, z] = d; let (a, b, c) = (x.abs(), y.abs(), z.abs());
        let (f, u, v, m) = if a >= b && a >= c { if x > 0.0 { (0, -z, -y, a) } else { (1, z, -y, a) } }
            else if b >= c { if y > 0.0 { (2, x, z, b) } else { (3, x, -z, b) } }
            else if z > 0.0 { (4, x, -y, c) } else { (5, -x, -y, c) };
        let n = CS as f64; let p = |q: f64| ((q / m * 0.5 + 0.5) * n - 0.5).clamp(0.0, n - 1.001);
        let (s, t) = (p(u), p(v)); let (i, j) = (s as usize, t as usize); let (e, g) = (s - i as f64, t - j as f64);
        let h = &self.face[f]; let k = j * CS + i; let h = |o: usize| h[k + o] as f64;
        mix(mix(h(0), h(1), e), mix(h(CS), h(CS + 1), e), g)
    }
}

struct App {
    gl: Gl, win: sys::Window, bake: Prog, scene: Prog, post: Prog, ui: ui::Ui,
    noise: u32, a: u32, b: u32, spare: u32, fbo: u32, scene_tex: u32, scene_fbo: u32, sw: i32, sh: i32,
    world: World, want: Option<World>, pa: [f32; 68], pb: [f32; 68], pc: [f32; 68], mix: f64, baking: i32,
    heights: Heights, cam: Cam, rng: Rng, time: f64, flash: f64, exposure: f64,
    tier: usize, scale: f64, gpu_ms: f64, queries: [u32; 4], pending: [bool; 4], qi: usize, fps: f64, renderer: String,
    text: String, fresh: bool, mouse: (f64, f64), drag: bool, slide: bool, hide: bool, last_input: Instant, held: [bool; 4],
    sound: Arc<audio::Shared>, lit: usize, lit_at: Instant,
}

impl App {
    fn new(win: sys::Window, word: &str) -> Result<App, String> {
        let gl = Gl::load(&|n| win.proc_address(n))?;
        let renderer = unsafe { std::ffi::CStr::from_ptr((gl.GetString)(0x1F01) as *const _) }.to_string_lossy().into_owned();
        let bake = Prog::full(&gl, "terrain", include_str!("../assets/bake.glsl"))?;
        let scene = Prog::full(&gl, "planet", include_str!("../assets/scene.glsl"))?;
        let post = Prog::full(&gl, "lens", include_str!("../assets/post.glsl"))?;
        let ui = ui::Ui::new(&gl)?;
        let mut ids = [0u32; 5]; let mut fb = [0u32; 2]; let mut queries = [0u32; 4]; let mut vao = 0;
        unsafe {
            (gl.GenVertexArrays)(1, &mut vao); (gl.BindVertexArray)(vao);
            (gl.Enable)(0x884F); // seamless cube maps
            (gl.PixelStorei)(0x0CF5, 1); (gl.PixelStorei)(0x0D05, 1);
            (gl.GenTextures)(5, ids.as_mut_ptr()); (gl.GenFramebuffers)(2, fb.as_mut_ptr()); (gl.GenQueries)(4, queries.as_mut_ptr());
            // random lattice, packed so that one noise sample needs two fetches
            let n = 64usize; let mut r = Rng::new("dust");
            let q: Vec<u8> = (0..n * n * n).map(|_| (r.next() * 256.0) as u8).collect();
            let at = |x: usize, y: usize, z: usize| q[(x & 63) + (y & 63) * 64 + (z & 63) * 4096];
            let mut d = Vec::with_capacity(n * n * n * 4);
            for z in 0..n { for y in 0..n { for x in 0..n { d.extend([at(x, y, z), at(x + 1, y, z), at(x, y + 1, z), at(x + 1, y + 1, z)]) } } }
            (gl.ActiveTexture)(0x84C0); (gl.BindTexture)(TEX3D, ids[0]);
            (gl.TexImage3D)(TEX3D, 0, RGBA8, 64, 64, 64, 0, RGBA, UBYTE, d.as_ptr() as *const _);
            for p in [MIN, MAG] { (gl.TexParameteri)(TEX3D, p, NEAREST) }
            (gl.ActiveTexture)(0x84C4);
            for t in &ids[1..4] {
                (gl.BindTexture)(CUBE, *t);
                for l in 0..=HS.ilog2() as i32 { for f in 0..6 { (gl.TexImage2D)(FACE0 + f, l, RGBA16F, HS >> l, HS >> l, 0, RGBA, FLOAT, null()) } }
                (gl.TexParameteri)(CUBE, MIN, TRILINEAR); (gl.TexParameteri)(CUBE, MAG, LINEAR);
                for w in [WRAP_S, WRAP_T, WRAP_R] { (gl.TexParameteri)(CUBE, w, CLAMP) }
            }
        }
        let world = World::new(word); let p = world.p;
        let u = norm([0.35, 0.32, 0.9]);
        let mut cam = Cam { u, f: [0.0, 1.0, 0.0], h: 2.1, target: 2.1, ground: 0.0, alt: 2.1, mx: 0.0, my: 0.0, pitch: 0.0, sun: 0.0, speed: 1.0, fly: None, idle: 0.0 };
        cam.orth(); cam.sun = cam.lon() + 0.95;
        let score = audio::Score { letters: vec![], scale: world.theme.scale, root: 0, on: true, near: 0.0, sea: 0.0, air: 1.0, tap: None };
        let seed = format!("{:?}", std::time::SystemTime::now());
        let mut app = App { gl, win, bake, scene, post, ui, noise: ids[0], a: ids[1], b: ids[2], spare: ids[3], fbo: fb[0], scene_tex: ids[4], scene_fbo: fb[1], sw: 0, sh: 0,
            world, want: None, pa: p, pb: p, pc: p, mix: 1.0, baking: 0, heights: Heights { face: vec![], wet: 0.0 }, cam, rng: Rng::new(&seed), time: 0.0, flash: 1.0, exposure: 0.8,
            tier: 1, scale: 0.8, gpu_ms: 0.0, queries, pending: [false; 4], qi: 0, fps: 60.0, renderer, text: word.into(), fresh: true, mouse: (0.0, 0.0), drag: false, slide: false, hide: false,
            last_input: Instant::now(), held: [false; 4], sound: Arc::new(audio::Shared { score: Mutex::new(score), lit: Default::default() }), lit: 0, lit_at: Instant::now() };
        app.tune(None);
        while app.baking >= 0 { app.step_bake() }
        app.mix = 1.0;
        Ok(app)
    }

    // ---- worlds ----
    fn tune(&self, tap: Option<char>) {
        let w = self.want.as_ref().unwrap_or(&self.world); let mut s = self.sound.score.lock().unwrap();
        s.letters = w.letters.clone(); s.scale = w.theme.scale; s.root = (w.word.chars().count() * 5) as i32 + w.word.chars().next().unwrap() as i32; s.tap = tap;
    }
    fn set_word(&mut self, w: &str, tap: Option<char>) {
        self.text = w.into(); let n = World::new(w);
        if n.word != self.want.as_ref().unwrap_or(&self.world).word { self.want = Some(n) }
        self.tune(tap);
    }
    fn cubes(&self, p: &Prog, a: u32, b: u32) { unsafe {
        let g = &self.gl; (g.UseProgram)(p.id);
        for (i, (kind, t, n)) in [(TEX3D, self.noise, "N"), (CUBE, a, "HA"), (CUBE, b, "HB")].into_iter().enumerate() { (g.ActiveTexture)(0x84C0 + i as u32); (g.BindTexture)(kind, t); p.i(g, n, i as i32) }
        (g.ActiveTexture)(0x84C4);
    } }
    fn face(&self, target: u32, i: i32, mode: i32, m: f64) { unsafe {
        let (g, p) = (&self.gl, &self.bake); self.cubes(p, self.a, if mode == 0 { self.a } else { self.b });
        (g.BindFramebuffer)(FBO, self.fbo); (g.FramebufferTexture2D)(FBO, COLOR0, FACE0 + i as u32, target, 0); (g.Viewport)(0, 0, HS, HS);
        p.i(g, "face", i); p.f(g, "size", HS as f64); p.i(g, "mode", mode); p.f(g, "mx", m); p.v4s(g, "B", &self.world.b); (g.DrawArrays)(TRIANGLES, 0, 3);
    } }
    fn mips(&self, t: u32) { unsafe { (self.gl.ActiveTexture)(0x84C4); (self.gl.BindTexture)(CUBE, t); (self.gl.GenerateMipmap)(CUBE) } }
    /// Freeze whatever is on screen into A, then grow the new world in B.
    fn start_bake(&mut self, w: World) {
        if self.mix >= 1.0 { std::mem::swap(&mut self.a, &mut self.b) }
        else if self.mix > 0.0 { for i in 0..6 { self.face(self.spare, i, 1, ease(self.mix)) } self.mips(self.spare); std::mem::swap(&mut self.a, &mut self.spare) }
        self.pa = self.pc; self.pb = w.p; self.world = w; self.mix = 0.0; self.baking = 0;
    }
    fn step_bake(&mut self) {
        self.face(self.b, self.baking, 0, 0.0); self.baking += 1;
        if self.baking < 6 { return }
        self.baking = -1; self.mips(self.b); self.flash = 1.0;
        let level = (HS as usize / CS).ilog2() as i32; let (mut sea, mut all) = (0.0, 0.0); let g = &self.gl;
        self.heights.face = (0..6u32).map(|i| {
            let mut px = vec![0f32; CS * CS * 4];
            unsafe { (g.BindFramebuffer)(FBO, self.fbo); (g.FramebufferTexture2D)(FBO, COLOR0, FACE0 + i, self.b, level); (g.ReadPixels)(0, 0, CS as i32, CS as i32, RGBA, FLOAT, px.as_mut_ptr() as *mut _) }
            (0..CS * CS).map(|k| { let c = |q: usize| (q as f64 + 0.5) / CS as f64 * 2.0 - 1.0; let (u, v) = (c(k % CS), c(k / CS)); let w = (1.0 + u * u + v * v).powf(-1.5); all += w; let h = px[k * 4]; if h < 0.0 { sea += w } h }).collect()
        }).collect();
        self.heights.wet = sea / all;
    }

    // ---- flying ----
    /// Look for a shore with peaks ahead and a low sun off to one side.
    fn site(&mut self) -> Option<(V, V, f64)> {
        let (amp, t) = (self.world.p[3] as f64, self.world.theme); let (dry, ice, glow) = (t.dry, t.ice > 0.0, t.glow > 1.0);
        let (mut best, mut out) = (-1e9, None);
        for _ in 0..900 {
            let j = [self.rng.next() - 0.5, self.rng.next() - 0.5, self.rng.next() - 0.5];
            let d = norm(add(self.cam.u, j, 2.2)); let h = self.heights.at(d);
            if (d[1].abs() > 0.6 && !ice) || !(-0.1..=0.2).contains(&h) { continue }
            let th = d[2].atan2(d[0]) - 5.5 * PI / 12.0; let s = sun_dir(th); let st = norm(add(s, d, -dot(s, d))); let el = dot(s, d).asin(); let q = cross(d, st);
            let shade = self.heights.at(norm(add(d, st, 0.07))) * amp / 0.07;
            for a in [-0.75f64, -0.45, 0.45, 0.75] {
                let g = add(mul(st, a.cos()), q, a.sin()); let (mut peak, mut water, mut block) = (0.0f64, 0.0f64, 0.0);
                for k in 1..9 { let e = k as f64 * 0.022; let y = self.heights.at(norm(add(d, g, e))); if k > 2 { peak = peak.max((y * amp / e).min(0.42)) } if k < 5 && y < 0.0 { water += 1.0 } if k < 4 && y > 0.3 { block += 1.0 } }
                let score = peak * 5.0 + if dry { 0.0 } else { water.min(3.0) * if glow { 0.7 } else { 0.2 } } - block * 0.8 - (shade - el * 0.8).max(0.0) * 6.0 - (el - 0.12).abs() * 2.0 + self.rng.next() * 0.1;
                if score > best { best = score; out = Some((d, g, th)) }
            }
        }
        out
    }
    fn is_low(&self) -> bool { match &self.cam.fly { Some(f) => !f.up, None => self.cam.h < 0.35 } }
    fn go(&mut self) {
        let low = self.is_low(); self.fresh = true;
        if low {
            let c = &mut self.cam; let u1 = norm([c.u[0] + c.f[0] * 0.5, c.u[1].clamp(-0.45, 0.45) + 0.12, c.u[2] + c.f[2] * 0.5]);
            c.fly = Some(Flight { t: 0.0, secs: 6.0, u0: c.u, f0: c.f, u1, f1: [0.0, 1.0, 0.0], c0: c.h.ln(), c1: 2.1f64.ln(), th0: c.sun, dth: 0.0, up: true }); c.pitch = 0.0;
        } else if let Some((d, g, th)) = self.site() {
            let c = &mut self.cam; let mut dt = th - c.sun; dt -= (dt / (2.0 * PI)).round() * 2.0 * PI;
            c.fly = Some(Flight { t: 0.0, secs: 9.0, u0: c.u, f0: c.f, u1: d, f1: g, c0: c.h.ln(), c1: 0.007f64.ln(), th0: c.sun, dth: dt, up: false }); c.pitch = 0.0;
        }
    }
    fn camera(&mut self, dt: f64) {
        let busy = self.drag || self.slide; let c = &mut self.cam; let s = c.near(); let r = cross(c.f, c.u);
        if let Some(mut f) = c.fly.take() {
            f.t += dt / f.secs; let t = f.t.min(1.0); let e = t * t * (3.0 - 2.0 * t);
            let k = if f.up { ease(t) } else { 1.0 - (1.0 - t).powf(2.2) };
            let mut a = add(mul(f.u0, 1.0 - k), f.u1, k); if len(a) < 0.05 { a = add(a, f.f0, 0.2) }
            c.u = norm(a); c.f = add(mul(f.f0, 1.0 - e), f.f1, e);
            if len(add(c.f, c.u, -dot(c.f, c.u))) < 0.05 { c.f = add(c.f, r, 0.3) }
            c.orth(); c.h = (f.c0 + (f.c1 - f.c0) * if f.up { ease(t) } else { e }).exp(); c.target = c.h; c.sun = f.th0 + f.dth * e;
            if t < 1.0 { c.fly = Some(f) }
        } else {
            c.h *= ((c.target.ln() - c.h.ln()) * (1.0 - (-dt * 5.0).exp())).exp();
            let [l, rt, up, dn] = self.held;
            if l { c.mx -= dt * 1.6 } if rt { c.mx += dt * 1.6 }
            if up { if s > 0.5 { c.speed = (c.speed + dt * 2.5).min(6.0) } else { c.my += dt * 1.6 } }
            if dn { if s > 0.5 { c.speed = (c.speed - dt * 2.5).max(0.0) } else { c.my -= dt * 1.6 } }
            let reach = (c.h * 0.7 + 0.05).min(1.4) * (1.0 - s) * dt; let (mx, my) = (c.mx, c.my);
            c.go(r, mx * reach); let f = c.f; c.go(f, my * reach);
            let y = mx * dt * s * 0.75; c.f = add(mul(c.f, y.cos()), cross(c.f, c.u), y.sin()); c.orth();
            c.pitch = (c.pitch + my * dt * s * 0.6).clamp(-0.7, 0.75); let k = (-dt * 3.2).exp(); c.mx *= k; c.my *= k;
            if !busy { c.idle += dt; if s < 0.3 { let r = cross(c.f, c.u); let a = dt * 0.02 * (c.idle / 2.0).min(1.0); c.go(r, a) } }
        }
        if s > 0.02 { let (f, a) = (c.f, dt * s * c.speed * 0.0052 * (c.h / 0.0085).clamp(0.5, 6.0)); c.go(f, a) }
        let amp = self.pc[3] as f64; let mut g = 0.0f64;
        for e in [0.0, 0.006, 0.014, 0.026] { g = g.max(self.heights.at(norm(add(c.u, c.f, e))) * amp * (1.0 - e * 9.0)) }
        c.ground += (g - c.ground) * (1.0 - (-dt * if g > c.ground { 2.6 } else { 0.9 }).exp());
        c.alt = (c.h + c.ground).max((self.heights.at(c.u) * amp).max(0.0) + 0.0032);
        if !busy && c.fly.is_none() { c.sun -= dt * 0.0035 }
    }

    // ---- input ----
    fn input(&mut self, evs: Vec<Ev>) -> bool {
        for e in evs {
            self.last_input = Instant::now();
            match e {
                Ev::Quit => return false,
                Ev::Char(c) => {
                    let c = c.to_ascii_lowercase(); if !(c.is_ascii_graphic() || c == ' ') { continue }
                    let mut t = if self.fresh { String::new() } else { self.text.clone() }; self.fresh = false;
                    if t.len() < 24 && !(c == ' ' && t.is_empty()) { t.push(c) }
                    self.set_word(&t, Some(c).filter(|c| Kind::of(*c).is_some()));
                }
                Ev::Key(k, down, repeat) => {
                    if let Some(i) = [Key::Left, Key::Right, Key::Up, Key::Down].iter().position(|x| *x == k) { self.held[i] = down; self.cam.idle = 0.0; continue }
                    if !down || (repeat && k != Key::Back) { continue }
                    match k {
                        Key::Back => { let mut t = self.text.clone(); t.pop(); self.fresh = false; self.set_word(&t, None) }
                        Key::Enter => self.go(), Key::Tab => self.click(2), Key::F1 => self.hide = !self.hide, Key::F2 => self.click(1), Key::F3 => self.click(0), Key::F11 => self.win.toggle_full(),
                        Key::Esc => if self.win.is_full() { self.win.toggle_full() } else { return false },
                        _ => {}
                    }
                }
                Ev::Move(x, y) => {
                    let (dx, dy) = (x - self.mouse.0, y - self.mouse.1); self.mouse = (x, y);
                    if self.slide { let h = self.ui.slider_value(x) * 24.0; self.cam.set_hour(h) }
                    if self.drag { let (w, h) = self.win.size(); let k = 9.0 / (h as f64).min(w as f64 * 1.2); self.cam.mx -= dx * k; self.cam.my += dy * k }
                }
                Ev::Button(true) => {
                    let (x, y) = self.mouse;
                    if !self.hide { if let Some(i) = self.ui.hit(x, y) { if i == ui::SLIDER { self.slide = true; let h = self.ui.slider_value(x) * 24.0; self.cam.set_hour(h) } else { self.click(i) } continue } }
                    self.drag = true; self.cam.idle = 0.0; self.cam.fly = None; self.cam.target = self.cam.h;
                }
                Ev::Button(false) => { self.drag = false; self.slide = false }
                Ev::Wheel(d) => { let c = &mut self.cam; c.fly = None; c.idle = 0.0; c.target = (c.target * (-d * 0.2).exp()).clamp(0.0035, 3.4) }
            }
        }
        true
    }
    fn click(&mut self, i: usize) {
        match i {
            0 => { let mut s = self.sound.score.lock().unwrap(); s.on = !s.on }
            1 => { self.tier = (self.tier + 1) % 3; self.scale = TIERS[self.tier].cap * 0.8 }
            2 => { let w: Vec<&str> = WORDS.split(' ').collect(); let mut n = self.text.clone(); while n == self.text { n = w[(self.rng.next() * w.len() as f64) as usize].into() } self.fresh = true; self.set_word(&n, None) }
            _ => self.go(),
        }
    }

    // ---- drawing ----
    fn tick(&mut self, dt: f64) {
        self.time += dt;
        if self.baking < 0 { if let Some(w) = self.want.take() { self.start_bake(w) } }
        if self.baking >= 0 { self.step_bake() } else if self.mix < 1.0 { self.mix = (self.mix + dt / 1.5).min(1.0) }
        self.flash *= (-dt * 2.5).exp(); self.camera(dt);
        let lit = self.sound.lit.load(Ordering::Relaxed); if lit != self.lit { self.lit = lit; self.lit_at = Instant::now() }
        let mut s = self.sound.score.lock().unwrap(); s.near = self.cam.near() as f32; s.air = if self.world.theme.dry { 0.15 } else { 1.0 };
        s.sea = if self.world.theme.dry { 0.0 } else { ((0.12 - self.heights.at(self.cam.u)) / 0.12).clamp(0.0, 1.0) as f32 };
    }
    /// Read how long the card took, and pick a resolution that keeps it well under budget.
    fn measure(&mut self) { unsafe {
        let g = &self.gl;
        for i in 0..4 { if self.pending[i] { let mut ok = 0; (g.GetQueryObjectiv)(self.queries[i], 0x8867, &mut ok); if ok != 0 {
            let mut ns = 0; (g.GetQueryObjectui64v)(self.queries[i], 0x8866, &mut ns); self.pending[i] = false; let ms = ns as f64 / 1e6; self.gpu_ms = if self.gpu_ms == 0.0 { ms } else { mix(self.gpu_ms, ms, 0.12) }
        } } }
        if self.gpu_ms > 0.0 && self.baking < 0 {
            let t = &TIERS[self.tier]; let want = (self.scale * (t.ms / self.gpu_ms).sqrt()).clamp(0.3, t.cap);
            if want < self.scale * 0.93 || want > self.scale * 1.12 { let n = want.clamp(self.scale * 0.7, self.scale * 1.15); self.gpu_ms *= (n / self.scale).powi(2); self.scale = n }
        }
    } }
    fn draw(&mut self) { unsafe {
        let (w, h) = self.win.size(); let (wf, hf) = (w as f64, h as f64);
        let k = self.scale.min((TIERS[self.tier].px / (wf * hf)).sqrt()); let (sw, sh) = (((wf * k).round() as i32).max(64), ((hf * k).round() as i32).max(64));
        let g = &self.gl;
        if (sw, sh) != (self.sw, self.sh) {
            (self.sw, self.sh) = (sw, sh); (g.ActiveTexture)(0x84C4); (g.BindTexture)(TEX2D, self.scene_tex);
            let top = sw.max(sh).ilog2() as i32;
            for l in 0..=top { (g.TexImage2D)(TEX2D, l, RGBA16F, (sw >> l).max(1), (sh >> l).max(1), 0, RGBA, FLOAT, null()) }
            (g.TexParameteri)(TEX2D, 0x813D, top); (g.TexParameteri)(TEX2D, MIN, TRILINEAR); (g.TexParameteri)(TEX2D, MAG, LINEAR); for q in [WRAP_S, WRAP_T] { (g.TexParameteri)(TEX2D, q, CLAMP) }
            (g.BindFramebuffer)(FBO, self.scene_fbo); (g.FramebufferTexture2D)(FBO, COLOR0, TEX2D, self.scene_tex, 0);
        }
        let e = ease(self.mix); for i in 0..68 { self.pc[i] = self.pa[i] + (self.pb[i] - self.pa[i]) * e as f32 }
        let timed = !self.pending[self.qi]; if timed { (g.BeginQuery)(TIME, self.queries[self.qi]) }
        let c = &self.cam; let p = &self.scene; self.cubes(p, self.a, self.b); (g.BindFramebuffer)(FBO, self.scene_fbo); (g.Viewport)(0, 0, sw, sh);
        let s = c.near(); let tilt = -PI / 2.0 + (PI / 2.0 - 0.07) * s + c.pitch * s;
        let fw = add(mul(c.f, tilt.cos()), c.u, tilt.sin()); let up = add(mul(c.f, -tilt.sin()), c.u, tilt.cos()); let ri = cross(fw, up);
        let sun = sun_dir(c.sun); let fov = 0.46 + 0.2 * s; let (swf, shf) = (sw as f64, sh as f64); let mn = shf.min(swf * (1.05 + 0.2 * s)); let (sx, sy) = (0.3 * (1.0 - s), 0.12 * (1.0 - s));
        p.v2(g, "res", swf, shf); p.v2(g, "shift", sx, sy); p.f(g, "mn", mn); p.f(g, "mx", if self.baking >= 0 { 0.0 } else { e }); p.f(g, "time", self.time); p.f(g, "alt", c.alt); p.f(g, "fov", fov); p.f(g, "pix", 2.0 * fov / mn); p.f(g, "texel", 1.571 / HS as f64);
        p.i(g, "hq", self.tier as i32); p.v3(g, "ro", mul(c.u, 1.0 + c.alt)); p.v3(g, "S", sun);
        let m: Vec<f32> = ri.iter().chain(&up).chain(&fw).map(|v| *v as f32).collect(); (g.UniformMatrix3fv)(p.at(g, "cam"), 1, 0, m.as_ptr());
        p.v4s(g, "P", &self.pc);
        let (mut mp, mut mc) = (vec![], vec![]);
        for q in &self.world.moons { let a = q.a + self.time * q.s; mp.extend([a.cos() * q.d, (a + 1.0).sin() * q.i * q.d, a.sin() * q.d, q.r * (e * 1.2).min(1.0)].map(|v| v as f32)); mc.extend(q.c.map(|v| v as f32)); mc.push(0.0) }
        p.v4s(g, "M", &mp); p.v4s(g, "Mc", &mc); (g.DrawArrays)(TRIANGLES, 0, 3);
        (g.ActiveTexture)(0x84C4); (g.BindTexture)(TEX2D, self.scene_tex); (g.GenerateMipmap)(TEX2D);

        let p = &self.post; (g.UseProgram)(p.id); (g.BindFramebuffer)(FBO, 0); (g.Viewport)(0, 0, w, h); p.i(g, "C", 4); p.v2(g, "res", wf, hf);
        let z = dot(sun, fw); let px = (dot(sun, ri) / z / fov + sx) * mn / swf * 0.5 + 0.5; let py = (dot(sun, up) / z / fov + sy) * mn / shf * 0.5 + 0.5;
        let vis = if z > 0.1 { (1.0 - (px - 0.5).abs().max((py - 0.5).abs()) * 1.1).max(0.0) } else { 0.0 };
        let el = dot(sun, c.u); let night = ((0.1 - el) / 0.32).clamp(0.0, 1.0);
        let want = (0.78 * (1.0 - s) + s * (0.74 + night * 2.4 + if self.pc[28] < 0.01 { 0.0 } else { (0.25 - (el - 0.08).abs()).max(0.0) * 0.7 })) * (1.0 - 0.3 * self.pc[19] as f64);
        self.exposure += (want - self.exposure) * 0.06;
        p.v2(g, "sunp", px, py); p.f(g, "sv", vis); p.f(g, "ex", self.exposure); p.f(g, "time", self.time % 600.0); p.f(g, "flash", self.flash); (g.DrawArrays)(TRIANGLES, 0, 3);
        if timed { (g.EndQuery)(TIME); self.pending[self.qi] = true; self.qi = (self.qi + 1) % 4 }
    } if !self.hide { self.overlay() } }

    fn overlay(&mut self) {
        let (w, h) = self.win.size(); let low = self.is_low(); let on = self.sound.score.lock().unwrap().on;
        let shown = self.want.as_ref().unwrap_or(&self.world);
        let lit = if on && self.lit > 0 { Some((self.lit & 255, (1.0 - self.lit_at.elapsed().as_secs_f64() / 0.9).max(0.0))) } else { None };
        let hour = self.cam.hour(); let km = self.cam.alt * 300.0;
        let top = format!("{} km up, {:02}:{:02} local time", if km < 20.0 { format!("{km:.1}") } else { format!("{km:.0}") }, hour as i32, (hour * 60.0) as i32 % 60);
        let story = if self.baking < 0 && self.want.is_none() { self.world.story(self.heights.wet) } else { String::new() };
        let tip = if low { "Drag to steer, scroll for height, up and down arrows for speed. F1 hides this, F11 goes full screen." } else { "Drag to turn, scroll to move closer. Enter flies down, Tab picks a word, F11 goes full screen." };
        let stats = format!("{}, {:.0} frames a second, {:.1} ms each", self.renderer.split('/').next().unwrap(), self.fps, self.gpu_ms);
        let labels = [if on { "Sound on" } else { "Sound off" }.to_string(), format!("Detail: {}", TIERS[self.tier].name), "Surprise me".into(), if low { "Back to orbit" } else { "Fly down" }.into()];
        self.ui.draw(&self.gl, ui::View { w: w as f64, h: h as f64, word: &self.text, caret: (self.time * 1.1).fract() < 0.55, letters: &shown.word, story: &story, top: &top, tip, stats: &stats, labels: &labels, hour, low, lit, mouse: self.mouse });
    }

    fn run(&mut self) {
        let hz = self.win.refresh(); let every = (hz / 75.0).ceil().max(1.0); // 144 Hz screens get an even 72 frames, not 144
        self.win.swap_interval(every as i32);
        let step = every / hz; let mut last = Instant::now(); let mut due = last;
        loop {
            // sleep, never spin: the processor has almost nothing to do between frames
            let idle = !self.win.focused() || (self.cam.fly.is_none() && self.last_input.elapsed().as_secs() > 60);
            let gap = if self.win.hidden() { 0.2 } else if idle { (step * 2.0).max(1.0 / 30.0) } else { step };
            due += Duration::from_secs_f64(gap); let now = Instant::now();
            if due > now { let left = (due - now).as_secs_f64() - 0.0015; if left > 0.0 { std::thread::sleep(Duration::from_secs_f64(left)) } } else { due = now }
            let evs = self.win.poll(); if !self.input(evs) { return }
            if self.win.hidden() { last = Instant::now(); continue }
            let dt = last.elapsed().as_secs_f64(); last = Instant::now(); self.fps = mix(self.fps, 1.0 / dt.max(1e-4), 0.05);
            self.tick(dt.min(0.1)); self.draw(); self.win.swap(); self.measure();
        }
    }

    /// `--shot word orbit|land hour file.ppm`: draw one picture and leave. Handy for testing.
    fn shot(&mut self, a: &[String]) {
        for _ in 0..3 { let e = self.win.poll(); self.input(e); }
        if a[1] == "land" { if let Some((d, g, _)) = self.site() { self.cam.u = d; self.cam.f = g; self.cam.h = 0.007; self.cam.target = 0.007; for _ in 0..60 { self.camera(0.05) } } }
        self.cam.set_hour(a[2].parse().unwrap()); self.scale = 1.0; self.flash = 0.0; for _ in 0..2 { self.exposure = 0.78; self.draw() }
        let (w, h) = self.win.size(); let mut px = vec![0u8; (w * h * 4) as usize];
        unsafe { (self.gl.ReadPixels)(0, 0, w, h, RGBA, UBYTE, px.as_mut_ptr() as *mut _); eprintln!("gl error {}", (self.gl.GetError)()) }
        let mut out = format!("P6 {w} {h} 255\n").into_bytes();
        for r in px.chunks((w * 4) as usize).rev() { for p in r.chunks(4) { out.extend(&p[..3]) } }
        std::fs::write(&a[3], out).unwrap();
    }
}

fn main() {
    std::panic::set_hook(Box::new(|e| sys::alert(&format!("Something went wrong.\n\n{e}"))));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let shot = args.first().is_some_and(|a| a == "--shot") && args.len() == 5;
    let word = if shot { args[1].clone() } else { args.first().cloned().unwrap_or("wonder".into()) };
    match sys::Window::new("Every word is a world").and_then(|w| App::new(w, &word)) {
        Err(e) => sys::alert(&e),
        Ok(mut app) if shot => app.shot(&args[1..]),
        Ok(mut app) => { sys::play(audio::Synth::new(app.sound.clone())); app.run() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Renders ten seconds of music and checks that it is audible, unclipped and cheap.
    #[test]
    fn music() {
        let w = World::new("wonder");
        let s = audio::Score { letters: w.letters, scale: w.theme.scale, root: 149, on: true, near: 0.0, sea: 0.0, air: 1.0, tap: None };
        let sh = Arc::new(audio::Shared { score: Mutex::new(s), lit: Default::default() });
        let mut y = audio::Synth::new(sh); let mut all = vec![0i16; audio::RATE * 20 * 2]; let t = Instant::now();
        for b in all.chunks_mut(2048) { y.fill(b) }
        let secs = t.elapsed().as_secs_f64(); let peak = all.iter().map(|v| v.unsigned_abs()).max().unwrap();
        let rms = (all.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / all.len() as f64).sqrt();
        println!("peak {peak} rms {rms:.0} processor {:.2}% of one core", secs / 20.0 * 100.0);
        assert!(rms > 300.0 && peak < 31000);
        if let Ok(p) = std::env::var("WORLD_PCM") { std::fs::write(p, all.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap() }
    }
}
