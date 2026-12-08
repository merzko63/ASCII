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

pub fn run_rose() {
    let cols = W / CW;
    let rows = H / CH;

    let light = norm3([-0.45, 0.60, 0.66]);
    let half_v = norm3([light[0], light[1] + 1.0, light[2]]);
    let static_pts = build_static(STEM_LEN);

    let mut phrase_idx = vec![0usize; cols * rows];
    for y in 0..rows {
        for x in 0..cols {
            phrase_idx[y * cols + x] = y * cols + x;
        }
    }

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
            if !dragging && last_mouse.elapsed().as_secs_f32() > 2.0 {
            }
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
                let spec = (cnx * half_v[0] + cnd * half_v[1] + cnu * half_v[2]).max(0.0).powf(22.0);
                let mut lum = 0.08 + 0.82 * diff * p.shade + 0.30 * spec * p.shade;
                if p.mat == MAT_RIM { lum += 0.10; }
                if p.mat == MAT_VEIN { lum += 0.08; }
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
        for _ in 0..2 {
            let mut next = blurred.clone();
            for y in 0..rows as i32 {
                for x in 0..cols as i32 {
                    let mut sum = 0.0f32;
                    let mut cnt = 0.0f32;
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let ny = y + dy;
                            let nx = x + dx;
                            if ny >= 0 && ny < rows as i32 && nx >= 0 && nx < cols as i32 {
                                sum += blurred[ny as usize * cols + nx as usize];
                                cnt += 1.0;
                            }
                        }
                    }
                    next[y as usize * cols + x as usize] = sum / cnt;
                }
            }
            blurred = next;
        }

        canvas.clear();
        for y in 0..rows {
            for x in 0..cols {
                let idx = y * cols + x;
                let mat = mat_buf[idx];
                let phrase_char = char_for_phrase(phrase_idx[idx]);

                if mat == usize::MAX {
                    let r8 = 12u8;
                    let g8 = 18u8;
                    let b8 = 32u8;
                    canvas.draw_glyph(phrase_char, x as i32 * CW as i32, y as i32 * CH as i32,
                                      (r8, g8, b8), FONT_SCALE);
                    continue;
                }

                let lum = blurred[idx];
                let spec = spec_buf[idx];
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
                let glow = spec * shade * 45.0;
                let r8 = ((rr + glow).clamp(0.0, 255.0) as u8) & 0xF8;
                let g8 = ((gg + glow).clamp(0.0, 255.0) as u8) & 0xF8;
                let b8 = ((bb + glow).clamp(0.0, 255.0) as u8) & 0xF8;
                canvas.draw_glyph(phrase_char, x as i32 * CW as i32, y as i32 * CH as i32,
                                  (r8, g8, b8), FONT_SCALE);
            }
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

fn smoothstep(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-6 { [0.0, 0.0, 0.0] } else { [v[0] / l, v[1] / l, v[2] / l] }
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}