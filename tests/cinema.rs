// Cinema mode without speakers: what goes to the sides, limits, positions, settings.
use std::sync::{atomic::Ordering::Relaxed, Arc};
use syncbeat::{cinema::*, prefs::Prefs, safety::Meter};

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
    // Well over the 45 minutes that end a headphone session, at one sample per ms.
    for i in 0..3 * 3600 * 1000usize {
        let x = if i % 2 == 0 { 0.95 } else { -0.95 };
        peak = peak.max(stage.process([x, 0.], 0, true).abs());
    }
    assert!((0.8..=CAP + 1e-6).contains(&peak), "{peak}");
    assert!(meter.limited.load(Relaxed) > 0);
    assert!(glow(meter.rms.load(Relaxed)) > 0.95);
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
#[test]
fn buffer_grows_only_for_a_speaker_that_keeps_running_dry() {
    let mut c = Cushion::default();
    let first = c.ms;
    // One gap for each pause of the film is normal.
    for minute in 1..200u64 {
        assert!(!c.grow(minute as u32, minute * 60_000));
    }
    assert_eq!(c.ms, first);
    assert!(c.grow(210, 200 * 60_000));
    assert_eq!(c.ms, first + 20);
    for i in 0..20 {
        c.grow(300 + i * 5, 200 * 60_000 + u64::from(i));
    }
    assert_eq!(c.ms, Cushion::MAX);
}
#[test]
fn identify_sound_is_short_and_moderate() {
    let mut peak = 0f32;
    let mut last = 0f32;
    for i in 0..(2.5 * RATE as f64) as usize {
        let x = chime(i as f64 / f64::from(RATE));
        assert!((x - last).abs() < 0.06);
        peak = peak.max(x.abs());
        last = x;
    }
    assert!((0.1..0.45).contains(&peak), "{peak}");
    assert_eq!((chime(-0.1), chime(CHIME_SECS)), (0., 0.));
}

fn speaker<'a>(id: &'a str, name: &'a str) -> Found<'a> {
    Found {
        id,
        name,
        bluetooth: true,
        main: false,
    }
}
fn seats(left: &str, center: &str, right: &str) -> Seats {
    let some = |x: &str| (!x.is_empty()).then(|| x.to_owned());
    Seats {
        left: some(left),
        center: some(center),
        right: some(right),
    }
}
#[test]
fn names_and_shapes() {
    assert_eq!(short("Headphones (JBL Flip 5)"), "JBL Flip 5");
    assert_eq!(short("Speakers (Realtek(R) Audio)"), "Realtek(R) Audio");
    assert_eq!(short("JBL Go 4"), "JBL Go 4");
    assert_eq!(short("(odd)"), "(odd)");
    assert_eq!(short("Loa ()"), "Loa ()");
    assert_eq!(short(""), "");
    assert_eq!(shape("Headphones (JBL Flip 5)"), Shape::Tube);
    assert_eq!(shape("Tai nghe (JBL GO4)"), Shape::Brick);
    assert_eq!(shape("Speakers (Bose Flex 2 SoundLink)"), Shape::Slab);
    assert_eq!(shape("Google Home"), Shape::Crate);
}
#[test]
fn first_arrangement_fits_the_speakers() {
    let laptop = Found {
        id: "pc",
        name: "Speakers (Realtek(R) Audio)",
        bluetooth: false,
        main: true,
    };
    let all = [
        laptop,
        speaker("go", "Headphones (JBL Go 4)"),
        speaker("flip", "Headphones (JBL Flip 5)"),
        speaker("qc", "Headphones (Bose QuietComfort)"),
        speaker(
            "call",
            "Headset (Bose Flex 2 SoundLink Hands-Free AG Audio)",
        ),
        speaker("flex", "Headphones (Bose Flex 2 SoundLink)"),
    ];
    let mut s = Seats::default();
    s.fill(&all);
    assert_eq!(s, seats("flip", "flex", "go"));

    // Two speakers: the output in use is the center.
    let mut s = Seats::default();
    s.fill(&all[..3]);
    assert_eq!(s, seats("flip", "pc", "go"));

    // A placed speaker keeps its position while it is off, others are not moved.
    let mut s = seats("flip", "flex", "");
    s.fill(&all[..2]);
    assert_eq!(s, seats("flip", "flex", "go"));
    let mut s = Seats::default();
    s.fill(&[]);
    assert_eq!(s, Seats::default());
}
#[test]
fn one_speaker_never_has_two_positions() {
    let mut s = seats("a", "b", "c");
    s.swap(Spot::Left, Spot::Right);
    assert_eq!(s, seats("c", "b", "a"));
    s.put(Spot::Center, Some("a".into()));
    assert_eq!(s, seats("c", "a", "b"));
    s.put(Spot::Center, Some("a".into()));
    assert_eq!(s, seats("c", "a", "b"));
    s.put(Spot::Left, Some("new".into()));
    assert_eq!(s, seats("new", "a", "b"));
    s.put(Spot::Right, None);
    assert_eq!(s, seats("new", "a", ""));
    s.put(Spot::Right, Some("new".into()));
    assert_eq!(s, seats("", "a", "new"));
    assert_eq!(
        Spot::ALL.map(Spot::lane),
        [Some(0), None, Some(1)],
        "left plays channel 0"
    );
}
#[test]
fn settings_from_before_cinema_mode_still_load() {
    let old = r#"{"devices":{"wasapi:x":{"volume":12,"local":30,"live":0}},"buffer":60}"#;
    let p: Prefs = serde_json::from_str(old).unwrap();
    assert_eq!(p.devices["wasapi:x"].local, 30);
    assert!(p.cinema.seats.is_none() && p.cinema.speakers.is_empty());

    let mut p = Prefs::default();
    p.cinema.seats = Some(seats("a", "b", ""));
    p.cinema.speakers.insert(
        "a".into(),
        Speaker {
            name: "JBL Flip 5".into(),
            volume: 70,
            delay: 15,
            confirmed: true,
        },
    );
    let text = serde_json::to_string(&p).unwrap();
    let back: Prefs = serde_json::from_str(&text).unwrap();
    assert_eq!(back.cinema.seats, p.cinema.seats);
    assert_eq!(back.cinema.speakers, p.cinema.speakers);
    assert!(!Speaker::default().confirmed);
    // An unknown device starts unconfirmed even if the file has only part of its fields.
    let s: Speaker = serde_json::from_str(r#"{"volume":80}"#).unwrap();
    assert!(!s.confirmed && s.volume == 80);
}
