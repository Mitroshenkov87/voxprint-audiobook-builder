//! Voice recordings for training: the bundled reading scripts and what the
//! user may pick (one long file, several files, or a folder).
//!
//! The worker op `prepare_recording` cuts the recording into clips matched to
//! the script lines and checks it (level, noise, missing lines, the three tempo
//! blocks). A folder that already holds clips (`*.wav` + `*.txt`, or a
//! `clips/` subfolder) is used as it is.

use std::path::{Path, PathBuf};

use crate::error::{Result, VxaError};

/// The reading script for `language` (`ru` or `en`; anything else gets English).
pub fn script_text(language: &str) -> &'static str {
    if language.trim().eq_ignore_ascii_case("ru") {
        include_str!("../../../docs/recording-scripts/Voxprint-RecordingScript-ru.txt")
    } else {
        include_str!("../../../docs/recording-scripts/Voxprint-RecordingScript-en.txt")
    }
}

/// Audio file extensions the app accepts as a recording.
pub const AUDIO_EXT: &[&str] = &[
    "wav", "flac", "mp3", "ogg", "m4a", "aac", "opus", "wma", "aiff", "aif",
];

fn ext_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// True for a file with an audio extension.
pub fn is_audio(path: &Path) -> bool {
    path.is_file() && AUDIO_EXT.contains(&ext_of(path).as_str())
}

/// What the user picked, sorted out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// A folder of ready clips (`*.wav` with matching `*.txt`): train on it as it is.
    Clips(PathBuf),
    /// Recordings to cut, in reading order.
    Recordings(Vec<PathBuf>),
}

fn has_clips(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|rd| {
        rd.flatten().any(|e| {
            let p = e.path();
            ext_of(&p) == "wav" && p.with_extension("txt").is_file()
        })
    })
}

fn audio_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| is_audio(p))
                .collect()
        })
        .unwrap_or_default();
    files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    files
}

/// Sort out the picked paths: files are recordings in the given order (sorted
/// by name when several were picked at once); a folder is ready clips when it
/// (or its `clips/` subfolder) has `*.wav` + `*.txt` pairs, else its audio files.
pub fn resolve(picked: &[PathBuf]) -> Result<Picked> {
    if picked.is_empty() {
        return Err(VxaError::usage("choose your recording first"));
    }
    if let [dir] = picked
        && dir.is_dir()
    {
        for cand in [dir.join("clips"), dir.clone()] {
            if cand.is_dir() && has_clips(&cand) {
                return Ok(Picked::Clips(cand));
            }
        }
        let files = audio_in(dir);
        if files.is_empty() {
            return Err(VxaError::usage(format!(
                "there is no recording in {}",
                dir.display()
            )));
        }
        return Ok(Picked::Recordings(files));
    }
    let mut files = Vec::new();
    for p in picked {
        if p.is_dir() {
            files.extend(audio_in(p));
        } else if is_audio(p) {
            files.push(p.clone());
        } else {
            return Err(VxaError::usage(format!(
                "{} is not a sound file the app can read",
                p.display()
            )));
        }
    }
    if files.is_empty() {
        return Err(VxaError::usage("choose your recording first"));
    }
    Ok(Picked::Recordings(files))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_are_bundled() {
        assert!(script_text("ru").contains("БЛОК"));
        assert!(script_text("en").contains("BLOCK"));
        assert!(script_text("de").contains("BLOCK"));
    }

    #[test]
    fn resolve_files_folders_and_clips() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::write(d.join("b.wav"), b"x").unwrap();
        std::fs::write(d.join("a.mp3"), b"x").unwrap();
        std::fs::write(d.join("notes.pdf"), b"x").unwrap();
        assert_eq!(
            resolve(&[d.to_path_buf()]).unwrap(),
            Picked::Recordings(vec![d.join("a.mp3"), d.join("b.wav")])
        );
        assert_eq!(
            resolve(&[d.join("b.wav"), d.join("a.mp3")]).unwrap(),
            Picked::Recordings(vec![d.join("b.wav"), d.join("a.mp3")])
        );
        assert!(resolve(&[d.join("notes.pdf")]).is_err());
        assert!(resolve(&[]).is_err());
        let clips = d.join("clips");
        std::fs::create_dir(&clips).unwrap();
        std::fs::write(clips.join("c1.wav"), b"x").unwrap();
        std::fs::write(clips.join("c1.txt"), b"hi").unwrap();
        assert_eq!(
            resolve(&[d.to_path_buf()]).unwrap(),
            Picked::Clips(clips.clone())
        );
        assert_eq!(
            resolve(std::slice::from_ref(&clips)).unwrap(),
            Picked::Clips(clips)
        );
    }
}
