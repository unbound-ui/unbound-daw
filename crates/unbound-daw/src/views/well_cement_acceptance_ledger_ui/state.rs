pub const WELL_CEMENT_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const BOREHOLELOG_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const LEDGER_MAX_VISIBLE_ROWS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CementLedgerFilter {
    AllIntervals,
    QualifiedOnly,
    MicroannulusAndPoor,
    ChannelingRejectOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CementLedgerViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CementIntervalRowVm {
    pub interval_id: u64,
    pub zone_label_zh: String,
    pub top_depth_m: f32,
    pub bottom_depth_m: f32,
    pub bond_index: f32,
    pub formation_wave_ratio: f32,
    pub grade_label_zh: String,
    pub grade_rank: u8,
    pub requires_remediation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WellCementAcceptanceLedgerViewState {
    pub well_completion_code: String,
    pub standard_label_zh: String,
    pub filter: CementLedgerFilter,
    pub selected_interval_id: Option<u64>,
    pub checksum_hex: String,
    pub rows: Vec<CementIntervalRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CementLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LedgerSummaryMetrics {
    pub(crate) total_count: usize,
    pub(crate) filtered_count: usize,
    pub(crate) qualified_count: usize,
    pub(crate) remediation_count: usize,
    pub(crate) channeling_count: usize,
    pub(crate) mean_bond_index: f32,
    pub(crate) qualified_percent: f32,
}

pub(crate) fn row_matches_filter(row: &CementIntervalRowVm, filter: CementLedgerFilter) -> bool {
    match filter {
        CementLedgerFilter::AllIntervals => true,
        CementLedgerFilter::QualifiedOnly => row.grade_rank <= 1 && !row.requires_remediation,
        CementLedgerFilter::MicroannulusAndPoor => row.grade_rank >= 2 || row.requires_remediation,
        CementLedgerFilter::ChannelingRejectOnly => row.grade_rank >= 3,
    }
}

pub(crate) fn filtered_rows(
    state: &WellCementAcceptanceLedgerViewState,
) -> Vec<&CementIntervalRowVm> {
    state
        .rows
        .iter()
        .filter(|row| row_matches_filter(row, state.filter))
        .collect()
}

pub(crate) fn compute_summary_metrics(
    state: &WellCementAcceptanceLedgerViewState,
    filtered_len: usize,
) -> LedgerSummaryMetrics {
    let total_count = state.rows.len();
    let mut qualified_count = 0usize;
    let mut remediation_count = 0usize;
    let mut channeling_count = 0usize;
    let mut bond_sum = 0.0f32;
    let mut valid_bond_count = 0usize;

    for row in &state.rows {
        if row.grade_rank <= 1 && !row.requires_remediation {
            qualified_count += 1;
        }
        if row.requires_remediation || row.grade_rank >= 2 {
            remediation_count += 1;
        }
        if row.grade_rank >= 3 {
            channeling_count += 1;
        }
        if row.bond_index.is_finite() {
            bond_sum += row.bond_index.clamp(0.0, 1.0);
            valid_bond_count += 1;
        }
    }

    let mean_bond_index = if valid_bond_count > 0 {
        bond_sum / (valid_bond_count as f32)
    } else {
        0.0
    };
    let qualified_percent = if total_count > 0 {
        ((qualified_count as f32) * 100.0) / (total_count as f32)
    } else {
        0.0
    };

    LedgerSummaryMetrics {
        total_count,
        filtered_count: filtered_len,
        qualified_count,
        remediation_count,
        channeling_count,
        mean_bond_index,
        qualified_percent,
    }
}

pub fn sample_well_cement_ledger_state() -> WellCementAcceptanceLedgerViewState {
    WellCementAcceptanceLedgerViewState {
        well_completion_code: String::from("川南页岩气水平井-完井固井验收-2026-08"),
        standard_label_zh: String::from("行业评价规范：石油固井质量评价方法与双界面验收规程"),
        filter: CementLedgerFilter::AllIntervals,
        selected_interval_id: Some(104),
        checksum_hex: String::from("9A4F7C12E805B3D1"),
        rows: vec![
            CementIntervalRowVm {
                interval_id: 101,
                zone_label_zh: String::from("龙马溪组上部封盖层"),
                top_depth_m: 3120.0,
                bottom_depth_m: 3185.0,
                bond_index: 0.94,
                formation_wave_ratio: 0.89,
                grade_label_zh: String::from("优质封隔"),
                grade_rank: 0,
                requires_remediation: false,
            },
            CementIntervalRowVm {
                interval_id: 102,
                zone_label_zh: String::from("龙马溪组一亚段主力储层"),
                top_depth_m: 3185.0,
                bottom_depth_m: 3260.0,
                bond_index: 0.88,
                formation_wave_ratio: 0.84,
                grade_label_zh: String::from("优质封隔"),
                grade_rank: 0,
                requires_remediation: false,
            },
            CementIntervalRowVm {
                interval_id: 103,
                zone_label_zh: String::from("龙马溪组二亚段过渡层"),
                top_depth_m: 3260.0,
                bottom_depth_m: 3328.0,
                bond_index: 0.76,
                formation_wave_ratio: 0.73,
                grade_label_zh: String::from("合格封隔"),
                grade_rank: 1,
                requires_remediation: false,
            },
            CementIntervalRowVm {
                interval_id: 104,
                zone_label_zh: String::from("五峰组底部微环隙疑段"),
                top_depth_m: 3328.0,
                bottom_depth_m: 3384.0,
                bond_index: 0.54,
                formation_wave_ratio: 0.42,
                grade_label_zh: String::from("微环隙预警"),
                grade_rank: 2,
                requires_remediation: true,
            },
            CementIntervalRowVm {
                interval_id: 105,
                zone_label_zh: String::from("宝塔组灰岩隔层段"),
                top_depth_m: 3384.0,
                bottom_depth_m: 3445.0,
                bond_index: 0.82,
                formation_wave_ratio: 0.78,
                grade_label_zh: String::from("合格封隔"),
                grade_rank: 1,
                requires_remediation: false,
            },
            CementIntervalRowVm {
                interval_id: 106,
                zone_label_zh: String::from("造斜点套管扶正薄弱段"),
                top_depth_m: 3445.0,
                bottom_depth_m: 3496.0,
                bond_index: 0.24,
                formation_wave_ratio: 0.18,
                grade_label_zh: String::from("窜槽不合格"),
                grade_rank: 3,
                requires_remediation: true,
            },
            CementIntervalRowVm {
                interval_id: 107,
                zone_label_zh: String::from("水平段一号压裂目的层"),
                top_depth_m: 3496.0,
                bottom_depth_m: 3570.0,
                bond_index: 0.91,
                formation_wave_ratio: 0.86,
                grade_label_zh: String::from("优质封隔"),
                grade_rank: 0,
                requires_remediation: false,
            },
            CementIntervalRowVm {
                interval_id: 108,
                zone_label_zh: String::from("水平段二号压裂目的层"),
                top_depth_m: 3570.0,
                bottom_depth_m: 3648.0,
                bond_index: 0.74,
                formation_wave_ratio: 0.70,
                grade_label_zh: String::from("合格封隔"),
                grade_rank: 1,
                requires_remediation: false,
            },
        ],
    }
}
