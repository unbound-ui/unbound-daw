use unbound_ui::math::{Rect, Vec2};

use crate::views::notation_canvas_ui::glyph_draw2d::staff_step_to_y;
use crate::views::notation_canvas_ui::state::{
    DEFAULT_CLEF_GUTTER_SP, DragTransposeSession, NotationCanvasState, NotationEditIntent,
    diatonic_step_to_midi, midi_to_diatonic_step,
};
use crate::views::notation_canvas_ui::viewport::{ViewportWindow, compute_follow_scroll_x_px};

pub const HEADER_HEIGHT_PX: f32 = 34.0;
pub const STAFF_TOP_OFFSET_SP: f32 = 5.2;
pub const JIANPU_BASELINE_BELOW_STAFF_SP: f32 = 6.2;
pub const JIANPU_ONLY_BASELINE_OFFSET_SP: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasLayoutMetrics {
    pub origin_x: f32,
    pub origin_y: f32,
    pub width_px: f32,
    pub height_px: f32,
    pub sp_px: f32,
    pub staff_top_y: f32,
    pub jianpu_y: f32,
}

impl CanvasLayoutMetrics {
    #[must_use]
    pub fn from_state(
        state: &NotationCanvasState,
        origin_x: f32,
        origin_y: f32,
        width_px: f32,
        height_px: f32,
    ) -> Self {
        let sp_px = state.sp_px();
        let body_top = origin_y + HEADER_HEIGHT_PX;
        let staff_top_y = body_top + STAFF_TOP_OFFSET_SP * sp_px;
        let jianpu_y = if state.view_mode.shows_staff() {
            staff_top_y + (4.0 + JIANPU_BASELINE_BELOW_STAFF_SP) * sp_px
        } else {
            body_top + JIANPU_ONLY_BASELINE_OFFSET_SP * sp_px
        };
        Self {
            origin_x,
            origin_y,
            width_px: width_px.max(64.0),
            height_px: height_px.max(HEADER_HEIGHT_PX + 32.0),
            sp_px,
            staff_top_y,
            jianpu_y,
        }
    }

    #[must_use]
    pub fn body_rect(self) -> Rect {
        Rect::new(
            self.origin_x,
            self.origin_y + HEADER_HEIGHT_PX,
            self.width_px,
            (self.height_px - HEADER_HEIGHT_PX).max(16.0),
        )
    }

    #[must_use]
    pub fn viewport_window(self, scroll_x_px: f32) -> ViewportWindow {
        ViewportWindow::new(scroll_x_px, self.width_px, self.sp_px)
    }
}

#[must_use]
pub fn hit_test_event(
    state: &NotationCanvasState,
    metrics: CanvasLayoutMetrics,
    point: Vec2,
) -> Option<u64> {
    let vp = metrics.viewport_window(state.scroll_x_px);
    let (first_m, last_m) = vp.visible_measure_range(&state.scene.measures, DEFAULT_CLEF_GUTTER_SP);
    let hit_rx = (metrics.sp_px * 0.95).max(8.0);
    let hit_ry_staff = (metrics.sp_px * 0.85).max(7.0);
    let hit_ry_jianpu = (metrics.sp_px * 1.15).max(10.0);

    let mut measure_x_sp = state.scene.measure_start_x_sp(first_m);
    for measure in &state.scene.measures[first_m..last_m] {
        for event in &measure.events {
            let ex_sp = measure_x_sp + event.x_in_measure_sp(measure.width_sp);
            let ex_px = vp.sp_to_screen_x(ex_sp, metrics.origin_x);
            if (point.x - ex_px).abs() > hit_rx {
                continue;
            }
            if state.view_mode.shows_staff() {
                let ey_px = staff_step_to_y(metrics.staff_top_y, metrics.sp_px, event.staff_step);
                if (point.y - ey_px).abs() <= hit_ry_staff {
                    return Some(event.id);
                }
            }
            if state.view_mode.shows_jianpu() && (point.y - metrics.jianpu_y).abs() <= hit_ry_jianpu
            {
                return Some(event.id);
            }
        }
        measure_x_sp += measure.width_sp;
    }
    None
}

pub fn handle_pointer_click(
    state: &mut NotationCanvasState,
    metrics: CanvasLayoutMetrics,
    point: Vec2,
    additive: bool,
) -> NotationEditIntent {
    if let Some(event_id) = hit_test_event(state, metrics, point) {
        if additive {
            state.toggle_selection(event_id);
        } else {
            state.select_single(event_id);
        }
        NotationEditIntent::SelectEvent { event_id, additive }
    } else {
        if !additive {
            state.selected_event_ids.clear();
        }
        NotationEditIntent::ClearSelection
    }
}

pub fn begin_pitch_drag(
    state: &mut NotationCanvasState,
    event_id: u64,
    start_y_px: f32,
    chromatic: bool,
) -> bool {
    let Some(event) = state.scene.find_event(event_id) else {
        return false;
    };
    if event.is_rest {
        return false;
    }
    if !state.selected_event_ids.contains(&event_id) {
        state.select_single(event_id);
    }
    state.drag_session = Some(DragTransposeSession {
        anchor_event_id: event_id,
        original_midi: event.midi_pitch,
        current_midi: event.midi_pitch,
        start_y_px,
        current_y_px: start_y_px,
        chromatic,
    });
    true
}

pub fn update_pitch_drag(
    state: &mut NotationCanvasState,
    current_y_px: f32,
    chromatic: bool,
) -> Option<DragTransposeSession> {
    let sp_px = state.sp_px().max(2.0);
    let session = state.drag_session.as_mut()?;
    session.current_y_px = current_y_px;
    session.chromatic = chromatic;
    let dy = session.start_y_px - current_y_px;
    let half_steps = (dy / (sp_px * 0.5)).round() as i16;
    let next_midi = if chromatic {
        (i16::from(session.original_midi) + half_steps).clamp(21, 108) as u8
    } else {
        let orig_step = midi_to_diatonic_step(session.original_midi);
        diatonic_step_to_midi(orig_step + half_steps)
    };
    session.current_midi = next_midi;
    Some(*session)
}

pub fn commit_pitch_drag(state: &mut NotationCanvasState) -> Option<NotationEditIntent> {
    let session = state.drag_session.take()?;
    let delta = session.midi_delta();
    if delta == 0 {
        return None;
    }
    let key_tonic_pc = state.scene.key_tonic_pc;
    let target_ids = state.selected_event_ids.clone();
    for measure in &mut state.scene.measures {
        for event in &mut measure.events {
            if !event.is_rest
                && (event.id == session.anchor_event_id || target_ids.contains(&event.id))
            {
                let shifted = (i16::from(event.midi_pitch) + i16::from(delta)).clamp(21, 108) as u8;
                *event = event.with_midi_pitch(shifted, key_tonic_pc);
            }
        }
    }
    Some(NotationEditIntent::TransposeEvents {
        target_midi_delta: delta,
        chromatic: session.chromatic,
        anchor_event_id: session.anchor_event_id,
        primary_midi_pitch: session.current_midi,
    })
}

pub fn cancel_pitch_drag(state: &mut NotationCanvasState) {
    state.drag_session = None;
}

pub fn set_playhead_and_follow(
    state: &mut NotationCanvasState,
    playhead_x_sp: f32,
    viewport_width_px: f32,
) {
    let total_w_sp = state.scene.total_width_sp();
    state.playhead_x_sp = playhead_x_sp.clamp(0.0, total_w_sp);
    if state.follow_playhead {
        state.scroll_x_px = compute_follow_scroll_x_px(
            state.playhead_x_sp,
            state.scroll_x_px,
            viewport_width_px,
            state.sp_px(),
            total_w_sp,
        );
    }
}
