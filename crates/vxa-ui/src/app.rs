//! The application state and the [`ShellApp`] driving the window.
//!
//! The window never runs an action itself: buttons, menus and script steps
//! queue [`Action`]s, [`App::pump`] hands them one at a time to the
//! [`Dispatcher`](crate::dispatch::Dispatcher), and the outcomes come back
//! over the job channel and are applied here.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Instant;

use craft_theme::ThemeDef;
use craft_theme::variant::Tone;
use craft_ui::bars::{StatusMessage, StatusProgress};
use craft_ui::contract::{Props as _, Show as _};
use craft_ui::dialog::{DialogHost, DialogResult, PromptChoice, StandardPrompt};
use craft_ui::display::Divider;
use craft_ui::menu::{Menu, MenuBar, MenuItem, MenuTitle};
use craft_ui::runtime::env::{Label, RootEnv, WindowKey};
use craft_ui::runtime::frame::FrameInput;
use craft_ui::runtime::toast::{self, Toast};
use craft_ui::shell::app::ShellApp;
use craft_ui::shell::embed::CloseDecision;
use craft_ui::shell::{AppShell, Slot, SlotSize};
use egui::Ui;
use serde_json::Value;
use vxa_core::actions::{Action, Outcome};
use vxa_core::settings::ADVANCED_KEYS;

use crate::dispatch::{Dispatcher, JobEvent, Purpose, cli_path};
use crate::i18n::{self, Lang, t, tf};
use crate::pages::{Page, SettingsTab};
use crate::prefs::{ThemeMode, UiPrefs};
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
    /// `--page`: the page to open on (book, voices, training, models,
    /// settings, storage).
    pub page: Option<String>,
}

/// The project summary shown on the Book page (from `project show`).
pub(crate) struct ProjectInfo {
    pub title: String,
    pub language: String,
    pub voice: Option<String>,
    pub preset: String,
    pub dir: String,
    /// The book's own model choice (`auto`, `base`, `ru`), `None` = follow Settings.
    pub tts_model: Option<String>,
}

/// One chapter of the Book page.
pub(crate) struct ChapterRow {
    pub index: u32,
    pub title: String,
    pub audio: Option<String>,
    /// Saved as an audiobook; the working audio was deleted.
    pub exported: bool,
}

/// One voice card (from `voice list`).
pub(crate) struct VoiceRow {
    pub id: String,
    pub name: String,
    pub gender: String,
    pub language: String,
    pub license: String,
    pub licence_tag: Option<String>,
    pub ready: bool,
    pub installed: bool,
    pub reader: String,
    /// Natural reading pace: `calm`, `medium`, `brisk` or empty.
    pub pace: String,
    /// Added (trained or imported) voices carry their package path.
    pub package: Option<String>,
    pub model_id: String,
}

/// One model card (from `model list`).
pub(crate) struct ModelRow {
    pub id: String,
    pub label: String,
    pub purpose: String,
    pub size: u64,
    pub license: String,
    pub licence_tag: Option<String>,
    pub state: String,
    /// Bytes an interrupted download already has on disk (`.partial` files).
    pub partial: u64,
    /// Bytes still to download (files other models already brought are not counted).
    pub missing: u64,
}

/// One row of the Storage page (from `storage show`).
pub(crate) struct StorageRow {
    pub key: String,
    pub path: String,
    pub size: u64,
    pub free: Option<u64>,
    pub changeable: bool,
    pub note: String,
}

/// The model being downloaded, for its card's speed and time left.
pub(crate) struct DownloadTrack {
    pub id: String,
    pub size: u64,
    pub started_bytes: u64,
    pub started: Instant,
    pub bytes: u64,
    pub speed: f64,
}

/// A finished job whose folder the page offers to open.
pub(crate) struct ResultBar {
    pub page: Page,
    pub text: String,
    pub path: PathBuf,
}

/// The path dialog that is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathDialog {
    NewProject,
    OpenProject,
    ImportText,
    Export,
    AddVoice,
    ModelsDir,
    ProjectsDir,
}

/// The fields of the path dialogs.
#[derive(Default)]
pub(crate) struct PathForm {
    pub path: String,
    pub title: String,
    pub name: String,
    pub gender: String,
    pub language: String,
    pub license: String,
    pub error: Option<String>,
}

/// The confirmation a prompt answer belongs to.
pub(crate) enum PendingDialog {
    /// Download exactly these model ids (confirmed in the needs dialog).
    Download { ids: Vec<String> },
    /// Remove this model (confirmed in the delete prompt).
    Remove { id: String },
    /// Delete this voice.
    RemoveVoice { id: String },
    /// Clear the cache although a job could resume from it.
    ClearCache,
    /// Change the models folder to this one (the files move with it, or not).
    MoveModels { to: PathBuf },
    /// The optional Russian model offer for the book in this folder.
    RussianOffer { dir: String, ids: Vec<String> },
}

/// A command from the menu bar or a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuCmd {
    Go(Page),
    Path(PathDialog),
    ShowProjectFolder,
    Storage,
    About,
    Licences,
    Theme(ThemeMode),
    Language(Lang),
    ToggleCompact,
    Quit,
}

/// The whole window state. Pages read and edit the fields; actions are
/// queued in `queue` and run one at a time by the dispatcher.
pub struct App {
    env: RootEnv,
    theme: Option<Arc<ThemeDef>>,
    pub(crate) prefs: UiPrefs,
    pub(crate) dispatcher: Dispatcher,
    pub(crate) dialogs: DialogHost,
    pub(crate) queue: VecDeque<(Action, Purpose)>,
    pub(crate) page: Page,
    pub(crate) settings_tab: SettingsTab,
    /// The first model list decides the start page (Models on first run).
    start_page_chosen: bool,

    pub(crate) script: Option<ScriptRunner>,
    pub(crate) exit_when_done: bool,
    pub(crate) exit_code: Arc<AtomicI32>,
    pub(crate) close_when_idle: bool,

    // Book.
    pub(crate) project_dir: String,
    pub(crate) project: Option<ProjectInfo>,
    pub(crate) chapters: Vec<ChapterRow>,
    pub(crate) chapter_n: Option<u32>,
    pub(crate) split_mode: String,
    /// The book's stress dictionary (`stress list`): word -> marked form.
    pub(crate) stress_words: BTreeMap<String, String>,
    pub(crate) stress_word: String,
    pub(crate) stress_form: String,
    pub(crate) stress_error: Option<String>,
    /// The last "Show marks" result.
    pub(crate) stress_preview: Option<String>,
    /// What the narration will use for this book (`project model`).
    pub(crate) model_note: Option<String>,
    /// Books the Russian-model offer was already shown for in this session.
    pub(crate) russian_asked: std::collections::BTreeSet<String>,
    /// The "Russian narration (optional)" box of the download list.
    pub(crate) pick_russian: bool,
    pub(crate) progress: Option<(String, Option<f64>, String)>,
    pub(crate) log: VecDeque<String>,
    pub(crate) export_format: String,

    // Voices.
    pub(crate) voices: Vec<VoiceRow>,

    // Models.
    pub(crate) models: Vec<ModelRow>,
    pub(crate) pending_dialog: Option<PendingDialog>,
    pub(crate) download: Option<DownloadTrack>,

    // Settings.
    pub(crate) settings: BTreeMap<String, String>,
    pub(crate) set_preset: String,
    pub(crate) set_tts_model: String,
    pub(crate) set_pace: String,
    pub(crate) set_tempo: String,
    pub(crate) set_tempo_fine: String,
    pub(crate) set_pause_sentence: String,
    pub(crate) set_pause_paragraph: String,
    pub(crate) set_seed: String,
    pub(crate) set_engine: String,
    pub(crate) set_device: String,
    pub(crate) set_gpu_backend: String,
    pub(crate) set_python: String,
    pub(crate) set_mdl: String,
    pub(crate) advanced_edit: BTreeMap<String, String>,
    pub(crate) preset_values: Option<Value>,
    pub(crate) worker_info: Option<String>,
    pub(crate) storage: Vec<StorageRow>,

    // Training.
    /// The training guide.
    pub(crate) wiz: crate::pages::training::Wizard,
    pub(crate) tr_license: String,
    pub(crate) tr_rank: Option<f64>,
    pub(crate) tr_alpha: Option<f64>,
    pub(crate) tr_lr: Option<f64>,
    pub(crate) tr_epochs: Option<f64>,
    pub(crate) tr_batch: Option<f64>,
    pub(crate) tr_grad_accum: Option<f64>,
    pub(crate) tr_adapter_scale: Option<f64>,
    pub(crate) training_state: Option<String>,

    // Dialogs and notices.
    pub(crate) path_dialog: Option<PathDialog>,
    pub(crate) path_form: PathForm,
    pub(crate) picker: Option<crate::picker::Picker>,
    /// A file is being dragged over the window.
    pub(crate) drop_hover: bool,
    /// Screenshots: show the drop hint without a real drag (`VXA_UI_DEMO=drop`).
    pub(crate) demo_drop: Option<()>,
    pub(crate) models_move: Option<crate::files::ModelsMove>,
    pub(crate) dismissed: BTreeSet<&'static str>,
    pub(crate) result_bar: Option<ResultBar>,

    /// The last outcome message, for the status bar.
    pub(crate) last_message: Option<(bool, String)>,
    pub(crate) show_about: bool,
    pub(crate) show_licences: bool,
}

impl App {
    pub fn new(args: AppArgs) -> Self {
        let script_mode = args.script.is_some();
        let prefs = UiPrefs::load();
        i18n::set_lang(prefs.language);
        let theme = crate::prefs::fluent_theme();
        if !script_mode {
            // Stale job folders of failed runs older than a week go first.
            let _ = vxa_core::jobs::purge_stale();
        }
        let mut app = App {
            env: RootEnv::default(),
            theme,
            prefs,
            dispatcher: Dispatcher::new(script_mode),
            dialogs: DialogHost::new(),
            queue: VecDeque::new(),
            page: args
                .page
                .as_deref()
                .and_then(Page::from_arg)
                .unwrap_or(Page::Book),
            settings_tab: if args.page.as_deref() == Some("storage") {
                SettingsTab::Storage
            } else {
                SettingsTab::General
            },
            start_page_chosen: args.page.is_some(),
            script: args
                .script
                .map(|steps| ScriptRunner::new(steps, args.project.clone())),
            exit_when_done: args.exit_when_done,
            exit_code: args.exit_code,
            close_when_idle: false,
            project_dir: args.project.to_string_lossy().into_owned(),
            project: None,
            chapters: Vec::new(),
            chapter_n: None,
            split_mode: "auto".to_string(),
            stress_words: BTreeMap::new(),
            stress_word: String::new(),
            stress_form: String::new(),
            stress_error: None,
            stress_preview: None,
            model_note: None,
            russian_asked: std::collections::BTreeSet::new(),
            pick_russian: false,
            progress: None,
            log: VecDeque::new(),
            export_format: "mp3".to_string(),
            voices: Vec::new(),
            models: Vec::new(),
            pending_dialog: None,
            download: None,
            settings: BTreeMap::new(),
            set_preset: "balanced".to_string(),
            set_tts_model: "auto".to_string(),
            set_pace: String::new(),
            set_tempo: "thoughtful".to_string(),
            set_tempo_fine: String::new(),
            set_pause_sentence: String::new(),
            set_pause_paragraph: String::new(),
            set_seed: String::new(),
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
            storage: Vec::new(),
            wiz: crate::pages::training::Wizard::default(),
            tr_license: "CC0-1.0".to_string(),
            tr_rank: Some(32.0),
            tr_alpha: Some(128.0),
            tr_lr: Some(2e-6),
            tr_epochs: Some(2.0),
            tr_batch: Some(1.0),
            tr_grad_accum: Some(8.0),
            tr_adapter_scale: Some(0.5),
            training_state: None,
            path_dialog: None,
            path_form: PathForm::default(),
            picker: None,
            drop_hover: false,
            demo_drop: (std::env::var("VXA_UI_DEMO").as_deref() == Ok("drop")).then_some(()),
            models_move: None,
            dismissed: BTreeSet::new(),
            result_bar: None,
            last_message: None,
            show_about: false,
            show_licences: false,
        };
        app.apply_prefs();
        if !script_mode {
            app.queue_probes();
        }
        if let Ok(path) = std::env::var("VXA_UI_DEMO_WIZARD") {
            app.load_wizard_demo(std::path::Path::new(&path));
        }
        app
    }

    /// Put the theme, mode and language of `prefs` into the root env.
    pub(crate) fn apply_prefs(&mut self) {
        let mut env = RootEnv::default().mode(self.prefs.theme.choice());
        if let Some(theme) = &self.theme {
            env = env.library_theme(Arc::clone(theme));
        }
        self.env = env;
        i18n::set_lang(self.prefs.language);
    }

    /// Change the preferences, apply them live and save them.
    pub(crate) fn set_prefs(&mut self, change: impl FnOnce(&mut UiPrefs)) {
        change(&mut self.prefs);
        self.apply_prefs();
        self.prefs.save();
    }

    /// The startup reads: settings, the project (when there is one), voices,
    /// models, storage and the training status. Failures are silent (probes).
    fn queue_probes(&mut self) {
        self.queue_once(Action::SettingsList, Purpose::Probe);
        self.queue_project_reads();
        self.queue_once(
            Action::VoiceList {
                gender: None,
                ready_only: false,
            },
            Purpose::Probe,
        );
        self.queue_once(Action::ModelList, Purpose::Probe);
        self.queue_once(Action::StorageShow, Purpose::Probe);
    }

    /// Read the project and its chapters again.
    pub(crate) fn queue_project_reads(&mut self) {
        // No book open yet (first start): nothing to read, and nothing to complain about.
        if !self.project_path().join("project.json").is_file() {
            return;
        }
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
            Action::StressList {
                dir: self.project_path(),
            },
            Purpose::Probe,
        );
        self.queue_once(
            Action::ProjectModel {
                dir: self.project_path(),
                choice: None,
                declined: None,
            },
            Purpose::RussianOffer,
        );
    }

    /// The first words of the book, for "Show marks".
    pub(crate) fn chapter_sample(&self) -> String {
        vxa_core::project::Project::open(&self.project_path())
            .ok()
            .map_or_default(|project| {
                vxa_core::actions::project_text_sample(&project)
                    .chars()
                    .take(400)
                    .collect()
            })
    }

    /// The project folder in use.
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
            self.download = match &action {
                Action::ModelDownload { ids, yes: true } if ids.len() == 1 => {
                    let row = self.models.iter().find(|row| row.id == ids[0]);
                    let size = row.map_or(0, |row| row.size);
                    let have = row.map_or(0, |row| row.partial);
                    Some(DownloadTrack {
                        id: ids[0].clone(),
                        size,
                        started_bytes: have,
                        started: Instant::now(),
                        bytes: have,
                        speed: 0.0,
                    })
                }
                _ => None,
            };
            self.dispatcher.dispatch(ctx, action, purpose);
        }
    }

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
                    mut stage,
                    fraction,
                    mut message,
                } => {
                    if stage == "move-models" {
                        // Blob names are hashes: show their ends, not a wrapped line.
                        stage.clear();
                        message = crate::files::short_name(&message);
                    }
                    if let (Some(track), Some(fraction)) = (self.download.as_mut(), fraction) {
                        let bytes = (fraction.clamp(0.0, 1.0) * track.size as f64) as u64;
                        track.bytes = bytes.max(track.started_bytes);
                        let secs = track.started.elapsed().as_secs_f64();
                        if secs > 0.5 {
                            track.speed = (track.bytes - track.started_bytes) as f64 / secs;
                        }
                    }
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

    /// Apply one finished job: status, toasts, page data, follow-up reads.
    fn on_done(
        &mut self,
        ctx: &egui::Context,
        cli: &'static str,
        purpose: Purpose,
        outcome: Outcome,
    ) {
        self.progress = None;
        if cli == "model download" {
            self.download = None;
        }
        let message = i18n::localize(&outcome.message);
        let message = {
            let mut chars = message.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + chars.as_str()
            })
        };
        // Background reads (probes, the book's model check) keep the status bar quiet.
        if !matches!(purpose, Purpose::Probe | Purpose::RussianOffer) {
            self.last_message = Some((outcome.ok, message.clone()));
        }
        self.log_line(format!("{cli}: {}", outcome.message));
        if outcome.code == 3 && !matches!(purpose, Purpose::Probe) {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(t(
                    "Stopped. What was done so far is kept, so the next run continues.",
                ))
                .tone(Tone::Info),
            );
        } else if !outcome.ok && !matches!(purpose, Purpose::Probe) && !purpose.is_wizard() {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(message.clone()).tone(Tone::Bad),
            );
        }
        if outcome.ok
            && matches!(
                cli,
                "model download"
                    | "voice import"
                    | "voice remove"
                    | "storage clear-cache"
                    | "storage set-models-dir"
            )
        {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(message.clone()).tone(Tone::Good),
            );
        }
        if outcome.ok
            && cli == "voice preview"
            && !matches!(purpose, Purpose::Script { .. })
            && let Some(out) = outcome.data.get("out").and_then(Value::as_str)
        {
            self.open_file(ctx, std::path::Path::new(out));
        }
        if outcome.ok {
            self.apply_data(cli, &outcome);
            if !matches!(purpose, Purpose::Script { .. }) {
                self.follow_up(cli, &purpose, &outcome);
            }
        }
        match purpose {
            Purpose::AfterProjectChange => {
                if outcome.ok {
                    if let Some(dir) = outcome.data.get("dir").and_then(Value::as_str) {
                        self.project_dir = dir.to_string();
                    }
                    self.queue_project_reads();
                }
            }
            Purpose::AfterVoicePick => {
                if outcome.ok {
                    self.queue_project_reads();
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
            Purpose::AfterVoiceChange => {
                self.queue_once(
                    Action::VoiceList {
                        gender: None,
                        ready_only: false,
                    },
                    Purpose::Probe,
                );
                self.queue_once(Action::ModelList, Purpose::Probe);
                self.queue_once(Action::StorageShow, Purpose::Probe);
            }
            Purpose::AfterStorageChange => {
                self.queue_once(Action::StorageShow, Purpose::Probe);
                self.queue_once(Action::ModelList, Purpose::Probe);
            }
            Purpose::Result => {}
            Purpose::ConfirmNeeds { feature } => self.open_needs_dialog(ctx, &feature, &outcome),
            Purpose::AfterStress => {
                if outcome.ok {
                    self.stress_error = None;
                    self.queue_once(
                        Action::StressList {
                            dir: self.project_path(),
                        },
                        Purpose::Probe,
                    );
                } else {
                    self.stress_error = Some(i18n::localize(&outcome.message));
                }
            }
            Purpose::RussianOffer => {
                let dir = self.project_dir.clone();
                if outcome.ok
                    && outcome
                        .data
                        .get("offer_download")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    && !self.russian_asked.contains(&dir)
                {
                    self.queue.push_back((
                        Action::ModelNeeds {
                            feature: vxa_core::tts_model::RU_FEATURE.to_string(),
                        },
                        Purpose::ConfirmRussian { dir },
                    ));
                }
            }
            Purpose::ConfirmRussian { dir } => self.open_russian_offer(ctx, &dir, &outcome),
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
            Purpose::WizardCheck => {
                self.wiz.checking = false;
                if outcome.ok {
                    self.wiz.check = Some(Value::Object(outcome.data.clone()));
                } else if outcome.code != 3 {
                    self.wiz.error = Some(crate::pages::training::friendly_error(&outcome.message));
                }
            }
            Purpose::WizardTrain => {
                if cli == "training start" || !outcome.ok {
                    self.wiz.training_since = None;
                }
                if !outcome.ok {
                    // A failed config skips the start queued after it.
                    self.queue
                        .retain(|(_, p)| !matches!(p, Purpose::WizardTrain));
                    if outcome.code != 3 {
                        self.wiz.error =
                            Some(crate::pages::training::friendly_error(&outcome.message));
                    }
                } else if cli == "training start" {
                    let name = self.wiz.name.trim().to_string();
                    let id = vxa_core::training::voice_id(&name);
                    self.wiz.voice_id = Some(id.clone());
                    self.wiz.step = 5;
                    self.queue_samples(&id);
                    self.queue_once(
                        Action::VoiceList {
                            gender: None,
                            ready_only: false,
                        },
                        Purpose::Probe,
                    );
                }
            }
            Purpose::WizardSample { mode } => {
                if outcome.ok
                    && let Some(out) = outcome.data.get("out").and_then(Value::as_str)
                {
                    self.wiz.samples.push((mode, PathBuf::from(out)));
                }
            }
            Purpose::Probe | Purpose::Refresh => {}
        }
    }

    /// The reads a finished job makes stale, and the result bars.
    fn follow_up(&mut self, cli: &str, purpose: &Purpose, outcome: &Outcome) {
        match cli {
            "model download" | "model remove" => {
                self.queue_once(Action::ModelList, Purpose::Probe);
                self.queue_once(
                    Action::VoiceList {
                        gender: None,
                        ready_only: false,
                    },
                    Purpose::Probe,
                );
                self.queue_once(Action::StorageShow, Purpose::Probe);
            }
            "narrate chapter" | "narrate book" => {
                self.queue_project_reads();
                let out = outcome
                    .data
                    .get("out")
                    .and_then(Value::as_str)
                    .map_or_else(|| self.project_path().join("audio"), PathBuf::from);
                self.result_bar = Some(ResultBar {
                    page: Page::Book,
                    text: t("Narration finished. The audio is in the project's audio folder; temporary files were removed.").to_string(),
                    path: out,
                });
            }
            "export" => {
                if let Some(out) = outcome.data.get("out").and_then(Value::as_str) {
                    self.result_bar = Some(ResultBar {
                        page: Page::Book,
                        text: tf("Exported to {}", &[&out]),
                        path: PathBuf::from(out),
                    });
                }
            }
            "training start" if matches!(purpose, Purpose::Result) => {
                self.queue_once(
                    Action::TrainingStatus {
                        dir: self.project_path(),
                    },
                    Purpose::Probe,
                );
                if let Some(dir) = outcome.data.get("output_dir").and_then(Value::as_str) {
                    self.result_bar = Some(ResultBar {
                        page: Page::Training,
                        text: t("The voice is trained and added to Voices. The project's trained folder keeps the voice package and a short log.").to_string(),
                        path: PathBuf::from(dir),
                    });
                }
                self.queue_once(
                    Action::VoiceList {
                        gender: None,
                        ready_only: false,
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

    /// Apply the data of a successful outcome to the page state.
    fn apply_data(&mut self, cli: &str, outcome: &Outcome) {
        let data = &outcome.data;
        match cli {
            "project show" | "project open" => {
                self.project = Some(ProjectInfo {
                    title: str_field(data.get("title")),
                    language: str_field(data.get("language")),
                    voice: opt_str_field(data.get("voice")),
                    preset: str_field(data.get("preset")),
                    dir: str_field(data.get("dir")),
                    tts_model: opt_str_field(data.get("tts_model")),
                });
            }
            "stress list" => {
                self.stress_words =
                    data.get("words")
                        .and_then(Value::as_object)
                        .map_or_default(|map| {
                            map.iter()
                                .map(|(k, v)| {
                                    (k.clone(), v.as_str().unwrap_or_default().to_string())
                                })
                                .collect()
                        });
            }
            "stress preview" => {
                self.stress_preview = Some(str_field(data.get("text")));
            }
            "stress set" => {
                self.stress_error = None;
                self.stress_word.clear();
                self.stress_form.clear();
            }
            "project model" => {
                let model = str_field(data.get("model"));
                let note = str_field(data.get("note"));
                self.model_note = Some(if !note.is_empty() {
                    i18n::localize(&note)
                } else if model == vxa_core::tts_model::RU_MODEL {
                    t("This book is narrated with the Russian model and stress marks.").to_string()
                } else {
                    t("This book is narrated with the base model.").to_string()
                });
            }
            "chapters list" => {
                self.chapters = data
                    .get("chapters")
                    .and_then(Value::as_array)
                    .map_or_default(|rows| {
                        rows.iter()
                            .map(|row| ChapterRow {
                                index: row.get("index").and_then(Value::as_u64).unwrap_or(0) as u32,
                                title: str_field(row.get("title")),
                                audio: opt_str_field(row.get("audio")),
                                exported: row
                                    .get("exported")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                            })
                            .collect()
                    });
                if self
                    .chapter_n
                    .is_none_or(|n| n as usize > self.chapters.len())
                {
                    self.chapter_n = self
                        .chapters
                        .iter()
                        .find(|row| row.audio.is_none())
                        .or(self.chapters.first())
                        .map(|row| row.index);
                }
            }
            "voice list" => {
                let catalog = vxa_core::voices::list(None, false).unwrap_or_default();
                self.voices = data
                    .get("voices")
                    .and_then(Value::as_array)
                    .map_or_default(|rows| {
                        rows.iter()
                            .map(|row| {
                                let id = str_field(row.get("id"));
                                let known = catalog.iter().find(|voice| voice.id == id);
                                VoiceRow {
                                    name: str_field(row.get("name")),
                                    gender: str_field(row.get("gender")),
                                    language: str_field(row.get("language")),
                                    license: str_field(row.get("license")),
                                    licence_tag: opt_str_field(row.get("licence_tag")),
                                    ready: row
                                        .get("ready")
                                        .and_then(Value::as_bool)
                                        .unwrap_or(false),
                                    installed: row
                                        .get("installed")
                                        .and_then(Value::as_bool)
                                        .unwrap_or(false),
                                    reader: known.map_or_default(|v| v.reader.clone()),
                                    pace: str_field(row.get("pace")),
                                    package: known
                                        .map(|v| v.package.clone())
                                        .filter(|p| !p.is_empty()),
                                    model_id: known.map_or_default(|v| v.model_id.clone()),
                                    id,
                                }
                            })
                            .collect()
                    });
            }
            "model list" => {
                let partials = partial_bytes();
                self.models = data
                    .get("models")
                    .and_then(Value::as_array)
                    .map_or_default(|rows| {
                        rows.iter()
                            .map(|row| {
                                let id = str_field(row.get("id"));
                                ModelRow {
                                    label: str_field(row.get("label")),
                                    purpose: str_field(row.get("purpose")),
                                    size: row.get("size").and_then(Value::as_u64).unwrap_or(0),
                                    missing: row
                                        .get("missing_bytes")
                                        .and_then(Value::as_u64)
                                        .unwrap_or(0),
                                    license: str_field(row.get("license")),
                                    licence_tag: opt_str_field(row.get("licence_tag")),
                                    state: str_field(row.get("state")),
                                    partial: partials.get(&id).copied().unwrap_or(0),
                                    id,
                                }
                            })
                            .collect()
                    });
                if !self.start_page_chosen {
                    self.start_page_chosen = true;
                    if self.narrator_missing() {
                        self.page = Page::Models;
                    }
                }
            }
            "storage show" => {
                self.storage = data
                    .get("locations")
                    .and_then(Value::as_array)
                    .map_or_default(|rows| {
                        rows.iter()
                            .map(|row| StorageRow {
                                key: str_field(row.get("key")),
                                path: str_field(row.get("path")),
                                size: row.get("size").and_then(Value::as_u64).unwrap_or(0),
                                free: row.get("free").and_then(Value::as_u64),
                                changeable: row
                                    .get("changeable")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                                note: str_field(row.get("note")),
                            })
                            .collect()
                    });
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
                let get = |key: &str| self.settings.get(key).cloned().unwrap_or_default();
                self.set_preset = Some(get("preset"))
                    .filter(|p| !p.is_empty())
                    .unwrap_or_else(|| "balanced".to_string());
                self.set_tts_model = Some(get("tts_model"))
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| "auto".to_string());
                self.set_pace = get("pace");
                self.set_tempo = Some(get("tempo"))
                    .filter(|m| vxa_core::settings::TEMPO_MODES.contains(&m.as_str()))
                    .unwrap_or_else(|| vxa_core::settings::DEFAULT_TEMPO.to_string());
                self.set_tempo_fine = get("tempo_fine");
                self.set_pause_sentence = get("pause_sentence_ms");
                self.set_pause_paragraph = get("pause_paragraph_ms");
                self.set_seed = get("seed");
                self.set_engine = get("engine");
                self.set_device = get("device");
                self.set_gpu_backend = get("gpu_backend");
                self.set_python = get("python");
                self.set_mdl = get("mdl");
                for key in ADVANCED_KEYS {
                    let value = get(&format!("advanced.{key}"));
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
                    .map_or_default(|engines| {
                        engines
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    });
                self.worker_info = Some(engines);
            }
            _ => {}
        }
    }

    /// The narrator (base model) is not installed: nothing can narrate yet.
    pub(crate) fn narrator_missing(&self) -> bool {
        self.models
            .iter()
            .any(|row| row.id == vxa_core::training::DEFAULT_BASE_MODEL && row.state != "installed")
    }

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
                Toast::new(tf(
                    "{}: everything is installed",
                    &[&feature_label(feature, &self.voices)],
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
        let prompt = StandardPrompt::custom(tf(
            "{} needs {} more download(s), {} in total, into the shared VOXPrint model folder ({}). Download them now?",
            &[
                &what,
                &count,
                &fmt_bytes(total),
                &vxa_core::paths::models_dir().display(),
            ],
        ))
        .title(t("Download models"))
        .lines(lines)
        .button(PromptChoice::Proceed, t("Download"))
        .button(PromptChoice::Cancel, t("Cancel"));
        if self.dialogs.open_unless_open_in(ctx, prompt).is_ok() {
            self.pending_dialog = Some(PendingDialog::Download { ids });
        }
    }

    /// The optional Russian model offer: the book is Russian and the model is
    /// not installed. Download / Use base model (with the "Don't show again"
    /// box: stop asking for this book) / Not now.
    fn open_russian_offer(&mut self, ctx: &egui::Context, dir: &str, outcome: &Outcome) {
        if !outcome.ok || self.russian_asked.contains(dir) {
            return;
        }
        let rows: Vec<Value> = outcome
            .data
            .get("parts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let ids: Vec<String> = rows
            .iter()
            .filter_map(|row| row.get("id").and_then(Value::as_str).map(str::to_string))
            .collect();
        if ids.is_empty() {
            return;
        }
        let total: u64 = rows
            .iter()
            .map(|row| {
                row.get("missing_bytes")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
            })
            .sum();
        let lines: Vec<Label> = rows
            .iter()
            .map(|row| {
                let label = row.get("label").and_then(Value::as_str).unwrap_or("model");
                let size = fmt_bytes(
                    row.get("missing_bytes")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                );
                let license = row
                    .get("license")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                Label::from(format!("{label} — {size} — {license}"))
            })
            .collect();
        let prompt = StandardPrompt::custom(tf(
            "This book is in Russian. A Russian narration model follows the stress marks and reads Russian more naturally. It is an optional download of {} into the shared VOXPrint model folder ({}). Without it the regular model reads the book.",
            &[&fmt_bytes(total), &vxa_core::paths::models_dir().display()],
        ))
        .title(t("Russian narration model"))
        .lines(lines)
        .button(PromptChoice::Proceed, t("Download"))
        .button(PromptChoice::Alternate, t("Use base model"))
        .button(PromptChoice::Cancel, t("Not now"))
        .dont_show_again();
        if self.dialogs.open_unless_open_in(ctx, prompt).is_ok() {
            self.russian_asked.insert(dir.to_string());
            self.pending_dialog = Some(PendingDialog::RussianOffer {
                dir: dir.to_string(),
                ids,
            });
        }
    }

    /// Open the delete confirmation for one model.
    pub(crate) fn open_remove_dialog(&mut self, ctx: &egui::Context, id: String, label: String) {
        let prompt = StandardPrompt::confirm_delete([label], 1);
        if self.dialogs.open_unless_open_in(ctx, prompt).is_ok() {
            self.pending_dialog = Some(PendingDialog::Remove { id });
        }
    }

    /// Open the delete confirmation for one voice. A built-in voice says it
    /// can be downloaded again on the Downloads page.
    pub(crate) fn open_remove_voice_dialog(&mut self, ctx: &egui::Context, id: String) {
        let Some(voice) = self.voices.iter().find(|voice| voice.id == id) else {
            return;
        };
        let added = voice.package.is_some();
        let line = if added {
            t(
                "The voice is removed from the voice store. A package that lives in a project's trained folder stays there.",
            )
        } else {
            t(
                "The voice files are removed from the model store. You can download the voice again on the Downloads page.",
            )
        };
        let prompt = StandardPrompt::custom(tf("Delete the voice «{}»?", &[&voice.name]))
            .title(t("Delete voice"))
            .lines([Label::from(line.to_string())])
            .button(PromptChoice::Proceed, t("Delete"))
            .button(PromptChoice::Cancel, t("Cancel"));
        if self.dialogs.open_unless_open_in(ctx, prompt).is_ok() {
            self.pending_dialog = Some(PendingDialog::RemoveVoice { id });
        }
    }

    /// Clear the cache; confirm first when a stopped job could resume from it.
    pub(crate) fn clear_cache(&mut self, ctx: &egui::Context) {
        let resumable = self
            .storage
            .iter()
            .any(|row| row.key == "cache" && row.note == "resumable");
        if !resumable {
            self.queue
                .push_back((Action::StorageClearCache, Purpose::AfterStorageChange));
            return;
        }
        let prompt = StandardPrompt::custom(t(
            "A stopped narration or training can still continue from the cache.",
        ))
        .title(t("Clear the cache?"))
        .lines([Label::from(t(
            "If you clear it, that job starts again from the beginning next time.",
        ))])
        .button(PromptChoice::Proceed, t("Clear"))
        .button(PromptChoice::Cancel, t("Cancel"));
        if self.dialogs.open_unless_open_in(ctx, prompt).is_ok() {
            self.pending_dialog = Some(PendingDialog::ClearCache);
        }
    }

    /// Apply the answers of closed prompts: a confirmed action is queued;
    /// anything else (Cancel, Escape, close) does nothing.
    fn handle_dialog_results(&mut self, ctx: &egui::Context) {
        while let Some(result) = self.dialogs.take::<StandardPrompt>() {
            let Some(pending) = self.pending_dialog.take() else {
                continue;
            };
            let choice = match &result {
                DialogResult::Ok(answer) => Some(answer.choice),
                _ => None,
            };
            if let PendingDialog::RussianOffer { dir, ids } = &pending {
                match &result {
                    DialogResult::Ok(answer) if answer.choice == PromptChoice::Proceed => {
                        for id in ids {
                            self.queue.push_back((
                                Action::ModelDownload {
                                    ids: vec![id.clone()],
                                    yes: true,
                                },
                                Purpose::Refresh,
                            ));
                        }
                    }
                    DialogResult::Ok(answer)
                        if answer.choice == PromptChoice::Alternate && answer.skip =>
                    {
                        self.queue.push_back((
                            Action::ProjectModel {
                                dir: PathBuf::from(dir),
                                choice: None,
                                declined: Some(true),
                            },
                            Purpose::RussianOffer,
                        ));
                    }
                    _ => {}
                }
                continue;
            }
            if let PendingDialog::MoveModels { to } = &pending {
                match choice {
                    Some(PromptChoice::Proceed) => self.start_models_move(to.clone(), false),
                    Some(PromptChoice::Alternate) => self.start_models_move(to.clone(), true),
                    _ => {}
                }
                continue;
            }
            if choice != Some(PromptChoice::Proceed) {
                continue;
            }
            match pending {
                PendingDialog::Download { ids } => {
                    // One job per model, so every card has its own progress.
                    for id in ids {
                        self.queue.push_back((
                            Action::ModelDownload {
                                ids: vec![id],
                                yes: true,
                            },
                            Purpose::Refresh,
                        ));
                    }
                }
                PendingDialog::Remove { id } => {
                    self.queue
                        .push_back((Action::ModelRemove { id }, Purpose::Refresh));
                }
                PendingDialog::RemoveVoice { id } => {
                    self.queue
                        .push_back((Action::VoiceRemove { id }, Purpose::AfterVoiceChange));
                }
                PendingDialog::ClearCache => {
                    self.queue
                        .push_back((Action::StorageClearCache, Purpose::AfterStorageChange));
                }
                PendingDialog::MoveModels { .. } | PendingDialog::RussianOffer { .. } => {}
            }
        }
        self.pump(ctx);
    }

    /// Download one model now (a card's Download or Continue button).
    pub(crate) fn download_model(&mut self, id: &str) {
        self.queue.push_back((
            Action::ModelDownload {
                ids: vec![id.to_string()],
                yes: true,
            },
            Purpose::Refresh,
        ));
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
                .unwrap_or_else(|| (String::new(), None, t("working…").to_string()));
            let job = job_label(cli);
            let label = if stage.is_empty() {
                job.to_string()
            } else {
                format!("{job} · {stage}")
            };
            let out = StatusProgress::new(label, fraction.map(|f| f as f32))
                .cancel(t("Cancel"))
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
            StatusMessage::new(t("Ready")).show(ui);
        }
    }

    /// The menu bar: File, View, Help.
    fn menu_bar(&mut self, ui: &mut Ui) {
        let picked: RefCell<Option<MenuCmd>> = RefCell::new(None);
        let theme = self.prefs.theme;
        let lang = self.prefs.language;
        let compact = self.prefs.compact_nav;
        let has_project = self.project.is_some();
        let pick = |cmd: MenuCmd| *picked.borrow_mut() = Some(cmd);
        let titles = vec![
            MenuTitle::new(t("&File"), |ui| {
                if MenuItem::new(t("New project…"))
                    .icon(icon("plus"))
                    .shortcut("Ctrl+N")
                    .show(ui)
                    .ran
                {
                    pick(MenuCmd::Path(PathDialog::NewProject));
                }
                if MenuItem::new(t("Open project…"))
                    .icon(icon("folder_open"))
                    .shortcut("Ctrl+O")
                    .show(ui)
                    .ran
                {
                    pick(MenuCmd::Path(PathDialog::OpenProject));
                }
                if MenuItem::new(t("Import text…"))
                    .icon(icon("file"))
                    .enabled(has_project)
                    .show(ui)
                    .ran
                {
                    pick(MenuCmd::Path(PathDialog::ImportText));
                }
                if MenuItem::new(t("Export audiobook…"))
                    .enabled(has_project)
                    .show(ui)
                    .ran
                {
                    pick(MenuCmd::Path(PathDialog::Export));
                }
                Divider::horizontal().show(ui);
                if MenuItem::new(t("Show project folder"))
                    .icon(icon("folder"))
                    .enabled(has_project)
                    .show(ui)
                    .ran
                {
                    pick(MenuCmd::ShowProjectFolder);
                }
                Divider::horizontal().show(ui);
                if MenuItem::new(t("Quit")).shortcut("Ctrl+Q").show(ui).ran {
                    pick(MenuCmd::Quit);
                }
            }),
            MenuTitle::new(t("&View"), |ui| {
                for (n, page) in Page::ALL.iter().enumerate() {
                    if MenuItem::new(page.label())
                        .icon(icon(page.icon()))
                        .shortcut(format!("Ctrl+{}", n + 1))
                        .show(ui)
                        .ran
                    {
                        pick(MenuCmd::Go(*page));
                    }
                }
                Divider::horizontal().show(ui);
                Menu::submenu_row(ui, t("Theme"), |ui, _| {
                    for mode in ThemeMode::ALL {
                        if MenuItem::new(mode.label())
                            .radio_mark(theme == mode)
                            .show(ui)
                            .ran
                        {
                            pick(MenuCmd::Theme(mode));
                        }
                    }
                });
                Menu::submenu_row(ui, t("Language"), |ui, _| {
                    for (code, label) in [(Lang::Ru, "Русский"), (Lang::En, "English")] {
                        if MenuItem::new(label).radio_mark(lang == code).show(ui).ran {
                            pick(MenuCmd::Language(code));
                        }
                    }
                });
                if MenuItem::new(t("Compact navigation"))
                    .check(compact)
                    .show(ui)
                    .ran
                {
                    pick(MenuCmd::ToggleCompact);
                }
            }),
            MenuTitle::new(t("&Help"), |ui| {
                if MenuItem::new(t("Where are my files?"))
                    .icon(icon("folder"))
                    .show(ui)
                    .ran
                {
                    pick(MenuCmd::Storage);
                }
                if MenuItem::new(t("About")).show(ui).ran {
                    pick(MenuCmd::About);
                }
                if MenuItem::new(t("Licences")).show(ui).ran {
                    pick(MenuCmd::Licences);
                }
            }),
        ];
        MenuBar::new(t("Main menu"), titles).show(ui);
        if let Some(cmd) = picked.into_inner() {
            self.run_menu_cmd(ui.ctx(), cmd);
        }
    }

    /// Run a menu or shortcut command.
    pub(crate) fn run_menu_cmd(&mut self, ctx: &egui::Context, cmd: MenuCmd) {
        match cmd {
            MenuCmd::Go(page) => self.page = page,
            MenuCmd::Path(kind) => self.open_path_dialog(kind),
            MenuCmd::ShowProjectFolder => self.show_in_folder(ctx, &self.project_path()),
            MenuCmd::Storage => {
                self.page = Page::Settings;
                self.settings_tab = SettingsTab::Storage;
            }
            MenuCmd::About => self.show_about = true,
            MenuCmd::Licences => self.show_licences = true,
            MenuCmd::Theme(mode) => self.set_prefs(|p| p.theme = mode),
            MenuCmd::Language(lang) => self.set_prefs(|p| p.language = lang),
            MenuCmd::ToggleCompact => self.set_prefs(|p| p.compact_nav = !p.compact_nav),
            MenuCmd::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// "Show in folder": open the file manager there; a failure is a toast.
    pub(crate) fn show_in_folder(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        if let Err(message) = crate::reveal::reveal(path) {
            toast::post(ctx, &WindowKey::main(), Toast::new(message).tone(Tone::Bad));
        }
    }

    /// Open a file in its default program; a failure is a toast.
    pub(crate) fn open_file(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        if let Err(message) = crate::reveal::open_file(path) {
            toast::post(ctx, &WindowKey::main(), Toast::new(message).tone(Tone::Bad));
        }
    }

    /// Keyboard shortcuts of the window.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let pages = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        let mut cmd = None;
        ctx.input_mut(|input| {
            for (key, page) in pages.iter().zip(Page::ALL) {
                if input.consume_key(Modifiers::COMMAND, *key) {
                    cmd = Some(MenuCmd::Go(page));
                }
            }
            if input.consume_key(Modifiers::COMMAND, Key::O) {
                cmd = Some(MenuCmd::Path(PathDialog::OpenProject));
            }
            if input.consume_key(Modifiers::COMMAND, Key::N) {
                cmd = Some(MenuCmd::Path(PathDialog::NewProject));
            }
            if input.consume_key(Modifiers::COMMAND, Key::Comma) {
                cmd = Some(MenuCmd::Go(Page::Settings));
            }
            if input.consume_key(Modifiers::COMMAND, Key::Q) {
                cmd = Some(MenuCmd::Quit);
            }
        });
        if let Some(cmd) = cmd {
            self.run_menu_cmd(ctx, cmd);
        }
    }
}

impl ShellApp for App {
    fn frame_input(&mut self) -> FrameInput {
        FrameInput::new(self.env.clone())
    }

    fn logic(&mut self, ctx: &egui::Context) {
        self.drain_events(ctx);
        self.take_drops(ctx);
        if self.path_dialog.is_none() {
            self.shortcuts(ctx);
        }
        self.pump(ctx);
        if self.dispatcher.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if self.close_when_idle && !self.dispatcher.busy() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.drain_events(ui.ctx());
        let compact =
            self.prefs.compact_nav || ui.available_width() < crate::pages::AUTO_COMPACT_WIDTH;
        AppShell::new(WindowKey::main())
            .body_label(Label::from(t("Audiobook builder")))
            .title_bar(|_| None, |ui, _cx, app: &mut App| app.menu_bar(ui))
            .start(
                Slot::new("nav").size(SlotSize::Content),
                |_| None,
                move |ui, _cx, app: &mut App| app.nav(ui, compact),
            )
            .status(true, |_| None, |ui, _cx, app: &mut App| app.status_bar(ui))
            .body(|ui, _cx, app: &mut App| app.page_body(ui))
            .show(ui, self);
        self.path_dialog_ui(ui);
        crate::licences::show_about(ui, &mut self.show_about, &mut self.show_licences);
        crate::licences::show_licences(ui, &mut self.show_licences);
        self.dialogs.run(ui);
        self.handle_dialog_results(ui.ctx());
        self.models_move_ui(ui);
        self.drop_frame(ui);
        self.pump_pickers(ui.ctx());
        self.pump(ui.ctx());
    }

    fn close_requested(&mut self) -> CloseDecision {
        self.dispatcher.cancel();
        CloseDecision::Close
    }
}

/// The running job's name in the status bar.
fn job_label(cli: &str) -> &'static str {
    match cli {
        "narrate chapter" => t("Narrating a chapter"),
        "narrate book" => t("Narrating the book"),
        "model download" => t("Downloading a model"),
        "training start" => t("Training a voice"),
        "export" => t("Exporting"),
        "storage set-models-dir" => t("Moving the models"),
        "voice preview" => t("Making a preview"),
        _ => t("Working"),
    }
}

/// An icon id by name.
pub(crate) fn icon(name: &'static str) -> craft_behavior::IconId {
    craft_behavior::IconId::new(name)
}

/// The bytes each model not yet installed already has on disk: whole files
/// and the `.partial` files an interrupted download keeps for resuming.
fn partial_bytes() -> BTreeMap<String, u64> {
    let blobs = vxa_core::paths::blobs_dir();
    let Ok(catalog) = vxa_core::models::catalog() else {
        return BTreeMap::new();
    };
    catalog
        .iter()
        .filter_map(|model| {
            let missing = model.missing_files(&blobs);
            if missing.is_empty() {
                return None;
            }
            let have: u64 = model
                .files
                .iter()
                .map(|file| {
                    if missing.iter().any(|m| m.sha256 == file.sha256) {
                        std::fs::metadata(blobs.join(format!("{}.partial", file.sha256)))
                            .map_or(0, |meta| meta.len().min(file.size))
                    } else {
                        file.size
                    }
                })
                .sum();
            (have > 0).then(|| (model.id.clone(), have))
        })
        .collect()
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

/// The words a user sees for a `model needs` feature id.
pub(crate) fn feature_label(feature: &str, voices: &[VoiceRow]) -> String {
    match feature {
        "all-ready-voices" => t("Narration with the ready voices").to_string(),
        "all-ready-voices+russian" => {
            t("Narration with the ready voices and the Russian model").to_string()
        }
        "russian" => t("Russian narration").to_string(),
        "llm" => t("The text model").to_string(),
        other => match other.strip_prefix("narrate:") {
            Some(id) => {
                let name = voices
                    .iter()
                    .find(|voice| voice.id == id)
                    .map_or(id, |voice| voice.name.as_str());
                tf("Narration with {}", &[&name])
            }
            None => other.to_string(),
        },
    }
}

/// A byte count in the interface language.
pub(crate) use i18n::bytes as fmt_bytes;

fn str_field(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn opt_str_field(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string)
}
