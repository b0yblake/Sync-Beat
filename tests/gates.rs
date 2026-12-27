// All signals are memory-only. No audio device or Bluetooth connection is opened.
use std::sync::{atomic::Ordering::Relaxed, Arc};
use syncbeat::{
    engine::{Controls, Player, Timeline},
    ingress::*,
    safety::*,
};
fn gate() -> Arc<Gate> {
    Arc::new(Gate::new(Arc::default(), SESSION_SECS))
}
fn denies(ch: usize, pcm: &[f32], why: u32) {
    let g = gate();
    let t = Timeline::new(48000, true);
    let mut s = Ingress::new(48000);
    assert_eq!(s.push(&t, &g, ch, pcm), Err(why));
    assert_eq!(g.fault.load(Relaxed), why);
    assert_eq!(t.head(), 0);
    assert_eq!(s.push(&t, &g, 1, &[0.; 2880]), Err(why));
    assert_eq!(s.finish(&t, &g), Err(why));
    g.trip(LOST);
    assert_eq!(g.fault.load(Relaxed), why);
    assert_eq!(t.head(), 0);
}
#[test]
fn reject_malformed_layout_rate_and_unchecked_channels() {
    for ch in [0, 2, 9] {
        denies(ch, &[0.], FORMAT)
    }
    denies(1, &vec![0.; 24001], FORMAT);
    let g = gate();
    assert_eq!(
        Ingress::new(48000).push(&Timeline::new(44100, false), &g, 1, &[0.]),
        Err(FORMAT)
    );
    for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0001, -1.001] {
        let mut data = vec![0.; 6 * 4000];
        data[3999 * 6 + 3] = v; // normally dropped LFE
        denies(6, &data, SIGNAL);
    }
}
#[test]
fn quarantine_has_no_initial_leak_on_right_channel() {
    for (why, f) in [
        (OVERLOAD, (|_: usize| 1.) as fn(usize) -> f32),
        (BIAS, |_| 0.5),
        (IMPULSE, |i| if i == 700 { 0.95 } else { 0. }),
    ] {
        let pcm: Vec<f32> = (0..2880).flat_map(|i| [0., f(i)]).collect();
        denies(2, &pcm, why);
    }
}
#[test]
fn sustained_rules_stop_after_one_second_without_a_break() {
    for (why, f) in [
        (
            NOISE,
            (|i| if i % 2 == 0 { 0.2 } else { -0.2 }) as fn(usize) -> f32,
        ),
        (TONE_LOCK, |i| {
            0.4 * (i as f32 * std::f32::consts::TAU / 48.).sin()
        }),
        (OVERLOAD, |i| if i % 48 < 24 { 0.6 } else { -0.6 }),
        (BIAS, |_| 0.2),
    ] {
        let g = gate();
        let t = Timeline::new(48000, true);
        let mut s = Ingress::new(48000);
        let window: Vec<f32> = (0..960).flat_map(|i| [0., f(i)]).collect();
        // 0.98 s, twice, with one quiet window between them.
        for _ in 0..49 {
            s.push(&t, &g, 2, &window).unwrap();
        }
        s.push(&t, &g, 2, &[0.; 1920]).unwrap();
        for _ in 0..49 {
            s.push(&t, &g, 2, &window).unwrap();
        }
        assert_eq!(g.fault.load(Relaxed), 0);
        assert_eq!(t.head(), 97 * 960);
        // The window that completes one second stops the group and is not released.
        assert_eq!(s.push(&t, &g, 2, &window), Err(why));
        assert_eq!(g.fault.load(Relaxed), why);
        assert_eq!(t.head(), 97 * 960);
    }
}
#[test]
fn normal_audio_held_then_released_with_exact_tail() {
    for hz in [8000, 11025, 44100, 48000, 96000, 192000] {
        let t = Timeline::new(hz, true);
        let mut s = Ingress::new(hz);
        let g = gate();
        let n = (hz / 50) as usize;
        let data: Vec<_> = (0..n * 7 + 43)
            .map(|i| 0.08 * (i as f32 * 0.123).sin())
            .collect();
        for part in data[..3 * n - 1].chunks(71) {
            s.push(&t, &g, 1, part).unwrap();
        }
        assert_eq!(t.head(), 0);
        s.push(&t, &g, 1, &data[3 * n - 1..3 * n]).unwrap();
        assert_eq!(t.head(), n as u64);
        for part in data[3 * n..].chunks(73) {
            s.push(&t, &g, 1, part).unwrap();
        }
        s.finish(&t, &g).unwrap();
        assert_eq!(t.head(), data.len() as u64);
        assert_eq!(g.fault.load(Relaxed), 0);
    }
}
#[test]
fn session_allowlist_and_process_reuse() {
    let own = 8;
    let a = Identity {
        pid: 7,
        birth: 101,
        name: "player.exe".into(),
    };
    assert!(source_matches(&a, &a, own));
    assert!(!source_matches(&a, &a, a.pid));
    for b in [
        Identity {
            pid: 0,
            ..a.clone()
        },
        Identity {
            birth: 102,
            ..a.clone()
        },
        Identity {
            name: "".into(),
            ..a.clone()
        },
    ] {
        assert!(!source_matches(&a, &b, own));
    }
    assert!(allowed_sessions(None, own, &[]));
    assert!(allowed_sessions(None, own, &[own, own]));
    assert!(allowed_sessions(Some(7), own, &[own, 7, 7]));
    for others in [&[0, 7], &[2, 7], &[own, 2]] {
        assert!(!allowed_sessions(Some(7), own, others));
        assert!(!allowed_sessions(None, own, others));
    }
    assert!(!allowed_sessions(Some(7), own, &[own]));
}
#[test]
fn lease_includes_verification_time_and_output_stalls() {
    for (ts, end) in [(1, 250), (251, 252), (100, 99)] {
        let g = gate();
        g.renew(0);
        g.renew_after(ts, end);
        assert_eq!(g.fault.load(Relaxed), STALE);
    }
    let g = gate();
    g.renew_after(50, 195);
    assert!(g.valid(299));
    assert!(!g.valid(300));
    let m = Meter::default();
    assert!(m.callback_ok(50, 299));
    assert!(!m.callback_ok(50, 300));
    m.heartbeat.store(245, Relaxed);
    assert!(m.callback_ok(50, 494));
    assert!(!m.callback_ok(50, 495));
}
#[test]
fn slow_outputs_are_waited_for_in_silence() {
    let g = gate();
    let m = Arc::new(Meter::default());
    let mut guard = Guard::new(48000, false, m.clone(), g.clone());
    let mut call = |now| {
        let whole = m.beat(now);
        assert!(!guard.begin_block_at(now), "sound before all outputs run");
        whole
    };
    // First call after 1.4 s, one more, a pause of 0.9 s, then a call every 10 ms.
    assert!(!m.steady(1399));
    assert!(call(1400) && call(1410));
    assert!(!m.steady(1410) && !m.steady(2309));
    assert!(!call(2310));
    for now in (2320..2560).step_by(10) {
        assert!(call(now));
        assert!(!m.steady(now));
    }
    assert!(call(2560));
    assert!(m.steady(2560) && m.steady(2809));
    assert!(!m.steady(2810), "an output that pauses again is not ready");
    assert!(!g.armed());
    assert_eq!(g.fault.load(Relaxed), 0);
    // Playback keeps the strict rule: from the first lease on, a pause is a fault.
    g.renew(2561);
    assert!(g.armed() && guard.begin_block_at(2570));
    assert!(m.beat(2809) && !m.beat(2809 + LEASE_MS));
}
#[test]
fn final_check_discards_prefix_for_stop_mute_fault_and_timeout() {
    for event in 0..4 {
        let g = gate();
        g.renew(0);
        let mut guard = Guard::new(48000, false, Arc::default(), g.clone());
        assert!(guard.begin_block_at(0));
        let mut buf = [1u16; 1024];
        match event {
            0 => g.stop.store(true, Relaxed),
            1 => g.trip(ROUTE),
            _ => (),
        }
        assert!(!guard.seal_at(
            &mut buf,
            32768,
            event == 2,
            if event == 3 { 250 } else { 45 }
        ));
        assert_eq!(buf, [32768; 1024]);
    }
}
#[test]
fn rolling_power_catches_interrupted_loud_sections() {
    let g = gate();
    let mut guard = Guard::new(8000, false, Arc::default(), g.clone());
    for k in 0..18 {
        g.renew(k * 100);
        if !guard.begin_block_at(k * 100) {
            break;
        }
        for i in 0..800 {
            let x = if k % 2 == 0 {
                0.
            } else if i % 2 == 0 {
                1.
            } else {
                -1.
            };
            guard.process([0., x], false);
        }
    }
    assert_eq!(g.fault.load(Relaxed), BURST);
}
#[test]
fn invalid_source_after_playback_mutes_every_pending_output() {
    let g = gate();
    g.renew(0);
    let t = Arc::new(Timeline::new(48000, false));
    let mut s = Ingress::new(48000);
    let data: Vec<_> = (0..18000)
        .map(|i| 0.12 * (i as f32 * 0.071).sin())
        .collect();
    s.push(&t, &g, 1, &data).unwrap();
    let mut blocks = vec![];
    for rate in [16000, 44100, 96000] {
        let mut p = Player::new(t.clone(), rate, 60, Arc::new(Controls::new(15, 0)));
        let mut guard = Guard::new(rate, false, Arc::default(), g.clone());
        assert!(guard.begin_block_at(5));
        let mut buf = vec![];
        p.render(0.15, rate as usize / 100, |_, x| {
            buf.extend(guard.process(x, false))
        });
        assert!(buf.iter().any(|v| v.abs() > 0.));
        blocks.push((guard, buf));
    }
    assert_eq!(s.push(&t, &g, 1, &[f32::NAN]), Err(SIGNAL));
    for (mut guard, mut buf) in blocks {
        assert!(!guard.seal_at(&mut buf, 0., false, 15));
        assert!(buf.iter().all(|v| *v == 0.));
        assert!(!guard.begin_block_at(16));
    }
}

#[test]
fn decoder_uses_held_file_and_serializes_reader() {
    use syncbeat::media::{Selection, Song};
    let dir = std::env::temp_dir().join(format!("syncbeat-selection-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("silence.wav");
    let mut wav=b"RIFF\x64\x00\x00\x00WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x40\0\0\0".to_vec();
    wav.extend([0; 64]);
    std::fs::write(&path, wav).unwrap();
    let choice = Selection::open(&path).unwrap();
    #[cfg(windows)]
    assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err());
    #[cfg(unix)]
    {
        std::fs::rename(&path, dir.join("orig.wav")).unwrap();
        std::fs::write(&path, b"other file").unwrap();
    }
    for _ in 0..2 {
        let song = Song::from_selection(&choice).unwrap();
        assert!(Song::from_selection(&choice).is_err());
        assert_eq!(song.rate, 8000);
        let t = Timeline::new(8000, false);
        t.begin();
        song.feed(&t).unwrap();
        assert_eq!(t.head(), 32 + 512);
    }
    // Stop during playback ends the decoder without an error or a fault.
    let g = gate();
    g.stop.store(true, Relaxed);
    let song = Song::from_selection(&choice).unwrap();
    assert_eq!(song.feed_checked(&Timeline::new(8000, false), &g), Ok(()));
    assert_eq!(g.fault.load(Relaxed), 0);
    drop(choice);
    std::fs::remove_dir_all(&dir).unwrap();
}
// Silent 128 kbps, 44.1 kHz frames. The decoder refuses those whose first granule fills the
// whole frame, a valid layout that encoders use to pad silence.
fn mp3(frames: &[(usize, bool)]) -> Result<u64, String> {
    let mut bytes = vec![];
    for &(count, decodable) in frames {
        for _ in 0..count {
            let mut frame = [0; 417];
            frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
            if !decodable {
                frame[6..8].copy_from_slice(&3048u16.to_be_bytes());
                frame[36..].fill(0xff);
            }
            bytes.extend(frame);
        }
    }
    let name = format!("syncbeat-{}-{}.mp3", std::process::id(), bytes.len());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, bytes).unwrap();
    let t = Timeline::new(44100, false);
    t.begin();
    let result = syncbeat::media::Song::open(&path).unwrap().feed(&t);
    std::fs::remove_file(path).unwrap();
    result.map(|()| (t.head() - 512) / 1152)
}
#[test]
fn undecodable_frames_are_skipped_but_a_lost_ending_is_reported() {
    assert_eq!(mp3(&[(12, true)]), Ok(12));
    // 11 s in the middle and 2 s at the end.
    assert_eq!(
        mp3(&[(5, true), (430, false), (6, true), (80, false)]),
        Ok(11)
    );
    assert!(mp3(&[(5, true), (430, false)]).is_err());
}

#[test]
fn resampler_does_not_hide_invalid_internal_frames() {
    let t = Arc::new(Timeline::new(48000, false));
    t.write((0..12000).map(|_| [0., f32::NAN]));
    let mut p = Player::new(t, 44100, 60, Arc::new(Controls::new(15, 0)));
    let g = gate();
    g.renew(0);
    let mut guard = Guard::new(44100, false, Arc::default(), g.clone());
    assert!(guard.begin_block_at(5));
    p.render(0.1, 441, |_, f| {
        assert_eq!(guard.process(f, false), [0.; 2])
    });
    assert_eq!(g.fault.load(Relaxed), SIGNAL);
}
