use std::error::Error;
use std::fmt;

const MIN_ROOM_DIM_M: f64 = 1.0;
const MAX_ROOM_DIM_M: f64 = 200.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_WALL_CLEARANCE_M: f64 = 0.05;
const MIN_SOURCE_LISTENER_DIST_M: f64 = 0.05;
const MAX_ALLOWED_ORDER: u8 = 2;
const MAX_AIR_ABSORPTION_DB_PER_M: f64 = 1.0;
const MAX_REFLECTION_CAP: usize = 64;
const MIN_GAIN_DB_FLOOR: f64 = -120.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WallFace {
    Left,
    Right,
    Back,
    Front,
    Floor,
    Ceiling,
}

impl WallFace {
    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Back => 2,
            Self::Front => 3,
            Self::Floor => 4,
            Self::Ceiling => 5,
        }
    }

    pub fn code(self) -> u8 {
        self.index() as u8
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左墙",
            Self::Right => "右墙",
            Self::Back => "后墙",
            Self::Front => "前墙",
            Self::Floor => "地面",
            Self::Ceiling => "天花板",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShoeboxRoom {
    pub width_m: f64,
    pub length_m: f64,
    pub height_m: f64,
    pub speed_of_sound_mps: f64,
}

impl ShoeboxRoom {
    pub fn new(width_m: f64, length_m: f64, height_m: f64, speed_of_sound_mps: f64) -> Self {
        Self {
            width_m,
            length_m,
            height_m,
            speed_of_sound_mps,
        }
    }

    pub fn validate(self) -> Result<(), EarlyReflectionError> {
        validate_dim("房间宽度", self.width_m)?;
        validate_dim("房间长度", self.length_m)?;
        validate_dim("房间高度", self.height_m)?;
        if !self.speed_of_sound_mps.is_finite()
            || !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&self.speed_of_sound_mps)
        {
            return Err(EarlyReflectionError::new(
                "声速参数超出合法范围（需为 300.0 至 380.0 米/秒之间的有限值）",
            ));
        }
        Ok(())
    }

    pub fn validate_point(
        self,
        label: &'static str,
        point: Point3,
        clearance_m: f64,
    ) -> Result<(), EarlyReflectionError> {
        if !point.is_finite() {
            return Err(EarlyReflectionError::with_label(
                label,
                "坐标必须为有限数值",
            ));
        }
        if !clearance_m.is_finite() || clearance_m < MIN_WALL_CLEARANCE_M {
            return Err(EarlyReflectionError::new("最小离墙间距不得小于 0.05 米"));
        }
        if point.x < clearance_m || point.x > self.width_m - clearance_m {
            return Err(EarlyReflectionError::with_label(
                label,
                "X 坐标超出房间宽度边界或距墙过近",
            ));
        }
        if point.y < clearance_m || point.y > self.length_m - clearance_m {
            return Err(EarlyReflectionError::with_label(
                label,
                "Y 坐标超出房间长度边界或距墙过近",
            ));
        }
        if point.z < clearance_m || point.z > self.height_m - clearance_m {
            return Err(EarlyReflectionError::with_label(
                label,
                "Z 坐标超出房间高度边界或距墙过近",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallAbsorptionConfig {
    pub left: f64,
    pub right: f64,
    pub back: f64,
    pub front: f64,
    pub floor: f64,
    pub ceiling: f64,
}

impl WallAbsorptionConfig {
    pub fn uniform(alpha: f64) -> Self {
        Self {
            left: alpha,
            right: alpha,
            back: alpha,
            front: alpha,
            floor: alpha,
            ceiling: alpha,
        }
    }

    pub fn coefficient(self, face: WallFace) -> f64 {
        match face {
            WallFace::Left => self.left,
            WallFace::Right => self.right,
            WallFace::Back => self.back,
            WallFace::Front => self.front,
            WallFace::Floor => self.floor,
            WallFace::Ceiling => self.ceiling,
        }
    }

    pub fn reflection_gain(self, face: WallFace) -> f64 {
        let alpha = self.coefficient(face).clamp(0.0, 1.0);
        (1.0 - alpha).sqrt()
    }

    pub fn validate(self) -> Result<(), EarlyReflectionError> {
        let pairs = [
            (WallFace::Left, self.left),
            (WallFace::Right, self.right),
            (WallFace::Back, self.back),
            (WallFace::Front, self.front),
            (WallFace::Floor, self.floor),
            (WallFace::Ceiling, self.ceiling),
        ];
        for (face, alpha) in pairs {
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return Err(EarlyReflectionError::with_label(
                    face.label_zh(),
                    "吸声系数必须为 0.0 至 1.0 之间的有限值",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListenerOrientation {
    pub yaw_deg: f64,
}

impl ListenerOrientation {
    pub fn new(yaw_deg: f64) -> Self {
        Self { yaw_deg }
    }

    pub fn validate(self) -> Result<(), EarlyReflectionError> {
        if !self.yaw_deg.is_finite() {
            return Err(EarlyReflectionError::new("听者朝向偏航角必须为有限数值"));
        }
        Ok(())
    }

    pub fn map_direction(self, from_listener: Point3, target: Point3) -> DirectionMapping {
        let dx = target.x - from_listener.x;
        let dy = target.y - from_listener.y;
        let dz = target.z - from_listener.z;
        let horizontal_dist = (dx * dx + dy * dy).sqrt();
        let world_azimuth_deg = dx.atan2(dy).to_degrees();
        let relative_azimuth_deg = wrap_signed_deg(world_azimuth_deg - self.yaw_deg);
        let elevation_deg = dz.atan2(horizontal_dist).to_degrees();
        let pan = relative_azimuth_deg.to_radians().sin().clamp(-1.0, 1.0);
        DirectionMapping {
            world_azimuth_deg,
            relative_azimuth_deg,
            elevation_deg,
            stereo_pan: pan,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionMapping {
    pub world_azimuth_deg: f64,
    pub relative_azimuth_deg: f64,
    pub elevation_deg: f64,
    pub stereo_pan: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReflectionConfig {
    pub max_order: u8,
    pub sample_rate_hz: f64,
    pub air_absorption_db_per_m: f64,
    pub wall_clearance_m: f64,
    pub min_gain_linear: f64,
    pub max_reflections: usize,
    pub include_direct: bool,
}

impl ReflectionConfig {
    pub fn validate(self) -> Result<(), EarlyReflectionError> {
        if self.max_order > MAX_ALLOWED_ORDER {
            return Err(EarlyReflectionError::new(
                "最大反射阶数超出规范上限（仅支持 0、1 或 2 阶）",
            ));
        }
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(EarlyReflectionError::new(
                "采样率超出合法范围（需为 8000 至 384000 赫兹之间的有限值）",
            ));
        }
        if !self.air_absorption_db_per_m.is_finite()
            || !(0.0..=MAX_AIR_ABSORPTION_DB_PER_M).contains(&self.air_absorption_db_per_m)
        {
            return Err(EarlyReflectionError::new(
                "空气衰减系数必须为 0.0 至 1.0 dB/m 之间的有限值",
            ));
        }
        if !self.wall_clearance_m.is_finite() || self.wall_clearance_m < MIN_WALL_CLEARANCE_M {
            return Err(EarlyReflectionError::new("最小离墙间距不得小于 0.05 米"));
        }
        if !self.min_gain_linear.is_finite() || !(0.0..=1.0).contains(&self.min_gain_linear) {
            return Err(EarlyReflectionError::new(
                "最小增益阈值必须为 0.0 至 1.0 之间的有限值",
            ));
        }
        if self.max_reflections == 0 || self.max_reflections > MAX_REFLECTION_CAP {
            return Err(EarlyReflectionError::new(
                "最大反射声线数量需在 1 至 64 之间",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionRay {
    pub order: u8,
    pub wall_sequence: Vec<WallFace>,
    pub image_source: Point3,
    pub distance_m: f64,
    pub arrival_delay_sec: f64,
    pub arrival_delay_ms: f64,
    pub arrival_delay_samples: f64,
    pub wall_gain: f64,
    pub air_attenuation: f64,
    pub spreading_gain: f64,
    pub total_gain: f64,
    pub total_gain_db: f64,
    pub direction: DirectionMapping,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReflectionPlan {
    pub rays: Vec<ReflectionRay>,
    pub first_order_count: usize,
    pub second_order_count: usize,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarlyReflectionError {
    message: String,
}

impl EarlyReflectionError {
    fn new(msg: &str) -> Self {
        Self {
            message: msg.to_string(),
        }
    }

    fn with_label(label: &str, detail: &str) -> Self {
        Self {
            message: format!("{label}：{detail}"),
        }
    }

    pub fn message_zh(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for EarlyReflectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for EarlyReflectionError {}

pub fn compute_early_reflections(
    room: ShoeboxRoom,
    absorption: WallAbsorptionConfig,
    source: Point3,
    listener: Point3,
    orientation: ListenerOrientation,
    config: ReflectionConfig,
) -> Result<ReflectionPlan, EarlyReflectionError> {
    room.validate()?;
    absorption.validate()?;
    orientation.validate()?;
    config.validate()?;
    room.validate_point("声源位置", source, config.wall_clearance_m)?;
    room.validate_point("听者位置", listener, config.wall_clearance_m)?;

    if source.distance_to(listener) < MIN_SOURCE_LISTENER_DIST_M {
        return Err(EarlyReflectionError::new("声源与听者距离不得小于 0.05 米"));
    }

    let mut rays = Vec::new();

    if config.include_direct {
        let ray = build_ray(
            0,
            Vec::new(),
            source,
            listener,
            room,
            absorption,
            orientation,
            config,
        );
        if ray.total_gain >= config.min_gain_linear {
            rays.push(ray);
        }
    }

    if config.max_order >= 1 {
        let first_order_faces = [
            WallFace::Left,
            WallFace::Right,
            WallFace::Back,
            WallFace::Front,
            WallFace::Floor,
            WallFace::Ceiling,
        ];
        for face in first_order_faces {
            let image = mirror_point(source, room, face);
            let ray = build_ray(
                1,
                vec![face],
                image,
                listener,
                room,
                absorption,
                orientation,
                config,
            );
            if ray.total_gain >= config.min_gain_linear {
                rays.push(ray);
            }
        }
    }

    if config.max_order >= 2 {
        let second_order_pairs: [(WallFace, WallFace); 18] = [
            (WallFace::Right, WallFace::Left),
            (WallFace::Left, WallFace::Right),
            (WallFace::Front, WallFace::Back),
            (WallFace::Back, WallFace::Front),
            (WallFace::Ceiling, WallFace::Floor),
            (WallFace::Floor, WallFace::Ceiling),
            (WallFace::Left, WallFace::Back),
            (WallFace::Left, WallFace::Front),
            (WallFace::Right, WallFace::Back),
            (WallFace::Right, WallFace::Front),
            (WallFace::Left, WallFace::Floor),
            (WallFace::Left, WallFace::Ceiling),
            (WallFace::Right, WallFace::Floor),
            (WallFace::Right, WallFace::Ceiling),
            (WallFace::Back, WallFace::Floor),
            (WallFace::Back, WallFace::Ceiling),
            (WallFace::Front, WallFace::Floor),
            (WallFace::Front, WallFace::Ceiling),
        ];
        for (first, second) in second_order_pairs {
            let image = mirror_point(mirror_point(source, room, first), room, second);
            let ray = build_ray(
                2,
                vec![first, second],
                image,
                listener,
                room,
                absorption,
                orientation,
                config,
            );
            if ray.total_gain >= config.min_gain_linear {
                rays.push(ray);
            }
        }
    }

    rays.sort_by(|a, b| {
        a.arrival_delay_sec
            .total_cmp(&b.arrival_delay_sec)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.wall_sequence.cmp(&b.wall_sequence))
    });

    rays.truncate(config.max_reflections);

    let first_order_count = rays.iter().filter(|r| r.order == 1).count();
    let second_order_count = rays.iter().filter(|r| r.order == 2).count();
    let checksum_fnv1a64 = compute_checksum(&rays);

    Ok(ReflectionPlan {
        rays,
        first_order_count,
        second_order_count,
        checksum_fnv1a64,
    })
}

fn validate_dim(label: &'static str, value: f64) -> Result<(), EarlyReflectionError> {
    if !value.is_finite() || !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&value) {
        return Err(EarlyReflectionError::with_label(
            label,
            "尺寸必须为 1.0 至 200.0 米之间的有限值",
        ));
    }
    Ok(())
}

fn mirror_point(point: Point3, room: ShoeboxRoom, face: WallFace) -> Point3 {
    match face {
        WallFace::Left => Point3::new(-point.x, point.y, point.z),
        WallFace::Right => Point3::new(2.0 * room.width_m - point.x, point.y, point.z),
        WallFace::Back => Point3::new(point.x, -point.y, point.z),
        WallFace::Front => Point3::new(point.x, 2.0 * room.length_m - point.y, point.z),
        WallFace::Floor => Point3::new(point.x, point.y, -point.z),
        WallFace::Ceiling => Point3::new(point.x, point.y, 2.0 * room.height_m - point.z),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_ray(
    order: u8,
    wall_sequence: Vec<WallFace>,
    image_source: Point3,
    listener: Point3,
    room: ShoeboxRoom,
    absorption: WallAbsorptionConfig,
    orientation: ListenerOrientation,
    config: ReflectionConfig,
) -> ReflectionRay {
    let distance_m = image_source.distance_to(listener);
    let arrival_delay_sec = distance_m / room.speed_of_sound_mps;
    let arrival_delay_ms = arrival_delay_sec * 1_000.0;
    let arrival_delay_samples = arrival_delay_sec * config.sample_rate_hz;
    let mut wall_gain = 1.0;
    for face in &wall_sequence {
        wall_gain *= absorption.reflection_gain(*face);
    }
    let air_attenuation = 10.0_f64.powf(-config.air_absorption_db_per_m * distance_m / 20.0);
    let spreading_gain = 1.0 / distance_m.max(MIN_SOURCE_LISTENER_DIST_M);
    let total_gain = wall_gain * air_attenuation * spreading_gain;
    let total_gain_db = if total_gain > 0.0 {
        (20.0 * total_gain.log10()).max(MIN_GAIN_DB_FLOOR)
    } else {
        MIN_GAIN_DB_FLOOR
    };
    let direction = orientation.map_direction(listener, image_source);

    ReflectionRay {
        order,
        wall_sequence,
        image_source,
        distance_m,
        arrival_delay_sec,
        arrival_delay_ms,
        arrival_delay_samples,
        wall_gain,
        air_attenuation,
        spreading_gain,
        total_gain,
        total_gain_db,
        direction,
    }
}

fn wrap_signed_deg(deg: f64) -> f64 {
    let mut wrapped = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    wrapped
}

fn compute_checksum(rays: &[ReflectionRay]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for ray in rays {
        hash = fnv_update(hash, &[ray.order]);
        for face in &ray.wall_sequence {
            hash = fnv_update(hash, &[face.code()]);
        }
        hash = fnv_update(hash, &ray.distance_m.to_bits().to_le_bytes());
        hash = fnv_update(hash, &ray.arrival_delay_sec.to_bits().to_le_bytes());
        hash = fnv_update(hash, &ray.total_gain.to_bits().to_le_bytes());
        hash = fnv_update(
            hash,
            &ray.direction.relative_azimuth_deg.to_bits().to_le_bytes(),
        );
    }
    hash
}

fn fnv_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
