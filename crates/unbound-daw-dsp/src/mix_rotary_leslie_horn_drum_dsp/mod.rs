#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f32::consts::PI;
use core::f32::consts::TAU;
use core::fmt;

const DELAY_BUF_LEN: usize = 1024;
const BUTTERWORTH_Q: f32 = 0.707_106_77;
const INV_Q: f32 = 1.0 / BUTTERWORTH_Q;
const DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeslieError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidSpeedSetting,
    InvalidInertia,
    InvalidDopplerDepth,
    InvalidAmDepth,
    InvalidStereoWidth,
    InvalidMix,
    InvalidDrive,
    InvalidHornDrumBalance,
    BufferLengthMismatch,
}

impl LeslieError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 到 384000 Hz 之间",
            Self::InvalidCrossoverFreq => "分频频率必须为有限值且位于有效频带内",
            Self::InvalidSpeedSetting => "旋转速度必须为有限值且位于 0 到 20 Hz 之间",
            Self::InvalidInertia => "惯性加速时间常数必须为有限值且位于 0.01 到 20 秒之间",
            Self::InvalidDopplerDepth => "多普勒调制深度必须为有限值且位于 0 到 1 之间",
            Self::InvalidAmDepth => "振幅调制深度必须为有限值且位于 0 到 1 之间",
            Self::InvalidStereoWidth => "立体声宽度必须为有限值且位于 0 到 2 之间",
            Self::InvalidMix => "干湿比参数必须为有限值且位于 0 到 1 之间",
            Self::InvalidDrive => "过载驱动增益必须为有限值且位于 0.1 到 8 之间",
            Self::InvalidHornDrumBalance => "号角与低音鼓电平平衡必须为有限值且位于 0 到 1 之间",
            Self::BufferLengthMismatch => "立体声输入输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for LeslieError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for LeslieError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotorSpeedMode {
    Stop,
    Slow,
    Fast,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeslieConfig {
    pub sample_rate: f32,
    pub crossover_hz: f32,
    pub horn_slow_hz: f32,
    pub horn_fast_hz: f32,
    pub horn_accel_sec: f32,
    pub horn_decel_sec: f32,
    pub drum_slow_hz: f32,
    pub drum_fast_hz: f32,
    pub drum_accel_sec: f32,
    pub drum_decel_sec: f32,
    pub doppler_depth: f32,
    pub am_depth: f32,
    pub stereo_width: f32,
    pub horn_drum_balance: f32,
    pub drive: f32,
    pub mix: f32,
}

impl Default for LeslieConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            crossover_hz: 800.0,
            horn_slow_hz: 0.68,
            horn_fast_hz: 6.7,
            horn_accel_sec: 0.7,
            horn_decel_sec: 0.9,
            drum_slow_hz: 0.58,
            drum_fast_hz: 5.5,
            drum_accel_sec: 3.2,
            drum_decel_sec: 4.5,
            doppler_depth: 0.65,
            am_depth: 0.45,
            stereo_width: 1.0,
            horn_drum_balance: 0.5,
            drive: 1.15,
            mix: 1.0,
        }
    }
}

impl LeslieConfig {
    pub fn validate(&self) -> Result<(), LeslieError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < 8_000.0
            || self.sample_rate > 384_000.0
        {
            return Err(LeslieError::InvalidSampleRate);
        }
        let max_crossover = (self.sample_rate * 0.4).min(6_000.0);
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < 100.0
            || self.crossover_hz > max_crossover
        {
            return Err(LeslieError::InvalidCrossoverFreq);
        }
        if !valid_speed(self.horn_slow_hz)
            || !valid_speed(self.horn_fast_hz)
            || !valid_speed(self.drum_slow_hz)
            || !valid_speed(self.drum_fast_hz)
        {
            return Err(LeslieError::InvalidSpeedSetting);
        }
        if !valid_inertia(self.horn_accel_sec)
            || !valid_inertia(self.horn_decel_sec)
            || !valid_inertia(self.drum_accel_sec)
            || !valid_inertia(self.drum_decel_sec)
        {
            return Err(LeslieError::InvalidInertia);
        }
        if !self.doppler_depth.is_finite() || self.doppler_depth < 0.0 || self.doppler_depth > 1.0 {
            return Err(LeslieError::InvalidDopplerDepth);
        }
        if !self.am_depth.is_finite() || self.am_depth < 0.0 || self.am_depth > 1.0 {
            return Err(LeslieError::InvalidAmDepth);
        }
        if !self.stereo_width.is_finite() || self.stereo_width < 0.0 || self.stereo_width > 2.0 {
            return Err(LeslieError::InvalidStereoWidth);
        }
        if !self.horn_drum_balance.is_finite()
            || self.horn_drum_balance < 0.0
            || self.horn_drum_balance > 1.0
        {
            return Err(LeslieError::InvalidHornDrumBalance);
        }
        if !self.drive.is_finite() || self.drive < 0.1 || self.drive > 8.0 {
            return Err(LeslieError::InvalidDrive);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(LeslieError::InvalidMix);
        }
        Ok(())
    }
}

fn valid_speed(hz: f32) -> bool {
    hz.is_finite() && (0.0..=20.0).contains(&hz)
}

fn valid_inertia(sec: f32) -> bool {
    sec.is_finite() && (0.01..=20.0).contains(&sec)
}

fn wrap_turn(phase: f32) -> f32 {
    let mut p = phase % 1.0;
    if p < 0.0 {
        p += 1.0;
    }
    p
}

fn sin_turn(phase: f32) -> f32 {
    let mut t = wrap_turn(phase);
    if t > 0.5 {
        t -= 1.0;
    }
    let u = if t > 0.25 {
        (0.5 - t) * TAU
    } else if t < -0.25 {
        (-0.5 - t) * TAU
    } else {
        t * TAU
    };
    let u2 = u * u;
    u * (1.0 - u2 * (0.166_666_67 - u2 * (0.008_333_334 - u2 * 0.000_198_412_7)))
}

fn cos_turn(phase: f32) -> f32 {
    sin_turn(phase + 0.25)
}

fn tan_approx(radians: f32) -> f32 {
    let turns = radians / TAU;
    let s = sin_turn(turns);
    let c = cos_turn(turns);
    let denom = if c < 1.0e-5 { 1.0e-5 } else { c };
    s / denom
}

fn exp_neg_approx(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 20.0 {
        return 0.0;
    }
    let s = -x * 0.0625;
    let mut y = 1.0 + s * (1.0 + s * (0.5 + s * (0.166_666_67 + s * 0.041_666_668)));
    y *= y;
    y *= y;
    y *= y;
    y *= y;
    y.clamp(0.0, 1.0)
}

fn soft_clip(x: f32) -> f32 {
    let xc = x.clamp(-3.0, 3.0);
    let x2 = xc * xc;
    (xc * (27.0 + x2) / (27.0 + 9.0 * x2)).clamp(-1.0, 1.0)
}

fn flush_denormal(x: f32) -> f32 {
    if x.abs() < DENORMAL_FLOOR { 0.0 } else { x }
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn new_lowpass(sample_rate: f32, cutoff_hz: f32) -> Self {
        let k = tan_approx(PI * cutoff_hz / sample_rate);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k * INV_Q + k2);
        let b0 = k2 * norm;
        Self {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k * INV_Q + k2) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn new_highpass(sample_rate: f32, cutoff_hz: f32) -> Self {
        let k = tan_approx(PI * cutoff_hz / sample_rate);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k * INV_Q + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k * INV_Q + k2) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct CrossoverFilter {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
}

impl CrossoverFilter {
    fn new(sample_rate: f32, crossover_hz: f32) -> Self {
        Self {
            lp1: Biquad::new_lowpass(sample_rate, crossover_hz),
            lp2: Biquad::new_lowpass(sample_rate, crossover_hz),
            hp1: Biquad::new_highpass(sample_rate, crossover_hz),
            hp2: Biquad::new_highpass(sample_rate, crossover_hz),
        }
    }

    fn update_cutoff(&mut self, sample_rate: f32, crossover_hz: f32) {
        let lp = Biquad::new_lowpass(sample_rate, crossover_hz);
        let hp = Biquad::new_highpass(sample_rate, crossover_hz);
        self.lp1.b0 = lp.b0;
        self.lp1.b1 = lp.b1;
        self.lp1.b2 = lp.b2;
        self.lp1.a1 = lp.a1;
        self.lp1.a2 = lp.a2;
        self.lp2.b0 = lp.b0;
        self.lp2.b1 = lp.b1;
        self.lp2.b2 = lp.b2;
        self.lp2.a1 = lp.a1;
        self.lp2.a2 = lp.a2;
        self.hp1.b0 = hp.b0;
        self.hp1.b1 = hp.b1;
        self.hp1.b2 = hp.b2;
        self.hp1.a1 = hp.a1;
        self.hp1.a2 = hp.a2;
        self.hp2.b0 = hp.b0;
        self.hp2.b1 = hp.b1;
        self.hp2.b2 = hp.b2;
        self.hp2.a1 = hp.a1;
        self.hp2.a2 = hp.a2;
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, x: f32) -> (f32, f32) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

#[derive(Debug, Clone, Copy)]
struct RotorState {
    current_hz: f32,
    target_hz: f32,
    phase: f32,
    direction: f32,
}

impl RotorState {
    fn new(initial_hz: f32, direction: f32) -> Self {
        Self {
            current_hz: initial_hz,
            target_hz: initial_hz,
            phase: 0.0,
            direction,
        }
    }

    fn reset(&mut self, initial_hz: f32) {
        self.current_hz = initial_hz;
        self.target_hz = initial_hz;
        self.phase = 0.0;
    }

    fn advance(&mut self, sample_rate: f32, accel_sec: f32, decel_sec: f32) -> f32 {
        let tau = if self.target_hz >= self.current_hz {
            accel_sec
        } else {
            decel_sec
        };
        let coeff = 1.0 - exp_neg_approx(1.0 / (sample_rate * tau));
        self.current_hz += (self.target_hz - self.current_hz) * coeff;
        if self.target_hz == 0.0 && self.current_hz.abs() < 1.0e-4 {
            self.current_hz = 0.0;
        }
        self.phase = wrap_turn(self.phase + (self.current_hz * self.direction) / sample_rate);
        self.phase
    }
}

#[derive(Debug, Clone)]
struct DopplerLine {
    buffer: [f32; DELAY_BUF_LEN],
    write_idx: usize,
}

impl DopplerLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_BUF_LEN],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_idx] = flush_denormal(sample);
        self.write_idx = (self.write_idx + 1) % DELAY_BUF_LEN;
    }

    fn read_cubic(&self, delay_samples: f32) -> f32 {
        let max_delay = (DELAY_BUF_LEN - 4) as f32;
        let d = delay_samples.clamp(1.0, max_delay);
        let d_int = d as usize;
        let frac = d - (d_int as f32);
        let idx1 = (self.write_idx + DELAY_BUF_LEN - 1 - d_int) % DELAY_BUF_LEN;
        let idx0 = (idx1 + 1) % DELAY_BUF_LEN;
        let idx2 = (idx1 + DELAY_BUF_LEN - 1) % DELAY_BUF_LEN;
        let idx3 = (idx2 + DELAY_BUF_LEN - 1) % DELAY_BUF_LEN;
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
}

#[derive(Debug, Clone)]
pub struct LeslieRotaryProcessor {
    config: LeslieConfig,
    speed_mode: RotorSpeedMode,
    horn: RotorState,
    drum: RotorState,
    crossover: CrossoverFilter,
    horn_delay: DopplerLine,
    drum_delay: DopplerLine,
    drive_norm: f32,
}

impl LeslieRotaryProcessor {
    pub fn new(config: LeslieConfig) -> Result<Self, LeslieError> {
        config.validate()?;
        let drive_norm = 1.0 / soft_clip(config.drive).max(1.0e-4);
        Ok(Self {
            horn: RotorState::new(config.horn_slow_hz, 1.0),
            drum: RotorState::new(config.drum_slow_hz, -1.0),
            crossover: CrossoverFilter::new(config.sample_rate, config.crossover_hz),
            horn_delay: DopplerLine::new(),
            drum_delay: DopplerLine::new(),
            speed_mode: RotorSpeedMode::Slow,
            drive_norm,
            config,
        })
    }

    pub fn reset(&mut self) {
        let (horn_hz, drum_hz) = match self.speed_mode {
            RotorSpeedMode::Stop => (0.0, 0.0),
            RotorSpeedMode::Slow => (self.config.horn_slow_hz, self.config.drum_slow_hz),
            RotorSpeedMode::Fast => (self.config.horn_fast_hz, self.config.drum_fast_hz),
            RotorSpeedMode::Manual => (self.horn.target_hz, self.drum.target_hz),
        };
        self.horn.reset(horn_hz);
        self.drum.reset(drum_hz);
        self.crossover.reset();
        self.horn_delay.reset();
        self.drum_delay.reset();
    }

    pub fn config(&self) -> &LeslieConfig {
        &self.config
    }

    pub fn speed_mode(&self) -> RotorSpeedMode {
        self.speed_mode
    }

    pub fn horn_hz(&self) -> f32 {
        self.horn.current_hz
    }

    pub fn drum_hz(&self) -> f32 {
        self.drum.current_hz
    }

    pub fn horn_phase(&self) -> f32 {
        self.horn.phase
    }

    pub fn drum_phase(&self) -> f32 {
        self.drum.phase
    }

    pub fn set_speed_mode(&mut self, mode: RotorSpeedMode) {
        self.speed_mode = mode;
        match mode {
            RotorSpeedMode::Stop => {
                self.horn.target_hz = 0.0;
                self.drum.target_hz = 0.0;
            }
            RotorSpeedMode::Slow => {
                self.horn.target_hz = self.config.horn_slow_hz;
                self.drum.target_hz = self.config.drum_slow_hz;
            }
            RotorSpeedMode::Fast => {
                self.horn.target_hz = self.config.horn_fast_hz;
                self.drum.target_hz = self.config.drum_fast_hz;
            }
            RotorSpeedMode::Manual => {}
        }
    }

    pub fn set_manual_speeds(&mut self, horn_hz: f32, drum_hz: f32) -> Result<(), LeslieError> {
        if !valid_speed(horn_hz) || !valid_speed(drum_hz) {
            return Err(LeslieError::InvalidSpeedSetting);
        }
        self.speed_mode = RotorSpeedMode::Manual;
        self.horn.target_hz = horn_hz;
        self.drum.target_hz = drum_hz;
        Ok(())
    }

    pub fn set_crossover_hz(&mut self, hz: f32) -> Result<(), LeslieError> {
        let max_crossover = (self.config.sample_rate * 0.4).min(6_000.0);
        if !hz.is_finite() || hz < 100.0 || hz > max_crossover {
            return Err(LeslieError::InvalidCrossoverFreq);
        }
        self.config.crossover_hz = hz;
        self.crossover.update_cutoff(self.config.sample_rate, hz);
        Ok(())
    }

    pub fn set_doppler_depth(&mut self, depth: f32) -> Result<(), LeslieError> {
        if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
            return Err(LeslieError::InvalidDopplerDepth);
        }
        self.config.doppler_depth = depth;
        Ok(())
    }

    pub fn set_am_depth(&mut self, depth: f32) -> Result<(), LeslieError> {
        if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
            return Err(LeslieError::InvalidAmDepth);
        }
        self.config.am_depth = depth;
        Ok(())
    }

    pub fn set_stereo_width(&mut self, width: f32) -> Result<(), LeslieError> {
        if !width.is_finite() || !(0.0..=2.0).contains(&width) {
            return Err(LeslieError::InvalidStereoWidth);
        }
        self.config.stereo_width = width;
        Ok(())
    }

    pub fn set_horn_drum_balance(&mut self, balance: f32) -> Result<(), LeslieError> {
        if !balance.is_finite() || !(0.0..=1.0).contains(&balance) {
            return Err(LeslieError::InvalidHornDrumBalance);
        }
        self.config.horn_drum_balance = balance;
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f32) -> Result<(), LeslieError> {
        if !drive.is_finite() || !(0.1..=8.0).contains(&drive) {
            return Err(LeslieError::InvalidDrive);
        }
        self.config.drive = drive;
        self.drive_norm = 1.0 / soft_clip(drive).max(1.0e-4);
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), LeslieError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(LeslieError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = if left.is_finite() { left } else { 0.0 };
        let dry_r = if right.is_finite() { right } else { 0.0 };
        let mono_in = 0.5 * (dry_l + dry_r);
        let driven = soft_clip(mono_in * self.config.drive) * self.drive_norm;

        let (drum_band, horn_band) = self.crossover.split(driven);
        self.horn_delay.push(horn_band);
        self.drum_delay.push(drum_band);

        let horn_phase_l = self.horn.advance(
            self.config.sample_rate,
            self.config.horn_accel_sec,
            self.config.horn_decel_sec,
        );
        let drum_phase_l = self.drum.advance(
            self.config.sample_rate,
            self.config.drum_accel_sec,
            self.config.drum_decel_sec,
        );
        let horn_phase_r = horn_phase_l + 0.25;
        let drum_phase_r = drum_phase_l + 0.25;

        let sr = self.config.sample_rate;
        let horn_base_delay = 0.001_1 * sr;
        let horn_mod_delay = 0.000_55 * sr * self.config.doppler_depth;
        let drum_base_delay = 0.001_4 * sr;
        let drum_mod_delay = 0.000_42 * sr * self.config.doppler_depth;

        let horn_l = self
            .horn_delay
            .read_cubic(horn_base_delay + sin_turn(horn_phase_l) * horn_mod_delay);
        let horn_r = self
            .horn_delay
            .read_cubic(horn_base_delay + sin_turn(horn_phase_r) * horn_mod_delay);
        let drum_l = self
            .drum_delay
            .read_cubic(drum_base_delay + sin_turn(drum_phase_l) * drum_mod_delay);
        let drum_r = self
            .drum_delay
            .read_cubic(drum_base_delay + sin_turn(drum_phase_r) * drum_mod_delay);

        let am = self.config.am_depth;
        let horn_am_l = 1.0 - am * 0.5 * (1.0 - cos_turn(horn_phase_l));
        let horn_am_r = 1.0 - am * 0.5 * (1.0 - cos_turn(horn_phase_r));
        let drum_am_l = 1.0 - am * 0.35 * (1.0 - cos_turn(drum_phase_l));
        let drum_am_r = 1.0 - am * 0.35 * (1.0 - cos_turn(drum_phase_r));

        let horn_gain = (self.config.horn_drum_balance * 2.0).clamp(0.0, 1.0);
        let drum_gain = ((1.0 - self.config.horn_drum_balance) * 2.0).clamp(0.0, 1.0);

        let raw_wet_l = horn_l * horn_am_l * horn_gain + drum_l * drum_am_l * drum_gain;
        let raw_wet_r = horn_r * horn_am_r * horn_gain + drum_r * drum_am_r * drum_gain;

        let mid = 0.5 * (raw_wet_l + raw_wet_r);
        let side = 0.5 * (raw_wet_l - raw_wet_r) * self.config.stereo_width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let mix = self.config.mix;
        let inv_mix = 1.0 - mix;
        (dry_l * inv_mix + wet_l * mix, dry_r * inv_mix + wet_r * mix)
    }

    pub fn process_buffer(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), LeslieError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(LeslieError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
