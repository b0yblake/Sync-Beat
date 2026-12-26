use std::sync::{atomic::Ordering::Relaxed, Arc};
use syncbeat::{
    engine::{Controls, Player, Timeline},
    probe,
    safety::*,
};
fn setup(hz: u32, tone: bool) -> (Guard, Arc<Gate>, Arc<Meter>) {
    let g = Arc::new(Gate::new(Arc::default(), SESSION_SECS));
    let m = Arc::new(Meter::default());
    let mut guard = Guard::new(hz, tone, m.clone(), g.clone());
    assert!(!guard.begin_block());
    assert_eq!(guard.process([1.; 2], false), [0.; 2]);
    g.renew(0);
    assert!(guard.begin_block());
    (guard, g, m)
}

#[test]
fn invalid_input_stops_the_group() {
    for v in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, -1.02, 2.] {
        let (mut g, s, _) = setup(48000, false);
        let mut b = Guard::new(16000, true, Arc::default(), s.clone());
        assert!(b.begin_block());
        assert_eq!(g.process([0., v], false), [0.; 2]);
        assert_eq!(s.fault.load(Relaxed), SIGNAL);
        assert_eq!(b.process([0.9; 2], false), [0.; 2]);
        s.renew(1);
        assert!(!b.begin_block());
    }
}
#[test]
fn hard_cap_across_sample_rates() {
    for hz in [
        8000, 16000, 22050, 32000, 44100, 48000, 88200, 96000, 192000,
    ] {
        for tone in [true, false] {
            let (mut g, s, m) = setup(hz, tone);
            let cap = if tone { TONE } else { MUSIC };
            let mut peak = 0f32;
            for k in 0..hz {
                let x = if k % 88 < 44 { 1. } else { -1. };
                for v in g.process([x, -x], false) {
                    assert!(v.is_finite() && v.abs() <= cap);
                    peak = peak.max(v.abs());
                }
            }
            g.publish();
            assert_eq!(s.fault.load(Relaxed), if tone { 0 } else { BURST });
            assert_eq!(peak, cap);
            assert_eq!(m.peak.load(Relaxed), cap.to_bits());
            assert!(m.limited.load(Relaxed) > 0);
            if tone {
                assert_eq!(m.windows.load(Relaxed), 10);
            } else {
                assert!(m.windows.load(Relaxed) < 10);
            }
        }
    }
}
#[test]
fn volume_policy_rejects_missing_muted_loud_and_increases() {
    for x in [-1., 0., 0.401, 1., f32::NAN, f32::INFINITY] {
        assert!(VolumePolicy::default().check(true, false, x).is_err());
    }
    let v = VolumePolicy::default();
    assert!(v.check(false, false, 0.2).is_err());
    assert!(v.check(true, true, 0.2).is_err());
    for x in [0.40, 0.20, 0.21, 0.24] {
        v.check(true, false, x).unwrap();
    }
    assert!(v.check(true, false, 0.25).is_err());
}
#[test]
fn supervision_expires_and_cannot_resume() {
    let g = Gate::new(Arc::default(), SESSION_SECS);
    assert!(!g.valid(0));
    g.renew(30);
    assert!(g.valid(29 + LEASE_MS));
    assert!(!g.valid(30 + LEASE_MS));
    g.renew(531);
    assert!(!g.valid(531));
    assert_eq!(g.fault.load(Relaxed), STALE);
    let h = Gate::new(Arc::default(), SESSION_SECS);
    h.renew(10);
    h.renew(800);
    assert!(!h.valid(801));
    for limit in [TEST_SECS, SESSION_SECS] {
        let g = Gate::new(Arc::default(), limit);
        g.renew(limit * 1000 - 50);
        assert!(g.valid(limit * 1000 - 1));
        assert!(!g.valid(limit * 1000));
        assert_eq!(g.fault.load(Relaxed), TIME);
    }
}
#[test]
fn stop_or_disconnect_cuts_output_within_block() {
    for drop_out in [true, false] {
        let (mut g, gate, _) = setup(48000, false);
        assert_ne!(g.process([0.4; 2], false), [0.; 2]);
        if drop_out {
            gate.trip(LOST)
        } else {
            gate.stop.store(true, Relaxed);
        }
        assert_eq!(g.process([0.4; 2], false), [0.; 2]);
        assert!(!g.begin_block());
    }
}
#[test]
fn startup_dc_silence_and_mute() {
    let (mut g, s, _) = setup(48000, false);
    for _ in 0..24000 {
        assert_eq!(g.process([0.; 2], false), [0.; 2]);
    }
    assert!(g.process([1.; 2], false)[0].abs() < 0.00001);
    for _ in 0..24000 {
        g.process([1.; 2], false);
    }
    assert!(g.process([1.; 2], false)[0].abs() < 1e-7);
    assert_eq!(g.process([-1.; 2], true), [0.; 2]);
    assert!(g.process([-1.; 2], false)[0].abs() < 0.00001);
    assert_eq!(s.fault.load(Relaxed), 0);
}
#[test]
fn one_loud_channel_is_enough_to_stop() {
    let (mut g, s, m) = setup(48000, false);
    for i in 0..144000 {
        let x = if i % 2 == 0 { 1. } else { -1. };
        g.process([x, 0.], false);
    }
    assert_eq!(s.fault.load(Relaxed), BURST);
    assert!(m.windows.load(Relaxed) <= 25);
    assert_eq!(g.process([0.05; 2], false), [0.; 2]);
}
#[test]
fn measurement_respects_mute_and_works_at_reduced_level() {
    let rate = 48000;
    let mut signal = vec![0.; rate * 6];
    for (idx, ms) in [80, 215].into_iter().enumerate() {
        let (mut g, _, _) = setup(rate as u32, true);
        for i in 0..signal.len() - ms * 48 {
            let x = probe::tone(i as f64 / rate as f64, idx) * START as f32 / 100.;
            let y = g.process([x; 2], false)[0];
            assert!(y.abs() <= 0.0011);
            signal[i + ms * 48] += y;
        }
        assert_eq!(g.process([0.1; 2], true), [0.; 2]);
    }
    assert_eq!(
        probe::measure(&signal, rate as u32, 2, 0.).unwrap(),
        vec![135, 0]
    );
}
#[test]
fn resampling_and_delay_change_cannot_bypass_guard() {
    for hz in [8000, 44100, 96000, 192000] {
        let (mut guard, gate, _) = setup(hz, false);
        let src = Arc::new(Timeline::new(48000, false));
        let c = Arc::new(Controls::new(100, 0));
        src.write((0..96000).map(|i| if i % 27 < 13 { [1., -1.] } else { [-1., 1.] }));
        let mut p = Player::new(src, hz, 60, c.clone());
        for k in 0..120 {
            if k == 45 {
                c.delay.store(220, Relaxed);
            }
            if k == 85 {
                c.reset.store(true, Relaxed);
            }
            p.render(k as f64 / 100., hz as usize / 100, |_, f| {
                let y = guard.process(f, false);
                assert!(y.into_iter().all(|v| v.abs() <= MUSIC));
            });
        }
        assert_eq!(gate.fault.load(Relaxed), BURST);
    }
}
