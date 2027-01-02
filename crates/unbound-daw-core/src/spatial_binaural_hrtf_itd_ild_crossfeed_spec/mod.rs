use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_HEAD_RADIUS_METERS: f64 = 0.0875;
const MIN_HEAD_RADIUS_METERS: f64 = 0.065;
const MAX_HEAD_RADIUS_METERS: f64 = 0.115;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 360.0;

const MIN_SAMPLE_RATE_HZ: u32 = 22_050;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

const DEFAULT_BROWN_DUDA_ALPHA_MIN: f64 = 0.1;
const DEFAULT_BROWN_DUDA_THETA_MIN_DEG: f64 = 150.0;

const MIN_SPEAKER_ANGLE_DEG: f64 = 15.0;
const MAX_SPEAKER_ANGLE_DEG: f64 = 60.0;

const MIN_CROSSFEED_CUTOFF_HZ: f64 = 200.0;
const MAX_CROSSFEED_CUTOFF_HZ: f64 = 3_000.0;

const MIN_CROSSFEED_ATTENUATION_DB: f64 = -24.0;
const MAX_CROSSFEED_ATTENUATION_DB: f64 = -1.0;

const MAX_EQ_BANDS: usize = 16;
const MIN_EQ_Q: f64 = 0.1;
const MAX_EQ_Q: f64 = 24.0;
const MIN_EQ_GAIN_DB: f64 = -24.0;
const MAX_EQ_GAIN_DB: f64 = 24.0;

const DENORMAL_FLOOR: f64 = 1.0e-20;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinauralSpecError {
    InvalidSampleRate { sample_rate_hz: u32 },
    NonFiniteParameter { field_zh: &'static str },
    HeadRadiusOutOfRange { radius_meters: i64 },
    SpeedOfSoundOutOfRange { speed_mps: i64 },
    AzimuthOutOfRange { azimuth_millideg: i64 },
    ElevationOutOfRange { elevation_millideg: i64 },
    BrownDudaAlphaOutOfRange,
    BrownDudaThetaMinOutOfRange,
    VirtualSpeakerAngleOutOfRange,
    CrossfeedCutoffOutOfRange,
    CrossfeedAttenuationOutOfRange,
    TooManyEqBands { count: usize, max_allowed: usize },
    EqFrequencyAboveNyquist { band_id: u32 },
    EqQOutOfRange { band_id: u32 },
    EqGainOutOfRange { band_id: u32 },
}

impl BinauralSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率 {sample_rate_hz} Hz 超出有效范围（允许 {MIN_SAMPLE_RATE_HZ} Hz 至 {MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::NonFiniteParameter { field_zh } => {
                format!("参数「{field_zh}」包含非法浮点值（NaN 或无穷大）")
            }
            Self::HeadRadiusOutOfRange { .. } => {
                "球面头模半径超出人体声学有效范围（允许 0.065 米至 0.115 米）".to_string()
            }
            Self::SpeedOfSoundOutOfRange { .. } => {
                "空气声速超出有效范围（允许 300.0 米/秒至 360.0 米/秒）".to_string()
            }
            Self::AzimuthOutOfRange { .. } => {
                "声源水平方位角超出有效范围（允许 -180.0 度至 180.0 度）".to_string()
            }
            Self::ElevationOutOfRange { .. } => {
                "声源仰角超出有效范围（允许 -90.0 度至 90.0 度）".to_string()
            }
            Self::BrownDudaAlphaOutOfRange => {
                "Brown-Duda 头影最小衰减系数 alpha_min 超出有效范围（允许 0.02 至 0.50）"
                    .to_string()
            }
            Self::BrownDudaThetaMinOutOfRange => {
                "Brown-Duda 头影最深遮蔽角 theta_min 超出有效范围（允许 120.0 度至 180.0 度）"
                    .to_string()
            }
            Self::VirtualSpeakerAngleOutOfRange => {
                "虚拟监听音箱夹角超出有效范围（允许 15.0 度至 60.0 度）".to_string()
            }
            Self::CrossfeedCutoffOutOfRange => {
                "自然串音低通截止频率超出有效范围（允许 200.0 Hz 至 3000.0 Hz）".to_string()
            }
            Self::CrossfeedAttenuationOutOfRange => {
                "自然串音衰减量超出有效范围（允许 -24.0 dB 至 -1.0 dB）".to_string()
            }
            Self::TooManyEqBands { count, max_allowed } => {
                format!("弥散场均衡频段数量为 {count}，超出上限 {max_allowed}")
            }
            Self::EqFrequencyAboveNyquist { band_id } => {
                format!("弥散场均衡频段 #{band_id} 中心频率非法或超过奈奎斯特安全上限")
            }
            Self::EqQOutOfRange { band_id } => {
                format!("弥散场均衡频段 #{band_id} 品质因数 Q 超出有效范围（允许 0.1 至 24.0）")
            }
            Self::EqGainOutOfRange { band_id } => {
                format!("弥散场均衡频段 #{band_id} 增益超出有效范围（允许 -24.0 dB 至 +24.0 dB）")
            }
        }
    }
}

impl fmt::Display for BinauralSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for BinauralSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinauralDiagnostic {
    pub code: &'static str,
    pub severity: DiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalHeadModel {
    pub head_radius_meters: f64,
    pub speed_of_sound_mps: f64,
    pub brown_duda_alpha_min: f64,
    pub brown_duda_theta_min_deg: f64,
}

impl Default for SphericalHeadModel {
    fn default() -> Self {
        Self {
            head_radius_meters: DEFAULT_HEAD_RADIUS_METERS,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            brown_duda_alpha_min: DEFAULT_BROWN_DUDA_ALPHA_MIN,
            brown_duda_theta_min_deg: DEFAULT_BROWN_DUDA_THETA_MIN_DEG,
        }
    }
}

impl SphericalHeadModel {
    pub fn validate(&self) -> Result<(), BinauralSpecError> {
        ensure_finite(self.head_radius_meters, "球面头模半径")?;
        ensure_finite(self.speed_of_sound_mps, "空气声速")?;
        ensure_finite(self.brown_duda_alpha_min, "头影最小衰减系数")?;
        ensure_finite(self.brown_duda_theta_min_deg, "头影最深遮蔽角")?;

        if !(MIN_HEAD_RADIUS_METERS..=MAX_HEAD_RADIUS_METERS).contains(&self.head_radius_meters) {
            return Err(BinauralSpecError::HeadRadiusOutOfRange {
                radius_meters: (self.head_radius_meters * 1000.0).round() as i64,
            });
        }
        if !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&self.speed_of_sound_mps) {
            return Err(BinauralSpecError::SpeedOfSoundOutOfRange {
                speed_mps: (self.speed_of_sound_mps * 10.0).round() as i64,
            });
        }
        if !(0.02..=0.50).contains(&self.brown_duda_alpha_min) {
            return Err(BinauralSpecError::BrownDudaAlphaOutOfRange);
        }
        if !(120.0..=180.0).contains(&self.brown_duda_theta_min_deg) {
            return Err(BinauralSpecError::BrownDudaThetaMinOutOfRange);
        }
        Ok(())
    }

    pub fn head_cutoff_rad_per_sec(&self) -> f64 {
        self.speed_of_sound_mps / self.head_radius_meters
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarDelayPlan {
    pub total_delay_samples: f64,
    pub integer_delay_samples: usize,
    pub fractional_delay_samples: f64,
    pub lagrange4_coeffs: [f64; 5],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WoodworthItdResult {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub lateral_angle_rad: f64,
    pub itd_seconds: f64,
    pub itd_milliseconds: f64,
    pub itd_samples: f64,
    pub left_ear: EarDelayPlan,
    pub right_ear: EarDelayPlan,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FirstOrderFilterCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub a1: f64,
}

impl FirstOrderFilterCoeffs {
    pub fn magnitude_at_hz(&self, freq_hz: f64, sample_rate_hz: u32) -> f64 {
        let omega = 2.0 * PI * freq_hz / f64::from(sample_rate_hz);
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let num_re = self.b0 + self.b1 * cos_w;
        let num_im = -self.b1 * sin_w;
        let den_re = 1.0 + self.a1 * cos_w;
        let den_im = -self.a1 * sin_w;
        let num_mag = (num_re * num_re + num_im * num_im).sqrt();
        let den_mag = (den_re * den_re + den_im * den_im).sqrt().max(1.0e-12);
        flush_denormal(num_mag / den_mag)
    }

    pub fn complex_response_at_hz(&self, freq_hz: f64, sample_rate_hz: u32) -> (f64, f64) {
        let omega = 2.0 * PI * freq_hz / f64::from(sample_rate_hz);
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let num_re = self.b0 + self.b1 * cos_w;
        let num_im = -self.b1 * sin_w;
        let den_re = 1.0 + self.a1 * cos_w;
        let den_im = -self.a1 * sin_w;
        let denom = (den_re * den_re + den_im * den_im).max(1.0e-18);
        let re = (num_re * den_re + num_im * den_im) / denom;
        let im = (num_im * den_re - num_re * den_im) / denom;
        (flush_denormal(re), flush_denormal(im))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrownDudaIldResult {
    pub left_incidence_deg: f64,
    pub right_incidence_deg: f64,
    pub left_alpha: f64,
    pub right_alpha: f64,
    pub left_filter: FirstOrderFilterCoeffs,
    pub right_filter: FirstOrderFilterCoeffs,
    pub band_ild_db: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VirtualSpeakerAngle {
    StandardStereo30,
    WideStage45,
    CustomDeg(f64),
}

impl VirtualSpeakerAngle {
    pub fn degrees(&self) -> f64 {
        match self {
            Self::StandardStereo30 => 30.0,
            Self::WideStage45 => 45.0,
            Self::CustomDeg(deg) => *deg,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StandardStereo30 => "标准正三角立体声 ±30°",
            Self::WideStage45 => "宽声场监听 ±45°",
            Self::CustomDeg(_) => "自定义虚拟音箱角度",
        }
    }

    pub fn validate(&self) -> Result<(), BinauralSpecError> {
        let deg = self.degrees();
        ensure_finite(deg, "虚拟监听音箱夹角")?;
        if !(MIN_SPEAKER_ANGLE_DEG..=MAX_SPEAKER_ANGLE_DEG).contains(&deg) {
            return Err(BinauralSpecError::VirtualSpeakerAngleOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfeedPreset {
    Off,
    SubtleMeier,
    NaturalBauer,
    StudioReference,
}

impl CrossfeedPreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭自然串音",
            Self::SubtleMeier => "柔和自然串音（Meier 风格）",
            Self::NaturalBauer => "标准双耳串音（Bauer 风格）",
            Self::StudioReference => "控制室参考串音（近场监听）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfeedConfig {
    pub preset: CrossfeedPreset,
    pub virtual_speaker_angle: VirtualSpeakerAngle,
    pub lowpass_cutoff_hz: f64,
    pub cross_attenuation_db: f64,
    pub enable_low_freq_compensation: bool,
}

impl CrossfeedConfig {
    pub fn from_preset(preset: CrossfeedPreset, angle: VirtualSpeakerAngle) -> Self {
        match preset {
            CrossfeedPreset::Off => Self {
                preset,
                virtual_speaker_angle: angle,
                lowpass_cutoff_hz: 700.0,
                cross_attenuation_db: -12.0,
                enable_low_freq_compensation: true,
            },
            CrossfeedPreset::SubtleMeier => Self {
                preset,
                virtual_speaker_angle: angle,
                lowpass_cutoff_hz: 650.0,
                cross_attenuation_db: -9.5,
                enable_low_freq_compensation: true,
            },
            CrossfeedPreset::NaturalBauer => Self {
                preset,
                virtual_speaker_angle: angle,
                lowpass_cutoff_hz: 700.0,
                cross_attenuation_db: -4.5,
                enable_low_freq_compensation: true,
            },
            CrossfeedPreset::StudioReference => Self {
                preset,
                virtual_speaker_angle: angle,
                lowpass_cutoff_hz: 760.0,
                cross_attenuation_db: -6.0,
                enable_low_freq_compensation: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), BinauralSpecError> {
        self.virtual_speaker_angle.validate()?;
        ensure_finite(self.lowpass_cutoff_hz, "自然串音低通截止频率")?;
        ensure_finite(self.cross_attenuation_db, "自然串音衰减量")?;
        if !(MIN_CROSSFEED_CUTOFF_HZ..=MAX_CROSSFEED_CUTOFF_HZ).contains(&self.lowpass_cutoff_hz) {
            return Err(BinauralSpecError::CrossfeedCutoffOutOfRange);
        }
        if !(MIN_CROSSFEED_ATTENUATION_DB..=MAX_CROSSFEED_ATTENUATION_DB)
            .contains(&self.cross_attenuation_db)
        {
            return Err(BinauralSpecError::CrossfeedAttenuationOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfeedMatrixSpec {
    pub active: bool,
    pub auto_bypassed_by_hrtf: bool,
    pub speaker_angle_deg: f64,
    pub direct_gain_linear: f64,
    pub cross_gain_linear: f64,
    pub cross_delay_seconds: f64,
    pub cross_delay_plan: EarDelayPlan,
    pub cross_lowpass_coeffs: FirstOrderFilterCoeffs,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn magnitude_at_hz(&self, freq_hz: f64, sample_rate_hz: u32) -> f64 {
        let omega = 2.0 * PI * freq_hz / f64::from(sample_rate_hz);
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let cos_2w = (2.0 * omega).cos();
        let sin_2w = (2.0 * omega).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;

        let num_mag = (num_re * num_re + num_im * num_im).sqrt();
        let den_mag = (den_re * den_re + den_im * den_im).sqrt().max(1.0e-12);
        flush_denormal(num_mag / den_mag)
    }

    pub fn magnitude_db_at_hz(&self, freq_hz: f64, sample_rate_hz: u32) -> f64 {
        linear_to_db(self.magnitude_at_hz(freq_hz, sample_rate_hz))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LowFreqLoudnessCompensation {
    pub enabled: bool,
    pub mono_dc_buildup_db: f64,
    pub mono_100hz_buildup_db: f64,
    pub uncorrelated_power_gain_db: f64,
    pub applied_shelf_gain_db: f64,
    pub applied_dc_linear_scale: f64,
    pub residual_mono_dc_error_db: f64,
    pub compensation_shelf_coeffs: BiquadCoeffs,
    pub mono_sum_check_db: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiffuseFieldTargetCurve {
    FlatReference,
    DiffuseFieldIso11904,
    FreeField,
    HarmanOverEar2018,
}

impl DiffuseFieldTargetCurve {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::FlatReference => "平直参考响应（无校正）",
            Self::DiffuseFieldIso11904 => "弥散场目标曲线（ISO 11904-1）",
            Self::FreeField => "自由场目标曲线（正向入射）",
            Self::HarmanOverEar2018 => "Harman 头戴式监听目标（2018）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BiquadFilterKind {
    Peaking,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffuseFieldEqBandSpec {
    pub kind: BiquadFilterKind,
    pub freq_hz: f64,
    pub q: f64,
    pub gain_db: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffuseFieldEqProfile {
    pub target_curve: DiffuseFieldTargetCurve,
    pub bands: BTreeMap<u32, DiffuseFieldEqBandSpec>,
}

impl DiffuseFieldEqProfile {
    pub fn for_target_curve(target_curve: DiffuseFieldTargetCurve) -> Self {
        let mut bands = BTreeMap::new();
        match target_curve {
            DiffuseFieldTargetCurve::FlatReference => {}
            DiffuseFieldTargetCurve::DiffuseFieldIso11904 => {
                bands.insert(
                    1,
                    DiffuseFieldEqBandSpec {
                        kind: BiquadFilterKind::Peaking,
                        freq_hz: 2_800.0,
                        q: 1.4,
                        gain_db: 2.6,
                        enabled: true,
                    },
                );
                bands.insert(
                    2,
                    DiffuseFieldEqBandSpec {
                        kind: BiquadFilterKind::Peaking,
                        freq_hz: 6_500.0,
                        q: 2.0,
                        gain_db: -1.8,
                        enabled: true,
                    },
                );
                bands.insert(
                    3,
                    DiffuseFieldEqBandSpec {
                        kind: BiquadFilterKind::HighShelf,
                        freq_hz: 10_000.0,
                        q: 0.707,
                        gain_db: -2.2,
                        enabled: true,
                    },
                );
            }
            DiffuseFieldTargetCurve::FreeField => {
                bands.insert(
                    1,
                    DiffuseFieldEqBandSpec {
                        kind: BiquadFilterKind::Peaking,
                        freq_hz: 3_000.0,
                        q: 1.3,
                        gain_db: 3.4,
                        enabled: true,
                    },
                );
                bands.insert(
                    2,
                    DiffuseFieldEqBandSpec {
                        kind: BiquadFilterKind::HighShelf,
                        freq_hz: 9_000.0,
                        q: 0.707,
                        gain_db: -1.2,
                        enabled: true,
                    },
                );
            }
            DiffuseFieldTargetCurve::HarmanOverEar2018 => {
                bands.insert(
                    1,
                    DiffuseFieldEqBandSpec {
                        kind: BiquadFilterKind::LowShelf,
                        freq_hz: 105.0,
                        q: 0.71,
                        gain_db: 3.2,
                        enabled: true,
                    },
                );
                bands.insert(
                    2,
                    DiffuseFieldEqBandSpec {
                        kind: BiquadFilterKind::Peaking,
                        freq_hz: 3_000.0,
                        q: 1.35,
                        gain_db: 2.4,
                        enabled: true,
                    },
                );
                bands.insert(
                    3,
                    DiffuseFieldEqBandSpec {
                        kind: BiquadFilterKind::HighShelf,
                        freq_hz: 10_000.0,
                        q: 0.707,
                        gain_db: -1.5,
                        enabled: true,
                    },
                );
            }
        }
        Self {
            target_curve,
            bands,
        }
    }

    pub fn validate(&self, sample_rate_hz: u32) -> Result<(), BinauralSpecError> {
        if self.bands.len() > MAX_EQ_BANDS {
            return Err(BinauralSpecError::TooManyEqBands {
                count: self.bands.len(),
                max_allowed: MAX_EQ_BANDS,
            });
        }
        let nyquist_safe = f64::from(sample_rate_hz) * 0.49;
        for (&band_id, band) in &self.bands {
            ensure_finite(band.freq_hz, "弥散场均衡中心频率")?;
            ensure_finite(band.q, "弥散场均衡品质因数")?;
            ensure_finite(band.gain_db, "弥散场均衡增益")?;
            if band.freq_hz <= 10.0 || band.freq_hz >= nyquist_safe {
                return Err(BinauralSpecError::EqFrequencyAboveNyquist { band_id });
            }
            if !(MIN_EQ_Q..=MAX_EQ_Q).contains(&band.q) {
                return Err(BinauralSpecError::EqQOutOfRange { band_id });
            }
            if !(MIN_EQ_GAIN_DB..=MAX_EQ_GAIN_DB).contains(&band.gain_db) {
                return Err(BinauralSpecError::EqGainOutOfRange { band_id });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffuseFieldEqCascade {
    pub target_curve: DiffuseFieldTargetCurve,
    pub stages: BTreeMap<u32, BiquadCoeffs>,
    pub active_band_ids: BTreeSet<u32>,
    pub recommended_preamp_db: f64,
    pub peak_boost_db: f64,
    pub response_checkpoints_db: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralHrtfCrossfeedSpec {
    pub sample_rate_hz: u32,
    pub head_model: SphericalHeadModel,
    pub binaural_hrtf_active: bool,
    pub crossfeed: CrossfeedConfig,
    pub diffuse_field_eq: DiffuseFieldEqProfile,
}

impl Default for BinauralHrtfCrossfeedSpec {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            head_model: SphericalHeadModel::default(),
            binaural_hrtf_active: true,
            crossfeed: CrossfeedConfig::from_preset(
                CrossfeedPreset::StudioReference,
                VirtualSpeakerAngle::StandardStereo30,
            ),
            diffuse_field_eq: DiffuseFieldEqProfile::for_target_curve(
                DiffuseFieldTargetCurve::DiffuseFieldIso11904,
            ),
        }
    }
}

impl BinauralHrtfCrossfeedSpec {
    pub fn validate(&self) -> Result<(), BinauralSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(BinauralSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.head_model.validate()?;
        self.crossfeed.validate()?;
        self.diffuse_field_eq.validate(self.sample_rate_hz)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralMonitoringEvaluation {
    pub sample_rate_hz: u32,
    pub itd: WoodworthItdResult,
    pub ild: BrownDudaIldResult,
    pub crossfeed: CrossfeedMatrixSpec,
    pub low_freq_compensation: LowFreqLoudnessCompensation,
    pub diffuse_field_eq: DiffuseFieldEqCascade,
    pub diagnostics: Vec<BinauralDiagnostic>,
    pub deterministic_fingerprint_fnv1a64: u64,
}

pub fn compute_woodworth_itd(
    head_model: &SphericalHeadModel,
    sample_rate_hz: u32,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<WoodworthItdResult, BinauralSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BinauralSpecError::InvalidSampleRate { sample_rate_hz });
    }
    head_model.validate()?;
    ensure_finite(azimuth_deg, "声源水平方位角")?;
    ensure_finite(elevation_deg, "声源仰角")?;
    if !(-180.0..=180.0).contains(&azimuth_deg) {
        return Err(BinauralSpecError::AzimuthOutOfRange {
            azimuth_millideg: (azimuth_deg * 1000.0).round() as i64,
        });
    }
    if !(-90.0..=90.0).contains(&elevation_deg) {
        return Err(BinauralSpecError::ElevationOutOfRange {
            elevation_millideg: (elevation_deg * 1000.0).round() as i64,
        });
    }

    let az_rad = azimuth_deg.to_radians();
    let el_rad = elevation_deg.to_radians();
    let sin_lateral = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
    let lateral_angle_rad = sin_lateral.asin();
    let abs_lat = lateral_angle_rad.abs();

    let itd_mag_sec =
        (head_model.head_radius_meters / head_model.speed_of_sound_mps) * (abs_lat + abs_lat.sin());
    let sign = if lateral_angle_rad < 0.0 {
        -1.0
    } else if lateral_angle_rad > 0.0 {
        1.0
    } else {
        0.0
    };
    let itd_seconds = flush_denormal(sign * itd_mag_sec);
    let itd_milliseconds = flush_denormal(itd_seconds * 1000.0);
    let itd_samples = flush_denormal(itd_seconds * f64::from(sample_rate_hz));

    let abs_samples = itd_samples.abs();
    let (left_delay, right_delay) = if itd_samples > 0.0 {
        (abs_samples, 0.0)
    } else if itd_samples < 0.0 {
        (0.0, abs_samples)
    } else {
        (0.0, 0.0)
    };

    Ok(WoodworthItdResult {
        azimuth_deg: normalize_zero(azimuth_deg),
        elevation_deg: normalize_zero(elevation_deg),
        lateral_angle_rad: normalize_zero(lateral_angle_rad),
        itd_seconds,
        itd_milliseconds,
        itd_samples,
        left_ear: build_ear_delay_plan(left_delay),
        right_ear: build_ear_delay_plan(right_delay),
    })
}

pub fn build_ear_delay_plan(total_delay_samples: f64) -> EarDelayPlan {
    let clamped = if total_delay_samples.is_finite() && total_delay_samples > 0.0 {
        total_delay_samples
    } else {
        0.0
    };
    let integer_delay_samples = clamped.floor() as usize;
    let fractional_delay_samples =
        flush_denormal((clamped - integer_delay_samples as f64).clamp(0.0, 1.0));
    let lagrange4_coeffs = compute_lagrange4_coeffs(fractional_delay_samples);
    EarDelayPlan {
        total_delay_samples: flush_denormal(clamped),
        integer_delay_samples,
        fractional_delay_samples,
        lagrange4_coeffs,
    }
}

pub fn compute_lagrange4_coeffs(fractional_delay: f64) -> [f64; 5] {
    let frac = fractional_delay.clamp(0.0, 1.0);
    let d = 2.0 + frac;
    let mut coeffs = [0.0_f64; 5];
    for i in 0..5 {
        let mut prod = 1.0_f64;
        for j in 0..5 {
            if i != j {
                prod *= (d - j as f64) / (i as f64 - j as f64);
            }
        }
        coeffs[i] = flush_denormal(prod);
    }
    coeffs
}

pub fn compute_brown_duda_ild(
    head_model: &SphericalHeadModel,
    sample_rate_hz: u32,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<BrownDudaIldResult, BinauralSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BinauralSpecError::InvalidSampleRate { sample_rate_hz });
    }
    head_model.validate()?;
    ensure_finite(azimuth_deg, "声源水平方位角")?;
    ensure_finite(elevation_deg, "声源仰角")?;
    if !(-180.0..=180.0).contains(&azimuth_deg) {
        return Err(BinauralSpecError::AzimuthOutOfRange {
            azimuth_millideg: (azimuth_deg * 1000.0).round() as i64,
        });
    }
    if !(-90.0..=90.0).contains(&elevation_deg) {
        return Err(BinauralSpecError::ElevationOutOfRange {
            elevation_millideg: (elevation_deg * 1000.0).round() as i64,
        });
    }

    let az_rad = azimuth_deg.to_radians();
    let el_rad = elevation_deg.to_radians();
    let src_x = az_rad.sin() * el_rad.cos();

    let right_dot = src_x.clamp(-1.0, 1.0);
    let left_dot = (-src_x).clamp(-1.0, 1.0);

    let left_incidence_deg = left_dot.acos().to_degrees();
    let right_incidence_deg = right_dot.acos().to_degrees();

    let left_alpha = brown_duda_alpha(
        left_incidence_deg,
        head_model.brown_duda_alpha_min,
        head_model.brown_duda_theta_min_deg,
    );
    let right_alpha = brown_duda_alpha(
        right_incidence_deg,
        head_model.brown_duda_alpha_min,
        head_model.brown_duda_theta_min_deg,
    );

    let omega_0 = head_model.head_cutoff_rad_per_sec();
    let left_filter = synthesize_brown_duda_filter(left_alpha, omega_0, sample_rate_hz);
    let right_filter = synthesize_brown_duda_filter(right_alpha, omega_0, sample_rate_hz);

    let mut band_ild_db = BTreeMap::new();
    for freq_hz in [250_u32, 500, 1_000, 2_000, 4_000, 8_000] {
        if f64::from(freq_hz) < f64::from(sample_rate_hz) * 0.49 {
            let l_db =
                linear_to_db(left_filter.magnitude_at_hz(f64::from(freq_hz), sample_rate_hz));
            let r_db =
                linear_to_db(right_filter.magnitude_at_hz(f64::from(freq_hz), sample_rate_hz));
            band_ild_db.insert(freq_hz, flush_denormal(r_db - l_db));
        }
    }

    Ok(BrownDudaIldResult {
        left_incidence_deg: normalize_zero(left_incidence_deg),
        right_incidence_deg: normalize_zero(right_incidence_deg),
        left_alpha: flush_denormal(left_alpha),
        right_alpha: flush_denormal(right_alpha),
        left_filter,
        right_filter,
        band_ild_db,
    })
}

pub fn compute_crossfeed_matrix(
    head_model: &SphericalHeadModel,
    sample_rate_hz: u32,
    config: &CrossfeedConfig,
    binaural_hrtf_active: bool,
) -> Result<(CrossfeedMatrixSpec, LowFreqLoudnessCompensation), BinauralSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BinauralSpecError::InvalidSampleRate { sample_rate_hz });
    }
    head_model.validate()?;
    config.validate()?;

    let speaker_angle_deg = config.virtual_speaker_angle.degrees();
    let auto_bypassed_by_hrtf = binaural_hrtf_active && config.preset != CrossfeedPreset::Off;
    let active = !binaural_hrtf_active && config.preset != CrossfeedPreset::Off;

    let angle_rad = speaker_angle_deg.to_radians();
    let cross_delay_seconds = if active {
        flush_denormal(
            (head_model.head_radius_meters / head_model.speed_of_sound_mps)
                * (angle_rad + angle_rad.sin()),
        )
    } else {
        0.0
    };
    let cross_delay_plan = build_ear_delay_plan(cross_delay_seconds * f64::from(sample_rate_hz));

    let cross_lowpass_coeffs =
        synthesize_first_order_lowpass(config.lowpass_cutoff_hz, sample_rate_hz);
    let direct_gain_linear = 1.0;
    let cross_gain_linear = if active {
        flush_denormal(db_to_linear(config.cross_attenuation_db))
    } else {
        0.0
    };

    let matrix = CrossfeedMatrixSpec {
        active,
        auto_bypassed_by_hrtf,
        speaker_angle_deg,
        direct_gain_linear,
        cross_gain_linear,
        cross_delay_seconds,
        cross_delay_plan,
        cross_lowpass_coeffs,
    };

    let compensation = compute_low_freq_loudness_compensation(
        &matrix,
        sample_rate_hz,
        config.lowpass_cutoff_hz,
        config.enable_low_freq_compensation,
    );

    Ok((matrix, compensation))
}

pub fn compute_low_freq_loudness_compensation(
    matrix: &CrossfeedMatrixSpec,
    sample_rate_hz: u32,
    lowpass_cutoff_hz: f64,
    enable_compensation: bool,
) -> LowFreqLoudnessCompensation {
    let mono_dc_mag = matrix.direct_gain_linear + matrix.cross_gain_linear;
    let mono_dc_buildup_db = flush_denormal(linear_to_db(mono_dc_mag));
    let uncorr_mag = (matrix.direct_gain_linear * matrix.direct_gain_linear
        + matrix.cross_gain_linear * matrix.cross_gain_linear)
        .sqrt();
    let uncorrelated_power_gain_db = flush_denormal(linear_to_db(uncorr_mag));

    let mono_100hz_mag = mono_phase_sum_magnitude(matrix, 100.0, sample_rate_hz);
    let mono_100hz_buildup_db = flush_denormal(linear_to_db(mono_100hz_mag));

    let enabled = matrix.active && enable_compensation && mono_dc_buildup_db > 1.0e-6;
    let applied_shelf_gain_db = if enabled {
        flush_denormal(-mono_dc_buildup_db)
    } else {
        0.0
    };
    let applied_dc_linear_scale = flush_denormal(db_to_linear(applied_shelf_gain_db));

    let shelf_freq_hz = (lowpass_cutoff_hz * 0.85).clamp(120.0, f64::from(sample_rate_hz) * 0.25);
    let compensation_shelf_coeffs = if enabled {
        synthesize_rbj_biquad(
            BiquadFilterKind::LowShelf,
            shelf_freq_hz,
            0.707,
            applied_shelf_gain_db,
            sample_rate_hz,
        )
    } else {
        BiquadCoeffs::identity()
    };

    let dc_after = mono_dc_mag * compensation_shelf_coeffs.magnitude_at_hz(0.0, sample_rate_hz);
    let residual_mono_dc_error_db = flush_denormal(linear_to_db(dc_after));

    let mut mono_sum_check_db = BTreeMap::new();
    for freq_hz in [40_u32, 60, 100, 200, 500, 1_000, 4_000] {
        if f64::from(freq_hz) < f64::from(sample_rate_hz) * 0.49 {
            let raw_sum = mono_phase_sum_magnitude(matrix, f64::from(freq_hz), sample_rate_hz);
            let comp_gain =
                compensation_shelf_coeffs.magnitude_at_hz(f64::from(freq_hz), sample_rate_hz);
            mono_sum_check_db.insert(freq_hz, flush_denormal(linear_to_db(raw_sum * comp_gain)));
        }
    }

    LowFreqLoudnessCompensation {
        enabled,
        mono_dc_buildup_db,
        mono_100hz_buildup_db,
        uncorrelated_power_gain_db,
        applied_shelf_gain_db,
        applied_dc_linear_scale,
        residual_mono_dc_error_db,
        compensation_shelf_coeffs,
        mono_sum_check_db,
    }
}

pub fn compile_diffuse_field_eq(
    profile: &DiffuseFieldEqProfile,
    sample_rate_hz: u32,
) -> Result<DiffuseFieldEqCascade, BinauralSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BinauralSpecError::InvalidSampleRate { sample_rate_hz });
    }
    profile.validate(sample_rate_hz)?;

    let mut stages = BTreeMap::new();
    let mut active_band_ids = BTreeSet::new();

    for (&band_id, band) in &profile.bands {
        if band.enabled {
            let coeffs = synthesize_rbj_biquad(
                band.kind,
                band.freq_hz,
                band.q,
                band.gain_db,
                sample_rate_hz,
            );
            stages.insert(band_id, coeffs);
            active_band_ids.insert(band_id);
        }
    }

    let mut response_checkpoints_db = BTreeMap::new();
    let mut peak_boost_db = 0.0_f64;

    for freq_hz in [
        32_u32, 63, 125, 250, 500, 1_000, 2_000, 2_800, 3_000, 4_000, 6_500, 8_000, 10_000, 12_000,
        16_000,
    ] {
        if f64::from(freq_hz) < f64::from(sample_rate_hz) * 0.49 {
            let mut total_db = 0.0_f64;
            for coeffs in stages.values() {
                total_db += coeffs.magnitude_db_at_hz(f64::from(freq_hz), sample_rate_hz);
            }
            let cleaned = flush_denormal(total_db);
            if cleaned > peak_boost_db {
                peak_boost_db = cleaned;
            }
            response_checkpoints_db.insert(freq_hz, cleaned);
        }
    }

    let recommended_preamp_db = if peak_boost_db > 0.0 {
        flush_denormal(-peak_boost_db)
    } else {
        0.0
    };

    Ok(DiffuseFieldEqCascade {
        target_curve: profile.target_curve,
        stages,
        active_band_ids,
        recommended_preamp_db,
        peak_boost_db: flush_denormal(peak_boost_db),
        response_checkpoints_db,
    })
}

pub fn evaluate_binaural_monitoring_spec(
    spec: &BinauralHrtfCrossfeedSpec,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<BinauralMonitoringEvaluation, BinauralSpecError> {
    spec.validate()?;

    let itd = compute_woodworth_itd(
        &spec.head_model,
        spec.sample_rate_hz,
        azimuth_deg,
        elevation_deg,
    )?;
    let ild = compute_brown_duda_ild(
        &spec.head_model,
        spec.sample_rate_hz,
        azimuth_deg,
        elevation_deg,
    )?;
    let (crossfeed, low_freq_compensation) = compute_crossfeed_matrix(
        &spec.head_model,
        spec.sample_rate_hz,
        &spec.crossfeed,
        spec.binaural_hrtf_active,
    )?;
    let diffuse_field_eq = compile_diffuse_field_eq(&spec.diffuse_field_eq, spec.sample_rate_hz)?;

    let mut diagnostics = Vec::new();
    if crossfeed.auto_bypassed_by_hrtf {
        diagnostics.push(BinauralDiagnostic {
            code: "HRTF_CROSSFEED_INTERLOCK",
            severity: DiagnosticSeverity::Info,
            message_zh:
                "已启用双耳 HRTF 监听，系统自动旁路自然串音（Crossfeed）矩阵以防止双重空间染色"
                    .to_string(),
        });
    }
    if low_freq_compensation.enabled {
        diagnostics.push(BinauralDiagnostic {
            code: "CROSSFEED_LF_COMPENSATION_ACTIVE",
            severity: DiagnosticSeverity::Info,
            message_zh: format!(
                "已启用低频单声道相位叠加响度自动补偿（直流叠加 {:+.2} dB，已施加 {:+.2} dB 低频搁架补偿）",
                low_freq_compensation.mono_dc_buildup_db,
                low_freq_compensation.applied_shelf_gain_db
            ),
        });
    } else if crossfeed.active && !spec.crossfeed.enable_low_freq_compensation {
        diagnostics.push(BinauralDiagnostic {
            code: "CROSSFEED_LF_COMPENSATION_DISABLED",
            severity: DiagnosticSeverity::Warning,
            message_zh: format!(
                "自然串音处于激活状态但未开启低频响度补偿，单声道低频将产生 {:+.2} dB 响度抬升",
                low_freq_compensation.mono_dc_buildup_db
            ),
        });
    }
    if diffuse_field_eq.recommended_preamp_db < -0.05 {
        diagnostics.push(BinauralDiagnostic {
            code: "DIFFUSE_FIELD_EQ_PREAMP_HEADROOM",
            severity: DiagnosticSeverity::Info,
            message_zh: format!(
                "弥散场均衡目标「{}」存在 +{:.2} dB 峰值提升，建议前级衰减 {:.2} dB 以防数字削波",
                diffuse_field_eq.target_curve.label_zh(),
                diffuse_field_eq.peak_boost_db,
                diffuse_field_eq.recommended_preamp_db
            ),
        });
    }

    let fingerprint = compute_evaluation_fingerprint(
        spec.sample_rate_hz,
        &itd,
        &ild,
        &crossfeed,
        &low_freq_compensation,
        &diffuse_field_eq,
    );

    Ok(BinauralMonitoringEvaluation {
        sample_rate_hz: spec.sample_rate_hz,
        itd,
        ild,
        crossfeed,
        low_freq_compensation,
        diffuse_field_eq,
        diagnostics,
        deterministic_fingerprint_fnv1a64: fingerprint,
    })
}

fn ensure_finite(value: f64, field_zh: &'static str) -> Result<(), BinauralSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(BinauralSpecError::NonFiniteParameter { field_zh })
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        normalize_zero(value)
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(1.0e-12).log10()
}

fn brown_duda_alpha(incidence_deg: f64, alpha_min: f64, theta_min_deg: f64) -> f64 {
    let clamped_deg = incidence_deg.clamp(0.0, theta_min_deg);
    let ratio = clamped_deg / theta_min_deg;
    let alpha = (1.0 + alpha_min * 0.5) + (1.0 - alpha_min * 0.5) * (ratio * PI).cos();
    alpha.clamp(alpha_min, 2.0)
}

fn synthesize_brown_duda_filter(
    alpha: f64,
    omega_0: f64,
    sample_rate_hz: u32,
) -> FirstOrderFilterCoeffs {
    let k = (2.0 * f64::from(sample_rate_hz)) / omega_0;
    let inv_denom = 1.0 / (1.0 + k);
    FirstOrderFilterCoeffs {
        b0: flush_denormal((1.0 + alpha * k) * inv_denom),
        b1: flush_denormal((1.0 - alpha * k) * inv_denom),
        a1: flush_denormal((1.0 - k) * inv_denom),
    }
}

fn synthesize_first_order_lowpass(cutoff_hz: f64, sample_rate_hz: u32) -> FirstOrderFilterCoeffs {
    let fs = f64::from(sample_rate_hz);
    let warped = (PI * cutoff_hz / fs).tan();
    let inv_denom = 1.0 / (1.0 + warped);
    FirstOrderFilterCoeffs {
        b0: flush_denormal(warped * inv_denom),
        b1: flush_denormal(warped * inv_denom),
        a1: flush_denormal((warped - 1.0) * inv_denom),
    }
}

fn mono_phase_sum_magnitude(
    matrix: &CrossfeedMatrixSpec,
    freq_hz: f64,
    sample_rate_hz: u32,
) -> f64 {
    if !matrix.active {
        return matrix.direct_gain_linear;
    }
    let (lp_re, lp_im) = matrix
        .cross_lowpass_coeffs
        .complex_response_at_hz(freq_hz, sample_rate_hz);
    let phase = -2.0 * PI * freq_hz * matrix.cross_delay_seconds;
    let cos_p = phase.cos();
    let sin_p = phase.sin();
    let cross_re = matrix.cross_gain_linear * (lp_re * cos_p - lp_im * sin_p);
    let cross_im = matrix.cross_gain_linear * (lp_re * sin_p + lp_im * cos_p);
    let sum_re = matrix.direct_gain_linear + cross_re;
    let sum_im = cross_im;
    flush_denormal((sum_re * sum_re + sum_im * sum_im).sqrt())
}

fn synthesize_rbj_biquad(
    kind: BiquadFilterKind,
    freq_hz: f64,
    q: f64,
    gain_db: f64,
    sample_rate_hz: u32,
) -> BiquadCoeffs {
    let fs = f64::from(sample_rate_hz);
    let w0 = 2.0 * PI * freq_hz / fs;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let a_amp = 10.0_f64.powf(gain_db / 40.0);
    let alpha = sin_w0 / (2.0 * q);

    let (b0, b1, b2, a0, a1, a2) = match kind {
        BiquadFilterKind::Peaking => (
            1.0 + alpha * a_amp,
            -2.0 * cos_w0,
            1.0 - alpha * a_amp,
            1.0 + alpha / a_amp,
            -2.0 * cos_w0,
            1.0 - alpha / a_amp,
        ),
        BiquadFilterKind::LowShelf => {
            let two_sqrt_a_alpha = 2.0 * a_amp.sqrt() * alpha;
            (
                a_amp * ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha),
                2.0 * a_amp * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0),
                a_amp * ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha),
                (a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha,
                -2.0 * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0),
                (a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha,
            )
        }
        BiquadFilterKind::HighShelf => {
            let two_sqrt_a_alpha = 2.0 * a_amp.sqrt() * alpha;
            (
                a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha),
                -2.0 * a_amp * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0),
                a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha),
                (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha,
                2.0 * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0),
                (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha,
            )
        }
        BiquadFilterKind::LowPass => (
            (1.0 - cos_w0) * 0.5,
            1.0 - cos_w0,
            (1.0 - cos_w0) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
        BiquadFilterKind::HighPass => (
            (1.0 + cos_w0) * 0.5,
            -(1.0 + cos_w0),
            (1.0 + cos_w0) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
    };

    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: flush_denormal(b0 * inv_a0),
        b1: flush_denormal(b1 * inv_a0),
        b2: flush_denormal(b2 * inv_a0),
        a1: flush_denormal(a1 * inv_a0),
        a2: flush_denormal(a2 * inv_a0),
    }
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let bits = normalize_zero(value).to_bits();
    fnv1a_update_bytes(hash, &bits.to_le_bytes())
}

fn compute_evaluation_fingerprint(
    sample_rate_hz: u32,
    itd: &WoodworthItdResult,
    ild: &BrownDudaIldResult,
    crossfeed: &CrossfeedMatrixSpec,
    low_freq: &LowFreqLoudnessCompensation,
    eq: &DiffuseFieldEqCascade,
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update_bytes(h, &sample_rate_hz.to_le_bytes());
    h = fnv1a_update_f64(h, itd.itd_seconds);
    h = fnv1a_update_f64(h, itd.left_ear.total_delay_samples);
    h = fnv1a_update_f64(h, itd.right_ear.total_delay_samples);
    h = fnv1a_update_f64(h, ild.left_alpha);
    h = fnv1a_update_f64(h, ild.right_alpha);
    for (&freq, &db) in &ild.band_ild_db {
        h = fnv1a_update_bytes(h, &freq.to_le_bytes());
        h = fnv1a_update_f64(h, db);
    }
    h = fnv1a_update_bytes(h, &[u8::from(crossfeed.active)]);
    h = fnv1a_update_bytes(h, &[u8::from(crossfeed.auto_bypassed_by_hrtf)]);
    h = fnv1a_update_f64(h, crossfeed.cross_gain_linear);
    h = fnv1a_update_f64(h, crossfeed.cross_delay_seconds);
    h = fnv1a_update_bytes(h, &[u8::from(low_freq.enabled)]);
    h = fnv1a_update_f64(h, low_freq.applied_shelf_gain_db);
    h = fnv1a_update_f64(h, eq.recommended_preamp_db);
    for (&freq, &db) in &eq.response_checkpoints_db {
        h = fnv1a_update_bytes(h, &freq.to_le_bytes());
        h = fnv1a_update_f64(h, db);
    }
    h
}

#[cfg(test)]
mod tests;
