//! The Export panel: format, output path and the Export button.

use std::path::PathBuf;

use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft_ui::form::{Field, FieldGroup};
use craft_ui::pickers::Select;
use craft_ui::style::Variant;
use craft_ui::text::TextField;
use egui::Ui;
use vxa_core::actions::Action;

use crate::app::App;
use crate::dispatch::Purpose;

const FORMATS: [&str; 4] = ["wav", "flac", "mp3", "m4b"];

impl App {
    pub(crate) fn export_panel(&mut self, ui: &mut Ui) {
        let dir = self.project_path();
        let mut actions: Vec<(Action, Purpose)> = Vec::new();

        FieldGroup::new("Export audiobook").show(ui, |ui, _| {
            let entries: Vec<Entry<String>> = FORMATS
                .iter()
                .map(|format| Entry::new((*format).to_string(), *format))
                .collect();
            Field::new("Format").show(ui, |ui, _| {
                Select::new("Format", Bind::bound(&mut self.export_format), &entries).show(ui);
            });
            Field::new("Output file").show(ui, |ui, _| {
                TextField::new("Output file", Bind::bound(&mut self.export_out)).show(ui);
            });
            let export = Button::new("Export")
                .variant(Variant::PRIMARY)
                .enabled(!self.export_out.trim().is_empty())
                .show(ui);
            if export.clicked() {
                actions.push((
                    Action::Export {
                        dir: dir.clone(),
                        format: self.export_format.clone(),
                        out: PathBuf::from(self.export_out.trim()),
                    },
                    Purpose::Refresh,
                ));
            }
        });

        for (action, purpose) in actions {
            self.queue.push_back((action, purpose));
        }
    }
}
