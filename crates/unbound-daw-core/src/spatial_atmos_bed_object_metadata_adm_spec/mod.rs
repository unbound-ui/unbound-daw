use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const TOTAL_ATMOS_BUS_CHANNELS: u16 = 128;
const BED_7_1_2_CHANNEL_COUNT: u16 = 10;
const MAX_DYNAMIC_OBJECTS_WITH_7_1_2: u16 = 118;
const EPSILON: f64 = 1e-9;
const CARTESIAN_LIMIT: f64 = 1.0;
const AZIMUTH_LIMIT_DEG: f64 = 180.0;
const ELEVATION_LIMIT_DEG: f64 = 90.0;
const MIN_GAIN_DB: f64 = -120.0;
const MAX_GAIN_DB: f64 = 24.0;
const MAX_IMPORTANCE: u8 = 10;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNEL_LOCK_DISTANCE: f64 = 2.0;
const MIN_ROOM_SIZE_SCALE: f64 = 0.25;
const MAX_ROOM_SIZE_SCALE: f64 = 2.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn total_bus_channels() -> u16 {
    TOTAL_ATMOS_BUS_CHANNELS
}

pub fn bed_7_1_2_channel_count() -> u16 {
    BED_7_1_2_CHANNEL_COUNT
}

pub fn max_dynamic_objects_for_7_1_2() -> u16 {
    MAX_DYNAMIC_OBJECTS_WITH_7_1_2
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdmSpecError {
    NonFiniteNumber {
        field: &'static str,
    },
    CartesianOutOfRange {
        axis: &'static str,
        value: f64,
    },
    SphericalOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    UnitSphereRadiusExceeded {
        radius: f64,
    },
    UnitRangeViolation {
        field: &'static str,
        value: f64,
    },
    GainOutOfRange {
        value_db: f64,
    },
    ImportanceOutOfRange {
        value: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimelineDuration {
        duration_ns: u64,
    },
    BusChannelOverflow {
        requested: u16,
        limit: u16,
    },
    DynamicObjectQuotaExceeded {
        active: u16,
        quota: u16,
    },
    ChannelSlotOutOfRange {
        slot: u16,
        limit: u16,
    },
    ChannelSlotConflict {
        slot: u16,
        existing_owner: String,
        incoming_owner: String,
    },
    DuplicateBedId {
        bed_id: u32,
    },
    DuplicateObjectId {
        object_id: u32,
    },
    BedNotFound {
        bed_id: u32,
    },
    ObjectNotFound {
        object_id: u32,
    },
    InvalidBedLayoutChannelCount {
        layout: BedLayout,
        actual: usize,
        required: usize,
    },
    DuplicateBedSpeakerLabel {
        bed_id: u32,
        speaker: BedSpeakerLabel,
    },
    UnexpectedBedSpeakerLabel {
        bed_id: u32,
        layout: BedLayout,
        speaker: BedSpeakerLabel,
    },
    LfeBinauralModeForbidden {
        channel_name: String,
        mode: BinauralRenderMode,
    },
    RoomSizeScaleOutOfRange {
        scale: f64,
    },
    EmptyTrackBlocks {
        object_id: u32,
    },
    BlockDurationZero {
        object_id: u32,
        block_index: usize,
    },
    BlockTimeOrderViolation {
        object_id: u32,
        block_index: usize,
        prev_start_ns: u64,
        next_start_ns: u64,
    },
    BlockTimeOverlap {
        object_id: u32,
        block_index: usize,
        prev_end_ns: u64,
        next_start_ns: u64,
    },
    BlockTimeGapForbidden {
        object_id: u32,
        block_index: usize,
        gap_ns: u64,
    },
    JumpInterpolationExceedsDuration {
        object_id: u32,
        block_index: usize,
        interp_ns: u64,
        duration_ns: u64,
    },
    JumpInterpolationWithoutFlag {
        object_id: u32,
        block_index: usize,
        interp_ns: u64,
    },
    MixedCoordinateSystemForbidden {
        object_id: u32,
        block_index: usize,
    },
    CoordinateRoundTripDrift {
        object_id: u32,
        block_index: usize,
        drift: f64,
        tolerance: f64,
    },
    InvalidChannelLockDistance {
        value: f64,
    },
    InvalidDivergenceParameter {
        field: &'static str,
        value: f64,
    },
    QueryTimeOutOfRange {
        object_id: u32,
        time_ns: u64,
        start_ns: u64,
        end_ns: u64,
    },
    OrphanTrajectoryObject {
        object_id: u32,
    },
    MissingTrajectoryForObject {
        object_id: u32,
    },
    BinauralModeMismatch {
        object_id: u32,
        budget_mode: BinauralRenderMode,
        config_mode: BinauralRenderMode,
    },
}

impl fmt::Display for AdmSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteNumber { field } => {
                write!(f, "字段 {} 存在非有限数值（NaN 或无穷大）", field)
            }
            Self::CartesianOutOfRange { axis, value } => {
                write!(
                    f,
                    "笛卡尔坐标轴 {} 的值 {:.6} 超出合法区间 [-1.0, 1.0]",
                    axis, value
                )
            }
            Self::SphericalOutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "球坐标参数 {} 的值 {:.6} 超出合法区间 [{:.3}, {:.3}]",
                    field, value, min, max
                )
            }
            Self::UnitSphereRadiusExceeded { radius } => {
                write!(f, "单位球映射模式下笛卡尔半径 {:.6} 超过 1.0 上限", radius)
            }
            Self::UnitRangeViolation { field, value } => {
                write!(
                    f,
                    "归一化参数 {} 的值 {:.6} 超出 [0.0, 1.0] 范围",
                    field, value
                )
            }
            Self::GainOutOfRange { value_db } => {
                write!(
                    f,
                    "增益值 {:.3} dB 超出允许区间 [{:.1}, {:.1}] dB",
                    value_db, MIN_GAIN_DB, MAX_GAIN_DB
                )
            }
            Self::ImportanceOutOfRange { value } => {
                write!(
                    f,
                    "对象重要度 {} 超出 ADM 规范区间 [0, {}]",
                    value, MAX_IMPORTANCE
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {} Hz 超出允许范围 [{} Hz, {} Hz]",
                    sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidTimelineDuration { duration_ns } => {
                write!(f, "时间线总时长 {} ns 必须大于 0", duration_ns)
            }
            Self::BusChannelOverflow { requested, limit } => {
                write!(
                    f,
                    "总线声道请求总数 {} 超出 Atmos {} 声道硬上限",
                    requested, limit
                )
            }
            Self::DynamicObjectQuotaExceeded { active, quota } => {
                write!(
                    f,
                    "动态对象数量 {} 超出当前床配置允许的最大对象配额 {}",
                    active, quota
                )
            }
            Self::ChannelSlotOutOfRange { slot, limit } => {
                write!(f, "声道槽位 {} 超出合法范围 [1, {}]", slot, limit)
            }
            Self::ChannelSlotConflict {
                slot,
                existing_owner,
                incoming_owner,
            } => {
                write!(
                    f,
                    "声道槽位 {} 发生分配冲突：已由 {} 占用，无法再分配给 {}",
                    slot, existing_owner, incoming_owner
                )
            }
            Self::DuplicateBedId { bed_id } => {
                write!(f, "音频床编号 {} 重复注册", bed_id)
            }
            Self::DuplicateObjectId { object_id } => {
                write!(f, "三维对象编号 {} 重复注册", object_id)
            }
            Self::BedNotFound { bed_id } => {
                write!(f, "未找到编号为 {} 的音频床配置", bed_id)
            }
            Self::ObjectNotFound { object_id } => {
                write!(f, "未找到编号为 {} 的三维对象分配", object_id)
            }
            Self::InvalidBedLayoutChannelCount {
                layout,
                actual,
                required,
            } => {
                write!(
                    f,
                    "音频床布局 {} 要求 {} 个声道，但实际提供 {} 个声道",
                    layout.label_zh(),
                    required,
                    actual
                )
            }
            Self::DuplicateBedSpeakerLabel { bed_id, speaker } => {
                write!(
                    f,
                    "音频床 {} 中存在重复扬声器标签 {}",
                    bed_id,
                    speaker.adm_speaker_label()
                )
            }
            Self::UnexpectedBedSpeakerLabel {
                bed_id,
                layout,
                speaker,
            } => {
                write!(
                    f,
                    "音频床 {}（布局 {}）包含不属于该布局的扬声器标签 {}",
                    bed_id,
                    layout.label_zh(),
                    speaker.adm_speaker_label()
                )
            }
            Self::LfeBinauralModeForbidden { channel_name, mode } => {
                write!(
                    f,
                    "低频效果声道 {} 的双耳渲染模式必须为关闭（Off），禁止设置为 {}",
                    channel_name,
                    mode.label_zh()
                )
            }
            Self::RoomSizeScaleOutOfRange { scale } => {
                write!(
                    f,
                    "双耳虚拟房间比例 {:.4} 超出合法区间 [{:.2}, {:.2}]",
                    scale, MIN_ROOM_SIZE_SCALE, MAX_ROOM_SIZE_SCALE
                )
            }
            Self::EmptyTrackBlocks { object_id } => {
                write!(f, "三维对象 {} 的 ADM audioBlockFormat 轨迹为空", object_id)
            }
            Self::BlockDurationZero {
                object_id,
                block_index,
            } => {
                write!(
                    f,
                    "三维对象 {} 的第 {} 个块时长为 0 ns，违反规范",
                    object_id, block_index
                )
            }
            Self::BlockTimeOrderViolation {
                object_id,
                block_index,
                prev_start_ns,
                next_start_ns,
            } => {
                write!(
                    f,
                    "三维对象 {} 的第 {} 个块起始时间 {} ns 早于前一块起始时间 {} ns",
                    object_id, block_index, next_start_ns, prev_start_ns
                )
            }
            Self::BlockTimeOverlap {
                object_id,
                block_index,
                prev_end_ns,
                next_start_ns,
            } => {
                write!(
                    f,
                    "三维对象 {} 的第 {} 个块起始时间 {} ns 与前一块结束时间 {} ns 重叠",
                    object_id, block_index, next_start_ns, prev_end_ns
                )
            }
            Self::BlockTimeGapForbidden {
                object_id,
                block_index,
                gap_ns,
            } => {
                write!(
                    f,
                    "三维对象 {} 在第 {} 个块之前存在 {} ns 时间间隙，当前策略禁止轨迹断层",
                    object_id, block_index, gap_ns
                )
            }
            Self::JumpInterpolationExceedsDuration {
                object_id,
                block_index,
                interp_ns,
                duration_ns,
            } => {
                write!(
                    f,
                    "三维对象 {} 的第 {} 个块跳变插值时长 {} ns 超过块时长 {} ns",
                    object_id, block_index, interp_ns, duration_ns
                )
            }
            Self::JumpInterpolationWithoutFlag {
                object_id,
                block_index,
                interp_ns,
            } => {
                write!(
                    f,
                    "三维对象 {} 的第 {} 个块未启用 jumpPosition，但设置了非零插值时长 {} ns",
                    object_id, block_index, interp_ns
                )
            }
            Self::MixedCoordinateSystemForbidden {
                object_id,
                block_index,
            } => {
                write!(
                    f,
                    "三维对象 {} 在第 {} 个块切换了坐标体系，当前策略禁止单轨混用笛卡尔与球坐标",
                    object_id, block_index
                )
            }
            Self::CoordinateRoundTripDrift {
                object_id,
                block_index,
                drift,
                tolerance,
            } => {
                write!(
                    f,
                    "三维对象 {} 的第 {} 个块双坐标系一致性偏差 {:.9} 超出容差 {:.9}",
                    object_id, block_index, drift, tolerance
                )
            }
            Self::InvalidChannelLockDistance { value } => {
                write!(
                    f,
                    "声道锁定最大吸附距离 {:.6} 超出合法区间 [0.0, {:.1}]",
                    value, MAX_CHANNEL_LOCK_DISTANCE
                )
            }
            Self::InvalidDivergenceParameter { field, value } => {
                write!(f, "对象扩散参数 {} 的值 {:.6} 非法", field, value)
            }
            Self::QueryTimeOutOfRange {
                object_id,
                time_ns,
                start_ns,
                end_ns,
            } => {
                write!(
                    f,
                    "查询三维对象 {} 时刻 {} ns 超出轨迹覆盖范围 [{} ns, {} ns]",
                    object_id, time_ns, start_ns, end_ns
                )
            }
            Self::OrphanTrajectoryObject { object_id } => {
                write!(
                    f,
                    "轨迹表中的三维对象 {} 未在 128 声道总线预算中分配槽位",
                    object_id
                )
            }
            Self::MissingTrajectoryForObject { object_id } => {
                write!(
                    f,
                    "已分配槽位的三维对象 {} 缺少对应的 ADM 坐标轨迹",
                    object_id
                )
            }
            Self::BinauralModeMismatch {
                object_id,
                budget_mode,
                config_mode,
            } => {
                write!(
                    f,
                    "三维对象 {} 的双耳渲染模式不一致：总线预算为 {}，双耳配置为 {}",
                    object_id,
                    budget_mode.label_zh(),
                    config_mode.label_zh()
                )
            }
        }
    }
}

impl std::error::Error for AdmSpecError {}

fn check_finite(field: &'static str, value: f64) -> Result<(), AdmSpecError> {
    if !value.is_finite() {
        return Err(AdmSpecError::NonFiniteNumber { field });
    }
    Ok(())
}

fn check_unit_range(field: &'static str, value: f64) -> Result<(), AdmSpecError> {
    check_finite(field, value)?;
    if !(-EPSILON..=1.0 + EPSILON).contains(&value) {
        return Err(AdmSpecError::UnitRangeViolation { field, value });
    }
    Ok(())
}

fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn normalize_azimuth_deg(angle_deg: f64) -> f64 {
    let mut normalized = (angle_deg + 180.0).rem_euclid(360.0) - 180.0;
    if (normalized + 180.0).abs() <= EPSILON {
        normalized = 180.0;
    }
    if normalized.abs() <= EPSILON {
        0.0
    } else {
        normalized
    }
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, val: u64) -> u64 {
    fnv1a_update_bytes(hash, &val.to_le_bytes())
}

fn fnv1a_update_f64(hash: u64, val: f64) -> u64 {
    let canonical = if val == 0.0 { 0.0_f64 } else { val };
    fnv1a_update_u64(hash, canonical.to_bits())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoordinateSystem {
    Cartesian,
    Polar,
}

impl CoordinateSystem {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Cartesian => "笛卡尔坐标系",
            Self::Polar => "球面极坐标系",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SphericalMappingMode {
    AdmCubeNormalized,
    UnitSphere,
}

impl SphericalMappingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AdmCubeNormalized => "ADM 立方体全区间无损双射",
            Self::UnitSphere => "欧氏单位球面映射",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianCoord {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl CartesianCoord {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, AdmSpecError> {
        let coord = Self { x, y, z };
        coord.validate()?;
        Ok(coord)
    }

    pub fn origin() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        check_finite("x", self.x)?;
        check_finite("y", self.y)?;
        check_finite("z", self.z)?;
        if self.x.abs() > CARTESIAN_LIMIT + EPSILON {
            return Err(AdmSpecError::CartesianOutOfRange {
                axis: "X",
                value: self.x,
            });
        }
        if self.y.abs() > CARTESIAN_LIMIT + EPSILON {
            return Err(AdmSpecError::CartesianOutOfRange {
                axis: "Y",
                value: self.y,
            });
        }
        if self.z.abs() > CARTESIAN_LIMIT + EPSILON {
            return Err(AdmSpecError::CartesianOutOfRange {
                axis: "Z",
                value: self.z,
            });
        }
        Ok(())
    }

    pub fn clamped_unit_cube(self) -> Self {
        Self {
            x: self.x.clamp(-CARTESIAN_LIMIT, CARTESIAN_LIMIT),
            y: self.y.clamp(-CARTESIAN_LIMIT, CARTESIAN_LIMIT),
            z: self.z.clamp(-CARTESIAN_LIMIT, CARTESIAN_LIMIT),
        }
    }

    pub fn euclidean_norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn chebyshev_norm(self) -> f64 {
        self.x.abs().max(self.y.abs()).max(self.z.abs())
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x: lerp_f64(self.x, other.x, t),
            y: lerp_f64(self.y, other.y, t),
            z: lerp_f64(self.z, other.z, t),
        }
        .clamped_unit_cube()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance: f64,
}

impl SphericalCoord {
    pub fn new(azimuth_deg: f64, elevation_deg: f64, distance: f64) -> Result<Self, AdmSpecError> {
        let coord = Self {
            azimuth_deg,
            elevation_deg,
            distance,
        };
        coord.validate()?;
        Ok(coord)
    }

    pub fn origin() -> Self {
        Self {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            distance: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        check_finite("azimuth_deg", self.azimuth_deg)?;
        check_finite("elevation_deg", self.elevation_deg)?;
        check_finite("distance", self.distance)?;
        if self.azimuth_deg.abs() > AZIMUTH_LIMIT_DEG + EPSILON {
            return Err(AdmSpecError::SphericalOutOfRange {
                field: "azimuth_deg",
                value: self.azimuth_deg,
                min: -AZIMUTH_LIMIT_DEG,
                max: AZIMUTH_LIMIT_DEG,
            });
        }
        if self.elevation_deg.abs() > ELEVATION_LIMIT_DEG + EPSILON {
            return Err(AdmSpecError::SphericalOutOfRange {
                field: "elevation_deg",
                value: self.elevation_deg,
                min: -ELEVATION_LIMIT_DEG,
                max: ELEVATION_LIMIT_DEG,
            });
        }
        if !(-EPSILON..=1.0 + EPSILON).contains(&self.distance) {
            return Err(AdmSpecError::SphericalOutOfRange {
                field: "distance",
                value: self.distance,
                min: 0.0,
                max: 1.0,
            });
        }
        Ok(())
    }

    pub fn normalized(self) -> Self {
        let el = self
            .elevation_deg
            .clamp(-ELEVATION_LIMIT_DEG, ELEVATION_LIMIT_DEG);
        let az = if (el.abs() - ELEVATION_LIMIT_DEG).abs() <= EPSILON || self.distance <= EPSILON {
            0.0
        } else {
            normalize_azimuth_deg(self.azimuth_deg)
        };
        Self {
            azimuth_deg: az,
            elevation_deg: el,
            distance: self.distance.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmCoordinateTransform {
    pub mode: SphericalMappingMode,
}

impl AdmCoordinateTransform {
    pub fn new(mode: SphericalMappingMode) -> Self {
        Self { mode }
    }

    pub fn cartesian_to_spherical(
        &self,
        coord: CartesianCoord,
    ) -> Result<SphericalCoord, AdmSpecError> {
        coord.validate()?;
        let clamped = coord.clamped_unit_cube();
        let radius = clamped.euclidean_norm();
        if radius <= EPSILON {
            return Ok(SphericalCoord::origin());
        }
        let ux = clamped.x / radius;
        let uy = clamped.y / radius;
        let uz = clamped.z / radius;
        let elevation_rad = uz.clamp(-1.0, 1.0).asin();
        let elevation_deg = elevation_rad.to_degrees();
        let horiz = (ux * ux + uy * uy).sqrt();
        let azimuth_deg = if horiz <= EPSILON {
            0.0
        } else {
            normalize_azimuth_deg((-ux).atan2(uy).to_degrees())
        };
        let distance = match self.mode {
            SphericalMappingMode::AdmCubeNormalized => clamped.chebyshev_norm().clamp(0.0, 1.0),
            SphericalMappingMode::UnitSphere => {
                if radius > 1.0 + EPSILON {
                    return Err(AdmSpecError::UnitSphereRadiusExceeded { radius });
                }
                radius.clamp(0.0, 1.0)
            }
        };
        Ok(SphericalCoord {
            azimuth_deg,
            elevation_deg,
            distance,
        }
        .normalized())
    }

    pub fn spherical_to_cartesian(
        &self,
        coord: SphericalCoord,
    ) -> Result<CartesianCoord, AdmSpecError> {
        coord.validate()?;
        let norm = coord.normalized();
        if norm.distance <= EPSILON {
            return Ok(CartesianCoord::origin());
        }
        let az_rad = norm.azimuth_deg.to_radians();
        let el_rad = norm.elevation_deg.to_radians();
        let cos_el = el_rad.cos();
        let ux = -az_rad.sin() * cos_el;
        let uy = az_rad.cos() * cos_el;
        let uz = el_rad.sin();
        let scale = match self.mode {
            SphericalMappingMode::AdmCubeNormalized => {
                let max_comp = ux.abs().max(uy.abs()).max(uz.abs());
                if max_comp <= EPSILON {
                    0.0
                } else {
                    norm.distance / max_comp
                }
            }
            SphericalMappingMode::UnitSphere => norm.distance,
        };
        Ok(CartesianCoord {
            x: ux * scale,
            y: uy * scale,
            z: uz * scale,
        }
        .clamped_unit_cube())
    }

    pub fn round_trip_error_cartesian(&self, coord: CartesianCoord) -> Result<f64, AdmSpecError> {
        let sph = self.cartesian_to_spherical(coord)?;
        let back = self.spherical_to_cartesian(sph)?;
        Ok(coord.clamped_unit_cube().distance_to(back))
    }

    pub fn round_trip_error_spherical(&self, coord: SphericalCoord) -> Result<f64, AdmSpecError> {
        let cart = self.spherical_to_cartesian(coord)?;
        let back = self.cartesian_to_spherical(cart)?;
        let orig_cart = self.spherical_to_cartesian(coord.normalized())?;
        let back_cart = self.spherical_to_cartesian(back)?;
        Ok(orig_cart.distance_to(back_cart))
    }

    pub fn interpolate_spherical(
        &self,
        from: SphericalCoord,
        to: SphericalCoord,
        t: f64,
    ) -> Result<SphericalCoord, AdmSpecError> {
        from.validate()?;
        to.validate()?;
        check_unit_range("t", t)?;
        let a = from.normalized();
        let b = to.normalized();
        let mut delta_az = b.azimuth_deg - a.azimuth_deg;
        if delta_az > 180.0 {
            delta_az -= 360.0;
        } else if delta_az < -180.0 {
            delta_az += 360.0;
        }
        let az = normalize_azimuth_deg(a.azimuth_deg + delta_az * t);
        let el = lerp_f64(a.elevation_deg, b.elevation_deg, t)
            .clamp(-ELEVATION_LIMIT_DEG, ELEVATION_LIMIT_DEG);
        let dist = lerp_f64(a.distance, b.distance, t).clamp(0.0, 1.0);
        Ok(SphericalCoord {
            azimuth_deg: az,
            elevation_deg: el,
            distance: dist,
        }
        .normalized())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectSizeSpec {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub diffuse: f64,
}

impl ObjectSizeSpec {
    pub fn point_source() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            depth: 0.0,
            diffuse: 0.0,
        }
    }

    pub fn new(width: f64, height: f64, depth: f64, diffuse: f64) -> Result<Self, AdmSpecError> {
        let spec = Self {
            width,
            height,
            depth,
            diffuse,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        check_unit_range("width", self.width)?;
        check_unit_range("height", self.height)?;
        check_unit_range("depth", self.depth)?;
        check_unit_range("diffuse", self.diffuse)?;
        Ok(())
    }

    pub fn is_point_source(&self) -> bool {
        self.width <= EPSILON
            && self.height <= EPSILON
            && self.depth <= EPSILON
            && self.diffuse <= EPSILON
    }

    pub fn effective_spread_ratio(&self) -> f64 {
        let geom = (self.width + self.height + self.depth) / 3.0;
        (0.75 * geom + 0.25 * self.diffuse).clamp(0.0, 1.0)
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            width: lerp_f64(self.width, other.width, t).clamp(0.0, 1.0),
            height: lerp_f64(self.height, other.height, t).clamp(0.0, 1.0),
            depth: lerp_f64(self.depth, other.depth, t).clamp(0.0, 1.0),
            diffuse: lerp_f64(self.diffuse, other.diffuse, t).clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DivergedSubSource {
    pub position: CartesianCoord,
    pub energy_weight: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectDivergenceSpec {
    pub value: f64,
    pub azimuth_range_deg: f64,
    pub position_range: f64,
}

impl ObjectDivergenceSpec {
    pub fn none() -> Self {
        Self {
            value: 0.0,
            azimuth_range_deg: 0.0,
            position_range: 0.0,
        }
    }

    pub fn new(
        value: f64,
        azimuth_range_deg: f64,
        position_range: f64,
    ) -> Result<Self, AdmSpecError> {
        let spec = Self {
            value,
            azimuth_range_deg,
            position_range,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        check_unit_range("divergence.value", self.value)?;
        check_finite("divergence.azimuth_range_deg", self.azimuth_range_deg)?;
        if !(-EPSILON..=AZIMUTH_LIMIT_DEG + EPSILON).contains(&self.azimuth_range_deg) {
            return Err(AdmSpecError::InvalidDivergenceParameter {
                field: "azimuth_range_deg",
                value: self.azimuth_range_deg,
            });
        }
        check_finite("divergence.position_range", self.position_range)?;
        if !(-EPSILON..=1.0 + EPSILON).contains(&self.position_range) {
            return Err(AdmSpecError::InvalidDivergenceParameter {
                field: "position_range",
                value: self.position_range,
            });
        }
        Ok(())
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            value: lerp_f64(self.value, other.value, t).clamp(0.0, 1.0),
            azimuth_range_deg: lerp_f64(self.azimuth_range_deg, other.azimuth_range_deg, t)
                .clamp(0.0, AZIMUTH_LIMIT_DEG),
            position_range: lerp_f64(self.position_range, other.position_range, t).clamp(0.0, 1.0),
        }
    }

    pub fn compute_diverged_triad(
        &self,
        center: CartesianCoord,
    ) -> Result<[DivergedSubSource; 3], AdmSpecError> {
        self.validate()?;
        center.validate()?;
        let x_val = self.value.clamp(0.0, 1.0);
        let denom = x_val + 1.0;
        let center_energy = (1.0 - x_val) / denom;
        let side_energy = x_val / denom;
        let offset = if self.position_range > EPSILON {
            self.position_range.clamp(0.0, 1.0)
        } else {
            (self.azimuth_range_deg / AZIMUTH_LIMIT_DEG).clamp(0.0, 1.0)
        };
        let left = CartesianCoord {
            x: (center.x - offset).clamp(-CARTESIAN_LIMIT, CARTESIAN_LIMIT),
            y: center.y,
            z: center.z,
        };
        let right = CartesianCoord {
            x: (center.x + offset).clamp(-CARTESIAN_LIMIT, CARTESIAN_LIMIT),
            y: center.y,
            z: center.z,
        };
        Ok([
            DivergedSubSource {
                position: center.clamped_unit_cube(),
                energy_weight: center_energy,
            },
            DivergedSubSource {
                position: left,
                energy_weight: side_energy,
            },
            DivergedSubSource {
                position: right,
                energy_weight: side_energy,
            },
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelLockSpec {
    pub enabled: bool,
    pub max_distance: Option<f64>,
}

impl ChannelLockSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            max_distance: None,
        }
    }

    pub fn enabled_with_max_distance(max_distance: Option<f64>) -> Result<Self, AdmSpecError> {
        let spec = Self {
            enabled: true,
            max_distance,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        if let Some(dist) = self.max_distance {
            check_finite("channel_lock.max_distance", dist)?;
            if !(-EPSILON..=MAX_CHANNEL_LOCK_DISTANCE + EPSILON).contains(&dist) {
                return Err(AdmSpecError::InvalidChannelLockDistance { value: dist });
            }
        }
        Ok(())
    }

    pub fn should_snap(&self, distance_to_speaker: f64) -> bool {
        if !self.enabled || !distance_to_speaker.is_finite() || distance_to_speaker < 0.0 {
            return false;
        }
        match self.max_distance {
            Some(limit) => distance_to_speaker <= limit + EPSILON,
            None => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralRenderMode {
    Off,
    Near,
    Mid,
    Far,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralDistanceProfile {
    pub mode: BinauralRenderMode,
    pub early_reflection_gain_db: f64,
    pub late_reverb_send_db: f64,
    pub virtual_distance_m: f64,
    pub hrtf_enabled: bool,
    pub head_tracking_compatible: bool,
}

impl BinauralRenderMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭（直通立体声）",
            Self::Near => "近场双耳渲染（Near）",
            Self::Mid => "中场双耳渲染（Mid）",
            Self::Far => "远场双耳渲染（Far）",
        }
    }

    pub fn adm_tag(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Near => "near",
            Self::Mid => "mid",
            Self::Far => "far",
        }
    }

    pub fn distance_profile(self) -> BinauralDistanceProfile {
        match self {
            Self::Off => BinauralDistanceProfile {
                mode: Self::Off,
                early_reflection_gain_db: -120.0,
                late_reverb_send_db: -120.0,
                virtual_distance_m: 0.0,
                hrtf_enabled: false,
                head_tracking_compatible: false,
            },
            Self::Near => BinauralDistanceProfile {
                mode: Self::Near,
                early_reflection_gain_db: -18.0,
                late_reverb_send_db: -28.0,
                virtual_distance_m: 1.0,
                hrtf_enabled: true,
                head_tracking_compatible: true,
            },
            Self::Mid => BinauralDistanceProfile {
                mode: Self::Mid,
                early_reflection_gain_db: -10.5,
                late_reverb_send_db: -16.5,
                virtual_distance_m: 2.4,
                hrtf_enabled: true,
                head_tracking_compatible: true,
            },
            Self::Far => BinauralDistanceProfile {
                mode: Self::Far,
                early_reflection_gain_db: -5.5,
                late_reverb_send_db: -9.5,
                virtual_distance_m: 4.8,
                hrtf_enabled: true,
                head_tracking_compatible: true,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedLayout {
    Stereo2_0,
    Surround5_1,
    Surround7_1,
    Atmos7_1_2,
    Atmos7_1_4,
}

impl BedLayout {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo2_0 => "2.0 立体声床",
            Self::Surround5_1 => "5.1 环绕床",
            Self::Surround7_1 => "7.1 环绕床",
            Self::Atmos7_1_2 => "7.1.2 全景声标准床",
            Self::Atmos7_1_4 => "7.1.4 扩展顶部床",
        }
    }

    pub fn channel_count(self) -> u16 {
        match self {
            Self::Stereo2_0 => 2,
            Self::Surround5_1 => 6,
            Self::Surround7_1 => 8,
            Self::Atmos7_1_2 => BED_7_1_2_CHANNEL_COUNT,
            Self::Atmos7_1_4 => 12,
        }
    }

    pub fn required_speakers(self) -> Vec<BedSpeakerLabel> {
        match self {
            Self::Stereo2_0 => vec![BedSpeakerLabel::Left, BedSpeakerLabel::Right],
            Self::Surround5_1 => vec![
                BedSpeakerLabel::Left,
                BedSpeakerLabel::Right,
                BedSpeakerLabel::Center,
                BedSpeakerLabel::Lfe,
                BedSpeakerLabel::LeftSideSurround,
                BedSpeakerLabel::RightSideSurround,
            ],
            Self::Surround7_1 => vec![
                BedSpeakerLabel::Left,
                BedSpeakerLabel::Right,
                BedSpeakerLabel::Center,
                BedSpeakerLabel::Lfe,
                BedSpeakerLabel::LeftSideSurround,
                BedSpeakerLabel::RightSideSurround,
                BedSpeakerLabel::LeftRearSurround,
                BedSpeakerLabel::RightRearSurround,
            ],
            Self::Atmos7_1_2 => vec![
                BedSpeakerLabel::Left,
                BedSpeakerLabel::Right,
                BedSpeakerLabel::Center,
                BedSpeakerLabel::Lfe,
                BedSpeakerLabel::LeftSideSurround,
                BedSpeakerLabel::RightSideSurround,
                BedSpeakerLabel::LeftRearSurround,
                BedSpeakerLabel::RightRearSurround,
                BedSpeakerLabel::LeftTopFront,
                BedSpeakerLabel::RightTopFront,
            ],
            Self::Atmos7_1_4 => vec![
                BedSpeakerLabel::Left,
                BedSpeakerLabel::Right,
                BedSpeakerLabel::Center,
                BedSpeakerLabel::Lfe,
                BedSpeakerLabel::LeftSideSurround,
                BedSpeakerLabel::RightSideSurround,
                BedSpeakerLabel::LeftRearSurround,
                BedSpeakerLabel::RightRearSurround,
                BedSpeakerLabel::LeftTopFront,
                BedSpeakerLabel::RightTopFront,
                BedSpeakerLabel::LeftTopRear,
                BedSpeakerLabel::RightTopRear,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedSpeakerLabel {
    Left,
    Right,
    Center,
    Lfe,
    LeftSideSurround,
    RightSideSurround,
    LeftRearSurround,
    RightRearSurround,
    LeftTopFront,
    RightTopFront,
    LeftTopRear,
    RightTopRear,
}

impl BedSpeakerLabel {
    pub fn adm_speaker_label(self) -> &'static str {
        match self {
            Self::Left => "M+030",
            Self::Right => "M-030",
            Self::Center => "M+000",
            Self::Lfe => "LFE",
            Self::LeftSideSurround => "M+090",
            Self::RightSideSurround => "M-090",
            Self::LeftRearSurround => "M+135",
            Self::RightRearSurround => "M-135",
            Self::LeftTopFront => "U+045",
            Self::RightTopFront => "U-045",
            Self::LeftTopRear => "U+135",
            Self::RightTopRear => "U-135",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn default_binaural_mode(self) -> BinauralRenderMode {
        match self {
            Self::Lfe => BinauralRenderMode::Off,
            Self::Center => BinauralRenderMode::Off,
            Self::Left | Self::Right => BinauralRenderMode::Near,
            Self::LeftSideSurround | Self::RightSideSurround => BinauralRenderMode::Mid,
            Self::LeftRearSurround | Self::RightRearSurround => BinauralRenderMode::Far,
            Self::LeftTopFront | Self::RightTopFront | Self::LeftTopRear | Self::RightTopRear => {
                BinauralRenderMode::Mid
            }
        }
    }

    pub fn nominal_cartesian(self) -> CartesianCoord {
        match self {
            Self::Left => CartesianCoord {
                x: -1.0,
                y: 1.0,
                z: 0.0,
            },
            Self::Right => CartesianCoord {
                x: 1.0,
                y: 1.0,
                z: 0.0,
            },
            Self::Center => CartesianCoord {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            Self::Lfe => CartesianCoord {
                x: 0.0,
                y: 1.0,
                z: -1.0,
            },
            Self::LeftSideSurround => CartesianCoord {
                x: -1.0,
                y: 0.0,
                z: 0.0,
            },
            Self::RightSideSurround => CartesianCoord {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            Self::LeftRearSurround => CartesianCoord {
                x: -1.0,
                y: -1.0,
                z: 0.0,
            },
            Self::RightRearSurround => CartesianCoord {
                x: 1.0,
                y: -1.0,
                z: 0.0,
            },
            Self::LeftTopFront => CartesianCoord {
                x: -1.0,
                y: 0.5,
                z: 1.0,
            },
            Self::RightTopFront => CartesianCoord {
                x: 1.0,
                y: 0.5,
                z: 1.0,
            },
            Self::LeftTopRear => CartesianCoord {
                x: -1.0,
                y: -0.5,
                z: 1.0,
            },
            Self::RightTopRear => CartesianCoord {
                x: 1.0,
                y: -0.5,
                z: 1.0,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BedChannelAssignment {
    pub speaker: BedSpeakerLabel,
    pub bus_channel_slot: u16,
    pub binaural_mode: BinauralRenderMode,
    pub gain_db: f64,
}

impl BedChannelAssignment {
    pub fn validate(&self) -> Result<(), AdmSpecError> {
        if self.bus_channel_slot == 0 || self.bus_channel_slot > TOTAL_ATMOS_BUS_CHANNELS {
            return Err(AdmSpecError::ChannelSlotOutOfRange {
                slot: self.bus_channel_slot,
                limit: TOTAL_ATMOS_BUS_CHANNELS,
            });
        }
        check_finite("bed_channel.gain_db", self.gain_db)?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.gain_db) {
            return Err(AdmSpecError::GainOutOfRange {
                value_db: self.gain_db,
            });
        }
        if self.speaker.is_lfe() && self.binaural_mode != BinauralRenderMode::Off {
            return Err(AdmSpecError::LfeBinauralModeForbidden {
                channel_name: self.speaker.adm_speaker_label().to_string(),
                mode: self.binaural_mode,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BedAllocation {
    pub bed_id: u32,
    pub name: String,
    pub layout: BedLayout,
    pub channels: Vec<BedChannelAssignment>,
}

impl BedAllocation {
    pub fn standard_7_1_2(
        bed_id: u32,
        name: impl Into<String>,
        start_slot: u16,
    ) -> Result<Self, AdmSpecError> {
        let speakers = BedLayout::Atmos7_1_2.required_speakers();
        let mut channels = Vec::with_capacity(speakers.len());
        for (offset, speaker) in speakers.into_iter().enumerate() {
            let slot = start_slot.saturating_add(offset as u16);
            channels.push(BedChannelAssignment {
                speaker,
                bus_channel_slot: slot,
                binaural_mode: speaker.default_binaural_mode(),
                gain_db: 0.0,
            });
        }
        let bed = Self {
            bed_id,
            name: name.into(),
            layout: BedLayout::Atmos7_1_2,
            channels,
        };
        bed.validate()?;
        Ok(bed)
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        let required_speakers = self.layout.required_speakers();
        if self.channels.len() != required_speakers.len() {
            return Err(AdmSpecError::InvalidBedLayoutChannelCount {
                layout: self.layout,
                actual: self.channels.len(),
                required: required_speakers.len(),
            });
        }
        let allowed_set: BTreeSet<BedSpeakerLabel> = required_speakers.into_iter().collect();
        let mut seen = BTreeSet::new();
        for ch in &self.channels {
            ch.validate()?;
            if !allowed_set.contains(&ch.speaker) {
                return Err(AdmSpecError::UnexpectedBedSpeakerLabel {
                    bed_id: self.bed_id,
                    layout: self.layout,
                    speaker: ch.speaker,
                });
            }
            if !seen.insert(ch.speaker) {
                return Err(AdmSpecError::DuplicateBedSpeakerLabel {
                    bed_id: self.bed_id,
                    speaker: ch.speaker,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectAllocation {
    pub object_id: u32,
    pub name: String,
    pub bus_channel_slot: u16,
    pub importance: u8,
    pub binaural_mode: BinauralRenderMode,
    pub screen_ref: bool,
    pub group_id: Option<u32>,
}

impl ObjectAllocation {
    pub fn validate(&self) -> Result<(), AdmSpecError> {
        if self.bus_channel_slot == 0 || self.bus_channel_slot > TOTAL_ATMOS_BUS_CHANNELS {
            return Err(AdmSpecError::ChannelSlotOutOfRange {
                slot: self.bus_channel_slot,
                limit: TOTAL_ATMOS_BUS_CHANNELS,
            });
        }
        if self.importance > MAX_IMPORTANCE {
            return Err(AdmSpecError::ImportanceOutOfRange {
                value: self.importance,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelOwner {
    Bed {
        bed_id: u32,
        speaker: BedSpeakerLabel,
    },
    Object {
        object_id: u32,
    },
}

impl ChannelOwner {
    pub fn label_zh(&self) -> String {
        match self {
            Self::Bed { bed_id, speaker } => {
                format!("音频床#{}({})", bed_id, speaker.adm_speaker_label())
            }
            Self::Object { object_id } => format!("三维对象#{}", object_id),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusBudgetReport {
    pub total_capacity: u16,
    pub bed_count: usize,
    pub bed_channels_used: u16,
    pub dynamic_object_quota: u16,
    pub active_objects: u16,
    pub remaining_object_slots: u16,
    pub utilization_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtmosBusBudget {
    total_capacity: u16,
    beds: BTreeMap<u32, BedAllocation>,
    objects: BTreeMap<u32, ObjectAllocation>,
    slot_owners: BTreeMap<u16, ChannelOwner>,
}

impl AtmosBusBudget {
    pub fn new_empty() -> Self {
        Self {
            total_capacity: TOTAL_ATMOS_BUS_CHANNELS,
            beds: BTreeMap::new(),
            objects: BTreeMap::new(),
            slot_owners: BTreeMap::new(),
        }
    }

    pub fn new_default_7_1_2() -> Result<Self, AdmSpecError> {
        let mut budget = Self::new_empty();
        let primary_bed = BedAllocation::standard_7_1_2(1, "主 7.1.2 全景声床", 1)?;
        budget.add_bed(primary_bed)?;
        Ok(budget)
    }

    pub fn beds(&self) -> &BTreeMap<u32, BedAllocation> {
        &self.beds
    }

    pub fn objects(&self) -> &BTreeMap<u32, ObjectAllocation> {
        &self.objects
    }

    pub fn slot_owners(&self) -> &BTreeMap<u16, ChannelOwner> {
        &self.slot_owners
    }

    pub fn bed_channel_count(&self) -> u16 {
        let total: usize = self.beds.values().map(|b| b.channels.len()).sum();
        total as u16
    }

    pub fn dynamic_object_quota(&self) -> u16 {
        self.total_capacity.saturating_sub(self.bed_channel_count())
    }

    pub fn object_channel_count(&self) -> u16 {
        self.objects.len() as u16
    }

    pub fn used_channel_count(&self) -> u16 {
        self.slot_owners.len() as u16
    }

    pub fn remaining_object_quota(&self) -> u16 {
        self.dynamic_object_quota()
            .saturating_sub(self.object_channel_count())
    }

    pub fn free_slots(&self) -> Vec<u16> {
        (1..=self.total_capacity)
            .filter(|slot| !self.slot_owners.contains_key(slot))
            .collect()
    }

    pub fn add_bed(&mut self, bed: BedAllocation) -> Result<(), AdmSpecError> {
        bed.validate()?;
        if self.beds.contains_key(&bed.bed_id) {
            return Err(AdmSpecError::DuplicateBedId { bed_id: bed.bed_id });
        }
        let requested = self
            .used_channel_count()
            .saturating_add(bed.channels.len() as u16);
        if requested > self.total_capacity {
            return Err(AdmSpecError::BusChannelOverflow {
                requested,
                limit: self.total_capacity,
            });
        }
        let mut pending_slots = BTreeSet::new();
        for ch in &bed.channels {
            let incoming = ChannelOwner::Bed {
                bed_id: bed.bed_id,
                speaker: ch.speaker,
            };
            if let Some(existing) = self.slot_owners.get(&ch.bus_channel_slot) {
                return Err(AdmSpecError::ChannelSlotConflict {
                    slot: ch.bus_channel_slot,
                    existing_owner: existing.label_zh(),
                    incoming_owner: incoming.label_zh(),
                });
            }
            if !pending_slots.insert(ch.bus_channel_slot) {
                return Err(AdmSpecError::ChannelSlotConflict {
                    slot: ch.bus_channel_slot,
                    existing_owner: incoming.label_zh(),
                    incoming_owner: incoming.label_zh(),
                });
            }
        }
        for ch in &bed.channels {
            self.slot_owners.insert(
                ch.bus_channel_slot,
                ChannelOwner::Bed {
                    bed_id: bed.bed_id,
                    speaker: ch.speaker,
                },
            );
        }
        self.beds.insert(bed.bed_id, bed);
        Ok(())
    }

    pub fn remove_bed(&mut self, bed_id: u32) -> Result<BedAllocation, AdmSpecError> {
        let Some(bed) = self.beds.remove(&bed_id) else {
            return Err(AdmSpecError::BedNotFound { bed_id });
        };
        for ch in &bed.channels {
            self.slot_owners.remove(&ch.bus_channel_slot);
        }
        Ok(bed)
    }

    pub fn allocate_object(
        &mut self,
        object_id: u32,
        name: impl Into<String>,
        importance: u8,
        binaural_mode: BinauralRenderMode,
        screen_ref: bool,
        group_id: Option<u32>,
    ) -> Result<u16, AdmSpecError> {
        if self.objects.contains_key(&object_id) {
            return Err(AdmSpecError::DuplicateObjectId { object_id });
        }
        let quota = self.dynamic_object_quota();
        let next_active = self.object_channel_count().saturating_add(1);
        if next_active > quota {
            return Err(AdmSpecError::DynamicObjectQuotaExceeded {
                active: next_active,
                quota,
            });
        }
        let Some(slot) = (1..=self.total_capacity).find(|s| !self.slot_owners.contains_key(s))
        else {
            return Err(AdmSpecError::BusChannelOverflow {
                requested: self.used_channel_count().saturating_add(1),
                limit: self.total_capacity,
            });
        };
        let alloc = ObjectAllocation {
            object_id,
            name: name.into(),
            bus_channel_slot: slot,
            importance,
            binaural_mode,
            screen_ref,
            group_id,
        };
        self.allocate_object_at_slot(alloc)?;
        Ok(slot)
    }

    pub fn allocate_object_at_slot(&mut self, alloc: ObjectAllocation) -> Result<(), AdmSpecError> {
        alloc.validate()?;
        if self.objects.contains_key(&alloc.object_id) {
            return Err(AdmSpecError::DuplicateObjectId {
                object_id: alloc.object_id,
            });
        }
        let quota = self.dynamic_object_quota();
        let next_active = self.object_channel_count().saturating_add(1);
        if next_active > quota {
            return Err(AdmSpecError::DynamicObjectQuotaExceeded {
                active: next_active,
                quota,
            });
        }
        let incoming = ChannelOwner::Object {
            object_id: alloc.object_id,
        };
        if let Some(existing) = self.slot_owners.get(&alloc.bus_channel_slot) {
            return Err(AdmSpecError::ChannelSlotConflict {
                slot: alloc.bus_channel_slot,
                existing_owner: existing.label_zh(),
                incoming_owner: incoming.label_zh(),
            });
        }
        self.slot_owners.insert(alloc.bus_channel_slot, incoming);
        self.objects.insert(alloc.object_id, alloc);
        Ok(())
    }

    pub fn release_object(&mut self, object_id: u32) -> Result<ObjectAllocation, AdmSpecError> {
        let Some(alloc) = self.objects.remove(&object_id) else {
            return Err(AdmSpecError::ObjectNotFound { object_id });
        };
        self.slot_owners.remove(&alloc.bus_channel_slot);
        Ok(alloc)
    }

    pub fn reclaim_lowest_importance_object(
        &mut self,
        incoming_importance: u8,
    ) -> Option<ObjectAllocation> {
        let candidate_id = self
            .objects
            .values()
            .filter(|obj| obj.importance < incoming_importance)
            .min_by_key(|obj| (obj.importance, obj.object_id))
            .map(|obj| obj.object_id)?;
        self.release_object(candidate_id).ok()
    }

    pub fn budget_report(&self) -> BusBudgetReport {
        let bed_channels_used = self.bed_channel_count();
        let dynamic_object_quota = self.dynamic_object_quota();
        let active_objects = self.object_channel_count();
        let remaining_object_slots = self.remaining_object_quota();
        let utilization_ratio =
            f64::from(self.used_channel_count()) / f64::from(self.total_capacity);
        BusBudgetReport {
            total_capacity: self.total_capacity,
            bed_count: self.beds.len(),
            bed_channels_used,
            dynamic_object_quota,
            active_objects,
            remaining_object_slots,
            utilization_ratio,
        }
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        let mut rebuilt_slots: BTreeMap<u16, ChannelOwner> = BTreeMap::new();
        for bed in self.beds.values() {
            bed.validate()?;
            for ch in &bed.channels {
                let owner = ChannelOwner::Bed {
                    bed_id: bed.bed_id,
                    speaker: ch.speaker,
                };
                if let Some(existing) = rebuilt_slots.get(&ch.bus_channel_slot) {
                    return Err(AdmSpecError::ChannelSlotConflict {
                        slot: ch.bus_channel_slot,
                        existing_owner: existing.label_zh(),
                        incoming_owner: owner.label_zh(),
                    });
                }
                rebuilt_slots.insert(ch.bus_channel_slot, owner);
            }
        }
        for obj in self.objects.values() {
            obj.validate()?;
            let owner = ChannelOwner::Object {
                object_id: obj.object_id,
            };
            if let Some(existing) = rebuilt_slots.get(&obj.bus_channel_slot) {
                return Err(AdmSpecError::ChannelSlotConflict {
                    slot: obj.bus_channel_slot,
                    existing_owner: existing.label_zh(),
                    incoming_owner: owner.label_zh(),
                });
            }
            rebuilt_slots.insert(obj.bus_channel_slot, owner);
        }
        if rebuilt_slots.len() > usize::from(self.total_capacity) {
            return Err(AdmSpecError::BusChannelOverflow {
                requested: rebuilt_slots.len() as u16,
                limit: self.total_capacity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralDownmixConfig {
    pub bed_channel_modes: BTreeMap<BedSpeakerLabel, BinauralRenderMode>,
    pub object_modes: BTreeMap<u32, BinauralRenderMode>,
    pub enable_head_tracking: bool,
    pub room_size_scale: f64,
}

impl BinauralDownmixConfig {
    pub fn default_7_1_2() -> Self {
        let mut bed_channel_modes = BTreeMap::new();
        for speaker in BedLayout::Atmos7_1_2.required_speakers() {
            bed_channel_modes.insert(speaker, speaker.default_binaural_mode());
        }
        Self {
            bed_channel_modes,
            object_modes: BTreeMap::new(),
            enable_head_tracking: true,
            room_size_scale: 1.0,
        }
    }

    pub fn set_bed_mode(
        &mut self,
        speaker: BedSpeakerLabel,
        mode: BinauralRenderMode,
    ) -> Result<(), AdmSpecError> {
        if speaker.is_lfe() && mode != BinauralRenderMode::Off {
            return Err(AdmSpecError::LfeBinauralModeForbidden {
                channel_name: speaker.adm_speaker_label().to_string(),
                mode,
            });
        }
        self.bed_channel_modes.insert(speaker, mode);
        Ok(())
    }

    pub fn set_object_mode(&mut self, object_id: u32, mode: BinauralRenderMode) {
        self.object_modes.insert(object_id, mode);
    }

    pub fn validate(&self) -> Result<(), AdmSpecError> {
        check_finite("room_size_scale", self.room_size_scale)?;
        if !(MIN_ROOM_SIZE_SCALE..=MAX_ROOM_SIZE_SCALE).contains(&self.room_size_scale) {
            return Err(AdmSpecError::RoomSizeScaleOutOfRange {
                scale: self.room_size_scale,
            });
        }
        for (&speaker, &mode) in &self.bed_channel_modes {
            if speaker.is_lfe() && mode != BinauralRenderMode::Off {
                return Err(AdmSpecError::LfeBinauralModeForbidden {
                    channel_name: speaker.adm_speaker_label().to_string(),
                    mode,
                });
            }
        }
        Ok(())
    }

    pub fn mode_histogram(&self) -> BTreeMap<BinauralRenderMode, usize> {
        let mut hist = BTreeMap::new();
        for &mode in self.bed_channel_modes.values() {
            *hist.entry(mode).or_insert(0) += 1;
        }
        for &mode in self.object_modes.values() {
            *hist.entry(mode).or_insert(0) += 1;
        }
        hist
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmJumpPosition {
    pub enabled: bool,
    pub interpolation_length_ns: u64,
}

impl AdmJumpPosition {
    pub fn continuous() -> Self {
        Self {
            enabled: false,
            interpolation_length_ns: 0,
        }
    }

    pub fn instant_jump() -> Self {
        Self {
            enabled: true,
            interpolation_length_ns: 0,
        }
    }

    pub fn ramped_jump(interpolation_length_ns: u64) -> Self {
        Self {
            enabled: true,
            interpolation_length_ns,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmAudioBlockFormat {
    pub block_id: String,
    pub rtime_ns: u64,
    pub duration_ns: u64,
    pub coordinate_system: CoordinateSystem,
    pub cartesian: CartesianCoord,
    pub spherical: SphericalCoord,
    pub gain_db: f64,
    pub size: ObjectSizeSpec,
    pub divergence: ObjectDivergenceSpec,
    pub channel_lock: ChannelLockSpec,
    pub jump_position: AdmJumpPosition,
    pub importance: u8,
    pub screen_ref: bool,
}

impl AdmAudioBlockFormat {
    pub fn from_cartesian(
        block_id: impl Into<String>,
        rtime_ns: u64,
        duration_ns: u64,
        cartesian: CartesianCoord,
        mapping_mode: SphericalMappingMode,
    ) -> Result<Self, AdmSpecError> {
        let transform = AdmCoordinateTransform::new(mapping_mode);
        let spherical = transform.cartesian_to_spherical(cartesian)?;
        Ok(Self {
            block_id: block_id.into(),
            rtime_ns,
            duration_ns,
            coordinate_system: CoordinateSystem::Cartesian,
            cartesian: cartesian.clamped_unit_cube(),
            spherical,
            gain_db: 0.0,
            size: ObjectSizeSpec::point_source(),
            divergence: ObjectDivergenceSpec::none(),
            channel_lock: ChannelLockSpec::disabled(),
            jump_position: AdmJumpPosition::continuous(),
            importance: MAX_IMPORTANCE,
            screen_ref: false,
        })
    }

    pub fn from_spherical(
        block_id: impl Into<String>,
        rtime_ns: u64,
        duration_ns: u64,
        spherical: SphericalCoord,
        mapping_mode: SphericalMappingMode,
    ) -> Result<Self, AdmSpecError> {
        let transform = AdmCoordinateTransform::new(mapping_mode);
        let cartesian = transform.spherical_to_cartesian(spherical)?;
        Ok(Self {
            block_id: block_id.into(),
            rtime_ns,
            duration_ns,
            coordinate_system: CoordinateSystem::Polar,
            cartesian,
            spherical: spherical.normalized(),
            gain_db: 0.0,
            size: ObjectSizeSpec::point_source(),
            divergence: ObjectDivergenceSpec::none(),
            channel_lock: ChannelLockSpec::disabled(),
            jump_position: AdmJumpPosition::continuous(),
            importance: MAX_IMPORTANCE,
            screen_ref: false,
        })
    }

    pub fn end_time_ns(&self) -> u64 {
        self.rtime_ns.saturating_add(self.duration_ns)
    }

    pub fn validate(
        &self,
        object_id: u32,
        block_index: usize,
        mapping_mode: SphericalMappingMode,
        round_trip_tolerance: f64,
    ) -> Result<(), AdmSpecError> {
        if self.duration_ns == 0 {
            return Err(AdmSpecError::BlockDurationZero {
                object_id,
                block_index,
            });
        }
        self.cartesian.validate()?;
        self.spherical.validate()?;
        check_finite("block.gain_db", self.gain_db)?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.gain_db) {
            return Err(AdmSpecError::GainOutOfRange {
                value_db: self.gain_db,
            });
        }
        self.size.validate()?;
        self.divergence.validate()?;
        self.channel_lock.validate()?;
        if self.importance > MAX_IMPORTANCE {
            return Err(AdmSpecError::ImportanceOutOfRange {
                value: self.importance,
            });
        }
        if !self.jump_position.enabled && self.jump_position.interpolation_length_ns > 0 {
            return Err(AdmSpecError::JumpInterpolationWithoutFlag {
                object_id,
                block_index,
                interp_ns: self.jump_position.interpolation_length_ns,
            });
        }
        if self.jump_position.enabled
            && self.jump_position.interpolation_length_ns > self.duration_ns
        {
            return Err(AdmSpecError::JumpInterpolationExceedsDuration {
                object_id,
                block_index,
                interp_ns: self.jump_position.interpolation_length_ns,
                duration_ns: self.duration_ns,
            });
        }
        let transform = AdmCoordinateTransform::new(mapping_mode);
        let derived_cart = transform.spherical_to_cartesian(self.spherical)?;
        let drift = self.cartesian.distance_to(derived_cart);
        if drift > round_trip_tolerance {
            return Err(AdmSpecError::CoordinateRoundTripDrift {
                object_id,
                block_index,
                drift,
                tolerance: round_trip_tolerance,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryValidationPolicy {
    pub allow_gaps: bool,
    pub allow_mixed_coordinate_systems: bool,
    pub max_cartesian_speed_per_sec: f64,
    pub max_round_trip_tolerance: f64,
    pub mapping_mode: SphericalMappingMode,
}

impl TrajectoryValidationPolicy {
    pub fn strict_default() -> Self {
        Self {
            allow_gaps: false,
            allow_mixed_coordinate_systems: false,
            max_cartesian_speed_per_sec: 8.0,
            max_round_trip_tolerance: 1e-6,
            mapping_mode: SphericalMappingMode::AdmCubeNormalized,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrajectoryAuditReport {
    pub object_id: u32,
    pub block_count: usize,
    pub start_time_ns: u64,
    pub end_time_ns: u64,
    pub total_duration_ns: u64,
    pub jump_block_count: usize,
    pub gap_count: usize,
    pub max_cartesian_speed_per_sec: f64,
    pub speed_warning_count: usize,
    pub digest: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterpolatedObjectState {
    pub time_ns: u64,
    pub block_index: usize,
    pub cartesian: CartesianCoord,
    pub spherical: SphericalCoord,
    pub gain_db: f64,
    pub size: ObjectSizeSpec,
    pub divergence: ObjectDivergenceSpec,
    pub is_jump_transition: bool,
    pub interpolation_progress: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmObjectTrajectory {
    pub object_id: u32,
    pub blocks: Vec<AdmAudioBlockFormat>,
}

impl AdmObjectTrajectory {
    pub fn new(object_id: u32, blocks: Vec<AdmAudioBlockFormat>) -> Self {
        Self { object_id, blocks }
    }

    pub fn validate(
        &self,
        policy: &TrajectoryValidationPolicy,
    ) -> Result<TrajectoryAuditReport, AdmSpecError> {
        if self.blocks.is_empty() {
            return Err(AdmSpecError::EmptyTrackBlocks {
                object_id: self.object_id,
            });
        }
        let first_coord_sys = self.blocks[0].coordinate_system;
        let mut jump_block_count = 0usize;
        let mut gap_count = 0usize;
        let mut max_speed = 0.0_f64;
        let mut speed_warning_count = 0usize;
        let mut digest = fnv1a_update_u64(FNV_OFFSET_BASIS, u64::from(self.object_id));

        for (idx, block) in self.blocks.iter().enumerate() {
            block.validate(
                self.object_id,
                idx,
                policy.mapping_mode,
                policy.max_round_trip_tolerance,
            )?;
            if !policy.allow_mixed_coordinate_systems && block.coordinate_system != first_coord_sys
            {
                return Err(AdmSpecError::MixedCoordinateSystemForbidden {
                    object_id: self.object_id,
                    block_index: idx,
                });
            }
            if block.jump_position.enabled {
                jump_block_count += 1;
            }
            if idx > 0 {
                let prev = &self.blocks[idx - 1];
                if block.rtime_ns < prev.rtime_ns {
                    return Err(AdmSpecError::BlockTimeOrderViolation {
                        object_id: self.object_id,
                        block_index: idx,
                        prev_start_ns: prev.rtime_ns,
                        next_start_ns: block.rtime_ns,
                    });
                }
                let prev_end = prev.end_time_ns();
                if block.rtime_ns < prev_end {
                    return Err(AdmSpecError::BlockTimeOverlap {
                        object_id: self.object_id,
                        block_index: idx,
                        prev_end_ns: prev_end,
                        next_start_ns: block.rtime_ns,
                    });
                }
                if block.rtime_ns > prev_end {
                    let gap_ns = block.rtime_ns - prev_end;
                    if !policy.allow_gaps {
                        return Err(AdmSpecError::BlockTimeGapForbidden {
                            object_id: self.object_id,
                            block_index: idx,
                            gap_ns,
                        });
                    }
                    gap_count += 1;
                }
                let dist = prev.cartesian.distance_to(block.cartesian);
                let ramp_ns = if block.jump_position.enabled {
                    block.jump_position.interpolation_length_ns
                } else {
                    block.duration_ns
                };
                if ramp_ns > 0 {
                    let speed = dist / (ramp_ns as f64 * 1e-9);
                    if speed > max_speed {
                        max_speed = speed;
                    }
                    if speed > policy.max_cartesian_speed_per_sec {
                        speed_warning_count += 1;
                    }
                }
            }
            digest = fnv1a_update_bytes(digest, block.block_id.as_bytes());
            digest = fnv1a_update_u64(digest, block.rtime_ns);
            digest = fnv1a_update_u64(digest, block.duration_ns);
            digest = fnv1a_update_f64(digest, block.cartesian.x);
            digest = fnv1a_update_f64(digest, block.cartesian.y);
            digest = fnv1a_update_f64(digest, block.cartesian.z);
            digest = fnv1a_update_f64(digest, block.gain_db);
            digest = fnv1a_update_f64(digest, block.size.width);
            digest = fnv1a_update_f64(digest, block.size.height);
            digest = fnv1a_update_f64(digest, block.size.depth);
            digest = fnv1a_update_f64(digest, block.size.diffuse);
            digest = fnv1a_update_f64(digest, block.divergence.value);
        }

        let start_time_ns = self.blocks[0].rtime_ns;
        let end_time_ns = self.blocks[self.blocks.len() - 1].end_time_ns();
        Ok(TrajectoryAuditReport {
            object_id: self.object_id,
            block_count: self.blocks.len(),
            start_time_ns,
            end_time_ns,
            total_duration_ns: end_time_ns.saturating_sub(start_time_ns),
            jump_block_count,
            gap_count,
            max_cartesian_speed_per_sec: max_speed,
            speed_warning_count,
            digest,
        })
    }

    pub fn evaluate_at(
        &self,
        time_ns: u64,
        mapping_mode: SphericalMappingMode,
    ) -> Result<InterpolatedObjectState, AdmSpecError> {
        if self.blocks.is_empty() {
            return Err(AdmSpecError::EmptyTrackBlocks {
                object_id: self.object_id,
            });
        }
        let start_ns = self.blocks[0].rtime_ns;
        let end_ns = self.blocks[self.blocks.len() - 1].end_time_ns();
        if time_ns < start_ns || time_ns > end_ns {
            return Err(AdmSpecError::QueryTimeOutOfRange {
                object_id: self.object_id,
                time_ns,
                start_ns,
                end_ns,
            });
        }

        let mut selected_idx = None;
        for (idx, block) in self.blocks.iter().enumerate() {
            let b_end = block.end_time_ns();
            let is_last = idx + 1 == self.blocks.len();
            if time_ns >= block.rtime_ns && (time_ns < b_end || (is_last && time_ns == b_end)) {
                selected_idx = Some(idx);
                break;
            }
        }
        let Some(block_index) = selected_idx else {
            return Err(AdmSpecError::QueryTimeOutOfRange {
                object_id: self.object_id,
                time_ns,
                start_ns,
                end_ns,
            });
        };

        let block = &self.blocks[block_index];
        let transform = AdmCoordinateTransform::new(mapping_mode);
        let elapsed_ns = time_ns.saturating_sub(block.rtime_ns);

        if block_index == 0
            || (block.jump_position.enabled && block.jump_position.interpolation_length_ns == 0)
        {
            return Ok(InterpolatedObjectState {
                time_ns,
                block_index,
                cartesian: block.cartesian,
                spherical: block.spherical,
                gain_db: block.gain_db,
                size: block.size,
                divergence: block.divergence,
                is_jump_transition: block.jump_position.enabled,
                interpolation_progress: 1.0,
            });
        }

        let prev = &self.blocks[block_index - 1];
        let ramp_ns = if block.jump_position.enabled {
            block.jump_position.interpolation_length_ns
        } else {
            block.duration_ns
        };
        let t = if ramp_ns == 0 || elapsed_ns >= ramp_ns {
            1.0
        } else {
            (elapsed_ns as f64 / ramp_ns as f64).clamp(0.0, 1.0)
        };

        let (cartesian, spherical) = match block.coordinate_system {
            CoordinateSystem::Cartesian => {
                let cart = prev.cartesian.lerp(block.cartesian, t);
                let sph = transform.cartesian_to_spherical(cart)?;
                (cart, sph)
            }
            CoordinateSystem::Polar => {
                let sph = transform.interpolate_spherical(prev.spherical, block.spherical, t)?;
                let cart = transform.spherical_to_cartesian(sph)?;
                (cart, sph)
            }
        };

        Ok(InterpolatedObjectState {
            time_ns,
            block_index,
            cartesian,
            spherical,
            gain_db: lerp_f64(prev.gain_db, block.gain_db, t),
            size: prev.size.lerp(block.size, t),
            divergence: prev.divergence.lerp(block.divergence, t),
            is_jump_transition: block.jump_position.enabled,
            interpolation_progress: t,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "告警",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtmosAdmAuditReport {
    pub session_name: String,
    pub sample_rate_hz: u32,
    pub timeline_duration_ns: u64,
    pub bus_report: BusBudgetReport,
    pub trajectory_reports: BTreeMap<u32, TrajectoryAuditReport>,
    pub binaural_mode_histogram: BTreeMap<BinauralRenderMode, usize>,
    pub diagnostics: Vec<AdmDiagnostic>,
    pub fingerprint: u64,
}

impl AtmosAdmAuditReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "会话「{}」({} Hz，总时长 {} ns)：床声道 {}/{}，动态对象 {}/{}，轨迹 {} 条，告警 {} 条，指纹 {:016x}",
            self.session_name,
            self.sample_rate_hz,
            self.timeline_duration_ns,
            self.bus_report.bed_channels_used,
            self.bus_report.total_capacity,
            self.bus_report.active_objects,
            self.bus_report.dynamic_object_quota,
            self.trajectory_reports.len(),
            self.diagnostics
                .iter()
                .filter(|d| d.severity == DiagnosticSeverity::Warning)
                .count(),
            self.fingerprint
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtmosAdmSessionSpec {
    pub session_name: String,
    pub sample_rate_hz: u32,
    pub timeline_duration_ns: u64,
    pub bus_budget: AtmosBusBudget,
    pub trajectories: BTreeMap<u32, AdmObjectTrajectory>,
    pub binaural_config: BinauralDownmixConfig,
    pub policy: TrajectoryValidationPolicy,
}

impl AtmosAdmSessionSpec {
    pub fn new_standard_7_1_2(
        session_name: impl Into<String>,
        sample_rate_hz: u32,
        timeline_duration_ns: u64,
    ) -> Result<Self, AdmSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(AdmSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if timeline_duration_ns == 0 {
            return Err(AdmSpecError::InvalidTimelineDuration {
                duration_ns: timeline_duration_ns,
            });
        }
        Ok(Self {
            session_name: session_name.into(),
            sample_rate_hz,
            timeline_duration_ns,
            bus_budget: AtmosBusBudget::new_default_7_1_2()?,
            trajectories: BTreeMap::new(),
            binaural_config: BinauralDownmixConfig::default_7_1_2(),
            policy: TrajectoryValidationPolicy::strict_default(),
        })
    }

    pub fn register_object_with_trajectory(
        &mut self,
        object_id: u32,
        name: impl Into<String>,
        importance: u8,
        binaural_mode: BinauralRenderMode,
        screen_ref: bool,
        group_id: Option<u32>,
        blocks: Vec<AdmAudioBlockFormat>,
    ) -> Result<u16, AdmSpecError> {
        let trajectory = AdmObjectTrajectory::new(object_id, blocks);
        trajectory.validate(&self.policy)?;
        let slot = self.bus_budget.allocate_object(
            object_id,
            name,
            importance,
            binaural_mode,
            screen_ref,
            group_id,
        )?;
        self.binaural_config
            .set_object_mode(object_id, binaural_mode);
        self.trajectories.insert(object_id, trajectory);
        Ok(slot)
    }

    pub fn evaluate_scene_at(
        &self,
        time_ns: u64,
    ) -> Result<BTreeMap<u32, InterpolatedObjectState>, AdmSpecError> {
        let mut states = BTreeMap::new();
        for (&object_id, trajectory) in &self.trajectories {
            let state = trajectory.evaluate_at(time_ns, self.policy.mapping_mode)?;
            states.insert(object_id, state);
        }
        Ok(states)
    }

    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update_bytes(hash, self.session_name.as_bytes());
        hash = fnv1a_update_u64(hash, u64::from(self.sample_rate_hz));
        hash = fnv1a_update_u64(hash, self.timeline_duration_ns);
        for (&bed_id, bed) in self.bus_budget.beds() {
            hash = fnv1a_update_u64(hash, u64::from(bed_id));
            hash = fnv1a_update_u64(hash, bed.channels.len() as u64);
            for ch in &bed.channels {
                hash = fnv1a_update_u64(hash, u64::from(ch.bus_channel_slot));
                hash = fnv1a_update_bytes(hash, ch.binaural_mode.adm_tag().as_bytes());
                hash = fnv1a_update_f64(hash, ch.gain_db);
            }
        }
        for (&object_id, obj) in self.bus_budget.objects() {
            hash = fnv1a_update_u64(hash, u64::from(object_id));
            hash = fnv1a_update_u64(hash, u64::from(obj.bus_channel_slot));
            hash = fnv1a_update_u64(hash, u64::from(obj.importance));
            hash = fnv1a_update_bytes(hash, obj.binaural_mode.adm_tag().as_bytes());
        }
        for (&object_id, trajectory) in &self.trajectories {
            hash = fnv1a_update_u64(hash, u64::from(object_id));
            hash = fnv1a_update_u64(hash, trajectory.blocks.len() as u64);
            for block in &trajectory.blocks {
                hash = fnv1a_update_u64(hash, block.rtime_ns);
                hash = fnv1a_update_u64(hash, block.duration_ns);
                hash = fnv1a_update_f64(hash, block.cartesian.x);
                hash = fnv1a_update_f64(hash, block.cartesian.y);
                hash = fnv1a_update_f64(hash, block.cartesian.z);
            }
        }
        hash
    }

    pub fn audit(&self) -> Result<AtmosAdmAuditReport, AdmSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(AdmSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.timeline_duration_ns == 0 {
            return Err(AdmSpecError::InvalidTimelineDuration {
                duration_ns: self.timeline_duration_ns,
            });
        }
        self.bus_budget.validate()?;
        self.binaural_config.validate()?;

        let mut diagnostics = Vec::new();
        if self.sample_rate_hz != 48_000 && self.sample_rate_hz != 96_000 {
            diagnostics.push(AdmDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "ADM_NON_STANDARD_SAMPLE_RATE",
                message_zh: format!(
                    "采样率 {} Hz 非常规 Atmos 交付采样率（推荐使用 48000 Hz 或 96000 Hz）",
                    self.sample_rate_hz
                ),
            });
        }

        for &object_id in self.trajectories.keys() {
            if !self.bus_budget.objects().contains_key(&object_id) {
                return Err(AdmSpecError::OrphanTrajectoryObject { object_id });
            }
        }

        let mut trajectory_reports = BTreeMap::new();
        for (&object_id, obj) in self.bus_budget.objects() {
            let Some(trajectory) = self.trajectories.get(&object_id) else {
                return Err(AdmSpecError::MissingTrajectoryForObject { object_id });
            };
            if let Some(&cfg_mode) = self.binaural_config.object_modes.get(&object_id)
                && cfg_mode != obj.binaural_mode
            {
                return Err(AdmSpecError::BinauralModeMismatch {
                    object_id,
                    budget_mode: obj.binaural_mode,
                    config_mode: cfg_mode,
                });
            }
            let report = trajectory.validate(&self.policy)?;
            if report.speed_warning_count > 0 {
                diagnostics.push(AdmDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "ADM_OBJECT_HIGH_VELOCITY",
                    message_zh: format!(
                        "三维对象 {} 存在 {} 处高速移动段（峰值速率 {:.2} 单位/秒），可能引起空间相位拉链噪声",
                        object_id, report.speed_warning_count, report.max_cartesian_speed_per_sec
                    ),
                });
            }
            if report.end_time_ns > self.timeline_duration_ns {
                diagnostics.push(AdmDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "ADM_TRAJECTORY_EXCEEDS_TIMELINE",
                    message_zh: format!(
                        "三维对象 {} 轨迹结束时刻 {} ns 超出工程时间线总时长 {} ns",
                        object_id, report.end_time_ns, self.timeline_duration_ns
                    ),
                });
            }
            trajectory_reports.insert(object_id, report);
        }

        let bus_report = self.bus_budget.budget_report();
        if bus_report.utilization_ratio >= 0.90 {
            diagnostics.push(AdmDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: "ADM_BUS_HIGH_UTILIZATION",
                message_zh: format!(
                    "128 声道总线占用率已达 {:.1}%（剩余动态对象槽位 {}）",
                    bus_report.utilization_ratio * 100.0,
                    bus_report.remaining_object_slots
                ),
            });
        }

        Ok(AtmosAdmAuditReport {
            session_name: self.session_name.clone(),
            sample_rate_hz: self.sample_rate_hz,
            timeline_duration_ns: self.timeline_duration_ns,
            bus_report,
            trajectory_reports,
            binaural_mode_histogram: self.binaural_config.mode_histogram(),
            diagnostics,
            fingerprint: self.deterministic_fingerprint(),
        })
    }
}

#[cfg(test)]
mod tests;
