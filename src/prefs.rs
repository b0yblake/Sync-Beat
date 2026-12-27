use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};
#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub struct Level {
    pub volume: u32,
    pub local: u32,
    pub live: u32,
}
impl Default for Level {
    fn default() -> Self {
        Self {
            volume: crate::safety::START,
            local: 0,
            live: 0,
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct Prefs {
    pub devices: BTreeMap<String, Level>,
    pub buffer: u32,
    #[serde(default)]
    pub cinema: crate::cinema::Saved,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            devices: BTreeMap::new(),
            buffer: 60,
            cinema: Default::default(),
        }
    }
}
impl Prefs {
    fn path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("SyncBeat")
                .join("levels.json"),
        )
    }
    pub fn load() -> Self {
        let mut p: Self = Self::path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        p.buffer = p.buffer.clamp(20, 200);
        for level in p.devices.values_mut() {
            level.local = level.local.min(crate::engine::MAX_DELAY);
            level.live = level.live.min(crate::engine::MAX_DELAY);
            level.volume = level.volume.min(crate::safety::START);
        }
        for s in p.cinema.speakers.values_mut() {
            s.volume = s.volume.min(100);
            s.delay = s.delay.min(crate::engine::MAX_DELAY);
        }
        p
    }
    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path().ok_or_else(|| std::io::Error::other("Thiếu LOCALAPPDATA"))?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }
}
