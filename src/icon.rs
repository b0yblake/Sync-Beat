// Small pictures made of lines on a grid of 24 by 24, so there are no image files.
use gpui_kit::{prelude::*, *};
use syncbeat::share::Kind;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Headphones,
    Speaker,
    Laptop,
    Monitor,
    Check,
    Plus,
    Up,
    Down,
}
impl From<Kind> for Icon {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Headphones => Self::Headphones,
            Kind::Speaker => Self::Speaker,
            Kind::Computer => Self::Laptop,
            Kind::Screen => Self::Monitor,
        }
    }
}

struct Pen {
    path: PathBuilder,
    origin: Point<Pixels>,
    scale: f32,
}
impl Pen {
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.origin + point(px(x * self.scale), px(y * self.scale))
    }
    fn line(&mut self, points: &[(f32, f32)]) {
        for (i, &(x, y)) in points.iter().enumerate() {
            let to = self.at(x, y);
            if i == 0 {
                self.path.move_to(to);
            } else {
                self.path.line_to(to);
            }
        }
    }
    // Half a circle or less, clockwise.
    fn arc(&mut self, r: f32, x: f32, y: f32) {
        let (r, to) = (px(r * self.scale), self.at(x, y));
        self.path.arc_to(point(r, r), px(0.), false, true, to);
    }
    fn circle(&mut self, x: f32, y: f32, r: f32) {
        self.line(&[(x - r, y)]);
        self.arc(r, x + r, y);
        self.arc(r, x - r, y);
        self.path.close();
    }
    fn plate(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.line(&[(x, y + h - r), (x, y + r)]);
        self.arc(r, x + r, y);
        self.path.line_to(self.at(x + w - r, y));
        self.arc(r, x + w, y + r);
        self.path.line_to(self.at(x + w, y + h - r));
        self.arc(r, x + w - r, y + h);
        self.path.line_to(self.at(x + r, y + h));
        self.arc(r, x, y + h - r);
        self.path.close();
    }
    fn draw(&mut self, icon: Icon) {
        match icon {
            Icon::Headphones => {
                self.line(&[(4., 16.), (4., 12.)]);
                self.arc(8., 20., 12.);
                self.path.line_to(self.at(20., 16.));
                self.plate(4., 13.5, 4., 7., 1.8);
                self.plate(16., 13.5, 4., 7., 1.8);
            }
            Icon::Speaker => {
                self.plate(6., 3., 12., 18., 2.5);
                self.circle(12., 14.5, 3.3);
                self.circle(12., 7.2, 0.9);
            }
            Icon::Laptop => {
                self.plate(5., 5., 14., 10., 1.8);
                self.line(&[(2.5, 19.), (21.5, 19.)]);
            }
            Icon::Monitor => {
                self.plate(3., 4., 18., 12., 1.8);
                self.line(&[(12., 16.), (12., 20.)]);
                self.line(&[(8., 20.), (16., 20.)]);
            }
            Icon::Check => self.line(&[(5., 12.5), (10., 17.5), (19., 7.)]),
            Icon::Plus => {
                self.line(&[(12., 5.), (12., 19.)]);
                self.line(&[(5., 12.), (19., 12.)]);
            }
            Icon::Up => self.line(&[(6., 15.), (12., 9.), (18., 15.)]),
            Icon::Down => self.line(&[(6., 9.), (12., 15.), (18., 9.)]),
        }
    }
}

pub fn icon(icon: Icon, size: f32, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, win, _| {
            let scale = f32::from(bounds.size.width) / 24.;
            let bold = matches!(icon, Icon::Check | Icon::Plus | Icon::Up | Icon::Down);
            let options = StrokeOptions {
                line_width: (if bold { 2.4 } else { 1.7 }) * scale,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            let mut pen = Pen {
                path: PathBuilder::default().with_style(PathStyle::Stroke(options)),
                origin: bounds.origin,
                scale,
            };
            pen.draw(icon);
            if let Ok(path) = pen.path.build() {
                win.paint_path(path, rgb(color));
            }
        },
    )
    .size(px(size))
    .flex_shrink_0()
}
