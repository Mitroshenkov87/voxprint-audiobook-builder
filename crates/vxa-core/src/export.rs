//! Export: concatenate the chapter audio (FLAC, or WAV in older projects) into
//! WAV or FLAC natively, or MP3 / M4B through ffmpeg. A successful export
//! deletes the working chapter files unless asked to keep them.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::actions::Sink;
use crate::audio;
use crate::error::{Result, VxaError};
use crate::project::Project;

/// Formats the exporter knows.
pub const FORMATS: &[&str] = &["wav", "flac", "mp3", "m4b"];

/// Result of an export.
#[derive(Clone, Debug)]
pub struct Exported {
    pub out: PathBuf,
    pub format: String,
    pub chapters: usize,
    pub seconds: f64,
    /// Working chapter files deleted after the export (0 when kept).
    pub removed: usize,
}

/// `export`: join all chapters into `out` (`wav` and `flac` natively, `mp3` /
/// `m4b` through ffmpeg; `m4b` gets chapter markers). When it succeeds the
/// working chapter files are deleted (`keep_working` keeps them); the
/// chapters are then marked exported and must be narrated again to export again.
pub fn export(
    project_dir: &Path,
    format: &str,
    out: &Path,
    keep_working: bool,
    sink: &mut dyn Sink,
) -> Result<Exported> {
    if !FORMATS.contains(&format) {
        return Err(VxaError::usage(format!(
            "unknown format: {format} (expected one of: {})",
            FORMATS.join(", ")
        )));
    }
    let mut project = Project::open(project_dir)?;
    if project.chapters.is_empty() {
        return Err(VxaError::usage(
            "the project has no chapters (run: chapters split)".to_string(),
        ));
    }

    let mut titles = Vec::new();
    let mut wavs = Vec::new();
    for chapter in &project.chapters {
        let rel = chapter.audio.clone().ok_or_else(|| {
            if chapter.exported {
                VxaError::failed(format!(
                    "chapter {} was exported and its working audio was deleted; narrate it again to export again (run: narrate chapter {})",
                    chapter.index, chapter.index
                ))
            } else {
                VxaError::failed(format!(
                    "chapter {} has no audio yet (run: narrate chapter {})",
                    chapter.index, chapter.index
                ))
            }
        })?;
        let path = project.dir.join(&rel);
        if !path.is_file() {
            return Err(VxaError::failed(format!(
                "chapter {} audio is missing: {}",
                chapter.index,
                path.display()
            )));
        }
        titles.push(chapter.title.clone());
        wavs.push(path);
    }

    sink.progress("export", Some(0.1), "concatenating chapters");
    let seconds_total: f64 = wavs
        .iter()
        .map(|p| audio::wav_seconds(p).unwrap_or(0.0))
        .sum();

    if format == "wav" {
        audio::concat(&wavs, out, 0)?;
    } else if format == "flac" {
        std::fs::create_dir_all(crate::jobs::worker_tmp())?;
        let tmp_wav =
            crate::jobs::worker_tmp().join(format!("vxa-export-{}.wav", std::process::id()));
        let encoded =
            audio::concat(&wavs, &tmp_wav, 0).and_then(|()| audio::encode_flac(&tmp_wav, out));
        let _ = std::fs::remove_file(&tmp_wav);
        encoded?;
    } else {
        let ffmpeg = crate::ffmpeg::find().ok_or_else(|| {
            VxaError::failed(format!(
                "ffmpeg is missing; it is needed for {format} export. On Windows get \"Audio converter (ffmpeg)\" on the Downloads page; elsewhere install ffmpeg. Or save as FLAC or WAV."
            ))
        })?;
        std::fs::create_dir_all(crate::jobs::worker_tmp())?;
        let tmp_wav =
            crate::jobs::worker_tmp().join(format!("vxa-export-{}.wav", std::process::id()));
        let cleanup = |p: &Path| {
            let _ = std::fs::remove_file(p);
        };
        audio::concat(&wavs, &tmp_wav, 0)?;

        let status = match format {
            "mp3" => crate::process::no_window(&mut Command::new(&ffmpeg))
                .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
                .arg(&tmp_wav)
                .args(["-c:a", "libmp3lame", "-q:a", "4"])
                .arg(out)
                .status(),
            "m4b" => {
                let meta = crate::jobs::worker_tmp()
                    .join(format!("vxa-export-{}.ffmeta", std::process::id()));
                std::fs::write(&meta, ffmetadata(&titles, &wavs)?)?;
                let status = crate::process::no_window(&mut Command::new(&ffmpeg))
                    .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
                    .arg(&tmp_wav)
                    .arg("-i")
                    .arg(&meta)
                    .args([
                        "-map_metadata",
                        "1",
                        "-c:a",
                        "aac",
                        "-b:a",
                        "160k",
                        "-f",
                        "ipod",
                    ])
                    .arg(out)
                    .status();
                cleanup(&meta);
                status
            }
            _ => unreachable!("format validated above"),
        };
        cleanup(&tmp_wav);
        let status = status.map_err(|e| VxaError::failed(format!("cannot run ffmpeg: {e}")))?;
        if !status.success() {
            return Err(VxaError::failed(format!(
                "ffmpeg failed with status {status}"
            )));
        }
    }

    let removed = if keep_working {
        0
    } else {
        remove_working_audio(&mut project, &wavs)?
    };
    sink.progress("export", Some(1.0), "done");
    Ok(Exported {
        out: out.to_path_buf(),
        format: format.to_string(),
        chapters: wavs.len(),
        seconds: seconds_total,
        removed,
    })
}

/// Delete the working chapter files after a successful export and mark the
/// chapters exported. Returns how many files were deleted.
fn remove_working_audio(project: &mut Project, files: &[PathBuf]) -> Result<usize> {
    let mut removed = 0;
    for path in files {
        if std::fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    for chapter in &mut project.chapters {
        chapter.audio = None;
        chapter.exported = true;
    }
    project.save()?;
    Ok(removed)
}

/// ffmetadata chapter list from per-chapter WAV durations.
fn ffmetadata(titles: &[String], wavs: &[PathBuf]) -> Result<String> {
    let mut out = String::from(";FFMETADATA1\n");
    let mut cursor_ms = 0u64;
    for (title, path) in titles.iter().zip(wavs) {
        let seconds = audio::wav_seconds(path)?;
        let start = cursor_ms;
        let end = start + (seconds * 1000.0).round() as u64;
        out.push_str("[CHAPTER]\nTIMEBASE=1/1000\n");
        out.push_str(&format!(
            "START={start}\nEND={end}\ntitle={}\n",
            escape_ffmeta(title)
        ));
        cursor_ms = end;
    }
    Ok(out)
}

/// Escape the characters ffmetadata treats specially.
fn escape_ffmeta(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' | '=' | ';' | '#' | '\n' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmeta_escapes_specials() {
        assert_eq!(escape_ffmeta("a=b;c#d\\e"), "a\\=b\\;c\\#d\\\\e");
        assert_eq!(escape_ffmeta("Глава 1"), "Глава 1");
    }
}
