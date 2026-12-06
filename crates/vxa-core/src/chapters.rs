//! Chapter splitting: auto / heading / size modes, writing `text/chapter-NNN.txt`.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::chunking;
use crate::error::{Result, VxaError};
use crate::project::{Chapter, Project};

/// Fallback size-split limit in auto mode when no headings are found.
pub const AUTO_SIZE_LIMIT: usize = 50_000;
/// Default `--max-chars` for size mode.
pub const DEFAULT_MAX_CHARS: usize = 20_000;

static HEADING_RE: LazyLock<Regex> = LazyLock::new(|| {
    // Numbers (`Глава 1`, `Chapter IV`) or spelled ordinals as Russian books usually print them
    // (`Глава первая`, `Часть двадцать третья`, `Chapter One`).
    Regex::new(concat!(
        r"(?i)^\s*(chapter|глава|часть|part)\s+(?:[\dIVXLCDMivxlcdm]+\b|",
        r"(?:(?:двадцать|тридцать|сорок|пятьдесят)\s+)?",
        r"(?:перв|втор|трет|четв[её]рт|пят|шест|седьм|восьм|девят|десят|одиннадцат|двенадцат|",
        r"тринадцат|четырнадцат|пятнадцат|шестнадцат|семнадцат|восемнадцат|девятнадцат|двадцат|",
        r"тридцат|сороков|пятидесят)(?:ая|ья)\s*\.?\s*$|",
        r"(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b)"
    ))
    .unwrap()
});
static MARKDOWN_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}\s+\S").unwrap());
static SEPARATOR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\*\*\*\s*$").unwrap());

/// Split mode selected on the CLI/UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitMode {
    Auto,
    Heading,
    Size { max_chars: usize },
}

/// A chapter boundary hint produced by text import (`text/hints.json`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChapterHint {
    pub title: String,
    /// Byte offset into `text/source.txt`.
    pub offset: usize,
}

/// Split `project`'s source text into chapters, write the chapter files and
/// update `project.json`. Returns the new chapter list.
pub fn split(project: &mut Project, mode: SplitMode) -> Result<Vec<Chapter>> {
    let source_path = project.text_dir().join("source.txt");
    let text = std::fs::read_to_string(&source_path).map_err(|_| {
        VxaError::usage(format!(
            "no imported text in {} (run text import first)",
            project.dir.display()
        ))
    })?;
    let hints = read_hints(project)?;

    let parts: Vec<(String, String)> = match mode {
        SplitMode::Auto => {
            if !hints.is_empty() {
                split_by_hints(&text, &hints)
            } else {
                let by_heading = split_by_headings(&text);
                if has_real_heading(&by_heading) {
                    by_heading
                } else if text.chars().count() > AUTO_SIZE_LIMIT {
                    split_by_size(&text, AUTO_SIZE_LIMIT)
                } else {
                    vec![("Chapter 1".to_string(), text.trim().to_string())]
                }
            }
        }
        SplitMode::Heading => {
            let by_heading = split_by_headings(&text);
            if by_heading.is_empty() {
                vec![("Chapter 1".to_string(), text.trim().to_string())]
            } else {
                by_heading
            }
        }
        SplitMode::Size { max_chars } => {
            if max_chars == 0 {
                return Err(VxaError::usage("--max-chars must be at least 1"));
            }
            split_by_size(&text, max_chars)
        }
    };

    if parts.is_empty() || parts.iter().all(|(_, body)| body.trim().is_empty()) {
        return Err(VxaError::failed("source text is empty; nothing to split"));
    }

    // Remove chapter files from a previous split.
    if let Ok(entries) = std::fs::read_dir(project.text_dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("chapter-") && name.ends_with(".txt") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    let mut chapters = Vec::new();
    for (i, (title, body)) in parts.iter().enumerate() {
        let index = i as u32 + 1;
        let text_file = format!("text/chapter-{index:03}.txt");
        std::fs::write(project.dir.join(&text_file), body.trim())?;
        chapters.push(Chapter {
            index,
            title: if title.is_empty() {
                format!("Chapter {index}")
            } else {
                title.clone()
            },
            text_file,
            audio: None,
            exported: false,
        });
    }
    project.chapters = chapters.clone();
    project.save()?;
    Ok(chapters)
}

/// Read `text/hints.json` (empty when missing).
pub fn read_hints(project: &Project) -> Result<Vec<ChapterHint>> {
    let path = project.text_dir().join("hints.json");
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| VxaError::failed(format!("corrupt {}: {e}", path.display()))),
        Err(_) => Ok(Vec::new()),
    }
}

/// Write `text/hints.json`.
pub fn write_hints(project: &Project, hints: &[ChapterHint]) -> Result<()> {
    std::fs::create_dir_all(project.text_dir())?;
    std::fs::write(
        project.text_dir().join("hints.json"),
        serde_json::to_string_pretty(hints)?,
    )?;
    Ok(())
}

/// True when the split found at least one real heading (not a single
/// untitled fallback part).
fn has_real_heading(parts: &[(String, String)]) -> bool {
    parts.len() > 1 || parts.first().is_some_and(|(t, _)| !t.is_empty())
}

/// Split at heading lines (`Глава 1`, `Chapter IV`, `Часть 2`, `Part 3`,
/// markdown `# `) and `***` separators. Heading lines stay in the text;
/// separator lines are dropped.
pub fn split_by_headings(text: &str) -> Vec<(String, String)> {
    let mut parts: Vec<(String, String)> = Vec::new();
    let mut title = String::new();
    let mut body = String::new();
    let mut saw_any = false;
    for line in text.split('\n') {
        if SEPARATOR_RE.is_match(line) {
            parts.push((std::mem::take(&mut title), std::mem::take(&mut body)));
            saw_any = true;
            continue;
        }
        if HEADING_RE.is_match(line) || MARKDOWN_RE.is_match(line) {
            parts.push((std::mem::take(&mut title), std::mem::take(&mut body)));
            title = line.trim().trim_start_matches('#').trim().to_string();
            body.push_str(line);
            body.push('\n');
            saw_any = true;
            continue;
        }
        body.push_str(line);
        body.push('\n');
    }
    parts.push((title, body));
    if !saw_any {
        return Vec::new();
    }
    parts
        .into_iter()
        .filter(|(t, b)| !t.is_empty() || !b.trim().is_empty())
        .collect()
}

/// Split at import hints (byte offsets into the text).
pub fn split_by_hints(text: &str, hints: &[ChapterHint]) -> Vec<(String, String)> {
    let mut bounds: Vec<&ChapterHint> = hints.iter().collect();
    bounds.sort_by_key(|h| h.offset);
    let mut parts = Vec::new();
    let first = floor_boundary(text, bounds[0].offset.min(text.len()));
    let preamble = text[..first].trim();
    if !preamble.is_empty() {
        parts.push(("Preface".to_string(), preamble.to_string()));
    }
    for (i, hint) in bounds.iter().enumerate() {
        let start = floor_boundary(text, hint.offset.min(text.len()));
        let end = if i + 1 < bounds.len() {
            floor_boundary(text, bounds[i + 1].offset.min(text.len()))
        } else {
            text.len()
        };
        if end > start {
            parts.push((hint.title.clone(), text[start..end].trim().to_string()));
        }
    }
    parts
}

/// Largest char boundary `<= offset`.
fn floor_boundary(text: &str, mut offset: usize) -> usize {
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Split into chunks of at most `max_chars`, at paragraph boundaries when
/// possible, then at sentence boundaries.
pub fn split_by_size(text: &str, max_chars: usize) -> Vec<(String, String)> {
    let mut parts = Vec::new();
    let mut current = String::new();
    for paragraph in text.split("\n\n") {
        let paragraph = paragraph.trim();
        if paragraph.is_empty() {
            continue;
        }
        if paragraph.chars().count() > max_chars {
            if !current.is_empty() {
                parts.push(std::mem::take(&mut current));
            }
            // Sentence-level packing for the overlong paragraph.
            for piece in chunking::chunk_text(paragraph, max_chars) {
                parts.push(piece);
            }
            continue;
        }
        let added = paragraph.chars().count() + 2;
        if !current.is_empty() && current.chars().count() + added > max_chars {
            parts.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push_str("\n\n");
        }
        current.push_str(paragraph);
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
        .into_iter()
        .enumerate()
        .map(|(i, body)| (format!("Chapter {}", i + 1), body))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;

    #[test]
    fn heading_mode_spelled_ordinals() {
        let text = "Глава первая\nТекст один.\n\nГлава вторая\nТекст два.\n\nГЛАВА ДВАДЦАТЬ ТРЕТЬЯ\nТри.\n\nChapter One\nFour.";
        let parts = split_by_headings(text);
        let titles: Vec<&str> = parts.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Глава первая",
                "Глава вторая",
                "ГЛАВА ДВАДЦАТЬ ТРЕТЬЯ",
                "Chapter One"
            ]
        );
        // A sentence that merely starts with the word is not a heading.
        let plain = split_by_headings("Часть первая книги была скучной, но дальше\nтекст");
        assert!(!has_real_heading(&plain));
    }

    #[test]
    fn heading_mode_russian() {
        let text = "Глава 1\nТекст один.\n\nГлава 2\nТекст два.\n\nГлава 3\nТекст три.";
        let parts = split_by_headings(text);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].0, "Глава 1");
        assert!(parts[0].1.contains("Текст один."));
        assert_eq!(parts[2].0, "Глава 3");
    }

    #[test]
    fn heading_mode_variants() {
        let text = "Chapter IV\nText.\nЧасть 2\nЕщё.\npart 3\nMore.\n# Markdown heading\nBody.";
        let parts = split_by_headings(text);
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[0].0, "Chapter IV");
        assert_eq!(parts[1].0, "Часть 2");
        assert_eq!(parts[2].0, "part 3");
        assert_eq!(parts[3].0, "Markdown heading");
    }

    #[test]
    fn star_separator_splits() {
        let text = "Начало.\n***\nПродолжение.";
        let parts = split_by_headings(text);
        assert_eq!(parts.len(), 2);
        assert!(parts[1].1.contains("Продолжение."));
        assert!(!parts[0].1.contains("***"));
    }

    #[test]
    fn no_headings_returns_empty() {
        assert!(split_by_headings("Просто текст без глав.\nЕщё строка.").is_empty());
    }

    #[test]
    fn size_mode_packs_paragraphs() {
        let text = "один два три.\n\nчетыре пять шесть.\n\nсемь восемь девять.";
        let parts = split_by_size(text, 20);
        assert!(parts.len() >= 2);
        for (_, body) in &parts {
            assert!(body.chars().count() <= 20, "too long: {body:?}");
        }
    }

    #[test]
    fn hints_mode_uses_offsets() {
        let text = "Глава 1\nAAA\n\nГлава 2\nBBB";
        let off = text.find("Глава 2").unwrap();
        let hints = vec![
            ChapterHint {
                title: "Глава 1".into(),
                offset: 0,
            },
            ChapterHint {
                title: "Глава 2".into(),
                offset: off,
            },
        ];
        let parts = split_by_hints(text, &hints);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].0, "Глава 1");
        assert!(parts[1].1.contains("BBB"));
    }

    #[test]
    fn split_writes_files_and_updates_project() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        let mut project = Project::create(&dir, "T", "ru").unwrap();
        std::fs::write(
            dir.join("text").join("source.txt"),
            "Глава 1\nA.\nГлава 2\nB.\nГлава 3\nC.",
        )
        .unwrap();
        let chapters = split(&mut project, SplitMode::Auto).unwrap();
        assert_eq!(chapters.len(), 3);
        assert!(dir.join("text/chapter-001.txt").is_file());
        assert!(dir.join("text/chapter-003.txt").is_file());
        let reopened = Project::open(&dir).unwrap();
        assert_eq!(reopened.chapters.len(), 3);
        assert_eq!(reopened.chapters[1].title, "Глава 2");
    }

    #[test]
    fn auto_without_headings_is_single_chapter() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        let mut project = Project::create(&dir, "T", "ru").unwrap();
        std::fs::write(
            dir.join("text").join("source.txt"),
            "Сплошной текст без заголовков.",
        )
        .unwrap();
        let chapters = split(&mut project, SplitMode::Auto).unwrap();
        assert_eq!(chapters.len(), 1);
    }

    #[test]
    fn auto_huge_text_falls_back_to_size_split() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        let mut project = Project::create(&dir, "T", "ru").unwrap();
        let big = "слово ".repeat(AUTO_SIZE_LIMIT); // 6 * 50000 chars > limit
        std::fs::write(dir.join("text").join("source.txt"), big).unwrap();
        let chapters = split(&mut project, SplitMode::Auto).unwrap();
        assert!(chapters.len() > 1);
    }
}
