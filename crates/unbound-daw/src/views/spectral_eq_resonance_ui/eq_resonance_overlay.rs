use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectral_eq_resonance_ui::copy::{
    COPY_BYPASSED_BADGE, COPY_DYNAMIC_RANGE_LABEL, COPY_ENABLED_BADGE, COPY_FREQ_LABEL,
    COPY_LIVE_OFFSET_LABEL, COPY_MODE_PRECISE, COPY_MODE_SOFT, COPY_PARAM_DEPTH,
    COPY_PARAM_SELECTIVITY, COPY_PARAM_SHARPNESS, COPY_RESONANCE_BYPASS, COPY_RESONANCE_ENABLED,
    COPY_SOLO_BADGE, COPY_STATIC_GAIN_LABEL, COPY_STATUS_READY, COPY_TOGGLE_COLLISION,
    COPY_TOGGLE_SIDECHAIN, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_db_signed,
    format_freq_hz_zh, format_node_label_zh, format_percent_norm, format_weight_anchor_label_zh,
};
use crate::views::spectral_eq_resonance_ui::state::{
    MAX_EQ_NODES, MIN_EQ_DB, SPECTRUM_BIN_COUNT, SpectralEqResonanceLayout,
    SpectralEqResonanceUiState, bin_index_to_freq, eq_db_to_y, freq_to_x, sanitize_f32,
};
use crate::views::spectral_eq_resonance_ui::theme_bridge::SpectralEqResonanceTheme;

pub fn push_eq_resonance_overlay_commands(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    layout: &SpectralEqResonanceLayout,
    theme: &SpectralEqResonanceTheme,
) {
    push_top_control_bar(cmds, state, layout, theme);

    if state.resonance_enabled {
        push_resonance_reduction_delta(cmds, state, layout.plot_rect, theme);
    }

    push_eq_curve(
        cmds,
        &state.static_eq_curve_db,
        layout.plot_rect,
        theme.static_eq_curve,
        2.0,
        0.9,
    );
    push_eq_curve(
        cmds,
        &state.dynamic_eq_curve_db,
        layout.plot_rect,
        theme.dynamic_eq_curve,
        2.4,
        1.0,
    );

    if state.resonance_enabled {
        push_resonance_weight_anchors(cmds, state, layout.plot_rect, theme);
    }

    push_eq_nodes(cmds, state, layout.plot_rect, theme);
    push_bottom_inspector_bar(cmds, state, layout, theme);
}

fn push_top_control_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    layout: &SpectralEqResonanceLayout,
    theme: &SpectralEqResonanceTheme,
) {
    let bar = layout.top_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [8.0; 4],
        fill: SpectralEqResonanceTheme::draw2d(theme.panel_bg),
        stroke: SpectralEqResonanceTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_max_w = (layout.resonance_toggle_rect.origin.x - bar.origin.x - 18.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 14.0, bar.origin.y + 10.0, title_max_w, 20.0),
        COPY_VIEW_TITLE,
        15.0,
        SpectralEqResonanceTheme::draw2d(theme.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 14.0, bar.origin.y + 34.0, title_max_w, 16.0),
        COPY_VIEW_SUBTITLE,
        10.0,
        SpectralEqResonanceTheme::draw2d(theme.text_secondary),
    ));

    push_toggle_pill(
        cmds,
        layout.resonance_toggle_rect,
        if state.resonance_enabled {
            COPY_RESONANCE_ENABLED
        } else {
            COPY_RESONANCE_BYPASS
        },
        state.resonance_enabled,
        theme.resonance_curve,
        theme.resonance_soft,
        theme,
    );

    push_toggle_pill(
        cmds,
        layout.mode_toggle_rect,
        if state.resonance_soft_mode {
            COPY_MODE_SOFT
        } else {
            COPY_MODE_PRECISE
        },
        state.resonance_enabled,
        theme.accent_primary,
        theme.accent_soft,
        theme,
    );

    push_param_slider(
        cmds,
        layout.depth_slider_rect,
        COPY_PARAM_DEPTH,
        state.resonance_depth_norm,
        theme.resonance_curve,
        theme,
    );
    push_param_slider(
        cmds,
        layout.sharpness_slider_rect,
        COPY_PARAM_SHARPNESS,
        state.resonance_sharpness_norm,
        theme.weight_anchor,
        theme,
    );
    push_param_slider(
        cmds,
        layout.selectivity_slider_rect,
        COPY_PARAM_SELECTIVITY,
        state.resonance_selectivity_norm,
        theme.accent_primary,
        theme,
    );

    push_toggle_pill(
        cmds,
        layout.sidechain_toggle_rect,
        COPY_TOGGLE_SIDECHAIN,
        state.show_sidechain_overlay,
        theme.sidechain_curve,
        theme.card_bg,
        theme,
    );
    push_toggle_pill(
        cmds,
        layout.collision_toggle_rect,
        COPY_TOGGLE_COLLISION,
        state.show_collision_heatmap,
        theme.collision_hot,
        theme.collision_soft,
        theme,
    );
}

fn push_toggle_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    accent: crate::views::studio_theme::palette::Rgba8,
    soft_bg: crate::views::studio_theme::palette::Rgba8,
    theme: &SpectralEqResonanceTheme,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: SpectralEqResonanceTheme::draw2d(if active { soft_bg } else { theme.card_bg }),
        stroke: SpectralEqResonanceTheme::draw2d(if active {
            accent
        } else {
            theme.control_border
        }),
        stroke_width: if active { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 8.0,
            (rect.size.x - 16.0).max(20.0),
            15.0,
        ),
        label,
        10.0,
        SpectralEqResonanceTheme::draw2d(if active {
            theme.text_primary
        } else {
            theme.text_secondary
        }),
    ));
}

fn push_param_slider(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    norm_val: f32,
    fill_color: crate::views::studio_theme::palette::Rgba8,
    theme: &SpectralEqResonanceTheme,
) {
    let norm = sanitize_f32(norm_val, 0.5, 0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: SpectralEqResonanceTheme::draw2d(theme.card_bg),
        stroke: SpectralEqResonanceTheme::draw2d(theme.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let track = Rect::new(
        rect.origin.x + 6.0,
        rect.origin.y + rect.size.y - 8.0,
        (rect.size.x - 12.0).max(12.0),
        4.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [2.0; 4],
        fill: SpectralEqResonanceTheme::draw2d(theme.meter_track),
        stroke: SpectralEqResonanceTheme::draw2d(theme.meter_track),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let fill_w = (track.size.x * norm).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
        radii: [2.0; 4],
        fill: SpectralEqResonanceTheme::draw2d(fill_color),
        stroke: SpectralEqResonanceTheme::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 4.0,
            (rect.size.x - 12.0).max(16.0),
            13.0,
        ),
        format!("{label} {}", format_percent_norm(norm)),
        9.5,
        SpectralEqResonanceTheme::draw2d(theme.text_primary),
    ));
}

fn push_resonance_reduction_delta(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    plot: Rect,
    theme: &SpectralEqResonanceTheme,
) {
    let zero_y = eq_db_to_y(0.0, plot);
    let bar_w = (plot.size.x / SPECTRUM_BIN_COUNT as f32).max(2.0);
    let mut prev_pt: Option<Vec2> = None;

    for (idx, &raw_red) in state.resonance_reduction_db.iter().enumerate() {
        let red_db = sanitize_f32(raw_red, 0.0, MIN_EQ_DB, 0.0);
        let freq = bin_index_to_freq(idx, SPECTRUM_BIN_COUNT);
        let cx = freq_to_x(freq, plot);
        let y = eq_db_to_y(red_db, plot);

        if red_db < -0.15 {
            let h = (y - zero_y).max(1.0);
            let bx = (cx - bar_w * 0.46).clamp(plot.origin.x, plot.origin.x + plot.size.x - 1.5);
            let bw = (bar_w * 0.92)
                .min(plot.origin.x + plot.size.x - bx)
                .max(1.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bx, zero_y, bw, h),
                radii: [1.0; 4],
                fill: SpectralEqResonanceTheme::draw2d(theme.resonance_curve),
                stroke: SpectralEqResonanceTheme::draw2d(theme.resonance_curve),
                stroke_width: 0.0,
                opacity: 0.28,
            });
        }

        let pt = Vec2::new(cx, y);
        if let Some(prev) = prev_pt {
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: pt,
                color: SpectralEqResonanceTheme::draw2d(theme.resonance_curve),
                width: 1.8,
                opacity: 0.94,
            });
        }
        prev_pt = Some(pt);
    }
}

fn push_eq_curve(
    cmds: &mut Vec<Draw2dCommand>,
    curve_db: &[f32; 64],
    plot: Rect,
    color: crate::views::studio_theme::palette::Rgba8,
    width: f32,
    opacity: f32,
) {
    let mut prev_pt: Option<Vec2> = None;
    for (idx, &raw_db) in curve_db.iter().enumerate() {
        let freq = bin_index_to_freq(idx, SPECTRUM_BIN_COUNT);
        let cx = freq_to_x(freq, plot);
        let y = eq_db_to_y(raw_db, plot);
        let pt = Vec2::new(cx, y);
        if let Some(prev) = prev_pt {
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: pt,
                color: SpectralEqResonanceTheme::draw2d(color),
                width,
                opacity,
            });
        }
        prev_pt = Some(pt);
    }
}

fn push_resonance_weight_anchors(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    plot: Rect,
    theme: &SpectralEqResonanceTheme,
) {
    let zero_y = eq_db_to_y(0.0, plot);
    for anchor in state.resonance_weight_anchors() {
        let ax = freq_to_x(anchor.freq_hz, plot);
        let ay = eq_db_to_y(anchor.weight_db, plot);

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(ax, zero_y),
            end: Vec2::new(ax, ay),
            color: SpectralEqResonanceTheme::draw2d(theme.weight_anchor),
            width: 1.2,
            opacity: 0.72,
        });

        cmds.push(Draw2dCommand::FillPolygon {
            points: vec![
                Vec2::new(ax, ay - 6.0),
                Vec2::new(ax + 6.0, ay),
                Vec2::new(ax, ay + 6.0),
                Vec2::new(ax - 6.0, ay),
            ],
            color: theme.weight_anchor.to_rgba_array(),
            opacity: 0.96,
        });

        let tag_x = (ax + 8.0).clamp(plot.origin.x + 2.0, plot.origin.x + plot.size.x - 48.0);
        let tag_y = (ay - 7.0).clamp(plot.origin.y + 2.0, plot.origin.y + plot.size.y - 16.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(tag_x, tag_y, 46.0, 13.0),
            format_weight_anchor_label_zh(anchor.anchor_index),
            8.5,
            SpectralEqResonanceTheme::draw2d(theme.text_secondary),
        ));
    }
}

fn push_eq_nodes(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    plot: Rect,
    theme: &SpectralEqResonanceTheme,
) {
    for node in state.eq_nodes.iter().take(MAX_EQ_NODES) {
        let swatch = theme.node_swatch(node.node_id);
        let nx = freq_to_x(node.freq_hz, plot);
        let ny = eq_db_to_y(node.static_gain_db, plot);
        let dyn_target_y = eq_db_to_y(node.static_gain_db + node.dynamic_range_db, plot);
        let live_y = eq_db_to_y(node.static_gain_db + node.live_dynamic_offset_db, plot);

        let range_top = ny.min(dyn_target_y);
        let range_h = (ny - dyn_target_y).abs().max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                (nx - 3.5).clamp(plot.origin.x, plot.origin.x + plot.size.x - 7.0),
                range_top,
                7.0,
                range_h,
            ),
            radii: [3.0; 4],
            fill: SpectralEqResonanceTheme::draw2d(swatch.accent_bar),
            stroke: SpectralEqResonanceTheme::draw2d(swatch.border),
            stroke_width: 0.0,
            opacity: if node.enabled { 0.34 } else { 0.14 },
        });

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(nx, ny),
            end: Vec2::new(nx, live_y),
            color: SpectralEqResonanceTheme::draw2d(theme.dynamic_eq_curve),
            width: 2.2,
            opacity: if node.enabled { 0.96 } else { 0.35 },
        });

        if node.selected || node.solo {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(nx, ny),
                radius: 13.0,
                fill: SpectralEqResonanceTheme::draw2d(theme.selection_fill),
                stroke: SpectralEqResonanceTheme::draw2d(if node.selected {
                    theme.focus_ring
                } else {
                    theme.weight_anchor
                }),
                stroke_width: 2.0,
                opacity: 0.95,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(nx, ny),
            radius: if node.selected { 9.0 } else { 7.5 },
            fill: SpectralEqResonanceTheme::draw2d(if node.enabled {
                swatch.fill
            } else {
                theme.card_bg
            }),
            stroke: SpectralEqResonanceTheme::draw2d(if node.enabled {
                swatch.border
            } else {
                theme.text_disabled
            }),
            stroke_width: 1.5,
            opacity: 1.0,
        });

        let id_x = (nx - 6.0).clamp(plot.origin.x, plot.origin.x + plot.size.x - 14.0);
        let id_y = (ny - 5.5).clamp(plot.origin.y, plot.origin.y + plot.size.y - 12.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(id_x, id_y, 14.0, 12.0),
            format!("{}", node.node_id),
            8.5,
            SpectralEqResonanceTheme::draw2d(if node.enabled {
                swatch.label_on_fill
            } else {
                theme.text_disabled
            }),
        ));

        let badge_x = (nx - 16.0).clamp(plot.origin.x + 2.0, plot.origin.x + plot.size.x - 36.0);
        let badge_y = (ny - 24.0).clamp(plot.origin.y + 2.0, plot.origin.y + plot.size.y - 14.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_x, badge_y, 34.0, 12.0),
            node.channel_label_zh,
            8.5,
            SpectralEqResonanceTheme::draw2d(if node.selected {
                theme.text_primary
            } else {
                theme.text_secondary
            }),
        ));
    }
}

fn push_bottom_inspector_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    layout: &SpectralEqResonanceLayout,
    theme: &SpectralEqResonanceTheme,
) {
    let bar = layout.inspector_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [8.0; 4],
        fill: SpectralEqResonanceTheme::draw2d(theme.panel_bg),
        stroke: SpectralEqResonanceTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if let Some(node) = state.selected_node() {
        let swatch = theme.node_swatch(node.node_id);
        let badge_rect = Rect::new(bar.origin.x + 12.0, bar.origin.y + 14.0, 68.0, 28.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [6.0; 4],
            fill: SpectralEqResonanceTheme::draw2d(swatch.fill),
            stroke: SpectralEqResonanceTheme::draw2d(swatch.border),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 8.0,
                badge_rect.origin.y + 7.0,
                54.0,
                14.0,
            ),
            format_node_label_zh(node.node_id),
            10.5,
            SpectralEqResonanceTheme::draw2d(swatch.label_on_fill),
        ));

        let info_x = badge_rect.origin.x + badge_rect.size.x + 12.0;
        let info_w = (layout.dyn_range_slider_rect.origin.x - info_x - 14.0).max(160.0);
        let state_badge = if node.enabled {
            COPY_ENABLED_BADGE
        } else {
            COPY_BYPASSED_BADGE
        };
        let solo_part = if node.solo {
            format!(" · {COPY_SOLO_BADGE}")
        } else {
            String::new()
        };
        let primary_line = format!(
            "{COPY_FREQ_LABEL} {}   |   {COPY_STATIC_GAIN_LABEL} {}   |   {COPY_LIVE_OFFSET_LABEL} {}   |   {} · {state_badge}{solo_part}",
            format_freq_hz_zh(node.freq_hz),
            format_db_signed(node.static_gain_db),
            format_db_signed(node.live_dynamic_offset_db),
            node.channel_label_zh,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(info_x, bar.origin.y + 11.0, info_w, 16.0),
            primary_line,
            10.5,
            SpectralEqResonanceTheme::draw2d(theme.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(info_x, bar.origin.y + 32.0, info_w, 14.0),
            COPY_STATUS_READY,
            9.5,
            SpectralEqResonanceTheme::draw2d(theme.text_secondary),
        ));

        let norm =
            ((sanitize_f32(node.dynamic_range_db, 0.0, -24.0, 24.0) + 24.0) / 48.0).clamp(0.0, 1.0);
        let slider = layout.dyn_range_slider_rect;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: slider,
            radii: [6.0; 4],
            fill: SpectralEqResonanceTheme::draw2d(theme.lcd_bg),
            stroke: SpectralEqResonanceTheme::draw2d(theme.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                slider.origin.x + 8.0,
                slider.origin.y + 4.0,
                slider.size.x - 16.0,
                13.0,
            ),
            format!(
                "{COPY_DYNAMIC_RANGE_LABEL} {}",
                format_db_signed(node.dynamic_range_db)
            ),
            9.5,
            SpectralEqResonanceTheme::draw2d(theme.lcd_digits),
        ));
        let track = Rect::new(
            slider.origin.x + 8.0,
            slider.origin.y + slider.size.y - 7.0,
            slider.size.x - 16.0,
            4.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [2.0; 4],
            fill: SpectralEqResonanceTheme::draw2d(theme.meter_track),
            stroke: SpectralEqResonanceTheme::draw2d(theme.meter_track),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let mid_x = track.origin.x + track.size.x * 0.5;
        let cur_x = track.origin.x + track.size.x * norm;
        let fill_x = mid_x.min(cur_x);
        let fill_w = (cur_x - mid_x).abs().max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fill_x, track.origin.y, fill_w, track.size.y),
            radii: [2.0; 4],
            fill: SpectralEqResonanceTheme::draw2d(theme.dynamic_eq_curve),
            stroke: SpectralEqResonanceTheme::draw2d(theme.dynamic_eq_curve),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                bar.origin.x + 14.0,
                bar.origin.y + 20.0,
                bar.size.x - 28.0,
                16.0,
            ),
            COPY_STATUS_READY,
            10.5,
            SpectralEqResonanceTheme::draw2d(theme.text_secondary),
        ));
    }
}
