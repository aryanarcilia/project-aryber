pub mod image;
pub mod office;
pub mod pdf;
pub mod provenance;
pub mod types;
pub mod video;

use anyhow::{bail, Result};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use types::{MetadataResult, RemoveRequest};
use crate::limits;

/// Detected file format based on magic bytes, not file extension.
#[derive(Debug, PartialEq)]
enum Format {
    Jpeg,
    Png,
    WebP,
    Heic,
    Pdf,
    Mp4,
    Webm,
    Office,
    Unknown(String),
}

impl Format {
    /// Returns the per-format size limit from limits.rs.
    fn size_limit(&self) -> &'static limits::FormatLimits {
        match self {
            Format::Jpeg | Format::Png | Format::WebP | Format::Heic => &limits::IMAGE,
            Format::Pdf => &limits::PDF,
            Format::Mp4 => &limits::MP4,
            Format::Webm => &limits::WEBM,
            Format::Office => &limits::OFFICE,
            Format::Unknown(_) => &limits::IMAGE, // conservative default
        }
    }
}

/// Reject symlinks and non-regular files before doing any I/O.
/// Size is checked separately after format detection (per-format limits).
fn preflight_fs(path: &Path) -> Result<u64> {
    let meta = path
        .symlink_metadata()
        .map_err(|e| anyhow::anyhow!("Cannot stat file: {}", e))?;

    if meta.file_type().is_symlink() {
        bail!(
            "Symlinks are not supported for security reasons. \
             Resolve the symlink first: {}",
            path.display()
        );
    }
    if !meta.is_file() {
        bail!("Path is not a regular file: {}", path.display());
    }

    Ok(meta.len())
}

/// Check file size against a format-specific limit.
fn check_size(file_bytes: u64, limit: &limits::FormatLimits) -> Result<()> {
    if limit.max_bytes == u64::MAX {
        return Ok(()); // no limit for this format
    }
    if file_bytes > limit.max_bytes {
        bail!(
            "File is too large ({:.1} MB) for a {}. Maximum is {:.0} MB.",
            file_bytes as f64 / 1_048_576.0,
            limit.label,
            limit.max_bytes as f64 / 1_048_576.0,
        );
    }
    Ok(())
}

/// Read the first 12 bytes and identify the real format.
fn detect_format(path: &Path) -> Result<Format> {
    let mut buf = [0u8; 12];
    let n = File::open(path)?.read(&mut buf)?;
    let b = &buf[..n];

    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok(Format::Jpeg);
    }
    if b.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Ok(Format::Png);
    }
    if b.starts_with(b"RIFF") && b.len() >= 12 && &b[8..12] == b"WEBP" {
        return Ok(Format::WebP);
    }
    if b.starts_with(b"%PDF") {
        return Ok(Format::Pdf);
    }
    if b.starts_with(&[0x50, 0x4B, 0x03, 0x04]) {
        return Ok(Format::Office);
    }
    if b.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return Ok(Format::Webm);
    }
    if b.len() >= 8 && &b[4..8] == b"ftyp" {
        if b.len() >= 12
            && (&b[8..12] == b"heic" || &b[8..12] == b"heis" || &b[8..12] == b"mif1")
        {
            return Ok(Format::Heic);
        }
        return Ok(Format::Mp4);
    }
    if b.len() >= 8
        && (&b[4..8] == b"moov"
            || &b[4..8] == b"mdat"
            || &b[4..8] == b"wide"
            || &b[4..8] == b"free")
    {
        return Ok(Format::Mp4);
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    Ok(Format::Unknown(ext))
}

pub fn read_metadata(path: &str) -> Result<MetadataResult> {
    let p = Path::new(path);

    let file_bytes = preflight_fs(p)?;
    let format = detect_format(p)?;
    check_size(file_bytes, format.size_limit())?;

    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();

    let mismatch_warning: Option<String> = match &format {
        Format::Jpeg if !matches!(ext.as_str(), "jpg" | "jpeg") => {
            Some(format!("File is a JPEG but has .{} extension", ext))
        }
        Format::Png if ext != "png" => Some(format!("File is a PNG but has .{} extension", ext)),
        Format::WebP if ext != "webp" => Some(format!("File is a WebP but has .{} extension", ext)),
        Format::Pdf if ext != "pdf" => Some(format!("File is a PDF but has .{} extension", ext)),
        Format::Mp4 if !matches!(ext.as_str(), "mp4" | "mov" | "m4v") => {
            Some(format!("File is an MP4/MOV but has .{} extension", ext))
        }
        Format::Webm if !matches!(ext.as_str(), "webm" | "mkv") => {
            Some(format!("File is a WebM/MKV but has .{} extension", ext))
        }
        Format::Office
            if !matches!(ext.as_str(), "docx"|"docm"|"xlsx"|"xlsm"|"pptx"|"pptm") =>
        {
            Some(format!("File is a ZIP/Office doc but has .{} extension", ext))
        }
        _ => None,
    };

    let (file_type, mut fields) = match format {
        Format::Jpeg | Format::Png | Format::WebP => {
            ("Image".to_string(), image::read_image_metadata(p)?)
        }
        Format::Heic => (
            "Image (HEIC)".to_string(),
            image::read_image_metadata(p).unwrap_or_default(),
        ),
        Format::Pdf  => ("PDF".to_string(),          pdf::read_pdf_metadata(p)?),
        Format::Mp4  => ("Video".to_string(),         video::read_video_metadata(p)?),
        Format::Webm => ("Video (WebM)".to_string(),  video::read_webm_metadata(p)?),
        Format::Office => ("Office".to_string(),      office::read_office_metadata(p)?),
        Format::Unknown(ref unknown_ext) => bail!(
            "Cannot detect file format from content (extension: .{}).\n\
             Supported: JPEG, PNG, WebP, HEIC, PDF, MP4/MOV, WebM/MKV, DOCX/XLSX/PPTX",
            unknown_ext
        ),
    };

    if let Some(warn) = mismatch_warning {
        use types::MetadataField;
        fields.insert(0, MetadataField {
            key: "Extension Mismatch".to_string(),
            value: warn,
            category: "Warning".to_string(),
            removable: false,
        });
    }

    Ok(MetadataResult {
        file_path: path.to_string(),
        file_type,
        fields,
    })
}

pub fn remove_fields(req: &RemoveRequest) -> Result<String> {
    let p = Path::new(&req.file_path);

    let file_bytes = preflight_fs(p)?;
    let format = detect_format(p)?;
    check_size(file_bytes, format.size_limit())?;

    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();

    let out_path = if req.overwrite {
        p.to_path_buf()
    } else {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
        let parent = p.parent().unwrap_or(Path::new("."));
        parent.join(format!("{}_cleaned.{}", stem, ext))
    };

    if req.overwrite {
        guard_output_path(&out_path)?;
    }

    match format {
        Format::Jpeg | Format::Png | Format::WebP | Format::Heic => {
            image::remove_image_fields(p, &req.keys, &out_path)?;
        }
        Format::Pdf    => { pdf::remove_pdf_fields(p, &req.keys, &out_path)?; }
        Format::Mp4    => { video::remove_video_fields(p, &req.keys, &out_path)?; }
        Format::Webm   => { video::remove_webm_fields(p, &req.keys, &out_path)?; }
        Format::Office => { office::remove_office_fields(p, &req.keys, &out_path)?; }
        Format::Unknown(ref unk) => bail!("Unsupported format: .{}", unk),
    }

    Ok(out_path.to_string_lossy().to_string())
}

fn guard_output_path(path: &Path) -> Result<()> {
    let s = path.to_string_lossy().to_lowercase();
    let forbidden = ["/etc/", "/bin/", "/sbin/", "/usr/bin/", "/usr/sbin/",
                     "/lib/", "/usr/lib/", "/system/", "/windows/", "/winnt/"];
    for prefix in &forbidden {
        if s.starts_with(prefix) {
            bail!("Refusing to write to system path: {}", path.display());
        }
    }
    Ok(())
}
