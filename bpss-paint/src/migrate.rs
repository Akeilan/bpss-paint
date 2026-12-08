//! The first start under the new name (1.16): the settings, recovery copies and backgrounds kept
//! under the old name are copied over, and the old folder is left as it was, so going back to an
//! older version loses nothing. File-type defaults made for the old desktop id move to this one.
use std::path::{Path, PathBuf};

/// This app's settings folder and desktop id before the BPSS rename.
const OLD_NAME: &str = "folio-draw";
const OLD_DESKTOP_ID: &str = "org.folio.Draw.desktop";
pub const NAME: &str = "bpss-paint";
pub const DESKTOP_ID: &str = "org.bpss.Paint.desktop";

pub fn run() {
    let new = bpss_kit::platform::config_dir(NAME);
    let old = bpss_kit::platform::config_dir(OLD_NAME);
    if !new.exists() && old.is_dir() {
        let _ = copy_tree(&old, &new);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    for f in [config.join("mimeapps.list"), data.join("applications/mimeapps.list")] {
        move_defaults(&f, OLD_DESKTOP_ID, DESKTOP_ID);
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type()?.is_dir() {
            copy_tree(&src, &dst)?;
        } else if e.file_type()?.is_file() {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// Point the file-type defaults in a mimeapps.list at `new` instead of `old`. True if it changed.
pub fn move_defaults(path: &Path, old: &str, new: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    if !text.contains(old) {
        return false;
    }
    let mut out = String::new();
    for line in text.lines() {
        match line.split_once('=') {
            Some((key, value)) if !line.trim_start().starts_with(['#', '[']) => {
                let mut ids: Vec<&str> = Vec::new();
                for id in value.trim().split(';').map(|i| if i == old { new } else { i }) {
                    if !id.is_empty() && !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                if !ids.is_empty() {
                    out.push_str(&format!("{key}={};\n", ids.join(";")));
                }
            }
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    let tmp = path.with_extension("bpss-new");
    std::fs::write(&tmp, out).and_then(|_| std::fs::rename(&tmp, path)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_move_to_the_new_id() {
        let d = std::env::temp_dir().join(format!("bpss-paint-mig-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("mimeapps.list");
        std::fs::write(&f, format!("[Default Applications]\nimage/png={OLD_DESKTOP_ID};gimp.desktop;\nimage/jpeg=eog.desktop\n[Added Associations]\nimage/gif={OLD_DESKTOP_ID};{DESKTOP_ID};\n")).unwrap();
        assert!(move_defaults(&f, OLD_DESKTOP_ID, DESKTOP_ID));
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.contains(&format!("image/png={DESKTOP_ID};gimp.desktop;")), "{t}");
        assert!(t.contains("image/jpeg=eog.desktop") && t.contains(&format!("image/gif={DESKTOP_ID};\n")), "{t}");
        assert!(!t.contains(OLD_DESKTOP_ID));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_are_copied_and_the_old_folder_kept() {
        let d = std::env::temp_dir().join(format!("bpss-paint-copy-{}", std::process::id()));
        let (old, new) = (d.join("old"), d.join("new"));
        std::fs::create_dir_all(old.join("recovery")).unwrap();
        std::fs::write(old.join("settings.txt"), "zoom=2\n").unwrap();
        std::fs::write(old.join("recovery/a.ora"), b"x").unwrap();
        copy_tree(&old, &new).unwrap();
        assert_eq!(std::fs::read_to_string(new.join("settings.txt")).unwrap(), "zoom=2\n");
        assert!(new.join("recovery/a.ora").is_file() && old.join("settings.txt").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }
}
