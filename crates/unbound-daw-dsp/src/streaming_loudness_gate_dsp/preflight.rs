use std::collections::BTreeMap;

use crate::streaming_loudness_gate_dsp::analyzer::Bs1770LoudnessAnalyzer;
use crate::streaming_loudness_gate_dsp::isp_detector::TruePeakIspDetector;
use crate::streaming_loudness_gate_dsp::targets::{
    ALL_STREAMING_PLATFORM_TARGETS, PlatformNormalizationOutcome, StreamingPlatformTarget,
    evaluate_platform_outcome, platform_spec,
};

pub const MAX_PREFLIGHT_CHANNELS: usize = 8;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-24;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct PreflightMeasurementSnapshot {
    pub sample_rate_hz: f32,
    pub channels: usize,
    pub frames_processed: u64,
    pub integrated_lufs: f32,
    pub short_term_max_lufs: f32,
    pub momentary_max_lufs: f32,
    pub true_peak_dbtp: f32,
    pub lra_lu: f32,
    pub dc_offset_max_abs: f32,
    pub clipped_samples: u64,
    pub intersample_peak_events: u64,
    pub head_silence_ms: u32,
    pub tail_silence_ms: u32,
    pub sanitized_non_finite_count: u64,
    pub platform_outcomes: BTreeMap<StreamingPlatformTarget, PlatformNormalizationOutcome>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PreflightDspError {
    InvalidSampleRate(f32),
    ChannelCountOutOfRange(usize),
    BufferLengthMismatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GateVerdict {
    Pass,
    Warning,
    Reject,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformGateStatus {
    pub target: StreamingPlatformTarget,
    pub verdict: GateVerdict,
    pub outcome: PlatformNormalizationOutcome,
}

pub struct StreamingLoudnessPreflightKernel {
    sample_rate_hz: f32,
    channels: usize,
    frames_processed: u64,
    channel_dc_sum: [f64; MAX_PREFLIGHT_CHANNELS],
    last_samples: [f32; MAX_PREFLIGHT_CHANNELS],
    clipped_samples: u64,
    sanitized_non_finite_count: u64,
    isp_detector: TruePeakIspDetector,
    loudness: Bs1770LoudnessAnalyzer,
}

impl StreamingLoudnessPreflightKernel {
    pub fn new(sample_rate_hz: f32, channels: usize) -> Result<Self, PreflightDspError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PreflightDspError::InvalidSampleRate(sample_rate_hz));
        }
        if channels == 0 || channels > MAX_PREFLIGHT_CHANNELS {
            return Err(PreflightDspError::ChannelCountOutOfRange(channels));
        }
        Ok(Self {
            sample_rate_hz,
            channels,
            frames_processed: 0,
            channel_dc_sum: [0.0; MAX_PREFLIGHT_CHANNELS],
            last_samples: [0.0; MAX_PREFLIGHT_CHANNELS],
            clipped_samples: 0,
            sanitized_non_finite_count: 0,
            isp_detector: TruePeakIspDetector::new(),
            loudness: Bs1770LoudnessAnalyzer::new(sample_rate_hz, channels),
        })
    }

    pub fn reset(&mut self) {
        self.frames_processed = 0;
        self.channel_dc_sum = [0.0; MAX_PREFLIGHT_CHANNELS];
        self.last_samples = [0.0; MAX_PREFLIGHT_CHANNELS];
        self.clipped_samples = 0;
        self.sanitized_non_finite_count = 0;
        self.isp_detector.reset();
        self.loudness.reset();
    }

    pub fn process_block_rt(&mut self, interleaved: &[f32]) -> Result<(), PreflightDspError> {
        if !interleaved.len().is_multiple_of(self.channels) {
            return Err(PreflightDspError::BufferLengthMismatch);
        }
        let mut frame_buf = [0.0_f32; MAX_PREFLIGHT_CHANNELS];
        for raw_frame in interleaved.chunks_exact(self.channels) {
            for (ch, &sample) in raw_frame.iter().enumerate() {
                let sanitized = sanitize_sample(sample, &mut self.sanitized_non_finite_count);
                frame_buf[ch] = sanitized;
                self.last_samples[ch] = sanitized;
                self.channel_dc_sum[ch] += sanitized as f64;
                if sanitized.abs() >= 1.0 {
                    self.clipped_samples = self.clipped_samples.saturating_add(1);
                }
            }
            let active_slice = &frame_buf[..self.channels];
            self.isp_detector.process_frame(active_slice, self.channels);
            self.loudness
                .process_frame(active_slice, self.frames_processed);
            self.frames_processed = self.frames_processed.saturating_add(1);
        }
        Ok(())
    }

    pub fn last_samples(&self) -> &[f32] {
        &self.last_samples[..self.channels]
    }

    pub fn frames_processed(&self) -> u64 {
        self.frames_processed
    }

    pub fn true_peak_linear(&self) -> f32 {
        self.isp_detector.true_peak_linear()
    }

    pub fn evaluate_platforms(&self) -> PreflightMeasurementSnapshot {
        let integrated_lufs = self.loudness.integrated_lufs();
        let short_term_max_lufs = self.loudness.short_term_max_lufs();
        let momentary_max_lufs = self.loudness.momentary_max_lufs();
        let true_peak_dbtp = self.isp_detector.true_peak_dbtp();
        let lra_lu = self.loudness.lra_lu();
        let dc_offset_max_abs = self.compute_dc_offset_max_abs();
        let head_silence_ms = self.loudness.head_silence_ms(self.frames_processed);
        let tail_silence_ms = self.loudness.tail_silence_ms(self.frames_processed);

        let mut platform_outcomes = BTreeMap::new();
        for target in ALL_STREAMING_PLATFORM_TARGETS {
            let spec = platform_spec(target);
            let outcome = evaluate_platform_outcome(spec, integrated_lufs, true_peak_dbtp, lra_lu);
            platform_outcomes.insert(target, outcome);
        }

        PreflightMeasurementSnapshot {
            sample_rate_hz: self.sample_rate_hz,
            channels: self.channels,
            frames_processed: self.frames_processed,
            integrated_lufs,
            short_term_max_lufs,
            momentary_max_lufs,
            true_peak_dbtp,
            lra_lu,
            dc_offset_max_abs,
            clipped_samples: self.clipped_samples,
            intersample_peak_events: self.isp_detector.intersample_peak_events(),
            head_silence_ms,
            tail_silence_ms,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            platform_outcomes,
        }
    }

    pub fn evaluate_gate(&self, target: StreamingPlatformTarget) -> PlatformGateStatus {
        let snapshot = self.evaluate_platforms();
        let spec = platform_spec(target);
        let outcome = evaluate_platform_outcome(
            spec,
            snapshot.integrated_lufs,
            snapshot.true_peak_dbtp,
            snapshot.lra_lu,
        );
        let verdict = if !outcome.passes_true_peak
            || snapshot.clipped_samples > 0
            || snapshot.sanitized_non_finite_count > 0
        {
            GateVerdict::Reject
        } else if !outcome.passes_lra
            || snapshot.intersample_peak_events > 0
            || snapshot.dc_offset_max_abs > 0.01
        {
            GateVerdict::Warning
        } else {
            GateVerdict::Pass
        };
        PlatformGateStatus {
            target,
            verdict,
            outcome,
        }
    }

    fn compute_dc_offset_max_abs(&self) -> f32 {
        if self.frames_processed == 0 {
            return 0.0;
        }
        let inv_frames = 1.0 / (self.frames_processed as f64);
        let mut max_dc = 0.0_f64;
        for ch in 0..self.channels {
            let dc = (self.channel_dc_sum[ch] * inv_frames).abs();
            if dc > max_dc {
                max_dc = dc;
            }
        }
        max_dc as f32
    }
}

fn sanitize_sample(sample: f32, non_finite_count: &mut u64) -> f32 {
    if !sample.is_finite() {
        *non_finite_count = non_finite_count.saturating_add(1);
        0.0
    } else if sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        sample
    }
}
