//! The Models page: what narration still needs (with one Download button),
//! the free space on the model store's disk, and a card per model with its
//! size and licence and its state: ready, not on disk, downloading (bar,
//! bytes, speed, time left, Cancel) or interrupted (Continue picks up the
//! kept part files).

use craft_theme::TypeRole;
use craft_theme::variant::Tone;
use craft_ui::buttons::Button;
use craft_ui::choice::Checkbox;
use craft_ui::contract::Bind;
use craft_ui::contract::{Props as _, Show as _, ShowContainer as _};
use craft_ui::display::Progress;
use craft_ui::display::{Divider, Shade, Text};
use craft_ui::menu::{Menu, MenuItem};
use craft_ui::notices::{Notice, NoticeAction, NoticeLayout};
use craft_ui::style::Variant;
use egui::Ui;
use vxa_core::actions::Action;

use super::card_stack;
use crate::app::{App, DownloadTrack, ModelRow, fmt_bytes, icon};
use crate::dispatch::Purpose;
use crate::i18n::{self, t, tf};
use crate::kit;

/// Room to keep free beyond the downloads themselves.
const DISK_MARGIN: u64 = 2_000_000_000;

/// What a model card asked for.
enum ModelCmd {
    Download(String),
    /// The optional Russian narration (model + stress data), both parts at once.
    DownloadRussian,
    Cancel,
    Delete(String, String),
    Show(String),
}

/// A model narration needs: the narrator and the ready voices (what the
/// "all-ready-voices" download plan lists).
fn needed(row: &ModelRow, ready_voice_models: &[&str]) -> bool {
    row.id == vxa_core::training::DEFAULT_BASE_MODEL
        || ready_voice_models.contains(&row.id.as_str())
}

/// The two parts of the optional Russian narration.
fn is_russian_part(id: &str) -> bool {
    id == vxa_core::tts_model::RU_MODEL || id == vxa_core::tts_model::STRESS_DATA
}

impl App {
    pub(crate) fn models_page(&mut self, ui: &mut Ui) {
        let installed = self
            .models
            .iter()
            .filter(|m| m.state == "installed")
            .count();
        kit::page_header(
            ui,
            t("Downloads"),
            &tf(
                "{} of {} installed · shared by all VOXPrint apps",
                &[&installed, &self.models.len()],
            ),
        );
        let ready_models: Vec<String> = self
            .voices
            .iter()
            .filter(|v| v.ready && v.package.is_none())
            .map(|v| v.model_id.clone())
            .collect();
        let ready_models: Vec<&str> = ready_models.iter().map(String::as_str).collect();
        let missing: u64 = self
            .models
            .iter()
            .filter(|m| needed(m, &ready_models) && m.state != "installed")
            .map(|m| m.size.saturating_sub(m.partial))
            .sum();
        let store = vxa_core::paths::models_dir();
        let free = vxa_core::paths::free_space(&store);
        let room = free.is_none_or(|free| free >= missing + DISK_MARGIN);
        let queued = self
            .queue
            .iter()
            .any(|(a, _)| matches!(a, Action::ModelDownload { .. }))
            || self.download.is_some();

        if missing > 0 {
            let out = Notice::new(
                if room { Tone::Warn } else { Tone::Bad },
                if room {
                    tf("Narration needs the narrator and the voices: {} to download. Nothing narrates until then.", &[&fmt_bytes(missing)])
                } else {
                    tf("There is not enough room: the downloads need {} plus some spare room. Free up space or choose another model folder in Settings › Storage.", &[&fmt_bytes(missing)])
                },
            )
            .title(t("Models are needed"))
            .layout(NoticeLayout::Bar)
            .action(NoticeAction::new(t("Download needed")))
            .show(ui);
            if out.action.is_some() && room && !queued {
                self.queue.push_back((
                    Action::ModelNeeds {
                        feature: "all-ready-voices".to_string(),
                    },
                    Purpose::ConfirmNeeds {
                        feature: "all-ready-voices".to_string(),
                    },
                ));
            }
        }

        self.download_list_card(ui, missing, queued);

        let mut show_store = false;
        card_stack("disk").show(ui, |ui, _| {
            kit::row(ui, |ui| {
                Text::new(t("Download folder"))
                    .role(TypeRole::Heading)
                    .show(ui);
                if let Some(free) = free {
                    kit::badge(
                        ui,
                        &tf("{} free", &[&fmt_bytes(free)]),
                        if room { Tone::Good } else { Tone::Bad },
                    );
                }
            });
            Text::new(store.display().to_string())
                .shade(Shade::Muted)
                .show(ui);
            if let Some(free) = free {
                let need = missing + DISK_MARGIN;
                Progress::new((need as f64 / free.max(1) as f64).min(1.0) as f32).show(ui);
                kit::hint(
                    ui,
                    &tf(
                        "Still to download: {} · needs {} with spare room",
                        &[&fmt_bytes(missing), &fmt_bytes(need)],
                    ),
                );
            }
            kit::row(ui, |ui| {
                show_store = Button::new(t("Show in folder"))
                    .icon(icon("folder"))
                    .show(ui)
                    .clicked();
            });
        });
        if show_store {
            let _ = std::fs::create_dir_all(&store);
            self.show_in_folder(ui.ctx(), &store);
        }

        let mut cmd = None;
        let models = std::mem::take(&mut self.models);
        // What needs a click comes first: interrupted, then missing, then ready.
        let mut ordered: Vec<&ModelRow> = models.iter().collect();
        ordered.sort_by_key(|m| match (m.state == "installed", m.partial > 0) {
            (false, true) => 0,
            (false, false) => 1,
            (true, _) => 2,
        });
        let (need, optional): (Vec<&ModelRow>, Vec<&ModelRow>) =
            ordered.into_iter().partition(|m| needed(m, &ready_models));
        for (title, rows) in [(t("Needed for narration"), need), (t("Optional"), optional)] {
            if rows.is_empty() {
                continue;
            }
            kit::section(ui, title);
            kit::grid(ui, &rows, 340.0, 2, |ui, _, row| {
                let optional = !needed(row, &ready_models);
                if let Some(c) = model_card(ui, row, self.download.as_ref(), room, optional) {
                    cmd = Some(c);
                }
            });
        }
        self.models = models;
        match cmd {
            Some(ModelCmd::Download(id)) => self.download_model(&id),
            Some(ModelCmd::DownloadRussian) => {
                self.queue_needs_dialog(vxa_core::tts_model::RU_FEATURE);
            }
            Some(ModelCmd::Cancel) => self.dispatcher.cancel(),
            Some(ModelCmd::Delete(id, label)) => self.open_remove_dialog(ui.ctx(), id, label),
            Some(ModelCmd::Show(id)) => {
                let dir = vxa_core::models::catalog()
                    .ok()
                    .and_then(|c| c.into_iter().find(|m| m.id == id))
                    .and_then(|m| {
                        m.files
                            .first()
                            .map(|f| vxa_core::paths::blobs_dir().join(&f.sha256))
                    })
                    .unwrap_or_else(vxa_core::paths::blobs_dir);
                self.show_in_folder(ui.ctx(), &dir);
            }
            None => {}
        }
    }
}

fn model_card(
    ui: &mut Ui,
    row: &ModelRow,
    download: Option<&DownloadTrack>,
    room: bool,
    optional: bool,
) -> Option<ModelCmd> {
    let download_cmd = |id: &str| {
        if is_russian_part(id) {
            ModelCmd::DownloadRussian
        } else {
            ModelCmd::Download(id.to_string())
        }
    };
    let mut cmd = None;
    let installed = row.state == "installed";
    let active = download.filter(|d| d.id == row.id);
    let shown = card_stack(("model", &row.id)).show(ui, |ui, _| {
        Text::new(row.label.clone())
            .role(TypeRole::Heading)
            .show(ui);
        Text::new(crate::i18n::dynamic(&row.purpose))
            .shade(Shade::Muted)
            .show(ui);
        kit::row(ui, |ui| {
            if optional {
                kit::badge(ui, t("Optional"), Tone::Accent);
            }
            kit::badge(
                ui,
                &fmt_bytes(if row.missing > 0 {
                    row.missing
                } else {
                    row.size
                }),
                Tone::Neutral,
            );
            kit::badge(
                ui,
                row.licence_tag.as_deref().unwrap_or(&row.license),
                Tone::Neutral,
            );
            if installed {
                kit::badge(ui, t("Ready"), Tone::Good);
            } else if active.is_some() {
                kit::badge(ui, t("Downloading"), Tone::Accent);
            } else if row.partial > 0 {
                kit::badge(ui, t("Interrupted"), Tone::Warn);
            } else {
                kit::badge(ui, t("Not on disk"), Tone::Neutral);
            }
        });
        if let Some(track) = active {
            let fraction = if track.size > 0 {
                track.bytes as f64 / track.size as f64
            } else {
                0.0
            };
            Progress::new(fraction as f32).show(ui);
            let mut line = tf(
                "Downloading {} of {} ({} %)",
                &[
                    &fmt_bytes(track.bytes),
                    &fmt_bytes(track.size),
                    &((fraction * 100.0).round() as u32),
                ],
            );
            if track.speed > 0.0 {
                let left = (track.size.saturating_sub(track.bytes)) as f64 / track.speed;
                line = format!(
                    "{line} · {}/{} · {}",
                    fmt_bytes(track.speed as u64),
                    t("s"),
                    tf("{} left", &[&i18n::duration(left)])
                );
            }
            Text::new(line).shade(Shade::Muted).show(ui);
            kit::row(ui, |ui| {
                if Button::new(t("Cancel")).show(ui).clicked() {
                    cmd = Some(ModelCmd::Cancel);
                }
            });
        } else if installed {
            kit::row(ui, |ui| {
                if Button::new(t("Show in folder"))
                    .icon(icon("folder"))
                    .show(ui)
                    .clicked()
                {
                    cmd = Some(ModelCmd::Show(row.id.clone()));
                }
                if Button::new(t("Delete"))
                    .icon(icon("trash"))
                    .variant(Variant::GHOST)
                    .show(ui)
                    .clicked()
                {
                    cmd = Some(ModelCmd::Delete(row.id.clone(), row.label.clone()));
                }
            });
        } else if row.partial > 0 {
            Progress::new((row.partial as f64 / row.size.max(1) as f64) as f32).show(ui);
            Text::new(tf(
                "Stopped at {} of {}. Continue picks up where it stopped.",
                &[&fmt_bytes(row.partial), &fmt_bytes(row.size)],
            ))
            .shade(Shade::Muted)
            .show(ui);
            kit::row(ui, |ui| {
                if Button::new(t("Continue"))
                    .icon(icon("play"))
                    .variant(Variant::PRIMARY)
                    .enabled(room && download.is_none())
                    .show(ui)
                    .clicked()
                {
                    cmd = Some(download_cmd(&row.id));
                }
            });
        } else {
            kit::row(ui, |ui| {
                if Button::new(t("Download"))
                    .icon(icon("arrow_down"))
                    .enabled(room)
                    .tooltip(if room {
                        t("Download this model")
                    } else {
                        t("Not enough free space")
                    })
                    .show(ui)
                    .clicked()
                {
                    cmd = Some(download_cmd(&row.id));
                }
            });
        }
    });
    let response = shown.output;
    Menu::context(t("Model"), &response).show(ui, |ui, _| {
        if !installed
            && active.is_none()
            && MenuItem::new(if row.partial > 0 {
                t("Continue download")
            } else {
                t("Download")
            })
            .icon(icon("arrow_down"))
            .show(ui)
            .ran
        {
            cmd = Some(download_cmd(&row.id));
        }
        if active.is_some() && MenuItem::new(t("Cancel download")).show(ui).ran {
            cmd = Some(ModelCmd::Cancel);
        }
        if MenuItem::new(t("Show in folder"))
            .icon(icon("folder"))
            .enabled(installed)
            .show(ui)
            .ran
        {
            cmd = Some(ModelCmd::Show(row.id.clone()));
        }
        Divider::horizontal().show(ui);
        if MenuItem::new(t("Delete…"))
            .icon(icon("trash"))
            .enabled(installed)
            .show(ui)
            .ran
        {
            cmd = Some(ModelCmd::Delete(row.id.clone(), row.label.clone()));
        }
    });
    cmd
}

impl App {
    /// The download list: what narration needs (ticked, fixed) and the optional
    /// Russian narration (unticked until chosen), with one button.
    fn download_list_card(&mut self, ui: &mut Ui, missing_needed: u64, queued: bool) {
        let russian_bytes: u64 = self
            .models
            .iter()
            .filter(|m| is_russian_part(&m.id) && m.state != "installed")
            .map(|m| m.missing)
            .sum();
        let russian_listed = self.models.iter().any(|m| is_russian_part(&m.id));
        if !russian_listed || russian_bytes == 0 {
            self.pick_russian = false;
            return;
        }
        let mut go = false;
        let mut pick = self.pick_russian;
        let free = vxa_core::paths::free_space(&vxa_core::paths::models_dir());
        let wanted = missing_needed + if pick { russian_bytes } else { 0 };
        let fits = free.is_none_or(|free| free >= wanted + DISK_MARGIN);
        card_stack("download-list").show(ui, |ui, _| {
            kit::card_title(ui, t("What to download"));
            kit::hint(
                ui,
                t("Tick the optional parts you want. You can also download them later, one by one, from the cards below."),
            );
            if missing_needed > 0 {
                kit::row(ui, |ui| {
                    let mut fixed = true;
                    Checkbox::new(Bind::bound(&mut fixed))
                        .label(t("Narrator and ready voices"))
                        .enabled(false)
                        .show(ui);
                    kit::badge(ui, t("Needed"), Tone::Warn);
                    kit::badge(ui, &fmt_bytes(missing_needed), Tone::Neutral);
                });
            }
            kit::row(ui, |ui| {
                Checkbox::new(Bind::bound(&mut pick))
                    .label(t("Russian narration (follows stress marks)"))
                    .show(ui);
                kit::badge(ui, t("Optional"), Tone::Accent);
                kit::badge(ui, &fmt_bytes(russian_bytes), Tone::Neutral);
            });
            kit::row(ui, |ui| {
                go = Button::new(t("Download selected"))
                    .icon(icon("arrow_down"))
                    .variant(Variant::PRIMARY)
                    .enabled(fits && !queued && (pick || missing_needed > 0))
                    .tooltip(if fits {
                        t("Download the ticked items")
                    } else {
                        t("Not enough free space")
                    })
                    .show(ui)
                    .clicked();
            });
        });
        self.pick_russian = pick;
        if go {
            let feature = match (missing_needed > 0, pick) {
                (true, true) => "all-ready-voices+russian",
                (true, false) => "all-ready-voices",
                (false, _) => vxa_core::tts_model::RU_FEATURE,
            };
            self.queue_needs_dialog(feature);
        }
    }

    /// Read what `feature` still needs and open the download confirmation.
    pub(crate) fn queue_needs_dialog(&mut self, feature: &str) {
        self.queue.push_back((
            Action::ModelNeeds {
                feature: feature.to_string(),
            },
            Purpose::ConfirmNeeds {
                feature: feature.to_string(),
            },
        ));
    }
}
