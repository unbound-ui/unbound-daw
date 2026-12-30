pub mod copy;
pub mod crossover_plot;
pub mod state;
pub mod theme_bridge;
pub mod way_strips;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

pub use copy::UI_COPY_CATALOG;
pub use crossover_plot::{db_to_y, freq_to_x, render_crossover_plot, x_to_freq, y_to_db};
pub use state::{
    FOH_COMBINED_HARD_CEILING, FOH_MAX_DB, FOH_MAX_DELAY_MS, FOH_MIN_DB, FOH_MIN_DELAY_MS,
    FOH_PRESET_COUNT, FOH_PROCESSOR_MAX_PRIMITIVES, FOH_RESPONSE_POINT_COUNT, FOH_WAY_COUNT,
    FohProcessorAction, FohProcessorLayoutMetrics, FohProcessorPreset, FohProcessorRenderReport,
    FohProcessorViewState, FohWayStripVm, LINEARRAY_COMBINED_MAX_PRIMITIVES,
    LINEARRAY_W4_MAX_PRIMITIVES, apply_foh_processor_action, builtin_presets, compute_fnv1a_64,
    evaluate_way_lr4_magnitude_db, evaluate_way_lr4_magnitude_linear, freq_at_curve_bin,
    recompute_response_curve,
};
pub use theme_bridge::FohProcessorColors;
pub use way_strips::{hit_test_way_strips, render_way_strips};

use crate::views::foh_speaker_processor_ui::copy::{
    COPY_ACTIVE_BADGE, COPY_BUDGET_OK, COPY_BUDGET_OVER, COPY_MASTER_ACTIVE, COPY_MASTER_MUTE,
    COPY_PRESET_BAR_LABEL, COPY_TITLE, format_footer_summary, preset_name,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn build_foh_processor_commands(
    state: &FohProcessorViewState,
    bounds: Rect,
    theme_id: DawThemeId,
    cmds: &mut Vec<Draw2dCommand>,
) -> FohProcessorRenderReport {
    let start_len = cmds.len();
    let colors = FohProcessorColors::for_theme(theme_id);
    let layout = FohProcessorLayoutMetrics::compute(bounds);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: FohProcessorColors::draw2d(colors.canvas_bg),
        stroke: FohProcessorColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: FohProcessorColors::draw2d(colors.panel_bg),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 12.0,
            260.0,
            20.0,
        ),
        COPY_TITLE,
        14.0,
        FohProcessorColors::draw2d(colors.text_primary),
    ));

    let master_fill = if state.master_mute {
        colors.status_error
    } else {
        colors.card_bg
    };
    let master_text = if state.master_mute {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.master_mute_rect,
        radii: [6.0; 4],
        fill: FohProcessorColors::draw2d(master_fill),
        stroke: FohProcessorColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.master_mute_rect.origin.x + 10.0,
            layout.master_mute_rect.origin.y + 6.0,
            (layout.master_mute_rect.size.x - 16.0).max(24.0),
            16.0,
        ),
        if state.master_mute {
            COPY_MASTER_MUTE
        } else {
            COPY_MASTER_ACTIVE
        },
        11.0,
        FohProcessorColors::draw2d(master_text),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_bar_rect,
        radii: [6.0; 4],
        fill: FohProcessorColors::draw2d(colors.panel_bg),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.preset_bar_rect.origin.x + 12.0,
            layout.preset_bar_rect.origin.y + 9.0,
            88.0,
            16.0,
        ),
        COPY_PRESET_BAR_LABEL,
        11.0,
        FohProcessorColors::draw2d(colors.text_secondary),
    ));

    for (idx, &pill) in layout.preset_rects.iter().enumerate() {
        let active = state.active_preset_index as usize == idx;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [5.0; 4],
            fill: FohProcessorColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: FohProcessorColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 8.0,
                pill.origin.y + 5.0,
                (pill.size.x - 14.0).max(16.0),
                14.0,
            ),
            preset_name(idx as u8),
            10.5,
            FohProcessorColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    render_crossover_plot(state, &layout, &colors, cmds);
    render_way_strips(state, &layout, &colors, cmds);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: FohProcessorColors::draw2d(colors.panel_bg),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tentative_count = cmds.len() - start_len + 2;
    let within_budget = tentative_count <= FOH_PROCESSOR_MAX_PRIMITIVES;
    let summary = format_footer_summary(
        state.selected_way,
        state.engaged_limiter_count(),
        tentative_count,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 12.0,
            layout.footer_rect.origin.y + 8.0,
            (layout.footer_rect.size.x - 180.0).max(120.0),
            16.0,
        ),
        &summary,
        10.5,
        FohProcessorColors::draw2d(colors.text_secondary),
    ));

    let badge_text = if state.master_mute {
        COPY_MASTER_MUTE
    } else if within_budget {
        COPY_BUDGET_OK
    } else if tentative_count > FOH_PROCESSOR_MAX_PRIMITIVES {
        COPY_BUDGET_OVER
    } else {
        COPY_ACTIVE_BADGE
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + layout.footer_rect.size.x - 120.0,
            layout.footer_rect.origin.y + 8.0,
            108.0,
            16.0,
        ),
        badge_text,
        10.5,
        FohProcessorColors::draw2d(if within_budget && !state.master_mute {
            colors.status_success
        } else {
            colors.status_warning
        }),
    ));

    let primitive_count = cmds.len() - start_len;
    FohProcessorRenderReport {
        primitive_count,
        within_budget: primitive_count <= FOH_PROCESSOR_MAX_PRIMITIVES,
    }
}

#[must_use]
pub fn render_foh_processor_ui(
    state: &FohProcessorViewState,
    bounds: Rect,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, FohProcessorRenderReport) {
    let mut cmds = Vec::with_capacity(FOH_PROCESSOR_MAX_PRIMITIVES);
    let report = build_foh_processor_commands(state, bounds, theme_id, &mut cmds);
    (cmds, report)
}

#[must_use]
pub fn hit_test_foh_processor_action(
    state: &FohProcessorViewState,
    bounds: Rect,
    point: Vec2,
) -> Option<FohProcessorAction> {
    let layout = FohProcessorLayoutMetrics::compute(bounds);
    if point_in_rect(point, layout.master_mute_rect) {
        return Some(FohProcessorAction::ToggleMasterMute);
    }
    for (idx, &pill) in layout.preset_rects.iter().enumerate() {
        if point_in_rect(point, pill) {
            return Some(FohProcessorAction::ApplyCalibrationPreset {
                preset_index: idx as u8,
            });
        }
    }
    hit_test_way_strips(state, &layout, point)
}
