use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use crate::smoother::flush_denormal;

use super::{DspPickupSwitch, ElectricPianoRtParams};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DC_BLOCKER_CUTOFF_HZ: f64 = 12.0;
const BARK_SMOOTH_SECONDS: f64 = 0.020;
const BARK_SCALE: f64 = 4.0;
const LOW_CUT_HZ: f64 = 180.0;
const MID_SCOOP_HZ: f64 = 750.0;
const MID_SCOOP_Q: f64 = 1.2;
const MID_SCOOP_GAIN_DB: f64 = -6.0;
const BRIGHT_BOOST_HZ: f64 = 2_600.0;
const BRIGHT_BOOST_GAIN_DB: f64 = 5.0;

fn sanitize_sample_rate(sample_rate_hz: f64) -> f64 {
    if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    } else {
        DEFAULT_SAMPLE_RATE_HZ
    }
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

fn dipole_flux(position: f64, d_sq: f64) -> f64 {
    let denom = (position * position + d_sq).powf(1.5);
    if denom.is_finite() && denom > 1.0e-12 {
        position / denom
    } else {
        0.0
    }
}

fn apply_dipole_nonlinearity(
    input: f64,
    x0: f64,
    d_sq: f64,
    norm_slope: f64,
    base_flux: f64,
) -> f64 {
    let raw = dipole_flux(input + x0, d_sq) - base_flux;
    finite_or_zero(raw / norm_slope)
}

pub(crate) struct PickupNonlinearityStage {
    dc_coeff: f64,
    dc_prev_in_l: f64,
    dc_prev_in_r: f64,
    dc_prev_out_l: f64,
    dc_prev_out_r: f64,
    bark_smooth: f64,
    bark_alpha: f64,
}

impl PickupNonlinearityStage {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let dc_coeff = (-TAU * DC_BLOCKER_CUTOFF_HZ / sr).exp().clamp(0.9, 0.9999);
        let bark_alpha = (1.0 - (-1.0 / (BARK_SMOOTH_SECONDS * sr)).exp()).clamp(0.0, 1.0);
        Self {
            dc_coeff,
            dc_prev_in_l: 0.0,
            dc_prev_in_r: 0.0,
            dc_prev_out_l: 0.0,
            dc_prev_out_r: 0.0,
            bark_smooth: 0.0,
            bark_alpha,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.dc_prev_in_l = 0.0;
        self.dc_prev_in_r = 0.0;
        self.dc_prev_out_l = 0.0;
        self.dc_prev_out_r = 0.0;
        self.bark_smooth = 0.0;
    }

    pub(crate) fn process_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        params: &ElectricPianoRtParams,
    ) -> (f64, f64) {
        let clean_l = finite_or_zero(in_l);
        let clean_r = finite_or_zero(in_r);

        let x0 = finite_or_zero(
            f64::from(params.horizontal_offset) * 0.32 + f64::from(params.pickup_bias) * 0.18,
        );
        let d = finite_or_zero(f64::from(params.vertical_distance)).clamp(0.1, 1.0);
        let d_eff = 0.58 + 0.72 * d;
        let d_sq = d_eff * d_eff;
        let x0_sq = x0 * x0;
        let s0_denom = (x0_sq + d_sq).powf(2.5);
        let s0 = if s0_denom.is_finite() && s0_denom > 1.0e-12 {
            (d_sq - 2.0 * x0_sq) / s0_denom
        } else {
            1.0
        };
        let norm_mag = if s0.is_finite() {
            s0.abs().max(0.25)
        } else {
            1.0
        };
        let norm_slope = if s0 < 0.0 { -norm_mag } else { norm_mag };
        let base_flux = dipole_flux(x0, d_sq);

        let drive_limit = 0.62 * d_eff;
        let y_l = drive_limit * ((clean_l * 0.48) / drive_limit).tanh();
        let y_r = drive_limit * ((clean_r * 0.48) / drive_limit).tanh();

        let nl_l = apply_dipole_nonlinearity(y_l, x0, d_sq, norm_slope, base_flux) / 0.48;
        let nl_r = apply_dipole_nonlinearity(y_r, x0, d_sq, norm_slope, base_flux) / 0.48;

        let inst_bark =
            (0.5 * ((nl_l - clean_l).abs() + (nl_r - clean_r).abs()) * BARK_SCALE).clamp(0.0, 1.0);
        self.bark_smooth =
            flush_denormal(self.bark_smooth + self.bark_alpha * (inst_bark - self.bark_smooth))
                .clamp(0.0, 1.0);

        let out_l = finite_or_zero(nl_l - self.dc_prev_in_l + self.dc_coeff * self.dc_prev_out_l);
        let out_r = finite_or_zero(nl_r - self.dc_prev_in_r + self.dc_coeff * self.dc_prev_out_r);

        self.dc_prev_in_l = nl_l;
        self.dc_prev_in_r = nl_r;
        self.dc_prev_out_l = out_l;
        self.dc_prev_out_r = out_r;

        (out_l, out_r)
    }

    pub(crate) fn bark_intensity(&self) -> f32 {
        let v = self.bark_smooth.clamp(0.0, 1.0) as f32;
        if v.is_finite() && !v.is_subnormal() {
            v
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy)]
struct SvfCoeffs {
    a1: f64,
    a2: f64,
    a3: f64,
    m0: f64,
    m1: f64,
    m2: f64,
}

impl SvfCoeffs {
    fn low_cut(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let fc = cutoff_hz.clamp(20.0, 0.45 * sample_rate_hz);
        let g = (PI * fc / sample_rate_hz).tan();
        let k = 1.0 / FRAC_1_SQRT_2;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self {
            a1,
            a2,
            a3,
            m0: 1.0,
            m1: -k,
            m2: -1.0,
        }
    }

    fn mid_scoop(sample_rate_hz: f64, cutoff_hz: f64, q: f64, gain_db: f64) -> Self {
        let fc = cutoff_hz.clamp(20.0, 0.45 * sample_rate_hz);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let g = (PI * fc / sample_rate_hz).tan();
        let k = 1.0 / (q * a);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self {
            a1,
            a2,
            a3,
            m0: 1.0,
            m1: k * (a * a - 1.0),
            m2: 0.0,
        }
    }

    fn high_shelf(sample_rate_hz: f64, cutoff_hz: f64, gain_db: f64) -> Self {
        let fc = cutoff_hz.clamp(20.0, 0.45 * sample_rate_hz);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let g = (PI * fc / sample_rate_hz).tan() * a.sqrt();
        let k = 1.0 / FRAC_1_SQRT_2;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let a_sq = a * a;
        Self {
            a1,
            a2,
            a3,
            m0: a_sq,
            m1: k * (1.0 - a) * a,
            m2: 1.0 - a_sq,
        }
    }
}

pub(crate) struct PickupSwitchFilter {
    low_cut: SvfCoeffs,
    mid_scoop: SvfCoeffs,
    bright_boost: SvfCoeffs,
    ic1_l: f64,
    ic2_l: f64,
    ic1_r: f64,
    ic2_r: f64,
}

impl PickupSwitchFilter {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        Self {
            low_cut: SvfCoeffs::low_cut(sr, LOW_CUT_HZ),
            mid_scoop: SvfCoeffs::mid_scoop(sr, MID_SCOOP_HZ, MID_SCOOP_Q, MID_SCOOP_GAIN_DB),
            bright_boost: SvfCoeffs::high_shelf(sr, BRIGHT_BOOST_HZ, BRIGHT_BOOST_GAIN_DB),
            ic1_l: 0.0,
            ic2_l: 0.0,
            ic1_r: 0.0,
            ic2_r: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.ic1_l = 0.0;
        self.ic2_l = 0.0;
        self.ic1_r = 0.0;
        self.ic2_r = 0.0;
    }

    pub(crate) fn process_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        params: &ElectricPianoRtParams,
    ) -> (f64, f64) {
        let clean_l = finite_or_zero(in_l);
        let clean_r = finite_or_zero(in_r);

        let coeffs = match params.switch_mode {
            DspPickupSwitch::FullPass => return (clean_l, clean_r),
            DspPickupSwitch::LowCut => self.low_cut,
            DspPickupSwitch::MidScoop => self.mid_scoop,
            DspPickupSwitch::BrightBoost => self.bright_boost,
        };

        let out_l = Self::step_channel(clean_l, &mut self.ic1_l, &mut self.ic2_l, &coeffs);
        let out_r = Self::step_channel(clean_r, &mut self.ic1_r, &mut self.ic2_r, &coeffs);
        (out_l, out_r)
    }

    fn step_channel(x: f64, ic1: &mut f64, ic2: &mut f64, c: &SvfCoeffs) -> f64 {
        let v3 = x - *ic2;
        let v1 = c.a1 * *ic1 + c.a2 * v3;
        let v2 = *ic2 + c.a2 * *ic1 + c.a3 * v3;
        *ic1 = finite_or_zero(2.0 * v1 - *ic1);
        *ic2 = finite_or_zero(2.0 * v2 - *ic2);
        finite_or_zero(c.m0 * x + c.m1 * v1 + c.m2 * v2)
    }
}
