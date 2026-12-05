//! Moving files and folders for real: a rename when source and target share a
//! volume, otherwise copy, verify, then delete the source.
//!
//! A cross-volume copy goes to `<name>.part` next to the target and is renamed
//! into place only after the copy's SHA-256 matches the source's, so a crash or
//! a cancel never leaves a half file under the final name, and the source is
//! deleted only after the check.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::error::{Result, VxaError};

const CHUNK: usize = 1 << 20;

/// What a move did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoveReport {
    /// Files now at the target.
    pub moved: u64,
    /// Files that went by a plain rename.
    pub renamed: u64,
    /// Files that were copied, verified and deleted.
    pub copied: u64,
    /// Files left where they were because the target already had a file of that name.
    pub skipped: u64,
    /// Bytes now at the target.
    pub bytes: u64,
    /// Originals that could not be deleted after a verified copy (the copy is in place).
    pub left_behind: u64,
}

/// Progress of a move: `done` of `total` work units (a copied byte counts twice,
/// once written and once verified; a renamed byte counts both at once), and the
/// file being handled.
pub type OnProgress<'a> = &'a mut dyn FnMut(u64, u64, &str);

fn cancelled() -> VxaError {
    VxaError::Cancelled
}

/// Move one file to `dst` (a full file path; its folder is created).
pub fn move_file(src: &Path, dst: &Path, cancel: &AtomicBool) -> Result<MoveReport> {
    let size = std::fs::metadata(src)?.len();
    let mut report = MoveReport::default();
    let mut done = 0;
    move_one(
        src,
        dst,
        size,
        &mut report,
        &mut done,
        size * 2,
        &mut |_, _, _| {},
        cancel,
    )?;
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
fn move_one(
    src: &Path,
    dst: &Path,
    size: u64,
    report: &mut MoveReport,
    done: &mut u64,
    total: u64,
    progress: OnProgress,
    cancel: &AtomicBool,
) -> Result<()> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if dst.exists() {
        report.skipped += 1;
        *done += size * 2;
        progress(*done, total, &name);
        return Ok(());
    }
    if std::fs::rename(src, dst).is_ok() {
        report.renamed += 1;
        report.moved += 1;
        report.bytes += size;
        *done += size * 2;
        progress(*done, total, &name);
        return Ok(());
    }
    copy_verify_delete(src, dst, size, done, total, &name, progress, cancel)?;
    report.copied += 1;
    report.moved += 1;
    report.bytes += size;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn copy_verify(
    src: &Path,
    dst: &Path,
    size: u64,
    done: &mut u64,
    total: u64,
    name: &str,
    progress: OnProgress,
    cancel: &AtomicBool,
) -> Result<()> {
    let part = part_path(dst);
    let outcome = (|| -> Result<()> {
        let mut input = std::fs::File::open(src)?;
        let mut output = std::fs::File::create(&part)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; CHUNK];
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
            output.write_all(&buffer[..n])?;
            *done += n as u64;
            progress(*done, total, name);
        }
        output.sync_all()?;
        drop(output);
        let want = hasher.finalize();
        let mut check = std::fs::File::open(&part)?;
        let mut again = Sha256::new();
        let mut seen = 0u64;
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            let n = check.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            again.update(&buffer[..n]);
            seen += n as u64;
            *done += n as u64;
            progress(*done, total, name);
        }
        if seen != size || again.finalize() != want {
            return Err(VxaError::failed(format!(
                "the copy of {} did not match the original; the original was kept",
                src.display()
            )));
        }
        std::fs::rename(&part, dst)?;
        Ok(())
    })();
    if let Err(error) = outcome {
        let _ = std::fs::remove_file(&part);
        return Err(error);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn copy_verify_delete(
    src: &Path,
    dst: &Path,
    size: u64,
    done: &mut u64,
    total: u64,
    name: &str,
    progress: OnProgress,
    cancel: &AtomicBool,
) -> Result<()> {
    copy_verify(src, dst, size, done, total, name, progress, cancel)?;
    std::fs::remove_file(src)?;
    Ok(())
}

fn part_path(dst: &Path) -> PathBuf {
    let mut name = dst
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".part");
    dst.with_file_name(name)
}

/// Move everything inside `src` to `dst`, keeping the layout. The target must
/// not be inside the source or the other way round. Files whose name the
/// target already has stay in the source. Empty source folders are removed
/// afterwards, the source itself when it ends up empty.
///
/// Across volumes the move is in two steps so that a stop or an error leaves
/// the source whole: every file is first copied and verified (the originals
/// stay), then `commit` runs (the caller points its setting at the target),
/// and only then are the originals deleted. A stop or an error before `commit`
/// removes the copies again.
pub fn move_tree(
    src: &Path,
    dst: &Path,
    progress: OnProgress,
    cancel: &AtomicBool,
    commit: &mut dyn FnMut() -> Result<()>,
) -> Result<MoveReport> {
    if !src.is_dir() {
        commit()?;
        return Ok(MoveReport::default());
    }
    std::fs::create_dir_all(dst)?;
    let (from, to) = (src.canonicalize()?, dst.canonicalize()?);
    if from == to {
        return Ok(MoveReport::default());
    }
    if to.starts_with(&from) || from.starts_with(&to) {
        return Err(VxaError::usage(
            "the new folder and the old one lie inside each other; pick a separate folder",
        ));
    }
    let mut files = Vec::new();
    list_files(&from, &from, &mut files)?;
    let total: u64 = files.iter().map(|(_, size)| size * 2).sum();
    let mut report = MoveReport::default();
    let mut done = 0;
    progress(0, total, "");
    // A same-volume move of the whole folder is one rename when the target is empty.
    if std::fs::read_dir(&to)?.next().is_none() && std::fs::remove_dir(&to).is_ok() {
        if std::fs::rename(&from, &to).is_ok() {
            report.moved = files.len() as u64;
            report.renamed = report.moved;
            report.bytes = files.iter().map(|(_, size)| size).sum();
            progress(total, total, "");
            commit()?;
            return Ok(report);
        }
        std::fs::create_dir_all(&to)?;
    }
    let mut copied: Vec<(PathBuf, PathBuf)> = Vec::new();
    let copy_all = (|| -> Result<()> {
        for (relative, size) in &files {
            if cancel.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            let (source, target) = (from.join(relative), to.join(relative));
            let name = relative
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            if target.exists() {
                report.skipped += 1;
                done += size * 2;
                progress(done, total, &name);
            } else if std::fs::rename(&source, &target).is_ok() {
                report.renamed += 1;
                report.moved += 1;
                report.bytes += size;
                done += size * 2;
                progress(done, total, &name);
            } else {
                copy_verify(
                    &source, &target, *size, &mut done, total, &name, progress, cancel,
                )?;
                copied.push((source, target));
                report.copied += 1;
                report.moved += 1;
                report.bytes += size;
            }
        }
        commit()
    })();
    if let Err(error) = copy_all {
        for (_, target) in &copied {
            let _ = std::fs::remove_file(target);
        }
        prune_empty(&to);
        return Err(error);
    }
    for (source, _) in &copied {
        if std::fs::remove_file(source).is_err() {
            report.left_behind += 1;
        }
    }
    prune_empty(&from);
    Ok(report)
}

fn list_files(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, u64)>) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let meta = entry.metadata()?;
        if meta.is_dir() {
            list_files(root, &path, out)?;
        } else if meta.is_file() {
            let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.push((relative, meta.len()));
        }
    }
    Ok(())
}

/// Remove empty folders under `dir`, deepest first, and `dir` too when empty.
fn prune_empty(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            if entry.path().is_dir() {
                prune_empty(&entry.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
}

/// Whether `a` and `b` are on one volume, so moving between them is a rename.
/// A folder that does not exist yet is judged by its nearest existing parent.
pub fn same_volume(a: &Path, b: &Path) -> bool {
    fn existing(path: &Path) -> Option<PathBuf> {
        path.ancestors().find(|p| p.exists()).map(Path::to_path_buf)
    }
    let (Some(a), Some(b)) = (existing(a), existing(b)) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        matches!((std::fs::metadata(&a), std::fs::metadata(&b)), (Ok(x), Ok(y)) if x.dev() == y.dev())
    }
    #[cfg(not(unix))]
    {
        let drive = |p: &Path| {
            p.components()
                .next()
                .map(|c| c.as_os_str().to_ascii_lowercase())
        };
        let (a, b) = (a.canonicalize().unwrap_or(a), b.canonicalize().unwrap_or(b));
        drive(&a) == drive(&b)
    }
}

/// Copy-verify-delete without trying a rename first (what a cross-volume move
/// does); public so tests and callers can exercise that path on one volume.
#[doc(hidden)]
pub fn copy_move_file(src: &Path, dst: &Path, cancel: &AtomicBool) -> Result<MoveReport> {
    let size = std::fs::metadata(src)?.len();
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut done = 0;
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    copy_verify_delete(
        src,
        dst,
        size,
        &mut done,
        size * 2,
        &name,
        &mut |_, _, _| {},
        cancel,
    )?;
    Ok(MoveReport {
        moved: 1,
        copied: 1,
        bytes: size,
        ..MoveReport::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_cancel() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn move_file_renames_and_removes_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.zip"), dir.path().join("sub/b.zip"));
        std::fs::write(&a, b"voice").unwrap();
        let report = move_file(&a, &b, &no_cancel()).unwrap();
        assert!(!a.exists());
        assert_eq!(std::fs::read(&b).unwrap(), b"voice");
        assert_eq!((report.moved, report.renamed), (1, 1));
    }

    #[test]
    fn copy_path_verifies_then_deletes_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.bin"), dir.path().join("out/b.bin"));
        let data: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&a, &data).unwrap();
        let report = copy_move_file(&a, &b, &no_cancel()).unwrap();
        assert!(!a.exists());
        assert_eq!(std::fs::read(&b).unwrap(), data);
        assert!(!part_path(&b).exists());
        assert_eq!((report.copied, report.bytes), (1, data.len() as u64));
    }

    #[test]
    fn cancelled_copy_keeps_the_source_and_leaves_no_part_file() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.bin"), dir.path().join("b.bin"));
        std::fs::write(&a, vec![7u8; 2_000_000]).unwrap();
        let cancel = AtomicBool::new(true);
        let error = copy_move_file(&a, &b, &cancel).unwrap_err();
        assert_eq!(error.code(), 3);
        assert!(a.exists());
        assert!(!b.exists());
        assert!(!part_path(&b).exists());
    }

    #[test]
    fn move_tree_moves_nested_files_and_removes_the_old_folder() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        std::fs::create_dir_all(old.join("blobs")).unwrap();
        std::fs::write(old.join("blobs/aa"), b"1111").unwrap();
        std::fs::write(old.join("blobs/aa.verified"), b"").unwrap();
        std::fs::write(old.join("top.json"), b"{}").unwrap();
        let mut last = (0, 0);
        let report = move_tree(
            &old,
            &new,
            &mut |d, t, _| last = (d, t),
            &no_cancel(),
            &mut || Ok(()),
        )
        .unwrap();
        assert_eq!(report.moved, 3);
        assert_eq!(std::fs::read(new.join("blobs/aa")).unwrap(), b"1111");
        assert!(!old.exists());
        assert_eq!(last.0, last.1);
    }

    #[test]
    fn move_tree_into_a_populated_folder_keeps_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("x"), b"old-x").unwrap();
        std::fs::write(old.join("y"), b"old-y").unwrap();
        std::fs::write(new.join("x"), b"new-x").unwrap();
        let report =
            move_tree(&old, &new, &mut |_, _, _| {}, &no_cancel(), &mut || Ok(())).unwrap();
        assert_eq!((report.moved, report.skipped), (1, 1));
        assert_eq!(std::fs::read(new.join("x")).unwrap(), b"new-x");
        assert_eq!(std::fs::read(old.join("x")).unwrap(), b"old-x");
        assert_eq!(std::fs::read(new.join("y")).unwrap(), b"old-y");
    }

    #[test]
    fn folders_of_one_temp_dir_share_a_volume() {
        let dir = tempfile::tempdir().unwrap();
        assert!(same_volume(dir.path(), &dir.path().join("not/yet/there")));
    }

    /// A temp folder on another volume than the default one (tmpfs), when there is one.
    fn other_volume() -> Option<tempfile::TempDir> {
        let shm = Path::new("/dev/shm");
        let here = tempfile::tempdir().ok()?;
        if !shm.is_dir() || same_volume(shm, here.path()) {
            return None;
        }
        tempfile::tempdir_in(shm).ok()
    }

    #[test]
    fn across_volumes_files_are_copied_checked_committed_then_deleted() {
        let Some(far) = other_volume() else { return };
        let near = tempfile::tempdir().unwrap();
        let (old, new) = (near.path().join("old"), far.path().join("new"));
        std::fs::create_dir_all(old.join("blobs")).unwrap();
        std::fs::write(old.join("blobs/aa"), vec![1u8; 2_500_000]).unwrap();
        std::fs::write(old.join("blobs/bb"), b"small").unwrap();
        let mut seen_at_commit = (false, false);
        let report = move_tree(&old, &new, &mut |_, _, _| {}, &no_cancel(), &mut || {
            // At the commit every original is still in place, and every copy is.
            seen_at_commit = (old.join("blobs/aa").exists(), new.join("blobs/aa").exists());
            Ok(())
        })
        .unwrap();
        assert_eq!(seen_at_commit, (true, true));
        assert_eq!((report.copied, report.moved), (2, 2));
        assert!(!old.exists());
        assert_eq!(std::fs::read(new.join("blobs/bb")).unwrap(), b"small");
    }

    #[test]
    fn across_volumes_a_stop_or_failed_commit_leaves_the_source_whole() {
        let Some(far) = other_volume() else { return };
        let near = tempfile::tempdir().unwrap();
        let (old, new) = (near.path().join("old"), far.path().join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("a"), vec![2u8; 100_000]).unwrap();
        std::fs::write(old.join("b"), vec![3u8; 100_000]).unwrap();
        let error = move_tree(&old, &new, &mut |_, _, _| {}, &no_cancel(), &mut || {
            Err(VxaError::failed("settings not writable"))
        })
        .unwrap_err();
        assert_eq!(error.code(), 2);
        assert!(old.join("a").is_file() && old.join("b").is_file());
        assert!(!new.exists() || std::fs::read_dir(&new).unwrap().next().is_none());
        let stopped = AtomicBool::new(true);
        let error = move_tree(&old, &new, &mut |_, _, _| {}, &stopped, &mut || Ok(())).unwrap_err();
        assert_eq!(error.code(), 3);
        assert!(old.join("a").is_file() && old.join("b").is_file());
    }

    #[test]
    fn move_tree_refuses_nested_folders() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old");
        std::fs::create_dir_all(&old).unwrap();
        let error = move_tree(
            &old,
            &old.join("inner"),
            &mut |_, _, _| {},
            &no_cancel(),
            &mut || Ok(()),
        )
        .unwrap_err();
        assert_eq!(error.code(), 1);
    }
}
