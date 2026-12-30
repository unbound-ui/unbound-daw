use serde::{Deserialize, Serialize};

use super::error::SpatialBedError;

pub const MIN_AZIMUTH_DEG: f64 = -180.0;
pub const MAX_AZIMUTH_DEG: f64 = 180.0;
pub const MIN_ELEVATION_DEG: f64 = -90.0;
pub const MAX_ELEVATION_DEG: f64 = 90.0;
pub const MIN_DISTANCE_M: f64 = 0.25;
pub const MAX_DISTANCE_M: f64 = 30.0;
pub const MIN_SPREAD: f64 = 0.0;
pub const MAX_SPREAD: f64 = 1.0;
pub const MIN_GAIN_LINEAR: f64 = 0.0;
pub const MAX_GAIN_LINEAR: f64 = 4.0;
pub const ALLOWED_LFE_CUTOFF_HZ: [u32; 4] = [60, 80, 100, 120];
pub const DEFAULT_LFE_CUTOFF_HZ: u32 = 80;
pub const MIN_LFE_GAIN_DB: f64 = -24.0;
pub const MAX_LFE_GAIN_DB: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BedLayoutKind {
    Stereo20,
    Surround51,
    Atmos714,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpeakerChannelId {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lss,
    Rss,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltr,
    Rtr,
}

impl SpeakerChannelId {
    pub const fn code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lss => "Lss",
            Self::Rss => "Rss",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }

    pub const fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SphericalPosition {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalPosition {
    pub const fn new_unchecked(azimuth_deg: f64, elevation_deg: f64, distance_m: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
        }
    }

    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance_m: f64,
    ) -> Result<Self, SpatialBedError> {
        let pos = Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
        };
        pos.validate("position")?;
        Ok(pos)
    }

    pub fn validate(&self, field_prefix: &str) -> Result<(), SpatialBedError> {
        validate_finite_in_range(
            &format!("{field_prefix}.azimuth_deg"),
            self.azimuth_deg,
            MIN_AZIMUTH_DEG,
            MAX_AZIMUTH_DEG,
        )?;
        validate_finite_in_range(
            &format!("{field_prefix}.elevation_deg"),
            self.elevation_deg,
            MIN_ELEVATION_DEG,
            MAX_ELEVATION_DEG,
        )?;
        validate_finite_in_range(
            &format!("{field_prefix}.distance_m"),
            self.distance_m,
            MIN_DISTANCE_M,
            MAX_DISTANCE_M,
        )?;
        Ok(())
    }

    pub fn canonicalized(self) -> Self {
        Self {
            azimuth_deg: normalize_zero(self.azimuth_deg),
            elevation_deg: normalize_zero(self.elevation_deg),
            distance_m: normalize_zero(self.distance_m),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CartesianPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl CartesianPosition {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn norm(self) -> f64 {
        self.x.hypot(self.y).hypot(self.z)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeakerSpec {
    pub channel: SpeakerChannelId,
    pub index: usize,
    pub position: SphericalPosition,
    pub is_lfe: bool,
}

const STEREO_20_SPEAKERS: [SpeakerSpec; 2] = [
    SpeakerSpec {
        channel: SpeakerChannelId::L,
        index: 0,
        position: SphericalPosition::new_unchecked(30.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::R,
        index: 1,
        position: SphericalPosition::new_unchecked(-30.0, 0.0, 1.0),
        is_lfe: false,
    },
];

const SURROUND_51_SPEAKERS: [SpeakerSpec; 6] = [
    SpeakerSpec {
        channel: SpeakerChannelId::L,
        index: 0,
        position: SphericalPosition::new_unchecked(30.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::R,
        index: 1,
        position: SphericalPosition::new_unchecked(-30.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::C,
        index: 2,
        position: SphericalPosition::new_unchecked(0.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Lfe,
        index: 3,
        position: SphericalPosition::new_unchecked(0.0, 0.0, 1.0),
        is_lfe: true,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Ls,
        index: 4,
        position: SphericalPosition::new_unchecked(110.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Rs,
        index: 5,
        position: SphericalPosition::new_unchecked(-110.0, 0.0, 1.0),
        is_lfe: false,
    },
];

const ATMOS_714_SPEAKERS: [SpeakerSpec; 12] = [
    SpeakerSpec {
        channel: SpeakerChannelId::L,
        index: 0,
        position: SphericalPosition::new_unchecked(30.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::R,
        index: 1,
        position: SphericalPosition::new_unchecked(-30.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::C,
        index: 2,
        position: SphericalPosition::new_unchecked(0.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Lfe,
        index: 3,
        position: SphericalPosition::new_unchecked(0.0, 0.0, 1.0),
        is_lfe: true,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Lss,
        index: 4,
        position: SphericalPosition::new_unchecked(90.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Rss,
        index: 5,
        position: SphericalPosition::new_unchecked(-90.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Lrs,
        index: 6,
        position: SphericalPosition::new_unchecked(135.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Rrs,
        index: 7,
        position: SphericalPosition::new_unchecked(-135.0, 0.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Ltf,
        index: 8,
        position: SphericalPosition::new_unchecked(45.0, 45.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Rtf,
        index: 9,
        position: SphericalPosition::new_unchecked(-45.0, 45.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Ltr,
        index: 10,
        position: SphericalPosition::new_unchecked(135.0, 45.0, 1.0),
        is_lfe: false,
    },
    SpeakerSpec {
        channel: SpeakerChannelId::Rtr,
        index: 11,
        position: SphericalPosition::new_unchecked(-135.0, 45.0, 1.0),
        is_lfe: false,
    },
];

impl BedLayoutKind {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos714 => 12,
        }
    }

    pub const fn speakers(self) -> &'static [SpeakerSpec] {
        match self {
            Self::Stereo20 => &STEREO_20_SPEAKERS,
            Self::Surround51 => &SURROUND_51_SPEAKERS,
            Self::Atmos714 => &ATMOS_714_SPEAKERS,
        }
    }

    pub fn speaker_at(self, index: usize) -> Option<&'static SpeakerSpec> {
        self.speakers().get(index)
    }

    pub fn find_channel(self, channel: SpeakerChannelId) -> Option<&'static SpeakerSpec> {
        self.speakers().iter().find(|spec| spec.channel == channel)
    }

    pub const fn lfe_channel_index(self) -> Option<usize> {
        match self {
            Self::Stereo20 => None,
            Self::Surround51 | Self::Atmos714 => Some(3),
        }
    }

    pub const fn has_height_layer(self) -> bool {
        matches!(self, Self::Atmos714)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0",
            Self::Surround51 => "5.1",
            Self::Atmos714 => "7.1.4",
        }
    }
}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn validate_finite_in_range(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), SpatialBedError> {
    if !value.is_finite() {
        return Err(SpatialBedError::NonFiniteParameter {
            field: field.to_string(),
        });
    }
    if value < min || value > max {
        return Err(SpatialBedError::OutOfRange {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> f64 {
    let mut wrapped = (azimuth_deg + 180.0).rem_euclid(360.0) - 180.0;
    if (wrapped + 180.0).abs() <= 1e-12 && azimuth_deg > 0.0 {
        wrapped = 180.0;
    }
    normalize_zero(wrapped)
}

pub fn shortest_azimuth_delta_deg(from_deg: f64, to_deg: f64) -> f64 {
    let raw = (to_deg - from_deg + 180.0).rem_euclid(360.0) - 180.0;
    if (raw + 180.0).abs() <= 1e-12 && to_deg >= from_deg {
        180.0
    } else {
        normalize_zero(raw)
    }
}

pub fn spherical_to_unit_cartesian(
    position: SphericalPosition,
) -> Result<CartesianPosition, SpatialBedError> {
    position.validate("position")?;
    let az_rad = position.azimuth_deg.to_radians();
    let el_rad = position.elevation_deg.to_radians();
    let cos_el = el_rad.cos();
    let x = normalize_zero(-cos_el * az_rad.sin());
    let y = normalize_zero(cos_el * az_rad.cos());
    let z = normalize_zero(el_rad.sin());
    Ok(CartesianPosition::new(x, y, z))
}

pub fn spherical_to_cartesian(
    position: SphericalPosition,
) -> Result<CartesianPosition, SpatialBedError> {
    let unit = spherical_to_unit_cartesian(position)?;
    Ok(CartesianPosition::new(
        normalize_zero(unit.x * position.distance_m),
        normalize_zero(unit.y * position.distance_m),
        normalize_zero(unit.z * position.distance_m),
    ))
}

const BOUNDARY_SNAP_EPSILON: f64 = 1e-12;

fn snap_boundary(value: f64, min: f64, max: f64) -> f64 {
    if value < min && (min - value) <= BOUNDARY_SNAP_EPSILON {
        min
    } else if value > max && (value - max) <= BOUNDARY_SNAP_EPSILON {
        max
    } else {
        value
    }
}

pub fn cartesian_to_spherical(
    cartesian: CartesianPosition,
) -> Result<SphericalPosition, SpatialBedError> {
    if !cartesian.x.is_finite() {
        return Err(SpatialBedError::NonFiniteParameter {
            field: "cartesian.x".to_string(),
        });
    }
    if !cartesian.y.is_finite() {
        return Err(SpatialBedError::NonFiniteParameter {
            field: "cartesian.y".to_string(),
        });
    }
    if !cartesian.z.is_finite() {
        return Err(SpatialBedError::NonFiniteParameter {
            field: "cartesian.z".to_string(),
        });
    }
    let horizontal = cartesian.x.hypot(cartesian.y);
    let distance_m = horizontal.hypot(cartesian.z);
    if distance_m <= 1e-15 {
        return Err(SpatialBedError::InvalidCartesianZeroVector);
    }
    let elevation_deg = normalize_zero(
        cartesian
            .z
            .atan2(horizontal)
            .to_degrees()
            .clamp(MIN_ELEVATION_DEG, MAX_ELEVATION_DEG),
    );
    let azimuth_deg = if horizontal <= 1e-15 {
        0.0
    } else {
        normalize_azimuth_deg((-cartesian.x).atan2(cartesian.y).to_degrees())
            .clamp(MIN_AZIMUTH_DEG, MAX_AZIMUTH_DEG)
    };
    let distance_m = normalize_zero(snap_boundary(distance_m, MIN_DISTANCE_M, MAX_DISTANCE_M));
    Ok(SphericalPosition {
        azimuth_deg,
        elevation_deg,
        distance_m,
    })
}
