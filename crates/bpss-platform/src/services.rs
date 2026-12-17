//! System services other than the window (X3-13): files, sockets, threads, the user's name,
//! random numbers, memory use and the office converter. Apps call these instead of the OS.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Write a file so that a failure never damages the old one: write beside it, flush to disk,
/// then rename over it. A link is followed, so the file it points to is the one replaced; the
/// old file's permissions are kept; a file with other hard links is rewritten in place (after
/// the new bytes are safely on disk beside it) so every name still shows the same file.
/// Anything that isn't a plain file (a device, a folder) is refused.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let shown = path.display().to_string();
    let fail = |e: std::io::Error| format!("Can't save {shown}: {}", plain_io_error(&e));
    // follow a link to the file it names (a link to a file that isn't there yet: write there)
    let mut target = path.to_path_buf();
    for _ in 0..16 {
        match std::fs::symlink_metadata(&target) {
            Ok(m) if m.file_type().is_symlink() => {
                let to = std::fs::read_link(&target).map_err(fail)?;
                target = if to.is_absolute() { to } else { target.parent().map(|p| p.join(&to)).unwrap_or(to) };
            }
            _ => break,
        }
    }
    let old = std::fs::metadata(&target).ok();
    if let Some(m) = &old {
        if !m.is_file() {
            return Err(format!("Can't save {shown}: it isn't a plain file."));
        }
    }
    let name = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let tmp = target.with_file_name(format!(".{name}.saving"));
    let res = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        if let Some(m) = &old {
            let _ = std::fs::set_permissions(&tmp, m.permissions());
            if hard_links(m) > 1 {
                // in place, so the other names keep showing this file
                let mut f = std::fs::OpenOptions::new().write(true).truncate(true).open(&target)?;
                f.write_all(bytes)?;
                f.sync_all()?;
                let _ = std::fs::remove_file(&tmp);
                return Ok(());
            }
        }
        std::fs::rename(&tmp, &target)
    })();
    res.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        fail(e)
    })
}

#[cfg(unix)]
fn hard_links(m: &std::fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    m.nlink()
}
#[cfg(not(unix))]
fn hard_links(_m: &std::fs::Metadata) -> u64 {
    1
}

/// A file error in plain words, without the system's error number.
pub fn plain_io_error(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => "the folder or file isn't there".into(),
        K::PermissionDenied => "you don't have permission to write there".into(),
        K::AlreadyExists => "something with that name is already there".into(),
        K::StorageFull => "the disk is full".into(),
        K::ReadOnlyFilesystem => "that disk can only be read".into(),
        K::IsADirectory => "that's a folder".into(),
        K::NotADirectory => "part of the path is a file, not a folder".into(),
        K::InvalidFilename => "the name has characters the disk won't take".into(),
        _ => {
            // the system's own words, without "(os error N)"
            let s = e.to_string();
            match s.find(" (os error") {
                Some(i) => s[..i].to_string(),
                None => s,
            }
        }
    }
}

/// Memory the program could still take, in bytes, when the system says: what the system has
/// available, or what is left under this program's memory limit if that is smaller.
pub fn memory_free() -> Option<u64> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let s = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = s.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let mut free = line.split_whitespace().nth(1)?.parse::<u64>().ok()? * 1024;
    // a control group's limit (a container, a desktop's per-app slice)
    let cg = std::fs::read_to_string("/proc/self/cgroup").ok().and_then(|c| c.lines().find_map(|l| l.strip_prefix("0::").map(|p| p.to_string())));
    if let Some(p) = cg {
        let dir = PathBuf::from("/sys/fs/cgroup").join(p.trim_start_matches('/'));
        let max = std::fs::read_to_string(dir.join("memory.max")).ok().and_then(|v| v.trim().parse::<u64>().ok());
        let cur = std::fs::read_to_string(dir.join("memory.current")).ok().and_then(|v| v.trim().parse::<u64>().ok());
        if let (Some(max), Some(cur)) = (max, cur) {
            free = free.min(max.saturating_sub(cur));
        }
    }
    Some(free)
}

/// Folders holding the fonts that ship with the suite (X3-16): `fonts` beside the executable,
/// `../share/bpss/fonts` from it (the installed layout), and `BPSS_FONTS` when set.
pub fn font_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(d) = setting("BPSS_FONTS") {
        v.push(PathBuf::from(d));
    }
    if let Ok(exe) = std::env::current_exe() {
        v.push(exe.with_file_name("fonts"));
        if let Some(p) = exe.parent().and_then(|p| p.parent()) {
            v.push(p.join("share/bpss/fonts"));
        }
    }
    v.retain(|d| d.is_dir());
    v
}

/// Where an app's own files are kept: a folder of that name beside the
/// executable, `../share/<app>` from it (the installed layout), and the
/// system's own share folder. Only the ones that exist.
pub fn data_dirs(app: &str) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        v.push(exe.with_file_name(app));
        if let Some(p) = exe.parent().and_then(|p| p.parent()) {
            v.push(p.join("share").join(app));
        }
    }
    v.push(PathBuf::from("/usr/share").join(app));
    v.push(PathBuf::from("/usr/local/share").join(app));
    v.retain(|d| d.is_dir());
    v.dedup();
    v
}

/// The share folders of the installed BPSS apps (/usr/share/bpss-*), after any named by a
/// BPSS..._SHARE setting (a test's or a source tree's), for files the apps share such as the
/// backdrop picture.
pub fn suite_share_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::vars_os()
        .filter(|(k, _)| {
            let k = k.to_string_lossy();
            k.starts_with("BPSS") && k.ends_with("SHARE")
        })
        .map(|(_, d)| PathBuf::from(d))
        .collect();
    if let Ok(rd) = std::fs::read_dir("/usr/share") {
        let mut more: Vec<PathBuf> = rd
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("bpss"))
            .map(|e| e.path())
            .collect();
        more.sort();
        v.extend(more);
    }
    v.retain(|d| d.is_dir());
    v
}

/// A folder for this process's temporary files.
/// Where the program was started. Used to make a bare file name absolute.
pub fn cwd() -> Option<PathBuf> {
    std::env::current_dir().ok()
}

pub fn temp_dir() -> PathBuf {
    std::env::temp_dir()
}

/// A temporary file name unique to this process.
pub fn temp_file(stem: &str, ext: &str) -> PathBuf {
    temp_dir().join(format!("{stem}-{}.{ext}", std::process::id()))
}

/// The signed-in user's name, for comments and authorship.
pub fn user_name() -> String {
    for v in ["BPSS_USER", "USER", "USERNAME", "LOGNAME"] {
        if let Ok(s) = std::env::var(v) {
            if !s.trim().is_empty() {
                return s;
            }
        }
    }
    "Me".into()
}

/// An environment setting, for the few things the app reads that way (tests, overrides).
pub fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|s| !s.is_empty())
}

/// Set an environment setting for this process and the tools it starts.
pub fn set_setting(name: &str, value: &Path) {
    std::env::set_var(name, value);
}

/// Bytes from the system's secure random source.
pub fn random_bytes(buf: &mut [u8]) -> Result<(), String> {
    getrandom::fill(buf).map_err(|e| format!("No random source: {e}"))
}

pub fn random_u64() -> u64 {
    let mut b = [0u8; 8];
    if random_bytes(&mut b).is_err() {
        // Never used for keys: callers that need secrecy check random_bytes themselves.
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) as u64;
        return t ^ (std::process::id() as u64).rotate_left(32);
    }
    u64::from_le_bytes(b)
}

/// This program's process number.
pub fn process_id() -> u32 {
    std::process::id()
}

/// Whether a process with this number is running (on systems that can say; false otherwise).
pub fn process_alive(pid: u32) -> bool {
    if cfg!(target_os = "linux") {
        Path::new(&format!("/proc/{pid}")).exists()
    } else if cfg!(windows) {
        // tasklist names the process in quotes, "bpss-paint.exe","1234",..., when it is running
        crate::sys::command("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{pid}\"")))
            .unwrap_or(false)
    } else {
        false
    }
}

/// Memory this process is using, in bytes (resident set), when the system says.
pub fn memory_used() -> Option<u64> {
    if cfg!(target_os = "linux") {
        let s = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = s.lines().find(|l| l.starts_with("VmRSS:"))?;
        let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kb * 1024)
    } else {
        None
    }
}

/// Peak memory of this process in bytes, when the system says.
pub fn memory_peak() -> Option<u64> {
    if cfg!(target_os = "linux") {
        let s = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = s.lines().find(|l| l.starts_with("VmHWM:"))?;
        let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kb * 1024)
    } else {
        None
    }
}

/// Start a named background thread.
pub fn spawn<F: FnOnce() + Send + 'static>(name: &str, f: F) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new().name(name.into()).spawn(f).expect("thread")
}

pub fn sleep(d: Duration) {
    std::thread::sleep(d)
}

/// Convert a document with the system's office suite (LibreOffice), when installed. Returns
/// the converted file.
pub fn convert_with_office(path: &Path, to: &str) -> Result<PathBuf, String> {
    use std::process::Command;
    let out = temp_dir().join(format!("bpss-convert-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&out);
    let cmd = ["soffice", "libreoffice"]
        .iter()
        .find(|c| Command::new(c).arg("--version").output().map(|o| o.status.success()).unwrap_or(false))
        .copied()
        .ok_or_else(|| "LibreOffice isn't installed.".to_string())?;
    let r = Command::new(cmd).args(["--headless", "--convert-to", to, "--outdir"]).arg(&out).arg(path).output().map_err(|e| e.to_string())?;
    let file = out.join(path.with_extension(to).file_name().unwrap_or_default());
    if !r.status.success() || !file.exists() {
        return Err("LibreOffice couldn't convert the file.".into());
    }
    Ok(file)
}

/// Open a file or a folder in whatever the desktop uses for it (xdg-open on Linux, the shell's
/// own "open" on Windows).
pub fn open_path(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("That file isn't there.".into());
    }
    crate::sys::open_externally(path).map_err(|_| "Nothing on this computer is set up to open it.".to_string())
}

/// A new message in the desktop's mail program with `path` attached.
pub fn mail_file(path: &Path, subject: &str) -> Result<(), String> {
    use std::process::Command;
    if !path.exists() {
        return Err("That file isn't there.".into());
    }
    if cfg!(windows) {
        // a new message in the default mail program, and the file shown in Explorer to drag in
        let _ = open_address(&format!("mailto:?subject={}", subject.replace(' ', "%20")));
        return Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map(|_| ())
            .map_err(|_| "No mail program is set up on this computer.".to_string());
    }
    let r = Command::new("xdg-email").args(["--subject", subject, "--attach"]).arg(path).spawn();
    if r.is_ok() {
        return Ok(());
    }
    // no xdg-email: open an empty message and leave the file for the person to attach
    Command::new("xdg-open")
        .arg(format!("mailto:?subject={}", subject.replace(' ', "%20")))
        .spawn()
        .map(|_| ())
        .map_err(|_| "No mail program is set up on this computer.".to_string())
}

/// Make a picture the desktop's background. Linux: GNOME and the desktops built on it (Zorin,
/// Cinnamon, MATE) through their own settings; others say so rather than guessing.
pub fn set_wallpaper(path: &Path) -> Result<(), String> {
    use std::process::Command;
    let path = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    if cfg!(windows) {
        // SystemParametersInfo(SPI_SETDESKWALLPAPER) through PowerShell, which every Windows has
        let p = path.display().to_string().trim_start_matches(r"\\?\").replace('\'', "''");
        let script = format!(
            "Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class W {{ [DllImport(\"user32.dll\", CharSet=CharSet.Unicode)] public static extern int SystemParametersInfo(int a, int b, string c, int d); }}'; \
             if ([W]::SystemParametersInfo(20, 0, '{p}', 3) -eq 0) {{ exit 1 }}"
        );
        let r = crate::sys::command("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).status();
        return match r {
            Ok(st) if st.success() => Ok(()),
            _ => Err("Windows wouldn't take the picture as its background.".into()),
        };
    }
    let uri = format!("file://{}", path.display());
    let schemes: [(&str, &[&str]); 3] = [
        ("org.gnome.desktop.background", &["picture-uri", "picture-uri-dark"]),
        ("org.cinnamon.desktop.background", &["picture-uri"]),
        ("org.mate.background", &["picture-filename"]),
    ];
    for (scheme, keys) in schemes {
        let known = Command::new("gsettings").args(["writable", scheme, keys[0]]).output();
        let Ok(o) = known else { continue };
        if !o.status.success() || !String::from_utf8_lossy(&o.stdout).trim().eq("true") {
            continue;
        }
        for key in keys {
            let value = if *key == "picture-filename" { path.display().to_string() } else { uri.clone() };
            let r = Command::new("gsettings").args([&"set", &scheme, key, value.as_str()]).status();
            if r.map(|st| !st.success()).unwrap_or(true) {
                return Err("The desktop wouldn't take the picture as its background.".into());
            }
        }
        return Ok(());
    }
    Err("This desktop doesn't offer a way to set the background from a program.".to_string())
}

/// Sockets: plain TCP and the address other computers on the network reach this one by.
pub mod net {
    pub use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
    use std::time::Duration;

    /// Listen on every network interface on a free port.
    pub fn listen_any() -> std::io::Result<TcpListener> {
        TcpListener::bind("0.0.0.0:0")
    }

    /// Listen on this computer only (tests).
    pub fn listen_local() -> std::io::Result<TcpListener> {
        TcpListener::bind("127.0.0.1:0")
    }

    pub fn connect(addr: &SocketAddr, timeout: Duration) -> std::io::Result<TcpStream> {
        TcpStream::connect_timeout(addr, timeout)
    }

    /// The first address a name like "boards.example.com:7600" stands for, or None (K3-09).
    pub fn first_address(name: &str) -> Option<SocketAddr> {
        use std::net::ToSocketAddrs;
        name.to_socket_addrs().ok()?.next()
    }

    /// This computer's address on the local network (no packet is sent).
    pub fn local_ip() -> String {
        std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| {
                s.connect("10.254.254.254:9")?;
                s.local_addr()
            })
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| "127.0.0.1".into())
    }
}

/// Open a web or mail address in whatever the desktop uses for it.
pub fn open_address(url: &str) -> Result<(), String> {
    use std::process::Command;
    let url = url.trim();
    if url.is_empty() {
        return Err("No address.".into());
    }
    let r = if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else if cfg!(windows) {
        // the shell's own "open" (cmd's start would cut the address at an &)
        crate::sys::command("rundll32").arg("url.dll,FileProtocolHandler").arg(url).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
    r.map(|_| ()).map_err(|_| "No web browser is set up on this computer.".to_string())
}

#[cfg(test)]
mod save_tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bpss-save-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    // D10-09
    #[cfg(unix)]
    #[test]
    fn saving_keeps_links_and_permissions() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let d = dir("links");
        let real = d.join("real.png");
        std::fs::write(&real, b"old").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        let link = d.join("link.png");
        std::os::unix::fs::symlink("real.png", &link).unwrap();
        atomic_write(&link, b"new").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link was replaced");
        assert_eq!(std::fs::read(&real).unwrap(), b"new");
        assert_eq!(std::fs::metadata(&real).unwrap().mode() & 0o777, 0o600, "permissions changed");
        // a hard link keeps showing the same file
        let hard = d.join("hard.png");
        std::fs::hard_link(&real, &hard).unwrap();
        atomic_write(&real, b"newer").unwrap();
        assert_eq!(std::fs::read(&hard).unwrap(), b"newer");
        // a link to a file that isn't there yet: written where it points
        std::os::unix::fs::symlink("later.png", d.join("dangling.png")).unwrap();
        atomic_write(&d.join("dangling.png"), b"x").unwrap();
        assert_eq!(std::fs::read(d.join("later.png")).unwrap(), b"x");
        // a folder isn't a file
        let e = atomic_write(&d, b"x").unwrap_err();
        assert!(e.contains("isn't a plain file"), "{e}");
        // nothing left behind
        assert!(!std::fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".saving")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn errors_are_plain() {
        let e = atomic_write(Path::new("/no/such/folder/x.png"), b"x").unwrap_err();
        assert!(!e.contains("os error"), "{e}");
        assert!(e.contains("isn't there"), "{e}");
    }
}
