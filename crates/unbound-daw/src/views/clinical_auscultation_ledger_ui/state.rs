pub const CLINICAL_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const MAX_RENDER_ROWS: usize = 32;

pub const MURMUR_ALERT_THRESHOLD: f32 = 0.25;
pub const WHEEZE_ALERT_THRESHOLD_PCT: f32 = 15.0;
pub const CRACKLE_ALERT_THRESHOLD: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClinicalLedgerFilter {
    AllSites,
    NormalOnly,
    AbnormalOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClinicalLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClinicalLedgerRowVm {
    pub observation_id: u64,
    pub site_label_zh: String,
    pub murmur_ratio: f32,
    pub wheeze_duty_pct: f32,
    pub crackle_count: f32,
    pub severity_label_zh: String,
    pub needs_review: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClinicalAuscultationLedgerViewState {
    pub archive_case_id: String,
    pub filter: ClinicalLedgerFilter,
    pub selected_observation_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<ClinicalLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClinicalLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowSeverityTone {
    Normal,
    Warning,
    Critical,
}

pub fn sanitize_non_negative(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

pub fn sanitize_percent(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

pub fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

pub fn filter_matches(row: &ClinicalLedgerRowVm, filter: ClinicalLedgerFilter) -> bool {
    match filter {
        ClinicalLedgerFilter::AllSites => true,
        ClinicalLedgerFilter::NormalOnly => !row.needs_review,
        ClinicalLedgerFilter::AbnormalOnly => row.needs_review,
    }
}

pub fn classify_row_tone(row: &ClinicalLedgerRowVm) -> RowSeverityTone {
    if !row.needs_review {
        return RowSeverityTone::Normal;
    }
    let murmur = sanitize_non_negative(row.murmur_ratio);
    let wheeze = sanitize_percent(row.wheeze_duty_pct);
    let crackle = sanitize_non_negative(row.crackle_count);
    let critical_label = row.severity_label_zh.contains("优先")
        || row.severity_label_zh.contains("预警")
        || row.severity_label_zh.contains("危急");
    if critical_label || murmur >= 0.45 || wheeze >= 35.0 || crackle >= 5.0 {
        RowSeverityTone::Critical
    } else {
        RowSeverityTone::Warning
    }
}
