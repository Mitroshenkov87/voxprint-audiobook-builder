//! The Training page: the dataset and the new voice's name, gender and
//! licence on the left, the `LoRA` parameters in an expander, and the run card
//! (Check, Start training, Stop) with its progress on the right.

use std::path::PathBuf;

use craft_ui::buttons::Button;
use craft_ui::contract::FieldLayout;
use craft_ui::contract::Sizing;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::Progress;
use craft_ui::form::Field;
use craft_ui::pickers::Select;
use craft_ui::sections::Section;
use craft_ui::style::Variant;
use craft_ui::text::{NumberField, TextField};
use egui::Ui;
use vxa_core::actions::Action;

use super::card_stack;
use crate::app::{App, icon, non_empty};
use crate::dispatch::Purpose;
use crate::i18n::{self, t, tf};
use crate::kit;

impl App {
    pub(crate) fn training_page(&mut self, ui: &mut Ui) {
        kit::page_header(
            ui,
            t("Training"),
            t(
                "Teach a new voice from your recordings. Training runs on this computer; the finished voice appears in Voices.",
            ),
        );
        if self.project.is_none() {
            kit::hint(
                ui,
                t(
                    "Open a book project first: the training run and its result are kept in the project folder.",
                ),
            );
            return;
        }
        let wide = ui.available_width() > 860.0;
        if wide {
            ui.columns(2, |cols| {
                let (left, right) = cols.split_at_mut(1);
                self.dataset_card(&mut left[0]);
                self.run_card(&mut right[0]);
            });
        } else {
            self.dataset_card(ui);
            self.run_card(ui);
        }
    }

    fn dataset_card(&mut self, ui: &mut Ui) {
        card_stack("dataset").show(ui, |ui, _| {
            kit::card_title(ui, t("Recordings"));
            kit::hint(ui, t("A folder with clean recordings of one speaker (WAV, 24 kHz or more) and their texts."));
            Field::new(t("Dataset folder")).layout(FieldLayout::Above).show(ui, |ui, _| {
                if super::path_row(ui, t("Dataset folder"), &mut self.tr_dataset) {
                    self.browse_dataset(ui.ctx());
                }
            });
            Field::new(t("Voice name")).layout(FieldLayout::Above).show(ui, |ui, _| {
                TextField::new(t("Voice name"), Bind::bound(&mut self.tr_voice_name)).sizing(Sizing::FillWidth).show(ui);
            });
            let genders = [
                Entry::new("female".to_string(), t("Female")),
                Entry::new("male".to_string(), t("Male")),
            ];
            Field::new(t("Gender")).layout(FieldLayout::Above).show(ui, |ui, _| {
                Select::new(t("Gender"), Bind::bound(&mut self.tr_gender), &genders).show(ui);
            });
            Field::new(t("Licence")).layout(FieldLayout::Above).show(ui, |ui, _| {
                TextField::new(t("Licence"), Bind::bound(&mut self.tr_license)).sizing(Sizing::FillWidth).show(ui);
            });
        });
        ui.add_space(12.0);
        Section::new(t("LoRA parameters"))
            .initially_open(false)
            .show(ui, |ui, _| {
                Field::new(t("Rank"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        NumberField::new(t("Rank"), Bind::bound(&mut self.tr_rank)).show(ui);
                    });
                Field::new(t("Alpha"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        NumberField::new(t("Alpha"), Bind::bound(&mut self.tr_alpha)).show(ui);
                    });
                Field::new(t("Learning rate"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        // Learning rates are around 1e-6; two decimals would show (and commit) 0.
                        NumberField::new(t("Learning rate"), Bind::bound(&mut self.tr_lr))
                            .max_decimals(8)
                            .show(ui);
                    });
                Field::new(t("Epochs"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        NumberField::new(t("Epochs"), Bind::bound(&mut self.tr_epochs)).show(ui);
                    });
                Field::new(t("Batch size"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        NumberField::new(t("Batch size"), Bind::bound(&mut self.tr_batch)).show(ui);
                    });
                Field::new(t("Gradient accumulation"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        NumberField::new(
                            t("Gradient accumulation"),
                            Bind::bound(&mut self.tr_grad_accum),
                        )
                        .show(ui);
                    });
                Field::new(t("Adapter scale"))
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        NumberField::new(
                            t("Adapter scale"),
                            Bind::bound(&mut self.tr_adapter_scale),
                        )
                        .show(ui);
                    });
            });
    }

    fn run_card(&mut self, ui: &mut Ui) {
        let dir = self.project_path();
        let training = self
            .dispatcher
            .running()
            .filter(|(cli, _)| cli.starts_with("training start"))
            .map(|(_, since)| since.elapsed().as_secs_f64());
        let has_dataset = !self.tr_dataset.trim().is_empty();
        let mut start: Option<bool> = None;
        let mut stop = false;
        let mut show = false;
        card_stack("run").show(ui, |ui, _| {
            kit::card_title(ui, t("Run"));
            if let Some(elapsed) = training {
                let (stage, fraction, message) = self.progress.clone().unwrap_or_default();
                match fraction {
                    Some(f) => Progress::new(f as f32).show(ui),
                    None => Progress::indeterminate().show(ui),
                };
                let mut line = if stage.is_empty() { message } else { format!("{stage} · {message}") };
                if let Some(f) = fraction.filter(|f| *f > 0.02) {
                    line = format!("{line} · {}", tf("about {} left", &[&i18n::duration(elapsed * (1.0 - f) / f)]));
                }
                kit::hint(ui, &line);
            } else {
                let state = training_state_label(self.training_state.as_deref());
                kit::hint(ui, &tf("Status: {}", &[&state]));
            }
            kit::hint(ui, t("Work files go to the app cache and are removed when training finishes; a stopped run keeps them so it can continue."));
            kit::row(ui, |ui| {
                if Button::new(t("Check")).tooltip(t("Check the recordings and settings without training")).enabled(has_dataset && training.is_none()).show(ui).clicked() {
                    start = Some(true);
                }
                if Button::new(t("Stop")).icon(icon("x_circle")).enabled(training.is_some()).show(ui).clicked() {
                    stop = true;
                }
                if Button::new(t("Start training"))
                    .icon(icon("sparkles"))
                    .variant(Variant::PRIMARY)
                    .enabled(has_dataset && training.is_none())
                    .show(ui)
                    .clicked()
                {
                    start = Some(false);
                }
            });
            show = Button::new(t("Show in folder")).icon(icon("folder")).variant(Variant::GHOST).show(ui).clicked();
        });
        if stop {
            self.dispatcher.cancel();
        }
        if show {
            let trained = dir.join("trained");
            self.show_in_folder(ui.ctx(), if trained.exists() { &trained } else { &dir });
        }
        if let Some(dry_run) = start {
            self.queue.push_back((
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
                    gender: non_empty(&self.tr_gender),
                    license: non_empty(&self.tr_license),
                    speaker: None,
                    source_url: None,
                },
                Purpose::AfterTrainingChange,
            ));
            self.queue.push_back((
                Action::TrainingStart { dir, dry_run },
                if dry_run {
                    Purpose::AfterTrainingChange
                } else {
                    Purpose::Result
                },
            ));
        }
    }
}

/// The training state from `training status` in the interface language.
fn training_state_label(state: Option<&str>) -> String {
    let Some(state) = state else {
        return t("Not started").to_string();
    };
    let (word, rest) = state
        .split_once(": ")
        .map_or((state, None), |(w, r)| (w, Some(r)));
    let word = match word {
        "none" | "" => t("Not started"),
        "dry-run-ok" => t("Check passed"),
        "invalid" => t("Check failed"),
        "training" => t("Training"),
        "trained" => t("Finished"),
        "failed" => t("Failed"),
        "cancelled" => t("Stopped"),
        _ => return state.to_string(),
    };
    match rest {
        Some(rest) => format!("{word}: {rest}"),
        None => word.to_string(),
    }
}
