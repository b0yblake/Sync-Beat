// The path of the sound from the lead to a copy, block by block.
use std::sync::{
    atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
    Arc,
};
use syncbeat::{
    engine::{Controls, Fade, Line, Meter, Timeline},
    mix::{Feed, Listener, Mixer},
};

struct Path {
    line: Arc<Line>,
    listener: Listener,
    halt: Arc<AtomicU64>,
    knob: Arc<Controls>,
    mixer: Mixer,
    meter: Arc<Meter>,
    rates: (usize, usize),
    now: u64,
    n: usize,
    heard: Vec<f32>,
}
fn source(line: &Line, rate: u32, film: bool) -> Listener {
    let t = Arc::new(Timeline::new(rate));
    line.set(line.claim(), Some(t.clone()));
    Listener::new(t, film, Arc::default())
}
impl Path {
    fn new(input: u32, output: u32, lane: Option<u32>) -> Self {
        let line = Arc::<Line>::default();
        let halt = Arc::<AtomicU64>::default();
        let knob = Arc::new(Controls::new(0));
        let meter = Arc::<Meter>::default();
        let feed = Feed {
            line: line.clone(),
            knob: knob.clone(),
            lane: lane.map(|n| Arc::new(AtomicU32::new(n))),
            number: 3,
            halt: halt.clone(),
        };
        Self {
            listener: source(&line, input, lane.is_some()),
            mixer: Mixer::new(feed, output, meter.clone()),
            line,
            halt,
            knob,
            meter,
            rates: (input as usize, output as usize),
            now: 5_000_000,
            n: 0,
            heard: Vec::new(),
        }
    }
    // Ten milliseconds of the film in.
    fn hear(&mut self, film: impl Fn(f32) -> [f32; 2]) {
        self.heard.clear();
        for _ in 0..self.rates.0 / 100 {
            self.heard.extend(film(self.n as f32 / self.rates.0 as f32));
            self.n += 1;
        }
        self.listener.hear(&self.heard);
    }
    // Ten milliseconds out.
    fn play(&mut self) -> Vec<f32> {
        let mut out = vec![9.; self.rates.1 / 100 * 2];
        self.mixer.fill(&mut out, self.now, false);
        out
    }
    fn block(&mut self, film: impl Fn(f32) -> [f32; 2]) -> Vec<f32> {
        self.hear(film);
        let out = self.play();
        self.now += 10;
        out
    }
}
fn tone(t: f32) -> [f32; 2] {
    let x = (std::f32::consts::TAU * 440. * t).sin();
    [0.8 * x, 0.4 * x]
}
fn peak(block: &[f32], ch: usize) -> f32 {
    let one = block.iter().skip(ch).step_by(2);
    one.fold(0., |a, x| a.max(x.abs()))
}

#[test]
fn a_copy_is_as_loud_as_the_original() {
    for (input, output) in [
        (48000, 48000),
        (44100, 48000),
        (48000, 44100),
        (96000, 16000),
    ] {
        let mut p = Path::new(input, output, None);
        let mut rise = Vec::new();
        for _ in 0..80 {
            rise.push(peak(&p.block(tone), 0));
        }
        // It comes in softly and stays at the level of the original, never above it.
        assert!(rise[10] < 0.25, "{rise:?}");
        assert!(rise.iter().all(|x| *x < 0.82));
        let out: Vec<f32> = (0..50).flat_map(|_| p.block(tone)).collect();
        assert!((peak(&out, 0) - 0.8).abs() < 0.01);
        assert!((peak(&out, 1) - 0.4).abs() < 0.01);
        assert!((p.meter.level() - 0.566).abs() < 0.02);
        assert_eq!(p.knob.underruns.load(Relaxed), 0);
    }
}
#[test]
fn stop_and_halt_end_in_silence_without_a_click() {
    for halt in [false, true] {
        let mut p = Path::new(48000, 48000, None);
        for _ in 0..100 {
            p.block(tone);
        }
        let mut out = vec![0.; 960 * 6];
        if halt {
            p.halt.store(2, Relaxed);
            assert!(!p.mixer.halted(), "an older session");
            p.halt.store(3, Relaxed);
        }
        p.mixer.fill(&mut out, p.now, !halt);
        let jump = out.chunks(2).zip(out[2..].chunks(2));
        assert!(jump.clone().all(|(a, b)| (a[0] - b[0]).abs() < 0.06));
        let after = Fade::STOP_MS as usize * 48 * 2;
        assert!(out[after..].iter().all(|x| *x == 0.), "still sounds");
        assert!(out[..960].iter().any(|x| x.abs() > 0.2));
    }
}
#[test]
fn another_source_takes_over_without_a_new_output() {
    let mut p = Path::new(48000, 48000, None);
    for _ in 0..100 {
        p.block(tone);
    }
    // The lead is gone. Silence, then another one with another rate.
    p.line.claim();
    for _ in 0..20 {
        assert!(p.block(tone).iter().all(|x| *x == 0.));
    }
    p.listener = source(&p.line, 44100, false);
    p.rates.0 = 44100;
    let out: Vec<f32> = (0..100).flat_map(|_| p.block(tone)).collect();
    assert!((peak(&out[9600..], 0) - 0.8).abs() < 0.01);
    assert!(out.iter().all(|x| x.abs() < 0.82));
}
// A Bluetooth driver may hand over or take several blocks at once.
#[test]
fn uneven_devices_settle_at_once() {
    for (lead, copy) in [
        (1, 4),
        (4, 1),
        (1, 8),
        (8, 1),
        (5, 5),
        (3, 7),
        (10, 6),
        (1, 12),
        (12, 1),
        (10, 10),
    ] {
        let mut p = Path::new(48000, 44100, None);
        let (mut trouble, mut last) = (0, 0);
        for k in 0..12_000 {
            if k % lead == 0 {
                (0..lead).for_each(|_| p.hear(|_| [0.2; 2]));
            }
            if k % copy == 0 {
                (0..copy).for_each(|_| drop(p.play()));
            }
            p.now += 10;
            let now = p.knob.underruns.load(Relaxed) + p.knob.resyncs.load(Relaxed);
            if now != trouble {
                (trouble, last) = (now, k * 10);
            }
        }
        println!(
            "{}0 ms in, {}0 ms out: {trouble} gaps, the last after {last} ms, cushion {} ms",
            lead,
            copy,
            p.knob.cushion.load(Relaxed)
        );
        // All of it while the sound is still coming in softly.
        assert!(trouble <= 5 && last <= 500);
    }
}
#[test]
fn nothing_strange_comes_out() {
    let mut p = Path::new(48000, 44100, None);
    for k in 0..300 {
        let out = p.block(|t| match k % 4 {
            0 => [f32::NAN, f32::INFINITY],
            1 => [1e20, -1e20],
            _ => tone(t),
        });
        assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.));
    }
}
#[test]
fn each_side_of_the_room_gets_its_own_sound() {
    for (lane, film, loud) in [
        (0, [0.5, 0.], true),
        (1, [0.5, 0.], false),
        (1, [0., 0.5], true),
        (0, [0.5, 0.5], false), // speech, stays in the center
    ] {
        let mut p = Path::new(48000, 48000, Some(lane));
        let play = |t: f32| {
            tone(t)
                .map(|x| x / 0.8)
                .map(|x: f32| x.signum() * x.abs().min(1.))
        };
        let mix = |t: f32| [play(t)[0] * film[0], play(t)[0] * film[1]];
        for _ in 0..150 {
            p.block(mix);
        }
        let out: Vec<f32> = (0..50).flat_map(|_| p.block(mix)).collect();
        // Both channels of a speaker get the same.
        assert!(out.chunks(2).all(|x| x[0] == x[1]));
        let level = peak(&out, 0);
        assert_eq!(level > 0.4, loud, "lane {lane} film {film:?}: {level}");
        assert!(loud || level < 0.01, "lane {lane} film {film:?}: {level}");
    }
}
