use std::collections::VecDeque;

use crate::views::a11y_focus_orchestrator::types::{FocusControlRole, FocusWorkspace};

pub const MAX_ANNOUNCEMENT_HISTORY: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnouncePoliteness {
    Polite,
    Assertive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveAnnouncement {
    pub sequence: u64,
    pub politeness: AnnouncePoliteness,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveAnnounceQueue {
    next_sequence: u64,
    entries: VecDeque<LiveAnnouncement>,
}

impl Default for LiveAnnounceQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveAnnounceQueue {
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_sequence: 1,
            entries: VecDeque::with_capacity(MAX_ANNOUNCEMENT_HISTORY),
        }
    }

    pub fn push(&mut self, politeness: AnnouncePoliteness, message: String) -> u64 {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        if self.entries.len() >= MAX_ANNOUNCEMENT_HISTORY {
            let _ = self.entries.pop_front();
        }
        self.entries.push_back(LiveAnnouncement {
            sequence: seq,
            politeness,
            message,
        });
        seq
    }

    #[must_use]
    pub fn latest(&self) -> Option<&LiveAnnouncement> {
        self.entries.back()
    }

    #[must_use]
    pub fn latest_message(&self) -> Option<&str> {
        self.entries.back().map(|entry| entry.message.as_str())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn history(&self) -> &VecDeque<LiveAnnouncement> {
        &self.entries
    }

    pub fn announce_workspace_jump(
        &mut self,
        workspace: FocusWorkspace,
        node_label: &str,
        role: FocusControlRole,
    ) -> u64 {
        self.push(
            AnnouncePoliteness::Polite,
            format!(
                "已切换至{}，当前焦点：{}（{}）",
                workspace.label(),
                node_label,
                role.label()
            ),
        )
    }

    pub fn announce_focus_move(
        &mut self,
        workspace: FocusWorkspace,
        node_label: &str,
        role: FocusControlRole,
    ) -> u64 {
        self.push(
            AnnouncePoliteness::Polite,
            format!(
                "已聚焦{}中的{}（{}）",
                workspace.label(),
                node_label,
                role.label()
            ),
        )
    }

    pub fn announce_numeric_step(
        &mut self,
        node_label: &str,
        formatted_value: &str,
        fine: bool,
    ) -> u64 {
        let mode_label = if fine { "精细微调" } else { "步进调节" };
        self.push(
            AnnouncePoliteness::Polite,
            format!("已{mode_label}{node_label}至 {formatted_value}"),
        )
    }

    pub fn announce_modal_enter(&mut self, modal_title: &str, focused_label: &str) -> u64 {
        self.push(
            AnnouncePoliteness::Assertive,
            format!("已打开{modal_title}，焦点已锁定至{focused_label}，按返回键可退出"),
        )
    }

    pub fn announce_modal_exit(
        &mut self,
        modal_title: &str,
        restored_workspace: FocusWorkspace,
        restored_label: Option<&str>,
    ) -> u64 {
        let msg = if let Some(label) = restored_label {
            format!(
                "已关闭{modal_title}，焦点已恢复至{}中的{label}",
                restored_workspace.label()
            )
        } else {
            format!("已关闭{modal_title}，已返回{}", restored_workspace.label())
        };
        self.push(AnnouncePoliteness::Assertive, msg)
    }

    pub fn announce_text_input_guard(&mut self, node_label: &str) -> u64 {
        self.push(
            AnnouncePoliteness::Polite,
            format!("正在编辑{node_label}，已暂停单键快捷操作"),
        )
    }
}
