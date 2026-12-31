pub const MAX_DRAW2D_COMMANDS_W5: usize = 950;
pub const MAX_DRAW2D_COMMANDS_W4_REF: usize = 1150;
pub const COMBINED_DRAW2D_BUDGET_LIMIT: usize = 2400;
pub const MAX_VISIBLE_LEDGER_ROWS: usize = 48;

#[derive(Debug, Clone, PartialEq)]
pub struct IceShelfLedgerViewModel {
    pub shelf_name_zh: String,
    pub total_entries: usize,
    pub unacknowledged_warnings: usize,
    pub cumulative_freshwater_m3: f64,
    pub mean_melt_flux_kg_m2_s: f64,
    pub checksum_valid: bool,
    pub visible_rows: Vec<(String, String, String, String, bool)>,
}

impl Default for IceShelfLedgerViewModel {
    fn default() -> Self {
        Self {
            shelf_name_zh: String::new(),
            total_entries: 0,
            unacknowledged_warnings: 0,
            cumulative_freshwater_m3: 0.0,
            mean_melt_flux_kg_m2_s: 0.0,
            checksum_valid: true,
            visible_rows: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IceShelfLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl IceShelfLedgerRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            rows_rendered: 0,
            within_budget: true,
        }
    }
}
