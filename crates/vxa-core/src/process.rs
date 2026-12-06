//! Child processes of a windowed app: on Windows they must not pop up a
//! console window (the worker's Python, ffmpeg, mdl).

use std::process::Command;

/// Windows `CREATE_NO_WINDOW`: the child gets no console window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Mark `cmd` so it opens no console window (no-op outside Windows).
pub fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
