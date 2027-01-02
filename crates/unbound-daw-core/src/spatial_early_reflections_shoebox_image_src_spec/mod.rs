use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet};

const SPEED_OF_SOUND_MIN_MPS: f64 = 300.0;
const SPEED_OF_SOUND_DEFAULT_MPS: f64 = 343.0;
const SPEED_OF_SOUND_MAX_MPS: f64 = 380.0;
const ROOM_DIM_MIN_M: f64 = 1.0;
const ROOM_DIM_MAX_M: f64 = 100.0;
const SAMPLE_RATE_MIN_HZ: u32 = 8_000;
const SAMPLE_RATE_MAX_HZ: u32 = 384_000;
const WALL_ABSORPTION_MIN: f64 = 0.0;
const WALL_ABSORPTION_MAX: f64 = 0.999;
const AIR_ABSORPTION_MIN_DB_PER_M: f64 = 0.0;
const AIR_ABSORPTION_MAX_DB_PER_M: f64 = 1.0;
const MIN_DIRECT_DISTANCE_M: f64 = 0.05;
const MIN_WALL_CLEARANCE_M: f64 = 0.05;
const FIRST_ORDER_COUNT: usize = 6;
const SECOND_ORDER_COUNT: usize = 18;
const TOTAL_EARLY_COUNT: usize = 24;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;
const MIN_POSITIVE_GAIN: f64 = 1.0e-12;
const SABINE_METRIC_CONSTANT: f64 = 0.161;

pub fn default_speed_of_sound_mps() -> f64 {
    SPEED_OF_SOUND_DEFAULT_MPS
}

pub fn expected_tap_count(max_order: ReflectionOrder) -> usize {
    match max_order {
        ReflectionOrder::First => FIRST_ORDER_COUNT,
        ReflectionOrder::Second => TOTAL_EARLY_COUNT,
    }
}

pub fn second_order_only_tap_count() -> usize {
    SECOND_ORDER_COUNT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShoeboxWallId {
    WestXMin,
    EastXMax,
    SouthYMin,
    NorthYMax,
    FloorZMin,
    CeilingZMax,
}

impl ShoeboxWallId {
    pub fn all() -> [ShoeboxWallId; 6] {
        [
            Self::WestXMin,
            Self::EastXMax,
            Self::SouthYMin,
            Self::NorthYMax,
            Self::FloorZMin,
            Self::CeilingZMax,
        ]
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::WestXMin => "左侧墙体",
            Self::EastXMax => "右侧墙体",
            Self::SouthYMin => "后侧墙体",
            Self::NorthYMax => "前侧墙体",
            Self::FloorZMin => "地面",
            Self::CeilingZMax => "顶面",
        }
    }

    pub fn opposite(&self) -> Self {
        match self {
            Self::WestXMin => Self::EastXMax,
            Self::EastXMax => Self::WestXMin,
            Self::SouthYMin => Self::NorthYMax,
            Self::NorthYMax => Self::SouthYMin,
            Self::FloorZMin => Self::CeilingZMax,
            Self::CeilingZMax => Self::FloorZMin,
        }
    }

    pub fn axis_index(&self) -> usize {
        match self {
            Self::WestXMin | Self::EastXMax => 0,
            Self::SouthYMin | Self::NorthYMax => 1,
            Self::FloorZMin | Self::CeilingZMax => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReflectionOrder {
    First,
    Second,
}

impl ReflectionOrder {
    pub fn as_u8(&self) -> u8 {
        match self {
            Self::First => 1,
            Self::Second => 2,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::First => "一阶反射",
            Self::Second => "二阶反射",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3M {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3M {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: normalize_zero(x),
            y: normalize_zero(y),
            z: normalize_zero(z),
        }
    }

    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn distance_to(&self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallAbsorptionProfile {
    coefficients: BTreeMap<ShoeboxWallId, f64>,
}

impl WallAbsorptionProfile {
    pub fn uniform(alpha: f64) -> Result<Self, ShoeboxEarlyReflectionError> {
        validate_absorption(alpha)?;
        let mut coefficients = BTreeMap::new();
        for wall in ShoeboxWallId::all() {
            coefficients.insert(wall, normalize_zero(alpha));
        }
        Ok(Self { coefficients })
    }

    pub fn from_map(
        entries: BTreeMap<ShoeboxWallId, f64>,
    ) -> Result<Self, ShoeboxEarlyReflectionError> {
        let required: BTreeSet<ShoeboxWallId> = ShoeboxWallId::all().into_iter().collect();
        for wall in &required {
            let Some(&alpha) = entries.get(wall) else {
                return Err(ShoeboxEarlyReflectionError::MissingWallAbsorption { wall: *wall });
            };
            validate_absorption(alpha)?;
        }
        if entries.len() != required.len() {
            return Err(ShoeboxEarlyReflectionError::UnexpectedWallCount {
                actual: entries.len(),
            });
        }
        let mut normalized = BTreeMap::new();
        for (wall, alpha) in entries {
            normalized.insert(wall, normalize_zero(alpha));
        }
        Ok(Self {
            coefficients: normalized,
        })
    }

    pub fn studio_control_room() -> Self {
        let mut map = BTreeMap::new();
        map.insert(ShoeboxWallId::WestXMin, 0.35);
        map.insert(ShoeboxWallId::EastXMax, 0.35);
        map.insert(ShoeboxWallId::SouthYMin, 0.55);
        map.insert(ShoeboxWallId::NorthYMax, 0.45);
        map.insert(ShoeboxWallId::FloorZMin, 0.25);
        map.insert(ShoeboxWallId::CeilingZMax, 0.40);
        Self { coefficients: map }
    }

    pub fn live_chamber() -> Self {
        let mut map = BTreeMap::new();
        for wall in ShoeboxWallId::all() {
            map.insert(wall, 0.08);
        }
        Self { coefficients: map }
    }

    pub fn absorption_of(&self, wall: ShoeboxWallId) -> f64 {
        self.coefficients.get(&wall).copied().unwrap_or(0.0)
    }

    pub fn pressure_reflection_of(&self, wall: ShoeboxWallId) -> f64 {
        let alpha = self.absorption_of(wall);
        (1.0 - alpha).max(0.0).sqrt()
    }

    pub fn entries(&self) -> &BTreeMap<ShoeboxWallId, f64> {
        &self.coefficients
    }

    pub fn mean_absorption(&self) -> f64 {
        let mut sum = 0.0;
        for wall in ShoeboxWallId::all() {
            sum += self.absorption_of(wall);
        }
        sum / (ShoeboxWallId::all().len() as f64)
    }

    pub fn sabine_rt60_estimate_s(&self, dims: Vec3M) -> Result<f64, ShoeboxEarlyReflectionError> {
        validate_room_dimensions(dims)?;
        let volume = dims.x * dims.y * dims.z;
        let area_x = dims.y * dims.z;
        let area_y = dims.x * dims.z;
        let area_z = dims.x * dims.y;
        let total_absorption_area = area_x * self.absorption_of(ShoeboxWallId::WestXMin)
            + area_x * self.absorption_of(ShoeboxWallId::EastXMax)
            + area_y * self.absorption_of(ShoeboxWallId::SouthYMin)
            + area_y * self.absorption_of(ShoeboxWallId::NorthYMax)
            + area_z * self.absorption_of(ShoeboxWallId::FloorZMin)
            + area_z * self.absorption_of(ShoeboxWallId::CeilingZMax);
        if total_absorption_area <= MIN_POSITIVE_GAIN {
            return Err(ShoeboxEarlyReflectionError::ZeroRoomAbsorption);
        }
        Ok(SABINE_METRIC_CONSTANT * volume / total_absorption_area)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShoeboxRoomSpec {
    pub dimensions_m: Vec3M,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub air_absorption_db_per_m: f64,
    pub walls: WallAbsorptionProfile,
}

impl ShoeboxRoomSpec {
    pub fn validate(&self) -> Result<(), ShoeboxEarlyReflectionError> {
        validate_room_dimensions(self.dimensions_m)?;
        if !self.speed_of_sound_mps.is_finite()
            || self.speed_of_sound_mps < SPEED_OF_SOUND_MIN_MPS
            || self.speed_of_sound_mps > SPEED_OF_SOUND_MAX_MPS
        {
            return Err(ShoeboxEarlyReflectionError::InvalidSpeedOfSound {
                speed_mps: self.speed_of_sound_mps,
            });
        }
        if self.sample_rate_hz < SAMPLE_RATE_MIN_HZ || self.sample_rate_hz > SAMPLE_RATE_MAX_HZ {
            return Err(ShoeboxEarlyReflectionError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.air_absorption_db_per_m.is_finite()
            || self.air_absorption_db_per_m < AIR_ABSORPTION_MIN_DB_PER_M
            || self.air_absorption_db_per_m > AIR_ABSORPTION_MAX_DB_PER_M
        {
            return Err(ShoeboxEarlyReflectionError::InvalidAirAbsorption {
                db_per_m: self.air_absorption_db_per_m,
            });
        }
        for wall in ShoeboxWallId::all() {
            let Some(&alpha) = self.walls.coefficients.get(&wall) else {
                return Err(ShoeboxEarlyReflectionError::MissingWallAbsorption { wall });
            };
            validate_absorption(alpha)?;
        }
        Ok(())
    }

    pub fn volume_m3(&self) -> f64 {
        self.dimensions_m.x * self.dimensions_m.y * self.dimensions_m.z
    }

    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.dimensions_m.x * self.dimensions_m.y
            + self.dimensions_m.x * self.dimensions_m.z
            + self.dimensions_m.y * self.dimensions_m.z)
    }

    pub fn contains_with_clearance(&self, point: Vec3M, clearance_m: f64) -> bool {
        point.is_finite()
            && clearance_m.is_finite()
            && clearance_m >= 0.0
            && point.x >= clearance_m
            && point.x <= self.dimensions_m.x - clearance_m
            && point.y >= clearance_m
            && point.y <= self.dimensions_m.y - clearance_m
            && point.z >= clearance_m
            && point.z <= self.dimensions_m.z - clearance_m
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageSourceLatticeKey {
    pub ix: i8,
    pub iy: i8,
    pub iz: i8,
}

impl ImageSourceLatticeKey {
    pub fn order(&self) -> u8 {
        self.ix.unsigned_abs() + self.iy.unsigned_abs() + self.iz.unsigned_abs()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionTap {
    pub key: ImageSourceLatticeKey,
    pub order: ReflectionOrder,
    pub image_pos_m: Vec3M,
    pub distance_m: f64,
    pub direct_delta_distance_m: f64,
    pub delay_ms: f64,
    pub relative_delay_ms: f64,
    pub delay_samples: f64,
    pub delay_samples_rounded: u32,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub wall_hits: Vec<ShoeboxWallId>,
    pub pressure_reflection_gain: f64,
    pub air_attenuation_gain: f64,
    pub distance_attenuation_gain: f64,
    pub combined_gain: f64,
    pub combined_gain_db: f64,
    pub polarity_inverted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionReport {
    pub direct_distance_m: f64,
    pub direct_delay_ms: f64,
    pub direct_delay_samples: f64,
    pub taps: Vec<EarlyReflectionTap>,
    pub wall_hit_counts: BTreeMap<ShoeboxWallId, usize>,
    pub total_reflected_energy: f64,
    pub direct_to_early_ratio_db: f64,
    pub initial_time_delay_gap_ms: f64,
    pub sabine_rt60_estimate_s: Option<f64>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShoeboxEarlyReflectionError {
    InvalidRoomDimension { axis: &'static str, value_m: f64 },
    InvalidSpeedOfSound { speed_mps: f64 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidAirAbsorption { db_per_m: f64 },
    InvalidWallAbsorption { alpha: f64 },
    MissingWallAbsorption { wall: ShoeboxWallId },
    UnexpectedWallCount { actual: usize },
    ZeroRoomAbsorption,
    SourceOutOfBounds,
    ListenerOutOfBounds,
    SourceListenerTooClose { distance_m: f64 },
}

impl ShoeboxEarlyReflectionError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidRoomDimension { .. } => "房间尺寸非法，长宽高均须位于 1.0 至 100.0 米之间",
            Self::InvalidSpeedOfSound { .. } => "声速参数非法，须位于 300.0 至 380.0 米每秒之间",
            Self::InvalidSampleRate { .. } => "采样率非法，须位于 8000 至 384000 赫兹之间",
            Self::InvalidAirAbsorption { .. } => "空气吸收系数非法，须位于 0.0 至 1.0 分贝每米之间",
            Self::InvalidWallAbsorption { .. } => "墙面吸声系数非法，须位于 0.0 至 0.999 之间",
            Self::MissingWallAbsorption { .. } => "墙面吸声配置缺失，必须完整指定 6 个墙面",
            Self::UnexpectedWallCount { .. } => "墙面吸声配置数量异常，仅允许 6 个墙面",
            Self::ZeroRoomAbsorption => "房间总吸声面积为零，无法估算混响时间",
            Self::SourceOutOfBounds => "声源坐标超出房间安全边界或包含非法数值",
            Self::ListenerOutOfBounds => "听音点坐标超出房间安全边界或包含非法数值",
            Self::SourceListenerTooClose { .. } => "声源与听音点距离过近，必须不小于 0.05 米",
        }
    }
}

pub fn compute_early_reflections(
    room: &ShoeboxRoomSpec,
    source_m: Vec3M,
    listener_m: Vec3M,
    max_order: ReflectionOrder,
) -> Result<EarlyReflectionReport, ShoeboxEarlyReflectionError> {
    room.validate()?;
    if !room.contains_with_clearance(source_m, MIN_WALL_CLEARANCE_M) {
        return Err(ShoeboxEarlyReflectionError::SourceOutOfBounds);
    }
    if !room.contains_with_clearance(listener_m, MIN_WALL_CLEARANCE_M) {
        return Err(ShoeboxEarlyReflectionError::ListenerOutOfBounds);
    }
    let direct_distance_m = source_m.distance_to(listener_m);
    if !direct_distance_m.is_finite() || direct_distance_m < MIN_DIRECT_DISTANCE_M {
        return Err(ShoeboxEarlyReflectionError::SourceListenerTooClose {
            distance_m: direct_distance_m,
        });
    }

    let direct_delay_ms = direct_distance_m / room.speed_of_sound_mps * 1000.0;
    let direct_delay_samples =
        direct_distance_m / room.speed_of_sound_mps * (room.sample_rate_hz as f64);
    let max_idx = max_order.as_u8() as i8;

    let mut taps = Vec::with_capacity(expected_tap_count(max_order));
    let mut wall_hit_counts = BTreeMap::new();
    for wall in ShoeboxWallId::all() {
        wall_hit_counts.insert(wall, 0usize);
    }

    for ix in -max_idx..=max_idx {
        for iy in -max_idx..=max_idx {
            for iz in -max_idx..=max_idx {
                let key = ImageSourceLatticeKey { ix, iy, iz };
                let ord_u8 = key.order();
                if ord_u8 == 0 || ord_u8 > max_order.as_u8() {
                    continue;
                }
                let order = if ord_u8 == 1 {
                    ReflectionOrder::First
                } else {
                    ReflectionOrder::Second
                };

                let image_x = mirror_coord(source_m.x, room.dimensions_m.x, ix);
                let image_y = mirror_coord(source_m.y, room.dimensions_m.y, iy);
                let image_z = mirror_coord(source_m.z, room.dimensions_m.z, iz);
                let image_pos_m = Vec3M::new(image_x, image_y, image_z);

                let distance_m = image_pos_m.distance_to(listener_m);
                let direct_delta_distance_m = normalize_zero(distance_m - direct_distance_m);
                let delay_ms = distance_m / room.speed_of_sound_mps * 1000.0;
                let relative_delay_ms = normalize_zero(delay_ms - direct_delay_ms);
                let delay_samples =
                    distance_m / room.speed_of_sound_mps * (room.sample_rate_hz as f64);
                let delay_samples_rounded = delay_samples.round().max(0.0) as u32;

                let (azimuth_deg, elevation_deg) = compute_angles(listener_m, image_pos_m);

                let mut wall_hits = Vec::with_capacity(ord_u8 as usize);
                push_axis_hits(
                    ix,
                    ShoeboxWallId::WestXMin,
                    ShoeboxWallId::EastXMax,
                    &mut wall_hits,
                );
                push_axis_hits(
                    iy,
                    ShoeboxWallId::SouthYMin,
                    ShoeboxWallId::NorthYMax,
                    &mut wall_hits,
                );
                push_axis_hits(
                    iz,
                    ShoeboxWallId::FloorZMin,
                    ShoeboxWallId::CeilingZMax,
                    &mut wall_hits,
                );

                let mut pressure_reflection_gain = 1.0;
                for &wall in &wall_hits {
                    pressure_reflection_gain *= room.walls.pressure_reflection_of(wall);
                    if let Some(count) = wall_hit_counts.get_mut(&wall) {
                        *count += 1;
                    }
                }

                let air_attenuation_gain =
                    10.0_f64.powf(-(room.air_absorption_db_per_m * distance_m) / 20.0);
                let distance_attenuation_gain = (direct_distance_m / distance_m).clamp(0.0, 1.0);
                let combined_gain =
                    distance_attenuation_gain * pressure_reflection_gain * air_attenuation_gain;
                let combined_gain_db = 20.0 * combined_gain.max(MIN_POSITIVE_GAIN).log10();

                taps.push(EarlyReflectionTap {
                    key,
                    order,
                    image_pos_m,
                    distance_m,
                    direct_delta_distance_m,
                    delay_ms,
                    relative_delay_ms,
                    delay_samples,
                    delay_samples_rounded,
                    azimuth_deg,
                    elevation_deg,
                    wall_hits,
                    pressure_reflection_gain,
                    air_attenuation_gain,
                    distance_attenuation_gain,
                    combined_gain,
                    combined_gain_db,
                    polarity_inverted: ord_u8 % 2 == 1,
                });
            }
        }
    }

    taps.sort_by(|a, b| {
        a.relative_delay_ms
            .total_cmp(&b.relative_delay_ms)
            .then_with(|| a.key.cmp(&b.key))
    });

    let total_reflected_energy: f64 = taps.iter().map(|t| t.combined_gain * t.combined_gain).sum();
    let direct_to_early_ratio_db = if total_reflected_energy <= MIN_POSITIVE_GAIN {
        120.0
    } else {
        10.0 * (1.0 / total_reflected_energy).log10()
    };
    let initial_time_delay_gap_ms = taps.first().map(|t| t.relative_delay_ms).unwrap_or(0.0);
    let sabine_rt60_estimate_s = room.walls.sabine_rt60_estimate_s(room.dimensions_m).ok();
    let fingerprint_fnv1a64 =
        compute_report_fingerprint(room, source_m, listener_m, max_order, &taps);

    Ok(EarlyReflectionReport {
        direct_distance_m,
        direct_delay_ms,
        direct_delay_samples,
        taps,
        wall_hit_counts,
        total_reflected_energy,
        direct_to_early_ratio_db,
        initial_time_delay_gap_ms,
        sabine_rt60_estimate_s,
        fingerprint_fnv1a64,
    })
}

fn mirror_coord(source: f64, length: f64, index: i8) -> f64 {
    let idx = index as f64;
    if index % 2 == 0 {
        normalize_zero(idx * length + source)
    } else {
        normalize_zero((idx + 1.0) * length - source)
    }
}

fn push_axis_hits(
    index: i8,
    min_wall: ShoeboxWallId,
    max_wall: ShoeboxWallId,
    hits: &mut Vec<ShoeboxWallId>,
) {
    match index {
        -1 => hits.push(min_wall),
        1 => hits.push(max_wall),
        -2 => {
            hits.push(max_wall);
            hits.push(min_wall);
        }
        2 => {
            hits.push(min_wall);
            hits.push(max_wall);
        }
        _ => {}
    }
}

fn compute_angles(listener: Vec3M, target: Vec3M) -> (f64, f64) {
    let dx = target.x - listener.x;
    let dy = target.y - listener.y;
    let dz = target.z - listener.z;
    let horiz = (dx * dx + dy * dy).sqrt();
    let azimuth_deg = normalize_zero(dx.atan2(dy) * (180.0 / PI));
    let elevation_deg = normalize_zero(dz.atan2(horiz) * (180.0 / PI));
    (azimuth_deg, elevation_deg)
}

fn validate_room_dimensions(dims: Vec3M) -> Result<(), ShoeboxEarlyReflectionError> {
    let pairs = [("x", dims.x), ("y", dims.y), ("z", dims.z)];
    for (axis, value_m) in pairs {
        if !value_m.is_finite() || value_m < ROOM_DIM_MIN_M || value_m > ROOM_DIM_MAX_M {
            return Err(ShoeboxEarlyReflectionError::InvalidRoomDimension { axis, value_m });
        }
    }
    Ok(())
}

fn validate_absorption(alpha: f64) -> Result<(), ShoeboxEarlyReflectionError> {
    if !alpha.is_finite() || alpha < WALL_ABSORPTION_MIN || alpha > WALL_ABSORPTION_MAX {
        return Err(ShoeboxEarlyReflectionError::InvalidWallAbsorption { alpha });
    }
    Ok(())
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a_feed_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= byte as u64;
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_feed_f64(state: &mut u64, value: f64) {
    let bits = normalize_zero(value).to_bits();
    fnv1a_feed_bytes(state, &bits.to_le_bytes());
}

fn compute_report_fingerprint(
    room: &ShoeboxRoomSpec,
    source_m: Vec3M,
    listener_m: Vec3M,
    max_order: ReflectionOrder,
    taps: &[EarlyReflectionTap],
) -> u64 {
    let mut state = FNV1A_OFFSET_BASIS;
    fnv1a_feed_f64(&mut state, room.dimensions_m.x);
    fnv1a_feed_f64(&mut state, room.dimensions_m.y);
    fnv1a_feed_f64(&mut state, room.dimensions_m.z);
    fnv1a_feed_f64(&mut state, room.speed_of_sound_mps);
    fnv1a_feed_bytes(&mut state, &room.sample_rate_hz.to_le_bytes());
    fnv1a_feed_f64(&mut state, room.air_absorption_db_per_m);
    for wall in ShoeboxWallId::all() {
        fnv1a_feed_f64(&mut state, room.walls.absorption_of(wall));
    }
    fnv1a_feed_f64(&mut state, source_m.x);
    fnv1a_feed_f64(&mut state, source_m.y);
    fnv1a_feed_f64(&mut state, source_m.z);
    fnv1a_feed_f64(&mut state, listener_m.x);
    fnv1a_feed_f64(&mut state, listener_m.y);
    fnv1a_feed_f64(&mut state, listener_m.z);
    fnv1a_feed_bytes(&mut state, &[max_order.as_u8()]);
    for tap in taps {
        fnv1a_feed_bytes(
            &mut state,
            &[tap.key.ix as u8, tap.key.iy as u8, tap.key.iz as u8],
        );
        fnv1a_feed_f64(&mut state, tap.distance_m);
        fnv1a_feed_f64(&mut state, tap.combined_gain);
    }
    state
}

#[cfg(test)]
mod tests;
