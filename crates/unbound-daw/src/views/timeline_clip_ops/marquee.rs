use std::collections::BTreeSet;

use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline::TIMELINE_RULER_HEIGHT_PX;
use crate::views::timeline::automation::{clamp_capsule_rect, compute_capsule_width_px};
use crate::views::timeline_clip_ops::copy::{
    COPY_STATUS_IDLE, COPY_STATUS_MARQUEE_ACTIVE, format_selection_count,
};
use crate::views::timeline_clip_ops::state::{
    ActiveMarqueeRect, ClipBatchCommit, ClipRef, MarqueeSelectionMode, TimelineClipOpsState,
};
use crate::views::viewmodel::TimelineViewState;

pub const CLIP_VERTICAL_INSET_PX: f32 = 4.0;
pub const MARQUEE_MIN_DRAG_PX: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipScreenRect {
    pub clip: ClipRef,
    pub rect: Rect,
}

pub fn clip_screen_rect(
    track_index: usize,
    start_tick: u64,
    duration_ticks: u64,
    view_state: &TimelineViewState,
) -> Rect {
    let x0 = view_state.tick_to_x(start_tick);
    let x1 = view_state.tick_to_x(start_tick.saturating_add(duration_ticks));
    let lane_y = TIMELINE_RULER_HEIGHT_PX
        + (track_index as f32 * view_state.track_height_px - view_state.scroll_y_px);
    let top = lane_y + CLIP_VERTICAL_INSET_PX;
    let height = (view_state.track_height_px - CLIP_VERTICAL_INSET_PX * 2.0).max(8.0);
    Rect::new(x0, top, (x1 - x0).max(2.0), height)
}

pub fn collect_all_clip_rects(
    project: &Project,
    view_state: &TimelineViewState,
) -> Vec<ClipScreenRect> {
    let mut out = Vec::new();
    for (track_idx, track) in project.tracks.values().enumerate() {
        for clip in track.clips.values() {
            out.push(ClipScreenRect {
                clip: ClipRef::Midi {
                    track_id: track.id,
                    clip_id: clip.id,
                },
                rect: clip_screen_rect(
                    track_idx,
                    clip.start.get(),
                    clip.duration.get(),
                    view_state,
                ),
            });
        }
        for audio_clip in track.audio_clips.values() {
            out.push(ClipScreenRect {
                clip: ClipRef::Audio {
                    track_id: track.id,
                    audio_clip_id: audio_clip.id,
                },
                rect: clip_screen_rect(
                    track_idx,
                    audio_clip.start.get(),
                    audio_clip.duration.get(),
                    view_state,
                ),
            });
        }
    }
    out
}

pub fn rects_intersect(a: Rect, b: Rect) -> bool {
    let a_x1 = a.origin.x + a.size.x;
    let a_y1 = a.origin.y + a.size.y;
    let b_x1 = b.origin.x + b.size.x;
    let b_y1 = b.origin.y + b.size.y;
    a.origin.x <= b_x1 && a_x1 >= b.origin.x && a.origin.y <= b_y1 && a_y1 >= b.origin.y
}

pub fn collect_clips_in_marquee(
    project: &Project,
    view_state: &TimelineViewState,
    marquee_rect: Rect,
) -> BTreeSet<ClipRef> {
    let mut hits = BTreeSet::new();
    if marquee_rect.origin.y + marquee_rect.size.y < TIMELINE_RULER_HEIGHT_PX {
        return hits;
    }
    let clamped_top = marquee_rect.origin.y.max(TIMELINE_RULER_HEIGHT_PX);
    let bottom = (marquee_rect.origin.y + marquee_rect.size.y).max(clamped_top);
    let effective = Rect::new(
        marquee_rect.origin.x,
        clamped_top,
        marquee_rect.size.x,
        bottom - clamped_top,
    );
    for item in collect_all_clip_rects(project, view_state) {
        if rects_intersect(effective, item.rect) {
            hits.insert(item.clip);
        }
    }
    hits
}

pub fn resolve_marquee_selection(
    mode: MarqueeSelectionMode,
    base: &BTreeSet<ClipRef>,
    hits: &BTreeSet<ClipRef>,
) -> BTreeSet<ClipRef> {
    match mode {
        MarqueeSelectionMode::Replace => hits.clone(),
        MarqueeSelectionMode::AdditiveShift => base.union(hits).copied().collect(),
        MarqueeSelectionMode::ToggleShift => {
            let mut next = base.clone();
            for &clip in hits {
                if !next.remove(&clip) {
                    next.insert(clip);
                }
            }
            next
        }
    }
}

pub fn begin_marquee(state: &mut TimelineClipOpsState, anchor: Vec2, mode: MarqueeSelectionMode) {
    state.context_menu.close();
    state.active_handle = None;
    let base_selection = state.selection.clips().clone();
    state.marquee = Some(ActiveMarqueeRect {
        anchor,
        current: anchor,
        mode,
        base_selection,
        hit_clips: BTreeSet::new(),
    });
    state.status_message = COPY_STATUS_MARQUEE_ACTIVE.to_string();
}

pub fn update_marquee(
    state: &mut TimelineClipOpsState,
    project: &Project,
    view_state: &TimelineViewState,
    pointer: Vec2,
) -> usize {
    let Some(marquee) = state.marquee.as_mut() else {
        return state.selection.len();
    };
    marquee.current = pointer;
    let rect = marquee.normalized_rect();
    let hits = collect_clips_in_marquee(project, view_state, rect);
    let resolved = resolve_marquee_selection(marquee.mode, &marquee.base_selection, &hits);
    marquee.hit_clips = hits;
    state.selection.replace_all(resolved);
    let count = state.selection.len();
    state.status_message = if count > 0 {
        format_selection_count(count)
    } else {
        COPY_STATUS_MARQUEE_ACTIVE.to_string()
    };
    count
}

pub fn finish_marquee(state: &mut TimelineClipOpsState) -> BTreeSet<ClipRef> {
    let Some(marquee) = state.marquee.take() else {
        return state.selection.clips().clone();
    };
    let rect = marquee.normalized_rect();
    let dragged = rect.size.x >= MARQUEE_MIN_DRAG_PX || rect.size.y >= MARQUEE_MIN_DRAG_PX;
    if !dragged && marquee.mode == MarqueeSelectionMode::Replace {
        state.selection.clear();
    }
    let count = state.selection.len();
    state.status_message = if count > 0 {
        format_selection_count(count)
    } else {
        COPY_STATUS_IDLE.to_string()
    };
    state.selection.clips().clone()
}

pub fn cancel_marquee(state: &mut TimelineClipOpsState) {
    if let Some(marquee) = state.marquee.take() {
        state.selection.replace_all(marquee.base_selection);
    }
    state.status_message = COPY_STATUS_IDLE.to_string();
}

pub fn build_batch_move_commit(
    state: &TimelineClipOpsState,
    delta_ticks: i64,
    track_delta: i32,
) -> Option<ClipBatchCommit> {
    if state.selection.is_empty() || (delta_ticks == 0 && track_delta == 0) {
        return None;
    }
    Some(ClipBatchCommit::BatchMoveClips {
        clips: state.selection.iter().collect(),
        delta_ticks,
        track_delta,
    })
}

pub fn build_batch_delete_commit(state: &TimelineClipOpsState) -> Option<ClipBatchCommit> {
    if state.selection.is_empty() {
        return None;
    }
    Some(ClipBatchCommit::BatchDeleteClips {
        clips: state.selection.iter().collect(),
    })
}

pub fn push_marquee_overlay_commands(
    cmds: &mut Vec<Draw2dCommand>,
    project: &Project,
    view_state: &TimelineViewState,
    state: &TimelineClipOpsState,
    canvas_w: f32,
    canvas_h: f32,
    is_dark: bool,
) {
    let (sel_stroke, sel_fill) = if is_dark {
        (
            Draw2dColor::Rgba([56, 189, 248, 255]),
            Draw2dColor::Rgba([56, 189, 248, 36]),
        )
    } else {
        (
            Draw2dColor::Rgba([2, 132, 199, 255]),
            Draw2dColor::Rgba([2, 132, 199, 28]),
        )
    };

    for item in collect_all_clip_rects(project, view_state) {
        if !state.selection.contains(item.clip) {
            continue;
        }
        if item.rect.origin.x + item.rect.size.x < 0.0
            || item.rect.origin.x > canvas_w
            || item.rect.origin.y + item.rect.size.y < TIMELINE_RULER_HEIGHT_PX
            || item.rect.origin.y > canvas_h
        {
            continue;
        }
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                item.rect.origin.x - 1.0,
                item.rect.origin.y - 1.0,
                item.rect.size.x + 2.0,
                item.rect.size.y + 2.0,
            ),
            radii: [4.0; 4],
            fill: sel_fill,
            stroke: sel_stroke,
            stroke_width: 2.0,
            opacity: 0.98,
        });
    }

    if let Some(marquee) = &state.marquee {
        let raw = marquee.normalized_rect();
        let x0 = raw.origin.x.clamp(0.0, canvas_w);
        let y0 = raw.origin.y.clamp(TIMELINE_RULER_HEIGHT_PX, canvas_h);
        let x1 = (raw.origin.x + raw.size.x).clamp(0.0, canvas_w);
        let y1 = (raw.origin.y + raw.size.y).clamp(TIMELINE_RULER_HEIGHT_PX, canvas_h);
        let w = (x1 - x0).max(1.0);
        let h = (y1 - y0).max(1.0);
        let rect = Rect::new(x0, y0, w, h);

        let (m_fill, m_stroke) = if is_dark {
            (
                Draw2dColor::Rgba([56, 189, 248, 44]),
                Draw2dColor::Rgba([125, 211, 252, 235]),
            )
        } else {
            (
                Draw2dColor::Rgba([2, 132, 199, 34]),
                Draw2dColor::Rgba([3, 105, 161, 235]),
            )
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [3.0; 4],
            fill: m_fill,
            stroke: m_stroke,
            stroke_width: 1.4,
            opacity: 0.96,
        });

        let label = format_selection_count(state.selection.len());
        let cap_w = compute_capsule_width_px(&label);
        let cap_rect = clamp_capsule_rect(
            Vec2::new(x1, y0),
            Vec2::new(cap_w, 18.0),
            canvas_w,
            canvas_h,
            TIMELINE_RULER_HEIGHT_PX,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: cap_rect,
            radii: [4.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: m_stroke,
            stroke_width: 1.0,
            opacity: 0.96,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cap_rect.origin.x + 5.0,
                cap_rect.origin.y + 2.0,
                (cap_rect.width() - 10.0).max(16.0),
                14.0,
            ),
            label,
            10.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        ));
    }
}
