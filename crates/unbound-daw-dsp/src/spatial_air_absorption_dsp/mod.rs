use core::error::Error;
use core::f32::consts::PI;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const MIN_POSITIVE_F32: f32 = 1.0e-12;
const REFERENCE_PRESSURE_KPA: f32 = 101.325;
const REFERENCE_TEMP_K: f32 = 293.15;
const TRIPLE_POINT_TEMP_K: f32 = 273.16;
const MIN_TEMP_C: f32 = -50.0;
const MAX_TEMP_C: f32 = 80.0;
const LN_10: f32 = 2.302_585_1;
const LN_2: f32 = 0.693_147_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialAirAbsorptionError {
    InvalidSampleRate,
    InvalidDistanceRange,
    InvalidRolloffFactor,
    InvalidSpeedOfSound,
    InvalidTemperature,
    InvalidHumidity,
    InvalidPressure,
    InvalidAirAbsorptionScale,
    InvalidSmoothingTime,
    InvalidDirectivity,
    InvalidDelayCapacity,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl fmt::Display for SpatialAirAbsorptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => f.write_str("采样率必须为正且有限的数值"),
            Self::InvalidDistanceRange => {
                f.write_str("距离范围无效：参考距离必须大于零且不大于最大距离")
            }
            Self::InvalidRolloffFactor => f.write_str("滚降衰减系数必须为非负且有限的数值"),
            Self::InvalidSpeedOfSound => f.write_str("声速必须为正且有限的数值"),
            Self::InvalidTemperature => f.write_str("环境温度超出物理有效范围"),
            Self::InvalidHumidity => f.write_str("相对湿度必须在 0 至 100 之间"),
            Self::InvalidPressure => f.write_str("大气压必须为正且有限的数值"),
            Self::InvalidAirAbsorptionScale => f.write_str("空气吸收倍率必须为非负且有限的数值"),
            Self::InvalidSmoothingTime => f.write_str("平滑时间常数必须为非负且有限的数值"),
            Self::InvalidDirectivity => f.write_str("指向性系数必须在 0 至 1 之间"),
            Self::InvalidDelayCapacity => f.write_str("传播延迟采样数超出固定缓冲区上限"),
            Self::BufferLengthMismatch => f.write_str("输入与输出缓冲长度不一致"),
            Self::NonFiniteInput => f.write_str("检测到非有限浮点参数"),
        }
    }
}

impl Error for SpatialAirAbsorptionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceModel {
    InverseDistance,
    InverseDistanceClamped,
    LinearDistance,
    ExponentialDistance,
    PhysicalPowerLaw,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereParams {
    pub temperature_c: f32,
    pub relative_humidity_pct: f32,
    pub pressure_kpa: f32,
    pub absorption_scale: f32,
}

impl Default for AtmosphereParams {
    fn default() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: REFERENCE_PRESSURE_KPA,
            absorption_scale: 1.0,
        }
    }
}

impl AtmosphereParams {
    pub fn validate(&self) -> Result<(), SpatialAirAbsorptionError> {
        if !self.temperature_c.is_finite()
            || self.temperature_c < MIN_TEMP_C
            || self.temperature_c > MAX_TEMP_C
        {
            return Err(SpatialAirAbsorptionError::InvalidTemperature);
        }
        if !self.relative_humidity_pct.is_finite()
            || self.relative_humidity_pct < 0.0
            || self.relative_humidity_pct > 100.0
        {
            return Err(SpatialAirAbsorptionError::InvalidHumidity);
        }
        if !self.pressure_kpa.is_finite() || self.pressure_kpa <= 0.0 {
            return Err(SpatialAirAbsorptionError::InvalidPressure);
        }
        if !self.absorption_scale.is_finite() || self.absorption_scale < 0.0 {
            return Err(SpatialAirAbsorptionError::InvalidAirAbsorptionScale);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceConfig {
    pub model: DistanceModel,
    pub ref_distance_m: f32,
    pub max_distance_m: f32,
    pub rolloff_factor: f32,
    pub min_gain: f32,
    pub max_gain: f32,
    pub directivity_factor: f32,
    pub directivity_exponent: f32,
}

impl Default for DistanceConfig {
    fn default() -> Self {
        Self {
            model: DistanceModel::InverseDistanceClamped,
            ref_distance_m: 1.0,
            max_distance_m: 200.0,
            rolloff_factor: 1.0,
            min_gain: 0.001,
            max_gain: 1.0,
            directivity_factor: 0.0,
            directivity_exponent: 1.0,
        }
    }
}

impl DistanceConfig {
    pub fn validate(&self) -> Result<(), SpatialAirAbsorptionError> {
        if !self.ref_distance_m.is_finite()
            || !self.max_distance_m.is_finite()
            || self.ref_distance_m <= 0.0
            || self.max_distance_m < self.ref_distance_m
        {
            return Err(SpatialAirAbsorptionError::InvalidDistanceRange);
        }
        if !self.rolloff_factor.is_finite() || self.rolloff_factor < 0.0 {
            return Err(SpatialAirAbsorptionError::InvalidRolloffFactor);
        }
        if !self.min_gain.is_finite()
            || !self.max_gain.is_finite()
            || self.min_gain < 0.0
            || self.max_gain < self.min_gain
        {
            return Err(SpatialAirAbsorptionError::NonFiniteInput);
        }
        if !self.directivity_factor.is_finite()
            || self.directivity_factor < 0.0
            || self.directivity_factor > 1.0
        {
            return Err(SpatialAirAbsorptionError::InvalidDirectivity);
        }
        if !self.directivity_exponent.is_finite() || self.directivity_exponent < 0.0 {
            return Err(SpatialAirAbsorptionError::InvalidDirectivity);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialAirConfig {
    pub sample_rate_hz: f32,
    pub distance: DistanceConfig,
    pub atmosphere: AtmosphereParams,
    pub smoothing_time_ms: f32,
    pub enable_propagation_delay: bool,
    pub max_delay_samples: usize,
}

impl Default for SpatialAirConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            distance: DistanceConfig::default(),
            atmosphere: AtmosphereParams::default(),
            smoothing_time_ms: 15.0,
            enable_propagation_delay: false,
            max_delay_samples: 1024,
        }
    }
}

impl SpatialAirConfig {
    pub fn validate(&self) -> Result<(), SpatialAirAbsorptionError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(SpatialAirAbsorptionError::InvalidSampleRate);
        }
        self.distance.validate()?;
        self.atmosphere.validate()?;
        if !self.smoothing_time_ms.is_finite() || self.smoothing_time_ms < 0.0 {
            return Err(SpatialAirAbsorptionError::InvalidSmoothingTime);
        }
        if self.max_delay_samples > MAX_DELAY_SAMPLES {
            return Err(SpatialAirAbsorptionError::InvalidDelayCapacity);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialMetrics {
    pub distance_m: f32,
    pub distance_gain: f32,
    pub directivity_gain: f32,
    pub air_cutoff_hz: f32,
    pub air_atten_4khz_db: f32,
    pub air_atten_8khz_db: f32,
    pub propagation_delay_ms: f32,
    pub peak_output: f32,
}

pub fn core_sqrt(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut x = value;
    let bits = value.to_bits();
    let half_bits = 0x1fbd_1df5_u32.wrapping_add(bits >> 1);
    let guess = f32::from_bits(half_bits);
    if guess.is_finite() && guess > 0.0 {
        x = guess;
    }
    let mut i = 0;
    while i < 4 {
        x = 0.5 * (x + value / x);
        i += 1;
    }
    x
}

pub fn core_exp(value: f32) -> f32 {
    if !value.is_finite() {
        return if value > 0.0 { f32::INFINITY } else { 0.0 };
    }
    let clamped = value.clamp(-87.0, 88.0);
    let scaled = clamped / LN_2;
    let n_float = round_nearest(scaled);
    let n = n_float as i32;
    let r = clamped - n_float * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    scale_pow2(poly, n)
}

pub fn core_ln(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return f32::NEG_INFINITY;
    }
    let bits = value.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let mut m = f32::from_bits(mant_bits);
    let mut k = exp;
    if m > 1.414_213_5 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 3;
    while n <= 11 {
        term *= t2;
        sum += term / (n as f32);
        n += 2;
    }
    2.0 * sum + (k as f32) * LN_2
}

pub fn core_powf(base: f32, exponent: f32) -> f32 {
    if !base.is_finite() || !exponent.is_finite() {
        return 0.0;
    }
    if base <= 0.0 {
        return if exponent == 0.0 { 1.0 } else { 0.0 };
    }
    core_exp(exponent * core_ln(base))
}

pub fn core_db_to_lin(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    core_exp(db * (LN_10 / 20.0))
}

pub fn core_lin_to_db(lin: f32) -> f32 {
    if !lin.is_finite() || lin <= MIN_POSITIVE_F32 {
        return -240.0;
    }
    (20.0 / LN_10) * core_ln(lin)
}

pub fn core_cos(angle: f32) -> f32 {
    if !angle.is_finite() {
        return 1.0;
    }
    let two_pi = 2.0 * PI;
    let mut x = angle - round_nearest(angle / two_pi) * two_pi;
    let mut sign = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        sign = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        sign = -1.0;
    }
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    let x8 = x4 * x4;
    sign * (1.0 - x2 * 0.5 + x4 * (1.0 / 24.0) - x6 * (1.0 / 720.0) + x8 * (1.0 / 40_320.0))
}

fn round_nearest(value: f32) -> f32 {
    if value >= 0.0 {
        ((value + 0.5) as i32) as f32
    } else {
        ((value - 0.5) as i32) as f32
    }
}

fn scale_pow2(value: f32, exp: i32) -> f32 {
    let clamped_exp = exp.clamp(-126, 127);
    let factor = f32::from_bits(((clamped_exp + 127) as u32) << 23);
    value * factor
}

fn flush_denormal(value: f32) -> f32 {
    if value.abs() < 1.0e-20 { 0.0 } else { value }
}

pub fn speed_of_sound_mps(temperature_c: f32) -> f32 {
    let t = temperature_c.clamp(MIN_TEMP_C, MAX_TEMP_C);
    331.3 + 0.606 * t
}

pub fn air_absorption_coeff_db_per_m(freq_hz: f32, atmosphere: AtmosphereParams) -> f32 {
    if !freq_hz.is_finite() || freq_hz <= 0.0 || atmosphere.absorption_scale <= 0.0 {
        return 0.0;
    }
    let t_k = atmosphere.temperature_c.clamp(MIN_TEMP_C, MAX_TEMP_C) + 273.15;
    let p_ratio = (atmosphere.pressure_kpa.max(1.0)) / REFERENCE_PRESSURE_KPA;
    let t_ratio = t_k / REFERENCE_TEMP_K;
    let c_exp = -6.8346 * core_powf(TRIPLE_POINT_TEMP_K / t_k, 1.261) + 4.6151;
    let p_sat_ratio = core_powf(10.0, c_exp);
    let h_pct = atmosphere.relative_humidity_pct.clamp(0.0, 100.0);
    let h = h_pct * p_sat_ratio / p_ratio;

    let f_ro = p_ratio * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h)));
    let f_rn = p_ratio
        * core_powf(t_ratio, -0.5)
        * (9.0 + 280.0 * h * core_exp(-4.170 * (core_powf(t_ratio, -1.0 / 3.0) - 1.0)));

    let f2 = freq_hz * freq_hz;
    let classical = 1.84e-11 * (1.0 / p_ratio) * core_sqrt(t_ratio);
    let t_m52 = core_powf(t_ratio, -2.5);
    let oxygen_relax = 0.01275 * core_exp(-2239.1 / t_k) / (f_ro + f2 / f_ro);
    let nitrogen_relax = 0.1068 * core_exp(-3352.0 / t_k) / (f_rn + f2 / f_rn);

    let alpha = 8.686 * f2 * (classical + t_m52 * (oxygen_relax + nitrogen_relax));
    if alpha.is_finite() && alpha > 0.0 {
        alpha * atmosphere.absorption_scale
    } else {
        0.0
    }
}

pub fn air_absorption_attenuation_db(
    freq_hz: f32,
    distance_m: f32,
    atmosphere: AtmosphereParams,
) -> f32 {
    if !distance_m.is_finite() || distance_m <= 0.0 {
        return 0.0;
    }
    air_absorption_coeff_db_per_m(freq_hz, atmosphere) * distance_m
}

pub fn air_absorption_gain(freq_hz: f32, distance_m: f32, atmosphere: AtmosphereParams) -> f32 {
    let atten_db = air_absorption_attenuation_db(freq_hz, distance_m, atmosphere);
    core_db_to_lin(-atten_db).clamp(0.0, 1.0)
}

pub fn evaluate_distance_gain(distance_m: f32, config: &DistanceConfig) -> f32 {
    let d_ref = config.ref_distance_m.max(MIN_POSITIVE_F32);
    let d_max = config.max_distance_m.max(d_ref);
    let r = config.rolloff_factor.max(0.0);
    let d_raw = if distance_m.is_finite() {
        distance_m.max(0.0)
    } else {
        d_max
    };

    let gain = match config.model {
        DistanceModel::InverseDistance => {
            let d = d_raw.max(d_ref);
            d_ref / (d_ref + r * (d - d_ref))
        }
        DistanceModel::InverseDistanceClamped => {
            let d = d_raw.clamp(d_ref, d_max);
            d_ref / (d_ref + r * (d - d_ref))
        }
        DistanceModel::LinearDistance => {
            let d = d_raw.clamp(d_ref, d_max);
            let span = d_max - d_ref;
            if span <= MIN_POSITIVE_F32 {
                1.0
            } else {
                1.0 - r * (d - d_ref) / span
            }
        }
        DistanceModel::ExponentialDistance => {
            let d = d_raw.max(d_ref);
            core_powf(d / d_ref, -r)
        }
        DistanceModel::PhysicalPowerLaw => {
            let d = d_raw.clamp(d_ref, d_max);
            let base = d_ref / d;
            core_powf(base, r)
        }
    };

    gain.clamp(config.min_gain, config.max_gain)
}

pub fn evaluate_directivity_gain(cos_theta: f32, config: &DistanceConfig) -> f32 {
    let c = if cos_theta.is_finite() {
        cos_theta.clamp(-1.0, 1.0)
    } else {
        1.0
    };
    let cardioid =
        (1.0 - config.directivity_factor) + config.directivity_factor * (0.5 * (1.0 + c));
    let shaped = core_powf(
        cardioid.clamp(0.0, 1.0),
        config.directivity_exponent.max(0.0),
    );
    shaped.clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy)]
struct SmoothParam {
    current: f32,
    target: f32,
    coeff: f32,
}

impl SmoothParam {
    fn new(initial: f32, sample_rate_hz: f32, smoothing_time_ms: f32) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        s.set_time_ms(sample_rate_hz, smoothing_time_ms);
        s
    }

    fn set_time_ms(&mut self, sample_rate_hz: f32, smoothing_time_ms: f32) {
        if smoothing_time_ms <= 0.0 || sample_rate_hz <= 0.0 {
            self.coeff = 1.0;
        } else {
            let tau_samples = sample_rate_hz * (smoothing_time_ms * 0.001);
            self.coeff = (1.0 - core_exp(-1.0 / tau_samples)).clamp(0.0, 1.0);
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn next(&mut self) -> f32 {
        self.current = flush_denormal(self.current + (self.target - self.current) * self.coeff);
        self.current
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }
}

#[derive(Debug, Clone, Copy)]
struct AirOnePole {
    z1: f32,
    a0: f32,
    b1: f32,
}

impl AirOnePole {
    fn new() -> Self {
        Self {
            z1: 0.0,
            a0: 1.0,
            b1: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let nyquist = (sample_rate_hz * 0.49).max(100.0);
        let fc = cutoff_hz.clamp(80.0, nyquist);
        let x = core_exp(-2.0 * PI * fc / sample_rate_hz);
        self.b1 = x;
        self.a0 = 1.0 - x;
    }

    fn process(&mut self, input: f32) -> f32 {
        let y = self.a0 * input + self.b1 * self.z1;
        self.z1 = flush_denormal(y);
        self.z1
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct AirHighShelf {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl AirHighShelf {
    fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_shelf_db(&mut self, freq_hz: f32, gain_db: f32, sample_rate_hz: f32) {
        let clamped_db = gain_db.clamp(-48.0, 0.0);
        if clamped_db > -0.01 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let nyquist = (sample_rate_hz * 0.49).max(200.0);
        let fc = freq_hz.clamp(200.0, nyquist);
        let w0 = 2.0 * PI * fc / sample_rate_hz;
        let cos_w0 = core_cos(w0);
        let sin_w0 = core_sqrt((1.0 - cos_w0 * cos_w0).max(0.0));
        let a_amp = core_exp(clamped_db * (LN_10 / 40.0));
        let sqrt_a = core_sqrt(a_amp);
        let alpha = sin_w0 * 0.707_106_77;

        let b0 = a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha);
        let b1 = -2.0 * a_amp * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0);
        let b2 = a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha);
        let a0 = (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha;
        let a1 = 2.0 * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0);
        let a2 = (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha;

        let inv_a0 = if a0.abs() > MIN_POSITIVE_F32 {
            1.0 / a0
        } else {
            1.0
        };
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        out
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct DopplerDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    capacity: usize,
}

impl DopplerDelayLine {
    pub fn new(capacity: usize) -> Result<Self, SpatialAirAbsorptionError> {
        if capacity > MAX_DELAY_SAMPLES {
            return Err(SpatialAirAbsorptionError::InvalidDelayCapacity);
        }
        Ok(Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            capacity: capacity.max(4),
        })
    }

    pub fn push(&mut self, sample: f32) {
        self.buffer[self.write_idx] = if sample.is_finite() { sample } else { 0.0 };
        self.write_idx += 1;
        if self.write_idx >= self.capacity {
            self.write_idx = 0;
        }
    }

    pub fn read_hermite(&self, delay_samples: f32) -> f32 {
        let max_d = (self.capacity - 3) as f32;
        let d = delay_samples.clamp(0.0, max_d);
        let d_int = d as usize;
        let frac = d - (d_int as f32);

        let cap = self.capacity;
        let idx1 = (self.write_idx + cap - 1 - d_int) % cap;
        let idx0 = (idx1 + 1) % cap;
        let idx2 = (idx1 + cap - 1) % cap;
        let idx3 = (idx2 + cap - 1) % cap;

        let y0 = self.buffer[idx0];
        let y1 = self.buffer[idx1];
        let y2 = self.buffer[idx2];
        let y3 = self.buffer[idx3];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_idx = 0;
    }
}

#[derive(Debug, Clone)]
pub struct SpatialAirAbsorptionProcessor {
    config: SpatialAirConfig,
    distance_m: f32,
    azimuth_cos: f32,
    gain_smoother: SmoothParam,
    delay_smoother: SmoothParam,
    air_lp_l: AirOnePole,
    air_lp_r: AirOnePole,
    air_shelf_l: AirHighShelf,
    air_shelf_r: AirHighShelf,
    delay_l: DopplerDelayLine,
    delay_r: DopplerDelayLine,
    last_metrics: SpatialMetrics,
}

impl SpatialAirAbsorptionProcessor {
    pub fn new(config: SpatialAirConfig) -> Result<Self, SpatialAirAbsorptionError> {
        config.validate()?;
        let initial_distance = config.distance.ref_distance_m;
        let initial_gain = evaluate_distance_gain(initial_distance, &config.distance);
        let delay_l = DopplerDelayLine::new(config.max_delay_samples)?;
        let delay_r = DopplerDelayLine::new(config.max_delay_samples)?;
        let mut proc = Self {
            config,
            distance_m: initial_distance,
            azimuth_cos: 1.0,
            gain_smoother: SmoothParam::new(
                initial_gain,
                config.sample_rate_hz,
                config.smoothing_time_ms,
            ),
            delay_smoother: SmoothParam::new(0.0, config.sample_rate_hz, config.smoothing_time_ms),
            air_lp_l: AirOnePole::new(),
            air_lp_r: AirOnePole::new(),
            air_shelf_l: AirHighShelf::new(),
            air_shelf_r: AirHighShelf::new(),
            delay_l,
            delay_r,
            last_metrics: SpatialMetrics {
                distance_m: initial_distance,
                distance_gain: initial_gain,
                directivity_gain: 1.0,
                air_cutoff_hz: config.sample_rate_hz * 0.49,
                air_atten_4khz_db: 0.0,
                air_atten_8khz_db: 0.0,
                propagation_delay_ms: 0.0,
                peak_output: 0.0,
            },
        };
        proc.recompute_targets(true);
        Ok(proc)
    }

    pub fn set_distance_m(&mut self, distance_m: f32) -> Result<(), SpatialAirAbsorptionError> {
        if !distance_m.is_finite() || distance_m < 0.0 {
            return Err(SpatialAirAbsorptionError::NonFiniteInput);
        }
        self.distance_m = distance_m;
        self.recompute_targets(false);
        Ok(())
    }

    pub fn set_azimuth_cos(&mut self, cos_theta: f32) -> Result<(), SpatialAirAbsorptionError> {
        if !cos_theta.is_finite() {
            return Err(SpatialAirAbsorptionError::NonFiniteInput);
        }
        self.azimuth_cos = cos_theta.clamp(-1.0, 1.0);
        self.recompute_targets(false);
        Ok(())
    }

    pub fn set_atmosphere(
        &mut self,
        atmosphere: AtmosphereParams,
    ) -> Result<(), SpatialAirAbsorptionError> {
        atmosphere.validate()?;
        self.config.atmosphere = atmosphere;
        self.recompute_targets(false);
        Ok(())
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let safe_in = if input.is_finite() { input } else { 0.0 };
        let gain = self.gain_smoother.next();
        let delay_samples = self.delay_smoother.next();
        let delayed = if self.config.enable_propagation_delay {
            self.delay_l.push(safe_in);
            self.delay_l.read_hermite(delay_samples)
        } else {
            safe_in
        };
        let shelved = self.air_shelf_l.process(delayed);
        let filtered = self.air_lp_l.process(shelved);
        let out = flush_denormal(filtered * gain);
        self.last_metrics.peak_output = self.last_metrics.peak_output.max(out.abs());
        out
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<SpatialMetrics, SpatialAirAbsorptionError> {
        if input.len() != output.len() {
            return Err(SpatialAirAbsorptionError::BufferLengthMismatch);
        }
        let mut peak = 0.0_f32;
        for (x, y) in input.iter().zip(output.iter_mut()) {
            let sample = self.process_sample(*x);
            peak = peak.max(sample.abs());
            *y = sample;
        }
        self.last_metrics.peak_output = peak;
        Ok(self.last_metrics)
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<SpatialMetrics, SpatialAirAbsorptionError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(SpatialAirAbsorptionError::BufferLengthMismatch);
        }
        let mut peak = 0.0_f32;
        let len = in_l.len();
        let mut i = 0;
        while i < len {
            let gain = self.gain_smoother.next();
            let delay_samples = self.delay_smoother.next();
            let sl = if in_l[i].is_finite() { in_l[i] } else { 0.0 };
            let sr = if in_r[i].is_finite() { in_r[i] } else { 0.0 };
            let (dl, dr) = if self.config.enable_propagation_delay {
                self.delay_l.push(sl);
                self.delay_r.push(sr);
                (
                    self.delay_l.read_hermite(delay_samples),
                    self.delay_r.read_hermite(delay_samples),
                )
            } else {
                (sl, sr)
            };
            let yl = flush_denormal(self.air_lp_l.process(self.air_shelf_l.process(dl)) * gain);
            let yr = flush_denormal(self.air_lp_r.process(self.air_shelf_r.process(dr)) * gain);
            out_l[i] = yl;
            out_r[i] = yr;
            peak = peak.max(yl.abs()).max(yr.abs());
            i += 1;
        }
        self.last_metrics.peak_output = peak;
        Ok(self.last_metrics)
    }

    pub fn metrics(&self) -> SpatialMetrics {
        self.last_metrics
    }

    pub fn reset(&mut self) {
        self.air_lp_l.reset();
        self.air_lp_r.reset();
        self.air_shelf_l.reset();
        self.air_shelf_r.reset();
        self.delay_l.reset();
        self.delay_r.reset();
        self.last_metrics.peak_output = 0.0;
        self.recompute_targets(true);
    }

    fn recompute_targets(&mut self, snap: bool) {
        let dist_gain = evaluate_distance_gain(self.distance_m, &self.config.distance);
        let dir_gain = evaluate_directivity_gain(self.azimuth_cos, &self.config.distance);
        let combined_gain = dist_gain * dir_gain;

        let atten_4k =
            air_absorption_attenuation_db(4000.0, self.distance_m, self.config.atmosphere);
        let atten_8k =
            air_absorption_attenuation_db(8000.0, self.distance_m, self.config.atmosphere);
        let atten_2k =
            air_absorption_attenuation_db(2000.0, self.distance_m, self.config.atmosphere);

        let nyquist = self.config.sample_rate_hz * 0.49;
        let extra_dist = (self.distance_m - self.config.distance.ref_distance_m).max(0.0);
        let cutoff_hz = self.compute_cutoff_hz(extra_dist, nyquist);
        let shelf_db = -(atten_4k - atten_2k * 0.25).clamp(0.0, 48.0);

        self.air_lp_l
            .set_cutoff(cutoff_hz, self.config.sample_rate_hz);
        self.air_lp_r
            .set_cutoff(cutoff_hz, self.config.sample_rate_hz);
        self.air_shelf_l
            .set_shelf_db(2500.0, shelf_db, self.config.sample_rate_hz);
        self.air_shelf_r
            .set_shelf_db(2500.0, shelf_db, self.config.sample_rate_hz);

        let c = speed_of_sound_mps(self.config.atmosphere.temperature_c);
        let max_delay_samp = (self.config.max_delay_samples.saturating_sub(3)) as f32;
        let raw_delay_samp = (self.distance_m / c) * self.config.sample_rate_hz;
        let clamped_delay_samp = if self.config.enable_propagation_delay {
            raw_delay_samp.clamp(0.0, max_delay_samp)
        } else {
            0.0
        };
        let delay_ms = (clamped_delay_samp / self.config.sample_rate_hz) * 1000.0;

        if snap {
            self.gain_smoother.snap(combined_gain);
            self.delay_smoother.snap(clamped_delay_samp);
        } else {
            self.gain_smoother.set_target(combined_gain);
            self.delay_smoother.set_target(clamped_delay_samp);
        }

        self.last_metrics.distance_m = self.distance_m;
        self.last_metrics.distance_gain = dist_gain;
        self.last_metrics.directivity_gain = dir_gain;
        self.last_metrics.air_cutoff_hz = cutoff_hz;
        self.last_metrics.air_atten_4khz_db = atten_4k;
        self.last_metrics.air_atten_8khz_db = atten_8k;
        self.last_metrics.propagation_delay_ms = delay_ms;
    }

    fn compute_cutoff_hz(&self, extra_dist_m: f32, nyquist_hz: f32) -> f32 {
        if extra_dist_m <= 0.0 || self.config.atmosphere.absorption_scale <= 0.0 {
            return nyquist_hz;
        }
        let target_db = 3.0;
        let mut lo = 200.0_f32;
        let mut hi = nyquist_hz.max(400.0);
        if air_absorption_attenuation_db(hi, extra_dist_m, self.config.atmosphere) < target_db {
            return nyquist_hz;
        }
        let mut i = 0;
        while i < 12 {
            let mid = 0.5 * (lo + hi);
            let a = air_absorption_attenuation_db(mid, extra_dist_m, self.config.atmosphere);
            if a > target_db {
                hi = mid;
            } else {
                lo = mid;
            }
            i += 1;
        }
        (0.5 * (lo + hi)).clamp(200.0, nyquist_hz)
    }
}

#[cfg(test)]
mod tests;
