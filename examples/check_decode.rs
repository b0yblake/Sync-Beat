// Decode arbitrary local fixtures without playing, transmitting or saving audio.
use std::{path::Path, process::ExitCode};
use syncbeat::{engine::Timeline, media::Song};
fn check(path: &Path) -> Result<(), String> {
    let s = Song::open(path)?;
    let line = Timeline::new(s.rate, false);
    line.begin();
    s.feed(&line)?;
    let frames = line.head().saturating_sub(512);
    println!("{} · {} Hz · {} frames", path.display(), line.rate, frames);
    if frames == 0 {
        return Err("empty stream".into());
    }
    Ok(())
}
fn main() -> ExitCode {
    let mut ok = true;
    for name in std::env::args_os().skip(1) {
        if let Err(e) = check(Path::new(&name)) {
            eprintln!("{name:?}: {e}");
            ok = false;
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
