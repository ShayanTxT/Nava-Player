use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const AUDIO_EXTS: &[&str] = &[
    "mp3", "m4a", "m4b", "mp4", "aac", "flac", "wav", "wave", "ogg", "oga", "opus", "wma",
    "aiff", "aif", "ape", "wv", "mka",
];

pub const COVER_NAMES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "cover.webp",
    "folder.jpg",
    "folder.jpeg",
    "front.jpg",
    "album.jpg",
    "albumart.jpg",
    "artwork.jpg",
];

pub fn is_audio_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let low = ext.to_ascii_lowercase();
    AUDIO_EXTS.contains(&low.as_str())
}

pub fn norm_key(path: &str) -> String {
    path.replace('/', "\\").to_ascii_lowercase()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub path: String,
    pub key: String,
    pub file_name: String,
    pub title: String,
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub genre: String,
    pub track_no: u32,
    pub disc_no: u32,
    pub year: u32,
    pub duration_ms: u64,
    pub bitrate_kbps: u32,
    pub sample_rate: u32,
    pub ext: String,
    pub replay_gain_db: Option<f32>,
    pub mtime_secs: u64,
    pub size_bytes: u64,
    pub art_key: Option<u64>,
}

impl Track {
    pub fn display_title(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else {
            &self.file_name
        }
    }

    pub fn display_artist<'a>(&'a self, fallback: &'a str) -> &'a str {
        if !self.artist.is_empty() {
            &self.artist
        } else if !self.album_artist.is_empty() {
            &self.album_artist
        } else {
            fallback
        }
    }

    pub fn format_duration(&self) -> String {
        if self.duration_ms == 0 {
            return "--:--".to_string();
        }
        let secs = (self.duration_ms + 500) / 1000;
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        if h > 0 {
            format!("{h}:{m:02}:{s:02}")
        } else {
            format!("{m}:{s:02}")
        }
    }
}

pub fn file_mtime_and_size(path: &Path) -> (u64, u64) {
    match fs::metadata(path) {
        Ok(m) => {
            let secs = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (secs, m.len())
        }
        Err(_) => (0, 0),
    }
}

pub fn read_track_metadata(path: &Path) -> Track {
    let path_str = path.to_string_lossy().to_string();
    let file_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_uppercase();
    let (mtime_secs, size_bytes) = file_mtime_and_size(path);

    let mut track = Track {
        key: norm_key(&path_str),
        path: path_str,
        file_name,
        title: String::new(),
        artist: String::new(),
        album_artist: String::new(),
        album: String::new(),
        genre: String::new(),
        track_no: 0,
        disc_no: 0,
        year: 0,
        duration_ms: 0,
        bitrate_kbps: 0,
        sample_rate: 0,
        ext,
        replay_gain_db: None,
        mtime_secs,
        size_bytes,
        art_key: None,
    };

    let parse_opts = ParseOptions::new().read_cover_art(false);
    if let Ok(probe) = Probe::open(path) {
        if let Ok(tagged) = probe.options(parse_opts).read() {
            let props = tagged.properties();
            track.duration_ms = props.duration().as_millis() as u64;
            track.bitrate_kbps = props.audio_bitrate().unwrap_or(0);
            track.sample_rate = props.sample_rate().unwrap_or(0);

            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                track.title = tag.title().map(|s| s.trim().to_string()).unwrap_or_default();
                track.artist = tag.artist().map(|s| s.trim().to_string()).unwrap_or_default();
                track.album = tag.album().map(|s| s.trim().to_string()).unwrap_or_default();
                track.genre = tag.genre().map(|s| s.trim().to_string()).unwrap_or_default();
                track.track_no = tag.track().unwrap_or(0);
                track.disc_no = tag.disk().unwrap_or(0);
                track.year = tag.year().unwrap_or(0);
                if let Some(aa) = tag.get_string(&ItemKey::AlbumArtist) {
                    track.album_artist = aa.trim().to_string();
                }
                if let Some(rg) = tag
                    .get_string(&ItemKey::ReplayGainTrackGain)
                    .or_else(|| tag.get_string(&ItemKey::ReplayGainAlbumGain))
                {
                    track.replay_gain_db = parse_replaygain_db(rg);
                }
            }
        }
    }

    if track.duration_ms == 0 {
        if let Some((dur_ms, sr)) = probe_symphonia_duration(path) {
            track.duration_ms = dur_ms;
            if track.sample_rate == 0 {
                track.sample_rate = sr;
            }
        }
    }

    track
}

fn parse_replaygain_db(raw: &str) -> Option<f32> {
    let cleaned = raw
        .trim()
        .trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-' && c != '+');
    cleaned.parse::<f32>().ok().map(|v| v.clamp(-18.0, 12.0))
}

fn probe_symphonia_duration(path: &Path) -> Option<(u64, u32)> {
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::probe::Hint;

    let file = fs::File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &Default::default(), &Default::default())
        .ok()?;
    let track = probed.format.default_track()?;
    let sr = track.codec_params.sample_rate.unwrap_or(0);
    if let (Some(n_frames), Some(tb)) = (track.codec_params.n_frames, track.codec_params.time_base) {
        let time = tb.calc_time(n_frames);
        let ms = time.seconds * 1000 + (time.frac * 1000.0) as u64;
        return Some((ms, sr));
    }
    None
}

pub enum CoverSource {
    Embedded(Vec<u8>),
    Sidecar(PathBuf),
}

pub fn find_cover_source(path: &Path) -> Option<CoverSource> {
    if let Ok(probe) = Probe::open(path) {
        if let Ok(tagged) = probe.read() {
            for tag in tagged.tags() {
                let pics = tag.pictures();
                if !pics.is_empty() {
                    let chosen = pics
                        .iter()
                        .find(|p| p.pic_type() == PictureType::CoverFront)
                        .unwrap_or(&pics[0]);
                    if !chosen.data().is_empty() {
                        return Some(CoverSource::Embedded(chosen.data().to_vec()));
                    }
                }
            }
        }
    }

    if let Some(dir) = path.parent() {
        for name in COVER_NAMES {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(CoverSource::Sidecar(candidate));
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_ms: Option<u64>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct LyricsData {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
}

pub fn extract_lyrics(path: &Path) -> Option<LyricsData> {
    let lrc_path = path.with_extension("lrc");
    if lrc_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&lrc_path) {
            let parsed = parse_lrc_or_plain(&raw);
            if !parsed.lines.is_empty() {
                return Some(parsed);
            }
        }
    }

    if let Ok(probe) = Probe::open(path) {
        if let Ok(tagged) = probe.options(ParseOptions::new().read_cover_art(false)).read() {
            for tag in tagged.tags() {
                if let Some(raw) = tag.get_string(&ItemKey::Lyrics) {
                    let parsed = parse_lrc_or_plain(raw);
                    if !parsed.lines.is_empty() {
                        return Some(parsed);
                    }
                }
            }
        }
    }

    None
}

pub fn parse_lrc_or_plain(raw: &str) -> LyricsData {
    let mut timed: Vec<LyricLine> = Vec::new();
    let mut plain: Vec<LyricLine> = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut rest = trimmed;
        let mut timestamps: Vec<u64> = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ms) = parse_lrc_timestamp(tag) {
                    timestamps.push(ms);
                    rest = rest[end + 1..].trim();
                    continue;
                } else if tag.contains(':') && rest.len() == end + 1 {
                    // Metadata tag like [ar:Artist] or [ti:Title]
                    rest = "";
                    break;
                }
            }
            break;
        }
        if !timestamps.is_empty() {
            let text = rest.to_string();
            for ms in timestamps {
                timed.push(LyricLine {
                    time_ms: Some(ms),
                    text: text.clone(),
                });
            }
        } else if !rest.is_empty() {
            plain.push(LyricLine {
                time_ms: None,
                text: rest.to_string(),
            });
        }
    }

    if !timed.is_empty() {
        timed.sort_by_key(|l| l.time_ms.unwrap_or(0));
        LyricsData {
            synced: true,
            lines: timed,
        }
    } else {
        LyricsData {
            synced: false,
            lines: plain,
        }
    }
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (m_str, s_str) = tag.split_once(':')?;
    let mins: u64 = m_str.trim().parse().ok()?;
    let (sec_str, frac_ms) = if let Some((s, f)) = s_str.split_once('.') {
        let ms = match f.len() {
            1 => f.parse::<u64>().ok()? * 100,
            2 => f.parse::<u64>().ok()? * 10,
            3 => f.parse::<u64>().ok()?,
            _ => f.get(..3)?.parse::<u64>().ok()?,
        };
        (s, ms)
    } else {
        (s_str, 0)
    };
    let secs: u64 = sec_str.trim().parse().ok()?;
    Some((mins * 60 + secs) * 1000 + frac_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_synced_lrc() {
        let lrc = "[ti:Test]\n[00:12.50]Hello world\n[00:20.00][01:05.25]Chorus line\n";
        let data = parse_lrc_or_plain(lrc);
        assert!(data.synced);
        assert_eq!(data.lines.len(), 3);
        assert_eq!(data.lines[0].time_ms, Some(12500));
        assert_eq!(data.lines[1].time_ms, Some(20000));
        assert_eq!(data.lines[2].time_ms, Some(65250));
    }

    #[test]
    fn parse_replaygain() {
        assert_eq!(parse_replaygain_db("-4.50 dB"), Some(-4.5));
        assert_eq!(parse_replaygain_db("+2.1 dB"), Some(2.1));
    }
}
