// Picture of the room in cinema mode, seen from behind the seat. This file only draws.
// Names, buttons and drop targets are real elements that hall.rs lays over the picture.
use gpui_kit::*;
use syncbeat::cinema::{Shape, Spot};

const WALL: u32 = 0x9fb2d6;
const AMBER: u32 = 0xf3bc56;
const STEEL: u32 = 0x8c9bb8;

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Empty, // nobody has this position
    Away,  // the speaker is known but not connected
    Ready,
    Playing,
}
#[derive(Clone, Copy)]
pub struct Unit {
    pub shape: Shape,
    pub state: State,
    pub level: f32, // 0 to 1
}

// Speakers keep their real proportions to each other, in millimetres.
fn body(spot: Spot, shape: Shape) -> (f32, f32) {
    match shape {
        // A box under the screen lies on its side, as a center speaker does.
        Shape::Crate if spot == Spot::Center => (230., 72.),
        Shape::Slab => (202., 90.),
        Shape::Tube => (181., 69.),
        Shape::Crate => (100., 150.),
        Shape::Brick => (94., 76.),
    }
}
// Center of the speaker's lower edge, as a share of width and height.
fn foot(spot: Spot) -> (f32, f32) {
    match spot {
        Spot::Left => (0.15, 0.53),
        Spot::Center => (0.5, 0.565),
        Spot::Right => (0.85, 0.53),
    }
}
const FLOOR: f32 = 0.70; // stands and seat are on one line, level with the listener
fn frame(spot: Spot, shape: Shape, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let k = 0.66 * h / 360.;
    let (bw, bh) = body(spot, shape);
    let (x, y) = foot(spot);
    (x * w - bw * k / 2., y * h - bh * k, bw * k, bh * k)
}
// Area of one position: speaker, stand and two lines of text below. Left, top, width, height.
pub fn area(spot: Spot, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (x, _) = foot(spot);
    let wide = (0.27 * w).min(250.);
    let (top, bottom) = match spot {
        Spot::Center => (0.385 * h, label_top(spot, h) + 40.),
        _ => (0.24 * h, label_top(spot, h) + 44.),
    };
    (x * w - wide / 2., top, wide, bottom - top)
}
pub fn label_top(spot: Spot, h: f32) -> f32 {
    match spot {
        Spot::Center => 0.575 * h,
        _ => FLOOR * h + 0.03 * h,
    }
}

fn ink(hex: u32, alpha: f32) -> Hsla {
    Hsla::from(rgb(hex)).opacity(alpha)
}
struct Pen<'a> {
    win: &'a mut Window,
    origin: Point<Pixels>,
}
impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.origin + point(px(x), px(y))
    }
    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(self.at(x, y), size(px(w), px(h)))
    }
    fn stroke(&mut self, width: f32, color: Hsla, draw: impl FnOnce(&Self, &mut PathBuilder)) {
        let mut path = PathBuilder::stroke(px(width));
        draw(self, &mut path);
        if let Ok(path) = path.build() {
            self.win.paint_path(path, color);
        }
    }
    fn lines(&mut self, width: f32, color: Hsla, lines: &[(f32, f32, f32, f32)]) {
        self.stroke(width, color, |pen, path| {
            for &(x1, y1, x2, y2) in lines {
                path.move_to(pen.at(x1, y1));
                path.line_to(pen.at(x2, y2));
            }
        });
    }
    fn ellipse(&mut self, x: f32, y: f32, rx: f32, ry: f32, width: f32, color: Hsla) {
        self.stroke(width, color, |pen, path| {
            let radii = point(px(rx), px(ry));
            path.move_to(pen.at(x - rx, y));
            path.arc_to(radii, px(0.), false, true, pen.at(x + rx, y));
            path.arc_to(radii, px(0.), false, true, pen.at(x - rx, y));
            path.close();
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn plate(
        &mut self,
        (x, y, w, h): (f32, f32, f32, f32),
        radius: f32,
        fill: impl Into<Background>,
        border: f32,
        color: Hsla,
    ) {
        let bounds = self.area(x, y, w, h);
        self.win.paint_quad(quad(
            bounds,
            px(radius),
            fill,
            px(border),
            color,
            BorderStyle::Solid,
        ));
    }
    fn disc(&mut self, x: f32, y: f32, r: f32, fill: Hsla, border: f32, color: Hsla) {
        self.plate((x - r, y - r, 2. * r, 2. * r), r, fill, border, color);
    }
    fn glow(&mut self, (x, y, w, h): (f32, f32, f32, f32), radius: f32, blur: f32, color: Hsla) {
        let bounds = self.area(x, y, w, h);
        self.win.paint_drop_shadows(
            bounds,
            Corners::all(px(radius)),
            &[BoxShadow::new(px(0.), px(0.), color).blur_radius(px(blur))],
        );
    }
}
fn shade(top: u32, bottom: u32, alpha: f32) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(ink(top, alpha), 0.),
        linear_color_stop(ink(bottom, alpha), 1.),
    )
}

// Units in the order left, center, right.
pub fn picture(units: [Unit; 3]) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, win, _| {
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            win.with_content_mask(Some(ContentMask { bounds }), |win| {
                let mut pen = Pen {
                    win,
                    origin: bounds.origin,
                };
                space(&mut pen, w, h);
                screen(&mut pen, w, h);
                for (spot, unit) in Spot::ALL.into_iter().zip(units) {
                    speaker(&mut pen, spot, unit, w, h);
                }
                seat(&mut pen, w, h);
            });
        },
    )
    .size_full()
}

fn space(pen: &mut Pen, w: f32, h: f32) {
    let s = h / 360.;
    let (cx, back, top, floor) = (w / 2., 0.30 * w, 0.075 * h, 0.545 * h);
    pen.glow(
        (cx - 0.16 * w, 0.72 * h, 0.32 * w, 0.18 * h),
        0.09 * h,
        90. * s,
        ink(0x2f6fd0, 0.34),
    );
    pen.glow(
        (cx - 0.1 * w, 0.16 * h, 0.2 * w, 0.16 * h),
        0.08 * h,
        80. * s,
        ink(0x4c6aa8, 0.20),
    );
    // Dust in the light, always at the same places.
    for (x, y, a) in [
        (0.045, 0.19, 0.35),
        (0.115, 0.09, 0.25),
        (0.24, 0.05, 0.3),
        (0.36, 0.03, 0.2),
        (0.70, 0.04, 0.3),
        (0.90, 0.13, 0.4),
        (0.965, 0.34, 0.3),
        (0.03, 0.55, 0.2),
        (0.975, 0.62, 0.25),
    ] {
        pen.disc(x * w, y * h, 1.1, ink(0xcfdcf5, a), 0., ink(0, 0.));
    }

    // Floor grid. Rows get closer to each other towards the wall.
    let mut grid = Vec::new();
    let depth = h - floor;
    for i in 1..9 {
        let t = (i as f32 / 9.).powf(1.7);
        let x = back + (cx - back) * t;
        grid.push((cx - x, floor + depth * t, cx + x, floor + depth * t));
    }
    for i in -8..=8 {
        let t = i as f32 / 9.;
        grid.push((cx + back * t, floor, cx + 0.985 * cx * t, 0.99 * h));
    }
    pen.lines(1., ink(WALL, 0.10), &grid);

    let edge = ink(WALL, 0.55);
    pen.lines(
        1.2,
        ink(WALL, 0.34),
        &[
            (cx - back, top, 0.008 * w, 0.015 * h),
            (cx + back, top, 0.992 * w, 0.015 * h),
            (cx - back, floor, 0.008 * w, 0.985 * h),
            (cx + back, floor, 0.992 * w, 0.985 * h),
        ],
    );
    pen.plate(
        (cx - back, top, 2. * back, floor - top),
        0.,
        ink(0x20304f, 0.16),
        1.2,
        edge,
    );

    // Ring around the seat, one mark for every 30 degrees.
    let (rx, ry, y) = (0.385 * w, 0.24 * h, FLOOR * h);
    pen.ellipse(cx, y, rx, ry, 1., ink(WALL, 0.20));
    let marks: Vec<_> = (0..12)
        .map(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
            let (a, b) = (0.965, 1.035);
            (
                cx + rx * a * sin,
                y - ry * a * cos,
                cx + rx * b * sin,
                y - ry * b * cos,
            )
        })
        .collect();
    pen.lines(1.2, ink(WALL, 0.45), &marks);
}

fn screen(pen: &mut Pen, w: f32, h: f32) {
    let s = h / 360.;
    let cx = w / 2.;
    let (tw, th, ty) = (0.47 * h, 0.265 * h, 0.115 * h);
    pen.glow(
        (cx - tw / 2., ty, tw, th),
        6. * s,
        34. * s,
        ink(0x6f93d8, 0.20),
    );
    pen.plate(
        (cx - tw / 2., ty, tw, th),
        6. * s,
        shade(0x33415f, 0x1a2338, 1.),
        1.4,
        ink(WALL, 0.75),
    );
    pen.plate(
        (cx - 9. * s, ty + th, 18. * s, 0.025 * h),
        0.,
        ink(0x3c4a68, 1.),
        0.,
        ink(0, 0.),
    );
    let (cw, cy, ch) = (0.60 * h, ty + th + 0.025 * h, 0.125 * h);
    pen.plate(
        (cx - cw / 2., cy, cw, ch),
        5. * s,
        shade(0x222e48, 0x161f33, 1.),
        1.2,
        ink(WALL, 0.45),
    );
    pen.lines(
        1.,
        ink(WALL, 0.25),
        &[(cx - cw / 2., cy + 0.4 * ch, cx + cw / 2., cy + 0.4 * ch)],
    );
}

fn seat(pen: &mut Pen, w: f32, h: f32) {
    let s = h / 360.;
    let cx = w / 2.;
    let line = ink(WALL, 0.75);
    let (sw, top, sh) = (0.42 * h, 0.775 * h, 0.125 * h);
    let arm = 0.034 * h;
    pen.plate(
        (cx - sw / 2., top, sw, sh),
        9. * s,
        shade(0x33426a, 0x1f2a46, 1.),
        1.3,
        line,
    );
    for side in [-1., 1.] {
        let x = cx + side * (sw / 2.) - arm / 2.;
        pen.plate(
            (x, top + 0.014 * h, arm, sh - 0.01 * h),
            6. * s,
            shade(0x3a4a74, 0x26324f, 1.),
            1.3,
            line,
        );
        let gap = if side < 0. { sw / 2. - arm } else { 0. };
        pen.plate(
            (cx - gap, top + 0.018 * h, sw / 2. - arm, 0.062 * h),
            6. * s,
            ink(0x46588a, 0.55),
            0.,
            ink(0, 0.),
        );
    }
    // Listener
    pen.plate(
        (cx - 0.058 * h, top + 0.004 * h, 0.116 * h, 0.058 * h),
        0.026 * h,
        ink(0x6e6a55, 1.),
        0.,
        ink(0, 0.),
    );
    pen.glow(
        (cx - 0.03 * h, top - 0.055 * h, 0.06 * h, 0.06 * h),
        0.03 * h,
        10. * s,
        ink(AMBER, 0.35),
    );
    pen.disc(
        cx,
        top - 0.024 * h,
        0.032 * h,
        ink(0xe2ab53, 1.),
        1.2,
        ink(0xffdf9c, 1.),
    );
}

fn speaker(pen: &mut Pen, spot: Spot, unit: Unit, w: f32, h: f32) {
    let s = h / 360.;
    let rect = frame(spot, unit.shape, w, h);
    let (x, y, bw, bh) = rect;
    let (mid, foot) = (x + bw / 2., y + bh);
    let present = matches!(unit.state, State::Ready | State::Playing);
    let level = if unit.state == State::Playing {
        unit.level.clamp(0., 1.)
    } else {
        0.
    };

    if spot != Spot::Center {
        let base = FLOOR * h;
        let color = ink(STEEL, if present { 0.8 } else { 0.35 });
        pen.lines(3. * s, color, &[(mid, foot, mid, base)]);
        pen.plate(
            (mid - 24. * s, base - 6. * s, 48. * s, 12. * s),
            6. * s,
            ink(0x2a354d, if present { 1. } else { 0.4 }),
            1.2,
            color,
        );
    }
    let radius = match unit.shape {
        Shape::Tube => bh / 2.,
        Shape::Slab => 0.30 * bh,
        Shape::Brick => 0.20 * bh,
        Shape::Crate => 5. * s,
    };
    if !present {
        // Dashes instead of a color alone: this position has no working speaker.
        pen.win.paint_quad(quad(
            Bounds::new(pen.origin + point(px(x), px(y)), size(px(bw), px(bh))),
            px(radius),
            ink(0x16203a, 0.55),
            px(1.5),
            ink(WALL, 0.6),
            BorderStyle::Dashed,
        ));
        return;
    }

    pen.glow(
        rect,
        radius,
        (26. + 46. * level) * s,
        ink(AMBER, 0.16 + 0.62 * level),
    );
    if level > 0.02 {
        waves(pen, spot, rect, level, s);
    }
    let edge = ink(AMBER, 0.62 + 0.38 * level);
    let cloth = shade(0x39435c, 0x141a28, 1.);
    let dark = ink(0x0d111b, 1.);
    let soft = ink(0xe8c98d, 0.30 + 0.5 * level);
    match unit.shape {
        Shape::Tube => {
            pen.plate(rect, radius, cloth, 1.5, edge);
            // Round ends that move with the bass.
            for cx in [x + bh * 0.5, x + bw - bh * 0.5] {
                pen.disc(cx, y + bh / 2., 0.40 * bh, dark, 1.2, soft);
                pen.disc(cx, y + bh / 2., 0.17 * bh, soft, 0., ink(0, 0.));
            }
            badge(pen, mid, y + bh / 2., 0.24 * bw, 0.36 * bh, edge);
        }
        Shape::Slab => {
            pen.plate(rect, radius, cloth, 1.5, edge);
            dots(
                pen,
                (x + 0.09 * bw, y + 0.18 * bh, 0.82 * bw, 0.64 * bh),
                13,
                5,
                soft,
                s,
            );
            badge(pen, mid, y + 0.5 * bh, 0.20 * bw, 0.22 * bh, edge);
        }
        Shape::Brick => {
            // Loop at the corner, behind the body.
            pen.plate(
                (x + bw - 0.20 * bw, y - 0.10 * bh, 0.26 * bw, 0.40 * bh),
                0.12 * bh,
                ink(0, 0.),
                2.4 * s,
                edge,
            );
            pen.plate(rect, radius, cloth, 1.5, edge);
            badge(pen, mid, y + 0.46 * bh, 0.52 * bw, 0.40 * bh, edge);
        }
        Shape::Crate if spot == Spot::Center => {
            pen.plate(rect, radius, cloth, 1.5, edge);
            for cx in [x + 0.21 * bw, x + 0.79 * bw] {
                pen.disc(cx, y + bh / 2., 0.36 * bh, dark, 1.4, soft);
                pen.disc(cx, y + bh / 2., 0.14 * bh, soft, 0., ink(0, 0.));
            }
            pen.disc(mid, y + bh / 2., 0.17 * bh, dark, 1.2, soft);
            pen.disc(mid, y + bh / 2., 0.07 * bh, soft, 0., ink(0, 0.));
        }
        Shape::Crate => {
            pen.plate(rect, radius, cloth, 1.5, edge);
            pen.disc(mid, y + 0.24 * bh, 0.15 * bw, dark, 1.2, soft);
            pen.disc(mid, y + 0.24 * bh, 0.06 * bw, soft, 0., ink(0, 0.));
            pen.disc(mid, y + 0.65 * bh, 0.34 * bw, dark, 1.4, soft);
            pen.disc(mid, y + 0.65 * bh, 0.13 * bw, soft, 0., ink(0, 0.));
        }
    }
}
fn badge(pen: &mut Pen, x: f32, y: f32, w: f32, h: f32, edge: Hsla) {
    pen.plate(
        (x - w / 2., y - h / 2., w, h),
        3.,
        ink(0x10151f, 1.),
        1.,
        edge.opacity(0.7),
    );
}
fn dots(
    pen: &mut Pen,
    (x, y, w, h): (f32, f32, f32, f32),
    cols: usize,
    rows: usize,
    color: Hsla,
    s: f32,
) {
    for r in 0..rows {
        for c in 0..cols {
            let px = x + w * c as f32 / (cols - 1) as f32;
            let py = y + h * r as f32 / (rows - 1) as f32;
            pen.disc(px, py, 1.1 * s, color, 0., ink(0, 0.));
        }
    }
}
// Arcs from a side speaker towards the seat, stronger with the level.
fn waves(pen: &mut Pen, spot: Spot, (x, y, w, h): (f32, f32, f32, f32), level: f32, s: f32) {
    let dir = match spot {
        Spot::Left => 1.,
        Spot::Right => -1.,
        Spot::Center => return,
    };
    let (cx, cy) = (x + w / 2., y + h / 2.);
    for i in 0..3 {
        let r = w / 2. + (12. + 13. * i as f32) * s;
        let tall = 0.62 * r;
        let run = (r * r - tall * tall).max(0.).sqrt();
        let color = ink(AMBER, (0.75 - 0.2 * i as f32) * level);
        pen.stroke(1.8 * s, color, |pen, path| {
            path.move_to(pen.at(cx + dir * run, cy - tall));
            path.arc_to(
                point(px(r), px(r)),
                px(0.),
                false,
                dir > 0.,
                pen.at(cx + dir * run, cy + tall),
            );
        });
    }
}
