// Digital signal limits are engineering choices, never an estimate of ear SPL.
use crate::engine::Frame;
use std::{
    sync::{
        atomic::{
            AtomicBool, AtomicU32, AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
        Arc,
    },
    time::Instant,
};

pub const START: u32 = 15;
pub const MAX_OS: f32 = 0.40;
pub const MUSIC: f32 = 0.0625; // digital sample peak, -24.08 dBFS
pub const TONE: f32 = 0.00625; // -44.08 dBFS
pub const SESSION_SECS: u64 = 45 * 60;
pub const TEST_SECS: u64 = 10;
pub const RMS_LIMIT: f64 = 0.031; // 20 consecutive 100 ms windows on the louder channel
pub const LEASE_MS: u64 = 250;
pub const WARMUP_MS: u64 = 5000; // for outputs to start, all of them silent

pub struct VolumePolicy {
    low: AtomicU32,
}
impl Default for VolumePolicy {
    fn default() -> Self {
        Self {
            low: AtomicU32::new(1f32.to_bits()),
        }
    }
}
impl VolumePolicy {
    pub fn check(&self, active: bool, muted: bool, x: f32) -> Result<(), &'static str> {
        if !active {
            return Err("Đã ngắt thiết bị. Kiểm tra lại rồi phát thủ công.");
        }
        if !x.is_finite() || !(0.0..=1.0).contains(&x) {
            return Err("Không xác định được mức âm lượng Windows.");
        }
        if muted || x == 0. {
            return Err("Thiết bị đang tắt tiếng. Kiểm tra với tai nghe đã tháo.");
        }
        if x > MAX_OS {
            return Err("Hạ âm lượng Windows của từng thiết bị xuống dưới 40% trước khi thử.");
        }
        // Positive finite scalars have the same order as their bit patterns.
        let v = f32::from_bits(
            self.low
                .fetch_min(x.to_bits(), std::sync::atomic::Ordering::AcqRel),
        );
        if x - v >= 0.04999 {
            return Err("Âm lượng Windows tăng từ 5 điểm phần trăm. Đã dừng SyncBeat.");
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Meter {
    pub peak: AtomicU32,
    pub rms: AtomicU32,
    pub max_rms: AtomicU32,
    pub limited: AtomicU64,
    pub windows: AtomicU64,
    pub os: AtomicU32,
    pub heartbeat: AtomicU64,
    run: AtomicU64, // first callback since the last pause
}
pub fn db(bits: u32) -> String {
    let v = f32::from_bits(bits);
    if v > 0.0 {
        format!("{:.1}", 20. * v.log10())
    } else {
        "—".into()
    }
}
impl Meter {
    // First step of every output callback. False after a pause too long for playback.
    pub fn beat(&self, now: u64) -> bool {
        let now = now.max(1);
        let last = self.heartbeat.load(Acquire);
        let paused = last != 0 && now.saturating_sub(last) >= LEASE_MS;
        if paused || last == 0 {
            // Stored first, so that steady() cannot pair a new beat with an old run.
            self.run.store(now, Release);
        }
        self.heartbeat.store(now, Release);
        !paused
    }
    // The output has started: no such pause for as long as playback would allow one.
    pub fn steady(&self, now: u64) -> bool {
        let last = self.heartbeat.load(Acquire);
        last.saturating_sub(self.run.load(Acquire)) >= LEASE_MS
            && now.saturating_sub(last) < LEASE_MS
    }
    pub fn callback_ok(&self, start: u64, now: u64) -> bool {
        now.saturating_sub(start.max(self.heartbeat.load(Acquire))) < LEASE_MS
    }
    pub fn text(&self) -> String {
        format!(
            "Windows {}%   ·   Đỉnh {} dBFS   ·   RMS {} dBFS   ·   Giới hạn {} mẫu",
            self.os.load(Relaxed),
            db(self.peak.load(Relaxed)),
            db(self.rms.load(Relaxed)),
            self.limited.load(Relaxed)
        )
    }
}
pub const SIGNAL: u32 = 1;
pub const HOT: u32 = 2;
pub const STALE: u32 = 3;
pub const LOST: u32 = 4;
pub const TIME: u32 = 5;
pub const VOLUME: u32 = 6;
pub const FORMAT: u32 = 7;
pub const IMPULSE: u32 = 8;
pub const NOISE: u32 = 9;
pub const TONE_LOCK: u32 = 10;
pub const OVERLOAD: u32 = 11;
pub const BIAS: u32 = 12;
pub const ROUTE: u32 = 13;
pub const STREAM: u32 = 14;
pub const BURST: u32 = 15;
pub const GAP: u32 = 16;
pub fn fault_name(code: u32) -> Option<&'static str> {
    Some(match code {
        SIGNAL => "invalid",
        HOT => "high_rms",
        STALE => "watchdog",
        LOST => "lost",
        TIME => "timer",
        VOLUME => "volume",
        FORMAT => "format",
        IMPULSE => "impulse",
        NOISE => "noise",
        TONE_LOCK => "tone",
        OVERLOAD => "overload",
        BIAS => "dc",
        ROUTE => "session_change",
        STREAM => "source_failed",
        BURST => "rolling_energy",
        GAP => "discontinuity",
        _ => return None,
    })
}
pub struct Gate {
    pub stop: Arc<AtomicBool>,
    start: Instant,
    expires: AtomicU64,
    pub fault: AtomicU32,
    limit_ms: u64,
}
impl Gate {
    pub fn new(stop: Arc<AtomicBool>, seconds: u64) -> Self {
        Self {
            stop,
            start: Instant::now(),
            expires: AtomicU64::new(0),
            fault: AtomicU32::new(0),
            limit_ms: seconds * 1000,
        }
    }
    pub fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    pub fn renew(&self, ts: u64) {
        self.renew_after(ts, ts);
    }
    // Never extend the lease by the time spent querying a slow endpoint.
    pub fn renew_after(&self, ts: u64, end: u64) {
        let last = self.expires.load(Acquire);
        if end < ts || end - ts >= LEASE_MS || (last != 0 && end >= last) {
            self.trip(STALE);
            return;
        }
        self.expires.store(ts.saturating_add(LEASE_MS), Release);
    }
    // Before the first lease every output is silent, so a pause there is no fault.
    pub fn armed(&self) -> bool {
        self.expires.load(Acquire) != 0
    }
    pub fn trip(&self, code: u32) {
        let _ = self.fault.compare_exchange(0, code, Release, Relaxed);
    }
    pub fn valid(&self, ts: u64) -> bool {
        if self.stop.load(Acquire) || self.fault.load(Acquire) != 0 {
            return false;
        }
        let deadline = self.expires.load(Acquire);
        if ts >= self.limit_ms {
            self.trip(TIME);
            return false;
        }
        if deadline == 0 {
            return false;
        }
        if ts >= deadline {
            self.trip(STALE);
            return false;
        }
        true
    }
    pub fn reason(&self) -> Option<&'static str> {
        match self.fault.load(Acquire) {
            VOLUME => Some("Không xác minh được âm lượng."),
            FORMAT => Some("Sai định dạng hoặc kích thước gói âm thanh."),
            IMPULSE => Some("Phát hiện xung đột ngột ở nguồn."),
            NOISE => Some("Nghi ngờ nhiễu mạnh hoặc năng lượng cao tần bất thường."),
            TONE_LOCK => Some("Phát hiện âm đơn tần mạnh kéo dài."),
            OVERLOAD => Some("Nguồn quá lớn hoặc bị cắt đỉnh kéo dài."),
            BIAS => Some("Nguồn có thành phần một chiều lớn."),
            ROUTE => Some("Phiên âm thanh đã đổi hoặc có ứng dụng khác trên đầu ra."),
            STREAM => Some("Không thể xác minh hoặc đọc nguồn âm thanh."),
            BURST => Some("Năng lượng tín hiệu cao trong cửa sổ trượt."),
            GAP => Some("Luồng âm thanh bị gián đoạn hoặc không còn cập nhật."),
            SIGNAL => Some("Dữ liệu âm thanh bất thường."),
            HOT => Some("Mức RMS cao kéo dài. Hạ âm lượng trong SyncBeat."),
            STALE => Some("Không cập nhật được kiểm tra âm lượng đúng hạn."),
            LOST => Some("Mất luồng âm thanh. Không tự phát lại."),
            TIME => Some("Đã hết thời gian phiên. Hãy nghỉ trước khi nghe tiếp."),
            _ => None,
        }
    }
}

pub struct Guard {
    meter: Arc<Meter>,
    gate: Arc<Gate>,
    cap: f32,
    authorized: bool,
    quiet: u32,
    startup: f32,
    fade_step: f32,
    prev: Frame,
    hp: Frame,
    pole: f32,
    energy: [f64; 2],
    count: u32,
    window: u32,
    loud: u32,
    recent: [f64; 10],
    slot: usize,
    total: f64,
    peak: f32,
    limited: u64,
}
impl Guard {
    pub fn new(rate: u32, tones: bool, meter: Arc<Meter>, gate: Arc<Gate>) -> Self {
        assert!(crate::engine::valid_rate(rate));
        Self {
            meter,
            gate,
            cap: if tones { TONE } else { MUSIC },
            authorized: false,
            quiet: 0,
            startup: 0.,
            fade_step: 1. / (rate as f32 * 0.4),
            prev: [0.; 2],
            hp: [0.; 2],
            pole: (-std::f32::consts::TAU * 18. / rate as f32).exp(),
            energy: [0.; 2],
            count: 0,
            window: rate / 10,
            loud: 0,
            recent: [0.; 10],
            slot: 0,
            total: 0.,
            peak: 0.,
            limited: 0,
        }
    }
    pub fn begin_block(&mut self) -> bool {
        self.begin_block_at(self.gate.now())
    }
    #[doc(hidden)]
    pub fn begin_block_at(&mut self, now_ms: u64) -> bool {
        self.authorized = self.gate.valid(now_ms);
        self.authorized
    }
    // Called only on blocks authorized by begin_block. Recheck async stop per frame.
    pub fn process(&mut self, input: Frame, mute: bool) -> Frame {
        if !self.authorized || self.gate.stop.load(Acquire) || self.gate.fault.load(Acquire) != 0 {
            return [0.; 2];
        }
        if input.iter().any(|x| !x.is_finite() || x.abs() > 1.00001) {
            self.gate.trip(SIGNAL);
            return [0.; 2];
        }
        if input[0].abs().max(input[1].abs()) < 1e-6 {
            self.quiet = self.quiet.saturating_add(1)
        } else {
            self.quiet = 0;
        }
        if mute
            || (self.cap == MUSIC
                && (self.quiet >= self.window * 3 || (self.quiet > 0 && self.startup == 0.)))
        {
            self.prev = [0.; 2];
            self.hp = [0.; 2];
            self.startup = 0.;
        } else {
            self.startup = (self.startup + self.fade_step).min(1.);
        }
        let mut out = [0.; 2];
        for ch in 0..2 {
            let x = if mute { 0. } else { input[ch] };
            let mut y = x - self.prev[ch] + self.pole * self.hp[ch];
            if y.abs() < 1e-20 {
                y = 0.;
            }
            self.prev[ch] = x;
            self.hp[ch] = y;
            let v = y * self.startup * MUSIC;
            if !v.is_finite() {
                self.gate.trip(SIGNAL);
                return [0.; 2];
            }
            if v.abs() > self.cap {
                self.limited += 1;
            }
            out[ch] = v.clamp(-self.cap, self.cap);
            self.peak = self.peak.max(out[ch].abs());
            self.energy[ch] += f64::from(out[ch]).powi(2);
        }
        self.count += 1;
        if self.count >= self.window {
            let rms = (self.energy[0].max(self.energy[1]) / self.count as f64).sqrt();
            let bits = (rms as f32).to_bits();
            self.meter.rms.store(bits, Relaxed);
            self.meter.max_rms.fetch_max(bits, Relaxed);
            self.meter.windows.fetch_add(1, Relaxed);
            self.count = 0;
            self.energy = [0.; 2];
            self.total += rms * rms - self.recent[self.slot];
            self.recent[self.slot] = rms * rms;
            self.slot = (self.slot + 1) % self.recent.len();
            if self.total > 10. * RMS_LIMIT * RMS_LIMIT {
                self.gate.trip(BURST);
                return [0.; 2];
            }
            self.loud = if rms >= RMS_LIMIT { self.loud + 1 } else { 0 };
            if self.loud >= 20 {
                self.gate.trip(HOT);
                return [0.; 2];
            }
        }
        out
    }
    // A late trip discards even the prefix of a not-yet-submitted buffer.
    pub fn seal<T: Copy>(&self, out: &mut [T], silence: T, muted: bool) -> bool {
        self.seal_at(out, silence, muted, self.gate.now())
    }
    pub fn seal_at<T: Copy>(&self, out: &mut [T], silence: T, muted: bool, ts: u64) -> bool {
        if muted || !self.authorized || !self.gate.valid(ts) {
            out.fill(silence);
            return false;
        }
        self.publish();
        true
    }
    pub fn publish(&self) {
        self.meter.peak.store(self.peak.to_bits(), Relaxed);
        self.meter.limited.store(self.limited, Relaxed);
    }
}
