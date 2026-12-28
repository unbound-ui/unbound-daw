mod fft;
mod stretcher;

use crate::time_stretch::clamp_stretch_ratio;

pub use stretcher::PhaseVocoderStretcher;

const DEFAULT_PV_FFT_SIZE_LOW_SR: usize = 1024;
const DEFAULT_PV_FFT_SIZE_HIGH_SR: usize = 2048;
const HIGH_SR_THRESHOLD_HZ: u32 = 48_000;
const MIN_PV_FFT_SIZE: usize = 256;
const MAX_PV_FFT_SIZE: usize = 4096;
const DEFAULT_TRANSIENT_THRESHOLD: f64 = 2.2;
const DEFAULT_TRANSIENT_COOLDOWN_HOPS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseVocoderConfig {
    pub sample_rate_hz: u32,
    pub stretch_ratio: f64,
    pub fft_size: usize,
    pub synthesis_hop: usize,
    pub transient_threshold: f64,
    pub transient_cooldown_hops: usize,
}

impl PhaseVocoderConfig {
    pub fn new(sample_rate_hz: u32, stretch_ratio: f64) -> Self {
        let clamped_ratio = clamp_stretch_ratio(stretch_ratio);
        let fft_size = if sample_rate_hz > HIGH_SR_THRESHOLD_HZ {
            DEFAULT_PV_FFT_SIZE_HIGH_SR
        } else {
            DEFAULT_PV_FFT_SIZE_LOW_SR
        };
        let synthesis_hop = (fft_size / 4).max(1);
        Self {
            sample_rate_hz,
            stretch_ratio: clamped_ratio,
            fft_size,
            synthesis_hop,
            transient_threshold: DEFAULT_TRANSIENT_THRESHOLD,
            transient_cooldown_hops: DEFAULT_TRANSIENT_COOLDOWN_HOPS,
        }
    }

    pub(super) fn normalized(mut self) -> Self {
        self.stretch_ratio = clamp_stretch_ratio(self.stretch_ratio);
        let clamped_fft = self
            .fft_size
            .clamp(MIN_PV_FFT_SIZE, MAX_PV_FFT_SIZE)
            .next_power_of_two()
            .min(MAX_PV_FFT_SIZE);
        self.fft_size = clamped_fft;
        let max_hop = (clamped_fft / 2).max(1);
        self.synthesis_hop = if self.synthesis_hop == 0 {
            (clamped_fft / 4).max(1)
        } else {
            self.synthesis_hop.min(max_hop)
        };
        if !self.transient_threshold.is_finite() || self.transient_threshold <= 0.0 {
            self.transient_threshold = DEFAULT_TRANSIENT_THRESHOLD;
        }
        self
    }
}

pub fn stretch_stereo_phase_vocoder(
    src_l: &[f32],
    src_r: &[f32],
    sample_rate_hz: u32,
    stretch_ratio: f64,
) -> (Vec<f32>, Vec<f32>) {
    let src_len = src_l.len().min(src_r.len());
    if src_len == 0 {
        return (Vec::new(), Vec::new());
    }
    let ratio = clamp_stretch_ratio(stretch_ratio);
    let out_len = ((src_len as f64) * ratio).round().max(1.0) as usize;
    let mut out_l = vec![0.0_f32; out_len];
    let mut out_r = vec![0.0_f32; out_len];
    let mut stretcher = PhaseVocoderStretcher::new(sample_rate_hz, ratio);
    stretcher.render_block(&src_l[..src_len], &src_r[..src_len], &mut out_l, &mut out_r);
    (out_l, out_r)
}
