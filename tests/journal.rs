#[path = "../src/logbook.rs"]
mod logbook;
use std::{
    fs,
    sync::{atomic::Ordering::Relaxed, Arc},
};
use syncbeat::engine::Controls;
#[test]
fn local_tracking_and_rotation() {
    let tmp = std::env::temp_dir().join(format!("syncbeat-log-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    std::env::set_var("LOCALAPPDATA", &tmp);
    let c = Arc::new(Controls::new(10, 0));
    c.meter.os.store(30, Relaxed);
    c.meter.peak.store(0.0625f32.to_bits(), Relaxed);
    logbook::record("file", &[c.clone(), c.clone()], 1853, "stopped").unwrap();
    let p = tmp.join("SyncBeat/sessions.csv");
    let data = fs::read_to_string(&p).unwrap();
    assert_eq!(data.lines().count(), 3);
    assert!(data.contains(",file,1853,2,0,30,-24.1,"));
    assert!(!data.contains("Device"));
    fs::write(&p, vec![b'x'; 524288]).unwrap();
    logbook::record("test", &[c], 10000, "timer").unwrap();
    assert_eq!(fs::read_to_string(p).unwrap().lines().count(), 2);
    assert!(tmp.join("SyncBeat/previous.csv").exists());
    fs::remove_dir_all(tmp).unwrap();
}
