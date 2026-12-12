mod rose;
mod tree;
mod fireworks;
mod lilies;

use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, DynamicImage, GenericImageView};
use std::env;
use std::io::{self, BufReader, Write};
use std::thread;
use std::time::{Duration, Instant};
use terminal_size::{terminal_size, Height, Width};

const PHRASE: &str = "The Love";

struct TerminalGuard;
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        print!("\x1B[?1049l\x1B[?25h\x1B[0m");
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
                                100
                            } else {
                                (delay_num.0 as u64 * 1000) / delay_num.1 as u64
                            }
                                .max(10)
                                .min(100);
                            FrameData {
                                img: DynamicImage::ImageRgba8(f.buffer().clone()),
                                delay: Duration::from_millis(delay_ms),
                            }
                        })
                        .collect();
                }
            }
        }
    }
    let img = image::open(path).expect("Failed to open image");
    vec![FrameData {
        img,
        delay: Duration::from_millis(100),
    }]
}

fn get_pixel(img: &DynamicImage, x: i32, y: i32) -> Option<(u8, u8, u8)> {
    let w = img.width() as i32;
    let h = img.height() as i32;
    if x >= 0 && x < w && y >= 0 && y < h {
        let p = img.get_pixel(x as u32, y as u32);
        let a = p[3] as f32 / 255.0;
        Some((
            (p[0] as f32 * a) as u8,
            (p[1] as f32 * a) as u8,
            (p[2] as f32 * a) as u8,
        ))
    } else {
        None
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <path> | --rose | --tree | --fireworks | --corvette", args[0]);
        std::process::exit(1);
    }
    if args[1] == "--rose" {
        print!("\x1B[?1049h\x1B[?25l");
        io::stdout().flush().unwrap();
        let _guard = TerminalGuard;
        rose::run_rose();
        return;
    }
    if args[1] == "--tree" {
        tree::run_tree();
        return;
    }
    if args[1] == "--fireworks" {
        fireworks::run_fireworks();
        return;
    }
    if args[1] == "--lilies" {
        print!("\x1B[?1049h\x1B[?25l");
        std::io::stdout().flush().unwrap();
        let _guard = TerminalGuard;
        lilies::run_lilies();
        return;
    }
    let path = &args[1];
    let original_frames = load_image(path);
    if original_frames.is_empty() {
        eprintln!("No frames loaded");
        std::process::exit(1);
    }
    let mut last_width = 0;
    let mut last_height = 0;
    let mut cached_frames: Vec<FrameData> = Vec::new();
    let mut offset_x = 0i32;
    let mut offset_y = 0i32;
    print!("\x1B[?1049h\x1B[?25l");
    io::stdout().flush().unwrap();
    let _guard = TerminalGuard;
    loop {
        let size = terminal_size();
        let (ascii_width, ascii_height) = if let Some((Width(w), Height(h))) = size {
            let w = w.max(10);
            let h = h.max(5);
            ((w as u32).saturating_sub(2), (h as u32).saturating_sub(2))
        } else {
            (120, 40)
        };
        let size_changed = ascii_width != last_width || ascii_height != last_height;
        if size_changed {
            last_width = ascii_width;
            last_height = ascii_height;
            if ascii_width == 0 || ascii_height == 0 {
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            let target_w = ascii_width;
            let target_h = ascii_height * 2;
            cached_frames = original_frames
                .iter()
                .map(|f| {
                    let resized = f.img.resize(
                        target_w,
                        target_h,
                        image::imageops::FilterType::Lanczos3,
                    );
                    FrameData {
                        img: resized,
                        delay: f.delay,
                    }
                })
                .collect();
            if let Some(first) = cached_frames.first() {
                let (img_w, img_h) = first.img.dimensions();
                offset_x = (ascii_width as i32 - img_w as i32) / 2;
                let raw_offset_y = (ascii_height as i32 * 2 - img_h as i32) / 2;
                offset_y = if raw_offset_y % 2 != 0 {
                    raw_offset_y + 1
                } else {
                    raw_offset_y
                };
            }
        }
        if cached_frames.is_empty() {
            thread::sleep(Duration::from_millis(10));
            continue;
        }
        for frame in &cached_frames {
            let cur_size = terminal_size();
            let (cur_w, cur_h) = if let Some((Width(w), Height(h))) = cur_size {
                ((w as u32).saturating_sub(2), (h as u32).saturating_sub(2))
            } else {
                (last_width, last_height)
            };
            if cur_w != last_width || cur_h != last_height {
                break;
            }
            let start = Instant::now();
            print!("\x1B[H");
            let img = &frame.img;
            let mut output = String::with_capacity((ascii_width * ascii_height * 20) as usize);
            for y in 0..ascii_height {
                for x in 0..ascii_width {
                    let px = x as i32 - offset_x;
                    let py = (y as i32 * 2) - offset_y;
                    if let Some((r, g, b)) = get_pixel(img, px, py) {
                        let lum = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
                        let ramp_idx = ((lum / 255.0) * 255.0).clamp(0.0, 255.0) as usize;
                        let ch = PHRASE.as_bytes()[ramp_idx % PHRASE.len()] as char;
                        output.push_str(&format!("\x1B[38;2;{};{};{}m{}", r, g, b, ch));
                    } else {
                        output.push(' ');
                    }
                }
                output.push('\n');
            }
            output.push_str("\x1B[0m");
            print!("{}", output);
            io::stdout().flush().unwrap();
            let elapsed = start.elapsed();
            if frame.delay > elapsed {
                thread::sleep(frame.delay - elapsed);
            }
        }
    }
}