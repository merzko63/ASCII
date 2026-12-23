#![allow(dead_code)]
#![allow(unused_variables)]
#![allow(unused_assignments)]
#![allow(non_snake_case)]
mod rose;
mod tree;
mod fireworks;
mod lilies;
mod bouquet;

use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, DynamicImage, GenericImageView};
use std::collections::HashSet;
use std::env;
use std::io::{self, BufReader, Write};
use std::thread;
use std::time::{Duration, Instant};
use terminal_size::{terminal_size, Height, Width};

const PHRASE: &str = "ASCII";
const TERM_ASPECT: f32 = 0.5;

struct TerminalGuard;
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = write!(io::stdout(), "\x1B[?1049l\x1B[?25h\x1B[0m");
        let _ = io::stdout().flush();
    }
}

struct FrameData {
    img: DynamicImage,
    delay: Duration,
}

fn load_image(path: &str) -> Vec<FrameData> {
    if let Ok(file) = std::fs::File::open(path) {
        let reader = BufReader::new(file);
        if let Ok(decoder) = GifDecoder::new(reader) {
            if let Ok(frames) = decoder.into_frames().collect_frames() {
                if !frames.is_empty() {
                    return frames
                        .into_iter()
                        .map(|f| {
                            let delay_num = f.delay().numer_denom_ms();
                            let delay_ms = if delay_num.1 == 0 {
                                20
                            } else {
                                (delay_num.0 / delay_num.1).max(20)
                            };
                            FrameData {
                                img: DynamicImage::ImageRgba8(f.into_buffer()),
                                delay: Duration::from_millis(delay_ms as u64),
                            }
                        })
                        .collect();
                }
            }
        }
    }
    Vec::new()
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let flags: HashSet<&str> = args.iter().skip(1).map(|s| s.as_str()).collect();

    if flags.contains("--bouquet") {
        bouquet::run_Bouquet();
        return;
    }
    if flags.contains("--tree") {
        tree::run_tree();
        return;
    }
    if flags.contains("--fireworks") {
        fireworks::run_fireworks();
        return;
    }
    if flags.contains("--lilies") {
        lilies::run_lilies();
        return;
    }
    if flags.contains("--rose") {
        rose::run_rose();
        return;
    }

    let _guard = TerminalGuard;
    let path = args.get(1).map(|s| s.as_str()).unwrap_or("rose.gif");
    let frames = load_image(path);

    let (tw, th) = terminal_size()
        .map(|(Width(w), Height(h))| (w as usize, h as usize))
        .unwrap_or((80, 24));

    if frames.is_empty() {
        let mut i = 0usize;
        let mut last = Instant::now();
        loop {
            if last.elapsed() >= Duration::from_millis(80) {
                last = Instant::now();
                i = i.wrapping_add(1);
                let msg = format!("\x1B[H{} {}\r\n", PHRASE, ".".repeat((i % 20) + 1));
                print!("{msg}");
                let _ = io::stdout().flush();
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    let mut idx = 0usize;
    let mut last_frame = Instant::now();
    let mut out = String::new();
    loop {
        let frame = &frames[idx % frames.len()];
        if last_frame.elapsed() >= frame.delay {
            last_frame = Instant::now();
            let (iw, ih) = frame.img.dimensions();
            let aspect = if ih == 0 { 1.0 } else { iw as f32 / ih as f32 };
            let target_w = tw
                .min(((th as f32) * aspect / TERM_ASPECT) as usize)
                .max(1);
            let target_h = ((target_w as f32 * TERM_ASPECT / aspect) as usize).max(1);
            let small = frame.img.resize(
                target_w as u32,
                target_h as u32,
                image::imageops::FilterType::Nearest,
            );
            let (sw, sh) = small.dimensions();

            out.clear();
            out.push_str("\x1B[H");
            for y in 0..sh {
                for x in 0..sw {
                    let p = small.get_pixel(x, y);
                    let [r, g, b, a] = p.0;
                    if a < 64 {
                        out.push(' ');
                    } else {
                        let lum =
                            (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
                        let ch = if lum > 0.85 {
                            '@'
                        } else if lum > 0.7 {
                            '#'
                        } else if lum > 0.55 {
                            '*'
                        } else if lum > 0.4 {
                            '+'
                        } else if lum > 0.25 {
                            '='
                        } else if lum > 0.1 {
                            '-'
                        } else {
                            '.'
                        };
                        out.push(ch);
                    }
                }
                out.push_str("\r\n");
            }
            print!("{out}");
            let _ = io::stdout().flush();
            idx = idx.wrapping_add(1);
        }
        thread::sleep(Duration::from_millis(10));
    }
}
