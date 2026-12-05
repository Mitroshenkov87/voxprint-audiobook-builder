//! The seven panels of the window, one tab each.

pub mod export;
pub mod models;
pub mod narrate;
pub mod project;
pub mod settings;
pub mod training;
pub mod voices;

/// The tab of the window's tab strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Project,
    Voices,
    Narrate,
    Export,
    Models,
    Settings,
    Training,
}

impl Panel {
    /// Every panel, in tab order.
    pub const ALL: [Panel; 7] = [
        Panel::Project,
        Panel::Voices,
        Panel::Narrate,
        Panel::Export,
        Panel::Models,
        Panel::Settings,
        Panel::Training,
    ];

    /// The tab title.
    pub fn title(self) -> &'static str {
        match self {
            Panel::Project => "Project",
            Panel::Voices => "Voices",
            Panel::Narrate => "Narrate",
            Panel::Export => "Export",
            Panel::Models => "Models",
            Panel::Settings => "Settings",
            Panel::Training => "Training",
        }
    }
}
