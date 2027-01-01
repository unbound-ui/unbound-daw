use core::error::Error;
use core::fmt::{Display, Formatter, Result as FmtResult};

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_GAIN_DB: f64 = -36.0;
const MAX_GAIN_DB: f64 = 36.0;
const MIN_DRIVE: f64 = 0.1;
const MAX_DRIVE: f64 = 12.0;
const MIN_SATURATION: f64 = 0.1;
const MAX_SATURATION: f64 = 5.0;
const MIN_WIDTH_A: f64 = 0.05;
const MAX_WIDTH_A: f64 = 2.0;
const MIN_PINNING_K: f64 = 0.05;
const MAX_PINNING_K: f64 = 4.0;
const MIN_REVERSIBILITY_C: f64 = 0.0;
const MAX_REVERSIBILITY_C: f64 = 0.98;
const MIN_COUPLING_ALPHA: f64 = 0.0;
const MAX_COUPLING_ALPHA: f64 = 0.05;
const MIN_BIAS_LEVEL: f64 = -1.0;
const MAX_BIAS_LEVEL: f64 = 1.0;
const MIN_BIAS_MOD_RATE_HZ: f64 = 0.05;
const MAX_BIAS_MOD_RATE_HZ: f64 = 50.0;
const MIN_HEAD_SHELF_DB: f64 = -18.0;
const MAX_HEAD_SHELF_DB: f64 = 18.0;
const MIN_HEAD_CORNER_HZ: f64 = 500.0;
const MAX_HEAD_CORNER_HZ: f64 = 18_000.0;
const MIN_DC_BLOCK_HZ: f64 = 5.0;
const MAX_DC_BLOCK_HZ: f64 = 120.0;
const MIN_SUBSTEPS: usize = 1;
const MAX_SUBSTEPS: usize = 8;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeHysteresisError {
    InvalidSampleRate,
    InvalidInputGainDb,
    InvalidOutputGainDb,
    InvalidDrive,
    InvalidSaturation,
    InvalidWidth,
    InvalidPinningFactor,
    InvalidReversibility,
    InvalidDomainCoupling,
    InvalidHysteresisDepth,
    InvalidBiasLevel,
    InvalidBiasModDepth,
    InvalidBiasModRateHz,
    InvalidSubsteps,
    InvalidHeadPreEmphasisDb,
    InvalidHeadDeEmphasisDb,
    InvalidHeadCornerFreqHz,
    InvalidDcBlockCutoffHz,
    InvalidWetMix,
    BufferLengthMismatch,
    ChannelCountMismatch,
}

impl TapeHysteresisError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 赫兹之间",
            Self::InvalidInputGainDb => "输入增益无效，必须在 -36 至 36 分贝之间",
            Self::InvalidOutputGainDb => "输出增益无效，必须在 -36 至 36 分贝之间",
            Self::InvalidDrive => "磁带驱动度无效，必须在 0.1 至 12.0 之间",
            Self::InvalidSaturation => "饱和磁化强度无效，必须在 0.1 至 5.0 之间",
            Self::InvalidWidth => "磁畴壁宽度参数无效，必须在 0.05 至 2.0 之间",
            Self::InvalidPinningFactor => "钉扎系数无效，必须在 0.05 至 4.0 之间",
            Self::InvalidReversibility => "可逆系数无效，必须在 0.0 至 0.98 之间",
            Self::InvalidDomainCoupling => "磁畴耦合系数无效，必须在 0.0 至 0.05 之间",
            Self::InvalidHysteresisDepth => "磁滞深度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidBiasLevel => "偏置电流电平无效，必须在 -1.0 至 1.0 之间",
            Self::InvalidBiasModDepth => "偏置调制深度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidBiasModRateHz => "偏置调制频率无效，必须在 0.05 至 50.0 赫兹之间",
            Self::InvalidSubsteps => "数值积分子步数无效，必须在 1 至 8 之间",
            Self::InvalidHeadPreEmphasisDb => "磁头录前高频提升量无效，必须在 -18 至 18 分贝之间",
            Self::InvalidHeadDeEmphasisDb => "磁头放音高频衰减量无效，必须在 -18 至 18 分贝之间",
            Self::InvalidHeadCornerFreqHz => {
                "磁头高频转折频率无效，必须在 500 赫兹至奈奎斯特频率之间"
            }
            Self::InvalidDcBlockCutoffHz => "直流阻断截止频率无效，必须在 5 至 120 赫兹之间",
            Self::InvalidWetMix => "干湿混合比例无效，必须在 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::ChannelCountMismatch => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl Display for TapeHysteresisError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.message_zh())
    }
}

impl Error for TapeHysteresisError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeSpeedPreset {
    Ips3_75,
    Ips7_5,
    Ips15,
    Ips30,
}

impl TapeSpeedPreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Ips3_75 => "3.75 IPS 低速暖色",
            Self::Ips7_5 => "7.5 IPS 经典均衡",
            Self::Ips15 => "15 IPS 录音室标准",
            Self::Ips30 => "30 IPS 母带宽频",
        }
    }

    pub fn head_corner_hz(&self) -> f64 {
        match self {
            Self::Ips3_75 => 3_200.0,
            Self::Ips7_5 => 5_500.0,
            Self::Ips15 => 8_500.0,
            Self::Ips30 => 12_500.0,
        }
    }
}

impl Display for TapeSpeedPreset {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeFormulation {
    TypeOneFerric,
    TypeTwoChrome,
    TypeFourMetal,
    StudioMasterHalfInch,
}

impl TapeFormulation {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::TypeOneFerric => "I 类氧化铁",
            Self::TypeTwoChrome => "II 类二氧化铬",
            Self::TypeFourMetal => "IV 类金属磁粉",
            Self::StudioMasterHalfInch => "半英寸母带磁带",
        }
    }
}

impl Display for TapeFormulation {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegratorMode {
    SemiImplicitEuler,
    MidpointRk2,
    RungeKutta4,
}

impl IntegratorMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::SemiImplicitEuler => "半隐式欧拉",
            Self::MidpointRk2 => "二阶中点法",
            Self::RungeKutta4 => "四阶龙格-库塔",
        }
    }
}

impl Display for IntegratorMode {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiasModWaveform {
    Static,
    Sine,
    Triangle,
}

impl BiasModWaveform {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Static => "静态偏置",
            Self::Sine => "正弦调制",
            Self::Triangle => "三角调制",
        }
    }
}

impl Display for BiasModWaveform {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapePreset {
    WarmMixBus,
    AggressiveDrumTape,
    CleanMaster15Ips,
    LoFiCassette,
    PunchyVocalTape,
}

impl TapePreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::WarmMixBus => "温暖混音总线",
            Self::AggressiveDrumTape => "强烈鼓组磁带",
            Self::CleanMaster15Ips => "清澈母带 15 IPS",
            Self::LoFiCassette => "复古卡带质感",
            Self::PunchyVocalTape => "紧实人声磁带",
        }
    }
}

impl Display for TapePreset {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHysteresisConfig {
    pub sample_rate_hz: f64,
    pub input_gain_db: f64,
    pub output_gain_db: f64,
    pub drive: f64,
    pub saturation: f64,
    pub width_a: f64,
    pub pinning_k: f64,
    pub reversibility_c: f64,
    pub domain_coupling_alpha: f64,
    pub hysteresis_depth: f64,
    pub bias_level: f64,
    pub bias_mod_depth: f64,
    pub bias_mod_rate_hz: f64,
    pub bias_mod_waveform: BiasModWaveform,
    pub integrator_mode: IntegratorMode,
    pub substeps: usize,
    pub head_pre_emphasis_db: f64,
    pub head_de_emphasis_db: f64,
    pub head_corner_freq_hz: f64,
    pub dc_block_cutoff_hz: f64,
    pub wet_mix: f64,
    pub bypass: bool,
    pub speed_preset: TapeSpeedPreset,
    pub formulation: TapeFormulation,
}

impl TapeHysteresisConfig {
    pub fn default_with_sample_rate(sample_rate_hz: f64) -> Result<Self, TapeHysteresisError> {
        let cfg = Self {
            sample_rate_hz,
            input_gain_db: 0.0,
            output_gain_db: 0.0,
            drive: 1.8,
            saturation: 1.0,
            width_a: 0.45,
            pinning_k: 0.55,
            reversibility_c: 0.32,
            domain_coupling_alpha: 0.008,
            hysteresis_depth: 0.85,
            bias_level: 0.12,
            bias_mod_depth: 0.05,
            bias_mod_rate_hz: 1.5,
            bias_mod_waveform: BiasModWaveform::Sine,
            integrator_mode: IntegratorMode::MidpointRk2,
            substeps: 2,
            head_pre_emphasis_db: 3.5,
            head_de_emphasis_db: -3.0,
            head_corner_freq_hz: 8_500.0,
            dc_block_cutoff_hz: 20.0,
            wet_mix: 1.0,
            bypass: false,
            speed_preset: TapeSpeedPreset::Ips15,
            formulation: TapeFormulation::StudioMasterHalfInch,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_preset(
        preset: TapePreset,
        sample_rate_hz: f64,
    ) -> Result<Self, TapeHysteresisError> {
        let mut cfg = Self::default_with_sample_rate(sample_rate_hz)?;
        match preset {
            TapePreset::WarmMixBus => {
                cfg.drive = 1.6;
                cfg.saturation = 1.1;
                cfg.hysteresis_depth = 0.72;
                cfg.bias_level = 0.15;
                cfg.bias_mod_depth = 0.04;
                cfg.head_pre_emphasis_db = 2.5;
                cfg.head_de_emphasis_db = -2.2;
                cfg.head_corner_freq_hz = TapeSpeedPreset::Ips15.head_corner_hz();
                cfg.speed_preset = TapeSpeedPreset::Ips15;
                cfg.formulation = TapeFormulation::StudioMasterHalfInch;
                cfg.wet_mix = 0.85;
            }
            TapePreset::AggressiveDrumTape => {
                cfg.drive = 4.2;
                cfg.saturation = 0.95;
                cfg.width_a = 0.35;
                cfg.pinning_k = 0.85;
                cfg.reversibility_c = 0.22;
                cfg.hysteresis_depth = 1.0;
                cfg.bias_level = 0.28;
                cfg.bias_mod_depth = 0.08;
                cfg.integrator_mode = IntegratorMode::RungeKutta4;
                cfg.substeps = 4;
                cfg.head_pre_emphasis_db = 5.0;
                cfg.head_de_emphasis_db = -4.0;
                cfg.head_corner_freq_hz = TapeSpeedPreset::Ips7_5.head_corner_hz();
                cfg.speed_preset = TapeSpeedPreset::Ips7_5;
                cfg.formulation = TapeFormulation::TypeOneFerric;
                cfg.output_gain_db = -2.0;
                cfg.wet_mix = 1.0;
            }
            TapePreset::CleanMaster15Ips => {
                cfg.drive = 1.15;
                cfg.saturation = 1.35;
                cfg.width_a = 0.6;
                cfg.pinning_k = 0.35;
                cfg.reversibility_c = 0.45;
                cfg.domain_coupling_alpha = 0.004;
                cfg.hysteresis_depth = 0.5;
                cfg.bias_level = 0.05;
                cfg.bias_mod_depth = 0.015;
                cfg.integrator_mode = IntegratorMode::RungeKutta4;
                cfg.substeps = 2;
                cfg.head_pre_emphasis_db = 1.5;
                cfg.head_de_emphasis_db = -1.5;
                cfg.head_corner_freq_hz = TapeSpeedPreset::Ips30.head_corner_hz();
                cfg.speed_preset = TapeSpeedPreset::Ips30;
                cfg.formulation = TapeFormulation::TypeFourMetal;
                cfg.wet_mix = 0.7;
            }
            TapePreset::LoFiCassette => {
                cfg.drive = 3.2;
                cfg.saturation = 0.85;
                cfg.width_a = 0.3;
                cfg.pinning_k = 1.1;
                cfg.reversibility_c = 0.18;
                cfg.hysteresis_depth = 0.95;
                cfg.bias_level = 0.32;
                cfg.bias_mod_depth = 0.28;
                cfg.bias_mod_rate_hz = 2.8;
                cfg.bias_mod_waveform = BiasModWaveform::Triangle;
                cfg.head_pre_emphasis_db = 4.0;
                cfg.head_de_emphasis_db = -8.5;
                cfg.head_corner_freq_hz = TapeSpeedPreset::Ips3_75.head_corner_hz();
                cfg.speed_preset = TapeSpeedPreset::Ips3_75;
                cfg.formulation = TapeFormulation::TypeOneFerric;
                cfg.wet_mix = 1.0;
            }
            TapePreset::PunchyVocalTape => {
                cfg.drive = 2.4;
                cfg.saturation = 1.05;
                cfg.width_a = 0.42;
                cfg.pinning_k = 0.6;
                cfg.reversibility_c = 0.3;
                cfg.hysteresis_depth = 0.82;
                cfg.bias_level = 0.18;
                cfg.bias_mod_depth = 0.03;
                cfg.head_pre_emphasis_db = 4.2;
                cfg.head_de_emphasis_db = -3.2;
                cfg.head_corner_freq_hz = TapeSpeedPreset::Ips7_5.head_corner_hz();
                cfg.speed_preset = TapeSpeedPreset::Ips7_5;
                cfg.formulation = TapeFormulation::TypeTwoChrome;
                cfg.wet_mix = 0.9;
            }
        }
        let max_corner = (sample_rate_hz * 0.45).min(MAX_HEAD_CORNER_HZ);
        if cfg.head_corner_freq_hz > max_corner {
            cfg.head_corner_freq_hz = max_corner;
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), TapeHysteresisError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeHysteresisError::InvalidSampleRate);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_GAIN_DB
            || self.input_gain_db > MAX_GAIN_DB
        {
            return Err(TapeHysteresisError::InvalidInputGainDb);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(TapeHysteresisError::InvalidOutputGainDb);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(TapeHysteresisError::InvalidDrive);
        }
        if !self.saturation.is_finite()
            || self.saturation < MIN_SATURATION
            || self.saturation > MAX_SATURATION
        {
            return Err(TapeHysteresisError::InvalidSaturation);
        }
        if !self.width_a.is_finite() || self.width_a < MIN_WIDTH_A || self.width_a > MAX_WIDTH_A {
            return Err(TapeHysteresisError::InvalidWidth);
        }
        if !self.pinning_k.is_finite()
            || self.pinning_k < MIN_PINNING_K
            || self.pinning_k > MAX_PINNING_K
        {
            return Err(TapeHysteresisError::InvalidPinningFactor);
        }
        if !self.reversibility_c.is_finite()
            || self.reversibility_c < MIN_REVERSIBILITY_C
            || self.reversibility_c > MAX_REVERSIBILITY_C
        {
            return Err(TapeHysteresisError::InvalidReversibility);
        }
        if !self.domain_coupling_alpha.is_finite()
            || self.domain_coupling_alpha < MIN_COUPLING_ALPHA
            || self.domain_coupling_alpha > MAX_COUPLING_ALPHA
        {
            return Err(TapeHysteresisError::InvalidDomainCoupling);
        }
        if !self.hysteresis_depth.is_finite()
            || self.hysteresis_depth < 0.0
            || self.hysteresis_depth > 1.0
        {
            return Err(TapeHysteresisError::InvalidHysteresisDepth);
        }
        if !self.bias_level.is_finite()
            || self.bias_level < MIN_BIAS_LEVEL
            || self.bias_level > MAX_BIAS_LEVEL
        {
            return Err(TapeHysteresisError::InvalidBiasLevel);
        }
        if !self.bias_mod_depth.is_finite()
            || self.bias_mod_depth < 0.0
            || self.bias_mod_depth > 1.0
        {
            return Err(TapeHysteresisError::InvalidBiasModDepth);
        }
        if !self.bias_mod_rate_hz.is_finite()
            || self.bias_mod_rate_hz < MIN_BIAS_MOD_RATE_HZ
            || self.bias_mod_rate_hz > MAX_BIAS_MOD_RATE_HZ
        {
            return Err(TapeHysteresisError::InvalidBiasModRateHz);
        }
        if self.substeps < MIN_SUBSTEPS || self.substeps > MAX_SUBSTEPS {
            return Err(TapeHysteresisError::InvalidSubsteps);
        }
        if !self.head_pre_emphasis_db.is_finite()
            || self.head_pre_emphasis_db < MIN_HEAD_SHELF_DB
            || self.head_pre_emphasis_db > MAX_HEAD_SHELF_DB
        {
            return Err(TapeHysteresisError::InvalidHeadPreEmphasisDb);
        }
        if !self.head_de_emphasis_db.is_finite()
            || self.head_de_emphasis_db < MIN_HEAD_SHELF_DB
            || self.head_de_emphasis_db > MAX_HEAD_SHELF_DB
        {
            return Err(TapeHysteresisError::InvalidHeadDeEmphasisDb);
        }
        let max_corner = (self.sample_rate_hz * 0.48).min(MAX_HEAD_CORNER_HZ);
        if !self.head_corner_freq_hz.is_finite()
            || self.head_corner_freq_hz < MIN_HEAD_CORNER_HZ
            || self.head_corner_freq_hz > max_corner
        {
            return Err(TapeHysteresisError::InvalidHeadCornerFreqHz);
        }
        if !self.dc_block_cutoff_hz.is_finite()
            || self.dc_block_cutoff_hz < MIN_DC_BLOCK_HZ
            || self.dc_block_cutoff_hz > MAX_DC_BLOCK_HZ
        {
            return Err(TapeHysteresisError::InvalidDcBlockCutoffHz);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(TapeHysteresisError::InvalidWetMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeTelemetry {
    pub processed_frames: u64,
    pub denormals_flushed: u64,
    pub non_finite_sanitized: u64,
    pub saturation_clips: u64,
    pub peak_output: f64,
    pub last_magnetization_left: f64,
    pub last_magnetization_right: f64,
    pub last_bias_current: f64,
    pub fingerprint_u64: u64,
}

impl Default for TapeTelemetry {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            denormals_flushed: 0,
            non_finite_sanitized: 0,
            saturation_clips: 0,
            peak_output: 0.0,
            last_magnetization_left: 0.0,
            last_magnetization_right: 0.0,
            last_bias_current: 0.0,
            fingerprint_u64: FNV_OFFSET_BASIS,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate_hz: f64, time_ms: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: smoothing_coeff(sample_rate_hz, time_ms),
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn set_time(&mut self, sample_rate_hz: f64, time_ms: f64) {
        self.coeff = smoothing_coeff(sample_rate_hz, time_ms);
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        if abs_f64(self.target - self.current) < DENORMAL_FLOOR {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct HighShelfBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl HighShelfBiquad {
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

    fn update(&mut self, sample_rate_hz: f64, freq_hz: f64, gain_db: f64) {
        if abs_f64(gain_db) < 1.0e-6 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let clamped_freq = clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.48);
        let a_lin = pow10_f64(gain_db / 40.0);
        let w0 = TAU * clamped_freq / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let slope = 1.0;
        let alpha_sq_term = (a_lin + 1.0 / a_lin) * (1.0 / slope - 1.0) + 2.0;
        let alpha = (sin_w0 * 0.5) * sqrt_f64(max_f64(alpha_sq_term, 0.0));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_lin) * alpha;

        let b0 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0);
        let b2 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0);
        let a2 = (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha;

        let inv_a0 = if abs_f64(a0) > 1.0e-12 { 1.0 / a0 } else { 1.0 };
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64, non_finite: &mut u64, denormals: &mut u64) -> f64 {
        let y = self.b0 * x + self.z1;
        let next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1 = sanitize_sample(next_z1, non_finite, denormals);
        self.z2 = sanitize_sample(next_z2, non_finite, denormals);
        sanitize_sample(y, non_finite, denormals)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        Self {
            r: dc_blocker_pole(sample_rate_hz, cutoff_hz),
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        self.r = dc_blocker_pole(sample_rate_hz, cutoff_hz);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, x: f64, non_finite: &mut u64, denormals: &mut u64) -> f64 {
        let y = x - self.x1 + self.r * self.y1;
        let y_clean = sanitize_sample(y, non_finite, denormals);
        self.x1 = sanitize_sample(x, non_finite, denormals);
        self.y1 = y_clean;
        y_clean
    }
}

#[derive(Debug, Clone, Copy)]
struct BiasModulator {
    phase: f64,
}

impl BiasModulator {
    fn new() -> Self {
        Self { phase: 0.0 }
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    fn step(
        &mut self,
        sample_rate_hz: f64,
        rate_hz: f64,
        depth: f64,
        base_bias: f64,
        waveform: BiasModWaveform,
    ) -> f64 {
        let inc = clamp_f64(rate_hz / sample_rate_hz, 0.0, 0.25);
        let lfo = match waveform {
            BiasModWaveform::Static => 0.0,
            BiasModWaveform::Sine => {
                let (s, _) = sin_cos_f64(self.phase * TAU);
                s
            }
            BiasModWaveform::Triangle => {
                let p = self.phase;
                if p < 0.25 {
                    p * 4.0
                } else if p < 0.75 {
                    2.0 - p * 4.0
                } else {
                    p * 4.0 - 4.0
                }
            }
        };
        self.phase += inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        clamp_f64(base_bias + depth * 0.35 * lfo, -1.5, 1.5)
    }
}

#[derive(Debug, Clone, Copy)]
struct JilesAthertonCore {
    magnetization: f64,
    prev_field: f64,
}

impl JilesAthertonCore {
    fn new() -> Self {
        Self {
            magnetization: 0.0,
            prev_field: 0.0,
        }
    }

    fn reset(&mut self) {
        self.magnetization = 0.0;
        self.prev_field = 0.0;
    }

    fn dm_dh(m: f64, h: f64, dh: f64, m_s: f64, a: f64, k: f64, c: f64, alpha: f64) -> f64 {
        let h_eff = h + alpha * m;
        let x = clamp_f64(h_eff / a, -20.0, 20.0);
        let m_an = m_s * langevin_f64(x);
        let l_prime = langevin_deriv_f64(x);
        let dm_an_base = (m_s / a) * l_prime;
        let denom_an = max_f64(1.0 - alpha * dm_an_base, 0.05);
        let dm_an_dh = dm_an_base / denom_an;

        let diff = m_an - m;
        let delta_sign = if dh >= 0.0 { 1.0 } else { -1.0 };
        let pinning_denom = delta_sign * k - alpha * diff;
        let safe_denom = if abs_f64(pinning_denom) < 0.02 {
            if pinning_denom >= 0.0 { 0.02 } else { -0.02 }
        } else {
            pinning_denom
        };
        let dm_irr_dh = if diff * dh > 0.0 {
            clamp_f64(diff / safe_denom, 0.0, 12.0)
        } else {
            0.0
        };

        clamp_f64((1.0 - c) * dm_irr_dh + c * dm_an_dh, 0.0, 12.0)
    }

    fn step_sub(
        m: f64,
        h0: f64,
        dh: f64,
        m_s: f64,
        a: f64,
        k: f64,
        c: f64,
        alpha: f64,
        mode: IntegratorMode,
    ) -> f64 {
        let next_m = match mode {
            IntegratorMode::SemiImplicitEuler => {
                let slope = Self::dm_dh(m, h0 + 0.5 * dh, dh, m_s, a, k, c, alpha);
                m + dh * slope
            }
            IntegratorMode::MidpointRk2 => {
                let k1 = Self::dm_dh(m, h0, dh, m_s, a, k, c, alpha);
                let m_mid = m + 0.5 * dh * k1;
                let k2 = Self::dm_dh(m_mid, h0 + 0.5 * dh, dh, m_s, a, k, c, alpha);
                m + dh * k2
            }
            IntegratorMode::RungeKutta4 => {
                let k1 = Self::dm_dh(m, h0, dh, m_s, a, k, c, alpha);
                let k2 = Self::dm_dh(m + 0.5 * dh * k1, h0 + 0.5 * dh, dh, m_s, a, k, c, alpha);
                let k3 = Self::dm_dh(m + 0.5 * dh * k2, h0 + 0.5 * dh, dh, m_s, a, k, c, alpha);
                let k4 = Self::dm_dh(m + dh * k3, h0 + dh, dh, m_s, a, k, c, alpha);
                m + (dh / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4)
            }
        };
        let bound = m_s * 1.15;
        clamp_f64(next_m, -bound, bound)
    }

    fn process(
        &mut self,
        target_field: f64,
        m_s: f64,
        a: f64,
        k: f64,
        c: f64,
        alpha: f64,
        substeps: usize,
        mode: IntegratorMode,
        non_finite: &mut u64,
        denormals: &mut u64,
    ) -> f64 {
        let total_dh = target_field - self.prev_field;
        let steps = substeps.clamp(MIN_SUBSTEPS, MAX_SUBSTEPS);
        let sub_dh = total_dh / (steps as f64);
        let mut m = self.magnetization;
        let mut h = self.prev_field;
        for _ in 0..steps {
            m = Self::step_sub(m, h, sub_dh, m_s, a, k, c, alpha, mode);
            h += sub_dh;
        }
        self.magnetization = sanitize_sample(m, non_finite, denormals);
        self.prev_field = sanitize_sample(target_field, non_finite, denormals);
        self.magnetization
    }
}

#[derive(Debug, Clone, Copy)]
struct TapeChannelState {
    pre_emphasis: HighShelfBiquad,
    hysteresis: JilesAthertonCore,
    de_emphasis: HighShelfBiquad,
    dc_blocker: DcBlocker,
}

impl TapeChannelState {
    fn new(sample_rate_hz: f64, cfg: &TapeHysteresisConfig) -> Self {
        let mut pre = HighShelfBiquad::new();
        let mut de = HighShelfBiquad::new();
        pre.update(
            sample_rate_hz,
            cfg.head_corner_freq_hz,
            cfg.head_pre_emphasis_db,
        );
        de.update(
            sample_rate_hz,
            cfg.head_corner_freq_hz,
            cfg.head_de_emphasis_db,
        );
        Self {
            pre_emphasis: pre,
            hysteresis: JilesAthertonCore::new(),
            de_emphasis: de,
            dc_blocker: DcBlocker::new(sample_rate_hz, cfg.dc_block_cutoff_hz),
        }
    }

    fn update_filters(&mut self, cfg: &TapeHysteresisConfig) {
        self.pre_emphasis.update(
            cfg.sample_rate_hz,
            cfg.head_corner_freq_hz,
            cfg.head_pre_emphasis_db,
        );
        self.de_emphasis.update(
            cfg.sample_rate_hz,
            cfg.head_corner_freq_hz,
            cfg.head_de_emphasis_db,
        );
        self.dc_blocker
            .update(cfg.sample_rate_hz, cfg.dc_block_cutoff_hz);
    }

    fn reset(&mut self) {
        self.pre_emphasis.reset();
        self.hysteresis.reset();
        self.de_emphasis.reset();
        self.dc_blocker.reset();
    }

    fn process_sample(
        &mut self,
        input: f64,
        drive: f64,
        bias_current: f64,
        cfg: &TapeHysteresisConfig,
        non_finite: &mut u64,
        denormals: &mut u64,
        clips: &mut u64,
    ) -> f64 {
        let pre = self.pre_emphasis.process(input, non_finite, denormals);
        let biased_field = pre * drive + bias_current * 0.25;
        let mag = self.hysteresis.process(
            biased_field,
            cfg.saturation,
            cfg.width_a,
            cfg.pinning_k,
            cfg.reversibility_c,
            cfg.domain_coupling_alpha,
            cfg.substeps,
            cfg.integrator_mode,
            non_finite,
            denormals,
        );
        let normalized_mag = mag / max_f64(cfg.saturation, MIN_SATURATION);
        let linear_shaped = tanh_f64(pre * drive * 0.65);
        let blended =
            cfg.hysteresis_depth * normalized_mag + (1.0 - cfg.hysteresis_depth) * linear_shaped;
        let de = self.de_emphasis.process(blended, non_finite, denormals);
        let blocked = self.dc_blocker.process(de, non_finite, denormals);
        if abs_f64(blocked) > 1.0 {
            *clips = clips.saturating_add(1);
        }
        sanitize_sample(blocked, non_finite, denormals)
    }
}

#[derive(Debug, Clone)]
pub struct TapeHysteresisProcessor {
    config: TapeHysteresisConfig,
    left: TapeChannelState,
    right: TapeChannelState,
    bias_mod: BiasModulator,
    input_gain_smoother: OnePoleSmoother,
    output_gain_smoother: OnePoleSmoother,
    drive_smoother: OnePoleSmoother,
    wet_mix_smoother: OnePoleSmoother,
    bias_smoother: OnePoleSmoother,
    telemetry: TapeTelemetry,
}

impl TapeHysteresisProcessor {
    pub fn new(config: TapeHysteresisConfig) -> Result<Self, TapeHysteresisError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        Ok(Self {
            left: TapeChannelState::new(sr, &config),
            right: TapeChannelState::new(sr, &config),
            bias_mod: BiasModulator::new(),
            input_gain_smoother: OnePoleSmoother::new(db_to_linear(config.input_gain_db), sr, 6.0),
            output_gain_smoother: OnePoleSmoother::new(
                db_to_linear(config.output_gain_db),
                sr,
                6.0,
            ),
            drive_smoother: OnePoleSmoother::new(config.drive, sr, 8.0),
            wet_mix_smoother: OnePoleSmoother::new(config.wet_mix, sr, 5.0),
            bias_smoother: OnePoleSmoother::new(config.bias_level, sr, 8.0),
            config,
            telemetry: TapeTelemetry::default(),
        })
    }

    pub fn config(&self) -> &TapeHysteresisConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TapeHysteresisConfig) -> Result<(), TapeHysteresisError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        self.input_gain_smoother.set_time(sr, 6.0);
        self.output_gain_smoother.set_time(sr, 6.0);
        self.drive_smoother.set_time(sr, 8.0);
        self.wet_mix_smoother.set_time(sr, 5.0);
        self.bias_smoother.set_time(sr, 8.0);
        self.input_gain_smoother
            .set_target(db_to_linear(config.input_gain_db));
        self.output_gain_smoother
            .set_target(db_to_linear(config.output_gain_db));
        self.drive_smoother.set_target(config.drive);
        self.wet_mix_smoother.set_target(config.wet_mix);
        self.bias_smoother.set_target(config.bias_level);
        self.config = config;
        self.left.update_filters(&self.config);
        self.right.update_filters(&self.config);
        Ok(())
    }

    pub fn snap_smoothing(&mut self) {
        self.input_gain_smoother.snap();
        self.output_gain_smoother.snap();
        self.drive_smoother.snap();
        self.wet_mix_smoother.snap();
        self.bias_smoother.snap();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.bias_mod.reset();
        self.snap_smoothing();
        self.telemetry = TapeTelemetry::default();
    }

    pub fn telemetry(&self) -> TapeTelemetry {
        self.telemetry
    }

    pub fn state_fingerprint(&self) -> u64 {
        self.telemetry.fingerprint_u64
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let (out_l, _) = self.process_sample_stereo(input, input);
        out_l
    }

    pub fn process_sample_stereo(&mut self, in_left: f64, in_right: f64) -> (f64, f64) {
        let mut non_finite = self.telemetry.non_finite_sanitized;
        let mut denormals = self.telemetry.denormals_flushed;
        let mut clips = self.telemetry.saturation_clips;

        let dry_l = sanitize_sample(in_left, &mut non_finite, &mut denormals);
        let dry_r = sanitize_sample(in_right, &mut non_finite, &mut denormals);

        let in_gain = self.input_gain_smoother.next();
        let out_gain = self.output_gain_smoother.next();
        let drive = self.drive_smoother.next();
        let wet_mix = self.wet_mix_smoother.next();
        let base_bias = self.bias_smoother.next();

        let bias_current = self.bias_mod.step(
            self.config.sample_rate_hz,
            self.config.bias_mod_rate_hz,
            self.config.bias_mod_depth,
            base_bias,
            self.config.bias_mod_waveform,
        );

        let (out_l, out_r) = if self.config.bypass {
            (dry_l, dry_r)
        } else {
            let scaled_l = dry_l * in_gain;
            let scaled_r = dry_r * in_gain;
            let wet_l = self.left.process_sample(
                scaled_l,
                drive,
                bias_current,
                &self.config,
                &mut non_finite,
                &mut denormals,
                &mut clips,
            );
            let wet_r = self.right.process_sample(
                scaled_r,
                drive,
                bias_current,
                &self.config,
                &mut non_finite,
                &mut denormals,
                &mut clips,
            );
            let mixed_l = (dry_l * (1.0 - wet_mix) + wet_l * wet_mix) * out_gain;
            let mixed_r = (dry_r * (1.0 - wet_mix) + wet_r * wet_mix) * out_gain;
            (
                sanitize_sample(mixed_l, &mut non_finite, &mut denormals),
                sanitize_sample(mixed_r, &mut non_finite, &mut denormals),
            )
        };

        let peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        self.telemetry.non_finite_sanitized = non_finite;
        self.telemetry.denormals_flushed = denormals;
        self.telemetry.saturation_clips = clips;
        if peak > self.telemetry.peak_output {
            self.telemetry.peak_output = peak;
        }
        self.telemetry.last_magnetization_left = self.left.hysteresis.magnetization;
        self.telemetry.last_magnetization_right = self.right.hysteresis.magnetization;
        self.telemetry.last_bias_current = bias_current;
        let mut h = self.telemetry.fingerprint_u64;
        h = fnv1a_update_f64(h, out_l);
        h = fnv1a_update_f64(h, out_r);
        self.telemetry.fingerprint_u64 = h;

        (out_l, out_r)
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), TapeHysteresisError> {
        if input.len() != output.len() {
            return Err(TapeHysteresisError::BufferLengthMismatch);
        }
        for i in 0..input.len() {
            output[i] = self.process_sample_mono(input[i]);
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), TapeHysteresisError> {
        if in_left.len() != in_right.len()
            || in_left.len() != out_left.len()
            || in_left.len() != out_right.len()
        {
            return Err(TapeHysteresisError::BufferLengthMismatch);
        }
        for i in 0..in_left.len() {
            let (l, r) = self.process_sample_stereo(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<(), TapeHysteresisError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(TapeHysteresisError::ChannelCountMismatch);
        }
        let mut i = 0;
        while i < buffer.len() {
            let (l, r) = self.process_sample_stereo(buffer[i], buffer[i + 1]);
            buffer[i] = l;
            buffer[i + 1] = r;
            i += 2;
        }
        Ok(())
    }
}

fn smoothing_coeff(sample_rate_hz: f64, time_ms: f64) -> f64 {
    let safe_sr = max_f64(sample_rate_hz, 1.0);
    let safe_ms = max_f64(time_ms, 0.05);
    let tau_samples = safe_sr * (safe_ms * 0.001);
    clamp_f64(1.0 - exp_f64(-1.0 / tau_samples), 0.0001, 1.0)
}

fn dc_blocker_pole(sample_rate_hz: f64, cutoff_hz: f64) -> f64 {
    let safe_sr = max_f64(sample_rate_hz, 1.0);
    let safe_fc = clamp_f64(cutoff_hz, 1.0, safe_sr * 0.25);
    clamp_f64(exp_f64(-TAU * safe_fc / safe_sr), 0.8, 0.9999)
}

fn sanitize_sample(value: f64, non_finite: &mut u64, denormals: &mut u64) -> f64 {
    if !value.is_finite() {
        *non_finite = non_finite.saturating_add(1);
        return 0.0;
    }
    if value == 0.0 {
        return 0.0;
    }
    if abs_f64(value) < DENORMAL_FLOOR {
        *denormals = denormals.saturating_add(1);
        return 0.0;
    }
    value
}

fn round_nearest_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 0.0 {
        ((x + 0.5) as i64) as f64
    } else {
        ((x - 0.5) as i64) as f64
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = x;
    if y > 1.0 {
        y *= 0.5;
    }
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (y + x / y);
        if abs_f64(next - y) <= 1.0e-15 * max_f64(1.0, abs_f64(next)) {
            return next;
        }
        y = next;
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { 1.0e300 } else { 0.0 };
    }
    let xc = clamp_f64(x, -700.0, 700.0);
    let k_f = round_nearest_f64(xc / LN_2);
    let k = k_f as i32;
    let r = xc - k_f * LN_2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r2 * r * (1.0 / 6.0)
        + r2 * r2 * (1.0 / 24.0)
        + r2 * r2 * r * (1.0 / 120.0)
        + r2 * r2 * r2 * (1.0 / 720.0)
        + r2 * r2 * r2 * r * (1.0 / 5040.0);
    scale_pow2(poly, k)
}

fn scale_pow2(mut val: f64, exp: i32) -> f64 {
    if exp == 0 {
        return val;
    }
    let mut e = if exp < 0 { -exp } else { exp };
    let mut factor = if exp < 0 { 0.5 } else { 2.0 };
    while e > 0 {
        if (e & 1) != 0 {
            val *= factor;
        }
        factor *= factor;
        e >>= 1;
    }
    val
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn coth_f64(x: f64) -> f64 {
    let t = tanh_f64(x);
    if abs_f64(t) < 1.0e-12 {
        if t >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        1.0 / t
    }
}

fn langevin_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax < 0.08 {
        let x2 = x * x;
        return x * (1.0 / 3.0 - x2 * (1.0 / 45.0 - x2 * (2.0 / 945.0)));
    }
    coth_f64(x) - 1.0 / x
}

fn langevin_deriv_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax < 0.08 {
        let x2 = x * x;
        return 1.0 / 3.0 - x2 * (1.0 / 15.0 - x2 * (2.0 / 189.0));
    }
    let t = tanh_f64(x);
    let inv_t = if abs_f64(t) < 1.0e-12 {
        return 1.0 / 3.0;
    } else {
        1.0 / t
    };
    let csch_sq = inv_t * inv_t - 1.0;
    let inv_x_sq = 1.0 / (x * x);
    clamp_f64(inv_x_sq - csch_sq, 0.0, 1.0 / 3.0)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let mut t = x;
    if !t.is_finite() {
        return (0.0, 1.0);
    }
    let wraps = round_nearest_f64(t / TAU);
    t -= wraps * TAU;
    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if t > PI * 0.5 {
        t = PI - t;
        sign_c = -1.0;
    } else if t < -PI * 0.5 {
        t = -PI - t;
        sign_c = -1.0;
    }
    if t < 0.0 {
        t = -t;
        sign_s = -1.0;
    }
    let t2 = t * t;
    let s = t
        * (1.0
            - t2 * (1.0 / 6.0)
                * (1.0
                    - t2 * (1.0 / 20.0) * (1.0 - t2 * (1.0 / 42.0) * (1.0 - t2 * (1.0 / 72.0)))));
    let c = 1.0
        - t2 * 0.5
            * (1.0 - t2 * (1.0 / 12.0) * (1.0 - t2 * (1.0 / 30.0) * (1.0 - t2 * (1.0 / 56.0))));
    (s * sign_s, c * sign_c)
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_u64(hash, normalized.to_bits())
}
