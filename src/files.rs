//! Where drawing JSON and STEP files live.
//!
//! A project folder keeps its files in its root, or drawing JSON in a `json`
//! subfolder and STEP files in a `step` subfolder. A drawing's "step_file" is
//! looked for relative to the drawing's folder, then by its file name in that
//! folder and its `step` subfolder, and (for a drawing in a `json` folder) in
//! the project folder above and its `step` subfolder.

use std::path::{Path, PathBuf};

/// Subfolder of a project folder holding drawing JSON.
pub const JSON_DIR: &str = "json";
/// Subfolder of a project folder holding STEP files.
pub const STEP_DIR: &str = "step";

/// The project folder of a file in `dir`: the folder above a `json` or `step`
/// folder, else `dir` itself.
pub fn project_dir(dir: &Path) -> &Path {
    match (dir.file_name().and_then(|n| n.to_str()), dir.parent()) {
        (Some(JSON_DIR | STEP_DIR), Some(p)) => p,
        _ => dir,
    }
}

/// Folders a drawing in `dir` finds its STEP file in by name, in order.
fn step_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![dir.to_path_buf(), dir.join(STEP_DIR)];
    // "." or "json/..": its real name tells whether it is a json folder
    let full = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let proj = project_dir(&full);
    if proj != full.as_path() {
        out.push(proj.to_path_buf());
        out.push(proj.join(STEP_DIR));
    }
    out
}

/// The STEP file `step_file` of a drawing in folder `dir`: the path as given
/// (relative to `dir`, or absolute) if it is there, else the first file of its
/// name in the places a project keeps STEP files; `None` when there is none.
pub fn find_step(dir: &Path, step_file: &str) -> Option<PathBuf> {
    let given = dir.join(step_file);
    if given.is_file() {
        return Some(given);
    }
    let name = Path::new(step_file).file_name()?;
    step_dirs(dir).into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// `find_step`, or the path as given (so errors name it) when it isn't found.
pub fn step_path(dir: &Path, step_file: &str) -> PathBuf {
    find_step(dir, step_file).unwrap_or_else(|| dir.join(step_file))
}

/// The folder a new drawing for `step` goes in: the project's `json` folder
/// when the STEP file is in a `step` folder (made if need be), else the STEP
/// file's own folder.
pub fn drawing_dir_for(step: &Path) -> PathBuf {
    let dir = step.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let full = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    if full.file_name().and_then(|n| n.to_str()) == Some(STEP_DIR) {
        // beside the step folder: "step/x.step" -> "json", "/p/step/x.step" -> "/p/json"
        let j = if dir.file_name().and_then(|n| n.to_str()) == Some(STEP_DIR) { project_dir(dir).join(JSON_DIR) } else { project_dir(&full).join(JSON_DIR) };
        if std::fs::create_dir_all(&j).is_ok() {
            return j;
        }
    }
    dir.to_path_buf()
}

/// What a drawing in `dir` writes as "step_file" for `step`: its file name
/// when that finds it, else its path relative to `dir` (absolute if there is none).
pub fn step_ref(dir: &Path, step: &Path) -> String {
    let (Ok(d), Ok(s)) = (dir.canonicalize(), step.canonicalize()) else { return step.to_string_lossy().to_string() };
    let name = s.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if find_step(&d, &name).and_then(|p| p.canonicalize().ok()).as_deref() == Some(s.as_path()) {
        return name;
    }
    relative(&d, &s)
}

/// `to` relative to the folder `from` (both absolute), with `/` separators.
pub fn relative(from: &Path, to: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let n = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = vec!["..".into(); a.len() - n];
    parts.extend(b[n..].iter().map(|c| c.as_os_str().to_string_lossy().to_string()));
    parts.join("/")
}

/// The folders of a served folder `root` holding files: itself and its `sub`
/// folder (`json` or `step`).
pub fn served_dirs(root: &Path, sub: &str) -> Vec<PathBuf> {
    vec![root.to_path_buf(), root.join(sub)]
}

/// Subfolder of a project folder the drawings' SVG files are written to.
pub const SVG_DIR: &str = "svg";

/// Where the SVG of the drawing JSON `json` goes: `<project>/svg/<stem>.svg`
/// (the project folder: above a `json` folder, else the JSON's own folder),
/// with the `svg` folder made if need be.
pub fn svg_path_for(json: &Path) -> Result<PathBuf, String> {
    let dir = json.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let full = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    // keep a relative path relative: "json/x.json" -> "svg/x.svg", "x.json" -> "svg/x.svg"
    let proj = if full.file_name().and_then(|n| n.to_str()) == Some(JSON_DIR) {
        if dir.file_name().and_then(|n| n.to_str()) == Some(JSON_DIR) { project_dir(dir).to_path_buf() } else { project_dir(&full).to_path_buf() }
    } else {
        dir.to_path_buf()
    };
    let out = proj.join(SVG_DIR);
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {}", out.display(), e))?;
    let stem = json.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "drawing".into());
    Ok(out.join(format!("{}.svg", stem)))
}
