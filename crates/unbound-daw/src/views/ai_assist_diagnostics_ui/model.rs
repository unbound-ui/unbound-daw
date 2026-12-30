use std::collections::BTreeSet;

use crate::views::studio_theme::ssot::DawThemeId;

pub const MIX_ADVISOR_UI_PRIMITIVE_BUDGET: usize = 1150;
pub const HEADER_MAX_PRIMITIVES: usize = 140;
pub const CARD_LIST_MAX_PRIMITIVES: usize = 560;
pub const EVIDENCE_MAX_PRIMITIVES: usize = 320;
pub const FOOTER_MAX_PRIMITIVES: usize = 130;
pub const MAX_VISIBLE_CARDS: usize = 8;
pub const MAX_EVIDENCE_LINES_RENDERED: usize = 6;
pub const MAX_DELTAS_RENDERED: usize = 6;

pub const SEVERITY_MASK_INFO: u8 = 0b001;
pub const SEVERITY_MASK_WARN: u8 = 0b010;
pub const SEVERITY_MASK_CRITICAL: u8 = 0b100;
pub const SEVERITY_MASK_ALL: u8 = SEVERITY_MASK_INFO | SEVERITY_MASK_WARN | SEVERITY_MASK_CRITICAL;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterDeltaPreview {
    pub parameter_name: String,
    pub before_value: String,
    pub after_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixAdvisorFindingRow {
    pub finding_id: String,
    pub track_label: String,
    pub title: String,
    pub rationale: String,
    pub severity_rank: u8,
    pub confidence_percent: u8,
    pub delta_count: usize,
    pub evidence_lines: Vec<String>,
    pub parameter_deltas: Vec<ParameterDeltaPreview>,
    pub is_staged: bool,
}

impl MixAdvisorFindingRow {
    #[must_use]
    pub const fn severity_bit(&self) -> u8 {
        match self.severity_rank {
            2.. => SEVERITY_MASK_CRITICAL,
            1 => SEVERITY_MASK_WARN,
            _ => SEVERITY_MASK_INFO,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixAdvisorConsoleViewModel {
    pub selected_finding_id: Option<String>,
    pub severity_filter_mask: u8,
    pub expanded_evidence_ids: BTreeSet<String>,
    pub staged_finding_ids: BTreeSet<String>,
    pub rows: Vec<MixAdvisorFindingRow>,
    pub suppressed_count: usize,
    pub ruleset_version: String,
    pub theme_id: DawThemeId,
}

impl Default for MixAdvisorConsoleViewModel {
    fn default() -> Self {
        Self {
            selected_finding_id: None,
            severity_filter_mask: SEVERITY_MASK_ALL,
            expanded_evidence_ids: BTreeSet::new(),
            staged_finding_ids: BTreeSet::new(),
            rows: Vec::new(),
            suppressed_count: 0,
            ruleset_version: String::from("v1.0.0"),
            theme_id: DawThemeId::Dark,
        }
    }
}

impl MixAdvisorConsoleViewModel {
    #[must_use]
    pub fn visible_indices(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| (self.severity_filter_mask & row.severity_bit()) != 0)
            .map(|(idx, _)| idx)
            .collect()
    }

    #[must_use]
    pub fn visible_rows_capped(&self) -> Vec<(usize, &MixAdvisorFindingRow)> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| (self.severity_filter_mask & row.severity_bit()) != 0)
            .take(MAX_VISIBLE_CARDS)
            .collect()
    }

    #[must_use]
    pub fn hidden_visible_count(&self) -> usize {
        self.visible_indices()
            .len()
            .saturating_sub(MAX_VISIBLE_CARDS)
    }

    #[must_use]
    pub fn selected_row(&self) -> Option<&MixAdvisorFindingRow> {
        if let Some(ref selected_id) = self.selected_finding_id {
            if let Some(row) = self
                .rows
                .iter()
                .find(|row| &row.finding_id == selected_id)
                .filter(|row| (self.severity_filter_mask & row.severity_bit()) != 0)
            {
                return Some(row);
            }
        }
        self.visible_indices()
            .first()
            .and_then(|&idx| self.rows.get(idx))
    }

    #[must_use]
    pub fn is_evidence_expanded(&self, finding_id: &str) -> bool {
        self.expanded_evidence_ids.contains(finding_id)
    }

    #[must_use]
    pub fn count_by_severity(&self, severity_bit: u8) -> usize {
        self.rows
            .iter()
            .filter(|row| row.severity_bit() == severity_bit)
            .count()
    }

    pub fn sync_staged_flags(&mut self) {
        for row in &mut self.rows {
            row.is_staged = self.staged_finding_ids.contains(&row.finding_id);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixAdvisorConsoleEvent {
    SelectFinding(usize),
    ToggleEvidence(usize),
    ToggleStageFinding(usize),
    ToggleSeverityFilter(u8),
    StageAllVisible,
    ClearStaged,
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AiAssistRenderStats {
    pub header_primitives: usize,
    pub card_list_primitives: usize,
    pub evidence_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

pub fn apply_console_event(vm: &mut MixAdvisorConsoleViewModel, event: MixAdvisorConsoleEvent) {
    match event {
        MixAdvisorConsoleEvent::SelectFinding(index) => {
            let visible = vm.visible_indices();
            if let Some(&row_idx) = visible.get(index)
                && let Some(row) = vm.rows.get(row_idx)
            {
                vm.selected_finding_id = Some(row.finding_id.clone());
            }
        }
        MixAdvisorConsoleEvent::ToggleEvidence(index) => {
            let visible = vm.visible_indices();
            if let Some(&row_idx) = visible.get(index)
                && let Some(row) = vm.rows.get(row_idx)
            {
                let id = row.finding_id.clone();
                if !vm.expanded_evidence_ids.remove(&id) {
                    vm.expanded_evidence_ids.insert(id);
                }
            }
        }
        MixAdvisorConsoleEvent::ToggleStageFinding(index) => {
            let visible = vm.visible_indices();
            if let Some(&row_idx) = visible.get(index)
                && let Some(row) = vm.rows.get(row_idx)
            {
                let id = row.finding_id.clone();
                if !vm.staged_finding_ids.remove(&id) {
                    vm.staged_finding_ids.insert(id);
                }
                vm.sync_staged_flags();
            }
        }
        MixAdvisorConsoleEvent::ToggleSeverityFilter(bit) => {
            let masked = bit & SEVERITY_MASK_ALL;
            if masked != 0 {
                vm.severity_filter_mask ^= masked;
                if vm.selected_row().is_none() {
                    vm.selected_finding_id = None;
                }
            }
        }
        MixAdvisorConsoleEvent::StageAllVisible => {
            let visible = vm.visible_indices();
            for row_idx in visible {
                if let Some(row) = vm.rows.get(row_idx) {
                    vm.staged_finding_ids.insert(row.finding_id.clone());
                }
            }
            vm.sync_staged_flags();
        }
        MixAdvisorConsoleEvent::ClearStaged => {
            vm.staged_finding_ids.clear();
            vm.sync_staged_flags();
        }
        MixAdvisorConsoleEvent::SetTheme(theme_id) => {
            vm.theme_id = theme_id;
        }
    }
}

#[must_use]
pub fn sample_console_view_model() -> MixAdvisorConsoleViewModel {
    let rows = vec![
        MixAdvisorFindingRow {
            finding_id: String::from("diag-01"),
            track_label: String::from("主唱轨道"),
            title: String::from("齿音能量过高"),
            rationale: String::from("6.2 kHz 至 8.4 kHz 频段峰值高于人声参考包络 4.8 dB"),
            severity_rank: 2,
            confidence_percent: 94,
            delta_count: 2,
            evidence_lines: vec![
                String::from("频段峰值比：+4.8 dB（阈值 +2.5 dB）"),
                String::from("动态齿音持续时长：占主唱有效段落 21%"),
                String::from("建议插入窄带动态衰减器，中心频率 7.1 kHz"),
            ],
            parameter_deltas: vec![
                ParameterDeltaPreview {
                    parameter_name: String::from("去齿音阈值"),
                    before_value: String::from("-14.0 dB"),
                    after_value: String::from("-21.5 dB"),
                },
                ParameterDeltaPreview {
                    parameter_name: String::from("最大衰减量"),
                    before_value: String::from("2.0 dB"),
                    after_value: String::from("5.5 dB"),
                },
            ],
            is_staged: true,
        },
        MixAdvisorFindingRow {
            finding_id: String::from("diag-02"),
            track_label: String::from("低音与底鼓"),
            title: String::from("低频掩蔽冲突"),
            rationale: String::from("55 Hz 至 95 Hz 区间低音与底鼓能量重叠持续超出安全线"),
            severity_rank: 2,
            confidence_percent: 89,
            delta_count: 2,
            evidence_lines: vec![
                String::from("低频掩蔽指数：0.78（建议低于 0.55）"),
                String::from("底鼓瞬态清晰度下降 3.1 dB"),
            ],
            parameter_deltas: vec![
                ParameterDeltaPreview {
                    parameter_name: String::from("侧链闪避量"),
                    before_value: String::from("0.0 dB"),
                    after_value: String::from("-3.5 dB"),
                },
                ParameterDeltaPreview {
                    parameter_name: String::from("低音高通频率"),
                    before_value: String::from("28 Hz"),
                    after_value: String::from("42 Hz"),
                },
            ],
            is_staged: false,
        },
        MixAdvisorFindingRow {
            finding_id: String::from("diag-03"),
            track_label: String::from("木吉他总线"),
            title: String::from("中低频混浊堆积"),
            rationale: String::from("240 Hz 至 360 Hz 区间宽带共振抬高背景噪声感"),
            severity_rank: 1,
            confidence_percent: 82,
            delta_count: 1,
            evidence_lines: vec![
                String::from("300 Hz 窄带 RMS 较目标曲线高 2.9 dB"),
                String::from("立体声中置能量占比达 79%"),
            ],
            parameter_deltas: vec![ParameterDeltaPreview {
                parameter_name: String::from("参量均衡 300 Hz"),
                before_value: String::from("0.0 dB"),
                after_value: String::from("-2.5 dB"),
            }],
            is_staged: false,
        },
        MixAdvisorFindingRow {
            finding_id: String::from("diag-04"),
            track_label: String::from("母带总线"),
            title: String::from("动态余量偏紧"),
            rationale: String::from("真峰值接近 -0.3 dBTP，建议留出流媒体转码安全空间"),
            severity_rank: 1,
            confidence_percent: 91,
            delta_count: 1,
            evidence_lines: vec![
                String::from("真峰值测量：-0.3 dBTP（建议不高于 -1.0 dBTP）"),
                String::from("响度范围 LRA：4.6 LU"),
            ],
            parameter_deltas: vec![ParameterDeltaPreview {
                parameter_name: String::from("限制器输出上限"),
                before_value: String::from("-0.3 dBTP"),
                after_value: String::from("-1.0 dBTP"),
            }],
            is_staged: false,
        },
        MixAdvisorFindingRow {
            finding_id: String::from("diag-05"),
            track_label: String::from("混响发送"),
            title: String::from("预延迟可适当增加"),
            rationale: String::from("延长预延迟可提升主唱咬字分离度与空间层次"),
            severity_rank: 0,
            confidence_percent: 74,
            delta_count: 1,
            evidence_lines: vec![String::from("当前预延迟：8 ms，建议范围 18 ms 至 28 ms")],
            parameter_deltas: vec![ParameterDeltaPreview {
                parameter_name: String::from("混响预延迟"),
                before_value: String::from("8 ms"),
                after_value: String::from("22 ms"),
            }],
            is_staged: false,
        },
    ];

    let mut expanded_evidence_ids = BTreeSet::new();
    expanded_evidence_ids.insert(String::from("diag-01"));

    let mut staged_finding_ids = BTreeSet::new();
    staged_finding_ids.insert(String::from("diag-01"));

    MixAdvisorConsoleViewModel {
        selected_finding_id: Some(String::from("diag-01")),
        severity_filter_mask: SEVERITY_MASK_ALL,
        expanded_evidence_ids,
        staged_finding_ids,
        rows,
        suppressed_count: 2,
        ruleset_version: String::from("v2.4.0"),
        theme_id: DawThemeId::Dark,
    }
}
