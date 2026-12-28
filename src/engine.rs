// One stereo history per source, one independent playhead per output.
// The single writer publishes complete blocks. Slow readers seek to the clock,
// never hold up capture and never drain stale audio after a disconnect.
use std::sync::{
    atomic::{
        AtomicBool, AtomicI32, AtomicU32, AtomicU64,
        Ordering::{Acquire, Relaxed, Release},
    },
    Arc, Mutex, MutexGuard, PoisonError,
};

pub type Frame = [f32; 2];
pub const MAX_DELAY: u32 = 600;
const PHASES: usize = 512;
pub fn valid_rate(rate: u32) -> bool {
    (8000..=192000).contains(&rate)
}
pub fn clean(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-1., 1.)
    } else {
        0.
    }
}

pub struct Timeline {
    pub rate: u32,
    data: Box<[AtomicU64]>,
    end: AtomicU64,
}
impl Timeline {
    pub fn new(rate: u32) -> Self {
        assert!(valid_rate(rate));
        let len = (rate as usize * 2).next_power_of_two();
        Self {
            rate,
            data: (0..len).map(|_| AtomicU64::new(0)).collect(),
            end: AtomicU64::new(0),
        }
    }
    pub fn head(&self) -> u64 {
        self.end.load(Acquire)
    }
    pub fn write(&self, frames: impl Iterator<Item = Frame>) {
        let mut i = self.head();
        for [l, r] in frames {
            let pair = (l.to_bits() as u64) | ((r.to_bits() as u64) << 32);
            self.data[i as usize & (self.data.len() - 1)].store(pair, Relaxed);
            i += 1;
        }
        self.end.store(i, Release);
    }
    fn get(&self, i: i64) -> Frame {
        if i < 0 {
            return [0.; 2];
        }
        let a = self.data[i as usize & (self.data.len() - 1)].load(Relaxed);
        [f32::from_bits(a as u32), f32::from_bits((a >> 32) as u32)]
    }
}

// The history that everybody plays now. Another source brings another one, and the
// outputs change over without being opened again.
#[derive(Default)]
pub struct Line {
    turn: AtomicU32,
    now: Mutex<(u32, Option<Arc<Timeline>>)>,
}
impl Line {
    fn lock(&self) -> MutexGuard<'_, (u32, Option<Arc<Timeline>>)> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
    // For the next source. The one before it can no longer put anything here.
    pub fn claim(&self) -> u32 {
        let mut now = self.lock();
        *now = (now.0 + 1, None);
        self.turn.fetch_add(1, Release);
        now.0
    }
    pub fn set(&self, ticket: u32, line: Option<Arc<Timeline>>) {
        let mut now = self.lock();
        if now.0 == ticket {
            now.1 = line;
            self.turn.fetch_add(1, Release);
        }
    }
    pub fn turn(&self) -> u32 {
        self.turn.load(Acquire)
    }
    pub fn get(&self) -> Option<Arc<Timeline>> {
        self.lock().1.clone()
    }
}

pub struct Controls {
    pub delay: AtomicU32,   // milliseconds the user has added
    pub cushion: AtomicU32, // milliseconds kept in reserve
    pub drift: AtomicI32,
    pub error_us: AtomicI32,
    pub underruns: AtomicU32,
    pub resyncs: AtomicU32,
}
impl Controls {
    pub fn new(delay: u32) -> Self {
        Self {
            delay: AtomicU32::new(delay.min(MAX_DELAY)),
            cushion: AtomicU32::new(Cushion::START),
            drift: AtomicI32::new(0),
            error_us: AtomicI32::new(0),
            underruns: AtomicU32::new(0),
            resyncs: AtomicU32::new(0),
        }
    }
}

// Copies start with little in reserve, because every millisecond is delay after the
// first device. One that runs dry gets more while it is still silent, so nobody hears a
// second break. A single gap much later has another cause and changes nothing.
#[derive(Default)]
pub struct Cushion {
    last: Option<(u32, u64)>, // gaps so far, and when the latest came
}
impl Cushion {
    pub const START: u32 = 30;
    pub const MAX: u32 = 150;
    pub fn check(&mut self, knob: &Controls, now_ms: u64) {
        let gaps = knob.underruns.load(Relaxed);
        let (seen, since) = *self.last.get_or_insert((gaps, now_ms));
        if gaps == seen {
            return;
        }
        self.last = Some((gaps, now_ms));
        if now_ms.saturating_sub(since) < 60_000 {
            let ms = knob.cushion.load(Relaxed);
            knob.cushion.store((ms + 20).min(Self::MAX), Relaxed);
        }
    }
}

// Windowed sinc with ratio-dependent low-pass cutoff. Computed before it is needed.
struct Filter {
    taps: usize,
    weights: Vec<f32>,
}
impl Filter {
    fn new(ratio: f64) -> Self {
        let taps = (20.0 * ratio.max(1.0)).ceil().min(160.) as usize * 2;
        let mut weights = Vec::with_capacity(taps * (PHASES + 1));
        let cutoff = 0.94 / ratio.max(1.);
        for p in 0..=PHASES {
            let mut sum = 0.;
            for t in 0..taps {
                let x = t as f64 - (taps / 2 - 1) as f64 - p as f64 / PHASES as f64;
                let a = std::f64::consts::PI * x;
                let sinc = if a.abs() < 1e-12 {
                    cutoff
                } else {
                    (a * cutoff).sin() / a
                };
                let b = a * 2. / taps as f64;
                let w = sinc * (0.42 + 0.5 * b.cos() + 0.08 * (2. * b).cos());
                weights.push(w as f32);
                sum += w;
            }
            for w in &mut weights[p * taps..] {
                *w /= sum as f32;
            }
        }
        Self { taps, weights }
    }
    fn at(&self, src: &Timeline, pos: f64) -> Frame {
        let i = pos.floor();
        let phase = ((pos - i) * PHASES as f64 + 0.5) as usize;
        let first = i as i64 + 1 - (self.taps / 2) as i64;
        let mut lr = [0f32; 2];
        for (t, &w) in self.weights[phase * self.taps..][..self.taps]
            .iter()
            .enumerate()
        {
            let [l, r] = src.get(first + t as i64);
            lr[0] += l * w;
            lr[1] += r * w;
        }
        lr
    }
}

pub struct Player {
    src: Arc<Timeline>,
    knob: Arc<Controls>,
    filter: Filter,
    rate: f64,
    delay: u32,
    cushion: u32,
    cursor: f64,
    locked: bool,
    gain: f32,
    smooth: f64,
    integral: f64,
    slip: f64,
    resume_at: Option<u64>,
    last_head: u64,
    last_change: f64,
}
impl Player {
    pub fn new(src: Arc<Timeline>, out: u32, knob: Arc<Controls>) -> Self {
        assert!(valid_rate(out));
        let filter = Filter::new(src.rate as f64 / out as f64);
        Self {
            src,
            knob,
            filter,
            rate: out as f64,
            delay: 0,
            cushion: 0,
            cursor: 0.,
            locked: false,
            gain: 0.,
            smooth: 0.,
            integral: 0.,
            slip: 0.,
            resume_at: None,
            last_head: 0,
            last_change: 0.,
        }
    }
    // Caller writes every output sample, including silence on startup and underrun.
    pub fn render(&mut self, now: f64, n: usize, mut emit: impl FnMut(usize, Frame)) {
        let head = self.src.head();
        let hz = self.src.rate as f64;
        let dt = n as f64 / self.rate;
        let add = self.knob.delay.load(Relaxed).min(MAX_DELAY);
        let cushion = self.knob.cushion.load(Relaxed).clamp(20, 200);
        let lag = (cushion as f64 * 0.001).max(dt * 1.5 + 0.008);
        let goal = head as f64 - hz * (lag + add as f64 * 0.001);
        if self.last_head != head {
            self.last_change = now;
            self.last_head = head;
        }
        let idle = now - self.last_change > 0.05;
        if let Some(old) = self.resume_at {
            if goal < old as f64 || head == old {
                for i in 0..n {
                    emit(i, [0.; 2]);
                }
                return;
            }
            self.resume_at = None;
        }
        let error = (self.cursor - goal) / hz;
        let moved = self.delay != add || self.cushion != cushion;
        // An uneven device swings by up to its reserve. Only more than that is a jump.
        if !self.locked || moved || (!idle && error.abs() > lag.max(0.065)) {
            if self.locked {
                self.knob.resyncs.fetch_add(1, Relaxed);
            }
            self.cursor = goal;
            self.delay = add;
            self.cushion = cushion;
            self.gain = 0.;
            self.smooth = 0.;
            self.integral = 0.;
            self.slip = 0.;
            self.locked = true;
        } else if !idle {
            // Smooth packet timing jitter, integrate sustained rate error. Positive slip
            // consumes source frames faster. Never chase short stalls by changing pitch.
            self.smooth += (error - self.smooth) * (1. - (-dt / 0.35).exp());
            self.integral = (self.integral - self.smooth * dt * 0.038).clamp(-0.0015, 0.0015);
            self.slip = (self.integral - 0.38 * self.smooth).clamp(-0.002, 0.002);
        }
        let step = hz / self.rate * (1. + self.slip);
        let ramp = (1. / (0.008 * self.rate)) as f32;
        let bound = head as f64 - self.filter.taps as f64 / 2.;
        let mut missed = false;
        for i in 0..n {
            let mut pair = [0.; 2];
            if self.cursor >= bound && self.cursor >= 0. {
                missed = true;
            } else if self.cursor >= 0. && !missed {
                self.gain = (self.gain + ramp).min(1.);
                pair = self.filter.at(&self.src, self.cursor).map(|v| {
                    if v.is_finite() {
                        (v * self.gain).clamp(-1., 1.)
                    } else {
                        0.
                    }
                });
            }
            self.cursor += step;
            emit(i, pair);
        }
        if missed {
            if !idle && head != 0 {
                self.knob.underruns.fetch_add(1, Relaxed);
            }
            self.locked = false;
            self.resume_at = Some(head);
        }
        self.knob
            .drift
            .store((self.slip * 1e6).round() as i32, Relaxed);
        self.knob
            .error_us
            .store((self.smooth * 1e6).round() as i32, Relaxed);
    }
}

// Level of the last 100 ms, for the window and the log.
#[derive(Default)]
pub struct Meter {
    pub rms: AtomicU32, // bits of an f32
    pub blocks: AtomicU64,
}
impl Meter {
    pub fn level(&self) -> f32 {
        f32::from_bits(self.rms.load(Relaxed))
    }
}
pub struct Loudness {
    meter: Arc<Meter>,
    window: u32,
    count: u32,
    energy: f64,
}
impl Loudness {
    pub fn new(rate: u32, meter: Arc<Meter>) -> Self {
        Self {
            meter,
            window: rate / 10,
            count: 0,
            energy: 0.,
        }
    }
    pub fn add(&mut self, x: f32) {
        self.energy += f64::from(x) * f64::from(x);
        self.count += 1;
        if self.count >= self.window {
            let rms = (self.energy / f64::from(self.count)).sqrt() as f32;
            self.meter.rms.store(rms.to_bits(), Relaxed);
            self.meter.blocks.fetch_add(1, Relaxed);
            self.count = 0;
            self.energy = 0.;
        }
    }
}

// Nobody gets a sudden start in the ear, and a stop does not click.
pub struct Fade {
    gain: f32,
    rise: f32,
    fall: f32,
}
impl Fade {
    pub const STOP_MS: u64 = 25;
    pub fn new(rate: u32) -> Self {
        assert!(valid_rate(rate));
        let hz = rate as f32;
        Self {
            gain: 0.,
            rise: 1. / (0.6 * hz),
            fall: 1. / (0.02 * hz),
        }
    }
    pub fn next(&mut self, open: bool) -> f32 {
        self.gain = if open {
            (self.gain + self.rise).min(1.)
        } else {
            (self.gain - self.fall).max(0.)
        };
        self.gain
    }
}

// How the thread of an output or of a capture is doing. Its owner can only stop it.
#[derive(Default)]
pub struct Health {
    pub stop: AtomicBool,
    pub open: AtomicBool,
    pub fails: AtomicU32,   // attempts that failed since it was last open
    pub code: AtomicI32,    // what Windows said the last time
    pub detour: AtomicBool, // picks up all programs instead of one output
    deaf: AtomicU32,        // checks in a row without the sound that Windows shows
    pub rate: AtomicU32,
    pub buffer_ms: AtomicU32,
    pub meter: Arc<Meter>,
}
impl Health {
    pub fn opened(&self, rate: u32, buffer_ms: u32) {
        self.rate.store(rate, Relaxed);
        self.buffer_ms.store(buffer_ms, Relaxed);
        self.fails.store(0, Relaxed);
        self.open.store(true, Release);
    }
    pub fn failed(&self, code: i32) {
        self.open.store(false, Release);
        self.meter.rms.store(0, Relaxed);
        self.code.store(code, Relaxed);
        self.fails.fetch_add(1, Relaxed);
    }
    // A capture asks this four times a second. Windows shows the level `shown` on the output
    // that it listens to. True when it should try the other way of listening.
    pub fn misses(&self, shown: f32) -> bool {
        let old = self.deaf.load(Relaxed);
        let new = if self.meter.level() > 0. {
            0
        } else if shown > 0.002 {
            (old + 1).min(2 * DEAF)
        } else if old < DEAF {
            0
        } else {
            DEAF
        };
        self.deaf.store(new, Relaxed);
        old < DEAF && new == DEAF
    }
    // Neither way brings any sound. The program that plays does not let others listen.
    pub fn barred(&self) -> bool {
        self.deaf.load(Relaxed) >= 2 * DEAF
    }
}
const DEAF: u32 = 10;
