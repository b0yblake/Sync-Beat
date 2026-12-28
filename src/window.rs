// Opens the window and keeps it in touch with the desk, which has a thread of its own. A
// slow device can hold up that thread, never the window.
use crate::ui::Panel;
use gpui_kit::*;
use std::{
    future::poll_fn,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Acquire},
        mpsc::{Receiver, Sender},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    task::{Poll, Waker},
    time::Duration,
};
use syncbeat::{
    desk::{Backend, Cmd, Desk, View},
    words::Lang,
};

// The latest view. Only the newest one counts, so nothing piles up while the window is busy.
#[derive(Default)]
pub struct Board(Mutex<Slate>);
#[derive(Default)]
struct Slate {
    number: u64,
    view: View,
    waker: Option<Waker>,
}
impl Board {
    fn slate(&self) -> MutexGuard<'_, Slate> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn publish(&self, view: View) {
        let mut s = self.slate();
        if s.view != view {
            s.view = view;
            s.number += 1;
            if let Some(waker) = s.waker.take() {
                drop(s);
                waker.wake();
            }
        }
    }
    async fn next(&self, seen: &mut u64) -> View {
        poll_fn(|cx| {
            let mut s = self.slate();
            if s.number > *seen {
                *seen = s.number;
                return Poll::Ready(s.view.clone());
            }
            s.waker = Some(cx.waker().clone());
            Poll::Pending
        })
        .await
    }
}

// The life of the desk, until quit is set and one more command arrives.
pub fn serve<B: Backend>(
    mut desk: Desk<B>,
    inbox: &Receiver<Cmd>,
    board: &Board,
    quit: &AtomicBool,
    now_ms: impl Fn() -> u64,
) {
    while !quit.load(Acquire) {
        desk.step(now_ms());
        board.publish(desk.view());
        if let Ok(cmd) = inbox.recv_timeout(Duration::from_millis(desk.pause())) {
            desk.handle(cmd);
            while let Ok(cmd) = inbox.try_recv() {
                desk.handle(cmd);
            }
        }
    }
}

// Returns when the user has closed the window.
pub fn run(
    outbox: Sender<Cmd>,
    board: Arc<Board>,
    halt: Arc<AtomicU64>,
    lang: Lang, // until the first view is there
    failed: impl FnOnce(String) + 'static,
) {
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(540.), px(700.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(440.), px(520.))),
            titlebar: Some(TitlebarOptions {
                title: Some("SyncBeat".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let window = gpui_kit::open_window(options, cx, move |w, cx| {
            cx.new(|cx| {
                let send = move |cmd| drop(outbox.send(cmd));
                let panel = Panel::new(send, halt, lang, w, cx);
                cx.observe_window_visibility(w, |p: &mut Panel, _, w, _| p.watch(w.is_visible()))
                    .detach();
                cx.spawn(async move |this, cx| {
                    let mut seen = 0;
                    loop {
                        let view = board.next(&mut seen).await;
                        if this.update(cx, |p, cx| p.show(view, cx)).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                panel
            })
        });
        cx.spawn(async move |cx| {
            if let Err(e) = window.await {
                failed(e.to_string());
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
