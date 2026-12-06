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

/// The platform data base: `%LOCALAPPDATA%` on Windows, else `$XDG_DATA_HOME`
/// when absolute, else `~/.local/share` (as voxprint-common's `paths.py`).
fn data_base() -> PathBuf {
    if cfg!(windows) {
        return env_path("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData").join("Local"));
    }
    match env_path("XDG_DATA_HOME") {
        Some(xdg) if xdg.is_absolute() => xdg,
        _ => home().join(".local").join("share"),
    }
}

/// Suite home, shared by every `VOXPrint` app: `$VOXPRINT_HOME`, else
/// `%LOCALAPPDATA%\VOXPrint AI Suite` (Windows) or
/// `$XDG_DATA_HOME/voxprint-ai-suite` (`~/.local/share/voxprint-ai-suite`).
pub fn suite_home() -> PathBuf {
    env_path("VOXPRINT_HOME").unwrap_or_else(|| {
        data_base().join(if cfg!(windows) {
            "VOXPrint AI Suite"
        } else {
            "voxprint-ai-suite"
        })
    })
}

/// The suite's shared settings file, `<suite home>/state/suite.json`.
pub fn suite_settings_file() -> PathBuf {
    suite_home().join("state").join("suite.json")
}

/// The `models_dir` the user chose for the whole suite (`suite.json`), when
/// it is an absolute path.
pub fn suite_models_dir_setting() -> Option<PathBuf> {
    let text = std::fs::read_to_string(suite_settings_file()).ok()?;
    let value: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let raw = value.get("models_dir")?.as_str()?.trim().trim_matches('"');
    let path = PathBuf::from(raw);
    path.is_absolute().then_some(path)
}

/// Shared model store root, resolved as voxprint-common does:
/// `$VOXPRINT_MODELS_DIR`, then `models_dir` in `suite.json`, then
/// `<suite home>/models`.
pub fn models_dir() -> PathBuf {
    env_path("VOXPRINT_MODELS_DIR")
        .filter(|path| path.is_absolute())
        .or_else(suite_models_dir_setting)
        .unwrap_or_else(|| suite_home().join("models"))
}

/// Where the models store root comes from: `env`, `suite.json` or `default`.
pub fn models_dir_source() -> &'static str {
    if env_path("VOXPRINT_MODELS_DIR").is_some_and(|path| path.is_absolute()) {
        "env"
    } else if suite_models_dir_setting().is_some() {
        "suite.json"
    } else {
        "default"
    }
}

/// Write `models_dir` into `suite.json`, keeping every other key. Files
/// already downloaded stay where they are; every `VOXPrint` app reads the new
/// root from then on.
pub fn set_suite_models_dir(dir: &std::path::Path) -> std::io::Result<()> {
    let file = suite_settings_file();
    let mut value: serde_json::Value = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str(text.trim_start_matches('\u{feff}')).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    value["models_dir"] = serde_json::Value::String(dir.to_string_lossy().into_owned());
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&value)?)?;
    std::fs::rename(&tmp, &file)
}

/// MDL blob store: `models/blobs` (files named `<sha256>`, plus `<sha256>.verified`).
pub fn blobs_dir() -> PathBuf {
    models_dir().join("blobs")
}

/// Settings: `$VXA_CONFIG_DIR`, else the platform config dir
/// (`%APPDATA%\voxprint-audiobook`, `~/.config/voxprint-audiobook`).
pub fn config_dir() -> PathBuf {
    env_path("VXA_CONFIG_DIR").unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| home().join(".config"))
            .join("voxprint-audiobook")
    })
}

/// Voices this app added (trained or imported): `<suite home>/voices/audiobook-builder`.
pub fn user_voices_dir() -> PathBuf {
    env_path("VXA_VOICES_DIR")
        .unwrap_or_else(|| suite_home().join("voices").join("audiobook-builder"))
}

/// Throw-away files (voice previews, temp manifests):
/// `$VXA_CACHE_DIR`, else `<suite home>/cache/audiobook-builder`.
pub fn cache_dir() -> PathBuf {
    env_path("VXA_CACHE_DIR")
        .unwrap_or_else(|| suite_home().join("cache").join("audiobook-builder"))
}

/// Default projects root, never inside Documents: `$VXA_PROJECTS_DIR`, else
/// the `projects_dir` setting, else `<suite home>/projects/audiobook-builder`.
pub fn projects_root() -> PathBuf {
    env_path("VXA_PROJECTS_DIR").unwrap_or_else(|| {
        let chosen = crate::settings::Settings::load().projects_dir;
        let chosen = chosen.trim();
        if chosen.is_empty() {
            default_projects_root()
        } else {
            PathBuf::from(chosen)
        }
    })
}

/// Default books folder: `Documents/VOXPrint Audiobooks`, where people look
/// for their files. The old suite folder is kept when it already holds books,
/// and when `VOXPRINT_HOME` is set (portable or test installs stay inside it).
fn default_projects_root() -> PathBuf {
    let old = suite_home().join("projects").join("audiobook-builder");
    let old_used = std::fs::read_dir(&old).is_ok_and(|mut d| d.next().is_some());
    if old_used || env_path("VOXPRINT_HOME").is_some() {
        return old;
    }
    dirs::document_dir()
        .unwrap_or_else(home)
        .join("VOXPrint Audiobooks")
}

/// The folder the running program is installed in (the executable's folder).
pub fn install_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
}

/// Free bytes on the volume holding `path` (its nearest existing ancestor).
pub fn free_space(path: &std::path::Path) -> Option<u64> {
    let mut probe = Some(path);
    while let Some(dir) = probe {
        if dir.exists() {
            return fs4::available_space(dir).ok();
        }
        probe = dir.parent();
    }
    None
}

/// Bytes used under `dir` (files only; symlinks not followed). Missing → 0.
pub fn dir_size(dir: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(std::result::Result::ok)
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => dir_size(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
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

/// A program inside the worker's virtual environment: `<worker>/.venv/bin/<name>` on Unix,
/// `<worker>\.venv\Scripts\<name>.exe` on Windows. `None` when it is not there.
pub fn venv_program(worker_dir: &std::path::Path, name: &str) -> Option<PathBuf> {
    let venv = worker_dir.join(".venv");
    let candidate = if cfg!(windows) {
        venv.join("Scripts").join(format!("{name}.exe"))
    } else {
        venv.join("bin").join(name)
    };
    candidate.is_file().then_some(candidate)
}

/// certifi's CA bundle in the venv a program runs from (`.venv/Scripts/x.exe` or `.venv/bin/x`).
pub fn venv_ca_bundle(program: &std::path::Path) -> Option<PathBuf> {
    let venv = program.parent()?.parent()?;
    let windows = venv.join("Lib").join("site-packages");
    let candidates = std::iter::once(windows).chain(
        std::fs::read_dir(venv.join("lib"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("site-packages")),
    );
    candidates
        .map(|sp| sp.join("certifi").join("cacert.pem"))
        .find(|p| p.is_file())
}

/// On Windows, point Python's OpenSSL at certifi's bundle unless the user set `SSL_CERT_FILE`.
/// A fresh Windows install keeps only a few roots in its store (the rest are fetched lazily by
/// CryptoAPI, which OpenSSL never triggers), so model downloads failed with
/// CERTIFICATE_VERIFY_FAILED on a new Windows Server (GPU VM test 2026-12-06).
pub fn apply_ca_bundle(cmd: &mut std::process::Command, program: &std::path::Path) {
    if !cfg!(windows) || std::env::var_os("SSL_CERT_FILE").is_some() {
        return;
    }
    if let Some(bundle) = venv_ca_bundle(program) {
        cmd.env("SSL_CERT_FILE", bundle);
    }
}

/// Find an executable on `PATH` (Unix executable bit checked on Unix; on Windows the
/// `PATHEXT` extensions are tried, so `ffmpeg` finds `ffmpeg.exe`).
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let extensions = if cfg!(windows) {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT".to_string());
        std::iter::once(String::new())
            .chain(
                pathext
                    .split(';')
                    .filter(|e| !e.is_empty())
                    .map(str::to_lowercase),
            )
            .collect::<Vec<_>>()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path_var) {
        for extension in &extensions {
            let candidate = dir.join(format!("{name}{extension}"));
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_file() && std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &std::path::Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn venv_ca_bundle_finds_certifi_in_both_layouts() {
        let tmp = tempfile::tempdir().unwrap();
        let win = tmp.path().join("w").join(".venv");
        std::fs::create_dir_all(win.join("Scripts")).unwrap();
        std::fs::create_dir_all(win.join("Lib/site-packages/certifi")).unwrap();
        std::fs::write(win.join("Lib/site-packages/certifi/cacert.pem"), "x").unwrap();
        let exe = win.join("Scripts").join("python.exe");
        assert_eq!(
            venv_ca_bundle(&exe),
            Some(win.join("Lib/site-packages/certifi/cacert.pem"))
        );
        let unix = tmp.path().join("u").join(".venv");
        std::fs::create_dir_all(unix.join("bin")).unwrap();
        std::fs::create_dir_all(unix.join("lib/python3.14/site-packages/certifi")).unwrap();
        std::fs::write(
            unix.join("lib/python3.14/site-packages/certifi/cacert.pem"),
            "x",
        )
        .unwrap();
        assert!(venv_ca_bundle(&unix.join("bin/python")).is_some());
        assert_eq!(venv_ca_bundle(std::path::Path::new("python")), None);
        assert_eq!(
            venv_ca_bundle(&tmp.path().join("none/.venv/bin/python")),
            None
        );
    }

    #[test]
    fn embedded_catalogs_parse() {
        let mdl: serde_json::Value = serde_json::from_str(EMBEDDED_MDL_JSON).unwrap();
        assert_eq!(mdl["app"], "audiobook-builder");
        let voices: serde_json::Value = serde_json::from_str(EMBEDDED_VOICES_JSON).unwrap();
        assert_eq!(voices["voices"].as_array().unwrap().len(), 12);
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
