//! The one dispatch path of the UI.
//!
//! Every button and every script step builds a [`vxa_core::actions::Action`]
//! and hands it to [`Dispatcher::dispatch`], which runs it with
//! [`vxa_core::actions::run`] on a background `std::thread`. Progress and the
//! final outcome come back over an mpsc channel and are drained once per
//! frame, so the UI thread never blocks on model, worker, MDL or file work.
//! One job runs at a time; [`Dispatcher::cancel`] sets the shared
//! `AtomicBool` the core actions poll.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use vxa_core::actions::{self, Action, Outcome, Sink};

/// What a finished job means for the app state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Startup probe or silent refresh: failures stay out of the toast stack.
    Probe,
    /// A refresh the user asked for.
    Refresh,
    /// The project changed on disk: show it and its chapters again.
    AfterProjectChange,
    /// The project voice changed: show the project again.
    AfterVoicePick,
    /// A setting changed: list the settings again.
    AfterSettingsChange,
    /// Training config or status changed: read the status again.
    AfterTrainingChange,
    /// Open the download confirmation listing this feature's missing parts.
    ConfirmNeeds { feature: String },
    /// A stress dictionary change: show the dictionary again; a failure is
    /// shown in the card.
    AfterStress,
    /// The book's narration model was read: offer the optional Russian model
    /// when the text is Russian and the model is not installed.
    RussianOffer,
    /// The Russian model's missing parts were read: open the offer dialog.
    ConfirmRussian { dir: String },
    /// A voice was added or deleted: list voices and models again.
    AfterVoiceChange,
    /// A storage location changed or the cache was cleared: show storage again.
    AfterStorageChange,
    /// A render, export or training run whose result folder the window offers to open.
    Result,
    /// The training guide's recording check.
    WizardCheck,
    /// The training guide's config and training run.
    WizardTrain,
    /// One tempo sample of the voice the guide trained.
    WizardSample { mode: String },
    /// A step of `--script` (its index in the script).
    Script { step: usize },
}

impl Purpose {
    /// A job of the training guide: its failures show in the guide, not as toasts.
    pub fn is_wizard(&self) -> bool {
        matches!(
            self,
            Purpose::WizardCheck | Purpose::WizardTrain | Purpose::WizardSample { .. }
        )
    }
}

/// One event from a job thread.
#[derive(Debug)]
pub enum JobEvent {
    /// A progress report of the running job.
    Progress {
        stage: String,
        fraction: Option<f64>,
        message: String,
    },
    /// The job finished.
    Done {
        cli: &'static str,
        purpose: Purpose,
        outcome: Outcome,
    },
}

/// The CLI path of an action: its row in `vxa_core::actions::REGISTRY`.
pub fn cli_path(action: &Action) -> &'static str {
    match action {
        Action::ProjectCreate { .. } => "project create",
        Action::ProjectOpen { .. } => "project open",
        Action::ProjectShow { .. } => "project show",
        Action::ProjectModel { .. } => "project model",
        Action::StressList { .. } => "stress list",
        Action::StressSet { .. } => "stress set",
        Action::StressRemove { .. } => "stress remove",
        Action::StressPreview { .. } => "stress preview",
        Action::TextImport { .. } => "text import",
        Action::ChaptersSplit { .. } => "chapters split",
        Action::ChaptersList { .. } => "chapters list",
        Action::VoiceList { .. } => "voice list",
        Action::VoicePick { .. } => "voice pick",
        Action::VoicePreview { .. } => "voice preview",
        Action::VoiceImport { .. } => "voice import",
        Action::VoiceRemove { .. } => "voice remove",
        Action::StorageShow => "storage show",
        Action::StorageClearCache => "storage clear-cache",
        Action::StorageSetModelsDir { .. } => "storage set-models-dir",
        Action::NarrateSample { .. } => "narrate sample",
        Action::NarrateChapter { .. } => "narrate chapter",
        Action::NarrateBook { .. } => "narrate book",
        Action::Export { .. } => "export",
        Action::ModelList => "model list",
        Action::ModelNeeds { .. } => "model needs",
        Action::ModelDownload { .. } => "model download",
        Action::ModelRemove { .. } => "model remove",
        Action::SettingsList => "settings list",
        Action::SettingsGet { .. } => "settings get",
        Action::SettingsSet { .. } => "settings set",
        Action::PresetList => "preset list",
        Action::PresetShow { .. } => "preset show",
        Action::TrainingConfig { .. } => "training config",
        Action::TrainingPrepare { .. } => "training prepare",
        Action::TrainingStart { .. } => "training start",
        Action::TrainingStatus { .. } => "training status",
        Action::WorkerStatus => "worker status",
        Action::Actions => "actions",
    }
}

/// The result line of one finished action, in the same shape the CLI prints
/// with `--json`: `{"type":"result","ok":..,"code":..,"message":.., ...data}`.
pub fn result_line(outcome: &Outcome) -> String {
    let mut obj = serde_json::Map::new();
    obj.insert(
        "type".to_string(),
        serde_json::Value::String("result".to_string()),
    );
    obj.insert("ok".to_string(), serde_json::Value::Bool(outcome.ok));
    obj.insert("code".to_string(), serde_json::json!(outcome.code));
    obj.insert(
        "message".to_string(),
        serde_json::Value::String(outcome.message.clone()),
    );
    for (key, value) in &outcome.data {
        obj.insert(key.clone(), value.clone());
    }
    serde_json::Value::Object(obj).to_string()
}

/// Prints one JSON line to stdout and flushes, as the CLI's `--json` mode does.
pub(crate) fn print_json_line(line: &str) {
    use std::io::Write as _;
    println!("{line}");
    let _ = std::io::stdout().flush();
}

/// Runs one action on a background thread and forwards its progress and
/// outcome to the UI over an mpsc channel.
pub struct Dispatcher {
    tx: Sender<JobEvent>,
    rx: Receiver<JobEvent>,
    cancel: Arc<AtomicBool>,
    running: Option<Running>,
    /// Script mode: job threads print CLI-shaped JSON lines to stdout.
    json_lines: bool,
}

struct Running {
    cli: &'static str,
    since: Instant,
}

/// The [`Sink`] of a job thread: progress goes to the channel (and, in script
/// mode, to stdout as a CLI progress line); the context is asked for a repaint
/// so the window wakes even when it is idle.
struct ChannelSink {
    tx: Sender<JobEvent>,
    ctx: egui::Context,
    json_lines: bool,
}

impl Sink for ChannelSink {
    fn progress(&mut self, stage: &str, fraction: Option<f64>, message: &str) {
        if self.json_lines {
            print_json_line(
                &serde_json::json!({
                    "type": "progress",
                    "stage": stage,
                    "fraction": fraction,
                    "message": message,
                })
                .to_string(),
            );
        }
        let _ = self.tx.send(JobEvent::Progress {
            stage: stage.to_string(),
            fraction,
            message: message.to_string(),
        });
        self.ctx.request_repaint();
    }
}

impl Dispatcher {
    /// A dispatcher with no running job. `json_lines` turns on the CLI-shaped
    /// stdout protocol for script steps.
    pub fn new(json_lines: bool) -> Self {
        let (tx, rx) = channel();
        Dispatcher {
            tx,
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            running: None,
            json_lines,
        }
    }

    /// Whether a job is running.
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// The CLI path of the running job and when it started.
    pub fn running(&self) -> Option<(&'static str, Instant)> {
        self.running
            .as_ref()
            .map(|running| (running.cli, running.since))
    }

    /// Starts `action` on a background thread. Returns false when a job is
    /// already running (the caller queues instead).
    pub fn dispatch(&mut self, ctx: &egui::Context, action: Action, purpose: Purpose) -> bool {
        if self.running.is_some() {
            return false;
        }
        let cli = cli_path(&action);
        self.cancel.store(false, Ordering::SeqCst);
        let cancel = Arc::clone(&self.cancel);
        // Only script steps speak the CLI JSON protocol on stdout.
        let json_lines = self.json_lines && matches!(purpose, Purpose::Script { .. });
        let mut sink = ChannelSink {
            tx: self.tx.clone(),
            ctx: ctx.clone(),
            json_lines,
        };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let outcome = actions::run(&action, &mut sink, &cancel);
            if json_lines {
                print_json_line(&result_line(&outcome));
            }
            let _ = tx.send(JobEvent::Done {
                cli,
                purpose,
                outcome,
            });
            ctx.request_repaint();
        });
        self.running = Some(Running {
            cli,
            since: Instant::now(),
        });
        true
    }

    /// Asks the running job to stop (the core polls the flag between steps).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Takes every event the job threads sent since the last call.
    pub fn drain(&mut self) -> Vec<JobEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            if matches!(event, JobEvent::Done { .. }) {
                self.running = None;
            }
            events.push(event);
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cli_paths_are_unique_and_cover_actions() {
        let action = Action::ModelList;
        assert_eq!(cli_path(&action), "model list");
        assert_eq!(
            cli_path(&Action::NarrateBook { dir: ".".into() }),
            "narrate book"
        );
    }

    #[test]
    fn result_line_matches_cli_shape() {
        let mut data = serde_json::Map::new();
        data.insert("dir".to_string(), json!("/tmp/book"));
        let outcome = Outcome {
            ok: true,
            code: 0,
            message: "created project".to_string(),
            data,
        };
        let line: serde_json::Value = serde_json::from_str(&result_line(&outcome)).unwrap();
        assert_eq!(line["type"], "result");
        assert_eq!(line["ok"], true);
        assert_eq!(line["code"], 0);
        assert_eq!(line["message"], "created project");
        assert_eq!(line["dir"], "/tmp/book");
    }

    #[test]
    fn failed_outcome_keeps_its_code() {
        let outcome = Outcome {
            ok: false,
            code: 3,
            message: "cancelled".to_string(),
            data: serde_json::Map::new(),
        };
        let line: serde_json::Value = serde_json::from_str(&result_line(&outcome)).unwrap();
        assert_eq!(line["ok"], false);
        assert_eq!(line["code"], 3);
    }
}
