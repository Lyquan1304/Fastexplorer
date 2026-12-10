//! Camera / photo facts (EXIF) for the preview pane. Pure Rust (kamadak-exif); only small files are read.
use std::io::BufReader;
use std::path::Path;

const MAX_BYTES: u64 = 64 * 1024 * 1024;

pub fn handles(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "tif" | "tiff" | "heic" | "heif" | "png" | "webp")
}

/// (label, value) pairs worth showing; empty when there is no EXIF or the file is not suitable.
pub fn read(path: &Path) -> Vec<(String, String)> {
    let Ok(md) = std::fs::symlink_metadata(path) else { return Vec::new() };
    if !md.is_file() || md.len() > MAX_BYTES || crate::fsx::is_cloud(&md) {
        return Vec::new();
    }
    let Ok(f) = std::fs::File::open(crate::util::long(path)) else { return Vec::new() };
    let Ok(ex) = exif::Reader::new().read_from_container(&mut BufReader::new(f)) else { return Vec::new() };
    let mut out = Vec::new();
    let mut add = |label: &str, tag: exif::Tag| {
        if let Some(f) = ex.get_field(tag, exif::In::PRIMARY) {
            let v = f.display_value().with_unit(&ex).to_string();
            let v = v.trim().trim_matches('"').trim().to_string();
            if !v.is_empty() && v.len() < 200 {
                out.push((label.to_string(), v));
            }
        }
    };
    add("Camera", exif::Tag::Model);
    add("Make", exif::Tag::Make);
    add("Lens", exif::Tag::LensModel);
    add("Taken", exif::Tag::DateTimeOriginal);
    add("Exposure", exif::Tag::ExposureTime);
    add("Aperture", exif::Tag::FNumber);
    add("ISO", exif::Tag::PhotographicSensitivity);
    add("Focal length", exif::Tag::FocalLength);
    add("Software", exif::Tag::Software);
    if let Some(g) = gps(&ex) {
        out.push(("GPS".to_string(), g));
    }
    out
}

fn gps(ex: &exif::Exif) -> Option<String> {
    let coord = |tag: exif::Tag, rtag: exif::Tag, neg: &str| -> Option<f64> {
        let f = ex.get_field(tag, exif::In::PRIMARY)?;
        let exif::Value::Rational(r) = &f.value else { return None };
        if r.len() < 3 || r.iter().take(3).any(|x| x.denom == 0) {
            return None;
        }
        let v = r[0].to_f64() + r[1].to_f64() / 60.0 + r[2].to_f64() / 3600.0;
        let rf = ex.get_field(rtag, exif::In::PRIMARY)?.display_value().to_string();
        Some(if rf.contains(neg) { -v } else { v })
    };
    let lat = coord(exif::Tag::GPSLatitude, exif::Tag::GPSLatitudeRef, "S")?;
    let lon = coord(exif::Tag::GPSLongitude, exif::Tag::GPSLongitudeRef, "W")?;
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then(|| format!("{lat:.5}, {lon:.5}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Smallest JPEG with an EXIF APP1 holding Make = "ACME" and Model = "Cam 1".
    fn tiny_jpeg() -> Vec<u8> {
        let mut t: Vec<u8> = Vec::new();
        t.extend_from_slice(b"II*\0");
        t.extend_from_slice(&8u32.to_le_bytes());
        t.extend_from_slice(&2u16.to_le_bytes());
        let data_off = 8 + 2 + 2 * 12 + 4;
        // Make (0x010F) ASCII, count 5, offset
        t.extend_from_slice(&0x010Fu16.to_le_bytes());
        t.extend_from_slice(&2u16.to_le_bytes());
        t.extend_from_slice(&5u32.to_le_bytes());
        t.extend_from_slice(&(data_off as u32).to_le_bytes());
        // Model (0x0110) ASCII, count 6, offset
        t.extend_from_slice(&0x0110u16.to_le_bytes());
        t.extend_from_slice(&2u16.to_le_bytes());
        t.extend_from_slice(&6u32.to_le_bytes());
        t.extend_from_slice(&((data_off + 5) as u32).to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        t.extend_from_slice(b"ACME\0");
        t.extend_from_slice(b"Cam 1\0");
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&t);
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
        j.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        j.extend_from_slice(&app1);
        j.extend_from_slice(&[0xFF, 0xD9]);
        j
    }

    #[test]
    fn reads_make_and_model() {
        let p = std::env::temp_dir().join(format!("fe_exif_{}.jpg", std::process::id()));
        std::fs::write(&p, tiny_jpeg()).unwrap();
        let r = read(&p);
        assert!(r.iter().any(|(k, v)| k == "Camera" && v == "Cam 1"), "{r:?}");
        assert!(r.iter().any(|(k, v)| k == "Make" && v == "ACME"), "{r:?}");
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn garbage_and_missing_are_empty() {
        let p = std::env::temp_dir().join(format!("fe_exif_bad_{}.jpg", std::process::id()));
        std::fs::write(&p, b"\xFF\xD8\xFF\xE1\x00\x05abc not exif at all").unwrap();
        assert!(read(&p).is_empty());
        assert!(read(&p.with_extension("none")).is_empty());
        std::fs::remove_file(&p).unwrap();
    }
}
