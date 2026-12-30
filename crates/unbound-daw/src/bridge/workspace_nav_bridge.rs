use std::fmt;

use serde::{Deserialize, Serialize};
use unbound_daw_core::adaptive_layout_solver::{
    AdaptiveLayoutSolverPort, AdaptiveViewportInput, CommercialAdaptiveLayoutSolver,
    SolvedWorkspaceGrid, StudioSlotViewportBudget, sanitize_scale_factor,
};
use unbound_daw_core::command_palette_index::{
    CommandPaletteQueryPort, CommercialCommandPaletteIndex, PaletteActionTarget, PaletteHit,
    ShortcutConflictReport, WorkspacePaneKind,
};
use unbound_daw_core::workspace_perspective::{
    ActiveStudioSlotId, CommercialPerspectiveId, DefaultPerspectiveRegistry, DrawerDomainId,
    PerspectiveRegistryPort, WorkspacePerspectiveState, decode_workspace_perspective_json,
    encode_workspace_perspective_json,
};

pub const DEFAULT_VIEWPORT_WIDTH_PX: f32 = 1920.0;
pub const DEFAULT_VIEWPORT_HEIGHT_PX: f32 = 1080.0;
pub const DEFAULT_SCALE_FACTOR: f32 = 1.0;
pub const MAX_NAV_UNDO_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceNavBridgeError {
    InvalidViewport { width_px: u32, height_px: u32 },
    UnknownAction { action_id: String },
    UnknownLegacyDrawerKey { key: u64 },
    UndoStackEmpty,
    Persistence { message: String },
}

impl fmt::Display for WorkspaceNavBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidViewport {
                width_px,
                height_px,
            } => write!(
                f,
                "视口尺寸无效（宽 {width_px} × 高 {height_px}），必须为有限正值"
            ),
            Self::UnknownAction { action_id } => {
                write!(f, "未找到对应的导航命令：{action_id}")
            }
            Self::UnknownLegacyDrawerKey { key } => {
                write!(f, "未找到遗留抽屉键 0x{key:X} 对应的工作台槽位")
            }
            Self::UndoStackEmpty => write!(f, "当前没有可撤销的工作区导航快照"),
            Self::Persistence { message } => {
                write!(f, "工作区导航状态持久化失败：{message}")
            }
        }
    }
}

impl std::error::Error for WorkspaceNavBridgeError {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceNavSnapshot {
    pub revision: u64,
    pub state: WorkspacePerspectiveState,
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
    pub scale_factor: f32,
    pub grid: SolvedWorkspaceGrid,
    pub budget: StudioSlotViewportBudget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteExecutionOutcome {
    SwitchedPerspective {
        perspective: CommercialPerspectiveId,
        slot: ActiveStudioSlotId,
        notice_zh: String,
    },
    OpenedStudioSlot {
        slot: ActiveStudioSlotId,
        domain: DrawerDomainId,
        notice_zh: String,
    },
    ToggledPane {
        pane: WorkspacePaneKind,
        visible: bool,
        notice_zh: String,
    },
    BuiltinCommandRequested {
        command: String,
        notice_zh: String,
    },
}

#[derive(Debug, Clone)]
pub struct WorkspaceNavBridge {
    registry: DefaultPerspectiveRegistry,
    solver: CommercialAdaptiveLayoutSolver,
    palette: CommercialCommandPaletteIndex,
    state: WorkspacePerspectiveState,
    viewport_width_px: f32,
    viewport_height_px: f32,
    scale_factor: f32,
    command_palette_open: bool,
    last_grid: SolvedWorkspaceGrid,
    last_budget: StudioSlotViewportBudget,
    undo_stack: Vec<WorkspaceNavSnapshot>,
    revision: u64,
    status_notice_zh: String,
}

impl Default for WorkspaceNavBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkspaceNavBridge {
    #[must_use]
    pub fn new() -> Self {
        let registry = DefaultPerspectiveRegistry;
        let solver = CommercialAdaptiveLayoutSolver;
        let palette = CommercialCommandPaletteIndex::with_default_catalog();
        let state = WorkspacePerspectiveState::default();
        let (last_grid, last_budget) = Self::solve_pair(
            &solver,
            &state,
            DEFAULT_VIEWPORT_WIDTH_PX,
            DEFAULT_VIEWPORT_HEIGHT_PX,
            DEFAULT_SCALE_FACTOR,
        );
        Self {
            registry,
            solver,
            palette,
            state,
            viewport_width_px: DEFAULT_VIEWPORT_WIDTH_PX,
            viewport_height_px: DEFAULT_VIEWPORT_HEIGHT_PX,
            scale_factor: DEFAULT_SCALE_FACTOR,
            command_palette_open: false,
            last_grid,
            last_budget,
            undo_stack: Vec::with_capacity(MAX_NAV_UNDO_DEPTH),
            revision: 0,
            status_notice_zh: "已就绪：编曲制作工作区".to_owned(),
        }
    }

    pub fn from_state(
        state: WorkspacePerspectiveState,
        width_px: f32,
        height_px: f32,
        scale_factor: f32,
    ) -> Result<Self, WorkspaceNavBridgeError> {
        Self::validate_viewport(width_px, height_px)?;
        let normalized = state.normalized();
        let scale = sanitize_scale_factor(scale_factor);
        let registry = DefaultPerspectiveRegistry;
        let solver = CommercialAdaptiveLayoutSolver;
        let palette = CommercialCommandPaletteIndex::with_default_catalog();
        let (last_grid, last_budget) =
            Self::solve_pair(&solver, &normalized, width_px, height_px, scale);
        let title = normalized.active_perspective.display_name_zh();
        Ok(Self {
            registry,
            solver,
            palette,
            state: normalized,
            viewport_width_px: width_px,
            viewport_height_px: height_px,
            scale_factor: scale,
            command_palette_open: false,
            last_grid,
            last_budget,
            undo_stack: Vec::with_capacity(MAX_NAV_UNDO_DEPTH),
            revision: 0,
            status_notice_zh: format!("已恢复{title}工作区"),
        })
    }

    #[must_use]
    pub fn state(&self) -> &WorkspacePerspectiveState {
        &self.state
    }

    #[must_use]
    pub fn current_grid(&self) -> &SolvedWorkspaceGrid {
        &self.last_grid
    }

    #[must_use]
    pub fn current_budget(&self) -> &StudioSlotViewportBudget {
        &self.last_budget
    }

    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn status_notice_zh(&self) -> &str {
        &self.status_notice_zh
    }

    #[must_use]
    pub fn is_command_palette_open(&self) -> bool {
        self.command_palette_open
    }

    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn snapshot(&self) -> WorkspaceNavSnapshot {
        WorkspaceNavSnapshot {
            revision: self.revision,
            state: self.state.clone(),
            viewport_width_px: self.viewport_width_px,
            viewport_height_px: self.viewport_height_px,
            scale_factor: self.scale_factor,
            grid: self.last_grid,
            budget: self.last_budget,
        }
    }

    pub fn switch_perspective(
        &mut self,
        perspective: CommercialPerspectiveId,
    ) -> &SolvedWorkspaceGrid {
        self.push_undo_snapshot();
        self.state.switch_perspective(perspective, &self.registry);
        self.recompute();
        self.revision = self.revision.saturating_add(1);
        let desc = self.registry.studio_descriptor(self.state.active_slot);
        self.status_notice_zh = format!(
            "已切换至{}透视（当前工作台：{}）",
            perspective.display_name_zh(),
            desc.title_zh
        );
        &self.last_grid
    }

    pub fn select_domain(&mut self, domain: DrawerDomainId) -> &SolvedWorkspaceGrid {
        self.push_undo_snapshot();
        self.state.select_domain(domain, &self.registry);
        self.recompute();
        self.revision = self.revision.saturating_add(1);
        let desc = self.registry.studio_descriptor(self.state.active_slot);
        self.status_notice_zh = format!(
            "已切换至{}域（当前工作台：{}）",
            domain.display_name_zh(),
            desc.title_zh
        );
        &self.last_grid
    }

    pub fn activate_slot(&mut self, slot: ActiveStudioSlotId) -> &SolvedWorkspaceGrid {
        self.push_undo_snapshot();
        self.state.activate_slot(slot, &self.registry);
        self.recompute();
        self.revision = self.revision.saturating_add(1);
        let desc = self.registry.studio_descriptor(slot);
        self.status_notice_zh = format!("已打开工作台：{}", desc.title_zh);
        &self.last_grid
    }

    pub fn activate_legacy_drawer_key(
        &mut self,
        legacy_key: u64,
    ) -> Result<ActiveStudioSlotId, WorkspaceNavBridgeError> {
        let Some(slot) = self.registry.resolve_legacy_drawer_key(legacy_key) else {
            return Err(WorkspaceNavBridgeError::UnknownLegacyDrawerKey { key: legacy_key });
        };
        self.activate_slot(slot);
        Ok(slot)
    }

    pub fn update_viewport(
        &mut self,
        width_px: f32,
        height_px: f32,
        scale_factor: f32,
    ) -> Result<&SolvedWorkspaceGrid, WorkspaceNavBridgeError> {
        Self::validate_viewport(width_px, height_px)?;
        self.viewport_width_px = width_px;
        self.viewport_height_px = height_px;
        self.scale_factor = sanitize_scale_factor(scale_factor);
        self.recompute();
        self.revision = self.revision.saturating_add(1);
        self.status_notice_zh = format!(
            "已更新视口布局：{}（{}×{} @ {:.2}x）",
            self.last_grid.tier.display_name_zh(),
            width_px.round() as u32,
            height_px.round() as u32,
            self.scale_factor
        );
        Ok(&self.last_grid)
    }

    pub fn toggle_pane(&mut self, pane: WorkspacePaneKind) -> bool {
        let visible = match pane {
            WorkspacePaneKind::LeftBrowser => {
                self.push_undo_snapshot();
                self.state.left_sidebar_open = !self.state.left_sidebar_open;
                self.recompute();
                self.revision = self.revision.saturating_add(1);
                self.state.left_sidebar_open
            }
            WorkspacePaneKind::RightInspector => {
                self.push_undo_snapshot();
                self.state.right_sidebar_open = !self.state.right_sidebar_open;
                self.recompute();
                self.revision = self.revision.saturating_add(1);
                self.state.right_sidebar_open
            }
            WorkspacePaneKind::BottomDrawer => {
                self.push_undo_snapshot();
                self.state.bottom_drawer_expanded = !self.state.bottom_drawer_expanded;
                self.recompute();
                self.revision = self.revision.saturating_add(1);
                self.state.bottom_drawer_expanded
            }
            WorkspacePaneKind::TopPerspectiveBar => true,
            WorkspacePaneKind::CommandPalette => {
                self.command_palette_open = !self.command_palette_open;
                self.command_palette_open
            }
        };
        let state_label = if visible { "已展开" } else { "已收起" };
        self.status_notice_zh = format!("{}{}", pane.display_name_zh(), state_label);
        visible
    }

    pub fn reset_default_layout(&mut self) -> &SolvedWorkspaceGrid {
        self.push_undo_snapshot();
        self.state = WorkspacePerspectiveState::default();
        self.command_palette_open = false;
        self.recompute();
        self.revision = self.revision.saturating_add(1);
        self.status_notice_zh = "已恢复默认工作区布局".to_owned();
        &self.last_grid
    }

    #[must_use]
    pub fn search_palette(&self, query: &str, max_results: usize) -> Vec<PaletteHit> {
        self.palette.search(query, max_results)
    }

    pub fn execute_palette_action(
        &mut self,
        action_id: &str,
    ) -> Result<PaletteExecutionOutcome, WorkspaceNavBridgeError> {
        let hit = self
            .palette
            .search("", usize::MAX)
            .into_iter()
            .find(|item| item.action_id == action_id)
            .ok_or_else(|| WorkspaceNavBridgeError::UnknownAction {
                action_id: action_id.to_owned(),
            })?;
        self.palette.record_recent(&hit.action_id);
        let outcome = self.execute_palette_target(&hit.target);
        self.command_palette_open = false;
        Ok(outcome)
    }

    pub fn execute_palette_target(
        &mut self,
        target: &PaletteActionTarget,
    ) -> PaletteExecutionOutcome {
        match target {
            PaletteActionTarget::SwitchPerspective(perspective) => {
                self.switch_perspective(*perspective);
                PaletteExecutionOutcome::SwitchedPerspective {
                    perspective: *perspective,
                    slot: self.state.active_slot,
                    notice_zh: self.status_notice_zh.clone(),
                }
            }
            PaletteActionTarget::OpenStudioSlot(slot) => {
                self.activate_slot(*slot);
                let desc = self.registry.studio_descriptor(*slot);
                PaletteExecutionOutcome::OpenedStudioSlot {
                    slot: *slot,
                    domain: desc.primary_domain,
                    notice_zh: self.status_notice_zh.clone(),
                }
            }
            PaletteActionTarget::TogglePane(pane) => {
                let visible = self.toggle_pane(*pane);
                PaletteExecutionOutcome::ToggledPane {
                    pane: *pane,
                    visible,
                    notice_zh: self.status_notice_zh.clone(),
                }
            }
            PaletteActionTarget::InvokeBuiltinCommand(command) => {
                if command == "reset_default_layout" {
                    self.reset_default_layout();
                } else {
                    self.status_notice_zh = format!("已请求执行内置命令：{command}");
                }
                PaletteExecutionOutcome::BuiltinCommandRequested {
                    command: command.clone(),
                    notice_zh: self.status_notice_zh.clone(),
                }
            }
        }
    }

    pub fn undo_last(&mut self) -> Result<WorkspaceNavSnapshot, WorkspaceNavBridgeError> {
        let Some(prev) = self.undo_stack.pop() else {
            return Err(WorkspaceNavBridgeError::UndoStackEmpty);
        };
        self.state = prev.state.clone();
        self.viewport_width_px = prev.viewport_width_px;
        self.viewport_height_px = prev.viewport_height_px;
        self.scale_factor = prev.scale_factor;
        self.last_grid = prev.grid;
        self.last_budget = prev.budget;
        self.revision = self.revision.saturating_add(1);
        self.status_notice_zh = format!(
            "已撤销至{}透视（修订 {}）",
            self.state.active_perspective.display_name_zh(),
            prev.revision
        );
        Ok(prev)
    }

    #[must_use]
    pub fn audit_shortcut_conflicts(&self) -> ShortcutConflictReport {
        self.palette.audit_shortcut_conflicts()
    }

    pub fn encode_state_json(&self) -> Result<String, WorkspaceNavBridgeError> {
        encode_workspace_perspective_json(&self.state).map_err(|err| {
            WorkspaceNavBridgeError::Persistence {
                message: err.to_string(),
            }
        })
    }

    pub fn restore_state_json(
        &mut self,
        raw: &str,
    ) -> Result<&SolvedWorkspaceGrid, WorkspaceNavBridgeError> {
        let decoded = decode_workspace_perspective_json(raw).map_err(|err| {
            WorkspaceNavBridgeError::Persistence {
                message: err.to_string(),
            }
        })?;
        self.push_undo_snapshot();
        self.state = decoded;
        self.recompute();
        self.revision = self.revision.saturating_add(1);
        self.status_notice_zh = format!(
            "已从快照恢复{}透视",
            self.state.active_perspective.display_name_zh()
        );
        Ok(&self.last_grid)
    }

    fn validate_viewport(width_px: f32, height_px: f32) -> Result<(), WorkspaceNavBridgeError> {
        if !width_px.is_finite() || !height_px.is_finite() || width_px <= 0.0 || height_px <= 0.0 {
            let safe_w = if width_px.is_finite() && width_px > 0.0 {
                width_px.round() as u32
            } else {
                0
            };
            let safe_h = if height_px.is_finite() && height_px > 0.0 {
                height_px.round() as u32
            } else {
                0
            };
            return Err(WorkspaceNavBridgeError::InvalidViewport {
                width_px: safe_w,
                height_px: safe_h,
            });
        }
        Ok(())
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= MAX_NAV_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snapshot());
    }

    fn recompute(&mut self) {
        let (grid, budget) = Self::solve_pair(
            &self.solver,
            &self.state,
            self.viewport_width_px,
            self.viewport_height_px,
            self.scale_factor,
        );
        self.last_grid = grid;
        self.last_budget = budget;
    }

    fn solve_pair(
        solver: &CommercialAdaptiveLayoutSolver,
        state: &WorkspacePerspectiveState,
        width_px: f32,
        height_px: f32,
        scale_factor: f32,
    ) -> (SolvedWorkspaceGrid, StudioSlotViewportBudget) {
        let input = AdaptiveViewportInput {
            width_px,
            height_px,
            scale_factor,
            perspective: state.active_perspective,
            active_slot: state.active_slot,
            bottom_drawer_expanded: state.bottom_drawer_expanded,
            requested_left_open: state.left_sidebar_open,
            requested_right_open: state.right_sidebar_open,
        };
        let grid = solver.solve_grid(input);
        let budget = solver.allocate_draw2d_budget(grid.tier, state.active_slot);
        (grid, budget)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::adaptive_layout_solver::ViewportTier;

    #[test]
    fn default_bridge_starts_in_arrangement_with_valid_grid_and_budget() {
        let bridge = WorkspaceNavBridge::new();
        assert_eq!(
            bridge.state().active_perspective,
            CommercialPerspectiveId::Arrangement
        );
        assert_eq!(bridge.state().active_slot, ActiveStudioSlotId::PianoRoll);
        assert!(bridge.current_grid().all_finite());
        assert!(bridge.current_grid().all_within_viewport());
        assert!(!bridge.current_grid().has_overlap());
        assert!(bridge.current_budget().is_within_hard_ceiling());
        assert!(!bridge.can_undo());
    }

    #[test]
    fn perspective_switch_remembers_slots_and_updates_status_notice() {
        let mut bridge = WorkspaceNavBridge::new();
        bridge.activate_slot(ActiveStudioSlotId::GuitarTab);
        bridge.switch_perspective(CommercialPerspectiveId::Mixing);
        assert_eq!(
            bridge.state().active_perspective,
            CommercialPerspectiveId::Mixing
        );
        assert_eq!(bridge.state().active_slot, ActiveStudioSlotId::Mixer);
        assert!(bridge.status_notice_zh().contains("专业混音"));

        bridge.switch_perspective(CommercialPerspectiveId::Arrangement);
        assert_eq!(bridge.state().active_slot, ActiveStudioSlotId::GuitarTab);
    }

    #[test]
    fn adaptive_viewport_solver_handles_compact_and_4k_tiers() {
        let mut bridge = WorkspaceNavBridge::new();
        let compact = bridge
            .update_viewport(1024.0, 720.0, 1.5)
            .expect("compact viewport");
        assert_eq!(compact.tier, ViewportTier::CompactNarrow);
        assert!(!compact.left_sidebar_visible);
        assert!(!compact.right_sidebar_visible);
        assert!(compact.all_within_viewport());
        assert!(!compact.has_overlap());

        let wide = bridge
            .update_viewport(3840.0, 2160.0, 2.0)
            .expect("4k viewport");
        assert_eq!(wide.tier, ViewportTier::UltrawideOr4k);
        assert!(wide.all_within_viewport());
        assert!(!wide.has_overlap());
        assert!(bridge.current_budget().is_within_hard_ceiling());
    }

    #[test]
    fn invalid_viewport_returns_chinese_error_without_mutating_state() {
        let mut bridge = WorkspaceNavBridge::new();
        let before_rev = bridge.revision();
        let err = bridge
            .update_viewport(f32::NAN, 720.0, 1.0)
            .expect_err("nan width must fail");
        assert!(err.to_string().contains("视口尺寸无效"));
        assert_eq!(bridge.revision(), before_rev);

        let zero_err = bridge
            .update_viewport(0.0, -10.0, 1.0)
            .expect_err("non-positive viewport must fail");
        assert!(zero_err.to_string().contains("必须为有限正值"));
    }

    #[test]
    fn palette_search_and_execution_routes_perspective_and_studio() {
        let mut bridge = WorkspaceNavBridge::new();
        let hits = bridge.search_palette("kzs", 5);
        assert!(hits.iter().any(|h| h.action_id == "studio.control_room"));

        let outcome = bridge
            .execute_palette_action("studio.control_room")
            .expect("execute control room");
        assert!(matches!(
            outcome,
            PaletteExecutionOutcome::OpenedStudioSlot {
                slot: ActiveStudioSlotId::ControlRoom,
                ..
            }
        ));
        assert_eq!(bridge.state().active_slot, ActiveStudioSlotId::ControlRoom);
        assert!(!bridge.is_command_palette_open());
    }

    #[test]
    fn palette_unknown_action_returns_error() {
        let mut bridge = WorkspaceNavBridge::new();
        let err = bridge
            .execute_palette_action("studio.nonexistent")
            .expect_err("unknown action");
        assert!(err.to_string().contains("未找到对应的导航命令"));
    }

    #[test]
    fn atomic_undo_restores_previous_perspective_and_slot() {
        let mut bridge = WorkspaceNavBridge::new();
        bridge.switch_perspective(CommercialPerspectiveId::Mastering);
        bridge.activate_slot(ActiveStudioSlotId::BroadcastLoudness);
        assert_eq!(bridge.undo_depth(), 2);

        let undone = bridge.undo_last().expect("undo broadcast");
        assert_eq!(undone.state.active_slot, ActiveStudioSlotId::MasteringSuite);
        assert_eq!(
            bridge.state().active_slot,
            ActiveStudioSlotId::MasteringSuite
        );

        let undone_root = bridge.undo_last().expect("undo mastering");
        assert_eq!(
            undone_root.state.active_perspective,
            CommercialPerspectiveId::Arrangement
        );
        assert!(bridge.undo_last().is_err());
    }

    #[test]
    fn undo_stack_respects_max_depth_bound() {
        let mut bridge = WorkspaceNavBridge::new();
        for idx in 0..(MAX_NAV_UNDO_DEPTH + 10) {
            let slot = ActiveStudioSlotId::ALL[idx % ActiveStudioSlotId::ALL.len()];
            bridge.activate_slot(slot);
        }
        assert_eq!(bridge.undo_depth(), MAX_NAV_UNDO_DEPTH);
    }

    #[test]
    fn legacy_drawer_key_and_persistence_roundtrip_work() {
        let mut bridge = WorkspaceNavBridge::new();
        let slot = bridge
            .activate_legacy_drawer_key(0xD2A0_002C)
            .expect("legacy control room key");
        assert_eq!(slot, ActiveStudioSlotId::ControlRoom);
        assert!(bridge.activate_legacy_drawer_key(0xDEAD_BEEF).is_err());

        let json = bridge.encode_state_json().expect("encode json");
        bridge.reset_default_layout();
        assert_eq!(bridge.state().active_slot, ActiveStudioSlotId::PianoRoll);

        bridge.restore_state_json(&json).expect("restore json");
        assert_eq!(bridge.state().active_slot, ActiveStudioSlotId::ControlRoom);
        assert!(bridge.audit_shortcut_conflicts().is_clean());
    }

    #[test]
    fn toggle_pane_updates_sidebar_and_palette_flags() {
        let mut bridge = WorkspaceNavBridge::new();
        let palette_open = bridge.toggle_pane(WorkspacePaneKind::CommandPalette);
        assert!(palette_open);
        assert!(bridge.is_command_palette_open());

        let left_open = bridge.toggle_pane(WorkspacePaneKind::LeftBrowser);
        assert!(!left_open);
        assert!(!bridge.state().left_sidebar_open);
    }
}
