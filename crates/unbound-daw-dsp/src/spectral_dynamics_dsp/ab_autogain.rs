use std::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::params::{EqFilterShape, SPECDYN_FFT_SIZE};
use super::tpt_svf_dyn_eq::{TptSvfCoeffs, TptSvfState, compute_tpt_svf_coeffs};

const AUTO_GAIN_MIN_DB: f64 = -12.0;
const AUTO_GAIN_MAX_DB: f64 = 12.0;

#[derive(Debug, Clone)]
struct KWeightStereoFilter {
    shelf_coeffs: TptSvfCoeffs,
    hpf_coeffs: TptSvfCoeffs,
    shelf_l: TptSvfState,
    shelf_r: TptSvfState,
    hpf_l: TptSvfState,
    hpf_r: TptSvfState,
}

impl KWeightStereoFilter {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            shelf_coeffs: compute_tpt_svf_coeffs(
                EqFilterShape::HighShelf,
                1681.974,
                0.707_175,
                4.0,
                sample_rate_hz,
            ),
            hpf_coeffs: compute_tpt_svf_coeffs(
                EqFilterShape::LowCut,
                38.135,
                0.500_327,
                0.0,
                sample_rate_hz,
            ),
            shelf_l: TptSvfState::default(),
            shelf_r: TptSvfState::default(),
            hpf_l: TptSvfState::default(),
            hpf_r: TptSvfState::default(),
        }
    }

    fn reset(&mut self) {
        self.shelf_l.reset();
        self.shelf_r.reset();
        self.hpf_l.reset();
        self.hpf_r.reset();
    }

    #[inline]
    fn process_power(&mut self, l: f64, r: f64) -> f64 {
        let sl = self.shelf_l.process(l, &self.shelf_coeffs);
        let sr = self.shelf_r.process(r, &self.shelf_coeffs);
        let hl = self.hpf_l.process(sl, &self.hpf_coeffs);
        let hr = self.hpf_r.process(sr, &self.hpf_coeffs);
        0.5 * (hl * hl + hr * hr)
    }
}

#[derive(Debug, Clone)]
pub struct AbCrossfadeState {
    fade_samples: usize,
    active_b: bool,
    target_b: bool,
    fade_pos: usize,
}

impl AbCrossfadeState {
    pub fn new(sample_rate_hz: f64) -> Self {
        let fade_samples = (0.015 * sample_rate_hz).round().max(1.0) as usize;
        Self {
            fade_samples,
            active_b: false,
            target_b: false,
            fade_pos: fade_samples,
        }
    }

    pub fn reset(&mut self, use_slot_b: bool) {
        self.active_b = use_slot_b;
        self.target_b = use_slot_b;
        self.fade_pos = self.fade_samples;
    }

    pub fn set_target_slot(&mut self, use_slot_b: bool) {
        if use_slot_b != self.target_b {
            self.active_b = self.target_b;
            self.target_b = use_slot_b;
            self.fade_pos = 0;
        }
    }

    pub fn target_is_b(&self) -> bool {
        self.target_b
    }

    #[inline]
    pub fn blend(&mut self, a_l: f64, a_r: f64, b_l: f64, b_r: f64) -> (f64, f64) {
        if self.fade_pos >= self.fade_samples {
            self.active_b = self.target_b;
            return if self.target_b {
                (b_l, b_r)
            } else {
                (a_l, a_r)
            };
        }

        let phase = (self.fade_pos as f64) / (self.fade_samples as f64);
        self.fade_pos += 1;
        let w_new = (0.5 * (1.0 - (PI * phase).cos())).max(0.0).sqrt();
        let w_old = (0.5 * (1.0 + (PI * phase).cos())).max(0.0).sqrt();

        let (old_l, old_r, new_l, new_r) = if self.target_b {
            (a_l, a_r, b_l, b_r)
        } else {
            (b_l, b_r, a_l, a_r)
        };
        (old_l * w_old + new_l * w_new, old_r * w_old + new_r * w_new)
    }
}

#[derive(Debug, Clone)]
pub struct AutoGainMatchController {
    rms_alpha: f64,
    gain_alpha: f64,
    dry_delay_l: Box<[f64; SPECDYN_FFT_SIZE]>,
    dry_delay_r: Box<[f64; SPECDYN_FFT_SIZE]>,
    delay_pos: usize,
    kw_in: KWeightStereoFilter,
    kw_out: KWeightStereoFilter,
    in_power: f64,
    out_power: f64,
    comp_db: f64,
}

impl AutoGainMatchController {
    pub fn new(sample_rate_hz: f64) -> Self {
        let samples_300ms = (0.300 * sample_rate_hz).max(1.0);
        let alpha = (1.0 - (-1.0 / samples_300ms).exp()).clamp(1e-6, 1.0);
        Self {
            rms_alpha: alpha,
            gain_alpha: alpha,
            dry_delay_l: Box::new([0.0; SPECDYN_FFT_SIZE]),
            dry_delay_r: Box::new([0.0; SPECDYN_FFT_SIZE]),
            delay_pos: 0,
            kw_in: KWeightStereoFilter::new(sample_rate_hz),
            kw_out: KWeightStereoFilter::new(sample_rate_hz),
            in_power: 0.0,
            out_power: 0.0,
            comp_db: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.dry_delay_l.fill(0.0);
        self.dry_delay_r.fill(0.0);
        self.delay_pos = 0;
        self.kw_in.reset();
        self.kw_out.reset();
        self.in_power = 0.0;
        self.out_power = 0.0;
        self.comp_db = 0.0;
    }

    pub fn current_comp_db(&self) -> f32 {
        self.comp_db as f32
    }

    #[inline]
    pub fn push_dry_and_apply(
        &mut self,
        dry_l: f64,
        dry_r: f64,
        wet_l: f64,
        wet_r: f64,
        enabled: bool,
    ) -> (f64, f64) {
        let aligned_dry_l = self.dry_delay_l[self.delay_pos];
        let aligned_dry_r = self.dry_delay_r[self.delay_pos];
        self.dry_delay_l[self.delay_pos] = dry_l;
        self.dry_delay_r[self.delay_pos] = dry_r;
        self.delay_pos = (self.delay_pos + 1) & (SPECDYN_FFT_SIZE - 1);

        let p_in = self.kw_in.process_power(aligned_dry_l, aligned_dry_r);
        let p_out = self.kw_out.process_power(wet_l, wet_r);

        self.in_power = flush_denormal(self.in_power + self.rms_alpha * (p_in - self.in_power));
        self.out_power = flush_denormal(self.out_power + self.rms_alpha * (p_out - self.out_power));

        let target_db = if enabled && self.in_power > 1e-8 && self.out_power > 1e-8 {
            (10.0 * (self.in_power / self.out_power).log10())
                .clamp(AUTO_GAIN_MIN_DB, AUTO_GAIN_MAX_DB)
        } else {
            0.0
        };

        self.comp_db = flush_denormal(self.comp_db + self.gain_alpha * (target_db - self.comp_db));

        if !enabled && self.comp_db.abs() < 1e-9 {
            return (wet_l, wet_r);
        }

        let gain = 10.0_f64.powf(self.comp_db / 20.0);
        (wet_l * gain, wet_r * gain)
    }
}
