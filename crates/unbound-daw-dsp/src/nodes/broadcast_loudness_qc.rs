use unbound_daw_core::broadcast_loudness_spec::{BroadcastLoudnessConfig, LoudnessStandardId};

use crate::BLOCK_FRAMES;
use crate::ebu_r128_meter_dsp::{
    EbuR128MeterConfig, EbuR128MeterDsp, LoudnessMeterSnapshot, LoudnessThresholds,
};
use crate::smoother::flush_denormal;
use crate::truepeak_limiter_dsp::{
    LimiterTelemetry, LoudnessNormAudition, LoudnessNormAuditionState, TruePeakLimiterDsp,
    TruePeakLimiterParams,
};

const fn param_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

const HASH_STANDARD: u64 = param_hash("standard");
const HASH_LIMITER_ENABLED: u64 = param_hash("limiter_enabled");
const HASH_CEILING_DBTP: u64 = param_hash("ceiling_dbtp");
const HASH_DRIVE_DB: u64 = param_hash("drive_db");
const HASH_LOOKAHEAD_MS: u64 = param_hash("lookahead_ms");
const HASH_HOLD_MS: u64 = param_hash("hold_ms");
const HASH_RELEASE_FAST_MS: u64 = param_hash("release_fast_ms");
const HASH_RELEASE_SLOW_MS: u64 = param_hash("release_slow_ms");
const HASH_STEREO_LINKED: u64 = param_hash("stereo_linked");
const HASH_NORM_AUDITION_ENABLED: u64 = param_hash("norm_audition_enabled");
const HASH_NORM_TARGET_LUFS: u64 = param_hash("norm_target_lufs");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BroadcastLoudnessTelemetrySnapshot {
    pub meter: LoudnessMeterSnapshot,
    pub limiter: LimiterTelemetry,
    pub audition: LoudnessNormAuditionState,
    pub limiter_enabled: bool,
    pub standard_index: u8,
    pub target_lufs: f64,
    pub ceiling_dbtp: f64,
}

#[must_use]
pub const fn standard_to_index(std_id: LoudnessStandardId) -> u8 {
    match std_id {
        LoudnessStandardId::EbuR128 => 0,
        LoudnessStandardId::AtscA85 => 1,
        LoudnessStandardId::AribTrB32 => 2,
        LoudnessStandardId::Spotify => 3,
        LoudnessStandardId::AppleMusic => 4,
        LoudnessStandardId::YouTube => 5,
        LoudnessStandardId::Netflix => 6,
        LoudnessStandardId::Douyin => 7,
        LoudnessStandardId::Bilibili => 8,
    }
}

#[must_use]
pub const fn index_to_standard(index: u16) -> Option<LoudnessStandardId> {
    match index {
        0 => Some(LoudnessStandardId::EbuR128),
        1 => Some(LoudnessStandardId::AtscA85),
        2 => Some(LoudnessStandardId::AribTrB32),
        3 => Some(LoudnessStandardId::Spotify),
        4 => Some(LoudnessStandardId::AppleMusic),
        5 => Some(LoudnessStandardId::YouTube),
        6 => Some(LoudnessStandardId::Netflix),
        7 => Some(LoudnessStandardId::Douyin),
        8 => Some(LoudnessStandardId::Bilibili),
        _ => None,
    }
}

fn make_thresholds(target_lufs: f64, ceiling_dbtp: f64) -> LoudnessThresholds {
    LoudnessThresholds {
        target_lufs,
        max_momentary_lufs: target_lufs + 6.0,
        max_short_term_lufs: target_lufs + 3.0,
        max_true_peak_dbtp: ceiling_dbtp,
        max_sample_peak_dbfs: -0.1,
    }
}

#[derive(Debug, Clone)]
pub struct BroadcastLoudnessQcProcessor {
    sample_rate_hz: f64,
    standard: LoudnessStandardId,
    limiter_enabled: bool,
    limiter_params: TruePeakLimiterParams,
    target_lufs: f64,
    meter: Option<EbuR128MeterDsp>,
    limiter: TruePeakLimiterDsp,
    audition: LoudnessNormAudition,
    scratch_l: [f64; BLOCK_FRAMES],
    scratch_r: [f64; BLOCK_FRAMES],
}

impl BroadcastLoudnessQcProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let safe_sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let standard = LoudnessStandardId::EbuR128;
        let profile = standard.profile();
        let limiter_params = TruePeakLimiterParams {
            ceiling_dbtp: profile.max_true_peak_dbtp.clamp(-24.0, -0.1),
            ..TruePeakLimiterParams::default()
        };
        let meter_cfg = EbuR128MeterConfig {
            sample_rate_hz: safe_sr,
            thresholds: make_thresholds(profile.target_lufs, profile.max_true_peak_dbtp),
            ..EbuR128MeterConfig::default()
        };
        let meter = EbuR128MeterDsp::new(meter_cfg).ok();
        let limiter = TruePeakLimiterDsp::new(safe_sr, limiter_params);
        let mut audition = LoudnessNormAudition::new(safe_sr);
        audition.set_enabled(false);
        Self {
            sample_rate_hz: safe_sr,
            standard,
            limiter_enabled: true,
            limiter_params,
            target_lufs: profile.target_lufs,
            meter,
            limiter,
            audition,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[must_use]
    pub fn from_core_config(sample_rate_hz: f64, config: &BroadcastLoudnessConfig) -> Self {
        let mut proc = Self::new(sample_rate_hz);
        proc.apply_core_config(config);
        proc
    }

    pub fn apply_core_config(&mut self, config: &BroadcastLoudnessConfig) {
        let clean = config.sanitized();
        self.standard = clean.primary_standard;
        let profile = self.standard.profile();
        self.target_lufs = clean.custom_target_lufs.unwrap_or(profile.target_lufs);
        self.limiter_params.ceiling_dbtp = clean.limiter_ceiling_dbtp.clamp(-24.0, -0.1);
        self.limiter.set_params(self.limiter_params);
        if let Some(meter) = &mut self.meter {
            let _ = meter.set_thresholds(make_thresholds(
                self.target_lufs,
                self.limiter_params.ceiling_dbtp,
            ));
        }
        self.audition.set_enabled(clean.norm_audition_enabled);
        let measured = self.meter_snapshot().integrated_lufs;
        if measured.is_finite() && measured > -70.0 {
            self.audition
                .set_target_and_measured_lufs(self.target_lufs, measured);
        }
    }

    pub fn reset(&mut self) {
        if let Some(meter) = &mut self.meter {
            meter.reset();
        }
        self.limiter.reset();
        self.audition.reset();
    }

    pub fn clear_exceed_latches(&mut self) {
        if let Some(meter) = &mut self.meter {
            meter.clear_exceed_latches();
        }
        self.limiter.reset_peak_hold();
    }

    #[must_use]
    pub fn latency_samples(&self) -> usize {
        self.limiter.latency_samples()
    }

    #[must_use]
    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[must_use]
    pub fn gain_reduction_db(&self) -> f32 {
        self.limiter.telemetry().gain_reduction_db as f32
    }

    #[must_use]
    pub fn meter_snapshot(&self) -> LoudnessMeterSnapshot {
        self.meter
            .as_ref()
            .map_or_else(LoudnessMeterSnapshot::default, EbuR128MeterDsp::snapshot)
    }

    #[must_use]
    pub fn limiter_telemetry(&self) -> LimiterTelemetry {
        self.limiter.telemetry()
    }

    #[must_use]
    pub fn telemetry_snapshot(&self) -> BroadcastLoudnessTelemetrySnapshot {
        BroadcastLoudnessTelemetrySnapshot {
            meter: self.meter_snapshot(),
            limiter: self.limiter.telemetry(),
            audition: self.audition.state(),
            limiter_enabled: self.limiter_enabled,
            standard_index: standard_to_index(self.standard),
            target_lufs: self.target_lufs,
            ceiling_dbtp: self.limiter_params.ceiling_dbtp,
        }
    }

    #[must_use]
    pub const fn limiter_params(&self) -> TruePeakLimiterParams {
        self.limiter_params
    }

    pub fn set_limiter_enabled(&mut self, enabled: bool) {
        self.limiter_enabled = enabled;
    }

    pub fn set_standard(&mut self, standard: LoudnessStandardId) {
        self.standard = standard;
        let profile = standard.profile();
        self.target_lufs = profile.target_lufs;
        self.limiter_params.ceiling_dbtp = profile.max_true_peak_dbtp.clamp(-24.0, -0.1);
        self.limiter.set_params(self.limiter_params);
        if let Some(meter) = &mut self.meter {
            let _ = meter.set_thresholds(make_thresholds(
                self.target_lufs,
                self.limiter_params.ceiling_dbtp,
            ));
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_LIMITER_ENABLED => {
                self.limiter_enabled = value >= 0.5;
                true
            }
            HASH_CEILING_DBTP => {
                self.limiter_params.ceiling_dbtp = value.clamp(-24.0, -0.1);
                self.limiter.set_params(self.limiter_params);
                if let Some(meter) = &mut self.meter {
                    let _ = meter.set_thresholds(make_thresholds(
                        self.target_lufs,
                        self.limiter_params.ceiling_dbtp,
                    ));
                }
                true
            }
            HASH_DRIVE_DB => {
                self.limiter_params.drive_db = value.clamp(0.0, 24.0);
                self.limiter.set_params(self.limiter_params);
                true
            }
            HASH_LOOKAHEAD_MS => {
                self.limiter_params.lookahead_ms = value.clamp(0.5, 10.0);
                self.limiter.set_params(self.limiter_params);
                true
            }
            HASH_HOLD_MS => {
                self.limiter_params.hold_ms = value.clamp(0.0, 50.0);
                self.limiter.set_params(self.limiter_params);
                true
            }
            HASH_RELEASE_FAST_MS => {
                self.limiter_params.release_fast_ms = value.clamp(5.0, 120.0);
                self.limiter.set_params(self.limiter_params);
                true
            }
            HASH_RELEASE_SLOW_MS => {
                self.limiter_params.release_slow_ms = value.clamp(40.0, 1_000.0);
                self.limiter.set_params(self.limiter_params);
                true
            }
            HASH_STEREO_LINKED => {
                self.limiter_params.stereo_linked = value >= 0.5;
                self.limiter.set_params(self.limiter_params);
                true
            }
            HASH_NORM_AUDITION_ENABLED => {
                self.audition.set_enabled(value >= 0.5);
                true
            }
            HASH_NORM_TARGET_LUFS => {
                self.target_lufs = value.clamp(-36.0, -5.0);
                if let Some(meter) = &mut self.meter {
                    let _ = meter.set_thresholds(make_thresholds(
                        self.target_lufs,
                        self.limiter_params.ceiling_dbtp,
                    ));
                }
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        if param_hash != HASH_STANDARD {
            return false;
        }
        let Some(std_id) = index_to_standard(index) else {
            return false;
        };
        self.set_standard(std_id);
        true
    }

    fn process_scratch_chunk(&mut self, chunk: usize) {
        if self.limiter_enabled {
            let _ = self
                .limiter
                .process_block(&mut self.scratch_l[..chunk], &mut self.scratch_r[..chunk]);
        }
        if let Some(meter) = &mut self.meter {
            let _ = meter.process_block(&self.scratch_l[..chunk], &self.scratch_r[..chunk]);
        }
        let measured = self.meter_snapshot().integrated_lufs;
        if self.audition.state().enabled && measured.is_finite() && measured > -70.0 {
            self.audition
                .set_target_and_measured_lufs(self.target_lufs, measured);
        }
        self.audition
            .process_block(&mut self.scratch_l[..chunk], &mut self.scratch_r[..chunk]);
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        start: usize,
        end: usize,
    ) {
        let limit = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let safe_end = end.min(limit);
        if start >= safe_end {
            return;
        }

        let mut offset = start;
        while offset < safe_end {
            let chunk = (safe_end - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                let sl = in_l[offset + i];
                let sr = in_r[offset + i];
                self.scratch_l[i] = if sl.is_finite() {
                    flush_denormal(sl)
                } else {
                    0.0
                };
                self.scratch_r[i] = if sr.is_finite() {
                    flush_denormal(sr)
                } else {
                    0.0
                };
            }
            self.process_scratch_chunk(chunk);
            for i in 0..chunk {
                let ol = self.scratch_l[i];
                let or = self.scratch_r[i];
                out_l[offset + i] = if ol.is_finite() {
                    flush_denormal(ol)
                } else {
                    0.0
                };
                out_r[offset + i] = if or.is_finite() {
                    flush_denormal(or)
                } else {
                    0.0
                };
            }
            offset += chunk;
        }
    }

    pub fn process_range_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        start: usize,
        end: usize,
    ) {
        let limit = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let safe_end = end.min(limit);
        if start >= safe_end {
            return;
        }

        let mut offset = start;
        while offset < safe_end {
            let chunk = (safe_end - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                let sl = in_l[offset + i];
                let sr = in_r[offset + i];
                self.scratch_l[i] = if sl.is_finite() {
                    flush_denormal(f64::from(sl))
                } else {
                    0.0
                };
                self.scratch_r[i] = if sr.is_finite() {
                    flush_denormal(f64::from(sr))
                } else {
                    0.0
                };
            }
            self.process_scratch_chunk(chunk);
            for i in 0..chunk {
                let ol = self.scratch_l[i];
                let or = self.scratch_r[i];
                out_l[offset + i] = if ol.is_finite() {
                    flush_denormal(ol) as f32
                } else {
                    0.0
                };
                out_r[offset + i] = if or.is_finite() {
                    flush_denormal(or) as f32
                } else {
                    0.0
                };
            }
            offset += chunk;
        }
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        self.process_range_f32(in_l, in_r, out_l, out_r, 0, frames);
    }
}
