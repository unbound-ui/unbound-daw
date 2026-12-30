use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::granular_mod_matrix_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_CLEAR_ROUTES, COPY_BTN_DELETE, COPY_BTN_INVERT,
    COPY_BTN_RESET_ROUTES, COPY_COL_ACTIONS, COPY_COL_DEPTH, COPY_COL_ENABLE, COPY_COL_LIVE,
    COPY_COL_SLOT, COPY_COL_SOURCE, COPY_COL_TARGET, COPY_FOOTER_WINDOW_LABEL,
    COPY_FORMANT_PRESERVE_OFF, COPY_FORMANT_PRESERVE_ON, COPY_PAGE_FIRST, COPY_PAGE_SECOND,
    COPY_PANEL_TITLE, COPY_SECTION_MACROS, COPY_SECTION_MACROS_HINT, COPY_SECTION_MATRIX,
    COPY_SECTION_MATRIX_HINT, COPY_STATE_DISABLED, COPY_STATE_ENABLED, format_active_slots,
    format_bound_targets, format_density_readout, format_percent, format_pitch_readout,
    format_signed_depth, format_slot_index, format_spray_readout, format_window_readout,
    mod_source_label, mod_target_label, window_kind_label,
};
use crate::views::granular_mod_matrix_ui::state::{
    GRANULAR_MOD_MATRIX_MAX_PRIMITIVES, GrainWindowKind, GranularModMatrixAction,
    GranularModMatrixLayoutMetrics, GranularModMatrixRenderStats, GranularModMatrixState,
    MACRO_COUNT, MOD_SLOT_COUNT, MatrixPage, apply_granular_mod_matrix_action, compute_fnv1a_64,
};
use crate::views::granular_mod_matrix_ui::theme_bridge::GranularModMatrixColors;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

pub const KEY_GRANULAR_MOD_MATRIX_ROOT: u64 = compute_fnv1a_64(b"daw_granular_mod_matrix_ui_root");
pub const KEY_GRANULAR_MOD_MATRIX_CANVAS: u64 =
    compute_fnv1a_64(b"daw_granular_mod_matrix_ui_canvas");

const KNOB_ARC_SEGMENTS: usize = 10;

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: GranularModMatrixColors::draw2d(fill),
        stroke: GranularModMatrixColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - font_size) * 0.40).max(2.0),
            (rect.size.x - 10.0).max(12.0),
            font_size + 5.0,
        ),
        label,
        font_size,
        GranularModMatrixColors::draw2d(text_color),
    ));
}

fn push_header_bar(
    state: &GranularModMatrixState,
    layout: &GranularModMatrixLayoutMetrics,
    colors: &GranularModMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: GranularModMatrixColors::draw2d(colors.panel_bg),
        stroke: GranularModMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 15.0, 200.0, 22.0),
        COPY_PANEL_TITLE,
        14.5,
        GranularModMatrixColors::draw2d(colors.text_primary),
    ));

    let badges = [
        format_density_readout(state.summary.density_hz),
        format_spray_readout(state.summary.position_spray),
        format_pitch_readout(state.summary.pitch_semitones),
        format_window_readout(state.summary.window_kind),
        format_active_slots(state.active_slot_count(), MOD_SLOT_COUNT),
    ];
    let strip_x = rect.origin.x + 216.0;
    let strip_max_x = layout.clear_btn_rect.origin.x - 10.0;
    let strip_avail = (strip_max_x - strip_x).max(240.0);
    let badge_gap = 6.0;
    let badge_w = ((strip_avail - badge_gap * 4.0) / 5.0).clamp(84.0, 134.0);
    let badge_h = 26.0;
    let badge_y = rect.origin.y + (rect.size.y - badge_h) * 0.5;

    for (idx, text) in badges.iter().enumerate() {
        let x = strip_x + (idx as f32) * (badge_w + badge_gap);
        if x + badge_w <= strip_max_x + 1.0 {
            let is_count = idx == 4;
            push_pill(
                cmds,
                Rect::new(x, badge_y, badge_w, badge_h),
                text,
                if is_count {
                    colors.lcd_bg
                } else {
                    colors.card_bg
                },
                if is_count {
                    colors.lcd_border
                } else {
                    colors.control_border
                },
                if is_count {
                    colors.lcd_digits
                } else {
                    colors.text_primary
                },
                10.5,
            );
        }
    }

    push_pill(
        cmds,
        layout.clear_btn_rect,
        COPY_BTN_CLEAR_ROUTES,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        11.0,
    );
    push_pill(
        cmds,
        layout.reset_btn_rect,
        COPY_BTN_RESET_ROUTES,
        colors.accent_primary,
        colors.selection_border,
        colors.text_on_accent,
        11.0,
    );
    cmds.len().saturating_sub(start_len)
}

fn push_macro_panel(
    state: &GranularModMatrixState,
    layout: &GranularModMatrixLayoutMetrics,
    colors: &GranularModMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> (usize, usize) {
    let start_len = cmds.len();
    let panel = layout.macro_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: GranularModMatrixColors::draw2d(colors.panel_bg),
        stroke: GranularModMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 180.0, 20.0),
        COPY_SECTION_MACROS,
        13.0,
        GranularModMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 148.0,
            panel.origin.y + 10.0,
            (panel.size.x - 168.0).max(160.0),
            18.0,
        ),
        COPY_SECTION_MACROS_HINT,
        10.5,
        GranularModMatrixColors::draw2d(colors.text_secondary),
    ));

    let mut max_card_primitives = 0usize;
    for index in 0..MACRO_COUNT {
        let card_start = cmds.len();
        let card = layout.macro_card_rects[index];
        let macro_slot = &state.macros[index];
        let selected = state.selected_macro == index;
        let accent = colors.macro_accent(index);
        let value = macro_slot.sanitized_value();

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: GranularModMatrixColors::draw2d(if selected {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: GranularModMatrixColors::draw2d(if selected {
                colors.selection_border
            } else {
                colors.control_border
            }),
            stroke_width: if selected { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        let knob_radius = (card.size.y * 0.28).clamp(16.0, 24.0);
        let knob_center = Vec2::new(
            card.origin.x + 14.0 + knob_radius,
            card.origin.y + card.size.y * 0.56,
        );
        cmds.push(Draw2dCommand::Circle {
            center: knob_center,
            radius: knob_radius,
            fill: GranularModMatrixColors::draw2d(colors.panel_bg),
            stroke: GranularModMatrixColors::draw2d(colors.border_strong),
            stroke_width: 1.5,
            opacity: 1.0,
        });

        let arc_r = knob_radius + 4.0;
        let start_angle = -2.356_194_5f32;
        let total_sweep = 4.712_389f32;
        let seg_sweep = total_sweep / (KNOB_ARC_SEGMENTS as f32);
        let lit_segments = (value * (KNOB_ARC_SEGMENTS as f32)).round() as usize;

        for seg in 0..KNOB_ARC_SEGMENTS {
            let a0 = start_angle + (seg as f32) * seg_sweep + 0.04;
            let a1 = start_angle + ((seg + 1) as f32) * seg_sweep - 0.04;
            let seg_color = if seg < lit_segments {
                accent
            } else {
                colors.meter_track
            };
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(
                    knob_center.x + a0.cos() * arc_r,
                    knob_center.y + a0.sin() * arc_r,
                ),
                end: Vec2::new(
                    knob_center.x + a1.cos() * arc_r,
                    knob_center.y + a1.sin() * arc_r,
                ),
                color: GranularModMatrixColors::draw2d(seg_color),
                width: 2.6,
                opacity: 1.0,
            });
        }

        let needle_angle = start_angle + value * total_sweep;
        cmds.push(Draw2dCommand::Line {
            start: knob_center,
            end: Vec2::new(
                knob_center.x + needle_angle.cos() * (knob_radius - 3.0),
                knob_center.y + needle_angle.sin() * (knob_radius - 3.0),
            ),
            color: GranularModMatrixColors::draw2d(colors.text_primary),
            width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: knob_center,
            radius: 3.0,
            fill: GranularModMatrixColors::draw2d(accent),
            stroke: GranularModMatrixColors::draw2d(accent),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let info_x = knob_center.x + knob_radius + 14.0;
        let info_w = (card.origin.x + card.size.x - info_x - 8.0).max(60.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(info_x, card.origin.y + 8.0, info_w, 18.0),
            macro_slot.name.as_str(),
            11.0,
            GranularModMatrixColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(info_x, card.origin.y + 30.0, info_w, 20.0),
            format_percent(value),
            14.0,
            GranularModMatrixColors::draw2d(colors.text_primary),
        ));

        let bound_count = state.bound_target_count(index);
        let badge_w = info_w.clamp(60.0, 88.0);
        let badge_y = (card.origin.y + card.size.y - 26.0).max(card.origin.y + 52.0);
        push_pill(
            cmds,
            Rect::new(info_x, badge_y, badge_w, 20.0),
            &format_bound_targets(bound_count),
            colors.panel_bg,
            accent,
            colors.text_primary,
            9.5,
        );

        let card_used = cmds.len().saturating_sub(card_start);
        if card_used > max_card_primitives {
            max_card_primitives = card_used;
        }
    }

    (cmds.len().saturating_sub(start_len), max_card_primitives)
}

fn push_matrix_panel(
    state: &GranularModMatrixState,
    layout: &GranularModMatrixLayoutMetrics,
    colors: &GranularModMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.matrix_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: GranularModMatrixColors::draw2d(colors.panel_bg),
        stroke: GranularModMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 200.0, 20.0),
        COPY_SECTION_MATRIX,
        13.0,
        GranularModMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 178.0,
            panel.origin.y + 12.0,
            (layout.page_first_rect.origin.x - panel.origin.x - 188.0).max(120.0),
            18.0,
        ),
        COPY_SECTION_MATRIX_HINT,
        10.5,
        GranularModMatrixColors::draw2d(colors.text_secondary),
    ));

    let first_active = state.active_page == MatrixPage::FirstHalf;
    push_pill(
        cmds,
        layout.page_first_rect,
        COPY_PAGE_FIRST,
        if first_active {
            colors.accent_primary
        } else {
            colors.card_bg
        },
        if first_active {
            colors.selection_border
        } else {
            colors.control_border
        },
        if first_active {
            colors.text_on_accent
        } else {
            colors.text_primary
        },
        10.5,
    );
    push_pill(
        cmds,
        layout.page_second_rect,
        COPY_PAGE_SECOND,
        if !first_active {
            colors.accent_primary
        } else {
            colors.card_bg
        },
        if !first_active {
            colors.selection_border
        } else {
            colors.control_border
        },
        if !first_active {
            colors.text_on_accent
        } else {
            colors.text_primary
        },
        10.5,
    );

    let first_row = layout.matrix_rows[0];
    let col_y = panel.origin.y + 36.0;
    let col_headers: [(f32, f32, &str); 7] = [
        (first_row.row_rect.origin.x + 6.0, 28.0, COPY_COL_SLOT),
        (first_row.enable_rect.origin.x, 38.0, COPY_COL_ENABLE),
        (
            first_row.source_rect.origin.x,
            first_row.source_rect.size.x,
            COPY_COL_SOURCE,
        ),
        (
            first_row.target_rect.origin.x,
            first_row.target_rect.size.x,
            COPY_COL_TARGET,
        ),
        (
            first_row.depth_bar_rect.origin.x,
            first_row.depth_bar_rect.size.x,
            COPY_COL_DEPTH,
        ),
        (first_row.live_dot_rect.origin.x, 32.0, COPY_COL_LIVE),
        (first_row.invert_rect.origin.x, 102.0, COPY_COL_ACTIONS),
    ];
    for (x, w, label) in col_headers {
        cmds.push(Draw2dCommand::text(
            Rect::new(x, col_y, w, 16.0),
            label,
            10.0,
            GranularModMatrixColors::draw2d(colors.text_secondary),
        ));
    }

    let base_idx = state.visible_slot_start();
    for (vis_idx, &row) in layout.matrix_rows.iter().enumerate() {
        let slot_idx = base_idx + vis_idx;
        let slot = &state.slots[slot_idx];
        let highlighted = state.slot_matches_selected_macro(slot) && slot.enabled;
        let depth = slot.sanitized_depth();
        let activity = if slot.enabled {
            slot.sanitized_activity()
        } else {
            0.0
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row.row_rect,
            radii: [5.0; 4],
            fill: GranularModMatrixColors::draw2d(if highlighted {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: GranularModMatrixColors::draw2d(if highlighted {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if highlighted { 1.4 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.row_rect.origin.x + 8.0,
                row.row_rect.origin.y + (row.row_rect.size.y - 12.0) * 0.42,
                26.0,
                16.0,
            ),
            format_slot_index(slot_idx),
            10.5,
            GranularModMatrixColors::draw2d(if slot.enabled {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));

        push_pill(
            cmds,
            row.enable_rect,
            if slot.enabled {
                COPY_STATE_ENABLED
            } else {
                COPY_STATE_DISABLED
            },
            if slot.enabled {
                colors.status_success
            } else {
                colors.panel_bg
            },
            if slot.enabled {
                colors.status_success
            } else {
                colors.control_border
            },
            if slot.enabled {
                colors.text_on_accent
            } else {
                colors.text_secondary
            },
            10.0,
        );

        push_pill(
            cmds,
            row.source_rect,
            mod_source_label(slot.source),
            colors.panel_bg,
            if highlighted {
                colors.selection_border
            } else {
                colors.control_border
            },
            colors.text_primary,
            10.5,
        );

        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.source_rect.origin.x + row.source_rect.size.x + 6.0,
                row.row_rect.origin.y + (row.row_rect.size.y - 12.0) * 0.42,
                16.0,
                16.0,
            ),
            "→",
            11.0,
            GranularModMatrixColors::draw2d(colors.text_secondary),
        ));

        push_pill(
            cmds,
            row.target_rect,
            mod_target_label(slot.target),
            colors.panel_bg,
            colors.control_border,
            colors.text_primary,
            10.5,
        );

        let depth_rect = row.depth_bar_rect;
        let label_w = 48.0;
        let track_rect = Rect::new(
            depth_rect.origin.x,
            depth_rect.origin.y + 3.0,
            (depth_rect.size.x - label_w - 6.0).max(64.0),
            (depth_rect.size.y - 6.0).max(10.0),
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track_rect,
            radii: [4.0; 4],
            fill: GranularModMatrixColors::draw2d(colors.meter_track),
            stroke: GranularModMatrixColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let center_x = track_rect.origin.x + track_rect.size.x * 0.5;
        let half_w = track_rect.size.x * 0.5 - 2.0;
        let fill_w = (depth.abs() * half_w).max(2.0);
        let fill_x = if depth >= 0.0 {
            center_x
        } else {
            center_x - fill_w
        };
        let polarity_color = if slot.enabled {
            colors.depth_polarity_color(depth)
        } else {
            colors.border_strong
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                fill_x,
                track_rect.origin.y + 2.0,
                fill_w,
                (track_rect.size.y - 4.0).max(6.0),
            ),
            radii: [3.0; 4],
            fill: GranularModMatrixColors::draw2d(polarity_color),
            stroke: GranularModMatrixColors::draw2d(polarity_color),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center_x, track_rect.origin.y),
            end: Vec2::new(center_x, track_rect.origin.y + track_rect.size.y),
            color: GranularModMatrixColors::draw2d(colors.text_primary),
            width: 1.4,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                track_rect.origin.x + track_rect.size.x + 6.0,
                depth_rect.origin.y + (depth_rect.size.y - 11.0) * 0.38,
                label_w,
                16.0,
            ),
            format_signed_depth(depth),
            10.5,
            GranularModMatrixColors::draw2d(colors.text_primary),
        ));

        let dot_center = Vec2::new(
            row.live_dot_rect.origin.x + row.live_dot_rect.size.x * 0.5,
            row.live_dot_rect.origin.y + row.live_dot_rect.size.y * 0.5,
        );
        let dot_color = if activity > 0.15 {
            colors.live_dot_active
        } else {
            colors.live_dot_idle
        };
        cmds.push(Draw2dCommand::Circle {
            center: dot_center,
            radius: 4.0 + activity * 3.5,
            fill: GranularModMatrixColors::draw2d(colors.panel_bg),
            stroke: GranularModMatrixColors::draw2d(dot_color),
            stroke_width: 1.4,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: dot_center,
            radius: 2.5 + activity * 2.0,
            fill: GranularModMatrixColors::draw2d(dot_color),
            stroke: GranularModMatrixColors::draw2d(dot_color),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        push_pill(
            cmds,
            row.invert_rect,
            COPY_BTN_INVERT,
            colors.panel_bg,
            colors.control_border,
            colors.text_primary,
            10.0,
        );
        push_pill(
            cmds,
            row.delete_rect,
            COPY_BTN_DELETE,
            colors.panel_bg,
            colors.status_error,
            colors.text_primary,
            10.0,
        );
    }

    cmds.len().saturating_sub(start_len)
}

fn push_footer_bar(
    state: &GranularModMatrixState,
    layout: &GranularModMatrixLayoutMetrics,
    colors: &GranularModMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let footer = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer,
        radii: [8.0; 4],
        fill: GranularModMatrixColors::draw2d(colors.panel_bg),
        stroke: GranularModMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(footer.origin.x + 12.0, footer.origin.y + 17.0, 72.0, 18.0),
        COPY_FOOTER_WINDOW_LABEL,
        11.5,
        GranularModMatrixColors::draw2d(colors.text_secondary),
    ));

    for (idx, kind) in GrainWindowKind::ALL.iter().enumerate() {
        let active = state.summary.window_kind == *kind;
        push_pill(
            cmds,
            layout.window_pill_rects[idx],
            window_kind_label(*kind),
            if active {
                colors.accent_primary
            } else {
                colors.card_bg
            },
            if active {
                colors.selection_border
            } else {
                colors.control_border
            },
            if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            },
            10.5,
        );
    }

    let formant_on = state.summary.formant_preserve;
    push_pill(
        cmds,
        layout.formant_toggle_rect,
        if formant_on {
            COPY_FORMANT_PRESERVE_ON
        } else {
            COPY_FORMANT_PRESERVE_OFF
        },
        if formant_on {
            colors.status_success
        } else {
            colors.card_bg
        },
        if formant_on {
            colors.status_success
        } else {
            colors.control_border
        },
        if formant_on {
            colors.text_on_accent
        } else {
            colors.text_primary
        },
        10.5,
    );

    let status_x = layout.formant_toggle_rect.origin.x + layout.formant_toggle_rect.size.x + 14.0;
    let status_w = (footer.origin.x + footer.size.x - status_x - 12.0).max(80.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(status_x, footer.origin.y + 17.0, status_w, 18.0),
        state.status_note.as_str(),
        10.5,
        GranularModMatrixColors::draw2d(colors.text_secondary),
    ));

    cmds.len().saturating_sub(start_len)
}

pub struct GranularModMatrixView;

impl GranularModMatrixView {
    #[must_use]
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        bounds: Rect,
        theme: &StudioThemeTokens,
        state: &GranularModMatrixState,
    ) -> GranularModMatrixRenderStats {
        let colors = GranularModMatrixColors::from_tokens(theme);
        let layout = GranularModMatrixLayoutMetrics::compute(bounds);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: bounds,
            radii: [0.0; 4],
            fill: GranularModMatrixColors::draw2d(colors.canvas_bg),
            stroke: GranularModMatrixColors::draw2d(colors.canvas_bg),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_bar(state, &layout, &colors, cmds);
        let (macro_primitives, max_macro_card_primitives) =
            push_macro_panel(state, &layout, &colors, cmds);
        let matrix_primitives = push_matrix_panel(state, &layout, &colors, cmds);
        let footer_primitives = push_footer_bar(state, &layout, &colors, cmds);

        cmds.truncate(GRANULAR_MOD_MATRIX_MAX_PRIMITIVES);
        GranularModMatrixRenderStats {
            header_primitives,
            macro_primitives,
            max_macro_card_primitives,
            matrix_primitives,
            footer_primitives,
            total_primitives: cmds.len(),
        }
    }
}

#[must_use]
pub fn hit_test_action(
    state: &GranularModMatrixState,
    bounds: Rect,
    point: Vec2,
) -> Option<GranularModMatrixAction> {
    let layout = GranularModMatrixLayoutMetrics::compute(bounds);

    if rect_contains(layout.clear_btn_rect, point) {
        return Some(GranularModMatrixAction::ClearAllRoutes);
    }
    if rect_contains(layout.reset_btn_rect, point) {
        return Some(GranularModMatrixAction::ResetDefaultRoutes);
    }

    for (index, rect) in layout.macro_card_rects.iter().enumerate() {
        if rect_contains(*rect, point) {
            return Some(GranularModMatrixAction::SelectMacro(index));
        }
    }

    if rect_contains(layout.page_first_rect, point) {
        return Some(GranularModMatrixAction::SetMatrixPage(
            MatrixPage::FirstHalf,
        ));
    }
    if rect_contains(layout.page_second_rect, point) {
        return Some(GranularModMatrixAction::SetMatrixPage(
            MatrixPage::SecondHalf,
        ));
    }

    let base_idx = state.visible_slot_start();
    for (vis_idx, row) in layout.matrix_rows.iter().enumerate() {
        let slot_index = base_idx + vis_idx;
        if rect_contains(row.enable_rect, point) {
            return Some(GranularModMatrixAction::ToggleSlotEnabled(slot_index));
        }
        if rect_contains(row.source_rect, point) {
            return Some(GranularModMatrixAction::CycleSlotSource(slot_index));
        }
        if rect_contains(row.target_rect, point) {
            return Some(GranularModMatrixAction::CycleSlotTarget(slot_index));
        }
        if rect_contains(row.depth_bar_rect, point) {
            let track_w = (row.depth_bar_rect.size.x - 54.0).max(64.0);
            let rel = ((point.x - row.depth_bar_rect.origin.x) / track_w).clamp(0.0, 1.0);
            let depth = (rel * 2.0 - 1.0).clamp(-1.0, 1.0);
            return Some(GranularModMatrixAction::SetSlotDepth { slot_index, depth });
        }
        if rect_contains(row.invert_rect, point) {
            return Some(GranularModMatrixAction::InvertSlotPolarity(slot_index));
        }
        if rect_contains(row.delete_rect, point) {
            return Some(GranularModMatrixAction::DeleteSlot(slot_index));
        }
    }

    for (idx, kind) in GrainWindowKind::ALL.iter().enumerate() {
        if rect_contains(layout.window_pill_rects[idx], point) {
            return Some(GranularModMatrixAction::SelectWindowKind(*kind));
        }
    }
    if rect_contains(layout.formant_toggle_rect, point) {
        return Some(GranularModMatrixAction::ToggleFormantPreserve);
    }

    None
}

#[must_use]
pub fn build_granular_mod_matrix_commands(
    state: &GranularModMatrixState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = tokens_for(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = GranularModMatrixView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_granular_mod_matrix_view(
    state: &GranularModMatrixState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = tokens_for(state.theme_id);
    let colors = GranularModMatrixColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = GranularModMatrixView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_GRANULAR_MOD_MATRIX_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_GRANULAR_MOD_MATRIX_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_GRANULAR_MOD_MATRIX_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_GRANULAR_MOD_MATRIX_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

pub struct GranularModMatrixHarnessApp {
    state: GranularModMatrixState,
    width: f32,
    height: f32,
}

impl GranularModMatrixHarnessApp {
    #[must_use]
    pub fn new(state: GranularModMatrixState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for GranularModMatrixHarnessApp {
    type State = GranularModMatrixState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<GranularModMatrixAction>(ctx) {
            apply_granular_mod_matrix_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_granular_mod_matrix_view(state, Vec2::new(self.width, self.height), builder);
    }
}
