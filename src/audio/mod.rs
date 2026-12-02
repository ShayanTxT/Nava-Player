pub mod analyzer;
pub mod decoder;
pub mod dsp;

use crate::config::RepeatMode;
use crate::library::tags::Track;
use analyzer::AudioTap;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, Stream, StreamConfig};
use decoder::{open_decoder, open_decoder_bytes, AudioStreamDecoder, StereoResampler};
use dsp::{DspParams, DspProcessor};
use rand::seq::SliceRandom;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

const RING_CAP: usize = 262_144; // ~1.36s @ 48kHz stereo f32 = 1 MB fixed ring

/// Single-producer single-consumer lock-free audio sample ring buffer.
struct SampleRing {
    buf: Box<[AtomicU32; RING_CAP]>,
    head: AtomicUsize, // read index (audio callback)
    tail: AtomicUsize, // write index (decoder thread)
}

impl SampleRing {
    fn new() -> Self {
        let v: Vec<AtomicU32> = (0..RING_CAP).map(|_| AtomicU32::new(0)).collect();
        Self {
            buf: v.try_into().unwrap(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    fn clear(&self) {
        let tail = self.tail.load(Ordering::Acquire);
        self.head.store(tail, Ordering::Release);
    }

    #[inline]
    fn available_read(&self) -> usize {
        self.tail
            .load(Ordering::Acquire)
            .wrapping_sub(self.head.load(Ordering::Relaxed))
    }

    #[inline]
    fn available_write(&self) -> usize {
        RING_CAP - 1 - self.available_read()
    }

    fn push(&self, samples: &[f32]) -> usize {
        let avail = self.available_write();
        let n = samples.len().min(avail);
        let mut tail = self.tail.load(Ordering::Relaxed);
        for &s in &samples[..n] {
            self.buf[tail & (RING_CAP - 1)].store(s.to_bits(), Ordering::Relaxed);
            tail = tail.wrapping_add(1);
        }
        self.tail.store(tail, Ordering::Release);
        n
    }

    fn pop(&self, out: &mut [f32]) -> usize {
        let avail = self.available_read();
        let n = out.len().min(avail);
        let mut head = self.head.load(Ordering::Relaxed);
        for dst in &mut out[..n] {
            *dst = f32::from_bits(self.buf[head & (RING_CAP - 1)].load(Ordering::Relaxed));
            head = head.wrapping_add(1);
        }
        self.head.store(head, Ordering::Release);
        n
    }
}

#[derive(Debug, Clone)]
pub enum AudioNotify {
    Error(String),
    TrackFinished,
    AutoAdvanced { new_duration_ms: u64, pre_rolled_frames: u64 },
}

enum DecoderCmd {
    Open { path: PathBuf, seek_ms: u64, gen_id: u64 },
    SetNext(Option<PathBuf>),
    Seek { ms: u64, gen_id: u64 },
    Stop { gen_id: u64 },
    Shutdown,
}

struct SharedEngine {
    ring: SampleRing,
    dsp: DspParams,
    tap: AudioTap,
    playing: AtomicBool,
    eof_reached: AtomicBool,
    generation: AtomicU64,
    output_rate: AtomicU32,
    samples_played_in_track: AtomicU64,
    track_duration_ms: AtomicU64,
    crossfade_secs: AtomicU32, // f32 bits
}

impl SharedEngine {
    fn new(output_rate: u32) -> Self {
        Self {
            ring: SampleRing::new(),
            dsp: DspParams::new(),
            tap: AudioTap::new(),
            playing: AtomicBool::new(false),
            eof_reached: AtomicBool::new(false),
            generation: AtomicU64::new(1),
            output_rate: AtomicU32::new(output_rate),
            samples_played_in_track: AtomicU64::new(0),
            track_duration_ms: AtomicU64::new(0),
            crossfade_secs: AtomicU32::new(0.0_f32.to_bits()),
        }
    }
}

pub struct PlayerEngine {
    shared: Arc<SharedEngine>,
    cmd_tx: mpsc::Sender<DecoderCmd>,
    notify_rx: Mutex<mpsc::Receiver<AudioNotify>>,
    _stream: Option<Stream>,
    output_device_name: Option<String>,

    pub queue: Vec<Track>,
    pub order: Vec<usize>,
    pub order_pos: Option<usize>,
    pub up_next: VecDeque<Track>,
    pub current_track: Option<Track>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub errors_in_a_row: u32,
}

impl PlayerEngine {
    pub fn new(device_name: Option<&str>, on_wakeup: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (stream, rate, dev_name) = Self::build_stream_inner(device_name, None, None);
        let shared = Arc::new(SharedEngine::new(rate));
        let (cmd_tx, cmd_rx) = mpsc::channel::<DecoderCmd>();
        let (notify_tx, notify_rx) = mpsc::channel::<AudioNotify>();

        // Re-bind stream callback to actual SharedEngine if we created a stream
        drop(stream);
        let (stream, actual_rate, actual_name) =
            Self::build_stream_inner(dev_name.as_deref(), Some(Arc::clone(&shared)), Some(on_wakeup.clone()));
        shared.output_rate.store(actual_rate, Ordering::Relaxed);

        let shared_dec = Arc::clone(&shared);
        let wakeup_dec = Arc::clone(&on_wakeup);
        thread::Builder::new()
            .name("nava-decode".into())
            .spawn(move || decoder_loop(shared_dec, cmd_rx, notify_tx, wakeup_dec))
            .ok();

        Self {
            shared,
            cmd_tx,
            notify_rx: Mutex::new(notify_rx),
            _stream: stream,
            output_device_name: actual_name,
            queue: Vec::new(),
            order: Vec::new(),
            order_pos: None,
            up_next: VecDeque::new(),
            current_track: None,
            shuffle: false,
            repeat: RepeatMode::Off,
            errors_in_a_row: 0,
        }
    }

    fn build_stream_inner(
        requested_device: Option<&str>,
        shared: Option<Arc<SharedEngine>>,
        on_wakeup: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> (Option<Stream>, u32, Option<String>) {
        let host = cpal::default_host();
        let device: Option<Device> = if let Some(name) = requested_device {
            host.output_devices()
                .ok()
                .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(name)))
                .or_else(|| host.default_output_device())
        } else {
            host.default_output_device()
        };

        let Some(device) = device else {
            return (None, 48000, None);
        };
        let dev_name = device.name().ok();

        let default_cfg = device.default_output_config().ok();
        let sample_rate = default_cfg
            .as_ref()
            .map(|c| c.sample_rate().0)
            .unwrap_or(48000);
        let channels = default_cfg
            .as_ref()
            .map(|c| c.channels().max(2).min(2))
            .unwrap_or(2);

        let config = StreamConfig {
            channels,
            sample_rate: cpal::SampleRate(sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };

        let Some(shared) = shared else {
            return (None, sample_rate, dev_name);
        };

        let mut dsp = DspProcessor::new(sample_rate);
        let mut last_gen = 0u64;
        let mut eof_sent_gen = 0u64;

        let stream = device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                let gen_now = shared.generation.load(Ordering::Acquire);
                if gen_now != last_gen {
                    last_gen = gen_now;
                    dsp.reset_states();
                }
                if !shared.playing.load(Ordering::Acquire) {
                    data.fill(0.0);
                    return;
                }
                let got = shared.ring.pop(data);
                if got < data.len() {
                    data[got..].fill(0.0);
                }
                let stereo_frames = (got / 2) as u64;
                shared
                    .samples_played_in_track
                    .fetch_add(stereo_frames, Ordering::Relaxed);

                dsp.process_stereo_interleaved(data, &shared.dsp);
                shared.tap.push_stereo(data);

                if shared.eof_reached.load(Ordering::Acquire)
                    && shared.ring.available_read() == 0
                    && eof_sent_gen != gen_now
                {
                    eof_sent_gen = gen_now;
                    shared.playing.store(false, Ordering::Release);
                    if let Some(ref wake) = on_wakeup {
                        wake();
                    }
                }
            },
            |err| {
                eprintln!("cpal stream error: {err}");
            },
            None,
        );

        match stream {
            Ok(s) => {
                let _ = s.play();
                (Some(s), sample_rate, dev_name)
            }
            Err(_) => (None, sample_rate, dev_name),
        }
    }

    pub fn set_output_device(&mut self, device_name: Option<&str>, on_wakeup: Arc<dyn Fn() + Send + Sync>) {
        self._stream = None;
        let (stream, rate, actual) =
            Self::build_stream_inner(device_name, Some(Arc::clone(&self.shared)), Some(on_wakeup));
        self.shared.output_rate.store(rate, Ordering::Relaxed);
        self._stream = stream;
        self.output_device_name = actual;
    }

    #[allow(dead_code)]
    pub fn output_device_name(&self) -> Option<&str> {
        self.output_device_name.as_deref()
    }

    pub fn tap(&self) -> &AudioTap {
        &self.shared.tap
    }

    pub fn dsp(&self) -> &DspParams {
        &self.shared.dsp
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Ordering::Acquire)
    }

    pub fn position_ms(&self) -> u64 {
        let frames = self.shared.samples_played_in_track.load(Ordering::Relaxed);
        let rate = self.shared.output_rate.load(Ordering::Relaxed).max(1) as u64;
        (frames * 1000) / rate
    }

    pub fn duration_ms(&self) -> u64 {
        let d = self.shared.track_duration_ms.load(Ordering::Relaxed);
        if d > 0 {
            d
        } else {
            self.current_track.as_ref().map(|t| t.duration_ms).unwrap_or(0)
        }
    }

    pub fn poll_notifications(&self) -> Vec<AudioNotify> {
        let mut out = Vec::new();
        if let Ok(rx) = self.notify_rx.try_lock() {
            while let Ok(msg) = rx.try_recv() {
                out.push(msg);
            }
        }
        if self.shared.eof_reached.load(Ordering::Acquire)
            && self.shared.ring.available_read() == 0
            && !self.shared.playing.load(Ordering::Acquire)
            && self.current_track.is_some()
        {
            out.push(AudioNotify::TrackFinished);
        }
        out
    }

    pub fn set_queue(&mut self, tracks: Vec<Track>, start_index: usize, autoplay: bool) {
        self.queue = tracks;
        self.rebuild_order(None);
        if self.queue.is_empty() {
            self.order_pos = None;
            self.stop();
            self.current_track = None;
            return;
        }
        let target = start_index.min(self.queue.len() - 1);
        self.order_pos = self.order.iter().position(|&idx| idx == target).or(Some(0));
        if autoplay {
            self.play_current_from(0);
        } else if let Some(op) = self.order_pos {
            self.current_track = self.queue.get(self.order[op]).cloned();
        }
    }

    pub fn play_next_queued(&mut self, track: Track) {
        self.up_next.push_front(track);
        self.sync_next_preload();
    }

    pub fn add_to_queue(&mut self, track: Track) {
        self.up_next.push_back(track);
        self.sync_next_preload();
    }

    pub fn clear_up_next(&mut self) {
        self.up_next.clear();
        self.sync_next_preload();
    }

    pub fn peek_next_path(&self) -> Option<PathBuf> {
        if self.repeat == RepeatMode::One {
            return self.current_track.as_ref().map(|t| PathBuf::from(&t.path));
        }
        if let Some(up) = self.up_next.front() {
            return Some(PathBuf::from(&up.path));
        }
        let op = self.order_pos?;
        if op + 1 < self.order.len() {
            return self
                .queue
                .get(self.order[op + 1])
                .map(|t| PathBuf::from(&t.path));
        }
        if self.repeat == RepeatMode::All && !self.order.is_empty() {
            return self.queue.get(self.order[0]).map(|t| PathBuf::from(&t.path));
        }
        None
    }

    pub fn sync_next_preload(&self) {
        let _ = self.cmd_tx.send(DecoderCmd::SetNext(self.peek_next_path()));
    }

    pub fn advance_state_after_auto(&mut self, new_duration_ms: u64, pre_rolled_frames: u64) {
        if self.repeat == RepeatMode::One {
            if let Some(ref t) = self.current_track {
                self.shared.samples_played_in_track.store(pre_rolled_frames, Ordering::Relaxed);
                let dur = if new_duration_ms > 0 { new_duration_ms } else { t.duration_ms };
                self.shared.track_duration_ms.store(dur, Ordering::Relaxed);
                self.sync_next_preload();
                return;
            }
        }
        let next_track = if let Some(up) = self.up_next.pop_front() {
            Some(up)
        } else if let Some(op) = self.order_pos {
            if op + 1 < self.order.len() {
                self.order_pos = Some(op + 1);
                self.queue.get(self.order[op + 1]).cloned()
            } else if self.repeat == RepeatMode::All && !self.order.is_empty() {
                if self.shuffle {
                    self.rebuild_order(None);
                }
                self.order_pos = Some(0);
                self.queue.get(self.order[0]).cloned()
            } else {
                None
            }
        } else {
            None
        };

        if let Some(tr) = next_track {
            let dur = if new_duration_ms > 0 { new_duration_ms } else { tr.duration_ms };
            self.shared.samples_played_in_track.store(pre_rolled_frames, Ordering::Relaxed);
            self.shared.track_duration_ms.store(dur, Ordering::Relaxed);
            self.shared.dsp.set_replay_gain(
                self.shared.dsp.replay_gain_enabled.load(Ordering::Relaxed),
                tr.replay_gain_db,
            );
            self.current_track = Some(tr);
            self.sync_next_preload();
        }
    }

    fn rebuild_order(&mut self, keep_queue_idx: Option<usize>) {
        self.order = (0..self.queue.len()).collect();
        if self.shuffle {
            let mut rng = rand::rng();
            self.order.shuffle(&mut rng);
            if let Some(keep) = keep_queue_idx {
                if let Some(pos) = self.order.iter().position(|&i| i == keep) {
                    self.order.swap(0, pos);
                }
            }
        }
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        if self.shuffle == enabled {
            return;
        }
        self.shuffle = enabled;
        let cur_q_idx = self.order_pos.and_then(|op| self.order.get(op).copied());
        self.rebuild_order(cur_q_idx);
        self.order_pos = cur_q_idx.and_then(|qi| self.order.iter().position(|&i| i == qi));
        self.sync_next_preload();
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat = mode;
        self.sync_next_preload();
    }

    pub fn play_current_from(&mut self, seek_ms: u64) {
        let Some(op) = self.order_pos else { return };
        let Some(&q_idx) = self.order.get(op) else { return };
        let Some(track) = self.queue.get(q_idx).cloned() else { return };
        self.open_and_play(track, seek_ms);
    }

    pub fn open_and_play(&mut self, track: Track, seek_ms: u64) {
        let gen_id = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.shared.eof_reached.store(false, Ordering::Release);
        self.shared.ring.clear();
        let rate = self.shared.output_rate.load(Ordering::Relaxed) as u64;
        self.shared
            .samples_played_in_track
            .store((seek_ms * rate) / 1000, Ordering::Relaxed);
        self.shared
            .track_duration_ms
            .store(track.duration_ms, Ordering::Relaxed);
        self.shared
            .dsp
            .set_replay_gain(self.shared.dsp.replay_gain_enabled.load(Ordering::Relaxed), track.replay_gain_db);
        self.shared.playing.store(true, Ordering::Release);

        let path = PathBuf::from(&track.path);
        self.current_track = Some(track);
        let _ = self.cmd_tx.send(DecoderCmd::Open {
            path,
            seek_ms,
            gen_id,
        });
        self.sync_next_preload();
    }

    pub fn toggle(&mut self) {
        if self.is_playing() {
            self.pause();
        } else if self.current_track.is_some() {
            if self.shared.eof_reached.load(Ordering::Acquire) && self.shared.ring.available_read() == 0 {
                if let Some(t) = self.current_track.clone() {
                    self.open_and_play(t, 0);
                }
            } else {
                self.shared.playing.store(true, Ordering::Release);
            }
        } else if !self.queue.is_empty() {
            if self.order_pos.is_none() {
                self.order_pos = Some(0);
            }
            self.play_current_from(0);
        }
    }

    pub fn pause(&mut self) {
        self.shared.playing.store(false, Ordering::Release);
    }

    pub fn stop(&mut self) {
        let gen_id = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.shared.playing.store(false, Ordering::Release);
        self.shared.eof_reached.store(false, Ordering::Release);
        self.shared.ring.clear();
        self.shared.samples_played_in_track.store(0, Ordering::Relaxed);
        let _ = self.cmd_tx.send(DecoderCmd::Stop { gen_id });
    }

    pub fn seek_ms(&mut self, ms: u64) {
        if self.current_track.is_none() {
            return;
        }
        let dur = self.duration_ms();
        let clamped = if dur > 0 { ms.min(dur) } else { ms };
        let gen_id = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.shared.eof_reached.store(false, Ordering::Release);
        self.shared.ring.clear();
        let rate = self.shared.output_rate.load(Ordering::Relaxed) as u64;
        self.shared
            .samples_played_in_track
            .store((clamped * rate) / 1000, Ordering::Relaxed);
        let _ = self.cmd_tx.send(DecoderCmd::Seek {
            ms: clamped,
            gen_id,
        });
    }

    pub fn next(&mut self, auto: bool) -> bool {
        if auto && self.repeat == RepeatMode::One {
            if let Some(t) = self.current_track.clone() {
                self.open_and_play(t, 0);
                return true;
            }
        }

        if let Some(up) = self.up_next.pop_front() {
            self.open_and_play(up, 0);
            return true;
        }

        if self.order.is_empty() {
            return false;
        }
        let cur = self.order_pos.unwrap_or(0);
        if cur + 1 < self.order.len() {
            self.order_pos = Some(cur + 1);
            self.play_current_from(0);
            return true;
        } else if self.repeat == RepeatMode::All {
            if self.shuffle {
                self.rebuild_order(None);
            }
            self.order_pos = Some(0);
            self.play_current_from(0);
            return true;
        }

        self.stop();
        false
    }

    pub fn prev(&mut self) -> bool {
        if self.position_ms() > 4000 && self.current_track.is_some() {
            self.seek_ms(0);
            return true;
        }
        if self.order.is_empty() {
            return false;
        }
        let cur = self.order_pos.unwrap_or(0);
        if cur > 0 {
            self.order_pos = Some(cur - 1);
            self.play_current_from(0);
            return true;
        } else if self.repeat == RepeatMode::All {
            self.order_pos = Some(self.order.len() - 1);
            self.play_current_from(0);
            return true;
        }
        self.seek_ms(0);
        false
    }

    pub fn set_crossfade_secs(&self, secs: f32) {
        self.shared
            .crossfade_secs
            .store(secs.clamp(0.0, 8.0).to_bits(), Ordering::Relaxed);
    }
}

impl Drop for PlayerEngine {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(DecoderCmd::Shutdown);
    }
}

fn mix_crossfade(tail: &[f32], head: &[f32], out: &mut Vec<f32>) -> usize {
    let n = tail.len().min(head.len()) & !1; // even stereo sample count
    let total_frames = (n / 2).max(1);
    out.reserve(tail.len().max(head.len()));
    for f in 0..total_frames {
        let t = f as f32 / total_frames as f32;
        let idx = f * 2;
        out.push(tail[idx] * (1.0 - t) + head[idx] * t);
        out.push(tail[idx + 1] * (1.0 - t) + head[idx + 1] * t);
    }
    if tail.len() > n {
        out.extend_from_slice(&tail[n..]);
    }
    if head.len() > n {
        out.extend_from_slice(&head[n..]);
    }
    n / 2
}

fn decoder_loop(
    shared: Arc<SharedEngine>,
    cmd_rx: mpsc::Receiver<DecoderCmd>,
    notify_tx: mpsc::Sender<AudioNotify>,
    wakeup: Arc<dyn Fn() + Send + Sync>,
) {
    let mut dec: Option<Box<dyn AudioStreamDecoder>> = None;
    let mut next_path: Option<PathBuf> = None;
    let mut active_gen = 0u64;
    let mut resampler = StereoResampler::new();
    let mut chunk_raw: Vec<f32> = Vec::with_capacity(4096);
    let mut chunk_resampled: Vec<f32> = Vec::with_capacity(8192);
    let mut stage: VecDeque<f32> = VecDeque::new();
    let mut pending_out: Vec<f32> = Vec::new();
    let mut pending_offset = 0usize;
    let mut hit_eof = false;

    loop {
        let has_work = dec.is_some() && !hit_eof;
        let cmd = if has_work && shared.ring.available_write() > 2048 {
            cmd_rx.try_recv().ok()
        } else {
            match cmd_rx.recv_timeout(Duration::from_millis(25)) {
                Ok(c) => Some(c),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        };

        if let Some(cmd) = cmd {
            match cmd {
                DecoderCmd::Shutdown => break,
                DecoderCmd::SetNext(p) => {
                    next_path = p;
                }
                DecoderCmd::Stop { gen_id } => {
                    active_gen = gen_id;
                    dec = None;
                    resampler.clear();
                    stage.clear();
                    pending_out.clear();
                    pending_offset = 0;
                    hit_eof = false;
                }
                DecoderCmd::Seek { ms, gen_id } => {
                    active_gen = gen_id;
                    resampler.clear();
                    stage.clear();
                    pending_out.clear();
                    pending_offset = 0;
                    hit_eof = false;
                    if let Some(ref mut d) = dec {
                        if let Err(e) = d.seek_ms(ms) {
                            let _ = notify_tx.send(AudioNotify::Error(e));
                            wakeup();
                        }
                    }
                }
                DecoderCmd::Open { path, seek_ms, gen_id } => {
                    active_gen = gen_id;
                    resampler.clear();
                    stage.clear();
                    pending_out.clear();
                    pending_offset = 0;
                    hit_eof = false;
                    dec = None;
                    match open_decoder(&path) {
                        Ok(mut d) => {
                            let dur = d.duration_ms();
                            if dur > 0 {
                                shared.track_duration_ms.store(dur, Ordering::Relaxed);
                            }
                            if seek_ms > 0 {
                                let _ = d.seek_ms(seek_ms);
                            }
                            dec = Some(d);
                        }
                        Err(e) => {
                            shared.playing.store(false, Ordering::Release);
                            let _ = notify_tx.send(AudioNotify::Error(e));
                            wakeup();
                        }
                    }
                }
            }
            continue;
        }

        if shared.generation.load(Ordering::Acquire) != active_gen {
            continue;
        }

        if pending_offset < pending_out.len() {
            let pushed = shared.ring.push(&pending_out[pending_offset..]);
            pending_offset += pushed;
            if pending_offset >= pending_out.len() {
                pending_out.clear();
                pending_offset = 0;
            } else {
                thread::sleep(Duration::from_millis(8));
            }
            continue;
        }

        let Some(ref mut d) = dec else { continue };
        if hit_eof {
            continue;
        }
        if shared.ring.available_write() < 4096 {
            thread::sleep(Duration::from_millis(8));
            continue;
        }

        let dst_rate = shared.output_rate.load(Ordering::Relaxed);
        let cf_secs = f32::from_bits(shared.crossfade_secs.load(Ordering::Relaxed)).clamp(0.0, 8.0);
        let cf_samples = if next_path.is_some() && cf_secs > 0.05 {
            ((cf_secs * dst_rate as f32) as usize) * 2
        } else {
            0
        };

        match d.next_stereo_chunk(&mut chunk_raw) {
            Ok(true) => {
                let src_rate = d.sample_rate();
                let speed = shared.dsp.get_speed();
                chunk_resampled.clear();
                resampler.push_interleaved(&chunk_raw);
                resampler.resample_into(src_rate, dst_rate, speed, &mut chunk_resampled);

                if cf_samples == 0 && stage.is_empty() {
                    if !chunk_resampled.is_empty() {
                        let pushed = shared.ring.push(&chunk_resampled);
                        if pushed < chunk_resampled.len() {
                            pending_out.extend_from_slice(&chunk_resampled[pushed..]);
                            pending_offset = 0;
                        }
                    }
                } else {
                    stage.extend(chunk_resampled.iter().copied());
                    if stage.len() > cf_samples {
                        let drain_cnt = (stage.len() - cf_samples) & !1;
                        if drain_cnt > 0 {
                            let mut to_push = Vec::with_capacity(drain_cnt);
                            for _ in 0..drain_cnt {
                                if let Some(s) = stage.pop_front() {
                                    to_push.push(s);
                                }
                            }
                            let pushed = shared.ring.push(&to_push);
                            if pushed < to_push.len() {
                                pending_out.extend_from_slice(&to_push[pushed..]);
                                pending_offset = 0;
                            }
                        }
                    }
                }
            }
            Ok(false) => {
                chunk_resampled.clear();
                resampler.flush_remaining(&mut chunk_resampled);
                if !chunk_resampled.is_empty() {
                    stage.extend(chunk_resampled.iter().copied());
                }

                // Attempt gapless / crossfade transition into next_path
                let mut transitioned = false;
                if let Some(ref np) = next_path {
                    if let Ok(mut next_d) = open_decoder(np) {
                        let new_dur = next_d.duration_ms();
                        let mut pre_rolled_frames = 0u64;
                        if stage.len() >= 2 {
                            let tail: Vec<f32> = stage.drain(..).collect();
                            let mut head_resampler = StereoResampler::new();
                            let mut head_buf: Vec<f32> = Vec::with_capacity(tail.len());
                            let mut tmp_raw = Vec::new();
                            while head_buf.len() < tail.len() {
                                match next_d.next_stereo_chunk(&mut tmp_raw) {
                                    Ok(true) => {
                                        let sr = next_d.sample_rate();
                                        let sp = shared.dsp.get_speed();
                                        head_resampler.push_interleaved(&tmp_raw);
                                        head_resampler.resample_into(sr, dst_rate, sp, &mut head_buf);
                                    }
                                    _ => break,
                                }
                            }
                            let mixed_frames = mix_crossfade(&tail, &head_buf, &mut pending_out);
                            pending_offset = 0;
                            pre_rolled_frames = mixed_frames as u64;
                            resampler = head_resampler;
                        } else {
                            stage.clear();
                            resampler.clear();
                        }
                        dec = Some(next_d);
                        hit_eof = false;
                        transitioned = true;
                        let _ = notify_tx.send(AudioNotify::AutoAdvanced {
                            new_duration_ms: new_dur,
                            pre_rolled_frames,
                        });
                        wakeup();
                    }
                }

                if !transitioned {
                    if !stage.is_empty() {
                        pending_out.extend(stage.drain(..));
                        pending_offset = 0;
                    }
                    hit_eof = true;
                    shared.eof_reached.store(true, Ordering::Release);
                }
            }
            Err(e) => {
                hit_eof = true;
                shared.eof_reached.store(true, Ordering::Release);
                let _ = notify_tx.send(AudioNotify::Error(e));
                wakeup();
            }
        }
    }
}

pub fn enumerate_output_devices() -> Vec<(String, bool)> {
    let host = cpal::default_host();
    let default_name = host.default_output_device().and_then(|d| d.name().ok());
    let mut list = Vec::new();
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            if let Ok(name) = d.name() {
                let is_def = default_name.as_deref() == Some(name.as_str());
                list.push((name, is_def));
            }
        }
    }
    list
}

pub fn decode_diag_wav(bytes: &'static [u8]) -> Result<(u32, usize, u64), String> {
    let mut dec = open_decoder_bytes(bytes, "wav")?;
    let sr = dec.sample_rate();
    let dur = dec.duration_ms();
    let mut total_samples = 0usize;
    let mut chunk = Vec::new();
    while dec.next_stereo_chunk(&mut chunk)? {
        total_samples += chunk.len();
    }
    Ok((sr, total_samples / 2, dur))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diag_tone_decodes_cleanly() {
        let bytes = include_bytes!("../../assets/diag-tone.wav");
        let (sr, frames, dur) = decode_diag_wav(bytes).unwrap();
        assert_eq!(sr, 44100);
        assert!(frames > 44100);
        assert!(dur >= 1900);
    }

    #[test]
    fn crossfade_mix_produces_smooth_curve() {
        let tail = vec![1.0_f32; 20];
        let head = vec![0.0_f32; 20];
        let mut out = Vec::new();
        let frames = mix_crossfade(&tail, &head, &mut out);
        assert_eq!(frames, 10);
        assert!((out[0] - 1.0).abs() < 1e-4);
        assert!((out[10] - 0.5).abs() < 1e-4);
        assert!((out[18] - 0.1).abs() < 1e-4);
    }
}
