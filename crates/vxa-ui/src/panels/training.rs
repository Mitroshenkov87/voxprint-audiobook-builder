//! The Training panel: the TrainingConfig form, Save config, Dry run, Start
//! training (real LoRA run, needs an NVIDIA GPU) and the status.

use std::path::PathBuf;

use craft_theme::variant::Tone;
use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Shade, Text};
use craft_ui::form::{Field, FieldGroup};
use craft_ui::layout_components::Row;
use craft_ui::notices::Notice;
use craft_ui::style::Variant;
use craft_ui::text::{NumberField, TextField};
use egui::Ui;
use vxa_core::actions::Action;
use vxa_core::training::DEFAULT_BASE_MODEL;

use crate::app::{App, non_empty};
use crate::dispatch::Purpose;

impl App {
    pub(crate) fn training_panel(&mut self, ui: &mut Ui) {
        let dir = self.project_path();
        let mut actions: Vec<(Action, Purpose)> = Vec::new();

        Notice::new(
            Tone::Info,
            "Dry run validates the config and shows the plan. Start training runs a real LoRA training on the NVIDIA GPU (about 2-10 minutes per 30 minutes of speech); the voice lands in the project's trained/ folder.",
        )
        .show(ui);

        FieldGroup::new("Dataset and voice").show(ui, |ui, _| {
            Field::new("Dataset folder").show(ui, |ui, _| {
                TextField::new("Dataset folder", Bind::bound(&mut self.tr_dataset)).show(ui);
            });
            Field::new("Voice name").show(ui, |ui, _| {
                TextField::new("Voice name", Bind::bound(&mut self.tr_voice_name)).show(ui);
            });
            Text::new(format!(
                "Base model: {DEFAULT_BASE_MODEL} (fixed in this build)"
            ))
            .shade(Shade::Faint)
            .show(ui);
        });

        FieldGroup::new("Parameters").show(ui, |ui, _| {
            Field::new("Rank").show(ui, |ui, _| {
                NumberField::new("Rank", Bind::bound(&mut self.tr_rank)).show(ui);
            });
            Field::new("Alpha").show(ui, |ui, _| {
                NumberField::new("Alpha", Bind::bound(&mut self.tr_alpha)).show(ui);
            });
            Field::new("Learning rate").show(ui, |ui, _| {
                // Learning rates are around 1e-6; the default two decimals would show (and commit) 0.
                NumberField::new("Learning rate", Bind::bound(&mut self.tr_lr))
                    .max_decimals(8)
                    .show(ui);
            });
            Field::new("Epochs").show(ui, |ui, _| {
                NumberField::new("Epochs", Bind::bound(&mut self.tr_epochs)).show(ui);
            });
            Field::new("Batch size").show(ui, |ui, _| {
                NumberField::new("Batch size", Bind::bound(&mut self.tr_batch)).show(ui);
            });
            Field::new("Grad accumulation").show(ui, |ui, _| {
                NumberField::new("Grad accumulation", Bind::bound(&mut self.tr_grad_accum))
                    .show(ui);
            });
            Field::new("Adapter scale").show(ui, |ui, _| {
                NumberField::new("Adapter scale", Bind::bound(&mut self.tr_adapter_scale)).show(ui);
            });
        });

        Row::new().show(ui, |ui, _| {
            let save = Button::new("Save config")
                .variant(Variant::PRIMARY)
                .enabled(!self.tr_dataset.trim().is_empty())
                .show(ui);
            if save.clicked() {
                actions.push((
                    Action::TrainingConfig {
                        dir: dir.clone(),
                        dataset: PathBuf::from(self.tr_dataset.trim()),
                        voice_name: non_empty(&self.tr_voice_name),
                        rank: self.tr_rank.map(|v| v as u32),
                        alpha: self.tr_alpha.map(|v| v as u32),
                        lr: self.tr_lr,
                        epochs: self.tr_epochs.map(|v| v as u32),
                        batch_size: self.tr_batch.map(|v| v as u32),
                        grad_accum: self.tr_grad_accum.map(|v| v as u32),
                        adapter_scale: self.tr_adapter_scale,
                        gender: None,
                        license: None,
                        speaker: None,
                        source_url: None,
                    },
                    Purpose::AfterTrainingChange,
                ));
            }
            if Button::new("Dry run").show(ui).clicked() {
                actions.push((
                    Action::TrainingStart {
                        dir: dir.clone(),
                        dry_run: true,
                    },
                    Purpose::AfterTrainingChange,
                ));
            }
            if Button::new("Start training")
                .variant(Variant::PRIMARY)
                .show(ui)
                .clicked()
            {
                actions.push((
                    Action::TrainingStart {
                        dir: dir.clone(),
                        dry_run: false,
                    },
                    Purpose::AfterTrainingChange,
                ));
            }
            if Button::new("Refresh status").show(ui).clicked() {
                actions.push((
                    Action::TrainingStatus { dir: dir.clone() },
                    Purpose::Refresh,
                ));
            }
        });

        if let Some(state) = &self.training_state {
            Text::new(format!("Status: {state}"))
                .shade(Shade::Muted)
                .show(ui);
        }

        for (action, purpose) in actions {
            self.queue.push_back((action, purpose));
        }
    }
}
