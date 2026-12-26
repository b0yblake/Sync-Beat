// Untrusted PCM is quarantined here BEFORE it enters the shared resampler.
// A 20 ms window plus two windows of look-ahead. All allocations are at setup.
use crate::{
    engine::{stereo, Frame, Timeline},
    safety::{self, Gate},
};
use std::{collections::VecDeque, sync::atomic::Ordering::Acquire};

pub const DELAY_MS: u32 = 60;
#[derive(Clone, Copy, Default)]
struct History {
    noise: u8,
    tonal: u8,
    offset: u8,
    severe: u8,
    prev: f64,
    two: f64,
    rail: usize,
}
// Windows in a row before a sustained rule stops playback, one second. Bass notes and dense
// mixes match these rules for shorter stretches. Longer than the look-ahead, so most of that
// second is already released, still under the output cap.
const HOLD: u8 = 50;
fn consecutive(count: &mut u8, active: bool) -> bool {
    *count = if active { count.saturating_add(1) } else { 0 };
    *count >= HOLD
}
impl History {
    fn inspect(&mut self, frames: &[Frame], ch: usize, rate: u32) -> Result<(), u32> {
        let n = frames.len() as f64;
        let (mut sum, mut e, mut diff, mut peak, mut hits) = (0., 0., 0., 0f64, 0usize);
        let (mut aa, mut ab, mut bb) = (0., 0., 0.);
        for frame in frames {
            let x = frame[ch] as f64;
            sum += x;
            e += x * x;
            diff += (x - self.prev).powi(2);
            peak = peak.max(x.abs());
            if x.abs() >= 0.995 {
                hits += 1;
                self.rail += 1;
            } else {
                self.rail = 0;
            }
            if self.rail >= ((rate / 500) as usize) {
                return Err(safety::OVERLOAD);
            }
            // A stationary sinusoid closely obeys a second-order recurrence.
            let a = x + self.two;
            let b = self.prev;
            aa += a * a;
            ab += a * b;
            bb += b * b;
            self.two = self.prev;
            self.prev = x;
        }
        let p = e / n;
        if p > 0.56 || hits as f64 > 0.16 * n {
            return Err(safety::OVERLOAD);
        }
        if peak > 0.78 && e < 3.5 * peak * peak && n > 32. {
            return Err(safety::IMPULSE);
        }
        let offset = (sum / n).abs();
        if offset > 0.42 && offset * offset > 0.85 * p {
            return Err(safety::BIAS);
        }
        if consecutive(
            &mut self.offset,
            offset > 0.12 && offset * offset > 0.72 * p,
        ) {
            return Err(safety::BIAS);
        }
        if consecutive(&mut self.severe, p > 0.30) {
            return Err(safety::OVERLOAD);
        }
        // Fast-changing energy and high power are indicators, not proof of intent.
        if consecutive(&mut self.noise, p > 0.012 && diff > 1.44 * e) {
            return Err(safety::NOISE);
        }
        if consecutive(
            &mut self.tonal,
            p > 0.05 && bb > 0. && aa - ab * ab / bb < e * 0.0001,
        ) {
            return Err(safety::TONE_LOCK);
        }
        Ok(())
    }
}
pub struct Ingress {
    rate: u32,
    size: usize,
    pending: VecDeque<Frame>,
    window: Vec<Frame>,
    hist: [History; 2],
    fault: Option<u32>,
}
impl Ingress {
    pub fn new(rate: u32) -> Self {
        assert!(crate::engine::valid_rate(rate));
        let size = (rate / 50) as usize;
        Self {
            rate,
            size,
            pending: VecDeque::with_capacity(size * 3),
            window: Vec::with_capacity(size),
            hist: [History::default(); 2],
            fault: None,
        }
    }
    fn reject(&mut self, gate: &Gate, why: u32) -> Result<(), u32> {
        self.fault = Some(why);
        self.pending.clear();
        self.window.clear();
        gate.trip(why);
        Err(why)
    }
    pub fn push(
        &mut self,
        line: &Timeline,
        gate: &Gate,
        channels: usize,
        pcm: &[f32],
    ) -> Result<(), u32> {
        if let Some(code) = self.fault {
            return Err(code);
        }
        if gate.fault.load(Acquire) != 0 || gate.stop.load(Acquire) {
            return Err(safety::LOST);
        }
        if line.rate != self.rate
            || !(1..=8).contains(&channels)
            || pcm.len() % channels != 0
            || pcm.len() > self.rate as usize * channels / 2
        {
            return self.reject(gate, safety::FORMAT);
        }
        // Do not let downmix cancellation, gain, cleaning or ignored channels mask invalid data.
        if pcm.iter().any(|v| !v.is_finite() || v.abs() > 1.) {
            return self.reject(gate, safety::SIGNAL);
        }
        for row in pcm.chunks_exact(channels) {
            self.window.push(stereo(channels, |i| row[i]));
            if self.window.len() == self.size {
                self.commit(line, gate)?;
            }
        }
        Ok(())
    }
    fn commit(&mut self, line: &Timeline, gate: &Gate) -> Result<(), u32> {
        for ch in 0..2 {
            if let Err(why) = self.hist[ch].inspect(&self.window, ch, self.rate) {
                return self.reject(gate, why);
            }
        }
        self.pending.extend(self.window.drain(..));
        if self.pending.len() == 3 * self.size {
            line.write(self.pending.drain(..self.size));
        }
        Ok(())
    }
    pub fn finish(&mut self, line: &Timeline, gate: &Gate) -> Result<(), u32> {
        if let Some(code) = self.fault {
            return Err(code);
        }
        if gate.fault.load(Acquire) != 0 || gate.stop.load(Acquire) {
            return Err(safety::LOST);
        }
        if !self.window.is_empty() {
            let tail = self.window.len();
            self.window.resize(self.size, [0.; 2]);
            self.commit(line, gate)?;
            self.pending
                .truncate(self.pending.len() - (self.size - tail));
        }
        line.write(self.pending.drain(..));
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub pid: u32,
    pub birth: u64,
    pub name: String,
}
pub fn source_matches(expected: &Identity, actual: &Identity, own_pid: u32) -> bool {
    expected == actual
        && expected.pid != 0
        && expected.pid != own_pid
        && expected.birth != 0
        && !expected.name.is_empty()
}
pub fn allowed_sessions(source: Option<u32>, own: u32, active: &[u32]) -> bool {
    let mut seen = false;
    for &pid in active {
        if pid == own {
            continue;
        }
        if pid == 0 || Some(pid) != source {
            return false;
        }
        seen = true;
    }
    source.is_none() || seen
}
