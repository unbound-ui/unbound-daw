use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};

use crate::views::drum_step_sequencer_ui::state::{
    Draw2dRect, DrumStepSequencerHitTarget, DrumStepSequencerLayoutMetrics,
    DrumStepSequencerViewState, MAX_VISIBLE_ROWS, STEPS_PER_PAGE,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarGeometry {
    pub rect: Draw2dRect,
    pub step_count_rects: [Draw2dRect; 3],
    pub page_tab_rects: Vec<Draw2dRect>,
    pub groove_selector_rect: Draw2dRect,
    pub swing_slider_rect: Draw2dRect,
    pub swing_value_rect: Draw2dRect,
    pub bake_midi_rect: Draw2dRect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixGeometry {
    pub rect: Draw2dRect,
    pub header_rect: Draw2dRect,
    pub label_col_width: f32,
    pub grid_origin_x: f32,
    pub grid_width: f32,
    pub step_col_width: f32,
    pub row_height: f32,
    pub rendered_rows: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepperControlGeometry {
    pub row_rect: Draw2dRect,
    pub minus_rect: Draw2dRect,
    pub value_rect: Draw2dRect,
    pub plus_rect: Draw2dRect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EuclideanPanelGeometry {
    pub rect: Draw2dRect,
    pub header_rect: Draw2dRect,
    pub mode_toggle_rect: Draw2dRect,
    pub visual_rect: Draw2dRect,
    pub wheel_center: Vec2,
    pub wheel_radius: f32,
    pub steppers: [StepperControlGeometry; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubLaneGeometry {
    pub rect: Draw2dRect,
    pub header_rect: Draw2dRect,
    pub mode_tab_rects: [Draw2dRect; 4],
    pub plot_rect: Draw2dRect,
    pub bar_slot_width: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumStepSequencerGeometry {
    pub viewport: Draw2dRect,
    pub toolbar: ToolbarGeometry,
    pub matrix: MatrixGeometry,
    pub euclidean: EuclideanPanelGeometry,
    pub sub_lane: SubLaneGeometry,
}

#[must_use]
pub fn compute_drum_step_sequencer_geometry(
    viewport: Draw2dRect,
    state: &DrumStepSequencerViewState,
    row_count: usize,
) -> DrumStepSequencerGeometry {
    let vw = viewport.size.x.max(320.0);
    let vh = viewport.size.y.max(240.0);
    let vx = viewport.origin.x;
    let vy = viewport.origin.y;
    let pad = 8.0_f32;
    let gap = 8.0_f32;

    let toolbar_h = 40.0_f32;
    let sub_lane_h = (vh * 0.24).clamp(96.0, 148.0);
    let toolbar_rect = Rect::new(vx + pad, vy + pad, (vw - pad * 2.0).max(200.0), toolbar_h);

    let middle_y = toolbar_rect.origin.y + toolbar_rect.size.y + gap;
    let middle_h = (vh - pad * 2.0 - toolbar_h - sub_lane_h - gap * 2.0).max(120.0);
    let euclidean_w = (vw * 0.26).clamp(210.0, 290.0);
    let matrix_w = (toolbar_rect.size.x - euclidean_w - gap).max(200.0);

    let matrix_rect = Rect::new(toolbar_rect.origin.x, middle_y, matrix_w, middle_h);
    let euclidean_rect = Rect::new(
        matrix_rect.origin.x + matrix_rect.size.x + gap,
        middle_y,
        (toolbar_rect.size.x - matrix_w - gap).max(140.0),
        middle_h,
    );
    let sub_lane_rect = Rect::new(
        toolbar_rect.origin.x,
        middle_y + middle_h + gap,
        toolbar_rect.size.x,
        sub_lane_h,
    );

    let toolbar = build_toolbar_geometry(toolbar_rect, state.page_count());
    let matrix = build_matrix_geometry(matrix_rect, row_count);
    let euclidean = build_euclidean_geometry(euclidean_rect);
    let sub_lane = build_sub_lane_geometry(sub_lane_rect, matrix.grid_origin_x, matrix.grid_width);

    DrumStepSequencerGeometry {
        viewport,
        toolbar,
        matrix,
        euclidean,
        sub_lane,
    }
}

fn build_toolbar_geometry(rect: Draw2dRect, page_count: u8) -> ToolbarGeometry {
    let inner_y = rect.origin.y + 6.0;
    let btn_h = (rect.size.y - 12.0).max(20.0);
    let mut cursor_x = rect.origin.x + 8.0;

    let step_btn_w = 50.0_f32;
    let mut step_count_rects = [Rect::ZERO; 3];
    for slot in &mut step_count_rects {
        *slot = Rect::new(cursor_x, inner_y, step_btn_w, btn_h);
        cursor_x += step_btn_w + 4.0;
    }
    cursor_x += 6.0;

    let pages = usize::from(page_count.clamp(1, 4));
    let page_btn_w = 48.0_f32;
    let mut page_tab_rects = Vec::with_capacity(pages);
    for _ in 0..pages {
        page_tab_rects.push(Rect::new(cursor_x, inner_y, page_btn_w, btn_h));
        cursor_x += page_btn_w + 4.0;
    }

    let bake_w = 104.0_f32;
    let bake_midi_rect = Rect::new(
        (rect.origin.x + rect.size.x - bake_w - 8.0).max(cursor_x + 4.0),
        inner_y,
        bake_w,
        btn_h,
    );

    let swing_val_w = 48.0_f32;
    let swing_slider_w = 88.0_f32;
    let swing_value_rect = Rect::new(
        (bake_midi_rect.origin.x - swing_val_w - 8.0).max(cursor_x + 4.0),
        inner_y,
        swing_val_w,
        btn_h,
    );
    let swing_slider_rect = Rect::new(
        (swing_value_rect.origin.x - swing_slider_w - 6.0).max(cursor_x + 4.0),
        inner_y + 4.0,
        swing_slider_w,
        (btn_h - 8.0).max(12.0),
    );

    let groove_x = cursor_x + 8.0;
    let groove_w = (swing_slider_rect.origin.x - groove_x - 62.0).clamp(80.0, 180.0);
    let groove_selector_rect = Rect::new(groove_x, inner_y, groove_w, btn_h);

    ToolbarGeometry {
        rect,
        step_count_rects,
        page_tab_rects,
        groove_selector_rect,
        swing_slider_rect,
        swing_value_rect,
        bake_midi_rect,
    }
}

fn build_matrix_geometry(rect: Draw2dRect, row_count: usize) -> MatrixGeometry {
    let header_h = 22.0_f32;
    let header_rect = Rect::new(rect.origin.x, rect.origin.y, rect.size.x, header_h);
    let label_col_width = (rect.size.x * 0.22).clamp(112.0, 152.0);
    let grid_origin_x = rect.origin.x + label_col_width + 6.0;
    let grid_width = (rect.size.x - label_col_width - 12.0).max(128.0);
    let step_col_width = grid_width / f32::from(STEPS_PER_PAGE);

    let body_h = (rect.size.y - header_h - 6.0).max(40.0);
    let rendered_rows = row_count.min(MAX_VISIBLE_ROWS);
    let divisor = rendered_rows.max(1) as f32;
    let row_height = (body_h / divisor).clamp(16.0, 34.0);

    MatrixGeometry {
        rect,
        header_rect,
        label_col_width,
        grid_origin_x,
        grid_width,
        step_col_width,
        row_height,
        rendered_rows,
    }
}

fn build_euclidean_geometry(rect: Draw2dRect) -> EuclideanPanelGeometry {
    let header_h = 30.0_f32;
    let header_rect = Rect::new(
        rect.origin.x + 8.0,
        rect.origin.y + 6.0,
        rect.size.x - 16.0,
        header_h,
    );
    let toggle_w = 72.0_f32;
    let mode_toggle_rect = Rect::new(
        header_rect.origin.x + header_rect.size.x - toggle_w,
        header_rect.origin.y + 2.0,
        toggle_w,
        24.0,
    );

    let stepper_h = 24.0_f32;
    let steppers_total_h = stepper_h * 3.0 + 16.0;
    let visual_y = header_rect.origin.y + header_rect.size.y + 6.0;
    let visual_h = (rect.size.y - header_h - steppers_total_h - 24.0).max(76.0);
    let visual_rect = Rect::new(
        rect.origin.x + 8.0,
        visual_y,
        (rect.size.x - 16.0).max(80.0),
        visual_h,
    );

    let wheel_center = Vec2::new(
        visual_rect.origin.x + visual_rect.size.x * 0.5,
        visual_rect.origin.y + visual_rect.size.y * 0.5,
    );
    let wheel_radius = (visual_rect.size.x.min(visual_rect.size.y) * 0.42).max(24.0);

    let stepper_base_y = visual_rect.origin.y + visual_rect.size.y + 8.0;
    let row_w = (rect.size.x - 16.0).max(120.0);
    let btn_w = 24.0_f32;
    let val_w = 34.0_f32;

    let make_stepper = |idx: usize| -> StepperControlGeometry {
        let y = stepper_base_y + (idx as f32) * (stepper_h + 4.0);
        let row_rect = Rect::new(rect.origin.x + 8.0, y, row_w, stepper_h);
        let plus_rect = Rect::new(
            row_rect.origin.x + row_w - btn_w,
            y + 1.0,
            btn_w,
            stepper_h - 2.0,
        );
        let value_rect = Rect::new(
            plus_rect.origin.x - val_w - 4.0,
            y + 1.0,
            val_w,
            stepper_h - 2.0,
        );
        let minus_rect = Rect::new(
            value_rect.origin.x - btn_w - 4.0,
            y + 1.0,
            btn_w,
            stepper_h - 2.0,
        );
        StepperControlGeometry {
            row_rect,
            minus_rect,
            value_rect,
            plus_rect,
        }
    };

    EuclideanPanelGeometry {
        rect,
        header_rect,
        mode_toggle_rect,
        visual_rect,
        wheel_center,
        wheel_radius,
        steppers: [make_stepper(0), make_stepper(1), make_stepper(2)],
    }
}

fn build_sub_lane_geometry(
    rect: Draw2dRect,
    matrix_grid_x: f32,
    matrix_grid_w: f32,
) -> SubLaneGeometry {
    let header_h = 26.0_f32;
    let header_rect = Rect::new(
        rect.origin.x + 8.0,
        rect.origin.y + 4.0,
        rect.size.x - 16.0,
        header_h,
    );
    let tab_w = 72.0_f32;
    let mut mode_tab_rects = [Rect::ZERO; 4];
    for (idx, slot) in mode_tab_rects.iter_mut().enumerate() {
        *slot = Rect::new(
            header_rect.origin.x + (idx as f32) * (tab_w + 6.0),
            header_rect.origin.y + 2.0,
            tab_w,
            22.0,
        );
    }

    let plot_x = matrix_grid_x.max(rect.origin.x + 12.0);
    let plot_w = matrix_grid_w.min((rect.origin.x + rect.size.x - 12.0 - plot_x).max(128.0));
    let plot_y = header_rect.origin.y + header_rect.size.y + 6.0;
    let plot_h = (rect.origin.y + rect.size.y - plot_y - 8.0).max(40.0);
    let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);
    let bar_slot_width = plot_w / f32::from(STEPS_PER_PAGE);

    SubLaneGeometry {
        rect,
        header_rect,
        mode_tab_rects,
        plot_rect,
        bar_slot_width,
    }
}

#[must_use]
pub fn euclidean_polar_point(center: Vec2, radius: f32, index: usize, total: usize) -> Vec2 {
    let denom = total.max(1) as f32;
    let angle = TAU * (index as f32) / denom - std::f32::consts::FRAC_PI_2;
    Vec2::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
    )
}

#[must_use]
pub fn rect_contains(rect: Draw2dRect, x: f32, y: f32) -> bool {
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_drum_step_sequencer(
    metrics: &DrumStepSequencerLayoutMetrics,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<DrumStepSequencerHitTarget> {
    if !pointer_x.is_finite() || !pointer_y.is_finite() {
        return None;
    }
    for region in metrics.hit_regions.iter().rev() {
        if rect_contains(region.rect, pointer_x, pointer_y) {
            return Some(region.target);
        }
    }
    None
}
