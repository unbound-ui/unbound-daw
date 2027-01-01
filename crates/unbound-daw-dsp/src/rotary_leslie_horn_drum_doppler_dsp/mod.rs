#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = PI * 2.0;
const HALF_PI: f64 = PI * 0.5;
const LN2: f64 = core::f64::consts::LN_2;
const SPEED_OF_SOUND_MPS: f64 = 343.0;
const DENORMAL_FLOOR_F64: f64 = 1.0e-20;
const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 200.0;
const MAX_CROSSOVER_HZ: f64 = 2_500.0;
const MIN_ROTOR_HZ: f64 = 0.0;
const MAX_ROTOR_HZ: f64 = 20.0;
const MIN_ACCEL_MS: f64 = 10.0;
const MAX_ACCEL_MS: f64 = 30_000.0;
const MIN_RADIUS_M: f64 = 0.01;
const MAX_RADIUS_M: f64 = 1.0;
const MAX_DOPPLER_DEPTH: f64 = 2.0;
const MAX_AIR_DAMPING_HZ: f64 = 22_000.0;
const MIN_AIR_DAMPING_HZ: f64 = 1_500.0;
const MAX_ROTOR_LEVEL: f64 = 2.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const DELAY_CAPACITY: usize = 2048;
const BASE_DELAY_SAMPLES: f64 = 64.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotaryDopplerError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidSpeedHz,
    InvalidAccelTimeMs,
    InvalidHornRadiusM,
    InvalidDrumRadiusM,
    InvalidDopplerDepth,
    InvalidAmDepth,
    InvalidMicSpreadDeg,
    InvalidAirDampingHz,
    InvalidHornLevel,
    InvalidDrumLevel,
    InvalidDrive,
    InvalidMix,
    InvalidOutputGainDb,
    InvalidBufferLength,
    NotFiniteValue,
}

impl RotaryDopplerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 Hz 至 384000 Hz）",
            Self::InvalidCrossoverFreq => "高低音分频点超出允许范围（200 Hz 至 2500 Hz）",
            Self::InvalidSpeedHz => "转子目标转速超出允许范围（0 Hz 至 20 Hz）",
            Self::InvalidAccelTimeMs => "转子加减速惯性时间超出允许范围（10 ms 至 30000 ms）",
            Self::InvalidHornRadiusM => "高音号角旋转半径超出允许范围（0.01 m 至 1.0 m）",
            Self::InvalidDrumRadiusM => "低音鼓轮旋转半径超出允许范围（0.01 m 至 1.0 m）",
            Self::InvalidDopplerDepth => "多普勒调制深度超出允许范围（0.0 至 2.0）",
            Self::InvalidAmDepth => "方向性幅度调制深度超出允许范围（0.0 至 1.0）",
            Self::InvalidMicSpreadDeg => "立体声拾音夹角超出允许范围（0 度至 180 度）",
            Self::InvalidAirDampingHz => "空气吸收低通截止频率超出允许范围（1500 Hz 至 22000 Hz）",
            Self::InvalidHornLevel => "高音号角输出电平超出允许范围（0.0 至 2.0）",
            Self::InvalidDrumLevel => "低音鼓轮输出电平超出允许范围（0.0 至 2.0）",
            Self::InvalidDrive => "前置软饱和驱动量超出允许范围（0.0 至 1.0）",
            Self::InvalidMix => "干湿比混合参数超出允许范围（0.0 至 1.0）",
            Self::InvalidOutputGainDb => "输出增益超出允许范围（-24 dB 至 +24 dB）",
            Self::InvalidBufferLength => "输入或输出缓冲区长度不一致或格式非法",
            Self::NotFiniteValue => "参数包含非有限浮点数（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for RotaryDopplerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for RotaryDopplerError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotorSpeedMode {
    Slow,
    Fast,
    Brake,
}

impl RotorSpeedMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Slow => "慢速合唱",
            Self::Fast => "快速颤音",
            Self::Brake => "制动停转",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationKind {
    Linear,
    CubicHermite,
    Lagrange4,
}

impl InterpolationKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性插值",
            Self::CubicHermite => "三次埃尔米特插值",
            Self::Lagrange4 => "四点拉格朗日插值",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicTopology {
    Stereo90,
    Stereo180,
    WideXlr,
    MonoCenter,
}

impl MicTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo90 => "立体声正交拾音",
            Self::Stereo180 => "立体声对置拾音",
            Self::WideXlr => "宽声场双麦拾音",
            Self::MonoCenter => "单声道居中拾音",
        }
    }

    fn effective_spread_deg(self, configured_deg: f64) -> f64 {
        match self {
            Self::Stereo90 => 90.0,
            Self::Stereo180 => 180.0,
            Self::WideXlr => clamp_f64(configured_deg, 110.0, 180.0),
            Self::MonoCenter => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RotaryPreset {
    Classic122Slow,
    Classic122Fast,
    GospelChorus,
    PsychOrgan,
    BrakePark,
}

impl RotaryPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Classic122Slow => "经典 122 慢速合唱",
            Self::Classic122Fast => "经典 122 快速旋转",
            Self::GospelChorus => "福音风琴宽声场合唱",
            Self::PsychOrgan => "迷幻风琴强多普勒",
            Self::BrakePark => "制动驻停箱体声",
        }
    }

    pub fn config(self, sample_rate_hz: f64) -> RotaryDopplerConfig {
        let mut cfg = RotaryDopplerConfig::default_with_rate(sample_rate_hz);
        match self {
            Self::Classic122Slow => {
                cfg.speed_mode = RotorSpeedMode::Slow;
                cfg.mic_topology = MicTopology::Stereo180;
            }
            Self::Classic122Fast => {
                cfg.speed_mode = RotorSpeedMode::Fast;
                cfg.mic_topology = MicTopology::Stereo180;
                cfg.drive = 0.28;
            }
            Self::GospelChorus => {
                cfg.speed_mode = RotorSpeedMode::Slow;
                cfg.horn_slow_hz = 0.92;
                cfg.drum_slow_hz = 0.71;
                cfg.doppler_depth = 1.15;
                cfg.am_depth = 0.58;
                cfg.mic_topology = MicTopology::WideXlr;
                cfg.mic_spread_deg = 160.0;
                cfg.drive = 0.22;
            }
            Self::PsychOrgan => {
                cfg.speed_mode = RotorSpeedMode::Fast;
                cfg.horn_fast_hz = 7.6;
                cfg.drum_fast_hz = 6.3;
                cfg.doppler_depth = 1.65;
                cfg.am_depth = 0.85;
                cfg.drive = 0.45;
                cfg.air_damping_hz = 9_500.0;
            }
            Self::BrakePark => {
                cfg.speed_mode = RotorSpeedMode::Brake;
                cfg.doppler_depth = 1.0;
                cfg.am_depth = 0.5;
                cfg.drive = 0.1;
            }
        }
        cfg
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryDopplerConfig {
    pub sample_rate_hz: f64,
    pub crossover_hz: f64,
    pub horn_slow_hz: f64,
    pub horn_fast_hz: f64,
    pub horn_accel_up_ms: f64,
    pub horn_accel_down_ms: f64,
    pub horn_brake_ms: f64,
    pub horn_radius_m: f64,
    pub drum_slow_hz: f64,
    pub drum_fast_hz: f64,
    pub drum_accel_up_ms: f64,
    pub drum_accel_down_ms: f64,
    pub drum_brake_ms: f64,
    pub drum_radius_m: f64,
    pub doppler_depth: f64,
    pub am_depth: f64,
    pub mic_spread_deg: f64,
    pub air_damping_hz: f64,
    pub horn_level: f64,
    pub drum_level: f64,
    pub drive: f64,
    pub mix: f64,
    pub output_gain_db: f64,
    pub speed_mode: RotorSpeedMode,
    pub interpolation: InterpolationKind,
    pub mic_topology: MicTopology,
}

impl RotaryDopplerConfig {
    pub fn default_with_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            crossover_hz: 800.0,
            horn_slow_hz: 0.80,
            horn_fast_hz: 6.80,
            horn_accel_up_ms: 850.0,
            horn_accel_down_ms: 950.0,
            horn_brake_ms: 1_400.0,
            horn_radius_m: 0.17,
            drum_slow_hz: 0.67,
            drum_fast_hz: 5.90,
            drum_accel_up_ms: 4_500.0,
            drum_accel_down_ms: 4_800.0,
            drum_brake_ms: 6_000.0,
            drum_radius_m: 0.22,
            doppler_depth: 1.0,
            am_depth: 0.65,
            mic_spread_deg: 140.0,
            air_damping_hz: 11_500.0,
            horn_level: 1.0,
            drum_level: 1.0,
            drive: 0.15,
            mix: 1.0,
            output_gain_db: 0.0,
            speed_mode: RotorSpeedMode::Slow,
            interpolation: InterpolationKind::CubicHermite,
            mic_topology: MicTopology::Stereo180,
        }
    }

    pub fn validate(&self) -> Result<(), RotaryDopplerError> {
        let fields = [
            self.sample_rate_hz,
            self.crossover_hz,
            self.horn_slow_hz,
            self.horn_fast_hz,
            self.horn_accel_up_ms,
            self.horn_accel_down_ms,
            self.horn_brake_ms,
            self.horn_radius_m,
            self.drum_slow_hz,
            self.drum_fast_hz,
            self.drum_accel_up_ms,
            self.drum_accel_down_ms,
            self.drum_brake_ms,
            self.drum_radius_m,
            self.doppler_depth,
            self.am_depth,
            self.mic_spread_deg,
            self.air_damping_hz,
            self.horn_level,
            self.drum_level,
            self.drive,
            self.mix,
            self.output_gain_db,
        ];
        for v in fields {
            if !v.is_finite() {
                return Err(RotaryDopplerError::NotFiniteValue);
            }
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(RotaryDopplerError::InvalidSampleRate);
        }
        let max_xo = (self.sample_rate_hz * 0.45).min(MAX_CROSSOVER_HZ);
        if self.crossover_hz < MIN_CROSSOVER_HZ || self.crossover_hz > max_xo {
            return Err(RotaryDopplerError::InvalidCrossoverFreq);
        }
        if self.horn_slow_hz < MIN_ROTOR_HZ
            || self.horn_slow_hz > MAX_ROTOR_HZ
            || self.horn_fast_hz < MIN_ROTOR_HZ
            || self.horn_fast_hz > MAX_ROTOR_HZ
            || self.drum_slow_hz < MIN_ROTOR_HZ
            || self.drum_slow_hz > MAX_ROTOR_HZ
            || self.drum_fast_hz < MIN_ROTOR_HZ
            || self.drum_fast_hz > MAX_ROTOR_HZ
        {
            return Err(RotaryDopplerError::InvalidSpeedHz);
        }
        if self.horn_accel_up_ms < MIN_ACCEL_MS
            || self.horn_accel_up_ms > MAX_ACCEL_MS
            || self.horn_accel_down_ms < MIN_ACCEL_MS
            || self.horn_accel_down_ms > MAX_ACCEL_MS
            || self.horn_brake_ms < MIN_ACCEL_MS
            || self.horn_brake_ms > MAX_ACCEL_MS
            || self.drum_accel_up_ms < MIN_ACCEL_MS
            || self.drum_accel_up_ms > MAX_ACCEL_MS
            || self.drum_accel_down_ms < MIN_ACCEL_MS
            || self.drum_accel_down_ms > MAX_ACCEL_MS
            || self.drum_brake_ms < MIN_ACCEL_MS
            || self.drum_brake_ms > MAX_ACCEL_MS
        {
            return Err(RotaryDopplerError::InvalidAccelTimeMs);
        }
        if self.horn_radius_m < MIN_RADIUS_M || self.horn_radius_m > MAX_RADIUS_M {
            return Err(RotaryDopplerError::InvalidHornRadiusM);
        }
        if self.drum_radius_m < MIN_RADIUS_M || self.drum_radius_m > MAX_RADIUS_M {
            return Err(RotaryDopplerError::InvalidDrumRadiusM);
        }
        if self.doppler_depth < 0.0 || self.doppler_depth > MAX_DOPPLER_DEPTH {
            return Err(RotaryDopplerError::InvalidDopplerDepth);
        }
        if self.am_depth < 0.0 || self.am_depth > 1.0 {
            return Err(RotaryDopplerError::InvalidAmDepth);
        }
        if self.mic_spread_deg < 0.0 || self.mic_spread_deg > 180.0 {
            return Err(RotaryDopplerError::InvalidMicSpreadDeg);
        }
        if self.air_damping_hz < MIN_AIR_DAMPING_HZ || self.air_damping_hz > MAX_AIR_DAMPING_HZ {
            return Err(RotaryDopplerError::InvalidAirDampingHz);
        }
        if self.horn_level < 0.0 || self.horn_level > MAX_ROTOR_LEVEL {
            return Err(RotaryDopplerError::InvalidHornLevel);
        }
        if self.drum_level < 0.0 || self.drum_level > MAX_ROTOR_LEVEL {
            return Err(RotaryDopplerError::InvalidDrumLevel);
        }
        if self.drive < 0.0 || self.drive > 1.0 {
            return Err(RotaryDopplerError::InvalidDrive);
        }
        if self.mix < 0.0 || self.mix > 1.0 {
            return Err(RotaryDopplerError::InvalidMix);
        }
        if self.output_gain_db < MIN_GAIN_DB || self.output_gain_db > MAX_GAIN_DB {
            return Err(RotaryDopplerError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

impl Default for RotaryDopplerConfig {
    fn default() -> Self {
        Self::default_with_rate(48_000.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotaryTelemetry {
    pub horn_rate_hz: f64,
    pub drum_rate_hz: f64,
    pub horn_phase_rad: f64,
    pub drum_phase_rad: f64,
    pub horn_delay_l_samples: f64,
    pub horn_delay_r_samples: f64,
    pub drum_delay_l_samples: f64,
    pub drum_delay_r_samples: f64,
    pub peak_out_abs: f32,
    pub processed_frames: u64,
    pub non_finite_sanitized_count: u64,
    pub state_fingerprint: u64,
}

#[derive(Clone, Copy, Debug)]
struct BiquadStage {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadStage {
    fn zero() -> Self {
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

    fn set_lowpass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let omega = TWO_PI * clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.48) / sample_rate_hz;
        let (s, c) = sin_cos_f64(omega);
        let alpha = s / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 - c) * 0.5) * inv_a0;
        self.b1 = (1.0 - c) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * c) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let omega = TWO_PI * clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.48) / sample_rate_hz;
        let (s, c) = sin_cos_f64(omega);
        let alpha = s / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 + c) * 0.5) * inv_a0;
        self.b1 = -(1.0 + c) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * c) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal_f64(self.b0 * x + self.z1);
        let next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1 = flush_denormal_f64(next_z1);
        self.z2 = flush_denormal_f64(next_z2);
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct LinkwitzRileyCrossover4 {
    lp1: BiquadStage,
    lp2: BiquadStage,
    hp1: BiquadStage,
    hp2: BiquadStage,
}

impl LinkwitzRileyCrossover4 {
    fn new(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let mut xo = Self {
            lp1: BiquadStage::zero(),
            lp2: BiquadStage::zero(),
            hp1: BiquadStage::zero(),
            hp2: BiquadStage::zero(),
        };
        xo.update(sample_rate_hz, freq_hz);
        xo
    }

    fn update(&mut self, sample_rate_hz: f64, freq_hz: f64) {
        let q = core::f64::consts::FRAC_1_SQRT_2;
        self.lp1.set_lowpass(sample_rate_hz, freq_hz, q);
        self.lp2.set_lowpass(sample_rate_hz, freq_hz, q);
        self.hp1.set_highpass(sample_rate_hz, freq_hz, q);
        self.hp2.set_highpass(sample_rate_hz, freq_hz, q);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleLowpass {
    state: f64,
}

impl OnePoleLowpass {
    fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, x: f64, cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
        let clamped_fc = clamp_f64(cutoff_hz, 80.0, sample_rate_hz * 0.48);
        let coeff = 1.0 - exp_f64(-TWO_PI * clamped_fc / sample_rate_hz);
        let y = self.state + coeff * (x - self.state);
        self.state = flush_denormal_f64(y);
        self.state
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleDcBlocker {
    prev_x: f64,
    prev_y: f64,
    r: f64,
}

impl OnePoleDcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let r = clamp_f64(1.0 - (TWO_PI * 18.0 / sample_rate_hz), 0.9, 0.9999);
        Self {
            prev_x: 0.0,
            prev_y: 0.0,
            r,
        }
    }

    fn update_rate(&mut self, sample_rate_hz: f64) {
        self.r = clamp_f64(1.0 - (TWO_PI * 18.0 / sample_rate_hz), 0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.prev_x + self.r * self.prev_y;
        self.prev_x = flush_denormal_f64(x);
        self.prev_y = flush_denormal_f64(y);
        self.prev_y
    }
}

#[derive(Clone, Copy, Debug)]
struct RotorInertia {
    current_hz: f64,
    phase_rad: f64,
}

impl RotorInertia {
    fn new(initial_hz: f64, initial_phase_rad: f64) -> Self {
        Self {
            current_hz: initial_hz,
            phase_rad: wrap_phase(initial_phase_rad),
        }
    }

    fn reset(&mut self, initial_hz: f64, initial_phase_rad: f64) {
        self.current_hz = initial_hz;
        self.phase_rad = wrap_phase(initial_phase_rad);
    }

    fn tick(
        &mut self,
        target_hz: f64,
        accel_up_ms: f64,
        accel_down_ms: f64,
        brake_ms: f64,
        mode: RotorSpeedMode,
        sample_rate_hz: f64,
    ) {
        let tau_ms = match mode {
            RotorSpeedMode::Brake => brake_ms,
            RotorSpeedMode::Fast | RotorSpeedMode::Slow => {
                if target_hz >= self.current_hz {
                    accel_up_ms
                } else {
                    accel_down_ms
                }
            }
        };
        let tau_sec = (tau_ms * 0.001).max(0.005);
        let alpha = 1.0 - exp_f64(-1.0 / (tau_sec * sample_rate_hz));
        self.current_hz =
            flush_denormal_f64(self.current_hz + alpha * (target_hz - self.current_hz));
        self.phase_rad = wrap_phase(self.phase_rad + TWO_PI * self.current_hz / sample_rate_hz);
    }
}

#[derive(Clone, Debug)]
struct FixedFractionalDelay {
    buffer: [f64; DELAY_CAPACITY],
    write_pos: usize,
}

impl FixedFractionalDelay {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_CAPACITY],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f64) {
        self.buffer[self.write_pos] = flush_denormal_f64(sample);
        self.write_pos = (self.write_pos + 1) % DELAY_CAPACITY;
    }

    fn read_at(&self, delay_samples: f64, kind: InterpolationKind) -> f64 {
        let max_delay = (DELAY_CAPACITY - 4) as f64;
        let clamped = clamp_f64(delay_samples, 1.0, max_delay);
        let base_int = floor_f64(clamped) as usize;
        let frac = clamped - base_int as f64;
        let mask_len = DELAY_CAPACITY;

        let read_offset = |offset: isize| -> f64 {
            let back = base_int as isize + offset;
            let idx = (self.write_pos as isize - 1 - back).rem_euclid(mask_len as isize) as usize;
            self.buffer[idx]
        };

        match kind {
            InterpolationKind::Linear => {
                let y0 = read_offset(0);
                let y1 = read_offset(1);
                y0 + frac * (y1 - y0)
            }
            InterpolationKind::CubicHermite => {
                let ym1 = read_offset(-1);
                let y0 = read_offset(0);
                let y1 = read_offset(1);
                let y2 = read_offset(2);
                let c0 = y0;
                let c1 = 0.5 * (y1 - ym1);
                let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
                let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
            InterpolationKind::Lagrange4 => {
                let ym1 = read_offset(-1);
                let y0 = read_offset(0);
                let y1 = read_offset(1);
                let y2 = read_offset(2);
                let l_m1 = -frac * (frac - 1.0) * (frac - 2.0) / 6.0;
                let l_0 = (frac + 1.0) * (frac - 1.0) * (frac - 2.0) * 0.5;
                let l_1 = -(frac + 1.0) * frac * (frac - 2.0) * 0.5;
                let l_2 = (frac + 1.0) * frac * (frac - 1.0) / 6.0;
                l_m1 * ym1 + l_0 * y0 + l_1 * y1 + l_2 * y2
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct RotaryHornDrumDopplerProcessor {
    config: RotaryDopplerConfig,
    crossover: LinkwitzRileyCrossover4,
    horn_rotor: RotorInertia,
    drum_rotor: RotorInertia,
    horn_delay_l: FixedFractionalDelay,
    horn_delay_r: FixedFractionalDelay,
    drum_delay_l: FixedFractionalDelay,
    drum_delay_r: FixedFractionalDelay,
    horn_air_l: OnePoleLowpass,
    horn_air_r: OnePoleLowpass,
    drum_air_l: OnePoleLowpass,
    drum_air_r: OnePoleLowpass,
    dc_blocker_l: OnePoleDcBlocker,
    dc_blocker_r: OnePoleDcBlocker,
    last_horn_delay_l: f64,
    last_horn_delay_r: f64,
    last_drum_delay_l: f64,
    last_drum_delay_r: f64,
    peak_out_abs: f32,
    processed_frames: u64,
    non_finite_sanitized_count: u64,
}

impl RotaryHornDrumDopplerProcessor {
    pub fn new(config: RotaryDopplerConfig) -> Result<Self, RotaryDopplerError> {
        config.validate()?;
        let horn_init =
            target_speed_for(config.speed_mode, config.horn_slow_hz, config.horn_fast_hz);
        let drum_init =
            target_speed_for(config.speed_mode, config.drum_slow_hz, config.drum_fast_hz);
        Ok(Self {
            crossover: LinkwitzRileyCrossover4::new(config.sample_rate_hz, config.crossover_hz),
            horn_rotor: RotorInertia::new(horn_init, 0.0),
            drum_rotor: RotorInertia::new(drum_init, HALF_PI * 0.5),
            horn_delay_l: FixedFractionalDelay::new(),
            horn_delay_r: FixedFractionalDelay::new(),
            drum_delay_l: FixedFractionalDelay::new(),
            drum_delay_r: FixedFractionalDelay::new(),
            horn_air_l: OnePoleLowpass::new(),
            horn_air_r: OnePoleLowpass::new(),
            drum_air_l: OnePoleLowpass::new(),
            drum_air_r: OnePoleLowpass::new(),
            dc_blocker_l: OnePoleDcBlocker::new(config.sample_rate_hz),
            dc_blocker_r: OnePoleDcBlocker::new(config.sample_rate_hz),
            last_horn_delay_l: BASE_DELAY_SAMPLES,
            last_horn_delay_r: BASE_DELAY_SAMPLES,
            last_drum_delay_l: BASE_DELAY_SAMPLES,
            last_drum_delay_r: BASE_DELAY_SAMPLES,
            peak_out_abs: 0.0,
            processed_frames: 0,
            non_finite_sanitized_count: 0,
            config,
        })
    }

    pub fn from_preset(
        preset: RotaryPreset,
        sample_rate_hz: f64,
    ) -> Result<Self, RotaryDopplerError> {
        Self::new(preset.config(sample_rate_hz))
    }

    pub fn config(&self) -> RotaryDopplerConfig {
        self.config
    }

    pub fn set_speed_mode(&mut self, mode: RotorSpeedMode) {
        self.config.speed_mode = mode;
    }

    pub fn set_config(&mut self, config: RotaryDopplerConfig) -> Result<(), RotaryDopplerError> {
        config.validate()?;
        self.config = config;
        self.crossover
            .update(config.sample_rate_hz, config.crossover_hz);
        self.dc_blocker_l.update_rate(config.sample_rate_hz);
        self.dc_blocker_r.update_rate(config.sample_rate_hz);
        Ok(())
    }

    pub fn latency_samples(&self) -> usize {
        BASE_DELAY_SAMPLES as usize
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        let horn_init = target_speed_for(
            self.config.speed_mode,
            self.config.horn_slow_hz,
            self.config.horn_fast_hz,
        );
        let drum_init = target_speed_for(
            self.config.speed_mode,
            self.config.drum_slow_hz,
            self.config.drum_fast_hz,
        );
        self.horn_rotor.reset(horn_init, 0.0);
        self.drum_rotor.reset(drum_init, HALF_PI * 0.5);
        self.horn_delay_l.reset();
        self.horn_delay_r.reset();
        self.drum_delay_l.reset();
        self.drum_delay_r.reset();
        self.horn_air_l.reset();
        self.horn_air_r.reset();
        self.drum_air_l.reset();
        self.drum_air_r.reset();
        self.dc_blocker_l.reset();
        self.dc_blocker_r.reset();
        self.last_horn_delay_l = BASE_DELAY_SAMPLES;
        self.last_horn_delay_r = BASE_DELAY_SAMPLES;
        self.last_drum_delay_l = BASE_DELAY_SAMPLES;
        self.last_drum_delay_r = BASE_DELAY_SAMPLES;
        self.peak_out_abs = 0.0;
        self.processed_frames = 0;
        self.non_finite_sanitized_count = 0;
    }

    pub fn process_sample(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let (clean_l, bad_l) = sanitize_sample_f32(in_l);
        let (clean_r, bad_r) = sanitize_sample_f32(in_r);
        if bad_l {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
        }
        if bad_r {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
        }

        let sr = self.config.sample_rate_hz;
        let mono_in = 0.5 * (clean_l as f64 + clean_r as f64);

        let driven = if self.config.drive > 0.0 {
            let gain = 1.0 + self.config.drive * 4.0;
            let sat = tanh_f64(mono_in * gain + 0.04 * self.config.drive);
            sat / tanh_f64(gain)
        } else {
            mono_in
        };

        let (low_band, high_band) = self.crossover.split(driven);

        let horn_target = target_speed_for(
            self.config.speed_mode,
            self.config.horn_slow_hz,
            self.config.horn_fast_hz,
        );
        let drum_target = target_speed_for(
            self.config.speed_mode,
            self.config.drum_slow_hz,
            self.config.drum_fast_hz,
        );

        self.horn_rotor.tick(
            horn_target,
            self.config.horn_accel_up_ms,
            self.config.horn_accel_down_ms,
            self.config.horn_brake_ms,
            self.config.speed_mode,
            sr,
        );
        self.drum_rotor.tick(
            drum_target,
            self.config.drum_accel_up_ms,
            self.config.drum_accel_down_ms,
            self.config.drum_brake_ms,
            self.config.speed_mode,
            sr,
        );

        self.horn_delay_l.push(high_band);
        self.horn_delay_r.push(high_band);
        self.drum_delay_l.push(low_band);
        self.drum_delay_r.push(low_band);

        let spread_rad = self
            .config
            .mic_topology
            .effective_spread_deg(self.config.mic_spread_deg)
            * (PI / 180.0);
        let half_spread = spread_rad * 0.5;

        let horn_angle_l = self.horn_rotor.phase_rad - half_spread;
        let horn_angle_r = self.horn_rotor.phase_rad + half_spread;
        let drum_angle_l = self.drum_rotor.phase_rad - half_spread;
        let drum_angle_r = self.drum_rotor.phase_rad + half_spread;

        let (_, horn_cos_l) = sin_cos_f64(horn_angle_l);
        let (_, horn_cos_r) = sin_cos_f64(horn_angle_r);
        let (_, drum_cos_l) = sin_cos_f64(drum_angle_l);
        let (_, drum_cos_r) = sin_cos_f64(drum_angle_r);

        let horn_depth_samples =
            (self.config.horn_radius_m / SPEED_OF_SOUND_MPS) * sr * self.config.doppler_depth;
        let drum_depth_samples =
            (self.config.drum_radius_m / SPEED_OF_SOUND_MPS) * sr * self.config.doppler_depth;

        let h_delay_l = clamp_f64(
            BASE_DELAY_SAMPLES + horn_depth_samples * (1.0 - horn_cos_l),
            1.0,
            (DELAY_CAPACITY - 4) as f64,
        );
        let h_delay_r = clamp_f64(
            BASE_DELAY_SAMPLES + horn_depth_samples * (1.0 - horn_cos_r),
            1.0,
            (DELAY_CAPACITY - 4) as f64,
        );
        let d_delay_l = clamp_f64(
            BASE_DELAY_SAMPLES + drum_depth_samples * (1.0 - drum_cos_l),
            1.0,
            (DELAY_CAPACITY - 4) as f64,
        );
        let d_delay_r = clamp_f64(
            BASE_DELAY_SAMPLES + drum_depth_samples * (1.0 - drum_cos_r),
            1.0,
            (DELAY_CAPACITY - 4) as f64,
        );

        self.last_horn_delay_l = h_delay_l;
        self.last_horn_delay_r = h_delay_r;
        self.last_drum_delay_l = d_delay_l;
        self.last_drum_delay_r = d_delay_r;

        let interp = self.config.interpolation;
        let horn_raw_l = self.horn_delay_l.read_at(h_delay_l, interp);
        let horn_raw_r = self.horn_delay_r.read_at(h_delay_r, interp);
        let drum_raw_l = self.drum_delay_l.read_at(d_delay_l, interp);
        let drum_raw_r = self.drum_delay_r.read_at(d_delay_r, interp);

        let am = self.config.am_depth;
        let horn_am_l = (1.0 - am * 0.5) + am * 0.5 * horn_cos_l;
        let horn_am_r = (1.0 - am * 0.5) + am * 0.5 * horn_cos_r;
        let drum_am_l = (1.0 - am * 0.35) + am * 0.35 * drum_cos_l;
        let drum_am_r = (1.0 - am * 0.35) + am * 0.35 * drum_cos_r;

        let fc_base = self.config.air_damping_hz;
        let horn_fc_l = fc_base * (0.45 + 0.55 * ((horn_cos_l + 1.0) * 0.5));
        let horn_fc_r = fc_base * (0.45 + 0.55 * ((horn_cos_r + 1.0) * 0.5));
        let drum_fc_l = (fc_base * 0.65) * (0.55 + 0.45 * ((drum_cos_l + 1.0) * 0.5));
        let drum_fc_r = (fc_base * 0.65) * (0.55 + 0.45 * ((drum_cos_r + 1.0) * 0.5));

        let horn_out_l =
            self.horn_air_l.process(horn_raw_l, horn_fc_l, sr) * horn_am_l * self.config.horn_level;
        let horn_out_r =
            self.horn_air_r.process(horn_raw_r, horn_fc_r, sr) * horn_am_r * self.config.horn_level;
        let drum_out_l =
            self.drum_air_l.process(drum_raw_l, drum_fc_l, sr) * drum_am_l * self.config.drum_level;
        let drum_out_r =
            self.drum_air_r.process(drum_raw_r, drum_fc_r, sr) * drum_am_r * self.config.drum_level;

        let wet_l = self.dc_blocker_l.process(horn_out_l + drum_out_l);
        let wet_r = self.dc_blocker_r.process(horn_out_r + drum_out_r);

        let mix = self.config.mix;
        let out_gain = db_to_linear_f64(self.config.output_gain_db);
        let mixed_l = (clean_l as f64 * (1.0 - mix) + wet_l * mix) * out_gain;
        let mixed_r = (clean_r as f64 * (1.0 - mix) + wet_r * mix) * out_gain;

        let out_l = normalize_neg_zero_f32(flush_denormal_f32(sanitize_f64_to_f32(mixed_l)));
        let out_r = normalize_neg_zero_f32(flush_denormal_f32(sanitize_f64_to_f32(mixed_r)));

        let peak = abs_f32(out_l).max(abs_f32(out_r));
        if peak > self.peak_out_abs {
            self.peak_out_abs = peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), RotaryDopplerError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(RotaryDopplerError::InvalidBufferLength);
        }
        for i in 0..len {
            let (yl, yr) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = yl;
            out_r[i] = yr;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), RotaryDopplerError> {
        if input.len() != output.len() || input.len() % 2 != 0 {
            return Err(RotaryDopplerError::InvalidBufferLength);
        }
        let mut i = 0usize;
        while i < input.len() {
            let (yl, yr) = self.process_sample(input[i], input[i + 1]);
            output[i] = yl;
            output[i + 1] = yr;
            i += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> RotaryTelemetry {
        let mut fp = FNV_OFFSET_BASIS;
        fp = fnv1a_update_u64(fp, self.processed_frames);
        fp = fnv1a_update_u64(fp, self.non_finite_sanitized_count);
        fp = fnv1a_update_u64(fp, self.horn_rotor.current_hz.to_bits());
        fp = fnv1a_update_u64(fp, self.drum_rotor.current_hz.to_bits());
        fp = fnv1a_update_u64(fp, self.horn_rotor.phase_rad.to_bits());
        fp = fnv1a_update_u64(fp, self.drum_rotor.phase_rad.to_bits());
        fp = fnv1a_update_u64(fp, self.peak_out_abs.to_bits() as u64);

        RotaryTelemetry {
            horn_rate_hz: self.horn_rotor.current_hz,
            drum_rate_hz: self.drum_rotor.current_hz,
            horn_phase_rad: self.horn_rotor.phase_rad,
            drum_phase_rad: self.drum_rotor.phase_rad,
            horn_delay_l_samples: self.last_horn_delay_l,
            horn_delay_r_samples: self.last_horn_delay_r,
            drum_delay_l_samples: self.last_drum_delay_l,
            drum_delay_r_samples: self.last_drum_delay_r,
            peak_out_abs: self.peak_out_abs,
            processed_frames: self.processed_frames,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
            state_fingerprint: fp,
        }
    }
}

fn target_speed_for(mode: RotorSpeedMode, slow_hz: f64, fast_hz: f64) -> f64 {
    match mode {
        RotorSpeedMode::Slow => slow_hz,
        RotorSpeedMode::Fast => fast_hz,
        RotorSpeedMode::Brake => 0.0,
    }
}

fn wrap_phase(rad: f64) -> f64 {
    let mut p = rad % TWO_PI;
    if p < 0.0 {
        p += TWO_PI;
    }
    if p == 0.0 { 0.0 } else { p }
}

fn clamp_f64(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn abs_f32(v: f32) -> f32 {
    if v < 0.0 { -v } else { v }
}

fn flush_denormal_f64(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    let abs_v = if v < 0.0 { -v } else { v };
    if abs_v < DENORMAL_FLOOR_F64 { 0.0 } else { v }
}

fn flush_denormal_f32(v: f32) -> f32 {
    if !v.is_finite() {
        return 0.0;
    }
    if abs_f32(v) < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        v
    }
}

fn normalize_neg_zero_f32(v: f32) -> f32 {
    if v == 0.0 { 0.0 } else { v }
}

fn sanitize_sample_f32(v: f32) -> (f32, bool) {
    if !v.is_finite() {
        (0.0, true)
    } else {
        (flush_denormal_f32(v), false)
    }
}

fn sanitize_f64_to_f32(v: f64) -> f32 {
    if !v.is_finite() {
        0.0
    } else {
        clamp_f64(v, -16.0, 16.0) as f32
    }
}

fn floor_f64(v: f64) -> f64 {
    let i = v as i64;
    let f = i as f64;
    if v < f { f - 1.0 } else { f }
}

fn sin_cos_f64(angle_rad: f64) -> (f64, f64) {
    let k = floor_f64((angle_rad + PI) / TWO_PI);
    let x = angle_rad - k * TWO_PI;
    let (adj_x, sign_s, sign_c) = if x > HALF_PI {
        (PI - x, 1.0, -1.0)
    } else if x < -HALF_PI {
        (-PI - x, 1.0, -1.0)
    } else {
        (x, 1.0, 1.0)
    };
    let x2 = adj_x * adj_x;
    let s_poly = adj_x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0)))));
    let c_poly = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40_320.0 - x2 / 3_628_800.0))));
    (s_poly * sign_s, c_poly * sign_c)
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -40.0, 40.0);
    let k_float = floor_f64(clamped / LN2 + 0.5);
    let k = k_float as i32;
    let r = clamped - k_float * LN2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0;
    let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
    poly * pow2
}

fn tanh_f64(x: f64) -> f64 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * 0.115_129_254_649_702_29)
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for byte in value.to_le_bytes() {
        h ^= byte as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}
