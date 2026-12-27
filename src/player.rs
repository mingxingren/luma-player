use libloading::Library;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    ptr,
};
type P = *mut c_void;
#[repr(C)]
struct Param(i32, P);
#[repr(C)]
struct Event {
    id: i32,
    error: i32,
    userdata: u64,
    data: P,
}
macro_rules! api {
 ($($name:ident($($ty:ty),*) -> $ret:ty;)+) => {
 struct Api { $($name: unsafe extern "C" fn($($ty),*)->$ret,)+ _lib: Library }
 impl Api {unsafe fn load(lib:Library)->Result<Self,String>{
 Ok(Self{$($name:*lib.get(stringify!($name).as_bytes()).map_err(|e|e.to_string())?,)+_lib:lib})}}
 }}
api! {
 mpv_create()->P;
 mpv_initialize(P)->i32;
 mpv_set_option_string(P,*const c_char,*const c_char)->i32;
 mpv_get_property_string(P,*const c_char)->*mut c_char;
 mpv_free(P)->();
 mpv_command(P,*const *const c_char)->i32;
 mpv_wait_event(P,f64)->*const Event;
 mpv_error_string(i32)->*const c_char;
 mpv_render_context_create(*mut P,P,*mut Param)->i32;
 mpv_render_context_update(P)->u64;
 mpv_render_context_render(P,*mut Param)->i32;
 mpv_render_context_free(P)->();
 mpv_terminate_destroy(P)->();
}
pub struct Player {
    api: Api,
    h: P,
    ctx: P,
}
impl Player {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let name = if cfg!(windows) {
                "libmpv-2.dll"
            } else if cfg!(target_os = "macos") {
                "libmpv.2.dylib"
            } else {
                "libmpv.so.2"
            };
            let path = std::env::current_exe().unwrap().with_file_name(name);
            let lib = if path.exists() {
                Library::new(path)
            } else {
                Library::new(name)
            }
            .map_err(|e| format!("无法加载 {name}  {e}"))?;
            let api = Api::load(lib)?;
            let h = (api.mpv_create)();
            if h.is_null() {
                return Err("mpv_create failed".into());
            }
            let mut p = Self {
                api,
                h,
                ctx: ptr::null_mut(),
            };
            for (k, v) in [
                ("vo", "libmpv"),
                ("hwdec", "auto-copy"),
                ("keep-open", "yes"),
                ("idle", "yes"),
                ("config", "no"),
                ("load-scripts", "no"),
                ("ytdl", "no"),
                ("osd-level", "0"),
                ("audio-display", "no"),
                ("screenshot-format", "png"),
            ] {
                p.check((p.api.mpv_set_option_string)(
                    h,
                    CString::new(k).unwrap().as_ptr(),
                    CString::new(v).unwrap().as_ptr(),
                ))?;
            }
            p.check((p.api.mpv_initialize)(h))?;
            let mut params = [Param(1, c"sw".as_ptr() as P), Param(0, ptr::null_mut())];
            let rc = (p.api.mpv_render_context_create)(&mut p.ctx, h, params.as_mut_ptr());
            p.check(rc)?;
            Ok(p)
        }
    }
    fn check(&self, n: i32) -> Result<(), String> {
        if n < 0 {
            Err(unsafe { CStr::from_ptr((self.api.mpv_error_string)(n)) }
                .to_string_lossy()
                .into_owned())
        } else {
            Ok(())
        }
    }
    pub fn cmd(&self, args: &[&str]) -> Result<(), String> {
        let strings = args
            .iter()
            .map(|s| CString::new(*s))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut argv: Vec<_> = strings.iter().map(|s| s.as_ptr()).collect();
        argv.push(ptr::null());
        self.check(unsafe { (self.api.mpv_command)(self.h, argv.as_ptr()) })
    }
    pub fn get(&self, key: &str) -> String {
        unsafe {
            let v = (self.api.mpv_get_property_string)(self.h, CString::new(key).unwrap().as_ptr());
            if v.is_null() {
                return String::new();
            }
            let s = CStr::from_ptr(v).to_string_lossy().into_owned();
            (self.api.mpv_free)(v.cast());
            s
        }
    }
    pub fn num(&self, key: &str) -> f64 {
        self.get(key).parse().unwrap_or_default()
    }
    pub fn event(&self) -> (i32, i32) {
        unsafe {
            let e = &*(self.api.mpv_wait_event)(self.h, 0.);
            (
                e.id,
                if e.id == 7 && !e.data.is_null() {
                    *e.data.cast::<i32>()
                } else {
                    0
                },
            )
        }
    }
    pub fn frame(&self, w: i32, h: i32, force: bool) -> Result<Option<slint::Image>, String> {
        unsafe {
            if (self.api.mpv_render_context_update)(self.ctx) & 1 == 0 && !force {
                return Ok(None);
            }
            let mut size = [w, h];
            let mut stride = w as usize * 4;
            let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w as u32, h as u32);
            let bytes = buf.make_mut_bytes();
            let mut params = [
                Param(17, size.as_mut_ptr().cast()),
                Param(18, c"rgb0".as_ptr() as P),
                Param(19, ptr::addr_of_mut!(stride).cast()),
                Param(20, bytes.as_mut_ptr().cast()),
                Param(0, ptr::null_mut()),
            ];
            self.check((self.api.mpv_render_context_render)(
                self.ctx,
                params.as_mut_ptr(),
            ))?;
            for px in bytes.chunks_exact_mut(4) {
                px[3] = 255
            }
            Ok(Some(slint::Image::from_rgba8(buf)))
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            if !self.ctx.is_null() {
                (self.api.mpv_render_context_free)(self.ctx)
            }
            (self.api.mpv_terminate_destroy)(self.h);
        }
    }
}
