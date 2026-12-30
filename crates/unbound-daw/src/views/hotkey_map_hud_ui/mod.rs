pub mod copy;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::hotkey_map_hud_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BINDING_CONFLICT, COPY_BINDING_DISABLED, COPY_BTN_CLOSE,
    COPY_BTN_RESET_BUFFER, COPY_CONFLICT_EXACT, COPY_CONFLICT_PREFIX, COPY_EMPTY_BUFFER,
    COPY_EMPTY_CANDIDATES, COPY_EMPTY_CONFLICTS, COPY_EMPTY_GROUPS, COPY_GROUP_EDITING,
    COPY_GROUP_MACRO, COPY_GROUP_NAVIGATION, COPY_GROUP_TRANSPORT, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_SAMPLE_DUPLICATE, COPY_SAMPLE_GOTO_ARRANGE, COPY_SAMPLE_GOTO_MIXER,
    COPY_SAMPLE_MACRO_BOUNCE, COPY_SAMPLE_MACRO_CLEANUP, COPY_SAMPLE_PLAY_STOP, COPY_SAMPLE_RECORD,
    COPY_SAMPLE_SAVE_PROJECT, COPY_SAMPLE_SPLIT, COPY_SAMPLE_UNDO, COPY_SCOPE_ARRANGE,
    COPY_SCOPE_GLOBAL, COPY_SCOPE_MIXER, COPY_SECTION_CANDIDATES, COPY_SECTION_CHORD_BUFFER,
    COPY_SECTION_CONFLICTS, COPY_SECTION_GROUPS, COPY_STATUS_COMPACT, COPY_STATUS_CONFLICT,
    COPY_STATUS_EXPANDED, COPY_STATUS_IDLE, COPY_STATUS_WAITING_CHORD, COPY_TARGET_COMMAND,
    COPY_TARGET_MACRO, format_candidate_count, format_conflict_count, format_group_entry_count,
    format_scope_badge, format_step_waiting_hint, format_timeout_ms,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const HOTKEY_MAP_HUD_MAX_PRIMITIVES: usize = 900;
pub const MAX_VISIBLE_BUFFER_STROKES: usize = 4;
pub const MAX_VISIBLE_CANDIDATES: usize = 6;
pub const MAX_VISIBLE_CONFLICTS: usize = 4;
pub const MAX_VISIBLE_GROUPS: usize = 6;
pub const MAX_VISIBLE_ENTRIES_PER_GROUP: usize = 8;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_HOTKEY_HUD_ROOT: u64 = canvas_key("daw_hotkey_map_hud_root");
pub const KEY_HOTKEY_HUD_CANVAS: u64 = canvas_key("daw_hotkey_map_hud_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyHudColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub meter_track: Rgba8,
}

impl HotkeyHudColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            meter_track: tokens.acoustic_meter.track_bg,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyConflictKind {
    Exact,
    PrefixShadow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyBindingKind {
    Command,
    Macro,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyCandidateItem {
    pub binding_id: String,
    pub chord_display: String,
    pub action_label: String,
    pub target_kind: HotkeyBindingKind,
    pub scope: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyConflictItem {
    pub kind: HotkeyConflictKind,
    pub scope: String,
    pub lhs_chord: String,
    pub lhs_label: String,
    pub rhs_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyShortcutEntry {
    pub binding_id: String,
    pub chord_display: String,
    pub action_label: String,
    pub target_kind: HotkeyBindingKind,
    pub has_conflict: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyGroupSection {
    pub group_id: String,
    pub title: String,
    pub scope: String,
    pub entries: Vec<HotkeyShortcutEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyMapHudSnapshot {
    pub theme_id: DawThemeId,
    pub active_scope: String,
    pub chord_buffer: Vec<String>,
    pub remaining_timeout_ms: u32,
    pub timeout_budget_ms: u32,
    pub pending_candidates: Vec<HotkeyCandidateItem>,
    pub conflicts: Vec<HotkeyConflictItem>,
    pub groups: Vec<HotkeyGroupSection>,
    pub compact_mode: bool,
    pub selected_group_index: Option<usize>,
}

impl Default for HotkeyMapHudSnapshot {
    fn default() -> Self {
        Self::idle_sample()
    }
}

impl HotkeyMapHudSnapshot {
    #[must_use]
    pub fn idle_sample() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            active_scope: COPY_SCOPE_GLOBAL.to_string(),
            chord_buffer: Vec::new(),
            remaining_timeout_ms: 0,
            timeout_budget_ms: 1200,
            pending_candidates: Vec::new(),
            conflicts: Vec::new(),
            groups: sample_groups(),
            compact_mode: false,
            selected_group_index: Some(0),
        }
    }

    #[must_use]
    pub fn waiting_chord_sample() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            active_scope: COPY_SCOPE_ARRANGE.to_string(),
            chord_buffer: vec!["Ctrl+K".to_string()],
            remaining_timeout_ms: 780,
            timeout_budget_ms: 1200,
            pending_candidates: vec![
                HotkeyCandidateItem {
                    binding_id: "macro.bounce.preset".to_string(),
                    chord_display: "Ctrl+K B".to_string(),
                    action_label: COPY_SAMPLE_MACRO_BOUNCE.to_string(),
                    target_kind: HotkeyBindingKind::Macro,
                    scope: COPY_SCOPE_GLOBAL.to_string(),
                },
                HotkeyCandidateItem {
                    binding_id: "macro.cleanup.muted".to_string(),
                    chord_display: "Ctrl+K C".to_string(),
                    action_label: COPY_SAMPLE_MACRO_CLEANUP.to_string(),
                    target_kind: HotkeyBindingKind::Macro,
                    scope: COPY_SCOPE_MIXER.to_string(),
                },
                HotkeyCandidateItem {
                    binding_id: "nav.goto.mixer".to_string(),
                    chord_display: "Ctrl+K M".to_string(),
                    action_label: COPY_SAMPLE_GOTO_MIXER.to_string(),
                    target_kind: HotkeyBindingKind::Command,
                    scope: COPY_SCOPE_GLOBAL.to_string(),
                },
            ],
            conflicts: Vec::new(),
            groups: sample_groups(),
            compact_mode: false,
            selected_group_index: Some(2),
        }
    }

    #[must_use]
    pub fn conflict_alert_sample() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            active_scope: COPY_SCOPE_MIXER.to_string(),
            chord_buffer: vec!["Ctrl+K".to_string(), "M".to_string()],
            remaining_timeout_ms: 420,
            timeout_budget_ms: 1200,
            pending_candidates: vec![HotkeyCandidateItem {
                binding_id: "nav.goto.mixer".to_string(),
                chord_display: "Ctrl+K M".to_string(),
                action_label: COPY_SAMPLE_GOTO_MIXER.to_string(),
                target_kind: HotkeyBindingKind::Command,
                scope: COPY_SCOPE_MIXER.to_string(),
            }],
            conflicts: vec![
                HotkeyConflictItem {
                    kind: HotkeyConflictKind::Exact,
                    scope: COPY_SCOPE_MIXER.to_string(),
                    lhs_chord: "Ctrl+S".to_string(),
                    lhs_label: COPY_SAMPLE_SAVE_PROJECT.to_string(),
                    rhs_label: COPY_SAMPLE_SPLIT.to_string(),
                },
                HotkeyConflictItem {
                    kind: HotkeyConflictKind::PrefixShadow,
                    scope: COPY_SCOPE_GLOBAL.to_string(),
                    lhs_chord: "Ctrl+K".to_string(),
                    lhs_label: COPY_SAMPLE_MACRO_BOUNCE.to_string(),
                    rhs_label: COPY_SAMPLE_GOTO_MIXER.to_string(),
                },
            ],
            groups: sample_groups(),
            compact_mode: false,
            selected_group_index: Some(1),
        }
    }

    #[must_use]
    pub fn is_waiting_chord(&self) -> bool {
        !self.chord_buffer.is_empty()
    }

    #[must_use]
    pub fn has_conflicts(&self) -> bool {
        !self.conflicts.is_empty()
    }
}

fn sample_groups() -> Vec<HotkeyGroupSection> {
    vec![
        HotkeyGroupSection {
            group_id: "transport".to_string(),
            title: COPY_GROUP_TRANSPORT.to_string(),
            scope: COPY_SCOPE_GLOBAL.to_string(),
            entries: vec![
                HotkeyShortcutEntry {
                    binding_id: "transport.play_stop".to_string(),
                    chord_display: "Space".to_string(),
                    action_label: COPY_SAMPLE_PLAY_STOP.to_string(),
                    target_kind: HotkeyBindingKind::Command,
                    has_conflict: false,
                    enabled: true,
                },
                HotkeyShortcutEntry {
                    binding_id: "transport.record".to_string(),
                    chord_display: "R".to_string(),
                    action_label: COPY_SAMPLE_RECORD.to_string(),
                    target_kind: HotkeyBindingKind::Command,
                    has_conflict: false,
                    enabled: true,
                },
            ],
        },
        HotkeyGroupSection {
            group_id: "editing".to_string(),
            title: COPY_GROUP_EDITING.to_string(),
            scope: COPY_SCOPE_ARRANGE.to_string(),
            entries: vec![
                HotkeyShortcutEntry {
                    binding_id: "edit.split".to_string(),
                    chord_display: "Ctrl+E".to_string(),
                    action_label: COPY_SAMPLE_SPLIT.to_string(),
                    target_kind: HotkeyBindingKind::Command,
                    has_conflict: false,
                    enabled: true,
                },
                HotkeyShortcutEntry {
                    binding_id: "edit.duplicate".to_string(),
                    chord_display: "Ctrl+D".to_string(),
                    action_label: COPY_SAMPLE_DUPLICATE.to_string(),
                    target_kind: HotkeyBindingKind::Command,
                    has_conflict: false,
                    enabled: true,
                },
                HotkeyShortcutEntry {
                    binding_id: "edit.undo".to_string(),
                    chord_display: "Ctrl+Z".to_string(),
                    action_label: COPY_SAMPLE_UNDO.to_string(),
                    target_kind: HotkeyBindingKind::Command,
                    has_conflict: false,
                    enabled: true,
                },
            ],
        },
        HotkeyGroupSection {
            group_id: "macro".to_string(),
            title: COPY_GROUP_MACRO.to_string(),
            scope: COPY_SCOPE_GLOBAL.to_string(),
            entries: vec![
                HotkeyShortcutEntry {
                    binding_id: "macro.bounce.preset".to_string(),
                    chord_display: "Ctrl+K B".to_string(),
                    action_label: COPY_SAMPLE_MACRO_BOUNCE.to_string(),
                    target_kind: HotkeyBindingKind::Macro,
                    has_conflict: false,
                    enabled: true,
                },
                HotkeyShortcutEntry {
                    binding_id: "macro.cleanup.muted".to_string(),
                    chord_display: "Ctrl+K C".to_string(),
                    action_label: COPY_SAMPLE_MACRO_CLEANUP.to_string(),
                    target_kind: HotkeyBindingKind::Macro,
                    has_conflict: false,
                    enabled: true,
                },
            ],
        },
        HotkeyGroupSection {
            group_id: "navigation".to_string(),
            title: COPY_GROUP_NAVIGATION.to_string(),
            scope: COPY_SCOPE_GLOBAL.to_string(),
            entries: vec![
                HotkeyShortcutEntry {
                    binding_id: "nav.goto.mixer".to_string(),
                    chord_display: "Ctrl+K M".to_string(),
                    action_label: COPY_SAMPLE_GOTO_MIXER.to_string(),
                    target_kind: HotkeyBindingKind::Command,
                    has_conflict: false,
                    enabled: true,
                },
                HotkeyShortcutEntry {
                    binding_id: "nav.goto.arrange".to_string(),
                    chord_display: "Ctrl+K A".to_string(),
                    action_label: COPY_SAMPLE_GOTO_ARRANGE.to_string(),
                    target_kind: HotkeyBindingKind::Command,
                    has_conflict: false,
                    enabled: true,
                },
            ],
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyHudHitTarget {
    CloseHud,
    ResetChordBuffer,
    ToggleCompactMode,
    SelectGroup(usize),
    SelectBinding(String),
    OpenConflict(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HotkeyHudHitZone<T = HotkeyHudHitTarget> {
    pub rect: Rect,
    pub target: T,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HotkeyHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub buffer_rect: Rect,
    pub conflicts_rect: Rect,
    pub groups_rect: Rect,
}

impl HotkeyHudLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(400.0);
        let header_h = 56.0;
        let header_rect = Rect::new(inner_x, rect.origin.y + pad, inner_w, header_h);

        let top_row_y = header_rect.origin.y + header_rect.size.y + gap;
        let top_row_h = 152.0;
        let left_w = ((inner_w - gap) * 0.56).max(220.0);
        let right_w = (inner_w - gap - left_w).max(160.0);
        let buffer_rect = Rect::new(inner_x, top_row_y, left_w, top_row_h);
        let conflicts_rect = Rect::new(inner_x + left_w + gap, top_row_y, right_w, top_row_h);

        let groups_y = top_row_y + top_row_h + gap;
        let groups_h = (rect.origin.y + rect.size.y - pad - groups_y).max(140.0);
        let groups_rect = Rect::new(inner_x, groups_y, inner_w, groups_h);

        Self {
            root_rect: rect,
            header_rect,
            buffer_rect,
            conflicts_rect,
            groups_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HotkeyHudRenderStats {
    pub header_primitives: usize,
    pub buffer_primitives: usize,
    pub conflict_primitives: usize,
    pub group_primitives: usize,
    pub total_primitives: usize,
    pub hit_zone_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotkeyMapHudOutput {
    pub commands: Vec<Draw2dCommand>,
    pub hit_zones: Vec<HotkeyHudHitZone>,
    pub stats: HotkeyHudRenderStats,
}

impl HotkeyMapHudOutput {
    #[must_use]
    pub fn hit_test(&self, point: Vec2) -> Option<&HotkeyHudHitTarget> {
        self.hit_zones
            .iter()
            .rev()
            .find(|zone| point_in_rect(point, zone.rect))
            .map(|zone| &zone.target)
    }
}

fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

fn push_rounded(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Rgba8,
    stroke: Rgba8,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill: HotkeyHudColors::draw2d(fill),
        stroke: HotkeyHudColors::draw2d(stroke),
        stroke_width,
        opacity: 1.0,
    });
}

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: impl Into<String>,
    size: f32,
    color: Rgba8,
) {
    cmds.push(Draw2dCommand::text(
        rect,
        text.into(),
        size,
        HotkeyHudColors::draw2d(color),
    ));
}

fn push_header(
    snapshot: &HotkeyMapHudSnapshot,
    rect: Rect,
    colors: &HotkeyHudColors,
    cmds: &mut Vec<Draw2dCommand>,
    hit_zones: &mut Vec<HotkeyHudHitZone>,
) -> usize {
    let start = cmds.len();
    push_rounded(cmds, rect, 8.0, colors.panel_bg, colors.border_subtle, 1.0);

    push_text(
        cmds,
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 260.0, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        colors.text_primary,
    );
    push_text(
        cmds,
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 30.0, 320.0, 16.0),
        COPY_PANEL_SUBTITLE,
        10.0,
        colors.text_secondary,
    );

    let right_x = rect.origin.x + rect.size.x;
    let close_rect = Rect::new(right_x - 66.0, rect.origin.y + 15.0, 54.0, 26.0);
    push_rounded(
        cmds,
        close_rect,
        6.0,
        colors.card_bg,
        colors.border_strong,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(
            close_rect.origin.x + 12.0,
            close_rect.origin.y + 5.0,
            34.0,
            16.0,
        ),
        COPY_BTN_CLOSE,
        10.5,
        colors.text_primary,
    );
    hit_zones.push(HotkeyHudHitZone {
        rect: close_rect,
        target: HotkeyHudHitTarget::CloseHud,
    });

    let mode_rect = Rect::new(close_rect.origin.x - 84.0, rect.origin.y + 15.0, 76.0, 26.0);
    let mode_label = if snapshot.compact_mode {
        COPY_STATUS_COMPACT
    } else {
        COPY_STATUS_EXPANDED
    };
    push_rounded(
        cmds,
        mode_rect,
        6.0,
        colors.card_bg,
        colors.border_subtle,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(
            mode_rect.origin.x + 12.0,
            mode_rect.origin.y + 5.0,
            56.0,
            16.0,
        ),
        mode_label,
        10.5,
        colors.text_secondary,
    );
    hit_zones.push(HotkeyHudHitZone {
        rect: mode_rect,
        target: HotkeyHudHitTarget::ToggleCompactMode,
    });

    let status_color = if snapshot.has_conflicts() {
        colors.status_error
    } else if snapshot.is_waiting_chord() {
        colors.accent_primary
    } else {
        colors.status_success
    };
    let status_text = if snapshot.has_conflicts() {
        COPY_STATUS_CONFLICT
    } else if snapshot.is_waiting_chord() {
        COPY_STATUS_WAITING_CHORD
    } else {
        COPY_STATUS_IDLE
    };
    let status_rect = Rect::new(
        mode_rect.origin.x - 168.0,
        rect.origin.y + 15.0,
        160.0,
        26.0,
    );
    push_rounded(cmds, status_rect, 6.0, colors.card_bg, status_color, 1.2);
    push_text(
        cmds,
        Rect::new(
            status_rect.origin.x + 10.0,
            status_rect.origin.y + 5.0,
            142.0,
            16.0,
        ),
        status_text,
        10.0,
        status_color,
    );

    let scope_rect = Rect::new(
        status_rect.origin.x - 134.0,
        rect.origin.y + 15.0,
        126.0,
        26.0,
    );
    push_rounded(
        cmds,
        scope_rect,
        6.0,
        colors.accent_soft,
        colors.border_subtle,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(
            scope_rect.origin.x + 8.0,
            scope_rect.origin.y + 5.0,
            110.0,
            16.0,
        ),
        format_scope_badge(&snapshot.active_scope),
        10.0,
        colors.text_primary,
    );

    cmds.len().saturating_sub(start)
}

fn push_chord_buffer_panel(
    snapshot: &HotkeyMapHudSnapshot,
    rect: Rect,
    colors: &HotkeyHudColors,
    cmds: &mut Vec<Draw2dCommand>,
    hit_zones: &mut Vec<HotkeyHudHitZone>,
) -> usize {
    let start = cmds.len();
    let border = if snapshot.is_waiting_chord() {
        colors.accent_primary
    } else {
        colors.border_subtle
    };
    push_rounded(cmds, rect, 8.0, colors.panel_bg, border, 1.0);

    push_text(
        cmds,
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 140.0, 18.0),
        COPY_SECTION_CHORD_BUFFER,
        12.0,
        colors.text_primary,
    );

    let reset_rect = Rect::new(
        rect.origin.x + rect.size.x - 84.0,
        rect.origin.y + 6.0,
        72.0,
        22.0,
    );
    push_rounded(
        cmds,
        reset_rect,
        5.0,
        colors.card_bg,
        colors.border_strong,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(
            reset_rect.origin.x + 11.0,
            reset_rect.origin.y + 4.0,
            52.0,
            14.0,
        ),
        COPY_BTN_RESET_BUFFER,
        9.5,
        colors.text_secondary,
    );
    hit_zones.push(HotkeyHudHitZone {
        rect: reset_rect,
        target: HotkeyHudHitTarget::ResetChordBuffer,
    });

    let chip_y = rect.origin.y + 34.0;
    if snapshot.chord_buffer.is_empty() {
        let empty_rect = Rect::new(rect.origin.x + 12.0, chip_y, rect.size.x - 24.0, 30.0);
        push_rounded(
            cmds,
            empty_rect,
            6.0,
            colors.card_bg,
            colors.border_subtle,
            1.0,
        );
        push_text(
            cmds,
            Rect::new(
                empty_rect.origin.x + 10.0,
                empty_rect.origin.y + 7.0,
                empty_rect.size.x - 20.0,
                16.0,
            ),
            COPY_EMPTY_BUFFER,
            10.0,
            colors.text_disabled,
        );
    } else {
        let mut cursor_x = rect.origin.x + 12.0;
        let visible_len = snapshot.chord_buffer.len().min(MAX_VISIBLE_BUFFER_STROKES);
        for stroke in snapshot.chord_buffer.iter().take(visible_len) {
            let chip_w = ((stroke.chars().count() as f32) * 8.5 + 22.0).clamp(54.0, 128.0);
            let chip_rect = Rect::new(cursor_x, chip_y, chip_w, 28.0);
            push_rounded(
                cmds,
                chip_rect,
                6.0,
                colors.accent_soft,
                colors.accent_primary,
                1.2,
            );
            push_text(
                cmds,
                Rect::new(cursor_x + 10.0, chip_y + 6.0, chip_w - 16.0, 16.0),
                stroke.clone(),
                11.0,
                colors.text_primary,
            );
            cursor_x += chip_w + 8.0;
        }

        let wait_rect = Rect::new(cursor_x, chip_y, 98.0, 28.0);
        if wait_rect.origin.x + wait_rect.size.x <= rect.origin.x + rect.size.x - 10.0 {
            push_rounded(cmds, wait_rect, 6.0, colors.card_bg, colors.divider, 1.0);
            push_text(
                cmds,
                Rect::new(
                    wait_rect.origin.x + 8.0,
                    wait_rect.origin.y + 6.0,
                    82.0,
                    16.0,
                ),
                format_step_waiting_hint(visible_len + 1),
                10.0,
                colors.accent_primary,
            );
        }
    }

    let bar_x = rect.origin.x + 12.0;
    let bar_y = rect.origin.y + 70.0;
    let bar_w = (rect.size.x - 150.0).max(80.0);
    let budget = snapshot.timeout_budget_ms.max(1);
    let ratio = (snapshot.remaining_timeout_ms.min(budget) as f32) / (budget as f32);
    push_rounded(
        cmds,
        Rect::new(bar_x, bar_y, bar_w, 8.0),
        4.0,
        colors.meter_track,
        colors.border_subtle,
        0.5,
    );
    if ratio > 0.0 {
        let fill_color = if ratio < 0.25 {
            colors.status_warning
        } else {
            colors.accent_primary
        };
        push_rounded(
            cmds,
            Rect::new(bar_x, bar_y, (bar_w * ratio).max(4.0), 8.0),
            4.0,
            fill_color,
            fill_color,
            0.0,
        );
    }
    push_text(
        cmds,
        Rect::new(bar_x + bar_w + 10.0, bar_y - 3.0, 126.0, 14.0),
        format_timeout_ms(snapshot.remaining_timeout_ms, budget),
        9.5,
        colors.text_secondary,
    );

    let cand_title_y = rect.origin.y + 88.0;
    push_text(
        cmds,
        Rect::new(rect.origin.x + 12.0, cand_title_y, 120.0, 16.0),
        COPY_SECTION_CANDIDATES,
        10.5,
        colors.text_secondary,
    );
    push_text(
        cmds,
        Rect::new(rect.origin.x + rect.size.x - 84.0, cand_title_y, 72.0, 16.0),
        format_candidate_count(snapshot.pending_candidates.len()),
        9.5,
        colors.text_disabled,
    );

    let row_start_y = cand_title_y + 18.0;
    if snapshot.pending_candidates.is_empty() {
        push_text(
            cmds,
            Rect::new(
                rect.origin.x + 12.0,
                row_start_y + 6.0,
                rect.size.x - 24.0,
                16.0,
            ),
            COPY_EMPTY_CANDIDATES,
            10.0,
            colors.text_disabled,
        );
    } else {
        let cols = 2usize;
        let col_gap = 8.0;
        let row_gap = 6.0;
        let card_w = ((rect.size.x - 24.0 - col_gap) / 2.0).max(120.0);
        let card_h = 20.0;
        let max_rows = if snapshot.compact_mode {
            2
        } else {
            MAX_VISIBLE_CANDIDATES
        };
        for (idx, item) in snapshot
            .pending_candidates
            .iter()
            .take(max_rows)
            .enumerate()
        {
            let col = idx % cols;
            let row = idx / cols;
            let x = rect.origin.x + 12.0 + (col as f32) * (card_w + col_gap);
            let y = row_start_y + (row as f32) * (card_h + row_gap);
            if y + card_h > rect.origin.y + rect.size.y - 6.0 {
                break;
            }
            let item_rect = Rect::new(x, y, card_w, card_h);
            push_rounded(cmds, item_rect, 4.0, colors.card_bg, colors.divider, 0.8);
            let kind_tag = match item.target_kind {
                HotkeyBindingKind::Command => COPY_TARGET_COMMAND,
                HotkeyBindingKind::Macro => COPY_TARGET_MACRO,
            };
            push_text(
                cmds,
                Rect::new(x + 6.0, y + 3.0, 74.0, 14.0),
                item.chord_display.clone(),
                9.5,
                colors.accent_primary,
            );
            push_text(
                cmds,
                Rect::new(x + 82.0, y + 3.0, (card_w - 118.0).max(40.0), 14.0),
                item.action_label.clone(),
                9.5,
                colors.text_primary,
            );
            push_text(
                cmds,
                Rect::new(x + card_w - 32.0, y + 3.0, 26.0, 14.0),
                kind_tag,
                8.5,
                colors.text_secondary,
            );
            hit_zones.push(HotkeyHudHitZone {
                rect: item_rect,
                target: HotkeyHudHitTarget::SelectBinding(item.binding_id.clone()),
            });
        }
    }

    cmds.len().saturating_sub(start)
}

fn push_conflicts_panel(
    snapshot: &HotkeyMapHudSnapshot,
    rect: Rect,
    colors: &HotkeyHudColors,
    cmds: &mut Vec<Draw2dCommand>,
    hit_zones: &mut Vec<HotkeyHudHitZone>,
) -> usize {
    let start = cmds.len();
    let border = if snapshot.has_conflicts() {
        colors.status_error
    } else {
        colors.border_subtle
    };
    push_rounded(cmds, rect, 8.0, colors.panel_bg, border, 1.0);

    push_text(
        cmds,
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 140.0, 18.0),
        COPY_SECTION_CONFLICTS,
        12.0,
        colors.text_primary,
    );

    let badge_color = if snapshot.has_conflicts() {
        colors.status_error
    } else {
        colors.status_success
    };
    push_text(
        cmds,
        Rect::new(
            rect.origin.x + rect.size.x - 86.0,
            rect.origin.y + 9.0,
            74.0,
            16.0,
        ),
        format_conflict_count(snapshot.conflicts.len()),
        10.0,
        badge_color,
    );

    let body_y = rect.origin.y + 34.0;
    if snapshot.conflicts.is_empty() {
        let ok_rect = Rect::new(rect.origin.x + 12.0, body_y, rect.size.x - 24.0, 34.0);
        push_rounded(
            cmds,
            ok_rect,
            6.0,
            colors.card_bg,
            colors.status_success,
            1.0,
        );
        push_text(
            cmds,
            Rect::new(
                ok_rect.origin.x + 10.0,
                ok_rect.origin.y + 9.0,
                ok_rect.size.x - 20.0,
                16.0,
            ),
            COPY_EMPTY_CONFLICTS,
            10.0,
            colors.status_success,
        );
    } else {
        let row_h = 26.0;
        let row_gap = 5.0;
        for (idx, conflict) in snapshot
            .conflicts
            .iter()
            .take(MAX_VISIBLE_CONFLICTS)
            .enumerate()
        {
            let y = body_y + (idx as f32) * (row_h + row_gap);
            if y + row_h > rect.origin.y + rect.size.y - 6.0 {
                break;
            }
            let row_rect = Rect::new(rect.origin.x + 12.0, y, rect.size.x - 24.0, row_h);
            let (kind_label, kind_color) = match conflict.kind {
                HotkeyConflictKind::Exact => (COPY_CONFLICT_EXACT, colors.status_error),
                HotkeyConflictKind::PrefixShadow => (COPY_CONFLICT_PREFIX, colors.status_warning),
            };
            push_rounded(cmds, row_rect, 5.0, colors.card_bg, kind_color, 1.0);
            push_text(
                cmds,
                Rect::new(row_rect.origin.x + 8.0, row_rect.origin.y + 5.0, 58.0, 16.0),
                kind_label,
                9.5,
                kind_color,
            );
            push_text(
                cmds,
                Rect::new(
                    row_rect.origin.x + 68.0,
                    row_rect.origin.y + 5.0,
                    62.0,
                    16.0,
                ),
                conflict.lhs_chord.clone(),
                9.5,
                colors.text_primary,
            );
            push_text(
                cmds,
                Rect::new(
                    row_rect.origin.x + 132.0,
                    row_rect.origin.y + 5.0,
                    (row_rect.size.x - 140.0).max(60.0),
                    16.0,
                ),
                format!("{} / {}", conflict.lhs_label, conflict.rhs_label),
                9.0,
                colors.text_secondary,
            );
            hit_zones.push(HotkeyHudHitZone {
                rect: row_rect,
                target: HotkeyHudHitTarget::OpenConflict(idx),
            });
        }
    }

    cmds.len().saturating_sub(start)
}

fn push_groups_panel(
    snapshot: &HotkeyMapHudSnapshot,
    rect: Rect,
    colors: &HotkeyHudColors,
    cmds: &mut Vec<Draw2dCommand>,
    hit_zones: &mut Vec<HotkeyHudHitZone>,
) -> usize {
    let start = cmds.len();
    push_rounded(cmds, rect, 8.0, colors.panel_bg, colors.border_subtle, 1.0);

    push_text(
        cmds,
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 140.0, 18.0),
        COPY_SECTION_GROUPS,
        12.0,
        colors.text_primary,
    );

    if snapshot.groups.is_empty() {
        push_text(
            cmds,
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 38.0,
                rect.size.x - 24.0,
                18.0,
            ),
            COPY_EMPTY_GROUPS,
            10.5,
            colors.text_disabled,
        );
        return cmds.len().saturating_sub(start);
    }

    let visible_groups = snapshot.groups.len().min(if snapshot.compact_mode {
        2
    } else {
        MAX_VISIBLE_GROUPS
    });
    let cols = if visible_groups <= 2 {
        visible_groups.max(1)
    } else if rect.size.x >= 980.0 {
        4.min(visible_groups)
    } else {
        2
    };
    let rows = visible_groups.div_ceil(cols);
    let col_gap = 10.0;
    let row_gap = 10.0;
    let grid_x = rect.origin.x + 12.0;
    let grid_y = rect.origin.y + 34.0;
    let grid_w = (rect.size.x - 24.0).max(200.0);
    let grid_h = (rect.size.y - 46.0).max(100.0);
    let card_w = ((grid_w - col_gap * ((cols - 1) as f32)) / (cols as f32)).max(140.0);
    let card_h =
        ((grid_h - row_gap * ((rows.saturating_sub(1)) as f32)) / (rows.max(1) as f32)).max(90.0);

    for (g_idx, group) in snapshot.groups.iter().take(visible_groups).enumerate() {
        let col = g_idx % cols;
        let row = g_idx / cols;
        let gx = grid_x + (col as f32) * (card_w + col_gap);
        let gy = grid_y + (row as f32) * (card_h + row_gap);
        let g_rect = Rect::new(gx, gy, card_w, card_h);
        let selected = snapshot.selected_group_index == Some(g_idx);
        let border = if selected {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        push_rounded(
            cmds,
            g_rect,
            6.0,
            colors.card_bg,
            border,
            if selected { 1.4 } else { 1.0 },
        );

        let header_hit = Rect::new(gx, gy, card_w, 24.0);
        hit_zones.push(HotkeyHudHitZone {
            rect: header_hit,
            target: HotkeyHudHitTarget::SelectGroup(g_idx),
        });

        push_text(
            cmds,
            Rect::new(gx + 10.0, gy + 6.0, (card_w - 76.0).max(60.0), 16.0),
            group.title.clone(),
            11.0,
            if selected {
                colors.accent_primary
            } else {
                colors.text_primary
            },
        );
        push_text(
            cmds,
            Rect::new(gx + card_w - 60.0, gy + 7.0, 50.0, 14.0),
            format_group_entry_count(group.entries.len()),
            9.0,
            colors.text_disabled,
        );

        let entry_cap = if snapshot.compact_mode {
            4
        } else {
            MAX_VISIBLE_ENTRIES_PER_GROUP
        };
        let entry_h = 22.0;
        let entry_gap = 4.0;
        for (e_idx, entry) in group.entries.iter().take(entry_cap).enumerate() {
            let ey = gy + 28.0 + (e_idx as f32) * (entry_h + entry_gap);
            if ey + entry_h > gy + card_h - 6.0 {
                break;
            }
            let e_rect = Rect::new(gx + 8.0, ey, card_w - 16.0, entry_h);
            let row_stroke = if entry.has_conflict {
                colors.status_error
            } else {
                colors.divider
            };
            push_rounded(cmds, e_rect, 4.0, colors.panel_bg, row_stroke, 0.8);

            let key_w = 72.0_f32.min(e_rect.size.x * 0.34);
            let key_color = if !entry.enabled {
                colors.text_disabled
            } else if entry.has_conflict {
                colors.status_error
            } else {
                colors.accent_primary
            };
            push_text(
                cmds,
                Rect::new(e_rect.origin.x + 6.0, ey + 4.0, key_w, 14.0),
                entry.chord_display.clone(),
                9.5,
                key_color,
            );
            push_text(
                cmds,
                Rect::new(
                    e_rect.origin.x + key_w + 10.0,
                    ey + 4.0,
                    (e_rect.size.x - key_w - 52.0).max(40.0),
                    14.0,
                ),
                entry.action_label.clone(),
                9.5,
                if entry.enabled {
                    colors.text_primary
                } else {
                    colors.text_disabled
                },
            );

            let tag_text = if entry.has_conflict {
                COPY_BINDING_CONFLICT
            } else if !entry.enabled {
                COPY_BINDING_DISABLED
            } else {
                match entry.target_kind {
                    HotkeyBindingKind::Command => COPY_TARGET_COMMAND,
                    HotkeyBindingKind::Macro => COPY_TARGET_MACRO,
                }
            };
            let tag_color = if entry.has_conflict {
                colors.status_error
            } else if !entry.enabled {
                colors.text_disabled
            } else {
                colors.text_secondary
            };
            push_text(
                cmds,
                Rect::new(e_rect.origin.x + e_rect.size.x - 36.0, ey + 4.0, 30.0, 14.0),
                tag_text,
                8.5,
                tag_color,
            );

            hit_zones.push(HotkeyHudHitZone {
                rect: e_rect,
                target: HotkeyHudHitTarget::SelectBinding(entry.binding_id.clone()),
            });
        }
    }

    cmds.len().saturating_sub(start)
}

pub struct HotkeyMapHudView;

impl HotkeyMapHudView {
    #[must_use]
    pub fn render_snapshot(
        snapshot: &HotkeyMapHudSnapshot,
        rect: Rect,
        theme: &StudioThemeTokens,
    ) -> HotkeyMapHudOutput {
        let mut commands = Vec::with_capacity(256);
        let mut hit_zones = Vec::with_capacity(48);
        let stats = Self::render_with_stats(&mut commands, &mut hit_zones, rect, theme, snapshot);
        HotkeyMapHudOutput {
            commands,
            hit_zones,
            stats,
        }
    }

    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        hit_zones: &mut Vec<HotkeyHudHitZone>,
        rect: Rect,
        theme: &StudioThemeTokens,
        snapshot: &HotkeyMapHudSnapshot,
    ) -> HotkeyHudRenderStats {
        let start_len = cmds.len();
        let layout = HotkeyHudLayout::compute(rect);
        let colors = HotkeyHudColors::from_tokens(theme);

        push_rounded(
            cmds,
            layout.root_rect,
            10.0,
            colors.canvas_bg,
            colors.border_subtle,
            1.0,
        );

        let header_primitives = push_header(snapshot, layout.header_rect, &colors, cmds, hit_zones);
        let buffer_primitives =
            push_chord_buffer_panel(snapshot, layout.buffer_rect, &colors, cmds, hit_zones);
        let conflict_primitives =
            push_conflicts_panel(snapshot, layout.conflicts_rect, &colors, cmds, hit_zones);
        let group_primitives =
            push_groups_panel(snapshot, layout.groups_rect, &colors, cmds, hit_zones);

        let total_primitives = cmds.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);

        HotkeyHudRenderStats {
            header_primitives,
            buffer_primitives,
            conflict_primitives,
            group_primitives,
            total_primitives,
            hit_zone_count: hit_zones.len(),
        }
    }
}

#[must_use]
pub fn build_hotkey_map_hud_commands(
    snapshot: &HotkeyMapHudSnapshot,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(440.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    HotkeyMapHudView::render_snapshot(snapshot, rect, theme).commands
}

pub fn build_hotkey_map_hud_view(
    snapshot: &HotkeyMapHudSnapshot,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(440.0),
    );
    let theme = StudioThemeTokens::for_theme(snapshot.theme_id);
    let colors = HotkeyHudColors::from_tokens(theme);
    let output = HotkeyMapHudView::render_snapshot(snapshot, rect, theme);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_HOTKEY_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_HOTKEY_HUD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            output.commands,
        );
        root.declare_semantic(KEY_HOTKEY_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_HOTKEY_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    output.stats.total_primitives
}
