#![cfg_attr(not(test), no_std)]

#[cfg(test)]
mod tests;

const PI: f64 = 3.14159265358979323846;
const TAU: f64 = 6.28318530717958647692;
const HALF_PI: f64 = 1.57079632679489661923;
const DELAY_BUFFER_LEN: usize = 4096;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_LEN - 1;
const MIN_SAMPLE_RATE: f64 = 8000.0;
const MAX_SAMPLE_RATE: f64 = 384000.0;
const MAX_WOW_DEPTH_MS: f64 = 25.0;
const MAX_FLUTTER_DEPTH_MS: f64 = 8.0;
const MAX_FLUTTER_RATE_HZ: f64 = 30.0;
const MIN_MONO_CROSSOVER_HZ: f64 = 20.0;
const MAX_MONO_CROSSOVER_HZ: f64 = 500.0;
const MIN_BRAKE_TIME_MS: f64 = 20.0;
const MAX_BRAKE_TIME_MS: f64 = 15000.0;
const RIAA_T1_SEC: f64 = 0.003180;
const RIAA_T2_SEC: f64 = 0.000318;
const RIAA_T3_SEC: f64 = 0.000075;
const BASE_DELAY_SAMPLES: f64 = 2048.0;
const DEFAULT_PRNG_SEED: u64 = 0x5649_4E59_4C33_3333;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurntableSpeed {
    Rpm33,
    Rpm45,
    Rpm78,
}

impl TurntableSpeed {
    pub fn rpm(self) -> f64 {
        match self {
            Self::Rpm33 => 33.333333333333336,
            Self::Rpm45 => 45.0,
            Self::Rpm78 => 78.0,
        }
    }

    pub fn rotation_hz(self) -> f64 {
        self.rpm() / 60.0
    }

    pub fn flutter_multiplier(self) -> f64 {
        match self {
            Self::Rpm33 => 7.0,
            Self::Rpm45 => 6.0,
            Self::Rpm78 => 5.0,
        }
    }

    pub fn wear_brightness_scale(self) -> f64 {
        match self {
            Self::Rpm33 => 1.0,
            Self::Rpm45 => 0.85,
            Self::Rpm78 => 0.65,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiaaMode {
    Off,
    PlaybackDeEmphasis,
    PreEmphasis,
    MatchedColor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrakeCurveShape {
    Linear,
    Exponential,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrakeState {
    Running,
    Braking,
    Stopped,
    SpinningUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VinylTurntableError {
    InvalidSampleRate,
    InvalidWowDepth,
    InvalidFlutterDepth,
    InvalidFlutterRate,
    InvalidDustAmount,
    InvalidCrackleDensity,
    InvalidScratchAmount,
    InvalidStylusWear,
    InvalidRumbleAmount,
    InvalidMonoCrossover,
    InvalidMonoAmount,
    InvalidBrakeTime,
    InvalidSpinUpTime,
    InvalidMix,
    InvalidOutputGain,
    ChannelLengthMismatch,
}

impl VinylTurntableError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidWowDepth => "偏心抖晃深度必须为有限值且位于 0 ms 至 25 ms 之间",
            Self::InvalidFlutterDepth => "高频颤音深度必须为有限值且位于 0 ms 至 8 ms 之间",
            Self::InvalidFlutterRate => "颤音调制频率必须为有限值且位于 0 Hz 至 30 Hz 之间",
            Self::InvalidDustAmount => "灰尘噪点强度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidCrackleDensity => "噼啪爆裂密度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidScratchAmount => "周期划痕强度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidStylusWear => "唱针磨损程度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidRumbleAmount => "机械隆隆声强度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidMonoCrossover => "低频单声道分频点必须位于 20 Hz 至 500 Hz 之间",
            Self::InvalidMonoAmount => "低频单声道收敛强度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidBrakeTime => "刹车停盘时长必须为有限值且位于 20 ms 至 15000 ms 之间",
            Self::InvalidSpinUpTime => "启动回转时长必须为有限值且位于 20 ms 至 15000 ms 之间",
            Self::InvalidMix => "干湿混合比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGain => "输出增益必须为有限值且位于 0.0 至 4.0 之间",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度必须完全一致",
        }
    }
}

impl core::fmt::Display for VinylTurntableError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VinylTurntableConfig {
    pub sample_rate_hz: f64,
    pub speed: TurntableSpeed,
    pub wow_depth_ms: f64,
    pub flutter_depth_ms: f64,
    pub flutter_rate_hz: f64,
    pub dust_amount: f64,
    pub crackle_density: f64,
    pub scratch_amount: f64,
    pub stylus_wear: f64,
    pub rumble_amount: f64,
    pub riaa_mode: RiaaMode,
    pub mono_crossover_hz: f64,
    pub mono_amount: f64,
    pub brake_curve: BrakeCurveShape,
    pub brake_time_ms: f64,
    pub spinup_time_ms: f64,
    pub mix: f64,
    pub output_gain: f64,
    pub seed: u64,
}

impl Default for VinylTurntableConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            speed: TurntableSpeed::Rpm33,
            wow_depth_ms: 1.8,
            flutter_depth_ms: 0.35,
            flutter_rate_hz: 6.5,
            dust_amount: 0.25,
            crackle_density: 0.2,
            scratch_amount: 0.1,
            stylus_wear: 0.25,
            rumble_amount: 0.12,
            riaa_mode: RiaaMode::MatchedColor,
            mono_crossover_hz: 140.0,
            mono_amount: 0.9,
            brake_curve: BrakeCurveShape::Exponential,
            brake_time_ms: 850.0,
            spinup_time_ms: 600.0,
            mix: 1.0,
            output_gain: 1.0,
            seed: DEFAULT_PRNG_SEED,
        }
    }
}

impl VinylTurntableConfig {
    pub fn validate(&self) -> Result<(), VinylTurntableError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE) {
            return Err(VinylTurntableError::InvalidSampleRate);
        }
        if !in_range(self.wow_depth_ms, 0.0, MAX_WOW_DEPTH_MS) {
            return Err(VinylTurntableError::InvalidWowDepth);
        }
        if !in_range(self.flutter_depth_ms, 0.0, MAX_FLUTTER_DEPTH_MS) {
            return Err(VinylTurntableError::InvalidFlutterDepth);
        }
        if !in_range(self.flutter_rate_hz, 0.0, MAX_FLUTTER_RATE_HZ) {
            return Err(VinylTurntableError::InvalidFlutterRate);
        }
        if !in_range(self.dust_amount, 0.0, 1.0) {
            return Err(VinylTurntableError::InvalidDustAmount);
        }
        if !in_range(self.crackle_density, 0.0, 1.0) {
            return Err(VinylTurntableError::InvalidCrackleDensity);
        }
        if !in_range(self.scratch_amount, 0.0, 1.0) {
            return Err(VinylTurntableError::InvalidScratchAmount);
        }
        if !in_range(self.stylus_wear, 0.0, 1.0) {
            return Err(VinylTurntableError::InvalidStylusWear);
        }
        if !in_range(self.rumble_amount, 0.0, 1.0) {
            return Err(VinylTurntableError::InvalidRumbleAmount);
        }
        if !in_range(
            self.mono_crossover_hz,
            MIN_MONO_CROSSOVER_HZ,
            MAX_MONO_CROSSOVER_HZ,
        ) {
            return Err(VinylTurntableError::InvalidMonoCrossover);
        }
        if !in_range(self.mono_amount, 0.0, 1.0) {
            return Err(VinylTurntableError::InvalidMonoAmount);
        }
        if !in_range(self.brake_time_ms, MIN_BRAKE_TIME_MS, MAX_BRAKE_TIME_MS) {
            return Err(VinylTurntableError::InvalidBrakeTime);
        }
        if !in_range(self.spinup_time_ms, MIN_BRAKE_TIME_MS, MAX_BRAKE_TIME_MS) {
            return Err(VinylTurntableError::InvalidSpinUpTime);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(VinylTurntableError::InvalidMix);
        }
        if !in_range(self.output_gain, 0.0, 4.0) {
            return Err(VinylTurntableError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VinylTurntableTelemetry {
    pub brake_state: BrakeState,
    pub speed_factor: f64,
    pub rotation_phase: f64,
    pub last_delay_samples: f64,
    pub dust_pulse_count: u64,
    pub scratch_pulse_count: u64,
    pub peak_output: f64,
    pub last_side_low_rms: f64,
    pub frames_processed: u64,
}

#[derive(Clone, Copy, Debug)]
struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    fn new(seed: u64) -> Self {
        let initial = if seed == 0 { DEFAULT_PRNG_SEED } else { seed };
        Self { state: initial }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.state = x;
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f64 {
        let top = self.next_u64() >> 11;
        (top as f64) * (1.0 / 9007199254740992.0)
    }

    fn next_bipolar(&mut self) -> f64 {
        self.next_unit() * 2.0 - 1.0
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleFilter {
    coeff: f64,
    state: f64,
}

impl OnePoleFilter {
    fn lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let max_fc = sample_rate_hz * 0.45;
        let fc = clamp_f64(cutoff_hz, 5.0, max_fc);
        let coeff = 1.0 - exp_f64(-TAU * fc / sample_rate_hz);
        Self { coeff, state: 0.0 }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let max_fc = sample_rate_hz * 0.45;
        let fc = clamp_f64(cutoff_hz, 5.0, max_fc);
        self.coeff = 1.0 - exp_f64(-TAU * fc / sample_rate_hz);
    }

    fn process_lp(&mut self, input: f64) -> f64 {
        self.state += self.coeff * (input - self.state);
        self.state
    }

    fn process_hp(&mut self, input: f64) -> f64 {
        let lp = self.process_lp(input);
        input - lp
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct BilinearPoleZero {
    b0: f64,
    b1: f64,
    a1: f64,
    x1: f64,
    y1: f64,
}

impl BilinearPoleZero {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn from_analog_tau(zero_tau_sec: f64, pole_tau_sec: f64, sample_rate_hz: f64) -> Self {
        let k = 2.0 * sample_rate_hz;
        let denom = k * pole_tau_sec + 1.0;
        if abs_f64(denom) < 1.0e-12 {
            return Self::identity();
        }
        let inv = 1.0 / denom;
        let b0 = (k * zero_tau_sec + 1.0) * inv;
        let b1 = (1.0 - k * zero_tau_sec) * inv;
        let a1 = (1.0 - k * pole_tau_sec) * inv;
        Self {
            b0,
            b1,
            a1,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b1 * self.x1 - self.a1 * self.y1;
        self.x1 = x;
        self.y1 = sanitize_f64(clamp_f64(y, -16.0, 16.0));
        self.y1
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct RiaaChannel {
    mode: RiaaMode,
    stage_a: BilinearPoleZero,
    stage_b: BilinearPoleZero,
    trim: f64,
}

impl RiaaChannel {
    fn new(mode: RiaaMode, sample_rate_hz: f64) -> Self {
        let mut ch = Self {
            mode,
            stage_a: BilinearPoleZero::identity(),
            stage_b: BilinearPoleZero::identity(),
            trim: 1.0,
        };
        ch.configure(mode, sample_rate_hz);
        ch
    }

    fn configure(&mut self, mode: RiaaMode, sample_rate_hz: f64) {
        self.mode = mode;
        match mode {
            RiaaMode::Off => {
                self.stage_a = BilinearPoleZero::identity();
                self.stage_b = BilinearPoleZero::identity();
                self.trim = 1.0;
            }
            RiaaMode::PlaybackDeEmphasis => {
                self.stage_a =
                    BilinearPoleZero::from_analog_tau(RIAA_T2_SEC, RIAA_T1_SEC, sample_rate_hz);
                self.stage_b = BilinearPoleZero::from_analog_tau(0.0, RIAA_T3_SEC, sample_rate_hz);
                self.trim = 0.35;
            }
            RiaaMode::PreEmphasis => {
                self.stage_a =
                    BilinearPoleZero::from_analog_tau(RIAA_T1_SEC, RIAA_T2_SEC, sample_rate_hz);
                self.stage_b = BilinearPoleZero::from_analog_tau(RIAA_T3_SEC, 0.0, sample_rate_hz);
                self.trim = 0.14;
            }
            RiaaMode::MatchedColor => {
                self.stage_a = BilinearPoleZero::from_analog_tau(
                    RIAA_T2_SEC * 1.03,
                    RIAA_T1_SEC * 0.97,
                    sample_rate_hz,
                );
                self.stage_b = BilinearPoleZero::from_analog_tau(
                    RIAA_T3_SEC * 0.92,
                    RIAA_T3_SEC * 1.08,
                    sample_rate_hz,
                );
                self.trim = 0.95;
            }
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        if matches!(self.mode, RiaaMode::Off) {
            return input;
        }
        let s1 = self.stage_a.process(input);
        let s2 = self.stage_b.process(s1);
        s2 * self.trim
    }

    fn reset(&mut self) {
        self.stage_a.reset();
        self.stage_b.reset();
    }
}

pub struct VinylTurntableDsp {
    config: VinylTurntableConfig,
    delay_left: [f64; DELAY_BUFFER_LEN],
    delay_right: [f64; DELAY_BUFFER_LEN],
    write_pos: usize,
    read_head_offset: f64,
    wow_phase: f64,
    flutter_phase: f64,
    rumble_phase: f64,
    scratch_phase: f64,
    dust_env_left: f64,
    dust_env_right: f64,
    scratch_env_left: f64,
    scratch_env_right: f64,
    wear_lp_left: OnePoleFilter,
    wear_lp_right: OnePoleFilter,
    rumble_lp: OnePoleFilter,
    mono_side_lp: OnePoleFilter,
    dc_block_left: OnePoleFilter,
    dc_block_right: OnePoleFilter,
    riaa_left: RiaaChannel,
    riaa_right: RiaaChannel,
    rng: DeterministicRng,
    brake_state: BrakeState,
    brake_progress: f64,
    speed_factor: f64,
    last_delay_samples: f64,
    dust_pulse_count: u64,
    scratch_pulse_count: u64,
    peak_output: f64,
    last_side_low_rms: f64,
    frames_processed: u64,
}

impl VinylTurntableDsp {
    pub fn new(config: VinylTurntableConfig) -> Result<Self, VinylTurntableError> {
        config.validate()?;
        let wear_cutoff = compute_wear_cutoff_hz(config.stylus_wear, config.speed);
        let sr = config.sample_rate_hz;
        Ok(Self {
            config,
            delay_left: [0.0; DELAY_BUFFER_LEN],
            delay_right: [0.0; DELAY_BUFFER_LEN],
            write_pos: 0,
            read_head_offset: BASE_DELAY_SAMPLES,
            wow_phase: 0.0,
            flutter_phase: 0.0,
            rumble_phase: 0.0,
            scratch_phase: 0.37,
            dust_env_left: 0.0,
            dust_env_right: 0.0,
            scratch_env_left: 0.0,
            scratch_env_right: 0.0,
            wear_lp_left: OnePoleFilter::lowpass(wear_cutoff, sr),
            wear_lp_right: OnePoleFilter::lowpass(wear_cutoff, sr),
            rumble_lp: OnePoleFilter::lowpass(55.0, sr),
            mono_side_lp: OnePoleFilter::lowpass(config.mono_crossover_hz, sr),
            dc_block_left: OnePoleFilter::lowpass(12.0, sr),
            dc_block_right: OnePoleFilter::lowpass(12.0, sr),
            riaa_left: RiaaChannel::new(config.riaa_mode, sr),
            riaa_right: RiaaChannel::new(config.riaa_mode, sr),
            rng: DeterministicRng::new(config.seed),
            brake_state: BrakeState::Running,
            brake_progress: 0.0,
            speed_factor: 1.0,
            last_delay_samples: BASE_DELAY_SAMPLES,
            dust_pulse_count: 0,
            scratch_pulse_count: 0,
            peak_output: 0.0,
            last_side_low_rms: 0.0,
            frames_processed: 0,
        })
    }

    pub fn config(&self) -> VinylTurntableConfig {
        self.config
    }

    pub fn set_config(&mut self, config: VinylTurntableConfig) -> Result<(), VinylTurntableError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let sr_changed = abs_f64(sr - self.config.sample_rate_hz) > 1.0e-6;
        let wear_cutoff = compute_wear_cutoff_hz(config.stylus_wear, config.speed);
        self.wear_lp_left.set_cutoff(wear_cutoff, sr);
        self.wear_lp_right.set_cutoff(wear_cutoff, sr);
        self.mono_side_lp.set_cutoff(config.mono_crossover_hz, sr);
        if sr_changed || config.riaa_mode != self.config.riaa_mode {
            self.riaa_left.configure(config.riaa_mode, sr);
            self.riaa_right.configure(config.riaa_mode, sr);
        }
        if sr_changed {
            self.rumble_lp.set_cutoff(55.0, sr);
            self.dc_block_left.set_cutoff(12.0, sr);
            self.dc_block_right.set_cutoff(12.0, sr);
        }
        self.config = config;
        Ok(())
    }

    pub fn set_speed(&mut self, speed: TurntableSpeed) {
        self.config.speed = speed;
        let wear_cutoff = compute_wear_cutoff_hz(self.config.stylus_wear, speed);
        self.wear_lp_left
            .set_cutoff(wear_cutoff, self.config.sample_rate_hz);
        self.wear_lp_right
            .set_cutoff(wear_cutoff, self.config.sample_rate_hz);
    }

    pub fn trigger_brake(&mut self) {
        match self.brake_state {
            BrakeState::Stopped => {}
            BrakeState::Braking => {}
            BrakeState::Running | BrakeState::SpinningUp => {
                self.brake_progress = 1.0 - self.speed_factor;
                self.brake_state = BrakeState::Braking;
            }
        }
    }

    pub fn trigger_spin_up(&mut self) {
        match self.brake_state {
            BrakeState::Running => {}
            BrakeState::SpinningUp => {}
            BrakeState::Stopped | BrakeState::Braking => {
                self.brake_progress = self.speed_factor;
                self.brake_state = BrakeState::SpinningUp;
            }
        }
    }

    pub fn brake_state(&self) -> BrakeState {
        self.brake_state
    }

    pub fn speed_factor(&self) -> f64 {
        self.speed_factor
    }

    pub fn reset(&mut self) {
        self.delay_left = [0.0; DELAY_BUFFER_LEN];
        self.delay_right = [0.0; DELAY_BUFFER_LEN];
        self.write_pos = 0;
        self.read_head_offset = BASE_DELAY_SAMPLES;
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.rumble_phase = 0.0;
        self.scratch_phase = 0.37;
        self.dust_env_left = 0.0;
        self.dust_env_right = 0.0;
        self.scratch_env_left = 0.0;
        self.scratch_env_right = 0.0;
        self.wear_lp_left.reset();
        self.wear_lp_right.reset();
        self.rumble_lp.reset();
        self.mono_side_lp.reset();
        self.dc_block_left.reset();
        self.dc_block_right.reset();
        self.riaa_left.reset();
        self.riaa_right.reset();
        self.rng = DeterministicRng::new(self.config.seed);
        self.brake_state = BrakeState::Running;
        self.brake_progress = 0.0;
        self.speed_factor = 1.0;
        self.last_delay_samples = BASE_DELAY_SAMPLES;
        self.dust_pulse_count = 0;
        self.scratch_pulse_count = 0;
        self.peak_output = 0.0;
        self.last_side_low_rms = 0.0;
        self.frames_processed = 0;
    }

    pub fn telemetry(&self) -> VinylTurntableTelemetry {
        VinylTurntableTelemetry {
            brake_state: self.brake_state,
            speed_factor: self.speed_factor,
            rotation_phase: self.wow_phase,
            last_delay_samples: self.last_delay_samples,
            dust_pulse_count: self.dust_pulse_count,
            scratch_pulse_count: self.scratch_pulse_count,
            peak_output: self.peak_output,
            last_side_low_rms: self.last_side_low_rms,
            frames_processed: self.frames_processed,
        }
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_f64(left);
        let dry_r = sanitize_f64(right);
        let sr = self.config.sample_rate_hz;
        let inv_sr = 1.0 / sr;

        self.advance_brake_envelope(sr);
        let speed_mul = self.speed_factor;

        let rot_hz = self.config.speed.rotation_hz() * speed_mul;
        let wow_inc = rot_hz * inv_sr;
        let flutter_inc = self.config.flutter_rate_hz
            * self.config.speed.flutter_multiplier()
            * 0.16
            * speed_mul
            * inv_sr;
        let prev_wow_phase = self.wow_phase;
        self.wow_phase = wrap_unit(self.wow_phase + wow_inc);
        self.flutter_phase = wrap_unit(self.flutter_phase + flutter_inc);
        self.rumble_phase = wrap_unit(self.rumble_phase + 29.0 * speed_mul * inv_sr);

        let wow_lfo =
            sin_tau(self.wow_phase) + 0.18 * sin_tau(wrap_unit(self.wow_phase * 2.0 + 0.11));
        let flutter_lfo =
            sin_tau(self.flutter_phase) + 0.35 * cos_tau(wrap_unit(self.flutter_phase * 1.73));

        let ms_to_samples = sr * 0.001;
        let wow_samples = wow_lfo * self.config.wow_depth_ms * ms_to_samples;
        let flutter_samples = flutter_lfo * self.config.flutter_depth_ms * ms_to_samples;
        let mod_samples = (wow_samples + flutter_samples) * speed_mul;

        let wpos = self.write_pos;
        self.delay_left[wpos] = dry_l;
        self.delay_right[wpos] = dry_r;

        match self.brake_state {
            BrakeState::Running => {
                self.read_head_offset = clamp_f64(
                    BASE_DELAY_SAMPLES + mod_samples,
                    4.0,
                    (DELAY_BUFFER_LEN - 8) as f64,
                );
            }
            BrakeState::Braking | BrakeState::SpinningUp => {
                let target = clamp_f64(
                    self.read_head_offset + (1.0 - speed_mul),
                    4.0,
                    (DELAY_BUFFER_LEN - 8) as f64,
                );
                let modulated = clamp_f64(
                    target + mod_samples * 0.35,
                    4.0,
                    (DELAY_BUFFER_LEN - 8) as f64,
                );
                self.read_head_offset = target * 0.5 + modulated * 0.5;
            }
            BrakeState::Stopped => {
                self.read_head_offset =
                    clamp_f64(self.read_head_offset, 4.0, (DELAY_BUFFER_LEN - 8) as f64);
            }
        }
        self.last_delay_samples = self.read_head_offset;

        let mut wet_l = read_delay_linear(&self.delay_left, wpos, self.read_head_offset);
        let mut wet_r = read_delay_linear(&self.delay_right, wpos, self.read_head_offset);
        self.write_pos = (wpos + 1) & DELAY_BUFFER_MASK;

        if matches!(self.brake_state, BrakeState::Stopped) {
            wet_l = 0.0;
            wet_r = 0.0;
        } else if speed_mul < 0.2 {
            let fade = speed_mul * 5.0;
            wet_l *= fade;
            wet_r *= fade;
        }

        let (noise_l, noise_r) = self.generate_surface_artifacts(prev_wow_phase, speed_mul);
        wet_l += noise_l;
        wet_r += noise_r;

        if self.config.stylus_wear > 0.0 {
            let drive = 1.0 + self.config.stylus_wear * 2.2;
            let sat_l = soft_saturate(wet_l * drive) / drive;
            let sat_r = soft_saturate(wet_r * drive) / drive;
            let blend = self.config.stylus_wear * 0.65;
            wet_l = wet_l * (1.0 - blend) + self.wear_lp_left.process_lp(sat_l) * blend;
            wet_r = wet_r * (1.0 - blend) + self.wear_lp_right.process_lp(sat_r) * blend;
        }

        wet_l = self.riaa_left.process(wet_l);
        wet_r = self.riaa_right.process(wet_r);

        let mid = 0.5 * (wet_l + wet_r);
        let side = 0.5 * (wet_l - wet_r);
        let side_low = self.mono_side_lp.process_lp(side);
        let side_high = side - side_low;
        let converged_side = side_high + side_low * (1.0 - self.config.mono_amount);
        self.last_side_low_rms = abs_f64(side_low * (1.0 - self.config.mono_amount));
        wet_l = mid + converged_side;
        wet_r = mid - converged_side;

        wet_l = self.dc_block_left.process_hp(wet_l);
        wet_r = self.dc_block_right.process_hp(wet_r);

        let mix = self.config.mix;
        let gain = self.config.output_gain;
        let out_l = sanitize_f64((dry_l * (1.0 - mix) + wet_l * mix) * gain);
        let out_r = sanitize_f64((dry_r * (1.0 - mix) + wet_r * mix) * gain);

        let frame_peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        if frame_peak > self.peak_output {
            self.peak_output = frame_peak;
        }
        self.frames_processed = self.frames_processed.wrapping_add(1);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), VinylTurntableError> {
        if left.len() != right.len() {
            return Err(VinylTurntableError::ChannelLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn process_frame_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (ol, or) = self.process_frame(left as f64, right as f64);
        (ol as f32, or as f32)
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), VinylTurntableError> {
        if left.len() != right.len() {
            return Err(VinylTurntableError::ChannelLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_frame(left[i] as f64, right[i] as f64);
            left[i] = ol as f32;
            right[i] = or as f32;
        }
        Ok(())
    }

    fn advance_brake_envelope(&mut self, sample_rate_hz: f64) {
        match self.brake_state {
            BrakeState::Running => {
                self.speed_factor = 1.0;
                self.brake_progress = 0.0;
            }
            BrakeState::Stopped => {
                self.speed_factor = 0.0;
                self.brake_progress = 1.0;
            }
            BrakeState::Braking => {
                let dur_samples = max_f64(1.0, self.config.brake_time_ms * 0.001 * sample_rate_hz);
                self.brake_progress = clamp_f64(self.brake_progress + 1.0 / dur_samples, 0.0, 1.0);
                let shaped = shape_curve(self.brake_progress, self.config.brake_curve);
                self.speed_factor = clamp_f64(1.0 - shaped, 0.0, 1.0);
                if self.brake_progress >= 1.0 {
                    self.brake_state = BrakeState::Stopped;
                    self.speed_factor = 0.0;
                }
            }
            BrakeState::SpinningUp => {
                let dur_samples = max_f64(1.0, self.config.spinup_time_ms * 0.001 * sample_rate_hz);
                self.brake_progress = clamp_f64(self.brake_progress + 1.0 / dur_samples, 0.0, 1.0);
                let shaped = shape_curve(self.brake_progress, self.config.brake_curve);
                self.speed_factor = clamp_f64(shaped, 0.0, 1.0);
                if self.brake_progress >= 1.0 {
                    self.brake_state = BrakeState::Running;
                    self.speed_factor = 1.0;
                }
            }
        }
    }

    fn generate_surface_artifacts(&mut self, prev_wow_phase: f64, speed_mul: f64) -> (f64, f64) {
        if speed_mul <= 1.0e-5 {
            self.dust_env_left *= 0.85;
            self.dust_env_right *= 0.85;
            self.scratch_env_left *= 0.85;
            self.scratch_env_right *= 0.85;
            return (0.0, 0.0);
        }

        let dust_amt = self.config.dust_amount;
        let crackle = self.config.crackle_density;
        let scratch_amt = self.config.scratch_amount;
        let rumble_amt = self.config.rumble_amount;

        let hiss_l = self.rng.next_bipolar() * dust_amt * 0.004 * speed_mul;
        let hiss_r = self.rng.next_bipolar() * dust_amt * 0.004 * speed_mul;

        let pop_prob = crackle * crackle * 0.008 * speed_mul;
        let roll_l = self.rng.next_unit();
        if roll_l < pop_prob {
            let amp = (0.25 + 0.75 * self.rng.next_unit()) * (0.1 + 0.9 * dust_amt) * 0.45;
            let sign = if self.rng.next_unit() > 0.5 {
                1.0
            } else {
                -1.0
            };
            self.dust_env_left += amp * sign;
            self.dust_env_right += amp * sign * 0.35;
            self.dust_pulse_count = self.dust_pulse_count.wrapping_add(1);
        }

        let roll_r = self.rng.next_unit();
        if roll_r < pop_prob {
            let amp = (0.25 + 0.75 * self.rng.next_unit()) * (0.1 + 0.9 * dust_amt) * 0.45;
            let sign = if self.rng.next_unit() > 0.5 {
                1.0
            } else {
                -1.0
            };
            self.dust_env_right += amp * sign;
            self.dust_env_left += amp * sign * 0.35;
            self.dust_pulse_count = self.dust_pulse_count.wrapping_add(1);
        }

        let crossed_scratch =
            prev_wow_phase < self.scratch_phase && self.wow_phase >= self.scratch_phase;
        if scratch_amt > 0.0 && crossed_scratch {
            let amp = scratch_amt * 0.55 * speed_mul;
            self.scratch_env_left += amp;
            self.scratch_env_right -= amp * 0.6;
            self.scratch_pulse_count = self.scratch_pulse_count.wrapping_add(1);
        }

        self.dust_env_left *= 0.82;
        self.dust_env_right *= 0.82;
        self.scratch_env_left *= 0.91;
        self.scratch_env_right *= 0.91;

        let rumble_raw = (sin_tau(self.rumble_phase) + 0.35 * self.rng.next_bipolar())
            * rumble_amt
            * 0.025
            * speed_mul;
        let rumble = self.rumble_lp.process_lp(rumble_raw);

        let total_l = clamp_f64(
            hiss_l + self.dust_env_left + self.scratch_env_left + rumble,
            -1.0,
            1.0,
        );
        let total_r = clamp_f64(
            hiss_r + self.dust_env_right + self.scratch_env_right + rumble,
            -1.0,
            1.0,
        );
        (total_l, total_r)
    }
}

fn compute_wear_cutoff_hz(stylus_wear: f64, speed: TurntableSpeed) -> f64 {
    let base_hz = 18500.0 - stylus_wear * 13500.0;
    clamp_f64(base_hz * speed.wear_brightness_scale(), 2200.0, 20000.0)
}

fn shape_curve(progress: f64, shape: BrakeCurveShape) -> f64 {
    let t = clamp_f64(progress, 0.0, 1.0);
    match shape {
        BrakeCurveShape::Linear => t,
        BrakeCurveShape::Exponential => 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t),
        BrakeCurveShape::SCurve => t * t * (3.0 - 2.0 * t),
    }
}

fn read_delay_linear(buffer: &[f64; DELAY_BUFFER_LEN], write_pos: usize, delay: f64) -> f64 {
    let d = clamp_f64(delay, 0.0, (DELAY_BUFFER_LEN - 2) as f64);
    let idx_floor = d as usize;
    let frac = d - idx_floor as f64;
    let idx0 = write_pos.wrapping_sub(idx_floor) & DELAY_BUFFER_MASK;
    let idx1 = write_pos.wrapping_sub(idx_floor + 1) & DELAY_BUFFER_MASK;
    let s0 = buffer[idx0];
    let s1 = buffer[idx1];
    s0 + (s1 - s0) * frac
}

fn soft_saturate(x: f64) -> f64 {
    let clamped = clamp_f64(x, -3.0, 3.0);
    let x2 = clamped * clamped;
    clamped * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn in_range(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn sanitize_f64(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(x, lo), hi)
}

fn wrap_unit(phase: f64) -> f64 {
    let mut p = phase;
    if !p.is_finite() {
        return 0.0;
    }
    if p >= 1.0 {
        p -= (p as i64) as f64;
    } else if p < 0.0 {
        let k = ((-p) as i64) + 1;
        p += k as f64;
    }
    if p >= 1.0 { 0.0 } else { p }
}

fn sin_tau(unit_phase: f64) -> f64 {
    let p = wrap_unit(unit_phase);
    let mut x = p * TAU;
    if x > PI {
        x -= TAU;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut ax = abs_f64(x);
    if ax > HALF_PI {
        ax = PI - ax;
    }
    let x2 = ax * ax;
    let poly = ax * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0))));
    poly * sign
}

fn cos_tau(unit_phase: f64) -> f64 {
    sin_tau(wrap_unit(unit_phase + 0.25))
}

fn exp_f64(x: f64) -> f64 {
    let xc = clamp_f64(x, -40.0, 20.0);
    let mut reduced = xc;
    let mut steps = 0usize;
    while abs_f64(reduced) > 0.5 && steps < 8 {
        reduced *= 0.5;
        steps += 1;
    }
    let r2 = reduced * reduced;
    let r3 = r2 * reduced;
    let r4 = r2 * r2;
    let r5 = r4 * reduced;
    let mut val =
        1.0 + reduced + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    let mut i = 0usize;
    while i < steps {
        val *= val;
        i += 1;
    }
    val
}
