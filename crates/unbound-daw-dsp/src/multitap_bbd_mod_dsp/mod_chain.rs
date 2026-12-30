use std::f64::consts::{PI, TAU};

use crate::{DeterministicRng, RenderSeed};

use super::plan_dto::{
    LfoWaveform, MODFX_DSP_MOD_STAGES, ModEffectKind, ModInsertionPoint, ModStageSnapshot,
    PlannedModLfoPhase, clamp_finite_f64, sanitize_f64,
};

const MAX_PHASER_STAGES: usize = 12;
const CHORUS_MAX_DELAY_MS: f64 = 32.0;
const FLANGER_MAX_DELAY_MS: f64 = 24.0;

#[inline]
fn eval_lfo(waveform: LfoWaveform, phase_norm: f64, drift: f64) -> f64 {
    let p = phase_norm - phase_norm.floor();
    match waveform {
        LfoWaveform::Sine => (TAU * p).sin(),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        LfoWaveform::SineExp => {
            let s = 0.5 + 0.5 * (TAU * p).sin();
            2.0 * (s * s) - 1.0
        }
        LfoWaveform::RandomDrift => drift.clamp(-1.0, 1.0),
    }
}

#[inline]
fn read_lagrange_ring(buf: &[f64], mask: usize, write_pos: usize, delay: f64) -> f64 {
    let max_d = (mask.saturating_sub(4)) as f64;
    let d_clamped = delay.clamp(1.0, max_d.max(1.0));
    let i = d_clamped.floor() as usize;
    let d = d_clamped - (i as f64);

    let xm1 = buf[write_pos.wrapping_sub(i.saturating_sub(1)) & mask];
    let x0 = buf[write_pos.wrapping_sub(i) & mask];
    let x1 = buf[write_pos.wrapping_sub(i + 1) & mask];
    let x2 = buf[write_pos.wrapping_sub(i + 2) & mask];

    let dm1 = d - 1.0;
    let dm2 = d - 2.0;
    let dp1 = d + 1.0;

    let c_m1 = -d * dm1 * dm2 * (1.0 / 6.0);
    let c_0 = dp1 * dm1 * dm2 * 0.5;
    let c_1 = -dp1 * d * dm2 * 0.5;
    let c_2 = dp1 * d * dm1 * (1.0 / 6.0);

    sanitize_f64(c_m1 * xm1 + c_0 * x0 + c_1 * x1 + c_2 * x2)
}

pub(crate) struct ModStageProcessor {
    sample_rate: f64,
    enabled: bool,
    kind: ModEffectKind,
    insertion: ModInsertionPoint,
    waveform: LfoWaveform,
    phase_l: f64,
    phase_r: f64,
    phase_inc: f64,
    depth: f64,
    feedback: f64,
    phaser_stages: usize,
    dimension_cross_mix: f64,
    thru_zero_flange: bool,
    mix: f64,
    rng: DeterministicRng,
    drift_l: f64,
    drift_r: f64,
    drift_alpha: f64,
    ap_x_l: [f64; MAX_PHASER_STAGES],
    ap_y_l: [f64; MAX_PHASER_STAGES],
    ap_x_r: [f64; MAX_PHASER_STAGES],
    ap_y_r: [f64; MAX_PHASER_STAGES],
    phaser_fb_l: f64,
    phaser_fb_r: f64,
    chorus_buf_l: Vec<f64>,
    chorus_buf_r: Vec<f64>,
    chorus_mask: usize,
    chorus_write: usize,
    chorus_lp_l: f64,
    chorus_lp_r: f64,
    chorus_lp_alpha: f64,
    flanger_buf_l: Vec<f64>,
    flanger_buf_r: Vec<f64>,
    flanger_mask: usize,
    flanger_write: usize,
    flanger_fb_l: f64,
    flanger_fb_r: f64,
    dc_x_l: f64,
    dc_y_l: f64,
    dc_x_r: f64,
    dc_y_r: f64,
}

impl ModStageProcessor {
    pub(crate) fn new(sample_rate: f64, seed: RenderSeed, slot_idx: usize) -> Self {
        let sr = sample_rate.max(1.0);
        let chorus_cap = (((CHORUS_MAX_DELAY_MS * 0.001 * sr).ceil() as usize) + 32)
            .max(64)
            .next_power_of_two();
        let flanger_cap = (((FLANGER_MAX_DELAY_MS * 0.001 * sr).ceil() as usize) + 32)
            .max(64)
            .next_power_of_two();
        let drift_alpha = (1.0 - (-TAU * 1.5 / sr).exp()).clamp(1e-5, 1.0);
        let chorus_lp_alpha = (1.0 - (-TAU * 6500.0 / sr).exp()).clamp(1e-4, 1.0);

        Self {
            sample_rate: sr,
            enabled: false,
            kind: ModEffectKind::Bypass,
            insertion: ModInsertionPoint::PostDelay,
            waveform: LfoWaveform::Sine,
            phase_l: 0.0,
            phase_r: 0.25,
            phase_inc: 0.5 / sr,
            depth: 0.5,
            feedback: 0.0,
            phaser_stages: 4,
            dimension_cross_mix: 0.65,
            thru_zero_flange: false,
            mix: 0.5,
            rng: DeterministicRng::derive(seed, 0xA0D0_0001 + (slot_idx as u64)),
            drift_l: 0.0,
            drift_r: 0.0,
            drift_alpha,
            ap_x_l: [0.0; MAX_PHASER_STAGES],
            ap_y_l: [0.0; MAX_PHASER_STAGES],
            ap_x_r: [0.0; MAX_PHASER_STAGES],
            ap_y_r: [0.0; MAX_PHASER_STAGES],
            phaser_fb_l: 0.0,
            phaser_fb_r: 0.0,
            chorus_buf_l: vec![0.0; chorus_cap],
            chorus_buf_r: vec![0.0; chorus_cap],
            chorus_mask: chorus_cap - 1,
            chorus_write: 0,
            chorus_lp_l: 0.0,
            chorus_lp_r: 0.0,
            chorus_lp_alpha,
            flanger_buf_l: vec![0.0; flanger_cap],
            flanger_buf_r: vec![0.0; flanger_cap],
            flanger_mask: flanger_cap - 1,
            flanger_write: 0,
            flanger_fb_l: 0.0,
            flanger_fb_r: 0.0,
            dc_x_l: 0.0,
            dc_y_l: 0.0,
            dc_x_r: 0.0,
            dc_y_r: 0.0,
        }
    }

    pub(crate) fn reset(&mut self, seed: RenderSeed, slot_idx: usize) {
        self.phase_l = 0.0;
        self.phase_r = 0.25;
        self.rng = DeterministicRng::derive(seed, 0xA0D0_0001 + (slot_idx as u64));
        self.drift_l = 0.0;
        self.drift_r = 0.0;
        self.ap_x_l.fill(0.0);
        self.ap_y_l.fill(0.0);
        self.ap_x_r.fill(0.0);
        self.ap_y_r.fill(0.0);
        self.phaser_fb_l = 0.0;
        self.phaser_fb_r = 0.0;
        self.chorus_buf_l.fill(0.0);
        self.chorus_buf_r.fill(0.0);
        self.chorus_write = 0;
        self.chorus_lp_l = 0.0;
        self.chorus_lp_r = 0.0;
        self.flanger_buf_l.fill(0.0);
        self.flanger_buf_r.fill(0.0);
        self.flanger_write = 0;
        self.flanger_fb_l = 0.0;
        self.flanger_fb_r = 0.0;
        self.dc_x_l = 0.0;
        self.dc_y_l = 0.0;
        self.dc_x_r = 0.0;
        self.dc_y_r = 0.0;
    }

    pub(crate) fn configure(
        &mut self,
        spec: &ModStageSnapshot,
        lfo_plan: &PlannedModLfoPhase,
        sync_phase: bool,
    ) {
        self.enabled = spec.enabled && !matches!(spec.kind, ModEffectKind::Bypass);
        self.kind = spec.kind;
        self.insertion = spec.insertion;
        self.waveform = spec.lfo_waveform;
        self.depth = clamp_finite_f64(f64::from(spec.depth), 0.0, 1.0, 0.5);
        self.feedback = clamp_finite_f64(f64::from(spec.feedback), -0.92, 0.92, 0.0);
        self.dimension_cross_mix =
            clamp_finite_f64(f64::from(spec.dimension_cross_mix), 0.0, 1.0, 0.65);
        self.thru_zero_flange = spec.thru_zero_flange;
        self.mix = clamp_finite_f64(f64::from(spec.mix), 0.0, 1.0, 0.5);

        let raw_stages = usize::from(spec.phaser_stages).clamp(4, MAX_PHASER_STAGES);
        self.phaser_stages = (raw_stages & !1).clamp(4, MAX_PHASER_STAGES);

        let rate_hz = if lfo_plan.rate_hz.is_finite() && lfo_plan.rate_hz >= 0.0 {
            lfo_plan.rate_hz.clamp(0.0, 20.0)
        } else {
            clamp_finite_f64(f64::from(spec.rate_hz), 0.0, 20.0, 0.5)
        };
        self.phase_inc = if lfo_plan.phase_inc_per_sample.is_finite()
            && lfo_plan.phase_inc_per_sample >= 0.0
            && lfo_plan.phase_inc_per_sample < 0.25
        {
            lfo_plan.phase_inc_per_sample
        } else {
            rate_hz / self.sample_rate
        };

        if sync_phase {
            let init_l = clamp_finite_f64(lfo_plan.initial_phase_l_norm, 0.0, 1.0, 0.0);
            let stereo_offset =
                clamp_finite_f64(f64::from(spec.stereo_phase_deg), 0.0, 180.0, 90.0) / 360.0;
            let init_r = if lfo_plan.initial_phase_r_norm.is_finite() {
                lfo_plan.initial_phase_r_norm - lfo_plan.initial_phase_r_norm.floor()
            } else {
                let sum = init_l + stereo_offset;
                sum - sum.floor()
            };
            self.phase_l = init_l - init_l.floor();
            self.phase_r = init_r - init_r.floor();
        }
    }

    pub(crate) const fn matches_insertion(&self, point: ModInsertionPoint) -> bool {
        self.enabled
            && matches!(
                (self.insertion, point),
                (ModInsertionPoint::PreDelay, ModInsertionPoint::PreDelay)
                    | (ModInsertionPoint::InFeedback, ModInsertionPoint::InFeedback)
                    | (ModInsertionPoint::PostDelay, ModInsertionPoint::PostDelay)
            )
    }

    pub(crate) fn current_lfo_phase_norm(&self) -> f32 {
        self.phase_l as f32
    }

    #[inline]
    fn step_lfo(&mut self) -> (f64, f64) {
        if matches!(self.waveform, LfoWaveform::RandomDrift) {
            let wl = self.rng.next_f64_bipolar();
            let wr = self.rng.next_f64_bipolar();
            self.drift_l = sanitize_f64(self.drift_l + self.drift_alpha * (wl - self.drift_l));
            self.drift_r = sanitize_f64(self.drift_r + self.drift_alpha * (wr - self.drift_r));
        }
        let lfo_l = eval_lfo(self.waveform, self.phase_l, self.drift_l);
        let lfo_r = eval_lfo(self.waveform, self.phase_r, self.drift_r);
        self.phase_l += self.phase_inc;
        if self.phase_l >= 1.0 {
            self.phase_l -= self.phase_l.floor();
        }
        self.phase_r += self.phase_inc;
        if self.phase_r >= 1.0 {
            self.phase_r -= self.phase_r.floor();
        }
        (lfo_l, lfo_r)
    }

    #[inline]
    pub(crate) fn process(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        if !self.enabled {
            return (in_l, in_r);
        }
        match self.kind {
            ModEffectKind::Bypass => (in_l, in_r),
            ModEffectKind::PhaserAllpass => self.process_phaser(in_l, in_r),
            ModEffectKind::BbdChorusDimension => self.process_dimension_chorus(in_l, in_r),
            ModEffectKind::StereoFlanger => self.process_flanger(in_l, in_r),
        }
    }

    #[inline]
    fn process_phaser(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let (lfo_l, lfo_r) = self.step_lfo();
        let center_hz = 1500.0_f64;
        let max_octaves = 2.0 * self.depth;
        let nyq_lim = self.sample_rate * 0.42;

        let fp_l =
            (center_hz * 2.0_f64.powf(lfo_l * max_octaves)).clamp(100.0, nyq_lim.min(6000.0));
        let fp_r =
            (center_hz * 2.0_f64.powf(lfo_r * max_octaves)).clamp(100.0, nyq_lim.min(6000.0));

        let tl = (PI * fp_l / self.sample_rate).tan();
        let tr = (PI * fp_r / self.sample_rate).tan();
        let al = (1.0 - tl) / (1.0 + tl);
        let ar = (1.0 - tr) / (1.0 + tr);

        let mut xl = sanitize_f64(in_l + self.phaser_fb_l * self.feedback);
        let mut xr = sanitize_f64(in_r + self.phaser_fb_r * self.feedback);

        for s in 0..self.phaser_stages {
            let yl = sanitize_f64(al * (xl - self.ap_y_l[s]) + self.ap_x_l[s]);
            self.ap_x_l[s] = xl;
            self.ap_y_l[s] = yl;
            xl = yl;

            let yr = sanitize_f64(ar * (xr - self.ap_y_r[s]) + self.ap_x_r[s]);
            self.ap_x_r[s] = xr;
            self.ap_y_r[s] = yr;
            xr = yr;
        }

        self.phaser_fb_l = xl.clamp(-4.0, 4.0);
        self.phaser_fb_r = xr.clamp(-4.0, 4.0);

        let out_l = (1.0 - self.mix) * in_l + self.mix * xl;
        let out_r = (1.0 - self.mix) * in_r + self.mix * xr;
        (sanitize_f64(out_l), sanitize_f64(out_r))
    }

    #[inline]
    fn process_dimension_chorus(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let p0 = self.phase_l;
        let _ = self.step_lfo();

        let l0 = eval_lfo(self.waveform, p0, self.drift_l);
        let l1 = eval_lfo(self.waveform, p0 + 0.25, self.drift_r);
        let l2 = eval_lfo(self.waveform, p0 + 0.50, -self.drift_l);
        let l3 = eval_lfo(self.waveform, p0 + 0.75, -self.drift_r);

        let base_ms = [6.0, 9.5, 13.0, 16.5];
        let swing_ms = 4.2 * self.depth;
        let sr_ms = self.sample_rate * 0.001;

        let d0 = (base_ms[0] + swing_ms * l0).clamp(2.0, 26.0) * sr_ms;
        let d1 = (base_ms[1] + swing_ms * l1).clamp(2.0, 26.0) * sr_ms;
        let d2 = (base_ms[2] + swing_ms * l2).clamp(2.0, 26.0) * sr_ms;
        let d3 = (base_ms[3] + swing_ms * l3).clamp(2.0, 26.0) * sr_ms;

        let v0 = read_lagrange_ring(&self.chorus_buf_l, self.chorus_mask, self.chorus_write, d0);
        let v1 = read_lagrange_ring(&self.chorus_buf_r, self.chorus_mask, self.chorus_write, d1);
        let v2 = read_lagrange_ring(&self.chorus_buf_l, self.chorus_mask, self.chorus_write, d2);
        let v3 = read_lagrange_ring(&self.chorus_buf_r, self.chorus_mask, self.chorus_write, d3);

        self.chorus_buf_l[self.chorus_write] = sanitize_f64(in_l);
        self.chorus_buf_r[self.chorus_write] = sanitize_f64(in_r);
        self.chorus_write = (self.chorus_write + 1) & self.chorus_mask;

        let cross = self.dimension_cross_mix;
        let raw_wet_l = 0.5 * (v0 + v2) - cross * 0.5 * (v1 - v3);
        let raw_wet_r = 0.5 * (v1 + v3) - cross * 0.5 * (v0 - v2);

        self.chorus_lp_l =
            sanitize_f64(self.chorus_lp_l + self.chorus_lp_alpha * (raw_wet_l - self.chorus_lp_l));
        self.chorus_lp_r =
            sanitize_f64(self.chorus_lp_r + self.chorus_lp_alpha * (raw_wet_r - self.chorus_lp_r));

        let out_l = (1.0 - self.mix) * in_l + self.mix * self.chorus_lp_l;
        let out_r = (1.0 - self.mix) * in_r + self.mix * self.chorus_lp_r;
        (sanitize_f64(out_l), sanitize_f64(out_r))
    }

    #[inline]
    fn process_flanger(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let (lfo_l, lfo_r) = self.step_lfo();
        let sr_ms = self.sample_rate * 0.001;

        let (wet_l, wet_r, fb_sig_l, fb_sig_r) = if self.thru_zero_flange {
            let ref_ms = 5.0;
            let ref_samples = ref_ms * sr_ms;
            let mod_l_samples = (ref_ms + 3.5 * self.depth * lfo_l).clamp(0.15, 12.0) * sr_ms;
            let mod_r_samples = (ref_ms + 3.5 * self.depth * lfo_r).clamp(0.15, 12.0) * sr_ms;

            let ref_l = read_lagrange_ring(
                &self.flanger_buf_l,
                self.flanger_mask,
                self.flanger_write,
                ref_samples,
            );
            let ref_r = read_lagrange_ring(
                &self.flanger_buf_r,
                self.flanger_mask,
                self.flanger_write,
                ref_samples,
            );
            let del_l = read_lagrange_ring(
                &self.flanger_buf_l,
                self.flanger_mask,
                self.flanger_write,
                mod_l_samples,
            );
            let del_r = read_lagrange_ring(
                &self.flanger_buf_r,
                self.flanger_mask,
                self.flanger_write,
                mod_r_samples,
            );

            let comb_l = 0.5 * (ref_l - del_l);
            let comb_r = 0.5 * (ref_r - del_r);
            (comb_l, comb_r, del_l, del_r)
        } else {
            let d_l = (0.2 + 5.8 * self.depth * (0.5 + 0.5 * lfo_l)).clamp(0.1, 12.0) * sr_ms;
            let d_r = (0.2 + 5.8 * self.depth * (0.5 + 0.5 * lfo_r)).clamp(0.1, 12.0) * sr_ms;
            let del_l = read_lagrange_ring(
                &self.flanger_buf_l,
                self.flanger_mask,
                self.flanger_write,
                d_l,
            );
            let del_r = read_lagrange_ring(
                &self.flanger_buf_r,
                self.flanger_mask,
                self.flanger_write,
                d_r,
            );
            (del_l, del_r, del_l, del_r)
        };

        let wr_l = (in_l + self.flanger_fb_l * self.feedback).clamp(-4.0, 4.0);
        let wr_r = (in_r + self.flanger_fb_r * self.feedback).clamp(-4.0, 4.0);
        self.flanger_buf_l[self.flanger_write] = sanitize_f64(wr_l);
        self.flanger_buf_r[self.flanger_write] = sanitize_f64(wr_r);
        self.flanger_write = (self.flanger_write + 1) & self.flanger_mask;

        self.flanger_fb_l = sanitize_f64(fb_sig_l);
        self.flanger_fb_r = sanitize_f64(fb_sig_r);

        let mixed_l = if self.thru_zero_flange {
            (1.0 - self.mix) * in_l + self.mix * wet_l
        } else {
            (1.0 - self.mix) * in_l + self.mix * (0.5 * (in_l + wet_l))
        };
        let mixed_r = if self.thru_zero_flange {
            (1.0 - self.mix) * in_r + self.mix * wet_r
        } else {
            (1.0 - self.mix) * in_r + self.mix * (0.5 * (in_r + wet_r))
        };

        let dc_l = sanitize_f64(mixed_l - self.dc_x_l + 0.995 * self.dc_y_l);
        self.dc_x_l = mixed_l;
        self.dc_y_l = dc_l;

        let dc_r = sanitize_f64(mixed_r - self.dc_x_r + 0.995 * self.dc_y_r);
        self.dc_x_r = mixed_r;
        self.dc_y_r = dc_r;

        (dc_l, dc_r)
    }
}

pub(crate) struct DualStageModChain {
    stages: [ModStageProcessor; MODFX_DSP_MOD_STAGES],
}

impl DualStageModChain {
    pub(crate) fn new(sample_rate: f64, seed: RenderSeed) -> Self {
        Self {
            stages: [
                ModStageProcessor::new(sample_rate, seed, 0),
                ModStageProcessor::new(sample_rate, seed, 1),
            ],
        }
    }

    pub(crate) fn reset(&mut self, seed: RenderSeed) {
        self.stages[0].reset(seed, 0);
        self.stages[1].reset(seed, 1);
    }

    pub(crate) fn configure(
        &mut self,
        specs: &[ModStageSnapshot; MODFX_DSP_MOD_STAGES],
        lfo_plans: &[PlannedModLfoPhase; MODFX_DSP_MOD_STAGES],
        sync_phase: bool,
    ) {
        self.stages[0].configure(&specs[0], &lfo_plans[0], sync_phase);
        self.stages[1].configure(&specs[1], &lfo_plans[1], sync_phase);
    }

    #[inline]
    pub(crate) fn process_insertion(
        &mut self,
        point: ModInsertionPoint,
        in_l: f64,
        in_r: f64,
    ) -> (f64, f64) {
        let mut l = in_l;
        let mut r = in_r;
        if self.stages[0].matches_insertion(point) {
            (l, r) = self.stages[0].process(l, r);
        }
        if self.stages[1].matches_insertion(point) {
            (l, r) = self.stages[1].process(l, r);
        }
        (l, r)
    }

    #[inline]
    pub(crate) fn lfo_phases_norm(&self) -> [f32; 2] {
        [
            self.stages[0].current_lfo_phase_norm(),
            self.stages[1].current_lfo_phase_norm(),
        ]
    }
}
