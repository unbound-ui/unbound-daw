use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::StudioThemeTokens;
use crate::views::tuning_keyboard_panel_ui::layout::{
    TuningKeyboardPanelLayout, compute_tuning_keyboard_panel_layout,
};
use crate::views::tuning_keyboard_panel_ui::model::{
    ADAPTIVE_MODE_LABELS_ZH, AUDITION_TIMBRE_LABELS_ZH, COPY_BTN_ADD_STEP, COPY_BTN_DELETE_STEP,
    COPY_BTN_EXPORT_KBM, COPY_BTN_EXPORT_MTS, COPY_BTN_EXPORT_SCL, COPY_BTN_IMPORT_KBM,
    COPY_BTN_IMPORT_SCL, COPY_BTN_RESET_PRESET, COPY_BTN_SORT_STEPS, COPY_COL_CENTS,
    COPY_COL_DEGREE, COPY_COL_DEVIATION, COPY_COL_INPUT, COPY_COL_TYPE, COPY_LABEL_ADAPTIVE_DEPTH,
    COPY_SECTION_EXCHANGE, COPY_SECTION_PRESETS, COPY_SECTION_REFERENCE, COPY_SECTION_STEP_EDITOR,
    COPY_TAG_CENTS, COPY_TAG_RATIO, TUNING_CATEGORY_LABELS_ZH, TuningKeyboardPanelAction,
    TuningKeyboardPanelState,
};

pub const MAX_TUNING_KEYBOARD_PANEL_COMMANDS: usize = 1050;

#[must_use]
const fn to_draw2d(color: Rgba8) -> Draw2dColor {
    color.to_draw2d()
}

#[must_use]
const fn to_draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
    color.with_alpha(alpha).to_draw2d()
}

fn push_card(cmds: &mut Vec<Draw2dCommand>, rect: Rect, title: &str, tokens: &StudioThemeTokens) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: to_draw2d(tokens.surface.card),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 8.0,
            (rect.size.x - 24.0).max(80.0),
            18.0,
        ),
        title,
        12.5,
        to_draw2d(tokens.text.primary),
    ));
}

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    tokens: &StudioThemeTokens,
) {
    let fill = if active {
        tokens.accent.primary
    } else {
        tokens.surface.overlay
    };
    let stroke = if active {
        tokens.accent.selection_border
    } else {
        tokens.border.control_border
    };
    let text_color = if active {
        tokens.text.on_accent
    } else {
        tokens.text.primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: to_draw2d(fill),
        stroke: to_draw2d(stroke),
        stroke_width: if active { 1.5 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - 14.0) * 0.5).max(2.0),
            (rect.size.x - 12.0).max(16.0),
            15.0,
        ),
        label,
        10.5,
        to_draw2d(text_color),
    ));
}

fn render_region_b(
    cmds: &mut Vec<Draw2dCommand>,
    state: &TuningKeyboardPanelState,
    layout: &TuningKeyboardPanelLayout,
    tokens: &StudioThemeTokens,
) {
    push_card(cmds, layout.region_b_rect, COPY_SECTION_REFERENCE, tokens);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.reference_lcd_rect,
        radii: [5.0; 4],
        fill: to_draw2d(tokens.lcd.background),
        stroke: to_draw2d(tokens.lcd.border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.reference_lcd_rect.origin.x + 8.0,
            layout.reference_lcd_rect.origin.y + 5.0,
            (layout.reference_lcd_rect.size.x - 16.0).max(40.0),
            16.0,
        ),
        format!("A4 = {:.1} Hz", state.selected_reference_hz),
        11.5,
        to_draw2d(tokens.lcd.primary_digits),
    ));

    push_button(cmds, layout.reference_minus_rect, "-1", false, tokens);
    push_button(cmds, layout.reference_plus_rect, "+1", false, tokens);

    for &(rect, hz) in &layout.reference_preset_rects {
        let active = (state.selected_reference_hz - hz).abs() < 0.05;
        push_button(cmds, rect, &format!("{hz:.0}"), active, tokens);
    }

    for &(rect, idx) in &layout.audition_timbre_rects {
        let label = AUDITION_TIMBRE_LABELS_ZH.get(idx).copied().unwrap_or("");
        push_button(
            cmds,
            rect,
            label,
            state.audition_timbre_index == idx,
            tokens,
        );
    }

    for &(rect, idx) in &layout.adaptive_mode_rects {
        let label = ADAPTIVE_MODE_LABELS_ZH.get(idx).copied().unwrap_or("");
        push_button(cmds, rect, label, state.adaptive_mode_index == idx, tokens);
    }

    let track = layout.adaptive_depth_track_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(track.origin.x - 86.0, track.origin.y + 1.0, 82.0, 16.0),
        COPY_LABEL_ADAPTIVE_DEPTH,
        10.5,
        to_draw2d(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [6.0; 4],
        fill: to_draw2d(tokens.surface.canvas),
        stroke: to_draw2d(tokens.border.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let depth_clamped = state.adaptive_depth.clamp(0.0, 1.0);
    let fill_w = (track.size.x * depth_clamped).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
        radii: [6.0; 4],
        fill: to_draw2d(tokens.accent.primary),
        stroke: to_draw2d(tokens.accent.selection_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let pct = (depth_clamped * 100.0).round() as u32;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            track.origin.x + track.size.x + 6.0,
            track.origin.y + 1.0,
            42.0,
            16.0,
        ),
        format!("{pct}%"),
        11.0,
        to_draw2d(tokens.text.primary),
    ));
}

fn render_region_a(
    cmds: &mut Vec<Draw2dCommand>,
    state: &TuningKeyboardPanelState,
    layout: &TuningKeyboardPanelLayout,
    tokens: &StudioThemeTokens,
) {
    push_card(cmds, layout.region_a_rect, COPY_SECTION_PRESETS, tokens);

    for &(rect, idx) in &layout.category_tab_rects {
        let label = TUNING_CATEGORY_LABELS_ZH.get(idx).copied().unwrap_or("");
        push_button(
            cmds,
            rect,
            label,
            state.active_category_index == idx,
            tokens,
        );
    }

    let filtered = state.filtered_presets();
    for (row_idx, (rect, preset_id)) in layout.preset_row_rects.iter().enumerate() {
        let Some(item) = filtered.get(row_idx) else {
            continue;
        };
        let is_active = item.is_active || item.id == *preset_id && item.is_active;
        let fill = if is_active {
            tokens.accent.selection_fill
        } else {
            tokens.surface.overlay
        };
        let stroke = if is_active {
            tokens.accent.selection_border
        } else {
            tokens.border.subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *rect,
            radii: [6.0; 4],
            fill: to_draw2d(fill),
            stroke: to_draw2d(stroke),
            stroke_width: if is_active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 4.0,
                (rect.size.x - 16.0).max(80.0),
                15.0,
            ),
            item.name_zh.as_str(),
            11.0,
            to_draw2d(tokens.text.primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 19.0,
                (rect.size.x - 16.0).max(80.0),
                13.0,
            ),
            format!(
                "{} · {} 级 · 最大偏差 ±{:.2} 音分",
                item.category_label_zh, item.degree_count, item.max_deviation_cents
            ),
            9.5,
            to_draw2d(tokens.text.secondary),
        ));
    }
}

fn render_region_d(
    cmds: &mut Vec<Draw2dCommand>,
    state: &TuningKeyboardPanelState,
    layout: &TuningKeyboardPanelLayout,
    tokens: &StudioThemeTokens,
) {
    push_card(cmds, layout.region_d_rect, COPY_SECTION_STEP_EDITOR, tokens);

    push_button(cmds, layout.step_add_rect, COPY_BTN_ADD_STEP, false, tokens);
    push_button(
        cmds,
        layout.step_sort_rect,
        COPY_BTN_SORT_STEPS,
        false,
        tokens,
    );
    push_button(
        cmds,
        layout.step_reset_rect,
        COPY_BTN_RESET_PRESET,
        false,
        tokens,
    );

    let hdr = layout.step_table_header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [4.0; 4],
        fill: to_draw2d(tokens.surface.panel),
        stroke: to_draw2d(tokens.border.divider),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let col_deg_x = hdr.origin.x + 6.0;
    let col_inp_x = hdr.origin.x + hdr.size.x * 0.22;
    let col_cnt_x = hdr.origin.x + hdr.size.x * 0.50;
    let col_dev_x = hdr.origin.x + hdr.size.x * 0.67;
    let col_typ_x = hdr.origin.x + hdr.size.x * 0.82;

    for (x, label) in [
        (col_deg_x, COPY_COL_DEGREE),
        (col_inp_x, COPY_COL_INPUT),
        (col_cnt_x, COPY_COL_CENTS),
        (col_dev_x, COPY_COL_DEVIATION),
        (col_typ_x, COPY_COL_TYPE),
    ] {
        cmds.push(Draw2dCommand::text(
            Rect::new(x, hdr.origin.y + 4.0, 96.0, 14.0),
            label,
            10.0,
            to_draw2d(tokens.text.secondary),
        ));
    }

    for (row_pos, &(row_rect, step_idx)) in layout.step_row_rects.iter().enumerate() {
        let Some(step) = state.step_rows.get(step_idx) else {
            continue;
        };
        let is_selected = state.selected_step_index == Some(step_idx);
        let fill = if is_selected {
            tokens.accent.selection_fill
        } else if row_pos % 2 == 0 {
            tokens.surface.overlay
        } else {
            tokens.surface.panel
        };
        let stroke = if is_selected {
            tokens.accent.selection_border
        } else {
            tokens.border.subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [4.0; 4],
            fill: to_draw2d(fill),
            stroke: to_draw2d(stroke),
            stroke_width: if is_selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        let text_y = row_rect.origin.y + 6.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(
                col_deg_x,
                text_y,
                (col_inp_x - col_deg_x - 4.0).max(40.0),
                14.0,
            ),
            format!("{:02} {}", step.degree_index, step.label_zh),
            10.5,
            to_draw2d(tokens.text.primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                col_inp_x,
                text_y,
                (col_cnt_x - col_inp_x - 4.0).max(50.0),
                14.0,
            ),
            step.raw_input.as_str(),
            10.5,
            to_draw2d(tokens.text.primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                col_cnt_x,
                text_y,
                (col_dev_x - col_cnt_x - 4.0).max(46.0),
                14.0,
            ),
            format!("{:.2}", step.resolved_cents),
            10.5,
            to_draw2d(tokens.text.secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                col_dev_x,
                text_y,
                (col_typ_x - col_dev_x - 4.0).max(44.0),
                14.0,
            ),
            format!("{:+.2}", step.deviation_12tet_cents),
            10.5,
            to_draw2d(tokens.text.primary),
        ));
        let type_tag = if step.is_ratio {
            COPY_TAG_RATIO
        } else {
            COPY_TAG_CENTS
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(col_typ_x, text_y, 34.0, 14.0),
            type_tag,
            10.0,
            to_draw2d(tokens.text.secondary),
        ));

        if let Some(&(del_rect, _)) = layout.step_delete_rects.get(row_pos) {
            push_button(cmds, del_rect, COPY_BTN_DELETE_STEP, false, tokens);
        }
    }
}

fn render_region_c(
    cmds: &mut Vec<Draw2dCommand>,
    state: &TuningKeyboardPanelState,
    layout: &TuningKeyboardPanelLayout,
    tokens: &StudioThemeTokens,
) {
    push_card(cmds, layout.region_c_rect, COPY_SECTION_EXCHANGE, tokens);

    for (rect, action) in &layout.exchange_button_rects {
        let label = match action {
            TuningKeyboardPanelAction::RequestImportScl => COPY_BTN_IMPORT_SCL,
            TuningKeyboardPanelAction::RequestExportScl => COPY_BTN_EXPORT_SCL,
            TuningKeyboardPanelAction::RequestImportKbm => COPY_BTN_IMPORT_KBM,
            TuningKeyboardPanelAction::RequestExportKbm => COPY_BTN_EXPORT_KBM,
            TuningKeyboardPanelAction::RequestExportMtsSysex => COPY_BTN_EXPORT_MTS,
            _ => "",
        };
        let is_primary = matches!(action, TuningKeyboardPanelAction::RequestExportMtsSysex);
        push_button(cmds, *rect, label, is_primary, tokens);
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mpe_range_badge_rect,
        radii: [5.0; 4],
        fill: to_draw2d(tokens.surface.overlay),
        stroke: to_draw2d(tokens.border.strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.mpe_range_badge_rect.origin.x + 8.0,
            layout.mpe_range_badge_rect.origin.y + 6.0,
            (layout.mpe_range_badge_rect.size.x - 16.0).max(50.0),
            15.0,
        ),
        format!("MPE 弯音 ±{} 半音", state.mpe_bend_range_semitones),
        10.5,
        to_draw2d(tokens.text.primary),
    ));

    let error_stroke = if state.mpe_max_error_cents <= 0.01 {
        tokens.status.success
    } else if state.mpe_max_error_cents <= 0.1 {
        tokens.status.warning
    } else {
        tokens.status.error
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mpe_error_badge_rect,
        radii: [5.0; 4],
        fill: to_draw2d(tokens.surface.overlay),
        stroke: to_draw2d(error_stroke),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.mpe_error_badge_rect.origin.x + 8.0,
            layout.mpe_error_badge_rect.origin.y + 6.0,
            (layout.mpe_error_badge_rect.size.x - 16.0).max(50.0),
            15.0,
        ),
        format!("最大误差 {:.3} 音分", state.mpe_max_error_cents),
        10.5,
        to_draw2d(tokens.text.primary),
    ));

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(
            layout.status_banner_rect.origin.x,
            layout.status_banner_rect.origin.y - 2.0,
        ),
        end: Vec2::new(
            layout.status_banner_rect.origin.x + layout.status_banner_rect.size.x,
            layout.status_banner_rect.origin.y - 2.0,
        ),
        color: to_draw2d_alpha(tokens.border.divider, 180),
        width: 1.0,
        opacity: 1.0,
    });

    if let Some(banner) = &state.status_banner_zh {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.status_banner_rect.origin.x + 4.0,
                layout.status_banner_rect.origin.y + 3.0,
                (layout.status_banner_rect.size.x - 8.0).max(80.0),
                16.0,
            ),
            banner.as_str(),
            10.5,
            to_draw2d(tokens.text.secondary),
        ));
    }
}

#[must_use]
pub fn render_tuning_keyboard_panel(
    state: &TuningKeyboardPanelState,
    tokens: &StudioThemeTokens,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let layout = compute_tuning_keyboard_panel_layout(state, width, height);
    let mut cmds = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.bounds,
        radii: [10.0; 4],
        fill: to_draw2d(tokens.surface.panel),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    render_region_b(&mut cmds, state, &layout, tokens);
    render_region_a(&mut cmds, state, &layout, tokens);
    render_region_d(&mut cmds, state, &layout, tokens);
    render_region_c(&mut cmds, state, &layout, tokens);

    if cmds.len() > MAX_TUNING_KEYBOARD_PANEL_COMMANDS {
        cmds.truncate(MAX_TUNING_KEYBOARD_PANEL_COMMANDS);
    }

    cmds
}
