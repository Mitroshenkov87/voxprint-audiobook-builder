//! The five pages of the window and the navigation pane that switches
//! between them (a left pane of icon + label items, Settings pinned at the
//! bottom, an accent pill on the selected item; icons only when compact).

mod book;
mod models;
mod settings;
pub(crate) mod training;
mod voices;

use craft_theme::variant::Tone;
use craft_ui::buttons::{Button, IconButton};
use craft_ui::contract::Entry;
use craft_ui::contract::FieldLayout;
use craft_ui::contract::Sizing;
use craft_ui::contract::{Bind, Gap, Pad, Props as _, Scroll, Show as _, ShowContainer as _};
use craft_ui::dialog::Dialog;
use craft_ui::display::{Shade, Text};
use craft_ui::form::Field;
use craft_ui::layout_components::Stack;
use craft_ui::notices::{Notice, NoticeAction, NoticeLayout};
use craft_ui::pickers::Select;
use craft_ui::primitives::HAlign;
use craft_ui::runtime::env::Env;
use craft_ui::sections::{DialogRole, FooterButton};
use craft_ui::style::{SurfaceKind, Variant};
use craft_ui::text::TextField;
use egui::Ui;
use vxa_core::actions::Action;

use crate::app::{App, PathDialog, icon, non_empty};
use crate::dispatch::Purpose;
use crate::i18n::t;

/// Below this window width the navigation pane folds to icons on its own.
pub const AUTO_COMPACT_WIDTH: f32 = 900.0;

/// One page of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Book,
    Voices,
    Training,
    Models,
    Settings,
}

/// The two tabs of the Settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsTab {
    General,
    Storage,
}

impl Page {
    /// Every page in navigation order.
    pub const ALL: [Page; 5] = [
        Page::Book,
        Page::Voices,
        Page::Training,
        Page::Models,
        Page::Settings,
    ];

    /// The page a `--page` value names (`storage` opens Settings).
    pub fn from_arg(arg: &str) -> Option<Page> {
        Some(match arg {
            "book" => Page::Book,
            "voices" => Page::Voices,
            "training" => Page::Training,
            "models" => Page::Models,
            "settings" | "storage" => Page::Settings,
            _ => return None,
        })
    }

    /// The page's name in the navigation pane.
    pub fn label(self) -> &'static str {
        match self {
            Page::Book => t("Book"),
            Page::Voices => t("Voices"),
            Page::Training => t("Training"),
            Page::Models => t("Downloads"),
            Page::Settings => t("Settings"),
        }
    }

    /// The page's icon.
    pub fn icon(self) -> &'static str {
        match self {
            Page::Book => "bookmark",
            Page::Voices => "mic",
            Page::Training => "sparkles",
            Page::Models => "layers",
            Page::Settings => "settings",
        }
    }
}

impl App {
    /// The navigation pane.
    pub(crate) fn nav(&mut self, ui: &mut Ui, compact: bool) {
        let width = if compact { 48.0 } else { 220.0 };
        ui.set_min_width(width);
        ui.set_max_width(width);
        Stack::new()
            .pad(Pad::Regular)
            .gap(Gap::Item)
            .fill()
            .show(ui, |ui, _| {
                let toggle = IconButton::new(icon("menu"))
                    .label(t("Show or hide the navigation labels"))
                    .variant(Variant::GHOST)
                    .show(ui);
                if toggle.clicked() {
                    self.set_prefs(|p| p.compact_nav = !p.compact_nav);
                }
                for page in [Page::Book, Page::Voices, Page::Training, Page::Models] {
                    self.nav_item(ui, page, compact);
                }
                let bottom = ui.available_height() - 44.0;
                if bottom > 0.0 {
                    ui.add_space(bottom);
                }
                self.nav_item(ui, Page::Settings, compact);
            });
    }

    fn nav_item(&mut self, ui: &mut Ui, page: Page, compact: bool) {
        let selected = self.page == page;
        // The selected item's fill goes under the button, so reserve its slot first.
        let fill_slot = ui.painter().add(egui::Shape::Noop);
        let response = if compact {
            IconButton::new(icon(page.icon()))
                .label(page.label())
                .variant(Variant::GHOST)
                .show(ui)
        } else {
            Button::new(page.label())
                .icon(icon(page.icon()))
                .variant(Variant::GHOST)
                .align(HAlign::Start)
                .sizing(Sizing::FillWidth)
                .show(ui)
        };
        if selected {
            let tokens = Env::of(ui).tokens.tokens().clone();
            let rect = response.rect;
            let fill = craft_ui::style::rgba_color(tokens.color.state.selected);
            let accent = craft_ui::style::rgba_color(tokens.color.accent.solid);
            ui.painter()
                .set(fill_slot, egui::Shape::rect_filled(rect, 4.0, fill));
            // The selection pill on the item's leading edge.
            let pill = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 2.0, rect.center().y),
                egui::vec2(3.0, rect.height() * 0.5),
            );
            ui.painter().rect_filled(pill, 1.5, accent);
        }
        if response.clicked() {
            self.page = page;
        }
    }

    /// The page in the body slot, scrolled, with the result bar on top.
    pub(crate) fn page_body(&mut self, ui: &mut Ui) {
        Stack::new()
            .id_salt(("page", self.page))
            .pad(Pad::Page)
            .gap(Gap::Section)
            .fill()
            .scroll(Scroll::vertical())
            .show(ui, |ui, _| {
                self.drop_hint(ui);
                self.result_notice(ui);
                match self.page {
                    Page::Book => self.book_page(ui),
                    Page::Voices => self.voices_page(ui),
                    Page::Training => self.training_page(ui),
                    Page::Models => self.models_page(ui),
                    Page::Settings => self.settings_page(ui),
                }
            });
    }

    /// The bar a finished render, export or training leaves on its page,
    /// with "Open folder".
    fn result_notice(&mut self, ui: &mut Ui) {
        let Some(bar) = &self.result_bar else {
            return;
        };
        if bar.page != self.page {
            return;
        }
        let path = bar.path.clone();
        let out = Notice::new(Tone::Good, bar.text.clone())
            .title(t("Done"))
            .action(NoticeAction::new(t("Open folder")))
            .layout(NoticeLayout::Bar)
            .dismiss()
            .show(ui);
        if out.action.is_some() {
            self.show_in_folder(ui.ctx(), &path);
        }
        if out.dismissed {
            self.result_bar = None;
        }
    }

    /// Open one of the path dialogs with its defaults filled in.
    pub(crate) fn open_path_dialog(&mut self, kind: PathDialog) {
        let project = self.project_path();
        let export_format = self.export_format.clone();
        let book_title = self.project.as_ref().map(|p| p.title.clone());
        let form = &mut self.path_form;
        *form = Default::default();
        match kind {
            PathDialog::NewProject => {
                form.title = t("New book").to_string();
                form.language = "ru".to_string();
                form.path = vxa_core::paths::projects_root()
                    .join(t("New book"))
                    .to_string_lossy()
                    .into_owned();
            }
            PathDialog::OpenProject => {
                form.path = vxa_core::paths::projects_root()
                    .to_string_lossy()
                    .into_owned();
            }
            PathDialog::Export => {
                let title = book_title
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| "audiobook".to_string());
                form.path = project
                    .join("export")
                    .join(format!("{title}.{export_format}"))
                    .to_string_lossy()
                    .into_owned();
            }
            PathDialog::AddVoice => {
                form.gender = "female".to_string();
                form.language = "ru".to_string();
                form.license = "CC0-1.0".to_string();
            }
            PathDialog::ModelsDir => {
                form.path = vxa_core::paths::models_dir().to_string_lossy().into_owned();
            }
            PathDialog::ProjectsDir => {
                form.path = vxa_core::paths::projects_root()
                    .to_string_lossy()
                    .into_owned();
            }
            PathDialog::ImportText => {}
        }
        self.path_dialog = Some(kind);
    }

    /// The open path dialog, if any: fields, then OK queues its action.
    pub(crate) fn path_dialog_ui(&mut self, ui: &mut Ui) {
        let Some(kind) = self.path_dialog else {
            return;
        };
        let (title, accept, path_label, hint) = match kind {
            PathDialog::NewProject => (
                t("New project"),
                t("Create"),
                t("Project folder"),
                t(
                    "The book gets its own folder: text, chapters, audio and export stay together inside it.",
                ),
            ),
            PathDialog::OpenProject => (
                t("Open project"),
                t("Open"),
                t("Project folder"),
                t("The folder of a book you started before."),
            ),
            PathDialog::ImportText => (
                t("Import text"),
                t("Import"),
                t("Text file"),
                t(
                    "A .txt, .md or .fb2 file. It is copied into the project and split into chapters.",
                ),
            ),
            PathDialog::Export => (
                t("Export audiobook"),
                t("Export"),
                t("Save as"),
                t("The finished chapters joined into one file."),
            ),
            PathDialog::AddVoice => (
                t("Add voice"),
                t("Add"),
                t("Voice package (.zip) or a folder with one"),
                t(
                    "A trained voice package (.zip). The file is moved into your voices folder, not copied. Cloning from a bare recording is not available yet.",
                ),
            ),
            PathDialog::ModelsDir => (
                t("Model store folder"),
                t("Change"),
                t("Folder"),
                t(
                    "All VOXPrint apps share this store. The models you have downloaded move to the new folder with it.",
                ),
            ),
            PathDialog::ProjectsDir => (
                t("Default projects folder"),
                t("Change"),
                t("Folder"),
                t("New projects are created here. Existing projects stay where they are."),
            ),
        };
        let mut open = true;
        let mut browse = false;
        let form = &mut self.path_form;
        let shown = Dialog::new(title)
            .opened(Bind::bound(&mut open))
            .buttons([
                FooterButton::new(accept, DialogRole::Accept),
                FooterButton::new(t("Cancel"), DialogRole::Cancel),
            ])
            .show(ui, |ui, _| {
                Text::new(hint).shade(Shade::Muted).show(ui);
                ui.add_space(6.0);
                if kind == PathDialog::NewProject {
                    Field::new(t("Title"))
                        .layout(FieldLayout::Above)
                        .show(ui, |ui, _| {
                            TextField::new(t("Title"), Bind::bound(&mut form.title))
                                .sizing(Sizing::FillWidth)
                                .show(ui);
                        });
                }
                Field::new(path_label)
                    .layout(FieldLayout::Above)
                    .show(ui, |ui, _| {
                        browse = path_row(ui, path_label, &mut form.path);
                    });
                if kind == PathDialog::AddVoice {
                    Field::new(t("Name"))
                        .layout(FieldLayout::Above)
                        .show(ui, |ui, _| {
                            TextField::new(t("Name"), Bind::bound(&mut form.name))
                                .placeholder(t("From the package"))
                                .sizing(Sizing::FillWidth)
                                .show(ui);
                        });
                    let genders = [
                        Entry::new("female".to_string(), t("Female")),
                        Entry::new("male".to_string(), t("Male")),
                    ];
                    Field::new(t("Gender"))
                        .layout(FieldLayout::Above)
                        .show(ui, |ui, _| {
                            Select::new(t("Gender"), Bind::bound(&mut form.gender), &genders)
                                .show(ui);
                        });
                    Field::new(t("Language"))
                        .layout(FieldLayout::Above)
                        .show(ui, |ui, _| {
                            TextField::new(t("Language"), Bind::bound(&mut form.language))
                                .sizing(Sizing::FillWidth)
                                .show(ui);
                        });
                    Field::new(t("Licence"))
                        .layout(FieldLayout::Above)
                        .show(ui, |ui, _| {
                            TextField::new(t("Licence"), Bind::bound(&mut form.license))
                                .sizing(Sizing::FillWidth)
                                .show(ui);
                        });
                }
                if let Some(error) = &form.error {
                    Text::new(error.clone()).tone(Tone::Bad).show(ui);
                }
            });
        let accepted = shown.output.picked == Some(0);
        if browse {
            self.browse_form(ui.ctx(), kind);
        }
        if accepted {
            self.accept_path_dialog(ui.ctx(), kind);
        } else if shown.output.closed.is_some() || !open {
            self.path_dialog = None;
        }
    }

    fn accept_path_dialog(&mut self, ctx: &egui::Context, kind: PathDialog) {
        let form = &self.path_form;
        let path = std::path::PathBuf::from(form.path.trim());
        if form.path.trim().is_empty() {
            self.path_form.error = Some(t("Enter a path.").to_string());
            return;
        }
        if kind == PathDialog::ModelsDir {
            self.path_dialog = None;
            self.confirm_models_move(ctx, path);
            return;
        }
        let item = match kind {
            PathDialog::NewProject => (
                Action::ProjectCreate {
                    dir: path.clone(),
                    title: non_empty(&form.title),
                    language: non_empty(&form.language),
                },
                Purpose::AfterProjectChange,
            ),
            PathDialog::OpenProject => (
                Action::ProjectOpen { dir: path.clone() },
                Purpose::AfterProjectChange,
            ),
            PathDialog::ImportText => (
                Action::TextImport {
                    dir: self.project_path(),
                    file: path,
                },
                Purpose::AfterProjectChange,
            ),
            PathDialog::Export => (
                Action::Export {
                    dir: self.project_path(),
                    format: self.export_format.clone(),
                    out: path,
                    keep_working: false,
                },
                Purpose::Result,
            ),
            PathDialog::AddVoice => (
                Action::VoiceImport {
                    path,
                    name: non_empty(&form.name),
                    gender: non_empty(&form.gender),
                    language: non_empty(&form.language),
                    license: non_empty(&form.license),
                    keep_source: false,
                },
                Purpose::AfterVoiceChange,
            ),
            PathDialog::ModelsDir => unreachable!("the models folder asks first"),
            PathDialog::ProjectsDir => (
                Action::SettingsSet {
                    key: "projects_dir".to_string(),
                    value: path.to_string_lossy().into_owned(),
                },
                Purpose::AfterStorageChange,
            ),
        };
        if matches!(kind, PathDialog::NewProject | PathDialog::OpenProject) {
            self.project_dir = form.path.trim().to_string();
        }
        self.queue.push_back(item);
        if kind == PathDialog::ImportText {
            self.queue.push_back((
                Action::ChaptersSplit {
                    dir: self.project_path(),
                    mode: self.split_mode.clone(),
                    max_chars: None,
                },
                Purpose::AfterProjectChange,
            ));
        }
        self.path_dialog = None;
    }
}

/// A path field with a Browse button after it. Returns true on the pass
/// Browse was pressed; the caller opens the system picker.
pub(crate) fn path_row(ui: &mut Ui, label: &str, value: &mut String) -> bool {
    craft_ui::patterns::form_dialogs::PathRow::new(label.to_string(), Bind::bound(value))
        .button(t("Browse…"))
        .show(ui)
        .browse
}

/// A raised surface card with the page's regular padding (used by pages that
/// need the card's response for a context menu).
pub(crate) fn card_stack(salt: impl std::hash::Hash + std::fmt::Debug) -> Stack<'static> {
    Stack::new()
        .id_salt(salt)
        .surface(SurfaceKind::Raised)
        .pad(Pad::Roomy)
        .gap(Gap::Item)
        .fill_width()
}

/// The three narration tempo modes, slowest first.
pub(crate) fn tempo_entries() -> Vec<Entry<String>> {
    vxa_core::settings::TEMPO_MODES
        .iter()
        .map(|m| {
            let label = match *m {
                "unhurried" => t("Unhurried"),
                "standard" => t("Standard"),
                _ => t("Thoughtful"),
            };
            Entry::new((*m).to_string(), label)
        })
        .collect()
}

/// What the tempo modes mean.
pub(crate) fn tempo_hint() -> &'static str {
    t(
        "Thoughtful is the calm audiobook reading (default). Unhurried is slower, with longer pauses, for bedtime and meditative texts. Standard is the brisk Audible pace. Voices trained with tempo blocks read each mode in their own slower or faster way; other voices change only the pauses.",
    )
}
