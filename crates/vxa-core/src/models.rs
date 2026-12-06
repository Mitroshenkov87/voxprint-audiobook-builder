//! Model catalog (`app/mdl.json`), install state from the blob store, and
//! per-feature requirement resolution.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Result, VxaError};
use crate::paths;
use crate::voices;

/// One downloadable file of a model.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// One model row in `mdl.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub vram_tier: String,
    #[serde(default)]
    pub on_demand: bool,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub purpose: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub files: Vec<ModelFile>,
}

/// Install state derived from the blob store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelState {
    Installed,
    Partial,
    Missing,
}

impl ModelState {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModelState::Installed => "installed",
            ModelState::Partial => "partial",
            ModelState::Missing => "missing",
        }
    }
}

/// A model part a feature still needs.
#[derive(Clone, Debug, Serialize)]
pub struct NeedsPart {
    pub id: String,
    pub label: String,
    pub size: u64,
    pub missing_bytes: u64,
    pub license: String,
    pub licence_tag: Option<String>,
    pub state: ModelState,
}

/// Result of `model needs --feature <f>`: only missing parts + total bytes.
#[derive(Clone, Debug, Serialize)]
pub struct Needs {
    pub feature: String,
    pub parts: Vec<NeedsPart>,
    pub total_bytes: u64,
}

impl Model {
    /// Total size: sum of file sizes.
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// Human-facing name (label, falling back to `display_name`, then id).
    pub fn display(&self) -> &str {
        if !self.label.is_empty() {
            &self.label
        } else if !self.display_name.is_empty() {
            &self.display_name
        } else {
            &self.id
        }
    }

    /// Licence tag (`non-commercial` / `restricted` / none).
    pub fn licence_tag(&self) -> Option<&'static str> {
        voices::licence_tag(&self.license)
    }

    /// Files whose blob or `.verified` marker is absent from `blobs`.
    pub fn missing_files<'a>(&'a self, blobs: &Path) -> Vec<&'a ModelFile> {
        self.files
            .iter()
            .filter(|f| !blob_present(blobs, &f.sha256))
            .collect()
    }

    /// Install state from the blob store.
    pub fn state(&self, blobs: &Path) -> ModelState {
        let missing = self.missing_files(blobs).len();
        if missing == 0 {
            ModelState::Installed
        } else if missing == self.files.len() {
            ModelState::Missing
        } else {
            ModelState::Partial
        }
    }

    /// Bytes still to download (sum of missing file sizes).
    pub fn missing_bytes(&self, blobs: &Path) -> u64 {
        self.missing_files(blobs).iter().map(|f| f.size).sum()
    }
}

/// A file counts as present when both the blob and its `.verified` marker exist.
fn blob_present(blobs: &Path, sha256: &str) -> bool {
    blobs.join(sha256).is_file() && blobs.join(format!("{sha256}.verified")).is_file()
}

/// The whole catalog (on-disk `app/mdl.json`, else the embedded copy).
pub fn catalog() -> Result<Vec<Model>> {
    #[derive(Deserialize)]
    struct Manifest {
        models: Vec<Model>,
    }
    let parsed: Manifest = serde_json::from_str(&paths::mdl_json_text())
        .map_err(|e| VxaError::failed(format!("invalid mdl.json: {e}")))?;
    Ok(parsed
        .models
        .into_iter()
        .filter(|m| for_this_platform(&m.id, cfg!(windows)))
        .collect())
}

/// The llama.cpp runtimes come per platform: `llama-cpp-<backend>` for Linux,
/// `llama-cpp-<backend>-win` for Windows. Each platform lists only its own.
fn for_this_platform(id: &str, windows: bool) -> bool {
    if id.ends_with("-win") {
        return windows;
    }
    !(id.starts_with("llama-cpp-") && windows)
}

/// MDL id of the llama.cpp runtime for `backend` on this platform.
pub fn runtime_id(backend: &str) -> String {
    if cfg!(windows) {
        format!("llama-cpp-{backend}-win")
    } else {
        format!("llama-cpp-{backend}")
    }
}

/// One model by id; unknown ids are a usage error.
pub fn get(id: &str) -> Result<Model> {
    catalog()?
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| VxaError::usage(format!("unknown model: {id}")))
}

/// Whether every file of the model is present in the default blob store.
pub fn is_installed(model_id: &str) -> bool {
    match get(model_id) {
        Ok(model) => model.state(&paths::blobs_dir()) == ModelState::Installed,
        Err(_) => false,
    }
}

/// Resolve what a feature still needs:
/// `narrate:<voice_id>` / `voice:<id>` -> base model + voice model,
/// `llm` -> the text LLM, `all-ready-voices` -> base + the ready voices.
/// Only parts with missing files are returned.
pub fn needs(feature: &str) -> Result<Needs> {
    needs_in(feature, &paths::blobs_dir())
}

/// `needs` against an explicit blob dir (testable).
pub fn needs_in(feature: &str, blobs: &Path) -> Result<Needs> {
    let ids = feature_model_ids(feature)?;
    let mut parts = Vec::new();
    let mut total_bytes = 0u64;
    for id in ids {
        let model = get(&id)?;
        let missing = model.missing_bytes(blobs);
        if missing == 0 {
            continue;
        }
        total_bytes += missing;
        parts.push(NeedsPart {
            id: model.id.clone(),
            label: model.display().to_string(),
            size: model.size(),
            missing_bytes: missing,
            license: model.license.clone(),
            licence_tag: model.licence_tag().map(str::to_string),
            state: model.state(blobs),
        });
    }
    Ok(Needs {
        feature: feature.to_string(),
        parts,
        total_bytes,
    })
}

fn feature_model_ids(feature: &str) -> Result<Vec<String>> {
    // `a+b`: the parts of both features, each model once.
    if feature.contains('+') {
        let mut ids: Vec<String> = Vec::new();
        for part in feature.split('+') {
            for id in feature_model_ids(part)? {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        return Ok(ids);
    }
    if let Some(voice_id) = feature
        .strip_prefix("narrate:")
        .or_else(|| feature.strip_prefix("voice:"))
    {
        let voice = voices::get(voice_id)?;
        if !voice.package.is_empty() {
            // A trained voice is a local package: only the base model downloads.
            return Ok(vec![voice.base_model_id.clone()]);
        }
        return Ok(vec![voice.base_model_id.clone(), voice.model_id.clone()]);
    }
    match feature {
        "llm" => {
            let backend = crate::settings::Settings::load().gpu_backend;
            feature_model_ids(&format!("llm:{backend}"))
        }
        "llm:cuda" | "llm:vulkan" | "llm:cpu" => {
            let backend = &feature["llm:".len()..];
            Ok(vec![
                "gemma-4-12b-it-abliterated-q4".to_string(),
                runtime_id(backend),
            ])
        }
        crate::tts_model::RU_FEATURE => Ok(vec![
            crate::tts_model::RU_MODEL.to_string(),
            crate::tts_model::STRESS_DATA.to_string(),
        ]),
        "all-ready-voices" => {
            let mut ids = vec!["qwen3-tts-1.7b-base".to_string()];
            for voice in voices::catalog()? {
                if voice.ready && voice.package.is_empty() && !ids.contains(&voice.model_id) {
                    ids.push(voice.model_id.clone());
                }
            }
            Ok(ids)
        }
        other => Err(VxaError::usage(format!(
            "unknown feature: {other} (expected narrate:<voice>, voice:<id>, llm, llm:<cuda|vulkan|cpu>, russian or all-ready-voices)"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtimes_are_listed_per_platform() {
        assert!(for_this_platform("llama-cpp-cuda", false));
        assert!(!for_this_platform("llama-cpp-cuda-win", false));
        assert!(for_this_platform("llama-cpp-cuda-win", true));
        assert!(!for_this_platform("llama-cpp-cpu", true));
        assert!(for_this_platform("voice-solokha", true));
        assert!(for_this_platform("ffmpeg-win", true));
        assert!(!for_this_platform("ffmpeg-win", false));
    }

    #[test]
    fn catalog_loads() {
        let models = catalog().unwrap();
        assert_eq!(models.len(), if cfg!(windows) { 20 } else { 19 });
        let base = get("qwen3-tts-1.7b-base").unwrap();
        assert_eq!(base.license, "Apache-2.0");
        assert!(base.size() > 4_000_000_000);
        assert_eq!(base.files.len(), 12);
        let gemma = get("gemma-4-12b-it-abliterated-q4").unwrap();
        assert_eq!(gemma.licence_tag(), None);
        assert_eq!(get(&runtime_id("vulkan")).unwrap().license, "MIT");
        assert!(get(&runtime_id("cuda")).unwrap().size() > 100_000_000);
    }

    #[test]
    fn states_from_blob_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let blobs = tmp.path();
        let model = get("voice-seremet").unwrap();
        assert_eq!(model.state(blobs), ModelState::Missing);
        // Blob without marker -> still missing.
        std::fs::write(blobs.join(&model.files[0].sha256), b"x").unwrap();
        assert_eq!(model.state(blobs), ModelState::Missing);
        // Blob + marker -> installed.
        std::fs::write(
            blobs.join(format!("{}.verified", model.files[0].sha256)),
            b"",
        )
        .unwrap();
        assert_eq!(model.state(blobs), ModelState::Installed);
        assert_eq!(model.missing_bytes(blobs), 0);
    }

    #[test]
    fn needs_narrate_voice() {
        let tmp = tempfile::tempdir().unwrap();
        let needs = needs_in("narrate:seremet", tmp.path()).unwrap();
        assert_eq!(needs.parts.len(), 2);
        assert_eq!(needs.parts[0].id, "qwen3-tts-1.7b-base");
        assert_eq!(needs.parts[1].id, "voice-seremet");
        assert!(needs.total_bytes > 0);
        assert!(needs.parts.iter().all(|p| p.state == ModelState::Missing));
    }

    #[test]
    fn needs_skips_installed_parts() {
        let tmp = tempfile::tempdir().unwrap();
        let blobs = tmp.path();
        let voice = get("voice-seremet").unwrap();
        for f in &voice.files {
            std::fs::write(blobs.join(&f.sha256), b"x").unwrap();
            std::fs::write(blobs.join(format!("{}.verified", f.sha256)), b"").unwrap();
        }
        let needs = needs_in("voice:seremet", blobs).unwrap();
        assert_eq!(needs.parts.len(), 1);
        assert_eq!(needs.parts[0].id, "qwen3-tts-1.7b-base");
    }

    #[test]
    fn needs_other_features() {
        let tmp = tempfile::tempdir().unwrap();
        let llm = needs_in("llm:vulkan", tmp.path()).unwrap();
        assert_eq!(llm.parts.len(), 2);
        assert_eq!(llm.parts[0].id, "gemma-4-12b-it-abliterated-q4");
        assert_eq!(llm.parts[0].licence_tag, None);
        assert_eq!(llm.parts[1].id, runtime_id("vulkan"));

        let all = needs_in("all-ready-voices", tmp.path()).unwrap();
        // base + 12 ready voices
        assert_eq!(all.parts.len(), 13);

        assert_eq!(
            needs_in("narrate:nobody", tmp.path()).unwrap_err().code(),
            1
        );
        assert_eq!(needs_in("warp-drive", tmp.path()).unwrap_err().code(), 1);
    }
}
