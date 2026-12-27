// Cinema mode on Windows outputs. The film never passes through SyncBeat on its way to
// the center speaker, so a fault or a stop here cannot silence it. The headphone rules
// in windows.rs do not apply: the user has marked every output used here as a speaker.
use crate::{
    endpoint::{glance, Apartment, Watch},
    windows::{format, lookup, Event, Hall, Mode, Plan},
};
use cpal::{
    traits::{DeviceTrait, StreamTrait},
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc::Sender,
        Arc,
    },
    thread,
    time::Duration,
};
use syncbeat::{
    cinema::{self, Cushion, Ear, Stage},
    engine::{stereo, Controls, Player, Timeline},
    safety::{Gate, Meter},
};

const RETRY_MS: u64 = 2000;
const STALL_MS: u64 = 5000;
const CHIME_LEAD: f64 = 0.5; // a Bluetooth speaker swallows the first moments of a stream
const NAP_MS: u64 = 30 * 60 * 1000; // speakers may switch off once the film is over
const QUIET: f32 = 0.001; // -60 dBFS
const OTHER_RATE: &str = "Định dạng âm thanh đã đổi. Hãy bật lại Rạp.";

type Source = Box<dyn FnMut(usize, &mut dyn FnMut(usize, f32)) + Send>;

fn speak_as<T: SizedSample + FromSample<f32>>(
    d: &Device,
    c: &StreamConfig,
    mut source: Source,
    lost: Arc<AtomicBool>,
) -> Result<Stream, String> {
    let channels = c.channels as usize;
    d.build_output_stream(
        c,
        move |out: &mut [T], _| {
            out.fill(T::EQUILIBRIUM);
            source(out.len() / channels, &mut |i, x| {
                out[i * channels..][..channels.min(2)].fill(T::from_sample(x));
            });
        },
        move |_| lost.store(true, Relaxed),
        None,
    )
    .map_err(|e| e.to_string())
}
fn speak(
    key: &str,
    lost: &Arc<AtomicBool>,
    make: &dyn Fn(u32) -> Source,
) -> Result<Stream, String> {
    let d = lookup(key, false)?;
    let (c, f) = format(&d, false)?;
    macro_rules! go {
        ($t:ty) => {
            speak_as::<$t>(&d, &c, make(c.sample_rate), lost.clone())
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
    Ok(stream)
}
fn listen_as<T: SizedSample>(
    d: &Device,
    c: &StreamConfig,
    line: Arc<Timeline>,
    mut ear: Ear,
    lost: Arc<AtomicBool>,
) -> Result<Stream, String>
where
    f32: FromSample<T>,
{
    let channels = c.channels as usize;
    // An input stream on an output device is the Windows loopback of what it plays.
    d.build_input_stream(
        c,
        move |data: &[T], _| {
            line.write(
                data.chunks_exact(channels)
                    .map(|f| ear.hear(stereo(channels, |i| f32::from_sample(f[i])))),
            );
        },
        move |_| lost.store(true, Relaxed),
        None,
    )
    .map_err(|e| e.to_string())
}
fn listen(
    key: &str,
    line: &Arc<Timeline>,
    center: &Arc<Meter>,
    sides: &Arc<Meter>,
    lost: &Arc<AtomicBool>,
) -> Result<Stream, String> {
    let d = lookup(key, false)?;
    let (c, f) = format(&d, false)?;
    if c.sample_rate != line.rate {
        return Err(OTHER_RATE.into());
    }
    macro_rules! go {
        ($t:ty) => {
            listen_as::<$t>(
                &d,
                &c,
                line.clone(),
                Ear::new(c.sample_rate, center.clone(), sides.clone()),
                lost.clone(),
            )
        };
    }
    let stream = match f {
        SampleFormat::I16 => go!(i16),
        SampleFormat::I32 => go!(i32),
        SampleFormat::I24 => go!(cpal::I24),
        _ => go!(f32),
    }
    .or_else(|_| go!(f32))?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

// One speaker with everything needed to notice that it is gone and to open it again.
struct Post {
    key: String,
    who: &'static str,
    streams: Vec<Stream>,
    lost: Arc<AtomicBool>,
    watch: Option<Watch>,
    meter: Arc<Meter>,
    side: Option<Side>,
    opened: u64,
    retry: u64,
    said: String,
}
struct Side {
    knob: Arc<Controls>,
    lane: Arc<AtomicU32>,
    cushion: Cushion,
}
impl Post {
    fn new(key: String, who: &'static str, meter: Arc<Meter>, side: Option<Side>) -> Self {
        Self {
            key,
            who,
            streams: Vec::new(),
            lost: Arc::default(),
            watch: None,
            meter,
            side,
            opened: 0,
            retry: 0,
            said: String::new(),
        }
    }
    fn open(
        &mut self,
        line: &Arc<Timeline>,
        room: &Arc<Meter>,
        gate: &Arc<Gate>,
    ) -> Result<(), String> {
        self.streams.clear();
        self.lost = Arc::default();
        self.watch = Watch::open(&self.key).ok();
        if let Some(side) = &self.side {
            let make = |rate: u32| -> Source {
                let mut player =
                    Player::new(line.clone(), rate, side.cushion.ms, side.knob.clone());
                let mut stage = Stage::new(rate, side.knob.meter.clone(), side.lane.load(Relaxed));
                let (line, gate) = (line.clone(), gate.clone());
                let (knob, lane) = (side.knob.clone(), side.lane.clone());
                Box::new(move |n, put| {
                    knob.meter.heartbeat.store(gate.now().max(1), Relaxed);
                    let open = !gate.stop.load(Relaxed);
                    let lane = lane.load(Relaxed);
                    player.render(line.elapsed(), n, |i, pair| {
                        put(i, stage.process(pair, lane, open))
                    });
                })
            };
            self.streams.push(speak(&self.key, &self.lost, &make)?);
        } else {
            // Windows sends no loopback packets while nothing plays. This silent stream
            // keeps them coming, and keeps a Bluetooth speaker awake between two scenes.
            let silence = |_: u32| -> Source {
                let (meter, gate) = (self.meter.clone(), gate.clone());
                Box::new(move |_, _| meter.heartbeat.store(gate.now().max(1), Relaxed))
            };
            self.streams.push(speak(&self.key, &self.lost, &silence)?);
            self.streams
                .push(listen(&self.key, line, &self.meter, room, &self.lost)?);
        }
        self.opened = gate.now();
        Ok(())
    }
    fn say(&mut self, text: String, tx: &Sender<Event>) {
        if self.said != text {
            self.said.clone_from(&text);
            let _ = tx.send(Event::Status(self.key.clone(), text));
        }
    }
    // Windows has stopped asking for sound without reporting an error.
    fn stalled(&self, now: u64) -> bool {
        now.saturating_sub(self.meter.heartbeat.load(Relaxed).max(self.opened)) >= STALL_MS
    }
}

pub fn run(plan: Plan, gate: &Arc<Gate>, tx: &Sender<Event>) -> Result<(), String> {
    let _apartment = Apartment::enter().map_err(|e| e.to_string())?;
    match plan.mode {
        Mode::Cinema(hall) => film(hall, plan.targets, gate, tx),
        Mode::Chime => ring(plan.targets, gate),
        _ => Err("Chế độ không hợp lệ.".into()),
    }
}

// Plays the same short sound on one speaker, so it can be found in the room.
fn ring(targets: Vec<(String, Arc<Controls>)>, gate: &Arc<Gate>) -> Result<(), String> {
    let lost = Arc::<AtomicBool>::default();
    let mut streams = Vec::new();
    for (key, knob) in &targets {
        let make = |rate: u32| -> Source {
            let mut stage = Stage::new(rate, knob.meter.clone(), 0);
            let (knob, gate) = (knob.clone(), gate.clone());
            let mut t = -CHIME_LEAD;
            Box::new(move |n, put| {
                let open = !gate.stop.load(Relaxed);
                let gain = knob.volume.load(Relaxed).min(100) as f32 / 100. / cinema::ROOM;
                for i in 0..n {
                    put(i, stage.process([gain * cinema::chime(t); 2], 0, open));
                    t += 1. / f64::from(rate);
                }
            })
        };
        streams.push(speak(key, &lost, &make)?);
    }
    let end = gate.now() + ((CHIME_LEAD + cinema::CHIME_SECS) * 1000.) as u64 + 250;
    while gate.now() < end {
        if gate.stop.load(Relaxed) {
            thread::sleep(Duration::from_millis(40));
            break;
        }
        if lost.load(Relaxed) {
            return Err("Mất kết nối với loa khi đang nghe thử.".into());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

fn film(
    hall: Hall,
    targets: Vec<(String, Arc<Controls>)>,
    gate: &Arc<Gate>,
    tx: &Sender<Event>,
) -> Result<(), String> {
    if targets.is_empty() || targets.len() != hall.lanes.len() {
        return Err("Cần ít nhất một loa bên trái hoặc bên phải.".into());
    }
    let mut keys: Vec<_> = targets.iter().map(|(key, _)| key.as_str()).collect();
    keys.push(&hall.center);
    keys.sort_unstable();
    if keys.windows(2).any(|w| w[0] == w[1]) {
        return Err("Một loa chỉ đứng được một vị trí.".into());
    }
    let rate = format(
        &lookup(&hall.center, false).map_err(|e| format!("Loa giữa: {e}"))?,
        false,
    )
    .map_err(|e| format!("Loa giữa: {e}"))?
    .0
    .sample_rate;
    let line = Arc::new(Timeline::new(rate, true));
    line.begin();
    let room = Arc::<Meter>::default();
    let center = hall.center.clone();
    let mut posts = vec![Post::new(hall.center, "Loa giữa", hall.level.clone(), None)];
    for ((key, knob), lane) in targets.into_iter().zip(hall.lanes) {
        let who = if lane.load(Relaxed) == 0 {
            "Loa trái"
        } else {
            "Loa phải"
        };
        let side = Side {
            knob: knob.clone(),
            lane,
            cushion: Cushion::default(),
        };
        posts.push(Post::new(key, who, knob.meter.clone(), Some(side)));
    }
    // The user is at the screen now, so a speaker that does not open is an error.
    // Later losses are repaired in the background without stopping the others.
    for post in &mut posts {
        if gate.stop.load(Relaxed) {
            return Ok(());
        }
        post.open(&line, &room, gate)
            .map_err(|e| format!("{}: {e}", post.who))?;
    }

    let mut note = "";
    let mut away = false;
    let mut slow = 0;
    let (mut head, mut fresh) = (0, 0);
    let (mut heard, mut wide) = (gate.now(), gate.now());
    loop {
        if gate.stop.load(Relaxed) {
            // Outputs fade within 20 ms of the stop flag.
            thread::sleep(Duration::from_millis(40));
            return Ok(());
        }
        let now = gate.now();
        let check = now >= slow;
        if check {
            slow = now + 1000;
        }
        for post in &mut posts {
            if post.streams.is_empty() {
                if now >= post.retry {
                    match post.open(&line, &room, gate) {
                        Ok(()) => {
                            let _ = tx.send(Event::Lost(post.key.clone(), false));
                        }
                        // The speaker is back, but waiting for it again would never help.
                        Err(e) if e == OTHER_RATE => return Err(e),
                        Err(_) => {
                            post.streams.clear();
                            post.retry = gate.now() + RETRY_MS;
                        }
                    }
                }
                continue;
            }
            let state = post.watch.as_ref().filter(|_| check).map(Watch::peek);
            if state == Some(None) || post.lost.load(Relaxed) || post.stalled(now) {
                post.streams.clear();
                post.watch = None;
                post.retry = gate.now() + RETRY_MS;
                post.meter.rms.store(0, Relaxed);
                let _ = tx.send(Event::Lost(post.key.clone(), true));
                continue;
            }
            if let Some(side) = &mut post.side {
                if side.cushion.grow(side.knob.underruns.load(Relaxed), now) {
                    post.retry = 0;
                    post.streams.clear();
                    continue;
                }
            }
            if let Some(Some((muted, level))) = state {
                post.meter.os.store((level * 100.).round() as u32, Relaxed);
                let text = if muted || level == 0. {
                    "Windows đang tắt tiếng loa này."
                } else {
                    ""
                };
                post.say(text.into(), tx);
            }
        }

        if line.head() != head {
            head = line.head();
            fresh = now;
        } else if now.saturating_sub(fresh) > 300 {
            hall.level.rms.store(0, Relaxed);
            room.rms.store(0, Relaxed);
        }
        let loud = |m: &Meter| f32::from_bits(m.rms.load(Relaxed)) > QUIET;
        if loud(&hall.level) {
            heard = now;
        }
        if loud(&room) || !loud(&hall.level) {
            wide = now;
        }
        if now.saturating_sub(heard) >= NAP_MS {
            return Err(
                "Không có tiếng phim trong 30 phút. Rạp đã tự tắt để loa được nghỉ.".into(),
            );
        }
        let waiting = now.saturating_sub(heard) >= 3000;
        if check {
            // Windows likes to move to a speaker that has just connected.
            away = waiting && glance().is_ok_and(|(main, _)| main.is_some_and(|id| id != center));
        }
        let text = if waiting && away {
            "Windows đang phát ra thiết bị khác. Hãy đổi đầu ra về loa giữa."
        } else if waiting {
            "Rạp đang bật. Chờ tiếng phim ở loa giữa."
        } else if now.saturating_sub(wide) >= 10_000 {
            "Rạp đang bật. Đoạn này chỉ có tiếng ở giữa."
        } else {
            "Rạp đang bật."
        };
        if text != note {
            note = text;
            let _ = tx.send(Event::Note(text.into()));
        }
        thread::sleep(Duration::from_millis(40));
    }
}
