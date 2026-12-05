//! CLI front-end of the `VOXPrint` Audiobook Builder.
//!
//! With `--json`, stdout carries progress JSON lines and exactly one final
//! result line; human text always goes to stderr. Exit codes: 0 ok, 1 usage,
//! 2 failed, 3 cancelled.

pub mod cli_def;
pub mod human;

pub use cli_def::*;

use std::io::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use clap::Parser;
use serde_json::{Map, Value, json};
use vxa_core::actions::{self, Action, Outcome, Sink};

/// Progress sink printing `{"type":"progress",...}` JSON lines.
struct JsonSink;

impl Sink for JsonSink {
    fn progress(&mut self, stage: &str, fraction: Option<f64>, message: &str) {
        let line = json!({
            "type": "progress",
            "stage": stage,
            "fraction": fraction,
            "message": message,
        });
        println!("{line}");
        let _ = std::io::stdout().flush();
    }
}

/// Progress sink for human mode: progress goes to stderr so stdout stays
/// reserved for the summary.
struct HumanSink;

impl Sink for HumanSink {
    fn progress(&mut self, stage: &str, fraction: Option<f64>, message: &str) {
        match fraction {
            Some(f) => eprintln!("[{stage}] {:>3.0}% {message}", f * 100.0),
            None => eprintln!("[{stage}] {message}"),
        }
    }
}

/// Print the single result line (merged data fields) and flush.
fn print_result_json(outcome: &Outcome) {
    let mut obj = Map::new();
    obj.insert("type".to_string(), Value::String("result".to_string()));
    obj.insert("ok".to_string(), Value::Bool(outcome.ok));
    obj.insert("code".to_string(), json!(outcome.code));
    obj.insert(
        "message".to_string(),
        Value::String(outcome.message.clone()),
    );
    for (key, value) in &outcome.data {
        obj.insert(key.clone(), value.clone());
    }
    println!("{}", Value::Object(obj));
    let _ = std::io::stdout().flush();
}

fn print_result_human(action: &Action, outcome: &Outcome) {
    if outcome.ok {
        println!("{}", outcome.message);
        for line in human::render(action, outcome) {
            println!("{line}");
        }
    } else {
        eprintln!("error: {}", outcome.message);
    }
}

/// Parse argv, run the action, print the result. Returns the exit code.
pub fn run() -> i32 {
    // Detect --json before clap parsing so usage errors can still emit a
    // JSON result line.
    let json_mode = std::env::args_os().any(|a| a == "--json");

    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            use clap::error::ErrorKind;
            match err.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    let _ = err.print();
                    return 0;
                }
                _ => {
                    if json_mode {
                        let message = err
                            .to_string()
                            .lines()
                            .next()
                            .unwrap_or("usage error")
                            .trim()
                            .to_string();
                        let outcome = Outcome {
                            ok: false,
                            code: 1,
                            message,
                            data: Map::new(),
                        };
                        print_result_json(&outcome);
                    }
                    eprint!("{err}");
                    return 1;
                }
            }
        }
    };

    let json_mode = cli.json || json_mode;

    if let Some(engine) = &cli.engine {
        // Propagate the override to the worker via the environment; safe to
        // set here, before any threads or the worker process exist.
        unsafe { std::env::set_var("VXA_ENGINE", engine) };
    }
    if let Some(device) = &cli.device {
        unsafe { std::env::set_var("VXA_DEVICE", device) };
    }

    let cancel = Arc::new(AtomicBool::new(false));
    {
        let cancel = Arc::clone(&cancel);
        // If the handler cannot be installed, Ctrl+C keeps its default
        // behaviour; nothing else to do.
        let _ = ctrlc::set_handler(move || {
            cancel.store(true, Ordering::SeqCst);
        });
    }

    let action = cli.into_action();
    let mut sink: Box<dyn Sink> = if json_mode {
        Box::new(JsonSink)
    } else {
        Box::new(HumanSink)
    };
    let outcome = actions::run(&action, sink.as_mut(), &cancel);

    if json_mode {
        if !outcome.ok {
            eprintln!("error: {}", outcome.message);
        }
        print_result_json(&outcome);
    } else {
        print_result_human(&action, &outcome);
    }
    outcome.code
}
