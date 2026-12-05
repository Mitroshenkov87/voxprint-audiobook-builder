//! A small translation layer: every user-visible string goes through [`t`]
//! with its English text as the key (craft-libs standard §16). Russian is
//! the default interface language; English is an option in Settings.
//! A missing translation shows the English text.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

/// The interface language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ru,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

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
    if LANG.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::Ru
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

include!("i18n_ru.rs");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_fill_in_order_and_missing_keys_fall_back_to_english() {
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
