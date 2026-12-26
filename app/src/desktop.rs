//! What the app asks of the Linux desktop: opening files and folders, showing a file in the
//! file manager, and a few of the desktop's settings.

use std::path::Path;
use std::process::{Command, Stdio};

/// Run a program to its end with its output kept quiet; true when it succeeded.
fn run(cmd: &mut Command) -> bool {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

/// Open a file, folder or address with the program the desktop has for it.
pub fn open(target: impl AsRef<std::ffi::OsStr>) {
    let target = target.as_ref().to_owned();
    // On a thread of its own: it waits for the program, so that none stays behind as a zombie.
    std::thread::spawn(move || run(Command::new("xdg-open").arg(&target)));
}

/// Show a file in the file manager, selected where the file manager can do that; otherwise
/// its folder is opened.
pub fn show_in_folder(file: impl AsRef<Path>) {
    let file = file.as_ref().to_path_buf();
    std::thread::spawn(move || {
        let dbus = Command::new("gdbus")
            .args(["call", "--session", "--timeout", "5", "--dest", "org.freedesktop.FileManager1", "--object-path", "/org/freedesktop/FileManager1", "--method", "org.freedesktop.FileManager1.ShowItems"])
            .arg(format!("['{}']", file_uri(&file)))
            .arg("")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !dbus.is_ok_and(|s| s.success()) {
            run(Command::new("xdg-open").arg(file.parent().unwrap_or(&file)));
        }
    });
}

/// A path as a `file://` address. Everything but plain characters is escaped, quotes included,
/// so the result can stand in a quoted argument.
fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// One of the desktop's interface settings (GNOME and the desktops that share its settings).
fn interface_setting(key: &str) -> Option<String> {
    let o = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", key]).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_string())
}

/// The desktop is set to a dark appearance.
pub fn dark() -> bool {
    interface_setting("color-scheme").is_some_and(|v| v == "prefer-dark")
}

/// The desktop has interface animations switched off.
pub fn reduce_motion() -> bool {
    interface_setting("enable-animations").is_some_and(|v| v == "false")
}

/// The computer's name.
pub fn computer_name() -> Option<String> {
    let s = std::fs::read_to_string("/proc/sys/kernel/hostname").ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// A font file and the face in it.
pub struct Face {
    pub bytes: Vec<u8>,
    pub index: u32,
}

/// The installed font fontconfig picks for `pattern`; with `families`, only when it is one of
/// those (fontconfig always answers with something).
fn font(pattern: &str, families: &[&str]) -> Option<Face> {
    let o = Command::new("fc-match").args(["-f", "%{file}\n%{index}\n%{family}", pattern]).output().ok()?;
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    let mut l = text.lines();
    let (file, index, family) = (l.next()?, l.next()?.parse::<u32>().ok()?, l.next()?);
    if !families.is_empty() && !family.split(',').any(|f| families.contains(&f)) {
        return None;
    }
    // (The upper half of the index names an instance of a variable font.)
    Some(Face { bytes: std::fs::read(file).ok()?, index: index & 0xFFFF })
}

/// Arial, or one of the free fonts with the same letter widths.
pub fn arial(bold: bool) -> Option<Face> {
    font(if bold { "Arial:bold" } else { "Arial:regular" }, &["Arial", "Liberation Sans", "Arimo"])
}

/// A font with Japanese letters, for titles the other fonts cannot show.
pub fn japanese() -> Option<Face> {
    font("sans-serif:lang=ja", &[])
}

#[cfg(test)]
mod tests {
    #[test]
    fn file_addresses_are_escaped() {
        let uri = |p: &str| super::file_uri(std::path::Path::new(p));
        assert_eq!(uri("/music/a-b_c.mp3"), "file:///music/a-b_c.mp3");
        assert_eq!(uri("/music/It's 50%.mp3"), "file:///music/It%27s%2050%25.mp3");
        assert_eq!(uri("/ü"), "file:///%C3%BC");
    }
}
