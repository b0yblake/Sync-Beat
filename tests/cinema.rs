// Cinema mode without speakers: what goes to the sides, limits, positions, settings.
mod pretend;
use std::sync::Arc;
use syncbeat::{cinema::*, engine::Meter, prefs::Prefs, share::devices};

const RATE: u32 = 48000;
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2. - 1.
    }
}
// Noise with most energy in the range of speech or of room sound.
struct Voice {
    noise: Noise,
    low: f32,
    base: f32,
}
impl Voice {
    fn new(seed: u32) -> Self {
        Self {
            noise: Noise(seed),
            low: 0.,
            base: 0.,
        }
    }
    fn next(&mut self) -> f32 {
        let x = self.noise.next();
        self.low += 0.30 * (x - self.low); // about 2.7 kHz
        self.base += 0.03 * (self.low - self.base); // about 230 Hz
        self.low - self.base
    }
}
fn db(x: f64) -> f64 {
    10. * x.max(1e-20).log10()
}
// Energy per channel in dB after the first half second.
fn sides(seconds: f32, mut film: impl FnMut(usize) -> [f32; 2]) -> [f64; 2] {
    let mut split = Split::new(RATE);
    let mut sum = [0f64; 2];
    let n = (seconds * RATE as f32) as usize;
    for i in 0..n {
        let out = split.process(film(i));
        if i >= RATE as usize / 2 {
            for ch in 0..2 {
                sum[ch] += f64::from(out[ch]).powi(2);
            }
        }
    }
    sum.map(|x| db(x / (n - RATE as usize / 2) as f64))
}
fn tone(i: usize, hz: f32, gain: f32) -> f32 {
    gain * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin()
}

#[test]
fn mono_film_leaves_the_sides_silent() {
    let mut v = Voice::new(7);
    let out = sides(3., |_| [0.5 * v.next(); 2]);
    assert!(out.iter().all(|x| *x < -90.), "{out:?}");
}
#[test]
fn sound_on_one_side_stays_there_at_full_level() {
    for (ch, other) in [(0, 1), (1, 0)] {
        let out = sides(2., |i| {
            let mut x = [0.; 2];
            x[ch] = tone(i, 1000., 0.5);
            x
        });
        assert!((out[ch] + 9.03).abs() < 0.3, "{out:?}");
        assert!(out[other] < -90., "{out:?}");
    }
}
#[test]
fn sound_between_center_and_left_only_reaches_the_left() {
    let out = sides(2., |i| [tone(i, 1000., 0.5), tone(i, 1000., 0.25)]);
    assert!((-17.0..-13.).contains(&out[0]), "{out:?}");
    assert!(out[1] < out[0] - 25., "{out:?}");
}
#[test]
fn unrelated_room_sound_passes_and_bass_does_not() {
    let (mut a, mut b) = (Voice::new(3), Voice::new(99));
    let mut raw = 0f64;
    let mut n = 0;
    let out = sides(4., |_| {
        let x = [0.4 * a.next(), 0.4 * b.next()];
        raw += f64::from(x[0]).powi(2);
        n += 1;
        x
    });
    let raw = db(raw / f64::from(n));
    assert!(out.iter().all(|x| (x - raw).abs() < 2.5), "{out:?} {raw}");
    let out = sides(2., |i| [tone(i, 40., 0.5), 0.]);
    assert!(out[0] < -26., "{out:?}");
}
// Speech in both channels over room sound that differs between them.
#[test]
fn speech_drops_on_the_sides_while_room_sound_stays() {
    for (room, syllables, wanted) in [
        (0.3f32, false, 20.),
        (0.1, false, 40.),
        (0.3, true, 15.),
        (0.1, true, 30.),
    ] {
        let (mut talk, mut a, mut b) = (Voice::new(5), Voice::new(11), Voice::new(23));
        let mut with = Split::new(RATE);
        let mut speech = 0f64;
        let mut left = 0f64;
        let mut own = 0f64;
        let mut cross = 0f64;
        let n = 6 * RATE as usize;
        for i in 0..n {
            // Four syllables per second, silent in between.
            let beat = if syllables {
                tone(i, 2., 1.).powi(2)
            } else {
                1.
            };
            let (d, l, r) = (0.5 * beat * talk.next(), room * a.next(), room * b.next());
            let out = with.process([d + l, d + r]);
            if i > RATE as usize {
                speech += f64::from(d * d);
                left += f64::from(out[0] * out[0]);
                own += f64::from(l * l);
                cross += f64::from(out[0] * d);
            }
        }
        // Part of the output that follows the speech, against the speech in the film.
        let leak = db((cross / speech).powi(2));
        println!(
            "room {room} syllables {syllables}: speech {leak:.1} dB, room sound {:.1} dB",
            db(left / own)
        );
        assert!(
            leak < -wanted,
            "speech leak {leak:.1} dB with room {room}, syllables {syllables}"
        );
        assert!(
            left > 0.2 * own,
            "room sound lost: {:.1} dB",
            db(left / own)
        );
    }
}
#[test]
fn bad_samples_and_every_rate_stay_finite() {
    for rate in [8000, 16000, 44100, 48000, 96000, 192000] {
        let mut split = Split::new(rate);
        let mut noise = Noise(17);
        for i in 0..rate as usize {
            let x = match i % 97 {
                0 => [f32::NAN, 1.],
                1 => [f32::INFINITY, f32::NEG_INFINITY],
                2 => [1e30, -1e30],
                _ => [noise.next(), noise.next()],
            };
            let out = split.process(x);
            assert!(out.iter().all(|v| v.is_finite() && v.abs() < 8.), "{rate}");
        }
        for _ in 0..rate * 3 {
            split.process([0.; 2]);
        }
        assert_eq!(split.process([0.; 2]), [0.; 2], "{rate} does not settle");
    }
}

#[test]
fn stage_fades_limits_and_never_stops_by_itself() {
    let meter = Arc::<Meter>::default();
    let mut stage = Stage::new(RATE, meter.clone(), 0);
    assert!(stage.process([0.5, 0.], 0, true).abs() < 1e-3);
    let mut peak = 0f32;
    for i in 0..3 * 3600 * 1000usize {
        let x = if i % 2 == 0 { 0.95 } else { -0.95 };
        peak = peak.max(stage.process([x, 0.], 0, true).abs());
    }
    assert!((0.8..=CAP + 1e-6).contains(&peak), "{peak}");
    assert!(glow(meter.level()) > 0.95);
    assert!(stage.process([f32::NAN, 0.], 0, true).is_finite());
    for _ in 0..RATE / 40 {
        stage.process([0.5, 0.5], 0, false);
    }
    assert_eq!(stage.process([0.5, 0.5], 0, false), 0.);
}
#[test]
fn changing_sides_while_playing_does_not_click() {
    let mut stage = Stage::new(RATE, Arc::default(), 0);
    let feed = [0.25, -0.25];
    for _ in 0..RATE {
        stage.process(feed, 0, true);
    }
    let mut last = stage.process(feed, 0, true);
    assert!((last - 0.5).abs() < 0.01);
    for _ in 0..RATE / 10 {
        let x = stage.process(feed, 1, true);
        assert!((x - last).abs() < 0.002);
        last = x;
    }
    assert!((last + 0.5).abs() < 0.01);
}

fn seats(left: &str, center: &str, right: &str) -> Seats {
    let some = |x: &str| (!x.is_empty()).then(|| format!("{{{x}}}"));
    Seats {
        left: some(left),
        center: some(center),
        right: some(right),
    }
}
#[test]
fn shapes() {
    assert_eq!(shape("JBL Flip 5"), Shape::Tube);
    assert_eq!(shape("JBL GO4"), Shape::Brick);
    assert_eq!(shape("Bose Flex 2 SoundLink"), Shape::Slab);
    assert_eq!(shape("Google Home"), Shape::Crate);
}
#[test]
fn first_arrangement_fits_the_speakers() {
    use pretend::*;
    let mut all = vec![
        laptop(),
        speaker("go", "JBL Go 4"),
        speaker("flip", "JBL Flip 5"),
    ];
    // Two speakers: the output in use is the center.
    let list = devices(&all);
    let mut s = Seats::default();
    s.fill(&list, Some("{flip}"));
    assert_eq!(s, seats("go", "flip", ""));

    // Headphones are never offered.
    all.extend(bose());
    all.push(speaker("flex", "Bose Flex 2 SoundLink"));
    let list = devices(&all);
    let mut s = Seats::default();
    s.fill(&list, Some("{b0}"));
    assert_eq!(s, seats("flip", "flex", "go"));

    // A placed speaker keeps its position while it is off, others are not moved.
    let mut s = seats("flip", "flex", "");
    s.fill(&devices(&all[..2]), Some("pc"));
    assert_eq!(s, seats("flip", "flex", "go"));
    let mut s = Seats::default();
    s.fill(&[], None);
    assert_eq!(s, Seats::default());
}
#[test]
fn one_speaker_never_has_two_positions() {
    let mut s = seats("a", "b", "c");
    s.swap(Spot::Left, Spot::Right);
    assert_eq!(s, seats("c", "b", "a"));
    s.put(Spot::Center, Some("{a}".into()));
    assert_eq!(s, seats("c", "a", "b"));
    s.put(Spot::Center, Some("{a}".into()));
    assert_eq!(s, seats("c", "a", "b"));
    s.put(Spot::Left, Some("{new}".into()));
    assert_eq!(s, seats("new", "a", "b"));
    s.put(Spot::Right, None);
    assert_eq!(s, seats("new", "a", ""));
    s.put(Spot::Right, Some("{new}".into()));
    assert_eq!(s, seats("", "a", "new"));
    assert_eq!(
        Spot::ALL.map(Spot::lane),
        [Some(0), None, Some(1)],
        "left plays channel 0"
    );
}
#[test]
fn settings_survive_and_damage_does_not_matter() {
    let dir = std::env::temp_dir().join(format!("syncbeat-prefs-{}", std::process::id()));
    let path = dir.join("settings.json");
    assert_eq!(Prefs::load(&path), Prefs::default());
    let mut p = Prefs {
        lang: Some(syncbeat::words::Lang::English),
        seats: Some(seats("a", "b", "")),
        ..Default::default()
    };
    p.shared.insert("{a}".into());
    p.devices.entry("{a}".into()).or_default().delay = 9999;
    p.save(&path).unwrap();
    p.devices.get_mut("{a}").unwrap().delay = 600;
    assert_eq!(Prefs::load(&path), p);
    // Files of other versions, half a file, no file.
    for text in [
        r#"{"devices":{"wasapi:x":{"volume":12,"local":30,"live":0}},"buffer":60}"#,
        r#"{"shared":["{a}"]"#,
        "",
    ] {
        std::fs::write(&path, text).unwrap();
        let p = Prefs::load(&path);
        assert!(p.shared.is_empty() && p.seats.is_none());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
