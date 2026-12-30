pub mod copy;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::chord_assistant_hud_ui::copy::{
    COPY_EMPTY_RECOMMENDATIONS, COPY_FOOTER_HINT, COPY_HUD_SUBTITLE, COPY_HUD_TITLE,
    COPY_QUALITY_DOMINANT_SEVENTH, COPY_QUALITY_HALF_DIMINISHED, COPY_QUALITY_MAJOR_SEVENTH,
    COPY_QUALITY_MINOR_SEVENTH, COPY_SECTION_KEY_CONTEXT, COPY_SECTION_PREVIEW,
    COPY_SECTION_RECOMMENDED, COPY_SECTION_VOICE_LEADING, COPY_STATUS_AUDITIONING,
    COPY_STATUS_CANDIDATE, COPY_STATUS_SELECTED, COPY_STATUS_TOP_PICK, format_chord_meta,
    format_key_badge_title, format_key_confidence, format_percent_int, format_relative_key,
    harmonic_role_label, tension_level_label, voice_leading_metric_label,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub const MAX_RECOMMENDED_CHORDS: usize = 6;
pub const VOICE_LEADING_BAR_COUNT: usize = 5;
pub const CHORD_ASSISTANT_HUD_MAX_PRIMITIVES: usize = 320;

const fn hud_key(name: &str) -> u64 {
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

pub const KEY_CHORD_ASSISTANT_HUD_ROOT: u64 = hud_key("daw_chord_assistant_hud_root");
pub const KEY_CHORD_ASSISTANT_HUD_CANVAS: u64 = hud_key("daw_chord_assistant_hud_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleQuality {
    Major,
    Minor,
    Dorian,
    Mixolydian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicRole {
    Tonic,
    Subdominant,
    Dominant,
    Borrowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TensionLevel {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceLeadingMetric {
    OverallSmoothness,
    CommonToneRetention,
    StepwiseMotion,
    BassContinuity,
    LeadingToneResolution,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceLeadingScoreBar {
    pub metric: VoiceLeadingMetric,
    pub score: f32,
}

impl VoiceLeadingScoreBar {
    #[must_use]
    pub const fn new(metric: VoiceLeadingMetric, score: f32) -> Self {
        Self { metric, score }
    }

    #[must_use]
    pub fn normalized_score(self) -> f32 {
        if self.score.is_finite() {
            self.score.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecommendedChordCard {
    pub index: usize,
    pub roman_numeral: String,
    pub symbol: String,
    pub quality_label: &'static str,
    pub role: HarmonicRole,
    pub tension: TensionLevel,
    pub confidence: f32,
    pub common_tones: u8,
    pub avg_semitone_step: f32,
    pub voice_leading_bars: [VoiceLeadingScoreBar; VOICE_LEADING_BAR_COUNT],
}

impl RecommendedChordCard {
    #[must_use]
    pub fn overall_score(&self) -> f32 {
        self.voice_leading_bars[0].normalized_score()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyContextBadge {
    pub root_name: String,
    pub scale_quality: ScaleQuality,
    pub key_signature_label: String,
    pub confidence: f32,
    pub relative_key_label: String,
}

impl Default for KeyContextBadge {
    fn default() -> Self {
        Self {
            root_name: String::from("C"),
            scale_quality: ScaleQuality::Major,
            key_signature_label: String::from("无升降号"),
            confidence: 0.94,
            relative_key_label: String::from("A 小调"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordAssistantHudState {
    pub theme_id: DawThemeId,
    pub key_badge: KeyContextBadge,
    pub recommendations: Vec<RecommendedChordCard>,
    pub selected_index: usize,
    pub hovered_index: Option<usize>,
    pub auditioning_index: Option<usize>,
    pub progression_preview: Vec<String>,
}

impl Default for ChordAssistantHudState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            key_badge: KeyContextBadge::default(),
            recommendations: default_recommendations(),
            selected_index: 0,
            hovered_index: None,
            auditioning_index: None,
            progression_preview: vec![
                String::from("Cmaj7"),
                String::from("Am7"),
                String::from("Dm7"),
                String::from("G7"),
            ],
        }
    }
}

impl ChordAssistantHudState {
    #[must_use]
    pub fn selected_card(&self) -> Option<&RecommendedChordCard> {
        self.recommendations
            .get(self.selected_index)
            .or_else(|| self.recommendations.first())
    }
}

fn default_recommendations() -> Vec<RecommendedChordCard> {
    vec![
        RecommendedChordCard {
            index: 0,
            roman_numeral: String::from("IVmaj7"),
            symbol: String::from("Fmaj7"),
            quality_label: COPY_QUALITY_MAJOR_SEVENTH,
            role: HarmonicRole::Subdominant,
            tension: TensionLevel::Low,
            confidence: 0.92,
            common_tones: 2,
            avg_semitone_step: 1.5,
            voice_leading_bars: [
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, 0.91),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::CommonToneRetention, 0.85),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::StepwiseMotion, 0.92),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::BassContinuity, 0.88),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::LeadingToneResolution, 0.82),
            ],
        },
        RecommendedChordCard {
            index: 1,
            roman_numeral: String::from("V7"),
            symbol: String::from("G7"),
            quality_label: COPY_QUALITY_DOMINANT_SEVENTH,
            role: HarmonicRole::Dominant,
            tension: TensionLevel::High,
            confidence: 0.89,
            common_tones: 1,
            avg_semitone_step: 1.8,
            voice_leading_bars: [
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, 0.84),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::CommonToneRetention, 0.65),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::StepwiseMotion, 0.86),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::BassContinuity, 0.79),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::LeadingToneResolution, 0.96),
            ],
        },
        RecommendedChordCard {
            index: 2,
            roman_numeral: String::from("vim7"),
            symbol: String::from("Am7"),
            quality_label: COPY_QUALITY_MINOR_SEVENTH,
            role: HarmonicRole::Tonic,
            tension: TensionLevel::Low,
            confidence: 0.86,
            common_tones: 3,
            avg_semitone_step: 1.0,
            voice_leading_bars: [
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, 0.95),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::CommonToneRetention, 0.98),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::StepwiseMotion, 0.94),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::BassContinuity, 0.90),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::LeadingToneResolution, 0.76),
            ],
        },
        RecommendedChordCard {
            index: 3,
            roman_numeral: String::from("iim7"),
            symbol: String::from("Dm7"),
            quality_label: COPY_QUALITY_MINOR_SEVENTH,
            role: HarmonicRole::Subdominant,
            tension: TensionLevel::Medium,
            confidence: 0.83,
            common_tones: 1,
            avg_semitone_step: 1.4,
            voice_leading_bars: [
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, 0.87),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::CommonToneRetention, 0.72),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::StepwiseMotion, 0.91),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::BassContinuity, 0.85),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::LeadingToneResolution, 0.80),
            ],
        },
        RecommendedChordCard {
            index: 4,
            roman_numeral: String::from("iiim7"),
            symbol: String::from("Em7"),
            quality_label: COPY_QUALITY_MINOR_SEVENTH,
            role: HarmonicRole::Tonic,
            tension: TensionLevel::Medium,
            confidence: 0.78,
            common_tones: 2,
            avg_semitone_step: 1.2,
            voice_leading_bars: [
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, 0.89),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::CommonToneRetention, 0.84),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::StepwiseMotion, 0.88),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::BassContinuity, 0.82),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::LeadingToneResolution, 0.78),
            ],
        },
        RecommendedChordCard {
            index: 5,
            roman_numeral: String::from("viim7b5"),
            symbol: String::from("Bm7b5"),
            quality_label: COPY_QUALITY_HALF_DIMINISHED,
            role: HarmonicRole::Borrowed,
            tension: TensionLevel::High,
            confidence: 0.72,
            common_tones: 1,
            avg_semitone_step: 1.6,
            voice_leading_bars: [
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, 0.79),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::CommonToneRetention, 0.62),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::StepwiseMotion, 0.84),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::BassContinuity, 0.74),
                VoiceLeadingScoreBar::new(VoiceLeadingMetric::LeadingToneResolution, 0.93),
            ],
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChordAssistantHudAction {
    SetTheme(DawThemeId),
    SelectChord(usize),
    HoverChord(Option<usize>),
    SetAuditioning(Option<usize>),
    SetKeyBadge(KeyContextBadge),
    SetRecommendations(Vec<RecommendedChordCard>),
    CycleNextChord,
    CyclePreviousChord,
    ResetSelection,
}

pub fn apply_chord_assistant_action(
    state: &mut ChordAssistantHudState,
    action: ChordAssistantHudAction,
) -> bool {
    match action {
        ChordAssistantHudAction::SetTheme(theme_id) => {
            if state.theme_id == theme_id {
                return false;
            }
            state.theme_id = theme_id;
            true
        }
        ChordAssistantHudAction::SelectChord(index) => {
            if state.recommendations.is_empty() || index >= state.recommendations.len() {
                return false;
            }
            if state.selected_index == index {
                return false;
            }
            state.selected_index = index;
            true
        }
        ChordAssistantHudAction::HoverChord(index) => {
            let next = index.filter(|i| *i < state.recommendations.len());
            if state.hovered_index == next {
                return false;
            }
            state.hovered_index = next;
            true
        }
        ChordAssistantHudAction::SetAuditioning(index) => {
            let next = index.filter(|i| *i < state.recommendations.len());
            if state.auditioning_index == next {
                return false;
            }
            state.auditioning_index = next;
            true
        }
        ChordAssistantHudAction::SetKeyBadge(badge) => {
            if state.key_badge == badge {
                return false;
            }
            state.key_badge = badge;
            true
        }
        ChordAssistantHudAction::SetRecommendations(mut cards) => {
            if cards.len() > MAX_RECOMMENDED_CHORDS {
                cards.truncate(MAX_RECOMMENDED_CHORDS);
            }
            state.recommendations = cards;
            if state.selected_index >= state.recommendations.len() {
                state.selected_index = 0;
            }
            state.hovered_index = None;
            state.auditioning_index = None;
            true
        }
        ChordAssistantHudAction::CycleNextChord => {
            let len = state.recommendations.len();
            if len == 0 {
                return false;
            }
            state.selected_index = (state.selected_index + 1) % len;
            true
        }
        ChordAssistantHudAction::CyclePreviousChord => {
            let len = state.recommendations.len();
            if len == 0 {
                return false;
            }
            state.selected_index = if state.selected_index == 0 {
                len - 1
            } else {
                state.selected_index - 1
            };
            true
        }
        ChordAssistantHudAction::ResetSelection => {
            if state.selected_index == 0
                && state.hovered_index.is_none()
                && state.auditioning_index.is_none()
            {
                return false;
            }
            state.selected_index = 0;
            state.hovered_index = None;
            state.auditioning_index = None;
            true
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordAssistantHudColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub card_overlay: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub meter_track: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub status_collab_diff: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
}

impl ChordAssistantHudColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            card_overlay: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            status_collab_diff: tokens.status.collab_diff,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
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

    #[must_use]
    pub const fn role_accent(&self, role: HarmonicRole) -> Rgba8 {
        match role {
            HarmonicRole::Tonic => self.status_success,
            HarmonicRole::Subdominant => self.accent_primary,
            HarmonicRole::Dominant => self.status_warning,
            HarmonicRole::Borrowed => self.status_collab_diff,
        }
    }

    #[must_use]
    pub const fn tension_color(&self, tension: TensionLevel) -> Rgba8 {
        match tension {
            TensionLevel::Low => self.meter_green,
            TensionLevel::Medium => self.meter_yellow,
            TensionLevel::High => self.meter_red,
        }
    }

    #[must_use]
    pub fn score_color(&self, score: f32) -> Rgba8 {
        if score >= 0.85 {
            self.meter_green
        } else if score >= 0.65 {
            self.meter_yellow
        } else {
            self.meter_red
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordAssistantHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub key_badge_rect: Rect,
    pub cards_section_rect: Rect,
    pub voice_leading_rect: Rect,
    pub footer_rect: Rect,
}

impl ChordAssistantHudLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_w = (rect.size.x - pad * 2.0).max(240.0);
        let x0 = rect.origin.x + pad;
        let mut y = rect.origin.y + pad;

        let header_h = 64.0;
        let header_rect = Rect::new(x0, y, inner_w, header_h);
        let badge_w = (inner_w * 0.34).clamp(180.0, 290.0);
        let badge_h = 46.0;
        let key_badge_rect = Rect::new(
            x0 + inner_w - badge_w - 10.0,
            y + (header_h - badge_h) * 0.5,
            badge_w,
            badge_h,
        );
        y += header_h + gap;

        let footer_h = 34.0;
        let remaining_h = (rect.size.y - (y - rect.origin.y) - pad - footer_h - gap * 2.0).max(200.0);
        let cards_h = (remaining_h * 0.58).max(120.0);
        let cards_section_rect = Rect::new(x0, y, inner_w, cards_h);
        y += cards_h + gap;

        let vl_h = (remaining_h - cards_h).max(96.0);
        let voice_leading_rect = Rect::new(x0, y, inner_w, vl_h);
        y += vl_h + gap;

        let footer_rect = Rect::new(x0, y, inner_w, footer_h);

        Self {
            root_rect: rect,
            header_rect,
            key_badge_rect,
            cards_section_rect,
            voice_leading_rect,
            footer_rect,
        }
    }

    #[must_use]
    pub fn card_rect(&self, index: usize, count: usize) -> Rect {
        let gap = 8.0;
        let pad_x = 12.0;
        let header_offset = 30.0;
        let cols = if self.cards_section_rect.size.x >= 760.0 {
            3usize
        } else {
            2usize
        };
        let rows = count.max(1).div_ceil(cols);
        let grid_w = (self.cards_section_rect.size.x - pad_x * 2.0).max(120.0);
        let grid_h = (self.cards_section_rect.size.y - header_offset - 10.0).max(60.0);
        let col_w = ((grid_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(64.0);
        let row_h = ((grid_h - gap * (rows.saturating_sub(1) as f32)) / rows as f32).max(48.0);
        let col = index % cols;
        let row = index / cols;
        Rect::new(
            self.cards_section_rect.origin.x + pad_x + col as f32 * (col_w + gap),
            self.cards_section_rect.origin.y + header_offset + row as f32 * (row_h + gap),
            col_w,
            row_h,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChordAssistantHudRenderStats {
    pub root_primitives: usize,
    pub header_primitives: usize,
    pub key_badge_primitives: usize,
    pub chord_card_primitives: usize,
    pub voice_leading_bar_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

pub struct ChordAssistantHudView;

impl ChordAssistantHudView {
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &ChordAssistantHudState,
    ) -> ChordAssistantHudRenderStats {
        let start_len = cmds.len();
        let layout = ChordAssistantHudLayout::compute(rect);
        let colors = ChordAssistantHudColors::from_tokens(theme);

        let root_start = cmds.len();
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: ChordAssistantHudColors::draw2d(colors.canvas_bg),
            stroke: ChordAssistantHudColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let root_primitives = cmds.len().saturating_sub(root_start);

        let header_primitives = push_header_commands(layout.header_rect, &colors, cmds);
        let key_badge_primitives =
            push_key_badge_commands(&state.key_badge, layout.key_badge_rect, &colors, cmds);
        let chord_card_primitives =
            push_chord_cards_commands(state, &layout, &colors, cmds);
        let voice_leading_bar_primitives =
            push_voice_leading_panel_commands(state, layout.voice_leading_rect, &colors, cmds);
        let footer_primitives = push_footer_commands(state, layout.footer_rect, &colors, cmds);

        let total_primitives = cmds.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= CHORD_ASSISTANT_HUD_MAX_PRIMITIVES);

        ChordAssistantHudRenderStats {
            root_primitives,
            header_primitives,
            key_badge_primitives,
            chord_card_primitives,
            voice_leading_bar_primitives,
            footer_primitives,
            total_primitives,
        }
    }
}

fn push_header_commands(
    rect: Rect,
    colors: &ChordAssistantHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ChordAssistantHudColors::draw2d(colors.panel_bg),
        stroke: ChordAssistantHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 18.0, rect.origin.y + 22.0),
        radius: 5.0,
        fill: ChordAssistantHudColors::draw2d(colors.accent_primary),
        stroke: ChordAssistantHudColors::draw2d(colors.accent_soft),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 30.0, rect.origin.y + 12.0, 220.0, 20.0),
        COPY_HUD_TITLE,
        15.0,
        ChordAssistantHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 16.0,
            rect.origin.y + 36.0,
            (rect.size.x * 0.6).max(160.0),
            16.0,
        ),
        COPY_HUD_SUBTITLE,
        10.5,
        ChordAssistantHudColors::draw2d(colors.text_secondary),
    ));
    cmds.len().saturating_sub(start_len)
}

fn push_key_badge_commands(
    badge: &KeyContextBadge,
    rect: Rect,
    colors: &ChordAssistantHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [7.0; 4],
        fill: ChordAssistantHudColors::draw2d(colors.lcd_bg),
        stroke: ChordAssistantHudColors::draw2d(colors.lcd_border),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 6.0,
            3.5,
            (rect.size.y - 12.0).max(12.0),
        ),
        fill: ChordAssistantHudColors::draw2d(colors.accent_primary),
        stroke: ChordAssistantHudColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let key_title = format_key_badge_title(&badge.root_name, badge.scale_quality);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 6.0, 120.0, 18.0),
        format!("{COPY_SECTION_KEY_CONTEXT} · {key_title}"),
        12.0,
        ChordAssistantHudColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 16.0,
            rect.origin.y + 25.0,
            (rect.size.x - 24.0).max(100.0),
            15.0,
        ),
        format!(
            "{} · {} · {}",
            badge.key_signature_label,
            format_relative_key(&badge.relative_key_label),
            format_key_confidence(badge.confidence)
        ),
        9.5,
        ChordAssistantHudColors::draw2d(colors.text_secondary),
    ));
    cmds.len().saturating_sub(start_len)
}

fn push_chord_cards_commands(
    state: &ChordAssistantHudState,
    layout: &ChordAssistantHudLayout,
    colors: &ChordAssistantHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let section = layout.cards_section_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: section,
        radii: [8.0; 4],
        fill: ChordAssistantHudColors::draw2d(colors.panel_bg),
        stroke: ChordAssistantHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(section.origin.x + 12.0, section.origin.y + 8.0, 240.0, 16.0),
        COPY_SECTION_RECOMMENDED,
        12.0,
        ChordAssistantHudColors::draw2d(colors.text_primary),
    ));

    if state.recommendations.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                section.origin.x + 12.0,
                section.origin.y + 32.0,
                (section.size.x - 24.0).max(120.0),
                (section.size.y - 44.0).max(48.0),
            ),
            radii: [6.0; 4],
            fill: ChordAssistantHudColors::draw2d(colors.card_bg),
            stroke: ChordAssistantHudColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                section.origin.x + 24.0,
                section.origin.y + section.size.y * 0.5 - 6.0,
                (section.size.x - 48.0).max(120.0),
                18.0,
            ),
            COPY_EMPTY_RECOMMENDATIONS,
            11.0,
            ChordAssistantHudColors::draw2d(colors.text_disabled),
        ));
        return cmds.len().saturating_sub(start_len);
    }

    let visible_count = state.recommendations.len().min(MAX_RECOMMENDED_CHORDS);
    for (idx, card) in state.recommendations.iter().take(visible_count).enumerate() {
        let card_rect = layout.card_rect(idx, visible_count);
        let is_selected = idx == state.selected_index;
        let is_hovered = state.hovered_index == Some(idx);
        let is_auditioning = state.auditioning_index == Some(idx);
        let role_color = colors.role_accent(card.role);
        let tension_color = colors.tension_color(card.tension);

        let fill = if is_selected {
            colors.selection_fill
        } else if is_hovered {
            colors.card_overlay
        } else {
            colors.card_bg
        };
        let stroke = if is_selected {
            colors.selection_border
        } else if is_hovered {
            colors.focus_ring
        } else {
            colors.border_subtle
        };
        let stroke_width = if is_selected { 1.8 } else { 1.0 };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [7.0; 4],
            fill: ChordAssistantHudColors::draw2d(fill),
            stroke: ChordAssistantHudColors::draw2d(stroke),
            stroke_width,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                card_rect.origin.x + 8.0,
                card_rect.origin.y + 3.0,
                (card_rect.size.x - 16.0).max(20.0),
                3.0,
            ),
            fill: ChordAssistantHudColors::draw2d(role_color),
            stroke: ChordAssistantHudColors::draw2d(role_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let status_label = if is_auditioning {
            COPY_STATUS_AUDITIONING
        } else if is_selected {
            COPY_STATUS_SELECTED
        } else if idx == 0 {
            COPY_STATUS_TOP_PICK
        } else {
            COPY_STATUS_CANDIDATE
        };

        cmds.push(Draw2dCommand::text(
            Rect::new(card_rect.origin.x + 10.0, card_rect.origin.y + 10.0, 90.0, 14.0),
            card.roman_numeral.clone(),
            10.0,
            ChordAssistantHudColors::draw2d(role_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + card_rect.size.x - 68.0,
                card_rect.origin.y + 10.0,
                60.0,
                14.0,
            ),
            status_label,
            9.5,
            ChordAssistantHudColors::draw2d(if is_selected || is_auditioning {
                colors.accent_primary
            } else {
                colors.text_secondary
            }),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 10.0,
                card_rect.origin.y + 26.0,
                (card_rect.size.x - 76.0).max(60.0),
                22.0,
            ),
            card.symbol.clone(),
            15.0,
            ChordAssistantHudColors::draw2d(colors.text_primary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + card_rect.size.x - 60.0,
                card_rect.origin.y + 29.0,
                50.0,
                16.0,
            ),
            format_percent_int(card.confidence),
            12.0,
            ChordAssistantHudColors::draw2d(colors.score_color(card.overall_score())),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 10.0,
                card_rect.origin.y + 49.0,
                (card_rect.size.x - 20.0).max(60.0),
                14.0,
            ),
            format!(
                "{} · {} · {}",
                card.quality_label,
                harmonic_role_label(card.role),
                tension_level_label(card.tension)
            ),
            9.5,
            ChordAssistantHudColors::draw2d(tension_color),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 10.0,
                card_rect.origin.y + card_rect.size.y - 20.0,
                (card_rect.size.x - 20.0).max(60.0),
                14.0,
            ),
            format_chord_meta(card.common_tones, card.avg_semitone_step),
            9.0,
            ChordAssistantHudColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.len().saturating_sub(start_len)
}

fn push_voice_leading_panel_commands(
    state: &ChordAssistantHudState,
    rect: Rect,
    colors: &ChordAssistantHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ChordAssistantHudColors::draw2d(colors.panel_bg),
        stroke: ChordAssistantHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 200.0, 16.0),
        COPY_SECTION_VOICE_LEADING,
        12.0,
        ChordAssistantHudColors::draw2d(colors.text_primary),
    ));

    let Some(active) = state.selected_card() else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 34.0,
                (rect.size.x - 24.0).max(120.0),
                16.0,
            ),
            COPY_EMPTY_RECOMMENDATIONS,
            10.5,
            ChordAssistantHudColors::draw2d(colors.text_disabled),
        ));
        return cmds.len().saturating_sub(start_len);
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 160.0,
            rect.origin.y + 8.0,
            148.0,
            16.0,
        ),
        format!(
            "{} · {}",
            active.symbol,
            format_percent_int(active.overall_score())
        ),
        11.0,
        ChordAssistantHudColors::draw2d(colors.score_color(active.overall_score())),
    ));

    let top_y = rect.origin.y + 32.0;
    let avail_h = (rect.size.y - 42.0).max(40.0);
    let row_h = (avail_h / VOICE_LEADING_BAR_COUNT as f32).max(14.0);
    let label_w = 108.0;
    let value_w = 46.0;
    let track_x = rect.origin.x + 12.0 + label_w;
    let track_w = (rect.size.x - 24.0 - label_w - value_w).max(60.0);

    for (idx, bar) in active.voice_leading_bars.iter().enumerate() {
        let ratio = bar.normalized_score();
        let row_y = top_y + idx as f32 * row_h;
        let bar_h = (row_h * 0.48).clamp(6.0, 12.0);
        let bar_y = row_y + (row_h - bar_h) * 0.5;
        let bar_color = colors.score_color(ratio);

        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, row_y + 1.0, label_w - 8.0, row_h),
            voice_leading_metric_label(bar.metric),
            10.0,
            ChordAssistantHudColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, bar_y, track_w, bar_h),
            radii: [4.0; 4],
            fill: ChordAssistantHudColors::draw2d(colors.meter_track),
            stroke: ChordAssistantHudColors::draw2d(colors.divider),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        let fill_w = (track_w * ratio).max(0.0);
        if fill_w > 0.5 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(track_x, bar_y, fill_w, bar_h),
                radii: [4.0; 4],
                fill: ChordAssistantHudColors::draw2d(bar_color),
                stroke: ChordAssistantHudColors::draw2d(bar_color),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(track_x + track_w + 8.0, row_y + 1.0, value_w - 8.0, row_h),
            format_percent_int(ratio),
            10.0,
            ChordAssistantHudColors::draw2d(bar_color),
        ));
    }

    cmds.len().saturating_sub(start_len)
}

fn push_footer_commands(
    state: &ChordAssistantHudState,
    rect: Rect,
    colors: &ChordAssistantHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: ChordAssistantHudColors::draw2d(colors.panel_bg),
        stroke: ChordAssistantHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let preview = if state.progression_preview.is_empty() {
        String::from("—")
    } else {
        state.progression_preview.join(" → ")
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 9.0,
            (rect.size.x * 0.55).max(120.0),
            16.0,
        ),
        format!("{COPY_SECTION_PREVIEW}：{preview}"),
        10.0,
        ChordAssistantHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x * 0.55,
            rect.origin.y + 9.0,
            (rect.size.x * 0.45 - 12.0).max(100.0),
            16.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        ChordAssistantHudColors::draw2d(colors.text_secondary),
    ));
    cmds.len().saturating_sub(start_len)
}

#[must_use]
pub fn build_chord_assistant_hud_commands(
    state: &ChordAssistantHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(96);
    let _stats = ChordAssistantHudView::render_with_stats(
        &mut cmds,
        Rect::new(0.0, 0.0, viewport_size.x.max(320.0), viewport_size.y.max(260.0)),
        StudioThemeTokens::for_theme(theme_id),
        state,
    );
    cmds
}
