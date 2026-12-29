use std::collections::BTreeMap;

use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Track;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mixer::copy::format_gr_readout;
use crate::views::mixer::fx_sends::track_has_active_compressor;

pub const GR_METER_MIN_DB: f32 = -24.0;
pub const GR_METER_MAX_DB: f32 = 0.0;
pub const GR_PEAK_HOLD_TIME_SECS: f32 = 0.85;
pub const GR_PEAK_HOLD_DECAY_DB_PER_SEC: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelGrTelemetry {
    pub track_id: TrackId,
    pub has_compressor: bool,
    pub compressor_bypassed: bool,
    pub reduction_db: f32,
    pub peak_hold_db: f32,
}

impl ChannelGrTelemetry {
    pub const fn idle(track_id: TrackId) -> Self {
        Self {
            track_id,
            has_compressor: false,
            compressor_bypassed: false,
            reduction_db: 0.0,
            peak_hold_db: 0.0,
        }
    }

    pub fn active(track_id: TrackId, reduction_db: f32, peak_hold_db: f32) -> Self {
        let current = sanitize_gr_db(reduction_db);
        let peak = sanitize_gr_db(peak_hold_db).min(current);
        Self {
            track_id,
            has_compressor: true,
            compressor_bypassed: false,
            reduction_db: current,
            peak_hold_db: peak,
        }
    }

    pub fn from_track(track: &Track, reduction_db: f32, peak_hold_db: f32) -> Self {
        let (has_compressor, compressor_bypassed) = track_has_active_compressor(track);
        if !has_compressor || compressor_bypassed {
            return Self {
                track_id: track.id,
                has_compressor,
                compressor_bypassed,
                reduction_db: 0.0,
                peak_hold_db: 0.0,
            };
        }
        let current = sanitize_gr_db(reduction_db);
        let peak = sanitize_gr_db(peak_hold_db).min(current);
        Self {
            track_id: track.id,
            has_compressor: true,
            compressor_bypassed: false,
            reduction_db: current,
            peak_hold_db: peak,
        }
    }

    pub const fn is_active(&self) -> bool {
        self.has_compressor && !self.compressor_bypassed
    }

    pub fn clamped_reduction_db(&self) -> f32 {
        if !self.is_active() {
            return 0.0;
        }
        sanitize_gr_db(self.reduction_db)
    }

    pub fn clamped_peak_hold_db(&self) -> f32 {
        if !self.is_active() {
            return 0.0;
        }
        sanitize_gr_db(self.peak_hold_db).min(self.clamped_reduction_db())
    }

    pub fn readout_text(&self) -> String {
        format_gr_readout(
            self.clamped_reduction_db(),
            self.has_compressor,
            self.compressor_bypassed,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GrPeakHoldState {
    pub current_db: f32,
    pub peak_hold_db: f32,
    pub hold_timer_secs: f32,
}

impl GrPeakHoldState {
    pub fn update(&mut self, sample_db: f32, dt_secs: f32) {
        let clamped = sanitize_gr_db(sample_db);
        self.current_db = clamped;
        let dt = if dt_secs.is_finite() {
            dt_secs.max(0.0)
        } else {
            0.0
        };
        if clamped <= self.peak_hold_db {
            self.peak_hold_db = clamped;
            self.hold_timer_secs = GR_PEAK_HOLD_TIME_SECS;
        } else if self.hold_timer_secs > 0.0 {
            self.hold_timer_secs = (self.hold_timer_secs - dt).max(0.0);
        } else {
            self.peak_hold_db =
                (self.peak_hold_db + GR_PEAK_HOLD_DECAY_DB_PER_SEC * dt).min(clamped);
        }
    }

    pub fn reset(&mut self) {
        self.current_db = 0.0;
        self.peak_hold_db = 0.0;
        self.hold_timer_secs = 0.0;
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MixerGrTelemetryMap {
    channels: BTreeMap<TrackId, ChannelGrTelemetry>,
    holds: BTreeMap<TrackId, GrPeakHoldState>,
}

impl MixerGrTelemetryMap {
    pub fn set_channel(&mut self, telemetry: ChannelGrTelemetry) {
        let hold = self.holds.entry(telemetry.track_id).or_default();
        hold.current_db = telemetry.clamped_reduction_db();
        hold.peak_hold_db = telemetry.clamped_peak_hold_db();
        self.channels.insert(telemetry.track_id, telemetry);
    }

    pub fn update_from_sample(
        &mut self,
        track: &Track,
        sample_reduction_db: f32,
        dt_secs: f32,
    ) -> ChannelGrTelemetry {
        let (has_compressor, compressor_bypassed) = track_has_active_compressor(track);
        let hold = self.holds.entry(track.id).or_default();
        if !has_compressor || compressor_bypassed {
            hold.reset();
            let telemetry = ChannelGrTelemetry {
                track_id: track.id,
                has_compressor,
                compressor_bypassed,
                reduction_db: 0.0,
                peak_hold_db: 0.0,
            };
            self.channels.insert(track.id, telemetry);
            return telemetry;
        }
        hold.update(sample_reduction_db, dt_secs);
        let telemetry = ChannelGrTelemetry::active(track.id, hold.current_db, hold.peak_hold_db);
        self.channels.insert(track.id, telemetry);
        telemetry
    }

    pub fn resolve_for_track(&self, track: &Track) -> ChannelGrTelemetry {
        if let Some(&stored) = self.channels.get(&track.id) {
            let (has_compressor, compressor_bypassed) = track_has_active_compressor(track);
            if !has_compressor || compressor_bypassed {
                return ChannelGrTelemetry {
                    track_id: track.id,
                    has_compressor,
                    compressor_bypassed,
                    reduction_db: 0.0,
                    peak_hold_db: 0.0,
                };
            }
            return ChannelGrTelemetry::active(track.id, stored.reduction_db, stored.peak_hold_db);
        }
        ChannelGrTelemetry::from_track(track, 0.0, 0.0)
    }
}

pub fn sanitize_gr_db(reduction_db: f32) -> f32 {
    if !reduction_db.is_finite() {
        return 0.0;
    }
    reduction_db.clamp(GR_METER_MIN_DB, GR_METER_MAX_DB)
}

pub fn gr_db_to_norm(reduction_db: f32) -> f32 {
    let clamped = sanitize_gr_db(reduction_db);
    ((GR_METER_MAX_DB - clamped) / (GR_METER_MAX_DB - GR_METER_MIN_DB)).clamp(0.0, 1.0)
}

pub fn gr_amber_fill_color(is_dark: bool, intense: bool) -> Draw2dColor {
    match (is_dark, intense) {
        (true, false) => Draw2dColor::Rgba([245, 158, 11, 240]),
        (true, true) => Draw2dColor::Rgba([234, 88, 12, 250]),
        (false, false) => Draw2dColor::Rgba([217, 119, 6, 235]),
        (false, true) => Draw2dColor::Rgba([194, 65, 12, 245]),
    }
}

pub fn gr_idle_track_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([44, 49, 60, 180])
    } else {
        Draw2dColor::Rgba([216, 222, 232, 180])
    }
}

pub fn push_gr_meter_bar_commands(
    cmds: &mut Vec<Draw2dCommand>,
    telemetry: &ChannelGrTelemetry,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    is_dark: bool,
) {
    let active = telemetry.is_active();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, y, width, height),
        radii: [2.0; 4],
        fill: if active {
            Draw2dColor::Token(Token::SURFACE)
        } else {
            gr_idle_track_color(is_dark)
        },
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.75,
        opacity: if active { 1.0 } else { 0.55 },
    });

    for tick_db in [-6.0_f32, -12.0, -18.0] {
        let tick_y = y + height * gr_db_to_norm(tick_db);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x + 1.0, tick_y),
            end: Vec2::new(x + width - 1.0, tick_y),
            color: Draw2dColor::Token(Token::OUTLINE),
            width: 0.75,
            opacity: if active { 0.45 } else { 0.2 },
        });
    }

    if !active {
        return;
    }

    let reduction_norm = gr_db_to_norm(telemetry.clamped_reduction_db());
    if reduction_norm > 0.004 {
        let fill_h = (height * reduction_norm).clamp(2.0, height);
        let split_norm = gr_db_to_norm(-12.0);
        let primary_norm = reduction_norm.min(split_norm);
        if primary_norm > 0.004 {
            let primary_h = (height * primary_norm).clamp(1.5, fill_h);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x + 1.0, y + 1.0, (width - 2.0).max(2.0), primary_h),
                fill: gr_amber_fill_color(is_dark, false),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.94,
            });
        }
        if reduction_norm > split_norm + 0.004 {
            let lower_y = y + height * split_norm;
            let lower_h = ((y + fill_h) - lower_y).max(1.5);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x + 1.0, lower_y, (width - 2.0).max(2.0), lower_h),
                fill: gr_amber_fill_color(is_dark, true),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.96,
            });
        }
    }

    let peak_norm = gr_db_to_norm(telemetry.clamped_peak_hold_db());
    if peak_norm > 0.004 {
        let peak_y = (y + height * peak_norm).clamp(y + 1.0, y + height - 1.5);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x + 0.5, peak_y),
            end: Vec2::new(x + width - 0.5, peak_y),
            color: gr_amber_fill_color(is_dark, true),
            width: 1.75,
            opacity: 1.0,
        });
    }
}

pub fn build_gr_meter_draw_commands(
    telemetry: &ChannelGrTelemetry,
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.max(24.0);
    let h = height.max(36.0);
    let active = telemetry.is_active();
    let mut cmds = Vec::with_capacity(14);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.9,
        opacity: if active { 1.0 } else { 0.65 },
    });

    let readout_h = 14.0;
    let bar_x = 4.0;
    let bar_y = 4.0;
    let bar_w = (w - 8.0).max(8.0);
    let bar_h = (h - readout_h - 8.0).max(16.0);
    push_gr_meter_bar_commands(&mut cmds, telemetry, bar_x, bar_y, bar_w, bar_h, is_dark);

    let text_color = if active {
        gr_amber_fill_color(is_dark, telemetry.clamped_reduction_db() <= -12.0)
    } else {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    };
    cmds.push(
        Draw2dCommand::text(
            Rect::new(2.0, h - readout_h - 1.0, w - 4.0, readout_h),
            telemetry.readout_text(),
            9.5,
            text_color,
        )
        .with_opacity(if active { 0.95 } else { 0.65 }),
    );

    cmds
}
