// Exercise the shipped view with GPUI's test dispatcher, no OS/audio backend.
use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=../src/ui.rs");
    println!("cargo:rerun-if-changed=../src/hall.rs");
    println!("cargo:rerun-if-changed=../src/windows.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut ui = fs::read_to_string("../src/ui.rs").unwrap();
    ui = ui.replace("windows::{self, Active", "windows::{Active");
    let win = fs::read_to_string("../src/windows.rs").unwrap();
    ui.replace_range(
        ui.find("pub fn run()").unwrap()..ui.find("struct Row {").unwrap(),
        "",
    );
    fs::write(out.join("view.rs"), ui).unwrap();
    // The view looks for its cinema page next to itself.
    fs::copy("../src/hall.rs", out.join("hall.rs")).unwrap();
    fs::write(
        out.join("devices.rs"),
        format!(
            "{}\n{}",
            &win[win.find("#[derive(Clone)]").unwrap()..win.find("fn id(").unwrap()],
            &win[win.find("#[derive(Clone)]\npub enum Mode").unwrap()
                ..win.find("pub fn launch(").unwrap()]
        ),
    )
    .unwrap();
}
