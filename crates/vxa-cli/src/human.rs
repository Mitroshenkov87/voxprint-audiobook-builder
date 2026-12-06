//! Human-readable rendering of action outcomes (non-`--json` mode).

use serde_json::{Map, Value};
use vxa_core::actions::{Action, Outcome};

fn get<'a>(data: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    data.get(key)
}

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        other => other.to_string(),
    }
}

fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// Render the outcome data as short human lines for stdout.
pub fn render(action: &Action, outcome: &Outcome) -> Vec<String> {
    let data = &outcome.data;
    match action {
        Action::VoiceList { .. } => rows(data, "voices", |v| {
            format!(
                "{:<10} {:<10} {:<7} ready={:<5} licence={}{} installed={}",
                s(&v["id"]),
                s(&v["name"]),
                s(&v["gender"]),
                v["ready"].as_bool().unwrap_or(false),
                s(&v["license"]),
                v["licence_tag"]
                    .as_str()
                    .map_or_default(|t| format!(" ({t})")),
                v["installed"].as_bool().unwrap_or(false),
            )
        }),
        Action::ChaptersList { .. } => rows(data, "chapters", |c| {
            format!(
                "{:>3}  {:<30} audio={}",
                c["index"].as_u64().unwrap_or(0),
                s(&c["title"]),
                c["audio"]
                    .as_str()
                    .unwrap_or(if c["exported"].as_bool().unwrap_or(false) {
                        "exported (working audio deleted)"
                    } else {
                        "-"
                    }),
            )
        }),
        Action::StorageShow => rows(data, "locations", |l| {
            format!(
                "{:<9} {:>10}  {}",
                s(&l["key"]),
                mb(l["size"].as_u64().unwrap_or(0)),
                s(&l["path"]),
            )
        }),
        Action::ModelList => rows(data, "models", |m| {
            format!(
                "{:<32} {:<9} {:<10} licence={}{}",
                s(&m["id"]),
                s(&m["state"]),
                mb(m["size"].as_u64().unwrap_or(0)),
                s(&m["license"]),
                m["licence_tag"]
                    .as_str()
                    .map_or_default(|t| format!(" ({t})")),
            )
        }),
        Action::ModelNeeds { .. } | Action::ModelDownload { .. } => {
            let mut lines = rows(data, "parts", |p| {
                format!(
                    "{:<32} {:<9} missing={:<10} licence={}{}",
                    s(&p["id"]),
                    s(&p["state"]),
                    mb(p["missing_bytes"].as_u64().unwrap_or(0)),
                    s(&p["license"]),
                    p["licence_tag"]
                        .as_str()
                        .map_or_default(|t| format!(" ({t})")),
                )
            });
            if lines.is_empty() {
                lines = rows(data, "plan", |p| {
                    format!(
                        "{:<32} {:<9} size={:<10} licence={}{}",
                        s(&p["id"]),
                        s(&p["state"]),
                        mb(p["size"].as_u64().unwrap_or(0)),
                        s(&p["license"]),
                        p["licence_tag"]
                            .as_str()
                            .map_or_default(|t| format!(" ({t})")),
                    )
                });
            }
            if let Some(total) = get(data, "total_bytes").and_then(Value::as_u64) {
                lines.push(format!("total to download: {}", mb(total)));
            }
            if data.get("confirmed").and_then(Value::as_bool) == Some(false) {
                lines.push("nothing downloaded (re-run with --yes to confirm)".to_string());
            }
            lines
        }
        Action::SettingsList => data
            .get("settings")
            .and_then(Value::as_object)
            .map_or_default(|settings| {
                settings
                    .iter()
                    .map(|(k, v)| format!("{k} = {}", s(v)))
                    .collect()
            }),
        Action::PresetList => rows(data, "presets", |p| {
            format!(
                "{:<9} temperature={} top_p={} top_k={} rep_penalty={} max_tokens={} chunk_chars={} model={}",
                s(&p["name"]),
                p["temperature"],
                p["top_p"],
                p["top_k"],
                p["repetition_penalty"],
                p["max_new_tokens"],
                p["chunk_chars"],
                s(&p["model_size"]),
            )
        }),
        Action::PresetShow { .. } => {
            let mut lines = Vec::new();
            if let Some(values) = get(data, "values") {
                lines.push(format!("values: {}", compact(values)));
            }
            if let Some(base) = get(data, "base") {
                lines.push(format!("base:   {}", compact(base)));
            }
            if let Some(overrides) = get(data, "overrides")
                && overrides.as_object().is_some_and(|o| !o.is_empty())
            {
                lines.push(format!("overrides: {}", compact(overrides)));
            }
            lines
        }
        Action::Actions => rows(data, "actions", |a| {
            format!(
                "{:<18} {:<20} {}",
                s(&a["cli"]),
                s(&a["ui_label"]),
                s(&a["ui_panel"])
            )
        }),
        Action::WorkerStatus => {
            let mut lines = Vec::new();
            lines.push(format!(
                "protocol: {}",
                data.get("protocol").unwrap_or(&Value::Null)
            ));
            if let Some(engines) = data.get("engines") {
                lines.push(format!("engines: {}", compact(engines)));
            }
            if let Some(devices) = data.get("devices") {
                lines.push(format!("devices: {}", compact(devices)));
            }
            lines
        }
        _ => Vec::new(),
    }
}

fn rows(data: &Map<String, Value>, key: &str, render: impl Fn(&Value) -> String) -> Vec<String> {
    data.get(key)
        .and_then(Value::as_array)
        .map_or_default(|items| items.iter().map(render).collect())
}

fn compact(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_default()
}
