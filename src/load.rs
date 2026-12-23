//! Finding and decoding image files.
use image::{metadata::Orientation, DynamicImage, ImageDecoder, ImageReader, RgbImage};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn supported(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(),
        Some("jpg" | "jpeg" | "png" | "bmp" | "gif")
    )
}

/// Lists the supported images next to `input`, plus `input` itself whatever its extension is.
/// An unreadable path still yields one entry, so that the window can show why it failed.
pub fn collect_files(input: &Path) -> (Vec<PathBuf>, usize) {
    let Ok(absolute) = fs::canonicalize(input) else {
        return (vec![input.to_path_buf()], 0);
    };
    let mut files: Vec<PathBuf> = absolute
        .parent()
        .filter(|_| absolute.is_file())
        .and_then(|dir| fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p != &absolute && supported(p) && p.is_file())
        .collect();
    files.push(absolute.clone());
    files.sort();
    let index = files.iter().position(|p| p == &absolute).unwrap_or(0);
    (files, index)
}

/// Decodes by content rather than extension, and applies the EXIF orientation.
pub fn decode(path: &Path) -> Result<RgbImage, String> {
    // Opening a FIFO or device would block or never end.
    if !fs::metadata(path).map_err(|e| e.to_string())?.is_file() {
        return Err("Not a regular file".into());
    }
    let mut decoder = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|e| e.to_string())?;
    // A broken EXIF block is no reason to refuse the picture.
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    Ok(image.into_rgb8())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::jpeg::JpegEncoder, ExtendedColorType, ImageEncoder, Rgb};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rpv-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn jpeg(exif_orientation: Option<u8>) -> Vec<u8> {
        let image = RgbImage::from_pixel(40, 20, Rgb([200, 60, 60]));
        let mut bytes = Vec::new();
        let mut encoder = JpegEncoder::new(&mut bytes);
        if let Some(value) = exif_orientation {
            // Little-endian TIFF header with one IFD entry: Orientation, SHORT, count 1.
            encoder
                .set_exif_metadata(vec![
                    b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, value, 0, 0, 0,
                    0, 0, 0, 0,
                ])
                .unwrap();
        }
        encoder.write_image(&image, 40, 20, ExtendedColorType::Rgb8).unwrap();
        bytes
    }

    #[test]
    fn exif_orientation_is_applied() {
        let dir = temp_dir("exif");
        fs::write(dir.join("plain.jpg"), jpeg(None)).unwrap();
        fs::write(dir.join("phone.jpg"), jpeg(Some(6))).unwrap();
        assert_eq!(decode(&dir.join("plain.jpg")).unwrap().dimensions(), (40, 20));
        assert_eq!(decode(&dir.join("phone.jpg")).unwrap().dimensions(), (20, 40));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn content_decides_the_format() {
        let dir = temp_dir("format");
        fs::write(dir.join("photo.png"), jpeg(None)).unwrap();
        assert!(decode(&dir.join("photo.png")).is_ok());
        fs::write(dir.join("broken.png"), b"broken").unwrap();
        assert!(decode(&dir.join("broken.png")).is_err());
        assert!(decode(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn lists_images_and_always_keeps_the_input() {
        let dir = temp_dir("list");
        for name in ["c.JPG", "a.png", "notes.txt", "b.dat"] {
            fs::write(dir.join(name), b"").unwrap();
        }
        let names = |files: &[PathBuf]| -> Vec<String> {
            files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
        };
        let (files, index) = collect_files(&dir.join("c.JPG"));
        assert_eq!((names(&files), index), (vec!["a.png".into(), "c.JPG".into()], 1));
        let (files, index) = collect_files(&dir.join("b.dat"));
        assert_eq!(names(&files)[index], "b.dat");
        let missing = dir.join("missing.png");
        assert_eq!(collect_files(&missing), (vec![missing.clone()], 0));
        fs::remove_dir_all(dir).unwrap();
    }
}
