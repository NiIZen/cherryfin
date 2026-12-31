//! Drawing helpers on top of SDL: cached text, rounded boxes, shadows, icons, gradients.
use crate::settings::bg;
use crate::dl::*;
use std::collections::HashMap;

pub const W: i32 = 1920;
pub const H: i32 = 1080;
const ARGB: u32 = 0x16362004;
pub const WHITE: Color = Color { r: 245, g: 245, b: 247, a: 255 };
pub const DIM: Color = Color { r: 174, g: 174, b: 180, a: 255 };
pub const BLACK: Color = Color { r: 0, g: 0, b: 0, a: 255 };
pub const CHERRY: Color = Color { r: 233, g: 55, b: 98, a: 255 };
pub const STAR: Color = Color { r: 255, g: 196, b: 60, a: 255 };
/// White or black glass of the given strength.
pub const fn glass(a: u8) -> Color { Color { r: 255, g: 255, b: 255, a } }
pub const fn shade(a: u8) -> Color { Color { r: 0, g: 0, b: 0, a } }

#[derive(Clone, Copy)]
pub struct Tex { pub t: P, pub w: i32, pub h: i32 }
/// Decoded picture, handed from a worker thread to the UI thread.
pub struct Pixels { pub w: i32, pub h: i32, pub data: Vec<u32> }

pub struct Gfx {
    /// Fractions of a pixel and opacity added to everything drawn, and a scale around a point.
    pub ox: f32, pub oy: f32, /** A page on its way in from the side. */ pub slide: f32, pub dim: f32, zoom: (f32, f32, f32), /** Two pictures of the whole screen, and which of them is the finished one. */ kept: [Tex; 2], last: usize, /** Where drawing goes; null is the screen. */ pub target: P, pub frost: crate::frost::Frost,
    pub sdl: &'static Sdl, ttf: Ttf, pub r: P,
    fonts: HashMap<(i32, bool, bool), P>,
    text: HashMap<(String, i32, bool, i32), (Tex, u64)>,
    cut: HashMap<(String, i32, bool, i32), String>,
    frame: u64, fade_x: Tex, fade_y: Tex, disc: Tex, mild: Tex, soft: Tex, icons: HashMap<Icon, Tex>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon { Play, Pause, Next, Check, Heart, Restart, Search, Text, Left, Right, Back10, On30, Picture, Wide, Tune, Gear, Info, Lock, Plus, Film, People, Grow, Close, Photo, /// The marks of rating sites, drawn by hand.
    Tomato, Leaf, Splat, Jelly, Star, /// A bookmark, and a filled one.
    Mark, Marked }


/// Distance to a box with round corners around the middle, negative inside.
fn edge(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 { let (a, b) = (x.abs() - w + r, y.abs() - h + r); a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - r }
/// Distance to a bookmark: a ribbon with a notch at its lower end.
fn ribbon(x: f32, y: f32) -> f32 { edge(x, y - 0.2, 0.56, 1.02, 0.2).max((y - 0.4 - 0.72 * x.abs()) / 1.23) }
/// Distance from a point to a line segment.
fn line(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt()
}
/// The green star on a tomato with its stem; `more` makes it wider.
fn leaf(x: f32, y: f32, more: f32) -> bool {
    let py = (y + 0.44) * 1.45; let k = ((x.atan2(py) / (std::f32::consts::TAU / 5.0)).rem_euclid(1.0) - 0.5).abs() * 2.0;
    x.hypot(py) < 0.2 + 0.44 * k.powf(1.6) + more || (x - 0.05 + 0.12 * (y + 0.5)).abs() < 0.075 + more / 2.0 && y > -0.98 && y < -0.4
}
/// Distance to a triangle standing upright, negative inside.
fn triangle(x: f32, y: f32, s: f32) -> f32 {
    polygon(x, y, [(0.0, -0.86 * s), (0.92 * s, 0.72 * s), (-0.92 * s, 0.72 * s)])
}
/// The same for any triangle, its corners clockwise.
fn polygon(x: f32, y: f32, q: [(f32, f32); 3]) -> f32 {
    let (mut d, mut inside) = (f32::MAX, true);
    for n in 0..3 {
        let ((ax, ay), (bx, by)) = (q[n], q[(n + 1) % 3]); let (ex, ey, wx, wy) = (bx - ax, by - ay, x - ax, y - ay);
        let h = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        d = d.min((wx - ex * h).hypot(wy - ey * h)); inside &= ex * wy - ey * wx >= 0.0;
    }
    if inside { -d } else { d }
}
/// Whether an icon covers a point; both axes run from -1 to 1.
fn inside(i: Icon, x: f32, y: f32) -> bool {
    let r = (x * x + y * y).sqrt();
    // All corners round: a smaller triangle with a wide, soft rim.
    let play = |x: f32, y: f32| polygon(x, y, [(-0.34, -0.5), (0.53, 0.0), (-0.34, 0.5)]) < 0.22;
    // Open circle with an arrow head at its upper end; mirrored for the way back.
    let turn = |x: f32| {
        let t = x.atan2(-y).rem_euclid(std::f32::consts::TAU); // clockwise from the top
        let ring = if t > 1.05 { (r - 0.7).abs() } else { (x - 0.7 * 1.05f32.sin()).hypot(y + 0.7 * 1.05f32.cos()) };
        ring < 0.095 || polygon(x, y, [(0.02, -0.9), (0.32, -0.7), (0.02, -0.5)]) < 0.09
    };
    match i {
        Icon::Play => play(x, y),
        Icon::Pause => edge(x.abs() - 0.35, y, 0.19, 0.7, 0.17) < 0.0,
        Icon::Next => play((x + 0.2) * 1.1, y * 1.1) || edge(x - 0.7, y, 0.12, 0.66, 0.12) < 0.0,
        Icon::Check => line(x, y, (-0.65, 0.05), (-0.18, 0.52)).min(line(x, y, (-0.18, 0.52), (0.7, -0.5))) < 0.12,
        Icon::Heart => { let (a, b) = (x * 1.35, -y * 1.35 + 0.12); (a * a + b * b - 1.0).powi(3) - a * a * b * b * b < 0.0 }
        Icon::Restart => turn(-x),
        Icon::Search => (((x + 0.18).powi(2) + (y + 0.18).powi(2)).sqrt() - 0.52).abs() < 0.1 || line(x, y, (0.24, 0.24), (0.76, 0.76)) < 0.11,
        Icon::Text => {
            let (bx, by) = ((x.abs() - 0.62).max(0.0), (y.abs() - 0.38).max(0.0)); let d = (bx * bx + by * by).sqrt();
            (d > 0.16 && d < 0.32) || line(x, y, (-0.5, 0.02), (0.1, 0.02)).min(line(x, y, (0.35, 0.02), (0.5, 0.02))).min(line(x, y, (-0.5, 0.32), (-0.3, 0.32))).min(line(x, y, (-0.05, 0.32), (0.5, 0.32))) < 0.07
        }
        Icon::Left => line(x, y, (0.3, -0.7), (-0.35, 0.0)).min(line(x, y, (-0.35, 0.0), (0.3, 0.7))) < 0.13,
        Icon::Right => inside(Icon::Left, -x, y),
        Icon::Picture | Icon::Wide => {
            let (w, h) = if i == Icon::Picture { (0.58, 0.82) } else { (0.88, 0.6) }; let edge = (x.abs() - w).max(y.abs() - h);
            (edge < 0.0 && edge > -0.15) || ((x - w * 0.35).powi(2) + (y + h * 0.4).powi(2) < 0.018) || (edge < 0.0 && y > h * 0.75 - (h * 0.8 - (x + w * 0.2).abs() * 1.1).max(0.0))
        }
        // A clapperboard: its bar is tilted and striped, the board shows what it is for.
        Icon::Film => {
            let e = edge(x, y - 0.28, 0.84, 0.52, 0.2); let (s, c) = (-11f32).to_radians().sin_cos(); let (px, py) = (x + 0.84, y + 0.32);
            let (u, v) = (px * c + py * s, py * c - px * s + 0.17);
            (e > -0.125 && e <= 0.0) || polygon(x, y, [(-0.12, 0.108), (0.204, 0.3), (-0.12, 0.492)]) < 0.05 || edge(u - 0.84, v, 0.84, 0.15, 0.09) <= 0.0 && !(0.3..0.44).contains(&(u + 0.55 * v).rem_euclid(0.56))
        }
        // Five points with round tips; one tenth of the star, mirrored around.
        Icon::Star => {
            let (y, part) = (y - 0.05, std::f32::consts::PI / 5.0); let t = ((x.atan2(-y) + part).rem_euclid(2.0 * part) - part).abs(); let r = x.hypot(y);
            polygon(r * t.sin(), -r * t.cos(), [(0.0, -0.8), (0.43 * part.sin(), -0.43 * part.cos()), (0.0, 0.0)]) < 0.13
        }
        // Two heads with shoulders, the one behind makes room.
        Icon::People => {
            let one = |g: f32| (x + 0.3).powi(2) + (y + 0.34).powi(2) < (0.3 + g).powi(2) || (y < 0.66 + g && ((x + 0.3) / (0.58 + g)).powi(2) + ((y - 0.66) / (0.6 + g)).powi(2) < 1.0);
            one(0.0) || !one(0.1) && ((x - 0.42).powi(2) + (y + 0.24).powi(2) < 0.06 || (y < 0.6 && ((x - 0.46) / 0.48).powi(2) + ((y - 0.6) / 0.5).powi(2) < 1.0))
        }
        // Three sliders.
        // A framed photograph: sun and two rounded hills, the nearer one keeps its distance.
        Icon::Photo => {
            let (bx, by) = (x.abs() - 0.62, y.abs() - 0.44); let edge = (bx.max(0.0).powi(2) + by.max(0.0).powi(2)).sqrt() + bx.max(by).min(0.0) - 0.24;
            let hill = |px: f32, py: f32, s: f32, rad: f32| { let l = s.hypot(1.0); let (a, b) = ((x - px).abs(), y - py - rad * l); (if a + s * b < 0.0 { a.hypot(b) } else { (a * s - b) / l }) < rad };
            (edge > -0.125 && edge <= 0.0) || edge < -0.2 && ((x + 0.36).hypot(y + 0.24) < 0.13 || hill(0.27, -0.2, 1.2, 0.11) || hill(-0.36, 0.13, 0.95, 0.1) && !hill(0.27, -0.4, 1.2, 0.11))
        }
        Icon::Tomato => { let part = |px: f32, w: f32, py: f32| ((x - px) / w).powi(2) + ((y - py) / 0.66).powi(2) < 1.0; (part(-0.36, 0.56, 0.2) || part(0.36, 0.56, 0.2) || part(0.0, 0.6, 0.24)) && !leaf(x, y, 0.09) }
        Icon::Leaf => leaf(x, y, 0.0),
        Icon::Splat => { let t = y.atan2(x); x.hypot(y) < 0.62 + 0.2 * (7.0 * t + 0.6).sin() + 0.1 * (3.0 * t + 1.3).sin() }
        Icon::Jelly => (triangle(x, y, 0.78) < 0.17 && triangle(x, y, 0.42) > 0.12) || triangle(x, y, 0.17) < 0.1,
        // Two arrows pulling the corners apart.
        Icon::Grow => { let (x, y) = if x > y { (x, -y) } else { (y, -x) }; line(x, y, (0.14, 0.14), (0.66, 0.66)).min(line(x, y, (0.26, 0.7), (0.7, 0.7))).min(line(x, y, (0.7, 0.26), (0.7, 0.7))) < 0.1 }
        Icon::Close => line(x, y, (-0.55, -0.55), (0.55, 0.55)).min(line(x, y, (-0.55, 0.55), (0.55, -0.55))) < 0.12,
        Icon::Plus => edge(x, y, 0.12, 0.7, 0.12) < 0.0 || edge(x, y, 0.7, 0.12, 0.12) < 0.0,
        // Cuff, hand, thumb.
        Icon::Lock => (x.abs() < 0.62 && y > -0.12 && y < 0.82 && !(x.abs() < 0.08 && y > 0.2 && y < 0.5)) || { let d = (x * x + (y + 0.3).powi(2)).sqrt(); y <= -0.3 && d > 0.3 && d < 0.46 } || (y > -0.3 && y <= -0.1 && x.abs() > 0.3 && x.abs() < 0.46),
        Icon::Info => (r > 0.74 && r < 0.9) || (x.abs() < 0.095 && y > -0.12 && y < 0.48) || x * x + (y + 0.38).powi(2) < 0.016,
        Icon::Tune => [(-0.55f32, 0.35f32), (0.0, -0.35), (0.55, 0.15)].iter().any(|(ly, kx)| (x.abs() < 0.85 && (y - ly).abs() < 0.07) || (x - kx).powi(2) + (y - ly).powi(2) < 0.04),
        // Eight teeth around a ring.
        Icon::Gear => { let t = y.atan2(x) * 8.0 / std::f32::consts::TAU; let near = (t - t.round()).abs(); r > 0.3 && r < 0.62 || (r >= 0.62 && r < 0.86 && near < 0.27 - (r - 0.62) * 0.3) }
        Icon::Mark => (-0.15..=0.0).contains(&ribbon(x, y)), Icon::Marked => ribbon(x, y) <= 0.0,
        Icon::Back10 => turn(-x), Icon::On30 => turn(x),
    }
}
/// How dense a soft disc is at a distance from its middle.
fn mild(r: f32) -> f32 { let t = ((1.0 - r) / 0.035).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Shrinks and blurs a picture into a small soft background.
pub fn blur(p: &Pixels) -> Pixels {
    const BW: i32 = 96; const BH: i32 = 54;
    let mut c: Vec<[f32; 3]> = (0..BW * BH).map(|i| {
        let (x, y) = (i % BW, i / BW);
        let (x0, x1, y0, y1) = (x * p.w / BW, ((x + 1) * p.w / BW).max(x * p.w / BW + 1), y * p.h / BH, ((y + 1) * p.h / BH).max(y * p.h / BH + 1));
        let mut s = [0f32; 3]; let mut n = 0f32;
        for yy in y0..y1.min(p.h) { for xx in x0..x1.min(p.w) { let v = p.data[(yy * p.w + xx) as usize]; for (k, s) in s.iter_mut().enumerate() { *s += ((v >> (16 - 8 * k)) & 255) as f32; } n += 1.0; } }
        s.map(|v| v / n.max(1.0))
    }).collect();
    for _ in 0..3 { for (dx, dy, rad) in [(1, 0, 6), (0, 1, 5)] {
        c = (0..BW * BH).map(|i| {
            let (x, y) = (i % BW, i / BW); let mut s = [0f32; 3];
            for d in -rad..=rad { let v = c[((y + d * dy).clamp(0, BH - 1) * BW + (x + d * dx).clamp(0, BW - 1)) as usize]; for k in 0..3 { s[k] += v[k]; } }
            s.map(|v| v / (2 * rad + 1) as f32)
        }).collect();
    } }
    Pixels { w: BW, h: BH, data: c.iter().map(|v| 0xff000000 | (v[0] as u32) << 16 | (v[1] as u32) << 8 | v[2] as u32).collect() }
}
/// Cuts one tile out of a sheet and rounds its corners.
pub fn crop(p: &Pixels, r: Rect, radius: f32) -> Option<Pixels> {
    if r.x < 0 || r.y < 0 || r.w <= 0 || r.h <= 0 || r.x + r.w > p.w || r.y + r.h > p.h { return None; }
    let mut data = Vec::with_capacity((r.w * r.h) as usize);
    for y in r.y..r.y + r.h { data.extend_from_slice(&p.data[(y * p.w + r.x) as usize..(y * p.w + r.x + r.w) as usize]); }
    let mut o = Pixels { w: r.w, h: r.h, data }; o.round(radius); Some(o)
}
/// Cuts a picture to the shape of a w*h card, tall pictures nearer their top, with corners of `radius` card pixels.
pub fn shape(p: Pixels, w: i32, h: i32, radius: f32) -> Option<Pixels> {
    let (cw, ch) = if p.w as i64 * h as i64 > p.h as i64 * w as i64 { ((p.h as i64 * w as i64 / h as i64) as i32, p.h) } else { (p.w, (p.w as i64 * h as i64 / w as i64) as i32) };
    crop(&p, Rect { x: (p.w - cw) / 2, y: (p.h - ch) / 4, w: cw, h: ch }, radius * cw as f32 / w as f32)
}
/// Fits a whole picture onto a dark w*h card.
pub fn fit_card(p: &Pixels, w: i32, h: i32, radius: f32) -> Option<Pixels> {
    if p.w < 1 || p.h < 1 { return None; }
    let k = ((w - 40) as f32 / p.w as f32).min((h - 40) as f32 / p.h as f32);
    let (pw, ph) = ((p.w as f32 * k).max(1.0), (p.h as f32 * k).max(1.0));
    let (x0, y0) = ((w as f32 - pw) / 2.0, (h as f32 - ph) / 2.0);
    let mut o = Pixels { w, h, data: (0..w * h).map(|n| {
        let (x, y) = (((n % w) as f32 - x0) / k, ((n / w) as f32 - y0) / k);
        let v = if x >= 0.0 && y >= 0.0 && (x as i32) < p.w && (y as i32) < p.h { p.data[(y as i32 * p.w + x as i32) as usize] } else { 0 };
        let a = v >> 24; let mix = |s: u32| (((v >> s) & 255) * a + 58 * (255 - a)) / 255;
        0xff000000 | mix(16) << 16 | mix(8) << 8 | mix(0)
    }).collect() };
    o.round(radius); Some(o)
}
impl Pixels {
    pub fn round(&mut self, radius: f32) {
        let (w, h, n) = (self.w, self.h, radius.ceil() as i32);
        if n <= 0 { return; }
        for y in (0..n.min(h)).chain((h - n).max(n.min(h))..h) { for x in (0..n.min(w)).chain((w - n).max(n.min(w))..w) {
            let p = &mut self.data[(y * w + x) as usize];
            let a = (*p >> 24) as f32 * corner(x, y, w, h, radius);
            *p = (*p & 0xffffff) | ((a as u32) << 24);
        } }
    }
}

/// Coverage (0..=1) of a pixel inside a w*h box with rounded corners.
pub fn corner(x: i32, y: i32, w: i32, h: i32, rad: f32) -> f32 {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let dx = (rad - px).max(px - (w as f32 - rad)).max(0.0);
    let dy = (rad - py).max(py - (h as f32 - rad)).max(0.0);
    (rad - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)
}

pub fn decode(sdl: &Sdl, img: &Img, bytes: &[u8], radius: f32) -> Option<Pixels> { unsafe {
    let s = (img.IMG_Load_RW)((sdl.SDL_RWFromConstMem)(bytes.as_ptr() as *const _, bytes.len() as i32), 1);
    if s.is_null() { return None; }
    let c = (sdl.SDL_ConvertSurfaceFormat)(s, ARGB, 0);
    (sdl.SDL_FreeSurface)(s);
    if c.is_null() { return None; }
    let (w, h, pitch) = ((*c).w, (*c).h, (*c).pitch as usize);
    let mut data = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let line = std::slice::from_raw_parts((*c).pixels.add(y as usize * pitch) as *const u32, w as usize);
        data.extend_from_slice(line);
    }
    (sdl.SDL_FreeSurface)(c);
    let mut p = Pixels { w, h, data }; p.round(radius);
    Some(p)
} }

/// Letters outside the Latin blocks our font covers.
fn foreign(s: &str) -> bool { s.chars().any(|c| !matches!(c as u32, 0..=0x24f | 0x1e00..=0x1eff | 0x2000..=0x20cf | 0x2122 | 0x2212)) }

impl Gfx {
    pub fn new(sdl: &'static Sdl, ttf: Ttf, r: P) -> Self { unsafe {
        (ttf.TTF_Init)();
        let none = Tex { t: std::ptr::null_mut(), w: 0, h: 0 };
        let mut g = Gfx { sdl, ttf, r, fonts: HashMap::new(), text: HashMap::new(), cut: HashMap::new(), frame: 0, fade_x: none, fade_y: none, disc: none, mild: none, soft: none, icons: HashMap::new(), ox: 0.0, oy: 0.0, slide: 0.0, dim: 1.0, zoom: (0.0, 0.0, 1.0), kept: [none; 2], last: 0, target: std::ptr::null_mut(), frost: Default::default() };
        let ease = |i: i32| { let t = i as f32 / 255.0; ((t * t * (3.0 - 2.0 * t)) * 255.0) as u32 };
        g.fade_x = g.upload(&Pixels { w: 256, h: 1, data: (0..256).map(|i| (ease(255 - i) << 24) | 0xffffff).collect() });
        g.fade_y = g.upload(&Pixels { w: 1, h: 256, data: (0..256).map(|i| (ease(i) << 24) | 0xffffff).collect() });
        g.disc = g.upload(&Pixels { w: 128, h: 128, data: (0..128 * 128).map(|i| ((corner(i % 128, i / 128, 128, 128, 64.0) * 255.0) as u32) << 24 | 0xffffff).collect() });
        // A disc with a smooth edge, about two pixels wide on a button.
        g.mild = g.upload(&Pixels { w: 192, h: 192, data: (0..192 * 192).map(|i| { let r = ((i % 192) as f32 - 95.5).hypot((i / 192) as f32 - 95.5) / 96.0; ((mild(r) * 255.0) as u32) << 24 | 0xffffff }).collect() });
        // Shadow of a rounded box: 60 pixels of falloff around a core.
        g.soft = g.upload(&Pixels { w: 160, h: 160, data: (0..160 * 160).map(|i| {
            let (x, y) = ((i % 160) as f32 + 0.5, (i / 160) as f32 + 0.5);
            let (dx, dy) = ((76.0 - x).max(x - 84.0).max(0.0), (76.0 - y).max(y - 84.0).max(0.0));
            let t = (1.0 - (dx * dx + dy * dy).sqrt() / 76.0).clamp(0.0, 1.0);
            (((t * t * (3.0 - 2.0 * t)) * 255.0) as u32) << 24
        }).collect() });
        g
    } }
    pub fn upload(&self, p: &Pixels) -> Tex { unsafe {
        let t = (self.sdl.SDL_CreateTexture)(self.r, ARGB, 0, p.w, p.h);
        (self.sdl.SDL_UpdateTexture)(t, std::ptr::null(), p.data.as_ptr() as *const _, p.w * 4);
        (self.sdl.SDL_SetTextureBlendMode)(t, 1);
        Tex { t, w: p.w, h: p.h }
    } }
    pub fn free(&self, t: Tex) { unsafe { (self.sdl.SDL_DestroyTexture)(t.t) } }

    pub fn clear(&mut self, alpha: u8) { unsafe {
        for t in [self.fade_x, self.fade_y] { (self.sdl.SDL_SetTextureColorMod)(t.t, bg().r, bg().g, bg().b); }
        self.frame += 1; (self.ox, self.oy, self.slide, self.dim, self.zoom) = (0.0, 0.0, 0.0, 1.0, (0.0, 0.0, 1.0));
        if self.text.len() > 250 {
            let (f, sdl) = (self.frame, self.sdl);
            self.text.retain(|_, (t, used)| { let keep = *used + 2 > f; if !keep { (sdl.SDL_DestroyTexture)(t.t); } keep });
        }
        self.frost.ready.set(false); self.wipe(alpha);
    } }
    pub fn wipe(&self, alpha: u8) { unsafe {
        if alpha == 0 { (self.sdl.SDL_SetRenderDrawColor)(self.r, 0, 0, 0, 0); } else { (self.sdl.SDL_SetRenderDrawColor)(self.r, bg().r, bg().g, bg().b, alpha); }
        (self.sdl.SDL_SetRenderDrawBlendMode)(self.r, 0);
        (self.sdl.SDL_RenderClear)(self.r);
        (self.sdl.SDL_SetRenderDrawBlendMode)(self.r, 1);
    } }
    /// A picture that can be drawn on.
    pub fn canvas(&self, w: i32, h: i32) -> Option<Tex> { unsafe {
        let t = (self.sdl.SDL_CreateTexture)(self.r, ARGB, 2, w, h); if t.is_null() { return None; } (self.sdl.SDL_SetTextureBlendMode)(t, 1); Some(Tex { t, w, h })
    } }
    /// A picture over a whole canvas or the screen, in place of what was there.
    pub fn whole(&self, t: Tex, size: (i32, i32)) { unsafe {
        (self.sdl.SDL_SetTextureBlendMode)(t.t, 0); self.alpha(t, 1.0); (self.sdl.SDL_RenderCopyF)(self.r, t.t, std::ptr::null(), &FRect { x: 0.0, y: 0.0, w: size.0 as f32, h: size.1 as f32 }); (self.sdl.SDL_SetTextureBlendMode)(t.t, 1);
    } }
    /// Pieces of a picture, laid down with a way of blending of their own.
    pub fn under(&self, t: Tex, blend: i32, f: impl FnOnce(&dyn Fn(Rect, [f32; 4]))) { unsafe {
        (self.sdl.SDL_SetTextureBlendMode)(t.t, blend); (self.sdl.SDL_SetTextureAlphaMod)(t.t, 255);
        f(&|s, d| { (self.sdl.SDL_RenderCopyF)(self.r, t.t, &s, &FRect { x: d[0], y: d[1], w: d[2], h: d[3] }); }); (self.sdl.SDL_SetTextureBlendMode)(t.t, 1);
    } }
    /// A square picture of corners around a box.
    pub fn edge(&self, t: Tex, d: Rect, radius: i32, a: f32) { self.alpha(t, a); self.nine(t, d, radius, radius); }
    /// What is drawn from here to `keep_end` becomes a picture instead of going on screen. False if the TV cannot do it.
    pub fn keep_begin(&mut self) -> bool { unsafe {
        let n = 1 - self.last;
        if self.kept[n].t.is_null() { let Some(t) = self.canvas(W, H) else { return false }; self.kept[n] = t; }
        if (self.sdl.SDL_SetRenderTarget)(self.r, self.kept[n].t) != 0 { return false; } self.target = self.kept[n].t; self.clear(255); true
    } }
    pub fn keep_end(&mut self) { self.target = std::ptr::null_mut(); unsafe { (self.sdl.SDL_SetRenderTarget)(self.r, std::ptr::null_mut()); } self.last = 1 - self.last; }
    /// The kept picture over everything.
    pub fn kept(&mut self, a: f32) { (self.ox, self.oy, self.slide, self.dim) = (0.0, 0.0, 0.0, 1.0); let t = self.kept[self.last]; if !t.t.is_null() { self.tex(t, Rect { x: 0, y: 0, w: W, h: H }, a); } }
    pub fn present(&self) { unsafe { (self.sdl.SDL_RenderPresent)(self.r) } }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, c: Color) { unsafe {
        // Another screen covers the page: its soft picture no longer fits.
        if (w, h) == (W, H) && c.a >= 240 { self.frost.ready.set(false); }
        (self.sdl.SDL_SetRenderDrawColor)(self.r, c.r, c.g, c.b, c.a);
        (self.sdl.SDL_RenderFillRect)(self.r, &Rect { x, y, w, h });
    } }
    /// Scales what follows around the middle of a box; 1 ends it.
    pub fn zoom(&mut self, d: Rect, k: f32) { self.zoom = (d.x as f32 + d.w as f32 / 2.0, d.y as f32 + d.h as f32 / 2.0, k); }
    /// Whole pixels become fractions here, so that slow movements do not step.
    pub fn map(&self, d: Rect) -> FRect {
        let (cx, cy, k) = self.zoom;
        let (x, y) = (|v: i32| (v as f32 - cx) * k + cx + self.ox + self.slide, |v: i32| (v as f32 - cy) * k + cy + self.oy);
        FRect { x: x(d.x), y: y(d.y), w: x(d.x + d.w) - x(d.x), h: y(d.y + d.h) - y(d.y) }
    }
    fn alpha(&self, t: Tex, a: f32) { unsafe { (self.sdl.SDL_SetTextureAlphaMod)(t.t, ((a * self.dim).clamp(0.0, 1.0) * 255.0) as u8); } }
    pub fn tex(&self, t: Tex, dst: Rect, alpha: f32) { unsafe {
        self.alpha(t, alpha);
        (self.sdl.SDL_RenderCopyF)(self.r, t.t, std::ptr::null(), &self.map(dst));
    } }
    /// A white texture in some colour.
    pub fn stain(&self, t: Tex, d: Rect, c: Color) { unsafe { (self.sdl.SDL_SetTextureColorMod)(t.t, c.r, c.g, c.b); } self.tex(t, d, c.a as f32 / 255.0); }
    /// Limits drawing to a box; `None` lifts it.
    pub fn clip(&self, d: Option<Rect>) { unsafe { (self.sdl.SDL_RenderSetClipRect)(self.r, d.as_ref().map_or(std::ptr::null(), |d| d)); } }
    pub fn fade_right_from(&self, x: i32, w: i32, a: f32) { self.tex(self.fade_x, Rect { x, y: 0, w, h: H }, a) }
    pub fn fade_down(&self, y: i32, h: i32, a: f32) { self.tex(self.fade_y, Rect { x: 0, y, w: W, h }, a) }
    /// Darkens the upper edge, behind the tab bar.
    pub fn tex_flip(&self, h: i32, a: f32) { unsafe {
        (self.sdl.SDL_SetTextureAlphaMod)(self.fade_y.t, (a.clamp(0.0, 1.0) * 255.0) as u8);
        (self.sdl.SDL_RenderCopyEx)(self.r, self.fade_y.t, std::ptr::null(), &Rect { x: 0, y: 0, w: W, h }, 0.0, std::ptr::null(), 2);
    } }
    /// Stretches a square texture over a box, keeping corners of `edge` pixels.
    fn nine(&self, t: Tex, d: Rect, edge: i32, src: i32) { unsafe {
        let (e, s) = (edge.min(d.w / 2).min(d.h / 2), src);
        let (dx, dy) = ([(d.x, e), (d.x + e, d.w - 2 * e), (d.x + d.w - e, e)], [(d.y, e), (d.y + e, d.h - 2 * e), (d.y + d.h - e, e)]);
        let sx = [(0, s), (s, (t.w - 2 * s).max(1)), (t.w - s, s)];
        for (c, y) in dy.iter().enumerate() { for (r, x) in dx.iter().enumerate() {
            if x.1 <= 0 || y.1 <= 0 { continue; }
            let fix = |(p, l): (i32, i32)| if l == 1 { (p.min(t.w - 1), 1) } else { (p, l) };
            let (a, b) = (fix(sx[r]), fix(sx[c]));
            (self.sdl.SDL_RenderCopyF)(self.r, t.t, &Rect { x: a.0, y: b.0, w: a.1, h: b.1 }, &self.map(Rect { x: x.0, y: y.0, w: x.1, h: y.1 }));
        } }
    } }
    /// Filled box with round corners.
    pub fn round(&self, d: Rect, radius: i32, c: Color) {
        unsafe { (self.sdl.SDL_SetTextureColorMod)(self.disc.t, c.r, c.g, c.b); }
        self.alpha(self.disc, c.a as f32 / 255.0);
        self.nine(self.disc, d, radius, 63);
    }
    /// A disc with a clear but smooth edge, for buttons that lie on a film. It looks as large as `d`.
    pub fn mild(&self, d: Rect, c: Color) {
        unsafe { (self.sdl.SDL_SetTextureColorMod)(self.mild.t, c.r, c.g, c.b); }
        let more = (d.w as f32 * 0.008).round() as i32; self.tex(self.mild, Rect { x: d.x - more, y: d.y - more, w: d.w + 2 * more, h: d.h + 2 * more }, c.a as f32 / 255.0);
    }
    /// Cuts a box with round corners out of everything drawn so far: the film behind the window shows through, faintly with a small `a`.
    pub fn punch(&self, d: Rect, radius: i32, a: f32) { unsafe {
        // Keeps of what is there only the part the texture does not cover (SDL_ComposeCustomBlendMode: 0, 1 - source alpha, added).
        const HOLE: i32 = 1 | 1 << 4 | 6 << 8 | 1 << 16 | 1 << 20 | 6 << 24;
        if (self.sdl.SDL_SetTextureBlendMode)(self.disc.t, HOLE) == 0 && (radius > 0 || a < 1.0) {
            self.alpha(self.disc, a); self.nine(self.disc, d, radius, 63);
        } else if a > 0.5 {
            (self.sdl.SDL_SetRenderDrawBlendMode)(self.r, 0); self.rect(d.x, d.y, d.w, d.h, shade(0)); (self.sdl.SDL_SetRenderDrawBlendMode)(self.r, 1);
        }
        (self.sdl.SDL_SetTextureBlendMode)(self.disc.t, 1);
    } }
    /// Soft shadow below a box.
    pub fn shadow(&self, d: Rect, a: f32) {
        self.alpha(self.soft, a.clamp(0.0, 1.0));
        self.nine(self.soft, Rect { x: d.x - 44, y: d.y - 26, w: d.w + 88, h: d.h + 88 }, 76, 76);
    }
    /// Icon centred on a point.
    pub fn icon(&mut self, i: Icon, x: i32, y: i32, size: i32, c: Color) { self.icon_turned(i, x, y, size, c, 0.0); }
    /// The same, turned clockwise by some radians.
    pub fn icon_turned(&mut self, i: Icon, x: i32, y: i32, size: i32, c: Color, turn: f32) {
        let t = match self.icons.get(&i) { Some(t) => *t, None => {
            let t = self.upload(&Pixels { w: 64, h: 64, data: (0..64 * 64).map(|n| {
                let hit = (0..16).filter(|k| inside(i, ((n % 64) as f32 + (k % 4) as f32 * 0.25 + 0.125) / 32.0 - 1.0, ((n / 64) as f32 + (k / 4) as f32 * 0.25 + 0.125) / 32.0 - 1.0)).count() as u32;
                (hit * 255 / 16) << 24 | 0xffffff
            }).collect() });
            self.icons.insert(i, t); t
        } };
        unsafe { (self.sdl.SDL_SetTextureColorMod)(t.t, c.r, c.g, c.b); }
        let d = Rect { x: x - size / 2, y: y - size / 2, w: size, h: size }; let a = c.a as f32 / 255.0;
        if turn == 0.0 { return self.tex(t, d, a); }
        self.alpha(t, a); unsafe { (self.sdl.SDL_RenderCopyEx)(self.r, t.t, std::ptr::null(), &d, turn.to_degrees() as f64, std::ptr::null(), 0); }
    }

    /// Inter from our own binary; LG's font for the rare letters it lacks.
    fn font(&mut self, size: i32, bold: bool, plain: bool) -> P {
        const INTER: [&[u8]; 3] = [include_bytes!("../fonts/regular.ttf"), include_bytes!("../fonts/semibold.ttf"), include_bytes!("../fonts/bold.ttf")];
        let (ttf, sdl) = (&self.ttf, self.sdl);
        *self.fonts.entry((size, bold, plain)).or_insert_with(|| unsafe {
            if !plain {
                let b = INTER[if !bold { 0 } else if size < 44 { 1 } else { 2 }];
                let f = (ttf.TTF_OpenFontRW)((sdl.SDL_RWFromConstMem)(b.as_ptr() as *const _, b.len() as i32), 1, size);
                if !f.is_null() { return f; }
            }
            for n in [if bold { "LG_Smart_UI-Bold.ttf" } else { "LG_Smart_UI-Regular.ttf" }, "DroidSans.ttf"] {
                let f = (ttf.TTF_OpenFont)(cstr(&format!("/usr/share/fonts/{n}")).as_ptr(), size);
                if !f.is_null() { return f; }
            }
            crate::log!("font size {size} missing"); std::ptr::null_mut()
        })
    }
    /// Shortens text to a width with an ellipsis.
    pub fn cut(&mut self, s: &str, size: i32, bold: bool, width: i32) -> String {
        let key = (s.to_string(), size, bold, width);
        if let Some(c) = self.cut.get(&key) { return c.clone(); }
        let font = self.font(size, bold, foreign(s));
        let wide = |t: &str| { let mut w = 0; unsafe { (self.ttf.TTF_SizeUTF8)(font, cstr(t).as_ptr(), &mut w, std::ptr::null_mut()); } w > width };
        let mut out = s.to_string();
        if !font.is_null() && wide(&out) {
            let c: Vec<char> = s.chars().collect();
            let (mut lo, mut hi) = (0, c.len());
            let make = |n: usize| c[..n].iter().collect::<String>().trim_end().to_string() + "…";
            while lo < hi { let m = (lo + hi).div_ceil(2); if wide(&make(m)) { hi = m - 1; } else { lo = m; } }
            out = make(lo);
        }
        if self.cut.len() > 2000 { self.cut.clear(); }
        self.cut.insert(key, out.clone()); out
    }
    /// Text texture; `wrap` > 0 breaks lines at that width.
    pub fn label(&mut self, s: &str, size: i32, bold: bool, wrap: i32) -> Option<Tex> {
        if s.is_empty() { return None; }
        let key = (s.to_string(), size, bold, wrap);
        let f = self.frame;
        if let Some(e) = self.text.get_mut(&key) { e.1 = f; return Some(e.0); }
        let font = self.font(size, bold, foreign(s));
        if font.is_null() { return None; }
        let c = Color { r: 255, g: 255, b: 255, a: 255 };
        let t = unsafe {
            let cs = cstr(s);
            let sf = if wrap > 0 { (self.ttf.TTF_RenderUTF8_Blended_Wrapped)(font, cs.as_ptr(), c, wrap as u32) } else { (self.ttf.TTF_RenderUTF8_Blended)(font, cs.as_ptr(), c) };
            if sf.is_null() { return None; }
            let t = Tex { t: (self.sdl.SDL_CreateTextureFromSurface)(self.r, sf), w: (*sf).w, h: (*sf).h };
            (self.sdl.SDL_FreeSurface)(sf); t
        };
        self.text.insert(key, (t, f));
        Some(t)
    }
    /// Draws text and returns its width. `align`: 0 left, 1 centre, 2 right.
    pub fn print(&mut self, s: &str, x: i32, y: i32, size: i32, bold: bool, c: Color, align: i32) -> i32 {
        let Some(t) = self.label(s, size, bold, 0) else { return 0 };
        unsafe { (self.sdl.SDL_SetTextureColorMod)(t.t, c.r, c.g, c.b); }
        self.tex(t, Rect { x: x - t.w * align / 2, y, w: t.w, h: t.h }, c.a as f32 / 255.0);
        t.w
    }
    /// Text that lies on a film: a fine dark edge keeps it readable on bright pictures.
    pub fn print_over(&mut self, s: &str, x: i32, y: i32, size: i32, bold: bool, c: Color, align: i32) -> i32 {
        for (dx, dy, k) in [(0, 2, 5), (1, 1, 4), (-1, 1, 4)] { self.print(s, x + dx, y + dy, size, bold, shade((c.a as u32 * k / 10) as u8), align); }
        self.print(s, x, y, size, bold, c, align)
    }
    /// Wrapped text in full; returns its height. Without a colour it only measures.
    pub fn block(&mut self, s: &str, x: i32, y: i32, size: i32, width: i32, c: Option<Color>) -> i32 {
        let Some(t) = self.label(s, size, false, width) else { return 0 };
        if let Some(c) = c { unsafe { (self.sdl.SDL_SetTextureColorMod)(t.t, c.r, c.g, c.b); } self.tex(t, Rect { x, y, w: t.w, h: t.h }, c.a as f32 / 255.0); }
        t.h
    }
    /// Wrapped text, cut after `max_h` pixels.
    pub fn paragraph(&mut self, s: &str, x: i32, y: i32, size: i32, width: i32, max_h: i32, c: Color) {
        let Some(t) = self.label(s, size, false, width) else { return };
        let line = unsafe { (self.ttf.TTF_FontLineSkip)(self.font(size, false, foreign(s))) }.max(1);
        // Whole lines only. How far wrapped lines are apart depends on the version of SDL_ttf.
        // The one on the TV makes room for the font's height + 2 per line but draws them only that height apart.
        let (wide, one) = self.label("Ag", size, false, 0).map_or((40, line), |x| (x.w, x.h));
        let room = self.label("Ag Ag", size, false, wide + 4).map_or(line, |x| x.h - one);
        let pitch = if room == one + 2 { one } else { line };
        let h = t.h.min(((max_h - one) / pitch).max(0) * pitch + one);
        unsafe {
            (self.sdl.SDL_SetTextureColorMod)(t.t, c.r, c.g, c.b);
            self.alpha(t, c.a as f32 / 255.0);
            (self.sdl.SDL_RenderCopyF)(self.r, t.t, &Rect { x: 0, y: 0, w: t.w, h }, &self.map(Rect { x, y, w: t.w, h }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn small_pictures() {
        let p = Pixels { w: 200, h: 100, data: (0..20000).map(|i| if i % 200 < 100 { 0xffff0000 } else { 0xff0000ff }).collect() };
        let b = blur(&p); let at = |x: i32| b.data[(27 * b.w + x) as usize];
        assert_eq!((b.w, b.h, at(2), at(93)), (96, 54, 0xffff0000, 0xff0000ff)); assert!(at(48) & 0xff > 40 && (at(48) >> 16) & 0xff > 40);
        let c = crop(&p, Rect { x: 100, y: 0, w: 100, h: 100 }, 10.0).unwrap(); assert_eq!((c.data[0] >> 24, c.data[5050]), (0, 0xff0000ff));
        assert!(crop(&p, Rect { x: 150, y: 0, w: 100, h: 100 }, 0.0).is_none());
        let s = shape(Pixels { w: 200, h: 300, data: vec![0xffffffff; 60000] }, 100, 100, 50.0).unwrap(); assert_eq!((s.w, s.h, s.data[0] >> 24, s.data[20100]), (200, 200, 0, 0xffffffff));
        let f = fit_card(&Pixels { w: 10, h: 10, data: vec![0xffffffff; 100] }, 140, 80, 4.0).unwrap(); assert_eq!((f.data[40 * 140 + 70], f.data[40 * 140 + 10]), (0xffffffff, 0xff3a3a3a));
        assert!(!foreign("Zürich – „Łódź“ …") && foreign("東京"));
    }
    #[test] fn icons_are_visible() { for i in [Icon::Play, Icon::Pause, Icon::Next, Icon::Check, Icon::Heart, Icon::Restart, Icon::Search, Icon::Text, Icon::Left, Icon::Right, Icon::Back10, Icon::On30, Icon::Picture, Icon::Wide, Icon::Tune, Icon::Gear, Icon::Info, Icon::Lock, Icon::Plus, Icon::Grow, Icon::Close, Icon::Photo, Icon::Tomato, Icon::Leaf, Icon::Splat, Icon::Jelly, Icon::Star, Icon::Mark, Icon::Marked] {
        let n = (0..1600).filter(|n| inside(i, (n % 40) as f32 / 20.0 - 0.975, (n / 40) as f32 / 20.0 - 0.975)).count(); assert!(n > 80 && n < 1200, "{i:?} {n}"); } }
    #[test] fn soft_discs_fade_out() { assert!(mild(0.0) == 1.0 && mild(0.8) == 1.0 && mild(1.0) == 0.0); assert!((mild(1.0 / 1.016) - 0.5).abs() < 0.1); }
    #[test] fn corners_are_round() {
        assert_eq!(corner(0, 0, 100, 100, 20.0), 0.0);
        assert_eq!(corner(99, 99, 100, 100, 20.0), 0.0);
        assert_eq!(corner(50, 0, 100, 100, 20.0), 1.0);
        assert_eq!(corner(50, 50, 100, 100, 20.0), 1.0);
    }
}
