#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(unsafe_code)]
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod room;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
#[allow(unsafe_code)]
mod system;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod window;

#[cfg(not(windows))]
fn main() {
    eprintln!("SyncBeat only runs on Windows.");
}

#[cfg(windows)]
fn main() {
    use std::{
        panic::{catch_unwind, set_hook, AssertUnwindSafe},
        sync::{
            atomic::{
                AtomicBool, AtomicU64,
                Ordering::{Acquire, Release},
            },
            mpsc, Arc,
        },
        thread,
        time::Duration,
    };
    use syncbeat::{
        desk::{Cmd, Desk},
        prefs::Prefs,
    };

    let Some(_only) = system::Instance::claim() else {
        return;
    };
    set_hook(Box::new(|e| sound::note(&format!("fault: {e}"))));
    let load = || {
        let file = sound::folder().map(|dir| dir.join("settings.json"));
        let mut prefs = file.map(|f| Prefs::load(&f)).unwrap_or_default();
        prefs.lang.get_or_insert_with(system::language);
        prefs
    };
    let lang = load().lang.unwrap_or_default();
    let (outbox, inbox) = mpsc::channel();
    let board = Arc::<window::Board>::default();
    let halt = Arc::<AtomicU64>::default();
    let quit = Arc::<AtomicBool>::default();

    let worker = {
        let (outbox, board) = (outbox.clone(), board.clone());
        let (halt, quit, over) = (halt.clone(), quit.clone(), quit.clone());
        let life = move || {
            let _com = system::Apartment::enter();
            let sys = match sound::Windows::new(outbox.clone()) {
                Ok(sys) => sys,
                Err(e) => return sound::note(&format!("no sound system: {e}")),
            };
            let desk = Desk::new(sys, load(), halt.clone());
            window::serve(desk, &inbox, &board, &quit, system::now_ms);
        };
        // Whatever goes wrong in there, the buttons work again a moment later.
        move || {
            while !over.load(Acquire) {
                let _ = catch_unwind(AssertUnwindSafe(&life));
                if !over.load(Acquire) {
                    thread::sleep(Duration::from_secs(1));
                }
            }
        }
    };
    let worker = thread::Builder::new()
        .name("SyncBeat desk".into())
        .spawn(worker);
    window::run(outbox.clone(), board, halt, lang, move |e| {
        sound::note(&format!("no window: {e}"));
        system::tell(lang.pick(
            "SyncBeat không mở được cửa sổ. Hãy cập nhật trình điều khiển màn hình rồi mở lại.",
            "SyncBeat could not open its window. Please update your graphics driver and try again.",
        ));
    });
    // The devices fade out and the settings are saved before the program ends.
    quit.store(true, Release);
    let _ = outbox.send(Cmd::Devices);
    if let Ok(worker) = worker {
        let _ = worker.join();
    }
}
