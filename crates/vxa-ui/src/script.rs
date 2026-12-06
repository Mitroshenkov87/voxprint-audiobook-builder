//! `--script <file.json>`: headless/script mode for agents and smoke tests.
//!
//! The file is a JSON array of `{"cli": "<registry cli path>", "args": {...}}`
//! objects. Each step is turned into a [`vxa_core::actions::Action`] by
//! [`action_from_cli`] and fed through the same `dispatch` the buttons use,
//! one after another. Results are printed to stdout as JSON lines in the same
//! shape as the CLI's `--json` result line; the app exits with code 0 when
//! every step was ok, else with the first failing code.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;
use vxa_core::actions::Action;

/// One step of a script: a registry CLI path and its arguments.
#[derive(Clone, Debug, Deserialize)]
pub struct ScriptStep {
    /// The registry CLI path, e.g. `"project create"` or `"narrate sample"`.
    pub cli: String,
    /// The arguments of the action (named after the CLI flags/positionals).
    #[serde(default)]
    pub args: Value,
}

/// The script being run and how far it got.
pub struct ScriptRunner {
    pub steps: Vec<ScriptStep>,
    /// The index of the next step to dispatch.
    pub next: usize,
    /// The first failing exit code, if any step failed.
    pub first_failure: Option<i32>,
    /// All steps were dispatched and their results handled.
    pub finished: bool,
    /// The project dir project-scoped steps apply to: the `--project` flag,
    /// updated by each successful `project create` / `project open` step.
    pub current_project: PathBuf,
}

impl ScriptRunner {
    pub fn new(steps: Vec<ScriptStep>, project: PathBuf) -> Self {
        ScriptRunner {
            steps,
            next: 0,
            first_failure: None,
            finished: false,
            current_project: project,
        }
    }
}

/// Load and validate the script file.
pub fn load(path: &Path) -> Result<Vec<ScriptStep>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read script {}: {e}", path.display()))?;
    let steps: Vec<ScriptStep> = serde_json::from_str(&text)
        .map_err(|e| format!("invalid script JSON in {}: {e}", path.display()))?;
    Ok(steps)
}

/// Build the action of one step. `project` is the current project dir: the
/// `--project` flag, or the dir of the last `project create` / `project open`
/// step; an explicit `"dir"` arg wins. The argument names follow the CLI's
/// flags and positionals.
pub fn action_from_cli(cli: &str, args: &Value, project: &Path) -> Result<Action, String> {
    let missing = |key: &str| format!("{cli}: missing or invalid arg {key:?}");
    let dir = |key: &str| {
        args.get(key)
            .and_then(Value::as_str)
            .map_or_else(|| project.to_path_buf(), PathBuf::from)
    };
    let req_str = |key: &str| -> Result<String, String> {
        args.get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| missing(key))
    };
    let opt_str = |key: &str| args.get(key).and_then(Value::as_str).map(str::to_string);
    let opt_u32 = |key: &str| args.get(key).and_then(Value::as_u64).map(|v| v as u32);
    let opt_f64 = |key: &str| args.get(key).and_then(Value::as_f64);
    let opt_bool = |key: &str| args.get(key).and_then(Value::as_bool);

    match cli {
        "project create" => Ok(Action::ProjectCreate {
            dir: dir("dir"),
            title: opt_str("title"),
            language: opt_str("language"),
        }),
        "project open" => Ok(Action::ProjectOpen { dir: dir("dir") }),
        "project show" => Ok(Action::ProjectShow { dir: dir("dir") }),
        "text import" => Ok(Action::TextImport {
            dir: dir("dir"),
            file: PathBuf::from(req_str("file")?),
        }),
        "chapters split" => Ok(Action::ChaptersSplit {
            dir: dir("dir"),
            mode: opt_str("mode").unwrap_or_else(|| "auto".to_string()),
            max_chars: args
                .get("max_chars")
                .and_then(Value::as_u64)
                .map(|v| v as usize),
        }),
        "chapters list" => Ok(Action::ChaptersList { dir: dir("dir") }),
        "voice list" => Ok(Action::VoiceList {
            gender: opt_str("gender"),
            ready_only: opt_bool("ready").unwrap_or(false),
        }),
        "voice pick" => Ok(Action::VoicePick {
            dir: dir("dir"),
            id: req_str("id")?,
        }),
        "voice preview" => Ok(Action::VoicePreview {
            id: req_str("id")?,
            text: opt_str("text"),
            out: opt_str("out").map(PathBuf::from),
            language: opt_str("language"),
        }),
        "voice import" => Ok(Action::VoiceImport {
            path: PathBuf::from(req_str("path")?),
            name: opt_str("name"),
            gender: opt_str("gender"),
            language: opt_str("language"),
            license: opt_str("license"),
            keep_source: opt_bool("keep_source").unwrap_or(false),
        }),
        "voice remove" => Ok(Action::VoiceRemove { id: req_str("id")? }),
        "storage show" => Ok(Action::StorageShow),
        "storage clear-cache" => Ok(Action::StorageClearCache),
        "storage set-models-dir" => Ok(Action::StorageSetModelsDir {
            dir: PathBuf::from(req_str("dir")?),
            keep_files: opt_bool("keep_files").unwrap_or(false),
        }),
        "narrate sample" => Ok(Action::NarrateSample {
            voice: req_str("voice")?,
            text: req_str("text")?,
            out: PathBuf::from(req_str("out")?),
            preset: opt_str("preset"),
            model: opt_str("model"),
            language: opt_str("language"),
            tempo: opt_str("tempo"),
        }),
        "project model" => Ok(Action::ProjectModel {
            dir: dir("dir"),
            choice: opt_str("choice"),
            declined: opt_bool("declined"),
        }),
        "stress list" => Ok(Action::StressList { dir: dir("dir") }),
        "stress set" => Ok(Action::StressSet {
            dir: dir("dir"),
            word: req_str("word")?,
            stressed: req_str("stressed")?,
        }),
        "stress remove" => Ok(Action::StressRemove {
            dir: dir("dir"),
            word: req_str("word")?,
        }),
        "stress preview" => Ok(Action::StressPreview {
            dir: dir("dir"),
            text: req_str("text")?,
        }),
        "narrate chapter" => Ok(Action::NarrateChapter {
            dir: dir("dir"),
            n: args
                .get("n")
                .and_then(Value::as_u64)
                .map(|v| v as u32)
                .ok_or_else(|| missing("n"))?,
        }),
        "narrate book" => Ok(Action::NarrateBook { dir: dir("dir") }),
        "export" => Ok(Action::Export {
            dir: dir("dir"),
            format: req_str("format")?,
            out: PathBuf::from(req_str("out")?),
            keep_working: false,
        }),
        "model list" => Ok(Action::ModelList),
        "model needs" => Ok(Action::ModelNeeds {
            feature: req_str("feature")?,
        }),
        "model download" => Ok(Action::ModelDownload {
            ids: args
                .get("ids")
                .and_then(Value::as_array)
                .map_or_default(|ids| {
                    ids.iter()
                        .filter_map(|id| id.as_str().map(str::to_string))
                        .collect()
                }),
            yes: opt_bool("yes").unwrap_or(false),
        }),
        "model remove" => Ok(Action::ModelRemove { id: req_str("id")? }),
        "settings list" => Ok(Action::SettingsList),
        "settings get" => Ok(Action::SettingsGet {
            key: req_str("key")?,
        }),
        "settings set" => Ok(Action::SettingsSet {
            key: req_str("key")?,
            value: req_str("value")?,
        }),
        "preset list" => Ok(Action::PresetList),
        "preset show" => Ok(Action::PresetShow {
            name: req_str("name")?,
        }),
        "training config" => Ok(Action::TrainingConfig {
            dir: dir("dir"),
            dataset: PathBuf::from(req_str("dataset")?),
            voice_name: opt_str("voice_name"),
            rank: opt_u32("rank"),
            alpha: opt_u32("alpha"),
            lr: opt_f64("lr"),
            epochs: opt_u32("epochs"),
            batch_size: opt_u32("batch_size"),
            grad_accum: opt_u32("grad_accum"),
            adapter_scale: opt_f64("adapter_scale"),
            gender: opt_str("gender"),
            license: opt_str("license"),
            speaker: opt_str("speaker"),
            source_url: opt_str("source_url"),
            language: opt_str("language"),
        }),
        "training prepare" => Ok(Action::TrainingPrepare {
            inputs: args
                .get("inputs")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(PathBuf::from)
                        .collect()
                })
                .unwrap_or_default(),
            language: opt_str("language").unwrap_or_else(|| "ru".to_string()),
            out: opt_str("out").map(PathBuf::from),
            force: opt_bool("force").unwrap_or(false),
        }),
        "training start" => Ok(Action::TrainingStart {
            dir: dir("dir"),
            dry_run: opt_bool("dry_run").unwrap_or(true),
        }),
        "training status" => Ok(Action::TrainingStatus { dir: dir("dir") }),
        "worker status" => Ok(Action::WorkerStatus),
        "actions" => Ok(Action::Actions),
        other => Err(format!("unknown cli path: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn project() -> PathBuf {
        PathBuf::from("/tmp/current-project")
    }

    #[test]
    fn parses_a_script_file_shape() {
        let steps: Vec<ScriptStep> = serde_json::from_value(json!([
            {"cli": "project create", "args": {"dir": "/tmp/book", "title": "Book"}},
            {"cli": "voice pick", "args": {"id": "seremet"}},
        ]))
        .unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].cli, "project create");
        assert_eq!(steps[1].args["id"], "seremet");
    }

    #[test]
    fn project_create_uses_args_and_flag_defaults() {
        let action = action_from_cli(
            "project create",
            &json!({"dir": "/tmp/book", "title": "Book", "language": "ru"}),
            &project(),
        )
        .unwrap();
        let Action::ProjectCreate {
            dir,
            title,
            language,
        } = action
        else {
            panic!("expected ProjectCreate");
        };
        assert_eq!(dir, PathBuf::from("/tmp/book"));
        assert_eq!(title.as_deref(), Some("Book"));
        assert_eq!(language.as_deref(), Some("ru"));

        // No dir arg: the current project dir (the --project flag) is used.
        let action = action_from_cli("project create", &json!({}), &project()).unwrap();
        let Action::ProjectCreate { dir, title, .. } = action else {
            panic!("expected ProjectCreate");
        };
        assert_eq!(dir, project());
        assert_eq!(title, None);
    }

    #[test]
    fn project_scoped_steps_default_to_the_current_project() {
        let action = action_from_cli("voice pick", &json!({"id": "seremet"}), &project()).unwrap();
        let Action::VoicePick { dir, id } = action else {
            panic!("expected VoicePick");
        };
        assert_eq!(dir, project());
        assert_eq!(id, "seremet");

        let action = action_from_cli(
            "chapters split",
            &json!({"mode": "size", "max_chars": 1200}),
            &project(),
        )
        .unwrap();
        let Action::ChaptersSplit {
            dir,
            mode,
            max_chars,
        } = action
        else {
            panic!("expected ChaptersSplit");
        };
        assert_eq!(dir, project());
        assert_eq!(mode, "size");
        assert_eq!(max_chars, Some(1200));
    }

    #[test]
    fn narrate_sample_requires_voice_text_and_out() {
        let action = action_from_cli(
            "narrate sample",
            &json!({"voice": "seremet", "text": "Привет.", "out": "/tmp/sample.wav"}),
            &project(),
        )
        .unwrap();
        let Action::NarrateSample {
            voice,
            text,
            out,
            preset,
            model,
            language,
            tempo,
        } = action
        else {
            panic!("expected NarrateSample");
        };
        assert_eq!(language, None);
        assert_eq!(tempo, None);
        assert_eq!(voice, "seremet");
        assert_eq!(text, "Привет.");
        assert_eq!(model, None);
        assert_eq!(out, PathBuf::from("/tmp/sample.wav"));
        assert_eq!(preset, None);

        assert!(
            action_from_cli("narrate sample", &json!({"voice": "seremet"}), &project()).is_err()
        );
    }

    #[test]
    fn export_model_settings_training_steps() {
        let action = action_from_cli(
            "export",
            &json!({"format": "m4b", "out": "/tmp/book.m4b"}),
            &project(),
        )
        .unwrap();
        let Action::Export { format, out, .. } = action else {
            panic!("expected Export");
        };
        assert_eq!(format, "m4b");
        assert_eq!(out, PathBuf::from("/tmp/book.m4b"));

        assert!(matches!(
            action_from_cli("model list", &json!({}), &project()).unwrap(),
            Action::ModelList
        ));

        let action = action_from_cli(
            "settings set",
            &json!({"key": "engine", "value": "mock"}),
            &project(),
        )
        .unwrap();
        let Action::SettingsSet { key, value } = action else {
            panic!("expected SettingsSet");
        };
        assert_eq!(key, "engine");
        assert_eq!(value, "mock");

        let action = action_from_cli(
            "training config",
            &json!({"dataset": "/tmp/clips", "rank": 16, "lr": 0.0001}),
            &project(),
        )
        .unwrap();
        let Action::TrainingConfig {
            dataset,
            rank,
            lr,
            alpha,
            ..
        } = action
        else {
            panic!("expected TrainingConfig");
        };
        assert_eq!(dataset, PathBuf::from("/tmp/clips"));
        assert_eq!(rank, Some(16));
        assert_eq!(lr, Some(0.0001));
        assert_eq!(alpha, None);

        let action = action_from_cli("training start", &json!({}), &project()).unwrap();
        assert!(matches!(
            action,
            Action::TrainingStart { dry_run: true, .. }
        ));
    }

    #[test]
    fn unknown_cli_and_missing_args_are_errors() {
        assert!(action_from_cli("warp drive", &json!({}), &project()).is_err());
        assert!(action_from_cli("voice pick", &json!({}), &project()).is_err());
        assert!(action_from_cli("narrate chapter", &json!({}), &project()).is_err());
    }
}
