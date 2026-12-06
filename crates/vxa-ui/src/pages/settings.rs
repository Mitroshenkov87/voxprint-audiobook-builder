//! The Settings page: General (appearance, language, narration quality,
//! engine, advanced values) and Storage (every folder the app uses, with
//! its size, Open folder, Change where that is safe, and Clear cache).

use craft_theme::TypeRole;
use craft_theme::variant::Tone;
use craft_ui::buttons::Button;
use craft_ui::choice::Segmented;
use craft_ui::contract::FieldLayout;
use craft_ui::contract::Sizing;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::Elide;
use craft_ui::display::{Divider, Shade, Text};
use craft_ui::form::Field;
use craft_ui::pickers::Select;
use craft_ui::sections::Section;
use craft_ui::style::Variant;
use craft_ui::text::TextField;
use egui::Ui;
use vxa_core::actions::Action;
use vxa_core::settings::ADVANCED_KEYS;

use super::book::preset_label;
use super::{SettingsTab, card_stack};
use crate::app::{App, PathDialog, StorageRow, fmt_bytes, icon};
use crate::dispatch::Purpose;
use crate::i18n::{Lang, t, tf};
use crate::kit;
use crate::prefs::ThemeMode;

const ENGINES: [&str; 3] = ["auto", "mock", "qwen3"];
const BACKENDS: [&str; 3] = ["cuda", "vulkan", "cpu"];

impl App {
    pub(crate) fn settings_page(&mut self, ui: &mut Ui) {
        kit::page_header(ui, t("Settings"), "");
        let tabs = [
            Entry::new(SettingsTab::General, t("General")),
            Entry::new(SettingsTab::Storage, t("Storage")),
        ];
        let before = self.settings_tab;
        Segmented::new(
            t("Settings section"),
            Bind::bound(&mut self.settings_tab),
            &tabs,
        )
        .show(ui);
        if self.settings_tab == SettingsTab::Storage && before != SettingsTab::Storage {
            self.queue_once(Action::StorageShow, Purpose::Probe);
        }
        match self.settings_tab {
            SettingsTab::General => self.general_settings(ui),
            SettingsTab::Storage => self.storage_settings(ui),
        }
    }

    fn general_settings(&mut self, ui: &mut Ui) {
        let mut theme = self.prefs.theme;
        let mut lang = self.prefs.language;
        card_stack("appearance").show(ui, |ui, _| {
            kit::card_title(ui, t("Appearance"));
            let modes: Vec<Entry<ThemeMode>> = ThemeMode::ALL
                .iter()
                .map(|m| Entry::new(*m, m.label()))
                .collect();
            Field::new(t("Theme"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    Segmented::new(t("Theme"), Bind::bound(&mut theme), &modes).show(ui);
                });
            let langs = [
                Entry::new(Lang::Ru, "Русский"),
                Entry::new(Lang::En, "English"),
            ];
            Field::new(t("Interface language"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    Segmented::new(t("Interface language"), Bind::bound(&mut lang), &langs)
                        .show(ui);
                });
        });
        if theme != self.prefs.theme {
            self.set_prefs(|p| p.theme = theme);
        }
        if lang != self.prefs.language {
            self.set_prefs(|p| p.language = lang);
        }

        let mut actions: Vec<(Action, Purpose)> = Vec::new();
        card_stack("narration-settings").show(ui, |ui, _| {
            kit::card_title(ui, t("Narration"));
            let presets: Vec<Entry<String>> = ["fast", "balanced", "best"]
                .iter()
                .map(|p| Entry::new((*p).to_string(), preset_label(p)))
                .collect();
            Field::new(t("Quality"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    Segmented::new(t("Quality"), Bind::bound(&mut self.set_preset), &presets)
                        .show(ui);
                });
            kit::hint(
                ui,
                t("Fast is good for checking a chapter; Best takes about three times longer."),
            );
            let models = [
                Entry::new("auto".to_string(), t("Automatic")),
                Entry::new("base".to_string(), t("Base model")),
                Entry::new("ru".to_string(), t("Russian model")),
            ];
            Field::new(t("Narration model"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    Select::new(
                        t("Narration model"),
                        Bind::bound(&mut self.set_tts_model),
                        &models,
                    )
                    .show(ui);
                });
            kit::hint(
                ui,
                t("Automatic: Russian text uses the optional Russian model when it is installed, everything else the base model. A book can choose its own."),
            );
            if vxa_core::settings::tempo_modes_enabled() {
                Field::new(t("Tempo"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        Segmented::new(
                            t("Tempo"),
                            Bind::bound(&mut self.set_tempo),
                            &super::tempo_entries(),
                        )
                        .show(ui);
                    });
                kit::hint(ui, super::tempo_hint());
            }
            Field::new(t("Pause between sentences, ms"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    TextField::new(
                        t("Pause between sentences, ms"),
                        Bind::bound(&mut self.set_pause_sentence),
                    )
                    .sizing(Sizing::FillWidth)
                    .show(ui);
                });
            kit::hint(
                ui,
                t("Silence from the end of one sentence to the start of the next. Shorter pauses after commas, colons and dashes follow from it."),
            );
            Field::new(t("Pause between paragraphs, ms"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    TextField::new(
                        t("Pause between paragraphs, ms"),
                        Bind::bound(&mut self.set_pause_paragraph),
                    )
                    .sizing(Sizing::FillWidth)
                    .show(ui);
                });
            Field::new(t("Seed"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    TextField::new(t("Seed"), Bind::bound(&mut self.set_seed))
                        .sizing(Sizing::FillWidth)
                        .show(ui);
                });
            kit::hint(
                ui,
                t("Random gives a new take every time (the result shows the seed used); a number repeats the same take."),
            );
            let engines: Vec<Entry<String>> = ENGINES
                .iter()
                .map(|e| Entry::new((*e).to_string(), *e))
                .collect();
            Field::new(t("Engine"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    Select::new(t("Engine"), Bind::bound(&mut self.set_engine), &engines).show(ui);
                });
            let backends: Vec<Entry<String>> = BACKENDS
                .iter()
                .map(|b| Entry::new((*b).to_string(), *b))
                .collect();
            Field::new(t("Graphics backend"))
                .layout(FieldLayout::Above)
                .show(ui, |ui, _| {
                    Select::new(
                        t("Graphics backend"),
                        Bind::bound(&mut self.set_gpu_backend),
                        &backends,
                    )
                    .show(ui);
                });
        });

        Section::new(t("Advanced"))
            .initially_open(false)
            .show(ui, |ui, _| {
                Field::new(t("Device"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        TextField::new(t("Device"), Bind::bound(&mut self.set_device))
                            .sizing(Sizing::FillWidth)
                            .show(ui);
                    });
                Field::new("Python")
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        if super::path_row(ui, "Python", &mut self.set_python) {
                            self.browse_program(ui.ctx(), crate::picker::PickFor::PythonPath);
                        }
                    });
                Field::new(t("MDL path"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        if super::path_row(ui, t("MDL path"), &mut self.set_mdl) {
                            self.browse_program(ui.ctx(), crate::picker::PickFor::MdlPath);
                        }
                    });
                if vxa_core::settings::tempo_modes_enabled() {
                    Field::new(t("Fine tempo, %"))
                        .layout(FieldLayout::Above)
                        .show(ui, |ui, _| {
                            TextField::new(t("Fine tempo, %"), Bind::bound(&mut self.set_tempo_fine))
                                .sizing(Sizing::FillWidth)
                                .show(ui);
                        });
                    kit::hint(
                        ui,
                        t("From -10 (a little slower) to 10 (a little faster) within the chosen tempo; 0 by default. It moves the voice towards the neighbouring tempo and shortens or lengthens the pauses."),
                    );
                }
                Field::new(t("Pace"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        TextField::new(t("Pace"), Bind::bound(&mut self.set_pace))
                            .sizing(Sizing::FillWidth)
                            .show(ui);
                    });
                kit::hint(
                    ui,
                    t("Speaking pace from 0.75 (slower) to 1.25 (faster); 1.0 is as generated. Other values time-stretch the finished audio, which can sound unnatural."),
                );
                for key in ADVANCED_KEYS {
                    Field::new(*key)
                        .layout(FieldLayout::Above)
                        .show(ui, |ui, _| {
                            let bind = Bind::bound(
                                self.advanced_edit.entry((*key).to_string()).or_default(),
                            );
                            TextField::new(*key, bind)
                                .sizing(Sizing::FillWidth)
                                .show(ui);
                        });
                }
                if let Some(map) = self.preset_values.as_ref().and_then(|v| v.as_object()) {
                    Text::new(t("Values of the current preset:"))
                        .shade(Shade::Faint)
                        .show(ui);
                    for (key, value) in map {
                        Text::new(format!("{key}: {value}"))
                            .shade(Shade::Muted)
                            .show(ui);
                    }
                }
                if let Some(info) = &self.worker_info {
                    Text::new(tf("Engines: {}", &[info]))
                        .shade(Shade::Muted)
                        .show(ui);
                }
            });

        kit::row(ui, |ui| {
            if Button::new(t("Save"))
                .variant(Variant::PRIMARY)
                .show(ui)
                .clicked()
            {
                actions.extend(self.changed_settings().into_iter().map(|(key, value)| {
                    (
                        Action::SettingsSet { key, value },
                        Purpose::AfterSettingsChange,
                    )
                }));
            }
            if Button::new(t("Undo changes")).show(ui).clicked() {
                actions.push((Action::SettingsList, Purpose::Refresh));
            }
            if Button::new(t("Check engine"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked()
            {
                actions.push((Action::WorkerStatus, Purpose::Refresh));
            }
        });
        self.queue.extend(actions);
    }

    /// The edited settings that differ from the listed ones.
    fn changed_settings(&self) -> Vec<(String, String)> {
        let current = |key: &str| {
            self.settings
                .get(key)
                .map_or_default(String::as_str)
                .to_string()
        };
        let mut changed = Vec::new();
        for (key, edit) in [
            ("preset", &self.set_preset),
            ("tts_model", &self.set_tts_model),
            ("pace", &self.set_pace),
            ("tempo", &self.set_tempo),
            ("tempo_fine", &self.set_tempo_fine),
            ("pause_sentence_ms", &self.set_pause_sentence),
            ("pause_paragraph_ms", &self.set_pause_paragraph),
            ("seed", &self.set_seed),
            ("engine", &self.set_engine),
            ("device", &self.set_device),
            ("gpu_backend", &self.set_gpu_backend),
            ("python", &self.set_python),
            ("mdl", &self.set_mdl),
        ] {
            if key.starts_with("tempo") && !vxa_core::settings::tempo_modes_enabled() {
                continue;
            }
            if current(key) != *edit {
                changed.push((key.to_string(), edit.clone()));
            }
        }
        for key in ADVANCED_KEYS {
            let full = format!("advanced.{key}");
            let edit = self.advanced_edit.get(*key).cloned().unwrap_or_default();
            if current(&full) != edit {
                changed.push((full, edit));
            }
        }
        changed
    }

    fn storage_settings(&mut self, ui: &mut Ui) {
        kit::hint(
            ui,
            t(
                "The program, the downloadable libraries and your projects are kept apart. Nothing goes to Documents unless you choose it.",
            ),
        );
        if self.storage.is_empty() {
            kit::hint(ui, t("Reading the folders…"));
            return;
        }
        let rows = std::mem::take(&mut self.storage);
        let mut open: Option<String> = None;
        let mut change: Option<PathDialog> = None;
        let mut clear = false;
        card_stack("storage").show(ui, |ui, _| {
            for (n, row) in rows.iter().enumerate() {
                if n > 0 {
                    Divider::horizontal().show(ui);
                }
                storage_row(ui, row, &mut open, &mut change, &mut clear);
            }
        });
        self.storage = rows;
        if let Some(path) = open {
            let path = std::path::PathBuf::from(path);
            let _ = std::fs::create_dir_all(&path);
            self.show_in_folder(ui.ctx(), &path);
        }
        if let Some(kind) = change {
            self.change_storage_folder(ui.ctx(), kind);
        }
        if clear {
            self.clear_cache(ui.ctx());
        }
    }
}

fn storage_title(key: &str) -> (&'static str, &'static str) {
    match key {
        "install" => (
            t("Program"),
            t("The installed app. Updates replace it; keep nothing of yours here."),
        ),
        "models" => (
            t("Models"),
            t("Narrator and voice models, shared by all VOXPrint apps."),
        ),
        "voices" => (
            t("Your voices"),
            t("Imported and trained voices registered in this app."),
        ),
        "projects" => (
            t("Projects"),
            t("New books are created here, each in its own folder."),
        ),
        "cache" => (
            t("Cache and temporary files"),
            t(
                "Work files of narration, export and training. Removed after a job finishes; a stopped job keeps them for a week so it can continue.",
            ),
        ),
        "settings" => (t("Settings"), t("Your preferences.")),
        _ => ("", ""),
    }
}

fn storage_row(
    ui: &mut Ui,
    row: &StorageRow,
    open: &mut Option<String>,
    change: &mut Option<PathDialog>,
    clear: &mut bool,
) {
    let (title, about) = storage_title(&row.key);
    kit::row(ui, |ui| {
        Text::new(if title.is_empty() {
            row.key.clone()
        } else {
            title.to_string()
        })
        .role(TypeRole::BodyStrong)
        .show(ui);
        // The program folder is not measured (it can be a large shared install dir).
        if row.key != "install" {
            kit::badge(ui, &fmt_bytes(row.size), Tone::Neutral);
        }
        if matches!(row.key.as_str(), "models" | "projects")
            && let Some(free) = row.free
        {
            kit::badge(ui, &tf("{} free", &[&fmt_bytes(free)]), Tone::Neutral);
        }
        if row.key == "cache" && row.note == "resumable" {
            kit::badge(ui, t("A stopped job can continue"), Tone::Warn);
        }
    });
    if !about.is_empty() {
        Text::new(about).shade(Shade::Muted).show(ui);
    }
    if row.key == "models" && !row.changeable {
        kit::hint(
            ui,
            t("Set by the VOXPRINT_MODELS_DIR environment variable, so it cannot be changed here."),
        );
    }
    kit::row(ui, |ui| {
        if Button::new(t("Open in file manager"))
            .icon(icon("folder_open"))
            .show(ui)
            .clicked()
        {
            *open = Some(row.path.clone());
        }
        let changes = match row.key.as_str() {
            "models" if row.changeable => Some(PathDialog::ModelsDir),
            "projects" => Some(PathDialog::ProjectsDir),
            _ => None,
        };
        if let Some(kind) = changes
            && Button::new(t("Change…")).show(ui).clicked()
        {
            *change = Some(kind);
        }
        if row.key == "cache"
            && Button::new(t("Clear cache…"))
                .icon(icon("trash"))
                .enabled(row.size > 0)
                .show(ui)
                .clicked()
        {
            *clear = true;
        }
        Text::new(row.path.clone())
            .shade(Shade::Faint)
            .elide(Elide::Path)
            .show(ui);
    });
}
