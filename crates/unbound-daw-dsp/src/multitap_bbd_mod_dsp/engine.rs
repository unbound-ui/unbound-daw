use crate::smoother::ParamSmoother;
use crate::{BLOCK_FRAMES, RenderSeed};

use super::analog_color::AnalogColorProcessor;
use super::diffuser::StereoAllpassDiffuser;
use super::feedback_svf_duck::{FeedbackSvfFilter, SidechainDucker};
use super::mod_chain::DualStageModChain;
use super::plan_dto::{
    MODFX_DSP_MAX_TAPS, MODFX_MAX_SAMPLE_RATE, MODFX_MIN_SAMPLE_RATE, ModFxCompiledRuntimePlan,
    ModFxDspError, ModFxDspPatchSnapshot, ModInsertionPoint, clamp_finite_f64, db_to_linear_f64,
    sanitize_f32, sanitize_f64,
};
use super::ring_delay::MultiTapRingDelay;
use super::telemetry::{ModFxTelemetrySnapshot, TelemetryCollector};

pub struct MultiTapBbdModDspEngine {
    sample_rate: u32,
    delay: MultiTapRingDelay,
    color: AnalogColorProcessor,
    feedback_svf: FeedbackSvfFilter,
    ducker: SidechainDucker,
    diffuser: StereoAllpassDiffuser,
    mod_chain: DualStageModChain,
    telemetry: TelemetryCollector,
    dry_wet_smoother: ParamSmoother,
    stereo_width_smoother: ParamSmoother,
    output_trim_smoother: ParamSmoother,
    target_dry_wet: f64,
    target_stereo_width: f64,
    target_output_trim: f64,
    has_applied_plan: bool,
}

impl MultiTapBbdModDspEngine {
    pub fn new(sample_rate: u32, seed: RenderSeed) -> Result<Self, ModFxDspError> {
        if !(MODFX_MIN_SAMPLE_RATE..=MODFX_MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(ModFxDspError::InvalidSampleRate(sample_rate));
        }
        let sr = f64::from(sample_rate);
        let mut engine = Self {
            sample_rate,
            delay: MultiTapRingDelay::new(sr),
            color: AnalogColorProcessor::new(sr, seed),
            feedback_svf: FeedbackSvfFilter::new(sr),
            ducker: SidechainDucker::new(sr),
            diffuser: StereoAllpassDiffuser::new(sr),
            mod_chain: DualStageModChain::new(sr, seed),
            telemetry: TelemetryCollector::new(sr),
            dry_wet_smoother: ParamSmoother::new(0.5, 10.0, sr),
            stereo_width_smoother: ParamSmoother::new(1.0, 10.0, sr),
            output_trim_smoother: ParamSmoother::new(1.0, 10.0, sr),
            target_dry_wet: 0.5,
            target_stereo_width: 1.0,
            target_output_trim: 1.0,
            has_applied_plan: false,
        };
        let default_patch = ModFxDspPatchSnapshot::default();
        let default_plan = ModFxCompiledRuntimePlan {
            sample_rate,
            ..Default::default()
        };
        engine.apply_plan_and_params(&default_patch, &default_plan);
        engine.reset(seed);
        Ok(engine)
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        self.delay.reset();
        self.color.reset(seed);
        self.feedback_svf.reset();
        self.ducker.reset();
        self.diffuser.reset();
        self.mod_chain.reset(seed);
        self.telemetry.reset();
        self.dry_wet_smoother.reset(self.target_dry_wet);
        self.stereo_width_smoother.reset(self.target_stereo_width);
        self.output_trim_smoother.reset(self.target_output_trim);
        self.has_applied_plan = false;
    }

    pub fn apply_plan_and_params(
        &mut self,
        patch: &ModFxDspPatchSnapshot,
        plan: &ModFxCompiledRuntimePlan,
    ) {
        self.delay
            .configure(patch.interp_mode, &plan.taps, &patch.feedback);
        self.color.configure(
            &patch.color,
            plan.bbd_cutoff_hz,
            self.delay.primary_delay_ms(),
        );
        let mag_bins = self.feedback_svf.configure(&patch.feedback);
        self.telemetry.set_filter_mag_db(mag_bins);
        self.ducker.configure(&patch.ducking);
        self.diffuser.configure(
            patch.feedback.diffusion_amount,
            patch.feedback.diffusion_size_ms,
        );
        let sync_phase = !self.has_applied_plan;
        self.mod_chain
            .configure(&patch.mod_stages, &plan.lfo_plans, sync_phase);

        let mix = clamp_finite_f64(f64::from(patch.dry_wet_mix), 0.0, 1.0, 0.5);
        let width = clamp_finite_f64(f64::from(patch.stereo_width), 0.0, 2.0, 1.0);
        let trim_db = clamp_finite_f64(f64::from(patch.output_trim_db), -24.0, 24.0, 0.0);
        let trim_lin = db_to_linear_f64(trim_db);

        self.target_dry_wet = mix;
        self.target_stereo_width = width;
        self.target_output_trim = trim_lin;

        if !self.has_applied_plan {
            self.dry_wet_smoother.reset(mix);
            self.stereo_width_smoother.reset(width);
            self.output_trim_smoother.reset(trim_lin);
            self.feedback_svf.reset();
            self.diffuser.reset();
            self.has_applied_plan = true;
        } else {
            self.dry_wet_smoother.set_target(mix);
            self.stereo_width_smoother.set_target(width);
            self.output_trim_smoother.set_target(trim_lin);
        }
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        sidechain_l: Option<&[f32]>,
        sidechain_r: Option<&[f32]>,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<ModFxTelemetrySnapshot, ModFxDspError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(ModFxDspError::BufferLengthMismatch {
                in_l: in_l.len(),
                in_r: in_r.len(),
                out_l: out_l.len(),
                out_r: out_r.len(),
            });
        }

        if let Some(sl) = sidechain_l
            && sl.len() != len
        {
            return Err(ModFxDspError::SidechainLengthMismatch {
                expected: len,
                sidechain_l: sl.len(),
                sidechain_r: sidechain_r.map_or(0, <[f32]>::len),
            });
        }
        if let Some(sr) = sidechain_r
            && sr.len() != len
        {
            return Err(ModFxDspError::SidechainLengthMismatch {
                expected: len,
                sidechain_l: sidechain_l.map_or(0, <[f32]>::len),
                sidechain_r: sr.len(),
            });
        }

        let mut tap_abs = [0.0_f64; MODFX_DSP_MAX_TAPS];
        let use_ext_sc = self.ducker.use_external_sidechain();

        for i in 0..len {
            let dry_l = sanitize_f64(f64::from(in_l[i])).clamp(-16.0, 16.0);
            let dry_r = sanitize_f64(f64::from(in_r[i])).clamp(-16.0, 16.0);

            let (sc_l, sc_r) = if use_ext_sc {
                match (sidechain_l, sidechain_r) {
                    (Some(sl), Some(sr)) => (
                        sanitize_f64(f64::from(sl[i])).clamp(-16.0, 16.0),
                        sanitize_f64(f64::from(sr[i])).clamp(-16.0, 16.0),
                    ),
                    (Some(sl), None) => {
                        let v = sanitize_f64(f64::from(sl[i])).clamp(-16.0, 16.0);
                        (v, v)
                    }
                    (None, Some(sr)) => {
                        let v = sanitize_f64(f64::from(sr[i])).clamp(-16.0, 16.0);
                        (v, v)
                    }
                    (None, None) => (dry_l, dry_r),
                }
            } else {
                (dry_l, dry_r)
            };

            let mix = self.dry_wet_smoother.next();
            let width = self.stereo_width_smoother.next();
            let trim = self.output_trim_smoother.next();

            let (pre_l, pre_r) =
                self.mod_chain
                    .process_insertion(ModInsertionPoint::PreDelay, dry_l, dry_r);

            let (mut wet_l, mut wet_r) = if self.delay.any_tap_enabled() {
                let (mod_off_l, mod_off_r) = self.color.next_tape_delay_offset_samples();
                let (raw_wet_l, raw_wet_r, raw_fb_l, raw_fb_r) =
                    self.delay.read_all_taps(mod_off_l, mod_off_r, &mut tap_abs);

                let (col_wet_l, col_wet_r) = self.color.process_post_read(raw_wet_l, raw_wet_r);
                let (fb_mod_l, fb_mod_r) = self.mod_chain.process_insertion(
                    ModInsertionPoint::InFeedback,
                    raw_fb_l,
                    raw_fb_r,
                );
                let (fb_filt_l, fb_filt_r) = self.feedback_svf.process(fb_mod_l, fb_mod_r);
                let (fb_ret_l, fb_ret_r) = self.delay.apply_feedback_matrix(fb_filt_l, fb_filt_r);

                let (write_in_l, write_in_r) = if self.delay.is_ping_pong() {
                    (0.5 * (pre_l + pre_r) + fb_ret_l, fb_ret_r)
                } else {
                    (pre_l + fb_ret_l, pre_r + fb_ret_r)
                };

                let (col_wr_l, col_wr_r) = self.color.process_pre_write(write_in_l, write_in_r);
                self.delay.write_sample(col_wr_l, col_wr_r);
                (col_wet_l, col_wet_r)
            } else {
                tap_abs.fill(0.0);
                (pre_l, pre_r)
            };

            (wet_l, wet_r) =
                self.mod_chain
                    .process_insertion(ModInsertionPoint::PostDelay, wet_l, wet_r);

            (wet_l, wet_r) = self.diffuser.process(wet_l, wet_r);

            let (duck_gain, duck_gr_db) = self.ducker.process(sc_l, sc_r);
            wet_l = sanitize_f64(wet_l * duck_gain);
            wet_r = sanitize_f64(wet_r * duck_gain);

            let mid = 0.5 * (wet_l + wet_r);
            let side = 0.5 * (wet_l - wet_r) * width;
            wet_l = sanitize_f64(mid + side);
            wet_r = sanitize_f64(mid - side);

            let final_l = sanitize_f64(((1.0 - mix) * dry_l + mix * wet_l) * trim);
            let final_r = sanitize_f64(((1.0 - mix) * dry_r + mix * wet_r) * trim);

            out_l[i] = sanitize_f32(final_l as f32);
            out_r[i] = sanitize_f32(final_r as f32);

            let lfo_phases = self.mod_chain.lfo_phases_norm();
            self.telemetry.observe_sample(
                (dry_l, dry_r),
                (wet_l, wet_r),
                duck_gr_db,
                &tap_abs,
                lfo_phases,
            );
        }

        Ok(self.telemetry.snapshot())
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        sidechain_l: Option<&[f32]>,
        sidechain_r: Option<&[f32]>,
    ) -> Result<(Vec<f32>, Vec<f32>, ModFxTelemetrySnapshot), ModFxDspError> {
        let len = in_l.len();
        if in_r.len() != len {
            return Err(ModFxDspError::BufferLengthMismatch {
                in_l: in_l.len(),
                in_r: in_r.len(),
                out_l: len,
                out_r: len,
            });
        }
        if let Some(sl) = sidechain_l
            && sl.len() != len
        {
            return Err(ModFxDspError::SidechainLengthMismatch {
                expected: len,
                sidechain_l: sl.len(),
                sidechain_r: sidechain_r.map_or(0, <[f32]>::len),
            });
        }
        if let Some(sr) = sidechain_r
            && sr.len() != len
        {
            return Err(ModFxDspError::SidechainLengthMismatch {
                expected: len,
                sidechain_l: sidechain_l.map_or(0, <[f32]>::len),
                sidechain_r: sr.len(),
            });
        }

        let mut out_l = vec![0.0_f32; len];
        let mut out_r = vec![0.0_f32; len];
        let mut pos = 0_usize;
        let mut last_snap = self.telemetry.snapshot();

        while pos < len {
            let end = (pos + BLOCK_FRAMES).min(len);
            let sc_l_slice = sidechain_l.map(|s| &s[pos..end]);
            let sc_r_slice = sidechain_r.map(|s| &s[pos..end]);
            last_snap = self.process_block(
                &in_l[pos..end],
                &in_r[pos..end],
                sc_l_slice,
                sc_r_slice,
                &mut out_l[pos..end],
                &mut out_r[pos..end],
            )?;
            pos = end;
        }

        Ok((out_l, out_r, last_snap))
    }

    pub fn telemetry_snapshot(&self) -> ModFxTelemetrySnapshot {
        self.telemetry.snapshot()
    }
}
