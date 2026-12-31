use core::error::Error;
use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_WOW_RATE_HZ: f32 = 0.05;
const MAX_WOW_RATE_HZ: f32 = 4.0;
const MIN_FLUTTER_RATE_HZ: f32 = 4.0;
const MAX_FLUTTER_RATE_HZ: f32 = 40.0;
const MAX_STEREO_PHASE_OFFSET: f32 = 0.5;
const MAX_SMOOTHING_MS: f32 = 500.0;
const DELAY_LEN: usize = 4_096;
const DELAY_MASK: usize = DELAY_LEN - 1;
const MAX_MOD_DELAY_MS: f32 = 18.0;
const MAX_WOW_SWING_MS: f32 = 4.5;
const MAX_FLUTTER_SWING_MS: f32 = 1.25;
const MAX_DRIFT_SWING_MS: f32 = 2.0;
const MAX_SCRAPE_SWING_MS: f32 = 0.25;
const TAU_F64: f64 = core::f64::consts::TAU;
const DEFAULT_SEED: u64 = 0x5441_5045_574F_5731;
const INV_U64_MANTISSA: f64 = 1.0 / 9_007_199_254_740_992.0;
const CENTS_PER_OCTAVE_LN2: f64 = 1_731.234_049_066_756_2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TapeFlutterWowError {
    InvalidSampleRate,
    InvalidWowRate,
    InvalidWowDepth,
    InvalidFlutterRate,
    InvalidFlutterDepth,
    InvalidDriftAmount,
    InvalidScrapeAmount,
    InvalidStereoPhaseOffset,
    InvalidStereoSpread,
    InvalidMix,
    InvalidSmoothingMs,
}

impl TapeFlutterWowError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidWowRate => "晃动频率无效，必须在 0.05 Hz 至 4.0 Hz 之间",
            Self::InvalidWowDepth => "晃动深度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidFlutterRate => "颤振频率无效，必须在 4.0 Hz 至 40.0 Hz 之间",
            Self::InvalidFlutterDepth => "颤振深度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidDriftAmount => "慢速漂移量无效，必须在 0.0 至 1.0 之间",
            Self::InvalidScrapeAmount => "刮擦抖动量无效，必须在 0.0 至 1.0 之间",
            Self::InvalidStereoPhaseOffset => "立体声相位偏移无效，必须在 0.0 至 0.5 之间",
            Self::InvalidStereoSpread => "立体声展宽无效，必须在 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿比无效，必须在 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须在 0.0 ms 至 500.0 ms 之间",
        }
    }
}

impl fmt::Display for TapeFlutterWowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TapeFlutterWowError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum TapeSpeedProfile {
    Ips3_75,
    Ips7_5,
    #[default]
    Ips15,
    Ips30,
}

impl TapeSpeedProfile {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Ips3_75 => "3.75 IPS（低速磁带）",
            Self::Ips7_5 => "7.5 IPS（中速磁带）",
            Self::Ips15 => "15 IPS（标准母带机）",
            Self::Ips30 => "30 IPS（高速母带机）",
        }
    }

    pub fn ips(&self) -> f32 {
        match self {
            Self::Ips3_75 => 3.75,
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    fn wow_scale(&self) -> f32 {
        match self {
            Self::Ips3_75 => 1.35,
            Self::Ips7_5 => 1.0,
            Self::Ips15 => 0.65,
            Self::Ips30 => 0.35,
        }
    }

    fn flutter_scale(&self) -> f32 {
        match self {
            Self::Ips3_75 => 1.25,
            Self::Ips7_5 => 0.95,
            Self::Ips15 => 0.70,
            Self::Ips30 => 0.45,
        }
    }

    fn base_delay_ms(&self) -> f32 {
        match self {
            Self::Ips3_75 => 9.5,
            Self::Ips7_5 => 8.0,
            Self::Ips15 => 6.5,
            Self::Ips30 => 5.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum InterpolationMode {
    Linear,
    #[default]
    CubicHermite,
}

impl InterpolationMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性插值",
            Self::CubicHermite => "三次埃尔米特插值",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TapeTransportPreset {
    MasterStudio,
    VintageReel,
    CassetteDeck,
    WornLoop,
}

impl TapeTransportPreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MasterStudio => "母带级精调",
            Self::VintageReel => "复古开盘机",
            Self::CassetteDeck => "卡带随身听",
            Self::WornLoop => "老旧磁带环",
        }
    }

    pub fn to_config(self) -> TapeFlutterWowConfig {
        match self {
            Self::MasterStudio => TapeFlutterWowConfig {
                speed_profile: TapeSpeedProfile::Ips30,
                interpolation: InterpolationMode::CubicHermite,
                wow_rate_hz: 0.45,
                wow_depth: 0.08,
                flutter_rate_hz: 7.5,
                flutter_depth: 0.05,
                drift_amount: 0.06,
                scrape_amount: 0.04,
                stereo_phase_offset: 0.06,
                stereo_spread: 0.2,
                mix: 1.0,
                smoothing_ms: 15.0,
            },
            Self::VintageReel => TapeFlutterWowConfig {
                speed_profile: TapeSpeedProfile::Ips15,
                interpolation: InterpolationMode::CubicHermite,
                wow_rate_hz: 0.65,
                wow_depth: 0.25,
                flutter_rate_hz: 8.5,
                flutter_depth: 0.18,
                drift_amount: 0.2,
                scrape_amount: 0.1,
                stereo_phase_offset: 0.125,
                stereo_spread: 0.35,
                mix: 1.0,
                smoothing_ms: 12.0,
            },
            Self::CassetteDeck => TapeFlutterWowConfig {
                speed_profile: TapeSpeedProfile::Ips3_75,
                interpolation: InterpolationMode::CubicHermite,
                wow_rate_hz: 1.15,
                wow_depth: 0.48,
                flutter_rate_hz: 12.5,
                flutter_depth: 0.36,
                drift_amount: 0.42,
                scrape_amount: 0.28,
                stereo_phase_offset: 0.18,
                stereo_spread: 0.55,
                mix: 1.0,
                smoothing_ms: 10.0,
            },
            Self::WornLoop => TapeFlutterWowConfig {
                speed_profile: TapeSpeedProfile::Ips3_75,
                interpolation: InterpolationMode::CubicHermite,
                wow_rate_hz: 0.85,
                wow_depth: 0.78,
                flutter_rate_hz: 16.0,
                flutter_depth: 0.55,
                drift_amount: 0.7,
                scrape_amount: 0.45,
                stereo_phase_offset: 0.25,
                stereo_spread: 0.75,
                mix: 1.0,
                smoothing_ms: 8.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapeFlutterWowConfig {
    pub speed_profile: TapeSpeedProfile,
    pub interpolation: InterpolationMode,
    pub wow_rate_hz: f32,
    pub wow_depth: f32,
    pub flutter_rate_hz: f32,
    pub flutter_depth: f32,
    pub drift_amount: f32,
    pub scrape_amount: f32,
    pub stereo_phase_offset: f32,
    pub stereo_spread: f32,
    pub mix: f32,
    pub smoothing_ms: f32,
}

impl Default for TapeFlutterWowConfig {
    fn default() -> Self {
        TapeTransportPreset::VintageReel.to_config()
    }
}

impl TapeFlutterWowConfig {
    pub fn validate(&self) -> Result<(), TapeFlutterWowError> {
        if !in_range(self.wow_rate_hz, MIN_WOW_RATE_HZ, MAX_WOW_RATE_HZ) {
            return Err(TapeFlutterWowError::InvalidWowRate);
        }
        if !in_range(self.wow_depth, 0.0, 1.0) {
            return Err(TapeFlutterWowError::InvalidWowDepth);
        }
        if !in_range(
            self.flutter_rate_hz,
            MIN_FLUTTER_RATE_HZ,
            MAX_FLUTTER_RATE_HZ,
        ) {
            return Err(TapeFlutterWowError::InvalidFlutterRate);
        }
        if !in_range(self.flutter_depth, 0.0, 1.0) {
            return Err(TapeFlutterWowError::InvalidFlutterDepth);
        }
        if !in_range(self.drift_amount, 0.0, 1.0) {
            return Err(TapeFlutterWowError::InvalidDriftAmount);
        }
        if !in_range(self.scrape_amount, 0.0, 1.0) {
            return Err(TapeFlutterWowError::InvalidScrapeAmount);
        }
        if !in_range(self.stereo_phase_offset, 0.0, MAX_STEREO_PHASE_OFFSET) {
            return Err(TapeFlutterWowError::InvalidStereoPhaseOffset);
        }
        if !in_range(self.stereo_spread, 0.0, 1.0) {
            return Err(TapeFlutterWowError::InvalidStereoSpread);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(TapeFlutterWowError::InvalidMix);
        }
        if !in_range(self.smoothing_ms, 0.0, MAX_SMOOTHING_MS) {
            return Err(TapeFlutterWowError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct TapeFlutterWowTelemetry {
    pub wow_offset_ms_l: f32,
    pub wow_offset_ms_r: f32,
    pub flutter_offset_ms_l: f32,
    pub flutter_offset_ms_r: f32,
    pub total_delay_ms_l: f32,
    pub total_delay_ms_r: f32,
    pub pitch_deviation_cents_l: f32,
    pub pitch_deviation_cents_r: f32,
    pub peak_output_abs: f32,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug)]
struct ParameterSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParameterSmoother {
    fn new(initial: f32, sample_rate_hz: f32, smoothing_ms: f32) -> Self {
        let mut s = Self {
            current: sanitize_f32(initial),
            target: sanitize_f32(initial),
            coeff: 1.0,
        };
        s.update_timing(sample_rate_hz, smoothing_ms);
        s
    }

    fn update_timing(&mut self, sample_rate_hz: f32, smoothing_ms: f32) {
        if smoothing_ms <= 0.0 {
            self.coeff = 1.0;
            return;
        }
        let tau_samples = (sample_rate_hz as f64) * (smoothing_ms as f64) * 0.001;
        if tau_samples <= 1.0 {
            self.coeff = 1.0;
            return;
        }
        let raw = 1.0 - exp_neg_unit(1.0 / tau_samples);
        self.coeff = clamp_f64(raw, 0.0, 1.0) as f32;
    }

    fn set_target(&mut self, target: f32) {
        self.target = sanitize_f32(target);
    }

    fn snap(&mut self, value: f32) {
        let clean = sanitize_f32(value);
        self.current = clean;
        self.target = clean;
    }

    fn tick(&mut self) -> f32 {
        let delta = self.target - self.current;
        self.current += delta * self.coeff;
        self.current = sanitize_f32(self.current);
        self.current
    }
}

#[derive(Clone, Copy, Debug)]
struct DeterministicNoise {
    state: u64,
}

impl DeterministicNoise {
    fn new(seed: u64) -> Self {
        let non_zero = if seed == 0 { DEFAULT_SEED } else { seed };
        Self { state: non_zero }
    }

    fn next_u64(&mut self) -> u64 {
        let mut z = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.state = z;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_bipolar(&mut self) -> f64 {
        let mantissa = self.next_u64() >> 11;
        (mantissa as f64) * INV_U64_MANTISSA * 2.0 - 1.0
    }
}

#[derive(Clone, Debug)]
struct DelayLine {
    buffer: [f32; DELAY_LEN],
    write_pos: usize,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_LEN],
            write_pos: 0,
        }
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sanitize_f32(sample);
    }

    fn advance(&mut self) {
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    fn read_linear(&self, delay_samples: f64) -> f32 {
        let max_d = (DELAY_LEN - 4) as f64;
        let d = clamp_f64(delay_samples, 0.0, max_d);
        let d_int = d as usize;
        let frac = (d - d_int as f64) as f32;
        let idx0 = self.write_pos.wrapping_sub(d_int) & DELAY_MASK;
        let idx1 = idx0.wrapping_sub(1) & DELAY_MASK;
        let s0 = self.buffer[idx0];
        let s1 = self.buffer[idx1];
        sanitize_f32(s0 + (s1 - s0) * frac)
    }

    fn read_cubic_hermite(&self, delay_samples: f64) -> f32 {
        let max_d = (DELAY_LEN - 4) as f64;
        let d = clamp_f64(delay_samples, 1.0, max_d);
        let d_int = d as usize;
        let t = (d - d_int as f64) as f32;
        let idx1 = self.write_pos.wrapping_sub(d_int) & DELAY_MASK;
        let idx0 = (idx1 + 1) & DELAY_MASK;
        let idx2 = idx1.wrapping_sub(1) & DELAY_MASK;
        let idx3 = idx1.wrapping_sub(2) & DELAY_MASK;

        let y0 = self.buffer[idx0];
        let y1 = self.buffer[idx1];
        let y2 = self.buffer[idx2];
        let y3 = self.buffer[idx3];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        sanitize_f32(((c3 * t + c2) * t + c1) * t + c0)
    }
}

#[derive(Clone, Debug)]
pub struct TapeFlutterWowProcessor {
    sample_rate_hz: f32,
    config: TapeFlutterWowConfig,
    delay_l: DelayLine,
    delay_r: DelayLine,
    wow_phase: f64,
    flutter_phase: f64,
    drift_l: f64,
    drift_r: f64,
    scrape_l: f64,
    scrape_r: f64,
    drift_coeff: f64,
    scrape_coeff: f64,
    noise_l: DeterministicNoise,
    noise_r: DeterministicNoise,
    wow_depth_s: ParameterSmoother,
    flutter_depth_s: ParameterSmoother,
    drift_s: ParameterSmoother,
    scrape_s: ParameterSmoother,
    mix_s: ParameterSmoother,
    base_delay_s: ParameterSmoother,
    prev_delay_samples_l: f64,
    prev_delay_samples_r: f64,
    telemetry: TapeFlutterWowTelemetry,
}

impl TapeFlutterWowProcessor {
    pub fn new(
        sample_rate_hz: f32,
        config: TapeFlutterWowConfig,
    ) -> Result<Self, TapeFlutterWowError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;

        let base_delay = config.speed_profile.base_delay_ms();
        let mut proc = Self {
            sample_rate_hz,
            config,
            delay_l: DelayLine::new(),
            delay_r: DelayLine::new(),
            wow_phase: 0.0,
            flutter_phase: 0.0,
            drift_l: 0.0,
            drift_r: 0.0,
            scrape_l: 0.0,
            scrape_r: 0.0,
            drift_coeff: 0.0,
            scrape_coeff: 0.0,
            noise_l: DeterministicNoise::new(DEFAULT_SEED),
            noise_r: DeterministicNoise::new(DEFAULT_SEED ^ 0xA5A5_5A5A_1234_5678),
            wow_depth_s: ParameterSmoother::new(
                config.wow_depth,
                sample_rate_hz,
                config.smoothing_ms,
            ),
            flutter_depth_s: ParameterSmoother::new(
                config.flutter_depth,
                sample_rate_hz,
                config.smoothing_ms,
            ),
            drift_s: ParameterSmoother::new(
                config.drift_amount,
                sample_rate_hz,
                config.smoothing_ms,
            ),
            scrape_s: ParameterSmoother::new(
                config.scrape_amount,
                sample_rate_hz,
                config.smoothing_ms,
            ),
            mix_s: ParameterSmoother::new(config.mix, sample_rate_hz, config.smoothing_ms),
            base_delay_s: ParameterSmoother::new(base_delay, sample_rate_hz, config.smoothing_ms),
            prev_delay_samples_l: ms_to_samples(base_delay, sample_rate_hz),
            prev_delay_samples_r: ms_to_samples(base_delay, sample_rate_hz),
            telemetry: TapeFlutterWowTelemetry::default(),
        };
        proc.recompute_filter_coeffs();
        Ok(proc)
    }

    pub fn default_stereo(sample_rate_hz: f32) -> Result<Self, TapeFlutterWowError> {
        Self::new(sample_rate_hz, TapeFlutterWowConfig::default())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), TapeFlutterWowError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        let sm = self.config.smoothing_ms;
        self.wow_depth_s.update_timing(sample_rate_hz, sm);
        self.flutter_depth_s.update_timing(sample_rate_hz, sm);
        self.drift_s.update_timing(sample_rate_hz, sm);
        self.scrape_s.update_timing(sample_rate_hz, sm);
        self.mix_s.update_timing(sample_rate_hz, sm);
        self.base_delay_s.update_timing(sample_rate_hz, sm);
        self.recompute_filter_coeffs();
        self.reset();
        Ok(())
    }

    pub fn set_config(&mut self, config: TapeFlutterWowConfig) -> Result<(), TapeFlutterWowError> {
        config.validate()?;
        self.config = config;
        let sr = self.sample_rate_hz;
        let sm = config.smoothing_ms;
        self.wow_depth_s.update_timing(sr, sm);
        self.flutter_depth_s.update_timing(sr, sm);
        self.drift_s.update_timing(sr, sm);
        self.scrape_s.update_timing(sr, sm);
        self.mix_s.update_timing(sr, sm);
        self.base_delay_s.update_timing(sr, sm);
        self.wow_depth_s.set_target(config.wow_depth);
        self.flutter_depth_s.set_target(config.flutter_depth);
        self.drift_s.set_target(config.drift_amount);
        self.scrape_s.set_target(config.scrape_amount);
        self.mix_s.set_target(config.mix);
        self.base_delay_s
            .set_target(config.speed_profile.base_delay_ms());
        Ok(())
    }

    pub fn config(&self) -> TapeFlutterWowConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn latency_samples(&self) -> f32 {
        let base_ms = self.config.speed_profile.base_delay_ms();
        ms_to_samples(base_ms, self.sample_rate_hz) as f32
    }

    pub fn seed(&mut self, seed: u64) {
        self.noise_l = DeterministicNoise::new(seed);
        self.noise_r = DeterministicNoise::new(seed ^ 0xA5A5_5A5A_1234_5678);
    }

    pub fn reset(&mut self) {
        self.delay_l.clear();
        self.delay_r.clear();
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.drift_l = 0.0;
        self.drift_r = 0.0;
        self.scrape_l = 0.0;
        self.scrape_r = 0.0;
        let base_ms = self.config.speed_profile.base_delay_ms();
        self.wow_depth_s.snap(self.config.wow_depth);
        self.flutter_depth_s.snap(self.config.flutter_depth);
        self.drift_s.snap(self.config.drift_amount);
        self.scrape_s.snap(self.config.scrape_amount);
        self.mix_s.snap(self.config.mix);
        self.base_delay_s.snap(base_ms);
        let init_samples = ms_to_samples(base_ms, self.sample_rate_hz);
        self.prev_delay_samples_l = init_samples;
        self.prev_delay_samples_r = init_samples;
        self.telemetry = TapeFlutterWowTelemetry::default();
    }

    pub fn telemetry(&self) -> TapeFlutterWowTelemetry {
        self.telemetry
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_f32(left);
        let in_r = sanitize_f32(right);

        self.delay_l.write(in_l);
        self.delay_r.write(in_r);

        let wow_depth = self.wow_depth_s.tick() as f64;
        let flutter_depth = self.flutter_depth_s.tick() as f64;
        let drift_amt = self.drift_s.tick() as f64;
        let scrape_amt = self.scrape_s.tick() as f64;
        let mix = self.mix_s.tick();
        let base_ms = self.base_delay_s.tick() as f64;

        let wow_scale = self.config.speed_profile.wow_scale() as f64;
        let flutter_scale = self.config.speed_profile.flutter_scale() as f64;
        let spread = self.config.stereo_spread as f64;
        let phase_off = self.config.stereo_phase_offset as f64;

        let wow_l_wave = sin_tau(self.wow_phase);
        let wow_r_wave = sin_tau(self.wow_phase + phase_off);
        let fl_l_wave =
            0.72 * sin_tau(self.flutter_phase) + 0.28 * sin_tau(self.flutter_phase * 1.93 + 0.17);
        let fl_r_wave = 0.72 * sin_tau(self.flutter_phase + phase_off * 1.5)
            + 0.28 * sin_tau(self.flutter_phase * 1.93 + 0.17 + phase_off * 2.0);

        let raw_dl = self.noise_l.next_bipolar();
        let raw_dr = self.noise_r.next_bipolar();
        let mixed_dr = raw_dl * (1.0 - spread) + raw_dr * spread;
        self.drift_l += (raw_dl - self.drift_l) * self.drift_coeff;
        self.drift_r += (mixed_dr - self.drift_r) * self.drift_coeff;

        let raw_sl = self.noise_l.next_bipolar();
        let raw_sr = self.noise_r.next_bipolar();
        let mixed_sr = raw_sl * (1.0 - spread) + raw_sr * spread;
        self.scrape_l += (raw_sl - self.scrape_l) * self.scrape_coeff;
        self.scrape_r += (mixed_sr - self.scrape_r) * self.scrape_coeff;

        let wow_ms_l = wow_l_wave * wow_depth * wow_scale * MAX_WOW_SWING_MS as f64;
        let wow_ms_r = wow_r_wave * wow_depth * wow_scale * MAX_WOW_SWING_MS as f64;
        let fl_ms_l = fl_l_wave * flutter_depth * flutter_scale * MAX_FLUTTER_SWING_MS as f64;
        let fl_ms_r = fl_r_wave * flutter_depth * flutter_scale * MAX_FLUTTER_SWING_MS as f64;
        let drift_ms_l = self.drift_l * drift_amt * MAX_DRIFT_SWING_MS as f64 * 4.0;
        let drift_ms_r = self.drift_r * drift_amt * MAX_DRIFT_SWING_MS as f64 * 4.0;
        let scrape_ms_l = self.scrape_l * scrape_amt * MAX_SCRAPE_SWING_MS as f64 * 3.0;
        let scrape_ms_r = self.scrape_r * scrape_amt * MAX_SCRAPE_SWING_MS as f64 * 3.0;

        let total_ms_l = clamp_f64(
            base_ms + wow_ms_l + fl_ms_l + drift_ms_l + scrape_ms_l,
            0.25,
            MAX_MOD_DELAY_MS as f64,
        );
        let total_ms_r = clamp_f64(
            base_ms + wow_ms_r + fl_ms_r + drift_ms_r + scrape_ms_r,
            0.25,
            MAX_MOD_DELAY_MS as f64,
        );

        let delay_samples_l = ms_to_samples(total_ms_l as f32, self.sample_rate_hz);
        let delay_samples_r = ms_to_samples(total_ms_r as f32, self.sample_rate_hz);

        let wet_l = match self.config.interpolation {
            InterpolationMode::Linear => self.delay_l.read_linear(delay_samples_l),
            InterpolationMode::CubicHermite => self.delay_l.read_cubic_hermite(delay_samples_l),
        };
        let wet_r = match self.config.interpolation {
            InterpolationMode::Linear => self.delay_r.read_linear(delay_samples_r),
            InterpolationMode::CubicHermite => self.delay_r.read_cubic_hermite(delay_samples_r),
        };

        let out_l = sanitize_f32(in_l * (1.0 - mix) + wet_l * mix);
        let out_r = sanitize_f32(in_r * (1.0 - mix) + wet_r * mix);

        let slope_l = delay_samples_l - self.prev_delay_samples_l;
        let slope_r = delay_samples_r - self.prev_delay_samples_r;
        self.prev_delay_samples_l = delay_samples_l;
        self.prev_delay_samples_r = delay_samples_r;

        let cents_l = slope_to_cents(slope_l);
        let cents_r = slope_to_cents(slope_r);

        let inv_sr = 1.0 / (self.sample_rate_hz as f64);
        self.wow_phase =
            wrap_phase_unit(self.wow_phase + (self.config.wow_rate_hz as f64) * inv_sr);
        self.flutter_phase =
            wrap_phase_unit(self.flutter_phase + (self.config.flutter_rate_hz as f64) * inv_sr);

        self.delay_l.advance();
        self.delay_r.advance();

        let peak = out_l.abs().max(out_r.abs());
        if peak > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = peak;
        }
        self.telemetry.wow_offset_ms_l = wow_ms_l as f32;
        self.telemetry.wow_offset_ms_r = wow_ms_r as f32;
        self.telemetry.flutter_offset_ms_l = fl_ms_l as f32;
        self.telemetry.flutter_offset_ms_r = fl_ms_r as f32;
        self.telemetry.total_delay_ms_l = total_ms_l as f32;
        self.telemetry.total_delay_ms_r = total_ms_r as f32;
        self.telemetry.pitch_deviation_cents_l = cents_l as f32;
        self.telemetry.pitch_deviation_cents_r = cents_r as f32;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_stereo_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        let mut idx = 0;
        while idx < len {
            let (l, r) = self.process_sample(left[idx], right[idx]);
            left[idx] = l;
            right[idx] = r;
            idx += 1;
        }
    }

    pub fn process_mono_sample(&mut self, sample: f32) -> f32 {
        let (l, _) = self.process_sample(sample, sample);
        l
    }

    pub fn process_mono_block(&mut self, samples: &mut [f32]) {
        let mut idx = 0;
        while idx < samples.len() {
            samples[idx] = self.process_mono_sample(samples[idx]);
            idx += 1;
        }
    }

    fn recompute_filter_coeffs(&mut self) {
        let sr = self.sample_rate_hz as f64;
        self.drift_coeff = clamp_f64(1.0 - exp_neg_unit(TAU_F64 * 0.4 / sr), 0.0, 1.0);
        self.scrape_coeff = clamp_f64(1.0 - exp_neg_unit(TAU_F64 * 18.0 / sr), 0.0, 1.0);
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), TapeFlutterWowError> {
    if !in_range(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
        return Err(TapeFlutterWowError::InvalidSampleRate);
    }
    Ok(())
}

fn in_range(value: f32, min_val: f32, max_val: f32) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if !value.is_finite() {
        return min_val;
    }
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn ms_to_samples(ms: f32, sample_rate_hz: f32) -> f64 {
    (ms as f64) * 0.001 * (sample_rate_hz as f64)
}

fn wrap_phase_unit(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let frac = phase - floor_f64(phase);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

fn floor_f64(value: f64) -> f64 {
    let truncated = value as i64;
    let t_f64 = truncated as f64;
    if t_f64 > value { t_f64 - 1.0 } else { t_f64 }
}

fn sin_tau(phase_unit: f64) -> f64 {
    let p = wrap_phase_unit(phase_unit);
    let (sign, q) = if p < 0.25 {
        (1.0, p)
    } else if p < 0.5 {
        (1.0, 0.5 - p)
    } else if p < 0.75 {
        (-1.0, p - 0.5)
    } else {
        (-1.0, 1.0 - p)
    };
    let x = q * TAU_F64;
    let x2 = x * x;
    let poly = 1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 + x2 * (-1.0 / 39_916_800.0)))));
    sign * x * poly
}

fn exp_neg_unit(x: f64) -> f64 {
    let clamped = clamp_f64(x, 0.0, 10.0);
    if clamped == 0.0 {
        return 1.0;
    }
    let mut reduced = clamped;
    let mut squarings = 0usize;
    while reduced > 0.25 && squarings < 8 {
        reduced *= 0.5;
        squarings += 1;
    }
    let y = -reduced;
    let mut res = 1.0
        + y * (1.0
            + y * (0.5
                + y * (1.0 / 6.0
                    + y * (1.0 / 24.0
                        + y * (1.0 / 120.0 + y * (1.0 / 720.0 + y * (1.0 / 5_040.0)))))));
    let mut step = 0usize;
    while step < squarings {
        res *= res;
        step += 1;
    }
    clamp_f64(res, 0.0, 1.0)
}

fn slope_to_cents(delay_slope_samples: f64) -> f64 {
    let ratio_delta = clamp_f64(-delay_slope_samples, -0.5, 0.5);
    let ln_approx = ratio_delta - 0.5 * ratio_delta * ratio_delta
        + (ratio_delta * ratio_delta * ratio_delta) / 3.0;
    let cents = ln_approx * CENTS_PER_OCTAVE_LN2;
    clamp_f64(cents, -1_200.0, 1_200.0)
}
