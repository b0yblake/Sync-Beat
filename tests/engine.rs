use std::{
    f64::consts::TAU,
    sync::{atomic::Ordering::Relaxed, Arc},
};
use syncbeat::engine::*;
fn create(input: u32, output: u32) -> (Arc<Timeline>, Arc<Controls>, Player) {
    let t = Arc::new(Timeline::new(input));
    let c = Arc::new(Controls::new(0));
    c.cushion.store(60, Relaxed);
    (t.clone(), c.clone(), Player::new(t, output, c))
}
#[test]
fn silence_does_not_repeat_stale_data() {
    let (t, c, mut p) = create(48000, 48000);
    t.write(std::iter::repeat_n([0.6; 2], 7200));
    for k in 0..200 {
        p.render(k as f64 * 0.01, 480, |_, x| {
            if k > 8 {
                assert_eq!(x, [0.; 2]);
            }
        });
    }
    assert!(c.underruns.load(Relaxed) <= 1);
    let mut last = 0.;
    for k in 200..230 {
        t.write(std::iter::repeat_n([0.3; 2], 480));
        p.render(k as f64 * 0.01, 480, |_, x| last = x[0]);
    }
    assert!((last - 0.3).abs() < 1e-3);
}
#[test]
fn drift_and_jitter() {
    for (rate, ppm) in [(44100, -350.), (48000, 420.), (16000, 200.), (96000, -270.)] {
        let (t, c, mut p) = create(48000, rate);
        t.write(std::iter::repeat_n([0.; 2], 2880));
        for i in 0..12000 {
            let ideal = match i % 5 {
                0 => 0.001,
                1 => -0.001,
                _ => 0.,
            };
            let upto =
                2880 + ((i as f64 * 0.01 * (1. + ppm * 1e-6) + ideal) * 48000.).round() as u64;
            t.write((t.head()..upto).map(|_| [0.15, -0.15]));
            p.render(i as f64 * 0.01, rate as usize / 100, |_, _| {});
        }
        println!(
            "{rate} Hz simulated {ppm} ppm, controller {} ppm, residual {} us",
            c.drift.load(Relaxed),
            c.error_us.load(Relaxed)
        );
        assert!((c.drift.load(Relaxed) as f64 - ppm).abs() < 60.);
        assert!(c.error_us.load(Relaxed).abs() < 900);
        assert_eq!(c.underruns.load(Relaxed), 0);
        assert_eq!(c.resyncs.load(Relaxed), 0);
    }
}
#[test]
fn rejects_aliases() {
    for freq in [1000., 11000.] {
        let (t, _, mut p) = create(48000, 16000);
        let (mut power, mut n) = (0f64, 0);
        for k in 0..100 {
            let from = t.head();
            t.write((from..from + 480).map(|i| [(TAU * freq * i as f64 / 48000.).sin() as f32; 2]));
            p.render(k as f64 * 0.01, 160, |_, y| {
                if k >= 20 {
                    power += f64::from(y[0] * y[0]);
                    n += 1;
                }
            });
        }
        let rms = (power / f64::from(n)).sqrt();
        println!("{freq} Hz → 16 kHz RMS {rms}");
        if freq > 8000. {
            assert!(rms < 0.001)
        } else {
            assert!(rms > 0.69)
        }
    }
}
// Outputs with different rates and delays play the same moment at the right time.
#[test]
fn delays_are_exact_at_every_rate() {
    for (rate, delay) in [
        (8000, 0),
        (16000, 17),
        (44100, 90),
        (48000, 255),
        (96000, 550),
        (192000, 600),
    ] {
        let t = Arc::new(Timeline::new(44100));
        let c = Arc::new(Controls::new(delay));
        c.cushion.store(60, Relaxed);
        let mut p = Player::new(t.clone(), rate, c.clone());
        let click = 44100;
        let mut peak = (0., 0);
        for i in 0..200usize {
            let from = t.head();
            t.write((from..from + 441).map(|i| if i == click { [1., -1.] } else { [0.; 2] }));
            p.render(i as f64 * 0.01, rate as usize / 100, |j, [l, r]| {
                assert_eq!(l, -r);
                if l > peak.0 {
                    peak = (l, i * rate as usize / 100 + j);
                }
            });
        }
        // The head is 10 ms ahead when a block is asked for.
        let ms = peak.1 as f64 * 1000. / rate as f64 - 1000.;
        println!("{rate} Hz: {ms:.3} ms, wanted {} ms", 50 + delay);
        assert!((ms - 50. - delay as f64).abs() < 0.15);
        assert!(peak.0 > 0.1);
    }
}
#[test]
fn outputs_are_independent_and_catch_up() {
    let (t, c, mut a) = create(48000, 44100);
    let z = Arc::new(Controls::new(0));
    let mut b = Player::new(t.clone(), 48000, z.clone());
    for i in 0..500 {
        t.write(std::iter::repeat_n(
            if i < 200 { [0.4; 2] } else { [-0.4; 2] },
            480,
        ));
        if i == 150 {
            c.delay.store(190, Relaxed);
        }
        a.render(i as f64 / 100., 441, |_, _| {});
        // This one is stuck for a while.
        if !(30..460).contains(&i) {
            b.render(i as f64 / 100., 480, |_, x| {
                if i > 461 {
                    assert!(x[0] < -0.39);
                }
            });
        }
    }
    assert_eq!(z.resyncs.load(Relaxed), 1);
    assert_eq!(c.resyncs.load(Relaxed), 1);
    assert_eq!(c.underruns.load(Relaxed), 0);
}
#[test]
fn reserve_grows_at_the_start_and_for_an_output_that_keeps_running_dry() {
    let knob = Controls::new(0);
    let ms = || knob.cushion.load(Relaxed);
    let mut c = Cushion::default();
    // Gaps from before it was opened again do not count.
    knob.underruns.store(7, Relaxed);
    c.check(&knob, 1000);
    c.check(&knob, 1010);
    assert_eq!(ms(), Cushion::START);
    let mut gap = |at: u64| {
        knob.underruns.fetch_add(1, Relaxed);
        c.check(&knob, at);
        c.check(&knob, at + 10);
        ms()
    };
    assert_eq!(gap(1200), Cushion::START + 20);
    // One now and then is not the fault of the output. Two in a row are.
    for minutes in 1..200 {
        assert_eq!(gap(1200 + minutes * 60_000), Cushion::START + 20);
    }
    assert_eq!(gap(200 * 60_000), Cushion::START + 40);
    for i in 1..20 {
        gap(200 * 60_000 + i * 1000);
    }
    assert_eq!(ms(), Cushion::MAX);
}
#[test]
fn an_old_source_cannot_replace_a_new_one() {
    let line = Line::default();
    let old = line.claim();
    line.set(old, Some(Arc::new(Timeline::new(44100))));
    let new = line.claim();
    assert!(line.get().is_none());
    line.set(new, Some(Arc::new(Timeline::new(48000))));
    line.set(old, None);
    assert_eq!(line.get().unwrap().rate, 48000);
}
#[test]
fn a_capture_that_hears_nothing_tries_the_other_way_once() {
    let h = Health::default();
    let sound = |x: f32| h.meter.rms.store(x.to_bits(), Relaxed);
    let tries = |shown: f32, checks: u32| (0..checks).filter(|_| h.misses(shown)).count();
    // Nothing plays, or short sounds between pauses.
    assert_eq!(tries(0., 100), 0);
    for _ in 0..20 {
        assert_eq!(tries(0.5, 9), 0);
        assert_eq!(tries(0., 1), 0);
    }
    // It goes the other way, and the sound is there.
    assert_eq!(tries(0.5, 10), 1);
    sound(0.1);
    assert_eq!(tries(0.5, 100), 0);
    assert!(!h.barred());
    // Neither way works. It stays where it is and says so while something plays.
    sound(0.);
    assert_eq!(tries(0.5, 19), 1);
    assert!(!h.barred());
    assert_eq!(tries(0.5, 100), 0);
    assert!(h.barred());
    assert_eq!(tries(0., 1), 0);
    assert!(!h.barred());
    assert_eq!(tries(0.5, 10), 0);
    assert!(h.barred());
    sound(0.1);
    tries(0.5, 1);
    assert!(!h.barred());
}
