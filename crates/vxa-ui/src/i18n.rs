//! A small translation layer: every user-visible string goes through [`t`]
//! with its English text as the key (craft-libs standard §16). Russian is
//! English is the default interface language; Russian is complete and is
//! picked in Settings or the View menu.
//! A missing translation shows the English text.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

/// The interface language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Ru,
    #[default]
    En,
}

static LANG: AtomicU8 = AtomicU8::new(1);

/// Switch the interface language (applies on the next frame).
pub fn set_lang(lang: Lang) {
    LANG.store(
        match lang {
            Lang::Ru => 0,
            Lang::En => 1,
        },
        Ordering::Relaxed,
    );
}

/// The interface language in use.
pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == 0 {
        Lang::Ru
    } else {
        Lang::En
    }
}

/// The text for `en` in the interface language.
pub fn t(en: &'static str) -> &'static str {
    match lang() {
        Lang::En => en,
        Lang::Ru => ru(en).unwrap_or(en),
    }
}

/// `t(en)` with `{}` placeholders filled in order.
pub fn tf(en: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut rest = t(en);
    for arg in args {
        match rest.split_once("{}") {
            Some((head, tail)) => {
                out.push_str(head);
                out.push_str(&arg.to_string());
                rest = tail;
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// A byte count in the interface language ("4,5 ГБ" / "4.5 GB").
pub fn bytes(n: u64) -> String {
    let (value, unit) = if n >= 1_000_000_000 {
        (n as f64 / 1e9, t("GB"))
    } else if n >= 1_000_000 {
        (n as f64 / 1e6, t("MB"))
    } else if n >= 1_000 {
        (n as f64 / 1e3, t("KB"))
    } else {
        return format!("{n} {}", t("B"));
    };
    let text = if value >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    match lang() {
        Lang::Ru => format!("{} {unit}", text.replace('.', ",")),
        Lang::En => format!("{text} {unit}"),
    }
}

/// A duration as "1 min 2 s" in the interface language.
pub fn duration(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        tf("{} h {} min", &[&h, &m])
    } else if m > 0 {
        tf("{} min {} s", &[&m, &s])
    } else {
        tf("{} s", &[&s])
    }
}

/// The English texts of the core's result and error messages, with `{}` for
/// the values in them. [`localize`] matches a message against these and shows
/// it in the interface language; a message that matches none stays English.
const CORE_MESSAGES: &[&str] = &[
    "created project \"{}\" in {}",
    "project \"{}\" ({} chapters, voice: {})",
    "imported {} ({} chars, {} chapter hints)",
    "split into {} chapters",
    "picked voice {} ({})",
    "preview of {} written to {}",
    "sample written to {} ({} s, seed {})",
    "chapter {} narrated ({} chunks, {} cached, {} s, seed {})",
    "book narrated: {} chapters, {} s total",
    "exported {} chapters to {} ({})",
    "exported {} chapters to {} ({}); the working chapter files were deleted, narrate again to export again",
    "{}: everything is installed",
    "{}: {} parts to download, {} MB total",
    "everything is already installed",
    "downloaded {} model(s): {}",
    "removed model {}",
    "set {} = {}",
    "training config written for voice \"{}\"",
    "training dry-run ok",
    "training state: {}",
    "worker protocol {}, engines: {}",
    "added voice {} ({}); the file was moved",
    "added voice {} ({}); the file was copied",
    "deleted voice {}",
    "deleted voice {} from disk (it can be downloaded again from Downloads)",
    "cleared the cache ({} bytes)",
    "models folder is now {} for every VOXPrint app; {} files moved from {}",
    "models folder is now {} for every VOXPrint app; files already in {} were not moved",
    "not found: {}",
    "a project already exists in {}",
    "there is no book in {} (choose the folder of a book you started)",
    "no imported text in {} (run text import first)",
    "the project has no chapters (run: chapters split)",
    "no voice picked for this project (run: voice pick <id>)",
    "chapter {} not found (project has {} chapters)",
    "chapter {} has no text to narrate",
    "chapter {} has no audio yet (run: narrate chapter {})",
    "{} is not a voice package (.zip); reference recordings cannot be cloned by this engine yet, train a voice from them instead",
    "{} is not a voice package: missing {}",
    "no voice package (.zip) in {}",
    "{} holds {} .zip files; pick the package file itself",
    "a voice with id {} already exists; pick another name or delete it first",
    "the voice needs a name (--name)",
    "voice {} is not on disk; nothing to delete",
    "unknown voice: {}",
    "unknown model: {}",
    "the models folder must be an absolute path, got {}",
    "not enough free space in {}: {} needed, {} free",
    "VOXPRINT_MODELS_DIR is set in the environment and wins over the setting; unset it first",
    "the new folder and the old one lie inside each other; pick a separate folder",
    "the copy of {} did not match the original; the original was kept",
    "cancelled",
    "source text is empty; nothing to split",
    "text must not be empty",
    "the file is not valid UTF-8",
    "unsupported format .{} (expected .txt, .fb2 or .epub)",
    "ffmpeg is missing; it is needed for {} export. On Windows get \"Audio converter (ffmpeg)\" on the Downloads page; elsewhere install ffmpeg. Or save as FLAC or WAV.",
    "voxprint-mdl not found; set the mdl setting or VXA_MDL, or install voxprint-mdl",
    "dataset dir not found: {}",
    "dataset is not a directory: {}",
    "dataset_dir must not be empty",
    "voice_name must not be empty",
    "unknown setting key: {}",
    "the Russian model is not installed (download it: voxprint-audiobook model download {} {})",
    "Russian text, but the optional Russian model is not installed: using the base model (get it: voxprint-audiobook model download {} {})",
    "no stress overrides",
    "stress set: {} -> {}",
    "removed stress word {}",
    "{} is not in the stress dictionary",
    "the word and its stressed form must not be empty",
    "'+' must stand right before the stressed vowel",
    "the acute mark must follow a vowel",
    "the word has no vowel",
];

/// Messages that are a count and a noun ("3 voices"): the first value is a number.
const COUNT_MESSAGES: &[&str] = &[
    "{} chapters",
    "{} voices",
    "{} models",
    "{} settings",
    "{} presets",
    "{} actions",
    "{} storage locations",
];

/// The values of `message` where `template` has `{}`, when it fits.
fn template_args<'a>(template: &str, message: &'a str) -> Option<Vec<&'a str>> {
    let pieces: Vec<&str> = template.split("{}").collect();
    let mut rest = message.strip_prefix(pieces[0])?;
    let mut args = Vec::new();
    for (index, piece) in pieces.iter().enumerate().skip(1) {
        if index == pieces.len() - 1 {
            let value = rest.strip_suffix(piece)?;
            args.push(value);
            rest = "";
        } else {
            let at = rest.find(piece)?;
            args.push(&rest[..at]);
            rest = &rest[at + piece.len()..];
        }
    }
    if pieces.len() == 1 && !rest.is_empty() {
        return None;
    }
    Some(args)
}

/// A core message (English) in the interface language. Without a match, or
/// in English, the message is returned as it is.
pub fn localize(message: &str) -> String {
    if lang() == Lang::En {
        return message.to_string();
    }
    let counted = COUNT_MESSAGES.iter().copied().filter(|template| {
        template_args(template, message)
            .is_some_and(|args| !args[0].is_empty() && args[0].chars().all(|c| c.is_ascii_digit()))
    });
    for template in CORE_MESSAGES.iter().copied().chain(counted) {
        let Some(args) = template_args(template, message) else {
            continue;
        };
        let Some(text) = ru(template) else { continue };
        let args: Vec<String> = if template == "cleared the cache ({} bytes)" {
            args.iter()
                .map(|a| a.parse().map_or_else(|_| (*a).to_string(), bytes))
                .collect()
        } else {
            args.iter().map(|a| (*a).to_string()).collect()
        };
        let mut out = String::new();
        let mut rest = text;
        for arg in &args {
            match rest.split_once("{}") {
                Some((head, tail)) => {
                    out.push_str(head);
                    out.push_str(arg);
                    rest = tail;
                }
                None => break,
            }
        }
        out.push_str(rest);
        return out;
    }
    message.to_string()
}

/// The Russian text for a dynamic English text (a catalog line), or the text
/// itself. Used for model descriptions that come from the catalog.
pub fn dynamic(en: &str) -> String {
    match lang() {
        Lang::En => en.to_string(),
        Lang::Ru => ru(en).map_or_else(|| en.to_string(), str::to_string),
    }
}

include!("i18n_ru.rs");

#[cfg(test)]
mod tests {
    use super::*;

    /// The language is process-wide: tests that switch it run one at a time.
    static LANG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn placeholders_fill_in_order_and_missing_keys_fall_back_to_english() {
        let _guard = LANG_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        set_lang(Lang::En);
        assert_eq!(tf("{} of {}", &[&1, &3]), "1 of 3");
        assert_eq!(t("no such key in the table"), "no such key in the table");
        set_lang(Lang::Ru);
        assert_eq!(t("no such key in the table"), "no such key in the table");
        assert_ne!(
            t("Voices"),
            "Voices",
            "a core string has a Russian translation"
        );
        set_lang(Lang::En);
    }

    #[test]
    fn core_messages_are_localized_and_unknown_ones_stay_english() {
        let _guard = LANG_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        set_lang(Lang::Ru);
        assert_eq!(
            localize("split into 3 chapters"),
            "Текст разделён на глав: 3"
        );
        assert_eq!(localize("12 voices"), "Голосов: 12");
        assert_eq!(localize("nothing here matches"), "nothing here matches");
        // A noun phrase is not mistaken for a count.
        assert_eq!(localize("two voices"), "two voices");
        for template in CORE_MESSAGES.iter().chain(COUNT_MESSAGES) {
            assert!(ru(template).is_some(), "no Russian text for {template:?}");
        }
        set_lang(Lang::En);
        assert_eq!(localize("12 voices"), "12 voices");
    }

    /// Every literal passed to `t`/`tf` in the crate has a Russian text.
    #[test]
    fn every_interface_string_has_a_russian_translation() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![src.clone()];
        let mut missing = Vec::new();
        while let Some(path) = files.pop() {
            if path.is_dir() {
                files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs")
                || path.ends_with("i18n_ru.rs")
                || path.ends_with("i18n.rs")
            {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for opener in ["t(\"", "tf(\""] {
                for (at, _) in text.match_indices(opener) {
                    let before = text[..at].chars().last();
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &text[at + opener.len()..];
                    let Some(end) = rest.find('"') else { continue };
                    let key = &rest[..end];
                    if ru(key).is_none() {
                        missing.push(format!("{}: {key}", path.display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "untranslated: {missing:#?}");
    }
}
