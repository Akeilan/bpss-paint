//! Small per-OS services: printing and opening files. Each OS gets its own branch here.

use std::path::Path;
use std::process::Command;

/// A command for a console program that opens no console window of its own on Windows: Draw is a
/// window program there, so each one it started (PowerShell, cmd) would flash a window up.
pub fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

#[cfg(unix)]
pub fn print_pdf(path: &Path, copies: u32, printer: Option<&str>) -> Result<(), String> {
    // CUPS is the print system on Linux and macOS.
    let mut c = Command::new("lp");
    if let Some(p) = printer {
        c.arg("-d").arg(p);
    }
    c.arg("-n").arg(copies.max(1).to_string()).arg(path);
    match c.output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(_) => Err("Printing isn't available: the system's print service (CUPS) isn't installed.".into()),
    }
}

#[cfg(windows)]
pub fn print_pdf(path: &Path, copies: u32, printer: Option<&str>) -> Result<(), String> {
    // the PDF program's own print command (the shell's "print" / "printto" verbs), once a copy
    let p = path.display().to_string().replace('\'', "''");
    let verb = match printer {
        Some(n) => format!("Start-Process -FilePath '{p}' -Verb PrintTo -ArgumentList '\"{}\"' -WindowStyle Hidden", n.replace('\'', "''")),
        None => format!("Start-Process -FilePath '{p}' -Verb Print -WindowStyle Hidden"),
    };
    for _ in 0..copies.max(1) {
        let r = command("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &verb]).status();
        if !matches!(r, Ok(st) if st.success()) {
            return Err("Windows has no program set up to print PDF files. Save as PDF and print it from a PDF viewer.".into());
        }
    }
    Ok(())
}

#[cfg(not(any(unix, windows)))]
pub fn print_pdf(_path: &Path, _copies: u32, _printer: Option<&str>) -> Result<(), String> {
    Err("Printing isn't available on this system yet. Export to PDF and print that instead.".into())
}

#[cfg(unix)]
pub fn printers() -> Vec<String> {
    let mut out = Vec::new();
    let default = Command::new("lpstat").arg("-d").output().ok().and_then(|o| {
        let s = String::from_utf8_lossy(&o.stdout).to_string();
        s.split(':').nth(1).map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
    });
    if let Some(d) = &default {
        out.push(d.clone());
    }
    if let Ok(o) = Command::new("lpstat").arg("-a").output() {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some(name) = line.split_whitespace().next() {
                if !out.iter().any(|x| x == name) {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

#[cfg(windows)]
pub fn printers() -> Vec<String> {
    // the default printer first, then the rest
    let script = "$d = (Get-CimInstance Win32_Printer | Where-Object Default).Name; if ($d) { $d }; \
                  Get-CimInstance Win32_Printer | Where-Object { -not $_.Default } | ForEach-Object { $_.Name }";
    command("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

#[cfg(not(any(unix, windows)))]
pub fn printers() -> Vec<String> {
    Vec::new()
}

pub fn open_externally(path: &Path) -> Result<(), String> {
    let r = if cfg!(target_os = "macos") {
        Command::new("open").arg(path).spawn()
    } else if cfg!(windows) {
        // the shell's own "open" (cmd's start would read & and ^ in a name as its own)
        command("rundll32").arg("url.dll,FileProtocolHandler").arg(path).spawn()
    } else {
        Command::new("xdg-open").arg(path).spawn()
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}
