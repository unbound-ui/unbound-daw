#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.45;
const MAX_SECTIONS: usize = 3;
const HALF_PI: f64 = PI * 0.5;
const QUARTER_PI: f64 = PI * 0.25;
const TWO_PI: f64 = PI * 2.0;
const MIN_MAGNITUDE_FLOOR: f64 = 1.0e-15;

const ALPHA_3DB_ORDER1: f64 = 1.0;
const ALPHA_3DB_ORDER2: f64 = 1.361_654_128_716_13;
const ALPHA_3DB_ORDER3: f64 = 1.755_672_368_681_210_6;
const ALPHA_3DB_ORDER4: f64 = 2.113_917_674_904_215;
const ALPHA_3DB_ORDER5: f64 = 2.427_410_702_152_627_7;
const ALPHA_3DB_ORDER6: f64 = 2.703_395_061_202_922_3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterOrder {
    Order1,
    Order2,
    Order3,
    Order4,
    Order5,
    Order6,
}

impl FilterOrder {
    pub fn as_usize(self) -> usize {
        match self {
            Self::Order1 => 1,
            Self::Order2 => 2,
            Self::Order3 => 3,
            Self::Order4 => 4,
            Self::Order5 => 5,
            Self::Order6 => 6,
        }
    }

    pub fn section_count(self) -> usize {
        match self {
            Self::Order1 | Self::Order2 => 1,
            Self::Order3 | Self::Order4 => 2,
            Self::Order5 | Self::Order6 => 3,
        }
    }

    pub fn alpha_minus_three_db(self) -> f64 {
        match self {
            Self::Order1 => ALPHA_3DB_ORDER1,
            Self::Order2 => ALPHA_3DB_ORDER2,
            Self::Order3 => ALPHA_3DB_ORDER3,
            Self::Order4 => ALPHA_3DB_ORDER4,
            Self::Order5 => ALPHA_3DB_ORDER5,
            Self::Order6 => ALPHA_3DB_ORDER6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Order1 => "一阶贝塞尔汤姆逊滤波",
            Self::Order2 => "二阶贝塞尔汤姆逊滤波",
            Self::Order3 => "三阶贝塞尔汤姆逊滤波",
            Self::Order4 => "四阶贝塞尔汤姆逊滤波",
            Self::Order5 => "五阶贝塞尔汤姆逊滤波",
            Self::Order6 => "六阶贝塞尔汤姆逊滤波",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuningMode {
    DelayMatched,
    MinusThreeDb,
}

impl TuningMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DelayMatched => "群延迟对齐模式",
            Self::MinusThreeDb => "负三分解截止模式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterSlopeMode {
    LowPass,
    HighPass,
}

impl FilterSlopeMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowPass => "低通",
            Self::HighPass => "高通",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BesselThomsonError {
    InvalidSampleRate { value: f64 },
    InvalidCutoff { cutoff_hz: f64, max_hz: f64 },
    InvalidMix { value: f64 },
    InvalidBlockLength { left: usize, right: usize },
    InvalidAnalysisRange { max_freq_hz: f64, points: usize },
    NonFiniteSample { index: usize },
}

impl fmt::Display for BesselThomsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率无效：{value} Hz，必须为有限正数且不小于 8000 Hz")
            }
            Self::InvalidCutoff { cutoff_hz, max_hz } => {
                write!(
                    f,
                    "截止频率无效：{cutoff_hz} Hz，必须为有限正数且低于 {max_hz} Hz"
                )
            }
            Self::InvalidMix { value } => {
                write!(f, "干湿混合比例无效：{value}，必须位于 0.0 到 1.0 之间")
            }
            Self::InvalidBlockLength { left, right } => {
                write!(
                    f,
                    "立体声缓冲区长度不一致：左声道 {left}，右声道 {right}"
                )
            }
            Self::InvalidAnalysisRange {
                max_freq_hz,
                points,
            } => {
                write!(
                    f,
                    "群延迟分析参数无效：最高频率 {max_freq_hz} Hz，采样点数 {points}"
                )
            }
            Self::NonFiniteSample { index } => {
                write!(f, "检测到非有限音频采样值（NaN 或 Inf），位置索引：{index}")
            }
        }
    }
}

impl Error for BesselThomsonError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BesselSectionCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BesselSectionCoeffs {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn eval_complex(&self, omega: f64) -> (f64, f64) {
        let (s1, c1) = sin_cos_f64(-omega);
        let (s2, c2) = sin_cos_f64(-2.0 * omega);
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = self.b1 * s1 + self.b2 * s2;
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = self.a1 * s1 + self.a2 * s2;
        let denom = dr * dr + di * di;
        if denom <= MIN_MAGNITUDE_FLOOR {
            return (0.0, 0.0);
        }
        ((nr * dr + ni * di) / denom, (ni * dr - nr * di) / denom)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BesselSectionState {
    s1: f64,
    s2: f64,
}

impl BesselSectionState {
    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    fn process(&mut self, input: f64, c: BesselSectionCoeffs) -> f64 {
        let output = c.b0 * input + self.s1;
        self.s1 = c.b1 * input - c.a1 * output + self.s2;
        self.s2 = c.b2 * input - c.a2 * output;
        output
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct AnalogSection {
    is_first_order: bool,
    d1: f64,
    d0: f64,
}

const fn first_order(pole: f64) -> AnalogSection {
    AnalogSection {
        is_first_order: true,
        d1: pole,
        d0: 0.0,
    }
}

const fn second_order(d1: f64, d0: f64) -> AnalogSection {
    AnalogSection {
        is_first_order: false,
        d1,
        d0,
    }
}

fn analog_sections(order: FilterOrder) -> ([AnalogSection; MAX_SECTIONS], usize) {
    let dummy = first_order(1.0);
    match order {
        FilterOrder::Order1 => ([first_order(1.0), dummy, dummy], 1),
        FilterOrder::Order2 => ([second_order(3.0, 3.0), dummy, dummy], 1),
        FilterOrder::Order3 => (
            [
                first_order(2.322_185_354_626_086),
                second_order(3.677_814_645_373_913_6, 6.459_432_693_483_364),
                dummy,
            ],
            2,
        ),
        FilterOrder::Order4 => (
            [
                second_order(5.792_421_205_640_743, 9.140_130_890_277_93),
                second_order(4.207_578_794_359_255_5, 11.487_800_476_871_199),
                dummy,
            ],
            2,
        ),
        FilterOrder::Order5 => (
            [
                first_order(3.646_738_595_329_643),
                second_order(6.703_912_798_307_056, 14.272_480_513_279_893),
                second_order(4.649_348_606_363_286_5, 18.156_315_313_452_225),
            ],
            3,
        ),
        FilterOrder::Order6 => (
            [
                second_order(8.496_718_791_726_751, 18.801_130_589_570_562),
                second_order(7.471_416_712_651_661, 20.852_823_177_396_438),
                second_order(5.031_864_495_621_633, 26.514_025_344_068_056),
            ],
            3,
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BesselThomsonConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub order: FilterOrder,
    pub tuning: TuningMode,
    pub slope: FilterSlopeMode,
    pub mix: f64,
}

impl BesselThomsonConfig {
    pub fn new(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        order: FilterOrder,
        tuning: TuningMode,
        slope: FilterSlopeMode,
        mix: f64,
    ) -> Self {
        Self {
            sample_rate_hz,
            cutoff_hz,
            order,
            tuning,
            slope,
            mix,
        }
    }

    pub fn validate(self) -> Result<(), BesselThomsonError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ {
            return Err(BesselThomsonError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        let max_hz = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite() || self.cutoff_hz <= 0.0 || self.cutoff_hz >= max_hz {
            return Err(BesselThomsonError::InvalidCutoff {
                cutoff_hz: self.cutoff_hz,
                max_hz,
            });
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(BesselThomsonError::InvalidMix { value: self.mix });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupDelayAnalysis {
    pub dc_delay_samples: f64,
    pub max_deviation_samples: f64,
    pub flatness_ratio: f64,
    pub cutoff_mag_db: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BesselThomsonFilter {
    config: BesselThomsonConfig,
    coeffs: [BesselSectionCoeffs; MAX_SECTIONS],
    section_count: usize,
    left_state: [BesselSectionState; MAX_SECTIONS],
    right_state: [BesselSectionState; MAX_SECTIONS],
}

impl BesselThomsonFilter {
    pub fn new(config: BesselThomsonConfig) -> Result<Self, BesselThomsonError> {
        config.validate()?;
        let (coeffs, section_count) = design_sections(config);
        Ok(Self {
            config,
            coeffs,
            section_count,
            left_state: [BesselSectionState::default(); MAX_SECTIONS],
            right_state: [BesselSectionState::default(); MAX_SECTIONS],
        })
    }

    pub fn update_config(&mut self, config: BesselThomsonConfig) -> Result<(), BesselThomsonError> {
        config.validate()?;
        let (coeffs, section_count) = design_sections(config);
        self.config = config;
        self.coeffs = coeffs;
        self.section_count = section_count;
        Ok(())
    }

    pub fn reset(&mut self) {
        for idx in 0..MAX_SECTIONS {
            self.left_state[idx].reset();
            self.right_state[idx].reset();
        }
    }

    pub fn config(&self) -> BesselThomsonConfig {
        self.config
    }

    pub fn section_coeffs(&self) -> &[BesselSectionCoeffs] {
        &self.coeffs[..self.section_count]
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let mut x = input;
        for idx in 0..self.section_count {
            x = self.left_state[idx].process(x, self.coeffs[idx]);
        }
        input + self.config.mix * (x - input)
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let mut yl = left;
        let mut yr = right;
        for idx in 0..self.section_count {
            let c = self.coeffs[idx];
            yl = self.left_state[idx].process(yl, c);
            yr = self.right_state[idx].process(yr, c);
        }
        let mix = self.config.mix;
        (left + mix * (yl - left), right + mix * (yr - right))
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f64]) -> Result<(), BesselThomsonError> {
        for (index, sample) in buffer.iter().enumerate() {
            if !sample.is_finite() {
                return Err(BesselThomsonError::NonFiniteSample { index });
            }
        }
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), BesselThomsonError> {
        if left.len() != right.len() {
            return Err(BesselThomsonError::InvalidBlockLength {
                left: left.len(),
                right: right.len(),
            });
        }
        for (index, (l, r)) in left.iter().zip(right.iter()).enumerate() {
            if !l.is_finite() || !r.is_finite() {
                return Err(BesselThomsonError::NonFiniteSample { index });
            }
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn complex_response(&self, freq_hz: f64) -> (f64, f64) {
        let omega = TWO_PI * freq_hz / self.config.sample_rate_hz;
        let mut re = 1.0;
        let mut im = 0.0;
        for coeff in self.coeffs.iter().take(self.section_count) {
            let (sr, si) = coeff.eval_complex(omega);
            let nr = re * sr - im * si;
            let ni = re * si + im * sr;
            re = nr;
            im = ni;
        }
        (re, im)
    }

    pub fn magnitude_response(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.complex_response(freq_hz);
        sqrt_f64(re * re + im * im)
    }

    pub fn magnitude_db(&self, freq_hz: f64) -> f64 {
        let mag = self.magnitude_response(freq_hz);
        let safe_mag = if mag < MIN_MAGNITUDE_FLOOR {
            MIN_MAGNITUDE_FLOOR
        } else {
            mag
        };
        20.0 * log10_f64(safe_mag)
    }

    pub fn phase_response_rad(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.complex_response(freq_hz);
        atan2_f64(im, re)
    }

    pub fn group_delay_samples(&self, freq_hz: f64) -> f64 {
        let df = self.config.sample_rate_hz * 1.0e-5;
        let f_lo = if freq_hz > df { freq_hz - df } else { 0.0 };
        let f_hi = freq_hz + df;
        let p_lo = self.phase_response_rad(f_lo);
        let p_hi = self.phase_response_rad(f_hi);
        let mut dphase = p_hi - p_lo;
        while dphase > PI {
            dphase -= TWO_PI;
        }
        while dphase < -PI {
            dphase += TWO_PI;
        }
        let domega = TWO_PI * (f_hi - f_lo) / self.config.sample_rate_hz;
        if abs_f64(domega) <= MIN_MAGNITUDE_FLOOR {
            return 0.0;
        }
        -dphase / domega
    }

    pub fn nominal_dc_group_delay_samples(&self) -> f64 {
        let scale = match self.config.tuning {
            TuningMode::DelayMatched => 1.0,
            TuningMode::MinusThreeDb => self.config.order.alpha_minus_three_db(),
        };
        let omega0_hz = self.config.cutoff_hz / scale;
        self.config.sample_rate_hz / (TWO_PI * omega0_hz)
    }

    pub fn analyze_passband_group_delay(
        &self,
        max_freq_hz: f64,
        points: usize,
    ) -> Result<GroupDelayAnalysis, BesselThomsonError> {
        let nyquist_limit = self.config.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !max_freq_hz.is_finite() || max_freq_hz <= 0.0 || max_freq_hz >= nyquist_limit || points < 2 {
            return Err(BesselThomsonError::InvalidAnalysisRange {
                max_freq_hz,
                points,
            });
        }
        let dc_delay = self.group_delay_samples(1.0);
        let mut max_dev = 0.0;
        for i in 0..points {
            let frac = (i as f64) / ((points - 1) as f64);
            let freq = 1.0 + frac * (max_freq_hz - 1.0);
            let dev = abs_f64(self.group_delay_samples(freq) - dc_delay);
            if dev > max_dev {
                max_dev = dev;
            }
        }
        let flatness_ratio = if abs_f64(dc_delay) > MIN_MAGNITUDE_FLOOR {
            max_dev / abs_f64(dc_delay)
        } else {
            0.0
        };
        Ok(GroupDelayAnalysis {
            dc_delay_samples: dc_delay,
            max_deviation_samples: max_dev,
            flatness_ratio,
            cutoff_mag_db: self.magnitude_db(self.config.cutoff_hz),
        })
    }
}

fn design_sections(config: BesselThomsonConfig) -> ([BesselSectionCoeffs; MAX_SECTIONS], usize) {
    let (sections, count) = analog_sections(config.order);
    let mut out = [BesselSectionCoeffs::identity(); MAX_SECTIONS];
    let warped_tan = tan_f64(PI * config.cutoff_hz / config.sample_rate_hz);
    let scale = match config.tuning {
        TuningMode::DelayMatched => 1.0,
        TuningMode::MinusThreeDb => config.order.alpha_minus_three_db(),
    };
    let c = match config.slope {
        FilterSlopeMode::LowPass => scale / warped_tan,
        FilterSlopeMode::HighPass => 1.0 / (scale * warped_tan),
    };

    for idx in 0..count {
        let sec = sections[idx];
        out[idx] = match (config.slope, sec.is_first_order) {
            (FilterSlopeMode::LowPass, true) => {
                let p = sec.d1;
                let denom = c + p;
                let b0 = p / denom;
                BesselSectionCoeffs {
                    b0,
                    b1: b0,
                    b2: 0.0,
                    a1: (p - c) / denom,
                    a2: 0.0,
                }
            }
            (FilterSlopeMode::LowPass, false) => {
                let c2 = c * c;
                let denom = c2 + sec.d1 * c + sec.d0;
                let b0 = sec.d0 / denom;
                BesselSectionCoeffs {
                    b0,
                    b1: 2.0 * b0,
                    b2: b0,
                    a1: 2.0 * (sec.d0 - c2) / denom,
                    a2: (c2 - sec.d1 * c + sec.d0) / denom,
                }
            }
            (FilterSlopeMode::HighPass, true) => {
                let q = 1.0 / sec.d1;
                let denom = c + q;
                let b0 = c / denom;
                BesselSectionCoeffs {
                    b0,
                    b1: -b0,
                    b2: 0.0,
                    a1: (q - c) / denom,
                    a2: 0.0,
                }
            }
            (FilterSlopeMode::HighPass, false) => {
                let q1 = sec.d1 / sec.d0;
                let q0 = 1.0 / sec.d0;
                let c2 = c * c;
                let denom = c2 + q1 * c + q0;
                let b0 = c2 / denom;
                BesselSectionCoeffs {
                    b0,
                    b1: -2.0 * b0,
                    b2: b0,
                    a1: 2.0 * (q0 - c2) / denom,
                    a2: (c2 - q1 * c + q0) / denom,
                }
            }
        };
    }
    (out, count)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 {
        -x
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let mut est = if x >= 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..32 {
        let next = 0.5 * (est + x / est);
        if abs_f64(next - est) <= 1.0e-15 * next {
            return next;
        }
        est = next;
    }
    est
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle;
    let k = floor_f64((x + PI) / TWO_PI);
    x -= k * TWO_PI;

    let mut sign_sin = 1.0;
    let mut sign_cos = 1.0;
    if x > HALF_PI {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        sign_cos = -1.0;
    }
    if x < 0.0 {
        x = -x;
        sign_sin = -1.0;
    }
    let swapped = x > QUARTER_PI;
    if swapped {
        x = HALF_PI - x;
    }

    let x2 = x * x;
    let s = x
        * (1.0
            - x2 * (1.0 / 6.0
                - x2 * (1.0 / 120.0
                    - x2 * (1.0 / 5_040.0
                        - x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    let c = 1.0
        - x2 * (0.5
            - x2 * (1.0 / 24.0
                - x2 * (1.0 / 720.0
                    - x2 * (1.0 / 40_320.0
                        - x2 * (1.0 / 3_628_800.0 - x2 / 479_001_600.0)))));

    if swapped {
        (sign_sin * c, sign_cos * s)
    } else {
        (sign_sin * s, sign_cos * c)
    }
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    s / c
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x {
        f - 1.0
    } else {
        f
    }
}

fn atan_unit(x: f64) -> f64 {
    let ax = abs_f64(x);
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    if ax > 1.0 {
        return sign * (HALF_PI - atan_unit(1.0 / ax));
    }
    let mut reduced = ax;
    let mut shift = 0.0;
    let threshold = 0.267_949_192_431_122_7;
    if reduced > threshold {
        let sqrt3 = 1.732_050_807_568_877_2;
        reduced = (reduced * sqrt3 - 1.0) / (reduced + sqrt3);
        shift = PI / 6.0;
    }
    let z2 = reduced * reduced;
    let poly = reduced
        * (1.0
            - z2 * (1.0 / 3.0
                - z2 * (1.0 / 5.0
                    - z2 * (1.0 / 7.0
                        - z2 * (1.0 / 9.0
                            - z2 * (1.0 / 11.0
                                - z2 * (1.0 / 13.0 - z2 / 15.0)))))));
    sign * (shift + poly)
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_unit(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_unit(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_unit(y / x) - PI
    } else if y > 0.0 {
        HALF_PI
    } else if y < 0.0 {
        -HALF_PI
    } else {
        0.0
    }
}

fn log10_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let mut v = x;
    let mut exp2 = 0.0;
    while v >= 2.0 {
        v *= 0.5;
        exp2 += 1.0;
    }
    while v < 1.0 {
        v *= 2.0;
        exp2 -= 1.0;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = 0.0;
    for k in 0..16 {
        sum += term / ((2 * k + 1) as f64);
        term *= t2;
    }
    let ln_x = 2.0 * sum + exp2 * LN_2;
    ln_x / LN_10
}

#[cfg(test)]
mod tests;
