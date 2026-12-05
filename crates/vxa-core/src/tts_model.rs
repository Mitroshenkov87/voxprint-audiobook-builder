//! Which TTS checkpoint narrates a text: the regular base model, or the
//! optional Russian-tuned one (which follows stress marks).
//!
//! Choice order: the project's own choice, then the `tts_model` setting,
//! then `auto`: Russian text goes to the RU model when it is installed and
//! everything else to the base model. A Russian text without the RU model
//! falls back to the base model with a note; the UI offers the download.

use crate::error::{Result, VxaError};
use crate::models;
use crate::settings::Settings;
use crate::stress;

/// MDL id of the regular base model.
pub const BASE_MODEL: &str = "qwen3-tts-1.7b-base";
/// MDL id of the optional Russian-tuned model.
pub const RU_MODEL: &str = "qwen3-tts-1.7b-ru-stress";
/// Default `chunk_chars` for the RU model: short chunks keep every word and
/// let the chunker cut between sentences (measured on the Natan clock test).
pub const RU_CHUNK_CHARS: usize = 100;
/// MDL id of the `RUAccent` data the automatic stress pass needs.
pub const STRESS_DATA: &str = "ruaccent-turbo2";
/// Feature name for `model needs` / the download offer: RU model + stress data.
pub const RU_FEATURE: &str = "russian";

/// Allowed values of the `tts_model` setting and the per-book choice.
pub const CHOICES: &[&str] = &["auto", "base", "ru"];

/// What to run for one narration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// MDL model id the worker loads.
    pub model_id: String,
    /// Insert stress marks (RU model only).
    pub stress: bool,
    /// The text is Russian and the RU model would help but is not installed.
    pub offer_download: bool,
    /// A one-line note for the user (fallback), or empty.
    pub note: String,
}

/// Pure choice logic (testable): `installed` says whether the RU model and its
/// stress data are present.
pub fn choose(choice: &str, russian: bool, installed: bool, declined: bool) -> Result<Resolved> {
    let base = |note: &str, offer: bool| Resolved {
        model_id: BASE_MODEL.to_string(),
        stress: false,
        offer_download: offer,
        note: note.to_string(),
    };
    let ru = Resolved {
        model_id: RU_MODEL.to_string(),
        stress: true,
        offer_download: false,
        note: String::new(),
    };
    match choice {
        "base" => Ok(base("", false)),
        "ru" => {
            if installed {
                Ok(ru)
            } else {
                Err(VxaError::failed(format!(
                    "the Russian model is not installed (download it: voxprint-audiobook model download {RU_MODEL} {STRESS_DATA})"
                )))
            }
        }
        "auto" | "" => {
            if !russian {
                Ok(base("", false))
            } else if installed {
                Ok(ru)
            } else {
                Ok(base(
                    &format!(
                        "Russian text, but the optional Russian model is not installed: using the base model (get it: voxprint-audiobook model download {RU_MODEL} {STRESS_DATA})"
                    ),
                    !declined,
                ))
            }
        }
        other => Err(VxaError::usage(format!(
            "invalid tts model {other:?} (expected one of: {})",
            CHOICES.join(", ")
        ))),
    }
}

/// Whether the RU model and its stress data are both installed.
pub fn ru_installed() -> bool {
    models::is_installed(RU_MODEL) && models::is_installed(STRESS_DATA)
}

/// Effective choice string: project value (unless empty / `inherit`), else settings.
pub fn effective_choice(project_choice: Option<&str>, settings: &Settings) -> String {
    match project_choice {
        Some(c) if !c.is_empty() && c != "inherit" => c.to_string(),
        _ => settings.tts_model.clone(),
    }
}

/// The language to tell the worker for a text: detected from the text itself
/// (the same detection as for the model choice), never from the voice. Russian
/// text is `ru`; other text keeps `declared` unless that says `ru`, then `en`.
/// A text too short to judge keeps `declared`.
pub fn text_language(declared: &str, text: &str) -> String {
    let declared = declared.trim().to_lowercase();
    let declared = if declared.is_empty() {
        "ru"
    } else {
        declared.as_str()
    };
    if text.chars().filter(|c| c.is_alphabetic()).count() < MIN_LETTERS_TO_DETECT {
        return declared.to_string();
    }
    if stress::is_russian(text) {
        "ru".to_string()
    } else if declared == "ru" {
        "en".to_string()
    } else {
        declared.to_string()
    }
}

/// Letters a text needs before its own script decides the language.
const MIN_LETTERS_TO_DETECT: usize = 20;

/// Resolve for a text (language is detected from the text itself, with the
/// declared language as a tie-breaker for very short texts).
pub fn resolve(
    project_choice: Option<&str>,
    settings: &Settings,
    declared_language: &str,
    sample: &str,
    declined: bool,
) -> Result<Resolved> {
    let russian = if sample.chars().filter(|c| c.is_alphabetic()).count() >= MIN_LETTERS_TO_DETECT {
        stress::is_russian(sample)
    } else {
        declared_language.eq_ignore_ascii_case("ru") || stress::is_russian(sample)
    };
    choose(
        &effective_choice(project_choice, settings),
        russian,
        ru_installed(),
        declined,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_language_comes_from_the_text_not_the_voice() {
        let en = "Good news from the world of technology: the bulletin for today.";
        let ru = "Хорошие новости из мира технологий: выпуск на сегодня.";
        // English text is English even when the default or declared language is ru.
        assert_eq!(text_language("ru", en), "en");
        assert_eq!(text_language("en", en), "en");
        // Russian text is Russian whatever was declared.
        assert_eq!(text_language("en", ru), "ru");
        assert_eq!(text_language("ru", ru), "ru");
        // Other declared languages are kept for non-Russian text.
        assert_eq!(text_language("de", en), "de");
        // Too short to judge: the declared language decides; empty means ru.
        assert_eq!(text_language("en", "Да."), "en");
        assert_eq!(text_language("", "Hi."), "ru");
        assert_eq!(text_language(" EN ", "Hi."), "en");
    }

    #[test]
    fn auto_follows_language_and_install() {
        let r = choose("auto", true, true, false).unwrap();
        assert_eq!(r.model_id, RU_MODEL);
        assert!(r.stress && !r.offer_download);
        let r = choose("auto", false, true, false).unwrap();
        assert_eq!(r.model_id, BASE_MODEL);
        assert!(!r.stress && !r.offer_download);
    }

    #[test]
    fn russian_without_model_falls_back_and_offers() {
        let r = choose("auto", true, false, false).unwrap();
        assert_eq!(r.model_id, BASE_MODEL);
        assert!(r.offer_download);
        assert!(r.note.contains("model download"));
        let declined = choose("auto", true, false, true).unwrap();
        assert!(!declined.offer_download);
        assert!(!declined.note.is_empty());
    }

    #[test]
    fn explicit_choices() {
        assert_eq!(
            choose("base", true, true, false).unwrap().model_id,
            BASE_MODEL
        );
        assert_eq!(choose("ru", false, true, false).unwrap().model_id, RU_MODEL);
        let err = choose("ru", true, false, false).unwrap_err();
        assert!(err.to_string().contains("model download"));
        assert_eq!(choose("x", true, true, false).unwrap_err().code(), 1);
    }

    #[test]
    fn project_choice_beats_setting() {
        let s = Settings {
            tts_model: "base".to_string(),
            ..Settings::default()
        };
        assert_eq!(effective_choice(None, &s), "base");
        assert_eq!(effective_choice(Some("inherit"), &s), "base");
        assert_eq!(effective_choice(Some("ru"), &s), "ru");
    }
}
