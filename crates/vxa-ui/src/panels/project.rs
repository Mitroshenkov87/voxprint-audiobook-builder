//! The Project panel: create/open a project, import text, split and list
//! chapters.

use std::borrow::Cow;
use std::path::PathBuf;

use craft_behavior::{ColumnWidth, keyed};
use craft_ui::buttons::Button;
use craft_ui::contract::{
    Bind, ColumnKey, ColumnSpec, Entry, Props as _, Show as _, ShowCollection as _,
    ShowContainer as _,
};
use craft_ui::display::{Shade, Text};
use craft_ui::form::{Field, FieldGroup};
use craft_ui::layout_components::Row;
use craft_ui::list::ListRow;
use craft_ui::pickers::Select;
use craft_ui::style::Variant;
use craft_ui::table::Table;
use craft_ui::text::{NumberField, TextField};
use egui::Ui;
use vxa_core::actions::Action;

use crate::app::{App, non_empty};
use crate::dispatch::Purpose;

const COL_TITLE: ColumnKey = ColumnKey::new("title");
const COL_NUM: ColumnKey = ColumnKey::new("num");
const COL_AUDIO: ColumnKey = ColumnKey::new("audio");

impl App {
    pub(crate) fn project_panel(&mut self, ui: &mut Ui) {
        let dir = self.project_path();
        let mut actions: Vec<(Action, Purpose)> = Vec::new();

        FieldGroup::new("Project").show(ui, |ui, _| {
            Field::new("Project folder").show(ui, |ui, _| {
                TextField::new("Project folder", Bind::bound(&mut self.project_dir)).show(ui);
            });
            Field::new("Title").show(ui, |ui, _| {
                TextField::new("Title", Bind::bound(&mut self.new_title)).show(ui);
            });
            Field::new("Language").show(ui, |ui, _| {
                TextField::new("Language", Bind::bound(&mut self.new_language)).show(ui);
            });
            Row::new().show(ui, |ui, _| {
                if Button::new("New project")
                    .variant(Variant::PRIMARY)
                    .show(ui)
                    .clicked()
                {
                    actions.push((
                        Action::ProjectCreate {
                            dir: dir.clone(),
                            title: non_empty(&self.new_title),
                            language: non_empty(&self.new_language),
                        },
                        Purpose::AfterProjectChange,
                    ));
                }
                if Button::new("Open project").show(ui).clicked() {
                    actions.push((
                        Action::ProjectOpen { dir: dir.clone() },
                        Purpose::AfterProjectChange,
                    ));
                }
                if Button::new("Refresh").show(ui).clicked() {
                    actions.push((Action::ProjectShow { dir: dir.clone() }, Purpose::Refresh));
                    actions.push((Action::ChaptersList { dir: dir.clone() }, Purpose::Refresh));
                }
            });
        });

        if let Some(project) = &self.project {
            FieldGroup::new("Current project").show(ui, |ui, _| {
                Text::new(format!(
                    "{} — {} (preset {})",
                    project.title, project.language, project.preset
                ))
                .show(ui);
                Text::new(format!(
                    "Voice: {} · Chapters: {} · Source: {}",
                    project.voice.as_deref().unwrap_or("none"),
                    project.chapters_count,
                    project.source.as_deref().unwrap_or("none"),
                ))
                .shade(Shade::Muted)
                .show(ui);
                Text::new(project.dir.clone()).shade(Shade::Faint).show(ui);
            });
        }

        FieldGroup::new("Import text").show(ui, |ui, _| {
            Field::new("Text file (.txt, .fb2, .epub)").show(ui, |ui, _| {
                TextField::new("Text file", Bind::bound(&mut self.import_file)).show(ui);
            });
            let import = Button::new("Import text")
                .enabled(!self.import_file.trim().is_empty())
                .show(ui);
            if import.clicked() {
                actions.push((
                    Action::TextImport {
                        dir: dir.clone(),
                        file: PathBuf::from(self.import_file.trim()),
                    },
                    Purpose::AfterProjectChange,
                ));
            }
        });

        FieldGroup::new("Chapters").show(ui, |ui, _| {
            Field::new("Split mode").show(ui, |ui, _| {
                let entries = [
                    Entry::new("auto".to_string(), "Auto"),
                    Entry::new("heading".to_string(), "Headings"),
                    Entry::new("size".to_string(), "By size"),
                ];
                Select::new("Split mode", Bind::bound(&mut self.split_mode), &entries).show(ui);
            });
            Field::new("Max chars (size mode)").show(ui, |ui, _| {
                NumberField::new("Max chars", Bind::bound(&mut self.max_chars)).show(ui);
            });
            if Button::new("Split chapters").show(ui).clicked() {
                actions.push((
                    Action::ChaptersSplit {
                        dir: dir.clone(),
                        mode: self.split_mode.clone(),
                        max_chars: self.max_chars.map(|chars| chars as usize),
                    },
                    Purpose::AfterProjectChange,
                ));
            }
            let source = keyed(&self.chapters, |row| row.index as usize)
                .with_text(|row| Cow::Borrowed(row.title.as_str()));
            Table::<usize>::new(
                "Chapters",
                vec![
                    ColumnSpec::new(COL_TITLE, "Title", ColumnWidth::fill(1.0)),
                    ColumnSpec::new(COL_NUM, "#", ColumnWidth::Controls(2.0)).numeric(),
                    ColumnSpec::new(COL_AUDIO, "Audio", ColumnWidth::Controls(8.0)),
                ],
            )
            .max_rows(12)
            .empty("No chapters yet")
            .selection(Bind::bound(&mut self.chapter_sel))
            .show_items(ui, &source, &mut |key, icx| {
                let row = &self.chapters[*key];
                ListRow::new(row.title.clone())
                    .cells(icx.cells())
                    .cell(COL_NUM, row.index.to_string())
                    .cell(
                        COL_AUDIO,
                        row.audio.clone().unwrap_or_else(|| "—".to_string()),
                    )
            });
        });

        for (action, purpose) in actions {
            self.queue.push_back((action, purpose));
        }
    }
}
