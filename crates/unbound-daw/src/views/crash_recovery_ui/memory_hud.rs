use unbound_app::Edges;
use unbound_app::prelude::{ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::crash_recovery_ui::copy::{
    COPY_ACC_MEMORY_CANVAS, COPY_MEMORY_ACTION_COMPACT, COPY_MEMORY_ALERT_CRITICAL,
    COPY_MEMORY_ALERT_HIGH, COPY_MEMORY_CACHE_LABEL, COPY_MEMORY_HUD_TITLE,
    COPY_MEMORY_OTHER_LABEL, COPY_MEMORY_STATUS_ELEVATED, COPY_MEMORY_STATUS_HEALTHY,
    COPY_MEMORY_TOTAL_LABEL, COPY_MEMORY_UNDO_LABEL, COPY_PRESSURE_CRITICAL,
    COPY_PRESSURE_ELEVATED, COPY_PRESSURE_HIGH, COPY_PRESSURE_NORMAL, format_bytes_zh,
    format_memory_ratio_zh, format_release_result_zh,
};
use crate::views::crash_recovery_ui::state::{
    CrashRecoveryPalette, CrashRecoveryUiAction, KEY_MEMORY_BTN_COMPACT, KEY_MEMORY_HUD_CANVAS,
    KEY_MEMORY_HUD_PANEL,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryPressureLevel {
    Normal,
    Elevated,
    High,
    Critical,
}

impl MemoryPressureLevel {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => COPY_PRESSURE_NORMAL,
            Self::Elevated => COPY_PRESSURE_ELEVATED,
            Self::High => COPY_PRESSURE_HIGH,
            Self::Critical => COPY_PRESSURE_CRITICAL,
        }
    }

    #[must_use]
    pub const fn requires_alert_highlight(self) -> bool {
        matches!(self, Self::High | Self::Critical)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryReleaseCommand {
    CompactHistoryAndPurgeCache,
    PurgeWaveformCacheOnly,
    TrimUndoHistoryOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryReleaseResult {
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub reclaimed_bytes: u64,
    pub compacted_undo_steps: usize,
    pub evicted_cache_entries: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryBudgetHudState {
    pub total_used_bytes: u64,
    pub soft_cap_bytes: u64,
    pub hard_cap_bytes: u64,
    pub undo_history_bytes: u64,
    pub waveform_audio_cache_bytes: u64,
    pub other_project_bytes: u64,
    pub undo_step_count: usize,
    pub cached_asset_count: usize,
    pub pinned_asset_count: usize,
    pub pressure_level: MemoryPressureLevel,
    pub alert_highlighted: bool,
    pub recommended_command: Option<MemoryReleaseCommand>,
    pub last_release_result: Option<MemoryReleaseResult>,
}

impl Default for MemoryBudgetHudState {
    fn default() -> Self {
        Self::new(512 * 1024 * 1024, 768 * 1024 * 1024)
    }
}

impl MemoryBudgetHudState {
    #[must_use]
    pub fn new(soft_cap_bytes: u64, hard_cap_bytes: u64) -> Self {
        let safe_soft = soft_cap_bytes.max(1);
        let safe_hard = hard_cap_bytes.max(safe_soft);
        Self {
            total_used_bytes: 0,
            soft_cap_bytes: safe_soft,
            hard_cap_bytes: safe_hard,
            undo_history_bytes: 0,
            waveform_audio_cache_bytes: 0,
            other_project_bytes: 0,
            undo_step_count: 0,
            cached_asset_count: 0,
            pinned_asset_count: 0,
            pressure_level: MemoryPressureLevel::Normal,
            alert_highlighted: false,
            recommended_command: None,
            last_release_result: None,
        }
    }

    pub fn apply_telemetry_snapshot(
        &mut self,
        total_used_bytes: u64,
        undo_history_bytes: u64,
        waveform_audio_cache_bytes: u64,
        undo_step_count: usize,
        cached_asset_count: usize,
        pinned_asset_count: usize,
    ) {
        let clamped_undo = undo_history_bytes.min(total_used_bytes);
        let remaining_after_undo = total_used_bytes.saturating_sub(clamped_undo);
        let clamped_cache = waveform_audio_cache_bytes.min(remaining_after_undo);
        let other = remaining_after_undo.saturating_sub(clamped_cache);

        self.total_used_bytes = total_used_bytes;
        self.undo_history_bytes = clamped_undo;
        self.waveform_audio_cache_bytes = clamped_cache;
        self.other_project_bytes = other;
        self.undo_step_count = undo_step_count;
        self.cached_asset_count = cached_asset_count;
        self.pinned_asset_count = pinned_asset_count.min(cached_asset_count);
        self.recompute_pressure();
    }

    #[must_use]
    pub fn utilization_ratio(&self) -> f32 {
        if self.hard_cap_bytes == 0 {
            return 0.0;
        }
        (self.total_used_bytes as f64 / self.hard_cap_bytes as f64).clamp(0.0, 1.5) as f32
    }

    #[must_use]
    pub fn undo_ratio_percent(&self) -> f32 {
        if self.total_used_bytes == 0 {
            return 0.0;
        }
        ((self.undo_history_bytes as f64 / self.total_used_bytes as f64) * 100.0).clamp(0.0, 100.0)
            as f32
    }

    #[must_use]
    pub fn cache_ratio_percent(&self) -> f32 {
        if self.total_used_bytes == 0 {
            return 0.0;
        }
        ((self.waveform_audio_cache_bytes as f64 / self.total_used_bytes as f64) * 100.0)
            .clamp(0.0, 100.0) as f32
    }

    #[must_use]
    pub fn other_ratio_percent(&self) -> f32 {
        if self.total_used_bytes == 0 {
            return 0.0;
        }
        ((self.other_project_bytes as f64 / self.total_used_bytes as f64) * 100.0).clamp(0.0, 100.0)
            as f32
    }

    #[must_use]
    pub const fn status_message(&self) -> &'static str {
        match self.pressure_level {
            MemoryPressureLevel::Normal => COPY_MEMORY_STATUS_HEALTHY,
            MemoryPressureLevel::Elevated => COPY_MEMORY_STATUS_ELEVATED,
            MemoryPressureLevel::High => COPY_MEMORY_ALERT_HIGH,
            MemoryPressureLevel::Critical => COPY_MEMORY_ALERT_CRITICAL,
        }
    }

    pub fn trigger_compact_and_release(&mut self) -> Option<MemoryReleaseResult> {
        let releasable_undo = (self.undo_history_bytes.saturating_mul(75)) / 100;
        let evictable_assets = self
            .cached_asset_count
            .saturating_sub(self.pinned_asset_count);
        let releasable_cache = if self.cached_asset_count == 0 {
            0
        } else {
            ((self.waveform_audio_cache_bytes as u128 * evictable_assets as u128)
                / (self.cached_asset_count as u128)) as u64
        };
        let total_reclaimed = releasable_undo.saturating_add(releasable_cache);
        if total_reclaimed == 0 {
            return None;
        }

        let bytes_before = self.total_used_bytes;
        let compacted_steps = (self.undo_step_count.saturating_mul(75)) / 100;
        self.undo_history_bytes = self.undo_history_bytes.saturating_sub(releasable_undo);
        self.waveform_audio_cache_bytes = self
            .waveform_audio_cache_bytes
            .saturating_sub(releasable_cache);
        self.total_used_bytes = self
            .undo_history_bytes
            .saturating_add(self.waveform_audio_cache_bytes)
            .saturating_add(self.other_project_bytes);
        self.undo_step_count = self.undo_step_count.saturating_sub(compacted_steps);
        self.cached_asset_count = self.pinned_asset_count;
        self.recompute_pressure();

        let result = MemoryReleaseResult {
            bytes_before,
            bytes_after: self.total_used_bytes,
            reclaimed_bytes: bytes_before.saturating_sub(self.total_used_bytes),
            compacted_undo_steps: compacted_steps,
            evicted_cache_entries: evictable_assets,
        };
        self.last_release_result = Some(result);
        Some(result)
    }

    fn recompute_pressure(&mut self) {
        let ratio = self.utilization_ratio();
        self.pressure_level = if self.total_used_bytes
            >= (self.hard_cap_bytes.saturating_mul(90) / 100)
            || ratio >= 0.90
        {
            MemoryPressureLevel::Critical
        } else if self.total_used_bytes >= self.soft_cap_bytes || ratio >= 0.72 {
            MemoryPressureLevel::High
        } else if ratio >= 0.50 {
            MemoryPressureLevel::Elevated
        } else {
            MemoryPressureLevel::Normal
        };
        self.alert_highlighted = self.pressure_level.requires_alert_highlight();
        self.recommended_command = if self.alert_highlighted {
            Some(MemoryReleaseCommand::CompactHistoryAndPurgeCache)
        } else {
            None
        };
    }
}

#[must_use]
pub fn build_memory_hud_commands(
    state: &MemoryBudgetHudState,
    palette: CrashRecoveryPalette,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(340.0);
    let h = canvas_size.y.max(190.0);
    let mut cmds = Vec::with_capacity(48);

    let (badge_color, badge_bg, border_color) = match state.pressure_level {
        MemoryPressureLevel::Normal => (
            palette.status_normal,
            palette.status_normal_soft,
            palette.border_subtle,
        ),
        MemoryPressureLevel::Elevated => (
            palette.status_elevated,
            palette.status_high_soft,
            palette.border_strong,
        ),
        MemoryPressureLevel::High => (
            palette.status_high,
            palette.status_high_soft,
            palette.status_high,
        ),
        MemoryPressureLevel::Critical => (
            palette.status_critical,
            palette.status_critical_soft,
            palette.status_critical,
        ),
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: palette.panel_bg.to_draw2d(),
        stroke: border_color.to_draw2d(),
        stroke_width: if state.alert_highlighted { 1.8 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 10.0, w - 104.0, 18.0),
        COPY_MEMORY_HUD_TITLE,
        if compact { 12.0 } else { 13.0 },
        palette.text_primary.to_draw2d(),
    ));

    let badge_w = 72.0;
    let badge_rect = Rect::new(w - badge_w - 12.0, 8.0, badge_w, 20.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [4.0; 4],
        fill: badge_bg.to_draw2d(),
        stroke: badge_color.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 6.0,
            badge_rect.origin.y + 3.0,
            badge_w - 12.0,
            14.0,
        ),
        state.pressure_level.label(),
        10.0,
        palette.text_primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 34.0, w - 24.0, 16.0),
        format!(
            "{}：{} / 上限 {}",
            COPY_MEMORY_TOTAL_LABEL,
            format_bytes_zh(state.total_used_bytes),
            format_bytes_zh(state.hard_cap_bytes)
        ),
        10.8,
        palette.text_primary.to_draw2d(),
    ));

    let bar_x = 12.0;
    let bar_y = 56.0;
    let bar_w = (w - 24.0).max(160.0);
    let bar_h = 14.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
        radii: [4.0; 4],
        fill: palette.bar_track_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    if state.hard_cap_bytes > 0 && state.total_used_bytes > 0 {
        let cap = state.hard_cap_bytes as f32;
        let undo_w = ((state.undo_history_bytes as f32 / cap) * bar_w).clamp(0.0, bar_w);
        let cache_w =
            ((state.waveform_audio_cache_bytes as f32 / cap) * bar_w).clamp(0.0, bar_w - undo_w);
        let other_w = ((state.other_project_bytes as f32 / cap) * bar_w)
            .clamp(0.0, (bar_w - undo_w - cache_w).max(0.0));

        if undo_w >= 1.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bar_x, bar_y + 1.0, undo_w, bar_h - 2.0),
                fill: palette.bar_undo_fill.to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        if cache_w >= 1.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bar_x + undo_w, bar_y + 1.0, cache_w, bar_h - 2.0),
                fill: palette.bar_cache_fill.to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        if other_w >= 1.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(bar_x + undo_w + cache_w, bar_y + 1.0, other_w, bar_h - 2.0),
                fill: palette.bar_other_fill.to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    let rows = [
        (
            palette.bar_undo_fill,
            format_memory_ratio_zh(
                COPY_MEMORY_UNDO_LABEL,
                state.undo_history_bytes,
                state.undo_ratio_percent(),
            ),
        ),
        (
            palette.bar_cache_fill,
            format_memory_ratio_zh(
                COPY_MEMORY_CACHE_LABEL,
                state.waveform_audio_cache_bytes,
                state.cache_ratio_percent(),
            ),
        ),
        (
            palette.bar_other_fill,
            format_memory_ratio_zh(
                COPY_MEMORY_OTHER_LABEL,
                state.other_project_bytes,
                state.other_ratio_percent(),
            ),
        ),
    ];

    for (idx, (swatch, text)) in rows.iter().enumerate() {
        let ry = 80.0 + (idx as f32) * 20.0;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(14.0, ry + 3.0, 8.0, 8.0),
            fill: swatch.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(28.0, ry, w - 40.0, 15.0),
            text.clone(),
            10.2,
            palette.text_secondary.to_draw2d(),
        ));
    }

    let banner_y = 146.0;
    let banner_h = (h - banner_y - 10.0).max(36.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(12.0, banner_y, w - 24.0, banner_h),
        radii: [5.0; 4],
        fill: if state.alert_highlighted {
            badge_bg.to_draw2d()
        } else {
            palette.card_bg.to_draw2d()
        },
        stroke: if state.alert_highlighted {
            badge_color.to_draw2d()
        } else {
            palette.border_subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let footer_text = if let Some(rel) = state.last_release_result {
        format_release_result_zh(rel.reclaimed_bytes, rel.compacted_undo_steps)
    } else {
        state.status_message().to_string()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(20.0, banner_y + 10.0, w - 40.0, 18.0),
        footer_text,
        10.2,
        palette.text_primary.to_draw2d(),
    ));

    cmds
}

pub fn build_memory_hud_section(
    state: &MemoryBudgetHudState,
    palette: CrashRecoveryPalette,
    canvas_size: Vec2,
    compact: bool,
    view: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(canvas_size.x))
        .gap(6.0);
    view.container(KEY_MEMORY_HUD_PANEL, col_desc, |col| {
        let cmds = build_memory_hud_commands(state, palette, canvas_size, compact);
        col.canvas_draw_list(KEY_MEMORY_HUD_CANVAS, Some(canvas_size), cmds);
        col.declare_semantic(KEY_MEMORY_HUD_CANVAS, Role::Group, COPY_ACC_MEMORY_CANVAS);

        let action_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
            .gap(8.0);
        col.container(KEY_MEMORY_BTN_COMPACT ^ 1, action_row, |row| {
            let compact_btn = ButtonDesc::new(Rect::ZERO, COPY_MEMORY_ACTION_COMPACT)
                .with_variant(if state.alert_highlighted {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_MEMORY_ACTION_COMPACT);
            row.button_action(
                KEY_MEMORY_BTN_COMPACT,
                compact_btn,
                CrashRecoveryUiAction::CompactMemoryAndReleaseCache,
            );
        });
    });
}
