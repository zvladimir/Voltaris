//! Files the application writes for the user's sake: a folder that keeps what is needed to
//! understand a bug, and an exported picture. They need no window, so they are tested here.

use std::path::{Path, PathBuf};

use base64::Engine as _;

use crate::{Core, CoreError, Result};

/// How many of the last lines of the interface log go to a bug report.
pub const BUG_LOG_LINES: usize = 2000;

/// The last `max` lines of `text`.
pub fn tail_lines(text: &str, max: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max);
    let mut out = lines[start..].join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Makes the folder `root/<stamp>` (the stamp comes from the interface, so only digits, `-` and
/// `_` are kept). When it exists already, `-2`, `-3`, … is added, so no report is overwritten.
pub fn new_bug_dir(root: &Path, stamp: &str) -> std::io::Result<PathBuf> {
    let clean: String = stamp
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '-' | '_'))
        .take(32)
        .collect();
    let clean = if clean.is_empty() {
        "report".to_owned()
    } else {
        clean
    };
    std::fs::create_dir_all(root)?;
    for n in 1.. {
        let name = if n == 1 {
            clean.clone()
        } else {
            format!("{clean}-{n}")
        };
        let dir = root.join(name);
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!("the loop ends with a folder or an error")
}

/// A bug report: what the user wrote, the interface log and a screenshot.
pub struct BugReport<'a> {
    /// Names the folder (see [`new_bug_dir`]).
    pub stamp: &'a str,
    pub note: &'a str,
    /// The whole interface log; its tail is kept.
    pub log: &'a str,
    /// A base64 PNG of the window.
    pub screenshot: Option<&'a str>,
}

impl Core {
    /// Keeps what is needed to understand a bug in a new folder under `root`: a copy of the
    /// project, the tail of the interface log, the screenshot and the user's line. Nothing is sent
    /// anywhere. Returns the folder.
    pub fn capture_bug(&self, root: &Path, report: &BugReport<'_>) -> Result<PathBuf> {
        let dir = new_bug_dir(root, report.stamp).map_err(CoreError::internal)?;
        self.save_copy(&dir.join("project.voltaris"))?;
        std::fs::write(
            dir.join("voltaris-ui.log"),
            tail_lines(report.log, BUG_LOG_LINES),
        )
        .map_err(CoreError::internal)?;
        if let Some(png) = report.screenshot {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(png.trim())
                .map_err(CoreError::internal)?;
            std::fs::write(dir.join("screenshot.png"), bytes).map_err(CoreError::internal)?;
        }
        let note = report.note.trim();
        if !note.is_empty() {
            std::fs::write(dir.join("note.txt"), format!("{note}\n"))
                .map_err(CoreError::internal)?;
        }
        Ok(dir)
    }
}

/// Writes an exported picture (base64 of the PNG or SVG bytes) to `path`, the file the user chose
/// in the save dialog. Only `.png` and `.svg` files are written.
pub fn write_export(path: &Path, data: &str) -> Result<()> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if !matches!(extension.as_deref(), Some("png" | "svg")) {
        return Err(CoreError::internal("only .png and .svg files are exported"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(CoreError::internal)?;
    std::fs::write(path, bytes).map_err(CoreError::internal)
}

#[cfg(test)]
mod tests {
    use voltaris_jobs::{Config, Manager, WorkerSpec};

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("voltaris-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    #[test]
    fn tail_keeps_the_last_lines() {
        assert_eq!(tail_lines("a\nb\nc\n", 2), "b\nc\n");
        assert_eq!(tail_lines("a\nb", 5), "a\nb\n");
        assert_eq!(tail_lines("", 5), "");
    }

    #[test]
    fn bug_folders_do_not_overwrite_each_other() {
        let root = temp("bugs");
        let first = new_bug_dir(&root, "2026-11-03_10-15").unwrap();
        let second = new_bug_dir(&root, "2026-11-03_10-15").unwrap();
        let odd = new_bug_dir(&root, "../x/\\y").unwrap();
        assert_eq!(first.file_name().unwrap(), "2026-11-03_10-15");
        assert_eq!(second.file_name().unwrap(), "2026-11-03_10-15-2");
        // Path characters are dropped: the folder stays inside the root.
        assert_eq!(odd.parent().unwrap(), root);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bug_report_keeps_the_project_log_screenshot_and_note() {
        let root = temp("report");
        let core = Core::new(Manager::new(Config::new(WorkerSpec::new("unused")), |_| {}));
        let log = (0..3000)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let png = base64::engine::general_purpose::STANDARD.encode(b"not really a png");
        let dir = core
            .capture_bug(
                &root,
                &BugReport {
                    stamp: "s1",
                    note: "  it broke  ",
                    log: &log,
                    screenshot: Some(&png),
                },
            )
            .unwrap();
        assert!(dir.join("project.voltaris").is_file());
        assert_eq!(
            std::fs::read(dir.join("screenshot.png")).unwrap(),
            b"not really a png"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("note.txt")).unwrap(),
            "it broke\n"
        );
        let kept = std::fs::read_to_string(dir.join("voltaris-ui.log")).unwrap();
        assert_eq!(kept.lines().count(), BUG_LOG_LINES);
        assert!(kept.ends_with("line 2999\n"));
        // No screenshot and no note: only the project and the log.
        let bare = core
            .capture_bug(
                &root,
                &BugReport {
                    stamp: "s2",
                    note: " ",
                    log: "",
                    screenshot: None,
                },
            )
            .unwrap();
        assert!(!bare.join("screenshot.png").exists() && !bare.join("note.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_png_and_svg_pictures_are_written() {
        let root = temp("export");
        std::fs::create_dir_all(&root).unwrap();
        let data = base64::engine::general_purpose::STANDARD.encode(b"<svg/>");
        write_export(&root.join("a.SVG"), &data).unwrap();
        assert_eq!(std::fs::read(root.join("a.SVG")).unwrap(), b"<svg/>");
        assert!(write_export(&root.join("a.txt"), &data).is_err());
        assert!(write_export(&root.join("noext"), &data).is_err());
        assert!(write_export(&root.join("b.png"), "***not base64***").is_err());
        assert!(!root.join("b.png").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
