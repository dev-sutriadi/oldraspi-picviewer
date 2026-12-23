//! Error text drawn in the window with DejaVu Sans. The font is read only when it is needed.
use crate::view::BACKGROUND;
use ab_glyph::{point, Font, FontVec, PxScale, ScaleFont};

const SIZE: f32 = 15.0;
const MARGIN: f32 = 16.0;
const TEXT: u32 = 0x00e6e6e6;
const FONTS: [&str; 3] = [
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
];

pub fn load_font() -> Option<FontVec> {
    let font = FONTS
        .iter()
        .filter_map(|path| std::fs::read(path).ok())
        .find_map(|data| FontVec::try_from_vec(data).ok());
    if font.is_none() {
        eprintln!("rpv: DejaVu Sans not found (Alpine: apk add font-dejavu)");
    }
    font
}

/// Breaks text at spaces, and inside words that are wider than a line, such as file names.
fn wrap(text: &str, limit: f32, advance: impl Fn(char) -> f32) -> Vec<String> {
    let width = |s: &str| s.chars().map(&advance).sum::<f32>();
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && width(&line) + advance(' ') + width(word) > limit {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            for c in word.chars() {
                if !line.is_empty() && width(&line) + advance(c) > limit {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(c);
            }
        }
        lines.push(line);
    }
    lines
}

fn blend(under: u32, over: u32, alpha: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |out, shift| {
        let (u, o) = ((under >> shift & 255) as f32, (over >> shift & 255) as f32);
        out | ((u + (o - u) * alpha.min(1.0)).round() as u32) << shift
    })
}

pub fn render(font: Option<&FontVec>, text: &str, width: usize, height: usize) -> Vec<u32> {
    let mut output = vec![BACKGROUND; width * height];
    let Some(font) = font else { return output };
    let scale = PxScale::from(SIZE);
    let scaled = font.as_scaled(scale);
    let advance = |c: char| scaled.h_advance(font.glyph_id(c));
    let lines = wrap(text, (width as f32 - 2.0 * MARGIN).max(1.0), advance);
    let line_height = (scaled.height() + 4.0).ceil();
    let top = ((height as f32 - line_height * lines.len() as f32) / 2.0).max(0.0);
    for (number, line) in lines.iter().enumerate() {
        let line_width: f32 = line.chars().map(advance).sum();
        let mut x = ((width as f32 - line_width) / 2.0).max(0.0).round();
        let baseline = (top + number as f32 * line_height + scaled.ascent()).round();
        for c in line.chars() {
            let glyph = font.glyph_id(c).with_scale_and_position(scale, point(x, baseline));
            x += advance(c);
            let Some(outline) = font.outline_glyph(glyph) else { continue };
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, alpha| {
                let (px, py) = (bounds.min.x as i32 + gx as i32, bounds.min.y as i32 + gy as i32);
                if px >= 0 && py >= 0 && (px as usize) < width && (py as usize) < height {
                    let pixel = &mut output[py as usize * width + px as usize];
                    *pixel = blend(*pixel, TEXT, alpha);
                }
            });
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_at_spaces_and_inside_long_words() {
        let wrap = |text, limit| wrap(text, limit, |_| 1.0);
        assert_eq!(wrap("cannot open file", 11.0), ["cannot open", "file"]);
        assert_eq!(wrap("a\nabcdefgh", 3.0), ["a", "abc", "def", "gh"]);
        assert_eq!(wrap("ab", 0.0), ["a", "b"]);
    }

    #[test]
    fn missing_font_leaves_a_plain_background() {
        assert!(render(None, "text", 20, 10).iter().all(|&p| p == BACKGROUND));
    }

    #[test]
    fn blends_channels_separately() {
        assert_eq!(blend(0x000000, 0xff8040, 1.0), 0xff8040);
        assert_eq!(blend(0x102030, 0xff8040, 0.0), 0x102030);
    }
}
