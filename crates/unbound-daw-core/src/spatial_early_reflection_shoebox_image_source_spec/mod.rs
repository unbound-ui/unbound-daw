use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const MIN_ROOM_DIM_M: f64 = 0.5;
const MAX_ROOM_DIM_M: f64 = 200.0;
const MIN_WALL_CLEARANCE_M: f64 = 0.01;
const MIN_SOUND_SPEED_MPS: f64 = 200.0;
const MAX_SOUND_SPEED_MPS: f64 = 500.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_REFLECTION_ORDER: u8 = 12;
const MAX_IMAGE_SOURCE_COUNT: usize = 65_536;
const MIN_PAIR_DISTANCE_M: f64 = 1.0e-4;
const EPSILON: f64 = 1.0e-12;
const STANDARD_OCTAVE_BANDS_HZ: [f64; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];
const EXTENDED_OCTAVE_BANDS_HZ: [f64; 8] =
    [63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];
const DECAY_BIN_WIDTH_MS: f64 = 5.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ShoeboxSpecError {
    InvalidDimension {
        axis: &'static str,
        value_m: f64,
    },
    PositionOutOfBounds {
        role: &'static str,
        axis: &'static str,
        value_m: f64,
        limit_m: f64,
    },
    CoincidentSourceAndListener {
        distance_m: f64,
    },
    InvalidSpeedOfSound {
        speed_mps: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidOrder {
        order: u8,
        max_allowed: u8,
    },
    InvalidAbsorption {
        wall: &'static str,
        center_hz: f64,
        alpha: f64,
    },
    InvalidBandFrequency {
        center_hz: f64,
    },
    InvalidScattering {
        wall: &'static str,
        scattering: f64,
    },
    EmptyBands {
        wall: &'static str,
    },
    DuplicateBandFrequency {
        wall: &'static str,
        center_hz: f64,
    },
    MissingWallProfile {
        wall: &'static str,
    },
    MismatchedBandGrid {
        wall: &'static str,
    },
    InvalidBudget {
        reason: String,
    },
    InvalidWindow {
        start_ms: f64,
        end_ms: f64,
    },
    InvalidCoordinate {
        label: &'static str,
    },
    InvalidOrientation {
        reason: &'static str,
    },
    InvalidTemperature {
        temperature_c: f64,
    },
    InvalidHumidity {
        humidity_pct: f64,
    },
    InvalidPressure {
        pressure_kpa: f64,
    },
    InvalidGainDb {
        gain_db: f64,
    },
    InvalidDelayMs {
        delay_ms: f64,
    },
    InvalidDistanceM {
        distance_m: f64,
    },
    ImageCountOverflow {
        estimated: usize,
        limit: usize,
    },
    EmptyTapInput,
    InternalInvariant {
        detail: String,
    },
}

impl fmt::Display for ShoeboxSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDimension { axis, value_m } => {
                write!(
                    f,
                    "鞋盒房间尺寸无效：轴 {axis} 的长度 {value_m:.4} 米超出允许范围 [{MIN_ROOM_DIM_M}, {MAX_ROOM_DIM_M}]"
                )
            }
            Self::PositionOutOfBounds {
                role,
                axis,
                value_m,
                limit_m,
            } => {
                write!(
                    f,
                    "{role} 坐标越界：轴 {axis} 值为 {value_m:.4} 米，必须位于 ({MIN_WALL_CLEARANCE_M}, {:.4}) 内",
                    limit_m - MIN_WALL_CLEARANCE_M
                )
            }
            Self::CoincidentSourceAndListener { distance_m } => {
                write!(
                    f,
                    "声源与听者位置过于接近：距离 {distance_m:.6} 米小于最小阈值 {MIN_PAIR_DISTANCE_M} 米"
                )
            }
            Self::InvalidSpeedOfSound { speed_mps } => {
                write!(
                    f,
                    "声速参数无效：{speed_mps:.3} m/s 超出允许范围 [{MIN_SOUND_SPEED_MPS}, {MAX_SOUND_SPEED_MPS}]"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz:.1} Hz 超出允许范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]"
                )
            }
            Self::InvalidOrder { order, max_allowed } => {
                write!(f, "反射阶数无效：{order} 超过最大允许阶数 {max_allowed}")
            }
            Self::InvalidAbsorption {
                wall,
                center_hz,
                alpha,
            } => {
                write!(
                    f,
                    "墙面 {wall} 在频段 {center_hz:.1} Hz 的吸声系数无效：{alpha:.4}，必须位于 [0.0, 1.0]"
                )
            }
            Self::InvalidBandFrequency { center_hz } => {
                write!(
                    f,
                    "频段中心频率无效：{center_hz:.2} Hz 必须为有限正值且位于 [20, 24000]"
                )
            }
            Self::InvalidScattering { wall, scattering } => {
                write!(
                    f,
                    "墙面 {wall} 的散射系数无效：{scattering:.4}，必须位于 [0.0, 1.0]"
                )
            }
            Self::EmptyBands { wall } => {
                write!(f, "墙面 {wall} 未提供任何频段吸声数据")
            }
            Self::DuplicateBandFrequency { wall, center_hz } => {
                write!(f, "墙面 {wall} 存在重复的频段中心频率：{center_hz:.1} Hz")
            }
            Self::MissingWallProfile { wall } => {
                write!(f, "房间声学配置缺少墙面 {wall} 的材料数据")
            }
            Self::MismatchedBandGrid { wall } => {
                write!(f, "墙面 {wall} 的频段网格与其他墙面不一致")
            }
            Self::InvalidBudget { reason } => {
                write!(f, "抽头预算配置无效：{reason}")
            }
            Self::InvalidWindow { start_ms, end_ms } => {
                write!(f, "时间窗口无效：[{start_ms:.3}, {end_ms:.3}] 毫秒")
            }
            Self::InvalidCoordinate { label } => {
                write!(f, "三维坐标 {label} 包含非有限数值")
            }
            Self::InvalidOrientation { reason } => {
                write!(f, "听者朝向参数无效：{reason}")
            }
            Self::InvalidTemperature { temperature_c } => {
                write!(f, "环境温度无效：{temperature_c:.2} ℃，必须位于 [-40, 60]")
            }
            Self::InvalidHumidity { humidity_pct } => {
                write!(f, "相对湿度无效：{humidity_pct:.2}%，必须位于 [0, 100]")
            }
            Self::InvalidPressure { pressure_kpa } => {
                write!(f, "大气压无效：{pressure_kpa:.2} kPa，必须位于 [60, 120]")
            }
            Self::InvalidGainDb { gain_db } => {
                write!(f, "增益分贝阈值无效：{gain_db:.2} dB，必须为有限数值")
            }
            Self::InvalidDelayMs { delay_ms } => {
                write!(f, "延迟时间无效：{delay_ms:.3} 毫秒，必须为有限非负值")
            }
            Self::InvalidDistanceM { distance_m } => {
                write!(f, "距离阈值无效：{distance_m:.3} 米，必须为有限正值")
            }
            Self::ImageCountOverflow { estimated, limit } => {
                write!(f, "虚声源估计数量 {estimated} 超出安全上限 {limit}")
            }
            Self::EmptyTapInput => {
                write!(f, "反射抽头列表为空，无法执行裁剪或统计")
            }
            Self::InternalInvariant { detail } => {
                write!(f, "内部不变量检查失败：{detail}")
            }
        }
    }
}

impl std::error::Error for ShoeboxSpecError {}

pub type ShoeboxResult<T> = Result<T, ShoeboxSpecError>;

fn validate_finite(value: f64, label: &'static str) -> ShoeboxResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ShoeboxSpecError::InvalidCoordinate { label })
    }
}

pub fn db_from_linear_gain(gain: f64) -> f64 {
    if !gain.is_finite() || gain <= EPSILON {
        -120.0
    } else {
        20.0 * gain.log10()
    }
}

pub fn linear_gain_from_db(gain_db: f64) -> ShoeboxResult<f64> {
    if !gain_db.is_finite() {
        return Err(ShoeboxSpecError::InvalidGainDb { gain_db });
    }
    Ok(10.0_f64.powf(gain_db / 20.0))
}

pub fn delay_ms_from_distance(distance_m: f64, speed_mps: f64) -> ShoeboxResult<f64> {
    if !distance_m.is_finite() || distance_m < 0.0 {
        return Err(ShoeboxSpecError::InvalidDistanceM { distance_m });
    }
    if !speed_mps.is_finite() || !(MIN_SOUND_SPEED_MPS..=MAX_SOUND_SPEED_MPS).contains(&speed_mps) {
        return Err(ShoeboxSpecError::InvalidSpeedOfSound { speed_mps });
    }
    Ok((distance_m / speed_mps) * 1000.0)
}

pub fn distance_from_delay_ms(delay_ms: f64, speed_mps: f64) -> ShoeboxResult<f64> {
    if !delay_ms.is_finite() || delay_ms < 0.0 {
        return Err(ShoeboxSpecError::InvalidDelayMs { delay_ms });
    }
    if !speed_mps.is_finite() || !(MIN_SOUND_SPEED_MPS..=MAX_SOUND_SPEED_MPS).contains(&speed_mps) {
        return Err(ShoeboxSpecError::InvalidSpeedOfSound { speed_mps });
    }
    Ok((delay_ms / 1000.0) * speed_mps)
}

pub fn samples_from_delay_ms(delay_ms: f64, sample_rate_hz: f64) -> ShoeboxResult<f64> {
    if !delay_ms.is_finite() || delay_ms < 0.0 {
        return Err(ShoeboxSpecError::InvalidDelayMs { delay_ms });
    }
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(ShoeboxSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok((delay_ms / 1000.0) * sample_rate_hz)
}

pub fn estimate_image_source_count_for_order(max_order: u8) -> usize {
    let k = usize::from(max_order);
    let mut total = 0usize;
    let mut n = 0usize;
    while n <= k {
        total = total.saturating_add(exact_shell_count_for_order(n));
        n += 1;
    }
    total
}

fn exact_shell_count_for_order(order: usize) -> usize {
    if order == 0 { 1 } else { 4 * order * order + 2 }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn validate(self, label: &'static str) -> ShoeboxResult<Self> {
        validate_finite(self.x, label)?;
        validate_finite(self.y, label)?;
        validate_finite(self.z, label)?;
        Ok(self)
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).norm()
    }

    pub fn normalized(self) -> Option<Self> {
        let len = self.norm();
        if !len.is_finite() || len <= EPSILON {
            None
        } else {
            Some(self.scale(1.0 / len))
        }
    }

    pub fn almost_eq(self, other: Self, tol: f64) -> bool {
        (self.x - other.x).abs() <= tol
            && (self.y - other.y).abs() <= tol
            && (self.z - other.z).abs() <= tol
    }

    pub fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoomWall {
    NegX,
    PosX,
    NegY,
    PosY,
    NegZ,
    PosZ,
}

impl RoomWall {
    pub fn all() -> [RoomWall; 6] {
        [
            RoomWall::NegX,
            RoomWall::PosX,
            RoomWall::NegY,
            RoomWall::PosY,
            RoomWall::NegZ,
            RoomWall::PosZ,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            RoomWall::NegX => "neg_x",
            RoomWall::PosX => "pos_x",
            RoomWall::NegY => "neg_y",
            RoomWall::PosY => "pos_y",
            RoomWall::NegZ => "neg_z",
            RoomWall::PosZ => "pos_z",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            RoomWall::NegX => "左墙",
            RoomWall::PosX => "右墙",
            RoomWall::NegY => "后墙",
            RoomWall::PosY => "前墙",
            RoomWall::NegZ => "地面",
            RoomWall::PosZ => "顶面",
        }
    }

    pub fn inward_normal(self) -> Vec3 {
        match self {
            RoomWall::NegX => Vec3::new(1.0, 0.0, 0.0),
            RoomWall::PosX => Vec3::new(-1.0, 0.0, 0.0),
            RoomWall::NegY => Vec3::new(0.0, 1.0, 0.0),
            RoomWall::PosY => Vec3::new(0.0, -1.0, 0.0),
            RoomWall::NegZ => Vec3::new(0.0, 0.0, 1.0),
            RoomWall::PosZ => Vec3::new(0.0, 0.0, -1.0),
        }
    }

    pub fn opposite(self) -> RoomWall {
        match self {
            RoomWall::NegX => RoomWall::PosX,
            RoomWall::PosX => RoomWall::NegX,
            RoomWall::NegY => RoomWall::PosY,
            RoomWall::PosY => RoomWall::NegY,
            RoomWall::NegZ => RoomWall::PosZ,
            RoomWall::PosZ => RoomWall::NegZ,
        }
    }

    pub fn is_lateral(self) -> bool {
        matches!(self, RoomWall::NegX | RoomWall::PosX)
    }

    pub fn is_vertical(self) -> bool {
        matches!(self, RoomWall::NegZ | RoomWall::PosZ)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShoeboxRoom {
    pub width_m: f64,
    pub depth_m: f64,
    pub height_m: f64,
}

impl ShoeboxRoom {
    pub fn new(width_m: f64, depth_m: f64, height_m: f64) -> ShoeboxResult<Self> {
        let room = Self {
            width_m,
            depth_m,
            height_m,
        };
        room.validate()?;
        Ok(room)
    }

    pub fn validate(&self) -> ShoeboxResult<()> {
        if !self.width_m.is_finite() || !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&self.width_m) {
            return Err(ShoeboxSpecError::InvalidDimension {
                axis: "width_x",
                value_m: self.width_m,
            });
        }
        if !self.depth_m.is_finite() || !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&self.depth_m) {
            return Err(ShoeboxSpecError::InvalidDimension {
                axis: "depth_y",
                value_m: self.depth_m,
            });
        }
        if !self.height_m.is_finite() || !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&self.height_m)
        {
            return Err(ShoeboxSpecError::InvalidDimension {
                axis: "height_z",
                value_m: self.height_m,
            });
        }
        Ok(())
    }

    pub fn volume_m3(&self) -> f64 {
        self.width_m * self.depth_m * self.height_m
    }

    pub fn wall_area_m2(&self, wall: RoomWall) -> f64 {
        match wall {
            RoomWall::NegX | RoomWall::PosX => self.depth_m * self.height_m,
            RoomWall::NegY | RoomWall::PosY => self.width_m * self.height_m,
            RoomWall::NegZ | RoomWall::PosZ => self.width_m * self.depth_m,
        }
    }

    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.width_m * self.depth_m
            + self.width_m * self.height_m
            + self.depth_m * self.height_m)
    }

    pub fn mean_free_path_m(&self) -> f64 {
        let area = self.surface_area_m2();
        if area <= EPSILON {
            0.0
        } else {
            4.0 * self.volume_m3() / area
        }
    }

    pub fn center(&self) -> Vec3 {
        Vec3::new(self.width_m * 0.5, self.depth_m * 0.5, self.height_m * 0.5)
    }

    pub fn diagonal_m(&self) -> f64 {
        (self.width_m * self.width_m + self.depth_m * self.depth_m + self.height_m * self.height_m)
            .sqrt()
    }

    pub fn aspect_ratios(&self) -> [f64; 3] {
        let base = self.height_m.max(EPSILON);
        [
            self.height_m / base,
            self.width_m / base,
            self.depth_m / base,
        ]
    }

    pub fn is_acoustic_ratio_balanced(&self) -> bool {
        let mut dims = [self.width_m, self.depth_m, self.height_m];
        dims.sort_by(|a, b| a.total_cmp(b));
        let h = dims[0];
        let w = dims[1];
        let d = dims[2];
        if h <= EPSILON {
            return false;
        }
        let rw = w / h;
        let rd = d / h;
        (1.1..=2.2).contains(&rw) && (1.3..=3.2).contains(&rd) && (rd / rw) >= 1.05
    }

    pub fn axial_mode_hz(&self, nx: u32, ny: u32, nz: u32, speed_mps: f64) -> ShoeboxResult<f64> {
        self.validate()?;
        if !speed_mps.is_finite()
            || !(MIN_SOUND_SPEED_MPS..=MAX_SOUND_SPEED_MPS).contains(&speed_mps)
        {
            return Err(ShoeboxSpecError::InvalidSpeedOfSound { speed_mps });
        }
        let tx = f64::from(nx) / self.width_m;
        let ty = f64::from(ny) / self.depth_m;
        let tz = f64::from(nz) / self.height_m;
        Ok(0.5 * speed_mps * (tx * tx + ty * ty + tz * tz).sqrt())
    }

    pub fn schroeder_cutoff_hz(&self, rt60_s: f64) -> f64 {
        let vol = self.volume_m3().max(EPSILON);
        if !rt60_s.is_finite() || rt60_s <= EPSILON {
            0.0
        } else {
            2000.0 * (rt60_s / vol).sqrt()
        }
    }

    pub fn validate_position(&self, pos: Vec3, role: &'static str) -> ShoeboxResult<()> {
        pos.validate(role)?;
        if pos.x <= MIN_WALL_CLEARANCE_M || pos.x >= self.width_m - MIN_WALL_CLEARANCE_M {
            return Err(ShoeboxSpecError::PositionOutOfBounds {
                role,
                axis: "x",
                value_m: pos.x,
                limit_m: self.width_m,
            });
        }
        if pos.y <= MIN_WALL_CLEARANCE_M || pos.y >= self.depth_m - MIN_WALL_CLEARANCE_M {
            return Err(ShoeboxSpecError::PositionOutOfBounds {
                role,
                axis: "y",
                value_m: pos.y,
                limit_m: self.depth_m,
            });
        }
        if pos.z <= MIN_WALL_CLEARANCE_M || pos.z >= self.height_m - MIN_WALL_CLEARANCE_M {
            return Err(ShoeboxSpecError::PositionOutOfBounds {
                role,
                axis: "z",
                value_m: pos.z,
                limit_m: self.height_m,
            });
        }
        Ok(())
    }

    pub fn distance_to_nearest_wall(&self, pos: Vec3) -> f64 {
        let dx = pos.x.min(self.width_m - pos.x);
        let dy = pos.y.min(self.depth_m - pos.y);
        let dz = pos.z.min(self.height_m - pos.z);
        dx.min(dy).min(dz)
    }

    pub fn dimensions_array(&self) -> [f64; 3] {
        [self.width_m, self.depth_m, self.height_m]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AzimuthConvention {
    ClockwiseFromFront,
    CounterClockwiseFromFront,
    CounterClockwiseFromEast,
}

impl AzimuthConvention {
    pub fn code(self) -> &'static str {
        match self {
            AzimuthConvention::ClockwiseFromFront => "cw_front",
            AzimuthConvention::CounterClockwiseFromFront => "ccw_front",
            AzimuthConvention::CounterClockwiseFromEast => "ccw_east",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            AzimuthConvention::ClockwiseFromFront => "前方零度顺时针",
            AzimuthConvention::CounterClockwiseFromFront => "前方零度逆时针",
            AzimuthConvention::CounterClockwiseFromEast => "右侧零度逆时针",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListenerOrientation {
    pub forward: Vec3,
    pub up: Vec3,
}

impl ListenerOrientation {
    pub fn default_pos_y() -> Self {
        Self {
            forward: Vec3::new(0.0, 1.0, 0.0),
            up: Vec3::new(0.0, 0.0, 1.0),
        }
    }

    pub fn new(forward: Vec3, up: Vec3) -> ShoeboxResult<Self> {
        let orientation = Self { forward, up };
        orientation.validate()?;
        Ok(orientation)
    }

    pub fn validate(&self) -> ShoeboxResult<(Vec3, Vec3, Vec3)> {
        self.forward.validate("forward")?;
        self.up.validate("up")?;
        let f_unit = self
            .forward
            .normalized()
            .ok_or(ShoeboxSpecError::InvalidOrientation {
                reason: "前向向量长度接近零",
            })?;
        let right_raw = f_unit.cross(self.up);
        let r_unit = right_raw
            .normalized()
            .ok_or(ShoeboxSpecError::InvalidOrientation {
                reason: "前向向量与上向向量共线或上向向量为零",
            })?;
        let u_unit = r_unit.cross(f_unit);
        Ok((r_unit, f_unit, u_unit))
    }

    pub fn to_local_frame(&self, world_delta: Vec3) -> ShoeboxResult<Vec3> {
        let (right, forward, up) = self.validate()?;
        Ok(Vec3::new(
            world_delta.dot(right),
            world_delta.dot(forward),
            world_delta.dot(up),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalAngle {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
    pub convention: AzimuthConvention,
}

impl SphericalAngle {
    pub fn is_lateral(&self) -> bool {
        let rad = self.azimuth_deg.to_radians();
        let elev_rad = self.elevation_deg.to_radians();
        (rad.sin().abs() * elev_rad.cos()) >= 0.5
    }

    pub fn lateral_sin_squared(&self) -> f64 {
        let elev_cos = self.elevation_deg.to_radians().cos();
        let az_sin = self.azimuth_deg.to_radians().sin();
        let proj = az_sin * elev_cos;
        proj * proj
    }

    pub fn octant_index(&self) -> usize {
        let az = wrap_azimuth_0_360(self.azimuth_deg);
        let horiz_sector = ((az / 90.0).floor() as usize).min(3);
        let upper = if self.elevation_deg >= 0.0 { 4 } else { 0 };
        horiz_sector + upper
    }

    pub fn to_unit_direction(&self) -> Vec3 {
        let elev = self.elevation_deg.to_radians();
        let az = self.azimuth_deg.to_radians();
        let cos_e = elev.cos();
        let sin_e = elev.sin();
        match self.convention {
            AzimuthConvention::ClockwiseFromFront => {
                Vec3::new(az.sin() * cos_e, az.cos() * cos_e, sin_e)
            }
            AzimuthConvention::CounterClockwiseFromFront => {
                Vec3::new(-az.sin() * cos_e, az.cos() * cos_e, sin_e)
            }
            AzimuthConvention::CounterClockwiseFromEast => {
                Vec3::new(az.cos() * cos_e, az.sin() * cos_e, sin_e)
            }
        }
    }
}

pub fn wrap_azimuth_signed_180(deg: f64) -> f64 {
    let mut wrapped = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    wrapped
}

pub fn wrap_azimuth_0_360(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

pub fn compute_spherical_angle(
    listener: Vec3,
    target: Vec3,
    orientation: &ListenerOrientation,
    convention: AzimuthConvention,
) -> ShoeboxResult<SphericalAngle> {
    let delta = target.sub(listener);
    let distance_m = delta.norm();
    if !distance_m.is_finite() || distance_m <= MIN_PAIR_DISTANCE_M {
        return Err(ShoeboxSpecError::CoincidentSourceAndListener { distance_m });
    }
    let local = orientation.to_local_frame(delta)?;
    let horiz = (local.x * local.x + local.y * local.y).sqrt();
    let elevation_deg = local.z.atan2(horiz).to_degrees().clamp(-90.0, 90.0);
    let az_rad = match convention {
        AzimuthConvention::ClockwiseFromFront => local.x.atan2(local.y),
        AzimuthConvention::CounterClockwiseFromFront => (-local.x).atan2(local.y),
        AzimuthConvention::CounterClockwiseFromEast => local.y.atan2(local.x),
    };
    Ok(SphericalAngle {
        azimuth_deg: wrap_azimuth_signed_180(az_rad.to_degrees()),
        elevation_deg,
        distance_m,
        convention,
    })
}

pub fn angular_separation_deg(a: SphericalAngle, b: SphericalAngle) -> f64 {
    let va = a.to_unit_direction();
    let vb = b.to_unit_direction();
    va.dot(vb).clamp(-1.0, 1.0).acos().to_degrees()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirEnvironment {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
}

impl AirEnvironment {
    pub fn standard_studio() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: 101.325,
        }
    }

    pub fn new(
        temperature_c: f64,
        relative_humidity_pct: f64,
        pressure_kpa: f64,
    ) -> ShoeboxResult<Self> {
        let env = Self {
            temperature_c,
            relative_humidity_pct,
            pressure_kpa,
        };
        env.validate()?;
        Ok(env)
    }

    pub fn validate(&self) -> ShoeboxResult<()> {
        if !self.temperature_c.is_finite() || !(-40.0..=60.0).contains(&self.temperature_c) {
            return Err(ShoeboxSpecError::InvalidTemperature {
                temperature_c: self.temperature_c,
            });
        }
        if !self.relative_humidity_pct.is_finite()
            || !(0.0..=100.0).contains(&self.relative_humidity_pct)
        {
            return Err(ShoeboxSpecError::InvalidHumidity {
                humidity_pct: self.relative_humidity_pct,
            });
        }
        if !self.pressure_kpa.is_finite() || !(60.0..=120.0).contains(&self.pressure_kpa) {
            return Err(ShoeboxSpecError::InvalidPressure {
                pressure_kpa: self.pressure_kpa,
            });
        }
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> f64 {
        let base = 331.3 + 0.606 * self.temperature_c;
        let humidity_boost = 0.0124 * self.relative_humidity_pct;
        (base + humidity_boost).clamp(MIN_SOUND_SPEED_MPS, MAX_SOUND_SPEED_MPS)
    }

    pub fn air_density_kg_m3(&self) -> f64 {
        let temp_k = self.temperature_c + 273.15;
        let pressure_pa = self.pressure_kpa * 1000.0;
        pressure_pa / (287.05 * temp_k)
    }

    pub fn characteristic_impedance(&self) -> f64 {
        self.air_density_kg_m3() * self.speed_of_sound_mps()
    }

    pub fn absorption_db_per_m(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return 0.0;
        }
        let temp_k = self.temperature_c + 273.15;
        let t_ratio = temp_k / 293.15;
        let p_ratio = self.pressure_kpa / 101.325;
        let h_factor = (self.relative_humidity_pct / 50.0).clamp(0.15, 2.5);
        let f_khz = freq_hz / 1000.0;
        let classical = 1.6e-3 * f_khz * f_khz * t_ratio.sqrt() / p_ratio;
        let relaxation = (0.0127 * f_khz * f_khz) / (h_factor + 0.35 * f_khz * f_khz);
        (classical + relaxation).clamp(0.0, 1.5)
    }

    pub fn attenuation_gain(&self, distance_m: f64, freq_hz: f64) -> f64 {
        if !distance_m.is_finite() || distance_m <= 0.0 {
            return 1.0;
        }
        let loss_db = self.absorption_db_per_m(freq_hz) * distance_m;
        10.0_f64.powf(-loss_db / 20.0).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAbsorptionBand {
    pub center_hz: f64,
    pub alpha: f64,
}

impl WallAbsorptionBand {
    pub fn new(center_hz: f64, alpha: f64) -> ShoeboxResult<Self> {
        let band = Self { center_hz, alpha };
        band.validate("unspecified")?;
        Ok(band)
    }

    pub fn validate(&self, wall: &'static str) -> ShoeboxResult<()> {
        if !self.center_hz.is_finite() || !(20.0..=24_000.0).contains(&self.center_hz) {
            return Err(ShoeboxSpecError::InvalidBandFrequency {
                center_hz: self.center_hz,
            });
        }
        if !self.alpha.is_finite() || !(0.0..=1.0).contains(&self.alpha) {
            return Err(ShoeboxSpecError::InvalidAbsorption {
                wall,
                center_hz: self.center_hz,
                alpha: self.alpha,
            });
        }
        Ok(())
    }

    pub fn reflection_energy(self) -> f64 {
        (1.0 - self.alpha).clamp(0.0, 1.0)
    }

    pub fn reflection_amplitude(self) -> f64 {
        self.reflection_energy().sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WallMaterialPreset {
    Anechoic,
    HeavyCurtain,
    AcousticFoam,
    DiffuserWood,
    Drywall,
    Plaster,
    Glass,
    Concrete,
    CarpetFloor,
    HardwoodFloor,
}

impl WallMaterialPreset {
    pub fn all() -> [WallMaterialPreset; 10] {
        [
            Self::Anechoic,
            Self::HeavyCurtain,
            Self::AcousticFoam,
            Self::DiffuserWood,
            Self::Drywall,
            Self::Plaster,
            Self::Glass,
            Self::Concrete,
            Self::CarpetFloor,
            Self::HardwoodFloor,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Anechoic => "anechoic",
            Self::HeavyCurtain => "heavy_curtain",
            Self::AcousticFoam => "acoustic_foam",
            Self::DiffuserWood => "diffuser_wood",
            Self::Drywall => "drywall",
            Self::Plaster => "plaster",
            Self::Glass => "glass",
            Self::Concrete => "concrete",
            Self::CarpetFloor => "carpet_floor",
            Self::HardwoodFloor => "hardwood_floor",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Anechoic => "消声吸音",
            Self::HeavyCurtain => "厚绒吸音帘",
            Self::AcousticFoam => "聚氨酯吸音棉",
            Self::DiffuserWood => "木质扩散体",
            Self::Drywall => "轻钢龙骨石膏板",
            Self::Plaster => "灰泥抹面墙",
            Self::Glass => "双层隔声玻璃",
            Self::Concrete => "清水混凝土",
            Self::CarpetFloor => "重型地毯",
            Self::HardwoodFloor => "实木地板",
        }
    }

    pub fn standard_alphas(self) -> [f64; 6] {
        match self {
            Self::Anechoic => [0.95, 0.98, 0.99, 0.99, 0.99, 0.99],
            Self::HeavyCurtain => [0.14, 0.35, 0.55, 0.72, 0.70, 0.65],
            Self::AcousticFoam => [0.18, 0.42, 0.72, 0.85, 0.90, 0.92],
            Self::DiffuserWood => [0.16, 0.14, 0.12, 0.10, 0.08, 0.07],
            Self::Drywall => [0.29, 0.10, 0.05, 0.04, 0.07, 0.09],
            Self::Plaster => [0.02, 0.02, 0.03, 0.04, 0.05, 0.05],
            Self::Glass => [0.35, 0.25, 0.18, 0.12, 0.07, 0.04],
            Self::Concrete => [0.01, 0.01, 0.02, 0.02, 0.02, 0.03],
            Self::CarpetFloor => [0.08, 0.24, 0.57, 0.69, 0.71, 0.73],
            Self::HardwoodFloor => [0.15, 0.11, 0.10, 0.07, 0.06, 0.07],
        }
    }

    pub fn default_scattering(self) -> f64 {
        match self {
            Self::Anechoic => 0.10,
            Self::HeavyCurtain => 0.35,
            Self::AcousticFoam => 0.25,
            Self::DiffuserWood => 0.70,
            Self::Drywall => 0.10,
            Self::Plaster => 0.12,
            Self::Glass => 0.05,
            Self::Concrete => 0.10,
            Self::CarpetFloor => 0.20,
            Self::HardwoodFloor => 0.12,
        }
    }

    pub fn nrc_estimate(self) -> f64 {
        let a = self.standard_alphas();
        (a[1] + a[2] + a[3] + a[4]) / 4.0
    }

    pub fn default_bands(self) -> Vec<WallAbsorptionBand> {
        let alphas = self.standard_alphas();
        let mut bands = Vec::with_capacity(6);
        let mut i = 0usize;
        while i < 6 {
            bands.push(WallAbsorptionBand {
                center_hz: STANDARD_OCTAVE_BANDS_HZ[i],
                alpha: alphas[i],
            });
            i += 1;
        }
        bands
    }

    pub fn extended_bands(self) -> Vec<WallAbsorptionBand> {
        let std_alphas = self.standard_alphas();
        let ext_alphas = [
            (std_alphas[0] * 0.9).clamp(0.0, 1.0),
            std_alphas[0],
            std_alphas[1],
            std_alphas[2],
            std_alphas[3],
            std_alphas[4],
            std_alphas[5],
            (std_alphas[5] * 1.03).clamp(0.0, 1.0),
        ];
        let mut bands = Vec::with_capacity(8);
        let mut i = 0usize;
        while i < 8 {
            bands.push(WallAbsorptionBand {
                center_hz: EXTENDED_OCTAVE_BANDS_HZ[i],
                alpha: ext_alphas[i],
            });
            i += 1;
        }
        bands
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallSurfaceProfile {
    pub wall: RoomWall,
    pub material_label: String,
    pub bands: Vec<WallAbsorptionBand>,
    pub scattering: f64,
}

impl WallSurfaceProfile {
    pub fn new(
        wall: RoomWall,
        material_label: impl Into<String>,
        mut bands: Vec<WallAbsorptionBand>,
        scattering: f64,
    ) -> ShoeboxResult<Self> {
        bands.sort_by(|a, b| a.center_hz.total_cmp(&b.center_hz));
        let profile = Self {
            wall,
            material_label: material_label.into(),
            bands,
            scattering,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn from_preset(wall: RoomWall, preset: WallMaterialPreset) -> Self {
        Self {
            wall,
            material_label: preset.label_zh().to_string(),
            bands: preset.default_bands(),
            scattering: preset.default_scattering(),
        }
    }

    pub fn validate(&self) -> ShoeboxResult<()> {
        let wall_code = self.wall.code();
        if self.bands.is_empty() {
            return Err(ShoeboxSpecError::EmptyBands { wall: wall_code });
        }
        if !self.scattering.is_finite() || !(0.0..=1.0).contains(&self.scattering) {
            return Err(ShoeboxSpecError::InvalidScattering {
                wall: wall_code,
                scattering: self.scattering,
            });
        }
        let mut seen = BTreeSet::new();
        for band in &self.bands {
            band.validate(wall_code)?;
            let key = (band.center_hz * 100.0).round() as i64;
            if !seen.insert(key) {
                return Err(ShoeboxSpecError::DuplicateBandFrequency {
                    wall: wall_code,
                    center_hz: band.center_hz,
                });
            }
        }
        Ok(())
    }

    pub fn band_centers(&self) -> Vec<f64> {
        self.bands.iter().map(|b| b.center_hz).collect()
    }

    pub fn alpha_at_hz(&self, freq_hz: f64) -> f64 {
        if self.bands.is_empty() {
            return 0.0;
        }
        if self.bands.len() == 1 || freq_hz <= self.bands[0].center_hz {
            return self.bands[0].alpha;
        }
        let last = self.bands[self.bands.len() - 1];
        if freq_hz >= last.center_hz {
            return last.alpha;
        }
        let log_f = freq_hz.ln();
        let mut idx = 0usize;
        while idx + 1 < self.bands.len() {
            let lo = self.bands[idx];
            let hi = self.bands[idx + 1];
            if freq_hz >= lo.center_hz && freq_hz <= hi.center_hz {
                let t = (log_f - lo.center_hz.ln()) / (hi.center_hz.ln() - lo.center_hz.ln());
                return (lo.alpha + t * (hi.alpha - lo.alpha)).clamp(0.0, 1.0);
            }
            idx += 1;
        }
        last.alpha
    }

    pub fn reflection_gain_at_hz(&self, freq_hz: f64) -> f64 {
        let alpha = self.alpha_at_hz(freq_hz);
        let specular = (1.0 - self.scattering).clamp(0.0, 1.0);
        ((1.0 - alpha) * (0.25 + 0.75 * specular)).max(0.0).sqrt()
    }

    pub fn reflection_energy_at_hz(&self, freq_hz: f64) -> f64 {
        let g = self.reflection_gain_at_hz(freq_hz);
        g * g
    }

    pub fn average_absorption(&self) -> f64 {
        if self.bands.is_empty() {
            return 0.0;
        }
        let sum: f64 = self.bands.iter().map(|b| b.alpha).sum();
        sum / (self.bands.len() as f64)
    }

    pub fn apply_power(&self, bounce_count: u32, band_index: usize) -> f64 {
        if bounce_count == 0 || band_index >= self.bands.len() {
            return 1.0;
        }
        let base_gain = self.bands[band_index].reflection_amplitude();
        base_gain.powi(bounce_count as i32)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomAcousticProfile {
    pub walls: BTreeMap<RoomWall, WallSurfaceProfile>,
    pub air: AirEnvironment,
}

impl RoomAcousticProfile {
    pub fn uniform_preset(preset: WallMaterialPreset) -> Self {
        let mut walls = BTreeMap::new();
        for wall in RoomWall::all() {
            walls.insert(wall, WallSurfaceProfile::from_preset(wall, preset));
        }
        Self {
            walls,
            air: AirEnvironment::standard_studio(),
        }
    }

    pub fn typical_control_room() -> Self {
        let mut walls = BTreeMap::new();
        walls.insert(
            RoomWall::NegX,
            WallSurfaceProfile::from_preset(RoomWall::NegX, WallMaterialPreset::AcousticFoam),
        );
        walls.insert(
            RoomWall::PosX,
            WallSurfaceProfile::from_preset(RoomWall::PosX, WallMaterialPreset::AcousticFoam),
        );
        walls.insert(
            RoomWall::NegY,
            WallSurfaceProfile::from_preset(RoomWall::NegY, WallMaterialPreset::DiffuserWood),
        );
        walls.insert(
            RoomWall::PosY,
            WallSurfaceProfile::from_preset(RoomWall::PosY, WallMaterialPreset::HeavyCurtain),
        );
        walls.insert(
            RoomWall::NegZ,
            WallSurfaceProfile::from_preset(RoomWall::NegZ, WallMaterialPreset::CarpetFloor),
        );
        walls.insert(
            RoomWall::PosZ,
            WallSurfaceProfile::from_preset(RoomWall::PosZ, WallMaterialPreset::Drywall),
        );
        Self {
            walls,
            air: AirEnvironment::standard_studio(),
        }
    }

    pub fn concert_hall_shoebox() -> Self {
        let mut walls = BTreeMap::new();
        walls.insert(
            RoomWall::NegX,
            WallSurfaceProfile::from_preset(RoomWall::NegX, WallMaterialPreset::Plaster),
        );
        walls.insert(
            RoomWall::PosX,
            WallSurfaceProfile::from_preset(RoomWall::PosX, WallMaterialPreset::Plaster),
        );
        walls.insert(
            RoomWall::NegY,
            WallSurfaceProfile::from_preset(RoomWall::NegY, WallMaterialPreset::DiffuserWood),
        );
        walls.insert(
            RoomWall::PosY,
            WallSurfaceProfile::from_preset(RoomWall::PosY, WallMaterialPreset::DiffuserWood),
        );
        walls.insert(
            RoomWall::NegZ,
            WallSurfaceProfile::from_preset(RoomWall::NegZ, WallMaterialPreset::HardwoodFloor),
        );
        walls.insert(
            RoomWall::PosZ,
            WallSurfaceProfile::from_preset(RoomWall::PosZ, WallMaterialPreset::Plaster),
        );
        Self {
            walls,
            air: AirEnvironment::standard_studio(),
        }
    }

    pub fn set_wall_profile(&mut self, profile: WallSurfaceProfile) -> ShoeboxResult<()> {
        profile.validate()?;
        self.walls.insert(profile.wall, profile);
        Ok(())
    }

    pub fn wall_profile(&self, wall: RoomWall) -> ShoeboxResult<&WallSurfaceProfile> {
        self.walls
            .get(&wall)
            .ok_or(ShoeboxSpecError::MissingWallProfile { wall: wall.code() })
    }

    pub fn validate(&self) -> ShoeboxResult<()> {
        self.air.validate()?;
        let mut reference_grid: Option<Vec<i64>> = None;
        for wall in RoomWall::all() {
            let profile = self.wall_profile(wall)?;
            profile.validate()?;
            let grid: Vec<i64> = profile
                .bands
                .iter()
                .map(|b| (b.center_hz * 100.0).round() as i64)
                .collect();
            match &reference_grid {
                None => reference_grid = Some(grid),
                Some(ref_grid) => {
                    if &grid != ref_grid {
                        return Err(ShoeboxSpecError::MismatchedBandGrid { wall: wall.code() });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn common_band_centers(&self) -> ShoeboxResult<Vec<f64>> {
        self.validate()?;
        let first = self.wall_profile(RoomWall::NegX)?;
        Ok(first.band_centers())
    }

    pub fn equivalent_absorption_area_m2(
        &self,
        room: &ShoeboxRoom,
        band_index: usize,
    ) -> ShoeboxResult<f64> {
        self.validate()?;
        room.validate()?;
        let mut total = 0.0;
        for wall in RoomWall::all() {
            let profile = self.wall_profile(wall)?;
            if band_index < profile.bands.len() {
                total += room.wall_area_m2(wall) * profile.bands[band_index].alpha;
            }
        }
        Ok(total)
    }

    pub fn average_absorption_per_band(&self, room: &ShoeboxRoom) -> ShoeboxResult<Vec<f64>> {
        let centers = self.common_band_centers()?;
        let area = room.surface_area_m2().max(EPSILON);
        let mut result = Vec::with_capacity(centers.len());
        let mut i = 0usize;
        while i < centers.len() {
            let eq_area = self.equivalent_absorption_area_m2(room, i)?;
            result.push((eq_area / area).clamp(0.0, 1.0));
            i += 1;
        }
        Ok(result)
    }

    pub fn sabine_rt60_s(&self, room: &ShoeboxRoom, band_index: usize) -> ShoeboxResult<f64> {
        let eq_area = self.equivalent_absorption_area_m2(room, band_index)?;
        if eq_area <= EPSILON {
            return Ok(99.0);
        }
        Ok(0.161 * room.volume_m3() / eq_area)
    }

    pub fn eyring_rt60_s(&self, room: &ShoeboxRoom, band_index: usize) -> ShoeboxResult<f64> {
        self.validate()?;
        room.validate()?;
        let area = room.surface_area_m2().max(EPSILON);
        let avg_alpha =
            (self.equivalent_absorption_area_m2(room, band_index)? / area).clamp(0.0, 0.9999);
        if avg_alpha <= EPSILON {
            return Ok(99.0);
        }
        let denom = -area * (1.0 - avg_alpha).ln();
        if denom <= EPSILON {
            return Ok(99.0);
        }
        Ok(0.161 * room.volume_m3() / denom)
    }

    pub fn millington_settle_rt60_s(
        &self,
        room: &ShoeboxRoom,
        band_index: usize,
    ) -> ShoeboxResult<f64> {
        self.validate()?;
        room.validate()?;
        let mut denom = 0.0;
        for wall in RoomWall::all() {
            let profile = self.wall_profile(wall)?;
            if band_index < profile.bands.len() {
                let alpha = profile.bands[band_index].alpha.clamp(0.0, 0.9999);
                denom -= room.wall_area_m2(wall) * (1.0 - alpha).ln();
            }
        }
        if denom <= EPSILON {
            return Ok(99.0);
        }
        Ok(0.161 * room.volume_m3() / denom)
    }

    pub fn critical_distance_m(&self, room: &ShoeboxRoom, band_index: usize) -> ShoeboxResult<f64> {
        let eq_area = self.equivalent_absorption_area_m2(room, band_index)?;
        let area = room.surface_area_m2().max(EPSILON);
        let avg_alpha = (eq_area / area).clamp(0.0, 0.9999);
        let room_constant = eq_area / (1.0 - avg_alpha).max(EPSILON);
        Ok((room_constant / (16.0 * PI)).sqrt())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSourceIndex {
    pub m: i32,
    pub n: i32,
    pub l: i32,
    pub p: u8,
    pub q: u8,
    pub r: u8,
}

impl ImageSourceIndex {
    pub fn direct() -> Self {
        Self {
            m: 0,
            n: 0,
            l: 0,
            p: 0,
            q: 0,
            r: 0,
        }
    }

    pub fn is_direct(self) -> bool {
        self.m == 0 && self.n == 0 && self.l == 0 && self.p == 0 && self.q == 0 && self.r == 0
    }

    pub fn axis_bounces(cell: i32, parity: u8) -> (u32, u32) {
        if parity == 0 {
            let count = cell.unsigned_abs();
            (count, count)
        } else if cell == 0 {
            (1, 0)
        } else if cell > 0 {
            let c = cell as u32;
            (c - 1, c)
        } else {
            let c = cell.unsigned_abs();
            (c + 1, c)
        }
    }

    pub fn wall_bounces(self) -> WallBounceCounts {
        let (neg_x, pos_x) = Self::axis_bounces(self.m, self.p);
        let (neg_y, pos_y) = Self::axis_bounces(self.n, self.q);
        let (neg_z, pos_z) = Self::axis_bounces(self.l, self.r);
        WallBounceCounts {
            neg_x,
            pos_x,
            neg_y,
            pos_y,
            neg_z,
            pos_z,
        }
    }

    pub fn total_order(self) -> u32 {
        self.wall_bounces().total_order()
    }

    pub fn virtual_position(self, room: &ShoeboxRoom, source: Vec3) -> Vec3 {
        let x_sign = if self.p == 0 { 1.0 } else { -1.0 };
        let y_sign = if self.q == 0 { 1.0 } else { -1.0 };
        let z_sign = if self.r == 0 { 1.0 } else { -1.0 };
        Vec3::new(
            x_sign * source.x + 2.0 * f64::from(self.m) * room.width_m,
            y_sign * source.y + 2.0 * f64::from(self.n) * room.depth_m,
            z_sign * source.z + 2.0 * f64::from(self.l) * room.height_m,
        )
    }

    pub fn canonical_key(self) -> String {
        format!(
            "m{}_n{}_l{}_p{}_q{}_r{}",
            self.m, self.n, self.l, self.p, self.q, self.r
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WallBounceCounts {
    pub neg_x: u32,
    pub pos_x: u32,
    pub neg_y: u32,
    pub pos_y: u32,
    pub neg_z: u32,
    pub pos_z: u32,
}

impl WallBounceCounts {
    pub fn zero() -> Self {
        Self {
            neg_x: 0,
            pos_x: 0,
            neg_y: 0,
            pos_y: 0,
            neg_z: 0,
            pos_z: 0,
        }
    }

    pub fn get(self, wall: RoomWall) -> u32 {
        match wall {
            RoomWall::NegX => self.neg_x,
            RoomWall::PosX => self.pos_x,
            RoomWall::NegY => self.neg_y,
            RoomWall::PosY => self.pos_y,
            RoomWall::NegZ => self.neg_z,
            RoomWall::PosZ => self.pos_z,
        }
    }

    pub fn total_order(self) -> u32 {
        self.neg_x + self.pos_x + self.neg_y + self.pos_y + self.neg_z + self.pos_z
    }

    pub fn is_direct(self) -> bool {
        self.total_order() == 0
    }

    pub fn is_lateral_only(self) -> bool {
        self.total_order() > 0
            && (self.neg_x + self.pos_x) > 0
            && self.neg_y == 0
            && self.pos_y == 0
            && self.neg_z == 0
            && self.pos_z == 0
    }

    pub fn dominant_wall(self) -> Option<RoomWall> {
        let mut best: Option<(RoomWall, u32)> = None;
        for wall in RoomWall::all() {
            let count = self.get(wall);
            if count == 0 {
                continue;
            }
            match best {
                None => best = Some((wall, count)),
                Some((_, prev)) if count > prev => best = Some((wall, count)),
                _ => {}
            }
        }
        best.map(|(w, _)| w)
    }

    pub fn as_btree_map(self) -> BTreeMap<&'static str, u32> {
        let mut map = BTreeMap::new();
        for wall in RoomWall::all() {
            map.insert(wall.code(), self.get(wall));
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageSourceConfig {
    pub max_order: u8,
    pub max_delay_ms: f64,
    pub max_distance_m: Option<f64>,
    pub include_direct_path: bool,
    pub sample_rate_hz: f64,
    pub azimuth_convention: AzimuthConvention,
    pub speed_of_sound_override_mps: Option<f64>,
    pub min_gain_db: f64,
    pub air_absorption_enabled: bool,
    pub include_scattering_loss: bool,
}

impl ImageSourceConfig {
    pub fn default_studio() -> Self {
        Self {
            max_order: 3,
            max_delay_ms: 120.0,
            max_distance_m: None,
            include_direct_path: true,
            sample_rate_hz: 48_000.0,
            azimuth_convention: AzimuthConvention::ClockwiseFromFront,
            speed_of_sound_override_mps: None,
            min_gain_db: -60.0,
            air_absorption_enabled: true,
            include_scattering_loss: false,
        }
    }

    pub fn validate(&self) -> ShoeboxResult<()> {
        if self.max_order > MAX_REFLECTION_ORDER {
            return Err(ShoeboxSpecError::InvalidOrder {
                order: self.max_order,
                max_allowed: MAX_REFLECTION_ORDER,
            });
        }
        if !self.max_delay_ms.is_finite() || self.max_delay_ms <= 0.0 {
            return Err(ShoeboxSpecError::InvalidDelayMs {
                delay_ms: self.max_delay_ms,
            });
        }
        if let Some(dist) = self.max_distance_m {
            if !dist.is_finite() || dist <= 0.0 {
                return Err(ShoeboxSpecError::InvalidDistanceM { distance_m: dist });
            }
        }
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(ShoeboxSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if let Some(speed) = self.speed_of_sound_override_mps {
            if !speed.is_finite() || !(MIN_SOUND_SPEED_MPS..=MAX_SOUND_SPEED_MPS).contains(&speed) {
                return Err(ShoeboxSpecError::InvalidSpeedOfSound { speed_mps: speed });
            }
        }
        if !self.min_gain_db.is_finite() {
            return Err(ShoeboxSpecError::InvalidGainDb {
                gain_db: self.min_gain_db,
            });
        }
        Ok(())
    }

    pub fn effective_speed_of_sound(&self, air: &AirEnvironment) -> f64 {
        self.speed_of_sound_override_mps
            .unwrap_or_else(|| air.speed_of_sound_mps())
    }

    pub fn effective_max_distance_m(&self, speed_mps: f64) -> f64 {
        let from_delay = (self.max_delay_ms / 1000.0) * speed_mps;
        match self.max_distance_m {
            Some(limit) => from_delay.min(limit),
            None => from_delay,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionPathTap {
    pub id: String,
    pub index: ImageSourceIndex,
    pub virtual_position: Vec3,
    pub bounces: WallBounceCounts,
    pub order: u8,
    pub distance_m: f64,
    pub delay_ms: f64,
    pub delay_samples: f64,
    pub relative_delay_ms: f64,
    pub spherical: SphericalAngle,
    pub geometric_gain: f64,
    pub geometric_gain_db: f64,
    pub air_band_gains: Vec<f64>,
    pub wall_band_gains: Vec<f64>,
    pub total_band_gains: Vec<f64>,
    pub broadband_gain: f64,
    pub broadband_gain_db: f64,
    pub energy_score: f64,
    pub dominant_wall: Option<RoomWall>,
}

impl ReflectionPathTap {
    pub fn is_direct(&self) -> bool {
        self.order == 0
    }

    pub fn is_first_order(&self) -> bool {
        self.order == 1
    }

    pub fn is_lateral(&self) -> bool {
        !self.is_direct() && self.spherical.is_lateral()
    }

    pub fn attenuation_vs_direct_db(&self, direct_gain: f64) -> f64 {
        if direct_gain <= EPSILON {
            return 0.0;
        }
        db_from_linear_gain(self.broadband_gain / direct_gain)
    }

    pub fn stereo_equal_power_gains(&self) -> (f64, f64) {
        let dir = self.spherical.to_unit_direction();
        let pan = dir.x.clamp(-1.0, 1.0);
        let angle = (pan + 1.0) * 0.25 * PI;
        (angle.cos(), angle.sin())
    }

    pub fn foa_ambisonic_gains(&self) -> [f64; 4] {
        let dir = self.spherical.to_unit_direction();
        let w = 0.7071067811865476;
        [w, dir.y, -dir.x, dir.z]
    }
}

pub struct ShoeboxTracer;

impl ShoeboxTracer {
    pub fn enumerate_candidates(
        room: &ShoeboxRoom,
        source: Vec3,
        listener: Vec3,
        max_order: u8,
        max_distance_m: f64,
    ) -> ShoeboxResult<Vec<(ImageSourceIndex, Vec3, WallBounceCounts, f64)>> {
        room.validate()?;
        room.validate_position(source, "声源")?;
        room.validate_position(listener, "听者")?;
        if max_order > MAX_REFLECTION_ORDER {
            return Err(ShoeboxSpecError::InvalidOrder {
                order: max_order,
                max_allowed: MAX_REFLECTION_ORDER,
            });
        }
        if !max_distance_m.is_finite() || max_distance_m <= 0.0 {
            return Err(ShoeboxSpecError::InvalidDistanceM {
                distance_m: max_distance_m,
            });
        }

        let order_u32 = u32::from(max_order);
        let mx_bound = ((max_distance_m / (2.0 * room.width_m)).ceil() as i32 + 1)
            .min(i32::from(max_order) + 1);
        let my_bound = ((max_distance_m / (2.0 * room.depth_m)).ceil() as i32 + 1)
            .min(i32::from(max_order) + 1);
        let mz_bound = ((max_distance_m / (2.0 * room.height_m)).ceil() as i32 + 1)
            .min(i32::from(max_order) + 1);

        let mut results = Vec::new();
        for m in -mx_bound..=mx_bound {
            for p in 0u8..=1u8 {
                let (nx_b, px_b) = ImageSourceIndex::axis_bounces(m, p);
                let ox = nx_b + px_b;
                if ox > order_u32 {
                    continue;
                }
                for n in -my_bound..=my_bound {
                    for q in 0u8..=1u8 {
                        let (ny_b, py_b) = ImageSourceIndex::axis_bounces(n, q);
                        let oy = ny_b + py_b;
                        if ox + oy > order_u32 {
                            continue;
                        }
                        for l in -mz_bound..=mz_bound {
                            for r in 0u8..=1u8 {
                                let (nz_b, pz_b) = ImageSourceIndex::axis_bounces(l, r);
                                let oz = nz_b + pz_b;
                                let total_order = ox + oy + oz;
                                if total_order > order_u32 {
                                    continue;
                                }
                                let idx = ImageSourceIndex { m, n, l, p, q, r };
                                let vpos = idx.virtual_position(room, source);
                                let dist = vpos.distance_to(listener);
                                if dist > max_distance_m {
                                    continue;
                                }
                                if results.len() >= MAX_IMAGE_SOURCE_COUNT {
                                    return Err(ShoeboxSpecError::ImageCountOverflow {
                                        estimated: results.len() + 1,
                                        limit: MAX_IMAGE_SOURCE_COUNT,
                                    });
                                }
                                let bounces = WallBounceCounts {
                                    neg_x: nx_b,
                                    pos_x: px_b,
                                    neg_y: ny_b,
                                    pos_y: py_b,
                                    neg_z: nz_b,
                                    pos_z: pz_b,
                                };
                                results.push((idx, vpos, bounces, dist));
                            }
                        }
                    }
                }
            }
        }
        Ok(results)
    }

    pub fn trace(
        room: &ShoeboxRoom,
        profile: &RoomAcousticProfile,
        source: Vec3,
        listener: Vec3,
        orientation: &ListenerOrientation,
        config: &ImageSourceConfig,
    ) -> ShoeboxResult<TraceReport> {
        room.validate()?;
        profile.validate()?;
        orientation.validate()?;
        config.validate()?;
        room.validate_position(source, "声源")?;
        room.validate_position(listener, "听者")?;

        let direct_distance_m = source.distance_to(listener);
        if direct_distance_m <= MIN_PAIR_DISTANCE_M {
            return Err(ShoeboxSpecError::CoincidentSourceAndListener {
                distance_m: direct_distance_m,
            });
        }

        let speed_mps = config.effective_speed_of_sound(&profile.air);
        let direct_delay_ms = delay_ms_from_distance(direct_distance_m, speed_mps)?;
        let max_distance_m = config.effective_max_distance_m(speed_mps);
        let band_centers = profile.common_band_centers()?;
        let band_count = band_centers.len();
        let min_gain_linear = linear_gain_from_db(config.min_gain_db)?;

        let candidates =
            Self::enumerate_candidates(room, source, listener, config.max_order, max_distance_m)?;

        let mut taps = Vec::new();
        for (idx, vpos, bounces, distance_m) in candidates {
            let order_u32 = bounces.total_order();
            if order_u32 == 0 && !config.include_direct_path {
                continue;
            }
            if distance_m <= MIN_PAIR_DISTANCE_M {
                continue;
            }
            let delay_ms = delay_ms_from_distance(distance_m, speed_mps)?;
            let delay_samples = samples_from_delay_ms(delay_ms, config.sample_rate_hz)?;
            let relative_delay_ms = (delay_ms - direct_delay_ms).max(0.0);
            let spherical =
                compute_spherical_angle(listener, vpos, orientation, config.azimuth_convention)?;

            let geometric_gain = (1.0 / distance_m.max(MIN_PAIR_DISTANCE_M)).min(10.0);
            let geometric_gain_db = db_from_linear_gain(geometric_gain);

            let mut air_band_gains = Vec::with_capacity(band_count);
            let mut wall_band_gains = Vec::with_capacity(band_count);
            let mut total_band_gains = Vec::with_capacity(band_count);
            let mut energy_sum = 0.0;

            let mut b_idx = 0usize;
            while b_idx < band_count {
                let freq_hz = band_centers[b_idx];
                let air_gain = if config.air_absorption_enabled {
                    profile.air.attenuation_gain(distance_m, freq_hz)
                } else {
                    1.0
                };
                let mut wall_gain = 1.0;
                for wall in RoomWall::all() {
                    let count = bounces.get(wall);
                    if count == 0 {
                        continue;
                    }
                    let w_profile = profile.wall_profile(wall)?;
                    let single = if config.include_scattering_loss {
                        w_profile.reflection_gain_at_hz(freq_hz)
                    } else {
                        w_profile.bands[b_idx].reflection_amplitude()
                    };
                    wall_gain *= single.powi(count as i32);
                }
                let total_gain = geometric_gain * air_gain * wall_gain;
                air_band_gains.push(air_gain);
                wall_band_gains.push(wall_gain);
                total_band_gains.push(total_gain);
                energy_sum += total_gain * total_gain;
                b_idx += 1;
            }

            let broadband_gain = (energy_sum / (band_count as f64)).sqrt();
            if order_u32 > 0 && broadband_gain < min_gain_linear {
                continue;
            }
            let broadband_gain_db = db_from_linear_gain(broadband_gain);
            let energy_score = broadband_gain * broadband_gain;
            let dominant_wall = bounces.dominant_wall();

            taps.push(ReflectionPathTap {
                id: idx.canonical_key(),
                index: idx,
                virtual_position: vpos,
                bounces,
                order: order_u32 as u8,
                distance_m,
                delay_ms,
                delay_samples,
                relative_delay_ms,
                spherical,
                geometric_gain,
                geometric_gain_db,
                air_band_gains,
                wall_band_gains,
                total_band_gains,
                broadband_gain,
                broadband_gain_db,
                energy_score,
                dominant_wall,
            });
        }

        taps.sort_by(|a, b| {
            a.delay_ms
                .total_cmp(&b.delay_ms)
                .then_with(|| a.order.cmp(&b.order))
                .then_with(|| a.id.cmp(&b.id))
        });

        TraceReport::build(
            *room,
            source,
            listener,
            speed_mps,
            direct_distance_m,
            direct_delay_ms,
            band_centers,
            taps,
        )
    }

    pub fn trace_window(
        room: &ShoeboxRoom,
        profile: &RoomAcousticProfile,
        source: Vec3,
        listener: Vec3,
        orientation: &ListenerOrientation,
        config: &ImageSourceConfig,
        start_ms: f64,
        end_ms: f64,
    ) -> ShoeboxResult<Vec<ReflectionPathTap>> {
        if !start_ms.is_finite() || !end_ms.is_finite() || start_ms < 0.0 || end_ms < start_ms {
            return Err(ShoeboxSpecError::InvalidWindow { start_ms, end_ms });
        }
        let report = Self::trace(room, profile, source, listener, orientation, config)?;
        Ok(report
            .taps
            .into_iter()
            .filter(|t| t.delay_ms >= start_ms && t.delay_ms <= end_ms)
            .collect())
    }

    pub fn trace_first_order(
        room: &ShoeboxRoom,
        profile: &RoomAcousticProfile,
        source: Vec3,
        listener: Vec3,
        orientation: &ListenerOrientation,
        include_direct: bool,
    ) -> ShoeboxResult<TraceReport> {
        let mut config = ImageSourceConfig::default_studio();
        config.max_order = 1;
        config.include_direct_path = include_direct;
        config.max_delay_ms = 500.0;
        config.min_gain_db = -120.0;
        Self::trace(room, profile, source, listener, orientation, &config)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PruningPolicy {
    StrongestEnergy,
    EarliestDelay,
    OrderBalanced,
    PerOctantSpatial,
    HybridPerceptual,
}

impl PruningPolicy {
    pub fn code(self) -> &'static str {
        match self {
            Self::StrongestEnergy => "strongest_energy",
            Self::EarliestDelay => "earliest_delay",
            Self::OrderBalanced => "order_balanced",
            Self::PerOctantSpatial => "per_octant_spatial",
            Self::HybridPerceptual => "hybrid_perceptual",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StrongestEnergy => "能量最强优先",
            Self::EarliestDelay => "延迟最早优先",
            Self::OrderBalanced => "阶数均衡保留",
            Self::PerOctantSpatial => "八象限空间均衡",
            Self::HybridPerceptual => "混合感知加权",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapBudget {
    pub max_taps: usize,
    pub preserve_direct_path: bool,
    pub preserve_first_order: bool,
    pub min_delay_spacing_ms: f64,
    pub max_delay_ms: Option<f64>,
    pub min_gain_db: Option<f64>,
    pub policy: PruningPolicy,
    pub perceptual_early_bonus_ms: f64,
}

impl TapBudget {
    pub fn default_realtime() -> Self {
        Self {
            max_taps: 24,
            preserve_direct_path: true,
            preserve_first_order: true,
            min_delay_spacing_ms: 0.35,
            max_delay_ms: Some(100.0),
            min_gain_db: Some(-48.0),
            policy: PruningPolicy::HybridPerceptual,
            perceptual_early_bonus_ms: 25.0,
        }
    }

    pub fn high_quality() -> Self {
        Self {
            max_taps: 64,
            preserve_direct_path: true,
            preserve_first_order: true,
            min_delay_spacing_ms: 0.1,
            max_delay_ms: Some(160.0),
            min_gain_db: Some(-60.0),
            policy: PruningPolicy::StrongestEnergy,
            perceptual_early_bonus_ms: 30.0,
        }
    }

    pub fn mobile_low_cpu() -> Self {
        Self {
            max_taps: 12,
            preserve_direct_path: true,
            preserve_first_order: true,
            min_delay_spacing_ms: 0.8,
            max_delay_ms: Some(70.0),
            min_gain_db: Some(-40.0),
            policy: PruningPolicy::PerOctantSpatial,
            perceptual_early_bonus_ms: 20.0,
        }
    }

    pub fn validate(&self) -> ShoeboxResult<()> {
        if self.max_taps == 0 {
            return Err(ShoeboxSpecError::InvalidBudget {
                reason: "最大抽头数必须大于零".to_string(),
            });
        }
        if !self.min_delay_spacing_ms.is_finite() || self.min_delay_spacing_ms < 0.0 {
            return Err(ShoeboxSpecError::InvalidBudget {
                reason: "最小延迟间距必须为有限非负值".to_string(),
            });
        }
        if let Some(d) = self.max_delay_ms {
            if !d.is_finite() || d <= 0.0 {
                return Err(ShoeboxSpecError::InvalidBudget {
                    reason: "最大允许延迟必须为有限正值".to_string(),
                });
            }
        }
        if let Some(g) = self.min_gain_db {
            if !g.is_finite() {
                return Err(ShoeboxSpecError::InvalidBudget {
                    reason: "最小增益阈值必须为有限数值".to_string(),
                });
            }
        }
        if !self.perceptual_early_bonus_ms.is_finite() || self.perceptual_early_bonus_ms < 0.0 {
            return Err(ShoeboxSpecError::InvalidBudget {
                reason: "感知早期加权时间常数必须为有限非负值".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrunedTapSet {
    pub taps: Vec<ReflectionPathTap>,
    pub original_count: usize,
    pub pruned_count: usize,
    pub dropped_by_delay: usize,
    pub dropped_by_gain: usize,
    pub dropped_by_spacing: usize,
    pub dropped_by_budget: usize,
    pub energy_preserved_ratio: f64,
    pub energy_preserved_db: f64,
    pub policy_used: PruningPolicy,
    pub octant_coverage: BTreeMap<usize, usize>,
    pub order_histogram: BTreeMap<u8, usize>,
}

impl PrunedTapSet {
    pub fn is_delay_monotonic(&self) -> bool {
        let mut i = 1usize;
        while i < self.taps.len() {
            if self.taps[i].delay_ms + EPSILON < self.taps[i - 1].delay_ms {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn average_delay_ms(&self) -> f64 {
        if self.taps.is_empty() {
            return 0.0;
        }
        let sum: f64 = self.taps.iter().map(|t| t.delay_ms).sum();
        sum / (self.taps.len() as f64)
    }

    pub fn max_order_present(&self) -> u8 {
        self.taps.iter().map(|t| t.order).max().unwrap_or(0)
    }

    pub fn covered_octants(&self) -> usize {
        self.octant_coverage.len()
    }
}

fn perceptual_score(tap: &ReflectionPathTap, early_bonus_ms: f64) -> f64 {
    let time_weight = if early_bonus_ms <= EPSILON {
        1.0
    } else {
        1.0 + (-tap.relative_delay_ms / early_bonus_ms).exp()
    };
    let lateral_weight = if tap.is_lateral() { 1.18 } else { 1.0 };
    tap.energy_score * time_weight * lateral_weight
}

pub fn prune_taps(taps: &[ReflectionPathTap], budget: &TapBudget) -> ShoeboxResult<PrunedTapSet> {
    budget.validate()?;
    if taps.is_empty() {
        return Err(ShoeboxSpecError::EmptyTapInput);
    }

    let original_count = taps.len();
    let total_energy: f64 = taps.iter().map(|t| t.energy_score).sum();
    let min_gain_linear = match budget.min_gain_db {
        Some(db) => Some(linear_gain_from_db(db)?),
        None => None,
    };

    let mut dropped_by_delay = 0usize;
    let mut dropped_by_gain = 0usize;
    let mut filtered = Vec::with_capacity(original_count);

    for tap in taps {
        let is_protected = (budget.preserve_direct_path && tap.is_direct())
            || (budget.preserve_first_order && tap.is_first_order());
        if !is_protected {
            if let Some(max_d) = budget.max_delay_ms {
                if tap.delay_ms > max_d {
                    dropped_by_delay += 1;
                    continue;
                }
            }
            if let Some(min_g) = min_gain_linear {
                if tap.broadband_gain < min_g {
                    dropped_by_gain += 1;
                    continue;
                }
            }
        }
        filtered.push(tap.clone());
    }

    filtered.sort_by(|a, b| {
        a.delay_ms
            .total_cmp(&b.delay_ms)
            .then_with(|| b.energy_score.total_cmp(&a.energy_score))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut spaced: Vec<ReflectionPathTap> = Vec::with_capacity(filtered.len());
    let mut dropped_by_spacing = 0usize;
    if budget.min_delay_spacing_ms > 0.0 {
        for tap in filtered {
            let is_protected = (budget.preserve_direct_path && tap.is_direct())
                || (budget.preserve_first_order && tap.is_first_order());
            if let Some(last) = spaced.last_mut() {
                let gap = (tap.delay_ms - last.delay_ms).abs();
                if gap < budget.min_delay_spacing_ms && !is_protected {
                    let last_protected = (budget.preserve_direct_path && last.is_direct())
                        || (budget.preserve_first_order && last.is_first_order());
                    if !last_protected && tap.energy_score > last.energy_score {
                        *last = tap;
                    }
                    dropped_by_spacing += 1;
                    continue;
                }
            }
            spaced.push(tap);
        }
    } else {
        spaced = filtered;
    }

    let mut pinned = Vec::new();
    let mut pool = Vec::new();
    for tap in spaced {
        if budget.preserve_direct_path && tap.is_direct() {
            pinned.push(tap);
        } else if budget.preserve_first_order && tap.is_first_order() {
            pinned.push(tap);
        } else {
            pool.push(tap);
        }
    }

    pinned.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| b.energy_score.total_cmp(&a.energy_score))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut selected = Vec::with_capacity(budget.max_taps);
    let mut dropped_by_budget = 0usize;

    for tap in pinned {
        if selected.len() < budget.max_taps {
            selected.push(tap);
        } else {
            dropped_by_budget += 1;
        }
    }

    let remaining_slots = budget.max_taps.saturating_sub(selected.len());
    if remaining_slots > 0 && !pool.is_empty() {
        let mut chosen_from_pool = select_from_pool(&pool, remaining_slots, budget);
        dropped_by_budget += pool.len().saturating_sub(chosen_from_pool.len());
        selected.append(&mut chosen_from_pool);
    } else {
        dropped_by_budget += pool.len();
    }

    selected.sort_by(|a, b| {
        a.delay_ms
            .total_cmp(&b.delay_ms)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.id.cmp(&b.id))
    });

    let kept_energy: f64 = selected.iter().map(|t| t.energy_score).sum();
    let energy_preserved_ratio = if total_energy <= EPSILON {
        1.0
    } else {
        (kept_energy / total_energy).clamp(0.0, 1.0)
    };
    let energy_preserved_db = if energy_preserved_ratio <= EPSILON {
        -120.0
    } else {
        10.0 * energy_preserved_ratio.log10()
    };

    let mut octant_coverage = BTreeMap::new();
    let mut order_histogram = BTreeMap::new();
    for tap in &selected {
        *octant_coverage
            .entry(tap.spherical.octant_index())
            .or_insert(0) += 1;
        *order_histogram.entry(tap.order).or_insert(0) += 1;
    }

    let pruned_count = selected.len();
    Ok(PrunedTapSet {
        taps: selected,
        original_count,
        pruned_count,
        dropped_by_delay,
        dropped_by_gain,
        dropped_by_spacing,
        dropped_by_budget,
        energy_preserved_ratio,
        energy_preserved_db,
        policy_used: budget.policy,
        octant_coverage,
        order_histogram,
    })
}

fn select_from_pool(
    pool: &[ReflectionPathTap],
    slots: usize,
    budget: &TapBudget,
) -> Vec<ReflectionPathTap> {
    if pool.len() <= slots {
        return pool.to_vec();
    }
    match budget.policy {
        PruningPolicy::StrongestEnergy => {
            let mut ranked = pool.to_vec();
            ranked.sort_by(|a, b| {
                b.energy_score
                    .total_cmp(&a.energy_score)
                    .then_with(|| a.delay_ms.total_cmp(&b.delay_ms))
                    .then_with(|| a.id.cmp(&b.id))
            });
            ranked.truncate(slots);
            ranked
        }
        PruningPolicy::EarliestDelay => {
            let mut ranked = pool.to_vec();
            ranked.sort_by(|a, b| {
                a.delay_ms
                    .total_cmp(&b.delay_ms)
                    .then_with(|| b.energy_score.total_cmp(&a.energy_score))
                    .then_with(|| a.id.cmp(&b.id))
            });
            ranked.truncate(slots);
            ranked
        }
        PruningPolicy::HybridPerceptual => {
            let bonus = budget.perceptual_early_bonus_ms;
            let mut ranked = pool.to_vec();
            ranked.sort_by(|a, b| {
                perceptual_score(b, bonus)
                    .total_cmp(&perceptual_score(a, bonus))
                    .then_with(|| a.delay_ms.total_cmp(&b.delay_ms))
                    .then_with(|| a.id.cmp(&b.id))
            });
            ranked.truncate(slots);
            ranked
        }
        PruningPolicy::OrderBalanced => select_order_balanced(pool, slots),
        PruningPolicy::PerOctantSpatial => select_per_octant(pool, slots),
    }
}

fn select_order_balanced(pool: &[ReflectionPathTap], slots: usize) -> Vec<ReflectionPathTap> {
    let mut by_order: BTreeMap<u8, Vec<ReflectionPathTap>> = BTreeMap::new();
    for tap in pool {
        by_order.entry(tap.order).or_default().push(tap.clone());
    }
    for bucket in by_order.values_mut() {
        bucket.sort_by(|a, b| {
            b.energy_score
                .total_cmp(&a.energy_score)
                .then_with(|| a.delay_ms.total_cmp(&b.delay_ms))
        });
    }
    let mut chosen = Vec::with_capacity(slots);
    let mut cursor = 0usize;
    while chosen.len() < slots {
        let mut added_any = false;
        for bucket in by_order.values() {
            if chosen.len() >= slots {
                break;
            }
            if cursor < bucket.len() {
                chosen.push(bucket[cursor].clone());
                added_any = true;
            }
        }
        if !added_any {
            break;
        }
        cursor += 1;
    }
    chosen
}

fn select_per_octant(pool: &[ReflectionPathTap], slots: usize) -> Vec<ReflectionPathTap> {
    let mut by_octant: BTreeMap<usize, Vec<ReflectionPathTap>> = BTreeMap::new();
    for tap in pool {
        by_octant
            .entry(tap.spherical.octant_index())
            .or_default()
            .push(tap.clone());
    }
    for bucket in by_octant.values_mut() {
        bucket.sort_by(|a, b| {
            b.energy_score
                .total_cmp(&a.energy_score)
                .then_with(|| a.delay_ms.total_cmp(&b.delay_ms))
        });
    }
    let mut chosen = Vec::with_capacity(slots);
    let mut cursor = 0usize;
    while chosen.len() < slots {
        let mut added_any = false;
        for bucket in by_octant.values() {
            if chosen.len() >= slots {
                break;
            }
            if cursor < bucket.len() {
                chosen.push(bucket[cursor].clone());
                added_any = true;
            }
        }
        if !added_any {
            break;
        }
        cursor += 1;
    }
    chosen
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyDecayBin {
    pub start_ms: f64,
    pub end_ms: f64,
    pub energy: f64,
    pub cumulative_remaining_db: f64,
    pub tap_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraceReport {
    pub room: ShoeboxRoom,
    pub source: Vec3,
    pub listener: Vec3,
    pub speed_of_sound_mps: f64,
    pub direct_distance_m: f64,
    pub direct_delay_ms: f64,
    pub itdg_ms: Option<f64>,
    pub clarity_c50_proxy_db: f64,
    pub clarity_c80_proxy_db: f64,
    pub lateral_energy_fraction: f64,
    pub band_centers_hz: Vec<f64>,
    pub band_energies: Vec<f64>,
    pub total_energy: f64,
    pub order_counts: BTreeMap<u8, usize>,
    pub wall_hit_counts: BTreeMap<&'static str, u64>,
    pub decay_bins: Vec<EnergyDecayBin>,
    pub taps: Vec<ReflectionPathTap>,
}

impl TraceReport {
    fn build(
        room: ShoeboxRoom,
        source: Vec3,
        listener: Vec3,
        speed_of_sound_mps: f64,
        direct_distance_m: f64,
        direct_delay_ms: f64,
        band_centers_hz: Vec<f64>,
        taps: Vec<ReflectionPathTap>,
    ) -> ShoeboxResult<Self> {
        let mut order_counts = BTreeMap::new();
        let mut wall_hit_counts: BTreeMap<&'static str, u64> = BTreeMap::new();
        for wall in RoomWall::all() {
            wall_hit_counts.insert(wall.code(), 0);
        }

        let mut band_energies = vec![0.0; band_centers_hz.len()];
        let mut total_energy = 0.0;
        let mut early_50 = 0.0;
        let mut late_50 = 0.0;
        let mut early_80 = 0.0;
        let mut late_80 = 0.0;
        let mut lateral_early = 0.0;
        let mut total_early_80_refl = 0.0;
        let mut itdg_ms: Option<f64> = None;

        for tap in &taps {
            *order_counts.entry(tap.order).or_insert(0) += 1;
            for wall in RoomWall::all() {
                if let Some(entry) = wall_hit_counts.get_mut(wall.code()) {
                    *entry += u64::from(tap.bounces.get(wall));
                }
            }
            total_energy += tap.energy_score;
            let mut b = 0usize;
            while b < band_energies.len() && b < tap.total_band_gains.len() {
                let g = tap.total_band_gains[b];
                band_energies[b] += g * g;
                b += 1;
            }
            if tap.relative_delay_ms <= 50.0 {
                early_50 += tap.energy_score;
            } else {
                late_50 += tap.energy_score;
            }
            if tap.relative_delay_ms <= 80.0 {
                early_80 += tap.energy_score;
                if tap.order > 0 {
                    total_early_80_refl += tap.energy_score;
                    if tap.relative_delay_ms >= 5.0 {
                        lateral_early += tap.energy_score * tap.spherical.lateral_sin_squared();
                    }
                }
            } else {
                late_80 += tap.energy_score;
            }
            if tap.order > 0 && itdg_ms.is_none() {
                itdg_ms = Some(tap.relative_delay_ms);
            }
        }

        let clarity_c50_proxy_db = ratio_to_db(early_50, late_50);
        let clarity_c80_proxy_db = ratio_to_db(early_80, late_80);
        let lateral_energy_fraction = if total_early_80_refl <= EPSILON {
            0.0
        } else {
            (lateral_early / total_early_80_refl).clamp(0.0, 1.0)
        };
        let decay_bins = build_energy_decay_bins(&taps, direct_delay_ms, DECAY_BIN_WIDTH_MS);

        Ok(Self {
            room,
            source,
            listener,
            speed_of_sound_mps,
            direct_distance_m,
            direct_delay_ms,
            itdg_ms,
            clarity_c50_proxy_db,
            clarity_c80_proxy_db,
            lateral_energy_fraction,
            band_centers_hz,
            band_energies,
            total_energy,
            order_counts,
            wall_hit_counts,
            decay_bins,
            taps,
        })
    }

    pub fn prune(&self, budget: &TapBudget) -> ShoeboxResult<PrunedTapSet> {
        prune_taps(&self.taps, budget)
    }

    pub fn tap_count(&self) -> usize {
        self.taps.len()
    }

    pub fn direct_tap(&self) -> Option<&ReflectionPathTap> {
        self.taps.iter().find(|t| t.is_direct())
    }

    pub fn first_order_taps(&self) -> Vec<&ReflectionPathTap> {
        self.taps.iter().filter(|t| t.is_first_order()).collect()
    }

    pub fn reflection_delay_span_ms(&self) -> f64 {
        match (self.taps.first(), self.taps.last()) {
            (Some(first), Some(last)) => (last.delay_ms - first.delay_ms).max(0.0),
            _ => 0.0,
        }
    }

    pub fn echo_density_per_ms(&self, window_ms: f64) -> f64 {
        if window_ms <= EPSILON || self.taps.is_empty() {
            return 0.0;
        }
        let count = self
            .taps
            .iter()
            .filter(|t| t.relative_delay_ms <= window_ms)
            .count();
        (count as f64) / window_ms
    }

    pub fn band_energy_db_map(&self) -> BTreeMap<u32, f64> {
        let mut map = BTreeMap::new();
        let mut i = 0usize;
        while i < self.band_centers_hz.len() && i < self.band_energies.len() {
            let key = self.band_centers_hz[i].round() as u32;
            let db = if self.band_energies[i] <= EPSILON {
                -120.0
            } else {
                10.0 * self.band_energies[i].log10()
            };
            map.insert(key, db);
            i += 1;
        }
        map
    }

    pub fn to_spec_summary_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(
            "room_width_m".to_string(),
            format!("{:.3}", self.room.width_m),
        );
        map.insert(
            "room_depth_m".to_string(),
            format!("{:.3}", self.room.depth_m),
        );
        map.insert(
            "room_height_m".to_string(),
            format!("{:.3}", self.room.height_m),
        );
        map.insert(
            "volume_m3".to_string(),
            format!("{:.3}", self.room.volume_m3()),
        );
        map.insert(
            "speed_of_sound_mps".to_string(),
            format!("{:.3}", self.speed_of_sound_mps),
        );
        map.insert(
            "direct_distance_m".to_string(),
            format!("{:.4}", self.direct_distance_m),
        );
        map.insert(
            "direct_delay_ms".to_string(),
            format!("{:.4}", self.direct_delay_ms),
        );
        map.insert("tap_count".to_string(), self.taps.len().to_string());
        map.insert(
            "itdg_ms".to_string(),
            self.itdg_ms
                .map(|v| format!("{v:.4}"))
                .unwrap_or_else(|| "none".to_string()),
        );
        map.insert(
            "clarity_c50_proxy_db".to_string(),
            format!("{:.2}", self.clarity_c50_proxy_db),
        );
        map.insert(
            "clarity_c80_proxy_db".to_string(),
            format!("{:.2}", self.clarity_c80_proxy_db),
        );
        map.insert(
            "lateral_energy_fraction".to_string(),
            format!("{:.4}", self.lateral_energy_fraction),
        );
        map
    }
}

fn ratio_to_db(numerator: f64, denominator: f64) -> f64 {
    if numerator <= EPSILON {
        return -60.0;
    }
    if denominator <= EPSILON {
        return 60.0;
    }
    (10.0 * (numerator / denominator).log10()).clamp(-60.0, 60.0)
}

fn build_energy_decay_bins(
    taps: &[ReflectionPathTap],
    direct_delay_ms: f64,
    bin_width_ms: f64,
) -> Vec<EnergyDecayBin> {
    if taps.is_empty() || bin_width_ms <= EPSILON {
        return Vec::new();
    }
    let max_rel = taps
        .iter()
        .map(|t| (t.delay_ms - direct_delay_ms).max(0.0))
        .fold(0.0_f64, f64::max);
    let bin_count = ((max_rel / bin_width_ms).floor() as usize) + 1;
    let mut energies = vec![0.0; bin_count];
    let mut counts = vec![0usize; bin_count];

    for tap in taps {
        let rel = (tap.delay_ms - direct_delay_ms).max(0.0);
        let idx = ((rel / bin_width_ms).floor() as usize).min(bin_count - 1);
        energies[idx] += tap.energy_score;
        counts[idx] += 1;
    }

    let total_energy: f64 = energies.iter().sum();
    let mut remaining = total_energy;
    let mut bins = Vec::with_capacity(bin_count);
    let mut idx = 0usize;
    while idx < bin_count {
        let start_ms = (idx as f64) * bin_width_ms;
        let end_ms = start_ms + bin_width_ms;
        let db = if total_energy <= EPSILON || remaining <= EPSILON {
            -120.0
        } else {
            10.0 * (remaining / total_energy).log10()
        };
        bins.push(EnergyDecayBin {
            start_ms,
            end_ms,
            energy: energies[idx],
            cumulative_remaining_db: db,
            tap_count: counts[idx],
        });
        remaining = (remaining - energies[idx]).max(0.0);
        idx += 1;
    }
    bins
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShoeboxPreset {
    ControlRoomSmall,
    VocalBooth,
    MediumStudio,
    ScoringStage,
    SmallClub,
    ChamberHall,
}

impl ShoeboxPreset {
    pub fn all() -> [ShoeboxPreset; 6] {
        [
            Self::ControlRoomSmall,
            Self::VocalBooth,
            Self::MediumStudio,
            Self::ScoringStage,
            Self::SmallClub,
            Self::ChamberHall,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::ControlRoomSmall => "control_room_small",
            Self::VocalBooth => "vocal_booth",
            Self::MediumStudio => "medium_studio",
            Self::ScoringStage => "scoring_stage",
            Self::SmallClub => "small_club",
            Self::ChamberHall => "chamber_hall",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ControlRoomSmall => "小型控制室",
            Self::VocalBooth => "人声录音棚",
            Self::MediumStudio => "中型混音室",
            Self::ScoringStage => "配乐录音厅",
            Self::SmallClub => "小型演艺空间",
            Self::ChamberHall => "室内乐厅",
        }
    }

    pub fn build(self) -> (ShoeboxRoom, RoomAcousticProfile, Vec3, Vec3) {
        match self {
            Self::ControlRoomSmall => (
                ShoeboxRoom {
                    width_m: 4.8,
                    depth_m: 6.2,
                    height_m: 3.0,
                },
                RoomAcousticProfile::typical_control_room(),
                Vec3::new(1.5, 4.9, 1.3),
                Vec3::new(2.4, 2.3, 1.2),
            ),
            Self::VocalBooth => (
                ShoeboxRoom {
                    width_m: 2.2,
                    depth_m: 2.6,
                    height_m: 2.4,
                },
                RoomAcousticProfile::uniform_preset(WallMaterialPreset::AcousticFoam),
                Vec3::new(1.1, 1.8, 1.55),
                Vec3::new(1.1, 1.1, 1.55),
            ),
            Self::MediumStudio => (
                ShoeboxRoom {
                    width_m: 6.8,
                    depth_m: 8.5,
                    height_m: 3.8,
                },
                RoomAcousticProfile::typical_control_room(),
                Vec3::new(2.6, 6.2, 1.4),
                Vec3::new(3.4, 2.8, 1.2),
            ),
            Self::ScoringStage => (
                ShoeboxRoom {
                    width_m: 16.0,
                    depth_m: 22.0,
                    height_m: 9.5,
                },
                RoomAcousticProfile::concert_hall_shoebox(),
                Vec3::new(8.0, 16.5, 1.7),
                Vec3::new(8.0, 8.0, 2.2),
            ),
            Self::SmallClub => (
                ShoeboxRoom {
                    width_m: 10.0,
                    depth_m: 14.0,
                    height_m: 4.6,
                },
                RoomAcousticProfile::uniform_preset(WallMaterialPreset::Drywall),
                Vec3::new(5.0, 11.5, 1.8),
                Vec3::new(5.0, 5.5, 1.6),
            ),
            Self::ChamberHall => (
                ShoeboxRoom {
                    width_m: 14.0,
                    depth_m: 26.0,
                    height_m: 11.0,
                },
                RoomAcousticProfile::concert_hall_shoebox(),
                Vec3::new(7.0, 21.0, 1.6),
                Vec3::new(7.0, 9.0, 1.3),
            ),
        }
    }
}

#[cfg(test)]
mod tests;
