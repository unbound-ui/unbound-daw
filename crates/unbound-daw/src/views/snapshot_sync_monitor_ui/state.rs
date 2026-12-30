use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::snapshot_sync_monitor_ui::copy::{
    COPY_DOMAIN_AUDIO_CLIP, COPY_DOMAIN_AUTOMATION_LANE, COPY_DOMAIN_GLOBAL_TRANSPORT,
    COPY_DOMAIN_MIDI_SEQUENCE, COPY_DOMAIN_MIXER_INSERT, COPY_DOMAIN_ROUTING_GRAPH,
    COPY_DOMAIN_TRACK_METADATA, COPY_LOCK_LOCKED,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES: usize = 950;
pub const MAX_VISIBLE_DOMAIN_ROWS: usize = 7;
pub const MAX_OFFSET_HISTORY_POINTS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotSyncTab {
    MerkleDiffTree,
    PatchPreview,
    PlaybackSyncMonitor,
}

impl SnapshotSyncTab {
    pub const ALL: [Self; 3] = [
        Self::MerkleDiffTree,
        Self::PatchPreview,
        Self::PlaybackSyncMonitor,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffDomainRowSnapshot {
    pub domain_label_zh: String,
    pub changed_count: u32,
    pub skipped_unchanged: bool,
    pub conflict_count: u32,
    pub root_short_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncMonitorSnapshot {
    pub lock_state_label_zh: String,
    pub offset_ms: f32,
    pub rtt_ms: f32,
    pub drift_ppm: f32,
    pub hard_resync_count: u64,
    pub offset_history_ms: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotSyncUiSnapshot {
    pub active_tab: SnapshotSyncTab,
    pub base_snapshot_label: String,
    pub target_snapshot_label: String,
    pub merkle_root_short_hex: String,
    pub total_changed_entities: u32,
    pub total_conflicts: u32,
    pub domain_rows: Vec<DiffDomainRowSnapshot>,
    pub sync_monitor: SyncMonitorSnapshot,
    pub can_apply_patch: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotSyncUiCommand {
    SelectTab(SnapshotSyncTab),
    SwapBaseAndTarget,
    ApplyVerifiedPatch,
    ExportPatchBundle,
    TriggerManualResync,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draw2dFrameOutput {
    pub theme_id: DawThemeId,
    pub commands: Vec<Draw2dCommand>,
    pub primitive_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotSyncColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
}

impl SnapshotSyncColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

impl SnapshotSyncUiSnapshot {
    #[must_use]
    pub fn sample_seven_domains() -> Self {
        let domain_rows = vec![
            DiffDomainRowSnapshot {
                domain_label_zh: COPY_DOMAIN_GLOBAL_TRANSPORT.to_string(),
                changed_count: 0,
                skipped_unchanged: true,
                conflict_count: 0,
                root_short_hex: "1a2b3c4d".to_string(),
            },
            DiffDomainRowSnapshot {
                domain_label_zh: COPY_DOMAIN_TRACK_METADATA.to_string(),
                changed_count: 2,
                skipped_unchanged: false,
                conflict_count: 0,
                root_short_hex: "2b3c4d5e".to_string(),
            },
            DiffDomainRowSnapshot {
                domain_label_zh: COPY_DOMAIN_AUDIO_CLIP.to_string(),
                changed_count: 0,
                skipped_unchanged: true,
                conflict_count: 0,
                root_short_hex: "3c4d5e6f".to_string(),
            },
            DiffDomainRowSnapshot {
                domain_label_zh: COPY_DOMAIN_MIDI_SEQUENCE.to_string(),
                changed_count: 5,
                skipped_unchanged: false,
                conflict_count: 0,
                root_short_hex: "4d5e6f70".to_string(),
            },
            DiffDomainRowSnapshot {
                domain_label_zh: COPY_DOMAIN_AUTOMATION_LANE.to_string(),
                changed_count: 0,
                skipped_unchanged: true,
                conflict_count: 0,
                root_short_hex: "5e6f7081".to_string(),
            },
            DiffDomainRowSnapshot {
                domain_label_zh: COPY_DOMAIN_MIXER_INSERT.to_string(),
                changed_count: 1,
                skipped_unchanged: false,
                conflict_count: 0,
                root_short_hex: "6f708192".to_string(),
            },
            DiffDomainRowSnapshot {
                domain_label_zh: COPY_DOMAIN_ROUTING_GRAPH.to_string(),
                changed_count: 0,
                skipped_unchanged: true,
                conflict_count: 0,
                root_short_hex: "708192a3".to_string(),
            },
        ];

        let mut offset_history_ms = Vec::with_capacity(MAX_OFFSET_HISTORY_POINTS);
        for idx in 0..MAX_OFFSET_HISTORY_POINTS {
            let phase = idx as f32 * 0.25;
            offset_history_ms.push((phase.sin() * 1.4) + 0.15);
        }

        Self {
            active_tab: SnapshotSyncTab::MerkleDiffTree,
            base_snapshot_label: "混音初版 v1".to_string(),
            target_snapshot_label: "人声修订 v2".to_string(),
            merkle_root_short_hex: "9f8e7d6c".to_string(),
            total_changed_entities: 8,
            total_conflicts: 0,
            domain_rows,
            sync_monitor: SyncMonitorSnapshot {
                lock_state_label_zh: COPY_LOCK_LOCKED.to_string(),
                offset_ms: 0.18,
                rtt_ms: 11.4,
                drift_ppm: 12.6,
                hard_resync_count: 0,
                offset_history_ms,
            },
            can_apply_patch: true,
        }
    }

    #[must_use]
    pub fn skipped_domain_count(&self) -> usize {
        self.domain_rows
            .iter()
            .filter(|row| row.skipped_unchanged)
            .count()
    }
}

#[must_use]
pub fn sanitize_finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}
