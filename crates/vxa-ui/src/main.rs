//! `voxprint-audiobook-ui`: the desktop UI of the `VOXPrint` Audiobook Builder.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use clap::Parser;
use craft_behavior::placement::Defaults;
use craft_ui::shell::app::AppSpec;
use vxa_ui::{App, AppArgs, script};

/// `VOXPrint` AI Audiobook Builder (desktop UI).
#[derive(Parser, Debug)]
#[command(name = "voxprint-audiobook-ui", version, about)]
struct Args {
    /// Run a JSON script of registry actions, in order; results go to stdout
    /// as JSON lines in the CLI's result shape.
    #[arg(long)]
    script: Option<PathBuf>,

    /// Exit when the script has finished: code 0 when every step was ok, else
    /// the first failing code.
    #[arg(long)]
    exit_when_done: bool,

    /// Project directory for project-scoped actions.
    #[arg(long, default_value = ".")]
    project: PathBuf,

    /// Engine override: mock, qwen3 or auto.
    #[arg(long, value_parser = ["mock", "qwen3", "auto"])]
    engine: Option<String>,

    /// Device override passed to the worker.
    #[arg(long)]
    device: Option<String>,

    /// The page to open on: book, voices, training, models, settings or storage.
    #[arg(long, value_parser = ["book", "voices", "training", "models", "settings", "storage"])]
    page: Option<String>,
}

fn main() {
    let args = Args::parse();

    if let Some(engine) = &args.engine {
        // Propagate the override to the worker via the environment; safe to
        // set here, before any threads or the worker process exist.
        unsafe { std::env::set_var("VXA_ENGINE", engine) };
    }
    if let Some(device) = &args.device {
        unsafe { std::env::set_var("VXA_DEVICE", device) };
    }

    let script = match &args.script {
        Some(path) => match script::load(path) {
            Ok(steps) => Some(steps),
            Err(message) => {
                eprintln!("error: {message}");
                std::process::exit(1);
            }
        },
        None => None,
    };

    let exit_code = Arc::new(AtomicI32::new(0));
    let app_args = AppArgs {
        project: args.project,
        script,
        exit_when_done: args.exit_when_done,
        exit_code: Arc::clone(&exit_code),
        page: args.page,
    };

    let spec = AppSpec::new(
        "voxprint-audiobook-builder",
        "VOXPrint AI Audiobook Builder",
        Defaults::new([1280.0, 820.0], [720.0, 520.0]),
    );
    if let Err(error) = craft_ui::shell::app::run(spec, move |_| App::new(app_args)) {
        eprintln!("error: {error}");
        std::process::exit(2);
    }
    std::process::exit(exit_code.load(Ordering::SeqCst));
}
