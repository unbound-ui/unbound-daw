use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_waveform_ui::copy::{
    COPY_BAND_HIGH, COPY_BAND_LOW, COPY_BAND_MID, COPY_BLEED_CONFIDENCE_LABEL,
    COPY_BLEED_FLOOR_LABEL, COPY_BLEED_REJECTION_LABEL, COPY_BLEED_STATUS_GATING,
    COPY_BLEED_STATUS_OFF, COPY_BLEED_STATUS_STANDBY, COPY_BLEED_TITLE, COPY_PHASE_AXIS_NEG,
    COPY_PHASE_AXIS_POS, COPY_PHASE_AXIS_ZERO, COPY_PHASE_CORRELATION_LABEL, COPY_PHASE_MODE_LABEL,
    COPY_PHASE_TITLE, COPY_SUBSAMPLE_ALIGN_LABEL, format_band_readout_zh, format_correlation_zh,
    format_db_zh, format_percent_zh, format_subsample_delay_zh,
};
use crate::views::drum_trigger_waveform_ui::state::{
    BLEED_PHASE_METERS_MAX_PRIMITIVES, BleedBandMeterVm, DrumTriggerWaveformLayout,
    DrumTriggerWaveformUiState, MIN_DB_FLOOR, PhaseLockStateVm,
};
use crate::views::drum_trigger_waveform_ui::theme_bridge::DrumTriggerWaveformColors;

const SPECTRUM_SEGMENTS: usize = 14;

pub fn push_bleed_and_phase_meters_commands(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    push_bleed_spectrum_panel(state, layout, colors, cmds);
    push_phase_correlation_panel(state, layout, colors, cmds);

    let produced = cmds.len().saturating_sub(start_len);
    if produced > BLEED_PHASE_METERS_MAX_PRIMITIVES {
        cmds.truncate(start_len + BLEED_PHASE_METERS_MAX_PRIMITIVES);
        BLEED_PHASE_METERS_MAX_PRIMITIVES
    } else {
        produced
    }
}

fn push_bleed_spectrum_panel(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let panel = layout.bleed_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.panel_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 11.0, 170.0, 18.0),
        COPY_BLEED_TITLE,
        13.0,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    let (status_label, status_color, status_bg) = if !state.bleed.enabled {
        (COPY_BLEED_STATUS_OFF, colors.text_secondary, colors.card_bg)
    } else if state.bleed.overall_attenuation_db <= -3.0 {
        (
            COPY_BLEED_STATUS_GATING,
            colors.status_warning,
            colors.status_warning_soft,
        )
    } else {
        (
            COPY_BLEED_STATUS_STANDBY,
            colors.status_success,
            colors.status_success_soft,
        )
    };

    let badge_w = 88.0;
    let badge_rect = Rect::new(
        panel.origin.x + panel.size.x - badge_w - 12.0,
        panel.origin.y + 9.0,
        badge_w,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [11.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(status_bg),
        stroke: DrumTriggerWaveformColors::draw2d(status_color),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 4.0,
            badge_w - 20.0,
            13.0,
        ),
        status_label,
        9.5,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    let bands: [(&str, BleedBandMeterVm, _); 3] = [
        (COPY_BAND_LOW, state.bleed.low_band, colors.band_low),
        (COPY_BAND_MID, state.bleed.mid_band, colors.band_mid),
        (COPY_BAND_HIGH, state.bleed.high_band, colors.band_high),
    ];
    let bands_top = panel.origin.y + 42.0;
    let summary_h = 56.0;
    let avail_h = (panel.size.y - 42.0 - summary_h - 14.0).max(96.0);
    let row_h = (avail_h / 3.0).min(68.0);

    for (idx, (label, meter, band_color)) in bands.into_iter().enumerate() {
        let row_y = bands_top + idx as f32 * row_h;
        let row_x = panel.origin.x + 14.0;
        let row_w = panel.size.x - 28.0;

        cmds.push(Draw2dCommand::text(
            Rect::new(row_x, row_y, row_w * 0.56, 13.0),
            label,
            10.0,
            DrumTriggerWaveformColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(row_x, row_y + 15.0, row_w, 12.0),
            format_band_readout_zh(meter.energy_db, meter.attenuation_db),
            9.0,
            DrumTriggerWaveformColors::draw2d(colors.text_secondary),
        ));

        let bar_y = row_y + 30.0;
        let bar_h = 13.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(row_x, bar_y, row_w, bar_h),
            radii: [3.0; 4],
            fill: DrumTriggerWaveformColors::draw2d(colors.meter_track_bg),
            stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let energy_norm = db_to_norm(meter.energy_db);
        let active_segs = (energy_norm * SPECTRUM_SEGMENTS as f32).round() as usize;
        let seg_gap = 2.0;
        let inner_w = (row_w - 4.0).max(20.0);
        let seg_w = ((inner_w - seg_gap * (SPECTRUM_SEGMENTS as f32 - 1.0))
            / SPECTRUM_SEGMENTS as f32)
            .max(2.0);
        for seg in 0..SPECTRUM_SEGMENTS {
            let sx = row_x + 2.0 + seg as f32 * (seg_w + seg_gap);
            let lit = seg < active_segs;
            let fill = if lit {
                if state.bleed.enabled {
                    band_color
                } else {
                    colors.text_disabled
                }
            } else {
                colors.meter_segment_off
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(sx, bar_y + 2.0, seg_w, bar_h - 4.0),
                fill: DrumTriggerWaveformColors::draw2d(fill),
                stroke: DrumTriggerWaveformColors::draw2d(fill),
                stroke_width: 0.0,
                opacity: if lit { 0.94 } else { 0.55 },
            });
        }

        let floor_x = row_x + 2.0 + db_to_norm(meter.bleed_floor_db) * inner_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(floor_x, bar_y - 2.0),
            end: Vec2::new(floor_x, bar_y + bar_h + 2.0),
            color: DrumTriggerWaveformColors::draw2d(colors.threshold_line),
            width: 1.8,
            opacity: 0.95,
        });
    }

    let summary_y = panel.origin.y + panel.size.y - summary_h - 10.0;
    let card_gap = 6.0;
    let card_w = (panel.size.x - 28.0 - card_gap * 2.0) / 3.0;
    let summary_items: [(&str, String); 3] = [
        (
            COPY_BLEED_FLOOR_LABEL,
            format_db_zh(state.bleed.sidechain_floor_db),
        ),
        (
            COPY_BLEED_REJECTION_LABEL,
            format_db_zh(state.bleed.overall_attenuation_db),
        ),
        (
            COPY_BLEED_CONFIDENCE_LABEL,
            format_percent_zh(state.bleed.rejection_confidence),
        ),
    ];
    for (idx, (label, value)) in summary_items.into_iter().enumerate() {
        let cx = panel.origin.x + 14.0 + idx as f32 * (card_w + card_gap);
        let rect = Rect::new(cx, summary_y, card_w, 48.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: DrumTriggerWaveformColors::draw2d(colors.card_bg),
            stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 7.0,
                rect.origin.y + 7.0,
                rect.size.x - 14.0,
                12.0,
            ),
            label,
            9.0,
            DrumTriggerWaveformColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 7.0,
                rect.origin.y + 24.0,
                rect.size.x - 14.0,
                15.0,
            ),
            value,
            10.5,
            DrumTriggerWaveformColors::draw2d(colors.text_primary),
        ));
    }
}

fn push_phase_correlation_panel(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let panel = layout.phase_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.panel_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 11.0, 160.0, 18.0),
        COPY_PHASE_TITLE,
        13.0,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    let (lock_stroke, lock_bg) = match state.phase.lock_state {
        PhaseLockStateVm::Locked => (colors.status_success, colors.status_success_soft),
        PhaseLockStateVm::Tracking => (colors.accent_primary, colors.selection_fill),
        PhaseLockStateVm::InvertedWarning => (colors.status_error, colors.status_error_soft),
        PhaseLockStateVm::Bypassed => (colors.border_strong, colors.card_bg),
    };
    let badge_w = 92.0;
    let badge_rect = Rect::new(
        panel.origin.x + panel.size.x - badge_w - 12.0,
        panel.origin.y + 9.0,
        badge_w,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [11.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(lock_bg),
        stroke: DrumTriggerWaveformColors::draw2d(lock_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 4.0,
            badge_w - 20.0,
            13.0,
        ),
        state.phase.lock_state.label_zh(),
        9.5,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    let bar = layout.phase_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [5.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.meter_track_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_x = bar.origin.x + bar.size.x * 0.5;
    let corr = if state.phase.correlation.is_finite() {
        state.phase.correlation.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let needle_x = center_x + corr * (bar.size.x * 0.5 - 3.0);
    let fill_color = colors.correlation_color(corr);
    let (fill_x, fill_w) = if corr >= 0.0 {
        (center_x, (needle_x - center_x).max(2.0))
    } else {
        (needle_x, (center_x - needle_x).max(2.0))
    };

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(fill_x, bar.origin.y + 3.0, fill_w, bar.size.y - 6.0),
        fill: DrumTriggerWaveformColors::draw2d(fill_color.with_alpha(200)),
        stroke: DrumTriggerWaveformColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 0.92,
    });

    let tick_fracs: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
    for frac in tick_fracs {
        let tx = bar.origin.x + frac * bar.size.x;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tx, bar.origin.y + 1.0),
            end: Vec2::new(tx, bar.origin.y + bar.size.y - 1.0),
            color: DrumTriggerWaveformColors::draw2d(colors.grid_major),
            width: if (frac - 0.5).abs() < 0.01 { 1.4 } else { 0.8 },
            opacity: 0.75,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(needle_x, bar.origin.y - 3.0),
        end: Vec2::new(needle_x, bar.origin.y + bar.size.y + 3.0),
        color: DrumTriggerWaveformColors::draw2d(colors.text_primary),
        width: 2.2,
        opacity: 1.0,
    });

    let axis_y = bar.origin.y + bar.size.y + 5.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x, axis_y, 70.0, 12.0),
        format!("-1.0 {COPY_PHASE_AXIS_NEG}"),
        9.0,
        DrumTriggerWaveformColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center_x - 24.0, axis_y, 52.0, 12.0),
        format!("0.0 {COPY_PHASE_AXIS_ZERO}"),
        9.0,
        DrumTriggerWaveformColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + bar.size.x - 66.0, axis_y, 68.0, 12.0),
        format!("+1.0 {COPY_PHASE_AXIS_POS}"),
        9.0,
        DrumTriggerWaveformColors::draw2d(colors.scale_text),
    ));

    let cards_top = axis_y + 20.0;
    let card_w = (panel.size.x - 36.0) * 0.5;
    let top_row_h = 46.0;

    let corr_rect = Rect::new(panel.origin.x + 14.0, cards_top, card_w, top_row_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: corr_rect,
        radii: [6.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.card_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            corr_rect.origin.x + 9.0,
            corr_rect.origin.y + 6.0,
            card_w - 18.0,
            12.0,
        ),
        COPY_PHASE_CORRELATION_LABEL,
        9.5,
        DrumTriggerWaveformColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            corr_rect.origin.x + 9.0,
            corr_rect.origin.y + 22.0,
            card_w - 18.0,
            16.0,
        ),
        format_correlation_zh(corr),
        12.5,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    let mode_rect = Rect::new(
        corr_rect.origin.x + card_w + 8.0,
        cards_top,
        card_w,
        top_row_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mode_rect,
        radii: [6.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.card_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mode_rect.origin.x + 9.0,
            mode_rect.origin.y + 6.0,
            card_w - 18.0,
            12.0,
        ),
        COPY_PHASE_MODE_LABEL,
        9.5,
        DrumTriggerWaveformColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mode_rect.origin.x + 9.0,
            mode_rect.origin.y + 23.0,
            card_w - 18.0,
            15.0,
        ),
        state.phase.mode.label_zh(),
        11.0,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    let delay_y = cards_top + top_row_h + 8.0;
    let delay_h = (panel.origin.y + panel.size.y - delay_y - 10.0).clamp(40.0, 52.0);
    let delay_rect = Rect::new(panel.origin.x + 14.0, delay_y, panel.size.x - 28.0, delay_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: delay_rect,
        radii: [6.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.card_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            delay_rect.origin.x + 10.0,
            delay_rect.origin.y + 6.0,
            delay_rect.size.x - 20.0,
            12.0,
        ),
        COPY_SUBSAMPLE_ALIGN_LABEL,
        9.5,
        DrumTriggerWaveformColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            delay_rect.origin.x + 10.0,
            delay_rect.origin.y + 22.0,
            delay_rect.size.x - 20.0,
            16.0,
        ),
        format_subsample_delay_zh(state.phase.delay_ms, state.phase.delay_samples),
        11.5,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));
}

#[must_use]
fn db_to_norm(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    ((db.clamp(MIN_DB_FLOOR, 0.0) - MIN_DB_FLOOR) / -MIN_DB_FLOOR).clamp(0.0, 1.0)
}
