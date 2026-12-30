pub const INTERP_COMPLIANCE_MAX_DRAW_COMMANDS: usize = 950;
pub const INTERP_CONSOLE_MAX_DRAW_COMMANDS: usize = 1150;
pub const INTERP_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const INTERP_COMBINED_HARD_CEILING: usize = 2400;
pub const MAX_VISIBLE_BOOTHS: usize = 32;
pub const MIN_CROSSTALK_ISOLATION_DB: f32 = 70.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplianceViewport {
    pub width: f32,
    pub height: f32,
}

impl ComplianceViewport {
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    #[must_use]
    pub fn sanitized(self) -> Self {
        let width = if self.width.is_finite() {
            self.width.clamp(640.0, 3840.0)
        } else {
            1280.0
        };
        let height = if self.height.is_finite() {
            self.height.clamp(420.0, 2160.0)
        } else {
            800.0
        };
        Self { width, height }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceBadgeLevel {
    Pass,
    Warning,
    Violation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoothComplianceRowVm {
    pub booth_id: u8,
    pub booth_label: String,
    pub leq_8h_dba: f32,
    pub dose_percent: f32,
    pub max_peak_dbspl: f32,
    pub shock_suppressed_count: u32,
    pub relay_latency_ms: f32,
    pub crosstalk_isolation_db: f32,
    pub level: ComplianceBadgeLevel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpComplianceViewState {
    pub session_label: String,
    pub exposure_limit_dba: f32,
    pub shock_limit_dbspl: f32,
    pub latency_budget_ms: f32,
    pub pass_count: usize,
    pub warning_count: usize,
    pub violation_count: usize,
    pub rows: Vec<BoothComplianceRowVm>,
}

impl InterpComplianceViewState {
    #[must_use]
    pub fn empty(session_label: &str) -> Self {
        Self {
            session_label: session_label.to_string(),
            exposure_limit_dba: 85.0,
            shock_limit_dbspl: 105.0,
            latency_budget_ms: 120.0,
            pass_count: 0,
            warning_count: 0,
            violation_count: 0,
            rows: Vec::new(),
        }
    }

    #[must_use]
    pub fn effective_counts(&self) -> (usize, usize, usize) {
        if self.pass_count == 0
            && self.warning_count == 0
            && self.violation_count == 0
            && !self.rows.is_empty()
        {
            let mut pass = 0usize;
            let mut warn = 0usize;
            let mut fail = 0usize;
            for row in &self.rows {
                match row.level {
                    ComplianceBadgeLevel::Pass => pass += 1,
                    ComplianceBadgeLevel::Warning => warn += 1,
                    ComplianceBadgeLevel::Violation => fail += 1,
                }
            }
            (pass, warn, fail)
        } else {
            (self.pass_count, self.warning_count, self.violation_count)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}
