pub mod copy;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub const PITCH_PREVIEW_HUD_MAX_PRIMITIVES: usize = 950;
pub const MIN_SEMITONE_SHIFT: f32 = -24.0;
pub const MAX_SEMITONE_SHIFT: f32 = 24.0;
pub const MIN_CENTS_FINE: f32 = -100.0;
pub const MAX_CENTS_FINE: f32 = 100.0;
pub const MIN_FORMANT_SHIFT: f32 = -12.0;
pub const MAX_FORMANT_SHIFT: f32 = 12.0;
pub const DEFAULT_LATENCY_BUDGET_MS: f32 = 16.0;
pub const MAX_LATENCY_BUDGET_MS: f32 = 128.0;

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

pub const KEY_PITCH_PREVIEW_HUD_ROOT: u64 = canvas_key("daw_pitch_preview_hud_root");
pub const KEY_PITCH_PREVIEW_HUD_CANVAS: u64 = canvas_key("daw_pitch_preview_hud_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuditionSlot {
    OriginalA,
    #[default]
    ProcessedB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BudgetStatus {
    #[default]
    Healthy,
    Elevated,
    OverBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchPreviewHudColors {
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
    pub meter_track: Rgba8,
    pub meter_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub focus_ring: Rgba8,
}

impl PitchPreviewHudColors {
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
            meter_track: tokens.acoustic_meter.track_bg,
            meter_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            focus_ring: tokens.border.focus_ring,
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

#[derive(Debug, Clone, PartialEq)]
pub struct PitchPreviewHudState {
    pub theme_id: DawThemeId,
    pub semitone_shift: f32,
    pub fine_cents: f32,
    pub formant_compensation: bool,
    pub formant_shift_semitones: f32,
    pub audition_slot: AuditionSlot,
    pub cpu_load_ratio: f32,
    pub latency_ms: f32,
    pub latency_budget_ms: f32,
    pub transient_protection: bool,
    pub bypass: bool,
}

impl Default for PitchPreviewHudState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            semitone_shift: 0.0,
            fine_cents: 0.0,
            formant_compensation: true,
            formant_shift_semitones: 0.0,
            audition_slot: AuditionSlot::ProcessedB,
            cpu_load_ratio: 0.28,
            latency_ms: 5.4,
            latency_budget_ms: DEFAULT_LATENCY_BUDGET_MS,
            transient_protection: true,
            bypass: false,
        }
    }
}

fn sanitize_clamped(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

impl PitchPreviewHudState {
    #[must_use]
    pub fn sanitized_semitones(&self) -> f32 {
        sanitize_clamped(self.semitone_shift, MIN_SEMITONE_SHIFT, MAX_SEMITONE_SHIFT, 0.0)
    }

    #[must_use]
    pub fn sanitized_cents(&self) -> f32 {
        sanitize_clamped(self.fine_cents, MIN_CENTS_FINE, MAX_CENTS_FINE, 0.0)
    }

    #[must_use]
    pub fn sanitized_formant_shift(&self) -> f32 {
        sanitize_clamped(
            self.formant_shift_semitones,
            MIN_FORMANT_SHIFT,
            MAX_FORMANT_SHIFT,
            0.0,
        )
    }

    #[must_use]
    pub fn sanitized_cpu_ratio(&self) -> f32 {
        sanitize_clamped(self.cpu_load_ratio, 0.0, 1.0, 0.0)
    }

    #[must_use]
    pub fn sanitized_latency_ms(&self) -> f32 {
        sanitize_clamped(self.latency_ms, 0.0, MAX_LATENCY_BUDGET_MS * 2.0, 0.0)
    }

    #[must_use]
    pub fn sanitized_latency_budget_ms(&self) -> f32 {
        sanitize_clamped(
            self.latency_budget_ms,
            1.0,
            MAX_LATENCY_BUDGET_MS,
            DEFAULT_LATENCY_BUDGET_MS,
        )
    }

    #[must_use]
    pub fn latency_ratio(&self) -> f32 {
        let budget = self.sanitized_latency_budget_ms();
        (self.sanitized_latency_ms() / budget).clamp(0.0, 1.5)
    }

    #[must_use]
    pub fn budget_status(&self) -> BudgetStatus {
        let cpu = self.sanitized_cpu_ratio();
        let lat = self.latency_ratio();
        if cpu >= 0.90 || lat > 1.0 {
            BudgetStatus::OverBudget
        } else if cpu >= 0.70 || lat >= 0.75 {
            BudgetStatus::Elevated
        } else {
            BudgetStatus::Healthy
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PitchPreviewHudAction {
    SetSemitoneShift(f32),
    SetFineCents(f32),
    SetFormantCompensation(bool),
    SetFormantShift(f32),
    SelectAuditionSlot(AuditionSlot),
    ToggleAuditionSlot,
    SetCpuLoadRatio(f32),
    SetLatency { latency_ms: f32, budget_ms: f32 },
    SetTransientProtection(bool),
    SetBypass(bool),
    ResetPitch,
}

pub fn apply_pitch_preview_hud_action(
    state: &mut PitchPreviewHudState,
    action: PitchPreviewHudAction,
) {
    match action {
        PitchPreviewHudAction::SetSemitoneShift(value) => {
            state.semitone_shift =
                sanitize_clamped(value, MIN_SEMITONE_SHIFT, MAX_SEMITONE_SHIFT, 0.0);
        }
        PitchPreviewHudAction::SetFineCents(value) => {
            state.fine_cents = sanitize_clamped(value, MIN_CENTS_FINE, MAX_CENTS_FINE, 0.0);
        }
        PitchPreviewHudAction::SetFormantCompensation(enabled) => {
            state.formant_compensation = enabled;
        }
        PitchPreviewHudAction::SetFormantShift(value) => {
            state.formant_shift_semitones =
                sanitize_clamped(value, MIN_FORMANT_SHIFT, MAX_FORMANT_SHIFT, 0.0);
        }
        PitchPreviewHudAction::SelectAuditionSlot(slot) => {
            state.audition_slot = slot;
        }
        PitchPreviewHudAction::ToggleAuditionSlot => {
            state.audition_slot = match state.audition_slot {
                AuditionSlot::OriginalA => AuditionSlot::ProcessedB,
                AuditionSlot::ProcessedB => AuditionSlot::OriginalA,
            };
        }
        PitchPreviewHudAction::SetCpuLoadRatio(ratio) => {
            state.cpu_load_ratio = sanitize_clamped(ratio, 0.0, 1.0, 0.0);
        }
        PitchPreviewHudAction::SetLatency {
            latency_ms,
            budget_ms,
        } => {
            state.latency_ms = sanitize_clamped(latency_ms, 0.0, MAX_LATENCY_BUDGET_MS * 2.0, 0.0);
            state.latency_budget_ms = sanitize_clamped(
                budget_ms,
                1.0,
                MAX_LATENCY_BUDGET_MS,
                DEFAULT_LATENCY_BUDGET_MS,
            );
        }
        PitchPreviewHudAction::SetTransientProtection(enabled) => {
            state.transient_protection = enabled;
        }
        PitchPreviewHudAction::SetBypass(bypass) => {
            state.bypass = bypass;
        }
        PitchPreviewHudAction::ResetPitch => {
            state.semitone_shift = 0.0;
            state.fine_cents = 0.0;
            state.formant_shift_semitones = 0.0;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchPreviewHudLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub pitch_rect: Rect,
    pub controls_rect: Rect,
    pub budget_rect: Rect,
}

impl PitchPreviewHudLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let width = rect.size.x.max(480.0);
        let height = rect.size.y.max(360.0);
        let pad = 12.0;
        let gap = 10.0;
        let inner_w = (width - pad * 2.0).max(200.0);
        let usable_h = (height - pad * 2.0 - gap * 3.0).max(240.0);

        let header_h = (usable_h * 0.16).clamp(52.0, 72.0);
        let pitch_h = (usable_h * 0.30).clamp(96.0, 148.0);
        let controls_h = (usable_h * 0.22).clamp(68.0, 108.0);
        let budget_h = (usable_h - header_h - pitch_h - controls_h).max(76.0);

        let x = rect.origin.x + pad;
        let mut y = rect.origin.y + pad;

        let header_rect = Rect::new(x, y, inner_w, header_h);
        y += header_h + gap;

        let pitch_rect = Rect::new(x, y, inner_w, pitch_h);
        y += pitch_h + gap;

        let controls_rect = Rect::new(x, y, inner_w, controls_h);
        y += controls_h + gap;

        let budget_rect = Rect::new(x, y, inner_w, budget_h);

        Self {
            root_rect: Rect::new(rect.origin.x, rect.origin.y, width, height),
            header_rect,
            pitch_rect,
            controls_rect,
            budget_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PitchPreviewHudRenderStats {
    pub header_primitives: usize,
    pub pitch_meter_primitives: usize,
    pub controls_primitives: usize,
    pub budget_primitives: usize,
    pub total_primitives: usize,
}

fn status_color(status: BudgetStatus, bypass: bool, colors: &PitchPreviewHudColors) -> Rgba8 {
    if bypass {
        return colors.text_disabled;
    }
    match status {
        BudgetStatus::Healthy => colors.status_success,
        BudgetStatus::Elevated => colors.status_warning,
        BudgetStatus::OverBudget => colors.status_error,
    }
}

fn meter_fill_color(ratio: f32, colors: &PitchPreviewHudColors) -> Rgba8 {
    if ratio >= 0.90 {
        colors.meter_red
    } else if ratio >= 0.70 {
        colors.meter_yellow
    } else {
        colors.meter_green
    }
}

fn push_header(
    state: &PitchPreviewHudState,
    rect: Rect,
    colors: &PitchPreviewHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let status = state.budget_status();
    let badge_color = status_color(status, state.bypass, colors);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PitchPreviewHudColors::draw2d(colors.panel_bg),
        stroke: PitchPreviewHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 260.0, 20.0),
        copy::COPY_PANEL_TITLE,
        14.0,
        PitchPreviewHudColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x - 170.0).max(180.0),
            16.0,
        ),
        copy::COPY_PANEL_SUBTITLE,
        10.0,
        PitchPreviewHudColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 112.0;
    let badge_h = 26.0;
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - badge_w - 12.0,
        rect.origin.y + (rect.size.y - badge_h) * 0.5,
        badge_w,
        badge_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: PitchPreviewHudColors::draw2d(colors.card_bg),
        stroke: PitchPreviewHudColors::draw2d(badge_color),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 5.0,
            badge_rect.size.x - 16.0,
            16.0,
        ),
        copy::budget_status_label(status, state.bypass),
        11.0,
        PitchPreviewHudColors::draw2d(badge_color),
    ));

    cmds.len().saturating_sub(start_len)
}

fn push_bipolar_gauge(
    rect: Rect,
    title: &str,
    readout: &str,
    range_hint: &str,
    normalized: f32,
    tick_count: usize,
    active_color: Rgba8,
    colors: &PitchPreviewHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PitchPreviewHudColors::draw2d(colors.card_bg),
        stroke: PitchPreviewHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 10.0, 120.0, 16.0),
        title,
        11.0,
        PitchPreviewHudColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 140.0,
            rect.origin.y + 8.0,
            128.0,
            22.0,
        ),
        readout,
        16.0,
        PitchPreviewHudColors::draw2d(colors.text_primary),
    ));

    let track_x = rect.origin.x + 12.0;
    let track_w = (rect.size.x - 24.0).max(80.0);
    let track_h = 12.0;
    let track_y = rect.origin.y + (rect.size.y * 0.50).max(38.0);
    let track_rect = Rect::new(track_x, track_y, track_w, track_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [6.0; 4],
        fill: PitchPreviewHudColors::draw2d(colors.meter_track),
        stroke: PitchPreviewHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_x = track_x + track_w * 0.5;
    let clamped = normalized.clamp(-1.0, 1.0);
    let span = clamped.abs() * (track_w * 0.5);
    if span > 1.0 {
        let fill_x = if clamped >= 0.0 {
            center_x
        } else {
            center_x - span
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fill_x, track_y + 1.0, span, track_h - 2.0),
            radii: [5.0; 4],
            fill: PitchPreviewHudColors::draw2d(active_color),
            stroke: PitchPreviewHudColors::draw2d(active_color),
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }

    let safe_ticks = tick_count.max(3);
    for idx in 0..safe_ticks {
        let frac = idx as f32 / (safe_ticks - 1) as f32;
        let tx = track_x + track_w * frac;
        let is_center = idx * 2 == safe_ticks - 1;
        let tick_h = if is_center { 8.0 } else { 4.0 };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tx, track_y + track_h + 2.0),
            end: Vec2::new(tx, track_y + track_h + 2.0 + tick_h),
            color: PitchPreviewHudColors::draw2d(if is_center {
                colors.border_strong
            } else {
                colors.divider
            }),
            width: if is_center { 1.6 } else { 1.0 },
            opacity: 1.0,
        });
    }

    let marker_x = (center_x + clamped * (track_w * 0.5)).clamp(track_x + 4.0, track_x + track_w - 4.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(marker_x, track_y + track_h * 0.5),
        radius: 6.0,
        fill: PitchPreviewHudColors::draw2d(active_color),
        stroke: PitchPreviewHudColors::draw2d(colors.focus_ring),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            (rect.origin.y + rect.size.y - 20.0).max(track_y + track_h + 12.0),
            track_w,
            14.0,
        ),
        range_hint,
        9.5,
        PitchPreviewHudColors::draw2d(colors.text_disabled),
    ));
}

fn push_pitch_meters(
    state: &PitchPreviewHudState,
    rect: Rect,
    colors: &PitchPreviewHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let gap = 10.0;
    let card_w = ((rect.size.x - gap) * 0.5).max(160.0);

    let semitones = state.sanitized_semitones();
    let cents = state.sanitized_cents();
    let semi_color = if state.bypass {
        colors.text_disabled
    } else {
        colors.accent_primary
    };
    let cents_color = if state.bypass {
        colors.text_disabled
    } else if cents.abs() <= 5.0 {
        colors.status_success
    } else {
        colors.accent_primary
    };

    let left_rect = Rect::new(rect.origin.x, rect.origin.y, card_w, rect.size.y);
    let right_rect = Rect::new(
        rect.origin.x + card_w + gap,
        rect.origin.y,
        card_w,
        rect.size.y,
    );

    push_bipolar_gauge(
        left_rect,
        copy::COPY_CARD_SEMITONE,
        &copy::format_semitones(semitones),
        copy::COPY_SEMITONE_RANGE,
        semitones / MAX_SEMITONE_SHIFT,
        9,
        semi_color,
        colors,
        cmds,
    );

    push_bipolar_gauge(
        right_rect,
        copy::COPY_CARD_CENTS,
        &copy::format_cents(cents),
        copy::COPY_CENTS_RANGE,
        cents / MAX_CENTS_FINE,
        9,
        cents_color,
        colors,
        cmds,
    );

    cmds.len().saturating_sub(start_len)
}

fn push_chip_card(
    rect: Rect,
    label: &str,
    value: &str,
    active: bool,
    accent: Rgba8,
    colors: &PitchPreviewHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let stroke_color = if active { accent } else { colors.border_subtle };
    let fill_color = if active {
        colors.accent_soft
    } else {
        colors.card_bg
    };
    let value_color = if active {
        colors.text_primary
    } else {
        colors.text_secondary
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [7.0; 4],
        fill: PitchPreviewHudColors::draw2d(fill_color),
        stroke: PitchPreviewHudColors::draw2d(stroke_color),
        stroke_width: if active { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 8.0, rect.size.x - 20.0, 14.0),
        label,
        9.5,
        PitchPreviewHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 28.0, rect.size.x - 20.0, 18.0),
        value,
        12.5,
        PitchPreviewHudColors::draw2d(value_color),
    ));
}

fn push_controls(
    state: &PitchPreviewHudState,
    rect: Rect,
    colors: &PitchPreviewHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PitchPreviewHudColors::draw2d(colors.panel_bg),
        stroke: PitchPreviewHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 6.0, 200.0, 16.0),
        copy::COPY_SECTION_CONTROLS,
        10.5,
        PitchPreviewHudColors::draw2d(colors.text_secondary),
    ));

    let inner_x = rect.origin.x + 12.0;
    let inner_y = rect.origin.y + 26.0;
    let inner_w = (rect.size.x - 24.0).max(200.0);
    let inner_h = (rect.size.y - 34.0).max(38.0);
    let gap = 8.0;
    let slot_w = ((inner_w - gap * 3.0) / 4.0).max(80.0);

    let formant_text = if state.formant_compensation {
        format!(
            "{} ({})",
            copy::formant_state_label(true),
            copy::format_formant_shift(state.sanitized_formant_shift())
        )
    } else {
        copy::formant_state_label(false).to_string()
    };
    push_chip_card(
        Rect::new(inner_x, inner_y, slot_w, inner_h),
        copy::COPY_FORMANT_LABEL,
        &formant_text,
        state.formant_compensation && !state.bypass,
        colors.status_success,
        colors,
        cmds,
    );

    let ab_rect = Rect::new(inner_x + slot_w + gap, inner_y, slot_w, inner_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ab_rect,
        radii: [7.0; 4],
        fill: PitchPreviewHudColors::draw2d(colors.card_bg),
        stroke: PitchPreviewHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(ab_rect.origin.x + 10.0, ab_rect.origin.y + 6.0, ab_rect.size.x - 20.0, 14.0),
        copy::COPY_AUDITION_LABEL,
        9.5,
        PitchPreviewHudColors::draw2d(colors.text_secondary),
    ));

    let seg_gap = 4.0;
    let seg_y = ab_rect.origin.y + 24.0;
    let seg_h = (ab_rect.size.y - 30.0).max(16.0);
    let seg_w = ((ab_rect.size.x - 16.0 - seg_gap) * 0.5).max(28.0);
    for (idx, slot) in [AuditionSlot::OriginalA, AuditionSlot::ProcessedB]
        .into_iter()
        .enumerate()
    {
        let active = state.audition_slot == slot;
        let seg_rect = Rect::new(
            ab_rect.origin.x + 8.0 + idx as f32 * (seg_w + seg_gap),
            seg_y,
            seg_w,
            seg_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: seg_rect,
            radii: [5.0; 4],
            fill: PitchPreviewHudColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.meter_off
            }),
            stroke: PitchPreviewHudColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(seg_rect.origin.x + 6.0, seg_rect.origin.y + 3.0, seg_w - 12.0, 14.0),
            copy::audition_slot_label(slot),
            10.0,
            PitchPreviewHudColors::draw2d(if active {
                colors.canvas_bg
            } else {
                colors.text_secondary
            }),
        ));
    }

    push_chip_card(
        Rect::new(inner_x + (slot_w + gap) * 2.0, inner_y, slot_w, inner_h),
        copy::COPY_TRANSIENT_LABEL,
        copy::transient_state_label(state.transient_protection),
        state.transient_protection && !state.bypass,
        colors.accent_primary,
        colors,
        cmds,
    );

    push_chip_card(
        Rect::new(inner_x + (slot_w + gap) * 3.0, inner_y, slot_w, inner_h),
        copy::COPY_BYPASS_LABEL,
        copy::bypass_state_label(state.bypass),
        state.bypass,
        colors.status_warning,
        colors,
        cmds,
    );

    cmds.len().saturating_sub(start_len)
}

fn push_budget_bar(
    rect: Rect,
    label: &str,
    readout: &str,
    ratio: f32,
    threshold_ratio: f32,
    colors: &PitchPreviewHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let clamped = ratio.clamp(0.0, 1.0);
    let fill_color = meter_fill_color(ratio, colors);

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x, rect.origin.y, 140.0, 15.0),
        label,
        10.5,
        PitchPreviewHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + rect.size.x - 148.0, rect.origin.y, 148.0, 15.0),
        readout,
        10.5,
        PitchPreviewHudColors::draw2d(fill_color),
    ));

    let track_rect = Rect::new(rect.origin.x, rect.origin.y + 19.0, rect.size.x, 12.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [6.0; 4],
        fill: PitchPreviewHudColors::draw2d(colors.meter_track),
        stroke: PitchPreviewHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if clamped > 0.005 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track_rect.origin.x + 1.0,
                track_rect.origin.y + 1.0,
                ((track_rect.size.x - 2.0) * clamped).max(4.0),
                track_rect.size.y - 2.0,
            ),
            radii: [5.0; 4],
            fill: PitchPreviewHudColors::draw2d(fill_color),
            stroke: PitchPreviewHudColors::draw2d(fill_color),
            stroke_width: 0.0,
            opacity: 0.94,
        });
    }

    let threshold_x = track_rect.origin.x + track_rect.size.x * threshold_ratio.clamp(0.1, 0.98);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(threshold_x, track_rect.origin.y - 2.0),
        end: Vec2::new(threshold_x, track_rect.origin.y + track_rect.size.y + 2.0),
        color: PitchPreviewHudColors::draw2d(colors.border_strong),
        width: 1.4,
        opacity: 0.9,
    });
}

fn push_budget_section(
    state: &PitchPreviewHudState,
    rect: Rect,
    colors: &PitchPreviewHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PitchPreviewHudColors::draw2d(colors.panel_bg),
        stroke: PitchPreviewHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        copy::COPY_SECTION_BUDGET,
        10.5,
        PitchPreviewHudColors::draw2d(colors.text_secondary),
    ));

    let inner_x = rect.origin.x + 12.0;
    let inner_w = (rect.size.x - 24.0).max(200.0);
    let cpu_ratio = state.sanitized_cpu_ratio();
    let lat_ms = state.sanitized_latency_ms();
    let lat_budget = state.sanitized_latency_budget_ms();
    let lat_ratio = state.latency_ratio();

    let bar_h = 34.0;
    let first_y = rect.origin.y + 28.0;
    let second_y = (first_y + bar_h + 12.0).min(rect.origin.y + rect.size.y - bar_h - 6.0);

    push_budget_bar(
        Rect::new(inner_x, first_y, inner_w, bar_h),
        copy::COPY_BAR_COMPUTE_LOAD,
        &copy::format_percent(cpu_ratio),
        cpu_ratio,
        0.70,
        colors,
        cmds,
    );

    push_budget_bar(
        Rect::new(inner_x, second_y, inner_w, bar_h),
        copy::COPY_BAR_LATENCY,
        &copy::format_latency_budget(lat_ms, lat_budget),
        lat_ratio,
        0.75,
        colors,
        cmds,
    );

    cmds.len().saturating_sub(start_len)
}

pub struct PitchPreviewHudView;

impl PitchPreviewHudView {
    pub fn render_with_stats(
        ctx: &mut Vec<Draw2dCommand>,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &PitchPreviewHudState,
    ) -> PitchPreviewHudRenderStats {
        let start_len = ctx.len();
        let layout = PitchPreviewHudLayoutMetrics::compute(rect);
        let colors = PitchPreviewHudColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: PitchPreviewHudColors::draw2d(colors.canvas_bg),
            stroke: PitchPreviewHudColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header(state, layout.header_rect, &colors, ctx);
        let pitch_meter_primitives = push_pitch_meters(state, layout.pitch_rect, &colors, ctx);
        let controls_primitives = push_controls(state, layout.controls_rect, &colors, ctx);
        let budget_primitives = push_budget_section(state, layout.budget_rect, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= PITCH_PREVIEW_HUD_MAX_PRIMITIVES);

        PitchPreviewHudRenderStats {
            header_primitives,
            pitch_meter_primitives,
            controls_primitives,
            budget_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_pitch_preview_hud_commands(
    state: &PitchPreviewHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(480.0),
        viewport_size.y.max(360.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(128);
    let _ = PitchPreviewHudView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_pitch_preview_hud_view(
    state: &PitchPreviewHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(480.0),
        viewport_size.y.max(360.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = PitchPreviewHudColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(128);
    let stats = PitchPreviewHudView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_PITCH_PREVIEW_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_PITCH_PREVIEW_HUD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_PITCH_PREVIEW_HUD_ROOT, Role::Group, copy::COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_PITCH_PREVIEW_HUD_CANVAS,
            Role::Group,
            copy::COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}
