#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = 2.0 * PI;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_2: f64 = 1.0 / LN_2;

const MAX_DELAY_SAMPLES: usize = 8_192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MAX_READ_DELAY_SAMPLES: f64 = (MAX_DELAY_SAMPLES - 4) as f64;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
const MIN_DELAY_MS: f64 = 0.0;
const MAX_DELAY_MS: f64 = 40.0;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 2.0;
const MIN_CROSSOVER_HZ: f64 = 80.0;
const MAX_CROSSOVER_HZ: f64 = 16_000.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const ENERGY_FLOOR: f64 = 1.0e-18;
const DB_FLOOR: f64 = -180.0;
const SAFETY_CEILING: f64 = 8.0;

#[inline]
fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[inline]
fn clamp_output(value: f64) -> f64 {
    flush_denormal(value).clamp(-SAFETY_CEILING, SAFETY_CEILING)
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    if !guess.is_finite() || guess <= 0.0 {
        guess = x;
    }
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

#[inline]
fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let k = floor_f64(angle / TWO_PI);
    let mut x = angle - k * TWO_PI;
    if x > PI {
        x -= TWO_PI;
    } else if x < -PI {
        x += TWO_PI;
    }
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
    let x2 = x * x;
    let sin_poly = 1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5_040.0
                    + x2 * (1.0 / 362_880.0
                        + x2 * (-1.0 / 39_916_800.0 + x2 * (1.0 / 6_227_020_800.0))))));
    let cos_poly = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0
                        + x2 * (-1.0 / 3_628_800.0 + x2 * (1.0 / 479_001_600.0))))));
    (sign_sin * x * sin_poly, sign_cos * cos_poly)
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    let k = round_f64(x * INV_LN_2);
    let r = x - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let k_int = k as i64;
    let biased = k_int + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::INFINITY;
    }
    let scale = f64::from_bits((biased as u64) << 52);
    sum * scale
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let y = (mant - 1.0) / (mant + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut sum = y;
    let mut k = 1;
    while k < 12 {
        power *= y2;
        sum += power / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (exp_unbiased as f64) * LN_2
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= ENERGY_FLOOR {
        return DB_FLOOR / 20.0;
    }
    ln_f64(x) / LN_10
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    exp_f64(db * (LN_10 / 20.0))
}

#[inline]
fn energy_to_db(energy: f64) -> f64 {
    if !energy.is_finite() || energy <= ENERGY_FLOOR {
        return DB_FLOOR;
    }
    (10.0 * log10_f64(energy)).max(DB_FLOOR)
}

#[inline]
fn one_pole_alpha(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped_hz = cutoff_hz.clamp(1.0, sample_rate_hz * 0.45);
    let omega = TWO_PI * clamped_hz / sample_rate_hz;
    let (s, c) = sin_cos_f64(omega);
    let _ = s;
    let alpha = 1.0 - exp_f64(-omega);
    let _ = c;
    alpha.clamp(1.0e-5, 0.9999)
}

#[inline]
fn exp_time_alpha(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (tau_ms.max(0.05) * 0.001 * sample_rate_hz.max(1.0)).max(1.0);
    (1.0 - exp_f64(-1.0 / samples)).clamp(1.0e-6, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HaasWidenerError {
    InvalidSampleRate { value_hz: f64 },
    InvalidDelayMs { value_ms: f64 },
    InvalidWidth { value: f64 },
    InvalidCrossoverHz { value_hz: f64 },
    InvalidCrossoverOrder { low_hz: f64, high_hz: f64 },
    InvalidHighProtectAmount { value: f64 },
    InvalidMix { value: f64 },
    InvalidOutputTrimDb { value_db: f64 },
    InvalidCorrelationThreshold { value: f64 },
    InvalidBlockLength { left: usize, right: usize },
    InvalidInterleavedLength { len: usize },
}

impl fmt::Display for HaasWidenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value_hz } => {
                write!(
                    f,
                    "采样率无效：{value_hz} Hz（需为有限数值且位于 8000 至 192000 Hz 之间）"
                )
            }
            Self::InvalidDelayMs { value_ms } => {
                write!(
                    f,
                    "哈斯微延时无效：{value_ms} ms（需为有限数值且位于 0 至 40 ms 之间）"
                )
            }
            Self::InvalidWidth { value } => {
                write!(
                    f,
                    "立体声宽度无效：{value}（需为有限数值且位于 0.0 至 2.0 之间）"
                )
            }
            Self::InvalidCrossoverHz { value_hz } => {
                write!(
                    f,
                    "分频频率无效：{value_hz} Hz（需为有限数值且位于 80 至 16000 Hz 之间）"
                )
            }
            Self::InvalidCrossoverOrder { low_hz, high_hz } => {
                write!(
                    f,
                    "分频点顺序无效：低频保护 {low_hz} Hz 必须小于高频保护 {high_hz} Hz"
                )
            }
            Self::InvalidHighProtectAmount { value } => {
                write!(
                    f,
                    "高频保护强度无效：{value}（需为有限数值且位于 0.0 至 1.0 之间）"
                )
            }
            Self::InvalidMix { value } => {
                write!(
                    f,
                    "干湿比无效：{value}（需为有限数值且位于 0.0 至 1.0 之间）"
                )
            }
            Self::InvalidOutputTrimDb { value_db } => {
                write!(
                    f,
                    "输出增益微调无效：{value_db} dB（需为有限数值且位于 -24 至 12 dB 之间）"
                )
            }
            Self::InvalidCorrelationThreshold { value } => {
                write!(
                    f,
                    "单声道相关性告警阈值无效：{value}（需为有限数值且位于 -1.0 至 1.0 之间）"
                )
            }
            Self::InvalidBlockLength { left, right } => {
                write!(f, "立体声块长度不一致：左声道 {left} 帧，右声道 {right} 帧")
            }
            Self::InvalidInterleavedLength { len } => {
                write!(f, "交错立体声缓冲区长度必须为偶数，当前为 {len}")
            }
        }
    }
}

impl Error for HaasWidenerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasDelaySide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HaasWidenerConfig {
    pub sample_rate_hz: f64,
    pub delay_ms: f64,
    pub delay_side: HaasDelaySide,
    pub width: f64,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub high_protect_amount: f64,
    pub mix: f64,
    pub polarity_invert_delayed: bool,
    pub output_trim_db: f64,
    pub correlation_alert_threshold: f64,
    pub auto_mono_guard: bool,
}

impl Default for HaasWidenerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            delay_ms: 12.0,
            delay_side: HaasDelaySide::Right,
            width: 1.0,
            low_crossover_hz: 180.0,
            high_crossover_hz: 6_500.0,
            high_protect_amount: 0.65,
            mix: 1.0,
            polarity_invert_delayed: false,
            output_trim_db: 0.0,
            correlation_alert_threshold: 0.0,
            auto_mono_guard: true,
        }
    }
}

impl HaasWidenerConfig {
    pub fn validate(&self) -> Result<(), HaasWidenerError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(HaasWidenerError::InvalidSampleRate {
                value_hz: self.sample_rate_hz,
            });
        }
        if !self.delay_ms.is_finite() || !(MIN_DELAY_MS..=MAX_DELAY_MS).contains(&self.delay_ms) {
            return Err(HaasWidenerError::InvalidDelayMs {
                value_ms: self.delay_ms,
            });
        }
        if !self.width.is_finite() || !(MIN_WIDTH..=MAX_WIDTH).contains(&self.width) {
            return Err(HaasWidenerError::InvalidWidth { value: self.width });
        }
        if !self.low_crossover_hz.is_finite()
            || !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&self.low_crossover_hz)
        {
            return Err(HaasWidenerError::InvalidCrossoverHz {
                value_hz: self.low_crossover_hz,
            });
        }
        if !self.high_crossover_hz.is_finite()
            || !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&self.high_crossover_hz)
        {
            return Err(HaasWidenerError::InvalidCrossoverHz {
                value_hz: self.high_crossover_hz,
            });
        }
        if self.low_crossover_hz >= self.high_crossover_hz {
            return Err(HaasWidenerError::InvalidCrossoverOrder {
                low_hz: self.low_crossover_hz,
                high_hz: self.high_crossover_hz,
            });
        }
        if !self.high_protect_amount.is_finite() || !(0.0..=1.0).contains(&self.high_protect_amount)
        {
            return Err(HaasWidenerError::InvalidHighProtectAmount {
                value: self.high_protect_amount,
            });
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(HaasWidenerError::InvalidMix { value: self.mix });
        }
        if !self.output_trim_db.is_finite()
            || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&self.output_trim_db)
        {
            return Err(HaasWidenerError::InvalidOutputTrimDb {
                value_db: self.output_trim_db,
            });
        }
        if !self.correlation_alert_threshold.is_finite()
            || !(-1.0..=1.0).contains(&self.correlation_alert_threshold)
        {
            return Err(HaasWidenerError::InvalidCorrelationThreshold {
                value: self.correlation_alert_threshold,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HaasWidenerTelemetry {
    pub correlation: f64,
    pub min_correlation: f64,
    pub mono_sum_energy_db: f64,
    pub stereo_width_ratio: f64,
    pub active_delay_samples: f64,
    pub auto_guard_gain: f64,
    pub low_correlation_alert: bool,
    pub processed_frames: u64,
}

impl Default for HaasWidenerTelemetry {
    fn default() -> Self {
        Self {
            correlation: 1.0,
            min_correlation: 1.0,
            mono_sum_energy_db: DB_FLOOR,
            stereo_width_ratio: 0.0,
            active_delay_samples: 0.0,
            auto_guard_gain: 1.0,
            low_correlation_alert: false,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ThreeBandSplitter {
    low_alpha: f64,
    high_alpha: f64,
    low_state: f64,
    mid_state: f64,
}

impl ThreeBandSplitter {
    fn new(low_hz: f64, high_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            low_alpha: one_pole_alpha(low_hz, sample_rate_hz),
            high_alpha: one_pole_alpha(high_hz, sample_rate_hz),
            low_state: 0.0,
            mid_state: 0.0,
        }
    }

    fn set_crossovers(&mut self, low_hz: f64, high_hz: f64, sample_rate_hz: f64) {
        self.low_alpha = one_pole_alpha(low_hz, sample_rate_hz);
        self.high_alpha = one_pole_alpha(high_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.low_state = 0.0;
        self.mid_state = 0.0;
    }

    #[inline]
    fn split(&mut self, input: f64) -> (f64, f64, f64) {
        let x = flush_denormal(input);
        self.low_state = flush_denormal(self.low_state + self.low_alpha * (x - self.low_state));
        let low = self.low_state;
        let rest = x - low;
        self.mid_state = flush_denormal(self.mid_state + self.high_alpha * (rest - self.mid_state));
        let mid = self.mid_state;
        let high = rest - mid;
        (low, mid, high)
    }
}

#[derive(Debug, Clone)]
struct FractionalDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
        }
    }

    fn clear(&mut self) {
        let mut idx = 0;
        while idx < MAX_DELAY_SAMPLES {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_idx = 0;
    }

    #[inline]
    fn write(&mut self, sample: f64) {
        self.buffer[self.write_idx] = flush_denormal(sample) as f32;
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    #[inline]
    fn read_cubic(&self, delay_samples: f64) -> f64 {
        let clamped = delay_samples.clamp(0.0, MAX_READ_DELAY_SAMPLES);
        let int_part = clamped as usize;
        let frac = clamped - (int_part as f64);

        let base = (self.write_idx + MAX_DELAY_SAMPLES - 1 - int_part) & DELAY_MASK;
        let i0 = (base + 1) & DELAY_MASK;
        let i1 = base;
        let i2 = (base + MAX_DELAY_SAMPLES - 1) & DELAY_MASK;
        let i3 = (base + MAX_DELAY_SAMPLES - 2) & DELAY_MASK;

        let y0 = self.buffer[i0] as f64;
        let y1 = self.buffer[i1] as f64;
        let y2 = self.buffer[i2] as f64;
        let y3 = self.buffer[i3] as f64;

        if int_part == 0 && frac <= 1.0e-9 {
            return y1;
        }

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone, Copy)]
struct StereoCorrelationMonitor {
    alpha: f64,
    sum_lr: f64,
    sum_ll: f64,
    sum_rr: f64,
    sum_mid: f64,
    sum_side: f64,
    current_corr: f64,
    min_corr: f64,
    has_signal: bool,
}

impl StereoCorrelationMonitor {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            alpha: exp_time_alpha(80.0, sample_rate_hz),
            sum_lr: 0.0,
            sum_ll: 0.0,
            sum_rr: 0.0,
            sum_mid: 0.0,
            sum_side: 0.0,
            current_corr: 1.0,
            min_corr: 1.0,
            has_signal: false,
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.alpha = exp_time_alpha(80.0, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.sum_lr = 0.0;
        self.sum_ll = 0.0;
        self.sum_rr = 0.0;
        self.sum_mid = 0.0;
        self.sum_side = 0.0;
        self.current_corr = 1.0;
        self.min_corr = 1.0;
        self.has_signal = false;
    }

    #[inline]
    fn update(&mut self, left: f64, right: f64) -> (f64, f64, f64) {
        let a = self.alpha;
        self.sum_lr = flush_denormal(self.sum_lr + a * (left * right - self.sum_lr));
        self.sum_ll = flush_denormal(self.sum_ll + a * (left * left - self.sum_ll));
        self.sum_rr = flush_denormal(self.sum_rr + a * (right * right - self.sum_rr));

        let mid = 0.5 * (left + right);
        let side = 0.5 * (left - right);
        let mid_e = mid * mid;
        let side_e = side * side;
        self.sum_mid = flush_denormal(self.sum_mid + a * (mid_e - self.sum_mid));
        self.sum_side = flush_denormal(self.sum_side + a * (side_e - self.sum_side));

        let denom = sqrt_f64(self.sum_ll * self.sum_rr);
        if denom > ENERGY_FLOOR {
            let corr = (self.sum_lr / denom).clamp(-1.0, 1.0);
            self.current_corr = corr;
            if !self.has_signal || corr < self.min_corr {
                self.min_corr = corr;
                self.has_signal = true;
            }
        }
        let width_ratio = if self.sum_mid + self.sum_side > ENERGY_FLOOR {
            (self.sum_side / (self.sum_mid + self.sum_side)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (self.current_corr, self.sum_mid, width_ratio)
    }
}

#[derive(Debug, Clone)]
pub struct HaasWidenerProcessor {
    config: HaasWidenerConfig,
    splitter_left: ThreeBandSplitter,
    splitter_right: ThreeBandSplitter,
    delay_mid: FractionalDelayLine,
    delay_high: FractionalDelayLine,
    monitor: StereoCorrelationMonitor,
    delay_smooth_alpha: f64,
    gain_smooth_alpha: f64,
    current_delay_samples: f64,
    target_delay_samples: f64,
    current_guard_gain: f64,
    output_gain_linear: f64,
    last_telemetry: HaasWidenerTelemetry,
}

impl HaasWidenerProcessor {
    pub fn new(config: HaasWidenerConfig) -> Result<Self, HaasWidenerError> {
        config.validate()?;
        let target_delay_samples =
            (config.delay_ms * 0.001 * config.sample_rate_hz).clamp(0.0, MAX_READ_DELAY_SAMPLES);
        let output_gain_linear = db_to_linear(config.output_trim_db);
        Ok(Self {
            config,
            splitter_left: ThreeBandSplitter::new(
                config.low_crossover_hz,
                config.high_crossover_hz,
                config.sample_rate_hz,
            ),
            splitter_right: ThreeBandSplitter::new(
                config.low_crossover_hz,
                config.high_crossover_hz,
                config.sample_rate_hz,
            ),
            delay_mid: FractionalDelayLine::new(),
            delay_high: FractionalDelayLine::new(),
            monitor: StereoCorrelationMonitor::new(config.sample_rate_hz),
            delay_smooth_alpha: exp_time_alpha(12.0, config.sample_rate_hz),
            gain_smooth_alpha: exp_time_alpha(15.0, config.sample_rate_hz),
            current_delay_samples: target_delay_samples,
            target_delay_samples,
            current_guard_gain: 1.0,
            output_gain_linear,
            last_telemetry: HaasWidenerTelemetry {
                active_delay_samples: target_delay_samples,
                ..HaasWidenerTelemetry::default()
            },
        })
    }

    pub fn set_config(&mut self, config: HaasWidenerConfig) -> Result<(), HaasWidenerError> {
        config.validate()?;
        self.config = config;
        self.splitter_left.set_crossovers(
            config.low_crossover_hz,
            config.high_crossover_hz,
            config.sample_rate_hz,
        );
        self.splitter_right.set_crossovers(
            config.low_crossover_hz,
            config.high_crossover_hz,
            config.sample_rate_hz,
        );
        self.monitor.set_sample_rate(config.sample_rate_hz);
        self.delay_smooth_alpha = exp_time_alpha(12.0, config.sample_rate_hz);
        self.gain_smooth_alpha = exp_time_alpha(15.0, config.sample_rate_hz);
        self.target_delay_samples =
            (config.delay_ms * 0.001 * config.sample_rate_hz).clamp(0.0, MAX_READ_DELAY_SAMPLES);
        self.output_gain_linear = db_to_linear(config.output_trim_db);
        Ok(())
    }

    #[inline]
    pub fn config(&self) -> HaasWidenerConfig {
        self.config
    }

    #[inline]
    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn reset(&mut self) {
        self.splitter_left.reset();
        self.splitter_right.reset();
        self.delay_mid.clear();
        self.delay_high.clear();
        self.monitor.reset();
        self.current_delay_samples = self.target_delay_samples;
        self.current_guard_gain = 1.0;
        self.last_telemetry = HaasWidenerTelemetry {
            active_delay_samples: self.target_delay_samples,
            ..HaasWidenerTelemetry::default()
        };
    }

    #[inline]
    pub fn telemetry(&self) -> HaasWidenerTelemetry {
        self.last_telemetry
    }

    #[inline]
    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = flush_denormal(left);
        let dry_r = flush_denormal(right);

        self.current_delay_samples +=
            self.delay_smooth_alpha * (self.target_delay_samples - self.current_delay_samples);

        let (low_l, mid_l, high_l) = self.splitter_left.split(dry_l);
        let (low_r, mid_r, high_r) = self.splitter_right.split(dry_r);

        let low_mono = 0.5 * (low_l + low_r);
        let polarity = if self.config.polarity_invert_delayed {
            -1.0
        } else {
            1.0
        };
        let high_delay_wet = 1.0 - self.config.high_protect_amount;

        let (mid_out_l, mid_out_r, high_out_l, high_out_r) = match self.config.delay_side {
            HaasDelaySide::Right => {
                self.delay_mid.write(mid_r);
                self.delay_high.write(high_r);
                let delayed_mid = polarity * self.delay_mid.read_cubic(self.current_delay_samples);
                let delayed_high =
                    polarity * self.delay_high.read_cubic(self.current_delay_samples);
                let guarded_high_r = high_r + high_delay_wet * (delayed_high - high_r);
                (mid_l, delayed_mid, high_l, guarded_high_r)
            }
            HaasDelaySide::Left => {
                self.delay_mid.write(mid_l);
                self.delay_high.write(high_l);
                let delayed_mid = polarity * self.delay_mid.read_cubic(self.current_delay_samples);
                let delayed_high =
                    polarity * self.delay_high.read_cubic(self.current_delay_samples);
                let guarded_high_l = high_l + high_delay_wet * (delayed_high - high_l);
                (delayed_mid, mid_r, guarded_high_l, high_r)
            }
        };

        let raw_wet_l = low_mono + mid_out_l + high_out_l;
        let raw_wet_r = low_mono + mid_out_r + high_out_r;

        let mid_sum = 0.5 * (raw_wet_l + raw_wet_r);
        let side_diff = 0.5 * (raw_wet_l - raw_wet_r);

        let effective_width = self.config.width * self.current_guard_gain;
        let wide_l = mid_sum + side_diff * effective_width;
        let wide_r = mid_sum - side_diff * effective_width;

        let mix = self.config.mix;
        let out_l = clamp_output((dry_l + mix * (wide_l - dry_l)) * self.output_gain_linear);
        let out_r = clamp_output((dry_r + mix * (wide_r - dry_r)) * self.output_gain_linear);

        let (corr, mid_energy, width_ratio) = self.monitor.update(out_l, out_r);
        let low_corr_alert = corr < self.config.correlation_alert_threshold;

        let target_guard = if self.config.auto_mono_guard && low_corr_alert {
            let deficit = (self.config.correlation_alert_threshold - corr).clamp(0.0, 2.0);
            (1.0 - deficit * 0.65).clamp(0.25, 1.0)
        } else {
            1.0
        };
        self.current_guard_gain +=
            self.gain_smooth_alpha * (target_guard - self.current_guard_gain);

        let processed_frames = self.last_telemetry.processed_frames.saturating_add(1);
        self.last_telemetry = HaasWidenerTelemetry {
            correlation: corr,
            min_correlation: self.monitor.min_corr,
            mono_sum_energy_db: energy_to_db(mid_energy),
            stereo_width_ratio: width_ratio,
            active_delay_samples: self.current_delay_samples,
            auto_guard_gain: self.current_guard_gain,
            low_correlation_alert: low_corr_alert,
            processed_frames,
        };

        (out_l, out_r)
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HaasWidenerError> {
        if left.len() != right.len() {
            return Err(HaasWidenerError::InvalidBlockLength {
                left: left.len(),
                right: right.len(),
            });
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx] as f64, right[idx] as f64);
            left[idx] = out_l as f32;
            right[idx] = out_r as f32;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_f32(&mut self, buffer: &mut [f32]) -> Result<(), HaasWidenerError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(HaasWidenerError::InvalidInterleavedLength { len: buffer.len() });
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_sample(buffer[idx] as f64, buffer[idx + 1] as f64);
            buffer[idx] = out_l as f32;
            buffer[idx + 1] = out_r as f32;
            idx += 2;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
