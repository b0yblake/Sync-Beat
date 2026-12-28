// The only test on a real Windows output. It plays a tone at -80 dBFS, which nobody can
// hear, and never changes a volume or the main output.
#![cfg(windows)]
#![allow(dead_code)]
#[path = "../src/sound.rs"]
mod sound;
#[path = "../src/system.rs"]
mod system;
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering::Acquire, Ordering::Relaxed},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use syncbeat::{
    desk::{Backend, Stream},
    engine::{Controls, Line, Timeline},
    mix::Feed,
};

const LOUD: f32 = 1e-4;
fn feed(line: &Arc<Line>) -> Feed {
    Feed {
        line: line.clone(),
        knob: Arc::new(Controls::new(0)),
        lane: None,
        number: 1,
        halt: Arc::<AtomicU64>::default(),
    }
}
// Writes a tone the way a capture does, ten milliseconds at a time.
fn tone(seconds: u64) -> (Arc<Line>, thread::JoinHandle<()>) {
    let line = Arc::<Line>::default();
    let t = Arc::new(Timeline::new(48000));
    line.set(line.claim(), Some(t.clone()));
    let work = thread::spawn(move || {
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(seconds) {
            let end = (begun.elapsed().as_millis() as u64 / 10 + 1) * 480;
            t.write((t.head()..end).map(|i| {
                let x = (i as f32 * 440. * std::f32::consts::TAU / 48000.).sin();
                [LOUD * x; 2]
            }));
            thread::sleep(Duration::from_millis(3));
        }
    });
    (line, work)
}
fn until(what: &str, ready: impl Fn() -> bool) -> Duration {
    let begun = Instant::now();
    while !ready() {
        assert!(
            begun.elapsed() < Duration::from_secs(8),
            "waiting for {what}"
        );
        thread::sleep(Duration::from_millis(5));
    }
    begun.elapsed()
}
fn open(s: &Stream) -> bool {
    s.0.open.load(Acquire)
}
fn windows() -> (sound::Windows, String) {
    let (tx, _rx) = mpsc::channel();
    let mut w = sound::Windows::new(tx).unwrap();
    let main = w.main().expect("this PC has no output");
    (w, main)
}
fn quiet_home() {
    let home = std::env::temp_dir().join(format!("syncbeat-device-{}", std::process::id()));
    std::env::set_var("LOCALAPPDATA", home);
}

#[test]
#[ignore = "needs a Windows output, plays a tone that cannot be heard"]
fn what_plays_here_arrives_there() {
    let _com = system::Apartment::enter().unwrap();
    quiet_home();
    let (mut w, main) = windows();
    let outputs = w.outputs().unwrap();
    let list = syncbeat::share::devices(&outputs);
    println!(
        "{} outputs, {} devices, main is {:?}",
        outputs.len(),
        list.len(),
        syncbeat::share::owner(&list, &main).map(|d| d.kind)
    );
    assert!(outputs.iter().any(|o| o.id == main && !o.name.is_empty()));
    let before = w.volume(&main).unwrap();

    let (line, work) = tone(8);
    let f = feed(&line);
    let knob = f.knob.clone();
    let out = w.speak(&main, f);
    println!("output opened in {:?}", until("the output", || open(&out)));
    let heard = Arc::<Line>::default();
    let tap = w.listen(&main, heard.clone(), false);
    println!(
        "capture opened in {:?}",
        until("the capture", || open(&tap))
    );
    let sound = || tap.0.meter.level() > LOUD * 0.1;
    println!("sound arrives after {:?}", until("sound", sound));
    let history = heard.get().unwrap();
    let (from, begun) = (history.head(), Instant::now());
    thread::sleep(Duration::from_secs(3));
    let rate = (history.head() - from) as f64 / begun.elapsed().as_secs_f64();
    println!(
        "captured {rate:.0} frames per second of {}, level {:.6}, output {} Hz with {} ms, gaps {}, relocks {}",
        history.rate,
        tap.0.meter.level(),
        out.0.rate.load(Relaxed),
        out.0.buffer_ms.load(Relaxed),
        knob.underruns.load(Relaxed),
        knob.resyncs.load(Relaxed),
    );
    assert!((rate / f64::from(history.rate) - 1.).abs() < 0.02);
    assert!(sound());
    assert_eq!(knob.resyncs.load(Relaxed), 0);
    assert!(!tap.0.detour.load(Relaxed));

    // Letting go closes both within a moment.
    let ends = [out.0.clone(), tap.0.clone()];
    drop((out, tap));
    let closed = || ends.iter().all(|h| !h.open.load(Acquire));
    println!("closed after {:?}", until("the end", closed));
    work.join().unwrap();
    assert_eq!(w.volume(&main).unwrap(), before);
    assert_eq!(w.main().unwrap(), main);
}
#[test]
#[ignore = "needs a Windows output, plays a tone that cannot be heard"]
fn the_other_way_hears_all_programs_but_not_us() {
    let _com = system::Apartment::enter().unwrap();
    quiet_home();
    let (mut w, main) = windows();
    // Windows leaves out a program together with everything that it has started. So the
    // one that listens is started by the one that plays.
    if std::env::var_os("SYNCBEAT_CHILD").is_none() {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("the_other_way_hears_all_programs_but_not_us")
            .env("SYNCBEAT_CHILD", "1")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut lines = lines.by_ref().map_while(Result::ok);
        println!("{}", lines.find(|l| l.contains("our own tone")).unwrap());
        let (line, work) = tone(26);
        let _out = w.speak(&main, feed(&line));
        lines
            .filter(|l| l.contains("another program") || l.contains("the copy"))
            .for_each(|l| println!("{l}"));
        assert!(child.wait().unwrap().success());
        return work.join().unwrap();
    }
    let line = Arc::<Line>::default();
    let ticket = line.claim();
    let health = Arc::<syncbeat::engine::Health>::default();
    health.detour.store(true, Relaxed);
    let work = {
        let (h, line, main) = (health.clone(), line.clone(), main.clone());
        thread::spawn(move || {
            let _com = system::Apartment::enter().unwrap();
            let _fast = system::Priority::audio();
            sound::listen(&main, &line, ticket, false, &h).map_err(|e| e.to_string())
        })
    };
    until("the capture", || health.open.load(Acquire));
    let level = || health.meter.level();
    // Our own tone must not come back, that would be a loop.
    let (own, tone) = tone(2);
    let out = w.speak(&main, feed(&own));
    until("our tone", || out.0.meter.level() > LOUD * 0.1);
    thread::sleep(Duration::from_millis(800));
    println!("our own tone: {:.7}", level());
    assert!(level() < LOUD * 0.05);
    tone.join().unwrap();
    drop(out);
    let after = until("the tone of another program", || level() > LOUD * 0.3);
    println!("another program: {:.6} after {after:?}", level());

    // The whole way with the clocks of Windows: pick up, keep in step, play.
    let f = feed(&line);
    let knob = f.knob.clone();
    let copy = w.speak(&main, f);
    until("the copy", || copy.0.meter.level() > LOUD * 0.3);
    thread::sleep(Duration::from_secs(5));
    let mut worst = 0;
    for _ in 0..150 {
        thread::sleep(Duration::from_millis(100));
        worst = worst.max(knob.error_us.load(Relaxed).abs());
        assert!(copy.0.meter.level() > LOUD * 0.3);
    }
    let read = |x: &std::sync::atomic::AtomicU32| x.load(Relaxed);
    println!(
        "the copy: {:.6}, largest error {worst} us, drift {} ppm, cushion {} ms, gaps {}, relocks {}",
        copy.0.meter.level(),
        knob.drift.load(Relaxed),
        read(&knob.cushion),
        read(&knob.underruns),
        read(&knob.resyncs),
    );
    assert!(worst < 5000);
    assert_eq!(read(&knob.resyncs), 0);
    drop(copy);
    health.stop.store(true, Relaxed);
    work.join().unwrap().unwrap();
}
#[test]
#[ignore = "needs a Windows output, asks for the one that is in use already"]
fn the_main_output_can_be_chosen() {
    let _com = system::Apartment::enter().unwrap();
    quiet_home();
    let (mut w, main) = windows();
    let begun = Instant::now();
    assert_eq!(w.set_main(&main), Ok(()));
    println!("Windows agreed after {:?}", begun.elapsed());
    assert_eq!(w.main().as_ref(), Some(&main));
    // An output that does not exist is refused and changes nothing.
    let nowhere = "{0.0.0.00000000}.{00000000-0000-0000-0000-000000000000}";
    let refused = w.set_main(nowhere).unwrap_err();
    println!("and refused another one with {refused:#010x}");
    assert_eq!(w.main(), Some(main));
}
