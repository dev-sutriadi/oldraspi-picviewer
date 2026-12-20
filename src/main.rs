use image::{imageops::FilterType, DynamicImage, GenericImageView};
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use std::{env, fs, path::{Path, PathBuf}, time::{Duration, Instant}};

const MAX_WIDTH: usize = 1024;
const MAX_HEIGHT: usize = 768;
const SLIDE_INTERVAL: Duration = Duration::from_secs(3);

struct Viewer {
    files: Vec<PathBuf>,
    index: usize,
    image: DynamicImage,
    zoom: f32,
    fit: bool,
    rotated: u8,
}

impl Viewer {
    fn open(files: Vec<PathBuf>, index: usize) -> Result<Self, String> {
        let image = image::open(&files[index]).map_err(|e| format!("{}: {e}", files[index].display()))?;
        Ok(Self { files, index, image, zoom: 1.0, fit: true, rotated: 0 })
    }

    fn load(&mut self, index: usize) -> Result<(), String> {
        let image = image::open(&self.files[index])
            .map_err(|e| format!("{}: {e}", self.files[index].display()))?;
        self.image = image;
        self.index = index;
        self.zoom = 1.0;
        self.fit = true;
        self.rotated = 0;
        Ok(())
    }

    fn dimensions(&self) -> (u32, u32) {
        let (w, h) = self.image.dimensions();
        if self.rotated % 2 == 1 { (h, w) } else { (w, h) }
    }

    fn title(&self) -> String {
        let name = self.files[self.index].file_name().unwrap_or_default().to_string_lossy();
        let (w, h) = self.dimensions();
        format!("OldRaspi Picture Viewer - {name} ({w}x{h}) [{}/{}]",
            self.index + 1, self.files.len())
    }

    fn render(&self, width: usize, height: usize) -> Vec<u32> {
        let mut output = vec![0x001b1f24; width * height];
        let mut image = match self.rotated {
            1 => self.image.rotate90(),
            2 => self.image.rotate180(),
            3 => self.image.rotate270(),
            _ => self.image.clone(),
        };
        let (iw, ih) = image.dimensions();
        let scale = if self.fit {
            (width as f32 / iw as f32).min(height as f32 / ih as f32)
        } else { self.zoom };
        let rw = ((iw as f32 * scale).round() as u32).max(1).min(width as u32);
        let rh = ((ih as f32 * scale).round() as u32).max(1).min(height as u32);
        image = image.resize_exact(rw, rh, FilterType::Triangle);
        let rgb = image.to_rgb8();
        let left = (width - rw as usize) / 2;
        let top = (height - rh as usize) / 2;
        for y in 0..rh as usize {
            for x in 0..rw as usize {
                let p = rgb.get_pixel(x as u32, y as u32);
                output[(top + y) * width + left + x] =
                    ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32;
            }
        }
        output
    }
}

fn supported(path: &Path) -> bool {
    matches!(path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(),
        Some("jpg" | "jpeg" | "png" | "bmp" | "gif"))
}

fn collect_files(input: &Path) -> Result<(Vec<PathBuf>, usize), String> {
    let absolute = fs::canonicalize(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let dir = absolute.parent().ok_or("Cannot determine image directory")?;
    let mut files: Vec<PathBuf> = fs::read_dir(dir).map_err(|e| e.to_string())?
        .filter_map(Result::ok).map(|e| e.path()).filter(|p| p.is_file() && supported(p)).collect();
    files.sort();
    let index = files.iter().position(|p| p == &absolute).ok_or("Unsupported image format")?;
    if files.is_empty() { return Err("No supported images found".into()); }
    Ok((files, index))
}

fn main() {
    let Some(argument) = env::args_os().nth(1) else {
        eprintln!("Usage: oldraspi-picture-viewer <image-file>");
        std::process::exit(2);
    };
    let (files, index) = match collect_files(Path::new(&argument)) {
        Ok(v) => v, Err(e) => { eprintln!("Error: {e}"); std::process::exit(1); }
    };
    let mut viewer = match Viewer::open(files, index) {
        Ok(v) => v, Err(e) => { eprintln!("Error: {e}"); std::process::exit(1); }
    };
    let (iw, ih) = viewer.dimensions();
    let width = (iw as usize).min(MAX_WIDTH).max(320);
    let height = (ih as usize).min(MAX_HEIGHT).max(240);
    let mut window = Window::new(&viewer.title(), width, height, WindowOptions {
        resize: false, ..WindowOptions::default()
    }).unwrap_or_else(|e| { eprintln!("Cannot open X11 window: {e}"); std::process::exit(1); });
    window.limit_update_rate(Some(Duration::from_micros(33_333)));
    let mut last_slide = Instant::now();
    let mut slideshow = false;

    while window.is_open() && !window.is_key_down(Key::Escape) && !window.is_key_down(Key::Q) {
        let mut changed = false;
        for key in window.get_keys_pressed(KeyRepeat::No) {
            match key {
                Key::Right | Key::N => {
                    let next = (viewer.index + 1) % viewer.files.len();
                    if let Err(e) = viewer.load(next) { eprintln!("Error: {e}"); }
                    changed = true;
                }
                Key::Left | Key::P => {
                    let prev = if viewer.index == 0 { viewer.files.len() - 1 } else { viewer.index - 1 };
                    if let Err(e) = viewer.load(prev) { eprintln!("Error: {e}"); }
                    changed = true;
                }
                Key::Equal | Key::NumPadAdd => { viewer.fit = false; viewer.zoom = (viewer.zoom * 1.2).min(8.0); changed = true; }
                Key::Minus | Key::NumPadSubtract => { viewer.fit = false; viewer.zoom = (viewer.zoom / 1.2).max(0.1); changed = true; }
                Key::F => { viewer.fit = true; changed = true; }
                Key::Key1 => { viewer.fit = false; viewer.zoom = 1.0; changed = true; }
                Key::R => { viewer.rotated = (viewer.rotated + 1) % 4; changed = true; }
                Key::Space => { slideshow = !slideshow; last_slide = Instant::now(); }
                _ => {}
            }
        }
        if slideshow && last_slide.elapsed() >= SLIDE_INTERVAL {
            let next = (viewer.index + 1) % viewer.files.len();
            if let Err(e) = viewer.load(next) { eprintln!("Error: {e}"); }
            last_slide = Instant::now();
            changed = true;
        }
        if changed { window.set_title(&viewer.title()); }
        let buffer = viewer.render(width, height);
        if window.update_with_buffer(&buffer, width, height).is_err() { break; }
    }
}
