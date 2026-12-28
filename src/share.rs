// Which devices there are, which of them the user has chosen, and which one the others
// copy. Only decisions, no Windows calls in this file.
use std::collections::BTreeSet;

// One output as Windows lists it. A Bluetooth headset usually has two of them: one for
// music, and one for phone calls that sounds poor or stays silent with music.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub id: String,
    pub group: String, // container id, the same for all outputs of one physical device
    pub name: String,  // "JBL Go 4", "Realtek(R) Audio"
    pub label: String, // "Speakers", "Headphones", or the name of a monitor
    pub alias: String, // Bluetooth name, for outputs that carry the name of a driver
    pub bus: String,   // BTHENUM, HDAUDIO, USB
    pub form: u32,     // EndpointFormFactor
}
const HEADPHONES: u32 = 3;
const HEADSET: u32 = 5;
const DISPLAY: u32 = 9;
// Everything built into the PC shares this group, although it is not one device.
const COMPUTER: &str = "{00000000-0000-0000-ffff-ffffffffffff}";
// Names of devices whose own name would help nobody. words.rs says them in the language of
// the window.
pub const PC_SPEAKER: &str = "~pc";
pub const WIRED: &str = "~wired";
pub const NAMELESS: &str = "~nameless";

impl Output {
    fn wireless(&self) -> bool {
        let has = |s: &str| s.to_lowercase().contains("bluetooth");
        self.bus.to_uppercase().starts_with("BTH") || has(&self.name) || has(&self.bus)
    }
    fn grouped(&self) -> bool {
        !self.group.is_empty() && !self.group.eq_ignore_ascii_case(COMPUTER)
    }
    fn for_calls(&self) -> bool {
        let text = format!("{} {} {}", self.name, self.label, self.alias).to_lowercase();
        self.form == HEADSET || text.replace('-', " ").contains("hands free")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Headphones,
    Speaker,
    Computer, // the speaker of this PC
    Screen,
}
// One thing the user can see and touch, one row in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub key: String, // stays the same when the device comes back
    pub id: String,  // the output for music
    pub name: String,
    pub kind: Kind,
    pub bluetooth: bool,
    pub all: Vec<String>, // every output of this device
}
impl Device {
    pub fn owns(&self, id: &str) -> bool {
        self.all.iter().any(|x| x == id)
    }
}
pub fn owner<'a>(devices: &'a [Device], id: &str) -> Option<&'a Device> {
    devices.iter().find(|d| d.owns(id))
}

pub fn has_word(name: &str, words: &[&str]) -> bool {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .any(|w| !w.is_empty() && words.contains(&w))
}
// Windows calls many Bluetooth speakers headphones, so a known name wins.
fn wireless_kind(name: &str, form: u32) -> Kind {
    let worn = [
        "quietcomfort",
        "qc",
        "airpods",
        "buds",
        "earbuds",
        "headphone",
        "headphones",
        "headset",
        "earphones",
        "wh",
        "wf",
    ];
    let standing = [
        "flip",
        "charge",
        "pulse",
        "xtreme",
        "boom",
        "megaboom",
        "boombox",
        "partybox",
        "go",
        "clip",
        "flex",
        "soundlink",
        "soundbar",
        "speaker",
        "loa",
    ];
    if has_word(name, &worn) {
        Kind::Headphones
    } else if has_word(name, &standing) || !matches!(form, HEADPHONES | HEADSET) {
        Kind::Speaker
    } else {
        Kind::Headphones
    }
}
fn bare(name: &str) -> &str {
    let mut name = name.trim();
    for tail in [" ag audio", " hands-free", " stereo"] {
        if let Some(at) = name.len().checked_sub(tail.len()) {
            if name.is_char_boundary(at) && name[at..].eq_ignore_ascii_case(tail) {
                name = name[..at].trim_end();
            }
        }
    }
    name
}
fn describe(o: &Output, wireless: bool) -> (String, Kind) {
    let (name, kind) = if wireless {
        let driver = o.name.to_lowercase().contains("bluetooth");
        let name = if driver && !o.alias.is_empty() {
            &o.alias
        } else {
            &o.name
        };
        let name = bare(name);
        (name.to_owned(), wireless_kind(name, o.form))
    } else {
        // Windows numbers equal adapters, "2- USB Audio Device".
        let digits = o.name.trim_start_matches(|c: char| c.is_ascii_digit());
        let name = digits.strip_prefix("- ").unwrap_or(&o.name).trim();
        let built_in = !o.grouped() && !matches!(o.bus.as_str(), "USB" | "ROOT" | "SWD");
        let worn = matches!(o.form, HEADPHONES | HEADSET);
        match o.form {
            DISPLAY => (o.label.trim().to_owned(), Kind::Screen),
            1 if built_in => (PC_SPEAKER.into(), Kind::Computer),
            _ if built_in && worn => (WIRED.into(), Kind::Headphones),
            _ if o.bus == "USB" && !name.is_empty() => (
                name.to_owned(),
                if worn {
                    Kind::Headphones
                } else {
                    Kind::Speaker
                },
            ),
            _ if o.label.is_empty() || o.label == name => (name.to_owned(), Kind::Speaker),
            _ => (format!("{} ({name})", o.label.trim()), Kind::Speaker),
        }
    };
    if name.is_empty() {
        (NAMELESS.into(), kind)
    } else {
        (name, kind)
    }
}

// One entry for each physical device, Bluetooth first, always in the same order.
pub fn devices(outputs: &[Output]) -> Vec<Device> {
    let wireless: BTreeSet<&str> = outputs
        .iter()
        .filter(|o| o.wireless() && o.grouped())
        .map(|o| o.group.as_str())
        .collect();
    let mut list: Vec<Device> = Vec::new();
    for o in outputs {
        let together = wireless.contains(o.group.as_str());
        if together && list.iter().any(|d| d.key == o.group) {
            continue;
        }
        let mut all: Vec<&Output> = vec![o];
        if together {
            all = outputs.iter().filter(|x| x.group == o.group).collect();
            // The one for music first.
            all.sort_by_key(|x| {
                let native = x.bus.to_uppercase().starts_with("BTH");
                (x.for_calls(), !native, x.id.clone())
            });
        }
        let best = all[0];
        let bluetooth = together || o.wireless();
        let (name, kind) = describe(best, bluetooth);
        list.push(Device {
            key: if together { &o.group } else { &o.id }.clone(),
            id: best.id.clone(),
            name,
            kind,
            bluetooth,
            all: all.iter().map(|x| x.id.clone()).collect(),
        });
    }
    list.sort_by_key(|d| {
        let rank = match d.kind {
            _ if d.bluetooth => 0,
            Kind::Headphones => 1,
            Kind::Computer => 2,
            Kind::Speaker => 3,
            Kind::Screen => 4,
        };
        (rank, d.name.to_lowercase(), d.key.clone())
    });
    for i in (0..list.len()).rev() {
        let same = list[..i].iter().filter(|d| d.name == list[i].name).count();
        if same > 0 {
            list[i].name = format!("{} ({})", list[i].name, same + 1);
        }
    }
    list
}

// The check marks. The output that Windows plays to is always chosen, two Bluetooth devices
// are chosen together, and a device that was shared last time is chosen again. Whatever the
// user has clicked stays as it is.
#[derive(Default)]
pub struct Choice {
    on: BTreeSet<String>,
    off: BTreeSet<String>,
    last: BTreeSet<String>,
    touched: bool,
}
impl Choice {
    pub fn new(last: BTreeSet<String>) -> Self {
        Self {
            last,
            ..Default::default()
        }
    }
    // Call this whenever devices or the main output have changed.
    pub fn meet(&mut self, devices: &[Device], main: Option<&str>) {
        if !self.touched {
            let wireless: Vec<_> = devices.iter().filter(|d| d.bluetooth).collect();
            let old = |d: &Device| self.last.contains(&d.key);
            let complete = !self.last.is_empty()
                && self
                    .last
                    .iter()
                    .all(|k| devices.iter().any(|d| d.key == *k));
            let new: Vec<_> =
                if complete && (wireless.len() != 2 || wireless.iter().all(|d| old(d))) {
                    devices.iter().filter(|d| old(d)).collect()
                } else if wireless.len() == 2 {
                    wireless
                } else {
                    wireless.into_iter().filter(|d| old(d)).collect()
                };
            let new = new.into_iter().filter(|d| !self.off.contains(&d.key));
            self.on.extend(new.map(|d| d.key.clone()));
        }
        let main = devices.iter().find(|d| Some(d.key.as_str()) == main);
        if let Some(d) = main.filter(|d| d.bluetooth && !self.off.contains(&d.key)) {
            self.on.insert(d.key.clone());
        }
    }
    // Keys in the order of the list.
    pub fn picked(&self, devices: &[Device], main: Option<&str>) -> Vec<String> {
        let count = devices.iter().filter(|d| self.on.contains(&d.key)).count();
        devices
            .iter()
            .filter(|d| {
                self.on.contains(&d.key)
                    // The PC speaker only counts while there is nothing better.
                    || count < 2 && main == Some(&d.key) && !self.off.contains(&d.key)
            })
            .map(|d| d.key.clone())
            .collect()
    }
    pub fn toggle(&mut self, key: &str, devices: &[Device], main: Option<&str>) {
        let shown = self.picked(devices, main);
        let on = !shown.iter().any(|k| k == key);
        self.touched = true;
        self.on.extend(shown);
        self.mark(key, on);
    }
    pub fn mark(&mut self, key: &str, on: bool) {
        let (to, from) = if on {
            (&mut self.on, &mut self.off)
        } else {
            (&mut self.off, &mut self.on)
        };
        from.remove(key);
        to.insert(key.to_owned());
    }
}

// Windows passes through other outputs for a moment while a device connects or goes.
const HOLD_MS: u64 = 1200;
const HAND_MS: u64 = 300;
const ASK_MS: u64 = 5000;
const FOLLOW_MS: u64 = 500;

pub struct Scene<'a> {
    pub now: u64,
    pub main: Option<&'a str>,  // output that Windows plays to
    pub devices: &'a [Device],  // connected now
    pub members: &'a [String],  // keys that shall sound
    pub early: &'a [String],    // those of them that are here and shall wait for nobody
    pub quiet: bool,            // nothing has come from the lead for a while
    pub sounding: &'a [String], // other outputs with sound, only looked at when quiet
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub ask: Option<String>,           // output that Windows shall play to
    pub lead: Option<String>,          // output to listen to
    pub copies: Vec<(String, String)>, // key and output of each device that gets a copy
    pub join: Option<String>,          // device that belongs to the others from now on
}
// Decides who leads. Windows plays to the lead by itself, all others get a copy of it, so
// a fault here can never silence everything.
#[derive(Default)]
pub struct Director {
    pub center: Option<String>, // film mode: this device leads, whatever Windows does
    lead: Option<String>,
    main: Option<String>,
    moved: u64,
    settled: bool,
    asked: Option<(String, u64)>,
    asks: Vec<u64>,        // when Windows was asked in the last ten minutes
    tried: Option<String>, // asked for because of the delays, since the main output changed
    follow: Option<(String, u64)>,
    greeted: bool, // film mode: Windows has been asked since the center came
}
impl Director {
    pub fn film(center: String) -> Self {
        Self {
            center: Some(center),
            ..Default::default()
        }
    }
    // The user has taken the lead out, or has put another speaker in the center.
    pub fn restart(&mut self) {
        *self = Self {
            center: self.center.take(),
            ..Default::default()
        };
    }
    pub fn plan(&mut self, s: &Scene) -> Plan {
        if self.main.as_deref() != s.main {
            self.main = s.main.map(str::to_owned);
            self.moved = s.now;
            self.settled = false;
            self.tried = None;
        }
        if self
            .asked
            .as_ref()
            .is_some_and(|(id, _)| Some(id.as_str()) == s.main)
        {
            self.asked = None; // done
        }
        let mut plan = Plan::default();
        if self.center.is_some() {
            self.keep_center(s, &mut plan);
        } else {
            self.follow_windows(s, &mut plan);
        }
        plan.lead.clone_from(&self.lead);
        if let Some(lead) = &self.lead {
            // Never a second time to the lead, not even through its other output.
            let join = plan.join.as_ref();
            plan.copies = s
                .devices
                .iter()
                .filter(|d| (s.members.contains(&d.key) || join == Some(&d.key)) && !d.owns(lead))
                .map(|d| (d.key.clone(), d.id.clone()))
                .collect();
        }
        plan
    }
    fn asked_lately(&self, id: &str, now: u64) -> bool {
        self.asked
            .as_ref()
            .is_some_and(|(old, t)| old == id && now.saturating_sub(*t) < ASK_MS)
    }
    fn ask(&mut self, id: &str, s: &Scene, plan: &mut Plan) {
        plan.ask = Some(id.to_owned());
        self.asked = Some((id.to_owned(), s.now));
        self.asks.push(s.now);
        self.moved = s.now;
    }
    // Another program may want another output. After a few times it gets its way, or the
    // music would jump back and forth for ever.
    fn patient(&mut self, now: u64) -> bool {
        self.asks.retain(|t| now.saturating_sub(*t) < 600_000);
        self.asks.len() < 6
    }
    fn give(&mut self, d: &Device, s: &Scene, plan: &mut Plan) {
        self.follow = None;
        if s.main == Some(&d.id) || self.asked_lately(&d.id, s.now) {
            // Asking again does not help. Take what Windows really plays to.
            self.lead = Some(s.main.filter(|m| d.owns(m)).unwrap_or(&d.id).to_owned());
            self.settled = true;
        } else {
            self.lead = Some(d.id.clone());
            self.settled = false;
            self.ask(&d.id, s, plan);
        }
    }
    fn follow_windows(&mut self, s: &Scene, plan: &mut Plan) {
        let ours = |d: &Device| s.members.contains(&d.key);
        let early = |d: &&Device| s.early.contains(&d.key);
        let home = s.main.and_then(|id| owner(s.devices, id));
        let there = |id: &String| owner(s.devices, id).is_some();
        if !self.lead.as_ref().is_some_and(there) {
            // At the start, or the lead is gone. Another of ours takes over at once,
            // before the PC speaker starts to play what was in the headphones.
            self.lead = None;
            let next = home.filter(early).or_else(|| s.devices.iter().find(early));
            if let Some(d) = next {
                self.give(d, s, plan);
            }
            return;
        }
        if s.main.is_none() || s.main == self.lead.as_deref() {
            self.settled = true;
        }
        if !self.settled {
            // Windows has moved, or has not done what it was asked for.
            let Some(d) = home else { return };
            let wait = if ours(d) { HAND_MS } else { HOLD_MS };
            if s.now.saturating_sub(self.moved) < wait {
                return;
            }
            if ours(d) {
                self.give(d, s, plan);
            } else {
                self.lead = s.main.map(str::to_owned);
                self.settled = true;
                self.follow = None;
                // Headphones that have just been switched on. A PC speaker does not join,
                // it would go on playing when Windows returns to the headphones.
                plan.join = d.bluetooth.then(|| d.key.clone());
            }
            return;
        }
        // Only a copy can wait. If the lead shall play later than another of ours, that one
        // has to lead.
        let lead = self.lead.as_ref().and_then(|id| owner(s.devices, id));
        if lead.is_some_and(|d| ours(d) && !early(&d)) {
            let next = s.devices.iter().find(early).map(|d| &d.id);
            if let Some(id) = next.filter(|id| self.tried.as_ref() != Some(id)) {
                self.tried = Some(id.clone());
                if s.main != Some(id) && self.patient(s.now) {
                    return self.ask(id, s, plan);
                }
            }
        }
        // An app can have an output of its own. Then the sound is somewhere else.
        match s.sounding {
            [id] if s.quiet && there(id) && self.lead.as_ref() != Some(id) => {
                match self.follow.take() {
                    Some((old, since)) if old == *id => {
                        if s.now.saturating_sub(since) >= FOLLOW_MS {
                            self.lead = Some(old);
                        } else {
                            self.follow = Some((old, since));
                        }
                    }
                    _ => self.follow = Some((id.clone(), s.now)),
                }
            }
            _ => self.follow = None,
        }
    }
    fn keep_center(&mut self, s: &Scene, plan: &mut Plan) {
        let center = self.center.as_deref();
        let Some(c) = s.devices.iter().find(|d| Some(d.key.as_str()) == center) else {
            self.lead = None;
            self.greeted = false;
            return;
        };
        self.lead = Some(c.id.clone());
        if s.main == Some(&c.id) {
            self.greeted = true;
            return;
        }
        // Windows likes to move to a speaker that has just connected. The center gets the
        // film back, unless the user has chosen an output that is not in the room.
        let home = s.main.and_then(|id| owner(s.devices, id));
        let astray = home.is_none_or(|d| d.key == c.key || s.members.contains(&d.key));
        let calm = s.now.saturating_sub(self.moved) >= HAND_MS;
        if (!self.greeted || astray && calm)
            && !self.asked_lately(&c.id, s.now)
            && self.patient(s.now)
        {
            self.greeted = true;
            self.ask(&c.id, s, plan);
        }
    }
}
