#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = core::f64::consts::TAU;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const SPEED_OF_SOUND_MPS: f64 = 343.0;
const DELAY_BUFFER_LEN: usize = 1024;
const HORN_RADIUS_M: f64 = 0.18;
const DRUM_RADIUS_M: f64 = 0.24;
const BASE_HORN_DELAY_MS: f64 = 0.72;
const BASE_DRUM_DELAY_MS: f64 = 0.96;
const DC_BLOCK_HZ: f64 = 15.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 100.0;
const MAX_CROSSOVER_HZ: f64 = 8_000.0;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn wrap_two_pi(x: f64) -> f64 {
    let turns = floor_f64(x / TWO_PI);
    let mut r = x - turns * TWO_PI;
    if r >= TWO_PI {
        r -= TWO_PI;
    }
    if r < 0.0 {
        r += TWO_PI;
    }
    r
}

#[inline]
fn sin_f64(x: f64) -> f64 {
    let mut a = wrap_two_pi(x);
    if a > PI {
        a -= TWO_PI;
    }
    if a > HALF_PI {
        a = PI - a;
    } else if a < -HALF_PI {
        a = -PI - a;
    }
    let a2 = a * a;
    let mut p = -1.0 / 1_307_674_368_000.0;
    p = p * a2 + 1.0 / 6_227_020_800.0;
    p = p * a2 - 1.0 / 39_916_800.0;
    p = p * a2 + 1.0 / 362_880.0;
    p = p * a2 - 1.0 / 5_040.0;
    p = p * a2 + 1.0 / 120.0;
    p = p * a2 - 1.0 / 6.0;
    p = p * a2 + 1.0;
    a * p
}

#[inline]
fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI)
}

#[inline]
fn tan_f64(x: f64) -> f64 {
    let c = cos_f64(x);
    if abs_f64(c) < 1.0e-12 {
        if sin_f64(x) >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        sin_f64(x) / c
    }
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if x <= -40.0 {
        return 0.0;
    }
    let xc = if x > 40.0 { 40.0 } else { x };
    let kf = floor_f64(xc / LN_2 + 0.5);
    let k = kf as i64;
    let r = xc - kf * LN_2;
    let mut p = 1.0 / 40_320.0;
    p = p * r + 1.0 / 5_040.0;
    p = p * r + 1.0 / 720.0;
    p = p * r + 1.0 / 120.0;
    p = p * r + 1.0 / 24.0;
    p = p * r + 1.0 / 6.0;
    p = p * r + 0.5;
    p = p * r + 1.0;
    p = p * r + 1.0;
    let exp_bits = ((k + 1023) as u64) << 52;
    p * f64::from_bits(exp_bits)
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotarySpeakerError {
    InvalidSampleRate,
    InvalidCrossoverHz,
    InvalidRotorSpeedHz,
    InvalidInertiaSeconds,
    InvalidMicAngleDeg,
    InvalidMicSpread,
    InvalidDopplerDepth,
    InvalidAmDepth,
    InvalidBalanceDb,
    InvalidTubeDrive,
    InvalidTubeBias,
    InvalidMix,
    InvalidOutputGainDb,
    BufferLengthMismatch,
}

impl RotarySpeakerError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverHz => {
                "分频频率必须为有限正数，且位于 100 Hz 至奈奎斯特频率 0.45 倍之间"
            }
            Self::InvalidRotorSpeedHz => "号角或低音鼓转速必须为有限正数且慢速不得大于快速",
            Self::InvalidInertiaSeconds => "转子加减速惯性时间常数必须为有限正数且在合理范围内",
            Self::InvalidMicAngleDeg => "麦克风拾音夹角必须为有限值且位于 0 至 180 度之间",
            Self::InvalidMicSpread => "立体声麦克风展宽系数必须位于 0.0 至 1.0 之间",
            Self::InvalidDopplerDepth => "多普勒调制深度必须位于 0.0 至 2.0 之间",
            Self::InvalidAmDepth => "方向性调幅深度必须位于 0.0 至 0.95 之间",
            Self::InvalidBalanceDb => "号角或低音鼓平衡增益必须位于 -18 dB 至 18 dB 之间",
            Self::InvalidTubeDrive => "电子管前级驱动量必须位于 0.0 至 1.0 之间",
            Self::InvalidTubeBias => "电子管前级偏置必须位于 -0.5 至 0.5 之间",
            Self::InvalidMix => "干湿混合比例必须位于 0.0 至 1.0 之间",
            Self::InvalidOutputGainDb => "输出增益必须位于 -24 dB 至 24 dB 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for RotarySpeakerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for RotarySpeakerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotorSpeedMode {
    Stop,
    Slow,
    Fast,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotarySpeakerConfig {
    pub sample_rate_hz: f64,
    pub crossover_hz: f64,
    pub horn_slow_hz: f64,
    pub horn_fast_hz: f64,
    pub drum_slow_hz: f64,
    pub drum_fast_hz: f64,
    pub horn_accel_sec: f64,
    pub horn_decel_sec: f64,
    pub drum_accel_sec: f64,
    pub drum_decel_sec: f64,
    pub horn_mic_angle_deg: f64,
    pub drum_mic_angle_deg: f64,
    pub mic_spread: f64,
    pub doppler_depth: f64,
    pub horn_am_depth: f64,
    pub drum_am_depth: f64,
    pub horn_balance_db: f64,
    pub drum_balance_db: f64,
    pub tube_drive: f64,
    pub tube_bias: f64,
    pub dry_wet_mix: f64,
    pub output_gain_db: f64,
}

impl Default for RotarySpeakerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_hz: 800.0,
            horn_slow_hz: 0.8,
            horn_fast_hz: 6.8,
            drum_slow_hz: 0.67,
            drum_fast_hz: 5.9,
            horn_accel_sec: 0.8,
            horn_decel_sec: 1.2,
            drum_accel_sec: 3.5,
            drum_decel_sec: 4.2,
            horn_mic_angle_deg: 120.0,
            drum_mic_angle_deg: 90.0,
            mic_spread: 0.85,
            doppler_depth: 1.0,
            horn_am_depth: 0.45,
            drum_am_depth: 0.35,
            horn_balance_db: 0.0,
            drum_balance_db: 0.0,
            tube_drive: 0.25,
            tube_bias: 0.12,
            dry_wet_mix: 1.0,
            output_gain_db: 0.0,
        }
    }
}

impl RotarySpeakerConfig {
    pub fn validate(&self) -> Result<(), RotarySpeakerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RotarySpeakerError::InvalidSampleRate);
        }
        let max_xover = (self.sample_rate_hz * 0.45).min(MAX_CROSSOVER_HZ);
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > max_xover
        {
            return Err(RotarySpeakerError::InvalidCrossoverHz);
        }
        if !self.horn_slow_hz.is_finite()
            || !self.horn_fast_hz.is_finite()
            || !self.drum_slow_hz.is_finite()
            || !self.drum_fast_hz.is_finite()
            || self.horn_slow_hz < 0.05
            || self.horn_slow_hz > 5.0
            || self.horn_fast_hz < 0.5
            || self.horn_fast_hz > 20.0
            || self.horn_slow_hz > self.horn_fast_hz
            || self.drum_slow_hz < 0.05
            || self.drum_slow_hz > 5.0
            || self.drum_fast_hz < 0.5
            || self.drum_fast_hz > 20.0
            || self.drum_slow_hz > self.drum_fast_hz
        {
            return Err(RotarySpeakerError::InvalidRotorSpeedHz);
        }
        if !self.horn_accel_sec.is_finite()
            || !self.horn_decel_sec.is_finite()
            || !self.drum_accel_sec.is_finite()
            || !self.drum_decel_sec.is_finite()
            || self.horn_accel_sec < 0.05
            || self.horn_accel_sec > 15.0
            || self.horn_decel_sec < 0.05
            || self.horn_decel_sec > 15.0
            || self.drum_accel_sec < 0.05
            || self.drum_accel_sec > 20.0
            || self.drum_decel_sec < 0.05
            || self.drum_decel_sec > 20.0
        {
            return Err(RotarySpeakerError::InvalidInertiaSeconds);
        }
        if !self.horn_mic_angle_deg.is_finite()
            || !self.drum_mic_angle_deg.is_finite()
            || self.horn_mic_angle_deg < 0.0
            || self.horn_mic_angle_deg > 180.0
            || self.drum_mic_angle_deg < 0.0
            || self.drum_mic_angle_deg > 180.0
        {
            return Err(RotarySpeakerError::InvalidMicAngleDeg);
        }
        if !self.mic_spread.is_finite() || self.mic_spread < 0.0 || self.mic_spread > 1.0 {
            return Err(RotarySpeakerError::InvalidMicSpread);
        }
        if !self.doppler_depth.is_finite() || self.doppler_depth < 0.0 || self.doppler_depth > 2.0 {
            return Err(RotarySpeakerError::InvalidDopplerDepth);
        }
        if !self.horn_am_depth.is_finite()
            || !self.drum_am_depth.is_finite()
            || self.horn_am_depth < 0.0
            || self.horn_am_depth > 0.95
            || self.drum_am_depth < 0.0
            || self.drum_am_depth > 0.95
        {
            return Err(RotarySpeakerError::InvalidAmDepth);
        }
        if !self.horn_balance_db.is_finite()
            || !self.drum_balance_db.is_finite()
            || self.horn_balance_db < -18.0
            || self.horn_balance_db > 18.0
            || self.drum_balance_db < -18.0
            || self.drum_balance_db > 18.0
        {
            return Err(RotarySpeakerError::InvalidBalanceDb);
        }
        if !self.tube_drive.is_finite() || self.tube_drive < 0.0 || self.tube_drive > 1.0 {
            return Err(RotarySpeakerError::InvalidTubeDrive);
        }
        if !self.tube_bias.is_finite() || self.tube_bias < -0.5 || self.tube_bias > 0.5 {
            return Err(RotarySpeakerError::InvalidTubeBias);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(RotarySpeakerError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 24.0
        {
            return Err(RotarySpeakerError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_2 * k + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT_2 * k + k2) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_2 * k + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT_2 * k + k2) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn update_lowpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let next = Self::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        self.b0 = next.b0;
        self.b1 = next.b1;
        self.b2 = next.b2;
        self.a1 = next.a1;
        self.a2 = next.a2;
    }

    fn update_highpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let next = Self::butterworth_highpass(cutoff_hz, sample_rate_hz);
        self.b0 = next.b0;
        self.b1 = next.b1;
        self.b2 = next.b2;
        self.a1 = next.a1;
        self.a2 = next.a2;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRiley4 {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
}

impl LinkwitzRiley4 {
    fn new(crossover_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp1: Biquad::butterworth_lowpass(crossover_hz, sample_rate_hz),
            lp2: Biquad::butterworth_lowpass(crossover_hz, sample_rate_hz),
            hp1: Biquad::butterworth_highpass(crossover_hz, sample_rate_hz),
            hp2: Biquad::butterworth_highpass(crossover_hz, sample_rate_hz),
        }
    }

    fn update(&mut self, crossover_hz: f64, sample_rate_hz: f64) {
        self.lp1.update_lowpass(crossover_hz, sample_rate_hz);
        self.lp2.update_lowpass(crossover_hz, sample_rate_hz);
        self.hp1.update_highpass(crossover_hz, sample_rate_hz);
        self.hp2.update_highpass(crossover_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

#[derive(Debug, Clone)]
struct DelayLine {
    buffer: [f64; DELAY_BUFFER_LEN],
    write_idx: usize,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_BUFFER_LEN],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; DELAY_BUFFER_LEN];
        self.write_idx = 0;
    }

    #[inline]
    fn push(&mut self, sample: f64) {
        self.buffer[self.write_idx] = sample;
        self.write_idx = (self.write_idx + 1) & (DELAY_BUFFER_LEN - 1);
    }

    #[inline]
    fn read_cubic(&self, delay_samples: f64) -> f64 {
        let max_delay = (DELAY_BUFFER_LEN - 4) as f64;
        let d = clamp_f64(delay_samples, 1.0, max_delay);
        let d_int = floor_f64(d);
        let frac = d - d_int;
        let mask = DELAY_BUFFER_LEN - 1;
        let base = (self.write_idx + DELAY_BUFFER_LEN - 1 - d_int as usize) & mask;
        let y0 = self.buffer[(base + 1) & mask];
        let y1 = self.buffer[base];
        let y2 = self.buffer[(base + DELAY_BUFFER_LEN - 1) & mask];
        let y3 = self.buffer[(base + DELAY_BUFFER_LEN - 2) & mask];
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone, Copy)]
struct RotorState {
    current_hz: f64,
    target_hz: f64,
    phase_rad: f64,
    accel_sec: f64,
    decel_sec: f64,
}

impl RotorState {
    fn new(initial_hz: f64, accel_sec: f64, decel_sec: f64) -> Self {
        Self {
            current_hz: initial_hz,
            target_hz: initial_hz,
            phase_rad: 0.0,
            accel_sec,
            decel_sec,
        }
    }

    fn set_target(&mut self, target_hz: f64) {
        self.target_hz = target_hz;
    }

    fn set_inertia(&mut self, accel_sec: f64, decel_sec: f64) {
        self.accel_sec = accel_sec;
        self.decel_sec = decel_sec;
    }

    fn snap_to_target(&mut self) {
        self.current_hz = self.target_hz;
    }

    fn reset(&mut self) {
        self.phase_rad = 0.0;
        self.current_hz = self.target_hz;
    }

    #[inline]
    fn step(&mut self, sample_rate_hz: f64) -> f64 {
        let tau = if self.target_hz >= self.current_hz {
            self.accel_sec
        } else {
            self.decel_sec
        };
        let coeff = 1.0 - exp_f64(-1.0 / (tau * sample_rate_hz));
        self.current_hz += (self.target_hz - self.current_hz) * coeff;
        if self.target_hz == 0.0 && abs_f64(self.current_hz) < 1.0e-4 {
            self.current_hz = 0.0;
        }
        let phase = self.phase_rad;
        self.phase_rad = wrap_two_pi(self.phase_rad + TWO_PI * self.current_hz / sample_rate_hz);
        phase
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    coeff: f64,
    x_prev: f64,
    y_prev: f64,
}

impl DcBlocker {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let coeff = exp_f64(-TWO_PI * cutoff_hz / sample_rate_hz);
        Self {
            coeff,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x_prev + self.coeff * self.y_prev;
        self.x_prev = x;
        self.y_prev = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct TubePreamp {
    drive: f64,
    bias: f64,
    dc_blocker: DcBlocker,
}

impl TubePreamp {
    fn new(drive: f64, bias: f64, sample_rate_hz: f64) -> Self {
        Self {
            drive,
            bias,
            dc_blocker: DcBlocker::new(DC_BLOCK_HZ, sample_rate_hz),
        }
    }

    fn set_params(&mut self, drive: f64, bias: f64) {
        self.drive = drive;
        self.bias = bias;
    }

    fn reset(&mut self) {
        self.dc_blocker.reset();
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        if self.drive <= 1.0e-6 {
            return x;
        }
        let pre_gain = 1.0 + self.drive * 6.0;
        let driven = x * pre_gain;
        let bias_out = tanh_f64(self.bias);
        let shaped = tanh_f64(driven + self.bias) - bias_out;
        let pos_norm = abs_f64(tanh_f64(pre_gain + self.bias) - bias_out);
        let neg_norm = abs_f64(tanh_f64(-pre_gain + self.bias) - bias_out);
        let norm = if pos_norm > neg_norm {
            pos_norm
        } else {
            neg_norm
        };
        let scaled = if norm > 1.0e-9 { shaped / norm } else { shaped };
        let blended = x * (1.0 - self.drive) + scaled * self.drive;
        self.dc_blocker.process(blended)
    }
}

#[derive(Debug, Clone)]
pub struct LeslieRotarySpeakerProcessor {
    config: RotarySpeakerConfig,
    speed_mode: RotorSpeedMode,
    crossover: LinkwitzRiley4,
    tube_preamp: TubePreamp,
    horn_delay: DelayLine,
    drum_delay: DelayLine,
    horn_rotor: RotorState,
    drum_rotor: RotorState,
    horn_gain: f64,
    drum_gain: f64,
    output_gain: f64,
    horn_mic_half_rad: f64,
    drum_mic_half_rad: f64,
}

impl LeslieRotarySpeakerProcessor {
    pub fn new(config: RotarySpeakerConfig) -> Result<Self, RotarySpeakerError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let mode = RotorSpeedMode::Slow;
        let mut proc = Self {
            config,
            speed_mode: mode,
            crossover: LinkwitzRiley4::new(config.crossover_hz, sr),
            tube_preamp: TubePreamp::new(config.tube_drive, config.tube_bias, sr),
            horn_delay: DelayLine::new(),
            drum_delay: DelayLine::new(),
            horn_rotor: RotorState::new(
                config.horn_slow_hz,
                config.horn_accel_sec,
                config.horn_decel_sec,
            ),
            drum_rotor: RotorState::new(
                config.drum_slow_hz,
                config.drum_accel_sec,
                config.drum_decel_sec,
            ),
            horn_gain: db_to_linear(config.horn_balance_db),
            drum_gain: db_to_linear(config.drum_balance_db),
            output_gain: db_to_linear(config.output_gain_db),
            horn_mic_half_rad: (config.horn_mic_angle_deg * 0.5) * PI / 180.0,
            drum_mic_half_rad: (config.drum_mic_angle_deg * 0.5) * PI / 180.0,
        };
        proc.apply_speed_targets();
        Ok(proc)
    }

    fn apply_speed_targets(&mut self) {
        let (horn_hz, drum_hz) = match self.speed_mode {
            RotorSpeedMode::Stop => (0.0, 0.0),
            RotorSpeedMode::Slow => (self.config.horn_slow_hz, self.config.drum_slow_hz),
            RotorSpeedMode::Fast => (self.config.horn_fast_hz, self.config.drum_fast_hz),
        };
        self.horn_rotor.set_target(horn_hz);
        self.drum_rotor.set_target(drum_hz);
    }

    pub fn set_speed_mode(&mut self, mode: RotorSpeedMode) {
        self.speed_mode = mode;
        self.apply_speed_targets();
    }

    pub fn speed_mode(&self) -> RotorSpeedMode {
        self.speed_mode
    }

    pub fn config(&self) -> &RotarySpeakerConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: RotarySpeakerConfig) -> Result<(), RotarySpeakerError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.horn_gain = db_to_linear(config.horn_balance_db);
        self.drum_gain = db_to_linear(config.drum_balance_db);
        self.output_gain = db_to_linear(config.output_gain_db);
        self.horn_mic_half_rad = (config.horn_mic_angle_deg * 0.5) * PI / 180.0;
        self.drum_mic_half_rad = (config.drum_mic_angle_deg * 0.5) * PI / 180.0;
        self.horn_rotor
            .set_inertia(config.horn_accel_sec, config.horn_decel_sec);
        self.drum_rotor
            .set_inertia(config.drum_accel_sec, config.drum_decel_sec);
        self.tube_preamp
            .set_params(config.tube_drive, config.tube_bias);
        self.apply_speed_targets();
        if sr_changed {
            self.crossover = LinkwitzRiley4::new(config.crossover_hz, config.sample_rate_hz);
            self.tube_preamp =
                TubePreamp::new(config.tube_drive, config.tube_bias, config.sample_rate_hz);
            self.reset();
        } else {
            self.crossover
                .update(config.crossover_hz, config.sample_rate_hz);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.tube_preamp.reset();
        self.horn_delay.reset();
        self.drum_delay.reset();
        self.horn_rotor.reset();
        self.drum_rotor.reset();
    }

    pub fn snap_rotors_to_target(&mut self) {
        self.horn_rotor.snap_to_target();
        self.drum_rotor.snap_to_target();
    }

    pub fn horn_speed_hz(&self) -> f64 {
        self.horn_rotor.current_hz
    }

    pub fn drum_speed_hz(&self) -> f64 {
        self.drum_rotor.current_hz
    }

    pub fn horn_phase_rad(&self) -> f64 {
        self.horn_rotor.phase_rad
    }

    pub fn drum_phase_rad(&self) -> f64 {
        self.drum_rotor.phase_rad
    }

    #[inline]
    fn mic_doppler_and_am(
        delay_line: &DelayLine,
        phase_rad: f64,
        mic_angle_rad: f64,
        radius_m: f64,
        base_delay_ms: f64,
        doppler_depth: f64,
        am_depth: f64,
        sample_rate_hz: f64,
    ) -> f64 {
        let rel = phase_rad - mic_angle_rad;
        let cos_r = cos_f64(rel);
        let delay_offset_sec = -(radius_m / SPEED_OF_SOUND_MPS) * cos_r * doppler_depth;
        let delay_samples = (base_delay_ms * 1.0e-3 + delay_offset_sec) * sample_rate_hz;
        let sample = delay_line.read_cubic(delay_samples);
        let am = 1.0 - am_depth * (0.5 - 0.5 * cos_r);
        sample * am
    }

    #[inline]
    pub fn process_sample(&mut self, input_left: f64, input_right: f64) -> (f64, f64) {
        let mono_in = 0.5 * (input_left + input_right);
        let driven = self.tube_preamp.process(mono_in);
        let (low_band, high_band) = self.crossover.split(driven);

        self.horn_delay.push(high_band * self.horn_gain);
        self.drum_delay.push(low_band * self.drum_gain);

        let sr = self.config.sample_rate_hz;
        let horn_phase = self.horn_rotor.step(sr);
        let drum_phase = self.drum_rotor.step(sr);

        let horn_l = Self::mic_doppler_and_am(
            &self.horn_delay,
            horn_phase,
            -self.horn_mic_half_rad,
            HORN_RADIUS_M,
            BASE_HORN_DELAY_MS,
            self.config.doppler_depth,
            self.config.horn_am_depth,
            sr,
        );
        let horn_r = Self::mic_doppler_and_am(
            &self.horn_delay,
            horn_phase,
            self.horn_mic_half_rad,
            HORN_RADIUS_M,
            BASE_HORN_DELAY_MS,
            self.config.doppler_depth,
            self.config.horn_am_depth,
            sr,
        );

        let drum_l = Self::mic_doppler_and_am(
            &self.drum_delay,
            drum_phase,
            -self.drum_mic_half_rad,
            DRUM_RADIUS_M,
            BASE_DRUM_DELAY_MS,
            self.config.doppler_depth,
            self.config.drum_am_depth,
            sr,
        );
        let drum_r = Self::mic_doppler_and_am(
            &self.drum_delay,
            drum_phase,
            self.drum_mic_half_rad,
            DRUM_RADIUS_M,
            BASE_DRUM_DELAY_MS,
            self.config.doppler_depth,
            self.config.drum_am_depth,
            sr,
        );

        let raw_l = horn_l + drum_l;
        let raw_r = horn_r + drum_r;
        let mid = 0.5 * (raw_l + raw_r);
        let side = 0.5 * (raw_l - raw_r) * self.config.mic_spread;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let mix = self.config.dry_wet_mix;
        let dry = 1.0 - mix;
        let out_l = (input_left * dry + wet_l * mix) * self.output_gain;
        let out_r = (input_right * dry + wet_r * mix) * self.output_gain;
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), RotarySpeakerError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(RotarySpeakerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < len {
            let (ol, or) = self.process_sample(in_left[i], in_right[i]);
            out_left[i] = ol;
            out_right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_mono_to_stereo(
        &mut self,
        input: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), RotarySpeakerError> {
        let len = input.len();
        if out_left.len() != len || out_right.len() != len {
            return Err(RotarySpeakerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < len {
            let (ol, or) = self.process_sample(input[i], input[i]);
            out_left[i] = ol;
            out_right[i] = or;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
