pub const DAM_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const DAMSEEP_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const DAMSEEP_HOST_DRAW_LIMIT: usize = 2400;
pub const MAX_RENDER_ROWS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamAlertFilter {
    AllRecords,
    WatchAndAbove,
    AlertAndAbove,
    EmergencyOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamRowTone {
    Normal,
    Watch,
    Alert,
    Emergency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamSafetyLedgerViewState {
    pub station_code_zh: String,
    pub total_records: usize,
    pub unclosed_alerts: usize,
    pub checksum_valid: bool,
    pub visible_rows: Vec<(String, String, String, String, String)>,
}

pub fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

pub fn classify_level_tone(level_text: &str) -> DamRowTone {
    if level_text.contains("应急") || level_text.contains("泄洪") {
        DamRowTone::Emergency
    } else if level_text.contains("警戒") || level_text.contains("结构") {
        DamRowTone::Alert
    } else if level_text.contains("关注") || level_text.contains("渗漏") {
        DamRowTone::Watch
    } else {
        DamRowTone::Normal
    }
}

pub fn count_tones(rows: &[(String, String, String, String, String)]) -> [usize; 4] {
    let mut counts = [0usize; 4];
    for row in rows {
        match classify_level_tone(&row.3) {
            DamRowTone::Normal => counts[0] = counts[0].saturating_add(1),
            DamRowTone::Watch => counts[1] = counts[1].saturating_add(1),
            DamRowTone::Alert => counts[2] = counts[2].saturating_add(1),
            DamRowTone::Emergency => counts[3] = counts[3].saturating_add(1),
        }
    }
    counts
}

pub fn infer_active_filter(rows: &[(String, String, String, String, String)]) -> DamAlertFilter {
    if rows.is_empty() {
        return DamAlertFilter::AllRecords;
    }
    let counts = count_tones(rows);
    if counts[3] > 0 && counts[0] == 0 && counts[1] == 0 && counts[2] == 0 {
        DamAlertFilter::EmergencyOnly
    } else if (counts[2] > 0 || counts[3] > 0) && counts[0] == 0 && counts[1] == 0 {
        DamAlertFilter::AlertAndAbove
    } else if (counts[1] > 0 || counts[2] > 0 || counts[3] > 0) && counts[0] == 0 {
        DamAlertFilter::WatchAndAbove
    } else {
        DamAlertFilter::AllRecords
    }
}
