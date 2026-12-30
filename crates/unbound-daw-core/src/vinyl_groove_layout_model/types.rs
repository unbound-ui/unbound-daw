use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiscFormat {
    Inch12,
    Inch10,
    Inch7,
}

impl DiscFormat {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Inch12 => "12in",
            Self::Inch10 => "10in",
            Self::Inch7 => "7in",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiscSpeedRpm {
    Rpm33OneThird,
    Rpm45,
}

impl DiscSpeedRpm {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Rpm33OneThird => "33.333",
            Self::Rpm45 => "45",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiscSide {
    SideA,
    SideB,
}

impl DiscSide {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::SideA => "A",
            Self::SideB => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiscGeometrySpec {
    pub format: DiscFormat,
    pub speed: DiscSpeedRpm,
    pub outer_groove_radius_mm: f64,
    pub inner_groove_radius_mm: f64,
    pub lead_in_margin_mm: f64,
    pub lead_out_margin_mm: f64,
    pub min_land_um: f64,
    pub nominal_groove_width_um: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VinylTrackEntry {
    pub track_id: String,
    pub title: String,
    pub side: DiscSide,
    pub order_index: usize,
    pub duration_sec: f64,
    pub program_rms_dbfs: f64,
    pub low_end_crest_db: f64,
    pub side_energy_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveBandAllocation {
    pub track_id: String,
    pub side: DiscSide,
    pub start_radius_mm: f64,
    pub end_radius_mm: f64,
    pub mean_pitch_lines_per_inch: f64,
    pub mean_linear_velocity_mm_per_sec: f64,
    pub inner_groove_risk_score: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SideLayoutReport {
    pub side: DiscSide,
    pub total_duration_sec: f64,
    pub recommended_max_duration_sec: f64,
    pub utilization_ratio: f64,
    pub remaining_radius_mm: f64,
    pub capacity_warning: Option<CapacityWarningKind>,
    pub bands: Vec<GrooveBandAllocation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapacityWarningKind {
    NearOptimalLimit,
    OverRecommendedTime,
    InnerRadiusBreached,
    TrackOrderInvalid,
}

impl CapacityWarningKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::NearOptimalLimit => "NearOptimalLimit",
            Self::OverRecommendedTime => "OverRecommendedTime",
            Self::InnerRadiusBreached => "InnerRadiusBreached",
            Self::TrackOrderInvalid => "TrackOrderInvalid",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TestPressingCueSheet {
    pub catalog_code: String,
    pub project_title: String,
    pub geometry: DiscGeometrySpec,
    pub side_reports: BTreeMap<DiscSide, SideLayoutReport>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VinylLayoutError {
    InvalidGeometry(&'static str),
    EmptyTrackId,
    DuplicateTrackId(String),
    NonPositiveDuration(String),
    SerializationFailed(&'static str),
}
