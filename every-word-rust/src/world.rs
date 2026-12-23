//! Turns a word into a world. Uses the same arithmetic as the web version, so the same word gives the same planet.
use crate::themes::{LEXICON, THEMES};

pub struct Theme {
    pub id: &'static str, pub name: &'static str,
    pub low: u32, pub mid: u32, pub rock: u32, pub sand: u32, pub snow: u32, pub deep: u32, pub shal: u32,
    pub tau: [f64; 3], pub sun: u32, pub temp: f64, pub wet: f64, pub cloud: f64, pub cloudc: u32,
    pub dune: f64, pub terr: f64, pub ice: f64, pub aur: f64, pub aurc: u32, pub lava: f64, pub mount: f64,
    pub glow: f64, pub glowc: u32, pub mie: f64, pub dry: bool, pub crat: f64, pub moist: f64,
    pub scale: &'static [i32],
}

pub struct Rng(u32);
impl Rng {
    pub fn new(s: &str) -> Self {
        Rng(s.chars().fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619)))
    }
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let h = self.0;
        let mut t = (h ^ (h >> 15)).wrapping_mul(1 | h);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Water, Rock, Air, Life, Fire }
impl Kind {
    pub fn of(c: char) -> Option<Kind> {
        Some(match c {
            'a' | 'e' | 'i' | 'o' | 'u' | 'y' => Kind::Water,
            'b' | 'd' | 'g' | 'k' | 'p' | 't' | 'q' | 'c' | 'x' => Kind::Rock,
            's' | 'f' | 'h' | 'v' | 'z' | 'j' | 'w' => Kind::Air,
            'a'..='z' => Kind::Life,
            '0'..='9' => Kind::Fire,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str { ["water", "rock", "air", "life", "fire"][self as usize] }
}

pub struct Moon { pub r: f64, pub d: f64, pub a: f64, pub s: f64, pub i: f64, pub c: [f64; 3] }

pub struct World {
    pub word: String, pub letters: Vec<char>, pub theme: &'static Theme,
    pub p: [f32; 68], pub b: [f32; 16], pub moons: Vec<Moon>,
    pub n_moons: usize, pub ring: bool, pub city: bool, pub repeated: Vec<char>,
}

fn lin(h: u32) -> [f64; 3] {
    [16, 8, 0].map(|s| (((h >> s) & 255) as f64 / 255.0).powf(2.2))
}

pub fn normalise(raw: &str) -> String {
    let s: String = raw.to_lowercase().chars().map(|c| if c == '-' || c == '_' { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn lookup(word: &str) -> Option<&'static str> {
    let mut keys: Vec<(&str, &'static str)> = Vec::new();
    for (theme, words) in LEXICON {
        for w in words.split(' ') {
            match keys.iter_mut().find(|k| k.0 == w) { Some(k) => k.1 = theme, None => keys.push((w, theme)) }
        }
    }
    let mut out = None;
    for t in word.split(' ') {
        if let Some(k) = keys.iter().find(|k| k.0 == t) { out = Some(k.1); continue }
        for k in &keys { if k.0.len() > 3 && t.starts_with(k.0) { out = Some(k.1) } }
    }
    out
}

impl World {
    pub fn new(raw: &str) -> World {
        let mut w = normalise(raw);
        if w.is_empty() { w = "\u{b7}".into() }
        let mut g = Rng::new(&w);
        let mut r = || g.next();
        let letters: Vec<char> = w.chars().filter(|c| Kind::of(*c).is_some()).collect();
        let n = letters.len();
        let mut f = [0.0f64; 5];
        for c in &letters { f[Kind::of(*c).unwrap() as usize] += 1.0 / n.max(1) as f64 }
        let (water, rock, air, life) = (f[0], f[1], f[2], f[3]);

        let key = lookup(&w);
        const POOL: [&str; 16] = ["terran", "coral", "gold", "violet", "glow", "clay", "rose", "jungle", "ocean", "terran", "desert", "ice", "lava", "coral", "violet", "moon"];
        let pick = POOL[(r() * 16.0) as usize];
        let id = key.unwrap_or(pick);
        let t = THEMES.iter().find(|t| t.id == id).unwrap();

        let mut repeated = Vec::new();
        for (i, c) in letters.iter().enumerate() {
            if letters[..i].iter().filter(|x| *x == c).count() == 1 { repeated.push(*c) }
        }
        let n_moons = repeated.len().min(3);
        let ring = (n > 2 && letters[0] == letters[n - 1]) || n >= 9;
        let lava = t.lava > 0.0;
        let city = !(lava || t.dry || key == Some("ice")) && (life > 0.3 || ["tokyo", "india", "home", "human", "people"].iter().any(|k| w.contains(k)));
        let cover = (0.47 + air * 0.38 + t.cloud + (r() - 0.5) * 0.1).min(0.95).max(0.0);
        let amp = 0.036 + 0.006 * (rock * 2.0).min(1.0);
        let a = r() * 6.28;
        let ti = 0.18 + r() * 0.5;
        let rn = [ti.sin() * a.cos(), ti.cos(), ti.sin() * a.sin()];
        let ri = 1.36 + r() * 0.2;
        let rc = lin([0xe2cfae, 0xc9b6d4, 0xa9c4d6, 0xe0a98c][(r() * 4.0) as usize]);
        let nb = [[0x3b2a7a, 0xa8406a], [0x1d4a78, 0x6a3f94], [0x7a3a2c, 0x2a4a80], [0x1f5f66, 0x7a4a30], [0x612a58, 0x28508a]][(r() * 5.0) as usize].map(lin);
        let aur = if t.aur > 0.0 { t.aur } else if r() < 0.35 && !t.dry && !lava { 0.7 } else { 0.0 };
        // a small hue drift, so two worlds of one family still differ
        let z = if t.dry { 0.04 } else { 0.3 };
        let mut jit = |h: u32| { let c = lin(h); let a = (r() - 0.5) * z; let b = (r() - 0.5) * z; [c[0] * (1.0 + a), c[1] * (1.0 - (a + b) / 2.0), c[2] * (1.0 + b)] };
        let (low, mid, deep, shal) = (jit(t.low), jit(t.mid), jit(t.deep), jit(t.shal));
        let ro = ri + 0.5 + r() * 0.45;
        let rows: [([f64; 3], f64); 17] = [
            (low, amp), (mid, t.temp), (lin(t.rock), cover), (lin(t.sand), t.lava), (lin(t.snow), t.ice),
            (deep, t.glow), (shal, aur), (t.tau.map(|v| v * 0.72), t.mie), (lin(t.sun), city as u8 as f64),
            (lin(t.glowc), !t.dry as u8 as f64), (lin(t.aurc), ring as u8 as f64), (rc, ri), (lin(t.cloudc), ro),
            (rn, if t.dry { 0.5 } else { 0.8 }), ([1.0, 0.55, 0.2], 0.0), (nb[0], 0.0), (nb[1], 0.0),
        ];
        let mut p = [0f32; 68];
        for (i, (c, w)) in rows.iter().enumerate() { for k in 0..3 { p[i * 4 + k] = c[k] as f32 } p[i * 4 + 3] = *w as f32 }
        let bias = t.wet + 0.28 - water * 0.72 + (r() - 0.5) * 0.12;
        let mut b = [0f64; 16];
        for v in &mut b[0..3] { *v = r() * 60.0 }
        b[3] = 1.35 + r() * 0.7;
        b[4] = if t.dry { 0.35 } else { bias };
        b[5] = t.mount * (0.72 + rock);
        b[6] = t.crat;
        b[7] = if t.terr > 0.0 { t.terr } else if r() < 0.2 { 0.7 } else { 0.0 };
        b[8] = t.dune;
        b[9] = 0.7 + r() * 0.9;
        b[10] = t.moist + life * 0.25 - 0.05;
        b[11] = (r() * 50.0).floor();
        b[12] = 1.5 + r() * 0.6;
        b[13] = 0.45 + r() * 0.5;
        let moons = (0..3).map(|i| Moon {
            r: if i < n_moons { 0.17 + r() * 0.17 } else { 0.0 },
            d: 4.6 + i as f64 * 1.5 + r(), a: r() * 6.28, s: 0.012 + r() * 0.012, i: (r() - 0.5) * 0.7,
            c: lin([0xcfc8bd, 0xc79a7c, 0xa9b8c4, 0xd8c48e][(r() * 4.0) as usize]),
        }).collect();
        World { word: w, letters, theme: t, p, b: b.map(|v| v as f32), moons, n_moons, ring, city, repeated }
    }

    pub fn story(&self, wet: f64) -> String {
        if self.letters.is_empty() { return String::new() }
        let pc = (wet * 100.0).round();
        let sea = if self.theme.dry { String::new() }
            else if self.theme.lava > 0.0 { format!(", {pc}% open lava") }
            else { format!(", {pc}% {}", if self.theme.ice > 0.0 { "icy sea" } else { "sea" }) };
        let mut s = format!("{}{}{}", self.theme.name, sea, if self.city { ", with lights on the night side." } else { "." });
        if self.n_moons > 0 {
            let r: Vec<String> = self.repeated.iter().take(3).map(|c| c.to_string()).collect();
            let l = if r.len() > 1 { format!("{} and {}", r[..r.len() - 1].join(", "), r[r.len() - 1]) } else { r[0].clone() };
            s += &format!(" The repeated {l} gave it {}.", ["", "one moon", "two moons", "three moons"][self.n_moons]);
        }
        if self.ring { s += if self.letters.first() == self.letters.last() { " It ends on the letter it began with, so it has rings." } else { " A word this long gets rings." } }
        s
    }
}

#[cfg(test)]
mod tests {
    /// The web version writes reference values to the path in WORLD_REF; every planet must match.
    #[test]
    fn matches_web() {
        let Ok(path) = std::env::var("WORLD_REF") else { return };
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let mut v: Vec<&str> = line.split(' ').collect();
            let nums = v.split_off(v.len() - 108);
            let w = super::World::new(&v.join(" "));
            let mut m: Vec<f64> = w.p.iter().chain(&w.b).map(|x| *x as f64).collect();
            for k in &w.moons { m.extend([k.r, k.d, k.a, k.s, k.i]); m.extend(k.c) }
            assert_eq!(m.len(), nums.len());
            for (i, (a, b)) in m.iter().zip(&nums).enumerate() { let b: f64 = b.parse().unwrap(); assert!((a - b).abs() < 1e-5, "{} #{i}: {a} vs {b}", w.word) }
        }
    }
}
