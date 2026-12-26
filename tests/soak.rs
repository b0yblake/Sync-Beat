use std::sync::{atomic::Ordering::Relaxed, Arc};
use syncbeat::engine::{Controls, Player, Timeline};
use syncbeat::safety::{Gate, Guard, MUSIC, SESSION_SECS, TIME};

// Accelerated, deterministic. All endpoints run off the same source history.
#[test]
#[ignore = "one hour simulated; run explicitly in release mode"]
fn one_hour_four_outputs() {
    let t = Arc::new(Timeline::new(48000, true));
    t.write(std::iter::repeat_n([0.15, -0.15], 2880));
    let gate = Arc::new(Gate::new(Arc::default(), SESSION_SECS));
    let mut players = [
        (16000, 350, 0),
        (44100, -450, 83),
        (48000, 125, 210),
        (96000, -180, 440),
    ]
    .map(|(hz, ppm, delay)| {
        let c = Arc::new(Controls::new(65, delay));
        let p = Player::new(t.clone(), hz, 60, c.clone());
        let guard = Guard::new(hz, false, c.meter.clone(), gate.clone());
        (hz, ppm, c, p, 0u64, 0i32, guard)
    });
    for k in 0..360000u64 {
        let jitter = match k % 5 {
            0 => 64,
            1 => -32,
            2 => -64,
            _ => 0,
        };
        let end = (2880 + (k as i64) * 480 + jitter) as u64;
        t.write((t.head()..end).map(|i| {
            let x = if i % 64 < 32 { 0.2 } else { -0.2 };
            [x, -x]
        }));
        if k % 4 == 0 {
            gate.renew(k * 10);
        }
        for (rate, ppm, c, p, total, peak, guard) in &mut players {
            let enabled = guard.begin_block_at(k * 10);
            assert_eq!(enabled, k * 10 < SESSION_SECS * 1000);
            let goal = (k + 1) * u64::from(*rate) * (1_000_000i32 + *ppm) as u64 / 100_000_000;
            p.render(k as f64 * 0.01, (goal - *total) as usize, |_, pair| {
                let y = guard.process(pair, false);
                assert!(y.iter().all(|x| x.is_finite() && x.abs() <= MUSIC));
                if !enabled {
                    assert_eq!(y, [0.; 2]);
                }
            });
            *total = goal;
            if k > 6000 {
                *peak = (*peak).max(c.error_us.load(Relaxed).abs());
            }
        }
    }
    assert_eq!(gate.fault.load(Relaxed), TIME);
    for (rate, ppm, c, _, frames, peak, guard) in players {
        guard.publish();
        println!(
            "Guard timer 2700 s · peak {:.7} · frames processed in 100 ms blocks {}",
            f32::from_bits(c.meter.peak.load(Relaxed)),
            c.meter.windows.load(Relaxed)
        );
        assert!(f32::from_bits(c.meter.peak.load(Relaxed)) > 0.001);
        println!("{rate} Hz, {ppm} ppm, {frames} frames, max filtered error after warmup {peak} us, underruns {}, relocks {}",c.underruns.load(Relaxed),c.resyncs.load(Relaxed));
        assert!(peak < 1500);
        assert_eq!(c.underruns.load(Relaxed), 0);
        assert_eq!(c.resyncs.load(Relaxed), 0);
    }
}
