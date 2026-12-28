// A pretend PC for the tests: outputs that come and go, one app that plays music, and
// Windows moving its main output around the way the real one does.
#![allow(dead_code)]
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::Ordering::{Acquire, Relaxed},
        Arc, Mutex, MutexGuard,
    },
};
use syncbeat::{
    desk::{Backend, Stream},
    engine::{Health, Line},
    mix::Feed,
    prefs::Prefs,
    share::Output,
};

pub const COMPUTER: &str = "{00000000-0000-0000-FFFF-FFFFFFFFFFFF}";
pub fn output(id: &str, group: &str, name: &str, label: &str, bus: &str, form: u32) -> Output {
    Output {
        id: id.into(),
        group: group.into(),
        name: name.into(),
        label: label.into(),
        alias: String::new(),
        bus: bus.into(),
        form,
    }
}
pub fn laptop() -> Output {
    output("pc", COMPUTER, "Realtek(R) Audio", "Speakers", "HDAUDIO", 1)
}
// What Windows lists for one Bluetooth headset: a good output, and a poor one for calls
// that carries the name of a driver.
pub fn bose() -> [Output; 2] {
    let mut call = output(
        "bose-call",
        "{b0}",
        "Intel® Smart Sound Technology for Bluetooth® Audio",
        "Headset",
        "INTELAUDIO",
        5,
    );
    call.alias = "Bose QuietComfort Hands-Free".into();
    [
        call,
        output(
            "bose",
            "{b0}",
            "Bose QuietComfort",
            "Headphones",
            "BTHENUM",
            3,
        ),
    ]
}
pub fn sony() -> [Output; 2] {
    [
        output(
            "sony",
            "{50}",
            "WH-1000XM4 Stereo",
            "Headphones",
            "BTHENUM",
            3,
        ),
        output(
            "sony-call",
            "{50}",
            "WH-1000XM4 Hands-Free AG Audio",
            "Headset",
            "BTHHFENUM",
            5,
        ),
    ]
}
pub fn speaker(id: &str, name: &str) -> Output {
    output(id, &format!("{{{id}}}"), name, "Headphones", "BTHENUM", 3)
}

pub struct Tap {
    pub id: String,
    pub health: Arc<Health>,
    pub line: Arc<Line>,
    pub film: bool,
}
pub struct Voice {
    pub id: String,
    pub health: Arc<Health>,
    pub feed: Feed,
}
#[derive(Default)]
pub struct Pc {
    pub outputs: Vec<Output>,
    pub main: Option<String>,
    pub refuses: bool, // returns an error instead of changing the main output
    pub ignores: bool, // says yes and does nothing
    pub shut: BTreeSet<String>, // outputs that cannot be opened now
    pub volumes: BTreeMap<String, (u32, bool)>,
    pub app: Option<String>, // output of the app, None if it follows the main one
    pub guarded: bool,       // the app does not let others listen
    pub music: f32,
    pub taps: Vec<Tap>,
    pub voices: Vec<Voice>,
    pub asks: Vec<String>,
    pub log: Vec<String>,
    pub saved: Option<Prefs>,
}
impl Pc {
    pub fn has(&self, id: &str) -> bool {
        self.outputs.iter().any(|o| o.id == id)
    }
    pub fn plug(&mut self, outputs: impl IntoIterator<Item = Output>) {
        self.outputs.extend(outputs);
    }
    pub fn unplug(&mut self, group: &str) {
        self.outputs.retain(|o| o.group != group);
        if !self.main.as_ref().is_some_and(|m| self.has(m)) {
            self.main = self.outputs.first().map(|o| o.id.clone());
        }
    }
    pub fn live_taps(&self) -> Vec<&Tap> {
        let live = |h: &Health| !h.stop.load(Acquire);
        self.taps.iter().filter(|t| live(&t.health)).collect()
    }
    pub fn live_voices(&self) -> Vec<&Voice> {
        let live = |h: &Health| !h.stop.load(Acquire);
        self.voices.iter().filter(|v| live(&v.health)).collect()
    }
    pub fn copies(&self) -> Vec<&str> {
        let mut ids: Vec<_> = self.live_voices().iter().map(|v| v.id.as_str()).collect();
        ids.sort_unstable();
        ids
    }
    pub fn lead(&self) -> Option<&str> {
        let taps = self.live_taps();
        assert!(taps.len() <= 1, "two captures at once");
        taps.first().map(|t| t.id.as_str())
    }
    fn app_at(&self) -> Option<&str> {
        self.app.as_deref().or(self.main.as_deref())
    }
    pub fn heard_at(&self, id: &str) -> f32 {
        let voice = self.live_voices().iter().any(|v| {
            v.id == id
                && v.health.open.load(Acquire)
                && v.feed.halt.load(Acquire) < v.feed.number
                && v.health.meter.level() > 0.
        });
        if self.app_at() == Some(id) || voice {
            self.music
        } else {
            0.
        }
    }
    // Lets the pretend threads do their work once.
    pub fn work(&mut self) {
        let mut sound = 0.;
        for t in &self.taps {
            let open =
                !t.health.stop.load(Acquire) && self.has(&t.id) && !self.shut.contains(&t.id);
            match (open, t.health.open.load(Acquire)) {
                (true, false) => t.health.opened(48000, 22),
                (false, true) => t.health.failed(-1),
                (false, false) => t.health.failed(-1),
                _ => (),
            }
            let level = if open && self.app_at() == Some(&t.id) {
                self.music
            } else {
                0.
            };
            let passed = if self.guarded { 0. } else { level };
            t.health.meter.rms.store(passed.to_bits(), Relaxed);
            t.health.misses(level);
            let level = passed;
            sound = f32::max(sound, level);
        }
        for v in &self.voices {
            let open =
                !v.health.stop.load(Acquire) && self.has(&v.id) && !self.shut.contains(&v.id);
            match (open, v.health.open.load(Acquire)) {
                (true, false) => v.health.opened(44100, 40),
                (false, _) => v.health.failed(-1),
                _ => (),
            }
            let level = if open { sound } else { 0. };
            v.health.meter.rms.store(level.to_bits(), Relaxed);
        }
        let live = |h: &Health| !h.stop.load(Acquire);
        self.taps.retain(|t| live(&t.health));
        self.voices.retain(|v| live(&v.health));
    }
}

#[derive(Clone, Default)]
pub struct Pretend(pub Arc<Mutex<Pc>>);
impl Pretend {
    pub fn pc(&self) -> MutexGuard<'_, Pc> {
        self.0.lock().unwrap()
    }
}
impl Backend for Pretend {
    fn outputs(&mut self) -> Option<Vec<Output>> {
        Some(self.pc().outputs.clone())
    }
    fn main(&mut self) -> Option<String> {
        self.pc().main.clone()
    }
    fn set_main(&mut self, id: &str) -> Result<(), i32> {
        let mut pc = self.pc();
        pc.asks.push(id.into());
        if pc.refuses || !pc.has(id) {
            return Err(-2147024809);
        }
        if !pc.ignores {
            pc.main = Some(id.into());
        }
        Ok(())
    }
    fn volume(&mut self, id: &str) -> Option<(u32, bool)> {
        let pc = self.pc();
        pc.has(id)
            .then(|| pc.volumes.get(id).copied().unwrap_or((40, false)))
    }
    fn set_volume(&mut self, id: &str, percent: u32) {
        self.pc().volumes.insert(id.into(), (percent, false));
    }
    fn unmute(&mut self, id: &str) {
        let now = self.volume(id).unwrap_or((40, false)).0;
        self.pc().volumes.insert(id.into(), (now, false));
    }
    fn peak(&mut self, id: &str) -> f32 {
        self.pc().heard_at(id)
    }
    fn listen(&mut self, id: &str, line: Arc<Line>, film: bool) -> Stream {
        let health = Arc::<Health>::default();
        line.claim();
        self.pc().taps.push(Tap {
            id: id.into(),
            health: health.clone(),
            line,
            film,
        });
        Stream(health)
    }
    fn speak(&mut self, id: &str, feed: Feed) -> Stream {
        let health = Arc::<Health>::default();
        self.pc().voices.push(Voice {
            id: id.into(),
            health: health.clone(),
            feed,
        });
        Stream(health)
    }
    fn note(&mut self, text: &str) {
        self.pc().log.push(text.into());
    }
    fn save(&mut self, prefs: &Prefs) {
        self.pc().saved = Some(prefs.clone());
    }
}
