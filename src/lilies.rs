use font8x8::UnicodeFonts;
use minifb::{Key, Window, WindowOptions};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

const WORLD_W: f32 = 1000.0;
const WORLD_H: f32 = 1100.0;
const FPS: f32 = 30.0;

const RAMP: &[u8] = b" .:-=+*cxoaXVZBN#%&@";

const PAL_PETAL: [f32; 3] = [0x55 as f32, 0x88 as f32, 0xFF as f32];
const PAL_EDGE: [f32; 3] = [0x88 as f32, 0xAA as f32, 0xFF as f32];
const PAL_BLUSH: [f32; 3] = [0x66 as f32, 0x99 as f32, 0xFF as f32];
const PAL_THROAT: [f32; 3] = [0x33 as f32, 0x55 as f32, 0xCC as f32];
const PAL_ANTHER: [f32; 3] = [0xFF as f32, 0xEE as f32, 0x55 as f32];

const STEM_START: f32 = 0.0;
const STEM_DUR: f32 = 2.6;
const LEAF_START: f32 = 1.0;
const BUD_START: f32 = 2.2;
const BLUSH_START: f32 = 3.6;
const OPEN_START: f32 = 5.0;
const OPEN_DUR: f32 = 3.2;

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self { Rng(seed.wrapping_add(0x9E3779B97F4A7C15)) }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    fn f32(&mut self) -> f32 { (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32 }
    fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f32() }
}

fn clamp(v: f32, a: f32, b: f32) -> f32 { v.max(a).min(b) }
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn prog(t: f32, start: f32, dur: f32) -> f32 { clamp((t - start) / dur, 0.0, 1.0) }
fn ease_out(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); 1.0 - (1.0 - x).powi(3) }
fn ease_in_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 }
}
fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let x = clamp((t - a) / (b - a), 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn rad(d: f32) -> f32 { d * std::f32::consts::PI / 180.0 }

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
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
}

fn bez(p: [V2; 4], t: f32) -> V2 {
    let u = 1.0 - t;
    let u2 = u * u;
    let u3 = u2 * u;
    let t2 = t * t;
    let t3 = t2 * t;
    p[0].mul(u3)
        .add(p[1].mul(3.0 * u2 * t))
        .add(p[2].mul(3.0 * u * t2))
        .add(p[3].mul(t3))
}

fn bez_angle(p: [V2; 4], t: f32) -> f32 {
    let a = bez(p, (t - 0.01).max(0.0));
    let b = bez(p, (t + 0.01).min(1.0));
    (b.y - a.y).atan2(b.x - a.x)
}

fn sway(t: f32, x: f32, y: f32) -> V2 {
    let lift = clamp((1090.0 - y) / 800.0, 0.0, 1.0);
    let dx = (t * 0.9 + y * 0.006).sin() * 8.0 * lift
        + (t * 0.43 + x * 0.004).sin() * 4.0 * lift;
    V2::new(x + dx, y)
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
    sx: f32,
    sy: f32,
    ox: f32,
    oy: f32,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Canvas { buf: vec![0; w * h], w, h, sx: 1.0, sy: 1.0, ox: 0.0, oy: 0.0 }
    }
    fn clear(&mut self) { self.buf.fill(0); }
    fn set_transform(&mut self, sx: f32, sy: f32, ox: f32, oy: f32) {
        self.sx = sx;
        self.sy = sy;
        self.ox = ox;
        self.oy = oy;
    }
    #[inline]
    fn to_screen(&self, x: f32, y: f32) -> (i32, i32) {
        ((x * self.sx + self.ox) as i32, (y * self.sy + self.oy) as i32)
    }
    fn put(&mut self, x: f32, y: f32, col: u32) {
        let (sx, sy) = self.to_screen(x, y);
        if sx >= 0 && sy >= 0 && (sx as usize) < self.w && (sy as usize) < self.h {
            self.buf[sy as usize * self.w + sx as usize] = col;
        }
    }
    fn glyph_set(&mut self, ch: char, x: i32, y: i32, rgb: (u8, u8, u8), scale: usize) {
        let Some(bits) = font8x8::BASIC_FONTS.get(ch) else { return };
        let col = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.2 as u32);
        for (row, byte) in bits.iter().enumerate() {
            for bit in 0..8 {
                if byte & (1 << bit) == 0 { continue; }
                for sy in 0..scale {
                    for sx in 0..scale {
                        let px = x + bit as i32 * scale as i32 + sx as i32;
                        let py = y + row as i32 * scale as i32 + sy as i32;
                        if px >= 0 && py >= 0 && (px as usize) < self.w && (py as usize) < self.h {
                            self.buf[py as usize * self.w + px as usize] = col;
                        }
                    }
                }
            }
        }
    }
}

struct Stem {
    pts: [V2; 4],
    start: f32,
}

struct Leaf {
    t: f32,
    side: f32,
    len: f32,
    w: f32,
    spread: f32,
    start: f32,
    tint: f32,
}

struct Bud {
    dir: f32,
    len: f32,
    width: f32,
    twist: f32,
    droop: f32,
    grow: f32,
    blush: f32,
    open_at: f32,
    max_open: f32,
    rnd: [f32; 12],
}

struct Scene {
    stem: Stem,
    leaves: Vec<Leaf>,
    bud: Bud,
}

fn build_scene() -> Scene {
    let mut r = Rng::new(11);

    let bx = 620.0;
    let tx = 500.0;
    let ty = 520.0;
    let pts = [
        V2::new(bx, 1200.0),
        V2::new(bx - 40.0, 1000.0),
        V2::new(lerp(bx, tx, 0.4) - 120.0, ty + 220.0),
        V2::new(tx, ty),
    ];
    let stem = Stem { pts, start: STEM_START };

    let mut leaves = Vec::new();
    let n = 3;
    for j in 0..n {
        let t = 0.22 + (j as f32 / n as f32) * 0.48 + r.range(0.0, 0.04);
        let side = if j % 2 == 0 { -1.0 } else { 1.0 };
        leaves.push(Leaf {
            t,
            side,
            len: 130.0 + r.range(0.0, 70.0),
            w: 18.0 + r.range(0.0, 8.0),
            spread: rad(28.0 + r.range(0.0, 26.0)),
            start: LEAF_START + t * 1.5 + r.range(0.0, 0.3),
            tint: r.f32(),
        });
    }

    let dir = rad(-90.0 + (r.f32() - 0.5) * 8.0);
    let mut rnd = [0.0; 12];
    for v in rnd.iter_mut() { *v = r.f32(); }
    let bud = Bud {
        dir,
        len: 330.0 + r.range(0.0, 50.0),   // was 230.0 -> bigger flower
        width: 52.0 + r.range(0.0, 10.0),  // was 36.0  -> bigger flower
        twist: (r.f32() - 0.5) * 0.8,
        droop: rad((if dir > rad(-90.0) { 1.0 } else { -1.0 }) * (15.0 + r.range(0.0, 20.0))),
        grow: BUD_START + r.range(0.0, 0.6),
        blush: 1.0,
        open_at: OPEN_START,
        max_open: 1.0,
        rnd,
    };

    Scene { stem, leaves, bud }
}

fn stroke_curve(canvas: &mut Canvas, pts: [V2; 4], from: f32, upto: f32, width: f32, col: u32, t: f32) {
    if upto <= from { return; }
    let n = 36;
    let mut prev = sway(t, pts[0].x, pts[0].y);
    for i in 1..=n {
        let u = lerp(from, upto, i as f32 / n as f32);
        let p = bez(pts, u);
        let q = sway(t, p.x, p.y);
        plot_segment(canvas, prev, q, width, col);
        prev = q;
    }
}

fn plot_segment(canvas: &mut Canvas, a: V2, b: V2, width: f32, col: u32) {
    let d = b.sub(a);
    let len = d.len();
    if len < 0.5 { return; }
    let steps = (len * canvas.sx * 2.0).max(1.0) as usize;
    let w_pixels = (width * canvas.sx).max(1.0) as i32;
    let half_w = w_pixels / 2;

    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let p = a.lerp(b, t);
        let (sx, sy) = canvas.to_screen(p.x, p.y);

        for dy in 0..w_pixels {
            for dx in 0..w_pixels {
                let px = sx + dx - half_w;
                let py = sy + dy - half_w;
                if px >= 0 && py >= 0 && (px as usize) < canvas.w && (py as usize) < canvas.h {
                    canvas.buf[py as usize * canvas.w + px as usize] = col;
                }
            }
        }
    }
}

fn stem_progress(st: &Stem, t: f32) -> f32 {
    ease_in_out(prog(t, st.start, STEM_DUR))
}

fn draw_leaf(canvas: &mut Canvas, lf: &Leaf, scene: &Scene, t: f32) {
    let p = ease_out(prog(t, lf.start, 1.4));
    if p <= 0.0 { return; }
    let a = bez(scene.stem.pts, lf.t);
    let s = sway(t, a.x, a.y);
    let ang = bez_angle(scene.stem.pts, lf.t) + lf.side * lf.spread * (0.4 + 0.6 * p);
    let l = lf.len * p;
    let w = lf.w * (0.4 + 0.6 * p);
    let bend = lf.side * l * 0.18;

    let c1: [f32; 3] = if lf.tint > 0.5 { [0x4a as f32, 0xaa as f32, 0x48 as f32] } else { [0x52 as f32, 0xbb as f32, 0x4c as f32] };
    let c2: [f32; 3] = [0x4a as f32, 0xaa as f32, 0x48 as f32];
    let c3: [f32; 3] = [0x6a as f32, 0xcc as f32, 0x5a as f32];

    let steps = 30;
    let dir = V2::new(ang.cos(), ang.sin());
    let perp = V2::new(-ang.sin(), ang.cos());
    let mut prev_l = s;
    let mut prev_r = s;
    for i in 1..=steps {
        let u = i as f32 / steps as f32;
        let along = u * l;
        let half = (u * std::f32::consts::PI).sin() * w;
        let mid = s.add(dir.mul(along)).add(perp.mul(bend * u * u));
        let lp = mid.add(perp.mul(half));
        let rp = mid.add(perp.mul(-half));
        let c = if u < 0.5 { mix(c1, c2, u * 2.0) } else { mix(c2, c3, (u - 0.5) * 2.0) };
        let col = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
        plot_segment(canvas, prev_l, lp, 1.0, col);
        plot_segment(canvas, prev_r, rp, 1.0, col);
        prev_l = lp;
        prev_r = rp;
        canvas.put(mid.x, mid.y, (60 << 16) | (100 << 8) | 58);
    }
}

fn draw_tepal(
    canvas: &mut Canvas,
    base: V2,
    l: f32,
    w: f32,
    color: [f32; 3],
    edge: [f32; 3],
    throat: [f32; 3],
    open: f32,
    curl: f32,
    rot: f32,
) {
    let rc = smooth(0.45, 1.0, open);
    let tip_x = l * (1.0 - 0.12 * rc);
    let tip_y = curl * w * 1.6 * rc;

    let ca = rot.cos();
    let sa = rot.sin();

    let to_world = |p: V2| -> V2 {
        V2::new(p.x * ca - p.y * sa, p.x * sa + p.y * ca).add(base)
    };

    let steps = 16;
    let left = V2::new(l * 0.3, -w * 0.85);
    let right = V2::new(l * 0.72, -w * 1.05 + tip_y * 0.3);
    let tip = V2::new(tip_x, tip_y);
    let left2 = V2::new(l * 0.72, w * 1.05 + tip_y * 0.3);
    let right2 = V2::new(l * 0.3, w * 0.85);

    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let p_top = bez([V2::new(0.0, 0.0), left, right, tip], u);
        let p_bot = bez([V2::new(0.0, 0.0), right2, left2, tip], u);
        let c0 = mix(throat, color, smooth(0.0, lerp(0.45, 0.22, open), u));
        let c = mix(c0, edge, smooth(0.7, 1.0, u));
        let wt = to_world(p_top);
        let wb = to_world(p_bot);
        let cc = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);

        let dist = wt.sub(wb).len();
        let fill_steps = (dist * canvas.sx * 2.0).max(1.0) as usize;
        for f in 0..=fill_steps {
            let ft = f as f32 / fill_steps as f32;
            let fp = wt.lerp(wb, ft);
            canvas.put(fp.x, fp.y, cc);
        }
    }
}

struct BudState { grow: f32, blush: f32, open: f32 }
fn bud_state(b: &Bud, t: f32) -> BudState {
    let grow = ease_out(prog(t, b.grow, 2.2));
    let blush = smooth(0.0, 1.0, prog(t, BLUSH_START + (b.grow - BUD_START), 2.5)) * b.blush;
    let open = ease_in_out(prog(t, b.open_at, OPEN_DUR)) * b.max_open;
    BudState { grow, blush, open }
}

fn draw_bud(canvas: &mut Canvas, b: &Bud, scene: &Scene, t: f32) {
    let sp = stem_progress(&scene.stem, t);
    if sp < 0.98 { return; }
    let state = bud_state(b, t);
    if state.grow <= 0.0 { return; }

    let base = bez(scene.stem.pts, 1.0);

    let bud_col = mix([0x50 as f32, 0x60 as f32, 0xB0 as f32], PAL_BLUSH, state.blush);
    let color = mix(bud_col, PAL_PETAL, smooth(0.05, 0.45, state.open));
    let edge_col = mix(
        mix([0x60 as f32, 0x70 as f32, 0xC0 as f32], PAL_BLUSH, state.blush),
        PAL_EDGE,
        smooth(0.05, 0.45, state.open),
    );
    let throat = PAL_THROAT;

    let l = b.len * (0.3 + 0.7 * state.grow) * (1.0 + 0.3 * state.open);
    let w = b.width * (0.6 + 0.4 * state.grow) * (1.0 + 1.4 * state.open);

    let s = sway(t, base.x, base.y);
    let ang = b.dir + b.droop * state.open;

    for k in 0..8 {
        let a = k as f32 / 8.0 * std::f32::consts::TAU;
        let p = s.add(V2::new(a.cos() * 6.0, a.sin() * 5.0));
        canvas.put(p.x, p.y, 0x5A9A60);
    }

    let twist = b.twist * state.open;
    for &k in &[3i32, 1, -1, 2, -2, 0] {
        let a = rad(k as f32 * 60.0) * state.open + twist;
        let wob = 1.0 + (b.rnd[((k + 3) % 12) as usize] - 0.5) * 0.12 * state.open;
        let curl = if k == 0 { 0.3 } else if k > 0 { 1.0 } else { -1.0 };
        draw_tepal(canvas, s, l * wob, w * wob, color, edge_col, throat, state.open, curl, ang + a);
    }

    let st_open = smooth(0.55, 1.0, state.open);
    if st_open > 0.0 {
        let dir = V2::new(ang.cos(), ang.sin());
        let perp = V2::new(-ang.sin(), ang.cos());
        for i in 0..6 {
            let a = rad(-28.0 + i as f32 * 11.0);
            let ll = l * 0.72 * st_open * (0.92 + b.rnd[i] * 0.16);
            let tip = s.add(dir.mul(a.cos() * ll)).add(perp.mul(a.sin() * ll));
            plot_segment(canvas, s, tip, 1.5, 0x7090D0);
            let ar = a + std::f32::consts::FRAC_PI_2;
            for ddx in -1..=1 {
                for ddy in -1..=1 {
                    let p = tip.add(V2::new(ar.cos() * ddx as f32 * 3.0, ar.sin() * ddy as f32 * 3.0));
                    canvas.put(p.x, p.y, ((PAL_ANTHER[0] as u32) << 16) | ((PAL_ANTHER[1] as u32) << 8) | (PAL_ANTHER[2] as u32));
                }
            }
        }
        let pist = s.add(dir.mul(l * 0.82 * st_open));
        canvas.put(pist.x, pist.y, 0x7090D0);
    }
}

fn draw_scene(canvas: &mut Canvas, scene: &Scene, t: f32) {
    let sp = stem_progress(&scene.stem, t);
    stroke_curve(canvas, scene.stem.pts, 0.0, sp, 10.0, 0x6ACA5A, t);
    for lf in &scene.leaves {
        draw_leaf(canvas, lf, scene, t);
    }
    draw_bud(canvas, &scene.bud, scene, t);
}

struct Renderer {
    cols: usize,
    rows: usize,
    cell_w: f32,
    cell_h: f32,
    off: Canvas,
    screen: Canvas,
    glow_cache: RefCell<HashMap<(char, i32), Rc<Vec<f32>>>>,
}

impl Renderer {
    fn new(w: usize, h: usize) -> Self {
        let font_size = clamp((w as f32 / 100.0).min(h as f32 / 85.0).floor(), 5.0, 11.0);
        let cell_w = (font_size * 0.6).max(1.0);
        let cell_h = font_size;
        let cols = (w as f32 / cell_w).ceil() as usize;
        let rows = (h as f32 / cell_h).ceil() as usize;
        Renderer {
            cols,
            rows,
            cell_w,
            cell_h,
            off: Canvas::new(cols, rows),
            screen: Canvas::new(w, h),
            glow_cache: RefCell::new(HashMap::new()),
        }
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

    fn render(&mut self, scene: &Scene, t: f32) {
        self.off.clear();
        self.screen.clear();
        self.screen.set_transform(1.0, 1.0, 0.0, 0.0);

        let aspect = self.cell_h / self.cell_w;
        let sx = (self.cols as f32 / WORLD_W).min((self.rows as f32 * aspect) / WORLD_H) * 0.96;
        let ox = (self.cols as f32 - WORLD_W * sx) / 2.0;
        let oy = (self.rows as f32 - (WORLD_H * sx) / aspect) / 2.0;

        self.off.set_transform(sx, sx / aspect, ox, oy);

        draw_scene(&mut self.off, scene, t);

        let flick = (t * 8.0) as u32;
        let n = RAMP.len() - 1;

        let glow_radius = (self.cell_h * 0.55).max(2.0) as i32;

        for y in 0..self.rows {
            for x in 0..self.cols {
                let i = y * self.cols + x;
                let px = self.off.buf[i];
                if px == 0 { continue; }

                let r = (px >> 16) & 0xFF;
                let g = (px >> 8) & 0xFF;
                let b = px & 0xFF;
                let m = r.max(g).max(b);

                if m < 14 { continue; }

                let v = m as f32 / 255.0;

                let h = (x as u32).wrapping_mul(73856093)
                    ^ (y as u32).wrapping_mul(19349663)
                    ^ flick.wrapping_mul(83492791);
                let j = if h % 7 == 0 { if h & 8 != 0 { 1 } else { -1 } } else { 0 };
                let mut idx = ((v.powf(0.7) * n as f32).round() as i32 + j) as usize;
                idx = idx.clamp(1, n);
                let ch = RAMP[idx] as char;

                let bx = (x as f32 * self.cell_w) as i32;
                let by = (y as f32 * self.cell_h) as i32;

                let glow_intensity = 0.35 + 0.45 * v;
                let (cr, cg, cb) = (r as u8, g as u8, b as u8);

                let fr = cr as f32 * glow_intensity;
                let fg = cg as f32 * glow_intensity;
                let fb = cb as f32 * glow_intensity;
                let base_x = bx - glow_radius;
                let base_y = by - glow_radius;

                if let Some(mask) = self.glow_mask(ch, glow_radius) {
                    let mw = (8 + glow_radius * 2) as usize;
                    let mh = (8 + glow_radius * 2) as usize;
                    let sw = self.screen.w;
                    let sh = self.screen.h;
                    let sbuf = &mut self.screen.buf;
                    for my in 0..mh {
                        for mx in 0..mw {
                            let a = mask[my * mw + mx];
                            if a <= 0.01 { continue; }
                            let px2 = base_x + mx as i32;
                            let py2 = base_y + my as i32;
                            if px2 < 0 || py2 < 0 || (px2 as usize) >= sw || (py2 as usize) >= sh {
                                continue;
                            }
                            let sidx = py2 as usize * sw + px2 as usize;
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

                let k = (1.25f32).min((40.0 + 215.0 * v) / m as f32);
                let sr = ((r as f32 * k) as u32).min(255) & 0xF8;
                let sg = ((g as f32 * k) as u32).min(255) & 0xF8;
                let sb = ((b as f32 * k) as u32).min(255) & 0xF8;

                self.screen.glyph_set(ch, bx, by, (sr as u8, sg as u8, sb as u8), 1);
            }
        }
    }
}

pub fn run_lilies() {
    let scene = build_scene();
    let mut window = Window::new(
        "ASCII Blue Lily",
        1100,
        900,
        WindowOptions { resize: true, ..WindowOptions::default() },
    ).expect("window");
    window.limit_update_rate(Some(Duration::from_micros(33_333)));

    let (mut w, mut h) = window.get_size();
    let mut renderer = Renderer::new(w, h);
    let mut screen_buf = vec![0u32; w * h];
    let t0 = Instant::now();
    let mut last = Instant::now();

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let (nw, nh) = window.get_size();
        if nw != w || nh != h {
            w = nw;
            h = nh;
            renderer = Renderer::new(w, h);
            screen_buf = vec![0u32; w * h];
        }
        let now = Instant::now();
        if now.duration_since(last).as_secs_f32() < 1.0 / FPS {
            continue;
        }
        last = now;
        let t = now.duration_since(t0).as_secs_f32() * 1.5;

        renderer.render(&scene, t);

        let rw = renderer.screen.w;
        let rh = renderer.screen.h;
        for y in 0..h.min(rh) {
            for x in 0..w.min(rw) {
                screen_buf[y * w + x] = renderer.screen.buf[y * rw + x];
            }
        }
        window.update_with_buffer(&screen_buf, w, h).unwrap();
    }
}