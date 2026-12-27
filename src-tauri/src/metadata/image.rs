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

    let data = img_parts::Bytes::from(std::fs::read(path)?);
    let mut fields = Vec::new();

    // Keep a single shared buffer and parse each container just once.
    let mut parsed_jpeg = None;
    let mut parts: Vec<img_parts::Bytes> = Vec::new();
    let exif_bytes = match ext.as_str() {
        "jpg" | "jpeg" => {
            let jpeg = img_parts::jpeg::Jpeg::from_bytes(data.clone())?;
            parts.extend(jpeg.segments().iter()
                .filter(|s| is_jumbf_segment(s.marker(), s.contents()))
                .map(|s| s.contents().clone()));
            let exif = jpeg.exif();
            parsed_jpeg = Some(jpeg);
            exif
        }
        "png" => {
            let png = img_parts::png::Png::from_bytes(data.clone())?;
            parts.extend(png.chunks_by_type(PNG_C2PA_CHUNK).map(|c| c.contents().clone()));
            png.exif()
        }
        "webp" => {
            let webp = img_parts::webp::WebP::from_bytes(data.clone())?;
            parts.extend(webp.chunks_by_id(WEBP_C2PA_CHUNK)
                .filter_map(|c| c.content().data().cloned()));
            webp.exif()
        }
        _ => None,
    }.map(|bytes| bytes.to_vec());
    let is_heif = matches!(ext.as_str(), "heic" | "heif");

    if is_heif {
        // kamadak-exif can locate EXIF inside the HEIF container. Removal is
        // not supported for HEIF, so these fields are read-only.
        let mut cur = std::io::Cursor::new(&data);
        if let Ok(exif) = exif::Reader::new().read_from_container(&mut cur) {
            for f in exif.fields() {
                let key = format!("{}", f.tag);
                let value = enrich_exif_value(&key, &format!("{}", f.display_value()));
                fields.push(MetadataField {
                    key,
                    value,
                    category: format!("EXIF/{}", f.ifd_num),
                    removable: false,
                });
            }
        }
    }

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

    // C2PA / Content Credentials manifest (JUMBF), if present
    if let Some(field) = c2pa_field(&parts) {
        fields.push(field);
    }
    // Provenance chain, validated by the c2pa crate (read-only rows)
    fields.extend(super::provenance::read_provenance(&ext, &data));

    // XMP packet + provenance-relevant XMP properties
    if let Some(xmp) = find_xmp(&data) {
        fields.push(MetadataField {
            key: XMP_KEY.to_string(),
            value: format!("{} bytes", xmp.len()),
            category: "XMP".to_string(),
            removable: matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp"),
        });
        fields.extend(xmp_fields(&xmp));
    }
    // SynthID: metadata-based inference only (pixels are not analysed)
    if let Some(hint) = super::provenance::synthid_hint(&fields) {
        fields.push(hint);
    }

    // Add segment info for JPEG
    if let Some(jpeg) = parsed_jpeg {
        for segment in jpeg.segments() {
            let marker = segment.marker();
            let name = jpeg_marker_name(marker);
            if !is_image_structure_marker(marker)
                && !is_jumbf_segment(marker, segment.contents())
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
            "Parse Warning" | "Extension Mismatch" | "File Size" | C2PA_KEY
        ) || k.starts_with("Segment 0x")
          || k == XMP_KEY
          || k.starts_with("XMP:")
          || k.starts_with('[')
          || k.starts_with("C2PA ")
          || k.starts_with("tEXt:")
          || k == "tEXt" || k == "iTXt" || k == "zTXt"
    };

    let wants_exif = keys.iter().any(|k| !is_segment_key(k));
    let wants_iptc = keys.iter().any(|k| k == "APP13 (IPTC)");
    let wants_comment = keys.iter().any(|k| k == "COM (Comment)");
    let wants_c2pa = keys.iter().any(|k| k == C2PA_KEY);
    let wants_xmp = keys.iter().any(|k| k == XMP_KEY);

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
            if wants_c2pa {
                jpeg.segments_mut()
                    .retain(|s| !is_jumbf_segment(s.marker(), s.contents()));
            }
            if wants_xmp {
                jpeg.segments_mut()
                    .retain(|s| !(s.marker() == 0xE1 && s.contents().starts_with(JPEG_XMP_PREFIX)));
            }
            std::fs::write(out_path, jpeg.encoder().bytes())?;
        }
        "png" => {
            let mut png = img_parts::png::Png::from_bytes(data.into())?;
            if wants_exif {
                png.set_exif(None);
            }
            if wants_c2pa {
                png.remove_chunks_by_type(PNG_C2PA_CHUNK);
            }
            if wants_xmp {
                png.chunks_mut().retain(|c| {
                    !(&c.kind() == b"iTXt" && c.contents().starts_with(b"XML:com.adobe.xmp\0"))
                });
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
            if wants_c2pa {
                webp.remove_chunks_by_id(WEBP_C2PA_CHUNK);
            }
            if wants_xmp {
                webp.remove_chunks_by_id(*b"XMP ");
            }
            std::fs::write(out_path, webp.encoder().bytes())?;
        }
        _ => bail!("Unsupported image format: {}", ext),
    }

    Ok(())
}

const C2PA_KEY: &str = "C2PA Manifest";
const XMP_KEY: &str = "XMP Packet";
const JPEG_XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// Locate an uncompressed XMP packet anywhere in the file (works for JPEG
/// APP1, PNG iTXt, WebP "XMP " and HEIF mime items alike).
fn find_xmp(data: &[u8]) -> Option<String> {
    let start = find(data, b"<x:xmpmeta")?;
    let end_tag = b"</x:xmpmeta>";
    let end = find(&data[start..], end_tag)? + start + end_tag.len();
    Some(String::from_utf8_lossy(&data[start..end]).into_owned())
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    memchr::memmem::find(hay, needle)
}

/// Provenance-relevant XMP properties, as read-only rows in category "XMP".
fn xmp_fields(xmp: &str) -> Vec<MetadataField> {
    const PROPS: &[(&str, &str)] = &[
        ("xmp:CreatorTool", "CreatorTool"),
        ("xmp:CreateDate", "CreateDate"),
        ("xmp:ModifyDate", "ModifyDate"),
        ("Iptc4xmpExt:DigitalSourceType", "DigitalSourceType"),
        ("dcterms:provenance", "dcterms:provenance"),
        ("xmpMM:DocumentID", "DocumentID"),
        ("xmpMM:OriginalDocumentID", "OriginalDocumentID"),
        ("photoshop:Credit", "Credit"),
        ("dc:creator", "Creator"),
    ];
    let mut out = Vec::new();
    for (tag, label) in PROPS {
        if let Some(v) = xmp_value(xmp, tag) {
            out.push(xmp_row(label, v));
        }
    }
    // xmpMM:History — list the stEvt:action / softwareAgent pairs
    let actions = xmp_all(xmp, "stEvt:action");
    if !actions.is_empty() {
        let agents = xmp_all(xmp, "stEvt:softwareAgent");
        let steps: Vec<String> = actions
            .iter()
            .enumerate()
            .map(|(i, a)| match agents.get(i) {
                Some(sw) => format!("{a} ({sw})"),
                None => a.clone(),
            })
            .collect();
        out.push(xmp_row("History", format!("{} step(s): {}", steps.len(), steps.join(" → "))));
    }
    out
}

fn xmp_row(label: &str, value: String) -> MetadataField {
    MetadataField {
        key: format!("XMP:{label}"),
        value,
        category: "XMP".to_string(),
        removable: false,
    }
}

/// First value of `tag`, in attribute form (tag="v") or element form
/// (<tag>v</tag>, or nested rdf:li for Seq/Bag/Alt).
fn xmp_value(xmp: &str, tag: &str) -> Option<String> {
    xmp_all(xmp, tag).into_iter().next()
}

fn xmp_all(xmp: &str, tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let attr = format!("{tag}=\"");
    let mut rest = xmp;
    while let Some(i) = rest.find(&attr) {
        let after = &rest[i + attr.len()..];
        if let Some(j) = after.find('"') {
            out.push(unescape(&after[..j]));
        }
        rest = after;
    }
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut rest = xmp;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        if let Some(j) = after.find(&close) {
            let inner = strip_tags(&after[..j]);
            if !inner.is_empty() {
                out.push(unescape(&inner));
            }
        }
        rest = after;
    }
    out
}

/// Text content of an XML fragment: segments between tags, trimmed, joined by ", ".
fn strip_tags(s: &str) -> String {
    s.split('<')
        .map(|part| part.split_once('>').map_or(part, |(_, text)| text).trim())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<")
        .replace("&gt;", ">").replace("&amp;", "&")
}
/// PNG ancillary chunk that carries a C2PA JUMBF store.
const PNG_C2PA_CHUNK: [u8; 4] = *b"caBX";
/// WebP RIFF chunk that carries a C2PA JUMBF store.
const WEBP_C2PA_CHUNK: [u8; 4] = *b"C2PA";

/// Markers that encode the image itself (not metadata): SOI/EOI, scan,
/// quantisation/Huffman/arithmetic tables, restart interval, and every
/// Start-of-Frame variant (SOF0 baseline, SOF2 progressive, ...).
fn is_image_structure_marker(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xCF | 0xD8 | 0xD9 | 0xDA | 0xDB | 0xDD)
}

/// JPEG APP11 segments whose payload starts with the JUMBF "JP" common
/// identifier. C2PA splits its manifest store across one or more of these.
fn is_jumbf_segment(marker: u8, contents: &[u8]) -> bool {
    marker == 0xEB && contents.starts_with(b"JP")
}

/// Build a single "C2PA Manifest" field summarising the Content Credentials
/// store (total size, segment count, and a best-effort issuer hint).
fn c2pa_field(parts: &[img_parts::Bytes]) -> Option<MetadataField> {
    if parts.is_empty() {
        return None;
    }

    let total: usize = parts.iter().map(|p| p.len()).sum();
    let joined: Vec<u8> = parts.iter().flat_map(|part| part.iter().copied()).collect();
    let issuer = c2pa_issuer_hint(&joined);
    let mut value = format!("Content Credentials · {} bytes in {} block(s)", total, parts.len());
    if let Some(name) = issuer {
        value.push_str(&format!(" · mentions {}", name));
    }

    Some(MetadataField {
        key: C2PA_KEY.to_string(),
        value,
        category: "C2PA".to_string(),
        removable: true,
    })
}

/// Best-effort: look for well-known signer names in the raw manifest bytes.
/// This is a hint only; it does not validate signatures.
fn c2pa_issuer_hint(bytes: &[u8]) -> Option<String> {
    const NAMES: &[&str] = &[
        "OpenAI", "Google", "Adobe", "Microsoft", "Meta", "Samsung", "Leica", "Nikon", "Sony",
        "Canon", "Truepic", "Midjourney",
    ];
    let found: Vec<&str> = NAMES
        .iter()
        .copied()
        .filter(|n| find(bytes, n.as_bytes()).is_some())
        .collect();
    if found.is_empty() {
        None
    } else {
        Some(found.join(", "))
    }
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
        0xEB => "APP11".to_string(),
        0xED => "APP13 (IPTC)".to_string(),
        0xEE => "APP14 (Adobe)".to_string(),
        0xFE => "COM (Comment)".to_string(),
        _ => format!("Segment 0x{:02X}", marker),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("aryber-c2pa-test");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    fn jpeg_with_app11() -> Vec<u8> {
        let payload = b"JP\x00\x01\x00\x00\x00\x01jumbc2pa OpenAI test";
        let mut v = vec![0xFF, 0xD8];
        v.extend([0xFF, 0xEB]);
        v.extend(((payload.len() + 2) as u16).to_be_bytes());
        v.extend(payload);
        // SOS with a minimal 1-component header, then entropy data and EOI
        v.extend([0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
        v.extend([0x12, 0x34, 0xFF, 0xD9]);
        v
    }

    fn png_with_cabx() -> Vec<u8> {
        use img_parts::png::PngChunk;
        let chunk = |k: &[u8; 4], d: &[u8]| PngChunk::new(*k, d.to_vec().into()).encoder().bytes();
        let mut v = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        // 1x1 8-bit grayscale
        v.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]));
        v.extend(chunk(&PNG_C2PA_CHUNK, b"jumbc2pa Google"));
        v.extend(chunk(b"IDAT", &[0x78, 0x9C, 0x63, 0x60, 0, 0, 0, 2, 0, 1]));
        v.extend(chunk(b"IEND", &[]));
        v
    }

    fn roundtrip(name: &str, bytes: Vec<u8>, hint: &str) {
        let src = tmp(name);
        std::fs::write(&src, bytes).unwrap();
        let fields = read_image_metadata(&src).unwrap();
        let f = fields.iter().find(|f| f.key == C2PA_KEY).expect("C2PA detected");
        assert!(f.value.contains(hint), "{}", f.value);

        let out = tmp(&format!("clean_{name}"));
        remove_image_fields(&src, &[C2PA_KEY.to_string()], &out).unwrap();
        let after = read_image_metadata(&out).unwrap();
        assert!(after.iter().all(|f| f.key != C2PA_KEY));
    }

    #[test]
    fn jpeg_c2pa_detect_and_remove() {
        roundtrip("a.jpg", jpeg_with_app11(), "OpenAI");
    }

    #[test]
    fn png_c2pa_detect_and_remove() {
        roundtrip("a.png", png_with_cabx(), "Google");
    }

    #[test]
    fn real_c2pa_chain_is_read_and_stripped() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/c2pa_multi.jpg");
        let fields = read_image_metadata(&src).unwrap();
        for f in fields.iter().filter(|f| f.category == "C2PA" || f.category == "XMP") {
            eprintln!("{:<5} {:<28} {}", f.category, f.key, f.value);
        }
        assert!(fields.iter().any(|f| f.key == "C2PA Summary"));
        assert!(fields.iter().any(|f| f.key == "[1] Generator"));

        // Embedded manifest removed, but XMP still points at the online copy
        let out = tmp("clean_multi.jpg");
        remove_image_fields(&src, &[C2PA_KEY.to_string()], &out).unwrap();
        let after = read_image_metadata(&out).unwrap();
        let c2pa: Vec<_> = after.iter().filter(|f| f.category == "C2PA").collect();
        assert_eq!(c2pa.len(), 1);
        assert_eq!(c2pa[0].key, "C2PA Remote manifest");

        // Removing both leaves no provenance at all
        let out2 = tmp("clean_multi2.jpg");
        remove_image_fields(&src, &[C2PA_KEY.to_string(), XMP_KEY.to_string()], &out2).unwrap();
        let after = read_image_metadata(&out2).unwrap();
        assert!(after.iter().all(|f| f.category != "C2PA" && f.category != "XMP"));
    }

    #[test]
    fn xmp_properties_are_extracted() {
        let xmp = r#"<x:xmpmeta><rdf:RDF><rdf:Description xmp:CreatorTool="Adobe Photoshop 26.1"
            Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia">
            <dc:creator><rdf:Seq><rdf:li>Alice</rdf:li><rdf:li>Bob</rdf:li></rdf:Seq></dc:creator>
            <xmpMM:History><rdf:Seq>
              <rdf:li stEvt:action="created" stEvt:softwareAgent="Firefly"/>
              <rdf:li stEvt:action="saved" stEvt:softwareAgent="Photoshop"/>
            </rdf:Seq></xmpMM:History></rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let f = xmp_fields(xmp);
        let get = |k: &str| f.iter().find(|x| x.key == k).map(|x| x.value.clone());
        assert_eq!(get("XMP:CreatorTool").as_deref(), Some("Adobe Photoshop 26.1"));
        assert!(get("XMP:DigitalSourceType").unwrap().ends_with("trainedAlgorithmicMedia"));
        assert_eq!(get("XMP:Creator").as_deref(), Some("Alice, Bob"));
        assert_eq!(
            get("XMP:History").as_deref(),
            Some("2 step(s): created (Firefly) → saved (Photoshop)")
        );
    }
}
