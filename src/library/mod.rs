pub mod art_cache;
pub mod tags;

use crate::config::{Config, SortMode};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use tags::{file_mtime_and_size, is_audio_path, norm_key, read_track_metadata, Track};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CachedIndex {
    version: u32,
    entries: HashMap<String, Track>,
}

const INDEX_VERSION: u32 = 2;

pub fn cache_index_path() -> PathBuf {
    Config::cache_dir().join("library_v2.bin")
}

pub fn load_cached_map() -> HashMap<String, Track> {
    let path = cache_index_path();
    let Ok(bytes) = fs::read(&path) else {
        return HashMap::new();
    };
    match bincode::deserialize::<CachedIndex>(&bytes) {
        Ok(idx) if idx.version == INDEX_VERSION => idx.entries,
        _ => HashMap::new(),
    }
}

pub fn save_cached_map(tracks: &[Track]) {
    let mut entries = HashMap::with_capacity(tracks.len());
    for t in tracks {
        entries.insert(t.key.clone(), t.clone());
    }
    let idx = CachedIndex {
        version: INDEX_VERSION,
        entries,
    };
    if let Ok(bytes) = bincode::serialize(&idx) {
        let path = cache_index_path();
        let tmp = path.with_extension("bin.tmp");
        if fs::write(&tmp, bytes).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

#[derive(Debug, Clone)]
pub enum ScanEvent {
    Batch(Vec<Track>),
    Finished(usize),
}

pub struct ScanHandle {
    cancel: Arc<AtomicBool>,
}

impl ScanHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub fn start_scan<F>(folders: Vec<String>, recursive: bool, emit: F) -> ScanHandle
where
    F: Fn(ScanEvent) + Send + 'static,
{
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_bg = Arc::clone(&cancel);

    thread::Builder::new()
        .name("nava-scan".into())
        .spawn(move || {
            let cached = load_cached_map();
            let mut seen = HashSet::new();
            let mut batch: Vec<Track> = Vec::with_capacity(64);
            let mut total = 0usize;

            for root in folders {
                if cancel_bg.load(Ordering::Relaxed) {
                    break;
                }
                let root_path = PathBuf::from(&root);
                if !root_path.is_dir() {
                    continue;
                }
                let mut files = Vec::new();
                collect_audio_files(&root_path, recursive, &cancel_bg, &mut files);

                for path in files {
                    if cancel_bg.load(Ordering::Relaxed) {
                        break;
                    }
                    let key = norm_key(&path.to_string_lossy());
                    if !seen.insert(key.clone()) {
                        continue;
                    }

                    let (mt, sz) = file_mtime_and_size(&path);
                    let track = match cached.get(&key) {
                        Some(old) if old.mtime_secs == mt && old.size_bytes == sz => old.clone(),
                        _ => read_track_metadata(&path),
                    };
                    batch.push(track);
                    total += 1;
                    if batch.len() >= 64 {
                        emit(ScanEvent::Batch(std::mem::take(&mut batch)));
                    }
                }
            }

            if !batch.is_empty() && !cancel_bg.load(Ordering::Relaxed) {
                emit(ScanEvent::Batch(batch));
            }
            if !cancel_bg.load(Ordering::Relaxed) {
                emit(ScanEvent::Finished(total));
            }
        })
        .ok();

    ScanHandle { cancel }
}

fn collect_audio_files(dir: &Path, recursive: bool, cancel: &AtomicBool, out: &mut Vec<PathBuf>) {
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut subdirs = Vec::new();
    let mut files = Vec::new();
    for entry in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if recursive {
                subdirs.push(path);
            }
        } else if is_audio_path(&path) {
            files.push(path);
        }
    }
    files.sort();
    subdirs.sort();
    out.extend(files);
    for sub in subdirs {
        collect_audio_files(&sub, recursive, cancel, out);
    }
}

pub fn sort_tracks(
    tracks: &mut [Track],
    mode: SortMode,
    desc: bool,
    play_counts: &HashMap<String, u32>,
) {
    tracks.sort_by(|a, b| {
        let ord = match mode {
            SortMode::FolderAlbum => {
                let da = Path::new(&a.path)
                    .parent()
                    .map(|p| p.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                let db = Path::new(&b.path)
                    .parent()
                    .map(|p| p.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                da.cmp(&db)
                    .then_with(|| a.album.to_ascii_lowercase().cmp(&b.album.to_ascii_lowercase()))
                    .then_with(|| a.disc_no.cmp(&b.disc_no))
                    .then_with(|| {
                        let na = if a.track_no == 0 { u32::MAX } else { a.track_no };
                        let nb = if b.track_no == 0 { u32::MAX } else { b.track_no };
                        na.cmp(&nb)
                    })
                    .then_with(|| {
                        a.display_title()
                            .to_ascii_lowercase()
                            .cmp(&b.display_title().to_ascii_lowercase())
                    })
            }
            SortMode::Title => a
                .display_title()
                .to_ascii_lowercase()
                .cmp(&b.display_title().to_ascii_lowercase()),
            SortMode::Artist => a
                .artist
                .to_ascii_lowercase()
                .cmp(&b.artist.to_ascii_lowercase())
                .then_with(|| {
                    a.display_title()
                        .to_ascii_lowercase()
                        .cmp(&b.display_title().to_ascii_lowercase())
                }),
            SortMode::Album => a
                .album
                .to_ascii_lowercase()
                .cmp(&b.album.to_ascii_lowercase())
                .then_with(|| a.track_no.cmp(&b.track_no)),
            SortMode::Duration => a.duration_ms.cmp(&b.duration_ms),
            SortMode::PlayCount => {
                let ca = play_counts.get(&a.key).copied().unwrap_or(0);
                let cb = play_counts.get(&b.key).copied().unwrap_or(0);
                cb.cmp(&ca).then_with(|| {
                    a.display_title()
                        .to_ascii_lowercase()
                        .cmp(&b.display_title().to_ascii_lowercase())
                })
            }
            SortMode::DateModified => b.mtime_secs.cmp(&a.mtime_secs),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

#[derive(Debug, Clone)]
pub struct GroupItem {
    pub name: String,
    pub subtitle: String,
    pub sample_track_path: String,
    pub track_indices: Vec<usize>,
    pub total_duration_ms: u64,
}

pub fn build_album_groups(tracks: &[Track], unknown_album: &str, unknown_artist: &str) -> Vec<GroupItem> {
    let mut map: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<GroupItem> = Vec::new();
    for (idx, t) in tracks.iter().enumerate() {
        let album_name = if t.album.is_empty() {
            unknown_album.to_string()
        } else {
            t.album.clone()
        };
        let key = album_name.to_ascii_lowercase();
        if let Some(&gi) = map.get(&key) {
            groups[gi].track_indices.push(idx);
            groups[gi].total_duration_ms += t.duration_ms;
        } else {
            let artist = t.display_artist(unknown_artist).to_string();
            let gi = groups.len();
            map.insert(key, gi);
            groups.push(GroupItem {
                name: album_name,
                subtitle: artist,
                sample_track_path: t.path.clone(),
                track_indices: vec![idx],
                total_duration_ms: t.duration_ms,
            });
        }
    }
    groups.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    groups
}

pub fn build_artist_groups(tracks: &[Track], unknown_artist: &str) -> Vec<GroupItem> {
    let mut map: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<GroupItem> = Vec::new();
    for (idx, t) in tracks.iter().enumerate() {
        let artist = t.display_artist(unknown_artist).to_string();
        let key = artist.to_ascii_lowercase();
        if let Some(&gi) = map.get(&key) {
            groups[gi].track_indices.push(idx);
            groups[gi].total_duration_ms += t.duration_ms;
        } else {
            let gi = groups.len();
            map.insert(key, gi);
            groups.push(GroupItem {
                name: artist,
                subtitle: String::new(),
                sample_track_path: t.path.clone(),
                track_indices: vec![idx],
                total_duration_ms: t.duration_ms,
            });
        }
    }
    groups.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_track(title: &str, artist: &str, album: &str, dur_ms: u64, no: u32) -> Track {
        Track {
            path: format!("C:\\Music\\{album}\\{title}.mp3"),
            key: format!("c:\\music\\{album}\\{title}.mp3").to_ascii_lowercase(),
            file_name: title.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            album_artist: artist.to_string(),
            album: album.to_string(),
            genre: String::new(),
            track_no: no,
            disc_no: 1,
            year: 2026,
            duration_ms: dur_ms,
            bitrate_kbps: 320,
            sample_rate: 44100,
            ext: "MP3".to_string(),
            replay_gain_db: None,
            mtime_secs: 0,
            size_bytes: 0,
            art_key: None,
        }
    }

    #[test]
    fn sort_and_group_albums() {
        let mut tracks = vec![
            mk_track("Zeta", "Artist B", "Album 2", 120_000, 2),
            mk_track("Alpha", "Artist A", "Album 1", 90_000, 1),
            mk_track("Beta", "Artist A", "Album 1", 150_000, 2),
        ];
        let pc = HashMap::new();
        sort_tracks(&mut tracks, SortMode::Title, false, &pc);
        assert_eq!(tracks[0].title, "Alpha");
        assert_eq!(tracks[2].title, "Zeta");

        let albums = build_album_groups(&tracks, "Unknown", "Unknown");
        assert_eq!(albums.len(), 2);
        assert_eq!(albums[0].name, "Album 1");
        assert_eq!(albums[0].track_indices.len(), 2);
    }
}
