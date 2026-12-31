use unbound_daw_core::timebase::{BeatUnit, PPQ, Tick, TimeSignature};
use unbound_daw_core::workspace_ergonomics::{
    AdaptiveDensityPreset, AdaptiveGridConfig, CanvasSurface, GestureBus, GridDivision, GridMode,
    ModifierHintItem, ModifierState, ResolvedGrid, SnapEvalResult, SnapMode, ViewportSnapshot,
    WorkflowDockRegistry, ZoomHistoryStack, compute_adaptive_grid, evaluate_snap,
};

use crate::views::workspace_ergonomics::copy::COPY_STATUS_READY;
use crate::views::workspace_ergonomics::types::{
    WorkspaceErgonomicsAction, WorkspaceErgonomicsTheme,
};

#[derive(Debug, Clone)]
pub struct WorkspaceErgonomicsState {
    pub grid_config: AdaptiveGridConfig,
    pub time_signature: Option<TimeSignature>,
    pub zoom_history: ZoomHistoryStack,
    pub gesture_bus: GestureBus,
    pub dock_registry: WorkflowDockRegistry,
    pub active_surface: CanvasSurface,
    pub held_modifiers: ModifierState,
    pub selection_range: (Tick, Tick),
    pub project_end_tick: Tick,
    pub playhead_tick: Tick,
    pub preview_clip_origin_tick: Tick,
    pub visual_theme: WorkspaceErgonomicsTheme,
    pub last_feedback_zh: String,
    pub last_density_preset: AdaptiveDensityPreset,
}

impl Default for WorkspaceErgonomicsState {
    fn default() -> Self {
        Self::new(WorkspaceErgonomicsTheme::DarkStudio)
    }
}

impl WorkspaceErgonomicsState {
    pub fn new(visual_theme: WorkspaceErgonomicsTheme) -> Self {
        let time_signature = TimeSignature::new(4, BeatUnit::Quarter).ok();
        let mut zoom_history =
            ZoomHistoryStack::new(ViewportSnapshot::new(0.0, 0.0, 0.06, 72.0, "全览视口"), 64);
        zoom_history.push(ViewportSnapshot::new(
            (PPQ * 2) as f64,
            0.0,
            0.14,
            78.0,
            "精细编曲视口",
        ));

        Self {
            grid_config: AdaptiveGridConfig {
                mode: GridMode::Adaptive(AdaptiveDensityPreset::Standard),
                snap_mode: SnapMode::Relative,
                triplet: false,
                min_readable_px: 14.0,
            },
            time_signature,
            zoom_history,
            gesture_bus: GestureBus::new(),
            dock_registry: WorkflowDockRegistry::default(),
            active_surface: CanvasSurface::Timeline,
            held_modifiers: ModifierState::ALT,
            selection_range: (Tick::new(PPQ * 4), Tick::new(PPQ * 8)),
            project_end_tick: Tick::new(PPQ * 32),
            playhead_tick: Tick::new(PPQ * 5 + 240),
            preview_clip_origin_tick: Tick::new(PPQ * 4 + 37),
            visual_theme,
            last_feedback_zh: COPY_STATUS_READY.to_string(),
            last_density_preset: AdaptiveDensityPreset::Standard,
        }
    }

    pub fn resolved_grid(&self) -> ResolvedGrid {
        let Some(time_signature) = self.time_signature else {
            return ResolvedGrid {
                division: GridDivision::Quarter,
                step_ticks: PPQ,
                spacing_px: (PPQ as f64) * self.zoom_history.current().pixels_per_tick,
                triplet: self.grid_config.triplet,
                is_adaptive: matches!(self.grid_config.mode, GridMode::Adaptive(_)),
            };
        };
        compute_adaptive_grid(
            self.zoom_history.current().pixels_per_tick,
            time_signature,
            &self.grid_config,
        )
    }

    pub fn active_gesture_hints(&self) -> Vec<ModifierHintItem> {
        self.gesture_bus
            .active_modifier_hints(self.active_surface, self.held_modifiers)
    }

    pub fn preview_relative_snap_sample(&self) -> SnapEvalResult {
        let resolved = self.resolved_grid();
        let target = Tick::new(self.preview_clip_origin_tick.get() + resolved.step_ticks + 15);
        evaluate_snap(
            self.preview_clip_origin_tick,
            target,
            resolved.step_ticks,
            self.grid_config.snap_mode,
            self.held_modifiers.ctrl,
        )
    }

    pub fn apply_viewport_width(&mut self, width_px: f32) {
        self.dock_registry.apply_viewport_width(width_px as f64);
    }

    pub fn apply_action(&mut self, action: WorkspaceErgonomicsAction) -> bool {
        match action {
            WorkspaceErgonomicsAction::ToggleAdaptiveMode => {
                match self.grid_config.mode {
                    GridMode::Adaptive(preset) => {
                        self.last_density_preset = preset;
                        let current_div = self.resolved_grid().division;
                        self.grid_config.mode = GridMode::Fixed(current_div);
                        self.last_feedback_zh = format!(
                            "已切换为固定网格：{}",
                            current_div.label_zh(self.grid_config.triplet)
                        );
                    }
                    GridMode::Fixed(_) => {
                        self.grid_config.mode = GridMode::Adaptive(self.last_density_preset);
                        self.last_feedback_zh = format!(
                            "已恢复自适应网格（{}密度）",
                            self.last_density_preset.label_zh()
                        );
                    }
                }
                true
            }
            WorkspaceErgonomicsAction::SelectDensityPreset(preset) => {
                self.last_density_preset = preset;
                self.grid_config.mode = GridMode::Adaptive(preset);
                self.last_feedback_zh = format!("自适应网格密度：{}", preset.label_zh());
                true
            }
            WorkspaceErgonomicsAction::SelectFixedDivision(div) => {
                self.grid_config.mode = GridMode::Fixed(div);
                self.last_feedback_zh =
                    format!("固定网格分度：{}", div.label_zh(self.grid_config.triplet));
                true
            }
            WorkspaceErgonomicsAction::CycleSnapMode => {
                self.grid_config.snap_mode = self.grid_config.snap_mode.next();
                self.last_feedback_zh =
                    format!("吸附模式：{}", self.grid_config.snap_mode.label_zh());
                true
            }
            WorkspaceErgonomicsAction::SetSnapMode(mode) => {
                self.grid_config.snap_mode = mode;
                self.last_feedback_zh = format!("吸附模式：{}", mode.label_zh());
                true
            }
            WorkspaceErgonomicsAction::ToggleTriplet => {
                self.grid_config.triplet = !self.grid_config.triplet;
                self.last_feedback_zh = if self.grid_config.triplet {
                    "已开启三连音网格".to_string()
                } else {
                    "已切换回常规二等分网格".to_string()
                };
                true
            }
            WorkspaceErgonomicsAction::ZoomIn => {
                self.zoom_history
                    .zoom_anchored_at_cursor(260.0, 1.45, "视口放大");
                self.last_feedback_zh = "时间轴视口已放大".to_string();
                true
            }
            WorkspaceErgonomicsAction::ZoomOut => {
                self.zoom_history
                    .zoom_anchored_at_cursor(260.0, 1.0 / 1.45, "视口缩小");
                self.last_feedback_zh = "时间轴视口已缩小".to_string();
                true
            }
            WorkspaceErgonomicsAction::ZoomUndo => {
                if let Some(snap) = self.zoom_history.undo() {
                    self.last_feedback_zh = format!("返回上一缩放：{}", snap.label);
                    true
                } else {
                    false
                }
            }
            WorkspaceErgonomicsAction::ZoomRedo => {
                if let Some(snap) = self.zoom_history.redo() {
                    self.last_feedback_zh = format!("前进下一缩放：{}", snap.label);
                    true
                } else {
                    false
                }
            }
            WorkspaceErgonomicsAction::ZoomToSelection => {
                let (start, end) = self.selection_range;
                if self
                    .zoom_history
                    .zoom_to_selection(start, end, 760.0, 0.08)
                    .is_some()
                {
                    self.last_feedback_zh = "已适配选中区域".to_string();
                    true
                } else {
                    false
                }
            }
            WorkspaceErgonomicsAction::FitFullProject => {
                self.zoom_history
                    .fit_full_project(self.project_end_tick, 760.0);
                self.last_feedback_zh = "已适配全工程范围".to_string();
                true
            }
            WorkspaceErgonomicsAction::SelectSurface(surface) => {
                self.active_surface = surface;
                self.last_feedback_zh = format!("当前手势画布：{}", surface.label_zh());
                true
            }
            WorkspaceErgonomicsAction::ToggleAltModifier => {
                self.held_modifiers.alt = !self.held_modifiers.alt;
                self.last_feedback_zh =
                    format!("修饰键预览：{}", self.held_modifiers.combo_label());
                true
            }
            WorkspaceErgonomicsAction::ToggleShiftModifier => {
                self.held_modifiers.shift = !self.held_modifiers.shift;
                self.last_feedback_zh =
                    format!("修饰键预览：{}", self.held_modifiers.combo_label());
                true
            }
            WorkspaceErgonomicsAction::ToggleCtrlModifier => {
                self.held_modifiers.ctrl = !self.held_modifiers.ctrl;
                self.last_feedback_zh =
                    format!("修饰键预览：{}", self.held_modifiers.combo_label());
                true
            }
            WorkspaceErgonomicsAction::TogglePrimaryMode => {
                let next = self.dock_registry.toggle_primary_mode();
                self.last_feedback_zh = format!("主工作区切换至：{}", next.label_zh());
                true
            }
            WorkspaceErgonomicsAction::ToggleDockView(view) => {
                let opened = self.dock_registry.toggle_view(view);
                self.last_feedback_zh = format!(
                    "{}：{}",
                    view.label_zh(),
                    if opened { "已展开" } else { "已收起" }
                );
                true
            }
            WorkspaceErgonomicsAction::ToggleTheme => {
                self.visual_theme = self.visual_theme.toggled();
                self.last_feedback_zh = format!("已切换为{}", self.visual_theme.label_zh());
                true
            }
        }
    }
}
