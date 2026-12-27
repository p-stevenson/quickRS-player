//! Showing a file or folder in Explorer / Finder, and the "Saved" notice over the page when a file has just been
//! written (the tab's PDF): its name, its folder and a key that opens it.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use qrs_ui::paint::{self, Fill};
use qrs_ui::text::{self, Style};
use qrs_ui::theme::t;
use qrs_ui::units::px;
use qrs_ui::widgets::{self, ButtonStyle};

use crate::state::AppState;

/// How long the "Saved" notice stays (hovering it keeps it).
const SAVED_FOR: Duration = Duration::from_secs(10);

/// The last file saved and when (the notice).
#[derive(Default)]
pub struct Saved(Option<(PathBuf, Instant)>);

impl Saved {
    /// A file just saved: the notice comes up.
    pub fn show(&mut self, file: PathBuf) {
        self.0 = Some((file, Instant::now()));
    }

    #[cfg(feature = "shots")]
    /// Screenshots: what a shot staged goes (before the next is staged).
    pub fn clear(&mut self) {
        self.0 = None;
    }
}

// -- showing it in Explorer / Finder ----------------------------------------------------------------------------------

/// The systems quickRS opens folders on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Windows,
    Mac,
    Other,
}

impl Os {
    pub const HERE: Os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Mac
    } else {
        Os::Other
    };
}

/// A command that shows a folder: the program and its arguments. On Windows they're `raw`: Explorer reads its own
/// command line (not the C runtime's way), so `/select,` and the quoted path must reach it exactly as built here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenCmd {
    pub program: &'static str,
    pub args: Vec<String>,
    pub raw: bool,
}

/// A path as Explorer wants it: backslashes only, no `\\?\` prefix, no trailing backslash (but a drive's `C:\`).
fn explorer_path(p: &Path) -> String {
    let mut s = p.to_string_lossy().replace('/', "\\");
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        s = format!(r"\\{rest}");
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest.to_string();
    }
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    s
}

/// The command that shows `target` on `os`: with `select`, its folder with it selected (Explorer's `/select,`,
/// Finder's `open -R`); else the folder `target` itself. `target` should be absolute.
///
/// P23.13: the "Saved" notice's Open folder went to the wrong place. Its argument was `/select,C:\...\quickRS
/// Recordings\x.wav`; Rust quotes an argument holding a space whole (`"/select,C:\...x.wav"`), which Explorer
/// doesn't take apart, so it opened its default folder. Explorer wants `/select,"C:\...x.wav"`, raw.
pub fn open_cmd(os: Os, target: &Path, select: bool) -> OpenCmd {
    match os {
        Os::Windows => {
            let p = explorer_path(target);
            OpenCmd {
                program: "explorer",
                args: vec![if select {
                    format!("/select,\"{p}\"")
                } else {
                    format!("\"{p}\"")
                }],
                raw: true,
            }
        }
        Os::Mac => {
            let p = target.to_string_lossy().into_owned();
            OpenCmd {
                program: "open",
                args: if select { vec!["-R".into(), p] } else { vec![p] },
                raw: false,
            }
        }
        Os::Other => {
            let dir = if select {
                target.parent().unwrap_or(target)
            } else {
                target
            };
            OpenCmd {
                program: "xdg-open",
                args: vec![dir.to_string_lossy().into_owned()],
                raw: false,
            }
        }
    }
}

fn spawn(cmd: &OpenCmd) -> io::Result<()> {
    let mut c = std::process::Command::new(cmd.program);
    #[cfg(windows)]
    if cmd.raw {
        use std::os::windows::process::CommandExt;
        for a in &cmd.args {
            c.raw_arg(a);
        }
    } else {
        c.args(&cmd.args);
    }
    #[cfg(not(windows))]
    c.args(&cmd.args);
    c.spawn().map(|_| ())
}

/// Show a saved file in its folder, selected (Explorer, Finder); its folder when the file's gone.
pub fn reveal(file: &Path) {
    let file = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
    if file.is_file() {
        if let Err(e) = spawn(&open_cmd(Os::HERE, &file, true)) {
            crate::applog::write(&format!("couldn't show {}: {e}", file.display()));
        }
    } else if let Some(dir) = file.parent() {
        open_dir(dir);
    }
}

/// Open a file in the program the system has for it (a PDF in the reader).
pub fn open_file(file: &Path) {
    let file = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
    if let Err(e) = spawn(&open_cmd(Os::HERE, &file, false)) {
        crate::applog::write(&format!("couldn't open {}: {e}", file.display()));
    }
}

/// Open a folder (made first if it isn't there yet).
pub fn open_dir(dir: &Path) {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let _ = std::fs::create_dir_all(&dir);
    if let Err(e) = spawn(&open_cmd(Os::HERE, &dir, false)) {
        crate::applog::write(&format!("couldn't open {}: {e}", dir.display()));
    }
}

/// The "Saved" notice over the page (bottom centre of `area`, above `bottom_gap`): the file's name, the folder, and Open folder (a click anywhere on it opens the folder too). Gone after 10 s unless hovered.
pub fn saved_notice(ui: &Ui, st: &mut AppState, area: Rect, bottom_gap: f32) {
    let Some((path, at)) = st.saved.0.clone() else {
        return;
    };
    let th = t();
    let ctx = ui.ctx().clone();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let dir = path.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let title = Style::new(15.0, 800, th.text);
    let cap = Style::new(12.0, 500, th.caption);
    // (a document, the tab's PDF: Open opens it; a click elsewhere on the card still shows its folder)
    let doc = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    let open_label = if doc { "Open" } else { "Open folder" };
    let bw = widgets::button_width(&ctx, open_label, "", 13.0, false);
    let text_w = text::width(&ctx, &format!("Saved: {name}"), title)
        .max(text::width(&ctx, &dir, cap) + px(60.0))
        .min(area.width() - px(160.0) - bw);
    let w = px(20.0) + text_w + px(16.0) + bw + px(16.0);
    let h = px(64.0);
    let r = Rect::from_min_size(
        pos2(area.center().x - w / 2.0, area.max.y - bottom_gap - h),
        vec2(w, h),
    );
    let card = widgets::interact(ui, r, "saved-card", Sense::click());
    if at.elapsed() > SAVED_FOR && !card.hovered() {
        st.saved.0 = None;
        return;
    }
    ctx.request_repaint_after(Duration::from_millis(250));
    let p = ui.painter();
    paint::raised(p, r, Some(16.0), 4.0, Fill::Base, 0.0);
    let x = r.min.x + px(20.0);
    text::draw(
        p,
        &format!("Saved: {name}"),
        pos2(x, r.min.y + px(22.0)),
        Align2::LEFT_CENTER,
        title,
        Some(text_w),
    );
    text::draw(
        p,
        &dir,
        pos2(x, r.min.y + px(44.0)),
        Align2::LEFT_CENTER,
        cap,
        Some(text_w),
    );
    let b = Rect::from_min_size(
        pos2(r.max.x - px(16.0) - bw, r.center().y - px(18.0)),
        vec2(bw, px(36.0)),
    );
    let open = widgets::button(
        ui,
        b,
        "saved-open",
        open_label,
        "",
        ButtonStyle {
            primary: true,
            size: 13.0,
            r: Some(12.0),
            ..Default::default()
        },
    );
    if card.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if doc && open.clicked() {
        open_file(&path);
        st.saved.0 = None;
    } else if open.clicked() || card.clicked() {
        reveal(&path);
        st.saved.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explorer_gets_select_and_the_path_quoted_apart() {
        let f = Path::new(
            r"C:\Users\arpan\Music\quickRS Recordings\Knockin' on Heaven's Door - quickRS 2026-10-29 14-03-22.wav",
        );
        let c = open_cmd(Os::Windows, f, true);
        assert_eq!(c.program, "explorer");
        assert!(c.raw, "Explorer's argument must reach it exactly as built");
        assert_eq!(
            c.args,
            vec![format!(r#"/select,"{}""#, f.display())],
            "one argument: /select, then the whole path in quotes"
        );
        // non-ASCII kept as it is
        let f = Path::new(r"D:\Música\Sigur Rós\日本 - quickRS.wav");
        assert_eq!(
            open_cmd(Os::Windows, f, true).args,
            vec![r#"/select,"D:\Música\Sigur Rós\日本 - quickRS.wav""#.to_string()]
        );
        // forward slashes (a config.json written by hand) and the verbatim prefix are what Explorer can't read
        assert_eq!(
            open_cmd(Os::Windows, Path::new("C:/My Recs/a b.wav"), true).args,
            vec![r#"/select,"C:\My Recs\a b.wav""#.to_string()]
        );
        assert_eq!(
            open_cmd(Os::Windows, Path::new(r"\\?\C:\My Recs\a.wav"), true).args,
            vec![r#"/select,"C:\My Recs\a.wav""#.to_string()]
        );
        assert_eq!(
            open_cmd(Os::Windows, Path::new(r"\\?\UNC\nas\share\a.wav"), true).args,
            vec![r#"/select,"\\nas\share\a.wav""#.to_string()]
        );
        // a folder: just the folder, quoted, without a trailing backslash (a drive's root keeps its own)
        assert_eq!(
            open_cmd(
                Os::Windows,
                Path::new(r"C:\Users\arpan\Music\quickRS Recordings\"),
                false
            )
            .args,
            vec![r#""C:\Users\arpan\Music\quickRS Recordings""#.to_string()]
        );
        assert_eq!(
            open_cmd(Os::Windows, Path::new(r"E:\"), false).args,
            vec![r#""E:\""#.to_string()]
        );
    }

    #[test]
    fn finder_and_xdg_get_the_path_as_one_argument() {
        let f = Path::new("/Users/me/Music/quickRS Recordings/Knockin' on Heaven's Door - quickRS.wav");
        let c = open_cmd(Os::Mac, f, true);
        assert_eq!((c.program, c.raw), ("open", false));
        assert_eq!(c.args, vec!["-R".to_string(), f.to_string_lossy().into_owned()]);
        let d = Path::new("/Users/me/Music/quickRS Recordings");
        assert_eq!(
            open_cmd(Os::Mac, d, false).args,
            vec![d.to_string_lossy().into_owned()]
        );
        let c = open_cmd(Os::Other, f, true);
        assert_eq!(c.program, "xdg-open");
        assert_eq!(c.args, vec![d.to_string_lossy().into_owned()], "its folder");
    }
}
