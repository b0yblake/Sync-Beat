// What is remembered between two runs. Device names are only kept on this PC, so that a
// speaker that is switched off can still be shown.
use crate::{cinema::Seats, engine::MAX_DELAY};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub name: String,
    pub delay: u32, // as a copy
    pub side: u32,  // at the side of the room
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub shared: BTreeSet<String>, // devices of the last session
    pub devices: BTreeMap<String, Known>,
    pub seats: Option<Seats>, // only after the user has arranged or started something
}
impl Prefs {
    pub fn load(path: &Path) -> Self {
        let mut p: Self = fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        for d in p.devices.values_mut() {
            d.delay = d.delay.min(MAX_DELAY);
            d.side = d.side.min(MAX_DELAY);
        }
        p
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }
}
