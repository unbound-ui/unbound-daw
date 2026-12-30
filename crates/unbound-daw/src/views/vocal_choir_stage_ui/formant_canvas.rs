use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::vocal_choir_stage_ui::copy::{
    COPY_BREATH_FLOOR_LABEL, COPY_FORMANT_DRY_LEGEND, COPY_FORMANT_EMPTY_VOICE,
    COPY_FORMANT_SHIFT_LABEL, COPY_FORMANT_SHIFTED_LEGEND, COPY_FORMANT_TITLE,
    COPY_LEAD_PASSTHROUGH_OFF, COPY_LEAD_PASSTHROUGH_ON, COPY_PROTECTION_BYPASSING,
    COPY_PROTECTION_OFF, COPY_PROTECTION_ON, COPY_PROTECTION_TITLE, COPY_SIBILANCE_ACTIVITY_LABEL,
    COPY_THROAT_RATIO_LABEL, COPY_UNVOICED_DRY_LABEL, format_db_zh, format_formant_shift_zh,
    format_percent_zh, format_throat_ratio_zh,
};
use crate::views::vocal_choir_stage_ui::state::{
    FORMANT_CURVE_MAX_PRIMITIVES, FORMANT_ENVELOPE_BINS, PROTECTION_PANEL_MAX_PRIMITIVES,
    VocalChoirStageLayout, VocalChoirStageUiState,
};
use crate::views::vocal_choir_stage_ui::theme_bridge::VocalChoirStageColors;

pub fn push_formant_canvas_commands(
    state: &VocalChoirStageUiState,
    layout: &VocalChoirStageLayout,
    colors: &VocalChoirStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.formant_panel_rect;
    let plot = layout.formant_plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.panel_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 12.0, 180.0, 18.0),
        COPY_FORMANT_TITLE,
        13.0,
        VocalChoirStageColors::draw2d(colors.text_primary),
    ));

    let legend_y = panel.origin.y + 14.0;
    let dry_swatch_x = panel.origin.x + panel.size.x - 196.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(dry_swatch_x, legend_y + 3.0, 12.0, 6.0),
        radii: [3.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.dry_curve),
        stroke: VocalChoirStageColors::draw2d(colors.dry_curve),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(dry_swatch_x + 16.0, legend_y, 68.0, 14.0),
        COPY_FORMANT_DRY_LEGEND,
        10.0,
        VocalChoirStageColors::draw2d(colors.text_secondary),
    ));

    let shift_swatch_x = dry_swatch_x + 92.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(shift_swatch_x, legend_y + 3.0, 12.0, 6.0),
        radii: [3.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.shifted_curve),
        stroke: VocalChoirStageColors::draw2d(colors.shifted_curve),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(shift_swatch_x + 16.0, legend_y, 68.0, 14.0),
        COPY_FORMANT_SHIFTED_LEGEND,
        10.0,
        VocalChoirStageColors::draw2d(colors.text_primary),
    ));

    let readout_rect = Rect::new(
        panel.origin.x + 14.0,
        panel.origin.y + 36.0,
        panel.size.x - 28.0,
        28.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: readout_rect,
        radii: [6.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.card_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if let Some(voice) = state.selected_voice() {
        let info = format!(
            "当前声部：{}（声部 {}） · {}：{} · {}：{}",
            voice.name_zh,
            voice.slot + 1,
            COPY_FORMANT_SHIFT_LABEL,
            format_formant_shift_zh(voice.formant_shift_semitones),
            COPY_THROAT_RATIO_LABEL,
            format_throat_ratio_zh(voice.throat_length_ratio),
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                readout_rect.origin.x + 10.0,
                readout_rect.origin.y + 6.0,
                readout_rect.size.x - 20.0,
                16.0,
            ),
            info,
            10.5,
            VocalChoirStageColors::draw2d(colors.text_primary),
        ));
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                readout_rect.origin.x + 10.0,
                readout_rect.origin.y + 6.0,
                readout_rect.size.x - 20.0,
                16.0,
            ),
            COPY_FORMANT_EMPTY_VOICE,
            10.5,
            VocalChoirStageColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.plot_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let db_labels: [(f32, &str); 4] = [(0.08, "0 dB"), (0.36, "-12"), (0.64, "-24"), (0.92, "-36")];
    for (norm_y, label) in db_labels {
        let y = plot.origin.y + plot.size.y * norm_y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, y),
            end: Vec2::new(plot.origin.x + plot.size.x, y),
            color: VocalChoirStageColors::draw2d(colors.grid_minor),
            width: 0.9,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 10.0, y - 6.0, 34.0, 12.0),
            label,
            9.0,
            VocalChoirStageColors::draw2d(colors.text_secondary),
        ));
    }

    let freq_labels: [(f32, &str); 6] = [
        (0.05, "200 Hz"),
        (0.22, "500 Hz"),
        (0.41, "1 kHz"),
        (0.60, "2 kHz"),
        (0.79, "4 kHz"),
        (0.95, "8 kHz"),
    ];
    for (norm_x, label) in freq_labels {
        let x = plot.origin.x + plot.size.x * norm_x;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: VocalChoirStageColors::draw2d(colors.grid_minor),
            width: 0.9,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x - 18.0, plot.origin.y + plot.size.y + 6.0, 42.0, 12.0),
            label,
            9.0,
            VocalChoirStageColors::draw2d(colors.text_secondary),
        ));
    }

    let mut dry_points = Vec::with_capacity(FORMANT_ENVELOPE_BINS);
    let mut shifted_points = Vec::with_capacity(FORMANT_ENVELOPE_BINS);
    let denom = (FORMANT_ENVELOPE_BINS.saturating_sub(1)).max(1) as f32;

    for idx in 0..FORMANT_ENVELOPE_BINS {
        let t = idx as f32 / denom;
        let x = plot.origin.x + t * plot.size.x;
        let dry_v = state.dry_formant_env[idx].clamp(0.0, 1.0);
        let shift_v = state.shifted_formant_env[idx].clamp(0.0, 1.0);
        let dry_y = plot.origin.y + plot.size.y * (0.94 - dry_v * 0.84);
        let shift_y = plot.origin.y + plot.size.y * (0.94 - shift_v * 0.84);
        dry_points.push(Vec2::new(x, dry_y));
        shifted_points.push(Vec2::new(x, shift_y));

        if idx % 2 == 0 {
            let top = dry_y.min(shift_y);
            let h = (dry_y - shift_y).abs().max(1.5);
            let band_color = if shift_v >= dry_v {
                colors.shifted_curve.with_alpha(52)
            } else {
                colors.dry_curve.with_alpha(44)
            };
            let bar_w = (plot.size.x / 34.0).max(2.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x - bar_w * 0.5, top, bar_w, h),
                fill: VocalChoirStageColors::draw2d(band_color),
                stroke: VocalChoirStageColors::draw2d(band_color),
                stroke_width: 0.0,
                opacity: 0.72,
            });
        }
    }

    cmds.push(Draw2dCommand::Polyline {
        points: dry_points,
        color: VocalChoirStageColors::draw2d(colors.dry_curve),
        width: 2.0,
        closed: false,
        opacity: 0.88,
    });
    cmds.push(Draw2dCommand::Polyline {
        points: shifted_points.clone(),
        color: VocalChoirStageColors::draw2d(colors.shifted_curve),
        width: 2.5,
        closed: false,
        opacity: 1.0,
    });

    let formant_windows: [(usize, usize, &str); 3] =
        [(4, 20, "F1"), (20, 40, "F2"), (40, 58, "F3")];
    for (start_bin, end_bin, tag) in formant_windows {
        let mut peak_idx = start_bin;
        let mut peak_val = -1.0_f32;
        for (idx, &v) in state
            .shifted_formant_env
            .iter()
            .enumerate()
            .take(end_bin.min(FORMANT_ENVELOPE_BINS))
            .skip(start_bin)
        {
            if v > peak_val {
                peak_val = v;
                peak_idx = idx;
            }
        }
        if let Some(&pt) = shifted_points.get(peak_idx) {
            cmds.push(Draw2dCommand::Circle {
                center: pt,
                radius: 4.0,
                fill: VocalChoirStageColors::draw2d(colors.shifted_curve),
                stroke: VocalChoirStageColors::draw2d(colors.text_on_accent),
                stroke_width: 1.1,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    pt.x - 9.0,
                    (pt.y - 16.0).max(plot.origin.y + 2.0),
                    22.0,
                    12.0,
                ),
                tag,
                9.0,
                VocalChoirStageColors::draw2d(colors.text_primary),
            ));
        }
    }

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > FORMANT_CURVE_MAX_PRIMITIVES {
        cmds.truncate(start_len + FORMANT_CURVE_MAX_PRIMITIVES);
        FORMANT_CURVE_MAX_PRIMITIVES
    } else {
        drawn
    }
}

pub fn push_protection_panel_commands(
    state: &VocalChoirStageUiState,
    layout: &VocalChoirStageLayout,
    colors: &VocalChoirStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.protection_panel_rect;
    let prot = state.protection;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.panel_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_norm = if prot.enabled && prot.sibilance_bypass_active.is_finite() {
        prot.sibilance_bypass_active.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let is_bypassing =
        prot.enabled && active_norm >= prot.sibilance_threshold_norm.clamp(0.05, 0.95);

    let led_color = if !prot.enabled {
        colors.text_disabled
    } else if is_bypassing {
        colors.status_warning
    } else {
        colors.status_success
    };
    let led_center = Vec2::new(panel.origin.x + 22.0, panel.origin.y + 24.0);
    cmds.push(Draw2dCommand::Circle {
        center: led_center,
        radius: 9.0,
        fill: VocalChoirStageColors::draw2d(led_color.with_alpha(48)),
        stroke: VocalChoirStageColors::draw2d(led_color),
        stroke_width: 1.0,
        opacity: if prot.enabled { 0.85 } else { 0.35 },
    });
    cmds.push(Draw2dCommand::Circle {
        center: led_center,
        radius: 5.0,
        fill: VocalChoirStageColors::draw2d(led_color),
        stroke: VocalChoirStageColors::draw2d(colors.border_strong),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 38.0, panel.origin.y + 15.0, 160.0, 18.0),
        COPY_PROTECTION_TITLE,
        13.0,
        VocalChoirStageColors::draw2d(colors.text_primary),
    ));

    let status_text = if !prot.enabled {
        COPY_PROTECTION_OFF
    } else if is_bypassing {
        COPY_PROTECTION_BYPASSING
    } else {
        COPY_PROTECTION_ON
    };
    let toggle = layout.protection_toggle_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: toggle,
        radii: [12.0; 4],
        fill: VocalChoirStageColors::draw2d(if !prot.enabled {
            colors.card_bg
        } else if is_bypassing {
            colors.status_warning_soft
        } else {
            colors.selection_fill
        }),
        stroke: VocalChoirStageColors::draw2d(led_color),
        stroke_width: 1.1,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            toggle.origin.x + 10.0,
            toggle.origin.y + 5.0,
            toggle.size.x - 20.0,
            14.0,
        ),
        status_text,
        10.0,
        VocalChoirStageColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 42.0, 140.0, 13.0),
        COPY_SIBILANCE_ACTIVITY_LABEL,
        10.0,
        VocalChoirStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 62.0,
            panel.origin.y + 42.0,
            48.0,
            13.0,
        ),
        format_percent_zh(active_norm),
        10.5,
        VocalChoirStageColors::draw2d(colors.text_primary),
    ));

    let meter = layout.protection_meter_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter,
        radii: [5.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.meter_track_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let segments = 16usize;
    let seg_gap = 3.0;
    let inner_w = (meter.size.x - 8.0 - seg_gap * (segments as f32 - 1.0)).max(16.0);
    let seg_w = inner_w / segments as f32;
    for idx in 0..segments {
        let seg_norm = (idx as f32 + 0.5) / segments as f32;
        let lit = prot.enabled && seg_norm <= active_norm;
        let seg_x = meter.origin.x + 4.0 + idx as f32 * (seg_w + seg_gap);
        let seg_color = if lit {
            colors.meter_color(seg_norm)
        } else {
            colors.meter_segment_off
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(seg_x, meter.origin.y + 4.0, seg_w, meter.size.y - 8.0),
            radii: [2.0; 4],
            fill: VocalChoirStageColors::draw2d(seg_color),
            stroke: VocalChoirStageColors::draw2d(seg_color),
            stroke_width: 0.0,
            opacity: if lit { 1.0 } else { 0.45 },
        });
    }

    let thresh_x = meter.origin.x
        + 4.0
        + (meter.size.x - 8.0) * prot.sibilance_threshold_norm.clamp(0.05, 0.95);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(thresh_x, meter.origin.y - 2.0),
        end: Vec2::new(thresh_x, meter.origin.y + meter.size.y + 2.0),
        color: VocalChoirStageColors::draw2d(colors.text_primary),
        width: 1.5,
        opacity: 0.85,
    });

    let chips_y = meter.origin.y + meter.size.y + 12.0;
    let chip_gap = 8.0;
    let chip_w = ((panel.size.x - 28.0 - chip_gap * 2.0) / 3.0).max(70.0);
    let chip_h = (panel.origin.y + panel.size.y - chips_y - 10.0).clamp(34.0, 48.0);

    let chip_data = [
        (
            COPY_BREATH_FLOOR_LABEL,
            format_db_zh(prot.breath_floor_dbfs),
        ),
        (
            COPY_UNVOICED_DRY_LABEL,
            format_percent_zh(prot.unvoiced_dry_mix_norm),
        ),
        (
            COPY_PROTECTION_TITLE,
            if prot.lead_dry_passthrough {
                COPY_LEAD_PASSTHROUGH_ON.to_string()
            } else {
                COPY_LEAD_PASSTHROUGH_OFF.to_string()
            },
        ),
    ];

    for (idx, (title, value)) in chip_data.into_iter().enumerate() {
        let cx = panel.origin.x + 14.0 + idx as f32 * (chip_w + chip_gap);
        let rect = Rect::new(cx, chips_y, chip_w, chip_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: VocalChoirStageColors::draw2d(colors.card_bg),
            stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                rect.size.x - 16.0,
                12.0,
            ),
            title,
            9.0,
            VocalChoirStageColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 19.0,
                rect.size.x - 16.0,
                14.0,
            ),
            value,
            10.5,
            VocalChoirStageColors::draw2d(colors.text_primary),
        ));
    }

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > PROTECTION_PANEL_MAX_PRIMITIVES {
        cmds.truncate(start_len + PROTECTION_PANEL_MAX_PRIMITIVES);
        PROTECTION_PANEL_MAX_PRIMITIVES
    } else {
        drawn
    }
}
