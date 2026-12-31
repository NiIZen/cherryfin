//! Requests to anything but Jellyfin, through the TV's own libcurl: it speaks TLS and knows the TV's certificates.
use crate::dl::{dylib, P, S};
use serde_json::Value;
use std::{ffi::{c_int, c_void, CString}, sync::OnceLock};

dylib!(Curl, ["libcurl.so.4", "libcurl.so.5"];
    curl_easy_init() -> P; curl_easy_cleanup(P); curl_easy_perform(P) -> c_int; curl_easy_setopt(P, c_int, P) -> c_int; curl_easy_strerror(c_int) -> S;
    curl_easy_getinfo(P, c_int, P) -> c_int; curl_slist_append(P, S) -> P; curl_slist_free_all(P);
);
/// Nothing asked for here is anywhere near this long.
const MOST: usize = 12 << 20;
unsafe extern "C" fn take(p: *const u8, size: usize, n: usize, to: *mut Vec<u8>) -> usize {
    let (len, to) = (size * n, &mut *to);
    if to.len() + len > MOST { return 0; }
    to.extend_from_slice(std::slice::from_raw_parts(p, len)); len
}
/// One request. With a key the answer has to come from the very address asked, so the key goes nowhere else.
pub fn call(url: &str, key: Option<&str>, body: Option<&str>, secs: usize) -> Result<Vec<u8>, String> {
    static LIB: OnceLock<Result<Curl, String>> = OnceLock::new();
    let c = LIB.get_or_init(Curl::load).as_ref().map_err(Clone::clone)?;
    let text = |t: &str| CString::new(t).map_err(|e| e.to_string());
    let (at, agent, mut out) = (text(url)?, text("generic-tv-client/1.0")?, Vec::<u8>::new());
    let head = [key.map(|k| text(&format!("X-Api-Key: {k}"))).transpose()?, body.map(|b| text(if b.starts_with("format=") { "Content-Type: application/x-www-form-urlencoded" } else { "Content-Type: application/json" })).transpose()?];
    let body = body.map(text).transpose()?;
    let mut code: std::ffi::c_long = 0;
    let r = unsafe {
        let h = (c.curl_easy_init)(); if h.is_null() { return Err("curl".into()); }
        let set = |o: c_int, v: P| { (c.curl_easy_setopt)(h, o, v); };
        set(10002, at.as_ptr() as P); set(10018, agent.as_ptr() as P);
        let mut list: P = std::ptr::null_mut(); for t in head.iter().flatten() { list = (c.curl_slist_append)(list, t.as_ptr()); }
        if !list.is_null() { set(10023, list); }
        if let Some(b) = &body { set(10015, b.as_ptr() as P); }
        // Redirects unless there is a key, HTTP only within the house, no signals, patience.
        for (o, v) in [(52, key.is_none() as usize), (68, 3), (181, if url.starts_with("http://") { 1 } else { 2 }), (182, 2), (99, 1), (78, secs.min(6)), (13, secs)] { set(o, v as P); }
        set(20011, take as *const () as P); set(10001, &mut out as *mut Vec<u8> as P);
        let r = (c.curl_easy_perform)(h); (c.curl_easy_getinfo)(h, 0x20_0002, &mut code as *mut _ as *mut c_void);
        (c.curl_easy_cleanup)(h); if !list.is_null() { (c.curl_slist_free_all)(list); } r
    };
    if r != 0 { return Err(unsafe { std::ffi::CStr::from_ptr((c.curl_easy_strerror)(r)) }.to_string_lossy().into_owned()); }
    if !(200..300).contains(&code) { return Err(format!("HTTP {code}")); }
    Ok(out)
}
pub fn json(url: &str) -> Result<Value, String> { serde_json::from_slice(&call(url, None, None, 12)?).map_err(|e| e.to_string()) }
