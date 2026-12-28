// The window. It shows what the desk reports and passes on what the user does. There is one
// large button, and everything that is not needed to press it stays closed.
use crate::icon::{icon, Icon};
use gpui_kit::{prelude::*, *};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering::Release},
        Arc,
    },
    time::{Duration, Instant},
};
use syncbeat::{
    cinema::Spot,
    desk::{Cmd, Job, Row, State, View},
    engine::MAX_DELAY,
    words::{self, Lang, Push, Tone},
};
#[path = "hall.rs"]
mod hall;

const INK: u32 = 0x162840;
const MUTED: u32 = 0x526982;
const TEAL: u32 = 0x00786b;
const TINT: u32 = 0xeaf7f3;
const LINE: u32 = 0xdce5eb;
const WHITE: u32 = 0xffffff;
const BG: u32 = 0xf3f6f9;
const GREY: u32 = 0xe3eaef;
const RED: u32 = 0xb5283d;
const RING: u32 = 0x418be7;
const COLUMN: f32 = 720.; // the content does not grow wider than this

#[derive(Clone, Debug, PartialEq)]
enum Knob {
    Volume(String),
    Delay(String),
}
// A slider under the mouse, or one that has just been moved. Until the desk confirms the new
// value the window shows this one, so the slider never jumps back.
struct Grip {
    knob: Knob,
    value: u32,
    down: bool,
    since: Instant,
}
pub struct Panel {
    send: Box<dyn Fn(Cmd)>,
    halt: Arc<AtomicU64>,
    focus: FocusHandle,
    view: View,
    page: Job,
    open: Option<Instant>, // volume and timing are shown since then
    nudged: bool,          // the large button was pressed before it could work
    grip: Option<Grip>,
    spot: Option<Spot>, // film page: position whose list of speakers is open
}
impl Panel {
    pub fn new(
        send: impl Fn(Cmd) + 'static,
        halt: Arc<AtomicU64>,
        lang: Lang,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        // Escape belongs to this window, even when the button that had the focus is gone.
        let (id, this) = (w.window_handle(), cx.weak_entity());
        cx.intercept_keystrokes(move |e, w, cx| {
            if w.window_handle() == id && e.keystroke.key == "escape" {
                let _ = this.update(cx, |p, cx| {
                    if p.leave(cx) {
                        cx.stop_propagation();
                    }
                });
            }
        })
        .detach();
        Self {
            send: Box::new(send),
            halt,
            focus,
            view: View {
                lang,
                ..View::default()
            },
            page: Job::Share,
            open: None,
            nudged: false,
            grip: None,
            spot: None,
        }
    }
    pub fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        if let Some(g) = self.grip.take_if(|g| !g.down) {
            let late = g.since.elapsed() > Duration::from_secs(1);
            if !late && self.real(&g.knob).is_some_and(|v| v != g.value) {
                self.grip = Some(g);
            }
        }
        cx.notify();
    }
    pub fn watch(&self, visible: bool) {
        (self.send)(Cmd::Watch(visible));
    }

    fn members(&self) -> Vec<&Row> {
        words::members(&self.view, self.page)
    }
    fn real(&self, knob: &Knob) -> Option<u32> {
        let (Knob::Volume(key) | Knob::Delay(key)) = knob;
        let row = *self.members().iter().find(|r| r.key == *key)?;
        match knob {
            Knob::Volume(_) => row.volume,
            Knob::Delay(_) => row.delay,
        }
    }
    fn stop(&mut self) {
        // Silence first, the desk may be waiting for Windows.
        self.halt.fetch_max(self.view.number, Release);
        (self.send)(Cmd::Stop);
    }
    fn press(&mut self, cx: &mut Context<Self>) {
        self.spot = None;
        match words::push(&self.view, self.page).0 {
            Push::Connect => cx.open_url("ms-settings:bluetooth"),
            Push::Stop => self.stop(),
            Push::Start if words::can(&self.view, self.page) => {
                (self.send)(Cmd::Start(self.page));
            }
            Push::Start => self.nudged = true,
        }
        cx.notify();
    }
    fn toggle(&mut self, key: &str, cx: &mut Context<Self>) {
        self.nudged = false;
        (self.send)(Cmd::Toggle(key.to_owned()));
        cx.notify();
    }
    fn turn_page(&mut self, page: Job, cx: &mut Context<Self>) {
        self.page = page;
        self.nudged = false;
        self.spot = None;
        self.grip = None;
        cx.notify();
    }
    // Escape. False when there was nothing to leave.
    fn leave(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        if self.spot.take().is_some() {
            return true;
        }
        let runs = self.view.job != Job::None;
        if runs {
            self.stop();
        }
        runs
    }

    fn shown(&self, knob: &Knob, real: u32) -> u32 {
        let held = self.grip.as_ref().filter(|g| g.knob == *knob);
        held.map_or(real, |g| g.value)
    }
    fn turn(&mut self, knob: &Knob, value: u32, down: bool, cx: &mut Context<Self>) {
        let old = self.grip.replace(Grip {
            knob: knob.clone(),
            value,
            down,
            since: Instant::now(),
        });
        if old.is_some_and(|g| g.knob == *knob && g.value == value) {
            return;
        }
        (self.send)(match knob.clone() {
            Knob::Volume(key) => Cmd::Volume(key, value),
            Knob::Delay(key) => Cmd::Delay(self.page, key, value),
        });
        cx.notify();
    }
    fn seize(&mut self, knob: &Knob, value: u32, cx: &mut Context<Self>) {
        // A double click on the switch above must not end on a slider.
        let new = |t: Instant| t.elapsed() < Duration::from_millis(400);
        if !self.open.is_some_and(new) {
            self.turn(knob, value, true, cx);
        }
    }
    fn drag(
        &mut self,
        knob: &Knob,
        button: Option<MouseButton>,
        value: u32,
        cx: &mut Context<Self>,
    ) {
        let Some(g) = self.grip.as_mut().filter(|g| g.down && g.knob == *knob) else {
            return;
        };
        if button == Some(MouseButton::Left) {
            self.turn(knob, value, true, cx);
        } else {
            g.down = false;
        }
    }
}

fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}
fn col() -> Div {
    div().flex().flex_col()
}
fn label(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size + 6.))
        .text_color(rgb(color))
        .child(s.into())
}
fn bold(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    label(s, size, color).font_weight(FontWeight::SEMIBOLD)
}
fn heading(title: &'static str, text: &'static str) -> Div {
    col()
        .flex_shrink_0()
        .gap(px(2.))
        .child(bold(title, 20., INK))
        .child(label(text, 14., MUTED))
}
// Everything that can be pressed: reachable with Tab, with a name for screen readers.
fn press(id: impl Into<SharedString>, name: impl Into<SharedString>, role: Role) -> Stateful<Div> {
    let id = id.into();
    let selector = id.to_string();
    row()
        .id(id)
        .debug_selector(|| selector)
        .role(role)
        .aria_label(name)
        .flex_shrink_0()
        .cursor_pointer()
        .border_1()
        .border_color(rgba(0))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_color(rgb(RING)))
}
// Moves with the sound that goes to a device.
fn bars(level: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            for (i, share) in [0.55, 1., 0.75, 0.4].into_iter().enumerate() {
                let h = 4. + 16. * (level * share).clamp(0., 1.);
                let at = b.origin + point(px(6. * i as f32), b.size.height - px(h));
                let bar = Bounds::new(at, size(px(4.), px(h)));
                w.paint_quad(fill(bar, rgb(TEAL)).corner_radii(px(2.)));
            }
        },
    )
    .w(px(22.))
    .h(px(20.))
    .flex_shrink_0()
}

const THUMB: f32 = 8.;
impl Panel {
    fn slider(&self, knob: Knob, real: u32, name: String, cx: &Context<Self>) -> Stateful<Div> {
        let (max, step, small, large, unit) = match knob {
            Knob::Volume(_) => (100, 1, 2, 10, "%"),
            Knob::Delay(_) => (MAX_DELAY, 5, 5, 50, " ms"),
        };
        let value = self.shown(&knob, real);
        let at = move |b: Bounds<Pixels>, x: Pixels| {
            let room = f32::from(b.size.width) - 2. * THUMB;
            let share = (f32::from(x - b.left()) - THUMB) / room.max(1.);
            (share.clamp(0., 1.) * max as f32 / step as f32).round() as u32 * step
        };
        let place = Rc::new(Cell::new(Bounds::default()));
        let track = {
            let (place, knob, this) = (place.clone(), knob.clone(), cx.weak_entity());
            let share = value as f32 / max as f32;
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    place.set(b);
                    let x = b.left() + px(THUMB) + (b.size.width - px(2. * THUMB)) * share;
                    let y = b.top() + b.size.height / 2.;
                    let bar = |from: Pixels, to: Pixels| {
                        Bounds::from_corners(point(from, y - px(2.)), point(to, y + px(2.)))
                    };
                    let whole = bar(b.left(), b.right());
                    w.paint_quad(fill(whole, rgb(0xd3dee5)).corner_radii(px(2.)));
                    w.paint_quad(fill(bar(b.left(), x), rgb(TEAL)).corner_radii(px(2.)));
                    w.paint_quad(quad(
                        Bounds::centered_at(point(x, y), size(px(2. * THUMB), px(2. * THUMB))),
                        px(THUMB),
                        rgb(WHITE),
                        px(3.),
                        rgb(TEAL),
                        BorderStyle::Solid,
                    ));
                    // The mouse may leave the slider while it holds it.
                    let (k, t) = (knob.clone(), this.clone());
                    w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                        if phase.bubble() {
                            let value = at(b, e.position.x);
                            let _ = t.update(cx, |p, cx| p.drag(&k, e.pressed_button, value, cx));
                        }
                    });
                    w.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                        if phase.capture() {
                            let _ = this.update(cx, |p, cx| p.drag(&knob, None, 0, cx));
                        }
                    });
                },
            )
            .size_full()
        };
        let l = self.view.lang;
        let (kind, key) = match &knob {
            Knob::Volume(key) => (l.pick("Âm lượng", "Volume"), format!("volume-{key}")),
            Knob::Delay(key) => (l.pick("Bù trễ", "Delay"), format!("delay-{key}")),
        };
        let (k, down) = (knob.clone(), knob);
        press(key, format!("{kind} {name}"), Role::Slider)
            .aria_numeric_value(value.into())
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(max.into())
            .aria_value(format!("{value}{unit}"))
            .h(px(32.))
            .flex_1()
            .min_w_0()
            .rounded(px(8.))
            .child(track)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |p, e: &MouseDownEvent, _, cx| {
                    p.seize(&down, at(place.get(), e.position.x), cx);
                }),
            )
            .on_key_down(cx.listener(move |p, e: &KeyDownEvent, _, cx| {
                let now = p.shown(&k, real);
                let value = match e.keystroke.key.as_str() {
                    "left" | "down" => now.saturating_sub(small),
                    "right" | "up" => now + small,
                    "pagedown" => now.saturating_sub(large),
                    "pageup" => now + large,
                    "home" => 0,
                    "end" => max,
                    _ => return,
                };
                p.turn(&k, value.min(max), false, cx);
                cx.stop_propagation();
            }))
    }

    fn tabs(&self, cx: &Context<Self>) -> Div {
        let l = self.view.lang;
        let mut bar = row().gap(px(4.)).p(px(4.)).rounded(px(12.)).bg(rgb(GREY));
        for (page, name) in [
            (Job::Share, l.pick("Chia sẻ", "Share")),
            (Job::Film, l.pick("Rạp", "Cinema")),
        ] {
            let here = self.page == page;
            let runs = self.view.job == page;
            let color = if here { INK } else { MUTED };
            let mut tab = press(format!("tab-{page:?}"), name, Role::Tab)
                .aria_selected(here)
                .justify_center()
                .min_w(px(100.))
                .h(px(34.))
                .rounded(px(9.))
                .when(here, |s| s.bg(rgb(WHITE)))
                .when(!here, |s| s.hover(|s| s.bg(rgb(0xedf2f5))))
                .child(bold(name, 14., color))
                .on_click(cx.listener(move |p, _, _, cx| p.turn_page(page, cx)));
            if runs {
                tab = tab.child(div().size(px(7.)).rounded_full().bg(rgb(TEAL)));
            }
            bar = bar.child(tab);
        }
        bar
    }
    // One click changes to the other language. It is named in that language.
    fn language(&self, cx: &Context<Self>) -> Stateful<Div> {
        let other = self.view.lang.other();
        press("language", other.name(), Role::Button)
            .h(px(34.))
            .px(px(8.))
            .rounded(px(8.))
            .hover(|s| s.bg(rgb(GREY)))
            .child(bold(other.name(), 13., MUTED))
            .on_click(cx.listener(move |p, _, _, _| (p.send)(Cmd::Language(other))))
    }
    fn card(&self, r: &Row, cx: &Context<Self>) -> Stateful<Div> {
        let (text, lit) = words::place(r, &self.view);
        let key = r.key.clone();
        let on = r.ticked;
        let check = row()
            .size(px(24.))
            .flex_shrink_0()
            .justify_center()
            .rounded_full()
            .border_2()
            .border_color(rgb(if on { TEAL } else { 0xb4c3ce }))
            .when(on, |s| s.bg(rgb(TEAL)).child(icon(Icon::Check, 14., WHITE)));
        press(
            format!("device-{}", r.key),
            format!("{}, {text}", r.name),
            Role::CheckBox,
        )
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .w_full()
        .min_h(px(64.))
        .px(px(16.))
        .py(px(8.))
        .gap(px(14.))
        .rounded(px(14.))
        .bg(rgb(if on { TINT } else { WHITE }))
        .border_color(rgb(if on { 0x8bcebc } else { LINE }))
        .hover(|s| s.border_color(rgb(if on { TEAL } else { 0xa9bcc8 })))
        .focus_visible(|s| s.border_color(rgb(RING)))
        .child(check)
        .child(icon(r.kind.into(), 26., if on { TEAL } else { MUTED }))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .child(bold(r.name.clone(), 15., INK).truncate())
                .child(label(text, 13., if lit { TEAL } else { MUTED }).truncate()),
        )
        .when(r.level > 0.01 && !r.muted, |s| s.child(bars(r.level)))
        .on_click(cx.listener(move |p, _, _, cx| p.toggle(&key, cx)))
    }
    fn devices(&self, cx: &Context<Self>) -> Stateful<Div> {
        let l = self.view.lang;
        let rows = &self.view.rows;
        let mut list = col()
            .w_full()
            .max_w(px(COLUMN))
            .mx_auto()
            .px(px(24.))
            .pt(px(8.))
            .pb(px(16.))
            .gap(px(8.))
            .child(
                heading(
                    l.pick("Chọn tai nghe hoặc loa", "Choose headphones or speakers"),
                    l.pick(
                        "Nhạc trên máy sẽ phát ra mọi thiết bị bạn chọn.",
                        "Your PC will play on every device you select.",
                    ),
                )
                .pb(px(6.)),
            );
        for r in rows {
            list = list.child(self.card(r, cx));
        }
        if rows.len() >= 2 {
            let name = l.pick(
                "Kết nối thêm thiết bị Bluetooth",
                "Connect another Bluetooth device",
            );
            list = list.child(
                row().child(
                    press("connect", name, Role::Link)
                        .h(px(34.))
                        .px(px(8.))
                        .rounded(px(8.))
                        .hover(|s| s.bg(rgb(GREY)))
                        .child(icon(Icon::Plus, 14., TEAL))
                        .child(bold(name, 13.5, TEAL))
                        .on_click(|_, _, cx| cx.open_url("ms-settings:bluetooth")),
                ),
            );
        } else if self.view.ready {
            let text = l.pick(
                "Tai nghe và loa sẽ tự hiện ở đây khi kết nối với máy.",
                "Headphones and speakers appear here as soon as they are connected.",
            );
            list = list.child(label(text, 14., MUTED).pt(px(4.)));
        }
        div()
            .id("devices")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(list)
    }

    // One line for each device that plays: how loud, and how much later.
    fn mixer(&self, tall: f32, cx: &Context<Self>) -> Stateful<Div> {
        let l = self.view.lang;
        let value =
            |s: String, wide: f32| label(s, 13., INK).w(px(wide)).flex_shrink_0().text_right();
        let title = |s: &'static str| {
            let text = label(s, 12.5, MUTED).pl(px(4.));
            div().flex_1().min_w_0().child(text)
        };
        let members = self.members();
        let mut table = col()
            .id("mixer")
            .max_h(px(tall))
            .overflow_y_scroll()
            .flex_shrink_0()
            .gap(px(2.));
        if members.is_empty() {
            let text = l.pick("Chọn thiết bị trước.", "Select a device first.");
            return table.child(label(text, 13., MUTED));
        }
        table = table.child(
            row()
                .gap(px(10.))
                .child(div().w(px(118.)).flex_shrink_0())
                .child(title(l.pick("Âm lượng", "Volume")))
                .child(div().w(px(38.)).flex_shrink_0())
                .child(title(l.pick("Bù trễ", "Delay")))
                .child(div().w(px(50.)).flex_shrink_0()),
        );
        for r in members {
            let place = Spot::ALL
                .into_iter()
                .zip(&self.view.spots)
                .find(|(_, x)| x.as_ref().is_some_and(|x| x.key == r.key))
                .filter(|_| self.page == Job::Film);
            let name = place.map_or(r.name.as_str(), |(s, _)| hall::side(l, s));
            let mut line = row().h(px(34.)).flex_shrink_0().gap(px(10.)).child(
                bold(name.to_owned(), 13., INK)
                    .w(px(118.))
                    .flex_shrink_0()
                    .truncate(),
            );
            let Some(volume) = r.volume.filter(|_| r.state != State::Away) else {
                let text = l.pick("Chưa kết nối", "Not connected");
                table = table.child(line.child(label(text, 13., MUTED)));
                continue;
            };
            let knob = Knob::Volume(r.key.clone());
            let shown = self.shown(&knob, volume);
            line = line
                .child(self.slider(knob, volume, r.name.clone(), cx))
                .child(value(format!("{shown}%"), 38.));
            if let Some(delay) = r.delay {
                let knob = Knob::Delay(r.key.clone());
                let shown = self.shown(&knob, delay);
                line = line
                    .child(self.slider(knob, delay, r.name.clone(), cx))
                    .child(value(format!("{shown} ms"), 50.));
            } else {
                // May run on into the empty column behind it.
                let note = l.pick("luôn phát trước", "always plays first");
                let note = label(note, 13., MUTED).pl(px(4.));
                line = line
                    .child(div().flex_1().min_w_0().whitespace_nowrap().child(note))
                    .child(div().w(px(50.)).flex_shrink_0());
            }
            table = table.child(line);
            if let Some(text) = words::timing(l, r) {
                table = table.child(
                    label(text, 12., MUTED)
                        .debug_selector(|| "timing".into())
                        .flex_shrink_0()
                        .pl(px(128.))
                        .pb(px(4.)),
                );
            }
        }
        let hint = l.pick(
            "Nghe như bị vọng? Tăng bù trễ của thiết bị phát sớm hơn.",
            "Hear an echo? Raise the delay of the device that plays too early.",
        );
        table.child(
            row()
                .flex_shrink_0()
                .pt(px(4.))
                .child(label(hint, 12., MUTED).flex_1().min_w_0())
                .child(label(format!("SyncBeat {}", syncbeat::VERSION), 12., MUTED)),
        )
    }
    fn footer(&self, height: f32, cx: &Context<Self>) -> Div {
        let l = self.view.lang;
        let page = self.page;
        let (text, mut tone) = words::say(&self.view, page);
        let (push, name) = words::push(&self.view, page);
        let ready = push != Push::Start || words::can(&self.view, page);
        if self.nudged && !ready {
            tone = Tone::Bad;
        }
        let color = match tone {
            Tone::Plain => MUTED,
            Tone::Good => TEAL,
            Tone::Bad => RED,
        };
        let (bg, fg, hover) = match push {
            Push::Stop => (0xfae7ea, RED, 0xf5d7dc),
            _ if ready => (TEAL, WHITE, 0x006459),
            _ => (0xdde6ec, MUTED, 0xd3dee5),
        };
        let mut status = row().min_h(px(34.)).child(
            bold(text, 14., color)
                .debug_selector(|| "status".into())
                .flex_1()
                .min_w_0(),
        );
        let silent: Vec<String> = words::silent(&self.view, page);
        if !silent.is_empty() {
            let unmute = l.pick("Bật tiếng", "Unmute");
            status = status.child(
                press("unmute", unmute, Role::Button)
                    .h(px(34.))
                    .px(px(14.))
                    .rounded(px(9.))
                    .bg(rgb(GREY))
                    .hover(|s| s.bg(rgb(0xd3dee5)))
                    .focus_visible(|s| s.border_color(rgb(RING)))
                    .child(bold(unmute, 13.5, INK))
                    .on_click(cx.listener(move |p, _, _, _| {
                        for key in &silent {
                            (p.send)(Cmd::Unmute(key.clone()));
                        }
                    })),
            );
        }
        let open = self.open.is_some();
        let more = l.pick("Âm lượng và đồng bộ", "Volume and sync");
        let mut inner = col()
            .w_full()
            .max_w(px(COLUMN))
            .mx_auto()
            .px(px(24.))
            .pt(px(8.))
            .pb(px(20.))
            .gap(px(8.))
            .child(
                row().child(
                    press("more", more, Role::Button)
                        .aria_expanded(open)
                        .h(px(32.))
                        .ml(px(-8.))
                        .px(px(8.))
                        .rounded(px(8.))
                        .hover(|s| s.bg(rgb(BG)))
                        .child(bold(more, 13.5, INK))
                        .child(icon(if open { Icon::Up } else { Icon::Down }, 14., MUTED))
                        .on_click(cx.listener(|p, _, _, cx| {
                            p.open = p.open.is_none().then(Instant::now);
                            cx.notify();
                        })),
                ),
            );
        if open {
            // Leaves the heading of the page visible in a small window.
            inner = inner.child(self.mixer((height - 290.).clamp(110., 240.), cx));
        }
        inner = inner.child(status).child(
            press("main", name, Role::Button)
                .w_full()
                .h(px(50.))
                .justify_center()
                .rounded(px(13.))
                .bg(rgb(bg))
                .hover(move |s| s.bg(rgb(hover)))
                .focus_visible(|s| s.border_color(rgb(RING)))
                .child(bold(name, 16., fg))
                .on_click(cx.listener(|p, _, _, cx| p.press(cx))),
        );
        div()
            .flex_shrink_0()
            .bg(rgb(WHITE))
            .border_t_1()
            .border_color(rgb(LINE))
            .child(inner)
    }
}
impl Render for Panel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let area = w.viewport_size();
        let page = if self.page == Job::Film {
            self.hall(f32::from(area.width), cx).into_any_element()
        } else {
            self.devices(cx).into_any_element()
        };
        col()
            .size_full()
            .font_family("Segoe UI")
            .bg(rgb(BG))
            .text_color(rgb(INK))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "tab" {
                    if e.keystroke.modifiers.shift {
                        w.focus_prev(cx);
                    } else {
                        w.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .child(
                row()
                    .relative()
                    .flex_shrink_0()
                    .w_full()
                    .max_w(px(COLUMN))
                    .mx_auto()
                    .justify_center()
                    .pt(px(14.))
                    .pb(px(10.))
                    .child(self.tabs(cx))
                    // Its text ends where the cards end.
                    .child(self.language(cx).absolute().top(px(18.)).right(px(15.))),
            )
            .child(page)
            .child(self.footer(f32::from(area.height), cx))
    }
}
