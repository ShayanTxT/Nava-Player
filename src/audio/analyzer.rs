use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const RING_SIZE: usize = 2048;
const FFT_SIZE: usize = 1024;
pub const NUM_BARS: usize = 36;

/// Lock-free ring buffer written by the audio callback and sampled lazily by the UI.
pub struct AudioTap {
    samples: Box<[AtomicUsize; RING_SIZE]>, // stores f32 bits
    write_pos: AtomicUsize,
}

impl AudioTap {
    pub fn new() -> Self {
        let vec: Vec<AtomicUsize> = (0..RING_SIZE).map(|_| AtomicUsize::new(0)).collect();
        let boxed: Box<[AtomicUsize; RING_SIZE]> = vec.try_into().unwrap();
        Self {
            samples: boxed,
            write_pos: AtomicUsize::new(0),
        }
    }

    #[inline]
    pub fn push_stereo(&self, interleaved: &[f32]) {
        let mut pos = self.write_pos.load(Ordering::Relaxed);
        // Downsample by 2 for 24kHz effective Nyquist (covers 20Hz..12kHz nicely with 1024 FFT = 23Hz/bin!)
        let mut i = 0;
        while i + 3 < interleaved.len() {
            let mono = 0.5 * (interleaved[i] + interleaved[i + 1]);
            self.samples[pos & (RING_SIZE - 1)].store(mono.to_bits() as usize, Ordering::Relaxed);
            pos = pos.wrapping_add(1);
            i += 4;
        }
        self.write_pos.store(pos, Ordering::Release);
    }

    pub fn read_latest(&self, out: &mut [f32; FFT_SIZE]) {
        let end = self.write_pos.load(Ordering::Acquire);
        let start = end.wrapping_sub(FFT_SIZE);
        for (i, dst) in out.iter_mut().enumerate() {
            let bits = self.samples[start.wrapping_add(i) & (RING_SIZE - 1)].load(Ordering::Relaxed);
            *dst = f32::from_bits(bits as u32);
        }
    }
}

pub struct SpectrumAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    window: [f32; FFT_SIZE],
    raw: [f32; FFT_SIZE],
    scratch: Vec<Complex<f32>>,
    bins: Vec<Complex<f32>>,
    pub bars: [f32; NUM_BARS],
    pub peaks: [f32; NUM_BARS],
    pub level_rms: f32,
}

impl SpectrumAnalyzer {
    pub fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let mut window = [0.0_f32; FFT_SIZE];
        for (i, w) in window.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos());
        }
        let scratch = vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];
        let bins = vec![Complex::new(0.0, 0.0); FFT_SIZE];
        Self {
            fft,
            window,
            raw: [0.0; FFT_SIZE],
            scratch,
            bins,
            bars: [0.0; NUM_BARS],
            peaks: [0.0; NUM_BARS],
            level_rms: 0.0,
        }
    }

    pub fn update(&mut self, tap: &AudioTap, playing: bool) {
        if !playing {
            let mut any = false;
            for i in 0..NUM_BARS {
                self.bars[i] *= 0.80;
                self.peaks[i] = (self.peaks[i] - 0.02).max(0.0);
                if self.bars[i] > 0.005 {
                    any = true;
                } else {
                    self.bars[i] = 0.0;
                }
            }
            if !any {
                self.level_rms = 0.0;
            }
            return;
        }

        tap.read_latest(&mut self.raw);
        let mut sum_sq = 0.0_f32;
        for i in 0..FFT_SIZE {
            let s = self.raw[i];
            sum_sq += s * s;
            self.bins[i] = Complex::new(s * self.window[i], 0.0);
        }
        self.level_rms = (sum_sq / FFT_SIZE as f32).sqrt().min(1.0);
        self.fft
            .process_with_scratch(&mut self.bins, &mut self.scratch);

        let max_bin = (FFT_SIZE / 2 - 1) as f32;
        for b in 0..NUM_BARS {
            let t0 = b as f32 / NUM_BARS as f32;
            let t1 = (b + 1) as f32 / NUM_BARS as f32;
            // Log mapping from bin 1..max_bin
            let lo = (1.0 * max_bin.powf(t0)).floor() as usize;
            let hi = ((1.0 * max_bin.powf(t1)).ceil() as usize)
                .max(lo + 1)
                .min(FFT_SIZE / 2);

            let mut mag = 0.0_f32;
            for k in lo..hi {
                mag = mag.max(self.bins[k].norm());
            }
            // Perceptual dB scale (-58 dB .. -4 dB)
            let normalized = (mag / (FFT_SIZE as f32 * 0.25)).max(1e-6);
            let db = 20.0 * normalized.log10();
            let target = ((db + 54.0) / 50.0).clamp(0.0, 1.0);

            if target > self.bars[b] {
                self.bars[b] = self.bars[b] * 0.35 + target * 0.65;
            } else {
                self.bars[b] = self.bars[b] * 0.78 + target * 0.22;
            }
            if self.bars[b] > self.peaks[b] {
                self.peaks[b] = self.bars[b];
            } else {
                self.peaks[b] = (self.peaks[b] - 0.012).max(self.bars[b]);
            }
        }
    }
}
