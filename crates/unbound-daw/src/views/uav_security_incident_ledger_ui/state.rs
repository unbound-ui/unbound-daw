pub const UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const UAVACOUSTIC_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const UAV_INCIDENT_LEDGER_MAX_VISIBLE_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UavLedgerFilter {
    AllIncidents,
    ReviewAndAbove,
    AlertAndAbove,
    CriticalOnly,
}

impl UavLedgerFilter {
    pub const ALL: [Self; 4] = [
        Self::AllIncidents,
        Self::ReviewAndAbove,
        Self::AlertAndAbove,
        Self::CriticalOnly,
    ];

    #[must_use]
    pub fn matches_row(self, row: &UavLedgerRowVm) -> bool {
        let effective_rank = if row.requires_countermeasure {
            row.threat_rank.max(3)
        } else {
            row.threat_rank
        };
        match self {
            Self::AllIncidents => true,
            Self::ReviewAndAbove => effective_rank >= 1,
            Self::AlertAndAbove => effective_rank >= 2,
            Self::CriticalOnly => effective_rank >= 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UavLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for UavLedgerViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl UavLedgerViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UavLedgerRowVm {
    pub incident_id: u64,
    pub sector_label_zh: String,
    pub profile_label_zh: String,
    pub azimuth_deg: f32,
    pub estimated_range_m: f32,
    pub response_sla_seconds: u16,
    pub threat_label_zh: String,
    pub threat_rank: u8,
    pub requires_countermeasure: bool,
}

impl UavLedgerRowVm {
    #[must_use]
    pub fn effective_rank(&self) -> u8 {
        if self.requires_countermeasure {
            self.threat_rank.max(3)
        } else {
            self.threat_rank
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UavSecurityIncidentLedgerViewState {
    pub duty_shift_code: String,
    pub policy_label_zh: String,
    pub filter: UavLedgerFilter,
    pub selected_incident_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<UavLedgerRowVm>,
}

impl Default for UavSecurityIncidentLedgerViewState {
    fn default() -> Self {
        Self {
            duty_shift_code: String::new(),
            policy_label_zh: String::new(),
            filter: UavLedgerFilter::AllIncidents,
            selected_incident_id: None,
            checksum_hex: String::new(),
            rows: Vec::new(),
        }
    }
}

impl UavSecurityIncidentLedgerViewState {
    #[must_use]
    pub fn total_count(&self) -> usize {
        self.rows.len()
    }

    #[must_use]
    pub fn tier_counts(&self) -> (usize, usize, usize, usize) {
        let mut routine = 0usize;
        let mut review = 0usize;
        let mut alert = 0usize;
        let mut critical = 0usize;
        for row in &self.rows {
            match row.effective_rank() {
                0 => routine = routine.saturating_add(1),
                1 => review = review.saturating_add(1),
                2 => alert = alert.saturating_add(1),
                _ => critical = critical.saturating_add(1),
            }
        }
        (routine, review, alert, critical)
    }

    #[must_use]
    pub fn has_critical(&self) -> bool {
        self.rows.iter().any(|row| row.effective_rank() >= 3)
    }

    #[must_use]
    pub fn filtered_rows(&self) -> Vec<&UavLedgerRowVm> {
        self.rows
            .iter()
            .filter(|row| self.filter.matches_row(row))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UavLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl UavLedgerRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        }
    }
}
