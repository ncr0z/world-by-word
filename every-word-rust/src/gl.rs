//! The few OpenGL 3.3 entry points this program uses, loaded at run time.
#![allow(non_snake_case)]
use std::ffi::{c_char, c_void, CString};

macro_rules! gl {
    ($($name:ident($($t:ty),*) $(-> $r:ty)?;)*) => {
        pub struct Gl { $(pub $name: unsafe extern "system" fn($($t),*) $(-> $r)?,)* }
        impl Gl {
            pub fn load(get: &dyn Fn(&str) -> *const c_void) -> Result<Gl, String> {
                Ok(Gl { $($name: {
                    let p = get(concat!("gl", stringify!($name)));
                    if p.is_null() { return Err(format!("The graphics driver has no gl{}. Please update it.", stringify!($name))) }
                    unsafe { std::mem::transmute_copy(&p) }
                },)* })
            }
        }
    };
}
gl! {
    GetString(u32) -> *const u8; Enable(u32); Disable(u32); BlendFunc(u32, u32); Viewport(i32, i32, i32, i32);
    PixelStorei(u32, i32); ReadPixels(i32, i32, i32, i32, u32, u32, *mut c_void); GetError() -> u32;
    GenTextures(i32, *mut u32); BindTexture(u32, u32); TexParameteri(u32, u32, i32);
    TexImage2D(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void); DrawArrays(u32, i32, i32);
    ActiveTexture(u32); TexImage3D(u32, i32, i32, i32, i32, i32, i32, u32, u32, *const c_void); GenerateMipmap(u32);
    GenFramebuffers(i32, *mut u32); BindFramebuffer(u32, u32); FramebufferTexture2D(u32, u32, u32, u32, i32);
    GenVertexArrays(i32, *mut u32); BindVertexArray(u32); GenBuffers(i32, *mut u32); BindBuffer(u32, u32); BufferData(u32, isize, *const c_void, u32);
    EnableVertexAttribArray(u32); VertexAttribPointer(u32, i32, u32, u8, i32, *const c_void);
    CreateShader(u32) -> u32; ShaderSource(u32, i32, *const *const c_char, *const i32); CompileShader(u32); GetShaderiv(u32, u32, *mut i32); GetShaderInfoLog(u32, i32, *mut i32, *mut c_char);
    CreateProgram() -> u32; AttachShader(u32, u32); LinkProgram(u32); GetProgramiv(u32, u32, *mut i32); GetProgramInfoLog(u32, i32, *mut i32, *mut c_char); UseProgram(u32);
    GetUniformLocation(u32, *const c_char) -> i32; Uniform1i(i32, i32); Uniform1f(i32, f32); Uniform2f(i32, f32, f32); Uniform3f(i32, f32, f32, f32);
    Uniform4fv(i32, i32, *const f32); UniformMatrix3fv(i32, i32, u8, *const f32);
    GenQueries(i32, *mut u32); BeginQuery(u32, u32); EndQuery(u32); GetQueryObjectiv(u32, u32, *mut i32); GetQueryObjectui64v(u32, u32, *mut u64);
}

pub const TEX2D: u32 = 0x0DE1; pub const TEX3D: u32 = 0x806F; pub const CUBE: u32 = 0x8513; pub const FACE0: u32 = 0x8515;
pub const RGBA: u32 = 0x1908; pub const RED: u32 = 0x1903; pub const UBYTE: u32 = 0x1401; pub const FLOAT: u32 = 0x1406;
pub const RGBA16F: i32 = 0x881A; pub const RGBA8: i32 = 0x8058; pub const R8: i32 = 0x8229;
pub const MIN: u32 = 0x2801; pub const MAG: u32 = 0x2800; pub const WRAP_S: u32 = 0x2802; pub const WRAP_T: u32 = 0x2803; pub const WRAP_R: u32 = 0x8072;
pub const NEAREST: i32 = 0x2600; pub const LINEAR: i32 = 0x2601; pub const TRILINEAR: i32 = 0x2703; pub const CLAMP: i32 = 0x812F;
pub const FBO: u32 = 0x8D40; pub const COLOR0: u32 = 0x8CE0; pub const TRIANGLES: u32 = 4; pub const TIME: u32 = 0x88BF;

const VERT: &str = "#version 330 core\nvoid main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(p,0,1);}";

pub struct Prog { pub id: u32, names: std::cell::RefCell<std::collections::HashMap<&'static str, i32>> }
impl Prog {
    pub fn full(gl: &Gl, name: &str, frag: &str) -> Result<Prog, String> { Self::new(gl, name, VERT, frag) }
    pub fn new(gl: &Gl, name: &str, vert: &str, frag: &str) -> Result<Prog, String> {
        unsafe {
            let id = (gl.CreateProgram)();
            for (kind, src) in [(0x8B31, vert), (0x8B30, frag)] {
                let s = (gl.CreateShader)(kind);
                let p = src.as_ptr() as *const c_char;
                (gl.ShaderSource)(s, 1, &p, &(src.len() as i32));
                (gl.CompileShader)(s);
                let mut ok = 0;
                (gl.GetShaderiv)(s, 0x8B81, &mut ok);
                if ok == 0 { return Err(format!("The {name} shader did not compile.\n{}", log(gl.GetShaderInfoLog, s))) }
                (gl.AttachShader)(id, s);
            }
            (gl.LinkProgram)(id);
            let mut ok = 0;
            (gl.GetProgramiv)(id, 0x8B82, &mut ok);
            if ok == 0 { return Err(format!("The {name} shader did not link.\n{}", log(gl.GetProgramInfoLog, id))) }
            Ok(Prog { id, names: Default::default() })
        }
    }
    pub fn at(&self, gl: &Gl, n: &'static str) -> i32 {
        *self.names.borrow_mut().entry(n).or_insert_with(|| { let c = CString::new(n).unwrap(); unsafe { (gl.GetUniformLocation)(self.id, c.as_ptr()) } })
    }
    pub fn f(&self, gl: &Gl, n: &'static str, v: f64) { unsafe { (gl.Uniform1f)(self.at(gl, n), v as f32) } }
    pub fn i(&self, gl: &Gl, n: &'static str, v: i32) { unsafe { (gl.Uniform1i)(self.at(gl, n), v) } }
    pub fn v2(&self, gl: &Gl, n: &'static str, x: f64, y: f64) { unsafe { (gl.Uniform2f)(self.at(gl, n), x as f32, y as f32) } }
    pub fn v3(&self, gl: &Gl, n: &'static str, v: [f64; 3]) { unsafe { (gl.Uniform3f)(self.at(gl, n), v[0] as f32, v[1] as f32, v[2] as f32) } }
    pub fn v4s(&self, gl: &Gl, n: &'static str, v: &[f32]) { unsafe { (gl.Uniform4fv)(self.at(gl, n), v.len() as i32 / 4, v.as_ptr()) } }
}
unsafe fn log(get: unsafe extern "system" fn(u32, i32, *mut i32, *mut c_char), id: u32) -> String {
    let mut b = vec![0u8; 2000];
    let mut n = 0;
    get(id, 2000, &mut n, b.as_mut_ptr() as *mut c_char);
    String::from_utf8_lossy(&b[..n.max(0) as usize]).into_owned()
}
