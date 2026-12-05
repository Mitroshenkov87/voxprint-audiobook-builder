//! Quality presets: Fast / Balanced / Best, plus `advanced.*` overrides.

use serde::{Deserialize, Serialize};

use crate::error::{Result, VxaError};
use crate::settings::Settings;

/// Sampling and chunking values for one narration quality level.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub temperature: f64,
    pub top_p: f64,
    pub top_k: u32,
    pub repetition_penalty: f64,
    pub max_new_tokens: u32,
    pub chunk_chars: usize,
    pub model_size: String,
}

/// Available preset names.
pub const NAMES: &[&str] = &["fast", "balanced", "best"];

/// The named preset, no overrides applied.
pub fn named(name: &str) -> Result<Preset> {
    let preset = match name {
        "fast" => Preset {
            temperature: 0.9,
            top_p: 0.9,
            top_k: 50,
            repetition_penalty: 1.05,
            max_new_tokens: 1024,
            chunk_chars: 160,
            model_size: "1.7B".to_string(),
        },
        "balanced" => Preset {
            temperature: 0.8,
            top_p: 0.85,
            top_k: 40,
            repetition_penalty: 1.05,
            max_new_tokens: 1536,
            chunk_chars: 220,
            model_size: "1.7B".to_string(),
        },
        "best" => Preset {
            temperature: 0.7,
            top_p: 0.8,
            top_k: 30,
            repetition_penalty: 1.1,
            max_new_tokens: 2048,
            chunk_chars: 300,
            model_size: "1.7B".to_string(),
        },
        other => {
            return Err(VxaError::usage(format!(
                "unknown preset: {other} (expected one of: {})",
                NAMES.join(", ")
            )));
        }
    };
    Ok(preset)
}

/// Named preset with the settings' `advanced.*` overrides applied.
pub fn resolved(name: &str, settings: &Settings) -> Result<Preset> {
    let mut preset = named(name)?;
    for (key, value) in &settings.advanced {
        match key.as_str() {
            "temperature" => preset.temperature = number(key, value)?,
            "top_p" => preset.top_p = number(key, value)?,
            "repetition_penalty" => preset.repetition_penalty = number(key, value)?,
            "top_k" => preset.top_k = integer(key, value)?,
            "max_new_tokens" => preset.max_new_tokens = integer(key, value)?,
            "chunk_chars" => preset.chunk_chars = integer(key, value)? as usize,
            "model_size" => preset.model_size = value.clone(),
            _ => {}
        }
    }
    Ok(preset)
}

fn number(key: &str, value: &str) -> Result<f64> {
    value
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .ok_or_else(|| {
            VxaError::usage(format!(
                "advanced.{key} must be a non-negative number, got {value:?}"
            ))
        })
}

fn integer(key: &str, value: &str) -> Result<u32> {
    value
        .parse::<u32>()
        .ok()
        .filter(|v| *v >= 1)
        .ok_or_else(|| {
            VxaError::usage(format!(
                "advanced.{key} must be a positive integer, got {value:?}"
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_values() {
        let fast = named("fast").unwrap();
        assert_eq!((fast.temperature, fast.top_p, fast.top_k), (0.9, 0.9, 50));
        assert_eq!(
            (
                fast.repetition_penalty,
                fast.max_new_tokens,
                fast.chunk_chars
            ),
            (1.05, 1024, 160)
        );
        let balanced = named("balanced").unwrap();
        assert_eq!(
            (balanced.temperature, balanced.top_p, balanced.top_k),
            (0.8, 0.85, 40)
        );
        assert_eq!(
            (
                balanced.repetition_penalty,
                balanced.max_new_tokens,
                balanced.chunk_chars
            ),
            (1.05, 1536, 220)
        );
        let best = named("best").unwrap();
        assert_eq!((best.temperature, best.top_p, best.top_k), (0.7, 0.8, 30));
        assert_eq!(
            (
                best.repetition_penalty,
                best.max_new_tokens,
                best.chunk_chars
            ),
            (1.1, 2048, 300)
        );
        for p in [&fast, &balanced, &best] {
            assert_eq!(p.model_size, "1.7B");
        }
        assert_eq!(named("ultra").unwrap_err().code(), 1);
    }

    #[test]
    fn advanced_overrides_apply() {
        let mut settings = Settings::default();
        settings.set("advanced.temperature", "0.5").unwrap();
        settings.set("advanced.chunk_chars", "120").unwrap();
        settings.set("advanced.model_size", "0.6B").unwrap();
        let p = resolved("balanced", &settings).unwrap();
        assert_eq!(p.temperature, 0.5);
        assert_eq!(p.chunk_chars, 120);
        assert_eq!(p.model_size, "0.6B");
        assert_eq!(p.top_p, 0.85); // untouched
    }
}
