//! webOS system bus. Polled from the main loop, so callbacks never race the UI.
use crate::dl::*;
use std::ffi::c_void;
use crate::log;
use serde_json::Value;
use std::sync::Mutex;

static QUEUE: Mutex<Vec<(usize, Value)>> = Mutex::new(Vec::new());

extern "C" fn on_reply(_sh: P, msg: P, tag: P) -> bool {
    if let Some(get) = *GET_PAYLOAD.lock().unwrap() {
        let v = serde_json::from_str(&unsafe { string(get(msg)) }).unwrap_or(Value::Null);
        QUEUE.lock().unwrap().push((tag as usize, v));
    }
    true
}
static GET_PAYLOAD: Mutex<Option<unsafe extern "C" fn(P) -> S>> = Mutex::new(None);

pub struct Luna { ls: Ls2, glib: Glib, ctx: P, sh: P }

struct LsError([usize; 16]);
impl LsError { fn ptr(&mut self) -> P { self.0.as_mut_ptr() as P } fn text(&self) -> String { unsafe { string(self.0[1] as S) } } }

impl Luna {
    pub fn connect(names: &[&str]) -> Result<Self, String> { unsafe {
        let (ls, glib) = (Ls2::load()?, Glib::load()?);
        *GET_PAYLOAD.lock().unwrap() = Some(ls.LSMessageGetPayload);
        let ctx = (glib.g_main_context_new)();
        let mut last = String::new();
        for n in names {
            let mut e = LsError([0; 16]); (ls.LSErrorInit)(e.ptr());
            let mut sh: P = std::ptr::null_mut();
            let name = cstr(n);
            if (ls.LSRegister)(name.as_ptr(), &mut sh, e.ptr()) && (ls.LSGmainContextAttach)(sh, ctx, e.ptr()) {
                log!("luna: registered as {n:?}");
                return Ok(Luna { ls, glib, ctx, sh });
            }
            last = e.text(); log!("luna: {n:?}: {last}");
            (ls.LSErrorFree)(e.ptr());
        }
        Err(last)
    } }

    /// Sends a call; replies arrive from `poll` with the same tag. Returns the token for `cancel`.
    pub fn call(&self, uri: &str, payload: &Value, tag: usize) -> u32 { unsafe {
        let mut e = LsError([0; 16]); (self.ls.LSErrorInit)(e.ptr());
        let mut token = 0u32;
        let (u, p) = (cstr(uri), cstr(&payload.to_string()));
        if !(self.ls.LSCall)(self.sh, u.as_ptr(), p.as_ptr(), on_reply, tag as P, &mut token, e.ptr()) {
            log!("luna: {uri} failed: {}", e.text());
            (self.ls.LSErrorFree)(e.ptr());
        }
        token
    } }

    pub fn cancel(&self, token: u32) { unsafe {
        let mut e = LsError([0; 16]); (self.ls.LSErrorInit)(e.ptr());
        if !(self.ls.LSCallCancel)(self.sh, token, e.ptr()) { (self.ls.LSErrorFree)(e.ptr()); }
    } }

    pub fn poll(&self) -> Vec<(usize, Value)> {
        unsafe { for _ in 0..32 { if (self.glib.g_main_context_iteration)(self.ctx, 0) == 0 { break; } } }
        std::mem::take(&mut *QUEUE.lock().unwrap())
    }
}

dylib!(Helpers, ["libhelpers.so.2"]; HLunaServiceCall(S, S, *mut Context) -> i32; HLunaServiceMessage(P) -> S;);
/// What LG's helper library wants to know about a call; it has to live until the last answer.
#[repr(C)]
pub struct Context { callback: extern "C" fn(P, P, *mut Context) -> i32, tag: usize, unknown: P, multiple: i32, public: i32, token: std::ffi::c_ulong }
static HELPERS: std::sync::OnceLock<Result<Helpers, String>> = std::sync::OnceLock::new();
extern "C" fn on_answer(_sh: P, msg: P, ctx: *mut Context) -> i32 {
    // Runs on the library's own thread.
    if let Some(Ok(h)) = HELPERS.get() { unsafe {
        let v = serde_json::from_str(&string((h.HLunaServiceMessage)(msg))).unwrap_or(Value::Null); QUEUE.lock().unwrap().push(((*ctx).tag, v));
        if (*ctx).multiple == 0 { drop(Box::from_raw(ctx)); }
    } }
    1
}
/// Calls under the app's own bus name. That name belongs to LG's helper library, and only it may start apps or turn the volume.
/// Answers arrive from `poll` with the tag; with `stay` more than one.
pub fn ask(uri: &str, payload: &Value, tag: usize, stay: bool) {
    let h = match HELPERS.get_or_init(Helpers::load) { Ok(h) => h, Err(e) => { log!("luna: {e}"); return; } };
    let c = Box::into_raw(Box::new(Context { callback: on_answer, tag, unknown: std::ptr::null_mut(), multiple: stay as i32, public: 1, token: 0 }));
    let (u, p) = (cstr(uri), cstr(&payload.to_string()));
    let n = unsafe { (h.HLunaServiceCall)(u.as_ptr(), p.as_ptr(), c) }; if n != 0 { log!("luna: {uri}: error {n}"); }
}
