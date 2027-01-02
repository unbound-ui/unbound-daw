use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Clone, Debug, PartialEq)]
pub enum FaderSpecError {
    InvalidParameter {
        field: String,
        detail: String,
    },
    OutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    NonFiniteValue {
        field: String,
    },
    InvalidBreakpointCurve {
        detail: String,
    },
    InvalidDetentConfig {
        detail: String,
    },
    InvalidGeometry {
        detail: String,
    },
    EmptyTickCandidates,
    DuplicateTickLabel {
        label: String,
    },
    InvalidStepPolicy {
        detail: String,
    },
}

impl FaderSpecError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidParameter { .. } => "FADER_INVALID_PARAMETER",
            Self::OutOfRange { .. } => "FADER_OUT_OF_RANGE",
            Self::NonFiniteValue { .. } => "FADER_NON_FINITE_VALUE",
            Self::InvalidBreakpointCurve { .. } => "FADER_INVALID_BREAKPOINT_CURVE",
            Self::InvalidDetentConfig { .. } => "FADER_INVALID_DETENT_CONFIG",
            Self::InvalidGeometry { .. } => "FADER_INVALID_GEOMETRY",
            Self::EmptyTickCandidates => "FADER_EMPTY_TICK_CANDIDATES",
            Self::DuplicateTickLabel { .. } => "FADER_DUPLICATE_TICK_LABEL",
            Self::InvalidStepPolicy { .. } => "FADER_INVALID_STEP_POLICY",
        }
    }

    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidParameter { field, detail } => {
                format!("参数「{field}」无效：{detail}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                format!("参数「{field}」取值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::NonFiniteValue { field } => {
                format!("参数「{field}」必须为有限实数")
            }
            Self::InvalidBreakpointCurve { detail } => {
                format!("分段推子曲线定义无效：{detail}")
            }
            Self::InvalidDetentConfig { detail } => {
                format!("磁吸死区配置无效：{detail}")
            }
            Self::InvalidGeometry { detail } => {
                format!("推子几何尺寸无效：{detail}")
            }
            Self::EmptyTickCandidates => "刻度候选列表不能为空".to_string(),
            Self::DuplicateTickLabel { label } => {
                format!("刻度标签「{label}」重复定义")
            }
            Self::InvalidStepPolicy { detail } => {
                format!("微调步进策略无效：{detail}")
            }
        }
    }
}

impl fmt::Display for FaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for FaderSpecError {}

fn require_finite(field: &str, value: f64) -> Result<f64, FaderSpecError> {
    if !value.is_finite() {
        return Err(FaderSpecError::NonFiniteValue {
            field: field.to_string(),
        });
    }
    Ok(normalize_zero(value))
}

fn require_range(field: &str, value: f64, min: f64, max: f64) -> Result<f64, FaderSpecError> {
    let v = require_finite(field, value)?;
    if v < min || v > max {
        return Err(FaderSpecError::OutOfRange {
            field: field.to_string(),
            value: v,
            min,
            max,
        });
    }
    Ok(v)
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01B3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let bits = normalize_zero(value).to_bits();
    fnv1a_update(hash, &bits.to_le_bytes());
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaderLevel {
    NegInfinity,
    Decibels(f64),
}

impl FaderLevel {
    pub fn decibels(value: f64) -> Result<Self, FaderSpecError> {
        let v = require_finite("decibels", value)?;
        Ok(Self::Decibels(v))
    }

    pub fn is_neg_infinity(self) -> bool {
        matches!(self, Self::NegInfinity)
    }

    pub fn as_db_option(self) -> Option<f64> {
        match self {
            Self::NegInfinity => None,
            Self::Decibels(db) => Some(normalize_zero(db)),
        }
    }

    pub fn to_linear_gain(self) -> Result<f64, FaderSpecError> {
        match self {
            Self::NegInfinity => Ok(0.0),
            Self::Decibels(db) => {
                let valid = require_finite("decibels", db)?;
                let gain = 10.0_f64.powf(valid / 20.0);
                if !gain.is_finite() {
                    return Err(FaderSpecError::NonFiniteValue {
                        field: "linear_gain".to_string(),
                    });
                }
                Ok(normalize_zero(gain))
            }
        }
    }

    pub fn from_linear_gain(gain: f64, floor_db: f64) -> Result<Self, FaderSpecError> {
        let g = require_finite("linear_gain", gain)?;
        let floor = require_finite("floor_db", floor_db)?;
        if g < 0.0 {
            return Err(FaderSpecError::OutOfRange {
                field: "linear_gain".to_string(),
                value: g,
                min: 0.0,
                max: f64::MAX,
            });
        }
        if g == 0.0 {
            return Ok(Self::NegInfinity);
        }
        let db = 20.0 * g.log10();
        if !db.is_finite() || db <= floor {
            return Ok(Self::NegInfinity);
        }
        Ok(Self::Decibels(normalize_zero(db)))
    }

    pub fn format_short(self) -> String {
        match self {
            Self::NegInfinity => "-∞".to_string(),
            Self::Decibels(db) => {
                let v = normalize_zero(db);
                if v > 0.0 {
                    if (v - v.round()).abs() < 1.0e-6 {
                        format!("+{:.0}", v)
                    } else {
                        format!("+{:.1}", v)
                    }
                } else if (v - v.round()).abs() < 1.0e-6 {
                    format!("{:.0}", v)
                } else {
                    format!("{:.1}", v)
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveBreakpoint {
    pub norm: f64,
    pub db: f64,
}

impl CurveBreakpoint {
    pub fn new(norm: f64, db: f64) -> Result<Self, FaderSpecError> {
        let n = require_range("breakpoint.norm", norm, 0.0, 1.0)?;
        let d = require_finite("breakpoint.db", db)?;
        Ok(Self { norm: n, db: d })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FaderTaperKind {
    Iec60268_18Plus10,
    Iec60268_18Plus12,
    ConsolePower {
        min_db: f64,
        max_db: f64,
        unity_norm: f64,
    },
    LinearDb {
        min_db: f64,
        max_db: f64,
    },
    CustomPiecewise {
        breakpoints: Vec<CurveBreakpoint>,
        floor_is_neg_inf: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct FaderTaperProfile {
    kind: FaderTaperKind,
    min_db: f64,
    max_db: f64,
    unity_norm: f64,
    floor_is_neg_inf: bool,
    breakpoints: Vec<CurveBreakpoint>,
}

impl FaderTaperProfile {
    pub fn iec60268_18_plus10() -> Self {
        Self {
            kind: FaderTaperKind::Iec60268_18Plus10,
            min_db: -90.0,
            max_db: 10.0,
            unity_norm: 0.75,
            floor_is_neg_inf: true,
            breakpoints: vec![
                CurveBreakpoint {
                    norm: 0.0,
                    db: -90.0,
                },
                CurveBreakpoint {
                    norm: 0.0625,
                    db: -60.0,
                },
                CurveBreakpoint {
                    norm: 0.25,
                    db: -30.0,
                },
                CurveBreakpoint {
                    norm: 0.5,
                    db: -10.0,
                },
                CurveBreakpoint {
                    norm: 0.75,
                    db: 0.0,
                },
                CurveBreakpoint {
                    norm: 1.0,
                    db: 10.0,
                },
            ],
        }
    }

    pub fn iec60268_18_plus12() -> Self {
        Self {
            kind: FaderTaperKind::Iec60268_18Plus12,
            min_db: -90.0,
            max_db: 12.0,
            unity_norm: 0.72,
            floor_is_neg_inf: true,
            breakpoints: vec![
                CurveBreakpoint {
                    norm: 0.0,
                    db: -90.0,
                },
                CurveBreakpoint {
                    norm: 0.06,
                    db: -60.0,
                },
                CurveBreakpoint {
                    norm: 0.24,
                    db: -30.0,
                },
                CurveBreakpoint {
                    norm: 0.48,
                    db: -10.0,
                },
                CurveBreakpoint {
                    norm: 0.72,
                    db: 0.0,
                },
                CurveBreakpoint {
                    norm: 1.0,
                    db: 12.0,
                },
            ],
        }
    }

    pub fn linear_db(min_db: f64, max_db: f64) -> Result<Self, FaderSpecError> {
        let min_v = require_finite("min_db", min_db)?;
        let max_v = require_finite("max_db", max_db)?;
        if max_v <= min_v {
            return Err(FaderSpecError::InvalidBreakpointCurve {
                detail: "最大分贝值必须严格大于最小分贝值".to_string(),
            });
        }
        let unity_norm = if min_v <= 0.0 && max_v >= 0.0 {
            (0.0 - min_v) / (max_v - min_v)
        } else {
            1.0
        };
        Ok(Self {
            kind: FaderTaperKind::LinearDb {
                min_db: min_v,
                max_db: max_v,
            },
            min_db: min_v,
            max_db: max_v,
            unity_norm,
            floor_is_neg_inf: true,
            breakpoints: vec![
                CurveBreakpoint {
                    norm: 0.0,
                    db: min_v,
                },
                CurveBreakpoint {
                    norm: 1.0,
                    db: max_v,
                },
            ],
        })
    }

    pub fn console_power(
        min_db: f64,
        max_db: f64,
        unity_norm: f64,
    ) -> Result<Self, FaderSpecError> {
        let min_v = require_finite("min_db", min_db)?;
        let max_v = require_finite("max_db", max_db)?;
        let u_norm = require_range("unity_norm", unity_norm, 0.2, 0.95)?;
        if min_v >= 0.0 || max_v <= 0.0 {
            return Err(FaderSpecError::InvalidBreakpointCurve {
                detail: "对数幂曲线要求最小分贝值小于 0 且最大分贝值大于 0".to_string(),
            });
        }
        Ok(Self {
            kind: FaderTaperKind::ConsolePower {
                min_db: min_v,
                max_db: max_v,
                unity_norm: u_norm,
            },
            min_db: min_v,
            max_db: max_v,
            unity_norm: u_norm,
            floor_is_neg_inf: true,
            breakpoints: Vec::new(),
        })
    }

    pub fn custom_piecewise(
        breakpoints: Vec<CurveBreakpoint>,
        floor_is_neg_inf: bool,
    ) -> Result<Self, FaderSpecError> {
        if breakpoints.len() < 2 {
            return Err(FaderSpecError::InvalidBreakpointCurve {
                detail: "至少需要 2 个断点才能构成推子曲线".to_string(),
            });
        }
        let first = breakpoints[0];
        let last = breakpoints[breakpoints.len() - 1];
        if first.norm != 0.0 || last.norm != 1.0 {
            return Err(FaderSpecError::InvalidBreakpointCurve {
                detail: "首断点归一化位置必须为 0.0，末断点必须为 1.0".to_string(),
            });
        }
        for idx in 1..breakpoints.len() {
            let prev = breakpoints[idx - 1];
            let curr = breakpoints[idx];
            require_range("breakpoint.norm", curr.norm, 0.0, 1.0)?;
            require_finite("breakpoint.db", curr.db)?;
            if curr.norm <= prev.norm {
                return Err(FaderSpecError::InvalidBreakpointCurve {
                    detail: "断点归一化位置必须严格递增".to_string(),
                });
            }
            if curr.db <= prev.db {
                return Err(FaderSpecError::InvalidBreakpointCurve {
                    detail: "断点分贝值必须严格递增".to_string(),
                });
            }
        }
        let min_db = first.db;
        let max_db = last.db;
        let unity_norm = if min_db <= 0.0 && max_db >= 0.0 {
            interpolate_db_to_norm(&breakpoints, 0.0)
        } else {
            1.0
        };
        Ok(Self {
            kind: FaderTaperKind::CustomPiecewise {
                breakpoints: breakpoints.clone(),
                floor_is_neg_inf,
            },
            min_db,
            max_db,
            unity_norm,
            floor_is_neg_inf,
            breakpoints,
        })
    }

    pub fn kind(&self) -> &FaderTaperKind {
        &self.kind
    }

    pub fn min_db(&self) -> f64 {
        self.min_db
    }

    pub fn max_db(&self) -> f64 {
        self.max_db
    }

    pub fn unity_norm(&self) -> f64 {
        self.unity_norm
    }

    pub fn floor_is_neg_inf(&self) -> bool {
        self.floor_is_neg_inf
    }

    pub fn breakpoints(&self) -> &[CurveBreakpoint] {
        &self.breakpoints
    }

    pub fn norm_to_level(&self, norm: f64) -> Result<FaderLevel, FaderSpecError> {
        let n = require_range("norm", norm, 0.0, 1.0)?;
        if n == 0.0 && self.floor_is_neg_inf {
            return Ok(FaderLevel::NegInfinity);
        }
        let db = match &self.kind {
            FaderTaperKind::Iec60268_18Plus10
            | FaderTaperKind::Iec60268_18Plus12
            | FaderTaperKind::CustomPiecewise { .. } => {
                interpolate_norm_to_db(&self.breakpoints, n)
            }
            FaderTaperKind::LinearDb { min_db, max_db } => min_db + n * (max_db - min_db),
            FaderTaperKind::ConsolePower {
                min_db,
                max_db,
                unity_norm,
            } => {
                if n <= *unity_norm {
                    let ratio = n / unity_norm;
                    let shaped = ratio.powf(0.5);
                    min_db + shaped * (0.0 - min_db)
                } else {
                    let ratio = (n - unity_norm) / (1.0 - unity_norm);
                    ratio * max_db
                }
            }
        };
        Ok(FaderLevel::Decibels(normalize_zero(db)))
    }

    pub fn level_to_norm(&self, level: FaderLevel) -> Result<f64, FaderSpecError> {
        match level {
            FaderLevel::NegInfinity => Ok(0.0),
            FaderLevel::Decibels(raw_db) => {
                let db = require_finite("db", raw_db)?;
                if db <= self.min_db {
                    return Ok(0.0);
                }
                if db >= self.max_db {
                    return Ok(1.0);
                }
                let norm = match &self.kind {
                    FaderTaperKind::Iec60268_18Plus10
                    | FaderTaperKind::Iec60268_18Plus12
                    | FaderTaperKind::CustomPiecewise { .. } => {
                        interpolate_db_to_norm(&self.breakpoints, db)
                    }
                    FaderTaperKind::LinearDb { min_db, max_db } => {
                        (db - min_db) / (max_db - min_db)
                    }
                    FaderTaperKind::ConsolePower {
                        min_db,
                        max_db,
                        unity_norm,
                    } => {
                        if db <= 0.0 {
                            let shaped = (db - min_db) / (0.0 - min_db);
                            unity_norm * shaped * shaped
                        } else {
                            unity_norm + (db / max_db) * (1.0 - unity_norm)
                        }
                    }
                };
                Ok(normalize_zero(norm.clamp(0.0, 1.0)))
            }
        }
    }

    pub fn norm_to_linear_gain(&self, norm: f64) -> Result<f64, FaderSpecError> {
        self.norm_to_level(norm)?.to_linear_gain()
    }

    pub fn linear_gain_to_norm(&self, gain: f64) -> Result<f64, FaderSpecError> {
        let level = FaderLevel::from_linear_gain(gain, self.min_db)?;
        self.level_to_norm(level)
    }

    pub fn round_trip_max_error_db(&self, sample_count: usize) -> Result<f64, FaderSpecError> {
        if sample_count < 2 {
            return Err(FaderSpecError::InvalidParameter {
                field: "sample_count".to_string(),
                detail: "采样点数必须不少于 2".to_string(),
            });
        }
        let mut max_err = 0.0_f64;
        for idx in 1..sample_count {
            let norm = idx as f64 / (sample_count - 1) as f64;
            let level = self.norm_to_level(norm)?;
            let back_norm = self.level_to_norm(level)?;
            let back_level = self.norm_to_level(back_norm)?;
            if let (Some(a), Some(b)) = (level.as_db_option(), back_level.as_db_option()) {
                let err = (a - b).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        Ok(max_err)
    }
}

fn interpolate_norm_to_db(breakpoints: &[CurveBreakpoint], norm: f64) -> f64 {
    if norm <= breakpoints[0].norm {
        return breakpoints[0].db;
    }
    let last_idx = breakpoints.len() - 1;
    if norm >= breakpoints[last_idx].norm {
        return breakpoints[last_idx].db;
    }
    for idx in 1..breakpoints.len() {
        let a = breakpoints[idx - 1];
        let b = breakpoints[idx];
        if norm <= b.norm {
            let t = (norm - a.norm) / (b.norm - a.norm);
            return a.db + t * (b.db - a.db);
        }
    }
    breakpoints[last_idx].db
}

fn interpolate_db_to_norm(breakpoints: &[CurveBreakpoint], db: f64) -> f64 {
    if db <= breakpoints[0].db {
        return breakpoints[0].norm;
    }
    let last_idx = breakpoints.len() - 1;
    if db >= breakpoints[last_idx].db {
        return breakpoints[last_idx].norm;
    }
    for idx in 1..breakpoints.len() {
        let a = breakpoints[idx - 1];
        let b = breakpoints[idx];
        if db <= b.db {
            let t = (db - a.db) / (b.db - a.db);
            return a.norm + t * (b.norm - a.norm);
        }
    }
    breakpoints[last_idx].norm
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetentConfig {
    pub enabled: bool,
    pub target_db: f64,
    pub capture_half_width_norm: f64,
    pub release_half_width_norm: f64,
    pub visual_notch_px: f64,
}

impl Default for DetentConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            target_db: 0.0,
            capture_half_width_norm: 0.014,
            release_half_width_norm: 0.024,
            visual_notch_px: 3.0,
        }
    }
}

impl DetentConfig {
    pub fn validate(&self, profile: &FaderTaperProfile) -> Result<f64, FaderSpecError> {
        let target_db = require_finite("detent.target_db", self.target_db)?;
        let capture = require_finite(
            "detent.capture_half_width_norm",
            self.capture_half_width_norm,
        )?;
        let release = require_finite(
            "detent.release_half_width_norm",
            self.release_half_width_norm,
        )?;
        let notch = require_finite("detent.visual_notch_px", self.visual_notch_px)?;
        if capture < 0.0 || capture > 0.25 {
            return Err(FaderSpecError::InvalidDetentConfig {
                detail: "磁吸捕获半宽必须位于 [0.0, 0.25] 区间内".to_string(),
            });
        }
        if release < capture || release > 0.35 {
            return Err(FaderSpecError::InvalidDetentConfig {
                detail: "磁吸释放半宽必须不小于捕获半宽且不超过 0.35".to_string(),
            });
        }
        if notch < 0.0 || notch > 16.0 {
            return Err(FaderSpecError::InvalidDetentConfig {
                detail: "磁吸视觉刻度缺口尺寸必须位于 [0.0, 16.0] 像素内".to_string(),
            });
        }
        if target_db < profile.min_db() || target_db > profile.max_db() {
            return Err(FaderSpecError::InvalidDetentConfig {
                detail: "磁吸目标分贝值超出当前推子曲线范围".to_string(),
            });
        }
        profile.level_to_norm(FaderLevel::Decibels(target_db))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetentTransition {
    None,
    Captured,
    Released,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetentResult {
    pub raw_norm: f64,
    pub effective_norm: f64,
    pub target_norm: f64,
    pub snapped: bool,
    pub transition: DetentTransition,
    pub delta_norm: f64,
    pub effective_level: FaderLevel,
}

pub fn apply_unity_detent(
    raw_norm: f64,
    previously_snapped: bool,
    profile: &FaderTaperProfile,
    config: &DetentConfig,
) -> Result<DetentResult, FaderSpecError> {
    let raw = require_range("raw_norm", raw_norm, 0.0, 1.0)?;
    let target_norm = config.validate(profile)?;
    if !config.enabled {
        let level = profile.norm_to_level(raw)?;
        return Ok(DetentResult {
            raw_norm: raw,
            effective_norm: raw,
            target_norm,
            snapped: false,
            transition: if previously_snapped {
                DetentTransition::Released
            } else {
                DetentTransition::None
            },
            delta_norm: 0.0,
            effective_level: level,
        });
    }
    let dist = (raw - target_norm).abs();
    let should_snap = if previously_snapped {
        dist <= config.release_half_width_norm
    } else {
        dist <= config.capture_half_width_norm
    };
    let effective_norm = if should_snap { target_norm } else { raw };
    let transition = match (previously_snapped, should_snap) {
        (false, true) => DetentTransition::Captured,
        (true, false) => DetentTransition::Released,
        _ => DetentTransition::None,
    };
    let effective_level = if should_snap {
        FaderLevel::Decibels(normalize_zero(config.target_db))
    } else {
        profile.norm_to_level(effective_norm)?
    };
    Ok(DetentResult {
        raw_norm: raw,
        effective_norm,
        target_norm,
        snapped: should_snap,
        transition,
        delta_norm: normalize_zero(effective_norm - raw),
        effective_level,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct DetentTracker {
    config: DetentConfig,
    snapped: bool,
    last_raw_norm: f64,
    capture_count: u64,
    release_count: u64,
}

impl DetentTracker {
    pub fn new(config: DetentConfig, profile: &FaderTaperProfile) -> Result<Self, FaderSpecError> {
        config.validate(profile)?;
        Ok(Self {
            config,
            snapped: false,
            last_raw_norm: profile.unity_norm(),
            capture_count: 0,
            release_count: 0,
        })
    }

    pub fn config(&self) -> &DetentConfig {
        &self.config
    }

    pub fn is_snapped(&self) -> bool {
        self.snapped
    }

    pub fn capture_count(&self) -> u64 {
        self.capture_count
    }

    pub fn release_count(&self) -> u64 {
        self.release_count
    }

    pub fn update(
        &mut self,
        raw_norm: f64,
        profile: &FaderTaperProfile,
    ) -> Result<DetentResult, FaderSpecError> {
        let res = apply_unity_detent(raw_norm, self.snapped, profile, &self.config)?;
        self.snapped = res.snapped;
        self.last_raw_norm = res.raw_norm;
        match res.transition {
            DetentTransition::Captured => {
                self.capture_count = self.capture_count.saturating_add(1);
            }
            DetentTransition::Released => {
                self.release_count = self.release_count.saturating_add(1);
            }
            DetentTransition::None => {}
        }
        Ok(res)
    }

    pub fn force_release(&mut self) {
        if self.snapped {
            self.snapped = false;
            self.release_count = self.release_count.saturating_add(1);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DensityTier {
    Compact,
    Standard,
    Tall,
    Expanded,
    Broadcast,
}

impl DensityTier {
    pub fn from_usable_height(usable_height_px: f64) -> Self {
        if usable_height_px < 110.0 {
            Self::Compact
        } else if usable_height_px < 190.0 {
            Self::Standard
        } else if usable_height_px < 290.0 {
            Self::Tall
        } else if usable_height_px < 420.0 {
            Self::Expanded
        } else {
            Self::Broadcast
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Compact => "紧凑",
            Self::Standard => "标准",
            Self::Tall => "加高",
            Self::Expanded => "扩展",
            Self::Broadcast => "广播级",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaderGeometry {
    pub track_height_px: f64,
    pub top_padding_px: f64,
    pub bottom_padding_px: f64,
    pub cap_height_px: f64,
    pub label_font_height_px: f64,
    pub min_label_gap_px: f64,
    pub min_minor_tick_gap_px: f64,
}

impl FaderGeometry {
    pub fn standard(track_height_px: f64) -> Result<Self, FaderSpecError> {
        let geom = Self {
            track_height_px,
            top_padding_px: 12.0,
            bottom_padding_px: 12.0,
            cap_height_px: 26.0,
            label_font_height_px: 10.0,
            min_label_gap_px: 4.0,
            min_minor_tick_gap_px: 3.0,
        };
        geom.validate()?;
        Ok(geom)
    }

    pub fn validate(&self) -> Result<(), FaderSpecError> {
        let track = require_finite("geometry.track_height_px", self.track_height_px)?;
        let top = require_finite("geometry.top_padding_px", self.top_padding_px)?;
        let bottom = require_finite("geometry.bottom_padding_px", self.bottom_padding_px)?;
        let cap = require_finite("geometry.cap_height_px", self.cap_height_px)?;
        let font = require_finite("geometry.label_font_height_px", self.label_font_height_px)?;
        let label_gap = require_finite("geometry.min_label_gap_px", self.min_label_gap_px)?;
        let tick_gap =
            require_finite("geometry.min_minor_tick_gap_px", self.min_minor_tick_gap_px)?;
        if track <= 0.0 {
            return Err(FaderSpecError::InvalidGeometry {
                detail: "轨道总高度必须大于 0".to_string(),
            });
        }
        if top < 0.0 || bottom < 0.0 || cap < 0.0 {
            return Err(FaderSpecError::InvalidGeometry {
                detail: "边距与推子帽高度不能为负".to_string(),
            });
        }
        if font <= 0.0 {
            return Err(FaderSpecError::InvalidGeometry {
                detail: "标签字体高度必须大于 0".to_string(),
            });
        }
        if label_gap < 0.0 || tick_gap < 0.0 {
            return Err(FaderSpecError::InvalidGeometry {
                detail: "标签间距与次刻度间距不能为负".to_string(),
            });
        }
        let usable = track - top - bottom - cap;
        if usable <= 8.0 {
            return Err(FaderSpecError::InvalidGeometry {
                detail: "可用推子行程高度必须大于 8 像素".to_string(),
            });
        }
        Ok(())
    }

    pub fn usable_travel_px(&self) -> f64 {
        self.track_height_px - self.top_padding_px - self.bottom_padding_px - self.cap_height_px
    }

    pub fn norm_to_y_px(&self, norm: f64) -> Result<f64, FaderSpecError> {
        self.validate()?;
        let n = require_range("norm", norm, 0.0, 1.0)?;
        let top_center = self.top_padding_px + self.cap_height_px * 0.5;
        let y = top_center + (1.0 - n) * self.usable_travel_px();
        Ok(normalize_zero(y))
    }

    pub fn y_px_to_norm(&self, y_px: f64) -> Result<f64, FaderSpecError> {
        self.validate()?;
        let y = require_finite("y_px", y_px)?;
        let top_center = self.top_padding_px + self.cap_height_px * 0.5;
        let n = 1.0 - (y - top_center) / self.usable_travel_px();
        Ok(normalize_zero(n.clamp(0.0, 1.0)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TickPriority {
    Minor,
    Secondary,
    Major,
    Critical,
}

impl TickPriority {
    pub fn rank(self) -> u8 {
        match self {
            Self::Critical => 3,
            Self::Major => 2,
            Self::Secondary => 1,
            Self::Minor => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TickCandidate {
    pub label: String,
    pub level: FaderLevel,
    pub priority: TickPriority,
    pub draw_major_line: bool,
}

impl TickCandidate {
    pub fn new(
        label: impl Into<String>,
        level: FaderLevel,
        priority: TickPriority,
        draw_major_line: bool,
    ) -> Self {
        Self {
            label: label.into(),
            level,
            priority,
            draw_major_line,
        }
    }
}

pub fn default_iec_tick_candidates(profile: &FaderTaperProfile) -> Vec<TickCandidate> {
    let mut items = Vec::new();
    let max_db = profile.max_db();
    let max_label = FaderLevel::Decibels(max_db).format_short();
    items.push(TickCandidate::new(
        max_label,
        FaderLevel::Decibels(max_db),
        TickPriority::Critical,
        true,
    ));

    let preset: &[(f64, TickPriority, bool)] = &[
        (9.0, TickPriority::Minor, false),
        (6.0, TickPriority::Major, true),
        (3.0, TickPriority::Secondary, false),
        (0.0, TickPriority::Critical, true),
        (-3.0, TickPriority::Secondary, false),
        (-5.0, TickPriority::Secondary, false),
        (-6.0, TickPriority::Major, true),
        (-10.0, TickPriority::Major, true),
        (-15.0, TickPriority::Secondary, false),
        (-20.0, TickPriority::Major, true),
        (-25.0, TickPriority::Minor, false),
        (-30.0, TickPriority::Major, true),
        (-40.0, TickPriority::Major, true),
        (-50.0, TickPriority::Secondary, false),
        (-60.0, TickPriority::Major, true),
        (-70.0, TickPriority::Minor, false),
        (-80.0, TickPriority::Minor, false),
    ];

    for &(db, priority, draw_major_line) in preset {
        if db > profile.min_db() && db < max_db {
            let level = FaderLevel::Decibels(db);
            items.push(TickCandidate::new(
                level.format_short(),
                level,
                priority,
                draw_major_line,
            ));
        }
    }

    if profile.floor_is_neg_inf() {
        items.push(TickCandidate::new(
            "-∞",
            FaderLevel::NegInfinity,
            TickPriority::Critical,
            true,
        ));
    } else {
        let min_level = FaderLevel::Decibels(profile.min_db());
        items.push(TickCandidate::new(
            min_level.format_short(),
            min_level,
            TickPriority::Critical,
            true,
        ));
    }

    items
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedTick {
    pub label: String,
    pub level: FaderLevel,
    pub norm: f64,
    pub y_px: f64,
    pub priority: TickPriority,
    pub draw_major_line: bool,
    pub show_line: bool,
    pub show_label: bool,
    pub suppressed_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TickLayoutPlan {
    pub density_tier: DensityTier,
    pub usable_travel_px: f64,
    pub placed_ticks: Vec<PlacedTick>,
    pub visible_labels: Vec<String>,
    pub suppressed_labels: BTreeMap<String, String>,
    pub visible_line_count: usize,
    pub critical_collision_count: usize,
    pub fingerprint_hex: String,
}

fn label_boxes_collide(a_y: f64, b_y: f64, font_h: f64, min_gap: f64) -> bool {
    (a_y - b_y).abs() < (font_h + min_gap)
}

pub fn layout_fader_ticks(
    profile: &FaderTaperProfile,
    geometry: &FaderGeometry,
    candidates: &[TickCandidate],
) -> Result<TickLayoutPlan, FaderSpecError> {
    geometry.validate()?;
    if candidates.is_empty() {
        return Err(FaderSpecError::EmptyTickCandidates);
    }

    let mut seen_labels = BTreeSet::new();
    let mut evaluated = Vec::with_capacity(candidates.len());
    for cand in candidates {
        if cand.label.trim().is_empty() {
            return Err(FaderSpecError::InvalidParameter {
                field: "tick.label".to_string(),
                detail: "刻度标签文本不能为空白".to_string(),
            });
        }
        if !seen_labels.insert(cand.label.clone()) {
            return Err(FaderSpecError::DuplicateTickLabel {
                label: cand.label.clone(),
            });
        }
        let norm = profile.level_to_norm(cand.level)?;
        let y_px = geometry.norm_to_y_px(norm)?;
        evaluated.push(PlacedTick {
            label: cand.label.clone(),
            level: cand.level,
            norm,
            y_px,
            priority: cand.priority,
            draw_major_line: cand.draw_major_line,
            show_line: false,
            show_label: false,
            suppressed_reason: None,
        });
    }

    let mut order: Vec<usize> = (0..evaluated.len()).collect();
    order.sort_by(|&a, &b| {
        let ta = &evaluated[a];
        let tb = &evaluated[b];
        tb.priority
            .rank()
            .cmp(&ta.priority.rank())
            .then_with(|| tb.norm.total_cmp(&ta.norm))
            .then_with(|| ta.label.cmp(&tb.label))
    });

    let mut accepted_label_ys: Vec<(f64, String, TickPriority)> = Vec::new();
    let mut accepted_line_ys: Vec<f64> = Vec::new();
    let mut critical_collision_count = 0usize;

    for idx in order {
        let tick_y = evaluated[idx].y_px;
        let tick_priority = evaluated[idx].priority;
        let tick_label = evaluated[idx].label.clone();

        let line_collides = accepted_line_ys
            .iter()
            .any(|&y| (y - tick_y).abs() < geometry.min_minor_tick_gap_px);
        if tick_priority == TickPriority::Critical || !line_collides {
            evaluated[idx].show_line = true;
            accepted_line_ys.push(tick_y);
        }

        let blocking = accepted_label_ys.iter().find(|(y, _, _)| {
            label_boxes_collide(
                *y,
                tick_y,
                geometry.label_font_height_px,
                geometry.min_label_gap_px,
            )
        });

        match blocking {
            None => {
                evaluated[idx].show_label = true;
                accepted_label_ys.push((tick_y, tick_label, tick_priority));
            }
            Some((_, blocker_label, _)) => {
                if tick_priority == TickPriority::Critical {
                    critical_collision_count = critical_collision_count.saturating_add(1);
                }
                evaluated[idx].show_label = false;
                evaluated[idx].suppressed_reason =
                    Some(format!("与高优先级标签「{blocker_label}」发生垂直避让冲突"));
            }
        }
    }

    evaluated.sort_by(|a, b| {
        b.norm
            .total_cmp(&a.norm)
            .then_with(|| a.label.cmp(&b.label))
    });

    let mut visible_labels = Vec::new();
    let mut suppressed_labels = BTreeMap::new();
    let mut visible_line_count = 0usize;

    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let usable_travel_px = geometry.usable_travel_px();
    let density_tier = DensityTier::from_usable_height(usable_travel_px);
    fnv1a_update_f64(&mut hash, usable_travel_px);
    fnv1a_update_f64(&mut hash, geometry.label_font_height_px);
    fnv1a_update_f64(&mut hash, geometry.min_label_gap_px);

    for tick in &evaluated {
        if tick.show_line {
            visible_line_count = visible_line_count.saturating_add(1);
        }
        if tick.show_label {
            visible_labels.push(tick.label.clone());
        } else if let Some(reason) = &tick.suppressed_reason {
            suppressed_labels.insert(tick.label.clone(), reason.clone());
        }
        fnv1a_update(&mut hash, tick.label.as_bytes());
        fnv1a_update_f64(&mut hash, tick.y_px);
        fnv1a_update(
            &mut hash,
            &[u8::from(tick.show_line), u8::from(tick.show_label)],
        );
    }

    let fingerprint_hex = format!("fstl-v1:{hash:016x}");

    Ok(TickLayoutPlan {
        density_tier,
        usable_travel_px,
        placed_ticks: evaluated,
        visible_labels,
        suppressed_labels,
        visible_line_count,
        critical_collision_count,
        fingerprint_hex,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepModifier {
    Normal,
    Fine,
    UltraFine,
    Coarse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaderStepPolicy {
    pub normal_db_step: f64,
    pub fine_db_step: f64,
    pub ultra_fine_db_step: f64,
    pub coarse_db_step: f64,
    pub normal_drag_scale: f64,
    pub fine_drag_scale: f64,
    pub ultra_fine_drag_scale: f64,
    pub coarse_drag_scale: f64,
}

impl Default for FaderStepPolicy {
    fn default() -> Self {
        Self {
            normal_db_step: 1.0,
            fine_db_step: 0.1,
            ultra_fine_db_step: 0.01,
            coarse_db_step: 3.0,
            normal_drag_scale: 1.0,
            fine_drag_scale: 0.2,
            ultra_fine_drag_scale: 0.05,
            coarse_drag_scale: 2.0,
        }
    }
}

impl FaderStepPolicy {
    pub fn validate(&self) -> Result<(), FaderSpecError> {
        let steps = [
            ("normal_db_step", self.normal_db_step),
            ("fine_db_step", self.fine_db_step),
            ("ultra_fine_db_step", self.ultra_fine_db_step),
            ("coarse_db_step", self.coarse_db_step),
        ];
        for (name, val) in steps {
            let v = require_finite(name, val)?;
            if v <= 0.0 {
                return Err(FaderSpecError::InvalidStepPolicy {
                    detail: format!("分贝步进「{name}」必须大于 0"),
                });
            }
        }
        let scales = [
            ("normal_drag_scale", self.normal_drag_scale),
            ("fine_drag_scale", self.fine_drag_scale),
            ("ultra_fine_drag_scale", self.ultra_fine_drag_scale),
            ("coarse_drag_scale", self.coarse_drag_scale),
        ];
        for (name, val) in scales {
            let v = require_finite(name, val)?;
            if v <= 0.0 || v > 10.0 {
                return Err(FaderSpecError::InvalidStepPolicy {
                    detail: format!("拖拽倍率「{name}」必须位于 (0.0, 10.0] 区间内"),
                });
            }
        }
        if self.ultra_fine_db_step > self.fine_db_step
            || self.fine_db_step > self.normal_db_step
            || self.normal_db_step > self.coarse_db_step
        {
            return Err(FaderSpecError::InvalidStepPolicy {
                detail: "步进大小必须满足 超微调 <= 微调 <= 常规 <= 粗调".to_string(),
            });
        }
        Ok(())
    }

    pub fn db_step_for(self, modifier: StepModifier) -> f64 {
        match modifier {
            StepModifier::Normal => self.normal_db_step,
            StepModifier::Fine => self.fine_db_step,
            StepModifier::UltraFine => self.ultra_fine_db_step,
            StepModifier::Coarse => self.coarse_db_step,
        }
    }

    pub fn drag_scale_for(self, modifier: StepModifier) -> f64 {
        match modifier {
            StepModifier::Normal => self.normal_drag_scale,
            StepModifier::Fine => self.fine_drag_scale,
            StepModifier::UltraFine => self.ultra_fine_drag_scale,
            StepModifier::Coarse => self.coarse_drag_scale,
        }
    }
}

pub fn nudge_fader_db(
    current: FaderLevel,
    steps: i32,
    modifier: StepModifier,
    profile: &FaderTaperProfile,
    policy: &FaderStepPolicy,
    detent: Option<&DetentConfig>,
) -> Result<(FaderLevel, f64, bool), FaderSpecError> {
    policy.validate()?;
    let step_db = policy.db_step_for(modifier);
    let base_db = match current {
        FaderLevel::NegInfinity => profile.min_db(),
        FaderLevel::Decibels(db) => require_finite("current_db", db)?,
    };
    let candidate_db = if steps == 0 {
        base_db
    } else if current.is_neg_infinity() && steps > 0 {
        profile.min_db() + f64::from(steps) * step_db
    } else {
        base_db + f64::from(steps) * step_db
    };

    if candidate_db <= profile.min_db() && profile.floor_is_neg_inf() {
        return Ok((FaderLevel::NegInfinity, 0.0, false));
    }
    let clamped_db = candidate_db.clamp(profile.min_db(), profile.max_db());
    let raw_norm = profile.level_to_norm(FaderLevel::Decibels(clamped_db))?;

    if let Some(cfg) = detent {
        let det = apply_unity_detent(raw_norm, false, profile, cfg)?;
        Ok((det.effective_level, det.effective_norm, det.snapped))
    } else {
        let level = FaderLevel::Decibels(normalize_zero(clamped_db));
        Ok((level, raw_norm, false))
    }
}

pub fn drag_delta_y_to_detent(
    start_norm: f64,
    delta_y_px: f64,
    modifier: StepModifier,
    geometry: &FaderGeometry,
    profile: &FaderTaperProfile,
    policy: &FaderStepPolicy,
    tracker: &mut DetentTracker,
) -> Result<DetentResult, FaderSpecError> {
    geometry.validate()?;
    policy.validate()?;
    let start = require_range("start_norm", start_norm, 0.0, 1.0)?;
    let dy = require_finite("delta_y_px", delta_y_px)?;
    let scale = policy.drag_scale_for(modifier);
    let delta_norm = (-dy / geometry.usable_travel_px()) * scale;
    let raw_norm = (start + delta_norm).clamp(0.0, 1.0);
    tracker.update(raw_norm, profile)
}

pub fn snap_db_to_step_grid(
    db: f64,
    modifier: StepModifier,
    policy: &FaderStepPolicy,
) -> Result<f64, FaderSpecError> {
    policy.validate()?;
    let v = require_finite("db", db)?;
    let step = policy.db_step_for(modifier);
    let snapped = (v / step).round() * step;
    Ok(normalize_zero(snapped))
}

#[cfg(test)]
mod tests;
