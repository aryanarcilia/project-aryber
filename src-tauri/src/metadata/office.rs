use anyhow::{bail, Result};
use std::io::{Read, Write};
use std::path::Path;

use super::types::MetadataField;

const CORE_PROPS_PATH: &str = "docProps/core.xml";
const APP_PROPS_PATH: &str = "docProps/app.xml";

/// Max decompressed size for any single ZIP entry (protects against ZIP bombs).
const MAX_ENTRY_BYTES: u64 = 10 * 1024 * 1024; // 10 MB per entry

/// Validate a ZIP entry name: reject path traversal attempts.
fn safe_entry_name(name: &str) -> Result<()> {
    // Reject absolute paths and any `..` component
    if name.starts_with('/') || name.starts_with('\\') {
        bail!("Malicious ZIP entry: absolute path '{}'", name);
    }
    for component in name.split(['/', '\\']) {
        if component == ".." {
            bail!("Malicious ZIP entry: path traversal in '{}'", name);
        }
    }
    Ok(())
}

/// Read a ZIP entry with a decompressed-size cap to prevent ZIP bomb exhaustion.
fn read_entry_limited(entry: &mut zip::read::ZipFile) -> Result<Vec<u8>> {
    if entry.size() > MAX_ENTRY_BYTES {
        bail!(
            "ZIP entry '{}' is too large ({} bytes decompressed). \
             Possible ZIP bomb.",
            entry.name(),
            entry.size()
        );
    }
    let mut buf = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_ENTRY_BYTES {
        bail!("ZIP entry expanded beyond the {} MB safety limit.", MAX_ENTRY_BYTES / 1_048_576);
    }
    Ok(buf)
}

pub fn read_office_metadata(path: &Path) -> Result<Vec<MetadataField>> {
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut fields = Vec::new();

    if let Ok(mut f) = archive.by_name(CORE_PROPS_PATH) {
        let bytes = read_entry_limited(&mut f)?;
        let xml = String::from_utf8_lossy(&bytes).to_string();
        fields.extend(parse_core_props(&xml));
    }

    if let Ok(mut f) = archive.by_name(APP_PROPS_PATH) {
        let bytes = read_entry_limited(&mut f)?;
        let xml = String::from_utf8_lossy(&bytes).to_string();
        fields.extend(parse_app_props(&xml));
    }

    Ok(fields)
}

fn parse_core_props(xml: &str) -> Vec<MetadataField> {
    let mut fields = Vec::new();
    // Tags we care about in core.xml
    let tags = [
        ("dc:creator", "Creator", true),
        ("cp:lastModifiedBy", "Last Modified By", true),
        ("cp:revision", "Revision", true),
        ("dcterms:created", "Created", true),
        ("dcterms:modified", "Modified", true),
        ("dc:title", "Title", true),
        ("dc:subject", "Subject", true),
        ("dc:description", "Description", true),
        ("cp:keywords", "Keywords", true),
        ("cp:category", "Category", true),
        ("cp:contentStatus", "Content Status", true),
    ];
    for (tag, label, removable) in &tags {
        if let Some(value) = extract_xml_tag(xml, tag) {
            fields.push(MetadataField {
                key: label.to_string(),
                value,
                category: "Core Properties".to_string(),
                removable: *removable,
            });
        }
    }
    fields
}

fn parse_app_props(xml: &str) -> Vec<MetadataField> {
    let mut fields = Vec::new();
    let tags = [
        ("Application", "Application", true),
        ("Company", "Company", true),
        ("Manager", "Manager", true),
        ("AppVersion", "App Version", false),
        ("Pages", "Pages", false),
        ("Words", "Words", false),
        ("Characters", "Characters", false),
        ("DocSecurity", "Doc Security", false),
    ];
    for (tag, label, removable) in &tags {
        if let Some(value) = extract_xml_tag(xml, tag) {
            fields.push(MetadataField {
                key: label.to_string(),
                value,
                category: "App Properties".to_string(),
                removable: *removable,
            });
        }
    }
    fields
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)?;
    let value = xml[start..start + end].trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

pub fn remove_office_fields(path: &Path, keys: &[String], out_path: &Path) -> Result<()> {
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    let out_file = std::fs::File::create(out_path)?;
    let mut out_zip = zip::ZipWriter::new(out_file);

    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();

        // ZIP Slip guard — reject entries with path traversal before touching them.
        safe_entry_name(&name)?;

        if name == CORE_PROPS_PATH {
            let bytes = read_entry_limited(&mut entry)?;
            let xml = String::from_utf8_lossy(&bytes).to_string();
            let patched = patch_core_props(&xml, keys);
            out_zip.start_file(&name, options)?;
            out_zip.write_all(patched.as_bytes())?;
        } else if name == APP_PROPS_PATH {
            let bytes = read_entry_limited(&mut entry)?;
            let xml = String::from_utf8_lossy(&bytes).to_string();
            let patched = patch_app_props(&xml, keys);
            out_zip.start_file(&name, options)?;
            out_zip.write_all(patched.as_bytes())?;
        } else {
            let content = read_entry_limited(&mut entry)?;
            if entry.is_dir() {
                out_zip.add_directory(&name, options)?;
            } else {
                out_zip.start_file(&name, options)?;
                out_zip.write_all(&content)?;
            }
        }
    }

    out_zip.finish()?;
    Ok(())
}

fn patch_core_props(xml: &str, keys: &[String]) -> String {
    let tag_map = [
        ("Creator", "dc:creator"),
        ("Last Modified By", "cp:lastModifiedBy"),
        ("Revision", "cp:revision"),
        ("Created", "dcterms:created"),
        ("Modified", "dcterms:modified"),
        ("Title", "dc:title"),
        ("Subject", "dc:subject"),
        ("Description", "dc:description"),
        ("Keywords", "cp:keywords"),
        ("Category", "cp:category"),
        ("Content Status", "cp:contentStatus"),
    ];
    let mut result = xml.to_string();
    for key in keys {
        if let Some((_, tag)) = tag_map.iter().find(|(k, _)| *k == key.as_str()) {
            result = clear_xml_tag(&result, tag);
        }
    }
    result
}

fn patch_app_props(xml: &str, keys: &[String]) -> String {
    let tag_map = [
        ("Application", "Application"),
        ("Company", "Company"),
        ("Manager", "Manager"),
    ];
    let mut result = xml.to_string();
    for key in keys {
        if let Some((_, tag)) = tag_map.iter().find(|(k, _)| *k == key.as_str()) {
            result = clear_xml_tag(&result, tag);
        }
    }
    result
}

// Clears the content between open/close tags (leaves empty tag in place)
fn clear_xml_tag(xml: &str, tag: &str) -> String {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    if let Some(start) = xml.find(&open) {
        let content_start = start + open.len();
        if let Some(end_rel) = xml[content_start..].find(&close) {
            let end = content_start + end_rel;
            return format!("{}{}{}{}", &xml[..start], &open, "", &xml[end..]);
        }
    }
    // Also handle self-closing or attribute variants — just leave as-is if not found
    xml.to_string()
}
