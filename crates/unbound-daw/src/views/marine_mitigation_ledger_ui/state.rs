pub const MITIGATION_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const CETACEANPAM_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const MAX_RENDER_ROWS: usize = 32;
pub const REF_SEL_CUM_LIMIT_DB: f32 = 185.0;
pub const REF_SPL_PK_LIMIT_DB: f32 = 219.0;
pub const REF_EXCLUSION_RADIUS_METERS: f32 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MitigationLedgerFilter {
    All,
    ShutdownOnly,
    CompliantOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MitigationLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MitigationLedgerRowVm {
    pub event_id: u64,
    pub species_label_zh: String,
    pub estimated_range_meters: f32,
    pub measured_sel_cum_db: f32,
    pub measured_spl_pk_db: f32,
    pub action_label_zh: String,
    pub exceeded: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarineMitigationLedgerViewState {
    pub permit_code: String,
    pub filter: MitigationLedgerFilter,
    pub selected_event_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<MitigationLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MitigationLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

pub fn row_matches_filter(row: &MitigationLedgerRowVm, filter: MitigationLedgerFilter) -> bool {
    match filter {
        MitigationLedgerFilter::All => true,
        MitigationLedgerFilter::ShutdownOnly => row.exceeded,
        MitigationLedgerFilter::CompliantOnly => !row.exceeded,
    }
}

pub fn sanitize_non_negative(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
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

pub fn sanitize_ratio(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
