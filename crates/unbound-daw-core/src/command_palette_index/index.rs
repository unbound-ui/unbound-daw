use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::workspace_perspective::{
    ActiveStudioSlotId, CommercialPerspectiveId, DefaultPerspectiveRegistry,
    PerspectiveRegistryPort,
};

use super::matcher::score_palette_query;
use super::shortcuts::{ShortcutConflictReport, audit_shortcut_table};

pub const MAX_RECENT_HISTORY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WorkspacePaneKind {
    LeftBrowser,
    RightInspector,
    BottomDrawer,
    TopPerspectiveBar,
    CommandPalette,
}

impl WorkspacePaneKind {
    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::LeftBrowser => "左侧音色库栏",
            Self::RightInspector => "右侧检查器栏",
            Self::BottomDrawer => "底部工作台抽屉",
            Self::TopPerspectiveBar => "顶部透视导航栏",
            Self::CommandPalette => "全局快捷命令面板",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaletteActionTarget {
    SwitchPerspective(CommercialPerspectiveId),
    OpenStudioSlot(ActiveStudioSlotId),
    TogglePane(WorkspacePaneKind),
    InvokeBuiltinCommand(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteHit {
    pub action_id: String,
    pub title_zh: String,
    pub category_zh: String,
    pub shortcut_hint: String,
    pub score: u32,
    pub target: PaletteActionTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPaletteEntry {
    pub action_id: String,
    pub title_zh: String,
    pub category_zh: String,
    pub shortcut_hint: String,
    pub pinyin_aliases: Vec<String>,
    pub target: PaletteActionTarget,
}

pub trait CommandPaletteQueryPort {
    fn search(&self, query: &str, max_results: usize) -> Vec<PaletteHit>;
    fn record_recent(&mut self, action_id: &str);
    fn audit_shortcut_conflicts(&self) -> ShortcutConflictReport;
}

#[derive(Debug, Clone)]
pub struct CommercialCommandPaletteIndex {
    entries: BTreeMap<String, CommandPaletteEntry>,
    recent_history: Vec<String>,
}

impl Default for CommercialCommandPaletteIndex {
    fn default() -> Self {
        Self::with_default_catalog()
    }
}

impl CommercialCommandPaletteIndex {
    #[must_use]
    pub fn with_default_catalog() -> Self {
        let reg = DefaultPerspectiveRegistry;
        let mut index = Self {
            entries: BTreeMap::new(),
            recent_history: Vec::with_capacity(MAX_RECENT_HISTORY),
        };

        for perspective in CommercialPerspectiveId::ALL {
            let spec = reg.perspective_spec(perspective);
            let aliases = match perspective {
                CommercialPerspectiveId::Arrangement => vec!["bq", "bqzz"],
                CommercialPerspectiveId::Mixing => vec!["hy", "zyhy"],
                CommercialPerspectiveId::Mastering => vec!["md", "mb", "mdjf"],
                CommercialPerspectiveId::Scoring => vec!["pl", "yspl"],
                CommercialPerspectiveId::LivePerformance => vec!["xc", "xcyc"],
            };
            index.register_entry(CommandPaletteEntry {
                action_id: format!("perspective.{}", perspective.code()),
                title_zh: format!("切换透视：{}", spec.title_zh),
                category_zh: "工作区透视".to_owned(),
                shortcut_hint: spec.shortcut_hint.to_owned(),
                pinyin_aliases: aliases.into_iter().map(str::to_owned).collect(),
                target: PaletteActionTarget::SwitchPerspective(perspective),
            });
        }

        for slot in ActiveStudioSlotId::ALL {
            let desc = reg.studio_descriptor(slot);
            let mut aliases = vec![desc.pinyin_initials.to_owned()];
            if desc.pinyin_initials.len() >= 2 {
                aliases.push(desc.pinyin_initials.chars().take(2).collect());
            }
            if desc.pinyin_initials.len() >= 3 {
                aliases.push(desc.pinyin_initials.chars().take(3).collect());
            }
            index.register_entry(CommandPaletteEntry {
                action_id: format!("studio.{}", slot.code()),
                title_zh: desc.title_zh.to_owned(),
                category_zh: desc.primary_domain.display_name_zh().to_owned(),
                shortcut_hint: String::new(),
                pinyin_aliases: aliases,
                target: PaletteActionTarget::OpenStudioSlot(slot),
            });
        }

        let pane_items = [
            (
                "pane.toggle_left_browser",
                "切换左侧音色库栏",
                "Ctrl+Alt+L",
                vec!["zcl", "ysk"],
                WorkspacePaneKind::LeftBrowser,
            ),
            (
                "pane.toggle_right_inspector",
                "切换右侧检查器栏",
                "Ctrl+Alt+R",
                vec!["ycl", "jcq"],
                WorkspacePaneKind::RightInspector,
            ),
            (
                "pane.toggle_bottom_drawer",
                "展开或收起底部工作台抽屉",
                "Ctrl+Alt+B",
                vec!["dbct", "ct"],
                WorkspacePaneKind::BottomDrawer,
            ),
            (
                "pane.toggle_command_palette",
                "打开全局快捷命令面板",
                "Ctrl+K",
                vec!["mlmb", "kjml"],
                WorkspacePaneKind::CommandPalette,
            ),
        ];

        for (action_id, title_zh, shortcut, aliases, pane) in pane_items {
            index.register_entry(CommandPaletteEntry {
                action_id: action_id.to_owned(),
                title_zh: title_zh.to_owned(),
                category_zh: "面板与布局".to_owned(),
                shortcut_hint: shortcut.to_owned(),
                pinyin_aliases: aliases.into_iter().map(str::to_owned).collect(),
                target: PaletteActionTarget::TogglePane(pane),
            });
        }

        let builtin_items = [
            (
                "builtin.reset_default_layout",
                "恢复默认工作区布局",
                "Ctrl+Shift+0",
                vec!["hfmrbj", "czbj"],
                "reset_default_layout",
            ),
            (
                "builtin.save_project",
                "保存当前工程",
                "Ctrl+S",
                vec!["bcgc", "bc"],
                "save_project",
            ),
            (
                "builtin.undo",
                "撤销上一步操作",
                "Ctrl+Z",
                vec!["cx"],
                "undo",
            ),
            ("builtin.redo", "重做操作", "Ctrl+Y", vec!["cz"], "redo"),
            (
                "builtin.cycle_theme",
                "切换外观主题",
                "Ctrl+Shift+T",
                vec!["qhzt", "zt"],
                "cycle_theme",
            ),
        ];

        for (action_id, title_zh, shortcut, aliases, cmd) in builtin_items {
            index.register_entry(CommandPaletteEntry {
                action_id: action_id.to_owned(),
                title_zh: title_zh.to_owned(),
                category_zh: "常用命令".to_owned(),
                shortcut_hint: shortcut.to_owned(),
                pinyin_aliases: aliases.into_iter().map(str::to_owned).collect(),
                target: PaletteActionTarget::InvokeBuiltinCommand(cmd.to_owned()),
            });
        }

        index
    }

    pub fn register_entry(&mut self, entry: CommandPaletteEntry) {
        self.entries.insert(entry.action_id.clone(), entry);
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
    pub fn recent_history(&self) -> &[String] {
        &self.recent_history
    }
}

impl CommandPaletteQueryPort for CommercialCommandPaletteIndex {
    fn search(&self, query: &str, max_results: usize) -> Vec<PaletteHit> {
        if max_results == 0 {
            return Vec::new();
        }
        let mut hits = Vec::with_capacity(self.entries.len());
        for entry in self.entries.values() {
            let recent_rank = self
                .recent_history
                .iter()
                .position(|id| id == &entry.action_id);
            let alias_refs: Vec<&str> = entry.pinyin_aliases.iter().map(String::as_str).collect();
            if let Some(score) = score_palette_query(
                query,
                &entry.title_zh,
                &entry.category_zh,
                &alias_refs,
                &entry.shortcut_hint,
                recent_rank,
            ) {
                hits.push(PaletteHit {
                    action_id: entry.action_id.clone(),
                    title_zh: entry.title_zh.clone(),
                    category_zh: entry.category_zh.clone(),
                    shortcut_hint: entry.shortcut_hint.clone(),
                    score,
                    target: entry.target.clone(),
                });
            }
        }
        hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.action_id.cmp(&b.action_id))
        });
        hits.truncate(max_results);
        hits
    }

    fn record_recent(&mut self, action_id: &str) {
        if !self.entries.contains_key(action_id) {
            return;
        }
        self.recent_history.retain(|id| id != action_id);
        self.recent_history.insert(0, action_id.to_owned());
        if self.recent_history.len() > MAX_RECENT_HISTORY {
            self.recent_history.truncate(MAX_RECENT_HISTORY);
        }
    }

    fn audit_shortcut_conflicts(&self) -> ShortcutConflictReport {
        audit_shortcut_table(
            self.entries
                .values()
                .map(|entry| (entry.action_id.as_str(), entry.shortcut_hint.as_str())),
        )
    }
}
