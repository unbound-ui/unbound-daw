#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_PEAK_REDUCTION: f64 = 0.0;
const MAX_PEAK_REDUCTION: f64 = 100.0;
const MIN_MAKEUP_GAIN_DB: f64 = -24.0;
const MAX_MAKEUP_GAIN_DB: f64 = 24.0;
const MIN_EMPHASIS_R37: f64 = 0.0;
const MAX_EMPHASIS_R37: f64 = 100.0;
const MIN_KNEE_WIDTH_DB: f64 = 0.0;
const MAX_KNEE_WIDTH_DB: f64 = 24.0;
const MAX_GAIN_REDUCTION_DB: f64 = 48.0;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const MAX_INPUT_ABS: f32 = 16.0;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const TWO_PI: f64 = core::f64::consts::TAU;
const SIDECHAIN_DC_HP_HZ: f64 = 22.0;
const SIDECHAIN_R37_SHELF_HZ: f64 = 1_100.0;
const SIDECHAIN_R37_MAX_BOOST_DB: f64 = 12.0;
const EL_GAMMA_COMPRESS: f64 = 1.35;
const EL_GAMMA_LIMIT: f64 = 1.65;
const EL_DRIVE_SCALE: f64 = 6.0;
const FAST_STAGE_WEIGHT: f64 = 0.65;
const SLOW_STAGE_WEIGHT: f64 = 0.35;
const FAST_ATTACK_MS: f64 = 10.0;
const FAST_RELEASE_MS: f64 = 60.0;
const SLOW_ATTACK_MS: f64 = 180.0;
const SLOW_RELEASE_BASE_MS: f64 = 1_200.0;
const SLOW_RELEASE_MEMORY_MAX_MS: f64 = 3_800.0;
const MEMORY_CHARGE_MS: f64 = 450.0;
const MEMORY_DISCHARGE_MS: f64 = 4_500.0;
const PARAM_SMOOTH_TAU_MS: f64 = 10.0;
const SOFT_CLIP_KNEE_DRIVE: f64 = 0.65;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OpticalT4Error {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    BufferLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    ParameterOutOfRange {
        name: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
}

impl fmt::Display for OpticalT4Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "立体声缓冲区长度不一致：左声道={left_len}，右声道={right_len}"
                )
            }
            Self::ParameterOutOfRange {
                name,
                value,
                min,
                max,
            } => {
                write!(f, "参数 {name} 超出范围：{value}，允许范围为 {min}..={max}")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpticalMode {
    Compress,
    Limit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpticalT4Params {
    pub sample_rate_hz: f64,
    pub peak_reduction: f64,
    pub makeup_gain_db: f64,
    pub emphasis_r37: f64,
    pub mode: OpticalMode,
    pub stereo_link: f64,
    pub mix: f64,
    pub knee_width_db: f64,
    pub output_soft_clip: bool,
}

impl Default for OpticalT4Params {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            peak_reduction: 40.0,
            makeup_gain_db: 0.0,
            emphasis_r37: 25.0,
            mode: OpticalMode::Compress,
            stereo_link: 1.0,
            mix: 1.0,
            knee_width_db: 10.0,
            output_soft_clip: true,
        }
    }
}

impl OpticalT4Params {
    pub fn validate(&self) -> Result<(), OpticalT4Error> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(OpticalT4Error::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        check_range(
            "peak_reduction",
            self.peak_reduction,
            MIN_PEAK_REDUCTION,
            MAX_PEAK_REDUCTION,
        )?;
        check_range(
            "makeup_gain_db",
            self.makeup_gain_db,
            MIN_MAKEUP_GAIN_DB,
            MAX_MAKEUP_GAIN_DB,
        )?;
        check_range(
            "emphasis_r37",
            self.emphasis_r37,
            MIN_EMPHASIS_R37,
            MAX_EMPHASIS_R37,
        )?;
        check_range("stereo_link", self.stereo_link, 0.0, 1.0)?;
        check_range("mix", self.mix, 0.0, 1.0)?;
        check_range(
            "knee_width_db",
            self.knee_width_db,
            MIN_KNEE_WIDTH_DB,
            MAX_KNEE_WIDTH_DB,
        )?;
        Ok(())
    }

    pub fn sanitized(&self) -> Self {
        Self {
            sample_rate_hz: sanitize_f64(self.sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
                .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ),
            peak_reduction: sanitize_f64(self.peak_reduction, 40.0)
                .clamp(MIN_PEAK_REDUCTION, MAX_PEAK_REDUCTION),
            makeup_gain_db: sanitize_f64(self.makeup_gain_db, 0.0)
                .clamp(MIN_MAKEUP_GAIN_DB, MAX_MAKEUP_GAIN_DB),
            emphasis_r37: sanitize_f64(self.emphasis_r37, 25.0)
                .clamp(MIN_EMPHASIS_R37, MAX_EMPHASIS_R37),
            mode: self.mode,
            stereo_link: sanitize_f64(self.stereo_link, 1.0).clamp(0.0, 1.0),
            mix: sanitize_f64(self.mix, 1.0).clamp(0.0, 1.0),
            knee_width_db: sanitize_f64(self.knee_width_db, 10.0)
                .clamp(MIN_KNEE_WIDTH_DB, MAX_KNEE_WIDTH_DB),
            output_soft_clip: self.output_soft_clip,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OpticalT4Telemetry {
    pub gain_reduction_l_db: f64,
    pub gain_reduction_r_db: f64,
    pub max_gain_reduction_db: f64,
    pub fast_env_l: f64,
    pub fast_env_r: f64,
    pub slow_memory_l: f64,
    pub slow_memory_r: f64,
    pub el_luminance_peak: f64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleFilter {
    coeff: f64,
    state: f64,
}

impl OnePoleFilter {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let coeff = one_pole_coeff(cutoff_hz, sample_rate_hz);
        Self { coeff, state: 0.0 }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.coeff = one_pole_coeff(cutoff_hz, sample_rate_hz);
    }

    fn process_lowpass(&mut self, x: f64) -> f64 {
        let y = flush_denormal_f64(x + self.coeff * (self.state - x));
        self.state = y;
        y
    }

    fn process_highpass(&mut self, x: f64) -> f64 {
        let lp = self.process_lowpass(x);
        x - lp
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct SidechainFilter {
    dc_hp: OnePoleFilter,
    shelf_hp: OnePoleFilter,
    hf_boost_gain: f64,
}

impl SidechainFilter {
    fn new(sample_rate_hz: f64, emphasis_r37: f64) -> Self {
        let mut s = Self {
            dc_hp: OnePoleFilter::new(SIDECHAIN_DC_HP_HZ, sample_rate_hz),
            shelf_hp: OnePoleFilter::new(SIDECHAIN_R37_SHELF_HZ, sample_rate_hz),
            hf_boost_gain: 0.0,
        };
        s.update(sample_rate_hz, emphasis_r37);
        s
    }

    fn update(&mut self, sample_rate_hz: f64, emphasis_r37: f64) {
        self.dc_hp.set_cutoff(SIDECHAIN_DC_HP_HZ, sample_rate_hz);
        self.shelf_hp
            .set_cutoff(SIDECHAIN_R37_SHELF_HZ, sample_rate_hz);
        let norm = (emphasis_r37 / MAX_EMPHASIS_R37).clamp(0.0, 1.0);
        let boost_db = norm * SIDECHAIN_R37_MAX_BOOST_DB;
        self.hf_boost_gain = (db_to_linear(boost_db) - 1.0).max(0.0);
    }

    fn process(&mut self, x: f64) -> f64 {
        let clean = self.dc_hp.process_highpass(x);
        let high = self.shelf_hp.process_highpass(clean);
        flush_denormal_f64(clean + self.hf_boost_gain * high)
    }

    fn reset(&mut self) {
        self.dc_hp.reset();
        self.shelf_hp.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct CdSPhotoCell {
    fast_env: f64,
    slow_env: f64,
    memory_state: f64,
    fast_atk_coeff: f64,
    fast_rel_coeff: f64,
    slow_atk_coeff: f64,
    mem_charge_coeff: f64,
    mem_discharge_coeff: f64,
    sample_rate_hz: f64,
}

impl CdSPhotoCell {
    fn new(sample_rate_hz: f64) -> Self {
        let mut cell = Self {
            fast_env: 0.0,
            slow_env: 0.0,
            memory_state: 0.0,
            fast_atk_coeff: 0.0,
            fast_rel_coeff: 0.0,
            slow_atk_coeff: 0.0,
            mem_charge_coeff: 0.0,
            mem_discharge_coeff: 0.0,
            sample_rate_hz,
        };
        cell.set_sample_rate(sample_rate_hz);
        cell
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.sample_rate_hz = sample_rate_hz;
        self.fast_atk_coeff = tau_ms_coeff(FAST_ATTACK_MS, sample_rate_hz);
        self.fast_rel_coeff = tau_ms_coeff(FAST_RELEASE_MS, sample_rate_hz);
        self.slow_atk_coeff = tau_ms_coeff(SLOW_ATTACK_MS, sample_rate_hz);
        self.mem_charge_coeff = tau_ms_coeff(MEMORY_CHARGE_MS, sample_rate_hz);
        self.mem_discharge_coeff = tau_ms_coeff(MEMORY_DISCHARGE_MS, sample_rate_hz);
    }

    fn process(&mut self, luminance: f64) -> f64 {
        let lum = sanitize_f64(luminance, 0.0).clamp(0.0, 16.0);

        let fast_coeff = if lum > self.fast_env {
            let accel = 1.0 + 0.6 * lum.min(4.0);
            tau_ms_coeff(FAST_ATTACK_MS / accel, self.sample_rate_hz)
        } else {
            self.fast_rel_coeff
        };
        self.fast_env = flush_denormal_f64(lum + fast_coeff * (self.fast_env - lum));

        if lum > self.memory_state {
            self.memory_state =
                flush_denormal_f64(lum + self.mem_charge_coeff * (self.memory_state - lum));
        } else {
            self.memory_state =
                flush_denormal_f64(lum + self.mem_discharge_coeff * (self.memory_state - lum));
        }
        let mem_norm = self.memory_state.clamp(0.0, 1.0);

        let slow_coeff = if lum > self.slow_env {
            self.slow_atk_coeff
        } else {
            let rel_ms = SLOW_RELEASE_BASE_MS + mem_norm * SLOW_RELEASE_MEMORY_MAX_MS;
            tau_ms_coeff(rel_ms, self.sample_rate_hz)
        };
        self.slow_env = flush_denormal_f64(lum + slow_coeff * (self.slow_env - lum));

        let combined = FAST_STAGE_WEIGHT * self.fast_env + SLOW_STAGE_WEIGHT * self.slow_env;
        flush_denormal_f64(combined.max(0.0))
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.memory_state = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, tau_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            coeff: tau_ms_coeff(tau_ms, sample_rate_hz),
        }
    }

    fn set_sample_rate(&mut self, tau_ms: f64, sample_rate_hz: f64) {
        self.coeff = tau_ms_coeff(tau_ms, sample_rate_hz);
    }

    fn step(&mut self, target: f64) -> f64 {
        let next = target + self.coeff * (self.current - target);
        self.current = flush_denormal_f64(next);
        self.current
    }

    fn reset(&mut self, value: f64) {
        self.current = value;
    }
}

#[derive(Debug, Clone)]
pub struct OpticalCompressorT4Cell {
    params: OpticalT4Params,
    sidechain_l: SidechainFilter,
    sidechain_r: SidechainFilter,
    cell_l: CdSPhotoCell,
    cell_r: CdSPhotoCell,
    makeup_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    telemetry: OpticalT4Telemetry,
}

impl OpticalCompressorT4Cell {
    pub fn new(params: OpticalT4Params) -> Result<Self, OpticalT4Error> {
        params.validate()?;
        let sr = params.sample_rate_hz;
        Ok(Self {
            params,
            sidechain_l: SidechainFilter::new(sr, params.emphasis_r37),
            sidechain_r: SidechainFilter::new(sr, params.emphasis_r37),
            cell_l: CdSPhotoCell::new(sr),
            cell_r: CdSPhotoCell::new(sr),
            makeup_smoother: ParamSmoother::new(
                db_to_linear(params.makeup_gain_db),
                PARAM_SMOOTH_TAU_MS,
                sr,
            ),
            mix_smoother: ParamSmoother::new(params.mix, PARAM_SMOOTH_TAU_MS, sr),
            telemetry: OpticalT4Telemetry::default(),
        })
    }

    pub fn from_sample_rate(sample_rate_hz: f64) -> Result<Self, OpticalT4Error> {
        let params = OpticalT4Params {
            sample_rate_hz,
            ..OpticalT4Params::default()
        };
        Self::new(params)
    }

    pub fn set_params(&mut self, params: OpticalT4Params) -> Result<(), OpticalT4Error> {
        params.validate()?;
        self.apply_sanitized_params(params);
        Ok(())
    }

    pub fn set_params_realtime(&mut self, params: OpticalT4Params) {
        let clean = params.sanitized();
        self.apply_sanitized_params(clean);
    }

    fn apply_sanitized_params(&mut self, params: OpticalT4Params) {
        let sr = params.sample_rate_hz;
        self.params = params;
        self.sidechain_l.update(sr, params.emphasis_r37);
        self.sidechain_r.update(sr, params.emphasis_r37);
        self.cell_l.set_sample_rate(sr);
        self.cell_r.set_sample_rate(sr);
        self.makeup_smoother
            .set_sample_rate(PARAM_SMOOTH_TAU_MS, sr);
        self.mix_smoother.set_sample_rate(PARAM_SMOOTH_TAU_MS, sr);
    }

    pub fn params(&self) -> OpticalT4Params {
        self.params
    }

    pub fn telemetry(&self) -> OpticalT4Telemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.sidechain_l.reset();
        self.sidechain_r.reset();
        self.cell_l.reset();
        self.cell_r.reset();
        self.makeup_smoother
            .reset(db_to_linear(self.params.makeup_gain_db));
        self.mix_smoother.reset(self.params.mix);
        self.telemetry = OpticalT4Telemetry::default();
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left) as f64;
        let dry_r = sanitize_sample(right) as f64;

        let sc_l = abs_f64(self.sidechain_l.process(dry_l));
        let sc_r = abs_f64(self.sidechain_r.process(dry_r));

        let lum_l = el_panel_luminance(sc_l, self.params.peak_reduction, self.params.mode);
        let lum_r = el_panel_luminance(sc_r, self.params.peak_reduction, self.params.mode);

        let drive_l_ind = self.cell_l.process(lum_l);
        let drive_r_ind = self.cell_r.process(lum_r);

        let linked_max = drive_l_ind.max(drive_r_ind);
        let link = self.params.stereo_link.clamp(0.0, 1.0);
        let eff_drive_l = drive_l_ind + link * (linked_max - drive_l_ind);
        let eff_drive_r = drive_r_ind + link * (linked_max - drive_r_ind);

        let gr_l_db =
            compute_soft_knee_gr_db(eff_drive_l, self.params.mode, self.params.knee_width_db);
        let gr_r_db =
            compute_soft_knee_gr_db(eff_drive_r, self.params.mode, self.params.knee_width_db);

        let gain_l = db_to_linear(-gr_l_db);
        let gain_r = db_to_linear(-gr_r_db);

        let makeup = self
            .makeup_smoother
            .step(db_to_linear(self.params.makeup_gain_db));
        let mix = self.mix_smoother.step(self.params.mix).clamp(0.0, 1.0);

        let mut wet_l = dry_l * gain_l * makeup;
        let mut wet_r = dry_r * gain_r * makeup;

        if self.params.output_soft_clip {
            wet_l = soft_output_saturate(wet_l);
            wet_r = soft_output_saturate(wet_r);
        }

        let out_l = sanitize_sample((dry_l * (1.0 - mix) + wet_l * mix) as f32);
        let out_r = sanitize_sample((dry_r * (1.0 - mix) + wet_r * mix) as f32);

        let max_gr = gr_l_db.max(gr_r_db);
        self.telemetry.gain_reduction_l_db = gr_l_db;
        self.telemetry.gain_reduction_r_db = gr_r_db;
        if max_gr > self.telemetry.max_gain_reduction_db {
            self.telemetry.max_gain_reduction_db = max_gr;
        }
        self.telemetry.fast_env_l = self.cell_l.fast_env;
        self.telemetry.fast_env_r = self.cell_r.fast_env;
        self.telemetry.slow_memory_l = self.cell_l.memory_state;
        self.telemetry.slow_memory_r = self.cell_r.memory_state;
        let peak_lum = lum_l.max(lum_r);
        if peak_lum > self.telemetry.el_luminance_peak {
            self.telemetry.el_luminance_peak = peak_lum;
        }

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OpticalT4Error> {
        if left.len() != right.len() {
            return Err(OpticalT4Error::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_interleaved(&mut self, interleaved: &mut [f32]) {
        let pairs = interleaved.len() / 2;
        for i in 0..pairs {
            let idx = i * 2;
            let (out_l, out_r) = self.process_sample(interleaved[idx], interleaved[idx + 1]);
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
        }
    }
}

fn check_range(name: &'static str, value: f64, min: f64, max: f64) -> Result<(), OpticalT4Error> {
    if !value.is_finite() || value < min || value > max {
        return Err(OpticalT4Error::ParameterOutOfRange {
            name,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn el_panel_luminance(sidechain_abs: f64, peak_reduction: f64, mode: OpticalMode) -> f64 {
    let pr_norm = (peak_reduction / MAX_PEAK_REDUCTION).clamp(0.0, 1.0);
    if pr_norm <= 0.0 || sidechain_abs <= MIN_LINEAR_LEVEL {
        return 0.0;
    }
    let drive_gain = pr_norm * pr_norm * EL_DRIVE_SCALE;
    let voltage = sidechain_abs * drive_gain;
    let gamma = match mode {
        OpticalMode::Compress => EL_GAMMA_COMPRESS,
        OpticalMode::Limit => EL_GAMMA_LIMIT,
    };
    let shaped = powf_pos(voltage, gamma);
    let saturated = 4.0 * tanh_f64(shaped * 0.25);
    flush_denormal_f64(saturated.max(0.0))
}

fn compute_soft_knee_gr_db(cell_drive: f64, mode: OpticalMode, knee_width_db: f64) -> f64 {
    if cell_drive <= MIN_LINEAR_LEVEL {
        return 0.0;
    }
    let detector_db = linear_to_db(cell_drive);
    let (threshold_db, ratio) = match mode {
        OpticalMode::Compress => (-18.0, 3.0),
        OpticalMode::Limit => (-18.0, 12.0),
    };
    let slope = 1.0 - (1.0 / ratio);
    let knee = knee_width_db.clamp(0.0, MAX_KNEE_WIDTH_DB);
    let raw_gr = if knee <= 1.0e-6 {
        if detector_db > threshold_db {
            slope * (detector_db - threshold_db)
        } else {
            0.0
        }
    } else {
        let half_knee = 0.5 * knee;
        let over = detector_db - threshold_db;
        if over <= -half_knee {
            0.0
        } else if over < half_knee {
            let delta = over + half_knee;
            slope * (delta * delta) / (2.0 * knee)
        } else {
            slope * over
        }
    };
    raw_gr.clamp(0.0, MAX_GAIN_REDUCTION_DB)
}

fn soft_output_saturate(x: f64) -> f64 {
    let abs_x = abs_f64(x);
    if abs_x <= 0.95 {
        return x;
    }
    let excess = abs_x - 0.95;
    let compressed = 0.95 + (1.0 / SOFT_CLIP_KNEE_DRIVE) * tanh_f64(excess * SOFT_CLIP_KNEE_DRIVE);
    if x < 0.0 { -compressed } else { compressed }
}

fn one_pole_coeff(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let sr = sanitize_f64(sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
        .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let fc = sanitize_f64(cutoff_hz, 1_000.0).clamp(1.0, sr * 0.45);
    exp_f64(-TWO_PI * fc / sr)
}

fn tau_ms_coeff(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    let sr = sanitize_f64(sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
        .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let tau_s = sanitize_f64(tau_ms, 10.0).max(0.05) * 0.001;
    exp_f64(-1.0 / (tau_s * sr))
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn sanitize_f64(x: f64, fallback: f64) -> f64 {
    if x.is_finite() { x } else { fallback }
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-MAX_INPUT_ABS, MAX_INPUT_ABS)
    } else {
        0.0
    }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn round_nearest_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -708.0 {
        return 0.0;
    }
    let k_i = round_nearest_i64(x / LN_2);
    let r = x - (k_i as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1.0;
    while i <= 14.0 {
        term *= r / i;
        sum += term;
        i += 1.0;
    }
    let biased = (k_i + 1023) as u64;
    let scale = f64::from_bits(biased << 52);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -708.0;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i64;
    let mut k = exp_biased - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 3.0;
    while n <= 23.0 {
        term *= y2;
        sum += term / n;
        n += 2.0;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn powf_pos(base: f64, exp: f64) -> f64 {
    if base <= 0.0 || !base.is_finite() || !exp.is_finite() {
        return 0.0;
    }
    exp_f64(exp * ln_f64(base))
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn linear_to_db(lin: f64) -> f64 {
    20.0 * ln_f64(lin.max(MIN_LINEAR_LEVEL)) / LN_10
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { 1.0 } else { -1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}
