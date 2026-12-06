//! The Book page: the open project with its chapters on the left, the
//! narrator voice, narration and export cards on the right. With no project
//! open it shows how to start one.

use craft_theme::variant::Tone;
use craft_ui::buttons::{Button, IconButton};
use craft_ui::choice::Segmented;
use craft_ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::Progress;
use craft_ui::display::{Divider, Shade, Text};
use craft_ui::layout_components::Row;
use craft_ui::menu::{Menu, MenuItem};
use craft_ui::pickers::Select;
use craft_ui::style::Variant;
use craft_ui::text::TextField;
use egui::Ui;
use vxa_core::actions::Action;

use super::card_stack;
use crate::app::{App, PathDialog, icon};
use crate::dispatch::Purpose;
use crate::i18n::{self, t, tf};
use crate::kit;

/// The button of the next-step card.
#[derive(Clone, Copy)]
enum NextCmd {
    Import,
    Models,
    Narrate,
    Export,
}

/// `<root>/<name>`, or `<name> (2)`, `(3)`... when taken; the name cleaned for a folder.
fn unique_dir(root: &std::path::Path, name: &str) -> std::path::PathBuf {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean = clean.trim().trim_matches('.').to_string();
    let base = if clean.is_empty() {
        "book".to_string()
    } else {
        clean
    };
    let mut dir = root.join(&base);
    let mut n = 2;
    while dir.exists() {
        dir = root.join(format!("{base} ({n})"));
        n += 1;
    }
    dir
}

/// What a chapter row asked for.
enum ChapterCmd {
    Select(u32),
    Narrate(u32),
    Play(String),
    Show(String),
}

impl App {
    pub(crate) fn book_page(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            self.book_empty(ui);
            return;
        };
        let done = self
            .chapters
            .iter()
            .filter(|c| c.audio.is_some() || c.exported)
            .count();
        let subtitle = tf("{} chapters · {} narrated", &[&self.chapters.len(), &done]);
        let title = if project.title.is_empty() {
            t("Book").to_string()
        } else {
            project.title.clone()
        };
        let dir = project.dir.clone();
        kit::page_header(ui, &title, &subtitle);
        kit::row(ui, |ui| {
            if Button::new(t("Open another book…"))
                .icon(icon("folder_open"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked()
            {
                self.open_path_dialog(PathDialog::OpenProject);
            }
            if Button::new(t("New audiobook…"))
                .icon(icon("plus"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked()
            {
                self.ask_quick_book(ui.ctx());
            }
            if Button::new(t("Show in folder"))
                .icon(icon("folder"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked()
            {
                self.show_in_folder(ui.ctx(), std::path::Path::new(&dir));
            }
        });
        self.next_step_card(ui);

        let wide = ui.available_width() > 860.0;
        if wide {
            ui.columns(2, |cols| {
                let (left, right) = cols.split_at_mut(1);
                self.chapters_card(&mut left[0]);
                self.side_cards(&mut right[0]);
            });
        } else {
            self.chapters_card(ui);
            self.side_cards(ui);
        }
    }

    /// First start (or no book open): a welcome with the three steps and one button.
    fn book_empty(&mut self, ui: &mut Ui) {
        kit::page_header(
            ui,
            t("Welcome"),
            t(
                "Turn a book into an audiobook read by a natural voice. Everything runs on this computer.",
            ),
        );
        let mut start = false;
        let mut open = false;
        let mut train = false;
        card_stack("book-empty").show(ui, |ui, _| {
            kit::card_title(ui, t("An audiobook in three steps"));
            for line in [
                t("1. Choose the book: a text file (TXT, FB2, EPUB or Markdown)."),
                t("2. Choose who reads it and press Narrate."),
                t("3. Save the audiobook as MP3 or M4B and listen anywhere."),
            ] {
                Text::new(line.to_string()).show(ui);
            }
            kit::row(ui, |ui| {
                start = Button::new(t("Choose the book…"))
                    .icon(icon("file"))
                    .variant(Variant::PRIMARY)
                    .show(ui)
                    .clicked();
                open = Button::new(t("Continue a book I started…"))
                    .icon(icon("folder_open"))
                    .variant(Variant::GHOST)
                    .show(ui)
                    .clicked();
            });
        });
        card_stack("book-empty-voice").show(ui, |ui, _| {
            kit::card_title(ui, t("Your own voice"));
            kit::hint(ui, t("The app can learn your voice (or a relative's) from half an hour of reading aloud, and read books with it."));
            train = Button::new(t("Train my own voice"))
                .icon(icon("sparkles"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked();
        });
        if start {
            self.ask_quick_book(ui.ctx());
        }
        if open {
            self.open_path_dialog(PathDialog::OpenProject);
        }
        if train {
            self.page = super::Page::Training;
        }
    }

    /// Ask for a book text; the answer creates the book folder and imports the text in one go.
    pub(crate) fn ask_quick_book(&mut self, ctx: &egui::Context) {
        let dialog = craft_dialogs::FileDialog::open()
            .title(t("Choose the book"))
            .filter(t("Text files"), &["txt", "md", "fb2", "epub"]);
        self.ask_pick(ctx, dialog, crate::picker::PickFor::QuickBook);
    }

    /// A new book from a text file: a folder in the books folder named after the file, the text imported.
    pub(crate) fn quick_book(&mut self, file: &std::path::Path) {
        let title = file.file_stem().map_or_else(
            || t("Book").to_string(),
            |s| s.to_string_lossy().into_owned(),
        );
        let dir = unique_dir(&vxa_core::paths::projects_root(), &title);
        self.queue.push_back((
            Action::ProjectCreate {
                dir: dir.clone(),
                title: Some(title),
                language: None,
            },
            Purpose::AfterProjectChange,
        ));
        self.queue.push_back((
            Action::TextImport {
                dir: dir.clone(),
                file: file.to_path_buf(),
            },
            Purpose::AfterProjectChange,
        ));
        // Split right away, so the new book opens with its chapters listed.
        self.queue.push_back((
            Action::ChaptersSplit {
                dir,
                mode: self.split_mode.clone(),
                max_chars: None,
            },
            Purpose::AfterProjectChange,
        ));
    }

    /// Import a text into the open book and split it into chapters.
    pub(crate) fn import_book_text(&mut self, file: &std::path::Path) {
        let dir = self.project_path();
        self.queue.push_back((
            Action::TextImport {
                dir: dir.clone(),
                file: file.to_path_buf(),
            },
            Purpose::AfterProjectChange,
        ));
        self.queue.push_back((
            Action::ChaptersSplit {
                dir,
                mode: self.split_mode.clone(),
                max_chars: None,
            },
            Purpose::AfterProjectChange,
        ));
    }

    /// The one next thing to do with this book, with its button.
    fn next_step_card(&mut self, ui: &mut Ui) {
        let narrating = self
            .dispatcher
            .running()
            .is_some_and(|(cli, _)| cli.starts_with("narrate"));
        let has_voice = self.project.as_ref().is_some_and(|p| p.voice.is_some());
        let any_ready_voice = self.voices.iter().any(|v| v.ready);
        let total = self.chapters.len();
        let done = self
            .chapters
            .iter()
            .filter(|c| c.audio.is_some() || c.exported)
            .count();
        let (text, button): (&str, Option<(&str, NextCmd)>) = if total == 0 {
            (
                t("Next: add the book's text."),
                Some((t("Choose the book's text…"), NextCmd::Import)),
            )
        } else if !any_ready_voice {
            (
                t("Next: download a voice to read the book."),
                Some((t("Get voices"), NextCmd::Models)),
            )
        } else if !has_voice {
            (
                t(
                    "Next: choose who reads the book in «Narrator voice» below. Press Listen to hear a voice.",
                ),
                None,
            )
        } else if narrating {
            (
                t("Narrating. You can use the computer meanwhile; leave the app open."),
                None,
            )
        } else if done < total {
            (
                t("Next: narrate the book. It takes a while; you can stop and continue later."),
                Some((t("Narrate the book"), NextCmd::Narrate)),
            )
        } else if !self.chapters.iter().any(|c| c.audio.is_some()) {
            (
                t(
                    "The audiobook is saved. The working chapter files were deleted to free disk space; to save it again, narrate the book again.",
                ),
                Some((t("Narrate the book again"), NextCmd::Narrate)),
            )
        } else {
            (
                t("The book is narrated. Save it as an audiobook file."),
                Some((t("Save the audiobook…"), NextCmd::Export)),
            )
        };
        let mut cmd = None;
        card_stack("next-step").show(ui, |ui, _| {
            kit::section(ui, text);
            if let Some((label, next)) = button.as_ref().map(|(l, n)| (*l, *n))
                && Button::new(label.to_string())
                    .variant(Variant::PRIMARY)
                    .show(ui)
                    .clicked()
            {
                cmd = Some(next);
            }
        });
        match cmd {
            Some(NextCmd::Import) => {
                let dialog = craft_dialogs::FileDialog::open()
                    .title(t("Choose the book's text"))
                    .filter(t("Text files"), &["txt", "md", "fb2", "epub"]);
                self.ask_pick(ui.ctx(), dialog, crate::picker::PickFor::BookText);
            }
            Some(NextCmd::Models) => self.page = super::Page::Models,
            Some(NextCmd::Narrate) => self.queue.push_back((
                Action::NarrateBook {
                    dir: self.project_path(),
                },
                Purpose::Result,
            )),
            Some(NextCmd::Export) => self.open_path_dialog(PathDialog::Export),
            None => {}
        }
    }

    fn chapters_card(&mut self, ui: &mut Ui) {
        let mut cmd: Option<ChapterCmd> = None;
        card_stack("chapters").show(ui, |ui, _| {
            kit::card_title(ui, t("Chapters"));
            if self.chapters.is_empty() {
                kit::hint(
                    ui,
                    t("No chapters yet. Import a text: it is split into chapters on its own."),
                );
                return;
            }
            for chapter in &self.chapters {
                let selected = self.chapter_n == Some(chapter.index);
                let row = Row::new()
                    .id_salt(("chapter", chapter.index))
                    .show(ui, |ui, _| {
                        let label = format!("{:>2}. {}", chapter.index, chapter.title);
                        if Button::new(label)
                            .variant(if selected {
                                Variant::look(craft_theme::variant::Emphasis::Soft, Tone::Accent)
                            } else {
                                Variant::GHOST
                            })
                            .selected(selected)
                            .show(ui)
                            .clicked()
                        {
                            cmd = Some(ChapterCmd::Select(chapter.index));
                        }
                        match &chapter.audio {
                            Some(audio) => {
                                kit::badge(ui, t("Done"), Tone::Good);
                                if IconButton::new(icon("play"))
                                    .label(t("Play"))
                                    .variant(Variant::GHOST)
                                    .show(ui)
                                    .clicked()
                                {
                                    cmd = Some(ChapterCmd::Play(audio.clone()));
                                }
                            }
                            None if chapter.exported => kit::badge(ui, t("Saved"), Tone::Good),
                            None => kit::badge(ui, t("Waiting"), Tone::Neutral),
                        }
                    });
                let response = row.output;
                Menu::context(t("Chapter"), &response).show(ui, |ui, _| {
                    if MenuItem::new(t("Narrate this chapter"))
                        .icon(icon("mic"))
                        .show(ui)
                        .ran
                    {
                        cmd = Some(ChapterCmd::Narrate(chapter.index));
                    }
                    if let Some(audio) = &chapter.audio {
                        if MenuItem::new(t("Play")).icon(icon("play")).show(ui).ran {
                            cmd = Some(ChapterCmd::Play(audio.clone()));
                        }
                        Divider::horizontal().show(ui);
                        if MenuItem::new(t("Show in folder"))
                            .icon(icon("folder"))
                            .show(ui)
                            .ran
                        {
                            cmd = Some(ChapterCmd::Show(audio.clone()));
                        }
                    }
                });
            }
        });
        match cmd {
            Some(ChapterCmd::Select(n)) => self.chapter_n = Some(n),
            Some(ChapterCmd::Narrate(n)) => {
                self.chapter_n = Some(n);
                self.queue.push_back((
                    Action::NarrateChapter {
                        dir: self.project_path(),
                        n,
                    },
                    Purpose::Result,
                ));
            }
            Some(ChapterCmd::Play(path)) => {
                let full = crate::reveal::in_project(&self.project_path(), &path);
                self.open_file(ui.ctx(), &full);
            }
            Some(ChapterCmd::Show(path)) => {
                let full = crate::reveal::in_project(&self.project_path(), &path);
                self.show_in_folder(ui.ctx(), &full);
            }
            None => {}
        }
    }

    fn side_cards(&mut self, ui: &mut Ui) {
        self.voice_card(ui);
        ui.add_space(12.0);
        self.narrate_card(ui);
        ui.add_space(12.0);
        self.export_card(ui);
        ui.add_space(12.0);
        craft_ui::sections::Section::new(t("For experienced users"))
            .initially_open(false)
            .show(ui, |ui, _| {
                if let Some(project) = &self.project {
                    kit::hint(
                        ui,
                        &tf(
                            "Text language: {} · quality: {}",
                            &[&project.language, &preset_label(&project.preset)],
                        ),
                    );
                }
                self.model_card(ui);
                ui.add_space(12.0);
                self.stress_card(ui);
            });
    }

    fn voice_card(&mut self, ui: &mut Ui) {
        let current = self
            .project
            .as_ref()
            .and_then(|p| p.voice.clone())
            .unwrap_or_default();
        let mut pick = current.clone();
        let entries: Vec<Entry<String>> = self
            .voices
            .iter()
            .filter(|voice| voice.ready)
            .map(|voice| {
                let mut label = format!(
                    "{} · {} · {}",
                    voice.name,
                    gender_label(&voice.gender),
                    voice.language
                );
                if let Some(pace) = super::voices::pace_label(&voice.pace) {
                    label = format!("{label} · {pace}");
                }
                Entry::new(voice.id.clone(), label)
            })
            .collect();
        let mut listen = false;
        card_stack("voice-card").show(ui, |ui, _| {
            kit::card_title(ui, t("Narrator voice"));
            if entries.is_empty() {
                kit::hint(
                    ui,
                    t("No voice is ready yet. Download the voices on the Downloads page."),
                );
                return;
            }
            Select::new(t("Narrator voice"), Bind::bound(&mut pick), &entries).show(ui);
            if let Some(voice) = self.voices.iter().find(|v| v.id == pick) {
                let mut line = format!("{} · {}", voice.language, voice.license);
                if !voice.reader.is_empty() {
                    line = format!("{} · {}", voice.reader, line);
                }
                kit::hint(ui, &line);
            }
            kit::row(ui, |ui| {
                listen = Button::new(t("Listen"))
                    .icon(icon("play"))
                    .enabled(!pick.is_empty())
                    .show(ui)
                    .clicked();
            });
        });
        if pick != current && !pick.is_empty() {
            self.queue.push_back((
                Action::VoicePick {
                    dir: self.project_path(),
                    id: pick.clone(),
                },
                Purpose::AfterVoicePick,
            ));
        }
        if listen {
            self.queue_preview(&pick);
        }
    }

    /// Which model reads this book: the Settings default, Automatic, Base or Russian.
    fn model_card(&mut self, ui: &mut Ui) {
        let current = self
            .project
            .as_ref()
            .and_then(|p| p.tts_model.clone())
            .unwrap_or_else(|| "inherit".to_string());
        let mut pick = current.clone();
        let entries = [
            Entry::new("inherit".to_string(), t("Settings default")),
            Entry::new("auto".to_string(), t("Automatic")),
            Entry::new("base".to_string(), t("Base model")),
            Entry::new("ru".to_string(), t("Russian model")),
        ];
        let note = self.model_note.clone();
        card_stack("model-card").show(ui, |ui, _| {
            kit::card_title(ui, t("Narration model"));
            Select::new(t("Narration model"), Bind::bound(&mut pick), &entries).show(ui);
            if let Some(note) = &note {
                kit::hint(ui, note);
            }
        });
        if pick != current {
            self.queue.push_back((
                Action::ProjectModel {
                    dir: self.project_path(),
                    choice: Some(pick),
                    declined: None,
                },
                Purpose::AfterVoicePick,
            ));
        }
    }

    /// The book's own stress marks: they win over the automatic ones.
    fn stress_card(&mut self, ui: &mut Ui) {
        let mut remove: Option<String> = None;
        let mut add = false;
        let mut check = false;
        let words: Vec<(String, String)> = self
            .stress_words
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        card_stack("stress-card").show(ui, |ui, _| {
            kit::card_title(ui, t("Stress dictionary"));
            kit::hint(
                ui,
                t("Words you fix here are read with your stress; the automatic marks only fill in the rest. Type the word and its stressed form: замОк, зам+ок or with a mark after the vowel."),
            );
            for (word, marked) in &words {
                kit::row(ui, |ui| {
                    Text::new(format!("{word} → {marked}")).show(ui);
                    if IconButton::new(icon("trash"))
                        .label(t("Remove"))
                        .variant(Variant::GHOST)
                        .show(ui)
                        .clicked()
                    {
                        remove = Some(word.clone());
                    }
                });
            }
            kit::row(ui, |ui| {
                TextField::new(t("Word"), Bind::bound(&mut self.stress_word)).show(ui);
                TextField::new(t("Stressed form"), Bind::bound(&mut self.stress_form)).show(ui);
            });
            kit::row(ui, |ui| {
                add = Button::new(t("Add"))
                    .icon(icon("plus"))
                    .enabled(
                        !self.stress_word.trim().is_empty() && !self.stress_form.trim().is_empty(),
                    )
                    .show(ui)
                    .clicked();
                check = Button::new(t("Show marks"))
                    .enabled(!self.stress_word.trim().is_empty() || !self.chapters.is_empty())
                    .tooltip(t("Show the typed word, or the start of the chapter, with the stress marks the Russian model will get"))
                    .show(ui)
                    .clicked();
            });
            if let Some(error) = &self.stress_error {
                Text::new(error.clone()).shade(Shade::Muted).show(ui);
            }
            if let Some(marked) = &self.stress_preview {
                kit::hint(ui, marked);
            }
        });
        if let Some(word) = remove {
            self.queue.push_back((
                Action::StressRemove {
                    dir: self.project_path(),
                    word,
                },
                Purpose::AfterStress,
            ));
        }
        if add {
            self.queue.push_back((
                Action::StressSet {
                    dir: self.project_path(),
                    word: self.stress_word.trim().to_string(),
                    stressed: self.stress_form.trim().to_string(),
                },
                Purpose::AfterStress,
            ));
        }
        if check {
            let text = if self.stress_word.trim().is_empty() {
                self.chapter_sample()
            } else {
                self.stress_word.trim().to_string()
            };
            if !text.is_empty() {
                self.queue.push_back((
                    Action::StressPreview {
                        dir: self.project_path(),
                        text,
                    },
                    Purpose::Result,
                ));
            }
        }
    }

    fn narrate_card(&mut self, ui: &mut Ui) {
        let running = self
            .dispatcher
            .running()
            .map(|(cli, since)| (cli, since.elapsed().as_secs_f64()));
        let narrating = running.filter(|(cli, _)| cli.starts_with("narrate"));
        let n = self.chapter_n;
        let mut actions: Vec<(Action, Purpose)> = Vec::new();
        let mut cancel = false;
        card_stack("narrate-card").show(ui, |ui, _| {
            kit::card_title(ui, t("Narration"));
            if let Some((_, elapsed)) = narrating {
                let (stage, fraction, message) = self.progress.clone().unwrap_or_default();
                match fraction {
                    Some(f) => Progress::new(f as f32).show(ui),
                    None => Progress::indeterminate().show(ui),
                };
                let mut line = if stage.is_empty() {
                    message
                } else {
                    format!("{stage} · {message}")
                };
                if let Some(f) = fraction.filter(|f| *f > 0.02) {
                    let left = elapsed * (1.0 - f) / f;
                    line = format!("{line} · {}", tf("about {} left", &[&i18n::duration(left)]));
                }
                kit::hint(ui, &line);
                cancel = Button::new(t("Stop"))
                    .icon(icon("x_circle"))
                    .show(ui)
                    .clicked();
            } else {
                let done = self
                    .chapters
                    .iter()
                    .filter(|c| c.audio.is_some() || c.exported)
                    .count();
                if self.chapters.is_empty() {
                    kit::hint(ui, t("Import a text first."));
                } else {
                    Progress::new(done as f32 / self.chapters.len() as f32).show(ui);
                    kit::hint(
                        ui,
                        &tf(
                            "{} of {} chapters narrated. A stopped run continues where it stopped.",
                            &[&done, &self.chapters.len()],
                        ),
                    );
                }
            }
            // Tempo modes are experimental (VXA_TEMPO_MODES=1): voices read at
            // their natural pace until the base model has rate control.
            if vxa_core::settings::tempo_modes_enabled() {
                let before = self.set_tempo.clone();
                Segmented::new(
                    t("Tempo"),
                    Bind::bound(&mut self.set_tempo),
                    &super::tempo_entries(),
                )
                .show(ui);
                if self.set_tempo != before {
                    actions.push((
                        Action::SettingsSet {
                            key: "tempo".to_string(),
                            value: self.set_tempo.clone(),
                        },
                        Purpose::AfterSettingsChange,
                    ));
                }
                kit::hint(ui, super::tempo_hint());
            }
            kit::row(ui, |ui| {
                let idle = narrating.is_none() && !self.chapters.is_empty();
                let label = match n {
                    Some(n) => tf("Narrate chapter {}", &[&n]),
                    None => t("Narrate chapter").to_string(),
                };
                if Button::new(label)
                    .enabled(idle && n.is_some())
                    .show(ui)
                    .clicked()
                    && let Some(n) = n
                {
                    actions.push((
                        Action::NarrateChapter {
                            dir: self.project_path(),
                            n,
                        },
                        Purpose::Result,
                    ));
                }
                if Button::new(t("Narrate the whole book"))
                    .icon(icon("mic"))
                    .variant(Variant::PRIMARY)
                    .enabled(idle)
                    .show(ui)
                    .clicked()
                {
                    actions.push((
                        Action::NarrateBook {
                            dir: self.project_path(),
                        },
                        Purpose::Result,
                    ));
                }
            });
        });
        if cancel {
            self.dispatcher.cancel();
        }
        self.queue.extend(actions);
    }

    fn export_card(&mut self, ui: &mut Ui) {
        let ready = self.chapters.iter().any(|c| c.audio.is_some());
        let mut export = false;
        card_stack("export-card").show(ui, |ui, _| {
            kit::card_title(ui, t("Export"));
            let formats = [
                Entry::new("mp3".to_string(), "MP3"),
                Entry::new("m4b".to_string(), "M4B"),
                Entry::new("flac".to_string(), "FLAC"),
                Entry::new("wav".to_string(), "WAV"),
            ];
            Segmented::new(t("Format"), Bind::bound(&mut self.export_format), &formats).show(ui);
            kit::hint(
                ui,
                t("Chapters are joined in order; M4B keeps chapter marks."),
            );
            kit::hint(
                ui,
                t("After saving, the working chapter files are deleted to free disk space. To save the book again (for example in another format), narrate it again."),
            );
            export = Button::new(t("Export…"))
                .icon(icon("arrow_down"))
                .enabled(ready)
                .show(ui)
                .clicked();
        });
        if export {
            self.open_path_dialog(PathDialog::Export);
        }
    }

    /// Narrate a voice's preview into the cache and play it when done.
    pub(crate) fn queue_preview(&mut self, id: &str) {
        let out = vxa_core::paths::cache_dir()
            .join("previews")
            .join(format!("{id}.wav"));
        let _ = std::fs::create_dir_all(out.parent().unwrap_or(&out));
        self.queue.push_back((
            Action::VoicePreview {
                id: id.to_string(),
                text: None,
                out: Some(out),
                language: None,
            },
            Purpose::Result,
        ));
    }
}

/// The quality preset's name in the interface language.
pub(crate) fn preset_label(preset: &str) -> String {
    match preset {
        "fast" => t("Fast").to_string(),
        "balanced" => t("Balanced").to_string(),
        "best" => t("Best").to_string(),
        other => other.to_string(),
    }
}

/// "male"/"female" in the interface language.
pub(crate) fn gender_label(gender: &str) -> &'static str {
    match gender {
        "male" => t("male"),
        "female" => t("female"),
        _ => t("voice"),
    }
}
