use unbound_daw_core::model::Track;
use unbound_daw_dsp::{NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_SOFT_LIMITER};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mixer::copy::{COPY_MIXER_GR_BYPASSED, COPY_MIXER_GR_IDLE};
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};

pub const GR_METER_MIN_DB: f32 = -24.0;
pub const GR_METER_MAX_DB: f32 = 0.0;
pub const GR_METER_DEEP_THRESHOLD_DB: f32 = -12.0;
pub const GR_METER_ACTIVE_EPSILON_DB: f32 = 0.05;
pub const GR_METER_SCALE_TICKS_DB: [f32; 5] = [0.0, -6.0, -12.0, -18.0, -24.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelGrTelemetry {
    pub gain_reduction_db: f32,
    pub peak_hold_db: f32,
    pub compressor_present: bool,
    pub compressor_bypassed: bool,
}

impl Default for ChannelGrTelemetry {
    fn default() -> Self {
        Self::inactive()
    }
}

impl ChannelGrTelemetry {
    pub const fn inactive() -> Self {
        Self {
            gain_reduction_db: 0.0,
            peak_hold_db: 0.0,
            compressor_present: false,
            compressor_bypassed: false,
        }
    }

    pub fn from_sample(
        gain_reduction_db: f32,
        compressor_present: bool,
        compressor_bypassed: bool,
    ) -> Self {
        let clamped = clamp_gr_db(gain_reduction_db);
        let active = compressor_present && !compressor_bypassed;
        Self {
            gain_reduction_db: if active { clamped } else { 0.0 },
            peak_hold_db: if active { clamped } else { 0.0 },
            compressor_present,
            compressor_bypassed,
        }
    }

    pub const fn is_active(&self) -> bool {
        self.compressor_present && !self.compressor_bypassed
    }

    pub fn update_peak_hold(&mut self, current_gr_db: f32, decay_db: f32) {
        if !self.is_active() {
            self.gain_reduction_db = 0.0;
            self.peak_hold_db = 0.0;
            return;
        }
        let sample = clamp_gr_db(current_gr_db);
        self.gain_reduction_db = sample;
        let step = if decay_db.is_finite() {
            decay_db.abs()
        } else {
            0.0
        };
        let decayed = (self.peak_hold_db + step).min(GR_METER_MAX_DB);
        self.peak_hold_db = sample.min(decayed).clamp(GR_METER_MIN_DB, GR_METER_MAX_DB);
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_hold_db = if self.is_active() {
            self.gain_reduction_db
        } else {
            0.0
        };
    }

    pub fn normalized_depth(&self) -> f32 {
        if !self.is_active() {
            return 0.0;
        }
        gr_db_to_norm(self.gain_reduction_db)
    }

    pub fn normalized_peak_hold(&self) -> f32 {
        if !self.is_active() {
            return 0.0;
        }
        gr_db_to_norm(self.peak_hold_db)
    }
}

pub fn clamp_gr_db(gain_reduction_db: f32) -> f32 {
    if !gain_reduction_db.is_finite() {
        return GR_METER_MAX_DB;
    }
    gain_reduction_db.clamp(GR_METER_MIN_DB, GR_METER_MAX_DB)
}

pub fn gr_db_to_norm(gain_reduction_db: f32) -> f32 {
    let clamped = clamp_gr_db(gain_reduction_db);
    ((GR_METER_MAX_DB - clamped) / (GR_METER_MAX_DB - GR_METER_MIN_DB)).clamp(0.0, 1.0)
}

pub fn detect_track_compressor_state(track: &Track) -> (bool, bool) {
    let mut found = false;
    let mut any_active = false;
    for node in track.patch.nodes.values() {
        let kind = node.kind.as_str();
        if kind == NODE_KIND_FX_COMPRESSOR || kind == NODE_KIND_FX_SOFT_LIMITER {
            found = true;
            if !node.bypass {
                any_active = true;
            }
        }
    }
    (found, found && !any_active)
}

pub fn resolve_track_gr_telemetry(
    track: &Track,
    override_telemetry: Option<ChannelGrTelemetry>,
) -> ChannelGrTelemetry {
    let (present, bypassed) = detect_track_compressor_state(track);
    match override_telemetry {
        Some(mut sample) => {
            if !sample.compressor_present && present {
                sample.compressor_present = true;
                sample.compressor_bypassed = bypassed;
            }
            if !sample.is_active() {
                sample.gain_reduction_db = 0.0;
                sample.peak_hold_db = 0.0;
            } else {
                sample.gain_reduction_db = clamp_gr_db(sample.gain_reduction_db);
                sample.peak_hold_db =
                    clamp_gr_db(sample.peak_hold_db.min(sample.gain_reduction_db));
            }
            sample
        }
        None => ChannelGrTelemetry::from_sample(0.0, present, bypassed),
    }
}

pub fn format_gr_readout(telemetry: ChannelGrTelemetry) -> String {
    if !telemetry.compressor_present {
        return COPY_MIXER_GR_IDLE.to_string();
    }
    if telemetry.compressor_bypassed {
        return COPY_MIXER_GR_BYPASSED.to_string();
    }
    let val = clamp_gr_db(telemetry.gain_reduction_db);
    if val.abs() < GR_METER_ACTIVE_EPSILON_DB {
        "0.0 dB".to_string()
    } else {
        format!("{val:.1} dB")
    }
}

pub fn format_gr_peak_readout(telemetry: ChannelGrTelemetry) -> String {
    if !telemetry.is_active() {
        return "0.0 dB".to_string();
    }
    let peak = clamp_gr_db(telemetry.peak_hold_db);
    if peak.abs() < GR_METER_ACTIVE_EPSILON_DB {
        "0.0 dB".to_string()
    } else {
        format!("{peak:.1} dB")
    }
}

fn amber_fill_color(is_dark: bool, deep: bool) -> Draw2dColor {
    let tokens = tokens_for(if is_dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    });
    if deep {
        tokens.acoustic_meter.red.to_draw2d()
    } else {
        tokens.acoustic_meter.yellow.to_draw2d()
    }
}

fn peak_marker_color(is_dark: bool) -> Draw2dColor {
    let tokens = tokens_for(if is_dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    });
    tokens.acoustic_meter.peak_hold.to_draw2d()
}

pub fn build_gr_meter_draw_commands(
    telemetry: ChannelGrTelemetry,
    rect: Rect,
    is_dark: bool,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let w = rect.size.x.max(4.0);
    let h = rect.size.y.max(16.0);
    let active = telemetry.is_active();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rect.origin.x, rect.origin.y, w, h),
        radii: [2.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.75,
        opacity: if active { 1.0 } else { 0.42 },
    });

    let inner_x = rect.origin.x + 1.0;
    let inner_y = rect.origin.y + 1.0;
    let inner_w = (w - 2.0).max(2.0);
    let inner_h = (h - 2.0).max(12.0);

    for tick_db in GR_METER_SCALE_TICKS_DB {
        let norm = gr_db_to_norm(tick_db);
        let y = inner_y + inner_h * norm;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(inner_x, y),
            end: Vec2::new(inner_x + inner_w, y),
            color: Draw2dColor::Token(Token::OUTLINE),
            width: 0.6,
            opacity: if active { 0.45 } else { 0.2 },
        });
    }

    if !active {
        return;
    }

    let depth = telemetry.normalized_depth();
    if depth > 0.002 {
        let split_norm = gr_db_to_norm(GR_METER_DEEP_THRESHOLD_DB);
        let first_h = inner_h * depth.min(split_norm);
        if first_h > 0.5 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(inner_x, inner_y, inner_w, first_h.max(1.5)),
                fill: amber_fill_color(is_dark, false),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.94,
            });
        }
        if depth > split_norm {
            let deep_y = inner_y + inner_h * split_norm;
            let deep_h = inner_h * (depth - split_norm);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(inner_x, deep_y, inner_w, deep_h.max(1.5)),
                fill: amber_fill_color(is_dark, true),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.96,
            });
        }
    }

    let peak_norm = telemetry.normalized_peak_hold();
    if peak_norm > 0.002 {
        let peak_y = (inner_y + inner_h * peak_norm).clamp(inner_y, inner_y + inner_h - 2.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(inner_x, peak_y, inner_w, 2.0),
            fill: peak_marker_color(is_dark),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

pub fn build_standalone_gr_meter_draw_commands(
    telemetry: ChannelGrTelemetry,
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.max(44.0);
    let h = height.max(44.0);
    let mut cmds = Vec::with_capacity(24);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.75,
        opacity: if telemetry.is_active() { 1.0 } else { 0.6 },
    });

    let bar_w = 12.0_f32.min((w - 16.0).max(8.0));
    let bar_rect = Rect::new(6.0, 6.0, bar_w, (h - 12.0).max(20.0));
    build_gr_meter_draw_commands(telemetry, bar_rect, is_dark, &mut cmds);

    let text_x = bar_rect.origin.x + bar_rect.size.x + 6.0;
    let text_w = (w - text_x - 4.0).max(16.0);
    cmds.push(
        Draw2dCommand::text(
            Rect::new(text_x, 6.0, text_w, 14.0),
            format_gr_readout(telemetry),
            10.0,
            if telemetry.is_active() {
                amber_fill_color(is_dark, false)
            } else {
                Draw2dColor::Token(Token::ON_SURFACE)
            },
        )
        .with_opacity(if telemetry.is_active() { 0.96 } else { 0.55 }),
    );

    if telemetry.is_active() && h >= 48.0 {
        cmds.push(
            Draw2dCommand::text(
                Rect::new(text_x, 22.0, text_w, 14.0),
                format_gr_peak_readout(telemetry),
                9.0,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.75),
        );
    }

    cmds
}
