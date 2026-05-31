use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataField {
    pub key: String,
    pub value: String,
    pub category: String,
    pub removable: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MetadataResult {
    pub file_path: String,
    pub file_type: String,
    pub fields: Vec<MetadataField>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RemoveRequest {
    pub file_path: String,
    pub keys: Vec<String>,
    pub overwrite: bool,
}
