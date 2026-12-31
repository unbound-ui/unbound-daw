use crate::views::studio_theme::DawThemeId;

use super::copy::lookup_copy;

pub const BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS: usize = 950;
pub const W4_BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS: usize = 1150;
pub const BRIDGE_SHM_COMBINED_MAX_DRAW_CMDS: usize = 2100;
pub const MAX_VISIBLE_LEDGER_ROWS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyLedgerFilter {
    All,
    OpenAlerts,
    HighRiskOnly,
    VerifiedClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerMemberKind {
    StayCable,
    MainGirder,
    Pylon,
    Anchorage,
    DeckSlab,
}

impl LedgerMemberKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StayCable => lookup_copy("kind_stay_cable"),
            Self::MainGirder => lookup_copy("kind_main_girder"),
            Self::Pylon => lookup_copy("kind_pylon"),
            Self::Anchorage => lookup_copy("kind_anchorage"),
            Self::DeckSlab => lookup_copy("kind_deck_slab"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerConditionGrade {
    GradeOne,
    GradeTwo,
    GradeThree,
    GradeFour,
    GradeFive,
}

impl LedgerConditionGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GradeOne => lookup_copy("grade_one"),
            Self::GradeTwo => lookup_copy("grade_two"),
            Self::GradeThree => lookup_copy("grade_three"),
            Self::GradeFour => lookup_copy("grade_four"),
            Self::GradeFive => lookup_copy("grade_five"),
        }
    }

    pub fn is_alert_level(self) -> bool {
        self >= Self::GradeThree
    }

    pub fn is_high_risk(self) -> bool {
        self >= Self::GradeFour
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerActionStatus {
    Scheduled,
    InProgress,
    VerifiedClosed,
    Deferred,
}

impl LedgerActionStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Scheduled => lookup_copy("status_scheduled"),
            Self::InProgress => lookup_copy("status_progress"),
            Self::VerifiedClosed => lookup_copy("status_closed"),
            Self::Deferred => lookup_copy("status_deferred"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SafetyLedgerViewport {
    pub width: f32,
    pub height: f32,
}

impl SafetyLedgerViewport {
    pub const DEFAULT: Self = Self {
        width: 1280.0,
        height: 760.0,
    };

    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyLedgerViewState {
    pub theme_id: DawThemeId,
    pub bridge_name: String,
    pub total_members: usize,
    pub open_alert_count: usize,
    pub mean_health_score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyLedgerRowVm {
    pub member_id: String,
    pub member_kind: LedgerMemberKind,
    pub span_label: String,
    pub cumulative_wire_breaks: u32,
    pub total_wires: u32,
    pub latest_b_value: f64,
    pub health_score: f64,
    pub condition_grade: LedgerConditionGrade,
    pub action_status: LedgerActionStatus,
}

impl SafetyLedgerRowVm {
    pub fn is_open_alert(&self) -> bool {
        self.condition_grade.is_alert_level()
            && self.action_status != LedgerActionStatus::VerifiedClosed
    }

    pub fn matches_filter(&self, filter: SafetyLedgerFilter) -> bool {
        match filter {
            SafetyLedgerFilter::All => true,
            SafetyLedgerFilter::OpenAlerts => self.is_open_alert(),
            SafetyLedgerFilter::HighRiskOnly => self.condition_grade.is_high_risk(),
            SafetyLedgerFilter::VerifiedClosed => {
                self.action_status == LedgerActionStatus::VerifiedClosed
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyLedgerPanelState {
    pub summary: SafetyLedgerViewState,
    pub viewport: SafetyLedgerViewport,
    pub filter: SafetyLedgerFilter,
    pub selected_member_id: Option<String>,
    pub checksum_hex: String,
    pub rows: Vec<SafetyLedgerRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafetyLedgerRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}

impl SafetyLedgerPanelState {
    pub fn filtered_rows(&self) -> Vec<&SafetyLedgerRowVm> {
        self.rows
            .iter()
            .filter(|row| row.matches_filter(self.filter))
            .collect()
    }

    pub fn total_wire_breaks(&self) -> u64 {
        self.rows
            .iter()
            .map(|row| u64::from(row.cumulative_wire_breaks))
            .sum()
    }

    pub fn open_alert_rows_count(&self) -> usize {
        if self.rows.is_empty() {
            self.summary.open_alert_count
        } else {
            self.rows.iter().filter(|row| row.is_open_alert()).count()
        }
    }

    pub fn effective_total_members(&self) -> usize {
        if self.rows.is_empty() {
            self.summary.total_members
        } else {
            self.rows.len()
        }
    }

    pub fn effective_mean_health(&self) -> f64 {
        if self.rows.is_empty() {
            if self.summary.mean_health_score.is_finite() {
                self.summary.mean_health_score.clamp(0.0, 100.0)
            } else {
                0.0
            }
        } else {
            let mut sum = 0.0_f64;
            let mut count = 0usize;
            for row in &self.rows {
                if row.health_score.is_finite() {
                    sum += row.health_score.clamp(0.0, 100.0);
                    count += 1;
                }
            }
            if count == 0 { 0.0 } else { sum / count as f64 }
        }
    }

    pub fn sample_demo_state(theme_id: DawThemeId) -> Self {
        let rows = vec![
            SafetyLedgerRowVm {
                member_id: String::from("SC-N01"),
                member_kind: LedgerMemberKind::StayCable,
                span_label: String::from("北塔上游首跨"),
                cumulative_wire_breaks: 0,
                total_wires: 187,
                latest_b_value: 2.14,
                health_score: 94.2,
                condition_grade: LedgerConditionGrade::GradeOne,
                action_status: LedgerActionStatus::VerifiedClosed,
            },
            SafetyLedgerRowVm {
                member_id: String::from("SC-N08"),
                member_kind: LedgerMemberKind::StayCable,
                span_label: String::from("北塔中跨长索"),
                cumulative_wire_breaks: 2,
                total_wires: 187,
                latest_b_value: 1.52,
                health_score: 79.6,
                condition_grade: LedgerConditionGrade::GradeTwo,
                action_status: LedgerActionStatus::Scheduled,
            },
            SafetyLedgerRowVm {
                member_id: String::from("SC-N14"),
                member_kind: LedgerMemberKind::StayCable,
                span_label: String::from("北塔中跨长索"),
                cumulative_wire_breaks: 4,
                total_wires: 187,
                latest_b_value: 1.24,
                health_score: 64.8,
                condition_grade: LedgerConditionGrade::GradeThree,
                action_status: LedgerActionStatus::InProgress,
            },
            SafetyLedgerRowVm {
                member_id: String::from("SC-S19"),
                member_kind: LedgerMemberKind::StayCable,
                span_label: String::from("南塔边跨锚索"),
                cumulative_wire_breaks: 7,
                total_wires: 187,
                latest_b_value: 1.02,
                health_score: 51.3,
                condition_grade: LedgerConditionGrade::GradeFour,
                action_status: LedgerActionStatus::InProgress,
            },
            SafetyLedgerRowVm {
                member_id: String::from("SC-S22"),
                member_kind: LedgerMemberKind::StayCable,
                span_label: String::from("南塔主跨端索"),
                cumulative_wire_breaks: 11,
                total_wires: 187,
                latest_b_value: 0.84,
                health_score: 36.5,
                condition_grade: LedgerConditionGrade::GradeFive,
                action_status: LedgerActionStatus::Scheduled,
            },
            SafetyLedgerRowVm {
                member_id: String::from("MG-C04"),
                member_kind: LedgerMemberKind::MainGirder,
                span_label: String::from("主跨钢混箱梁"),
                cumulative_wire_breaks: 0,
                total_wires: 120,
                latest_b_value: 1.36,
                health_score: 68.4,
                condition_grade: LedgerConditionGrade::GradeThree,
                action_status: LedgerActionStatus::Deferred,
            },
            SafetyLedgerRowVm {
                member_id: String::from("PY-N02"),
                member_kind: LedgerMemberKind::Pylon,
                span_label: String::from("北主塔上横梁"),
                cumulative_wire_breaks: 0,
                total_wires: 96,
                latest_b_value: 1.92,
                health_score: 88.7,
                condition_grade: LedgerConditionGrade::GradeOne,
                action_status: LedgerActionStatus::VerifiedClosed,
            },
            SafetyLedgerRowVm {
                member_id: String::from("AN-S03"),
                member_kind: LedgerMemberKind::Anchorage,
                span_label: String::from("南塔索鞍锚固区"),
                cumulative_wire_breaks: 3,
                total_wires: 163,
                latest_b_value: 1.31,
                health_score: 66.2,
                condition_grade: LedgerConditionGrade::GradeThree,
                action_status: LedgerActionStatus::VerifiedClosed,
            },
            SafetyLedgerRowVm {
                member_id: String::from("DS-C09"),
                member_kind: LedgerMemberKind::DeckSlab,
                span_label: String::from("中跨正交桥面板"),
                cumulative_wire_breaks: 0,
                total_wires: 80,
                latest_b_value: 1.78,
                health_score: 82.9,
                condition_grade: LedgerConditionGrade::GradeTwo,
                action_status: LedgerActionStatus::Scheduled,
            },
        ];
        let open_alert_count = rows.iter().filter(|row| row.is_open_alert()).count();
        let mean_health_score =
            rows.iter().map(|row| row.health_score).sum::<f64>() / rows.len() as f64;
        Self {
            summary: SafetyLedgerViewState {
                theme_id,
                bridge_name: String::from("长江三号双塔斜拉桥"),
                total_members: rows.len(),
                open_alert_count,
                mean_health_score,
            },
            viewport: SafetyLedgerViewport::DEFAULT,
            filter: SafetyLedgerFilter::All,
            selected_member_id: Some(String::from("SC-S19")),
            checksum_hex: String::from("0xcbf29ce484222325"),
            rows,
        }
    }
}
