//! The Display page (port of settingsview.py `draw_display`, `tile_row`; rebuilt in P35.3, D92, trimmed in P54.5, D208:
//! the theme and string colours, notation's fine-tuning, the highway, the tiles' order, the quickRS Widget card, more
//! looks folded), and the classic look's Practice
//! page (`draw_practice`, the Python app's, for the parity shots: the new look's Timing replaces it). Library: library.rs.

use eframe::egui;
use egui::{Align2, CursorIcon, Rect, Sense, Ui, pos2, vec2};
use qrs_ui::anim;
use qrs_ui::icons::{self, Icon};
use qrs_ui::keys::{CapOn, keycap};
use qrs_ui::knobs;
use qrs_ui::paint::{self, Fill};
use qrs_ui::text::{self, Style};
use qrs_ui::theme::{self, t};
use qrs_ui::units::px;
use qrs_ui::widgets::{self, Segmented, interact};

use super::{SettingsView, TileDrag, centre_x, centre_y, line_h, snap};
use crate::player::tiles::{self, TILES};
use crate::state::AppState;

const THEMES: [(&str, &str); 3] = [
    ("midnight", "Midnight"),
    ("graphite", "Graphite"),
    ("daylight", "Daylight"),
];
/// The names of `text::TEXT_SIZES`.
const TEXT_SIZE_LABELS: [&str; 3] = ["Standard", "Large", "Larger"];
const KNOB_STYLES: [(&str, &str); 4] = [
    ("amp", "Amp gold"),
    ("pedal", "Pedal black"),
    ("chrome", "Chrome"),
    ("vintage", "Vintage"),
];
const NOTATIONS: [(&str, &str); 5] = [
    ("show", "Notation under the tab"),
    ("snap", "Snap to beats"),
    ("rests", "Rests"),
    ("beams", "Beams & ties"),
    ("triplets", "Triplets"),
];

pub(super) fn seg_opts<'a>(labels: &'a [&'a str], sel: usize) -> Segmented<'a> {
    let mut so = Segmented::new(labels, Some(sel));
    so.size = 14.0;
    so.r = 16.0;
    so.inner_r = 12.0;
    so.gap = 6.0;
    so
}

impl SettingsView {
    /// Display (P54.5, D208): what you set once about the look. LOOK (theme, string colours) and NOTATION's fine-tuning
    /// at the left; the HIGHWAY background and the SONG SCREEN's tile order at the right; the QUICKRS
    /// WIDGET card across; "More looks" folded (knobs, the highway's colours and boxes, the lyrics' next line, D83).
    /// Gone from here, each with one home now: notation on or off (N, Controls › View), the note tile's piano / neck
    /// and the tuner's face (their tiles), the tiles' switches (each tile folds on its own header), the highway's note
    /// size (P54.13, D441: the Highway key's card in a song, where its effect shows).
    pub(super) fn draw_display(&mut self, ui: &mut Ui, st: &mut AppState, body: Rect) -> f32 {
        let th = t();
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let (gap, pad) = (px(24.0), px(22.0));
        let colw = snap((body.width() - gap) / 2.0);
        let seg_h = px(44.0) + 2.0 * px(6.0);
        let hh = Self::h_heading(&ctx);
        let (x, wd) = (body.min.x + pad, colw - 2.0 * pad);
        // the look: the theme and string colours
        let look = Rect::from_min_size(
            body.min,
            vec2(
                colw,
                2.0 * pad
                    + 2.0 * (hh + seg_h)
                    + px(18.0)
                    + px(16.0)
                    + 2.0 * Self::h_switch("md", true)
                    + px(10.0),
            ),
        );
        paint::card(&p, look, 24.0, false);
        let y = self.heading(
            &p,
            "THEME",
            x,
            look.min.y + pad,
            Some(x + wd),
            "also the pick at the top of the sidebar",
            "",
        );
        let seg = Rect::from_min_size(pos2(x, y), vec2(wd, seg_h));
        let labels: Vec<&str> = THEMES.iter().map(|o| o.1).collect();
        let theme_now = theme::theme().key();
        let sel = THEMES.iter().position(|o| o.0 == theme_now).unwrap_or(0);
        let (_, clicked) = widgets::segmented(ui, seg, ("set-look", "theme"), &seg_opts(&labels, sel));
        if let Some(k) = clicked {
            self.acts.push(format!("theme:{}", THEMES[k].0));
        }
        // the text size (P54.7, D241): the words bigger, the layout as it is
        let y = self.heading(
            &p,
            "TEXT SIZE",
            x,
            seg.max.y + px(18.0),
            Some(x + wd),
            "bigger words everywhere",
            "",
        );
        let seg = Rect::from_min_size(pos2(x, y), vec2(wd, seg_h));
        let sizes = text::TEXT_SIZES;
        let sel = sizes.iter().position(|&p| p == text::text_size()).unwrap_or(0);
        let (_, clicked) = widgets::segmented(ui, seg, "set-textsize", &seg_opts(&TEXT_SIZE_LABELS, sel));
        if let Some(k) = clicked {
            self.acts.push(format!("textsize:{}", sizes[k]));
        }
        self.switch_row(
            ui,
            x,
            seg.max.y + px(16.0),
            wd,
            "String colours",
            "RS's string colours on the tab, tuner and neck",
            st.config.bool("string_colors", false),
            "toggle:string_colors:off",
            "md",
            "",
            700,
        );
        // the fretting finger RS charted on single notes (P54.10, D251): few songs have it
        self.switch_row(
            ui,
            x,
            seg.max.y + px(26.0) + Self::h_switch("md", true),
            wd,
            "Fretting fingers",
            "the finger RS charted, small beside single notes (few songs have it)",
            st.config.bool(crate::player::hints::FINGERS_KEY, true),
            &format!("toggle:{}:on", crate::player::hints::FINGERS_KEY),
            "md",
            "",
            700,
        );
        // notation: its fine-tuning, folded (on or off is N, or a song's Controls › View)
        let nota = st.config.get("notation").and_then(|v| v.as_object()).cloned();
        let nota_on = |k: &str| {
            nota.as_ref()
                .and_then(|m| m.get(k))
                .and_then(|v| v.as_bool())
                .unwrap_or(true)
        };
        let fine_open = self.folds.is_open("notation");
        let fine_n = NOTATIONS.len() - 1;
        let card_n = Rect::from_min_size(
            pos2(body.min.x, look.max.y + gap),
            vec2(
                colw,
                2.0 * pad
                    + hh
                    + px(widgets::FOLD_ROW_H)
                    + if fine_open {
                        px(12.0) + fine_n as f32 * (Self::h_switch("sm", false) + px(8.0)) - px(8.0)
                    } else {
                        0.0
                    }
                    + px(14.0)
                    + line_h(&ctx, 12.0),
            ),
        );
        paint::card(&p, card_n, 24.0, false);
        let mut y = self.heading(&p, "NOTATION", x, card_n.min.y + pad, None, "", "");
        let (h, open) = self.fold(
            ui,
            x - px(10.0),
            y,
            wd + px(20.0),
            "notation",
            "Fine-tune notation",
            "snap to beats \u{b7} rests \u{b7} beams & ties \u{b7} triplets",
        );
        y += h;
        if open {
            y += px(12.0);
            for (k, label) in &NOTATIONS[1..] {
                y += self.switch_row(
                    ui,
                    x + px(32.0),
                    y,
                    wd - px(32.0),
                    label,
                    "",
                    nota_on(k),
                    &format!("nota:{k}"),
                    "sm",
                    "",
                    600,
                ) + px(8.0);
            }
            y -= px(8.0);
        }
        text::draw(
            &p,
            "Notation on or off: N, or a song's Controls \u{203a} View.",
            pos2(x, y + px(14.0)),
            Align2::LEFT_TOP,
            Style::new(12.0, 500, th.caption),
            Some(wd),
        );
        let x2 = body.min.x + colw + gap + pad;
        // the song screen: the tiles in their order (drag a row by its grip to move the tile); each tile folds on
        // its own header (D91), so no switches here
        let order = tiles::tile_order(st);
        let (row_h, rgap) = (px(44.0), px(4.0));
        let n = order.len() as f32;
        let list_h = 2.0 * px(6.0) + n * row_h + (n - 1.0) * rgap;
        let card2 = Rect::from_min_size(
            pos2(body.min.x + colw + gap, body.min.y),
            vec2(colw, 2.0 * pad + hh + list_h),
        );
        paint::card(&p, card2, 24.0, false);
        let y2 = self.heading(
            &p,
            "SONG SCREEN",
            x2,
            card2.min.y + pad,
            Some(card2.max.x - pad),
            "the tiles' order  \u{b7}  drag to move",
            "",
        );
        let lst = Rect::from_min_size(pos2(x2, y2), vec2(wd, list_h));
        paint::well(&p, lst, 16.0);
        self.tile_list_y = lst.min.y;
        let drag_key = self.tile_drag.as_ref().map(|d| d.key);
        for (i, (k, _)) in order.iter().enumerate() {
            if drag_key == Some(*k) {
                continue; // drawn last, on top
            }
            let slot = px(6.0) + i as f32 * (row_h + rgap);
            let ry = anim::smooth(&ctx, ("srow", *k), slot, 0.05, None);
            self.tile_row(
                ui,
                st,
                Rect::from_min_size(
                    pos2(lst.min.x + px(6.0), lst.min.y + snap(ry)),
                    vec2(lst.width() - px(12.0), row_h),
                ),
                k,
                false,
            );
        }
        if let Some(d) = &self.tile_drag
            && let Some((k, _)) = order.iter().find(|o| o.0 == d.key).copied()
        {
            let r = Rect::from_min_size(
                pos2(lst.min.x + px(6.0), snap(d.y)),
                vec2(lst.width() - px(12.0), row_h),
            );
            self.tile_row(ui, st, r, k, true);
        }
        // the note widget window (its own page P52.3 - P54.5)
        let y = card_n.max.y.max(card2.max.y) + gap;
        self.anchor("widget", y, body);
        let y = self.draw_widget_card(ui, st, body, y) + gap;
        self.draw_more_looks(ui, st, body, y)
    }

    /// "More looks", folded (P54.5; D83 wanted one look): the knobs' style, the highway's note colours and box size,
    /// the lyrics' next line. Returns where the page ends.
    fn draw_more_looks(&mut self, ui: &mut Ui, st: &mut AppState, body: Rect, y: f32) -> f32 {
        let th = t();
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let seg_h = px(44.0) + 2.0 * px(6.0);
        let (h, open) = self.fold(
            ui,
            body.min.x,
            y,
            body.width(),
            "morelooks",
            "More looks",
            "the knobs' style  \u{b7}  the lyrics' next line",
        );
        let mut y = y + h;
        if !open {
            return y;
        }
        let x = body.min.x + px(42.0);
        let wd = (body.width() - px(42.0)).min(px(640.0));
        let knobs_now = knobs::style().key();
        let knob_labels: Vec<String> = KNOB_STYLES.iter().map(|k| k.1.to_string()).collect();
        let rows: [(&str, &Vec<String>, usize, &str); 1] = [(
            "Knobs",
            &knob_labels,
            KNOB_STYLES.iter().position(|k| k.0 == knobs_now).unwrap_or(0),
            "set-knobs",
        )];
        y += px(14.0);
        for (label, opts, sel, id) in rows {
            text::draw(
                &p,
                label,
                pos2(x, y),
                Align2::LEFT_TOP,
                Style::new(14.0, 700, th.text_2),
                None,
            );
            y += line_h(&ctx, 14.0) + px(8.0);
            let seg = Rect::from_min_size(pos2(x, y), vec2(wd, seg_h));
            let opts: Vec<&str> = opts.iter().map(String::as_str).collect();
            let (_, clicked) = widgets::segmented(ui, seg, id, &seg_opts(&opts, sel));
            if let Some(i) = clicked {
                self.acts.push(format!("knobs:{}", KNOB_STYLES[i].0));
            }
            y = seg.max.y + px(16.0);
        }
        y + self.switch_row(
            ui,
            x,
            y,
            wd,
            "Lyrics: show the next line",
            "under the line being sung, on the Lyrics tile",
            st.config.bool("lyrics_next", true),
            "toggle:lyrics_next",
            "sm",
            "",
            600,
        )
    }

    /// One tile in the SONG SCREEN list: a grip to drag it by and its name (with its key; P54.5: no switch, a tile
    /// folds on its own header). The whole row drags.
    fn tile_row(&mut self, ui: &Ui, st: &mut AppState, row: Rect, key: &'static str, lifted: bool) {
        let th = t();
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let mouse = ctx.input(|i| i.pointer.hover_pos());
        if lifted || mouse.is_some_and(|m| row.contains(m) && ui.clip_rect().contains(m)) {
            paint::raised(
                &p,
                row,
                Some(10.0),
                if lifted { 8.0 } else { 3.0 },
                Fill::Base,
                0.0,
            );
        }
        let grip = Rect::from_min_size(row.min, vec2(px(34.0), row.height()));
        let cy = centre_y(row);
        icons::icon(&p, Icon::Grip, pos2(centre_x(grip), cy), 16.0, th.tick);
        let gresp = interact(ui, row, ("set-grip", key), Sense::drag());
        if gresp.hovered() || lifted {
            ctx.set_cursor_icon(CursorIcon::Move);
        }
        if gresp.drag_started()
            && let Some(pos) = gresp.interact_pointer_pos()
        {
            self.tile_drag = Some(TileDrag {
                key,
                grab: pos.y - row.min.y,
                y: row.min.y,
            });
        }
        if lifted && let Some(d) = &mut self.tile_drag {
            if gresp.dragged()
                && let Some(pos) = gresp.interact_pointer_pos()
            {
                d.y = pos.y - d.grab;
                // reorder while dragging: the row goes where its middle is among the others
                let centre = d.y + row.height() / 2.0;
                let order = tiles::tile_order(st);
                let rows = self.tile_rows.clone();
                let others: Vec<(&'static str, bool)> =
                    order.iter().filter(|o| o.0 != key).copied().collect();
                let idx = others
                    .iter()
                    .filter(|o| rows.iter().any(|(r, k)| *k == o.0 && centre_y(*r) < centre))
                    .count();
                let mine = order.iter().find(|o| o.0 == key).copied().unwrap_or((key, true));
                let mut new = others.clone();
                new.insert(idx.min(new.len()), mine);
                if new != order {
                    tiles::set_tiles(st, &new);
                }
            }
            if gresp.drag_stopped() || !gresp.dragged() && !gresp.is_pointer_button_down_on() {
                // settle from where it was dropped
                let dy = d.y - self.tile_list_y;
                anim::forget(("srow", key));
                let _ = anim::smooth(&ctx, ("srow", key), dy, 0.05, Some(dy));
                self.tile_drag = None;
                self.acts.push("saveconfig".into());
            }
        }
        let name = TILES.iter().find(|t_| t_.0 == key).map(|t_| t_.1).unwrap_or(key);
        let tr = text::draw(
            &p,
            name,
            pos2(row.min.x + px(38.0), cy),
            Align2::LEFT_CENTER,
            Style::new(14.0, 600, th.text),
            None,
        );
        if key == "lyrics" {
            keycap(
                &p,
                "Y",
                pos2(tr.max.x + px(10.0), cy),
                Align2::LEFT_CENTER,
                11.0,
                CapOn::Material,
            );
        }
        if !lifted {
            self.tile_rows.push((row, key));
        }
    }
}
