use anyhow::{bail, Result};
use img_parts::ImageEXIF;
use std::path::Path;

use super::types::MetadataField;

pub fn read_image_metadata(path: &Path) -> Result<Vec<MetadataField>> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let data = std::fs::read(path)?;
    let mut fields = Vec::new();

    // Read raw EXIF bytes from image segments
    let exif_bytes = match ext.as_str() {
        "jpg" | "jpeg" => {
            let jpeg = img_parts::jpeg::Jpeg::from_bytes(data.clone().into())?;
            jpeg.exif().map(|b| b.to_vec())
        }
        "png" => {
            let png = img_parts::png::Png::from_bytes(data.clone().into())?;
            png.exif().map(|b| b.to_vec())
        }
        "webp" => {
            let webp = img_parts::webp::WebP::from_bytes(data.clone().into())?;
            webp.exif().map(|b| b.to_vec())
        }
        _ => None,
    };

    if let Some(exif_raw) = exif_bytes {
        let exif_reader = exif::Reader::new();
        match exif_reader.read_raw(exif_raw) {
            Ok(exif) => {
                for field in exif.fields() {
                    let key = format!("{}", field.tag);
                    let raw_value = format!("{}", field.display_value());
                    let value = enrich_exif_value(&key, &raw_value);
                    let category = format!("EXIF/{}", field.ifd_num);
                    fields.push(MetadataField {
                        key,
                        value,
                        category,
                        removable: true,
                    });
                }
            }
            Err(_) => {}
        }
    }

    // Add segment info for JPEG
    if matches!(ext.as_str(), "jpg" | "jpeg") {
        let jpeg = img_parts::jpeg::Jpeg::from_bytes(data.into())?;
        for segment in jpeg.segments() {
            let marker = segment.marker();
            let name = jpeg_marker_name(marker);
            if marker != img_parts::jpeg::markers::SOI
                && marker != img_parts::jpeg::markers::EOI
                && marker != img_parts::jpeg::markers::SOS
                && marker != img_parts::jpeg::markers::DQT
                && marker != img_parts::jpeg::markers::SOF0
                && marker != img_parts::jpeg::markers::DHT
            {
                let already = fields.iter().any(|f| f.key == name);
                if !already {
                    fields.push(MetadataField {
                        key: name.clone(),
                        value: format!("{} bytes", segment.contents().len()),
                        category: "Segment".to_string(),
                        removable: marker == 0xE1 || marker == 0xED || marker == 0xFE,
                    });
                }
            }
        }
    }

    Ok(fields)
}

pub fn remove_image_fields(path: &Path, keys: &[String], out_path: &Path) -> Result<()> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let data = std::fs::read(path)?;

    // Keys that are NOT individual EXIF tag names — they are segment-level or other markers.
    // Any key that doesn't match these is an EXIF field name from kamadak-exif
    // (e.g. "ComponentsConfiguration", "ExifVersion", "Make", "GPSLatitude") and
    // requires stripping the entire EXIF APP1 segment (img-parts cannot edit individual tags).
    let is_segment_key = |k: &str| {
        matches!(k,
            "APP0 (JFIF)" | "APP1 (EXIF/XMP)" | "APP2 (ICC Profile)" |
            "APP13 (IPTC)" | "APP14 (Adobe)" | "COM (Comment)" |
            "Parse Warning" | "Extension Mismatch" | "File Size"
        ) || k.starts_with("Segment 0x")
          || k.starts_with("tEXt:")
          || k == "tEXt" || k == "iTXt" || k == "zTXt"
    };

    let wants_exif = keys.iter().any(|k| !is_segment_key(k));
    let wants_iptc = keys.iter().any(|k| k == "APP13 (IPTC)");
    let wants_comment = keys.iter().any(|k| k == "COM (Comment)");

    match ext.as_str() {
        "jpg" | "jpeg" => {
            let mut jpeg = img_parts::jpeg::Jpeg::from_bytes(data.into())?;
            if wants_exif {
                jpeg.set_exif(None);
            }
            if wants_iptc {
                jpeg.segments_mut().retain(|s| s.marker() != 0xED);
            }
            if wants_comment {
                jpeg.segments_mut().retain(|s| s.marker() != 0xFE);
            }
            std::fs::write(out_path, jpeg.encoder().bytes())?;
        }
        "png" => {
            let mut png = img_parts::png::Png::from_bytes(data.into())?;
            if wants_exif {
                png.set_exif(None);
            }
            // Remove tEXt/iTXt/zTXt chunks if user selected them
            if keys.iter().any(|k| k.starts_with("tEXt:") || k == "tEXt" || k == "iTXt" || k == "zTXt") {
                let remove_keys: Vec<String> = keys
                    .iter()
                    .filter_map(|k| {
                        if let Some(stripped) = k.strip_prefix("tEXt:") {
                            Some(stripped.to_string())
                        } else {
                            None
                        }
                    })
                    .collect();
                png.chunks_mut().retain(|c| {
                    let kind = &c.kind();
                    let kind_str = std::str::from_utf8(kind).unwrap_or("");
                    if kind_str == "tEXt" || kind_str == "iTXt" || kind_str == "zTXt" {
                        // If specific keys selected, only remove those
                        if !remove_keys.is_empty() {
                            let data = c.contents();
                            let kv: Vec<&[u8]> = data.splitn(2, |&b| b == 0).collect();
                            if let Some(k) = kv.first() {
                                let k_str = std::str::from_utf8(k).unwrap_or("");
                                return !remove_keys.contains(&k_str.to_string());
                            }
                        }
                        return false;
                    }
                    true
                });
            }
            std::fs::write(out_path, png.encoder().bytes())?;
        }
        "webp" => {
            let mut webp = img_parts::webp::WebP::from_bytes(data.into())?;
            if wants_exif {
                webp.set_exif(None);
            }
            std::fs::write(out_path, webp.encoder().bytes())?;
        }
        _ => bail!("Unsupported image format: {}", ext),
    }

    Ok(())
}

/// Make certain EXIF values more human-readable without losing accuracy.
/// The raw kamadak-exif display strings are technically correct but can be
/// confusing — e.g. "uncalibrated" for ColorSpace means "not sRGB" (typically
/// a wide-gamut profile like Display P3 or Adobe RGB stored as an ICC profile).
fn enrich_exif_value(key: &str, raw: &str) -> String {
    match (key, raw) {
        // ColorSpace 65535 = "Uncalibrated" in EXIF spec, but in practice means
        // the image uses a wide-gamut ICC profile (P3, AdobeRGB, etc.) that is
        // stored in the APP2 ICC segment, not in the EXIF ColorSpace tag.
        ("ColorSpace", "uncalibrated") => {
            "Uncalibrated / Wide-gamut (e.g. Display P3, Adobe RGB — see ICC profile)".to_string()
        }
        ("ColorSpace", "sRGB") => "sRGB".to_string(),

        // Flash: raw value is a compact bitfield string; leave as-is but note common cases
        // Orientation: raw is numeric; leave as-is (kamadak already localizes it)

        // Metering mode human labels
        ("MeteringMode", "unknown") => "Unknown".to_string(),
        ("MeteringMode", "average") => "Average".to_string(),
        ("MeteringMode", "center-weighted average") => "Center-weighted".to_string(),
        ("MeteringMode", "spot") => "Spot".to_string(),
        ("MeteringMode", "multi-spot") => "Multi-spot".to_string(),
        ("MeteringMode", "pattern") => "Pattern / Evaluative".to_string(),
        ("MeteringMode", "partial") => "Partial".to_string(),

        // Exposure program
        ("ExposureProgram", "not defined") => "Not defined".to_string(),
        ("ExposureProgram", "manual") => "Manual".to_string(),
        ("ExposureProgram", "normal program") => "Program Auto".to_string(),
        ("ExposureProgram", "aperture priority") => "Aperture Priority (Av)".to_string(),
        ("ExposureProgram", "shutter priority") => "Shutter Priority (Tv)".to_string(),
        ("ExposureProgram", "creative program") => "Creative (Depth of field)".to_string(),
        ("ExposureProgram", "action program") => "Action (Fast shutter)".to_string(),
        ("ExposureProgram", "portrait mode") => "Portrait".to_string(),
        ("ExposureProgram", "landscape mode") => "Landscape".to_string(),

        // Default: return raw unchanged
        _ => raw.to_string(),
    }
}

fn jpeg_marker_name(marker: u8) -> String {
    match marker {
        0xE0 => "APP0 (JFIF)".to_string(),
        0xE1 => "APP1 (EXIF/XMP)".to_string(),
        0xE2 => "APP2 (ICC Profile)".to_string(),
        0xED => "APP13 (IPTC)".to_string(),
        0xEE => "APP14 (Adobe)".to_string(),
        0xFE => "COM (Comment)".to_string(),
        _ => format!("Segment 0x{:02X}", marker),
    }
}
