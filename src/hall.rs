// The page for films: a picture of the room with three speakers. A click on one opens the
// list to choose from, dragging it to another lets the two change places.
use super::*;
use crate::room::{self, Unit};
use syncbeat::cinema;

const AMBER: u32 = 0xf3bc56;
const NIGHT: u32 = 0x0b1222;
const PALE: u32 = 0xb9c6de;

// A speaker on its way to another position. Also the small label under the mouse.
#[derive(Clone)]
struct Carry {
    from: Spot,
    name: SharedString,
}
impl Render for Carry {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        bold(self.name.clone(), 13., NIGHT)
            .font_family("Segoe UI")
            .bg(rgb(AMBER))
            .rounded(px(8.))
            .px(px(12.))
            .py(px(5.))
    }
}
pub(super) fn side(l: Lang, spot: Spot) -> &'static str {
    match spot {
        Spot::Left => l.pick("Bên trái", "Left"),
        Spot::Center => l.pick("Ở giữa", "Center"),
        Spot::Right => l.pick("Bên phải", "Right"),
    }
}

impl Panel {
    fn seat(&self, spot: Spot) -> Option<&Row> {
        let i = Spot::ALL.iter().position(|s| *s == spot)?;
        self.view.spots[i].as_ref()
    }
    fn unit(&self, spot: Spot) -> Unit {
        let row = self.seat(spot);
        let plays = self.view.job == Job::Film;
        Unit {
            shape: row.map_or(cinema::Shape::Crate, |r| cinema::shape(&r.name)),
            state: match row {
                None => room::State::Empty,
                Some(r) if r.state == State::Away => room::State::Away,
                Some(r) if r.state == State::On && plays && !r.muted => room::State::Playing,
                Some(_) => room::State::Ready,
            },
            level: row.map_or(0., |r| r.level),
        }
    }
    pub(super) fn hall(&self, width: f32, cx: &Context<Self>) -> Stateful<Div> {
        // The picture knows its size only after the rest of the page has been laid out.
        let build =
            cx.processor(|p, area: Size<Pixels>, _, cx| p.room(area, cx).into_any_element());
        let l = self.view.lang;
        let wide = width.min(COLUMN) - 48.;
        let tall = 0.78 * wide;
        let picture = canvas(
            move |b, w, cx| {
                let mut room = build(b.size, w, cx);
                room.prepaint_as_root(b.origin, b.size.into(), w, cx);
                room
            },
            |_, mut room, w, cx| room.paint(w, cx),
        );
        let page = col()
            .w_full()
            .min_h_full()
            .items_center()
            .px(px(24.))
            .pt(px(8.))
            .pb(px(16.))
            .gap(px(14.))
            .child(
                heading(
                    l.pick("Xếp loa quanh ghế", "Arrange your speakers"),
                    l.pick(
                        "Bấm vào một loa để đổi. Kéo để hoán vị.",
                        "Click a speaker to change it. Drag it to swap places.",
                    ),
                )
                .w(px(wide)),
            )
            .child(
                div()
                    .relative()
                    .w(px(wide))
                    .flex_1()
                    .min_h(px(180.))
                    .max_h(px(tall))
                    .rounded(px(14.))
                    .overflow_hidden()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgb(0x080d19), 0.),
                        linear_color_stop(rgb(0x0e1a33), 1.),
                    ))
                    .child(picture.absolute().top_0().left_0().size_full()),
            );
        div()
            .id("hall")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(page)
    }
    fn room(&self, area: Size<Pixels>, cx: &Context<Self>) -> Div {
        let (w, h) = (f32::from(area.width), f32::from(area.height));
        let mut view = div()
            .relative()
            .size_full()
            .font_family("Segoe UI")
            .child(room::picture(Spot::ALL.map(|s| self.unit(s))));
        for spot in Spot::ALL {
            view = view.child(self.position(spot, w, h, cx));
        }
        match self.spot {
            Some(spot) => view.child(self.choices(spot, w, h, cx)),
            None => view,
        }
    }
    // One position in the picture: a button that opens the list, and a place to drop on.
    fn position(&self, spot: Spot, w: f32, h: f32, cx: &Context<Self>) -> Stateful<Div> {
        let l = self.view.lang;
        let [x, y, wide, tall, text] = room::area(spot, w, h);
        let row = self.seat(spot);
        let here = row.is_some_and(|r| r.state != State::Away);
        let name: SharedString = row
            .map_or(l.pick("Chọn loa", "Add speaker"), |r| r.name.as_str())
            .to_owned()
            .into();
        let mut cell = press(
            format!("position-{spot:?}"),
            format!("{}: {name}", side(l, spot)),
            Role::Button,
        )
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(wide))
        .h(px(tall))
        .px(px(4.))
        .pt(px(text))
        .gap(px(0.))
        .flex_col()
        .rounded(px(10.))
        .hover(|s| s.bg(rgba(0xffffff0c)))
        .child(
            bold(name.clone(), 13., if here { WHITE } else { PALE })
                .flex_shrink_0()
                .max_w_full()
                .truncate(),
        )
        .on_click(cx.listener(move |p, _, _, cx| {
            p.spot = (p.spot != Some(spot)).then_some(spot);
            cx.notify();
        }))
        .drag_over::<Carry>(move |s, carry, _, _| {
            if carry.from == spot {
                s
            } else {
                s.border_color(rgb(AMBER)).bg(rgba(0xf3bc5629))
            }
        })
        .on_drop(cx.listener(move |p, carry: &Carry, _, cx| {
            p.spot = None;
            if carry.from != spot {
                (p.send)(Cmd::Swap(carry.from, spot));
            }
            cx.notify();
        }));
        if row.is_some() && !here {
            let text = l.pick("chưa kết nối", "not connected");
            cell = cell.child(label(text, 12., PALE).flex_shrink_0());
        }
        if self.spot == Some(spot) {
            cell = cell.border_color(rgb(AMBER)).bg(rgba(0xf3bc5614));
        }
        if row.is_some() {
            cell = cell.on_drag(Carry { from: spot, name }, |carry, _, _, cx| {
                cx.new(|_| carry.clone())
            });
        }
        cell
    }
    fn choices(&self, spot: Spot, w: f32, h: f32, cx: &Context<Self>) -> Stateful<Div> {
        let l = self.view.lang;
        // Next to the position, so the speaker that is about to change stays visible.
        let [x, _, cell, ..] = room::area(spot, w, h);
        let wide = 270f32.min(w - 16.);
        let left = match spot {
            Spot::Right => x - wide - 6.,
            _ => x + cell + 6.,
        };
        let mut list = col()
            .id("choices")
            .debug_selector(|| "choices".into())
            .occlude()
            .overflow_y_scroll()
            .absolute()
            .left(px(left.clamp(8., (w - wide - 8.).max(8.))))
            .top(px(8.))
            .w(px(wide))
            .max_h(px(h - 16.))
            .p(px(8.))
            .gap(px(4.))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(0x3b4c6e))
            .bg(rgb(0x131d33))
            .child(
                bold(side(l, spot), 13., PALE)
                    .flex_shrink_0()
                    .px(px(10.))
                    .py(px(4.)),
            );
        let now = self.seat(spot).map(|r| r.key.as_str());
        for r in self.view.rows.iter().filter(|r| r.state != State::Away) {
            let elsewhere = Spot::ALL
                .into_iter()
                .find(|s| *s != spot && self.seat(*s).is_some_and(|x| x.key == r.key));
            list = list.child(option(
                cx,
                spot,
                Some(r.key.clone()),
                r.name.clone(),
                elsewhere.map_or("", |s| match s {
                    Spot::Left => l.pick("đang bên trái", "on the left"),
                    Spot::Center => l.pick("đang ở giữa", "in the center"),
                    Spot::Right => l.pick("đang bên phải", "on the right"),
                }),
                now == Some(&r.key),
            ));
        }
        if spot != Spot::Center {
            let name = l.pick("Để trống", "Leave empty").to_owned();
            list = list.child(option(cx, spot, None, name, "", now.is_none()));
        }
        list
    }
}
fn option(
    cx: &Context<Panel>,
    spot: Spot,
    key: Option<String>,
    name: String,
    note: &'static str,
    on: bool,
) -> Stateful<Div> {
    let id = format!("seat-{}", key.as_deref().unwrap_or("none"));
    press(id, format!("{name} {note}"), Role::RadioButton)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .min_h(px(38.))
        .px(px(10.))
        .rounded(px(8.))
        .when(on, |s| s.bg(rgb(0x2a3a5c)))
        .hover(|s| s.bg(rgb(0x31446b)))
        .child(bold(name, 13., WHITE).flex_1().min_w_0().truncate())
        .child(label(note, 12., PALE).flex_shrink_0())
        .when(on, |s| s.child(icon(Icon::Check, 14., AMBER)))
        .on_click(cx.listener(move |p, _, _, cx| {
            p.spot = None;
            (p.send)(Cmd::Seat(spot, key.clone()));
            cx.notify();
        }))
}
