use thiserror::Error;

use super::fft::{MAX_INPAINT_BINS, MAX_INPAINT_FFT_SIZE, Radix2Fft, StftWindowPair};
use super::inpaint_ops::{
    FrameInpaintParams, InpaintHistory, InpaintScratch, SpectralFluxDetector, apply_inpaint_frame,
};
use crate::BLOCK_FRAMES;
use crate::numeric_stability::sanitize_and_clamp_f64;
use crate::smoother::flush_denormal;

const MAX_SAFE_SAMPLE_AMP: f64 = 64.0;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum SpectralInpaintError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(f64),
    #[error("invalid attenuation dB: {0}")]
    InvalidAttenuationDb(f64),
    #[error("invalid normalized parameter {name}: {value}")]
    InvalidNormalizedParam { name: &'static str, value: f64 },
    #[error("mismatched stereo buffer lengths: left={left}, right={right}")]
    BufferLengthMismatch { left: usize, right: usize },
    #[error("output buffer too small: required={required}, actual={actual}")]
    OutputBufferTooSmall { required: usize, actual: usize },
    #[error("failed to initialize FFT size: {0}")]
    InvalidFftSize(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InpaintFftSize {
    Size512,
    Size1024,
    Size2048,
    Size4096,
}

impl InpaintFftSize {
    pub fn as_usize(self) -> usize {
        match self {
            Self::Size512 => 512,
            Self::Size1024 => 1024,
            Self::Size2048 => 2048,
            Self::Size4096 => 4096,
        }
    }

    pub fn num_bins(self) -> usize {
        self.as_usize() / 2 + 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InpaintWindowKind {
    RootHann,
    BlackmanHarris4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InpaintOverlapFactor {
    X4,
    X8,
}

impl InpaintOverlapFactor {
    pub fn as_usize(self) -> usize {
        match self {
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InpaintMode {
    Attenuate,
    ReplaceInterpolate,
    PatternClone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InpaintOutputMode {
    Processed,
    Dry,
    ResidualDiff,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectralInpaintConfig {
    pub sample_rate_hz: f64,
    pub fft_size: InpaintFftSize,
    pub window_kind: InpaintWindowKind,
    pub overlap: InpaintOverlapFactor,
    pub mode: InpaintMode,
    pub output_mode: InpaintOutputMode,
    pub attenuation_db: f64,
    pub time_freq_balance: f64,
    pub transient_protect: f64,
    pub griffin_lim_iters: usize,
    pub wet_mix: f64,
}

impl Default for SpectralInpaintConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            fft_size: InpaintFftSize::Size2048,
            window_kind: InpaintWindowKind::RootHann,
            overlap: InpaintOverlapFactor::X4,
            mode: InpaintMode::ReplaceInterpolate,
            output_mode: InpaintOutputMode::Processed,
            attenuation_db: -36.0,
            time_freq_balance: 0.5,
            transient_protect: 0.5,
            griffin_lim_iters: 0,
            wet_mix: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InpaintTelemetrySnapshot {
    pub active_masked_bins: usize,
    pub mean_attenuation_db: f64,
    pub transient_flux: f64,
    pub latency_samples: usize,
    pub diff_column_db: [f32; 128],
}

impl Default for InpaintTelemetrySnapshot {
    fn default() -> Self {
        Self {
            active_masked_bins: 0,
            mean_attenuation_db: 0.0,
            transient_flux: 0.0,
            latency_samples: 0,
            diff_column_db: [0.0; 128],
        }
    }
}

#[derive(Debug, Clone)]
struct ChannelState {
    input_ring: Vec<f64>,
    ola_ring: Vec<f64>,
    dry_delay_ring: Vec<f64>,
    history: InpaintHistory,
    flux_detector: SpectralFluxDetector,
    scratch: InpaintScratch,
}

impl ChannelState {
    fn new() -> Self {
        Self {
            input_ring: vec![0.0_f64; MAX_INPAINT_FFT_SIZE],
            ola_ring: vec![0.0_f64; MAX_INPAINT_FFT_SIZE],
            dry_delay_ring: vec![0.0_f64; MAX_INPAINT_FFT_SIZE],
            history: InpaintHistory::new(),
            flux_detector: SpectralFluxDetector::new(),
            scratch: InpaintScratch::new(),
        }
    }

    fn reset(&mut self) {
        self.input_ring.fill(0.0);
        self.ola_ring.fill(0.0);
        self.dry_delay_ring.fill(0.0);
        self.history.reset();
        self.flux_detector.reset();
        self.scratch.reset();
    }
}

#[derive(Debug, Clone)]
pub struct SpectralInpaintEngine {
    config: SpectralInpaintConfig,
    fft: Radix2Fft,
    window: StftWindowPair,
    fft_re: Vec<f64>,
    fft_im: Vec<f64>,
    active_bin_mask: Vec<f64>,
    left: ChannelState,
    right: ChannelState,
    io_pos: usize,
    hop_counter: usize,
    last_telemetry: InpaintTelemetrySnapshot,
}

impl SpectralInpaintEngine {
    pub fn new(config: SpectralInpaintConfig) -> Result<Self, SpectralInpaintError> {
        validate_config(&config)?;
        let fft = Radix2Fft::new(config.fft_size.as_usize())
            .ok_or_else(|| SpectralInpaintError::InvalidFftSize(config.fft_size.as_usize()))?;
        let window = StftWindowPair::new(config.fft_size, config.window_kind, config.overlap);
        let telemetry = InpaintTelemetrySnapshot {
            latency_samples: config.fft_size.as_usize(),
            ..Default::default()
        };

        Ok(Self {
            config,
            fft,
            window,
            fft_re: vec![0.0_f64; MAX_INPAINT_FFT_SIZE],
            fft_im: vec![0.0_f64; MAX_INPAINT_FFT_SIZE],
            active_bin_mask: vec![0.0_f64; MAX_INPAINT_BINS],
            left: ChannelState::new(),
            right: ChannelState::new(),
            io_pos: 0,
            hop_counter: 0,
            last_telemetry: telemetry,
        })
    }

    pub fn config(&self) -> &SpectralInpaintConfig {
        &self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.config.fft_size.as_usize()
    }

    pub fn reset(&mut self) {
        self.fft_re.fill(0.0);
        self.fft_im.fill(0.0);
        self.left.reset();
        self.right.reset();
        self.io_pos = 0;
        self.hop_counter = 0;
        self.last_telemetry = InpaintTelemetrySnapshot {
            active_masked_bins: 0,
            mean_attenuation_db: 0.0,
            transient_flux: 0.0,
            latency_samples: self.config.fft_size.as_usize(),
            diff_column_db: [0.0; 128],
        };
    }

    pub fn set_config(
        &mut self,
        config: SpectralInpaintConfig,
    ) -> Result<(), SpectralInpaintError> {
        validate_config(&config)?;
        let geometry_changed = self.config.fft_size != config.fft_size
            || self.config.window_kind != config.window_kind
            || self.config.overlap != config.overlap;

        if geometry_changed {
            if !self.fft.configure(config.fft_size.as_usize()) {
                return Err(SpectralInpaintError::InvalidFftSize(
                    config.fft_size.as_usize(),
                ));
            }
            self.window
                .configure(config.fft_size, config.window_kind, config.overlap);
            self.config = config;
            self.reset();
        } else {
            self.config = config;
            self.last_telemetry.latency_samples = self.config.fft_size.as_usize();
        }
        Ok(())
    }

    pub fn set_active_bin_mask(&mut self, mask_weights: &[f32]) {
        let bins = self.config.fft_size.num_bins().min(MAX_INPAINT_BINS);
        let copy_len = mask_weights.len().min(bins);
        let mut k = 0_usize;
        while k < copy_len {
            let v = sanitize_and_clamp_f64(mask_weights[k] as f64, 1.0).max(0.0);
            self.active_bin_mask[k] = v;
            k += 1;
        }
        while k < MAX_INPAINT_BINS {
            self.active_bin_mask[k] = 0.0;
            k += 1;
        }
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<InpaintTelemetrySnapshot, SpectralInpaintError> {
        if left.len() != right.len() {
            return Err(SpectralInpaintError::BufferLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }

        let fft_size = self.config.fft_size.as_usize();
        let hop_size = self.window.hop_size();
        let mix = self.config.wet_mix.clamp(0.0, 1.0);
        let output_mode = self.config.output_mode;
        let params = FrameInpaintParams {
            mode: self.config.mode,
            attenuation_db: self.config.attenuation_db,
            time_freq_balance: self.config.time_freq_balance,
            transient_protect: self.config.transient_protect,
        };

        let mut i = 0_usize;
        while i < left.len() {
            let in_l = flush_denormal(sanitize_and_clamp_f64(left[i] as f64, MAX_SAFE_SAMPLE_AMP));
            let in_r = flush_denormal(sanitize_and_clamp_f64(right[i] as f64, MAX_SAFE_SAMPLE_AMP));

            let pos = self.io_pos;
            let dry_l = flush_denormal(self.left.dry_delay_ring[pos]);
            let dry_r = flush_denormal(self.right.dry_delay_ring[pos]);
            self.left.dry_delay_ring[pos] = in_l;
            self.right.dry_delay_ring[pos] = in_r;

            self.left.input_ring[pos] = in_l;
            self.right.input_ring[pos] = in_r;

            let wet_l = flush_denormal(self.left.ola_ring[pos]);
            let wet_r = flush_denormal(self.right.ola_ring[pos]);
            self.left.ola_ring[pos] = 0.0;
            self.right.ola_ring[pos] = 0.0;

            self.io_pos = (pos + 1) % fft_size;
            self.hop_counter += 1;

            if self.hop_counter == hop_size {
                self.hop_counter = 0;
                let metrics_l = process_channel_frame(
                    &mut self.left,
                    &self.fft,
                    &self.window,
                    &mut self.fft_re,
                    &mut self.fft_im,
                    &self.active_bin_mask,
                    &params,
                    fft_size,
                    self.io_pos,
                    &mut self.last_telemetry.diff_column_db,
                );
                let mut right_diff = [0.0_f32; 128];
                let metrics_r = process_channel_frame(
                    &mut self.right,
                    &self.fft,
                    &self.window,
                    &mut self.fft_re,
                    &mut self.fft_im,
                    &self.active_bin_mask,
                    &params,
                    fft_size,
                    self.io_pos,
                    &mut right_diff,
                );

                self.last_telemetry.active_masked_bins = metrics_l.active_masked_bins;
                self.last_telemetry.mean_attenuation_db =
                    0.5 * (metrics_l.mean_attenuation_db + metrics_r.mean_attenuation_db);
                self.last_telemetry.transient_flux =
                    metrics_l.transient_flux.max(metrics_r.transient_flux);
                self.last_telemetry.latency_samples = fft_size;

                let mut col = 0_usize;
                while col < 128 {
                    if right_diff[col] < self.last_telemetry.diff_column_db[col] {
                        self.last_telemetry.diff_column_db[col] = right_diff[col];
                    }
                    col += 1;
                }
            }

            let out_l = match output_mode {
                InpaintOutputMode::Processed => dry_l * (1.0 - mix) + wet_l * mix,
                InpaintOutputMode::Dry => dry_l,
                InpaintOutputMode::ResidualDiff => dry_l - wet_l,
            };
            let out_r = match output_mode {
                InpaintOutputMode::Processed => dry_r * (1.0 - mix) + wet_r * mix,
                InpaintOutputMode::Dry => dry_r,
                InpaintOutputMode::ResidualDiff => dry_r - wet_r,
            };

            left[i] = flush_denormal(sanitize_and_clamp_f64(out_l, MAX_SAFE_SAMPLE_AMP)) as f32;
            right[i] = flush_denormal(sanitize_and_clamp_f64(out_r, MAX_SAFE_SAMPLE_AMP)) as f32;
            i += 1;
        }

        Ok(self.last_telemetry.clone())
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<InpaintTelemetrySnapshot, SpectralInpaintError> {
        if in_l.len() != in_r.len() {
            return Err(SpectralInpaintError::BufferLengthMismatch {
                left: in_l.len(),
                right: in_r.len(),
            });
        }
        let len = in_l.len();
        if out_l.len() < len {
            return Err(SpectralInpaintError::OutputBufferTooSmall {
                required: len,
                actual: out_l.len(),
            });
        }
        if out_r.len() < len {
            return Err(SpectralInpaintError::OutputBufferTooSmall {
                required: len,
                actual: out_r.len(),
            });
        }

        let mut offset = 0_usize;
        let mut telemetry = self.last_telemetry.clone();
        while offset < len {
            let chunk = (len - offset).min(BLOCK_FRAMES);
            let end = offset + chunk;
            out_l[offset..end].copy_from_slice(&in_l[offset..end]);
            out_r[offset..end].copy_from_slice(&in_r[offset..end]);
            telemetry = self.process_block(&mut out_l[offset..end], &mut out_r[offset..end])?;
            offset = end;
        }
        Ok(telemetry)
    }

    pub fn process_offline_region(
        &mut self,
        input: &[f32],
        mask_frames: &[&[f32]],
        output: &mut [f32],
    ) -> Result<InpaintTelemetrySnapshot, SpectralInpaintError> {
        let len = input.len();
        if output.len() < len {
            return Err(SpectralInpaintError::OutputBufferTooSmall {
                required: len,
                actual: output.len(),
            });
        }

        self.reset();
        let fft_size = self.config.fft_size.as_usize();
        let hop_size = self.window.hop_size();
        let mix = self.config.wet_mix.clamp(0.0, 1.0);
        let output_mode = self.config.output_mode;
        let params = FrameInpaintParams {
            mode: self.config.mode,
            attenuation_db: self.config.attenuation_db,
            time_freq_balance: self.config.time_freq_balance,
            transient_protect: self.config.transient_protect,
        };

        let mut frame_idx = 0_usize;
        let mut i = 0_usize;
        while i < len {
            let in_s = flush_denormal(sanitize_and_clamp_f64(input[i] as f64, MAX_SAFE_SAMPLE_AMP));

            let pos = self.io_pos;
            let dry_s = flush_denormal(self.left.dry_delay_ring[pos]);
            self.left.dry_delay_ring[pos] = in_s;
            self.left.input_ring[pos] = in_s;

            let wet_s = flush_denormal(self.left.ola_ring[pos]);
            self.left.ola_ring[pos] = 0.0;

            self.io_pos = (pos + 1) % fft_size;
            self.hop_counter += 1;

            if self.hop_counter == hop_size {
                self.hop_counter = 0;
                if !mask_frames.is_empty() {
                    let clamped_idx = frame_idx.min(mask_frames.len() - 1);
                    self.set_active_bin_mask(mask_frames[clamped_idx]);
                    frame_idx += 1;
                }
                let metrics = process_channel_frame(
                    &mut self.left,
                    &self.fft,
                    &self.window,
                    &mut self.fft_re,
                    &mut self.fft_im,
                    &self.active_bin_mask,
                    &params,
                    fft_size,
                    self.io_pos,
                    &mut self.last_telemetry.diff_column_db,
                );
                self.last_telemetry.active_masked_bins = metrics.active_masked_bins;
                self.last_telemetry.mean_attenuation_db = metrics.mean_attenuation_db;
                self.last_telemetry.transient_flux = metrics.transient_flux;
                self.last_telemetry.latency_samples = fft_size;
            }

            let out_s = match output_mode {
                InpaintOutputMode::Processed => dry_s * (1.0 - mix) + wet_s * mix,
                InpaintOutputMode::Dry => dry_s,
                InpaintOutputMode::ResidualDiff => dry_s - wet_s,
            };
            output[i] = flush_denormal(sanitize_and_clamp_f64(out_s, MAX_SAFE_SAMPLE_AMP)) as f32;
            i += 1;
        }

        Ok(self.last_telemetry.clone())
    }
}

#[allow(clippy::too_many_arguments)]
fn process_channel_frame(
    ch: &mut ChannelState,
    fft: &Radix2Fft,
    window: &StftWindowPair,
    fft_re: &mut [f64],
    fft_im: &mut [f64],
    mask: &[f64],
    params: &FrameInpaintParams,
    fft_size: usize,
    io_pos: usize,
    diff_column_db: &mut [f32; 128],
) -> super::inpaint_ops::FrameInpaintMetrics {
    let ana = window.analysis();
    let syn = window.synthesis();

    let mut j = 0_usize;
    while j < fft_size {
        let idx = (io_pos + j) % fft_size;
        fft_re[j] = flush_denormal(ch.input_ring[idx] * ana[j]);
        fft_im[j] = 0.0;
        j += 1;
    }

    fft.forward(fft_re, fft_im);

    let metrics = apply_inpaint_frame(
        fft_re,
        fft_im,
        fft_size,
        mask,
        params,
        &mut ch.history,
        &mut ch.flux_detector,
        &mut ch.scratch,
        diff_column_db,
    );

    fft.inverse(fft_re, fft_im);

    j = 0;
    while j < fft_size {
        let idx = (io_pos + j) % fft_size;
        ch.ola_ring[idx] = flush_denormal(ch.ola_ring[idx] + fft_re[j] * syn[j]);
        j += 1;
    }

    metrics
}

fn validate_config(config: &SpectralInpaintConfig) -> Result<(), SpectralInpaintError> {
    if !config.sample_rate_hz.is_finite() || config.sample_rate_hz < 1000.0 {
        return Err(SpectralInpaintError::InvalidSampleRate(
            config.sample_rate_hz,
        ));
    }
    if !config.attenuation_db.is_finite()
        || config.attenuation_db < -120.0
        || config.attenuation_db > 0.0
    {
        return Err(SpectralInpaintError::InvalidAttenuationDb(
            config.attenuation_db,
        ));
    }
    if !config.time_freq_balance.is_finite()
        || config.time_freq_balance < 0.0
        || config.time_freq_balance > 1.0
    {
        return Err(SpectralInpaintError::InvalidNormalizedParam {
            name: "time_freq_balance",
            value: config.time_freq_balance,
        });
    }
    if !config.transient_protect.is_finite()
        || config.transient_protect < 0.0
        || config.transient_protect > 1.0
    {
        return Err(SpectralInpaintError::InvalidNormalizedParam {
            name: "transient_protect",
            value: config.transient_protect,
        });
    }
    if !config.wet_mix.is_finite() || config.wet_mix < 0.0 || config.wet_mix > 1.0 {
        return Err(SpectralInpaintError::InvalidNormalizedParam {
            name: "wet_mix",
            value: config.wet_mix,
        });
    }
    Ok(())
}
