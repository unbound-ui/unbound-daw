use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectral_repair_canvas_ui::copy;
use crate::views::spectral_repair_canvas_ui::spectrogram_grid::{clamp_rect, clamp_vec};
use crate::views::spectral_repair_canvas_ui::state::{
    MAX_HARMONIC_PARTIALS, MAX_LASSO_POINTS, MAX_VISIBLE_STACK_ROWS, SpectralCanvasLayout,
    SpectralRepairCanvasState, SpectralToolKind, SpectrogramPreviewMode, clamp_unit, freq_to_y,
};
use crate::views::spectral_repair_canvas_ui::theme_bridge::SpectralRepairCanvasTheme;

pub fn push_selection_and_stack_commands(
    state: &SpectralRepairCanvasState,
    theme: &SpectralRepairCanvasTheme,
    layout: &SpectralCanvasLayout,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> (usize, usize) {
    let mut overlay_count = 0usize;
    let mut panel_count = 0usize;

    panel_count += push_toolbar_commands(state, theme, layout, canvas_w, canvas_h, cmds);
    overlay_count += push_selection_overlays(state, theme, layout, canvas_w, canvas_h, cmds);
    panel_count += push_sidebar_commands(state, theme, layout, canvas_w, canvas_h, cmds);

    (overlay_count, panel_count)
}

fn push_toolbar_commands(
    state: &SpectralRepairCanvasState,
    theme: &SpectralRepairCanvasTheme,
    layout: &SpectralCanvasLayout,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let mut count = 0usize;
    let toolbar = clamp_rect(layout.toolbar, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: toolbar,
        radii: [8.0; 4],
        fill: theme.toolbar_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    count += 1;

    let title_rect = clamp_rect(
        Rect::new(
            toolbar.origin.x + 12.0,
            toolbar.origin.y + (toolbar.size.y - 18.0) * 0.5,
            128.0,
            18.0,
        ),
        canvas_w,
        canvas_h,
    );
    cmds.push(Draw2dCommand::text(
        title_rect,
        copy::TITLE_CANVAS,
        14.0,
        theme.text_primary.to_draw2d(),
    ));
    count += 1;

    for (idx, tool) in SpectralToolKind::ALL.iter().enumerate() {
        let rect = clamp_rect(layout.tool_rects[idx], canvas_w, canvas_h);
        let active = state.active_tool == *tool;
        let fill = if active {
            theme.card_active_bg.to_draw2d()
        } else {
            theme.card_bg.to_draw2d()
        };
        let stroke = if active {
            theme.accent_primary.to_draw2d()
        } else {
            theme.border_subtle.to_draw2d()
        };
        let text_color = if active {
            theme.text_primary.to_draw2d()
        } else {
            theme.text_secondary.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill,
            stroke,
            stroke_width: if active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 6.0,
                    rect.origin.y + 8.0,
                    (rect.size.x - 12.0).max(8.0),
                    16.0,
                ),
                canvas_w,
                canvas_h,
            ),
            tool.label_zh(),
            11.0,
            text_color,
        ));
        count += 2;
    }

    for (idx, mode) in SpectrogramPreviewMode::ALL.iter().enumerate() {
        let rect = clamp_rect(layout.preview_rects[idx], canvas_w, canvas_h);
        let active = state.preview_mode == *mode;
        let fill = if active {
            theme.card_active_bg.to_draw2d()
        } else {
            theme.card_bg.to_draw2d()
        };
        let stroke = if active {
            theme.accent_secondary.to_draw2d()
        } else {
            theme.border_subtle.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill,
            stroke,
            stroke_width: if active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    rect.origin.x + 6.0,
                    rect.origin.y + 8.0,
                    (rect.size.x - 12.0).max(8.0),
                    16.0,
                ),
                canvas_w,
                canvas_h,
            ),
            mode.label_zh(),
            11.0,
            if active {
                theme.text_primary.to_draw2d()
            } else {
                theme.text_secondary.to_draw2d()
            },
        ));
        count += 2;
    }

    let apply_rect = clamp_rect(layout.apply_button, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: apply_rect,
        radii: [6.0; 4],
        fill: theme.card_active_bg.to_draw2d(),
        stroke: theme.accent_primary.to_draw2d(),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                apply_rect.origin.x + 8.0,
                apply_rect.origin.y + 8.0,
                (apply_rect.size.x - 16.0).max(8.0),
                16.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::ACTION_APPLY_REPAIR,
        11.0,
        theme.text_primary.to_draw2d(),
    ));
    count += 2;

    count
}

fn push_selection_overlays(
    state: &SpectralRepairCanvasState,
    theme: &SpectralRepairCanvasTheme,
    layout: &SpectralCanvasLayout,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let mut count = 0usize;
    let plot = clamp_rect(layout.plot, canvas_w, canvas_h);

    if let Some((lo_hz, hi_hz)) = state.audition_band_hz {
        let y_hi = freq_to_y(hi_hz, state.min_freq_hz, state.max_freq_hz, plot);
        let y_lo = freq_to_y(lo_hz, state.min_freq_hz, state.max_freq_hz, plot);
        let band_rect = clamp_rect(
            Rect::new(
                plot.origin.x,
                y_hi.min(y_lo),
                plot.size.x,
                (y_lo - y_hi).abs().max(2.0),
            ),
            canvas_w,
            canvas_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: band_rect,
            radii: [0.0; 4],
            fill: theme.audition_fill.to_draw2d(),
            stroke: theme.accent_secondary.to_draw2d(),
            stroke_width: 1.0,
            opacity: 0.45,
        });
        count += 1;
    }

    if let Some(sel) = state.selection_rect {
        let n = sel.normalized();
        let x = plot.origin.x + n.x0 * plot.size.x;
        let y = plot.origin.y + n.y0 * plot.size.y;
        let w = ((n.x1 - n.x0) * plot.size.x).max(4.0);
        let h = ((n.y1 - n.y0) * plot.size.y).max(4.0);
        let sel_rect = clamp_rect(Rect::new(x, y, w, h), canvas_w, canvas_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: sel_rect,
            radii: [2.0; 4],
            fill: theme.selection_fill.to_draw2d(),
            stroke: theme.selection_stroke.to_draw2d(),
            stroke_width: 1.5,
            opacity: 1.0,
        });
        count += 1;

        let corners = [
            Vec2::new(sel_rect.origin.x, sel_rect.origin.y),
            Vec2::new(sel_rect.origin.x + sel_rect.size.x, sel_rect.origin.y),
            Vec2::new(sel_rect.origin.x, sel_rect.origin.y + sel_rect.size.y),
            Vec2::new(
                sel_rect.origin.x + sel_rect.size.x,
                sel_rect.origin.y + sel_rect.size.y,
            ),
        ];
        for corner in corners {
            cmds.push(Draw2dCommand::Circle {
                center: clamp_vec(corner, canvas_w, canvas_h),
                radius: 4.0,
                fill: theme.selection_stroke.to_draw2d(),
                stroke: theme.canvas_bg.to_draw2d(),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            count += 1;
        }
    }

    if state.lasso_points.len() >= 2 {
        let total = state.lasso_points.len().min(MAX_LASSO_POINTS);
        for idx in 0..total {
            let (ax, ay) = state.lasso_points[idx];
            let (bx, by) = state.lasso_points[(idx + 1) % total];
            let start = clamp_vec(
                Vec2::new(
                    plot.origin.x + clamp_unit(ax) * plot.size.x,
                    plot.origin.y + clamp_unit(ay) * plot.size.y,
                ),
                canvas_w,
                canvas_h,
            );
            let end = clamp_vec(
                Vec2::new(
                    plot.origin.x + clamp_unit(bx) * plot.size.x,
                    plot.origin.y + clamp_unit(by) * plot.size.y,
                ),
                canvas_w,
                canvas_h,
            );
            cmds.push(Draw2dCommand::Line {
                start,
                end,
                color: theme.selection_stroke.to_draw2d(),
                width: 1.5,
                opacity: 0.9,
            });
            count += 1;
        }
    }

    let partials = state.harmonic_partials.min(MAX_HARMONIC_PARTIALS);
    if state.harmonic_fundamental_hz.is_finite() && state.harmonic_fundamental_hz > 0.0 {
        for p in 1..=partials {
            let freq = state.harmonic_fundamental_hz * p as f32;
            if freq > state.max_freq_hz {
                break;
            }
            let y = freq_to_y(freq, state.min_freq_hz, state.max_freq_hz, plot);
            cmds.push(Draw2dCommand::Line {
                start: clamp_vec(Vec2::new(plot.origin.x, y), canvas_w, canvas_h),
                end: clamp_vec(
                    Vec2::new(plot.origin.x + plot.size.x, y),
                    canvas_w,
                    canvas_h,
                ),
                color: theme.harmonic_line.to_draw2d(),
                width: if p == 1 { 1.5 } else { 1.0 },
                opacity: if p == 1 { 0.85 } else { 0.5 },
            });
            count += 1;
        }
    }

    count
}

fn push_sidebar_commands(
    state: &SpectralRepairCanvasState,
    theme: &SpectralRepairCanvasTheme,
    layout: &SpectralCanvasLayout,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let mut count = 0usize;
    let sidebar = clamp_rect(layout.sidebar, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sidebar,
        radii: [8.0; 4],
        fill: theme.panel_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    count += 1;

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                sidebar.origin.x + 12.0,
                sidebar.origin.y + 14.0,
                (sidebar.size.x - 24.0).max(16.0),
                18.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::STACK_TITLE,
        13.0,
        theme.text_primary.to_draw2d(),
    ));
    count += 1;

    let undo_rect = clamp_rect(layout.undo_rect, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: undo_rect,
        radii: [5.0; 4],
        fill: theme.card_bg.to_draw2d(),
        stroke: if state.can_undo {
            theme.border_strong.to_draw2d()
        } else {
            theme.border_subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: if state.can_undo { 1.0 } else { 0.55 },
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                undo_rect.origin.x + 8.0,
                undo_rect.origin.y + 6.0,
                (undo_rect.size.x - 16.0).max(8.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::ACTION_UNDO,
        11.0,
        if state.can_undo {
            theme.text_primary.to_draw2d()
        } else {
            theme.text_muted.to_draw2d()
        },
    ));
    count += 2;

    let redo_rect = clamp_rect(layout.redo_rect, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: redo_rect,
        radii: [5.0; 4],
        fill: theme.card_bg.to_draw2d(),
        stroke: if state.can_redo {
            theme.border_strong.to_draw2d()
        } else {
            theme.border_subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: if state.can_redo { 1.0 } else { 0.55 },
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                redo_rect.origin.x + 8.0,
                redo_rect.origin.y + 6.0,
                (redo_rect.size.x - 16.0).max(8.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::ACTION_REDO,
        11.0,
        if state.can_redo {
            theme.text_primary.to_draw2d()
        } else {
            theme.text_muted.to_draw2d()
        },
    ));
    count += 2;

    if state.stack_rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    sidebar.origin.x + 12.0,
                    undo_rect.origin.y + 44.0,
                    (sidebar.size.x - 24.0).max(16.0),
                    18.0,
                ),
                canvas_w,
                canvas_h,
            ),
            copy::LABEL_EMPTY_STACK,
            11.0,
            theme.text_muted.to_draw2d(),
        ));
        count += 1;
    } else {
        let visible_rows = state
            .stack_rows
            .len()
            .min(MAX_VISIBLE_STACK_ROWS)
            .min(layout.stack_row_rects.len());
        for idx in 0..visible_rows {
            let row = &state.stack_rows[idx];
            let rect = clamp_rect(layout.stack_row_rects[idx], canvas_w, canvas_h);
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [6.0; 4],
                fill: if row.enabled {
                    theme.card_active_bg.to_draw2d()
                } else {
                    theme.card_bg.to_draw2d()
                },
                stroke: if row.enabled {
                    theme.border_strong.to_draw2d()
                } else {
                    theme.border_subtle.to_draw2d()
                },
                stroke_width: 1.0,
                opacity: if row.enabled { 1.0 } else { 0.72 },
            });
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        rect.origin.x + 8.0,
                        rect.origin.y + 6.0,
                        (rect.size.x * 0.56).max(20.0),
                        14.0,
                    ),
                    canvas_w,
                    canvas_h,
                ),
                row.label_zh,
                11.0,
                theme.text_primary.to_draw2d(),
            ));
            let status_text = if row.enabled {
                copy::STATUS_ENABLED
            } else {
                copy::STATUS_BYPASSED
            };
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        rect.origin.x + rect.size.x - 42.0,
                        rect.origin.y + 6.0,
                        36.0,
                        14.0,
                    ),
                    canvas_w,
                    canvas_h,
                ),
                status_text,
                10.0,
                if row.enabled {
                    theme.status_enabled.to_draw2d()
                } else {
                    theme.status_bypassed.to_draw2d()
                },
            ));
            let atten_label = copy::format_db_signed(row.attenuation_db);
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        rect.origin.x + 8.0,
                        rect.origin.y + 22.0,
                        (rect.size.x - 16.0).max(16.0),
                        13.0,
                    ),
                    canvas_w,
                    canvas_h,
                ),
                &atten_label,
                10.0,
                theme.text_secondary.to_draw2d(),
            ));
            count += 4;
        }
    }

    let snr_rect = clamp_rect(layout.snr_card_rect, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: snr_rect,
        radii: [6.0; 4],
        fill: theme.lcd_bg.to_draw2d(),
        stroke: theme.border_strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                snr_rect.origin.x + 10.0,
                snr_rect.origin.y + 8.0,
                (snr_rect.size.x - 20.0).max(16.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::METRIC_SNR_IMPROVEMENT,
        10.0,
        theme.lcd_digits.to_draw2d(),
    ));
    let snr_value = copy::format_db_signed(state.snr_improvement_db);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                snr_rect.origin.x + 10.0,
                snr_rect.origin.y + 28.0,
                (snr_rect.size.x - 20.0).max(16.0),
                22.0,
            ),
            canvas_w,
            canvas_h,
        ),
        &snr_value,
        16.0,
        theme.lcd_digits.to_draw2d(),
    ));
    count += 3;

    count
}
