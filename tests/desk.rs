// Whole sessions on a pretend PC: what the user does, what Windows does, what is heard
// where, and what the window says.
mod pretend;
use pretend::*;
use std::sync::atomic::Ordering::{Acquire, Relaxed};
use syncbeat::{
    cinema::Spot,
    desk::*,
    prefs::Prefs,
    words::{self, Lang, Tone},
};

struct Home {
    pc: Pretend,
    desk: Desk<Pretend>,
    now: u64,
}
impl Home {
    fn new(prefs: Prefs) -> Self {
        let pc = Pretend::default();
        pc.pc().plug([laptop()]);
        pc.pc().main = Some("pc".into());
        let mut home = Self {
            desk: Desk::new(pc.clone(), prefs, Default::default()),
            pc,
            now: 0,
        };
        home.wait(100);
        home
    }
    // Two Bluetooth headsets have been switched on, Windows plays to the second one.
    fn with_two_headsets() -> Self {
        let mut home = Self::new(Prefs::default());
        home.connect(bose(), "bose");
        home.connect(sony(), "sony");
        home
    }
    fn connect(&mut self, outputs: impl IntoIterator<Item = syncbeat::share::Output>, main: &str) {
        self.pc.pc().plug(outputs);
        self.pc.pc().main = Some(main.into());
        self.desk.handle(Cmd::Devices);
        self.wait(300);
    }
    fn lose(&mut self, group: &str) {
        self.pc.pc().unplug(group);
        self.desk.handle(Cmd::Devices);
        self.wait(100);
    }
    fn wait(&mut self, ms: u64) {
        for _ in 0..ms.div_ceil(100) {
            self.now += 100;
            self.pc.pc().work();
            self.desk.step(self.now);
            self.pc.pc().work();
        }
    }
    fn press(&mut self, cmd: Cmd) -> View {
        self.desk.handle(cmd);
        self.wait(300);
        self.desk.view()
    }
    fn click(&mut self, name: &str) -> View {
        let key = self.key(name);
        self.press(Cmd::Toggle(key))
    }
    fn key(&mut self, name: &str) -> String {
        let v = self.desk.view();
        let row = v.rows.iter().find(|r| r.name == name);
        row.unwrap_or_else(|| panic!("no {name} in {v:#?}"))
            .key
            .clone()
    }
    fn music(&mut self, level: f32) {
        self.pc.pc().music = level;
        self.wait(500);
    }
    fn ticked(&mut self) -> Vec<String> {
        let v = self.desk.view();
        let on = v.rows.iter().filter(|r| r.ticked);
        on.map(|r| r.name.clone()).collect()
    }
    fn says(&mut self) -> String {
        let v = self.desk.view();
        match v.job {
            Job::Film => words::film(&v).0,
            _ => words::share(&v).0,
        }
    }
    // Every output that makes a sound now.
    fn heard(&self) -> Vec<String> {
        let pc = self.pc.pc();
        let mut ids: Vec<_> = pc
            .outputs
            .iter()
            .filter(|o| pc.heard_at(&o.id) > 0.)
            .map(|o| o.id.clone())
            .collect();
        ids.sort_unstable();
        ids
    }
}

// This is what the app is for.
#[test]
fn two_headsets_play_after_one_click() {
    let mut h = Home::with_two_headsets();
    assert_eq!(h.ticked(), ["Bose QuietComfort", "WH-1000XM4"]);
    assert_eq!(h.says(), "Bấm Chia sẻ, rồi mở nhạc như bình thường.");
    let v = h.press(Cmd::Start(Job::Share));
    assert_eq!(
        words::share(&v),
        ("Đã sẵn sàng. Hãy mở nhạc trên máy.".into(), Tone::Good)
    );
    h.music(0.2);
    assert_eq!(h.heard(), ["bose", "sony"]);
    assert_eq!(h.says(), "Đang phát trên 2 thiết bị.");
    // The headset that Windows plays to already is left alone, the other gets a copy
    // through its output for music.
    assert!(h.pc.pc().asks.is_empty());
    assert_eq!(h.pc.pc().lead(), Some("sony"));
    assert_eq!(h.pc.pc().copies(), ["bose"]);
    // Pause and play again.
    h.music(0.);
    h.wait(3000);
    assert_eq!(h.says(), "Đã sẵn sàng. Hãy mở nhạc trên máy.");
    h.music(0.2);
    assert_eq!(h.heard(), ["bose", "sony"]);
    // Stop leaves the music on the headset that Windows plays to.
    let v = h.press(Cmd::Stop);
    assert_eq!(h.heard(), ["sony"]);
    assert_eq!(
        words::share(&v).0,
        "Đã dừng. Nhạc chỉ còn phát ở WH-1000XM4."
    );
    assert_eq!(v.job, Job::None);
}
// Most people put the window away once the music plays.
#[test]
fn the_window_may_be_hidden() {
    let mut h = Home::with_two_headsets();
    h.press(Cmd::Start(Job::Share));
    h.music(0.2);
    h.press(Cmd::Watch(false));
    assert_eq!(h.desk.pause(), 100, "still looks after the session");
    h.wait(10_000);
    assert_eq!(h.heard(), ["bose", "sony"]);
    // A headset that comes back plays again, although nobody looks.
    h.lose("{b0}");
    h.wait(2000);
    assert_eq!(h.heard(), ["sony"]);
    h.connect(bose(), "sony");
    assert_eq!(h.heard(), ["bose", "sony"]);
    // The window shows what has changed in the meantime.
    h.pc.pc().volumes.insert("bose".into(), (70, false));
    h.wait(1000);
    let v = h.press(Cmd::Watch(true));
    let on = v.rows.iter().filter(|r| r.ticked);
    let volumes: Vec<_> = on.map(|r| r.volume).collect();
    assert_eq!(volumes, [Some(70), Some(40)]);
    assert_eq!(h.says(), "Đang phát trên 2 thiết bị.");
    // Without a session there is little to do in the background.
    h.press(Cmd::Stop);
    h.press(Cmd::Watch(false));
    h.wait(1000);
    assert!(h.desk.pause() >= 1000);
}
// What somebody can send who has a problem, without telling what they own.
#[test]
fn the_log_is_enough_to_find_a_fault() {
    let mut h = Home::with_two_headsets();
    h.pc.pc().volumes.insert("bose".into(), (30, true));
    h.press(Cmd::Start(Job::Share));
    h.music(0.2);
    h.lose("{b0}");
    h.press(Cmd::Stop);
    let log = h.pc.pc().log.join("\n");
    println!("{log}");
    for part in [
        "devices: #1[HDAUDIO/1], main #1",
        "devices: #2[INTELAUDIO/5][BTHENUM/3] #3[BTHENUM/3][BTHHFENUM/5] #1[HDAUDIO/1], main #3",
        "Share on: #2 at 30% muted #3 at 40%",
        "lead #3",
        "copy #2",
        "#2 open 44100 Hz 40 ms",
        "#3 has sound 0.200",
        "Share off after 0 s, sound true",
    ] {
        assert!(log.contains(part), "no {part:?} in\n{log}");
    }
    assert!(!log.contains("Bose") && !log.contains("WH-"), "{log}");
}
#[test]
fn the_pc_speaker_falls_silent_when_headsets_are_shared() {
    let mut h = Home::with_two_headsets();
    h.pc.pc().main = Some("pc".into());
    h.music(0.2);
    assert_eq!(h.heard(), ["pc"]);
    assert_eq!(h.ticked(), ["Bose QuietComfort", "WH-1000XM4"]);
    h.press(Cmd::Start(Job::Share));
    h.wait(500);
    assert_eq!(h.heard(), ["bose", "sony"]);
    assert_eq!(h.pc.pc().asks, ["bose"]);
}
#[test]
fn windows_that_does_not_change_over_still_works() {
    for refuses in [true, false] {
        let mut h = Home::with_two_headsets();
        {
            let mut pc = h.pc.pc();
            pc.main = Some("pc".into());
            pc.refuses = refuses;
            pc.ignores = !refuses;
        }
        h.music(0.2);
        h.press(Cmd::Start(Job::Share));
        h.wait(3000);
        // The PC speaker goes on, and both headsets have the music.
        assert_eq!(h.heard(), ["bose", "pc", "sony"]);
        assert_eq!(h.pc.pc().asks.len(), 1);
        assert_eq!(h.says(), "Đang phát trên 3 thiết bị.");
        assert_eq!(h.ticked().len(), 3);
    }
}
#[test]
fn a_headset_that_goes_and_comes_back() {
    let mut h = Home::with_two_headsets();
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    // The one that gets a copy.
    h.lose("{b0}");
    h.wait(300);
    assert_eq!(h.heard(), ["sony"]);
    let gone = "Bose QuietComfort đã ngắt kết nối. Sẽ tự phát lại khi kết nối lại.";
    assert_eq!(h.says(), gone);
    assert_eq!(
        h.ticked(),
        ["WH-1000XM4", "Bose QuietComfort"],
        "row vanished"
    );
    h.connect(bose(), "bose");
    h.wait(1000);
    assert_eq!(h.heard(), ["bose", "sony"]);
    assert_eq!(h.says(), "Đang phát trên 2 thiết bị.");
    // The one that leads. Windows would go to the PC speaker.
    assert_eq!(h.pc.pc().lead(), Some("bose"));
    h.lose("{b0}");
    assert_eq!(h.pc.pc().main.as_deref(), Some("sony"));
    h.wait(300);
    assert_eq!(h.heard(), ["sony"]);
    // This time Windows does not move to it by itself.
    h.connect(bose(), "sony");
    h.wait(300);
    assert_eq!(h.heard(), ["bose", "sony"]);
    assert_eq!(h.pc.pc().lead(), Some("sony"));
    // Both go. The PC speaker is what Windows wants then.
    h.lose("{b0}");
    h.lose("{50}");
    h.wait(300);
    assert_eq!(h.heard(), ["pc"]);
    h.connect(sony(), "sony");
    h.connect(bose(), "bose");
    h.wait(1000);
    assert_eq!(h.heard(), ["bose", "sony"]);
}
#[test]
fn a_third_headset_joins_when_windows_moves_to_it() {
    let mut h = Home::with_two_headsets();
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    h.connect([speaker("go", "JBL Go 4")], "go");
    h.wait(2000);
    assert_eq!(h.heard(), ["bose", "go", "sony"]);
    assert_eq!(h.says(), "Đang phát trên 3 thiết bị.");
    // And is remembered with the others.
    h.press(Cmd::Stop);
    assert_eq!(h.ticked().len(), 3);
}
#[test]
fn the_user_moves_windows_to_the_pc_speaker_and_back() {
    let mut h = Home::with_two_headsets();
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    h.pc.pc().main = Some("pc".into());
    h.wait(3000);
    assert_eq!(h.heard(), ["bose", "pc", "sony"]);
    h.pc.pc().main = Some("bose".into());
    h.wait(3000);
    // The PC speaker does not go on by itself.
    assert_eq!(h.heard(), ["bose", "sony"]);
    // Taking its mark away while it leads sends Windows back to the headsets.
    h.pc.pc().main = Some("pc".into());
    h.wait(3000);
    assert!(h.ticked().contains(&"Loa của máy".into()));
    h.click("Loa của máy");
    h.wait(500);
    assert_eq!(h.heard(), ["bose", "sony"]);
}
#[test]
fn an_app_with_its_own_output() {
    let mut h = Home::with_two_headsets();
    h.press(Cmd::Start(Job::Share));
    assert_eq!(h.pc.pc().lead(), Some("sony"));
    for at in ["bose", "pc"] {
        h.music(0.);
        h.wait(2000);
        h.pc.pc().app = Some(at.into());
        h.music(0.2);
        h.wait(3000);
        assert_eq!(h.pc.pc().lead(), Some(at));
        assert!(h.heard().contains(&"bose".into()) && h.heard().contains(&"sony".into()));
    }
    h.music(0.);
    h.wait(2000);
    h.pc.pc().app = None;
    h.music(0.2);
    h.wait(3000);
    assert_eq!(h.heard(), ["bose", "sony"]);
}
#[test]
fn an_app_that_lets_nobody_listen() {
    let forbidden = "Ứng dụng đang phát không cho chia sẻ tiếng. Hãy thử ứng dụng khác.";
    let mut h = Home::with_two_headsets();
    h.press(Cmd::Start(Job::Share));
    h.pc.pc().guarded = true;
    h.music(0.2);
    h.wait(6000);
    assert_eq!(h.heard(), ["sony"]);
    assert_eq!(h.says(), forbidden);
    // The film is over. Nothing is wrong any more, and other apps work.
    h.music(0.);
    h.wait(2000);
    assert_eq!(h.says(), "Đã sẵn sàng. Hãy mở nhạc trên máy.");
    h.pc.pc().guarded = false;
    h.music(0.2);
    assert_eq!(h.heard(), ["bose", "sony"]);
    assert_eq!(h.says(), "Đang phát trên 2 thiết bị.");
}
#[test]
fn marks_can_change_while_the_music_plays() {
    let mut h = Home::with_two_headsets();
    h.connect([speaker("go", "JBL Go 4")], "sony");
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    h.click("JBL Go 4");
    assert_eq!(h.heard(), ["bose", "go", "sony"]);
    // The leading one is taken out. The music moves on to the others.
    h.click("WH-1000XM4");
    h.wait(500);
    assert_eq!(h.heard(), ["bose", "go"]);
    assert_eq!(h.desk.job(), Job::Share);
    // Only one is left: nothing to share, but the music stays with it.
    let v = h.click("Bose QuietComfort");
    h.wait(500);
    assert_eq!(v.job, Job::None);
    assert_eq!(h.heard(), ["go"]);
    assert_eq!(h.says(), "Đã dừng. Nhạc chỉ còn phát ở JBL Go 4.");
}
#[test]
fn a_headset_that_does_not_open() {
    let mut h = Home::with_two_headsets();
    h.pc.pc().shut.insert("bose".into());
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    h.wait(1000);
    assert_eq!(h.says(), "Chưa mở được Bose QuietComfort. Đang thử lại…");
    assert_eq!(h.heard(), ["sony"], "the other one must not suffer");
    h.pc.pc().shut.clear();
    h.wait(500);
    assert_eq!(h.heard(), ["bose", "sony"]);
    assert_eq!(h.says(), "Đang phát trên 2 thiết bị.");
}
#[test]
fn windows_volume_is_the_only_one() {
    let mut h = Home::with_two_headsets();
    // Never used before and at full volume: gentle at first. The one that plays already
    // was set by the user.
    h.pc.pc().volumes.insert("bose".into(), (100, false));
    h.pc.pc().volumes.insert("sony".into(), (90, false));
    h.press(Cmd::Start(Job::Share));
    let now = |h: &Home, id: &str| h.pc.pc().volumes[id];
    assert_eq!(now(&h, "bose"), (50, false));
    assert_eq!(now(&h, "sony"), (90, false));
    let bose = h.key("Bose QuietComfort");
    let v = h.press(Cmd::Volume(bose.clone(), 85));
    assert_eq!(now(&h, "bose"), (85, false));
    assert_eq!(v.rows[0].volume, Some(85));
    // The user knows it now, so its level stays.
    h.press(Cmd::Stop);
    h.press(Cmd::Start(Job::Share));
    assert_eq!(now(&h, "bose"), (85, false));

    for (level, after) in [((30, true), 30), ((0, false), 20)] {
        h.pc.pc().volumes.insert("bose".into(), level);
        h.music(0.2);
        assert_eq!(h.says(), "Bose QuietComfort đang tắt tiếng.");
        let v = h.press(Cmd::Unmute(bose.clone()));
        assert_eq!(now(&h, "bose"), (after, false));
        assert_eq!(words::share(&v).0, "Đang phát trên 2 thiết bị.");
    }
}
#[test]
fn a_delay_is_kept_for_the_next_time() {
    let mut h = Home::with_two_headsets();
    let bose = h.key("Bose QuietComfort");
    let v = h.press(Cmd::Start(Job::Share));
    assert_eq!([v.rows[0].delay, v.rows[1].delay], [Some(0); 2]);
    assert_eq!(v.rows[2].delay, None, "not chosen");
    // While the slider moves nothing is cut, only the last value counts.
    for ms in [10, 20, 45] {
        h.desk.handle(Cmd::Delay(Job::Share, bose.clone(), ms));
        h.wait(100);
        assert_eq!(waits(&h), [("bose".into(), 0)]);
    }
    h.wait(300);
    assert_eq!(waits(&h), [("bose".into(), 45)]);
    h.wait(1000);
    let saved = h.pc.pc().saved.clone().unwrap();
    assert_eq!(saved.devices[&bose].delay, 45);
    assert_eq!(saved.shared.len(), 2);

    let mut h = Home::new(saved);
    h.connect(sony(), "sony");
    h.connect(bose_only(), "sony");
    h.press(Cmd::Start(Job::Share));
    assert_eq!(waits(&h), [("bose".into(), 45)]);
}
fn bose_only() -> Vec<syncbeat::share::Output> {
    bose().into_iter().skip(1).collect()
}
// Every copy and how long it waits.
fn waits(h: &Home) -> Vec<(String, u32)> {
    let pc = h.pc.pc();
    let all = pc.live_voices().into_iter();
    let mut all: Vec<_> = all
        .map(|v| (v.id.clone(), v.feed.knob.delay.load(Relaxed)))
        .collect();
    all.sort();
    all
}
#[test]
fn every_device_can_be_delayed() {
    let mut h = Home::with_two_headsets();
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    assert_eq!(h.pc.pc().lead(), Some("sony"));
    let [first, second] = ["Bose QuietComfort", "WH-1000XM4"].map(|n| h.key(n));
    let mut set = |key: &str, ms| {
        h.press(Cmd::Delay(Job::Share, key.into(), ms));
        h.wait(700);
        assert_eq!(h.heard(), ["bose", "sony"]);
        let lead = h.pc.pc().lead().unwrap().to_owned();
        (lead, waits(&h))
    };
    let state = |lead: &str, copy: &str, ms| (lead.to_owned(), vec![(copy.to_owned(), ms)]);
    // The one that Windows plays to is too early. Only a copy can wait, so they change places.
    assert_eq!(set(&second, 60), state("bose", "sony", 60));
    // From then on the difference counts.
    assert_eq!(set(&first, 20), state("bose", "sony", 40));
    assert_eq!(set(&first, 60), state("bose", "sony", 0));
    assert_eq!(set(&first, 100), state("sony", "bose", 40));
    assert_eq!(set(&second, 0), state("sony", "bose", 100));
    let v = h.desk.view();
    assert_eq!([v.rows[0].delay, v.rows[1].delay], [Some(100), Some(0)]);
    assert_eq!(h.pc.pc().asks.len(), 2, "{:?}", h.pc.pc().asks);
    // Alone it does not wait for a headset that is off.
    h.connect([speaker("go", "JBL Go 4")], "sony");
    h.click("JBL Go 4");
    h.lose("{50}");
    h.wait(1000);
    assert_eq!(h.pc.pc().lead(), Some("go"));
    assert_eq!(waits(&h), [("bose".into(), 100)]);
    // Windows likes the headset that has just come back, the order stays.
    h.connect(bose(), "bose");
    h.wait(1000);
    assert_eq!(h.pc.pc().lead(), Some("go"));
}
#[test]
fn each_page_has_its_own_delays() {
    let mut h = cinema();
    let flip = h.key("JBL Flip 5");
    // Also before anything has been started.
    h.press(Cmd::Delay(Job::Film, flip.clone(), 35));
    let v = h.press(Cmd::Delay(Job::Share, flip, 80));
    assert_eq!(v.spots[0].as_ref().unwrap().delay, Some(35));
    assert_eq!(v.spots[1].as_ref().unwrap().delay, None, "the center leads");
    h.press(Cmd::Start(Job::Film));
    h.wait(300);
    assert_eq!(waits(&h), [("flip".into(), 35), ("go".into(), 0)]);
}
#[test]
fn the_good_output_of_a_headset_appears_later() {
    let mut h = Home::new(Prefs::default());
    h.connect(sony(), "sony");
    h.connect(bose().into_iter().take(1), "sony");
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    assert_eq!(h.pc.pc().copies(), ["bose-call"]);
    h.connect(bose_only(), "sony");
    h.wait(300);
    assert_eq!(h.pc.pc().copies(), ["bose"]);
    assert_eq!(h.heard(), ["bose", "sony"]);
}
#[test]
fn stop_is_silent_before_windows_answers() {
    let mut h = Home::with_two_headsets();
    h.music(0.2);
    let v = h.press(Cmd::Start(Job::Share));
    let (halt, health) = {
        let pc = h.pc.pc();
        let voices = pc.live_voices();
        (voices[0].feed.halt.clone(), voices[0].health.clone())
    };
    // The window does this by itself, it does not wait for the worker.
    halt.fetch_max(v.number, Relaxed);
    assert_eq!(h.heard(), ["sony"]);
    h.press(Cmd::Stop);
    assert!(health.stop.load(Acquire));
    // The next session is not affected.
    h.press(Cmd::Start(Job::Share));
    h.wait(300);
    assert_eq!(h.heard(), ["bose", "sony"]);
}
#[test]
fn half_an_hour_without_music_ends_it() {
    let mut h = Home::with_two_headsets();
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    h.wait(40 * 60 * 1000);
    assert_eq!(
        h.desk.job(),
        Job::Share,
        "stopped in the middle of the music"
    );
    h.music(0.);
    h.wait(29 * 60 * 1000);
    assert_eq!(h.desk.job(), Job::Share);
    h.wait(2 * 60 * 1000);
    assert_eq!(h.desk.job(), Job::None);
    assert_eq!(h.says(), "Đã tự dừng vì 30 phút không có tiếng.");
    assert!(h.pc.pc().live_voices().is_empty() && h.pc.pc().live_taps().is_empty());
}
#[test]
fn too_few_devices() {
    let mut h = Home::new(Prefs::default());
    assert_eq!(h.says(), "Kết nối thêm tai nghe hoặc loa Bluetooth.");
    let v = h.press(Cmd::Start(Job::Share));
    assert_eq!(v.job, Job::None);
    h.connect(sony(), "sony");
    assert_eq!(h.says(), "Chọn thêm một thiết bị nữa.");
    let v = h.click("WH-1000XM4");
    assert_eq!(words::share(&v).0, "Chọn hai thiết bị.");
    assert!(!words::can(&v, Job::Share));
    h.click("WH-1000XM4");
    let v = h.click("Loa của máy");
    assert!(words::can(&v, Job::Share));
    assert!(h
        .pc
        .pc()
        .log
        .iter()
        .all(|t| !t.contains("Sony") && !t.contains("WH-")));
}

fn cinema() -> Home {
    let mut h = Home::new(Prefs::default());
    for (id, name) in [
        ("go", "JBL Go 4"),
        ("flip", "JBL Flip 5"),
        ("flex", "Bose Flex 2 SoundLink"),
    ] {
        h.connect([speaker(id, name)], id);
    }
    h
}
fn spots(v: &View) -> [&str; 3] {
    [0, 1, 2].map(|i| v.spots[i].as_ref().map_or("", |r| r.name.as_str()))
}
#[test]
fn three_speakers_around_the_film() {
    let mut h = cinema();
    // Connected one after the other, still in the best arrangement.
    let v = h.desk.view();
    assert_eq!(
        spots(&v),
        ["JBL Flip 5", "Bose Flex 2 SoundLink", "JBL Go 4"]
    );
    assert_eq!(
        words::film(&v).0,
        "Bấm Bật Rạp, rồi mở phim như bình thường."
    );
    h.pc.pc().main = Some("go".into());
    let v = h.press(Cmd::Start(Job::Film));
    assert_eq!(words::film(&v).0, "Đã sẵn sàng. Hãy mở phim.");
    assert_eq!(h.pc.pc().main.as_deref(), Some("flex"));
    h.music(0.2);
    assert_eq!(h.heard(), ["flex", "flip", "go"]);
    assert_eq!(h.says(), "Rạp đang bật.");
    let lanes = |h: &Home| {
        let pc = h.pc.pc();
        let mut all: Vec<_> = pc
            .live_voices()
            .iter()
            .map(|v| (v.id.clone(), v.feed.lane.as_ref().unwrap().load(Relaxed)))
            .collect();
        all.sort();
        all
    };
    assert_eq!(lanes(&h), [("flip".into(), 0), ("go".into(), 1)]);
    assert!(h.pc.pc().live_taps()[0].film);
    // The sides change places without a pause.
    let v = h.press(Cmd::Swap(Spot::Left, Spot::Right));
    assert_eq!(
        spots(&v),
        ["JBL Go 4", "Bose Flex 2 SoundLink", "JBL Flip 5"]
    );
    assert_eq!(lanes(&h), [("flip".into(), 1), ("go".into(), 0)]);
    assert_eq!(h.pc.pc().voices.len(), 2, "opened again");
    // The center goes to another speaker. Windows follows.
    h.press(Cmd::Swap(Spot::Center, Spot::Left));
    h.wait(500);
    assert_eq!(h.pc.pc().main.as_deref(), Some("go"));
    assert_eq!(lanes(&h), [("flex".into(), 0), ("flip".into(), 1)]);
    assert_eq!(h.heard(), ["flex", "flip", "go"]);
    // The center is switched off and on again.
    h.lose("{go}");
    h.wait(1000);
    assert_eq!(
        h.says(),
        "JBL Go 4 đã ngắt kết nối. Sẽ tự phát lại khi kết nối lại."
    );
    h.connect([speaker("go", "JBL Go 4")], "flip");
    h.wait(1000);
    assert_eq!(h.pc.pc().main.as_deref(), Some("go"));
    assert_eq!(h.heard(), ["flex", "flip", "go"]);
    // The user sends the film to the PC.
    h.pc.pc().main = Some("pc".into());
    h.wait(3000);
    assert_eq!(
        h.says(),
        "Windows đang phát ra Loa của máy, không phải JBL Go 4."
    );
    h.pc.pc().main = Some("go".into());
    let v = h.press(Cmd::Stop);
    assert_eq!(words::film(&v).0, "Đã dừng. Nhạc chỉ còn phát ở JBL Go 4.");
    // The arrangement is still there the next time, also for a speaker that is off.
    h.wait(1000);
    let saved = h.pc.pc().saved.clone().unwrap();
    let mut h = Home::new(saved);
    h.connect([speaker("flex", "Bose Flex 2 SoundLink")], "flex");
    let v = h.desk.view();
    assert_eq!(
        spots(&v),
        ["Bose Flex 2 SoundLink", "JBL Go 4", "JBL Flip 5"]
    );
    assert_eq!(v.spots[1].as_ref().unwrap().state, State::Away);
    assert_eq!(words::film(&v).0, "Bật JBL Go 4 để dùng làm loa giữa.");
    assert!(!words::can(&v, Job::Film));
}
#[test]
fn a_chosen_seat_is_kept_and_an_empty_one_is_offered() {
    let mut h = cinema();
    let flip = h.key("JBL Flip 5");
    let v = h.press(Cmd::Seat(Spot::Center, Some(flip)));
    assert_eq!(
        spots(&v),
        ["Bose Flex 2 SoundLink", "JBL Flip 5", "JBL Go 4"]
    );
    let pc = h.key("Loa của máy");
    let v = h.press(Cmd::Seat(Spot::Center, Some(pc)));
    assert_eq!(
        spots(&v),
        ["Bose Flex 2 SoundLink", "Loa của máy", "JBL Go 4"]
    );
}
#[test]
fn one_session_at_a_time() {
    let mut h = cinema();
    h.music(0.2);
    h.press(Cmd::Start(Job::Film));
    let v = h.press(Cmd::Start(Job::Share));
    assert_eq!(v.job, Job::Share);
    h.wait(300);
    assert!(!h.pc.pc().live_taps()[0].film);
    assert!(h
        .pc
        .pc()
        .live_voices()
        .iter()
        .all(|v| v.feed.lane.is_none()));
    let v = h.press(Cmd::Start(Job::Film));
    assert_eq!(v.job, Job::Film);
    assert!(h
        .pc
        .pc()
        .live_voices()
        .iter()
        .all(|v| v.feed.lane.is_some()));
}

// Anything may happen in any order. These things must always hold.
#[test]
fn a_long_and_confusing_evening() {
    let mut seed = 0x2545_f491u32;
    let mut roll = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % n
    };
    let groups = [
        ("{b0}", bose().to_vec()),
        ("{50}", sony().to_vec()),
        ("{go}", vec![speaker("go", "JBL Go 4")]),
        ("{flip}", vec![speaker("flip", "JBL Flip 5")]),
    ];
    let mut h = Home::new(Prefs::default());
    h.music(0.2);
    let (mut calm, mut shared, mut filmed) = (0, 0, 0);
    for turn in 0..6000 {
        match roll(16) {
            0..=2 => {
                let (group, new) = groups[roll(4)].clone();
                if h.pc.pc().outputs.iter().any(|o| o.group == group) {
                    h.lose(group);
                } else {
                    let main = match roll(3) {
                        0 => h.pc.pc().main.clone().unwrap(),
                        _ => new[roll(new.len())].id.clone(),
                    };
                    h.connect(new, &main);
                }
            }
            3 => {
                let mut pc = h.pc.pc();
                let i = roll(pc.outputs.len());
                pc.main = Some(pc.outputs[i].id.clone());
            }
            4..=5 => {
                let rows = h.desk.view().rows;
                let key = rows[roll(rows.len())].key.clone();
                h.press(Cmd::Toggle(key));
            }
            6..=8 => drop(h.press(Cmd::Start(Job::Share))),
            9 => drop(h.press(Cmd::Start(Job::Film))),
            10 => drop(h.press(Cmd::Stop)),
            11 => {
                let spot = Spot::ALL[roll(3)];
                let rows = h.desk.view().rows;
                let key = (roll(5) > 0).then(|| rows[roll(rows.len())].key.clone());
                h.press(Cmd::Seat(spot, key));
            }
            12 => drop(h.press(Cmd::Swap(Spot::ALL[roll(3)], Spot::ALL[roll(3)]))),
            13 => h.pc.pc().refuses ^= true,
            14 => {
                let rows = h.desk.view().rows;
                let key = rows[roll(rows.len())].key.clone();
                let page = [Job::Share, Job::Film][roll(2)];
                h.press(Cmd::Delay(page, key, 50 * roll(3) as u32));
            }
            _ => h.wait(200),
        }
        let settled = roll(3) == 0;
        if settled {
            h.wait(6000);
        }
        let v = h.desk.view();
        let pc = h.pc.pc();
        let list = syncbeat::share::devices(&pc.outputs);
        let key = |id: &str| syncbeat::share::owner(&list, id).map(|d| d.key.clone());
        let lead = pc.lead().map(str::to_owned);
        let mut used: Vec<_> = pc.live_voices().iter().map(|v| key(&v.id)).collect();
        used.extend(lead.as_deref().map(key));
        let count = used.len();
        used.sort();
        used.dedup();
        assert_eq!(used.len(), count, "turn {turn}: two streams on one device");
        if v.job == Job::None {
            assert_eq!(count, 0, "turn {turn}: sound without a session");
            continue;
        }
        // At any time: whatever has been taken out is silent.
        for voice in pc.live_voices() {
            let mine = match v.job {
                Job::Film => v
                    .spots
                    .iter()
                    .flatten()
                    .any(|r| Some(&r.key) == key(&voice.id).as_ref()),
                _ => v
                    .rows
                    .iter()
                    .any(|r| r.ticked && Some(&r.key) == key(&voice.id).as_ref()),
            };
            assert!(mine, "turn {turn}: {} still plays", voice.id);
        }
        if !settled {
            continue;
        }
        // After a while: everything that was chosen and is there has the sound.
        calm += 1;
        let rows: Vec<_> = match v.job {
            Job::Film if pc.main != lead => continue, // the user has moved the film away
            Job::Film if lead.is_none() => continue,  // the center is off
            Job::Film => v.spots.iter().flatten().collect(),
            _ => v.rows.iter().filter(|r| r.ticked).collect(),
        };
        shared += usize::from(v.job == Job::Share);
        filmed += usize::from(v.job == Job::Film);
        for r in rows.iter().filter(|r| r.state != State::Away) {
            let d = list.iter().find(|d| d.key == r.key).unwrap();
            let sound = d.all.iter().any(|id| pc.heard_at(id) > 0.);
            assert!(
                sound,
                "turn {turn}: {} is silent\n{v:#?}\n{:?}",
                r.name, pc.log
            );
        }
        // The copies wait as long as the sliders say, measured from the first device.
        if v.job == Job::Share {
            let here = rows.iter().filter(|r| r.state != State::Away);
            let least = here.filter_map(|r| r.delay).min().unwrap_or(0);
            for voice in pc.live_voices() {
                let row = rows
                    .iter()
                    .find(|r| Some(&r.key) == key(&voice.id).as_ref());
                let wait = row.and_then(|r| r.delay).unwrap() - least;
                assert_eq!(voice.feed.knob.delay.load(Relaxed), wait, "turn {turn}");
            }
        }
        // And no other device does, if Windows does what it is asked for.
        if v.job == Job::Share && rows.iter().any(|r| r.state != State::Away) {
            let others = list.iter().filter(|d| !rows.iter().any(|r| r.key == d.key));
            for d in others {
                let sound = d.all.iter().any(|id| pc.heard_at(id) > 0.);
                assert!(!sound, "turn {turn}: {} plays too\n{:?}", d.name, pc.log);
            }
        }
    }
    println!("{calm} calm moments checked, {shared} shared, {filmed} films");
    assert!(shared > 100 && filmed > 20);
}
#[test]
fn the_large_button_always_helps() {
    use words::{push, Push};
    let connect = (Push::Connect, "Kết nối thiết bị Bluetooth");
    let mut h = Home::new(Prefs::default());
    let v = h.desk.view();
    assert_eq!(push(&v, Job::Share), connect);
    assert_eq!(push(&v, Job::Film), connect);
    h.connect(sony(), "sony");
    assert_eq!(push(&h.desk.view(), Job::Share), (Push::Start, "Chia sẻ"));
    h.click("Loa của máy");
    let v = h.press(Cmd::Start(Job::Share));
    assert_eq!(v.job, Job::Share);
    assert_eq!(push(&v, Job::Share), (Push::Stop, "Dừng chia sẻ"));
    assert_eq!(words::silent(&v, Job::Share), Vec::<String>::new());

    // Muted devices, but only when nothing worse is wrong.
    h.pc.pc().volumes.insert("sony".into(), (30, true));
    h.wait(500);
    let v = h.desk.view();
    assert_eq!(words::silent(&v, Job::Share), ["{50}"]);
    assert_eq!(words::silent(&v, Job::Film), Vec::<String>::new());
    h.pc.pc().shut.insert("pc".into());
    h.wait(500);
    assert_eq!(
        words::silent(&h.desk.view(), Job::Share),
        Vec::<String>::new()
    );

    let mut h = cinema();
    assert_eq!(push(&h.desk.view(), Job::Film), (Push::Start, "Bật Rạp"));
    let v = h.press(Cmd::Start(Job::Film));
    assert_eq!(push(&v, Job::Film), (Push::Stop, "Tắt Rạp"));
    // From the other page one click changes over.
    assert_eq!(push(&v, Job::Share).0, Push::Start);
}
#[test]
fn figures_of_a_copy() {
    let mut h = Home::with_two_headsets();
    let v = h.press(Cmd::Start(Job::Share));
    let mut row = v.rows[0].clone();
    row.sync = Some(Sync {
        error_us: -1260,
        drift: -12,
        gaps: 1,
        relocks: 2,
        cushion: 40,
    });
    let says = |l| words::timing(l, &row).unwrap();
    assert_eq!(
        says(Lang::Vietnamese),
        "Lệch 1,3 ms  ·  Bù tốc độ -12 ppm  ·  Đệm 40 ms  ·  Hụt 1  ·  Căn lại 2"
    );
    assert_eq!(
        says(Lang::English),
        "Off by 1.3 ms  ·  Speed -12 ppm  ·  Buffer 40 ms  ·  Gaps 1  ·  Resyncs 2"
    );
    assert_eq!(
        words::timing(Lang::English, &v.rows[1]),
        None,
        "the lead has nothing to keep up with"
    );
}
#[test]
fn the_language_changes_while_the_music_plays() {
    let mut h = Home::with_two_headsets();
    h.music(0.2);
    h.press(Cmd::Start(Job::Share));
    h.click("Loa của máy");
    assert_eq!(h.says(), "Đang phát trên 3 thiết bị.");
    let v = h.press(Cmd::Language(Lang::English));
    assert_eq!(words::share(&v).0, "Playing on 3 devices.");
    assert_eq!(
        h.ticked(),
        ["Bose QuietComfort", "WH-1000XM4", "PC speaker"]
    );
    assert_eq!(h.heard(), ["bose", "pc", "sony"]);
    assert_eq!(h.pc.pc().voices.len(), 2, "opened again");
    h.pc.pc().main = Some("pc".into());
    h.wait(3000);
    let v = h.press(Cmd::Stop);
    let alone = "Stopped. The sound now plays only on PC speaker.";
    assert_eq!(words::share(&v).0, alone);

    // The next start speaks it from the first moment on.
    let saved = h.pc.pc().saved.clone().unwrap();
    let mut h = Home::new(saved);
    assert_eq!(h.desk.view().lang, Lang::English);
    let v = h.press(Cmd::Language(Lang::Vietnamese));
    assert_eq!(v.rows[0].name, "Loa của máy");
}
