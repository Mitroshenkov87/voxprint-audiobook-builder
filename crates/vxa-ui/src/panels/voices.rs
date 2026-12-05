//! The Voices panel: the ready-voice catalog with licence tags, Pick and
//! Preview.

use std::borrow::Cow;

use craft_behavior::{ColumnWidth, keyed};
use craft_theme::variant::{Emphasis, Tone};
use craft_ui::buttons::Button;
use craft_ui::choice::Checkbox;
use craft_ui::contract::{
    Bind, ColumnKey, ColumnSpec, Props as _, Show as _, ShowCollection as _, ShowContainer as _,
};
use craft_ui::display::Badge;
use craft_ui::form::FieldGroup;
use craft_ui::layout_components::Row;
use craft_ui::list::ListRow;
use craft_ui::style::Variant;
use craft_ui::table::Table;
use egui::Ui;
use vxa_core::actions::Action;

use crate::app::App;
use crate::dispatch::Purpose;

const COL_NAME: ColumnKey = ColumnKey::new("name");
const COL_GENDER: ColumnKey = ColumnKey::new("gender");
const COL_LANGUAGE: ColumnKey = ColumnKey::new("language");
const COL_LICENCE: ColumnKey = ColumnKey::new("licence");
const COL_TAG: ColumnKey = ColumnKey::new("tag");
const COL_READY: ColumnKey = ColumnKey::new("ready");
const COL_INSTALLED: ColumnKey = ColumnKey::new("installed");

impl App {
    pub(crate) fn voices_panel(&mut self, ui: &mut Ui) {
        let dir = self.project_path();
        let mut actions: Vec<(Action, Purpose)> = Vec::new();

        FieldGroup::new("Voice library").show(ui, |ui, _| {
            Row::new().show(ui, |ui, _| {
                if Button::new("Refresh").show(ui).clicked() {
                    actions.push((
                        Action::VoiceList {
                            gender: None,
                            ready_only: self.voices_ready_only,
                        },
                        Purpose::Refresh,
                    ));
                }
                let ready_only = Checkbox::new(Bind::bound(&mut self.voices_ready_only))
                    .label("Ready only")
                    .show(ui);
                if ready_only.value().is_some() {
                    actions.push((
                        Action::VoiceList {
                            gender: None,
                            ready_only: self.voices_ready_only,
                        },
                        Purpose::Refresh,
                    ));
                }
            });

            let source = keyed(&self.voices, |row| row.id.clone())
                .with_text(|row| Cow::Borrowed(row.name.as_str()));
            Table::<String>::new(
                "Voices",
                vec![
                    ColumnSpec::new(COL_NAME, "Name", ColumnWidth::fill(1.0)),
                    ColumnSpec::new(COL_GENDER, "Gender", ColumnWidth::Controls(3.0)),
                    ColumnSpec::new(COL_LANGUAGE, "Language", ColumnWidth::Controls(3.0)),
                    ColumnSpec::new(COL_LICENCE, "Licence", ColumnWidth::Controls(6.0)),
                    ColumnSpec::new(COL_TAG, "Tag", ColumnWidth::Controls(6.0)),
                    ColumnSpec::new(COL_READY, "Ready", ColumnWidth::Controls(2.5)),
                    ColumnSpec::new(COL_INSTALLED, "Installed", ColumnWidth::Controls(3.0)),
                ],
            )
            .empty("No voices")
            .selection(Bind::bound(&mut self.voice_sel))
            .show_items(ui, &source, &mut |key, icx| {
                let Some(row) = self.voices.iter().find(|row| row.id == *key) else {
                    return ListRow::new(key.clone());
                };
                let row_out = ListRow::new(row.name.clone())
                    .cells(icx.cells())
                    .cell(COL_GENDER, row.gender.clone())
                    .cell(COL_LANGUAGE, row.language.clone())
                    .cell(COL_LICENCE, row.license.clone())
                    .cell(COL_READY, if row.ready { "yes" } else { "no" })
                    .cell(COL_INSTALLED, if row.installed { "yes" } else { "no" });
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
                let picked = self
                    .voice_sel
                    .lead
                    .as_ref()
                    .and_then(|key| self.voices.iter().find(|row| &row.id == key));
                let pick = Button::new("Pick")
                    .variant(Variant::PRIMARY)
                    .enabled(picked.is_some())
                    .show(ui);
                if pick.clicked()
                    && let Some(voice) = picked
                {
                    actions.push((
                        Action::VoicePick {
                            dir: dir.clone(),
                            id: voice.id.clone(),
                        },
                        Purpose::AfterVoicePick,
                    ));
                }
                let preview = Button::new("Preview").enabled(picked.is_some()).show(ui);
                if preview.clicked()
                    && let Some(voice) = picked
                {
                    let out = Some(dir.join(format!("preview-{}.wav", voice.id)));
                    actions.push((
                        Action::VoicePreview {
                            id: voice.id.clone(),
                            text: None,
                            out,
                        },
                        Purpose::Refresh,
                    ));
                }
            });
        });

        for (action, purpose) in actions {
            self.queue.push_back((action, purpose));
        }
    }
}
