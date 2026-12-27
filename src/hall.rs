// Cinema page: the room picture, which speaker stands where, and the two side speakers.
use super::*;
use crate::room::{self, State, Unit};
use std::{collections::BTreeMap, sync::atomic::AtomicU32};
use syncbeat::{
    cinema::{self, Found, Seats, Speaker},
    safety::Meter,
};

const AMBER: u32 = 0xf3bc56;
const NIGHT: u32 = 0x0b1222;
const PALE: u32 = 0xb9c6de;

#[derive(Default)]
pub(super) struct Stand {
    seats: Seats,
    pub(super) open: Option<Spot>, // position whose list of speakers is shown
    center: Arc<Meter>,
    // Volume and delay of every output on this page. Separate from the controls of the
    // headphone pages, so a level chosen for a speaker can never reach a headphone.
    knobs: BTreeMap<String, Arc<Controls>>,
    lanes: Vec<(String, Arc<AtomicU32>)>,
    chime: Option<Spot>,
    looked: Option<Instant>,
}

// A speaker on its way to another position. Also the small label under the pointer.
#[derive(Clone)]
struct Carry {
    from: Spot,
    name: SharedString,
}
impl Render for Carry {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        label(self.name.clone(), 13., NIGHT)
            .font_family("Segoe UI")
            .font_weight(FontWeight::SEMIBOLD)
            .bg(rgb(AMBER))
            .rounded(px(8.))
            .px(px(12.))
            .py(px(5.))
    }
}

fn place(spot: Spot) -> &'static str {
    match spot {
        Spot::Left => "bên trái",
        Spot::Center => "ở giữa",
        Spot::Right => "bên phải",
    }
}

impl Desk {
    fn at(&self, spot: Spot) -> Option<usize> {
        let id = self.hall.seats.at(spot)?;
        self.list.iter().position(|r| r.dev.id == id)
    }
    fn seated(&self, spot: Spot) -> Option<&Row> {
        self.at(spot).map(|i| &self.list[i])
    }
    fn speaker(&self, id: &str) -> Speaker {
        self.prefs
            .cinema
            .speakers
            .get(id)
            .cloned()
            .unwrap_or_default()
    }
    // Name to show, and whether the speaker is there.
    fn who(&self, spot: Spot) -> (SharedString, bool) {
        if let Some(r) = self.seated(spot) {
            return (cinema::short(&r.dev.name).to_owned().into(), true);
        }
        let Some(id) = self.hall.seats.at(spot) else {
            return ("Chưa có loa".into(), false);
        };
        let name = self.speaker(id).name;
        let name = if name.is_empty() {
            "Loa đã chọn"
        } else {
            &name
        };
        (format!("{name} · chưa kết nối").into(), false)
    }
    pub(super) fn take_seats(&mut self) {
        let mut seats = self.prefs.cinema.seats.clone().unwrap_or_default();
        let found: Vec<_> = self
            .list
            .iter()
            .map(|r| Found {
                id: &r.dev.id,
                name: &r.dev.name,
                bluetooth: r.dev.bluetooth,
                main: r.dev.main,
            })
            .collect();
        seats.fill(&found);
        self.hall.seats = seats;
        self.hall.open = None;
        self.hall.knobs = self
            .list
            .iter()
            .map(|r| {
                let s = self.speaker(&r.dev.id);
                (r.dev.id.clone(), Arc::new(Controls::new(s.volume, s.delay)))
            })
            .collect();
    }
    fn knob(&self, spot: Spot) -> Option<&Arc<Controls>> {
        self.hall.knobs.get(self.hall.seats.at(spot)?)
    }
    // Fresh counters and meters, same volume and delay.
    fn renew(&mut self, id: &str) -> Arc<Controls> {
        let old = self.hall.knobs.entry(id.into()).or_default();
        *old = Arc::new(Controls::new(
            old.volume.load(Relaxed),
            old.delay.load(Relaxed),
        ));
        old.clone()
    }
    // Saved only after the user has arranged or started something, so that speakers
    // connected one after another still end up in the suggested positions.
    fn keep_seats(&mut self) {
        for spot in Spot::ALL {
            if let Some(r) = self.at(spot).map(|i| &self.list[i]) {
                self.prefs
                    .cinema
                    .speakers
                    .entry(r.dev.id.clone())
                    .or_default()
                    .name = cinema::short(&r.dev.name).into();
            }
        }
        self.prefs.cinema.seats = Some(self.hall.seats.clone());
        self.dirty();
    }
    fn confirmed(&self) -> bool {
        Spot::ALL
            .into_iter()
            .filter_map(|s| self.seated(s))
            .all(|r| self.speaker(&r.dev.id).confirmed)
    }
    fn sides(&self) -> usize {
        [Spot::Left, Spot::Right]
            .into_iter()
            .filter(|s| self.seated(*s).is_some())
            .count()
    }
    pub(super) fn hall_ready(&self) -> bool {
        !self.busy()
            && Page::Cinema.ready(
                self.sides(),
                self.seated(Spot::Center).is_some(),
                self.confirmed(),
                true,
            )
    }
    pub(super) fn ringing(&self) -> bool {
        self.session.is_some() && self.hall.chime.is_some()
    }
    fn filming(&self) -> bool {
        self.session.is_some() && self.hall.chime.is_none()
    }
    pub(super) fn start_hall(&mut self) {
        if !self.hall_ready() {
            return;
        }
        let Some(center) = self.seated(Spot::Center).map(|r| r.dev.id.clone()) else {
            return;
        };
        self.keep_seats();
        self.hall.open = None;
        self.hall.chime = None;
        self.hall.center = Arc::default();
        self.hall.lanes.clear();
        let mut targets = Vec::new();
        for spot in [Spot::Left, Spot::Right] {
            let id = self.seated(spot).map(|r| r.dev.id.clone());
            let (Some(id), Some(lane)) = (id, spot.lane()) else {
                continue;
            };
            targets.push((id.clone(), self.renew(&id)));
            self.hall.lanes.push((id, Arc::new(AtomicU32::new(lane))));
        }
        for r in &mut self.list {
            r.status.clear();
            r.lost = false;
        }
        self.error.clear();
        self.note = "Đang mở loa…".into();
        self.session = Some(windows::launch(Plan {
            mode: Mode::Cinema(crate::windows::Hall {
                center,
                level: self.hall.center.clone(),
                lanes: self.hall.lanes.iter().map(|(_, l)| l.clone()).collect(),
            }),
            targets,
            buffer: 0,
        }));
    }
    fn ring(&mut self, spot: Spot) {
        let Some(id) = self.seated(spot).map(|r| r.dev.id.clone()) else {
            return;
        };
        if !self.speaker(&id).confirmed {
            return;
        }
        let knob = if spot == Spot::Center {
            // At the level Windows has, as the film.
            let knob = Arc::new(Controls::new(100, 0));
            self.hall.center = knob.meter.clone();
            knob
        } else {
            self.renew(&id)
        };
        let targets = vec![(id, knob)];
        self.error.clear();
        self.note = format!("Đang thử loa {}.", place(spot));
        self.hall.chime = Some(spot);
        self.session = Some(windows::launch(Plan {
            mode: Mode::Chime,
            targets,
            buffer: 0,
        }));
    }
    // What the footer says when a session is over.
    pub(super) fn hall_ended(&mut self) -> &'static str {
        if self.hall.chime.take().is_some() {
            ""
        } else {
            "Rạp đã tắt. Phim vẫn phát ở loa giữa."
        }
    }
    fn swap_seats(&mut self, a: Spot, b: Spot) {
        // The center cannot change while the film is being listened to there.
        if a == b || self.filming() && (a == Spot::Center || b == Spot::Center) {
            return;
        }
        self.hall.seats.swap(a, b);
        for (id, lane) in &self.hall.lanes {
            if let Some(n) = self.hall.seats.find(id).and_then(Spot::lane) {
                lane.store(n, Relaxed);
            }
        }
        self.keep_seats();
    }
    // Operations of this page. The caller has already refused what a running film forbids.
    pub(super) fn act_hall(&mut self, op: Op, shift: bool) {
        match op {
            Op::Open(spot) => {
                self.hall.open = (self.hall.open != Some(spot)).then_some(spot);
            }
            Op::Close => self.hall.open = None,
            Op::Seat(spot, choice) => {
                let id = choice
                    .and_then(|i| self.list.get(i))
                    .map(|r| r.dev.id.clone());
                self.hall.seats.put(spot, id);
                self.hall.open = None;
                self.error.clear();
                self.note.clear();
                self.keep_seats();
            }
            Op::Swap(a, b) => {
                self.hall.open = None;
                self.swap_seats(a, b);
            }
            Op::Speakers => {
                for spot in Spot::ALL {
                    if let Some(id) = self.seated(spot).map(|r| r.dev.id.clone()) {
                        self.prefs.cinema.speakers.entry(id).or_default().confirmed = true;
                    }
                }
                self.keep_seats();
            }
            Op::Chime(spot) => self.ring(spot),
            Op::Sound => {
                if std::process::Command::new("explorer.exe")
                    .arg("ms-settings:sound")
                    .spawn()
                    .is_err()
                {
                    self.error = "Không mở được cài đặt âm thanh.".into();
                }
            }
            Op::Gain(spot, n) | Op::Late(spot, n) => {
                let (Some(id), Some(c)) = (self.hall.seats.at(spot), self.knob(spot)) else {
                    return;
                };
                let (id, c) = (id.to_owned(), c.clone());
                let step = n * if shift { 20 } else { 5 };
                let gain = matches!(op, Op::Gain(..));
                let (knob, max) = if gain {
                    (&c.volume, 100)
                } else {
                    (&c.delay, MAX_DELAY)
                };
                let v = knob.load(Relaxed).saturating_add_signed(step).min(max);
                knob.store(v, Relaxed);
                let s = self.prefs.cinema.speakers.entry(id).or_default();
                if gain {
                    s.volume = v;
                } else {
                    s.delay = v;
                }
                self.dirty();
            }
            _ => (),
        }
    }

    // Looks for speakers that came or went, in the background. A full scan follows only
    // when something changed.
    pub(super) fn look(&mut self, now: bool) {
        let pause = Duration::from_millis(panel::LOOK_MS - 100);
        if self.page != Page::Cinema
            || !self.foreground
            || self.busy()
            || self.peek.is_some()
            || !now && self.hall.looked.is_some_and(|t| t.elapsed() < pause)
        {
            return;
        }
        self.hall.looked = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        self.peek = Some(rx);
        std::thread::spawn(move || {
            let seen = crate::endpoint::Apartment::enter()
                .ok()
                .and_then(|_com| crate::endpoint::glance().ok());
            let _ = tx.send(seen);
        });
    }
    // True when the page has to be drawn again.
    pub(super) fn looked(&mut self) -> bool {
        let Some(result) = self.peek.as_ref().map(|r| r.try_recv()) else {
            return false;
        };
        if matches!(result, Err(TryRecvError::Empty)) {
            return false;
        }
        self.peek = None;
        let Ok(Some((main, mut ids))) = result else {
            return false;
        };
        if self.busy() || self.page != Page::Cinema {
            return false;
        }
        ids.sort_unstable();
        let mut known: Vec<_> = self.list.iter().map(|r| &r.dev.id).collect();
        known.sort_unstable();
        if !ids.iter().eq(known) {
            self.rescan();
            return true;
        }
        let mut changed = false;
        for r in &mut self.list {
            let now = Some(&r.dev.id) == main.as_ref();
            changed |= r.dev.main != now;
            r.dev.main = now;
        }
        if changed && self.prefs.cinema.seats.is_none() {
            self.take_seats();
        }
        changed
    }

    fn unit(&self, spot: Spot) -> Unit {
        let row = self.seated(spot);
        let shape = row.map_or_else(
            || {
                self.hall.seats.at(spot).map_or(cinema::Shape::Crate, |id| {
                    cinema::shape(&self.speaker(id).name)
                })
            },
            |r| cinema::shape(&r.dev.name),
        );
        let sounding = self.session.is_some() && self.hall.chime.is_none_or(|s| s == spot);
        let state = match row {
            None if self.hall.seats.at(spot).is_none() => State::Empty,
            None => State::Away,
            Some(r) if r.lost => State::Away,
            Some(_) if sounding => State::Playing,
            Some(_) => State::Ready,
        };
        Unit {
            shape,
            state,
            level: self.level(spot),
        }
    }
    fn level(&self, spot: Spot) -> f32 {
        if self.session.is_none() || self.hall.chime.is_some_and(|s| s != spot) {
            return 0.;
        }
        let bits = match spot {
            Spot::Center => self.hall.center.rms.load(Relaxed),
            _ => self.knob(spot).map_or(0, |c| c.meter.rms.load(Relaxed)),
        };
        cinema::glow(bits)
    }

    pub(super) fn hall_hint(&self) -> (&'static str, u32) {
        if self.seated(Spot::Center).is_none() {
            ("Chọn loa ở giữa, là loa đang phát tiếng phim.", MUTED)
        } else if self.sides() == 0 {
            (
                "Kết nối thêm loa trong Bluetooth Windows. Loa mới sẽ tự hiện ở đây.",
                MUTED,
            )
        } else if !self.confirmed() {
            ("Xác nhận các loa phía trên trước khi bật.", MUTED)
        } else if self.seated(Spot::Center).is_some_and(|r| !r.dev.main) {
            ("Đổi đầu ra Windows sang loa giữa trước khi mở phim.", MUTED)
        } else {
            ("Sẵn sàng. Bật Rạp rồi mở phim.", TEAL)
        }
    }
    pub(super) fn hall_page(&self, view: Size<Pixels>, cx: &Context<Self>) -> Stateful<Div> {
        let width = f32::from(view.width) - 44.;
        // Head, tabs and footer take 192 px, padding, gaps and the three cards 208.
        let mut left = f32::from(view.height) - 192. - 208.;
        let ask = !self.confirmed();
        if ask {
            left -= 62.;
        }
        let height = left.clamp(272., 470.).min(0.62 * width);
        let mut page = scroller().child(self.room(width, height, cx));
        if ask {
            page = page.child(self.question(cx));
        }
        let mut cards = div().flex().flex_shrink_0().items_stretch().gap(px(12.));
        for spot in Spot::ALL {
            cards = cards.child(self.seat_card(spot, cx).flex_1().min_w_0());
        }
        page = page.child(cards);
        page = page.child(
            row()
                .flex_shrink_0()
                .child(
                    small("Mỗi lần bấm đổi 5% hoặc 5 ms, giữ Shift để đổi 20.   ·   Tiếng bên đến sớm hơn giữa thì tăng Bù trễ.")
                        .flex_1()
                        .min_w_0(),
                )
                .child(toggle(
                    cx,
                    if self.details {
                        "Ẩn chi tiết"
                    } else {
                        "Thông số đồng bộ"
                    },
                    Op::Details,
                    self.details,
                    true,
                )),
        );
        if self.details {
            if self.session.is_some() && !self.usage.text.is_empty() {
                page = page.child(
                    label(format!("SyncBeat   ·   {}", self.usage.text), 13., TEAL).flex_shrink_0(),
                );
            }
            for spot in [Spot::Left, Spot::Right] {
                let (Some(r), Some(c)) = (self.seated(spot), self.knob(spot)) else {
                    continue;
                };
                page = page.child(small(format!(
                    "{}:  {}   ·   Bù tốc độ {} ppm   ·   Hụt {}   ·   Căn lại {}",
                    cinema::short(&r.dev.name),
                    c.meter.text(),
                    c.drift.load(Relaxed),
                    c.underruns.load(Relaxed),
                    c.resyncs.load(Relaxed)
                )));
            }
        }
        page
    }
    fn question(&self, cx: &Context<Self>) -> Div {
        let names: Vec<_> = Spot::ALL
            .into_iter()
            .filter_map(|s| self.seated(s))
            .map(|r| cinema::short(&r.dev.name))
            .collect();
        row()
            .flex_shrink_0()
            .gap(px(14.))
            .bg(rgb(0xfff6e2))
            .border_1()
            .border_color(rgb(0xe9c987))
            .rounded(px(12.))
            .px(px(14.))
            .py(px(9.))
            .child(
                label(
                    format!(
                        "{} là loa, không phải tai nghe? Rạp phát to hơn các chế độ khác.",
                        names.join(", ")
                    ),
                    13.,
                    INK,
                )
                .flex_1()
                .min_w_0(),
            )
            .child(toggle(
                cx,
                if names.len() > 1 {
                    "Đúng, đều là loa"
                } else {
                    "Đúng, là loa"
                },
                Op::Speakers,
                true,
                !names.is_empty() && !self.busy(),
            ))
    }

    fn room(&self, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let idle = !self.busy() || self.ringing();
        let mut view = div()
            .relative()
            .flex_shrink_0()
            .w(px(w))
            .h(px(h))
            .rounded(px(12.))
            .overflow_hidden()
            .bg(linear_gradient(
                180.,
                linear_color_stop(rgb(0x080d19), 0.),
                linear_color_stop(rgb(0x0e1a33), 1.),
            ))
            .child(room::picture(Spot::ALL.map(|s| self.unit(s))))
            .child(
                col()
                    .absolute()
                    .left(px(16.))
                    .bottom(px(10.))
                    .gap(px(0.))
                    .child(label("Nhìn từ sau ghế, hướng về màn hình", 12., 0x8f9fbd)),
            )
            .child(
                label(
                    if self.filming() {
                        "Kéo loa bên này sang bên kia để hoán vị"
                    } else {
                        "Bấm một loa để đổi, kéo để hoán vị"
                    },
                    12.,
                    0x8f9fbd,
                )
                .absolute()
                .right(px(16.))
                .bottom(px(10.)),
            );
        for spot in Spot::ALL {
            view = view.child(self.position(spot, w, h, idle, cx));
        }
        if idle || self.filming() {
            view = view.child(
                night(
                    cx,
                    "Đổi trái ↔ phải",
                    Op::Swap(Spot::Left, Spot::Right),
                    self.hall.seats.left.is_some() || self.hall.seats.right.is_some(),
                )
                .absolute()
                .right(px(12.))
                .top(px(12.)),
            );
        }
        if let Some(spot) = self.hall.open.filter(|_| idle) {
            view = view.child(self.choices(spot, w, h, cx));
        }
        view
    }
    // One position in the picture: a button that opens the list, and a place to drop on.
    fn position(
        &self,
        spot: Spot,
        w: f32,
        h: f32,
        idle: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (x, y, aw, ah) = room::area(spot, w, h);
        let (name, here) = self.who(spot);
        let side = spot != Spot::Center;
        let movable = here && (idle || side && self.filming());
        let role = match spot {
            Spot::Left => "TRÁI · ngang ghế",
            Spot::Center => "GIỮA · dưới màn hình",
            Spot::Right => "PHẢI · ngang ghế",
        };
        let mut cell = col()
            .id(("position", spot as usize))
            .debug_selector(|| format!("position-{spot:?}"))
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(aw))
            .h(px(ah))
            .px(px(6.))
            .pb(px(2.))
            .gap(px(0.))
            .justify_end()
            .items_center()
            .rounded(px(10.))
            .border_1()
            .border_color(rgba(0))
            .role(Role::Button)
            .aria_label(format!("Vị trí {}: {name}. Bấm để đổi loa.", place(spot)))
            .child(
                label(name.clone(), 13., if here { WHITE } else { PALE })
                    .font_weight(FontWeight::SEMIBOLD)
                    .max_w_full()
                    .truncate(),
            )
            .child(label(role, 11.5, PALE).max_w_full().truncate());
        if self.hall.open == Some(spot) {
            cell = cell.border_color(rgb(AMBER)).bg(rgba(0xf3bc5614));
        }
        if idle {
            cell = cell
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus_visible(|s| s.border_color(rgb(0x7db4ff)))
                .hover(|s| s.bg(rgba(0xffffff0c)))
                .on_click(cx.listener(move |a, _, _, cx| a.act(Op::Open(spot), false, cx)));
        }
        if movable {
            cell = cell.on_drag(Carry { from: spot, name }, |carry, _, _, cx| {
                cx.new(|_| carry.clone())
            });
        }
        if idle || side && self.filming() {
            cell = cell
                .drag_over::<Carry>(move |s, carry, _, _| {
                    if carry.from == spot {
                        s
                    } else {
                        s.border_color(rgb(AMBER)).bg(rgba(0xf3bc5629))
                    }
                })
                .on_drop(cx.listener(move |a, carry: &Carry, _, cx| {
                    a.act(Op::Swap(carry.from, spot), false, cx)
                }));
        }
        cell
    }
    fn choices(&self, spot: Spot, w: f32, h: f32, cx: &Context<Self>) -> Stateful<Div> {
        // Next to the position, so the speaker that is about to change stays visible.
        let (x, _, aw, _) = room::area(spot, w, h);
        let wide = 320f32;
        let left = match spot {
            Spot::Right => x - wide - 8.,
            _ => x + aw + 8.,
        }
        .clamp(12., w - wide - 12.);
        let mut list = col()
            .id("choices")
            .debug_selector(|| "choices".into())
            .occlude()
            .overflow_y_scroll()
            .absolute()
            .left(px(left))
            .top(px(12.))
            .w(px(wide))
            .max_h(px(h - 24.))
            .p(px(10.))
            .gap(px(4.))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(0x3b4c6e))
            .bg(rgb(0x131d33))
            .child(
                row()
                    .pl(px(6.))
                    .child(
                        label(format!("Chọn loa {}", place(spot)), 13., WHITE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .child(night(cx, "Đóng", Op::Close, true)),
            );
        for (i, r) in self.list.iter().enumerate() {
            let now = self.hall.seats.find(&r.dev.id);
            let mark = match now {
                Some(s) if s == spot => "đang ở đây".to_owned(),
                Some(s) => format!("đang {}", place(s)),
                None => String::new(),
            };
            list = list.child(option(
                cx,
                cinema::short(&r.dev.name).to_owned(),
                mark,
                Op::Seat(spot, Some(i)),
                now == Some(spot),
            ));
        }
        if spot != Spot::Center {
            list = list.child(option(
                cx,
                "Để trống".into(),
                String::new(),
                Op::Seat(spot, None),
                self.hall.seats.at(spot).is_none(),
            ));
        }
        list
    }

    fn seat_card(&self, spot: Spot, cx: &Context<Self>) -> Div {
        let (name, here) = self.who(spot);
        let row_of = self.seated(spot);
        let head = match spot {
            Spot::Left => "Bên trái",
            Spot::Center => "Giữa",
            Spot::Right => "Bên phải",
        };
        let ringing = self.hall.chime == Some(spot) && self.session.is_some();
        let can_ring = row_of.is_some_and(|r| self.speaker(&r.dev.id).confirmed)
            && (!self.busy() || self.ringing());
        let mut card = card().gap(px(6.)).py(px(12.)).child(
            row()
                .child(
                    col()
                        .gap(px(0.))
                        .flex_1()
                        .min_w_0()
                        .child(small(head))
                        .child(if here {
                            title(name).truncate()
                        } else {
                            label(name, 15., MUTED).truncate()
                        }),
                )
                .child(toggle(
                    cx,
                    if ringing { "Đang thử" } else { "Nghe thử" },
                    Op::Chime(spot),
                    ringing,
                    can_ring,
                )),
        );
        let Some(r) = row_of else {
            return card.child(small(if self.filming() {
                "Để dùng vị trí này: kết nối loa, dừng Rạp rồi bật lại."
            } else if self.hall.seats.at(spot).is_some() {
                "Bật loa. Loa sẽ tự hiện lại khi Windows kết nối xong."
            } else {
                "Kết nối loa trong Bluetooth Windows, hoặc bấm vào vị trí này trong hình để chọn."
            }));
        };
        let trouble = if r.lost {
            "Mất kết nối. Đang chờ loa trở lại…"
        } else {
            r.status.as_str()
        };
        if spot == Spot::Center {
            if !r.dev.main && !self.filming() {
                let now = self
                    .list
                    .iter()
                    .find(|r| r.dev.main)
                    .map_or("thiết bị khác", |r| cinema::short(&r.dev.name))
                    .to_owned();
                return card
                    .child(label(
                        format!("Windows đang phát ra {now}. Đổi đầu ra sang loa giữa để có tiếng phim."),
                        13.,
                        RED,
                    ))
                    .child(row().child(control(cx, "Mở cài đặt âm thanh", Op::Sound, true)));
            }
            card = if trouble.is_empty() {
                card.child(small(
                    "Windows phát phim thẳng ra loa này. Chỉnh to nhỏ bằng âm lượng Windows.",
                ))
            } else {
                card.child(label(trouble.to_owned(), 13., RED))
            };
            return card.child(div().flex_1()).child(self.meter(spot));
        }
        let (vol, late) = self
            .knob(spot)
            .map_or((0, 0), |c| (c.volume.load(Relaxed), c.delay.load(Relaxed)));
        card = card
            .child(
                row()
                    .child(small("Âm lượng").w(px(62.)))
                    .child(control(cx, "−", Op::Gain(spot, -1), vol > 0))
                    .child(title(format!("{vol}%")).w(px(60.)).text_center())
                    .child(control(cx, "+", Op::Gain(spot, 1), vol < 100)),
            )
            .child(
                row()
                    .child(small("Bù trễ").w(px(62.)))
                    .child(control(cx, "−", Op::Late(spot, -1), late > 0))
                    .child(title(format!("{late} ms")).w(px(60.)).text_center())
                    .child(control(cx, "+", Op::Late(spot, 1), late < MAX_DELAY)),
            );
        if trouble.is_empty() {
            card.child(self.meter(spot))
        } else {
            card.child(label(trouble.to_owned(), 13., RED))
        }
    }
    // Same level as the glow in the picture. The number says it without color.
    fn meter(&self, spot: Spot) -> Div {
        let level = self.level(spot);
        let on = self.session.is_some();
        row()
            .h(px(16.))
            .child(
                div()
                    .flex_1()
                    .h(px(6.))
                    .rounded_full()
                    .bg(rgb(0xe6edf2))
                    .child(
                        div()
                            .h_full()
                            .w(relative(level))
                            .rounded_full()
                            .bg(rgb(0xc98a1b)),
                    ),
            )
            .child(
                small(if on {
                    format!("{:.0}", level * 100.)
                } else {
                    "–".into()
                })
                .w(px(26.))
                .text_right(),
            )
    }
}

// Button on the dark picture.
fn night(cx: &Context<Desk>, text: &'static str, op: Op, enabled: bool) -> Stateful<Div> {
    let b = button(cx, text, op, StyleBtn::Dark, enabled);
    if enabled {
        b
    } else {
        b.bg(rgb(0x18243d))
            .border_color(rgb(0x18243d))
            .text_color(rgb(0x7486a6))
    }
}
fn option(cx: &Context<Desk>, name: String, mark: String, op: Op, on: bool) -> Stateful<Div> {
    row()
        .id(format!("{op:?}"))
        .debug_selector(|| format!("{op:?}"))
        .flex_shrink_0()
        .min_h(px(40.))
        .px(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(rgba(0))
        .bg(rgb(if on { 0x2a3a5c } else { 0x18243d }))
        .hover(|s| s.bg(rgb(0x31446b)))
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_color(rgb(0x7db4ff)))
        .role(Role::Button)
        .aria_label(format!("{name} {mark}"))
        .child(
            label(name, 13., WHITE)
                .font_weight(FontWeight::SEMIBOLD)
                .flex_1()
                .min_w_0()
                .truncate(),
        )
        .child(label(mark, 12., PALE).flex_shrink_0())
        .on_click(cx.listener(move |a, _, _, cx| a.act(op, false, cx)))
}
