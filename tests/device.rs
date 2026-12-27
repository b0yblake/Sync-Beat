// The only test on a real Windows output. It stays muted and sends digital silence.
#![cfg(windows)]
#![allow(dead_code)]
#[path = "../src/endpoint.rs"]
mod endpoint;
#[path = "../src/logbook.rs"]
mod logbook;
#[path = "../src/process_audio.rs"]
mod process_audio;
#[path = "../src/theater.rs"]
mod theater;
#[path = "../src/windows.rs"]
mod windows;
use std::{
    fs,
    sync::{atomic::Ordering::Relaxed, mpsc::RecvTimeoutError::Timeout, Arc},
    thread,
    time::{Duration, Instant},
};
use syncbeat::{engine::Controls, media::Selection};
use windows::{Event, Mode, Plan};

// Presses Stop after the given time. Returns the errors shown to the user and the duration.
fn session(mode: Mode, output: &str, stop_after: Duration) -> (Vec<String>, Duration) {
    let knob = Arc::new(Controls::new(15, 0));
    knob.muted.store(true, Relaxed);
    let begun = Instant::now();
    let active = windows::launch(Plan {
        mode,
        targets: vec![(output.into(), knob)],
        buffer: 60,
    });
    let mut errors = vec![];
    loop {
        match active.events.recv_timeout(Duration::from_millis(20)) {
            Ok(Event::Done) => return (errors, begun.elapsed()),
            Ok(Event::Error(e)) => errors.push(e),
            Ok(_) | Err(Timeout) => (),
            Err(e) => panic!("{e}"),
        }
        if begun.elapsed() >= stop_after {
            active.stop.store(true, Relaxed);
        }
    }
}
#[test]
#[ignore = "needs a Windows output at 1 to 40 percent with nothing else playing"]
fn sessions_play_stop_and_finish_without_errors() {
    let tmp = std::env::temp_dir().join(format!("syncbeat-device-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    std::env::set_var("LOCALAPPDATA", &tmp);
    let path = tmp.join("silence.wav");
    let mut wav = b"RIFF\x24\xfa\x00\x00WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x00\xfa\0\0".to_vec();
    wav.extend([0; 64000]); // 4 s
    fs::write(&path, wav).unwrap();
    let output = thread::spawn(|| {
        let _com = endpoint::Apartment::enter().unwrap();
        windows::scan(false).unwrap().swap_remove(0).id
    })
    .join()
    .unwrap();

    // Windows announces our own session shortly after playback starts.
    for _ in 0..10 {
        let song = Mode::File(Arc::new(Selection::open(&path).unwrap()));
        let (errors, lasted) = session(song, &output, Duration::from_millis(700));
        assert!(errors.is_empty(), "{errors:?} after {lasted:?}");
        assert!(lasted >= Duration::from_millis(700));
    }
    let (errors, lasted) = session(Mode::Test, &output, Duration::from_secs(30));
    assert!(errors.is_empty(), "{errors:?}");
    assert!((9..12).contains(&lasted.as_secs()), "{lasted:?}");

    let log = fs::read_to_string(tmp.join("SyncBeat/sessions.csv")).unwrap();
    let results: Vec<_> = log
        .lines()
        .skip(1)
        .map(|x| x.rsplit(',').next().unwrap())
        .collect();
    assert_eq!(results[..10], ["stopped"; 10]);
    assert_eq!(results[10..], ["timer"]);
    fs::remove_dir_all(tmp).unwrap();
}
