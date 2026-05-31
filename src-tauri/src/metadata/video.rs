use anyhow::{bail, Result};
use mp4::Metadata;
use std::io::BufReader;
use std::path::Path;

use super::types::MetadataField;
extern crate matroska;

pub fn read_video_metadata(path: &Path) -> Result<Vec<MetadataField>> {
    let file = std::fs::File::open(path)?;
    let file_size = file.metadata()?.len();
    let reader = BufReader::new(file);
    let mp4 = match mp4::Mp4Reader::read_header(reader, file_size) {
        Ok(mp4) => mp4,
        Err(e) => {
            // Non-standard or partially malformed MP4 — return what we know
            return Ok(vec![
                MetadataField {
                    key: "Parse Warning".to_string(),
                    value: format!("Could not fully parse MP4 structure: {}", e),
                    category: "File".to_string(),
                    removable: false,
                },
                MetadataField {
                    key: "File Size".to_string(),
                    value: format_size(file_size),
                    category: "File".to_string(),
                    removable: false,
                },
            ]);
        }
    };

    let mut fields = Vec::new();
    fields.push(MetadataField {
        key: "File Size".to_string(),
        value: format_size(file_size),
        category: "File".to_string(),
        removable: false,
    });
    let mhd = &mp4.moov.mvhd;

    fields.push(MetadataField {
        key: "Duration".to_string(),
        value: format_duration(mhd.duration, mhd.timescale),
        category: "Video".to_string(),
        removable: false,
    });
    fields.push(MetadataField {
        key: "Creation Time".to_string(),
        value: mp4_time_to_string(mhd.creation_time),
        category: "Video".to_string(),
        removable: true,
    });
    fields.push(MetadataField {
        key: "Modification Time".to_string(),
        value: mp4_time_to_string(mhd.modification_time),
        category: "Video".to_string(),
        removable: true,
    });

    // iTunes-style tags via mp4.metadata()
    let meta = mp4.metadata();
    if let Some(title) = meta.title() {
        fields.push(MetadataField {
            key: "Title".to_string(),
            value: title.to_string(),
            category: "Tags".to_string(),
            removable: true,
        });
    }
    if let Some(year) = meta.year() {
        fields.push(MetadataField {
            key: "Year".to_string(),
            value: year.to_string(),
            category: "Tags".to_string(),
            removable: true,
        });
    }
    if let Some(summary) = meta.summary() {
        fields.push(MetadataField {
            key: "Summary".to_string(),
            value: summary.to_string(),
            category: "Tags".to_string(),
            removable: true,
        });
    }

    // Track info
    for (id, track) in mp4.tracks() {
        let type_str = track.track_type().map(|t| format!("{:?}", t)).unwrap_or_default();
        let media_str = track.media_type().map(|m| format!("{:?}", m)).unwrap_or_default();
        fields.push(MetadataField {
            key: format!("Track {}", id),
            value: format!("{} / {}", type_str, media_str),
            category: "Track".to_string(),
            removable: false,
        });
        if track.width() > 0 {
            fields.push(MetadataField {
                key: format!("Track {} Resolution", id),
                value: format!("{}x{} @ {:.2}fps", track.width(), track.height(), track.frame_rate()),
                category: "Track".to_string(),
                removable: false,
            });
        }
    }

    Ok(fields)
}

fn mp4_time_to_string(secs: u64) -> String {
    if secs == 0 {
        return "Not set".to_string();
    }
    // MP4 epoch is 1904-01-01; Unix epoch offset = 2082844800s
    let unix = secs.saturating_sub(2_082_844_800);
    let s = unix % 60;
    let m = (unix / 60) % 60;
    let h = (unix / 3600) % 24;
    let days = unix / 86400;
    let y = 1970u64 + days / 365;
    let mo = (days % 365) / 30 + 1;
    let d = (days % 30) + 1;
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02} UTC", y, mo, d, h, m, s)
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

fn format_duration(duration: u64, timescale: u32) -> String {
    if timescale == 0 {
        return "Unknown".to_string();
    }
    let secs = duration / timescale as u64;
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
}

pub fn remove_video_fields(path: &Path, keys: &[String], out_path: &Path) -> Result<()> {
    let data = std::fs::read(path)?;
    let mut result = data;
    if keys.iter().any(|k| k == "Creation Time" || k == "Modification Time") {
        zero_mp4_timestamps(&mut result);
    }
    if keys.iter().any(|k| matches!(k.as_str(), "Title" | "Year" | "Summary")) {
        remove_mp4_ilst(&mut result);
    }
    std::fs::write(out_path, result)?;
    Ok(())
}

fn zero_mp4_timestamps(data: &mut Vec<u8>) {
    let tag = b"mvhd";
    for i in 0..data.len().saturating_sub(8) {
        if &data[i + 4..i + 8] == tag {
            let version = data[i + 8];
            let offset = i + 12; // box_size(4) + fourcc(4) + version(1) + flags(3)
            if version == 1 && offset + 16 <= data.len() {
                data[offset..offset + 16].fill(0);
            } else if version == 0 && offset + 8 <= data.len() {
                data[offset..offset + 8].fill(0);
            }
            break;
        }
    }
}

fn remove_mp4_ilst(data: &mut Vec<u8>) {
    let tag = b"ilst";
    for i in 0..data.len().saturating_sub(8) {
        if &data[i + 4..i + 8] == tag {
            let size = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
            if i + size <= data.len() {
                data[i + 4..i + 8].copy_from_slice(b"free");
                data[i + 8..i + size].fill(0);
            }
            break;
        }
    }
}

// ── WebM / MKV ────────────────────────────────────────────────────────────

pub fn read_webm_metadata(path: &Path) -> Result<Vec<MetadataField>> {
    let mkv = matroska::open(path)?;
    let info = &mkv.info;
    let mut fields = Vec::new();

    if let Some(dur) = info.duration {
        let secs = dur.as_secs();
        fields.push(MetadataField {
            key: "Duration".to_string(),
            value: format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60),
            category: "Video".to_string(),
            removable: false,
        });
    }
    if let Some(title) = &info.title {
        fields.push(MetadataField {
            key: "Title".to_string(),
            value: title.clone(),
            category: "Tags".to_string(),
            removable: true,
        });
    }
    if let Some(date) = &info.date_utc {
        fields.push(MetadataField {
            key: "Date (UTC)".to_string(),
            value: format!("{:?}", date),
            category: "Tags".to_string(),
            removable: true,
        });
    }
    fields.push(MetadataField {
        key: "Muxing App".to_string(),
        value: info.muxing_app.clone(),
        category: "Encoder".to_string(),
        removable: true,
    });
    fields.push(MetadataField {
        key: "Writing App".to_string(),
        value: info.writing_app.clone(),
        category: "Encoder".to_string(),
        removable: true,
    });

    for track in &mkv.tracks {
        let kind = if track.is_video() {
            "Video track"
        } else if track.is_audio() {
            "Audio track"
        } else {
            "Subtitle track"
        };
        let lang = track
            .language
            .as_ref()
            .map(|l| format!(" [{}]", l))
            .unwrap_or_default();
        fields.push(MetadataField {
            key: format!("Track {}{}", track.uid, lang),
            value: format!("{} — codec: {}", kind, track.codec_id),
            category: "Track".to_string(),
            removable: false,
        });
    }

    Ok(fields)
}

/// WebM metadata is embedded in the EBML structure — full rewrite is required
/// to strip fields reliably. For now we surface the fields as read-only and
/// copy the file unchanged so the user at least gets visibility.
pub fn remove_webm_fields(_path: &Path, _keys: &[String], _out_path: &Path) -> Result<()> {
    bail!(
        "WebM/MKV metadata removal is not yet supported. \
         Consider using mkvpropedit (mkvtoolnix) for in-place tag editing."
    );
}
