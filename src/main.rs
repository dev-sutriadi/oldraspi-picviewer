use image::{imageops::FilterType, DynamicImage, GenericImageView};
use std::{
    env, fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use x11rb::{
    connection::{Connection, RequestConnection},
    protocol::{xproto::*, Event},
    wrapper::ConnectionExt as _,
};

const MAX_WIDTH: usize = 1024;
const MAX_HEIGHT: usize = 768;
const MIN_WIDTH: usize = 320;
const MIN_HEIGHT: usize = 240;
const SLIDE_INTERVAL: Duration = Duration::from_secs(3);
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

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
        let image = image::open(&files[index])
            .map_err(|e| format!("{}: {e}", files[index].display()))?;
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
    matches!(
        path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(),
        Some("jpg" | "jpeg" | "png" | "bmp" | "gif")
    )
}

fn collect_files(input: &Path) -> Result<(Vec<PathBuf>, usize), String> {
    let absolute = fs::canonicalize(input).map_err(|e| format!("{}: {e}", input.display()))?;
    if !absolute.is_file() {
        return Err(format!("Not a regular image file: {}", absolute.display()));
    }
    let dir = absolute.parent().ok_or("Cannot determine image directory")?;
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && supported(p))
        .collect();
    files.sort();
    let index = files.iter().position(|p| p == &absolute).ok_or("Unsupported image format")?;
    if files.is_empty() {
        return Err("No supported images found".into());
    }
    Ok((files, index))
}

#[derive(Clone, Copy)]
struct OutputFormat {
    depth: u8,
    bpp: u8,
    pad: u8,
    rmask: u32,
    gmask: u32,
    bmask: u32,
    msb_first: bool,
}

impl OutputFormat {
    fn detect(conn: &impl Connection, screen_num: usize) -> Self {
        let setup = conn.setup();
        let screen = &setup.roots[screen_num];
        let depth = screen.root_depth;
        let (bpp, pad) = setup.pixmap_formats.iter()
            .find(|f| f.depth == depth)
            .map(|f| (f.bits_per_pixel, f.scanline_pad))
            .unwrap_or((32, 32));
        let visual = screen.allowed_depths.iter()
            .flat_map(|d| d.visuals.iter())
            .find(|v| v.visual_id == screen.root_visual);
        let (r, g, b) = visual
            .map(|v| (v.red_mask, v.green_mask, v.blue_mask))
            .unwrap_or((0xff0000, 0xff00, 0xff));
        Self {
            depth, bpp, pad, rmask: r, gmask: g, bmask: b,
            msb_first: setup.image_byte_order == ImageOrder::MSB_FIRST,
        }
    }

    fn pack(channel: u32, mask: u32) -> u32 {
        if mask == 0 { return 0; }
        let shift = mask.trailing_zeros();
        let bits = (mask >> shift).count_ones();
        ((channel >> (8 - bits.min(8))) << shift) & mask
    }

    fn row_bytes(&self, width: usize) -> usize {
        let pad = (self.pad as usize).max(8);
        (width * self.bpp as usize + pad - 1) / pad * pad / 8
    }

    fn convert_row(&self, src: &[u32], out: &mut Vec<u8>) {
        let start = out.len();
        for &pixel in src {
            let value = Self::pack(pixel >> 16 & 255, self.rmask)
                | Self::pack(pixel >> 8 & 255, self.gmask)
                | Self::pack(pixel & 255, self.bmask);
            match self.bpp {
                32 => out.extend_from_slice(
                    &if self.msb_first { value.to_be_bytes() } else { value.to_le_bytes() }
                ),
                24 => {
                    let bytes = value.to_le_bytes();
                    if self.msb_first {
                        out.extend_from_slice(&[bytes[2], bytes[1], bytes[0]]);
                    } else {
                        out.extend_from_slice(&bytes[..3]);
                    }
                }
                _ => {
                    let half = value as u16;
                    out.extend_from_slice(
                        &if self.msb_first { half.to_be_bytes() } else { half.to_le_bytes() }
                    );
                }
            }
        }
        out.resize(start + self.row_bytes(src.len()), 0);
    }
}

fn present(
    conn: &impl Connection, window: Window, gc: Gcontext,
    pixels: &[u32], width: usize, height: usize,
    format: OutputFormat, max_request: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let row_bytes = format.row_bytes(width);
    let rows_per_request = ((max_request.saturating_sub(64)) / row_bytes).clamp(1, height);
    let mut y = 0usize;
    let mut data = Vec::with_capacity(rows_per_request * row_bytes);
    while y < height {
        let count = rows_per_request.min(height - y);
        data.clear();
        for row in y..y + count {
            let start = row * width;
            format.convert_row(&pixels[start..start + width], &mut data);
        }
        conn.put_image(
            ImageFormat::Z_PIXMAP, window, gc, width as u16, count as u16,
            0, y as i16, 0, format.depth, &data,
        )?;
        y += count;
    }
    conn.flush()?;
    Ok(())
}

fn set_title(
    conn: &impl Connection, window: Window, title: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    conn.change_property8(
        PropMode::REPLACE, window, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes()
    )?;
    conn.change_property8(
        PropMode::REPLACE, window, AtomEnum::WM_ICON_NAME, AtomEnum::STRING, title.as_bytes()
    )?;
    conn.flush()?;
    Ok(())
}

fn key_symbol(
    conn: &impl Connection, keycode: u8, shift: bool,
) -> Result<u32, Box<dyn std::error::Error>> {
    let setup = conn.setup();
    let min = setup.min_keycode;
    let max = setup.max_keycode;
    let mapping = conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
    let per = mapping.keysyms_per_keycode as usize;
    let base = keycode.saturating_sub(min) as usize * per;
    let column = if shift && per > 1 { 1 } else { 0 };
    Ok(mapping.keysyms.get(base + column).copied().unwrap_or(0))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(argument) = env::args_os().nth(1) else {
        eprintln!("Usage: rpv <image-file>");
        std::process::exit(2);
    };
    let (files, index) = match collect_files(Path::new(&argument)) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("rpv: {error}");
            std::process::exit(1);
        }
    };
    let mut viewer = match Viewer::open(files, index) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("rpv: {error}");
            std::process::exit(1);
        }
    };

    let (conn, screen_num) = x11rb::connect(None)
        .map_err(|e| format!("Cannot connect to X11 (DISPLAY): {e}"))?;
    let screen = &conn.setup().roots[screen_num];
    let format = OutputFormat::detect(&conn, screen_num);
    let max_request = conn.maximum_request_bytes();

    let max_width = (screen.width_in_pixels as usize).min(MAX_WIDTH).max(1);
    let max_height = (screen.height_in_pixels as usize).min(MAX_HEIGHT).max(1);
    let (image_width, image_height) = viewer.dimensions();
    let width = (image_width as usize).min(max_width).max(MIN_WIDTH.min(max_width));
    let height = (image_height as usize).min(max_height).max(MIN_HEIGHT.min(max_height));
    let x = (screen.width_in_pixels as i32 - width as i32).max(0) / 2;
    let y = (screen.height_in_pixels as i32 - height as i32).max(0) / 2;

    let window = conn.generate_id()?;
    let gc = conn.generate_id()?;
    conn.create_window(
        format.depth, window, screen.root, x as i16, y as i16,
        width as u16, height as u16, 0, WindowClass::INPUT_OUTPUT, 0,
        &CreateWindowAux::new()
            .background_pixel(screen.black_pixel)
            .event_mask(EventMask::EXPOSURE | EventMask::KEY_PRESS | EventMask::STRUCTURE_NOTIFY),
    )?;
    conn.create_gc(gc, window, &CreateGCAux::new())?;

    let protocols = conn.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
    let delete_window = conn.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
    conn.change_property32(
        PropMode::REPLACE, window, protocols, AtomEnum::ATOM, &[delete_window]
    )?;
    set_title(&conn, window, &viewer.title())?;
    conn.map_window(window)?;
    conn.flush()?;

    let mut last_slide = Instant::now();
    let mut slideshow = false;
    let mut redraw = true;
    let mut running = true;

    while running {
        while let Some(event) = conn.poll_for_event()? {
            match event {
                Event::ClientMessage(message)
                    if message.data.as_data32()[0] == delete_window => running = false,
                Event::Expose(_) => redraw = true,
                Event::KeyPress(key) => {
                    let state = u16::from(key.state);
                    let symbol = key_symbol(&conn, key.detail, state & 1 != 0)?;
                    let mut changed = false;
                    match symbol {
                        0xff53 | 0x6e | 0x4e => {
                            let next = (viewer.index + 1) % viewer.files.len();
                            if let Err(error) = viewer.load(next) { eprintln!("rpv: {error}"); }
                            changed = true;
                        }
                        0xff51 | 0x70 | 0x50 => {
                            let previous = if viewer.index == 0 {
                                viewer.files.len() - 1
                            } else { viewer.index - 1 };
                            if let Err(error) = viewer.load(previous) { eprintln!("rpv: {error}"); }
                            changed = true;
                        }
                        0x66 | 0x46 => { viewer.fit = true; changed = true; }
                        0x31 => { viewer.fit = false; viewer.zoom = 1.0; changed = true; }
                        0x2b | 0x3d => {
                            viewer.fit = false;
                            viewer.zoom = (viewer.zoom * 1.2).min(8.0);
                            changed = true;
                        }
                        0x2d => {
                            viewer.fit = false;
                            viewer.zoom = (viewer.zoom / 1.2).max(0.1);
                            changed = true;
                        }
                        0x72 | 0x52 => { viewer.rotated = (viewer.rotated + 1) % 4; changed = true; }
                        0x20 => { slideshow = !slideshow; last_slide = Instant::now(); }
                        0xff1b | 0x71 | 0x51 => running = false,
                        _ => {}
                    }
                    if changed {
                        set_title(&conn, window, &viewer.title())?;
                        redraw = true;
                    }
                }
                _ => {}
            }
        }

        if slideshow && last_slide.elapsed() >= SLIDE_INTERVAL {
            let next = (viewer.index + 1) % viewer.files.len();
            if let Err(error) = viewer.load(next) { eprintln!("rpv: {error}"); }
            set_title(&conn, window, &viewer.title())?;
            last_slide = Instant::now();
            redraw = true;
        }

        if redraw && running {
            let pixels = viewer.render(width, height);
            present(&conn, window, gc, &pixels, width, height, format, max_request)?;
            redraw = false;
        }
        thread::sleep(FRAME_INTERVAL);
    }

    conn.destroy_window(window)?;
    conn.flush()?;
    Ok(())
}
