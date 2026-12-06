//! The Training page: a five-step guide that trains a voice from a reading of
//! the reading script. No book project is needed (the core keeps a hidden
//! training workspace), every setting has a good default, and the expert
//! settings wait under "For experienced users".
//!
//! 1. Your recording: one long file, several files, or a folder.
//! 2. About the voice: name, gender, language.
//! 3. Check: level, noise and missing lines, in plain words.
//! 4. Train: one button, a progress bar with elapsed time and time left, Stop.
//! 5. Listen to the new voice, then Done.
//!
//! Tempo modes are experimental (`VXA_TEMPO_MODES=1`): only then does the
//! check judge the tempo blocks and step 5 play three tempos.

use std::path::{Path, PathBuf};
use std::time::Instant;

use craft_dialogs::FileDialog;
use craft_theme::variant::Tone;
use craft_ui::buttons::Button;
use craft_ui::contract::FieldLayout;
use craft_ui::contract::Sizing;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::Progress;
use craft_ui::form::Field;
use craft_ui::notices::Notice;
use craft_ui::pickers::Select;
use craft_ui::sections::Section;
use craft_ui::style::Variant;
use craft_ui::text::{NumberField, TextField};
use egui::Ui;
use serde_json::Value;
use vxa_core::actions::Action;

use super::{Page, card_stack};
use crate::app::{App, icon, non_empty};
use crate::dispatch::Purpose;
use crate::i18n::{self, t, tf};
use crate::kit;
use crate::picker::PickFor;

/// The tempo modes a finished voice is played in, slowest first.
const TEMPO_SAMPLE_MODES: [&str; 3] = ["unhurried", "thoughtful", "standard"];

/// The samples step 5 plays: the voice's natural pace, or the three
/// experimental tempo modes when they are on.
pub(crate) fn sample_modes() -> &'static [&'static str] {
    if vxa_core::settings::tempo_modes_enabled() {
        &TEMPO_SAMPLE_MODES
    } else {
        &TEMPO_SAMPLE_MODES[1..2]
    }
}

/// State of the training guide.
#[derive(Clone, Debug)]
pub(crate) struct Wizard {
    pub step: u8,
    pub files: Vec<PathBuf>,
    pub name: String,
    pub gender: String,
    pub language: String,
    /// The data of the last recording check.
    pub check: Option<Value>,
    /// A check or training failure, already in plain words.
    pub error: Option<String>,
    pub checking: bool,
    pub training_since: Option<Instant>,
    pub voice_id: Option<String>,
    /// Finished samples by tempo mode.
    pub samples: Vec<(String, PathBuf)>,
    /// A fixed progress for screenshots (`VXA_UI_DEMO_WIZARD`).
    pub demo_progress: Option<(String, Option<f64>, String)>,
}

impl Default for Wizard {
    fn default() -> Self {
        Wizard {
            step: 1,
            files: Vec::new(),
            name: String::new(),
            gender: "female".to_string(),
            language: if i18n::lang() == i18n::Lang::Ru {
                "ru".to_string()
            } else {
                "en".to_string()
            },
            check: None,
            error: None,
            checking: false,
            training_since: None,
            voice_id: None,
            samples: Vec::new(),
            demo_progress: None,
        }
    }
}

impl Wizard {
    /// Serious problems the check found (the recording needs another take).
    pub fn blocking(&self) -> bool {
        issues(self.check.as_ref())
            .iter()
            .any(|i| i.get("level").and_then(Value::as_str) == Some("bad"))
    }

    fn clips(&self) -> u64 {
        self.check
            .as_ref()
            .and_then(|c| c.get("clips"))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    }

    fn dataset(&self) -> Option<PathBuf> {
        self.check
            .as_ref()
            .and_then(|c| c.get("dataset"))
            .and_then(Value::as_str)
            .map(PathBuf::from)
    }
}

fn issues(check: Option<&Value>) -> Vec<Value> {
    check
        .and_then(|c| c.pointer("/report/quality/issues"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

const STEP_TITLES: [&str; 5] = [
    "Your recording",
    "About the voice",
    "Check",
    "Train",
    "Listen",
];

impl App {
    pub(crate) fn training_page(&mut self, ui: &mut Ui) {
        kit::page_header(
            ui,
            t("Train your own voice"),
            t(
                "Read the reading script aloud, give the recording to the app, and it learns your voice. Five short steps.",
            ),
        );
        let step = self.wiz.step.clamp(1, 5);
        kit::row(ui, |ui| {
            for (n, title) in STEP_TITLES.iter().enumerate() {
                let n = n as u8 + 1;
                let tone = if n < step {
                    Tone::Good
                } else if n == step {
                    Tone::Accent
                } else {
                    Tone::Neutral
                };
                kit::badge(ui, &format!("{n}. {}", t(title)), tone);
            }
        });
        card_stack(("wizard", step)).show(ui, |ui, _| {
            kit::card_title(
                ui,
                &tf(
                    "Step {} of 5: {}",
                    &[&step, &t(STEP_TITLES[step as usize - 1])],
                ),
            );
            match step {
                1 => self.step_recording(ui),
                2 => self.step_about(ui),
                3 => self.step_check(ui),
                4 => self.step_train(ui),
                _ => self.step_listen(ui),
            }
        });
    }

    /// Use these files (or one folder) as the recording: several files are read in name order.
    pub(crate) fn set_recording(&mut self, mut paths: Vec<PathBuf>) {
        if paths.len() > 1 {
            paths.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        }
        self.wiz.files = paths;
        self.wiz.check = None;
        self.wiz.error = None;
    }

    fn step_recording(&mut self, ui: &mut Ui) {
        kit::hint(
            ui,
            t(
                "Print or open the reading script and read it aloud into a microphone or your phone, in a quiet room. It takes about half an hour. One long file is fine; several files work too, the app puts them together in name order and cuts the recording into sentences itself.",
            ),
        );
        let mut open_script = false;
        let mut pick_files = false;
        let mut pick_folder = false;
        kit::row(ui, |ui| {
            open_script = Button::new(t("Open the reading script"))
                .icon(icon("file"))
                .show(ui)
                .clicked();
            pick_files = Button::new(if self.wiz.files.is_empty() {
                t("Choose recording…")
            } else {
                t("Choose another recording…")
            })
            .icon(icon("folder"))
            .variant(if self.wiz.files.is_empty() {
                Variant::PRIMARY
            } else {
                Variant::SECONDARY
            })
            .show(ui)
            .clicked();
            pick_folder = Button::new(t("Choose a folder"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked();
        });
        ui.label(
            egui::RichText::new(t(
                "…or drag the sound files or their folder into this window.",
            ))
            .weak(),
        );
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !dropped.is_empty() {
            self.set_recording(dropped);
        }
        if !self.wiz.files.is_empty() {
            let names: Vec<String> = self
                .wiz
                .files
                .iter()
                .map(|p| {
                    p.file_name().map_or_else(
                        || p.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    )
                })
                .collect();
            Notice::new(Tone::Good, tf("Chosen: {}", &[&names.len()]))
                .lines(names)
                .show(ui);
        }
        if open_script {
            self.open_reading_script(ui.ctx());
        }
        if pick_files {
            let dialog = FileDialog::open_many()
                .title(t("Choose recording"))
                .filter(t("Sound files"), vxa_core::recording::AUDIO_EXT);
            self.ask_pick(ui.ctx(), dialog, PickFor::Recording);
        }
        if pick_folder {
            self.ask_pick(
                ui.ctx(),
                FileDialog::folder().title(t("Choose a folder")),
                PickFor::Recording,
            );
        }
        let next = kit_next(ui, None, t("Next"), !self.wiz.files.is_empty());
        if next == Some(true) {
            self.wiz.step = 2;
        }
    }

    fn step_about(&mut self, ui: &mut Ui) {
        kit::hint(
            ui,
            t("A few words about the voice. You can change the name later."),
        );
        Field::new(t("Name of the voice"))
            .layout(FieldLayout::Above)
            .show(ui, |ui, _| {
                TextField::new(t("Name of the voice"), Bind::bound(&mut self.wiz.name))
                    .placeholder(t("For example: My voice"))
                    .sizing(Sizing::FillWidth)
                    .show(ui);
            });
        let genders = [
            Entry::new("female".to_string(), t("Female")),
            Entry::new("male".to_string(), t("Male")),
        ];
        Field::new(t("Gender"))
            .layout(FieldLayout::Above)
            .show(ui, |ui, _| {
                Select::new(t("Gender"), Bind::bound(&mut self.wiz.gender), &genders).show(ui);
            });
        let languages = [
            Entry::new("ru".to_string(), t("Russian")),
            Entry::new("en".to_string(), t("English")),
        ];
        Field::new(t("Language of the recording"))
            .layout(FieldLayout::Above)
            .show(ui, |ui, _| {
                Select::new(
                    t("Language of the recording"),
                    Bind::bound(&mut self.wiz.language),
                    &languages,
                )
                .show(ui);
            });
        match kit_next(
            ui,
            Some(t("Back")),
            t("Next: check the recording"),
            !self.wiz.name.trim().is_empty(),
        ) {
            Some(false) => self.wiz.step = 1,
            Some(true) => {
                self.wiz.step = 3;
                self.start_check(false);
            }
            None => {}
        }
    }

    /// Queue the recording check.
    pub(crate) fn start_check(&mut self, force: bool) {
        self.wiz.check = None;
        self.wiz.error = None;
        self.wiz.checking = true;
        self.queue.push_back((
            Action::TrainingPrepare {
                inputs: self.wiz.files.clone(),
                language: self.wiz.language.clone(),
                out: None,
                force,
            },
            Purpose::WizardCheck,
        ));
    }

    fn step_check(&mut self, ui: &mut Ui) {
        if self.wiz.checking {
            kit::hint(
                ui,
                t(
                    "Listening to your recording and matching it to the script. This takes a minute or two.",
                ),
            );
            self.progress_bar(ui, None);
            return;
        }
        if let Some(error) = self.wiz.error.clone() {
            Notice::new(Tone::Bad, error).show(ui);
        }
        let lines = check_lines(self.wiz.check.as_ref());
        for (tone, line) in &lines {
            Notice::new(*tone, line.clone()).show(ui);
        }
        let ok = self.wiz.check.is_some() && !self.wiz.blocking() && self.wiz.clips() > 0;
        let mut again = false;
        let mut anyway = false;
        if self.wiz.check.is_some() && !ok {
            kit::row(ui, |ui| {
                again = Button::new(t("Check again")).show(ui).clicked();
                anyway = Button::new(t("Use it anyway"))
                    .variant(Variant::GHOST)
                    .tooltip(t(
                        "Train on this recording even so; the voice may come out worse",
                    ))
                    .show(ui)
                    .clicked();
            });
        }
        if again {
            self.start_check(false);
        }
        if anyway {
            self.start_check(true);
        }
        match kit_next(ui, Some(t("Back")), t("Next: train"), ok) {
            Some(false) => self.wiz.step = 1,
            Some(true) => self.wiz.step = 4,
            None => {}
        }
    }

    fn step_train(&mut self, ui: &mut Ui) {
        let running = self.wiz.training_since.is_some();
        if running {
            kit::hint(
                ui,
                t(
                    "Training. You can keep using the computer; leave the app open. If you stop, nothing is kept and the next start begins again.",
                ),
            );
            self.progress_bar(ui, self.wiz.training_since);
        } else {
            kit::hint(
                ui,
                t(
                    "Everything is set up. Training needs an NVIDIA graphics card and usually takes 5 to 20 minutes.",
                ),
            );
        }
        if let Some(error) = self.wiz.error.clone() {
            Notice::new(Tone::Bad, error).show(ui);
        }
        let mut stop = false;
        let mut back = false;
        let mut train = false;
        kit::row(ui, |ui| {
            if running {
                stop = Button::new(t("Stop"))
                    .icon(icon("x_circle"))
                    .show(ui)
                    .clicked();
            } else {
                back = Button::new(t("Back"))
                    .variant(Variant::GHOST)
                    .show(ui)
                    .clicked();
                train = Button::new(t("Train the voice"))
                    .icon(icon("sparkles"))
                    .variant(Variant::PRIMARY)
                    .show(ui)
                    .clicked();
            }
        });
        Section::new(t("For experienced users"))
            .initially_open(false)
            .show(ui, |ui, _| self.expert_fields(ui));
        if stop {
            self.dispatcher.cancel();
        }
        if back {
            self.wiz.step = 3;
        }
        if train && let Some(dataset) = self.wiz.dataset() {
            self.wiz.error = None;
            self.wiz.training_since = Some(Instant::now());
            self.queue.push_back((
                Action::TrainingConfig {
                    dir: PathBuf::new(),
                    dataset,
                    voice_name: non_empty(&self.wiz.name),
                    rank: self.tr_rank.map(|v| v as u32),
                    alpha: self.tr_alpha.map(|v| v as u32),
                    lr: self.tr_lr,
                    epochs: self.tr_epochs.map(|v| v as u32),
                    batch_size: self.tr_batch.map(|v| v as u32),
                    grad_accum: self.tr_grad_accum.map(|v| v as u32),
                    adapter_scale: self.tr_adapter_scale,
                    gender: non_empty(&self.wiz.gender),
                    license: non_empty(&self.tr_license),
                    speaker: None,
                    source_url: None,
                    language: Some(self.wiz.language.clone()),
                },
                Purpose::WizardTrain,
            ));
            self.queue.push_back((
                Action::TrainingStart {
                    dir: PathBuf::new(),
                    dry_run: false,
                },
                Purpose::WizardTrain,
            ));
        }
    }

    fn expert_fields(&mut self, ui: &mut Ui) {
        kit::hint(
            ui,
            t("The defaults suit almost everyone. Change them only if you know what they do."),
        );
        let fields: [(&str, &mut Option<f64>, usize); 7] = [
            ("Rank", &mut self.tr_rank, 0),
            ("Alpha", &mut self.tr_alpha, 0),
            ("Learning rate", &mut self.tr_lr, 8),
            ("Epochs", &mut self.tr_epochs, 0),
            ("Batch size", &mut self.tr_batch, 0),
            ("Gradient accumulation", &mut self.tr_grad_accum, 0),
            ("Adapter scale", &mut self.tr_adapter_scale, 2),
        ];
        for (label, value, decimals) in fields {
            Field::new(t(label))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    let field = NumberField::new(t(label), Bind::bound(value));
                    if decimals > 0 {
                        field.max_decimals(decimals).show(ui)
                    } else {
                        field.show(ui)
                    };
                });
        }
        Field::new(t("Licence"))
            .layout(FieldLayout::Above)
            .show(ui, |ui, _| {
                TextField::new(t("Licence"), Bind::bound(&mut self.tr_license))
                    .sizing(Sizing::FillWidth)
                    .show(ui);
            });
    }

    fn step_listen(&mut self, ui: &mut Ui) {
        let modes = sample_modes();
        kit::hint(
            ui,
            if modes.len() > 1 {
                t(
                    "Your voice is ready and saved in Voices. Listen to it in the three reading tempos.",
                )
            } else {
                t("Your voice is ready and saved in Voices. Listen to how it reads.")
            },
        );
        let mut play: Option<PathBuf> = None;
        for &mode in modes {
            let label = match mode {
                _ if modes.len() == 1 => t("Your new voice"),
                "unhurried" => t("Unhurried"),
                "standard" => t("Standard"),
                _ => t("Thoughtful"),
            };
            let sample = self
                .wiz
                .samples
                .iter()
                .find(|(m, _)| m == mode)
                .map(|(_, p)| p.clone());
            kit::row(ui, |ui| {
                kit::section(ui, label);
                match &sample {
                    Some(path) => {
                        if Button::new(t("Listen"))
                            .icon(icon("play"))
                            .show(ui)
                            .clicked()
                        {
                            play = Some(path.clone());
                        }
                    }
                    None => kit::hint(ui, t("preparing…")),
                }
            });
        }
        if let Some(path) = play {
            self.open_file(ui.ctx(), &path);
        }
        let mut another = false;
        let mut done = false;
        kit::row(ui, |ui| {
            another = Button::new(t("Train another voice"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked();
            done = Button::new(t("Done"))
                .variant(Variant::PRIMARY)
                .show(ui)
                .clicked();
        });
        if another {
            self.wiz = Wizard::default();
        }
        if done {
            self.wiz = Wizard::default();
            self.page = Page::Voices;
        }
    }

    /// The progress bar of the running job with the elapsed time and the time left.
    fn progress_bar(&self, ui: &mut Ui, since: Option<Instant>) {
        let fraction = self
            .progress
            .as_ref()
            .or(self.wiz.demo_progress.as_ref())
            .and_then(|(_, f, _)| *f);
        match fraction {
            Some(f) => Progress::new(f as f32).show(ui),
            None => Progress::indeterminate().show(ui),
        };
        if let Some(since) = since {
            let elapsed = since.elapsed().as_secs_f64();
            let mut line = tf("Elapsed: {}", &[&i18n::duration(elapsed)]);
            if let Some(f) = fraction.filter(|f| *f > 0.02) {
                line = format!(
                    "{line} · {}",
                    tf("about {} left", &[&i18n::duration(elapsed * (1.0 - f) / f)])
                );
            }
            kit::hint(ui, &line);
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
    }

    /// Queue the three tempo samples of the trained voice.
    pub(crate) fn queue_samples(&mut self, voice: &str) {
        let text = if self.wiz.language == "ru" {
            "Добрый день. Это мой новый голос. Он читает спокойно, внятно и с удовольствием."
        } else {
            "Good afternoon. This is my new voice. It reads calmly, clearly and with pleasure."
        };
        let dir = vxa_core::paths::cache_dir().join("training-samples");
        for &mode in sample_modes() {
            self.queue.push_back((
                Action::NarrateSample {
                    voice: voice.to_string(),
                    text: text.to_string(),
                    out: dir.join(format!("{voice}-{mode}.wav")),
                    preset: None,
                    model: None,
                    language: Some(self.wiz.language.clone()),
                    tempo: Some(mode.to_string()),
                },
                Purpose::WizardSample {
                    mode: mode.to_string(),
                },
            ));
        }
    }

    /// Screenshots and guides: put the guide into a state from a JSON file
    /// (`VXA_UI_DEMO_WIZARD`): `step`, `files`, `name`, `gender`, `language`,
    /// `check` (a `training prepare` result), `elapsed_s` + `progress`
    /// (`[stage, fraction, message]`) for a running training, `samples`
    /// (`[[mode, path]]`).
    pub(crate) fn load_wizard_demo(&mut self, path: &Path) {
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            return;
        };
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let w = &mut self.wiz;
        w.step = v
            .get("step")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, 5) as u8;
        if let Some(files) = v.get("files").and_then(Value::as_array) {
            w.files = files
                .iter()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .collect();
        }
        w.name = s("name").unwrap_or_default();
        w.gender = s("gender").unwrap_or_else(|| "female".to_string());
        w.language = s("language").unwrap_or_else(|| "en".to_string());
        w.check = v.get("check").cloned();
        if let Some(elapsed) = v.get("elapsed_s").and_then(Value::as_f64) {
            w.training_since =
                Instant::now().checked_sub(std::time::Duration::from_secs_f64(elapsed));
        }
        if let Some(samples) = v.get("samples").and_then(Value::as_array) {
            w.samples = samples
                .iter()
                .filter_map(|p| {
                    Some((
                        p.get(0)?.as_str()?.to_string(),
                        PathBuf::from(p.get(1)?.as_str()?),
                    ))
                })
                .collect();
        }
        if let Some(p) = v.get("progress").and_then(Value::as_array) {
            self.wiz.demo_progress = Some((
                p.first().and_then(Value::as_str).unwrap_or("").to_string(),
                p.get(1).and_then(Value::as_f64),
                p.get(2).and_then(Value::as_str).unwrap_or("").to_string(),
            ));
        }
        self.page = Page::Training;
    }

    /// Open the printable reading script in the recording's (else the interface's) language.
    fn open_reading_script(&mut self, ctx: &egui::Context) {
        let lang = if self.wiz.language.is_empty() {
            "en"
        } else {
            self.wiz.language.as_str()
        };
        match reading_script_pdf(lang) {
            Some(path) => self.open_file(ctx, &path),
            None => self.wiz.error = Some(t("The reading script is missing from this installation. Reinstall the app to get it back.").to_string()),
        }
    }
}

/// Back / Next row. Returns Some(false) for Back, Some(true) for Next.
fn kit_next(ui: &mut Ui, back: Option<&str>, next: &str, enabled: bool) -> Option<bool> {
    let mut out = None;
    kit::row(ui, |ui| {
        if let Some(back) = back
            && Button::new(back.to_string())
                .variant(Variant::GHOST)
                .show(ui)
                .clicked()
        {
            out = Some(false);
        }
        if Button::new(next.to_string())
            .variant(Variant::PRIMARY)
            .enabled(enabled)
            .show(ui)
            .clicked()
        {
            out = Some(true);
        }
    });
    out
}

/// The printable reading script PDF next to the installed app (or in the checkout).
pub(crate) fn reading_script_pdf(lang: &str) -> Option<PathBuf> {
    let name = format!("Voxprint-RecordingScript-{lang}-print.pdf");
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(app) = vxa_core::paths::app_dir() {
        roots.push(app.join("../../docs/recording-scripts"));
        roots.push(app.join("../docs/recording-scripts"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        roots.push(dir.join("../docs/recording-scripts"));
    }
    roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/recording-scripts"));
    roots
        .into_iter()
        .map(|r| r.join(&name))
        .find(|p| p.is_file())
}

/// The recording check in plain sentences, each with its tone.
pub(crate) fn check_lines(check: Option<&Value>) -> Vec<(Tone, String)> {
    check_lines_when(check, vxa_core::settings::tempo_modes_enabled())
}

/// [`check_lines`]; the tempo blocks are judged only when `tempo` (the
/// experimental modes) is on. Otherwise they are ordinary script lines and
/// nobody is asked to read them again.
fn check_lines_when(check: Option<&Value>, tempo: bool) -> Vec<(Tone, String)> {
    let Some(check) = check else {
        return Vec::new();
    };
    let num = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let report = check.get("report").cloned().unwrap_or(Value::Null);
    let mut out = Vec::new();
    if check.get("ready_clips").and_then(Value::as_bool) == Some(true) {
        out.push((Tone::Good, tf("This folder already holds {} cut sentences with their texts; the app trains on them as they are.", &[&num(check, "clips")])));
        return out;
    }
    let issues = issues(Some(check));
    let has = |code: &str| {
        issues
            .iter()
            .any(|i| i.get("code").and_then(Value::as_str) == Some(code))
    };
    for issue in &issues {
        let level = issue.get("level").and_then(Value::as_str).unwrap_or("warn");
        let tone = if level == "bad" {
            Tone::Bad
        } else {
            Tone::Warn
        };
        let value = issue.get("value").and_then(Value::as_f64).unwrap_or(0.0);
        let code = issue.get("code").and_then(Value::as_str).unwrap_or("");
        if !tempo && code.starts_with("tempo_") {
            continue;
        }
        let text = match code {
            "empty" => t("The file is empty or silent. Check that the microphone was on and record again.").to_string(),
            "short" => tf("Only {} minutes of speech were found. Read the whole script: about 25 minutes of speech are needed.", &[&value]),
            "noisy" if level == "bad" => t("There is a lot of background noise. Record again in a quieter room: close the window, switch off fans and music.").to_string(),
            "noisy" => t("There is some background noise. The voice will still learn, but a quieter room gives a cleaner voice.").to_string(),
            "quiet" if level == "bad" => t("The recording is very quiet. Hold the microphone closer (a hand's width from the mouth) and record again.").to_string(),
            "quiet" => t("The recording is a little quiet. Next time hold the microphone a bit closer.").to_string(),
            "clipping" => t("Some loud places are distorted. Next time speak a little further from the microphone or turn its level down.").to_string(),
            "low_rate" => t("The recording was saved in low quality. If your recorder has a setting for it, choose WAV or the highest quality.").to_string(),
            "not_script" => t("The recording does not match the reading script. Read the script from the first block, one sentence after another, with a short pause between sentences.").to_string(),
            "missing_lines" => tf("{} sentences of the script were not found (skipped or merged). That is fine; the rest is enough.", &[&value]),
            "tempo_blocks_missing" => t("The three tempo blocks were not found. The voice will read at one speed. To get all three tempos, record blocks 16 to 18 as well.").to_string(),
            "tempo_reread" => {
                let block = issue.get("block").and_then(Value::as_str).unwrap_or("");
                if block == "unhurried" {
                    tf("The unhurried block is only {}% slower than the thoughtful one. Read it again, slower and with longer pauses.", &[&value])
                } else {
                    tf("The brisk block is only {}% faster than the thoughtful one. Read it again, livelier, like a news presenter.", &[&value])
                }
            }
            other => other.to_string(),
        };
        out.push((tone, text));
    }
    let found = num(&report, "lines_found");
    let total = num(&report, "lines");
    if found > 0.0 {
        out.insert(
            0,
            (
                Tone::Good,
                tf(
                    "Found {} of {} sentences, {} minutes of speech.",
                    &[&found, &total, &num(&report, "speech_minutes")],
                ),
            ),
        );
    }
    if tempo
        && found > 0.0
        && !has("tempo_blocks_missing")
        && !has("tempo_reread")
        && !has("not_script")
    {
        out.push((Tone::Good, t("All three tempos are read clearly differently: the voice will learn to read unhurried, thoughtful and brisk.").to_string()));
    }
    if !issues
        .iter()
        .any(|i| i.get("level").and_then(Value::as_str) == Some("bad"))
        && found > 0.0
        && !has("noisy")
        && !has("quiet")
    {
        out.push((Tone::Good, t("Sound quality is good.").to_string()));
    }
    out
}

/// A failure of the check or the training in plain words.
pub(crate) fn friendly_error(message: &str) -> String {
    let m = message.to_lowercase();
    if m.contains("cuda") || m.contains("nvidia") {
        t("Training needs an NVIDIA graphics card, and this computer has none the app can use. Train on a computer with an NVIDIA card (GeForce RTX 3060 or newer), then copy the voice over.").to_string()
    } else if m.contains("out of memory") {
        t("The graphics card ran out of memory. Close games and other heavy programs and press Train again.").to_string()
    } else if m.contains("cannot read") {
        t("The app could not read the recording. Save it as WAV or FLAC and choose it again.")
            .to_string()
    } else if m.contains("worker") || m.contains("python") || m.contains("no module") {
        t("The voice engine is not installed completely. Open Downloads and install what is missing, then try again.").to_string()
    } else if m.contains("not found") && m.contains("model") {
        t("A required model is not downloaded yet. Open Downloads and download it, then try again.")
            .to_string()
    } else {
        tf(
            "Something went wrong: {}. Try again; if it repeats, restart the app.",
            &[&message],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn check_lines_speak_plainly() {
        let check = json!({"clips": 400, "report": {"lines": 420, "lines_found": 400, "speech_minutes": 52.0,
            "quality": {"issues": [{"code": "tempo_reread", "level": "warn", "block": "brisk", "value": 3}]}}});
        let lines = check_lines_when(Some(&check), true);
        assert!(lines[0].1.contains("400") && lines[0].1.contains("420"));
        assert!(
            lines
                .iter()
                .any(|(tone, l)| *tone == Tone::Warn && l.contains("3%"))
        );
        assert!(!lines.iter().any(|(_, l)| l.contains("All three tempos")));
        let clean = json!({"clips": 400, "report": {"lines": 420, "lines_found": 410, "speech_minutes": 55.0, "quality": {"issues": []}}});
        let lines = check_lines_when(Some(&clean), true);
        assert!(lines.iter().all(|(tone, _)| *tone == Tone::Good));
        assert_eq!(lines.len(), 3);
        // Tempo modes off (the default): no tempo talk at all.
        let lines = check_lines_when(Some(&check), false);
        assert!(
            lines
                .iter()
                .all(|(_, l)| !l.contains('%') && !l.contains("tempo"))
        );
        let lines = check_lines_when(Some(&clean), false);
        assert!(lines.iter().all(|(tone, _)| *tone == Tone::Good));
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn friendly_errors_say_what_to_do() {
        assert!(friendly_error("train: CUDA is not available").contains("NVIDIA"));
        assert!(friendly_error("cannot read take.m4a: save it as WAV").contains("WAV"));
        assert!(friendly_error("boom").contains("boom"));
    }

    #[test]
    fn blocking_follows_bad_issues() {
        let mut w = Wizard::default();
        assert!(!w.blocking());
        w.check =
            Some(json!({"report": {"quality": {"issues": [{"code": "noisy", "level": "bad"}]}}}));
        assert!(w.blocking());
    }
}
