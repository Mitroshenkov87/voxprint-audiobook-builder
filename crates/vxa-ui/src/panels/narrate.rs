//! The Narrate panel: sample, chapter and book narration with progress, a
//! message log and Cancel.

use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Progress, Shade, Text};
use craft_ui::form::{Field, FieldGroup};
use craft_ui::layout_components::Row;
use craft_ui::pickers::Select;
use craft_ui::style::Variant;
use craft_ui::text::{NumberField, TextField};
use egui::Ui;
use vxa_core::actions::Action;

use crate::app::{App, non_empty};
use crate::dispatch::Purpose;

impl App {
    pub(crate) fn narrate_panel(&mut self, ui: &mut Ui) {
        let dir = self.project_path();
        let mut actions: Vec<(Action, Purpose)> = Vec::new();

        FieldGroup::new("Sample").show(ui, |ui, _| {
            let entries: Vec<Entry<String>> = self
                .voices
                .iter()
                .map(|voice| {
                    Entry::new(
                        voice.id.clone(),
                        format!("{} ({}, {})", voice.name, voice.gender, voice.language),
                    )
                })
                .collect();
            Field::new("Voice").show(ui, |ui, _| {
                Select::new("Voice", Bind::bound(&mut self.sample_voice), &entries).show(ui);
            });
            Field::new("Text").show(ui, |ui, _| {
                TextField::new("Text", Bind::bound(&mut self.sample_text))
                    .lines(4)
                    .show(ui);
            });
            Field::new("Output WAV").show(ui, |ui, _| {
                TextField::new("Output WAV", Bind::bound(&mut self.sample_out)).show(ui);
            });
            let sample = Button::new("Narrate sample")
                .variant(Variant::PRIMARY)
                .enabled(!self.sample_voice.is_empty() && !self.sample_text.trim().is_empty())
                .show(ui);
            if sample.clicked() {
                let out = non_empty(&self.sample_out)
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| dir.join("sample.wav"));
                actions.push((
                    Action::NarrateSample {
                        voice: self.sample_voice.clone(),
                        text: self.sample_text.clone(),
                        out,
                        preset: None,
                    },
                    Purpose::Refresh,
                ));
            }
        });

        FieldGroup::new("Book").show(ui, |ui, _| {
            Field::new("Chapter number").show(ui, |ui, _| {
                NumberField::new("Chapter number", Bind::bound(&mut self.chapter_n)).show(ui);
            });
            Row::new().show(ui, |ui, _| {
                let chapter = Button::new("Narrate chapter")
                    .enabled(self.chapter_n.is_some_and(|n| n >= 1.0))
                    .show(ui);
                if chapter.clicked()
                    && let Some(n) = self.chapter_n
                {
                    actions.push((
                        Action::NarrateChapter {
                            dir: dir.clone(),
                            n: n as u32,
                        },
                        Purpose::Refresh,
                    ));
                }
                if Button::new("Narrate book").show(ui).clicked() {
                    actions.push((Action::NarrateBook { dir: dir.clone() }, Purpose::Refresh));
                }
                if Button::new("Cancel")
                    .variant(Variant::DANGER)
                    .enabled(self.dispatcher.busy())
                    .show(ui)
                    .clicked()
                {
                    self.dispatcher.cancel();
                }
            });
        });

        if let Some((stage, fraction, message)) = &self.progress {
            FieldGroup::new("Progress").show(ui, |ui, _| {
                match fraction {
                    Some(fraction) => Progress::new(*fraction as f32).show(ui),
                    None => Progress::indeterminate().show(ui),
                };
                Text::new(if stage.is_empty() {
                    message.clone()
                } else {
                    format!("[{stage}] {message}")
                })
                .shade(Shade::Muted)
                .show(ui);
            });
        }

        if !self.log.is_empty() {
            FieldGroup::new("Log").show(ui, |ui, _| {
                for line in self.log.iter().rev().take(8).rev() {
                    Text::new(line.clone()).shade(Shade::Muted).show(ui);
                }
            });
        }

        for (action, purpose) in actions {
            self.queue.push_back((action, purpose));
        }
    }
}
