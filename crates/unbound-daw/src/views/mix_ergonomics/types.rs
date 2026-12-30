use serde::{Deserialize, Serialize};
use unbound_daw_core::id::{BusId, TrackId};
use unbound_daw_core::model::BusTarget;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::mix_ergonomics::copy::{COPY_BTN_THEME_DARK, COPY_BTN_THEME_LIGHT};
use crate::views::studio_theme::palette::Rgba8;

pub const MAX_MIX_ERGO_FRAME_PRIMITIVES: usize = 2_400;
pub const QUICK_SNAPSHOT_SLOT_COUNT: usize = 4;

pub const fn mix_ergo_key(name: &str) -> u64 {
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

pub const fn indexed_mix_ergo_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_MIX_ERGO_ROOT: u64 = mix_ergo_key("daw_mix_ergo_root");
pub const KEY_MIX_SNAPSHOT_BAR: u64 = mix_ergo_key("daw_mix_ergo_snapshot_bar");
pub const KEY_MIX_BODY_ROW: u64 = mix_ergo_key("daw_mix_ergo_body_row");
pub const KEY_MIX_STRIP_CANVAS: u64 = mix_ergo_key("daw_mix_ergo_strip_canvas");
pub const KEY_MIX_INSPECTOR_PANEL: u64 = mix_ergo_key("daw_mix_ergo_inspector_panel");
pub const KEY_MIX_BATCH_BAR: u64 = mix_ergo_key("daw_mix_ergo_batch_bar");

pub const KEY_MIX_SLOT_BTN_BASE: u64 = mix_ergo_key("daw_mix_ergo_slot_btn_base");
pub const KEY_MIX_AB_TOGGLE_BTN: u64 = mix_ergo_key("daw_mix_ergo_ab_toggle_btn");
pub const KEY_MIX_LOUDNESS_BTN: u64 = mix_ergo_key("daw_mix_ergo_loudness_btn");
pub const KEY_MIX_SCOPE_BTN: u64 = mix_ergo_key("daw_mix_ergo_scope_btn");
pub const KEY_MIX_CAPTURE_BTN: u64 = mix_ergo_key("daw_mix_ergo_capture_btn");
pub const KEY_MIX_UNDO_BTN: u64 = mix_ergo_key("daw_mix_ergo_undo_btn");
pub const KEY_MIX_THEME_BTN: u64 = mix_ergo_key("daw_mix_ergo_theme_btn");
pub const KEY_MIX_CLUTCH_BTN: u64 = mix_ergo_key("daw_mix_ergo_clutch_btn");

pub const KEY_MIX_ROUTE_MASTER_BTN: u64 = mix_ergo_key("daw_mix_ergo_route_master_btn");
pub const KEY_MIX_ROUTE_GROUP_BTN: u64 = mix_ergo_key("daw_mix_ergo_route_group_btn");
pub const KEY_MIX_CREATE_GROUP_BTN: u64 = mix_ergo_key("daw_mix_ergo_create_group_btn");
pub const KEY_MIX_BATCH_SEND_BTN: u64 = mix_ergo_key("daw_mix_ergo_batch_send_btn");
pub const KEY_MIX_CLEAR_SOLO_BTN: u64 = mix_ergo_key("daw_mix_ergo_clear_solo_btn");
pub const KEY_MIX_CLEAR_MUTE_BTN: u64 = mix_ergo_key("daw_mix_ergo_clear_mute_btn");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MixErgonomicsTheme {
    #[default]
    DarkStudio,
    LightStudio,
}

impl MixErgonomicsTheme {
    pub const fn theme_kind(self) -> ThemeKind {
        match self {
            Self::DarkStudio => ThemeKind::Dark,
            Self::LightStudio => ThemeKind::Light,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::DarkStudio => COPY_BTN_THEME_DARK,
            Self::LightStudio => COPY_BTN_THEME_LIGHT,
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::DarkStudio => Self::LightStudio,
            Self::LightStudio => Self::DarkStudio,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MixErgonomicsPalette {
    pub canvas_bg: Rgba8,
    pub strip_bg: Rgba8,
    pub strip_selected_bg: Rgba8,
    pub strip_hover_bg: Rgba8,
    pub strip_drag_ghost_bg: Rgba8,
    pub border: Rgba8,
    pub selected_border: Rgba8,
    pub drop_indicator: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub fader_track: Rgba8,
    pub fader_fill: Rgba8,
    pub fader_cap: Rgba8,
    pub fader_cap_line: Rgba8,
    pub meter_bg: Rgba8,
    pub meter_low: Rgba8,
    pub meter_mid: Rgba8,
    pub meter_hot: Rgba8,
    pub solo_active: Rgba8,
    pub mute_active: Rgba8,
    pub clutch_banner_bg: Rgba8,
    pub clutch_banner_border: Rgba8,
}

impl MixErgonomicsPalette {
    pub const fn for_theme(theme: MixErgonomicsTheme) -> Self {
        match theme {
            MixErgonomicsTheme::DarkStudio => Self {
                canvas_bg: Rgba8::rgb(20, 22, 28),
                strip_bg: Rgba8::rgb(30, 34, 42),
                strip_selected_bg: Rgba8::rgb(38, 45, 58),
                strip_hover_bg: Rgba8::rgb(42, 50, 66),
                strip_drag_ghost_bg: Rgba8::new(56, 130, 246, 56),
                border: Rgba8::rgb(54, 60, 74),
                selected_border: Rgba8::rgb(96, 165, 250),
                drop_indicator: Rgba8::rgb(56, 189, 248),
                text_primary: Rgba8::rgb(238, 242, 248),
                text_secondary: Rgba8::rgb(154, 165, 184),
                fader_track: Rgba8::rgb(16, 18, 23),
                fader_fill: Rgba8::rgb(59, 130, 246),
                fader_cap: Rgba8::rgb(218, 224, 234),
                fader_cap_line: Rgba8::rgb(30, 34, 42),
                meter_bg: Rgba8::rgb(14, 16, 20),
                meter_low: Rgba8::rgb(34, 197, 94),
                meter_mid: Rgba8::rgb(234, 179, 8),
                meter_hot: Rgba8::rgb(239, 68, 68),
                solo_active: Rgba8::rgb(245, 158, 11),
                mute_active: Rgba8::rgb(239, 68, 68),
                clutch_banner_bg: Rgba8::rgb(66, 42, 16),
                clutch_banner_border: Rgba8::rgb(245, 158, 11),
            },
            MixErgonomicsTheme::LightStudio => Self {
                canvas_bg: Rgba8::rgb(238, 241, 246),
                strip_bg: Rgba8::rgb(250, 251, 253),
                strip_selected_bg: Rgba8::rgb(229, 240, 255),
                strip_hover_bg: Rgba8::rgb(221, 235, 252),
                strip_drag_ghost_bg: Rgba8::new(37, 99, 235, 42),
                border: Rgba8::rgb(198, 206, 218),
                selected_border: Rgba8::rgb(37, 99, 235),
                drop_indicator: Rgba8::rgb(14, 116, 144),
                text_primary: Rgba8::rgb(22, 28, 38),
                text_secondary: Rgba8::rgb(92, 102, 118),
                fader_track: Rgba8::rgb(212, 218, 228),
                fader_fill: Rgba8::rgb(37, 99, 235),
                fader_cap: Rgba8::rgb(52, 60, 74),
                fader_cap_line: Rgba8::rgb(248, 250, 252),
                meter_bg: Rgba8::rgb(218, 224, 232),
                meter_low: Rgba8::rgb(22, 163, 74),
                meter_mid: Rgba8::rgb(202, 138, 4),
                meter_hot: Rgba8::rgb(220, 38, 38),
                solo_active: Rgba8::rgb(217, 119, 6),
                mute_active: Rgba8::rgb(220, 38, 38),
                clutch_banner_bg: Rgba8::rgb(254, 243, 199),
                clutch_banner_border: Rgba8::rgb(217, 119, 6),
            },
        }
    }

    pub const fn link_group_color(color_index: u8) -> Rgba8 {
        const SWATCHES: [Rgba8; 12] = [
            Rgba8::rgb(239, 68, 68),
            Rgba8::rgb(249, 115, 22),
            Rgba8::rgb(245, 158, 11),
            Rgba8::rgb(132, 204, 22),
            Rgba8::rgb(34, 197, 94),
            Rgba8::rgb(20, 184, 166),
            Rgba8::rgb(6, 182, 212),
            Rgba8::rgb(59, 130, 246),
            Rgba8::rgb(99, 102, 241),
            Rgba8::rgb(168, 85, 247),
            Rgba8::rgb(236, 72, 153),
            Rgba8::rgb(244, 63, 94),
        ];
        SWATCHES[(color_index as usize) % SWATCHES.len()]
    }

    pub const fn to_draw2d(c: Rgba8) -> Draw2dColor {
        c.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MixErgonomicsViewportMetrics {
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub snapshot_bar_height_px: f32,
    pub batch_bar_height_px: f32,
    pub body_height_px: f32,
    pub inspector_width_px: f32,
    pub strip_canvas_size: Vec2,
}

impl MixErgonomicsViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let compact = width <= 1_100.0 || height <= 740.0;
        let outer_pad = if compact { 8.0 } else { 12.0 };
        let gap = if compact { 8.0 } else { 10.0 };
        let snapshot_bar_height_px = if compact { 50.0 } else { 56.0 };
        let batch_bar_height_px = if compact { 48.0 } else { 54.0 };
        let body_height_px =
            (height - outer_pad * 2.0 - snapshot_bar_height_px - batch_bar_height_px - gap * 2.0)
                .max(360.0);
        let inspector_width_px = if compact { 256.0 } else { 300.0 };
        let canvas_width = (width - outer_pad * 2.0 - inspector_width_px - gap).max(560.0);

        Self {
            viewport_width_px: width,
            viewport_height_px: height,
            scale_factor,
            compact,
            snapshot_bar_height_px,
            batch_bar_height_px,
            body_height_px,
            inspector_width_px,
            strip_canvas_size: Vec2::new(canvas_width, body_height_px),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MixErgonomicsAction {
    RecallSnapshotSlot(u8),
    CaptureActiveSnapshot,
    ToggleAbSnapshot,
    ToggleLoudnessMatch,
    CycleRecallScope,
    ToggleClutch,
    HoverTrack(Option<TrackId>),
    ToggleSelectTrack(TrackId),
    AdjustLinkedFader {
        track_id: TrackId,
        delta_db: f64,
    },
    PreviewReorder {
        track_id: TrackId,
        target_index: usize,
    },
    CommitReorder {
        track_id: TrackId,
        target_index: usize,
    },
    BatchAssignOutput(BusTarget),
    CreateGroupBusForSelected,
    BatchAddSend(BusId),
    ToggleClearAllSolo,
    ToggleClearAllMute,
    Undo,
    Redo,
    ToggleTheme,
}
