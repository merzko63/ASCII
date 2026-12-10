use font8x8::UnicodeFonts;
use minifb::{MouseButton, MouseMode, Window, WindowOptions};
use std::time::{Duration, Instant};

const W: usize = 1100;
const H: usize = 900;
const CW: usize = 10;
const CH: usize = 18;
const FONT_SCALE: usize = 2;
const BG: u32 = 0x00020308;
const GRAVITY: f32 = 2.8;
const DRAG: f32 = 0.25;
const MAX_PARTICLES: usize = 4000;
const MAX_TRAIL: usize = 6000;

const PALETTES: [[[f32; 3]; 3]; 8] = [
    [[1.00, 0.25, 0.20], [1.00, 0.55, 0.35], [1.00, 0.90, 0.60]],
    [[0.20, 0.45, 1.00], [0.45, 0.75, 1.00], [0.80, 0.95, 1.00]],
    [[1.00, 0.85, 0.15], [1.00, 0.95, 0.45], [1.00, 1.00, 0.80]],
    [[0.25, 1.00, 0.55], [0.55, 1.00, 0.70], [0.85, 1.00, 0.90]],
    [[1.00, 0.30, 0.85], [1.00, 0.60, 0.95], [1.00, 0.85, 1.00]],
    [[1.00, 0.55, 0.10], [1.00, 0.80, 0.35], [1.00, 0.95, 0.70]],
    [[0.85, 0.40, 1.00], [0.95, 0.70, 1.00], [1.00, 0.90, 1.00]],
    [[0.90, 0.95, 1.00], [1.00, 1.00, 1.00], [1.00, 1.00, 1.00]],
];

const GLYPH_BIG: &[char] = &['@', 'O', '#', 'Q', '0', '8'];
const GLYPH_MED: &[char] = &['*', '+', 'x', '!', 'Y', 't'];
const GLYPH_SM: &[char] = &['.', ',', ':', ';', '-', '~'];
const GLYPH_TINY: &[char] = &['\'', '`', '·', ' ', ' '];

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

struct Particle {
    x: f32, y: f32,
    vx: f32, vy: f32,
    life: f32, max_life: f32,
    pal: usize,
    kind: u8,
    curve: f32,
    glyph_seed: f32,
}

struct Rocket {
    x: f32, y: f32,
    vy: f32,
    target_y: f32,
    pal: usize,
    burst: u8,
    trail_timer: f32,
}

struct Star {
    col: usize, row: usize,
    phase: f32, speed: f32, bright: f32,
    glyph: char,
}

struct Canvas {
    buf: Vec<u32>, w: usize, h: usize,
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
}

fn world_to_screen(x: f32, y: f32, cols: usize, rows: usize) -> (i32, i32) {
    let sx = (x * 0.5 + 0.5) * cols as f32;
    let sy = (1.0 - y) * rows as f32;
    (sx as i32, sy as i32)
}

fn pick_glyph(bright: f32, seed: f32) -> char {
    let flick = (seed * 97.0).sin() * 0.5 + 0.5;
    if bright > 0.82 {
        GLYPH_BIG[((flick * GLYPH_BIG.len() as f32) as usize) % GLYPH_BIG.len()]
    } else if bright > 0.55 {
        GLYPH_MED[((flick * GLYPH_MED.len() as f32) as usize) % GLYPH_MED.len()]
    } else if bright > 0.25 {
        GLYPH_SM[((flick * GLYPH_SM.len() as f32) as usize) % GLYPH_SM.len()]
    } else {
        GLYPH_TINY[((flick * GLYPH_TINY.len() as f32) as usize) % GLYPH_TINY.len()]
    }
}

pub fn run_fireworks() {
    let cols = W / CW;
    let rows = H / CH;
    let mut rng = Rng::new(2026);

    let mut rockets: Vec<Rocket> = Vec::new();
    let mut particles: Vec<Particle> = Vec::with_capacity(MAX_PARTICLES);
    let mut stars: Vec<Star> = Vec::new();

    let n_stars = (cols * rows / 10).max(120);
    for _ in 0..n_stars {
        let glyph = match rng.f32() {
            x if x < 0.55 => '.',
            x if x < 0.85 => '+',
            x if x < 0.96 => '*',
            _ => '\'',
        };
        stars.push(Star {
            col: (rng.f32() * cols as f32) as usize,
            row: (rng.f32() * rows as f32 * 0.75) as usize,
            phase: rng.range(0.0, std::f32::consts::TAU),
            speed: rng.range(0.4, 2.2),
            bright: rng.range(0.25, 0.9),
            glyph,
        });
    }

    let mut window = Window::new(
        "Fireworks",
        W, H,
        WindowOptions { resize: true, ..WindowOptions::default() },
    ).expect("window");
    window.limit_update_rate(Some(Duration::from_micros(16667)));
    let mut canvas = Canvas::new(W, H);

    let mut t: f32 = 0.0;
    let mut last = Instant::now();
    let mut mouse_was_down = false;

    while window.is_open() {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.05);
        last = now;

        let mouse_down = window.get_mouse_down(MouseButton::Left);
        if mouse_down && !mouse_was_down {
            if let Some((mx, my)) = window.get_mouse_pos(MouseMode::Clamp) {
                let wx = (mx as f32 / W as f32) * 2.0 - 1.0;
                let wy = 1.0 - (my as f32 / H as f32);
                spawn_targeted(&mut rng, &mut rockets, wx, wy);
            }
        }
        mouse_was_down = mouse_down;

        t += dt;

        let wind = (t * 0.35).sin() * 0.55 + (t * 0.17 + 1.3).sin() * 0.25;

        for r in rockets.iter_mut() {
            r.y += r.vy * dt;
            r.vy -= 1.0 * dt;
            r.trail_timer -= dt;
            if r.trail_timer <= 0.0 {
                r.trail_timer = 0.018;
                if particles.len() < MAX_PARTICLES + MAX_TRAIL {
                    particles.push(Particle {
                        x: r.x + rng.range(-0.005, 0.005),
                        y: r.y,
                        vx: rng.range(-0.08, 0.08),
                        vy: rng.range(-0.25, -0.02),
                        life: 0.9, max_life: 0.9,
                        pal: r.pal, kind: 2,
                        curve: rng.range(-0.3, 0.3),
                        glyph_seed: rng.f32(),
                    });
                }
            }
        }
        rockets.retain(|r| {
            if r.y >= r.target_y || r.vy <= 0.2 {
                explode(&mut rng, r, &mut particles);
                false
            } else { true }
        });

        for p in particles.iter_mut() {
            p.vy -= GRAVITY * dt;
            p.vx += wind * dt * 0.6;
            p.vx += p.curve * dt * 0.4;
            let drag = (-DRAG * dt).exp();
            p.vx *= drag;
            p.vy *= drag;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        particles.retain(|p| p.life > 0.0 && p.y > -0.2);

        canvas.clear();

        for s in &stars {
            let tw = ((t * s.speed + s.phase).sin() * 0.5 + 0.5).powf(2.5);
            let b = tw * s.bright;
            if b < 0.05 { continue; }
            let r8 = (b * 150.0) as u8;
            let g8 = (b * 165.0) as u8;
            let b8 = (b * 200.0) as u8;
            canvas.draw_glyph(s.glyph,
                              s.col as i32 * CW as i32, s.row as i32 * CH as i32,
                              (r8, g8, b8), FONT_SCALE);
        }

        for r in &rockets {
            let (sx, sy) = world_to_screen(r.x, r.y, cols, rows);
            if sx < 0 || sx >= cols as i32 || sy < 0 || sy >= rows as i32 { continue; }
            let pal = PALETTES[r.pal][2];
            let r8 = (pal[0] * 255.0) as u8;
            let g8 = (pal[1] * 255.0) as u8;
            let b8 = (pal[2] * 255.0) as u8;
            canvas.draw_glyph('@', sx * CW as i32, sy * CH as i32, (r8, g8, b8), FONT_SCALE);
        }

        for p in &particles {
            let (sx, sy) = world_to_screen(p.x, p.y, cols, rows);
            if sx < 0 || sx >= cols as i32 || sy < 0 || sy >= rows as i32 { continue; }
            let k = (p.life / p.max_life).clamp(0.0, 1.0);
            let fade = k.powf(0.7);
            let pal = PALETTES[p.pal];
            let ci = if fade > 0.65 { 2 } else if fade > 0.3 { 1 } else { 0 };
            let c = pal[ci];
            let flicker = if p.kind == 1 {
                0.55 + 0.45 * (t * 18.0 + p.x * 30.0 + p.y * 30.0).sin().abs()
            } else { 1.0 };
            let bright = fade * flicker;
            let r8 = (c[0] * bright * 255.0).min(255.0) as u8;
            let g8 = (c[1] * bright * 255.0).min(255.0) as u8;
            let b8 = (c[2] * bright * 255.0).min(255.0) as u8;
            if (r8 as u16) + (g8 as u16) + (b8 as u16) < 8 { continue; }
            let ch = pick_glyph(bright, p.glyph_seed);
            canvas.draw_glyph(ch, sx * CW as i32, sy * CH as i32, (r8, g8, b8), FONT_SCALE);
        }

        window.update_with_buffer(&canvas.buf, W, H).unwrap();
    }
}

fn spawn_targeted(rng: &mut Rng, rockets: &mut Vec<Rocket>, tx: f32, ty: f32) {
    let target_y = ty.clamp(0.25, 0.95);
    let x = tx.clamp(-0.95, 0.95);
    let vy = (2.0 * GRAVITY * (target_y + 0.1)).sqrt() + rng.range(0.2, 0.8);
    rockets.push(Rocket {
        x: x * 0.6, y: -0.05,
        vy,
        target_y,
        pal: (rng.f32() * PALETTES.len() as f32) as usize % PALETTES.len(),
        burst: (rng.f32() * 5.0) as u8,
        trail_timer: 0.0,
    });
}

fn explode(rng: &mut Rng, r: &Rocket, particles: &mut Vec<Particle>) {
    let count = match r.burst {
        0 => 180,
        1 => 120,
        2 => 160,
        3 => 220,
        _ => 200,
    };
    let pal = r.pal;
    let multi = rng.f32() < 0.25;
    let pal2 = (rng.f32() * PALETTES.len() as f32) as usize % PALETTES.len();

    match r.burst {
        0 => {
            for _ in 0..count {
                let th = rng.range(0.0, std::f32::consts::TAU);
                let phi = (rng.f32() * 2.0 - 1.0).acos();
                let sp = rng.range(1.2, 2.6);
                let vx = sp * phi.sin() * th.cos();
                let vy = sp * phi.cos();
                let p = pal_from(rng, pal, pal2, multi);
                particles.push(Particle {
                    x: r.x, y: r.y, vx, vy,
                    life: rng.range(2.2, 3.6), max_life: 3.6,
                    pal: p, kind: 0,
                    curve: rng.range(-0.6, 0.6),
                    glyph_seed: rng.f32(),
                });
            }
        }
        1 => {
            let tilt = rng.range(-0.4, 0.4);
            for i in 0..count {
                let th = (i as f32 / count as f32) * std::f32::consts::TAU;
                let sp = rng.range(1.8, 2.3);
                let vx = sp * th.cos();
                let vz = sp * th.sin();
                let vy = vz * tilt + rng.range(-0.1, 0.1);
                let p = pal_from(rng, pal, pal2, multi);
                particles.push(Particle {
                    x: r.x, y: r.y, vx, vy,
                    life: rng.range(2.0, 3.2), max_life: 3.2,
                    pal: p, kind: 0,
                    curve: rng.range(-0.5, 0.5),
                    glyph_seed: rng.f32(),
                });
            }
        }
        2 => {
            for i in 0..count {
                let tt = (i as f32 / count as f32) * std::f32::consts::TAU;
                let hx = 16.0 * tt.sin().powi(3);
                let hy = 13.0 * tt.cos() - 5.0 * (2.0 * tt).cos() - 2.0 * (3.0 * tt).cos() - (4.0 * tt).cos();
                let sp = rng.range(0.10, 0.14);
                let p = pal_from(rng, pal, pal2, multi);
                particles.push(Particle {
                    x: r.x, y: r.y,
                    vx: hx * sp + rng.range(-0.05, 0.05),
                    vy: hy * sp + rng.range(-0.05, 0.05),
                    life: rng.range(2.4, 3.8), max_life: 3.8,
                    pal: p, kind: 0,
                    curve: rng.range(-0.3, 0.3),
                    glyph_seed: rng.f32(),
                });
            }
        }
        3 => {
            for _ in 0..count {
                let th = rng.range(0.0, std::f32::consts::TAU);
                let phi = (rng.f32() * 2.0 - 1.0).acos();
                let sp = rng.range(0.8, 1.8);
                let vx = sp * phi.sin() * th.cos();
                let vy = sp * phi.cos() * 0.7 + 0.5;
                let p = pal_from(rng, pal, pal2, multi);
                particles.push(Particle {
                    x: r.x, y: r.y, vx, vy,
                    life: rng.range(3.2, 5.0), max_life: 5.0,
                    pal: p, kind: 0,
                    curve: rng.range(-0.8, 0.8),
                    glyph_seed: rng.f32(),
                });
            }
        }
        _ => {
            for _ in 0..count {
                let th = rng.range(0.0, std::f32::consts::TAU);
                let phi = (rng.f32() * 2.0 - 1.0).acos();
                let sp = rng.range(1.5, 2.8);
                let vx = sp * phi.sin() * th.cos();
                let vy = sp * phi.cos();
                let kind = if rng.f32() < 0.35 { 1 } else { 0 };
                let p = pal_from(rng, pal, pal2, multi);
                particles.push(Particle {
                    x: r.x, y: r.y, vx, vy,
                    life: rng.range(2.4, 4.0), max_life: 4.0,
                    pal: p, kind,
                    curve: rng.range(-0.6, 0.6),
                    glyph_seed: rng.f32(),
                });
            }
        }
    }

    for _ in 0..20 {
        let th = rng.range(0.0, std::f32::consts::TAU);
        let sp = rng.range(0.2, 0.8);
        particles.push(Particle {
            x: r.x, y: r.y,
            vx: sp * th.cos(), vy: sp * th.sin(),
            life: 0.35, max_life: 0.35,
            pal: 7, kind: 0,
            curve: 0.0,
            glyph_seed: rng.f32(),
        });
    }
}

fn pal_from(rng: &mut Rng, pal: usize, pal2: usize, multi: bool) -> usize {
    if multi && rng.f32() < 0.5 { pal2 } else { pal }
}