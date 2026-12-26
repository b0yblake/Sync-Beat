// One stereo history per source, one independent playhead per endpoint.
// The single writer publishes complete blocks. Slow readers seek to the clock,
// never hold up capture and never drain stale audio after a disconnect.
use std::sync::{
    atomic::{
        AtomicBool, AtomicI32, AtomicU32, AtomicU64,
        Ordering::{Acquire, Relaxed, Release},
    },
    Arc,
};
use std::time::Instant;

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

// Conventional WAVE channel order. Discard LFE, use equal surround weights.
pub fn stereo(n: usize, sample: impl Fn(usize) -> f32) -> Frame {
    if n == 1 {
        return [clean(sample(0)); 2];
    }
    if n < 2 {
        return [0.; 2];
    }
    let mut lr = [sample(0), sample(1)];
    let center = if n == 3 || n >= 5 {
        0.7071 * sample(2)
    } else {
        0.
    };
    let rear = match n {
        4 => 2,
        5 => 3,
        6.. => 4,
        _ => n,
    };
    let mut scale = 1.0 + if n == 3 || n >= 5 { 0.7071 } else { 0. };
    for (i, j) in (rear..n).enumerate() {
        if i % 2 == 0 {
            scale += 0.5;
        }
        lr[i % 2] += 0.5 * sample(j);
    }
    lr.map(|x| clean((x + center) / scale))
}

pub struct Timeline {
    pub rate: u32,
    pub live: bool,
    data: Box<[AtomicU64]>,
    end: AtomicU64,
    epoch: Instant,
    start_us: AtomicU64,
    pub stop: AtomicBool,
    pub finished: AtomicBool,
}
impl Timeline {
    pub fn new(rate: u32, live: bool) -> Self {
        assert!(valid_rate(rate));
        let len = (rate as usize * 2).next_power_of_two();
        Self {
            rate,
            live,
            data: (0..len).map(|_| AtomicU64::new(0)).collect(),
            end: AtomicU64::new(0),
            epoch: Instant::now(),
            start_us: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            finished: AtomicBool::new(false),
        }
    }
    pub fn begin(&self) {
        self.start_us
            .store(self.epoch.elapsed().as_micros() as u64 + 120000, Release);
    }
    pub fn elapsed(&self) -> f64 {
        let a = self.start_us.load(Acquire);
        if a == 0 {
            -10.0
        } else {
            self.epoch.elapsed().as_secs_f64() - a as f64 * 1e-6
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

#[derive(Default)]
pub struct Controls {
    pub meter: Arc<crate::safety::Meter>,
    pub volume: AtomicU32,
    pub delay: AtomicU32,
    pub muted: AtomicBool,
    pub drift: AtomicI32,
    pub error_us: AtomicI32,
    pub underruns: AtomicU32,
    pub resyncs: AtomicU32,
    pub reset: AtomicBool,
    pub signal: AtomicU32,
}
impl Controls {
    pub fn new(vol: u32, ms: u32) -> Self {
        let c = Self::default();
        c.volume.store(vol.min(100), Relaxed);
        c.delay.store(ms.min(MAX_DELAY), Relaxed);
        c
    }
}

// Windowed sinc with ratio-dependent low-pass cutoff. Computed off the audio thread.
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
    base_ms: u32,
    delay: u32,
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
    pub fn new(src: Arc<Timeline>, out: u32, base_ms: u32, knob: Arc<Controls>) -> Self {
        assert!(valid_rate(out));
        let filter = Filter::new(src.rate as f64 / out as f64);
        Self {
            src,
            knob,
            filter,
            rate: out as f64,
            base_ms: base_ms.clamp(20, 200),
            delay: 0,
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
        let live = self.src.live;
        let lag = if live {
            (self.base_ms as f64 * 0.001).max(dt * 1.5 + 0.008)
        } else {
            0.
        };
        let goal = if live {
            head as f64 - hz * lag
        } else {
            now * hz
        } - hz * add as f64 * 0.001;
        if self.last_head != head {
            self.last_change = now;
            self.last_head = head;
        }
        let idle = live && now - self.last_change > 0.05;
        if live {
            if let Some(old) = self.resume_at {
                if goal < old as f64 || head == old {
                    for i in 0..n {
                        emit(i, [0.; 2]);
                    }
                    self.knob.signal.store(0, Relaxed);
                    return;
                }
                self.resume_at = None;
            }
        }
        let error = (self.cursor - goal) / hz;
        let reset = self.knob.reset.swap(false, Relaxed);
        if !self.locked || reset || self.delay != add || (!idle && error.abs() > 0.065) {
            if self.locked {
                self.knob.resyncs.fetch_add(1, Relaxed);
            }
            self.cursor = goal;
            self.delay = add;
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
        let volume = if self.knob.muted.load(Relaxed) {
            0.
        } else {
            self.knob.volume.load(Relaxed).min(100) as f32 / 100.
        };
        let ramp = (1. / (0.008 * self.rate)) as f32;
        let mut peak = 0f32;
        let bound = head as f64 - self.filter.taps as f64 / 2.;
        let mut missed = false;
        for i in 0..n {
            let mut pair = [0.; 2];
            if self.cursor >= bound && self.cursor >= 0. {
                missed = true;
            } else if self.cursor >= 0. && !missed {
                self.gain += (volume - self.gain).clamp(-ramp, ramp);
                if self.gain > 0. {
                    pair = self.filter.at(&self.src, self.cursor).map(|v| {
                        if v.is_finite() {
                            (v * self.gain).clamp(-1., 1.)
                        } else {
                            v
                        }
                    });
                    peak = peak.max(pair[0].abs()).max(pair[1].abs());
                }
            }
            self.cursor += step;
            emit(i, pair);
        }
        if missed {
            if !idle && head != 0 && !self.src.finished.load(Relaxed) {
                self.knob.underruns.fetch_add(1, Relaxed);
            }
            self.locked = false;
            if live {
                self.resume_at = Some(head);
            }
        }
        self.knob.signal.store((peak * 100.) as u32, Relaxed);
        self.knob
            .drift
            .store((self.slip * 1e6).round() as i32, Relaxed);
        self.knob
            .error_us
            .store((self.smooth * 1e6).round() as i32, Relaxed);
    }
}
