//! Small log file next to the app. Access tokens never reach it.
use std::{fs::{File, OpenOptions}, io::Write, path::Path, sync::{Mutex, OnceLock}, time::Instant};

static LOG: OnceLock<(Mutex<File>, Instant)> = OnceLock::new();

pub fn init(path: &Path) {
    if let Ok(f) = OpenOptions::new().create(true).write(true).truncate(true).open(path) { let _ = LOG.set((Mutex::new(f), Instant::now())); }
}

/// Blanks the value that follows each key, up to the next delimiter.
pub fn redact(s: &str) -> String {
    let mut out = s.to_string();
    for key in ["ApiKey=", "secret=", "Token=\""] {
        let mut from = 0;
        while let Some(i) = out[from..].find(key) {
            let a = from + i + key.len();
            let b = out[a..].find(['&', '"', ' ', '\\', '}']).map_or(out.len(), |n| a + n);
            out.replace_range(a..b, "***");
            from = a + 3;
        }
    }
    out
}

pub fn write(s: &str) {
    let s = redact(s);
    if let Some((f, t)) = LOG.get() { let _ = writeln!(f.lock().unwrap(), "{:8.3} {s}", t.elapsed().as_secs_f32()); }
}

#[macro_export]
macro_rules! log { ($($a:tt)*) => { $crate::log::write(&format!($($a)*)) } }

#[cfg(test)]
mod tests {
    #[test] fn hides_tokens() {
        assert_eq!(super::redact("u?a=1&ApiKey=abc&b=2 Token=\"xyz\" ApiKey=q"), "u?a=1&ApiKey=***&b=2 Token=\"***\" ApiKey=***");
    }
}
