use font8x8::UnicodeFonts;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::time::{Duration, Instant};

const W: usize = 1100;
const H: usize = 900;
const CW: usize = 10;
const CH: usize = 18;
const FONT_SCALE: usize = 2;

const PHRASE: &str = "The Love ";
const TAU: f32 = 6.2831855;
const CAM_DIST: f32 = 7.0;
const HEAD: f32 = 0.56;
const STEM_LEN: f32 = 2.4;
const BG: u32 = 0x0003050A;
const BG_TEXT: (u8, u8, u8) = (0, 0, 0);

const MAT_PETAL: usize = 0;
const MAT_RIM: usize = 1;
const MAT_SEPAL: usize = 2;
const MAT_STEM: usize = 3;
const MAT_LEAF: usize = 4;
const MAT_VEIN: usize = 5;
const MAT_THORN: usize = 6;

const PALETTE: [[[f32; 3]; 3]; 7] = [
    [[35.0, 0.0, 8.0], [140.0, 10.0, 28.0], [220.0, 48.0, 62.0]],
    [[70.0, 3.0, 18.0], [180.0, 32.0, 52.0], [230.0, 100.0, 110.0]],
    [[7.0, 38.0, 15.0], [30.0, 105.0, 42.0], [95.0, 170.0, 82.0]],
    [[7.0, 42.0, 16.0], [35.0, 112.0, 46.0], [110.0, 180.0, 92.0]],
    [[5.0, 32.0, 12.0], [24.0, 108.0, 40.0], [110.0, 190.0, 92.0]],
    [[24.0, 76.0, 32.0], [76.0, 160.0, 80.0], [160.0, 220.0, 140.0]],
    [[32.0, 14.0, 10.0], [72.0, 36.0, 26.0], [120.0, 72.0, 48.0]],
];

#[derive(Clone, Copy)]
struct Pt {
    px: f32, py: f32, pz: f32,
    nx: f32, ny: f32, nz: f32,
    mat: usize,
    shade: f32,
}

fn char_for_phrase(i: usize) -> char {
    PHRASE.chars().nth(i % PHRASE.chars().count()).unwrap_or(' ')
}

fn smoothstep(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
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
        self.buf[y as usize * self.w + x as usize] = col;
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
}

struct Sparkle {
    x: f32,
    y: f32,
    z: f32,
    phase: f32,
    speed: f32,
    size: f32,
}

struct ScreenStar {
    col: usize,
    row: usize,
    phase: f32,
    speed: f32,
    bright: f32,
    glyph: char,
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self { Rng(seed) }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0
    }
    fn f32(&mut self) -> f32 { ((self.next_u64() >> 33) as f32) / ((1u64 << 31) as f32) }
    fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f32() }
}

fn build_sparkles() -> Vec<Sparkle> {
    let mut rng = Rng::new(42);
    let mut v = Vec::with_capacity(220);
    for _ in 0..220 {
        let theta = rng.range(0.0, TAU);
        let phi = rng.range(-1.2, 1.2);
        let r = rng.range(1.6, 4.2);
        let x = r * phi.cos() * theta.cos();
        let z = r * phi.cos() * theta.sin();
        let y = r * phi.sin() * 0.9 + 0.2;
        v.push(Sparkle {
            x, y, z,
            phase: rng.range(0.0, TAU),
            speed: rng.range(0.4, 1.6),
            size: rng.range(0.6, 1.4),
        });
    }
    v
}

fn build_screen_stars(cols: usize, rows: usize) -> Vec<ScreenStar> {
    let mut rng = Rng::new(2024);
    let mut v = Vec::with_capacity(cols * rows / 8);
    let count = (cols * rows / 8).max(80);
    for _ in 0..count {
        let col = (rng.f32() * cols as f32) as usize;
        let row = (rng.f32() * rows as f32) as usize;
        let glyph = match rng.f32() {
            x if x < 0.45 => '.',
            x if x < 0.75 => '+',
            x if x < 0.93 => '*',
            _ => '\'',
        };
        v.push(ScreenStar {
            col: col.min(cols - 1),
            row: row.min(rows - 1),
            phase: rng.range(0.0, TAU),
            speed: rng.range(0.5, 3.0),
            bright: rng.range(0.3, 1.0),
            glyph,
        });
    }
    v
}

fn glow_mask_for(ch: char, radius: i32) -> Option<Vec<f32>> {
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
    Some(mask)
}

pub fn run_rose() {
    let cols = W / CW;
    let rows = H / CH;

    let light = norm3([-0.45, 0.60, 0.66]);
    let half_v = norm3([light[0], light[1] + 1.0, light[2]]);
    let static_pts = build_static(STEM_LEN);
    let sparkles = build_sparkles();
    let screen_stars = build_screen_stars(cols, rows);

    let mut phrase_idx = vec![0usize; cols * rows];
    for y in 0..rows {
        for x in 0..cols {
            phrase_idx[y * cols + x] = y * cols + x;
        }
    }

    let glow_radius: i32 = 5;
    let mut glow_cache: std::collections::HashMap<char, Vec<f32>> = std::collections::HashMap::new();

    let mut window = Window::new(
        "Rose",
        W, H,
        WindowOptions { resize: true, ..WindowOptions::default() },
    ).expect("window");
    window.limit_update_rate(Some(Duration::from_micros(16667)));

    let mut canvas = Canvas::new(W, H);
    let mut time_accum: f32 = 0.0;
    let mut last = Instant::now();
    let mut yaw_off: f32 = 0.0;
    let mut dragging = false;
    let mut last_mouse = Instant::now();
    let mut paused = false;

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;

        if window.is_key_pressed(Key::Space, KeyRepeat::No) { paused = !paused; }
        if window.is_key_pressed(Key::R, KeyRepeat::No) { time_accum = 0.0; }

        if let Some((_mx, my)) = window.get_mouse_pos(MouseMode::Clamp) {
            if window.get_mouse_down(MouseButton::Left) {
                if dragging {
                    if let Some((_, dy)) = window.get_mouse_pos(MouseMode::Discard) {
                        yaw_off += (dy - my) * 0.005;
                    }
                }
                dragging = true;
                last_mouse = Instant::now();
            } else { dragging = false; }
        }

        if !paused {
            time_accum += dt;
        }
        let t = time_accum;

        let bloom = smoothstep(((t - 1.5) / 8.0).clamp(0.0, 1.0));
        let yaw = 0.7 + 0.35 * t + yaw_off;
        let elev: f32 = 0.62;
        let cy = yaw.cos();
        let sy = yaw.sin();
        let ce = elev.cos();
        let se = elev.sin();
        let aspect: f32 = 2.0;

        let top: f32 = 0.72;
        let bottom: f32 = -STEM_LEN * ce * CAM_DIST / (CAM_DIST + STEM_LEN * se) - 0.1;
        let usable = rows as f32 - 2.0;
        let mut ky = usable / (top - bottom);
        let mut kx = ky * aspect;
        if kx * 1.9 > cols as f32 - 2.0 {
            kx = (cols as f32 - 2.0) / 1.9;
            ky = kx / aspect;
        }
        let row0 = 1.0 + (usable - (top - bottom) * ky) / 2.0 + top * ky;

        let mut lum_buf = vec![0.0f32; cols * rows];
        let mut mat_buf = vec![usize::MAX; cols * rows];
        let mut shade_buf = vec![0.0f32; cols * rows];
        let mut spec_buf = vec![0.0f32; cols * rows];
        let mut zbuf = vec![f32::NEG_INFINITY; cols * rows];

        let mut emit = |p: Pt| {
            let x1 = p.px * cy - p.py * sy;
            let y1 = p.px * sy + p.py * cy;
            let cam_x = x1;
            let cam_d = -y1 * ce + p.pz * se;
            let cam_u = y1 * se + p.pz * ce;
            let f = CAM_DIST / (CAM_DIST - cam_d);
            let ci = (cols as f32 / 2.0 + cam_x * f * kx).round() as i32;
            let ri = (row0 - cam_u * f * ky).round() as i32;
            if ci < 0 || ci >= cols as i32 || ri < 0 || ri >= rows as i32 { return; }
            let cell = ri as usize * cols + ci as usize;
            if cam_d > zbuf[cell] {
                zbuf[cell] = cam_d;
                let nx1 = p.nx * cy - p.ny * sy;
                let ny1 = p.nx * sy + p.ny * cy;
                let mut cnx = nx1;
                let mut cnd = -ny1 * ce + p.nz * se;
                let mut cnu = ny1 * se + p.nz * ce;
                let flip = if cnd < 0.0 { -1.0 } else { 1.0 };
                cnx *= flip; cnd *= flip; cnu *= flip;
                let diff = (cnx * light[0] + cnd * light[1] + cnu * light[2]).max(0.0);
                let spec = (cnx * half_v[0] + cnd * half_v[1] + cnu * half_v[2]).max(0.0).powf(64.0);
                let mut lum = 0.10 + 0.80 * diff * p.shade + 0.04 * spec * p.shade;
                if p.mat == MAT_RIM { lum += 0.06; }
                if p.mat == MAT_VEIN { lum += 0.05; }
                let lum = lum.clamp(0.0, 1.0);
                lum_buf[cell] = lum;
                mat_buf[cell] = p.mat;
                shade_buf[cell] = p.shade;
                spec_buf[cell] = spec;
            }
        };

        let nx_pet: usize = 34;
        let nt_pet: usize = 1400;
        let th0 = -2.0 * std::f32::consts::PI;
        let th1 = 15.0 * std::f32::consts::PI;
        let s_span = th1 - th0;

        let mut px_pet = vec![0.0f32; nx_pet * nt_pet];
        let mut py_pet = vec![0.0f32; nx_pet * nt_pet];
        let mut pz_pet = vec![0.0f32; nx_pet * nt_pet];
        let mut shade_pet = vec![0.0f32; nx_pet * nt_pet];
        let mut mat_pet = vec![MAT_PETAL; nx_pet * nt_pet];

        for i in 0..nx_pet {
            let x = i as f32 / (nx_pet - 1) as f32;
            for j in 0..nt_pet {
                let th = th0 + (j as f32 / (nt_pet - 1) as f32) * s_span;
                let s = (th - th0) / s_span;
                let m = (3.6 * th).rem_euclid(TAU) / std::f32::consts::PI;
                let outline = 1.0 - 0.5 * (1.25 * (1.0 - m).powi(2) - 0.25).powi(2);
                let phi_open = 0.88 * (std::f32::consts::PI / 2.0) * (-th / (8.0 * std::f32::consts::PI)).exp();
                let phi_bud = 0.12 + 0.32 * (1.0 - s).powi(2);
                let local = smoothstep((bloom * 1.4 - s * 0.4).clamp(0.0, 1.0));
                let mut phi = phi_bud + (phi_open - phi_bud) * local;
                phi += 0.035 * (1.7 * t + th * 0.6).sin() * local;
                let curl = 1.95653 * x.powi(2) * (1.27689 * x - 1.0).powi(2) * phi.sin();
                let r_raw = outline * (x * phi.sin() + curl * phi.cos());
                let z_raw = outline * (x * phi.cos() - curl * phi.sin());
                let bud_r = bud_radius(x, s) + 0.05 * (1.0 - s).powi(3) * x.powi(4);
                let bud_z = 1.05 * x * (0.88 + 0.12 * outline);
                let r = (bud_r + (r_raw - bud_r) * local) * HEAD;
                let z = (bud_z + (z_raw - bud_z) * local) * HEAD;
                let idx = i * nt_pet + j;
                px_pet[idx] = r * th.sin();
                py_pet[idx] = r * th.cos();
                pz_pet[idx] = z;
                let crease = (outline - 0.5) / 0.5;
                shade_pet[idx] = (0.42 + 0.58 * x.powf(0.6)) * (0.65 + 0.35 * crease) * (1.0 - 0.3 * s * local);
                mat_pet[idx] = if x > 0.93 { MAT_RIM } else { MAT_PETAL };
            }
        }
        let normals_pet = grid_normals(&px_pet, &py_pet, &pz_pet, nx_pet, nt_pet);
        for i in 0..nx_pet {
            for j in 0..nt_pet {
                let idx = i * nt_pet + j;
                let n = normals_pet[idx];
                emit(Pt {
                    px: px_pet[idx], py: py_pet[idx], pz: pz_pet[idx],
                    nx: n[0], ny: n[1], nz: n[2],
                    mat: mat_pet[idx], shade: shade_pet[idx],
                });
            }
        }

        let sep_k = smoothstep((bloom * 1.6).clamp(0.0, 1.0));
        let n_s = 30;
        let n_v = 7;
        for i in 0..5 {
            let a = i as f32 * TAU / 5.0 + 0.4;
            let radial = [a.cos(), a.sin(), 0.0];
            let side = [-a.sin(), a.cos(), 0.0];
            let mut spx = vec![0.0f32; n_s * n_v];
            let mut spy = vec![0.0f32; n_s * n_v];
            let mut spz = vec![0.0f32; n_s * n_v];
            for si in 0..n_s {
                let s = si as f32 / (n_s - 1) as f32;
                let xb = 0.45 * s;
                let rho_raw = (bud_radius(xb, 0.0) + 0.03) * (1.0 - sep_k) + (0.06 + 0.45 * s) * sep_k;
                let z_raw = 1.05 * xb * (1.0 - sep_k) + (-0.03 - 0.10 * s - 0.22 * s * s) * sep_k;
                let rho = rho_raw * HEAD;
                let z = z_raw * HEAD;
                let wdt = (0.085 * (std::f32::consts::PI * s.powf(0.6)).sin() * (1.0 - 0.5 * s) + 0.004) * HEAD;
                for vi in 0..n_v {
                    let v = -1.0 + 2.0 * vi as f32 / (n_v - 1) as f32;
                    let idx = si * n_v + vi;
                    spx[idx] = rho * radial[0] + v * wdt * side[0];
                    spy[idx] = rho * radial[1] + v * wdt * side[1];
                    spz[idx] = rho * radial[2] + v * wdt * side[2] + z;
                }
            }
            let nn = grid_normals(&spx, &spy, &spz, n_s, n_v);
            for k in 0..n_s * n_v {
                emit(Pt {
                    px: spx[k], py: spy[k], pz: spz[k],
                    nx: nn[k][0], ny: nn[k][1], nz: nn[k][2],
                    mat: MAT_SEPAL, shade: 0.85,
                });
            }
        }

        for p in &static_pts {
            emit(*p);
        }

        let mut blurred = lum_buf.clone();
        let br = 2;
        for _ in 0..2 {
            let mut tmp = vec![0f32; cols * rows];
            box_blur(&blurred, &mut tmp, cols, rows, br);
            blurred = tmp;
        }

        let mut star_buf = vec![0.0f32; cols * rows];
        let mut star_char = vec![0u8; cols * rows];

        for s in &sparkles {
            let x1 = s.x * cy - s.z * sy;
            let y1 = s.x * sy + s.z * cy;
            let cam_x = x1;
            let cam_d = -y1 * ce + s.y * se;
            let cam_u = y1 * se + s.y * ce;
            let f = CAM_DIST / (CAM_DIST - cam_d);
            if CAM_DIST - cam_d < 0.5 { continue; }
            let ci = (cols as f32 / 2.0 + cam_x * f * kx).round() as i32;
            let ri = (row0 - cam_u * f * ky).round() as i32;
            if ci < 0 || ci >= cols as i32 || ri < 0 || ri >= rows as i32 { continue; }
            let cell = ri as usize * cols + ci as usize;
            if cam_d > zbuf[cell] { continue; }
            let tw = ((t * s.speed + s.phase).sin() * 0.5 + 0.5).powf(2.5);
            let bright = tw * s.size;
            if bright < 0.06 { continue; }
            let ci_i = ci as usize;
            let ri_i = ri as usize;
            let mut cross_cells: Vec<(usize, usize)> = vec![(ri_i, ci_i)];
            if bright > 0.35 {
                if ci_i > 0 { cross_cells.push((ri_i, ci_i - 1)); }
                if ci_i + 1 < cols { cross_cells.push((ri_i, ci_i + 1)); }
                if ri_i > 0 { cross_cells.push((ri_i - 1, ci_i)); }
                if ri_i + 1 < rows { cross_cells.push((ri_i + 1, ci_i)); }
            }
            if bright > 0.65 {
                if ci_i > 1 { cross_cells.push((ri_i, ci_i - 2)); }
                if ci_i + 2 < cols { cross_cells.push((ri_i, ci_i + 2)); }
                if ri_i > 1 { cross_cells.push((ri_i - 2, ci_i)); }
                if ri_i + 2 < rows { cross_cells.push((ri_i + 2, ci_i)); }
            }
            let glyph = if bright > 0.55 { b'*' } else if bright > 0.3 { b'+' } else { b'.' };
            for (rr, cc) in cross_cells {
                let idx = rr * cols + cc;
                let dist = ((rr as i32 - ri_i as i32).abs() + (cc as i32 - ci_i as i32).abs()) as f32;
                let falloff = if dist < 0.5 { 1.0 } else if dist < 1.5 { 0.55 } else { 0.3 };
                let b = bright * falloff;
                if b > star_buf[idx] {
                    star_buf[idx] = b;
                    star_char[idx] = glyph;
                }
            }
        }

        canvas.clear();

        let mut glow_buf = vec![0u32; W * H];

        for y in 0..rows {
            for x in 0..cols {
                let idx = y * cols + x;
                let mat = mat_buf[idx];
                let phrase_char = char_for_phrase(phrase_idx[idx]);
                let bx = (x * CW) as i32;
                let by = (y * CH) as i32;

                if mat == usize::MAX {
                    let sb = star_buf[idx];
                    if sb > 0.04 {
                        let ch = star_char[idx] as char;
                        let base = (BG_TEXT.0 as u16, BG_TEXT.1 as u16, BG_TEXT.2 as u16);
                        let add = (sb * 220.0).min(255.0) as u16;
                        let r8 = (base.0 + add).min(255) as u8;
                        let g8 = (base.1 + (add as f32 * 0.95) as u16).min(255) as u8;
                        let b8 = (base.2 + (add as f32 * 1.05) as u16).min(255) as u8;
                        canvas.draw_glyph(ch, bx, by, (r8, g8, b8), FONT_SCALE);
                        let gm = glow_cache.entry(ch).or_insert_with(|| {
                            glow_mask_for(ch, glow_radius).unwrap_or_default()
                        });
                        if !gm.is_empty() {
                            let mw = (8 + glow_radius * 2) as usize;
                            let mh = (8 + glow_radius * 2) as usize;
                            let scale = FONT_SCALE as i32;
                            let gx0 = bx - glow_radius * scale;
                            let gy0 = by - glow_radius * scale;
                            let gi = 0.5;
                            for my in 0..mh {
                                for mx in 0..mw {
                                    let a = gm[my * mw + mx];
                                    if a <= 0.01 { continue; }
                                    let px2 = gx0 + mx as i32 * scale;
                                    let py2 = gy0 + my as i32 * scale;
                                    for sy2 in 0..scale {
                                        for sx2 in 0..scale {
                                            let fx = px2 + sx2;
                                            let fy = py2 + sy2;
                                            if fx < 0 || fy < 0 || fx >= W as i32 || fy >= H as i32 { continue; }
                                            let sidx = fy as usize * W + fx as usize;
                                            let old = glow_buf[sidx];
                                            let or = ((old >> 16) & 0xFF) as f32;
                                            let og = ((old >> 8) & 0xFF) as f32;
                                            let ob = (old & 0xFF) as f32;
                                            let nr = (or + r8 as f32 * gi * a).min(255.0) as u32;
                                            let ng = (og + g8 as f32 * gi * a).min(255.0) as u32;
                                            let nb = (ob + b8 as f32 * gi * a).min(255.0) as u32;
                                            glow_buf[sidx] = (nr << 16) | (ng << 8) | nb;
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        canvas.draw_glyph(phrase_char, bx, by, BG_TEXT, FONT_SCALE);
                    }
                    continue;
                }

                let lum = blurred[idx];
                let shade = shade_buf[idx];
                let pal = PALETTE[mat];
                let lo = (lum / 0.55).clamp(0.0, 1.0);
                let hi = ((lum - 0.55) / 0.45).clamp(0.0, 1.0);
                let (rr, gg, bb) = if lum < 0.55 {
                    (pal[0][0] + (pal[1][0] - pal[0][0]) * lo,
                     pal[0][1] + (pal[1][1] - pal[0][1]) * lo,
                     pal[0][2] + (pal[1][2] - pal[0][2]) * lo)
                } else {
                    (pal[1][0] + (pal[2][0] - pal[1][0]) * hi,
                     pal[1][1] + (pal[2][1] - pal[1][1]) * hi,
                     pal[1][2] + (pal[2][2] - pal[1][2]) * hi)
                };
                let _ = shade;

                let r8 = (rr.clamp(0.0, 255.0) as u8) & 0xF8;
                let g8 = (gg.clamp(0.0, 255.0) as u8) & 0xF8;
                let b8 = (bb.clamp(0.0, 255.0) as u8) & 0xF8;
                canvas.draw_glyph(phrase_char, bx, by, (r8, g8, b8), FONT_SCALE);

                let gm = glow_cache.entry(phrase_char).or_insert_with(|| {
                    glow_mask_for(phrase_char, glow_radius).unwrap_or_default()
                });
                if !gm.is_empty() {
                    let mw = (8 + glow_radius * 2) as usize;
                    let mh = (8 + glow_radius * 2) as usize;
                    let scale = FONT_SCALE as i32;
                    let gx0 = bx - glow_radius * scale;
                    let gy0 = by - glow_radius * scale;
                    let gi = 0.35 + 0.45 * lum;
                    for my in 0..mh {
                        for mx in 0..mw {
                            let a = gm[my * mw + mx];
                            if a <= 0.01 { continue; }
                            let px2 = gx0 + mx as i32 * scale;
                            let py2 = gy0 + my as i32 * scale;
                            for sy2 in 0..scale {
                                for sx2 in 0..scale {
                                    let fx = px2 + sx2;
                                    let fy = py2 + sy2;
                                    if fx < 0 || fy < 0 || fx >= W as i32 || fy >= H as i32 { continue; }
                                    let sidx = fy as usize * W + fx as usize;
                                    let old = glow_buf[sidx];
                                    let or = ((old >> 16) & 0xFF) as f32;
                                    let og = ((old >> 8) & 0xFF) as f32;
                                    let ob = (old & 0xFF) as f32;
                                    let nr = (or + r8 as f32 * gi * a).min(255.0) as u32;
                                    let ng = (og + g8 as f32 * gi * a).min(255.0) as u32;
                                    let nb = (ob + b8 as f32 * gi * a).min(255.0) as u32;
                                    glow_buf[sidx] = (nr << 16) | (ng << 8) | nb;
                                }
                            }
                        }
                    }
                }
            }
        }

        for s in &screen_stars {
            let idx = s.row * cols + s.col;
            if mat_buf[idx] != usize::MAX || star_buf[idx] > 0.04 { continue; }
            let tw = ((t * s.speed + s.phase).sin() * 0.5 + 0.5).powf(2.5);
            let b = tw * s.bright;
            if b < 0.05 { continue; }
            let r8 = (b * 180.0) as u8;
            let g8 = (b * 185.0) as u8;
            let b8 = (b * 210.0) as u8;
            let bx = (s.col * CW) as i32;
            let by = (s.row * CH) as i32;
            canvas.draw_glyph(s.glyph, bx, by, (r8, g8, b8), FONT_SCALE);
            let gm = glow_cache.entry(s.glyph).or_insert_with(|| {
                glow_mask_for(s.glyph, glow_radius).unwrap_or_default()
            });
            if !gm.is_empty() {
                let mw = (8 + glow_radius * 2) as usize;
                let mh = (8 + glow_radius * 2) as usize;
                let scale = FONT_SCALE as i32;
                let gx0 = bx - glow_radius * scale;
                let gy0 = by - glow_radius * scale;
                let gi = 0.3 + 0.4 * b;
                for my in 0..mh {
                    for mx in 0..mw {
                        let a = gm[my * mw + mx];
                        if a <= 0.01 { continue; }
                        let px2 = gx0 + mx as i32 * scale;
                        let py2 = gy0 + my as i32 * scale;
                        for sy2 in 0..scale {
                            for sx2 in 0..scale {
                                let fx = px2 + sx2;
                                let fy = py2 + sy2;
                                if fx < 0 || fy < 0 || fx >= W as i32 || fy >= H as i32 { continue; }
                                let sidx = fy as usize * W + fx as usize;
                                let old = glow_buf[sidx];
                                let or = ((old >> 16) & 0xFF) as f32;
                                let og = ((old >> 8) & 0xFF) as f32;
                                let ob = (old & 0xFF) as f32;
                                let nr = (or + r8 as f32 * gi * a).min(255.0) as u32;
                                let ng = (og + g8 as f32 * gi * a).min(255.0) as u32;
                                let nb = (ob + b8 as f32 * gi * a).min(255.0) as u32;
                                glow_buf[sidx] = (nr << 16) | (ng << 8) | nb;
                            }
                        }
                    }
                }
            }
        }

        for i in 0..W * H {
            let g = glow_buf[i];
            if g == 0 { continue; }
            let old = canvas.buf[i];
            let or = ((old >> 16) & 0xFF) as u32;
            let og = ((old >> 8) & 0xFF) as u32;
            let ob = (old & 0xFF) as u32;
            let gr = ((g >> 16) & 0xFF) as u32;
            let gg = ((g >> 8) & 0xFF) as u32;
            let gb = (g & 0xFF) as u32;
            let nr = (or + gr).min(255);
            let ng = (og + gg).min(255);
            let nb = (ob + gb).min(255);
            canvas.buf[i] = (nr << 16) | (ng << 8) | nb;
        }

        window.update_with_buffer(&canvas.buf, W, H).unwrap();
    }
}

fn build_static(stem_len: f32) -> Vec<Pt> {
    let mut pts = Vec::new();
    let n_stem = 260;
    let n_ring = 14;
    for si in 0..n_stem {
        let s = si as f32 / (n_stem - 1) as f32;
        let cx = 0.10 * (1.15 * std::f32::consts::PI * s).sin();
        let cyy = 0.05 * (TAU * s).sin();
        let cz = -stem_len * s;
        let rad = 0.05 + 0.015 * s;
        for ai in 0..n_ring {
            let a = ai as f32 / n_ring as f32 * TAU;
            let px = cx + rad * a.cos();
            let py = cyy + rad * a.sin();
            pts.push(Pt { px, py, pz: cz, nx: a.cos(), ny: a.sin(), nz: 0.0, mat: MAT_STEM, shade: 0.9 });
        }
    }
    let n_u = 18;
    let n_v = 24;
    for ui in 0..n_u {
        let u = ui as f32 / (n_u - 1) as f32 * std::f32::consts::PI;
        for vi in 0..n_v {
            let v = vi as f32 / n_v as f32 * TAU;
            let nx = u.sin() * v.cos();
            let ny = u.sin() * v.sin();
            let nz = u.cos();
            let px = (nx * 0.10) * HEAD;
            let py = (ny * 0.10) * HEAD;
            let pz = (nz * 0.08 - 0.06) * HEAD;
            pts.push(Pt { px, py, pz, nx, ny, nz, mat: MAT_SEPAL, shade: 0.9 });
        }
    }
    let leaves = [
        (0.50f32, 0.25f32, 0.45f32, 0.72f32, 0.23f32, 0.26f32),
        (0.72f32, std::f32::consts::PI + 0.45, 0.38f32, 0.66f32, 0.21f32, 0.22f32),
    ];
    for &(ls, lang, ltilt, llength, lwidth, ldroop) in &leaves {
        let bx = 0.10 * (1.15 * std::f32::consts::PI * ls).sin();
        let by = 0.05 * (TAU * ls).sin();
        let bz = -stem_len * ls;
        let d = [lang.cos() * ltilt.cos(), lang.sin() * ltilt.cos(), ltilt.sin()];
        let side = [-lang.sin(), lang.cos(), 0.0];
        let up = cross3(d, side);
        let n_u = 56;
        let n_v = 19;
        let mut lpx = vec![0.0f32; n_u * n_v];
        let mut lpy = vec![0.0f32; n_u * n_v];
        let mut lpz = vec![0.0f32; n_u * n_v];
        for ui in 0..n_u {
            let u = ui as f32 / (n_u - 1) as f32;
            let blade = ((u - 0.12) / 0.88).clamp(0.0, 1.0);
            let wdt = lwidth * (std::f32::consts::PI * blade.powf(0.75)).sin() * (1.0 + 0.06 * (u * 50.0).sin()) + 0.012;
            for vi in 0..n_v {
                let v = -1.0 + 2.0 * vi as f32 / (n_v - 1) as f32;
                let lift = 0.30 * v.abs() * wdt - ldroop * u * u;
                let idx = ui * n_v + vi;
                lpx[idx] = bx + u * llength * d[0] + v * wdt * side[0] + lift * up[0];
                lpy[idx] = by + u * llength * d[1] + v * wdt * side[1] + lift * up[1];
                lpz[idx] = bz + u * llength * d[2] + v * wdt * side[2] + lift * up[2];
            }
        }
        let nn = grid_normals(&lpx, &lpy, &lpz, n_u, n_v);
        for ui in 0..n_u {
            let u = ui as f32 / (n_u - 1) as f32;
            let blade = ((u - 0.12) / 0.88).clamp(0.0, 1.0);
            for vi in 0..n_v {
                let v = -1.0 + 2.0 * vi as f32 / (n_v - 1) as f32;
                let av = v.abs();
                let vein = av < 0.09 || ((u * 9.0 - av * 1.7).rem_euclid(1.0) < 0.12 && av < 0.8 && blade > 0.05);
                let mat = if vein { MAT_VEIN } else { MAT_LEAF };
                let k = ui * n_v + vi;
                pts.push(Pt {
                    px: lpx[k], py: lpy[k], pz: lpz[k],
                    nx: nn[k][0], ny: nn[k][1], nz: nn[k][2],
                    mat, shade: 0.95,
                });
            }
        }
    }
    let thorns = [(0.22f32, 2.4f32), (0.53, 1.2), (0.82, 4.0)];
    for &(ts, tang) in &thorns {
        let cx = 0.10 * (1.15 * std::f32::consts::PI * ts).sin();
        let cyy = 0.05 * (TAU * ts).sin();
        let cz = -stem_len * ts;
        let out = [tang.cos(), tang.sin(), 0.0];
        let base = [cx + out[0] * 0.04, cyy + out[1] * 0.04, cz + out[2] * 0.04];
        let axis = [out[0] * 0.12, out[1] * 0.12, -0.05];
        let an = norm3(axis);
        let e1 = norm3(cross3(an, [0.0, 0.0, 1.0]));
        let e2 = cross3(an, e1);
        let n_h = 7;
        let n_a = 10;
        for hi in 0..n_h {
            let hh = hi as f32 / (n_h - 1) as f32;
            for ai in 0..n_a {
                let aa = ai as f32 / n_a as f32 * TAU;
                let ring = [
                    aa.cos() * e1[0] + aa.sin() * e2[0],
                    aa.cos() * e1[1] + aa.sin() * e2[1],
                    aa.cos() * e1[2] + aa.sin() * e2[2],
                ];
                let rr = 0.035 * (1.0 - hh);
                let px = base[0] + hh * axis[0] + rr * ring[0];
                let py = base[1] + hh * axis[1] + rr * ring[1];
                let pz = base[2] + hh * axis[2] + rr * ring[2];
                pts.push(Pt { px, py, pz, nx: ring[0], ny: ring[1], nz: ring[2], mat: MAT_THORN, shade: 0.9 });
            }
        }
    }
    pts
}

fn grid_normals(px: &[f32], py: &[f32], pz: &[f32], nx: usize, nt: usize) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; nx * nt];
    let idx = |i: usize, j: usize| i * nt + j;
    for i in 0..nx {
        for j in 0..nt {
            let ip = (i + 1).min(nx - 1);
            let im = i.saturating_sub(1);
            let jp = (j + 1).min(nt - 1);
            let jm = j.saturating_sub(1);
            let di = if ip == im { 1.0 } else { (ip - im) as f32 };
            let dj = if jp == jm { 1.0 } else { (jp - jm) as f32 };
            let b = idx(ip, j); let c = idx(im, j);
            let d = idx(i, jp); let e = idx(i, jm);
            let du = [(px[b]-px[c])/di, (py[b]-py[c])/di, (pz[b]-pz[c])/di];
            let dv = [(px[d]-px[e])/dj, (py[d]-py[e])/dj, (pz[d]-pz[e])/dj];
            let n = cross3(du, dv);
            let l = (n[0]*n[0] + n[1]*n[1] + n[2]*n[2]).sqrt() + 1e-9;
            out[idx(i,j)] = [n[0]/l, n[1]/l, n[2]/l];
        }
    }
    out
}

fn bud_radius(x: f32, s: f32) -> f32 {
    (0.11 + 0.24 * (1.0 - s).powf(0.8)) * (std::f32::consts::PI * x.powf(0.62)).sin()
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-6 { [0.0, 0.0, 0.0] } else { [v[0] / l, v[1] / l, v[2] / l] }
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}