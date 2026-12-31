use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const ADR_STREAMER_PRIMITIVE_BUDGET: usize = 1150;
pub const MAX_TAKE_RATING: u8 = 5;
pub const MAX_BEEP_INDEX: u8 = 3;
pub const MAX_DIALOGUE_DISPLAY_CHARS: usize = 160;
pub const STREAMER_TICK_COUNT: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AdrBoothTheme {
    #[default]
    Obsidian,
    Daylight,
    WarmTape,
    HighContrast,
}

impl AdrBoothTheme {
    pub const ALL: [Self; 4] = [
        Self::Obsidian,
        Self::Daylight,
        Self::WarmTape,
        Self::HighContrast,
    ];

    #[must_use]
    pub const fn to_daw_theme_id(self) -> DawThemeId {
        match self {
            Self::Obsidian => DawThemeId::Dark,
            Self::Daylight => DawThemeId::Light,
            Self::WarmTape => DawThemeId::WarmAnalog,
            Self::HighContrast => DawThemeId::HighContrast,
        }
    }

    #[must_use]
    pub const fn from_daw_theme_id(id: DawThemeId) -> Self {
        match id {
            DawThemeId::Dark => Self::Obsidian,
            DawThemeId::Light => Self::Daylight,
            DawThemeId::WarmAnalog => Self::WarmTape,
            DawThemeId::HighContrast => Self::HighContrast,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdrBoothThemeColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub accent_selection_fill: Rgba8,
    pub accent_selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
    pub lcd_glow: Rgba8,
    pub meter_track: Rgba8,
}

impl AdrBoothThemeColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            accent_selection_fill: tokens.accent.selection_fill,
            accent_selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: tokens.status.error_soft,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_label: tokens.lcd.secondary_label,
            lcd_glow: tokens.lcd.active_glow,
            meter_track: tokens.acoustic_meter.track_bg,
        }
    }

    #[must_use]
    pub const fn for_booth_theme(theme: AdrBoothTheme) -> Self {
        Self::for_theme(theme.to_daw_theme_id())
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn transparent() -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }

    #[must_use]
    pub fn lip_sync_color(&self, offset_ms: f32) -> Rgba8 {
        let abs_ms = if offset_ms.is_finite() {
            offset_ms.abs()
        } else {
            f32::INFINITY
        };
        if abs_ms <= 20.0 {
            self.status_success
        } else if abs_ms <= 45.0 {
            self.status_warning
        } else {
            self.status_error
        }
    }

    #[must_use]
    pub fn lip_sync_soft_color(&self, offset_ms: f32) -> Rgba8 {
        let abs_ms = if offset_ms.is_finite() {
            offset_ms.abs()
        } else {
            f32::INFINITY
        };
        if abs_ms <= 20.0 {
            self.status_success_soft
        } else if abs_ms <= 45.0 {
            self.status_warning_soft
        } else {
            self.status_error_soft
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdrStreamerSnapshot {
    pub cue_code: String,
    pub character_name: String,
    pub dialogue_line: String,
    pub timecode_display: String,
    pub progress_0_to_1: f32,
    pub active_beep_index: u8,
    pub lip_sync_offset_ms: f32,
    pub take_number: u16,
    pub circle_take: bool,
    pub record_armed: bool,
}

impl Default for AdrStreamerSnapshot {
    fn default() -> Self {
        Self {
            cue_code: "第一卷-01".to_string(),
            character_name: "主角".to_string(),
            dialogue_line: "请准备好，信号即将接通。".to_string(),
            timecode_display: "01:00:00:00".to_string(),
            progress_0_to_1: 0.0,
            active_beep_index: 0,
            lip_sync_offset_ms: 0.0,
            take_number: 1,
            circle_take: false,
            record_armed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdrBoothAction {
    ArmRecordToggle,
    ToggleCircleTake,
    NextCue,
    PrevCue,
    TriggerTestBeep,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdrDrawPrimitiveBudgetReport {
    pub total_primitives: usize,
    pub budget_limit: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdrBoothState {
    pub theme: AdrBoothTheme,
    pub snapshot: AdrStreamerSnapshot,
    pub take_rating: u8,
    pub cue_index: usize,
    pub total_cues: usize,
    pub test_beep_triggered: u32,
}

impl Default for AdrBoothState {
    fn default() -> Self {
        Self {
            theme: AdrBoothTheme::Obsidian,
            snapshot: AdrStreamerSnapshot::default(),
            take_rating: 3,
            cue_index: 0,
            total_cues: 1,
            test_beep_triggered: 0,
        }
    }
}

impl AdrBoothState {
    #[must_use]
    pub fn new(theme: AdrBoothTheme, snapshot: AdrStreamerSnapshot) -> Self {
        Self {
            theme,
            snapshot,
            take_rating: 3,
            cue_index: 0,
            total_cues: 1,
            test_beep_triggered: 0,
        }
    }

    pub fn set_rating(&mut self, rating: u8) {
        self.take_rating = rating.min(MAX_TAKE_RATING);
    }

    pub fn apply_action(&mut self, action: AdrBoothAction) {
        match action {
            AdrBoothAction::ArmRecordToggle => {
                self.snapshot.record_armed = !self.snapshot.record_armed;
            }
            AdrBoothAction::ToggleCircleTake => {
                self.snapshot.circle_take = !self.snapshot.circle_take;
            }
            AdrBoothAction::NextCue => {
                if self.total_cues > 0 && self.cue_index + 1 < self.total_cues {
                    self.cue_index += 1;
                }
            }
            AdrBoothAction::PrevCue => {
                if self.cue_index > 0 {
                    self.cue_index -= 1;
                }
            }
            AdrBoothAction::TriggerTestBeep => {
                self.test_beep_triggered = self.test_beep_triggered.saturating_add(1);
                let next = (self.snapshot.active_beep_index % MAX_BEEP_INDEX).saturating_add(1);
                self.snapshot.active_beep_index = next;
            }
        }
    }
}

#[must_use]
pub fn clamped_progress(progress_0_to_1: f32) -> f32 {
    if progress_0_to_1.is_finite() {
        progress_0_to_1.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub fn clamped_beep_index(active_beep_index: u8) -> u8 {
    active_beep_index.min(MAX_BEEP_INDEX)
}

#[must_use]
pub fn clamped_rating_from_snapshot(snapshot: &AdrStreamerSnapshot) -> u8 {
    if snapshot.circle_take {
        MAX_TAKE_RATING
    } else if snapshot.lip_sync_offset_ms.is_finite() && snapshot.lip_sync_offset_ms.abs() <= 20.0 {
        4
    } else if snapshot.lip_sync_offset_ms.is_finite() && snapshot.lip_sync_offset_ms.abs() <= 45.0 {
        3
    } else {
        1
    }
}

#[must_use]
pub fn truncated_dialogue_line(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (idx, ch) in trimmed.chars().enumerate() {
        if idx >= MAX_DIALOGUE_DISPLAY_CHARS {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
