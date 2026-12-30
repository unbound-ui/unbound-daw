use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const COMPACT_VIEWPORT_COLLAPSE_WIDTH_PX: f64 = 1100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowIslandView {
    ArrangerTrack,
    FolderVca,
    Comping,
    SessionView,
    StepSequencer,
}

impl WorkflowIslandView {
    pub const ALL: [Self; 5] = [
        Self::ArrangerTrack,
        Self::FolderVca,
        Self::Comping,
        Self::SessionView,
        Self::StepSequencer,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ArrangerTrack => "编曲轨",
            Self::FolderVca => "折叠编组",
            Self::Comping => "多轨选轨",
            Self::SessionView => "场景矩阵",
            Self::StepSequencer => "步进音序器",
        }
    }

    pub const fn default_slot(self) -> DockSlotKind {
        match self {
            Self::ArrangerTrack => DockSlotKind::TopStrip,
            Self::FolderVca => DockSlotKind::LeftSidebar,
            Self::Comping => DockSlotKind::BottomDrawer,
            Self::SessionView => DockSlotKind::CenterPrimary,
            Self::StepSequencer => DockSlotKind::BottomDrawer,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockSlotKind {
    TopStrip,
    LeftSidebar,
    CenterPrimary,
    BottomDrawer,
}

impl DockSlotKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::TopStrip => "顶部条带",
            Self::LeftSidebar => "左侧栏",
            Self::CenterPrimary => "主工作区",
            Self::BottomDrawer => "底部抽屉",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimaryWorkspaceMode {
    #[default]
    Arrangement,
    Session,
}

impl PrimaryWorkspaceMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Arrangement => "编曲时间轴",
            Self::Session => "场景矩阵",
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Arrangement => Self::Session,
            Self::Session => Self::Arrangement,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockViewState {
    pub view: WorkflowIslandView,
    pub slot: DockSlotKind,
    pub open: bool,
    pub collapsed_by_compact: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowDockRegistry {
    pub primary_mode: PrimaryWorkspaceMode,
    views: BTreeMap<WorkflowIslandView, DockViewState>,
    compact_viewport: bool,
}

impl Default for WorkflowDockRegistry {
    fn default() -> Self {
        let mut views = BTreeMap::new();
        for view in WorkflowIslandView::ALL {
            let open = matches!(
                view,
                WorkflowIslandView::ArrangerTrack | WorkflowIslandView::FolderVca
            );
            views.insert(
                view,
                DockViewState {
                    view,
                    slot: view.default_slot(),
                    open,
                    collapsed_by_compact: false,
                },
            );
        }
        Self {
            primary_mode: PrimaryWorkspaceMode::Arrangement,
            views,
            compact_viewport: false,
        }
    }
}

impl WorkflowDockRegistry {
    pub fn states(&self) -> Vec<DockViewState> {
        WorkflowIslandView::ALL
            .iter()
            .filter_map(|v| self.views.get(v).copied())
            .collect()
    }

    pub fn is_open(&self, view: WorkflowIslandView) -> bool {
        self.views
            .get(&view)
            .is_some_and(|s| s.open && !s.collapsed_by_compact)
    }

    pub fn is_compact(&self) -> bool {
        self.compact_viewport
    }

    pub fn toggle_primary_mode(&mut self) -> PrimaryWorkspaceMode {
        self.primary_mode = self.primary_mode.toggled();
        if let Some(session_state) = self.views.get_mut(&WorkflowIslandView::SessionView) {
            session_state.open = self.primary_mode == PrimaryWorkspaceMode::Session;
            session_state.collapsed_by_compact = false;
        }
        self.primary_mode
    }

    pub fn set_view_open(&mut self, view: WorkflowIslandView, open: bool) {
        if view == WorkflowIslandView::SessionView {
            self.primary_mode = if open {
                PrimaryWorkspaceMode::Session
            } else {
                PrimaryWorkspaceMode::Arrangement
            };
        }

        let target_slot = view.default_slot();
        if open && target_slot == DockSlotKind::BottomDrawer {
            for other in self.views.values_mut() {
                if other.view != view && other.slot == DockSlotKind::BottomDrawer {
                    other.open = false;
                }
            }
        }

        if let Some(state) = self.views.get_mut(&view) {
            state.open = open;
            if open {
                state.collapsed_by_compact = false;
            }
        }
    }

    pub fn toggle_view(&mut self, view: WorkflowIslandView) -> bool {
        let next = !self.is_open(view);
        self.set_view_open(view, next);
        next
    }

    pub fn apply_viewport_width(&mut self, viewport_width_px: f64) {
        let compact =
            viewport_width_px.is_finite() && viewport_width_px < COMPACT_VIEWPORT_COLLAPSE_WIDTH_PX;
        self.compact_viewport = compact;
        for state in self.views.values_mut() {
            if state.slot == DockSlotKind::LeftSidebar {
                state.collapsed_by_compact = compact && state.open;
            } else {
                state.collapsed_by_compact = false;
            }
        }
    }

    pub fn active_bottom_drawer_view(&self) -> Option<WorkflowIslandView> {
        self.views
            .values()
            .find(|s| s.slot == DockSlotKind::BottomDrawer && s.open && !s.collapsed_by_compact)
            .map(|s| s.view)
    }
}
