pub const CMP_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const CMP_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const CMP_HOST_DRAW_LIMIT: usize = 2400;
pub const MAX_RENDER_ROWS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CmpDispositionFilter {
    AllWafers,
    ReworkAndHold,
    OpticalHoldOnly,
    ScrapOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CmpWaferDispositionKind {
    Pass,
    ReworkPolish,
    OpticalInspectHold,
    Scrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CmpSemiStateKind {
    Productive,
    Standby,
    Engineering,
    ScheduledDown,
    UnscheduledDown,
    NonScheduled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CmpEndpointBucket {
    EarlyTrigger,
    NominalWindow,
    OverpolishDrift,
    LimitExceeded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmpWaferRow {
    pub wafer_code_zh: String,
    pub scratch_events: u16,
    pub endpoint_delta_ms: i32,
    pub semi_state: CmpSemiStateKind,
    pub disposition: CmpWaferDispositionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmpYieldLedgerViewState {
    pub lot_label_zh: String,
    pub total_wafers: usize,
    pub checksum_valid: bool,
    pub active_filter: CmpDispositionFilter,
    pub semi_state_minutes: [u32; 6],
    pub rows: Vec<CmpWaferRow>,
}

pub fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value >= 320.0 {
        value
    } else {
        fallback
    }
}

pub fn row_matches_filter(row: &CmpWaferRow, filter: CmpDispositionFilter) -> bool {
    match filter {
        CmpDispositionFilter::AllWafers => true,
        CmpDispositionFilter::ReworkAndHold => matches!(
            row.disposition,
            CmpWaferDispositionKind::ReworkPolish
                | CmpWaferDispositionKind::OpticalInspectHold
                | CmpWaferDispositionKind::Scrap
        ),
        CmpDispositionFilter::OpticalHoldOnly => {
            matches!(row.disposition, CmpWaferDispositionKind::OpticalInspectHold)
        }
        CmpDispositionFilter::ScrapOnly => {
            matches!(row.disposition, CmpWaferDispositionKind::Scrap)
        }
    }
}

pub fn count_dispositions(rows: &[CmpWaferRow]) -> [usize; 4] {
    let mut counts = [0usize; 4];
    for row in rows {
        match row.disposition {
            CmpWaferDispositionKind::Pass => counts[0] = counts[0].saturating_add(1),
            CmpWaferDispositionKind::ReworkPolish => counts[1] = counts[1].saturating_add(1),
            CmpWaferDispositionKind::OpticalInspectHold => counts[2] = counts[2].saturating_add(1),
            CmpWaferDispositionKind::Scrap => counts[3] = counts[3].saturating_add(1),
        }
    }
    counts
}

pub fn classify_endpoint_bucket(delta_ms: i32) -> CmpEndpointBucket {
    if delta_ms < -150 {
        CmpEndpointBucket::EarlyTrigger
    } else if delta_ms <= 150 {
        CmpEndpointBucket::NominalWindow
    } else if delta_ms <= 350 {
        CmpEndpointBucket::OverpolishDrift
    } else {
        CmpEndpointBucket::LimitExceeded
    }
}

pub fn count_endpoint_buckets(rows: &[CmpWaferRow]) -> [usize; 4] {
    let mut counts = [0usize; 4];
    for row in rows {
        match classify_endpoint_bucket(row.endpoint_delta_ms) {
            CmpEndpointBucket::EarlyTrigger => counts[0] = counts[0].saturating_add(1),
            CmpEndpointBucket::NominalWindow => counts[1] = counts[1].saturating_add(1),
            CmpEndpointBucket::OverpolishDrift => counts[2] = counts[2].saturating_add(1),
            CmpEndpointBucket::LimitExceeded => counts[3] = counts[3].saturating_add(1),
        }
    }
    counts
}

pub fn compute_yield_percent_tenths(rows: &[CmpWaferRow]) -> u32 {
    if rows.is_empty() {
        return 0;
    }
    let pass_count = count_dispositions(rows)[0] as u64;
    let total = rows.len() as u64;
    let scaled = pass_count.saturating_mul(1000) / total;
    scaled.min(1000) as u32
}

pub fn count_scratch_hold_tasks(rows: &[CmpWaferRow]) -> usize {
    let mut count = 0usize;
    for row in rows {
        if row.scratch_events > 0
            || matches!(
                row.disposition,
                CmpWaferDispositionKind::OpticalInspectHold | CmpWaferDispositionKind::Scrap
            )
        {
            count = count.saturating_add(1);
        }
    }
    count
}
