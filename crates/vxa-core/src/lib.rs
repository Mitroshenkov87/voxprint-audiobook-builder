//! Core library of the `VOXPrint` Audiobook Builder.
//!
//! Everything the CLI (`voxprint-audiobook`) and the UI do goes through
//! [`actions::Action`] and [`actions::run`], so both front-ends share one
//! implementation and one progress/result protocol.

pub mod actions;
pub mod audio;
pub mod chapters;
pub mod chunking;
pub mod error;
pub mod export;
pub mod ffmpeg;
pub mod fsmove;
pub mod jobs;
pub mod mdl;
pub mod models;
pub mod narration;
pub mod paths;
pub mod presets;
pub mod process;
pub mod project;
pub mod recording;
pub mod settings;
pub mod stress;
pub mod text_import;
pub mod training;
pub mod tts_model;
pub mod voices;
pub mod worker;

pub use error::{Result, VxaError};
