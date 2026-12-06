//! About and Licences dialogs: the program's Apache-2.0 licence and a list of
//! third-party components from [`credits.json`](../../../credits.json).

use std::sync::OnceLock;

use crate::i18n::{t, tf};
use craft_ui::contract::{Bind, Scroll, Show as _, ShowContainer as _};
use craft_ui::dialog::Dialog;
use craft_ui::display::{Shade, Text};
use craft_ui::layout_components::Stack;
use craft_ui::sections::{DialogRole, FooterButton};
use egui::{RichText, Ui};
use serde::Deserialize;

/// What `credits.json` holds.
#[derive(Debug, Deserialize)]
pub struct Credits {
    pub program: Program,
    pub disclaimer: String,
    pub components: Vec<Component>,
}

/// The program's own licence line.
#[derive(Debug, Deserialize)]
pub struct Program {
    pub name: String,
    pub copyright: String,
    pub license: String,
    pub license_url: String,
    pub source: String,
}

/// One third-party (or separately licensed) component.
#[derive(Debug, Deserialize)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub group: String,
    pub purpose: String,
    pub license: String,
    pub url: String,
    #[serde(default)]
    pub note: Option<String>,
}

const CREDITS_JSON: &str = include_str!("../../../credits.json");

/// The catalog shipped in this build.
pub fn catalog() -> &'static Credits {
    static CATALOG: OnceLock<Credits> = OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(CREDITS_JSON).expect("credits.json must parse"))
}

fn groups() -> [(&'static str, &'static str); 7] {
    [
        ("ui", t("User interface")),
        ("models", t("Models")),
        ("voices", t("Voices")),
        ("runtimes", t("Runtimes")),
        ("python", t("Python worker")),
        ("installer", t("Windows installer")),
        ("rust", t("Rust crates")),
    ]
}

/// The About dialog: name, copyright, the program licence, and a way to the list.
pub fn show_about(ui: &mut Ui, open: &mut bool, show_licences: &mut bool) {
    let credits = catalog();
    let shown = Dialog::new(t("About"))
        .opened(Bind::bound(open))
        .buttons([FooterButton::new(t("Close"), DialogRole::Cancel)])
        .show(ui, |ui, _| {
            Text::new(credits.program.name.clone()).show(ui);
            Text::new(tf("Version {}", &[&env!("CARGO_PKG_VERSION")]))
                .shade(Shade::Muted)
                .show(ui);
            Text::new(credits.program.copyright.clone())
                .shade(Shade::Muted)
                .show(ui);
            ui.add_space(8.0);
            Text::new(tf(
                "This program is licensed under the Apache License, {}.",
                &[&credits.program.license],
            ))
            .show(ui);
            ui.hyperlink_to(t("Apache License 2.0"), &credits.program.license_url);
            ui.hyperlink_to(t("Source repository"), &credits.program.source);
            ui.add_space(8.0);
            Text::new(t("Third-party software, models and voices have their own licences. Those terms are not all Apache-2.0; please read them."))
                .shade(Shade::Muted)
                .show(ui);
            ui.add_space(8.0);
            if craft_ui::buttons::Button::new(t("Licences…"))
                .show(ui)
                .clicked()
            {
                *show_licences = true;
            }
        });
    if shown.picked == Some(0) || shown.closed.is_some() || !*open {
        *open = false;
    }
    if *show_licences {
        *open = false;
    }
}

/// The Licences list: each component with its licence and a link.
pub fn show_licences(ui: &mut Ui, open: &mut bool) {
    let credits = catalog();
    let shown = Dialog::new(t("Licences"))
        .opened(Bind::bound(open))
        .buttons([FooterButton::new(t("Close"), DialogRole::Cancel)])
        .show(ui, |ui, _| {
            Text::new(t("Third-party software, models and voices have their own licences. Those terms are not all Apache-2.0; please read them."))
                .shade(Shade::Muted)
                .show(ui);
            ui.add_space(10.0);
            Text::new(format!(
                "{} — {}",
                credits.program.name, credits.program.license
            ))
            .show(ui);
            ui.hyperlink_to(credits.program.source.clone(), &credits.program.source);
            ui.add_space(12.0);
            Stack::new()
                .fill()
                .scroll(Scroll::vertical())
                .show(ui, |ui, _| {
                    for (group, title) in groups() {
                        let rows: Vec<&Component> = credits
                            .components
                            .iter()
                            .filter(|c| c.group == *group)
                            .collect();
                        if rows.is_empty() {
                            continue;
                        }
                        Text::new(title).show(ui);
                        ui.add_space(4.0);
                        for row in rows {
                            Text::new(row.name.clone()).show(ui);
                            ui.label(
                                RichText::new(format!("{} — {}", row.license, row.purpose))
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            );
                            ui.hyperlink_to(row.url.clone(), &row.url);
                            ui.add_space(8.0);
                        }
                        ui.add_space(8.0);
                    }
                });
        });
    if shown.picked == Some(0) || shown.closed.is_some() || !*open {
        *open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{CREDITS_JSON, catalog};

    #[test]
    fn credits_json_lists_the_current_program() {
        let credits = catalog();
        assert_eq!(credits.program.license, "Apache-2.0");
        let ids: Vec<&str> = credits.components.iter().map(|c| c.id.as_str()).collect();
        for need in [
            "craft-libs",
            "qwen3-tts",
            "qwen3-tts-ru-stress",
            "ruaccent",
            "ruaccent-data",
            "gemma-huihui",
            "llama.cpp",
            "voice-seremet",
            "voice-chulsky",
            "voice-tovarisch",
            "voice-ponomarenko",
            "voice-solokha",
            "voice-xenium5",
            "voice-chenevert",
            "voice-gurzynski",
            "voice-tucker",
            "voice-neilson",
            "voice-carlyle",
            "voice-smallheer",
            "libsndfile",
            "soxr",
        ] {
            assert!(ids.contains(&need), "missing {need}");
        }
        let blob = CREDITS_JSON.to_ascii_lowercase();
        for stale in [
            "pyside",
            "pyinstaller",
            "openvoice",
            "opus-mt",
            "dnsmos",
            "deepfilternet",
            "forcedaligner",
            "qwen3-asr",
            "mms-300m",
            "cc-by-nc",
            "lj speech",
        ] {
            assert!(
                !blob.contains(stale),
                "stale entry still in credits.json: {stale}"
            );
        }
    }
}
