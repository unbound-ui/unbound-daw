use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 40.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 200.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 2000.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 24.0;
const MIN_MAKEUP_DB: f32 = -24.0;
const MAX_MAKEUP_DB: f32 = 24.0;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 12.0;
const MIN_SC_HPF_HZ: f32 = 20.0;
const MAX_SC_HPF_HZ: f32 = 500.0;
const MIN_SHELF_DB: f32 = -12.0;
const MAX_SHELF_DB: f32 = 12.0;
const LOW_SHELF_HZ: f32 = 100.0;
const HIGH_SHELF_HZ: f32 = 8000.0;
const SHELF_SLOPE_Q: f32 = 0.707_106_77;
const SMOOTH_TIME_MS: f32 = 5.0;
const RMS_WINDOW_MS: f32 = 10.0;
const DENORMAL_FLOOR: f32 = 1.0e-24;
const LINEAR_FLOOR: f32 = 1.0e-9;
const FLOOR_DB: f32 = -180.0;
const LN_10_OVER_20: f32 = 0.115_129_255;
const TWENTY_OVER_LN_10: f32 = 8.685_889;
const LN_2: f32 = 0.693_147_2;
const PI: f32 = 3.141_592_7;
const TAU: f32 = 6.283_185_5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumCompError {
    InvalidSampleRate,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidKneeDb,
    InvalidMakeupDb,
    InvalidMix,
    InvalidDrive,
    InvalidSidechainHpfHz,
    InvalidLowShelfDb,
    InvalidHighShelfDb,
    InvalidStereoLink,
    InvalidOutputTrimDb,
    InvalidBlockLength,
    NonFiniteInput,
}

impl fmt::Display for DrumCompError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidThresholdDb => "阈值无效，必须在 -60.0 dB 至 0.0 dB 之间且为有限值",
            Self::InvalidRatio => "压缩比无效，必须在 1.0 至 40.0 之间且为有限值",
            Self::InvalidAttackMs => "起音时间无效，必须在 0.05 ms 至 200.0 ms 之间且为有限值",
            Self::InvalidReleaseMs => "释放时间无效，必须在 5.0 ms 至 2000.0 ms 之间且为有限值",
            Self::InvalidKneeDb => "拐点宽度无效，必须在 0.0 dB 至 24.0 dB 之间且为有限值",
            Self::InvalidMakeupDb => "补偿增益无效，必须在 -24.0 dB 至 24.0 dB 之间且为有限值",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidDrive => "饱和驱动量无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidSidechainHpfHz => {
                "侧链高通频率无效，必须在 20.0 Hz 至 500.0 Hz 之间且为有限值"
            }
            Self::InvalidLowShelfDb => {
                "低频搁架增益无效，必须在 -12.0 dB 至 12.0 dB 之间且为有限值"
            }
            Self::InvalidHighShelfDb => {
                "高频搁架增益无效，必须在 -12.0 dB 至 12.0 dB 之间且为有限值"
            }
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidOutputTrimDb => {
                "输出微调增益无效，必须在 -24.0 dB 至 12.0 dB 之间且为有限值"
            }
            Self::InvalidBlockLength => {
                "音频缓冲区长度无效，左右声道必须等长且交错缓冲长度须为偶数"
            }
            Self::NonFiniteInput => "输入音频包含非有限浮点采样值",
        };
        f.write_str(msg)
    }
}

impl Error for DrumCompError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumCompCharacter {
    NewYorkPunch,
    FetAllButtons,
    VcaBusGlue,
    OptoWarm,
}

impl DrumCompCharacter {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NewYorkPunch => "纽约冲击",
            Self::FetAllButtons => "全键狂暴",
            Self::VcaBusGlue => "总线粘合",
            Self::OptoWarm => "光电温暖",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
}

impl DetectorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值检波",
            Self::Rms => "均方根检波",
            Self::Hybrid => "混合检波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelDrumCompPreset {
    NewYorkHeavy,
    TightGlue,
    RoomSmash,
    TransientSafe,
    DrumBusWarm,
}

impl ParallelDrumCompPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NewYorkHeavy => "重度纽约压限",
            Self::TightGlue => "紧凑总线粘合",
            Self::RoomSmash => "房间话筒猛压",
            Self::TransientSafe => "瞬态保护增强",
            Self::DrumBusWarm => "鼓组温暖厚度",
        }
    }

    pub fn config_for(self, sample_rate_hz: f32) -> Result<ParallelDrumCompConfig, DrumCompError> {
        let cfg = match self {
            Self::NewYorkHeavy => ParallelDrumCompConfig {
                sample_rate_hz,
                threshold_db: -28.0,
                ratio: 8.0,
                attack_ms: 8.0,
                release_ms: 90.0,
                knee_db: 6.0,
                makeup_db: 9.0,
                mix: 0.35,
                drive: 0.25,
                sidechain_hpf_hz: 110.0,
                low_shelf_db: 3.0,
                high_shelf_db: 2.5,
                stereo_link: 0.85,
                output_trim_db: 0.0,
                character: DrumCompCharacter::NewYorkPunch,
                detector_mode: DetectorMode::Hybrid,
                auto_release: true,
                bypassed: false,
            },
            Self::TightGlue => ParallelDrumCompConfig {
                sample_rate_hz,
                threshold_db: -18.0,
                ratio: 4.0,
                attack_ms: 15.0,
                release_ms: 120.0,
                knee_db: 4.0,
                makeup_db: 3.5,
                mix: 0.5,
                drive: 0.08,
                sidechain_hpf_hz: 80.0,
                low_shelf_db: 0.5,
                high_shelf_db: 0.5,
                stereo_link: 1.0,
                output_trim_db: 0.0,
                character: DrumCompCharacter::VcaBusGlue,
                detector_mode: DetectorMode::Peak,
                auto_release: false,
                bypassed: false,
            },
            Self::RoomSmash => ParallelDrumCompConfig {
                sample_rate_hz,
                threshold_db: -36.0,
                ratio: 20.0,
                attack_ms: 1.5,
                release_ms: 180.0,
                knee_db: 3.0,
                makeup_db: 14.0,
                mix: 0.4,
                drive: 0.55,
                sidechain_hpf_hz: 140.0,
                low_shelf_db: 1.5,
                high_shelf_db: 3.5,
                stereo_link: 0.7,
                output_trim_db: -1.5,
                character: DrumCompCharacter::FetAllButtons,
                detector_mode: DetectorMode::Peak,
                auto_release: true,
                bypassed: false,
            },
            Self::TransientSafe => ParallelDrumCompConfig {
                sample_rate_hz,
                threshold_db: -22.0,
                ratio: 6.0,
                attack_ms: 30.0,
                release_ms: 75.0,
                knee_db: 8.0,
                makeup_db: 5.0,
                mix: 0.3,
                drive: 0.12,
                sidechain_hpf_hz: 120.0,
                low_shelf_db: 2.0,
                high_shelf_db: 1.5,
                stereo_link: 0.9,
                output_trim_db: 0.0,
                character: DrumCompCharacter::NewYorkPunch,
                detector_mode: DetectorMode::Hybrid,
                auto_release: false,
                bypassed: false,
            },
            Self::DrumBusWarm => ParallelDrumCompConfig {
                sample_rate_hz,
                threshold_db: -24.0,
                ratio: 5.0,
                attack_ms: 12.0,
                release_ms: 210.0,
                knee_db: 10.0,
                makeup_db: 6.0,
                mix: 0.42,
                drive: 0.35,
                sidechain_hpf_hz: 95.0,
                low_shelf_db: 2.5,
                high_shelf_db: 1.0,
                stereo_link: 0.95,
                output_trim_db: -0.5,
                character: DrumCompCharacter::OptoWarm,
                detector_mode: DetectorMode::Rms,
                auto_release: true,
                bypassed: false,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelDrumCompConfig {
    pub sample_rate_hz: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub knee_db: f32,
    pub makeup_db: f32,
    pub mix: f32,
    pub drive: f32,
    pub sidechain_hpf_hz: f32,
    pub low_shelf_db: f32,
    pub high_shelf_db: f32,
    pub stereo_link: f32,
    pub output_trim_db: f32,
    pub character: DrumCompCharacter,
    pub detector_mode: DetectorMode,
    pub auto_release: bool,
    pub bypassed: bool,
}

impl Default for ParallelDrumCompConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            threshold_db: -26.0,
            ratio: 8.0,
            attack_ms: 8.0,
            release_ms: 100.0,
            knee_db: 6.0,
            makeup_db: 8.0,
            mix: 0.35,
            drive: 0.2,
            sidechain_hpf_hz: 110.0,
            low_shelf_db: 2.5,
            high_shelf_db: 2.0,
            stereo_link: 0.9,
            output_trim_db: 0.0,
            character: DrumCompCharacter::NewYorkPunch,
            detector_mode: DetectorMode::Hybrid,
            auto_release: true,
            bypassed: false,
        }
    }
}

impl ParallelDrumCompConfig {
    pub fn validate(&self) -> Result<(), DrumCompError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(DrumCompError::InvalidSampleRate);
        }
        if !in_range(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(DrumCompError::InvalidThresholdDb);
        }
        if !in_range(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(DrumCompError::InvalidRatio);
        }
        if !in_range(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(DrumCompError::InvalidAttackMs);
        }
        if !in_range(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(DrumCompError::InvalidReleaseMs);
        }
        if !in_range(self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB) {
            return Err(DrumCompError::InvalidKneeDb);
        }
        if !in_range(self.makeup_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB) {
            return Err(DrumCompError::InvalidMakeupDb);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(DrumCompError::InvalidMix);
        }
        if !in_range(self.drive, 0.0, 1.0) {
            return Err(DrumCompError::InvalidDrive);
        }
        if !in_range(self.sidechain_hpf_hz, MIN_SC_HPF_HZ, MAX_SC_HPF_HZ) {
            return Err(DrumCompError::InvalidSidechainHpfHz);
        }
        if !in_range(self.low_shelf_db, MIN_SHELF_DB, MAX_SHELF_DB) {
            return Err(DrumCompError::InvalidLowShelfDb);
        }
        if !in_range(self.high_shelf_db, MIN_SHELF_DB, MAX_SHELF_DB) {
            return Err(DrumCompError::InvalidHighShelfDb);
        }
        if !in_range(self.stereo_link, 0.0, 1.0) {
            return Err(DrumCompError::InvalidStereoLink);
        }
        if !in_range(self.output_trim_db, MIN_OUTPUT_TRIM_DB, MAX_OUTPUT_TRIM_DB) {
            return Err(DrumCompError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelDrumCompTelemetry {
    pub gain_reduction_db: f32,
    pub max_gain_reduction_db: f32,
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    pub dry_rms_db: f32,
    pub wet_rms_db: f32,
    pub detector_level_db: f32,
    pub saturation_active: bool,
}

impl Default for ParallelDrumCompTelemetry {
    fn default() -> Self {
        Self {
            gain_reduction_db: 0.0,
            max_gain_reduction_db: 0.0,
            input_peak_db: FLOOR_DB,
            output_peak_db: FLOOR_DB,
            dry_rms_db: FLOOR_DB,
            wet_rms_db: FLOOR_DB,
            detector_level_db: FLOOR_DB,
            saturation_active: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl OnePoleHpf {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut hpf = Self {
            coeff: 0.0,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        hpf.update(cutoff_hz, sample_rate_hz);
        hpf
    }

    fn update(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let safe_fc = clamp_f32(cutoff_hz, MIN_SC_HPF_HZ, sample_rate_hz * 0.45);
        self.coeff = exp_f32(-TAU * safe_fc / sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = flush_denormal(self.coeff * (self.prev_out + x - self.prev_in));
        self.prev_in = flush_denormal(x);
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadFilter {
    fn identity() -> Self {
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

    fn set_low_shelf(&mut self, freq_hz: f32, gain_db: f32, q: f32, sample_rate_hz: f32) {
        if abs_f32(gain_db) < 0.001 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let safe_fc = clamp_f32(freq_hz, 20.0, sample_rate_hz * 0.45);
        let a = pow10_f32(gain_db / 40.0);
        let omega = TAU * safe_fc / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f32(omega);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f32(a) * alpha;
        let a_plus_1 = a + 1.0;
        let a_minus_1 = a - 1.0;
        let a0 = a_plus_1 + a_minus_1 * cos_w + two_sqrt_a_alpha;
        let inv_a0 = if abs_f32(a0) > LINEAR_FLOOR {
            1.0 / a0
        } else {
            1.0
        };
        self.b0 = (a * (a_plus_1 - a_minus_1 * cos_w + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (2.0 * a * (a_minus_1 - a_plus_1 * cos_w)) * inv_a0;
        self.b2 = (a * (a_plus_1 - a_minus_1 * cos_w - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (-2.0 * (a_minus_1 + a_plus_1 * cos_w)) * inv_a0;
        self.a2 = (a_plus_1 + a_minus_1 * cos_w - two_sqrt_a_alpha) * inv_a0;
    }

    fn set_high_shelf(&mut self, freq_hz: f32, gain_db: f32, q: f32, sample_rate_hz: f32) {
        if abs_f32(gain_db) < 0.001 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let safe_fc = clamp_f32(freq_hz, 20.0, sample_rate_hz * 0.45);
        let a = pow10_f32(gain_db / 40.0);
        let omega = TAU * safe_fc / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f32(omega);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f32(a) * alpha;
        let a_plus_1 = a + 1.0;
        let a_minus_1 = a - 1.0;
        let a0 = a_plus_1 - a_minus_1 * cos_w + two_sqrt_a_alpha;
        let inv_a0 = if abs_f32(a0) > LINEAR_FLOOR {
            1.0 / a0
        } else {
            1.0
        };
        self.b0 = (a * (a_plus_1 + a_minus_1 * cos_w + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (-2.0 * a * (a_minus_1 + a_plus_1 * cos_w)) * inv_a0;
        self.b2 = (a * (a_plus_1 + a_minus_1 * cos_w - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (2.0 * (a_minus_1 - a_plus_1 * cos_w)) * inv_a0;
        self.a2 = (a_plus_1 - a_minus_1 * cos_w - two_sqrt_a_alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = flush_denormal(self.b0 * x + self.z1);
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32) -> Self {
        let coeff = exp_f32(-TAU * 15.0 / sample_rate_hz);
        Self {
            coeff,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = flush_denormal(x - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = flush_denormal(x);
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    fn new(initial: f32, sample_rate_hz: f32) -> Self {
        let coeff = coeff_from_ms(SMOOTH_TIME_MS, sample_rate_hz);
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn update_rate(&mut self, sample_rate_hz: f32) {
        self.coeff = coeff_from_ms(SMOOTH_TIME_MS, sample_rate_hz);
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f32 {
        let diff = self.target - self.current;
        if abs_f32(diff) < 1.0e-6 {
            self.current = self.target;
        } else {
            self.current = flush_denormal(self.target + self.coeff * (self.current - self.target));
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeState {
    peak_env: f32,
    rms_sq: f32,
    gr_db: f32,
    program_hold: f32,
}

impl EnvelopeState {
    fn zero() -> Self {
        Self {
            peak_env: 0.0,
            rms_sq: 0.0,
            gr_db: 0.0,
            program_hold: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ParallelDrumCompDsp {
    config: ParallelDrumCompConfig,
    sc_hpf_l: OnePoleHpf,
    sc_hpf_r: OnePoleHpf,
    low_shelf_l: BiquadFilter,
    low_shelf_r: BiquadFilter,
    high_shelf_l: BiquadFilter,
    high_shelf_r: BiquadFilter,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    env_l: EnvelopeState,
    env_r: EnvelopeState,
    attack_coeff: f32,
    release_coeff: f32,
    rms_coeff: f32,
    meter_decay_coeff: f32,
    mix_smoother: ParamSmoother,
    makeup_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    trim_smoother: ParamSmoother,
    active_smoother: ParamSmoother,
    input_peak_lin: f32,
    output_peak_lin: f32,
    dry_rms_sq: f32,
    wet_rms_sq: f32,
    telemetry: ParallelDrumCompTelemetry,
}

impl ParallelDrumCompDsp {
    pub fn new(config: ParallelDrumCompConfig) -> Result<Self, DrumCompError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let mut low_shelf_l = BiquadFilter::identity();
        let mut low_shelf_r = BiquadFilter::identity();
        let mut high_shelf_l = BiquadFilter::identity();
        let mut high_shelf_r = BiquadFilter::identity();
        low_shelf_l.set_low_shelf(LOW_SHELF_HZ, config.low_shelf_db, SHELF_SLOPE_Q, sr);
        low_shelf_r.set_low_shelf(LOW_SHELF_HZ, config.low_shelf_db, SHELF_SLOPE_Q, sr);
        high_shelf_l.set_high_shelf(HIGH_SHELF_HZ, config.high_shelf_db, SHELF_SLOPE_Q, sr);
        high_shelf_r.set_high_shelf(HIGH_SHELF_HZ, config.high_shelf_db, SHELF_SLOPE_Q, sr);

        let active_target = if config.bypassed { 0.0 } else { 1.0 };

        let mut dsp = Self {
            config,
            sc_hpf_l: OnePoleHpf::new(config.sidechain_hpf_hz, sr),
            sc_hpf_r: OnePoleHpf::new(config.sidechain_hpf_hz, sr),
            low_shelf_l,
            low_shelf_r,
            high_shelf_l,
            high_shelf_r,
            dc_l: DcBlocker::new(sr),
            dc_r: DcBlocker::new(sr),
            env_l: EnvelopeState::zero(),
            env_r: EnvelopeState::zero(),
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: coeff_from_ms(RMS_WINDOW_MS, sr),
            meter_decay_coeff: coeff_from_ms(120.0, sr),
            mix_smoother: ParamSmoother::new(config.mix, sr),
            makeup_smoother: ParamSmoother::new(db_to_linear(config.makeup_db), sr),
            drive_smoother: ParamSmoother::new(config.drive, sr),
            trim_smoother: ParamSmoother::new(db_to_linear(config.output_trim_db), sr),
            active_smoother: ParamSmoother::new(active_target, sr),
            input_peak_lin: 0.0,
            output_peak_lin: 0.0,
            dry_rms_sq: 0.0,
            wet_rms_sq: 0.0,
            telemetry: ParallelDrumCompTelemetry::default(),
        };
        dsp.recompute_coeffs();
        Ok(dsp)
    }

    pub fn with_preset(
        preset: ParallelDrumCompPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, DrumCompError> {
        let cfg = preset.config_for(sample_rate_hz)?;
        Self::new(cfg)
    }

    pub fn config(&self) -> &ParallelDrumCompConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: ParallelDrumCompConfig) -> Result<(), DrumCompError> {
        config.validate()?;
        let sr_changed = abs_f32(config.sample_rate_hz - self.config.sample_rate_hz) > 0.1;
        self.config = config;
        let sr = self.config.sample_rate_hz;
        self.sc_hpf_l.update(config.sidechain_hpf_hz, sr);
        self.sc_hpf_r.update(config.sidechain_hpf_hz, sr);
        self.low_shelf_l
            .set_low_shelf(LOW_SHELF_HZ, config.low_shelf_db, SHELF_SLOPE_Q, sr);
        self.low_shelf_r
            .set_low_shelf(LOW_SHELF_HZ, config.low_shelf_db, SHELF_SLOPE_Q, sr);
        self.high_shelf_l
            .set_high_shelf(HIGH_SHELF_HZ, config.high_shelf_db, SHELF_SLOPE_Q, sr);
        self.high_shelf_r
            .set_high_shelf(HIGH_SHELF_HZ, config.high_shelf_db, SHELF_SLOPE_Q, sr);
        if sr_changed {
            self.dc_l = DcBlocker::new(sr);
            self.dc_r = DcBlocker::new(sr);
            self.rms_coeff = coeff_from_ms(RMS_WINDOW_MS, sr);
            self.meter_decay_coeff = coeff_from_ms(120.0, sr);
            self.mix_smoother.update_rate(sr);
            self.makeup_smoother.update_rate(sr);
            self.drive_smoother.update_rate(sr);
            self.trim_smoother.update_rate(sr);
            self.active_smoother.update_rate(sr);
        }
        self.recompute_coeffs();
        self.mix_smoother.set_target(config.mix);
        self.makeup_smoother
            .set_target(db_to_linear(config.makeup_db));
        self.drive_smoother.set_target(config.drive);
        self.trim_smoother
            .set_target(db_to_linear(config.output_trim_db));
        self.active_smoother
            .set_target(if config.bypassed { 0.0 } else { 1.0 });
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), DrumCompError> {
        if !in_range(mix, 0.0, 1.0) {
            return Err(DrumCompError::InvalidMix);
        }
        self.config.mix = mix;
        self.mix_smoother.set_target(mix);
        Ok(())
    }

    pub fn set_threshold_db(&mut self, threshold_db: f32) -> Result<(), DrumCompError> {
        if !in_range(threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(DrumCompError::InvalidThresholdDb);
        }
        self.config.threshold_db = threshold_db;
        Ok(())
    }

    pub fn set_ratio(&mut self, ratio: f32) -> Result<(), DrumCompError> {
        if !in_range(ratio, MIN_RATIO, MAX_RATIO) {
            return Err(DrumCompError::InvalidRatio);
        }
        self.config.ratio = ratio;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
        self.active_smoother
            .set_target(if bypassed { 0.0 } else { 1.0 });
    }

    pub fn reset(&mut self) {
        self.sc_hpf_l.reset();
        self.sc_hpf_r.reset();
        self.low_shelf_l.reset();
        self.low_shelf_r.reset();
        self.high_shelf_l.reset();
        self.high_shelf_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.env_l = EnvelopeState::zero();
        self.env_r = EnvelopeState::zero();
        self.mix_smoother.snap(self.config.mix);
        self.makeup_smoother
            .snap(db_to_linear(self.config.makeup_db));
        self.drive_smoother.snap(self.config.drive);
        self.trim_smoother
            .snap(db_to_linear(self.config.output_trim_db));
        self.active_smoother
            .snap(if self.config.bypassed { 0.0 } else { 1.0 });
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.input_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
        self.dry_rms_sq = 0.0;
        self.wet_rms_sq = 0.0;
        self.telemetry = ParallelDrumCompTelemetry::default();
    }

    pub fn telemetry(&self) -> ParallelDrumCompTelemetry {
        self.telemetry
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = if left.is_finite() { left } else { 0.0 };
        let in_r = if right.is_finite() { right } else { 0.0 };

        let mix = clamp_f32(self.mix_smoother.next(), 0.0, 1.0);
        let makeup_lin = self.makeup_smoother.next();
        let drive = clamp_f32(self.drive_smoother.next(), 0.0, 1.0);
        let trim_lin = self.trim_smoother.next();
        let active = clamp_f32(self.active_smoother.next(), 0.0, 1.0);

        let sc_l = self.sc_hpf_l.process(in_l);
        let sc_r = self.sc_hpf_r.process(in_r);

        let det_l = self.update_detector(sc_l, true);
        let det_r = self.update_detector(sc_r, false);

        let max_det = max_f32(det_l, det_r);
        let link = self.config.stereo_link;
        let linked_l = det_l + link * (max_det - det_l);
        let linked_r = det_r + link * (max_det - det_r);

        let det_db_l = linear_to_db(linked_l);
        let det_db_r = linear_to_db(linked_r);

        let effective_ratio = self.effective_ratio();
        let target_gr_l = compute_gain_reduction_db(
            det_db_l,
            self.config.threshold_db,
            effective_ratio,
            self.config.knee_db,
        );
        let target_gr_r = compute_gain_reduction_db(
            det_db_r,
            self.config.threshold_db,
            effective_ratio,
            self.config.knee_db,
        );

        let gr_l = self.smooth_gain_reduction(target_gr_l, true);
        let gr_r = self.smooth_gain_reduction(target_gr_r, false);

        let gain_l = db_to_linear(-gr_l) * makeup_lin;
        let gain_r = db_to_linear(-gr_r) * makeup_lin;

        let mut wet_l = in_l * gain_l;
        let mut wet_r = in_r * gain_r;

        let (sat_l, sat_active_l) = apply_character_saturation(wet_l, drive, self.config.character);
        let (sat_r, sat_active_r) = apply_character_saturation(wet_r, drive, self.config.character);
        wet_l = self.dc_l.process(sat_l);
        wet_r = self.dc_r.process(sat_r);

        wet_l = self.low_shelf_l.process(wet_l);
        wet_r = self.low_shelf_r.process(wet_r);
        wet_l = self.high_shelf_l.process(wet_l);
        wet_r = self.high_shelf_r.process(wet_r);

        let blended_l = (in_l * (1.0 - mix) + wet_l * mix) * trim_lin;
        let blended_r = (in_r * (1.0 - mix) + wet_r * mix) * trim_lin;

        let out_l = flush_denormal(in_l + active * (blended_l - in_l));
        let out_r = flush_denormal(in_r + active * (blended_r - in_r));

        let in_peak = max_f32(abs_f32(in_l), abs_f32(in_r));
        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        let dry_energy = 0.5 * (in_l * in_l + in_r * in_r);
        let wet_energy = 0.5 * (wet_l * wet_l + wet_r * wet_r);

        self.input_peak_lin = max_f32(in_peak, self.input_peak_lin * self.meter_decay_coeff);
        self.output_peak_lin = max_f32(out_peak, self.output_peak_lin * self.meter_decay_coeff);
        self.dry_rms_sq =
            flush_denormal(dry_energy + self.rms_coeff * (self.dry_rms_sq - dry_energy));
        self.wet_rms_sq =
            flush_denormal(wet_energy + self.rms_coeff * (self.wet_rms_sq - wet_energy));

        let gr_now = max_f32(gr_l, gr_r);
        self.telemetry.gain_reduction_db = gr_now;
        if gr_now > self.telemetry.max_gain_reduction_db {
            self.telemetry.max_gain_reduction_db = gr_now;
        }
        self.telemetry.input_peak_db = linear_to_db(self.input_peak_lin);
        self.telemetry.output_peak_db = linear_to_db(self.output_peak_lin);
        self.telemetry.dry_rms_db = linear_to_db(sqrt_f32(max_f32(self.dry_rms_sq, 0.0)));
        self.telemetry.wet_rms_db = linear_to_db(sqrt_f32(max_f32(self.wet_rms_sq, 0.0)));
        self.telemetry.detector_level_db = max_f32(det_db_l, det_db_r);
        self.telemetry.saturation_active = sat_active_l || sat_active_r;

        (out_l, out_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DrumCompError> {
        if left.len() != right.len() {
            return Err(DrumCompError::InvalidBlockLength);
        }
        for i in 0..left.len() {
            if !left[i].is_finite() || !right[i].is_finite() {
                return Err(DrumCompError::NonFiniteInput);
            }
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), DrumCompError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(DrumCompError::InvalidBlockLength);
        }
        for sample in interleaved.iter() {
            if !sample.is_finite() {
                return Err(DrumCompError::NonFiniteInput);
            }
        }
        let frames = interleaved.len() / 2;
        for frame in 0..frames {
            let idx = frame * 2;
            let (out_l, out_r) = self.process_frame(interleaved[idx], interleaved[idx + 1]);
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, mono: &mut [f32]) -> Result<(), DrumCompError> {
        for sample in mono.iter() {
            if !sample.is_finite() {
                return Err(DrumCompError::NonFiniteInput);
            }
        }
        for sample in mono.iter_mut() {
            let (out_l, out_r) = self.process_frame(*sample, *sample);
            *sample = 0.5 * (out_l + out_r);
        }
        Ok(())
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.config.sample_rate_hz;
        let (atk_scale, rel_scale) = match self.config.character {
            DrumCompCharacter::NewYorkPunch => (1.0, 1.0),
            DrumCompCharacter::FetAllButtons => (0.45, 0.7),
            DrumCompCharacter::VcaBusGlue => (1.15, 1.0),
            DrumCompCharacter::OptoWarm => (1.8, 1.65),
        };
        self.attack_coeff = coeff_from_ms(
            clamp_f32(
                self.config.attack_ms * atk_scale,
                MIN_ATTACK_MS,
                MAX_ATTACK_MS,
            ),
            sr,
        );
        self.release_coeff = coeff_from_ms(
            clamp_f32(
                self.config.release_ms * rel_scale,
                MIN_RELEASE_MS,
                MAX_RELEASE_MS,
            ),
            sr,
        );
    }

    fn effective_ratio(&self) -> f32 {
        match self.config.character {
            DrumCompCharacter::NewYorkPunch => self.config.ratio,
            DrumCompCharacter::FetAllButtons => {
                clamp_f32(self.config.ratio * 1.5, MIN_RATIO, MAX_RATIO)
            }
            DrumCompCharacter::VcaBusGlue => self.config.ratio,
            DrumCompCharacter::OptoWarm => {
                clamp_f32(self.config.ratio * 0.85, MIN_RATIO, MAX_RATIO)
            }
        }
    }

    fn update_detector(&mut self, sc_sample: f32, is_left: bool) -> f32 {
        let abs_x = abs_f32(sc_sample);
        let sq = abs_x * abs_x;
        let rms_c = self.rms_coeff;
        let env = if is_left {
            &mut self.env_l
        } else {
            &mut self.env_r
        };
        env.rms_sq = flush_denormal(sq + rms_c * (env.rms_sq - sq));
        let peak_decay = 0.999_2;
        env.peak_env = flush_denormal(max_f32(abs_x, env.peak_env * peak_decay));
        let rms_val = sqrt_f32(max_f32(env.rms_sq, 0.0));
        match self.config.detector_mode {
            DetectorMode::Peak => abs_x,
            DetectorMode::Rms => rms_val,
            DetectorMode::Hybrid => 0.55 * abs_x + 0.45 * rms_val,
        }
    }

    fn smooth_gain_reduction(&mut self, target_gr_db: f32, is_left: bool) -> f32 {
        let atk_c = self.attack_coeff;
        let base_rel_c = self.release_coeff;
        let auto_rel = self.config.auto_release;
        let sr = self.config.sample_rate_hz;
        let rel_ms = self.config.release_ms;
        let env = if is_left {
            &mut self.env_l
        } else {
            &mut self.env_r
        };
        let coeff = if target_gr_db > env.gr_db {
            if auto_rel {
                env.program_hold = min_f32(1.0, env.program_hold + 0.0025);
            }
            atk_c
        } else if auto_rel {
            env.program_hold = flush_denormal(env.program_hold * 0.999_5);
            let adaptive_ms = clamp_f32(
                rel_ms * (0.55 + 1.25 * env.program_hold),
                MIN_RELEASE_MS,
                MAX_RELEASE_MS,
            );
            coeff_from_ms(adaptive_ms, sr)
        } else {
            base_rel_c
        };
        env.gr_db = flush_denormal(target_gr_db + coeff * (env.gr_db - target_gr_db));
        if env.gr_db < 0.0 {
            env.gr_db = 0.0;
        }
        env.gr_db
    }
}

pub fn compute_gain_reduction_db(
    input_db: f32,
    threshold_db: f32,
    ratio: f32,
    knee_db: f32,
) -> f32 {
    if !input_db.is_finite() || !threshold_db.is_finite() || ratio <= 1.0 {
        return 0.0;
    }
    let slope = 1.0 - 1.0 / ratio;
    let diff = input_db - threshold_db;
    let safe_knee = max_f32(knee_db, 0.0);
    if safe_knee <= 0.000_1 {
        if diff <= 0.0 { 0.0 } else { diff * slope }
    } else {
        let half_knee = 0.5 * safe_knee;
        if diff <= -half_knee {
            0.0
        } else if diff >= half_knee {
            diff * slope
        } else {
            let x = diff + half_knee;
            slope * (x * x) / (2.0 * safe_knee)
        }
    }
}

fn apply_character_saturation(x: f32, drive: f32, character: DrumCompCharacter) -> (f32, bool) {
    if drive <= 0.000_1 {
        return (x, false);
    }
    let pre = 1.0
        + drive
            * match character {
                DrumCompCharacter::NewYorkPunch => 2.2,
                DrumCompCharacter::FetAllButtons => 4.0,
                DrumCompCharacter::VcaBusGlue => 1.2,
                DrumCompCharacter::OptoWarm => 2.6,
            };
    let driven = x * pre;
    let asym = match character {
        DrumCompCharacter::FetAllButtons => 0.14 * drive,
        DrumCompCharacter::OptoWarm => 0.08 * drive,
        DrumCompCharacter::NewYorkPunch => 0.05 * drive,
        DrumCompCharacter::VcaBusGlue => 0.0,
    };
    let shaped = tanh_f32(driven + asym * driven * driven);
    let norm = tanh_f32(pre);
    let comp_out = if norm > LINEAR_FLOOR {
        shaped / norm
    } else {
        x
    };
    let wet_sat = x + drive * (comp_out - x);
    let active = abs_f32(driven) > 0.65;
    (wet_sat, active)
}

fn in_range(v: f32, lo: f32, hi: f32) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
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

fn coeff_from_ms(ms: f32, sample_rate_hz: f32) -> f32 {
    let safe_ms = max_f32(ms, 0.01);
    exp_f32(-1000.0 / (safe_ms * sample_rate_hz))
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= FLOOR_DB {
        0.0
    } else {
        exp_f32(db * LN_10_OVER_20)
    }
}

pub fn linear_to_db(lin: f32) -> f32 {
    if !lin.is_finite() || lin <= LINEAR_FLOOR {
        FLOOR_DB
    } else {
        ln_f32(lin) * TWENTY_OVER_LN_10
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { 1.0e30 };
    }
    let clamped = clamp_f32(x, -80.0, 80.0);
    let k = floor_f32(clamped / LN_2 + 0.5);
    let r = clamped - k * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    let ki = k as i32;
    let exp_bits = (ki + 127).clamp(1, 254) as u32;
    poly * f32::from_bits(exp_bits << 23)
}

fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return FLOOR_DB / TWENTY_OVER_LN_10;
    }
    let bits = x.to_bits();
    let e = ((bits >> 23) as i32) - 127;
    let m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let sum = t * (2.0 + t2 * (2.0 / 3.0 + t2 * (2.0 / 5.0 + t2 * (2.0 / 7.0 + t2 * (2.0 / 9.0)))));
    (e as f32) * LN_2 + sum
}

fn pow10_f32(x: f32) -> f32 {
    exp_f32(x * 2.302_585_1)
}

fn tanh_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    if x > 8.0 {
        return 1.0;
    }
    if x < -8.0 {
        return -1.0;
    }
    let e2x = exp_f32(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sin_cos_f32(x: f32) -> (f32, f32) {
    let cycles = floor_f32((x + PI) / TAU);
    let r = x - cycles * TAU;
    let (angle, sign_cos) = if r > PI * 0.5 {
        (PI - r, -1.0)
    } else if r < -PI * 0.5 {
        (-PI - r, -1.0)
    } else {
        (r, 1.0)
    };
    let a2 = angle * angle;
    let sin_v = angle * (1.0 + a2 * (-1.0 / 6.0 + a2 * (1.0 / 120.0 - a2 * (1.0 / 5040.0))));
    let cos_v = sign_cos * (1.0 + a2 * (-0.5 + a2 * (1.0 / 24.0 - a2 * (1.0 / 720.0))));
    (sin_v, cos_v)
}

#[cfg(test)]
mod tests;
