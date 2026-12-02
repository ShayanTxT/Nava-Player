use std::fs::File;
use std::io::Cursor;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use windows::core::HSTRING;
use windows::Win32::Media::MediaFoundation::{
    MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio,
    MFAudioFormat_Float, MFStartup, MFSTARTUP_NOSOCKET, MF_MT_AUDIO_BITS_PER_SAMPLE,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE,
    MF_MT_SUBTYPE, MF_SOURCE_READER_FIRST_AUDIO_STREAM, MF_VERSION, IMFSourceReader,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

pub trait AudioStreamDecoder: Send {
    fn sample_rate(&self) -> u32;
    fn duration_ms(&self) -> u64;
    /// Decodes the next chunk of interleaved stereo f32 samples. Returns Ok(false) on EOF.
    fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<bool, String>;
    fn seek_ms(&mut self, ms: u64) -> Result<(), String>;
}

pub fn open_decoder(path: &Path) -> Result<Box<dyn AudioStreamDecoder>, String> {
    if let Ok(sym) = SymphoniaDecoder::open_file(path) {
        return Ok(Box::new(sym));
    }
    if let Ok(mf) = MediaFoundationDecoder::open_file(path) {
        return Ok(Box::new(mf));
    }
    Err(format!("Unsupported or unreadable audio file: {}", path.display()))
}

pub fn open_decoder_bytes(bytes: &'static [u8], ext: &str) -> Result<Box<dyn AudioStreamDecoder>, String> {
    let cursor = Cursor::new(bytes);
    let sym = SymphoniaDecoder::open_source(Box::new(cursor), Some(ext))?;
    Ok(Box::new(sym))
}

struct SymphoniaDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    sample_rate: u32,
    duration_ms: u64,
    sample_buf: Option<SampleBuffer<f32>>,
}

impl SymphoniaDecoder {
    fn open_file(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let ext = path.extension().and_then(|e| e.to_str());
        Self::open_source(Box::new(file), ext)
    }

    fn open_source(src: Box<dyn MediaSource>, ext: Option<&str>) -> Result<Self, String> {
        let mss = MediaSourceStream::new(src, Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = ext {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| e.to_string())?;

        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "No supported audio track".to_string())?;

        let track_id = track.id;
        let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
        let duration_ms = match (track.codec_params.n_frames, track.codec_params.time_base) {
            (Some(nf), Some(tb)) => {
                let t = tb.calc_time(nf);
                t.seconds * 1000 + (t.frac * 1000.0) as u64
            }
            _ => 0,
        };

        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| e.to_string())?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            duration_ms,
            sample_buf: None,
        })
    }
}

impl AudioStreamDecoder for SymphoniaDecoder {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        out.clear();
        loop {
            let packet = match self.format.next_packet() {
                Ok(pkt) => pkt,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    self.sample_rate = spec.rate;
                    let channels = spec.channels.count().max(1);
                    let frames = decoded.frames();
                    if frames == 0 {
                        continue;
                    }

                    let need_cap = frames * channels;
                    if self
                        .sample_buf
                        .as_ref()
                        .map_or(true, |b| b.capacity() < need_cap)
                    {
                        self.sample_buf = Some(SampleBuffer::<f32>::new(frames as u64, spec));
                    }
                    let buf = self.sample_buf.as_mut().unwrap();
                    buf.copy_interleaved_ref(decoded);
                    let samples = buf.samples();

                    out.reserve(frames * 2);
                    if channels == 1 {
                        for &s in samples {
                            out.push(s);
                            out.push(s);
                        }
                    } else if channels == 2 {
                        out.extend_from_slice(samples);
                    } else {
                        for frame in samples.chunks_exact(channels) {
                            out.push(frame[0]);
                            out.push(frame[1]);
                        }
                    }
                    return Ok(true);
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    fn seek_ms(&mut self, ms: u64) -> Result<(), String> {
        let secs = ms / 1000;
        let frac = (ms % 1000) as f64 / 1000.0;
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::new(secs, frac),
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| e.to_string())?;
        self.decoder.reset();
        Ok(())
    }
}

/// Windows Media Foundation fallback decoder (handles .opus, .wma, .mka, OS codecs).
struct MediaFoundationDecoder {
    reader: IMFSourceReader,
    sample_rate: u32,
    channels: u32,
    duration_ms: u64,
}

unsafe impl Send for MediaFoundationDecoder {}

impl MediaFoundationDecoder {
    fn open_file(path: &Path) -> Result<Self, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).map_err(|e| e.to_string())?;

            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 1).map_err(|e| e.to_string())?;
            let url = HSTRING::from(path.to_string_lossy().as_ref());
            let reader = MFCreateSourceReaderFromURL(&url, attrs.as_ref())
                .map_err(|e| format!("MF open failed: {e}"))?;

            let media_type = MFCreateMediaType().map_err(|e| e.to_string())?;
            media_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                .map_err(|e| e.to_string())?;
            media_type
                .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)
                .map_err(|e| e.to_string())?;
            media_type
                .SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 32)
                .map_err(|e| e.to_string())?;

            reader
                .SetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, None, &media_type)
                .map_err(|e| format!("MF float negotiation failed: {e}"))?;

            let current_type = reader
                .GetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32)
                .map_err(|e| e.to_string())?;
            let sample_rate = current_type
                .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
                .unwrap_or(48000);
            let channels = current_type
                .GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)
                .unwrap_or(2)
                .max(1);

            let duration_ms = {
                use windows::Win32::Media::MediaFoundation::MF_PD_DURATION;
                use windows::Win32::Media::MediaFoundation::MF_SOURCE_READER_MEDIASOURCE;
                reader
                    .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
                    .ok()
                    .and_then(|pv| u64::try_from(&pv).ok())
                    .map(|hns| hns / 10_000)
                    .unwrap_or(0)
            };

            Ok(Self {
                reader,
                sample_rate,
                channels,
                duration_ms,
            })
        }
    }
}

impl AudioStreamDecoder for MediaFoundationDecoder {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    fn next_stereo_chunk(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        use windows::Win32::Media::MediaFoundation::MF_SOURCE_READERF_ENDOFSTREAM;

        out.clear();
        unsafe {
            loop {
                let mut stream_idx = 0u32;
                let mut flags = 0u32;
                let mut _ts = 0i64;
                let mut sample = None;
                self.reader
                    .ReadSample(
                        MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,
                        0,
                        Some(&mut stream_idx),
                        Some(&mut flags),
                        Some(&mut _ts),
                        Some(&mut sample),
                    )
                    .map_err(|e| e.to_string())?;

                if (flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32)) != 0 {
                    return Ok(false);
                }

                let Some(sample) = sample else {
                    continue;
                };
                let buffer = sample
                    .ConvertToContiguousBuffer()
                    .map_err(|e| e.to_string())?;
                let mut ptr = std::ptr::null_mut();
                let mut len = 0u32;
                buffer
                    .Lock(&mut ptr, None, Some(&mut len))
                    .map_err(|e| e.to_string())?;

                let float_count = len as usize / 4;
                let slice = std::slice::from_raw_parts(ptr as *const f32, float_count);
                let ch = self.channels as usize;

                if ch == 1 {
                    out.reserve(float_count * 2);
                    for &s in slice {
                        out.push(s);
                        out.push(s);
                    }
                } else if ch == 2 {
                    out.extend_from_slice(slice);
                } else {
                    for frame in slice.chunks_exact(ch) {
                        out.push(frame[0]);
                        out.push(frame[1]);
                    }
                }

                let _ = buffer.Unlock();
                if !out.is_empty() {
                    return Ok(true);
                }
            }
        }
    }

    fn seek_ms(&mut self, ms: u64) -> Result<(), String> {
        use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
        unsafe {
            let hns = (ms as i64) * 10_000;
            let pv = PROPVARIANT::from(hns);
            // GUID_NULL (all zeros)
            let guid_null = windows::core::GUID::zeroed();
            self.reader
                .SetCurrentPosition(&guid_null, &pv)
                .map_err(|e| e.to_string())?;
            Ok(())
        }
    }
}

/// Smooth stereo linear/Hermite resampler for sample rate adaptation & playback speed.
pub struct StereoResampler {
    buf: Vec<f32>,
    phase: f64,
}

impl StereoResampler {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(8192),
            phase: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.buf.clear();
        self.phase = 0.0;
    }

    pub fn push_interleaved(&mut self, samples: &[f32]) {
        self.buf.extend_from_slice(samples);
    }

    #[allow(dead_code)]
    pub fn frames_available(&self) -> usize {
        self.buf.len() / 2
    }

    pub fn resample_into(&mut self, src_rate: u32, dst_rate: u32, speed: f32, out: &mut Vec<f32>) {
        let total_frames = self.buf.len() / 2;
        if total_frames < 2 {
            return;
        }
        let step = (src_rate as f64 / dst_rate.max(8000) as f64) * (speed as f64);

        while (self.phase as usize) + 1 < total_frames {
            let idx = self.phase as usize;
            let frac = (self.phase - idx as f64) as f32;
            let i0 = idx * 2;
            let i1 = (idx + 1) * 2;
            let l = self.buf[i0] + (self.buf[i1] - self.buf[i0]) * frac;
            let r = self.buf[i0 + 1] + (self.buf[i1 + 1] - self.buf[i0 + 1]) * frac;
            out.push(l);
            out.push(r);
            self.phase += step;
        }

        let consumed = (self.phase.floor() as usize).min(total_frames);
        if consumed > 0 {
            self.buf.drain(..consumed * 2);
            self.phase -= consumed as f64;
        }
    }

    pub fn flush_remaining(&mut self, out: &mut Vec<f32>) {
        if self.buf.len() >= 2 {
            out.extend_from_slice(&self.buf);
            self.buf.clear();
            self.phase = 0.0;
        }
    }
}
