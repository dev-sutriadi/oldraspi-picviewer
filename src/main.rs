mod load;
mod message;
mod view;

use ab_glyph::FontVec;
use image::{imageops, RgbImage};
use std::{
    env,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use view::View;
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
const ZOOM_STEP: f32 = 1.2;
/// Share of the window that one Shift+arrow press moves.
const PAN_STEP: f32 = 0.25;

struct Viewer {
    files: Vec<PathBuf>,
    index: usize,
    /// The decoded image as shown, rotation included, or why it cannot be shown.
    image: Result<RgbImage, String>,
    font: Option<FontVec>,
}

impl Viewer {
    fn open(files: Vec<PathBuf>, index: usize) -> Self {
        let mut viewer = Self { files, index, image: Err(String::new()), font: None };
        viewer.load(index);
        viewer
    }

    /// Always moves to `index`: a broken file shows its error and never blocks navigation.
    fn load(&mut self, index: usize) {
        self.index = index;
        // Free the old image first; two large photos may not fit in memory together.
        self.image = Err(String::new());
        self.image = load::decode(&self.files[index]);
        if let Err(error) = &self.image {
            eprintln!("rpv: {}: {error}", self.files[index].display());
            if self.font.is_none() {
                self.font = message::load_font();
            }
        }
    }

    fn next(&self) -> usize {
        (self.index + 1) % self.files.len()
    }

    fn previous(&self) -> usize {
        (self.index + self.files.len() - 1) % self.files.len()
    }

    fn rotate(&mut self) {
        if let Ok(image) = &mut self.image {
            *image = imageops::rotate90(image);
        }
    }

    fn name(&self) -> String {
        let path = &self.files[self.index];
        path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
    }

    fn title(&self) -> String {
        let size = match &self.image {
            Ok(image) => format!("{}x{}", image.width(), image.height()),
            Err(_) => "cannot open".into(),
        };
        format!("OldRaspi Picture Viewer - {} ({size}) [{}/{}]",
            self.name(), self.index + 1, self.files.len())
    }

    fn render(&self, view: &View) -> Vec<u32> {
        match &self.image {
            Ok(image) => view.render(image),
            Err(error) => {
                let text = format!("Cannot open {}\n{error}", self.name());
                message::render(self.font.as_ref(), &text, view.width, view.height)
            }
        }
    }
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
    let symbol = |column: usize| mapping.keysyms.get(base + column).copied().unwrap_or(0);
    // Keys such as the arrows have no separate Shift symbol.
    Ok(match symbol(column) {
        0 => symbol(0),
        shifted => shifted,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(argument) = env::args_os().nth(1) else {
        eprintln!("Usage: rpv <image-file>");
        std::process::exit(2);
    };
    let (files, index) = load::collect_files(Path::new(&argument));
    let mut viewer = Viewer::open(files, index);

    let (conn, screen_num) = x11rb::connect(None)
        .map_err(|e| format!("Cannot connect to X11 (DISPLAY): {e}"))?;
    let screen = &conn.setup().roots[screen_num];
    let format = OutputFormat::detect(&conn, screen_num);
    let max_request = conn.maximum_request_bytes();

    let max_width = (screen.width_in_pixels as usize).min(MAX_WIDTH).max(1);
    let max_height = (screen.height_in_pixels as usize).min(MAX_HEIGHT).max(1);
    let (image_width, image_height) = viewer.image.as_ref().map_or((0, 0), |image| image.dimensions());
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
            .event_mask(
                EventMask::EXPOSURE | EventMask::KEY_PRESS | EventMask::STRUCTURE_NOTIFY
                    | EventMask::BUTTON_PRESS | EventMask::BUTTON1_MOTION,
            ),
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

    let mut view = View::new(width, height);
    let mut drag = (0i16, 0i16);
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
                Event::ConfigureNotify(event) => {
                    let size = (usize::from(event.width).max(1), usize::from(event.height).max(1));
                    if size != (view.width, view.height) {
                        view.resize(viewer.image.as_ref().ok(), size.0, size.1);
                        redraw = true;
                    }
                }
                Event::ButtonPress(button) if button.detail == 1 => {
                    drag = (button.event_x, button.event_y);
                }
                Event::MotionNotify(motion) => {
                    if let Ok(image) = &viewer.image {
                        let dx = f32::from(drag.0) - f32::from(motion.event_x);
                        let dy = f32::from(drag.1) - f32::from(motion.event_y);
                        redraw |= view.pan(image, dx, dy);
                    }
                    drag = (motion.event_x, motion.event_y);
                }
                Event::KeyPress(key) => {
                    let state = u16::from(key.state);
                    let shift = state & 1 != 0;
                    let symbol = key_symbol(&conn, key.detail, shift)?;
                    let step = (view.width as f32 * PAN_STEP, view.height as f32 * PAN_STEP);
                    let mut changed = false;
                    match (symbol, &viewer.image) {
                        (0xff51, Ok(image)) if shift => redraw |= view.pan(image, -step.0, 0.0),
                        (0xff53, Ok(image)) if shift => redraw |= view.pan(image, step.0, 0.0),
                        (0xff52, Ok(image)) => redraw |= view.pan(image, 0.0, -step.1),
                        (0xff54, Ok(image)) => redraw |= view.pan(image, 0.0, step.1),
                        (0xff53 | 0x6e | 0x4e, _) => {
                            viewer.load(viewer.next());
                            view.fit();
                            changed = true;
                        }
                        (0xff51 | 0x70 | 0x50, _) => {
                            viewer.load(viewer.previous());
                            view.fit();
                            changed = true;
                        }
                        (0x66 | 0x46, _) => { view.fit(); redraw = true; }
                        (0x31, Ok(image)) => { view.set_zoom(image, 1.0); redraw = true; }
                        (0x2b | 0x3d, Ok(image)) => {
                            view.zoom_by(image, ZOOM_STEP);
                            redraw = true;
                        }
                        (0x2d, Ok(image)) => {
                            view.zoom_by(image, 1.0 / ZOOM_STEP);
                            redraw = true;
                        }
                        (0x72 | 0x52, Ok(_)) => {
                            viewer.rotate();
                            if let Ok(image) = &viewer.image { view.recentre(image); }
                            changed = true;
                        }
                        (0x20, _) => { slideshow = !slideshow; last_slide = Instant::now(); }
                        (0xff1b | 0x71 | 0x51, _) => running = false,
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
            viewer.load(viewer.next());
            view.fit();
            set_title(&conn, window, &viewer.title())?;
            last_slide = Instant::now();
            redraw = true;
        }

        if redraw && running {
            let pixels = viewer.render(&view);
            present(&conn, window, gc, &pixels, view.width, view.height, format, max_request)?;
            redraw = false;
        }
        thread::sleep(FRAME_INTERVAL);
    }

    conn.destroy_window(window)?;
    conn.flush()?;
    Ok(())
}
