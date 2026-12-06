//! Voice training: config file, dry-run start, status.
//!
//! `start --dry-run` asks the worker to validate and plan; `start` runs a
//! real `LoRA` training (worker op `train`, needs CUDA) into
//! `<project>/trained/<voice id>/`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Result, VxaError};

/// Default base model for new voices.
pub const DEFAULT_BASE_MODEL: &str = "qwen3-tts-1.7b-base";

/// Training parameters written to `<project>/training.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TrainingConfig {
    pub voice_name: String,
    pub dataset_dir: String,
    pub base_model_id: String,
    pub rank: u32,
    pub alpha: u32,
    pub lr: f64,
    pub epochs: u32,
    pub batch_size: u32,
    pub grad_accum: u32,
    pub adapter_scale: f64,
    /// Voice metadata written into the package and the voice entry.
    pub gender: String,
    pub license: String,
    pub speaker: String,
    pub source_url: String,
    /// Voice language, `ru` or `en`; empty: the worker reads it from the transcripts.
    pub language: String,
}

impl Default for TrainingConfig {
    fn default() -> Self {
        TrainingConfig {
            voice_name: String::new(),
            dataset_dir: String::new(),
            base_model_id: DEFAULT_BASE_MODEL.to_string(),
            rank: 32,
            alpha: 128,
            lr: 2e-6,
            epochs: 2,
            batch_size: 1,
            grad_accum: 8,
            adapter_scale: 0.5,
            gender: String::new(),
            license: String::new(),
            speaker: String::new(),
            source_url: String::new(),
            language: String::new(),
        }
    }
}

impl TrainingConfig {
    /// Range checks; violations are usage errors.
    pub fn validate(&self) -> Result<()> {
        if self.voice_name.trim().is_empty() {
            return Err(VxaError::usage("voice_name must not be empty"));
        }
        if self.dataset_dir.trim().is_empty() {
            return Err(VxaError::usage("dataset_dir must not be empty"));
        }
        if !(1..=256).contains(&self.rank) {
            return Err(VxaError::usage(format!(
                "rank must be between 1 and 256, got {}",
                self.rank
            )));
        }
        if !(1..=1024).contains(&self.alpha) {
            return Err(VxaError::usage(format!(
                "alpha must be between 1 and 1024, got {}",
                self.alpha
            )));
        }
        if !self.lr.is_finite() || self.lr <= 0.0 || self.lr > 1.0 {
            return Err(VxaError::usage(format!(
                "lr must be in (0, 1], got {}",
                self.lr
            )));
        }
        if !(1..=100).contains(&self.epochs) {
            return Err(VxaError::usage(format!(
                "epochs must be between 1 and 100, got {}",
                self.epochs
            )));
        }
        if !(1..=64).contains(&self.batch_size) {
            return Err(VxaError::usage(format!(
                "batch_size must be between 1 and 64, got {}",
                self.batch_size
            )));
        }
        if !(1..=1024).contains(&self.grad_accum) {
            return Err(VxaError::usage(format!(
                "grad_accum must be between 1 and 1024, got {}",
                self.grad_accum
            )));
        }
        if !self.adapter_scale.is_finite() || !(0.0..=2.0).contains(&self.adapter_scale) {
            return Err(VxaError::usage(format!(
                "adapter_scale must be between 0.0 and 2.0, got {}",
                self.adapter_scale
            )));
        }
        Ok(())
    }
}

/// `<project>/training.json`.
pub fn config_path(project_dir: &Path) -> PathBuf {
    project_dir.join("training.json")
}

/// `<project>/training-status.json`.
pub fn status_path(project_dir: &Path) -> PathBuf {
    project_dir.join("training-status.json")
}

/// Voice id derived from the voice name (lowercase, non-alphanumerics -> `-`).
pub fn voice_id(name: &str) -> String {
    let slug: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    slug.trim_matches('-').to_string()
}

/// `<project>/trained/<voice id>/`: where a real training run writes the voice.
pub fn output_dir(project_dir: &Path, voice_name: &str) -> PathBuf {
    project_dir.join("trained").join(voice_id(voice_name))
}

/// Validate and write the config.
pub fn write_config(project_dir: &Path, config: &TrainingConfig) -> Result<()> {
    config.validate()?;
    std::fs::write(
        config_path(project_dir),
        serde_json::to_string_pretty(config)?,
    )?;
    Ok(())
}

/// Read the project config; missing file is a usage error.
pub fn read_config(project_dir: &Path) -> Result<TrainingConfig> {
    let path = config_path(project_dir);
    let text = std::fs::read_to_string(&path).map_err(|_| {
        VxaError::usage(format!(
            "no training.json in {} (run: training config first)",
            project_dir.display()
        ))
    })?;
    serde_json::from_str(&text)
        .map_err(|e| VxaError::failed(format!("corrupt {}: {e}", path.display())))
}

/// Contents of `training-status.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrainingStatus {
    pub state: String,
    #[serde(default)]
    pub plan: Value,
    #[serde(default)]
    pub message: String,
}

/// Read the status file; a missing file means `state: "none"`.
pub fn read_status(project_dir: &Path) -> TrainingStatus {
    match std::fs::read_to_string(status_path(project_dir)) {
        Ok(text) => serde_json::from_str(&text).unwrap_or(TrainingStatus {
            state: "none".to_string(),
            plan: Value::Null,
            message: String::new(),
        }),
        Err(_) => TrainingStatus {
            state: "none".to_string(),
            plan: Value::Null,
            message: String::new(),
        },
    }
}

/// Write the status file.
pub fn write_status(project_dir: &Path, status: &TrainingStatus) -> Result<()> {
    std::fs::write(
        status_path(project_dir),
        serde_json::to_string_pretty(status)?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_ranges() {
        let cfg = TrainingConfig::default();
        assert_eq!(cfg.base_model_id, "qwen3-tts-1.7b-base");
        assert_eq!((cfg.rank, cfg.alpha, cfg.epochs), (32, 128, 2));
        assert_eq!((cfg.batch_size, cfg.grad_accum), (1, 8));
        assert!(cfg.lr > 0.0 && cfg.lr < 1e-5);
        assert!((cfg.adapter_scale - 0.5).abs() < f64::EPSILON);

        let mut bad = TrainingConfig {
            voice_name: "v".to_string(),
            dataset_dir: "d".to_string(),
            ..Default::default()
        };
        assert!(bad.validate().is_ok());
        bad.rank = 0;
        assert_eq!(bad.validate().unwrap_err().code(), 1);
        bad.rank = 300;
        assert!(bad.validate().is_err());
        bad.rank = 32;
        bad.lr = 0.0;
        assert!(bad.validate().is_err());
        bad.lr = 2e-6;
        bad.adapter_scale = 3.0;
        assert!(bad.validate().is_err());
        bad.adapter_scale = 0.5;
        bad.epochs = 0;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn status_defaults_to_none() {
        let tmp = tempfile::tempdir().unwrap();
        let status = read_status(tmp.path());
        assert_eq!(status.state, "none");
    }

    #[test]
    fn config_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = TrainingConfig {
            voice_name: "test-voice".to_string(),
            dataset_dir: "/tmp/data".to_string(),
            ..TrainingConfig::default()
        };
        write_config(tmp.path(), &cfg).unwrap();
        let loaded = read_config(tmp.path()).unwrap();
        assert_eq!(loaded.voice_name, "test-voice");
        assert_eq!(loaded.rank, 32);
    }
}
