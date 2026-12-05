//! Ready-voice catalog (`app/voices.json`) and licence tagging.

use serde::{Deserialize, Serialize};

use crate::error::{Result, VxaError};
use crate::models;
use crate::paths;

/// Licences considered open; anything else gets a visible tag.
pub const OPEN_LICENSES: &[&str] = &[
    "Apache-2.0",
    "MIT",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "CC0-1.0",
    "CC-BY-4.0",
];

/// Map a licence id to its visible tag: `None` for the open set,
/// `non-commercial` for NC licences, `restricted` otherwise.
pub fn licence_tag(license: &str) -> Option<&'static str> {
    if OPEN_LICENSES.contains(&license) {
        None
    } else if license.to_ascii_uppercase().contains("NC")
        || license.to_ascii_lowercase().contains("non-commercial")
    {
        Some("non-commercial")
    } else {
        Some("restricted")
    }
}

/// One voice in the catalog. Field names match `app/voices.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub gender: String,
    pub language: String,
    pub kind: String,
    pub model_id: String,
    pub base_model_id: String,
    pub license: String,
    #[serde(default)]
    pub license_url: String,
    #[serde(default)]
    pub commercial_use: bool,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub reader: String,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub training_loss: f64,
    #[serde(default)]
    pub preview_text: String,
}

#[derive(Deserialize)]
struct VoicesFile {
    voices: Vec<Voice>,
}

impl Voice {
    /// Licence tag for this voice (`non-commercial` / `restricted` / none).
    pub fn licence_tag(&self) -> Option<&'static str> {
        licence_tag(&self.license)
    }

    /// Installed = every file of the voice model and its base model is
    /// present in the blob store (blob + `.verified` marker).
    pub fn installed(&self) -> bool {
        models::is_installed(&self.model_id) && models::is_installed(&self.base_model_id)
    }
}

/// The whole catalog (on-disk `app/voices.json`, else the embedded copy).
pub fn catalog() -> Result<Vec<Voice>> {
    let parsed: VoicesFile = serde_json::from_str(&paths::voices_json_text())
        .map_err(|e| VxaError::failed(format!("invalid voices.json: {e}")))?;
    Ok(parsed.voices)
}

/// Catalog filtered by gender (`male` / `female`) and readiness.
pub fn list(gender: Option<&str>, ready_only: bool) -> Result<Vec<Voice>> {
    if let Some(g) = gender
        && !matches!(g, "male" | "female")
    {
        return Err(VxaError::usage(format!(
            "invalid gender filter: {g:?} (expected male or female)"
        )));
    }
    Ok(catalog()?
        .into_iter()
        .filter(|v| gender.is_none_or(|g| v.gender == g))
        .filter(|v| !ready_only || v.ready)
        .collect())
}

/// One voice by id; unknown ids are a usage error.
pub fn get(id: &str) -> Result<Voice> {
    catalog()?
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| VxaError::usage(format!("unknown voice: {id}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_six_voices() {
        let voices = catalog().unwrap();
        assert_eq!(voices.len(), 6);
        let ready: Vec<_> = voices.iter().filter(|v| v.ready).collect();
        assert_eq!(ready.len(), 4);
        assert_eq!(ready.iter().filter(|v| v.gender == "male").count(), 2);
        assert_eq!(ready.iter().filter(|v| v.gender == "female").count(), 2);
        for v in &voices {
            assert_eq!(v.license, "CC0-1.0");
            assert_eq!(v.licence_tag(), None);
            assert_eq!(v.base_model_id, "qwen3-tts-1.7b-base");
        }
    }

    #[test]
    fn licence_tags() {
        assert_eq!(licence_tag("Apache-2.0"), None);
        assert_eq!(licence_tag("MIT"), None);
        assert_eq!(licence_tag("BSD-3-Clause"), None);
        assert_eq!(licence_tag("CC0-1.0"), None);
        assert_eq!(licence_tag("CC-BY-4.0"), None);
        assert_eq!(licence_tag("CC-BY-NC-4.0"), Some("non-commercial"));
        assert_eq!(
            licence_tag("Something Non-Commercial"),
            Some("non-commercial")
        );
        assert_eq!(licence_tag("Gemma"), Some("restricted"));
        assert_eq!(licence_tag("Proprietary"), Some("restricted"));
    }

    #[test]
    fn list_filters() {
        assert_eq!(list(None, false).unwrap().len(), 6);
        assert_eq!(list(Some("male"), true).unwrap().len(), 2);
        assert_eq!(list(Some("female"), false).unwrap().len(), 3);
        assert_eq!(list(None, true).unwrap().len(), 4);
        assert_eq!(list(Some("other"), false).unwrap_err().code(), 1);
    }

    #[test]
    fn get_unknown_is_usage_error() {
        assert_eq!(get("nobody").unwrap_err().code(), 1);
        assert_eq!(get("levi").unwrap().name, "Levi");
    }
}
