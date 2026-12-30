use crate::smoother::flush_denormal;

use super::config::{
    EbuR128MeterConfig, HOP_DURATION_SECS, LoudnessExceedFlags, LoudnessHistoryRing,
    LoudnessHistorySample, LoudnessMeterSnapshot, LoudnessThresholds, MOMENTARY_HOPS,
    SHORT_TERM_HOPS, SILENCE_FLOOR_DBFS, SILENCE_FLOOR_DBTP, SILENCE_FLOOR_LUFS,
    STEREO_CHANNEL_WEIGHT_L, STEREO_CHANNEL_WEIGHT_R,
};
use super::error::EbuR128MeterError;
use super::gating::{DualGateIntegrated, EbuTech3342Lra, energy_to_lufs};
use super::k_weighting::StereoKWeightingFilter;
use super::true_peak::{PolyphaseTruePeakDetector, linear_peak_to_dbtp};

fn linear_sample_peak_to_dbfs(peak: f64) -> f64 {
    if !peak.is_finite() || peak <= 1e-6 {
        SILENCE_FLOOR_DBFS
    } else {
        (20.0 * peak.log10()).max(SILENCE_FLOOR_DBFS)
    }
}

#[derive(Debug, Clone)]
pub struct EbuR128MeterDsp {
    config: EbuR128MeterConfig,
    hop_frames: usize,
    k_weighting: StereoKWeightingFilter,
    true_peak_detector: PolyphaseTruePeakDetector,
    integrated_gate: DualGateIntegrated,
    lra_gate: EbuTech3342Lra,
    history: LoudnessHistoryRing,
    hop_energies: [f64; SHORT_TERM_HOPS],
    hop_write_idx: usize,
    completed_hops: u64,
    hop_sum_sq_l: f64,
    hop_sum_sq_r: f64,
    hop_sample_count: usize,
    hop_true_peak_linear: f64,
    corr_lr_hops: [f64; MOMENTARY_HOPS],
    corr_ll_hops: [f64; MOMENTARY_HOPS],
    corr_rr_hops: [f64; MOMENTARY_HOPS],
    corr_hop_write_idx: usize,
    corr_completed_hops: usize,
    hop_sum_lr: f64,
    hop_sum_ll: f64,
    hop_sum_rr: f64,
    momentary_lufs: f64,
    short_term_lufs: f64,
    max_true_peak_linear: f64,
    block_true_peak_linear: f64,
    max_sample_peak_linear: f64,
    phase_correlation: f64,
    exceed_flags: LoudnessExceedFlags,
    processed_frames: u64,
}

impl EbuR128MeterDsp {
    pub fn new(config: EbuR128MeterConfig) -> Result<Self, EbuR128MeterError> {
        config.validate()?;
        let hop_frames = ((config.sample_rate_hz * HOP_DURATION_SECS).round() as usize).max(1);
        let history = LoudnessHistoryRing::new(config.history_capacity)?;
        Ok(Self {
            config,
            hop_frames,
            k_weighting: StereoKWeightingFilter::new(config.sample_rate_hz),
            true_peak_detector: PolyphaseTruePeakDetector::new(config.oversampling),
            integrated_gate: DualGateIntegrated::new(config.max_exact_gate_blocks),
            lra_gate: EbuTech3342Lra::new(config.max_exact_gate_blocks),
            history,
            hop_energies: [0.0; SHORT_TERM_HOPS],
            hop_write_idx: 0,
            completed_hops: 0,
            hop_sum_sq_l: 0.0,
            hop_sum_sq_r: 0.0,
            hop_sample_count: 0,
            hop_true_peak_linear: 0.0,
            corr_lr_hops: [0.0; MOMENTARY_HOPS],
            corr_ll_hops: [0.0; MOMENTARY_HOPS],
            corr_rr_hops: [0.0; MOMENTARY_HOPS],
            corr_hop_write_idx: 0,
            corr_completed_hops: 0,
            hop_sum_lr: 0.0,
            hop_sum_ll: 0.0,
            hop_sum_rr: 0.0,
            momentary_lufs: SILENCE_FLOOR_LUFS,
            short_term_lufs: SILENCE_FLOOR_LUFS,
            max_true_peak_linear: 0.0,
            block_true_peak_linear: 0.0,
            max_sample_peak_linear: 0.0,
            phase_correlation: 0.0,
            exceed_flags: LoudnessExceedFlags::default(),
            processed_frames: 0,
        })
    }

    pub fn new_for_sample_rate(sample_rate_hz: f64) -> Result<Self, EbuR128MeterError> {
        Self::new(EbuR128MeterConfig::for_sample_rate(sample_rate_hz))
    }

    pub const fn config(&self) -> EbuR128MeterConfig {
        self.config
    }

    pub const fn hop_frames(&self) -> usize {
        self.hop_frames
    }

    pub fn set_thresholds(
        &mut self,
        thresholds: LoudnessThresholds,
    ) -> Result<(), EbuR128MeterError> {
        thresholds.validate()?;
        self.config.thresholds = thresholds;
        Ok(())
    }

    pub fn clear_exceed_latches(&mut self) {
        self.exceed_flags = LoudnessExceedFlags::default();
    }

    pub fn reset(&mut self) {
        self.k_weighting.reset();
        self.true_peak_detector.reset();
        self.integrated_gate.reset();
        self.lra_gate.reset();
        self.history.clear();
        self.hop_energies.fill(0.0);
        self.hop_write_idx = 0;
        self.completed_hops = 0;
        self.hop_sum_sq_l = 0.0;
        self.hop_sum_sq_r = 0.0;
        self.hop_sample_count = 0;
        self.hop_true_peak_linear = 0.0;
        self.corr_lr_hops.fill(0.0);
        self.corr_ll_hops.fill(0.0);
        self.corr_rr_hops.fill(0.0);
        self.corr_hop_write_idx = 0;
        self.corr_completed_hops = 0;
        self.hop_sum_lr = 0.0;
        self.hop_sum_ll = 0.0;
        self.hop_sum_rr = 0.0;
        self.momentary_lufs = SILENCE_FLOOR_LUFS;
        self.short_term_lufs = SILENCE_FLOOR_LUFS;
        self.max_true_peak_linear = 0.0;
        self.block_true_peak_linear = 0.0;
        self.max_sample_peak_linear = 0.0;
        self.phase_correlation = 0.0;
        self.exceed_flags = LoudnessExceedFlags::default();
        self.processed_frames = 0;
    }

    pub fn history(&self) -> &LoudnessHistoryRing {
        &self.history
    }

    pub fn snapshot(&self) -> LoudnessMeterSnapshot {
        let integrated_lufs = self.integrated_gate.integrated_lufs();
        let true_peak_dbtp = linear_peak_to_dbtp(self.max_true_peak_linear);
        let block_true_peak_dbtp = linear_peak_to_dbtp(self.block_true_peak_linear);
        let sample_peak_dbfs = linear_sample_peak_to_dbfs(self.max_sample_peak_linear);
        let plr_lu = if self.integrated_gate.valid_blocks() > 0
            && true_peak_dbtp > SILENCE_FLOOR_DBTP
            && integrated_lufs > SILENCE_FLOOR_LUFS
        {
            (true_peak_dbtp - integrated_lufs).max(0.0)
        } else {
            0.0
        };

        LoudnessMeterSnapshot {
            momentary_lufs: self.momentary_lufs,
            short_term_lufs: self.short_term_lufs,
            integrated_lufs,
            lra_lu: self.lra_gate.lra_lu(),
            true_peak_dbtp,
            block_true_peak_dbtp,
            sample_peak_dbfs,
            plr_lu,
            phase_correlation: self.phase_correlation,
            exceed_flags: self.exceed_flags,
            processed_frames: self.processed_frames,
            valid_integrated_blocks: self.integrated_gate.valid_blocks(),
            valid_lra_blocks: self.lra_gate.valid_blocks(),
        }
    }

    pub fn process_block(
        &mut self,
        left: &[f64],
        right: &[f64],
    ) -> Result<LoudnessMeterSnapshot, EbuR128MeterError> {
        if left.len() != right.len() {
            return Err(EbuR128MeterError::MismatchedChannelLength {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        self.block_true_peak_linear = 0.0;
        for (&l, &r) in left.iter().zip(right.iter()) {
            self.process_frame_internal(l, r);
        }
        self.update_phase_correlation_live();
        Ok(self.snapshot())
    }

    pub fn process_block_f32(
        &mut self,
        left: &[f32],
        right: &[f32],
    ) -> Result<LoudnessMeterSnapshot, EbuR128MeterError> {
        if left.len() != right.len() {
            return Err(EbuR128MeterError::MismatchedChannelLength {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        self.block_true_peak_linear = 0.0;
        for (&l, &r) in left.iter().zip(right.iter()) {
            self.process_frame_internal(f64::from(l), f64::from(r));
        }
        self.update_phase_correlation_live();
        Ok(self.snapshot())
    }

    pub fn process_interleaved(
        &mut self,
        interleaved: &[f64],
    ) -> Result<LoudnessMeterSnapshot, EbuR128MeterError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(EbuR128MeterError::OddInterleavedLength {
                len: interleaved.len(),
            });
        }
        self.block_true_peak_linear = 0.0;
        for pair in interleaved.as_chunks::<2>().0 {
            self.process_frame_internal(pair[0], pair[1]);
        }
        self.update_phase_correlation_live();
        Ok(self.snapshot())
    }

    pub fn measure_offline(
        config: EbuR128MeterConfig,
        left: &[f64],
        right: &[f64],
    ) -> Result<LoudnessMeterSnapshot, EbuR128MeterError> {
        let mut meter = Self::new(config)?;
        meter.process_block(left, right)
    }

    pub fn measure_offline_with_history(
        config: EbuR128MeterConfig,
        left: &[f64],
        right: &[f64],
    ) -> Result<(LoudnessMeterSnapshot, LoudnessHistoryRing), EbuR128MeterError> {
        let mut meter = Self::new(config)?;
        let snapshot = meter.process_block(left, right)?;
        Ok((snapshot, meter.history))
    }

    #[inline]
    fn process_frame_internal(&mut self, raw_left: f64, raw_right: f64) {
        let l = if raw_left.is_finite() {
            flush_denormal(raw_left)
        } else {
            0.0
        };
        let r = if raw_right.is_finite() {
            flush_denormal(raw_right)
        } else {
            0.0
        };

        let sample_peak = l.abs().max(r.abs());
        if sample_peak > self.max_sample_peak_linear {
            self.max_sample_peak_linear = sample_peak;
        }
        if linear_sample_peak_to_dbfs(sample_peak) > self.config.thresholds.max_sample_peak_dbfs {
            self.exceed_flags.sample_peak_exceeded = true;
        }

        let tp = self.true_peak_detector.process_frame(l, r);
        if tp > self.block_true_peak_linear {
            self.block_true_peak_linear = tp;
        }
        if tp > self.hop_true_peak_linear {
            self.hop_true_peak_linear = tp;
        }
        if tp > self.max_true_peak_linear {
            self.max_true_peak_linear = tp;
        }
        if linear_peak_to_dbtp(tp) > self.config.thresholds.max_true_peak_dbtp {
            self.exceed_flags.true_peak_exceeded = true;
        }

        let (kl, kr) = self.k_weighting.process_stereo(l, r);
        self.hop_sum_sq_l += kl * kl;
        self.hop_sum_sq_r += kr * kr;

        self.hop_sum_lr += l * r;
        self.hop_sum_ll += l * l;
        self.hop_sum_rr += r * r;

        self.hop_sample_count += 1;
        self.processed_frames += 1;

        if self.hop_sample_count >= self.hop_frames {
            self.finalize_hop();
        }
    }

    fn finalize_hop(&mut self) {
        let inv_n = 1.0 / (self.hop_frames as f64);
        let ms_l = flush_denormal(self.hop_sum_sq_l * inv_n);
        let ms_r = flush_denormal(self.hop_sum_sq_r * inv_n);
        let hop_energy = STEREO_CHANNEL_WEIGHT_L * ms_l + STEREO_CHANNEL_WEIGHT_R * ms_r;

        self.hop_energies[self.hop_write_idx] = hop_energy;
        self.hop_write_idx = (self.hop_write_idx + 1) % SHORT_TERM_HOPS;
        self.completed_hops += 1;

        self.corr_lr_hops[self.corr_hop_write_idx] = flush_denormal(self.hop_sum_lr);
        self.corr_ll_hops[self.corr_hop_write_idx] = flush_denormal(self.hop_sum_ll);
        self.corr_rr_hops[self.corr_hop_write_idx] = flush_denormal(self.hop_sum_rr);
        self.corr_hop_write_idx = (self.corr_hop_write_idx + 1) % MOMENTARY_HOPS;
        if self.corr_completed_hops < MOMENTARY_HOPS {
            self.corr_completed_hops += 1;
        }

        self.hop_sum_sq_l = 0.0;
        self.hop_sum_sq_r = 0.0;
        self.hop_sum_lr = 0.0;
        self.hop_sum_ll = 0.0;
        self.hop_sum_rr = 0.0;
        self.hop_sample_count = 0;

        if self.completed_hops >= MOMENTARY_HOPS as u64 {
            let mut sum_m = 0.0;
            for back in 1..=MOMENTARY_HOPS {
                let idx = (self.hop_write_idx + SHORT_TERM_HOPS - back) % SHORT_TERM_HOPS;
                sum_m += self.hop_energies[idx];
            }
            let z_m = flush_denormal(sum_m / (MOMENTARY_HOPS as f64));
            self.momentary_lufs = energy_to_lufs(z_m);
            if self.momentary_lufs > self.config.thresholds.max_momentary_lufs {
                self.exceed_flags.momentary_exceeded = true;
            }
            self.integrated_gate.push_block_energy(z_m);
            if self.integrated_gate.valid_blocks() > 0
                && self.integrated_gate.integrated_lufs() > self.config.thresholds.target_lufs
            {
                self.exceed_flags.integrated_exceeded = true;
            }
        }

        if self.completed_hops >= SHORT_TERM_HOPS as u64 {
            let mut sum_s = 0.0;
            for &e in &self.hop_energies {
                sum_s += e;
            }
            let z_s = flush_denormal(sum_s / (SHORT_TERM_HOPS as f64));
            self.short_term_lufs = energy_to_lufs(z_s);
            if self.short_term_lufs > self.config.thresholds.max_short_term_lufs {
                self.exceed_flags.short_term_exceeded = true;
            }
            self.lra_gate.push_short_term_energy(z_s);
        }

        let hop_tp_dbtp = linear_peak_to_dbtp(self.hop_true_peak_linear);
        let hop_tp_exceeded = hop_tp_dbtp > self.config.thresholds.max_true_peak_dbtp;
        self.hop_true_peak_linear = 0.0;

        self.history.push(LoudnessHistorySample {
            timestamp_secs: (self.processed_frames as f64) / self.config.sample_rate_hz,
            momentary_lufs: self.momentary_lufs,
            short_term_lufs: self.short_term_lufs,
            integrated_lufs: self.integrated_gate.integrated_lufs(),
            true_peak_dbtp: hop_tp_dbtp,
            true_peak_exceeded: hop_tp_exceeded,
        });
    }

    fn update_phase_correlation_live(&mut self) {
        let mut sum_lr = self.hop_sum_lr;
        let mut sum_ll = self.hop_sum_ll;
        let mut sum_rr = self.hop_sum_rr;

        for i in 0..self.corr_completed_hops {
            sum_lr += self.corr_lr_hops[i];
            sum_ll += self.corr_ll_hops[i];
            sum_rr += self.corr_rr_hops[i];
        }

        let denom = (sum_ll * sum_rr).sqrt();
        if denom.is_finite() && denom > 1e-18 {
            self.phase_correlation = flush_denormal((sum_lr / denom).clamp(-1.0, 1.0));
        } else {
            self.phase_correlation = 0.0;
        }
    }
}
