use std::collections::BTreeSet;

use thiserror::Error;
use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::patch::{NodeRegistry, NonEmptyString};
use unbound_daw_core::timebase::Tick;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline_clip_ops::copy::{COPY_TX_BATCH_DELETE, COPY_TX_BATCH_MOVE};
use crate::views::timeline_clip_ops::state::{
    ClipBoundsEntry, ClipSelectionKey, ClipSelectionSet, MarqueeDragState, MarqueeSelectionMode,
    TimelineClipOpsState,
};
use crate::views::viewmodel::TimelineViewState;

pub const MARQUEE_DRAG_THRESHOLD_PX: f32 = 3.0;

#[derive(Debug, Error)]
pub enum BatchClipOpError {
    #[error("当前未选中任何片段")]
    EmptySelection,
    #[error("选中的片段已不存在")]
    ClipNotFound,
    #[error(transparent)]
    Bus(#[from] BusError),
}

pub fn normalized_marquee_rect(anchor: Vec2, current: Vec2) -> Rect {
    let x0 = anchor.x.min(current.x);
    let y0 = anchor.y.min(current.y);
    let x1 = anchor.x.max(current.x);
    let y1 = anchor.y.max(current.y);
    Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

pub fn rects_intersect(a: Rect, b: Rect) -> bool {
    let a_right = a.origin.x + a.size.x;
    let a_bottom = a.origin.y + a.size.y;
    let b_right = b.origin.x + b.size.x;
    let b_bottom = b.origin.y + b.size.y;
    a.origin.x < b_right && a_right > b.origin.x && a.origin.y < b_bottom && a_bottom > b.origin.y
}

pub fn hit_test_marquee_clips(rect: Rect, clips: &[ClipBoundsEntry]) -> BTreeSet<ClipSelectionKey> {
    if rect.size.x <= 0.0 && rect.size.y <= 0.0 {
        return BTreeSet::new();
    }
    clips
        .iter()
        .filter(|clip| rects_intersect(rect, clip.rect))
        .map(|clip| clip.key)
        .collect()
}

pub fn begin_marquee(state: &mut TimelineClipOpsState, anchor: Vec2, mode: MarqueeSelectionMode) {
    let baseline = state.selection.snapshot();
    if mode == MarqueeSelectionMode::Replace {
        state.selection.clear();
    }
    state.context_menu = None;
    state.marquee = Some(MarqueeDragState {
        anchor,
        current: anchor,
        mode,
        baseline,
    });
}

pub fn update_marquee(
    state: &mut TimelineClipOpsState,
    current: Vec2,
    clips: &[ClipBoundsEntry],
) -> usize {
    let Some(drag) = state.marquee.as_mut() else {
        return state.selection.len();
    };
    drag.current = current;
    let rect = normalized_marquee_rect(drag.anchor, drag.current);
    let hit = hit_test_marquee_clips(rect, clips);

    let next_selection = match drag.mode {
        MarqueeSelectionMode::Replace => hit,
        MarqueeSelectionMode::Add => drag.baseline.union(&hit).copied().collect(),
        MarqueeSelectionMode::Toggle => drag.baseline.symmetric_difference(&hit).copied().collect(),
    };
    state.selection.replace_all(next_selection);
    state.selection.len()
}

pub fn finish_marquee(state: &mut TimelineClipOpsState) -> Option<Rect> {
    let drag = state.marquee.take()?;
    let rect = normalized_marquee_rect(drag.anchor, drag.current);
    if rect.size.x < MARQUEE_DRAG_THRESHOLD_PX && rect.size.y < MARQUEE_DRAG_THRESHOLD_PX {
        return None;
    }
    Some(rect)
}

pub fn cancel_marquee(state: &mut TimelineClipOpsState) {
    if let Some(drag) = state.marquee.take() {
        state.selection.replace_all(drag.baseline);
    }
}

pub fn toggle_clip_selection(
    state: &mut TimelineClipOpsState,
    key: ClipSelectionKey,
    shift_additive: bool,
) {
    if shift_additive {
        state.selection.toggle(key);
    } else {
        state.selection.replace_single(key);
    }
}

pub fn shift_tick(origin: u64, delta_ticks: i64) -> u64 {
    if delta_ticks < 0 {
        origin.saturating_sub(delta_ticks.unsigned_abs())
    } else {
        origin.saturating_add(delta_ticks as u64)
    }
}

pub fn commit_batch_move(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    selection: &ClipSelectionSet,
    delta_ticks: i64,
    view_state: &TimelineViewState,
) -> Result<CommitOutcome, BatchClipOpError> {
    if selection.is_empty() {
        return Err(BatchClipOpError::EmptySelection);
    }
    let snapshot = bus.snapshot();
    let mut commands = Vec::with_capacity(selection.len());

    for key in selection.iter().copied() {
        match key {
            ClipSelectionKey::Midi { track_id, clip_id } => {
                let clip = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.clips.get(&clip_id))
                    .ok_or(BatchClipOpError::ClipNotFound)?;
                let raw_start = shift_tick(clip.start.get(), delta_ticks);
                let snapped_start = view_state.snap_tick(raw_start);
                commands.push(Command::MoveMidiClip {
                    track_id,
                    clip_id,
                    start: Tick::new(snapped_start),
                    duration: clip.duration,
                });
            }
            ClipSelectionKey::Audio { track_id, clip_id } => {
                let mut clip = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.audio_clips.get(&clip_id))
                    .cloned()
                    .ok_or(BatchClipOpError::ClipNotFound)?;
                let raw_start = shift_tick(clip.start.get(), delta_ticks);
                let snapped_start = view_state.snap_tick(raw_start);
                clip.start = Tick::new(snapped_start);
                commands.push(Command::UpdateAudioClip { track_id, clip });
            }
        }
    }

    let tx_id = TransactionId::new(snapshot.id_allocator.peek_next().saturating_add(1));
    let label =
        NonEmptyString::new(COPY_TX_BATCH_MOVE).map_err(|_| BatchClipOpError::ClipNotFound)?;
    let outcome = bus.dispatch(
        Transaction {
            id: tx_id,
            actor: Actor::Human,
            label,
            commands,
        },
        registry,
    )?;
    Ok(outcome)
}

pub fn commit_batch_delete(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    selection: &ClipSelectionSet,
) -> Result<CommitOutcome, BatchClipOpError> {
    if selection.is_empty() {
        return Err(BatchClipOpError::EmptySelection);
    }
    let snapshot = bus.snapshot();
    let mut commands = Vec::with_capacity(selection.len());

    for key in selection.iter().copied() {
        match key {
            ClipSelectionKey::Midi { track_id, clip_id } => {
                if !snapshot
                    .tracks
                    .get(&track_id)
                    .is_some_and(|t| t.clips.contains_key(&clip_id))
                {
                    return Err(BatchClipOpError::ClipNotFound);
                }
                commands.push(Command::RemoveMidiClip { track_id, clip_id });
            }
            ClipSelectionKey::Audio { track_id, clip_id } => {
                if !snapshot
                    .tracks
                    .get(&track_id)
                    .is_some_and(|t| t.audio_clips.contains_key(&clip_id))
                {
                    return Err(BatchClipOpError::ClipNotFound);
                }
                commands.push(Command::RemoveAudioClip { track_id, clip_id });
            }
        }
    }

    let tx_id = TransactionId::new(snapshot.id_allocator.peek_next().saturating_add(1));
    let label =
        NonEmptyString::new(COPY_TX_BATCH_DELETE).map_err(|_| BatchClipOpError::ClipNotFound)?;
    let outcome = bus.dispatch(
        Transaction {
            id: tx_id,
            actor: Actor::Human,
            label,
            commands,
        },
        registry,
    )?;
    Ok(outcome)
}

pub fn marquee_fill_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([56, 189, 248, 46])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 36])
    }
}

pub fn marquee_stroke_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([125, 211, 252, 235])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 230])
    }
}

pub fn selection_border_color(is_dark: bool, is_primary: bool) -> Draw2dColor {
    match (is_dark, is_primary) {
        (true, true) => Draw2dColor::Rgba([56, 189, 248, 255]),
        (true, false) => Draw2dColor::Rgba([148, 210, 255, 220]),
        (false, true) => Draw2dColor::Rgba([2, 132, 199, 255]),
        (false, false) => Draw2dColor::Rgba([3, 105, 161, 210]),
    }
}

pub fn push_marquee_and_selection_commands(
    cmds: &mut Vec<Draw2dCommand>,
    state: &TimelineClipOpsState,
    clips: &[ClipBoundsEntry],
    is_dark: bool,
) {
    let primary = state.selection.primary();
    for clip in clips {
        if !state.selection.contains(&clip.key) {
            continue;
        }
        let is_primary = primary == Some(clip.key);
        let stroke = selection_border_color(is_dark, is_primary);
        let glow_rect = Rect::new(
            clip.rect.origin.x - 1.5,
            clip.rect.origin.y - 1.5,
            clip.rect.size.x + 3.0,
            clip.rect.size.y + 3.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: glow_rect,
            radii: [5.5; 4],
            fill: Draw2dColor::Token(Token::NONE),
            stroke,
            stroke_width: if is_primary { 2.2 } else { 1.6 },
            opacity: 1.0,
        });
    }

    if let Some(drag) = &state.marquee {
        let rect = normalized_marquee_rect(drag.anchor, drag.current);
        if rect.size.x >= 1.0 || rect.size.y >= 1.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [3.0; 4],
                fill: marquee_fill_color(is_dark),
                stroke: marquee_stroke_color(is_dark),
                stroke_width: 1.5,
                opacity: 1.0,
            });
        }
    }
}
