//! Bridge to the external `voxprint-mdl` client (model downloads).
//!
//! Downloads run as `voxprint-mdl --json download --manifest <mdl.json>
//! --model <id>...`; its JSON progress lines are forwarded to the action
//! sink, and its result line decides the outcome.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

use crate::actions::Sink;
use crate::error::{Result, VxaError};
use crate::paths;
use crate::settings::Settings;

/// Locate the `voxprint-mdl` binary: `settings.mdl`, `$VXA_MDL`,
/// the worker venv's `voxprint-mdl` (`.venv/bin`, `.venv\Scripts` on Windows), then `PATH`.
pub fn locate(settings: &Settings) -> Result<PathBuf> {
    if !settings.mdl.is_empty() {
        let path = PathBuf::from(&settings.mdl);
        if path.is_file() {
            return Ok(path);
        }
        return Err(VxaError::failed(format!(
            "settings.mdl points at {} which is not a file",
            settings.mdl
        )));
    }
    if let Some(env) = std::env::var_os("VXA_MDL").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(env);
        if path.is_file() {
            return Ok(path);
        }
        return Err(VxaError::failed(
            "VXA_MDL does not point at a file".to_string(),
        ));
    }
    if let Some(worker_dir) = paths::worker_dir_from(&settings.worker_dir)
        && let Some(candidate) = paths::venv_program(&worker_dir, "voxprint-mdl")
    {
        return Ok(candidate);
    }
    paths::find_on_path("voxprint-mdl").ok_or_else(|| {
        VxaError::failed(
            "voxprint-mdl not found; set the mdl setting or VXA_MDL, or install voxprint-mdl"
                .to_string(),
        )
    })
}

/// Run a download for the given model ids, forwarding MDL progress lines to
/// `sink`. The cancel flag kills the child (code 3); other failures are code 2.
pub fn download(model_ids: &[String], sink: &mut dyn Sink, cancel: &AtomicBool) -> Result<Value> {
    let settings = Settings::load();
    let mdl = locate(&settings)?;

    // Manifest: prefer the on-disk app/mdl.json; else materialize the
    // embedded copy into a temp file for the child to read.
    let (manifest, _tmp_guard) = if let Some(path) = paths::mdl_json_path() {
        (path, None)
    } else {
        let tmp =
            std::env::temp_dir().join(format!("vxa-mdl-manifest-{}.json", std::process::id()));
        std::fs::write(&tmp, paths::EMBEDDED_MDL_JSON)?;
        (tmp.clone(), Some(tmp))
    };

    let mut cmd = Command::new(&mdl);
    crate::process::no_window(&mut cmd);
    paths::apply_ca_bundle(&mut cmd, &mdl);
    cmd.arg("--json")
        .arg("download")
        .arg("--manifest")
        .arg(&manifest);
    for id in model_ids {
        cmd.arg("--model").arg(id);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());

    let mut child = cmd
        .spawn()
        .map_err(|e| VxaError::failed(format!("cannot start {}: {e}", mdl.display())))?;
    let stdout = child.stdout.take().expect("piped stdout");

    // Read lines on a helper thread so the cancel flag stays responsive.
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    let mut result: Option<Value> = None;
    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(VxaError::Cancelled);
        }
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
                    continue; // ignore non-JSON chatter
                };
                match v.get("type").and_then(Value::as_str) {
                    Some("progress") => {
                        let stage = v.get("stage").and_then(Value::as_str).unwrap_or("download");
                        let fraction = v.get("fraction").and_then(Value::as_f64);
                        let message = v.get("message").and_then(Value::as_str).unwrap_or("");
                        sink.progress(stage, fraction, message);
                    }
                    Some("result") => result = Some(v),
                    _ => {}
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(Some(_)) = child.try_wait() {
                    // Child exited; drain any remaining lines, then stop.
                    while let Ok(line) = rx.try_recv() {
                        if let Ok(v) = serde_json::from_str::<Value>(line.trim())
                            && v.get("type").and_then(Value::as_str) == Some("result")
                        {
                            result = Some(v);
                        }
                    }
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    let status = child.wait()?;
    match result {
        Some(v) => {
            let ok = v.get("ok").and_then(Value::as_bool).unwrap_or(false);
            if ok {
                Ok(v)
            } else {
                let code = v.get("code").and_then(Value::as_i64).unwrap_or(2);
                let message = v
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("download failed")
                    .to_string();
                if code == 3 {
                    Err(VxaError::Cancelled)
                } else {
                    Err(VxaError::failed(format!("voxprint-mdl: {message}")))
                }
            }
        }
        None => Err(VxaError::failed(format!(
            "voxprint-mdl exited without a result line (status {status})"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_honours_settings_path() {
        let tmp = tempfile::tempdir().unwrap();
        let fake = tmp.path().join("voxprint-mdl");
        std::fs::write(&fake, b"#!/bin/sh\n").unwrap();
        let settings = Settings {
            mdl: fake.to_string_lossy().into_owned(),
            ..Settings::default()
        };
        assert_eq!(locate(&settings).unwrap(), fake);
    }

    #[test]
    fn locate_missing_settings_path_fails() {
        let settings = Settings {
            mdl: "/nonexistent/voxprint-mdl".to_string(),
            ..Settings::default()
        };
        assert_eq!(locate(&settings).unwrap_err().code(), 2);
    }
}
