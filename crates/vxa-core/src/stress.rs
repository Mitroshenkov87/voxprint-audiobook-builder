//! Russian stress: the per-project word dictionary, language detection and
//! the helpers that turn user input into stress marks.
//!
//! The Russian TTS model follows U+0301 (combining acute) placed right after
//! the stressed vowel. The automatic pass (`RUAccent`, in the worker) marks the
//! rest of the text; the project dictionary here is applied FIRST, and a word
//! that already carries a mark is left alone by the automatic pass.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::{Result, VxaError};
use crate::settings::Settings;
use crate::worker::{WorkerClient, to_vxa};

/// U+0301 COMBINING ACUTE ACCENT: the stress mark the RU model understands.
pub const ACUTE: char = '\u{301}';

const VOWELS: &str = "аеёиоуыэюяАЕЁИОУЫЭЮЯ";

fn is_vowel(c: char) -> bool {
    VOWELS.contains(c)
}

fn is_cyrillic_letter(c: char) -> bool {
    matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')
}

fn is_word_char(c: char) -> bool {
    is_cyrillic_letter(c) || c == ACUTE
}

/// True when the text is mostly Cyrillic (at least 60 % of its letters, and
/// at least a few of them). Used to detect a Russian book or text.
pub fn is_russian(text: &str) -> bool {
    let mut cyr = 0usize;
    let mut other = 0usize;
    for c in text.chars().take(20_000) {
        if is_cyrillic_letter(c) {
            cyr += 1;
        } else if c.is_alphabetic() {
            other += 1;
        }
    }
    cyr >= 8 && cyr * 10 >= (cyr + other) * 6
}

/// The project's per-word stress dictionary: lowercase word -> the word with
/// U+0301 after the stressed vowel (`замо́к`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StressDict {
    pub words: BTreeMap<String, String>,
}

impl StressDict {
    /// `<project>/stress.json`.
    pub fn path(project_dir: &Path) -> PathBuf {
        project_dir.join("stress.json")
    }

    /// Load the dictionary; a missing file is an empty dictionary.
    pub fn load(project_dir: &Path) -> Result<StressDict> {
        let file = Self::path(project_dir);
        let text = match std::fs::read_to_string(&file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(StressDict::default()),
            Err(e) => return Err(e.into()),
        };
        let words: BTreeMap<String, String> = serde_json::from_str(&text)
            .map_err(|e| VxaError::failed(format!("corrupt {}: {e}", file.display())))?;
        Ok(StressDict { words })
    }

    /// Atomic write (tmp + rename); an empty dictionary removes the file.
    pub fn save(&self, project_dir: &Path) -> Result<()> {
        let file = Self::path(project_dir);
        if self.words.is_empty() {
            match std::fs::remove_file(&file) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
            return Ok(());
        }
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&self.words)?)?;
        std::fs::rename(&tmp, &file)?;
        Ok(())
    }

    /// Add or replace one entry. `stressed` may use U+0301 after the vowel,
    /// `+` before it, or one capital vowel (`замОк`).
    pub fn set(&mut self, word: &str, stressed: &str) -> Result<(String, String)> {
        let (key, value) = normalise_entry(word, stressed)?;
        self.words.insert(key.clone(), value.clone());
        Ok((key, value))
    }

    /// Remove one entry; false when it was not there.
    pub fn remove(&mut self, word: &str) -> bool {
        self.words
            .remove(&strip_marks(word).to_lowercase())
            .is_some()
    }

    /// Stable digest of the entries (part of the narration cache key).
    pub fn digest(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        for (k, v) in &self.words {
            hasher.update(k.as_bytes());
            hasher.update([0]);
            hasher.update(v.as_bytes());
            hasher.update([1]);
        }
        let bytes = hasher.finalize();
        bytes.iter().take(6).map(|b| format!("{b:02x}")).collect()
    }
}

/// Text without any U+0301 marks.
pub fn strip_marks(text: &str) -> String {
    text.chars().filter(|c| *c != ACUTE).collect()
}

/// Turn the three accepted notations into `(lowercase word, form with U+0301)`.
pub fn normalise_entry(word: &str, stressed: &str) -> Result<(String, String)> {
    let bad = |m: String| Err(VxaError::usage(m));
    let word = word.trim();
    let stressed = stressed.trim();
    if word.is_empty() || stressed.is_empty() {
        return bad("the word and its stressed form must not be empty".to_string());
    }
    let key = strip_marks(word).to_lowercase();
    if !key.chars().all(is_cyrillic_letter) {
        return bad(format!(
            "{word:?} is not a Russian word (Cyrillic letters only)"
        ));
    }
    // Build the marked form from the stressed spelling.
    let mut out = String::new();
    let mut marks = 0usize;
    let mut chars = stressed.chars().peekable();
    let has_explicit = stressed.contains(ACUTE) || stressed.contains('+');
    while let Some(c) = chars.next() {
        if c == '+' {
            match chars.next() {
                Some(v) if is_vowel(v) => {
                    out.push(v);
                    out.push(ACUTE);
                    marks += 1;
                }
                _ => return bad("'+' must stand right before the stressed vowel".to_string()),
            }
        } else if c == ACUTE {
            if !out.chars().last().is_some_and(is_vowel) {
                return bad("the acute mark must follow a vowel".to_string());
            }
            out.push(c);
            marks += 1;
        } else if !has_explicit && is_vowel(c) && c.is_uppercase() {
            out.extend(c.to_lowercase());
            out.push(ACUTE);
            marks += 1;
        } else {
            out.extend(c.to_lowercase());
        }
    }
    if strip_marks(&out).to_lowercase() != key {
        return bad(format!(
            "{stressed:?} is not the word {word:?} with a stress mark"
        ));
    }
    let vowels = key.chars().filter(|c| is_vowel(*c)).count();
    if vowels == 0 {
        return bad("the word has no vowel".to_string());
    }
    if marks != 1 {
        return bad(format!(
            "mark exactly one stressed vowel (e.g. {}), got {marks}",
            example_form(&key)
        ));
    }
    Ok((key, out))
}

fn example_form(word: &str) -> String {
    let mut out = String::new();
    let mut done = false;
    for c in word.chars() {
        out.push(c);
        if !done && is_vowel(c) {
            out.push(ACUTE);
            done = true;
        }
    }
    out
}

/// The text as the RU model will hear it: the project dictionary first, then
/// the automatic pass (`RUAccent` in the worker).
pub fn preview(settings: &Settings, project_dir: &Path, text: &str) -> Result<String> {
    let dict = StressDict::load(project_dir)?;
    let marked = apply_overrides(text, &dict);
    let worker = WorkerClient::spawn(settings, None).map_err(to_vxa)?;
    let reply = worker
        .request("accentuate", serde_json::json!({ "text": marked }), None)
        .map_err(to_vxa)?;
    reply
        .get("text")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| VxaError::failed("worker returned no text".to_string()))
}

/// Replace every dictionary word in `text` by its marked form, keeping the
/// original capitalisation. Whole words only; words that already carry a
/// mark are left as they are.
pub fn apply_overrides(text: &str, dict: &StressDict) -> String {
    if dict.words.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        if !word.contains(ACUTE)
            && let Some(marked) = dict.words.get(&word.to_lowercase())
        {
            out.push_str(&match_case(word, marked));
            word.clear();
            return;
        }
        out.push_str(word);
        word.clear();
    };
    for c in text.chars() {
        if is_word_char(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// Capitalise `marked` like `original` (all caps, Title case or lower).
fn match_case(original: &str, marked: &str) -> String {
    let letters: Vec<char> = original.chars().filter(|c| c.is_alphabetic()).collect();
    let all_upper = letters.len() > 1 && letters.iter().all(|c| c.is_uppercase());
    if all_upper {
        return marked.to_uppercase();
    }
    if letters.first().is_some_and(|c| c.is_uppercase()) {
        let mut it = marked.chars();
        return match it.next() {
            Some(first) => first.to_uppercase().chain(it).collect(),
            None => String::new(),
        };
    }
    marked.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_russian() {
        assert!(is_russian("Часовщик медленно закрыл дверь."));
        assert!(!is_russian("The clockmaker closed the door."));
        assert!(!is_russian("Привет"));
        assert!(is_russian("Он сказал: «hello» и ушёл домой."));
    }

    #[test]
    fn entry_notations() {
        let want = ("замок".to_string(), "замо\u{301}к".to_string());
        assert_eq!(normalise_entry("замок", "замо\u{301}к").unwrap(), want);
        assert_eq!(normalise_entry("Замок", "зам+ок").unwrap(), want);
        assert_eq!(normalise_entry("замок", "замОк").unwrap(), want);
        assert_eq!(
            normalise_entry("замок", "за\u{301}мок").unwrap().1,
            "за\u{301}мок"
        );
    }

    #[test]
    fn entry_errors() {
        assert!(normalise_entry("замок", "замок").is_err()); // no mark
        assert!(normalise_entry("замок", "зАмОк").is_err()); // two marks
        assert!(normalise_entry("замок", "стол+").is_err());
        assert!(normalise_entry("замок", "мост+ик").is_err()); // other word
        assert!(normalise_entry("lock", "l+ock").is_err());
        assert!(normalise_entry("", "").is_err());
    }

    #[test]
    fn overrides_keep_case_and_whole_words() {
        let mut dict = StressDict::default();
        dict.set("замок", "зам+ок").unwrap();
        dict.set("замка", "замк+а").unwrap();
        let text = "Замок стоял. ЗАМОК! Замка нет; замоки и замокнуть.";
        let out = apply_overrides(text, &dict);
        assert_eq!(
            out,
            "Замо\u{301}к стоял. ЗАМО\u{301}К! Замка\u{301} нет; замоки и замокнуть."
        );
    }

    #[test]
    fn marked_words_are_left_alone() {
        let mut dict = StressDict::default();
        dict.set("замок", "зам+ок").unwrap();
        let text = "за\u{301}мок";
        assert_eq!(apply_overrides(text, &dict), text);
    }

    #[test]
    fn dict_roundtrip_and_digest() {
        let dir = tempfile::tempdir().unwrap();
        let mut dict = StressDict::load(dir.path()).unwrap();
        assert!(dict.words.is_empty());
        let empty = dict.digest();
        dict.set("замок", "замОк").unwrap();
        dict.save(dir.path()).unwrap();
        let again = StressDict::load(dir.path()).unwrap();
        assert_eq!(again, dict);
        assert_ne!(again.digest(), empty);
        let mut again = again;
        assert!(again.remove("Замок"));
        assert!(!again.remove("замок"));
        again.save(dir.path()).unwrap();
        assert!(!StressDict::path(dir.path()).exists());
    }
}
