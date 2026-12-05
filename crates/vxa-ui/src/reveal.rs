//! "Show in folder": open the system file manager at a file or folder.

use std::path::{Path, PathBuf};
use std::process::Command;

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
