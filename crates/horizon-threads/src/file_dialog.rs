//! The desktop's own dialog to open or save a file, as tinyfiledialogs shows it.

use std::io;

/// What [`choose_file`] asks.
pub struct FileDialog {
    pub title: String,
    /// The folder it opens in, which exists.
    pub folder: std::path::PathBuf,
    pub name: String,
    /// Without their dot.
    pub endings: Vec<String>,
    pub save: bool,
    /// The window it belongs to on Windows (`HWND`), 0 for none.
    pub owner: isize,
}

/// The desktop's dialog to open or save a file, as tinyfiledialogs shows it: the file the player
/// picked, None when canceled. It waits for the player, so call it on a thread of its own.
#[cfg(windows)]
pub fn choose_file(ask: &FileDialog) -> io::Result<Option<std::path::PathBuf>> {
    use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let wide = |text: &std::ffi::OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (title, folder) = (wide(ask.title.as_ref()), wide(ask.folder.as_os_str()));
    // Pairs of a name and its patterns, each ended by a zero, and a last zero (from `wide`).
    let patterns: Vec<_> = ask.endings.iter().map(|e| format!("*.{e}")).collect();
    let filter = wide(format!("{0}\0{0}\0", patterns.join(";")).as_ref());
    let ending = ask.endings.first().map(|e| wide(e.as_ref()));
    let mut file = wide(ask.name.as_ref());
    file.resize(32768, 0);
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: ask.owner as _,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrInitialDir: folder.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if let Some(ending) = &ending {
        dialog.lpstrFilter = filter.as_ptr();
        dialog.lpstrDefExt = ending.as_ptr();
    }
    // SAFETY: every pointer is to a zero-terminated buffer that outlives the call, `lpstrFile`'s of
    // `nMaxFile` units; the other fields are zero, which means unused.
    let picked = unsafe {
        if ask.save {
            dialog.Flags |= OFN_OVERWRITEPROMPT;
            GetSaveFileNameW(&mut dialog)
        } else {
            dialog.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut dialog)
        }
    };
    if picked != 0 {
        let end = file.iter().position(|c| *c == 0).unwrap_or(file.len());
        return Ok(Some(std::ffi::OsString::from_wide(&file[..end]).into()));
    }
    // SAFETY: reads this thread's last dialog error.
    match unsafe { CommDlgExtendedError() } {
        0 => Ok(None),
        code => Err(io::Error::other(format!(
            "the file dialog failed ({code:#x})"
        ))),
    }
}

/// The desktop's dialog to open or save a file, as tinyfiledialogs shows it: `osascript` on macOS,
/// `zenity` elsewhere.
// shortcut: no other Linux dialog (kdialog, a portal), add one when a desktop without zenity asks.
#[cfg(not(windows))]
pub fn choose_file(ask: &FileDialog) -> io::Result<Option<std::path::PathBuf>> {
    let (program, args) = dialog_command(ask);
    let output = std::process::Command::new(program).args(args).output()?;
    let path = String::from_utf8_lossy(&output.stdout);
    let path = path.strip_suffix('\n').unwrap_or(&path);
    if !output.status.success() || path.is_empty() {
        return Ok(None);
    }
    let mut path = std::path::PathBuf::from(path);
    if let Some(ending) = ask.endings.first().filter(|_| ask.save)
        && path.extension().is_none()
    {
        path.set_extension(ending);
    }
    Ok(Some(path))
}

#[cfg(not(windows))]
fn dialog_command(ask: &FileDialog) -> (&'static str, Vec<std::ffi::OsString>) {
    if cfg!(target_os = "macos") {
        // The texts are arguments, never part of the script.
        let choose = if ask.save {
            "choose file name with prompt (item 1 of argv) default name (item 3 of argv)"
        } else {
            "choose file with prompt (item 1 of argv)"
        };
        let line = format!(
            "POSIX path of ({choose} default location (POSIX file (item 2 of argv) as alias))"
        );
        let script = ["-e", "on run argv", "-e", &line, "-e", "end run"];
        let mut args: Vec<_> = script.map(Into::into).into();
        args.extend([
            ask.title.clone().into(),
            ask.folder.clone().into(),
            ask.name.clone().into(),
        ]);
        return ("osascript", args);
    }
    let mut args = vec![
        "--file-selection".into(),
        format!("--title={}", ask.title).into(),
    ];
    let mut start = std::ffi::OsString::from("--filename=");
    // A folder ends in a slash.
    start.push(ask.folder.join(&ask.name));
    args.push(start);
    if ask.save {
        args.extend(["--save".into(), "--confirm-overwrite".into()]);
    }
    if !ask.endings.is_empty() {
        let patterns: Vec<_> = ask.endings.iter().map(|e| format!("*.{e}")).collect();
        args.push(format!("--file-filter={}", patterns.join(" ")).into());
    }
    ("zenity", args)
}
