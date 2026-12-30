pub mod copy;

#[cfg(test)]
mod tests;

use std::f32::consts::TAU;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::lfo_curve_hud_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_AXIS_NEG, COPY_AXIS_POS, COPY_AXIS_UNIT_FULL,
    COPY_AXIS_UNIT_ZERO, COPY_AXIS_ZERO, COPY_BTN_DEPTH_DOWN, COPY_BTN_DEPTH_UP,
    COPY_BTN_POLARITY_TOGGLE, COPY_BTN_RESET, COPY_BTN_STAGE_CYCLE, COPY_BTN_SYNC_TOGGLE,
    COPY_BTN_THEME_NEXT, COPY_LABEL_CURVE, COPY_LABEL_DEPTH, COPY_LABEL_PHASE, COPY_LABEL_PLAYHEAD,
    COPY_LABEL_POLARITY, COPY_LABEL_RATE, COPY_LABEL_SYNC, COPY_LABEL_TOTAL_TIME,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_CONTROLS, COPY_SECTION_ENV,
    COPY_SECTION_LFO, COPY_STAGE_ATTACK, COPY_STAGE_DECAY, COPY_STAGE_RELEASE, COPY_STAGE_SUSTAIN,
    COPY_STATUS_FREE, COPY_STATUS_READY, COPY_STATUS_SYNCED, adsr_stage_label, format_curvature,
    format_depth_percent, format_duration_ms, format_phase_deg, format_rate_hz,
    format_sustain_percent, polarity_label, sync_mode_label, view_mode_label, waveform_label,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub const LFO_CURVE_HUD_MAX_PRIMITIVES: usize = 320;
pub const LFO_WAVE_SAMPLE_COUNT: usize = 48;
pub const ENV_SEGMENT_SAMPLE_COUNT: usize = 12;
pub const MIN_VIEWPORT_WIDTH: f32 = 320.0;
pub const MIN_VIEWPORT_HEIGHT: f32 = 260.0;
pub const DEPTH_STEP: f32 = 0.1;
pub const DEFAULT_LFO_RATE_HZ: f32 = 1.5;
pub const DEFAULT_ATTACK_MS: f32 = 80.0;
pub const DEFAULT_DECAY_MS: f32 = 220.0;
pub const DEFAULT_SUSTAIN_LEVEL: f32 = 0.65;
pub const DEFAULT_RELEASE_MS: f32 = 340.0;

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

pub const KEY_LFO_CURVE_HUD_ROOT: u64 = canvas_key("daw_lfo_curve_hud_root");
pub const KEY_LFO_CURVE_HUD_CANVAS: u64 = canvas_key("daw_lfo_curve_hud_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HudViewMode {
    #[default]
    Split,
    LfoOnly,
    EnvelopeOnly,
}

impl HudViewMode {
    pub const ALL: [Self; 3] = [Self::Split, Self::LfoOnly, Self::EnvelopeOnly];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoWaveform {
    #[default]
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

impl LfoWaveform {
    pub const ALL: [Self; 6] = [
        Self::Sine,
        Self::Triangle,
        Self::SawUp,
        Self::SawDown,
        Self::Square,
        Self::SampleAndHold,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Sine => 0,
            Self::Triangle => 1,
            Self::SawUp => 2,
            Self::SawDown => 3,
            Self::Square => 4,
            Self::SampleAndHold => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoPolarity {
    #[default]
    Bipolar,
    Unipolar,
}

impl LfoPolarity {
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Bipolar => Self::Unipolar,
            Self::Unipolar => Self::Bipolar,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoSyncMode {
    #[default]
    FreeHz,
    TempoSync,
}

impl LfoSyncMode {
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::FreeHz => Self::TempoSync,
            Self::TempoSync => Self::FreeHz,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AdsrStage {
    #[default]
    Attack,
    Decay,
    Sustain,
    Release,
    Idle,
}

impl AdsrStage {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Idle => Self::Attack,
            Self::Attack => Self::Decay,
            Self::Decay => Self::Sustain,
            Self::Sustain => Self::Release,
            Self::Release => Self::Idle,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdsrEnvelopeParams {
    pub attack_ms: f32,
    pub decay_ms: f32,
    pub sustain_level: f32,
    pub release_ms: f32,
    pub curvature: f32,
    pub active_stage: AdsrStage,
}

impl Default for AdsrEnvelopeParams {
    fn default() -> Self {
        Self {
            attack_ms: DEFAULT_ATTACK_MS,
            decay_ms: DEFAULT_DECAY_MS,
            sustain_level: DEFAULT_SUSTAIN_LEVEL,
            release_ms: DEFAULT_RELEASE_MS,
            curvature: 0.25,
            active_stage: AdsrStage::Attack,
        }
    }
}

impl AdsrEnvelopeParams {
    #[must_use]
    pub fn sanitized(self) -> Self {
        Self {
            attack_ms: clamp_finite(self.attack_ms, 1.0, 5_000.0, DEFAULT_ATTACK_MS),
            decay_ms: clamp_finite(self.decay_ms, 1.0, 5_000.0, DEFAULT_DECAY_MS),
            sustain_level: clamp_finite(self.sustain_level, 0.0, 1.0, DEFAULT_SUSTAIN_LEVEL),
            release_ms: clamp_finite(self.release_ms, 1.0, 8_000.0, DEFAULT_RELEASE_MS),
            curvature: clamp_finite(self.curvature, -1.0, 1.0, 0.0),
            active_stage: self.active_stage,
        }
    }

    #[must_use]
    pub fn total_duration_ms(self) -> f32 {
        let s = self.sanitized();
        let sustain_hold_ms = 240.0;
        s.attack_ms + s.decay_ms + sustain_hold_ms + s.release_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoCurveHudState {
    pub theme_id: DawThemeId,
    pub view_mode: HudViewMode,
    pub waveform: LfoWaveform,
    pub polarity: LfoPolarity,
    pub sync_mode: LfoSyncMode,
    pub rate_hz: f32,
    pub phase_offset: f32,
    pub depth: f32,
    pub playhead_phase: f32,
    pub envelope: AdsrEnvelopeParams,
    pub last_action_count: u64,
}

impl Default for LfoCurveHudState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            view_mode: HudViewMode::Split,
            waveform: LfoWaveform::Sine,
            polarity: LfoPolarity::Bipolar,
            sync_mode: LfoSyncMode::FreeHz,
            rate_hz: DEFAULT_LFO_RATE_HZ,
            phase_offset: 0.0,
            depth: 0.8,
            playhead_phase: 0.25,
            envelope: AdsrEnvelopeParams::default(),
            last_action_count: 0,
        }
    }
}

impl LfoCurveHudState {
    #[must_use]
    pub fn sanitized_rate_hz(&self) -> f32 {
        clamp_finite(self.rate_hz, 0.01, 40.0, DEFAULT_LFO_RATE_HZ)
    }

    #[must_use]
    pub fn sanitized_phase_offset(&self) -> f32 {
        if self.phase_offset.is_finite() {
            self.phase_offset.rem_euclid(1.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn sanitized_depth(&self) -> f32 {
        clamp_finite(self.depth, -1.0, 1.0, 0.0)
    }

    #[must_use]
    pub fn sanitized_playhead(&self) -> f32 {
        if self.playhead_phase.is_finite() {
            self.playhead_phase.rem_euclid(1.0)
        } else {
            0.0
        }
    }

    pub fn apply_action(&mut self, action: LfoCurveHudAction) {
        match action {
            LfoCurveHudAction::SetViewMode(mode) => self.view_mode = mode,
            LfoCurveHudAction::SelectWaveform(waveform) => self.waveform = waveform,
            LfoCurveHudAction::TogglePolarity => self.polarity = self.polarity.toggle(),
            LfoCurveHudAction::ToggleSyncMode => self.sync_mode = self.sync_mode.toggle(),
            LfoCurveHudAction::AdjustDepth(delta) => {
                let next = self.sanitized_depth() + clamp_finite(delta, -1.0, 1.0, 0.0);
                self.depth = next.clamp(-1.0, 1.0);
            }
            LfoCurveHudAction::SetPhaseOffset(offset) => {
                self.phase_offset = if offset.is_finite() {
                    offset.rem_euclid(1.0)
                } else {
                    0.0
                };
            }
            LfoCurveHudAction::CycleAdsrStage => {
                self.envelope.active_stage = self.envelope.active_stage.next();
            }
            LfoCurveHudAction::CycleTheme => self.theme_id = self.theme_id.next(),
            LfoCurveHudAction::Reset => {
                let theme = self.theme_id;
                *self = Self::default();
                self.theme_id = theme;
            }
        }
        self.last_action_count = self.last_action_count.saturating_add(1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoCurveHudHitTarget {
    ViewMode(HudViewMode),
    Waveform(LfoWaveform),
    PolarityToggle,
    SyncToggle,
    StageCycle,
    DepthDown,
    DepthUp,
    ThemeNext,
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfoCurveHudAction {
    SetViewMode(HudViewMode),
    SelectWaveform(LfoWaveform),
    TogglePolarity,
    ToggleSyncMode,
    AdjustDepth(f32),
    SetPhaseOffset(f32),
    CycleAdsrStage,
    CycleTheme,
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoCurveHudColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub wave_stroke: Rgba8,
    pub env_stroke: Rgba8,
    pub env_node: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_digits: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub playhead: Rgba8,
}

impl LfoCurveHudColors {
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
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            wave_stroke: tokens.waveform.peak_stroke,
            env_stroke: tokens.waveform.envelope_line,
            env_node: tokens.waveform.envelope_node,
            lcd_bg: tokens.lcd.background,
            lcd_digits: tokens.lcd.primary_digits,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            playhead: tokens.timeline.playhead,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoCurveHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub mode_btn_rects: [Rect; 3],
    pub lfo_card_rect: Option<Rect>,
    pub lfo_plot_rect: Option<Rect>,
    pub waveform_btn_rects: [Rect; 6],
    pub env_card_rect: Option<Rect>,
    pub env_plot_rect: Option<Rect>,
    pub controls_rect: Rect,
    pub polarity_btn_rect: Rect,
    pub sync_btn_rect: Rect,
    pub stage_btn_rect: Rect,
    pub depth_down_btn_rect: Rect,
    pub depth_up_btn_rect: Rect,
    pub theme_btn_rect: Rect,
    pub reset_btn_rect: Rect,
}

impl LfoCurveHudLayout {
    #[must_use]
    pub fn compute(rect: Rect, view_mode: HudViewMode) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(296.0);

        let header_h = 56.0;
        let controls_h = 64.0;
        let header_rect = Rect::new(inner_x, rect.origin.y + pad, inner_w, header_h);

        let mode_btn_w = 68.0;
        let mode_btn_h = 24.0;
        let mode_gap = 6.0;
        let mode_total_w = mode_btn_w * 3.0 + mode_gap * 2.0;
        let mode_start_x = (header_rect.origin.x + header_rect.size.x - mode_total_w - 10.0)
            .max(header_rect.origin.x + 12.0);
        let mode_y = header_rect.origin.y + 16.0;
        let mode_btn_rects = [
            Rect::new(mode_start_x, mode_y, mode_btn_w, mode_btn_h),
            Rect::new(
                mode_start_x + mode_btn_w + mode_gap,
                mode_y,
                mode_btn_w,
                mode_btn_h,
            ),
            Rect::new(
                mode_start_x + (mode_btn_w + mode_gap) * 2.0,
                mode_y,
                mode_btn_w,
                mode_btn_h,
            ),
        ];

        let body_y = header_rect.origin.y + header_h + gap;
        let body_h = (rect.size.y - pad * 2.0 - gap * 2.0 - header_h - controls_h).max(160.0);

        let (lfo_card_rect, env_card_rect) = match view_mode {
            HudViewMode::Split => {
                let half_h = ((body_h - gap) * 0.5).max(110.0);
                (
                    Some(Rect::new(inner_x, body_y, inner_w, half_h)),
                    Some(Rect::new(inner_x, body_y + half_h + gap, inner_w, half_h)),
                )
            }
            HudViewMode::LfoOnly => (Some(Rect::new(inner_x, body_y, inner_w, body_h)), None),
            HudViewMode::EnvelopeOnly => (None, Some(Rect::new(inner_x, body_y, inner_w, body_h))),
        };

        let mut waveform_btn_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
        let lfo_plot_rect = if let Some(card) = lfo_card_rect {
            let wf_gap = 6.0;
            let wf_y = card.origin.y + 28.0;
            let wf_h = 22.0;
            let wf_w = ((card.size.x - 24.0 - wf_gap * 5.0) / 6.0).max(38.0);
            for (idx, slot) in waveform_btn_rects.iter_mut().enumerate() {
                *slot = Rect::new(
                    card.origin.x + 12.0 + (wf_w + wf_gap) * idx as f32,
                    wf_y,
                    wf_w,
                    wf_h,
                );
            }
            let plot_y = wf_y + wf_h + 8.0;
            let plot_h = (card.size.y - (plot_y - card.origin.y) - 24.0).max(40.0);
            Some(Rect::new(
                card.origin.x + 48.0,
                plot_y,
                (card.size.x - 62.0).max(120.0),
                plot_h,
            ))
        } else {
            None
        };

        let env_plot_rect = env_card_rect.map(|card| {
            let plot_y = card.origin.y + 32.0;
            let plot_h = (card.size.y - 58.0).max(40.0);
            Rect::new(
                card.origin.x + 48.0,
                plot_y,
                (card.size.x - 62.0).max(120.0),
                plot_h,
            )
        });

        let controls_y = match (lfo_card_rect, env_card_rect) {
            (_, Some(env)) => env.origin.y + env.size.y + gap,
            (Some(lfo), None) => lfo.origin.y + lfo.size.y + gap,
            (None, None) => body_y + gap,
        };
        let controls_rect = Rect::new(inner_x, controls_y, inner_w, controls_h);

        let btn_gap = 6.0;
        let btn_pad_x = 10.0;
        let btn_w = ((controls_rect.size.x - btn_pad_x * 2.0 - btn_gap * 6.0) / 7.0).max(36.0);
        let btn_h = 28.0;
        let btn_y = controls_rect.origin.y + 26.0;
        let bx = controls_rect.origin.x + btn_pad_x;

        let polarity_btn_rect = Rect::new(bx, btn_y, btn_w, btn_h);
        let sync_btn_rect = Rect::new(bx + (btn_w + btn_gap), btn_y, btn_w, btn_h);
        let stage_btn_rect = Rect::new(bx + (btn_w + btn_gap) * 2.0, btn_y, btn_w, btn_h);
        let depth_down_btn_rect = Rect::new(bx + (btn_w + btn_gap) * 3.0, btn_y, btn_w, btn_h);
        let depth_up_btn_rect = Rect::new(bx + (btn_w + btn_gap) * 4.0, btn_y, btn_w, btn_h);
        let theme_btn_rect = Rect::new(bx + (btn_w + btn_gap) * 5.0, btn_y, btn_w, btn_h);
        let reset_btn_rect = Rect::new(bx + (btn_w + btn_gap) * 6.0, btn_y, btn_w, btn_h);

        Self {
            root_rect: rect,
            header_rect,
            mode_btn_rects,
            lfo_card_rect,
            lfo_plot_rect,
            waveform_btn_rects,
            env_card_rect,
            env_plot_rect,
            controls_rect,
            polarity_btn_rect,
            sync_btn_rect,
            stage_btn_rect,
            depth_down_btn_rect,
            depth_up_btn_rect,
            theme_btn_rect,
            reset_btn_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LfoCurveHudRenderStats {
    pub header_primitives: usize,
    pub lfo_primitives: usize,
    pub envelope_primitives: usize,
    pub controls_primitives: usize,
    pub total_primitives: usize,
}

pub struct LfoCurveHudView;

impl LfoCurveHudView {
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &LfoCurveHudState,
    ) -> LfoCurveHudRenderStats {
        let start = cmds.len();
        let colors = LfoCurveHudColors::from_tokens(theme);
        let layout = LfoCurveHudLayout::compute(rect, state.view_mode);

        cmds.push(Draw2dCommand::Rect {
            rect: layout.root_rect,
            color: LfoCurveHudColors::draw2d(colors.canvas_bg),
            opacity: 1.0,
        });

        let header_start = cmds.len();
        render_header(cmds, &layout, &colors, state);
        let header_primitives = cmds.len().saturating_sub(header_start);

        let lfo_start = cmds.len();
        if let (Some(card), Some(plot)) = (layout.lfo_card_rect, layout.lfo_plot_rect) {
            render_lfo_card(cmds, card, plot, &layout.waveform_btn_rects, &colors, state);
        }
        let lfo_primitives = cmds.len().saturating_sub(lfo_start);

        let env_start = cmds.len();
        if let (Some(card), Some(plot)) = (layout.env_card_rect, layout.env_plot_rect) {
            render_env_card(cmds, card, plot, &colors, state);
        }
        let envelope_primitives = cmds.len().saturating_sub(env_start);

        let controls_start = cmds.len();
        render_controls(cmds, &layout, &colors, state);
        let controls_primitives = cmds.len().saturating_sub(controls_start);

        let total_primitives = cmds.len().saturating_sub(start);
        LfoCurveHudRenderStats {
            header_primitives,
            lfo_primitives,
            envelope_primitives,
            controls_primitives,
            total_primitives,
        }
    }
}

fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[must_use]
pub fn normalize_viewport(viewport_size: Vec2) -> Rect {
    let width = if viewport_size.x.is_finite() {
        viewport_size.x.max(MIN_VIEWPORT_WIDTH)
    } else {
        640.0
    };
    let height = if viewport_size.y.is_finite() {
        viewport_size.y.max(MIN_VIEWPORT_HEIGHT)
    } else {
        480.0
    };
    Rect::new(0.0, 0.0, width, height)
}

#[must_use]
pub fn rect_contains(rect: Rect, point: Vec2) -> bool {
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_lfo_curve_hud(
    state: &LfoCurveHudState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<LfoCurveHudHitTarget> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    let rect = normalize_viewport(viewport_size);
    let layout = LfoCurveHudLayout::compute(rect, state.view_mode);

    for (idx, mode) in HudViewMode::ALL.into_iter().enumerate() {
        if rect_contains(layout.mode_btn_rects[idx], point) {
            return Some(LfoCurveHudHitTarget::ViewMode(mode));
        }
    }

    if layout.lfo_card_rect.is_some() {
        for (idx, waveform) in LfoWaveform::ALL.into_iter().enumerate() {
            if rect_contains(layout.waveform_btn_rects[idx], point) {
                return Some(LfoCurveHudHitTarget::Waveform(waveform));
            }
        }
    }

    if rect_contains(layout.polarity_btn_rect, point) {
        return Some(LfoCurveHudHitTarget::PolarityToggle);
    }
    if rect_contains(layout.sync_btn_rect, point) {
        return Some(LfoCurveHudHitTarget::SyncToggle);
    }
    if rect_contains(layout.stage_btn_rect, point) {
        return Some(LfoCurveHudHitTarget::StageCycle);
    }
    if rect_contains(layout.depth_down_btn_rect, point) {
        return Some(LfoCurveHudHitTarget::DepthDown);
    }
    if rect_contains(layout.depth_up_btn_rect, point) {
        return Some(LfoCurveHudHitTarget::DepthUp);
    }
    if rect_contains(layout.theme_btn_rect, point) {
        return Some(LfoCurveHudHitTarget::ThemeNext);
    }
    if rect_contains(layout.reset_btn_rect, point) {
        return Some(LfoCurveHudHitTarget::Reset);
    }

    None
}

pub fn apply_lfo_curve_hud_pointer(
    state: &mut LfoCurveHudState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<LfoCurveHudHitTarget> {
    let target = hit_test_lfo_curve_hud(state, viewport_size, point)?;
    let action = match target {
        LfoCurveHudHitTarget::ViewMode(mode) => LfoCurveHudAction::SetViewMode(mode),
        LfoCurveHudHitTarget::Waveform(wf) => LfoCurveHudAction::SelectWaveform(wf),
        LfoCurveHudHitTarget::PolarityToggle => LfoCurveHudAction::TogglePolarity,
        LfoCurveHudHitTarget::SyncToggle => LfoCurveHudAction::ToggleSyncMode,
        LfoCurveHudHitTarget::StageCycle => LfoCurveHudAction::CycleAdsrStage,
        LfoCurveHudHitTarget::DepthDown => LfoCurveHudAction::AdjustDepth(-DEPTH_STEP),
        LfoCurveHudHitTarget::DepthUp => LfoCurveHudAction::AdjustDepth(DEPTH_STEP),
        LfoCurveHudHitTarget::ThemeNext => LfoCurveHudAction::CycleTheme,
        LfoCurveHudHitTarget::Reset => LfoCurveHudAction::Reset,
    };
    state.apply_action(action);
    Some(target)
}

#[must_use]
pub fn sample_lfo_normalized(
    waveform: LfoWaveform,
    phase: f32,
    polarity: LfoPolarity,
    depth: f32,
) -> f32 {
    let p = if phase.is_finite() {
        phase.rem_euclid(1.0)
    } else {
        0.0
    };
    let d = clamp_finite(depth, -1.0, 1.0, 1.0);
    let raw_bipolar = match waveform {
        LfoWaveform::Sine => (p * TAU).sin(),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::SawUp => p * 2.0 - 1.0,
        LfoWaveform::SawDown => 1.0 - p * 2.0,
        LfoWaveform::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::SampleAndHold => {
            let step = (p * 8.0).floor() as u32;
            let hashed = step.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
            let frac = (hashed & 0xffff) as f32 / 65_535.0;
            frac * 2.0 - 1.0
        }
    };
    let scaled = (raw_bipolar * d).clamp(-1.0, 1.0);
    match polarity {
        LfoPolarity::Bipolar => scaled,
        LfoPolarity::Unipolar => (scaled * 0.5 + 0.5).clamp(0.0, 1.0),
    }
}

#[must_use]
pub fn sample_lfo_curve_points(
    state: &LfoCurveHudState,
    plot_rect: Rect,
    sample_count: usize,
) -> Vec<Vec2> {
    let count = sample_count.max(2);
    let offset = state.sanitized_phase_offset();
    let depth = state.sanitized_depth();
    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / (count - 1) as f32;
        let v = sample_lfo_normalized(state.waveform, t + offset, state.polarity, depth);
        let y_norm = match state.polarity {
            LfoPolarity::Bipolar => 0.5 - v * 0.45,
            LfoPolarity::Unipolar => 0.95 - v * 0.9,
        };
        points.push(Vec2::new(
            plot_rect.origin.x + t * plot_rect.size.x,
            plot_rect.origin.y + y_norm.clamp(0.04, 0.96) * plot_rect.size.y,
        ));
    }
    points
}

fn shape_curve(t: f32, curvature: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    let c = clamp_finite(curvature, -1.0, 1.0, 0.0);
    let exp = (1.0 + c.abs() * 2.0).max(0.25);
    if c >= 0.0 {
        u.powf(exp)
    } else {
        1.0 - (1.0 - u).powf(exp)
    }
}

#[must_use]
pub fn sample_envelope_curve_points(
    params: AdsrEnvelopeParams,
    plot_rect: Rect,
) -> (Vec<Vec2>, [Vec2; 5]) {
    let s = params.sanitized();
    let sustain_hold_ms = 240.0;
    let total = (s.attack_ms + s.decay_ms + sustain_hold_ms + s.release_ms).max(1.0);

    let x0 = plot_rect.origin.x;
    let x1 = x0 + (s.attack_ms / total) * plot_rect.size.x;
    let x2 = x1 + (s.decay_ms / total) * plot_rect.size.x;
    let x3 = x2 + (sustain_hold_ms / total) * plot_rect.size.x;
    let x4 = plot_rect.origin.x + plot_rect.size.x;

    let y_base = plot_rect.origin.y + plot_rect.size.y * 0.94;
    let y_peak = plot_rect.origin.y + plot_rect.size.y * 0.08;
    let y_span = y_base - y_peak;
    let y_sus = y_base - s.sustain_level * y_span;

    let anchors = [
        Vec2::new(x0, y_base),
        Vec2::new(x1, y_peak),
        Vec2::new(x2, y_sus),
        Vec2::new(x3, y_sus),
        Vec2::new(x4, y_base),
    ];

    let mut pts = Vec::with_capacity(ENV_SEGMENT_SAMPLE_COUNT * 3 + 2);
    for i in 0..=ENV_SEGMENT_SAMPLE_COUNT {
        let t = i as f32 / ENV_SEGMENT_SAMPLE_COUNT as f32;
        let shaped = shape_curve(t, -s.curvature);
        pts.push(Vec2::new(x0 + (x1 - x0) * t, y_base - shaped * y_span));
    }
    for i in 1..=ENV_SEGMENT_SAMPLE_COUNT {
        let t = i as f32 / ENV_SEGMENT_SAMPLE_COUNT as f32;
        let shaped = shape_curve(t, s.curvature);
        pts.push(Vec2::new(
            x1 + (x2 - x1) * t,
            y_peak + shaped * (y_sus - y_peak),
        ));
    }
    pts.push(Vec2::new(x3, y_sus));
    for i in 1..=ENV_SEGMENT_SAMPLE_COUNT {
        let t = i as f32 / ENV_SEGMENT_SAMPLE_COUNT as f32;
        let shaped = shape_curve(t, s.curvature);
        pts.push(Vec2::new(
            x3 + (x4 - x3) * t,
            y_sus + shaped * (y_base - y_sus),
        ));
    }

    (pts, anchors)
}

fn render_header(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &LfoCurveHudLayout,
    colors: &LfoCurveHudColors,
    state: &LfoCurveHudState,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: LfoCurveHudColors::draw2d(colors.panel_bg),
        stroke: LfoCurveHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 8.0,
            (layout.header_rect.size.x - 240.0).max(120.0),
            20.0,
        ),
        COPY_PANEL_TITLE,
        14.0,
        LfoCurveHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 30.0,
            (layout.header_rect.size.x - 240.0).max(120.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.5,
        LfoCurveHudColors::draw2d(colors.text_secondary),
    ));

    for (idx, mode) in HudViewMode::ALL.into_iter().enumerate() {
        let active = state.view_mode == mode;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        let text_color = if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        let btn = layout.mode_btn_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [5.0; 4],
            fill: LfoCurveHudColors::draw2d(fill),
            stroke: LfoCurveHudColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 6.0,
                btn.origin.y + 5.0,
                btn.size.x - 12.0,
                14.0,
            ),
            view_mode_label(mode),
            10.5,
            LfoCurveHudColors::draw2d(text_color),
        ));
    }
}

fn render_lfo_card(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    plot: Rect,
    waveform_btns: &[Rect; 6],
    colors: &LfoCurveHudColors,
    state: &LfoCurveHudState,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: LfoCurveHudColors::draw2d(colors.panel_bg),
        stroke: LfoCurveHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, card.origin.y + 7.0, 160.0, 16.0),
        COPY_SECTION_LFO,
        11.5,
        LfoCurveHudColors::draw2d(colors.text_primary),
    ));

    let summary = format!(
        "{} {} · {} {} · {} {}",
        COPY_LABEL_RATE,
        format_rate_hz(state.sanitized_rate_hz()),
        COPY_LABEL_PHASE,
        format_phase_deg(state.sanitized_phase_offset()),
        COPY_LABEL_DEPTH,
        format_depth_percent(state.sanitized_depth()),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (card.origin.x + card.size.x - 320.0).max(card.origin.x + 140.0),
            card.origin.y + 7.0,
            308.0,
            16.0,
        ),
        summary,
        10.0,
        LfoCurveHudColors::draw2d(colors.lcd_digits),
    ));

    for (idx, wf) in LfoWaveform::ALL.into_iter().enumerate() {
        let active = state.waveform == wf;
        let btn = waveform_btns[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [4.0; 4],
            fill: LfoCurveHudColors::draw2d(if active {
                colors.accent_soft
            } else {
                colors.card_bg
            }),
            stroke: LfoCurveHudColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 4.0,
                btn.origin.y + 4.0,
                btn.size.x - 8.0,
                14.0,
            ),
            waveform_label(wf),
            10.0,
            LfoCurveHudColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: LfoCurveHudColors::draw2d(colors.lcd_bg),
        stroke: LfoCurveHudColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 0..=4 {
        let frac = step as f32 / 4.0;
        let x = plot.origin.x + frac * plot.size.x;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: LfoCurveHudColors::draw2d(colors.divider),
            width: 1.0,
            opacity: 0.45,
        });
    }

    let mid_y = plot.origin.y + plot.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, mid_y),
        end: Vec2::new(plot.origin.x + plot.size.x, mid_y),
        color: LfoCurveHudColors::draw2d(colors.divider),
        width: 1.2,
        opacity: 0.85,
    });

    let (top_label, mid_label, bot_label) = match state.polarity {
        LfoPolarity::Bipolar => (COPY_AXIS_POS, COPY_AXIS_ZERO, COPY_AXIS_NEG),
        LfoPolarity::Unipolar => (
            COPY_AXIS_UNIT_FULL,
            COPY_LABEL_PLAYHEAD,
            COPY_AXIS_UNIT_ZERO,
        ),
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 8.0, plot.origin.y, 36.0, 12.0),
        top_label,
        9.0,
        LfoCurveHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 8.0, mid_y - 6.0, 36.0, 12.0),
        mid_label,
        9.0,
        LfoCurveHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 8.0,
            plot.origin.y + plot.size.y - 12.0,
            36.0,
            12.0,
        ),
        bot_label,
        9.0,
        LfoCurveHudColors::draw2d(colors.text_secondary),
    ));

    let pts = sample_lfo_curve_points(state, plot, LFO_WAVE_SAMPLE_COUNT);
    cmds.push(Draw2dCommand::Polyline {
        points: pts,
        color: LfoCurveHudColors::draw2d(colors.wave_stroke),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    let ph = state.sanitized_playhead();
    let ph_x = plot.origin.x + ph * plot.size.x;
    let ph_val = sample_lfo_normalized(
        state.waveform,
        ph + state.sanitized_phase_offset(),
        state.polarity,
        state.sanitized_depth(),
    );
    let ph_y_norm = match state.polarity {
        LfoPolarity::Bipolar => 0.5 - ph_val * 0.45,
        LfoPolarity::Unipolar => 0.95 - ph_val * 0.9,
    };
    let ph_y = plot.origin.y + ph_y_norm.clamp(0.04, 0.96) * plot.size.y;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(ph_x, plot.origin.y),
        end: Vec2::new(ph_x, plot.origin.y + plot.size.y),
        color: LfoCurveHudColors::draw2d(colors.playhead),
        width: 1.4,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(ph_x, ph_y),
        radius: 5.0,
        fill: LfoCurveHudColors::draw2d(colors.playhead),
        stroke: LfoCurveHudColors::draw2d(colors.lcd_bg),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let footer_text = format!(
        "{}：{}  ·  {}：{}  ·  {}：{}",
        COPY_LABEL_POLARITY,
        polarity_label(state.polarity),
        COPY_LABEL_SYNC,
        sync_mode_label(state.sync_mode),
        COPY_LABEL_PLAYHEAD,
        format_phase_deg(ph),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x,
            plot.origin.y + plot.size.y + 4.0,
            plot.size.x,
            14.0,
        ),
        footer_text,
        9.5,
        LfoCurveHudColors::draw2d(colors.text_secondary),
    ));
}

fn render_env_card(
    cmds: &mut Vec<Draw2dCommand>,
    card: Rect,
    plot: Rect,
    colors: &LfoCurveHudColors,
    state: &LfoCurveHudState,
) {
    let env = state.envelope.sanitized();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: LfoCurveHudColors::draw2d(colors.panel_bg),
        stroke: LfoCurveHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, card.origin.y + 7.0, 160.0, 16.0),
        COPY_SECTION_ENV,
        11.5,
        LfoCurveHudColors::draw2d(colors.text_primary),
    ));

    let env_summary = format!(
        "{} {} · {} {} · {}",
        COPY_LABEL_TOTAL_TIME,
        format_duration_ms(env.total_duration_ms()),
        COPY_LABEL_CURVE,
        format_curvature(env.curvature),
        adsr_stage_label(env.active_stage),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (card.origin.x + card.size.x - 320.0).max(card.origin.x + 140.0),
            card.origin.y + 7.0,
            308.0,
            16.0,
        ),
        env_summary,
        10.0,
        LfoCurveHudColors::draw2d(colors.status_success),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: LfoCurveHudColors::draw2d(colors.lcd_bg),
        stroke: LfoCurveHudColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 8.0, plot.origin.y, 36.0, 12.0),
        COPY_AXIS_UNIT_FULL,
        9.0,
        LfoCurveHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 8.0,
            plot.origin.y + plot.size.y - 12.0,
            36.0,
            12.0,
        ),
        COPY_AXIS_UNIT_ZERO,
        9.0,
        LfoCurveHudColors::draw2d(colors.text_secondary),
    ));

    let (pts, anchors) = sample_envelope_curve_points(env, plot);
    cmds.push(Draw2dCommand::Polyline {
        points: pts,
        color: LfoCurveHudColors::draw2d(colors.env_stroke),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    let active_anchor_idx = match env.active_stage {
        AdsrStage::Idle => 0,
        AdsrStage::Attack => 1,
        AdsrStage::Decay => 2,
        AdsrStage::Sustain => 3,
        AdsrStage::Release => 4,
    };
    for (idx, center) in anchors.into_iter().enumerate() {
        let active = idx == active_anchor_idx;
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: if active { 5.5 } else { 3.8 },
            fill: LfoCurveHudColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.env_node
            }),
            stroke: LfoCurveHudColors::draw2d(colors.lcd_bg),
            stroke_width: 1.1,
            opacity: 1.0,
        });
    }

    let stage_row = format!(
        "{} {} · {} {} · {} {} · {} {}",
        COPY_STAGE_ATTACK,
        format_duration_ms(env.attack_ms),
        COPY_STAGE_DECAY,
        format_duration_ms(env.decay_ms),
        COPY_STAGE_SUSTAIN,
        format_sustain_percent(env.sustain_level),
        COPY_STAGE_RELEASE,
        format_duration_ms(env.release_ms),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x,
            plot.origin.y + plot.size.y + 4.0,
            plot.size.x,
            14.0,
        ),
        stage_row,
        9.5,
        LfoCurveHudColors::draw2d(colors.text_secondary),
    ));
}

fn render_controls(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &LfoCurveHudLayout,
    colors: &LfoCurveHudColors,
    state: &LfoCurveHudState,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.controls_rect,
        radii: [8.0; 4],
        fill: LfoCurveHudColors::draw2d(colors.panel_bg),
        stroke: LfoCurveHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let status_text = if state.last_action_count == 0 {
        COPY_STATUS_READY
    } else if state.sync_mode == LfoSyncMode::TempoSync {
        COPY_STATUS_SYNCED
    } else {
        COPY_STATUS_FREE
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.controls_rect.origin.x + 12.0,
            layout.controls_rect.origin.y + 6.0,
            120.0,
            14.0,
        ),
        COPY_SECTION_CONTROLS,
        10.5,
        LfoCurveHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.controls_rect.origin.x + 124.0,
            layout.controls_rect.origin.y + 6.0,
            (layout.controls_rect.size.x - 136.0).max(120.0),
            14.0,
        ),
        status_text,
        9.5,
        LfoCurveHudColors::draw2d(colors.status_warning),
    ));

    let buttons = [
        (
            layout.polarity_btn_rect,
            COPY_BTN_POLARITY_TOGGLE,
            state.polarity == LfoPolarity::Unipolar,
        ),
        (
            layout.sync_btn_rect,
            COPY_BTN_SYNC_TOGGLE,
            state.sync_mode == LfoSyncMode::TempoSync,
        ),
        (layout.stage_btn_rect, COPY_BTN_STAGE_CYCLE, false),
        (layout.depth_down_btn_rect, COPY_BTN_DEPTH_DOWN, false),
        (layout.depth_up_btn_rect, COPY_BTN_DEPTH_UP, false),
        (layout.theme_btn_rect, COPY_BTN_THEME_NEXT, false),
        (layout.reset_btn_rect, COPY_BTN_RESET, false),
    ];

    for (btn_rect, label, highlighted) in buttons {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn_rect,
            radii: [5.0; 4],
            fill: LfoCurveHudColors::draw2d(if highlighted {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: LfoCurveHudColors::draw2d(if highlighted {
                colors.accent_primary
            } else {
                colors.border_strong
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn_rect.origin.x + 4.0,
                btn_rect.origin.y + 7.0,
                (btn_rect.size.x - 8.0).max(20.0),
                14.0,
            ),
            label,
            10.0,
            LfoCurveHudColors::draw2d(if highlighted {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }
}

#[must_use]
pub fn build_lfo_curve_hud_commands(
    state: &LfoCurveHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = normalize_viewport(viewport_size);
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(128);
    let _ = LfoCurveHudView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_lfo_curve_hud_view(
    state: &LfoCurveHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = normalize_viewport(viewport_size);
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = LfoCurveHudColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(128);
    let stats = LfoCurveHudView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_LFO_CURVE_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_LFO_CURVE_HUD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_LFO_CURVE_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_LFO_CURVE_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
