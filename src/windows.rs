use crate::{
    endpoint::{Apartment, Watch},
    logbook,
};
use cpal::Sample;
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use syncbeat::ingress::Identity;
use syncbeat::safety::{self, Gate, Guard};
use syncbeat::{engine::*, media::Song, probe};

#[derive(Clone)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub format: String,
    pub app: Option<Identity>,
    pub bluetooth: bool,
    pub main: bool, // Windows plays to this output now
}
fn id(d: &Device) -> String {
    d.id().map(|x| x.to_string()).unwrap_or_default()
}
pub fn scan(mic: bool) -> Result<Vec<Endpoint>, String> {
    let host = cpal::default_host();
    let default = if mic {
        host.default_input_device()
    } else {
        host.default_output_device()
    }
    .as_ref()
    .map(id);
    let list = host.devices().map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    for d in list {
        if !(if mic {
            d.supports_input()
        } else {
            d.supports_output()
        }) {
            continue;
        }
        let key = id(&d);
        if key.is_empty() {
            continue;
        }
        let info = d.description().ok();
        let bluetooth = info
            .as_ref()
            .is_some_and(|i| i.interface_type() == cpal::InterfaceType::Bluetooth);
        let name = info
            .map(|info| {
                info.extended()
                    .first()
                    .cloned()
                    .unwrap_or_else(|| info.name().to_owned())
            })
            .unwrap_or_else(|| "Thiết bị Windows".into());
        let cfg = if mic {
            d.default_input_config()
        } else {
            d.default_output_config()
        };
        let format = cfg
            .map(|c| {
                format!(
                    "{} Hz · {} kênh · {}",
                    c.sample_rate(),
                    c.channels(),
                    c.sample_format()
                )
            })
            .unwrap_or_else(|_| "Chưa sẵn sàng".into());
        let app = if !mic {
            Watch::open(&key).ok().and_then(|w| w.eligible())
        } else {
            None
        };
        items.push(Endpoint {
            app,
            bluetooth,
            main: Some(&key) == default.as_ref(),
            id: key,
            name,
            format,
        });
    }
    items.sort_by_key(|d| !d.main);
    Ok(items)
}
pub(crate) fn lookup(key: &str, mic: bool) -> Result<Device, String> {
    cpal::default_host()
        .devices()
        .map_err(|e| e.to_string())?
        .find(|d| {
            id(d) == key
                && if mic {
                    d.supports_input()
                } else {
                    d.supports_output()
                }
        })
        .ok_or("Không tìm thấy thiết bị. Hãy làm mới.".into())
}
#[derive(Clone)]
pub enum Mode {
    System(String, Identity),
    File(Arc<syncbeat::media::Selection>),
    Test,
    Measure(String),
    Cinema(Hall),
    Chime,
}
// The center speaker and, for each target, the side it plays. See theater.rs.
#[derive(Clone)]
pub struct Hall {
    pub center: String,
    pub level: Arc<safety::Meter>,
    pub lanes: Vec<Arc<AtomicU32>>,
}
pub struct Plan {
    pub mode: Mode,
    pub targets: Vec<(String, Arc<Controls>)>,
    pub buffer: u32,
}
pub enum Event {
    Status(String, String),
    Lost(String, bool),
    Note(String),
    Error(String),
    Measured(Vec<(String, u32)>),
    LogFailed,
    Done,
}
pub struct Active {
    pub stop: Arc<AtomicBool>,
    pub events: Receiver<Event>,
    pub since: Instant,
}
impl Drop for Active {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}
pub fn launch(plan: Plan) -> Active {
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = stop.clone();
    let (tx, events) = mpsc::channel();
    let since = Instant::now();
    thread::spawn(move || {
        let (kind, seconds) = match &plan.mode {
            Mode::Test => ("test", safety::TEST_SECS),
            Mode::Measure(_) => ("measure", plan.targets.len() as u64 * 2 + 15),
            Mode::File(_) => ("file", safety::SESSION_SECS),
            Mode::System(..) => ("mirror", safety::SESSION_SECS),
            Mode::Cinema(_) => ("cinema", 0),
            Mode::Chime => ("chime", 0),
        };
        let meters: Vec<_> = plan.targets.iter().map(|(_, k)| k.clone()).collect();
        let gate = Arc::new(Gate::new(cancel.clone(), seconds));
        let mut result = match plan.mode {
            Mode::Cinema(_) | Mode::Chime => crate::theater::run(plan, &gate, &tx),
            _ => run(plan, &gate, &tx),
        };
        // The beat test is meant to run until its timer. That end is not an error.
        if kind == "test" && gate.fault.load(Relaxed) == safety::TIME {
            result = Ok(());
        }
        let status = match gate.fault.load(Relaxed) {
            code if safety::fault_name(code).is_some() => safety::fault_name(code).unwrap(),
            _ if result.is_err() => "blocked_or_error",
            _ if cancel.load(Relaxed) => "stopped",
            _ => "complete",
        };
        if kind != "chime" && logbook::record(kind, &meters, gate.now(), status).is_err() {
            let _ = tx.send(Event::LogFailed);
        }
        if let Err(e) = result {
            let _ = tx.send(Event::Error(e));
        }
        let _ = tx.send(Event::Done);
    });
    Active {
        stop,
        events,
        since,
    }
}

pub(crate) fn format(d: &Device, mic: bool) -> Result<(StreamConfig, SampleFormat), String> {
    let c = if mic {
        d.default_input_config()
    } else {
        d.default_output_config()
    }
    .map_err(|e| e.to_string())?;
    if !valid_rate(c.sample_rate()) || !(1..=8).contains(&c.channels()) {
        return Err("Cần đầu ra 1–8 kênh, 8–192 kHz".into());
    }
    Ok((c.config(), c.sample_format()))
}
struct Recording {
    samples: Vec<f32>,
    first: Option<f64>,
}
type Tape = Arc<Mutex<Recording>>;
fn input<T: SizedSample>(
    d: &Device,
    c: &StreamConfig,
    line: Arc<Timeline>,
    err: Arc<Gate>,
    tape: Tape,
) -> Result<Stream, String>
where
    f32: FromSample<T>,
{
    let channels = c.channels as usize;
    let hz = c.sample_rate as f64;
    let err_data = err.clone();
    d.build_input_stream(
        c,
        move |samples: &[T], _| {
            let frames = samples
                .chunks_exact(channels)
                .map(|frame| stereo(channels, |i| f32::from_sample(frame[i])));
            if samples.len() % channels != 0
                || samples.iter().any(|&s| !f32::from_sample(s).is_finite())
            {
                err_data.trip(safety::FORMAT);
                return;
            }
            {
                let rec = &tape;
                if let Ok(mut rec) = rec.try_lock() {
                    let t = line.elapsed();
                    if t < -1.0 {
                        return;
                    }
                    rec.first.get_or_insert(t - frames.len() as f64 / hz);
                    let room = rec.samples.capacity() - rec.samples.len();
                    rec.samples
                        .extend(frames.take(room).map(|f| 0.5 * (f[0] + f[1])));
                }
            }
        },
        move |_| err.trip(safety::LOST),
        None,
    )
    .map_err(|e| e.to_string())
}
fn capture(d: &Device, line: Arc<Timeline>, err: Arc<Gate>, tape: Tape) -> Result<Stream, String> {
    let (c, f) = format(d, true)?;
    if c.sample_rate != line.rate {
        return Err("Định dạng nguồn đã đổi. Hãy làm mới.".into());
    }
    macro_rules! go {
        ($t:ty) => {
            input::<$t>(d, &c, line.clone(), err.clone(), tape.clone())
        };
    }
    let stream = match f {
        SampleFormat::I16 => go!(i16),
        SampleFormat::I32 => go!(i32),
        SampleFormat::I24 => go!(cpal::I24),
        SampleFormat::U8 => go!(u8),
        _ => go!(f32),
    }
    .or_else(|_| go!(f32))
    .or_else(|_| go!(i16))?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

struct Sink {
    key: String,
    knob: Arc<Controls>,
    stream: Option<Stream>,
    gate: Arc<Gate>,
    tones: bool,
}
fn output<T: SizedSample + FromSample<f32>>(
    d: &Device,
    c: &StreamConfig,
    line: Arc<Timeline>,
    sink: &Sink,
    buffer: u32,
    probe_idx: Option<usize>,
) -> Result<Stream, String> {
    let bad = sink.gate.clone();
    let knob = sink.knob.clone();
    let mut guard = Guard::new(
        c.sample_rate,
        sink.tones,
        knob.meter.clone(),
        sink.gate.clone(),
    );
    let channels = c.channels as usize;
    let hz = c.sample_rate as f64;
    let mut player = probe_idx
        .is_none()
        .then(|| Player::new(line.clone(), c.sample_rate, buffer, sink.knob.clone()));
    let mut probe_cursor = -10.;
    let gate_out = sink.gate.clone();
    let c_rate = c.sample_rate as usize;
    d.build_output_stream(
        c,
        move |out: &mut [T], _| {
            out.fill(T::EQUILIBRIUM);
            if out.len() % channels != 0 || out.len() / channels > c_rate / 4 {
                gate_out.trip(safety::FORMAT);
                return;
            }
            let now_ms = gate_out.now();
            if !knob.meter.beat(now_ms) && gate_out.armed() {
                gate_out.trip(safety::GAP);
                return;
            }
            if !guard.begin_block() {
                return;
            }
            let now = line.elapsed();
            let n = out.len() / channels;
            let mut write = |i: usize, pair: Frame| {
                let muted = knob.muted.load(Relaxed) || knob.volume.load(Relaxed) == 0;
                let [l, r] = guard.process(pair, muted);
                let row = &mut out[i * channels..][..channels];
                if channels == 1 {
                    row[0] = T::from_sample((l + r) * 0.5);
                } else {
                    row[0] = T::from_sample(l);
                    row[1] = T::from_sample(r);
                    for x in &mut row[2..] {
                        *x = T::EQUILIBRIUM;
                    }
                }
            };
            if let Some(idx) = probe_idx {
                if (now - probe_cursor).abs() > 0.035 {
                    probe_cursor = now;
                }
                for i in 0..n {
                    let gain = knob.volume.load(Relaxed).min(100) as f32 / 100.;
                    write(i, [gain * probe::tone(probe_cursor, idx); 2]);
                    probe_cursor += 1. / hz;
                }
            } else if now < -1.0 {
                for i in 0..n {
                    write(i, [0.; 2]);
                }
            } else {
                if let Some(player) = &mut player {
                    player.render(now, n, write);
                }
            }
            guard.seal(
                out,
                T::EQUILIBRIUM,
                knob.muted.load(Relaxed) || knob.volume.load(Relaxed) == 0,
            );
        },
        move |_| bad.trip(safety::LOST),
        None,
    )
    .map_err(|e| e.to_string())
}
fn connect(
    sink: &mut Sink,
    line: Arc<Timeline>,
    buffer: u32,
    index: Option<usize>,
) -> Result<String, String> {
    let d = lookup(&sink.key, false)?;
    let (c, f) = format(&d, false)?;

    macro_rules! go {
        ($t:ty) => {
            output::<$t>(&d, &c, line.clone(), sink, buffer, index)
        };
    }
    let stream = match f {
        SampleFormat::I16 => go!(i16),
        SampleFormat::I32 => go!(i32),
        SampleFormat::I24 => go!(cpal::I24),

        _ => go!(f32),
    }
    .or_else(|_| go!(f32))
    .or_else(|_| go!(i16))?;
    stream.play().map_err(|e| e.to_string())?;
    sink.stream = Some(stream);
    Ok(format!("{} Hz · {} kênh", c.sample_rate, c.channels))
}

struct Halt(Arc<Timeline>);
impl Drop for Halt {
    fn drop(&mut self) {
        self.0.stop.store(true, Relaxed);
    }
}
fn run(plan: Plan, gate: &Arc<Gate>, tx: &Sender<Event>) -> Result<(), String> {
    let _apartment = Apartment::enter().map_err(|e| e.to_string())?;
    let cancel = &gate.stop;
    let tones = matches!(plan.mode, Mode::Measure(_) | Mode::Test);
    let mut ids = std::collections::BTreeSet::new();
    for (key, _) in &plan.targets {
        if !ids.insert(key) {
            return Err("Đầu ra trùng lặp. Đã chặn phát.".into());
        }
    }
    let mut watches = Vec::new();
    let pin = match &plan.mode {
        Mode::System(_, expected) => Some(crate::endpoint::Pin::bind(expected)?),
        _ => None,
    };
    if let Mode::System(key, _) = &plan.mode {
        if ids.contains(key) {
            gate.trip(safety::ROUTE);
            return Err("Đầu ra trùng nguồn.".into());
        }
        watches.push((Watch::open(key)?, None));
    }
    for (key, k) in &plan.targets {
        let v = k.volume.load(Relaxed);
        k.volume.store(v.min(safety::START), Relaxed);
        watches.push((Watch::open(key)?, Some(k.clone())));
    }
    let verify = || -> Result<(), String> {
        let check_started = gate.now();
        for (i, (watch, knob)) in watches.iter().enumerate() {
            let wanted = if knob.is_none() {
                pin.as_ref().map(|p| p.identity.pid)
            } else {
                None
            };
            if !watch.check_sessions(wanted) || pin.as_ref().is_some_and(|p| !p.alive()) {
                gate.trip(safety::ROUTE);
                return Err(format!("Thiết bị {} · Phiên đã đổi, không xác minh được hoặc có ứng dụng khác đang phát. Kiểm tra rồi Làm mới.",i+1));
            }
            let pct = watch
                .check()
                .map_err(|e| format!("Thiết bị {} · {e}", i + 1))?;
            if let Some(c) = knob {
                c.meter.os.store((pct * 100.).round() as u32, Relaxed);
            }
        }
        if gate.now().saturating_sub(check_started) >= safety::LEASE_MS {
            gate.trip(safety::STALE);
            return Err("Kiểm tra âm lượng quá chậm. Đã chặn đầu ra.".into());
        }
        Ok(())
    };
    if let Err(e) = verify() {
        gate.trip(safety::VOLUME);
        return Err(e);
    }
    let mic = matches!(plan.mode, Mode::Measure(_));
    let live = matches!(plan.mode, Mode::System(..));
    let kind_file = matches!(plan.mode, Mode::File(_));
    let input_device = match &plan.mode {
        Mode::Measure(k) => Some(lookup(k, mic)?),
        _ => None,
    };
    let mut song = if let Mode::File(selection) = &plan.mode {
        Some(Song::from_selection(selection)?)
    } else {
        None
    };
    let rate = if let Some(d) = &input_device {
        format(d, mic)?.0.sample_rate
    } else {
        song.as_ref().map_or(48000, |s| s.rate)
    };
    let line = Arc::new(Timeline::new(rate, live));
    let _halt = Halt(line.clone());
    let mut sinks: Vec<_> = plan
        .targets
        .into_iter()
        .map(|(key, knob)| Sink {
            key,
            knob,
            stream: None,
            gate: gate.clone(),
            tones,
        })
        .collect();
    if sinks.is_empty() {
        return Err("Chưa chọn đầu ra.".into());
    }
    for (i, s) in sinks.iter_mut().enumerate() {
        if cancel.load(Relaxed) {
            return Ok(());
        }
        let status = connect(s, line.clone(), plan.buffer, mic.then_some(i))?;
        let _ = tx.send(Event::Status(s.key.clone(), status));
    }
    let tape = mic.then(|| {
        Arc::new(Mutex::new(Recording {
            first: None,
            samples: Vec::with_capacity((sinks.len() * 2 + 3) * rate as usize),
        }))
    });

    let mut source = if let Some(d) = &input_device {
        Some(capture(
            d,
            line.clone(),
            gate.clone(),
            tape.clone().ok_or("Thiếu vùng đo.")?,
        )?)
    } else {
        None
    };
    let (finish, done) = mpsc::channel();
    if let Some(p) = &pin {
        let pid = p.identity.pid;
        let cap_line = line.clone();
        let cap_gate = gate.clone();
        thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                crate::process_audio::capture(pid, &cap_line, &cap_gate)
            }));
            if !cap_line.stop.load(Relaxed)
                && !cap_gate.stop.load(Relaxed)
                && !matches!(result, Ok(Ok(())))
            {
                cap_gate.trip(safety::STREAM);
            }
        });
    }
    if !live && !mic {
        let l = line.clone();
        let decoder_gate = gate.clone();
        thread::spawn(move || {
            let result = if let Some(song) = song.take() {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    song.feed_checked(&l, &decoder_gate)
                }))
                .unwrap_or_else(|_| Err("Bộ giải mã đã dừng.".into()))
            } else {
                while !l.stop.load(Relaxed) {
                    if l.head() as f64 / rate as f64 > l.elapsed().max(0.) + 0.25 {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    let first = l.head();
                    l.write((0..960).map(|n| {
                        [0.1 * probe::pulse(
                            ((first + n) as f64 / rate as f64 - 0.5).rem_euclid(1.),
                        ); 2]
                    }));
                }
                Ok(())
            };
            if result.is_err() {
                decoder_gate.trip(safety::STREAM);
            }
            let _ = finish.send(result);
        });
    }
    // Bluetooth can take seconds to start, and only the callbacks tell when it has. Every
    // output is silent until the first lease below, so waiting here is safe.
    let opened = gate.now();
    while let Some(late) = sinks.iter().position(|s| !s.knob.meter.steady(gate.now())) {
        if let Some(why) = gate.reason() {
            return Err(why.into());
        }
        if cancel.load(Relaxed) {
            return Ok(());
        }
        if gate.now() - opened >= safety::WARMUP_MS {
            gate.trip(safety::GAP);
            // The source counts first, as in verify().
            return Err(format!(
                "Thiết bị {} · Chưa sẵn sàng sau {} giây. Kết nối lại thiết bị rồi bấm Làm mới.",
                late + 1 + usize::from(live),
                safety::WARMUP_MS / 1000
            ));
        }
        thread::sleep(Duration::from_millis(10));
    }
    // Install while all outputs are still silent. Notifications of our own render sessions
    // can still arrive after this point, SessionChange ignores them by process id.
    // The following verify() calls GetCount on each enumerator to enable notifications.
    let _subscriptions = watches
        .iter()
        .map(|(watch, _)| watch.subscribe(gate))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| {
            gate.trip(safety::ROUTE);
            "Không đăng ký được giám sát phiên và âm lượng. Đã chặn phát."
        })?;
    let armed = gate.now();
    if let Err(e) = verify() {
        gate.trip(safety::VOLUME);
        return Err(e);
    }
    if cancel.load(Relaxed) {
        return Ok(());
    }
    line.begin();
    gate.renew_after(armed, gate.now());
    let _ = tx.send(Event::Note(
        if mic {
            "Đang đo từng tai nghe. Giữ yên mic."
        } else if live {
            "Đang chia sẻ âm thanh Windows"
        } else {
            "Đang phát theo đồng hồ chung"
        }
        .into(),
    ));
    let mut end = None;
    let mut last_head = 0;
    let mut progress = Instant::now();
    let mut source_tick = Instant::now();
    let mut cursor = 0;
    while !cancel.load(Relaxed) {
        thread::sleep(Duration::from_millis(35));
        if let Some(why) = gate.reason() {
            return Err(why.into());
        }
        if cancel.load(Relaxed) {
            break;
        }
        let checked = gate.now();
        if let Err(e) = verify() {
            gate.trip(safety::VOLUME);
            return Err(e);
        }
        let done_ms = gate.now();
        if sinks
            .iter()
            .any(|s| !s.knob.meter.callback_ok(armed, done_ms))
        {
            gate.trip(safety::GAP);
            return Err("Một đầu ra ngừng nhận dữ liệu. Đã dừng nhóm.".into());
        }
        gate.renew_after(checked, done_ms);
        if !gate.valid(gate.now()) {
            if let Some(why) = gate.reason() {
                return Err(why.into());
            }
            break;
        }
        if let Ok(result) = done.try_recv() {
            result?;
            end = Some(line.head() as f64 / rate as f64 + 1.0);
        }
        if end.is_some_and(|t| line.elapsed() > t) {
            return Ok(());
        }
        if mic && line.elapsed() > probe::SLOT * sinks.len() as f64 + 0.8 {
            source.take();
            for s in &mut sinks {
                s.stream.take();
            }
            let rec = tape
                .as_ref()
                .unwrap()
                .lock()
                .map_err(|_| "Lỗi bộ đệm mic")?;
            let start = rec
                .first
                .ok_or("Không có tín hiệu từ mic. Kiểm tra quyền microphone.")?;
            let offsets = probe::measure(&rec.samples, rate, sinks.len(), start)?;
            let _ = tx.send(Event::Measured(
                sinks.iter().map(|s| s.key.clone()).zip(offsets).collect(),
            ));
            return Ok(());
        }
        if (live || kind_file) && end.is_none() {
            let pos = line.head();
            if cursor != pos {
                cursor = pos;
                source_tick = Instant::now();
            } else if source_tick.elapsed() > Duration::from_secs(3) {
                gate.trip(safety::GAP);
                return Err("Không có gói âm thanh từ nguồn đã chọn.".into());
            }
        }
        if live && progress.elapsed() > Duration::from_secs(2) {
            let h = line.head();
            let _ = tx.send(Event::Note(
                if h == last_head {
                    "Chờ âm thanh trên nguồn Windows đã chọn"
                } else {
                    "Đang chia sẻ âm thanh Windows"
                }
                .into(),
            ));
            last_head = h;
            progress = Instant::now();
        }
    }
    Ok(())
}
