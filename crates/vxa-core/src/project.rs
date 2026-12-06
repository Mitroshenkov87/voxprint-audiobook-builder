//! Chapter model and project on-disk layout.
//!
//! A project dir holds `project.json`, `text/` (chapter texts) and `audio/`
//! (chapter WAVs; chunk files live in the app's job cache, see `jobs`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Result, VxaError};

/// One chapter row in `project.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chapter {
    pub index: u32,
    pub title: String,
    /// Relative path of the chapter text (e.g. `text/chapter-001.txt`).
    pub text_file: String,
    /// Relative path of the rendered audio (e.g. `audio/chapter-001.flac`;
    /// projects from older builds hold `.wav`).
    #[serde(default)]
    pub audio: Option<String>,
    /// The book was exported and the working audio was deleted (narrate the
    /// chapter again to export it again).
    #[serde(default, skip_serializing_if = "is_false")]
    pub exported: bool,
}

/// In-memory project; `dir` is skipped on serialization.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub schema: u32,
    pub title: String,
    pub language: String,
    #[serde(default)]
    pub voice: Option<String>,
    #[serde(default = "default_preset")]
    pub preset: String,
    #[serde(default)]
    pub source: Option<String>,
    /// Per-book TTS model choice: `auto`, `base` or `ru`; absent = follow the
    /// `tts_model` setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts_model: Option<String>,
    /// The owner chose "Don't ask again" for the Russian-model download offer.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ru_offer_declined: bool,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(skip)]
    pub dir: PathBuf,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn default_preset() -> String {
    "balanced".to_string()
}

impl Project {
    /// Create a new project at `dir`. Fails when `project.json` already exists.
    pub fn create(dir: &Path, title: &str, language: &str) -> Result<Project> {
        // Absolute, so paths handed to the worker (another cwd) stay valid.
        let dir = std::path::absolute(dir)?;
        if dir.join("project.json").exists() {
            return Err(VxaError::failed(format!(
                "a project already exists in {}",
                dir.display()
            )));
        }
        std::fs::create_dir_all(dir.join("text"))?;
        std::fs::create_dir_all(dir.join("audio"))?;
        let project = Project {
            schema: 1,
            title: title.to_string(),
            language: language.to_string(),
            voice: None,
            preset: default_preset(),
            source: None,
            tts_model: None,
            ru_offer_declined: false,
            chapters: Vec::new(),
            dir,
        };
        project.save()?;
        Ok(project)
    }

    /// Open an existing project dir.
    pub fn open(dir: &Path) -> Result<Project> {
        let file = dir.join("project.json");
        let text = std::fs::read_to_string(&file).map_err(|_| {
            VxaError::usage(format!(
                "there is no book in {} (choose the folder of a book you started)",
                dir.display()
            ))
        })?;
        let mut project: Project = serde_json::from_str(&text)
            .map_err(|e| VxaError::failed(format!("corrupt {}: {e}", file.display())))?;
        project.dir = std::path::absolute(dir)?;
        Ok(project)
    }

    /// Write `project.json` (pretty, atomic via tmp + rename).
    pub fn save(&self) -> Result<()> {
        let file = self.dir.join("project.json");
        let tmp = self.dir.join("project.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, &file)?;
        Ok(())
    }

    pub fn text_dir(&self) -> PathBuf {
        self.dir.join("text")
    }

    pub fn audio_dir(&self) -> PathBuf {
        self.dir.join("audio")
    }

    pub fn chunks_dir(&self) -> PathBuf {
        self.audio_dir().join("chunks")
    }

    /// Look up a chapter by its 1-based number.
    pub fn chapter(&self, n: u32) -> Result<&Chapter> {
        if n == 0 || n as usize > self.chapters.len() {
            return Err(VxaError::usage(format!(
                "chapter {n} not found (project has {} chapters)",
                self.chapters.len()
            )));
        }
        Ok(&self.chapters[n as usize - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_open_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("book");
        let project = Project::create(&dir, "Book", "ru").unwrap();
        assert_eq!(project.schema, 1);
        assert!(dir.join("text").is_dir());
        assert!(dir.join("audio").is_dir());
        assert!(
            !dir.join("audio").join("chunks").exists(),
            "chunks live in the job cache"
        );
        let opened = Project::open(&dir).unwrap();
        assert_eq!(opened.title, "Book");
        assert_eq!(opened.language, "ru");
        assert_eq!(opened.preset, "balanced");
        assert!(opened.voice.is_none());
        assert!(opened.chapters.is_empty());
    }

    #[test]
    fn create_fails_when_project_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("book");
        Project::create(&dir, "Book", "ru").unwrap();
        let err = Project::create(&dir, "Other", "ru").unwrap_err();
        assert_eq!(err.code(), 2);
    }

    #[test]
    fn open_non_project_is_usage_error() {
        let tmp = tempfile::tempdir().unwrap();
        let err = Project::open(tmp.path()).unwrap_err();
        assert_eq!(err.code(), 1);
    }
}
