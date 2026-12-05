//! Well-known directories and bundled app data (`app/mdl.json`, `app/voices.json`).
//!
//! Precedence everywhere: environment variable, then the platform default.

use std::path::PathBuf;

/// `app/mdl.json` as embedded at compile time (fallback when no on-disk copy).
pub const EMBEDDED_MDL_JSON: &str = include_str!("../../../app/mdl.json");
/// `app/voices.json` as embedded at compile time (fallback when no on-disk copy).
pub const EMBEDDED_VOICES_JSON: &str = include_str!("../../../app/voices.json");

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// Suite home: `$VOXPRINT_HOME` or `~/.local/share/voxprint-ai-suite`.
pub fn suite_home() -> PathBuf {
    env_path("VOXPRINT_HOME").unwrap_or_else(|| home().join(".local/share/voxprint-ai-suite"))
}

/// Shared model store root.
pub fn models_dir() -> PathBuf {
    suite_home().join("models")
}

/// MDL blob store: `models/blobs` (files named `<sha256>`, plus `<sha256>.verified`).
pub fn blobs_dir() -> PathBuf {
    models_dir().join("blobs")
}

/// Config dir: `$VXA_CONFIG_DIR` or `~/.config/voxprint-audiobook`.
pub fn config_dir() -> PathBuf {
    env_path("VXA_CONFIG_DIR").unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| home().join(".config"))
            .join("voxprint-audiobook")
    })
}

/// Default projects root: `$VXA_PROJECTS_DIR` or `~/Documents/VOXPrint Projects/audiobook-builder`.
pub fn projects_root() -> PathBuf {
    env_path("VXA_PROJECTS_DIR").unwrap_or_else(|| {
        home()
            .join("Documents")
            .join("VOXPrint Projects")
            .join("audiobook-builder")
    })
}

/// Bundled app data dir: `$VXA_APP_DIR`, else `<exe dir>/../share/voxprint-audiobook`,
/// else the compile-time checkout at `<manifest>/../../app`.
pub fn app_dir() -> Option<PathBuf> {
    if let Some(dir) = env_path("VXA_APP_DIR") {
        return Some(dir);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        let candidate = parent.join("../share/voxprint-audiobook");
        if candidate.join("mdl.json").is_file() {
            return Some(candidate);
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app");
    if dev.join("mdl.json").is_file() {
        Some(dev)
    } else {
        None
    }
}

/// On-disk `mdl.json` path, if an app dir with one was found.
pub fn mdl_json_path() -> Option<PathBuf> {
    app_dir()
        .map(|d| d.join("mdl.json"))
        .filter(|p| p.is_file())
}

/// On-disk `voices.json` path, if an app dir with one was found.
pub fn voices_json_path() -> Option<PathBuf> {
    app_dir()
        .map(|d| d.join("voices.json"))
        .filter(|p| p.is_file())
}

/// `mdl.json` text: on-disk copy when available, else the embedded one.
pub fn mdl_json_text() -> String {
    mdl_json_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_else(|| EMBEDDED_MDL_JSON.to_string())
}

/// `voices.json` text: on-disk copy when available, else the embedded one.
pub fn voices_json_text() -> String {
    voices_json_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_else(|| EMBEDDED_VOICES_JSON.to_string())
}

/// Worker source dir: `settings.worker_dir`, else `$VXA_WORKER_DIR`, else
/// `<app dir>/../worker` when it exists.
pub fn worker_dir_from(settings_worker_dir: &str) -> Option<PathBuf> {
    if !settings_worker_dir.is_empty() {
        return Some(PathBuf::from(settings_worker_dir));
    }
    if let Some(dir) = env_path("VXA_WORKER_DIR") {
        return Some(dir);
    }
    if let Some(app) = app_dir()
        && let Some(parent) = app.parent()
    {
        let candidate = parent.join("worker");
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// Find an executable on `PATH` (Unix executable bit checked on Unix).
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_file()
        && std::fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &std::path::Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalogs_parse() {
        let mdl: serde_json::Value = serde_json::from_str(EMBEDDED_MDL_JSON).unwrap();
        assert_eq!(mdl["app"], "audiobook-builder");
        let voices: serde_json::Value = serde_json::from_str(EMBEDDED_VOICES_JSON).unwrap();
        assert_eq!(voices["voices"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn dev_checkout_finds_app_dir() {
        // Tests run from the checkout, so the compile-time fallback must hit.
        let dir = app_dir().expect("app dir");
        assert!(dir.join("mdl.json").is_file());
        assert!(mdl_json_path().is_some());
        assert!(voices_json_path().is_some());
    }

    #[test]
    fn model_paths_are_under_suite_home() {
        assert_eq!(models_dir(), suite_home().join("models"));
        assert_eq!(blobs_dir(), suite_home().join("models").join("blobs"));
    }
}
