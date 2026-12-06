//! Persistent settings in `config_dir()/settings.json`, with validation.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Result, VxaError};
use crate::paths;

/// Allowed range of the `pace` setting.
pub const PACE_RANGE: (f64, f64) = (0.75, 1.25);
/// Default pace: 1.0 = no time stretch. Pace is a pitch-preserving stretch of the
/// finished audio (an optional tweak); a calm delivery has to come from the voice,
/// not from stretching.
/// Narration tempo modes, slowest first. The mode picks how the voice reads
/// (its reader's own slower or faster reading, when the voice learned it) and
/// a pause set; nothing is time-stretched.
///
/// Not available to users yet: Qwen3-TTS has no rate control and pulls every
/// trained voice to its own average pace, so the modes did not reach their
/// tempos in the 2026-12-06 GPU run. The code stays behind
/// [`TEMPO_MODES_ENV`]; without it every voice reads at its natural pace.
pub const TEMPO_MODES: &[&str] = &["unhurried", "thoughtful", "standard"];
/// Default tempo mode: the calm, immersive audiobook reading.
pub const DEFAULT_TEMPO: &str = "thoughtful";
/// Environment switch (`1`) that turns the experimental tempo modes on.
pub const TEMPO_MODES_ENV: &str = "VXA_TEMPO_MODES";

/// The experimental tempo modes are on (`VXA_TEMPO_MODES=1`).
pub fn tempo_modes_enabled() -> bool {
    std::env::var(TEMPO_MODES_ENV).is_ok_and(|v| v.trim() == "1")
}
/// Fine tempo adjustment, percent (minus = slower), advanced setting.
pub const TEMPO_FINE_RANGE: (i32, i32) = (-10, 10);
/// Pause multiplier per tempo mode, applied to the sentence/paragraph pause
/// settings (which are the Thoughtful pauses).
pub const TEMPO_PAUSE_SCALE: [f64; 3] = [1.4, 1.0, 0.75];
/// Longest allowed pause, milliseconds.
pub const PAUSE_MAX_MS: u32 = 5000;

/// Keys allowed under the `advanced.` prefix (preset overrides).
pub const ADVANCED_KEYS: &[&str] = &[
    "temperature",
    "top_p",
    "top_k",
    "repetition_penalty",
    "max_new_tokens",
    "chunk_chars",
    "model_size",
];

/// User settings; every field has a default so a missing/partial file loads fine.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub python: String,
    pub mdl: String,
    pub engine: String,
    pub device: String,
    pub gpu_backend: String,
    pub preset: String,
    pub language: String,
    pub export_format: String,
    pub worker_dir: String,
    /// Default folder for new projects; empty = `<suite home>/projects/audiobook-builder`.
    pub projects_dir: String,
    /// Which TTS checkpoint narrates: `auto` (Russian text -> the optional RU
    /// model when installed), `base` or `ru`. A book can override it.
    pub tts_model: String,
    /// Speaking pace, 0.75 (slower) .. 1.25 (faster); 1.0 = as generated (default); anything else stretches the audio.
    pub pace: String,
    /// Narration tempo mode: `unhurried`, `thoughtful` (default) or `standard`.
    pub tempo: String,
    /// Fine tempo adjustment, -10 .. 10 percent (minus = slower); 0 by default.
    pub tempo_fine: String,
    /// Silence after the end of a sentence, milliseconds (comma, colon and
    /// `...` pauses are derived from it). Measured speech to speech.
    pub pause_sentence_ms: String,
    /// Silence between paragraphs, milliseconds.
    pub pause_paragraph_ms: String,
    /// Sampling seed: empty or `random` = a new random seed for every run
    /// (the narrate result shows it), a whole number = the same voice take
    /// every time.
    pub seed: String,
    /// Raw preset overrides (`settings set advanced.<key> <value>`), stored as strings.
    pub advanced: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            python: String::new(),
            mdl: String::new(),
            engine: "auto".to_string(),
            device: "auto".to_string(),
            gpu_backend: "cuda".to_string(),
            preset: "balanced".to_string(),
            language: "ru".to_string(),
            export_format: "wav".to_string(),
            worker_dir: String::new(),
            projects_dir: String::new(),
            tts_model: "auto".to_string(),
            pace: "1.0".to_string(),
            tempo: DEFAULT_TEMPO.to_string(),
            tempo_fine: "0".to_string(),
            pause_sentence_ms: "750".to_string(),
            pause_paragraph_ms: "1300".to_string(),
            seed: "random".to_string(),
            advanced: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// Speaking pace (validated range; 1.0 on a bad stored value).
    pub fn pace_value(&self) -> f64 {
        match self.pace.trim().parse::<f64>() {
            Ok(v) if (PACE_RANGE.0..=PACE_RANGE.1).contains(&v) => v,
            _ => 1.0,
        }
    }

    /// Tempo mode (the default on a bad stored value). Always the default
    /// (the voice's natural pace) unless the experimental modes are on.
    pub fn tempo_mode(&self) -> &'static str {
        self.tempo_mode_when(tempo_modes_enabled())
    }

    fn tempo_mode_when(&self, enabled: bool) -> &'static str {
        if !enabled {
            return DEFAULT_TEMPO;
        }
        let v = self.tempo.trim().to_ascii_lowercase();
        TEMPO_MODES
            .iter()
            .find(|m| **m == v)
            .copied()
            .unwrap_or(DEFAULT_TEMPO)
    }

    /// Fine tempo adjustment in percent, clamped to [`TEMPO_FINE_RANGE`];
    /// 0 unless the experimental modes are on.
    pub fn tempo_fine_value(&self) -> i32 {
        self.tempo_fine_when(tempo_modes_enabled())
    }

    fn tempo_fine_when(&self, enabled: bool) -> i32 {
        if !enabled {
            return 0;
        }
        self.tempo_fine
            .trim()
            .parse::<i32>()
            .unwrap_or(0)
            .clamp(TEMPO_FINE_RANGE.0, TEMPO_FINE_RANGE.1)
    }

    /// Multiplier for every pause of this tempo: the mode's pause set, then the
    /// fine adjustment (-10 % = 10 % slower = 10 % longer pauses). 1.0 unless
    /// the experimental modes are on.
    pub fn pause_scale(&self) -> f64 {
        self.pause_scale_when(tempo_modes_enabled())
    }

    fn pause_scale_when(&self, enabled: bool) -> f64 {
        let mode = self.tempo_mode_when(enabled);
        let index = TEMPO_MODES.iter().position(|m| *m == mode).unwrap_or(1);
        TEMPO_PAUSE_SCALE[index] * (1.0 - f64::from(self.tempo_fine_when(enabled)) / 100.0)
    }

    /// The fixed seed, or `None` for a random one every run.
    pub fn fixed_seed(&self) -> Option<u64> {
        self.seed.trim().parse().ok()
    }

    /// Pause after the end of a sentence, ms.
    pub fn sentence_pause_ms(&self) -> u32 {
        self.pause_sentence_ms
            .trim()
            .parse()
            .unwrap_or(750)
            .min(PAUSE_MAX_MS)
    }

    /// Pause between paragraphs, ms.
    pub fn paragraph_pause_ms(&self) -> u32 {
        self.pause_paragraph_ms
            .trim()
            .parse()
            .unwrap_or(1300)
            .min(PAUSE_MAX_MS)
    }

    /// `config_dir()/settings.json`.
    pub fn path() -> PathBuf {
        paths::config_dir().join("settings.json")
    }

    /// Load from the default path; a missing or unreadable file yields defaults.
    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&Self::path())
    }

    /// Atomic write (tmp file + rename).
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// All keys with current values, `advanced.*` included.
    pub fn list(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert("python".to_string(), self.python.clone());
        map.insert("mdl".to_string(), self.mdl.clone());
        map.insert("engine".to_string(), self.engine.clone());
        map.insert("device".to_string(), self.device.clone());
        map.insert("gpu_backend".to_string(), self.gpu_backend.clone());
        map.insert("preset".to_string(), self.preset.clone());
        map.insert("language".to_string(), self.language.clone());
        map.insert("export_format".to_string(), self.export_format.clone());
        map.insert("worker_dir".to_string(), self.worker_dir.clone());
        map.insert("projects_dir".to_string(), self.projects_dir.clone());
        map.insert("tts_model".to_string(), self.tts_model.clone());
        map.insert("pace".to_string(), self.pace.clone());
        if tempo_modes_enabled() {
            map.insert("tempo".to_string(), self.tempo.clone());
            map.insert("tempo_fine".to_string(), self.tempo_fine.clone());
        }
        map.insert(
            "pause_sentence_ms".to_string(),
            self.pause_sentence_ms.clone(),
        );
        map.insert(
            "pause_paragraph_ms".to_string(),
            self.pause_paragraph_ms.clone(),
        );
        map.insert("seed".to_string(), self.seed.clone());
        for (key, value) in &self.advanced {
            map.insert(format!("advanced.{key}"), value.clone());
        }
        map
    }

    /// Current value of one key. Unknown keys are a usage error; unset
    /// `advanced.*` keys read as empty.
    pub fn get(&self, key: &str) -> Result<String> {
        match key {
            "python" => Ok(self.python.clone()),
            "mdl" => Ok(self.mdl.clone()),
            "engine" => Ok(self.engine.clone()),
            "device" => Ok(self.device.clone()),
            "gpu_backend" => Ok(self.gpu_backend.clone()),
            "preset" => Ok(self.preset.clone()),
            "language" => Ok(self.language.clone()),
            "export_format" => Ok(self.export_format.clone()),
            "worker_dir" => Ok(self.worker_dir.clone()),
            "projects_dir" => Ok(self.projects_dir.clone()),
            "tts_model" => Ok(self.tts_model.clone()),
            "pace" => Ok(self.pace.clone()),
            "tempo" => Ok(self.tempo.clone()),
            "tempo_fine" => Ok(self.tempo_fine.clone()),
            "pause_sentence_ms" => Ok(self.pause_sentence_ms.clone()),
            "pause_paragraph_ms" => Ok(self.pause_paragraph_ms.clone()),
            "seed" => Ok(self.seed.clone()),
            _ => {
                if let Some(sub) = key.strip_prefix("advanced.") {
                    if !ADVANCED_KEYS.contains(&sub) {
                        return Err(VxaError::usage(format!("unknown setting key: {key}")));
                    }
                    Ok(self.advanced.get(sub).cloned().unwrap_or_default())
                } else {
                    Err(VxaError::usage(format!("unknown setting key: {key}")))
                }
            }
        }
    }

    /// Validate and assign. Setting an `advanced.*` key to an empty value
    /// clears the override.
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        validate(key, value)?;
        match key {
            "python" => self.python = value.to_string(),
            "mdl" => self.mdl = value.to_string(),
            "engine" => self.engine = value.to_string(),
            "device" => self.device = value.to_string(),
            "gpu_backend" => self.gpu_backend = value.to_string(),
            "preset" => self.preset = value.to_string(),
            "language" => self.language = value.to_string(),
            "export_format" => self.export_format = value.to_string(),
            "worker_dir" => self.worker_dir = value.to_string(),
            "projects_dir" => self.projects_dir = value.to_string(),
            "tts_model" => self.tts_model = value.to_string(),
            "pace" => self.pace = value.trim().to_string(),
            "tempo" => self.tempo = value.trim().to_ascii_lowercase(),
            "tempo_fine" => {
                let v = value.trim();
                self.tempo_fine = if v.is_empty() { "0" } else { v }.to_string();
            }
            "pause_sentence_ms" => self.pause_sentence_ms = value.trim().to_string(),
            "pause_paragraph_ms" => self.pause_paragraph_ms = value.trim().to_string(),
            "seed" => {
                let v = value.trim();
                self.seed = if v.is_empty() { "random" } else { v }.to_string();
            }
            _ => {
                let sub = key.strip_prefix("advanced.").expect("validated key");
                if value.is_empty() {
                    self.advanced.remove(sub);
                } else {
                    self.advanced.insert(sub.to_string(), value.to_string());
                }
            }
        }
        Ok(())
    }
}

fn one_of(key: &str, value: &str, allowed: &[&str]) -> Result<()> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(VxaError::usage(format!(
            "invalid value for {key}: {value:?} (expected one of: {})",
            allowed.join(", ")
        )))
    }
}

/// Validate a `key value` pair without applying it.
pub fn validate(key: &str, value: &str) -> Result<()> {
    match key {
        "python" | "mdl" | "device" | "worker_dir" | "projects_dir" => Ok(()),
        "engine" => one_of(key, value, &["auto", "mock", "qwen3"]),
        "gpu_backend" => one_of(key, value, &["cuda", "vulkan", "cpu"]),
        "preset" => one_of(key, value, &["fast", "balanced", "best"]),
        "export_format" => one_of(key, value, &["wav", "flac", "mp3", "m4b"]),
        "tts_model" => one_of(key, value, &["auto", "base", "ru"]),
        "tempo" => one_of(key, &value.trim().to_ascii_lowercase(), TEMPO_MODES),
        "tempo_fine" => match value.trim() {
            "" => Ok(()),
            v => match v.parse::<i32>() {
                Ok(n) if (TEMPO_FINE_RANGE.0..=TEMPO_FINE_RANGE.1).contains(&n) => Ok(()),
                _ => Err(VxaError::usage(format!(
                    "tempo_fine must be a whole number of percent from {} to {}, got {value:?}",
                    TEMPO_FINE_RANGE.0, TEMPO_FINE_RANGE.1
                ))),
            },
        },
        "pace" => match value.trim().parse::<f64>() {
            Ok(v) if (PACE_RANGE.0..=PACE_RANGE.1).contains(&v) => Ok(()),
            _ => Err(VxaError::usage(format!(
                "pace must be a number from {} to {}, got {value:?}",
                PACE_RANGE.0, PACE_RANGE.1
            ))),
        },
        "pause_sentence_ms" | "pause_paragraph_ms" => match value.trim().parse::<u32>() {
            Ok(v) if v <= PAUSE_MAX_MS => Ok(()),
            _ => Err(VxaError::usage(format!(
                "{key} must be a whole number of milliseconds from 0 to {PAUSE_MAX_MS}, got {value:?}"
            ))),
        },
        "seed" => {
            let v = value.trim();
            if v.is_empty() || v.eq_ignore_ascii_case("random") || v.parse::<u64>().is_ok() {
                Ok(())
            } else {
                Err(VxaError::usage(format!(
                    "seed must be \"random\" or a whole number, got {value:?}"
                )))
            }
        }
        "language" => {
            if value.trim().is_empty() {
                Err(VxaError::usage("language must not be empty"))
            } else {
                Ok(())
            }
        }
        _ => {
            if let Some(sub) = key.strip_prefix("advanced.") {
                validate_advanced(sub, value)
            } else {
                Err(VxaError::usage(format!("unknown setting key: {key}")))
            }
        }
    }
}

fn validate_advanced(sub: &str, value: &str) -> Result<()> {
    if value.is_empty() {
        return Ok(()); // clears the override
    }
    let usage = |m: String| Err(VxaError::usage(m));
    match sub {
        "temperature" | "top_p" | "repetition_penalty" => match value.parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => Ok(()),
            _ => usage(format!(
                "advanced.{sub} must be a non-negative number, got {value:?}"
            )),
        },
        "top_k" | "max_new_tokens" | "chunk_chars" => match value.parse::<u64>() {
            Ok(v) if v >= 1 => Ok(()),
            _ => usage(format!(
                "advanced.{sub} must be a positive integer, got {value:?}"
            )),
        },
        "model_size" => {
            let valid = {
                let (num, suffix) = value.split_at(value.len().saturating_sub(1));
                suffix == "B" && !num.is_empty() && num.parse::<f64>().is_ok()
            };
            if valid {
                Ok(())
            } else {
                usage(format!(
                    "advanced.model_size must look like \"1.7B\", got {value:?}"
                ))
            }
        }
        _ => usage(format!("unknown setting key: advanced.{sub}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_load_without_file() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load_from(&dir.path().join("missing.json"));
        assert_eq!(s.engine, "auto");
        assert_eq!(s.gpu_backend, "cuda");
        assert_eq!(s.preset, "balanced");
        assert_eq!(s.language, "ru");
        assert_eq!(s.export_format, "wav");
    }

    #[test]
    fn roundtrip_and_list() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut s = Settings::default();
        s.set("engine", "mock").unwrap();
        s.set("advanced.temperature", "0.42").unwrap();
        s.save_to(&path).unwrap();
        let loaded = Settings::load_from(&path);
        assert_eq!(loaded.get("engine").unwrap(), "mock");
        assert_eq!(loaded.get("advanced.temperature").unwrap(), "0.42");
        let list = loaded.list();
        assert_eq!(list.get("engine").unwrap(), "mock");
        assert_eq!(list.get("advanced.temperature").unwrap(), "0.42");
        assert!(list.contains_key("gpu_backend"));
    }

    #[test]
    fn unknown_key_is_usage_error() {
        let mut s = Settings::default();
        assert_eq!(s.set("bogus", "1").unwrap_err().code(), 1);
        assert_eq!(s.get("bogus").unwrap_err().code(), 1);
        assert_eq!(s.set("advanced.bogus", "1").unwrap_err().code(), 1);
    }

    #[test]
    fn bad_values_are_usage_errors() {
        let mut s = Settings::default();
        assert_eq!(s.set("gpu_backend", "metal").unwrap_err().code(), 1);
        assert_eq!(s.set("engine", "vllm").unwrap_err().code(), 1);
        assert_eq!(s.set("preset", "ultra").unwrap_err().code(), 1);
        assert_eq!(s.set("export_format", "ogg").unwrap_err().code(), 1);
        assert_eq!(s.set("language", "").unwrap_err().code(), 1);
        assert_eq!(s.set("advanced.temperature", "hot").unwrap_err().code(), 1);
        assert_eq!(s.set("advanced.top_k", "0").unwrap_err().code(), 1);
        assert_eq!(s.set("advanced.model_size", "big").unwrap_err().code(), 1);
    }

    #[test]
    fn seed_is_random_unless_a_number_is_set() {
        let mut s = Settings::default();
        assert_eq!(s.seed, "random");
        assert_eq!(s.fixed_seed(), None);
        s.set("seed", "12345").unwrap();
        assert_eq!(s.fixed_seed(), Some(12345));
        s.set("seed", "").unwrap();
        assert_eq!((s.seed.as_str(), s.fixed_seed()), ("random", None));
        s.set("seed", "Random").unwrap();
        assert_eq!(s.fixed_seed(), None);
        assert_eq!(s.set("seed", "-3").unwrap_err().code(), 1);
        assert_eq!(s.set("seed", "abc").unwrap_err().code(), 1);
    }

    #[test]
    fn tempo_modes_and_pause_sets() {
        let mut s = Settings::default();
        assert_eq!(s.tempo_mode_when(true), "thoughtful");
        assert_eq!(s.tempo_fine_when(true), 0);
        assert!((s.pause_scale_when(true) - 1.0).abs() < 1e-9);
        s.set("tempo", "Unhurried").unwrap();
        assert_eq!(s.tempo, "unhurried");
        assert!((s.pause_scale_when(true) - 1.4).abs() < 1e-9);
        s.set("tempo_fine", "-10").unwrap();
        assert!((s.pause_scale_when(true) - 1.54).abs() < 1e-9);
        // Modes off (the default): natural pace, plain pauses, whatever is stored.
        assert_eq!(s.tempo_mode_when(false), "thoughtful");
        assert_eq!(s.tempo_fine_when(false), 0);
        assert!((s.pause_scale_when(false) - 1.0).abs() < 1e-9);
        s.set("tempo", "standard").unwrap();
        s.set("tempo_fine", "").unwrap();
        assert_eq!(s.tempo_fine, "0");
        assert!((s.pause_scale_when(true) - 0.75).abs() < 1e-9);
        assert_eq!(s.set("tempo", "fast").unwrap_err().code(), 1);
        assert_eq!(s.set("tempo_fine", "11").unwrap_err().code(), 1);
        assert_eq!(s.set("tempo_fine", "2.5").unwrap_err().code(), 1);
        s.tempo = "bogus".to_string();
        assert_eq!(s.tempo_mode_when(true), "thoughtful");
        assert_eq!(s.get("tempo").unwrap(), "bogus");
    }

    #[test]
    fn pace_and_pause_validation() {
        let mut s = Settings::default();
        assert_eq!(s.pace_value(), 1.0);
        assert_eq!(s.pace, "1.0");
        assert_eq!(s.sentence_pause_ms(), 750);
        assert_eq!(s.paragraph_pause_ms(), 1300);
        s.set("pace", "0.8").unwrap();
        s.set("pause_sentence_ms", "450").unwrap();
        s.set("pause_paragraph_ms", "1200").unwrap();
        assert_eq!(s.pace_value(), 0.8);
        assert_eq!(s.sentence_pause_ms(), 450);
        assert_eq!(s.paragraph_pause_ms(), 1200);
        assert_eq!(s.set("pace", "2").unwrap_err().code(), 1);
        assert_eq!(s.set("pace", "fast").unwrap_err().code(), 1);
        assert_eq!(s.set("pause_sentence_ms", "-1").unwrap_err().code(), 1);
        assert_eq!(s.set("pause_paragraph_ms", "99999").unwrap_err().code(), 1);
        assert_eq!(s.set("tts_model", "gpt").unwrap_err().code(), 1);
        s.set("tts_model", "ru").unwrap();
        assert_eq!(s.get("tts_model").unwrap(), "ru");
    }

    #[test]
    fn empty_advanced_value_clears_override() {
        let mut s = Settings::default();
        s.set("advanced.top_k", "30").unwrap();
        assert_eq!(s.get("advanced.top_k").unwrap(), "30");
        s.set("advanced.top_k", "").unwrap();
        assert_eq!(s.get("advanced.top_k").unwrap(), "");
    }
}
