/// Per-format file size limits.
///
/// Why per-format matters:
/// - Images / PDFs / Office: entire file is read into memory → low cap needed
/// - MP4/MOV: only box headers are read → safe for very large files
/// - WebM/MKV: matroska crate streams selectively → moderate cap
///
/// To raise a limit, change the constant here. When a server config system is
/// added, replace the constants with values fetched from the server or a local
/// settings file.
pub struct FormatLimits {
    /// Maximum file size in bytes. Use u64::MAX for "no limit".
    pub max_bytes: u64,
    /// Human-readable label used in error messages.
    pub label: &'static str,
}

/// JPEG / PNG / WebP / HEIC
/// Entire file is decoded into memory by img-parts + kamadak-exif.
pub const IMAGE: FormatLimits = FormatLimits {
    max_bytes: 2 * 1024 * 1024 * 1024, // 2 GB
    label: "image",
};

/// PDF
/// lopdf loads the entire cross-reference table and object stream.
pub const PDF: FormatLimits = FormatLimits {
    max_bytes: 2 * 1024 * 1024 * 1024, // 2 GB
    label: "PDF",
};

/// MP4 / MOV / M4V
/// The mp4 crate reads only box headers — media data (video/audio frames) is
/// never loaded. A 100 GB video file uses only a few KB of RAM here.
pub const MP4: FormatLimits = FormatLimits {
    max_bytes: u64::MAX, // no practical limit
    label: "MP4/MOV video",
};

/// WebM / MKV
/// The matroska crate streams the EBML structure but may buffer large chunks.
pub const WEBM: FormatLimits = FormatLimits {
    max_bytes: 50 * 1024 * 1024 * 1024, // 50 GB
    label: "WebM/MKV video",
};

/// DOCX / XLSX / PPTX (ZIP-based Office formats)
/// ZIP entries are decompressed per-entry with a 10 MB per-entry guard
/// (see office.rs), but the outer ZIP central directory is read fully.
pub const OFFICE: FormatLimits = FormatLimits {
    max_bytes: 2 * 1024 * 1024 * 1024, // 2 GB
    label: "Office document",
};
