use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_DIR_NAME: &str = "NavaPlayer";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn cycle(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortMode {
    #[default]
    FolderAlbum,
    Title,
    Artist,
    Album,
    Duration,
    PlayCount,
    DateModified,
}

impl SortMode {
    pub const ALL: &'static [SortMode] = &[
        SortMode::FolderAlbum,
        SortMode::Title,
        SortMode::Artist,
        SortMode::Album,
        SortMode::Duration,
        SortMode::PlayCount,
        SortMode::DateModified,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub lang: String,
    pub theme: String,
    /// Legacy single-folder field kept for backward compatibility with Nava v1 config.json
    pub folder: String,
    pub folders: Vec<String>,
    pub recursive: bool,
    pub volume: u8,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub sort_mode: SortMode,
    pub sort_desc: bool,
    pub minimize_to_tray: bool,
    pub always_on_top: bool,
    pub autostart: bool,
    pub start_visible: bool,
    pub tray_hint_shown: bool,
    pub last_index: usize,
    pub last_track_path: Option<String>,
    pub last_position_ms: u64,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub window_w: i32,
    pub window_h: i32,
    pub mini_mode: bool,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_preamp_db: f32,
    pub eq_bands_db: [f32; 10],
    pub crossfade_secs: f32,
    pub replay_gain: bool,
    pub playback_speed: f32,
    pub visualizer_enabled: bool,
    pub show_lyrics: bool,
    pub output_device: Option<String>,
    pub favorites: HashSet<String>,
    pub play_counts: HashMap<String, u32>,
    pub recent_plays: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            lang: "en".to_string(),
            theme: "coffee".to_string(),
            folder: String::new(),
            folders: Vec::new(),
            recursive: true,
            volume: 72,
            muted: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            sort_mode: SortMode::FolderAlbum,
            sort_desc: false,
            minimize_to_tray: true,
            always_on_top: false,
            autostart: false,
            start_visible: false,
            tray_hint_shown: false,
            last_index: 0,
            last_track_path: None,
            last_position_ms: 0,
            window_x: None,
            window_y: None,
            window_w: 1180,
            window_h: 760,
            mini_mode: false,
            eq_enabled: false,
            eq_preset: "flat".to_string(),
            eq_preamp_db: 0.0,
            eq_bands_db: [0.0; 10],
            crossfade_secs: 0.0,
            replay_gain: true,
            playback_speed: 1.0,
            visualizer_enabled: true,
            show_lyrics: false,
            output_device: None,
            favorites: HashSet::new(),
            play_counts: HashMap::new(),
            recent_plays: Vec::new(),
        }
    }
}

impl Config {
    pub fn config_dir() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join(APP_DIR_NAME);
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn cache_dir() -> PathBuf {
        let base = dirs::cache_dir().unwrap_or_else(Self::config_dir);
        let dir = base.join(APP_DIR_NAME);
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn default_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn load_from(path: &Path) -> Self {
        let mut cfg = match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str::<Config>(&text).unwrap_or_default(),
            Err(_) => Config::default(),
        };
        cfg.normalize();
        cfg
    }

    pub fn load() -> Self {
        Self::load_from(&Self::default_path())
    }

    pub fn normalize(&mut self) {
        if self.lang != "fa" && self.lang != "en" {
            self.lang = "en".to_string();
        }
        self.volume = self.volume.min(100);
        self.window_w = self.window_w.clamp(820, 3840);
        self.window_h = self.window_h.clamp(540, 2160);
        self.crossfade_secs = self.crossfade_secs.clamp(0.0, 8.0);
        self.playback_speed = self.playback_speed.clamp(0.5, 2.0);
        self.eq_preamp_db = self.eq_preamp_db.clamp(-12.0, 12.0);
        for b in &mut self.eq_bands_db {
            *b = b.clamp(-12.0, 12.0);
        }
        if !self.folder.is_empty() && !self.folders.iter().any(|f| f.eq_ignore_ascii_case(&self.folder)) {
            self.folders.insert(0, self.folder.clone());
        }
        self.folders.retain(|f| !f.trim().is_empty());
        if let Some(first) = self.folders.first() {
            self.folder = first.clone();
        } else {
            self.folder.clear();
        }
        if self.recent_plays.len() > 100 {
            self.recent_plays.truncate(100);
        }
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, path);
            }
        }
    }

    pub fn save(&self) {
        self.save_to(&Self::default_path());
    }

    pub fn record_play(&mut self, norm_key: &str) {
        let count = self.play_counts.entry(norm_key.to_string()).or_insert(0);
        *count = count.saturating_add(1);
        self.recent_plays.retain(|k| k != norm_key);
        self.recent_plays.insert(0, norm_key.to_string());
        if self.recent_plays.len() > 80 {
            self.recent_plays.truncate(80);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub track_keys: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaylistStore {
    pub playlists: Vec<Playlist>,
}

impl PlaylistStore {
    pub fn default_path() -> PathBuf {
        Config::config_dir().join("playlists.json")
    }

    pub fn load() -> Self {
        let path = Self::default_path();
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = Self::default_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, path);
            }
        }
    }

    pub fn create(&mut self, name: impl Into<String>) -> usize {
        let name = name.into();
        let id = format!(
            "pl_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        );
        self.playlists.push(Playlist {
            id,
            name,
            track_keys: Vec::new(),
        });
        self.save();
        self.playlists.len() - 1
    }

    pub fn delete(&mut self, idx: usize) {
        if idx < self.playlists.len() {
            self.playlists.remove(idx);
            self.save();
        }
    }

    pub fn add_track(&mut self, idx: usize, track_key: &str) {
        if let Some(pl) = self.playlists.get_mut(idx) {
            if !pl.track_keys.iter().any(|k| k == track_key) {
                pl.track_keys.push(track_key.to_string());
                self.save();
            }
        }
    }

    pub fn remove_track(&mut self, idx: usize, track_key: &str) {
        if let Some(pl) = self.playlists.get_mut(idx) {
            pl.track_keys.retain(|k| k != track_key);
            self.save();
        }
    }

    pub fn export_m3u(&self, idx: usize, dest: &Path, paths: &[String]) -> std::io::Result<()> {
        let _pl = self.playlists.get(idx).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "playlist not found")
        })?;
        let mut out = String::from("#EXTM3U\n");
        for p in paths {
            out.push_str(p);
            out.push('\n');
        }
        fs::write(dest, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_and_v1_migration() {
        let dir = std::env::temp_dir().join("nava_cfg_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("config.json");
        let v1_json = r#"{
            "lang": "fa",
            "theme": "forest",
            "folder": "D:/Music",
            "volume": 85,
            "shuffle": true,
            "repeat": "one"
        }"#;
        fs::write(&p, v1_json).unwrap();
        let cfg = Config::load_from(&p);
        assert_eq!(cfg.lang, "fa");
        assert_eq!(cfg.theme, "forest");
        assert_eq!(cfg.folders, vec!["D:/Music".to_string()]);
        assert_eq!(cfg.volume, 85);
        assert!(cfg.shuffle);
        assert_eq!(cfg.repeat, RepeatMode::One);
        let _ = fs::remove_dir_all(&dir);
    }
}
