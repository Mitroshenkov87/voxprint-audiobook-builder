//! The Models panel: the model catalog with licence tags and install state,
//! per-feature "What does this need?" with a confirmation dialog, download
//! with progress and Cancel, and Remove with a confirmation.

use std::borrow::Cow;

use craft_behavior::{ColumnWidth, keyed};
use craft_theme::variant::{Emphasis, Tone};
use craft_ui::buttons::Button;
use craft_ui::contract::{
    Bind, ColumnKey, ColumnSpec, Entry, Props as _, Show as _, ShowCollection as _,
    ShowContainer as _,
};
use craft_ui::display::Badge;
use craft_ui::form::{Field, FieldGroup};
use craft_ui::layout_components::Row;
use craft_ui::list::ListRow;
use craft_ui::pickers::Select;
use craft_ui::style::Variant;
use craft_ui::table::Table;
use egui::Ui;
use vxa_core::actions::Action;

use crate::app::{App, fmt_bytes};
use crate::dispatch::Purpose;

const COL_NAME: ColumnKey = ColumnKey::new("name");
const COL_PURPOSE: ColumnKey = ColumnKey::new("purpose");
const COL_SIZE: ColumnKey = ColumnKey::new("size");
const COL_LICENCE: ColumnKey = ColumnKey::new("licence");
const COL_TAG: ColumnKey = ColumnKey::new("tag");
const COL_STATE: ColumnKey = ColumnKey::new("state");

impl App {
    pub(crate) fn models_panel(&mut self, ui: &mut Ui) {
        let mut actions: Vec<(Action, Purpose)> = Vec::new();
        // A remove confirmation opens from here; the dialog answer queues the
        // actual `model remove`.
        let mut remove: Option<(String, String)> = None;

        FieldGroup::new("Models").show(ui, |ui, _| {
            if Button::new("Refresh").show(ui).clicked() {
                actions.push((Action::ModelList, Purpose::Refresh));
            }

            let source = keyed(&self.models, |row| row.id.clone())
                .with_text(|row| Cow::Borrowed(row.label.as_str()));
            Table::<String>::new(
                "Models",
                vec![
                    ColumnSpec::new(COL_NAME, "Name", ColumnWidth::fill(1.0)),
                    ColumnSpec::new(COL_PURPOSE, "Purpose", ColumnWidth::Controls(6.0)),
                    ColumnSpec::new(COL_SIZE, "Size", ColumnWidth::Controls(3.5)).numeric(),
                    ColumnSpec::new(COL_LICENCE, "Licence", ColumnWidth::Controls(6.0)),
                    ColumnSpec::new(COL_TAG, "Tag", ColumnWidth::Controls(6.0)),
                    ColumnSpec::new(COL_STATE, "State", ColumnWidth::Controls(3.5)),
                ],
            )
            .empty("No models")
            .selection(Bind::bound(&mut self.model_sel))
            .show_items(ui, &source, &mut |key, icx| {
                let Some(row) = self.models.iter().find(|row| row.id == *key) else {
                    return ListRow::new(key.clone());
                };
                let row_out = ListRow::new(row.label.clone())
                    .cells(icx.cells())
                    .cell(COL_PURPOSE, row.purpose.clone())
                    .cell(COL_SIZE, fmt_bytes(row.size))
                    .cell(COL_LICENCE, row.license.clone())
                    .cell(COL_STATE, row.state.clone());
                match &row.licence_tag {
                    Some(tag) => row_out.cell_field(
                        COL_TAG,
                        Badge::new(tag.clone()).variant(Variant::look(Emphasis::Soft, Tone::Warn)),
                        |_| {},
                    ),
                    None => row_out.cell(COL_TAG, ""),
                }
            });

            Row::new().show(ui, |ui, _| {
                let selected = self
                    .model_sel
                    .lead
                    .as_ref()
                    .and_then(|key| self.models.iter().find(|row| &row.id == key));
                let download = Button::new("Download selected")
                    .enabled(selected.is_some_and(|row| row.state != "installed"))
                    .show(ui);
                if download.clicked()
                    && let Some(row) = selected
                {
                    actions.push((
                        Action::ModelDownload {
                            ids: vec![row.id.clone()],
                            yes: false,
                        },
                        Purpose::ConfirmNeeds {
                            feature: row.label.clone(),
                        },
                    ));
                }
                let remove_button = Button::new("Remove")
                    .variant(Variant::DANGER)
                    .enabled(selected.is_some_and(|row| row.state != "missing"))
                    .show(ui);
                if remove_button.clicked()
                    && let Some(row) = selected
                {
                    remove = Some((row.id.clone(), row.label.clone()));
                }
            });
        });

        FieldGroup::new("What does this need?").show(ui, |ui, _| {
            let mut entries = vec![
                Entry::new("all-ready-voices".to_string(), "All ready voices"),
                Entry::new("llm".to_string(), "Text LLM (GGUF runtime)"),
            ];
            for voice in &self.voices {
                entries.push(Entry::new(
                    format!("narrate:{}", voice.id),
                    format!("Narrate: {}", voice.name),
                ));
            }
            Field::new("Feature").show(ui, |ui, _| {
                Select::new("Feature", Bind::bound(&mut self.needs_feature), &entries).show(ui);
            });
            if Button::new("What does this need?").show(ui).clicked() {
                actions.push((
                    Action::ModelNeeds {
                        feature: self.needs_feature.clone(),
                    },
                    Purpose::ConfirmNeeds {
                        feature: self.needs_feature.clone(),
                    },
                ));
            }
        });

        for (action, purpose) in actions {
            self.queue.push_back((action, purpose));
        }
        if let Some((id, label)) = remove {
            self.open_remove_dialog(ui.ctx(), id, label);
        }
    }
}
