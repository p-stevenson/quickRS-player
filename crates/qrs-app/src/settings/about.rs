//! The About page (P20.1, D36; P35.3, D92; new in quickRS): this version and the log file, a desktop shortcut, the
//! first-time setup again and Reset all settings… (asks first), and your data's backups with Restore (P54.39c, D594).

use eframe::egui;
use egui::{Align2, Rect, Ui, pos2, vec2};
use qrs_ui::paint;
use qrs_ui::text::{self, Style};
use qrs_ui::theme::t;
use qrs_ui::units::px;
use qrs_ui::widgets::{self, ButtonStyle};

use super::{Confirm, SettingsView, caption_lines, snap};
use crate::state::AppState;

const LOG: &str = "What quickRS did since it started, and any error it met. It stays on this computer.";
const SHORTCUT: &str =
    "quickRS where you start your other programs from. Make it again if you move quickRS's folder.";

impl SettingsView {
    pub(super) fn draw_about(&mut self, ui: &mut Ui, st: &mut AppState, body: Rect) -> f32 {
        let th = t();
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let (gap, pad) = (px(24.0), px(22.0));
        let colw = snap((body.width() - gap) / 2.0);
        let wd = colw - 2.0 * pad;
        let hh = Self::h_heading(&ctx);
        let cap = Style::new(13.0, 500, th.caption);
        let bh = px(46.0);
        let button = ButtonStyle {
            size: 14.0,
            r: Some(14.0),
            ..Default::default()
        };
        // this version and the log file; beside it a desktop shortcut (P54.39d, D612: Windows; Linux's app-menu
        // entry, P54.43, D672; the key says when there's one already)
        let log = text::wrap(&ctx, LOG, cap, wd);
        let short = text::wrap(&ctx, SHORTCUT, cap, wd);
        let words_h = log.len().max(short.len()) as f32 * px(19.0);
        let h = 2.0 * pad + hh + px(34.0) + words_h + px(14.0) + bh;
        let card = Rect::from_min_size(body.min, vec2(colw, h));
        paint::card(&p, card, 24.0, false);
        let x = card.min.x + pad;
        let y = self.heading(&p, "QUICKRS", x, card.min.y + pad, None, "", "");
        text::draw(
            &p,
            &format!("Version {}", env!("CARGO_PKG_VERSION")),
            pos2(x, y),
            Align2::LEFT_TOP,
            Style::new(17.0, 800, th.text),
            Some(wd),
        );
        caption_lines(&p, LOG, x, y + px(34.0), wd, 13.0, log.len());
        let label = "Show the log file";
        let bw = widgets::button_width(&ctx, label, "", 14.0, false);
        let by = card.max.y - pad - bh;
        self.button(
            ui,
            Rect::from_min_size(pos2(x, by), vec2(bw, bh)),
            label,
            "",
            "showlog",
            button,
        );
        if crate::shortcut::OFFERED {
            let card = card.translate(vec2(colw + gap, 0.0));
            paint::card(&p, card, 24.0, false);
            let x = card.min.x + pad;
            let linux = cfg!(target_os = "linux");
            let title = if linux { "APP MENU" } else { "DESKTOP SHORTCUT" };
            let y = self.heading(&p, title, x, card.min.y + pad, None, "", "");
            caption_lines(&p, SHORTCUT, x, y, wd, 13.0, short.len());
            let label = match (linux, crate::shortcut::exists()) {
                (false, true) => "Make the desktop shortcut again",
                (false, false) => "Create desktop shortcut",
                (true, true) => "Update quickRS in the app menu",
                (true, false) => "Add quickRS to the app menu",
            };
            let bw = widgets::button_width(&ctx, label, "", 14.0, false).min(wd);
            self.button(
                ui,
                Rect::from_min_size(pos2(x, by), vec2(bw, bh)),
                label,
                "",
                "shortcut",
                button,
            );
        }
        // the first-time setup again (P23.14; at the panel's top before P35.3) and Reset all (P35.7), side by side
        let top = card.max.y + gap;
        let setup_words = "The welcome's steps again: your songs and RS's keys, your guitar, and the extras (the \
                           look, the note widget, low latency). Nothing changes until you change it.";
        let reset_words = "Every page back to its defaults. Kept: your song folders, RS's keys, \
                           scores and each input's level check. It asks first.";
        let sl = text::wrap(&ctx, setup_words, cap, wd);
        let rl = text::wrap(&ctx, reset_words, cap, wd);
        let h = 2.0 * pad + hh + sl.len().max(rl.len()) as f32 * px(19.0) + px(14.0) + bh;
        for (i, (title, words, n, label, action, danger)) in [
            (
                "FIRST-TIME SETUP",
                setup_words,
                sl.len(),
                "Run the first-time setup again",
                "firstsetup",
                false,
            ),
            (
                "RESET",
                reset_words,
                rl.len(),
                "Reset all settings\u{2026}",
                "reset:all",
                true,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let card = Rect::from_min_size(pos2(body.min.x + i as f32 * (colw + gap), top), vec2(colw, h));
            paint::card(&p, card, 24.0, false);
            let cx = card.min.x + pad;
            let cy = self.heading(&p, title, cx, card.min.y + pad, None, "", "");
            caption_lines(&p, words, cx, cy, wd, 13.0, n);
            let bw = widgets::button_width(&ctx, label, "", 14.0, false);
            self.button(
                ui,
                Rect::from_min_size(pos2(cx, card.max.y - pad - bh), vec2(bw, bh)),
                label,
                "",
                action,
                ButtonStyle {
                    size: 14.0,
                    r: Some(14.0),
                    danger,
                    ..Default::default()
                },
            );
        }
        self.draw_backups(ui, st, body, top + h + gap)
    }

    /// Your data's backups (P54.39c, D594): what's kept and when, the newest few each with Restore… (asks first),
    /// and the folder. Returns the bottom.
    fn draw_backups(&mut self, ui: &mut Ui, st: &mut AppState, body: Rect, top: f32) -> f32 {
        let th = t();
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let (gap, pad) = (px(24.0), px(22.0));
        let colw = snap((body.width() - gap) / 2.0);
        let w = 2.0 * colw + gap;
        let wd = w - 2.0 * pad;
        let hh = Self::h_heading(&ctx);
        let stale = self
            .backups
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() > std::time::Duration::from_secs(3));
        if stale {
            self.backups = Some((
                std::time::Instant::now(),
                qrs_library::backup::list(&st.data.backups()),
            ));
        }
        let list: Vec<qrs_library::backup::Backup> = self
            .backups
            .as_ref()
            .map(|b| b.1.iter().take(SHOWN).cloned().collect())
            .unwrap_or_default();
        let cap = Style::new(13.0, 500, th.caption);
        let lines = text::wrap(&ctx, BACKUPS, cap, wd);
        let (bh, rh) = (px(46.0), px(44.0));
        let rows_h = if list.is_empty() {
            px(24.0)
        } else {
            list.len() as f32 * rh
        };
        let card = Rect::from_min_size(
            pos2(body.min.x, top),
            vec2(
                w,
                2.0 * pad + hh + lines.len() as f32 * px(19.0) + px(12.0) + rows_h + px(12.0) + bh,
            ),
        );
        paint::card(&p, card, 24.0, false);
        let x = card.min.x + pad;
        let y = self.heading(&p, "YOUR DATA · BACKUPS", x, card.min.y + pad, None, "", "");
        let mut y = caption_lines(&p, BACKUPS, x, y, wd, 13.0, lines.len()) + px(12.0);
        if list.is_empty() {
            text::draw(
                &p,
                "No backups yet: the first is made today.",
                pos2(x, y),
                Align2::LEFT_TOP,
                Style::new(14.0, 600, th.text_2),
                Some(wd),
            );
            y += px(24.0);
        }
        for (i, b) in list.iter().enumerate() {
            let label = "Restore\u{2026}";
            let bw = widgets::button_width(&ctx, label, "", 13.0, false);
            text::draw(
                &p,
                &b.label(),
                pos2(x, y + rh / 2.0),
                Align2::LEFT_CENTER,
                Style::new(14.0, 600, th.text),
                Some(wd - bw - px(16.0)),
            );
            let name = b
                .dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.button(
                ui,
                Rect::from_min_size(pos2(x + wd - bw, y + (rh - px(36.0)) / 2.0), vec2(bw, px(36.0))),
                label,
                "",
                &format!("backups:ask:{name}"),
                ButtonStyle {
                    size: 13.0,
                    r: Some(12.0),
                    plain: i > 0,
                    ..Default::default()
                },
            );
            y += rh;
        }
        y += px(12.0);
        let label = "Open the backups folder";
        let bw = widgets::button_width(&ctx, label, "", 14.0, false);
        self.button(
            ui,
            Rect::from_min_size(pos2(x, y), vec2(bw, bh)),
            label,
            "",
            "backups:open",
            ButtonStyle {
                size: 14.0,
                r: Some(14.0),
                ..Default::default()
            },
        );
        card.max.y
    }

    /// `backups:ask:<folder>` (asks first), `backups:do:<folder>` (restores, then quickRS starts again), `open`.
    pub(super) fn backups_act(&mut self, st: &mut AppState, arg: &str) {
        let (what, name) = arg.split_once(':').unwrap_or((arg, ""));
        let find = |st: &AppState| {
            qrs_library::backup::list(&st.data.backups())
                .into_iter()
                .find(|b| b.dir.file_name().is_some_and(|n| n.to_string_lossy() == name))
        };
        match what {
            "open" => {
                let dir = st.data.backups();
                let _ = std::fs::create_dir_all(&dir);
                crate::saved::open_dir(&dir);
            }
            "ask" => {
                let Some(b) = find(st) else { return };
                let files: Vec<String> = b
                    .files
                    .iter()
                    .map(|(f, _)| f.rsplit('/').next().unwrap_or(f).to_string())
                    .collect();
                self.confirm = Some(Confirm {
                    title: "Restore this backup?".into(),
                    text: format!(
                        "{}. Puts back {} as they were then; anything since (scores, settings, favourites) goes. What's \
                         there now is backed up first, so this can be undone the same way. quickRS starts again.",
                        b.label(),
                        files.join(", ")
                    ),
                    action: format!("backups:do:{name}"),
                    ok: "Restore",
                });
            }
            "do" => {
                let Some(b) = find(st) else { return };
                match crate::state::restore_backup(st, &b) {
                    Ok(n) => self.say(format!("Restored {n} files: quickRS is starting again")),
                    Err(e) => self.say(format!("Couldn't restore: {e}")),
                }
                self.backups = None;
            }
            _ => {}
        }
    }
}

/// Backups shown on About (the folder holds more: the last 7 days and the last few before new versions and restores).
const SHOWN: usize = 6;

const BACKUPS: &str = "quickRS copies your settings, scores and bests once a day (the \
    last 7 days are kept) and before a new version's first start. If something goes wrong (a damaged file, a mistake) \
    restore one: quickRS starts again with it. Your songs and keys aren't touched.";

/// The log file in its folder.
pub(super) fn show_log() {
    match crate::applog::path() {
        Some(p) if p.exists() => crate::saved::reveal(&p),
        Some(p) => {
            if let Some(dir) = p.parent() {
                crate::saved::open_dir(dir);
            }
        }
        None => {}
    }
}
