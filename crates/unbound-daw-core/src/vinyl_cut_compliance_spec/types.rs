use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceSeverity {
    Pass,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VinylHazardKind {
    SibilanceAcceleration,
    CurvatureTracingDistortion,
    OutOfPhaseLowEnd,
    VerticalExcursionOverload,
    SideDurationImbalance,
    MissingDeEssMargin,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiaaCurveConstants {
    pub tau1_us: f64,
    pub tau2_us: f64,
    pub tau3_us: f64,
    pub ref_freq_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutComplianceThresholds {
    pub max_hf_acceleration_norm: f32,
    pub max_tracing_distortion_pct: f32,
    pub min_low_end_correlation: f32,
    pub elliptical_crossover_hz: f32,
    pub max_side_duration_delta_sec: f64,
    pub max_inner_velocity_warn_mm_s: f64,
}

impl Default for CutComplianceThresholds {
    fn default() -> Self {
        Self {
            max_hf_acceleration_norm: 0.85,
            max_tracing_distortion_pct: 3.0,
            min_low_end_correlation: 0.25,
            elliptical_crossover_hz: 120.0,
            max_side_duration_delta_sec: 120.0,
            max_inner_velocity_warn_mm_s: 220.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackCutTelemetry {
    pub track_id: String,
    pub side_label: String,
    pub duration_sec: f64,
    pub peak_hf_acceleration_norm: f32,
    pub estimated_tracing_distortion_pct: f32,
    pub sub_bass_correlation: f32,
    pub vertical_excursion_db: f32,
    pub inner_linear_velocity_mm_s: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VinylHazardFinding {
    pub hazard: VinylHazardKind,
    pub severity: ComplianceSeverity,
    pub track_id: Option<String>,
    pub measured_value: f64,
    pub threshold_value: f64,
    pub remediation_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplianceChecklistItem {
    pub code: String,
    pub label_zh: String,
    pub status: ComplianceSeverity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VinylCutComplianceReport {
    pub overall_severity: ComplianceSeverity,
    pub side_durations_sec: BTreeMap<String, f64>,
    pub findings: Vec<VinylHazardFinding>,
    pub ready_for_lacquer_cut: bool,
    pub checklist_items: Vec<ComplianceChecklistItem>,
}
