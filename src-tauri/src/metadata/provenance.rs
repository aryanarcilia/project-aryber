//! C2PA / Content Credentials provenance reader.
//!
//! Uses the official `c2pa` crate (offline: no HTTP, no remote manifests) to
//! validate the embedded manifest store and walk the ingredient chain from the
//! active (newest) manifest back to the original. Everything here is read-only.

use c2pa::assertions::Actions;
use c2pa::{Context, Manifest, Reader, Relationship, ValidationState};
use std::collections::HashSet;
use std::io::Cursor;

use super::types::MetadataField;

pub const CATEGORY: &str = "C2PA";

/// One layer of the provenance chain (one signed manifest).
struct Layer {
    generator: String,
    signed_by: Option<String>,
    signed_at: Option<String>,
    actions: Vec<String>,
    source_types: Vec<String>,
    ingredients: Vec<String>,
}

/// Read provenance fields for an image. Returns an empty list when the file
/// carries no C2PA manifest store.
pub fn read_provenance(ext: &str, data: &[u8]) -> Vec<MetadataField> {
    let reader = match Reader::from_context(Context::new()).with_stream(ext, Cursor::new(data)) {
        Ok(r) => r,
        Err(c2pa::Error::JumbfNotFound) | Err(c2pa::Error::UnsupportedType) => return Vec::new(),
        Err(c2pa::Error::RemoteManifestUrl(url)) | Err(c2pa::Error::RemoteManifestFetch(url)) => {
            return vec![field(
                "C2PA Remote manifest",
                format!("Manifest stored online at {url} (not fetched: app is offline). Referenced from XMP dcterms:provenance"),
            )];
        }
        Err(e) => {
            return vec![field("C2PA Error", format!("Manifest present but unreadable: {e}"))];
        }
    };

    let layers = walk_chain(&reader);
    if layers.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    out.push(field("C2PA Summary", summary(&reader, &layers)));

    if let Some(statuses) = reader.validation_status() {
        let codes: Vec<&str> = statuses.iter().map(|s| s.code()).collect();
        if !codes.is_empty() {
            out.push(field("C2PA Validation issues", codes.join(", ")));
        }
    }

    // Newest layer first, numbered so that [1] is the original.
    let total = layers.len();
    for (i, layer) in layers.iter().enumerate() {
        let n = total - i;
        out.push(field(&format!("[{n}] Generator"), layer.generator.clone()));
        if let Some(by) = &layer.signed_by {
            out.push(field(&format!("[{n}] Signed by"), by.clone()));
        }
        if let Some(at) = &layer.signed_at {
            out.push(field(&format!("[{n}] Signed at"), at.clone()));
        }
        if !layer.actions.is_empty() {
            out.push(field(&format!("[{n}] Actions"), layer.actions.join(", ")));
        }
        if !layer.source_types.is_empty() {
            let labels: Vec<String> = layer.source_types.iter().map(|s| describe_source(s)).collect();
            out.push(field(&format!("[{n}] Source type"), labels.join("; ")));
        }
        if !layer.ingredients.is_empty() {
            out.push(field(&format!("[{n}] Ingredients"), layer.ingredients.join(", ")));
        }
    }
    out
}

/// Follow parentOf ingredients from the active manifest backwards.
fn walk_chain(reader: &Reader) -> Vec<Layer> {
    let mut layers = Vec::new();
    let mut seen = HashSet::new();
    let mut label = reader.active_label().map(str::to_string);

    while let Some(l) = label.take() {
        if !seen.insert(l.clone()) {
            break; // cycle guard
        }
        let Some(m) = reader.get_manifest(&l) else { break };
        layers.push(layer_of(m));

        label = m
            .ingredients()
            .iter()
            .find(|i| matches!(i.relationship(), Relationship::ParentOf))
            .or_else(|| m.ingredients().iter().find(|i| i.active_manifest().is_some()))
            .and_then(|i| i.active_manifest())
            .map(str::to_string);
    }
    layers
}

fn layer_of(m: &Manifest) -> Layer {
    let generator = m
        .claim_generator_info
        .as_ref()
        .and_then(|v| v.first())
        .map(|g| match &g.version {
            Some(ver) => format!("{} {}", g.name, ver),
            None => g.name.clone(),
        })
        .or_else(|| m.claim_generator().map(str::to_string))
        .unwrap_or_else(|| "Unknown".to_string());

    let (signed_by, signed_at) = match m.signature_info() {
        Some(s) => (
            s.common_name.clone().or_else(|| s.issuer.clone()),
            s.time.clone(),
        ),
        None => (None, None),
    };

    let mut actions = Vec::new();
    let mut source_types = Vec::new();
    for label in [Actions::LABEL, Actions::LABEL_VERSIONED] {
        if let Ok(a) = m.find_assertion::<Actions>(label) {
            for act in a.actions() {
                let name = act.action().trim_start_matches("c2pa.").to_string();
                if !actions.contains(&name) {
                    actions.push(name);
                }
                if let Some(st) = act.source_type() {
                    let s = source_type_id(st);
                    if !source_types.contains(&s) {
                        source_types.push(s);
                    }
                }
            }
        }
    }

    let ingredients = m
        .ingredients()
        .iter()
        .map(|i| {
            let title = i.title().unwrap_or("untitled");
            let rel = match i.relationship() {
                Relationship::ParentOf => "parent",
                Relationship::ComponentOf => "component",
                Relationship::InputTo => "input",
            };
            format!("{title} ({rel})")
        })
        .collect();

    Layer { generator, signed_by, signed_at, actions, source_types, ingredients }
}

fn summary(reader: &Reader, layers: &[Layer]) -> String {
    let sources: Vec<&String> = layers.iter().flat_map(|l| l.source_types.iter()).collect();
    let verdict = if sources.iter().any(|s| is_ai_source(s)) {
        "⚠ AI-generated content declared"
    } else if sources.iter().any(|s| is_synthetic_source(s)) {
        "Synthetic (non-AI) content declared"
    } else {
        "No AI source declared"
    };
    let untrusted_only = reader
        .validation_status()
        .map(|st| st.iter().all(|s| s.code().ends_with(".untrusted") || s.code().starts_with("cawg.")))
        .unwrap_or(true);
    let sig = match reader.validation_state() {
        ValidationState::Trusted => "signer trusted",
        ValidationState::Valid => "signature valid",
        ValidationState::Invalid if untrusted_only => "signature intact, signer not on a trust list",
        ValidationState::Invalid => "validation FAILED (see Validation issues)",
    };
    format!("{verdict} · {} layer(s) · {sig}", layers.len())
}

/// IPTC digital source type as its short id, e.g. "trainedAlgorithmicMedia".
fn source_type_id(st: &c2pa::DigitalSourceType) -> String {
    serde_json::to_value(st)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .map(|uri| uri.rsplit('/').next().unwrap_or(&uri).to_string())
        .unwrap_or_else(|| format!("{st:?}"))
}

/// Generative-AI source types (IPTC "trainedAlgorithmic*").
fn is_ai_source(id: &str) -> bool {
    id.to_ascii_lowercase().contains("trainedalgorithmic")
}

/// Synthetic but not trained-model output (procedural, composites, enhancement).
fn is_synthetic_source(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id.contains("algorithmic") || id.contains("synthetic")
}

fn describe_source(id: &str) -> String {
    let label = match id {
        "digitalCapture" => "Camera capture",
        "computationalCapture" => "Computational capture (phone processing)",
        "trainedAlgorithmicMedia" => "AI generated",
        "compositeWithTrainedAlgorithmicMedia" => "Composite with AI-generated parts",
        "algorithmicallyEnhanced" => "Algorithmically enhanced",
        "algorithmicMedia" => "Algorithmic (non-AI) generated",
        "compositeSynthetic" => "Composite incl. synthetic elements",
        "composite" => "Composite",
        "digitalCreation" => "Digital creation (manual)",
        "screenCapture" => "Screen capture",
        _ => return id.to_string(),
    };
    format!("{label} ({id})")
}

fn field(key: &str, value: String) -> MetadataField {
    MetadataField {
        key: key.to_string(),
        value,
        category: CATEGORY.to_string(),
        removable: false,
    }
}

/// Vendors known to embed SynthID in generated images, and the markers that
/// identify them in C2PA / XMP values.
const SYNTHID_VENDORS: &[(&str, &[&str])] = &[
    ("Google", &["Google", "Gemini", "Imagen"]),
    ("OpenAI", &["OpenAI", "ChatGPT", "DALL", "Sora"]),
];

/// Inference only: SynthID is an invisible pixel watermark that cannot be read
/// offline. When metadata says a SynthID-using vendor produced AI content,
/// flag the image as likely watermarked. Returns `None` when metadata gives
/// no signal (which says nothing about whether a watermark is present).
pub fn synthid_hint(fields: &[MetadataField]) -> Option<MetadataField> {
    let meta: Vec<&str> = fields
        .iter()
        .filter(|f| f.category == CATEGORY || f.category == "XMP")
        .map(|f| f.value.as_str())
        .collect();
    let has = |needle: &str| meta.iter().any(|v| v.contains(needle));

    let ai = has("trainedAlgorithmic") || has("Google AI") || has("AI generated");
    if !ai {
        return None;
    }
    let vendors: Vec<&str> = SYNTHID_VENDORS
        .iter()
        .filter(|(_, marks)| marks.iter().any(|m| has(m)))
        .map(|(name, _)| *name)
        .collect();

    let value = if vendors.is_empty() {
        "Unknown · AI content declared, but by a vendor not known to use SynthID. \
         Not verifiable offline"
            .to_string()
    } else {
        format!(
            "Likely present · metadata says {} AI produced this image. \
             Inferred from metadata, not read from pixels; use Check SynthID to verify",
            vendors.join(" / ")
        )
    };
    Some(MetadataField {
        key: "SynthID".to_string(),
        value,
        category: "AI Watermark".to_string(),
        removable: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(cat: &str, v: &str) -> MetadataField {
        MetadataField { key: "k".into(), value: v.into(), category: cat.into(), removable: false }
    }

    #[test]
    fn synthid_hint_rules() {
        let google = [f("C2PA", "Google Gemini"), f("C2PA", "AI generated (trainedAlgorithmicMedia)")];
        assert!(synthid_hint(&google).unwrap().value.starts_with("Likely present · metadata says Google"));

        let xmp_credit = [f("XMP", "Made with Google AI")];
        assert!(synthid_hint(&xmp_credit).unwrap().value.contains("Google"));

        let other_ai = [f("C2PA", "Adobe Firefly"), f("C2PA", "trainedAlgorithmicMedia")];
        assert!(synthid_hint(&other_ai).unwrap().value.starts_with("Unknown"));

        let camera = [f("C2PA", "Google Pixel"), f("C2PA", "Camera capture (digitalCapture)")];
        assert!(synthid_hint(&camera).is_none());

        // EXIF mentioning Google is not provenance evidence
        assert!(synthid_hint(&[f("EXIF/0", "Google trainedAlgorithmicMedia")]).is_none());
    }
}
