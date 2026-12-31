pub const W5_MAX_PRIMITIVES: usize = 950;
pub const W4_W5_COMBINED_BUDGET: usize = 2100;
pub const LEDGER_VISIBLE_ROWS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerSeverityFilter {
    All,
    AttentionAndAbove,
    AbnormalAndAbove,
    CriticalOnly,
}

impl LedgerSeverityFilter {
    pub const ALL_OPTIONS: [Self; 4] = [
        Self::All,
        Self::AttentionAndAbove,
        Self::AbnormalAndAbove,
        Self::CriticalOnly,
    ];

    #[must_use]
    pub const fn min_rank(self) -> u8 {
        match self {
            Self::All => 0,
            Self::AttentionAndAbove => 1,
            Self::AbnormalAndAbove => 2,
            Self::CriticalOnly => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LedgerRowSnapshot {
    pub entry_id: u64,
    pub equipment_label_zh: String,
    pub bay_code_zh: String,
    pub severity_label_zh: String,
    pub severity_rank: u8,
    pub defect_label_zh: String,
    pub action_label_zh: String,
    pub peak_charge_pc: f32,
    pub trend_pc_per_day: f32,
    pub due_within_days: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdLedgerViewState {
    pub standard_title_zh: String,
    pub active_filter: LedgerSeverityFilter,
    pub selected_entry_id: Option<u64>,
    pub scroll_offset: usize,
    pub total_monitored_count: u32,
    pub attention_count: u32,
    pub abnormal_count: u32,
    pub critical_count: u32,
    pub rows: Vec<LedgerRowSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdLedgerAction {
    SetSeverityFilter(LedgerSeverityFilter),
    SelectEntry(u64),
    StepScroll(i32),
    ExportComplianceLedger,
    AcknowledgeAlert(u64),
}

#[must_use]
pub fn sanitize_metric(val: f32) -> f32 {
    if val.is_finite() { val.max(0.0) } else { 0.0 }
}

#[must_use]
pub fn sanitize_trend(val: f32) -> f32 {
    if val.is_finite() { val } else { 0.0 }
}

#[must_use]
pub fn filtered_rows(state: &PdLedgerViewState) -> Vec<&LedgerRowSnapshot> {
    let min_rank = state.active_filter.min_rank();
    state
        .rows
        .iter()
        .filter(|row| row.severity_rank >= min_rank)
        .collect()
}

#[must_use]
pub fn max_scroll_offset(total_filtered: usize) -> usize {
    total_filtered.saturating_sub(LEDGER_VISIBLE_ROWS)
}

#[must_use]
pub fn visible_rows(state: &PdLedgerViewState) -> (Vec<&LedgerRowSnapshot>, usize, usize) {
    let filtered = filtered_rows(state);
    let total = filtered.len();
    let max_off = max_scroll_offset(total);
    let offset = state.scroll_offset.min(max_off);
    let end = offset.saturating_add(LEDGER_VISIBLE_ROWS).min(total);
    let slice = filtered[offset..end].to_vec();
    (slice, offset, total)
}

pub fn apply_ledger_action(state: &mut PdLedgerViewState, action: PdLedgerAction) -> bool {
    match action {
        PdLedgerAction::SetSeverityFilter(filter) => {
            state.active_filter = filter;
            state.scroll_offset = 0;
            let filtered = filtered_rows(state);
            if let Some(sel) = state.selected_entry_id {
                if !filtered.iter().any(|r| r.entry_id == sel) {
                    state.selected_entry_id = filtered.first().map(|r| r.entry_id);
                }
            } else {
                state.selected_entry_id = filtered.first().map(|r| r.entry_id);
            }
            false
        }
        PdLedgerAction::SelectEntry(entry_id) => {
            if state.rows.iter().any(|r| r.entry_id == entry_id) {
                state.selected_entry_id = Some(entry_id);
            }
            false
        }
        PdLedgerAction::StepScroll(delta) => {
            let total = filtered_rows(state).len();
            let max_off = max_scroll_offset(total);
            if delta >= 0 {
                let step = delta as usize;
                state.scroll_offset = state.scroll_offset.saturating_add(step).min(max_off);
            } else {
                let step = delta.unsigned_abs() as usize;
                state.scroll_offset = state.scroll_offset.saturating_sub(step);
            }
            false
        }
        PdLedgerAction::ExportComplianceLedger => true,
        PdLedgerAction::AcknowledgeAlert(entry_id) => {
            if let Some(row) = state.rows.iter_mut().find(|r| r.entry_id == entry_id) {
                if row.severity_rank > 0 {
                    row.action_label_zh = String::from("已确认并转入跟踪");
                }
            }
            false
        }
    }
}

#[must_use]
pub fn sample_ledger_state() -> PdLedgerViewState {
    PdLedgerViewState {
        standard_title_zh: String::from("电力设备局部放电绝缘合规台账"),
        active_filter: LedgerSeverityFilter::All,
        selected_entry_id: Some(1002),
        scroll_offset: 0,
        total_monitored_count: 64,
        attention_count: 9,
        abnormal_count: 4,
        critical_count: 2,
        rows: vec![
            LedgerRowSnapshot {
                entry_id: 1001,
                equipment_label_zh: String::from("一号主变压器"),
                bay_code_zh: String::from("二二〇千伏甲间隔"),
                severity_label_zh: String::from("危急"),
                severity_rank: 3,
                defect_label_zh: String::from("内部气隙放电"),
                action_label_zh: String::from("立即停电检修"),
                peak_charge_pc: 1860.4,
                trend_pc_per_day: 64.2,
                due_within_days: 1,
            },
            LedgerRowSnapshot {
                entry_id: 1002,
                equipment_label_zh: String::from("二号主变压器"),
                bay_code_zh: String::from("二二〇千伏乙间隔"),
                severity_label_zh: String::from("异常"),
                severity_rank: 2,
                defect_label_zh: String::from("沿面爬电"),
                action_label_zh: String::from("声电联合复测"),
                peak_charge_pc: 942.8,
                trend_pc_per_day: 21.6,
                due_within_days: 7,
            },
            LedgerRowSnapshot {
                entry_id: 1003,
                equipment_label_zh: String::from("高压开关柜甲组"),
                bay_code_zh: String::from("一一〇千伏丙间隔"),
                severity_label_zh: String::from("危急"),
                severity_rank: 3,
                defect_label_zh: String::from("悬浮电位放电"),
                action_label_zh: String::from("紧急停电消缺"),
                peak_charge_pc: 1420.0,
                trend_pc_per_day: 48.5,
                due_within_days: 2,
            },
            LedgerRowSnapshot {
                entry_id: 1004,
                equipment_label_zh: String::from("高压开关柜乙组"),
                bay_code_zh: String::from("一一〇千伏丁间隔"),
                severity_label_zh: String::from("异常"),
                severity_rank: 2,
                defect_label_zh: String::from("自由金属微粒"),
                action_label_zh: String::from("计划停电排查"),
                peak_charge_pc: 718.5,
                trend_pc_per_day: 14.3,
                due_within_days: 14,
            },
            LedgerRowSnapshot {
                entry_id: 1005,
                equipment_label_zh: String::from("三号干式变压器"),
                bay_code_zh: String::from("三十五千伏戊间隔"),
                severity_label_zh: String::from("注意"),
                severity_rank: 1,
                defect_label_zh: String::from("尖端电晕放电"),
                action_label_zh: String::from("缩短复测周期"),
                peak_charge_pc: 326.0,
                trend_pc_per_day: 5.8,
                due_within_days: 30,
            },
            LedgerRowSnapshot {
                entry_id: 1006,
                equipment_label_zh: String::from("母线电缆终端甲"),
                bay_code_zh: String::from("三十五千伏己间隔"),
                severity_label_zh: String::from("注意"),
                severity_rank: 1,
                defect_label_zh: String::from("内部气隙放电"),
                action_label_zh: String::from("缩短复测周期"),
                peak_charge_pc: 248.6,
                trend_pc_per_day: 3.1,
                due_within_days: 45,
            },
            LedgerRowSnapshot {
                entry_id: 1007,
                equipment_label_zh: String::from("组合电器气室甲"),
                bay_code_zh: String::from("二二〇千伏庚间隔"),
                severity_label_zh: String::from("正常"),
                severity_rank: 0,
                defect_label_zh: String::from("无明显缺陷"),
                action_label_zh: String::from("常规带电巡检"),
                peak_charge_pc: 42.3,
                trend_pc_per_day: 0.4,
                due_within_days: 180,
            },
            LedgerRowSnapshot {
                entry_id: 1008,
                equipment_label_zh: String::from("组合电器气室乙"),
                bay_code_zh: String::from("二二〇千伏辛间隔"),
                severity_label_zh: String::from("正常"),
                severity_rank: 0,
                defect_label_zh: String::from("无明显缺陷"),
                action_label_zh: String::from("常规带电巡检"),
                peak_charge_pc: 31.0,
                trend_pc_per_day: -0.2,
                due_within_days: 180,
            },
            LedgerRowSnapshot {
                entry_id: 1009,
                equipment_label_zh: String::from("四号联络变压器"),
                bay_code_zh: String::from("一一〇千伏壬间隔"),
                severity_label_zh: String::from("注意"),
                severity_rank: 1,
                defect_label_zh: String::from("尖端电晕放电"),
                action_label_zh: String::from("声电联合复测"),
                peak_charge_pc: 295.4,
                trend_pc_per_day: 4.5,
                due_within_days: 30,
            },
            LedgerRowSnapshot {
                entry_id: 1010,
                equipment_label_zh: String::from("馈线电缆终端乙"),
                bay_code_zh: String::from("三十五千伏癸间隔"),
                severity_label_zh: String::from("异常"),
                severity_rank: 2,
                defect_label_zh: String::from("沿面爬电"),
                action_label_zh: String::from("计划停电排查"),
                peak_charge_pc: 612.2,
                trend_pc_per_day: 11.7,
                due_within_days: 10,
            },
        ],
    }
}
