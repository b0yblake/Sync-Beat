use std::sync::{
    atomic::{AtomicU64, Ordering::Relaxed},
    Arc,
};
use syncbeat::{
    engine::{Controls, Line, Meter, Timeline},
    mix::{Feed, Listener, Mixer},
};

// One hour of music in a few seconds, always with the same result. The output runs on a
// clock of its own that is a little too fast or too slow.
fn one_hour(rate: u32, ppm: i32, delay: u32) {
    let line = Arc::<Line>::default();
    let source = Arc::new(Timeline::new(48000));
    line.set(line.claim(), Some(source.clone()));
    let mut listener = Listener::new(source.clone(), false, Arc::default());
    listener.hear(&[0.; 2 * 2880]);
    let knob = Arc::new(Controls::new(delay));
    let meter = Arc::<Meter>::default();
    let feed = Feed {
        line,
        knob: knob.clone(),
        lane: None,
        number: 1,
        halt: Arc::<AtomicU64>::default(),
    };
    let mut mixer = Mixer::new(feed, rate, meter.clone());
    let (mut frames, mut worst) = (0u64, 0i32);
    let mut block = Vec::new();
    for k in 0..360_000u64 {
        let jitter = match k % 5 {
            0 => 64,
            1 => -32,
            2 => -64,
            _ => 0,
        };
        let end = (2880 + (k as i64) * 480 + jitter) as u64;
        block.clear();
        for i in source.head()..end {
            let x = if i % 64 < 32 { 0.2 } else { -0.2 };
            block.extend([x, -x]);
        }
        listener.hear(&block);
        let goal = (k + 1) * u64::from(rate) * (1_000_000 + ppm) as u64 / 100_000_000;
        block.resize((goal - frames) as usize * 2, 0.);
        mixer.fill(&mut block, k * 10, false);
        assert!(block.iter().all(|x| x.is_finite() && x.abs() <= 1.));
        frames = goal;
        if k > 6000 {
            worst = worst.max(knob.error_us.load(Relaxed).abs());
        }
    }
    println!(
        "{rate} Hz, {ppm} ppm, {frames} frames, largest error after a minute {worst} us, gaps {}, relocks {}, cushion {} ms, level {:.3}",
        knob.underruns.load(Relaxed),
        knob.resyncs.load(Relaxed),
        knob.cushion.load(Relaxed),
        meter.level()
    );
    assert!(worst < 1500);
    assert_eq!(knob.underruns.load(Relaxed), 0);
    assert_eq!(knob.resyncs.load(Relaxed), 0);
    assert!(meter.level() > 0.1);
}

// Separate tests, so that they run at the same time.
#[test]
#[ignore = "one hour of music, takes a while"]
fn hands_free_call_rate() {
    one_hour(16000, 350, 0);
}
#[test]
#[ignore = "one hour of music, takes a while"]
fn headphones_at_44100() {
    one_hour(44100, -450, 83);
}
#[test]
#[ignore = "one hour of music, takes a while"]
fn headphones_at_48000() {
    one_hour(48000, 125, 210);
}
#[test]
#[ignore = "one hour of music, takes a while"]
fn studio_output_at_96000() {
    one_hour(96000, -180, 440);
}
