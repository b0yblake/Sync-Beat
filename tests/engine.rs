use std::{
    f64::consts::TAU,
    sync::{atomic::Ordering::Relaxed, Arc},
};
use syncbeat::{engine::*, media::Song, probe};
fn create(input: u32, output: u32, live: bool) -> (Arc<Timeline>, Arc<Controls>, Player) {
    let t = Arc::new(Timeline::new(input, live));
    let c = Arc::new(Controls::new(100, 0));
    (t.clone(), c.clone(), Player::new(t, output, 60, c))
}
#[test]
fn routing() {
    assert_eq!(stereo(1, |_| 0.4), [0.4, 0.4]);
    assert_eq!(stereo(2, |i| [f32::NAN, -2.][i]), [0., -1.]);
    assert_eq!(stereo(6, |i| if i == 3 { 1. } else { 0. }), [0., 0.]);
    assert!(stereo(8, |i| if i == 2 { 1. } else { 0. })[1] > 0.1);
}
#[test]
fn live_silence_does_not_repeat_stale_data() {
    let (t, c, mut p) = create(48000, 48000, true);
    t.write(std::iter::repeat_n([0.6; 2], 7200));
    for k in 0..200 {
        p.render(k as f64 * 0.01, 480, |_, x| {
            if k > 8 {
                assert_eq!(x, [0.; 2]);
            }
        });
    }
    assert!(c.underruns.load(Relaxed) <= 1);
    for k in 200..230 {
        t.write(std::iter::repeat_n([0.3; 2], 480));
        p.render(k as f64 * 0.01, 480, |_, _| {});
    }
    assert!(c.signal.load(Relaxed) > 20);
}
#[test]
fn drift_and_jitter() {
    for (rate, ppm) in [(44100, -350.), (48000, 420.), (16000, 200.), (96000, -270.)] {
        let (t, c, mut p) = create(48000, rate, true);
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
        let (t, _, mut p) = create(48000, 16000, false);
        t.write((0..48000).map(|i| [(TAU * freq * i as f64 / 48000.).sin() as f32; 2]));
        let mut power = 0.;
        p.render(0.1, 8000, |i, y| {
            if i >= 1000 {
                power += y[0] * y[0];
            }
        });
        let rms = (power / 7000f32).sqrt();
        println!("{freq} Hz → 16 kHz RMS {rms}");
        if freq > 8000. {
            assert!(rms < 0.001)
        } else {
            assert!(rms > 0.69)
        }
    }
}
#[test]
fn file_group_and_volume() {
    let t = Arc::new(Timeline::new(44100, false));
    t.write((0..44100).map(|i| if i == 4410 { [1., -1.] } else { [0., 0.] }));
    for (rate, delay) in [
        (8000, 0),
        (16000, 17),
        (44100, 90),
        (48000, 255),
        (96000, 550),
        (192000, 600),
    ] {
        let c = Arc::new(Controls::new(60, delay));
        let mut p = Player::new(t.clone(), rate, 60, c.clone());
        let mut peak = (0., 0);
        for i in 0..85 {
            p.render(i as f64 * 0.01, rate as usize / 100, |j, [l, r]| {
                assert_eq!(l, -r);
                if l > peak.0 {
                    peak = (l, i * rate as usize / 100 + j);
                }
            });
        }
        let ms = peak.1 as f64 * 1000. / rate as f64;
        println!("{rate} Hz · peak at {ms:.4} ms, target {} ms", 100 + delay);
        assert!((ms - 100. - delay as f64).abs() < 0.15);
        assert!(peak.0 > 0.06 && peak.0 <= 0.61);
    }
}
#[test]
fn mic_detects_offsets_and_refuses_silence() {
    for hz in [16000, 44100, 48000] {
        let mut v = vec![0.; (7 * hz) as usize];
        assert!(probe::measure(&v, hz, 3, 0.).is_err());
        for (i, x) in v.iter_mut().enumerate() {
            let t = i as f64 / hz as f64;
            *x = probe::tone(t - 0.082, 0)
                + probe::tone(t - 0.212, 1)
                + probe::tone(t - 0.125, 2)
                + 0.002 * (1123. * t).sin() as f32;
        }
        let m = probe::measure(&v, hz, 3, 0.).unwrap();
        println!("mic {hz} Hz {m:?}");
        assert!(m.iter().zip([130, 0, 87]).all(|(&a, b)| a.abs_diff(b) <= 1));
        v[hz as usize..2 * hz as usize].fill(0.);
        assert!(probe::measure(&v, hz, 3, 0.).is_err());
    }
}
#[test]
fn decode_small_wav() {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend(1636u32.to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend([1, 0, 1, 0]);
    bytes.extend(8000u32.to_le_bytes());
    bytes.extend(16000u32.to_le_bytes());
    bytes.extend([2, 0, 16, 0]);
    bytes.extend(b"data");
    bytes.extend(1600u32.to_le_bytes());
    bytes.extend([0; 1600]);
    let path = std::env::temp_dir().join(format!("syncbeat-{}.wav", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    let song = Song::open(&path).unwrap();
    assert_eq!(song.rate, 8000);
    let line = Timeline::new(song.rate, false);
    song.feed(&line).unwrap();
    assert_eq!(line.head(), 1312);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn cannot_apply_negative_loopback_delay() {
    assert_eq!(probe::mirror_delay(130, 60), (70, 0));
    assert_eq!(probe::mirror_delay(12, 30), (0, 18));
}
#[test]
fn independent_consumers_and_reacquisition() {
    let (t, c, mut a) = create(48000, 44100, true);
    let z = Arc::new(Controls::new(100, 0));
    let mut b = Player::new(t.clone(), 48000, 60, z.clone());
    for i in 0..500 {
        t.write(std::iter::repeat_n(
            if i < 200 { [0.4; 2] } else { [-0.4; 2] },
            480,
        ));
        if i == 45 {
            c.muted.store(true, Relaxed);
        }
        if i == 150 {
            c.muted.store(false, Relaxed);
            c.delay.store(190, Relaxed);
        }
        a.render(i as f64 / 100., 441, |_, x| {
            if (47..150).contains(&i) {
                assert_eq!(x, [0.; 2])
            }
        });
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
