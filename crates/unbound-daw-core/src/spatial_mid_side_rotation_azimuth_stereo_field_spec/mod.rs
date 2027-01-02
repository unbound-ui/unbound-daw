use core::f64::consts::SQRT_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_ANGLE_DEG: f64 = -180.0;
const MAX_ANGLE_DEG: f64 = 180.0;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 2.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_MONO_LOSS_DB: f64 = 0.0;
const MAX_MONO_LOSS_DB: f64 = 24.0;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const DB_FLOOR: f64 = -120.0;
const INV_SQRT_2: f64 = 1.0 / SQRT_2;
const FNV1A_OFFSET: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

pub fn min_rotation_angle_deg() -> f64 {
    MIN_ANGLE_DEG
}

pub fn max_rotation_angle_deg() -> f64 {
    MAX_ANGLE_DEG
}

pub fn min_stereo_width() -> f64 {
    MIN_WIDTH
}

pub fn max_stereo_width() -> f64 {
    MAX_WIDTH
}

pub fn min_trim_gain_db() -> f64 {
    MIN_TRIM_DB
}

pub fn max_trim_gain_db() -> f64 {
    MAX_TRIM_DB
}

pub fn supported_sample_rates_hz() -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    set.insert(44_100);
    set.insert(48_000);
    set.insert(88_200);
    set.insert(96_000);
    set.insert(176_400);
    set.insert(192_000);
    set
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidSideRotationError {
    NonFiniteInput {
        field: &'static str,
    },
    OutOfRangeAngle {
        angle_deg: f64,
        min_deg: f64,
        max_deg: f64,
    },
    InvalidWidthFactor {
        width: f64,
        min_width: f64,
        max_width: f64,
    },
    InvalidTrimGainDb {
        field: &'static str,
        gain_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidCorrelationThreshold {
        threshold: f64,
    },
    InvalidMonoFoldLossLimit {
        max_loss_db: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    BufferLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    EmptyBuffer,
    UnknownPresetId {
        preset_id: String,
    },
    DuplicatePresetId {
        preset_id: String,
    },
    CorrelationLimitViolation {
        measured: f64,
        minimum: f64,
    },
    MonoFoldLossExceeded {
        loss_db: f64,
        max_loss_db: f64,
    },
}

impl MidSideRotationError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数或采样数据包含非有限数值",
            Self::OutOfRangeAngle { .. } => "声场旋转角度超出允许范围",
            Self::InvalidWidthFactor { .. } => "立体声宽度系数超出允许范围",
            Self::InvalidTrimGainDb { .. } => "中置或侧边通道增益微调超出允许范围",
            Self::InvalidCorrelationThreshold { .. } => "相关度保护阈值必须位于负一到正一之间",
            Self::InvalidMonoFoldLossLimit { .. } => "单声道折叠损耗上限超出允许范围",
            Self::InvalidSampleRate { .. } => "不支持的音频采样率",
            Self::BufferLengthMismatch { .. } => "左右声道缓冲区长度不一致",
            Self::EmptyBuffer => "音频缓冲区不能为空",
            Self::UnknownPresetId { .. } => "未找到指定的立体声旋转预设编号",
            Self::DuplicatePresetId { .. } => "立体声旋转预设编号已存在",
            Self::CorrelationLimitViolation { .. } => "输出立体声相位相关度低于保护阈值",
            Self::MonoFoldLossExceeded { .. } => "单声道折叠能量损耗超出安全上限",
        }
    }
}

impl fmt::Display for MidSideRotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "参数 {} 包含非有限数值（NaN 或无穷大）", field)
            }
            Self::OutOfRangeAngle {
                angle_deg,
                min_deg,
                max_deg,
            } => write!(
                f,
                "声场旋转角度 {}° 超出允许范围 [{}°, {}°]",
                angle_deg, min_deg, max_deg
            ),
            Self::InvalidWidthFactor {
                width,
                min_width,
                max_width,
            } => write!(
                f,
                "立体声宽度系数 {} 超出允许范围 [{}, {}]",
                width, min_width, max_width
            ),
            Self::InvalidTrimGainDb {
                field,
                gain_db,
                min_db,
                max_db,
            } => write!(
                f,
                "参数 {} 增益 {} dB 超出允许范围 [{} dB, {} dB]",
                field, gain_db, min_db, max_db
            ),
            Self::InvalidCorrelationThreshold { threshold } => {
                write!(f, "相位相关度阈值 {} 非法，必须位于 [-1.0, 1.0]", threshold)
            }
            Self::InvalidMonoFoldLossLimit { max_loss_db } => {
                write!(
                    f,
                    "单声道折叠损耗上限 {} dB 非法，必须位于 [0.0, 24.0]",
                    max_loss_db
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "不支持的采样率 {} Hz", sample_rate_hz)
            }
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "左右声道长度不一致：左声道 {} 帧，右声道 {} 帧",
                left_len, right_len
            ),
            Self::EmptyBuffer => write!(f, "待处理的音频缓冲区不能为空"),
            Self::UnknownPresetId { preset_id } => {
                write!(f, "未找到预设编号：{}", preset_id)
            }
            Self::DuplicatePresetId { preset_id } => {
                write!(f, "预设编号已存在，拒绝重复注册：{}", preset_id)
            }
            Self::CorrelationLimitViolation { measured, minimum } => write!(
                f,
                "输出相位相关度 {:.4} 低于要求下限 {:.4}",
                measured, minimum
            ),
            Self::MonoFoldLossExceeded {
                loss_db,
                max_loss_db,
            } => write!(
                f,
                "单声道折叠能量损耗 {:.2} dB 超出安全上限 {:.2} dB",
                loss_db, max_loss_db
            ),
        }
    }
}

impl std::error::Error for MidSideRotationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MsEncodingConvention {
    SqrtHalfOrthonormal,
    HalfSumDifference,
}

impl MsEncodingConvention {
    pub fn code_id(self) -> u8 {
        match self {
            Self::SqrtHalfOrthonormal => 1,
            Self::HalfSumDifference => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SqrtHalfOrthonormal => "正交单位能量编码",
            Self::HalfSumDifference => "传统半和差编码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RotationMode {
    PhasePreservingMatrix,
    ConstantPowerAzimuth,
    SymmetricStereoMirrorSafe,
}

impl RotationMode {
    pub fn code_id(self) -> u8 {
        match self {
            Self::PhasePreservingMatrix => 1,
            Self::ConstantPowerAzimuth => 2,
            Self::SymmetricStereoMirrorSafe => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PhasePreservingMatrix => "相位保持正交矩阵",
            Self::ConstantPowerAzimuth => "恒功率方位旋转",
            Self::SymmetricStereoMirrorSafe => "对称镜像保护旋转",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoFoldProtectionMode {
    Disabled,
    SoftCorrelationClamp,
    StrictPhaseGuard,
    AdaptiveMidPreserving,
}

impl MonoFoldProtectionMode {
    pub fn code_id(self) -> u8 {
        match self {
            Self::Disabled => 0,
            Self::SoftCorrelationClamp => 1,
            Self::StrictPhaseGuard => 2,
            Self::AdaptiveMidPreserving => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭单声道折叠保护",
            Self::SoftCorrelationClamp => "软相关度钳位保护",
            Self::StrictPhaseGuard => "严格相位下限保护",
            Self::AdaptiveMidPreserving => "自适应保中置保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StereoFieldPresetId {
    Neutral,
    GentleClockwise,
    GentleCounterClockwise,
    BroadcastSafeWide,
    MonoFoldSafeMaster,
    QuarterTurnLeft,
    QuarterTurnRight,
}

impl StereoFieldPresetId {
    pub fn key(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::GentleClockwise => "gentle_clockwise",
            Self::GentleCounterClockwise => "gentle_counter_clockwise",
            Self::BroadcastSafeWide => "broadcast_safe_wide",
            Self::MonoFoldSafeMaster => "mono_fold_safe_master",
            Self::QuarterTurnLeft => "quarter_turn_left",
            Self::QuarterTurnRight => "quarter_turn_right",
        }
    }

    pub fn title_zh(self) -> &'static str {
        match self {
            Self::Neutral => "零旋转直通",
            Self::GentleClockwise => "轻微顺时针偏转",
            Self::GentleCounterClockwise => "轻微逆时针偏转",
            Self::BroadcastSafeWide => "广播安全展宽",
            Self::MonoFoldSafeMaster => "母带单声道折叠安全",
            Self::QuarterTurnLeft => "向左九十度正交旋转",
            Self::QuarterTurnRight => "向右九十度正交旋转",
        }
    }

    pub fn all() -> Vec<Self> {
        vec![
            Self::Neutral,
            Self::GentleClockwise,
            Self::GentleCounterClockwise,
            Self::BroadcastSafeWide,
            Self::MonoFoldSafeMaster,
            Self::QuarterTurnLeft,
            Self::QuarterTurnRight,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSample {
    pub left: f64,
    pub right: f64,
}

impl StereoSample {
    pub fn new(left: f64, right: f64) -> Result<Self, MidSideRotationError> {
        check_finite("left", left)?;
        check_finite("right", right)?;
        Ok(Self {
            left: sanitize_zero(left),
            right: sanitize_zero(right),
        })
    }

    pub fn energy(self) -> f64 {
        sanitize_zero(self.left * self.left + self.right * self.right)
    }

    pub fn mono_sum(self) -> f64 {
        sanitize_zero(0.5 * (self.left + self.right))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideSample {
    pub mid: f64,
    pub side: f64,
}

impl MidSideSample {
    pub fn new(mid: f64, side: f64) -> Result<Self, MidSideRotationError> {
        check_finite("mid", mid)?;
        check_finite("side", side)?;
        Ok(Self {
            mid: sanitize_zero(mid),
            side: sanitize_zero(side),
        })
    }

    pub fn energy(self) -> f64 {
        sanitize_zero(self.mid * self.mid + self.side * self.side)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationMatrix2x2 {
    pub m00: f64,
    pub m01: f64,
    pub m10: f64,
    pub m11: f64,
}

impl RotationMatrix2x2 {
    pub fn identity() -> Self {
        Self {
            m00: 1.0,
            m01: 0.0,
            m10: 0.0,
            m11: 1.0,
        }
    }

    pub fn from_radians(theta: f64) -> Result<Self, MidSideRotationError> {
        check_finite("theta", theta)?;
        let c = theta.cos();
        let s = theta.sin();
        Ok(Self {
            m00: sanitize_zero(c),
            m01: sanitize_zero(-s),
            m10: sanitize_zero(s),
            m11: sanitize_zero(c),
        })
    }

    pub fn determinant(self) -> f64 {
        sanitize_zero(self.m00 * self.m11 - self.m01 * self.m10)
    }

    pub fn frobenius_norm(self) -> f64 {
        let sum =
            self.m00 * self.m00 + self.m01 * self.m01 + self.m10 * self.m10 + self.m11 * self.m11;
        sanitize_zero(sum.sqrt())
    }

    pub fn transpose(self) -> Self {
        Self {
            m00: self.m00,
            m01: self.m10,
            m10: self.m01,
            m11: self.m11,
        }
    }

    pub fn inverse(self) -> Option<Self> {
        let det = self.determinant();
        if !det.is_finite() || det.abs() < DENORMAL_FLOOR {
            return None;
        }
        let inv_det = 1.0 / det;
        Some(Self {
            m00: sanitize_zero(self.m11 * inv_det),
            m01: sanitize_zero(-self.m01 * inv_det),
            m10: sanitize_zero(-self.m10 * inv_det),
            m11: sanitize_zero(self.m00 * inv_det),
        })
    }

    pub fn multiply(self, other: Self) -> Self {
        Self {
            m00: sanitize_zero(self.m00 * other.m00 + self.m01 * other.m10),
            m01: sanitize_zero(self.m00 * other.m01 + self.m01 * other.m11),
            m10: sanitize_zero(self.m10 * other.m00 + self.m11 * other.m10),
            m11: sanitize_zero(self.m10 * other.m01 + self.m11 * other.m11),
        }
    }

    pub fn apply(self, x: f64, y: f64) -> (f64, f64) {
        (
            sanitize_zero(self.m00 * x + self.m01 * y),
            sanitize_zero(self.m10 * x + self.m11 * y),
        )
    }

    pub fn is_orthonormal(self, tolerance: f64) -> bool {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return false;
        }
        let gram = self.transpose().multiply(self);
        let det_err = (self.determinant().abs() - 1.0).abs();
        (gram.m00 - 1.0).abs() <= tolerance
            && gram.m01.abs() <= tolerance
            && gram.m10.abs() <= tolerance
            && (gram.m11 - 1.0).abs() <= tolerance
            && det_err <= tolerance
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationSpecConfig {
    pub encoding: MsEncodingConvention,
    pub rotation_mode: RotationMode,
    pub protection_mode: MonoFoldProtectionMode,
    pub rotation_angle_deg: f64,
    pub stereo_width: f64,
    pub mid_trim_db: f64,
    pub side_trim_db: f64,
    pub min_correlation_threshold: f64,
    pub max_mono_fold_loss_db: f64,
    pub invert_side_phase: bool,
    pub preserve_energy: bool,
    pub sample_rate_hz: u32,
}

impl Default for RotationSpecConfig {
    fn default() -> Self {
        Self {
            encoding: MsEncodingConvention::SqrtHalfOrthonormal,
            rotation_mode: RotationMode::PhasePreservingMatrix,
            protection_mode: MonoFoldProtectionMode::SoftCorrelationClamp,
            rotation_angle_deg: 0.0,
            stereo_width: 1.0,
            mid_trim_db: 0.0,
            side_trim_db: 0.0,
            min_correlation_threshold: 0.0,
            max_mono_fold_loss_db: 6.0,
            invert_side_phase: false,
            preserve_energy: true,
            sample_rate_hz: 48_000,
        }
    }
}

impl RotationSpecConfig {
    pub fn from_preset(preset: StereoFieldPresetId) -> Self {
        match preset {
            StereoFieldPresetId::Neutral => Self::default(),
            StereoFieldPresetId::GentleClockwise => Self {
                rotation_angle_deg: 15.0,
                protection_mode: MonoFoldProtectionMode::SoftCorrelationClamp,
                min_correlation_threshold: 0.0,
                ..Self::default()
            },
            StereoFieldPresetId::GentleCounterClockwise => Self {
                rotation_angle_deg: -15.0,
                protection_mode: MonoFoldProtectionMode::SoftCorrelationClamp,
                min_correlation_threshold: 0.0,
                ..Self::default()
            },
            StereoFieldPresetId::BroadcastSafeWide => Self {
                rotation_angle_deg: 0.0,
                stereo_width: 1.35,
                protection_mode: MonoFoldProtectionMode::StrictPhaseGuard,
                min_correlation_threshold: 0.15,
                max_mono_fold_loss_db: 3.0,
                ..Self::default()
            },
            StereoFieldPresetId::MonoFoldSafeMaster => Self {
                rotation_angle_deg: 0.0,
                stereo_width: 1.15,
                protection_mode: MonoFoldProtectionMode::AdaptiveMidPreserving,
                min_correlation_threshold: 0.2,
                max_mono_fold_loss_db: 2.5,
                ..Self::default()
            },
            StereoFieldPresetId::QuarterTurnLeft => Self {
                rotation_angle_deg: -90.0,
                protection_mode: MonoFoldProtectionMode::Disabled,
                ..Self::default()
            },
            StereoFieldPresetId::QuarterTurnRight => Self {
                rotation_angle_deg: 90.0,
                protection_mode: MonoFoldProtectionMode::Disabled,
                ..Self::default()
            },
        }
    }

    pub fn validate(&self) -> Result<(), MidSideRotationError> {
        check_finite("rotation_angle_deg", self.rotation_angle_deg)?;
        if self.rotation_angle_deg < MIN_ANGLE_DEG || self.rotation_angle_deg > MAX_ANGLE_DEG {
            return Err(MidSideRotationError::OutOfRangeAngle {
                angle_deg: self.rotation_angle_deg,
                min_deg: MIN_ANGLE_DEG,
                max_deg: MAX_ANGLE_DEG,
            });
        }

        check_finite("stereo_width", self.stereo_width)?;
        if self.stereo_width < MIN_WIDTH || self.stereo_width > MAX_WIDTH {
            return Err(MidSideRotationError::InvalidWidthFactor {
                width: self.stereo_width,
                min_width: MIN_WIDTH,
                max_width: MAX_WIDTH,
            });
        }

        check_finite("mid_trim_db", self.mid_trim_db)?;
        if self.mid_trim_db < MIN_TRIM_DB || self.mid_trim_db > MAX_TRIM_DB {
            return Err(MidSideRotationError::InvalidTrimGainDb {
                field: "mid_trim_db",
                gain_db: self.mid_trim_db,
                min_db: MIN_TRIM_DB,
                max_db: MAX_TRIM_DB,
            });
        }

        check_finite("side_trim_db", self.side_trim_db)?;
        if self.side_trim_db < MIN_TRIM_DB || self.side_trim_db > MAX_TRIM_DB {
            return Err(MidSideRotationError::InvalidTrimGainDb {
                field: "side_trim_db",
                gain_db: self.side_trim_db,
                min_db: MIN_TRIM_DB,
                max_db: MAX_TRIM_DB,
            });
        }

        check_finite("min_correlation_threshold", self.min_correlation_threshold)?;
        if self.min_correlation_threshold < -1.0 || self.min_correlation_threshold > 1.0 {
            return Err(MidSideRotationError::InvalidCorrelationThreshold {
                threshold: self.min_correlation_threshold,
            });
        }

        check_finite("max_mono_fold_loss_db", self.max_mono_fold_loss_db)?;
        if self.max_mono_fold_loss_db < MIN_MONO_LOSS_DB
            || self.max_mono_fold_loss_db > MAX_MONO_LOSS_DB
        {
            return Err(MidSideRotationError::InvalidMonoFoldLossLimit {
                max_loss_db: self.max_mono_fold_loss_db,
            });
        }

        if !supported_sample_rates_hz().contains(&self.sample_rate_hz) {
            return Err(MidSideRotationError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }

        Ok(())
    }

    pub fn fingerprint_fnv1a(&self) -> u64 {
        let mut hash = FNV1A_OFFSET;
        hash = fnv1a_byte(hash, self.encoding.code_id());
        hash = fnv1a_byte(hash, self.rotation_mode.code_id());
        hash = fnv1a_byte(hash, self.protection_mode.code_id());
        hash = fnv1a_f64(hash, self.rotation_angle_deg);
        hash = fnv1a_f64(hash, self.stereo_width);
        hash = fnv1a_f64(hash, self.mid_trim_db);
        hash = fnv1a_f64(hash, self.side_trim_db);
        hash = fnv1a_f64(hash, self.min_correlation_threshold);
        hash = fnv1a_f64(hash, self.max_mono_fold_loss_db);
        hash = fnv1a_byte(hash, if self.invert_side_phase { 1 } else { 0 });
        hash = fnv1a_byte(hash, if self.preserve_energy { 1 } else { 0 });
        hash = fnv1a_bytes(hash, &self.sample_rate_hz.to_le_bytes());
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CorrelationMetrics {
    pub left_rms: f64,
    pub right_rms: f64,
    pub mid_rms: f64,
    pub side_rms: f64,
    pub pearson_correlation: f64,
    pub side_to_mid_ratio_db: f64,
    pub stereo_energy: f64,
    pub mono_energy: f64,
    pub mono_fold_loss_db: f64,
    pub phase_safe: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonoFoldDecision {
    pub original_correlation: f64,
    pub adjusted_correlation: f64,
    pub applied_mid_gain: f64,
    pub applied_side_gain: f64,
    pub protection_triggered: bool,
    pub mode: MonoFoldProtectionMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotationFrameReport {
    pub input_metrics: CorrelationMetrics,
    pub output_metrics: CorrelationMetrics,
    pub protection: MonoFoldDecision,
    pub matrix: RotationMatrix2x2,
    pub energy_delta_db: f64,
    pub determinant: f64,
    pub frame_count: usize,
    pub config_hash_fnv1a: u64,
}

#[derive(Debug, Clone)]
pub struct PresetCatalog {
    entries: BTreeMap<String, RotationSpecConfig>,
    titles_zh: BTreeMap<String, &'static str>,
}

impl Default for PresetCatalog {
    fn default() -> Self {
        Self::new_builtin()
    }
}

impl PresetCatalog {
    pub fn new_builtin() -> Self {
        let mut entries = BTreeMap::new();
        let mut titles_zh = BTreeMap::new();
        for preset in StereoFieldPresetId::all() {
            let key = preset.key().to_string();
            entries.insert(key.clone(), RotationSpecConfig::from_preset(preset));
            titles_zh.insert(key, preset.title_zh());
        }
        Self { entries, titles_zh }
    }

    pub fn get(&self, preset_id: &str) -> Result<&RotationSpecConfig, MidSideRotationError> {
        match self.entries.get(preset_id) {
            Some(cfg) => Ok(cfg),
            None => Err(MidSideRotationError::UnknownPresetId {
                preset_id: preset_id.to_string(),
            }),
        }
    }

    pub fn title_zh(&self, preset_id: &str) -> Option<&'static str> {
        match self.titles_zh.get(preset_id) {
            Some(title) => Some(*title),
            None => None,
        }
    }

    pub fn register(
        &mut self,
        preset_id: &str,
        config: RotationSpecConfig,
    ) -> Result<(), MidSideRotationError> {
        config.validate()?;
        if self.entries.contains_key(preset_id) {
            return Err(MidSideRotationError::DuplicatePresetId {
                preset_id: preset_id.to_string(),
            });
        }
        self.entries.insert(preset_id.to_string(), config);
        Ok(())
    }

    pub fn keys_sorted(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn catalog_fingerprint_fnv1a(&self) -> u64 {
        let mut hash = FNV1A_OFFSET;
        for (key, cfg) in &self.entries {
            hash = fnv1a_bytes(hash, key.as_bytes());
            hash = fnv1a_bytes(hash, &cfg.fingerprint_fnv1a().to_le_bytes());
        }
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideRotationProcessor {
    config: RotationSpecConfig,
    ms_matrix: RotationMatrix2x2,
    lr_matrix: RotationMatrix2x2,
}

impl MidSideRotationProcessor {
    pub fn new(config: RotationSpecConfig) -> Result<Self, MidSideRotationError> {
        config.validate()?;
        let ms_matrix = build_ms_rotation_matrix(config.rotation_angle_deg, config.rotation_mode)?;
        let lr_matrix = build_lr_composite_matrix(&config, ms_matrix)?;
        Ok(Self {
            config,
            ms_matrix,
            lr_matrix,
        })
    }

    pub fn config(&self) -> &RotationSpecConfig {
        &self.config
    }

    pub fn ms_matrix(&self) -> RotationMatrix2x2 {
        self.ms_matrix
    }

    pub fn lr_composite_matrix(&self) -> RotationMatrix2x2 {
        self.lr_matrix
    }

    pub fn verify_phase_preservation(&self, tolerance: f64) -> bool {
        self.ms_matrix.is_orthonormal(tolerance)
    }

    pub fn process_sample(&self, sample: StereoSample) -> StereoSample {
        let (left, right) = self.lr_matrix.apply(sample.left, sample.right);
        StereoSample { left, right }
    }

    pub fn compute_mono_fold_guard(&self, metrics: &CorrelationMetrics) -> MonoFoldDecision {
        let target = self.config.min_correlation_threshold;
        if self.config.protection_mode == MonoFoldProtectionMode::Disabled {
            return MonoFoldDecision {
                original_correlation: metrics.pearson_correlation,
                adjusted_correlation: metrics.pearson_correlation,
                applied_mid_gain: 1.0,
                applied_side_gain: 1.0,
                protection_triggered: false,
                mode: MonoFoldProtectionMode::Disabled,
            };
        }

        if metrics.pearson_correlation >= target
            && metrics.mono_fold_loss_db <= self.config.max_mono_fold_loss_db
        {
            return MonoFoldDecision {
                original_correlation: metrics.pearson_correlation,
                adjusted_correlation: metrics.pearson_correlation,
                applied_mid_gain: 1.0,
                applied_side_gain: 1.0,
                protection_triggered: false,
                mode: self.config.protection_mode,
            };
        }

        let m2 = metrics.mid_rms * metrics.mid_rms;
        let s2 = metrics.side_rms * metrics.side_rms;
        if s2 <= DENORMAL_FLOOR {
            return MonoFoldDecision {
                original_correlation: metrics.pearson_correlation,
                adjusted_correlation: 1.0,
                applied_mid_gain: 1.0,
                applied_side_gain: 1.0,
                protection_triggered: false,
                mode: self.config.protection_mode,
            };
        }

        let corr_side_gain = if target >= 1.0 {
            0.0
        } else {
            let ratio_sq = ((1.0 - target) * m2) / ((1.0 + target).max(DENORMAL_FLOOR) * s2);
            ratio_sq.max(0.0).sqrt().min(1.0)
        };

        let loss_side_gain = {
            let max_energy_ratio = db_to_linear(self.config.max_mono_fold_loss_db);
            let allowed_s2 = ((max_energy_ratio - 1.0).max(0.0) * m2).max(0.0);
            if s2 > allowed_s2 {
                (allowed_s2 / s2).sqrt().min(1.0)
            } else {
                1.0
            }
        };

        let base_side_gain = corr_side_gain.min(loss_side_gain);
        let (mid_gain, side_gain) = match self.config.protection_mode {
            MonoFoldProtectionMode::Disabled => (1.0, 1.0),
            MonoFoldProtectionMode::SoftCorrelationClamp => {
                let blended = 0.25 + 0.75 * base_side_gain;
                (1.0, blended.min(1.0))
            }
            MonoFoldProtectionMode::StrictPhaseGuard => (1.0, base_side_gain),
            MonoFoldProtectionMode::AdaptiveMidPreserving => {
                let total_in = (m2 + s2).max(DENORMAL_FLOOR);
                let new_s2 = s2 * base_side_gain * base_side_gain;
                let compensated_mid = if self.config.preserve_energy && m2 > DENORMAL_FLOOR {
                    ((total_in - new_s2).max(m2) / m2).sqrt().min(SQRT_2)
                } else {
                    1.0
                };
                (compensated_mid, base_side_gain)
            }
        };

        let adj_m2 = m2 * mid_gain * mid_gain;
        let adj_s2 = s2 * side_gain * side_gain;
        let denom = adj_m2 + adj_s2;
        let adjusted_corr = if denom <= DENORMAL_FLOOR {
            1.0
        } else {
            clamp_unit((adj_m2 - adj_s2) / denom)
        };

        MonoFoldDecision {
            original_correlation: metrics.pearson_correlation,
            adjusted_correlation: sanitize_zero(adjusted_corr),
            applied_mid_gain: sanitize_zero(mid_gain),
            applied_side_gain: sanitize_zero(side_gain),
            protection_triggered: side_gain < 0.999_999 || (mid_gain - 1.0).abs() > 1.0e-6,
            mode: self.config.protection_mode,
        }
    }

    pub fn process_buffer(
        &self,
        left: &[f64],
        right: &[f64],
    ) -> Result<(Vec<f64>, Vec<f64>, RotationFrameReport), MidSideRotationError> {
        let input_metrics =
            evaluate_correlation(left, right, self.config.min_correlation_threshold)?;
        let mut out_left = Vec::with_capacity(left.len());
        let mut out_right = Vec::with_capacity(right.len());

        for idx in 0..left.len() {
            let sample = StereoSample::new(left[idx], right[idx])?;
            let rotated = self.process_sample(sample);
            out_left.push(rotated.left);
            out_right.push(rotated.right);
        }

        let rotated_metrics =
            evaluate_correlation(&out_left, &out_right, self.config.min_correlation_threshold)?;
        let protection = self.compute_mono_fold_guard(&rotated_metrics);

        if protection.protection_triggered {
            for idx in 0..out_left.len() {
                let sample = StereoSample {
                    left: out_left[idx],
                    right: out_right[idx],
                };
                let mut ms = encode_ms(sample, self.config.encoding);
                ms.mid = sanitize_zero(ms.mid * protection.applied_mid_gain);
                ms.side = sanitize_zero(ms.side * protection.applied_side_gain);
                let restored = decode_ms(ms, self.config.encoding);
                out_left[idx] = restored.left;
                out_right[idx] = restored.right;
            }
        }

        let output_metrics =
            evaluate_correlation(&out_left, &out_right, self.config.min_correlation_threshold)?;

        let energy_delta_db = if input_metrics.stereo_energy > DENORMAL_FLOOR
            && output_metrics.stereo_energy > DENORMAL_FLOOR
        {
            linear_to_db(output_metrics.stereo_energy / input_metrics.stereo_energy)
        } else {
            0.0
        };

        let report = RotationFrameReport {
            input_metrics,
            output_metrics,
            protection,
            matrix: self.lr_matrix,
            energy_delta_db: sanitize_zero(energy_delta_db),
            determinant: self.lr_matrix.determinant(),
            frame_count: left.len(),
            config_hash_fnv1a: self.config.fingerprint_fnv1a(),
        };

        Ok((out_left, out_right, report))
    }

    pub fn validate_output_compliance(
        &self,
        report: &RotationFrameReport,
    ) -> Result<(), MidSideRotationError> {
        if self.config.protection_mode == MonoFoldProtectionMode::StrictPhaseGuard {
            if report.output_metrics.pearson_correlation
                < self.config.min_correlation_threshold - 1.0e-6
            {
                return Err(MidSideRotationError::CorrelationLimitViolation {
                    measured: report.output_metrics.pearson_correlation,
                    minimum: self.config.min_correlation_threshold,
                });
            }
            if report.output_metrics.mono_fold_loss_db > self.config.max_mono_fold_loss_db + 1.0e-6
            {
                return Err(MidSideRotationError::MonoFoldLossExceeded {
                    loss_db: report.output_metrics.mono_fold_loss_db,
                    max_loss_db: self.config.max_mono_fold_loss_db,
                });
            }
        }
        Ok(())
    }
}

pub fn encode_ms(sample: StereoSample, convention: MsEncodingConvention) -> MidSideSample {
    match convention {
        MsEncodingConvention::SqrtHalfOrthonormal => MidSideSample {
            mid: sanitize_zero((sample.left + sample.right) * INV_SQRT_2),
            side: sanitize_zero((sample.left - sample.right) * INV_SQRT_2),
        },
        MsEncodingConvention::HalfSumDifference => MidSideSample {
            mid: sanitize_zero(0.5 * (sample.left + sample.right)),
            side: sanitize_zero(0.5 * (sample.left - sample.right)),
        },
    }
}

pub fn decode_ms(ms: MidSideSample, convention: MsEncodingConvention) -> StereoSample {
    match convention {
        MsEncodingConvention::SqrtHalfOrthonormal => StereoSample {
            left: sanitize_zero((ms.mid + ms.side) * INV_SQRT_2),
            right: sanitize_zero((ms.mid - ms.side) * INV_SQRT_2),
        },
        MsEncodingConvention::HalfSumDifference => StereoSample {
            left: sanitize_zero(ms.mid + ms.side),
            right: sanitize_zero(ms.mid - ms.side),
        },
    }
}

pub fn build_ms_rotation_matrix(
    angle_deg: f64,
    mode: RotationMode,
) -> Result<RotationMatrix2x2, MidSideRotationError> {
    check_finite("angle_deg", angle_deg)?;
    if angle_deg < MIN_ANGLE_DEG || angle_deg > MAX_ANGLE_DEG {
        return Err(MidSideRotationError::OutOfRangeAngle {
            angle_deg,
            min_deg: MIN_ANGLE_DEG,
            max_deg: MAX_ANGLE_DEG,
        });
    }
    let rad = angle_deg.to_radians();
    match mode {
        RotationMode::PhasePreservingMatrix => RotationMatrix2x2::from_radians(rad),
        RotationMode::ConstantPowerAzimuth => {
            let half_rad = 0.5 * rad;
            RotationMatrix2x2::from_radians(half_rad)
        }
        RotationMode::SymmetricStereoMirrorSafe => {
            let clamped = rad.clamp(-core::f64::consts::FRAC_PI_2, core::f64::consts::FRAC_PI_2);
            RotationMatrix2x2::from_radians(clamped)
        }
    }
}

pub fn build_lr_composite_matrix(
    config: &RotationSpecConfig,
    ms_rotation: RotationMatrix2x2,
) -> Result<RotationMatrix2x2, MidSideRotationError> {
    config.validate()?;
    let encode = match config.encoding {
        MsEncodingConvention::SqrtHalfOrthonormal => RotationMatrix2x2 {
            m00: INV_SQRT_2,
            m01: INV_SQRT_2,
            m10: INV_SQRT_2,
            m11: -INV_SQRT_2,
        },
        MsEncodingConvention::HalfSumDifference => RotationMatrix2x2 {
            m00: 0.5,
            m01: 0.5,
            m10: 0.5,
            m11: -0.5,
        },
    };
    let decode = match config.encoding {
        MsEncodingConvention::SqrtHalfOrthonormal => RotationMatrix2x2 {
            m00: INV_SQRT_2,
            m01: INV_SQRT_2,
            m10: INV_SQRT_2,
            m11: -INV_SQRT_2,
        },
        MsEncodingConvention::HalfSumDifference => RotationMatrix2x2 {
            m00: 1.0,
            m01: 1.0,
            m10: 1.0,
            m11: -1.0,
        },
    };

    let mid_gain = db_to_linear(config.mid_trim_db);
    let side_sign = if config.invert_side_phase { -1.0 } else { 1.0 };
    let side_gain = side_sign * config.stereo_width * db_to_linear(config.side_trim_db);
    let width_norm = if config.preserve_energy {
        let base_norm = (0.5 * (1.0 + config.stereo_width * config.stereo_width)).sqrt();
        if base_norm > DENORMAL_FLOOR {
            1.0 / base_norm
        } else {
            1.0
        }
    } else {
        1.0
    };

    let shaping = RotationMatrix2x2 {
        m00: sanitize_zero(mid_gain * width_norm),
        m01: 0.0,
        m10: 0.0,
        m11: sanitize_zero(side_gain * width_norm),
    };

    Ok(decode
        .multiply(shaping)
        .multiply(ms_rotation)
        .multiply(encode))
}

pub fn evaluate_correlation(
    left: &[f64],
    right: &[f64],
    min_correlation_threshold: f64,
) -> Result<CorrelationMetrics, MidSideRotationError> {
    if left.len() != right.len() {
        return Err(MidSideRotationError::BufferLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(MidSideRotationError::EmptyBuffer);
    }
    check_finite("min_correlation_threshold", min_correlation_threshold)?;
    if min_correlation_threshold < -1.0 || min_correlation_threshold > 1.0 {
        return Err(MidSideRotationError::InvalidCorrelationThreshold {
            threshold: min_correlation_threshold,
        });
    }

    let n = left.len() as f64;
    let mut sum_l2 = 0.0;
    let mut sum_r2 = 0.0;
    let mut sum_lr = 0.0;
    let mut sum_m2 = 0.0;
    let mut sum_s2 = 0.0;

    for idx in 0..left.len() {
        let l = left[idx];
        let r = right[idx];
        check_finite("left", l)?;
        check_finite("right", r)?;
        let ls = sanitize_zero(l);
        let rs = sanitize_zero(r);
        let m = (ls + rs) * INV_SQRT_2;
        let s = (ls - rs) * INV_SQRT_2;
        sum_l2 += ls * ls;
        sum_r2 += rs * rs;
        sum_lr += ls * rs;
        sum_m2 += m * m;
        sum_s2 += s * s;
    }

    let left_rms = sanitize_zero((sum_l2 / n).sqrt());
    let right_rms = sanitize_zero((sum_r2 / n).sqrt());
    let mid_rms = sanitize_zero((sum_m2 / n).sqrt());
    let side_rms = sanitize_zero((sum_s2 / n).sqrt());

    let denom = (sum_l2 * sum_r2).sqrt();
    let pearson_correlation = if denom <= DENORMAL_FLOOR {
        if sum_l2 <= DENORMAL_FLOOR && sum_r2 <= DENORMAL_FLOOR {
            1.0
        } else {
            0.0
        }
    } else {
        sanitize_zero(clamp_unit(sum_lr / denom))
    };

    let side_to_mid_ratio_db = if mid_rms <= DENORMAL_FLOOR {
        if side_rms <= DENORMAL_FLOOR {
            0.0
        } else {
            MAX_MONO_LOSS_DB
        }
    } else if side_rms <= DENORMAL_FLOOR {
        DB_FLOOR
    } else {
        sanitize_zero(linear_to_db(side_rms / mid_rms))
    };

    let stereo_energy = sanitize_zero((sum_l2 + sum_r2) / n);
    let mono_energy = sanitize_zero(sum_m2 / n);
    let mono_fold_loss_db = if stereo_energy <= DENORMAL_FLOOR {
        0.0
    } else if mono_energy <= DENORMAL_FLOOR {
        MAX_MONO_LOSS_DB
    } else {
        let ratio = (stereo_energy / mono_energy).max(1.0);
        sanitize_zero(linear_to_db(ratio))
    };

    Ok(CorrelationMetrics {
        left_rms,
        right_rms,
        mid_rms,
        side_rms,
        pearson_correlation,
        side_to_mid_ratio_db,
        stereo_energy,
        mono_energy,
        mono_fold_loss_db,
        phase_safe: pearson_correlation >= min_correlation_threshold,
    })
}

pub fn verify_roundtrip_identity(
    left: &[f64],
    right: &[f64],
    convention: MsEncodingConvention,
) -> Result<f64, MidSideRotationError> {
    if left.len() != right.len() {
        return Err(MidSideRotationError::BufferLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(MidSideRotationError::EmptyBuffer);
    }

    let mut max_err = 0.0_f64;
    for idx in 0..left.len() {
        let sample = StereoSample::new(left[idx], right[idx])?;
        let ms = encode_ms(sample, convention);
        let restored = decode_ms(ms, convention);
        let err_l = (sample.left - restored.left).abs();
        let err_r = (sample.right - restored.right).abs();
        if err_l > max_err {
            max_err = err_l;
        }
        if err_r > max_err {
            max_err = err_r;
        }
    }
    Ok(sanitize_zero(max_err))
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= DB_FLOOR {
        return 0.0;
    }
    sanitize_zero(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= DENORMAL_FLOOR {
        return DB_FLOOR;
    }
    sanitize_zero((20.0 * linear.log10()).max(DB_FLOOR))
}

fn check_finite(field: &'static str, value: f64) -> Result<(), MidSideRotationError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(MidSideRotationError::NonFiniteInput { field })
    }
}

fn sanitize_zero(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn clamp_unit(value: f64) -> f64 {
    if value < -1.0 {
        -1.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= byte as u64;
    hash.wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash = fnv1a_byte(hash, *byte);
    }
    hash
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = sanitize_zero(value);
    fnv1a_bytes(hash, &normalized.to_bits().to_le_bytes())
}

#[cfg(test)]
mod tests;
