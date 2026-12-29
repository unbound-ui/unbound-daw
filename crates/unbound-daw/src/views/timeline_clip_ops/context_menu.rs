use std::collections::BTreeMap;

use thiserror::Error;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::{AudioClipId, ClipId, NoteId, TransactionId};
use unbound_daw_core::model::GainDb;
use unbound_daw_core::patch::{NodeRegistry, NonEmptyString};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::views::timeline_clip_ops::copy::{
    COPY_ACC_CONTEXT_MENU, COPY_ACC_MENU_DELETE, COPY_ACC_MENU_DUPLICATE,
    COPY_ACC_MENU_FADE_EQUAL_POWER, COPY_ACC_MENU_FADE_EXPONENTIAL, COPY_ACC_MENU_FADE_LINEAR,
    COPY_ACC_MENU_MUTE, COPY_ACC_MENU_RENAME, COPY_ACC_MENU_RESET_GAIN, COPY_ACC_MENU_SET_COLOR,
    COPY_ACC_MENU_SPLIT, COPY_MENU_DELETE, COPY_MENU_DUPLICATE, COPY_MENU_FADE_EQUAL_POWER,
    COPY_MENU_FADE_EXPONENTIAL, COPY_MENU_FADE_LINEAR, COPY_MENU_MUTE, COPY_MENU_RENAME,
    COPY_MENU_RESET_GAIN, COPY_MENU_SET_COLOR, COPY_MENU_SPLIT_AT_PLAYHEAD, COPY_MENU_UNMUTE,
    COPY_STATUS_COLOR_OPENED, COPY_STATUS_GAIN_RESET, COPY_STATUS_RENAME_OPENED,
    COPY_TX_DELETE_CLIP, COPY_TX_DUPLICATE_CLIP, COPY_TX_RESET_GAIN, COPY_TX_SET_FADE_CURVE,
    COPY_TX_SPLIT_CLIP, COPY_TX_TOGGLE_MUTE,
};
use crate::views::timeline_clip_ops::marquee::{BatchClipOpError, commit_batch_delete};
use crate::views::timeline_clip_ops::state::{
    ClipBoundsEntry, ClipColorRequest, ClipRenameRequest, ClipSelectionKey, TimelineClipOpsState,
};

pub const CONTEXT_MENU_WIDTH_PX: f32 = 232.0;
pub const CONTEXT_MENU_ITEM_HEIGHT_PX: f32 = 28.0;
pub const CONTEXT_MENU_PADDING_PX: f32 = 6.0;
pub const CONTEXT_MENU_SEPARATOR_HEIGHT_PX: f32 = 7.0;
pub const CONTEXT_MENU_EDGE_MARGIN_PX: f32 = 8.0;

const fn menu_key(name: &str) -> u64 {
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

pub const KEY_CONTEXT_MENU_ROOT: u64 = menu_key("daw_clip_context_menu_root");
pub const KEY_MENU_SPLIT: u64 = menu_key("daw_clip_menu_split");
pub const KEY_MENU_DUPLICATE: u64 = menu_key("daw_clip_menu_duplicate");
pub const KEY_MENU_MUTE: u64 = menu_key("daw_clip_menu_mute");
pub const KEY_MENU_FADE_LINEAR: u64 = menu_key("daw_clip_menu_fade_linear");
pub const KEY_MENU_FADE_EQUAL_POWER: u64 = menu_key("daw_clip_menu_fade_equal_power");
pub const KEY_MENU_FADE_EXPONENTIAL: u64 = menu_key("daw_clip_menu_fade_exponential");
pub const KEY_MENU_RESET_GAIN: u64 = menu_key("daw_clip_menu_reset_gain");
pub const KEY_MENU_SET_COLOR: u64 = menu_key("daw_clip_menu_set_color");
pub const KEY_MENU_RENAME: u64 = menu_key("daw_clip_menu_rename");
pub const KEY_MENU_DELETE: u64 = menu_key("daw_clip_menu_delete");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContextMenuAction {
    SplitAtPlayhead,
    DuplicateClip,
    ToggleMute,
    SetFadeCurve(AudioFadeCurve),
    ResetGain,
    OpenColorPicker,
    OpenRename,
    DeleteClip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuItem {
    pub id: u64,
    pub action: ContextMenuAction,
    pub label: &'static str,
    pub shortcut: Option<&'static str>,
    pub accessible_label: &'static str,
    pub enabled: bool,
    pub checked: bool,
    pub destructive: bool,
    pub separator_before: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextMenuKey {
    Up,
    Down,
    Home,
    End,
    Enter,
    Escape,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextMenuState {
    pub target: ClipSelectionKey,
    pub anchor: Vec2,
    pub clamped_rect: Rect,
    pub items: Vec<ContextMenuItem>,
    pub focused_index: Option<usize>,
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextMenuOutcome {
    Committed(Box<CommitOutcome>),
    RenameRequested(ClipRenameRequest),
    ColorPickerRequested(ClipColorRequest),
    NoOp,
}

#[derive(Debug, Error)]
pub enum ContextMenuError {
    #[error("未找到对应的片段")]
    ClipNotFound,
    #[error("播放头未处于片段内部，无法分割")]
    SplitPointOutOfRange,
    #[error("当前片段类型不支持该操作")]
    UnsupportedForClipKind,
    #[error("增益值超出允许范围")]
    InvalidGain,
    #[error(transparent)]
    Batch(#[from] BatchClipOpError),
    #[error(transparent)]
    Bus(#[from] BusError),
}

pub fn build_context_menu_items(
    clip: &ClipBoundsEntry,
    playhead_tick: u64,
    _selection_count: usize,
) -> Vec<ContextMenuItem> {
    let is_audio = clip.key.is_audio();
    let clip_end = clip.start_tick.saturating_add(clip.duration_ticks);
    let can_split = playhead_tick > clip.start_tick && playhead_tick < clip_end;
    let can_reset_gain = is_audio && clip.gain_db.abs() > 1e-4;

    vec![
        ContextMenuItem {
            id: KEY_MENU_SPLIT,
            action: ContextMenuAction::SplitAtPlayhead,
            label: COPY_MENU_SPLIT_AT_PLAYHEAD,
            shortcut: Some("S"),
            accessible_label: COPY_ACC_MENU_SPLIT,
            enabled: can_split,
            checked: false,
            destructive: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: KEY_MENU_DUPLICATE,
            action: ContextMenuAction::DuplicateClip,
            label: COPY_MENU_DUPLICATE,
            shortcut: Some("Ctrl+D"),
            accessible_label: COPY_ACC_MENU_DUPLICATE,
            enabled: true,
            checked: false,
            destructive: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: KEY_MENU_MUTE,
            action: ContextMenuAction::ToggleMute,
            label: if clip.muted {
                COPY_MENU_UNMUTE
            } else {
                COPY_MENU_MUTE
            },
            shortcut: Some("M"),
            accessible_label: COPY_ACC_MENU_MUTE,
            enabled: is_audio,
            checked: clip.muted,
            destructive: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: KEY_MENU_FADE_LINEAR,
            action: ContextMenuAction::SetFadeCurve(AudioFadeCurve::Linear),
            label: COPY_MENU_FADE_LINEAR,
            shortcut: None,
            accessible_label: COPY_ACC_MENU_FADE_LINEAR,
            enabled: is_audio,
            checked: is_audio && clip.fade_curve == AudioFadeCurve::Linear,
            destructive: false,
            separator_before: true,
        },
        ContextMenuItem {
            id: KEY_MENU_FADE_EQUAL_POWER,
            action: ContextMenuAction::SetFadeCurve(AudioFadeCurve::EqualPower),
            label: COPY_MENU_FADE_EQUAL_POWER,
            shortcut: None,
            accessible_label: COPY_ACC_MENU_FADE_EQUAL_POWER,
            enabled: is_audio,
            checked: is_audio && clip.fade_curve == AudioFadeCurve::EqualPower,
            destructive: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: KEY_MENU_FADE_EXPONENTIAL,
            action: ContextMenuAction::SetFadeCurve(AudioFadeCurve::Exponential),
            label: COPY_MENU_FADE_EXPONENTIAL,
            shortcut: None,
            accessible_label: COPY_ACC_MENU_FADE_EXPONENTIAL,
            enabled: is_audio,
            checked: is_audio && clip.fade_curve == AudioFadeCurve::Exponential,
            destructive: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: KEY_MENU_RESET_GAIN,
            action: ContextMenuAction::ResetGain,
            label: COPY_MENU_RESET_GAIN,
            shortcut: None,
            accessible_label: COPY_ACC_MENU_RESET_GAIN,
            enabled: can_reset_gain,
            checked: false,
            destructive: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: KEY_MENU_SET_COLOR,
            action: ContextMenuAction::OpenColorPicker,
            label: COPY_MENU_SET_COLOR,
            shortcut: None,
            accessible_label: COPY_ACC_MENU_SET_COLOR,
            enabled: true,
            checked: false,
            destructive: false,
            separator_before: true,
        },
        ContextMenuItem {
            id: KEY_MENU_RENAME,
            action: ContextMenuAction::OpenRename,
            label: COPY_MENU_RENAME,
            shortcut: Some("F2"),
            accessible_label: COPY_ACC_MENU_RENAME,
            enabled: true,
            checked: false,
            destructive: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: KEY_MENU_DELETE,
            action: ContextMenuAction::DeleteClip,
            label: COPY_MENU_DELETE,
            shortcut: Some("Del"),
            accessible_label: COPY_ACC_MENU_DELETE,
            enabled: true,
            checked: false,
            destructive: true,
            separator_before: true,
        },
    ]
}

pub fn estimate_context_menu_size(items: &[ContextMenuItem]) -> Vec2 {
    let separators = items.iter().filter(|item| item.separator_before).count();
    let height = CONTEXT_MENU_PADDING_PX * 2.0
        + items.len() as f32 * CONTEXT_MENU_ITEM_HEIGHT_PX
        + separators as f32 * CONTEXT_MENU_SEPARATOR_HEIGHT_PX;
    Vec2::new(CONTEXT_MENU_WIDTH_PX, height)
}

pub fn clamp_context_menu_rect(anchor: Vec2, menu_size: Vec2, viewport: Rect) -> Rect {
    let margin = CONTEXT_MENU_EDGE_MARGIN_PX;
    let avail_w = (viewport.size.x - margin * 2.0).max(1.0);
    let avail_h = (viewport.size.y - margin * 2.0).max(1.0);
    let w = menu_size.x.min(avail_w);
    let h = menu_size.y.min(avail_h);

    let min_x = viewport.origin.x + margin;
    let max_x = (viewport.origin.x + viewport.size.x - margin - w).max(min_x);
    let min_y = viewport.origin.y + margin;
    let max_y = (viewport.origin.y + viewport.size.y - margin - h).max(min_y);

    let raw_x = if anchor.x + w > viewport.origin.x + viewport.size.x - margin {
        anchor.x - w
    } else {
        anchor.x
    };
    let raw_y = if anchor.y + h > viewport.origin.y + viewport.size.y - margin {
        anchor.y - h
    } else {
        anchor.y
    };

    Rect::new(raw_x.clamp(min_x, max_x), raw_y.clamp(min_y, max_y), w, h)
}

pub fn open_context_menu(
    state: &mut TimelineClipOpsState,
    clip: &ClipBoundsEntry,
    anchor: Vec2,
    playhead_tick: u64,
    viewport: Rect,
) {
    if !state.selection.contains(&clip.key) {
        state.selection.replace_single(clip.key);
    }
    let items = build_context_menu_items(clip, playhead_tick, state.selection.len());
    let menu_size = estimate_context_menu_size(&items);
    let clamped_rect = clamp_context_menu_rect(anchor, menu_size, viewport);
    let focused_index = items.iter().position(|item| item.enabled);
    state.marquee = None;
    state.active_handle = None;
    state.context_menu = Some(ContextMenuState {
        target: clip.key,
        anchor,
        clamped_rect,
        items,
        focused_index,
        open: true,
    });
}

pub fn close_context_menu(state: &mut TimelineClipOpsState) {
    state.context_menu = None;
}

pub fn handle_context_menu_key(
    state: &mut TimelineClipOpsState,
    key: ContextMenuKey,
) -> Option<ContextMenuAction> {
    let menu = state.context_menu.as_mut()?;
    if !menu.open {
        return None;
    }

    match key {
        ContextMenuKey::Escape => {
            state.context_menu = None;
            None
        }
        ContextMenuKey::Home => {
            menu.focused_index = menu.items.iter().position(|item| item.enabled);
            None
        }
        ContextMenuKey::End => {
            menu.focused_index = menu.items.iter().rposition(|item| item.enabled);
            None
        }
        ContextMenuKey::Down => {
            let len = menu.items.len();
            if len == 0 {
                return None;
            }
            let start = menu.focused_index.map_or(0, |idx| (idx + 1) % len);
            for offset in 0..len {
                let candidate = (start + offset) % len;
                if menu.items[candidate].enabled {
                    menu.focused_index = Some(candidate);
                    break;
                }
            }
            None
        }
        ContextMenuKey::Up => {
            let len = menu.items.len();
            if len == 0 {
                return None;
            }
            let start = menu
                .focused_index
                .map_or(len - 1, |idx| (idx + len - 1) % len);
            for offset in 0..len {
                let candidate = (start + len - offset) % len;
                if menu.items[candidate].enabled {
                    menu.focused_index = Some(candidate);
                    break;
                }
            }
            None
        }
        ContextMenuKey::Enter => {
            let action = menu
                .focused_index
                .and_then(|idx| menu.items.get(idx))
                .filter(|item| item.enabled)
                .map(|item| item.action);
            if action.is_some() {
                state.context_menu = None;
            }
            action
        }
    }
}

pub fn execute_context_menu_action(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    state: &mut TimelineClipOpsState,
    action: ContextMenuAction,
    playhead_tick: u64,
) -> Result<ContextMenuOutcome, ContextMenuError> {
    let target = state
        .context_menu
        .as_ref()
        .map(|m| m.target)
        .or_else(|| state.selection.primary())
        .ok_or(ContextMenuError::ClipNotFound)?;
    state.context_menu = None;

    let snapshot = bus.snapshot();
    let mut next_id = snapshot.id_allocator.peek_next().saturating_add(1);
    let mut alloc_u64 = || {
        let id = next_id;
        next_id = next_id.saturating_add(1);
        id
    };

    match action {
        ContextMenuAction::OpenRename => {
            let current_name = match target {
                ClipSelectionKey::Midi { track_id, clip_id } => snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.clips.get(&clip_id))
                    .map(|c| c.name.as_str().to_string())
                    .ok_or(ContextMenuError::ClipNotFound)?,
                ClipSelectionKey::Audio { track_id, clip_id } => snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.audio_clips.get(&clip_id))
                    .map(|c| c.name.as_str().to_string())
                    .ok_or(ContextMenuError::ClipNotFound)?,
            };
            let req = ClipRenameRequest {
                target,
                current_name,
            };
            state.pending_rename = Some(req.clone());
            state.status_capsule = Some(COPY_STATUS_RENAME_OPENED.to_string());
            Ok(ContextMenuOutcome::RenameRequested(req))
        }
        ContextMenuAction::OpenColorPicker => {
            let track_id = target.track_id();
            let current_color_index = snapshot
                .tracks
                .get(&track_id)
                .map(|t| t.color_index)
                .ok_or(ContextMenuError::ClipNotFound)?;
            let req = ClipColorRequest {
                target,
                current_color_index,
            };
            state.pending_color = Some(req);
            state.status_capsule = Some(COPY_STATUS_COLOR_OPENED.to_string());
            Ok(ContextMenuOutcome::ColorPickerRequested(req))
        }
        ContextMenuAction::DeleteClip => {
            if state.selection.len() > 1 && state.selection.contains(&target) {
                let outcome = commit_batch_delete(bus, registry, &state.selection)?;
                state.selection.clear();
                return Ok(ContextMenuOutcome::Committed(Box::new(outcome)));
            }
            let cmd = match target {
                ClipSelectionKey::Midi { track_id, clip_id } => {
                    Command::RemoveMidiClip { track_id, clip_id }
                }
                ClipSelectionKey::Audio { track_id, clip_id } => {
                    Command::RemoveAudioClip { track_id, clip_id }
                }
            };
            let tx_id = TransactionId::new(alloc_u64());
            let label = NonEmptyString::new(COPY_TX_DELETE_CLIP)
                .map_err(|_| ContextMenuError::ClipNotFound)?;
            let outcome = bus.dispatch(
                Transaction {
                    id: tx_id,
                    actor: Actor::Human,
                    label,
                    commands: vec![cmd],
                },
                registry,
            )?;
            state.selection.remove(&target);
            Ok(ContextMenuOutcome::Committed(Box::new(outcome)))
        }
        ContextMenuAction::SplitAtPlayhead => match target {
            ClipSelectionKey::Midi { track_id, clip_id } => {
                let clip = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.clips.get(&clip_id))
                    .ok_or(ContextMenuError::ClipNotFound)?;
                let start = clip.start.get();
                let end = start.saturating_add(clip.duration.get());
                if playhead_tick <= start || playhead_tick >= end {
                    return Err(ContextMenuError::SplitPointOutOfRange);
                }
                let right_clip_id = ClipId::new(alloc_u64());
                let split_offset = playhead_tick.saturating_sub(start);
                let mut split_note_ids = BTreeMap::new();
                for (&note_id, note) in &clip.notes {
                    let note_start = note.start_offset.get();
                    let note_end = note_start.saturating_add(note.duration.get());
                    if note_start < split_offset && note_end > split_offset {
                        split_note_ids.insert(note_id, NoteId::new(alloc_u64()));
                    }
                }
                let tx_id = TransactionId::new(alloc_u64());
                let label = NonEmptyString::new(COPY_TX_SPLIT_CLIP)
                    .map_err(|_| ContextMenuError::ClipNotFound)?;
                let outcome = bus.dispatch(
                    Transaction {
                        id: tx_id,
                        actor: Actor::Human,
                        label,
                        commands: vec![Command::SplitMidiClip {
                            track_id,
                            clip_id,
                            split_tick: Tick::new(playhead_tick),
                            right_clip_id,
                            split_note_ids,
                        }],
                    },
                    registry,
                )?;
                Ok(ContextMenuOutcome::Committed(Box::new(outcome)))
            }
            ClipSelectionKey::Audio { track_id, clip_id } => {
                let orig = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.audio_clips.get(&clip_id))
                    .cloned()
                    .ok_or(ContextMenuError::ClipNotFound)?;
                let start = orig.start.get();
                let end = start.saturating_add(orig.duration.get());
                if playhead_tick <= start || playhead_tick >= end {
                    return Err(ContextMenuError::SplitPointOutOfRange);
                }
                let left_ticks = playhead_tick.saturating_sub(start);
                let right_ticks = end.saturating_sub(playhead_tick);
                let left_dur = TickDuration::new(left_ticks)
                    .map_err(|_| ContextMenuError::SplitPointOutOfRange)?;
                let right_dur = TickDuration::new(right_ticks)
                    .map_err(|_| ContextMenuError::SplitPointOutOfRange)?;

                let mut left = orig.clone();
                left.duration = left_dur;
                left.fade_in_ticks = left.fade_in_ticks.min(left_ticks);
                left.fade_out_ticks = 0;

                let sample_rate = snapshot
                    .audio_assets
                    .get(&orig.asset_id)
                    .map(|a| (a.sample_rate_hz, a.frame_count))
                    .unwrap_or((48_000, u64::MAX));
                let bpm = (f64::from(snapshot.timebase.bpm_milli().get()) / 1_000.0).max(1.0);
                let left_secs = (left_ticks as f64 / PPQ as f64) * (60.0 / bpm);
                let delta_frames = (left_secs * f64::from(sample_rate.0)).round() as u64;
                let max_offset = sample_rate.1.saturating_sub(1);

                let mut right = orig;
                right.id = AudioClipId::new(alloc_u64());
                right.start = Tick::new(playhead_tick);
                right.duration = right_dur;
                right.source_offset_frames = right
                    .source_offset_frames
                    .saturating_add(delta_frames)
                    .min(max_offset);
                right.fade_in_ticks = 0;
                right.fade_out_ticks = right.fade_out_ticks.min(right_ticks);

                let tx_id = TransactionId::new(alloc_u64());
                let label = NonEmptyString::new(COPY_TX_SPLIT_CLIP)
                    .map_err(|_| ContextMenuError::ClipNotFound)?;
                let outcome = bus.dispatch(
                    Transaction {
                        id: tx_id,
                        actor: Actor::Human,
                        label,
                        commands: vec![
                            Command::UpdateAudioClip {
                                track_id,
                                clip: left,
                            },
                            Command::AddAudioClip {
                                track_id,
                                clip: right,
                            },
                        ],
                    },
                    registry,
                )?;
                Ok(ContextMenuOutcome::Committed(Box::new(outcome)))
            }
        },
        ContextMenuAction::DuplicateClip => match target {
            ClipSelectionKey::Midi { track_id, clip_id } => {
                let clip = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.clips.get(&clip_id))
                    .ok_or(ContextMenuError::ClipNotFound)?;
                let new_clip_id = ClipId::new(alloc_u64());
                let target_start = Tick::new(clip.start.get().saturating_add(clip.duration.get()));
                let mut note_id_map = BTreeMap::new();
                for &note_id in clip.notes.keys() {
                    note_id_map.insert(note_id, NoteId::new(alloc_u64()));
                }
                let tx_id = TransactionId::new(alloc_u64());
                let label = NonEmptyString::new(COPY_TX_DUPLICATE_CLIP)
                    .map_err(|_| ContextMenuError::ClipNotFound)?;
                let outcome = bus.dispatch(
                    Transaction {
                        id: tx_id,
                        actor: Actor::Human,
                        label,
                        commands: vec![Command::DuplicateMidiClip {
                            track_id,
                            source_clip_id: clip_id,
                            new_clip_id,
                            target_start,
                            note_id_map,
                        }],
                    },
                    registry,
                )?;
                Ok(ContextMenuOutcome::Committed(Box::new(outcome)))
            }
            ClipSelectionKey::Audio { track_id, clip_id } => {
                let mut dup = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.audio_clips.get(&clip_id))
                    .cloned()
                    .ok_or(ContextMenuError::ClipNotFound)?;
                dup.id = AudioClipId::new(alloc_u64());
                dup.start = Tick::new(dup.start.get().saturating_add(dup.duration.get()));
                let tx_id = TransactionId::new(alloc_u64());
                let label = NonEmptyString::new(COPY_TX_DUPLICATE_CLIP)
                    .map_err(|_| ContextMenuError::ClipNotFound)?;
                let outcome = bus.dispatch(
                    Transaction {
                        id: tx_id,
                        actor: Actor::Human,
                        label,
                        commands: vec![Command::AddAudioClip {
                            track_id,
                            clip: dup,
                        }],
                    },
                    registry,
                )?;
                Ok(ContextMenuOutcome::Committed(Box::new(outcome)))
            }
        },
        ContextMenuAction::ToggleMute => match target {
            ClipSelectionKey::Audio { track_id, clip_id } => {
                let mut clip = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.audio_clips.get(&clip_id))
                    .cloned()
                    .ok_or(ContextMenuError::ClipNotFound)?;
                clip.muted = !clip.muted;
                let tx_id = TransactionId::new(alloc_u64());
                let label = NonEmptyString::new(COPY_TX_TOGGLE_MUTE)
                    .map_err(|_| ContextMenuError::ClipNotFound)?;
                let outcome = bus.dispatch(
                    Transaction {
                        id: tx_id,
                        actor: Actor::Human,
                        label,
                        commands: vec![Command::UpdateAudioClip { track_id, clip }],
                    },
                    registry,
                )?;
                Ok(ContextMenuOutcome::Committed(Box::new(outcome)))
            }
            ClipSelectionKey::Midi { .. } => Err(ContextMenuError::UnsupportedForClipKind),
        },
        ContextMenuAction::SetFadeCurve(curve) => match target {
            ClipSelectionKey::Audio { track_id, clip_id } => {
                let mut clip = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.audio_clips.get(&clip_id))
                    .cloned()
                    .ok_or(ContextMenuError::ClipNotFound)?;
                if clip.fade_curve == curve {
                    return Ok(ContextMenuOutcome::NoOp);
                }
                clip.fade_curve = curve;
                let tx_id = TransactionId::new(alloc_u64());
                let label = NonEmptyString::new(COPY_TX_SET_FADE_CURVE)
                    .map_err(|_| ContextMenuError::ClipNotFound)?;
                let outcome = bus.dispatch(
                    Transaction {
                        id: tx_id,
                        actor: Actor::Human,
                        label,
                        commands: vec![Command::UpdateAudioClip { track_id, clip }],
                    },
                    registry,
                )?;
                Ok(ContextMenuOutcome::Committed(Box::new(outcome)))
            }
            ClipSelectionKey::Midi { .. } => Err(ContextMenuError::UnsupportedForClipKind),
        },
        ContextMenuAction::ResetGain => match target {
            ClipSelectionKey::Audio { track_id, clip_id } => {
                let mut clip = snapshot
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.audio_clips.get(&clip_id))
                    .cloned()
                    .ok_or(ContextMenuError::ClipNotFound)?;
                clip.gain_db = GainDb::new(0.0).map_err(|_| ContextMenuError::InvalidGain)?;
                let tx_id = TransactionId::new(alloc_u64());
                let label = NonEmptyString::new(COPY_TX_RESET_GAIN)
                    .map_err(|_| ContextMenuError::ClipNotFound)?;
                let outcome = bus.dispatch(
                    Transaction {
                        id: tx_id,
                        actor: Actor::Human,
                        label,
                        commands: vec![Command::UpdateAudioClip { track_id, clip }],
                    },
                    registry,
                )?;
                state.status_capsule = Some(COPY_STATUS_GAIN_RESET.to_string());
                Ok(ContextMenuOutcome::Committed(Box::new(outcome)))
            }
            ClipSelectionKey::Midi { .. } => Err(ContextMenuError::UnsupportedForClipKind),
        },
    }
}

pub fn build_context_menu_view(menu: &ContextMenuState, is_dark: bool, view: &mut ViewBuilder<'_>) {
    if !menu.open {
        return;
    }

    let bg = if is_dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(menu.clamped_rect.size.x.max(180.0)))
        .fill(bg.raw())
        .padding(Edges::ltrb(
            CONTEXT_MENU_PADDING_PX,
            CONTEXT_MENU_PADDING_PX,
            CONTEXT_MENU_PADDING_PX,
            CONTEXT_MENU_PADDING_PX,
        ))
        .gap(2.0);

    view.container(KEY_CONTEXT_MENU_ROOT, root_desc, |panel| {
        for (idx, item) in menu.items.iter().enumerate() {
            if item.separator_before {
                panel.divider(
                    ui_key!("daw_clip_menu_sep") ^ (idx as u64 + 1),
                    DividerDesc::rule(),
                );
            }
            let focused = menu.focused_index == Some(idx);
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            panel.container(
                ui_key!("daw_clip_menu_row") ^ (idx as u64 + 1),
                row_desc,
                |row| {
                    let display_label = if item.checked {
                        format!("✓ {}", item.label)
                    } else {
                        item.label.to_string()
                    };
                    let variant = if focused {
                        ButtonVariant::Primary
                    } else if item.destructive {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Subtle
                    };
                    let btn = ButtonDesc::new(Rect::ZERO, display_label)
                        .with_variant(variant)
                        .compact()
                        .with_accessible_name(item.accessible_label);
                    row.button_action(item.id, btn, item.action);
                    row.declare_semantic(item.id, Role::Button, item.accessible_label);

                    if let Some(shortcut) = item.shortcut {
                        row.badge(
                            ui_key!("daw_clip_menu_shortcut") ^ (idx as u64 + 1),
                            BadgeDesc::label(shortcut),
                        );
                    }
                },
            );
        }
        panel.declare_semantic(KEY_CONTEXT_MENU_ROOT, Role::Group, COPY_ACC_CONTEXT_MENU);
    });
}
