#![allow(dead_code)]
use std::sync::atomic::AtomicBool;
mod windows {
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering::Relaxed},
            mpsc::Receiver,
            Arc,
        },
        time::Instant,
    };
    use syncbeat::{engine::Controls, ingress::Identity};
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
fn main() {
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
            };
            d.mics.push(dev.clone());
            d.list.push(Row {
                dev,
                pick: i != 0,
                c: Arc::new(Controls::new(15, 0)),
                status: String::new(),
            });
        }
        d
    });
    let mut cases = 0;
    for (width, height) in [(780., 570.), (938., 742.), (1280., 840.)] {
        ctx.simulate_resize(size(px(width), px(height)));
        for page in [Page::System, Page::Test, Page::File, Page::Measure] {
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
    println!("{cases} GPUI layouts, footer bounds, 12 Escape stops, 12 click stops and selection guards passed");
}
