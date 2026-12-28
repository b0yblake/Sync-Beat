// The outputs of this PC. Each open output has a thread of its own that opens it, plays,
// notices a loss and tries again, so a slow Bluetooth device never holds up the others.
use crate::system::{self, now_ms, Apartment, Knob, Priority};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{
        atomic::Ordering::{Acquire, Relaxed},
        mpsc::Sender,
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use syncbeat::{
    desk::{Backend, Cmd, Stream},
    engine::{valid_rate, Fade, Health, Line, Timeline},
    mix::{Feed, Listener, Mixer},
    prefs::Prefs,
    share::Output,
};
use wasapi::{
    AudioClient, AudioRenderClient, BufferFlags, DeviceEnumerator, DeviceEventCallbacks,
    DeviceEventRegistration, Direction, Handle, SampleType, StreamMode, WasapiError, WaveFormat,
};

type Res<T> = Result<T, WasapiError>;
const RETRY_MS: u64 = 1500;
const STALL_MS: u64 = 5000;

fn code(e: &WasapiError) -> i32 {
    match e {
        WasapiError::Windows(e) => e.code().0,
        WasapiError::EventTimeout => 0x102, // WAIT_TIMEOUT
        _ => -1,
    }
}
fn stereo(rate: u32) -> WaveFormat {
    WaveFormat::new(32, 32, SampleType::Float, rate as usize, 2, None)
}
const SHARED: StreamMode = StreamMode::EventsShared {
    autoconvert: true,
    buffer_duration_hns: 0,
};
const SILENT: BufferFlags = BufferFlags {
    data_discontinuity: false,
    silent: true,
    timestamp_error: false,
};

// An output that is running. The first buffer is silent.
struct Out {
    client: AudioClient,
    tx: AudioRenderClient,
    ready: Handle,
    rate: u32,
    size: u32,
}
impl Out {
    fn open(id: &str) -> Res<Self> {
        let dev = DeviceEnumerator::new()?.get_device(id)?;
        let mut client = dev.get_iaudioclient()?;
        let rate = client.get_mixformat()?.get_samplespersec();
        if !valid_rate(rate) {
            return Err(WasapiError::UnsupportedFormat);
        }
        client.initialize_client(&stereo(rate), Direction::Render, SHARED, None)?;
        let ready = client.set_get_eventhandle()?;
        let size = client.get_buffer_size()?;
        let tx = client.get_audiorenderclient()?;
        tx.write_to_device(&vec![0; size as usize * 8], Some(SILENT))?;
        client.start_stream()?;
        Ok(Self {
            client,
            tx,
            ready,
            rate,
            size,
        })
    }
    fn space(&self) -> Res<usize> {
        Ok(self.client.get_available_space_in_frames()?.min(self.size) as usize)
    }
    fn ms(&self) -> u32 {
        self.size * 1000 / self.rate
    }
}

// Runs one stream until its owner lets go of it.
fn stream(
    name: &str,
    run: impl Fn(&Health) -> Res<()> + Send + 'static,
) -> (Stream, Option<JoinHandle<()>>) {
    let health = Arc::<Health>::default();
    let h = health.clone();
    let work = move || {
        let Ok(_com) = Apartment::enter() else {
            return h.failed(-1);
        };
        let _fast = Priority::audio();
        while let Err(e) = run(&h) {
            h.failed(code(&e));
            for _ in 0..RETRY_MS / 50 {
                if h.stop.load(Acquire) {
                    return;
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
        h.open.store(false, Relaxed);
    };
    let thread = thread::Builder::new().name(name.into()).spawn(work).ok();
    if thread.is_none() {
        health.failed(-1);
    }
    (Stream(health), thread)
}

fn speak(id: &str, feed: &Feed, h: &Health) -> Res<()> {
    let out = Out::open(id)?;
    let mut mixer = Mixer::new(feed.clone(), out.rate, h.meter.clone());
    let mut pcm = vec![0f32; out.size as usize * 2];
    let mut raw = vec![0u8; out.size as usize * 8];
    h.opened(out.rate, out.ms());
    let mut alive = now_ms();
    let mut left = (Fade::STOP_MS * u64::from(out.rate) / 1000) as usize + out.size as usize;
    loop {
        let stop = h.stop.load(Acquire);
        if !system::wait_any(&[out.ready.as_handle()], 200) {
            if stop {
                return Ok(());
            }
            if now_ms() - alive >= STALL_MS {
                return Err(WasapiError::EventTimeout);
            }
            continue;
        }
        alive = now_ms();
        let n = out.space()?;
        mixer.fill(&mut pcm[..n * 2], alive, stop);
        for (bytes, x) in raw.as_chunks_mut().0.iter_mut().zip(&pcm[..n * 2]) {
            *bytes = x.to_le_bytes();
        }
        out.tx.write_to_device(&raw[..n * 8], None)?;
        if stop {
            // The faded end has to leave the buffer before the output closes.
            if left <= n {
                return out.client.stop_stream();
            }
            left -= n;
        }
    }
}

// Where the music of the lead is picked up.
struct Tap {
    client: AudioClient,
    ready: Handle,
    rate: u32,
}
impl Tap {
    // Everything that goes to this output, before its volume.
    fn output(id: &str, rate: u32) -> Res<Self> {
        let dev = DeviceEnumerator::new()?.get_device(id)?;
        Self::new(dev.get_iaudioclient()?, rate)
    }
    // Everything that other programs play, wherever it goes. For drivers that do not let
    // anybody listen to their output.
    fn programs() -> Res<Self> {
        let us = std::process::id();
        Self::new(
            AudioClient::new_application_loopback_client(us, false)?,
            48000,
        )
    }
    fn new(mut client: AudioClient, rate: u32) -> Res<Self> {
        client.initialize_client(&stereo(rate), Direction::Capture, SHARED, None)?;
        let ready = client.set_get_eventhandle()?;
        Ok(Self {
            client,
            ready,
            rate,
        })
    }
}
pub fn listen(id: &str, line: &Line, ticket: u32, film: bool, h: &Health) -> Res<()> {
    // Without a stream of its own Windows sends nothing while no program plays. This one is
    // silent. It also keeps a Bluetooth device awake between two songs.
    let hush = Out::open(id)?;
    let meter = DeviceEnumerator::new()?
        .get_device(id)?
        .get_audiometerinformation()?;
    // If this way fails, the next attempt goes the other way.
    let detour = h.detour.fetch_xor(true, Relaxed);
    let tap = if detour {
        Tap::programs()?
    } else {
        Tap::output(id, hush.rate)?
    };
    let rx = tap.client.get_audiocaptureclient()?;
    let history = Arc::new(Timeline::new(tap.rate));
    let mut listener = Listener::new(history.clone(), film, h.meter.clone());
    let mut raw = vec![0u8; tap.rate as usize * 8];
    let mut pcm = vec![0f32; tap.rate as usize * 2];
    let zeros = vec![0u8; hush.size as usize * 8];
    tap.client.start_stream()?;
    h.detour.store(detour, Relaxed);
    line.set(ticket, Some(history));
    h.opened(tap.rate, hush.ms());

    let events = [hush.ready.as_handle(), tap.ready.as_handle()];
    let (mut alive, mut got, mut checked) = (now_ms(), now_ms(), 0);
    loop {
        let woken = system::wait_any(&events, 200);
        if h.stop.load(Acquire) {
            let _ = tap.client.stop_stream();
            return hush.client.stop_stream();
        }
        let now = now_ms();
        if woken {
            alive = now;
        } else if now - alive >= STALL_MS {
            return Err(WasapiError::EventTimeout);
        }
        let n = hush.space()?;
        hush.tx.write_to_device(&zeros[..n * 8], Some(SILENT))?;
        while rx.get_next_packet_size()?.is_some_and(|n| n > 0) {
            let n = rx.read_from_device(&mut raw)?.0 as usize * 2;
            for (x, bytes) in pcm[..n].iter_mut().zip(raw.as_chunks().0) {
                *x = f32::from_le_bytes(*bytes);
            }
            listener.hear(&pcm[..n]);
            got = now;
        }
        if now - checked < 250 {
            continue;
        }
        checked = now;
        if now - got > 300 {
            h.meter.rms.store(0, Relaxed);
        }
        if h.misses(meter.get_peak_value()?) {
            h.detour.store(!detour, Relaxed);
            return Err(WasapiError::ClientNotInit);
        }
    }
}

pub struct Windows {
    all: DeviceEnumerator,
    knobs: BTreeMap<String, Knob>,
    folder: Option<PathBuf>,
    log: Option<File>,
    threads: Vec<JoinHandle<()>>,
    _calls: Option<DeviceEventRegistration>,
}
pub fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("SyncBeat"))
}
// For the log, from places that have no Windows value at hand.
pub fn note(text: &str) {
    if let Some(mut log) = folder().and_then(|dir| open_log(&dir).ok()) {
        let _ = writeln!(log, "{} {text}", system::clock());
    }
}
fn open_log(dir: &std::path::Path) -> std::io::Result<File> {
    fs::create_dir_all(dir)?;
    let path = dir.join("log.txt");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        fs::rename(&path, dir.join("log-old.txt"))?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}
impl Windows {
    // Windows calls from a thread of its own when a device comes or goes. That only sends
    // a message here.
    pub fn new(wake: Sender<Cmd>) -> Res<Self> {
        let all = DeviceEnumerator::new()?;
        let mut calls = DeviceEventCallbacks::new();
        let tx = wake.clone();
        calls.set_device_state_callback(move |_, _| drop(tx.send(Cmd::Devices)));
        let tx = wake.clone();
        calls.set_device_added_callback(move |_| drop(tx.send(Cmd::Devices)));
        let tx = wake.clone();
        calls.set_device_removed_callback(move |_| drop(tx.send(Cmd::Devices)));
        calls.set_default_device_callback(move |_, _, _| drop(wake.send(Cmd::Devices)));
        let calls = all.register_notification_callback(calls).ok();
        let folder = folder();
        let mut windows = Self {
            log: folder.as_ref().and_then(|dir| open_log(dir).ok()),
            all,
            knobs: BTreeMap::new(),
            folder,
            threads: Vec::new(),
            _calls: calls,
        };
        windows.note(&format!(
            "SyncBeat {} on Windows {}",
            syncbeat::VERSION,
            system::build()
        ));
        Ok(windows)
    }
    fn keep(&mut self, (stream, thread): (Stream, Option<JoinHandle<()>>)) -> Stream {
        self.threads.retain(|t| !t.is_finished());
        self.threads.extend(thread);
        stream
    }
    fn knob<T>(
        &mut self,
        id: &str,
        turn: impl Fn(&Knob) -> winapi_rs::core::Result<T>,
    ) -> Option<T> {
        if !self.knobs.contains_key(id) {
            let dev = self.all.get_device(id).ok()?;
            let knob = Knob::new(dev.as_immdevice()).ok()?;
            self.knobs.insert(id.into(), knob);
        }
        let result = turn(&self.knobs[id]);
        if result.is_err() {
            self.knobs.remove(id);
        }
        result.ok()
    }
}
impl Backend for Windows {
    fn outputs(&mut self) -> Option<Vec<Output>> {
        let list = self.all.get_device_collection(Direction::Render).ok()?;
        let mut outputs = Vec::new();
        for i in 0..list.get_nbr_devices().ok()? {
            // One that has just gone is simply left out.
            let Ok(dev) = list.get_device_at_index(i) else {
                continue;
            };
            if let Ok(id) = dev.get_id() {
                outputs.push(system::describe(id, dev.as_immdevice()));
            }
        }
        self.knobs
            .retain(|id, _| outputs.iter().any(|o| o.id == *id));
        Some(outputs)
    }
    fn main(&mut self) -> Option<String> {
        let dev = self.all.get_default_device(Direction::Render).ok()?;
        dev.get_id().ok()
    }
    fn set_main(&mut self, id: &str) -> Result<(), i32> {
        system::set_main(id).map_err(|e| e.code().0)
    }
    fn volume(&mut self, id: &str) -> Option<(u32, bool)> {
        self.knob(id, Knob::get)
    }
    fn set_volume(&mut self, id: &str, percent: u32) {
        self.knob(id, |k| {
            k.set(percent)?;
            k.unmute()
        });
    }
    fn unmute(&mut self, id: &str) {
        self.knob(id, Knob::unmute);
    }
    fn peak(&mut self, id: &str) -> f32 {
        self.knob(id, Knob::peak).unwrap_or(0.)
    }
    fn listen(&mut self, id: &str, line: Arc<Line>, film: bool) -> Stream {
        let (id, ticket) = (id.to_owned(), line.claim());
        self.keep(stream("SyncBeat lead", move |h| {
            let end = listen(&id, &line, ticket, film, h);
            line.set(ticket, None);
            end
        }))
    }
    fn speak(&mut self, id: &str, feed: Feed) -> Stream {
        let id = id.to_owned();
        self.keep(stream("SyncBeat copy", move |h| speak(&id, &feed, h)))
    }
    fn note(&mut self, text: &str) {
        if let Some(log) = &mut self.log {
            let _ = writeln!(log, "{} {text}", system::clock());
        }
    }
    fn save(&mut self, prefs: &Prefs) {
        let Some(dir) = &self.folder else { return };
        if let Err(e) = prefs.save(&dir.join("settings.json")) {
            self.note(&format!("settings not saved: {:?}", e.kind()));
        }
    }
}
impl Drop for Windows {
    // All streams have been told to stop. Give them the time to fade out, but never wait for
    // a device that does not answer.
    fn drop(&mut self) {
        for _ in 0..60 {
            if self.threads.iter().all(|t| t.is_finished()) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}
