#![cfg_attr(not(test), no_std)]

use core::fmt;

const DELAY_BUFFER_LEN: usize = 4096;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_LEN - 1;
const MIN_DELAY_SAMPLES: f32 = 2.0;
const MAX_DELAY_SAMPLES: f32 = (DELAY_BUFFER_LEN - 4) as f32;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192000.0;
const MIN_CUTOFF_HZ: f32 = 2000.0;

const PI_F32: f32 = core::f32::consts::PI;
const TAU_F32: f32 = core::f32::consts::TAU;
const LN2_F32: f32 = core::f32::consts::LN_2;
const LN10_F32: f32 = core::f32::consts::LN_10;
const INV_LN2_F32: f32 = core::f32::consts::LOG2_E;
const DENORMAL_FLOOR: f32 = 1.0e-24;
const EPSILON_F32: f32 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TapeSpeedIps {
    #[default]
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    fn acoustic_params(self) -> (f32, f32, f32, f32, f32) {
        match self {
            Self::Ips15 => (62.0, 0.95, 1.15, 0.85, 0.62),
            Self::Ips30 => (112.0, 1.15, 0.72, 0.65, 0.707_106_77),
        }
    }

    pub fn head_bump_freq_hz(self) -> f32 {
        self.acoustic_params().0
    }

    pub fn flutter_scale(self) -> f32 {
        self.acoustic_params().2
    }

    pub fn ips_value(self) -> f32 {
        match self {
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SaturationTopology {
    #[default]
    SymmetricSoftClip,
    AsymmetricTapeHysteresis,
    WarmTriodeTape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeDspError {
    InvalidSampleRate,
    InvalidWowRate,
    InvalidFlutterRate,
    InvalidWowDepth,
    InvalidFlutterDepth,
    InvalidDriveDb,
    InvalidCutoffHz,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidStereoSpread,
    InvalidHeadBumpDb,
    InvalidDriftAmount,
    InvalidBiasAsymmetry,
    BufferLengthMismatch,
    InvalidInterleavedLength,
    NonFiniteParameter,
}

impl TapeDspError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围，必须在 8000 至 192000 赫兹之间",
            Self::InvalidWowRate => "低频抖晃频率超出允许范围，必须在 0.2 至 2.0 赫兹之间",
            Self::InvalidFlutterRate => "中频颤动频率超出允许范围，必须在 4.0 至 12.0 赫兹之间",
            Self::InvalidWowDepth => "低频抖晃深度超出允许范围，必须在 0.0 至 8.0 毫秒之间",
            Self::InvalidFlutterDepth => "中频颤动深度超出允许范围，必须在 0.0 至 2.5 毫秒之间",
            Self::InvalidDriveDb => "饱和驱动增益超出允许范围，必须在 0.0 至 24.0 分贝之间",
            Self::InvalidCutoffHz => {
                "磁头高频滚降截止频率超出允许范围，必须在 2000 至 22000 赫兹之间"
            }
            Self::InvalidMix => "干湿混合比例超出允许范围，必须在 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出微调增益超出允许范围，必须在 -24.0 至 12.0 分贝之间",
            Self::InvalidStereoSpread => "立体声相位偏移超出允许范围，必须在 0.0 至 0.5 周期之间",
            Self::InvalidHeadBumpDb => "磁头低频隆起增益超出允许范围，必须在 -6.0 至 6.0 分贝之间",
            Self::InvalidDriftAmount => "走带随机漂移强度超出允许范围，必须在 0.0 至 1.0 之间",
            Self::InvalidBiasAsymmetry => "磁偏置不对称度超出允许范围，必须在 -0.5 至 0.5 之间",
            Self::BufferLengthMismatch => "左右声道输入输出缓冲区长度不一致",
            Self::InvalidInterleavedLength => "交错立体声缓冲区长度必须为偶数",
            Self::NonFiniteParameter => "配置参数包含非有限数值，无法完成校验",
        }
    }
}

impl fmt::Display for TapeDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

fn check_range(v: f32, lo: f32, hi: f32, err: TapeDspError) -> Result<(), TapeDspError> {
    if !v.is_finite() {
        return Err(TapeDspError::NonFiniteParameter);
    }
    if v < lo || v > hi {
        return Err(err);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFlutterWowConfig {
    pub sample_rate_hz: f32,
    pub speed: TapeSpeedIps,
    pub wow_rate_hz: f32,
    pub wow_depth_ms: f32,
    pub flutter_rate_hz: f32,
    pub flutter_depth_ms: f32,
    pub drift_amount: f32,
    pub stereo_phase_offset: f32,
    pub head_hf_cutoff_hz: f32,
    pub head_bump_db: f32,
    pub drive_db: f32,
    pub bias_asymmetry: f32,
    pub saturation_topology: SaturationTopology,
    pub auto_gain_comp: bool,
    pub dry_wet_mix: f32,
    pub output_trim_db: f32,
}

impl Default for TapeFlutterWowConfig {
    fn default() -> Self {
        Self::preset_15ips_vintage(48000.0)
    }
}

impl TapeFlutterWowConfig {
    pub fn preset_15ips_vintage(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            speed: TapeSpeedIps::Ips15,
            wow_rate_hz: 0.65,
            wow_depth_ms: 1.4,
            flutter_rate_hz: 6.8,
            flutter_depth_ms: 0.35,
            drift_amount: 0.25,
            stereo_phase_offset: 0.12,
            head_hf_cutoff_hz: 13500.0,
            head_bump_db: 2.2,
            drive_db: 6.0,
            bias_asymmetry: 0.08,
            saturation_topology: SaturationTopology::AsymmetricTapeHysteresis,
            auto_gain_comp: true,
            dry_wet_mix: 1.0,
            output_trim_db: 0.0,
        }
    }

    pub fn preset_30ips_mastering(sample_rate_hz: f32) -> Self {
        Self {
            speed: TapeSpeedIps::Ips30,
            wow_rate_hz: 0.35,
            wow_depth_ms: 0.45,
            flutter_rate_hz: 8.5,
            flutter_depth_ms: 0.12,
            drift_amount: 0.10,
            stereo_phase_offset: 0.06,
            head_hf_cutoff_hz: 18500.0,
            head_bump_db: 1.0,
            drive_db: 3.5,
            bias_asymmetry: 0.03,
            saturation_topology: SaturationTopology::SymmetricSoftClip,
            ..Self::preset_15ips_vintage(sample_rate_hz)
        }
    }

    pub fn validate(&self) -> Result<(), TapeDspError> {
        use TapeDspError as E;
        check_range(self.sample_rate_hz, 8000.0, 192000.0, E::InvalidSampleRate)?;
        check_range(self.wow_rate_hz, 0.2, 2.0, E::InvalidWowRate)?;
        check_range(self.wow_depth_ms, 0.0, 8.0, E::InvalidWowDepth)?;
        check_range(self.flutter_rate_hz, 4.0, 12.0, E::InvalidFlutterRate)?;
        check_range(self.flutter_depth_ms, 0.0, 2.5, E::InvalidFlutterDepth)?;
        check_range(self.drift_amount, 0.0, 1.0, E::InvalidDriftAmount)?;
        check_range(self.stereo_phase_offset, 0.0, 0.5, E::InvalidStereoSpread)?;
        check_range(self.head_hf_cutoff_hz, 2000.0, 22000.0, E::InvalidCutoffHz)?;
        check_range(self.head_bump_db, -6.0, 6.0, E::InvalidHeadBumpDb)?;
        check_range(self.drive_db, 0.0, 24.0, E::InvalidDriveDb)?;
        check_range(self.bias_asymmetry, -0.5, 0.5, E::InvalidBiasAsymmetry)?;
        check_range(self.dry_wet_mix, 0.0, 1.0, E::InvalidMix)?;
        check_range(self.output_trim_db, -24.0, 12.0, E::InvalidOutputTrimDb)
    }

    pub fn effective_hf_cutoff_hz(&self) -> f32 {
        let speed_cap = match self.speed {
            TapeSpeedIps::Ips15 => self.head_hf_cutoff_hz * 0.92,
            TapeSpeedIps::Ips30 => self.head_hf_cutoff_hz,
        };
        clamp_f32(speed_cap, MIN_CUTOFF_HZ * 0.5, self.sample_rate_hz * 0.44)
    }

    pub fn estimated_peak_pitch_cents(&self) -> f32 {
        let wow_peak = TAU_F32 * self.wow_rate_hz * (self.wow_depth_ms * 0.001);
        let flutter_peak = TAU_F32
            * self.flutter_rate_hz
            * (self.flutter_depth_ms * self.speed.flutter_scale() * 0.001);
        let total_slope = clamp_f32(wow_peak + flutter_peak, 0.0, 0.49);
        (1200.0 / LN2_F32) * ln_approx(1.0 + total_slope)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TapeTelemetrySnapshot {
    pub input_peak: f32,
    pub output_peak: f32,
    pub input_rms: f32,
    pub output_rms: f32,
    pub current_wow_ms: f32,
    pub current_flutter_ms: f32,
    pub total_delay_ms: f32,
    pub pitch_deviation_cents: f32,
    pub saturation_gain_comp_db: f32,
    pub hf_effective_cutoff_hz: f32,
    pub processed_frames: u64,
    pub soft_limited_samples: u64,
}

pub fn clamp_f32(value: f32, min_val: f32, max_val: f32) -> f32 {
    if !value.is_finite() {
        return min_val;
    }
    value.clamp(min_val, max_val)
}

pub fn abs_f32(value: f32) -> f32 {
    f32::from_bits(value.to_bits() & 0x7fff_ffff)
}

pub fn floor_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value >= 8_388_608.0 || value <= -8_388_608.0 {
        return value;
    }
    let truncated = (value as i32) as f32;
    if value < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

pub fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || abs_f32(sample) < DENORMAL_FLOOR {
        0.0
    } else {
        sample
    }
}

pub fn wrap_phase_unit(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f32(phase);
    if (0.0..1.0).contains(&wrapped) {
        wrapped
    } else {
        0.0
    }
}

pub fn sin_turns(phase_turns: f32) -> f32 {
    let p = wrap_phase_unit(phase_turns);
    let (sign, q) = if p < 0.25 {
        (1.0, p)
    } else if p < 0.5 {
        (1.0, 0.5 - p)
    } else if p < 0.75 {
        (-1.0, p - 0.5)
    } else {
        (-1.0, 1.0 - p)
    };
    let x = q * TAU_F32;
    let x2 = x * x;
    sign * x
        * (1.0
            + x2 * (-0.166_666_67
                + x2 * (0.008_333_334 + x2 * (-0.000_198_412_7 + x2 * 2.755_732e-6))))
}

pub fn cos_turns(phase_turns: f32) -> f32 {
    sin_turns(phase_turns + 0.25)
}

pub fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0;
    }
    if x < -87.0 {
        return 0.0;
    }
    if x > 88.0 {
        return 1.65e38;
    }
    let k = floor_f32(x * INV_LN2_F32 + 0.5);
    let r = x - k * LN2_F32;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5
            + r * (0.166_666_67 + r * (0.041_666_668 + r * (0.008_333_334 + r * 0.001_388_889))));
    poly * f32::from_bits((((k as i32) + 127) as u32) << 23)
}

pub fn ln_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -80.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if m > 1.414_213_5 {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let poly = 2.0
        * y
        * (1.0 + y2 * (0.333_333_34 + y2 * (0.2 + y2 * (0.142_857_15 + y2 * 0.111_111_11))));
    (exp as f32) * LN2_F32 + poly
}

pub fn sqrt_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    0.5 * (g + x / g)
}

pub fn tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 9.0 {
        return 1.0;
    }
    if x <= -9.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    exp_approx(clamp_f32(db, -120.0, 48.0) * (LN10_F32 / 20.0))
}

pub fn linear_to_db(linear: f32) -> f32 {
    let mag = abs_f32(linear);
    if mag <= EPSILON_F32 {
        return -120.0;
    }
    20.0 * ln_approx(mag) / LN10_F32
}

#[derive(Debug, Clone, Copy, Default)]
struct DeterministicDriftRng {
    state: u32,
}

impl DeterministicDriftRng {
    fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x6d2b_79f5 } else { seed },
        }
    }

    fn next_bipolar(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        ((x >> 8) as f32) * (1.0 / 8_388_608.0) - 1.0
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct OnePoleSmoother {
    current: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    pub fn new(initial: f32, time_ms: f32, sample_rate_hz: f32) -> Self {
        Self {
            current: sanitize_sample(initial),
            coeff: Self::compute_coeff(time_ms, sample_rate_hz),
        }
    }

    fn compute_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
        let tau = clamp_f32(time_ms, 0.05, 5000.0)
            * 0.001
            * clamp_f32(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        1.0 - exp_approx(-1.0 / tau)
    }

    pub fn set_time_ms(&mut self, time_ms: f32, sample_rate_hz: f32) {
        self.coeff = Self::compute_coeff(time_ms, sample_rate_hz);
    }

    pub fn reset(&mut self, value: f32) {
        self.current = sanitize_sample(value);
    }

    pub fn step(&mut self, target: f32) -> f32 {
        let t = sanitize_sample(target);
        self.current = sanitize_sample(self.current + self.coeff * (t - self.current));
        self.current
    }

    pub fn value(&self) -> f32 {
        self.current
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LfoModulationFrame {
    pub wow_ms: f32,
    pub flutter_ms: f32,
    pub total_delay_ms: f32,
    pub delay_samples: f32,
    pub pitch_deviation_cents: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DualSpeedTransportLfo {
    sample_rate_hz: f32,
    wow_phase: f32,
    flutter_phase: f32,
    wow_rate_hz: f32,
    flutter_rate_hz: f32,
    wow_depth_ms: f32,
    flutter_depth_ms: f32,
    flutter_speed_scale: f32,
    drift_amount: f32,
    rng: DeterministicDriftRng,
    drift_lpf: OnePoleSmoother,
    drift_rate_lpf: OnePoleSmoother,
    base_delay_ms: f32,
    prev_delay_samples: f32,
    has_prev: bool,
}

impl DualSpeedTransportLfo {
    pub fn new(config: &TapeFlutterWowConfig, phase_offset_turns: f32, seed: u32) -> Self {
        let mut lfo = Self::default();
        lfo.update_config(config);
        lfo.reset(phase_offset_turns, seed);
        lfo
    }

    fn compute_base_delay_ms(wow_ms: f32, flutter_ms: f32, sample_rate_hz: f32) -> f32 {
        (MIN_DELAY_SAMPLES + 2.0) * 1000.0 / sample_rate_hz + (wow_ms + flutter_ms) * 1.25 + 0.5
    }

    pub fn update_config(&mut self, config: &TapeFlutterWowConfig) {
        self.sample_rate_hz = config.sample_rate_hz;
        self.wow_rate_hz = config.wow_rate_hz;
        self.flutter_rate_hz = config.flutter_rate_hz;
        self.wow_depth_ms = config.wow_depth_ms;
        self.flutter_depth_ms = config.flutter_depth_ms;
        self.flutter_speed_scale = config.speed.flutter_scale();
        self.drift_amount = config.drift_amount;
        self.drift_lpf.set_time_ms(220.0, config.sample_rate_hz);
        self.drift_rate_lpf
            .set_time_ms(480.0, config.sample_rate_hz);
        self.base_delay_ms = Self::compute_base_delay_ms(
            self.wow_depth_ms,
            self.flutter_depth_ms * self.flutter_speed_scale,
            self.sample_rate_hz,
        );
    }

    pub fn reset(&mut self, phase_offset_turns: f32, seed: u32) {
        let offset = wrap_phase_unit(phase_offset_turns);
        self.wow_phase = offset;
        self.flutter_phase = wrap_phase_unit(offset * 1.37);
        self.rng = DeterministicDriftRng::new(seed);
        self.drift_lpf.reset(0.0);
        self.drift_rate_lpf.reset(0.0);
        self.prev_delay_samples = self.base_delay_ms * 0.001 * self.sample_rate_hz;
        self.has_prev = false;
    }

    pub fn step(&mut self) -> LfoModulationFrame {
        let drift_pos = self.drift_lpf.step(self.rng.next_bipolar()) * self.drift_amount;
        let drift_rate = self.drift_rate_lpf.step(self.rng.next_bipolar()) * self.drift_amount;

        let wow_freq = self.wow_rate_hz * (1.0 + 0.18 * drift_rate);
        let flutter_freq = self.flutter_rate_hz * (1.0 + 0.12 * drift_rate);

        let wow_shape =
            sin_turns(self.wow_phase) * 0.86 + sin_turns(self.wow_phase * 2.0 + 0.19) * 0.14;
        let flutter_shape = sin_turns(self.flutter_phase) * 0.82
            + sin_turns(self.flutter_phase * 3.0 + 0.31) * 0.18;

        let wow_ms = self.wow_depth_ms * (wow_shape + 0.25 * drift_pos);
        let flutter_ms =
            self.flutter_depth_ms * self.flutter_speed_scale * (flutter_shape + 0.15 * drift_pos);

        let min_ms = (MIN_DELAY_SAMPLES * 1000.0) / self.sample_rate_hz;
        let max_ms = (MAX_DELAY_SAMPLES * 1000.0) / self.sample_rate_hz;
        let total_delay_ms = clamp_f32(self.base_delay_ms + wow_ms + flutter_ms, min_ms, max_ms);
        let delay_samples = clamp_f32(
            total_delay_ms * 0.001 * self.sample_rate_hz,
            MIN_DELAY_SAMPLES,
            MAX_DELAY_SAMPLES,
        );

        let delay_slope = if self.has_prev {
            delay_samples - self.prev_delay_samples
        } else {
            0.0
        };
        self.prev_delay_samples = delay_samples;
        self.has_prev = true;

        let ratio = clamp_f32(1.0 - delay_slope, 0.5, 2.0);
        let pitch_deviation_cents = (1200.0 / LN2_F32) * ln_approx(ratio);

        self.wow_phase = wrap_phase_unit(self.wow_phase + wow_freq / self.sample_rate_hz);
        self.flutter_phase =
            wrap_phase_unit(self.flutter_phase + flutter_freq / self.sample_rate_hz);

        LfoModulationFrame {
            wow_ms,
            flutter_ms,
            total_delay_ms,
            delay_samples,
            pitch_deviation_cents,
        }
    }

    pub fn base_delay_ms(&self) -> f32 {
        self.base_delay_ms
    }

    pub fn phases(&self) -> (f32, f32) {
        (self.wow_phase, self.flutter_phase)
    }
}

#[derive(Debug, Clone)]
pub struct Lagrange4DelayLine {
    buffer: [f32; DELAY_BUFFER_LEN],
    write_pos: usize,
}

impl Default for Lagrange4DelayLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Lagrange4DelayLine {
    pub fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_BUFFER_LEN],
            write_pos: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        DELAY_BUFFER_LEN
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    pub fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sanitize_sample(sample);
        self.write_pos = (self.write_pos + 1) & DELAY_BUFFER_MASK;
    }

    pub fn read_fractional(&self, delay_samples: f32) -> f32 {
        let clamped = clamp_f32(delay_samples, MIN_DELAY_SAMPLES, MAX_DELAY_SAMPLES);
        let n_floor = floor_f32(clamped);
        let frac = clamped - n_floor;
        let n = n_floor as usize;
        let latest = (self.write_pos + DELAY_BUFFER_LEN - 1) & DELAY_BUFFER_MASK;
        let y_m1 = self.buffer[(latest + DELAY_BUFFER_LEN - (n - 1)) & DELAY_BUFFER_MASK];
        let y_0 = self.buffer[(latest + DELAY_BUFFER_LEN - n) & DELAY_BUFFER_MASK];
        let y_1 = self.buffer[(latest + DELAY_BUFFER_LEN - (n + 1)) & DELAY_BUFFER_MASK];
        let y_2 = self.buffer[(latest + DELAY_BUFFER_LEN - (n + 2)) & DELAY_BUFFER_MASK];
        lagrange4_eval(y_m1, y_0, y_1, y_2, frac)
    }

    pub fn process_sample(&mut self, input: f32, delay_samples: f32) -> f32 {
        self.push(input);
        self.read_fractional(delay_samples)
    }
}

pub fn lagrange4_eval(y_m1: f32, y_0: f32, y_1: f32, y_2: f32, frac: f32) -> f32 {
    let u = clamp_f32(frac, 0.0, 1.0);
    let um1 = u - 1.0;
    let um2 = u - 2.0;
    let up1 = u + 1.0;
    let c_m1 = -(u * um1 * um2) * (1.0 / 6.0);
    let c_0 = (up1 * um1 * um2) * 0.5;
    let c_1 = -(up1 * u * um2) * 0.5;
    let c_2 = (up1 * u * um1) * (1.0 / 6.0);
    sanitize_sample(c_m1 * y_m1 + c_0 * y_0 + c_1 * y_1 + c_2 * y_2)
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadSection {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadSection {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn configure_peaking(&mut self, freq_hz: f32, q: f32, gain_db: f32, sample_rate_hz: f32) {
        if abs_f32(gain_db) < 0.01 {
            (self.b0, self.b1, self.b2, self.a1, self.a2) = (1.0, 0.0, 0.0, 0.0, 0.0);
            return;
        }
        let turns = clamp_f32(freq_hz, 20.0, sample_rate_hz * 0.45) / sample_rate_hz;
        let amp = exp_approx(gain_db * (LN10_F32 / 40.0));
        let alpha = sin_turns(turns) / (2.0 * clamp_f32(q, 0.25, 10.0));
        let cos_w = cos_turns(turns);
        let inv_a0 = 1.0 / (1.0 + alpha / amp);
        self.b0 = (1.0 + alpha * amp) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = (1.0 - alpha * amp) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha / amp) * inv_a0;
    }

    fn configure_lowpass(&mut self, freq_hz: f32, q: f32, sample_rate_hz: f32) {
        let turns = clamp_f32(freq_hz, 100.0, sample_rate_hz * 0.46) / sample_rate_hz;
        let alpha = sin_turns(turns) / (2.0 * clamp_f32(q, 0.35, 2.0));
        let cos_w = cos_turns(turns);
        let omc = 1.0 - cos_w;
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (omc * 0.5) * inv_a0;
        self.b1 = omc * inv_a0;
        self.b2 = (omc * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn magnitude_at(&self, freq_hz: f32, sample_rate_hz: f32) -> f32 {
        let turns = clamp_f32(freq_hz / sample_rate_hz, 0.0, 0.499);
        let (cos1, sin1) = (cos_turns(turns), sin_turns(turns));
        let (cos2, sin2) = (cos_turns(turns * 2.0), sin_turns(turns * 2.0));
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= EPSILON_F32 {
            1.0
        } else {
            sqrt_approx((num_re * num_re + num_im * num_im) / den_sq)
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_sample(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_sample(self.b2 * x - self.a2 * y);
        sanitize_sample(y)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TapeHeadFilter {
    sample_rate_hz: f32,
    speed: TapeSpeedIps,
    effective_cutoff_hz: f32,
    hf_stage_one_coeff: f32,
    hf_stage_one_state: f32,
    hf_biquad: BiquadSection,
    head_bump_biquad: BiquadSection,
    dc_coeff: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
}

impl TapeHeadFilter {
    pub fn new(config: &TapeFlutterWowConfig) -> Self {
        let mut filter = Self::default();
        filter.update_config(config);
        filter
    }

    pub fn update_config(&mut self, config: &TapeFlutterWowConfig) {
        self.sample_rate_hz = config.sample_rate_hz;
        self.speed = config.speed;
        self.effective_cutoff_hz = config.effective_hf_cutoff_hz();
        let sr = clamp_f32(
            config.sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        );
        self.dc_coeff = exp_approx(-TAU_F32 * 8.0 / sr);

        let (bump_hz, bump_q, _, hf_damp, lpf_q) = self.speed.acoustic_params();
        let omega = TAU_F32 * self.effective_cutoff_hz / self.sample_rate_hz;
        let stage_one_omega = clamp_f32(omega * (1.25 / hf_damp), 0.01, PI_F32 * 0.95);
        self.hf_stage_one_coeff = 1.0 - exp_approx(-stage_one_omega);

        self.hf_biquad
            .configure_lowpass(self.effective_cutoff_hz, lpf_q, self.sample_rate_hz);
        self.head_bump_biquad.configure_peaking(
            bump_hz,
            bump_q,
            config.head_bump_db,
            self.sample_rate_hz,
        );
    }

    pub fn reset(&mut self) {
        self.hf_stage_one_state = 0.0;
        self.hf_biquad.reset();
        self.head_bump_biquad.reset();
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
    }

    pub fn process_pre_head(&mut self, input: f32) -> f32 {
        let bumped = self.head_bump_biquad.process(input);
        let stage_one = sanitize_sample(
            self.hf_stage_one_state + self.hf_stage_one_coeff * (bumped - self.hf_stage_one_state),
        );
        self.hf_stage_one_state = stage_one;
        self.hf_biquad.process(stage_one)
    }

    pub fn process_post_dc(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(x - self.dc_prev_in + self.dc_coeff * self.dc_prev_out);
        self.dc_prev_in = x;
        self.dc_prev_out = y;
        y
    }

    pub fn effective_cutoff_hz(&self) -> f32 {
        self.effective_cutoff_hz
    }

    pub fn magnitude_response_db(&self, freq_hz: f32) -> f32 {
        let turns = clamp_f32(freq_hz / self.sample_rate_hz, 0.0, 0.499);
        let a = 1.0 - self.hf_stage_one_coeff;
        let den_sq = 1.0 + a * a - 2.0 * a * cos_turns(turns);
        let stage_one_mag = if den_sq <= EPSILON_F32 {
            1.0
        } else {
            self.hf_stage_one_coeff / sqrt_approx(den_sq)
        };
        let lpf_mag = self.hf_biquad.magnitude_at(freq_hz, self.sample_rate_hz);
        let bump_mag = self
            .head_bump_biquad
            .magnitude_at(freq_hz, self.sample_rate_hz);
        linear_to_db(stage_one_mag * lpf_mag * bump_mag)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TapeSoftSaturator {
    topology: SaturationTopology,
    drive_db: f32,
    drive_linear: f32,
    bias_asymmetry: f32,
    auto_gain_comp: bool,
    comp_linear: f32,
    comp_db: f32,
    hysteresis_state: f32,
    hysteresis_coeff: f32,
    drive_smoother: OnePoleSmoother,
    comp_smoother: OnePoleSmoother,
}

impl TapeSoftSaturator {
    pub fn new(config: &TapeFlutterWowConfig) -> Self {
        let mut sat = Self::default();
        sat.update_config(config);
        sat.reset();
        sat
    }

    pub fn shape_static(topology: SaturationTopology, x: f32, bias: f32) -> f32 {
        let b = bias * 0.25;
        let biased = x + b;
        match topology {
            SaturationTopology::SymmetricSoftClip => tanh_approx(x),
            SaturationTopology::AsymmetricTapeHysteresis => {
                let offset = tanh_approx(b);
                let core_curve = tanh_approx(biased) - offset;
                let soft_tail = biased / (1.0 + abs_f32(biased) * 0.65) - offset;
                0.82 * core_curve + 0.18 * soft_tail
            }
            SaturationTopology::WarmTriodeTape => {
                let offset_alg = b / sqrt_approx(1.0 + b * b);
                let soft_alg = biased / sqrt_approx(1.0 + biased * biased) - offset_alg;
                let harmonic_warm = tanh_approx(biased * 1.15) - tanh_approx(b * 1.15);
                0.60 * soft_alg + 0.40 * harmonic_warm
            }
        }
    }

    pub fn compute_compensation(
        topology: SaturationTopology,
        drive_linear: f32,
        bias: f32,
        enabled: bool,
    ) -> f32 {
        if !enabled {
            return 1.0;
        }
        let ref_level = 0.25;
        let pos = Self::shape_static(topology, ref_level * drive_linear, bias);
        let neg = Self::shape_static(topology, -ref_level * drive_linear, bias);
        let eff_gain = (abs_f32(pos) + abs_f32(neg)) * 0.5 / ref_level;
        if eff_gain <= 0.05 {
            1.0
        } else {
            clamp_f32(1.0 / eff_gain, 0.125, 2.0)
        }
    }

    pub fn update_config(&mut self, config: &TapeFlutterWowConfig) {
        self.topology = config.saturation_topology;
        self.drive_db = config.drive_db;
        self.drive_linear = db_to_linear(config.drive_db);
        self.bias_asymmetry = config.bias_asymmetry;
        self.auto_gain_comp = config.auto_gain_comp;
        self.comp_linear = Self::compute_compensation(
            self.topology,
            self.drive_linear,
            self.bias_asymmetry,
            self.auto_gain_comp,
        );
        self.comp_db = linear_to_db(self.comp_linear);
        let hyst_coeff = 1.0 - exp_approx(-TAU_F32 * 4200.0 / config.sample_rate_hz);
        self.hysteresis_coeff = clamp_f32(hyst_coeff, 0.05, 0.95);
        self.drive_smoother.set_time_ms(8.0, config.sample_rate_hz);
        self.comp_smoother.set_time_ms(8.0, config.sample_rate_hz);
    }

    pub fn reset(&mut self) {
        self.hysteresis_state = 0.0;
        self.drive_smoother.reset(self.drive_linear);
        self.comp_smoother.reset(self.comp_linear);
    }

    pub fn process_sample(&mut self, input: f32) -> (f32, bool) {
        let drive = self.drive_smoother.step(self.drive_linear);
        let comp = self.comp_smoother.step(self.comp_linear);
        let driven = sanitize_sample(input * drive);
        let soft_limited = abs_f32(driven) > 0.85;
        let shaped = match self.topology {
            SaturationTopology::SymmetricSoftClip => Self::shape_static(self.topology, driven, 0.0),
            SaturationTopology::AsymmetricTapeHysteresis => {
                let mem_in = driven + 0.14 * self.hysteresis_state;
                let nonlin = Self::shape_static(self.topology, mem_in, self.bias_asymmetry);
                self.hysteresis_state = sanitize_sample(
                    self.hysteresis_state
                        + self.hysteresis_coeff * (nonlin - self.hysteresis_state),
                );
                0.88 * nonlin + 0.12 * self.hysteresis_state
            }
            SaturationTopology::WarmTriodeTape => {
                Self::shape_static(self.topology, driven, self.bias_asymmetry)
            }
        };
        (sanitize_sample(shaped * comp), soft_limited)
    }

    pub fn gain_comp_db(&self) -> f32 {
        self.comp_db
    }

    pub fn drive_db(&self) -> f32 {
        self.drive_db
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeCalibrationReport {
    pub hf_response_10khz_db: f32,
    pub hf_response_16khz_db: f32,
    pub head_bump_peak_db: f32,
    pub saturation_comp_db: f32,
    pub peak_pitch_deviation_cents: f32,
    pub nominal_latency_ms: f32,
}

pub fn analyze_tape_calibration(
    config: &TapeFlutterWowConfig,
) -> Result<TapeCalibrationReport, TapeDspError> {
    config.validate()?;
    let head = TapeHeadFilter::new(config);
    let sat = TapeSoftSaturator::new(config);
    let lfo = DualSpeedTransportLfo::new(config, 0.0, 0x1234_5678);
    Ok(TapeCalibrationReport {
        hf_response_10khz_db: head.magnitude_response_db(10000.0),
        hf_response_16khz_db: head.magnitude_response_db(16000.0),
        head_bump_peak_db: head.magnitude_response_db(config.speed.head_bump_freq_hz()),
        saturation_comp_db: sat.gain_comp_db(),
        peak_pitch_deviation_cents: config.estimated_peak_pitch_cents(),
        nominal_latency_ms: lfo.base_delay_ms(),
    })
}

#[derive(Debug, Clone, Default)]
pub struct TapeFlutterWowChannel {
    config: TapeFlutterWowConfig,
    lfo: DualSpeedTransportLfo,
    delay_line: Lagrange4DelayLine,
    head_filter: TapeHeadFilter,
    saturator: TapeSoftSaturator,
    mix_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    phase_offset_turns: f32,
    rng_seed: u32,
    input_peak: f32,
    output_peak: f32,
    input_sq_accum: f32,
    output_sq_accum: f32,
    rms_window_count: u32,
    last_lfo: LfoModulationFrame,
    processed_frames: u64,
    soft_limited_samples: u64,
}

impl TapeFlutterWowChannel {
    pub fn new(
        config: TapeFlutterWowConfig,
        phase_offset_turns: f32,
        seed: u32,
    ) -> Result<Self, TapeDspError> {
        let mut ch = Self {
            phase_offset_turns: wrap_phase_unit(phase_offset_turns),
            rng_seed: seed,
            ..Self::default()
        };
        ch.set_config(config)?;
        ch.reset();
        Ok(ch)
    }

    pub fn set_config(&mut self, config: TapeFlutterWowConfig) -> Result<(), TapeDspError> {
        config.validate()?;
        self.lfo.update_config(&config);
        self.head_filter.update_config(&config);
        self.saturator.update_config(&config);
        self.mix_smoother.set_time_ms(6.0, config.sample_rate_hz);
        self.trim_smoother.set_time_ms(6.0, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> TapeFlutterWowConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.lfo.reset(self.phase_offset_turns, self.rng_seed);
        self.delay_line.reset();
        self.head_filter.reset();
        self.saturator.reset();
        self.mix_smoother.reset(self.config.dry_wet_mix);
        self.trim_smoother
            .reset(db_to_linear(self.config.output_trim_db));
        self.reset_meters();
        self.processed_frames = 0;
        self.soft_limited_samples = 0;
        let base_delay_ms = self.lfo.base_delay_ms();
        self.last_lfo = LfoModulationFrame {
            total_delay_ms: base_delay_ms,
            delay_samples: base_delay_ms * 0.001 * self.config.sample_rate_hz,
            ..LfoModulationFrame::default()
        };
    }

    pub fn reset_meters(&mut self) {
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.input_sq_accum = 0.0;
        self.output_sq_accum = 0.0;
        self.rms_window_count = 0;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let lfo_frame = self.lfo.step();
        let delayed = self.delay_line.process_sample(dry, lfo_frame.delay_samples);
        let head_shaped = self.head_filter.process_pre_head(delayed);
        let (saturated, soft_limited) = self.saturator.process_sample(head_shaped);
        let wet = self.head_filter.process_post_dc(saturated);

        let mix = self.mix_smoother.step(self.config.dry_wet_mix);
        let trim = self
            .trim_smoother
            .step(db_to_linear(self.config.output_trim_db));
        let output = sanitize_sample((dry * (1.0 - mix) + wet * mix) * trim);

        self.input_peak = self.input_peak.max(abs_f32(dry));
        self.output_peak = self.output_peak.max(abs_f32(output));
        self.input_sq_accum += dry * dry;
        self.output_sq_accum += output * output;
        self.rms_window_count = self.rms_window_count.saturating_add(1);
        self.processed_frames = self.processed_frames.saturating_add(1);
        if soft_limited {
            self.soft_limited_samples = self.soft_limited_samples.saturating_add(1);
        }
        self.last_lfo = lfo_frame;
        output
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), TapeDspError> {
        if input.len() != output.len() {
            return Err(TapeDspError::BufferLengthMismatch);
        }
        for (dst, &src) in output.iter_mut().zip(input.iter()) {
            *dst = self.process_sample(src);
        }
        Ok(())
    }

    pub fn telemetry(&self) -> TapeTelemetrySnapshot {
        let (in_rms, out_rms) = if self.rms_window_count > 0 {
            let inv_n = 1.0 / (self.rms_window_count as f32);
            (
                sqrt_approx(self.input_sq_accum * inv_n),
                sqrt_approx(self.output_sq_accum * inv_n),
            )
        } else {
            (0.0, 0.0)
        };
        TapeTelemetrySnapshot {
            input_peak: self.input_peak,
            output_peak: self.output_peak,
            input_rms: in_rms,
            output_rms: out_rms,
            current_wow_ms: self.last_lfo.wow_ms,
            current_flutter_ms: self.last_lfo.flutter_ms,
            total_delay_ms: self.last_lfo.total_delay_ms,
            pitch_deviation_cents: self.last_lfo.pitch_deviation_cents,
            saturation_gain_comp_db: self.saturator.gain_comp_db(),
            hf_effective_cutoff_hz: self.head_filter.effective_cutoff_hz(),
            processed_frames: self.processed_frames,
            soft_limited_samples: self.soft_limited_samples,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TapeFlutterWowStereoProcessor {
    left: TapeFlutterWowChannel,
    right: TapeFlutterWowChannel,
}

impl TapeFlutterWowStereoProcessor {
    pub fn new(config: TapeFlutterWowConfig) -> Result<Self, TapeDspError> {
        config.validate()?;
        let left = TapeFlutterWowChannel::new(config, 0.0, 0x1357_9bdf)?;
        let right = TapeFlutterWowChannel::new(config, config.stereo_phase_offset, 0x2468_ace1)?;
        Ok(Self { left, right })
    }

    pub fn set_config(&mut self, config: TapeFlutterWowConfig) -> Result<(), TapeDspError> {
        config.validate()?;
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        self.right.phase_offset_turns = wrap_phase_unit(config.stereo_phase_offset);
        Ok(())
    }

    pub fn config(&self) -> TapeFlutterWowConfig {
        self.left.config()
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn reset_meters(&mut self) {
        self.left.reset_meters();
        self.right.reset_meters();
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        (
            self.left.process_sample(left_in),
            self.right.process_sample(right_in),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), TapeDspError> {
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || right_in.len() != right_out.len()
        {
            return Err(TapeDspError::BufferLengthMismatch);
        }
        for idx in 0..left_in.len() {
            let (ol, or) = self.process_frame(left_in[idx], right_in[idx]);
            left_out[idx] = ol;
            right_out[idx] = or;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), TapeDspError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(TapeDspError::InvalidInterleavedLength);
        }
        for pair in interleaved.chunks_exact_mut(2) {
            let (ol, or) = self.process_frame(pair[0], pair[1]);
            pair[0] = ol;
            pair[1] = or;
        }
        Ok(())
    }

    pub fn telemetry_combined(&self) -> TapeTelemetrySnapshot {
        let (tl, tr) = (self.left.telemetry(), self.right.telemetry());
        let rms = |a: f32, b: f32| sqrt_approx(0.5 * (a * a + b * b));
        TapeTelemetrySnapshot {
            input_peak: tl.input_peak.max(tr.input_peak),
            output_peak: tl.output_peak.max(tr.output_peak),
            input_rms: rms(tl.input_rms, tr.input_rms),
            output_rms: rms(tl.output_rms, tr.output_rms),
            current_wow_ms: 0.5 * (tl.current_wow_ms + tr.current_wow_ms),
            current_flutter_ms: 0.5 * (tl.current_flutter_ms + tr.current_flutter_ms),
            total_delay_ms: 0.5 * (tl.total_delay_ms + tr.total_delay_ms),
            pitch_deviation_cents: 0.5 * (tl.pitch_deviation_cents + tr.pitch_deviation_cents),
            saturation_gain_comp_db: tl.saturation_gain_comp_db,
            hf_effective_cutoff_hz: tl.hf_effective_cutoff_hz,
            processed_frames: tl.processed_frames,
            soft_limited_samples: tl
                .soft_limited_samples
                .saturating_add(tr.soft_limited_samples),
        }
    }
}

#[cfg(test)]
mod tests;
