use unbound_ui::math::Rect;

use crate::views::tuning_keyboard_panel_ui::model::{
    ADAPTIVE_MODE_LABELS_ZH, AUDITION_TIMBRE_LABELS_ZH, REFERENCE_PITCH_PRESETS_HZ,
    TUNING_CATEGORY_LABELS_ZH, TuningKeyboardPanelAction, TuningKeyboardPanelState,
};

#[derive(Debug, Clone)]
pub struct PanelHitTarget {
    pub rect: Rect,
    pub action: TuningKeyboardPanelAction,
}

#[derive(Debug, Clone)]
pub struct TuningKeyboardPanelLayout {
    pub bounds: Rect,
    pub region_b_rect: Rect,
    pub region_a_rect: Rect,
    pub region_d_rect: Rect,
    pub region_c_rect: Rect,
    pub reference_lcd_rect: Rect,
    pub reference_minus_rect: Rect,
    pub reference_plus_rect: Rect,
    pub reference_preset_rects: Vec<(Rect, f64)>,
    pub adaptive_mode_rects: Vec<(Rect, usize)>,
    pub adaptive_depth_track_rect: Rect,
    pub audition_timbre_rects: Vec<(Rect, usize)>,
    pub category_tab_rects: Vec<(Rect, usize)>,
    pub preset_row_rects: Vec<(Rect, String)>,
    pub step_add_rect: Rect,
    pub step_sort_rect: Rect,
    pub step_reset_rect: Rect,
    pub step_table_header_rect: Rect,
    pub step_row_rects: Vec<(Rect, usize)>,
    pub step_delete_rects: Vec<(Rect, usize)>,
    pub exchange_button_rects: Vec<(Rect, TuningKeyboardPanelAction)>,
    pub mpe_range_badge_rect: Rect,
    pub mpe_error_badge_rect: Rect,
    pub status_banner_rect: Rect,
    pub hit_targets: Vec<PanelHitTarget>,
}

#[must_use]
pub fn rect_contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_tuning_keyboard_panel_layout(
    state: &TuningKeyboardPanelState,
    width: f32,
    height: f32,
) -> TuningKeyboardPanelLayout {
    let w = width.max(640.0);
    let h = height.max(480.0);
    let pad = 10.0;
    let gap = 10.0;
    let inner_w = (w - pad * 2.0).max(600.0);

    let region_b_h = 112.0;
    let region_c_h = 96.0;
    let middle_h = (h - pad * 2.0 - gap * 2.0 - region_b_h - region_c_h).max(220.0);

    let region_b_rect = Rect::new(pad, pad, inner_w, region_b_h);
    let middle_y = pad + region_b_h + gap;
    let left_w = (inner_w * 0.43).clamp(250.0, 500.0);
    let right_w = (inner_w - left_w - gap).max(280.0);

    let region_a_rect = Rect::new(pad, middle_y, left_w, middle_h);
    let region_d_rect = Rect::new(pad + left_w + gap, middle_y, right_w, middle_h);
    let region_c_rect = Rect::new(pad, middle_y + middle_h + gap, inner_w, region_c_h);

    let mut hit_targets = Vec::with_capacity(64);

    let b_inner_x = region_b_rect.origin.x + 12.0;
    let b_inner_w = (region_b_rect.size.x - 24.0).max(560.0);
    let b_row1_y = region_b_rect.origin.y + 30.0;
    let b_row2_y = region_b_rect.origin.y + 68.0;
    let btn_h = 26.0;

    let reference_lcd_rect = Rect::new(b_inner_x, b_row1_y, 118.0, btn_h);
    let reference_minus_rect = Rect::new(b_inner_x + 124.0, b_row1_y, 32.0, btn_h);
    let reference_plus_rect = Rect::new(b_inner_x + 160.0, b_row1_y, 32.0, btn_h);
    hit_targets.push(PanelHitTarget {
        rect: reference_minus_rect,
        action: TuningKeyboardPanelAction::SetReferenceHz(state.selected_reference_hz - 1.0),
    });
    hit_targets.push(PanelHitTarget {
        rect: reference_plus_rect,
        action: TuningKeyboardPanelAction::SetReferenceHz(state.selected_reference_hz + 1.0),
    });

    let mut reference_preset_rects = Vec::with_capacity(REFERENCE_PITCH_PRESETS_HZ.len());
    let mut rx = b_inner_x + 200.0;
    let preset_btn_w = 56.0;
    for &hz in &REFERENCE_PITCH_PRESETS_HZ {
        let rect = Rect::new(rx, b_row1_y, preset_btn_w, btn_h);
        reference_preset_rects.push((rect, hz));
        hit_targets.push(PanelHitTarget {
            rect,
            action: TuningKeyboardPanelAction::SetReferenceHz(hz),
        });
        rx += preset_btn_w + 6.0;
    }

    let timbre_start_x = (rx + 18.0).min(b_inner_x + b_inner_w - 220.0);
    let timbre_avail_w = (b_inner_x + b_inner_w - timbre_start_x).max(160.0);
    let timbre_gap = 6.0;
    let timbre_btn_w = ((timbre_avail_w
        - timbre_gap * (AUDITION_TIMBRE_LABELS_ZH.len().saturating_sub(1) as f32))
        / (AUDITION_TIMBRE_LABELS_ZH.len() as f32))
        .max(40.0);
    let mut audition_timbre_rects = Vec::with_capacity(AUDITION_TIMBRE_LABELS_ZH.len());
    for idx in 0..AUDITION_TIMBRE_LABELS_ZH.len() {
        let rect = Rect::new(
            timbre_start_x + (idx as f32) * (timbre_btn_w + timbre_gap),
            b_row1_y,
            timbre_btn_w,
            btn_h,
        );
        audition_timbre_rects.push((rect, idx));
        hit_targets.push(PanelHitTarget {
            rect,
            action: TuningKeyboardPanelAction::SetAuditionTimbre(idx),
        });
    }

    let mode_area_w = (b_inner_w * 0.54).clamp(260.0, 440.0);
    let mode_gap = 6.0;
    let mode_btn_w = ((mode_area_w
        - mode_gap * (ADAPTIVE_MODE_LABELS_ZH.len().saturating_sub(1) as f32))
        / (ADAPTIVE_MODE_LABELS_ZH.len() as f32))
        .max(54.0);
    let mut adaptive_mode_rects = Vec::with_capacity(ADAPTIVE_MODE_LABELS_ZH.len());
    for idx in 0..ADAPTIVE_MODE_LABELS_ZH.len() {
        let rect = Rect::new(
            b_inner_x + (idx as f32) * (mode_btn_w + mode_gap),
            b_row2_y,
            mode_btn_w,
            btn_h,
        );
        adaptive_mode_rects.push((rect, idx));
        hit_targets.push(PanelHitTarget {
            rect,
            action: TuningKeyboardPanelAction::SetAdaptiveMode(idx),
        });
    }

    let depth_x = b_inner_x + mode_area_w + 96.0;
    let depth_w = (b_inner_x + b_inner_w - depth_x - 48.0).max(80.0);
    let adaptive_depth_track_rect = Rect::new(depth_x, b_row2_y + 4.0, depth_w, 18.0);

    let a_inner_x = region_a_rect.origin.x + 12.0;
    let a_inner_w = (region_a_rect.size.x - 24.0).max(200.0);
    let cat_y = region_a_rect.origin.y + 32.0;
    let cat_cols = 3usize;
    let cat_gap = 6.0;
    let cat_w = ((a_inner_w - cat_gap * ((cat_cols - 1) as f32)) / (cat_cols as f32)).max(56.0);
    let cat_h = 24.0;
    let mut category_tab_rects = Vec::with_capacity(TUNING_CATEGORY_LABELS_ZH.len());
    for idx in 0..TUNING_CATEGORY_LABELS_ZH.len() {
        let col = idx % cat_cols;
        let row = idx / cat_cols;
        let rect = Rect::new(
            a_inner_x + (col as f32) * (cat_w + cat_gap),
            cat_y + (row as f32) * (cat_h + 5.0),
            cat_w,
            cat_h,
        );
        category_tab_rects.push((rect, idx));
        hit_targets.push(PanelHitTarget {
            rect,
            action: TuningKeyboardPanelAction::SelectCategory(idx),
        });
    }

    let preset_list_y = cat_y + (cat_h + 5.0) * 2.0 + 6.0;
    let preset_list_h =
        (region_a_rect.origin.y + region_a_rect.size.y - 10.0 - preset_list_y).max(60.0);
    let preset_row_h = 34.0;
    let preset_row_gap = 5.0;
    let max_visible_presets = ((preset_list_h + preset_row_gap) / (preset_row_h + preset_row_gap))
        .floor()
        .max(1.0) as usize;
    let filtered = state.filtered_presets();
    let mut preset_row_rects = Vec::with_capacity(filtered.len().min(max_visible_presets));
    for (idx, item) in filtered.into_iter().take(max_visible_presets).enumerate() {
        let rect = Rect::new(
            a_inner_x,
            preset_list_y + (idx as f32) * (preset_row_h + preset_row_gap),
            a_inner_w,
            preset_row_h,
        );
        preset_row_rects.push((rect, item.id.clone()));
        hit_targets.push(PanelHitTarget {
            rect,
            action: TuningKeyboardPanelAction::SelectPreset(item.id.clone()),
        });
    }

    let d_inner_x = region_d_rect.origin.x + 12.0;
    let d_inner_w = (region_d_rect.size.x - 24.0).max(240.0);
    let d_toolbar_y = region_d_rect.origin.y + 8.0;
    let tool_btn_h = 24.0;
    let reset_w = 74.0;
    let sort_w = 82.0;
    let add_w = 74.0;
    let step_reset_rect = Rect::new(
        d_inner_x + d_inner_w - reset_w,
        d_toolbar_y,
        reset_w,
        tool_btn_h,
    );
    let step_sort_rect = Rect::new(
        step_reset_rect.origin.x - 6.0 - sort_w,
        d_toolbar_y,
        sort_w,
        tool_btn_h,
    );
    let step_add_rect = Rect::new(
        step_sort_rect.origin.x - 6.0 - add_w,
        d_toolbar_y,
        add_w,
        tool_btn_h,
    );
    hit_targets.push(PanelHitTarget {
        rect: step_add_rect,
        action: TuningKeyboardPanelAction::AddScaleStep,
    });
    hit_targets.push(PanelHitTarget {
        rect: step_sort_rect,
        action: TuningKeyboardPanelAction::SortScaleSteps,
    });
    hit_targets.push(PanelHitTarget {
        rect: step_reset_rect,
        action: TuningKeyboardPanelAction::ResetToActivePreset,
    });

    let step_table_header_rect =
        Rect::new(d_inner_x, region_d_rect.origin.y + 38.0, d_inner_w, 22.0);
    let step_rows_y = step_table_header_rect.origin.y + step_table_header_rect.size.y + 4.0;
    let step_rows_avail_h =
        (region_d_rect.origin.y + region_d_rect.size.y - 10.0 - step_rows_y).max(56.0);
    let step_row_h = 26.0;
    let step_row_gap = 4.0;
    let max_visible_steps = ((step_rows_avail_h + step_row_gap) / (step_row_h + step_row_gap))
        .floor()
        .max(1.0) as usize;
    let del_btn_w = 44.0;
    let mut step_row_rects = Vec::with_capacity(state.step_rows.len().min(max_visible_steps));
    let mut step_delete_rects = Vec::with_capacity(state.step_rows.len().min(max_visible_steps));
    for idx in 0..state.step_rows.len().min(max_visible_steps) {
        let row_y = step_rows_y + (idx as f32) * (step_row_h + step_row_gap);
        let row_rect = Rect::new(d_inner_x, row_y, d_inner_w, step_row_h);
        let del_rect = Rect::new(
            d_inner_x + d_inner_w - del_btn_w - 4.0,
            row_y + 3.0,
            del_btn_w,
            step_row_h - 6.0,
        );
        step_delete_rects.push((del_rect, idx));
        hit_targets.push(PanelHitTarget {
            rect: del_rect,
            action: TuningKeyboardPanelAction::RemoveScaleStep(idx),
        });
        let select_rect = Rect::new(
            d_inner_x,
            row_y,
            (d_inner_w - del_btn_w - 10.0).max(40.0),
            step_row_h,
        );
        step_row_rects.push((row_rect, idx));
        hit_targets.push(PanelHitTarget {
            rect: select_rect,
            action: TuningKeyboardPanelAction::SelectScaleStep(idx),
        });
    }

    let c_inner_x = region_c_rect.origin.x + 12.0;
    let c_inner_w = (region_c_rect.size.x - 24.0).max(560.0);
    let c_row1_y = region_c_rect.origin.y + 30.0;
    let c_btn_h = 26.0;
    let c_actions: [(f32, TuningKeyboardPanelAction); 5] = [
        (82.0, TuningKeyboardPanelAction::RequestImportScl),
        (82.0, TuningKeyboardPanelAction::RequestExportScl),
        (84.0, TuningKeyboardPanelAction::RequestImportKbm),
        (84.0, TuningKeyboardPanelAction::RequestExportKbm),
        (124.0, TuningKeyboardPanelAction::RequestExportMtsSysex),
    ];
    let mut exchange_button_rects = Vec::with_capacity(c_actions.len());
    let mut cx = c_inner_x;
    for (bw, action) in c_actions {
        let rect = Rect::new(cx, c_row1_y, bw, c_btn_h);
        exchange_button_rects.push((rect, action.clone()));
        hit_targets.push(PanelHitTarget { rect, action });
        cx += bw + 6.0;
    }

    let badge_avail_w = (c_inner_x + c_inner_w - cx - 8.0).max(160.0);
    let badge_w = ((badge_avail_w - 8.0) * 0.5).max(76.0);
    let mpe_range_badge_rect = Rect::new(cx + 8.0, c_row1_y, badge_w, c_btn_h);
    let mpe_error_badge_rect = Rect::new(cx + 8.0 + badge_w + 8.0, c_row1_y, badge_w, c_btn_h);
    let status_banner_rect = Rect::new(c_inner_x, region_c_rect.origin.y + 64.0, c_inner_w, 22.0);

    TuningKeyboardPanelLayout {
        bounds: Rect::new(0.0, 0.0, w, h),
        region_b_rect,
        region_a_rect,
        region_d_rect,
        region_c_rect,
        reference_lcd_rect,
        reference_minus_rect,
        reference_plus_rect,
        reference_preset_rects,
        adaptive_mode_rects,
        adaptive_depth_track_rect,
        audition_timbre_rects,
        category_tab_rects,
        preset_row_rects,
        step_add_rect,
        step_sort_rect,
        step_reset_rect,
        step_table_header_rect,
        step_row_rects,
        step_delete_rects,
        exchange_button_rects,
        mpe_range_badge_rect,
        mpe_error_badge_rect,
        status_banner_rect,
        hit_targets,
    }
}

#[must_use]
pub fn hit_test_tuning_keyboard_panel(
    state: &TuningKeyboardPanelState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<TuningKeyboardPanelAction> {
    let layout = compute_tuning_keyboard_panel_layout(state, width, height);
    if rect_contains_point(layout.adaptive_depth_track_rect, x, y) {
        let ratio = ((x - layout.adaptive_depth_track_rect.origin.x)
            / layout.adaptive_depth_track_rect.size.x.max(1.0))
        .clamp(0.0, 1.0);
        return Some(TuningKeyboardPanelAction::SetAdaptiveDepth(ratio));
    }
    for target in &layout.hit_targets {
        if rect_contains_point(target.rect, x, y) {
            return Some(target.action.clone());
        }
    }
    None
}
