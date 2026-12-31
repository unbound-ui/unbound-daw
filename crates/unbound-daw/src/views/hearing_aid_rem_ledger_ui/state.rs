pub const HEARING_AID_REM_MAX_DRAW_COMMANDS: usize = 950;
pub const AUDIOMETRY_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const REM_LEDGER_MAX_VISIBLE_ROWS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemLedgerFilter {
    All,
    PassedOnly,
    ExceededOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for RemLedgerViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl RemLedgerViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemLedgerRowVm {
    pub freq_hz: u32,
    pub reug_db: f32,
    pub reig_db: f32,
    pub target_error_db: f32,
    pub within_tolerance: bool,
}

impl RemLedgerRowVm {
    #[must_use]
    pub fn matches_filter(&self, filter: RemLedgerFilter) -> bool {
        match filter {
            RemLedgerFilter::All => true,
            RemLedgerFilter::PassedOnly => self.within_tolerance,
            RemLedgerFilter::ExceededOnly => !self.within_tolerance,
        }
    }

    #[must_use]
    pub fn sanitized_reug_db(&self) -> f32 {
        sanitize_db(self.reug_db)
    }

    #[must_use]
    pub fn sanitized_reig_db(&self) -> f32 {
        sanitize_db(self.reig_db)
    }

    #[must_use]
    pub fn sanitized_target_error_db(&self) -> f32 {
        sanitize_db(self.target_error_db)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HearingAidRemLedgerViewState {
    pub clinic_session_code: String,
    pub who_grade_label_zh: String,
    pub filter: RemLedgerFilter,
    pub checksum_hex: String,
    pub rows: Vec<RemLedgerRowVm>,
}

impl HearingAidRemLedgerViewState {
    #[must_use]
    pub fn filtered_rows(&self) -> Vec<&RemLedgerRowVm> {
        self.rows
            .iter()
            .filter(|row| row.matches_filter(self.filter))
            .collect()
    }

    #[must_use]
    pub fn passed_count(&self) -> usize {
        self.rows.iter().filter(|row| row.within_tolerance).count()
    }

    #[must_use]
    pub fn exceeded_count(&self) -> usize {
        self.rows.iter().filter(|row| !row.within_tolerance).count()
    }

    #[must_use]
    pub fn max_abs_deviation_db(&self) -> f32 {
        let mut peak = 0.0_f32;
        for row in &self.rows {
            let abs_err = row.sanitized_target_error_db().abs();
            if abs_err > peak {
                peak = abs_err;
            }
        }
        peak
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

#[must_use]
pub fn sanitize_db(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-60.0, 120.0)
    } else {
        0.0
    }
}
