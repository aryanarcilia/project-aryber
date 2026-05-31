use anyhow::Result;
use lopdf::{Document, Object};
use std::path::Path;

use super::types::MetadataField;

pub fn read_pdf_metadata(path: &Path) -> Result<Vec<MetadataField>> {
    let doc = Document::load(path)?;
    let mut fields = Vec::new();

    if let Ok(info_ref) = doc.trailer.get(b"Info") {
        if let Ok(info_id) = info_ref.as_reference() {
            if let Ok(info_dict) = doc.get_object(info_id).and_then(|o| o.as_dict()) {
                for (key_bytes, val) in info_dict.iter() {
                    fields.push(MetadataField {
                        key: String::from_utf8_lossy(key_bytes).to_string(),
                        value: obj_to_string(val),
                        category: "PDF Info".to_string(),
                        removable: true,
                    });
                }
            }
        }
    }

    fields.push(MetadataField {
        key: "PDF Version".to_string(),
        value: doc.version.clone(),
        category: "File".to_string(),
        removable: false,
    });
    fields.push(MetadataField {
        key: "Page Count".to_string(),
        value: doc.get_pages().len().to_string(),
        category: "File".to_string(),
        removable: false,
    });

    Ok(fields)
}

pub fn remove_pdf_fields(path: &Path, keys: &[String], out_path: &Path) -> Result<()> {
    let mut doc = Document::load(path)?;

    let info_id = doc
        .trailer
        .get(b"Info")
        .and_then(|r| r.as_reference())
        .ok();

    if let Some(info_id) = info_id {
        if let Ok(dict) = doc.get_object_mut(info_id).and_then(Object::as_dict_mut) {
            for key in keys {
                dict.remove(key.as_bytes());
            }
        }
    }

    doc.save(out_path)?;
    Ok(())
}

fn obj_to_string(obj: &Object) -> String {
    match obj {
        Object::String(bytes, _) => String::from_utf8_lossy(bytes).to_string(),
        Object::Name(bytes) => String::from_utf8_lossy(bytes).to_string(),
        Object::Integer(n) => n.to_string(),
        Object::Real(f) => f.to_string(),
        Object::Boolean(b) => b.to_string(),
        _ => "<complex>".to_string(),
    }
}
