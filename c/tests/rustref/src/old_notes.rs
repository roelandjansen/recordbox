//! The app's notes on a drive as it read and wrote them in Rust before it used the C library: the
//! reference for tests/parity.sh.

use std::collections::HashMap;
use std::path::Path;

/// Recordbox's own per-device properties (`/.Recordbox/props.json`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DeviceProps {
    /// Background Color: 0 Default Color, 1–8 Pink … Purple. The standard device library
    /// (export.pdb, DEVSETTING.DAT) has no field for it; rekordbox keeps it in OneLibrary's
    /// `property.backGroundColorType`, which Recordbox does not write. Kept here so the
    /// choice travels with the drive and colours its row in Recordbox.
    pub bg_color: u8,
}

/// Which library playlists a device is kept in sync with (`/.Recordbox/sync.json`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SyncConfig {
    /// "All playlists" (true) or "Selected playlists".
    pub all: bool,
    /// Library IDs of the ticked playlists and folders.
    pub playlists: Vec<i64>,
    /// "Automatic synchronization": offered each time the device is connected.
    pub auto: bool,
    /// "including cue points": tracks already on the device get the library's cues again.
    pub cues: bool,
    /// The library (computer) this device is synchronised with.
    pub library: String,
}

impl Default for SyncConfig {
    fn default() -> Self {
        SyncConfig { all: false, playlists: vec![], auto: false, cues: true, library: String::new() }
    }
}

pub fn props(note: &str) -> DeviceProps {
    serde_json::from_str(note).unwrap_or_default()
}

pub fn sync(note: &str) -> Option<SyncConfig> {
    serde_json::from_str(note).ok()
}

pub fn links(note: &str) -> HashMap<i64, u32> {
    let m: HashMap<String, u32> = serde_json::from_str(note).unwrap_or_default();
    m.into_iter().filter_map(|(k, v)| k.parse::<i64>().ok().map(|k| (k, v))).collect()
}

/// Which device node each library playlist/folder became (library ID -> device node ID).
pub fn read_node_record(root: &Path) -> HashMap<i64, u32> {
    links(&std::fs::read_to_string(root.join(".Recordbox").join("nodes.json")).unwrap_or_default())
}
