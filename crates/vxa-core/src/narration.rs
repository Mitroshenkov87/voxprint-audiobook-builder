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
use crate::stress::{self, StressDict};
use crate::tts_model::{self, Resolved};
use crate::voices::{self, Voice};
use crate::worker::{WorkerClient, to_vxa};

/// How a text is spoken: which checkpoint, stress marks, pace.
#[derive(Clone, Debug)]
pub struct Tts {
    /// MDL id of the checkpoint the worker loads.
    pub model_id: String,
    /// Run the automatic stress pass (RU model only).
    pub stress: bool,
    /// Speaking pace, 1.0 = as generated.
    pub pace: f64,
    /// Sampling seed of this run (set before every chunk).
    pub seed: u64,
    /// The seed comes from the `seed` setting, not a fresh random one.
    pub seed_fixed: bool,
    /// Tempo mode (`unhurried`, `thoughtful`, `standard`): the voice's own
    /// slower or faster reading plus the mode's pause set.
    pub tempo: String,
    /// Fine tempo adjustment, percent (minus = slower).
    pub tempo_fine: i32,
    /// Multiplier for every pause (mode and fine adjustment).
    pub pause_scale: f64,
}

/// A random seed for one run (a std hasher is randomly keyed per process).
fn random_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    hasher.finish() % 4_294_967_296
}

impl Tts {
    pub fn new(resolved: &Resolved, settings: &Settings) -> Tts {
        let fixed = settings.fixed_seed();
        Tts {
            model_id: resolved.model_id.clone(),
            stress: resolved.stress,
            pace: settings.pace_value(),
            seed: fixed.unwrap_or_else(random_seed),
            seed_fixed: fixed.is_some(),
            tempo: settings.tempo_mode().to_string(),
            tempo_fine: settings.tempo_fine_value(),
            pause_scale: settings.pause_scale(),
        }
    }

    /// What makes a cached chunk reusable. A random seed is left out so an
    /// interrupted run can resume; a fixed seed changes the voice take, so it counts.
    fn cache_key(&self) -> String {
        let seed = if self.seed_fixed {
            self.seed.to_string()
        } else {
            String::new()
        };
        format!(
            "{}|{}|{:.3}|{seed}|{}|{}",
            self.model_id, self.stress, self.pace, self.tempo, self.tempo_fine
        )
    }
}

/// Characters per chunk: the preset's, unless `advanced.chunk_chars` is set
/// (then exactly that); the RU model gets [`tts_model::RU_CHUNK_CHARS`] at most.
fn chunk_limit(settings: &Settings, preset: &Preset, tts: &Tts) -> usize {
    if tts.model_id == tts_model::RU_MODEL && !settings.advanced.contains_key("chunk_chars") {
        preset.chunk_chars.min(tts_model::RU_CHUNK_CHARS)
    } else {
        preset.chunk_chars
    }
}

/// Silence between chunk `i` and `i + 1`, milliseconds: by the punctuation the
/// chunk ends with and the user's sentence and paragraph settings, scaled by
/// the tempo's pause set and divided by the pace (a faster read pauses less).
fn join_pauses(chunks: &[chunking::Chunk], settings: &Settings, tts: &Tts) -> Vec<u32> {
    let (sentence, paragraph) = (settings.sentence_pause_ms(), settings.paragraph_pause_ms());
    let scale = tts.pause_scale / tts.pace;
    chunks
        .iter()
        .map(|c| (f64::from(c.pause_after.ms(sentence, paragraph)) * scale).round() as u32)
        .collect()
}

/// What a narrate action produced.
#[derive(Clone, Debug)]
pub struct Narrated {
    pub out: PathBuf,
    pub chunks: usize,
    pub cached: usize,
    pub seconds: f64,
    /// MDL id of the checkpoint that narrated.
    pub model_id: String,
    /// Stress marks were inserted (Russian model).
    pub stressed: bool,
    /// Sampling seed of this run (random unless the `seed` setting is a number).
    pub seed: u64,
    /// Text language the worker was told (`ru`, `en`, ...).
    pub language: String,
    /// Tempo mode of this run.
    pub tempo: String,
}

/// Who speaks and how: the voice, the sampling preset and the text language.
pub struct Speaker<'a> {
    pub voice: &'a Voice,
    pub preset: &'a Preset,
    pub language: &'a str,
}

/// One worker `synthesize` call writing `out`.
pub fn synthesize_to(
    worker: &WorkerClient,
    speaker: &Speaker,
    text: &str,
    out: &Path,
    tts: &Tts,
    sink: &mut dyn Sink,
) -> Result<()> {
    let Speaker {
        voice,
        preset,
        language,
    } = *speaker;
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
        "tts_model_id": tts.model_id,
        "stress": tts.stress,
        "pace": tts.pace,
        "seed": tts.seed,
        "tempo": tts.tempo,
        "tempo_fine": tts.tempo_fine,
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

/// What `narrate sample` should say and how.
pub struct SampleRequest<'a> {
    pub voice_id: &'a str,
    pub text: &'a str,
    pub out: &'a Path,
    pub preset: Option<&'a str>,
    pub model: Option<&'a str>,
    /// Text language (`ru`, `en`, ...); `None` = detected from the text.
    pub language: Option<&'a str>,
    /// Tempo mode for this sample; `None` = the `tempo` setting.
    pub tempo: Option<&'a str>,
}

/// `narrate sample`: chunk, synthesize and join a short text. The text
/// language comes from the text (or `language`), never from the voice.
pub fn narrate_sample(
    settings: &Settings,
    request: &SampleRequest,
    sink: &mut dyn Sink,
) -> Result<Narrated> {
    let SampleRequest {
        voice_id,
        text,
        out,
        preset: preset_name,
        model: model_choice,
        language: language_override,
        tempo: tempo_override,
    } = *request;
    let mut tempo_settings;
    let settings = match tempo_override.filter(|t| !t.trim().is_empty()) {
        Some(mode) => {
            crate::settings::validate("tempo", mode)?;
            tempo_settings = settings.clone();
            tempo_settings.tempo = mode.trim().to_ascii_lowercase();
            &tempo_settings
        }
        None => settings,
    };
    if text.trim().is_empty() {
        return Err(VxaError::usage("text must not be empty".to_string()));
    }
    let voice = voices::get(voice_id)?;
    let declared = language_override
        .filter(|l| !l.trim().is_empty())
        .unwrap_or(&settings.language);
    let language = match language_override.filter(|l| !l.trim().is_empty()) {
        Some(forced) => forced.trim().to_lowercase(),
        None => tts_model::text_language(declared, text),
    };
    let resolved = tts_model::resolve(model_choice, settings, declared, text, false)?;
    if !resolved.note.is_empty() {
        sink.progress("note", None, &resolved.note);
    }
    let tts = Tts::new(&resolved, settings);
    let preset = presets::resolved(preset_name.unwrap_or(&settings.preset), settings)?;
    let chunks = chunking::chunk_paragraphs(text, chunk_limit(settings, &preset, &tts));
    let worker = WorkerClient::spawn(settings, None).map_err(to_vxa)?;
    let speaker = Speaker {
        voice: &voice,
        preset: &preset,
        language: &language,
    };
    // The same chunking, silence trimming and punctuation pauses as a chapter.
    let dir = crate::jobs::sample_dir();
    let rendered = (|| {
        let mut paths = Vec::with_capacity(chunks.len());
        for (i, chunk) in chunks.iter().enumerate() {
            sink.progress(
                "narrate",
                Some(i as f64 / chunks.len() as f64),
                &format!("chunk {}/{}", i + 1, chunks.len()),
            );
            let path = dir.join(format!("sample-{:03}.wav", i + 1));
            synthesize_to(&worker, &speaker, &chunk.text, &path, &tts, sink)?;
            paths.push(path);
        }
        let pauses = join_pauses(&chunks, settings, &tts);
        if audio::is_flac(out) {
            // The file name asks for FLAC: join into a scratch WAV, then encode (never a WAV with a .flac name).
            let joined = dir.join("sample-joined.wav");
            audio::join_chunks(&paths, &joined, &pauses)?;
            audio::encode_flac(&joined, out)
        } else {
            audio::join_chunks(&paths, out, &pauses)
        }
    })();
    let _ = crate::jobs::finish(&dir);
    rendered?;
    let seconds = audio::wav_seconds(out)?;
    Ok(Narrated {
        out: out.to_path_buf(),
        chunks: chunks.len(),
        cached: 0,
        seconds,
        model_id: tts.model_id.clone(),
        stressed: tts.stress,
        seed: tts.seed,
        language,
        tempo: tts.tempo.clone(),
    })
}

/// `narrate chapter`: chunk, synthesize missing chunks (resume via the
/// content-hash cache), then join them with silence trimmed and the pauses
/// the punctuation and the pause settings ask for.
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
    let declined = project.ru_offer_declined;
    let text = std::fs::read_to_string(project.dir.join(&chapter.text_file))
        .map_err(|e| VxaError::failed(format!("cannot read {}: {e}", chapter.text_file)))?;
    let sample: String = text.chars().take(5000).collect();
    let resolved = tts_model::resolve(
        project.tts_model.as_deref(),
        settings,
        &project.language,
        &sample,
        declined,
    )?;
    if !resolved.note.is_empty() {
        sink.progress("note", None, &resolved.note);
    }
    let language = tts_model::text_language(&project.language, &sample);
    let tts = Tts::new(&resolved, settings);
    let chunks = chunking::chunk_paragraphs(&text, chunk_limit(settings, &preset, &tts));
    if chunks.is_empty() {
        return Err(VxaError::failed(format!(
            "chapter {n} has no text to narrate"
        )));
    }
    let dict = StressDict::load(&project.dir)?;
    let dict_digest = if tts.stress {
        dict.digest()
    } else {
        String::new()
    };
    let pauses = join_pauses(&chunks, settings, &tts);

    // Chunks are intermediate files: they live in the app's job cache (the
    // resume cache of this chapter), never in the project folder.
    let chunks_dir = crate::jobs::narration_dir(&project.dir, n);
    std::fs::create_dir_all(&chunks_dir)?;

    let total = chunks.len();
    let mut paths = Vec::with_capacity(total);
    let mut cached = 0usize;
    for (i, chunk) in chunks.iter().enumerate() {
        let chunk_text = &chunk.text;
        if cancel.load(Ordering::SeqCst) {
            return Err(VxaError::Cancelled);
        }
        let hash = chunk_hash(
            chunk_text,
            &voice_id,
            &preset,
            &format!("{}|{dict_digest}", tts.cache_key()),
        );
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
            let spoken = if tts.stress {
                stress::apply_overrides(chunk_text, &dict)
            } else {
                chunk_text.clone()
            };
            synthesize_to(
                worker,
                &Speaker {
                    voice: &voice,
                    preset: &preset,
                    language: &language,
                },
                &spoken,
                &path,
                &tts,
                sink,
            )?;
        }
        paths.push(path);
    }

    // The chapter is joined into a scratch WAV in the job cache, then stored
    // in the project as lossless FLAC (native encoder; about half the size).
    // Should the encoder refuse the audio, the WAV is kept instead.
    let joined = chunks_dir.join(format!("chapter-{n:03}-joined.wav"));
    audio::join_chunks(&paths, &joined, &pauses)?;
    let seconds = audio::wav_seconds(&joined)?;
    std::fs::create_dir_all(project.audio_dir())?;
    let flac = project.audio_dir().join(format!("chapter-{n:03}.flac"));
    let wav = project.audio_dir().join(format!("chapter-{n:03}.wav"));
    let (out, rel) = if audio::encode_flac(&joined, &flac).is_ok() {
        let _ = std::fs::remove_file(&wav);
        (flac, format!("audio/chapter-{n:03}.flac"))
    } else {
        let _ = std::fs::remove_file(&flac);
        std::fs::copy(&joined, &wav)?;
        (wav, format!("audio/chapter-{n:03}.wav"))
    };

    let chapter = &mut project.chapters[n as usize - 1];
    chapter.audio = Some(rel);
    chapter.exported = false;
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
        model_id: tts.model_id.clone(),
        stressed: tts.stress,
        seed: tts.seed,
        language,
        tempo: tts.tempo.clone(),
    })
}

/// Delete chapter `n`'s chunk WAVs from a project's legacy `audio/chunks`
/// folder, and the folder itself once empty.
fn remove_legacy_chunks(dir: &Path, n: u32) {
    let prefix = format!("chapter-{n:03}-");
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(std::result::Result::ok) {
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

/// Content hash for the chunk cache: text + voice + preset values + model,
/// stress and pace (`extra`).
fn chunk_hash(text: &str, voice_id: &str, preset: &Preset, extra: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    hasher.update([0]);
    hasher.update(voice_id.as_bytes());
    hasher.update([0]);
    hasher.update(serde_json::to_string(preset).unwrap_or_default().as_bytes());
    hasher.update([0]);
    hasher.update(extra.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(16);
    for byte in digest.iter().take(8) {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// A number of seconds rounded to hundredths, for result JSON.
pub fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Extra data shared by narrate outcomes.
pub fn narrated_json(n: &Narrated) -> Value {
    json!({
        "out": n.out,
        "chunks": n.chunks,
        "cached": n.cached,
        "seconds": round2(n.seconds),
        "model": n.model_id,
        "stress": n.stressed,
        "seed": n.seed,
        "language": n.language,
        "tempo": n.tempo,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable_and_distinct() {
        let preset = presets::named("balanced").unwrap();
        let a = chunk_hash("Привет.", "seremet", &preset, "");
        let b = chunk_hash("Привет.", "seremet", &preset, "");
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
        assert_ne!(a, chunk_hash("Привет!", "seremet", &preset, ""));
        assert_ne!(a, chunk_hash("Привет.", "chulsky", &preset, ""));
        let best = presets::named("best").unwrap();
        assert_ne!(a, chunk_hash("Привет.", "seremet", &best, ""));
        assert_ne!(
            a,
            chunk_hash("Привет.", "seremet", &preset, "ru|true|1.000")
        );
    }
}
