use unbound_ui::math::{Rect, Vec2};

use crate::views::orchestration_stage_ui::state::{
    OrchestrationStageAction, OrchestrationStageLayout, OrchestrationStageUiState,
};

pub const STAGE_MIN_X_METERS: f32 = -10.0;
pub const STAGE_MAX_X_METERS: f32 = 10.0;
pub const STAGE_MIN_Y_METERS: f32 = 0.0;
pub const STAGE_MAX_Y_METERS: f32 = 14.0;
pub const HALL_HALF_WIDTH_METERS: f32 = 11.0;
pub const HALL_BACK_WALL_METERS: f32 = 16.0;
pub const SPEED_OF_SOUND_MPS: f32 = 343.0;
pub const SECTION_HIT_RADIUS_PX: f32 = 24.0;

#[must_use]
pub fn clamp_stage_coords(stage_x_meters: f32, stage_y_meters: f32) -> (f32, f32) {
    let x = if stage_x_meters.is_finite() {
        stage_x_meters.clamp(STAGE_MIN_X_METERS, STAGE_MAX_X_METERS)
    } else {
        0.0
    };
    let y = if stage_y_meters.is_finite() {
        stage_y_meters.clamp(STAGE_MIN_Y_METERS, STAGE_MAX_Y_METERS)
    } else {
        4.0
    };
    (x, y)
}

#[must_use]
pub fn stage_distance_meters(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    (dx * dx + dy * dy).sqrt()
}

#[must_use]
pub fn estimate_early_reflection_ms(stage_x_meters: f32, stage_y_meters: f32) -> f32 {
    let (x, y) = clamp_stage_coords(stage_x_meters, stage_y_meters);
    let left_wall = (x + HALL_HALF_WIDTH_METERS).abs();
    let right_wall = (HALL_HALF_WIDTH_METERS - x).abs();
    let back_wall = (HALL_BACK_WALL_METERS - y).abs();
    let nearest_wall = left_wall.min(right_wall).min(back_wall);
    let direct_to_tree = (x * x + y * y + 3.2 * 3.2).sqrt();
    let extra_path = nearest_wall * 2.0 + direct_to_tree * 0.25;
    (extra_path / SPEED_OF_SOUND_MPS) * 1000.0
}

#[must_use]
pub fn stage_to_canvas(plot_rect: Rect, stage_x_meters: f32, stage_y_meters: f32) -> Vec2 {
    let (x, y) = clamp_stage_coords(stage_x_meters, stage_y_meters);
    let span_x = STAGE_MAX_X_METERS - STAGE_MIN_X_METERS;
    let span_y = STAGE_MAX_Y_METERS - STAGE_MIN_Y_METERS;
    let nx = (x - STAGE_MIN_X_METERS) / span_x;
    let ny = (y - STAGE_MIN_Y_METERS) / span_y;
    Vec2::new(
        plot_rect.origin.x + nx * plot_rect.size.x,
        plot_rect.origin.y + (1.0 - ny) * plot_rect.size.y,
    )
}

#[must_use]
pub fn canvas_to_stage(plot_rect: Rect, canvas_x: f32, canvas_y: f32) -> (f32, f32) {
    let w = plot_rect.size.x.max(1.0);
    let h = plot_rect.size.y.max(1.0);
    let nx = ((canvas_x - plot_rect.origin.x) / w).clamp(0.0, 1.0);
    let ny = (1.0 - (canvas_y - plot_rect.origin.y) / h).clamp(0.0, 1.0);
    let x = STAGE_MIN_X_METERS + nx * (STAGE_MAX_X_METERS - STAGE_MIN_X_METERS);
    let y = STAGE_MIN_Y_METERS + ny * (STAGE_MAX_Y_METERS - STAGE_MIN_Y_METERS);
    clamp_stage_coords(x, y)
}

#[must_use]
pub fn hit_test_section(
    state: &OrchestrationStageUiState,
    layout: &OrchestrationStageLayout,
    canvas_x: f32,
    canvas_y: f32,
) -> Option<usize> {
    let mut best_idx: Option<usize> = None;
    let mut best_dist_sq = SECTION_HIT_RADIUS_PX * SECTION_HIT_RADIUS_PX;
    for (idx, section) in state.sections.iter().enumerate() {
        let pos = stage_to_canvas(
            layout.stage_plot_rect,
            section.stage_x_meters,
            section.stage_y_meters,
        );
        let dx = canvas_x - pos.x;
        let dy = canvas_y - pos.y;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= best_dist_sq {
            best_dist_sq = dist_sq;
            best_idx = Some(idx);
        }
    }
    best_idx
}

pub fn handle_stage_pointer_drag(
    state: &mut OrchestrationStageUiState,
    canvas_x: f32,
    canvas_y: f32,
    viewport_size: Vec2,
) -> Option<OrchestrationStageAction> {
    let layout = OrchestrationStageLayout::compute(viewport_size);
    let target_id = if let Some(active) = state.dragging_section_id.clone() {
        active
    } else {
        let idx = hit_test_section(state, &layout, canvas_x, canvas_y)?;
        let section = state.sections.get(idx)?;
        let id = section.section_id.clone();
        state.selected_section_id = Some(id.clone());
        state.dragging_section_id = Some(id.clone());
        id
    };
    let (x, y) = canvas_to_stage(layout.stage_plot_rect, canvas_x, canvas_y);
    if let Some(section) = state
        .sections
        .iter_mut()
        .find(|s| s.section_id == target_id)
    {
        section.stage_x_meters = x;
        section.stage_y_meters = y;
        section.early_reflection_ms = estimate_early_reflection_ms(x, y);
    }
    Some(OrchestrationStageAction::MoveSection {
        section_id: target_id,
        stage_x_meters: x,
        stage_y_meters: y,
    })
}
