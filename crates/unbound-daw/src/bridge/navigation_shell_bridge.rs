use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use unbound_daw_core::adaptive_layout_solver::{
    AdaptiveLayoutSolverPort, AdaptiveViewportInput, CommercialAdaptiveLayoutSolver,
    SolvedWorkspaceGrid, StudioSlotViewportBudget, ViewportTier, sanitize_scale_factor,
};
use unbound_daw_core::command_palette_index::{
    CommandPaletteQueryPort, CommercialCommandPaletteIndex, PaletteActionTarget, PaletteHit,
    ShortcutConflictReport, WorkspacePaneKind,
};
use unbound_daw_core::workspace_perspective::{
    ActiveStudioSlotId, CommercialPerspectiveId, DefaultPerspectiveRegistry, DrawerDomainId,
    PerspectiveRegistryPort, WorkspacePerspectiveState,
};

pub const MAX_BREADCRUMB_DEPTH: usize = 32;
pub const MAX_FOCUS_SNAPSHOT_DEPTH: usize = 16;
pub const DEFAULT_PALETTE_MAX_RESULTS: usize = 12;
pub const DEFAULT_SHELL_VIEWPORT_WIDTH_PX: f32 = 1920.0;
pub const DEFAULT_SHELL_VIEWPORT_HEIGHT_PX: f32 = 1080.0;
pub const DEFAULT_SHELL_SCALE_FACTOR: f32 = 1.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationShellError {
    InvalidViewport { width_px: u32, height_px: u32 },
    PresetNotFound { preset_id: String },
    HistoryBoundaryReached { forward: bool },
    PaletteSelectionEmpty,
    PaletteActionNotFound { action_id: String },
    FocusSnapshotStackEmpty,
}

impl fmt::Display for NavigationShellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidViewport {
                width_px,
                height_px,
            } => write!(
                f,
                "视口尺寸无效（宽 {width_px} × 高 {height_px}），必须为有限正值"
            ),
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到工作区布局预设：{preset_id}")
            }
            Self::HistoryBoundaryReached { forward } => {
                if *forward {
                    write!(f, "已到达导航面包屑历史末尾，无法前进")
                } else {
                    write!(f, "已到达导航面包屑历史起点，无法后退")
                }
            }
            Self::PaletteSelectionEmpty => {
                write!(f, "当前命令面板检索结果为空，无法执行选中项")
            }
            Self::PaletteActionNotFound { action_id } => {
                write!(f, "未找到命令面板动作：{action_id}")
            }
            Self::FocusSnapshotStackEmpty => {
                write!(f, "当前没有可恢复的焦点快照")
            }
        }
    }
}

impl std::error::Error for NavigationShellError {}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum WorkspaceLayoutPresetId {
    #[default]
    ArrangementBalanced,
    MixingConsoleFocus,
    MasteringDelivery,
    FilmScoringTimecode,
    LivePerformanceStage,
    CompactSinglePane,
}

impl WorkspaceLayoutPresetId {
    pub const ALL: [Self; 6] = [
        Self::ArrangementBalanced,
        Self::MixingConsoleFocus,
        Self::MasteringDelivery,
        Self::FilmScoringTimecode,
        Self::LivePerformanceStage,
        Self::CompactSinglePane,
    ];

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::ArrangementBalanced => "arrangement_balanced",
            Self::MixingConsoleFocus => "mixing_console_focus",
            Self::MasteringDelivery => "mastering_delivery",
            Self::FilmScoringTimecode => "film_scoring_timecode",
            Self::LivePerformanceStage => "live_performance_stage",
            Self::CompactSinglePane => "compact_single_pane",
        }
    }

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::ArrangementBalanced => "编曲均衡视图",
            Self::MixingConsoleFocus => "混音控台聚焦",
            Self::MasteringDelivery => "母带交付视图",
            Self::FilmScoringTimecode => "配乐时间码视图",
            Self::LivePerformanceStage => "现场演出全画布",
            Self::CompactSinglePane => "窄屏单栏紧凑",
        }
    }

    #[must_use]
    pub const fn perspective(self) -> CommercialPerspectiveId {
        match self {
            Self::ArrangementBalanced | Self::CompactSinglePane => {
                CommercialPerspectiveId::Arrangement
            }
            Self::MixingConsoleFocus => CommercialPerspectiveId::Mixing,
            Self::MasteringDelivery => CommercialPerspectiveId::Mastering,
            Self::FilmScoringTimecode => CommercialPerspectiveId::Scoring,
            Self::LivePerformanceStage => CommercialPerspectiveId::LivePerformance,
        }
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "arrangement_balanced" => Some(Self::ArrangementBalanced),
            "mixing_console_focus" => Some(Self::MixingConsoleFocus),
            "mastering_delivery" => Some(Self::MasteringDelivery),
            "film_scoring_timecode" => Some(Self::FilmScoringTimecode),
            "live_performance_stage" => Some(Self::LivePerformanceStage),
            "compact_single_pane" => Some(Self::CompactSinglePane),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceLayoutPreset {
    pub id: WorkspaceLayoutPresetId,
    pub title_zh: String,
    pub perspective: CommercialPerspectiveId,
    pub default_slot: ActiveStudioSlotId,
    pub left_sidebar_open: bool,
    pub right_sidebar_open: bool,
    pub bottom_drawer_expanded: bool,
}

impl WorkspaceLayoutPreset {
    #[must_use]
    pub fn builtin(id: WorkspaceLayoutPresetId) -> Self {
        match id {
            WorkspaceLayoutPresetId::ArrangementBalanced => Self {
                id,
                title_zh: id.display_name_zh().to_owned(),
                perspective: CommercialPerspectiveId::Arrangement,
                default_slot: ActiveStudioSlotId::PianoRoll,
                left_sidebar_open: true,
                right_sidebar_open: true,
                bottom_drawer_expanded: true,
            },
            WorkspaceLayoutPresetId::MixingConsoleFocus => Self {
                id,
                title_zh: id.display_name_zh().to_owned(),
                perspective: CommercialPerspectiveId::Mixing,
                default_slot: ActiveStudioSlotId::Mixer,
                left_sidebar_open: false,
                right_sidebar_open: true,
                bottom_drawer_expanded: true,
            },
            WorkspaceLayoutPresetId::MasteringDelivery => Self {
                id,
                title_zh: id.display_name_zh().to_owned(),
                perspective: CommercialPerspectiveId::Mastering,
                default_slot: ActiveStudioSlotId::MasteringSuite,
                left_sidebar_open: false,
                right_sidebar_open: true,
                bottom_drawer_expanded: true,
            },
            WorkspaceLayoutPresetId::FilmScoringTimecode => Self {
                id,
                title_zh: id.display_name_zh().to_owned(),
                perspective: CommercialPerspectiveId::Scoring,
                default_slot: ActiveStudioSlotId::FilmScoring,
                left_sidebar_open: true,
                right_sidebar_open: true,
                bottom_drawer_expanded: true,
            },
            WorkspaceLayoutPresetId::LivePerformanceStage => Self {
                id,
                title_zh: id.display_name_zh().to_owned(),
                perspective: CommercialPerspectiveId::LivePerformance,
                default_slot: ActiveStudioSlotId::SessionLauncher,
                left_sidebar_open: false,
                right_sidebar_open: false,
                bottom_drawer_expanded: true,
            },
            WorkspaceLayoutPresetId::CompactSinglePane => Self {
                id,
                title_zh: id.display_name_zh().to_owned(),
                perspective: CommercialPerspectiveId::Arrangement,
                default_slot: ActiveStudioSlotId::PianoRoll,
                left_sidebar_open: false,
                right_sidebar_open: false,
                bottom_drawer_expanded: false,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationBreadcrumb {
    pub perspective: CommercialPerspectiveId,
    pub domain: DrawerDomainId,
    pub slot: ActiveStudioSlotId,
    pub preset: WorkspaceLayoutPresetId,
    pub label_zh: String,
    pub sequence_no: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusTarget {
    pub pane: WorkspacePaneKind,
    pub slot: ActiveStudioSlotId,
    pub control_id: String,
    pub label_zh: String,
}

impl Default for FocusTarget {
    fn default() -> Self {
        Self {
            pane: WorkspacePaneKind::BottomDrawer,
            slot: ActiveStudioSlotId::PianoRoll,
            control_id: "studio.piano_roll".to_owned(),
            label_zh: "钢琴卷帘".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusSnapshot {
    pub snapshot_id: u64,
    pub target: FocusTarget,
    pub perspective: CommercialPerspectiveId,
    pub preset: WorkspaceLayoutPresetId,
    pub scroll_offset_px: i32,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandPaletteSession {
    pub is_open: bool,
    pub query: String,
    pub selected_index: usize,
    pub max_results: usize,
    pub results: Vec<PaletteHit>,
    pub recent_action_ids: Vec<String>,
}

impl Default for CommandPaletteSession {
    fn default() -> Self {
        Self {
            is_open: false,
            query: String::new(),
            selected_index: 0,
            max_results: DEFAULT_PALETTE_MAX_RESULTS,
            results: Vec::new(),
            recent_action_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellPaletteActionOutcome {
    SwitchedPerspective {
        perspective: CommercialPerspectiveId,
        slot: ActiveStudioSlotId,
        notice_zh: String,
    },
    OpenedSlot {
        slot: ActiveStudioSlotId,
        domain: DrawerDomainId,
        notice_zh: String,
    },
    ToggledPane {
        pane: WorkspacePaneKind,
        visible: bool,
        notice_zh: String,
    },
    BuiltinInvoked {
        command: String,
        notice_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NavigationShellSummary {
    pub preset_title_zh: String,
    pub perspective_title_zh: String,
    pub domain_title_zh: String,
    pub active_slot_title_zh: String,
    pub viewport_tier: ViewportTier,
    pub viewport_tier_zh: String,
    pub breadcrumb_count: usize,
    pub breadcrumb_cursor: usize,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub palette_open: bool,
    pub palette_query: String,
    pub palette_hit_count: usize,
    pub focus_snapshot_depth: usize,
    pub status_notice_zh: String,
}

#[derive(Debug, Clone)]
pub struct NavigationShellBridge {
    registry: DefaultPerspectiveRegistry,
    solver: CommercialAdaptiveLayoutSolver,
    palette_index: CommercialCommandPaletteIndex,
    presets: BTreeMap<WorkspaceLayoutPresetId, WorkspaceLayoutPreset>,
    active_preset: WorkspaceLayoutPresetId,
    workspace_state: WorkspacePerspectiveState,
    viewport_width_px: f32,
    viewport_height_px: f32,
    scale_factor: f32,
    last_grid: SolvedWorkspaceGrid,
    last_budget: StudioSlotViewportBudget,
    palette_session: CommandPaletteSession,
    breadcrumbs: Vec<NavigationBreadcrumb>,
    breadcrumb_cursor: usize,
    next_sequence_no: u64,
    active_focus: FocusTarget,
    focus_scroll_offset_px: i32,
    focus_snapshots: Vec<FocusSnapshot>,
    next_snapshot_id: u64,
    status_notice_zh: String,
}

impl Default for NavigationShellBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl NavigationShellBridge {
    #[must_use]
    pub fn new() -> Self {
        let registry = DefaultPerspectiveRegistry;
        let solver = CommercialAdaptiveLayoutSolver;
        let palette_index = CommercialCommandPaletteIndex::with_default_catalog();
        let mut presets = BTreeMap::new();
        for preset_id in WorkspaceLayoutPresetId::ALL {
            presets.insert(preset_id, WorkspaceLayoutPreset::builtin(preset_id));
        }
        let active_preset = WorkspaceLayoutPresetId::ArrangementBalanced;
        let workspace_state = WorkspacePerspectiveState::default();
        let (last_grid, last_budget) = Self::solve_layout(
            &solver,
            &workspace_state,
            DEFAULT_SHELL_VIEWPORT_WIDTH_PX,
            DEFAULT_SHELL_VIEWPORT_HEIGHT_PX,
            DEFAULT_SHELL_SCALE_FACTOR,
        );
        let initial_desc = registry.studio_descriptor(workspace_state.active_slot);
        let initial_crumb = NavigationBreadcrumb {
            perspective: workspace_state.active_perspective,
            domain: workspace_state.active_domain,
            slot: workspace_state.active_slot,
            preset: active_preset,
            label_zh: format!(
                "{} / {}",
                workspace_state.active_perspective.short_label_zh(),
                initial_desc.short_label_zh
            ),
            sequence_no: 1,
        };
        let mut palette_session = CommandPaletteSession::default();
        palette_session.results = palette_index.search("", palette_session.max_results);
        let active_focus = FocusTarget {
            pane: WorkspacePaneKind::BottomDrawer,
            slot: workspace_state.active_slot,
            control_id: format!("studio.{}", workspace_state.active_slot.code()),
            label_zh: initial_desc.title_zh.to_owned(),
        };
        Self {
            registry,
            solver,
            palette_index,
            presets,
            active_preset,
            workspace_state,
            viewport_width_px: DEFAULT_SHELL_VIEWPORT_WIDTH_PX,
            viewport_height_px: DEFAULT_SHELL_VIEWPORT_HEIGHT_PX,
            scale_factor: DEFAULT_SHELL_SCALE_FACTOR,
            last_grid,
            last_budget,
            palette_session,
            breadcrumbs: vec![initial_crumb],
            breadcrumb_cursor: 0,
            next_sequence_no: 2,
            active_focus,
            focus_scroll_offset_px: 0,
            focus_snapshots: Vec::with_capacity(MAX_FOCUS_SNAPSHOT_DEPTH),
            next_snapshot_id: 1,
            status_notice_zh: "已就绪：编曲均衡视图".to_owned(),
        }
    }

    #[must_use]
    pub fn active_preset(&self) -> WorkspaceLayoutPresetId {
        self.active_preset
    }

    #[must_use]
    pub fn workspace_state(&self) -> &WorkspacePerspectiveState {
        &self.workspace_state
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
    pub fn palette_session(&self) -> &CommandPaletteSession {
        &self.palette_session
    }

    #[must_use]
    pub fn breadcrumbs(&self) -> &[NavigationBreadcrumb] {
        &self.breadcrumbs
    }

    #[must_use]
    pub fn breadcrumb_cursor(&self) -> usize {
        self.breadcrumb_cursor
    }

    #[must_use]
    pub fn current_breadcrumb(&self) -> Option<&NavigationBreadcrumb> {
        self.breadcrumbs.get(self.breadcrumb_cursor)
    }

    #[must_use]
    pub fn active_focus(&self) -> &FocusTarget {
        &self.active_focus
    }

    #[must_use]
    pub fn focus_scroll_offset_px(&self) -> i32 {
        self.focus_scroll_offset_px
    }

    #[must_use]
    pub fn focus_snapshot_depth(&self) -> usize {
        self.focus_snapshots.len()
    }

    #[must_use]
    pub fn status_notice_zh(&self) -> &str {
        &self.status_notice_zh
    }

    #[must_use]
    pub fn can_go_back(&self) -> bool {
        self.breadcrumb_cursor > 0
    }

    #[must_use]
    pub fn can_go_forward(&self) -> bool {
        self.breadcrumb_cursor + 1 < self.breadcrumbs.len()
    }

    #[must_use]
    pub fn list_presets(&self) -> Vec<&WorkspaceLayoutPreset> {
        self.presets.values().collect()
    }

    pub fn apply_preset(&mut self, preset_id: WorkspaceLayoutPresetId) -> &SolvedWorkspaceGrid {
        self.capture_focus_snapshot("切换布局预设前自动保存焦点");
        if let Some(preset) = self.presets.get(&preset_id).cloned() {
            self.active_preset = preset.id;
            self.workspace_state
                .switch_perspective(preset.perspective, &self.registry);
            self.workspace_state
                .activate_slot(preset.default_slot, &self.registry);
            self.workspace_state.left_sidebar_open = preset.left_sidebar_open;
            self.workspace_state.right_sidebar_open = preset.right_sidebar_open;
            self.workspace_state.bottom_drawer_expanded = preset.bottom_drawer_expanded;
            self.recompute_layout();
            self.sync_focus_to_slot(preset.default_slot);
            self.push_breadcrumb();
            self.status_notice_zh = format!("已切换布局预设：{}", preset.title_zh);
        }
        &self.last_grid
    }

    pub fn apply_preset_by_code(
        &mut self,
        preset_code: &str,
    ) -> Result<&SolvedWorkspaceGrid, NavigationShellError> {
        let Some(preset_id) = WorkspaceLayoutPresetId::from_code(preset_code) else {
            return Err(NavigationShellError::PresetNotFound {
                preset_id: preset_code.to_owned(),
            });
        };
        Ok(self.apply_preset(preset_id))
    }

    pub fn navigate_to_slot(&mut self, slot: ActiveStudioSlotId) -> &SolvedWorkspaceGrid {
        self.capture_focus_snapshot("切换工作台前自动保存焦点");
        self.workspace_state.activate_slot(slot, &self.registry);
        self.recompute_layout();
        self.sync_focus_to_slot(slot);
        self.push_breadcrumb();
        let desc = self.registry.studio_descriptor(slot);
        self.status_notice_zh = format!("已进入工作台：{}", desc.title_zh);
        &self.last_grid
    }

    pub fn navigate_to_perspective(
        &mut self,
        perspective: CommercialPerspectiveId,
    ) -> &SolvedWorkspaceGrid {
        self.capture_focus_snapshot("切换工作区透视前自动保存焦点");
        self.workspace_state
            .switch_perspective(perspective, &self.registry);
        self.active_preset = Self::preset_for_perspective(perspective);
        self.recompute_layout();
        self.sync_focus_to_slot(self.workspace_state.active_slot);
        self.push_breadcrumb();
        self.status_notice_zh = format!("已切换至{}工作区", perspective.display_name_zh());
        &self.last_grid
    }

    pub fn go_back(&mut self) -> Result<&NavigationBreadcrumb, NavigationShellError> {
        if !self.can_go_back() {
            return Err(NavigationShellError::HistoryBoundaryReached { forward: false });
        }
        self.breadcrumb_cursor -= 1;
        let crumb = self.breadcrumbs[self.breadcrumb_cursor].clone();
        self.apply_breadcrumb_state(&crumb);
        self.status_notice_zh = format!("已后退至：{}", crumb.label_zh);
        Ok(&self.breadcrumbs[self.breadcrumb_cursor])
    }

    pub fn go_forward(&mut self) -> Result<&NavigationBreadcrumb, NavigationShellError> {
        if !self.can_go_forward() {
            return Err(NavigationShellError::HistoryBoundaryReached { forward: true });
        }
        self.breadcrumb_cursor += 1;
        let crumb = self.breadcrumbs[self.breadcrumb_cursor].clone();
        self.apply_breadcrumb_state(&crumb);
        self.status_notice_zh = format!("已前进至：{}", crumb.label_zh);
        Ok(&self.breadcrumbs[self.breadcrumb_cursor])
    }

    pub fn update_viewport(
        &mut self,
        width_px: f32,
        height_px: f32,
        scale_factor: f32,
    ) -> Result<&SolvedWorkspaceGrid, NavigationShellError> {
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
            return Err(NavigationShellError::InvalidViewport {
                width_px: safe_w,
                height_px: safe_h,
            });
        }
        self.viewport_width_px = width_px;
        self.viewport_height_px = height_px;
        self.scale_factor = sanitize_scale_factor(scale_factor);
        self.recompute_layout();
        self.status_notice_zh = format!(
            "已适配视口：{}（{}×{} @ {:.2}x）",
            self.last_grid.tier.display_name_zh(),
            width_px.round() as u32,
            height_px.round() as u32,
            self.scale_factor
        );
        Ok(&self.last_grid)
    }

    pub fn open_command_palette(&mut self) {
        if !self.palette_session.is_open {
            self.capture_focus_snapshot("打开命令面板前保存焦点");
            self.palette_session.is_open = true;
            self.palette_session.selected_index = 0;
            self.refresh_palette_results();
            self.status_notice_zh = "已打开快捷命令面板".to_owned();
        }
    }

    pub fn close_command_palette(&mut self, restore_focus: bool) {
        if self.palette_session.is_open {
            self.palette_session.is_open = false;
            if restore_focus {
                let _ = self.restore_last_focus_snapshot();
            }
            self.status_notice_zh = "已关闭快捷命令面板".to_owned();
        }
    }

    pub fn set_palette_query(&mut self, query: &str) {
        self.palette_session.query = query.to_owned();
        self.palette_session.selected_index = 0;
        self.refresh_palette_results();
        self.status_notice_zh = if query.trim().is_empty() {
            format!("显示 {} 条快捷命令", self.palette_session.results.len())
        } else {
            format!(
                "检索“{}”命中 {} 条命令",
                query.trim(),
                self.palette_session.results.len()
            )
        };
    }

    pub fn move_palette_selection(&mut self, delta: isize) -> usize {
        let len = self.palette_session.results.len();
        if len == 0 {
            self.palette_session.selected_index = 0;
            return 0;
        }
        let current = self.palette_session.selected_index as isize;
        let len_isize = len as isize;
        let next = (current + delta).rem_euclid(len_isize) as usize;
        self.palette_session.selected_index = next;
        next
    }

    pub fn execute_selected_palette_action(
        &mut self,
    ) -> Result<ShellPaletteActionOutcome, NavigationShellError> {
        let Some(hit) = self
            .palette_session
            .results
            .get(self.palette_session.selected_index)
            .cloned()
        else {
            return Err(NavigationShellError::PaletteSelectionEmpty);
        };
        Ok(self.commit_palette_hit(&hit))
    }

    pub fn execute_palette_action_by_id(
        &mut self,
        action_id: &str,
    ) -> Result<ShellPaletteActionOutcome, NavigationShellError> {
        let Some(hit) = self
            .palette_index
            .search("", usize::MAX)
            .into_iter()
            .find(|item| item.action_id == action_id)
        else {
            return Err(NavigationShellError::PaletteActionNotFound {
                action_id: action_id.to_owned(),
            });
        };
        Ok(self.commit_palette_hit(&hit))
    }

    pub fn set_focus(&mut self, target: FocusTarget, scroll_offset_px: i32) {
        self.active_focus = target;
        self.focus_scroll_offset_px = scroll_offset_px.max(0);
    }

    pub fn capture_focus_snapshot(&mut self, reason_zh: &str) -> FocusSnapshot {
        if self.focus_snapshots.len() >= MAX_FOCUS_SNAPSHOT_DEPTH {
            self.focus_snapshots.remove(0);
        }
        let snapshot = FocusSnapshot {
            snapshot_id: self.next_snapshot_id,
            target: self.active_focus.clone(),
            perspective: self.workspace_state.active_perspective,
            preset: self.active_preset,
            scroll_offset_px: self.focus_scroll_offset_px,
            reason_zh: reason_zh.to_owned(),
        };
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        self.focus_snapshots.push(snapshot.clone());
        snapshot
    }

    pub fn restore_last_focus_snapshot(&mut self) -> Result<FocusSnapshot, NavigationShellError> {
        let Some(snapshot) = self.focus_snapshots.pop() else {
            return Err(NavigationShellError::FocusSnapshotStackEmpty);
        };
        self.active_focus = snapshot.target.clone();
        self.focus_scroll_offset_px = snapshot.scroll_offset_px;
        self.status_notice_zh = format!("已恢复焦点：{}", snapshot.target.label_zh);
        Ok(snapshot)
    }

    #[must_use]
    pub fn audit_shortcuts(&self) -> ShortcutConflictReport {
        self.palette_index.audit_shortcut_conflicts()
    }

    #[must_use]
    pub fn summary(&self) -> NavigationShellSummary {
        let desc = self
            .registry
            .studio_descriptor(self.workspace_state.active_slot);
        NavigationShellSummary {
            preset_title_zh: self.active_preset.display_name_zh().to_owned(),
            perspective_title_zh: self
                .workspace_state
                .active_perspective
                .display_name_zh()
                .to_owned(),
            domain_title_zh: self
                .workspace_state
                .active_domain
                .display_name_zh()
                .to_owned(),
            active_slot_title_zh: desc.title_zh.to_owned(),
            viewport_tier: self.last_grid.tier,
            viewport_tier_zh: self.last_grid.tier.display_name_zh().to_owned(),
            breadcrumb_count: self.breadcrumbs.len(),
            breadcrumb_cursor: self.breadcrumb_cursor,
            can_go_back: self.can_go_back(),
            can_go_forward: self.can_go_forward(),
            palette_open: self.palette_session.is_open,
            palette_query: self.palette_session.query.clone(),
            palette_hit_count: self.palette_session.results.len(),
            focus_snapshot_depth: self.focus_snapshots.len(),
            status_notice_zh: self.status_notice_zh.clone(),
        }
    }

    fn commit_palette_hit(&mut self, hit: &PaletteHit) -> ShellPaletteActionOutcome {
        self.palette_index.record_recent(&hit.action_id);
        self.palette_session
            .recent_action_ids
            .retain(|id| id != &hit.action_id);
        self.palette_session
            .recent_action_ids
            .insert(0, hit.action_id.clone());
        if self.palette_session.recent_action_ids.len() > DEFAULT_PALETTE_MAX_RESULTS {
            self.palette_session
                .recent_action_ids
                .truncate(DEFAULT_PALETTE_MAX_RESULTS);
        }
        self.palette_session.is_open = false;

        match &hit.target {
            PaletteActionTarget::SwitchPerspective(perspective) => {
                self.navigate_to_perspective(*perspective);
                ShellPaletteActionOutcome::SwitchedPerspective {
                    perspective: *perspective,
                    slot: self.workspace_state.active_slot,
                    notice_zh: self.status_notice_zh.clone(),
                }
            }
            PaletteActionTarget::OpenStudioSlot(slot) => {
                self.navigate_to_slot(*slot);
                let desc = self.registry.studio_descriptor(*slot);
                ShellPaletteActionOutcome::OpenedSlot {
                    slot: *slot,
                    domain: desc.primary_domain,
                    notice_zh: self.status_notice_zh.clone(),
                }
            }
            PaletteActionTarget::TogglePane(pane) => {
                let visible = match pane {
                    WorkspacePaneKind::LeftBrowser => {
                        self.workspace_state.left_sidebar_open =
                            !self.workspace_state.left_sidebar_open;
                        self.recompute_layout();
                        self.workspace_state.left_sidebar_open
                    }
                    WorkspacePaneKind::RightInspector => {
                        self.workspace_state.right_sidebar_open =
                            !self.workspace_state.right_sidebar_open;
                        self.recompute_layout();
                        self.workspace_state.right_sidebar_open
                    }
                    WorkspacePaneKind::BottomDrawer => {
                        self.workspace_state.bottom_drawer_expanded =
                            !self.workspace_state.bottom_drawer_expanded;
                        self.recompute_layout();
                        self.workspace_state.bottom_drawer_expanded
                    }
                    WorkspacePaneKind::TopPerspectiveBar => true,
                    WorkspacePaneKind::CommandPalette => self.palette_session.is_open,
                };
                let verb = if visible { "已展开" } else { "已收起" };
                self.status_notice_zh = format!("{}{}", pane.display_name_zh(), verb);
                ShellPaletteActionOutcome::ToggledPane {
                    pane: *pane,
                    visible,
                    notice_zh: self.status_notice_zh.clone(),
                }
            }
            PaletteActionTarget::InvokeBuiltinCommand(command) => {
                if command == "reset_default_layout" {
                    self.apply_preset(WorkspaceLayoutPresetId::ArrangementBalanced);
                } else {
                    self.status_notice_zh = format!("已请求执行命令：{command}");
                }
                ShellPaletteActionOutcome::BuiltinInvoked {
                    command: command.clone(),
                    notice_zh: self.status_notice_zh.clone(),
                }
            }
        }
    }

    fn refresh_palette_results(&mut self) {
        self.palette_session.results = self.palette_index.search(
            &self.palette_session.query,
            self.palette_session.max_results,
        );
    }

    fn push_breadcrumb(&mut self) {
        let desc = self
            .registry
            .studio_descriptor(self.workspace_state.active_slot);
        if let Some(current) = self.breadcrumbs.get(self.breadcrumb_cursor)
            && current.perspective == self.workspace_state.active_perspective
            && current.domain == self.workspace_state.active_domain
            && current.slot == self.workspace_state.active_slot
            && current.preset == self.active_preset
        {
            return;
        }
        if self.breadcrumb_cursor + 1 < self.breadcrumbs.len() {
            self.breadcrumbs.truncate(self.breadcrumb_cursor + 1);
        }
        let crumb = NavigationBreadcrumb {
            perspective: self.workspace_state.active_perspective,
            domain: self.workspace_state.active_domain,
            slot: self.workspace_state.active_slot,
            preset: self.active_preset,
            label_zh: format!(
                "{} / {}",
                self.workspace_state.active_perspective.short_label_zh(),
                desc.short_label_zh
            ),
            sequence_no: self.next_sequence_no,
        };
        self.next_sequence_no = self.next_sequence_no.saturating_add(1);
        self.breadcrumbs.push(crumb);
        if self.breadcrumbs.len() > MAX_BREADCRUMB_DEPTH {
            self.breadcrumbs.remove(0);
        }
        self.breadcrumb_cursor = self.breadcrumbs.len().saturating_sub(1);
    }

    fn apply_breadcrumb_state(&mut self, crumb: &NavigationBreadcrumb) {
        self.active_preset = crumb.preset;
        self.workspace_state
            .switch_perspective(crumb.perspective, &self.registry);
        self.workspace_state
            .activate_slot(crumb.slot, &self.registry);
        self.workspace_state.active_domain = crumb.domain;
        self.recompute_layout();
        self.sync_focus_to_slot(crumb.slot);
    }

    fn sync_focus_to_slot(&mut self, slot: ActiveStudioSlotId) {
        let desc = self.registry.studio_descriptor(slot);
        self.active_focus = FocusTarget {
            pane: WorkspacePaneKind::BottomDrawer,
            slot,
            control_id: format!("studio.{}", slot.code()),
            label_zh: desc.title_zh.to_owned(),
        };
    }

    fn preset_for_perspective(perspective: CommercialPerspectiveId) -> WorkspaceLayoutPresetId {
        match perspective {
            CommercialPerspectiveId::Arrangement => WorkspaceLayoutPresetId::ArrangementBalanced,
            CommercialPerspectiveId::Mixing => WorkspaceLayoutPresetId::MixingConsoleFocus,
            CommercialPerspectiveId::Mastering => WorkspaceLayoutPresetId::MasteringDelivery,
            CommercialPerspectiveId::Scoring => WorkspaceLayoutPresetId::FilmScoringTimecode,
            CommercialPerspectiveId::LivePerformance => {
                WorkspaceLayoutPresetId::LivePerformanceStage
            }
        }
    }

    fn recompute_layout(&mut self) {
        let (grid, budget) = Self::solve_layout(
            &self.solver,
            &self.workspace_state,
            self.viewport_width_px,
            self.viewport_height_px,
            self.scale_factor,
        );
        self.last_grid = grid;
        self.last_budget = budget;
    }

    fn solve_layout(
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

    #[test]
    fn default_shell_bridge_initializes_preset_breadcrumb_and_budget() {
        let bridge = NavigationShellBridge::new();
        assert_eq!(
            bridge.active_preset(),
            WorkspaceLayoutPresetId::ArrangementBalanced
        );
        assert_eq!(bridge.list_presets().len(), 6);
        assert_eq!(bridge.breadcrumbs().len(), 1);
        assert!(!bridge.can_go_back());
        assert!(!bridge.can_go_forward());
        assert!(!bridge.palette_session().is_open);
        assert!(bridge.current_grid().all_within_viewport());
        assert!(!bridge.current_grid().has_overlap());
        assert!(bridge.current_budget().is_within_hard_ceiling());
        assert!(bridge.audit_shortcuts().is_clean());
    }

    #[test]
    fn switching_layout_presets_updates_perspective_sidebar_and_notice() {
        let mut bridge = NavigationShellBridge::new();
        bridge.apply_preset(WorkspaceLayoutPresetId::MixingConsoleFocus);
        assert_eq!(
            bridge.active_preset(),
            WorkspaceLayoutPresetId::MixingConsoleFocus
        );
        assert_eq!(
            bridge.workspace_state().active_perspective,
            CommercialPerspectiveId::Mixing
        );
        assert_eq!(
            bridge.workspace_state().active_slot,
            ActiveStudioSlotId::Mixer
        );
        assert!(!bridge.workspace_state().left_sidebar_open);
        assert!(bridge.workspace_state().right_sidebar_open);
        assert!(bridge.status_notice_zh().contains("混音控台聚焦"));

        bridge.apply_preset(WorkspaceLayoutPresetId::CompactSinglePane);
        assert!(!bridge.workspace_state().left_sidebar_open);
        assert!(!bridge.workspace_state().right_sidebar_open);
        assert!(!bridge.workspace_state().bottom_drawer_expanded);
    }

    #[test]
    fn preset_lookup_by_code_rejects_unknown_id_in_chinese() {
        let mut bridge = NavigationShellBridge::new();
        bridge
            .apply_preset_by_code("mastering_delivery")
            .expect("valid preset code");
        assert_eq!(
            bridge.active_preset(),
            WorkspaceLayoutPresetId::MasteringDelivery
        );

        let err = bridge
            .apply_preset_by_code("unknown_preset")
            .expect_err("unknown preset must fail");
        assert!(err.to_string().contains("未找到工作区布局预设"));
    }

    #[test]
    fn breadcrumb_history_supports_back_forward_and_truncates_branch() {
        let mut bridge = NavigationShellBridge::new();
        bridge.navigate_to_slot(ActiveStudioSlotId::GuitarTab);
        bridge.navigate_to_slot(ActiveStudioSlotId::ControlRoom);
        assert_eq!(bridge.breadcrumbs().len(), 3);
        assert!(bridge.can_go_back());
        assert!(!bridge.can_go_forward());

        let prev = bridge.go_back().expect("go back to guitar tab");
        assert_eq!(prev.slot, ActiveStudioSlotId::GuitarTab);
        assert!(bridge.can_go_forward());

        bridge.navigate_to_slot(ActiveStudioSlotId::FilmScoring);
        assert_eq!(bridge.breadcrumbs().len(), 3);
        assert!(!bridge.can_go_forward());
        assert_eq!(
            bridge.current_breadcrumb().expect("current").slot,
            ActiveStudioSlotId::FilmScoring
        );
    }

    #[test]
    fn breadcrumb_history_deduplicates_consecutive_and_enforces_bound() {
        let mut bridge = NavigationShellBridge::new();
        bridge.navigate_to_slot(ActiveStudioSlotId::PianoRoll);
        assert_eq!(bridge.breadcrumbs().len(), 1);

        for idx in 0..(MAX_BREADCRUMB_DEPTH + 10) {
            let slot = ActiveStudioSlotId::ALL[idx % ActiveStudioSlotId::ALL.len()];
            bridge.navigate_to_slot(slot);
        }
        assert_eq!(bridge.breadcrumbs().len(), MAX_BREADCRUMB_DEPTH);
        assert_eq!(bridge.breadcrumb_cursor(), MAX_BREADCRUMB_DEPTH - 1);
    }

    #[test]
    fn breadcrumb_boundaries_return_chinese_errors() {
        let mut bridge = NavigationShellBridge::new();
        let back_err = bridge.go_back().expect_err("at root");
        assert!(back_err.to_string().contains("无法后退"));
        let fwd_err = bridge.go_forward().expect_err("at tip");
        assert!(fwd_err.to_string().contains("无法前进"));
    }

    #[test]
    fn command_palette_search_selection_wrap_and_execution() {
        let mut bridge = NavigationShellBridge::new();
        bridge.open_command_palette();
        assert!(bridge.palette_session().is_open);

        bridge.set_palette_query("kzs");
        assert!(!bridge.palette_session().results.is_empty());
        assert!(bridge.status_notice_zh().contains("kzs"));

        let wrapped = bridge.move_palette_selection(-1);
        assert_eq!(wrapped, bridge.palette_session().results.len() - 1);

        bridge.move_palette_selection(1);
        assert_eq!(bridge.palette_session().selected_index, 0);

        let outcome = bridge
            .execute_selected_palette_action()
            .expect("execute selected hit");
        assert!(matches!(
            outcome,
            ShellPaletteActionOutcome::OpenedSlot {
                slot: ActiveStudioSlotId::ControlRoom,
                ..
            }
        ));
        assert!(!bridge.palette_session().is_open);
        assert_eq!(
            bridge
                .palette_session()
                .recent_action_ids
                .first()
                .map(String::as_str),
            Some("studio.control_room")
        );
    }

    #[test]
    fn command_palette_empty_query_result_and_unknown_action_errors() {
        let mut bridge = NavigationShellBridge::new();
        bridge.open_command_palette();
        bridge.set_palette_query("zzzz_no_match_9999");
        assert!(bridge.palette_session().results.is_empty());
        assert_eq!(bridge.move_palette_selection(1), 0);

        let empty_err = bridge
            .execute_selected_palette_action()
            .expect_err("empty selection must fail");
        assert!(empty_err.to_string().contains("检索结果为空"));

        let unknown_err = bridge
            .execute_palette_action_by_id("studio.missing")
            .expect_err("unknown action must fail");
        assert!(unknown_err.to_string().contains("未找到命令面板动作"));
    }

    #[test]
    fn focus_snapshot_capture_and_restore_across_palette_session() {
        let mut bridge = NavigationShellBridge::new();
        let custom_focus = FocusTarget {
            pane: WorkspacePaneKind::RightInspector,
            slot: ActiveStudioSlotId::Mixer,
            control_id: "inspector.eq_band_3".to_owned(),
            label_zh: "均衡器第 3 频段".to_owned(),
        };
        bridge.set_focus(custom_focus.clone(), 240);
        bridge.open_command_palette();
        assert_eq!(bridge.focus_snapshot_depth(), 1);

        bridge.set_focus(
            FocusTarget {
                pane: WorkspacePaneKind::CommandPalette,
                slot: ActiveStudioSlotId::Mixer,
                control_id: "palette.search_input".to_owned(),
                label_zh: "命令检索框".to_owned(),
            },
            0,
        );
        bridge.close_command_palette(true);
        assert_eq!(bridge.active_focus(), &custom_focus);
        assert_eq!(bridge.focus_scroll_offset_px(), 240);
        assert_eq!(bridge.focus_snapshot_depth(), 0);
        assert!(bridge.restore_last_focus_snapshot().is_err());
    }

    #[test]
    fn focus_snapshot_stack_respects_max_depth() {
        let mut bridge = NavigationShellBridge::new();
        for idx in 0..(MAX_FOCUS_SNAPSHOT_DEPTH + 6) {
            bridge.capture_focus_snapshot(&format!("快照 {idx}"));
        }
        assert_eq!(bridge.focus_snapshot_depth(), MAX_FOCUS_SNAPSHOT_DEPTH);
    }

    #[test]
    fn viewport_update_adapts_compact_and_4k_and_rejects_invalid_dims() {
        let mut bridge = NavigationShellBridge::new();
        let compact = bridge
            .update_viewport(1024.0, 720.0, 1.5)
            .expect("compact viewport");
        assert_eq!(compact.tier, ViewportTier::CompactNarrow);
        assert!(compact.all_within_viewport());
        assert!(!compact.has_overlap());

        let wide = bridge
            .update_viewport(3840.0, 2160.0, 2.0)
            .expect("4k viewport");
        assert_eq!(wide.tier, ViewportTier::UltrawideOr4k);
        assert!(wide.all_within_viewport());
        assert!(!wide.has_overlap());

        let err = bridge
            .update_viewport(f32::INFINITY, 1080.0, 1.0)
            .expect_err("invalid viewport");
        assert!(err.to_string().contains("视口尺寸无效"));
    }

    #[test]
    fn summary_reflects_live_navigation_shell_state() {
        let mut bridge = NavigationShellBridge::new();
        bridge.apply_preset(WorkspaceLayoutPresetId::FilmScoringTimecode);
        bridge.open_command_palette();
        bridge.set_palette_query("mb");
        let summary = bridge.summary();
        assert_eq!(summary.preset_title_zh, "配乐时间码视图");
        assert_eq!(summary.perspective_title_zh, "影视配乐");
        assert!(summary.palette_open);
        assert_eq!(summary.palette_query, "mb");
        assert!(summary.can_go_back);
        assert!(!summary.can_go_forward);
        assert!(summary.focus_snapshot_depth >= 1);
    }
}
