//! A recovery copy of the picture (D10-04): written every two minutes while there are unsaved
//! changes, removed on save or a normal close, and offered back at the next start if Draw
//! stopped without either. One file per running Draw, named by its process number, in Draw's
//! settings folder; OpenRaster, so layers and text come back as they were.

use folio_draw_engine::doc::Doc;
use folio_draw_engine::files::{self, Format};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often the copy is written while there are unsaved changes.
pub const EVERY: Duration = Duration::from_secs(120);

fn dir() -> PathBuf {
    folio_kit::platform::config_dir("folio-draw").join("recovery")
}

fn mine() -> PathBuf {
    dir().join(format!("{}.ora", folio_kit::platform::process_id()))
}

/// Write this Draw's copy, with the name of the file it came from beside it.
pub fn write(doc: &mut Doc, from: Option<&Path>) -> Result<(), String> {
    let d = dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let bytes = files::save(doc, Format::OpenRaster, [255, 255, 255]);
    let p = mine();
    folio_kit::platform::atomic_write(&p, &bytes)?;
    let name = from.map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    folio_kit::platform::atomic_write(&p.with_extension("txt"), name.as_bytes())
}

/// Remove this Draw's copy (saved, or closed on purpose).
pub fn clear() {
    let p = mine();
    let _ = std::fs::remove_file(&p);
    let _ = std::fs::remove_file(p.with_extension("txt"));
}

/// A copy left by a Draw that is no longer running.
#[derive(Clone, Debug)]
pub struct Left {
    pub copy: PathBuf,
    /// The file the picture came from ("" when it had never been saved).
    pub from: String,
    /// When the copy was written, as the file page shows times.
    pub when: String,
}

/// The copies left behind by Draws that stopped without saving, newest first.
pub fn left_behind() -> Vec<Left> {
    let mut v: Vec<(Option<std::time::SystemTime>, Left)> = vec![];
    let Ok(rd) = std::fs::read_dir(dir()) else { return vec![] };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().map(|x| x != "ora").unwrap_or(true) {
            continue;
        }
        let pid: Option<u32> = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse().ok());
        if pid.map(|n| n == folio_kit::platform::process_id() || folio_kit::platform::process_alive(n)).unwrap_or(false) {
            continue;
        }
        let from = std::fs::read_to_string(p.with_extension("txt")).unwrap_or_default();
        let t = e.metadata().ok().and_then(|m| m.modified().ok());
        v.push((t, Left { copy: p, from, when: t.map(folio_kit::files::format_time).unwrap_or_default() }));
    }
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|x| x.1).collect()
}

/// Throw a left-behind copy away.
pub fn discard(l: &Left) {
    let _ = std::fs::remove_file(&l.copy);
    let _ = std::fs::remove_file(l.copy.with_extension("txt"));
}
