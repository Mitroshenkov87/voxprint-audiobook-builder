//! The Voices page: a grid of voice cards (initials, name, gender and
//! language, reader, licence) with Listen, Use, Show in folder and Delete on
//! every card, the same commands in its "…" menu and its context menu, and
//! "Add voice…" to import a trained voice package.

use craft_theme::TypeRole;
use craft_theme::variant::{Emphasis, Tone};
use craft_ui::buttons::{Button, IconButton};
use craft_ui::contract::Trigger;
use craft_ui::contract::{Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Badge, Divider, Shade, Text};
use craft_ui::menu::{Menu, MenuItem};
use craft_ui::notices::{Notice, NoticeLayout};
use craft_ui::style::Variant;
use egui::Ui;
use vxa_core::actions::Action;

use super::book::gender_label;
use super::card_stack;
use crate::app::{App, VoiceRow, icon};
use crate::dispatch::Purpose;
use crate::i18n::{t, tf};
use crate::kit;

/// What a voice card asked for.
enum VoiceCmd {
    Listen(String),
    Use(String),
    Show(String),
    Delete(String),
    Download(String),
}

const AVATAR_TONES: [Tone; 5] = [Tone::Accent, Tone::Good, Tone::Info, Tone::Warn, Tone::Bad];

impl App {
    pub(crate) fn voices_page(&mut self, ui: &mut Ui) {
        let ready = self
            .voices
            .iter()
            .filter(|v| v.ready && v.installed)
            .count();
        kit::page_header(
            ui,
            t("Voices"),
            &tf(
                "{} voices · {} ready to narrate",
                &[&self.voices.len(), &ready],
            ),
        );
        let mut refresh = false;
        kit::row(ui, |ui| {
            if Button::new(t("Add voice…"))
                .icon(icon("plus"))
                .variant(Variant::PRIMARY)
                .show(ui)
                .clicked()
            {
                self.start_add_voice(ui.ctx());
            }
            refresh = Button::new(t("Refresh"))
                .icon(icon("refresh"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked();
            if Button::new(t("Open voices folder"))
                .icon(icon("folder"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked()
            {
                let dir = vxa_core::paths::user_voices_dir();
                let _ = std::fs::create_dir_all(&dir);
                self.show_in_folder(ui.ctx(), &dir);
            }
        });
        if refresh {
            self.queue.push_back((
                Action::VoiceList {
                    gender: None,
                    ready_only: false,
                },
                Purpose::Refresh,
            ));
        }
        if !self.dismissed.contains("voices-tip") {
            let out = Notice::new(Tone::Info, t("Your own voices come from Training or from a voice package (Add voice…). Built-in voices you delete can be downloaded again on the Downloads page."))
                .layout(NoticeLayout::Bar)
            .dismiss()
                .show(ui);
            if out.dismissed {
                self.dismissed.insert("voices-tip");
            }
        }
        if self.voices.is_empty() {
            kit::hint(ui, t("No voices are listed yet."));
            return;
        }
        let current = self.project.as_ref().and_then(|p| p.voice.clone());
        let mut cmd: Option<VoiceCmd> = None;
        let voices = std::mem::take(&mut self.voices);
        kit::grid(ui, &voices, 250.0, 3, |ui, index, voice| {
            if let Some(c) = voice_card(
                ui,
                index,
                voice,
                current.as_deref() == Some(voice.id.as_str()),
                self.project.is_some(),
            ) {
                cmd = Some(c);
            }
        });
        self.voices = voices;
        match cmd {
            Some(VoiceCmd::Listen(id)) => self.queue_preview(&id),
            Some(VoiceCmd::Use(id)) => {
                self.queue.push_back((
                    Action::VoicePick {
                        dir: self.project_path(),
                        id,
                    },
                    Purpose::AfterVoicePick,
                ));
            }
            Some(VoiceCmd::Show(id)) => {
                if let Ok(voice) = vxa_core::voices::get(&id) {
                    let path = vxa_core::voices::location(&voice);
                    self.show_in_folder(ui.ctx(), &path);
                }
            }
            Some(VoiceCmd::Delete(id)) => self.open_remove_voice_dialog(ui.ctx(), id),
            Some(VoiceCmd::Download(id)) => {
                if let Some(model) = self
                    .voices
                    .iter()
                    .find(|v| v.id == id)
                    .map(|v| v.model_id.clone())
                {
                    self.download_model(&model);
                    self.download_model_base_first();
                }
            }
            None => {}
        }
    }

    /// The narrator base model downloads before a voice that needs it.
    fn download_model_base_first(&mut self) {
        let base = vxa_core::training::DEFAULT_BASE_MODEL;
        if self
            .models
            .iter()
            .any(|m| m.id == base && m.state != "installed")
        {
            let item = self.queue.pop_back();
            self.download_model(base);
            if let Some(item) = item {
                self.queue.push_back(item);
            }
        }
    }
}

fn initials(name: &str) -> String {
    let mut letters: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .collect();
    if letters.is_empty() {
        letters.push('?');
    }
    letters.to_uppercase()
}

/// The voice's natural pace in plain words (measured, not a setting).
pub(crate) fn pace_label(pace: &str) -> Option<&'static str> {
    match pace {
        "calm" => Some(t("calm reading")),
        "medium" => Some(t("medium pace")),
        "brisk" => Some(t("brisk reading")),
        _ => None,
    }
}

fn voice_card(
    ui: &mut Ui,
    index: usize,
    voice: &VoiceRow,
    in_use: bool,
    has_project: bool,
) -> Option<VoiceCmd> {
    let mut cmd = None;
    let usable = voice.ready && voice.installed;
    let shown = card_stack(("voice", &voice.id)).show(ui, |ui, _| {
        kit::row(ui, |ui| {
            Badge::new(initials(&voice.name))
                .variant(Variant::look(
                    Emphasis::Solid,
                    AVATAR_TONES[index % AVATAR_TONES.len()],
                ))
                .show(ui);
            Text::new(voice.name.clone())
                .role(TypeRole::Heading)
                .show(ui);
        });
        let mut line = format!("{} · {}", gender_label(&voice.gender), voice.language);
        if let Some(pace) = pace_label(&voice.pace) {
            line = format!("{line} · {pace}");
        }
        if !voice.reader.is_empty() {
            line = format!("{line} · {}", voice.reader);
        }
        Text::new(line).shade(Shade::Muted).show(ui);
        kit::row(ui, |ui| {
            kit::badge(
                ui,
                voice.licence_tag.as_deref().unwrap_or(&voice.license),
                Tone::Neutral,
            );
            if voice.package.is_some() {
                kit::badge(ui, t("Own voice"), Tone::Accent);
            }
            if in_use {
                kit::badge(ui, t("In this book"), Tone::Good);
            } else if !voice.installed {
                kit::badge(ui, t("Not downloaded"), Tone::Warn);
            } else if !voice.ready {
                kit::badge(ui, t("Not ready"), Tone::Warn);
            }
        });
        kit::row(ui, |ui| {
            if usable {
                if IconButton::new(icon("play"))
                    .label(t("Listen"))
                    .tooltip(t("Listen"))
                    .show(ui)
                    .clicked()
                {
                    cmd = Some(VoiceCmd::Listen(voice.id.clone()));
                }
                if Button::new(t("Use"))
                    .variant(Variant::PRIMARY)
                    .enabled(has_project && !in_use)
                    .tooltip(if has_project {
                        t("Narrate the open book with this voice")
                    } else {
                        t("Open a book first")
                    })
                    .show(ui)
                    .clicked()
                {
                    cmd = Some(VoiceCmd::Use(voice.id.clone()));
                }
            } else if !voice.installed
                && voice.package.is_none()
                && Button::new(t("Download"))
                    .icon(icon("arrow_down"))
                    .show(ui)
                    .clicked()
            {
                cmd = Some(VoiceCmd::Download(voice.id.clone()));
            }
            if IconButton::new(icon("folder"))
                .label(t("Show in folder"))
                .variant(Variant::GHOST)
                .show(ui)
                .clicked()
            {
                cmd = Some(VoiceCmd::Show(voice.id.clone()));
            }
            let deletable = voice.installed || voice.package.is_some();
            if IconButton::new(icon("trash"))
                .label(t("Delete"))
                .variant(Variant::GHOST)
                .enabled(deletable)
                .show(ui)
                .clicked()
            {
                cmd = Some(VoiceCmd::Delete(voice.id.clone()));
            }
            let more = IconButton::new(icon("more"))
                .label(t("More"))
                .variant(Variant::GHOST)
                .show(ui);
            Menu::new(t("Voice"))
                .opened_by(&more, Trigger::Click)
                .show(ui, |ui, _| {
                    if let Some(c) =
                        voice_menu(ui, voice, usable, has_project && !in_use, deletable)
                    {
                        cmd = Some(c);
                    }
                });
        });
    });
    let response = shown.output;
    Menu::context(t("Voice"), &response).show(ui, |ui, _| {
        let deletable = voice.installed || voice.package.is_some();
        if let Some(c) = voice_menu(ui, voice, usable, has_project && !in_use, deletable) {
            cmd = Some(c);
        }
    });
    cmd
}

fn voice_menu(
    ui: &mut Ui,
    voice: &VoiceRow,
    usable: bool,
    can_use: bool,
    deletable: bool,
) -> Option<VoiceCmd> {
    let mut cmd = None;
    if MenuItem::new(t("Listen"))
        .icon(icon("play"))
        .enabled(usable)
        .show(ui)
        .ran
    {
        cmd = Some(VoiceCmd::Listen(voice.id.clone()));
    }
    if MenuItem::new(t("Use in this book"))
        .enabled(usable && can_use)
        .show(ui)
        .ran
    {
        cmd = Some(VoiceCmd::Use(voice.id.clone()));
    }
    if MenuItem::new(t("Show in folder"))
        .icon(icon("folder"))
        .show(ui)
        .ran
    {
        cmd = Some(VoiceCmd::Show(voice.id.clone()));
    }
    Divider::horizontal().show(ui);
    if MenuItem::new(t("Delete…"))
        .icon(icon("trash"))
        .enabled(deletable)
        .show(ui)
        .ran
    {
        cmd = Some(VoiceCmd::Delete(voice.id.clone()));
    }
    cmd
}
