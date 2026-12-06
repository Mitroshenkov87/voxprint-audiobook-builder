//! Finding ffmpeg (MP3, FLAC and M4B export; reading MP3/M4A recordings).
//!
//! Order: a program on `PATH`; on Windows the build the installer put next to
//! the program (`<install>\tools\ffmpeg\bin`); on Windows the MDL download
//! `ffmpeg-win` (an LGPL build), unpacked once into `<suite home>/tools`.

use std::path::{Path, PathBuf};

use crate::{models, paths};

/// MDL id of the Windows ffmpeg build.
pub const MODEL_ID: &str = "ffmpeg-win";

/// The ffmpeg program, or None when there is none yet.
pub fn find() -> Option<PathBuf> {
    if let Some(found) = paths::find_on_path("ffmpeg") {
        return Some(found);
    }
    if !cfg!(windows) {
        return None;
    }
    if let Some(found) = next_to_program() {
        return Some(found);
    }
    unpack_download(&paths::blobs_dir(), &paths::suite_home().join("tools"))
}

/// `<install>\tools\ffmpeg\bin\ffmpeg.exe` for `<install>\bin\program.exe`.
fn next_to_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe
        .parent()?
        .parent()?
        .join("tools")
        .join("ffmpeg")
        .join("bin")
        .join("ffmpeg.exe");
    candidate.is_file().then_some(candidate)
}

/// Unpack the downloaded zip (when present and verified in `blobs`) into
/// `<tools>/ffmpeg-<sha8>` and return its `ffmpeg.exe`; reuses an earlier unpack.
pub fn unpack_download(blobs: &Path, tools: &Path) -> Option<PathBuf> {
    let model = models::get(MODEL_ID).ok()?;
    let file = model.files.first()?;
    if !model.missing_files(blobs).is_empty() {
        return None;
    }
    let root = tools.join(format!("ffmpeg-{}", &file.sha256[..8]));
    if let Some(done) = find_exe(&root) {
        return Some(done);
    }
    let staging = tools.join(format!("ffmpeg-{}.tmp", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    extract(&blobs.join(&file.sha256), &staging).ok()?;
    let _ = std::fs::remove_dir_all(&root);
    std::fs::rename(&staging, &root).ok()?;
    find_exe(&root)
}

fn find_exe(root: &Path) -> Option<PathBuf> {
    let bin = std::fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path().join("bin").join("ffmpeg.exe"))
        .find(|p| p.is_file());
    bin.or_else(|| {
        let direct = root.join("bin").join("ffmpeg.exe");
        direct.is_file().then_some(direct)
    })
}

/// Unpack a zip; entries that would leave `dest` are refused.
fn extract(zip_path: &Path, dest: &Path) -> std::io::Result<()> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(std::io::Error::other)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(std::io::Error::other)?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(std::io::Error::other("unsafe path in the ffmpeg archive"));
        };
        let target = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&target)?;
        std::io::copy(&mut entry, &mut out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn extract_unpacks_and_refuses_escapes() {
        let tmp = tempfile::tempdir().unwrap();
        let good = tmp.path().join("good.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&good).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("ffmpeg-x/bin/ffmpeg.exe", opts).unwrap();
            z.write_all(b"MZ").unwrap();
            z.finish().unwrap();
        }
        let dest = tmp.path().join("out");
        extract(&good, &dest).unwrap();
        assert_eq!(find_exe(&dest), Some(dest.join("ffmpeg-x/bin/ffmpeg.exe")));

        let bad = tmp.path().join("bad.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            z.start_file("../evil.txt", opts).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        assert!(extract(&bad, &tmp.path().join("out2")).is_err());
        assert!(!tmp.path().join("evil.txt").exists());
    }

    #[test]
    fn nothing_downloaded_means_nothing_found() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(unpack_download(tmp.path(), &tmp.path().join("tools")), None);
    }
}
