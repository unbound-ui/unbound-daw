use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::tape_transport_deck_ui::copy::{
    COPY_CURVE_PANEL_TITLE, COPY_HEAD_BUMP_ACTIVE_LEGEND, COPY_HEAD_BUMP_AXIS_HZ_HIGH,
    COPY_HEAD_BUMP_AXIS_HZ_LOW, COPY_HEAD_BUMP_AXIS_HZ_MID, COPY_HEAD_BUMP_BASELINE_LEGEND,
    COPY_HEAD_BUMP_SUBTITLE, COPY_HEAD_BUMP_TITLE, COPY_HYSTERESIS_AXIS_B, COPY_HYSTERESIS_AXIS_H,
    COPY_HYSTERESIS_KNEE_LABEL, COPY_HYSTERESIS_REMANENCE_LABEL, COPY_HYSTERESIS_TITLE,
    format_drive_bias_zh, format_head_bump_peak_zh, format_remanence_zh,
};
use crate::views::tape_transport_deck_ui::state::{
    HYSTERESIS_CURVE_MAX_PRIMITIVES, TapeFormulaVm, TapeSpeedIps, TapeTransportDeckLayout,
    TapeTransportDeckState,
};
use crate::views::tape_transport_deck_ui::theme_bridge::TapeDeckColors;

pub fn push_hysteresis_curve_panel_commands(
    state: &TapeTransportDeckState,
    layout: &TapeTransportDeckLayout,
    colors: &TapeDeckColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.curve_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: TapeDeckColors::draw2d(colors.panel_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 8.0, 260.0, 16.0),
        COPY_CURVE_PANEL_TITLE,
        13.0,
        TapeDeckColors::draw2d(colors.text_primary),
    ));

    let param_summary = format_drive_bias_zh(state.input_drive_db, state.bias_trim_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 190.0,
            panel.origin.y + 10.0,
            176.0,
            14.0,
        ),
        param_summary,
        10.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));

    push_hysteresis_loop(cmds, layout.hysteresis_plot_rect, state, colors);
    push_head_bump_curve(cmds, layout.head_bump_plot_rect, state, colors);

    let emitted = cmds.len().saturating_sub(start_len);
    if emitted > HYSTERESIS_CURVE_MAX_PRIMITIVES {
        cmds.truncate(start_len + HYSTERESIS_CURVE_MAX_PRIMITIVES);
        return HYSTERESIS_CURVE_MAX_PRIMITIVES;
    }
    emitted
}

fn push_hysteresis_loop(
    cmds: &mut Vec<Draw2dCommand>,
    plot: Rect,
    state: &TapeTransportDeckState,
    colors: &TapeDeckColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [5.0; 4],
        fill: TapeDeckColors::draw2d(colors.plot_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + 10.0, plot.origin.y - 16.0, 140.0, 13.0),
        COPY_HYSTERESIS_TITLE,
        10.5,
        TapeDeckColors::draw2d(colors.text_secondary),
    ));

    let physics = state.formula.physics();
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 138.0,
            plot.origin.y - 16.0,
            132.0,
            13.0,
        ),
        format_remanence_zh(physics.remanence_width, physics.coercivity),
        9.5,
        TapeDeckColors::draw2d(colors.scale_text),
    ));

    let cx = plot.origin.x + plot.size.x * 0.5;
    let cy = plot.origin.y + plot.size.y * 0.5;
    let half_w = plot.size.x * 0.42;
    let half_h = plot.size.y * 0.39;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 10.0, cy),
        end: Vec2::new(plot.origin.x + plot.size.x - 10.0, cy),
        color: TapeDeckColors::draw2d(colors.grid_major),
        width: 1.0,
        opacity: 0.75,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, plot.origin.y + 8.0),
        end: Vec2::new(cx, plot.origin.y + plot.size.y - 8.0),
        color: TapeDeckColors::draw2d(colors.grid_major),
        width: 1.0,
        opacity: 0.75,
    });

    if state.compare_baseline_enabled {
        let base_phys = TapeFormulaVm::Formula456.physics();
        push_bh_polyline(
            cmds,
            cx,
            cy,
            half_w,
            half_h,
            base_phys.saturation_knee,
            base_phys.remanence_width * 0.55,
            1.0,
            colors.curve_baseline,
            1.2,
            0.55,
        );
    }

    let drive_scale = 0.72 + ((state.input_drive_db.clamp(-12.0, 12.0) + 12.0) / 24.0) * 0.55;
    let bias_comp = 1.0 - (state.bias_trim_db.clamp(-3.0, 3.0) / 3.0) * 0.16;
    let effective_rem = (physics.remanence_width * 0.55 * bias_comp).clamp(0.08, 0.42);
    push_bh_polyline(
        cmds,
        cx,
        cy,
        half_w,
        half_h,
        physics.saturation_knee,
        effective_rem,
        drive_scale,
        colors.curve_active,
        2.0,
        0.96,
    );

    let knee_x = cx + half_w * 0.56;
    let knee_y = cy - half_h * (physics.saturation_knee * 1.15).clamp(0.35, 0.92);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(knee_x, knee_y),
        radius: 3.5,
        fill: TapeDeckColors::draw2d(colors.curve_marker),
        stroke: TapeDeckColors::draw2d(colors.plot_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            knee_x - 54.0,
            (knee_y - 16.0).max(plot.origin.y + 4.0),
            56.0,
            12.0,
        ),
        COPY_HYSTERESIS_KNEE_LABEL,
        8.5,
        TapeDeckColors::draw2d(colors.scale_text),
    ));

    let rem_y = cy - half_h * (effective_rem * 1.05).clamp(0.12, 0.45);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - 4.0, rem_y),
        end: Vec2::new(cx + 4.0, rem_y),
        color: TapeDeckColors::draw2d(colors.status_warning),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(cx + 6.0, rem_y - 5.0, 56.0, 12.0),
        COPY_HYSTERESIS_REMANENCE_LABEL,
        8.5,
        TapeDeckColors::draw2d(colors.scale_text),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 58.0,
            plot.origin.y + plot.size.y + 4.0,
            52.0,
            12.0,
        ),
        COPY_HYSTERESIS_AXIS_H,
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + 6.0, plot.origin.y + 4.0, 52.0, 12.0),
        COPY_HYSTERESIS_AXIS_B,
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));
}

#[allow(clippy::too_many_arguments)]
fn push_bh_polyline(
    cmds: &mut Vec<Draw2dCommand>,
    cx: f32,
    cy: f32,
    half_w: f32,
    half_h: f32,
    knee: f32,
    remanence: f32,
    drive_scale: f32,
    color: crate::views::studio_theme::palette::Rgba8,
    width: f32,
    opacity: f32,
) {
    let steps = 28usize;
    let steep = (1.6 / knee.clamp(0.35, 1.0)) * drive_scale;
    let mut prev_up = None;
    let mut prev_dn = None;

    for i in 0..=steps {
        let u = (i as f32 / steps as f32) * 2.0 - 1.0;
        let x = cx + u * half_w;
        let y_up_norm = ((u + remanence) * steep).tanh();
        let y_dn_norm = ((u - remanence) * steep).tanh();
        let p_up = Vec2::new(x, cy - y_up_norm * half_h * 0.92);
        let p_dn = Vec2::new(x, cy - y_dn_norm * half_h * 0.92);

        if let Some(p0) = prev_up {
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: p_up,
                color: TapeDeckColors::draw2d(color),
                width,
                opacity,
            });
        }
        if let Some(p0) = prev_dn {
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: p_dn,
                color: TapeDeckColors::draw2d(color),
                width,
                opacity,
            });
        }
        prev_up = Some(p_up);
        prev_dn = Some(p_dn);
    }
}

fn push_head_bump_curve(
    cmds: &mut Vec<Draw2dCommand>,
    plot: Rect,
    state: &TapeTransportDeckState,
    colors: &TapeDeckColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [5.0; 4],
        fill: TapeDeckColors::draw2d(colors.plot_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let physics = state.formula.physics();
    let bump_hz = state.speed.head_bump_center_hz();
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + 10.0, plot.origin.y - 16.0, 220.0, 13.0),
        format!("{COPY_HEAD_BUMP_TITLE} · {COPY_HEAD_BUMP_SUBTITLE}"),
        10.5,
        TapeDeckColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 134.0,
            plot.origin.y - 16.0,
            128.0,
            13.0,
        ),
        format_head_bump_peak_zh(bump_hz, physics.head_bump_gain_db),
        9.5,
        TapeDeckColors::draw2d(colors.scale_text),
    ));

    let zero_db_y = plot.origin.y + plot.size.y * 0.56;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 8.0, zero_db_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 8.0, zero_db_y),
        color: TapeDeckColors::draw2d(colors.grid_major),
        width: 1.0,
        opacity: 0.78,
    });

    for frac in [0.25_f32, 0.5_f32, 0.75_f32] {
        let gx = plot.origin.x + plot.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y + 8.0),
            end: Vec2::new(gx, plot.origin.y + plot.size.y - 8.0),
            color: TapeDeckColors::draw2d(colors.grid_minor),
            width: 0.8,
            opacity: 0.65,
        });
    }

    if state.compare_baseline_enabled {
        let base_phys = TapeFormulaVm::Formula456.physics();
        push_freq_curve(
            cmds,
            plot,
            TapeSpeedIps::Ips15,
            base_phys.head_bump_gain_db * 0.85,
            base_phys.hf_extension_factor,
            colors.curve_baseline,
            1.2,
            0.55,
        );
    }

    push_freq_curve(
        cmds,
        plot,
        state.speed,
        physics.head_bump_gain_db,
        physics.hf_extension_factor,
        colors.curve_active,
        2.1,
        0.96,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + 8.0,
            plot.origin.y + plot.size.y + 4.0,
            44.0,
            12.0,
        ),
        COPY_HEAD_BUMP_AXIS_HZ_LOW,
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x * 0.5 - 20.0,
            plot.origin.y + plot.size.y + 4.0,
            44.0,
            12.0,
        ),
        COPY_HEAD_BUMP_AXIS_HZ_MID,
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 48.0,
            plot.origin.y + plot.size.y + 4.0,
            44.0,
            12.0,
        ),
        COPY_HEAD_BUMP_AXIS_HZ_HIGH,
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));

    let legend_y = plot.origin.y + 8.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + plot.size.x - 134.0, legend_y + 5.0),
        end: Vec2::new(plot.origin.x + plot.size.x - 118.0, legend_y + 5.0),
        color: TapeDeckColors::draw2d(colors.curve_active),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 114.0,
            legend_y - 1.0,
            52.0,
            12.0,
        ),
        COPY_HEAD_BUMP_ACTIVE_LEGEND,
        8.5,
        TapeDeckColors::draw2d(colors.text_secondary),
    ));
    if state.compare_baseline_enabled {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + plot.size.x - 62.0, legend_y + 5.0),
            end: Vec2::new(plot.origin.x + plot.size.x - 46.0, legend_y + 5.0),
            color: TapeDeckColors::draw2d(colors.curve_baseline),
            width: 1.4,
            opacity: 0.7,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + plot.size.x - 42.0,
                legend_y - 1.0,
                38.0,
                12.0,
            ),
            COPY_HEAD_BUMP_BASELINE_LEGEND,
            8.5,
            TapeDeckColors::draw2d(colors.scale_text),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn push_freq_curve(
    cmds: &mut Vec<Draw2dCommand>,
    plot: Rect,
    speed: TapeSpeedIps,
    bump_gain_db: f32,
    hf_ext: f32,
    color: crate::views::studio_theme::palette::Rgba8,
    width: f32,
    opacity: f32,
) {
    let steps = 40usize;
    let f_min = 20.0_f32;
    let f_max = 20_000.0_f32;
    let log_ratio = (f_max / f_min).ln();
    let f_bump = speed.head_bump_center_hz();
    let f_hf = speed.hf_gap_rolloff_hz() * hf_ext.clamp(0.75, 1.3);
    let zero_db_y = plot.origin.y + plot.size.y * 0.56;
    let px_per_db = (plot.size.y * 0.082).max(4.0);
    let mut prev = None;

    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let freq = f_min * (u * log_ratio).exp();
        let x = plot.origin.x + 8.0 + u * (plot.size.x - 16.0);

        let oct_dist = (freq / f_bump).log2();
        let bump_db = bump_gain_db * (-oct_dist * oct_dist / 0.55).exp();
        let sub_dip_db = if freq < f_bump * 0.65 {
            -1.8 * ((f_bump * 0.65 / freq).log2()).clamp(0.0, 2.0)
        } else {
            0.0
        };
        let hf_ratio = freq / f_hf;
        let hf_rolloff_db = -3.0 * (hf_ratio * hf_ratio * hf_ratio).min(3.5);
        let db = (bump_db + sub_dip_db + hf_rolloff_db).clamp(-7.0, 5.0);
        let y = (zero_db_y - db * px_per_db)
            .clamp(plot.origin.y + 8.0, plot.origin.y + plot.size.y - 8.0);
        let pt = Vec2::new(x, y);

        if let Some(p0) = prev {
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: pt,
                color: TapeDeckColors::draw2d(color),
                width,
                opacity,
            });
        }
        prev = Some(pt);
    }
}
