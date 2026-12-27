#![allow(dead_code)]
use std::sync::atomic::AtomicBool;
#[path = "../../src/room.rs"]
mod room;
mod windows {
    use std::{
        sync::{
            atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
            mpsc::Receiver,
            Arc,
        },
        time::Instant,
    };
    use syncbeat::{engine::Controls, ingress::Identity, safety};
    include!(concat!(env!("OUT_DIR"), "/devices.rs"));
    pub fn launch(_: Plan) -> Active {
        panic!("audio must stay offline")
    }
    pub fn scan(_: bool) -> Result<Vec<Endpoint>, String> {
        unreachable!()
    }
}
mod usage {
    #[derive(Default)]
    pub struct Usage {
        pub text: String,
    }
    impl Usage {
        pub fn update(&mut self) {}
    }
}
mod logbook {
    pub fn folder() -> Option<std::path::PathBuf> {
        None
    }
}
mod endpoint {
    pub struct Apartment;
    impl Apartment {
        pub fn enter() -> Result<Self, ()> {
            Ok(Self)
        }
    }
    pub fn glance() -> Result<(Option<String>, Vec<String>), ()> {
        Err(())
    }
}
mod rfd {
    pub struct FileDialog;
    impl FileDialog {
        pub fn new() -> Self {
            Self
        }
        pub fn add_filter(self, _: &str, _: &[&str]) -> Self {
            self
        }
        pub fn pick_file(self) -> Option<std::path::PathBuf> {
            None
        }
    }
}
include!(concat!(env!("OUT_DIR"), "/view.rs"));
type Test = VisualTestContext;
fn click(ctx: &mut Test, what: &'static str) {
    let place = ctx.debug_bounds(what);
    let place = place.unwrap_or_else(|| panic!("{what} is not on the page"));
    ctx.simulate_click(place.center(), Modifiers::default());
    ctx.run_until_parked();
}
fn drag(ctx: &mut Test, from: &'static str, to: &'static str) {
    let [a, b] = [from, to].map(|x| ctx.debug_bounds(x).unwrap().center());
    let (left, none) = (MouseButton::Left, Modifiers::default());
    ctx.simulate_mouse_down(a, left, none);
    ctx.simulate_mouse_move(a + point(px(12.), px(0.)), left, none);
    ctx.simulate_mouse_move(b, left, none);
    ctx.simulate_mouse_up(b, left, none);
    ctx.run_until_parked();
}
fn main() {
    // The view saves levels when it closes. Keep those of the user out of reach.
    let home = std::env::temp_dir().join("syncbeat-qa");
    std::env::set_var("LOCALAPPDATA", &home);
    let mut test = TestAppContext::single();
    let (view, ctx) = test.add_window_view(|w, cx: &mut Context<Desk>| {
        let mut d = Desk::default();
        let f = cx.focus_handle();
        w.focus(&f, cx);
        d.focus = Some(f);
        Desk::bind_stop(w, cx);
        for i in 0..6 {
            let dev = Endpoint {
                id: i.to_string(),
                name: format!("Stereo headphones model {i} · Wireless"),
                format: "48000 Hz · 2 kênh · f32".into(),
                app: Some(syncbeat::ingress::Identity {
                    pid: 7,
                    birth: 20,
                    name: "Player.exe".into(),
                }),
                bluetooth: i != 0,
                main: i == 0,
            };
            d.mics.push(dev.clone());
            d.list.push(Row {
                dev,
                pick: i != 0,
                c: Arc::new(Controls::new(15, 0)),
                status: String::new(),
                lost: false,
            });
        }
        d
    });
    let mut cases = 0;
    for (width, height) in [(780., 570.), (938., 742.), (1280., 840.)] {
        ctx.simulate_resize(size(px(width), px(height)));
        for page in [
            Page::System,
            Page::Test,
            Page::File,
            Page::Measure,
            Page::Cinema,
        ] {
            for active in [false, true] {
                let (_tx, events) = mpsc::channel();
                let stop: Arc<AtomicBool> = Arc::default();
                view.update(ctx, |d, cx| {
                    d.page = page;
                    d.details = true;
                    d.session = active.then(|| Active {
                        stop: stop.clone(),
                        since: Instant::now(),
                        events,
                    });
                    cx.notify();
                });
                ctx.run_until_parked();
                let b = ctx
                    .debug_bounds(if active { "Stop" } else { "Start" })
                    .expect("missing footer action");
                assert!(
                    b.origin.x >= px(0.)
                        && b.origin.y >= px(0.)
                        && b.right() <= px(width + 1.)
                        && b.bottom() <= px(height + 1.),
                    "footer out of bounds {b:?}"
                );
                if page == Page::Cinema {
                    let spots = ["position-Left", "position-Center", "position-Right"];
                    let mut edge = px(0.);
                    for b in spots.map(|s| ctx.debug_bounds(s).expect("missing position")) {
                        assert!(b.origin.x >= edge && b.bottom() < px(height), "{b:?}");
                        edge = b.right();
                    }
                    assert!(edge <= px(width), "positions wider than the window");
                }
                if active {
                    ctx.simulate_keystrokes("escape");
                    ctx.run_until_parked();
                    assert!(stop.load(Relaxed), "Esc did not stop session");
                    // Fresh simulated session to check the mouse path independently.
                    let (_sender, events) = mpsc::channel();
                    let fresh: Arc<AtomicBool> = Arc::default();
                    view.update(ctx, |d, cx| {
                        d.session = Some(Active {
                            stop: fresh.clone(),
                            events,
                            since: Instant::now(),
                        });
                        cx.notify();
                    });
                    ctx.run_until_parked();
                    let action = ctx.debug_bounds("Stop").unwrap();
                    ctx.simulate_click(action.center(), Modifiers::default());
                    ctx.run_until_parked();
                    assert!(fresh.load(Relaxed), "Click did not stop session");
                }
                cases += 1;
            }
        }
    }
    view.update(ctx, |d, cx| {
        d.session = None;
        d.act(Op::Tab(Page::System), false, cx);
        assert!(!d.ready());
        d.act(Op::Confirm, false, cx);
        assert!(d.ready());
        d.act(Op::Pick(2), false, cx);
        assert!(!d.ready());
        d.act(Op::Tab(Page::Test), false, cx);
        d.act(Op::Confirm, false, cx);
        assert!(d.ready());
        d.act(Op::Mute(1), false, cx);
        assert!(!d.ready());
        d.act(Op::Mute(1), false, cx);
        d.act(Op::Lag(1, 1), true, cx);
        assert_eq!(d.list[1].c.delay.load(Relaxed), 20);
        d.dirty = None;
    });
    // Cinema: speakers are chosen in the picture and change places by button or by hand.
    ctx.simulate_resize(size(px(938.), px(742.)));
    view.update(ctx, |d, cx| d.act(Op::Tab(Page::Cinema), false, cx));
    ctx.run_until_parked();
    let open = |ctx: &mut Test| view.read_with(ctx, |d, _| d.hall.open);
    let ready = |ctx: &mut Test| view.read_with(ctx, |d, _| d.ready());
    let seats = |ctx: &mut Test| {
        let s = view.read_with(ctx, |d, _| d.prefs.cinema.seats.clone().unwrap());
        [s.left, s.center, s.right].map(Option::unwrap_or_default)
    };
    click(ctx, "position-Left");
    assert_eq!(open(ctx), Some(Spot::Left));
    ctx.simulate_keystrokes("escape");
    ctx.run_until_parked();
    assert_eq!(open(ctx), None, "Esc did not close the list of speakers");
    click(ctx, "position-Left");
    click(ctx, "Seat(Left, Some(2))");
    click(ctx, "position-Right");
    click(ctx, "Seat(Right, Some(3))");
    assert_eq!(seats(ctx), ["2", "0", "3"]);
    assert!(!ready(ctx), "nobody has said that these are speakers");
    click(ctx, "Speakers");
    assert!(ready(ctx));
    click(ctx, "Swap(Left, Right)");
    assert_eq!(seats(ctx), ["3", "0", "2"]);
    click(ctx, "position-Center");
    click(ctx, "Seat(Center, Some(3))");
    assert_eq!(seats(ctx), ["0", "3", "2"]);
    // While the film plays the sides can change places, the center cannot.
    let (_tx, events) = mpsc::channel();
    view.update(ctx, |d, cx| {
        d.session = Some(Active {
            stop: Arc::default(),
            since: Instant::now(),
            events,
        });
        cx.notify();
    });
    ctx.run_until_parked();
    click(ctx, "position-Left");
    assert_eq!(open(ctx), None);
    drag(ctx, "position-Left", "position-Right");
    assert_eq!(seats(ctx), ["2", "3", "0"]);
    drag(ctx, "position-Left", "position-Center");
    assert_eq!(seats(ctx), ["2", "3", "0"]);
    view.update(ctx, |d, _| {
        d.session = None;
        d.dirty = None;
    });
    let stops = cases / 2;
    println!("{cases} GPUI layouts, footer bounds, {stops} Escape stops, {stops} click stops, selection guards and cinema positions passed");
}
