pub mod copy;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::granular_pad_hud_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_AXIS_X, COPY_AXIS_Y, COPY_BTN_BURST, COPY_BTN_MODE,
    COPY_BTN_RESET, COPY_METRIC_DENSITY, COPY_METRIC_GRAINS, COPY_METRIC_MIX, COPY_METRIC_PITCH,
    COPY_METRIC_POSITION, COPY_METRIC_SIZE, COPY_METRIC_SPREAD, COPY_METRIC_WIDTH,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PREFIX_MODE, COPY_PREFIX_TRIGGER,
    COPY_SECTION_CONTROLS, COPY_SECTION_METRICS, COPY_SECTION_PAD, COPY_STATUS_BURST,
    COPY_STATUS_FROZEN, COPY_STATUS_READY, active_button_label, engine_state_label,
    format_grain_count, format_ms, format_percent, format_semitones, freeze_button_label,
    mode_label,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub const GRANULAR_PAD_HUD_MAX_PRIMITIVES: usize = 320;
pub const MAX_GRAIN_PARTICLES: usize = 48;
pub const DEFAULT_VIEWPORT_W: f32 = 720.0;
pub const DEFAULT_VIEWPORT_H: f32 = 460.0;
pub const MIN_VIEWPORT_W: f32 = 360.0;
pub const MIN_VIEWPORT_H: f32 = 280.0;
pub const PAD_GRID_LINES: usize = 4;
pub const CONTROL_BUTTON_COUNT: usize = 5;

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

pub const KEY_GRANULAR_PAD_HUD_ROOT: u64 = canvas_key("daw_granular_pad_hud_root");
pub const KEY_GRANULAR_PAD_HUD_CANVAS: u64 = canvas_key("daw_granular_pad_hud_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GranularPadMode {
    #[default]
    Cloud,
    Freeze,
    Burst,
    Shimmer,
}

impl GranularPadMode {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Cloud => Self::Freeze,
            Self::Freeze => Self::Burst,
            Self::Burst => Self::Shimmer,
            Self::Shimmer => Self::Cloud,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GranularPadButton {
    Freeze,
    ToggleActive,
    Burst,
    CycleMode,
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GranularPadAction {
    MovePad { x: f32, y: f32 },
    ToggleFreeze,
    ToggleActive,
    TriggerBurst,
    CycleMode,
    ResetPad,
    SetGrainSizeMs(f32),
    SetPitchSemitones(f32),
    SetSpread(f32),
    SetStereoWidth(f32),
    SetMix(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrainParticle {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub energy: f32,
    pub pan: f32,
}

impl GrainParticle {
    #[must_use]
    pub fn sanitized(self) -> Self {
        Self {
            x: sanitize_unit(self.x, 0.5),
            y: sanitize_unit(self.y, 0.5),
            size: sanitize_range(self.size, 0.1, 1.0, 0.4),
            energy: sanitize_unit(self.energy, 0.5),
            pan: sanitize_range(self.pan, -1.0, 1.0, 0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GranularPadHudState {
    pub theme_id: DawThemeId,
    pub mode: GranularPadMode,
    pub active: bool,
    pub frozen: bool,
    pub pad_x: f32,
    pub pad_y: f32,
    pub spread: f32,
    pub grain_size_ms: f32,
    pub pitch_semitones: f32,
    pub stereo_width: f32,
    pub mix: f32,
    pub burst_count: u32,
    pub last_burst_active: bool,
    pub particles: Vec<GrainParticle>,
}

impl Default for GranularPadHudState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            mode: GranularPadMode::Cloud,
            active: true,
            frozen: false,
            pad_x: 0.42,
            pad_y: 0.58,
            spread: 0.24,
            grain_size_ms: 85.0,
            pitch_semitones: 0.0,
            stereo_width: 0.72,
            mix: 0.65,
            burst_count: 0,
            last_burst_active: false,
            particles: Vec::new(),
        }
    }
}

impl GranularPadHudState {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut particles = Vec::with_capacity(self.particles.len().min(MAX_GRAIN_PARTICLES));
        for p in self.particles.iter().take(MAX_GRAIN_PARTICLES) {
            particles.push(p.sanitized());
        }
        Self {
            theme_id: self.theme_id,
            mode: self.mode,
            active: self.active,
            frozen: self.frozen,
            pad_x: sanitize_unit(self.pad_x, 0.5),
            pad_y: sanitize_unit(self.pad_y, 0.5),
            spread: sanitize_unit(self.spread, 0.2),
            grain_size_ms: sanitize_range(self.grain_size_ms, 5.0, 1000.0, 85.0),
            pitch_semitones: sanitize_range(self.pitch_semitones, -24.0, 24.0, 0.0),
            stereo_width: sanitize_unit(self.stereo_width, 0.5),
            mix: sanitize_unit(self.mix, 0.5),
            burst_count: self.burst_count,
            last_burst_active: self.last_burst_active,
            particles,
        }
    }

    #[must_use]
    pub fn active_grain_count(&self) -> usize {
        if !self.particles.is_empty() {
            return self.particles.len().min(MAX_GRAIN_PARTICLES);
        }
        let y = sanitize_unit(self.pad_y, 0.5);
        ((y * (MAX_GRAIN_PARTICLES as f32)).round() as usize).clamp(0, MAX_GRAIN_PARTICLES)
    }

    pub fn apply_action(&mut self, action: GranularPadAction) {
        match action {
            GranularPadAction::MovePad { x, y } => {
                self.pad_x = sanitize_unit(x, self.pad_x);
                self.pad_y = sanitize_unit(y, self.pad_y);
                self.last_burst_active = false;
            }
            GranularPadAction::ToggleFreeze => {
                self.frozen = !self.frozen;
                if self.frozen {
                    self.mode = GranularPadMode::Freeze;
                } else if self.mode == GranularPadMode::Freeze {
                    self.mode = GranularPadMode::Cloud;
                }
            }
            GranularPadAction::ToggleActive => {
                self.active = !self.active;
            }
            GranularPadAction::TriggerBurst => {
                self.active = true;
                self.burst_count = self.burst_count.saturating_add(1);
                self.last_burst_active = true;
                self.mode = GranularPadMode::Burst;
            }
            GranularPadAction::CycleMode => {
                self.mode = self.mode.next();
                self.frozen = self.mode == GranularPadMode::Freeze;
            }
            GranularPadAction::ResetPad => {
                self.pad_x = 0.5;
                self.pad_y = 0.5;
                self.spread = 0.2;
                self.pitch_semitones = 0.0;
                self.frozen = false;
                self.last_burst_active = false;
                self.mode = GranularPadMode::Cloud;
            }
            GranularPadAction::SetGrainSizeMs(ms) => {
                self.grain_size_ms = sanitize_range(ms, 5.0, 1000.0, self.grain_size_ms);
            }
            GranularPadAction::SetPitchSemitones(semi) => {
                self.pitch_semitones = sanitize_range(semi, -24.0, 24.0, self.pitch_semitones);
            }
            GranularPadAction::SetSpread(spread) => {
                self.spread = sanitize_unit(spread, self.spread);
            }
            GranularPadAction::SetStereoWidth(width) => {
                self.stereo_width = sanitize_unit(width, self.stereo_width);
            }
            GranularPadAction::SetMix(mix) => {
                self.mix = sanitize_unit(mix, self.mix);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularPadHudColors {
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
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub meter_track: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_digits: Rgba8,
}

impl GranularPadHudColors {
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
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            lcd_bg: tokens.lcd.background,
            lcd_digits: tokens.lcd.primary_digits,
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularPadHudLayout {
    pub viewport: Rect,
    pub header_rect: Rect,
    pub pad_panel_rect: Rect,
    pub pad_area_rect: Rect,
    pub metrics_rect: Rect,
    pub controls_rect: Rect,
    pub buttons: [Rect; CONTROL_BUTTON_COUNT],
}

impl GranularPadHudLayout {
    #[must_use]
    pub fn compute(viewport: Rect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let header_h = 54.0;
        let controls_h = 54.0;

        let inner_x = viewport.origin.x + pad;
        let inner_w = (viewport.size.x - pad * 2.0).max(120.0);

        let header_rect = Rect::new(inner_x, viewport.origin.y + pad, inner_w, header_h);
        let controls_y = viewport.origin.y + viewport.size.y - pad - controls_h;
        let controls_rect = Rect::new(inner_x, controls_y, inner_w, controls_h);

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (controls_rect.origin.y - gap - body_y).max(110.0);

        let compact = inner_w < 540.0;
        let (pad_panel_rect, metrics_rect) = if compact {
            let pad_h = (body_h * 0.56).max(80.0);
            let metrics_h = (body_h - pad_h - gap).max(60.0);
            (
                Rect::new(inner_x, body_y, inner_w, pad_h),
                Rect::new(inner_x, body_y + pad_h + gap, inner_w, metrics_h),
            )
        } else {
            let pad_w = (inner_w * 0.58).max(180.0);
            let metrics_w = (inner_w - pad_w - gap).max(140.0);
            (
                Rect::new(inner_x, body_y, pad_w, body_h),
                Rect::new(inner_x + pad_w + gap, body_y, metrics_w, body_h),
            )
        };

        let pad_area_rect = Rect::new(
            pad_panel_rect.origin.x + 12.0,
            pad_panel_rect.origin.y + 30.0,
            (pad_panel_rect.size.x - 24.0).max(40.0),
            (pad_panel_rect.size.y - 52.0).max(40.0),
        );

        let btn_gap = 8.0;
        let btn_area_x = controls_rect.origin.x + 12.0;
        let btn_area_w = (controls_rect.size.x - 24.0).max(100.0);
        let btn_w = ((btn_area_w - btn_gap * ((CONTROL_BUTTON_COUNT - 1) as f32))
            / (CONTROL_BUTTON_COUNT as f32))
            .max(20.0);
        let btn_y = controls_rect.origin.y + 12.0;
        let btn_h = (controls_rect.size.y - 24.0).max(24.0);

        let buttons = [
            Rect::new(btn_area_x, btn_y, btn_w, btn_h),
            Rect::new(btn_area_x + (btn_w + btn_gap), btn_y, btn_w, btn_h),
            Rect::new(btn_area_x + (btn_w + btn_gap) * 2.0, btn_y, btn_w, btn_h),
            Rect::new(btn_area_x + (btn_w + btn_gap) * 3.0, btn_y, btn_w, btn_h),
            Rect::new(btn_area_x + (btn_w + btn_gap) * 4.0, btn_y, btn_w, btn_h),
        ];

        Self {
            viewport,
            header_rect,
            pad_panel_rect,
            pad_area_rect,
            metrics_rect,
            controls_rect,
            buttons,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GranularPadHudRenderStats {
    pub header_primitives: usize,
    pub pad_primitives: usize,
    pub metrics_primitives: usize,
    pub controls_primitives: usize,
    pub total_primitives: usize,
}

#[must_use]
pub fn sanitize_unit(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else if fallback.is_finite() {
        fallback.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

#[must_use]
pub fn sanitize_range(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else if fallback.is_finite() {
        fallback.clamp(min, max)
    } else {
        min
    }
}

#[must_use]
pub fn normalize_viewport(size: Vec2) -> Rect {
    let w = if size.x.is_finite() && size.x > 0.0 {
        size.x.max(MIN_VIEWPORT_W)
    } else {
        DEFAULT_VIEWPORT_W
    };
    let h = if size.y.is_finite() && size.y > 0.0 {
        size.y.max(MIN_VIEWPORT_H)
    } else {
        DEFAULT_VIEWPORT_H
    };
    Rect::new(0.0, 0.0, w, h)
}

#[must_use]
pub fn pointer_to_pad_xy(pointer: Vec2, pad_area: Rect) -> Option<(f32, f32)> {
    if !pointer.x.is_finite() || !pointer.y.is_finite() {
        return None;
    }
    if pad_area.size.x <= 0.0 || pad_area.size.y <= 0.0 {
        return None;
    }
    let rx = (pointer.x - pad_area.origin.x) / pad_area.size.x;
    let ry = (pointer.y - pad_area.origin.y) / pad_area.size.y;
    if !(0.0..=1.0).contains(&rx) || !(0.0..=1.0).contains(&ry) {
        return None;
    }
    Some((rx.clamp(0.0, 1.0), (1.0 - ry).clamp(0.0, 1.0)))
}

#[must_use]
pub fn hit_test_button(pointer: Vec2, layout: &GranularPadHudLayout) -> Option<GranularPadButton> {
    if !pointer.x.is_finite() || !pointer.y.is_finite() {
        return None;
    }
    let mapping = [
        GranularPadButton::Freeze,
        GranularPadButton::ToggleActive,
        GranularPadButton::Burst,
        GranularPadButton::CycleMode,
        GranularPadButton::Reset,
    ];
    for (idx, rect) in layout.buttons.iter().enumerate() {
        let within_x = pointer.x >= rect.origin.x && pointer.x <= rect.origin.x + rect.size.x;
        let within_y = pointer.y >= rect.origin.y && pointer.y <= rect.origin.y + rect.size.y;
        if within_x && within_y {
            return Some(mapping[idx]);
        }
    }
    None
}

#[must_use]
pub const fn button_to_action(button: GranularPadButton) -> GranularPadAction {
    match button {
        GranularPadButton::Freeze => GranularPadAction::ToggleFreeze,
        GranularPadButton::ToggleActive => GranularPadAction::ToggleActive,
        GranularPadButton::Burst => GranularPadAction::TriggerBurst,
        GranularPadButton::CycleMode => GranularPadAction::CycleMode,
        GranularPadButton::Reset => GranularPadAction::ResetPad,
    }
}

fn push_header(
    state: &GranularPadHudState,
    rect: Rect,
    colors: &GranularPadHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let badge_color = if !state.active {
        colors.text_disabled
    } else if state.frozen {
        colors.status_warning
    } else if state.last_burst_active {
        colors.meter_yellow
    } else {
        colors.status_success
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: GranularPadHudColors::draw2d(colors.panel_bg),
        stroke: GranularPadHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 240.0, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        GranularPadHudColors::draw2d(colors.text_primary),
    ));

    let subtitle = if state.frozen {
        COPY_STATUS_FROZEN
    } else if state.last_burst_active {
        COPY_STATUS_BURST
    } else if state.burst_count == 0 {
        COPY_PANEL_SUBTITLE
    } else {
        COPY_STATUS_READY
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x - 210.0).max(120.0),
            16.0,
        ),
        subtitle,
        10.5,
        GranularPadHudColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 156.0;
    let badge_h = 26.0;
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - badge_w - 14.0,
        rect.origin.y + (rect.size.y - badge_h) * 0.5,
        badge_w,
        badge_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [13.0; 4],
        fill: GranularPadHudColors::draw2d(badge_color.with_alpha(44)),
        stroke: GranularPadHudColors::draw2d(badge_color),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 5.0,
            badge_rect.size.x - 16.0,
            16.0,
        ),
        engine_state_label(state.active, state.frozen),
        11.0,
        GranularPadHudColors::draw2d(colors.text_primary),
    ));

    cmds.len().saturating_sub(start)
}

fn push_touch_pad(
    state: &GranularPadHudState,
    layout: &GranularPadHudLayout,
    colors: &GranularPadHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let panel = layout.pad_panel_rect;
    let pad = layout.pad_area_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: GranularPadHudColors::draw2d(colors.panel_bg),
        stroke: GranularPadHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 140.0, 16.0),
        COPY_SECTION_PAD,
        11.5,
        GranularPadHudColors::draw2d(colors.text_primary),
    ));

    let mode_text = format!("{}：{}", COPY_PREFIX_MODE, mode_label(state.mode));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 124.0,
            panel.origin.y + 8.0,
            112.0,
            16.0,
        ),
        mode_text,
        10.5,
        GranularPadHudColors::draw2d(colors.accent_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pad,
        radii: [6.0; 4],
        fill: GranularPadHudColors::draw2d(colors.lcd_bg),
        stroke: GranularPadHudColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    for i in 1..PAD_GRID_LINES {
        let t = (i as f32) / (PAD_GRID_LINES as f32);
        let gx = pad.origin.x + pad.size.x * t;
        let gy = pad.origin.y + pad.size.y * t;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, pad.origin.y),
            end: Vec2::new(gx, pad.origin.y + pad.size.y),
            color: GranularPadHudColors::draw2d(colors.divider),
            width: 0.7,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pad.origin.x, gy),
            end: Vec2::new(pad.origin.x + pad.size.x, gy),
            color: GranularPadHudColors::draw2d(colors.divider),
            width: 0.7,
            opacity: 0.65,
        });
    }

    let cursor_x = pad.origin.x + state.pad_x * pad.size.x;
    let cursor_y = pad.origin.y + (1.0 - state.pad_y) * pad.size.y;
    let accent = if state.frozen {
        colors.status_warning
    } else if state.active {
        colors.accent_primary
    } else {
        colors.text_disabled
    };

    let halo_radius = (pad.size.x.min(pad.size.y) * (0.08 + state.spread * 0.28)).max(12.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cursor_x, cursor_y),
        radius: halo_radius,
        fill: GranularPadHudColors::draw2d(accent.with_alpha(38)),
        stroke: GranularPadHudColors::draw2d(accent.with_alpha(130)),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad.origin.x, cursor_y),
        end: Vec2::new(pad.origin.x + pad.size.x, cursor_y),
        color: GranularPadHudColors::draw2d(accent.with_alpha(140)),
        width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cursor_x, pad.origin.y),
        end: Vec2::new(cursor_x, pad.origin.y + pad.size.y),
        color: GranularPadHudColors::draw2d(accent.with_alpha(140)),
        width: 1.0,
        opacity: 1.0,
    });

    for p in state.particles.iter().take(MAX_GRAIN_PARTICLES) {
        let px = pad.origin.x + p.x * pad.size.x;
        let py = pad.origin.y + (1.0 - p.y) * pad.size.y;
        let radius = 2.0 + p.size * 5.0;
        let alpha = (60.0 + p.energy * 180.0).clamp(40.0, 240.0) as u8;
        let color = if p.pan < -0.25 {
            colors.meter_green
        } else if p.pan > 0.25 {
            colors.meter_yellow
        } else {
            accent
        };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(px, py),
            radius,
            fill: GranularPadHudColors::draw2d(color.with_alpha(alpha)),
            stroke: GranularPadHudColors::draw2d(colors.lcd_digits.with_alpha(alpha / 2)),
            stroke_width: 0.6,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cursor_x, cursor_y),
        radius: 6.5,
        fill: GranularPadHudColors::draw2d(accent),
        stroke: GranularPadHudColors::draw2d(colors.text_on_accent),
        stroke_width: 1.6,
        opacity: 1.0,
    });

    let axis_y = pad.origin.y + pad.size.y + 4.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(pad.origin.x, axis_y, 120.0, 14.0),
        COPY_AXIS_X,
        9.5,
        GranularPadHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(pad.origin.x + pad.size.x - 108.0, axis_y, 108.0, 14.0),
        COPY_AXIS_Y,
        9.5,
        GranularPadHudColors::draw2d(colors.text_secondary),
    ));

    cmds.len().saturating_sub(start)
}

fn push_metrics_panel(
    state: &GranularPadHudState,
    rect: Rect,
    colors: &GranularPadHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: GranularPadHudColors::draw2d(colors.panel_bg),
        stroke: GranularPadHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 140.0, 16.0),
        COPY_SECTION_METRICS,
        11.5,
        GranularPadHudColors::draw2d(colors.text_primary),
    ));

    let rows: [(&str, String, f32); 8] = [
        (
            COPY_METRIC_POSITION,
            format_percent(state.pad_x),
            state.pad_x,
        ),
        (
            COPY_METRIC_DENSITY,
            format_percent(state.pad_y),
            state.pad_y,
        ),
        (
            COPY_METRIC_SIZE,
            format_ms(state.grain_size_ms),
            ((state.grain_size_ms - 5.0) / 995.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_PITCH,
            format_semitones(state.pitch_semitones),
            ((state.pitch_semitones + 24.0) / 48.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_SPREAD,
            format_percent(state.spread),
            state.spread,
        ),
        (
            COPY_METRIC_WIDTH,
            format_percent(state.stereo_width),
            state.stereo_width,
        ),
        (COPY_METRIC_MIX, format_percent(state.mix), state.mix),
        (
            COPY_METRIC_GRAINS,
            format_grain_count(state.active_grain_count()),
            (state.active_grain_count() as f32) / (MAX_GRAIN_PARTICLES as f32),
        ),
    ];

    let list_y = rect.origin.y + 30.0;
    let avail_h = (rect.size.y - 40.0).max(60.0);
    let row_h = (avail_h / (rows.len() as f32)).max(16.0);
    let inner_x = rect.origin.x + 12.0;
    let inner_w = (rect.size.x - 24.0).max(80.0);

    for (idx, (label, val_text, ratio)) in rows.iter().enumerate() {
        let ry = list_y + (idx as f32) * row_h;
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x, ry, inner_w * 0.45, 14.0),
            *label,
            10.0,
            GranularPadHudColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + inner_w * 0.50, ry, inner_w * 0.50, 14.0),
            val_text.as_str(),
            10.0,
            GranularPadHudColors::draw2d(colors.lcd_digits),
        ));
        if row_h >= 22.0 {
            let bar_y = ry + 15.0;
            let bar_h = 4.0;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(inner_x, bar_y, inner_w, bar_h),
                radii: [2.0; 4],
                fill: GranularPadHudColors::draw2d(colors.meter_track),
                stroke: GranularPadHudColors::draw2d(colors.border_subtle),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            let fill_w = (inner_w * ratio.clamp(0.0, 1.0)).max(2.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(inner_x, bar_y, fill_w, bar_h),
                radii: [2.0; 4],
                fill: GranularPadHudColors::draw2d(colors.accent_primary),
                stroke: GranularPadHudColors::draw2d(colors.accent_primary),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    cmds.len().saturating_sub(start)
}

fn push_controls(
    state: &GranularPadHudState,
    layout: &GranularPadHudLayout,
    colors: &GranularPadHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let rect = layout.controls_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: GranularPadHudColors::draw2d(colors.panel_bg),
        stroke: GranularPadHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 2.0, 120.0, 10.0),
        COPY_SECTION_CONTROLS,
        8.5,
        GranularPadHudColors::draw2d(colors.text_secondary),
    ));

    let burst_label = if state.burst_count == 0 {
        COPY_BTN_BURST.to_string()
    } else {
        format!("{COPY_PREFIX_TRIGGER}·{}", state.burst_count)
    };

    let defs: [(&str, bool); CONTROL_BUTTON_COUNT] = [
        (freeze_button_label(state.frozen), state.frozen),
        (active_button_label(state.active), state.active),
        (burst_label.as_str(), state.last_burst_active),
        (COPY_BTN_MODE, false),
        (COPY_BTN_RESET, false),
    ];

    for (idx, (label, active)) in defs.iter().enumerate() {
        let b = layout.buttons[idx];
        let fill = if *active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if *active {
            colors.accent_primary
        } else {
            colors.border_strong
        };
        let text_color = if *active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: b,
            radii: [6.0; 4],
            fill: GranularPadHudColors::draw2d(fill),
            stroke: GranularPadHudColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                b.origin.x + 6.0,
                b.origin.y + (b.size.y - 14.0) * 0.5,
                (b.size.x - 12.0).max(8.0),
                14.0,
            ),
            *label,
            10.5,
            GranularPadHudColors::draw2d(text_color),
        ));
    }

    cmds.len().saturating_sub(start)
}

pub struct GranularPadHudView;

impl GranularPadHudView {
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        viewport: Rect,
        theme: &StudioThemeTokens,
        state: &GranularPadHudState,
    ) -> GranularPadHudRenderStats {
        let start = cmds.len();
        let safe_state = state.sanitized();
        let colors = GranularPadHudColors::from_tokens(theme);
        let layout = GranularPadHudLayout::compute(viewport);

        cmds.push(Draw2dCommand::Rect {
            rect: viewport,
            fill: GranularPadHudColors::draw2d(colors.canvas_bg),
            stroke: GranularPadHudColors::draw2d(colors.canvas_bg),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let header_primitives = push_header(&safe_state, layout.header_rect, &colors, cmds);
        let pad_primitives = push_touch_pad(&safe_state, &layout, &colors, cmds);
        let metrics_primitives =
            push_metrics_panel(&safe_state, layout.metrics_rect, &colors, cmds);
        let controls_primitives = push_controls(&safe_state, &layout, &colors, cmds);

        let total_primitives = cmds.len().saturating_sub(start);
        debug_assert!(total_primitives <= GRANULAR_PAD_HUD_MAX_PRIMITIVES);

        GranularPadHudRenderStats {
            header_primitives,
            pad_primitives,
            metrics_primitives,
            controls_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_granular_pad_hud_commands(
    state: &GranularPadHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = normalize_viewport(viewport_size);
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(160);
    let _ = GranularPadHudView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_granular_pad_hud_view(
    state: &GranularPadHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = normalize_viewport(viewport_size);
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = GranularPadHudColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(160);
    let stats = GranularPadHudView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_GRANULAR_PAD_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_GRANULAR_PAD_HUD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_GRANULAR_PAD_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_GRANULAR_PAD_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
