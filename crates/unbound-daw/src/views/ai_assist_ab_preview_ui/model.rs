use crate::views::ai_assist_ab_preview_ui::copy::{
    COPY_STATUS_COMMIT_BLOCKED, COPY_STATUS_COMMITTED, COPY_STATUS_LOUDNESS_OFF,
    COPY_STATUS_LOUDNESS_ON, COPY_STATUS_READY, COPY_STATUS_RESTORE_BLOCKED, COPY_STATUS_RESTORED,
    COPY_STATUS_SWITCHED_A, COPY_STATUS_SWITCHED_B,
};

pub const MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET: usize = 950;
pub const AB_SWITCH_BAR_BUDGET: usize = 160;
pub const DIFF_TABLE_BUDGET: usize = 380;
pub const TIMELINE_BUDGET: usize = 290;
pub const ACTION_BAR_BUDGET: usize = 120;
pub const COMBINED_W4_BUDGET_ALLOCATION: usize = 1150;
pub const COMBINED_UI_BUDGET_CEILING: usize = 2400;

pub const MAX_VISIBLE_DIFF_ROWS: usize = 10;
pub const MAX_VISIBLE_SNAPSHOT_NODES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MixAbSlotDisplay {
    #[default]
    BaselineA,
    TweakedB,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixAbDiffEntry {
    pub canonical_key: String,
    pub track_label: String,
    pub param_label: String,
    pub before_text: String,
    pub after_text: String,
    pub delta_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixRollbackEntry {
    pub snapshot_id: String,
    pub sequence_no: u64,
    pub label: String,
    pub param_count: usize,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixAbRollbackViewModel {
    pub active_slot: MixAbSlotDisplay,
    pub loudness_match_enabled: bool,
    pub loudness_trim_db: f32,
    pub diff_entries: Vec<MixAbDiffEntry>,
    pub rollback_entries: Vec<MixRollbackEntry>,
    pub selected_snapshot_id: Option<String>,
    pub can_commit_draft: bool,
}

impl Default for MixAbRollbackViewModel {
    fn default() -> Self {
        Self {
            active_slot: MixAbSlotDisplay::BaselineA,
            loudness_match_enabled: true,
            loudness_trim_db: 0.0,
            diff_entries: Vec::new(),
            rollback_entries: Vec::new(),
            selected_snapshot_id: None,
            can_commit_draft: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixAbRollbackEvent {
    SwitchSlot(MixAbSlotDisplay),
    ToggleLoudnessMatch,
    CommitDraft,
    SelectSnapshot(usize),
    RestoreSelectedSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixAbActionOutcome {
    StateChanged {
        status_text: &'static str,
    },
    CommitRequested {
        status_text: &'static str,
    },
    RestoreRequested {
        snapshot_index: usize,
        status_text: &'static str,
    },
    Blocked {
        status_text: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixAbHitTarget {
    SlotBaselineA,
    SlotTweakedB,
    LoudnessMatchToggle,
    DiffRow(usize),
    SnapshotNode(usize),
    CommitDraftButton,
    RestoreSelectedButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AiAssistAbRenderStats {
    pub switch_bar_primitives: usize,
    pub diff_table_primitives: usize,
    pub timeline_primitives: usize,
    pub action_bar_primitives: usize,
    pub total_primitives: usize,
}

impl MixAbRollbackViewModel {
    #[must_use]
    pub fn visible_diff_count(&self) -> usize {
        self.diff_entries.len().min(MAX_VISIBLE_DIFF_ROWS)
    }

    #[must_use]
    pub fn overflow_diff_count(&self) -> usize {
        self.diff_entries
            .len()
            .saturating_sub(MAX_VISIBLE_DIFF_ROWS)
    }

    #[must_use]
    pub fn visible_snapshot_count(&self) -> usize {
        self.rollback_entries.len().min(MAX_VISIBLE_SNAPSHOT_NODES)
    }

    #[must_use]
    pub fn selected_snapshot_index(&self) -> Option<usize> {
        let target = self.selected_snapshot_id.as_deref()?;
        self.rollback_entries
            .iter()
            .position(|entry| entry.snapshot_id == target)
    }

    #[must_use]
    pub fn can_restore_selected(&self) -> bool {
        self.selected_snapshot_index().is_some()
    }

    #[must_use]
    pub fn status_message(&self) -> &'static str {
        if !self.can_commit_draft && !self.can_restore_selected() {
            COPY_STATUS_COMMIT_BLOCKED
        } else {
            COPY_STATUS_READY
        }
    }

    pub fn apply_event(&mut self, event: MixAbRollbackEvent) -> MixAbActionOutcome {
        match event {
            MixAbRollbackEvent::SwitchSlot(slot) => {
                self.active_slot = slot;
                let status_text = match slot {
                    MixAbSlotDisplay::BaselineA => COPY_STATUS_SWITCHED_A,
                    MixAbSlotDisplay::TweakedB => COPY_STATUS_SWITCHED_B,
                };
                MixAbActionOutcome::StateChanged { status_text }
            }
            MixAbRollbackEvent::ToggleLoudnessMatch => {
                self.loudness_match_enabled = !self.loudness_match_enabled;
                let status_text = if self.loudness_match_enabled {
                    COPY_STATUS_LOUDNESS_ON
                } else {
                    COPY_STATUS_LOUDNESS_OFF
                };
                MixAbActionOutcome::StateChanged { status_text }
            }
            MixAbRollbackEvent::CommitDraft => {
                if self.can_commit_draft {
                    MixAbActionOutcome::CommitRequested {
                        status_text: COPY_STATUS_COMMITTED,
                    }
                } else {
                    MixAbActionOutcome::Blocked {
                        status_text: COPY_STATUS_COMMIT_BLOCKED,
                    }
                }
            }
            MixAbRollbackEvent::SelectSnapshot(index) => {
                if let Some(entry) = self.rollback_entries.get(index) {
                    self.selected_snapshot_id = Some(entry.snapshot_id.clone());
                    MixAbActionOutcome::StateChanged {
                        status_text: COPY_STATUS_READY,
                    }
                } else {
                    MixAbActionOutcome::Blocked {
                        status_text: COPY_STATUS_RESTORE_BLOCKED,
                    }
                }
            }
            MixAbRollbackEvent::RestoreSelectedSnapshot => {
                if let Some(snapshot_index) = self.selected_snapshot_index() {
                    MixAbActionOutcome::RestoreRequested {
                        snapshot_index,
                        status_text: COPY_STATUS_RESTORED,
                    }
                } else {
                    MixAbActionOutcome::Blocked {
                        status_text: COPY_STATUS_RESTORE_BLOCKED,
                    }
                }
            }
        }
    }
}

#[must_use]
pub fn sample_demo_view_model() -> MixAbRollbackViewModel {
    let diff_entries = (0..10)
        .map(|idx| {
            let track_num = idx + 1;
            let delta = if idx % 2 == 0 {
                format!("-{:.1} 分贝", (idx as f32 * 0.4) + 0.8)
            } else {
                format!("+{:.1} 分贝", (idx as f32 * 0.3) + 0.5)
            };
            MixAbDiffEntry {
                canonical_key: format!("track_{track_num}:eq:gain_{idx}"),
                track_label: format!("轨道 {track_num}"),
                param_label: match idx % 4 {
                    0 => String::from("低中频衰减"),
                    1 => String::from("空气频段增益"),
                    2 => String::from("压缩阈值"),
                    _ => String::from("齿音抑制深度"),
                },
                before_text: format!("{:.1} 分贝", (idx as f32) - 4.0),
                after_text: format!("{:.1} 分贝", (idx as f32) - 4.8),
                delta_text: delta,
            }
        })
        .collect();

    let rollback_entries = (1..=8)
        .map(|seq| MixRollbackEntry {
            snapshot_id: format!("snap-{seq:02}"),
            sequence_no: seq,
            label: match seq {
                1 => String::from("初始混音基线"),
                2 => String::from("低频单声道收敛"),
                3 => String::from("主唱清晰度微调"),
                4 => String::from("鼓组瞬态平衡"),
                5 => String::from("贝斯遮蔽抑制"),
                6 => String::from("高频齿音控制"),
                7 => String::from("母线余量校准"),
                _ => String::from("最终试听候选"),
            },
            param_count: (seq as usize) * 2 + 4,
            is_current: seq == 8,
        })
        .collect();

    MixAbRollbackViewModel {
        active_slot: MixAbSlotDisplay::TweakedB,
        loudness_match_enabled: true,
        loudness_trim_db: -0.6,
        diff_entries,
        rollback_entries,
        selected_snapshot_id: Some(String::from("snap-06")),
        can_commit_draft: true,
    }
}
