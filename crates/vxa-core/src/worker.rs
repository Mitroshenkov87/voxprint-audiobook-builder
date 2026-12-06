//! Client for the Python model worker (`python -m voxprint_audiobook_worker`).
//!
//! The worker speaks JSON lines: requests on stdin, replies on stdout routed
//! by request id, plus one `hello` line at start. stderr is the worker log.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::paths;
use crate::settings::Settings;

/// Error returned by worker requests; `code` follows the CLI protocol
/// (1 usage, 2 failed, 3 cancelled).
#[derive(Debug, Clone)]
pub struct WorkerError {
    pub code: i32,
    pub message: String,
}

impl WorkerError {
    fn failed(message: impl Into<String>) -> Self {
        WorkerError {
            code: 2,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for WorkerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for WorkerError {}

/// The worker's hello line.
#[derive(Debug, Clone, Default)]
pub struct Hello {
    pub protocol: u32,
    pub engines: Vec<String>,
    pub devices: Value,
}

/// One line routed to a waiting request.
enum Msg {
    Progress {
        stage: String,
        fraction: Option<f64>,
        message: String,
    },
    Result(Value),
}

struct Shared {
    pending: Mutex<HashMap<String, mpsc::Sender<Msg>>>,
    child: Mutex<Child>,
    closed: AtomicBool,
}

/// Handle to a running worker. Cheap to share between threads
/// (`Arc<WorkerClient>`); requests are multiplexed by id.
pub struct WorkerClient {
    shared: Arc<Shared>,
    stdin: Mutex<ChildStdin>,
    next_id: AtomicU64,
    hello: Hello,
    mdl_tmp: Option<PathBuf>,
}

/// Progress callback for [`WorkerClient::request`].
pub type ProgressFn<'a> = dyn FnMut(&str, Option<f64>, &str) + 'a;

impl WorkerClient {
    /// Spawn the worker and wait for its hello (up to 120 s).
    ///
    /// Python: `settings.python`, else `$VXA_PYTHON`, else
    /// the worker venv's python (`.venv/bin/python`, `.venv\Scripts\python.exe` on
    /// Windows), else `python3` (`python` on Windows). The worker dir is the
    /// process cwd and is prepended to `PYTHONPATH`.
    pub fn spawn(
        settings: &Settings,
        engine_override: Option<&str>,
    ) -> Result<WorkerClient, WorkerError> {
        let worker_dir = paths::worker_dir_from(&settings.worker_dir).ok_or_else(|| {
            WorkerError::failed(
                "worker directory not found; set the worker_dir setting or VXA_WORKER_DIR"
                    .to_string(),
            )
        })?;
        let python = resolve_python(settings, &worker_dir);

        let mut cmd = Command::new(&python);
        crate::process::no_window(&mut cmd);
        paths::apply_ca_bundle(&mut cmd, std::path::Path::new(&python));
        cmd.arg("-m")
            .arg("voxprint_audiobook_worker")
            .current_dir(&worker_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let mut parts = vec![worker_dir.clone()];
        if let Some(existing) = std::env::var_os("PYTHONPATH").filter(|v| !v.is_empty()) {
            parts.extend(std::env::split_paths(&existing));
        }
        if let Ok(pythonpath) = std::env::join_paths(parts) {
            cmd.env("PYTHONPATH", pythonpath);
        }

        let engine = engine_override
            .map(str::to_string)
            .or_else(|| std::env::var("VXA_ENGINE").ok().filter(|v| !v.is_empty()))
            .unwrap_or_else(|| settings.engine.clone());
        cmd.env("VXA_ENGINE", engine);
        let device = std::env::var("VXA_DEVICE")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| settings.device.clone());
        cmd.env("VXA_DEVICE", device);
        cmd.env("VOXPRINT_HOME", paths::suite_home());
        // The worker reads MP3/M4A recordings through ffmpeg: give it the one we found
        // (on Windows it is often not on PATH).
        let ffmpeg_dir = if cfg!(windows) {
            crate::ffmpeg::find().and_then(|p| p.parent().map(std::path::Path::to_path_buf))
        } else {
            None
        };
        if let Some(dir) = ffmpeg_dir {
            let mut parts = vec![dir];
            if let Some(existing) = std::env::var_os("PATH") {
                parts.extend(std::env::split_paths(&existing));
            }
            if let Ok(joined) = std::env::join_paths(parts) {
                cmd.env("PATH", joined);
            }
        }

        // The worker's scratch files (temp trees, checkpoints) go to the app's
        // cache, which is purged at start, not the system temp folder.
        let scratch = crate::jobs::worker_tmp();
        if std::fs::create_dir_all(&scratch).is_ok() {
            for key in ["TMPDIR", "TEMP", "TMP"] {
                cmd.env(key, &scratch);
            }
        }

        let mdl_tmp = if let Some(path) = paths::mdl_json_path() {
            cmd.env("VXA_MDL_JSON", path);
            None
        } else {
            let tmp = std::env::temp_dir().join(format!("vxa-mdl-{}.json", std::process::id()));
            std::fs::write(&tmp, paths::EMBEDDED_MDL_JSON)
                .map_err(|e| WorkerError::failed(format!("cannot write temp manifest: {e}")))?;
            cmd.env("VXA_MDL_JSON", &tmp);
            Some(tmp)
        };

        let mut child = cmd
            .spawn()
            .map_err(|e| WorkerError::failed(format!("cannot start worker with {python}: {e}")))?;
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");

        let shared = Arc::new(Shared {
            pending: Mutex::new(HashMap::new()),
            child: Mutex::new(child),
            closed: AtomicBool::new(false),
        });

        let (hello_tx, hello_rx) = mpsc::channel::<Result<Hello, WorkerError>>();
        {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || reader_loop(stdout, shared, hello_tx));
        }

        let hello = match hello_rx.recv_timeout(Duration::from_secs(120)) {
            Ok(Ok(hello)) => hello,
            Ok(Err(e)) => {
                kill_shared(&shared);
                return Err(e);
            }
            Err(_) => {
                kill_shared(&shared);
                return Err(WorkerError::failed(
                    "worker did not send hello within 120 s".to_string(),
                ));
            }
        };

        Ok(WorkerClient {
            shared,
            stdin: Mutex::new(stdin),
            next_id: AtomicU64::new(1),
            hello,
            mdl_tmp,
        })
    }

    /// The worker's hello (protocol, engines, devices).
    pub fn hello(&self) -> &Hello {
        &self.hello
    }

    /// Whether the worker's stdout closed (it exited).
    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::SeqCst)
    }

    /// Send one request and wait for its result line. Progress lines for the
    /// request are forwarded to `on_progress`. The returned value is the full
    /// result line when `ok` is true.
    pub fn request(
        &self,
        op: &str,
        params: Value,
        mut on_progress: Option<&mut ProgressFn>,
    ) -> Result<Value, WorkerError> {
        if self.is_closed() {
            return Err(WorkerError::failed("worker is not running"));
        }
        let id = format!("r{}", self.next_id.fetch_add(1, Ordering::SeqCst));
        let (tx, rx) = mpsc::channel();
        self.shared
            .pending
            .lock()
            .map_err(|_| WorkerError::failed("worker state poisoned"))?
            .insert(id.clone(), tx);

        let line = json!({"id": id, "op": op, "params": params});
        let write_result = self
            .stdin
            .lock()
            .map_err(|_| WorkerError::failed("worker state poisoned"))
            .and_then(|mut stdin| {
                writeln!(stdin, "{line}")
                    .and_then(|_| stdin.flush())
                    .map_err(|e| WorkerError::failed(format!("cannot write to worker: {e}")))
            });
        if let Err(e) = write_result {
            self.remove_pending(&id);
            return Err(e);
        }

        let result = loop {
            match rx.recv() {
                Ok(Msg::Progress {
                    stage,
                    fraction,
                    message,
                }) => {
                    if let Some(cb) = on_progress.as_deref_mut() {
                        cb(&stage, fraction, &message);
                    }
                }
                Ok(Msg::Result(v)) => break v,
                Err(_) => {
                    self.remove_pending(&id);
                    return Err(WorkerError::failed("worker closed the connection"));
                }
            }
        };
        self.remove_pending(&id);

        if result.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            Ok(result)
        } else {
            Err(WorkerError {
                code: result
                    .get("code")
                    .and_then(Value::as_i64)
                    .map_or(2, |c| c as i32),
                message: result
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("worker request failed")
                    .to_string(),
            })
        }
    }

    /// Ask the worker to cancel an in-flight request.
    pub fn cancel(&self, target: &str) -> Result<Value, WorkerError> {
        self.request("cancel", json!({"target": target}), None)
    }

    fn remove_pending(&self, id: &str) {
        if let Ok(mut pending) = self.shared.pending.lock() {
            pending.remove(id);
        }
    }
}

impl Drop for WorkerClient {
    fn drop(&mut self) {
        if let Ok(mut stdin) = self.stdin.lock() {
            let _ = writeln!(
                stdin,
                "{}",
                json!({"id": "shutdown", "op": "shutdown", "params": {}})
            );
            let _ = stdin.flush();
        }
        if let Ok(mut child) = self.shared.child.lock() {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) => {
                        if Instant::now() >= deadline {
                            let _ = child.kill();
                            let _ = child.wait();
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Err(_) => break,
                }
            }
        }
        if let Some(tmp) = &self.mdl_tmp {
            let _ = std::fs::remove_file(tmp);
        }
    }
}

/// Python interpreter for the worker.
fn resolve_python(settings: &Settings, worker_dir: &std::path::Path) -> String {
    if !settings.python.is_empty() {
        return settings.python.clone();
    }
    if let Some(env) = std::env::var("VXA_PYTHON").ok().filter(|v| !v.is_empty()) {
        return env;
    }
    if let Some(venv) = paths::venv_program(worker_dir, "python") {
        return venv.to_string_lossy().into_owned();
    }
    if cfg!(windows) { "python" } else { "python3" }.to_string()
}

fn kill_shared(shared: &Shared) {
    if let Ok(mut child) = shared.child.lock() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Parse worker stdout lines and route them to pending requests.
fn reader_loop(
    stdout: std::process::ChildStdout,
    shared: Arc<Shared>,
    hello_tx: mpsc::Sender<Result<Hello, WorkerError>>,
) {
    let mut hello_tx = Some(hello_tx);
    let reader = BufReader::new(stdout);
    for line in reader.lines() {
        let Ok(line) = line else { break };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue; // worker log chatter on stdout; ignore
        };
        let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
        if ty == "hello" {
            let hello = Hello {
                protocol: v.get("protocol").and_then(Value::as_u64).unwrap_or(0) as u32,
                engines: v
                    .get("engines")
                    .and_then(Value::as_array)
                    .map_or_default(|a| {
                        a.iter()
                            .filter_map(|e| e.as_str().map(str::to_string))
                            .collect()
                    }),
                devices: v.get("devices").cloned().unwrap_or(Value::Array(vec![])),
            };
            if let Some(tx) = hello_tx.take() {
                let _ = tx.send(Ok(hello));
            }
            continue;
        }
        let id = v.get("id").and_then(Value::as_str).unwrap_or("");
        if id.is_empty() {
            continue;
        }
        let msg = match ty {
            "progress" => Msg::Progress {
                stage: v
                    .get("stage")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                fraction: v.get("fraction").and_then(Value::as_f64),
                message: v
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            },
            "result" => Msg::Result(v.clone()),
            _ => continue,
        };
        let tx = shared
            .pending
            .lock()
            .ok()
            .and_then(|pending| pending.get(id).cloned());
        if let Some(tx) = tx {
            let _ = tx.send(msg);
        }
    }
    // stdout closed: the worker is gone.
    shared.closed.store(true, Ordering::SeqCst);
    if let Some(tx) = hello_tx.take() {
        let _ = tx.send(Err(WorkerError::failed(
            "worker exited before sending hello".to_string(),
        )));
    }
    if let Ok(mut pending) = shared.pending.lock() {
        pending.clear(); // drop senders so waiting requests error out
    }
}

/// Render a [`WorkerError`] as the library error with the same code.
pub fn to_vxa(e: WorkerError) -> crate::error::VxaError {
    match e.code {
        1 => crate::error::VxaError::usage(e.message),
        3 => crate::error::VxaError::Cancelled,
        _ => crate::error::VxaError::failed(format!("worker: {}", e.message)),
    }
}
