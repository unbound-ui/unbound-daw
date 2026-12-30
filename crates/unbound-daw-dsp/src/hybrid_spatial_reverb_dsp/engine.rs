use std::f64::consts::FRAC_PI_2;

use crate::smoother::{DENORMAL_FLUSH_THRESHOLD, ParamSmoother, flush_denormal};

use super::damping_filter::{MAX_RT60_SECONDS, MIN_RT60_SECONDS};
use super::error::HybridReverbError;
use super::fft256::CONVOLVER_BLOCK_FRAMES;
use super::hadamard_fdn16::HadamardFdn16;
use super::upols_convolver::{UniformIrPartitionSet, UpolsConvolver};

pub const DEFAULT_CROSSFADE_FRAMES: usize = 64;
const MAX_PRE_DELAY_MS: f64 = 250.0;
const PARAM_SMOOTH_TAU_MS: f64 = 12.0;
const TELEMETRY_FLOOR_DB: f32 = -120.0;
const F32_DENORMAL_FLOOR: f32 = 1e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionSpec {
    pub max_order: u8,
    pub early_window_ms: f64,
    pub pre_delay_ms: f64,
    pub air_absorption_scale: f64,
    pub early_level_db: f64,
}

impl Default for EarlyReflectionSpec {
    fn default() -> Self {
        Self {
            max_order: 4,
            early_window_ms: 80.0,
            pre_delay_ms: 12.0,
            air_absorption_scale: 1.0,
            early_level_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FdnTailSpec {
    pub rt60_low_s: f64,
    pub rt60_mid_s: f64,
    pub rt60_high_s: f64,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub diffusion_pct: f64,
    pub mod_rate_hz: f64,
    pub mod_depth_cents: f64,
    pub late_level_db: f64,
    pub stereo_width_pct: f64,
    pub dry_wet_pct: f64,
}

impl Default for FdnTailSpec {
    fn default() -> Self {
        Self {
            rt60_low_s: 2.2,
            rt60_mid_s: 1.8,
            rt60_high_s: 1.1,
            low_crossover_hz: 250.0,
            high_crossover_hz: 4000.0,
            diffusion_pct: 75.0,
            mod_rate_hz: 0.45,
            mod_depth_cents: 6.0,
            late_level_db: -3.0,
            stereo_width_pct: 100.0,
            dry_wet_pct: 35.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HybridReverbTelemetry {
    pub early_rms_db: f32,
    pub late_rms_db: f32,
    pub wet_peak_l_db: f32,
    pub wet_peak_r_db: f32,
    pub crossfade_progress: f32,
    pub active_partitions: usize,
    pub effective_rt60_mid_s: f32,
}

#[derive(Debug, Clone)]
pub struct HybridSpatialReverbEngine {
    sample_rate: u32,
    convolver: UpolsConvolver,
    fdn: HadamardFdn16,
    pre_delay_l: Vec<f64>,
    pre_delay_r: Vec<f64>,
    pre_delay_mask: usize,
    pre_delay_write: usize,
    pre_delay_samples: ParamSmoother,
    early_gain: ParamSmoother,
    late_gain: ParamSmoother,
    dry_wet: ParamSmoother,
    diffusion: ParamSmoother,
    mod_rate_hz: ParamSmoother,
    mod_depth_cents: ParamSmoother,
    stereo_width: ParamSmoother,
    rt60_low_s: ParamSmoother,
    rt60_mid_s: ParamSmoother,
    rt60_high_s: ParamSmoother,
    low_crossover_hz: ParamSmoother,
    high_crossover_hz: ParamSmoother,
    damping_dirty: bool,
    dry_buf_l: [f64; CONVOLVER_BLOCK_FRAMES],
    dry_buf_r: [f64; CONVOLVER_BLOCK_FRAMES],
    predelay_buf_l: [f64; CONVOLVER_BLOCK_FRAMES],
    predelay_buf_r: [f64; CONVOLVER_BLOCK_FRAMES],
    early_raw_l: [f64; CONVOLVER_BLOCK_FRAMES],
    early_raw_r: [f64; CONVOLVER_BLOCK_FRAMES],
    telemetry: HybridReverbTelemetry,
}

impl HybridSpatialReverbEngine {
    pub fn new(
        sample_rate: u32,
        max_ir_partitions: usize,
        seed: u64,
    ) -> Result<Self, HybridReverbError> {
        if sample_rate == 0 {
            return Err(HybridReverbError::InvalidSampleRate(sample_rate));
        }
        let convolver = UpolsConvolver::new(max_ir_partitions)?;
        let fdn = HadamardFdn16::new(sample_rate, seed);

        let fs = f64::from(sample_rate);
        let max_pre_delay_samples = ((MAX_PRE_DELAY_MS * 0.001 * fs).ceil() as usize) + 16;
        let pre_delay_len = max_pre_delay_samples.next_power_of_two().max(64);

        let early_default = EarlyReflectionSpec::default();
        let tail_default = FdnTailSpec::default();

        let mut engine = Self {
            sample_rate,
            convolver,
            fdn,
            pre_delay_l: vec![0.0_f64; pre_delay_len],
            pre_delay_r: vec![0.0_f64; pre_delay_len],
            pre_delay_mask: pre_delay_len - 1,
            pre_delay_write: 0,
            pre_delay_samples: ParamSmoother::new(
                ms_to_samples(early_default.pre_delay_ms, fs, pre_delay_len),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            early_gain: ParamSmoother::new(
                db_to_linear_clamped(early_default.early_level_db),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            late_gain: ParamSmoother::new(
                db_to_linear_clamped(tail_default.late_level_db),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            dry_wet: ParamSmoother::new(
                (tail_default.dry_wet_pct * 0.01).clamp(0.0, 1.0),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            diffusion: ParamSmoother::new(
                (tail_default.diffusion_pct * 0.01).clamp(0.0, 1.0),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            mod_rate_hz: ParamSmoother::new(
                tail_default.mod_rate_hz.clamp(0.0, 10.0),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            mod_depth_cents: ParamSmoother::new(
                tail_default.mod_depth_cents.clamp(0.0, 100.0),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            stereo_width: ParamSmoother::new(
                (tail_default.stereo_width_pct * 0.01).clamp(0.0, 2.0),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            rt60_low_s: ParamSmoother::new(
                tail_default
                    .rt60_low_s
                    .clamp(MIN_RT60_SECONDS, MAX_RT60_SECONDS),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            rt60_mid_s: ParamSmoother::new(
                tail_default
                    .rt60_mid_s
                    .clamp(MIN_RT60_SECONDS, MAX_RT60_SECONDS),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            rt60_high_s: ParamSmoother::new(
                tail_default
                    .rt60_high_s
                    .clamp(MIN_RT60_SECONDS, MAX_RT60_SECONDS),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            low_crossover_hz: ParamSmoother::new(
                tail_default.low_crossover_hz.clamp(40.0, fs * 0.2),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            high_crossover_hz: ParamSmoother::new(
                tail_default.high_crossover_hz.clamp(500.0, fs * 0.45),
                PARAM_SMOOTH_TAU_MS,
                fs,
            ),
            damping_dirty: true,
            dry_buf_l: [0.0; CONVOLVER_BLOCK_FRAMES],
            dry_buf_r: [0.0; CONVOLVER_BLOCK_FRAMES],
            predelay_buf_l: [0.0; CONVOLVER_BLOCK_FRAMES],
            predelay_buf_r: [0.0; CONVOLVER_BLOCK_FRAMES],
            early_raw_l: [0.0; CONVOLVER_BLOCK_FRAMES],
            early_raw_r: [0.0; CONVOLVER_BLOCK_FRAMES],
            telemetry: HybridReverbTelemetry {
                early_rms_db: TELEMETRY_FLOOR_DB,
                late_rms_db: TELEMETRY_FLOOR_DB,
                wet_peak_l_db: TELEMETRY_FLOOR_DB,
                wet_peak_r_db: TELEMETRY_FLOOR_DB,
                crossfade_progress: 1.0,
                active_partitions: 0,
                effective_rt60_mid_s: tail_default.rt60_mid_s as f32,
            },
        };
        engine.sync_fdn_damping();
        Ok(engine)
    }

    pub fn stage_partition_set(
        &mut self,
        next: &UniformIrPartitionSet,
        crossfade_frames: usize,
    ) -> Result<(), HybridReverbError> {
        self.convolver.stage_partition_set(next, crossfade_frames)?;
        self.telemetry.crossfade_progress = self.convolver.crossfade_progress();
        self.telemetry.active_partitions = self.convolver.active_partitions();
        Ok(())
    }

    pub fn update_tail_params(&mut self, early: &EarlyReflectionSpec, tail: &FdnTailSpec) {
        let fs = f64::from(self.sample_rate);
        let pre_len = self.pre_delay_l.len();

        self.pre_delay_samples
            .set_target(ms_to_samples(early.pre_delay_ms, fs, pre_len));
        self.early_gain
            .set_target(db_to_linear_clamped(early.early_level_db));
        self.late_gain
            .set_target(db_to_linear_clamped(tail.late_level_db));
        self.dry_wet
            .set_target(sanitize_range(tail.dry_wet_pct * 0.01, 0.0, 1.0, 0.35));
        self.diffusion
            .set_target(sanitize_range(tail.diffusion_pct * 0.01, 0.0, 1.0, 0.75));
        self.mod_rate_hz
            .set_target(sanitize_range(tail.mod_rate_hz, 0.0, 10.0, 0.45));
        self.mod_depth_cents
            .set_target(sanitize_range(tail.mod_depth_cents, 0.0, 100.0, 6.0));
        self.stereo_width
            .set_target(sanitize_range(tail.stereo_width_pct * 0.01, 0.0, 2.0, 1.0));
        self.rt60_low_s.set_target(sanitize_range(
            tail.rt60_low_s,
            MIN_RT60_SECONDS,
            MAX_RT60_SECONDS,
            2.2,
        ));
        self.rt60_mid_s.set_target(sanitize_range(
            tail.rt60_mid_s,
            MIN_RT60_SECONDS,
            MAX_RT60_SECONDS,
            1.8,
        ));
        self.rt60_high_s.set_target(sanitize_range(
            tail.rt60_high_s,
            MIN_RT60_SECONDS,
            MAX_RT60_SECONDS,
            1.1,
        ));
        self.low_crossover_hz.set_target(sanitize_range(
            tail.low_crossover_hz,
            40.0,
            (fs * 0.2).max(80.0),
            250.0,
        ));
        self.high_crossover_hz.set_target(sanitize_range(
            tail.high_crossover_hz,
            500.0,
            (fs * 0.45).max(1000.0),
            4000.0,
        ));
        self.damping_dirty = true;
    }

    pub fn snap_params_to_targets(&mut self) {
        self.pre_delay_samples
            .reset(self.pre_delay_samples.target());
        self.early_gain.reset(self.early_gain.target());
        self.late_gain.reset(self.late_gain.target());
        self.dry_wet.reset(self.dry_wet.target());
        self.diffusion.reset(self.diffusion.target());
        self.mod_rate_hz.reset(self.mod_rate_hz.target());
        self.mod_depth_cents.reset(self.mod_depth_cents.target());
        self.stereo_width.reset(self.stereo_width.target());
        self.rt60_low_s.reset(self.rt60_low_s.target());
        self.rt60_mid_s.reset(self.rt60_mid_s.target());
        self.rt60_high_s.reset(self.rt60_high_s.target());
        self.low_crossover_hz.reset(self.low_crossover_hz.target());
        self.high_crossover_hz
            .reset(self.high_crossover_hz.target());
        self.sync_fdn_damping();
        self.telemetry.effective_rt60_mid_s = self.rt60_mid_s.current() as f32;
    }

    pub fn reset(&mut self) {
        self.convolver.reset();
        self.fdn.reset();
        self.pre_delay_l.fill(0.0);
        self.pre_delay_r.fill(0.0);
        self.pre_delay_write = 0;
        self.dry_buf_l.fill(0.0);
        self.dry_buf_r.fill(0.0);
        self.predelay_buf_l.fill(0.0);
        self.predelay_buf_r.fill(0.0);
        self.early_raw_l.fill(0.0);
        self.early_raw_r.fill(0.0);
        self.snap_params_to_targets();
        self.telemetry = HybridReverbTelemetry {
            early_rms_db: TELEMETRY_FLOOR_DB,
            late_rms_db: TELEMETRY_FLOOR_DB,
            wet_peak_l_db: TELEMETRY_FLOOR_DB,
            wet_peak_r_db: TELEMETRY_FLOOR_DB,
            crossfade_progress: self.convolver.crossfade_progress(),
            active_partitions: self.convolver.active_partitions(),
            effective_rt60_mid_s: self.rt60_mid_s.current() as f32,
        };
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let total = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let mut offset = 0_usize;
        while offset + CONVOLVER_BLOCK_FRAMES <= total {
            let end = offset + CONVOLVER_BLOCK_FRAMES;
            self.process_block_128(
                &in_l[offset..end],
                &in_r[offset..end],
                &mut out_l[offset..end],
                &mut out_r[offset..end],
            );
            offset = end;
        }
        if offset < total {
            let rem = total - offset;
            let mut pad_in_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
            let mut pad_in_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
            let mut pad_out_l = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
            let mut pad_out_r = [0.0_f32; CONVOLVER_BLOCK_FRAMES];
            pad_in_l[..rem].copy_from_slice(&in_l[offset..total]);
            pad_in_r[..rem].copy_from_slice(&in_r[offset..total]);
            self.process_block_128(&pad_in_l, &pad_in_r, &mut pad_out_l, &mut pad_out_r);
            out_l[offset..total].copy_from_slice(&pad_out_l[..rem]);
            out_r[offset..total].copy_from_slice(&pad_out_r[..rem]);
        }
    }

    pub fn process_offline(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
    ) -> Result<(Vec<f32>, Vec<f32>), HybridReverbError> {
        if in_l.len() != in_r.len() {
            return Err(HybridReverbError::ChannelLengthMismatch {
                left: in_l.len(),
                right: in_r.len(),
            });
        }
        let len = in_l.len();
        let mut out_l = vec![0.0_f32; len];
        let mut out_r = vec![0.0_f32; len];
        self.process_block(in_l, in_r, &mut out_l, &mut out_r);
        Ok((out_l, out_r))
    }

    pub fn telemetry_snapshot(&self) -> HybridReverbTelemetry {
        self.telemetry
    }

    pub fn all_internal_states_denormal_free(&self) -> bool {
        for &v in self
            .pre_delay_l
            .iter()
            .chain(self.pre_delay_r.iter())
            .chain(self.dry_buf_l.iter())
            .chain(self.dry_buf_r.iter())
            .chain(self.predelay_buf_l.iter())
            .chain(self.predelay_buf_r.iter())
            .chain(self.early_raw_l.iter())
            .chain(self.early_raw_r.iter())
        {
            if !v.is_finite() || (v != 0.0 && v.abs() < DENORMAL_FLUSH_THRESHOLD) {
                return false;
            }
        }
        self.convolver.all_states_denormal_free() && self.fdn.all_states_denormal_free()
    }

    fn sync_fdn_damping(&mut self) {
        self.fdn.update_damping(
            self.rt60_low_s.current(),
            self.rt60_mid_s.current(),
            self.rt60_high_s.current(),
            self.low_crossover_hz.current(),
            self.high_crossover_hz.current(),
        );
        self.damping_dirty = false;
    }

    fn damping_smoothers_settled(&self) -> bool {
        self.rt60_low_s.is_settled()
            && self.rt60_mid_s.is_settled()
            && self.rt60_high_s.is_settled()
            && self.low_crossover_hz.is_settled()
            && self.high_crossover_hz.is_settled()
    }

    fn process_block_128(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let mask = self.pre_delay_mask;
        let max_pd = (self.pre_delay_l.len() - 2) as f64;
        for i in 0..CONVOLVER_BLOCK_FRAMES {
            let dl = sanitize_input_f32(in_l[i]);
            let dr = sanitize_input_f32(in_r[i]);
            self.dry_buf_l[i] = dl;
            self.dry_buf_r[i] = dr;

            let wp = self.pre_delay_write;
            self.pre_delay_l[wp] = dl;
            self.pre_delay_r[wp] = dr;

            let delay_samps = self.pre_delay_samples.next().clamp(0.0, max_pd);
            self.predelay_buf_l[i] = read_linear_ring(&self.pre_delay_l, wp, mask, delay_samps);
            self.predelay_buf_r[i] = read_linear_ring(&self.pre_delay_r, wp, mask, delay_samps);
            self.pre_delay_write = (wp + 1) & mask;
        }

        self.convolver.process_block_128(
            &self.predelay_buf_l,
            &self.predelay_buf_r,
            &mut self.early_raw_l,
            &mut self.early_raw_r,
        );

        let mut early_sq_sum = 0.0_f64;
        let mut late_sq_sum = 0.0_f64;
        let mut wet_peak_l = 0.0_f64;
        let mut wet_peak_r = 0.0_f64;

        for i in 0..CONVOLVER_BLOCK_FRAMES {
            let need_damping_step = self.damping_dirty || !self.damping_smoothers_settled();
            if need_damping_step {
                let _ = self.rt60_low_s.next();
                let _ = self.rt60_mid_s.next();
                let _ = self.rt60_high_s.next();
                let _ = self.low_crossover_hz.next();
                let _ = self.high_crossover_hz.next();
                if (i & 15) == 0 || self.damping_dirty {
                    self.sync_fdn_damping();
                }
            }

            let early_g = self.early_gain.next();
            let late_g = self.late_gain.next();
            let mix = self.dry_wet.next().clamp(0.0, 1.0);
            let diff = self.diffusion.next();
            let m_rate = self.mod_rate_hz.next();
            let m_depth = self.mod_depth_cents.next();
            let width = self.stereo_width.next();

            let early_l = flush_denormal(self.early_raw_l[i] * early_g);
            let early_r = flush_denormal(self.early_raw_r[i] * early_g);

            let fdn_in_l = flush_denormal(0.5 * self.predelay_buf_l[i] + 0.5 * early_l);
            let fdn_in_r = flush_denormal(0.5 * self.predelay_buf_r[i] + 0.5 * early_r);
            let (late_raw_l, late_raw_r) = self
                .fdn
                .process_sample(fdn_in_l, fdn_in_r, diff, m_rate, m_depth, width);
            let late_l = flush_denormal(late_raw_l * late_g);
            let late_r = flush_denormal(late_raw_r * late_g);

            let wet_l = flush_denormal(early_l + late_l);
            let wet_r = flush_denormal(early_r + late_r);

            early_sq_sum += 0.5 * (early_l * early_l + early_r * early_r);
            late_sq_sum += 0.5 * (late_l * late_l + late_r * late_r);
            wet_peak_l = wet_peak_l.max(wet_l.abs());
            wet_peak_r = wet_peak_r.max(wet_r.abs());

            let (wet_mix_g, dry_mix_g) = (mix * FRAC_PI_2).sin_cos();
            let mixed_l = self.dry_buf_l[i] * dry_mix_g + wet_l * wet_mix_g;
            let mixed_r = self.dry_buf_r[i] * dry_mix_g + wet_r * wet_mix_g;

            out_l[i] = sanitize_output_f32(mixed_l);
            out_r[i] = sanitize_output_f32(mixed_r);
        }

        let inv_n = 1.0 / (CONVOLVER_BLOCK_FRAMES as f64);
        self.telemetry = HybridReverbTelemetry {
            early_rms_db: linear_to_db((early_sq_sum * inv_n).sqrt()),
            late_rms_db: linear_to_db((late_sq_sum * inv_n).sqrt()),
            wet_peak_l_db: linear_to_db(wet_peak_l),
            wet_peak_r_db: linear_to_db(wet_peak_r),
            crossfade_progress: self.convolver.crossfade_progress(),
            active_partitions: self.convolver.active_partitions(),
            effective_rt60_mid_s: self.rt60_mid_s.current() as f32,
        };
    }
}

#[inline]
fn read_linear_ring(buf: &[f64], write_pos: usize, mask: usize, delay: f64) -> f64 {
    let int_d = delay.floor() as usize;
    let frac = delay - (int_d as f64);
    let i0 = write_pos.wrapping_sub(int_d) & mask;
    let i1 = i0.wrapping_sub(1) & mask;
    flush_denormal(buf[i0] + (buf[i1] - buf[i0]) * frac)
}

#[inline]
fn sanitize_input_f32(v: f32) -> f64 {
    if v.is_finite() {
        flush_denormal(f64::from(v))
    } else {
        0.0
    }
}

#[inline]
fn sanitize_output_f32(v: f64) -> f32 {
    if !v.is_finite() {
        return 0.0;
    }
    let f = flush_denormal(v) as f32;
    if !f.is_finite() || f.abs() < F32_DENORMAL_FLOOR {
        0.0
    } else {
        f
    }
}

#[inline]
fn sanitize_range(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback.clamp(lo, hi)
    }
}

#[inline]
fn ms_to_samples(ms: f64, sample_rate: f64, buf_len: usize) -> f64 {
    let max_delay = (buf_len.saturating_sub(2)) as f64;
    let safe_ms = if ms.is_finite() {
        ms.clamp(0.0, MAX_PRE_DELAY_MS)
    } else {
        0.0
    };
    (safe_ms * 0.001 * sample_rate).clamp(0.0, max_delay)
}

#[inline]
fn db_to_linear_clamped(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    if db <= -120.0 {
        return 0.0;
    }
    10.0_f64.powf(db.clamp(-120.0, 24.0) / 20.0)
}

#[inline]
fn linear_to_db(v: f64) -> f32 {
    if !v.is_finite() || v <= 1e-6 {
        TELEMETRY_FLOOR_DB
    } else {
        (20.0 * v.log10()).clamp(f64::from(TELEMETRY_FLOOR_DB), 24.0) as f32
    }
}
