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
    /// Where the reader's original public-domain recording is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reader_source: String,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub training_loss: f64,
    #[serde(default)]
    pub preview_text: String,
    /// The voice's natural reading pace, measured on a narrated news text:
    /// `calm`, `medium` or `brisk` (empty for voices nobody measured).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pace: String,
    /// The measured rate behind [`Voice::pace`]: characters per minute for
    /// Russian, words per minute for other languages (0 = not measured).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pace_rate: u32,
    /// Trained (user) voices: path of the local voice package zip.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub package: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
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
        if !self.package.is_empty() {
            return std::path::Path::new(&self.package).is_file()
                && models::is_installed(&self.base_model_id);
        }
        models::is_installed(&self.model_id) && models::is_installed(&self.base_model_id)
    }
}

/// The whole catalog (on-disk `app/voices.json`, else the embedded copy).
pub fn catalog() -> Result<Vec<Voice>> {
    let parsed: VoicesFile = serde_json::from_str(&paths::voices_json_text())
        .map_err(|e| VxaError::failed(format!("invalid voices.json: {e}")))?;
    let mut voices = parsed.voices;
    voices.extend(user_voices());
    Ok(voices)
}

/// Folder of this app's added voices (trained or imported): `<id>.json`
/// entries plus `packages/<id>.zip`. See [`paths::user_voices_dir`].
pub fn user_voices_dir() -> std::path::PathBuf {
    paths::user_voices_dir()
}

/// Where builds before the storage layout kept trained-voice entries
/// (`<config dir>/voices`); still read, never written.
fn legacy_user_voices_dir() -> std::path::PathBuf {
    paths::config_dir().join("voices")
}

fn read_entries(dir: &std::path::Path) -> Vec<(Voice, std::path::PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let voice = serde_json::from_str::<Voice>(&text).ok()?;
            Some((voice, path))
        })
        .collect()
}

/// Added voices with the entry file each came from; the current folder wins
/// over the legacy one for the same id.
fn user_entries() -> Vec<(Voice, std::path::PathBuf)> {
    let mut out = read_entries(&user_voices_dir());
    for (voice, path) in read_entries(&legacy_user_voices_dir()) {
        if !out.iter().any(|(known, _)| known.id == voice.id) {
            out.push((voice, path));
        }
    }
    out.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    out
}

/// Trained and imported voices; unreadable entries are skipped.
pub fn user_voices() -> Vec<Voice> {
    user_entries().into_iter().map(|(voice, _)| voice).collect()
}

/// Register a trained voice so `voice list`, `voice pick` and narration see it.
pub fn register_user_voice(voice: &Voice) -> Result<std::path::PathBuf> {
    let dir = user_voices_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.json", voice.id));
    std::fs::write(&path, serde_json::to_string_pretty(voice)?)?;
    Ok(path)
}

/// Files a voice package must carry (what the qwen3 engine reads).
pub const PACKAGE_FILES: &[&str] = &[
    "adapter_model.safetensors",
    "adapter_config.json",
    "ref_sample.wav",
    "training_meta.json",
    "speaker_centroid.safetensors",
    "voice.json",
];

/// What `voice import` was told beyond the package itself.
#[derive(Clone, Debug, Default)]
pub struct ImportOptions {
    pub name: Option<String>,
    pub gender: Option<String>,
    pub language: Option<String>,
    pub license: Option<String>,
    /// Copy the package and leave the original where it is. By default the
    /// package is moved: the original is gone once it is in the voices folder.
    pub keep_source: bool,
}

/// The package a path names: a `.zip` file, or a folder (a training output
/// folder) holding exactly one `.zip`.
pub fn resolve_package(path: &std::path::Path) -> Result<std::path::PathBuf> {
    if path.is_file() {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        {
            return Ok(path.to_path_buf());
        }
        return Err(VxaError::usage(format!(
            "{} is not a voice package (.zip); reference recordings cannot be cloned by this engine yet, train a voice from them instead",
            path.display()
        )));
    }
    if path.is_dir() {
        let zips: Vec<std::path::PathBuf> = std::fs::read_dir(path)?
            .filter_map(std::result::Result::ok)
            .map(|entry| entry.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            })
            .collect();
        return match zips.as_slice() {
            [one] => Ok(one.clone()),
            [] => Err(VxaError::usage(format!(
                "no voice package (.zip) in {}",
                path.display()
            ))),
            _ => Err(VxaError::usage(format!(
                "{} holds {} .zip files; pick the package file itself",
                path.display(),
                zips.len()
            ))),
        };
    }
    Err(VxaError::usage(format!("not found: {}", path.display())))
}

/// Check a package and read its `voice.json`.
pub fn inspect_package(zip_path: &std::path::Path) -> Result<serde_json::Value> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        VxaError::usage(format!("{} is not a readable zip: {e}", zip_path.display()))
    })?;
    let names: Vec<String> = archive
        .file_names()
        .filter_map(|name| name.ok().map(std::borrow::Cow::into_owned))
        .collect();
    let missing: Vec<&str> = PACKAGE_FILES
        .iter()
        .copied()
        .filter(|want| !names.iter().any(|name| name.ends_with(want)))
        .collect();
    if !missing.is_empty() {
        return Err(VxaError::usage(format!(
            "{} is not a voice package: missing {}",
            zip_path.display(),
            missing.join(", ")
        )));
    }
    let voice_name = names
        .iter()
        .find(|name| name.ends_with("voice.json"))
        .cloned()
        .unwrap_or_default();
    let mut text = String::new();
    {
        use std::io::Read as _;
        let mut member = archive
            .by_name(&voice_name)
            .map_err(|e| VxaError::failed(format!("cannot read voice.json: {e}")))?;
        member.read_to_string(&mut text)?;
    }
    serde_json::from_str(&text)
        .map_err(|e| VxaError::usage(format!("invalid voice.json in package: {e}")))
}

/// Import a voice package: MOVE it to `packages/<id>.zip` in the voices
/// folder (a rename on one volume, else copy, verify, delete the original) and
/// register it. `options.keep_source` copies instead. Options override what
/// the package's `voice.json` says.
pub fn import_package(path: &std::path::Path, options: &ImportOptions) -> Result<Voice> {
    let zip_path = resolve_package(path)?;
    let meta = inspect_package(&zip_path)?;
    let field = |key: &str| {
        meta.get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    let name = options
        .name
        .clone()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| field("name"))
        .ok_or_else(|| VxaError::usage("the voice needs a name (--name)"))?;
    let id = crate::training::voice_id(&name);
    if id.is_empty() {
        return Err(VxaError::usage(format!(
            "cannot make a voice id from {name:?}"
        )));
    }
    if catalog()?.iter().any(|voice| voice.id == id) {
        return Err(VxaError::usage(format!(
            "a voice with id {id} already exists; pick another name or delete it first"
        )));
    }
    let gender = options
        .gender
        .clone()
        .or_else(|| field("gender"))
        .unwrap_or_default();
    if !gender.is_empty() && !matches!(gender.as_str(), "male" | "female") {
        return Err(VxaError::usage(format!(
            "invalid gender: {gender:?} (expected male or female)"
        )));
    }
    let license = options
        .license
        .clone()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| field("license"))
        .unwrap_or_else(|| "unknown".to_string());
    let language = options
        .language
        .clone()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| field("language"))
        .unwrap_or_else(|| "ru".to_string());
    let packages = user_voices_dir().join("packages");
    std::fs::create_dir_all(&packages)?;
    let target = packages.join(format!("{id}.zip"));
    if options.keep_source {
        std::fs::copy(&zip_path, &target)?;
    } else {
        let never = std::sync::atomic::AtomicBool::new(false);
        crate::fsmove::move_file(&zip_path, &target, &never)?;
    }
    let voice = Voice {
        id: id.clone(),
        name,
        gender,
        language,
        kind: "lora".to_string(),
        model_id: format!("user-{id}"),
        base_model_id: crate::training::DEFAULT_BASE_MODEL.to_string(),
        commercial_use: licence_tag(&license).is_none(),
        license,
        license_url: String::new(),
        source: field("project_url").unwrap_or_default(),
        reader: field("speaker").unwrap_or_default(),
        reader_source: String::new(),
        ready: true,
        training_loss: 0.0,
        preview_text: "Добрый день. Это короткая проверка голоса.".to_string(),
        pace: String::new(),
        pace_rate: 0,
        package: target.to_string_lossy().into_owned(),
    };
    register_user_voice(&voice)?;
    Ok(voice)
}

/// What deleting an added voice removed.
#[derive(Clone, Debug)]
pub struct RemovedUserVoice {
    pub entry: std::path::PathBuf,
    /// The package file, when it lay in this app's voices folder (a package
    /// in a project's `trained/` folder stays: it is the user's project file).
    pub package: Option<std::path::PathBuf>,
}

/// Delete an added (trained or imported) voice; `None` when `id` is not one.
pub fn remove_user_voice(id: &str) -> Result<Option<RemovedUserVoice>> {
    let Some((voice, entry)) = user_entries().into_iter().find(|(voice, _)| voice.id == id) else {
        return Ok(None);
    };
    std::fs::remove_file(&entry)?;
    let package = std::path::PathBuf::from(&voice.package);
    let ours = !voice.package.is_empty() && package.starts_with(user_voices_dir());
    if ours && package.is_file() {
        std::fs::remove_file(&package)?;
    }
    Ok(Some(RemovedUserVoice {
        entry,
        package: ours.then_some(package),
    }))
}

/// The file or folder that holds a voice on disk: the package of an added
/// voice, else the folder of its model in the shared store.
pub fn location(voice: &Voice) -> std::path::PathBuf {
    if !voice.package.is_empty() {
        return std::path::PathBuf::from(&voice.package);
    }
    paths::models_dir()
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
    fn catalog_has_twelve_voices() {
        let voices = catalog().unwrap();
        assert_eq!(voices.len(), 12);
        let ready: Vec<_> = voices.iter().filter(|v| v.ready).collect();
        assert_eq!(ready.len(), 12);
        assert_eq!(ready.iter().filter(|v| v.gender == "male").count(), 6);
        assert_eq!(ready.iter().filter(|v| v.gender == "female").count(), 6);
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
        assert_eq!(list(None, false).unwrap().len(), 12);
        assert_eq!(list(Some("male"), true).unwrap().len(), 6);
        assert_eq!(list(Some("female"), false).unwrap().len(), 6);
        assert_eq!(list(None, true).unwrap().len(), 12);
        assert_eq!(list(Some("other"), false).unwrap_err().code(), 1);
    }

    #[test]
    fn get_unknown_is_usage_error() {
        assert_eq!(get("nobody").unwrap_err().code(), 1);
        assert_eq!(get("solokha").unwrap().name, "Solokha");
        // Retired and restricted voices are gone for good.
        for gone in [
            "levi", "natan", "miriam", "noa", "shimon", "rivka", "kazbek", "anyanov",
        ] {
            assert!(get(gone).is_err(), "{gone} must not ship");
        }
    }

    #[test]
    fn bundled_voices_carry_their_measured_pace() {
        let all = list(None, false).unwrap();
        for lang in ["ru", "en"] {
            for gender in ["male", "female"] {
                let n = all
                    .iter()
                    .filter(|v| v.language == lang && v.gender == gender)
                    .count();
                assert_eq!(n, 3, "{lang} {gender}");
            }
        }
        for v in &all {
            assert!(
                ["calm", "medium", "brisk"].contains(&v.pace.as_str()),
                "{}",
                v.id
            );
            assert!(v.pace_rate > 0 && v.reader.contains("LibriVox"), "{}", v.id);
            assert_eq!(v.license, "CC0-1.0");
            assert_eq!(v.model_id, format!("voice-{}", v.id));
            assert!(
                models::get(&v.model_id).is_ok(),
                "{} not in mdl.json",
                v.model_id
            );
        }
    }
}
