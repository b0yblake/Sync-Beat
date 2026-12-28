// The window speaks two languages. Every situation it can be in has the right words in both.
use std::{collections::BTreeSet, fs};
use syncbeat::{
    desk::*,
    prefs::Prefs,
    share::{Kind, NAMELESS, PC_SPEAKER, WIRED},
    words::{
        self,
        Lang::{self, English, Vietnamese},
    },
};

const STATES: [State; 5] = [
    State::Idle,
    State::Opening,
    State::On,
    State::Stuck,
    State::Away,
];
fn row(name: &str, state: State, bits: u32) -> Row {
    let bit = |n: u32| bits >> n & 1 == 1;
    Row {
        key: name.into(),
        name: name.into(),
        kind: [
            Kind::Headphones,
            Kind::Speaker,
            Kind::Computer,
            Kind::Screen,
        ][(bits >> 4 & 3) as usize],
        bluetooth: bit(0),
        main: bit(1),
        ticked: bit(2),
        state,
        level: 0.,
        volume: Some(40),
        muted: bit(3),
        delay: None,
        sync: Some(Sync::default()),
    }
}
// Everything the window can say about one view.
fn all(v: &View) -> Vec<String> {
    let mut texts = vec![words::share(v).0, words::film(v).0];
    texts.extend([Job::Share, Job::Film].map(|page| words::push(v, page).1.into()));
    texts.extend(v.rows.iter().map(|r| words::place(r, v).0.into()));
    texts.extend(v.rows.iter().filter_map(|r| words::timing(v.lang, r)));
    texts
}
#[test]
fn nothing_is_left_in_the_other_language() {
    let mut pairs = BTreeSet::new();
    let mut check = |mut v: View| {
        let vi = all(&v);
        v.lang = English;
        pairs.extend(vi.into_iter().zip(all(&v)));
    };
    let notices = [
        None,
        Some(Notice::Stopped),
        Some(Notice::Alone),
        Some(Notice::Nap),
    ];
    for job in [Job::None, Job::Share, Job::Film] {
        for notice in notices {
            for flags in 0..32u32 {
                let bit = |n: u32| flags >> n & 1 == 1;
                let base = View {
                    ready: bit(0),
                    job,
                    sound: bit(1),
                    wide: bit(2),
                    barred: bit(3),
                    main: bit(4).then(|| "Soundbar".into()),
                    notice,
                    ..View::default()
                };
                check(base.clone());
                for state in STATES {
                    for bits in 0..64 {
                        let first = row("Buds", state, bits);
                        let second = row("Box", State::On, bits ^ 4);
                        let mut v = base.clone();
                        v.rows = vec![first.clone(), first.clone()];
                        v.spots = [Some(second.clone()), Some(first.clone()), None];
                        check(v.clone());
                        v.rows[1] = second;
                        check(v.clone());
                        v.rows.truncate(1);
                        v.spots = [None, Some(first), None];
                        check(v);
                    }
                }
            }
        }
    }
    for (vi, en) in &pairs {
        println!("{vi}\n    {en}");
        let plain = |c: char| c.is_ascii() || "…·".contains(c);
        assert!(en.chars().all(plain), "not English: {en}");
        assert!(vi != en || vi == "Bluetooth", "the same in both: {vi}");
        // A device is called the same in both.
        for name in ["Buds", "Box", "Soundbar"] {
            assert_eq!(vi.contains(name), en.contains(name), "{vi} / {en}");
            for verb in ["is", "has", "was"] {
                let wrong = en.starts_with(&format!("{name} {verb} "));
                assert!(!wrong, "a plural name does not fit: {en}");
            }
        }
    }
    println!("{} texts", pairs.len());
    assert!(pairs.len() > 40);
    for text in [
        "Select two devices.",
        "Select one more device.",
        "Press Share, then play something as usual.",
    ] {
        assert!(pairs.iter().any(|(_, en)| en == text), "never said: {text}");
    }
}
#[test]
fn devices_without_a_name_get_one() {
    for (mark, vi, en) in [
        (PC_SPEAKER, "Loa của máy", "PC speaker"),
        (WIRED, "Tai nghe cắm dây", "Wired headphones"),
        (NAMELESS, "Thiết bị âm thanh", "Audio device"),
    ] {
        assert_eq!(words::name(Vietnamese, mark), vi);
        assert_eq!(words::name(English, mark), en);
        let second = format!("{mark} (2)");
        assert_eq!(words::name(English, &second), format!("{en} (2)"));
    }
    for name in ["Speaker 4", "Tai nghe của Bình", ""] {
        assert_eq!(words::name(English, name), name);
    }
}
#[test]
fn the_first_language_is_that_of_windows() {
    assert_eq!(Lang::of_windows(0x042a), Vietnamese);
    for other in [0x0409, 0x0809, 0x0407, 0x0411, 0x0c04, 0] {
        assert_eq!(Lang::of_windows(other), English, "{other:#06x}");
    }
    assert_eq!(
        [Vietnamese, English].map(Lang::other),
        [English, Vietnamese]
    );
    assert_eq!(
        [Vietnamese, English].map(Lang::name),
        ["Tiếng Việt", "English"]
    );
}
#[test]
fn a_chosen_language_is_kept_and_old_settings_stay_vietnamese() {
    let dir = std::env::temp_dir().join(format!("syncbeat-words-{}", std::process::id()));
    let file = dir.join("settings.json");
    assert_eq!(Prefs::load(&file).lang, None, "Windows decides");
    let mut p = Prefs {
        lang: Some(English),
        ..Prefs::default()
    };
    p.devices.entry("{b0}".into()).or_default().delay = 45;
    p.save(&file).unwrap();
    assert_eq!(Prefs::load(&file), p);
    // As version 0.7.0 has written it.
    let old = r#"{"shared":["{b0}"],"devices":{"{b0}":{"name":"Buds","delay":45,"side":0}},"seats":null}"#;
    fs::write(&file, old).unwrap();
    let kept = Prefs::load(&file);
    assert_eq!(kept.lang, Some(Vietnamese));
    assert_eq!((kept.shared.len(), kept.devices["{b0}"].delay), (1, 45));
    fs::remove_dir_all(&dir).unwrap();
}
