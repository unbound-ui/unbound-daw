pub mod context_menu;
pub mod copy;
pub mod handles;
pub mod marquee;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_daw_core::model::Project;
use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::viewmodel::TimelineViewState;

pub use context_menu::{
    CONTEXT_MENU_HEADER_HEIGHT_PX, CONTEXT_MENU_ITEM_HEIGHT_PX, CONTEXT_MENU_PADDING_PX,
    CONTEXT_MENU_SEPARATOR_HEIGHT_PX, CONTEXT_MENU_VIEWPORT_MARGIN_PX, CONTEXT_MENU_WIDTH_PX,
    ContextMenuActionId, ContextMenuItem, ContextMenuKeyOutcome, ContextMenuNavKey,
    KEY_CLIP_CTX_MENU_HEADER, KEY_CLIP_CTX_MENU_ITEM_BASE, KEY_CLIP_CTX_MENU_ROOT,
    build_clip_context_menu_view, build_context_menu_items, compute_context_menu_rect,
    dispatch_context_menu_action, handle_context_menu_key, open_context_menu,
};
pub use copy::{
    UI_COPY_CATALOG, fade_curve_menu_label, format_batch_action_label, format_fade_capsule,
    format_gain_db_capsule, format_loop_capsule, format_selection_count, ticks_to_ms,
};
pub use handles::{
    ClipHandleGeometry, FADE_CURVE_SEGMENTS, FADE_HANDLE_HIT_RADIUS_PX, FADE_HANDLE_RADIUS_PX,
    GAIN_DB_STEP, GAIN_DRAG_DB_PER_PX, GAIN_LINE_HIT_TOLERANCE_PX, GAIN_LINE_SIDE_MARGIN_PX,
    HANDLE_TOP_OFFSET_PX, LOOP_HANDLE_HEIGHT_PX, LOOP_HANDLE_WIDTH_PX, MAX_CLIP_GAIN_DB,
    MAX_LOOP_REPEATS, MIN_CLIP_GAIN_DB, MIN_CLIP_WIDTH_FOR_HANDLES_PX, begin_handle_drag,
    clamp_fade_in, clamp_fade_out, commit_handle_drag, compute_audio_handle_geometry,
    compute_midi_handle_geometry, evaluate_fade_gain, gain_db_to_y, handle_gain_double_click,
    hit_test_clip_handles, push_clip_handle_overlay_commands, quantize_gain_db, update_handle_drag,
};
pub use marquee::{
    CLIP_VERTICAL_INSET_PX, ClipScreenRect, MARQUEE_MIN_DRAG_PX, begin_marquee,
    build_batch_delete_commit, build_batch_move_commit, cancel_marquee, clip_screen_rect,
    collect_all_clip_rects, collect_clips_in_marquee, finish_marquee,
    push_marquee_overlay_commands, rects_intersect, resolve_marquee_selection, update_marquee,
};
pub use state::{
    ActiveHandleDrag, ActiveMarqueeRect, ClipBatchCommit, ClipHandleHit, ClipHandleKind, ClipRef,
    ClipSelectionSet, ContextMenuState, MarqueeSelectionMode, TimelineClipOpsState,
};

#[derive(Debug, Clone, PartialEq)]
pub enum TimelineClipOpsPointerOutcome {
    StartedHandleDrag(ClipHandleHit),
    StartedMarquee,
    UpdatedHandleDrag(ActiveHandleDrag),
    UpdatedMarquee(usize),
    Committed(ClipBatchCommit),
    FinishedMarquee(usize),
    OpenedContextMenu,
    Ignored,
}

pub fn build_timeline_clip_ops_overlay_commands(
    project: &Project,
    view_state: &TimelineViewState,
    ops_state: &TimelineClipOpsState,
    canvas_w: f32,
    canvas_h: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(64);
    push_marquee_overlay_commands(
        &mut cmds, project, view_state, ops_state, canvas_w, canvas_h, is_dark,
    );
    push_clip_handle_overlay_commands(
        &mut cmds, project, view_state, ops_state, canvas_w, canvas_h, is_dark,
    );
    cmds
}

pub fn route_primary_pointer_down(
    state: &mut TimelineClipOpsState,
    project: &Project,
    view_state: &TimelineViewState,
    pointer: Vec2,
    shift_held: bool,
    toggle_shift: bool,
) -> TimelineClipOpsPointerOutcome {
    if let Some(hit) = hit_test_clip_handles(project, view_state, pointer)
        && begin_handle_drag(state, project, hit, pointer)
    {
        return TimelineClipOpsPointerOutcome::StartedHandleDrag(hit);
    }

    let clicked_clip = collect_all_clip_rects(project, view_state)
        .into_iter()
        .find(|item| {
            pointer.x >= item.rect.origin.x
                && pointer.x <= item.rect.origin.x + item.rect.size.x
                && pointer.y >= item.rect.origin.y
                && pointer.y <= item.rect.origin.y + item.rect.size.y
        })
        .map(|item| item.clip);

    if let Some(clip) = clicked_clip {
        state.context_menu.close();
        if shift_held {
            state.selection.toggle(clip);
        } else if !state.selection.contains(clip) {
            state.selection.select_single(clip);
        }
        return TimelineClipOpsPointerOutcome::Ignored;
    }

    let mode = if shift_held {
        if toggle_shift {
            MarqueeSelectionMode::ToggleShift
        } else {
            MarqueeSelectionMode::AdditiveShift
        }
    } else {
        MarqueeSelectionMode::Replace
    };
    begin_marquee(state, pointer, mode);
    TimelineClipOpsPointerOutcome::StartedMarquee
}

pub fn route_pointer_move(
    state: &mut TimelineClipOpsState,
    project: &Project,
    view_state: &TimelineViewState,
    pointer: Vec2,
) -> TimelineClipOpsPointerOutcome {
    if state.active_handle.is_some()
        && let Some(drag) = update_handle_drag(state, view_state, pointer)
    {
        return TimelineClipOpsPointerOutcome::UpdatedHandleDrag(drag);
    }
    if state.marquee.is_some() {
        let count = update_marquee(state, project, view_state, pointer);
        return TimelineClipOpsPointerOutcome::UpdatedMarquee(count);
    }
    state.hovered_handle = hit_test_clip_handles(project, view_state, pointer);
    TimelineClipOpsPointerOutcome::Ignored
}

pub fn route_primary_pointer_up(state: &mut TimelineClipOpsState) -> TimelineClipOpsPointerOutcome {
    if state.active_handle.is_some() {
        if let Some(commit) = commit_handle_drag(state) {
            return TimelineClipOpsPointerOutcome::Committed(commit);
        }
        return TimelineClipOpsPointerOutcome::Ignored;
    }
    if state.marquee.is_some() {
        let selected = finish_marquee(state);
        return TimelineClipOpsPointerOutcome::FinishedMarquee(selected.len());
    }
    TimelineClipOpsPointerOutcome::Ignored
}

pub fn route_double_click(
    state: &mut TimelineClipOpsState,
    project: &Project,
    view_state: &TimelineViewState,
    pointer: Vec2,
) -> TimelineClipOpsPointerOutcome {
    match handle_gain_double_click(state, project, view_state, pointer) {
        Some(commit) => TimelineClipOpsPointerOutcome::Committed(commit),
        None => TimelineClipOpsPointerOutcome::Ignored,
    }
}

pub fn route_secondary_click(
    state: &mut TimelineClipOpsState,
    project: &Project,
    view_state: &TimelineViewState,
    pointer: Vec2,
    playhead_tick: u64,
    viewport_width: f32,
    viewport_height: f32,
) -> TimelineClipOpsPointerOutcome {
    let clicked_clip = collect_all_clip_rects(project, view_state)
        .into_iter()
        .find(|item| {
            pointer.x >= item.rect.origin.x
                && pointer.x <= item.rect.origin.x + item.rect.size.x
                && pointer.y >= item.rect.origin.y
                && pointer.y <= item.rect.origin.y + item.rect.size.y
        })
        .map(|item| item.clip);

    let Some(clip) = clicked_clip else {
        state.context_menu.close();
        return TimelineClipOpsPointerOutcome::Ignored;
    };

    if open_context_menu(
        state,
        project,
        clip,
        pointer,
        playhead_tick,
        viewport_width,
        viewport_height,
    ) {
        TimelineClipOpsPointerOutcome::OpenedContextMenu
    } else {
        TimelineClipOpsPointerOutcome::Ignored
    }
}

pub fn build_timeline_clip_ops_overlay_view(
    state: &TimelineClipOpsState,
    view: &mut ViewBuilder<'_>,
) {
    build_clip_context_menu_view(state, view);
}
