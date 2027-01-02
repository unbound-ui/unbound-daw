use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;
const EPS_DIR: f64 = 1.0e-12;
const MIN_GAIN_FLOOR_LINEAR: f64 = 1.0e-12;
const MAX_ROOM_AXIS_M: f64 = 200.0;
const MIN_ROOM_AXIS_M: f64 = 0.5;
const MAX_ORDER_LIMIT: u8 = 6;
const MAX_TAPS_LIMIT: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSourceTapError {
    InvalidRoomDimension { axis: &'static str },
    InvalidAbsorptionCoefficient { surface: &'static str },
    InvalidTemperature,
    InvalidSampleRate,
    InvalidReflectionOrder { order: u8 },
    InvalidMaxTaps,
    InvalidPosition { label: &'static str },
    PositionOutOfRoom { label: &'static str },
    InvalidAirAbsorption,
    InvalidMinDistance,
    InvalidMaxDelayMs,
    InvalidMinGainDb,
}

impl ImageSourceTapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidRoomDimension { axis } => {
                format!("房间{axis}轴尺寸非法，须为有限值且位于 0.5 至 200.0 米之间")
            }
            Self::InvalidAbsorptionCoefficient { surface } => {
                format!("墙面「{surface}」吸声系数非法，须为有限值且位于 0.0 至 1.0 之间")
            }
            Self::InvalidTemperature => {
                String::from("环境温度非法，须为有限值且位于 -40.0 至 60.0 摄氏度之间")
            }
            Self::InvalidSampleRate => {
                String::from("采样率非法，须为有限值且位于 8000 至 384000 Hz 之间")
            }
            Self::InvalidReflectionOrder { order } => {
                format!("反射阶数 {order} 非法，须位于 1 至 6 之间")
            }
            Self::InvalidMaxTaps => String::from("最大抽头数量非法，须位于 1 至 256 之间"),
            Self::InvalidPosition { label } => {
                format!("{label}坐标包含非法数值（NaN 或无穷大）")
            }
            Self::PositionOutOfRoom { label } => {
                format!("{label}坐标超出房间内部有效边界")
            }
            Self::InvalidAirAbsorption => {
                String::from("空气吸收衰减系数非法，须为有限值且位于 0.0 至 0.2 每米之间")
            }
            Self::InvalidMinDistance => {
                String::from("最小参考距离非法，须为有限值且位于 0.05 至 2.0 米之间")
            }
            Self::InvalidMaxDelayMs => {
                String::from("最大抽头延迟非法，须为有限值且位于 1.0 至 500.0 毫秒之间")
            }
            Self::InvalidMinGainDb => {
                String::from("最小抽头增益门限非法，须为有限值且位于 -120.0 至 0.0 dB 之间")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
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

    pub fn distance_to(&self, other: &Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn direction_to(&self, target: &Self) -> Self {
        let dx = target.x - self.x;
        let dy = target.y - self.y;
        let dz = target.z - self.z;
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len <= EPS_DIR || !len.is_finite() {
            return Self::new(0.0, 1.0, 0.0);
        }
        Self::new(dx / len, dy / len, dz / len)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoomSurface {
    LeftXNeg,
    RightXPos,
    BackYNeg,
    FrontYPos,
    FloorZNeg,
    CeilingZPos,
}

impl RoomSurface {
    pub fn all() -> [Self; 6] {
        [
            Self::LeftXNeg,
            Self::RightXPos,
            Self::BackYNeg,
            Self::FrontYPos,
            Self::FloorZNeg,
            Self::CeilingZPos,
        ]
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LeftXNeg => "左侧墙",
            Self::RightXPos => "右侧墙",
            Self::BackYNeg => "后侧墙",
            Self::FrontYPos => "前侧墙",
            Self::FloorZNeg => "地面",
            Self::CeilingZPos => "天花板",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensions {
    pub width_x_m: f64,
    pub depth_y_m: f64,
    pub height_z_m: f64,
}

impl RoomDimensions {
    pub fn new(width_x_m: f64, depth_y_m: f64, height_z_m: f64) -> Self {
        Self {
            width_x_m,
            depth_y_m,
            height_z_m,
        }
    }

    pub fn validate(&self) -> Result<(), ImageSourceTapError> {
        if !self.width_x_m.is_finite()
            || self.width_x_m < MIN_ROOM_AXIS_M
            || self.width_x_m > MAX_ROOM_AXIS_M
        {
            return Err(ImageSourceTapError::InvalidRoomDimension { axis: "X" });
        }
        if !self.depth_y_m.is_finite()
            || self.depth_y_m < MIN_ROOM_AXIS_M
            || self.depth_y_m > MAX_ROOM_AXIS_M
        {
            return Err(ImageSourceTapError::InvalidRoomDimension { axis: "Y" });
        }
        if !self.height_z_m.is_finite()
            || self.height_z_m < MIN_ROOM_AXIS_M
            || self.height_z_m > MAX_ROOM_AXIS_M
        {
            return Err(ImageSourceTapError::InvalidRoomDimension { axis: "Z" });
        }
        Ok(())
    }

    pub fn volume_m3(&self) -> f64 {
        self.width_x_m * self.depth_y_m * self.height_z_m
    }

    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.width_x_m * self.depth_y_m
            + self.width_x_m * self.height_z_m
            + self.depth_y_m * self.height_z_m)
    }

    pub fn surface_area(&self, surface: RoomSurface) -> f64 {
        match surface {
            RoomSurface::LeftXNeg | RoomSurface::RightXPos => self.depth_y_m * self.height_z_m,
            RoomSurface::BackYNeg | RoomSurface::FrontYPos => self.width_x_m * self.height_z_m,
            RoomSurface::FloorZNeg | RoomSurface::CeilingZPos => self.width_x_m * self.depth_y_m,
        }
    }

    pub fn contains_inside(&self, pos: Vec3) -> bool {
        pos.x > 0.0
            && pos.x < self.width_x_m
            && pos.y > 0.0
            && pos.y < self.depth_y_m
            && pos.z > 0.0
            && pos.z < self.height_z_m
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallAbsorptionCoeffs {
    values: BTreeMap<RoomSurface, f64>,
}

impl WallAbsorptionCoeffs {
    pub fn uniform(alpha: f64) -> Self {
        let mut values = BTreeMap::new();
        for surface in RoomSurface::all() {
            values.insert(surface, alpha);
        }
        Self { values }
    }

    pub fn from_surfaces(
        left: f64,
        right: f64,
        back: f64,
        front: f64,
        floor: f64,
        ceiling: f64,
    ) -> Self {
        let mut values = BTreeMap::new();
        values.insert(RoomSurface::LeftXNeg, left);
        values.insert(RoomSurface::RightXPos, right);
        values.insert(RoomSurface::BackYNeg, back);
        values.insert(RoomSurface::FrontYPos, front);
        values.insert(RoomSurface::FloorZNeg, floor);
        values.insert(RoomSurface::CeilingZPos, ceiling);
        Self { values }
    }

    pub fn studio_control_room() -> Self {
        Self::from_surfaces(0.32, 0.32, 0.45, 0.28, 0.18, 0.40)
    }

    pub fn living_room() -> Self {
        Self::from_surfaces(0.14, 0.14, 0.18, 0.12, 0.22, 0.10)
    }

    pub fn concert_hall() -> Self {
        Self::from_surfaces(0.08, 0.08, 0.12, 0.09, 0.16, 0.07)
    }

    pub fn set(&mut self, surface: RoomSurface, alpha: f64) {
        self.values.insert(surface, alpha);
    }

    pub fn get(&self, surface: RoomSurface) -> f64 {
        self.values.get(&surface).copied().unwrap_or(0.0)
    }

    pub fn reflection_amplitude(&self, surface: RoomSurface) -> f64 {
        let alpha = self.get(surface).clamp(0.0, 1.0);
        (1.0 - alpha).sqrt()
    }

    pub fn validate(&self) -> Result<(), ImageSourceTapError> {
        for surface in RoomSurface::all() {
            let Some(alpha) = self.values.get(&surface).copied() else {
                return Err(ImageSourceTapError::InvalidAbsorptionCoefficient {
                    surface: surface.label_zh(),
                });
            };
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return Err(ImageSourceTapError::InvalidAbsorptionCoefficient {
                    surface: surface.label_zh(),
                });
            }
        }
        Ok(())
    }

    pub fn as_map(&self) -> &BTreeMap<RoomSurface, f64> {
        &self.values
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceProfile {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceProfile {
    pub fn wet_scale(&self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.35,
            Self::Mid => 0.65,
            Self::Far => 1.0,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Near => "近场",
            Self::Mid => "中场",
            Self::Far => "远场",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageSourceConfig {
    pub room: RoomDimensions,
    pub absorption: WallAbsorptionCoeffs,
    pub max_order: u8,
    pub max_taps: usize,
    pub temperature_c: f64,
    pub air_absorption_per_m: f64,
    pub sample_rate_hz: f64,
    pub min_distance_m: f64,
    pub max_delay_ms: f64,
    pub min_gain_db: f64,
    pub include_direct_path: bool,
    pub binaural_profile: BinauralDistanceProfile,
}

impl ImageSourceConfig {
    pub fn studio_default() -> Self {
        Self {
            room: RoomDimensions::new(6.0, 7.5, 3.2),
            absorption: WallAbsorptionCoeffs::studio_control_room(),
            max_order: 2,
            max_taps: 64,
            temperature_c: 20.0,
            air_absorption_per_m: 0.002,
            sample_rate_hz: 48_000.0,
            min_distance_m: 0.25,
            max_delay_ms: 150.0,
            min_gain_db: -60.0,
            include_direct_path: false,
            binaural_profile: BinauralDistanceProfile::Mid,
        }
    }

    pub fn validate(&self) -> Result<(), ImageSourceTapError> {
        self.room.validate()?;
        self.absorption.validate()?;
        if self.max_order == 0 || self.max_order > MAX_ORDER_LIMIT {
            return Err(ImageSourceTapError::InvalidReflectionOrder {
                order: self.max_order,
            });
        }
        if self.max_taps == 0 || self.max_taps > MAX_TAPS_LIMIT {
            return Err(ImageSourceTapError::InvalidMaxTaps);
        }
        if !self.temperature_c.is_finite() || !(-40.0..=60.0).contains(&self.temperature_c) {
            return Err(ImageSourceTapError::InvalidTemperature);
        }
        if !self.air_absorption_per_m.is_finite()
            || !(0.0..=0.2).contains(&self.air_absorption_per_m)
        {
            return Err(ImageSourceTapError::InvalidAirAbsorption);
        }
        if !self.sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&self.sample_rate_hz)
        {
            return Err(ImageSourceTapError::InvalidSampleRate);
        }
        if !self.min_distance_m.is_finite() || !(0.05..=2.0).contains(&self.min_distance_m) {
            return Err(ImageSourceTapError::InvalidMinDistance);
        }
        if !self.max_delay_ms.is_finite() || !(1.0..=500.0).contains(&self.max_delay_ms) {
            return Err(ImageSourceTapError::InvalidMaxDelayMs);
        }
        if !self.min_gain_db.is_finite() || !(-120.0..=0.0).contains(&self.min_gain_db) {
            return Err(ImageSourceTapError::InvalidMinGainDb);
        }
        Ok(())
    }

    pub fn speed_of_sound_m_s(&self) -> f64 {
        331.3 + 0.606 * self.temperature_c
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionTap {
    pub order: u8,
    pub image_index: (i32, i32, i32),
    pub image_position: Vec3,
    pub distance_m: f64,
    pub delay_ms: f64,
    pub delay_samples: f64,
    pub gain_linear: f64,
    pub gain_db: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub unit_direction: Vec3,
    pub wall_bounces: BTreeMap<RoomSurface, u32>,
    pub primary_surface: Option<RoomSurface>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionPlan {
    pub speed_of_sound_m_s: f64,
    pub direct_distance_m: f64,
    pub direct_delay_ms: f64,
    pub rt60_sabine_s: f64,
    pub rt60_eyring_s: f64,
    pub taps: Vec<ReflectionTap>,
    pub order_counts: BTreeMap<u8, usize>,
    pub surface_hit_counts: BTreeMap<RoomSurface, usize>,
    pub unique_surfaces_hit: BTreeSet<RoomSurface>,
    pub total_energy: f64,
    pub early_decay_centroid_ms: f64,
    pub itdg_ms: f64,
    pub fingerprint_fnv1a64: u64,
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn axis_image_coordinate(source: f64, length: f64, index: i32) -> f64 {
    if index % 2 == 0 {
        (index as f64) * length + source
    } else {
        ((index + 1) as f64) * length - source
    }
}

fn axis_bounce_counts(index: i32) -> (u32, u32) {
    let abs_idx = index.unsigned_abs();
    if index % 2 == 0 {
        let half = abs_idx / 2;
        (half, half)
    } else if index > 0 {
        ((abs_idx - 1) / 2, (abs_idx + 1) / 2)
    } else {
        ((abs_idx + 1) / 2, (abs_idx - 1) / 2)
    }
}

fn direction_to_az_el_deg(dir: Vec3) -> (f64, f64) {
    let azimuth_deg = normalize_zero(dir.x.atan2(dir.y).to_degrees());
    let clamped_z = dir.z.clamp(-1.0, 1.0);
    let elevation_deg = normalize_zero(clamped_z.asin().to_degrees());
    (azimuth_deg, elevation_deg)
}

fn mean_absorption(room: &RoomDimensions, absorption: &WallAbsorptionCoeffs) -> (f64, f64) {
    let total_area = room.surface_area_m2();
    let mut equivalent_absorption = 0.0;
    for surface in RoomSurface::all() {
        equivalent_absorption += room.surface_area(surface) * absorption.get(surface);
    }
    let avg_alpha = (equivalent_absorption / total_area).clamp(0.0, 1.0);
    (equivalent_absorption, avg_alpha)
}

pub fn sabine_rt60_s(room: &RoomDimensions, absorption: &WallAbsorptionCoeffs) -> f64 {
    let (eq_abs, _) = mean_absorption(room, absorption);
    if eq_abs <= 1.0e-6 {
        return f64::INFINITY;
    }
    0.161 * room.volume_m3() / eq_abs
}

pub fn eyring_rt60_s(room: &RoomDimensions, absorption: &WallAbsorptionCoeffs) -> f64 {
    let (_, avg_alpha) = mean_absorption(room, absorption);
    let total_area = room.surface_area_m2();
    if avg_alpha <= 1.0e-6 {
        return f64::INFINITY;
    }
    if avg_alpha >= 0.999_999 {
        return 0.0;
    }
    let denom = -total_area * (1.0 - avg_alpha).ln();
    if denom <= 1.0e-9 {
        return f64::INFINITY;
    }
    0.161 * room.volume_m3() / denom
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_plan_fingerprint(taps: &[ReflectionTap], speed_of_sound: f64) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, &speed_of_sound.to_bits().to_le_bytes());
    fnv1a_update_bytes(&mut hash, &(taps.len() as u64).to_le_bytes());
    for tap in taps {
        fnv1a_update_bytes(&mut hash, &[tap.order]);
        fnv1a_update_bytes(&mut hash, &tap.image_index.0.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &tap.image_index.1.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &tap.image_index.2.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &tap.delay_ms.to_bits().to_le_bytes());
        fnv1a_update_bytes(&mut hash, &tap.gain_linear.to_bits().to_le_bytes());
        fnv1a_update_bytes(&mut hash, &tap.azimuth_deg.to_bits().to_le_bytes());
        fnv1a_update_bytes(&mut hash, &tap.elevation_deg.to_bits().to_le_bytes());
    }
    hash
}

fn dominant_surface(bounces: &BTreeMap<RoomSurface, u32>) -> Option<RoomSurface> {
    let mut best: Option<(RoomSurface, u32)> = None;
    for (&surface, &count) in bounces {
        if count == 0 {
            continue;
        }
        match best {
            None => best = Some((surface, count)),
            Some((_, best_count)) if count > best_count => best = Some((surface, count)),
            _ => {}
        }
    }
    best.map(|(surface, _)| surface)
}

pub fn solve_early_reflections(
    config: &ImageSourceConfig,
    source: Vec3,
    listener: Vec3,
) -> Result<EarlyReflectionPlan, ImageSourceTapError> {
    config.validate()?;
    if !source.is_finite() {
        return Err(ImageSourceTapError::InvalidPosition { label: "声源" });
    }
    if !listener.is_finite() {
        return Err(ImageSourceTapError::InvalidPosition { label: "听者" });
    }
    if !config.room.contains_inside(source) {
        return Err(ImageSourceTapError::PositionOutOfRoom { label: "声源" });
    }
    if !config.room.contains_inside(listener) {
        return Err(ImageSourceTapError::PositionOutOfRoom { label: "听者" });
    }

    let speed_of_sound_m_s = config.speed_of_sound_m_s();
    let direct_distance_m = source.distance_to(&listener).max(config.min_distance_m);
    let direct_delay_ms = direct_distance_m / speed_of_sound_m_s * 1_000.0;
    let wet_scale = config.binaural_profile.wet_scale();
    let max_order_i32 = i32::from(config.max_order);
    let min_gain_linear = 10.0_f64.powf(config.min_gain_db / 20.0);

    let mut taps = Vec::new();
    for mx in -max_order_i32..=max_order_i32 {
        let abs_mx = mx.unsigned_abs();
        let rem_y = max_order_i32 - abs_mx as i32;
        for my in -rem_y..=rem_y {
            let abs_my = my.unsigned_abs();
            let rem_z = rem_y - abs_my as i32;
            for mz in -rem_z..=rem_z {
                let order_u32 = abs_mx + abs_my + mz.unsigned_abs();
                if order_u32 == 0 && !config.include_direct_path {
                    continue;
                }
                let order = order_u32 as u8;
                let image_position = Vec3::new(
                    axis_image_coordinate(source.x, config.room.width_x_m, mx),
                    axis_image_coordinate(source.y, config.room.depth_y_m, my),
                    axis_image_coordinate(source.z, config.room.height_z_m, mz),
                );
                let raw_distance = image_position.distance_to(&listener);
                let distance_m = raw_distance.max(config.min_distance_m);
                let delay_ms = distance_m / speed_of_sound_m_s * 1_000.0;
                if delay_ms > config.max_delay_ms {
                    continue;
                }

                let (bx_neg, bx_pos) = axis_bounce_counts(mx);
                let (by_neg, by_pos) = axis_bounce_counts(my);
                let (bz_neg, bz_pos) = axis_bounce_counts(mz);

                let mut wall_bounces = BTreeMap::new();
                let mut reflection_gain = 1.0;
                for (surface, count) in [
                    (RoomSurface::LeftXNeg, bx_neg),
                    (RoomSurface::RightXPos, bx_pos),
                    (RoomSurface::BackYNeg, by_neg),
                    (RoomSurface::FrontYPos, by_pos),
                    (RoomSurface::FloorZNeg, bz_neg),
                    (RoomSurface::CeilingZPos, bz_pos),
                ] {
                    if count > 0 {
                        wall_bounces.insert(surface, count);
                        let r = config.absorption.reflection_amplitude(surface);
                        reflection_gain *= r.powi(count as i32);
                    }
                }

                let distance_atten = direct_distance_m / distance_m;
                let air_atten = (-config.air_absorption_per_m * distance_m).exp();
                let profile_scale = if order == 0 { 1.0 } else { wet_scale };
                let gain_linear =
                    normalize_zero(distance_atten * reflection_gain * air_atten * profile_scale);
                if order > 0 && gain_linear < min_gain_linear {
                    continue;
                }

                let gain_db = if gain_linear <= MIN_GAIN_FLOOR_LINEAR {
                    -240.0
                } else {
                    normalize_zero(20.0 * gain_linear.log10())
                };
                let delay_samples = normalize_zero(delay_ms * config.sample_rate_hz / 1_000.0);
                let unit_direction = listener.direction_to(&image_position);
                let (azimuth_deg, elevation_deg) = direction_to_az_el_deg(unit_direction);
                let primary_surface = dominant_surface(&wall_bounces);

                taps.push(ReflectionTap {
                    order,
                    image_index: (mx, my, mz),
                    image_position,
                    distance_m,
                    delay_ms,
                    delay_samples,
                    gain_linear,
                    gain_db,
                    azimuth_deg,
                    elevation_deg,
                    unit_direction,
                    wall_bounces,
                    primary_surface,
                });
            }
        }
    }

    taps.sort_by(|a, b| {
        a.delay_ms
            .total_cmp(&b.delay_ms)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.image_index.cmp(&b.image_index))
    });
    if taps.len() > config.max_taps {
        taps.truncate(config.max_taps);
    }

    let mut order_counts = BTreeMap::new();
    let mut surface_hit_counts = BTreeMap::new();
    let mut unique_surfaces_hit = BTreeSet::new();
    let mut total_energy = 0.0;
    let mut weighted_time_sum = 0.0;
    let mut first_reflection_delay_ms: Option<f64> = None;

    for tap in &taps {
        *order_counts.entry(tap.order).or_insert(0) += 1;
        for (&surface, &count) in &tap.wall_bounces {
            if count > 0 {
                *surface_hit_counts.entry(surface).or_insert(0) += count as usize;
                unique_surfaces_hit.insert(surface);
            }
        }
        let energy = tap.gain_linear * tap.gain_linear;
        total_energy += energy;
        weighted_time_sum += energy * tap.delay_ms;
        if tap.order > 0 && first_reflection_delay_ms.is_none() {
            first_reflection_delay_ms = Some(tap.delay_ms);
        }
    }

    let early_decay_centroid_ms = if total_energy > 0.0 {
        normalize_zero(weighted_time_sum / total_energy)
    } else {
        0.0
    };
    let itdg_ms = first_reflection_delay_ms
        .map(|first_ms| normalize_zero((first_ms - direct_delay_ms).max(0.0)))
        .unwrap_or(0.0);
    let rt60_sabine_s = sabine_rt60_s(&config.room, &config.absorption);
    let rt60_eyring_s = eyring_rt60_s(&config.room, &config.absorption);
    let fingerprint_fnv1a64 = compute_plan_fingerprint(&taps, speed_of_sound_m_s);

    Ok(EarlyReflectionPlan {
        speed_of_sound_m_s,
        direct_distance_m,
        direct_delay_ms,
        rt60_sabine_s,
        rt60_eyring_s,
        taps,
        order_counts,
        surface_hit_counts,
        unique_surfaces_hit,
        total_energy: normalize_zero(total_energy),
        early_decay_centroid_ms,
        itdg_ms,
        fingerprint_fnv1a64,
    })
}

pub fn filter_taps_by_order(plan: &EarlyReflectionPlan, max_order: u8) -> Vec<ReflectionTap> {
    plan.taps
        .iter()
        .filter(|tap| tap.order <= max_order)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests;
