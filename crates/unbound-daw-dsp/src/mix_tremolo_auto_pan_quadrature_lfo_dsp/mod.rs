#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const FRAC_PI_4: f32 = core::f32::consts::FRAC_PI_4;
const LN_2: f32 = core::f32::consts::LN_2;
const INV_LN_2: f32 = core::f32::consts::LOG2_E;
const LN_10_DIV_20: f32 = 0.115_129_255;

const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.01;
const MAX_RATE_HZ: f32 = 50.0;
const MIN_DEPTH: f32 = 0.0;
const MAX_DEPTH: f32 = 1.0;
const MIN_STEREO_WIDTH: f32 = 0.0;
const MAX_STEREO_WIDTH: f32 = 1.0;
const MIN_DUTY_CYCLE: f32 = 0.05;
const MAX_DUTY_CYCLE: f32 = 0.95;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 500.0;
const MIN_TEMPO_BPM: f32 = 20.0;
const MAX_TEMPO_BPM: f32 = 400.0;
const MIN_SHAPE_SKEW: f32 = -0.95;
const MAX_SHAPE_SKEW: f32 = 0.95;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 12.0;
const MIN_DRIVE: f32 = 0.0;
const MAX_DRIVE: f32 = 1.0;
const MIN_SOFTNESS: f32 = 0.0;
const MAX_SOFTNESS: f32 = 1.0;
const EPS: f32 = 1.0e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloAutoPanError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidPhaseOffset,
    InvalidStereoWidth,
    InvalidDutyCycle,
    InvalidSmoothingMs,
    InvalidTempoBpm,
    InvalidShapeSkew,
    InvalidOutputTrimDb,
    InvalidWaveDivision,
    InvalidBufferLength,
    NonFiniteSample,
    InvalidDrive,
    InvalidSoftness,
    InvalidPhase,
}

impl TremoloAutoPanError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间",
            Self::InvalidRateHz => "调制频率无效，必须在 0.01 至 50.0 Hz 之间",
            Self::InvalidDepth => "调制深度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidPhaseOffset => "正交相位偏移无效，必须在 -π 至 π 弧度之间",
            Self::InvalidStereoWidth => "立体声宽度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidDutyCycle => "占空比无效，必须在 0.05 至 0.95 之间",
            Self::InvalidSmoothingMs => "平滑时间无效，必须在 0.0 至 500.0 毫秒之间",
            Self::InvalidTempoBpm => "速度无效，必须在 20.0 至 400.0 BPM 之间",
            Self::InvalidShapeSkew => "波形偏斜度无效，必须在 -0.95 至 0.95 之间",
            Self::InvalidOutputTrimDb => "输出补偿增益无效，必须在 -24.0 至 12.0 dB 之间",
            Self::InvalidWaveDivision => "节拍分频分子或分母无效",
            Self::InvalidBufferLength => "左右声道缓冲区长度不一致",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
            Self::InvalidDrive => "波形软饱和度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidSoftness => "方波边缘柔化度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidPhase => "初始相位无效，必须是有限数值",
        }
    }
}

impl fmt::Display for TremoloAutoPanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoWaveform {
    #[default]
    Sine,
    Triangle,
    Square,
    SawUp,
    SawDown,
    SoftSquare,
    LogExp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModulationMode {
    Tremolo,
    AutoPan,
    #[default]
    QuadratureTremolo,
    DualPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanLaw {
    Linear,
    #[default]
    ConstantPower,
    MinusThreeDb,
    MinusFourPointFiveDb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatDivision {
    pub numerator: u16,
    pub denominator: u16,
}

impl BeatDivision {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TremoloAutoPanError> {
        if numerator == 0 || denominator == 0 {
            return Err(TremoloAutoPanError::InvalidWaveDivision);
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn quarter() -> Self {
        Self {
            numerator: 1,
            denominator: 4,
        }
    }

    pub fn eighth() -> Self {
        Self {
            numerator: 1,
            denominator: 8,
        }
    }

    pub fn sixteenth() -> Self {
        Self {
            numerator: 1,
            denominator: 16,
        }
    }

    pub fn dotted_eighth() -> Self {
        Self {
            numerator: 3,
            denominator: 16,
        }
    }

    pub fn triplet_eighth() -> Self {
        Self {
            numerator: 1,
            denominator: 12,
        }
    }

    pub fn beats_per_cycle(self) -> Result<f32, TremoloAutoPanError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(TremoloAutoPanError::InvalidWaveDivision);
        }
        Ok(4.0 * (self.numerator as f32) / (self.denominator as f32))
    }

    pub fn to_hz(self, bpm: f32) -> Result<f32, TremoloAutoPanError> {
        if !bpm.is_finite() || bpm < MIN_TEMPO_BPM || bpm > MAX_TEMPO_BPM {
            return Err(TremoloAutoPanError::InvalidTempoBpm);
        }
        let beats = self.beats_per_cycle()?;
        let hz = (bpm / 60.0) / beats;
        if !hz.is_finite() || hz < MIN_RATE_HZ || hz > MAX_RATE_HZ {
            return Err(TremoloAutoPanError::InvalidRateHz);
        }
        Ok(hz)
    }
}

impl Default for BeatDivision {
    fn default() -> Self {
        Self::eighth()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RateSyncMode {
    #[default]
    FreeHz,
    TempoSync(BeatDivision),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadraturePair {
    pub in_phase: f32,
    pub quadrature: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TremoloAutoPanConfig {
    pub sample_rate: f32,
    pub mode: ModulationMode,
    pub waveform: LfoWaveform,
    pub pan_law: PanLaw,
    pub rate_sync: RateSyncMode,
    pub rate_hz: f32,
    pub tempo_bpm: f32,
    pub depth: f32,
    pub phase_offset_rad: f32,
    pub stereo_width: f32,
    pub duty_cycle: f32,
    pub skew: f32,
    pub softness: f32,
    pub smoothing_ms: f32,
    pub output_trim_db: f32,
    pub wave_drive: f32,
    pub bypass: bool,
}

impl Default for TremoloAutoPanConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            mode: ModulationMode::QuadratureTremolo,
            waveform: LfoWaveform::Sine,
            pan_law: PanLaw::ConstantPower,
            rate_sync: RateSyncMode::FreeHz,
            rate_hz: 4.0,
            tempo_bpm: 120.0,
            depth: 0.5,
            phase_offset_rad: HALF_PI,
            stereo_width: 1.0,
            duty_cycle: 0.5,
            skew: 0.0,
            softness: 0.25,
            smoothing_ms: 12.0,
            output_trim_db: 0.0,
            wave_drive: 0.0,
            bypass: false,
        }
    }
}

impl TremoloAutoPanConfig {
    pub fn validate(&self) -> Result<(), TremoloAutoPanError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(TremoloAutoPanError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(TremoloAutoPanError::InvalidRateHz);
        }
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(TremoloAutoPanError::InvalidTempoBpm);
        }
        if let RateSyncMode::TempoSync(div) = self.rate_sync {
            let _ = div.to_hz(self.tempo_bpm)?;
        }
        if !self.depth.is_finite() || self.depth < MIN_DEPTH || self.depth > MAX_DEPTH {
            return Err(TremoloAutoPanError::InvalidDepth);
        }
        if !self.phase_offset_rad.is_finite()
            || self.phase_offset_rad < -PI
            || self.phase_offset_rad > PI
        {
            return Err(TremoloAutoPanError::InvalidPhaseOffset);
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < MIN_STEREO_WIDTH
            || self.stereo_width > MAX_STEREO_WIDTH
        {
            return Err(TremoloAutoPanError::InvalidStereoWidth);
        }
        if !self.duty_cycle.is_finite()
            || self.duty_cycle < MIN_DUTY_CYCLE
            || self.duty_cycle > MAX_DUTY_CYCLE
        {
            return Err(TremoloAutoPanError::InvalidDutyCycle);
        }
        if !self.skew.is_finite() || self.skew < MIN_SHAPE_SKEW || self.skew > MAX_SHAPE_SKEW {
            return Err(TremoloAutoPanError::InvalidShapeSkew);
        }
        if !self.softness.is_finite()
            || self.softness < MIN_SOFTNESS
            || self.softness > MAX_SOFTNESS
        {
            return Err(TremoloAutoPanError::InvalidSoftness);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(TremoloAutoPanError::InvalidSmoothingMs);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TremoloAutoPanError::InvalidOutputTrimDb);
        }
        if !self.wave_drive.is_finite()
            || self.wave_drive < MIN_DRIVE
            || self.wave_drive > MAX_DRIVE
        {
            return Err(TremoloAutoPanError::InvalidDrive);
        }
        Ok(())
    }

    pub fn effective_rate_hz(&self) -> Result<f32, TremoloAutoPanError> {
        match self.rate_sync {
            RateSyncMode::FreeHz => {
                if !self.rate_hz.is_finite()
                    || self.rate_hz < MIN_RATE_HZ
                    || self.rate_hz > MAX_RATE_HZ
                {
                    return Err(TremoloAutoPanError::InvalidRateHz);
                }
                Ok(self.rate_hz)
            }
            RateSyncMode::TempoSync(div) => div.to_hz(self.tempo_bpm),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TremoloAutoPanTelemetry {
    pub phase: f32,
    pub effective_rate_hz: f32,
    pub last_in_phase: f32,
    pub last_quadrature: f32,
    pub last_gain_left: f32,
    pub last_gain_right: f32,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ParameterSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParameterSmoother {
    pub fn new(initial: f32, time_ms: f32, sample_rate: f32) -> Result<Self, TremoloAutoPanError> {
        if !initial.is_finite() {
            return Err(TremoloAutoPanError::NonFiniteSample);
        }
        let coeff = one_pole_coeff(time_ms, sample_rate)?;
        Ok(Self {
            current: initial,
            target: initial,
            coeff,
        })
    }

    pub fn set_target(&mut self, target: f32) -> Result<(), TremoloAutoPanError> {
        if !target.is_finite() {
            return Err(TremoloAutoPanError::NonFiniteSample);
        }
        self.target = target;
        Ok(())
    }

    pub fn set_time_ms(
        &mut self,
        time_ms: f32,
        sample_rate: f32,
    ) -> Result<(), TremoloAutoPanError> {
        self.coeff = one_pole_coeff(time_ms, sample_rate)?;
        Ok(())
    }

    pub fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    pub fn next_value(&mut self) -> f32 {
        let delta = self.target - self.current;
        if abs_f32(delta) <= EPS {
            self.current = self.target;
        } else {
            self.current += (1.0 - self.coeff) * delta;
        }
        self.current
    }

    pub fn current(&self) -> f32 {
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
pub struct QuadratureLfo {
    phase: f32,
    sample_rate: f32,
    rate_hz: f32,
    waveform: LfoWaveform,
    duty_cycle: f32,
    skew: f32,
    softness: f32,
    wave_drive: f32,
}

impl QuadratureLfo {
    pub fn new(
        sample_rate: f32,
        rate_hz: f32,
        waveform: LfoWaveform,
    ) -> Result<Self, TremoloAutoPanError> {
        if !sample_rate.is_finite()
            || sample_rate < MIN_SAMPLE_RATE
            || sample_rate > MAX_SAMPLE_RATE
        {
            return Err(TremoloAutoPanError::InvalidSampleRate);
        }
        if !rate_hz.is_finite() || rate_hz < MIN_RATE_HZ || rate_hz > MAX_RATE_HZ {
            return Err(TremoloAutoPanError::InvalidRateHz);
        }
        Ok(Self {
            phase: 0.0,
            sample_rate,
            rate_hz,
            waveform,
            duty_cycle: 0.5,
            skew: 0.0,
            softness: 0.25,
            wave_drive: 0.0,
        })
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), TremoloAutoPanError> {
        if !rate_hz.is_finite() || rate_hz < MIN_RATE_HZ || rate_hz > MAX_RATE_HZ {
            return Err(TremoloAutoPanError::InvalidRateHz);
        }
        self.rate_hz = rate_hz;
        Ok(())
    }

    pub fn set_waveform(&mut self, waveform: LfoWaveform) {
        self.waveform = waveform;
    }

    pub fn set_duty_cycle(&mut self, duty_cycle: f32) -> Result<(), TremoloAutoPanError> {
        if !duty_cycle.is_finite() || duty_cycle < MIN_DUTY_CYCLE || duty_cycle > MAX_DUTY_CYCLE {
            return Err(TremoloAutoPanError::InvalidDutyCycle);
        }
        self.duty_cycle = duty_cycle;
        Ok(())
    }

    pub fn set_skew(&mut self, skew: f32) -> Result<(), TremoloAutoPanError> {
        if !skew.is_finite() || skew < MIN_SHAPE_SKEW || skew > MAX_SHAPE_SKEW {
            return Err(TremoloAutoPanError::InvalidShapeSkew);
        }
        self.skew = skew;
        Ok(())
    }

    pub fn set_softness(&mut self, softness: f32) -> Result<(), TremoloAutoPanError> {
        if !softness.is_finite() || softness < MIN_SOFTNESS || softness > MAX_SOFTNESS {
            return Err(TremoloAutoPanError::InvalidSoftness);
        }
        self.softness = softness;
        Ok(())
    }

    pub fn set_wave_drive(&mut self, wave_drive: f32) -> Result<(), TremoloAutoPanError> {
        if !wave_drive.is_finite() || wave_drive < MIN_DRIVE || wave_drive > MAX_DRIVE {
            return Err(TremoloAutoPanError::InvalidDrive);
        }
        self.wave_drive = wave_drive;
        Ok(())
    }

    pub fn reset(&mut self, initial_phase: f32) -> Result<(), TremoloAutoPanError> {
        if !initial_phase.is_finite() {
            return Err(TremoloAutoPanError::InvalidPhase);
        }
        self.phase = wrap_unit_phase(initial_phase);
        Ok(())
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    pub fn rate_hz(&self) -> f32 {
        self.rate_hz
    }

    pub fn sample_pair_at_offset(&self, offset_cycles: f32) -> QuadraturePair {
        let p_i = wrap_unit_phase(self.phase);
        let p_q = wrap_unit_phase(self.phase + offset_cycles);
        QuadraturePair {
            in_phase: self.evaluate(p_i),
            quadrature: self.evaluate(p_q),
        }
    }

    pub fn advance(&mut self) {
        let inc = self.rate_hz / self.sample_rate;
        self.phase = wrap_unit_phase(self.phase + inc);
    }

    pub fn next_pair(&mut self, offset_cycles: f32) -> QuadraturePair {
        let pair = self.sample_pair_at_offset(offset_cycles);
        self.advance();
        pair
    }

    pub fn next_quadrature(&mut self) -> QuadraturePair {
        self.next_pair(0.25)
    }

    fn evaluate(&self, unit_phase: f32) -> f32 {
        let warped = warp_phase_skew(unit_phase, self.skew);
        let raw = match self.waveform {
            LfoWaveform::Sine => sin_rad(warped * TAU),
            LfoWaveform::Triangle => eval_triangle(warped),
            LfoWaveform::Square => {
                if warped < self.duty_cycle {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SawUp => 2.0 * warped - 1.0,
            LfoWaveform::SawDown => 1.0 - 2.0 * warped,
            LfoWaveform::SoftSquare => eval_soft_square(warped, self.duty_cycle, self.softness),
            LfoWaveform::LogExp => eval_log_exp(warped),
        };
        apply_wave_drive(raw, self.wave_drive)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TremoloAutoPanProcessor {
    config: TremoloAutoPanConfig,
    lfo: QuadratureLfo,
    depth_smoother: ParameterSmoother,
    width_smoother: ParameterSmoother,
    phase_offset_smoother: ParameterSmoother,
    trim_gain_smoother: ParameterSmoother,
    last_in_phase: f32,
    last_quadrature: f32,
    last_gain_left: f32,
    last_gain_right: f32,
    processed_frames: u64,
}

impl TremoloAutoPanProcessor {
    pub fn new(config: TremoloAutoPanConfig) -> Result<Self, TremoloAutoPanError> {
        config.validate()?;
        let eff_rate = config.effective_rate_hz()?;
        let mut lfo = QuadratureLfo::new(config.sample_rate, eff_rate, config.waveform)?;
        lfo.set_duty_cycle(config.duty_cycle)?;
        lfo.set_skew(config.skew)?;
        lfo.set_softness(config.softness)?;
        lfo.set_wave_drive(config.wave_drive)?;

        let trim_lin = db_to_linear(config.output_trim_db);
        Ok(Self {
            config,
            lfo,
            depth_smoother: ParameterSmoother::new(
                config.depth,
                config.smoothing_ms,
                config.sample_rate,
            )?,
            width_smoother: ParameterSmoother::new(
                config.stereo_width,
                config.smoothing_ms,
                config.sample_rate,
            )?,
            phase_offset_smoother: ParameterSmoother::new(
                config.phase_offset_rad,
                config.smoothing_ms,
                config.sample_rate,
            )?,
            trim_gain_smoother: ParameterSmoother::new(
                trim_lin,
                config.smoothing_ms,
                config.sample_rate,
            )?,
            last_in_phase: 0.0,
            last_quadrature: 1.0,
            last_gain_left: trim_lin,
            last_gain_right: trim_lin,
            processed_frames: 0,
        })
    }

    pub fn apply_config(
        &mut self,
        config: TremoloAutoPanConfig,
    ) -> Result<(), TremoloAutoPanError> {
        config.validate()?;
        let eff_rate = config.effective_rate_hz()?;
        let sample_rate_changed = abs_f32(self.config.sample_rate - config.sample_rate) > EPS;
        if sample_rate_changed {
            let saved_phase = self.lfo.phase();
            self.lfo = QuadratureLfo::new(config.sample_rate, eff_rate, config.waveform)?;
            self.lfo.reset(saved_phase)?;
        } else {
            self.lfo.set_rate_hz(eff_rate)?;
            self.lfo.set_waveform(config.waveform);
        }
        self.lfo.set_duty_cycle(config.duty_cycle)?;
        self.lfo.set_skew(config.skew)?;
        self.lfo.set_softness(config.softness)?;
        self.lfo.set_wave_drive(config.wave_drive)?;

        self.depth_smoother
            .set_time_ms(config.smoothing_ms, config.sample_rate)?;
        self.width_smoother
            .set_time_ms(config.smoothing_ms, config.sample_rate)?;
        self.phase_offset_smoother
            .set_time_ms(config.smoothing_ms, config.sample_rate)?;
        self.trim_gain_smoother
            .set_time_ms(config.smoothing_ms, config.sample_rate)?;

        self.depth_smoother.set_target(config.depth)?;
        self.width_smoother.set_target(config.stereo_width)?;
        self.phase_offset_smoother
            .set_target(config.phase_offset_rad)?;
        self.trim_gain_smoother
            .set_target(db_to_linear(config.output_trim_db))?;

        self.config = config;
        Ok(())
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), TremoloAutoPanError> {
        if !rate_hz.is_finite() || rate_hz < MIN_RATE_HZ || rate_hz > MAX_RATE_HZ {
            return Err(TremoloAutoPanError::InvalidRateHz);
        }
        self.config.rate_hz = rate_hz;
        self.config.rate_sync = RateSyncMode::FreeHz;
        self.lfo.set_rate_hz(rate_hz)
    }

    pub fn set_tempo_bpm(&mut self, bpm: f32) -> Result<(), TremoloAutoPanError> {
        if !bpm.is_finite() || bpm < MIN_TEMPO_BPM || bpm > MAX_TEMPO_BPM {
            return Err(TremoloAutoPanError::InvalidTempoBpm);
        }
        self.config.tempo_bpm = bpm;
        if let RateSyncMode::TempoSync(div) = self.config.rate_sync {
            let hz = div.to_hz(bpm)?;
            self.lfo.set_rate_hz(hz)?;
        }
        Ok(())
    }

    pub fn set_rate_sync(&mut self, mode: RateSyncMode) -> Result<(), TremoloAutoPanError> {
        let mut next = self.config;
        next.rate_sync = mode;
        let hz = next.effective_rate_hz()?;
        self.config.rate_sync = mode;
        self.lfo.set_rate_hz(hz)
    }

    pub fn set_depth(&mut self, depth: f32) -> Result<(), TremoloAutoPanError> {
        if !depth.is_finite() || depth < MIN_DEPTH || depth > MAX_DEPTH {
            return Err(TremoloAutoPanError::InvalidDepth);
        }
        self.config.depth = depth;
        self.depth_smoother.set_target(depth)
    }

    pub fn set_stereo_width(&mut self, width: f32) -> Result<(), TremoloAutoPanError> {
        if !width.is_finite() || width < MIN_STEREO_WIDTH || width > MAX_STEREO_WIDTH {
            return Err(TremoloAutoPanError::InvalidStereoWidth);
        }
        self.config.stereo_width = width;
        self.width_smoother.set_target(width)
    }

    pub fn set_phase_offset_rad(&mut self, offset_rad: f32) -> Result<(), TremoloAutoPanError> {
        if !offset_rad.is_finite() || offset_rad < -PI || offset_rad > PI {
            return Err(TremoloAutoPanError::InvalidPhaseOffset);
        }
        self.config.phase_offset_rad = offset_rad;
        self.phase_offset_smoother.set_target(offset_rad)
    }

    pub fn set_mode(&mut self, mode: ModulationMode) {
        self.config.mode = mode;
    }

    pub fn set_waveform(&mut self, waveform: LfoWaveform) {
        self.config.waveform = waveform;
        self.lfo.set_waveform(waveform);
    }

    pub fn set_pan_law(&mut self, pan_law: PanLaw) {
        self.config.pan_law = pan_law;
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        let _ = self.lfo.reset(0.0);
        self.depth_smoother.snap(self.config.depth);
        self.width_smoother.snap(self.config.stereo_width);
        self.phase_offset_smoother
            .snap(self.config.phase_offset_rad);
        let trim_lin = db_to_linear(self.config.output_trim_db);
        self.trim_gain_smoother.snap(trim_lin);
        self.last_in_phase = 0.0;
        self.last_quadrature = 1.0;
        self.last_gain_left = trim_lin;
        self.last_gain_right = trim_lin;
        self.processed_frames = 0;
    }

    pub fn config(&self) -> TremoloAutoPanConfig {
        self.config
    }

    pub fn telemetry(&self) -> TremoloAutoPanTelemetry {
        TremoloAutoPanTelemetry {
            phase: self.lfo.phase(),
            effective_rate_hz: self.lfo.rate_hz(),
            last_in_phase: self.last_in_phase,
            last_quadrature: self.last_quadrature,
            last_gain_left: self.last_gain_left,
            last_gain_right: self.last_gain_right,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_frame(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), TremoloAutoPanError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(TremoloAutoPanError::NonFiniteSample);
        }

        let depth = clamp_f32(self.depth_smoother.next_value(), MIN_DEPTH, MAX_DEPTH);
        let width = clamp_f32(
            self.width_smoother.next_value(),
            MIN_STEREO_WIDTH,
            MAX_STEREO_WIDTH,
        );
        let phase_offset_rad = clamp_f32(self.phase_offset_smoother.next_value(), -PI, PI);
        let trim_gain = self.trim_gain_smoother.next_value();

        let offset_cycles = match self.config.mode {
            ModulationMode::Tremolo => 0.0,
            ModulationMode::AutoPan => 0.25,
            ModulationMode::QuadratureTremolo => 0.25,
            ModulationMode::DualPhase => phase_offset_rad / TAU,
        };

        let pair = self.lfo.next_pair(offset_cycles);
        self.last_in_phase = pair.in_phase;
        self.last_quadrature = pair.quadrature;
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            self.last_gain_left = 1.0;
            self.last_gain_right = 1.0;
            return Ok((left, right));
        }

        let (raw_gl, raw_gr) = match self.config.mode {
            ModulationMode::Tremolo => {
                let uni = 0.5 * (pair.in_phase + 1.0);
                let g = 1.0 - depth * (1.0 - uni);
                (g, g)
            }
            ModulationMode::QuadratureTremolo | ModulationMode::DualPhase => {
                let uni_l = 0.5 * (pair.in_phase + 1.0);
                let uni_q = 0.5 * (pair.quadrature + 1.0);
                let uni_r = uni_l + width * (uni_q - uni_l);
                let gl = 1.0 - depth * (1.0 - uni_l);
                let gr = 1.0 - depth * (1.0 - uni_r);
                (gl, gr)
            }
            ModulationMode::AutoPan => {
                let pan = clamp_f32(pair.in_phase * width, -1.0, 1.0);
                let (pan_l, pan_r) = compute_pan_gains(pan, self.config.pan_law);
                let gl = (1.0 - depth) + depth * pan_l;
                let gr = (1.0 - depth) + depth * pan_r;
                (gl, gr)
            }
        };

        let gl = raw_gl * trim_gain;
        let gr = raw_gr * trim_gain;
        self.last_gain_left = gl;
        self.last_gain_right = gr;
        Ok((left * gl, right * gr))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TremoloAutoPanError> {
        if left.len() != right.len() {
            return Err(TremoloAutoPanError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

fn compute_pan_gains(pan: f32, law: PanLaw) -> (f32, f32) {
    let p = clamp_f32(pan, -1.0, 1.0);
    let lin_l = 0.5 * (1.0 - p);
    let lin_r = 0.5 * (1.0 + p);
    match law {
        PanLaw::Linear => (lin_l, lin_r),
        PanLaw::ConstantPower | PanLaw::MinusThreeDb => {
            let angle = (p + 1.0) * FRAC_PI_4;
            (cos_rad(angle), sin_rad(angle))
        }
        PanLaw::MinusFourPointFiveDb => {
            let angle = (p + 1.0) * FRAC_PI_4;
            let cp_l = cos_rad(angle);
            let cp_r = sin_rad(angle);
            (sqrt_f32(lin_l * cp_l), sqrt_f32(lin_r * cp_r))
        }
    }
}

fn eval_triangle(phase: f32) -> f32 {
    if phase < 0.25 {
        4.0 * phase
    } else if phase < 0.75 {
        2.0 - 4.0 * phase
    } else {
        4.0 * phase - 4.0
    }
}

fn eval_soft_square(phase: f32, duty_cycle: f32, softness: f32) -> f32 {
    let edge = 0.005 + softness * 0.12;
    let sharp = if phase < duty_cycle { 1.0 } else { -1.0 };
    if softness <= EPS {
        return sharp;
    }
    let rise = smooth_step(0.0, edge, phase);
    let fall = 1.0 - smooth_step(duty_cycle - edge, duty_cycle, phase);
    let end_rise = smooth_step(1.0 - edge, 1.0, phase);
    let uni = clamp_f32(rise * fall + end_rise * (1.0 - rise), 0.0, 1.0);
    2.0 * uni - 1.0
}

fn eval_log_exp(phase: f32) -> f32 {
    let tri = if phase < 0.5 {
        phase * 2.0
    } else {
        (1.0 - phase) * 2.0
    };
    let shaped = (exp_f32(tri * 2.5) - 1.0) / (exp_f32(2.5) - 1.0);
    2.0 * clamp_f32(shaped, 0.0, 1.0) - 1.0
}

fn warp_phase_skew(phase: f32, skew: f32) -> f32 {
    let s = clamp_f32(skew, MIN_SHAPE_SKEW, MAX_SHAPE_SKEW);
    if abs_f32(s) <= EPS {
        return phase;
    }
    let pivot = 0.5 * (1.0 + s);
    if phase < pivot {
        0.5 * (phase / pivot)
    } else {
        0.5 + 0.5 * ((phase - pivot) / (1.0 - pivot))
    }
}

fn apply_wave_drive(sample: f32, drive: f32) -> f32 {
    let d = clamp_f32(drive, MIN_DRIVE, MAX_DRIVE);
    if d <= EPS {
        return clamp_f32(sample, -1.0, 1.0);
    }
    let gain = 1.0 + d * 4.0;
    let norm = tanh_approx(gain);
    if norm <= EPS {
        return clamp_f32(sample, -1.0, 1.0);
    }
    clamp_f32(tanh_approx(sample * gain) / norm, -1.0, 1.0)
}

fn smooth_step(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 + EPS {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = clamp_f32((x - edge0) / (edge1 - edge0), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn one_pole_coeff(time_ms: f32, sample_rate: f32) -> Result<f32, TremoloAutoPanError> {
    if !sample_rate.is_finite() || sample_rate < MIN_SAMPLE_RATE || sample_rate > MAX_SAMPLE_RATE {
        return Err(TremoloAutoPanError::InvalidSampleRate);
    }
    if !time_ms.is_finite() || time_ms < MIN_SMOOTHING_MS || time_ms > MAX_SMOOTHING_MS {
        return Err(TremoloAutoPanError::InvalidSmoothingMs);
    }
    if time_ms <= EPS {
        return Ok(0.0);
    }
    let tau_samples = (time_ms * 0.001) * sample_rate;
    Ok(exp_f32(-1.0 / tau_samples))
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * LN_10_DIV_20)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i64;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn round_i32(x: f32) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn wrap_unit_phase(phase: f32) -> f32 {
    let frac = phase - floor_f32(phase);
    if frac >= 1.0 {
        0.0
    } else if frac < 0.0 {
        frac + 1.0
    } else {
        frac
    }
}

fn wrap_rad_pi(angle: f32) -> f32 {
    let turns = (angle + PI) / TAU;
    let wrapped = (turns - floor_f32(turns)) * TAU - PI;
    clamp_f32(wrapped, -PI, PI)
}

fn sin_rad(angle: f32) -> f32 {
    let mut x = wrap_rad_pi(angle);
    if x > HALF_PI {
        x = PI - x;
    } else if x < -HALF_PI {
        x = -PI - x;
    }
    let x2 = x * x;
    let poly = 1.0
        + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0))));
    clamp_f32(x * poly, -1.0, 1.0)
}

fn cos_rad(angle: f32) -> f32 {
    sin_rad(angle + HALF_PI)
}

fn exp_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -80.0, 80.0);
    let k = round_i32(clamped * INV_LN_2);
    let r = clamped - (k as f32) * LN_2;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5040.0)))))));
    if k < -126 {
        return 0.0;
    }
    if k > 127 {
        return f32::MAX;
    }
    let pow2 = f32::from_bits(((k + 127) as u32) << 23);
    p * pow2
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

fn tanh_approx(x: f32) -> f32 {
    if x >= 9.0 {
        return 1.0;
    }
    if x <= -9.0 {
        return -1.0;
    }
    let e2 = exp_f32(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

#[cfg(test)]
mod tests;
