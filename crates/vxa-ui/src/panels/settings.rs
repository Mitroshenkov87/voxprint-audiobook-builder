//! The Settings panel: quality preset (Fast/Balanced/Best) with the raw
//! preset values in an Advanced collapsible, engine, device, gpu_backend,
//! python and mdl paths, and the worker status.

use craft_ui::buttons::Button;
use craft_ui::choice::Segmented;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Shade, Text};
use craft_ui::form::{Field, FieldGroup};
use craft_ui::layout_components::Row;
use craft_ui::pickers::Select;
use craft_ui::sections::Section;
use craft_ui::style::Variant;
use craft_ui::text::TextField;
use egui::Ui;
use vxa_core::actions::Action;
use vxa_core::settings::ADVANCED_KEYS;

use crate::app::App;
use crate::dispatch::Purpose;

const ENGINES: [&str; 3] = ["auto", "mock", "qwen3"];
const BACKENDS: [&str; 3] = ["cuda", "vulkan", "cpu"];

impl App {
    pub(crate) fn settings_panel(&mut self, ui: &mut Ui) {
        let mut actions: Vec<(Action, Purpose)> = Vec::new();

        FieldGroup::new("Quality").show(ui, |ui, _| {
            let entries = [
                Entry::new("fast".to_string(), "Fast"),
                Entry::new("balanced".to_string(), "Balanced"),
                Entry::new("best".to_string(), "Best"),
            ];
            Field::new("Quality preset").show(ui, |ui, _| {
                Segmented::new(
                    "Quality preset",
                    Bind::bound(&mut self.set_preset),
                    &entries,
                )
                .show(ui);
            });
        });

        FieldGroup::new("Engine").show(ui, |ui, _| {
            let engines: Vec<Entry<String>> = ENGINES
                .iter()
                .map(|engine| Entry::new((*engine).to_string(), *engine))
                .collect();
            Field::new("Engine").show(ui, |ui, _| {
                Select::new("Engine", Bind::bound(&mut self.set_engine), &engines).show(ui);
            });
            Field::new("Device").show(ui, |ui, _| {
                TextField::new("Device", Bind::bound(&mut self.set_device)).show(ui);
            });
            let backends: Vec<Entry<String>> = BACKENDS
                .iter()
                .map(|backend| Entry::new((*backend).to_string(), *backend))
                .collect();
            Field::new("GPU backend").show(ui, |ui, _| {
                Select::new(
                    "GPU backend",
                    Bind::bound(&mut self.set_gpu_backend),
                    &backends,
                )
                .show(ui);
            });
            Field::new("Python").show(ui, |ui, _| {
                TextField::new("Python", Bind::bound(&mut self.set_python)).show(ui);
            });
            Field::new("MDL path").show(ui, |ui, _| {
                TextField::new("MDL path", Bind::bound(&mut self.set_mdl)).show(ui);
            });
        });

        Section::new("Advanced (raw preset values)")
            .initially_open(false)
            .show(ui, |ui, _| {
                for key in ADVANCED_KEYS {
                    Field::new(*key).show(ui, |ui, _| {
                        let bind =
                            Bind::bound(self.advanced_edit.entry((*key).to_string()).or_default());
                        TextField::new(*key, bind).show(ui);
                    });
                }
                if let Some(values) = &self.preset_values {
                    Text::new("Resolved values of the current preset:")
                        .shade(Shade::Faint)
                        .show(ui);
                    if let Some(map) = values.as_object() {
                        for (key, value) in map {
                            Text::new(format!("{key}: {value}"))
                                .shade(Shade::Muted)
                                .show(ui);
                        }
                    }
                }
            });

        Row::new().show(ui, |ui, _| {
            if Button::new("Save settings")
                .variant(Variant::PRIMARY)
                .show(ui)
                .clicked()
            {
                let mut changed: Vec<(String, String)> = Vec::new();
                let base = [
                    ("preset", &self.set_preset),
                    ("engine", &self.set_engine),
                    ("device", &self.set_device),
                    ("gpu_backend", &self.set_gpu_backend),
                    ("python", &self.set_python),
                    ("mdl", &self.set_mdl),
                ];
                for (key, edit) in base {
                    if self
                        .settings
                        .get(key)
                        .map(String::as_str)
                        .unwrap_or_default()
                        != edit.as_str()
                    {
                        changed.push((key.to_string(), edit.clone()));
                    }
                }
                for key in ADVANCED_KEYS {
                    let full = format!("advanced.{key}");
                    let edit = self.advanced_edit.get(*key).cloned().unwrap_or_default();
                    if self
                        .settings
                        .get(&full)
                        .map(String::as_str)
                        .unwrap_or_default()
                        != edit.as_str()
                    {
                        changed.push((full, edit));
                    }
                }
                for (key, value) in changed {
                    actions.push((
                        Action::SettingsSet { key, value },
                        Purpose::AfterSettingsChange,
                    ));
                }
            }
            if Button::new("Reload").show(ui).clicked() {
                actions.push((Action::SettingsList, Purpose::Refresh));
            }
            if Button::new("Worker status").show(ui).clicked() {
                actions.push((Action::WorkerStatus, Purpose::Refresh));
            }
        });

        if let Some(info) = &self.worker_info {
            Text::new(format!("Worker: {info}"))
                .shade(Shade::Muted)
                .show(ui);
        }

        for (action, purpose) in actions {
            self.queue.push_back((action, purpose));
        }
    }
}
