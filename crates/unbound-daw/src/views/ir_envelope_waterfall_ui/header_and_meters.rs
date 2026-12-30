use unbound_daw_core::convolution_reverb_studio::ConvolutionReverbProjectState;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::ir_envelope_waterfall_ui::copy::{
    COPY_CROSSFADE_LABEL, COPY_DUCKING_GR_LABEL, COPY_METERS_HEADING, COPY_MODE_DUAL_SPLIT,
    COPY_MODE_WATERFALL, COPY_MODE_WAVEFORM, COPY_STATUS_ACTIVE, COPY_STATUS_NORMAL,
    COPY_STATUS_REVERSED, COPY_TOGGLE_DIVIDER, COPY_TOGGLE_REVERSE, COPY_TOPOLOGY_LABEL,
    COPY_VIEW_TITLE, COPY_WET_LEVEL_LABEL, format_db_readout, format_ducking_readout,
    format_ir_frames_readout, topology_short_label,
};
use crate::views::ir_envelope_waterfall_ui::state::{
    IrCanvasLayoutMetrics, IrCanvasViewMode, IrEnvelopeWaterfallViewState,
    MAX_HEADER_AND_METERS_PRIMITIVES, ReverbTelemetrySnapshot,
};
use crate::views::ir_envelope_waterfall_ui::theme_bridge::IrCanvasColors;

const METER_SEGMENTS: usize = 16;

pub fn push_header_and_meters_commands(
    project_state: &ConvolutionReverbProjectState,
    telemetry: &ReverbTelemetrySnapshot,
    ui_state: &IrEnvelopeWaterfallViewState,
    metrics: &IrCanvasLayoutMetrics,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.root_rect,
        radii: [10.0; 4],
        fill: IrCanvasColors::draw2d(colors.canvas_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.header_rect,
        radii: [8.0; 4],
        fill: IrCanvasColors::draw2d(colors.header_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w =
        (metrics.mode_tab_rects[0].origin.x - metrics.header_rect.origin.x - 18.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 12.0,
            metrics.header_rect.origin.y + 13.0,
            title_w,
            20.0,
        ),
        COPY_VIEW_TITLE,
        13.0,
        IrCanvasColors::draw2d(colors.text_primary),
    ));

    let mode_labels = [
        (IrCanvasViewMode::Waterfall3d, COPY_MODE_WATERFALL),
        (IrCanvasViewMode::WaveformEnvelope, COPY_MODE_WAVEFORM),
        (IrCanvasViewMode::DualSplit, COPY_MODE_DUAL_SPLIT),
    ];
    for (idx, (mode, label)) in mode_labels.iter().copied().enumerate() {
        let active = ui_state.mode == mode;
        push_pill_button(metrics.mode_tab_rects[idx], label, active, colors, cmds);
    }

    push_pill_button(
        metrics.reverse_btn_rect,
        COPY_TOGGLE_REVERSE,
        project_state.sculpt.reverse,
        colors,
        cmds,
    );
    push_pill_button(
        metrics.divider_toggle_rect,
        COPY_TOGGLE_DIVIDER,
        ui_state.show_early_late_divider,
        colors,
        cmds,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.preset_badge_rect,
        radii: [6.0; 4],
        fill: IrCanvasColors::draw2d(colors.lcd_bg),
        stroke: IrCanvasColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let status_tag = if project_state.sculpt.reverse {
        COPY_STATUS_REVERSED
    } else {
        COPY_STATUS_NORMAL
    };
    let badge_text = format!(
        "{} · {}",
        topology_short_label(project_state.topology),
        status_tag
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.preset_badge_rect.origin.x + 8.0,
            metrics.preset_badge_rect.origin.y + 6.0,
            (metrics.preset_badge_rect.size.x - 16.0).max(40.0),
            16.0,
        ),
        badge_text,
        10.0,
        IrCanvasColors::draw2d(colors.lcd_digits),
    ));

    push_meter_rail(
        project_state,
        telemetry,
        metrics.meter_rail_rect,
        colors,
        cmds,
    );

    let count = cmds.len().saturating_sub(start_len);
    if count > MAX_HEADER_AND_METERS_PRIMITIVES {
        cmds.truncate(start_len + MAX_HEADER_AND_METERS_PRIMITIVES);
        MAX_HEADER_AND_METERS_PRIMITIVES
    } else {
        count
    }
}

fn push_meter_rail(
    project_state: &ConvolutionReverbProjectState,
    telemetry: &ReverbTelemetrySnapshot,
    rail: Rect,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rail,
        radii: [8.0; 4],
        fill: IrCanvasColors::draw2d(colors.panel_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rail.origin.x + 10.0,
            rail.origin.y + 10.0,
            rail.size.x - 20.0,
            16.0,
        ),
        COPY_METERS_HEADING,
        11.0,
        IrCanvasColors::draw2d(colors.text_primary),
    ));

    let inner_x = rail.origin.x + 10.0;
    let inner_w = (rail.size.x - 20.0).max(60.0);
    let meters_top = rail.origin.y + 34.0;
    let footer_h = 112.0;
    let meters_h = (rail.size.y - 44.0 - footer_h).max(110.0);

    let bar_gap = 8.0;
    let col_w = ((inner_w - bar_gap * 2.0) / 3.0).max(16.0);
    let l_rect = Rect::new(inner_x, meters_top + 16.0, col_w, meters_h - 36.0);
    let r_rect = Rect::new(
        inner_x + col_w + bar_gap,
        meters_top + 16.0,
        col_w,
        meters_h - 36.0,
    );
    let gr_rect = Rect::new(
        inner_x + (col_w + bar_gap) * 2.0,
        meters_top + 16.0,
        col_w,
        meters_h - 36.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, meters_top, col_w * 2.0 + bar_gap, 14.0),
        COPY_WET_LEVEL_LABEL,
        9.5,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(gr_rect.origin.x - 4.0, meters_top, col_w + 8.0, 14.0),
        COPY_DUCKING_GR_LABEL,
        9.5,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));

    push_segmented_level_meter(
        l_rect,
        db_to_meter_norm(telemetry.wet_peak_l_db),
        colors,
        cmds,
    );
    push_segmented_level_meter(
        r_rect,
        db_to_meter_norm(telemetry.wet_peak_r_db),
        colors,
        cmds,
    );
    push_ducking_reduction_meter(gr_rect, telemetry.ducking_gain_reduction_db, colors, cmds);

    let readout_y = l_rect.origin.y + l_rect.size.y + 4.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, readout_y, col_w * 2.0 + bar_gap, 14.0),
        format_db_readout(telemetry.wet_peak_l_db.max(telemetry.wet_peak_r_db)),
        9.0,
        IrCanvasColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(gr_rect.origin.x - 4.0, readout_y, col_w + 8.0, 14.0),
        format_ducking_readout(telemetry.ducking_gain_reduction_db),
        9.0,
        IrCanvasColors::draw2d(colors.ducking_bar),
    ));

    let card_y = rail.origin.y + rail.size.y - footer_h - 6.0;
    let card_rect = Rect::new(inner_x, card_y, inner_w, footer_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card_rect,
        radii: [6.0; 4],
        fill: IrCanvasColors::draw2d(colors.card_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 8.0,
            card_rect.origin.y + 8.0,
            card_rect.size.x - 16.0,
            14.0,
        ),
        COPY_CROSSFADE_LABEL,
        9.5,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));

    let xfade_track = Rect::new(
        card_rect.origin.x + 8.0,
        card_rect.origin.y + 25.0,
        card_rect.size.x - 16.0,
        8.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: xfade_track,
        radii: [4.0; 4],
        fill: IrCanvasColors::draw2d(colors.meter_track_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let xfade_norm = if telemetry.active_crossfade_norm.is_finite() {
        telemetry.active_crossfade_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if xfade_norm > 0.01 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                xfade_track.origin.x,
                xfade_track.origin.y,
                (xfade_track.size.x * xfade_norm).max(4.0),
                xfade_track.size.y,
            ),
            radii: [4.0; 4],
            fill: IrCanvasColors::draw2d(colors.accent_primary),
            stroke: IrCanvasColors::draw2d(colors.accent_primary),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 8.0,
            card_rect.origin.y + 42.0,
            card_rect.size.x - 16.0,
            14.0,
        ),
        COPY_TOPOLOGY_LABEL,
        9.5,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 8.0,
            card_rect.origin.y + 58.0,
            card_rect.size.x - 16.0,
            15.0,
        ),
        topology_short_label(project_state.topology),
        9.5,
        IrCanvasColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 8.0,
            card_rect.origin.y + 76.0,
            card_rect.size.x - 16.0,
            14.0,
        ),
        format_ir_frames_readout(
            telemetry.active_ir_frames,
            project_state.modulation.dry_wet_pct,
        ),
        9.0,
        IrCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card_rect.origin.x + 8.0,
            card_rect.origin.y + 92.0,
            card_rect.size.x - 16.0,
            14.0,
        ),
        COPY_STATUS_ACTIVE,
        9.0,
        IrCanvasColors::draw2d(colors.status_success),
    ));
}

fn push_segmented_level_meter(
    rect: Rect,
    norm: f32,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: IrCanvasColors::draw2d(colors.meter_track_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 3.0;
    let inner_x = rect.origin.x + pad;
    let inner_w = (rect.size.x - pad * 2.0).max(4.0);
    let inner_h = (rect.size.y - pad * 2.0).max(16.0);
    let gap = 2.0;
    let seg_h =
        ((inner_h - gap * ((METER_SEGMENTS - 1) as f32)) / (METER_SEGMENTS as f32)).max(2.0);
    let lit_count =
        ((norm.clamp(0.0, 1.0) * (METER_SEGMENTS as f32)).round() as usize).min(METER_SEGMENTS);

    for seg in 0..METER_SEGMENTS {
        let seg_y = rect.origin.y + rect.size.y - pad - seg_h - (seg as f32) * (seg_h + gap);
        let lit = seg < lit_count;
        let fill = if !lit {
            colors.meter_segment_off
        } else if seg >= METER_SEGMENTS - 3 {
            colors.meter_red
        } else if seg >= METER_SEGMENTS - 6 {
            colors.meter_yellow
        } else {
            colors.meter_green
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(inner_x, seg_y, inner_w, seg_h),
            fill: IrCanvasColors::draw2d(fill),
            stroke: IrCanvasColors::draw2d(fill),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    if lit_count > 0 {
        let peak_y =
            rect.origin.y + rect.size.y - pad - ((lit_count as f32) * (seg_h + gap)).min(inner_h);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(inner_x, peak_y),
            end: Vec2::new(inner_x + inner_w, peak_y),
            color: IrCanvasColors::draw2d(colors.meter_peak_hold),
            width: 1.5,
            opacity: 1.0,
        });
    }
}

fn push_ducking_reduction_meter(
    rect: Rect,
    reduction_db: f32,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: IrCanvasColors::draw2d(colors.meter_track_bg),
        stroke: IrCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let safe_db = if reduction_db.is_finite() {
        reduction_db.abs().clamp(0.0, 24.0)
    } else {
        0.0
    };
    let frac = (safe_db / 24.0).clamp(0.0, 1.0);
    if frac > 0.01 {
        let pad = 3.0;
        let fill_h = ((rect.size.y - pad * 2.0) * frac).max(3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + pad,
                rect.origin.y + pad,
                (rect.size.x - pad * 2.0).max(4.0),
                fill_h,
            ),
            radii: [2.0; 4],
            fill: IrCanvasColors::draw2d(colors.ducking_bar),
            stroke: IrCanvasColors::draw2d(colors.ducking_bar),
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
}

fn push_pill_button(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &IrCanvasColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.focus_ring
    } else {
        colors.border_strong
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: IrCanvasColors::draw2d(fill),
        stroke: IrCanvasColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 6.0,
            (rect.size.x - 16.0).max(24.0),
            16.0,
        ),
        label,
        10.5,
        IrCanvasColors::draw2d(text_color),
    ));
}

#[must_use]
fn db_to_meter_norm(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    ((db.clamp(-60.0, 0.0) + 60.0) / 60.0).clamp(0.0, 1.0)
}
