// The whole app without Windows and without a window. It keeps the list of devices, runs
// a session and says what the window shows. The tests run it on pretend devices.
use crate::{
    cinema::{glow, Seats, Spot},
    engine::{Controls, Health, Line, MAX_DELAY},
    mix::Feed,
    prefs::Prefs,
    share::{devices, owner, Choice, Device, Director, Kind, Output, Plan, Scene, NAMELESS},
    words::{self, Lang},
};
use std::{
    collections::BTreeMap,
    fmt::Write,
    sync::{
        atomic::{
            AtomicU32, AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
        Arc,
    },
};

// What the desk needs from the system. An output is always meant by its Windows id.
pub trait Backend {
    fn outputs(&mut self) -> Option<Vec<Output>>; // None when there is no answer
    fn main(&mut self) -> Option<String>;
    fn set_main(&mut self, id: &str) -> Result<(), i32>;
    fn volume(&mut self, id: &str) -> Option<(u32, bool)>; // percent, muted
    fn set_volume(&mut self, id: &str, percent: u32);
    fn unmute(&mut self, id: &str);
    fn peak(&mut self, id: &str) -> f32; // of everything that plays there
    fn listen(&mut self, id: &str, line: Arc<Line>, film: bool) -> Stream;
    fn speak(&mut self, id: &str, feed: Feed) -> Stream;
    fn note(&mut self, text: &str); // for the log, never with a device name
    fn save(&mut self, prefs: &Prefs);
}
// A running output or capture. It stops when its owner lets go of it.
pub struct Stream(pub Arc<Health>);
impl Drop for Stream {
    fn drop(&mut self) {
        self.0.stop.store(true, Release);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Job {
    #[default]
    None,
    Share,
    Film,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Devices, // Windows says that something has changed
    Toggle(String),
    Start(Job),
    Stop,
    Volume(String, u32),
    Unmute(String),
    Delay(Job, String, u32), // each page has its own delays
    Seat(Spot, Option<String>),
    Swap(Spot, Spot),
    Watch(bool), // whether anybody looks at the window
    Language(Lang),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notice {
    Stopped,
    Alone, // one device was left after the user had taken the others out
    Nap,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Opening,
    On,
    Stuck, // does not open, still trying
    Away,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sync {
    pub error_us: i32,
    pub drift: i32,
    pub gaps: u32,
    pub relocks: u32,
    pub cushion: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: String,
    pub name: String, // as the window shows it
    pub kind: Kind,
    pub bluetooth: bool,
    pub main: bool, // Windows plays to it
    pub ticked: bool,
    pub state: State,
    pub level: f32,          // 0 to 1
    pub volume: Option<u32>, // of Windows, in percent
    pub muted: bool,
    pub delay: Option<u32>, // None if this one never waits
    pub sync: Option<Sync>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub lang: Lang,
    pub ready: bool,
    pub job: Job,
    pub number: u64,
    pub sound: bool,          // something is playing in this session
    pub wide: bool,           // film mode: and some of it belongs to the sides
    pub barred: bool,         // the program that plays does not let others listen
    pub main: Option<String>, // name of the device that Windows plays to
    pub rows: Vec<Row>,
    pub spots: [Option<Row>; 3], // left, center, right
    pub notice: Option<Notice>,
}

const LOOK_MS: u64 = 2000; // in case Windows forgets to tell
const NAP_MS: u64 = 30 * 60 * 1000; // devices may switch off once the music is over
const QUIET_MS: u64 = 1500; // longer than the largest delay of a copy
const QUIET: f32 = 0.0005; // -66 dBFS
const GENTLE: u32 = 50; // Windows volume of a device that has never been shared before

// What the log already knows about a stream.
#[derive(Default)]
struct Told {
    open: bool,
    fails: u32,
    barred: bool,
}
impl Told {
    fn news(&mut self, h: &Health) -> Option<String> {
        let (open, fails) = (h.open.load(Acquire), h.fails.load(Relaxed));
        let barred = h.barred();
        let text = if barred && !self.barred {
            Some("shows sound that nobody may record".into())
        } else if open && !self.open {
            let way = if h.detour.load(Relaxed) {
                " from all programs"
            } else {
                ""
            };
            let (rate, ms) = (h.rate.load(Relaxed), h.buffer_ms.load(Relaxed));
            Some(format!("open {rate} Hz {ms} ms{way}"))
        } else if fails > self.fails && (fails == 1 || fails % 20 == 0) {
            let code = h.code.load(Relaxed);
            Some(format!("failed {code:#010x} ({fails})"))
        } else {
            None
        };
        (self.open, self.fails, self.barred) = (open, fails, barred);
        text
    }
}
struct Tap {
    id: String,
    stream: Stream,
    told: Told,
}
struct Voice {
    key: String,
    id: String,
    stream: Stream,
    told: Told,
    knob: Arc<Controls>,
    lane: Option<Arc<AtomicU32>>,
}
struct Session {
    job: Job,
    members: Vec<String>,
    director: Director,
    line: Arc<Line>,
    tap: Option<Tap>,
    voices: Vec<Voice>,
    begun: u64,
    heard: u64, // last sound
    calm: u64,  // last sound, or last time that nobody was listening
    wide: u64,  // last sound at a side
    any: bool,
}
impl Session {
    fn lead(&self) -> Option<&str> {
        self.tap.as_ref().map(|t| t.id.as_str())
    }
    fn voice(&self, key: &str) -> Option<&Voice> {
        self.voices.iter().find(|v| v.key == key)
    }
}
fn state(h: &Health) -> State {
    if h.open.load(Acquire) {
        State::On
    } else if h.fails.load(Relaxed) >= 2 {
        State::Stuck
    } else {
        State::Opening
    }
}

pub struct Desk<B: Backend> {
    pub sys: B,
    prefs: Prefs,
    dirty: Option<u64>,
    choice: Choice,
    seats: Seats,
    devices: Vec<Device>,
    known: Vec<Device>, // everything seen in this run, the log uses these positions
    main: Option<String>,
    ready: bool,
    looked: Option<u64>,
    session: Option<Session>,
    number: u64,
    halt: Arc<AtomicU64>,
    volumes: BTreeMap<String, (u32, bool)>,
    measured: Option<u64>,
    wanted: BTreeMap<String, u32>, // volumes on their way to Windows
    moved: Option<u64>,            // the user is still moving a delay
    notice: Option<Notice>,
    watched: bool,
    now: u64,
}
impl<B: Backend> Desk<B> {
    // Sessions up to the number in halt are silent at once, even while Windows is slow.
    pub fn new(sys: B, prefs: Prefs, halt: Arc<AtomicU64>) -> Self {
        Self {
            sys,
            choice: Choice::new(prefs.shared.clone()),
            prefs,
            dirty: None,
            seats: Seats::default(),
            devices: Vec::new(),
            known: Vec::new(),
            main: None,
            ready: false,
            looked: None,
            session: None,
            number: 0,
            halt,
            volumes: BTreeMap::new(),
            measured: None,
            wanted: BTreeMap::new(),
            moved: None,
            notice: None,
            watched: true,
            now: 0,
        }
    }
    // How long the worker may sleep when nothing happens.
    pub fn pause(&self) -> u64 {
        if self.session.is_some() || self.watched || self.dirty.is_some() {
            100
        } else {
            LOOK_MS
        }
    }
    pub fn job(&self) -> Job {
        self.session.as_ref().map_or(Job::None, |s| s.job)
    }
    fn device(&self, key: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.key == key)
    }
    fn home(&self) -> Option<&Device> {
        owner(&self.devices, self.main.as_deref()?)
    }
    fn lang(&self) -> Lang {
        self.prefs.lang.unwrap_or_default()
    }
    fn touch(&mut self) {
        self.dirty.get_or_insert(self.now);
    }
    fn seen(&self, key: &str) -> Option<&Device> {
        self.known.iter().find(|d| d.key == key)
    }
    // Number of a device in the log.
    fn tag(&self, key: &str) -> String {
        match self.known.iter().position(|d| d.key == key) {
            Some(n) => format!("#{}", n + 1),
            None => "#?".into(),
        }
    }
    fn tag_of(&self, id: &str) -> String {
        owner(&self.known, id).map_or("#?".into(), |d| self.tag(&d.key))
    }

    pub fn step(&mut self, now: u64) {
        self.now = now;
        let late = self.looked.is_none_or(|t| now.saturating_sub(t) >= LOOK_MS);
        if late {
            self.look();
        } else if self.session.is_some() {
            self.main = self.sys.main();
        }
        self.settle();
        if self.session.is_some() {
            self.run();
        }
        self.measure();
        if self.dirty.is_some_and(|t| now.saturating_sub(t) >= 500) {
            self.save();
        }
    }
    fn save(&mut self) {
        if self.dirty.take().is_some() {
            self.sys.save(&self.prefs);
        }
    }
    fn look(&mut self) {
        self.looked = Some(self.now);
        let Some(outputs) = self.sys.outputs() else {
            return;
        };
        self.main = self.sys.main();
        let list = devices(&outputs);
        let changed = !self.ready || list != self.devices;
        self.devices = list;
        self.ready = true;
        if changed {
            for d in &self.devices {
                match self.known.iter_mut().find(|x| x.key == d.key) {
                    Some(old) => old.clone_from(d),
                    None => self.known.push(d.clone()),
                }
            }
            let mut text = "devices:".to_owned();
            for d in &self.devices {
                let _ = write!(text, " {}", self.tag(&d.key));
                for o in outputs.iter().filter(|o| d.owns(&o.id)) {
                    let _ = write!(text, "[{}/{}]", o.bus, o.form);
                }
            }
            let main = self.home().map_or("none".into(), |d| self.tag(&d.key));
            let _ = write!(text, ", main {main}");
            self.sys.note(&text);
            self.measured = None;
        }
        let main = self.home().map(|d| d.key.clone());
        if self.session.is_none() {
            self.choice.meet(&self.devices, main.as_deref());
            self.arrange(main.as_deref());
        }
    }
    // Speakers that connect one after another still end up in the suggested positions,
    // until the user has arranged them.
    fn arrange(&mut self, main: Option<&str>) {
        self.seats = self.prefs.seats.clone().unwrap_or_default();
        self.seats.fill(&self.devices, main);
    }
    fn measure(&mut self) {
        let due = |t: u64| self.now.saturating_sub(t) >= 400;
        if !self.watched || !self.measured.is_none_or(due) {
            return;
        }
        self.measured = Some(self.now);
        self.volumes = self
            .devices
            .iter()
            .filter_map(|d| Some((d.key.clone(), self.sys.volume(&d.id)?)))
            .collect();
    }
    // Knobs that the user has just moved.
    fn settle(&mut self) {
        for (key, percent) in std::mem::take(&mut self.wanted) {
            if let Some(id) = self.device(&key).map(|d| d.id.clone()) {
                self.sys.set_volume(&id, percent);
                self.volumes.insert(key, (percent, false));
                self.measured = Some(self.now);
            }
        }
        self.moved.take_if(|t| self.now.saturating_sub(*t) >= 120);
    }

    pub fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Devices => self.looked = None,
            Cmd::Watch(on) => {
                self.watched = on;
                self.measured = None;
            }
            Cmd::Language(lang) => {
                self.prefs.lang = Some(lang);
                self.touch();
            }
            Cmd::Volume(key, percent) => {
                self.wanted.insert(key, percent.min(100));
            }
            Cmd::Unmute(key) => {
                if let Some(id) = self.device(&key).map(|d| d.id.clone()) {
                    self.sys.unmute(&id);
                    // Without this the next complaint would be that it is at zero.
                    if self.sys.volume(&id).is_some_and(|(v, _)| v == 0) {
                        self.sys.set_volume(&id, 20);
                    }
                    self.measured = None;
                }
            }
            Cmd::Delay(page, key, ms) => {
                let known = self.prefs.devices.entry(key).or_default();
                let delay = if page == Job::Film {
                    &mut known.side
                } else {
                    &mut known.delay
                };
                *delay = ms.min(MAX_DELAY);
                self.moved = Some(self.now);
                self.touch();
            }
            Cmd::Stop => self.end(Some(Notice::Stopped)),
            Cmd::Start(Job::Share) => self.share(),
            Cmd::Start(Job::Film) => self.film(),
            Cmd::Start(Job::None) => (),
            Cmd::Toggle(key) => {
                self.notice = None;
                if self.job() == Job::Share {
                    self.change(&key);
                } else {
                    let main = self.home().map(|d| d.key.clone());
                    self.choice.toggle(&key, &self.devices, main.as_deref());
                }
            }
            Cmd::Seat(spot, key) => {
                self.seats.put(spot, key);
                self.seated();
            }
            Cmd::Swap(a, b) => {
                self.seats.swap(a, b);
                self.seated();
            }
        }
    }
    fn members(&self) -> Vec<String> {
        let main = self.home().map(|d| d.key.as_str());
        self.choice.picked(&self.devices, main)
    }
    fn share(&mut self) {
        let members = self.members();
        if members.len() < 2 {
            return;
        }
        self.begin(Job::Share, members, Director::default());
        self.keep();
    }
    fn film(&mut self) {
        let Some(center) = self.seats.center.clone() else {
            return;
        };
        let sides = self.sides();
        if self.device(&center).is_none() || !sides.iter().any(|k| self.device(k).is_some()) {
            return;
        }
        self.begin(Job::Film, sides, Director::film(center));
        self.prefs.seats = Some(self.seats.clone());
        self.touch();
    }
    fn sides(&self) -> Vec<String> {
        [&self.seats.left, &self.seats.right]
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    }
    fn begin(&mut self, job: Job, members: Vec<String>, director: Director) {
        self.end(None);
        self.number += 1;
        let mut text = format!("{job:?} on:");
        for key in director.center.iter().chain(&members) {
            let _ = write!(text, " {}", self.tag(key));
            let id = self.device(key).map(|d| d.id.clone());
            text += &match id.and_then(|id| self.sys.volume(&id)) {
                Some((v, muted)) => format!(" at {v}%{}", if muted { " muted" } else { "" }),
                None => " away".into(),
            };
        }
        self.sys.note(&text);
        self.session = Some(Session {
            job,
            members,
            director,
            line: Arc::default(),
            tap: None,
            voices: Vec::new(),
            begun: self.now,
            heard: self.now,
            calm: self.now,
            wide: self.now,
            any: false,
        });
    }
    // Remembers who belongs together, for the next time.
    fn keep(&mut self) {
        let Some(s) = &self.session else { return };
        for key in &s.members {
            self.choice.mark(key, true);
        }
        self.prefs.shared = s.members.iter().cloned().collect();
        self.touch();
    }
    fn end(&mut self, notice: Option<Notice>) {
        self.notice = notice;
        let Some(s) = self.session.take() else { return };
        let seconds = self.now.saturating_sub(s.begun) / 1000;
        let mut text = format!("{:?} off after {seconds} s, sound {}", s.job, s.any);
        for v in &s.voices {
            let k = &v.knob;
            let _ = write!(
                text,
                ", {} gaps {} relocks {} cushion {} drift {}",
                self.tag(&v.key),
                k.underruns.load(Relaxed),
                k.resyncs.load(Relaxed),
                k.cushion.load(Relaxed),
                k.drift.load(Relaxed)
            );
        }
        self.sys.note(&text);
        self.looked = None;
    }
    // A click on a device while the music is shared.
    fn change(&mut self, key: &str) {
        let Some(s) = &mut self.session else { return };
        let leads = s
            .tap
            .as_ref()
            .and_then(|t| owner(&self.known, &t.id))
            .is_some_and(|d| d.key == key);
        let member = s.members.iter().any(|k| k == key);
        self.choice.mark(key, !member && !leads);
        if !member && !leads {
            s.members.push(key.to_owned());
            self.keep();
            return;
        }
        s.members.retain(|k| k != key);
        if s.members.len() < 2 {
            // What is left goes on alone. If the user has just taken out the device that
            // Windows plays to, Windows has to change over first.
            let left = s.members.first().cloned();
            let away = self.home().is_none_or(|d| d.key == key);
            if let Some(id) = left.and_then(|k| self.device(&k).map(|d| d.id.clone())) {
                if away {
                    self.ask(&id);
                }
            }
            self.end(Some(Notice::Alone));
        } else {
            if leads {
                s.director.restart();
            }
            self.keep();
        }
    }
    fn seated(&mut self) {
        self.notice = None;
        self.prefs.seats = Some(self.seats.clone());
        for key in Spot::ALL.into_iter().filter_map(|s| self.seats.at(s)) {
            if let Some(d) = self.known.iter().find(|d| d.key == key) {
                let known = self.prefs.devices.entry(key.to_owned()).or_default();
                known.name.clone_from(&d.name);
            }
        }
        self.touch();
        let sides = self.sides();
        let Some(s) = self.session.as_mut().filter(|s| s.job == Job::Film) else {
            return;
        };
        for v in &s.voices {
            if let (Some(lane), Some(n)) = (&v.lane, self.seats.find(&v.key).and_then(Spot::lane)) {
                lane.store(n, Relaxed);
            }
        }
        s.members = sides;
        if s.director.center != self.seats.center {
            s.director.center.clone_from(&self.seats.center);
            s.director.restart();
        }
        if self.seats.center.is_none() || s.members.is_empty() {
            self.end(Some(Notice::Stopped));
        }
    }

    fn ask(&mut self, id: &str) {
        self.greet(id);
        let tag = self.tag_of(id);
        let text = match self.sys.set_main(id) {
            Ok(()) => format!("main to {tag}"),
            Err(code) => format!("main to {tag} refused {code:#010x}"),
        };
        self.sys.note(&text);
        self.main = self.sys.main();
    }
    // A device that this app has never used may still be at full volume.
    fn greet(&mut self, id: &str) {
        let Some(d) = owner(&self.devices, id).cloned() else {
            return;
        };
        if !self.prefs.devices.contains_key(&d.key) {
            if self.sys.volume(id).is_some_and(|(v, _)| v > GENTLE) {
                self.sys.set_volume(id, GENTLE);
            }
            self.measured = None;
        }
        self.meet(&d);
    }
    fn meet(&mut self, d: &Device) {
        let known = self.prefs.devices.entry(d.key.clone()).or_default();
        if known.name != d.name {
            known.name.clone_from(&d.name);
            self.touch();
        }
    }
    fn run(&mut self) {
        let early = self.early();
        let Some(s) = &mut self.session else { return };
        let now = self.now;
        let mut news = Vec::new();
        if let Some(t) = &mut s.tap {
            news.extend(t.told.news(&t.stream.0).map(|n| (t.id.clone(), n)));
        }
        for v in &mut s.voices {
            news.extend(v.told.news(&v.stream.0).map(|n| (v.id.clone(), n)));
        }
        let level = s.tap.as_ref().map_or(0., |t| t.stream.0.meter.level());
        if level > QUIET {
            if let Some(t) = s.tap.as_ref().filter(|_| !s.any) {
                news.push((t.id.clone(), format!("has sound {level:.3}")));
            }
            s.heard = now;
            s.any = true;
        }
        let listening = |t: &Tap| t.stream.0.open.load(Acquire);
        if level > QUIET || !s.tap.as_ref().is_some_and(listening) {
            s.calm = now;
        }
        if s.voices.iter().any(|v| v.stream.0.meter.level() > QUIET) || level <= QUIET {
            s.wide = now;
        }
        if now.saturating_sub(s.heard) >= NAP_MS {
            return self.end(Some(Notice::Nap));
        }
        let quiet = now.saturating_sub(s.calm) >= QUIET_MS;
        let mut sounding = Vec::new();
        if quiet && s.job == Job::Share {
            for d in self.devices.iter().filter(|d| s.lead() != Some(&d.id)) {
                if self.sys.peak(&d.id) > QUIET {
                    sounding.push(d.id.clone());
                }
            }
        }
        let plan = s.director.plan(&Scene {
            now,
            main: self.main.as_deref(),
            devices: &self.devices,
            members: &s.members,
            early: &early,
            quiet,
            sounding: &sounding,
        });
        for (id, text) in news {
            let line = format!("{} {text}", self.tag_of(&id));
            self.sys.note(&line);
        }
        self.follow(plan);
    }
    fn follow(&mut self, plan: Plan) {
        if let Some(id) = &plan.ask {
            self.ask(id);
        }
        let Some(mut s) = self.session.take() else {
            return;
        };
        if s.lead() != plan.lead.as_deref() {
            s.tap = None;
            if let Some(id) = plan.lead {
                self.sys.note(&format!("lead {}", self.tag_of(&id)));
                if let Some(d) = owner(&self.devices, &id).cloned() {
                    self.meet(&d);
                }
                let stream = self.sys.listen(&id, s.line.clone(), s.job == Job::Film);
                s.tap = Some(Tap {
                    id,
                    stream,
                    told: Told::default(),
                });
            } else {
                s.line.claim();
                self.sys.note("lead gone");
            }
        }
        s.voices
            .retain(|v| plan.copies.iter().any(|(_, id)| *id == v.id));
        for (key, id) in plan.copies {
            if s.voices.iter().any(|v| v.id == id) {
                continue;
            }
            self.greet(&id);
            let knob = Arc::new(Controls::new(self.wait(&s, &key)));
            let lane = (s.job == Job::Film).then(|| {
                let lane = self.seats.find(&key).and_then(Spot::lane);
                Arc::new(AtomicU32::new(lane.unwrap_or(0)))
            });
            let feed = Feed {
                line: s.line.clone(),
                knob: knob.clone(),
                lane: lane.clone(),
                number: self.number,
                halt: self.halt.clone(),
            };
            self.sys.note(&format!("copy {}", self.tag(&key)));
            let stream = self.sys.speak(&id, feed);
            s.voices.push(Voice {
                key,
                id,
                stream,
                told: Told::default(),
                knob,
                lane,
            });
        }
        // While a slider moves nothing is cut, only the last value counts.
        if self.moved.is_none() {
            for v in &s.voices {
                v.knob.delay.store(self.wait(&s, &v.key), Relaxed);
            }
        }
        self.session = Some(s);
        if let Some(key) = plan.join {
            if let Some(s) = &mut self.session {
                s.members.push(key);
            }
            self.keep();
        }
    }
    fn delay(&self, key: &str, film: bool) -> u32 {
        let known = self.prefs.devices.get(key);
        known.map_or(0, |k| if film { k.side } else { k.delay })
    }
    // Shared music: only the differences between the devices count, so the one with the
    // smallest delay does not wait at all.
    fn least(&self, s: &Session) -> u32 {
        let here = s.members.iter().filter(|k| self.device(k).is_some());
        here.map(|k| self.delay(k, false)).min().unwrap_or(0)
    }
    fn wait(&self, s: &Session, key: &str) -> u32 {
        if s.job == Job::Film {
            self.delay(key, true)
        } else {
            self.delay(key, false).saturating_sub(self.least(s))
        }
    }
    fn early(&self) -> Vec<String> {
        let Some(s) = &self.session else {
            return Vec::new();
        };
        let least = self.least(s);
        let here = s.members.iter().filter(|k| self.device(k).is_some());
        here.filter(|k| self.moved.is_some() || self.delay(k, false) == least)
            .cloned()
            .collect()
    }

    pub fn view(&mut self) -> View {
        let home = self.home().cloned();
        let job = self.job();
        let sharing = job == Job::Share;
        let picked = self.members();
        let mut keys: Vec<String> = self.devices.iter().map(|d| d.key.clone()).collect();
        if let Some(s) = self.session.as_ref().filter(|_| sharing) {
            let away = s.members.iter().filter(|k| self.device(k).is_none());
            keys.extend(away.cloned());
        }
        let mut rows = Vec::new();
        for key in keys {
            let mut row = self.row(&key, sharing);
            let member = match &self.session {
                Some(s) if sharing => s.members.contains(&key),
                _ => picked.contains(&key),
            };
            row.ticked = member || sharing && row.state != State::Idle;
            row.delay = member.then(|| self.delay(&key, false));
            rows.push(row);
        }
        let filming = job == Job::Film;
        let spots = Spot::ALL.map(|spot| {
            let key = self.seats.at(spot)?.to_owned();
            let mut row = self.row(&key, filming);
            row.delay = spot.lane().map(|_| self.delay(&key, true));
            Some(row)
        });
        let heard = |t: u64| self.now.saturating_sub(t) < QUIET_MS;
        let s = self.session.as_ref();
        View {
            lang: self.lang(),
            ready: self.ready,
            job,
            number: self.number,
            sound: s.is_some_and(|s| s.any && heard(s.heard)),
            wide: s.is_some_and(|s| self.now.saturating_sub(s.wide) < 10_000),
            barred: s
                .and_then(|s| s.tap.as_ref())
                .is_some_and(|t| t.stream.0.barred()),
            main: home.map(|d| words::name(self.lang(), &d.name)),
            rows,
            spots,
            notice: self.notice,
        }
    }
    // One device as it is now. Its part in the session only counts on the page of that
    // session.
    fn row(&mut self, key: &str, active: bool) -> Row {
        let here = self.device(key).cloned();
        let main = here
            .as_ref()
            .zip(self.home())
            .is_some_and(|(a, b)| a.key == b.key);
        let saved = self.prefs.devices.get(key).map(|k| k.name.clone());
        let old = here.as_ref().or(self.seen(key));
        let (name, kind, bluetooth) = match old {
            Some(d) => (d.name.clone(), d.kind, d.bluetooth),
            None => {
                let name = saved.filter(|n| !n.is_empty());
                (name.unwrap_or(NAMELESS.into()), Kind::Speaker, true)
            }
        };
        let volume = self.volumes.get(key).copied().filter(|_| here.is_some());
        let mut row = Row {
            key: key.to_owned(),
            name: words::name(self.lang(), &name),
            kind,
            bluetooth,
            main,
            ticked: false,
            state: State::Idle,
            level: 0.,
            volume: volume.map(|v| v.0),
            muted: volume.is_some_and(|v| v.1 || v.0 == 0),
            delay: None,
            sync: None,
        };
        let Some(d) = here else {
            row.state = State::Away;
            return row;
        };
        let session = self.session.as_ref().filter(|_| active);
        if let Some(s) = session {
            if let Some(tap) = s.tap.as_ref().filter(|t| d.owns(&t.id)) {
                row.state = state(&tap.stream.0);
                row.level = glow(tap.stream.0.meter.level());
            } else if let Some(v) = s.voice(key) {
                let (h, k) = (&v.stream.0, &v.knob);
                row.state = state(h);
                row.level = glow(h.meter.level());
                row.sync = Some(Sync {
                    error_us: k.error_us.load(Relaxed),
                    drift: k.drift.load(Relaxed),
                    gaps: k.underruns.load(Relaxed),
                    relocks: k.resyncs.load(Relaxed),
                    cushion: k.cushion.load(Relaxed),
                });
            }
        } else if main && self.watched {
            // Shows that Windows has sound there, before anything is started.
            row.level = glow(self.sys.peak(&d.id) * 0.5);
        }
        row
    }
}
impl<B: Backend> Drop for Desk<B> {
    fn drop(&mut self) {
        self.end(None);
        self.save();
    }
}
