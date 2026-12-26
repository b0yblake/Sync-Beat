// No identifiers, filenames, audio, raw input, device names or microphone samples.
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::{atomic::Ordering::Relaxed, Arc},
    time::{SystemTime, UNIX_EPOCH},
};
use syncbeat::{engine::Controls, safety::db};

pub fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("SyncBeat"))
}
pub fn record(route: &str, meter: &[Arc<Controls>], elapsed: u64, result: &str) -> io::Result<()> {
    let dir = folder().ok_or_else(|| io::Error::other("LOCALAPPDATA"))?;
    fs::create_dir_all(&dir)?;
    let p = dir.join("sessions.csv");
    if fs::metadata(&p).is_ok_and(|m| m.len() >= 512 * 1024) {
        fs::rename(&p, dir.join("previous.csv"))?;
    }
    let mut f = OpenOptions::new().create(true).append(true).open(p)?;
    if f.metadata()?.len() == 0 {
        writeln!(f,"ended_unix_s,mode,session_ms,output_index,processed_100ms_blocks,last_windows_pct,peak_dBFS,max_rms100_dBFS,limited_channel_samples,underruns,resyncs,result")?;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for (i, c) in meter.iter().enumerate() {
        let m = &c.meter;
        writeln!(
            f,
            "{now},{route},{elapsed},{},{},{},{},{},{},{},{},{result}",
            i + 1,
            m.windows.load(Relaxed),
            m.os.load(Relaxed),
            db(m.peak.load(Relaxed)),
            db(m.max_rms.load(Relaxed)),
            m.limited.load(Relaxed),
            c.underruns.load(Relaxed),
            c.resyncs.load(Relaxed)
        )?;
    }
    Ok(())
}
