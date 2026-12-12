//! Image fingerprints and audio/video properties.

use std::path::Path;

pub const IMAGE_EXTS: &[&str] = &[
    "bmp", "gif", "jpg", "jpeg", "jpe", "jfif", "ico", "png", "tif", "tiff", "webp", "cur", "dib",
];
pub const RAW_EXTS: &[&str] = &[
    "raw", "cr2", "cr3", "nef", "dng", "arw", "crw", "kdc", "mos", "srw", "orf", "raf", "rw2", "x3f",
    "3fr", "mrw", "dcr", "erf", "mef", "pef", "sr2", "iiq", "psd",
];
pub const AUDIO_EXTS: &[&str] = &["mp3", "ogg", "wav", "wma", "flac", "m4a", "m4p", "aac", "opus", "aiff"];
pub const VIDEO_EXTS: &[&str] = &[
    "mov", "avi", "mp4", "mpg", "mpeg", "wmv", "flv", "3gp", "asf", "3g2", "webm", "mkv", "vob", "m4v",
    "mts", "m2ts", "rm", "rmvb",
];

/// Visual fingerprint of an image: difference hashes of the picture and its rotations/flips.
#[derive(Clone, Debug)]
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    /// [normal, rot90, rot180, rot270, flipH, flipV]
    pub hashes: [u64; 6],
    /// Hash of every pixel, for "Exact match".
    pub pixel_hash: u64,
    /// 16-bin brightness histogram per colour channel.
    pub histogram: [f32; 48],
}

fn dhash(img: &image::GrayImage) -> u64 {
    let small = image::imageops::resize(img, 9, 8, image::imageops::FilterType::Triangle);
    let mut h = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            let a = small.get_pixel(x, y)[0];
            let b = small.get_pixel(x + 1, y)[0];
            h = (h << 1) | (a > b) as u64;
        }
    }
    h
}

#[derive(Clone, Copy)]
pub struct ImageFeatures {
    pub d_hash: bool,
    pub rotated: bool,
    pub flipped: bool,
    pub pixel_hash: bool,
    pub histogram: bool,
}

fn decode_raw_preview(path: &Path) -> Option<image::DynamicImage> {
    use std::io::Read;
    const MAX_SCAN_BYTES: usize = 4 * 1024 * 1024;
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    file.by_ref().take(MAX_SCAN_BYTES as u64).read_to_end(&mut buf).ok()?;
    let mut best: Option<image::DynamicImage> = None;
    let mut best_pixels: u64 = 0;
    let mut i = 0;
    while i + 4 < buf.len() {
        if buf[i] == 0xFF && buf[i + 1] == 0xD8 && buf[i + 2] == 0xFF {
            // Find the matching EOI (FF D9) after this SOI.
            let mut end = None;
            let mut j = i + 3;
            while j + 1 < buf.len() {
                if buf[j] == 0xFF && buf[j + 1] == 0xD9 {
                    end = Some(j + 2);
                    break;
                }
                j += 1;
            }
            if let Some(e) = end {
                if e - i >= 256 {
                    if let Ok(img) = image::load_from_memory_with_format(&buf[i..e], image::ImageFormat::Jpeg) {
                        let px = (img.width() as u64) * (img.height() as u64);
                        if px > best_pixels {
                            best_pixels = px;
                            best = Some(img);
                        }
                    }
                }
                i = e;
                continue;
            }
        }
        i += 1;
    }
    best
}

pub fn image_info(path: &Path, features: ImageFeatures) -> Option<ImageInfo> {
    let decoded = image::ImageReader::open(path)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.decode().ok());
    let img = match decoded {
        Some(img) => img,
        None => {
            let ext = path.extension().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase());
            if ext.as_deref().is_some_and(|e| RAW_EXTS.contains(&e)) {
                decode_raw_preview(path)?
            } else {
                return None;
            }
        }
    };
    let (w, h) = (img.width(), img.height());
    let mut hist = [0f32; 48];
    let mut hashes = [0; 6];
    if features.d_hash || features.histogram {
        let thumb = img.thumbnail(256, 256);
        if features.d_hash {
            let gray = thumb.to_luma8();
            hashes[0] = dhash(&gray);
            if features.rotated {
                hashes[1] = dhash(&image::imageops::rotate90(&gray));
                hashes[2] = dhash(&image::imageops::rotate180(&gray));
                hashes[3] = dhash(&image::imageops::rotate270(&gray));
            }
            if features.flipped {
                hashes[4] = dhash(&image::imageops::flip_horizontal(&gray));
                hashes[5] = dhash(&image::imageops::flip_vertical(&gray));
            }
        }
        if features.histogram {
            let rgb = thumb.to_rgb8();
            for p in rgb.pixels() {
                for c in 0..3 {
                    hist[c * 16 + (p[c] as usize >> 4)] += 1.0;
                }
            }
            let total = (rgb.width() * rgb.height()).max(1) as f32;
            for v in &mut hist {
                *v /= total;
            }
        }
    }
    let pixel_hash = if features.pixel_hash {
        xxhash_rust::xxh64::xxh64(img.to_rgba8().as_raw(), 0)
    } else {
        0
    };
    Some(ImageInfo { width: w, height: h, hashes, pixel_hash, histogram: hist })
}

pub fn hamming(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Histogram similarity 0..100.
pub fn histogram_similarity(a: &[f32; 48], b: &[f32; 48]) -> u32 {
    let inter: f32 = a.iter().zip(b.iter()).map(|(x, y)| x.min(*y)).sum();
    ((inter / 3.0) * 100.0).round() as u32
}

/// Tags and properties of an audio or video file.
#[derive(Clone, Debug, Default)]
pub struct MediaInfo {
    pub duration: f64,
    pub bitrate: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
}

fn ffprobe_available() -> bool {
    static AVAIL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAIL.get_or_init(|| {
        let mut cmd = std::process::Command::new("ffprobe");
        cmd.arg("-version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        cmd.status().map(|s| s.success()).unwrap_or(false)
    })
}

fn ffprobe_media_info(path: &Path) -> Option<MediaInfo> {
    if !ffprobe_available() {
        return None;
    }
    let mut cmd = std::process::Command::new("ffprobe");
    cmd.args([
        "-v",
        "quiet",
        "-print_format",
        "json",
        "-show_entries",
        "format=duration,bit_rate:format_tags=title,artist,album",
    ])
    .arg(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let fmt = v.get("format")?;
    let duration = fmt
        .get("duration")
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    let bitrate = fmt
        .get("bit_rate")
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<u64>().ok())
        .map(|bps| (bps / 1000) as u32)
        .unwrap_or(0);
    let tags = fmt.get("tags");
    let tag_str = |key: &str| -> String {
        tags.and_then(|t| t.get(key).or_else(|| t.get(key.to_uppercase())))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    Some(MediaInfo {
        duration,
        bitrate,
        title: tag_str("title"),
        artist: tag_str("artist"),
        album: tag_str("album"),
    })
}

fn ffmpeg_available() -> bool {
    static AVAIL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAIL.get_or_init(|| {
        let mut cmd = std::process::Command::new("ffmpeg");
        cmd.arg("-version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        cmd.status().map(|s| s.success()).unwrap_or(false)
    })
}

/// Extract a representative video keyframe via `ffmpeg` (when installed) and compute its 64-bit dHash.
pub fn video_frame_dhash(path: &Path, duration: f64) -> Option<u64> {
    if !ffmpeg_available() {
        return None;
    }
    let seek = if duration > 5.0 { (duration * 0.2).min(30.0) } else { 0.5 };
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-v", "quiet", "-ss", &format!("{:.1}", seek), "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png", "-"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() || out.stdout.is_empty() {
        return None;
    }
    let img = image::load_from_memory_with_format(&out.stdout, image::ImageFormat::Png).ok()?;
    Some(dhash(&img.thumbnail(256, 256).to_luma8()))
}

pub fn media_info(path: &Path) -> Option<MediaInfo> {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;
    if let Ok(tagged) = lofty::read_from_path(path) {
        let props = tagged.properties();
        let mut info = MediaInfo {
            duration: props.duration().as_secs_f64(),
            bitrate: props.audio_bitrate().or_else(|| props.overall_bitrate()).unwrap_or(0),
            ..Default::default()
        };
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            info.title = tag.title().map(|s| s.to_string()).unwrap_or_default();
            info.artist = tag.artist().map(|s| s.to_string()).unwrap_or_default();
            info.album = tag.album().map(|s| s.to_string()).unwrap_or_default();
        }
        if info.duration > 0.0 || !info.title.is_empty() {
            return Some(info);
        }
    }
    ffprobe_media_info(path)
}

/// Camera wall-clock time from EXIF, used to compare photos on the same time basis.
pub fn photo_taken(path: &Path) -> Option<i64> {
    let mut reader = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
    let field = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)?;
    let exif::Value::Ascii(values) = &field.value else { return None };
    let value = std::str::from_utf8(values.first()?).ok()?;
    let date = chrono::NaiveDateTime::parse_from_str(value.trim(), "%Y:%m:%d %H:%M:%S").ok()?;
    Some(date.and_utc().timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_file_extracts_embedded_jpeg_preview() {
        let dir = tempfile::tempdir().unwrap();
        let raw_path = dir.path().join("sample.cr2");
        let mut img = image::RgbImage::new(32, 24);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgb([(x * 8) as u8, (y * 10) as u8, 128]);
        }
        let mut jpeg_bytes = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut jpeg_bytes);
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut cursor, image::ImageFormat::Jpeg)
            .unwrap();
        // Simulate a camera RAW container with header bytes before the embedded JPEG preview.
        let mut raw_bytes = vec![0x49, 0x49, 0x2A, 0x00, 0x10, 0x00, 0x00, 0x00, 0x43, 0x52];
        raw_bytes.extend_from_slice(&[0u8; 64]);
        raw_bytes.extend_from_slice(&jpeg_bytes);
        raw_bytes.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        std::fs::write(&raw_path, &raw_bytes).unwrap();

        let feat = ImageFeatures { d_hash: true, rotated: false, flipped: false, pixel_hash: false, histogram: false };
        let info = image_info(&raw_path, feat).expect("RAW preview should decode");
        assert_eq!((info.width, info.height), (32, 24));
    }
}
