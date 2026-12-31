use core::f64::consts::{FRAC_1_SQRT_2, PI};
use core::fmt;

#[cfg(test)]
mod tests;

pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_CROSSOVER_HZ: f32 = 20.0;
pub const DEFAULT_LOW_MID_HZ: f32 = 250.0;
pub const DEFAULT_MID_HIGH_HZ: f32 = 4_000.0;
pub const DEFAULT_MONO_MAKER_HZ: f32 = 120.0;
pub const MIN_WIDTH: f32 = 0.0;
pub const MAX_WIDTH: f32 = 3.0;
pub const MIN_GAIN_DB: f32 = -24.0;
pub const MAX_GAIN_DB: f32 = 24.0;
pub const MIN_SMOOTHING_MS: f32 = 0.0;
pub const MAX_SMOOTHING_MS: f32 = 500.0;
pub const DEFAULT_SMOOTHING_MS: f32 = 10.0;
pub const DEFAULT_CORRELATION_WINDOW_SAMPLES: usize = 256;
pub const MAX_CORRELATION_WINDOW_SAMPLES: usize = 512;
pub const BAND_COUNT: usize = 3;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-20;
const DENORMAL_FLUSH_THRESHOLD_F64: f64 = 1.0e-30;
const ENERGY_EPSILON_F64: f64 = 1.0e-24;
const NYQUIST_SAFETY_RATIO: f32 = 0.45;
const RECOMPUTE_INTERVAL_SAMPLES: u32 = 1_024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoBandIndex {
    Low = 0,
    Mid = 1,
    High = 2,
}

impl StereoBandIndex {
    pub const ALL: [Self; BAND_COUNT] = [Self::Low, Self::Mid, Self::High];

    #[must_use]
    pub const fn as_usize(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低频段",
            Self::Mid => "中频段",
            Self::High => "高频段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandStereoParams {
    pub width: f32,
    pub mid_gain_db: f32,
    pub side_gain_db: f32,
    pub solo: bool,
    pub bypass: bool,
}

impl Default for BandStereoParams {
    fn default() -> Self {
        Self {
            width: 1.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            solo: false,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoImagerConfig {
    pub sample_rate_hz: f32,
    pub low_mid_crossover_hz: f32,
    pub mid_high_crossover_hz: f32,
    pub low_mono_maker_enabled: bool,
    pub low_mono_maker_hz: f32,
    pub correlation_window_samples: usize,
    pub smoothing_ms: f32,
    pub bypass: bool,
    pub bands: [BandStereoParams; BAND_COUNT],
}

impl Default for StereoImagerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            low_mid_crossover_hz: DEFAULT_LOW_MID_HZ,
            mid_high_crossover_hz: DEFAULT_MID_HIGH_HZ,
            low_mono_maker_enabled: true,
            low_mono_maker_hz: DEFAULT_MONO_MAKER_HZ,
            correlation_window_samples: DEFAULT_CORRELATION_WINDOW_SAMPLES,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            bypass: false,
            bands: [BandStereoParams::default(); BAND_COUNT],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StereoImagerError {
    InvalidSampleRate {
        value: f32,
    },
    InvalidCrossoverFrequencies {
        low_mid_hz: f32,
        mid_high_hz: f32,
        max_hz: f32,
    },
    InvalidMonoMakerFrequency {
        value: f32,
        max_hz: f32,
    },
    InvalidBandWidth {
        band_label: &'static str,
        value: f32,
    },
    InvalidBandGainDb {
        band_label: &'static str,
        channel_label: &'static str,
        value: f32,
    },
    InvalidCorrelationWindow {
        value: usize,
        max: usize,
    },
    InvalidSmoothingMs {
        value: f32,
    },
    BufferLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
}

impl fmt::Display for StereoImagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率无效：必须为有限正数且位于 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 范围内，当前值为 {value}"
                )
            }
            Self::InvalidCrossoverFrequencies {
                low_mid_hz,
                mid_high_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "分频点无效：需满足 {MIN_CROSSOVER_HZ} Hz <= 低中分频点 < 中高频分频点 <= {max_hz:.1} Hz（当前为 {low_mid_hz} / {mid_high_hz}）"
                )
            }
            Self::InvalidMonoMakerFrequency { value, max_hz } => {
                write!(
                    f,
                    "低频单声道收束频率无效：需为有限数且位于 {MIN_CROSSOVER_HZ} 至 {max_hz:.1} Hz 范围内，当前值为 {value}"
                )
            }
            Self::InvalidBandWidth { band_label, value } => {
                write!(
                    f,
                    "{band_label}立体声宽度无效：需为有限数且位于 {MIN_WIDTH} 至 {MAX_WIDTH} 范围内，当前值为 {value}"
                )
            }
            Self::InvalidBandGainDb {
                band_label,
                channel_label,
                value,
            } => {
                write!(
                    f,
                    "{band_label}{channel_label}增益无效：需为有限数且位于 {MIN_GAIN_DB} 至 {MAX_GAIN_DB} dB 范围内，当前值为 {value}"
                )
            }
            Self::InvalidCorrelationWindow { value, max } => {
                write!(
                    f,
                    "相位相关性滑窗长度无效：需位于 1 至 {max} 采样点之间，当前值为 {value}"
                )
            }
            Self::InvalidSmoothingMs { value } => {
                write!(
                    f,
                    "参数平滑时间常数无效：需为有限数且位于 {MIN_SMOOTHING_MS} 至 {MAX_SMOOTHING_MS} ms 范围内，当前值为 {value}"
                )
            }
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "立体声缓冲长度不一致：左声道为 {left_len}，右声道为 {right_len}"
                )
            }
        }
    }
}

impl std::error::Error for StereoImagerError {}

impl StereoImagerConfig {
    pub fn validate(&self) -> Result<(), StereoImagerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(StereoImagerError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }

        let max_hz = self.sample_rate_hz * NYQUIST_SAFETY_RATIO;
        if !self.low_mid_crossover_hz.is_finite()
            || !self.mid_high_crossover_hz.is_finite()
            || self.low_mid_crossover_hz < MIN_CROSSOVER_HZ
            || self.mid_high_crossover_hz > max_hz
            || self.low_mid_crossover_hz >= self.mid_high_crossover_hz
        {
            return Err(StereoImagerError::InvalidCrossoverFrequencies {
                low_mid_hz: self.low_mid_crossover_hz,
                mid_high_hz: self.mid_high_crossover_hz,
                max_hz,
            });
        }

        if !self.low_mono_maker_hz.is_finite()
            || self.low_mono_maker_hz < MIN_CROSSOVER_HZ
            || self.low_mono_maker_hz > max_hz
        {
            return Err(StereoImagerError::InvalidMonoMakerFrequency {
                value: self.low_mono_maker_hz,
                max_hz,
            });
        }

        if self.correlation_window_samples == 0
            || self.correlation_window_samples > MAX_CORRELATION_WINDOW_SAMPLES
        {
            return Err(StereoImagerError::InvalidCorrelationWindow {
                value: self.correlation_window_samples,
                max: MAX_CORRELATION_WINDOW_SAMPLES,
            });
        }

        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(StereoImagerError::InvalidSmoothingMs {
                value: self.smoothing_ms,
            });
        }

        for band in StereoBandIndex::ALL {
            let params = self.bands[band.as_usize()];
            let label = band.label_zh();
            if !params.width.is_finite() || params.width < MIN_WIDTH || params.width > MAX_WIDTH {
                return Err(StereoImagerError::InvalidBandWidth {
                    band_label: label,
                    value: params.width,
                });
            }
            if !params.mid_gain_db.is_finite()
                || params.mid_gain_db < MIN_GAIN_DB
                || params.mid_gain_db > MAX_GAIN_DB
            {
                return Err(StereoImagerError::InvalidBandGainDb {
                    band_label: label,
                    channel_label: "中置",
                    value: params.mid_gain_db,
                });
            }
            if !params.side_gain_db.is_finite()
                || params.side_gain_db < MIN_GAIN_DB
                || params.side_gain_db > MAX_GAIN_DB
            {
                return Err(StereoImagerError::InvalidBandGainDb {
                    band_label: label,
                    channel_label: "侧边",
                    value: params.side_gain_db,
                });
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BandTelemetry {
    pub correlation: f32,
    pub mid_rms: f32,
    pub side_rms: f32,
    pub width_ratio: f32,
    pub balance: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StereoImagerTelemetry {
    pub bands: [BandTelemetry; BAND_COUNT],
    pub output_correlation: f32,
    pub output_mid_rms: f32,
    pub output_side_rms: f32,
    pub sanitized_sample_count: u64,
}

#[inline]
#[must_use]
pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        return (0.0, sample != 0.0);
    }
    (sample, false)
}

#[inline]
#[must_use]
fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
#[must_use]
pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    let clamped = db.clamp(MIN_GAIN_DB, MAX_GAIN_DB);
    10.0_f64.powf(f64::from(clamped) / 20.0) as f32
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn butterworth_lowpass(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let omega = 2.0 * PI * f64::from(cutoff_hz) / f64::from(sample_rate_hz);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_highpass(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let omega = 2.0 * PI * f64::from(cutoff_hz) / f64::from(sample_rate_hz);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * inv_a0,
            b1: (-one_plus_cos) * inv_a0,
            b2: (one_plus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_allpass(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let omega = 2.0 * PI * f64::from(cutoff_hz) / f64::from(sample_rate_hz);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    s1: f64,
    s2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let y = coeffs.b0 * input + self.s1;
        self.s1 = sanitize_f64(coeffs.b1 * input - coeffs.a1 * y + self.s2);
        self.s2 = sanitize_f64(coeffs.b2 * input - coeffs.a2 * y);
        sanitize_f64(y)
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Filter {
    coeffs: BiquadCoeffs,
    stage1: BiquadState,
    stage2: BiquadState,
}

impl Lr4Filter {
    const fn identity() -> Self {
        Self {
            coeffs: BiquadCoeffs::identity(),
            stage1: BiquadState { s1: 0.0, s2: 0.0 },
            stage2: BiquadState { s1: 0.0, s2: 0.0 },
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let mid = self.stage1.process(input, &self.coeffs);
        self.stage2.process(mid, &self.coeffs)
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct SlidingWindowMeter {
    left_ring: [f32; MAX_CORRELATION_WINDOW_SAMPLES],
    right_ring: [f32; MAX_CORRELATION_WINDOW_SAMPLES],
    window_len: usize,
    cursor: usize,
    filled: usize,
    sum_ll: f64,
    sum_rr: f64,
    sum_lr: f64,
    sum_mm: f64,
    sum_ss: f64,
    updates_since_recompute: u32,
}

impl SlidingWindowMeter {
    const fn new(window_len: usize) -> Self {
        Self {
            left_ring: [0.0; MAX_CORRELATION_WINDOW_SAMPLES],
            right_ring: [0.0; MAX_CORRELATION_WINDOW_SAMPLES],
            window_len,
            cursor: 0,
            filled: 0,
            sum_ll: 0.0,
            sum_rr: 0.0,
            sum_lr: 0.0,
            sum_mm: 0.0,
            sum_ss: 0.0,
            updates_since_recompute: 0,
        }
    }

    fn set_window_len(&mut self, window_len: usize) {
        let clamped = window_len.clamp(1, MAX_CORRELATION_WINDOW_SAMPLES);
        if clamped != self.window_len {
            self.window_len = clamped;
            self.reset();
        }
    }

    fn reset(&mut self) {
        self.left_ring.fill(0.0);
        self.right_ring.fill(0.0);
        self.cursor = 0;
        self.filled = 0;
        self.sum_ll = 0.0;
        self.sum_rr = 0.0;
        self.sum_lr = 0.0;
        self.sum_mm = 0.0;
        self.sum_ss = 0.0;
        self.updates_since_recompute = 0;
    }

    #[inline]
    fn push(&mut self, left: f32, right: f32) {
        let idx = self.cursor;
        if self.filled == self.window_len {
            let old_l = f64::from(self.left_ring[idx]);
            let old_r = f64::from(self.right_ring[idx]);
            let old_m = 0.5 * (old_l + old_r);
            let old_s = 0.5 * (old_l - old_r);
            self.sum_ll -= old_l * old_l;
            self.sum_rr -= old_r * old_r;
            self.sum_lr -= old_l * old_r;
            self.sum_mm -= old_m * old_m;
            self.sum_ss -= old_s * old_s;
        } else {
            self.filled += 1;
        }

        self.left_ring[idx] = left;
        self.right_ring[idx] = right;

        let new_l = f64::from(left);
        let new_r = f64::from(right);
        let new_m = 0.5 * (new_l + new_r);
        let new_s = 0.5 * (new_l - new_r);
        self.sum_ll += new_l * new_l;
        self.sum_rr += new_r * new_r;
        self.sum_lr += new_l * new_r;
        self.sum_mm += new_m * new_m;
        self.sum_ss += new_s * new_s;

        self.cursor += 1;
        if self.cursor >= self.window_len {
            self.cursor = 0;
        }

        self.updates_since_recompute += 1;
        if self.updates_since_recompute >= RECOMPUTE_INTERVAL_SAMPLES {
            self.recompute();
        }
    }

    fn recompute(&mut self) {
        let mut sum_ll = 0.0_f64;
        let mut sum_rr = 0.0_f64;
        let mut sum_lr = 0.0_f64;
        let mut sum_mm = 0.0_f64;
        let mut sum_ss = 0.0_f64;
        for i in 0..self.filled {
            let l = f64::from(self.left_ring[i]);
            let r = f64::from(self.right_ring[i]);
            let m = 0.5 * (l + r);
            let s = 0.5 * (l - r);
            sum_ll += l * l;
            sum_rr += r * r;
            sum_lr += l * r;
            sum_mm += m * m;
            sum_ss += s * s;
        }
        self.sum_ll = sum_ll;
        self.sum_rr = sum_rr;
        self.sum_lr = sum_lr;
        self.sum_mm = sum_mm;
        self.sum_ss = sum_ss;
        self.updates_since_recompute = 0;
    }

    #[must_use]
    fn snapshot(&self) -> BandTelemetry {
        if self.filled == 0 {
            return BandTelemetry::default();
        }
        let inv_n = 1.0 / (self.filled as f64);
        let ll = self.sum_ll.max(0.0);
        let rr = self.sum_rr.max(0.0);
        let mm = self.sum_mm.max(0.0);
        let ss = self.sum_ss.max(0.0);

        let corr_denom = (ll * rr).sqrt();
        let correlation = if corr_denom > ENERGY_EPSILON_F64 {
            (self.sum_lr / corr_denom).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };

        let left_rms = (ll * inv_n).sqrt();
        let right_rms = (rr * inv_n).sqrt();
        let mid_rms = (mm * inv_n).sqrt();
        let side_rms = (ss * inv_n).sqrt();

        let ms_sum = mid_rms + side_rms;
        let width_ratio = if ms_sum > 1.0e-12 {
            (side_rms / ms_sum).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        let lr_sum = left_rms + right_rms;
        let balance = if lr_sum > 1.0e-12 {
            ((right_rms - left_rms) / lr_sum).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };

        BandTelemetry {
            correlation,
            mid_rms: sanitize_f64(mid_rms) as f32,
            side_rms: sanitize_f64(side_rms) as f32,
            width_ratio,
            balance,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    const fn new(initial: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: 0.0,
        }
    }

    fn set_smoothing_ms(&mut self, smoothing_ms: f32, sample_rate_hz: f32) {
        if smoothing_ms <= 0.0 {
            self.coeff = 0.0;
        } else {
            let tau_samples = (f64::from(smoothing_ms) * 0.001) * f64::from(sample_rate_hz);
            self.coeff = (-1.0 / tau_samples.max(1.0)).exp() as f32;
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
        if self.coeff == 0.0 {
            self.current = target;
        }
    }

    fn snap_to_target(&mut self) {
        self.current = self.target;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        if self.coeff == 0.0 {
            self.current = self.target;
        } else {
            self.current = self.target + self.coeff * (self.current - self.target);
            if (self.current - self.target).abs() < 1.0e-7 {
                self.current = self.target;
            }
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct BandCrossovers {
    low_lp: Lr4Filter,
    mid_high_hp: Lr4Filter,
    low_phase_ap_coeffs: BiquadCoeffs,
    low_phase_ap_state: BiquadState,
    mid_lp: Lr4Filter,
    high_hp: Lr4Filter,
    mono_maker_lp: Lr4Filter,
    mono_maker_hp: Lr4Filter,
}

impl BandCrossovers {
    const fn new() -> Self {
        Self {
            low_lp: Lr4Filter::identity(),
            mid_high_hp: Lr4Filter::identity(),
            low_phase_ap_coeffs: BiquadCoeffs::identity(),
            low_phase_ap_state: BiquadState { s1: 0.0, s2: 0.0 },
            mid_lp: Lr4Filter::identity(),
            high_hp: Lr4Filter::identity(),
            mono_maker_lp: Lr4Filter::identity(),
            mono_maker_hp: Lr4Filter::identity(),
        }
    }

    fn configure(
        &mut self,
        sample_rate_hz: f32,
        low_mid_hz: f32,
        mid_high_hz: f32,
        mono_maker_hz: f32,
    ) {
        let low_lp = BiquadCoeffs::butterworth_lowpass(low_mid_hz, sample_rate_hz);
        let low_hp = BiquadCoeffs::butterworth_highpass(low_mid_hz, sample_rate_hz);
        let high_lp = BiquadCoeffs::butterworth_lowpass(mid_high_hz, sample_rate_hz);
        let high_hp = BiquadCoeffs::butterworth_highpass(mid_high_hz, sample_rate_hz);
        let ap = BiquadCoeffs::butterworth_allpass(mid_high_hz, sample_rate_hz);
        let mono_lp = BiquadCoeffs::butterworth_lowpass(mono_maker_hz, sample_rate_hz);
        let mono_hp = BiquadCoeffs::butterworth_highpass(mono_maker_hz, sample_rate_hz);

        self.low_lp.set_coeffs(low_lp);
        self.mid_high_hp.set_coeffs(low_hp);
        self.low_phase_ap_coeffs = ap;
        self.mid_lp.set_coeffs(high_lp);
        self.high_hp.set_coeffs(high_hp);
        self.mono_maker_lp.set_coeffs(mono_lp);
        self.mono_maker_hp.set_coeffs(mono_hp);
    }

    #[inline]
    fn split(&mut self, input: f64) -> [f64; BAND_COUNT] {
        let raw_low = self.low_lp.process(input);
        let low = self
            .low_phase_ap_state
            .process(raw_low, &self.low_phase_ap_coeffs);
        let mid_high = self.mid_high_hp.process(input);
        let mid = self.mid_lp.process(mid_high);
        let high = self.high_hp.process(mid_high);
        [low, mid, high]
    }

    #[inline]
    fn split_mono_maker(&mut self, input: f64) -> (f64, f64) {
        let low = self.mono_maker_lp.process(input);
        let high = self.mono_maker_hp.process(input);
        (low, high)
    }

    fn reset(&mut self) {
        self.low_lp.reset();
        self.mid_high_hp.reset();
        self.low_phase_ap_state.reset();
        self.mid_lp.reset();
        self.high_hp.reset();
        self.mono_maker_lp.reset();
        self.mono_maker_hp.reset();
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoImagerMsDsp {
    config: StereoImagerConfig,
    left_xover: BandCrossovers,
    right_xover: BandCrossovers,
    width_smoothers: [OnePoleSmoother; BAND_COUNT],
    mid_gain_smoothers: [OnePoleSmoother; BAND_COUNT],
    side_gain_smoothers: [OnePoleSmoother; BAND_COUNT],
    band_meters: [SlidingWindowMeter; BAND_COUNT],
    output_meter: SlidingWindowMeter,
    sanitized_sample_count: u64,
}

impl StereoImagerMsDsp {
    pub fn new(config: StereoImagerConfig) -> Result<Self, StereoImagerError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            left_xover: BandCrossovers::new(),
            right_xover: BandCrossovers::new(),
            width_smoothers: [OnePoleSmoother::new(1.0); BAND_COUNT],
            mid_gain_smoothers: [OnePoleSmoother::new(1.0); BAND_COUNT],
            side_gain_smoothers: [OnePoleSmoother::new(1.0); BAND_COUNT],
            band_meters: [SlidingWindowMeter::new(config.correlation_window_samples); BAND_COUNT],
            output_meter: SlidingWindowMeter::new(config.correlation_window_samples),
            sanitized_sample_count: 0,
        };
        dsp.apply_coefficients_and_targets(true);
        Ok(dsp)
    }

    #[must_use]
    pub const fn config(&self) -> StereoImagerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: StereoImagerConfig) -> Result<(), StereoImagerError> {
        config.validate()?;
        let sample_rate_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 0.0;
        let xover_changed = (config.low_mid_crossover_hz - self.config.low_mid_crossover_hz).abs()
            > 0.0
            || (config.mid_high_crossover_hz - self.config.mid_high_crossover_hz).abs() > 0.0
            || (config.low_mono_maker_hz - self.config.low_mono_maker_hz).abs() > 0.0;
        self.config = config;
        if sample_rate_changed || xover_changed {
            self.left_xover.configure(
                config.sample_rate_hz,
                config.low_mid_crossover_hz,
                config.mid_high_crossover_hz,
                config.low_mono_maker_hz,
            );
            self.right_xover.configure(
                config.sample_rate_hz,
                config.low_mid_crossover_hz,
                config.mid_high_crossover_hz,
                config.low_mono_maker_hz,
            );
        }
        for meter in &mut self.band_meters {
            meter.set_window_len(config.correlation_window_samples);
        }
        self.output_meter
            .set_window_len(config.correlation_window_samples);
        self.apply_coefficients_and_targets(false);
        Ok(())
    }

    pub fn set_band_params(
        &mut self,
        band: StereoBandIndex,
        params: BandStereoParams,
    ) -> Result<(), StereoImagerError> {
        let mut next = self.config;
        next.bands[band.as_usize()] = params;
        self.set_config(next)
    }

    pub fn snap_parameters(&mut self) {
        for i in 0..BAND_COUNT {
            self.width_smoothers[i].snap_to_target();
            self.mid_gain_smoothers[i].snap_to_target();
            self.side_gain_smoothers[i].snap_to_target();
        }
    }

    pub fn reset(&mut self) {
        self.left_xover.reset();
        self.right_xover.reset();
        for meter in &mut self.band_meters {
            meter.reset();
        }
        self.output_meter.reset();
        self.sanitized_sample_count = 0;
        self.snap_parameters();
    }

    fn apply_coefficients_and_targets(&mut self, snap: bool) {
        self.left_xover.configure(
            self.config.sample_rate_hz,
            self.config.low_mid_crossover_hz,
            self.config.mid_high_crossover_hz,
            self.config.low_mono_maker_hz,
        );
        self.right_xover.configure(
            self.config.sample_rate_hz,
            self.config.low_mid_crossover_hz,
            self.config.mid_high_crossover_hz,
            self.config.low_mono_maker_hz,
        );
        for i in 0..BAND_COUNT {
            let params = self.config.bands[i];
            self.width_smoothers[i]
                .set_smoothing_ms(self.config.smoothing_ms, self.config.sample_rate_hz);
            self.mid_gain_smoothers[i]
                .set_smoothing_ms(self.config.smoothing_ms, self.config.sample_rate_hz);
            self.side_gain_smoothers[i]
                .set_smoothing_ms(self.config.smoothing_ms, self.config.sample_rate_hz);
            self.width_smoothers[i].set_target(params.width);
            self.mid_gain_smoothers[i].set_target(db_to_linear(params.mid_gain_db));
            self.side_gain_smoothers[i].set_target(db_to_linear(params.side_gain_db));
            if snap {
                self.width_smoothers[i].snap_to_target();
                self.mid_gain_smoothers[i].snap_to_target();
                self.side_gain_smoothers[i].snap_to_target();
            }
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let (clean_l, sanitized_l) = sanitize_sample(left_in);
        let (clean_r, sanitized_r) = sanitize_sample(right_in);
        if sanitized_l {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }
        if sanitized_r {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }

        if self.config.bypass {
            self.output_meter.push(clean_l, clean_r);
            return (clean_l, clean_r);
        }

        let left_bands = self.left_xover.split(f64::from(clean_l));
        let right_bands = self.right_xover.split(f64::from(clean_r));
        let any_solo = self.config.bands.iter().any(|b| b.solo);

        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;

        for i in 0..BAND_COUNT {
            let bl = left_bands[i];
            let br = right_bands[i];
            let width = f64::from(self.width_smoothers[i].next());
            let mid_gain = f64::from(self.mid_gain_smoothers[i].next());
            let side_gain = f64::from(self.side_gain_smoothers[i].next());

            let params = self.config.bands[i];
            let (out_bl, out_br) = if params.bypass {
                (bl, br)
            } else {
                let mid = 0.5 * (bl + br) * mid_gain;
                let side = 0.5 * (bl - br) * side_gain * width;
                (mid + side, mid - side)
            };

            let (clean_bl, _) = sanitize_sample(out_bl as f32);
            let (clean_br, _) = sanitize_sample(out_br as f32);
            self.band_meters[i].push(clean_bl, clean_br);

            if !any_solo || params.solo {
                sum_l += out_bl;
                sum_r += out_br;
            }
        }

        let (final_l, final_r) = if self.config.low_mono_maker_enabled {
            let (l_low, l_high) = self.left_xover.split_mono_maker(sum_l);
            let (r_low, r_high) = self.right_xover.split_mono_maker(sum_r);
            let mono_low = 0.5 * (l_low + r_low);
            (mono_low + l_high, mono_low + r_high)
        } else {
            (sum_l, sum_r)
        };

        let (out_l, _) = sanitize_sample(final_l as f32);
        let (out_r, _) = sanitize_sample(final_r as f32);
        self.output_meter.push(out_l, out_r);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), StereoImagerError> {
        if left.len() != right.len() {
            return Err(StereoImagerError::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    #[must_use]
    pub fn telemetry(&self) -> StereoImagerTelemetry {
        let output = self.output_meter.snapshot();
        StereoImagerTelemetry {
            bands: [
                self.band_meters[0].snapshot(),
                self.band_meters[1].snapshot(),
                self.band_meters[2].snapshot(),
            ],
            output_correlation: output.correlation,
            output_mid_rms: output.mid_rms,
            output_side_rms: output.side_rms,
            sanitized_sample_count: self.sanitized_sample_count,
        }
    }
}
