use std::collections::{BTreeMap, VecDeque};

use unbound_daw_core::keymap_matrix::{
    ConflictResolutionStrategy, KeymapMatrix, KeymapMatrixError, MatrixAuditReport,
    MatrixCommandId, MatrixKeyChord, MatrixPresetId, MatrixScope, PresetSwitchReport,
    RebindOutcome,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::a11y_dpi_layout::{
    DensityBreakpoint, DpiScalePreset, DpiViewportProfile, MIN_SAFE_HIT_TARGET_PX, pixel_snap,
};
use crate::views::a11y_focus_orchestrator::{
    AnnouncePoliteness, FocusControlRole, FocusKeyEvent, FocusNode, FocusOrchestrator,
    FocusRingStyle, FocusWorkspace, LiveAnnouncement, MIN_FOCUS_TARGET_PX, RouteDisposition,
    build_focus_ring_overlay_commands, enforce_min_focus_target,
};
use crate::views::a11y_visual_guard::{
    A11yContrastMatrixReport, A11yTokenOverride, CvdSimulationMode, audit_contrast_matrix,
    compute_a11y_token_override,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const HUD_MIN_FONT_SCALE: f32 = 0.85;
pub const HUD_MAX_FONT_SCALE: f32 = 2.0;
pub const HUD_DEFAULT_FONT_SCALE: f32 = 1.0;
pub const MAX_HUD_ANNOUNCEMENT_QUEUE: usize = 64;
pub const MAX_HUD_CONFLICT_SUMMARIES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HudAnnouncementCategory {
    Focus,
    Contrast,
    FontScale,
    ModalTrap,
    DpiViewport,
    ShortcutConflict,
    System,
}

impl HudAnnouncementCategory {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Focus => "焦点导航",
            Self::Contrast => "对比度模式",
            Self::FontScale => "字号缩放",
            Self::ModalTrap => "模态焦点",
            Self::DpiViewport => "缩放适配",
            Self::ShortcutConflict => "快捷键冲突",
            Self::System => "系统播报",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HudAnnouncementEntry {
    pub sequence: u64,
    pub politeness: AnnouncePoliteness,
    pub category: HudAnnouncementCategory,
    pub message: String,
    pub source_node_id: Option<String>,
    pub workspace: FocusWorkspace,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FocusRingHudSnapshot {
    pub active_workspace: FocusWorkspace,
    pub focused_node_id: Option<String>,
    pub focused_label: Option<String>,
    pub focused_role: Option<FocusControlRole>,
    pub target_bounds: Option<Rect>,
    pub modal_trapped: bool,
    pub trap_depth: usize,
    pub text_input_guard_active: bool,
    pub ring_contrast_vs_inner: f64,
    pub ring_contrast_vs_zone: f64,
    pub ring_contrast_vs_node: f64,
    pub ring_meets_threshold: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutConflictSnapshot {
    pub active_preset: MatrixPresetId,
    pub preset_label_zh: &'static str,
    pub total_bindings: usize,
    pub customized_count: usize,
    pub same_scope_conflict_count: usize,
    pub reserved_key_violation_count: usize,
    pub shadowing_count: usize,
    pub is_clean: bool,
    pub is_zero_blocking: bool,
    pub summary_label_zh: String,
    pub conflict_messages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccessibilityHudSnapshot {
    pub effective_theme: DawThemeId,
    pub theme_label_zh: &'static str,
    pub high_contrast_enabled: bool,
    pub contrast_override_enabled: bool,
    pub cvd_mode: CvdSimulationMode,
    pub font_scale: f32,
    pub effective_font_size_px: f32,
    pub min_hit_target_px: f32,
    pub dpi_scale_factor: f32,
    pub dpi_preset: DpiScalePreset,
    pub density_breakpoint: DensityBreakpoint,
    pub focus: FocusRingHudSnapshot,
    pub shortcuts: ShortcutConflictSnapshot,
    pub pending_announcements: usize,
    pub total_emitted_announcements: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccessibilityHudBridge {
    orchestrator: FocusOrchestrator,
    keymap_matrix: KeymapMatrix,
    base_theme: DawThemeId,
    high_contrast_enabled: bool,
    contrast_override_enabled: bool,
    cvd_mode: CvdSimulationMode,
    font_scale: f32,
    dpi_profile: DpiViewportProfile,
    ring_style: FocusRingStyle,
    token_override: A11yTokenOverride,
    focus_snapshot: FocusRingHudSnapshot,
    shortcut_snapshot: ShortcutConflictSnapshot,
    announcement_queue: VecDeque<HudAnnouncementEntry>,
    category_counts: BTreeMap<HudAnnouncementCategory, u64>,
    last_synced_orchestrator_seq: u64,
    next_announcement_seq: u64,
    total_emitted_announcements: u64,
}

impl Default for AccessibilityHudBridge {
    fn default() -> Self {
        Self::new(DawThemeId::Dark, MatrixPresetId::Standard)
    }
}

impl AccessibilityHudBridge {
    #[must_use]
    pub fn new(base_theme: DawThemeId, keymap_preset: MatrixPresetId) -> Self {
        let high_contrast_enabled = base_theme.is_high_contrast();
        let effective_theme = if high_contrast_enabled {
            DawThemeId::HighContrast
        } else {
            base_theme
        };
        let orchestrator = FocusOrchestrator::new(effective_theme);
        let keymap_matrix = KeymapMatrix::from_preset(keymap_preset);
        let dpi_profile = DpiViewportProfile::from_logical(1280.0, 800.0, 1.0);
        let ring_style = FocusRingStyle::from_theme(effective_theme);
        let token_override = compute_a11y_token_override(effective_theme);
        let focus_snapshot = build_focus_hud_snapshot(&orchestrator, ring_style);
        let shortcut_snapshot = build_shortcut_conflict_snapshot(&keymap_matrix);

        Self {
            orchestrator,
            keymap_matrix,
            base_theme,
            high_contrast_enabled,
            contrast_override_enabled: true,
            cvd_mode: CvdSimulationMode::Normal,
            font_scale: HUD_DEFAULT_FONT_SCALE,
            dpi_profile,
            ring_style,
            token_override,
            focus_snapshot,
            shortcut_snapshot,
            announcement_queue: VecDeque::with_capacity(MAX_HUD_ANNOUNCEMENT_QUEUE),
            category_counts: BTreeMap::new(),
            last_synced_orchestrator_seq: 0,
            next_announcement_seq: 1,
            total_emitted_announcements: 0,
        }
    }

    #[must_use]
    pub fn base_theme(&self) -> DawThemeId {
        self.base_theme
    }

    #[must_use]
    pub fn effective_theme(&self) -> DawThemeId {
        if self.high_contrast_enabled {
            DawThemeId::HighContrast
        } else {
            self.base_theme
        }
    }

    #[must_use]
    pub fn is_high_contrast_enabled(&self) -> bool {
        self.high_contrast_enabled
    }

    #[must_use]
    pub fn is_contrast_override_enabled(&self) -> bool {
        self.contrast_override_enabled
    }

    #[must_use]
    pub fn cvd_mode(&self) -> CvdSimulationMode {
        self.cvd_mode
    }

    #[must_use]
    pub fn font_scale(&self) -> f32 {
        self.font_scale
    }

    #[must_use]
    pub fn effective_font_size_px(&self) -> f32 {
        let base_px = self.dpi_profile.breakpoint.font_size_px();
        (base_px * self.font_scale).max(10.0)
    }

    #[must_use]
    pub fn min_hit_target_px(&self) -> f32 {
        self.dpi_profile
            .breakpoint
            .min_hit_target_px()
            .max(MIN_SAFE_HIT_TARGET_PX)
            .max(MIN_FOCUS_TARGET_PX)
    }

    #[must_use]
    pub fn dpi_profile(&self) -> DpiViewportProfile {
        self.dpi_profile
    }

    #[must_use]
    pub fn ring_style(&self) -> FocusRingStyle {
        self.ring_style
    }

    #[must_use]
    pub fn token_override(&self) -> A11yTokenOverride {
        self.token_override
    }

    #[must_use]
    pub fn focus_snapshot(&self) -> &FocusRingHudSnapshot {
        &self.focus_snapshot
    }

    #[must_use]
    pub fn shortcut_snapshot(&self) -> &ShortcutConflictSnapshot {
        &self.shortcut_snapshot
    }

    #[must_use]
    pub fn keymap_matrix(&self) -> &KeymapMatrix {
        &self.keymap_matrix
    }

    #[must_use]
    pub fn orchestrator(&self) -> &FocusOrchestrator {
        &self.orchestrator
    }

    #[must_use]
    pub fn pending_announcement_count(&self) -> usize {
        self.announcement_queue.len()
    }

    #[must_use]
    pub fn total_emitted_announcements(&self) -> u64 {
        self.total_emitted_announcements
    }

    #[must_use]
    pub fn category_count(&self, category: HudAnnouncementCategory) -> u64 {
        self.category_counts.get(&category).copied().unwrap_or(0)
    }

    #[must_use]
    pub fn pixel_snap_metric(&self, logical_px: f32) -> f32 {
        pixel_snap(logical_px, self.dpi_profile.scale_factor)
    }

    #[must_use]
    pub fn focus_ring_overlay_commands(&self, viewport_size: Vec2) -> Vec<Draw2dCommand> {
        let Some(bounds) = self.focus_snapshot.target_bounds else {
            return Vec::new();
        };
        let max_w = viewport_size.x.max(MIN_FOCUS_TARGET_PX);
        let max_h = viewport_size.y.max(MIN_FOCUS_TARGET_PX);
        let width = bounds.size.x.clamp(MIN_FOCUS_TARGET_PX, max_w);
        let height = bounds.size.y.clamp(MIN_FOCUS_TARGET_PX, max_h);
        let origin_x = bounds.origin.x.clamp(0.0, (max_w - width).max(0.0));
        let origin_y = bounds.origin.y.clamp(0.0, (max_h - height).max(0.0));
        let target_rect = Rect::new(origin_x, origin_y, width, height);
        build_focus_ring_overlay_commands(target_rect, self.effective_theme(), 6.0)
    }

    #[must_use]
    pub fn audit_contrast(&self) -> A11yContrastMatrixReport {
        audit_contrast_matrix(self.effective_theme(), self.contrast_override_enabled)
    }

    #[must_use]
    pub fn audit_shortcuts(&self) -> MatrixAuditReport {
        self.keymap_matrix.audit_matrix()
    }

    #[must_use]
    pub fn hud_snapshot(&self) -> AccessibilityHudSnapshot {
        let effective_theme = self.effective_theme();
        AccessibilityHudSnapshot {
            effective_theme,
            theme_label_zh: theme_label_zh(effective_theme),
            high_contrast_enabled: self.high_contrast_enabled,
            contrast_override_enabled: self.contrast_override_enabled,
            cvd_mode: self.cvd_mode,
            font_scale: self.font_scale,
            effective_font_size_px: self.effective_font_size_px(),
            min_hit_target_px: self.min_hit_target_px(),
            dpi_scale_factor: self.dpi_profile.scale_factor,
            dpi_preset: self.dpi_profile.scale_preset,
            density_breakpoint: self.dpi_profile.breakpoint,
            focus: self.focus_snapshot.clone(),
            shortcuts: self.shortcut_snapshot.clone(),
            pending_announcements: self.announcement_queue.len(),
            total_emitted_announcements: self.total_emitted_announcements,
        }
    }

    pub fn set_base_theme(&mut self, theme: DawThemeId) -> bool {
        if self.base_theme == theme && !theme.is_high_contrast() {
            return false;
        }
        let changed = self.base_theme != theme;
        self.base_theme = theme;
        if theme.is_high_contrast() {
            self.high_contrast_enabled = true;
        }
        self.refresh_visual_tokens();
        self.refresh_focus_snapshot();
        if changed {
            self.push_announcement(
                AnnouncePoliteness::Polite,
                HudAnnouncementCategory::Contrast,
                format!(
                    "已切换界面主题，当前对比度模式：{}",
                    theme_label_zh(self.effective_theme())
                ),
                self.focus_snapshot.focused_node_id.clone(),
                self.orchestrator.active_workspace,
            );
        }
        changed
    }

    pub fn set_high_contrast(&mut self, enabled: bool) -> bool {
        if self.high_contrast_enabled == enabled {
            return false;
        }
        self.high_contrast_enabled = enabled;
        self.refresh_visual_tokens();
        self.refresh_focus_snapshot();
        let message = if enabled {
            "已开启高对比度模式，焦点环与边框对比度已增强"
        } else {
            "已关闭高对比度模式，已恢复常规工作室主题"
        };
        self.push_announcement(
            AnnouncePoliteness::Assertive,
            HudAnnouncementCategory::Contrast,
            message.to_string(),
            self.focus_snapshot.focused_node_id.clone(),
            self.orchestrator.active_workspace,
        );
        true
    }

    pub fn set_contrast_override(&mut self, enabled: bool) -> bool {
        if self.contrast_override_enabled == enabled {
            return false;
        }
        self.contrast_override_enabled = enabled;
        self.refresh_visual_tokens();
        self.refresh_focus_snapshot();
        let message = if enabled {
            "已启用无障碍边框与文本对比度增强"
        } else {
            "已停用无障碍对比度增强覆盖"
        };
        self.push_announcement(
            AnnouncePoliteness::Polite,
            HudAnnouncementCategory::Contrast,
            message.to_string(),
            self.focus_snapshot.focused_node_id.clone(),
            self.orchestrator.active_workspace,
        );
        true
    }

    pub fn set_cvd_mode(&mut self, mode: CvdSimulationMode) -> bool {
        if self.cvd_mode == mode {
            return false;
        }
        self.cvd_mode = mode;
        true
    }

    pub fn set_font_scale(&mut self, raw_scale: f32) -> bool {
        let next = sanitize_font_scale(raw_scale);
        if (next - self.font_scale).abs() <= 1e-4 {
            return false;
        }
        self.font_scale = next;
        let percent = (next * 100.0).round() as u32;
        self.push_announcement(
            AnnouncePoliteness::Polite,
            HudAnnouncementCategory::FontScale,
            format!("已调整界面字号缩放至 {percent}%"),
            self.focus_snapshot.focused_node_id.clone(),
            self.orchestrator.active_workspace,
        );
        true
    }

    pub fn update_viewport(
        &mut self,
        logical_width_px: f32,
        logical_height_px: f32,
        scale_factor: f32,
    ) -> bool {
        let next =
            DpiViewportProfile::from_logical(logical_width_px, logical_height_px, scale_factor);
        let changed = next != self.dpi_profile;
        let breakpoint_changed = next.breakpoint != self.dpi_profile.breakpoint;
        let scale_changed = (next.scale_factor - self.dpi_profile.scale_factor).abs() > 1e-3;
        self.dpi_profile = next;
        if changed && (breakpoint_changed || scale_changed) {
            self.push_announcement(
                AnnouncePoliteness::Polite,
                HudAnnouncementCategory::DpiViewport,
                format!(
                    "已同步显示缩放 {}%，当前布局密度：{}",
                    next.scale_preset.percent(),
                    next.breakpoint.label()
                ),
                self.focus_snapshot.focused_node_id.clone(),
                self.orchestrator.active_workspace,
            );
        }
        changed
    }

    pub fn sync_focus_node(&mut self, node_id: &str) -> RouteDisposition {
        let disposition = self.orchestrator.focus_node(node_id);
        self.sync_orchestrator_announcements(HudAnnouncementCategory::Focus);
        self.refresh_focus_snapshot();
        disposition
    }

    pub fn set_workspace_visible(&mut self, workspace: FocusWorkspace, visible: bool) {
        self.orchestrator.set_workspace_visible(workspace, visible);
        self.sync_orchestrator_announcements(HudAnnouncementCategory::Focus);
        self.refresh_focus_snapshot();
    }

    pub fn handle_key_event(&mut self, event: FocusKeyEvent) -> RouteDisposition {
        let disposition = self.orchestrator.handle_key_event(event);
        let category = match &disposition {
            RouteDisposition::ModalTrapEntered { .. }
            | RouteDisposition::ModalTrapExited { .. } => HudAnnouncementCategory::ModalTrap,
            _ => HudAnnouncementCategory::Focus,
        };
        self.sync_orchestrator_announcements(category);
        self.refresh_focus_snapshot();
        disposition
    }

    pub fn push_modal_trap(
        &mut self,
        trap_id: impl Into<String>,
        title: impl Into<String>,
        nodes: Vec<FocusNode>,
    ) -> RouteDisposition {
        let mut node_ids = Vec::with_capacity(nodes.len());
        for node in nodes {
            let id = node.id.clone();
            let _ = self.orchestrator.graph.register_node(node);
            if !id.trim().is_empty() {
                node_ids.push(id);
            }
        }
        let disposition = self.orchestrator.push_trap(trap_id, title, node_ids);
        self.sync_orchestrator_announcements(HudAnnouncementCategory::ModalTrap);
        self.refresh_focus_snapshot();
        disposition
    }

    pub fn pop_modal_trap(&mut self) -> RouteDisposition {
        let disposition = self.orchestrator.pop_trap();
        self.sync_orchestrator_announcements(HudAnnouncementCategory::ModalTrap);
        self.refresh_focus_snapshot();
        disposition
    }

    pub fn switch_keymap_preset(
        &mut self,
        preset: MatrixPresetId,
        preserve_overrides: bool,
    ) -> PresetSwitchReport {
        let report = self.keymap_matrix.switch_preset(preset, preserve_overrides);
        self.refresh_shortcut_snapshot();
        let message = if self.shortcut_snapshot.is_zero_blocking {
            format!(
                "已切换快捷键预设为「{}」，当前无阻断性冲突",
                preset.label_zh()
            )
        } else {
            format!(
                "已切换快捷键预设为「{}」，{}",
                preset.label_zh(),
                self.shortcut_snapshot.summary_label_zh
            )
        };
        self.push_announcement(
            AnnouncePoliteness::Polite,
            HudAnnouncementCategory::ShortcutConflict,
            message,
            self.focus_snapshot.focused_node_id.clone(),
            self.orchestrator.active_workspace,
        );
        report
    }

    pub fn rebind_shortcut(
        &mut self,
        command: MatrixCommandId,
        scope: MatrixScope,
        chord: MatrixKeyChord,
        strategy: Option<ConflictResolutionStrategy>,
    ) -> Result<RebindOutcome, KeymapMatrixError> {
        let result = self.keymap_matrix.rebind(command, scope, chord, strategy);
        match &result {
            Ok(outcome) => {
                self.refresh_shortcut_snapshot();
                let warning_count = outcome.remaining_warnings.len();
                let message = if warning_count == 0 {
                    format!("已更新快捷键为 {}，未检测到冲突", chord.display_text())
                } else {
                    format!(
                        "已更新快捷键为 {}，存在 {warning_count} 项作用域遮蔽提醒",
                        chord.display_text()
                    )
                };
                self.push_announcement(
                    AnnouncePoliteness::Polite,
                    HudAnnouncementCategory::ShortcutConflict,
                    message,
                    self.focus_snapshot.focused_node_id.clone(),
                    self.orchestrator.active_workspace,
                );
            }
            Err(err) => {
                self.refresh_shortcut_snapshot();
                self.push_announcement(
                    AnnouncePoliteness::Assertive,
                    HudAnnouncementCategory::ShortcutConflict,
                    format!("快捷键更新未生效：{err}"),
                    self.focus_snapshot.focused_node_id.clone(),
                    self.orchestrator.active_workspace,
                );
            }
        }
        result
    }

    pub fn reset_shortcut(&mut self, command: MatrixCommandId) {
        self.keymap_matrix.reset_command(command);
        self.refresh_shortcut_snapshot();
        self.push_announcement(
            AnnouncePoliteness::Polite,
            HudAnnouncementCategory::ShortcutConflict,
            "已将该命令快捷键恢复为预设默认值".to_string(),
            self.focus_snapshot.focused_node_id.clone(),
            self.orchestrator.active_workspace,
        );
    }

    pub fn reset_all_shortcuts(&mut self) {
        self.keymap_matrix.reset_all();
        self.refresh_shortcut_snapshot();
        self.push_announcement(
            AnnouncePoliteness::Polite,
            HudAnnouncementCategory::ShortcutConflict,
            format!(
                "已重置全部快捷键为「{}」默认方案",
                self.keymap_matrix.active_preset().label_zh()
            ),
            self.focus_snapshot.focused_node_id.clone(),
            self.orchestrator.active_workspace,
        );
    }

    pub fn refresh_shortcut_snapshot(&mut self) {
        self.shortcut_snapshot = build_shortcut_conflict_snapshot(&self.keymap_matrix);
    }

    pub fn announce(
        &mut self,
        politeness: AnnouncePoliteness,
        category: HudAnnouncementCategory,
        message: impl Into<String>,
    ) -> u64 {
        let node_id = self.focus_snapshot.focused_node_id.clone();
        let workspace = self.orchestrator.active_workspace;
        self.push_announcement(politeness, category, message.into(), node_id, workspace)
    }

    pub fn drain_announcements(&mut self) -> Vec<HudAnnouncementEntry> {
        self.announcement_queue.drain(..).collect()
    }

    #[must_use]
    pub fn latest_announcement(&self) -> Option<&HudAnnouncementEntry> {
        self.announcement_queue.back()
    }

    fn refresh_visual_tokens(&mut self) {
        let effective = self.effective_theme();
        self.orchestrator.set_theme(effective);
        self.ring_style = FocusRingStyle::from_theme(effective);
        self.token_override = compute_a11y_token_override(effective);
    }

    fn refresh_focus_snapshot(&mut self) {
        self.focus_snapshot = build_focus_hud_snapshot(&self.orchestrator, self.ring_style);
    }

    fn sync_orchestrator_announcements(&mut self, default_category: HudAnnouncementCategory) {
        let last_seq = self.last_synced_orchestrator_seq;
        let fresh: Vec<LiveAnnouncement> = self
            .orchestrator
            .announcements
            .history()
            .iter()
            .filter(|entry| entry.sequence > last_seq)
            .cloned()
            .collect();

        let source_node_id = self.orchestrator.focused_id().map(str::to_string);
        let workspace = self.orchestrator.active_workspace;

        for entry in fresh {
            self.last_synced_orchestrator_seq =
                self.last_synced_orchestrator_seq.max(entry.sequence);
            self.push_announcement(
                entry.politeness,
                default_category,
                entry.message,
                source_node_id.clone(),
                workspace,
            );
        }
    }

    fn push_announcement(
        &mut self,
        politeness: AnnouncePoliteness,
        category: HudAnnouncementCategory,
        message: String,
        source_node_id: Option<String>,
        workspace: FocusWorkspace,
    ) -> u64 {
        let sequence = self.next_announcement_seq;
        self.next_announcement_seq = self.next_announcement_seq.saturating_add(1);
        self.total_emitted_announcements = self.total_emitted_announcements.saturating_add(1);

        let counter = self.category_counts.entry(category).or_insert(0);
        *counter = counter.saturating_add(1);

        if self.announcement_queue.len() >= MAX_HUD_ANNOUNCEMENT_QUEUE {
            let _ = self.announcement_queue.pop_front();
        }
        self.announcement_queue.push_back(HudAnnouncementEntry {
            sequence,
            politeness,
            category,
            message,
            source_node_id,
            workspace,
        });
        sequence
    }
}

#[must_use]
fn sanitize_font_scale(raw_scale: f32) -> f32 {
    if raw_scale.is_finite() {
        raw_scale.clamp(HUD_MIN_FONT_SCALE, HUD_MAX_FONT_SCALE)
    } else {
        HUD_DEFAULT_FONT_SCALE
    }
}

#[must_use]
fn build_focus_hud_snapshot(
    orchestrator: &FocusOrchestrator,
    ring_style: FocusRingStyle,
) -> FocusRingHudSnapshot {
    let node = orchestrator.focused_node();
    FocusRingHudSnapshot {
        active_workspace: orchestrator.active_workspace,
        focused_node_id: node.map(|item| item.id.clone()),
        focused_label: node.map(|item| item.label.clone()),
        focused_role: node.map(|item| item.role),
        target_bounds: node.map(|item| enforce_min_focus_target(item.bounds)),
        modal_trapped: orchestrator.is_modal_trapped(),
        trap_depth: orchestrator.trap_depth(),
        text_input_guard_active: orchestrator.is_text_input_focused(),
        ring_contrast_vs_inner: ring_style.outer_vs_inner_contrast(),
        ring_contrast_vs_zone: ring_style.outer_vs_zone_contrast(),
        ring_contrast_vs_node: ring_style.outer_vs_node_contrast(),
        ring_meets_threshold: ring_style.meets_contrast_threshold(),
    }
}

#[must_use]
fn build_shortcut_conflict_snapshot(matrix: &KeymapMatrix) -> ShortcutConflictSnapshot {
    let audit = matrix.audit_matrix();
    let active_preset = matrix.active_preset();
    let same_scope_conflict_count = audit.same_scope_conflicts.len();
    let reserved_key_violation_count = audit.reserved_key_violations.len();
    let shadowing_count = audit.shadowing_findings.len();
    let is_clean = audit.is_clean();
    let is_zero_blocking = audit.is_zero_blocking();

    let mut conflict_messages = Vec::new();
    for item in audit
        .reserved_key_violations
        .iter()
        .chain(audit.same_scope_conflicts.iter())
        .chain(audit.shadowing_findings.iter())
        .take(MAX_HUD_CONFLICT_SUMMARIES)
    {
        conflict_messages.push(item.message_zh.clone());
    }

    let summary_label_zh = if is_clean {
        "零冲突".to_string()
    } else {
        format!(
            "同域冲突 {same_scope_conflict_count} 项，保留键违例 {reserved_key_violation_count} 项，遮蔽提醒 {shadowing_count} 项"
        )
    };

    ShortcutConflictSnapshot {
        active_preset,
        preset_label_zh: active_preset.label_zh(),
        total_bindings: matrix.effective_bindings().len(),
        customized_count: matrix.overrides().len(),
        same_scope_conflict_count,
        reserved_key_violation_count,
        shadowing_count,
        is_clean,
        is_zero_blocking,
        summary_label_zh,
        conflict_messages,
    }
}

#[must_use]
const fn theme_label_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => "深色工作室",
        DawThemeId::Light => "浅色日间",
        DawThemeId::WarmAnalog => "暖调模拟",
        DawThemeId::HighContrast => "高对比度无障碍",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::a11y_focus_orchestrator::{FocusKey, GridCoord, KeyModifiers};
    use unbound_daw_core::keymap_matrix::{MatrixKeyCode, MatrixModifiers};

    #[test]
    fn default_hud_bridge_initializes_all_four_domains() {
        let bridge = AccessibilityHudBridge::default();
        let snap = bridge.hud_snapshot();

        assert_eq!(snap.effective_theme, DawThemeId::Dark);
        assert_eq!(snap.theme_label_zh, "深色工作室");
        assert!(!snap.high_contrast_enabled);
        assert!(snap.contrast_override_enabled);
        assert!((snap.font_scale - HUD_DEFAULT_FONT_SCALE).abs() < 1e-4);
        assert!(snap.min_hit_target_px >= 24.0);
        assert!(snap.focus.focused_node_id.is_some());
        assert!(snap.focus.ring_meets_threshold);
        assert!(snap.shortcuts.is_zero_blocking);
        assert_eq!(snap.shortcuts.active_preset, MatrixPresetId::Standard);
        assert_eq!(snap.shortcuts.preset_label_zh, "标准默认方案");
        assert_eq!(snap.pending_announcements, 0);
    }

    #[test]
    fn high_contrast_toggle_enhances_contrast_and_restores_base_theme() {
        let mut bridge =
            AccessibilityHudBridge::new(DawThemeId::WarmAnalog, MatrixPresetId::Standard);
        assert_eq!(bridge.effective_theme(), DawThemeId::WarmAnalog);

        assert!(bridge.set_high_contrast(true));
        assert!(!bridge.set_high_contrast(true));
        assert_eq!(bridge.effective_theme(), DawThemeId::HighContrast);
        assert!(bridge.focus_snapshot().ring_contrast_vs_inner >= 7.0);
        assert!(bridge.audit_contrast().all_passed());

        assert!(bridge.set_high_contrast(false));
        assert_eq!(bridge.effective_theme(), DawThemeId::WarmAnalog);

        let drained = bridge.drain_announcements();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].politeness, AnnouncePoliteness::Assertive);
        assert_eq!(drained[0].category, HudAnnouncementCategory::Contrast);
        assert!(drained[0].message.contains("高对比度"));
        assert!(drained[1].message.contains("已关闭"));
    }

    #[test]
    fn contrast_override_and_base_theme_switching_emit_chinese_announcements() {
        let mut bridge = AccessibilityHudBridge::new(DawThemeId::Light, MatrixPresetId::Standard);
        assert!(bridge.set_base_theme(DawThemeId::Dark));
        assert!(!bridge.set_base_theme(DawThemeId::Dark));
        assert!(bridge.set_contrast_override(false));
        assert!(!bridge.set_contrast_override(false));
        assert!(bridge.set_contrast_override(true));

        let events = bridge.drain_announcements();
        assert_eq!(events.len(), 3);
        assert!(
            events
                .iter()
                .all(|item| item.category == HudAnnouncementCategory::Contrast)
        );
        assert!(events[0].message.contains("深色工作室"));
        assert!(events[1].message.contains("已停用"));
        assert!(events[2].message.contains("已启用"));
    }

    #[test]
    fn font_scale_clamps_bounds_and_recovers_from_non_finite_values() {
        let mut bridge = AccessibilityHudBridge::default();
        let base_size = bridge.effective_font_size_px();

        assert!(bridge.set_font_scale(3.0));
        assert!((bridge.font_scale() - HUD_MAX_FONT_SCALE).abs() < 1e-4);
        assert!(bridge.effective_font_size_px() > base_size);

        assert!(bridge.set_font_scale(0.2));
        assert!((bridge.font_scale() - HUD_MIN_FONT_SCALE).abs() < 1e-4);

        assert!(bridge.set_font_scale(f32::NAN));
        assert!((bridge.font_scale() - HUD_DEFAULT_FONT_SCALE).abs() < 1e-4);
        assert!(!bridge.set_font_scale(f32::INFINITY));

        let events = bridge.drain_announcements();
        assert_eq!(events.len(), 3);
        assert!(
            events
                .iter()
                .all(|item| item.category == HudAnnouncementCategory::FontScale)
        );
        assert!(events[0].message.contains("200%"));
        assert!(events[1].message.contains("85%"));
        assert!(events[2].message.contains("100%"));
    }

    #[test]
    fn focus_ring_tracking_follows_tab_and_f6_navigation() {
        let mut bridge = AccessibilityHudBridge::default();
        let start_node = bridge.focus_snapshot().focused_node_id.clone();

        let tab_result = bridge.handle_key_event(FocusKeyEvent::plain(FocusKey::Tab));
        assert!(matches!(tab_result, RouteDisposition::FocusMoved { .. }));
        assert_ne!(bridge.focus_snapshot().focused_node_id, start_node);

        let f6_result = bridge.handle_key_event(FocusKeyEvent::plain(FocusKey::F6));
        assert!(matches!(
            f6_result,
            RouteDisposition::FocusMoved {
                workspace_changed: true,
                ..
            }
        ));

        let events = bridge.drain_announcements();
        assert!(events.len() >= 2);
        assert!(
            events
                .iter()
                .all(|item| item.category == HudAnnouncementCategory::Focus)
        );
    }

    #[test]
    fn modal_trap_push_and_escape_restore_focus_and_emit_assertive_events() {
        let mut bridge = AccessibilityHudBridge::default();
        let original_focus = bridge.focus_snapshot().focused_node_id.clone();

        let nodes = vec![
            FocusNode::new(
                "hud.modal.confirm",
                FocusWorkspace::Transport,
                "确认操作",
                FocusControlRole::Button,
                GridCoord::new(0, 0),
                Rect::new(120.0, 120.0, 96.0, 32.0),
            ),
            FocusNode::new(
                "hud.modal.cancel",
                FocusWorkspace::Transport,
                "取消",
                FocusControlRole::Button,
                GridCoord::new(0, 1),
                Rect::new(228.0, 120.0, 80.0, 32.0),
            ),
        ];

        let entered = bridge.push_modal_trap("a11y_confirm", "无障碍设置确认", nodes);
        assert!(matches!(entered, RouteDisposition::ModalTrapEntered { .. }));
        assert!(bridge.focus_snapshot().modal_trapped);
        assert_eq!(bridge.focus_snapshot().trap_depth, 1);

        let exited =
            bridge.handle_key_event(FocusKeyEvent::new(FocusKey::Escape, KeyModifiers::NONE));
        assert!(matches!(exited, RouteDisposition::ModalTrapExited { .. }));
        assert!(!bridge.focus_snapshot().modal_trapped);
        assert_eq!(bridge.focus_snapshot().focused_node_id, original_focus);

        let events = bridge.drain_announcements();
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .all(|item| item.category == HudAnnouncementCategory::ModalTrap)
        );
        assert!(
            events
                .iter()
                .all(|item| item.politeness == AnnouncePoliteness::Assertive)
        );
    }

    #[test]
    fn announcement_queue_enforces_capacity_and_tracks_category_counts() {
        let mut bridge = AccessibilityHudBridge::default();
        let total = MAX_HUD_ANNOUNCEMENT_QUEUE + 10;

        for index in 0..total {
            let _ = bridge.announce(
                AnnouncePoliteness::Polite,
                HudAnnouncementCategory::System,
                format!("系统播报第 {index} 条"),
            );
        }

        assert_eq!(
            bridge.pending_announcement_count(),
            MAX_HUD_ANNOUNCEMENT_QUEUE
        );
        assert_eq!(bridge.total_emitted_announcements(), total as u64);
        assert_eq!(
            bridge.category_count(HudAnnouncementCategory::System),
            total as u64
        );
        assert_eq!(HudAnnouncementCategory::System.label_zh(), "系统播报");

        if let Some(last) = bridge.latest_announcement() {
            assert_eq!(last.sequence, total as u64);
        } else {
            assert!(false);
        }

        let drained = bridge.drain_announcements();
        assert_eq!(drained.len(), MAX_HUD_ANNOUNCEMENT_QUEUE);
        assert_eq!(bridge.pending_announcement_count(), 0);
    }

    #[test]
    fn shortcut_presets_all_report_zero_blocking_conflicts() {
        let mut bridge = AccessibilityHudBridge::default();
        for preset in MatrixPresetId::ALL {
            let _ = bridge.switch_keymap_preset(preset, false);
            let snap = bridge.shortcut_snapshot();
            assert_eq!(snap.active_preset, preset);
            assert_eq!(snap.preset_label_zh, preset.label_zh());
            assert_eq!(snap.same_scope_conflict_count, 0);
            assert_eq!(snap.reserved_key_violation_count, 0);
            assert!(snap.is_zero_blocking);
            assert!(snap.total_bindings > 0);
        }

        let events = bridge.drain_announcements();
        assert_eq!(events.len(), MatrixPresetId::ALL.len());
        assert!(
            events
                .iter()
                .all(|item| item.category == HudAnnouncementCategory::ShortcutConflict)
        );
    }

    #[test]
    fn rebinding_reserved_accessibility_key_is_blocked_and_announced() {
        let mut bridge = AccessibilityHudBridge::default();
        let reserved_tab = MatrixKeyChord::bare(MatrixKeyCode::Tab);
        let result = bridge.rebind_shortcut(
            MatrixCommandId::TogglePlayStop,
            MatrixScope::Global,
            reserved_tab,
            None,
        );

        assert!(matches!(
            result,
            Err(KeymapMatrixError::ReservedKeyBlocked { .. })
        ));
        let latest = bridge.latest_announcement();
        assert!(latest.is_some());
        if let Some(entry) = latest {
            assert_eq!(entry.politeness, AnnouncePoliteness::Assertive);
            assert_eq!(entry.category, HudAnnouncementCategory::ShortcutConflict);
            assert!(entry.message.contains("未生效"));
        }
    }

    #[test]
    fn rebind_and_reset_shortcut_update_customized_count_and_snapshot() {
        let mut bridge = AccessibilityHudBridge::default();
        let custom_chord = MatrixKeyChord::new(MatrixKeyCode::KeyK, MatrixModifiers::PRIMARY);

        let outcome = bridge.rebind_shortcut(
            MatrixCommandId::ToggleMetronome,
            MatrixScope::Global,
            custom_chord,
            Some(ConflictResolutionStrategy::Replace),
        );
        assert!(outcome.is_ok());
        assert!(bridge.shortcut_snapshot().customized_count >= 1);

        bridge.reset_shortcut(MatrixCommandId::ToggleMetronome);
        assert_eq!(bridge.shortcut_snapshot().customized_count, 0);

        let _ = bridge.rebind_shortcut(
            MatrixCommandId::ToggleLoop,
            MatrixScope::Global,
            MatrixKeyChord::new(MatrixKeyCode::KeyY, MatrixModifiers::PRIMARY),
            Some(ConflictResolutionStrategy::Replace),
        );
        assert!(bridge.shortcut_snapshot().customized_count >= 1);
        bridge.reset_all_shortcuts();
        assert_eq!(bridge.shortcut_snapshot().customized_count, 0);
    }

    #[test]
    fn viewport_dpi_update_syncs_profile_and_pixel_snap_metric() {
        let mut bridge = AccessibilityHudBridge::default();
        assert!(bridge.update_viewport(1920.0, 1080.0, 1.5));
        assert_eq!(bridge.dpi_profile().scale_preset, DpiScalePreset::Scale150);
        assert!((bridge.pixel_snap_metric(1.3) - 1.333_333_4).abs() < 0.01);
        assert!(bridge.min_hit_target_px() >= MIN_SAFE_HIT_TARGET_PX);

        let events = bridge.drain_announcements();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].category, HudAnnouncementCategory::DpiViewport);
        assert!(events[0].message.contains("150%"));
    }

    #[test]
    fn focus_ring_overlay_commands_and_hud_snapshot_stay_within_budget() {
        let mut bridge =
            AccessibilityHudBridge::new(DawThemeId::HighContrast, MatrixPresetId::LogicStyle);
        let _ = bridge.set_font_scale(1.25);
        let _ = bridge.set_cvd_mode(CvdSimulationMode::Tritanopia);
        let _ = bridge.update_viewport(2560.0, 1440.0, 1.25);

        let cmds = bridge.focus_ring_overlay_commands(Vec2::new(1280.0, 800.0));
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= 48);

        let snap = bridge.hud_snapshot();
        assert_eq!(snap.effective_theme, DawThemeId::HighContrast);
        assert_eq!(snap.theme_label_zh, "高对比度无障碍");
        assert!(snap.high_contrast_enabled);
        assert_eq!(snap.cvd_mode, CvdSimulationMode::Tritanopia);
        assert!((snap.font_scale - 1.25).abs() < 1e-4);
        assert_eq!(snap.dpi_preset, DpiScalePreset::Scale125);
        assert_eq!(snap.shortcuts.active_preset, MatrixPresetId::LogicStyle);
        assert!(snap.total_emitted_announcements >= 2);
    }
}
