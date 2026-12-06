//! End-to-end tests through the `voxprint-audiobook` binary.
//!
//! Worker-dependent tests use the real Python worker with the mock engine.
//! They set `VXA_WORKER_DIR=<repo>/worker` and `VXA_PYTHON` to the worker
//! venv python when present (else `python3`). When the worker or its mock
//! engine dependencies (numpy, soundfile) are unavailable, those tests skip
//! with a printed reason instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use assert_cmd::Command;
use serde_json::Value;

// ---------- helpers ----------

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn worker_dir() -> PathBuf {
    repo_root().join("worker")
}

fn worker_python() -> String {
    let dir = worker_dir();
    let venv = if cfg!(windows) {
        dir.join(".venv/Scripts/python.exe")
    } else {
        dir.join(".venv/bin/python")
    };
    if venv.is_file() {
        venv.to_string_lossy().into_owned()
    } else if cfg!(windows) {
        "python".to_string()
    } else {
        "python3".to_string()
    }
}

/// True when the worker package and its mock-engine deps are usable.
fn worker_available() -> bool {
    let dir = worker_dir();
    if !dir.join("voxprint_audiobook_worker/__main__.py").is_file() {
        eprintln!("skip: worker package not found at {}", dir.display());
        return false;
    }
    let status = StdCommand::new(worker_python())
        .arg("-c")
        .arg("import numpy, soundfile")
        .env("PYTHONPATH", &dir)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    match status {
        Ok(s) if s.success() => true,
        _ => {
            eprintln!("skip: python mock-engine deps (numpy, soundfile) not importable");
            false
        }
    }
}

/// Isolated environment for one test: temp suite home, config dir and
/// projects root, mock engine, real worker location.
struct TestEnv {
    _home: tempfile::TempDir,
    _config: tempfile::TempDir,
    _projects: tempfile::TempDir,
    home: PathBuf,
    config: PathBuf,
    projects: PathBuf,
    /// Turn the experimental tempo modes on (`VXA_TEMPO_MODES=1`).
    tempo_modes: bool,
}

impl TestEnv {
    fn new() -> TestEnv {
        let home = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        let projects = tempfile::tempdir().unwrap();
        TestEnv {
            home: home.path().to_path_buf(),
            config: config.path().to_path_buf(),
            projects: projects.path().to_path_buf(),
            tempo_modes: false,
            _home: home,
            _config: config,
            _projects: projects,
        }
    }

    fn command(&self) -> Command {
        let mut cmd = Command::cargo_bin("voxprint-audiobook").unwrap();
        cmd.env("VOXPRINT_HOME", &self.home)
            .env("VXA_CONFIG_DIR", &self.config)
            .env("VXA_PROJECTS_DIR", &self.projects)
            .env("VXA_ENGINE", "mock")
            .env("VXA_WORKER_DIR", worker_dir())
            .env("VXA_PYTHON", worker_python())
            .env_remove("VXA_MDL")
            .env_remove("VOXPRINT_MODELS_DIR")
            .env_remove("VXA_CACHE_DIR")
            .env_remove("VXA_VOICES_DIR")
            .env_remove("VXA_MDL_JSON")
            .env_remove("VXA_APP_DIR")
            .env_remove("VXA_DEVICE");
        if self.tempo_modes {
            cmd.env("VXA_TEMPO_MODES", "1");
        } else {
            cmd.env_remove("VXA_TEMPO_MODES");
        }
        cmd
    }

    fn project_dir(&self, name: &str) -> PathBuf {
        self.projects.join(name)
    }
}

/// Run expecting success; returns the single result JSON line.
fn run_ok(env: &TestEnv, args: &[&str]) -> Value {
    let output = env
        .command()
        .args(args)
        .assert()
        .success()
        .get_output()
        .clone();
    let result = result_line(&output);
    assert_eq!(result["ok"], Value::Bool(true), "result not ok: {result}");
    assert_eq!(result["code"], Value::from(0), "bad code: {result}");
    result
}

/// Run expecting a specific non-zero exit code; returns the result line.
fn run_fail(env: &TestEnv, args: &[&str], code: i32) -> Value {
    let output = env
        .command()
        .args(args)
        .assert()
        .code(code)
        .get_output()
        .clone();
    let result = result_line(&output);
    assert_eq!(
        result["ok"],
        Value::Bool(false),
        "expected failure: {result}"
    );
    assert_eq!(result["code"], Value::from(code), "bad code: {result}");
    result
}

/// Parse the single `{"type":"result",...}` line; asserts there is exactly one.
fn result_line(output: &std::process::Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("utf-8 stdout");
    let results: Vec<&str> = stdout
        .lines()
        .filter(|line| {
            line.contains("\"type\":\"result\"") || line.contains("\"type\": \"result\"")
        })
        .collect();
    assert_eq!(
        results.len(),
        1,
        "expected exactly one result line, got:\n{stdout}"
    );
    serde_json::from_str(results[0]).expect("result line is JSON")
}

/// Create a project with a 3-chapter Russian txt imported and split.
fn make_project(env: &TestEnv, name: &str) -> PathBuf {
    let dir = env.project_dir(name);
    let dir_str = dir.to_string_lossy().into_owned();
    run_ok(
        env,
        &[
            "--json",
            "project",
            "create",
            &dir_str,
            "--title",
            "Тест",
            "--language",
            "ru",
        ],
    );
    let source = env.projects.join(format!("{name}.txt"));
    std::fs::write(
        &source,
        "Глава 1\nЭто первая глава книги. Она совсем не длинная. Но голос читает её вслух.\n\n\
         Глава 2\nВторая глава начинается здесь. В ней тоже есть несколько предложений. Каждое звучит по очереди.\n\n\
         Глава 3\nТретья глава завершает книгу. Финальное предложение звучит торжественно.",
    )
    .unwrap();
    let source_str = source.to_string_lossy().into_owned();
    run_ok(
        env,
        &[
            "--json",
            "--project",
            &dir_str,
            "text",
            "import",
            &source_str,
        ],
    );
    run_ok(env, &["--json", "--project", &dir_str, "chapters", "split"]);
    dir
}

/// Duration of a WAV or FLAC file.
fn wav_seconds(path: &Path) -> f64 {
    vxa_core::audio::wav_seconds(path).expect("valid wav or flac")
}

// ---------- worker-independent tests ----------

#[test]
fn the_book_language_follows_the_imported_text() {
    let env = TestEnv::new();
    let dir = env.project_dir("lang");
    let dir_str = dir.to_string_lossy().into_owned();
    // A new book gets the default (ru); an English text turns it into en.
    let created = run_ok(&env, &["--json", "project", "create", &dir_str]);
    assert_eq!(created["language"], "ru");
    let source = env.projects.join("english.txt");
    std::fs::write(
        &source,
        "Good news from the world of technology: the bulletin for today. Computers keep getting smaller.",
    )
    .unwrap();
    let source_str = source.to_string_lossy().into_owned();
    let imported = run_ok(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "text",
            "import",
            &source_str,
        ],
    );
    assert_eq!(imported["language"], "en");
    let shown = run_ok(&env, &["--json", "--project", &dir_str, "project", "show"]);
    assert_eq!(shown["language"], "en");

    // Russian text keeps (or sets) ru, even when the book said en.
    let ru_dir = env.project_dir("lang-ru");
    let ru_str = ru_dir.to_string_lossy().into_owned();
    run_ok(
        &env,
        &["--json", "project", "create", &ru_str, "--language", "en"],
    );
    let ru_source = env.projects.join("russian.txt");
    std::fs::write(
        &ru_source,
        "Хорошие новости из мира технологий: выпуск на сегодня. Компьютеры становятся всё меньше.",
    )
    .unwrap();
    let ru_source_str = ru_source.to_string_lossy().into_owned();
    let imported = run_ok(
        &env,
        &[
            "--json",
            "--project",
            &ru_str,
            "text",
            "import",
            &ru_source_str,
        ],
    );
    assert_eq!(imported["language"], "ru");
}

#[test]
fn project_create_import_split_list() {
    let env = TestEnv::new();
    let dir = make_project(&env, "book");
    let dir_str = dir.to_string_lossy().into_owned();

    let shown = run_ok(&env, &["--json", "--project", &dir_str, "project", "show"]);
    assert_eq!(shown["title"], "Тест");
    assert_eq!(shown["language"], "ru");
    assert_eq!(shown["chapters_count"], Value::from(3));

    let list = run_ok(&env, &["--json", "--project", &dir_str, "chapters", "list"]);
    let chapters = list["chapters"].as_array().unwrap();
    assert_eq!(chapters.len(), 3);
    assert_eq!(chapters[0]["title"], "Глава 1");
    assert_eq!(chapters[1]["title"], "Глава 2");
    assert_eq!(chapters[2]["title"], "Глава 3");

    // Creating over an existing project fails with code 2.
    run_fail(&env, &["--json", "project", "create", &dir_str], 2);
}

#[test]
fn voice_list_catalog() {
    let env = TestEnv::new();
    let result = run_ok(&env, &["--json", "voice", "list"]);
    let voices = result["voices"].as_array().unwrap();
    assert_eq!(voices.len(), 12);
    for voice in voices {
        assert_eq!(voice["license"], "CC0-1.0");
        assert!(voice["licence_tag"].is_null());
    }

    let ready = run_ok(&env, &["--json", "voice", "list", "--ready"]);
    let ready = ready["voices"].as_array().unwrap();
    assert_eq!(ready.len(), 12);
    assert!(
        ready
            .iter()
            .all(|v| ["calm", "medium", "brisk"].contains(&v["pace"].as_str().unwrap_or("")))
    );
    let male = ready.iter().filter(|v| v["gender"] == "male").count();
    let female = ready.iter().filter(|v| v["gender"] == "female").count();
    assert_eq!((male, female), (6, 6));

    let men = run_ok(&env, &["--json", "voice", "list", "--gender", "male"]);
    assert_eq!(men["voices"].as_array().unwrap().len(), 6);
}

#[test]
fn settings_roundtrip_and_validation() {
    let env = TestEnv::new();
    run_ok(&env, &["--json", "settings", "set", "engine", "mock"]);
    let got = run_ok(&env, &["--json", "settings", "get", "engine"]);
    assert_eq!(got["value"], "mock");

    let list = run_ok(&env, &["--json", "settings", "list"]);
    assert_eq!(list["settings"]["engine"], "mock");
    assert_eq!(list["settings"]["gpu_backend"], "cuda");
    assert_eq!(list["settings"]["preset"], "balanced");

    // Unknown key -> usage error (exit 1) with a JSON result line.
    run_fail(&env, &["--json", "settings", "set", "bogus", "1"], 1);
    run_fail(&env, &["--json", "settings", "get", "bogus"], 1);
    // Bad value -> usage error.
    run_fail(
        &env,
        &["--json", "settings", "set", "gpu_backend", "metal"],
        1,
    );
    run_fail(
        &env,
        &["--json", "settings", "set", "advanced.temperature", "hot"],
        1,
    );

    // Advanced overrides stick.
    run_ok(&env, &["--json", "settings", "set", "advanced.top_k", "30"]);
    let got = run_ok(&env, &["--json", "settings", "get", "advanced.top_k"]);
    assert_eq!(got["value"], "30");
}

#[test]
fn presets_list_and_show() {
    let env = TestEnv::new();
    let list = run_ok(&env, &["--json", "preset", "list"]);
    let presets = list["presets"].as_array().unwrap();
    assert_eq!(presets.len(), 3);
    let names: Vec<&str> = presets
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["fast", "balanced", "best"]);

    let best = run_ok(&env, &["--json", "preset", "show", "best"]);
    assert_eq!(best["values"]["temperature"], Value::from(0.7));
    assert_eq!(best["values"]["top_p"], Value::from(0.8));
    assert_eq!(best["values"]["top_k"], Value::from(30));
    assert_eq!(best["values"]["repetition_penalty"], Value::from(1.1));
    assert_eq!(best["values"]["max_new_tokens"], Value::from(2048));
    assert_eq!(best["values"]["chunk_chars"], Value::from(300));
    assert_eq!(best["values"]["model_size"], "1.7B");

    run_fail(&env, &["--json", "preset", "show", "ultra"], 1);
}

#[test]
fn models_list_needs_and_download_plan() {
    let env = TestEnv::new();
    let list = run_ok(&env, &["--json", "model", "list"]);
    let models = list["models"].as_array().unwrap();
    // 19 everywhere, plus the Windows-only ffmpeg download.
    assert_eq!(models.len(), if cfg!(windows) { 20 } else { 19 });
    let base = models
        .iter()
        .find(|m| m["id"] == "qwen3-tts-1.7b-base")
        .unwrap();
    assert_eq!(base["license"], "Apache-2.0");
    assert_eq!(base["state"], "missing"); // empty suite home
    let gemma = models
        .iter()
        .find(|m| m["id"] == "gemma-4-12b-it-abliterated-q4")
        .unwrap();
    assert!(gemma["licence_tag"].is_null());

    let needs = run_ok(
        &env,
        &["--json", "model", "needs", "--feature", "narrate:seremet"],
    );
    let parts = needs["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0]["id"], "qwen3-tts-1.7b-base");
    assert_eq!(parts[1]["id"], "voice-seremet");
    assert!(needs["total_bytes"].as_u64().unwrap() > 0);

    // Without --yes: plan only, confirmed false, nothing is spawned.
    let plan = run_ok(&env, &["--json", "model", "download", "voice-seremet"]);
    assert_eq!(plan["confirmed"], Value::Bool(false));
    assert_eq!(plan["plan"].as_array().unwrap().len(), 1);
    assert_eq!(plan["plan"][0]["license"], "CC0-1.0");

    run_fail(&env, &["--json", "model", "needs", "--feature", "warp"], 1);
    run_fail(&env, &["--json", "model", "download", "no-such-model"], 1);
}

#[test]
fn training_config_and_real_start_on_empty_dataset() {
    let env = TestEnv::new();
    let dir = env.project_dir("train");
    let dir_str = dir.to_string_lossy().into_owned();
    run_ok(&env, &["--json", "project", "create", &dir_str]);

    let dataset = env.projects.join("dataset");
    std::fs::create_dir_all(&dataset).unwrap();
    let dataset_str = dataset.to_string_lossy().into_owned();

    let cfg = run_ok(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "training",
            "config",
            "--dataset",
            &dataset_str,
            "--voice-name",
            "test-voice",
            "--rank",
            "16",
            "--epochs",
            "3",
        ],
    );
    assert_eq!(cfg["voice_name"], "test-voice");
    assert_eq!(cfg["rank"], Value::from(16));
    assert_eq!(cfg["epochs"], Value::from(3));
    assert_eq!(cfg["base_model_id"], "qwen3-tts-1.7b-base");
    assert!(dir.join("training.json").is_file());

    // Status before any start: "none".
    let status = run_ok(
        &env,
        &["--json", "--project", &dir_str, "training", "status"],
    );
    assert_eq!(status["state"], "none");

    // A real start on an empty dataset fails with code 2 and status "failed".
    let failed = run_fail(
        &env,
        &["--json", "--project", &dir_str, "training", "start"],
        2,
    );
    let message = failed["message"].as_str().unwrap();
    assert!(
        message.contains("clips") || message.contains("CUDA"),
        "{message}"
    );
    let status = run_ok(
        &env,
        &["--json", "--project", &dir_str, "training", "status"],
    );
    assert_eq!(status["state"], "failed");

    // Out-of-range values are usage errors.
    run_fail(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "training",
            "config",
            "--dataset",
            &dataset_str,
            "--rank",
            "0",
        ],
        1,
    );
    // Missing dataset dir is a usage error.
    run_fail(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "training",
            "config",
            "--dataset",
            "/nonexistent-dataset",
        ],
        1,
    );
}

#[test]
fn unknown_subcommand_exits_1_with_json_result() {
    let env = TestEnv::new();
    let output = env
        .command()
        .args(["--json", "frobnicate"])
        .assert()
        .code(1)
        .get_output()
        .clone();
    let result = result_line(&output);
    assert_eq!(result["ok"], Value::Bool(false));
    assert_eq!(result["code"], Value::from(1));
    assert!(result["message"].as_str().unwrap().contains("frobnicate"));
}

#[test]
fn fb2_import_and_split() {
    let env = TestEnv::new();
    let dir = env.project_dir("fb2book");
    let dir_str = dir.to_string_lossy().into_owned();
    run_ok(&env, &["--json", "project", "create", &dir_str]);

    let fb2 = env.projects.join("book.fb2");
    std::fs::write(
        &fb2,
        r#"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0">
  <description><title-info><book-title>FB2 Книга</book-title></title-info></description>
  <body>
    <section><title><p>Начало</p></title><p>Первый раздел книги.</p></section>
    <section><title><p>Продолжение</p></title><p>Второй раздел книги.</p></section>
  </body>
</FictionBook>"#,
    )
    .unwrap();
    let fb2_str = fb2.to_string_lossy().into_owned();
    let imported = run_ok(
        &env,
        &["--json", "--project", &dir_str, "text", "import", &fb2_str],
    );
    assert_eq!(imported["hints"], Value::from(2));

    // Book title from the FB2 description replaces the default title.
    let shown = run_ok(&env, &["--json", "--project", &dir_str, "project", "show"]);
    assert_eq!(shown["title"], "FB2 Книга");

    let split = run_ok(
        &env,
        &["--json", "--project", &dir_str, "chapters", "split"],
    );
    assert_eq!(split["chapters"], Value::from(2));
    let list = run_ok(&env, &["--json", "--project", &dir_str, "chapters", "list"]);
    let chapters = list["chapters"].as_array().unwrap();
    assert_eq!(chapters[0]["title"], "Начало");
    assert_eq!(chapters[1]["title"], "Продолжение");
}

#[test]
fn epub_import_and_split() {
    let env = TestEnv::new();
    let dir = env.project_dir("epubbook");
    let dir_str = dir.to_string_lossy().into_owned();
    run_ok(&env, &["--json", "project", "create", &dir_str]);

    let epub = env.projects.join("book.epub");
    std::fs::write(&epub, build_epub()).unwrap();
    let epub_str = epub.to_string_lossy().into_owned();
    let imported = run_ok(
        &env,
        &["--json", "--project", &dir_str, "text", "import", &epub_str],
    );
    assert_eq!(imported["hints"], Value::from(2));

    let split = run_ok(
        &env,
        &["--json", "--project", &dir_str, "chapters", "split"],
    );
    assert_eq!(split["chapters"], Value::from(2));
    let list = run_ok(&env, &["--json", "--project", &dir_str, "chapters", "list"]);
    let chapters = list["chapters"].as_array().unwrap();
    assert_eq!(chapters[0]["title"], "Раздел один");
    assert_eq!(chapters[1]["title"], "Раздел два");
}

/// Build a tiny two-chapter EPUB in memory.
fn build_epub() -> Vec<u8> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let files: &[(&str, &str)] = &[
            (
                "META-INF/container.xml",
                r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#,
            ),
            (
                "OEBPS/content.opf",
                r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>EPUB Книга</dc:title></metadata>
  <manifest>
    <item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="ch2.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>"#,
            ),
            (
                "OEBPS/ch1.xhtml",
                r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Один</title></head>
<body><h1>Раздел один</h1><p>Текст первого раздела.</p></body></html>"#,
            ),
            (
                "OEBPS/ch2.xhtml",
                r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Два</title></head>
<body><h1>Раздел два</h1><p>Текст второго раздела.</p></body></html>"#,
            ),
        ];
        for (name, body) in files {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn actions_cover_every_subcommand() {
    use clap::CommandFactory;

    // Every leaf subcommand of the clap tree, as a space-joined path.
    fn walk(cmd: &clap::Command, prefix: &str, out: &mut Vec<String>) {
        for sub in cmd.get_subcommands() {
            let path = if prefix.is_empty() {
                sub.get_name().to_string()
            } else {
                format!("{prefix} {}", sub.get_name())
            };
            if sub.get_subcommands().next().is_some() {
                walk(sub, &path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut cli_paths = Vec::new();
    walk(&vxa_cli::Cli::command(), "", &mut cli_paths);
    cli_paths.sort();
    cli_paths.dedup();

    let env = TestEnv::new();
    let result = run_ok(&env, &["--json", "actions"]);
    let mut registry_paths: Vec<String> = result["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["cli"].as_str().unwrap().to_string())
        .collect();
    registry_paths.sort();

    assert_eq!(
        cli_paths, registry_paths,
        "REGISTRY and clap subcommands diverge"
    );
    assert_eq!(registry_paths.len(), 38);
}

#[test]
fn russian_model_is_an_optional_download() {
    let env = TestEnv::new();
    // The base model is already on disk: its shared files are not counted again.
    fake_install(&env, &["qwen3-tts-1.7b-base"]);
    let list = run_ok(&env, &["--json", "model", "list"]);
    let models = list["models"].as_array().unwrap();
    let find = |id: &str| models.iter().find(|m| m["id"] == id).unwrap();
    let ru = find("qwen3-tts-1.7b-ru-stress");
    assert_eq!(ru["on_demand"], Value::Bool(true));
    assert_eq!(ru["license"], "Apache-2.0");
    assert_ne!(ru["state"], "installed");
    // Files the base model already brought are not downloaded twice.
    assert!(ru["missing_bytes"].as_u64().unwrap() < ru["size"].as_u64().unwrap());
    assert_eq!(find("ruaccent-turbo2")["license"], "MIT");

    // `russian` lists exactly the two optional parts; the default plan does not.
    let needs = run_ok(&env, &["--json", "model", "needs", "--feature", "russian"]);
    let ids: Vec<&str> = needs["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["qwen3-tts-1.7b-ru-stress", "ruaccent-turbo2"]);
    let all = run_ok(
        &env,
        &["--json", "model", "needs", "--feature", "all-ready-voices"],
    );
    assert!(
        !all["parts"].to_string().contains("ru-stress"),
        "the default plan must not include the Russian model"
    );
    // A combined plan lists every model once.
    let both = run_ok(
        &env,
        &[
            "--json",
            "model",
            "needs",
            "--feature",
            "all-ready-voices+russian",
        ],
    );
    assert!(both["parts"].to_string().contains("ru-stress"));
    assert!(both["parts"].to_string().contains("voice-seremet"));

    // The installer fetches it only when asked.
    let script = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install-linux.sh"),
    )
    .unwrap();
    assert!(script.contains("--ru-model"));
    assert!(
        script.contains("ru_model=0"),
        "the Russian model defaults to off"
    );

    // The download hint names the command.
    let dir = make_project_only(&env, "hint");
    let dir_str = dir.to_string_lossy().into_owned();
    let shown = run_ok(&env, &["--json", "--project", &dir_str, "project", "model"]);
    assert_eq!(shown["ru_installed"], Value::Bool(false));
}

#[test]
fn stress_dictionary_and_book_model_choice() {
    let env = TestEnv::new();
    let dir = make_project_only(&env, "stress");
    let d = dir.to_string_lossy().into_owned();
    let run = |args: &[&str]| {
        let mut full = vec!["--json", "--project", d.as_str()];
        full.extend_from_slice(args);
        run_ok(&env, &full)
    };

    assert_eq!(run(&["stress", "list"])["count"], Value::from(0));
    let set = run(&["stress", "set", "Замок", "замОк"]);
    assert_eq!(set["word"], "замок");
    assert_eq!(set["stressed"], "замо\u{301}к");
    run(&["stress", "set", "замка", "замк+а"]);
    let listed = run(&["stress", "list"]);
    assert_eq!(listed["count"], Value::from(2));
    assert_eq!(listed["words"]["замка"], "замка\u{301}");
    assert!(dir.join("stress.json").is_file());

    // Bad input is a usage error.
    run_fail(
        &env,
        &["--json", "--project", &d, "stress", "set", "замок", "замок"],
        1,
    );
    run_fail(
        &env,
        &["--json", "--project", &d, "stress", "remove", "нет"],
        1,
    );

    // The automatic pass runs on the worker (mock accentuator here); the
    // dictionary form comes through untouched.
    if worker_available() {
        let preview = run(&["stress", "preview", "Добрый замок стоял."]);
        let text = preview["text"].as_str().unwrap();
        assert!(text.contains("замо\u{301}к"), "{text}");
        assert!(text.contains("До\u{301}брый"), "{text}");
        // `--text` works too, and exactly one of the two is needed.
        let flagged = run(&["stress", "preview", "--text", "Добрый замок стоял."]);
        assert_eq!(flagged["text"], preview["text"]);
    }

    run(&["stress", "remove", "замка"]);
    assert_eq!(run(&["stress", "list"])["count"], Value::from(1));

    // The book's own model choice.
    let model = run(&["project", "model", "base"]);
    assert_eq!(model["choice"], "base");
    assert_eq!(model["model"], "qwen3-tts-1.7b-base");
    let back = run(&["project", "model", "inherit"]);
    assert!(back["choice"].is_null());
    run(&["project", "model", "--no-ask"]);
    let shown = run(&["project", "show"]);
    assert_eq!(shown["ru_offer_declined"], Value::Bool(true));
    run(&["project", "model", "--ask"]);
    // `ru` without the model installed fails with the download command.
    run(&["project", "model", "ru"]);
    let failed = run_fail(
        &env,
        &[
            "--json",
            "--project",
            &d,
            "narrate",
            "sample",
            "--voice",
            "seremet",
            "--text",
            "Привет.",
            "--out",
            "/tmp/x.wav",
            "--model",
            "ru",
        ],
        2,
    );
    assert!(
        failed["message"]
            .as_str()
            .unwrap()
            .contains("model download")
    );
}

/// A project without chapters (language ru).
fn make_project_only(env: &TestEnv, name: &str) -> PathBuf {
    let dir = env.project_dir(name);
    let dir_str = dir.to_string_lossy().into_owned();
    run_ok(
        env,
        &[
            "--json",
            "project",
            "create",
            &dir_str,
            "--title",
            "Тест",
            "--language",
            "ru",
        ],
    );
    dir
}

// ---------- worker-dependent tests (mock engine) ----------

#[test]
fn narrate_chapter_book_and_export() {
    if !worker_available() {
        return;
    }
    let env = TestEnv::new();
    let dir = make_project(&env, "book");
    let dir_str = dir.to_string_lossy().into_owned();

    let picked = run_ok(
        &env,
        &["--json", "--project", &dir_str, "voice", "pick", "seremet"],
    );
    assert_eq!(picked["voice"], "seremet");
    let shown = run_ok(&env, &["--json", "--project", &dir_str, "project", "show"]);
    assert_eq!(shown["voice"], "seremet");

    // narrate sample: one synthesize call.
    let sample = env.projects.join("sample.wav");
    let sample_str = sample.to_string_lossy().into_owned();
    let sample_result = run_ok(
        &env,
        &[
            "--json",
            "narrate",
            "sample",
            "--voice",
            "seremet",
            "--text",
            "Короткая проверка голоса.",
            "--out",
            &sample_str,
        ],
    );
    assert!(sample.is_file());
    assert!(sample_result["seconds"].as_f64().unwrap() > 0.0);
    assert!(wav_seconds(&sample) > 0.0);
    assert_eq!(sample_result["chunks"], Value::from(1));
    // The text language comes from the text, not from the (Russian) voice.
    assert_eq!(sample_result["language"], "ru");
    // The file name picks the format: .wav is a WAV, .flac is a real FLAC, and both read back.
    let magic = |p: &Path| std::fs::read(p).unwrap()[..4].to_vec();
    assert_eq!(magic(&sample), b"RIFF");
    let flac_sample = env.projects.join("sample.flac");
    let flac_str = flac_sample.to_string_lossy().into_owned();
    let flac_result = run_ok(
        &env,
        &[
            "--json",
            "narrate",
            "sample",
            "--voice",
            "seremet",
            "--text",
            "Короткая проверка голоса.",
            "--out",
            &flac_str,
        ],
    );
    assert_eq!(magic(&flac_sample), b"fLaC");
    assert!(flac_result["seconds"].as_f64().unwrap() > 0.0);
    assert!((wav_seconds(&flac_sample) - wav_seconds(&sample)).abs() < 0.05);
    let english = env.projects.join("english.wav");
    let english_result = run_ok(
        &env,
        &[
            "--json",
            "narrate",
            "sample",
            "--voice",
            "seremet",
            "--text",
            "Good news from the world of technology: the bulletin for today.",
            "--out",
            &english.to_string_lossy(),
        ],
    );
    assert_eq!(
        english_result["language"], "en",
        "seremet is a ru voice, the text is English"
    );
    // An explicit --language wins over detection.
    let forced = env.projects.join("forced.wav");
    let forced_result = run_ok(
        &env,
        &[
            "--json",
            "narrate",
            "sample",
            "--voice",
            "seremet",
            "--text",
            "Good news from the world of technology: the bulletin for today.",
            "--language",
            "ru",
            "--out",
            &forced.to_string_lossy(),
        ],
    );
    assert_eq!(forced_result["language"], "ru");
    assert!(
        sample_result["seed"].is_u64(),
        "the result shows the seed used"
    );

    // A sample uses the chapter's chunking and pauses, and a fixed seed is reported back.
    run_ok(&env, &["--json", "settings", "set", "seed", "777"]);
    run_ok(
        &env,
        &["--json", "settings", "set", "advanced.chunk_chars", "30"],
    );
    let two = env.projects.join("two.wav");
    let two_result = run_ok(
        &env,
        &[
            "--json",
            "narrate",
            "sample",
            "--voice",
            "seremet",
            "--text",
            "Короткая проверка голоса. Ещё одна короткая фраза здесь.",
            "--out",
            &two.to_string_lossy(),
        ],
    );
    assert_eq!(two_result["chunks"], Value::from(2));
    assert_eq!(two_result["seed"], Value::from(777));
    assert!(wav_seconds(&two) > wav_seconds(&sample));
    run_ok(
        &env,
        &["--json", "settings", "set", "advanced.chunk_chars", ""],
    );
    run_ok(&env, &["--json", "settings", "set", "seed", "random"]);

    // narrate chapter 1 -> valid wav.
    let ch1 = run_ok(
        &env,
        &["--json", "--project", &dir_str, "narrate", "chapter", "1"],
    );
    let ch1_out = PathBuf::from(ch1["out"].as_str().unwrap());
    assert!(ch1_out.is_file());
    let ch1_seconds = wav_seconds(&ch1_out);
    assert!(ch1_seconds > 0.0, "chapter 1 wav has no audio");
    assert!(ch1["chunks"].as_u64().unwrap() >= 1);

    // Temp hygiene: a finished chapter leaves no chunk files behind, neither
    // in the project nor in the app's job cache.
    assert!(!dir.join("audio").join("chunks").exists());
    let jobs = env
        .home
        .join("cache")
        .join("audiobook-builder")
        .join("jobs");
    let leftover = std::fs::read_dir(&jobs).map_or(0, std::iter::Iterator::count);
    assert_eq!(leftover, 0, "chunk cache of a finished chapter was kept");

    // narrate book -> every chapter has audio.
    let book = run_ok(&env, &["--json", "--project", &dir_str, "narrate", "book"]);
    assert_eq!(book["chapters"], Value::from(3));
    for n in 1..=3 {
        // Working chapters are lossless FLAC, never WAV.
        assert!(dir.join(format!("audio/chapter-{n:03}.flac")).is_file());
        assert!(!dir.join(format!("audio/chapter-{n:03}.wav")).exists());
    }
    assert!(ch1_out.extension().is_some_and(|e| e == "flac"));

    // export flac with --keep-audio: encoded natively, the working files stay.
    let flac_out = env.projects.join("audiobook.flac");
    let flac_str = flac_out.to_string_lossy().into_owned();
    let flac = run_ok(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "export",
            "--format",
            "flac",
            "--out",
            &flac_str,
            "--keep-audio",
        ],
    );
    assert_eq!(flac["working_removed"], Value::from(0));
    assert_eq!(&std::fs::read(&flac_out).unwrap()[..4], b"fLaC");
    assert!(dir.join("audio/chapter-001.flac").is_file());
    let flac_total = wav_seconds(&flac_out);
    assert!(flac_total > ch1_seconds);

    // export wav -> valid, longer than chapter 1; the working audio is then
    // deleted and the chapters show as exported.
    let out = env.projects.join("audiobook.wav");
    let out_str = out.to_string_lossy().into_owned();
    let exported = run_ok(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "export",
            "--format",
            "wav",
            "--out",
            &out_str,
        ],
    );
    assert_eq!(exported["format"], "wav");
    let total = wav_seconds(&out);
    assert!(
        total > ch1_seconds,
        "export {total} not longer than chapter 1 {ch1_seconds}"
    );
    assert!(total > 1.0);
    assert!(
        (total - flac_total).abs() < 0.01,
        "wav {total} and flac {flac_total} differ"
    );
    assert_eq!(exported["working_removed"], Value::from(3));
    for n in 1..=3 {
        assert!(!dir.join(format!("audio/chapter-{n:03}.flac")).exists());
    }
    let listed = run_ok(&env, &["--json", "--project", &dir_str, "chapters", "list"]);
    for chapter in listed["chapters"].as_array().unwrap() {
        assert!(chapter["audio"].is_null());
        assert_eq!(chapter["exported"], Value::from(true));
    }
    // Exporting again needs the chapters narrated again, and says so.
    let again = run_fail(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "export",
            "--format",
            "wav",
            "--out",
            &out_str,
        ],
        2,
    );
    assert!(
        again.to_string().contains("narrate it again"),
        "unclear message: {again}"
    );
}

#[test]
fn training_dry_run_with_worker() {
    if !worker_available() {
        return;
    }
    let env = TestEnv::new();
    let dir = env.project_dir("train");
    let dir_str = dir.to_string_lossy().into_owned();
    run_ok(&env, &["--json", "project", "create", &dir_str]);

    // Dataset: two tiny wav clips with transcripts.
    let dataset = env.projects.join("dataset");
    std::fs::create_dir_all(&dataset).unwrap();
    for name in ["clip1", "clip2"] {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 24000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer =
            hound::WavWriter::create(dataset.join(format!("{name}.wav")), spec).unwrap();
        for i in 0..2400 {
            writer.write_sample((i % 100) as i16).unwrap();
        }
        writer.finalize().unwrap();
        std::fs::write(dataset.join(format!("{name}.txt")), "текст клипа").unwrap();
    }
    let dataset_str = dataset.to_string_lossy().into_owned();

    run_ok(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "training",
            "config",
            "--dataset",
            &dataset_str,
            "--voice-name",
            "dry-voice",
        ],
    );
    let started = run_ok(
        &env,
        &[
            "--json",
            "--project",
            &dir_str,
            "training",
            "start",
            "--dry-run",
        ],
    );
    assert_eq!(started["state"], "dry-run-ok");
    assert_eq!(started["plan"]["clips"], Value::from(2));

    let status = run_ok(
        &env,
        &["--json", "--project", &dir_str, "training", "status"],
    );
    assert_eq!(status["state"], "dry-run-ok");
    assert!(dir.join("training-status.json").is_file());
}

#[test]
fn worker_status_reports_hello_and_devices() {
    if !worker_available() {
        return;
    }
    let env = TestEnv::new();
    let result = run_ok(&env, &["--json", "worker", "status"]);
    assert_eq!(result["protocol"], Value::from(1));
    let engines = result["engines"].as_array().unwrap();
    assert!(engines.iter().any(|e| e == "mock"));
    assert!(!result["devices"].is_null());
}

#[test]
fn relative_project_and_output_paths_reach_the_worker() {
    if !worker_available() {
        return;
    }
    let env = TestEnv::new();
    let cwd = env.projects.clone();
    let run_in = |args: &[&str]| -> Value {
        let output = env
            .command()
            .current_dir(&cwd)
            .args(args)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let text = String::from_utf8(output).unwrap();
        serde_json::from_str(text.lines().last().unwrap()).unwrap()
    };
    run_in(&["--json", "project", "create", "rel", "--title", "Rel"]);
    std::fs::write(cwd.join("rel.txt"), "Глава 1\nКороткий текст.\n").unwrap();
    run_in(&["--json", "--project", "rel", "text", "import", "rel.txt"]);
    run_in(&["--json", "--project", "rel", "chapters", "split"]);
    run_in(&["--json", "--project", "rel", "voice", "pick", "ponomarenko"]);
    let narrated = run_in(&["--json", "--project", "rel", "narrate", "chapter", "1"]);
    assert_eq!(narrated["ok"], true);
    assert!(cwd.join("rel/audio/chapter-001.flac").is_file());
    let sample = run_in(&[
        "--json",
        "narrate",
        "sample",
        "--voice",
        "ponomarenko",
        "--text",
        "Да.",
        "--out",
        "s.wav",
    ]);
    assert_eq!(sample["ok"], true);
    assert!(cwd.join("s.wav").is_file());
}

/// A minimal voice package zip with the files the engine reads.
fn write_voice_package(path: &std::path::Path, name: &str) {
    use std::io::Write as _;
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for member in [
        "adapter_model.safetensors",
        "adapter_config.json",
        "ref_sample.wav",
        "training_meta.json",
        "speaker_centroid.safetensors",
    ] {
        zip.start_file(format!("v/{member}"), options).unwrap();
        zip.write_all(b"x").unwrap();
    }
    zip.start_file("v/voice.json", options).unwrap();
    let meta = serde_json::json!({"name": name, "gender": "female", "license": "CC0-1.0", "language": "ru"});
    zip.write_all(meta.to_string().as_bytes()).unwrap();
    zip.finish().unwrap();
}

#[test]
fn voice_import_and_remove_round_trip() {
    let env = TestEnv::new();
    let package = env.projects.join("ada.zip");
    std::fs::create_dir_all(&env.projects).unwrap();
    write_voice_package(&package, "Ada");
    let package_str = package.to_string_lossy().into_owned();

    let added = run_ok(&env, &["--json", "voice", "import", &package_str]);
    assert_eq!(added["id"], "ada");
    assert_eq!(added["license"], "CC0-1.0");
    let stored = PathBuf::from(added["package"].as_str().unwrap());
    assert!(stored.is_file());
    assert!(
        stored.starts_with(&env.home),
        "imported package lives in the suite data folder"
    );
    assert!(
        !package.exists(),
        "the user's file is moved into the voices folder, not copied"
    );

    let listed = run_ok(&env, &["--json", "voice", "list"]);
    assert!(
        listed["voices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == "ada")
    );

    // Same name again is refused, and the refused file stays where it is.
    write_voice_package(&package, "Ada");
    run_fail(&env, &["--json", "voice", "import", &package_str], 1);
    assert!(package.is_file(), "a refused import leaves the file alone");

    let removed = run_ok(&env, &["--json", "voice", "remove", "ada"]);
    assert_eq!(removed["kind"], "added");
    assert!(!stored.exists());
    let listed = run_ok(&env, &["--json", "voice", "list"]);
    assert!(
        !listed["voices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == "ada")
    );
}

#[test]
fn voice_import_keep_source_copies() {
    let env = TestEnv::new();
    let package = env.projects.join("bea.zip");
    std::fs::create_dir_all(&env.projects).unwrap();
    write_voice_package(&package, "Bea");
    let added = run_ok(
        &env,
        &[
            "--json",
            "voice",
            "import",
            "--keep-source",
            &package.to_string_lossy(),
        ],
    );
    assert!(PathBuf::from(added["package"].as_str().unwrap()).is_file());
    assert!(package.is_file(), "--keep-source leaves the original");
}

#[test]
fn set_models_dir_moves_the_downloaded_files() {
    let env = TestEnv::new();
    let shown = run_ok(&env, &["--json", "storage", "show"]);
    let old = PathBuf::from(
        shown["locations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == "models")
            .unwrap()["path"]
            .as_str()
            .unwrap(),
    );
    std::fs::create_dir_all(old.join("blobs")).unwrap();
    std::fs::write(old.join("blobs/abc"), b"model bytes").unwrap();
    let new = env.projects.join("models-elsewhere");
    let moved = run_ok(
        &env,
        &[
            "--json",
            "storage",
            "set-models-dir",
            &new.to_string_lossy(),
        ],
    );
    assert_eq!(moved["moved"], 1);
    assert_eq!(
        std::fs::read(new.join("blobs/abc")).unwrap(),
        b"model bytes"
    );
    assert!(!old.join("blobs/abc").exists());
    // --keep-files only changes the setting.
    let third = env.projects.join("models-third");
    std::fs::write(new.join("blobs/def"), b"more").unwrap();
    let kept = run_ok(
        &env,
        &[
            "--json",
            "storage",
            "set-models-dir",
            "--keep-files",
            &third.to_string_lossy(),
        ],
    );
    assert_eq!(kept["moved"], 0);
    assert!(new.join("blobs/def").is_file());
}

#[test]
fn voice_import_refuses_a_non_package() {
    let env = TestEnv::new();
    std::fs::create_dir_all(&env.projects).unwrap();
    let wav = env.projects.join("ref.wav");
    std::fs::write(&wav, b"RIFF").unwrap();
    run_fail(
        &env,
        &["--json", "voice", "import", &wav.to_string_lossy()],
        1,
    );
}

#[test]
fn storage_show_lists_locations_outside_documents_and_clear_cache_empties_it() {
    let env = TestEnv::new();
    let shown = run_ok(&env, &["--json", "storage", "show"]);
    let rows = shown["locations"].as_array().unwrap();
    for key in ["models", "voices", "projects", "cache", "settings"] {
        let row = rows
            .iter()
            .find(|r| r["key"] == key)
            .unwrap_or_else(|| panic!("no {key}"));
        let path = row["path"].as_str().unwrap();
        assert!(
            !path.contains("Documents"),
            "{key} must not default into Documents: {path}"
        );
    }
    let cache = rows.iter().find(|r| r["key"] == "cache").unwrap();
    let cache_dir = PathBuf::from(cache["path"].as_str().unwrap());
    std::fs::create_dir_all(cache_dir.join("jobs/narrate-x-ch001")).unwrap();
    std::fs::write(cache_dir.join("jobs/narrate-x-ch001/a.wav"), [0u8; 64]).unwrap();
    let cleared = run_ok(&env, &["--json", "storage", "clear-cache"]);
    assert!(cleared["freed"].as_u64().unwrap() >= 64);
    assert!(!cache_dir.join("jobs").exists());
}

/// Mark every file of the given models as downloaded (empty blobs + `.verified`
/// markers): enough for the install check, which looks at the blob store only.
fn fake_install(env: &TestEnv, ids: &[&str]) {
    let descriptor: Value = serde_json::from_str(
        &std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/mdl.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let blobs = env.home.join("models").join("blobs");
    std::fs::create_dir_all(&blobs).unwrap();
    for model in descriptor["models"].as_array().unwrap() {
        if !ids.contains(&model["id"].as_str().unwrap()) {
            continue;
        }
        for file in model["files"].as_array().unwrap() {
            let sha = file["sha256"].as_str().unwrap();
            std::fs::write(blobs.join(sha), b"").unwrap();
            std::fs::write(blobs.join(format!("{sha}.verified")), b"").unwrap();
        }
    }
}

#[test]
fn russian_book_uses_the_russian_model_and_stress_when_installed() {
    if !worker_available() {
        return;
    }
    let env = TestEnv::new();
    let dir = make_project(&env, "ru-book");
    let d = dir.to_string_lossy().into_owned();
    run_ok(
        &env,
        &["--json", "--project", &d, "voice", "pick", "seremet"],
    );

    // Not installed: the base model reads it and says so; nothing is blocked.
    let before = run_ok(
        &env,
        &["--json", "--project", &d, "narrate", "chapter", "1"],
    );
    assert_eq!(before["model"], "qwen3-tts-1.7b-base");
    assert_eq!(before["stress"], Value::Bool(false));
    let info = run_ok(&env, &["--json", "--project", &d, "project", "model"]);
    assert_eq!(info["offer_download"], Value::Bool(true));
    assert!(info["note"].as_str().unwrap().contains("model download"));
    // "Don't ask again for this book" keeps the fallback but stops the offer.
    let declined = run_ok(
        &env,
        &["--json", "--project", &d, "project", "model", "--no-ask"],
    );
    assert_eq!(declined["offer_download"], Value::Bool(false));
    run_ok(
        &env,
        &["--json", "--project", &d, "project", "model", "--ask"],
    );

    // Installed: automatic choice for Russian text, stress on.
    fake_install(&env, &["qwen3-tts-1.7b-ru-stress", "ruaccent-turbo2"]);
    let after = run_ok(
        &env,
        &["--json", "--project", &d, "narrate", "chapter", "1"],
    );
    assert_eq!(after["model"], "qwen3-tts-1.7b-ru-stress");
    assert_eq!(after["stress"], Value::Bool(true));

    // A word fix is applied before the automatic pass.
    run_ok(
        &env,
        &[
            "--json",
            "--project",
            &d,
            "stress",
            "set",
            "книги",
            "кн+иги",
        ],
    );
    let fixed = run_ok(
        &env,
        &["--json", "--project", &d, "narrate", "chapter", "1"],
    );
    assert_eq!(fixed["model"], "qwen3-tts-1.7b-ru-stress");

    // The book can still choose the base model; English text stays on it.
    run_ok(
        &env,
        &["--json", "--project", &d, "project", "model", "base"],
    );
    let base = run_ok(
        &env,
        &["--json", "--project", &d, "narrate", "chapter", "2"],
    );
    assert_eq!(base["model"], "qwen3-tts-1.7b-base");
    assert_eq!(base["stress"], Value::Bool(false));
}

#[test]
fn pace_and_pauses_change_the_chapter_length() {
    if !worker_available() {
        return;
    }
    let env = TestEnv::new();
    let dir = make_project(&env, "pace");
    let d = dir.to_string_lossy().into_owned();
    run_ok(
        &env,
        &["--json", "--project", &d, "voice", "pick", "seremet"],
    );
    let seconds = |args: &[&str]| {
        let mut full = vec!["--json", "--project", d.as_str()];
        full.extend_from_slice(args);
        run_ok(&env, &full)["seconds"].as_f64().unwrap()
    };
    run_ok(
        &env,
        &["--json", "settings", "set", "advanced.chunk_chars", "40"],
    );
    // The default is no time stretch (a calm delivery comes from the voice, not from stretching).
    assert_eq!(
        run_ok(&env, &["--json", "settings", "get", "pace"])["value"],
        "1.0"
    );
    let normal = seconds(&["narrate", "chapter", "1"]);
    run_ok(
        &env,
        &["--json", "settings", "set", "pause_sentence_ms", "1500"],
    );
    let long_pauses = seconds(&["narrate", "chapter", "1"]);
    assert!(long_pauses > normal + 0.5, "{long_pauses} vs {normal}");
    run_ok(
        &env,
        &["--json", "settings", "set", "pause_sentence_ms", "750"],
    );
    run_ok(&env, &["--json", "settings", "set", "pace", "0.8"]);
    let slow = seconds(&["narrate", "chapter", "1"]);
    assert!(slow > normal * 1.15, "{slow} vs {normal}");
    run_fail(&env, &["--json", "settings", "set", "pace", "3"], 1);
}

#[test]
fn tempo_modes_are_off_by_default_and_voices_keep_their_pace() {
    if !worker_available() {
        return;
    }
    let env = TestEnv::new();
    let dir = make_project(&env, "natural");
    let d = dir.to_string_lossy().into_owned();
    run_ok(
        &env,
        &["--json", "--project", &d, "voice", "pick", "solokha"],
    );
    let narrate = || {
        run_ok(
            &env,
            &["--json", "--project", &d, "narrate", "chapter", "1"],
        )
    };
    let natural = narrate();
    assert_eq!(natural["tempo"], "thoughtful");
    let natural = natural["seconds"].as_f64().unwrap();
    // A stored mode from an experiment changes nothing while the modes are off.
    run_ok(&env, &["--json", "settings", "set", "tempo", "unhurried"]);
    let after = narrate();
    assert_eq!(after["tempo"], "thoughtful");
    let after = after["seconds"].as_f64().unwrap();
    assert!((after - natural).abs() < 0.05, "{after} vs {natural}");
    let listed = run_ok(&env, &["--json", "settings", "list"]);
    assert!(!listed.to_string().contains("tempo_fine"), "{listed}");
}

#[test]
fn tempo_modes_change_the_chapter_length_without_stretching() {
    if !worker_available() {
        return;
    }
    let mut env = TestEnv::new();
    env.tempo_modes = true;
    let dir = make_project(&env, "tempo");
    let d = dir.to_string_lossy().into_owned();
    run_ok(
        &env,
        &["--json", "--project", &d, "voice", "pick", "seremet"],
    );
    run_ok(
        &env,
        &["--json", "settings", "set", "advanced.chunk_chars", "40"],
    );
    assert_eq!(
        run_ok(&env, &["--json", "settings", "get", "tempo"])["value"],
        "thoughtful"
    );
    let narrate = || {
        run_ok(
            &env,
            &["--json", "--project", &d, "narrate", "chapter", "1"],
        )
    };
    let thoughtful = narrate();
    assert_eq!(thoughtful["tempo"], "thoughtful");
    let thoughtful = thoughtful["seconds"].as_f64().unwrap();
    run_ok(&env, &["--json", "settings", "set", "tempo", "unhurried"]);
    let unhurried = narrate()["seconds"].as_f64().unwrap();
    run_ok(&env, &["--json", "settings", "set", "tempo", "standard"]);
    let standard = narrate()["seconds"].as_f64().unwrap();
    assert!(
        unhurried > thoughtful * 1.1 && thoughtful > standard * 1.1,
        "{unhurried} / {thoughtful} / {standard}"
    );
    run_ok(&env, &["--json", "settings", "set", "tempo_fine", "-10"]);
    let finer = narrate()["seconds"].as_f64().unwrap();
    assert!(finer > standard, "{finer} vs {standard}");
    run_fail(&env, &["--json", "settings", "set", "tempo", "fast"], 1);
    run_fail(&env, &["--json", "settings", "set", "tempo_fine", "20"], 1);
    // A sample can override the setting.
    let out = env.projects.join("sample.wav");
    let sample = run_ok(
        &env,
        &[
            "--json",
            "narrate",
            "sample",
            "--voice",
            "seremet",
            "--text",
            "Сервер перезапустился, и журнал снова чист.",
            "--out",
            &out.to_string_lossy(),
            "--tempo",
            "unhurried",
        ],
    );
    assert_eq!(sample["tempo"], "unhurried");
}
