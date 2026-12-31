pub const PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const PIPELEAK_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const PIPE_DISPATCH_LEDGER_MAX_VISIBLE_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeDispatchFilter {
    AllEvents,
    InspectAndAbove,
    ExcavationAndAbove,
    EmergencyOnly,
}

impl PipeDispatchFilter {
    pub const ALL: [Self; 4] = [
        Self::AllEvents,
        Self::InspectAndAbove,
        Self::ExcavationAndAbove,
        Self::EmergencyOnly,
    ];

    #[must_use]
    pub fn matches_row(self, row: &PipeDispatchRowVm) -> bool {
        let is_emergency = row.requires_emergency_isolation || row.severity_rank >= 3;
        match self {
            Self::AllEvents => true,
            Self::InspectAndAbove => is_emergency || row.severity_rank >= 1,
            Self::ExcavationAndAbove => is_emergency || row.severity_rank >= 2,
            Self::EmergencyOnly => is_emergency,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PipeDispatchLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for PipeDispatchLedgerViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl PipeDispatchLedgerViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeDispatchRowVm {
    pub event_id: u64,
    pub segment_label_zh: String,
    pub chainage_m: f32,
    pub leak_rate_lpm: f32,
    pub coherence_score: f32,
    pub response_sla_hours: u16,
    pub severity_label_zh: String,
    pub severity_rank: u8,
    pub requires_emergency_isolation: bool,
}

impl PipeDispatchRowVm {
    #[must_use]
    pub fn is_emergency(&self) -> bool {
        self.requires_emergency_isolation || self.severity_rank >= 3
    }

    #[must_use]
    pub fn is_excavation_tier(&self) -> bool {
        !self.is_emergency() && self.severity_rank == 2
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeLeakDispatchLedgerViewState {
    pub patrol_batch_code: String,
    pub standard_label_zh: String,
    pub filter: PipeDispatchFilter,
    pub selected_event_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<PipeDispatchRowVm>,
}

impl Default for PipeLeakDispatchLedgerViewState {
    fn default() -> Self {
        Self {
            patrol_batch_code: String::new(),
            standard_label_zh: String::new(),
            filter: PipeDispatchFilter::AllEvents,
            selected_event_id: None,
            checksum_hex: String::new(),
            rows: Vec::new(),
        }
    }
}

impl PipeLeakDispatchLedgerViewState {
    #[must_use]
    pub fn filtered_rows(&self) -> Vec<&PipeDispatchRowVm> {
        self.rows
            .iter()
            .filter(|row| self.filter.matches_row(row))
            .collect()
    }

    #[must_use]
    pub fn emergency_count(&self) -> usize {
        self.rows.iter().filter(|row| row.is_emergency()).count()
    }

    #[must_use]
    pub fn excavation_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.is_excavation_tier())
            .count()
    }

    #[must_use]
    pub fn total_leak_rate_lpm(&self) -> f32 {
        let mut total = 0.0_f32;
        for row in &self.rows {
            if row.leak_rate_lpm.is_finite() && row.leak_rate_lpm > 0.0 {
                total += row.leak_rate_lpm;
            }
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeDispatchRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl PipeDispatchRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        }
    }
}
