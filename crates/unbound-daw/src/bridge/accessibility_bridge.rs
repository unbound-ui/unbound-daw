use std::collections::{BTreeMap, VecDeque};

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

pub const MIN_FONT_SCALE: f32 = 0.85;
pub const MAX_FONT_SCALE: f32 = 2.0;
pub const DEFAULT_FONT_SCALE: f32 = 1.0;
pub const MAX_BRIDGE_EVENT_QUEUE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnnouncementCategory {
    Focus,
    Contrast,
    FontScale,
    ModalTrap,
    DpiViewport,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibilityAnnouncementEvent {
    pub sequence: u64,
    pub politeness: AnnouncePoliteness,
    pub category: AnnouncementCategory,
    pub message: String,
    pub source_node_id: Option<String>,
    pub workspace: FocusWorkspace,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FocusRingSyncSnapshot {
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

#[derive(Debug, Clone, PartialEq)]
pub struct AccessibilityTelemetrySnapshot {
    pub effective_theme: DawThemeId,
    pub high_contrast_enabled: bool,
    pub contrast_override_enabled: bool,
    pub cvd_mode: CvdSimulationMode,
    pub font_scale: f32,
    pub effective_font_size_px: f32,
    pub min_hit_target_px: f32,
    pub dpi_scale_factor: f32,
    pub dpi_preset: DpiScalePreset,
    pub density_breakpoint: DensityBreakpoint,
    pub focused_node_id: Option<String>,
    pub pending_announcements: usize,
    pub total_emitted_announcements: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccessibilityBridge {
    orchestrator: FocusOrchestrator,
    base_theme: DawThemeId,
    high_contrast_enabled: bool,
    contrast_override_enabled: bool,
    cvd_mode: CvdSimulationMode,
    font_scale: f32,
    dpi_profile: DpiViewportProfile,
    ring_style: FocusRingStyle,
    token_override: A11yTokenOverride,
    focus_snapshot: FocusRingSyncSnapshot,
    pending_events: VecDeque<AccessibilityAnnouncementEvent>,
    category_counts: BTreeMap<AnnouncementCategory, u64>,
    last_synced_orchestrator_seq: u64,
    next_bridge_seq: u64,
    total_emitted_announcements: u64,
}

impl Default for AccessibilityBridge {
    fn default() -> Self {
        Self::new(DawThemeId::Dark)
    }
}

impl AccessibilityBridge {
    #[must_use]
    pub fn new(base_theme: DawThemeId) -> Self {
        let high_contrast_enabled = base_theme.is_high_contrast();
        let effective_theme = if high_contrast_enabled {
            DawThemeId::HighContrast
        } else {
            base_theme
        };
        let orchestrator = FocusOrchestrator::new(effective_theme);
        let dpi_profile = DpiViewportProfile::from_logical(1280.0, 800.0, 1.0);
        let ring_style = FocusRingStyle::from_theme(effective_theme);
        let token_override = compute_a11y_token_override(effective_theme);
        let focus_snapshot = build_focus_snapshot(&orchestrator, ring_style);

        Self {
            orchestrator,
            base_theme,
            high_contrast_enabled,
            contrast_override_enabled: true,
            cvd_mode: CvdSimulationMode::Normal,
            font_scale: DEFAULT_FONT_SCALE,
            dpi_profile,
            ring_style,
            token_override,
            focus_snapshot,
            pending_events: VecDeque::with_capacity(MAX_BRIDGE_EVENT_QUEUE),
            category_counts: BTreeMap::new(),
            last_synced_orchestrator_seq: 0,
            next_bridge_seq: 1,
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
        let profile_min = self.dpi_profile.breakpoint.min_hit_target_px();
        profile_min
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
    pub fn focus_snapshot(&self) -> &FocusRingSyncSnapshot {
        &self.focus_snapshot
    }

    #[must_use]
    pub fn orchestrator(&self) -> &FocusOrchestrator {
        &self.orchestrator
    }

    #[must_use]
    pub fn pending_announcement_count(&self) -> usize {
        self.pending_events.len()
    }

    #[must_use]
    pub fn category_count(&self, category: AnnouncementCategory) -> u64 {
        self.category_counts.get(&category).copied().unwrap_or(0)
    }

    #[must_use]
    pub fn pixel_snap_metric(&self, logical_px: f32) -> f32 {
        pixel_snap(logical_px, self.dpi_profile.scale_factor)
    }

    #[must_use]
    pub fn focus_ring_overlay_commands(&self, viewport_size: Vec2) -> Vec<Draw2dCommand> {
        build_focus_ring_overlay_commands(&self.orchestrator, viewport_size)
    }

    #[must_use]
    pub fn audit_contrast(&self) -> A11yContrastMatrixReport {
        audit_contrast_matrix(self.effective_theme(), self.contrast_override_enabled)
    }

    #[must_use]
    pub fn telemetry_snapshot(&self) -> AccessibilityTelemetrySnapshot {
        AccessibilityTelemetrySnapshot {
            effective_theme: self.effective_theme(),
            high_contrast_enabled: self.high_contrast_enabled,
            contrast_override_enabled: self.contrast_override_enabled,
            cvd_mode: self.cvd_mode,
            font_scale: self.font_scale,
            effective_font_size_px: self.effective_font_size_px(),
            min_hit_target_px: self.min_hit_target_px(),
            dpi_scale_factor: self.dpi_profile.scale_factor,
            dpi_preset: self.dpi_profile.scale_preset,
            density_breakpoint: self.dpi_profile.breakpoint,
            focused_node_id: self.focus_snapshot.focused_node_id.clone(),
            pending_announcements: self.pending_events.len(),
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
            self.push_bridge_event(
                AnnouncePoliteness::Polite,
                AnnouncementCategory::Contrast,
                format!(
                    "已切换主题配色，当前有效对比度模式：{}",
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
        self.push_bridge_event(
            AnnouncePoliteness::Assertive,
            AnnouncementCategory::Contrast,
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
        self.push_bridge_event(
            AnnouncePoliteness::Polite,
            AnnouncementCategory::Contrast,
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
        self.push_bridge_event(
            AnnouncePoliteness::Polite,
            AnnouncementCategory::FontScale,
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
            self.push_bridge_event(
                AnnouncePoliteness::Polite,
                AnnouncementCategory::DpiViewport,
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
        self.sync_orchestrator_announcements(AnnouncementCategory::Focus);
        self.refresh_focus_snapshot();
        disposition
    }

    pub fn set_workspace_visible(&mut self, workspace: FocusWorkspace, visible: bool) {
        self.orchestrator.set_workspace_visible(workspace, visible);
        self.sync_orchestrator_announcements(AnnouncementCategory::Focus);
        self.refresh_focus_snapshot();
    }

    pub fn handle_key_event(&mut self, event: FocusKeyEvent) -> RouteDisposition {
        let disposition = self.orchestrator.handle_key_event(event);
        let category = match &disposition {
            RouteDisposition::ModalTrapEntered { .. }
            | RouteDisposition::ModalTrapExited { .. } => AnnouncementCategory::ModalTrap,
            _ => AnnouncementCategory::Focus,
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
        let disposition = self.orchestrator.push_trap(trap_id, title, nodes);
        self.sync_orchestrator_announcements(AnnouncementCategory::ModalTrap);
        self.refresh_focus_snapshot();
        disposition
    }

    pub fn pop_modal_trap(&mut self) -> RouteDisposition {
        let disposition = self.orchestrator.pop_trap();
        self.sync_orchestrator_announcements(AnnouncementCategory::ModalTrap);
        self.refresh_focus_snapshot();
        disposition
    }

    pub fn announce_custom(
        &mut self,
        politeness: AnnouncePoliteness,
        category: AnnouncementCategory,
        message: impl Into<String>,
    ) -> u64 {
        let text = message.into();
        let node_id = self.focus_snapshot.focused_node_id.clone();
        let workspace = self.orchestrator.active_workspace;
        self.push_bridge_event(politeness, category, text, node_id, workspace)
    }

    pub fn drain_announcements(&mut self) -> Vec<AccessibilityAnnouncementEvent> {
        self.pending_events.drain(..).collect()
    }

    #[must_use]
    pub fn latest_announcement(&self) -> Option<&AccessibilityAnnouncementEvent> {
        self.pending_events.back()
    }

    fn refresh_visual_tokens(&mut self) {
        let effective = self.effective_theme();
        self.orchestrator.set_theme(effective);
        self.ring_style = FocusRingStyle::from_theme(effective);
        self.token_override = compute_a11y_token_override(effective);
    }

    fn refresh_focus_snapshot(&mut self) {
        self.focus_snapshot = build_focus_snapshot(&self.orchestrator, self.ring_style);
    }

    fn sync_orchestrator_announcements(&mut self, default_category: AnnouncementCategory) {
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
            self.push_bridge_event(
                entry.politeness,
                default_category,
                entry.message,
                source_node_id.clone(),
                workspace,
            );
        }
    }

    fn push_bridge_event(
        &mut self,
        politeness: AnnouncePoliteness,
        category: AnnouncementCategory,
        message: String,
        source_node_id: Option<String>,
        workspace: FocusWorkspace,
    ) -> u64 {
        let seq = self.next_bridge_seq;
        self.next_bridge_seq = self.next_bridge_seq.saturating_add(1);
        self.total_emitted_announcements = self.total_emitted_announcements.saturating_add(1);

        let count_entry = self.category_counts.entry(category).or_insert(0);
        *count_entry = count_entry.saturating_add(1);

        if self.pending_events.len() >= MAX_BRIDGE_EVENT_QUEUE {
            let _ = self.pending_events.pop_front();
        }
        self.pending_events
            .push_back(AccessibilityAnnouncementEvent {
                sequence: seq,
                politeness,
                category,
                message,
                source_node_id,
                workspace,
            });
        seq
    }
}

#[must_use]
fn sanitize_font_scale(raw_scale: f32) -> f32 {
    if raw_scale.is_finite() {
        raw_scale.clamp(MIN_FONT_SCALE, MAX_FONT_SCALE)
    } else {
        DEFAULT_FONT_SCALE
    }
}

#[must_use]
fn build_focus_snapshot(
    orchestrator: &FocusOrchestrator,
    ring_style: FocusRingStyle,
) -> FocusRingSyncSnapshot {
    let node = orchestrator.focused_node();
    FocusRingSyncSnapshot {
        active_workspace: orchestrator.active_workspace,
        focused_node_id: node.map(|n| n.id.clone()),
        focused_label: node.map(|n| n.label.clone()),
        focused_role: node.map(|n| n.role),
        target_bounds: node.map(|n| enforce_min_focus_target(n.bounds)),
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

    #[test]
    fn default_bridge_initializes_focus_snapshot_and_ring_contrast() {
        let bridge = AccessibilityBridge::new(DawThemeId::Dark);
        assert_eq!(bridge.effective_theme(), DawThemeId::Dark);
        assert!(!bridge.is_high_contrast_enabled());
        assert!(bridge.focus_snapshot().focused_node_id.is_some());
        assert!(bridge.focus_snapshot().ring_meets_threshold);
        assert!(bridge.min_hit_target_px() >= 24.0);
        assert_eq!(bridge.pending_announcement_count(), 0);
    }

    #[test]
    fn focus_ring_sync_follows_tab_and_f6_navigation() {
        let mut bridge = AccessibilityBridge::new(DawThemeId::Dark);
        let initial_id = bridge.focus_snapshot().focused_node_id.clone();

        let tab_disp = bridge.handle_key_event(FocusKeyEvent::plain(FocusKey::Tab));
        assert!(matches!(tab_disp, RouteDisposition::FocusMoved { .. }));
        assert_ne!(bridge.focus_snapshot().focused_node_id, initial_id);

        let f6_disp = bridge.handle_key_event(FocusKeyEvent::plain(FocusKey::F6));
        assert!(matches!(
            f6_disp,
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
                .all(|ev| ev.category == AnnouncementCategory::Focus)
        );
    }

    #[test]
    fn high_contrast_toggle_switches_theme_and_restores_base_theme() {
        let mut bridge = AccessibilityBridge::new(DawThemeId::WarmAnalog);
        assert_eq!(bridge.effective_theme(), DawThemeId::WarmAnalog);

        assert!(bridge.set_high_contrast(true));
        assert!(!bridge.set_high_contrast(true));
        assert_eq!(bridge.effective_theme(), DawThemeId::HighContrast);
        assert!(bridge.focus_snapshot().ring_meets_threshold);
        assert!(bridge.focus_snapshot().ring_contrast_vs_inner >= 7.0);

        let report = bridge.audit_contrast();
        assert!(report.all_passed());

        assert!(bridge.set_high_contrast(false));
        assert_eq!(bridge.effective_theme(), DawThemeId::WarmAnalog);

        let events = bridge.drain_announcements();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].politeness, AnnouncePoliteness::Assertive);
        assert_eq!(events[0].category, AnnouncementCategory::Contrast);
        assert_eq!(events[1].category, AnnouncementCategory::Contrast);
    }

    #[test]
    fn contrast_override_toggle_updates_state_and_emits_announcement() {
        let mut bridge = AccessibilityBridge::new(DawThemeId::Light);
        assert!(bridge.is_contrast_override_enabled());
        assert!(bridge.audit_contrast().all_passed());

        assert!(bridge.set_contrast_override(false));
        assert!(!bridge.set_contrast_override(false));
        assert!(!bridge.is_contrast_override_enabled());
        assert!(bridge.set_contrast_override(true));
        assert_eq!(bridge.category_count(AnnouncementCategory::Contrast), 2);
    }

    #[test]
    fn font_scale_clamps_bounds_and_handles_non_finite_values() {
        let mut bridge = AccessibilityBridge::new(DawThemeId::Dark);
        let base_font = bridge.effective_font_size_px();

        assert!(bridge.set_font_scale(3.5));
        assert!((bridge.font_scale() - MAX_FONT_SCALE).abs() < 1e-4);
        assert!(bridge.effective_font_size_px() > base_font);

        assert!(bridge.set_font_scale(0.1));
        assert!((bridge.font_scale() - MIN_FONT_SCALE).abs() < 1e-4);

        assert!(bridge.set_font_scale(f32::NAN));
        assert!((bridge.font_scale() - DEFAULT_FONT_SCALE).abs() < 1e-4);

        assert!(!bridge.set_font_scale(f32::INFINITY));
        let events = bridge.drain_announcements();
        assert_eq!(events.len(), 3);
        assert!(
            events
                .iter()
                .all(|ev| ev.category == AnnouncementCategory::FontScale)
        );
    }

    #[test]
    fn viewport_dpi_sync_updates_profile_and_pixel_snap() {
        let mut bridge = AccessibilityBridge::new(DawThemeId::Dark);
        assert!(bridge.update_viewport(1920.0, 1080.0, 1.5));
        assert_eq!(bridge.dpi_profile().scale_preset, DpiScalePreset::Scale150);
        assert!((bridge.pixel_snap_metric(1.3) - 1.3333334).abs() < 0.01);
        assert!(bridge.min_hit_target_px() >= MIN_SAFE_HIT_TARGET_PX);

        let events = bridge.drain_announcements();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].category, AnnouncementCategory::DpiViewport);
    }

    #[test]
    fn modal_trap_push_and_escape_restore_focus_with_assertive_announcements() {
        let mut bridge = AccessibilityBridge::new(DawThemeId::Dark);
        let restore_id = bridge.focus_snapshot().focused_node_id.clone();

        let modal_nodes = vec![
            FocusNode::new(
                "dialog.confirm",
                FocusWorkspace::Transport,
                "确认导出",
                FocusControlRole::Button,
                GridCoord::new(0, 0),
                Rect::new(100.0, 100.0, 96.0, 32.0),
            ),
            FocusNode::new(
                "dialog.cancel",
                FocusWorkspace::Transport,
                "取消",
                FocusControlRole::Button,
                GridCoord::new(0, 1),
                Rect::new(208.0, 100.0, 80.0, 32.0),
            ),
        ];

        let entered = bridge.push_modal_trap("export_confirm", "导出确认", modal_nodes);
        assert!(matches!(entered, RouteDisposition::ModalTrapEntered { .. }));
        assert!(bridge.focus_snapshot().modal_trapped);
        assert_eq!(bridge.focus_snapshot().trap_depth, 1);

        let exited =
            bridge.handle_key_event(FocusKeyEvent::new(FocusKey::Escape, KeyModifiers::NONE));
        assert!(matches!(exited, RouteDisposition::ModalTrapExited { .. }));
        assert!(!bridge.focus_snapshot().modal_trapped);
        assert_eq!(bridge.focus_snapshot().focused_node_id, restore_id);

        let events = bridge.drain_announcements();
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .all(|ev| ev.politeness == AnnouncePoliteness::Assertive)
        );
        assert!(
            events
                .iter()
                .all(|ev| ev.category == AnnouncementCategory::ModalTrap)
        );
    }

    #[test]
    fn announcement_queue_is_bounded_and_preserves_latest_entries() {
        let mut bridge = AccessibilityBridge::new(DawThemeId::Dark);
        let total = MAX_BRIDGE_EVENT_QUEUE + 12;
        for idx in 0..total {
            let _ = bridge.announce_custom(
                AnnouncePoliteness::Polite,
                AnnouncementCategory::System,
                format!("系统播报第 {idx} 条"),
            );
        }

        assert_eq!(bridge.pending_announcement_count(), MAX_BRIDGE_EVENT_QUEUE);
        assert_eq!(
            bridge.category_count(AnnouncementCategory::System),
            total as u64
        );
        let latest = bridge.latest_announcement();
        assert!(latest.is_some());
        if let Some(ev) = latest {
            assert_eq!(ev.sequence, total as u64);
        }
        let drained = bridge.drain_announcements();
        assert_eq!(drained.len(), MAX_BRIDGE_EVENT_QUEUE);
        assert_eq!(bridge.pending_announcement_count(), 0);
    }

    #[test]
    fn focus_ring_overlay_commands_are_generated_within_budget() {
        let bridge = AccessibilityBridge::new(DawThemeId::HighContrast);
        let cmds = bridge.focus_ring_overlay_commands(Vec2::new(1280.0, 800.0));
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= 48);
    }

    #[test]
    fn telemetry_snapshot_reflects_live_accessibility_state() {
        let mut bridge = AccessibilityBridge::new(DawThemeId::Dark);
        let _ = bridge.set_high_contrast(true);
        let _ = bridge.set_font_scale(1.25);
        let _ = bridge.set_cvd_mode(CvdSimulationMode::Deuteranopia);
        let _ = bridge.update_viewport(2560.0, 1440.0, 1.25);

        let snap = bridge.telemetry_snapshot();
        assert_eq!(snap.effective_theme, DawThemeId::HighContrast);
        assert!(snap.high_contrast_enabled);
        assert_eq!(snap.cvd_mode, CvdSimulationMode::Deuteranopia);
        assert!((snap.font_scale - 1.25).abs() < 1e-4);
        assert_eq!(snap.dpi_preset, DpiScalePreset::Scale125);
        assert!(snap.total_emitted_announcements >= 3);
    }
}
