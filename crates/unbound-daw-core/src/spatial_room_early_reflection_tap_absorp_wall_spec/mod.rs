use std::collections::{BTreeMap, BTreeSet};

const MIN_ROOM_DIM_M: f64 = 1.0;
const MAX_ROOM_DIM_M: f64 = 120.0;
const MIN_ABSORPTION: f64 = 0.0;
const MAX_ABSORPTION: f64 = 0.99;
const MIN_SCATTERING: f64 = 0.0;
const MAX_SCATTERING: f64 = 1.0;
const MIN_AIR_TEMP_C: f64 = -20.0;
const MAX_AIR_TEMP_C: f64 = 60.0;
const MIN_HUMIDITY_PCT: f64 = 5.0;
const MAX_HUMIDITY_PCT: f64 = 100.0;
const MIN_PRESSURE_KPA: f64 = 70.0;
const MAX_PRESSURE_KPA: f64 = 120.0;
const MIN_ALPHA_SCALE: f64 = 0.0;
const MAX_ALPHA_SCALE: f64 = 5.0;
const MIN_HEAD_RADIUS_M: f64 = 0.05;
const MAX_HEAD_RADIUS_M: f64 = 0.14;
const MIN_REF_DISTANCE_M: f64 = 0.05;
const MAX_REF_DISTANCE_M: f64 = 10.0;
const MAX_ORDER_LIMIT: u8 = 4;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoomWallSurface {
    Front,
    Back,
    Left,
    Right,
    Ceiling,
    Floor,
}

impl RoomWallSurface {
    pub fn all() -> [Self; 6] {
        [
            Self::Front,
            Self::Back,
            Self::Left,
            Self::Right,
            Self::Ceiling,
            Self::Floor,
        ]
    }

    pub fn index(self) -> usize {
        match self {
            Self::Front => 0,
            Self::Back => 1,
            Self::Left => 2,
            Self::Right => 3,
            Self::Ceiling => 4,
            Self::Floor => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Front => "前墙",
            Self::Back => "后墙",
            Self::Left => "左墙",
            Self::Right => "右墙",
            Self::Ceiling => "天花板",
            Self::Floor => "地板",
        }
    }

    pub fn default_preset(self) -> WallMaterialPreset {
        match self {
            Self::Front => WallMaterialPreset::AcousticFoam,
            Self::Back => WallMaterialPreset::WoodPanel,
            Self::Left | Self::Right => WallMaterialPreset::PaintedDrywall,
            Self::Ceiling => WallMaterialPreset::AcousticFoam,
            Self::Floor => WallMaterialPreset::HardwoodFloor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AbsorptionBandHz {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
    Hz2000,
    Hz4000,
    Hz8000,
}

impl AbsorptionBandHz {
    pub fn all() -> [Self; 7] {
        [
            Self::Hz125,
            Self::Hz250,
            Self::Hz500,
            Self::Hz1000,
            Self::Hz2000,
            Self::Hz4000,
            Self::Hz8000,
        ]
    }

    pub fn center_hz(self) -> f64 {
        match self {
            Self::Hz125 => 125.0,
            Self::Hz250 => 250.0,
            Self::Hz500 => 500.0,
            Self::Hz1000 => 1000.0,
            Self::Hz2000 => 2000.0,
            Self::Hz4000 => 4000.0,
            Self::Hz8000 => 8000.0,
        }
    }

    pub fn reference_air_alpha_np_per_m(self) -> f64 {
        match self {
            Self::Hz125 => 0.000046,
            Self::Hz250 => 0.00014,
            Self::Hz500 => 0.00031,
            Self::Hz1000 => 0.00055,
            Self::Hz2000 => 0.00112,
            Self::Hz4000 => 0.00330,
            Self::Hz8000 => 0.01150,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallMaterialPreset {
    Concrete,
    PaintedDrywall,
    WoodPanel,
    AcousticFoam,
    HeavyCurtain,
    GlassWindow,
    CarpetFloor,
    HardwoodFloor,
}

impl WallMaterialPreset {
    pub fn absorption_values(self) -> [f64; 7] {
        match self {
            Self::Concrete => [0.01, 0.01, 0.02, 0.02, 0.02, 0.03, 0.04],
            Self::PaintedDrywall => [0.10, 0.08, 0.06, 0.05, 0.06, 0.07, 0.08],
            Self::WoodPanel => [0.15, 0.12, 0.10, 0.09, 0.08, 0.07, 0.07],
            Self::AcousticFoam => [0.14, 0.28, 0.56, 0.78, 0.85, 0.88, 0.84],
            Self::HeavyCurtain => [0.12, 0.30, 0.48, 0.62, 0.66, 0.70, 0.72],
            Self::GlassWindow => [0.18, 0.12, 0.08, 0.06, 0.05, 0.04, 0.03],
            Self::CarpetFloor => [0.05, 0.10, 0.24, 0.42, 0.55, 0.63, 0.68],
            Self::HardwoodFloor => [0.14, 0.10, 0.07, 0.06, 0.06, 0.07, 0.08],
        }
    }

    pub fn default_scattering(self) -> f64 {
        match self {
            Self::Concrete => 0.10,
            Self::PaintedDrywall => 0.12,
            Self::WoodPanel => 0.28,
            Self::AcousticFoam => 0.35,
            Self::HeavyCurtain => 0.45,
            Self::GlassWindow => 0.06,
            Self::CarpetFloor => 0.30,
            Self::HardwoodFloor => 0.18,
        }
    }

    pub fn build_profile(self, surface: RoomWallSurface) -> WallAbsorptionProfile {
        let vals = self.absorption_values();
        let mut band_absorption = BTreeMap::new();
        for (idx, band) in AbsorptionBandHz::all().into_iter().enumerate() {
            band_absorption.insert(band, vals[idx]);
        }
        WallAbsorptionProfile {
            surface,
            preset: self,
            band_absorption,
            scattering: self.default_scattering(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WallAbsorptionProfile {
    pub surface: RoomWallSurface,
    pub preset: WallMaterialPreset,
    pub band_absorption: BTreeMap<AbsorptionBandHz, f64>,
    pub scattering: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirDampingProfile {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
    pub alpha_scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3M {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3M {
    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomBoxDimensions {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImageSourceOrder {
    pub nx: i32,
    pub ny: i32,
    pub nz: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageSourceTapSpec {
    pub tap_id: u32,
    pub order: u8,
    pub lattice: ImageSourceOrder,
    pub virtual_source_m: Vec3M,
    pub path_distance_m: f64,
    pub delay_ms: f64,
    pub wall_hits: BTreeMap<RoomWallSurface, u8>,
    pub band_reflection_gains: BTreeMap<AbsorptionBandHz, f64>,
    pub combined_air_damping_gain: f64,
    pub broadband_gain: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub binaural_itd_ms: f64,
    pub binaural_pan: f64,
    pub dominant_wall: Option<RoomWallSurface>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionWallSpecRequest {
    pub room: RoomBoxDimensions,
    pub source_m: Vec3M,
    pub listener_m: Vec3M,
    pub max_order: u8,
    pub sample_rate_hz: u32,
    pub head_radius_m: f64,
    pub min_distance_m: f64,
    pub wall_profiles: BTreeMap<RoomWallSurface, WallAbsorptionProfile>,
    pub air_damping: AirDampingProfile,
    pub max_taps: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarlyReflectionWallSpecPlan {
    pub room: RoomBoxDimensions,
    pub speed_of_sound_m_s: f64,
    pub direct_distance_m: f64,
    pub direct_delay_ms: f64,
    pub taps: Vec<ImageSourceTapSpec>,
    pub band_energy_totals: BTreeMap<AbsorptionBandHz, f64>,
    pub surface_hit_totals: BTreeMap<RoomWallSurface, u64>,
    pub active_surfaces: BTreeSet<RoomWallSurface>,
    pub deterministic_fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EarlyReflectionWallSpecError {
    NonFiniteParameter {
        field: &'static str,
    },
    InvalidRoomDimensions,
    PointOutsideRoom {
        point: &'static str,
    },
    InvalidMaxOrder {
        order: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidHeadRadius,
    InvalidMinDistance,
    InvalidMaxTaps,
    MissingWallProfile {
        surface: RoomWallSurface,
    },
    MissingAbsorptionBand {
        surface: RoomWallSurface,
        band: AbsorptionBandHz,
    },
    InvalidAbsorptionCoeff {
        surface: RoomWallSurface,
    },
    InvalidScatteringCoeff {
        surface: RoomWallSurface,
    },
    InvalidAirDamping,
}

impl EarlyReflectionWallSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteParameter { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::InvalidRoomDimensions => "房间尺寸超出允许范围（1.0 米至 120.0 米）",
            Self::PointOutsideRoom { .. } => "声源或听音位坐标超出房间边界",
            Self::InvalidMaxOrder { .. } => "镜像声源最大反射阶数必须位于 1 至 4 之间",
            Self::InvalidSampleRate { .. } => "采样率必须位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidHeadRadius => "双耳头模半径超出合理范围（0.05 米至 0.14 米）",
            Self::InvalidMinDistance => "最小参考距离超出允许范围（0.05 米至 10.0 米）",
            Self::InvalidMaxTaps => "最大反射抽头数量必须大于 0",
            Self::MissingWallProfile { .. } => "缺少必要墙面的吸声配置",
            Self::MissingAbsorptionBand { .. } => "墙面吸声配置缺少倍频程频带系数",
            Self::InvalidAbsorptionCoeff { .. } => "墙面吸声系数必须位于 0.0 至 0.99 之间",
            Self::InvalidScatteringCoeff { .. } => "墙面散射系数必须位于 0.0 至 1.0 之间",
            Self::InvalidAirDamping => "空气阻尼环境参数超出合法物理范围",
        }
    }
}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a_update_u64(state: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_f64(state: &mut u64, value: f64) {
    let normalized = sanitize_zero(value);
    fnv1a_update_u64(state, normalized.to_bits());
}

pub fn default_wall_profiles() -> BTreeMap<RoomWallSurface, WallAbsorptionProfile> {
    let mut map = BTreeMap::new();
    for surface in RoomWallSurface::all() {
        map.insert(surface, surface.default_preset().build_profile(surface));
    }
    map
}

pub fn default_air_damping_profile() -> AirDampingProfile {
    AirDampingProfile {
        temperature_c: 20.0,
        relative_humidity_pct: 50.0,
        pressure_kpa: 101.325,
        alpha_scale: 1.0,
    }
}

pub fn compute_speed_of_sound_m_s(temperature_c: f64) -> f64 {
    331.3 + 0.606 * temperature_c
}

pub fn validate_air_damping(air: &AirDampingProfile) -> Result<(), EarlyReflectionWallSpecError> {
    if !air.temperature_c.is_finite() {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter {
            field: "temperature_c",
        });
    }
    if !air.relative_humidity_pct.is_finite() {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter {
            field: "relative_humidity_pct",
        });
    }
    if !air.pressure_kpa.is_finite() {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter {
            field: "pressure_kpa",
        });
    }
    if !air.alpha_scale.is_finite() {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter {
            field: "alpha_scale",
        });
    }
    if !(MIN_AIR_TEMP_C..=MAX_AIR_TEMP_C).contains(&air.temperature_c)
        || !(MIN_HUMIDITY_PCT..=MAX_HUMIDITY_PCT).contains(&air.relative_humidity_pct)
        || !(MIN_PRESSURE_KPA..=MAX_PRESSURE_KPA).contains(&air.pressure_kpa)
        || !(MIN_ALPHA_SCALE..=MAX_ALPHA_SCALE).contains(&air.alpha_scale)
    {
        return Err(EarlyReflectionWallSpecError::InvalidAirDamping);
    }
    Ok(())
}

pub fn compute_air_alpha_np_per_m(
    band: AbsorptionBandHz,
    air: &AirDampingProfile,
) -> Result<f64, EarlyReflectionWallSpecError> {
    validate_air_damping(air)?;
    let base = band.reference_air_alpha_np_per_m();
    let temp_factor = 1.0 + 0.008 * (air.temperature_c - 20.0);
    let humidity_factor = (50.0 / air.relative_humidity_pct).powf(0.35);
    let pressure_factor = 101.325 / air.pressure_kpa;
    let alpha = base * temp_factor.max(0.4) * humidity_factor * pressure_factor * air.alpha_scale;
    Ok(sanitize_zero(alpha.max(0.0)))
}

fn mirror_axis(coord: f64, dim: f64, index: i32) -> f64 {
    if index % 2 == 0 {
        f64::from(index) * dim + coord
    } else {
        f64::from(index + 1) * dim - coord
    }
}

pub fn compute_image_source_position(
    room: RoomBoxDimensions,
    source: Vec3M,
    lattice: ImageSourceOrder,
) -> Vec3M {
    Vec3M {
        x: sanitize_zero(mirror_axis(source.x, room.width_m, lattice.nx)),
        y: sanitize_zero(mirror_axis(source.y, room.length_m, lattice.ny)),
        z: sanitize_zero(mirror_axis(source.z, room.height_m, lattice.nz)),
    }
}

fn accumulate_axis_hits(
    index: i32,
    neg_wall: RoomWallSurface,
    pos_wall: RoomWallSurface,
    hits: &mut BTreeMap<RoomWallSurface, u8>,
) {
    let steps = index.unsigned_abs() as u8;
    if steps == 0 {
        return;
    }
    let first_neg = index < 0;
    for step in 0..steps {
        let is_neg = if step % 2 == 0 { first_neg } else { !first_neg };
        let wall = if is_neg { neg_wall } else { pos_wall };
        let entry = hits.entry(wall).or_insert(0_u8);
        *entry = (*entry).saturating_add(1);
    }
}

pub fn count_wall_hits(lattice: ImageSourceOrder) -> BTreeMap<RoomWallSurface, u8> {
    let mut hits = BTreeMap::new();
    accumulate_axis_hits(
        lattice.nx,
        RoomWallSurface::Left,
        RoomWallSurface::Right,
        &mut hits,
    );
    accumulate_axis_hits(
        lattice.ny,
        RoomWallSurface::Back,
        RoomWallSurface::Front,
        &mut hits,
    );
    accumulate_axis_hits(
        lattice.nz,
        RoomWallSurface::Floor,
        RoomWallSurface::Ceiling,
        &mut hits,
    );
    hits
}

pub fn map_vector_to_binaural_angles(
    delta: Vec3M,
    head_radius_m: f64,
    speed_of_sound_m_s: f64,
) -> (f64, f64, f64, f64) {
    let horiz = (delta.x * delta.x + delta.y * delta.y).sqrt();
    let azimuth_rad = delta.x.atan2(delta.y);
    let elevation_rad = delta.z.atan2(horiz);
    let azimuth_deg = sanitize_zero(azimuth_rad.to_degrees());
    let elevation_deg = sanitize_zero(elevation_rad.to_degrees());
    let lateral_sin = azimuth_rad.sin().clamp(-1.0, 1.0);
    let theta = lateral_sin.abs().asin();
    let itd_s = (head_radius_m / speed_of_sound_m_s) * (lateral_sin.abs() + theta);
    let itd_ms = sanitize_zero(itd_s * 1000.0 * lateral_sin.signum());
    let pan = sanitize_zero(lateral_sin);
    (azimuth_deg, elevation_deg, itd_ms, pan)
}

fn validate_request(
    request: &EarlyReflectionWallSpecRequest,
) -> Result<(), EarlyReflectionWallSpecError> {
    if !request.room.length_m.is_finite()
        || !request.room.width_m.is_finite()
        || !request.room.height_m.is_finite()
    {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter { field: "room" });
    }
    if !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&request.room.length_m)
        || !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&request.room.width_m)
        || !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&request.room.height_m)
    {
        return Err(EarlyReflectionWallSpecError::InvalidRoomDimensions);
    }
    if !request.source_m.is_finite() {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter { field: "source_m" });
    }
    if !request.listener_m.is_finite() {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter {
            field: "listener_m",
        });
    }
    let src_in = (0.0..=request.room.width_m).contains(&request.source_m.x)
        && (0.0..=request.room.length_m).contains(&request.source_m.y)
        && (0.0..=request.room.height_m).contains(&request.source_m.z);
    if !src_in {
        return Err(EarlyReflectionWallSpecError::PointOutsideRoom { point: "source_m" });
    }
    let lis_in = (0.0..=request.room.width_m).contains(&request.listener_m.x)
        && (0.0..=request.room.length_m).contains(&request.listener_m.y)
        && (0.0..=request.room.height_m).contains(&request.listener_m.z);
    if !lis_in {
        return Err(EarlyReflectionWallSpecError::PointOutsideRoom {
            point: "listener_m",
        });
    }
    if request.max_order == 0 || request.max_order > MAX_ORDER_LIMIT {
        return Err(EarlyReflectionWallSpecError::InvalidMaxOrder {
            order: request.max_order,
        });
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&request.sample_rate_hz) {
        return Err(EarlyReflectionWallSpecError::InvalidSampleRate {
            sample_rate_hz: request.sample_rate_hz,
        });
    }
    if !request.head_radius_m.is_finite() {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter {
            field: "head_radius_m",
        });
    }
    if !(MIN_HEAD_RADIUS_M..=MAX_HEAD_RADIUS_M).contains(&request.head_radius_m) {
        return Err(EarlyReflectionWallSpecError::InvalidHeadRadius);
    }
    if !request.min_distance_m.is_finite() {
        return Err(EarlyReflectionWallSpecError::NonFiniteParameter {
            field: "min_distance_m",
        });
    }
    if !(MIN_REF_DISTANCE_M..=MAX_REF_DISTANCE_M).contains(&request.min_distance_m) {
        return Err(EarlyReflectionWallSpecError::InvalidMinDistance);
    }
    if request.max_taps == 0 {
        return Err(EarlyReflectionWallSpecError::InvalidMaxTaps);
    }
    validate_air_damping(&request.air_damping)?;
    for surface in RoomWallSurface::all() {
        let profile = request
            .wall_profiles
            .get(&surface)
            .ok_or(EarlyReflectionWallSpecError::MissingWallProfile { surface })?;
        if !profile.scattering.is_finite()
            || !(MIN_SCATTERING..=MAX_SCATTERING).contains(&profile.scattering)
        {
            return Err(EarlyReflectionWallSpecError::InvalidScatteringCoeff { surface });
        }
        for band in AbsorptionBandHz::all() {
            let alpha = profile
                .band_absorption
                .get(&band)
                .ok_or(EarlyReflectionWallSpecError::MissingAbsorptionBand { surface, band })?;
            if !alpha.is_finite() || !(MIN_ABSORPTION..=MAX_ABSORPTION).contains(alpha) {
                return Err(EarlyReflectionWallSpecError::InvalidAbsorptionCoeff { surface });
            }
        }
    }
    Ok(())
}

pub fn compute_plan_fingerprint_fnv1a64(plan: &EarlyReflectionWallSpecPlan) -> u64 {
    let mut state = FNV1A_OFFSET_BASIS;
    fnv1a_update_f64(&mut state, plan.room.width_m);
    fnv1a_update_f64(&mut state, plan.room.length_m);
    fnv1a_update_f64(&mut state, plan.room.height_m);
    fnv1a_update_f64(&mut state, plan.speed_of_sound_m_s);
    fnv1a_update_f64(&mut state, plan.direct_distance_m);
    fnv1a_update_u64(&mut state, plan.taps.len() as u64);
    for tap in &plan.taps {
        fnv1a_update_u64(&mut state, u64::from(tap.tap_id));
        fnv1a_update_u64(&mut state, u64::from(tap.order));
        fnv1a_update_f64(&mut state, tap.path_distance_m);
        fnv1a_update_f64(&mut state, tap.broadband_gain);
        fnv1a_update_f64(&mut state, tap.azimuth_deg);
        fnv1a_update_f64(&mut state, tap.elevation_deg);
        fnv1a_update_f64(&mut state, tap.binaural_itd_ms);
    }
    state
}

pub fn build_early_reflection_wall_spec(
    request: &EarlyReflectionWallSpecRequest,
) -> Result<EarlyReflectionWallSpecPlan, EarlyReflectionWallSpecError> {
    validate_request(request)?;
    let speed_of_sound_m_s = compute_speed_of_sound_m_s(request.air_damping.temperature_c);
    let direct_distance_m = sanitize_zero(request.source_m.distance_to(request.listener_m));
    let direct_delay_ms = sanitize_zero((direct_distance_m / speed_of_sound_m_s) * 1000.0);

    let mut air_alphas = BTreeMap::new();
    for band in AbsorptionBandHz::all() {
        let alpha = compute_air_alpha_np_per_m(band, &request.air_damping)?;
        air_alphas.insert(band, alpha);
    }

    let bound = i32::from(request.max_order);
    let mut taps = Vec::new();
    let mut tap_counter: u32 = 1;

    for nx in -bound..=bound {
        for ny in -bound..=bound {
            for nz in -bound..=bound {
                let order_i32 = nx.abs() + ny.abs() + nz.abs();
                if order_i32 == 0 || order_i32 > bound {
                    continue;
                }
                let lattice = ImageSourceOrder { nx, ny, nz };
                let virtual_source_m =
                    compute_image_source_position(request.room, request.source_m, lattice);
                let delta = Vec3M {
                    x: virtual_source_m.x - request.listener_m.x,
                    y: virtual_source_m.y - request.listener_m.y,
                    z: virtual_source_m.z - request.listener_m.z,
                };
                let path_distance_m =
                    sanitize_zero(virtual_source_m.distance_to(request.listener_m));
                let eff_distance = path_distance_m.max(request.min_distance_m);
                let dist_gain = request.min_distance_m / eff_distance;
                let delay_ms = sanitize_zero((path_distance_m / speed_of_sound_m_s) * 1000.0);
                let wall_hits = count_wall_hits(lattice);

                let mut dominant_wall: Option<RoomWallSurface> = None;
                let mut dominant_count: u8 = 0;
                for (surface, count) in &wall_hits {
                    if *count > dominant_count {
                        dominant_count = *count;
                        dominant_wall = Some(*surface);
                    }
                }

                let mut band_reflection_gains = BTreeMap::new();
                let mut air_gain_sum = 0.0;
                let mut gain_sum = 0.0;
                for band in AbsorptionBandHz::all() {
                    let mut wall_gain = 1.0;
                    for (surface, count) in &wall_hits {
                        if let Some(profile) = request.wall_profiles.get(surface)
                            && let Some(alpha) = profile.band_absorption.get(&band)
                        {
                            let reflect = (1.0 - alpha).max(0.0).sqrt();
                            wall_gain *= reflect.powi(i32::from(*count));
                        }
                    }
                    let air_alpha = air_alphas.get(&band).copied().unwrap_or(0.0);
                    let air_gain = (-air_alpha * path_distance_m).exp();
                    let band_gain =
                        sanitize_zero((wall_gain * air_gain * dist_gain).clamp(0.0, 1.0));
                    band_reflection_gains.insert(band, band_gain);
                    air_gain_sum += air_gain;
                    gain_sum += band_gain;
                }

                let band_count = AbsorptionBandHz::all().len() as f64;
                let combined_air_damping_gain = sanitize_zero(air_gain_sum / band_count);
                let broadband_gain = sanitize_zero(gain_sum / band_count);
                let (azimuth_deg, elevation_deg, binaural_itd_ms, binaural_pan) =
                    map_vector_to_binaural_angles(delta, request.head_radius_m, speed_of_sound_m_s);

                taps.push(ImageSourceTapSpec {
                    tap_id: tap_counter,
                    order: order_i32 as u8,
                    lattice,
                    virtual_source_m,
                    path_distance_m,
                    delay_ms,
                    wall_hits,
                    band_reflection_gains,
                    combined_air_damping_gain,
                    broadband_gain,
                    azimuth_deg,
                    elevation_deg,
                    binaural_itd_ms,
                    binaural_pan,
                    dominant_wall,
                });
                tap_counter = tap_counter.saturating_add(1);
            }
        }
    }

    taps.sort_by(|left, right| {
        left.path_distance_m
            .total_cmp(&right.path_distance_m)
            .then_with(|| left.tap_id.cmp(&right.tap_id))
    });
    if taps.len() > request.max_taps {
        taps.truncate(request.max_taps);
    }

    let mut band_energy_totals = BTreeMap::new();
    for band in AbsorptionBandHz::all() {
        band_energy_totals.insert(band, 0.0);
    }
    let mut surface_hit_totals: BTreeMap<RoomWallSurface, u64> = BTreeMap::new();
    let mut active_surfaces = BTreeSet::new();

    for tap in &taps {
        for (band, gain) in &tap.band_reflection_gains {
            let entry = band_energy_totals.entry(*band).or_insert(0.0);
            *entry += gain * gain;
        }
        for (surface, count) in &tap.wall_hits {
            active_surfaces.insert(*surface);
            let entry = surface_hit_totals.entry(*surface).or_insert(0_u64);
            *entry = (*entry).saturating_add(u64::from(*count));
        }
    }

    let mut plan = EarlyReflectionWallSpecPlan {
        room: request.room,
        speed_of_sound_m_s,
        direct_distance_m,
        direct_delay_ms,
        taps,
        band_energy_totals,
        surface_hit_totals,
        active_surfaces,
        deterministic_fingerprint_fnv1a64: 0,
    };
    plan.deterministic_fingerprint_fnv1a64 = compute_plan_fingerprint_fnv1a64(&plan);
    Ok(plan)
}

#[cfg(test)]
mod tests;
