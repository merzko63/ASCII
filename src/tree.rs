use font8x8::UnicodeFonts;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::time::{Duration, Instant};

const W: usize = 1100;
const H: usize = 900;
const CW: usize = 10;
const CH: usize = 18;
const FONT_SCALE: usize = 2;

const TEXT: &str = "merry christmas ";
const RAMP: &[char] = &['.', ':', '-', '=', '+', '*', '#', '%', '@'];
const GROUND_CHARS: &[char] = &['.', '.', ':', '*', '\''];
const SNOW_CHARS: &[char] = &['*', '.', '+', '\''];
const SPARK_CHARS: &[char] = &['*', '+', '.', '\''];
const TINSEL_CHARS: &[char] = &['~', '-', '*', '+'];
const BG: u32 = 0x0003040A;
const AUTO_SPIN: f32 = 0.30;
const CAM_DIST: f32 = 9.0;
const FOCAL: f32 = 1250.0;
const SCENE_LIFT: f32 = 2.15;
const LOOP: f32 = 29.0;
const T_COMET: (f32, f32) = (2.6, 8.6);
const T_STAR: f32 = 8.7;
const T_DISSOLVE: f32 = 22.5;
const TREE_TOP: f32 = 4.0;
const STAR_Y: f32 = 4.22;

const GROUND: u8 = 1;
const NEEDLE: u8 = 3;
const LIGHT: u8 = 4;
const ORN: u8 = 5;
const STAR: u8 = 6;
const PRESENT: u8 = 7;
const SNOW: u8 = 8;
const SPARK: u8 = 9;
const TINSEL: u8 = 10;

const LIGHT_PAL: [[f32; 3]; 6] = [
    [1.00, 0.15, 0.10], [1.00, 0.75, 0.15], [0.20, 0.45, 1.00],
    [0.20, 1.00, 0.55], [1.00, 0.25, 0.80], [1.00, 0.95, 0.85],
];

const ORN_PAL: [[f32; 3]; 5] = [
    [0.95, 0.12, 0.14], [1.0, 0.78, 0.22], [0.80, 0.84, 0.92],
    [0.18, 0.38, 0.98], [0.78, 0.18, 0.75],
];

const CHARSET: &[char] = &[
    ' ', '.', ':', '-', '=', '+', '*', '#', '%', '@', '\'',
    'm', 'e', 'r', 'y', 'c', 'h', 'i', 's', 't', 'a', 'o',
];

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self { Rng(seed) }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0
    }
    fn f32(&mut self) -> f32 { ((self.next_u64() >> 33) as f32) / ((1u64 << 31) as f32) }
    fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f32() }
    fn normal(&mut self) -> f32 {
        let u1 = self.f32().max(1e-6);
        let u2 = self.f32();
        (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
    }
    fn choice<'a, T>(&mut self, s: &'a [T]) -> &'a T { &s[(self.f32() * s.len() as f32) as usize % s.len()] }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn ease_out_cubic(k: f32) -> f32 { let k = k.clamp(0.0, 1.0); 1.0 - (1.0 - k).powi(3) }
fn ease_out_back(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0); let c1 = 1.70158;
    1.0 + (c1 + 1.0) * (k - 1.0).powi(3) + c1 * (k - 1.0).powi(2)
}
fn ease_out_bounce(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    let n1 = 7.5625; let d1 = 2.75;
    if k < 1.0 / d1 { n1 * k * k }
    else if k < 2.0 / d1 { n1 * (k - 1.5 / d1).powi(2) + 0.75 }
    else if k < 2.5 / d1 { n1 * (k - 2.25 / d1).powi(2) + 0.9375 }
    else { n1 * (k - 2.625 / d1).powi(2) + 0.984375 }
}
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() + 1e-9;
    [v[0] / l, v[1] / l, v[2] / l]
}

fn tiers() -> [(f32, f32, f32); 6] {
    let mut out = [(0.0, 0.0, 0.0); 6];
    for i in 0..6 {
        let i = i as f32;
        let yb = 0.62 + i * 0.52;
        let h = 1.0 - i * 0.03;
        let rb = 1.78 * (1.0 - (yb - 0.62) / 3.6) + 0.14;
        out[i as usize] = (yb, (yb + h).min(TREE_TOP), rb);
    }
    out
}

fn comet_time(y: f32) -> f32 {
    T_COMET.0 + ((y - 0.6) / (TREE_TOP - 0.6)).clamp(0.0, 1.0) * (T_COMET.1 - T_COMET.0)
}
fn tier_radius(y: f32, tiers: &[(f32, f32, f32); 6]) -> f32 {
    let mut r = 0.1f32;
    for &(yb, yt, rb) in tiers {
        let v = ((yt - y) / (yt - yb)).clamp(0.0, 1.0);
        if y >= yb && y <= yt { r = r.max(0.1 + (rb - 0.1) * v.powf(0.85)); }
    }
    r
}
fn spiral(s: f32, tiers: &[(f32, f32, f32); 6], turns: f32) -> [f32; 3] {
    let y = 0.75 + s * (TREE_TOP - 0.85);
    let th = s * std::f32::consts::TAU * turns;
    let r = tier_radius(y, tiers) + 0.04;
    [r * th.cos(), y, r * th.sin()]
}
fn tree_delay(y: f32, rng: &mut Rng) -> f32 {
    (y.clamp(0.0, TREE_TOP) / TREE_TOP) * 1.6 + rng.f32() * 0.5
}
fn char_to_idx(c: char) -> i16 { CHARSET.iter().position(|&x| x == c).unwrap_or(0) as i16 }

struct Cloud {
    target: Vec<[f32; 3]>, normal: Vec<[f32; 3]>, start: Vec<[f32; 3]>,
    mat: Vec<u8>, col: Vec<[f32; 3]>, t0: Vec<f32>,
    glyph: Vec<i16>, delay: Vec<f32>, seq: Vec<f32>,
}

impl Cloud {
    fn new() -> Self {
        Cloud {
            target: Vec::new(), normal: Vec::new(), start: Vec::new(),
            mat: Vec::new(), col: Vec::new(), t0: Vec::new(),
            glyph: Vec::new(), delay: Vec::new(), seq: Vec::new(),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, target: &[[f32; 3]], normal: &[[f32; 3]], mat: u8, col: &[[f32; 3]], t0: &[f32],
           start: Option<&[[f32; 3]]>, glyph: Option<&[i16]>, delay: Option<&[f32]>, seq: Option<&[f32]>) {
        for i in 0..target.len() {
            self.target.push(target[i]);
            self.normal.push(normal[i]);
            self.start.push(start.map_or(target[i], |s| s[i]));
            self.mat.push(mat);
            self.col.push(col[i]);
            self.t0.push(t0[i]);
            self.glyph.push(glyph.map_or(-1, |g| g[i]));
            self.delay.push(delay.map_or(0.0, |d| d[i]));
            self.seq.push(seq.map_or(0.0, |s| s[i]));
        }
    }
}

struct Scene {
    target: Vec<[f32; 3]>, normal: Vec<[f32; 3]>, start: Vec<[f32; 3]>,
    mat: Vec<u8>, col: Vec<[f32; 3]>, t0: Vec<f32>,
    glyph: Vec<i16>, delay: Vec<f32>, seq: Vec<f32>, move_dur: Vec<f32>,
}

fn build_tree() -> Scene {
    let mut rng = Rng::new(11);
    let mut cloud = Cloud::new();
    let tiers = tiers();

    let n = 6500;
    let mut p = Vec::with_capacity(n); let mut nrm = Vec::with_capacity(n);
    let mut col = Vec::with_capacity(n); let mut t0 = Vec::with_capacity(n);
    let mut start = Vec::with_capacity(n); let mut glyph = Vec::with_capacity(n);
    for _ in 0..n {
        let rr = rng.f32().sqrt() * 3.5;
        let th = rng.range(0.0, std::f32::consts::TAU);
        let x = rr * th.cos(); let z = rr * th.sin();
        let y = 0.05 * (2.7 * x).sin() * (2.1 * z).cos() + 0.10 * (-(rr - 0.35).powi(2) / 0.25).exp() + 0.03;
        p.push([x, y, z]); nrm.push([0.0, 1.0, 0.0]);
        let edge = (1.25 - rr / 3.5).clamp(0.15, 1.0);
        let m = rng.range(0.55, 1.0) * edge;
        col.push([0.32 * m, 0.40 * m, 0.52 * m]);
        t0.push(0.1 + rng.f32() * 2.2);
        start.push([x, y + 5.0 + rng.f32() * 2.0, z]);
        glyph.push(char_to_idx(*rng.choice(GROUND_CHARS)));
    }
    cloud.add(&p, &nrm, GROUND, &col, &t0, Some(&start), Some(&glyph), None, None);

    let dark = [0.02, 0.15, 0.05]; let light = [0.16, 0.48, 0.19]; let snow_white = [0.60, 0.66, 0.76];
    for &(yb, yt, rb) in &tiers {
        let h = yt - yb;
        let slant = (h * h + rb * rb).sqrt();
        let n = (std::f32::consts::PI * (rb + 0.1) * slant * 900.0) as usize + 400;
        let mut p = Vec::with_capacity(n); let mut nrm = Vec::with_capacity(n);
        let mut col = Vec::with_capacity(n); let mut t0 = Vec::with_capacity(n);
        let mut start = Vec::with_capacity(n); let mut glyph = Vec::with_capacity(n);
        let mut delay = Vec::with_capacity(n);
        let nb = 8.0 + rb * 6.0;
        for _ in 0..n {
            let th = rng.range(0.0, std::f32::consts::TAU);
            let v = rng.f32().sqrt();
            let ridge = (th * nb / 2.0).cos().abs().powf(0.5);
            let r = (0.1 + (rb - 0.1) * v.powf(0.85)) * (1.0 - 0.24 * (1.0 - ridge) * v);
            let mut y = yt - v * h - 0.10 * ((v - 0.8) / 0.2).clamp(0.0, 1.0).powi(2);
            if rng.f32() < 0.18 && v > 0.75 { y -= rng.f32() * 0.13; }
            p.push([r * th.cos(), y, r * th.sin()]);
            let slope = (rb - 0.1) / h;
            nrm.push(normalize([th.cos(), slope * 0.8, th.sin()]));
            let mix = (0.35 * v + 0.35 * ridge + 0.3 * rng.f32()).clamp(0.0, 1.0);
            let shade = 0.30 + 0.45 * v.powf(0.9);
            let mut c = [0.0; 3];
            for k in 0..3 { c[k] = (dark[k] + (light[k] - dark[k]) * mix) * shade; }
            let mut g = -1i16;
            if rng.f32() < 0.08 && v > 0.55 {
                let m = rng.range(0.65, 0.85);
                c = [snow_white[0] * m, snow_white[1] * m, snow_white[2] * m];
                g = char_to_idx('*');
            }
            col.push(c); glyph.push(g);
            t0.push(comet_time(y) + 0.1 + rng.f32() * 0.3);
            start.push([r * th.cos() * 0.08, y + 0.15, r * th.sin() * 0.08]);
            delay.push(tree_delay(y, &mut rng));
        }
        cloud.add(&p, &nrm, NEEDLE, &col, &t0, Some(&start), Some(&glyph), Some(&delay), None);
    }

    let nb = 190; let per = 10;
    let mut p = Vec::new(); let mut nrm = Vec::new(); let mut col = Vec::new();
    let mut t0 = Vec::new(); let mut delay = Vec::new(); let mut seq = Vec::new();
    for i in 0..nb {
        let s = i as f32 / (nb - 1) as f32;
        let c = spiral(s, &tiers, 5.5);
        for _ in 0..per {
            let px = c[0] + rng.normal() * 0.04;
            let py = c[1] + rng.normal() * 0.04;
            let pz = c[2] + rng.normal() * 0.04;
            p.push([px, py, pz]); nrm.push(normalize([px, 0.0, pz]));
            col.push(LIGHT_PAL[i % LIGHT_PAL.len()]);
            t0.push(comet_time(py) + 0.5);
            delay.push(tree_delay(py, &mut rng));
            seq.push(i as f32);
        }
    }
    cloud.add(&p, &nrm, LIGHT, &col, &t0, None, None, Some(&delay), Some(&seq));

    let nf = 120; let per = 4;
    let weights: Vec<f32> = tiers.iter().map(|t| t.2).collect();
    let wsum: f32 = weights.iter().sum();
    let mut p = Vec::new(); let mut nrm = Vec::new(); let mut col = Vec::new();
    let mut t0 = Vec::new(); let mut delay = Vec::new(); let mut seq = Vec::new();
    for _ in 0..nf {
        let mut r = rng.f32() * wsum; let mut ti = 0;
        for (k, w) in weights.iter().enumerate() { if r < *w { ti = k; break; } r -= *w; }
        let (yb, yt, rb) = tiers[ti];
        let th = rng.range(0.0, std::f32::consts::TAU);
        let v = rng.range(0.35, 0.95);
        let y = yt - v * (yt - yb);
        let rr = 0.1 + (rb - 0.1) * v.powf(0.85) + 0.03;
        let phase = rng.range(0.0, 6.28);
        for _ in 0..per {
            let px = rr * th.cos() + rng.normal() * 0.02;
            let py = y + rng.normal() * 0.02;
            let pz = rr * th.sin() + rng.normal() * 0.02;
            p.push([px, py, pz]); nrm.push(normalize([px, 0.0, pz]));
            col.push([0.85, 0.55, 0.22]);
            t0.push(comet_time(py) + 0.8 + rng.f32() * 0.4);
            delay.push(tree_delay(py, &mut rng));
            seq.push(-1.0 - phase);
        }
    }
    cloud.add(&p, &nrm, LIGHT, &col, &t0, None, None, Some(&delay), Some(&seq));

    let n_tinsel = 4500;
    let mut p = Vec::new(); let mut nrm = Vec::new(); let mut col = Vec::new();
    let mut t0 = Vec::new(); let mut delay = Vec::new(); let mut glyph = Vec::new();
    for _ in 0..n_tinsel {
        let s = rng.f32();
        let y = 0.72 + s * (TREE_TOP - 0.9);
        let th = s * std::f32::consts::TAU * 7.0 + rng.range(-0.35, 0.35);
        let r = tier_radius(y, &tiers) + 0.055 + rng.range(-0.02, 0.02);
        let yy = y + rng.range(-0.03, 0.03);
        p.push([r * th.cos(), yy, r * th.sin()]);
        nrm.push(normalize([th.cos(), 0.0, th.sin()]));
        let m = rng.range(0.70, 1.05);
        let cold = rng.f32() < 0.55;
        if cold {
            col.push([0.82 * m, 0.86 * m, 0.95 * m]);
        } else {
            col.push([1.00 * m, 0.88 * m, 0.45 * m]);
        }
        t0.push(comet_time(yy) + 0.35 + rng.f32() * 0.3);
        delay.push(tree_delay(yy, &mut rng));
        glyph.push(char_to_idx(*rng.choice(TINSEL_CHARS)));
    }
    cloud.add(&p, &nrm, TINSEL, &col, &t0, None, Some(&glyph), Some(&delay), None);

    let nbaub = 46;
    for j in 0..nbaub {
        let mut r = rng.f32() * wsum; let mut ti = 0;
        for (k, w) in weights.iter().enumerate() { if r < *w { ti = k; break; } r -= *w; }
        let (yb, yt, rb) = tiers[ti];
        let th = rng.range(0.0, std::f32::consts::TAU);
        let v = rng.range(0.6, 0.95);
        let y = yt - v * (yt - yb);
        let rr = 0.1 + (rb - 0.1) * v.powf(0.85) + 0.1;
        let c = [rr * th.cos(), y - 0.05, rr * th.sin()];
        let rad = rng.range(0.08, 0.12);
        let m = 110;
        let mut p = Vec::with_capacity(m); let mut nrm = Vec::with_capacity(m);
        let mut col = Vec::with_capacity(m); let mut t0 = Vec::with_capacity(m);
        let mut start = Vec::with_capacity(m); let mut delay = Vec::with_capacity(m);
        let pal = ORN_PAL[j % ORN_PAL.len()];
        let tt = 9.2 + rng.f32() * 2.0;
        for _ in 0..m {
            let d = normalize([rng.normal(), rng.normal(), rng.normal()]);
            p.push([c[0] + d[0] * rad, c[1] + d[1] * rad, c[2] + d[2] * rad]);
            nrm.push(d); col.push(pal); t0.push(tt); start.push(c);
            delay.push(tree_delay(y, &mut rng));
        }
        cloud.add(&p, &nrm, ORN, &col, &t0, Some(&start), None, Some(&delay), None);
    }

    let r_out = 0.42f32; let r_in = 0.18f32;
    let mut poly = [[0.0f32; 2]; 10];
    for k in 0..10 {
        let ang = std::f32::consts::PI / 2.0 + k as f32 * std::f32::consts::PI / 5.0;
        let rad = if k % 2 == 0 { r_out } else { r_in };
        poly[k] = [rad * ang.cos(), rad * ang.sin()];
    }
    let mut star_p = Vec::new(); let mut star_n = Vec::new();
    let mut star_c = Vec::new(); let mut star_t0 = Vec::new(); let mut star_delay = Vec::new();
    let mut attempts = 0;
    while star_p.len() < 9000 && attempts < 200000 {
        attempts += 1;
        let qx = rng.range(-r_out, r_out); let qy = rng.range(-r_out, r_out);
        let mut inside = false;
        for a in 0..10 {
            let (x1, y1) = (poly[a][0], poly[a][1]);
            let (x2, y2) = (poly[(a + 1) % 10][0], poly[(a + 1) % 10][1]);
            if ((y1 > qy) != (y2 > qy)) && (qx < (x2 - x1) * (qy - y1) / (y2 - y1 + 1e-12) + x1) { inside = !inside; }
        }
        if !inside { continue; }
        let rr = (qx * qx + qy * qy).sqrt();
        let side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
        let zz = side * 0.07 * (1.0 - rr / r_out);
        star_p.push([qx, qy + STAR_Y, zz]);
        star_n.push(normalize([qx * 0.8, qy * 0.8, side * 0.6]));
        let b = 0.45 + 0.25 * (1.0 - rr / r_out);
        star_c.push([1.0 * b, 0.65 * b, 0.18 * b]);
        star_t0.push(T_STAR);
        star_delay.push(2.3 + rng.f32() * 0.3);
    }
    let start_star: Vec<[f32; 3]> = star_p.iter().map(|_| [0.0, STAR_Y, 0.0]).collect();
    cloud.add(&star_p, &star_n, STAR, &star_c, &star_t0, Some(&start_star), None, Some(&star_delay), None);

    let presents = [
        (1.65f32, 0.90f32, 0.55f32, 0.40f32, 0.50f32, [0.55f32, 0.06, 0.08], [0.70f32, 0.52, 0.16], 0.3f32),
        (-1.75, 0.95, 0.46, 0.32, 0.46, [0.10, 0.22, 0.60], [0.65, 0.65, 0.72], -0.4),
        (0.35, 1.95, 0.40, 0.30, 0.40, [0.62, 0.48, 0.12], [0.55, 0.06, 0.08], 0.8),
        (-0.60, -1.90, 0.60, 0.45, 0.55, [0.06, 0.38, 0.18], [0.60, 0.08, 0.08], 0.1),
        (1.80, -1.20, 0.38, 0.55, 0.38, [0.38, 0.12, 0.48], [0.70, 0.52, 0.16], 0.5),
        (-1.45, -0.55, 0.32, 0.25, 0.32, [0.60, 0.60, 0.65], [0.55, 0.06, 0.08], 1.1),
    ];
    for (j, &(px, pz, w, hh, d, body, ribbon, rot)) in presents.iter().enumerate() {
        let mut lp: Vec<[f32; 3]> = Vec::new();
        let mut nn: Vec<[f32; 3]> = Vec::new();
        let dims = [w, hh, d];
        for &(axis, sgn) in &[(0usize, 1.0f32), (0, -1.0), (1, 1.0), (2, 1.0), (2, -1.0)] {
            let other: Vec<usize> = (0..3).filter(|&a| a != axis).collect();
            let m = (dims[other[0]] * dims[other[1]] * 2600.0) as usize + 30;
            for _ in 0..m {
                let mut l = [0.0f32; 3];
                l[other[0]] = rng.range(-0.5, 0.5) * dims[other[0]];
                l[other[1]] = rng.range(-0.5, 0.5) * dims[other[1]];
                l[axis] = sgn * dims[axis] / 2.0;
                let mut n = [0.0f32; 3]; n[axis] = sgn;
                lp.push(l); nn.push(n);
            }
        }
        let m = 160;
        for _ in 0..m {
            let bd = normalize([rng.normal(), rng.normal(), rng.normal()]);
            lp.push([bd[0] * 0.10, hh / 2.0 + 0.05 + bd[1] * 0.06, bd[2] * 0.10]);
            nn.push(bd);
        }
        let mut col = Vec::with_capacity(lp.len());
        for (i, l) in lp.iter().enumerate() {
            let is_rib = if i < lp.len() - m { l[0].abs() < 0.045 || l[2].abs() < 0.045 } else { true };
            let base = if is_rib { ribbon } else { body };
            let mm = rng.range(0.85, 1.05);
            col.push([base[0] * mm, base[1] * mm, base[2] * mm]);
        }
        let c = rot.cos(); let s_ = rot.sin();
        let rotm = [[c, 0.0, -s_], [0.0, 1.0, 0.0], [s_, 0.0, c]];
        let mut p = Vec::with_capacity(lp.len()); let mut nrm = Vec::with_capacity(lp.len());
        for i in 0..lp.len() {
            let l = lp[i]; let n = nn[i];
            p.push([
                l[0] * rotm[0][0] + l[1] * rotm[1][0] + l[2] * rotm[2][0] + px,
                l[0] * rotm[0][1] + l[1] * rotm[1][1] + l[2] * rotm[2][1] + hh / 2.0 + 0.05,
                l[0] * rotm[0][2] + l[1] * rotm[1][2] + l[2] * rotm[2][2] + pz,
            ]);
            nrm.push([
                n[0] * rotm[0][0] + n[1] * rotm[1][0] + n[2] * rotm[2][0],
                n[0] * rotm[0][1] + n[1] * rotm[1][1] + n[2] * rotm[2][1],
                n[0] * rotm[0][2] + n[1] * rotm[1][2] + n[2] * rotm[2][2],
            ]);
        }
        let n = p.len();
        let t0 = vec![10.4 + j as f32 * 0.28; n];
        let start: Vec<[f32; 3]> = p.iter().map(|q| [q[0], q[1] + 3.5, q[2]]).collect();
        let delay: Vec<f32> = (0..n).map(|_| 0.3 + rng.f32() * 0.6 + j as f32 * 0.1).collect();
        cloud.add(&p, &nrm, PRESENT, &col, &t0, Some(&start), None, Some(&delay), None);
    }

    let move_dur: Vec<f32> = cloud.mat.iter().map(|&m| match m {
        GROUND => 1.4, NEEDLE => 0.9, ORN => 0.55, STAR => 0.9, PRESENT => 1.1, TINSEL => 0.7, _ => 0.0,
    }).collect();

    Scene {
        target: cloud.target, normal: cloud.normal, start: cloud.start,
        mat: cloud.mat, col: cloud.col, t0: cloud.t0,
        glyph: cloud.glyph, delay: cloud.delay, seq: cloud.seq, move_dur,
    }
}

struct Sky { c: Vec<usize>, r: Vec<usize>, g: Vec<char>, b: Vec<f32>, ph: Vec<f32>, sp: Vec<f32> }
struct SnowData { x: Vec<f32>, z: Vec<f32>, y: Vec<f32>, sp: Vec<f32>, ph: Vec<f32>, g: Vec<char> }
struct BurstData { dir: Vec<[f32; 3]>, col: Vec<[f32; 3]>, g: Vec<char>, ph: Vec<f32> }

struct Renderer {
    cols: usize, rows: usize,
    focal: f32, zoom: f32, pattern_shift: i32,
    sky: Sky, snow: SnowData, burst: BurstData,
    trail_jit: Vec<[f32; 3]>, trail_g: Vec<char>,
    comet_pos: Option<[f32; 3]>,
}

impl Renderer {
    fn new(cols: usize, rows: usize) -> Self {
        let mut rng = Rng::new(5);
        let ns = 380;
        let mut sky = Sky { c: Vec::with_capacity(ns), r: Vec::with_capacity(ns),
            g: Vec::with_capacity(ns), b: Vec::with_capacity(ns),
            ph: Vec::with_capacity(ns), sp: Vec::with_capacity(ns) };
        for _ in 0..ns {
            sky.c.push((rng.f32() * cols as f32) as usize);
            sky.r.push((rng.f32() * rows as f32) as usize);
            sky.g.push(*rng.choice(&['.', ' ', '+', '*', '\'']));
            sky.b.push(rng.range(0.15, 0.55));
            sky.ph.push(rng.range(0.0, 6.28));
            sky.sp.push(rng.range(0.5, 2.5));
        }
        let nsn = 1400;
        let mut snow = SnowData { x: Vec::with_capacity(nsn), z: Vec::with_capacity(nsn),
            y: Vec::with_capacity(nsn), sp: Vec::with_capacity(nsn),
            ph: Vec::with_capacity(nsn), g: Vec::with_capacity(nsn) };
        for _ in 0..nsn {
            snow.x.push(rng.range(-5.0, 5.0)); snow.z.push(rng.range(-5.0, 5.0));
            snow.y.push(rng.range(0.0, 7.5)); snow.sp.push(rng.range(0.35, 0.8));
            snow.ph.push(rng.range(0.0, 6.28)); snow.g.push(*rng.choice(SNOW_CHARS));
        }
        let nb = 420;
        let mut burst = BurstData { dir: Vec::with_capacity(nb), col: Vec::with_capacity(nb),
            g: Vec::with_capacity(nb), ph: Vec::with_capacity(nb) };
        for _ in 0..nb {
            let d = normalize([rng.normal(), rng.normal(), rng.normal()]);
            let scale = rng.range(0.8, 3.6);
            burst.dir.push([d[0] * scale, d[1] * scale, d[2] * scale]);
            if rng.f32() < 0.6 { burst.col.push([0.85, 0.60, 0.20]); } else { burst.col.push([0.85, 0.80, 0.72]); }
            burst.g.push(*rng.choice(SPARK_CHARS));
            burst.ph.push(rng.range(0.0, 6.28));
        }
        let mut trail_jit = Vec::with_capacity(160); let mut trail_g = Vec::with_capacity(160);
        for _ in 0..160 {
            trail_jit.push([rng.normal() * 0.05, rng.normal() * 0.05, rng.normal() * 0.05]);
            trail_g.push(*rng.choice(SPARK_CHARS));
        }
        Renderer { cols, rows, focal: FOCAL, zoom: 1.0, pattern_shift: 0,
            sky, snow, burst, trail_jit, trail_g, comet_pos: None }
    }

    fn light_state(&self, t: f32, seq: f32, base_col: [f32; 3]) -> (f32, [f32; 3], char) {
        let garland = seq >= 0.0;
        let i = seq.max(0.0);
        let pattern = if t > 12.0 { ((t / 3.5) as i32 + self.pattern_shift).rem_euclid(4) } else { 0 };
        let (b, col) = match pattern {
            0 => { let v = (0.5 + 0.5 * (t * 4.5 - i * 0.45).sin()).powi(4); (0.15 + 0.70 * v, base_col) }
            1 => { let b = if ((i as i32) + (t * 2.5) as i32) % 2 == 0 { 0.85 } else { 0.12 }; (b, base_col) }
            2 => { let idx = (((i as i32) + (t * 8.0) as i32).rem_euclid(LIGHT_PAL.len() as i32)) as usize; (0.85, LIGHT_PAL[idx]) }
            _ => { let b = if (t * 7.0 + i * 2.39).sin() > 0.55 { 0.85 } else { 0.18 }; (b, base_col) }
        };
        if garland {
            let ch = if b > 0.6 { '@' } else { 'o' };
            (b, col, ch)
        } else {
            let ph = -1.0 - seq;
            let fairy = 0.18 + 0.62 * (t * (1.5 + ph * 0.3) + ph * 7.0).sin().max(0.0).powi(3);
            let ch = if fairy > 0.6 { '*' } else { '+' };
            (fairy, base_col, ch)
        }
    }

    fn rotate(v: [f32; 3], yaw: f32, pitch: f32) -> [f32; 3] {
        let cy = yaw.cos(); let sy = yaw.sin();
        let cp = pitch.cos(); let sp = pitch.sin();
        let xr = v[0] * cy - v[2] * sy;
        let zr = v[0] * sy + v[2] * cy;
        [xr, v[1] * cp + zr * sp, -v[1] * sp + zr * cp]
    }

    fn project(&self, pos: [f32; 3], yaw: f32, pitch: f32) -> (f32, f32, f32) {
        let v = Self::rotate([pos[0], pos[1] - SCENE_LIFT, pos[2]], yaw, pitch);
        let zc = v[2] + CAM_DIST;
        let f = self.focal * self.zoom;
        (W as f32 / 2.0 + v[0] * f / zc, H as f32 * 0.5 - v[1] * f / zc, zc)
    }

    fn project_cell(&self, pos: [f32; 3], yaw: f32, pitch: f32) -> Option<(usize, usize, f32)> {
        let (sx, sy, zc) = self.project(pos, yaw, pitch);
        let c = (sx / CW as f32) as i32;
        let r = (sy / CH as f32) as i32;
        if c < 0 || c >= self.cols as i32 || r < 0 || r >= self.rows as i32 || zc <= 0.5 { return None; }
        Some((c as usize, r as usize, zc))
    }
}

struct Canvas {
    buf: Vec<u32>,
    w: usize,
    h: usize,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self { Canvas { buf: vec![BG; w * h], w, h } }
    fn clear(&mut self) { for px in self.buf.iter_mut() { *px = BG; } }
    fn put(&mut self, x: i32, y: i32, col: u32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let idx = y as usize * self.w + x as usize;
        let old = self.buf[idx];
        let r = (col >> 16) & 0xFF;
        let g = (col >> 8) & 0xFF;
        let b = col & 0xFF;
        let or = (old >> 16) & 0xFF;
        let og = (old >> 8) & 0xFF;
        let ob = old & 0xFF;
        let nr = (or + r).min(255);
        let ng = (og + g).min(255);
        let nb = (ob + b).min(255);
        self.buf[idx] = (nr << 16) | (ng << 8) | nb;
    }
    fn draw_glyph(&mut self, ch: char, x: i32, y: i32, rgb: (u8, u8, u8), scale: usize) {
        let bits = match font8x8::BASIC_FONTS.get(ch) {
            Some(b) => b,
            None => return,
        };
        let col = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.2 as u32);
        for (row, byte) in bits.iter().enumerate() {
            for bit in 0..8 {
                if byte & (1 << bit) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            self.put(x + (bit as i32) * scale as i32 + sx as i32,
                                     y + (row as i32) * scale as i32 + sy as i32, col);
                        }
                    }
                }
            }
        }
    }
    fn draw_glyph_replace(&mut self, ch: char, x: i32, y: i32, rgb: (u8, u8, u8), scale: usize) {
        let bits = match font8x8::BASIC_FONTS.get(ch) {
            Some(b) => b,
            None => return,
        };
        let col = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.2 as u32);
        for (row, byte) in bits.iter().enumerate() {
            for bit in 0..8 {
                if byte & (1 << bit) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = x + (bit as i32) * scale as i32 + sx as i32;
                            let py = y + (row as i32) * scale as i32 + sy as i32;
                            if px < 0 || py < 0 || px >= self.w as i32 || py >= self.h as i32 { continue; }
                            self.buf[py as usize * self.w + px as usize] = col;
                        }
                    }
                }
            }
        }
    }
}

pub fn run_tree() {
    let scene = build_tree();

    let mut window = Window::new(
        "Сhristmas tree",
        W, H,
        WindowOptions { resize: true, ..WindowOptions::default() },
    ).expect("window");
    window.limit_update_rate(Some(Duration::from_micros(16667)));

    let mut canvas = Canvas::new(W, H);
    let mut renderer = Renderer::new(W / CW, H / CH);

    let mut t: f32 = 0.0;
    let mut yaw: f32 = 0.4;
    let mut pitch: f32 = 0.22;
    let mut paused = false;
    let mut dragging = false;
    let mut last_mouse = Instant::now();
    let mut last = Instant::now();

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;

        if window.is_key_pressed(Key::Space, KeyRepeat::No) { paused = !paused; }
        if window.is_key_pressed(Key::R, KeyRepeat::No) { t = 0.0; }
        if window.is_key_pressed(Key::L, KeyRepeat::No) {
            renderer.pattern_shift = (renderer.pattern_shift + 1).rem_euclid(4);
        }
        if window.is_key_down(Key::Up) { pitch = (pitch + dt).min(0.9); }
        if window.is_key_down(Key::Down) { pitch = (pitch - dt).max(-0.2); }

        if let Some((_mx, my)) = window.get_mouse_pos(MouseMode::Clamp) {
            if window.get_mouse_down(MouseButton::Left) {
                if dragging {
                    if let Some((_, dy)) = window.get_mouse_pos(MouseMode::Discard) {
                        pitch = (pitch + (dy - my) * 0.005).clamp(-0.2, 0.9);
                    }
                }
                dragging = true;
                last_mouse = Instant::now();
            } else { dragging = false; }
        }

        let scroll = window.get_scroll_wheel().map(|(_, y)| y).unwrap_or(0.0);
        if scroll > 0.0 { renderer.zoom = (renderer.zoom * 1.1).min(2.0); }
        if scroll < 0.0 { renderer.zoom = (renderer.zoom / 1.1).max(0.5); }

        if !paused {
            t = (t + dt) % LOOP;
            if !dragging && last_mouse.elapsed().as_secs_f32() > 2.0 {
                yaw += AUTO_SPIN * dt;
            }
        }

        canvas.clear();
        draw_frame(&mut canvas, &scene, &mut renderer, t, yaw, pitch);

        window.update_with_buffer(&canvas.buf, W, H).unwrap();
    }
}

fn draw_frame(canvas: &mut Canvas, scene: &Scene, renderer: &mut Renderer, t: f32, yaw: f32, pitch: f32) {
    let cols = W / CW;
    let rows = H / CH;
    let mut zbuf = vec![f32::INFINITY; cols * rows];
    let mut mat_buf = vec![0u8; cols * rows];

    for i in 0..renderer.sky.c.len() {
        let c = renderer.sky.c[i]; let r = renderer.sky.r[i];
        if c >= cols || r >= rows { continue; }
        let b = renderer.sky.b[i] * (0.55 + 0.45 * (t * renderer.sky.sp[i] + renderer.sky.ph[i]).sin());
        let r8 = (b * 0.75 * 200.0) as u8;
        let g8 = (b * 0.82 * 200.0) as u8;
        let b8 = (b * 0.95 * 200.0) as u8;
        canvas.draw_glyph(renderer.sky.g[i], c as i32 * CW as i32, r as i32 * CH as i32, (r8, g8, b8), FONT_SCALE);
    }

    let n = scene.target.len();
    for i in 0..n {
        let t0 = scene.t0[i];
        if t < t0 { continue; }
        let mat = scene.mat[i];
        let dur = scene.move_dur[i];
        let k = if dur > 0.0 { ((t - t0) / dur).clamp(0.0, 1.0) } else { 1.0 };
        let e = match mat {
            PRESENT => ease_out_bounce(k),
            NEEDLE | ORN | STAR | TINSEL => ease_out_back(k),
            _ => ease_out_cubic(k),
        };
        let mut pos = [
            scene.start[i][0] + (scene.target[i][0] - scene.start[i][0]) * e,
            scene.start[i][1] + (scene.target[i][1] - scene.start[i][1]) * e,
            scene.start[i][2] + (scene.target[i][2] - scene.start[i][2]) * e,
        ];
        let mut vis = ((t - t0) / 0.25).clamp(0.0, 1.0);
        let mut col = scene.col[i];
        let mut glyph = if scene.glyph[i] >= 0 { Some(CHARSET[scene.glyph[i] as usize]) } else { None };
        let mut normal = scene.normal[i];

        if mat == STAR {
            let a = t * 1.4; let ca = a.cos(); let sa = a.sin();
            let lx = pos[0]; let ly = pos[1] - STAR_Y; let lz = pos[2];
            pos = [lx * ca - lz * sa, ly + STAR_Y, lx * sa + lz * ca];
            normal = [
                normal[0] * ca - normal[2] * sa,
                normal[1],
                normal[0] * sa + normal[2] * ca,
            ];
            let m = 0.85 + 0.15 * (t * 6.0).sin();
            col = [col[0] * m, col[1] * m, col[2] * m];
        }

        if mat == LIGHT {
            let (b, lc, ch) = renderer.light_state(t, scene.seq[i], scene.col[i]);
            col = [lc[0] * b, lc[1] * b, lc[2] * b];
            glyph = Some(ch);
        }

        if mat == TINSEL {
            let shimmer = 0.70 + 0.30 * (t * 5.0 + scene.seq[i] * 0.0 + scene.delay[i] * 3.0).sin();
            col = [col[0] * shimmer, col[1] * shimmer, col[2] * shimmer];
            if scene.glyph[i] >= 0 {
                glyph = Some(CHARSET[scene.glyph[i] as usize]);
            }
        }

        let age = (t - t0).max(0.0);
        let flash = if t >= t0 && (mat == LIGHT || mat == STAR) {
            (-age * 6.0).exp() * 0.15
        } else { 0.0 };

        let f = if mat != GROUND { ((t - T_DISSOLVE - scene.delay[i]) / 2.2).clamp(0.0, 1.0) } else { 0.0 };
        if f > 0.0 {
            let r = (pos[0] * pos[0] + pos[2] * pos[2]).sqrt();
            let th = pos[2].atan2(pos[0]) + f * f * 5.0 + f * 1.5;
            let r2 = r * (1.0 + f * 1.8) + f * 0.4;
            pos = [r2 * th.cos(), pos[1] + f * f * 3.5 + f * 0.4, r2 * th.sin()];
            let w = [0.40, 0.46, 0.58];
            col = [col[0] + (w[0] - col[0]) * f, col[1] + (w[1] - col[1]) * f, col[2] + (w[2] - col[2]) * f];
            vis *= 1.0 - f.powf(1.5);
        }
        if mat == GROUND { vis *= 1.0 - smoothstep(T_DISSOLVE + 2.0, T_DISSOLVE + 4.5, t); }
        if vis <= 0.04 { continue; }

        let (sx, sy, zc) = renderer.project(pos, yaw, pitch);
        let c = (sx / CW as f32) as i32;
        let r = (sy / CH as f32) as i32;
        if c < 0 || c >= cols as i32 || r < 0 || r >= rows as i32 || zc <= 0.5 { continue; }
        let cell = r as usize * cols + c as usize;
        if zc >= zbuf[cell] { continue; }
        zbuf[cell] = zc;
        mat_buf[cell] = mat;

        let n_world = Renderer::rotate(normal, yaw, pitch);
        let l_dir = [-0.5f32, 0.8, -0.6];
        let lam = (n_world[0] * l_dir[0] + n_world[1] * l_dir[1] + n_world[2] * l_dir[2]).clamp(0.0, 1.0);
        let emissive = mat == LIGHT || mat == STAR || mat == SPARK || mat == TINSEL;
        let fog = (1.10 - (zc - (CAM_DIST - 3.0)) / 10.0).clamp(0.40, 1.0);

        let shade = if mat == GROUND || mat == SNOW {
            0.85
        } else if emissive {
            0.70
        } else {
            0.10 + 1.75 * lam
        };
        let fog_k = if emissive { fog.max(0.70) } else { fog };

        let mut rgb = [col[0] * shade * fog_k, col[1] * shade * fog_k, col[2] * shade * fog_k];
        for k in 0..3 { rgb[k] += flash * [1.0, 0.95, 0.8][k]; }

        let mut tm = [0.0f32; 3];
        for k in 0..3 {
            let v = rgb[k].max(0.0);
            if emissive {
                tm[k] = (v / (1.0 + v * 2.5) * 1.6).min(0.85);
            } else {
                tm[k] = v.min(0.95);
            }
        }

        let ch = if let Some(gc) = glyph {
            gc
        } else if mat == NEEDLE {
            let ti = (c as usize + (r as usize) * 3) % TEXT.chars().count();
            TEXT.chars().nth(ti).unwrap_or(' ')
        } else {
            let ri = ((lam * 0.85 + 0.15) * (RAMP.len() - 1) as f32).clamp(0.0, (RAMP.len() - 1) as f32) as usize;
            RAMP[ri]
        };
        let r8 = (tm[0] * 255.0).clamp(0.0, 255.0) as u8;
        let g8 = (tm[1] * 255.0).clamp(0.0, 255.0) as u8;
        let b8 = (tm[2] * 255.0).clamp(0.0, 255.0) as u8;
        if r8 as u32 + g8 as u32 + b8 as u32 == 0 { continue; }

        if mat == NEEDLE {
            canvas.draw_glyph_replace(ch, c * CW as i32, r * CH as i32, (r8, g8, b8), FONT_SCALE);
        } else {
            canvas.draw_glyph(ch, c * CW as i32, r * CH as i32, (r8, g8, b8), FONT_SCALE);
        }
    }

    for i in 0..renderer.snow.x.len() {
        let sy_world = (renderer.snow.y[i] - t * renderer.snow.sp[i]).rem_euclid(7.5);
        let p = [
            renderer.snow.x[i] + 0.25 * (t * 0.8 + renderer.snow.ph[i]).sin(),
            sy_world,
            renderer.snow.z[i] + 0.2 * (t * 0.6 + renderer.snow.ph[i]).cos(),
        ];
        let (sx, sy, zc) = renderer.project(p, yaw, pitch);
        let c = (sx / CW as f32) as i32;
        let r = (sy / CH as f32) as i32;
        if c < 0 || c >= cols as i32 || r < 0 || r >= rows as i32 { continue; }
        let cell = r as usize * cols + c as usize;
        if zc >= zbuf[cell] { continue; }
        zbuf[cell] = zc;
        let v = ((sy_world / 0.4).clamp(0.0, 1.0) * ((7.5 - sy_world) / 0.8).clamp(0.0, 1.0) * 200.0) as u8;
        if v == 0 { continue; }
        let rr = (0.55 * v as f32) as u8;
        let gg = (0.62 * v as f32) as u8;
        let bb = (0.78 * v as f32) as u8;
        canvas.draw_glyph(renderer.snow.g[i], c * CW as i32, r * CH as i32, (rr, gg, bb), FONT_SCALE);
    }

    let tiers_arr = tiers();
    if T_COMET.0 - 0.3 <= t && t <= T_COMET.1 + 0.4 {
        let sh = ((t - T_COMET.0) / (T_COMET.1 - T_COMET.0)).clamp(0.0, 1.0);
        let fade = 1.0 - smoothstep(T_COMET.1, T_COMET.1 + 0.4, t);
        for k in 0..160 {
            let s = sh - (k as f32 / 159.0) * 0.075;
            if s < 0.0 { continue; }
            let sc = spiral(s.clamp(0.0, 1.0), &tiers_arr, 5.5);
            let j = renderer.trail_jit[k];
            let lj = 0.2 + (k as f32 / 159.0) * 1.3;
            let p = [sc[0] * 1.12 + j[0] * lj, sc[1] + j[1] * lj, sc[2] * 1.12 + j[2] * lj];
            let (sx, sy, zc) = renderer.project(p, yaw, pitch);
            let c = (sx / CW as f32) as i32; let r = (sy / CH as f32) as i32;
            if c < 0 || c >= cols as i32 || r < 0 || r >= rows as i32 { continue; }
            let cell = r as usize * cols + c as usize;
            if zc >= zbuf[cell] { continue; }
            zbuf[cell] = zc;
            let b = (1.0 - k as f32 / 159.0).powf(1.5) * fade;
            let ch = if k < 6 { '@' } else { renderer.trail_g[k] };
            let r8 = (0.55 * b * 160.0).min(200.0) as u8;
            let g8 = (0.55 * b * 160.0).min(200.0) as u8;
            let b8 = (0.40 * b * 160.0).min(200.0) as u8;
            canvas.draw_glyph(ch, c * CW as i32, r * CH as i32, (r8, g8, b8), FONT_SCALE);
        }
        renderer.comet_pos = if sh < 1.0 {
            let sc = spiral(sh, &tiers_arr, 5.5);
            Some([sc[0] * 1.12, sc[1], sc[2] * 1.12])
        } else { None };
    } else { renderer.comet_pos = None; }

    for &(tb, centre) in &[(T_STAR, [0.0, STAR_Y, 0.0]), (T_DISSOLVE + 2.6, [0.0, STAR_Y + 3.2, 0.0])] {
        let kb = t - tb;
        if kb < 0.0 || kb > 2.8 { continue; }
        let g = 1.0 - (-kb * 2.5).exp();
        for i in 0..renderer.burst.dir.len() {
            let d = renderer.burst.dir[i];
            let p = [
                centre[0] + d[0] * g / 2.5 * 2.2,
                centre[1] + d[1] * g / 2.5 * 2.2 - 0.35 * kb * kb,
                centre[2] + d[2] * g / 2.5 * 2.2,
            ];
            let (sx, sy, zc) = renderer.project(p, yaw, pitch);
            let c = (sx / CW as f32) as i32; let r = (sy / CH as f32) as i32;
            if c < 0 || c >= cols as i32 || r < 0 || r >= rows as i32 { continue; }
            let cell = r as usize * cols + c as usize;
            if zc >= zbuf[cell] { continue; }
            zbuf[cell] = zc;
            let bv = (1.0 - kb / 2.8).powf(1.3)
                * (0.5 + 0.5 * if (t * 20.0 + renderer.burst.ph[i]).sin() > -0.3 { 1.0 } else { 0.0 });
            let col = renderer.burst.col[i];
            let m = 0.45;
            canvas.draw_glyph(renderer.burst.g[i], c * CW as i32, r * CH as i32,
                              ((col[0] * bv * m * 200.0) as u8, (col[1] * bv * m * 200.0) as u8, (col[2] * bv * m * 200.0) as u8), FONT_SCALE);
        }
    }
}