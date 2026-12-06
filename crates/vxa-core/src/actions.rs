//! The action registry shared by the CLI and the UI.
//!
//! Every button and every subcommand builds an [`Action`] and calls
//! [`run`]. [`REGISTRY`] lists every action with its CLI path and UI label;
//! `voxprint-audiobook actions` prints it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Map, Value, json};

use crate::chapters::{self, SplitMode};
use crate::error::{Result, VxaError};
use crate::export;
use crate::fsmove;
use crate::mdl;
use crate::models;
use crate::narration;
use crate::paths;
use crate::presets;
use crate::project::Project;
use crate::recording;
use crate::settings::Settings;
use crate::stress::{self, StressDict};
use crate::text_import;
use crate::training::{self, TrainingConfig, TrainingStatus};
use crate::tts_model;
use crate::voices;
use crate::worker::{WorkerClient, to_vxa};

/// Every operation the app can perform. One enum for CLI and UI.
#[derive(Clone, Debug)]
pub enum Action {
    ProjectCreate {
        dir: PathBuf,
        title: Option<String>,
        language: Option<String>,
    },
    ProjectOpen {
        dir: PathBuf,
    },
    ProjectShow {
        dir: PathBuf,
    },
    /// Show or set the book's TTS model choice and its Russian-offer flag.
    ProjectModel {
        dir: PathBuf,
        /// `auto`, `base`, `ru` or `inherit` (follow the setting).
        choice: Option<String>,
        /// Set (`true`) or clear (`false`) "don't ask again for this book".
        declined: Option<bool>,
    },
    StressList {
        dir: PathBuf,
    },
    StressSet {
        dir: PathBuf,
        word: String,
        stressed: String,
    },
    StressRemove {
        dir: PathBuf,
        word: String,
    },
    /// Show a text with stress marks as the RU model will hear it.
    StressPreview {
        dir: PathBuf,
        text: String,
    },
    TextImport {
        dir: PathBuf,
        file: PathBuf,
    },
    ChaptersSplit {
        dir: PathBuf,
        mode: String,
        max_chars: Option<usize>,
    },
    ChaptersList {
        dir: PathBuf,
    },
    VoiceList {
        gender: Option<String>,
        ready_only: bool,
    },
    VoicePick {
        dir: PathBuf,
        id: String,
    },
    VoicePreview {
        id: String,
        text: Option<String>,
        out: Option<PathBuf>,
        /// Text language; empty = detected from the text.
        language: Option<String>,
    },
    VoiceImport {
        path: PathBuf,
        name: Option<String>,
        gender: Option<String>,
        language: Option<String>,
        license: Option<String>,
        /// Copy instead of move: the original stays where it is.
        keep_source: bool,
    },
    VoiceRemove {
        id: String,
    },
    StorageShow,
    StorageClearCache,
    StorageSetModelsDir {
        dir: PathBuf,
        /// Leave the files already downloaded in the old folder instead of
        /// moving them to the new one.
        keep_files: bool,
    },
    NarrateSample {
        voice: String,
        text: String,
        out: PathBuf,
        preset: Option<String>,
        /// `auto`, `base` or `ru`; empty = the `tts_model` setting.
        model: Option<String>,
        /// Text language (`ru`, `en`, ...); empty = detected from the text.
        language: Option<String>,
        /// Tempo mode (`unhurried`, `thoughtful`, `standard`); empty = the `tempo` setting.
        tempo: Option<String>,
    },
    NarrateChapter {
        dir: PathBuf,
        n: u32,
    },
    NarrateBook {
        dir: PathBuf,
    },
    Export {
        dir: PathBuf,
        format: String,
        out: PathBuf,
        /// Keep the working chapter files (they are deleted after a
        /// successful export by default).
        keep_working: bool,
    },
    ModelList,
    ModelNeeds {
        feature: String,
    },
    ModelDownload {
        ids: Vec<String>,
        yes: bool,
    },
    ModelRemove {
        id: String,
    },
    SettingsList,
    SettingsGet {
        key: String,
    },
    SettingsSet {
        key: String,
        value: String,
    },
    PresetList,
    PresetShow {
        name: String,
    },
    TrainingConfig {
        dir: PathBuf,
        dataset: PathBuf,
        voice_name: Option<String>,
        rank: Option<u32>,
        alpha: Option<u32>,
        lr: Option<f64>,
        epochs: Option<u32>,
        batch_size: Option<u32>,
        grad_accum: Option<u32>,
        adapter_scale: Option<f64>,
        gender: Option<String>,
        license: Option<String>,
        speaker: Option<String>,
        source_url: Option<String>,
        /// Voice language (`ru` / `en`); empty: taken from the recording.
        language: Option<String>,
    },
    /// Cut a reading-script recording (one file, several, or a folder) into
    /// training clips and check it.
    TrainingPrepare {
        inputs: Vec<PathBuf>,
        language: String,
        out: Option<PathBuf>,
        /// Write the clips even when the check found a serious problem.
        force: bool,
    },
    TrainingStart {
        dir: PathBuf,
        dry_run: bool,
    },
    TrainingStatus {
        dir: PathBuf,
    },
    WorkerStatus,
    Actions,
}

/// Progress sink used by [`run`]; the CLI prints JSON lines or human text,
/// the UI updates widgets.
pub trait Sink {
    fn progress(&mut self, stage: &str, fraction: Option<f64>, message: &str);
}

/// Final result of an action.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub ok: bool,
    /// Exit code: 0 ok, 1 usage, 2 failed, 3 cancelled.
    pub code: i32,
    pub message: String,
    /// Extra fields merged into the `--json` result line.
    pub data: Map<String, Value>,
}

impl Outcome {
    fn ok(message: impl Into<String>, data: Map<String, Value>) -> Self {
        Outcome {
            ok: true,
            code: 0,
            message: message.into(),
            data,
        }
    }

    fn from_error(e: &VxaError) -> Self {
        Outcome {
            ok: false,
            code: e.code(),
            message: e.to_string(),
            data: Map::new(),
        }
    }
}

/// One row of [`REGISTRY`]: CLI path, UI label, UI panel.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct ActionInfo {
    pub cli: &'static str,
    pub ui_label: &'static str,
    pub ui_panel: &'static str,
}

/// Every action, in CLI order. A test in `vxa-cli` asserts this matches the
/// clap subcommands one to one.
pub static REGISTRY: &[ActionInfo] = &[
    ActionInfo {
        cli: "project create",
        ui_label: "New project",
        ui_panel: "Project",
    },
    ActionInfo {
        cli: "project open",
        ui_label: "Open project",
        ui_panel: "Project",
    },
    ActionInfo {
        cli: "project model",
        ui_label: "Narration model",
        ui_panel: "Book",
    },
    ActionInfo {
        cli: "stress list",
        ui_label: "Stress dictionary",
        ui_panel: "Book",
    },
    ActionInfo {
        cli: "stress set",
        ui_label: "Set stress",
        ui_panel: "Book",
    },
    ActionInfo {
        cli: "stress remove",
        ui_label: "Remove stress",
        ui_panel: "Book",
    },
    ActionInfo {
        cli: "stress preview",
        ui_label: "Preview stress",
        ui_panel: "Book",
    },
    ActionInfo {
        cli: "project show",
        ui_label: "Project details",
        ui_panel: "Project",
    },
    ActionInfo {
        cli: "text import",
        ui_label: "Import text",
        ui_panel: "Text",
    },
    ActionInfo {
        cli: "chapters split",
        ui_label: "Split chapters",
        ui_panel: "Chapters",
    },
    ActionInfo {
        cli: "chapters list",
        ui_label: "List chapters",
        ui_panel: "Chapters",
    },
    ActionInfo {
        cli: "voice list",
        ui_label: "Voice library",
        ui_panel: "Voices",
    },
    ActionInfo {
        cli: "voice pick",
        ui_label: "Pick voice",
        ui_panel: "Voices",
    },
    ActionInfo {
        cli: "voice preview",
        ui_label: "Preview voice",
        ui_panel: "Voices",
    },
    ActionInfo {
        cli: "narrate sample",
        ui_label: "Narrate sample",
        ui_panel: "Narrate",
    },
    ActionInfo {
        cli: "narrate chapter",
        ui_label: "Narrate chapter",
        ui_panel: "Narrate",
    },
    ActionInfo {
        cli: "narrate book",
        ui_label: "Narrate book",
        ui_panel: "Narrate",
    },
    ActionInfo {
        cli: "export",
        ui_label: "Export audiobook",
        ui_panel: "Export",
    },
    ActionInfo {
        cli: "model list",
        ui_label: "Models",
        ui_panel: "Models",
    },
    ActionInfo {
        cli: "model needs",
        ui_label: "Model requirements",
        ui_panel: "Models",
    },
    ActionInfo {
        cli: "model download",
        ui_label: "Download models",
        ui_panel: "Models",
    },
    ActionInfo {
        cli: "model remove",
        ui_label: "Remove model",
        ui_panel: "Models",
    },
    ActionInfo {
        cli: "settings list",
        ui_label: "Settings",
        ui_panel: "Settings",
    },
    ActionInfo {
        cli: "settings get",
        ui_label: "Get setting",
        ui_panel: "Settings",
    },
    ActionInfo {
        cli: "settings set",
        ui_label: "Change setting",
        ui_panel: "Settings",
    },
    ActionInfo {
        cli: "preset list",
        ui_label: "Quality presets",
        ui_panel: "Settings",
    },
    ActionInfo {
        cli: "preset show",
        ui_label: "Preset details",
        ui_panel: "Settings",
    },
    ActionInfo {
        cli: "training prepare",
        ui_label: "Check recording",
        ui_panel: "Training",
    },
    ActionInfo {
        cli: "training config",
        ui_label: "Training setup",
        ui_panel: "Training",
    },
    ActionInfo {
        cli: "training start",
        ui_label: "Start training",
        ui_panel: "Training",
    },
    ActionInfo {
        cli: "training status",
        ui_label: "Training status",
        ui_panel: "Training",
    },
    ActionInfo {
        cli: "worker status",
        ui_label: "Worker status",
        ui_panel: "Worker",
    },
    ActionInfo {
        cli: "voice import",
        ui_label: "Add voice",
        ui_panel: "Voices",
    },
    ActionInfo {
        cli: "voice remove",
        ui_label: "Delete voice",
        ui_panel: "Voices",
    },
    ActionInfo {
        cli: "storage show",
        ui_label: "Storage",
        ui_panel: "Settings",
    },
    ActionInfo {
        cli: "storage clear-cache",
        ui_label: "Clear cache",
        ui_panel: "Settings",
    },
    ActionInfo {
        cli: "storage set-models-dir",
        ui_label: "Change models folder",
        ui_panel: "Settings",
    },
    ActionInfo {
        cli: "actions",
        ui_label: "Action list",
        ui_panel: "Help",
    },
];

/// Run one action. Errors are mapped into the [`Outcome`] codes.
pub fn run(action: &Action, sink: &mut dyn Sink, cancel: &AtomicBool) -> Outcome {
    match run_inner(action, sink, cancel) {
        Ok(outcome) => outcome,
        Err(e) => Outcome::from_error(&e),
    }
}

fn run_inner(action: &Action, sink: &mut dyn Sink, cancel: &AtomicBool) -> Result<Outcome> {
    let settings = Settings::load();
    match action {
        Action::ProjectCreate {
            dir,
            title,
            language,
        } => {
            let title = title
                .clone()
                .or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_else(|| "Untitled".to_string());
            let language = language
                .clone()
                .unwrap_or_else(|| settings.language.clone());
            let project = Project::create(dir, &title, &language)?;
            let mut data = Map::new();
            data.insert("dir".to_string(), json!(dir));
            data.insert("title".to_string(), json!(project.title));
            data.insert("language".to_string(), json!(project.language));
            data.insert("preset".to_string(), json!(project.preset));
            Ok(Outcome::ok(
                format!("created project \"{}\" in {}", project.title, dir.display()),
                data,
            ))
        }
        Action::ProjectOpen { dir } | Action::ProjectShow { dir } => {
            let project = Project::open(dir)?;
            let mut data = serde_json::to_value(&project)?
                .as_object()
                .cloned()
                .unwrap_or_default();
            data.insert("dir".to_string(), json!(dir));
            data.insert("chapters_count".to_string(), json!(project.chapters.len()));
            Ok(Outcome::ok(
                format!(
                    "project \"{}\" ({} chapters, voice: {})",
                    project.title,
                    project.chapters.len(),
                    project.voice.as_deref().unwrap_or("none")
                ),
                data,
            ))
        }
        Action::ProjectModel {
            dir,
            choice,
            declined,
        } => {
            let mut project = Project::open(dir)?;
            if let Some(choice) = choice {
                if choice == "inherit" {
                    project.tts_model = None;
                } else if tts_model::CHOICES.contains(&choice.as_str()) {
                    project.tts_model = Some(choice.clone());
                } else {
                    return Err(VxaError::usage(format!(
                        "invalid model {choice:?} (expected one of: auto, base, ru, inherit)"
                    )));
                }
            }
            if let Some(declined) = declined {
                project.ru_offer_declined = *declined;
            }
            if choice.is_some() || declined.is_some() {
                project.save()?;
            }
            let sample = project_text_sample(&project);
            let resolved = tts_model::resolve(
                project.tts_model.as_deref(),
                &settings,
                &project.language,
                &sample,
                project.ru_offer_declined,
            );
            let mut data = Map::new();
            data.insert("choice".to_string(), json!(project.tts_model));
            data.insert(
                "effective_choice".to_string(),
                json!(tts_model::effective_choice(
                    project.tts_model.as_deref(),
                    &settings
                )),
            );
            data.insert(
                "offer_declined".to_string(),
                json!(project.ru_offer_declined),
            );
            data.insert("ru_installed".to_string(), json!(tts_model::ru_installed()));
            let message = match &resolved {
                Ok(r) => {
                    data.insert("model".to_string(), json!(r.model_id));
                    data.insert("stress".to_string(), json!(r.stress));
                    data.insert("offer_download".to_string(), json!(r.offer_download));
                    data.insert("note".to_string(), json!(r.note));
                    format!(
                        "narration model: {} ({}){}",
                        r.model_id,
                        project.tts_model.as_deref().unwrap_or("inherit"),
                        if r.note.is_empty() {
                            String::new()
                        } else {
                            format!(" - {}", r.note)
                        }
                    )
                }
                Err(e) => {
                    data.insert("model".to_string(), Value::Null);
                    data.insert("error".to_string(), json!(e.to_string()));
                    format!("narration model: {e}")
                }
            };
            Ok(Outcome::ok(message, data))
        }
        Action::StressList { dir } => {
            let project = Project::open(dir)?;
            let dict = StressDict::load(&project.dir)?;
            let mut data = Map::new();
            data.insert("words".to_string(), json!(dict.words));
            data.insert("count".to_string(), json!(dict.words.len()));
            let message = if dict.words.is_empty() {
                "no stress overrides".to_string()
            } else {
                dict.words.values().cloned().collect::<Vec<_>>().join(", ")
            };
            Ok(Outcome::ok(message, data))
        }
        Action::StressSet {
            dir,
            word,
            stressed,
        } => {
            let project = Project::open(dir)?;
            let mut dict = StressDict::load(&project.dir)?;
            let (key, value) = dict.set(word, stressed)?;
            dict.save(&project.dir)?;
            let mut data = Map::new();
            data.insert("word".to_string(), json!(key));
            data.insert("stressed".to_string(), json!(value));
            data.insert("count".to_string(), json!(dict.words.len()));
            Ok(Outcome::ok(format!("stress set: {key} -> {value}"), data))
        }
        Action::StressRemove { dir, word } => {
            let project = Project::open(dir)?;
            let mut dict = StressDict::load(&project.dir)?;
            if !dict.remove(word) {
                return Err(VxaError::usage(format!(
                    "{word:?} is not in the stress dictionary"
                )));
            }
            dict.save(&project.dir)?;
            let mut data = Map::new();
            data.insert("count".to_string(), json!(dict.words.len()));
            Ok(Outcome::ok(format!("removed stress word {word}"), data))
        }
        Action::StressPreview { dir, text } => {
            let project = Project::open(dir)?;
            if text.trim().is_empty() {
                return Err(VxaError::usage("text must not be empty".to_string()));
            }
            let marked = stress::preview(&settings, &project.dir, text)?;
            let mut data = Map::new();
            data.insert("text".to_string(), json!(marked));
            Ok(Outcome::ok(marked, data))
        }
        Action::TextImport { dir, file } => {
            let mut project = Project::open(dir)?;
            let imported = text_import::import(&mut project, file)?;
            // The book's language follows its text (the default for a new book
            // is the interface language, which is wrong for an English book).
            let sample: String = imported.text.chars().take(5000).collect();
            let detected = tts_model::text_language(&project.language, &sample);
            if detected != project.language {
                project.language = detected;
                project.save()?;
            }
            let mut data = Map::new();
            data.insert("language".to_string(), json!(project.language));
            data.insert("source".to_string(), json!(project.source));
            data.insert("chars".to_string(), json!(imported.text.chars().count()));
            data.insert("hints".to_string(), json!(imported.hints.len()));
            Ok(Outcome::ok(
                format!(
                    "imported {} ({} chars, {} chapter hints)",
                    file.display(),
                    imported.text.chars().count(),
                    imported.hints.len()
                ),
                data,
            ))
        }
        Action::ChaptersSplit {
            dir,
            mode,
            max_chars,
        } => {
            let mode = match mode.as_str() {
                "auto" => SplitMode::Auto,
                "heading" => SplitMode::Heading,
                "size" => SplitMode::Size {
                    max_chars: max_chars.unwrap_or(chapters::DEFAULT_MAX_CHARS),
                },
                other => {
                    return Err(VxaError::usage(format!(
                        "unknown split mode: {other} (expected auto, heading or size)"
                    )));
                }
            };
            let mut project = Project::open(dir)?;
            let chapters = chapters::split(&mut project, mode)?;
            let mut data = Map::new();
            data.insert("chapters".to_string(), json!(chapters.len()));
            data.insert(
                "titles".to_string(),
                json!(chapters.iter().map(|c| c.title.clone()).collect::<Vec<_>>()),
            );
            Ok(Outcome::ok(
                format!("split into {} chapters", chapters.len()),
                data,
            ))
        }
        Action::ChaptersList { dir } => {
            let project = Project::open(dir)?;
            let chapters: Vec<Value> = project
                .chapters
                .iter()
                .map(|c| {
                    json!({
                        "index": c.index,
                        "title": c.title,
                        "text_file": c.text_file,
                        "audio": c.audio,
                        "exported": c.exported,
                    })
                })
                .collect();
            let mut data = Map::new();
            data.insert("chapters".to_string(), json!(chapters));
            Ok(Outcome::ok(
                format!("{} chapters", project.chapters.len()),
                data,
            ))
        }
        Action::VoiceList { gender, ready_only } => {
            let list = voices::list(gender.as_deref(), *ready_only)?;
            let rows: Vec<Value> = list
                .iter()
                .map(|v| {
                    json!({
                        "id": v.id,
                        "name": v.name,
                        "gender": v.gender,
                        "language": v.language,
                        "ready": v.ready,
                        "license": v.license,
                        "licence_tag": v.licence_tag(),
                        "installed": v.installed(),
                        "reader": v.reader,
                        "pace": v.pace,
                        "pace_rate": v.pace_rate,
                    })
                })
                .collect();
            let mut data = Map::new();
            data.insert("voices".to_string(), json!(rows));
            Ok(Outcome::ok(format!("{} voices", rows.len()), data))
        }
        Action::VoicePick { dir, id } => {
            let voice = voices::get(id)?;
            let mut project = Project::open(dir)?;
            project.voice = Some(voice.id.clone());
            project.save()?;
            let mut data = Map::new();
            data.insert("voice".to_string(), json!(voice.id));
            data.insert("name".to_string(), json!(voice.name));
            Ok(Outcome::ok(
                format!("picked voice {} ({})", voice.id, voice.name),
                data,
            ))
        }
        Action::VoicePreview {
            id,
            text,
            out,
            language,
        } => {
            let voice = voices::get(id)?;
            let text = text.clone().unwrap_or_else(|| voice.preview_text.clone());
            let out = out
                .clone()
                .unwrap_or_else(|| PathBuf::from(format!("preview-{id}.wav")));
            let narrated = narration::narrate_sample(
                &settings,
                &narration::SampleRequest {
                    voice_id: id,
                    text: &text,
                    out: &out,
                    preset: None,
                    model: None,
                    language: language.as_deref(),
                    tempo: None,
                },
                sink,
            )?;
            let mut data = narration::narrated_json(&narrated)
                .as_object()
                .cloned()
                .unwrap_or_default();
            data.insert("voice".to_string(), json!(id));
            Ok(Outcome::ok(
                format!("preview of {} written to {}", voice.name, out.display()),
                data,
            ))
        }
        Action::NarrateSample {
            voice,
            text,
            out,
            preset,
            model,
            language,
            tempo,
        } => {
            let narrated = narration::narrate_sample(
                &settings,
                &narration::SampleRequest {
                    voice_id: voice,
                    text,
                    out,
                    preset: preset.as_deref(),
                    model: model.as_deref(),
                    language: language.as_deref(),
                    tempo: tempo.as_deref(),
                },
                sink,
            )?;
            let mut data = narration::narrated_json(&narrated)
                .as_object()
                .cloned()
                .unwrap_or_default();
            data.insert("voice".to_string(), json!(voice));
            Ok(Outcome::ok(
                format!(
                    "sample written to {} ({:.1} s, seed {})",
                    out.display(),
                    narrated.seconds,
                    narrated.seed
                ),
                data,
            ))
        }
        Action::NarrateChapter { dir, n } => {
            let narrated = narration::narrate_chapter(&settings, dir, *n, sink, cancel)?;
            let mut data = narration::narrated_json(&narrated)
                .as_object()
                .cloned()
                .unwrap_or_default();
            data.insert("chapter".to_string(), json!(n));
            Ok(Outcome::ok(
                format!(
                    "chapter {n} narrated ({} chunks, {} cached, {:.1} s, seed {})",
                    narrated.chunks, narrated.cached, narrated.seconds, narrated.seed
                ),
                data,
            ))
        }
        Action::NarrateBook { dir } => {
            let narrated = narration::narrate_book(&settings, dir, sink, cancel)?;
            let total: f64 = narrated.iter().map(|n| n.seconds).sum();
            let chapters: Vec<Value> = narrated.iter().map(narration::narrated_json).collect();
            let mut data = Map::new();
            data.insert("chapters".to_string(), json!(chapters.len()));
            data.insert("files".to_string(), json!(chapters));
            data.insert("seconds".to_string(), json!(narration::round2(total)));
            Ok(Outcome::ok(
                format!(
                    "book narrated: {} chapters, {:.1} s total",
                    narrated.len(),
                    total
                ),
                data,
            ))
        }
        Action::Export {
            dir,
            format,
            out,
            keep_working,
        } => {
            let exported = export::export(dir, format, out, *keep_working, sink)?;
            let mut data = Map::new();
            data.insert("out".to_string(), json!(exported.out));
            data.insert("format".to_string(), json!(exported.format));
            data.insert("chapters".to_string(), json!(exported.chapters));
            data.insert("working_removed".to_string(), json!(exported.removed));
            data.insert(
                "seconds".to_string(),
                json!(narration::round2(exported.seconds)),
            );
            Ok(Outcome::ok(
                if exported.removed > 0 {
                    format!(
                        "exported {} chapters to {} ({}); the working chapter files were deleted, narrate again to export again",
                        exported.chapters,
                        out.display(),
                        format
                    )
                } else {
                    format!(
                        "exported {} chapters to {} ({})",
                        exported.chapters,
                        out.display(),
                        format
                    )
                },
                data,
            ))
        }
        Action::ModelList => {
            let blobs = paths::blobs_dir();
            let rows: Vec<Value> = models::catalog()?
                .iter()
                .map(|m| {
                    json!({
                        "id": m.id,
                        "label": m.display(),
                        "purpose": m.purpose,
                        "group": m.group,
                        "size": m.size(),
                        "missing_bytes": m.missing_bytes(&blobs),
                        "license": m.license,
                        "licence_tag": m.licence_tag(),
                        "on_demand": m.on_demand,
                        "state": m.state(&blobs).as_str(),
                    })
                })
                .collect();
            let mut data = Map::new();
            data.insert("models".to_string(), json!(rows));
            Ok(Outcome::ok(format!("{} models", rows.len()), data))
        }
        Action::ModelNeeds { feature } => {
            let needs = models::needs(feature)?;
            let mut data = serde_json::to_value(&needs)?
                .as_object()
                .cloned()
                .unwrap_or_default();
            data.insert("confirmed".to_string(), json!(needs.parts.is_empty()));
            Ok(Outcome::ok(
                if needs.parts.is_empty() {
                    format!("{feature}: everything is installed")
                } else {
                    format!(
                        "{feature}: {} parts to download, {:.1} MB total",
                        needs.parts.len(),
                        needs.total_bytes as f64 / 1_000_000.0
                    )
                },
                data,
            ))
        }
        Action::ModelDownload { ids, yes } => {
            // Resolve and dedupe ids first; unknown ids are usage errors.
            let mut unique: Vec<String> = Vec::new();
            for id in ids {
                models::get(id)?;
                if !unique.contains(id) {
                    unique.push(id.clone());
                }
            }
            let blobs = paths::blobs_dir();
            let mut plan = Vec::new();
            for id in &unique {
                let model = models::get(id)?;
                let missing = model.missing_bytes(&blobs);
                plan.push(json!({
                    "id": model.id,
                    "label": model.display(),
                    "size": model.size(),
                    "missing_bytes": missing,
                    "license": model.license,
                    "licence_tag": model.licence_tag(),
                    "state": model.state(&blobs).as_str(),
                }));
            }
            let needed: Vec<String> = unique
                .iter()
                .filter(|id| {
                    models::get(id).is_ok_and(|m| m.state(&blobs) != models::ModelState::Installed)
                })
                .cloned()
                .collect();

            let mut data = Map::new();
            data.insert("plan".to_string(), json!(plan));
            if !yes {
                // Print the plan and do nothing (no download is spawned).
                data.insert("confirmed".to_string(), json!(false));
                return Ok(Outcome::ok(
                    "download plan only; re-run with --yes to download".to_string(),
                    data,
                ));
            }
            if needed.is_empty() {
                data.insert("confirmed".to_string(), json!(true));
                data.insert("downloaded".to_string(), json!([]));
                return Ok(Outcome::ok(
                    "everything is already installed".to_string(),
                    data,
                ));
            }
            sink.progress(
                "download",
                None,
                &format!("downloading {} model(s)", needed.len()),
            );
            mdl::download(&needed, sink, cancel)?;
            // Report the state after the download, not the planned state.
            for row in &mut plan {
                if let Some(model) = row["id"].as_str().and_then(|id| models::get(id).ok()) {
                    row["state"] = json!(model.state(&blobs).as_str());
                    row["missing_bytes"] = json!(model.missing_bytes(&blobs));
                }
            }
            data.insert("plan".to_string(), json!(plan));
            data.insert("confirmed".to_string(), json!(true));
            data.insert("downloaded".to_string(), json!(needed));
            Ok(Outcome::ok(
                format!(
                    "downloaded {} model(s): {}",
                    needed.len(),
                    needed.join(", ")
                ),
                data,
            ))
        }
        Action::ModelRemove { id } => {
            models::get(id)?; // validate the id before involving the worker
            let worker = WorkerClient::spawn(&settings, None).map_err(to_vxa)?;
            let result = worker
                .request(
                    "model_remove",
                    json!({"model_id": id, "app": "audiobook-builder"}),
                    None,
                )
                .map_err(to_vxa)?;
            let mut data = Map::new();
            data.insert("id".to_string(), json!(id));
            data.insert(
                "removed".to_string(),
                result.get("removed").cloned().unwrap_or(json!(true)),
            );
            Ok(Outcome::ok(format!("removed model {id}"), data))
        }
        Action::SettingsList => {
            let list = settings.list();
            let mut data = Map::new();
            data.insert("settings".to_string(), json!(list));
            Ok(Outcome::ok(format!("{} settings", list.len()), data))
        }
        Action::SettingsGet { key } => {
            let value = settings.get(key)?;
            let mut data = Map::new();
            data.insert("key".to_string(), json!(key));
            data.insert("value".to_string(), json!(value));
            Ok(Outcome::ok(format!("{key} = {value}"), data))
        }
        Action::SettingsSet { key, value } => {
            let mut updated = settings.clone();
            updated.set(key, value)?;
            updated.save()?;
            let mut data = Map::new();
            data.insert("key".to_string(), json!(key));
            data.insert("value".to_string(), json!(value));
            Ok(Outcome::ok(format!("set {key} = {value}"), data))
        }
        Action::PresetList => {
            let rows: Vec<Value> = presets::NAMES
                .iter()
                .map(|name| {
                    let p = presets::named(name).expect("known preset");
                    let mut v = serde_json::to_value(&p).unwrap_or(Value::Null);
                    if let Some(obj) = v.as_object_mut() {
                        obj.insert("name".to_string(), Value::String((*name).to_string()));
                    }
                    v
                })
                .collect();
            let mut data = Map::new();
            data.insert("presets".to_string(), json!(rows));
            Ok(Outcome::ok(
                format!("{} presets", presets::NAMES.len()),
                data,
            ))
        }
        Action::PresetShow { name } => {
            let base = presets::named(name)?;
            let resolved = presets::resolved(name, &settings)?;
            let overrides: Map<String, Value> = settings
                .advanced
                .iter()
                .map(|(k, v)| (k.clone(), json!(v)))
                .collect();
            let mut data = Map::new();
            data.insert("name".to_string(), json!(name));
            data.insert("values".to_string(), serde_json::to_value(&resolved)?);
            data.insert("base".to_string(), serde_json::to_value(&base)?);
            data.insert("overrides".to_string(), Value::Object(overrides));
            Ok(Outcome::ok(format!("preset {name}"), data))
        }
        Action::TrainingConfig {
            dir,
            dataset,
            voice_name,
            rank,
            alpha,
            lr,
            epochs,
            batch_size,
            grad_accum,
            adapter_scale,
            gender,
            license,
            speaker,
            source_url,
            language,
        } => {
            let project = training_project(dir)?;
            let dataset_abs = dataset.canonicalize().map_err(|_| {
                VxaError::usage(format!("dataset dir not found: {}", dataset.display()))
            })?;
            if !dataset_abs.is_dir() {
                return Err(VxaError::usage(format!(
                    "dataset is not a directory: {}",
                    dataset.display()
                )));
            }
            let mut config = TrainingConfig {
                voice_name: voice_name.clone().unwrap_or_else(|| {
                    dataset_abs
                        .file_name()
                        .map_or_else(|| "voice".to_string(), |n| n.to_string_lossy().into_owned())
                }),
                dataset_dir: dataset_abs.to_string_lossy().into_owned(),
                ..TrainingConfig::default()
            };
            if let Some(v) = rank {
                config.rank = *v;
            }
            if let Some(v) = alpha {
                config.alpha = *v;
            }
            if let Some(v) = lr {
                config.lr = *v;
            }
            if let Some(v) = epochs {
                config.epochs = *v;
            }
            if let Some(v) = batch_size {
                config.batch_size = *v;
            }
            if let Some(v) = grad_accum {
                config.grad_accum = *v;
            }
            if let Some(v) = adapter_scale {
                config.adapter_scale = *v;
            }
            if let Some(v) = gender {
                config.gender = v.clone();
            }
            if let Some(v) = license {
                config.license = v.clone();
            }
            if let Some(v) = speaker {
                config.speaker = v.clone();
            }
            if let Some(v) = source_url {
                config.source_url = v.clone();
            }
            if let Some(v) = language {
                config.language = v.trim().to_lowercase();
            }
            training::write_config(&project.dir, &config)?;
            let mut data = serde_json::to_value(&config)?
                .as_object()
                .cloned()
                .unwrap_or_default();
            data.insert(
                "config_file".to_string(),
                json!(training::config_path(&project.dir)),
            );
            Ok(Outcome::ok(
                format!(
                    "training config written for voice \"{}\"",
                    config.voice_name
                ),
                data,
            ))
        }
        Action::TrainingPrepare {
            inputs,
            language,
            out,
            force,
        } => prepare_recording(inputs, language, out.as_deref(), *force, &settings, sink),
        Action::TrainingStart { dir, dry_run } => {
            let project = training_project(dir)?;
            let config = training::read_config(&project.dir)?;
            if !dry_run {
                return run_training(&project.dir, &config, &settings, sink);
            }
            let worker = WorkerClient::spawn(&settings, None).map_err(to_vxa)?;
            let params = train_params(&config, crate::settings::tempo_modes_enabled())?;
            let mut forward = |stage: &str, fraction: Option<f64>, message: &str| {
                sink.progress(stage, fraction, message);
            };
            let result = worker.request("train_dry_run", params, Some(&mut forward));
            match result {
                Ok(v) => {
                    let plan = v.get("plan").cloned().unwrap_or(v.clone());
                    let status = TrainingStatus {
                        state: "dry-run-ok".to_string(),
                        plan: plan.clone(),
                        message: v
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                    };
                    training::write_status(&project.dir, &status)?;
                    let mut data = Map::new();
                    data.insert("state".to_string(), json!("dry-run-ok"));
                    data.insert("plan".to_string(), plan);
                    Ok(Outcome::ok("training dry-run ok".to_string(), data))
                }
                Err(e) => {
                    let status = TrainingStatus {
                        state: "invalid".to_string(),
                        plan: Value::Null,
                        message: e.message.clone(),
                    };
                    training::write_status(&project.dir, &status)?;
                    Err(to_vxa(e))
                }
            }
        }
        Action::TrainingStatus { dir } => {
            let project = training_project(dir)?;
            let status = training::read_status(&project.dir);
            let mut data = serde_json::to_value(&status)?
                .as_object()
                .cloned()
                .unwrap_or_default();
            data.insert(
                "config".to_string(),
                json!(training::config_path(&project.dir).is_file()),
            );
            Ok(Outcome::ok(
                format!("training state: {}", status.state),
                data,
            ))
        }
        Action::WorkerStatus => {
            let worker = WorkerClient::spawn(&settings, None).map_err(to_vxa)?;
            let hello = worker.hello().clone();
            let devices = worker.request("devices", json!({}), None).map_err(to_vxa)?;
            let mut data = Map::new();
            data.insert("protocol".to_string(), json!(hello.protocol));
            data.insert("engines".to_string(), json!(hello.engines));
            data.insert("hello_devices".to_string(), hello.devices.clone());
            data.insert(
                "devices".to_string(),
                devices.get("devices").cloned().unwrap_or(devices.clone()),
            );
            Ok(Outcome::ok(
                format!(
                    "worker protocol {}, engines: {}",
                    hello.protocol,
                    hello.engines.join(", ")
                ),
                data,
            ))
        }
        Action::VoiceImport {
            path,
            name,
            gender,
            language,
            license,
            keep_source,
        } => {
            let voice = voices::import_package(
                path,
                &voices::ImportOptions {
                    name: name.clone(),
                    gender: gender.clone(),
                    language: language.clone(),
                    license: license.clone(),
                    keep_source: *keep_source,
                },
            )?;
            let mut data = Map::new();
            data.insert("id".to_string(), json!(voice.id));
            data.insert("name".to_string(), json!(voice.name));
            data.insert("license".to_string(), json!(voice.license));
            data.insert("package".to_string(), json!(voice.package));
            Ok(Outcome::ok(
                format!(
                    "added voice {} ({}); the file was {}",
                    voice.name,
                    voice.id,
                    if *keep_source { "copied" } else { "moved" }
                ),
                data,
            ))
        }
        Action::VoiceRemove { id } => {
            let voice = voices::get(id)?;
            let mut data = Map::new();
            data.insert("id".to_string(), json!(voice.id));
            if let Some(removed) = voices::remove_user_voice(id)? {
                data.insert("kind".to_string(), json!("added"));
                data.insert("entry".to_string(), json!(removed.entry));
                data.insert("package".to_string(), json!(removed.package));
                return Ok(Outcome::ok(format!("deleted voice {}", voice.name), data));
            }
            // A catalog voice: remove its voice model from the shared store;
            // the narrator (base model) stays. It can be downloaded again.
            data.insert("kind".to_string(), json!("catalog"));
            data.insert("model_id".to_string(), json!(voice.model_id));
            if !models::is_installed(&voice.model_id) {
                return Err(VxaError::usage(format!(
                    "voice {} is not on disk; nothing to delete",
                    voice.name
                )));
            }
            let worker = WorkerClient::spawn(&settings, None).map_err(to_vxa)?;
            worker
                .request(
                    "model_remove",
                    json!({"model_id": voice.model_id, "app": "audiobook-builder"}),
                    None,
                )
                .map_err(to_vxa)?;
            Ok(Outcome::ok(
                format!(
                    "deleted voice {} from disk (it can be downloaded again from Downloads)",
                    voice.name
                ),
                data,
            ))
        }
        Action::StorageShow => {
            let rows = storage_rows();
            let mut data = Map::new();
            data.insert("locations".to_string(), json!(rows));
            Ok(Outcome::ok(
                format!("{} storage locations", rows.len()),
                data,
            ))
        }
        Action::StorageClearCache => {
            let dir = paths::cache_dir();
            let freed = paths::dir_size(&dir);
            if dir.is_dir() {
                std::fs::remove_dir_all(&dir)?;
            }
            std::fs::create_dir_all(&dir)?;
            let mut data = Map::new();
            data.insert("dir".to_string(), json!(dir));
            data.insert("freed".to_string(), json!(freed));
            Ok(Outcome::ok(
                format!("cleared the cache ({freed} bytes)"),
                data,
            ))
        }
        Action::StorageSetModelsDir { dir, keep_files } => {
            if !dir.is_absolute() {
                return Err(VxaError::usage(format!(
                    "the models folder must be an absolute path, got {}",
                    dir.display()
                )));
            }
            if paths::models_dir_source() == "env" {
                return Err(VxaError::usage(
                    "VOXPRINT_MODELS_DIR is set in the environment and wins over the setting; unset it first",
                ));
            }
            std::fs::create_dir_all(dir)?;
            let old = paths::models_dir();
            let mut report = fsmove::MoveReport::default();
            if !keep_files && old != *dir {
                if !fsmove::same_volume(&old, dir) {
                    let need = paths::dir_size(&old);
                    if let Some(free) = paths::free_space(dir)
                        && free < need
                    {
                        return Err(VxaError::usage(format!(
                            "not enough free space in {}: {} needed, {} free",
                            dir.display(),
                            human_bytes(need),
                            human_bytes(free)
                        )));
                    }
                }
                let mut last = std::time::Instant::now();
                let mut last_fraction = -1.0f64;
                let mut forward = |done: u64, total: u64, file: &str| {
                    let fraction = if total == 0 {
                        1.0
                    } else {
                        done as f64 / total as f64
                    };
                    let finished = done >= total;
                    if finished
                        || (fraction - last_fraction >= 0.005
                            && last.elapsed() >= std::time::Duration::from_millis(100))
                    {
                        last = std::time::Instant::now();
                        last_fraction = fraction;
                        sink.progress("move-models", Some(fraction), file);
                    }
                };
                report = fsmove::move_tree(&old, dir, &mut forward, cancel, &mut || {
                    paths::set_suite_models_dir(dir).map_err(VxaError::from)
                })?;
            } else {
                paths::set_suite_models_dir(dir)?;
            }
            let mut data = Map::new();
            data.insert("dir".to_string(), json!(dir));
            data.insert("previous".to_string(), json!(old));
            data.insert("file".to_string(), json!(paths::suite_settings_file()));
            data.insert("moved".to_string(), json!(report.moved));
            data.insert("skipped".to_string(), json!(report.skipped));
            data.insert("bytes".to_string(), json!(report.bytes));
            let tail = if *keep_files {
                format!("files already in {} were not moved", old.display())
            } else {
                format!("{} files moved from {}", report.moved, old.display())
            };
            Ok(Outcome::ok(
                format!(
                    "models folder is now {} for every VOXPrint app; {tail}",
                    dir.display(),
                ),
                data,
            ))
        }
        Action::Actions => {
            let rows: Vec<Value> = REGISTRY
                .iter()
                .map(|info| serde_json::to_value(info).unwrap_or(Value::Null))
                .collect();
            let mut data = Map::new();
            data.insert("actions".to_string(), json!(rows));
            Ok(Outcome::ok(format!("{} actions", REGISTRY.len()), data))
        }
    }
}

/// A byte count for a message: "4.8 GB".
fn human_bytes(n: u64) -> String {
    let n = n as f64;
    if n >= 1e9 {
        format!("{:.1} GB", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1} MB", n / 1e6)
    } else {
        format!("{:.0} KB", n / 1e3)
    }
}

/// The storage locations `storage show` reports, in the order a user reads them.
fn storage_rows() -> Vec<Value> {
    let mut rows = Vec::new();
    let mut push =
        |key: &str, path: Option<PathBuf>, measure: bool, changeable: bool, note: &str| {
            let Some(path) = path else { return };
            let size = if measure { paths::dir_size(&path) } else { 0 };
            rows.push(json!({
                "key": key,
                "path": path,
                "exists": path.exists(),
                "size": size,
                "changeable": changeable,
                "note": note,
                "free": paths::free_space(&path),
            }));
        };
    push(
        "install",
        paths::install_dir(),
        false,
        false,
        "program files",
    );
    push(
        "models",
        Some(paths::models_dir()),
        true,
        paths::models_dir_source() != "env",
        paths::models_dir_source(),
    );
    push(
        "voices",
        Some(paths::user_voices_dir()),
        true,
        false,
        "trained and imported voices",
    );
    push(
        "projects",
        Some(paths::projects_root()),
        true,
        true,
        "default folder for new projects",
    );
    let resumable = crate::jobs::pending().len();
    push(
        "cache",
        Some(paths::cache_dir()),
        true,
        false,
        if resumable > 0 {
            "resumable"
        } else {
            "safe to clear"
        },
    );
    push(
        "settings",
        Some(paths::config_dir()),
        false,
        false,
        "settings.json, ui.json",
    );
    rows
}

/// True when the cancel flag is set (helper for callers driving [`run`]).
/// First few thousand characters of the project's chapter texts, for language
/// detection (empty when nothing is imported yet).
pub fn project_text_sample(project: &Project) -> String {
    let mut sample = String::new();
    for chapter in &project.chapters {
        if let Ok(text) = std::fs::read_to_string(project.dir.join(&chapter.text_file)) {
            sample.push_str(&text);
            sample.push('\n');
        }
        if sample.chars().count() >= 4000 {
            break;
        }
    }
    sample.chars().take(4000).collect()
}

pub fn cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::SeqCst)
}

/// Real `LoRA` training through the worker (`train` op, CUDA). The voice
/// package lands in `<project>/trained/<voice id>/`.
/// The project training writes into: `dir` when it is a project, else (an
/// empty path, or `.` without a project) a hidden workspace in the config dir,
/// so training a voice needs no book project.
pub fn training_project(dir: &std::path::Path) -> Result<Project> {
    if dir.join("project.json").is_file() {
        return Project::open(dir);
    }
    if !(dir.as_os_str().is_empty() || dir == std::path::Path::new(".")) {
        return Project::open(dir);
    }
    let ws = training_workspace();
    if ws.join("project.json").is_file() {
        Project::open(&ws)
    } else {
        Project::create(&ws, "Voice training", "ru")
    }
}

/// `ru` / `russian` -> `ru`, `en` / `english` -> `en`; anything else is Russian.
pub fn language_code(value: &str) -> String {
    match value.trim().to_lowercase().as_str() {
        "en" | "english" => "en".to_string(),
        _ => "ru".to_string(),
    }
}

/// The hidden training workspace: `<config dir>/training`.
pub fn training_workspace() -> PathBuf {
    paths::config_dir().join("training")
}

fn prepare_recording(
    inputs: &[PathBuf],
    language: &str,
    out: Option<&std::path::Path>,
    force: bool,
    settings: &Settings,
    sink: &mut dyn Sink,
) -> Result<Outcome> {
    let language = if language.trim().eq_ignore_ascii_case("ru") {
        "ru"
    } else {
        "en"
    };
    match recording::resolve(inputs)? {
        recording::Picked::Clips(dir) => {
            let clips = std::fs::read_dir(&dir)
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| {
                            let p = e.path();
                            p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav"))
                                && p.with_extension("txt").is_file()
                        })
                        .count()
                })
                .unwrap_or(0);
            let mut data = Map::new();
            data.insert("dataset".to_string(), json!(dir));
            data.insert("clips".to_string(), json!(clips));
            data.insert("ready_clips".to_string(), json!(true));
            data.insert("report".to_string(), json!({"quality": {"issues": []}}));
            Ok(Outcome::ok(format!("{clips} ready clips"), data))
        }
        recording::Picked::Recordings(files) => {
            let out = out.map_or_else(
                || training_workspace().join("recording"),
                std::path::Path::to_path_buf,
            );
            let worker = WorkerClient::spawn(settings, None).map_err(to_vxa)?;
            let params = json!({
                "inputs": files,
                "script_text": recording::script_text(language),
                "out": out,
                "language": language,
                "force": force,
            });
            let mut forward = |stage: &str, fraction: Option<f64>, message: &str| {
                sink.progress(stage, fraction, message);
            };
            let v = worker
                .request("prepare_recording", params, Some(&mut forward))
                .map_err(to_vxa)?;
            let mut data = v.as_object().cloned().unwrap_or_default();
            for k in ["ok", "code", "message"] {
                data.remove(k);
            }
            data.insert("files".to_string(), json!(files));
            let message = v
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("checked")
                .to_string();
            Ok(Outcome::ok(message, data))
        }
    }
}

/// The worker's training params: the config plus `tempo_tags`. While the tempo modes are off the
/// worker neither reads `tempo.csv` nor learns tempo offsets (the voice then reads at one speed).
fn train_params(config: &TrainingConfig, tempo: bool) -> Result<Value> {
    let mut params = serde_json::to_value(config)?;
    params["tempo_tags"] = json!(tempo);
    Ok(params)
}

fn run_training(
    project_dir: &std::path::Path,
    config: &TrainingConfig,
    settings: &Settings,
    sink: &mut dyn Sink,
) -> Result<Outcome> {
    let output_dir = training::output_dir(project_dir, &config.voice_name);
    let worker = WorkerClient::spawn(settings, None).map_err(to_vxa)?;
    let mut params = train_params(config, crate::settings::tempo_modes_enabled())?;
    params["output_dir"] = json!(output_dir);
    training::write_status(
        project_dir,
        &TrainingStatus {
            state: "training".to_string(),
            plan: Value::Null,
            message: format!("training {} started", config.voice_name),
        },
    )?;
    let mut forward = |stage: &str, fraction: Option<f64>, message: &str| {
        sink.progress(stage, fraction, message);
    };
    match worker.request("train", params, Some(&mut forward)) {
        Ok(v) => {
            let message = v
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("trained")
                .to_string();
            training::write_status(
                project_dir,
                &TrainingStatus {
                    state: "trained".to_string(),
                    plan: v.clone(),
                    message: message.clone(),
                },
            )?;
            let mut data = Map::new();
            data.insert("state".to_string(), json!("trained"));
            if let Some(package) = v.get("package").and_then(Value::as_str) {
                let id = training::voice_id(&config.voice_name);
                // The worker detects the recording's language (or takes it from the params); an English
                // voice must not be registered as Russian.
                let detected = v
                    .pointer("/meta/language")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let language = language_code(if config.language.trim().is_empty() {
                    detected
                } else {
                    &config.language
                });
                let preview_text = if language == "ru" {
                    "Добрый день. Это короткая проверка голоса."
                } else {
                    "Good afternoon. This is a short voice check."
                }
                .to_string();
                let voice = crate::voices::Voice {
                    id: id.clone(),
                    name: config.voice_name.clone(),
                    gender: config.gender.clone(),
                    language,
                    kind: "lora".to_string(),
                    model_id: format!("user-{id}"),
                    base_model_id: config.base_model_id.clone(),
                    license: config.license.clone(),
                    license_url: String::new(),
                    commercial_use: crate::voices::licence_tag(&config.license).is_none(),
                    source: config.source_url.clone(),
                    reader: config.speaker.clone(),
                    reader_source: String::new(),
                    ready: true,
                    training_loss: v
                        .pointer("/meta/final_loss")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                    preview_text,
                    pace: String::new(),
                    pace_rate: 0,
                    package: package.to_string(),
                };
                let entry = crate::voices::register_user_voice(&voice)?;
                data.insert("voice_entry".to_string(), json!(entry));
                // Keep the package and the short log; the loose copies of the
                // package's files are duplicates.
                let package_path = PathBuf::from(package);
                if let Some(out_dir) = package_path.parent() {
                    let removed = crate::jobs::tidy_training_output(out_dir, &package_path);
                    data.insert("tidied".to_string(), json!(removed.len()));
                }
            }
            for key in ["voice_id", "output_dir", "package", "meta"] {
                if let Some(field) = v.get(key) {
                    data.insert(key.to_string(), field.clone());
                }
            }
            Ok(Outcome::ok(message, data))
        }
        Err(e) => {
            training::write_status(
                project_dir,
                &TrainingStatus {
                    state: "failed".to_string(),
                    plan: Value::Null,
                    message: e.message.clone(),
                },
            )?;
            Err(to_vxa(e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NullSink;
    impl Sink for NullSink {
        fn progress(&mut self, _stage: &str, _fraction: Option<f64>, _message: &str) {}
    }

    #[test]
    fn training_params_carry_the_tempo_switch() {
        let config = TrainingConfig::default();
        let off = train_params(&config, false).unwrap();
        assert_eq!(off["tempo_tags"], json!(false));
        assert_eq!(off["epochs"], json!(config.epochs));
        assert_eq!(
            train_params(&config, true).unwrap()["tempo_tags"],
            json!(true)
        );
    }

    #[test]
    fn registry_has_unique_cli_paths() {
        let mut seen = std::collections::BTreeSet::new();
        for info in REGISTRY {
            assert!(seen.insert(info.cli), "duplicate cli path {}", info.cli);
            assert!(!info.ui_label.is_empty());
            assert!(!info.ui_panel.is_empty());
        }
        assert_eq!(REGISTRY.len(), 38);
    }

    #[test]
    fn settings_actions_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        // SAFETY-free alternative: settings actions use Settings::load(), which
        // reads VXA_CONFIG_DIR. We can't set env vars safely in parallel tests,
        // so exercise validation paths that don't touch disk instead.
        let _ = tmp;
        let cancel = AtomicBool::new(false);
        let outcome = run(
            &Action::SettingsSet {
                key: "gpu_backend".to_string(),
                value: "metal".to_string(),
            },
            &mut NullSink,
            &cancel,
        );
        assert_eq!(outcome.code, 1);
        let outcome = run(
            &Action::PresetShow {
                name: "ultra".to_string(),
            },
            &mut NullSink,
            &cancel,
        );
        assert_eq!(outcome.code, 1);
        let outcome = run(&Action::Actions, &mut NullSink, &cancel);
        assert!(outcome.ok);
        assert_eq!(outcome.data["actions"].as_array().unwrap().len(), 38);
    }

    #[test]
    fn unknown_voice_and_model_are_usage_errors() {
        let cancel = AtomicBool::new(false);
        let outcome = run(
            &Action::VoicePick {
                dir: PathBuf::from("."),
                id: "nobody".to_string(),
            },
            &mut NullSink,
            &cancel,
        );
        assert_eq!(outcome.code, 1);
        let outcome = run(
            &Action::ModelNeeds {
                feature: "warp".to_string(),
            },
            &mut NullSink,
            &cancel,
        );
        assert_eq!(outcome.code, 1);
    }
}
