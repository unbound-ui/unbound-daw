#![cfg_attr(not(test), no_std)]

use core::f32::consts::PI;
use core::fmt::{self, Display, Formatter};

#[cfg(test)]
mod tests;

const DELAY_BUFFER_LEN: usize = 4096;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_LEN - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_WOW_RATE_HZ: f32 = 0.2;
const MAX_WOW_RATE_HZ: f32 = 4.0;
const MIN_FLUTTER_RATE_HZ: f32 = 5.0;
const MAX_FLUTTER_RATE_HZ: f32 = 30.0;
const MIN_DRIFT_RATE_HZ: f32 = 0.02;
const MAX_DRIFT_RATE_HZ: f32 = 2.0;
const MIN_DELAY_SLEW_SAMPLES: f32 = 0.0005;
const MAX_DELAY_SLEW_SAMPLES: f32 = 0.25;
const MIN_AUDIO_SLEW_PER_SAMPLE: f32 = 0.05;
const MAX_AUDIO_SLEW_PER_SAMPLE: f32 = 4.0;
const MIN_GUARD_SAMPLES: f32 = 4.0;
const MAX_GUARD_MARGIN_SAMPLES: f32 = 8.0;
const FLUTTER_SECONDARY_RATIO: f32 = 1.618_034;
const WOW_HARMONIC_WEIGHT: f32 = 0.28;
const WOW_HARMONIC_PHASE_OFFSET: f32 = 0.11;
const LN_2: f32 = 0.693_147_2;
const INV_LN_2: f32 = 1.442_695;
const LN_10: f32 = 2.302_585_1;
const HALF_PI: f32 = PI * 0.5;
const TWO_PI: f32 = PI * 2.0;

const SMOOTHER_COUNT: usize = 15;
const SM_BASE_DELAY_MS: usize = 0;
const SM_WOW_RATE_HZ: usize = 1;
const SM_WOW_DEPTH_MS: usize = 2;
const SM_WOW_ASYM: usize = 3;
const SM_FLUTTER_RATE_HZ: usize = 4;
const SM_FLUTTER_DEPTH_MS: usize = 5;
const SM_FLUTTER_HARM: usize = 6;
const SM_DRIFT_RATE_HZ: usize = 7;
const SM_DRIFT_DEPTH_MS: usize = 8;
const SM_PHASE_DEG: usize = 9;
const SM_AZIMUTH_US: usize = 10;
const SM_CORRELATION: usize = 11;
const SM_WET_MIX: usize = 12;
const SM_OUTPUT_GAIN: usize = 13;
const SM_ACTIVE_MIX: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeWowFlutterError {
    InvalidSampleRate,
    InvalidBaseDelay,
    InvalidWowRate,
    InvalidWowDepth,
    InvalidWowAsymmetry,
    InvalidFlutterRate,
    InvalidFlutterDepth,
    InvalidFlutterHarmonicMix,
    InvalidDriftRate,
    InvalidDriftDepth,
    InvalidStereoPhaseOffset,
    InvalidAzimuthOffset,
    InvalidStereoCorrelation,
    InvalidSmoothingTime,
    InvalidDelaySlewLimit,
    InvalidAudioSlewLimit,
    InvalidWetMix,
    InvalidOutputGain,
    DelayExceedsBufferCapacity,
    BufferLengthMismatch,
    NonFiniteParameter,
}

impl TapeWowFlutterError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（需在 8000 至 192000 赫兹之间）",
            Self::InvalidBaseDelay => "基础延迟时间超出允许范围（需在 2 至 12 毫秒之间）",
            Self::InvalidWowRate => "晃动频率超出允许范围（需在 0.2 至 4.0 赫兹之间）",
            Self::InvalidWowDepth => "晃动深度超出允许范围（需在 0 至 8 毫秒之间）",
            Self::InvalidWowAsymmetry => "晃动偏心度超出允许范围（需在 -1.0 至 1.0 之间）",
            Self::InvalidFlutterRate => "抖晃频率超出允许范围（需在 5.0 至 30.0 赫兹之间）",
            Self::InvalidFlutterDepth => "抖晃深度超出允许范围（需在 0 至 2.5 毫秒之间）",
            Self::InvalidFlutterHarmonicMix => "抖晃谐波混合比超出允许范围（需在 0.0 至 1.0 之间）",
            Self::InvalidDriftRate => "主轴漂移速率超出允许范围（需在 0.02 至 2.0 赫兹之间）",
            Self::InvalidDriftDepth => "主轴漂移深度超出允许范围（需在 0 至 6 毫秒之间）",
            Self::InvalidStereoPhaseOffset => {
                "立体声相位偏移超出允许范围（需在 -180 至 180 度之间）"
            }
            Self::InvalidAzimuthOffset => "磁头方位角偏移超出允许范围（需在 -250 至 250 微秒之间）",
            Self::InvalidStereoCorrelation => {
                "立体声漂移相关性超出允许范围（需在 0.0 至 1.0 之间）"
            }
            Self::InvalidSmoothingTime => "参数平滑时间超出允许范围（需在 0.5 至 500 毫秒之间）",
            Self::InvalidDelaySlewLimit => {
                "延迟斜率限幅超出允许范围（需在 0.0005 至 0.25 采样每帧之间）"
            }
            Self::InvalidAudioSlewLimit => {
                "音频瞬态斜率限幅超出允许范围（需在 0.05 至 4.0 每帧之间）"
            }
            Self::InvalidWetMix => "干湿混合比超出允许范围（需在 0.0 至 1.0 之间）",
            Self::InvalidOutputGain => "输出增益超出允许范围（需在 -24 至 12 分贝之间）",
            Self::DelayExceedsBufferCapacity => "总延迟与调制峰值超出固定环形缓冲容量上限",
            Self::BufferLengthMismatch => "输入与输出声道切片长度不一致",
            Self::NonFiniteParameter => "配置参数包含非有限浮点数（无效数值或无穷大）",
        }
    }
}

impl Display for TapeWowFlutterError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    CubicHermite,
    CubicLagrange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeSpeedProfile {
    Mastering30Ips,
    Studio15Ips,
    AgedReel75Ips,
    Cassette1875Ips,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WowModulatorConfig {
    pub rate_hz: f32,
    pub depth_ms: f32,
    pub asymmetry: f32,
}

impl Default for WowModulatorConfig {
    fn default() -> Self {
        Self {
            rate_hz: 0.85,
            depth_ms: 0.65,
            asymmetry: 0.2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlutterModulatorConfig {
    pub rate_hz: f32,
    pub depth_ms: f32,
    pub harmonic_mix: f32,
}

impl Default for FlutterModulatorConfig {
    fn default() -> Self {
        Self {
            rate_hz: 11.5,
            depth_ms: 0.14,
            harmonic_mix: 0.35,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapstanDriftConfig {
    pub rate_hz: f32,
    pub depth_ms: f32,
    pub seed: u64,
}

impl Default for CapstanDriftConfig {
    fn default() -> Self {
        Self {
            rate_hz: 0.18,
            depth_ms: 0.35,
            seed: 0x5441_5045_574F_5731,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoOffsetConfig {
    pub phase_offset_deg: f32,
    pub azimuth_offset_us: f32,
    pub drift_correlation: f32,
}

impl Default for StereoOffsetConfig {
    fn default() -> Self {
        Self {
            phase_offset_deg: 18.0,
            azimuth_offset_us: 22.0,
            drift_correlation: 0.78,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeWowFlutterConfig {
    pub sample_rate_hz: f32,
    pub base_delay_ms: f32,
    pub wow: WowModulatorConfig,
    pub flutter: FlutterModulatorConfig,
    pub capstan_drift: CapstanDriftConfig,
    pub stereo: StereoOffsetConfig,
    pub interpolation: InterpolationMode,
    pub smoothing_ms: f32,
    pub delay_slew_limit: f32,
    pub audio_slew_limit: f32,
    pub audio_slew_enabled: bool,
    pub wet_mix: f32,
    pub output_gain_db: f32,
    pub bypass: bool,
}

impl Default for TapeWowFlutterConfig {
    fn default() -> Self {
        Self::from_profile(TapeSpeedProfile::Studio15Ips, 48_000.0)
    }
}

impl TapeWowFlutterConfig {
    pub fn from_profile(profile: TapeSpeedProfile, sample_rate_hz: f32) -> Self {
        let (p, seed, interpolation) = match profile {
            TapeSpeedProfile::Mastering30Ips => (
                [
                    4.0, 0.55, 0.18, 0.08, 16.0, 0.05, 0.25, 0.12, 0.12, 8.0, 8.0, 0.9, 20.0, 0.04,
                    1.5,
                ],
                0x3049_5053_4D41_5354,
                InterpolationMode::CubicHermite,
            ),
            TapeSpeedProfile::Studio15Ips => (
                [
                    5.0, 0.85, 0.65, 0.2, 11.5, 0.14, 0.35, 0.18, 0.35, 18.0, 22.0, 0.78, 25.0,
                    0.05, 1.25,
                ],
                0x5441_5045_574F_5731,
                InterpolationMode::CubicHermite,
            ),
            TapeSpeedProfile::AgedReel75Ips => (
                [
                    7.5, 1.25, 1.9, 0.45, 9.2, 0.38, 0.5, 0.28, 0.95, 32.0, 55.0, 0.62, 30.0, 0.07,
                    1.1,
                ],
                0x5245_454C_3735_4950,
                InterpolationMode::CubicLagrange,
            ),
            TapeSpeedProfile::Cassette1875Ips => (
                [
                    8.5, 1.85, 2.8, 0.6, 14.5, 0.65, 0.65, 0.42, 1.4, 48.0, 95.0, 0.45, 35.0, 0.09,
                    1.0,
                ],
                0x4341_5353_4554_5445,
                InterpolationMode::CubicLagrange,
            ),
        };
        Self {
            sample_rate_hz,
            base_delay_ms: p[0],
            wow: WowModulatorConfig {
                rate_hz: p[1],
                depth_ms: p[2],
                asymmetry: p[3],
            },
            flutter: FlutterModulatorConfig {
                rate_hz: p[4],
                depth_ms: p[5],
                harmonic_mix: p[6],
            },
            capstan_drift: CapstanDriftConfig {
                rate_hz: p[7],
                depth_ms: p[8],
                seed,
            },
            stereo: StereoOffsetConfig {
                phase_offset_deg: p[9],
                azimuth_offset_us: p[10],
                drift_correlation: p[11],
            },
            interpolation,
            smoothing_ms: p[12],
            delay_slew_limit: p[13],
            audio_slew_limit: p[14],
            audio_slew_enabled: true,
            wet_mix: 1.0,
            output_gain_db: 0.0,
            bypass: false,
        }
    }

    pub fn max_delay_capacity_ms(sample_rate_hz: f32) -> f32 {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return 0.0;
        }
        (((DELAY_BUFFER_LEN as f32) - MAX_GUARD_MARGIN_SAMPLES) / sample_rate_hz) * 1000.0
    }

    pub fn validate(&self) -> Result<(), TapeWowFlutterError> {
        use TapeWowFlutterError as E;
        let checks = [
            (
                self.sample_rate_hz,
                MIN_SAMPLE_RATE_HZ,
                MAX_SAMPLE_RATE_HZ,
                E::InvalidSampleRate,
            ),
            (self.base_delay_ms, 2.0, 12.0, E::InvalidBaseDelay),
            (
                self.wow.rate_hz,
                MIN_WOW_RATE_HZ,
                MAX_WOW_RATE_HZ,
                E::InvalidWowRate,
            ),
            (self.wow.depth_ms, 0.0, 8.0, E::InvalidWowDepth),
            (self.wow.asymmetry, -1.0, 1.0, E::InvalidWowAsymmetry),
            (
                self.flutter.rate_hz,
                MIN_FLUTTER_RATE_HZ,
                MAX_FLUTTER_RATE_HZ,
                E::InvalidFlutterRate,
            ),
            (self.flutter.depth_ms, 0.0, 2.5, E::InvalidFlutterDepth),
            (
                self.flutter.harmonic_mix,
                0.0,
                1.0,
                E::InvalidFlutterHarmonicMix,
            ),
            (
                self.capstan_drift.rate_hz,
                MIN_DRIFT_RATE_HZ,
                MAX_DRIFT_RATE_HZ,
                E::InvalidDriftRate,
            ),
            (self.capstan_drift.depth_ms, 0.0, 6.0, E::InvalidDriftDepth),
            (
                self.stereo.phase_offset_deg,
                -180.0,
                180.0,
                E::InvalidStereoPhaseOffset,
            ),
            (
                self.stereo.azimuth_offset_us,
                -250.0,
                250.0,
                E::InvalidAzimuthOffset,
            ),
            (
                self.stereo.drift_correlation,
                0.0,
                1.0,
                E::InvalidStereoCorrelation,
            ),
            (self.smoothing_ms, 0.5, 500.0, E::InvalidSmoothingTime),
            (
                self.delay_slew_limit,
                MIN_DELAY_SLEW_SAMPLES,
                MAX_DELAY_SLEW_SAMPLES,
                E::InvalidDelaySlewLimit,
            ),
            (
                self.audio_slew_limit,
                MIN_AUDIO_SLEW_PER_SAMPLE,
                MAX_AUDIO_SLEW_PER_SAMPLE,
                E::InvalidAudioSlewLimit,
            ),
            (self.wet_mix, 0.0, 1.0, E::InvalidWetMix),
            (self.output_gain_db, -24.0, 12.0, E::InvalidOutputGain),
        ];
        let mut idx = 0;
        while idx < checks.len() {
            let (v, lo, hi, err) = checks[idx];
            check_range(v, lo, hi, err)?;
            idx += 1;
        }
        let peak_delay_ms = self.base_delay_ms
            + self.wow.depth_ms
            + self.flutter.depth_ms
            + self.capstan_drift.depth_ms
            + abs_f32(self.stereo.azimuth_offset_us) * 0.001;
        if peak_delay_ms > Self::max_delay_capacity_ms(self.sample_rate_hz) {
            return Err(E::DelayExceedsBufferCapacity);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModulationSnapshot {
    pub wow_left_ms: f32,
    pub wow_right_ms: f32,
    pub flutter_left_ms: f32,
    pub flutter_right_ms: f32,
    pub drift_left_ms: f32,
    pub drift_right_ms: f32,
    pub total_delay_left_samples: f32,
    pub total_delay_right_samples: f32,
    pub pitch_deviation_left_cents: f32,
    pub pitch_deviation_right_cents: f32,
    pub effective_speed_left: f32,
    pub effective_speed_right: f32,
    pub delay_slew_clamped_samples: u64,
    pub audio_slew_clamped_samples: u64,
    pub non_finite_sanitized_samples: u64,
    pub peak_output_linear: f32,
    pub processed_frames: u64,
}

impl Default for ModulationSnapshot {
    fn default() -> Self {
        Self {
            wow_left_ms: 0.0,
            wow_right_ms: 0.0,
            flutter_left_ms: 0.0,
            flutter_right_ms: 0.0,
            drift_left_ms: 0.0,
            drift_right_ms: 0.0,
            total_delay_left_samples: 0.0,
            total_delay_right_samples: 0.0,
            pitch_deviation_left_cents: 0.0,
            pitch_deviation_right_cents: 0.0,
            effective_speed_left: 1.0,
            effective_speed_right: 1.0,
            delay_slew_clamped_samples: 0,
            audio_slew_clamped_samples: 0,
            non_finite_sanitized_samples: 0,
            peak_output_linear: 0.0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f32,
    target: f32,
    alpha: f32,
}

impl OnePoleSmoother {
    fn new(initial: f32, alpha: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            alpha,
        }
    }

    fn set_alpha(&mut self, alpha: f32) {
        self.alpha = alpha;
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn next_value(&mut self) -> f32 {
        self.current += (self.target - self.current) * self.alpha;
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct DeterministicPrng {
    state: u64,
    initial_seed: u64,
}

impl DeterministicPrng {
    fn new(seed: u64) -> Self {
        let safe = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self {
            state: safe,
            initial_seed: safe,
        }
    }

    fn reseed(&mut self, seed: u64) {
        let safe = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        self.initial_seed = safe;
        self.state = safe;
    }

    fn reset(&mut self) {
        self.state = self.initial_seed;
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_bipolar_f32(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) * (1.0 / 8_388_608.0) - 1.0
    }
}

#[derive(Debug, Clone, Copy)]
struct CapstanDriftEngine {
    prng_shared: DeterministicPrng,
    prng_ch: [DeterministicPrng; 2],
    stage1: [f32; 2],
    stage2: [f32; 2],
}

impl CapstanDriftEngine {
    fn new(seed: u64) -> Self {
        Self {
            prng_shared: DeterministicPrng::new(seed),
            prng_ch: [
                DeterministicPrng::new(seed ^ 0xA5A5_5A5A_3C3C_C3C3),
                DeterministicPrng::new(seed ^ 0x5A5A_A5A5_C3C3_3C3C),
            ],
            stage1: [0.0; 2],
            stage2: [0.0; 2],
        }
    }

    fn reseed(&mut self, seed: u64) {
        self.prng_shared.reseed(seed);
        self.prng_ch[0].reseed(seed ^ 0xA5A5_5A5A_3C3C_C3C3);
        self.prng_ch[1].reseed(seed ^ 0x5A5A_A5A5_C3C3_3C3C);
    }

    fn reset(&mut self) {
        self.prng_shared.reset();
        self.prng_ch[0].reset();
        self.prng_ch[1].reset();
        self.stage1 = [0.0; 2];
        self.stage2 = [0.0; 2];
    }

    fn tick(&mut self, rate_hz: f32, correlation: f32, sample_rate_hz: f32) -> [f32; 2] {
        let corr = correlation.clamp(0.0, 1.0);
        let indep = sqrt_f32((1.0 - corr * corr).max(0.0));
        let n_shared = self.prng_shared.next_bipolar_f32();
        let cutoff = rate_hz.clamp(MIN_DRIFT_RATE_HZ, MAX_DRIFT_RATE_HZ);
        let alpha = (TWO_PI * cutoff / sample_rate_hz).clamp(1.0e-7, 0.25);
        let gain_comp = sqrt_f32(2.0 / alpha).min(120.0);

        let mut out = [0.0; 2];
        let mut ch = 0;
        while ch < 2 {
            let white = n_shared * corr + self.prng_ch[ch].next_bipolar_f32() * indep;
            self.stage1[ch] += alpha * (white * gain_comp - self.stage1[ch]);
            self.stage2[ch] += alpha * (self.stage1[ch] - self.stage2[ch]);
            out[ch] = soft_clip_unit(self.stage2[ch] * 1.35);
            ch += 1;
        }
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct WowOscillator {
    phase: f32,
}

impl WowOscillator {
    fn new() -> Self {
        Self { phase: 0.0 }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    fn tick(
        &mut self,
        rate_hz: f32,
        asymmetry: f32,
        stereo_phase_turns: f32,
        sample_rate_hz: f32,
    ) -> [f32; 2] {
        let norm = 1.0 / (1.0 + WOW_HARMONIC_WEIGHT * abs_f32(asymmetry));
        let phases = [self.phase, wrap_phase_01(self.phase + stereo_phase_turns)];
        let mut out = [0.0; 2];
        let mut ch = 0;
        while ch < 2 {
            let p = phases[ch];
            out[ch] = (sin_turns_f32(p)
                + asymmetry
                    * WOW_HARMONIC_WEIGHT
                    * sin_turns_f32(p * 2.0 + WOW_HARMONIC_PHASE_OFFSET))
                * norm;
            ch += 1;
        }
        self.phase = wrap_phase_01(self.phase + rate_hz / sample_rate_hz);
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct FlutterOscillator {
    phase_primary: f32,
    phase_secondary: f32,
}

impl FlutterOscillator {
    fn new() -> Self {
        Self {
            phase_primary: 0.0,
            phase_secondary: 0.17,
        }
    }

    fn reset(&mut self) {
        self.phase_primary = 0.0;
        self.phase_secondary = 0.17;
    }

    fn tick(
        &mut self,
        rate_hz: f32,
        harmonic_mix: f32,
        stereo_phase_turns: f32,
        sample_rate_hz: f32,
    ) -> [f32; 2] {
        let mix = harmonic_mix.clamp(0.0, 1.0);
        let w1 = 1.0 - mix * 0.45;
        let w2 = mix * 0.45;
        let p1 = [
            self.phase_primary,
            wrap_phase_01(self.phase_primary + stereo_phase_turns),
        ];
        let p2 = [
            self.phase_secondary,
            wrap_phase_01(self.phase_secondary - stereo_phase_turns * 0.75),
        ];
        let out = [
            w1 * sin_turns_f32(p1[0]) + w2 * sin_turns_f32(p2[0]),
            w1 * sin_turns_f32(p1[1]) + w2 * sin_turns_f32(p2[1]),
        ];
        let inc = rate_hz / sample_rate_hz;
        self.phase_primary = wrap_phase_01(self.phase_primary + inc);
        self.phase_secondary = wrap_phase_01(self.phase_secondary + inc * FLUTTER_SECONDARY_RATIO);
        out
    }
}

#[derive(Debug, Clone)]
struct FixedRingDelayLine {
    buffer: [f32; DELAY_BUFFER_LEN],
    write_index: usize,
}

impl FixedRingDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_BUFFER_LEN],
            write_index: 0,
        }
    }

    fn clear(&mut self) {
        self.buffer = [0.0; DELAY_BUFFER_LEN];
        self.write_index = 0;
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_index] = sample;
        self.write_index = (self.write_index + 1) & DELAY_BUFFER_MASK;
    }

    fn read_fractional(&self, delay_samples: f32, mode: InterpolationMode) -> f32 {
        let max_delay = (DELAY_BUFFER_LEN as f32) - MAX_GUARD_MARGIN_SAMPLES;
        let clamped_delay = delay_samples.clamp(MIN_GUARD_SAMPLES, max_delay);
        let int_delay = floor_f32(clamped_delay) as usize;
        let frac = clamped_delay - (int_delay as f32);

        let latest = self.write_index.wrapping_sub(1) & DELAY_BUFFER_MASK;
        let base = latest.wrapping_sub(int_delay) & DELAY_BUFFER_MASK;
        let y_m1 = self.buffer[(base + 1) & DELAY_BUFFER_MASK];
        let y0 = self.buffer[base];
        let y1 = self.buffer[base.wrapping_sub(1) & DELAY_BUFFER_MASK];
        let y2 = self.buffer[base.wrapping_sub(2) & DELAY_BUFFER_MASK];

        match mode {
            InterpolationMode::CubicHermite => cubic_hermite_interp(y_m1, y0, y1, y2, frac),
            InterpolationMode::CubicLagrange => cubic_lagrange_interp(y_m1, y0, y1, y2, frac),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DelaySlewLimiter {
    current_delay_samples: f32,
    initialized: bool,
}

impl DelaySlewLimiter {
    fn new(initial_delay_samples: f32) -> Self {
        Self {
            current_delay_samples: initial_delay_samples,
            initialized: false,
        }
    }

    fn reset(&mut self, initial_delay_samples: f32) {
        self.current_delay_samples = initial_delay_samples;
        self.initialized = false;
    }

    fn step(&mut self, target: f32, max_slew: f32) -> (f32, f32, bool) {
        if !self.initialized {
            self.current_delay_samples = target;
            self.initialized = true;
            return (target, 0.0, false);
        }
        let raw_delta = target - self.current_delay_samples;
        let limit = max_slew.clamp(MIN_DELAY_SLEW_SAMPLES, MAX_DELAY_SLEW_SAMPLES);
        let clamped = raw_delta > limit || raw_delta < -limit;
        let delta = raw_delta.clamp(-limit, limit);
        self.current_delay_samples += delta;
        (self.current_delay_samples, delta, clamped)
    }
}

#[derive(Debug, Clone, Copy)]
struct AudioSlewLimiter {
    prev_sample: f32,
    initialized: bool,
}

impl AudioSlewLimiter {
    fn new() -> Self {
        Self {
            prev_sample: 0.0,
            initialized: false,
        }
    }

    fn reset(&mut self) {
        self.prev_sample = 0.0;
        self.initialized = false;
    }

    fn step(&mut self, sample: f32, max_slew: f32, enabled: bool) -> (f32, bool) {
        if !enabled || !self.initialized {
            self.prev_sample = sample;
            self.initialized = true;
            return (sample, false);
        }
        let diff = sample - self.prev_sample;
        let limit = max_slew.clamp(MIN_AUDIO_SLEW_PER_SAMPLE, MAX_AUDIO_SLEW_PER_SAMPLE);
        let clamped = diff > limit || diff < -limit;
        let out = self.prev_sample + diff.clamp(-limit, limit);
        self.prev_sample = out;
        (out, clamped)
    }
}

#[derive(Debug, Clone)]
pub struct TapeWowFlutterCapstanDriftDsp {
    config: TapeWowFlutterConfig,
    delay_lines: [FixedRingDelayLine; 2],
    wow_osc: WowOscillator,
    flutter_osc: FlutterOscillator,
    drift_engine: CapstanDriftEngine,
    delay_slew: [DelaySlewLimiter; 2],
    audio_slew: [AudioSlewLimiter; 2],
    smoothers: [OnePoleSmoother; SMOOTHER_COUNT],
    telemetry: ModulationSnapshot,
}

impl TapeWowFlutterCapstanDriftDsp {
    pub fn new(config: TapeWowFlutterConfig) -> Result<Self, TapeWowFlutterError> {
        config.validate()?;
        let alpha = one_pole_alpha(config.smoothing_ms * 0.001, config.sample_rate_hz);
        let base_samples = config.base_delay_ms * 0.001 * config.sample_rate_hz;
        let targets = config_targets(&config);
        let mut smoothers = [OnePoleSmoother::new(0.0, alpha); SMOOTHER_COUNT];
        let mut idx = 0;
        while idx < SMOOTHER_COUNT {
            smoothers[idx] = OnePoleSmoother::new(targets[idx], alpha);
            idx += 1;
        }
        let mut dsp = Self {
            config,
            delay_lines: [FixedRingDelayLine::new(), FixedRingDelayLine::new()],
            wow_osc: WowOscillator::new(),
            flutter_osc: FlutterOscillator::new(),
            drift_engine: CapstanDriftEngine::new(config.capstan_drift.seed),
            delay_slew: [DelaySlewLimiter::new(base_samples); 2],
            audio_slew: [AudioSlewLimiter::new(); 2],
            smoothers,
            telemetry: ModulationSnapshot::default(),
        };
        dsp.telemetry.total_delay_left_samples = base_samples;
        dsp.telemetry.total_delay_right_samples = base_samples;
        Ok(dsp)
    }

    pub fn from_profile(
        profile: TapeSpeedProfile,
        sample_rate_hz: f32,
    ) -> Result<Self, TapeWowFlutterError> {
        Self::new(TapeWowFlutterConfig::from_profile(profile, sample_rate_hz))
    }

    pub fn ring_buffer_capacity_samples() -> usize {
        DELAY_BUFFER_LEN
    }

    pub fn supported_sample_rate_range_hz() -> (f32, f32) {
        (MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    }

    pub fn supported_wow_rate_range_hz() -> (f32, f32) {
        (MIN_WOW_RATE_HZ, MAX_WOW_RATE_HZ)
    }

    pub fn supported_flutter_rate_range_hz() -> (f32, f32) {
        (MIN_FLUTTER_RATE_HZ, MAX_FLUTTER_RATE_HZ)
    }

    pub fn config(&self) -> TapeWowFlutterConfig {
        self.config
    }

    pub fn telemetry(&self) -> ModulationSnapshot {
        self.telemetry
    }

    pub fn reset_peak_meter(&mut self) {
        self.telemetry.peak_output_linear = 0.0;
    }

    pub fn set_config(&mut self, config: TapeWowFlutterConfig) -> Result<(), TapeWowFlutterError> {
        config.validate()?;
        let seed_changed = config.capstan_drift.seed != self.config.capstan_drift.seed;
        let sr_changed = abs_f32(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-3;
        self.config = config;

        let alpha = one_pole_alpha(config.smoothing_ms * 0.001, config.sample_rate_hz);
        let mut idx = 0;
        while idx < SMOOTHER_COUNT {
            self.smoothers[idx].set_alpha(alpha);
            idx += 1;
        }
        self.apply_targets_from_config();
        if seed_changed {
            self.drift_engine.reseed(config.capstan_drift.seed);
        }
        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn set_wow(&mut self, wow: WowModulatorConfig) -> Result<(), TapeWowFlutterError> {
        let mut next = self.config;
        next.wow = wow;
        self.set_config(next)
    }

    pub fn set_flutter(
        &mut self,
        flutter: FlutterModulatorConfig,
    ) -> Result<(), TapeWowFlutterError> {
        let mut next = self.config;
        next.flutter = flutter;
        self.set_config(next)
    }

    pub fn set_capstan_drift(
        &mut self,
        drift: CapstanDriftConfig,
    ) -> Result<(), TapeWowFlutterError> {
        let mut next = self.config;
        next.capstan_drift = drift;
        self.set_config(next)
    }

    pub fn set_stereo_offset(
        &mut self,
        stereo: StereoOffsetConfig,
    ) -> Result<(), TapeWowFlutterError> {
        let mut next = self.config;
        next.stereo = stereo;
        self.set_config(next)
    }

    pub fn set_interpolation_mode(&mut self, mode: InterpolationMode) {
        self.config.interpolation = mode;
    }

    pub fn set_wet_mix(&mut self, wet_mix: f32) -> Result<(), TapeWowFlutterError> {
        let mut next = self.config;
        next.wet_mix = wet_mix;
        self.set_config(next)
    }

    pub fn set_output_gain_db(&mut self, gain_db: f32) -> Result<(), TapeWowFlutterError> {
        let mut next = self.config;
        next.output_gain_db = gain_db;
        self.set_config(next)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        self.smoothers[SM_ACTIVE_MIX].set_target(if bypass { 0.0 } else { 1.0 });
    }

    pub fn reseed(&mut self, seed: u64) {
        self.config.capstan_drift.seed = seed;
        self.drift_engine.reseed(seed);
    }

    pub fn snap_smoothers(&mut self) {
        let mut idx = 0;
        while idx < SMOOTHER_COUNT {
            self.smoothers[idx].snap();
            idx += 1;
        }
    }

    pub fn reset(&mut self) {
        let base_samples = self.config.base_delay_ms * 0.001 * self.config.sample_rate_hz;
        let mut ch = 0;
        while ch < 2 {
            self.delay_lines[ch].clear();
            self.delay_slew[ch].reset(base_samples);
            self.audio_slew[ch].reset();
            ch += 1;
        }
        self.wow_osc.reset();
        self.flutter_osc.reset();
        self.drift_engine.reset();
        self.apply_targets_from_config();
        self.snap_smoothers();
        self.telemetry = ModulationSnapshot::default();
        self.telemetry.total_delay_left_samples = base_samples;
        self.telemetry.total_delay_right_samples = base_samples;
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (in_l, san_l) = sanitize_sample(left);
        let (in_r, san_r) = sanitize_sample(right);
        self.telemetry.non_finite_sanitized_samples = self
            .telemetry
            .non_finite_sanitized_samples
            .saturating_add(san_l + san_r);

        let sr = self.config.sample_rate_hz;
        let ms_to_samples = sr * 0.001;
        let base_delay_ms = self.smoothers[SM_BASE_DELAY_MS].next_value();
        let wow_rate_hz = self.smoothers[SM_WOW_RATE_HZ].next_value();
        let wow_depth_ms = self.smoothers[SM_WOW_DEPTH_MS].next_value();
        let wow_asym = self.smoothers[SM_WOW_ASYM].next_value();
        let flutter_rate_hz = self.smoothers[SM_FLUTTER_RATE_HZ].next_value();
        let flutter_depth_ms = self.smoothers[SM_FLUTTER_DEPTH_MS].next_value();
        let flutter_harm = self.smoothers[SM_FLUTTER_HARM].next_value();
        let drift_rate_hz = self.smoothers[SM_DRIFT_RATE_HZ].next_value();
        let drift_depth_ms = self.smoothers[SM_DRIFT_DEPTH_MS].next_value();
        let phase_turns = self.smoothers[SM_PHASE_DEG].next_value() / 360.0;
        let half_azimuth_ms = self.smoothers[SM_AZIMUTH_US].next_value() * 0.0005;
        let correlation = self.smoothers[SM_CORRELATION].next_value();
        let wet_mix = self.smoothers[SM_WET_MIX].next_value();
        let output_gain = self.smoothers[SM_OUTPUT_GAIN].next_value();
        let active_mix = self.smoothers[SM_ACTIVE_MIX].next_value();

        let wow_u = self.wow_osc.tick(wow_rate_hz, wow_asym, phase_turns, sr);
        let flut_u = self
            .flutter_osc
            .tick(flutter_rate_hz, flutter_harm, phase_turns, sr);
        let drift_u = self.drift_engine.tick(drift_rate_hz, correlation, sr);

        let wow_ms = [wow_u[0] * wow_depth_ms, wow_u[1] * wow_depth_ms];
        let flut_ms = [flut_u[0] * flutter_depth_ms, flut_u[1] * flutter_depth_ms];
        let drift_ms = [drift_u[0] * drift_depth_ms, drift_u[1] * drift_depth_ms];
        let az_sign = [-1.0, 1.0];
        let inputs = [in_l, in_r];

        let max_delay_samples = (DELAY_BUFFER_LEN as f32) - MAX_GUARD_MARGIN_SAMPLES;
        let mut outputs = [0.0f32; 2];
        let mut delays = [0.0f32; 2];
        let mut speeds = [1.0f32; 2];

        let mut ch = 0;
        while ch < 2 {
            let target_ms = base_delay_ms
                + wow_ms[ch]
                + flut_ms[ch]
                + drift_ms[ch]
                + az_sign[ch] * half_azimuth_ms;
            let target_samples =
                (target_ms * ms_to_samples).clamp(MIN_GUARD_SAMPLES, max_delay_samples);
            let (delay_s, delta_s, d_clamped) =
                self.delay_slew[ch].step(target_samples, self.config.delay_slew_limit);
            if d_clamped {
                self.telemetry.delay_slew_clamped_samples =
                    self.telemetry.delay_slew_clamped_samples.saturating_add(1);
            }
            self.delay_lines[ch].write(inputs[ch]);
            let raw_wet = self.delay_lines[ch].read_fractional(delay_s, self.config.interpolation);
            let (slewed_wet, a_clamped) = self.audio_slew[ch].step(
                raw_wet,
                self.config.audio_slew_limit,
                self.config.audio_slew_enabled,
            );
            if a_clamped {
                self.telemetry.audio_slew_clamped_samples =
                    self.telemetry.audio_slew_clamped_samples.saturating_add(1);
            }
            let processed = (inputs[ch] * (1.0 - wet_mix) + slewed_wet * wet_mix) * output_gain;
            outputs[ch] = inputs[ch] * (1.0 - active_mix) + processed * active_mix;
            delays[ch] = delay_s;
            speeds[ch] = (1.0 - delta_s).clamp(0.25, 4.0);
            ch += 1;
        }

        let frame_peak = abs_f32(outputs[0]).max(abs_f32(outputs[1]));
        if frame_peak > self.telemetry.peak_output_linear {
            self.telemetry.peak_output_linear = frame_peak;
        }

        self.telemetry.wow_left_ms = wow_ms[0];
        self.telemetry.wow_right_ms = wow_ms[1];
        self.telemetry.flutter_left_ms = flut_ms[0];
        self.telemetry.flutter_right_ms = flut_ms[1];
        self.telemetry.drift_left_ms = drift_ms[0];
        self.telemetry.drift_right_ms = drift_ms[1];
        self.telemetry.total_delay_left_samples = delays[0];
        self.telemetry.total_delay_right_samples = delays[1];
        self.telemetry.effective_speed_left = speeds[0];
        self.telemetry.effective_speed_right = speeds[1];
        self.telemetry.pitch_deviation_left_cents = speed_ratio_to_cents(speeds[0]);
        self.telemetry.pitch_deviation_right_cents = speed_ratio_to_cents(speeds[1]);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (outputs[0], outputs[1])
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TapeWowFlutterError> {
        if left.len() != right.len() {
            return Err(TapeWowFlutterError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_stereo_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), TapeWowFlutterError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(TapeWowFlutterError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (l, r) = self.process_stereo_sample(in_left[idx], in_right[idx]);
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, samples: &mut [f32]) {
        let mut idx = 0;
        while idx < samples.len() {
            let s = samples[idx];
            let (out_l, out_r) = self.process_stereo_sample(s, s);
            samples[idx] = 0.5 * (out_l + out_r);
            idx += 1;
        }
    }

    fn apply_targets_from_config(&mut self) {
        let targets = config_targets(&self.config);
        let mut idx = 0;
        while idx < SMOOTHER_COUNT {
            self.smoothers[idx].set_target(targets[idx]);
            idx += 1;
        }
    }
}

fn sanitize_sample(sample: f32) -> (f32, u64) {
    if sample.is_finite() {
        (sample, 0)
    } else {
        (0.0, 1)
    }
}

fn config_targets(config: &TapeWowFlutterConfig) -> [f32; SMOOTHER_COUNT] {
    [
        config.base_delay_ms,
        config.wow.rate_hz,
        config.wow.depth_ms,
        config.wow.asymmetry,
        config.flutter.rate_hz,
        config.flutter.depth_ms,
        config.flutter.harmonic_mix,
        config.capstan_drift.rate_hz,
        config.capstan_drift.depth_ms,
        config.stereo.phase_offset_deg,
        config.stereo.azimuth_offset_us,
        config.stereo.drift_correlation,
        config.wet_mix,
        db_to_linear(config.output_gain_db),
        if config.bypass { 0.0 } else { 1.0 },
    ]
}

fn check_range(
    value: f32,
    min: f32,
    max: f32,
    err: TapeWowFlutterError,
) -> Result<(), TapeWowFlutterError> {
    if !value.is_finite() {
        return Err(TapeWowFlutterError::NonFiniteParameter);
    }
    if value < min || value > max {
        return Err(err);
    }
    Ok(())
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7FFF_FFFF)
}

fn floor_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let truncated = x as i64;
    let as_float = truncated as f32;
    if as_float > x {
        (truncated - 1) as f32
    } else {
        as_float
    }
}

fn wrap_phase_01(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f32(phase);
    if !(0.0..1.0).contains(&wrapped) {
        0.0
    } else {
        wrapped
    }
}

fn sin_turns_f32(turns: f32) -> f32 {
    let t = wrap_phase_01(turns);
    let (sign, reduced) = if t < 0.25 {
        (1.0, t * TWO_PI)
    } else if t < 0.5 {
        (1.0, (0.5 - t) * TWO_PI)
    } else if t < 0.75 {
        (-1.0, (t - 0.5) * TWO_PI)
    } else {
        (-1.0, (1.0 - t) * TWO_PI)
    };
    let x = reduced.clamp(-HALF_PI, HALF_PI);
    let x2 = x * x;
    let poly = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0)))));
    sign * poly
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1FC0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    0.5 * (y + x / y)
}

fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0;
    }
    if x < -80.0 {
        return 0.0;
    }
    if x > 80.0 {
        return 5.540_622_4e34;
    }
    let k = floor_f32(x * INV_LN_2 + 0.5) as i32;
    let r = x - (k as f32) * LN_2;
    let r2 = r * r;
    let exp_r = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5_040.0))))));
    let biased_exp = (k + 127).clamp(1, 254) as u32;
    exp_r * f32::from_bits(biased_exp << 23)
}

fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) as i32) - 127;
    let mantissa = f32::from_bits((bits & 0x007F_FFFF) | 0x3F80_0000);
    let (m, adj_exp) = if mantissa > 1.414_213_5 {
        (mantissa * 0.5, exp + 1)
    } else {
        (mantissa, exp)
    };
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = 2.0 * t * (1.0 + t2 * (1.0 / 3.0 + t2 * (1.0 / 5.0 + t2 * (1.0 / 7.0))));
    series + (adj_exp as f32) * LN_2
}

fn one_pole_alpha(tau_sec: f32, sample_rate_hz: f32) -> f32 {
    if tau_sec <= 1.0e-6 || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    (1.0 - exp_f32(-1.0 / (tau_sec * sample_rate_hz))).clamp(1.0e-6, 1.0)
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * (LN_10 / 20.0))
}

fn speed_ratio_to_cents(ratio: f32) -> f32 {
    ln_f32(ratio.max(1.0e-3)) * (1200.0 / LN_2)
}

fn soft_clip_unit(x: f32) -> f32 {
    let c = x.clamp(-3.0, 3.0);
    let c2 = c * c;
    c * (27.0 + c2) / (27.0 + 9.0 * c2)
}

fn cubic_hermite_interp(y_m1: f32, y0: f32, y1: f32, y2: f32, frac: f32) -> f32 {
    let c0 = y0;
    let c1 = 0.5 * (y1 - y_m1);
    let c2 = y_m1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - y_m1) + 1.5 * (y0 - y1);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

fn cubic_lagrange_interp(y_m1: f32, y0: f32, y1: f32, y2: f32, frac: f32) -> f32 {
    let xm1 = frac + 1.0;
    let x0 = frac;
    let x1 = frac - 1.0;
    let x2 = frac - 2.0;
    y_m1 * (x0 * x1 * x2) * (-1.0 / 6.0)
        + y0 * (xm1 * x1 * x2) * 0.5
        + y1 * (xm1 * x0 * x2) * (-0.5)
        + y2 * (xm1 * x0 * x1) * (1.0 / 6.0)
}
