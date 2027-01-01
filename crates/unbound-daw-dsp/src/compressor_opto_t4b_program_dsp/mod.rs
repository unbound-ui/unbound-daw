#![no_std]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 40.0;
const MIN_KNEE_WIDTH_DB: f32 = 0.0;
const MAX_KNEE_WIDTH_DB: f32 = 24.0;
const MIN_CUSTOM_RATIO: f32 = 1.0;
const MAX_CUSTOM_RATIO: f32 = 100.0;
const DENORMAL_FLOOR: f32 = 1.0e-30;
const MIN_LINEAR_LEVEL: f32 = 1.0e-12;
const LN_2: f32 = 0.693_147_2;
const INV_LN_2: f32 = 1.442_695;
const LN_10_DIV_20: f32 = 0.115_129_255;
const TWENTY_DIV_LN_10: f32 = 8.685_889_6;
const PI_F32: f32 = core::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoT4bError {
    InvalidSampleRate,
    InvalidPeakReduction,
    InvalidGainDb,
    InvalidKneeWidthDb,
    InvalidEmphasis,
    InvalidMix,
    InvalidStereoLink,
    InvalidCustomRatio,
    InvalidBufferLength,
}

impl OptoT4bError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间",
            Self::InvalidPeakReduction => "峰值衰减量无效，必须在 0.0 到 1.0 之间",
            Self::InvalidGainDb => "输出增益补偿无效，必须在 -24.0 dB 到 40.0 dB 之间",
            Self::InvalidKneeWidthDb => "软拐点宽度无效，必须在 0.0 dB 到 24.0 dB 之间",
            Self::InvalidEmphasis => "R37 侧链预加重参数无效，必须在 0.0 到 1.0 之间",
            Self::InvalidMix => "干湿比混合参数无效，必须在 0.0 到 1.0 之间",
            Self::InvalidStereoLink => "立体声联动参数无效，必须在 0.0 到 1.0 之间",
            Self::InvalidCustomRatio => "自定义压缩比无效，必须在 1.0 到 100.0 之间",
            Self::InvalidBufferLength => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for OptoT4bError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OptoMode {
    Compress,
    Limit,
    Custom(f32),
}

impl OptoMode {
    fn ratio(self) -> f32 {
        match self {
            Self::Compress => 3.0,
            Self::Limit => 12.0,
            Self::Custom(r) => clamp_f32(sanitize_f32(r), MIN_CUSTOM_RATIO, MAX_CUSTOM_RATIO),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoT4bParams {
    pub sample_rate_hz: f32,
    pub peak_reduction: f32,
    pub makeup_gain_db: f32,
    pub mode: OptoMode,
    pub knee_width_db: f32,
    pub r37_emphasis: f32,
    pub mix: f32,
    pub stereo_link: f32,
}

impl Default for OptoT4bParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            peak_reduction: 0.5,
            makeup_gain_db: 0.0,
            mode: OptoMode::Compress,
            knee_width_db: 6.0,
            r37_emphasis: 0.5,
            mix: 1.0,
            stereo_link: 1.0,
        }
    }
}

impl OptoT4bParams {
    pub fn validate(&self) -> Result<(), OptoT4bError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(OptoT4bError::InvalidSampleRate);
        }
        if !self.peak_reduction.is_finite()
            || self.peak_reduction < 0.0
            || self.peak_reduction > 1.0
        {
            return Err(OptoT4bError::InvalidPeakReduction);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < MIN_GAIN_DB
            || self.makeup_gain_db > MAX_GAIN_DB
        {
            return Err(OptoT4bError::InvalidGainDb);
        }
        if !self.knee_width_db.is_finite()
            || self.knee_width_db < MIN_KNEE_WIDTH_DB
            || self.knee_width_db > MAX_KNEE_WIDTH_DB
        {
            return Err(OptoT4bError::InvalidKneeWidthDb);
        }
        if !self.r37_emphasis.is_finite() || self.r37_emphasis < 0.0 || self.r37_emphasis > 1.0 {
            return Err(OptoT4bError::InvalidEmphasis);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(OptoT4bError::InvalidMix);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(OptoT4bError::InvalidStereoLink);
        }
        if let OptoMode::Custom(r) = self.mode {
            if !r.is_finite() || r < MIN_CUSTOM_RATIO || r > MAX_CUSTOM_RATIO {
                return Err(OptoT4bError::InvalidCustomRatio);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct OptoT4bMeter {
    pub gain_reduction_db: f32,
    pub phosphor_charge: f32,
    pub fast_envelope_db: f32,
    pub slow_envelope_db: f32,
    pub detector_level_db: f32,
}

#[derive(Clone, Copy, Debug)]
struct SidechainEmphasisFilter {
    low_state: f32,
    alpha: f32,
    high_boost: f32,
}

impl SidechainEmphasisFilter {
    fn new(sample_rate_hz: f32, emphasis: f32) -> Self {
        let mut filter = Self {
            low_state: 0.0,
            alpha: 0.0,
            high_boost: 0.0,
        };
        filter.configure(sample_rate_hz, emphasis);
        filter
    }

    fn configure(&mut self, sample_rate_hz: f32, emphasis: f32) {
        let sr = clamp_f32(
            sanitize_f32(sample_rate_hz),
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        );
        let cutoff_hz = 1_200.0;
        let coeff = exp_f32(-2.0 * PI_F32 * cutoff_hz / sr);
        self.alpha = clamp_f32(1.0 - coeff, 0.0, 1.0);
        self.high_boost = clamp_f32(sanitize_f32(emphasis), 0.0, 1.0) * 3.0;
    }

    fn reset(&mut self) {
        self.low_state = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input);
        self.low_state = sanitize_f32(self.low_state + self.alpha * (x - self.low_state));
        let high = x - self.low_state;
        sanitize_f32(x + high * self.high_boost)
    }
}

#[derive(Clone, Copy, Debug)]
struct T4bCellState {
    fast_db: f32,
    slow_db: f32,
    phosphor_charge: f32,
}

impl T4bCellState {
    fn new() -> Self {
        Self {
            fast_db: 0.0,
            slow_db: 0.0,
            phosphor_charge: 0.0,
        }
    }

    fn reset(&mut self) {
        self.fast_db = 0.0;
        self.slow_db = 0.0;
        self.phosphor_charge = 0.0;
    }

    fn step(
        &mut self,
        target_gr_db: f32,
        attack_coeff: f32,
        fast_release_coeff: f32,
        charge_attack_coeff: f32,
        charge_decay_coeff: f32,
        sample_rate_hz: f32,
    ) -> f32 {
        let target = clamp_f32(sanitize_f32(target_gr_db), 0.0, 60.0);

        if target > self.fast_db {
            self.fast_db = sanitize_f32(target + attack_coeff * (self.fast_db - target));
        } else {
            self.fast_db = sanitize_f32(target + fast_release_coeff * (self.fast_db - target));
        }

        let normalized_drive = clamp_f32(target / 24.0, 0.0, 1.0);
        if normalized_drive > self.phosphor_charge {
            self.phosphor_charge = sanitize_f32(
                normalized_drive + charge_attack_coeff * (self.phosphor_charge - normalized_drive),
            );
        } else {
            self.phosphor_charge = sanitize_f32(
                normalized_drive + charge_decay_coeff * (self.phosphor_charge - normalized_drive),
            );
        }

        let slow_release_sec = 0.35 + self.phosphor_charge * 3.65;
        let slow_release_coeff = time_constant_coeff(slow_release_sec, sample_rate_hz);
        if target > self.slow_db {
            let slow_attack_coeff = time_constant_coeff(0.035, sample_rate_hz);
            self.slow_db = sanitize_f32(target + slow_attack_coeff * (self.slow_db - target));
        } else {
            self.slow_db = sanitize_f32(target + slow_release_coeff * (self.slow_db - target));
        }

        let memory_weight = clamp_f32(0.18 + self.phosphor_charge * 0.57, 0.18, 0.75);
        let blended = self.fast_db * (1.0 - memory_weight) + self.slow_db * memory_weight;
        sanitize_f32(max_f32(blended, self.fast_db * 0.85))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OptoT4bCompressor {
    params: OptoT4bParams,
    attack_coeff: f32,
    fast_release_coeff: f32,
    charge_attack_coeff: f32,
    charge_decay_coeff: f32,
    makeup_linear: f32,
    threshold_db: f32,
    emphasis_left: SidechainEmphasisFilter,
    emphasis_right: SidechainEmphasisFilter,
    cell_left: T4bCellState,
    cell_right: T4bCellState,
    meter: OptoT4bMeter,
}

impl OptoT4bCompressor {
    pub fn new(params: OptoT4bParams) -> Result<Self, OptoT4bError> {
        params.validate()?;
        let mut comp = Self {
            params,
            attack_coeff: 0.0,
            fast_release_coeff: 0.0,
            charge_attack_coeff: 0.0,
            charge_decay_coeff: 0.0,
            makeup_linear: 1.0,
            threshold_db: 0.0,
            emphasis_left: SidechainEmphasisFilter::new(params.sample_rate_hz, params.r37_emphasis),
            emphasis_right: SidechainEmphasisFilter::new(
                params.sample_rate_hz,
                params.r37_emphasis,
            ),
            cell_left: T4bCellState::new(),
            cell_right: T4bCellState::new(),
            meter: OptoT4bMeter::default(),
        };
        comp.update_coefficients();
        Ok(comp)
    }

    pub fn set_params(&mut self, params: OptoT4bParams) -> Result<(), OptoT4bError> {
        params.validate()?;
        self.params = params;
        self.update_coefficients();
        Ok(())
    }

    pub fn params(&self) -> OptoT4bParams {
        self.params
    }

    pub fn meter(&self) -> OptoT4bMeter {
        self.meter
    }

    pub fn reset(&mut self) {
        self.emphasis_left.reset();
        self.emphasis_right.reset();
        self.cell_left.reset();
        self.cell_right.reset();
        self.meter = OptoT4bMeter::default();
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = sanitize_f32(input);
        let sc = self.emphasis_left.process(dry);
        let det_level = abs_f32(sc);
        let det_db = linear_to_db(det_level);
        let target_gr_db = compute_soft_knee_gr_db(
            det_db,
            self.threshold_db,
            self.params.mode.ratio(),
            self.params.knee_width_db,
        );
        let gr_db = self.cell_left.step(
            target_gr_db,
            self.attack_coeff,
            self.fast_release_coeff,
            self.charge_attack_coeff,
            self.charge_decay_coeff,
            self.params.sample_rate_hz,
        );
        let wet_linear = db_to_linear(-gr_db) * self.makeup_linear;
        let wet = sanitize_f32(dry * wet_linear);
        let out = sanitize_f32(dry + (wet - dry) * self.params.mix);
        self.meter = OptoT4bMeter {
            gain_reduction_db: -gr_db,
            phosphor_charge: self.cell_left.phosphor_charge,
            fast_envelope_db: self.cell_left.fast_db,
            slow_envelope_db: self.cell_left.slow_db,
            detector_level_db: det_db,
        };
        out
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left);
        let dry_r = sanitize_f32(right);
        let sc_l = abs_f32(self.emphasis_left.process(dry_l));
        let sc_r = abs_f32(self.emphasis_right.process(dry_r));
        let linked_peak = max_f32(sc_l, sc_r);
        let link = self.params.stereo_link;
        let det_l = sc_l + (linked_peak - sc_l) * link;
        let det_r = sc_r + (linked_peak - sc_r) * link;
        let det_db_l = linear_to_db(det_l);
        let det_db_r = linear_to_db(det_r);
        let ratio = self.params.mode.ratio();
        let target_l = compute_soft_knee_gr_db(
            det_db_l,
            self.threshold_db,
            ratio,
            self.params.knee_width_db,
        );
        let target_r = compute_soft_knee_gr_db(
            det_db_r,
            self.threshold_db,
            ratio,
            self.params.knee_width_db,
        );
        let gr_l = self.cell_left.step(
            target_l,
            self.attack_coeff,
            self.fast_release_coeff,
            self.charge_attack_coeff,
            self.charge_decay_coeff,
            self.params.sample_rate_hz,
        );
        let gr_r = self.cell_right.step(
            target_r,
            self.attack_coeff,
            self.fast_release_coeff,
            self.charge_attack_coeff,
            self.charge_decay_coeff,
            self.params.sample_rate_hz,
        );
        let wet_l = sanitize_f32(dry_l * db_to_linear(-gr_l) * self.makeup_linear);
        let wet_r = sanitize_f32(dry_r * db_to_linear(-gr_r) * self.makeup_linear);
        let mix = self.params.mix;
        let out_l = sanitize_f32(dry_l + (wet_l - dry_l) * mix);
        let out_r = sanitize_f32(dry_r + (wet_r - dry_r) * mix);
        let max_gr = max_f32(gr_l, gr_r);
        self.meter = OptoT4bMeter {
            gain_reduction_db: -max_gr,
            phosphor_charge: max_f32(
                self.cell_left.phosphor_charge,
                self.cell_right.phosphor_charge,
            ),
            fast_envelope_db: max_f32(self.cell_left.fast_db, self.cell_right.fast_db),
            slow_envelope_db: max_f32(self.cell_left.slow_db, self.cell_right.slow_db),
            detector_level_db: max_f32(det_db_l, det_db_r),
        };
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OptoT4bError> {
        if left.len() != right.len() {
            return Err(OptoT4bError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn update_coefficients(&mut self) {
        let sr = self.params.sample_rate_hz;
        self.attack_coeff = time_constant_coeff(0.010, sr);
        self.fast_release_coeff = time_constant_coeff(0.060, sr);
        self.charge_attack_coeff = time_constant_coeff(0.180, sr);
        self.charge_decay_coeff = time_constant_coeff(2.400, sr);
        self.makeup_linear = db_to_linear(self.params.makeup_gain_db);
        self.threshold_db = -self.params.peak_reduction * 42.0;
        self.emphasis_left.configure(sr, self.params.r37_emphasis);
        self.emphasis_right.configure(sr, self.params.r37_emphasis);
    }
}

fn compute_soft_knee_gr_db(
    input_db: f32,
    threshold_db: f32,
    ratio: f32,
    knee_width_db: f32,
) -> f32 {
    let slope = 1.0 - (1.0 / max_f32(ratio, 1.0));
    if slope <= 0.0 {
        return 0.0;
    }
    let over_db = input_db - threshold_db;
    let knee = max_f32(knee_width_db, 0.0);
    if knee <= 1.0e-4 {
        return if over_db > 0.0 {
            sanitize_f32(over_db * slope)
        } else {
            0.0
        };
    }
    let half_knee = knee * 0.5;
    if over_db <= -half_knee {
        0.0
    } else if over_db >= half_knee {
        sanitize_f32(over_db * slope)
    } else {
        let delta = over_db + half_knee;
        sanitize_f32((delta * delta) * slope / (2.0 * knee))
    }
}

fn time_constant_coeff(time_sec: f32, sample_rate_hz: f32) -> f32 {
    let t = max_f32(sanitize_f32(time_sec), 1.0e-5);
    let sr = clamp_f32(
        sanitize_f32(sample_rate_hz),
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
    );
    clamp_f32(exp_f32(-1.0 / (t * sr)), 0.0, 0.999_999)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a <= b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    min_f32(max_f32(x, lo), hi)
}

fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

fn exp_f32(x: f32) -> f32 {
    let clamped = clamp_f32(sanitize_f32(x), -87.0, 88.0);
    let kf = (clamped * INV_LN_2) + if clamped >= 0.0 { 0.5 } else { -0.5 };
    let k = kf as i32;
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * 0.166_666_67
        + r4 * 0.041_666_668
        + r5 * 0.008_333_334
        + r6 * 0.001_388_888_9;
    let biased_exp = k.saturating_add(127);
    if biased_exp <= 0 {
        return 0.0;
    }
    if biased_exp >= 255 {
        return f32::MAX;
    }
    let scale = f32::from_bits((biased_exp as u32) << 23);
    sanitize_f32(poly * scale)
}

fn ln_f32(x: f32) -> f32 {
    let safe = max_f32(sanitize_f32(x), MIN_LINEAR_LEVEL);
    let bits = safe.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127;
    let mant_bits = (bits & 0x007F_FFFF) | 0x3F80_0000;
    let m = f32::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let t5 = t3 * t2;
    let t7 = t5 * t2;
    let t9 = t7 * t2;
    let ln_m = 2.0 * (t + t3 * 0.333_333_34 + t5 * 0.2 + t7 * 0.142_857_15 + t9 * 0.111_111_11);
    sanitize_f32(ln_m + (exp as f32) * LN_2)
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(sanitize_f32(db) * LN_10_DIV_20)
}

fn linear_to_db(lin: f32) -> f32 {
    TWENTY_DIV_LN_10 * ln_f32(lin)
}

#[cfg(test)]
mod tests;
