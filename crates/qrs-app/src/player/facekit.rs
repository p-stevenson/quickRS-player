//! The parts the tuner's faces are built from (PLAN.md P21.3), after the approved mockups' generators: a
//! canvas in the mockup's units (2.2 px a millimetre) for the cached body (tiny-skia: enclosures, finishes,
//! knob bodies, footswitches, screws, bezels), and the live parts drawn with egui over it (pointers, LED lenses,
//! switches, print).

use eframe::egui::{Pos2, Rect, pos2, vec2};
use qrs_ui::raster::{self, Image};
use tiny_skia::{
    FillRule, GradientStop, LineCap, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, Point,
    RadialGradient, Rect as SkRect, SpreadMode, Transform,
};

// -- colours ---------------------------------------------------------------------------------------------------------

/// A colour as 0xRRGGBB.
pub type C = u32;

pub fn rgb(c: C) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

pub fn from3(c: [u8; 3]) -> C {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32
}

fn skc(c: C, a: f32) -> tiny_skia::Color {
    let [r, g, b] = rgb(c);
    tiny_skia::Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// A tiny repeatable random number.
pub fn hash01(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

// -- where the mockup's units land on screen -------------------------------------------------------------------------

/// The mapping from a face's mockup units to screen points: `o + v * k`.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub o: Pos2,
    pub k: f32,
}

impl Fit {
    /// The `w` x `h` face (plus the `ext` margins left, top, right, bottom for parts that stick out) fitted
    /// into `r`, centred.
    pub fn new(r: Rect, w: f32, h: f32, ext: [f32; 4]) -> Fit {
        let tw = w + ext[0] + ext[2];
        let th = h + ext[1] + ext[3];
        let k = (r.width() / tw).min(r.height() / th).max(1e-3);
        let left = r.center().x - tw * k * 0.5;
        let top = r.center().y - th * k * 0.5;
        Fit {
            o: pos2(left + ext[0] * k, top + ext[1] * k),
            k,
        }
    }

    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.o.x + x * self.k, self.o.y + y * self.k)
    }

    pub fn s(&self, v: f32) -> f32 {
        v * self.k
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.p(x, y), vec2(w * self.k, h * self.k))
    }
}

// -- the body canvas ---------------------------------------------------------------------------------------------------

/// A pixmap covering the face's rect at device pixels, drawn in mockup units.
pub struct Cv {
    pub pm: Pixmap,
    pub tr: Transform,
}

impl Cv {
    pub fn new(r: Rect, fit: &Fit, ppp: f32) -> Option<Cv> {
        let w = (r.width() * ppp).round().max(2.0) as u32;
        let h = (r.height() * ppp).round().max(2.0) as u32;
        let pm = Pixmap::new(w, h)?;
        let px = fit.k * ppp;
        let tr = Transform::from_row(
            px,
            0.0,
            0.0,
            px,
            (fit.o.x - r.min.x) * ppp,
            (fit.o.y - r.min.y) * ppp,
        );
        Some(Cv { pm, tr })
    }

    pub fn image(&self) -> Image {
        raster::from_pixmap(&self.pm)
    }

    pub fn fill(&mut self, path: &Path, paint: &Paint) {
        self.pm.fill_path(path, paint, FillRule::Winding, self.tr, None);
    }

    pub fn fill_in(&mut self, path: &Path, paint: &Paint, m: &Mask) {
        self.pm
            .fill_path(path, paint, FillRule::Winding, self.tr, Some(m));
    }

    pub fn stroke(&mut self, path: &Path, paint: &Paint, w: f32) {
        let st = tiny_skia::Stroke {
            width: w,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        self.pm.stroke_path(path, paint, &st, self.tr, None);
    }

    pub fn stroke_in(&mut self, path: &Path, paint: &Paint, w: f32, m: &Mask) {
        let st = tiny_skia::Stroke {
            width: w,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        self.pm.stroke_path(path, paint, &st, self.tr, Some(m));
    }

    /// A clip of `path`.
    pub fn mask(&self, path: &Path) -> Mask {
        let mut m = Mask::new(self.pm.width(), self.pm.height())
            .unwrap_or_else(|| Mask::new(1, 1).expect("1x1 mask"));
        m.fill_path(path, FillRule::Winding, true, self.tr);
        m
    }

    // shorthands
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, rx: f32, paint: &Paint) {
        if let Some(p) = rrect(x, y, w, h, rx) {
            self.fill(&p, paint);
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, paint: &Paint) {
        if let Some(p) = circle(cx, cy, r) {
            self.fill(&p, paint);
        }
    }

    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, paint: &Paint, w: f32) {
        if let Some(p) = circle(cx, cy, r) {
            self.stroke(&p, paint, w);
        }
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, paint: &Paint) {
        if let Some(p) =
            SkRect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0).and_then(PathBuilder::from_oval)
        {
            self.fill(&p, paint);
        }
    }
}

// -- paths -------------------------------------------------------------------------------------------------------------

pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    rrect4(x, y, w, h, [r; 4])
}

/// A rect with its own radius at each corner (top-left, top-right, bottom-right, bottom-left).
pub fn rrect4(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> Option<Path> {
    let m = (w.min(h) * 0.5).max(0.0);
    let r = r.map(|v| v.clamp(0.0, m));
    let mut b = PathBuilder::new();
    b.move_to(x + r[0], y);
    b.line_to(x + w - r[1], y);
    b.quad_to(x + w, y, x + w, y + r[1]);
    b.line_to(x + w, y + h - r[2]);
    b.quad_to(x + w, y + h, x + w - r[2], y + h);
    b.line_to(x + r[3], y + h);
    b.quad_to(x, y + h, x, y + h - r[3]);
    b.line_to(x, y + r[0]);
    b.quad_to(x, y, x + r[0], y);
    b.close();
    b.finish()
}

pub fn circle(cx: f32, cy: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, r.max(0.01))
}

pub fn poly(pts: &[(f32, f32)]) -> Option<Path> {
    raster::polygon(pts)
}

// -- paints -------------------------------------------------------------------------------------------------------------

pub fn col(c: C, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(skc(c, a));
    p.anti_alias = true;
    p
}

fn stops(s: &[(f32, C, f32)]) -> Vec<GradientStop> {
    s.iter()
        .map(|&(o, c, a)| GradientStop::new(o, skc(c, a)))
        .collect()
}

/// A linear gradient from (x0, y0) to (x1, y1); stops are (offset, colour, alpha).
pub fn lin(x0: f32, y0: f32, x1: f32, y1: f32, s: &[(f32, C, f32)]) -> Paint<'static> {
    match LinearGradient::new(
        Point::from_xy(x0, y0),
        Point::from_xy(x1, y1),
        stops(s),
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        Some(shader) => Paint {
            shader,
            anti_alias: true,
            ..Default::default()
        },
        None => col(s.first().map(|x| x.1).unwrap_or(0), 1.0),
    }
}

/// A radial gradient centred at (cx, cy), radii rx, ry (an ellipse).
pub fn rad(cx: f32, cy: f32, rx: f32, ry: f32, s: &[(f32, C, f32)]) -> Paint<'static> {
    match RadialGradient::new(
        Point::from_xy(0.0, 0.0),
        0.0,
        Point::from_xy(0.0, 0.0),
        1.0,
        stops(s),
        SpreadMode::Pad,
        Transform::from_row(rx.max(0.01), 0.0, 0.0, ry.max(0.01), cx, cy),
    ) {
        Some(shader) => Paint {
            shader,
            anti_alias: true,
            ..Default::default()
        },
        None => col(s.first().map(|x| x.1).unwrap_or(0), 1.0),
    }
}

// finishes over a shape's box

/// Chrome: a diagonal of bright and dark bands.
pub fn chrome(x: f32, y: f32, w: f32, h: f32) -> Paint<'static> {
    lin(
        x,
        y,
        x + w,
        y + h,
        &[
            (0.0, 0xf6f8fa, 1.0),
            (0.3, 0x9ba2a9, 1.0),
            (0.48, 0xeef0f2, 1.0),
            (0.7, 0x5a6067, 1.0),
            (1.0, 0xcdd1d6, 1.0),
        ],
    )
}

// -- textures ----------------------------------------------------------------------------------------------------------

/// Hammertone: overlapping dimples, a shadow below and a light above each.
pub fn hammer(cv: &mut Cv, m: &Mask, (x, y, w, h): (f32, f32, f32, f32), seed: u32) {
    let step = 9.5;
    let mut j = 0u32;
    let mut yy = y - step;
    while yy < y + h + step {
        let mut xx = x - step + if j.is_multiple_of(2) { 0.0 } else { step * 0.5 };
        let mut i = 0u32;
        while xx < x + w + step {
            let k = seed.wrapping_add(j * 977 + i * 31);
            let cx = xx + (hash01(k) - 0.5) * step * 0.6;
            let cy = yy + (hash01(k + 1) - 0.5) * step * 0.6;
            let r = 3.0 + 2.2 * hash01(k + 2);
            if let Some(c) = circle(cx + 0.8, cy + 0.9, r) {
                cv.fill_in(
                    &c,
                    &rad(
                        cx + 0.8,
                        cy + 0.9,
                        r,
                        r,
                        &[(0.0, 0, 0.34), (0.7, 0, 0.1), (1.0, 0, 0.0)],
                    ),
                    m,
                );
            }
            if let Some(c) = circle(cx - 0.9, cy - 1.0, r * 0.62) {
                cv.fill_in(
                    &c,
                    &rad(
                        cx - 0.9,
                        cy - 1.0,
                        r * 0.62,
                        r * 0.62,
                        &[(0.0, 0xffffff, 0.22), (1.0, 0xffffff, 0.0)],
                    ),
                    m,
                );
            }
            xx += step;
            i += 1;
        }
        yy += step * 0.86;
        j += 1;
    }
}

/// Brushed metal: hairlines across, light and dark.
pub fn brushed(cv: &mut Cv, m: &Mask, (x, y, w, h): (f32, f32, f32, f32), seed: u32, strength: f32) {
    let mut yy = y;
    let mut i = 0u32;
    while yy < y + h {
        let mut xx = x - 40.0 * hash01(seed + i);
        let mut j = 0u32;
        while xx < x + w {
            let k = seed.wrapping_add(i * 131 + j * 7);
            let len = 20.0 + 70.0 * hash01(k);
            let light = hash01(k + 1) < 0.5;
            let a = (0.03 + 0.1 * hash01(k + 2)) * strength;
            if let Some(r) = SkRect::from_xywh(xx, yy, len, 0.6) {
                let p = PathBuilder::from_rect(r);
                cv.fill_in(&p, &col(if light { 0xffffff } else { 0 }, a), m);
            }
            xx += len + 12.0 * hash01(k + 3);
            j += 1;
        }
        yy += 1.0;
        i += 1;
    }
}

// -- parts drawn into the body -----------------------------------------------------------------------------------------

// -- live parts (egui) ---------------------------------------------------------------------------------------------------

// -- print -----------------------------------------------------------------------------------------------------------------
