// Uses the real window the way a person does, with mouse and keyboard. The real desk runs
// behind it, on a pretend PC. No screen and no sound device is needed.
#[path = "../../src/icon.rs"]
mod icon;
#[path = "../../tests/pretend/mod.rs"]
mod pretend;
#[path = "../../src/room.rs"]
mod room;
#[path = "../../src/ui.rs"]
#[allow(dead_code)]
mod ui;
use gpui_kit::*;
use pretend::*;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{channel, Receiver},
        Arc,
    },
    thread::sleep,
    time::Duration,
};
use syncbeat::{
    desk::{Cmd, Desk, Job, View},
    prefs::Prefs,
    words::Lang,
};
use ui::Panel;

const BLUETOOTH: &str = "ms-settings:bluetooth";
struct Home<'a> {
    ctx: &'a mut VisualTestContext,
    panel: Entity<Panel>,
    pc: Pretend,
    desk: Desk<Pretend>,
    inbox: Receiver<Cmd>,
    halt: Arc<AtomicU64>,
    now: u64,
}
impl Home<'_> {
    fn wait(&mut self, ms: u64) {
        for _ in 0..ms.div_ceil(100) {
            self.now += 100;
            while let Ok(cmd) = self.inbox.try_recv() {
                self.desk.handle(cmd);
            }
            self.pc.pc().work();
            self.desk.step(self.now);
            self.pc.pc().work();
            let view = self.desk.view();
            self.panel.update(self.ctx, |p, cx| p.show(view, cx));
            self.ctx.run_until_parked();
        }
    }
    fn view(&mut self) -> View {
        self.desk.view()
    }
    fn find(&mut self, what: &str) -> Option<Bounds<Pixels>> {
        self.ctx.debug_bounds(what.to_owned().leak())
    }
    fn place(&mut self, what: &str) -> Bounds<Pixels> {
        let found = self.find(what);
        found.unwrap_or_else(|| panic!("{what} is not in the window"))
    }
    fn click(&mut self, what: &str) {
        let at = self.place(what).center();
        self.ctx.simulate_click(at, Modifiers::default());
        self.ctx.run_until_parked();
        self.wait(300);
    }
    fn keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            self.ctx.simulate_keystrokes(key);
            // Enter and Space count when they are let go.
            let keystroke = Keystroke::parse(key).unwrap();
            self.ctx.simulate_event(KeyUpEvent { keystroke });
            self.ctx.run_until_parked();
        }
        self.wait(300);
    }
    // Along a slider, both ends are shares of its width.
    fn slide(&mut self, what: &str, from: f32, to: f32) {
        let b = self.place(what);
        let at = |share: f32| point(b.left() + b.size.width * share, b.center().y);
        self.drag(at(from), at(to));
    }
    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        let (left, none) = (MouseButton::Left, Modifiers::default());
        self.ctx.simulate_mouse_down(from, left, none);
        for i in 1..=4 {
            let at = from + (to - from) * (i as f32 / 4.);
            self.ctx.simulate_mouse_move(at, left, none);
            self.ctx.run_until_parked();
        }
        self.ctx.simulate_mouse_up(to, left, none);
        self.ctx.run_until_parked();
        self.wait(300);
    }
    fn resize(&mut self, w: f32, h: f32) {
        self.ctx.simulate_resize(size(px(w), px(h)));
        self.wait(100);
    }
    fn plug(&mut self, outputs: impl IntoIterator<Item = syncbeat::share::Output>, main: &str) {
        self.pc.pc().plug(outputs);
        self.pc.pc().main = Some(main.into());
        self.desk.handle(Cmd::Devices);
        self.wait(300);
    }
    fn unplug(&mut self, group: &str) {
        self.pc.pc().unplug(group);
        self.desk.handle(Cmd::Devices);
        self.wait(300);
    }
    fn volume(&mut self, id: &str) -> (u32, bool) {
        self.pc.pc().volumes[id]
    }
    fn seats(&mut self) -> [String; 3] {
        let name = |r: Option<syncbeat::desk::Row>| r.map_or(String::new(), |r| r.name);
        self.view().spots.map(name)
    }
    // Everything is inside the window, and the large button is never covered.
    fn check_layout(&mut self, w: f32, h: f32, film: bool, open: bool) {
        let [status, main] = ["status", "main"].map(|x| self.place(x));
        for b in [status, main] {
            assert!(b.left() >= px(0.) && b.top() >= px(0.), "{w}x{h}: {b:?}");
            assert!(b.right() <= px(w) && b.bottom() <= px(h), "{w}x{h}: {b:?}");
        }
        assert!(main.size.height >= px(44.) && status.bottom() <= main.top());
        let [tab, lang] = ["tab-Film", "language"].map(|x| self.place(x));
        let free = lang.left() - tab.right();
        assert!(free >= px(4.) && lang.right() <= px(w), "{w}x{h}: {lang:?}");
        let more = self.place("more");
        assert!(more.bottom() <= status.top(), "{w}x{h}: {more:?}");
        if film {
            let mut edge = px(0.);
            for spot in ["Left", "Center", "Right"] {
                let b = self.place(&format!("position-{spot}"));
                assert!(b.left() >= edge && b.right() <= px(w), "{w}x{h}: {b:?}");
                assert!(b.size.height > px(54.), "{w}x{h}: {b:?} is too small");
                // With the sliders open the page scrolls in a small window.
                let fits = open && h < 700. || b.bottom() <= more.top();
                assert!(fits, "{w}x{h}: {b:?} is under the footer");
                edge = b.right();
            }
        } else {
            for key in ["{b0}", "{50}", "pc"] {
                let b = self.place(&format!("device-{key}"));
                assert!(b.left() >= px(0.) && b.right() <= px(w), "{w}x{h}: {b:?}");
                assert!(b.size.height >= px(44.));
            }
        }
    }
}

fn main() {
    let mut test = TestAppContext::single();
    let (tx, inbox) = channel();
    let halt = Arc::<AtomicU64>::default();
    let stop = halt.clone();
    let (panel, ctx) = test.add_window_view(|w, cx| {
        let send = move |cmd| tx.send(cmd).unwrap();
        Panel::new(send, stop, Lang::Vietnamese, w, cx)
    });
    let pc = Pretend::default();
    pc.pc().plug([laptop()]);
    pc.pc().main = Some("pc".into());
    let mut home = Home {
        ctx,
        panel,
        desk: Desk::new(pc.clone(), Prefs::default(), halt.clone()),
        pc,
        inbox,
        halt,
        now: 0,
    };
    home.resize(540., 660.);
    share(&mut home);
    sliders(&mut home);
    keyboard(&mut home);
    language(&mut home);
    layouts(&mut home);
    film(&mut home);
    println!("The window passed: sharing, sliders, keyboard, languages, sizes and film page.");
}

fn share(home: &mut Home) {
    // Nothing to share with yet. The large button leads to where headphones are connected.
    assert!(home.ctx.opened_url().is_none());
    home.click("main");
    assert_eq!(home.ctx.opened_url().as_deref(), Some(BLUETOOTH));
    assert_eq!(home.view().job, Job::None);

    // Two headphones, one click.
    home.plug(bose(), "bose");
    home.plug(sony(), "sony");
    home.click("main");
    assert_eq!(home.view().job, Job::Share);
    assert_eq!(home.pc.pc().copies(), ["bose"]);
    home.pc.pc().music = 0.2;
    home.wait(300);
    for id in ["bose", "sony"] {
        assert!(home.pc.pc().heard_at(id) > 0., "{id} is silent");
    }
    // A device more and a device less while the music plays.
    home.click("device-pc");
    assert_eq!(home.pc.pc().copies(), ["bose", "pc"]);
    home.click("device-pc");
    assert_eq!(home.pc.pc().copies(), ["bose"]);

    // A headphone that is muted in Windows has a button for it.
    assert!(home.find("unmute").is_none());
    home.pc.pc().volumes.insert("bose".into(), (30, true));
    home.wait(600);
    home.click("unmute");
    assert_eq!(home.volume("bose"), (30, false));
    home.wait(600);
    assert!(home.find("unmute").is_none());

    // Stop is silent before the desk has even heard of it.
    let at = home.place("main").center();
    home.ctx.simulate_click(at, Modifiers::default());
    assert_eq!(home.halt.load(Relaxed), home.view().number);
    home.wait(300);
    assert_eq!(home.view().job, Job::None);
    assert!(home.pc.pc().copies().is_empty());

    // With one device the button does not start anything, a click on the other one helps.
    home.click("device-{50}");
    home.click("main");
    assert_eq!(home.view().job, Job::None);
    home.click("device-{50}");
    home.click("main");
    assert_eq!(home.view().job, Job::Share);
    home.keys("escape");
    assert_eq!(home.view().job, Job::None);
}
fn sliders(home: &mut Home) {
    home.click("main");
    assert!(home.find("volume-{b0}").is_none(), "closed until asked for");
    let before = home.pc.pc().volumes.clone();
    home.click("more");
    // The second click of a double click lands where a slider has just appeared.
    home.slide("volume-{b0}", 0.9, 0.9);
    assert_eq!(home.pc.pc().volumes, before);
    sleep(Duration::from_millis(420));

    home.slide("volume-{b0}", 0.3, 0.5);
    assert_eq!(home.volume("bose"), (50, false));
    assert_eq!(home.pc.pc().volumes.get("sony"), before.get("sony"));
    // The mouse may leave the slider, the value stays within its limits.
    home.slide("volume-{b0}", 0.5, 3.);
    assert_eq!(home.volume("bose").0, 100);
    home.slide("volume-{b0}", 0.5, -2.);
    assert_eq!(home.volume("bose").0, 0);
    // Moving without a button does nothing.
    let b = home.place("volume-{b0}");
    home.ctx
        .simulate_mouse_move(b.center(), None, Modifiers::default());
    home.wait(300);
    assert_eq!(home.volume("bose").0, 0);

    home.slide("delay-{b0}", 0.1, 0.5);
    let knob = home.pc.pc().live_voices()[0].feed.knob.clone();
    assert_eq!(knob.delay.load(Relaxed), 300);
    // The slider has the focus now, so the arrow keys work on it.
    home.keys("right");
    assert_eq!(knob.delay.load(Relaxed), 305);
    home.keys("pagedown");
    home.keys("left left");
    assert_eq!(knob.delay.load(Relaxed), 245);
    home.keys("home");
    assert_eq!(knob.delay.load(Relaxed), 0);
    assert!(home.find("timing").is_some());
    // The one that Windows plays to has the same slider. It becomes a copy, so it can wait.
    assert_eq!(home.pc.pc().lead(), Some("sony"));
    home.slide("delay-{50}", 0.1, 0.5);
    home.wait(700);
    assert_eq!(home.pc.pc().lead(), Some("bose"));
    let knob = home.pc.pc().live_voices()[0].feed.knob.clone();
    assert_eq!(knob.delay.load(Relaxed), 300);
    home.keys("home");
    assert_eq!(knob.delay.load(Relaxed), 0);
    home.click("more");
    assert!(home.find("volume-{b0}").is_none());
    home.keys("escape");
}
fn keyboard(home: &mut Home) {
    // From the tabs and the language over the cards to the large button, without a mouse.
    home.click("tab-Share");
    home.keys("tab tab tab");
    let ticks = |home: &mut Home| home.view().rows.iter().filter(|r| r.ticked).count();
    assert_eq!(ticks(home), 2);
    home.keys("enter");
    assert_eq!(ticks(home), 1, "Enter ticks a card");
    home.keys("space");
    assert_eq!(ticks(home), 2, "Space ticks a card");
    home.keys("tab tab tab tab tab");
    home.keys("enter");
    assert_eq!(home.view().job, Job::Share);
    home.keys("enter");
    assert_eq!(home.view().job, Job::None);
}
fn language(home: &mut Home) {
    // One click, also while the music plays, and another one back.
    home.click("main");
    for lang in [Lang::English, Lang::Vietnamese] {
        home.click("language");
        assert_eq!(home.view().lang, lang);
        assert_eq!(home.view().job, Job::Share);
        assert_eq!(home.pc.pc().copies().len(), 1);
    }
    home.keys("escape");
}
fn layouts(home: &mut Home) {
    for (w, h) in [(440., 490.), (540., 660.), (900., 560.), (1600., 1000.)] {
        for page in ["tab-Share", "tab-Film"] {
            home.resize(w, h);
            home.click(page);
            for open in [true, false, true, false] {
                home.click("more");
                home.check_layout(w, h, page == "tab-Film", open);
                if !open {
                    home.click("language");
                }
            }
        }
    }
    home.resize(540., 660.);
}
fn film(home: &mut Home) {
    home.unplug("{b0}");
    home.unplug("{50}");
    home.click("tab-Film");
    // Three speakers find their places by themselves.
    home.plug([speaker("flip", "JBL Flip 5")], "flip");
    home.plug([speaker("go", "JBL Go 4")], "go");
    home.plug([speaker("flex", "Bose Flex 2 SoundLink")], "flex");
    let [flip, go, flex] = ["JBL Flip 5", "JBL Go 4", "Bose Flex 2 SoundLink"];
    assert_eq!(home.seats(), [flip, flex, go]);

    // The sliders of this page also work before anything is started.
    home.click("more");
    sleep(Duration::from_millis(420));
    home.slide("delay-{flip}", 0.1, 0.5);
    sleep(Duration::from_millis(1100));
    home.wait(300);
    assert_eq!(home.view().spots[0].as_ref().unwrap().delay, Some(300));
    home.keys("home");
    home.click("more");

    // Another speaker from the list, first closed with Escape, then used.
    home.click("position-Left");
    assert!(home.find("choices").is_some());
    home.keys("escape");
    assert!(home.find("choices").is_none());
    home.click("position-Left");
    home.click("seat-{go}");
    assert!(home.find("choices").is_none());
    assert_eq!(home.seats(), [go, flex, flip]);

    home.click("main");
    assert_eq!(home.view().job, Job::Film);
    assert_eq!(home.pc.pc().lead(), Some("flex"));
    // Speakers change places by hand, also while the film plays.
    let [left, right] = ["position-Left", "position-Right"].map(|x| home.place(x).center());
    home.drag(left, right);
    assert_eq!(home.seats(), [flip, flex, go]);
    assert_eq!(home.view().job, Job::Film);
    assert!(home.find("choices").is_none(), "a drag is not a click");

    home.click("more");
    sleep(Duration::from_millis(420));
    home.slide("volume-{flex}", 0.2, 0.5);
    assert_eq!(home.volume("flex").0, 50);
    assert!(home.find("delay-{flex}").is_none());
    home.slide("delay-{go}", 0.1, 0.5);
    assert_eq!(home.view().spots[2].as_ref().unwrap().delay, Some(300));
    home.click("more");

    // One page tells about the other, one click changes over.
    home.click("tab-Share");
    assert_eq!(home.view().job, Job::Film);
    home.click("tab-Film");
    home.click("main");
    assert_eq!(home.view().job, Job::None);

    // Without speakers for the sides the button leads to Bluetooth again.
    home.unplug("{flip}");
    home.unplug("{go}");
    home.ctx.update(|_, cx| cx.open_url("nothing"));
    home.click("main");
    assert_eq!(home.ctx.opened_url().as_deref(), Some(BLUETOOTH));
    assert_eq!(home.view().job, Job::None);
}
