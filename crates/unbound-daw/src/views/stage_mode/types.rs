use serde::{Deserialize, Serialize};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::stage_mode::copy::{
    COPY_CPU_CRITICAL, COPY_CPU_NORMAL, COPY_CPU_WARNING, COPY_THEME_DARK_STAGE,
    COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT_REHEARSAL,
};
use crate::views::studio_theme::palette::Rgba8;

pub const STAGE_MACRO_COUNT: usize = 8;
pub const STAGE_MIN_SCENE_HIT_PX: f32 = 56.0;
pub const STAGE_MAX_FRAME_PRIMITIVES: usize = 1_200;

pub const fn stage_key(name: &str) -> u64 {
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

pub const fn indexed_stage_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_STAGE_ROOT: u64 = stage_key("daw_stage_root");
pub const KEY_STAGE_SAFETY_BAR: u64 = stage_key("daw_stage_safety_bar");
pub const KEY_STAGE_BODY_ROW: u64 = stage_key("daw_stage_body_row");
pub const KEY_STAGE_SETLIST_PANEL: u64 = stage_key("daw_stage_setlist_panel");
pub const KEY_STAGE_CENTER_COLUMN: u64 = stage_key("daw_stage_center_column");
pub const KEY_STAGE_HUD_CANVAS: u64 = stage_key("daw_stage_hud_canvas");
pub const KEY_STAGE_MACRO_DECK: u64 = stage_key("daw_stage_macro_deck");
pub const KEY_STAGE_METER_PANEL: u64 = stage_key("daw_stage_meter_panel");
pub const KEY_STAGE_METER_CANVAS: u64 = stage_key("daw_stage_meter_canvas");
pub const KEY_STAGE_SCENES_ROW: u64 = stage_key("daw_stage_scenes_row");

pub const KEY_STAGE_PLAY_BTN: u64 = stage_key("daw_stage_play_btn");
pub const KEY_STAGE_STOP_BTN: u64 = stage_key("daw_stage_stop_btn");
pub const KEY_STAGE_PREV_SONG_BTN: u64 = stage_key("daw_stage_prev_song_btn");
pub const KEY_STAGE_NEXT_SONG_BTN: u64 = stage_key("daw_stage_next_song_btn");
pub const KEY_STAGE_LOCK_BTN: u64 = stage_key("daw_stage_lock_btn");
pub const KEY_STAGE_PANIC_BTN: u64 = stage_key("daw_stage_panic_btn");
pub const KEY_STAGE_MASTER_MUTE_BTN: u64 = stage_key("daw_stage_master_mute_btn");
pub const KEY_STAGE_LIMITER_BTN: u64 = stage_key("daw_stage_limiter_btn");
pub const KEY_STAGE_CLEAR_CLIP_BTN: u64 = stage_key("daw_stage_clear_clip_btn");
pub const KEY_STAGE_THEME_CYCLE_BTN: u64 = stage_key("daw_stage_theme_cycle_btn");

pub const KEY_STAGE_SONG_ROW_BASE: u64 = stage_key("daw_stage_song_row_base");
pub const KEY_STAGE_SCENE_BTN_BASE: u64 = stage_key("daw_stage_scene_btn_base");
pub const KEY_STAGE_MACRO_CARD_BASE: u64 = stage_key("daw_stage_macro_card_base");
pub const KEY_STAGE_MACRO_CANVAS_BASE: u64 = stage_key("daw_stage_macro_canvas_base");
pub const KEY_STAGE_MACRO_MINUS_BASE: u64 = stage_key("daw_stage_macro_minus_base");
pub const KEY_STAGE_MACRO_PLUS_BASE: u64 = stage_key("daw_stage_macro_plus_base");
pub const KEY_STAGE_MACRO_RESET_BASE: u64 = stage_key("daw_stage_macro_reset_base");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageVisualTheme {
    #[default]
    DarkStage,
    HighContrastStage,
    LightRehearsal,
}

impl StageVisualTheme {
    pub const ALL: [Self; 3] = [
        Self::DarkStage,
        Self::HighContrastStage,
        Self::LightRehearsal,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::DarkStage => COPY_THEME_DARK_STAGE,
            Self::HighContrastStage => COPY_THEME_HIGH_CONTRAST,
            Self::LightRehearsal => COPY_THEME_LIGHT_REHEARSAL,
        }
    }

    pub const fn theme_kind(self) -> ThemeKind {
        match self {
            Self::DarkStage | Self::HighContrastStage => ThemeKind::Dark,
            Self::LightRehearsal => ThemeKind::Light,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::DarkStage => Self::HighContrastStage,
            Self::HighContrastStage => Self::LightRehearsal,
            Self::LightRehearsal => Self::DarkStage,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagePalette {
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub hud_accent: Rgba8,
    pub beat_active: Rgba8,
    pub beat_idle: Rgba8,
    pub meter_safe: Rgba8,
    pub meter_warn: Rgba8,
    pub meter_clip: Rgba8,
    pub lock_active: Rgba8,
    pub macro_arc_track: Rgba8,
    pub macro_arc_fill: Rgba8,
}

impl StagePalette {
    pub const fn for_theme(theme: StageVisualTheme) -> Self {
        match theme {
            StageVisualTheme::DarkStage => Self {
                canvas_bg: Rgba8::rgb(11, 14, 20),
                panel_bg: Rgba8::rgb(18, 22, 31),
                card_bg: Rgba8::rgb(24, 30, 42),
                border: Rgba8::rgb(68, 82, 108),
                text_primary: Rgba8::rgb(245, 248, 255),
                text_secondary: Rgba8::rgb(194, 206, 226),
                hud_accent: Rgba8::rgb(110, 222, 255),
                beat_active: Rgba8::rgb(72, 232, 148),
                beat_idle: Rgba8::rgb(42, 50, 66),
                meter_safe: Rgba8::rgb(58, 224, 134),
                meter_warn: Rgba8::rgb(255, 200, 66),
                meter_clip: Rgba8::rgb(255, 92, 92),
                lock_active: Rgba8::rgb(255, 196, 62),
                macro_arc_track: Rgba8::rgb(54, 66, 86),
                macro_arc_fill: Rgba8::rgb(110, 222, 255),
            },
            StageVisualTheme::HighContrastStage => Self {
                canvas_bg: Rgba8::rgb(0, 0, 0),
                panel_bg: Rgba8::rgb(8, 8, 12),
                card_bg: Rgba8::rgb(14, 14, 20),
                border: Rgba8::rgb(235, 235, 245),
                text_primary: Rgba8::rgb(255, 255, 255),
                text_secondary: Rgba8::rgb(240, 246, 255),
                hud_accent: Rgba8::rgb(255, 236, 64),
                beat_active: Rgba8::rgb(80, 255, 140),
                beat_idle: Rgba8::rgb(46, 46, 56),
                meter_safe: Rgba8::rgb(80, 255, 140),
                meter_warn: Rgba8::rgb(255, 230, 56),
                meter_clip: Rgba8::rgb(255, 102, 102),
                lock_active: Rgba8::rgb(255, 236, 64),
                macro_arc_track: Rgba8::rgb(72, 72, 84),
                macro_arc_fill: Rgba8::rgb(255, 236, 64),
            },
            StageVisualTheme::LightRehearsal => Self {
                canvas_bg: Rgba8::rgb(244, 247, 252),
                panel_bg: Rgba8::rgb(255, 255, 255),
                card_bg: Rgba8::rgb(236, 241, 249),
                border: Rgba8::rgb(104, 118, 140),
                text_primary: Rgba8::rgb(14, 18, 28),
                text_secondary: Rgba8::rgb(44, 54, 72),
                hud_accent: Rgba8::rgb(8, 66, 152),
                beat_active: Rgba8::rgb(14, 128, 68),
                beat_idle: Rgba8::rgb(206, 214, 228),
                meter_safe: Rgba8::rgb(16, 134, 72),
                meter_warn: Rgba8::rgb(174, 110, 0),
                meter_clip: Rgba8::rgb(188, 26, 38),
                lock_active: Rgba8::rgb(164, 96, 0),
                macro_arc_track: Rgba8::rgb(196, 206, 222),
                macro_arc_fill: Rgba8::rgb(8, 66, 152),
            },
        }
    }

    pub const fn to_draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageCpuAlertLevel {
    #[default]
    Normal,
    Warning,
    Critical,
}

impl StageCpuAlertLevel {
    pub fn from_percent(cpu_percent: f32) -> Self {
        if cpu_percent > 95.0 {
            Self::Critical
        } else if cpu_percent > 80.0 {
            Self::Warning
        } else {
            Self::Normal
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Normal => COPY_CPU_NORMAL,
            Self::Warning => COPY_CPU_WARNING,
            Self::Critical => COPY_CPU_CRITICAL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageViewportMetrics {
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub safety_bar_height_px: f32,
    pub setlist_width_px: f32,
    pub meter_panel_width_px: f32,
    pub center_width_px: f32,
    pub body_height_px: f32,
    pub hud_canvas_size: Vec2,
    pub meter_canvas_size: Vec2,
    pub macro_card_width_px: f32,
    pub macro_canvas_size: Vec2,
    pub scene_button_width_px: f32,
    pub scene_button_height_px: f32,
    pub visible_setlist_rows: usize,
}

impl StageViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let w = width_px.max(960.0);
        let h = height_px.max(640.0);
        let compact = w < 1_160.0 || h < 760.0;
        let outer_pad = if compact { 8.0 } else { 12.0 };
        let gap = if compact { 8.0 } else { 12.0 };
        let safety_bar_height_px = if compact { 46.0 } else { 54.0 };
        let body_height_px = (h - safety_bar_height_px - outer_pad * 2.0 - gap).max(480.0);

        let setlist_width_px = if compact { 256.0 } else { 312.0 };
        let meter_panel_width_px = if compact { 148.0 } else { 184.0 };
        let center_width_px =
            (w - outer_pad * 2.0 - setlist_width_px - meter_panel_width_px - gap * 2.0).max(420.0);

        let hud_height = if compact { 166.0 } else { 208.0 };
        let hud_canvas_size = Vec2::new((center_width_px - 16.0).max(380.0), hud_height);

        let meter_canvas_height = (body_height_px - if compact { 164.0 } else { 186.0 }).max(240.0);
        let meter_canvas_size = Vec2::new(
            (meter_panel_width_px - 16.0).max(116.0),
            meter_canvas_height,
        );

        let macro_inner_w = (center_width_px - 20.0).max(380.0);
        let macro_col_gap = if compact { 6.0 } else { 8.0 };
        let macro_card_width_px = ((macro_inner_w - macro_col_gap * 3.0) / 4.0).max(86.0);
        let macro_canvas_w = (macro_card_width_px - 12.0).max(64.0);
        let macro_canvas_h = if compact { 58.0 } else { 72.0 };
        let macro_canvas_size = Vec2::new(macro_canvas_w, macro_canvas_h);

        let scene_button_width_px = if compact { 56.0 } else { 64.0 };
        let scene_button_height_px = STAGE_MIN_SCENE_HIT_PX;
        let visible_setlist_rows = if compact { 5 } else { 6 };

        Self {
            viewport_width_px: w,
            viewport_height_px: h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            compact,
            safety_bar_height_px,
            setlist_width_px,
            meter_panel_width_px,
            center_width_px,
            body_height_px,
            hud_canvas_size,
            meter_canvas_size,
            macro_card_width_px,
            macro_canvas_size,
            scene_button_width_px,
            scene_button_height_px,
            visible_setlist_rows,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageMacroSlot {
    pub index: usize,
    pub name: String,
    pub target_label: String,
    pub value_norm: f32,
    pub default_norm: f32,
}

impl StageMacroSlot {
    pub fn new(
        index: usize,
        name: impl Into<String>,
        target_label: impl Into<String>,
        value_norm: f32,
        default_norm: f32,
    ) -> Self {
        Self {
            index,
            name: name.into(),
            target_label: target_label.into(),
            value_norm: value_norm.clamp(0.0, 1.0),
            default_norm: default_norm.clamp(0.0, 1.0),
        }
    }

    pub fn set_norm(&mut self, value: f32) -> bool {
        let clamped = value.clamp(0.0, 1.0);
        if (self.value_norm - clamped).abs() < 1e-5 {
            return false;
        }
        self.value_norm = clamped;
        true
    }

    pub fn nudge(&mut self, delta: f32) -> bool {
        self.set_norm(self.value_norm + delta)
    }

    pub fn reset(&mut self) -> bool {
        self.set_norm(self.default_norm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageMeterSnapshot {
    pub left_peak_db: f32,
    pub right_peak_db: f32,
    pub left_rms_db: f32,
    pub right_rms_db: f32,
    pub left_hold_db: f32,
    pub right_hold_db: f32,
    pub left_clipped: bool,
    pub right_clipped: bool,
    pub cpu_load_percent: f32,
    pub xrun_count: u32,
}

impl Default for StageMeterSnapshot {
    fn default() -> Self {
        Self {
            left_peak_db: -8.4,
            right_peak_db: -7.8,
            left_rms_db: -14.2,
            right_rms_db: -13.6,
            left_hold_db: -5.2,
            right_hold_db: -4.8,
            left_clipped: false,
            right_clipped: false,
            cpu_load_percent: 34.0,
            xrun_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageTransportReadout {
    pub playing: bool,
    pub bar: u32,
    pub beat: u8,
    pub sixteenth: u8,
    pub bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub elapsed_secs: f32,
    pub next_transition_beats: u32,
    pub total_transition_beats: u32,
}

impl Default for StageTransportReadout {
    fn default() -> Self {
        Self {
            playing: true,
            bar: 17,
            beat: 3,
            sixteenth: 1,
            bpm_milli: 124_000,
            time_sig_num: 4,
            time_sig_den: 4,
            elapsed_secs: 64.5,
            next_transition_beats: 6,
            total_transition_beats: 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DestructiveStageCommand {
    DeleteTrack,
    DeleteClip,
    CloseProject,
    ClearSlot,
    OverwriteProject,
    ReorderSetlist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageCommandOutcome {
    Executed,
    BlockedByStageLock(DestructiveStageCommand),
    Ignored,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StageModeAction {
    TogglePlay,
    Stop,
    PrevSong,
    NextSong,
    SelectSong(usize),
    ToggleSkipSong(usize),
    ReorderSong { from: usize, to: usize },
    TriggerScene(usize),
    SetMacroNorm { slot: usize, value: f32 },
    NudgeMacro { slot: usize, delta: f32 },
    ResetMacro(usize),
    ToggleMasterMute,
    ToggleMasterLimiter,
    TriggerAllNotesOff,
    ClearMeterClips,
    EngageStageLock,
    BeginUnlockHold,
    TickUnlockHold { delta_ms: u64 },
    CancelUnlockHold,
    ForceUnlockShortcut,
    RequestDestructive(DestructiveStageCommand),
    SetVisualTheme(StageVisualTheme),
    CycleVisualTheme,
}
