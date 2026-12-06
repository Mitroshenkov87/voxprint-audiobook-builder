//! clap command definitions for `voxprint-audiobook`.
//!
//! Every leaf subcommand maps to exactly one `vxa_core::actions::Action`.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use vxa_core::actions::Action;

/// `VOXPrint` Audiobook Builder.
#[derive(Parser, Debug)]
#[command(
    name = "voxprint-audiobook",
    version,
    about = "Turn books into audiobooks",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Emit progress JSON lines and one final result JSON line on stdout.
    #[arg(long, global = true)]
    pub json: bool,

    /// Engine override: mock, qwen3 or auto.
    #[arg(long, global = true, value_parser = ["mock", "qwen3", "auto"])]
    pub engine: Option<String>,

    /// Device override passed to the worker.
    #[arg(long, global = true)]
    pub device: Option<String>,

    /// Project directory for project-scoped commands.
    #[arg(long, global = true, default_value = ".")]
    pub project: PathBuf,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Manage projects.
    Project {
        #[command(subcommand)]
        command: ProjectCmd,
    },
    /// Import source text.
    Text {
        #[command(subcommand)]
        command: TextCmd,
    },
    /// Split and list chapters.
    Chapters {
        #[command(subcommand)]
        command: ChaptersCmd,
    },
    /// Browse and pick voices.
    Voice {
        #[command(subcommand)]
        command: VoiceCmd,
    },
    /// Per-word Russian stress dictionary of the book (applied before the
    /// automatic stress pass).
    Stress {
        #[command(subcommand)]
        command: StressCmd,
    },
    /// Narrate samples, chapters or the whole book.
    Narrate {
        #[command(subcommand)]
        command: NarrateCmd,
    },
    /// Export the audiobook.
    Export {
        /// Output format.
        #[arg(long, value_parser = ["wav", "flac", "mp3", "m4b"])]
        format: String,
        /// Output file.
        #[arg(long)]
        out: PathBuf,
        /// Keep the working chapter files. By default they are deleted after
        /// a successful export (narrate again to export again).
        #[arg(long)]
        keep_audio: bool,
    },
    /// Where files are kept.
    Storage {
        #[command(subcommand)]
        command: StorageCmd,
    },
    /// Manage models.
    Model {
        #[command(subcommand)]
        command: ModelCmd,
    },
    /// Read and change settings.
    Settings {
        #[command(subcommand)]
        command: SettingsCmd,
    },
    /// Quality presets.
    Preset {
        #[command(subcommand)]
        command: PresetCmd,
    },
    /// Voice training (`LoRA` on Qwen3-TTS; real run needs CUDA).
    Training {
        #[command(subcommand)]
        command: TrainingCmd,
    },
    /// Model worker.
    Worker {
        #[command(subcommand)]
        command: WorkerCmd,
    },
    /// Print the action registry (CLI <-> UI map).
    Actions,
}

#[derive(Subcommand, Debug)]
pub enum ProjectCmd {
    /// Create a new project in <dir>.
    Create {
        dir: PathBuf,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        language: Option<String>,
    },
    /// Open (validate) an existing project.
    Open { dir: PathBuf },
    /// Show the current project.
    Show,
    /// Show or set which model narrates the book (auto, base, ru, inherit).
    Model {
        /// New choice; omit to show the current one.
        #[arg(value_parser = ["auto", "base", "ru", "inherit"])]
        choice: Option<String>,
        /// Stop offering the optional Russian model download for this book.
        #[arg(long, conflicts_with = "ask")]
        no_ask: bool,
        /// Offer the Russian model download again for this book.
        #[arg(long)]
        ask: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum StressCmd {
    /// List the stress overrides.
    List,
    /// Set the stress of a word: `stress set замок замОк` (also `зам+ок` or the
    /// U+0301 mark after the vowel).
    Set { word: String, stressed: String },
    /// Remove an override.
    Remove { word: String },
    /// Show a text with stress marks as the Russian model will hear it. The
    /// text is a positional argument or `--text`.
    Preview {
        #[arg(conflicts_with = "text_flag", required_unless_present = "text_flag")]
        text: Option<String>,
        #[arg(long = "text", id = "text_flag", value_name = "TEXT")]
        text_flag: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum TextCmd {
    /// Import a .txt, .fb2 or .epub file.
    Import { file: PathBuf },
}

#[derive(Subcommand, Debug)]
pub enum ChaptersCmd {
    /// Split the imported text into chapters.
    Split {
        #[arg(long, default_value = "auto", value_parser = ["auto", "heading", "size"])]
        mode: String,
        #[arg(long)]
        max_chars: Option<usize>,
    },
    /// List chapters.
    List,
}

#[derive(Subcommand, Debug)]
pub enum VoiceCmd {
    /// List catalog voices.
    List {
        #[arg(long, value_parser = ["male", "female"])]
        gender: Option<String>,
        /// Only voices that are ready to use.
        #[arg(long)]
        ready: bool,
    },
    /// Pick the project voice.
    Pick { id: String },
    /// Synthesize a short preview.
    Preview {
        id: String,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        out: Option<PathBuf>,
        /// Text language (ru, en, ...); default: detected from the text.
        #[arg(long)]
        language: Option<String>,
    },
    /// Add a trained voice package (.zip, or a folder holding one). The file is
    /// moved into the voices folder; --keep-source copies it instead.
    Import {
        path: PathBuf,
        /// Voice name (default: the package's voice.json).
        #[arg(long)]
        name: Option<String>,
        #[arg(long, value_parser = ["male", "female"])]
        gender: Option<String>,
        #[arg(long)]
        language: Option<String>,
        /// Licence id, e.g. CC0-1.0 (default: the package's voice.json).
        #[arg(long)]
        license: Option<String>,
        /// Copy the package and leave the original where it is.
        #[arg(long)]
        keep_source: bool,
    },
    /// Delete a voice: an added voice entirely, a catalog voice's model from
    /// disk (it can be downloaded again).
    Remove { id: String },
}

#[derive(Subcommand, Debug)]
pub enum StorageCmd {
    /// Where the program keeps its files, with sizes.
    Show,
    /// Delete the cache folder's contents.
    ClearCache,
    /// Change the shared models folder for every `VOXPrint` app and move the
    /// files already downloaded there (--keep-files leaves them behind).
    SetModelsDir {
        dir: PathBuf,
        #[arg(long)]
        keep_files: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum NarrateCmd {
    /// Narrate a text snippet with a voice.
    Sample {
        #[arg(long)]
        voice: String,
        #[arg(long)]
        text: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preset: Option<String>,
        /// Narration model: auto (default; the Russian one for Russian text
        /// when installed), base or ru.
        #[arg(long, value_parser = ["auto", "base", "ru"])]
        model: Option<String>,
        /// Text language (ru, en, ...); default: detected from the text, not
        /// from the voice.
        #[arg(long)]
        language: Option<String>,
        /// Experimental tempo mode (unhurried, thoughtful or standard); hidden
        /// and ignored unless VXA_TEMPO_MODES=1. Voices read at their natural pace.
        #[arg(long, hide = true, value_parser = ["unhurried", "thoughtful", "standard"])]
        tempo: Option<String>,
    },
    /// Narrate one chapter by number.
    Chapter { n: u32 },
    /// Narrate every chapter.
    Book,
}

#[derive(Subcommand, Debug)]
pub enum ModelCmd {
    /// List the model catalog.
    List,
    /// Show what a feature still needs (name, size, licence).
    Needs {
        #[arg(long)]
        feature: String,
    },
    /// Download models; without --yes only prints the plan.
    Download {
        ids: Vec<String>,
        /// Actually download (otherwise just show the plan).
        #[arg(long)]
        yes: bool,
    },
    /// Remove a model (through the worker's MDL API).
    Remove { id: String },
}

#[derive(Subcommand, Debug)]
pub enum SettingsCmd {
    /// List all settings.
    List,
    /// Get one setting.
    Get { key: String },
    /// Set one setting (negative numbers such as `tempo_fine -5` are values, not flags).
    Set {
        key: String,
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum PresetCmd {
    /// List the quality presets.
    List,
    /// Show one preset (with advanced overrides applied).
    Show { name: String },
}

#[derive(Subcommand, Debug)]
#[allow(clippy::large_enum_variant)] // parsed once per run
pub enum TrainingCmd {
    /// Write training.json in the project.
    Config {
        #[arg(long)]
        dataset: PathBuf,
        #[arg(long)]
        voice_name: Option<String>,
        #[arg(long)]
        rank: Option<u32>,
        #[arg(long)]
        alpha: Option<u32>,
        #[arg(long)]
        lr: Option<f64>,
        #[arg(long)]
        epochs: Option<u32>,
        #[arg(long)]
        batch_size: Option<u32>,
        #[arg(long)]
        grad_accum: Option<u32>,
        #[arg(long)]
        adapter_scale: Option<f64>,
        /// Voice gender (male / female), stored with the trained voice.
        #[arg(long)]
        gender: Option<String>,
        /// Licence id of the training recording (e.g. CC0-1.0).
        #[arg(long)]
        license: Option<String>,
        /// Speaker / reader credit.
        #[arg(long)]
        speaker: Option<String>,
        /// Source URL of the recording.
        #[arg(long)]
        source_url: Option<String>,
        /// Voice language: ru or en (default: read from the transcripts).
        #[arg(long)]
        language: Option<String>,
    },
    /// Cut a reading-script recording into training clips and check it.
    /// Give one long file, several files in reading order, or a folder.
    Prepare {
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Language of the reading script: ru or en.
        #[arg(long, default_value = "ru")]
        language: String,
        /// Folder for the clips (default: the training workspace).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Write the clips even when the check found a serious problem.
        #[arg(long)]
        force: bool,
    },
    /// Train the voice (`LoRA`, needs an NVIDIA GPU); --dry-run only validates and plans.
    Start {
        /// Validate the config and print the plan without training.
        #[arg(long)]
        dry_run: bool,
    },
    /// Show training status.
    Status,
}

#[derive(Subcommand, Debug)]
pub enum WorkerCmd {
    /// Hello + devices from the model worker.
    Status,
}

impl Cli {
    /// Build the action for this invocation. `project` is the global
    /// `--project` flag value.
    pub fn into_action(self) -> Action {
        let project = self.project;
        match self.command {
            Commands::Project { command } => match command {
                ProjectCmd::Create {
                    dir,
                    title,
                    language,
                } => Action::ProjectCreate {
                    dir,
                    title,
                    language,
                },
                ProjectCmd::Open { dir } => Action::ProjectOpen { dir },
                ProjectCmd::Show => Action::ProjectShow { dir: project },
                ProjectCmd::Model {
                    choice,
                    no_ask,
                    ask,
                } => Action::ProjectModel {
                    dir: project,
                    choice,
                    declined: if no_ask {
                        Some(true)
                    } else if ask {
                        Some(false)
                    } else {
                        None
                    },
                },
            },
            Commands::Stress { command } => match command {
                StressCmd::List => Action::StressList { dir: project },
                StressCmd::Set { word, stressed } => Action::StressSet {
                    dir: project,
                    word,
                    stressed,
                },
                StressCmd::Remove { word } => Action::StressRemove { dir: project, word },
                StressCmd::Preview { text, text_flag } => Action::StressPreview {
                    dir: project,
                    text: text.or(text_flag).unwrap_or_default(),
                },
            },
            Commands::Text { command } => match command {
                TextCmd::Import { file } => Action::TextImport { dir: project, file },
            },
            Commands::Chapters { command } => match command {
                ChaptersCmd::Split { mode, max_chars } => Action::ChaptersSplit {
                    dir: project,
                    mode,
                    max_chars,
                },
                ChaptersCmd::List => Action::ChaptersList { dir: project },
            },
            Commands::Voice { command } => match command {
                VoiceCmd::List { gender, ready } => Action::VoiceList {
                    gender,
                    ready_only: ready,
                },
                VoiceCmd::Pick { id } => Action::VoicePick { dir: project, id },
                VoiceCmd::Preview {
                    id,
                    text,
                    out,
                    language,
                } => Action::VoicePreview {
                    id,
                    text,
                    out,
                    language,
                },
                VoiceCmd::Import {
                    path,
                    name,
                    gender,
                    language,
                    license,
                    keep_source,
                } => Action::VoiceImport {
                    path,
                    name,
                    gender,
                    language,
                    license,
                    keep_source,
                },
                VoiceCmd::Remove { id } => Action::VoiceRemove { id },
            },
            Commands::Storage { command } => match command {
                StorageCmd::Show => Action::StorageShow,
                StorageCmd::ClearCache => Action::StorageClearCache,
                StorageCmd::SetModelsDir { dir, keep_files } => {
                    Action::StorageSetModelsDir { dir, keep_files }
                }
            },
            Commands::Narrate { command } => match command {
                NarrateCmd::Sample {
                    voice,
                    text,
                    out,
                    preset,
                    model,
                    language,
                    tempo,
                } => Action::NarrateSample {
                    voice,
                    text,
                    out,
                    preset,
                    model,
                    language,
                    tempo,
                },
                NarrateCmd::Chapter { n } => Action::NarrateChapter { dir: project, n },
                NarrateCmd::Book => Action::NarrateBook { dir: project },
            },
            Commands::Export {
                format,
                out,
                keep_audio,
            } => Action::Export {
                dir: project,
                format,
                out,
                keep_working: keep_audio,
            },
            Commands::Model { command } => match command {
                ModelCmd::List => Action::ModelList,
                ModelCmd::Needs { feature } => Action::ModelNeeds { feature },
                ModelCmd::Download { ids, yes } => Action::ModelDownload { ids, yes },
                ModelCmd::Remove { id } => Action::ModelRemove { id },
            },
            Commands::Settings { command } => match command {
                SettingsCmd::List => Action::SettingsList,
                SettingsCmd::Get { key } => Action::SettingsGet { key },
                SettingsCmd::Set { key, value } => Action::SettingsSet { key, value },
            },
            Commands::Preset { command } => match command {
                PresetCmd::List => Action::PresetList,
                PresetCmd::Show { name } => Action::PresetShow { name },
            },
            Commands::Training { command } => match command {
                TrainingCmd::Config {
                    dataset,
                    voice_name,
                    rank,
                    alpha,
                    lr,
                    epochs,
                    batch_size,
                    grad_accum,
                    adapter_scale,
                    gender,
                    license,
                    speaker,
                    source_url,
                    language,
                } => Action::TrainingConfig {
                    dir: project,
                    dataset,
                    voice_name,
                    rank,
                    alpha,
                    lr,
                    epochs,
                    batch_size,
                    grad_accum,
                    adapter_scale,
                    gender,
                    license,
                    speaker,
                    source_url,
                    language,
                },
                TrainingCmd::Prepare {
                    inputs,
                    language,
                    out,
                    force,
                } => Action::TrainingPrepare {
                    inputs,
                    language,
                    out,
                    force,
                },
                TrainingCmd::Start { dry_run } => Action::TrainingStart {
                    dir: project,
                    dry_run,
                },
                TrainingCmd::Status => Action::TrainingStatus { dir: project },
            },
            Commands::Worker { command } => match command {
                WorkerCmd::Status => Action::WorkerStatus,
            },
            Commands::Actions => Action::Actions,
        }
    }
}
