//! Temp-file hygiene for long jobs (narration, training, export).
//!
//! Every intermediate file lives in a job folder under the app's cache
//! (`<cache>/jobs/<kind>-<key>`), never in the project, the install folder or
//! Documents. A job that finishes deletes its folder; a failed or cancelled
//! one keeps it so the next run resumes; folders untouched for
//! [`STALE_AFTER`] are purged at start.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

use crate::paths;

/// Job folders untouched this long are removed at start.
pub const STALE_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Root of every job folder: `<cache>/jobs`.
pub fn jobs_root() -> PathBuf {
    paths::cache_dir().join("jobs")
}

/// Scratch folder handed to the model worker as its temp dir: `<cache>/tmp`.
pub fn worker_tmp() -> PathBuf {
    paths::cache_dir().join("tmp")
}

fn key_of(project_dir: &Path) -> String {
    let absolute = std::path::absolute(project_dir).unwrap_or_else(|_| project_dir.to_path_buf());
    let digest = Sha256::digest(absolute.to_string_lossy().as_bytes());
    digest.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// The folder of one chapter's narration chunks (the resume cache).
pub fn narration_dir(project_dir: &Path, chapter: u32) -> PathBuf {
    narration_dir_in(&jobs_root(), project_dir, chapter)
}

/// [`narration_dir`] under an explicit jobs root (tests).
pub fn narration_dir_in(root: &Path, project_dir: &Path, chapter: u32) -> PathBuf {
    root.join(format!("narrate-{}-ch{chapter:03}", key_of(project_dir)))
}

/// A fresh scratch folder for the chunks of one `narrate sample` run.
pub fn sample_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    jobs_root().join(format!("sample-{}-{nanos}", std::process::id()))
}

/// Delete a finished job's folder. A missing folder is fine.
pub fn finish(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// A job folder that is still on disk: a failed or cancelled job that can
/// resume.
#[derive(Clone, Debug)]
pub struct PendingJob {
    pub dir: PathBuf,
    pub bytes: u64,
    pub modified: SystemTime,
}

/// Job folders under `root`.
pub fn pending_in(root: &Path) -> Vec<PendingJob> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out: Vec<PendingJob> = entries
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| {
            let dir = entry.path();
            PendingJob {
                bytes: paths::dir_size(&dir),
                modified: newest_mtime(&dir),
                dir,
            }
        })
        .collect();
    out.sort_by(|a, b| a.dir.cmp(&b.dir));
    out
}

/// Job folders under [`jobs_root`].
pub fn pending() -> Vec<PendingJob> {
    pending_in(&jobs_root())
}

/// The newest modification time of a folder or anything in it.
fn newest_mtime(dir: &Path) -> SystemTime {
    let own = std::fs::metadata(dir)
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return own;
    };
    entries
        .filter_map(std::result::Result::ok)
        .map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                newest_mtime(&path)
            } else {
                entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH)
            }
        })
        .fold(own, SystemTime::max)
}

/// Remove job folders under `root` whose newest file is older than `max_age`
/// at `now`; returns the folders removed.
pub fn purge_stale_in(root: &Path, max_age: Duration, now: SystemTime) -> Vec<PathBuf> {
    let mut removed = Vec::new();
    for job in pending_in(root) {
        let age = now.duration_since(job.modified).unwrap_or_default();
        if age > max_age && finish(&job.dir).is_ok() {
            removed.push(job.dir);
        }
    }
    removed
}

/// [`purge_stale_in`] on the real jobs root with [`STALE_AFTER`], plus the
/// worker scratch folder's old files. Called once at program start.
pub fn purge_stale() -> Vec<PathBuf> {
    let now = SystemTime::now();
    let mut removed = purge_stale_in(&jobs_root(), STALE_AFTER, now);
    if let Ok(entries) = std::fs::read_dir(worker_tmp()) {
        for entry in entries.filter_map(std::result::Result::ok) {
            let path = entry.path();
            let age = now.duration_since(newest_mtime(&path)).unwrap_or_default();
            if age > Duration::from_secs(24 * 60 * 60) {
                let gone = if path.is_dir() {
                    std::fs::remove_dir_all(&path)
                } else {
                    std::fs::remove_file(&path)
                };
                if gone.is_ok() {
                    removed.push(path);
                }
            }
        }
    }
    removed
}

/// Files a finished training run leaves next to its package that the package
/// already holds; they are removed so the output keeps the package and the
/// short log (`training_meta.json`) only.
pub const TRAINING_LOOSE_FILES: &[&str] = &[
    "adapter_model.safetensors",
    "adapter_config.json",
    "ref_sample.wav",
    "speaker_centroid.safetensors",
    "voice.json",
];

/// Remove [`TRAINING_LOOSE_FILES`] from a training output folder, but only
/// when `package` exists (a run without a package keeps everything).
pub fn tidy_training_output(output_dir: &Path, package: &Path) -> Vec<PathBuf> {
    if !package.is_file() {
        return Vec::new();
    }
    TRAINING_LOOSE_FILES
        .iter()
        .map(|name| output_dir.join(name))
        .filter(|path| path.is_file() && std::fs::remove_file(path).is_ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, bytes: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![0u8; bytes]).unwrap();
    }

    #[test]
    fn narration_dirs_differ_per_project_and_chapter_and_stay_outside_the_project() {
        let root = tempfile::tempdir().unwrap();
        let a = narration_dir_in(root.path(), Path::new("/books/a"), 1);
        let b = narration_dir_in(root.path(), Path::new("/books/b"), 1);
        let a2 = narration_dir_in(root.path(), Path::new("/books/a"), 2);
        assert_ne!(a, b);
        assert_ne!(a, a2);
        assert!(a.starts_with(root.path()));
        assert!(!a.starts_with("/books/a"));
    }

    #[test]
    fn finish_removes_the_job_and_tolerates_a_missing_one() {
        let root = tempfile::tempdir().unwrap();
        let job = root.path().join("narrate-x-ch001");
        touch(&job.join("chunk.wav"), 10);
        finish(&job).unwrap();
        assert!(!job.exists());
        finish(&job).unwrap();
    }

    #[test]
    fn purge_keeps_recent_jobs_and_removes_stale_ones() {
        let root = tempfile::tempdir().unwrap();
        let job = root.path().join("narrate-x-ch001");
        touch(&job.join("chunk.wav"), 10);
        let now = SystemTime::now();
        assert!(purge_stale_in(root.path(), STALE_AFTER, now).is_empty());
        assert!(job.exists(), "a fresh job is resumable and stays");
        let later = now + STALE_AFTER + Duration::from_secs(60);
        let removed = purge_stale_in(root.path(), STALE_AFTER, later);
        assert_eq!(removed, vec![job.clone()]);
        assert!(!job.exists());
    }

    #[test]
    fn pending_reports_size() {
        let root = tempfile::tempdir().unwrap();
        touch(&root.path().join("narrate-x-ch001").join("a.wav"), 100);
        let jobs = pending_in(root.path());
        assert_eq!(jobs.len(), 1);
        assert!(jobs[0].bytes >= 100);
    }

    #[test]
    fn tidy_training_keeps_package_and_log_only() {
        let out = tempfile::tempdir().unwrap();
        for name in TRAINING_LOOSE_FILES {
            touch(&out.path().join(name), 4);
        }
        touch(&out.path().join("training_meta.json"), 4);
        let package = out.path().join("v.zip");
        // Without a package nothing is removed.
        assert!(tidy_training_output(out.path(), &package).is_empty());
        touch(&package, 4);
        let removed = tidy_training_output(out.path(), &package);
        assert_eq!(removed.len(), TRAINING_LOOSE_FILES.len());
        assert!(package.exists());
        assert!(out.path().join("training_meta.json").exists());
    }
}
