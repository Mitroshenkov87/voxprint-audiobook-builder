//! Desktop UI of the `VOXPrint` Audiobook Builder, built on storytold/craft-libs
//! (`craft-ui`, egui).
//!
//! Every button and every script step builds a [`vxa_core::actions::Action`]
//! and runs it through the one [`dispatch`] path, on a background thread; the
//! window only drains the results. The CLI paths the UI uses are listed in
//! [`UI_ACTIONS`] and tested against `vxa_core::actions::REGISTRY`.

pub mod app;
pub mod dispatch;
pub mod files;
pub mod i18n;
pub mod kit;
pub mod licences;
pub mod pages;
pub mod picker;
pub mod prefs;
pub mod reveal;
pub mod script;

pub use app::{App, AppArgs};
pub use dispatch::{Dispatcher, JobEvent, Purpose};

/// The CLI paths (rows of `vxa_core::actions::REGISTRY`) the UI dispatches.
pub const UI_ACTIONS: &[&str] = &[
    "project create",
    "project open",
    "project show",
    "project model",
    "stress list",
    "stress set",
    "stress remove",
    "stress preview",
    "text import",
    "chapters split",
    "chapters list",
    "voice list",
    "voice pick",
    "voice preview",
    "voice import",
    "voice remove",
    "storage show",
    "storage clear-cache",
    "storage set-models-dir",
    "narrate sample",
    "narrate chapter",
    "narrate book",
    "export",
    "model list",
    "model needs",
    "model download",
    "model remove",
    "settings list",
    "settings set",
    "preset show",
    "training config",
    "training start",
    "training status",
    "worker status",
];

#[cfg(test)]
mod tests {
    /// Every CLI path the UI uses must exist in the shared action registry.
    #[test]
    fn ui_actions_are_in_registry() {
        for cli in crate::UI_ACTIONS {
            assert!(
                vxa_core::actions::REGISTRY
                    .iter()
                    .any(|info| info.cli == *cli),
                "UI action {cli:?} is not in vxa_core::actions::REGISTRY"
            );
        }
    }
}
