use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalEntity {
    pub entity_type: String,
    pub internal_id: String,
    pub external_id: Option<String>,
    pub name: Option<String>,
    #[serde(default)]
    pub category_path: Vec<String>,
    #[serde(default)]
    pub raw: serde_json::Map<String, serde_json::Value>,
}
