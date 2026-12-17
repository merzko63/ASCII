use font8x8::UnicodeFonts;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

const BG: u32 = 0x00030205;

const FONT_SCALE: usize = 2;
const S: usize = 3;

const CHAR_SETS: [&[char]; 10] = [
    &[' '],
    &['.', ','],
    &[':', ';', '\''],
    &['-', '~', '='],
    &['+', 'i', 'l', '!'],
    &['(', ')', '[', ']', '{', '}'],
    &['x', 'z', 's', 'c', '/', '\\'],
    &['0', 'o', 'e', 'a', '<', '>'],
    &['%', '$', '&', '8', '?'],
    &['#', '@', 'W', 'M'],
];

const STEM_COL: [u32; 4] = [0x447D2B, 0x579C36, 0x3B6C23, 0x68AD42];
const LEAF_COL: [[u32; 2]; 4] = [
    [0x153E19, 0x3F8C32],
    [0x1B4820, 0x4EA43C],
    [0x113214, 0x307527],
    [0x225829, 0x66BE4F],
];

const PHI_ANGLE: f32 = 2.399963229728653;
const HU: f32 = 1.36;

fn clamp(v: f32, a: f32, b: f32) -> f32 { v.max(a).min(b) }
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn eo(x: f32) -> f32 { let x = clamp(x, 0.0, 1.0); 1.0 - (1.0 - x).powi(3) }
fn eb(x: f32) -> f32 {
    let x = clamp(x, 0.0, 1.0);
    if x <= 0.0 { return 0.0; }
    if x >= 1.0 { return 1.0; }
    let c1 = 1.45;
    let c3 = c1 + 1.0;
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

fn mulberry32(mut a: u32) -> impl FnMut() -> f32 {
    move || {
        a = a.wrapping_add(0x6D2B79F5);
        let mut t = a;
        t = (t ^ (t >> 15)).wrapping_mul(1 | t);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as u32 as f32) / 4294967296.0
    }
}

fn hash32(n: u32) -> u32 {
    let mut n = n;
    n = (n ^ (n >> 16)).wrapping_mul(0x45d9f3b);
    n = (n ^ (n >> 16)).wrapping_mul(0x45d9f3b);
    n ^ (n >> 16)
}

fn lerp_col(a: u32, b: u32, t: f32) -> u32 {
    let ar = ((a >> 16) & 0xFF) as f32;
    let ag = ((a >> 8) & 0xFF) as f32;
    let ab = (a & 0xFF) as f32;
    let br = ((b >> 16) & 0xFF) as f32;
    let bg = ((b >> 8) & 0xFF) as f32;
    let bb = (b & 0xFF) as f32;
    let r = (ar + (br - ar) * t) as u32;
    let g = (ag + (bg - ag) * t) as u32;
    let b2 = (ab + (bb - ab) * t) as u32;
    (r << 16) | (g << 8) | b2
}

fn box_blur(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: i32) {
    let r = r as usize;
    if r == 0 { dst.copy_from_slice(src); return; }
    let mut tmp = vec![0f32; w * h];
    for y in 0..h {
        let mut sum = 0f32;
        let mut count = 0usize;
        for x in 0..w + r {
            if x < w { sum += src[y * w + x]; count += 1; }
            if x >= r * 2 + 1 { sum -= src[y * w + x - r * 2 - 1]; count -= 1; }
            if x >= r {
                tmp[y * w + x - r] = sum / count.max(1) as f32;
            }
        }
    }
    for x in 0..w {
        let mut sum = 0f32;
        let mut count = 0usize;
        for y in 0..h + r {
            if y < h { sum += tmp[y * w + x]; count += 1; }
            if y >= r * 2 + 1 { sum -= tmp[(y - r * 2 - 1) * w + x]; count -= 1; }
            if y >= r {
                dst[(y - r) * w + x] = sum / count.max(1) as f32;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct V2 { x: f32, y: f32 }
impl V2 {
    fn new(x: f32, y: f32) -> Self { V2 { x, y } }
    fn add(self, o: V2) -> V2 { V2::new(self.x + o.x, self.y + o.y) }
    fn sub(self, o: V2) -> V2 { V2::new(self.x - o.x, self.y - o.y) }
    fn mul(self, k: f32) -> V2 { V2::new(self.x * k, self.y * k) }
    fn len(self) -> f32 { (self.x * self.x + self.y * self.y).sqrt() }
    fn lerp(self, o: V2, t: f32) -> V2 { self.add(o.sub(self).mul(t)) }
    fn rot(self, a: f32) -> V2 { V2::new(self.x * a.cos() - self.y * a.sin(), self.x * a.sin() + self.y * a.cos()) }
}

#[derive(Clone)]
struct Flower {
    kind: u8,
    x: f32, y: f32,
    r: f32, rot: f32, sq: f32, d: f32, ph: f32,
    bx: f32, by: f32, cx: f32, cy: f32, hx: f32, hy: f32,
    bow: f32, a0: f32,
    stem_col: u32, stem_w: f32,
    c: [u32; 3],
    spread: f32, sw: f32,
}

impl Flower {
    fn new(kind: u8, x: f32, y: f32, r: f32, d: f32, by: f32, bx: f32, seed: u32) -> Self {
        let mut rnd = mulberry32(seed);
        Flower {
            kind, x, y, r,
            rot: 0.0, sq: 1.0, d,
            ph: rnd() * 6.28,
            bx, by,
            cx: lerp(bx, x, 0.28) + (rnd() - 0.5) * 0.08,
            cy: lerp(by, y, 0.62),
            hx: x, hy: y,
            bow: (rnd() - 0.5) * 0.08,
            a0: rnd(),
            stem_col: STEM_COL[(rnd() * 4.0) as usize % 4],
            stem_w: 0.0085 + rnd() * 0.0025,
            c: [0, 0, 0], spread: 0.22, sw: 0.0,
        }
    }
}

fn bez(f: &Flower, t: f32) -> V2 {
    let u = 1.0 - t;
    V2::new(
        u * u * f.bx + 2.0 * u * t * f.cx + t * t * f.hx,
        u * u * f.by + 2.0 * u * t * f.cy + t * t * f.hy,
    )
}

struct Leaf {
    si: usize, tt: f32, side: f32, ang: f32,
    len: f32, wid: f32, ph: f32, front: bool,
    c: [u32; 2], d: f32,
}

struct Bouquet {
    flowers: Vec<Flower>,
    head_order: Vec<usize>,
    leaves: Vec<Leaf>,
}

fn build_bouquet(_seed: u32, hu: f32) -> Bouquet {
    let base_by = hu + 0.01;
    let mut flowers = Vec::new();

    let mut f = Flower::new(0, 0.48, hu * 0.12, 0.040, 0.76, base_by, 0.49, 101);
    f.rot = 0.03; f.c = [0x78350F, 0xD97706, 0xFEF08A]; f.spread = 0.22; flowers.push(f);
    let mut f = Flower::new(0, 0.36, hu * 0.17, 0.036, 0.78, base_by, 0.48, 102);
    f.rot = -0.15; f.c = [0x1E3A8A, 0x3B82F6, 0x93C5FD]; f.spread = 0.20; flowers.push(f);
    let mut f = Flower::new(0, 0.63, hu * 0.18, 0.035, 0.72, base_by, 0.51, 103);
    f.rot = 0.20; f.c = [0x7F1D1D, 0xEF4444, 0xFCA5A5]; f.spread = 0.22; flowers.push(f);

    let mut f = Flower::new(4, 0.14, hu * 0.22, 0.065, 0.62, base_by, 0.46, 201);
    f.rot = -0.35; f.c = [0x3B0764, 0x9333EA, 0xF5D0FE]; flowers.push(f);
    let mut f = Flower::new(4, 0.85, hu * 0.24, 0.065, 0.60, base_by, 0.54, 202);
    f.rot = 0.35; f.c = [0x3B0764, 0x9333EA, 0xF5D0FE]; flowers.push(f);

    let mut f = Flower::new(1, 0.29, hu * 0.30, 0.098, 0.52, base_by, 0.47, 301);
    f.rot = -0.16; f.c = [0x0C1B3F, 0x2563EB, 0x60A5FA]; flowers.push(f);
    let mut f = Flower::new(1, 0.19, hu * 0.44, 0.112, 0.36, base_by, 0.46, 302);
    f.rot = -0.28; f.c = [0x0F172A, 0x2563EB, 0x38BDF8]; flowers.push(f);

    let mut f = Flower::new(2, 0.68, hu * 0.32, 0.168, 0.44, base_by, 0.53, 401);
    f.rot = 0.20; f.c = [0x9A3412, 0xF59E0B, 0xFEF08A]; flowers.push(f);
    let mut f = Flower::new(2, 0.46, hu * 0.45, 0.210, 0.28, base_by, 0.49, 402);
    f.rot = -0.04; f.c = [0x9A3412, 0xF59E0B, 0xFEF08A]; flowers.push(f);

    let mut f = Flower::new(3, 0.71, hu * 0.58, 0.138, 0.20, base_by, 0.52, 501);
    f.rot = 0.18; f.c = [0x450A0A, 0xDC2626, 0xF87171]; flowers.push(f);

    let mut f = Flower::new(5, 0.23, hu * 0.61, 0.090, 0.16, base_by, 0.47, 601);
    f.rot = -0.22; f.c = [0x475569, 0xDCE6FF, 0xEEF3FF]; flowers.push(f);
    let mut f = Flower::new(5, 0.43, hu * 0.66, 0.084, 0.10, base_by, 0.49, 602);
    f.rot = 0.04; f.c = [0x475569, 0xDCE6FF, 0xEEF3FF]; flowers.push(f);
    let mut f = Flower::new(5, 0.58, hu * 0.68, 0.078, 0.12, base_by, 0.51, 603);
    f.rot = 0.16; f.c = [0x475569, 0xDCE6FF, 0xEEF3FF]; flowers.push(f);

    let mut head_order: Vec<usize> = (0..flowers.len()).collect();
    head_order.sort_by(|&a, &b| flowers[a].y.partial_cmp(&flowers[b].y).unwrap());

    let leaves = vec![
        Leaf { si: 7, tt: 0.32, side: -1.0, ang: 0.85, len: 0.23, wid: 0.054, ph: 1.1, front: false, c: LEAF_COL[0], d: 0.25 },
        Leaf { si: 8, tt: 0.34, side: 1.0, ang: 0.88, len: 0.24, wid: 0.054, ph: 2.3, front: false, c: LEAF_COL[1], d: 0.30 },
        Leaf { si: 6, tt: 0.44, side: -1.0, ang: 0.72, len: 0.19, wid: 0.044, ph: 3.5, front: true, c: LEAF_COL[2], d: 0.38 },
        Leaf { si: 9, tt: 0.42, side: 1.0, ang: 0.76, len: 0.20, wid: 0.044, ph: 4.7, front: true, c: LEAF_COL[3], d: 0.22 },
        Leaf { si: 0, tt: 0.48, side: -1.0, ang: 0.50, len: 0.09, wid: 0.020, ph: 1.5, front: false, c: LEAF_COL[1], d: 0.65 },
        Leaf { si: 0, tt: 0.62, side: 1.0, ang: 0.55, len: 0.08, wid: 0.018, ph: 2.7, front: true, c: LEAF_COL[2], d: 0.70 },
        Leaf { si: 1, tt: 0.55, side: -1.0, ang: 0.45, len: 0.08, wid: 0.018, ph: 3.2, front: true, c: LEAF_COL[0], d: 0.68 },
        Leaf { si: 2, tt: 0.52, side: 1.0, ang: 0.48, len: 0.08, wid: 0.018, ph: 4.1, front: true, c: LEAF_COL[3], d: 0.64 },
        Leaf { si: 5, tt: 0.52, side: -1.0, ang: 0.60, len: 0.16, wid: 0.038, ph: 0.8, front: false, c: LEAF_COL[1], d: 0.48 },
        Leaf { si: 7, tt: 0.58, side: 1.0, ang: 0.65, len: 0.16, wid: 0.038, ph: 1.9, front: false, c: LEAF_COL[0], d: 0.45 },
        Leaf { si: 3, tt: 0.48, side: -1.0, ang: 0.52, len: 0.13, wid: 0.030, ph: 2.8, front: true, c: LEAF_COL[2], d: 0.55 },
        Leaf { si: 4, tt: 0.53, side: 1.0, ang: 0.56, len: 0.13, wid: 0.030, ph: 3.9, front: true, c: LEAF_COL[3], d: 0.52 },
        Leaf { si: 10, tt: 0.20, side: -1.0, ang: 1.05, len: 0.18, wid: 0.042, ph: 0.4, front: false, c: LEAF_COL[0], d: 0.18 },
        Leaf { si: 9, tt: 0.18, side: 1.0, ang: 1.10, len: 0.18, wid: 0.042, ph: 5.1, front: false, c: LEAF_COL[1], d: 0.15 },
        Leaf { si: 11, tt: 0.24, side: -1.0, ang: 0.95, len: 0.16, wid: 0.038, ph: 2.1, front: true, c: LEAF_COL[2], d: 0.12 },
        Leaf { si: 10, tt: 0.27, side: 1.0, ang: 0.98, len: 0.16, wid: 0.038, ph: 4.2, front: true, c: LEAF_COL[3], d: 0.10 },
    ];

    Bouquet { flowers, head_order, leaves }
}

struct Canvas {
    buf: Vec<u32>,
    w: usize,
    h: usize,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self { Canvas { buf: vec![BG; w * h], w, h } }
    fn resize(&mut self, w: usize, h: usize) {
        if w == self.w && h == self.h { return; }
        self.w = w; self.h = h;
        self.buf = vec![BG; w * h];
    }
    fn clear(&mut self) { self.buf.fill(BG); }
    fn put(&mut self, x: i32, y: i32, col: u32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        self.buf[y as usize * self.w + x as usize] = col;
    }
    fn line(&mut self, a: V2, b: V2, width: f32, col: u32) {
        let d = b.sub(a);
        let len = d.len();
        if len < 0.5 { return; }
        let steps = (len * 2.0).max(1.0) as usize;
        let half = (width * 0.5).max(0.5);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let p = a.lerp(b, t);
            let x0 = (p.x - half) as i32; let x1 = (p.x + half) as i32;
            let y0 = (p.y - half) as i32; let y1 = (p.y + half) as i32;
            for py in y0..=y1 { for px in x0..=x1 { self.put(px, py, col); } }
        }
    }
    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, col: u32) {
        let ri = r.ceil() as i32;
        let cx0 = cx as i32; let cy0 = cy as i32;
        for dy in -ri..=ri { for dx in -ri..=ri {
            if (dx * dx + dy * dy) as f32 <= r * r { self.put(cx0 + dx, cy0 + dy, col); }
        }}
    }
    fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, col: u32) {
        let ri = rx.max(ry).ceil() as i32;
        let cx0 = cx as i32; let cy0 = cy as i32;
        for dy in -ri..=ri { for dx in -ri..=ri {
            let fx = dx as f32 / rx.max(0.001);
            let fy = dy as f32 / ry.max(0.001);
            if fx * fx + fy * fy <= 1.0 { self.put(cx0 + dx, cy0 + dy, col); }
        }}
    }
}

fn catmull(p0: V2, p1: V2, p2: V2, p3: V2, t: f32) -> V2 {
    let t2 = t * t; let t3 = t2 * t;
    V2::new(
        0.5 * ((2.0 * p1.x) + (-p0.x + p2.x) * t + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2 + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3),
        0.5 * ((2.0 * p1.y) + (-p0.y + p2.y) * t + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2 + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3),
    )
}

fn update_stems(flowers: &mut [Flower], time: f32, wind: f32) {
    for f in flowers.iter_mut() {
        let h = clamp((f.by - f.y) / 1.15, 0.0, 1.0);
        let sx = wind * (0.014 * (time * 1.15 + f.ph).sin() + 0.005 * (time * 2.3 + f.ph * 1.7).sin()) * (0.35 + h * 0.9);
        f.sw = sx;
        f.hx = f.x + sx;
        f.hy = f.y + wind * 0.0035 * (time * 1.6 + f.ph).sin();
        f.cx = lerp(f.bx, f.x, 0.28) + f.bow + sx * 0.45;
        f.cy = lerp(f.by, f.y, 0.62);
    }
}

fn draw_sunflower(c: &mut Canvas, f: &Flower, b: f32, time: f32, sc: f32, off: V2) {
    let r = f.r * b * sc;
    if r <= 0.001 { return; }
    let ox = f.hx * sc + off.x; let oy = f.hy * sc + off.y;
    let disc_r = r * 0.35;

    for s in 0..16 {
        let sang = f.a0 + s as f32 * (std::f32::consts::TAU / 16.0) + 0.1;
        let slen = r * 0.62;
        let swid = slen * 0.16;
        let col = if s % 2 == 0 { 0x163C0E } else { 0x235C17 };
        let a = V2::new(disc_r * 0.6, 0.0).rot(sang).add(V2::new(ox, oy));
        let b1 = V2::new(slen, 0.0).rot(sang).add(V2::new(ox, oy));
        c.line(a, b1, 2.0, col);
        let a2 = V2::new(disc_r * 0.6, -swid * 0.5).rot(sang).add(V2::new(ox, oy));
        let b2 = V2::new(slen * 0.9, 0.0).rot(sang).add(V2::new(ox, oy));
        c.line(a2, b2, 1.5, col);
        let a3 = V2::new(disc_r * 0.6, swid * 0.5).rot(sang).add(V2::new(ox, oy));
        c.line(a3, b2, 1.5, col);
    }

    let tiers = [(16usize, 1.00f32, 0.19f32, 0.0f32, false), (14usize, 0.88f32, 0.17f32, std::f32::consts::PI / 16.0, true)];
    for &(count, len_ratio, wid_ratio, offset, is_inner) in tiers.iter() {
        let plen = r * len_ratio;
        let pwid = plen * wid_ratio;
        let ang_step = std::f32::consts::TAU / count as f32;
        for i in 0..count {
            let base_ang = f.a0 + i as f32 * ang_step + offset;
            let flutter = 0.015 * (time * 1.6 + f.ph + i as f32 * 0.7 + if is_inner { 2.1 } else { 0.0 }).sin();
            let cur_len = plen * (1.0 + 0.03 * (i as f32 * 3.7 + f.ph).sin());
            let ang = base_ang + flutter;
            let petal_span = cur_len - disc_r * 0.90;
            let mid_col = if is_inner { 0xFBBF24 } else { 0xF59E0B };
            let tip_col = if is_inner { 0xFEF08A } else { 0xFDE047 };
            let p0 = V2::new(disc_r * 0.90, 0.0).rot(ang).add(V2::new(ox, oy));
            let p1 = V2::new(disc_r * 0.90 + petal_span * 0.35, -pwid).rot(ang).add(V2::new(ox, oy));
            let p2 = V2::new(cur_len - petal_span * 0.25, -pwid * 0.60).rot(ang).add(V2::new(ox, oy));
            let p3 = V2::new(cur_len, 0.0).rot(ang).add(V2::new(ox, oy));
            let p4 = V2::new(cur_len - petal_span * 0.25, pwid * 0.60).rot(ang).add(V2::new(ox, oy));
            let p5 = V2::new(disc_r * 0.90 + petal_span * 0.35, pwid).rot(ang).add(V2::new(ox, oy));
            let steps = 6;
            for k in 0..steps {
                let t = k as f32 / (steps - 1) as f32;
                let a = catmull(p0, p1, p2, p3, t);
                let b2 = catmull(p0, p5, p4, p3, t);
                let cc = lerp_col(0x9A3412, mid_col, t.min(0.5) * 2.0);
                let cc = lerp_col(cc, tip_col, (t - 0.5).max(0.0) * 2.0);
                c.line(a, b2, 1.6, cc);
            }
        }
    }

    c.fill_circle(ox, oy, disc_r, 0x652A0A);
    c.fill_circle(ox, oy, disc_r * 0.8, 0x9A3412);
    c.fill_circle(ox, oy, disc_r * 0.5, 0x381604);

    for k in 1..=84 {
        let r_frac = (k as f32 / 84.0).sqrt();
        let rk = disc_r * r_frac * 0.95;
        let theta = k as f32 * PHI_ANGLE + f.a0;
        let px = ox + theta.cos() * rk;
        let py = oy + theta.sin() * rk;
        let col = if r_frac > 0.68 { if k % 2 == 0 { 0xFDE047 } else { 0xF59E0B } }
        else if r_frac > 0.32 { 0xF59E0B } else { 0xB45309 };
        c.fill_circle(px, py, 0.6, col);
    }

    for p in 0..28 {
        let pa = f.a0 + p as f32 * (std::f32::consts::TAU / 28.0);
        let pr = disc_r * (0.91 + 0.05 * (p as f32 * 2.5).sin());
        c.fill_circle(ox + pa.cos() * pr, oy + pa.sin() * pr, 0.5, 0xFEF08A);
    }
}

fn draw_cornflower(c: &mut Canvas, f: &Flower, b: f32, time: f32, sc: f32, off: V2) {
    let r = f.r * b * sc;
    if r <= 0.001 { return; }
    let ox = f.hx * sc + off.x; let oy = f.hy * sc + off.y;
    for i in 0..10 {
        let ang = f.a0 + i as f32 * (std::f32::consts::TAU / 10.0) + 0.03 * (time * 1.5 + i as f32).sin();
        let l = r * (0.90 + 0.10 * (i as f32 * 2.3 + f.ph).sin());
        let w = l * 0.28;
        let pts = [
            V2::new(r * 0.15, 0.0),
            V2::new(l * 0.50, -w * 0.70),
            V2::new(l * 0.85, -w),
            V2::new(l * 0.88, -w * 0.35),
            V2::new(l, 0.0),
            V2::new(l * 0.88, w * 0.35),
            V2::new(l * 0.85, w),
            V2::new(l * 0.50, w * 0.70),
        ];
        let pts: Vec<V2> = pts.iter().map(|p| p.rot(ang).add(V2::new(ox, oy))).collect();
        for k in 0..pts.len() - 1 {
            let col = lerp_col(0x0F172A, 0x38BDF8, k as f32 / (pts.len() as f32 - 1.0));
            c.line(pts[k], pts[k + 1], 1.4, col);
        }
        c.line(pts[pts.len() - 1], pts[0], 1.4, 0x1D4ED8);
    }
    c.fill_circle(ox, oy, r * 0.22, 0x1E1035);
    for j in 0..8 {
        let ja = j as f32 * (std::f32::consts::TAU / 8.0) + f.a0;
        c.fill_circle(ox + ja.cos() * r * 0.16, oy + ja.sin() * r * 0.16, 0.5, 0xC4B5FD);
    }
}

fn draw_poppy(c: &mut Canvas, f: &Flower, b: f32, time: f32, sc: f32, off: V2) {
    let r = f.r * b * sc;
    if r <= 0.001 { return; }
    let ox = f.hx * sc + off.x; let oy = f.hy * sc + off.y;
    for i in 0..4 {
        let ang = f.a0 + i as f32 * (std::f32::consts::PI / 2.0) + 0.04 * (time * 1.6 + i as f32).sin();
        let l = r * 1.15; let w = l * 0.74;
        let steps = 8;
        for k in 0..steps {
            let t = k as f32 / (steps - 1) as f32;
            let a = catmull(V2::new(0.0, 0.0), V2::new(l * 0.35, -w * 1.1), V2::new(l * 0.85, -w * 0.85), V2::new(l, 0.0), t).rot(ang).add(V2::new(ox, oy));
            let b2 = catmull(V2::new(0.0, 0.0), V2::new(l * 0.35, w * 1.1), V2::new(l * 0.85, w * 0.85), V2::new(l, 0.0), t).rot(ang).add(V2::new(ox, oy));
            let col = if t < 0.3 { 0x450A0A } else if t < 0.7 { 0xDC2626 } else { 0xF87171 };
            c.line(a, b2, 1.8, col);
        }
    }
    c.fill_circle(ox, oy, r * 0.20, 0x0A120B);
    for p in 0..12 {
        let pa = p as f32 * (std::f32::consts::TAU / 12.0) + 0.2;
        c.fill_circle(ox + pa.cos() * r * 0.24, oy + pa.sin() * r * 0.24, 0.5, 0xFDE047);
    }
}

fn draw_daisy(c: &mut Canvas, f: &Flower, b: f32, time: f32, sc: f32, off: V2) {
    let r = f.r * b * sc;
    if r <= 0.001 { return; }
    let ox = f.hx * sc + off.x; let oy = f.hy * sc + off.y;
    for i in 0..14 {
        let ang = f.a0 + i as f32 * (std::f32::consts::TAU / 14.0) + 0.02 * (time * 1.4 + i as f32).sin();
        let l = r; let w = l * 0.17;
        let p0 = V2::new(r * 0.20, 0.0).rot(ang).add(V2::new(ox, oy));
        let p1 = V2::new(l * 0.5, -w).rot(ang).add(V2::new(ox, oy));
        let p2 = V2::new(l, 0.0).rot(ang).add(V2::new(ox, oy));
        let p3 = V2::new(l * 0.5, w).rot(ang).add(V2::new(ox, oy));
        for k in 0..4 {
            let t = k as f32 / 3.0;
            let a = catmull(p0, p1, p2, p3, t);
            let b2 = catmull(p0, p3, p2, p1, t);
            let col = lerp_col(0x64748B, 0xE0E8FF, t);
            c.line(a, b2, 1.2, col);
        }
    }
    c.fill_circle(ox, oy, r * 0.28, 0xEAB308);
    c.fill_circle(ox, oy, r * 0.22, 0xB45309);
}

fn draw_lavender(c: &mut Canvas, f: &Flower, b: f32, _time: f32, sc: f32, off: V2) {
    let l = f.r * b * 2.8 * sc;
    if l <= 0.002 { return; }
    let ox = f.hx * sc + off.x; let oy = f.hy * sc + off.y;
    for tier in 0..6 {
        let ty = -l * (tier as f32 / 5.0);
        let floret_count = 4 + (tier % 2);
        let tier_w = f.r * b * sc * (0.40 - tier as f32 * 0.03);
        for fl in 0..floret_count {
            let side = if fl % 2 == 0 { -1.0 } else { 1.0 };
            let offx = side * tier_w * (0.35 + (fl as f32 / floret_count as f32) * 0.65);
            let offy = ty + (fl as f32 - floret_count as f32 / 2.0) * 0.006 * sc;
            let px = ox + offx;
            let py = oy + offy;
            c.fill_ellipse(px, py, 1.2, 0.7, 0xB44CF0);
        }
    }
}

fn draw_bud(c: &mut Canvas, f: &Flower, b: f32, time: f32, sc: f32, off: V2) {
    let l = f.r * b * 2.1 * sc;
    let w = l * 0.24;
    let sp = f.spread;
    let angs = [-sp, sp, 0.0];
    let ox = f.hx * sc + off.x; let oy = f.hy * sc + off.y;
    for (i, &ang) in angs.iter().enumerate() {
        let a = ang + 0.04 * (time * 1.5 + f.ph + i as f32).sin();
        let steps = 6;
        for k in 0..steps {
            let t = k as f32 / (steps - 1) as f32;
            let left = catmull(V2::new(0.0, 0.0), V2::new(-w * 1.1, -l * 0.28), V2::new(-w * 0.95, -l * 0.78), V2::new(0.0, -l), t).rot(a).add(V2::new(ox, oy));
            let right = catmull(V2::new(0.0, 0.0), V2::new(w * 1.1, -l * 0.28), V2::new(w * 0.95, -l * 0.78), V2::new(0.0, -l), t).rot(a).add(V2::new(ox, oy));
            let col = if t < 0.3 { f.c[0] } else if t < 0.7 { f.c[1] } else { f.c[2] };
            c.line(left, right, 1.2, col);
        }
    }
}

fn draw_flower_head(c: &mut Canvas, f: &Flower, t: f32, time: f32, sc: f32, off: V2) {
    let b = eb(clamp((t - f.d * 1.8 - 1.2) / 1.4, 0.0, 1.0));
    if b <= 0.01 { return; }
    match f.kind {
        2 => draw_sunflower(c, f, b, time, sc, off),
        1 => draw_cornflower(c, f, b, time, sc, off),
        3 => draw_poppy(c, f, b, time, sc, off),
        5 => draw_daisy(c, f, b, time, sc, off),
        4 => draw_lavender(c, f, b, time, sc, off),
        _ => draw_bud(c, f, b, time, sc, off),
    }
}

fn draw_leaf(c: &mut Canvas, lf: &Leaf, flowers: &[Flower], t: f32, time: f32, wind: f32, sc: f32, off: V2) {
    let g = eo(clamp((t - lf.d) / 1.3, 0.0, 1.0));
    if g <= 0.02 { return; }
    let f = &flowers[lf.si];
    let p = bez(f, lf.tt);
    let th = lf.side * lf.ang + wind * 0.05 * (time * 1.2 + lf.ph).sin();
    let len = lf.len * g * sc;
    let wid = lf.wid * (0.35 + 0.65 * g) * sc;
    let ox = p.x * sc + off.x; let oy = p.y * sc + off.y;
    let ang = th - std::f32::consts::FRAC_PI_2;
    let ca = ang.cos(); let sa = ang.sin();
    let rot = |x: f32, y: f32| -> V2 { V2::new(x * ca - y * sa + ox, x * sa + y * ca + oy) };
    let steps = 6;
    for k in 0..steps {
        let tt = k as f32 / (steps - 1) as f32;
        let lx = -wid * 0.85 * (1.0 - tt) - wid * 0.95 * tt;
        let rx = wid * 0.85 * (1.0 - tt) + wid * 0.95 * tt;
        let yy = len * tt;
        let col = if tt < 0.5 { lf.c[0] } else { lf.c[1] };
        c.line(rot(lx, yy), rot(rx, yy), 1.0, col);
    }
}

fn draw_stems(c: &mut Canvas, flowers: &[Flower], t: f32, sc: f32, off: V2) {
    for f in flowers {
        let g = eo(clamp((t - f.d * 1.8) / 1.4, 0.0, 1.0));
        if g <= 0.002 { continue; }
        let segments = 24;
        let mut prev = bez(f, 0.0);
        for k in 1..=segments {
            let p = bez(f, g * k as f32 / segments as f32);
            let a = V2::new(prev.x * sc + off.x, prev.y * sc + off.y);
            let b = V2::new(p.x * sc + off.x, p.y * sc + off.y);
            c.line(a, b, 3.0, 0x051206);
            c.line(a, b, 1.5, f.stem_col);
            prev = p;
        }
    }
}

fn render_bouquet(c: &mut Canvas, bouquet: &mut Bouquet, t: f32, time: f32, extra_wind: f32, sc: f32, off: V2) {
    c.clear();
    let base_wind = 0.50 * (0.65 + 0.35 * (time * 0.37).sin() * (time * 0.11 + 1.3).sin());
    let wind = base_wind + extra_wind;
    update_stems(&mut bouquet.flowers, time, wind);

    for lf in &bouquet.leaves {
        if !lf.front { draw_leaf(c, lf, &bouquet.flowers, t, time, wind, sc, off); }
    }
    draw_stems(c, &bouquet.flowers, t, sc, off);
    for lf in &bouquet.leaves {
        if lf.front { draw_leaf(c, lf, &bouquet.flowers, t, time, wind, sc, off); }
    }

    let heads = bouquet.head_order.clone();
    for &idx in &heads {
        let f = &bouquet.flowers[idx];
        draw_flower_head(c, f, t, time, sc, off);
    }
}

struct Renderer {
    cols: usize,
    rows: usize,
    cw: f32,
    ch: f32,
    samples: usize,
    w: usize,
    h: usize,
    screen: Canvas,
    glow_cache: RefCell<HashMap<(char, i32), Rc<Vec<f32>>>>,
}

impl Renderer {
    fn new(w: usize, h: usize) -> Self {
        let cw = 6.0;
        let cols = ((w as f32 / cw).round() as usize).max(40);
        let ch = cw * 1.20;
        let rows = (h as f32 / ch).ceil() as usize;
        Renderer {
            cols, rows, cw: w as f32 / cols as f32, ch, samples: S, w, h,
            screen: Canvas::new(w, h),
            glow_cache: RefCell::new(HashMap::new()),
        }
    }

    fn resize(&mut self, w: usize, h: usize) {
        if w == self.w && h == self.h { return; }
        self.w = w; self.h = h;
        let cw = 6.0;
        self.cols = ((w as f32 / cw).round() as usize).max(40);
        self.cw = w as f32 / self.cols as f32;
        self.ch = self.cw * 1.20;
        self.rows = (h as f32 / self.ch).ceil() as usize;
        self.screen = Canvas::new(w, h);
    }

    fn glow_mask(&self, ch: char, radius: i32) -> Option<Rc<Vec<f32>>> {
        let mut cache = self.glow_cache.borrow_mut();
        let key = (ch, radius);
        if let Some(m) = cache.get(&key) {
            return Some(m.clone());
        }
        let bits = font8x8::BASIC_FONTS.get(ch)?;
        let pad = radius;
        let mw = (8 + pad * 2) as usize;
        let mh = (8 + pad * 2) as usize;
        let mut mask = vec![0f32; mw * mh];
        for (row, byte) in bits.iter().enumerate() {
            for bit in 0..8 {
                if byte & (1 << bit) == 0 { continue; }
                let mx = bit as i32 + pad;
                let my = row as i32 + pad;
                if mx >= 0 && my >= 0 && (mx as usize) < mw && (my as usize) < mh {
                    mask[my as usize * mw + mx as usize] = 1.0;
                }
            }
        }
        let mut tmp = vec![0f32; mw * mh];
        box_blur(&mask, &mut tmp, mw, mh, radius);
        box_blur(&tmp, &mut mask, mw, mh, radius);
        let rc = Rc::new(mask);
        cache.insert(key, rc.clone());
        Some(rc)
    }

    fn render(&mut self, src: &Canvas, win: &mut Window, frame_no: u64) {
        let mut out = vec![BG; self.w * self.h];
        let sw = src.w;
        let sh = src.h;
        let s = self.samples;

        self.screen.buf.fill(BG);

        let glow_radius = (self.ch * 0.55).max(2.0) as i32;

        for r in 0..self.rows {
            for col in 0..self.cols {
                let sx0 = (col as f32 * self.cw) as usize;
                let sy0 = (r as f32 * self.ch) as usize;
                let sx1 = ((col as f32 * self.cw + self.cw) as usize).min(sw);
                let sy1 = ((r as f32 * self.ch + self.ch) as usize).min(sh);
                if sx1 <= sx0 || sy1 <= sy0 { continue; }

                let mut rr = 0f32; let mut gg = 0f32; let mut bb = 0f32;
                let mut cnt = 0f32;
                for sy in 0..s {
                    let py = sy0 + (sy * (sy1 - sy0)) / s;
                    for sx in 0..s {
                        let px = sx0 + (sx * (sx1 - sx0)) / s;
                        if px < sw && py < sh {
                            let p = src.buf[py * sw + px];
                            rr += ((p >> 16) & 0xFF) as f32;
                            gg += ((p >> 8) & 0xFF) as f32;
                            bb += (p & 0xFF) as f32;
                            cnt += 1.0;
                        }
                    }
                }
                if cnt == 0.0 { continue; }
                rr /= cnt; gg /= cnt; bb /= cnt;

                let v = rr.max(gg).max(bb) / 255.0;
                if v < 0.035 { continue; }
                let bk = ((v.powf(0.72) * 10.0).floor() as usize).min(9);
                if bk == 0 { continue; }
                let chars = CHAR_SETS[bk];
                let h = hash32((r * self.cols + col) as u32);
                let mut k = (h as usize) % chars.len();
                if ((h >> 9) & 15) == 0 {
                    k = (k + (frame_no as usize >> 3)) % chars.len();
                }

                let cr0 = rr.min(255.0);
                let cg0 = gg.min(255.0);
                let cb0 = bb.min(255.0);

                let mx = cr0.max(cg0).max(cb0);
                let gray = (cr0 + cg0 + cb0) / 3.0;
                let sat_boost = if mx > 10.0 { 1.35 } else { 1.0 };
                let cr = (gray + (cr0 - gray) * sat_boost).clamp(0.0, 255.0) as u8;
                let cg = (gray + (cg0 - gray) * sat_boost).clamp(0.0, 255.0) as u8;
                let cb = (gray + (cb0 - gray) * sat_boost).clamp(0.0, 255.0) as u8;

                let gx = (col as f32 * self.cw) as i32;
                let gy = (r as f32 * self.ch) as i32;

                let glow_intensity = 0.35 + 0.45 * v;
                let fr = cr as f32 * glow_intensity;
                let fg = cg as f32 * glow_intensity;
                let fb = cb as f32 * glow_intensity;
                let base_x = gx - glow_radius;
                let base_y = gy - glow_radius;

                if let Some(mask) = self.glow_mask(chars[k], glow_radius) {
                    let mw = (8 + glow_radius * 2) as usize;
                    let mh = (8 + glow_radius * 2) as usize;
                    let sww = self.screen.w;
                    let shh = self.screen.h;
                    let sbuf = &mut self.screen.buf;
                    for my in 0..mh {
                        for mx in 0..mw {
                            let a = mask[my * mw + mx];
                            if a <= 0.01 { continue; }
                            let px2 = base_x + mx as i32;
                            let py2 = base_y + my as i32;
                            if px2 < 0 || py2 < 0 || (px2 as usize) >= sww || (py2 as usize) >= shh {
                                continue;
                            }
                            let sidx = py2 as usize * sww + px2 as usize;
                            let old = sbuf[sidx];
                            let or = ((old >> 16) & 0xFF) as f32;
                            let og = ((old >> 8) & 0xFF) as f32;
                            let ob = (old & 0xFF) as f32;
                            let nr = (or + fr * a).min(255.0) as u32;
                            let ng = (og + fg * a).min(255.0) as u32;
                            let nb = (ob + fb * a).min(255.0) as u32;
                            sbuf[sidx] = (nr << 16) | (ng << 8) | nb;
                        }
                    }
                }

                let kk = (1.25f32).min((40.0 + 215.0 * v) / mx.max(1.0));
                let sr = ((cr as f32 * kk) as u32).min(255) & 0xF8;
                let sg = ((cg as f32 * kk) as u32).min(255) & 0xF8;
                let sb = ((cb as f32 * kk) as u32).min(255) & 0xF8;

                draw_glyph_into(&mut self.screen.buf, chars[k], gx, gy, (sr as u8, sg as u8, sb as u8), FONT_SCALE, self.w, self.h);
            }
        }

        for i in 0..out.len() {
            let p = self.screen.buf[i];
            if p != BG {
                out[i] = p;
            }
        }

        win.update_with_buffer(&out, self.w, self.h).unwrap();
    }
}

fn draw_glyph_into(buf: &mut [u32], ch: char, x: i32, y: i32, rgb: (u8, u8, u8), scale: usize, w: usize, h: usize) {
    let bits = match font8x8::BASIC_FONTS.get(ch) { Some(b) => b, None => return };
    let col = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.2 as u32);
    for (row, byte) in bits.iter().enumerate() {
        for bit in 0..8 {
            if byte & (1 << bit) == 0 { continue; }
            for sy in 0..scale {
                for sx in 0..scale {
                    let px = x + bit as i32 * scale as i32 + sx as i32;
                    let py = y + row as i32 * scale as i32 + sy as i32;
                    if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                        buf[py as usize * w + px as usize] = col;
                    }
                }
            }
        }
    }
}

pub fn run_Bouquet() {
    let mut win_w: usize = 1200;
    let mut win_h: usize = 900;

    let mut window = Window::new(
        "Bouquet",
        win_w,
        win_h,
        WindowOptions { resize: true, ..WindowOptions::default() },
    ).expect("window");
    window.limit_update_rate(Some(Duration::from_micros(16_667)));

    let mut canvas = Canvas::new(win_w, win_h);
    let mut renderer = Renderer::new(win_w, win_h);

    let mut current_seed: u32 = 7731;
    let mut bouquet = build_bouquet(current_seed, HU);

    let mut t0 = Instant::now();
    let mut frame_no: u64 = 0;
    let mut target_wind: f32 = 0.0;
    let mut current_wind: f32 = 0.0;
    let mut last_rebloom = Instant::now();
    let mut forced_bloom = false;
    let mut drag_start: Option<(f32, f32)> = None;
    let mut last_size = (0, 0);

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let (w, h) = window.get_size();
        if w != last_size.0 || h != last_size.1 {
            win_w = w;
            win_h = h;
            last_size = (w, h);
            canvas.resize(win_w, win_h);
            renderer.resize(win_w, win_h);
        }

        let now = Instant::now();
        let t_anim = if forced_bloom { 6.0 } else { now.duration_since(t0).as_secs_f32() };
        let time = frame_no as f32 * 0.016;

        current_wind += (target_wind - current_wind) * 0.06;

        if let Some((mx, _)) = window.get_mouse_pos(MouseMode::Clamp) {
            let rel = (mx as f32 / win_w as f32) - 0.5;
            target_wind = rel * 1.5;
        } else {
            target_wind *= 0.95;
        }

        if window.get_mouse_down(MouseButton::Left) {
            if let Some((mx, my)) = window.get_mouse_pos(MouseMode::Clamp) {
                if drag_start.is_none() { drag_start = Some((mx, my)); }
            }
        } else {
            if let Some((sx, sy)) = drag_start {
                if let Some((mx, my)) = window.get_mouse_pos(MouseMode::Clamp) {
                    let dx = (mx - sx).abs();
                    let dy = (my - sy).abs();
                    if dx < 12.0 && dy < 12.0 {
                        let now2 = Instant::now();
                        if now2.duration_since(last_rebloom).as_millis() > 400 {
                            last_rebloom = now2;
                            t0 = now2;
                            forced_bloom = false;
                            current_seed = (frame_no as u32 * 7919 + 13) % 100_000;
                            bouquet = build_bouquet(current_seed, HU);
                        }
                    }
                }
            }
            drag_start = None;
        }

        if window.is_key_pressed(Key::Space, KeyRepeat::No) {
            let now2 = Instant::now();
            if now2.duration_since(last_rebloom).as_millis() > 400 {
                last_rebloom = now2;
                t0 = now2;
                forced_bloom = false;
                current_seed = (frame_no as u32 * 7919 + 13) % 100_000;
                bouquet = build_bouquet(current_seed, HU);
            }
        }

        let bouquet_h = (win_h as f32) * 0.95;
        let bouquet_w = bouquet_h / HU;
        let sc = bouquet_w / (HU * 1.36) * 1.4;
        let off = V2::new(
            (win_w as f32 - bouquet_w) * 0.5 + 30.0,
            (win_h as f32 - bouquet_h) * 0.5,
        );

        render_bouquet(&mut canvas, &mut bouquet, t_anim, time, current_wind, sc, off);
        renderer.render(&canvas, &mut window, frame_no);

        frame_no += 1;
    }
}