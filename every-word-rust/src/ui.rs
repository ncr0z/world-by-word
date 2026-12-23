//! Text, buttons and the time-of-day slider, drawn in one call from a built-in font atlas.
use crate::{gl::*, world::Kind};
use std::ptr::null;

pub const SLIDER: usize = 9;
const VS: &str = "#version 330 core
layout(location=0) in vec4 a;layout(location=1) in vec4 c;layout(location=2) in vec4 k;uniform vec2 res;out vec2 uv;out vec4 col;flat out vec4 kk;
void main(){uv=a.zw;col=c;kk=k;gl_Position=vec4(a.x/res.x*2.-1.,1.-a.y/res.y*2.,0,1);}";
const FS: &str = "#version 330 core
in vec2 uv;in vec4 col;flat in vec4 kk;uniform sampler2D F;out vec4 o;
void main(){
 if(kk.x<.5){o=vec4(col.rgb,col.a*texture(F,uv).r);return;}
 if(kk.x<1.5){float t=uv.y;o=vec4(col.rgb,col.a*t*t);return;}
 vec2 q=abs(uv-kk.yz*.5)-kk.yz*.5+kk.w;float d=length(max(q,0.))+min(max(q.x,q.y),0.)-kk.w;
 vec3 c=col.rgb;
 if(kk.x>2.5){float h=abs(uv.x/kk.y-.5)*2.;c=mix(mix(vec3(1.,.91,.72),vec3(.94,.54,.35),smoothstep(.2,.48,h)),vec3(.11,.14,.31),smoothstep(.48,.6,h));}
 o=vec4(c,col.a*clamp(.5-d,0.,1.));
}";
type Rgba = [f32; 4];
const INK: Rgba = [0.984, 0.965, 0.933, 1.0]; const SOFT: Rgba = [0.85, 0.827, 0.796, 1.0]; const DARK: Rgba = [0.08, 0.07, 0.1, 1.0];

struct Glyph { x: f32, y: f32, w: f32, h: f32, ox: f32, oy: f32, adv: f32 }
pub struct Ui { p: Prog, vao: u32, vbo: u32, tex: u32, w: f32, h: f32, glyphs: Vec<Glyph>, v: Vec<f32>, boxes: Vec<(usize, [f64; 4])> }
pub struct View<'a> { pub w: f64, pub h: f64, pub word: &'a str, pub caret: bool, pub letters: &'a str, pub story: &'a str, pub top: &'a str, pub tip: &'a str, pub stats: &'a str, pub labels: &'a [String; 4], pub hour: f64, pub low: bool, pub lit: Option<(usize, f64)>, pub mouse: (f64, f64) }

impl Ui {
    pub fn new(gl: &Gl) -> Result<Ui, String> {
        let d: &[u8] = include_bytes!("../assets/font.bin");
        let n = |i: usize| i16::from_le_bytes([d[i * 2], d[i * 2 + 1]]) as f32;
        let (w, h) = (n(0), n(1));
        let glyphs = (0..190).map(|i| { let g = |k: usize| n(2 + i * 7 + k); Glyph { x: g(0), y: g(1), w: g(2), h: g(3), ox: g(4), oy: g(5), adv: g(6) / 64.0 } }).collect();
        let (mut vao, mut vbo, mut tex) = (0, 0, 0);
        unsafe {
            (gl.GenVertexArrays)(1, &mut vao); (gl.GenBuffers)(1, &mut vbo); (gl.GenTextures)(1, &mut tex);
            (gl.BindVertexArray)(vao); (gl.BindBuffer)(0x8892, vbo);
            for i in 0..3 { (gl.EnableVertexAttribArray)(i); (gl.VertexAttribPointer)(i, 4, FLOAT, 0, 48, (i as usize * 16) as *const _) }
            (gl.ActiveTexture)(0x84C5); (gl.BindTexture)(TEX2D, tex); (gl.PixelStorei)(0x0CF5, 1);
            (gl.TexImage2D)(TEX2D, 0, R8, w as i32, h as i32, 0, RED, UBYTE, d[4 + 190 * 14..].as_ptr() as *const _); (gl.GenerateMipmap)(TEX2D);
            (gl.TexParameteri)(TEX2D, MIN, TRILINEAR); (gl.TexParameteri)(TEX2D, MAG, LINEAR); (gl.TexParameteri)(TEX2D, 0x813D, 2);
        }
        Ok(Ui { p: Prog::new(gl, "interface", VS, FS)?, vao, vbo, tex, w, h, glyphs, v: vec![], boxes: vec![] })
    }
    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], c: Rgba, k: [f32; 4]) {
        for (i, j) in [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)] {
            self.v.extend([x + w * i, y + h * j, uv[0] + (uv[2] - uv[0]) * i, uv[1] + (uv[3] - uv[1]) * j]); self.v.extend(c); self.v.extend(k);
        }
    }
    fn round(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64, c: Rgba, kind: f32) { let [x, y, w, h, r] = [x, y, w, h, r].map(|v| v as f32); self.quad(x, y, w, h, [0., 0., w, h], c, [kind, w, h, r]) }
    fn face(size: f64) -> (usize, f64) { if size > 40.0 { (0, size / 128.0) } else { (95, size / 36.0) } }
    fn index(c: char) -> usize { let i = c as usize; if (32..127).contains(&i) { i - 32 } else { 0 } }
    pub fn width(&self, s: &str, size: f64) -> f64 { let (o, k) = Self::face(size); s.chars().map(|c| self.glyphs[o + Self::index(c)].adv as f64 * k).sum() }
    /// y is the baseline
    fn text(&mut self, s: &str, x: f64, y: f64, size: f64, c: Rgba) {
        let (o, k) = Self::face(size); let k = k as f32; let (mut x, y) = (x as f32, y as f32);
        for ch in s.chars() {
            let g = &self.glyphs[o + Self::index(ch)]; let (gx, gy, gw, gh, adv) = (x + g.ox * k, y + g.oy * k, g.w * k, g.h * k, g.adv * k);
            let uv = [g.x / self.w, g.y / self.h, (g.x + g.w) / self.w, (g.y + g.h) / self.h];
            if ch != ' ' { self.quad(gx, gy, gw, gh, uv, c, [0.0; 4]) } x += adv;
        }
    }
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> { self.boxes.iter().find(|(_, b)| x >= b[0] && x <= b[0] + b[2] && y >= b[1] && y <= b[1] + b[3]).map(|b| b.0) }
    pub fn slider_value(&self, x: f64) -> f64 { self.boxes.iter().find(|b| b.0 == SLIDER).map_or(0.5, |(_, b)| ((x - b[0]) / b[2]).clamp(0.0, 1.0)) }

    pub fn draw(&mut self, gl: &Gl, v: View) {
        self.v.clear(); self.boxes.clear();
        let u = (v.h / 860.0).min(v.w / 1240.0).clamp(0.6, 3.0); let m = 30.0 * u; let (t, small) = (17.0 * u, 14.5 * u);
        let scrim = v.h * if v.low { 0.26 } else { 0.5 }; self.quad(0.0, (v.h - scrim) as f32, v.w as f32, scrim as f32, [0., 0., 1., 1.], [0.02, 0.024, 0.047, if v.low { 0.6 } else { 0.86 }], [1.0; 4]);
        let tw = self.width(v.top, t); self.text(v.top, v.w - m - tw, m + t, t, SOFT);
        self.text("Every word is a world", m, m + t, t, SOFT);

        // right side: slider, buttons, notes
        let sw = self.width(v.stats, small); self.text(v.stats, v.w - m - sw, v.h - m, small, SOFT);
        let pw = self.width(v.tip, small); self.text(v.tip, v.w - m - pw, v.h - m - 22.0 * u, small, SOFT);
        let (bh, by) = (46.0 * u, v.h - m - 22.0 * u - small - 14.0 * u - 46.0 * u); let mut x = v.w - m;
        for i in (0..4).rev() {
            let lw = self.width(&v.labels[i], t); let bw = lw + 40.0 * u; x -= bw;
            let over = v.mouse.0 >= x && v.mouse.0 <= x + bw && v.mouse.1 >= by && v.mouse.1 <= by + bh;
            if i == 3 { self.round(x, by, bw, bh, bh / 2.0, if over { [1.0; 4] } else { INK }, 2.0) }
            else { self.round(x, by, bw, bh, bh / 2.0, [1.0, 1.0, 1.0, 0.26], 2.0); self.round(x + u, by + u, bw - 2.0 * u, bh - 2.0 * u, bh / 2.0 - u, if over { [0.16, 0.17, 0.24, 1.0] } else { [0.045, 0.05, 0.085, 0.92] }, 2.0) }
            self.text(&v.labels[i], x + 20.0 * u, by + bh / 2.0 + t * 0.36, t, if i == 3 { DARK } else { INK });
            self.boxes.push((i, [x, by, bw, bh])); x -= 10.0 * u;
        }
        let left = x; let (lw, lx, ly) = (240.0 * u, v.w - m - 240.0 * u, by - 34.0 * u);
        let nw = self.width("Time of day", t); self.text("Time of day", lx - nw - 14.0 * u, ly + t * 0.36, t, INK);
        self.round(lx, ly - 4.0 * u, lw, 8.0 * u, 4.0 * u, INK, 3.0); self.round(lx + lw * v.hour / 24.0 - 12.0 * u, ly - 12.0 * u, 24.0 * u, 24.0 * u, 12.0 * u, [1.0; 4], 2.0);
        self.boxes.push((SLIDER, [lx, ly - 22.0 * u, lw, 44.0 * u]));

        // left side: the word, its letters, its story
        let big = if v.low { 56.0 } else { 96.0 } * u; let room = (left - m).max(200.0 * u);
        let big = big.min(big * room * 1.25 / self.width(v.word, big).max(1.0)).max(41.0);
        let mut y = v.h - m;
        if !v.low {
            let mut lines = vec![String::new()];
            for w in v.story.split(' ') { let l = lines.last_mut().unwrap(); let n = if l.is_empty() { w.to_string() } else { format!("{l} {w}") }; if self.glyph_width(&n, t) > room.min(560.0 * u) { lines.push(w.into()) } else { *l = n } }
            y -= 25.0 * u * 2.0; for (i, l) in lines.iter().take(3).enumerate() { self.text(l, m, y + i as f64 * 25.0 * u, t, INK) }
            y -= 34.0 * u;
            let (mut x, mut i) = (m, 0);
            for c in v.letters.chars() { if let Some(k) = Kind::of(c) {
                let kw = self.width(k.name(), small); let s = c.to_string(); let cw = self.width(&s, 25.0 * u);
                let g = match v.lit { Some((n, g)) if n == i => g as f32, _ => 0.0 };
                self.text(&s, x + (kw - cw) / 2.0, y - 19.0 * u - g as f64 * 6.0 * u, 25.0 * u, [INK[0], INK[1] - 0.2 * g, INK[2] - 0.4 * g, 1.0]); self.text(k.name(), x, y, small, SOFT);
                x += kw + 15.0 * u; i += 1;
            } }
            y -= 56.0 * u; self.quad(m as f32, y as f32, (left - m - 30.0 * u).max(10.0) as f32, u.max(1.0) as f32, [0.5; 4], [1.0, 1.0, 1.0, 1.0], [1.0; 4]);
            y -= 24.0 * u;
        } else { y -= 10.0 * u }
        let ww = self.width(v.word, big); self.text(v.word, m - 3.0 * u, y, big, INK);
        if v.caret { self.round(m + ww + 4.0 * u, y - big * 0.74, 3.0 * u, big * 0.86, u, [1.0, 0.77, 0.54, 1.0], 2.0) }
        if !v.low { self.text("Type any word or name", m, y - big * 0.9, t, SOFT) }

        unsafe {
            (gl.Enable)(0x0BE2); (gl.BlendFunc)(0x0302, 0x0303); (gl.UseProgram)(self.p.id); self.p.v2(gl, "res", v.w, v.h); self.p.i(gl, "F", 5);
            (gl.ActiveTexture)(0x84C5); (gl.BindTexture)(TEX2D, self.tex); (gl.BindVertexArray)(self.vao); (gl.BindBuffer)(0x8892, self.vbo);
            (gl.BufferData)(0x8892, self.v.len() as isize * 4, null(), 0x88E0); (gl.BufferData)(0x8892, self.v.len() as isize * 4, self.v.as_ptr() as *const _, 0x88E0);
            (gl.DrawArrays)(TRIANGLES, 0, self.v.len() as i32 / 12); (gl.Disable)(0x0BE2);
        }
    }
    fn glyph_width(&self, s: &str, size: f64) -> f64 { self.width(s, size) }
}
