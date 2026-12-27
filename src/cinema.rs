// Cinema mode. Windows plays the film on the center speaker. SyncBeat listens to
// that output and feeds one speaker on each side with only what belongs to the left
// or to the right, so speech stays under the screen. No Windows calls in this file.
use crate::{
    engine::{valid_rate, Frame},
    safety::Meter,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    f32::consts::TAU,
    sync::{atomic::Ordering::Relaxed, Arc},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Left,
    Center,
    Right,
}
impl Spot {
    pub const ALL: [Self; 3] = [Self::Left, Self::Center, Self::Right];
    // Channel of the side signal played at this position. The center has none.
    pub fn lane(self) -> Option<u32> {
        match self {
            Self::Left => Some(0),
            Self::Center => None,
            Self::Right => Some(1),
        }
    }
}

// Outline used in the room picture, and a rough guess of size for the first arrangement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Slab,
    Tube,
    Crate,
    Brick,
}
fn has_word(name: &str, words: &[&str]) -> bool {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .any(|w| !w.is_empty() && words.contains(&w))
}
pub fn shape(name: &str) -> Shape {
    let name = short(name);
    if has_word(name, &["flex", "soundlink", "soundbar", "bar", "beam"]) {
        Shape::Slab
    } else if has_word(
        name,
        &[
            "flip", "charge", "pulse", "xtreme", "boom", "megaboom", "tube",
        ],
    ) {
        Shape::Tube
    } else if has_word(name, &["go", "clip", "micro"]) {
        Shape::Brick
    } else {
        Shape::Crate
    }
}
// Windows calls a speaker "Headphones (JBL Flip 5)". The part in brackets is its own name.
pub fn short(name: &str) -> &str {
    match (name.find('('), name.rfind(')')) {
        (Some(a), Some(b)) if a > 0 && a + 1 < b && b + 1 == name.trim_end().len() => {
            name[a + 1..b].trim()
        }
        _ => name.trim(),
    }
}
// Headphones, and the low quality output for calls that a speaker with a microphone can have
// besides its real one. This only keeps them out of the first arrangement, the user can still
// pick them.
fn unfit(name: &str) -> bool {
    let name = short(name).to_lowercase().replace('-', " ");
    name.contains("hands free")
        || has_word(
            &name,
            &[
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
            ],
        )
}

pub struct Found<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub bluetooth: bool,
    pub main: bool, // the output that Windows plays to now
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seats {
    pub left: Option<String>,
    pub center: Option<String>,
    pub right: Option<String>,
}
impl Seats {
    pub fn at(&self, spot: Spot) -> Option<&str> {
        match spot {
            Spot::Left => &self.left,
            Spot::Center => &self.center,
            Spot::Right => &self.right,
        }
        .as_deref()
    }
    fn slot(&mut self, spot: Spot) -> &mut Option<String> {
        match spot {
            Spot::Left => &mut self.left,
            Spot::Center => &mut self.center,
            Spot::Right => &mut self.right,
        }
    }
    pub fn find(&self, id: &str) -> Option<Spot> {
        Spot::ALL.into_iter().find(|s| self.at(*s) == Some(id))
    }
    pub fn swap(&mut self, a: Spot, b: Spot) {
        if a == b {
            return;
        }
        let first = self.slot(a).take();
        let second = std::mem::replace(self.slot(b), first);
        *self.slot(a) = second;
    }
    // One speaker has one position. If it already has another, the two change places.
    pub fn put(&mut self, spot: Spot, id: Option<String>) {
        match id.as_deref().and_then(|x| self.find(x)) {
            Some(from) => self.swap(from, spot),
            None => *self.slot(spot) = id,
        }
    }
    // Fills empty positions only. A placed speaker keeps its position while it is off.
    pub fn fill(&mut self, found: &[Found]) {
        let speakers: Vec<_> = found
            .iter()
            .filter(|f| f.bluetooth && !unfit(f.name))
            .collect();
        if self.center.is_none() {
            let front = |f: &&Found| match shape(f.name) {
                Shape::Slab => 0,
                Shape::Crate => 1,
                Shape::Tube => 2,
                Shape::Brick => 3,
            };
            // With two speakers or fewer, the output already in use is the better center.
            let pick = if speakers.len() >= 3 {
                speakers
                    .iter()
                    .copied()
                    .filter(|f| self.find(f.id).is_none())
                    .min_by_key(|f| (front(f), !f.main))
            } else {
                found.iter().find(|f| f.main && self.find(f.id).is_none())
            };
            self.center = pick.map(|f| f.id.into());
        }
        let mut rest: Vec<_> = speakers
            .into_iter()
            .filter(|f| self.find(f.id).is_none())
            .collect();
        rest.sort_by_key(|f| match shape(f.name) {
            Shape::Tube => 0,
            Shape::Crate => 1,
            Shape::Slab => 2,
            Shape::Brick => 3,
        });
        let mut rest = rest.into_iter();
        for spot in [Spot::Left, Spot::Right] {
            if self.at(spot).is_none() {
                *self.slot(spot) = rest.next().map(|f| f.id.into());
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Speaker {
    pub name: String,
    pub volume: u32,
    pub delay: u32,
    // The user said this is a loudspeaker. Without it nothing here plays on the device.
    pub confirmed: bool,
}
impl Default for Speaker {
    fn default() -> Self {
        Self {
            name: String::new(),
            volume: 50,
            delay: 0,
            confirmed: false,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub seats: Option<Seats>,
    pub speakers: BTreeMap<String, Speaker>,
}

const EDGES: [f32; 4] = [250., 800., 2500., 7000.];
const BANDS: usize = EDGES.len() + 1;
const HOP: u32 = 32;

// How much of each channel makes up the sound both have in common. Least squares for
// left = common + own, right = common + own, where the own parts are unrelated.
// Shares are never negative and never remove more than the common sound itself.
fn shares(ll: f32, rr: f32, lr: f32) -> [f32; 2] {
    let common = lr.min(ll).min(rr);
    if common <= 1e-12 {
        return [0.; 2];
    }
    // Keeps the equations solvable for two identical channels.
    let bias = 1e-3 * (ll + rr);
    let (l2, r2) = (ll + bias, rr + bias);
    let (a, b) = if r2 <= lr {
        (0., common / r2)
    } else if l2 <= lr {
        (common / l2, 0.)
    } else {
        let det = l2 * r2 - lr * lr;
        (common * (r2 - lr) / det, common * (l2 - lr) / det)
    };
    // Slightly too much is better than speech that leaks to the sides.
    let scale = 1.15 / (1.15 * (a + b)).max(1.);
    [a * scale, b * scale]
}

// Two one-pole stages. The remainder after subtraction keeps the sum of bands exact.
#[derive(Clone, Copy, Default)]
struct Low {
    k: f32,
    state: [Frame; 2],
}
impl Low {
    fn new(hz: f32, rate: f32) -> Self {
        Self {
            k: 1. - (-TAU * hz.min(rate * 0.45) / rate).exp(),
            state: [[0.; 2]; 2],
        }
    }
    fn run(&mut self, x: Frame) -> Frame {
        let [first, second] = &mut self.state;
        for ch in 0..2 {
            first[ch] += self.k * (x[ch] - first[ch]);
            second[ch] += self.k * (first[ch] - second[ch]);
        }
        *second
    }
}
// Second-order high-pass. Small side speakers do not get bass, the center already has it.
#[derive(Clone, Copy)]
struct High {
    b: f32,
    a: [f32; 2],
    x: [Frame; 2],
    y: [Frame; 2],
}
impl High {
    fn new(hz: f32, rate: f32) -> Self {
        let w = TAU * hz / rate;
        let (sin, cos) = w.sin_cos();
        let alpha = sin * std::f32::consts::FRAC_1_SQRT_2;
        let a0 = 1. + alpha;
        Self {
            b: (1. + cos) * 0.5 / a0,
            a: [-2. * cos / a0, (1. - alpha) / a0],
            x: [[0.; 2]; 2],
            y: [[0.; 2]; 2],
        }
    }
    fn run(&mut self, x: Frame) -> Frame {
        let mut out = [0.; 2];
        for ch in 0..2 {
            out[ch] = self.b * (x[ch] - 2. * self.x[0][ch] + self.x[1][ch])
                - self.a[0] * self.y[0][ch]
                - self.a[1] * self.y[1][ch];
        }
        self.x = [x, self.x[0]];
        self.y = [out, self.y[0]];
        out
    }
}

#[derive(Clone, Copy, Default)]
struct Band {
    speed: f32,
    energy: [f32; 3], // left, right, product
    share: Frame,
    step: Frame,
}

// Left and right side signals from a stereo film, without added latency.
pub struct Split {
    low: [Low; BANDS - 1],
    band: [Band; BANDS],
    high: High,
    count: u32,
}
impl Split {
    pub fn new(rate: u32) -> Self {
        assert!(valid_rate(rate));
        let hz = rate as f32;
        let mut band = [Band::default(); BANDS];
        for (i, b) in band.iter_mut().enumerate() {
            // Short, so that a new syllable leaves the sides quickly.
            let seconds = if i == 0 { 0.06 } else { 0.02 };
            b.speed = 1. - (-1. / (seconds * hz)).exp();
        }
        Self {
            low: EDGES.map(|f| Low::new(f, hz)),
            band,
            high: High::new(120., hz),
            count: 0,
        }
    }
    pub fn process(&mut self, input: Frame) -> Frame {
        let mut rest = input.map(crate::engine::clean);
        let mut out = [0f32; 2];
        for i in 0..BANDS {
            let x = if i < self.low.len() {
                let low = self.low[i].run(rest);
                rest = [rest[0] - low[0], rest[1] - low[1]];
                low
            } else {
                rest
            };
            let b = &mut self.band[i];
            for (e, v) in b
                .energy
                .iter_mut()
                .zip([x[0] * x[0], x[1] * x[1], x[0] * x[1]])
            {
                *e += (v - *e) * b.speed;
            }
            for ch in 0..2 {
                b.share[ch] += b.step[ch];
            }
            let common = b.share[0] * x[0] + b.share[1] * x[1];
            out[0] += x[0] - common;
            out[1] += x[1] - common;
        }
        self.count += 1;
        if self.count >= HOP {
            self.count = 0;
            self.update();
        }
        self.high.run(out)
    }
    fn update(&mut self) {
        // Recursive filters fade into denormal numbers after silence. Those are very slow.
        let flush = |x: &mut f32| {
            if x.abs() < 1e-15 {
                *x = 0.;
            }
        };
        for b in &mut self.band {
            b.energy.iter_mut().for_each(flush);
            let goal = shares(b.energy[0], b.energy[1], b.energy[2]);
            for ch in 0..2 {
                b.step[ch] = (goal[ch] - b.share[ch]) / HOP as f32;
            }
        }
        for low in &mut self.low {
            low.state.iter_mut().flatten().for_each(flush);
        }
        self.high.y.iter_mut().flatten().for_each(flush);
    }
}

// Level of the last 100 ms, for the room picture and the log.
struct Loudness {
    meter: Arc<Meter>,
    window: u32,
    count: u32,
    energy: f64,
    peak: f32,
}
impl Loudness {
    fn new(rate: u32, meter: Arc<Meter>) -> Self {
        Self {
            meter,
            window: rate / 10,
            count: 0,
            energy: 0.,
            peak: 0.,
        }
    }
    fn add(&mut self, x: f32) {
        self.energy += f64::from(x) * f64::from(x);
        self.peak = self.peak.max(x.abs());
        self.count += 1;
        if self.count >= self.window {
            let rms = (self.energy / f64::from(self.count)).sqrt() as f32;
            self.meter.rms.store(rms.to_bits(), Relaxed);
            self.meter.max_rms.fetch_max(rms.to_bits(), Relaxed);
            self.meter.peak.store(self.peak.to_bits(), Relaxed);
            self.meter.windows.fetch_add(1, Relaxed);
            self.count = 0;
            self.energy = 0.;
        }
    }
}
// 0 for silence up to 1 for loud sound, even steps in decibels.
pub fn glow(rms_bits: u32) -> f32 {
    let rms = f32::from_bits(rms_bits);
    if rms > 0. {
        ((20. * rms.log10() + 54.) / 42.).clamp(0., 1.)
    } else {
        0.
    }
}

// The difference of two channels can be twice as large as either of them. Side signals are
// kept at half level until the last step, so nothing on the way can clip them.
pub const ROOM: f32 = 2.;

// What the capture callback does with each frame of the film.
pub struct Ear {
    split: Split,
    center: Loudness,
    sides: Loudness,
}
impl Ear {
    pub fn new(rate: u32, center: Arc<Meter>, sides: Arc<Meter>) -> Self {
        Self {
            split: Split::new(rate),
            center: Loudness::new(rate, center),
            sides: Loudness::new(rate, sides),
        }
    }
    pub fn hear(&mut self, frame: Frame) -> Frame {
        let out = self.split.process(frame);
        self.center.add(0.5 * (frame[0] + frame[1]));
        self.sides.add(out[0].abs().max(out[1].abs()));
        out.map(|x| x / ROOM)
    }
}

// Last step before a speaker across the room. It has none of the headphone limits,
// it only avoids sudden starts, sudden stops and digital clipping.
pub const CAP: f32 = 0.89;
pub struct Stage {
    level: Loudness,
    lane: f32,
    turn: f32,
    fade: f32,
    rise: f32,
    fall: f32,
    gain: f32,
    release: f32,
}
impl Stage {
    pub fn new(rate: u32, meter: Arc<Meter>, lane: u32) -> Self {
        assert!(valid_rate(rate));
        let hz = rate as f32;
        Self {
            level: Loudness::new(rate, meter),
            lane: lane.min(1) as f32,
            turn: 1. / (0.03 * hz),
            fade: 0.,
            rise: 1. / (0.4 * hz),
            fall: 1. / (0.02 * hz),
            gain: 1.,
            release: 1. - (-1. / (0.2 * hz)).exp(),
        }
    }
    pub fn process(&mut self, input: Frame, lane: u32, open: bool) -> f32 {
        self.lane += (lane.min(1) as f32 - self.lane).clamp(-self.turn, self.turn);
        self.fade = if open {
            (self.fade + self.rise).min(1.)
        } else {
            (self.fade - self.fall).max(0.)
        };
        let mut x = (input[0] + (input[1] - input[0]) * self.lane) * self.fade * ROOM;
        if !x.is_finite() {
            x = 0.;
        }
        self.gain += (1. - self.gain) * self.release;
        if x.abs() * self.gain > CAP {
            self.gain = CAP / x.abs();
            self.level.meter.limited.fetch_add(1, Relaxed);
        }
        let out = x * self.gain;
        self.level.add(out);
        out
    }
}

// The side speakers start with little buffer, because every millisecond is delay after
// the center. A speaker that keeps running dry gets more.
pub struct Cushion {
    pub ms: u32,
    seen: u32,
    since: u64,
}
impl Default for Cushion {
    fn default() -> Self {
        Self {
            ms: 30,
            seen: 0,
            since: 0,
        }
    }
}
impl Cushion {
    pub const MAX: u32 = 120;
    // True when the buffer has just been raised and the output must be reopened.
    pub fn grow(&mut self, underruns: u32, now_ms: u64) -> bool {
        if underruns.saturating_sub(self.seen) >= 3 {
            self.seen = underruns;
            self.since = now_ms;
            if self.ms < Self::MAX {
                self.ms = (self.ms + 20).min(Self::MAX);
                return true;
            }
        } else if now_ms.saturating_sub(self.since) >= 30_000 {
            self.seen = underruns;
            self.since = now_ms;
        }
        false
    }
}

// Three soft bells to find a speaker and to compare levels by ear. Every speaker gets
// the same sound.
pub const CHIME_SECS: f64 = 1.8;
pub fn chime(t: f64) -> f32 {
    if !(0.0..CHIME_SECS).contains(&t) {
        return 0.;
    }
    let mut y = 0.;
    for (start, hz) in [(0., 523.25), (0.26, 659.26), (0.52, 783.99)] {
        let t = t - start;
        if t > 0. {
            let turn = std::f64::consts::TAU * hz * t;
            let attack = 1. - (-t / 0.004).exp();
            y += attack
                * ((-t / 0.32).exp() * turn.sin() + 0.3 * (-t / 0.12).exp() * (2. * turn).sin());
        }
    }
    (0.16 * y * ((CHIME_SECS - t) / 0.2).min(1.)) as f32
}
