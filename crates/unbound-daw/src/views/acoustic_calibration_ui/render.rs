use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_calibration_ui::copy::{
    COPY_BYPASS_OFF, COPY_BYPASS_ON, COPY_CURVE_SECTION, COPY_DELAY_MS, COPY_EMPTY_CURVE,
    COPY_EMPTY_POINTS, COPY_FREQ_HIGH, COPY_FREQ_LOW, COPY_FREQ_MID_HIGH, COPY_FREQ_MID_LOW,
    COPY_GAIN_BOTTOM, COPY_GAIN_TOP, COPY_GAIN_ZERO, COPY_LEGEND_CORRECTION, COPY_LEGEND_TARGET,
    COPY_PHASE_DEG, COPY_POLARITY_INVERTED, COPY_POLARITY_LABEL, COPY_POLARITY_NORMAL,
    COPY_ROW_NAME, COPY_SUMMARY_BYPASS, COPY_SUMMARY_READY, COPY_TAB_PHASE, COPY_TAB_POINTS,
    COPY_TABLE_SECTION_PHASE, COPY_TABLE_SECTION_POINTS, COPY_TITLE, COPY_WEIGHT_LABEL,
    format_delay_readout, format_footer_metrics, format_phase_readout, format_selected_summary,
    format_smoothing_badge, format_target_badge, format_weight_readout,
};
use crate::views::acoustic_calibration_ui::layout::ConsoleLayoutMetrics;
use crate::views::acoustic_calibration_ui::state::{
    Draw2dPrimitiveCount, MAX_CONSOLE_ROWS, MAX_FOOTER_PRIMITIVES, MAX_HEADER_PRIMITIVES,
    MAX_PHASE_TABLE_PRIMITIVES, MAX_POINTS_LIST_PRIMITIVES, MAX_RESPONSE_CURVE_PRIMITIVES,
    MAX_ROOM_CONSOLE_PRIMITIVES, RoomCalibrationConsoleState, RoomConsoleTab,
    SectionPrimitiveBreakdown,
};
use crate::views::acoustic_calibration_ui::theme_bridge::AcousticCalibrationColors;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn fnv1a_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_ACOUSTIC_CAL_ROOT: u64 = fnv1a_key("daw_acoustic_calibration_root");
pub const KEY_ACOUSTIC_CAL_CANVAS: u64 = fnv1a_key("daw_acoustic_calibration_canvas");

pub struct AcousticCalibrationConsoleView;

impl AcousticCalibrationConsoleView {
    #[must_use]
    pub fn render_with_breakdown(
        cmds: &mut Vec<Draw2dCommand>,
        width: f32,
        height: f32,
        theme_id: DawThemeId,
        state: &RoomCalibrationConsoleState,
    ) -> SectionPrimitiveBreakdown {
        let layout = ConsoleLayoutMetrics::compute(width, height);
        let colors = AcousticCalibrationColors::for_theme(theme_id);
        let start_total = cmds.len();

        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [0.0; 4],
            fill: AcousticCalibrationColors::draw2d(colors.canvas_bg),
            stroke: AcousticCalibrationColors::none(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let header = push_header(state, &layout, &colors, cmds).min(MAX_HEADER_PRIMITIVES);
        let table = match state.active_tab {
            RoomConsoleTab::MeasurementPoints => {
                push_points_list(state, &layout, &colors, cmds).min(MAX_POINTS_LIST_PRIMITIVES)
            }
            RoomConsoleTab::ListenerPhase => {
                push_phase_table(state, &layout, &colors, cmds).min(MAX_PHASE_TABLE_PRIMITIVES)
            }
        };
        let curve =
            push_response_curve(state, &layout, &colors, cmds).min(MAX_RESPONSE_CURVE_PRIMITIVES);
        let footer = push_footer(state, &layout, &colors, cmds).min(MAX_FOOTER_PRIMITIVES);

        let total = cmds
            .len()
            .saturating_sub(start_total)
            .min(MAX_ROOM_CONSOLE_PRIMITIVES);
        if cmds.len().saturating_sub(start_total) > MAX_ROOM_CONSOLE_PRIMITIVES {
            cmds.truncate(start_total.saturating_add(MAX_ROOM_CONSOLE_PRIMITIVES));
        }

        SectionPrimitiveBreakdown {
            header,
            table,
            curve,
            footer,
            total,
        }
    }
}

#[must_use]
pub fn render_room_console_commands(
    state: &RoomCalibrationConsoleState,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
) -> (Vec<Draw2dCommand>, StudioThemeTokens, Draw2dPrimitiveCount) {
    let mut cmds = Vec::with_capacity(256);
    let breakdown = AcousticCalibrationConsoleView::render_with_breakdown(
        &mut cmds, width, height, theme_id, state,
    );
    let tokens = *StudioThemeTokens::for_theme(theme_id);
    (cmds, tokens, Draw2dPrimitiveCount::new(breakdown.total))
}

#[must_use]
pub fn build_room_console_scene(
    state: &RoomCalibrationConsoleState,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
) -> (Vec<String>, StudioThemeTokens, Draw2dPrimitiveCount) {
    let (cmds, tokens, count) = render_room_console_commands(state, theme_id, width, height);
    let labels = cmds
        .into_iter()
        .filter_map(|cmd| match cmd {
            Draw2dCommand::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    (labels, tokens, count)
}

fn push_header(
    state: &RoomCalibrationConsoleState,
    layout: &ConsoleLayoutMetrics,
    colors: &AcousticCalibrationColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let h = layout.header_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: h,
        radii: [6.0; 4],
        fill: AcousticCalibrationColors::draw2d(colors.panel_bg),
        stroke: AcousticCalibrationColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 12.0, h.origin.y + 11.0, 176.0, 22.0),
        COPY_TITLE,
        14.0,
        AcousticCalibrationColors::draw2d(colors.text_primary),
    ));

    if layout.target_badge_rect.size.x >= 40.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.target_badge_rect,
            radii: [4.0; 4],
            fill: AcousticCalibrationColors::draw2d(colors.lcd_bg),
            stroke: AcousticCalibrationColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.target_badge_rect.origin.x + 6.0,
                layout.target_badge_rect.origin.y + 3.0,
                (layout.target_badge_rect.size.x - 12.0).max(1.0),
                16.0,
            ),
            format_target_badge(&state.target_name),
            10.0,
            AcousticCalibrationColors::draw2d(colors.lcd_digits),
        ));
    }

    push_tab_button(
        layout.tab_points_rect,
        COPY_TAB_POINTS,
        state.active_tab == RoomConsoleTab::MeasurementPoints,
        colors,
        cmds,
    );
    push_tab_button(
        layout.tab_phase_rect,
        COPY_TAB_PHASE,
        state.active_tab == RoomConsoleTab::ListenerPhase,
        colors,
        cmds,
    );

    cmds.len().saturating_sub(start)
}

fn push_tab_button(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &AcousticCalibrationColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.selection_border
    } else {
        colors.control_border
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_secondary
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: AcousticCalibrationColors::draw2d(fill),
        stroke: AcousticCalibrationColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 5.0,
            (rect.size.x - 12.0).max(1.0),
            16.0,
        ),
        label,
        11.0,
        AcousticCalibrationColors::draw2d(text_color),
    ));
}

fn push_points_list(
    state: &RoomCalibrationConsoleState,
    layout: &ConsoleLayoutMetrics,
    colors: &AcousticCalibrationColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let card = layout.table_card_rect;
    let body = layout.table_body_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [6.0; 4],
        fill: AcousticCalibrationColors::draw2d(colors.card_bg),
        stroke: AcousticCalibrationColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 12.0,
            card.origin.y + 8.0,
            (card.size.x - 24.0).max(1.0),
            18.0,
        ),
        COPY_TABLE_SECTION_POINTS,
        12.0,
        AcousticCalibrationColors::draw2d(colors.text_primary),
    ));

    let hdr_y = card.origin.y + 30.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(body.origin.x, hdr_y, (body.size.x * 0.45).max(1.0), 16.0),
        COPY_ROW_NAME,
        10.0,
        AcousticCalibrationColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            body.origin.x + body.size.x * 0.48,
            hdr_y,
            (body.size.x * 0.30).max(1.0),
            16.0,
        ),
        COPY_WEIGHT_LABEL,
        10.0,
        AcousticCalibrationColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            body.origin.x + body.size.x * 0.78,
            hdr_y,
            (body.size.x * 0.22).max(1.0),
            16.0,
        ),
        COPY_DELAY_MS,
        10.0,
        AcousticCalibrationColors::draw2d(colors.text_secondary),
    ));

    let rows = state.visible_rows();
    if rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(body.origin.x, body.origin.y + 12.0, body.size.x, 20.0),
            COPY_EMPTY_POINTS,
            11.0,
            AcousticCalibrationColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start);
    }

    let selected = state.clamped_selected_index();
    let max_fit = ((body.size.y / layout.row_height).floor() as usize).clamp(1, MAX_CONSOLE_ROWS);

    for (idx, row) in rows.iter().take(max_fit).enumerate() {
        let ry = body.origin.y + idx as f32 * layout.row_height;
        let row_rect = Rect::new(
            body.origin.x,
            ry,
            body.size.x,
            (layout.row_height - 2.0).max(10.0),
        );
        let is_selected = selected == Some(idx);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [3.0; 4],
            fill: AcousticCalibrationColors::draw2d(if is_selected {
                colors.selection_fill
            } else {
                colors.panel_bg
            }),
            stroke: AcousticCalibrationColors::draw2d(if is_selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 6.0,
                row_rect.origin.y + 3.0,
                (row_rect.size.x * 0.42).max(1.0),
                15.0,
            ),
            row.label.clone(),
            10.5,
            AcousticCalibrationColors::draw2d(colors.text_primary),
        ));

        let bar_x = row_rect.origin.x + row_rect.size.x * 0.48;
        let bar_w = (row_rect.size.x * 0.24).max(16.0);
        let bar_y = row_rect.origin.y + (row_rect.size.y - 6.0) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, 6.0),
            radii: [3.0; 4],
            fill: AcousticCalibrationColors::draw2d(colors.meter_track),
            stroke: AcousticCalibrationColors::none(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let weight = row.sanitized_weight() as f32;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, (bar_w * weight).max(2.0), 6.0),
            radii: [3.0; 4],
            fill: AcousticCalibrationColors::draw2d(colors.meter_fill),
            stroke: AcousticCalibrationColors::none(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + row_rect.size.x * 0.74,
                row_rect.origin.y + 3.0,
                (row_rect.size.x * 0.24).max(1.0),
                15.0,
            ),
            format_weight_readout(row.sanitized_weight()),
            10.0,
            AcousticCalibrationColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.len().saturating_sub(start)
}

fn push_phase_table(
    state: &RoomCalibrationConsoleState,
    layout: &ConsoleLayoutMetrics,
    colors: &AcousticCalibrationColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let card = layout.table_card_rect;
    let body = layout.table_body_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [6.0; 4],
        fill: AcousticCalibrationColors::draw2d(colors.card_bg),
        stroke: AcousticCalibrationColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 12.0,
            card.origin.y + 8.0,
            (card.size.x - 24.0).max(1.0),
            18.0,
        ),
        COPY_TABLE_SECTION_PHASE,
        12.0,
        AcousticCalibrationColors::draw2d(colors.text_primary),
    ));

    let hdr_y = card.origin.y + 30.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(body.origin.x, hdr_y, (body.size.x * 0.34).max(1.0), 16.0),
        COPY_ROW_NAME,
        10.0,
        AcousticCalibrationColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            body.origin.x + body.size.x * 0.36,
            hdr_y,
            (body.size.x * 0.24).max(1.0),
            16.0,
        ),
        COPY_DELAY_MS,
        10.0,
        AcousticCalibrationColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            body.origin.x + body.size.x * 0.62,
            hdr_y,
            (body.size.x * 0.20).max(1.0),
            16.0,
        ),
        COPY_PHASE_DEG,
        10.0,
        AcousticCalibrationColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            body.origin.x + body.size.x * 0.84,
            hdr_y,
            (body.size.x * 0.16).max(1.0),
            16.0,
        ),
        COPY_POLARITY_LABEL,
        10.0,
        AcousticCalibrationColors::draw2d(colors.text_secondary),
    ));

    let rows = state.visible_rows();
    if rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(body.origin.x, body.origin.y + 12.0, body.size.x, 20.0),
            COPY_EMPTY_POINTS,
            11.0,
            AcousticCalibrationColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start);
    }

    let selected = state.clamped_selected_index();
    let max_fit = ((body.size.y / layout.row_height).floor() as usize).clamp(1, MAX_CONSOLE_ROWS);

    for (idx, row) in rows.iter().take(max_fit).enumerate() {
        let ry = body.origin.y + idx as f32 * layout.row_height;
        let row_rect = Rect::new(
            body.origin.x,
            ry,
            body.size.x,
            (layout.row_height - 2.0).max(10.0),
        );
        let is_selected = selected == Some(idx);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [3.0; 4],
            fill: AcousticCalibrationColors::draw2d(if is_selected {
                colors.selection_fill
            } else {
                colors.panel_bg
            }),
            stroke: AcousticCalibrationColors::draw2d(if is_selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 6.0,
                row_rect.origin.y + 3.0,
                (row_rect.size.x * 0.30).max(1.0),
                15.0,
            ),
            row.label.clone(),
            10.5,
            AcousticCalibrationColors::draw2d(colors.text_primary),
        ));

        let delay = row.sanitized_delay_ms();
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + row_rect.size.x * 0.36,
                row_rect.origin.y + 3.0,
                (row_rect.size.x * 0.24).max(1.0),
                15.0,
            ),
            format_delay_readout(delay),
            10.0,
            AcousticCalibrationColors::draw2d(colors.delay_status_color(delay)),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + row_rect.size.x * 0.62,
                row_rect.origin.y + 3.0,
                (row_rect.size.x * 0.20).max(1.0),
                15.0,
            ),
            format_phase_readout(row.sanitized_phase_deg()),
            10.0,
            AcousticCalibrationColors::draw2d(colors.text_secondary),
        ));

        let polarity_text = if row.polarity_inverted {
            COPY_POLARITY_INVERTED
        } else {
            COPY_POLARITY_NORMAL
        };
        let polarity_color = if row.polarity_inverted {
            colors.status_warning
        } else {
            colors.status_active
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + row_rect.size.x * 0.84,
                row_rect.origin.y + 3.0,
                (row_rect.size.x * 0.15).max(1.0),
                15.0,
            ),
            polarity_text,
            10.0,
            AcousticCalibrationColors::draw2d(polarity_color),
        ));
    }

    cmds.len().saturating_sub(start)
}

fn push_response_curve(
    state: &RoomCalibrationConsoleState,
    layout: &ConsoleLayoutMetrics,
    colors: &AcousticCalibrationColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let card = layout.curve_card_rect;
    let plot = layout.curve_plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [6.0; 4],
        fill: AcousticCalibrationColors::draw2d(colors.card_bg),
        stroke: AcousticCalibrationColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 12.0,
            card.origin.y + 8.0,
            (card.size.x - 160.0).max(80.0),
            18.0,
        ),
        COPY_CURVE_SECTION,
        12.0,
        AcousticCalibrationColors::draw2d(colors.text_primary),
    ));

    let legend_x = (card.origin.x + card.size.x - 144.0).max(card.origin.x + 140.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x, card.origin.y + 9.0, 68.0, 16.0),
        COPY_LEGEND_CORRECTION,
        9.5,
        AcousticCalibrationColors::draw2d(colors.curve_correction),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 70.0, card.origin.y + 9.0, 68.0, 16.0),
        COPY_LEGEND_TARGET,
        9.5,
        AcousticCalibrationColors::draw2d(colors.curve_target),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [4.0; 4],
        fill: AcousticCalibrationColors::draw2d(colors.plot_bg),
        stroke: AcousticCalibrationColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let freq_ticks = [
        (20.0_f32, COPY_FREQ_LOW),
        (200.0_f32, COPY_FREQ_MID_LOW),
        (2000.0_f32, COPY_FREQ_MID_HIGH),
        (20000.0_f32, COPY_FREQ_HIGH),
    ];
    for (freq, label) in freq_ticks {
        let x = layout.freq_to_x(freq);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 1.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
            color: AcousticCalibrationColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                (x - 20.0).max(card.origin.x + 2.0),
                plot.origin.y + plot.size.y + 6.0,
                44.0,
                14.0,
            ),
            label,
            9.0,
            AcousticCalibrationColors::draw2d(colors.text_secondary),
        ));
    }

    let db_ticks = [
        (9.0_f32, COPY_GAIN_TOP, false),
        (0.0_f32, COPY_GAIN_ZERO, true),
        (-18.0_f32, COPY_GAIN_BOTTOM, false),
    ];
    for (db, label, is_zero) in db_ticks {
        let y = layout.db_to_y(db);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
            color: AcousticCalibrationColors::draw2d(if is_zero {
                colors.curve_target
            } else {
                colors.grid_major
            }),
            width: if is_zero { 1.4 } else { 1.0 },
            opacity: if is_zero { 0.85 } else { 0.55 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 4.0,
                (y - 7.0).max(plot.origin.y),
                42.0,
                14.0,
            ),
            label,
            9.0,
            AcousticCalibrationColors::draw2d(colors.text_secondary),
        ));
    }

    let points = state.visible_curve_points();
    if points.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + 12.0,
                plot.origin.y + plot.size.y * 0.45,
                (plot.size.x - 24.0).max(1.0),
                18.0,
            ),
            COPY_EMPTY_CURVE,
            11.0,
            AcousticCalibrationColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start);
    }

    let screen_pts: Vec<Vec2> = points
        .iter()
        .map(|&(freq_hz, db)| Vec2::new(layout.freq_to_x(freq_hz), layout.db_to_y(db)))
        .collect();

    if screen_pts.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: screen_pts.clone(),
            color: AcousticCalibrationColors::draw2d(if state.bypass {
                colors.text_secondary
            } else {
                colors.curve_correction
            }),
            width: 2.0,
            closed: false,
            opacity: if state.bypass { 0.55 } else { 0.95 },
        });
    }

    for pt in screen_pts
        .iter()
        .step_by(if screen_pts.len() > 24 { 4 } else { 1 })
    {
        cmds.push(Draw2dCommand::Circle {
            center: *pt,
            radius: 2.6,
            fill: AcousticCalibrationColors::draw2d(colors.curve_correction),
            stroke: AcousticCalibrationColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: if state.bypass { 0.5 } else { 1.0 },
        });
    }

    cmds.len().saturating_sub(start)
}

fn push_footer(
    state: &RoomCalibrationConsoleState,
    layout: &ConsoleLayoutMetrics,
    colors: &AcousticCalibrationColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let f = layout.footer_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: f,
        radii: [6.0; 4],
        fill: AcousticCalibrationColors::draw2d(colors.panel_bg),
        stroke: AcousticCalibrationColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let metrics_text = format_footer_metrics(
        state.visible_rows().len(),
        state.max_delay_ms(),
        state.bypass,
    );
    let summary_text = if state.bypass {
        COPY_SUMMARY_BYPASS.to_string()
    } else if let Some(row) = state.selected_row() {
        format_selected_summary(
            &row.label,
            row.sanitized_delay_ms(),
            row.sanitized_phase_deg(),
            row.polarity_inverted,
        )
    } else {
        COPY_SUMMARY_READY.to_string()
    };

    let left_w = (layout.bypass_button_rect.origin.x - f.origin.x - 20.0).max(60.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(f.origin.x + 12.0, f.origin.y + 5.0, left_w, 15.0),
        format!(
            "{metrics_text} · {}",
            format_smoothing_badge(&state.smoothing_label)
        ),
        10.5,
        AcousticCalibrationColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(f.origin.x + 12.0, f.origin.y + 22.0, left_w, 14.0),
        summary_text,
        9.5,
        AcousticCalibrationColors::draw2d(colors.text_secondary),
    ));

    let btn = layout.bypass_button_rect;
    let btn_fill = if state.bypass {
        colors.status_bypass
    } else {
        colors.status_active
    };
    let btn_label = if state.bypass {
        COPY_BYPASS_ON
    } else {
        COPY_BYPASS_OFF
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: btn,
        radii: [4.0; 4],
        fill: AcousticCalibrationColors::draw2d(btn_fill),
        stroke: AcousticCalibrationColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            btn.origin.x + 6.0,
            btn.origin.y + 5.0,
            (btn.size.x - 12.0).max(1.0),
            16.0,
        ),
        btn_label,
        10.5,
        AcousticCalibrationColors::draw2d(colors.text_on_accent),
    ));

    cmds.len().saturating_sub(start)
}
