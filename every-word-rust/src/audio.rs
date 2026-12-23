//! The word is the melody: a tiny synthesiser (bells, pads, wind, surf and a reverb) on its own thread.
use crate::world::Kind;
use std::sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex};

pub const RATE: usize = 44100;
#[derive(Clone)]
pub struct Score { pub letters: Vec<char>, pub scale: &'static [i32], pub root: i32, pub on: bool, pub near: f32, pub sea: f32, pub air: f32, pub tap: Option<char> }
pub struct Shared { pub score: Mutex<Score>, pub lit: AtomicUsize } // lit = (note count << 8) | letter index

struct Bell { ph: f32, mph: f32, f: f32, age: f32, v: f32, pan: f32 }
struct Pad { f: [f32; 5], ph: [[f32; 2]; 5], lp: [f32; 2], age: f32 }
struct Comb { b: Vec<f32>, i: usize, z: f32 }

pub struct Synth {
    sh: Arc<Shared>, bells: Vec<Bell>, pads: Vec<Pad>, combs: [Vec<Comb>; 2], seed: u32,
    next: f32, bar: f32, chord: usize, i: usize, count: usize, t: f32, gain: f32, wind: [f32; 2], surf: f32, near: f32, sea: f32,
}
fn degree(c: char) -> i32 { (c as i32 * 7) % 11 }

impl Synth {
    pub fn new(sh: Arc<Shared>) -> Synth {
        let combs = [0usize, 37].map(|o| [1557, 1617, 1491, 1422, 1277, 1356, 1188, 1116].iter().map(|n| Comb { b: vec![0.0; (n + o) * 2], i: 0, z: 0.0 }).collect());
        Synth { sh, bells: vec![], pads: vec![], combs, seed: 1, next: 0.6, bar: 0.0, chord: 0, i: 0, count: 0, t: 0.0, gain: 0.0, wind: [0.0; 2], surf: 0.0, near: 0.0, sea: 0.0 }
    }
    fn rnd(&mut self) -> f32 { self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223); (self.seed >> 8) as f32 / 8388608.0 - 1.0 }
    fn hz(s: &Score, k: i32, oct: i32) -> f32 {
        let n = s.scale.len() as i32;
        110.0 * 2f32.powf(((s.root % 12) - 5 + s.scale[k.rem_euclid(n) as usize]) as f32 / 12.0 + (k.div_euclid(n) + oct) as f32)
    }
    /// Fill an interleaved stereo block.
    pub fn fill(&mut self, out: &mut [i16]) {
        let s = { let mut g = self.sh.score.lock().unwrap(); let c = g.clone(); g.tap = None; c };
        let dt = 1.0 / RATE as f32;
        if !s.on && self.gain < 0.001 { out.fill(0); return } // silent means no work at all
        if let Some(c) = s.tap { let pan = self.rnd() * 0.5; self.bells.push(Bell { ph: 0.0, mph: 0.0, f: Self::hz(&s, degree(c), 2), age: 0.0, v: 0.09, pan }) }
        for fr in out.chunks_exact_mut(2) {
            self.t += dt; self.next -= dt; self.bar -= dt;
            if self.bar <= 0.0 {
                let r = [0, 3, 1, 4][self.chord % 4]; self.chord += 1; self.bar = 8.0;
                self.pads.push(Pad { f: [(r, -1), (r, 0), (r + 2, 0), (r + 4, 0), (r + 6, 0)].map(|(k, o)| Self::hz(&s, k, o)), ph: [[0.0, 0.3]; 5], lp: [0.0; 2], age: 0.0 });
            }
            if self.next <= 0.0 {
                if s.letters.is_empty() { self.next = 1.0 } else {
                    let i = self.i % s.letters.len(); let c = s.letters[i]; let k = degree(c); let vowel = Kind::of(c) == Some(Kind::Water);
                    let pan = self.rnd() * 0.6;
                    self.bells.push(Bell { ph: 0.0, mph: 0.0, f: Self::hz(&s, k, 1), age: 0.0, v: 0.12, pan });
                    if vowel { self.bells.push(Bell { ph: 0.0, mph: 0.0, f: Self::hz(&s, k + 2, 1), age: 0.0, v: 0.045, pan: -pan }) }
                    self.count += 1; self.sh.lit.store(self.count << 8 | i, Ordering::Relaxed);
                    self.next += if vowel { 0.75 } else { 0.375 } + if i + 1 == s.letters.len() { 2.25 } else { 0.0 };
                    self.i = i + 1;
                }
            }
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for b in &mut self.bells {
                b.age += dt; b.ph = (b.ph + b.f * dt).fract(); b.mph = (b.mph + b.f * 2.001 * dt).fract();
                let v = (b.ph * 6.2832 + (b.mph * 6.2832).sin() * 1.4 * (-b.age * 3.5).exp()).sin() * b.v * (b.age * 125.0).min(1.0) * (-b.age * 2.2).exp();
                l += v * (1.0 - b.pan); r += v * (1.0 + b.pan);
            }
            for p in &mut self.pads {
                p.age += dt;
                let e = (p.age / 3.2).min(1.0) * ((10.5 - p.age) / 7.0).clamp(0.0, 1.0);
                let mut v = 0.0;
                for (i, f) in p.f.iter().enumerate() { for d in 0..2 {
                    let q = &mut p.ph[i][d]; *q = (*q + f * [0.9971, 1.0034][d] * dt).fract();
                    v += if i == 0 { (4.0 * (*q - 0.5).abs() - 1.0) * 0.07 } else { (*q - 0.5) * 0.075 };
                } }
                let c = 1.0 - (-6.2832 * (260.0 + 560.0 * e) * dt).exp();
                p.lp[0] += (v - p.lp[0]) * c; p.lp[1] += (p.lp[0] - p.lp[1]) * c;
                l += p.lp[1] * e; r += p.lp[1] * e;
            }
            self.near += (s.near * s.air - self.near) * dt; self.sea += (s.near * s.sea - self.sea) * dt;
            let n = self.rnd();
            let wf = (6.2832 * (380.0 + 170.0 * (self.t * 0.31).sin()) * dt).min(0.5);
            self.wind[0] += wf * self.wind[1]; let hp = n - self.wind[0] - 0.9 * self.wind[1]; self.wind[1] += wf * hp;
            let w = self.wind[1] * 0.10 * self.near * (1.0 + 0.4 * (self.t * 0.7).sin() + 0.3 * (self.t * 0.23).sin());
            self.surf += (n - self.surf) * 0.08;
            let w = w + self.surf * 0.22 * self.sea * (0.55 + 0.45 * (self.t * 0.8).sin());
            let inp = (l + r) * 0.03; let mut wet = [0.0f32; 2];
            for ch in 0..2 { for c in &mut self.combs[ch] {
                let o = c.b[c.i]; c.z = o * 0.72 + c.z * 0.28 + 1e-20; c.b[c.i] = inp + c.z * 0.9; c.i = (c.i + 1) % c.b.len(); wet[ch] += o;
            } }
            self.gain += (if s.on { 1.7 } else { 0.0 } - self.gain) * dt * 2.5;
            for (o, v) in fr.iter_mut().zip([l * 0.55 + wet[0] + w, r * 0.55 + wet[1] + w]) { *o = ((v * self.gain).tanh() * 32000.0) as i16 }
        }
        self.bells.retain(|b| b.age < 4.0); self.pads.retain(|p| p.age < 10.5);
    }
}
