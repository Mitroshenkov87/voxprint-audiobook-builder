//! Files and folders: the system pickers behind every path field, "Add voice"
//! (pick or drop a voice package; it is moved into the voices folder), and the
//! models-folder change with its confirmation and progress window.

use std::path::{Path, PathBuf};
use std::time::Instant;

use craft_dialogs::FileDialog;
use craft_theme::variant::Tone;
use craft_ui::contract::Show as _;
use craft_ui::dialog::{JobAnswer, JobProgress, PromptChoice, StandardPrompt};
use craft_ui::notices::{Notice, NoticeLayout};
use craft_ui::runtime::env::{Env, Label, WindowKey};
use craft_ui::runtime::toast::{self, Toast};
use egui::Ui;
use vxa_core::actions::Action;

use crate::app::{App, PathDialog, PendingDialog};
use crate::dispatch::Purpose;
use crate::i18n::{self, t, tf};
use crate::picker::{PickFor, Picker, first_path};

/// A models-folder change that is waiting for its answer or running.
pub(crate) struct ModelsMove {
    pub to: PathBuf,
    pub bytes: u64,
    pub started: Instant,
}

impl App {
    fn ensure_picker(&mut self, ctx: &egui::Context) -> &mut Picker {
        self.picker.get_or_insert_with(|| Picker::new(ctx))
    }

    /// Queue a system picker.
    pub(crate) fn ask_pick(&mut self, ctx: &egui::Context, dialog: FileDialog, then: PickFor) {
        self.ensure_picker(ctx).ask(dialog, then);
    }

    /// Browse for the path field of the open path dialog.
    pub(crate) fn browse_form(&mut self, ctx: &egui::Context, kind: PathDialog) {
        let current = PathBuf::from(self.path_form.path.trim());
        let start = if current.is_dir() {
            Some(current.clone())
        } else {
            current
                .parent()
                .filter(|p| p.is_dir())
                .map(Path::to_path_buf)
        };
        let mut dialog = match kind {
            PathDialog::NewProject => FileDialog::folder().title(t("Project folder")),
            PathDialog::OpenProject => FileDialog::folder().title(t("Open project")),
            PathDialog::ImportText => FileDialog::open()
                .title(t("Import text"))
                .filter(t("Text files"), &["txt", "md", "fb2", "epub"]),
            PathDialog::Export => {
                let name = current.file_name().map_or_else(
                    || format!("audiobook.{}", self.export_format),
                    |n| n.to_string_lossy().into_owned(),
                );
                FileDialog::save()
                    .title(t("Export audiobook"))
                    .file_name(name)
                    .filter(
                        self.export_format.to_uppercase(),
                        &[self.export_format.as_str()],
                    )
            }
            PathDialog::AddVoice => FileDialog::open()
                .title(t("Add voice"))
                .filter(t("Voice packages"), &["zip"]),
            PathDialog::ModelsDir => FileDialog::folder().title(t("Model store folder")),
            PathDialog::ProjectsDir => FileDialog::folder().title(t("Default projects folder")),
        };
        if let Some(start) = start {
            dialog = dialog.directory(start);
        }
        self.ask_pick(ctx, dialog, PickFor::FormPath);
    }

    /// Browse for a program file (Python, MDL).
    pub(crate) fn browse_program(&mut self, ctx: &egui::Context, which: PickFor) {
        let title = if which == PickFor::MdlPath {
            t("MDL path")
        } else {
            "Python"
        };
        self.ask_pick(ctx, FileDialog::open().title(title), which);
    }

    /// "Change…" of the models or projects folder: pick a folder first.
    pub(crate) fn change_storage_folder(&mut self, ctx: &egui::Context, kind: PathDialog) {
        let (dialog, then, current) = match kind {
            PathDialog::ModelsDir => (
                FileDialog::folder().title(t("Model store folder")),
                PickFor::ModelsFolder,
                vxa_core::paths::models_dir(),
            ),
            _ => (
                FileDialog::folder().title(t("Default projects folder")),
                PickFor::ProjectsFolder,
                vxa_core::paths::projects_root(),
            ),
        };
        let dialog = match current.parent().filter(|p| p.is_dir()) {
            Some(parent) => dialog.directory(parent),
            None => dialog,
        };
        self.ask_pick(ctx, dialog, then);
    }

    /// "Add voice…": pick the voice file with the system picker.
    pub(crate) fn start_add_voice(&mut self, ctx: &egui::Context) {
        let dialog = FileDialog::open()
            .title(t("Add voice"))
            .filter(t("Voice packages"), &["zip"]);
        self.ask_pick(ctx, dialog, PickFor::VoiceFile);
    }

    /// Show the "Add voice" dialog for `path`, filled in from the package.
    pub(crate) fn add_voice_from(&mut self, ctx: &egui::Context, path: &Path) {
        if let Err(error) = vxa_core::voices::resolve_package(path) {
            let message = i18n::localize(&error.to_string());
            toast::post(ctx, &WindowKey::main(), Toast::new(message).tone(Tone::Bad));
            return;
        }
        self.open_path_dialog(PathDialog::AddVoice);
        self.path_form.path = path.to_string_lossy().into_owned();
        self.prefill_voice_form();
    }

    /// Fill name, gender, language and licence from the package's voice.json.
    pub(crate) fn prefill_voice_form(&mut self) {
        let path = PathBuf::from(self.path_form.path.trim());
        let meta = vxa_core::voices::resolve_package(&path)
            .and_then(|zip| vxa_core::voices::inspect_package(&zip));
        match meta {
            Ok(meta) => {
                let field = |key: &str| {
                    meta.get(key)
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(str::to_string)
                };
                let form = &mut self.path_form;
                if let Some(name) = field("name") {
                    form.name = name;
                }
                if let Some(gender) = field("gender").filter(|g| g == "male" || g == "female") {
                    form.gender = gender;
                }
                if let Some(language) = field("language") {
                    form.language = language;
                }
                if let Some(license) = field("license") {
                    form.license = license;
                }
                form.error = None;
            }
            Err(error) => self.path_form.error = Some(i18n::localize(&error.to_string())),
        }
    }

    /// Files dropped on the window this frame. A voice package opens the "Add
    /// voice" dialog; anything else is told off in a toast.
    pub(crate) fn take_drops(&mut self, ctx: &egui::Context) {
        let (hovering, dropped): (bool, Vec<PathBuf>) = ctx.input(|input| {
            (
                !input.raw.hovered_files.is_empty(),
                input
                    .raw
                    .dropped_files
                    .iter()
                    .map(|file| file.path().to_path_buf())
                    .collect(),
            )
        });
        self.drop_hover = hovering && self.demo_drop.is_none();
        let Some(path) = dropped.first() else { return };
        if matches!(self.path_dialog, Some(kind) if kind != PathDialog::AddVoice) {
            return;
        }
        self.add_voice_from(ctx, path);
    }

    /// Whether a file is being dragged over the window (or the screenshot demo).
    pub(crate) fn drop_active(&self) -> bool {
        self.drop_hover || self.demo_drop.is_some()
    }

    /// The accent frame drawn around the window while a file is dragged over it.
    /// Nothing is dimmed or tinted; the hint itself is a bar at the top of the page.
    pub(crate) fn drop_frame(&self, ui: &mut Ui) {
        if !self.drop_active() {
            return;
        }
        let rect = ui.ctx().content_rect().shrink(3.0);
        let tokens = Env::of(ui).tokens.tokens().clone();
        let accent = craft_ui::style::rgba_color(tokens.color.accent.solid);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("vxa-drop-frame"));
        ui.ctx().layer_painter(layer).rect_stroke(
            rect,
            6.0,
            egui::Stroke::new(2.0, accent),
            egui::StrokeKind::Inside,
        );
    }

    /// The drop hint bar at the top of a page.
    pub(crate) fn drop_hint(&self, ui: &mut Ui) {
        if !self.drop_active() {
            return;
        }
        Notice::new(
            Tone::Accent,
            t("A trained voice package (.zip). The file is moved into your voices folder, not copied."),
        )
        .title(t("Drop the voice file to add it"))
        .layout(NoticeLayout::Bar)
        .show(ui);
    }

    /// Show the next queued picker and apply the answers that came in.
    pub(crate) fn pump_pickers(&mut self, ctx: &egui::Context) {
        let answers = self.ensure_picker(ctx).pump();
        for (then, answer) in answers {
            if then == PickFor::Recording {
                if let craft_dialogs::Answer::Paths(paths) = &answer
                    && !paths.is_empty()
                {
                    let mut paths = paths.clone();
                    if paths.len() > 1 {
                        paths.sort_by_key(|p| {
                            p.file_name().map(|n| n.to_string_lossy().to_lowercase())
                        });
                    }
                    self.wiz.files = paths;
                    self.wiz.check = None;
                    self.wiz.error = None;
                    continue;
                }
                if let craft_dialogs::Answer::Unavailable(cause) = &answer {
                    self.picker_unavailable(ctx, then, cause);
                }
                continue;
            }
            let path = match first_path(&answer) {
                Ok(Some(path)) => path,
                Ok(None) => continue,
                Err(cause) => {
                    self.picker_unavailable(ctx, then, &cause);
                    continue;
                }
            };
            match then {
                PickFor::FormPath => {
                    self.path_form.path = path.to_string_lossy().into_owned();
                    if self.path_dialog == Some(PathDialog::AddVoice) {
                        self.prefill_voice_form();
                    } else {
                        self.path_form.error = None;
                    }
                }
                PickFor::VoiceFile => self.add_voice_from(ctx, &path),
                PickFor::Recording => {}
                PickFor::QuickBook => self.quick_book(&path),
                PickFor::MdlPath => self.set_mdl = path.to_string_lossy().into_owned(),
                PickFor::PythonPath => self.set_python = path.to_string_lossy().into_owned(),
                PickFor::ModelsFolder => self.confirm_models_move(ctx, path),
                PickFor::ProjectsFolder => self.queue.push_back((
                    Action::SettingsSet {
                        key: "projects_dir".to_string(),
                        value: path.to_string_lossy().into_owned(),
                    },
                    Purpose::AfterStorageChange,
                )),
            }
        }
    }

    /// No system picker could open: say so, and where a typed path can stand
    /// in, show the dialog with its path field.
    fn picker_unavailable(&mut self, ctx: &egui::Context, then: PickFor, cause: &str) {
        let line = tf(
            "No file dialog could open ({}). Type the path instead{}.",
            &[
                &cause,
                &if then == PickFor::VoiceFile {
                    t(", or drop the file onto the window")
                } else {
                    ""
                },
            ],
        );
        toast::post(ctx, &WindowKey::main(), Toast::new(line).tone(Tone::Warn));
        match then {
            PickFor::VoiceFile => self.open_path_dialog(PathDialog::AddVoice),
            PickFor::ModelsFolder => self.open_path_dialog(PathDialog::ModelsDir),
            PickFor::ProjectsFolder => self.open_path_dialog(PathDialog::ProjectsDir),
            _ => {}
        }
    }

    /// Ask before the models folder changes: the downloaded files move with it.
    pub(crate) fn confirm_models_move(&mut self, ctx: &egui::Context, to: PathBuf) {
        let from = vxa_core::paths::models_dir();
        if to == from {
            return;
        }
        if !to.is_absolute() {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(t("The folder must be an absolute path.")).tone(Tone::Bad),
            );
            return;
        }
        if vxa_core::paths::models_dir_source() == "env" {
            toast::post(
                ctx,
                &WindowKey::main(),
                Toast::new(i18n::localize(
                    "VOXPRINT_MODELS_DIR is set in the environment and wins over the setting; unset it first",
                ))
                .tone(Tone::Bad),
            );
            return;
        }
        let bytes = vxa_core::paths::dir_size(&from);
        let same_volume = vxa_core::fsmove::same_volume(&from, &to);
        let how = if same_volume {
            t("Both folders are on the same drive, so the files are moved at once.")
        } else {
            t(
                "The folders are on different drives: the files are copied and checked first, and only then removed from the old folder. This can take a while and needs free space for a second copy.",
            )
        };
        let lines = vec![
            Label::from(tf("From: {}", &[&from.display()])),
            Label::from(tf("To: {}", &[&to.display()])),
            Label::from(tf(
                "{} of downloaded models will be moved.",
                &[&i18n::bytes(bytes)],
            )),
            Label::from(how.to_string()),
        ];
        let prompt = StandardPrompt::custom(t("Move the downloaded models to the new folder?"))
            .title(t("Change models folder"))
            .lines(lines)
            .button(PromptChoice::Proceed, t("Move files"))
            .button(PromptChoice::Alternate, t("Change folder only"))
            .button(PromptChoice::Cancel, t("Cancel"));
        if self.dialogs.open_unless_open_in(ctx, prompt).is_ok() {
            self.pending_dialog = Some(PendingDialog::MoveModels { to });
        }
    }

    /// The confirmed models-folder change: queue it (`keep_files` changes only the setting).
    pub(crate) fn start_models_move(&mut self, to: PathBuf, keep_files: bool) {
        let from = vxa_core::paths::models_dir();
        self.models_move = Some(ModelsMove {
            bytes: if keep_files {
                0
            } else {
                vxa_core::paths::dir_size(&from)
            },
            to: to.clone(),
            started: Instant::now(),
        });
        self.queue.push_back((
            Action::StorageSetModelsDir {
                dir: to,
                keep_files,
            },
            Purpose::AfterStorageChange,
        ));
    }

    /// The progress window of a running models-folder move, with Cancel.
    pub(crate) fn models_move_ui(&mut self, ui: &mut Ui) {
        let running = self
            .dispatcher
            .running()
            .is_some_and(|(cli, _)| cli == "storage set-models-dir");
        let Some(job) = self.models_move.as_ref().filter(|_| running) else {
            if !running {
                self.models_move = None;
            }
            return;
        };
        if job.bytes == 0 {
            return;
        }
        let (fraction, file) = match &self.progress {
            Some((_, fraction, file)) => (fraction.unwrap_or(0.0).clamp(0.0, 1.0), file.clone()),
            None => (0.0, String::new()),
        };
        let done = (fraction * job.bytes as f64) as u64;
        let mut counts = tf("{} of {}", &[&i18n::bytes(done), &i18n::bytes(job.bytes)]);
        let secs = job.started.elapsed().as_secs_f64();
        if fraction > 0.02 && secs > 2.0 {
            counts.push_str(" · ");
            counts.push_str(&tf(
                "{} left",
                &[&i18n::duration(secs * (1.0 - fraction) / fraction)],
            ));
        }
        let step = if file.is_empty() {
            tf("To: {}", &[&job.to.display()])
        } else {
            tf("Moving {}", &[&file])
        };
        let out = JobProgress::new(t("Moving the models"), step)
            .fraction(Some(fraction as f32))
            .counts(counts)
            .show(ui);
        if out.answer == Some(JobAnswer::Cancel) {
            self.dispatcher.cancel();
        }
    }
}

/// A long file name (a hash) cut to its first and last characters.
pub(crate) fn short_name(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= 24 {
        return name.to_string();
    }
    let head: String = chars[..10].iter().collect();
    let tail: String = chars[chars.len() - 6..].iter().collect();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::short_name;

    #[test]
    fn long_hash_names_are_cut_short() {
        assert_eq!(short_name("ref_sample.wav"), "ref_sample.wav");
        let hash = "38fc7fc51c5e776e840414b6fd443962e9411b9654888fd7913e4da643cb857c";
        assert_eq!(short_name(hash), "38fc7fc51c…cb857c");
    }
}
