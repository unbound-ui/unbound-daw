use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const ROOM_ACOUSTICS_SPEC_SCHEMA_VERSION: u32 = 1;
pub const SPEED_OF_SOUND_M_PER_S: f64 = 343.0;
pub const SABINE_CONSTANT_METRIC: f64 = 0.161;
pub const MIN_ROOM_DIMENSION_M: f64 = 1.5;
pub const MAX_ROOM_DIMENSION_M: f64 = 60.0;
pub const MIN_SPEAKER_DISTANCE_M: f64 = 0.5;
pub const MAX_SPEAKER_DISTANCE_M: f64 = 30.0;
pub const DEFAULT_AZIMUTH_TOLERANCE_DEG: f64 = 5.0;
pub const DEFAULT_ELEVATION_TOLERANCE_DEG: f64 = 5.0;
pub const DEFAULT_MIN_SEPARATION_DEG: f64 = 12.0;
pub const DEFAULT_MAX_DISTANCE_SPREAD_M: f64 = 0.5;
pub const SABINE_HIGH_ABSORPTION_THRESHOLD: f64 = 0.30;
pub const OCTAVE_BAND_HZ: [u32; 6] = [125, 250, 500, 1000, 2000, 4000];

#[derive(Clone, Debug, PartialEq)]
pub enum RoomAcousticsSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    DimensionOutOfRange {
        field: &'static str,
        value_m: f64,
        min_m: f64,
        max_m: f64,
    },
    AbsorptionOutOfRange {
        face: &'static str,
        value: f64,
    },
    BandAbsorptionOutOfRange {
        band_hz: u32,
        face: &'static str,
        value: f64,
    },
    AirAbsorptionInvalid {
        value: f64,
    },
    TotalAbsorptionZero,
    EyringCompleteAbsorption {
        mean_absorption: f64,
    },
    InvalidDirectivity {
        value: f64,
    },
    InvalidRt60 {
        value_s: f64,
    },
    InvalidMaxModeOrder {
        value: u32,
    },
    ListenerOutsideRoom {
        axis: &'static str,
        value_m: f64,
        limit_m: f64,
        clearance_m: f64,
    },
    InvalidClearance {
        value_m: f64,
    },
    AzimuthOutOfRange {
        role: &'static str,
        azimuth_deg: f64,
    },
    ElevationOutOfRange {
        role: &'static str,
        elevation_deg: f64,
    },
    SpeakerDistanceOutOfRange {
        role: &'static str,
        distance_m: f64,
    },
    InvalidTolerance {
        field: &'static str,
        value: f64,
    },
    DuplicateSpeakerRole {
        role: &'static str,
    },
    MissingSpeakerRole {
        layout: &'static str,
        role: &'static str,
    },
    UnexpectedSpeakerRole {
        layout: &'static str,
        role: &'static str,
    },
    AzimuthDeviationExceeded {
        role: &'static str,
        actual_deg: f64,
        target_deg: f64,
        tolerance_deg: f64,
    },
    ElevationDeviationExceeded {
        role: &'static str,
        actual_deg: f64,
        target_deg: f64,
        tolerance_deg: f64,
    },
    SpeakerAngularSeparationTooSmall {
        first_role: &'static str,
        second_role: &'static str,
        separation_deg: f64,
        min_separation_deg: f64,
    },
    SpeakerDistanceSpreadExceeded {
        spread_m: f64,
        max_spread_m: f64,
    },
}

impl fmt::Display for RoomAcousticsSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{field}」必须为有限数值")
            }
            Self::DimensionOutOfRange {
                field,
                value_m,
                min_m,
                max_m,
            } => write!(
                f,
                "房间尺寸「{field}」为 {value_m:.2} 米，超出允许范围 {min_m:.2}～{max_m:.2} 米"
            ),
            Self::AbsorptionOutOfRange { face, value } => {
                write!(
                    f,
                    "墙面「{face}」吸声系数为 {value:.3}，必须在 0.0～1.0 之间"
                )
            }
            Self::BandAbsorptionOutOfRange {
                band_hz,
                face,
                value,
            } => write!(
                f,
                "频带 {band_hz} Hz 的墙面「{face}」吸声系数为 {value:.3}，必须在 0.0～1.0 之间"
            ),
            Self::AirAbsorptionInvalid { value } => {
                write!(f, "空气吸声衰减系数为 {value:.5}，必须为非负有限数值")
            }
            Self::TotalAbsorptionZero => {
                write!(f, "房间等效总吸声量为 0，无法估算混响时间 RT60")
            }
            Self::EyringCompleteAbsorption { mean_absorption } => write!(
                f,
                "平均吸声系数为 {mean_absorption:.3}，已达到完全吸声边界，Eyring 公式不适用"
            ),
            Self::InvalidDirectivity { value } => {
                write!(f, "声源指向性因数 Q 为 {value:.3}，必须大于 0 且为有限数值")
            }
            Self::InvalidRt60 { value_s } => {
                write!(
                    f,
                    "混响时间 RT60 为 {value_s:.4} 秒，必须大于 0 且为有限数值"
                )
            }
            Self::InvalidMaxModeOrder { value } => {
                write!(f, "轴向简正模态最大阶次为 {value}，必须在 1～16 之间")
            }
            Self::ListenerOutsideRoom {
                axis,
                value_m,
                limit_m,
                clearance_m,
            } => write!(
                f,
                "听音点在「{axis}」方向坐标为 {value_m:.2} 米，未满足边界安全距离 {clearance_m:.2} 米（有效范围上限 {limit_m:.2} 米）"
            ),
            Self::InvalidClearance { value_m } => {
                write!(f, "边界安全距离为 {value_m:.2} 米，必须为非负有限数值")
            }
            Self::AzimuthOutOfRange { role, azimuth_deg } => write!(
                f,
                "扬声器「{role}」方位角为 {azimuth_deg:.2}°，必须在 -180°～180° 之间"
            ),
            Self::ElevationOutOfRange {
                role,
                elevation_deg,
            } => write!(
                f,
                "扬声器「{role}」仰角为 {elevation_deg:.2}°，必须在 -90°～90° 之间"
            ),
            Self::SpeakerDistanceOutOfRange { role, distance_m } => write!(
                f,
                "扬声器「{role}」监听距离为 {distance_m:.2} 米，必须在 {MIN_SPEAKER_DISTANCE_M:.2}～{MAX_SPEAKER_DISTANCE_M:.2} 米之间"
            ),
            Self::InvalidTolerance { field, value } => {
                write!(f, "容差参数「{field}」为 {value:.2}，必须为非负有限数值")
            }
            Self::DuplicateSpeakerRole { role } => {
                write!(f, "扬声器布局中存在重复声道角色「{role}」")
            }
            Self::MissingSpeakerRole { layout, role } => {
                write!(f, "布局「{layout}」缺少必需声道「{role}」")
            }
            Self::UnexpectedSpeakerRole { layout, role } => {
                write!(f, "布局「{layout}」包含不属于该规范的声道「{role}」")
            }
            Self::AzimuthDeviationExceeded {
                role,
                actual_deg,
                target_deg,
                tolerance_deg,
            } => write!(
                f,
                "扬声器「{role}」方位角偏差超限：实际 {actual_deg:.1}°，目标 {target_deg:.1}°，允许偏差 ±{tolerance_deg:.1}°"
            ),
            Self::ElevationDeviationExceeded {
                role,
                actual_deg,
                target_deg,
                tolerance_deg,
            } => write!(
                f,
                "扬声器「{role}」仰角偏差超限：实际 {actual_deg:.1}°，目标 {target_deg:.1}°，允许偏差 ±{tolerance_deg:.1}°"
            ),
            Self::SpeakerAngularSeparationTooSmall {
                first_role,
                second_role,
                separation_deg,
                min_separation_deg,
            } => write!(
                f,
                "扬声器「{first_role}」与「{second_role}」空间夹角仅为 {separation_deg:.1}°，低于最小要求 {min_separation_deg:.1}°"
            ),
            Self::SpeakerDistanceSpreadExceeded {
                spread_m,
                max_spread_m,
            } => write!(
                f,
                "主声道扬声器监听距离差为 {spread_m:.2} 米，超过允许上限 {max_spread_m:.2} 米"
            ),
        }
    }
}

impl Error for RoomAcousticsSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WallFace {
    Front,
    Back,
    Left,
    Right,
    Floor,
    Ceiling,
}

impl WallFace {
    pub const ALL: [Self; 6] = [
        Self::Front,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Floor,
        Self::Ceiling,
    ];

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Front => "前墙",
            Self::Back => "后墙",
            Self::Left => "左墙",
            Self::Right => "右墙",
            Self::Floor => "地面",
            Self::Ceiling => "天花板",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomAxis {
    Width,
    Depth,
    Height,
}

impl RoomAxis {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Width => "宽",
            Self::Depth => "深",
            Self::Height => "高",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomAxialMode {
    pub axis: RoomAxis,
    pub order: u32,
    pub frequency_hz: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomPoint {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomGeometry {
    pub width_m: f64,
    pub depth_m: f64,
    pub height_m: f64,
}

impl RoomGeometry {
    pub fn new(width_m: f64, depth_m: f64, height_m: f64) -> Result<Self, RoomAcousticsSpecError> {
        let geometry = Self {
            width_m,
            depth_m,
            height_m,
        };
        geometry.validate()?;
        Ok(geometry)
    }

    pub fn validate(&self) -> Result<(), RoomAcousticsSpecError> {
        validate_dimension("宽度", self.width_m)?;
        validate_dimension("深度", self.depth_m)?;
        validate_dimension("高度", self.height_m)?;
        Ok(())
    }

    pub fn volume_m3(&self) -> Result<f64, RoomAcousticsSpecError> {
        self.validate()?;
        Ok(self.width_m * self.depth_m * self.height_m)
    }

    pub fn face_area_m2(&self, face: WallFace) -> Result<f64, RoomAcousticsSpecError> {
        self.validate()?;
        let area = match face {
            WallFace::Front | WallFace::Back => self.width_m * self.height_m,
            WallFace::Left | WallFace::Right => self.depth_m * self.height_m,
            WallFace::Floor | WallFace::Ceiling => self.width_m * self.depth_m,
        };
        Ok(area)
    }

    pub fn surface_area_m2(&self) -> Result<f64, RoomAcousticsSpecError> {
        self.validate()?;
        Ok(2.0
            * (self.width_m * self.depth_m
                + self.width_m * self.height_m
                + self.depth_m * self.height_m))
    }

    pub fn mean_free_path_m(&self) -> Result<f64, RoomAcousticsSpecError> {
        let volume = self.volume_m3()?;
        let area = self.surface_area_m2()?;
        Ok(4.0 * volume / area)
    }

    pub fn schroeder_frequency_hz(&self, rt60_s: f64) -> Result<f64, RoomAcousticsSpecError> {
        if !rt60_s.is_finite() || rt60_s <= 0.0 {
            return Err(RoomAcousticsSpecError::InvalidRt60 { value_s: rt60_s });
        }
        let volume = self.volume_m3()?;
        Ok(2000.0 * (rt60_s / volume).sqrt())
    }

    pub fn axial_modes_hz(
        &self,
        max_order: u32,
    ) -> Result<Vec<RoomAxialMode>, RoomAcousticsSpecError> {
        self.validate()?;
        if max_order == 0 || max_order > 16 {
            return Err(RoomAcousticsSpecError::InvalidMaxModeOrder { value: max_order });
        }
        let mut modes = Vec::with_capacity((max_order as usize) * 3);
        let axes = [
            (RoomAxis::Width, self.width_m),
            (RoomAxis::Depth, self.depth_m),
            (RoomAxis::Height, self.height_m),
        ];
        for (axis, dim_m) in axes {
            for order in 1..=max_order {
                let frequency_hz = (f64::from(order) * SPEED_OF_SOUND_M_PER_S) / (2.0 * dim_m);
                modes.push(RoomAxialMode {
                    axis,
                    order,
                    frequency_hz,
                });
            }
        }
        modes.sort_by(|a, b| a.frequency_hz.total_cmp(&b.frequency_hz));
        Ok(modes)
    }

    pub fn validate_listener_position(
        &self,
        point: RoomPoint,
        clearance_m: f64,
    ) -> Result<(), RoomAcousticsSpecError> {
        self.validate()?;
        if !clearance_m.is_finite() || clearance_m < 0.0 {
            return Err(RoomAcousticsSpecError::InvalidClearance {
                value_m: clearance_m,
            });
        }
        validate_axis_point("X（宽）", point.x_m, self.width_m, clearance_m)?;
        validate_axis_point("Y（深）", point.y_m, self.depth_m, clearance_m)?;
        validate_axis_point("Z（高）", point.z_m, self.height_m, clearance_m)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SixWallAbsorption {
    pub front: f64,
    pub back: f64,
    pub left: f64,
    pub right: f64,
    pub floor: f64,
    pub ceiling: f64,
}

impl SixWallAbsorption {
    pub fn new(
        front: f64,
        back: f64,
        left: f64,
        right: f64,
        floor: f64,
        ceiling: f64,
    ) -> Result<Self, RoomAcousticsSpecError> {
        let profile = Self {
            front,
            back,
            left,
            right,
            floor,
            ceiling,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn uniform(alpha: f64) -> Result<Self, RoomAcousticsSpecError> {
        Self::new(alpha, alpha, alpha, alpha, alpha, alpha)
    }

    pub const fn control_room_reference() -> Self {
        Self {
            front: 0.35,
            back: 0.55,
            left: 0.30,
            right: 0.30,
            floor: 0.15,
            ceiling: 0.45,
        }
    }

    pub const fn studio_live_room() -> Self {
        Self {
            front: 0.18,
            back: 0.22,
            left: 0.20,
            right: 0.20,
            floor: 0.08,
            ceiling: 0.28,
        }
    }

    pub const fn get(self, face: WallFace) -> f64 {
        match face {
            WallFace::Front => self.front,
            WallFace::Back => self.back,
            WallFace::Left => self.left,
            WallFace::Right => self.right,
            WallFace::Floor => self.floor,
            WallFace::Ceiling => self.ceiling,
        }
    }

    pub fn set(&mut self, face: WallFace, alpha: f64) -> Result<(), RoomAcousticsSpecError> {
        validate_absorption(face.display_name_zh(), alpha)?;
        match face {
            WallFace::Front => self.front = alpha,
            WallFace::Back => self.back = alpha,
            WallFace::Left => self.left = alpha,
            WallFace::Right => self.right = alpha,
            WallFace::Floor => self.floor = alpha,
            WallFace::Ceiling => self.ceiling = alpha,
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), RoomAcousticsSpecError> {
        for face in WallFace::ALL {
            validate_absorption(face.display_name_zh(), self.get(face))?;
        }
        Ok(())
    }

    pub fn equivalent_absorption_area_m2(
        &self,
        geometry: &RoomGeometry,
    ) -> Result<f64, RoomAcousticsSpecError> {
        self.validate()?;
        geometry.validate()?;
        let mut total = 0.0;
        for face in WallFace::ALL {
            let area = geometry.face_area_m2(face)?;
            total += area * self.get(face);
        }
        Ok(total)
    }

    pub fn weighted_average_absorption(
        &self,
        geometry: &RoomGeometry,
    ) -> Result<f64, RoomAcousticsSpecError> {
        let total_absorption = self.equivalent_absorption_area_m2(geometry)?;
        let surface_area = geometry.surface_area_m2()?;
        Ok(total_absorption / surface_area)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OctaveBandAbsorption {
    pub band_hz: u32,
    pub walls: SixWallAbsorption,
    pub air_absorption_m_inv: f64,
}

impl OctaveBandAbsorption {
    pub fn validate(&self) -> Result<(), RoomAcousticsSpecError> {
        if !self.air_absorption_m_inv.is_finite() || self.air_absorption_m_inv < 0.0 {
            return Err(RoomAcousticsSpecError::AirAbsorptionInvalid {
                value: self.air_absorption_m_inv,
            });
        }
        for face in WallFace::ALL {
            let alpha = self.walls.get(face);
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return Err(RoomAcousticsSpecError::BandAbsorptionOutOfRange {
                    band_hz: self.band_hz,
                    face: face.display_name_zh(),
                    value: alpha,
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rt60Formula {
    Sabine,
    Eyring,
}

impl Rt60Formula {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Sabine => "Sabine 公式",
            Self::Eyring => "Eyring 公式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rt60Estimate {
    pub formula: Rt60Formula,
    pub rt60_s: f64,
    pub mean_absorption: f64,
    pub equivalent_absorption_m2: f64,
    pub sabine_high_absorption_warning: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rt60Comparison {
    pub sabine_s: f64,
    pub eyring_s: f64,
    pub mean_absorption: f64,
    pub equivalent_absorption_m2: f64,
    pub critical_distance_m: f64,
    pub sabine_high_absorption_warning: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandRt60Estimate {
    pub band_hz: u32,
    pub sabine_s: f64,
    pub eyring_s: f64,
    pub mean_absorption: f64,
    pub sabine_high_absorption_warning: bool,
}

pub fn estimate_rt60(
    geometry: &RoomGeometry,
    absorption: &SixWallAbsorption,
    formula: Rt60Formula,
    air_absorption_m_inv: f64,
) -> Result<Rt60Estimate, RoomAcousticsSpecError> {
    if !air_absorption_m_inv.is_finite() || air_absorption_m_inv < 0.0 {
        return Err(RoomAcousticsSpecError::AirAbsorptionInvalid {
            value: air_absorption_m_inv,
        });
    }
    let volume = geometry.volume_m3()?;
    let surface_area = geometry.surface_area_m2()?;
    let eq_absorption = absorption.equivalent_absorption_area_m2(geometry)?;
    let mean_absorption = eq_absorption / surface_area;
    let air_term = 4.0 * air_absorption_m_inv * volume;

    let rt60_s = match formula {
        Rt60Formula::Sabine => {
            let denom = eq_absorption + air_term;
            if denom <= 0.0 {
                return Err(RoomAcousticsSpecError::TotalAbsorptionZero);
            }
            SABINE_CONSTANT_METRIC * volume / denom
        }
        Rt60Formula::Eyring => {
            if mean_absorption <= 0.0 && air_term <= 0.0 {
                return Err(RoomAcousticsSpecError::TotalAbsorptionZero);
            }
            if mean_absorption >= 1.0 {
                return Err(RoomAcousticsSpecError::EyringCompleteAbsorption { mean_absorption });
            }
            let wall_term = if mean_absorption > 0.0 {
                -surface_area * (1.0 - mean_absorption).ln()
            } else {
                0.0
            };
            let denom = wall_term + air_term;
            if denom <= 0.0 {
                return Err(RoomAcousticsSpecError::TotalAbsorptionZero);
            }
            SABINE_CONSTANT_METRIC * volume / denom
        }
    };

    Ok(Rt60Estimate {
        formula,
        rt60_s,
        mean_absorption,
        equivalent_absorption_m2: eq_absorption,
        sabine_high_absorption_warning: mean_absorption > SABINE_HIGH_ABSORPTION_THRESHOLD,
    })
}

pub fn estimate_rt60_comparison(
    geometry: &RoomGeometry,
    absorption: &SixWallAbsorption,
    air_absorption_m_inv: f64,
    directivity_q: f64,
) -> Result<Rt60Comparison, RoomAcousticsSpecError> {
    if !directivity_q.is_finite() || directivity_q <= 0.0 {
        return Err(RoomAcousticsSpecError::InvalidDirectivity {
            value: directivity_q,
        });
    }
    let sabine = estimate_rt60(
        geometry,
        absorption,
        Rt60Formula::Sabine,
        air_absorption_m_inv,
    )?;
    let eyring = estimate_rt60(
        geometry,
        absorption,
        Rt60Formula::Eyring,
        air_absorption_m_inv,
    )?;
    let volume = geometry.volume_m3()?;
    let critical_distance_m = 0.057 * (directivity_q * volume / eyring.rt60_s).sqrt();
    Ok(Rt60Comparison {
        sabine_s: sabine.rt60_s,
        eyring_s: eyring.rt60_s,
        mean_absorption: sabine.mean_absorption,
        equivalent_absorption_m2: sabine.equivalent_absorption_m2,
        critical_distance_m,
        sabine_high_absorption_warning: sabine.sabine_high_absorption_warning,
    })
}

pub fn estimate_rt60_bands(
    geometry: &RoomGeometry,
    bands: &[OctaveBandAbsorption],
) -> Result<Vec<BandRt60Estimate>, RoomAcousticsSpecError> {
    geometry.validate()?;
    let mut results = Vec::with_capacity(bands.len());
    for band in bands {
        band.validate()?;
        let sabine = estimate_rt60(
            geometry,
            &band.walls,
            Rt60Formula::Sabine,
            band.air_absorption_m_inv,
        )?;
        let eyring = estimate_rt60(
            geometry,
            &band.walls,
            Rt60Formula::Eyring,
            band.air_absorption_m_inv,
        )?;
        results.push(BandRt60Estimate {
            band_hz: band.band_hz,
            sabine_s: sabine.rt60_s,
            eyring_s: eyring.rt60_s,
            mean_absorption: sabine.mean_absorption,
            sabine_high_absorption_warning: sabine.sabine_high_absorption_warning,
        });
    }
    Ok(results)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutKind {
    Stereo20,
    Surround51,
    Surround71,
    Atmos714,
    Atmos916,
}

impl SpeakerLayoutKind {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0 立体声",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Atmos714 => "7.1.4 全景声",
            Self::Atmos916 => "9.1.6 全景声",
        }
    }

    pub const fn target_positions(self) -> &'static [SpeakerTargetSpec] {
        match self {
            Self::Stereo20 => &TARGETS_STEREO_20,
            Self::Surround51 => &TARGETS_SURROUND_51,
            Self::Surround71 => &TARGETS_SURROUND_71,
            Self::Atmos714 => &TARGETS_ATMOS_714,
            Self::Atmos916 => &TARGETS_ATMOS_916,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    LeftWide,
    RightWide,
    TopFrontLeft,
    TopFrontRight,
    TopMidLeft,
    TopMidRight,
    TopRearLeft,
    TopRearRight,
}

impl SpeakerRole {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Left => "左前 (L)",
            Self::Right => "右前 (R)",
            Self::Center => "中置 (C)",
            Self::Lfe => "低频效果 (LFE)",
            Self::LeftSurround => "左环绕 (Ls)",
            Self::RightSurround => "右环绕 (Rs)",
            Self::LeftRear => "左后环绕 (Lrs)",
            Self::RightRear => "右后环绕 (Rrs)",
            Self::LeftWide => "左宽 (Lw)",
            Self::RightWide => "右宽 (Rw)",
            Self::TopFrontLeft => "顶部左前 (TFL)",
            Self::TopFrontRight => "顶部右前 (TFR)",
            Self::TopMidLeft => "顶部左中 (TML)",
            Self::TopMidRight => "顶部右中 (TMR)",
            Self::TopRearLeft => "顶部左后 (TRL)",
            Self::TopRearRight => "顶部右后 (TRR)",
        }
    }

    pub const fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeakerTargetSpec {
    pub role: SpeakerRole,
    pub target_azimuth_deg: f64,
    pub target_elevation_deg: f64,
}

const TARGETS_STEREO_20: [SpeakerTargetSpec; 2] = [
    SpeakerTargetSpec {
        role: SpeakerRole::Left,
        target_azimuth_deg: -30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Right,
        target_azimuth_deg: 30.0,
        target_elevation_deg: 0.0,
    },
];

const TARGETS_SURROUND_51: [SpeakerTargetSpec; 6] = [
    SpeakerTargetSpec {
        role: SpeakerRole::Left,
        target_azimuth_deg: -30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Right,
        target_azimuth_deg: 30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Center,
        target_azimuth_deg: 0.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Lfe,
        target_azimuth_deg: 0.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::LeftSurround,
        target_azimuth_deg: -110.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::RightSurround,
        target_azimuth_deg: 110.0,
        target_elevation_deg: 0.0,
    },
];

const TARGETS_SURROUND_71: [SpeakerTargetSpec; 8] = [
    SpeakerTargetSpec {
        role: SpeakerRole::Left,
        target_azimuth_deg: -30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Right,
        target_azimuth_deg: 30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Center,
        target_azimuth_deg: 0.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Lfe,
        target_azimuth_deg: 0.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::LeftSurround,
        target_azimuth_deg: -90.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::RightSurround,
        target_azimuth_deg: 90.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::LeftRear,
        target_azimuth_deg: -140.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::RightRear,
        target_azimuth_deg: 140.0,
        target_elevation_deg: 0.0,
    },
];

const TARGETS_ATMOS_714: [SpeakerTargetSpec; 12] = [
    SpeakerTargetSpec {
        role: SpeakerRole::Left,
        target_azimuth_deg: -30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Right,
        target_azimuth_deg: 30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Center,
        target_azimuth_deg: 0.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Lfe,
        target_azimuth_deg: 0.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::LeftSurround,
        target_azimuth_deg: -90.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::RightSurround,
        target_azimuth_deg: 90.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::LeftRear,
        target_azimuth_deg: -140.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::RightRear,
        target_azimuth_deg: 140.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopFrontLeft,
        target_azimuth_deg: -45.0,
        target_elevation_deg: 45.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopFrontRight,
        target_azimuth_deg: 45.0,
        target_elevation_deg: 45.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopRearLeft,
        target_azimuth_deg: -135.0,
        target_elevation_deg: 45.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopRearRight,
        target_azimuth_deg: 135.0,
        target_elevation_deg: 45.0,
    },
];

const TARGETS_ATMOS_916: [SpeakerTargetSpec; 16] = [
    SpeakerTargetSpec {
        role: SpeakerRole::Left,
        target_azimuth_deg: -30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Right,
        target_azimuth_deg: 30.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Center,
        target_azimuth_deg: 0.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::Lfe,
        target_azimuth_deg: 0.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::LeftWide,
        target_azimuth_deg: -60.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::RightWide,
        target_azimuth_deg: 60.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::LeftSurround,
        target_azimuth_deg: -90.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::RightSurround,
        target_azimuth_deg: 90.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::LeftRear,
        target_azimuth_deg: -140.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::RightRear,
        target_azimuth_deg: 140.0,
        target_elevation_deg: 0.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopFrontLeft,
        target_azimuth_deg: -45.0,
        target_elevation_deg: 45.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopFrontRight,
        target_azimuth_deg: 45.0,
        target_elevation_deg: 45.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopMidLeft,
        target_azimuth_deg: -90.0,
        target_elevation_deg: 45.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopMidRight,
        target_azimuth_deg: 90.0,
        target_elevation_deg: 45.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopRearLeft,
        target_azimuth_deg: -135.0,
        target_elevation_deg: 45.0,
    },
    SpeakerTargetSpec {
        role: SpeakerRole::TopRearRight,
        target_azimuth_deg: 135.0,
        target_elevation_deg: 45.0,
    },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeakerPlacement {
    pub role: SpeakerRole,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SpeakerPlacement {
    pub fn validate_bounds(&self) -> Result<(), RoomAcousticsSpecError> {
        let role = self.role.display_name_zh();
        if !self.azimuth_deg.is_finite() {
            return Err(RoomAcousticsSpecError::NonFiniteValue { field: "方位角" });
        }
        if !(-180.0..=180.0).contains(&self.azimuth_deg) {
            return Err(RoomAcousticsSpecError::AzimuthOutOfRange {
                role,
                azimuth_deg: self.azimuth_deg,
            });
        }
        if !self.elevation_deg.is_finite() {
            return Err(RoomAcousticsSpecError::NonFiniteValue { field: "仰角" });
        }
        if !(-90.0..=90.0).contains(&self.elevation_deg) {
            return Err(RoomAcousticsSpecError::ElevationOutOfRange {
                role,
                elevation_deg: self.elevation_deg,
            });
        }
        if !self.distance_m.is_finite() {
            return Err(RoomAcousticsSpecError::NonFiniteValue {
                field: "监听距离"
            });
        }
        if !(MIN_SPEAKER_DISTANCE_M..=MAX_SPEAKER_DISTANCE_M).contains(&self.distance_m) {
            return Err(RoomAcousticsSpecError::SpeakerDistanceOutOfRange {
                role,
                distance_m: self.distance_m,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeakerValidationTolerance {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub min_separation_deg: f64,
    pub max_distance_spread_m: f64,
}

impl SpeakerValidationTolerance {
    pub const fn standard() -> Self {
        Self {
            azimuth_deg: DEFAULT_AZIMUTH_TOLERANCE_DEG,
            elevation_deg: DEFAULT_ELEVATION_TOLERANCE_DEG,
            min_separation_deg: DEFAULT_MIN_SEPARATION_DEG,
            max_distance_spread_m: DEFAULT_MAX_DISTANCE_SPREAD_M,
        }
    }

    pub fn validate(&self) -> Result<(), RoomAcousticsSpecError> {
        if !self.azimuth_deg.is_finite() || self.azimuth_deg < 0.0 {
            return Err(RoomAcousticsSpecError::InvalidTolerance {
                field: "方位角容差",
                value: self.azimuth_deg,
            });
        }
        if !self.elevation_deg.is_finite() || self.elevation_deg < 0.0 {
            return Err(RoomAcousticsSpecError::InvalidTolerance {
                field: "仰角容差",
                value: self.elevation_deg,
            });
        }
        if !self.min_separation_deg.is_finite() || self.min_separation_deg < 0.0 {
            return Err(RoomAcousticsSpecError::InvalidTolerance {
                field: "最小扬声器夹角",
                value: self.min_separation_deg,
            });
        }
        if !self.max_distance_spread_m.is_finite() || self.max_distance_spread_m < 0.0 {
            return Err(RoomAcousticsSpecError::InvalidTolerance {
                field: "最大距离差",
                value: self.max_distance_spread_m,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeakerLayoutReport {
    pub layout: SpeakerLayoutKind,
    pub speaker_count: usize,
    pub max_azimuth_error_deg: f64,
    pub max_elevation_error_deg: f64,
    pub min_angular_separation_deg: f64,
    pub distance_spread_m: f64,
}

pub fn angular_distance_deg(az1_deg: f64, el1_deg: f64, az2_deg: f64, el2_deg: f64) -> f64 {
    let az1 = az1_deg.to_radians();
    let el1 = el1_deg.to_radians();
    let az2 = az2_deg.to_radians();
    let el2 = el2_deg.to_radians();
    let cos_angle = el1.sin() * el2.sin() + el1.cos() * el2.cos() * (az1 - az2).cos();
    cos_angle.clamp(-1.0, 1.0).acos().to_degrees()
}

pub fn shortest_azimuth_diff_deg(actual_deg: f64, target_deg: f64) -> f64 {
    let mut diff = (actual_deg - target_deg) % 360.0;
    if diff > 180.0 {
        diff -= 360.0;
    } else if diff < -180.0 {
        diff += 360.0;
    }
    diff.abs()
}

pub fn validate_speaker_layout(
    layout: SpeakerLayoutKind,
    placements: &[SpeakerPlacement],
    tolerance: SpeakerValidationTolerance,
) -> Result<SpeakerLayoutReport, RoomAcousticsSpecError> {
    tolerance.validate()?;
    let targets = layout.target_positions();
    let mut seen_roles = BTreeSet::new();
    let mut required_roles = BTreeSet::new();
    for target in targets {
        required_roles.insert(target.role);
    }

    for placement in placements {
        placement.validate_bounds()?;
        if !seen_roles.insert(placement.role) {
            return Err(RoomAcousticsSpecError::DuplicateSpeakerRole {
                role: placement.role.display_name_zh(),
            });
        }
        if !required_roles.contains(&placement.role) {
            return Err(RoomAcousticsSpecError::UnexpectedSpeakerRole {
                layout: layout.display_name_zh(),
                role: placement.role.display_name_zh(),
            });
        }
    }

    for target in targets {
        if !seen_roles.contains(&target.role) {
            return Err(RoomAcousticsSpecError::MissingSpeakerRole {
                layout: layout.display_name_zh(),
                role: target.role.display_name_zh(),
            });
        }
    }

    let mut max_azimuth_error_deg = 0.0_f64;
    let mut max_elevation_error_deg = 0.0_f64;
    let mut min_dist = f64::INFINITY;
    let mut max_dist = f64::NEG_INFINITY;
    let mut non_lfe = Vec::with_capacity(placements.len());

    for placement in placements {
        if placement.role.is_lfe() {
            continue;
        }
        non_lfe.push(*placement);
        if placement.distance_m < min_dist {
            min_dist = placement.distance_m;
        }
        if placement.distance_m > max_dist {
            max_dist = placement.distance_m;
        }
        if let Some(target) = targets.iter().find(|item| item.role == placement.role) {
            let az_err =
                shortest_azimuth_diff_deg(placement.azimuth_deg, target.target_azimuth_deg);
            let el_err = (placement.elevation_deg - target.target_elevation_deg).abs();
            if az_err > tolerance.azimuth_deg {
                return Err(RoomAcousticsSpecError::AzimuthDeviationExceeded {
                    role: placement.role.display_name_zh(),
                    actual_deg: placement.azimuth_deg,
                    target_deg: target.target_azimuth_deg,
                    tolerance_deg: tolerance.azimuth_deg,
                });
            }
            if el_err > tolerance.elevation_deg {
                return Err(RoomAcousticsSpecError::ElevationDeviationExceeded {
                    role: placement.role.display_name_zh(),
                    actual_deg: placement.elevation_deg,
                    target_deg: target.target_elevation_deg,
                    tolerance_deg: tolerance.elevation_deg,
                });
            }
            if az_err > max_azimuth_error_deg {
                max_azimuth_error_deg = az_err;
            }
            if el_err > max_elevation_error_deg {
                max_elevation_error_deg = el_err;
            }
        }
    }

    let mut min_angular_separation_deg = 180.0_f64;
    for i in 0..non_lfe.len() {
        for j in (i + 1)..non_lfe.len() {
            let sep = angular_distance_deg(
                non_lfe[i].azimuth_deg,
                non_lfe[i].elevation_deg,
                non_lfe[j].azimuth_deg,
                non_lfe[j].elevation_deg,
            );
            if sep < tolerance.min_separation_deg {
                return Err(RoomAcousticsSpecError::SpeakerAngularSeparationTooSmall {
                    first_role: non_lfe[i].role.display_name_zh(),
                    second_role: non_lfe[j].role.display_name_zh(),
                    separation_deg: sep,
                    min_separation_deg: tolerance.min_separation_deg,
                });
            }
            if sep < min_angular_separation_deg {
                min_angular_separation_deg = sep;
            }
        }
    }

    let distance_spread_m = if non_lfe.is_empty() {
        0.0
    } else {
        max_dist - min_dist
    };
    if distance_spread_m > tolerance.max_distance_spread_m {
        return Err(RoomAcousticsSpecError::SpeakerDistanceSpreadExceeded {
            spread_m: distance_spread_m,
            max_spread_m: tolerance.max_distance_spread_m,
        });
    }

    Ok(SpeakerLayoutReport {
        layout,
        speaker_count: placements.len(),
        max_azimuth_error_deg,
        max_elevation_error_deg,
        min_angular_separation_deg,
        distance_spread_m,
    })
}

fn validate_dimension(field: &'static str, value_m: f64) -> Result<(), RoomAcousticsSpecError> {
    if !value_m.is_finite() {
        return Err(RoomAcousticsSpecError::NonFiniteValue { field });
    }
    if !(MIN_ROOM_DIMENSION_M..=MAX_ROOM_DIMENSION_M).contains(&value_m) {
        return Err(RoomAcousticsSpecError::DimensionOutOfRange {
            field,
            value_m,
            min_m: MIN_ROOM_DIMENSION_M,
            max_m: MAX_ROOM_DIMENSION_M,
        });
    }
    Ok(())
}

fn validate_absorption(face: &'static str, value: f64) -> Result<(), RoomAcousticsSpecError> {
    if !value.is_finite() {
        return Err(RoomAcousticsSpecError::NonFiniteValue { field: face });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(RoomAcousticsSpecError::AbsorptionOutOfRange { face, value });
    }
    Ok(())
}

fn validate_axis_point(
    axis: &'static str,
    value_m: f64,
    limit_m: f64,
    clearance_m: f64,
) -> Result<(), RoomAcousticsSpecError> {
    if !value_m.is_finite() {
        return Err(RoomAcousticsSpecError::NonFiniteValue { field: axis });
    }
    if value_m < clearance_m || value_m > limit_m - clearance_m {
        return Err(RoomAcousticsSpecError::ListenerOutsideRoom {
            axis,
            value_m,
            limit_m,
            clearance_m,
        });
    }
    Ok(())
}
