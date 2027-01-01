//! Loads the TV's own libraries at run time, so the build needs no webOS SDK.
use std::ffi::{c_char, c_int, c_void, CStr, CString};

pub unsafe fn open(names: &[&str]) -> Result<*mut c_void, String> {
    for n in names {
        let c = CString::new(*n).unwrap();
        let h = libc::dlopen(c.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
        if !h.is_null() { return Ok(h); }
    }
    let e = libc::dlerror();
    Err(if e.is_null() { format!("{names:?} missing") } else { CStr::from_ptr(e).to_string_lossy().into_owned() })
}

macro_rules! dylib {
    ($api:ident, [$($lib:expr),+]; $( $name:ident ( $($t:ty),* ) $(-> $r:ty)? ; )*) => {
        #[allow(non_snake_case)]
        pub struct $api { $(pub $name: unsafe extern "C" fn($($t),*) $(-> $r)?),* }
        impl $api {
            pub fn load() -> Result<Self, String> { unsafe {
                let h = $crate::dl::open(&[$($lib),+])?;
                Ok($api { $($name: {
                    let p = libc::dlsym(h, concat!(stringify!($name), "\0").as_ptr() as *const _);
                    if p.is_null() { return Err(format!("symbol {} missing", stringify!($name))); }
                    std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($t),*) $(-> $r)?>(p)
                }),* })
            } }
        }
    };
}
pub(crate) use dylib;

pub type P = *mut c_void;
pub type S = *const c_char;

#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Rect { pub x: c_int, pub y: c_int, pub w: c_int, pub h: c_int }
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct FRect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
#[repr(C)] #[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color { pub r: u8, pub g: u8, pub b: u8, pub a: u8 }

/// Leading fields of SDL_Surface.
#[repr(C)]
pub struct Surface { pub flags: u32, pub format: P, pub w: c_int, pub h: c_int, pub pitch: c_int, pub pixels: *mut u8 }

dylib!(Sdl, ["libSDL2-2.0.so.0"];
    SDL_SetHint(S, S) -> c_int;
    SDL_Init(u32) -> c_int;
    SDL_Quit();
    SDL_GetError() -> S;
    SDL_GL_SetAttribute(c_int, c_int) -> c_int;
    SDL_CreateWindow(S, c_int, c_int, c_int, c_int, u32) -> P;
    SDL_CreateRenderer(P, c_int, u32) -> P;
    SDL_ShowWindow(P); SDL_RestoreWindow(P); SDL_RaiseWindow(P);
    SDL_SetRenderDrawBlendMode(P, c_int) -> c_int;
    SDL_SetRenderDrawColor(P, u8, u8, u8, u8) -> c_int;
    SDL_RenderClear(P) -> c_int;
    SDL_RenderFillRect(P, *const Rect) -> c_int;
    SDL_RenderCopyF(P, P, *const Rect, *const FRect) -> c_int;
    SDL_RenderCopyEx(P, P, *const Rect, *const Rect, f64, *const c_int, c_int) -> c_int;
    SDL_RenderSetClipRect(P, *const Rect) -> c_int;
    SDL_RenderPresent(P);
    SDL_CreateTexture(P, u32, c_int, c_int, c_int) -> P;
    SDL_UpdateTexture(P, *const Rect, *const c_void, c_int) -> c_int;
    SDL_CreateTextureFromSurface(P, *mut Surface) -> P;
    SDL_SetRenderTarget(P, P) -> c_int;
    SDL_SetTextureBlendMode(P, c_int) -> c_int;
    SDL_SetTextureAlphaMod(P, u8) -> c_int;
    SDL_SetTextureColorMod(P, u8, u8, u8) -> c_int;
    SDL_DestroyTexture(P);
    SDL_ConvertSurfaceFormat(*mut Surface, u32, u32) -> *mut Surface;
    SDL_FreeSurface(*mut Surface);
    SDL_RWFromConstMem(*const c_void, c_int) -> P;
    SDL_WaitEventTimeout(*mut u8, c_int) -> c_int;
    SDL_PollEvent(*mut u8) -> c_int;
    SDL_webOSCreateExportedWindow(c_int) -> S;
    SDL_webOSGetRefreshRate(*mut c_int) -> c_int;
    SDL_webOSSetExportedWindow(S, *const Rect, *const Rect) -> c_int;
    SDL_webOSDestroyExportedWindow(S);
);
dylib!(Ttf, ["libSDL2_ttf-2.0.so.0"];
    TTF_Init() -> c_int;
    TTF_OpenFont(S, c_int) -> P;
    TTF_OpenFontRW(P, c_int, c_int) -> P;
    TTF_SizeUTF8(P, S, *mut c_int, *mut c_int) -> c_int;
    TTF_FontLineSkip(P) -> c_int;
    TTF_RenderUTF8_Blended(P, S, Color) -> *mut Surface;
    TTF_RenderUTF8_Blended_Wrapped(P, S, Color, u32) -> *mut Surface;
);
dylib!(Img, ["libSDL2_image-2.0.so.0"];
    IMG_Load_RW(P, c_int) -> *mut Surface;
);
dylib!(Glib, ["libglib-2.0.so.0"];
    g_main_context_new() -> P;
    g_main_context_iteration(P, c_int) -> c_int;
);
pub type LsFilter = extern "C" fn(P, P, P) -> bool;
dylib!(Ls2, ["libluna-service2.so.3"];
    LSErrorInit(P) -> bool;
    LSErrorFree(P);
    LSRegister(S, *mut P, P) -> bool;
    LSGmainContextAttach(P, P, P) -> bool;
    LSCall(P, S, S, LsFilter, P, *mut u32, P) -> bool;
    LSCallCancel(P, u32, P) -> bool;
    LSMessageGetPayload(P) -> S;
);

pub fn cstr(s: &str) -> CString { CString::new(s.replace('\0', "")).unwrap() }
pub unsafe fn string(p: S) -> String { if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() } }
