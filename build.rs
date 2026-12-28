// Icon, name and version of the program, for the taskbar, the Explorer and the Task Manager.
use std::env::var;

fn main() {
    println!("cargo:rerun-if-changed=assets");
    let part = |name: &str| var(format!("CARGO_PKG_VERSION_{name}")).unwrap();
    let [a, b, c] = ["MAJOR", "MINOR", "PATCH"].map(part);
    let macros = [
        format!("NUMBERS={a},{b},{c},0"),
        format!("VERSION=\"{a}.{b}.{c}\""),
    ];
    embed_resource::compile_for("assets/syncbeat.rc", ["syncbeat"], macros)
        .manifest_optional()
        .unwrap();
}
