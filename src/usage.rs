// UI thread only. No allocation, polling or process queries in audio callbacks.
use std::{
    mem::size_of,
    time::{Duration, Instant},
};
use winapi_rs::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetCurrentProcess, GetProcessTimes},
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}
fn sample() -> Option<(u64, usize)> {
    let (mut start, mut end, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let len = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut mem = PROCESS_MEMORY_COUNTERS {
        cb: len,
        ..Default::default()
    };
    // SAFETY: borrowed current-process pseudo-handle, four distinct initialized
    // FILETIME values and a writable memory counter structure of the specified size.
    unsafe {
        let handle = GetCurrentProcess();
        GetProcessTimes(handle, &mut start, &mut end, &mut kernel, &mut user).ok()?;
        if K32GetProcessMemoryInfo(handle.0, &mut mem, len) == 0 {
            return None;
        }
    }
    Some((ticks(kernel) + ticks(user), mem.WorkingSetSize))
}
#[derive(Default)]
pub struct Usage {
    previous: Option<(Instant, u64)>,
    cores: usize,
    pub text: String,
}
impl Usage {
    pub fn update(&mut self) {
        let now = Instant::now();
        if self
            .previous
            .is_some_and(|(t, _)| now.duration_since(t) < Duration::from_secs(1))
        {
            return;
        }
        if self.cores == 0 {
            self.cores = std::thread::available_parallelism().map_or(1, usize::from);
        }
        let Some((total, bytes)) = sample() else {
            self.text.clear();
            return;
        };
        let pct = self
            .previous
            .and_then(|(t, n)| syncbeat::panel::cpu(n, total, now.duration_since(t), self.cores));
        let cpu = pct
            .map(|p| format!("{p:.1}%"))
            .unwrap_or_else(|| "…".into());
        self.text = format!("CPU {cpu}   ·   RAM {:.1} MiB", bytes as f64 / 1048576.);
        self.previous = Some((now, total));
    }
}
