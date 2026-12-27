#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(unsafe_code)]
#[cfg(windows)]
mod room;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
fn main() {
    let _instance = match endpoint::Instance::claim() {
        Ok(Some(i)) => i,
        _ => return,
    };
    ui::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows x64 only");
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod endpoint;
#[cfg(windows)]
mod process_audio;
#[cfg(windows)]
mod theater;

#[cfg(windows)]
mod logbook;
#[cfg(windows)]
#[allow(unsafe_code)]
mod usage;
