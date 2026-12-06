//! The system file and folder pickers (Explorer on Windows, the desktop portal
//! or zenity on Linux, the Finder panels on macOS) through `craft-dialogs`.
//!
//! A pick never blocks the window: [`Picker::ask`] queues it, the end of the
//! frame shows it, and the answer comes back on a later frame with the
//! [`PickFor`] that asked. `VXA_PICK_ANSWER` answers every pick without a
//! dialog (screenshots, tests): paths separated by `|`, used in order, the
//! last one repeating; `cancel` cancels; `unavailable` reports that no
//! picker could open.

use std::path::PathBuf;

use craft_dialogs::{Answer, Dialogs, FileDialog, Kind, Request, Wake};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

/// What a pick is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickFor {
    /// The path field of the open path dialog.
    FormPath,
    /// The voice file of the Voices page's "Add voice" button.
    VoiceFile,
    /// The book text of "Choose the book…" (creates the book and imports the text).
    QuickBook,
    /// The text of the open book (the next-step card): imported and split at once.
    BookText,
    /// The recording (files or a folder) of the training guide.
    Recording,
    /// The MDL path in Settings.
    MdlPath,
    /// The Python path in Settings.
    PythonPath,
    /// A new models folder (Settings, Storage).
    ModelsFolder,
    /// A new default projects folder (Settings, Storage).
    ProjectsFolder,
}

/// A parent for pickers: none. The pickers then belong to the app, not to a
/// window handle (this app does not hold one).
struct NoParent;

impl HasWindowHandle for NoParent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for NoParent {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

/// The queue of pickers.
pub struct Picker {
    dialogs: Dialogs<PickFor>,
}

impl Picker {
    /// A picker queue that wakes the window when an answer arrives.
    pub fn new(ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        let mut dialogs = Dialogs::new(Wake::new(move || ctx.request_repaint()));
        if let Ok(text) = std::env::var("VXA_PICK_ANSWER") {
            let answers: Vec<String> = text.split('|').map(str::to_string).collect();
            let mut next = 0usize;
            dialogs.set_override(Some(Box::new(move |request: &Request| {
                let answer = answers[next.min(answers.len() - 1)].clone();
                next += 1;
                if answer == "cancel" {
                    return Answer::Cancelled;
                }
                if answer == "unavailable" {
                    return Answer::Unavailable("no file chooser is installed".to_string());
                }
                let path = PathBuf::from(answer);
                match request {
                    Request::File(FileDialog {
                        kind: Kind::Save, ..
                    }) => Answer::Saved { path, filter: None },
                    _ => Answer::Paths(
                        // Several files for one pick: separated by `;` inside one answer.
                        path.to_string_lossy()
                            .split(';')
                            .map(PathBuf::from)
                            .collect(),
                    ),
                }
            })));
        }
        Picker { dialogs }
    }

    /// Queue a picker.
    pub fn ask(&mut self, dialog: FileDialog, then: PickFor) {
        self.dialogs.ask(dialog, then);
    }

    /// Whether a picker is on screen or queued.
    pub fn busy(&self) -> bool {
        self.dialogs.is_open() || self.dialogs.queued() > 0
    }

    /// Show the next queued picker and collect the answers that came in.
    /// Call once per frame.
    pub fn pump(&mut self) -> Vec<(PickFor, Answer)> {
        self.dialogs.show_pending(None::<&NoParent>);
        self.dialogs.take_answers()
    }
}

/// The first path of an answer, or `Err` with a sentence when no picker could
/// open (`None` inside `Ok` is a cancel).
pub fn first_path(answer: &Answer) -> Result<Option<PathBuf>, String> {
    match answer {
        Answer::Paths(paths) => Ok(paths.first().cloned()),
        Answer::Saved { path, .. } => Ok(Some(path.clone())),
        Answer::Unavailable(cause) => Err(cause.clone()),
        _ => Ok(None),
    }
}
