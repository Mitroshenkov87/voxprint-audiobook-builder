//! "Show in folder": open the system file manager at a file or folder.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A file the project recorded by its relative path (a chapter's audio is
/// `audio/chapter-001.wav`), as a path that works from any working folder.
/// An absolute path stays as it is.
pub fn in_project(project: &Path, recorded: &str) -> PathBuf {
    let mut full = project.to_path_buf();
    // Recorded paths use `/`; add them part by part so that on Windows the
    // result has only `\` (Explorer opens its Documents folder instead of a
    // path that mixes `\` and `/`).
    for part in recorded.split(['/', '\\']).filter(|p| !p.is_empty()) {
        full.push(part);
    }
    if recorded.starts_with(['/', '\\']) || Path::new(recorded).is_absolute() {
        return PathBuf::from(recorded);
    }
    full
}

/// `path` with only the platform's own separator, for the file manager and
/// the default program (Windows Explorer does not take `/`).
fn native(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().replace('/', "\\"))
    } else {
        path.to_path_buf()
    }
}

/// The folder to open for `path`: itself when it is a folder, else its parent;
/// a missing path walks up to the nearest folder that exists.
pub fn folder_for(path: &Path) -> Option<PathBuf> {
    let mut probe = Some(path);
    while let Some(candidate) = probe {
        if candidate.is_dir() {
            return Some(candidate.to_path_buf());
        }
        if candidate.is_file() {
            return candidate.parent().map(Path::to_path_buf);
        }
        probe = candidate.parent();
    }
    None
}

/// Open the file manager at `path`, selecting it when it is a file and the
/// platform can (Windows Explorer, macOS Finder). Returns what was opened.
pub fn reveal(path: &Path) -> Result<PathBuf, String> {
    let path = &native(path);
    let folder = folder_for(path).ok_or_else(|| format!("{} does not exist", path.display()))?;
    let spawned = if cfg!(target_os = "windows") {
        if path.is_file() {
            Command::new("explorer")
                .arg(format!("/select,{}", path.display()))
                .spawn()
        } else {
            Command::new("explorer").arg(&folder).spawn()
        }
    } else if cfg!(target_os = "macos") {
        if path.is_file() {
            Command::new("open").arg("-R").arg(path).spawn()
        } else {
            Command::new("open").arg(&folder).spawn()
        }
    } else {
        Command::new("xdg-open").arg(&folder).spawn()
    };
    spawned
        .map(|child| {
            reap(child);
            folder.clone()
        })
        .map_err(|e| format!("cannot open the file manager for {}: {e}", folder.display()))
}

/// Open a file (a finished chapter, a voice preview) in the system's default
/// program for it.
pub fn open_file(path: &Path) -> Result<(), String> {
    let path = &native(path);
    if !path.is_file() {
        return Err(format!("{} does not exist", path.display()));
    }
    let spawned = if cfg!(target_os = "windows") {
        Command::new("explorer").arg(path).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(path).spawn()
    } else {
        Command::new("xdg-open").arg(path).spawn()
    };
    spawned
        .map(reap)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))
}

/// Wait for a launched helper in the background so it leaves no zombie.
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_chapter_path_is_resolved_against_the_project_not_the_working_folder() {
        let dir = std::env::temp_dir().join(format!("vxa-inproj-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("audio")).unwrap();
        std::fs::write(dir.join("audio/chapter-001.wav"), b"x").unwrap();
        let full = in_project(&dir, "audio/chapter-001.wav");
        assert!(full.is_file());
        assert!(!Path::new("audio/chapter-001.wav").is_file());
        let absolute = dir.join("audio").join("chapter-001.wav");
        assert_eq!(in_project(&dir, &absolute.to_string_lossy()), absolute);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_recorded_path_joins_with_the_platform_separator_even_with_spaces_and_brackets() {
        let project = Path::new("Documents")
            .join("VOXPrint Audiobooks")
            .join("computers-en (2)");
        let full = in_project(&project, "audio/chapter-001.flac");
        let expected = project.join("audio").join("chapter-001.flac");
        assert_eq!(full, expected);
        // Nothing but the platform separator after the project part, so
        // Windows Explorer gets a path it understands.
        let tail = full
            .strip_prefix(&project)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(!tail.contains(if std::path::MAIN_SEPARATOR == '/' {
            '\\'
        } else {
            '/'
        }));
        assert_eq!(
            native(&full).to_string_lossy().contains('/'),
            !cfg!(windows)
        );
    }

    #[test]
    fn a_file_opens_its_folder_and_a_missing_path_its_nearest_existing_parent() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a.wav");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(folder_for(&file).unwrap(), tmp.path());
        assert_eq!(folder_for(tmp.path()).unwrap(), tmp.path());
        let missing = tmp.path().join("no/such/file.wav");
        assert_eq!(folder_for(&missing).unwrap(), tmp.path());
    }
}
