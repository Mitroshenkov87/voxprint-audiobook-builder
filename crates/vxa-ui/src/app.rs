//! The application state and the [`ShellApp`] driving the window.
//!
//! The window never runs an action itself: buttons and script steps queue
//! [`Action`]s, [`App::pump`] hands them one at a time to the
//! [`Dispatcher`](crate::dispatch::Dispatcher), and the outcomes come back
//! over the job channel and are applied here.

use std::borrow::Cow;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use craft_behavior::{Selection, SelectionChange, keyed};
use craft_theme::variant::Tone;
use craft_ui::bars::{StatusMessage, StatusProgress};
use craft_ui::buttons::Button;
use craft_ui::contract::{
    CollectionEvent, Props as _, Scroll, Show as _, ShowCollection as _, ShowContainer as _,
};
use craft_ui::dialog::{DialogHost, DialogResult, PromptChoice, StandardPrompt};
use craft_ui::layout_components::Stack;
use craft_ui::notices::Notice;
use craft_ui::runtime::env::{Label, RootEnv, WindowKey};
use craft_ui::runtime::frame::FrameInput;
use craft_ui::runtime::toast::{self, Toast};
use craft_ui::shell::AppShell;
use craft_ui::shell::app::ShellApp;
use craft_ui::shell::embed::CloseDecision;
use craft_ui::style::Variant;
use craft_ui::tabs::{Tab, TabKind, TabStrip};
use egui::Ui;
use serde_json::Value;
use vxa_core::actions::{Action, Outcome};
use vxa_core::settings::ADVANCED_KEYS;

use crate::dispatch::{Dispatcher, JobEvent, Purpose, cli_path};
use crate::panels::Panel;
use crate::script::{self, ScriptRunner};

/// What the binary hands to the app.
pub struct AppArgs {
    /// The `--project` flag: the initial project directory.
    pub project: PathBuf,
    /// The parsed `--script` steps, when running a script.
    pub script: Option<Vec<script::ScriptStep>>,
    /// `--exit-when-done`: close the window when the script finishes.
    pub exit_when_done: bool,
    /// Written with the script's exit code; `main` returns it.
    pub exit_code: Arc<AtomicI32>,
}

/// The project summary shown in the Project panel (from `project show`).
pub(crate) struct ProjectInfo {
    pub title: String,
    pub language: String,
    pub voice: Option<String>,
    pub preset: String,
    pub source: Option<String>,
    pub chapters_count: u64,
    pub dir: String,
}

/// One row of the chapters table.
pub(crate) struct ChapterRow {
    pub index: u32,
    pub title: String,
    pub audio: Option<String>,
}

/// One row of the voices table (from `voice list`).
pub(crate) struct VoiceRow {
    pub id: String,
    pub name: String,
    pub gender: String,
    pub language: String,
    pub license: String,
    pub licence_tag: Option<String>,
    pub ready: bool,
    pub installed: bool,
}

/// One row of the models table (from `model list`).
pub(crate) struct ModelRow {
    pub id: String,
    pub label: String,
    pub purpose: String,
    pub size: u64,
    pub license: String,
    pub licence_tag: Option<String>,
    pub state: String,
}

/// The confirmation a dialog answer belongs to.
pub(crate) enum PendingDialog {
    /// Download exactly these model ids (confirmed in the needs dialog).
    Download { ids: Vec<String> },
    /// Remove this model (confirmed in the delete prompt).
    Remove { id: String },
}

/// The whole window state. Panels read and edit the fields; actions are
/// queued in `queue` and run one at a time by the dispatcher.
pub struct App {
    env: RootEnv,
    pub(crate) dispatcher: Dispatcher,
    pub(crate) dialogs: DialogHost,
    pub(crate) queue: VecDeque<(Action, Purpose)>,
    pub(crate) panel: Panel,

    pub(crate) script: Option<ScriptRunner>,
    pub(crate) exit_when_done: bool,
    pub(crate) exit_code: Arc<AtomicI32>,
    pub(crate) close_when_idle: bool,

    // Project panel.
    pub(crate) project_dir: String,
    pub(crate) project: Option<ProjectInfo>,
    pub(crate) chapters: Vec<ChapterRow>,
    pub(crate) chapter_sel: Selection<usize>,
    pub(crate) new_title: String,
    pub(crate) new_language: String,
    pub(crate) import_file: String,
    pub(crate) split_mode: String,
    pub(crate) max_chars: Option<f64>,

    // Voices panel.
    pub(crate) voices: Vec<VoiceRow>,
    pub(crate) voice_sel: Selection<String>,
    pub(crate) voices_ready_only: bool,

    // Narrate panel.
    pub(crate) sample_voice: String,
    pub(crate) sample_text: String,
    pub(crate) sample_out: String,
    pub(crate) chapter_n: Option<f64>,
    pub(crate) progress: Option<(String, Option<f64>, String)>,
    pub(crate) log: VecDeque<String>,

    // Export panel.
    pub(crate) export_format: String,
    pub(crate) export_out: String,

    // Models panel.
    pub(crate) models: Vec<ModelRow>,
    pub(crate) model_sel: Selection<String>,
    pub(crate) needs_feature: String,
    pub(crate) pending_dialog: Option<PendingDialog>,

    // Settings panel: the last listed values and the edit copies.
    pub(crate) settings: BTreeMap<String, String>,
    pub(crate) set_preset: String,
    pub(crate) set_engine: String,
    pub(crate) set_device: String,
    pub(crate) set_gpu_backend: String,
    pub(crate) set_python: String,
    pub(crate) set_mdl: String,
    pub(crate) advanced_edit: BTreeMap<String, String>,
    pub(crate) preset_values: Option<Value>,
    pub(crate) worker_info: Option<String>,

    // Training panel.
    pub(crate) tr_dataset: String,
    pub(crate) tr_voice_name: String,
    pub(crate) tr_rank: Option<f64>,
    pub(crate) tr_alpha: Option<f64>,
    pub(crate) tr_lr: Option<f64>,
    pub(crate) tr_epochs: Option<f64>,
    pub(crate) tr_batch: Option<f64>,
    pub(crate) tr_grad_accum: Option<f64>,
    pub(crate) tr_adapter_scale: Option<f64>,
    pub(crate) training_state: Option<String>,

    /// The last outcome message, for the status bar.
    pub(crate) last_message: Option<(bool, String)>,
}

impl App {
    pub fn new(args: AppArgs) -> Self {
        let script_mode = args.script.is_some();
        let mut app = App {
            env: RootEnv::default(),
            dispatcher: Dispatcher::new(script_mode),
            dialogs: DialogHost::new(),
            queue: VecDeque::new(),
            panel: Panel::Project,
            script: args
                .script
                .map(|steps| ScriptRunner::new(steps, args.project.clone())),
            exit_when_done: args.exit_when_done,
            exit_code: args.exit_code,
            close_when_idle: false,
            project_dir: args.project.to_string_lossy().into_owned(),
            project: None,
            chapters: Vec::new(),
            chapter_sel: Selection::default(),
            new_title: String::new(),
            new_language: String::new(),
            import_file: String::new(),
            split_mode: "auto".to_string(),
            max_chars: None,
            voices: Vec::new(),
            voice_sel: Selection::default(),
            voices_ready_only: false,
            sample_voice: String::new(),
            sample_text: String::new(),
            sample_out: String::new(),
            chapter_n: None,
            progress: None,
            log: VecDeque::new(),
            export_format: "wav".to_string(),
            export_out: String::new(),
            models: Vec::new(),
            model_sel: Selection::default(),
            needs_feature: "all-ready-voices".to_string(),
            pending_dialog: None,
            settings: BTreeMap::new(),
            set_preset: "balanced".to_string(),
            set_engine: String::new(),
            set_device: String::new(),
            set_gpu_backend: String::new(),
            set_python: String::new(),
            set_mdl: String::new(),
            advanced_edit: ADVANCED_KEYS
                .iter()
                .map(|key| ((*key).to_string(), String::new()))
                .collect(),
            preset_values: None,
            worker_info: None,
            tr_dataset: String::new(),
            tr_voice_name: String::new(),
            tr_rank: Some(32.0),
            tr_alpha: Some(128.0),
            tr_lr: Some(2e-6),
            tr_epochs: Some(2.0),
            tr_batch: Some(1.0),
            tr_grad_accum: Some(8.0),
            tr_adapter_scale: Some(0.5),
            training_state: None,
            last_message: None,
        };
        if !script_mode {
            app.queue_probes();
        }
        app
    }

    /// The startup reads: settings, the project (when there is one), voices,
    /// models and the training status. Failures are silent (probes).
    fn queue_probes(&mut self) {
        self.queue_once(Action::SettingsList, Purpose::Probe);
        self.queue_once(
            Action::ProjectShow {
                dir: self.project_path(),
            },
            Purpose::Probe,
        );
        self.queue_once(
            Action::ChaptersList {
                dir: self.project_path(),
            },
            Purpose::Probe,
        );
        self.queue_once(
            Action::VoiceList {
                gender: None,
                ready_only: false,
            },
            Purpose::Probe,
        );
        self.queue_once(Action::ModelList, Purpose::Probe);
        self.queue_once(
            Action::TrainingStatus {
                dir: self.project_path(),
            },
            Purpose::Probe,
        );
    }

    /// The project dir of the Project panel's folder field.
    pub(crate) fn project_path(&self) -> PathBuf {
        let trimmed = self.project_dir.trim();
        if trimmed.is_empty() {
            PathBuf::from(".")
        } else {
            PathBuf::from(trimmed)
        }
    }

    /// Queue an action unless one with the same CLI path is already queued
    /// (for refreshes, which are idempotent).
    pub(crate) fn queue_once(&mut self, action: Action, purpose: Purpose) {
        let cli = cli_path(&action);
        if self.queue.iter().any(|(queued, _)| cli_path(queued) == cli) {
            return;
        }
        self.queue.push_back((action, purpose));
    }

    /// Hand the next queued (or scripted) action to the dispatcher when idle.
    pub(crate) fn pump(&mut self, ctx: &egui::Context) {
        if self.dispatcher.busy() {
            return;
        }
        if let Some((action, purpose)) = self.next_script_action() {
            self.dispatcher.dispatch(ctx, action, purpose);
            return;
        }
        if let Some((action, purpose)) = self.queue.pop_front() {
            self.dispatcher.dispatch(ctx, action, purpose);
        }
    }

    /// The next script step as an action; steps that fail to map print a
    /// failed result line and count as failures. Reaching the end finishes
    /// the script: the exit code is stored and, with `--exit-when-done`, the
    /// window is asked to close.
    fn next_script_action(&mut self) -> Option<(Action, Purpose)> {
        #[allow(clippy::large_enum_variant)] // one value per frame
        enum Next {
            Step(Action, usize),
            Failed(String),
            Done,
        }
        loop {
            let next = {
                let runner = self.script.as_mut()?;
                if runner.finished {
                    return None;
                }
                if runner.next >= runner.steps.len() {
                    Next::Done
                } else {
                    let step = runner.steps[runner.next].clone();
                    let at = runner.next;
                    runner.next += 1;
                    match script::action_from_cli(&step.cli, &step.args, &runner.current_project) {
                        Ok(action) => Next::Step(action, at),
                        Err(message) => {
                            runner.first_failure.get_or_insert(1);
                            Next::Failed(message)
                        }
                    }
                }
            };
            match next {
                Next::Step(action, at) => return Some((action, Purpose::Script { step: at })),
                Next::Failed(message) => {
                    let outcome = Outcome {
                        ok: false,
                        code: 1,
                        message: message.clone(),
                        data: serde_json::Map::new(),
                    };
                    crate::dispatch::print_json_line(&crate::dispatch::result_line(&outcome));
                    self.log_line(format!("error: {message}"));
                }
                Next::Done => {
                    let code = {
                        let runner = self.script.as_mut()?;
                        runner.finished = true;
                        runner.first_failure.unwrap_or(0)
                    };
                    self.exit_code.store(code, Ordering::SeqCst);
                    self.log_line(format!("script finished with exit code {code}"));
                    if self.exit_when_done {
                        self.close_when_idle = true;
                    }
                    return None;
                }
            }
        }
    }

    /// Take every pending job event and apply it.
    pub(crate) fn drain_events(&mut self, ctx: &egui::Context) {
        for event in self.dispatcher.drain() {
            match event {
                JobEvent::Progress {
                    stage,
                    fraction,
                    message,
                } => {
                    self.progress = Some((stage.clone(), fraction, message.clone()));
                    self.log_line(if stage.is_empty() {
                        message
                    } else {
                        format!("[{stage}] {message}")
                    });
                }
                JobEvent::Done {
                    cli,
                    purpose,
                    outcome,
                } => self.on_done(ctx, cli, purpose, outcome),
            }
        }
    }

    /// Apply one finished job: status, toasts, panel data, follow-up reads.
    fn on_done(
        &mut self,
        ctx: &egui::Context,
        cli: &'static str,
        purpose: Purpose,
        outcome: Outcome,
    ) {
        self.progress = None;
        // A silent follow-up read (the model list after a download) keeps the
        // result the user is waiting for in the status bar.
        // Startup probes (no project yet, ...) stay out of it entirely.
        if !matches!(purpose, Purpose::Probe) {
            self.last_message = Some((outcome.ok, outcome.message.clone()));
        }
        self.log_line(format!("{cli}: {}", outcome.message));
        if outcome.code == 3 && !matches!(purpose, Purpose::Probe) {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(format!("{cli} cancelled")).tone(Tone::Info),
            );
        } else if !outcome.ok && !matches!(purpose, Purpose::Probe) {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(outcome.message.clone()).tone(Tone::Bad),
            );
        }
        if outcome.ok && cli == "model download" {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(outcome.message.clone()).tone(Tone::Good),
            );
        }
        if outcome.ok {
            self.apply_data(cli, &outcome);
            if !matches!(purpose, Purpose::Script { .. }) {
                match cli {
                    "model download" | "model remove" => {
                        self.queue_once(Action::ModelList, Purpose::Probe)
                    }
                    "narrate chapter" | "narrate book" => {
                        self.queue_once(
                            Action::ChaptersList {
                                dir: self.project_path(),
                            },
                            Purpose::Probe,
                        );
                    }
                    "settings list" => {
                        let preset = self
                            .settings
                            .get("preset")
                            .cloned()
                            .unwrap_or_else(|| "balanced".to_string());
                        self.queue_once(Action::PresetShow { name: preset }, Purpose::Probe);
                    }
                    _ => {}
                }
            }
        }
        match purpose {
            Purpose::AfterProjectChange => {
                if outcome.ok {
                    self.queue_once(
                        Action::ProjectShow {
                            dir: self.project_path(),
                        },
                        Purpose::Probe,
                    );
                    self.queue_once(
                        Action::ChaptersList {
                            dir: self.project_path(),
                        },
                        Purpose::Probe,
                    );
                }
            }
            Purpose::AfterVoicePick => {
                if outcome.ok {
                    self.queue_once(
                        Action::ProjectShow {
                            dir: self.project_path(),
                        },
                        Purpose::Probe,
                    );
                }
            }
            Purpose::AfterSettingsChange => {
                self.queue_once(Action::SettingsList, Purpose::Probe);
            }
            Purpose::AfterTrainingChange => {
                self.queue_once(
                    Action::TrainingStatus {
                        dir: self.project_path(),
                    },
                    Purpose::Probe,
                );
            }
            Purpose::ConfirmNeeds { feature } => self.open_needs_dialog(ctx, &feature, &outcome),
            Purpose::Script { .. } => {
                if let Some(runner) = self.script.as_mut() {
                    if !outcome.ok {
                        runner.first_failure.get_or_insert(outcome.code);
                    } else if (cli == "project create" || cli == "project open")
                        && let Some(dir) = outcome.data.get("dir").and_then(Value::as_str)
                    {
                        runner.current_project = PathBuf::from(dir);
                    }
                }
            }
            Purpose::Probe | Purpose::Refresh => {}
        }
    }

    /// Apply the data of a successful outcome to the panel state.
    fn apply_data(&mut self, cli: &str, outcome: &Outcome) {
        let data = &outcome.data;
        match cli {
            "project show" | "project open" => {
                let info = ProjectInfo {
                    title: str_field(data.get("title")),
                    language: str_field(data.get("language")),
                    voice: opt_str_field(data.get("voice")),
                    preset: str_field(data.get("preset")),
                    source: opt_str_field(data.get("source")),
                    chapters_count: data
                        .get("chapters_count")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                    dir: str_field(data.get("dir")),
                };
                if self.sample_voice.is_empty()
                    && let Some(voice) = &info.voice
                {
                    self.sample_voice = voice.clone();
                }
                self.project = Some(info);
            }
            "chapters list" => {
                self.chapters = data
                    .get("chapters")
                    .and_then(Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .map(|row| ChapterRow {
                                index: row.get("index").and_then(Value::as_u64).unwrap_or(0) as u32,
                                title: str_field(row.get("title")),
                                audio: opt_str_field(row.get("audio")),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.chapter_sel = Selection::default();
            }
            "voice list" => {
                self.voices = data
                    .get("voices")
                    .and_then(Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .map(|row| VoiceRow {
                                id: str_field(row.get("id")),
                                name: str_field(row.get("name")),
                                gender: str_field(row.get("gender")),
                                language: str_field(row.get("language")),
                                license: str_field(row.get("license")),
                                licence_tag: opt_str_field(row.get("licence_tag")),
                                ready: row.get("ready").and_then(Value::as_bool).unwrap_or(false),
                                installed: row
                                    .get("installed")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if self.sample_voice.is_empty() {
                    self.sample_voice = self
                        .voices
                        .iter()
                        .find(|voice| voice.ready)
                        .map(|voice| voice.id.clone())
                        .unwrap_or_default();
                }
            }
            "model list" => {
                self.models = data
                    .get("models")
                    .and_then(Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .map(|row| ModelRow {
                                id: str_field(row.get("id")),
                                label: str_field(row.get("label")),
                                purpose: str_field(row.get("purpose")),
                                size: row.get("size").and_then(Value::as_u64).unwrap_or(0),
                                license: str_field(row.get("license")),
                                licence_tag: opt_str_field(row.get("licence_tag")),
                                state: str_field(row.get("state")),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
            }
            "settings list" => {
                if let Some(map) = data.get("settings").and_then(Value::as_object) {
                    self.settings = map
                        .iter()
                        .map(|(key, value)| {
                            (key.clone(), value.as_str().unwrap_or_default().to_string())
                        })
                        .collect();
                }
                self.set_preset = self
                    .settings
                    .get("preset")
                    .cloned()
                    .unwrap_or_else(|| "balanced".to_string());
                self.set_engine = self.settings.get("engine").cloned().unwrap_or_default();
                self.set_device = self.settings.get("device").cloned().unwrap_or_default();
                self.set_gpu_backend = self
                    .settings
                    .get("gpu_backend")
                    .cloned()
                    .unwrap_or_default();
                self.set_python = self.settings.get("python").cloned().unwrap_or_default();
                self.set_mdl = self.settings.get("mdl").cloned().unwrap_or_default();
                for key in ADVANCED_KEYS {
                    let value = self
                        .settings
                        .get(&format!("advanced.{key}"))
                        .cloned()
                        .unwrap_or_default();
                    self.advanced_edit.insert((*key).to_string(), value);
                }
            }
            "preset show" => {
                self.preset_values = data.get("values").cloned();
            }
            "training status" => {
                let state = str_field(data.get("state"));
                let message = str_field(data.get("message"));
                self.training_state = Some(if message.is_empty() {
                    state
                } else {
                    format!("{state}: {message}")
                });
            }
            "worker status" => {
                let engines = data
                    .get("engines")
                    .and_then(Value::as_array)
                    .map(|engines| {
                        engines
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                self.worker_info = Some(format!("engines: {engines}"));
            }
            _ => {}
        }
    }

    /// Open the download confirmation for a finished `model needs` (or the
    /// plan-only `model download`): exactly the missing parts, with name,
    /// size and licence each. Downloading happens only after Confirm.
    fn open_needs_dialog(&mut self, ctx: &egui::Context, feature: &str, outcome: &Outcome) {
        if !outcome.ok {
            return; // the failure toast is already posted
        }
        let data = &outcome.data;
        let rows = data
            .get("parts")
            .or_else(|| data.get("plan"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let missing: Vec<Value> = rows
            .into_iter()
            .filter(|row| {
                row.get("missing_bytes")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    > 0
            })
            .collect();
        if missing.is_empty() {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(format!(
                    "{}: everything is installed",
                    feature_label(feature, &self.voices)
                ))
                .tone(Tone::Good),
            );
            return;
        }
        let total: u64 = missing
            .iter()
            .map(|row| {
                row.get("missing_bytes")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
            })
            .sum();
        let ids: Vec<String> = missing
            .iter()
            .filter_map(|row| row.get("id").and_then(Value::as_str).map(str::to_string))
            .collect();
        let lines: Vec<Label> = missing
            .iter()
            .map(|row| {
                let label = row.get("label").and_then(Value::as_str).unwrap_or("model");
                let size = fmt_bytes(row.get("size").and_then(Value::as_u64).unwrap_or(0));
                let license = row
                    .get("license")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                let text = match row.get("licence_tag").and_then(Value::as_str) {
                    Some(tag) => format!("{label} — {size} — {license} ({tag})"),
                    None => format!("{label} — {size} — {license}"),
                };
                Label::from(text)
            })
            .collect();
        let count = missing.len();
        let what = feature_label(feature, &self.voices);
        let prompt = StandardPrompt::custom(format!(
            "{what} needs {count} more download(s), {} in total, into the shared VOXPrint model folder ({}). Download them now?",
            fmt_bytes(total),
            vxa_core::paths::models_dir().display()
        ))
        .title("Download models")
        .lines(lines)
        .button(PromptChoice::Proceed, "Download")
        .button(PromptChoice::Cancel, "Cancel");
        if self.dialogs.open_unless_open_in(ctx, prompt).is_ok() {
            self.pending_dialog = Some(PendingDialog::Download { ids });
        }
    }

    /// Open the delete confirmation for one model row.
    pub(crate) fn open_remove_dialog(&mut self, ctx: &egui::Context, id: String, label: String) {
        let prompt = StandardPrompt::confirm_delete([label], 1);
        if self.dialogs.open_unless_open_in(ctx, prompt).is_ok() {
            self.pending_dialog = Some(PendingDialog::Remove { id });
        }
    }

    /// Apply the answers of closed dialogs: a confirmed download or remove is
    /// queued; anything else (Cancel, Escape, close) does nothing.
    fn handle_dialog_results(&mut self, ctx: &egui::Context) {
        while let Some(result) = self.dialogs.take::<StandardPrompt>() {
            let Some(pending) = self.pending_dialog.take() else {
                continue;
            };
            let proceed = matches!(result, DialogResult::Ok(ref answer) if answer.choice == PromptChoice::Proceed);
            if !proceed {
                continue;
            }
            match pending {
                PendingDialog::Download { ids } => {
                    self.queue
                        .push_back((Action::ModelDownload { ids, yes: true }, Purpose::Refresh));
                }
                PendingDialog::Remove { id } => {
                    self.queue
                        .push_back((Action::ModelRemove { id }, Purpose::Refresh));
                }
            }
        }
        self.pump(ctx);
    }

    /// Append one line to the message log (capped).
    pub(crate) fn log_line(&mut self, line: String) {
        const MAX: usize = 200;
        if self.log.len() >= MAX {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }

    /// The status bar: the running job with its progress and a Cancel button,
    /// else the last outcome message.
    fn status_bar(&mut self, ui: &mut Ui) {
        if let Some((cli, _)) = self.dispatcher.running() {
            let (stage, fraction, message) = self
                .progress
                .clone()
                .unwrap_or_else(|| (String::new(), None, "working…".to_string()));
            let label = if stage.is_empty() {
                cli.to_string()
            } else {
                format!("{cli} · {stage}")
            };
            let out = StatusProgress::new(label, fraction.map(|f| f as f32))
                .cancel("Cancel")
                .show(ui);
            if out.cancelled {
                self.dispatcher.cancel();
            }
            if !message.is_empty() {
                StatusMessage::new(message).show(ui);
            }
        } else if let Some((ok, message)) = &self.last_message {
            StatusMessage::new(message.clone())
                .tone(if *ok { Tone::Good } else { Tone::Bad })
                .show(ui);
        } else {
            StatusMessage::new("Ready").show(ui);
        }
    }

    /// First run: nothing narrates until the narrator and the ready voices are
    /// downloaded, so say so above every panel with one button that opens the
    /// download confirmation (names, sizes, licences) for them.
    fn first_run_notice(&mut self, ui: &mut Ui) {
        let base_missing = self.models.iter().any(|row| {
            row.id == vxa_core::training::DEFAULT_BASE_MODEL && row.state != "installed"
        });
        if !base_missing {
            return;
        }
        Notice::new(
            Tone::Warn,
            "Narration needs the Qwen3-TTS narrator and the ready voices (about 4.8 GB, free licences). Nothing is downloaded without your OK.",
        )
        .show(ui);
        let busy = self.dispatcher.busy();
        if Button::new("Get the models…")
            .variant(Variant::PRIMARY)
            .enabled(!busy)
            .show(ui)
            .clicked()
        {
            self.panel = Panel::Models;
            self.needs_feature = "all-ready-voices".to_string();
            self.queue.push_back((
                Action::ModelNeeds {
                    feature: "all-ready-voices".to_string(),
                },
                Purpose::ConfirmNeeds {
                    feature: "all-ready-voices".to_string(),
                },
            ));
        }
    }

    /// The tab strip over the seven panels, then the shown panel in a
    /// scrolling stack.
    fn main_body(&mut self, ui: &mut Ui) {
        self.first_run_notice(ui);
        let source =
            keyed(&Panel::ALL, |panel| *panel).with_text(|panel| Cow::Borrowed(panel.title()));
        let out = TabStrip::new("Panels")
            .kind(TabKind::Panel)
            .shown(self.panel)
            .show_items(ui, &source, &mut |key, _| Tab::new(key.title()));
        // A click on another tab arrives as a Selection change (Picked only
        // fires for the tab already shown); the overflow menu reports `picked`.
        for event in &out.response.events {
            match event {
                CollectionEvent::Selection {
                    change: SelectionChange::Set(keys),
                    ..
                } => {
                    if let Some(key) = keys.last() {
                        self.panel = *key;
                    }
                }
                CollectionEvent::Picked { key, .. } => self.panel = *key,
                _ => {}
            }
        }
        if let Some(key) = out.picked {
            self.panel = key;
        }
        if !out.response.events.is_empty() {
            ui.ctx().request_repaint();
        }
        Stack::new()
            .fill()
            .scroll(Scroll::vertical())
            .show(ui, |ui, _| match self.panel {
                Panel::Project => self.project_panel(ui),
                Panel::Voices => self.voices_panel(ui),
                Panel::Narrate => self.narrate_panel(ui),
                Panel::Export => self.export_panel(ui),
                Panel::Models => self.models_panel(ui),
                Panel::Settings => self.settings_panel(ui),
                Panel::Training => self.training_panel(ui),
            });
    }
}

impl ShellApp for App {
    fn frame_input(&mut self) -> FrameInput {
        FrameInput::new(self.env.clone())
    }

    fn logic(&mut self, ctx: &egui::Context) {
        self.drain_events(ctx);
        self.pump(ctx);
        if self.dispatcher.busy() {
            ctx.request_repaint();
        }
        if self.close_when_idle && !self.dispatcher.busy() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.drain_events(ui.ctx());
        AppShell::new(WindowKey::main())
            .body_label("Audiobook builder")
            .status(true, |_| None, |ui, _cx, app: &mut App| app.status_bar(ui))
            .body(|ui, _cx, app: &mut App| app.main_body(ui))
            .show(ui, self);
        self.dialogs.run(ui);
        self.handle_dialog_results(ui.ctx());
        self.pump(ui.ctx());
    }

    fn close_requested(&mut self) -> CloseDecision {
        self.dispatcher.cancel();
        CloseDecision::Close
    }
}

/// `Some` of the trimmed text, or `None` when it is empty.
pub(crate) fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// A byte count as a short human string ("1.2 MB", "340 KB").
/// The words a user sees for a `model needs` feature id.
pub(crate) fn feature_label(feature: &str, voices: &[VoiceRow]) -> String {
    match feature {
        "all-ready-voices" => "Narration with the ready voices".to_string(),
        "llm" => "The text LLM".to_string(),
        other => match other.strip_prefix("narrate:") {
            Some(id) => {
                let name = voices
                    .iter()
                    .find(|voice| voice.id == id)
                    .map_or(id, |voice| voice.name.as_str());
                format!("Narration with {name}")
            }
            None => other.to_string(),
        },
    }
}

pub(crate) fn fmt_bytes(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
    } else if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    } else if bytes >= 1_000 {
        format!("{:.0} KB", bytes as f64 / 1_000.0)
    } else {
        format!("{bytes} B")
    }
}

fn str_field(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn opt_str_field(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string)
}
