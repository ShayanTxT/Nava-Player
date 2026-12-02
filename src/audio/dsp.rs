use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub const EQ_FREQS: [f32; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const EQ_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1K", "2K", "4K", "8K", "16K",
];

pub fn preset_bands(preset: &str) -> [f32; 10] {
    match preset {
        "cozy" => [2.5, 3.0, 2.0, 0.5, -0.5, 0.0, 1.0, 2.0, 1.5, 0.5],
        "bass" => [6.5, 5.5, 4.0, 2.0, 0.5, 0.0, 0.0, 0.5, 1.0, 1.0],
        "vocal" => [-2.0, -1.5, -0.5, 1.0, 3.0, 4.0, 3.5, 2.0, 0.5, -0.5],
        "electronic" => [4.5, 3.5, 1.5, 0.0, -1.5, 0.5, 1.5, 3.5, 4.5, 4.0],
        "acoustic" => [2.0, 1.5, 1.0, 0.5, 1.5, 1.5, 2.5, 3.0, 2.5, 1.5],
        "late_night" => [-3.0, -1.5, 1.0, 2.5, 2.0, 1.5, 1.0, 0.0, -1.5, -3.0],
        _ => [0.0; 10],
    }
}

pub const PRESET_KEYS: &[&str] = &[
    "flat",
    "cozy",
    "bass",
    "vocal",
    "electronic",
    "acoustic",
    "late_night",
];

#[derive(Debug, Clone, Copy, Default)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn peaking(freq: f32, sample_rate: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::identity();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    pub fn low_shelf(freq: f32, sample_rate: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 {
            return Self::identity();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let sqrt_a = a.sqrt();
        let alpha = sin_w0 / 2.0 * (2.0_f32).sqrt();

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    pub fn high_shelf(freq: f32, sample_rate: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::identity();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let sqrt_a = a.sqrt();
        let alpha = sin_w0 / 2.0 * (2.0_f32).sqrt();

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f32, c: &BiquadCoeffs) -> f32 {
        let y = c.b0 * x + c.b1 * self.x1 + c.b2 * self.x2 - c.a1 * self.y1 - c.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = if y.is_finite() { y } else { 0.0 };
        self.y1
    }
}

/// Lock-free atomic DSP parameter block shared between UI and audio thread.
pub struct DspParams {
    pub seq: AtomicU64,
    pub eq_enabled: AtomicBool,
    pub muted: AtomicBool,
    pub volume: AtomicU32,        // f32 bits 0.0..=1.0
    pub preamp_db: AtomicU32,     // f32 bits
    pub replay_gain_db: AtomicU32,
    pub replay_gain_enabled: AtomicBool,
    pub sleep_fade: AtomicU32,    // f32 bits 0.0..=1.0
    pub speed: AtomicU32,         // f32 bits 0.5..=2.0
    pub bands_db: [AtomicU32; 10],
}

impl DspParams {
    pub fn new() -> Self {
        Self {
            seq: AtomicU64::new(1),
            eq_enabled: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            volume: AtomicU32::new(0.72_f32.to_bits()),
            preamp_db: AtomicU32::new(0.0_f32.to_bits()),
            replay_gain_db: AtomicU32::new(0.0_f32.to_bits()),
            replay_gain_enabled: AtomicBool::new(true),
            sleep_fade: AtomicU32::new(1.0_f32.to_bits()),
            speed: AtomicU32::new(1.0_f32.to_bits()),
            bands_db: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
        }
    }

    pub fn set_volume(&self, vol_0_100: u8) {
        let lin = (vol_0_100.min(100) as f32 / 100.0).powf(1.65);
        self.volume.store(lin.to_bits(), Ordering::Relaxed);
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn set_eq(&self, enabled: bool, preamp_db: f32, bands: &[f32; 10]) {
        self.eq_enabled.store(enabled, Ordering::Relaxed);
        self.preamp_db.store(preamp_db.to_bits(), Ordering::Relaxed);
        for (i, &val) in bands.iter().enumerate() {
            self.bands_db[i].store(val.to_bits(), Ordering::Relaxed);
        }
        self.seq.fetch_add(1, Ordering::Release);
    }

    pub fn set_replay_gain(&self, enabled: bool, track_db: Option<f32>) {
        self.replay_gain_enabled.store(enabled, Ordering::Relaxed);
        self.replay_gain_db
            .store(track_db.unwrap_or(0.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_speed(&self, speed: f32) {
        self.speed
            .store(speed.clamp(0.5, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_sleep_fade(&self, gain: f32) {
        self.sleep_fade
            .store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn get_speed(&self) -> f32 {
        f32::from_bits(self.speed.load(Ordering::Relaxed)).clamp(0.5, 2.0)
    }
}

/// Zero-allocation audio thread DSP processor.
pub struct DspProcessor {
    sample_rate: f32,
    last_seq: u64,
    eq_enabled: bool,
    preamp_gain: f32,
    coeffs: [BiquadCoeffs; 10],
    left: [BiquadState; 10],
    right: [BiquadState; 10],
}

impl DspProcessor {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000) as f32,
            last_seq: 0,
            eq_enabled: false,
            preamp_gain: 1.0,
            coeffs: [BiquadCoeffs::identity(); 10],
            left: [BiquadState::default(); 10],
            right: [BiquadState::default(); 10],
        }
    }

    pub fn reset_states(&mut self) {
        self.left = [BiquadState::default(); 10];
        self.right = [BiquadState::default(); 10];
    }

    pub fn sync(&mut self, params: &DspParams) {
        let seq = params.seq.load(Ordering::Acquire);
        if seq == self.last_seq {
            return;
        }
        self.last_seq = seq;
        self.eq_enabled = params.eq_enabled.load(Ordering::Relaxed);
        let preamp_db = f32::from_bits(params.preamp_db.load(Ordering::Relaxed));
        self.preamp_gain = 10.0_f32.powf(preamp_db / 20.0);

        for i in 0..10 {
            let db = f32::from_bits(params.bands_db[i].load(Ordering::Relaxed));
            self.coeffs[i] = match i {
                0 => BiquadCoeffs::low_shelf(EQ_FREQS[i], self.sample_rate, db),
                9 => BiquadCoeffs::high_shelf(EQ_FREQS[i], self.sample_rate, db),
                _ => BiquadCoeffs::peaking(EQ_FREQS[i], self.sample_rate, 1.414, db),
            };
        }
    }

    #[inline]
    pub fn process_stereo_interleaved(&mut self, buf: &mut [f32], params: &DspParams) {
        self.sync(params);

        let muted = params.muted.load(Ordering::Relaxed);
        if muted {
            buf.fill(0.0);
            return;
        }

        let vol = f32::from_bits(params.volume.load(Ordering::Relaxed));
        let fade = f32::from_bits(params.sleep_fade.load(Ordering::Relaxed));
        let rg = if params.replay_gain_enabled.load(Ordering::Relaxed) {
            let db = f32::from_bits(params.replay_gain_db.load(Ordering::Relaxed));
            10.0_f32.powf(db / 20.0).clamp(0.15, 2.5)
        } else {
            1.0
        };
        let gain = vol * fade * rg * if self.eq_enabled { self.preamp_gain } else { 1.0 };

        for frame in buf.chunks_exact_mut(2) {
            let mut l = frame[0];
            let mut r = frame[1];
            if self.eq_enabled {
                for b in 0..10 {
                    l = self.left[b].process(l, &self.coeffs[b]);
                    r = self.right[b].process(r, &self.coeffs[b]);
                }
            }
            frame[0] = soft_limit(l * gain);
            frame[1] = soft_limit(r * gain);
        }
    }
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.92 {
        x
    } else {
        let excess = a - 0.92;
        let compressed = 0.92 + 0.08 * (excess / (excess + 0.08));
        x.signum() * compressed.min(0.995)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eq_dsp_does_not_nan_or_clip() {
        let params = DspParams::new();
        params.set_volume(100);
        params.set_eq(true, 6.0, &[12.0; 10]);
        let mut dsp = DspProcessor::new(48000);
        let mut buf = vec![0.5_f32; 512];
        dsp.process_stereo_interleaved(&mut buf, &params);
        assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }
}
