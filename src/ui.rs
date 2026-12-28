use crate::windows::{self, Active, Endpoint, Event, Mode, Plan};
use gpui_kit::{prelude::*, *};
use std::{
    sync::{
        atomic::Ordering::Relaxed,
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};
use syncbeat::cinema::Spot;
use syncbeat::panel::{self, Page};
use syncbeat::{
    engine::{Controls, MAX_DELAY},
    prefs::Prefs,
};
#[path = "hall.rs"]
mod hall;

const INK: u32 = 0x162840;
const MUTED: u32 = 0x526982;
const TEAL: u32 = 0x00786b;
const TINT: u32 = 0xe0f6ef;
const LINE: u32 = 0xdce5eb;
const WHITE: u32 = 0xffffff;
const BG: u32 = 0xf3f6f9;
const RED: u32 = 0xb5283d;
pub fn run() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(938.), px(742.)), cx);
        let config = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(780.), px(570.))),
            titlebar: Some(TitlebarOptions {
                title: Some("SyncBeat".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        gpui_kit::open_window(config, cx, |w, cx| {
            cx.new(|cx: &mut Context<Desk>| {
                let mut a = Desk::default();
                a.prefs = Prefs::load();
                let focus = cx.focus_handle();
                w.focus(&focus, cx);
                a.focus = Some(focus);
                Desk::bind_stop(w, cx);
                cx.observe_window_activation(w, |a, w, cx| {
                    a.foreground = w.is_window_active() && w.is_visible();
                    a.look(true);
                    a.arm(cx);
                    cx.notify()
                })
                .detach();
                cx.observe_window_visibility(w, |a, _, w, cx| {
                    a.foreground = w.is_window_active() && w.is_visible();
                    cx.notify()
                })
                .detach();
                a.foreground = true;
                a.scan();
                a.arm(cx);
                a
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
struct Row {
    dev: Endpoint,
    pick: bool,
    c: Arc<Controls>,
    status: String,
    lost: bool,
}
type Scan = Result<(Vec<Endpoint>, Vec<Endpoint>), String>;
// The output Windows plays to, and all outputs. None when Windows did not answer.
type Glance = Option<(Option<String>, Vec<String>)>;
#[derive(Default)]
struct Desk {
    focus: Option<FocusHandle>,
    foreground: bool,
    usage: crate::usage::Usage,
    last_clock: u64,
    armed: bool,
    choosing: bool,
    list: Vec<Row>,
    mics: Vec<Endpoint>,
    source: usize,
    mic: usize,
    page: Page,
    file: Option<Arc<syncbeat::media::Selection>>,
    session: Option<Active>,
    scan: Option<Receiver<Scan>>,
    prefs: Prefs,
    dirty: Option<Instant>,
    note: String,
    error: String,
    measured: Vec<(String, u32)>,
    details: bool,
    save_error: bool,
    approved: bool,
    removed: bool,
    hall: hall::Stand,
    peek: Option<Receiver<Glance>>,
}
impl Desk {
    fn bind_stop(window: &Window, cx: &mut Context<Self>) {
        // A focused button can disappear after launch or stop. Escape belongs to
        // this window even when there is no longer a focused element in the tree.
        let id = window.window_handle();
        let this = cx.weak_entity();
        cx.intercept_keystrokes(move |event, w, cx| {
            if w.window_handle() == id && event.keystroke.key == "escape" {
                let _ = this.update(cx, |a, cx| {
                    if a.session.is_some() {
                        a.act(Op::Stop, false, cx);
                        cx.stop_propagation();
                    } else if a.hall.open.is_some() {
                        a.act(Op::Close, false, cx);
                        cx.stop_propagation();
                    }
                });
            }
        })
        .detach();
    }
    fn scan(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.scan = Some(rx);
        self.list.clear();
        self.mics.clear();
        self.measured.clear();
        self.source = 0;
        self.mic = 0;
        self.approved = false;
        self.removed = false;
        self.note = "Đang tìm thiết bị…".into();
        self.error.clear();
        thread_scan(tx);
    }
    // Same as scan, but the page keeps showing the old list until the new one is there.
    fn rescan(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.scan = Some(rx);
        thread_scan(tx);
    }
    fn live(&self) -> bool {
        self.page == Page::System
    }
    fn pickable(&self, i: usize) -> bool {
        !self.live() || i != self.source
    }
    fn count(&self) -> usize {
        self.list
            .iter()
            .enumerate()
            .filter(|(i, r)| r.pick && self.pickable(*i))
            .count()
    }
    fn dirty(&mut self) {
        self.dirty = Some(Instant::now());
    }
    fn persist(&mut self) {
        if self.dirty.take().is_some() {
            self.save_error = self.prefs.save().is_err();
        }
    }
    fn load_levels(&mut self) {
        let live = self.live();
        for r in &mut self.list {
            let cfg = self
                .prefs
                .devices
                .get(&r.dev.id)
                .copied()
                .unwrap_or_default();
            r.c.volume
                .store(cfg.volume.min(syncbeat::safety::START), Relaxed);
            r.c.delay
                .store(if live { cfg.live } else { cfg.local }, Relaxed);
        }
    }
    fn arm(&mut self, cx: &mut Context<Self>) {
        if self.armed {
            return;
        }
        let cinema = self.page == Page::Cinema && self.foreground;
        let Some(ms) = panel::interval(
            self.scan.is_some() || self.peek.is_some(),
            self.session.is_some(),
            self.foreground,
            self.details,
            self.dirty.is_some(),
        )
        .map(|ms| if cinema { ms.min(panel::METER_MS) } else { ms })
        .or(cinema.then_some(panel::LOOK_MS)) else {
            return;
        };
        self.armed = true;
        let timer = cx.background_executor().timer(Duration::from_millis(ms));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |a, cx| {
                a.armed = false;
                let scanning = a.scan.is_some();
                let active = a.session.is_some();
                let problem = a.save_error;
                a.tick();
                let changed = a.looked();
                a.look(false);
                let clock = a
                    .session
                    .as_ref()
                    .map_or(0, |s| s.since.elapsed().as_secs());
                if active && a.details && a.foreground {
                    a.usage.update();
                }
                if active && a.session.is_none() {
                    a.usage = Default::default();
                }
                let meters = active && a.foreground && a.page == Page::Cinema;
                if meters
                    || changed
                    || (active
                        && (a.session.is_none()
                            || a.foreground && (a.details || clock != a.last_clock || clock == 0)))
                    || (scanning && a.scan.is_none())
                    || a.save_error != problem
                {
                    a.last_clock = clock;
                    cx.notify();
                }
                a.arm(cx);
            });
        })
        .detach();
    }
    fn tick(&mut self) {
        if self
            .dirty
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(450))
        {
            self.persist();
        }
        if let Some(result) = self.scan.as_ref().map(|r| r.try_recv()) {
            match result {
                Ok(Ok((outputs, mics))) => {
                    self.scan = None;
                    self.note.clear();
                    self.source = 0;
                    self.mic = 0;
                    self.mics = mics;
                    self.approved = false;
                    self.removed = false;
                    self.list = outputs
                        .into_iter()
                        .map(|dev| Row {
                            dev,
                            pick: false,
                            c: Arc::default(),
                            status: String::new(),
                            lost: false,
                        })
                        .collect();
                    self.load_levels();
                    self.take_seats();
                    self.measured.clear();
                }
                Ok(Err(e)) => {
                    self.note.clear();
                    self.error = e;
                    self.scan = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.note.clear();
                    self.error = "Không đọc được thiết bị.".into();
                    self.scan = None;
                }
                _ => (),
            }
        }
        while let Some(msg) = self.session.as_ref().map(|s| s.events.try_recv()) {
            match msg {
                Ok(Event::LogFailed) => self.save_error = true,
                Ok(Event::Note(text)) => self.note = text,
                Ok(Event::Error(text)) => self.error = text,
                Ok(Event::Status(key, text)) => {
                    if let Some(row) = self.list.iter_mut().find(|r| r.dev.id == key) {
                        row.status = text;
                    }
                }
                Ok(Event::Lost(key, lost)) => {
                    if let Some(row) = self.list.iter_mut().find(|r| r.dev.id == key) {
                        row.lost = lost;
                    }
                }
                Ok(Event::Measured(pairs)) => self.measured = pairs,
                Ok(Event::Done) | Err(TryRecvError::Disconnected) => {
                    self.session = None;
                    self.approved = false;
                    self.removed = false;
                    for r in &mut self.list {
                        r.lost = false;
                    }
                    for r in &self.list {
                        r.c.volume.fetch_min(syncbeat::safety::START, Relaxed);
                    }
                    self.note = if self.page == Page::Cinema {
                        self.hall_ended().into()
                    } else if self.measured.is_empty() {
                        "SyncBeat đã dừng".into()
                    } else {
                        "Đã đo xong · Xem mức bù trước khi lưu".into()
                    };
                }
                Err(TryRecvError::Empty) => break,
            }
        }
    }
    fn start(&mut self) {
        if self.page == Page::Cinema {
            return self.start_hall();
        }
        if !self.ready() {
            return;
        }
        let mode = match self.page {
            Page::System => {
                let Some(row) = self.list.get(self.source) else {
                    return;
                };
                let Some(app) = row.dev.app.clone() else {
                    return;
                };
                if !self.approved {
                    return;
                }
                Mode::System(row.dev.id.clone(), app)
            }
            Page::File => Mode::File(self.file.clone().unwrap()),
            Page::Test => Mode::Test,
            Page::Measure => Mode::Measure(self.mics[self.mic].id.clone()),
            Page::Cinema => return,
        };
        let live = self.live();
        let mut targets = Vec::new();
        for (i, r) in self.list.iter_mut().enumerate() {
            r.status.clear();
            if !r.pick || (live && i == self.source) {
                continue;
            }
            let c = Controls::new(
                r.c.volume.load(Relaxed).min(syncbeat::safety::START),
                r.c.delay.load(Relaxed),
            );
            c.muted.store(r.c.muted.load(Relaxed), Relaxed);
            r.c = Arc::new(c);
            targets.push((r.dev.id.clone(), r.c.clone()));
        }
        self.error.clear();
        self.measured.clear();
        self.approved = false;
        self.removed = false;
        self.note = "Đang mở thiết bị…".into();
        self.session = Some(windows::launch(Plan {
            mode,
            targets,
            buffer: self.prefs.buffer,
        }));
    }
}
fn thread_scan(tx: mpsc::Sender<Scan>) {
    std::thread::spawn(move || {
        let Ok(_com) = crate::endpoint::Apartment::enter() else {
            let _ = tx.send(Err("Không mở được âm thanh Windows.".into()));
            return;
        };
        let _ =
            tx.send(windows::scan(false).map(|out| (out, windows::scan(true).unwrap_or_default())));
    });
}
impl Drop for Desk {
    fn drop(&mut self) {
        self.session.take();
        self.persist();
    }
}
#[derive(Clone, Copy, Debug)]
enum Op {
    Tab(Page),
    Refresh,
    Bluetooth,
    Journal,
    File,
    Remove,
    Source(i32),
    Mic(i32),
    Buffer(i32),
    Pick(usize),
    Confirm,
    Mute(usize),
    Vol(usize, i32),
    Lag(usize, i32),
    Details,
    Relock,
    Apply(bool),
    Start,
    Stop,
    // Cinema page, see hall.rs
    Open(Spot),
    Close,
    Seat(Spot, Option<usize>),
    Swap(Spot, Spot),
    Speakers,
    Chime(Spot),
    Gain(Spot, i32),
    Late(Spot, i32),
    Sound,
}
impl Desk {
    fn busy(&self) -> bool {
        self.choosing || self.scan.is_some() || self.session.is_some()
    }
    fn ready(&self) -> bool {
        if self.page == Page::Cinema {
            return self.hall_ready();
        }
        if self.busy() {
            return false;
        }
        let source = match self.page {
            Page::System => self
                .list
                .get(self.source)
                .is_some_and(|r| r.dev.app.is_some()),
            Page::File => self.file.is_some(),
            Page::Measure => self.mic < self.mics.len(),
            Page::Test => true,
            Page::Cinema => false,
        };
        self.page.ready(
            self.count(),
            source,
            if self.live() {
                self.approved
            } else {
                self.removed
            },
            self.list
                .iter()
                .filter(|r| r.pick)
                .all(|r| !r.c.muted.load(Relaxed) && r.c.volume.load(Relaxed) > 0),
        )
    }
    fn choose(&mut self, cx: &mut Context<Self>) {
        self.choosing = true;
        let task = cx.background_executor().spawn(async move {
            let p = rfd::FileDialog::new()
                .add_filter("Nhạc", &["mp3", "flac", "wav", "ogg", "m4a", "aac"])
                .pick_file()?;
            Some(syncbeat::media::Selection::open(&p))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |a, cx| {
                a.choosing = false;
                if let Some(file) = result {
                    a.note.clear();
                    a.error.clear();
                    match file {
                        Ok(f) => a.file = Some(Arc::new(f)),
                        Err(e) => {
                            a.file = None;
                            a.error = e;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn clear_auth(&mut self) {
        self.removed = false;
        self.approved = false;
        self.measured.clear();
        self.error.clear();
        self.note.clear();
    }
    fn apply(&mut self, live: bool) {
        if self.measured.is_empty() {
            return;
        }
        if live {
            let Some((key, _)) = self.measured.iter().min_by_key(|(_, d)| *d) else {
                return;
            };
            let Some(index) = self.list.iter().position(|r| r.dev.id == *key) else {
                return;
            };
            self.source = index;
            self.list[index].pick = false;
        }
        let mut extra = 0;
        for (id, ms) in self.measured.drain(..) {
            if live {
                if self.list[self.source].dev.id == id {
                    continue;
                }
                let (delay, remain) = syncbeat::probe::mirror_delay(
                    ms,
                    self.prefs.buffer + syncbeat::ingress::DELAY_MS,
                );
                extra = extra.max(remain);
                self.prefs.devices.entry(id).or_default().live = delay;
            } else {
                self.prefs.devices.entry(id).or_default().local = ms;
            }
        }
        self.clear_auth();
        self.page = if live { Page::System } else { Page::Test };
        self.note = if live {
            format!("Đã lưu. Chọn cùng nguồn trên Windows. Độ trễ còn lại ước tính {extra} ms.")
        } else {
            "Đã lưu mức bù. Tháo tai nghe trước khi thử.".into()
        };
        self.load_levels();
        self.dirty();
    }
    fn act(&mut self, op: Op, shift: bool, cx: &mut Context<Self>) {
        use Op::*;
        // A test sound never blocks the cinema page. Any other choice ends it first.
        if self.ringing() && !matches!(op, Stop | Chime(_) | Gain(..) | Details | Journal) {
            self.session = None;
            self.note = self.hall_ended().into();
        }
        let busy = self.busy() && !self.ringing();
        let live = self.live();
        let playing = self.session.is_some();
        if busy
            && !matches!(
                op,
                Stop | Vol(..) | Mute(_) | Lag(..) | Details | Relock | Journal
            )
            && !matches!(op, Gain(..) | Late(..) | Swap(..))
        {
            return;
        }
        match op {
            Stop => {
                if let Some(s) = &self.session {
                    s.stop.store(true, Relaxed);
                    self.note = "Đang dừng…".into();
                }
            }
            Start => self.start(),
            Tab(p) => {
                if p != self.page {
                    self.clear_auth();
                    self.page = p;
                    if self.live() {
                        if let Some(r) = self.list.get_mut(self.source) {
                            r.pick = false;
                        }
                    }
                    self.load_levels();
                    for r in &mut self.list {
                        r.status.clear();
                    }
                    if p == Page::Cinema {
                        self.take_seats();
                        self.look(true);
                    }
                }
            }
            Refresh if self.page == Page::Cinema => {
                self.error.clear();
                self.rescan();
            }
            Refresh => self.scan(),
            Bluetooth => {
                if std::process::Command::new("explorer.exe")
                    .arg("ms-settings:bluetooth")
                    .spawn()
                    .is_err()
                {
                    self.error = "Không mở được cài đặt Bluetooth.".into();
                }
            }
            Journal => {
                if let Some(p) =
                    crate::logbook::folder().filter(|p| p.join("sessions.csv").exists())
                {
                    if std::process::Command::new("explorer.exe")
                        .arg(p)
                        .spawn()
                        .is_err()
                    {
                        self.error = "Không mở được nhật ký.".into();
                    }
                } else {
                    self.error = "Nhật ký có sau phiên đầu tiên.".into();
                }
            }
            Details => {
                self.details = !self.details;
                self.usage = Default::default();
                if self.details && playing {
                    self.usage.update();
                }
            }
            File => self.choose(cx),
            Remove => {
                self.file = None;
                self.clear_auth();
            }
            Confirm => {
                if live {
                    self.approved = !self.approved;
                } else {
                    self.removed = !self.removed;
                }
            }
            Source(n) => {
                if !self.list.is_empty() {
                    self.clear_auth();
                    self.source = cycle(self.source, n, self.list.len());
                    self.list[self.source].pick = false;
                }
            }
            Mic(n) => {
                if !self.mics.is_empty() {
                    self.clear_auth();
                    self.mic = cycle(self.mic, n, self.mics.len());
                }
            }
            Buffer(n) => {
                self.prefs.buffer = panel::buffer_step(self.prefs.buffer, n);
                self.dirty();
            }
            Pick(i) => {
                if self.pickable(i) && i < self.list.len() {
                    self.clear_auth();
                    let r = &mut self.list[i];
                    r.pick = !r.pick;
                    r.status.clear();
                }
            }
            Vol(i, _) | Lag(i, _) | Mute(i) => {
                let Some(r) = self.list.get(i).filter(|r| r.pick) else {
                    return;
                };
                let c = &r.c;
                match op {
                    Mute(_) => {
                        c.muted.fetch_xor(true, Relaxed);
                    }
                    Vol(_, n) => {
                        let v = panel::volume_step(
                            c.volume.load(Relaxed),
                            if shift { n * 5 } else { n },
                            self.page,
                            playing,
                        );
                        c.volume.store(v, Relaxed);
                        self.prefs
                            .devices
                            .entry(r.dev.id.clone())
                            .or_default()
                            .volume = v.min(syncbeat::safety::START);
                        self.dirty();
                    }
                    Lag(_, n) if self.page != Page::Measure => {
                        let v = panel::delay_step(c.delay.load(Relaxed), n, shift);
                        c.delay.store(v, Relaxed);
                        let lev = self.prefs.devices.entry(r.dev.id.clone()).or_default();
                        if live {
                            lev.live = v;
                        } else {
                            lev.local = v;
                        }
                        self.dirty();
                    }
                    _ => (),
                }
            }
            Relock => {
                for r in self.list.iter().filter(|r| r.pick) {
                    r.c.reset.store(true, Relaxed);
                }
            }
            Apply(for_live) => self.apply(for_live),
            Open(_) | Close | Seat(..) | Swap(..) | Speakers | Chime(_) | Gain(..) | Late(..)
            | Sound => self.act_hall(op, shift),
        }
        self.arm(cx);
        cx.notify();
    }
}
fn cycle(old: usize, step: i32, n: usize) -> usize {
    (old as i64 + step as i64).rem_euclid(n as i64) as usize
}
fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}
fn col() -> Div {
    div().flex().flex_col().gap(px(6.))
}
fn label(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size + 6.))
        .text_color(rgb(color))
        .child(s.into())
}
fn title(s: impl Into<SharedString>) -> Div {
    label(s, 15., INK).font_weight(FontWeight::SEMIBOLD)
}
fn small(s: impl Into<SharedString>) -> Div {
    label(s, 13., MUTED)
}
fn scroller() -> Stateful<Div> {
    col()
        .id("output-list")
        .overflow_y_scroll()
        .min_h_0()
        .flex_1()
        .p(px(22.))
        .gap(px(12.))
}
fn card() -> Div {
    col()
        .bg(rgb(WHITE))
        .border_1()
        .border_color(rgb(LINE))
        .rounded(px(12.))
        .p(px(14.))
        .gap(px(10.))
}
#[derive(PartialEq, Clone, Copy)]
enum StyleBtn {
    Plain,
    On,
    Primary,
    Stop,
    Dark,
}
fn button(
    cx: &Context<Desk>,
    text: impl Into<SharedString>,
    op: Op,
    style: StyleBtn,
    enabled: bool,
) -> Stateful<Div> {
    let (bg, fg, hover) = if !enabled {
        (0xeaf0f3, 0x748496, 0xeaf0f3)
    } else {
        match style {
            StyleBtn::Plain => (0xeef3f7, INK, 0xdfe9f2),
            StyleBtn::On => (TINT, TEAL, 0xc8efe1),
            StyleBtn::Primary => (TEAL, WHITE, 0x006459),
            StyleBtn::Stop => (RED, WHITE, 0x992235),
            StyleBtn::Dark => (0x263e55, WHITE, 0x344e67),
        }
    };
    let big = matches!(style, StyleBtn::Primary | StyleBtn::Stop);
    let b = row()
        .id(format!("{op:?}"))
        .debug_selector(|| format!("{op:?}"))
        .justify_center()
        .flex_shrink_0()
        .rounded(px(8.))
        .px(px(if big { 19. } else { 10. }))
        .h(px(if big { 42. } else { 32. }))
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(bg))
        .text_color(rgb(fg))
        .text_size(px(if big { 15. } else { 13. }))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into());
    if enabled {
        b.cursor_pointer()
            .focusable()
            .tab_stop(true)
            .focus_visible(|s| s.border_color(rgb(0x418be7)))
            .hover(move |s| s.bg(rgb(hover)))
            .on_click(
                cx.listener(move |a, e: &ClickEvent, _, cx| a.act(op, e.modifiers().shift, cx)),
            )
    } else {
        b
    }
}
fn control(cx: &Context<Desk>, s: impl Into<SharedString>, op: Op, enabled: bool) -> Stateful<Div> {
    button(cx, s, op, StyleBtn::Plain, enabled)
}
fn toggle(
    cx: &Context<Desk>,
    s: impl Into<SharedString>,
    op: Op,
    on: bool,
    enabled: bool,
) -> Stateful<Div> {
    button(
        cx,
        s,
        op,
        if on { StyleBtn::On } else { StyleBtn::Plain },
        enabled,
    )
}
fn mark() -> Div {
    let mut logo = row()
        .gap(px(3.))
        .justify_center()
        .size(px(36.))
        .bg(rgb(TEAL))
        .rounded(px(10.));
    for h in [9., 18., 25., 15., 8.] {
        logo = logo.child(div().w(px(3.)).h(px(h)).rounded_full().bg(rgb(WHITE)));
    }
    logo
}
impl Desk {
    fn source_panel(&self, cx: &Context<Self>) -> Div {
        use Op::*;
        let idle = !self.busy();
        let mut panel = card().flex_shrink_0();
        match self.page {
            Page::File => {
                let pick = self.file.as_ref();
                let name = pick
                    .and_then(|p| p.path().file_name())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| {
                        if self.choosing {
                            "Đang chọn tệp…".into()
                        } else {
                            "Chọn nhạc trên máy".into()
                        }
                    });
                let desc = pick
                    .map(|p| p.path().display().to_string())
                    .unwrap_or_else(|| "MP3, WAV, FLAC, Ogg Vorbis, AAC và M4A".into());
                let mut line = row().child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(title(name).truncate())
                        .child(small(desc).truncate()),
                );
                if pick.is_some() {
                    line = line.child(control(cx, "Bỏ tệp", Remove, idle));
                }
                panel = panel.child(line.child(toggle(
                    cx,
                    if pick.is_some() {
                        "Đổi tệp"
                    } else {
                        "Mở tệp…"
                    },
                    File,
                    true,
                    idle,
                )));
            }
            Page::System => {
                let src = self.list.get(self.source);
                let nav = idle && self.list.len() > 1;
                let line = row()
                    .child(small("Nguồn"))
                    .child(control(cx, "‹", Source(-1), nav))
                    .child(
                        title(
                            src.map_or("Chưa có nguồn", |r| r.dev.name.as_str())
                                .to_owned(),
                        )
                        .min_w_0()
                        .flex_1()
                        .truncate(),
                    )
                    .child(control(cx, "›", Source(1), nav))
                    .child(small("Đệm"))
                    .child(control(cx, "−", Buffer(-1), idle && self.prefs.buffer > 30))
                    .child(title(format!("{} ms", self.prefs.buffer)))
                    .child(control(cx, "+", Buffer(1), idle && self.prefs.buffer < 200));
                panel = panel.child(line);
                if let Some(app) = src.and_then(|r| r.dev.app.as_ref()) {
                    let text = if !idle {
                        "Nguồn đang chọn"
                    } else if self.approved {
                        "✓ Đã cho phép"
                    } else {
                        "Cho phép chia sẻ"
                    };
                    panel = panel.child(
                        row()
                            .child(toggle(cx, text, Confirm, self.approved, idle))
                            .child(
                                small(format!(
                                    "{}  ·  PID {}  ·  gồm tiến trình con",
                                    app.name, app.pid
                                ))
                                .min_w_0()
                                .flex_1()
                                .truncate(),
                            ),
                    );
                } else {
                    panel = panel.child(small(
                        "Phát nhạc từ một ứng dụng trên nguồn này rồi bấm Làm mới.",
                    ));
                }
                panel = panel.child(label(
                    "Dừng SyncBeat chỉ dừng bản sao. Windows vẫn phát âm thanh gốc.",
                    13.,
                    RED,
                ));
            }
            Page::Measure | Page::Test => {
                if self.page == Page::Measure {
                    let nav = idle && self.mics.len() > 1;
                    panel = panel.child(
                        row()
                            .child(small("Mic đo"))
                            .child(control(cx, "‹", Mic(-1), nav))
                            .child(
                                title(
                                    self.mics
                                        .get(self.mic)
                                        .map_or("Không tìm thấy mic", |m| &m.name)
                                        .to_string(),
                                )
                                .flex_1()
                                .min_w_0()
                                .truncate(),
                            )
                            .child(control(cx, "›", Mic(1), nav)),
                    );
                    panel=panel.child(small("Chọn ít nhất hai đầu ra. Đặt tai nghe cách đều mic. Chỉ đo độ trễ trong RAM."));
                } else {
                    panel = panel.child(title("Thử nhịp trong 10 giây")).child(small(
                        "Mỗi giây phát một tiếng ngắn. Tăng bù trễ cho tai nghe phát sớm.",
                    ));
                }
                if idle {
                    panel = panel.child(row().child(toggle(
                        cx,
                        if self.removed {
                            "✓ Đã tháo tai nghe và giảm âm lượng"
                        } else {
                            "Xác nhận đã tháo tai nghe và giảm âm lượng"
                        },
                        Confirm,
                        self.removed,
                        true,
                    )));
                } else {
                    panel = panel.child(label(
                        "Giữ tai nghe ngoài tai trong suốt quá trình thử.",
                        13.,
                        RED,
                    ));
                }
            }
            Page::Cinema => (), // has its own page, see hall.rs
        }
        panel
    }
    fn output(&self, i: usize, r: &Row, cx: &Context<Self>) -> Div {
        use Op::*;
        let c = &r.c;
        let picked = r.pick;
        let mute = c.muted.load(Relaxed);
        let playing = self.session.is_some();
        let mut root = card()
            .flex_shrink_0()
            .when(picked, |e| e.border_color(rgb(0x8bcebc)));
        let choice = if picked {
            "✓ Đã chọn"
        } else {
            "+ Chọn"
        };
        let name = row()
            .child(toggle(cx, choice, Pick(i), picked, !self.busy()))
            .child(title(r.dev.name.clone()).min_w_0().flex_1().truncate())
            .child(small(r.dev.format.clone()).flex_shrink_0());
        root = root.child(name);
        if !picked {
            return root;
        }
        let vol = c.volume.load(Relaxed);
        let lag = c.delay.load(Relaxed);
        let mut line = row()
            .flex_wrap()
            .child(small("Âm lượng"))
            .child(control(cx, "−", Vol(i, -1), vol > 0))
            .child(title(format!("{vol}%")).w(px(46.)).text_center())
            .child(control(
                cx,
                "+",
                Vol(i, 1),
                vol < self.page.max_volume(playing),
            ))
            .child(toggle(
                cx,
                if mute {
                    "Mở tiếng"
                } else {
                    "Tắt tiếng"
                },
                Mute(i),
                mute,
                true,
            ));
        if self.page != Page::Measure {
            line = line
                .child(div().flex_1())
                .child(small("Bù trễ"))
                .child(control(cx, "−", Lag(i, -1), lag > 0))
                .child(title(format!("{lag} ms")).w(px(65.)).text_center())
                .child(control(cx, "+", Lag(i, 1), lag < MAX_DELAY));
        } else if let Some((_, ms)) = self.measured.iter().find(|(id, _)| *id == r.dev.id) {
            line = line.child(label(format!("Đề xuất +{ms} ms"), 14., TEAL));
        }
        root = root.child(line);
        if playing && self.details {
            root = root.child(small(c.meter.text())).child(small(format!(
                "Bù tốc độ {} ppm   ·   Lệch đệm {:.2} ms   ·   Hụt {}   ·   Căn lại {}",
                c.drift.load(Relaxed),
                c.error_us.load(Relaxed) as f32 / 1000.,
                c.underruns.load(Relaxed),
                c.resyncs.load(Relaxed)
            )));
        } else if self.details {
            root = root.child(small(r.dev.id.clone()).truncate());
        }
        root
    }
    // Pages with a list of outputs, everything except cinema.
    fn outputs(&self, cx: &Context<Self>) -> Stateful<Div> {
        use Op::*;
        let idle = !self.busy();
        let mut body = scroller().child(self.source_panel(cx));
        if self.details && self.session.is_some() && !self.usage.text.is_empty() {
            body = body.child(
                label(format!("SyncBeat   ·   {}", self.usage.text), 13., TEAL).flex_shrink_0(),
            );
        }
        if !self.measured.is_empty() && idle {
            body = body.child(
                row()
                    .flex_shrink_0()
                    .child(title("Áp dụng mức bù"))
                    .child(toggle(cx, "Tệp và thử nhịp", Apply(false), true, true))
                    .child(control(cx, "Windows", Apply(true), true)),
            );
        }
        body = body.child(
            row()
                .flex_shrink_0()
                .child(title(format!("Đầu ra đã chọn  ·  {}", self.count())))
                .child(div().flex_1())
                .child(toggle(
                    cx,
                    if self.details {
                        "Ẩn chi tiết"
                    } else {
                        "Thông số đồng bộ"
                    },
                    Details,
                    self.details,
                    true,
                )),
        );
        if self.list.len() <= usize::from(self.live()) {
            body = body.child(
                card()
                    .flex_shrink_0()
                    .child(title(if self.scan.is_some() {
                        "Đang tìm thiết bị…"
                    } else {
                        "Chưa có đầu ra khả dụng"
                    }))
                    .child(small(
                        "Kết nối tai nghe qua Bluetooth Windows, sau đó chọn Làm mới.",
                    )),
            );
        }
        for (i, r) in self
            .list
            .iter()
            .enumerate()
            .filter(|(i, _)| self.pickable(*i))
        {
            body = body.child(self.output(i, r, cx));
        }
        body.child(small("Khởi đầu ≤ 15%   ·   Shift và nút − / + để chỉnh 5% hoặc 20 ms   ·   Phiên nhạc tối đa 45 phút").flex_shrink_0())
    }
    fn footer(&self, cx: &Context<Self>) -> Div {
        let active = self.session.as_ref();
        let (text, color) = if !self.error.is_empty() {
            (self.error.clone(), RED)
        } else if self.save_error {
            ("Không ghi được cấu hình hoặc nhật ký.".into(), RED)
        } else if !self.note.is_empty() {
            (self.note.clone(), INK)
        } else if self.page == Page::Cinema {
            let (text, color) = self.hall_hint();
            (text.into(), color)
        } else if self.count() == 0 {
            ("Chọn ít nhất một đầu ra.".into(), MUTED)
        } else if self.page == Page::File && self.file.is_none() {
            ("Chọn tệp nhạc để bắt đầu.".into(), MUTED)
        } else if !self.ready() {
            ("Kiểm tra nguồn và xác nhận trước khi phát.".into(), MUTED)
        } else {
            ("Sẵn sàng phát".into(), TEAL)
        };
        let mut line = row().gap(px(14.)).child(
            col()
                .gap(px(3.))
                .flex_1()
                .min_w_0()
                .child(label(text, 14., color).font_weight(FontWeight::SEMIBOLD))
                .child(small(if self.page == Page::Cinema {
                    "Phim đi thẳng từ Windows tới loa giữa   ·   Không ghi lại âm thanh   ·   Chưa đo mức âm tại tai"
                } else {
                    "Giới hạn Windows 40%   ·   Đỉnh số ≤ −24 dBFS   ·   Chưa đo mức âm tại tai"
                })),
        );
        if let Some(s) = active {
            let t = s.since.elapsed().as_secs();
            line = line.child(title(format!("{:02}:{:02}", t / 60, t % 60)));
            if !matches!(self.page, Page::Measure | Page::Cinema) {
                line = line.child(control(cx, "Căn lại", Op::Relock, true));
            }
            line = line.child(button(
                cx,
                "Dừng  ·  Esc",
                Op::Stop,
                StyleBtn::Stop,
                !s.stop.load(Relaxed),
            ));
        } else {
            let label = match self.page {
                Page::File => "Phát nhạc",
                Page::System => "Chia sẻ",
                Page::Test => "Thử nhịp",
                Page::Measure => "Bắt đầu đo",
                Page::Cinema => "Bật Rạp",
            };
            line = line.child(button(
                cx,
                label,
                Op::Start,
                StyleBtn::Primary,
                self.ready(),
            ));
        }
        line.flex_shrink_0()
            .bg(rgb(WHITE))
            .border_t_1()
            .border_color(rgb(LINE))
            .px(px(22.))
            .py(px(16.))
    }
}
impl Render for Desk {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use Op::*;
        let idle = !self.busy();
        let head = row()
            .flex_shrink_0()
            .bg(rgb(INK))
            .px(px(22.))
            .py(px(14.))
            .child(mark())
            .child(label("SyncBeat", 22., WHITE).font_weight(FontWeight::BOLD))
            .child(label("0.6.0", 12., 0xa5c1d4))
            .child(div().flex_1())
            .child(button(
                cx,
                "Bluetooth Windows",
                Bluetooth,
                StyleBtn::Dark,
                idle,
            ))
            .child(button(cx, "Nhật ký", Journal, StyleBtn::Dark, true))
            .child(button(
                cx,
                if self.scan.is_some() {
                    "Đang tìm…"
                } else {
                    "Làm mới"
                },
                Refresh,
                StyleBtn::Dark,
                idle,
            ));
        let mut nav = row()
            .flex_shrink_0()
            .bg(rgb(WHITE))
            .border_b_1()
            .border_color(rgb(LINE))
            .px(px(22.))
            .py(px(10.));
        for (p, s) in [
            (Page::File, "Tệp nhạc"),
            (Page::System, "Âm thanh Windows"),
            (Page::Cinema, "Rạp"),
            (Page::Test, "Thử nhịp"),
            (Page::Measure, "Đo bằng mic"),
        ] {
            nav = nav.child(toggle(
                cx,
                s,
                Tab(p),
                self.page == p,
                idle || p == self.page,
            ));
        }
        nav = nav.child(div().flex_1()).child(label(
            if self.session.is_some() {
                "Đang chạy"
            } else {
                "Chờ phát"
            },
            13.,
            TEAL,
        ));
        let body = if self.page == Page::Cinema {
            self.hall_page(w.viewport_size(), cx)
        } else {
            self.outputs(cx)
        };
        col()
            .gap_0()
            .size_full()
            .font_family("Segoe UI")
            .bg(rgb(BG))
            .text_color(rgb(INK))
            .track_focus(self.focus.as_ref().unwrap())
            .on_key_down(cx.listener(
                |_, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                    "tab" => {
                        if e.keystroke.modifiers.shift {
                            w.focus_prev(cx)
                        } else {
                            w.focus_next(cx)
                        }
                        cx.stop_propagation();
                    }
                    _ => (),
                },
            ))
            .child(head)
            .child(nav)
            .child(body)
            .child(self.footer(cx))
    }
}
