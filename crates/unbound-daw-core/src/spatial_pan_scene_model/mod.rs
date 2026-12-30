use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_SOURCES: usize = 256;
pub const MAX_KEYFRAMES_PER_SOURCE: usize = 512;
pub const MAX_HISTORY_CAPACITY: usize = 128;
pub const MAX_JSON_DEPTH: usize = 64;

pub const MIN_AZIMUTH_DEG: f64 = -180.0;
pub const MAX_AZIMUTH_DEG: f64 = 180.0;
pub const MIN_ELEVATION_DEG: f64 = -90.0;
pub const MAX_ELEVATION_DEG: f64 = 90.0;
pub const MIN_DISTANCE_M: f64 = 0.0;
pub const MAX_DISTANCE_M: f64 = 100.0;
pub const MIN_SPREAD: f64 = 0.0;
pub const MAX_SPREAD: f64 = 1.0;
pub const MIN_GAIN_DB: f64 = -96.0;
pub const MAX_GAIN_DB: f64 = 24.0;
pub const MIN_LFE_SEND: f64 = 0.0;
pub const MAX_LFE_SEND: f64 = 1.0;
pub const MIN_SPREAD_SCALE: f64 = 0.0;
pub const MAX_SPREAD_SCALE: f64 = 2.0;
pub const MIN_REFERENCE_DISTANCE_M: f64 = 0.1;
pub const MAX_REFERENCE_DISTANCE_M: f64 = 50.0;

pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum SpatialSceneError {
    UnsupportedSchemaVersion {
        found: u32,
        expected: u32,
    },
    EmptyField {
        field: &'static str,
    },
    DuplicateSourceId {
        id: String,
    },
    SourceNotFound {
        id: String,
    },
    SourceLimitExceeded {
        limit: usize,
    },
    KeyframeLimitExceeded {
        id: String,
        limit: usize,
    },
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidJson {
        reason: String,
    },
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
    NothingToUndo,
    NothingToRedo,
    InvalidCapacity {
        field: &'static str,
        value: usize,
    },
    InvalidEnumToken {
        field: &'static str,
        token: String,
    },
}

impl fmt::Display for SpatialSceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(f, "不支持的场景架构版本：当前为 {found}，要求为 {expected}")
            }
            Self::EmptyField { field } => {
                write!(f, "必填字段不能为空：{field}")
            }
            Self::DuplicateSourceId { id } => {
                write!(f, "声源标识重复：{id}")
            }
            Self::SourceNotFound { id } => {
                write!(f, "未找到指定的声源：{id}")
            }
            Self::SourceLimitExceeded { limit } => {
                write!(f, "声源数量超出上限：{limit}")
            }
            Self::KeyframeLimitExceeded { id, limit } => {
                write!(f, "声源 {id} 的关键帧数量超出上限：{limit}")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "数值必须为有限实数：{field}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "数值超出允许范围：{field} = {value}，允许范围为 [{min}, {max}]"
                )
            }
            Self::InvalidJson { reason } => {
                write!(f, "场景 JSON 解析失败：{reason}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "场景指纹校验失败：期望 {expected}，实际 {actual}")
            }
            Self::NothingToUndo => write!(f, "当前没有可撤销的操作"),
            Self::NothingToRedo => write!(f, "当前没有可重做的操作"),
            Self::InvalidCapacity { field, value } => {
                write!(f, "容量参数无效：{field} = {value}")
            }
            Self::InvalidEnumToken { field, token } => {
                write!(f, "不支持的枚举取值：{field} = {token}")
            }
        }
    }
}

impl Error for SpatialSceneError {}

pub fn fnv1a_update_bytes(mut state: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(FNV1A_PRIME);
    }
    state
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    fnv1a_update_bytes(FNV1A_OFFSET_BASIS, bytes)
}

pub fn format_fingerprint_hex(hash: u64) -> String {
    format!("{hash:016x}")
}

fn normalize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn validate_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, SpatialSceneError> {
    if !value.is_finite() {
        return Err(SpatialSceneError::NonFiniteValue { field });
    }
    let clean = normalize_f64(value);
    if clean < min || clean > max {
        return Err(SpatialSceneError::OutOfRange {
            field,
            value: clean,
            min,
            max,
        });
    }
    Ok(clean)
}

fn validate_non_empty(field: &'static str, value: &str) -> Result<(), SpatialSceneError> {
    if value.trim().is_empty() {
        return Err(SpatialSceneError::EmptyField { field });
    }
    Ok(())
}

fn clamp_or_default(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if !value.is_finite() {
        return fallback;
    }
    normalize_f64(value.clamp(min, max))
}

fn wrap_azimuth_deg(azimuth_deg: f64) -> f64 {
    if !azimuth_deg.is_finite() {
        return 0.0;
    }
    let mut wrapped = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -180.0 && azimuth_deg > 0.0 {
        wrapped = 180.0;
    }
    normalize_f64(wrapped)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanLawMode {
    EqualPower,
    ConstantAmplitude,
    Vbap3d,
    BinauralHrtf,
}

impl Default for PanLawMode {
    fn default() -> Self {
        Self::EqualPower
    }
}

impl PanLawMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EqualPower => "equal_power",
            Self::ConstantAmplitude => "constant_amplitude",
            Self::Vbap3d => "vbap_3d",
            Self::BinauralHrtf => "binaural_hrtf",
        }
    }

    pub fn from_token(token: &str) -> Result<Self, SpatialSceneError> {
        match token {
            "equal_power" => Ok(Self::EqualPower),
            "constant_amplitude" => Ok(Self::ConstantAmplitude),
            "vbap_3d" => Ok(Self::Vbap3d),
            "binaural_hrtf" => Ok(Self::BinauralHrtf),
            _ => Err(SpatialSceneError::InvalidEnumToken {
                field: "pan_law",
                token: token.to_string(),
            }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率声像律",
            Self::ConstantAmplitude => "恒定幅度声像律",
            Self::Vbap3d => "三维矢量基幅度声像",
            Self::BinauralHrtf => "双耳头部相关传递函数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceAttenuation {
    InverseDistance,
    Linear,
    Logarithmic,
    None,
}

impl Default for DistanceAttenuation {
    fn default() -> Self {
        Self::InverseDistance
    }
}

impl DistanceAttenuation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InverseDistance => "inverse_distance",
            Self::Linear => "linear",
            Self::Logarithmic => "logarithmic",
            Self::None => "none",
        }
    }

    pub fn from_token(token: &str) -> Result<Self, SpatialSceneError> {
        match token {
            "inverse_distance" => Ok(Self::InverseDistance),
            "linear" => Ok(Self::Linear),
            "logarithmic" => Ok(Self::Logarithmic),
            "none" => Ok(Self::None),
            _ => Err(SpatialSceneError::InvalidEnumToken {
                field: "attenuation",
                token: token.to_string(),
            }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InverseDistance => "反距离衰减",
            Self::Linear => "线性衰减",
            Self::Logarithmic => "对数衰减",
            Self::None => "无衰减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianPoint {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub spread: f64,
}

impl Default for SpatialCoord {
    fn default() -> Self {
        Self {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            distance_m: 1.0,
            spread: 0.0,
        }
    }
}

impl SpatialCoord {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
        spread: f64,
    ) -> Result<Self, SpatialSceneError> {
        let coord = Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
            spread,
        };
        coord.canonical()
    }

    pub fn center() -> Self {
        Self::default()
    }

    pub fn canonical(self) -> Result<Self, SpatialSceneError> {
        Ok(Self {
            azimuth_deg: validate_finite_range(
                "azimuth_deg",
                self.azimuth_deg,
                MIN_AZIMUTH_DEG,
                MAX_AZIMUTH_DEG,
            )?,
            elevation_deg: validate_finite_range(
                "elevation_deg",
                self.elevation_deg,
                MIN_ELEVATION_DEG,
                MAX_ELEVATION_DEG,
            )?,
            distance_m: validate_finite_range(
                "distance_m",
                self.distance_m,
                MIN_DISTANCE_M,
                MAX_DISTANCE_M,
            )?,
            spread: validate_finite_range("spread", self.spread, MIN_SPREAD, MAX_SPREAD)?,
        })
    }

    pub fn validate(&self) -> Result<(), SpatialSceneError> {
        let _ = self.canonical()?;
        Ok(())
    }

    pub fn sanitized(self) -> Self {
        Self {
            azimuth_deg: wrap_azimuth_deg(self.azimuth_deg),
            elevation_deg: clamp_or_default(
                self.elevation_deg,
                MIN_ELEVATION_DEG,
                MAX_ELEVATION_DEG,
                0.0,
            ),
            distance_m: clamp_or_default(self.distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M, 1.0),
            spread: clamp_or_default(self.spread, MIN_SPREAD, MAX_SPREAD, 0.0),
        }
    }

    pub fn to_cartesian(&self) -> CartesianPoint {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let horiz = self.distance_m * el.cos();
        CartesianPoint {
            x_m: normalize_f64(horiz * az.sin()),
            y_m: normalize_f64(horiz * az.cos()),
            z_m: normalize_f64(self.distance_m * el.sin()),
        }
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        let factor = clamp_or_default(t, 0.0, 1.0, 0.0);
        let mut delta_az = other.azimuth_deg - self.azimuth_deg;
        if delta_az > 180.0 {
            delta_az -= 360.0;
        } else if delta_az < -180.0 {
            delta_az += 360.0;
        }
        Self {
            azimuth_deg: wrap_azimuth_deg(self.azimuth_deg + delta_az * factor),
            elevation_deg: clamp_or_default(
                self.elevation_deg + (other.elevation_deg - self.elevation_deg) * factor,
                MIN_ELEVATION_DEG,
                MAX_ELEVATION_DEG,
                0.0,
            ),
            distance_m: clamp_or_default(
                self.distance_m + (other.distance_m - self.distance_m) * factor,
                MIN_DISTANCE_M,
                MAX_DISTANCE_M,
                1.0,
            ),
            spread: clamp_or_default(
                self.spread + (other.spread - self.spread) * factor,
                MIN_SPREAD,
                MAX_SPREAD,
                0.0,
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialKeyframe {
    pub time_ms: u64,
    pub coord: SpatialCoord,
    pub gain_db: f64,
}

impl SpatialKeyframe {
    pub fn new(time_ms: u64, coord: SpatialCoord, gain_db: f64) -> Result<Self, SpatialSceneError> {
        let kf = Self {
            time_ms,
            coord,
            gain_db,
        };
        kf.canonical()
    }

    pub fn canonical(self) -> Result<Self, SpatialSceneError> {
        Ok(Self {
            time_ms: self.time_ms,
            coord: self.coord.canonical()?,
            gain_db: validate_finite_range("gain_db", self.gain_db, MIN_GAIN_DB, MAX_GAIN_DB)?,
        })
    }

    pub fn validate(&self) -> Result<(), SpatialSceneError> {
        let _ = self.canonical()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialSource {
    pub id: String,
    pub name: String,
    pub track_index: u32,
    pub coord: SpatialCoord,
    pub gain_db: f64,
    pub muted: bool,
    pub solo: bool,
    pub lfe_send: f64,
    pub keyframes: BTreeMap<u64, SpatialKeyframe>,
    pub tags: BTreeSet<String>,
    pub metadata: BTreeMap<String, String>,
}

impl SpatialSource {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        track_index: u32,
        coord: SpatialCoord,
    ) -> Result<Self, SpatialSceneError> {
        let source = Self {
            id: id.into(),
            name: name.into(),
            track_index,
            coord: coord.canonical()?,
            gain_db: 0.0,
            muted: false,
            solo: false,
            lfe_send: 0.0,
            keyframes: BTreeMap::new(),
            tags: BTreeSet::new(),
            metadata: BTreeMap::new(),
        };
        source.validate()?;
        Ok(source)
    }

    pub fn canonical(&self) -> Result<Self, SpatialSceneError> {
        validate_non_empty("source.id", &self.id)?;
        validate_non_empty("source.name", &self.name)?;
        let mut clean_keyframes = BTreeMap::new();
        for (time_key, kf) in &self.keyframes {
            if *time_key != kf.time_ms {
                return Err(SpatialSceneError::InvalidJson {
                    reason: format!("关键帧键 {} 与时间字段 {} 不一致", time_key, kf.time_ms),
                });
            }
            clean_keyframes.insert(*time_key, kf.canonical()?);
        }
        if clean_keyframes.len() > MAX_KEYFRAMES_PER_SOURCE {
            return Err(SpatialSceneError::KeyframeLimitExceeded {
                id: self.id.clone(),
                limit: MAX_KEYFRAMES_PER_SOURCE,
            });
        }
        Ok(Self {
            id: self.id.clone(),
            name: self.name.clone(),
            track_index: self.track_index,
            coord: self.coord.canonical()?,
            gain_db: validate_finite_range(
                "source.gain_db",
                self.gain_db,
                MIN_GAIN_DB,
                MAX_GAIN_DB,
            )?,
            muted: self.muted,
            solo: self.solo,
            lfe_send: validate_finite_range(
                "source.lfe_send",
                self.lfe_send,
                MIN_LFE_SEND,
                MAX_LFE_SEND,
            )?,
            keyframes: clean_keyframes,
            tags: self.tags.clone(),
            metadata: self.metadata.clone(),
        })
    }

    pub fn validate(&self) -> Result<(), SpatialSceneError> {
        let _ = self.canonical()?;
        Ok(())
    }

    pub fn upsert_keyframe(&mut self, kf: SpatialKeyframe) -> Result<(), SpatialSceneError> {
        let clean = kf.canonical()?;
        if !self.keyframes.contains_key(&clean.time_ms)
            && self.keyframes.len() >= MAX_KEYFRAMES_PER_SOURCE
        {
            return Err(SpatialSceneError::KeyframeLimitExceeded {
                id: self.id.clone(),
                limit: MAX_KEYFRAMES_PER_SOURCE,
            });
        }
        self.keyframes.insert(clean.time_ms, clean);
        Ok(())
    }

    pub fn remove_keyframe(&mut self, time_ms: u64) -> Option<SpatialKeyframe> {
        self.keyframes.remove(&time_ms)
    }

    pub fn evaluate_coord_at_ms(&self, time_ms: u64) -> SpatialCoord {
        if self.keyframes.is_empty() {
            return self.coord;
        }
        if let Some(exact) = self.keyframes.get(&time_ms) {
            return exact.coord;
        }
        let prev = self.keyframes.range(..time_ms).next_back().map(|(_, v)| v);
        let next = self.keyframes.range(time_ms..).next().map(|(_, v)| v);
        match (prev, next) {
            (Some(a), Some(b)) => {
                let span = b.time_ms.saturating_sub(a.time_ms);
                if span == 0 {
                    return b.coord;
                }
                let t = (time_ms.saturating_sub(a.time_ms) as f64) / (span as f64);
                a.coord.lerp(b.coord, t)
            }
            (Some(a), None) => a.coord,
            (None, Some(b)) => b.coord,
            (None, None) => self.coord,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListenerConfig {
    pub position_x_m: f64,
    pub position_y_m: f64,
    pub position_z_m: f64,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub reference_distance_m: f64,
}

impl Default for ListenerConfig {
    fn default() -> Self {
        Self {
            position_x_m: 0.0,
            position_y_m: 0.0,
            position_z_m: 0.0,
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            reference_distance_m: 1.0,
        }
    }
}

impl ListenerConfig {
    pub fn canonical(self) -> Result<Self, SpatialSceneError> {
        Ok(Self {
            position_x_m: validate_finite_range(
                "listener.position_x_m",
                self.position_x_m,
                -MAX_DISTANCE_M,
                MAX_DISTANCE_M,
            )?,
            position_y_m: validate_finite_range(
                "listener.position_y_m",
                self.position_y_m,
                -MAX_DISTANCE_M,
                MAX_DISTANCE_M,
            )?,
            position_z_m: validate_finite_range(
                "listener.position_z_m",
                self.position_z_m,
                -MAX_DISTANCE_M,
                MAX_DISTANCE_M,
            )?,
            yaw_deg: validate_finite_range(
                "listener.yaw_deg",
                self.yaw_deg,
                MIN_AZIMUTH_DEG,
                MAX_AZIMUTH_DEG,
            )?,
            pitch_deg: validate_finite_range(
                "listener.pitch_deg",
                self.pitch_deg,
                MIN_ELEVATION_DEG,
                MAX_ELEVATION_DEG,
            )?,
            roll_deg: validate_finite_range(
                "listener.roll_deg",
                self.roll_deg,
                MIN_AZIMUTH_DEG,
                MAX_AZIMUTH_DEG,
            )?,
            reference_distance_m: validate_finite_range(
                "listener.reference_distance_m",
                self.reference_distance_m,
                MIN_REFERENCE_DISTANCE_M,
                MAX_REFERENCE_DISTANCE_M,
            )?,
        })
    }

    pub fn validate(&self) -> Result<(), SpatialSceneError> {
        let _ = self.canonical()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialPanScene {
    pub schema_version: u32,
    pub scene_id: String,
    pub scene_name: String,
    pub pan_law: PanLawMode,
    pub attenuation: DistanceAttenuation,
    pub listener: ListenerConfig,
    pub master_spread_scale: f64,
    pub sources: BTreeMap<String, SpatialSource>,
    pub metadata: BTreeMap<String, String>,
}

impl SpatialPanScene {
    pub fn new(
        scene_id: impl Into<String>,
        scene_name: impl Into<String>,
    ) -> Result<Self, SpatialSceneError> {
        let scene = Self {
            schema_version: SCHEMA_VERSION,
            scene_id: scene_id.into(),
            scene_name: scene_name.into(),
            pan_law: PanLawMode::default(),
            attenuation: DistanceAttenuation::default(),
            listener: ListenerConfig::default(),
            master_spread_scale: 1.0,
            sources: BTreeMap::new(),
            metadata: BTreeMap::new(),
        };
        scene.validate()?;
        Ok(scene)
    }

    pub fn canonical(&self) -> Result<Self, SpatialSceneError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(SpatialSceneError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: SCHEMA_VERSION,
            });
        }
        validate_non_empty("scene_id", &self.scene_id)?;
        validate_non_empty("scene_name", &self.scene_name)?;
        if self.sources.len() > MAX_SOURCES {
            return Err(SpatialSceneError::SourceLimitExceeded { limit: MAX_SOURCES });
        }
        let mut clean_sources = BTreeMap::new();
        for (key, source) in &self.sources {
            if key != &source.id {
                return Err(SpatialSceneError::InvalidJson {
                    reason: format!("声源映射键 {} 与声源标识 {} 不一致", key, source.id),
                });
            }
            clean_sources.insert(key.clone(), source.canonical()?);
        }
        Ok(Self {
            schema_version: self.schema_version,
            scene_id: self.scene_id.clone(),
            scene_name: self.scene_name.clone(),
            pan_law: self.pan_law,
            attenuation: self.attenuation,
            listener: self.listener.canonical()?,
            master_spread_scale: validate_finite_range(
                "master_spread_scale",
                self.master_spread_scale,
                MIN_SPREAD_SCALE,
                MAX_SPREAD_SCALE,
            )?,
            sources: clean_sources,
            metadata: self.metadata.clone(),
        })
    }

    pub fn validate(&self) -> Result<(), SpatialSceneError> {
        let _ = self.canonical()?;
        Ok(())
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn add_source(&mut self, source: SpatialSource) -> Result<(), SpatialSceneError> {
        let clean = source.canonical()?;
        if self.sources.contains_key(&clean.id) {
            return Err(SpatialSceneError::DuplicateSourceId { id: clean.id });
        }
        if self.sources.len() >= MAX_SOURCES {
            return Err(SpatialSceneError::SourceLimitExceeded { limit: MAX_SOURCES });
        }
        self.sources.insert(clean.id.clone(), clean);
        Ok(())
    }

    pub fn remove_source(&mut self, id: &str) -> Result<SpatialSource, SpatialSceneError> {
        self.sources
            .remove(id)
            .ok_or_else(|| SpatialSceneError::SourceNotFound { id: id.to_string() })
    }

    pub fn update_source_coord(
        &mut self,
        id: &str,
        coord: SpatialCoord,
    ) -> Result<(), SpatialSceneError> {
        let clean = coord.canonical()?;
        let source = self
            .sources
            .get_mut(id)
            .ok_or_else(|| SpatialSceneError::SourceNotFound { id: id.to_string() })?;
        source.coord = clean;
        Ok(())
    }

    pub fn set_source_muted(&mut self, id: &str, muted: bool) -> Result<(), SpatialSceneError> {
        let source = self
            .sources
            .get_mut(id)
            .ok_or_else(|| SpatialSceneError::SourceNotFound { id: id.to_string() })?;
        source.muted = muted;
        Ok(())
    }

    pub fn set_source_solo(&mut self, id: &str, solo: bool) -> Result<(), SpatialSceneError> {
        let source = self
            .sources
            .get_mut(id)
            .ok_or_else(|| SpatialSceneError::SourceNotFound { id: id.to_string() })?;
        source.solo = solo;
        Ok(())
    }

    pub fn upsert_source_keyframe(
        &mut self,
        id: &str,
        kf: SpatialKeyframe,
    ) -> Result<(), SpatialSceneError> {
        let source = self
            .sources
            .get_mut(id)
            .ok_or_else(|| SpatialSceneError::SourceNotFound { id: id.to_string() })?;
        source.upsert_keyframe(kf)
    }

    pub fn remove_source_keyframe(
        &mut self,
        id: &str,
        time_ms: u64,
    ) -> Result<Option<SpatialKeyframe>, SpatialSceneError> {
        let source = self
            .sources
            .get_mut(id)
            .ok_or_else(|| SpatialSceneError::SourceNotFound { id: id.to_string() })?;
        Ok(source.remove_keyframe(time_ms))
    }

    pub fn active_source_ids(&self) -> Vec<String> {
        let any_solo = self.sources.values().any(|s| s.solo);
        self.sources
            .values()
            .filter(|s| {
                if any_solo {
                    s.solo && !s.muted
                } else {
                    !s.muted
                }
            })
            .map(|s| s.id.clone())
            .collect()
    }

    pub fn evaluate_scene_at_ms(&self, time_ms: u64) -> BTreeMap<String, SpatialCoord> {
        let mut evaluated = BTreeMap::new();
        for (id, source) in &self.sources {
            let mut coord = source.evaluate_coord_at_ms(time_ms);
            coord.spread = clamp_or_default(
                coord.spread * self.master_spread_scale,
                MIN_SPREAD,
                MAX_SPREAD,
                0.0,
            );
            evaluated.insert(id.clone(), coord);
        }
        evaluated
    }

    fn payload_json_deterministic(&self) -> Result<String, SpatialSceneError> {
        let clean = self.canonical()?;
        let mut out = String::new();
        out.push('{');
        push_kv_str(&mut out, "attenuation", clean.attenuation.as_str(), true);
        out.push(',');
        push_key(&mut out, "listener");
        write_listener_json(&mut out, &clean.listener);
        out.push(',');
        push_kv_f64(&mut out, "master_spread_scale", clean.master_spread_scale);
        out.push(',');
        push_key(&mut out, "metadata");
        write_str_map_json(&mut out, &clean.metadata);
        out.push(',');
        push_kv_str(&mut out, "pan_law", clean.pan_law.as_str(), false);
        out.push(',');
        push_kv_str(&mut out, "scene_id", &clean.scene_id, false);
        out.push(',');
        push_kv_str(&mut out, "scene_name", &clean.scene_name, false);
        out.push(',');
        push_kv_u64(&mut out, "schema_version", u64::from(clean.schema_version));
        out.push(',');
        push_key(&mut out, "sources");
        write_sources_map_json(&mut out, &clean.sources);
        out.push('}');
        Ok(out)
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        match self.payload_json_deterministic() {
            Ok(payload) => fnv1a_64(payload.as_bytes()),
            Err(_) => 0,
        }
    }

    pub fn fingerprint_hex(&self) -> String {
        format_fingerprint_hex(self.fingerprint_fnv1a64())
    }

    pub fn to_json_deterministic(&self) -> Result<String, SpatialSceneError> {
        let payload = self.payload_json_deterministic()?;
        let checksum = format_fingerprint_hex(fnv1a_64(payload.as_bytes()));
        let mut out = String::with_capacity(payload.len() + 48);
        out.push('{');
        push_kv_str(&mut out, "checksum_fnv1a64", &checksum, false);
        out.push(',');
        push_key(&mut out, "scene");
        out.push_str(&payload);
        out.push('}');
        Ok(out)
    }

    pub fn from_json_deterministic(input: &str) -> Result<Self, SpatialSceneError> {
        let mut parser = JsonParser::new(input);
        let root = parser.parse_value(0)?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(SpatialSceneError::InvalidJson {
                reason: "JSON 末尾存在多余字符".to_string(),
            });
        }
        let root_obj = expect_object(&root, "根节点")?;
        let checksum_expected = expect_string(root_obj, "checksum_fnv1a64")?.to_lowercase();
        let scene_val = root_obj
            .get("scene")
            .ok_or_else(|| SpatialSceneError::InvalidJson {
                reason: "缺少字段 scene".to_string(),
            })?;
        let scene = parse_scene_value(scene_val)?;
        let clean = scene.canonical()?;
        let payload = clean.payload_json_deterministic()?;
        let checksum_actual = format_fingerprint_hex(fnv1a_64(payload.as_bytes()));
        if checksum_expected != checksum_actual {
            return Err(SpatialSceneError::ChecksumMismatch {
                expected: checksum_expected,
                actual: checksum_actual,
            });
        }
        Ok(clean)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct HistoryEntry {
    label: String,
    scene: SpatialPanScene,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneHistory {
    current: SpatialPanScene,
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    max_capacity: usize,
    revision: u64,
    last_action_label: Option<String>,
}

impl SceneHistory {
    pub fn new(initial: SpatialPanScene, max_capacity: usize) -> Result<Self, SpatialSceneError> {
        if max_capacity == 0 || max_capacity > MAX_HISTORY_CAPACITY {
            return Err(SpatialSceneError::InvalidCapacity {
                field: "max_capacity",
                value: max_capacity,
            });
        }
        let clean = initial.canonical()?;
        Ok(Self {
            current: clean,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_capacity,
            revision: 0,
            last_action_label: None,
        })
    }

    pub fn current(&self) -> &SpatialPanScene {
        &self.current
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn last_action_label(&self) -> Option<&str> {
        self.last_action_label.as_deref()
    }

    pub fn push_snapshot(
        &mut self,
        label: impl Into<String>,
        next: SpatialPanScene,
    ) -> Result<u64, SpatialSceneError> {
        let label_text = label.into();
        validate_non_empty("history.label", &label_text)?;
        let clean_next = next.canonical()?;
        let prev = std::mem::replace(&mut self.current, clean_next);
        self.undo_stack.push(HistoryEntry {
            label: label_text.clone(),
            scene: prev,
        });
        if self.undo_stack.len() > self.max_capacity {
            let overflow = self.undo_stack.len() - self.max_capacity;
            self.undo_stack.drain(0..overflow);
        }
        self.redo_stack.clear();
        self.revision = self.revision.saturating_add(1);
        self.last_action_label = Some(label_text);
        Ok(self.revision)
    }

    pub fn apply<F>(
        &mut self,
        label: impl Into<String>,
        mutate: F,
    ) -> Result<u64, SpatialSceneError>
    where
        F: FnOnce(&mut SpatialPanScene) -> Result<(), SpatialSceneError>,
    {
        let mut candidate = self.current.clone();
        mutate(&mut candidate)?;
        self.push_snapshot(label, candidate)
    }

    pub fn undo(&mut self) -> Result<&SpatialPanScene, SpatialSceneError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(SpatialSceneError::NothingToUndo)?;
        let next_redo = std::mem::replace(&mut self.current, entry.scene);
        self.redo_stack.push(HistoryEntry {
            label: entry.label.clone(),
            scene: next_redo,
        });
        self.revision = self.revision.saturating_add(1);
        self.last_action_label = Some(format!("撤销：{}", entry.label));
        Ok(&self.current)
    }

    pub fn redo(&mut self) -> Result<&SpatialPanScene, SpatialSceneError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(SpatialSceneError::NothingToRedo)?;
        let next_undo = std::mem::replace(&mut self.current, entry.scene);
        self.undo_stack.push(HistoryEntry {
            label: entry.label.clone(),
            scene: next_undo,
        });
        self.revision = self.revision.saturating_add(1);
        self.last_action_label = Some(format!("重做：{}", entry.label));
        Ok(&self.current)
    }
}

fn push_escaped_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_key(out: &mut String, key: &str) {
    push_escaped_str(out, key);
    out.push(':');
}

fn push_kv_str(out: &mut String, key: &str, value: &str, _first: bool) {
    push_key(out, key);
    push_escaped_str(out, value);
}

fn push_kv_u64(out: &mut String, key: &str, value: u64) {
    push_key(out, key);
    out.push_str(&value.to_string());
}

fn push_kv_bool(out: &mut String, key: &str, value: bool) {
    push_key(out, key);
    out.push_str(if value { "true" } else { "false" });
}

fn push_f64(out: &mut String, value: f64) {
    let clean = normalize_f64(value);
    out.push_str(&format!("{clean:?}"));
}

fn push_kv_f64(out: &mut String, key: &str, value: f64) {
    push_key(out, key);
    push_f64(out, value);
}

fn write_str_map_json(out: &mut String, map: &BTreeMap<String, String>) {
    out.push('{');
    let mut first = true;
    for (k, v) in map {
        if !first {
            out.push(',');
        }
        first = false;
        push_key(out, k);
        push_escaped_str(out, v);
    }
    out.push('}');
}

fn write_str_set_json(out: &mut String, set: &BTreeSet<String>) {
    out.push('[');
    let mut first = true;
    for item in set {
        if !first {
            out.push(',');
        }
        first = false;
        push_escaped_str(out, item);
    }
    out.push(']');
}

fn write_coord_json(out: &mut String, coord: &SpatialCoord) {
    out.push('{');
    push_kv_f64(out, "azimuth_deg", coord.azimuth_deg);
    out.push(',');
    push_kv_f64(out, "distance_m", coord.distance_m);
    out.push(',');
    push_kv_f64(out, "elevation_deg", coord.elevation_deg);
    out.push(',');
    push_kv_f64(out, "spread", coord.spread);
    out.push('}');
}

fn write_listener_json(out: &mut String, listener: &ListenerConfig) {
    out.push('{');
    push_kv_f64(out, "pitch_deg", listener.pitch_deg);
    out.push(',');
    push_kv_f64(out, "position_x_m", listener.position_x_m);
    out.push(',');
    push_kv_f64(out, "position_y_m", listener.position_y_m);
    out.push(',');
    push_kv_f64(out, "position_z_m", listener.position_z_m);
    out.push(',');
    push_kv_f64(out, "reference_distance_m", listener.reference_distance_m);
    out.push(',');
    push_kv_f64(out, "roll_deg", listener.roll_deg);
    out.push(',');
    push_kv_f64(out, "yaw_deg", listener.yaw_deg);
    out.push('}');
}

fn write_keyframes_map_json(out: &mut String, keyframes: &BTreeMap<u64, SpatialKeyframe>) {
    out.push('{');
    let mut first = true;
    for (time_key, kf) in keyframes {
        if !first {
            out.push(',');
        }
        first = false;
        push_key(out, &time_key.to_string());
        out.push('{');
        push_key(out, "coord");
        write_coord_json(out, &kf.coord);
        out.push(',');
        push_kv_f64(out, "gain_db", kf.gain_db);
        out.push(',');
        push_kv_u64(out, "time_ms", kf.time_ms);
        out.push('}');
    }
    out.push('}');
}

fn write_sources_map_json(out: &mut String, sources: &BTreeMap<String, SpatialSource>) {
    out.push('{');
    let mut first = true;
    for (id, source) in sources {
        if !first {
            out.push(',');
        }
        first = false;
        push_key(out, id);
        out.push('{');
        push_key(out, "coord");
        write_coord_json(out, &source.coord);
        out.push(',');
        push_kv_f64(out, "gain_db", source.gain_db);
        out.push(',');
        push_kv_str(out, "id", &source.id, false);
        out.push(',');
        push_key(out, "keyframes");
        write_keyframes_map_json(out, &source.keyframes);
        out.push(',');
        push_kv_f64(out, "lfe_send", source.lfe_send);
        out.push(',');
        push_key(out, "metadata");
        write_str_map_json(out, &source.metadata);
        out.push(',');
        push_kv_bool(out, "muted", source.muted);
        out.push(',');
        push_kv_str(out, "name", &source.name, false);
        out.push(',');
        push_kv_bool(out, "solo", source.solo);
        out.push(',');
        push_key(out, "tags");
        write_str_set_json(out, &source.tags);
        out.push(',');
        push_kv_u64(out, "track_index", u64::from(source.track_index));
        out.push('}');
    }
    out.push('}');
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            match b {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn consume_byte(&mut self) -> Result<u8, SpatialSceneError> {
        let b = self.peek().ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "输入意外结束".to_string(),
        })?;
        self.pos += 1;
        Ok(b)
    }

    fn parse_literal(
        &mut self,
        lit: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, SpatialSceneError> {
        let end = self.pos.saturating_add(lit.len());
        if self.bytes.get(self.pos..end) == Some(lit) {
            self.pos = end;
            Ok(value)
        } else {
            Err(SpatialSceneError::InvalidJson {
                reason: "无效的字面量".to_string(),
            })
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, SpatialSceneError> {
        if depth > MAX_JSON_DEPTH {
            return Err(SpatialSceneError::InvalidJson {
                reason: "嵌套层级超出上限".to_string(),
            });
        }
        self.skip_ws();
        let b = self.peek().ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "缺少 JSON 值".to_string(),
        })?;
        match b {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(JsonValue::String),
            b't' => self.parse_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.parse_literal(b"false", JsonValue::Bool(false)),
            b'n' => self.parse_literal(b"null", JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(JsonValue::Number),
            _ => Err(SpatialSceneError::InvalidJson {
                reason: "存在非法起始字符".to_string(),
            }),
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, SpatialSceneError> {
        let _ = self.consume_byte()?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(SpatialSceneError::InvalidJson {
                    reason: "对象键必须为字符串".to_string(),
                });
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.consume_byte()? != b':' {
                return Err(SpatialSceneError::InvalidJson {
                    reason: "对象键值之间缺少冒号".to_string(),
                });
            }
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.consume_byte()? {
                b',' => continue,
                b'}' => return Ok(JsonValue::Object(map)),
                _ => {
                    return Err(SpatialSceneError::InvalidJson {
                        reason: "对象缺少逗号或右大括号".to_string(),
                    });
                }
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, SpatialSceneError> {
        let _ = self.consume_byte()?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let val = self.parse_value(depth)?;
            items.push(val);
            self.skip_ws();
            match self.consume_byte()? {
                b',' => continue,
                b']' => return Ok(JsonValue::Array(items)),
                _ => {
                    return Err(SpatialSceneError::InvalidJson {
                        reason: "数组缺少逗号或右方括号".to_string(),
                    });
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, SpatialSceneError> {
        let mut acc: u16 = 0;
        for _ in 0..4 {
            let b = self.consume_byte()?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => {
                    return Err(SpatialSceneError::InvalidJson {
                        reason: "Unicode 转义包含非法十六进制字符".to_string(),
                    });
                }
            };
            acc = (acc << 4) | digit;
        }
        Ok(acc)
    }

    fn parse_string(&mut self) -> Result<String, SpatialSceneError> {
        if self.consume_byte()? != b'"' {
            return Err(SpatialSceneError::InvalidJson {
                reason: "字符串缺少起始引号".to_string(),
            });
        }
        let mut bytes_out = Vec::new();
        loop {
            let b = self.consume_byte()?;
            match b {
                b'"' => {
                    return String::from_utf8(bytes_out).map_err(|_| {
                        SpatialSceneError::InvalidJson {
                            reason: "字符串包含无效 UTF-8 字节序列".to_string(),
                        }
                    });
                }
                b'\\' => {
                    let esc = self.consume_byte()?;
                    match esc {
                        b'"' => bytes_out.push(b'"'),
                        b'\\' => bytes_out.push(b'\\'),
                        b'/' => bytes_out.push(b'/'),
                        b'b' => bytes_out.push(0x08),
                        b'f' => bytes_out.push(0x0c),
                        b'n' => bytes_out.push(b'\n'),
                        b'r' => bytes_out.push(b'\r'),
                        b't' => bytes_out.push(b'\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = if (0xd800..=0xdbff).contains(&code) {
                                if self.consume_byte()? != b'\\' || self.consume_byte()? != b'u' {
                                    return Err(SpatialSceneError::InvalidJson {
                                        reason: "缺少 UTF-16 低位代理项".to_string(),
                                    });
                                }
                                let low = self.parse_hex4()?;
                                if !(0xdc00..=0xdfff).contains(&low) {
                                    return Err(SpatialSceneError::InvalidJson {
                                        reason: "无效的 UTF-16 低位代理项".to_string(),
                                    });
                                }
                                let hi_part = u32::from(code - 0xd800) << 10;
                                let lo_part = u32::from(low - 0xdc00);
                                let full = 0x1_0000 + hi_part + lo_part;
                                char::from_u32(full).ok_or_else(|| {
                                    SpatialSceneError::InvalidJson {
                                        reason: "无效的 Unicode 码点".to_string(),
                                    }
                                })?
                            } else {
                                char::from_u32(u32::from(code)).ok_or_else(|| {
                                    SpatialSceneError::InvalidJson {
                                        reason: "无效的 Unicode 码点".to_string(),
                                    }
                                })?
                            };
                            let mut buf = [0u8; 4];
                            bytes_out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => {
                            return Err(SpatialSceneError::InvalidJson {
                                reason: "字符串包含不支持的转义字符".to_string(),
                            });
                        }
                    }
                }
                c if c < 0x20 => {
                    return Err(SpatialSceneError::InvalidJson {
                        reason: "字符串包含未转义的控制字符".to_string(),
                    });
                }
                c => bytes_out.push(c),
            }
        }
    }

    fn parse_number(&mut self) -> Result<f64, SpatialSceneError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while let Some(b'0'..=b'9') = self.peek() {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(SpatialSceneError::InvalidJson {
                    reason: "数字格式无效".to_string(),
                });
            }
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(SpatialSceneError::InvalidJson {
                    reason: "小数点后缺少数字".to_string(),
                });
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(SpatialSceneError::InvalidJson {
                    reason: "指数部分缺少数字".to_string(),
                });
            }
        }
        let slice =
            self.bytes
                .get(start..self.pos)
                .ok_or_else(|| SpatialSceneError::InvalidJson {
                    reason: "数字切片越界".to_string(),
                })?;
        let text = std::str::from_utf8(slice).map_err(|_| SpatialSceneError::InvalidJson {
            reason: "数字编码无效".to_string(),
        })?;
        let parsed = text
            .parse::<f64>()
            .map_err(|_| SpatialSceneError::InvalidJson {
                reason: "无法解析数值".to_string(),
            })?;
        if !parsed.is_finite() {
            return Err(SpatialSceneError::InvalidJson {
                reason: "数值超出有限浮点数范围".to_string(),
            });
        }
        Ok(normalize_f64(parsed))
    }
}

fn expect_object<'a>(
    value: &'a JsonValue,
    name: &str,
) -> Result<&'a BTreeMap<String, JsonValue>, SpatialSceneError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(SpatialSceneError::InvalidJson {
            reason: format!("字段 {name} 必须为对象"),
        }),
    }
}

fn expect_string<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a str, SpatialSceneError> {
    match map.get(key) {
        Some(JsonValue::String(s)) => Ok(s.as_str()),
        Some(_) => Err(SpatialSceneError::InvalidJson {
            reason: format!("字段 {key} 必须为字符串"),
        }),
        None => Err(SpatialSceneError::InvalidJson {
            reason: format!("缺少字段 {key}"),
        }),
    }
}

fn expect_bool(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<bool, SpatialSceneError> {
    match map.get(key) {
        Some(JsonValue::Bool(b)) => Ok(*b),
        Some(_) => Err(SpatialSceneError::InvalidJson {
            reason: format!("字段 {key} 必须为布尔值"),
        }),
        None => Err(SpatialSceneError::InvalidJson {
            reason: format!("缺少字段 {key}"),
        }),
    }
}

fn expect_f64(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<f64, SpatialSceneError> {
    match map.get(key) {
        Some(JsonValue::Number(n)) => Ok(*n),
        Some(_) => Err(SpatialSceneError::InvalidJson {
            reason: format!("字段 {key} 必须为数值"),
        }),
        None => Err(SpatialSceneError::InvalidJson {
            reason: format!("缺少字段 {key}"),
        }),
    }
}

fn expect_u64(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u64, SpatialSceneError> {
    let raw = expect_f64(map, key)?;
    if raw < 0.0 || raw.fract() != 0.0 || raw > (u64::MAX as f64) {
        return Err(SpatialSceneError::InvalidJson {
            reason: format!("字段 {key} 必须为非负整数"),
        });
    }
    Ok(raw as u64)
}

fn expect_u32(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u32, SpatialSceneError> {
    let raw = expect_u64(map, key)?;
    u32::try_from(raw).map_err(|_| SpatialSceneError::InvalidJson {
        reason: format!("字段 {key} 超出 32 位无符号整数范围"),
    })
}

fn parse_str_map(
    value: &JsonValue,
    name: &str,
) -> Result<BTreeMap<String, String>, SpatialSceneError> {
    let obj = expect_object(value, name)?;
    let mut out = BTreeMap::new();
    for (k, v) in obj {
        match v {
            JsonValue::String(s) => {
                out.insert(k.clone(), s.clone());
            }
            _ => {
                return Err(SpatialSceneError::InvalidJson {
                    reason: format!("映射 {name} 的值必须为字符串"),
                });
            }
        }
    }
    Ok(out)
}

fn parse_str_set(value: &JsonValue, name: &str) -> Result<BTreeSet<String>, SpatialSceneError> {
    let arr = match value {
        JsonValue::Array(items) => items,
        _ => {
            return Err(SpatialSceneError::InvalidJson {
                reason: format!("字段 {name} 必须为字符串数组"),
            });
        }
    };
    let mut out = BTreeSet::new();
    for item in arr {
        match item {
            JsonValue::String(s) => {
                out.insert(s.clone());
            }
            _ => {
                return Err(SpatialSceneError::InvalidJson {
                    reason: format!("集合 {name} 的元素必须为字符串"),
                });
            }
        }
    }
    Ok(out)
}

fn parse_coord(value: &JsonValue) -> Result<SpatialCoord, SpatialSceneError> {
    let obj = expect_object(value, "coord")?;
    Ok(SpatialCoord {
        azimuth_deg: expect_f64(obj, "azimuth_deg")?,
        elevation_deg: expect_f64(obj, "elevation_deg")?,
        distance_m: expect_f64(obj, "distance_m")?,
        spread: expect_f64(obj, "spread")?,
    })
}

fn parse_listener(value: &JsonValue) -> Result<ListenerConfig, SpatialSceneError> {
    let obj = expect_object(value, "listener")?;
    Ok(ListenerConfig {
        position_x_m: expect_f64(obj, "position_x_m")?,
        position_y_m: expect_f64(obj, "position_y_m")?,
        position_z_m: expect_f64(obj, "position_z_m")?,
        yaw_deg: expect_f64(obj, "yaw_deg")?,
        pitch_deg: expect_f64(obj, "pitch_deg")?,
        roll_deg: expect_f64(obj, "roll_deg")?,
        reference_distance_m: expect_f64(obj, "reference_distance_m")?,
    })
}

fn parse_keyframes(value: &JsonValue) -> Result<BTreeMap<u64, SpatialKeyframe>, SpatialSceneError> {
    let obj = expect_object(value, "keyframes")?;
    let mut out = BTreeMap::new();
    for (key_str, kf_val) in obj {
        let key_time = key_str
            .parse::<u64>()
            .map_err(|_| SpatialSceneError::InvalidJson {
                reason: format!("关键帧键必须为非负整数：{key_str}"),
            })?;
        let kf_obj = expect_object(kf_val, "keyframe")?;
        let coord_val = kf_obj
            .get("coord")
            .ok_or_else(|| SpatialSceneError::InvalidJson {
                reason: "关键帧缺少字段 coord".to_string(),
            })?;
        let kf = SpatialKeyframe {
            time_ms: expect_u64(kf_obj, "time_ms")?,
            coord: parse_coord(coord_val)?,
            gain_db: expect_f64(kf_obj, "gain_db")?,
        };
        out.insert(key_time, kf);
    }
    Ok(out)
}

fn parse_source(value: &JsonValue) -> Result<SpatialSource, SpatialSceneError> {
    let obj = expect_object(value, "source")?;
    let coord_val = obj
        .get("coord")
        .ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "声源缺少字段 coord".to_string(),
        })?;
    let keyframes_val = obj
        .get("keyframes")
        .ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "声源缺少字段 keyframes".to_string(),
        })?;
    let tags_val = obj
        .get("tags")
        .ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "声源缺少字段 tags".to_string(),
        })?;
    let metadata_val = obj
        .get("metadata")
        .ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "声源缺少字段 metadata".to_string(),
        })?;
    Ok(SpatialSource {
        id: expect_string(obj, "id")?.to_string(),
        name: expect_string(obj, "name")?.to_string(),
        track_index: expect_u32(obj, "track_index")?,
        coord: parse_coord(coord_val)?,
        gain_db: expect_f64(obj, "gain_db")?,
        muted: expect_bool(obj, "muted")?,
        solo: expect_bool(obj, "solo")?,
        lfe_send: expect_f64(obj, "lfe_send")?,
        keyframes: parse_keyframes(keyframes_val)?,
        tags: parse_str_set(tags_val, "tags")?,
        metadata: parse_str_map(metadata_val, "metadata")?,
    })
}

fn parse_scene_value(value: &JsonValue) -> Result<SpatialPanScene, SpatialSceneError> {
    let obj = expect_object(value, "scene")?;
    let listener_val = obj
        .get("listener")
        .ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "场景缺少字段 listener".to_string(),
        })?;
    let metadata_val = obj
        .get("metadata")
        .ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "场景缺少字段 metadata".to_string(),
        })?;
    let sources_val = obj
        .get("sources")
        .ok_or_else(|| SpatialSceneError::InvalidJson {
            reason: "场景缺少字段 sources".to_string(),
        })?;
    let sources_obj = expect_object(sources_val, "sources")?;
    let mut sources = BTreeMap::new();
    for (id, source_val) in sources_obj {
        sources.insert(id.clone(), parse_source(source_val)?);
    }
    Ok(SpatialPanScene {
        schema_version: expect_u32(obj, "schema_version")?,
        scene_id: expect_string(obj, "scene_id")?.to_string(),
        scene_name: expect_string(obj, "scene_name")?.to_string(),
        pan_law: PanLawMode::from_token(expect_string(obj, "pan_law")?)?,
        attenuation: DistanceAttenuation::from_token(expect_string(obj, "attenuation")?)?,
        listener: parse_listener(listener_val)?,
        master_spread_scale: expect_f64(obj, "master_spread_scale")?,
        sources,
        metadata: parse_str_map(metadata_val, "metadata")?,
    })
}

#[cfg(test)]
mod tests;
