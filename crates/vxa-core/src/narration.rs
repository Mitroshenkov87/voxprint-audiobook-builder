//! Narration: synthesize samples, chapters and whole books through the worker.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::actions::Sink;
use crate::audio;
use crate::chunking;
use crate::error::{Result, VxaError};
use crate::presets::{self, Preset};
use crate::project::Project;
use crate::settings::Settings;
use crate::voices::{self, Voice};
use crate::worker::{WorkerClient, to_vxa};

/// Silence inserted between chunks of one chapter.
pub const CHUNK_GAP_MS: u32 = 300;

/// What a narrate action produced.
#[derive(Clone, Debug)]
pub struct Narrated {
    pub out: PathBuf,
    pub chunks: usize,
    pub cached: usize,
    pub seconds: f64,
}

/// One worker `synthesize` call writing `out`.
pub fn synthesize_to(
    worker: &WorkerClient,
    voice: &Voice,
    preset: &Preset,
    language: &str,
    text: &str,
    out: &Path,
    sink: &mut dyn Sink,
) -> Result<()> {
    // The worker runs in its own folder: always hand it an absolute path.
    let out = &std::path::absolute(out)?;
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let params = json!({
        "text": text,
        "voice": serde_json::to_value(voice)?,
        "preset": serde_json::to_value(preset)?,
        "out": out,
        "language": language,
    });
    let mut forward = |stage: &str, fraction: Option<f64>, message: &str| {
        sink.progress(stage, fraction, message);
    };
    worker
        .request("synthesize", params, Some(&mut forward))
        .map_err(to_vxa)?;
    if !out.is_file() {
        return Err(VxaError::failed(format!(
            "worker did not produce {}",
            out.display()
        )));
    }
    Ok(())
}

/// `narrate sample`: one synthesize call.
pub fn narrate_sample(
    settings: &Settings,
    voice_id: &str,
    text: &str,
    out: &Path,
    preset_name: Option<&str>,
    sink: &mut dyn Sink,
) -> Result<Narrated> {
    if text.trim().is_empty() {
        return Err(VxaError::usage("text must not be empty".to_string()));
    }
    let voice = voices::get(voice_id)?;
    let preset = presets::resolved(preset_name.unwrap_or(&settings.preset), settings)?;
    let worker = WorkerClient::spawn(settings, None).map_err(to_vxa)?;
    synthesize_to(
        &worker,
        &voice,
        &preset,
        &voice.language.clone(),
        text,
        out,
        sink,
    )?;
    let seconds = audio::wav_seconds(out)?;
    Ok(Narrated {
        out: out.to_path_buf(),
        chunks: 1,
        cached: 0,
        seconds,
    })
}

/// `narrate chapter`: chunk, synthesize missing chunks (resume via the
/// content-hash cache), then concatenate with 300 ms gaps.
pub fn narrate_chapter(
    settings: &Settings,
    project_dir: &Path,
    n: u32,
    sink: &mut dyn Sink,
    cancel: &AtomicBool,
) -> Result<Narrated> {
    let worker = WorkerClient::spawn(settings, None).map_err(to_vxa)?;
    narrate_chapter_with(&worker, settings, project_dir, n, sink, cancel)
}

/// [`narrate_chapter`] on an already-running worker (shared across chapters).
fn narrate_chapter_with(
    worker: &WorkerClient,
    settings: &Settings,
    project_dir: &Path,
    n: u32,
    sink: &mut dyn Sink,
    cancel: &AtomicBool,
) -> Result<Narrated> {
    let mut project = Project::open(project_dir)?;
    let voice_id = project.voice.clone().ok_or_else(|| {
        VxaError::usage("no voice picked for this project (run: voice pick <id>)".to_string())
    })?;
    let voice = voices::get(&voice_id)?;
    let preset = presets::resolved(&project.preset, settings)?;

    let chapter = project.chapter(n)?.clone();
    let text = std::fs::read_to_string(project.dir.join(&chapter.text_file))
        .map_err(|e| VxaError::failed(format!("cannot read {}: {e}", chapter.text_file)))?;
    let chunks = chunking::chunk_text(&text, preset.chunk_chars);
    if chunks.is_empty() {
        return Err(VxaError::failed(format!(
            "chapter {n} has no text to narrate"
        )));
    }

    // Chunks are intermediate files: they live in the app's job cache (the
    // resume cache of this chapter), never in the project folder.
    let chunks_dir = crate::jobs::narration_dir(&project.dir, n);
    std::fs::create_dir_all(&chunks_dir)?;

    let total = chunks.len();
    let mut paths = Vec::with_capacity(total);
    let mut cached = 0usize;
    for (i, chunk_text) in chunks.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(VxaError::Cancelled);
        }
        let hash = chunk_hash(chunk_text, &voice_id, &preset);
        let path = chunks_dir.join(format!("chapter-{n:03}-{:03}-{hash}.wav", i + 1));
        let fraction = Some(i as f64 / total as f64);
        if path.is_file() {
            cached += 1;
            sink.progress(
                "narrate",
                fraction,
                &format!("chunk {}/{total} (cached)", i + 1),
            );
        } else {
            sink.progress("narrate", fraction, &format!("chunk {}/{total}", i + 1));
            synthesize_to(
                worker,
                &voice,
                &preset,
                &project.language,
                chunk_text,
                &path,
                sink,
            )?;
        }
        paths.push(path);
    }

    let out = project.audio_dir().join(format!("chapter-{n:03}.wav"));
    audio::concat(&paths, &out, CHUNK_GAP_MS)?;
    let seconds = audio::wav_seconds(&out)?;

    project.chapters[n as usize - 1].audio = Some(format!("audio/chapter-{n:03}.wav"));
    project.save()?;
    // The chapter is done: its chunks are no longer needed (also those an
    // older build kept in the project's audio/chunks folder).
    let _ = crate::jobs::finish(&chunks_dir);
    remove_legacy_chunks(&project.chunks_dir(), n);

    Ok(Narrated {
        out,
        chunks: total,
        cached,
        seconds,
    })
}

/// Delete chapter `n`'s chunk WAVs from a project's legacy `audio/chunks`
/// folder, and the folder itself once empty.
fn remove_legacy_chunks(dir: &Path, n: u32) {
    let prefix = format!("chapter-{n:03}-");
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(|entry| entry.ok()) {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir); // only succeeds when empty
}

/// `narrate book`: every chapter in order.
pub fn narrate_book(
    settings: &Settings,
    project_dir: &Path,
    sink: &mut dyn Sink,
    cancel: &AtomicBool,
) -> Result<Vec<Narrated>> {
    let project = Project::open(project_dir)?;
    if project.chapters.is_empty() {
        return Err(VxaError::usage(
            "the project has no chapters (run: chapters split)".to_string(),
        ));
    }
    let count = project.chapters.len() as u32;
    let worker = WorkerClient::spawn(settings, None).map_err(to_vxa)?;
    let mut done = Vec::new();
    for n in 1..=count {
        if cancel.load(Ordering::SeqCst) {
            return Err(VxaError::Cancelled);
        }
        sink.progress(
            "narrate",
            Some((n - 1) as f64 / count as f64),
            &format!("chapter {n}/{count}"),
        );
        done.push(narrate_chapter_with(
            &worker,
            settings,
            project_dir,
            n,
            sink,
            cancel,
        )?);
    }
    Ok(done)
}

/// Content hash for the chunk cache: text + voice + preset values.
fn chunk_hash(text: &str, voice_id: &str, preset: &Preset) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    hasher.update([0]);
    hasher.update(voice_id.as_bytes());
    hasher.update([0]);
    hasher.update(serde_json::to_string(preset).unwrap_or_default().as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(16);
    for byte in digest.iter().take(8) {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// Extra data shared by narrate outcomes.
pub fn narrated_json(n: &Narrated) -> Value {
    json!({
        "out": n.out,
        "chunks": n.chunks,
        "cached": n.cached,
        "seconds": (n.seconds * 100.0).round() / 100.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable_and_distinct() {
        let preset = presets::named("balanced").unwrap();
        let a = chunk_hash("Привет.", "levi", &preset);
        let b = chunk_hash("Привет.", "levi", &preset);
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
        assert_ne!(a, chunk_hash("Привет!", "levi", &preset));
        assert_ne!(a, chunk_hash("Привет.", "natan", &preset));
        let best = presets::named("best").unwrap();
        assert_ne!(a, chunk_hash("Привет.", "levi", &best));
    }
}
