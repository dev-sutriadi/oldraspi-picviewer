//! Zoom, pan and CPU rendering. Knows nothing about X11.
use image::{imageops, imageops::FilterType, RgbImage};

/// Workspace colour of classic Windows applications.
pub const BACKGROUND: u32 = 0x00808080;
const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zoom {
    /// Shrinks a large image to the window; a small one keeps its actual size.
    Auto,
    /// Fills the window, enlarging small images too.
    Fit,
    Fixed(f32),
}

pub struct View {
    pub width: usize,
    pub height: usize,
    pub zoom: Zoom,
    /// Image point, in image pixels, shown at the window centre.
    centre: (f32, f32),
}

/// Placement of one axis: source start and length, then target start and length.
type Span = (u32, u32, i64, u32);

impl View {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, zoom: Zoom::Auto, centre: (0.0, 0.0) }
    }

    pub fn scale(&self, image: &RgbImage) -> f32 {
        let (iw, ih) = image.dimensions();
        let fit = (self.width as f32 / iw as f32).min(self.height as f32 / ih as f32);
        match self.zoom {
            Zoom::Auto => fit.min(1.0),
            Zoom::Fit => fit,
            Zoom::Fixed(zoom) => zoom,
        }
    }

    /// Shows the middle of the image again without changing the zoom.
    pub fn recentre(&mut self, image: &RgbImage) {
        self.centre = (image.width() as f32 / 2.0, image.height() as f32 / 2.0);
    }

    pub fn set_zoom(&mut self, image: &RgbImage, zoom: f32) {
        if !matches!(self.zoom, Zoom::Fixed(_)) {
            self.recentre(image);
        }
        self.zoom = Zoom::Fixed(zoom);
        self.clamp(image);
    }

    pub fn zoom_by(&mut self, image: &RgbImage, factor: f32) {
        let scale = self.scale(image);
        // The fitted scale can lie outside the limits; never jump towards them the wrong way.
        let zoom = (scale * factor).clamp(MIN_ZOOM.min(scale), MAX_ZOOM.max(scale));
        // Stop at 100% on the way, where the image is sharp.
        let passes = (scale < 0.999 && zoom > 1.0) || (scale > 1.001 && zoom < 1.0);
        self.set_zoom(image, if passes { 1.0 } else { zoom });
    }

    /// Size of the whole image at the current zoom, in window pixels.
    pub fn content(&self, image: &RgbImage) -> (i32, i32) {
        let scale = self.scale(image);
        let size = |v: u32| ((v as f32 * scale).round() as i32).max(1);
        (size(image.width()), size(image.height()))
    }

    /// Window pixels hidden to the left of and above the visible area.
    pub fn scroll(&self, image: &RgbImage) -> (i32, i32) {
        if !matches!(self.zoom, Zoom::Fixed(_)) {
            return (0, 0);
        }
        let scale = self.scale(image);
        let hidden = |centre: f32, window: usize| {
            ((centre * scale - window as f32 / 2.0).round() as i32).max(0)
        };
        (hidden(self.centre.0, self.width), hidden(self.centre.1, self.height))
    }

    pub fn scroll_to(&mut self, image: &RgbImage, x: i32, y: i32) {
        let scale = self.scale(image);
        self.centre = (
            (x as f32 + self.width as f32 / 2.0) / scale,
            (y as f32 + self.height as f32 / 2.0) / scale,
        );
        self.clamp(image);
    }

    /// Moves the visible area by window pixels. Returns whether anything changed.
    pub fn pan(&mut self, image: &RgbImage, dx: f32, dy: f32) -> bool {
        let Zoom::Fixed(zoom) = self.zoom else { return false };
        let before = self.centre;
        self.centre = (before.0 + dx / zoom, before.1 + dy / zoom);
        self.clamp(image);
        self.centre != before
    }

    pub fn resize(&mut self, image: Option<&RgbImage>, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        if let Some(image) = image {
            self.clamp(image);
        }
    }

    /// Keeps the image edges at or outside the window edges, or centred when it is smaller.
    fn clamp(&mut self, image: &RgbImage) {
        let Zoom::Fixed(zoom) = self.zoom else { return };
        let axis = |centre: f32, size: u32, window: usize| {
            let (size, half) = (size as f32, window as f32 / zoom / 2.0);
            if size <= half * 2.0 { size / 2.0 } else { centre.clamp(half, size - half) }
        };
        self.centre = (
            axis(self.centre.0, image.width(), self.width),
            axis(self.centre.1, image.height(), self.height),
        );
    }

    fn span(centre: f32, size: u32, window: usize, scale: f32) -> Span {
        // Window coordinate of the image's first pixel.
        let origin = (window as f32 / 2.0 - centre * scale).round();
        let first = ((-origin / scale).floor().max(0.0) as u32).min(size - 1);
        let last = (((window as f32 - origin) / scale).ceil().max(0.0) as u32).clamp(first + 1, size);
        let start = (origin + first as f32 * scale).round();
        let end = (origin + last as f32 * scale).round();
        (first, last - first, start as i64, ((end - start) as u32).max(1))
    }

    /// `draft` picks the nearest pixels, which keeps scrolling quick on a slow CPU.
    pub fn render(&self, image: &RgbImage, background: u32, draft: bool) -> Vec<u32> {
        let mut output = vec![background; self.width * self.height];
        let scale = self.scale(image);
        let centre = match self.zoom {
            Zoom::Fixed(_) => self.centre,
            _ => (image.width() as f32 / 2.0, image.height() as f32 / 2.0),
        };
        let (sx, sw, left, tw) = Self::span(centre.0, image.width(), self.width, scale);
        let (sy, sh, top, th) = Self::span(centre.1, image.height(), self.height, scale);

        // Only the visible part is scaled; at 100% it is copied straight from the image.
        let scaled;
        let (source, ox, oy) = if (tw, th) == (sw, sh) {
            (image, sx, sy)
        } else {
            let visible = imageops::crop_imm(image, sx, sy, sw, sh);
            scaled = imageops::resize(&*visible, tw, th, if draft { FilterType::Nearest } else { FilterType::Triangle });
            (&scaled, 0, 0)
        };
        let columns = visible_range(left, tw, self.width);
        for y in visible_range(top, th, self.height) {
            let row = (top + i64::from(y)) as usize * self.width;
            for x in columns.clone() {
                let p = source.get_pixel(ox + x, oy + y);
                output[row + (left + i64::from(x)) as usize] =
                    u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]);
            }
        }
        output
    }
}

/// Offsets within a target of `length` starting at `start` that fall inside the window.
fn visible_range(start: i64, length: u32, window: usize) -> std::ops::Range<u32> {
    let first = (-start).clamp(0, i64::from(length));
    let last = (window as i64 - start).clamp(first, i64::from(length));
    first as u32..last as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    const INK: u32 = 0x0000ff;

    /// A blue square of `side` pixels in the middle of a red image.
    fn square(width: u32, height: u32, side: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            let inside = |v: u32, size: u32| v >= (size - side) / 2 && v < (size + side) / 2;
            if inside(x, width) && inside(y, height) { Rgb([0, 0, 255]) } else { Rgb([255, 0, 0]) }
        })
    }

    fn ink_size(view: &View, image: &RgbImage) -> (usize, usize) {
        let pixels = view.render(image, BACKGROUND, false);
        assert_eq!(pixels.len(), view.width * view.height);
        let hits: Vec<_> = (0..pixels.len())
            .filter(|&i| pixels[i] & 0xff > 0x80 && pixels[i] >> 16 < 0x80)
            .map(|i| (i % view.width, i / view.width))
            .collect();
        let extent = |v: Vec<usize>| v.iter().max().unwrap() - v.iter().min().unwrap() + 1;
        (extent(hits.iter().map(|h| h.0).collect()), extent(hits.iter().map(|h| h.1).collect()))
    }

    #[test]
    fn zoom_keeps_the_aspect_ratio() {
        let image = square(400, 200, 40);
        let mut view = View::new(100, 100);
        assert_eq!(ink_size(&view, &image), (10, 10));
        view.set_zoom(&image, 1.0);
        assert_eq!(ink_size(&view, &image), (40, 40));
        view.set_zoom(&image, 2.0);
        assert_eq!(ink_size(&view, &image), (80, 80));
    }

    #[test]
    fn actual_size_copies_pixels() {
        let image = square(300, 300, 1);
        let mut view = View::new(100, 100);
        view.set_zoom(&image, 1.0);
        assert_eq!(view.render(&image, BACKGROUND, false).iter().filter(|&&p| p == INK).count(), 1);
    }

    #[test]
    fn zooming_starts_from_the_fitted_scale() {
        let image = square(1000, 1000, 100);
        let mut view = View::new(50, 50);
        view.zoom_by(&image, 1.2);
        assert!((view.scale(&image) - 0.06).abs() < 0.001);
        for _ in 0..40 {
            view.zoom_by(&image, 1.2);
        }
        assert_eq!(view.scale(&image), MAX_ZOOM);
    }

    #[test]
    fn small_images_grow_only_on_request() {
        let image = square(50, 50, 10);
        let mut view = View::new(100, 100);
        assert_eq!(view.scale(&image), 1.0);
        view.zoom = Zoom::Fit;
        assert_eq!(view.scale(&image), 2.0);
    }

    #[test]
    fn zooming_stops_at_actual_size() {
        let image = square(100, 100, 10);
        let mut view = View::new(100, 100);
        view.set_zoom(&image, 0.9);
        view.zoom_by(&image, 1.25);
        assert_eq!(view.zoom, Zoom::Fixed(1.0));
        view.zoom_by(&image, 1.25);
        assert_eq!(view.zoom, Zoom::Fixed(1.25));
    }

    #[test]
    fn scroll_positions_round_trip() {
        let image = square(1000, 500, 10);
        let mut view = View::new(200, 100);
        assert_eq!(view.scroll(&image), (0, 0));
        view.set_zoom(&image, 0.5);
        assert_eq!((view.content(&image), view.scroll(&image)), ((500, 250), (150, 75)));
        view.scroll_to(&image, 40, 9999);
        assert_eq!(view.scroll(&image), (40, 150));
    }

    #[test]
    fn pan_stops_at_the_edges() {
        let image = square(300, 100, 10);
        let mut view = View::new(100, 100);
        assert!(!view.pan(&image, 10.0, 0.0));
        view.set_zoom(&image, 1.0);
        assert!(view.pan(&image, 1000.0, 0.0));
        assert_eq!(view.centre, (250.0, 50.0));
        assert!(!view.pan(&image, 10.0, 10.0));
        assert!(!view.render(&image, BACKGROUND, false).contains(&BACKGROUND));
    }

    #[test]
    fn resizing_refits_and_reclamps() {
        let image = square(400, 200, 40);
        let mut view = View::new(400, 200);
        view.resize(Some(&image), 200, 200);
        assert_eq!(ink_size(&view, &image), (20, 20));
        view.set_zoom(&image, 1.0);
        view.pan(&image, 1000.0, 0.0);
        view.resize(Some(&image), 400, 200);
        assert_eq!(view.centre, (200.0, 100.0));
    }

    #[test]
    fn odd_sizes_never_go_out_of_bounds() {
        for (iw, ih) in [(1, 1), (1, 999), (999, 1), (37, 53)] {
            let image = RgbImage::new(iw, ih);
            for (w, h) in [(1, 1), (7, 300), (320, 240)] {
                let mut view = View::new(w, h);
                for zoom in [Zoom::Auto, Zoom::Fit] {
                    view.zoom = zoom;
                    view.render(&image, BACKGROUND, false);
                }
                for zoom in [0.1, 0.33, 1.0, 2.7, 8.0] {
                    view.set_zoom(&image, zoom);
                    for (dx, dy) in [(0.0, 0.0), (1e6, 1e6), (-1e6, -1e6)] {
                        view.pan(&image, dx, dy);
                        view.render(&image, BACKGROUND, false);
                        view.render(&image, BACKGROUND, true);
                    }
                }
            }
        }
    }
}
