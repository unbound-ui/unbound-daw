use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::views::timeline_clip_ops::copy::{
    COPY_ACC_ANALYZE_AUDIO_HARMONY, COPY_ACC_CONTEXT_MENU, COPY_ACC_CONVERT_AUDIO_TO_MIDI_DRUMS,
    COPY_ACC_CONVERT_AUDIO_TO_MIDI_HARMONY, COPY_ACC_CONVERT_AUDIO_TO_MIDI_MELODY,
    COPY_ACC_CURVE_EQUAL_POWER, COPY_ACC_CURVE_EXPONENTIAL, COPY_ACC_CURVE_LINEAR, COPY_ACC_DELETE,
    COPY_ACC_DUPLICATE, COPY_ACC_MUTE, COPY_ACC_RECOLOR, COPY_ACC_RENAME, COPY_ACC_RESET_GAIN,
    COPY_ACC_SPLIT_AT_PLAYHEAD, COPY_ACC_UNMUTE, COPY_CURVE_EQUAL_POWER, COPY_CURVE_EXPONENTIAL,
    COPY_CURVE_LINEAR, COPY_MENU_ANALYZE_AUDIO_HARMONY, COPY_MENU_CONVERT_AUDIO_TO_MIDI_DRUMS,
    COPY_MENU_CONVERT_AUDIO_TO_MIDI_HARMONY, COPY_MENU_CONVERT_AUDIO_TO_MIDI_MELODY,
    COPY_MENU_DELETE, COPY_MENU_DUPLICATE, COPY_MENU_MUTE, COPY_MENU_RECOLOR, COPY_MENU_RENAME,
    COPY_MENU_RESET_GAIN, COPY_MENU_SPLIT_AT_PLAYHEAD, COPY_MENU_TITLE, COPY_MENU_UNMUTE,
    COPY_SHORTCUT_DELETE, COPY_SHORTCUT_DUPLICATE, COPY_SHORTCUT_MUTE, COPY_SHORTCUT_RENAME,
    COPY_SHORTCUT_RESET_GAIN, COPY_SHORTCUT_SPLIT, COPY_STATUS_IDLE, COPY_STATUS_MENU_OPEN,
    format_batch_action_label,
};
use crate::views::timeline_clip_ops::state::{ClipBatchCommit, ClipRef, TimelineClipOpsState};

pub const CONTEXT_MENU_WIDTH_PX: f32 = 236.0;
pub const CONTEXT_MENU_ITEM_HEIGHT_PX: f32 = 28.0;
pub const CONTEXT_MENU_HEADER_HEIGHT_PX: f32 = 28.0;
pub const CONTEXT_MENU_SEPARATOR_HEIGHT_PX: f32 = 9.0;
pub const CONTEXT_MENU_PADDING_PX: f32 = 8.0;
pub const CONTEXT_MENU_VIEWPORT_MARGIN_PX: f32 = 8.0;

pub const KEY_CLIP_CTX_MENU_ROOT: u64 = 0xD2C5_0001;
pub const KEY_CLIP_CTX_MENU_HEADER: u64 = 0xD2C5_0002;
pub const KEY_CLIP_CTX_MENU_ITEM_BASE: u64 = 0xD2C5_0100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContextMenuActionId {
    SplitAtPlayhead,
    DuplicateClips,
    ToggleMuteClips,
    SetFadeCurveLinear,
    SetFadeCurveEqualPower,
    SetFadeCurveExponential,
    ResetClipGain,
    ConvertAudioToMidiDrums,
    ConvertAudioToMidiMelody,
    ConvertAudioToMidiHarmony,
    AnalyzeAudioClipHarmony,
    TriggerRecolor,
    TriggerRename,
    DeleteClips,
}

impl ContextMenuActionId {
    pub const fn widget_key(self) -> u64 {
        let offset = match self {
            Self::SplitAtPlayhead => 1,
            Self::DuplicateClips => 2,
            Self::ToggleMuteClips => 3,
            Self::SetFadeCurveLinear => 4,
            Self::SetFadeCurveEqualPower => 5,
            Self::SetFadeCurveExponential => 6,
            Self::ResetClipGain => 7,
            Self::TriggerRecolor => 8,
            Self::TriggerRename => 9,
            Self::DeleteClips => 10,
            Self::ConvertAudioToMidiDrums => 11,
            Self::ConvertAudioToMidiMelody => 12,
            Self::ConvertAudioToMidiHarmony => 13,
            Self::AnalyzeAudioClipHarmony => 14,
        };
        KEY_CLIP_CTX_MENU_ITEM_BASE + offset
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuItem {
    pub id: ContextMenuActionId,
    pub label: String,
    pub shortcut_hint: Option<&'static str>,
    pub accessible_label: &'static str,
    pub enabled: bool,
    pub checked: bool,
    pub separator_before: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextMenuNavKey {
    Up,
    Down,
    Home,
    End,
    Enter,
    Escape,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ContextMenuKeyOutcome {
    MovedFocus(usize),
    Activated(ClipBatchCommit),
    Closed,
    Ignored,
}

pub fn compute_context_menu_rect(
    anchor: Vec2,
    viewport_width: f32,
    viewport_height: f32,
    item_count: usize,
    separator_count: usize,
) -> Rect {
    let vp_w = viewport_width.max(CONTEXT_MENU_WIDTH_PX + CONTEXT_MENU_VIEWPORT_MARGIN_PX * 2.0);
    let raw_h = CONTEXT_MENU_HEADER_HEIGHT_PX
        + CONTEXT_MENU_PADDING_PX * 2.0
        + item_count as f32 * CONTEXT_MENU_ITEM_HEIGHT_PX
        + separator_count as f32 * CONTEXT_MENU_SEPARATOR_HEIGHT_PX;
    let vp_h = viewport_height.max(CONTEXT_MENU_VIEWPORT_MARGIN_PX * 2.0 + 48.0);
    let menu_w = CONTEXT_MENU_WIDTH_PX.min(vp_w - CONTEXT_MENU_VIEWPORT_MARGIN_PX * 2.0);
    let menu_h = raw_h.min(vp_h - CONTEXT_MENU_VIEWPORT_MARGIN_PX * 2.0);

    let max_x =
        (vp_w - CONTEXT_MENU_VIEWPORT_MARGIN_PX - menu_w).max(CONTEXT_MENU_VIEWPORT_MARGIN_PX);
    let max_y =
        (vp_h - CONTEXT_MENU_VIEWPORT_MARGIN_PX - menu_h).max(CONTEXT_MENU_VIEWPORT_MARGIN_PX);

    let preferred_x = if anchor.x + menu_w + CONTEXT_MENU_VIEWPORT_MARGIN_PX > vp_w {
        anchor.x - menu_w
    } else {
        anchor.x
    };
    let preferred_y = if anchor.y + menu_h + CONTEXT_MENU_VIEWPORT_MARGIN_PX > vp_h {
        anchor.y - menu_h
    } else {
        anchor.y
    };

    let x = preferred_x.clamp(CONTEXT_MENU_VIEWPORT_MARGIN_PX, max_x);
    let y = preferred_y.clamp(CONTEXT_MENU_VIEWPORT_MARGIN_PX, max_y);
    Rect::new(x, y, menu_w, menu_h)
}

fn clip_contains_playhead(project: &Project, clip: ClipRef, playhead_tick: u64) -> bool {
    match clip {
        ClipRef::Midi { track_id, clip_id } => project
            .tracks
            .get(&track_id)
            .and_then(|t| t.clips.get(&clip_id))
            .is_some_and(|c| {
                let start = c.start.get();
                let end = start.saturating_add(c.duration.get());
                playhead_tick > start && playhead_tick < end
            }),
        ClipRef::Audio {
            track_id,
            audio_clip_id,
        } => project
            .tracks
            .get(&track_id)
            .and_then(|t| t.audio_clips.get(&audio_clip_id))
            .is_some_and(|c| {
                let start = c.start.get();
                let end = start.saturating_add(c.duration.get());
                playhead_tick > start && playhead_tick < end
            }),
    }
}

fn inspect_audio_targets(
    project: &Project,
    targets: &[ClipRef],
) -> (usize, bool, Option<AudioFadeCurve>) {
    let mut audio_count = 0usize;
    let mut muted_count = 0usize;
    let mut common_curve: Option<Option<AudioFadeCurve>> = None;

    for &clip in targets {
        if let ClipRef::Audio {
            track_id,
            audio_clip_id,
        } = clip
            && let Some(audio) = project
                .tracks
                .get(&track_id)
                .and_then(|t| t.audio_clips.get(&audio_clip_id))
        {
            audio_count += 1;
            if audio.muted {
                muted_count += 1;
            }
            common_curve = match common_curve {
                None => Some(Some(audio.fade_curve)),
                Some(Some(prev)) if prev == audio.fade_curve => Some(Some(prev)),
                Some(_) => Some(None),
            };
        }
    }

    let all_muted = audio_count > 0 && muted_count == audio_count;
    (audio_count, all_muted, common_curve.flatten())
}

pub fn build_context_menu_items(
    project: &Project,
    targets: &[ClipRef],
    playhead_tick: u64,
) -> Vec<ContextMenuItem> {
    let count = targets.len();
    let has_selection = count > 0;
    let can_split = targets
        .iter()
        .any(|&clip| clip_contains_playhead(project, clip, playhead_tick));
    let (audio_count, all_audio_muted, active_curve) = inspect_audio_targets(project, targets);
    let has_audio = audio_count > 0;

    let (mute_label, mute_acc) = if all_audio_muted {
        (COPY_MENU_UNMUTE, COPY_ACC_UNMUTE)
    } else {
        (COPY_MENU_MUTE, COPY_ACC_MUTE)
    };

    vec![
        ContextMenuItem {
            id: ContextMenuActionId::SplitAtPlayhead,
            label: COPY_MENU_SPLIT_AT_PLAYHEAD.to_string(),
            shortcut_hint: Some(COPY_SHORTCUT_SPLIT),
            accessible_label: COPY_ACC_SPLIT_AT_PLAYHEAD,
            enabled: can_split,
            checked: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::DuplicateClips,
            label: format_batch_action_label(COPY_MENU_DUPLICATE, count),
            shortcut_hint: Some(COPY_SHORTCUT_DUPLICATE),
            accessible_label: COPY_ACC_DUPLICATE,
            enabled: has_selection,
            checked: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::ToggleMuteClips,
            label: format_batch_action_label(mute_label, count),
            shortcut_hint: Some(COPY_SHORTCUT_MUTE),
            accessible_label: mute_acc,
            enabled: has_selection,
            checked: all_audio_muted,
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::SetFadeCurveLinear,
            label: COPY_CURVE_LINEAR.to_string(),
            shortcut_hint: None,
            accessible_label: COPY_ACC_CURVE_LINEAR,
            enabled: has_audio,
            checked: active_curve == Some(AudioFadeCurve::Linear),
            separator_before: true,
        },
        ContextMenuItem {
            id: ContextMenuActionId::SetFadeCurveEqualPower,
            label: COPY_CURVE_EQUAL_POWER.to_string(),
            shortcut_hint: None,
            accessible_label: COPY_ACC_CURVE_EQUAL_POWER,
            enabled: has_audio,
            checked: active_curve == Some(AudioFadeCurve::EqualPower),
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::SetFadeCurveExponential,
            label: COPY_CURVE_EXPONENTIAL.to_string(),
            shortcut_hint: None,
            accessible_label: COPY_ACC_CURVE_EXPONENTIAL,
            enabled: has_audio,
            checked: active_curve == Some(AudioFadeCurve::Exponential),
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::ResetClipGain,
            label: COPY_MENU_RESET_GAIN.to_string(),
            shortcut_hint: Some(COPY_SHORTCUT_RESET_GAIN),
            accessible_label: COPY_ACC_RESET_GAIN,
            enabled: has_audio,
            checked: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::ConvertAudioToMidiDrums,
            label: COPY_MENU_CONVERT_AUDIO_TO_MIDI_DRUMS.to_string(),
            shortcut_hint: None,
            accessible_label: COPY_ACC_CONVERT_AUDIO_TO_MIDI_DRUMS,
            enabled: has_audio,
            checked: false,
            separator_before: true,
        },
        ContextMenuItem {
            id: ContextMenuActionId::ConvertAudioToMidiMelody,
            label: COPY_MENU_CONVERT_AUDIO_TO_MIDI_MELODY.to_string(),
            shortcut_hint: None,
            accessible_label: COPY_ACC_CONVERT_AUDIO_TO_MIDI_MELODY,
            enabled: has_audio,
            checked: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::ConvertAudioToMidiHarmony,
            label: COPY_MENU_CONVERT_AUDIO_TO_MIDI_HARMONY.to_string(),
            shortcut_hint: None,
            accessible_label: COPY_ACC_CONVERT_AUDIO_TO_MIDI_HARMONY,
            enabled: has_audio,
            checked: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::AnalyzeAudioClipHarmony,
            label: COPY_MENU_ANALYZE_AUDIO_HARMONY.to_string(),
            shortcut_hint: None,
            accessible_label: COPY_ACC_ANALYZE_AUDIO_HARMONY,
            enabled: has_audio,
            checked: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::TriggerRecolor,
            label: COPY_MENU_RECOLOR.to_string(),
            shortcut_hint: None,
            accessible_label: COPY_ACC_RECOLOR,
            enabled: has_selection,
            checked: false,
            separator_before: true,
        },
        ContextMenuItem {
            id: ContextMenuActionId::TriggerRename,
            label: COPY_MENU_RENAME.to_string(),
            shortcut_hint: Some(COPY_SHORTCUT_RENAME),
            accessible_label: COPY_ACC_RENAME,
            enabled: count == 1,
            checked: false,
            separator_before: false,
        },
        ContextMenuItem {
            id: ContextMenuActionId::DeleteClips,
            label: format_batch_action_label(COPY_MENU_DELETE, count),
            shortcut_hint: Some(COPY_SHORTCUT_DELETE),
            accessible_label: COPY_ACC_DELETE,
            enabled: has_selection,
            checked: false,
            separator_before: true,
        },
    ]
}

pub fn open_context_menu(
    state: &mut TimelineClipOpsState,
    project: &Project,
    clicked_clip: ClipRef,
    anchor: Vec2,
    playhead_tick: u64,
    viewport_width: f32,
    viewport_height: f32,
) -> bool {
    state.marquee = None;
    state.active_handle = None;
    if !state.selection.contains(clicked_clip) {
        state.selection.select_single(clicked_clip);
    }
    let targets: Vec<ClipRef> = state.selection.iter().collect();
    if targets.is_empty() {
        return false;
    }
    let items = build_context_menu_items(project, &targets, playhead_tick);
    let separator_count = items.iter().filter(|i| i.separator_before).count();
    let popup_rect = compute_context_menu_rect(
        anchor,
        viewport_width,
        viewport_height,
        items.len(),
        separator_count,
    );
    let first_enabled = items.iter().position(|item| item.enabled);
    state.context_menu.open = true;
    state.context_menu.anchor = anchor;
    state.context_menu.popup_rect = popup_rect;
    state.context_menu.target_clips = targets;
    state.context_menu.items = items;
    state.context_menu.focused_index = first_enabled;
    state.status_message = COPY_STATUS_MENU_OPEN.to_string();
    true
}

pub fn dispatch_context_menu_action(
    state: &mut TimelineClipOpsState,
    project: &Project,
    action_id: ContextMenuActionId,
    playhead_tick: u64,
) -> Option<ClipBatchCommit> {
    if !state.context_menu.open {
        return None;
    }
    let item = state
        .context_menu
        .items
        .iter()
        .find(|i| i.id == action_id)?;
    if !item.enabled {
        return None;
    }
    let targets = state.context_menu.target_clips.clone();
    let (_, all_audio_muted, _) = inspect_audio_targets(project, &targets);
    let commit = match action_id {
        ContextMenuActionId::SplitAtPlayhead => {
            let splittable: Vec<ClipRef> = targets
                .into_iter()
                .filter(|&c| clip_contains_playhead(project, c, playhead_tick))
                .collect();
            if splittable.is_empty() {
                return None;
            }
            ClipBatchCommit::SplitAtPlayhead {
                clips: splittable,
                playhead_tick,
            }
        }
        ContextMenuActionId::DuplicateClips => {
            ClipBatchCommit::BatchDuplicateClips { clips: targets }
        }
        ContextMenuActionId::ToggleMuteClips => ClipBatchCommit::BatchSetMuted {
            clips: targets,
            muted: !all_audio_muted,
        },
        ContextMenuActionId::SetFadeCurveLinear => ClipBatchCommit::SetAudioFadeCurve {
            clips: targets.into_iter().filter(|c| c.is_audio()).collect(),
            curve: AudioFadeCurve::Linear,
        },
        ContextMenuActionId::SetFadeCurveEqualPower => ClipBatchCommit::SetAudioFadeCurve {
            clips: targets.into_iter().filter(|c| c.is_audio()).collect(),
            curve: AudioFadeCurve::EqualPower,
        },
        ContextMenuActionId::SetFadeCurveExponential => ClipBatchCommit::SetAudioFadeCurve {
            clips: targets.into_iter().filter(|c| c.is_audio()).collect(),
            curve: AudioFadeCurve::Exponential,
        },
        ContextMenuActionId::ResetClipGain => ClipBatchCommit::SetAudioClipGainDb {
            clips: targets.into_iter().filter(|c| c.is_audio()).collect(),
            gain_db: 0.0,
        },
        ContextMenuActionId::ConvertAudioToMidiDrums => ClipBatchCommit::ConvertAudioToMidiDrums {
            clips: targets.into_iter().filter(|c| c.is_audio()).collect(),
        },
        ContextMenuActionId::ConvertAudioToMidiMelody => {
            ClipBatchCommit::ConvertAudioToMidiMelody {
                clips: targets.into_iter().filter(|c| c.is_audio()).collect(),
            }
        }
        ContextMenuActionId::ConvertAudioToMidiHarmony => {
            ClipBatchCommit::ConvertAudioToMidiHarmony {
                clips: targets.into_iter().filter(|c| c.is_audio()).collect(),
            }
        }
        ContextMenuActionId::AnalyzeAudioClipHarmony => ClipBatchCommit::AnalyzeAudioClipHarmony {
            clips: targets.into_iter().filter(|c| c.is_audio()).collect(),
        },
        ContextMenuActionId::TriggerRecolor => {
            ClipBatchCommit::RequestRecolorClips { clips: targets }
        }
        ContextMenuActionId::TriggerRename => {
            let clip = *targets.first()?;
            ClipBatchCommit::RequestRenameClip { clip }
        }
        ContextMenuActionId::DeleteClips => ClipBatchCommit::BatchDeleteClips { clips: targets },
    };
    state.context_menu.close();
    state.last_commit = Some(commit.clone());
    state.status_message = COPY_STATUS_IDLE.to_string();
    Some(commit)
}

fn find_next_enabled(
    items: &[ContextMenuItem],
    current: Option<usize>,
    step: isize,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let len = items.len();
    let start = match current {
        Some(idx) => idx,
        None => {
            return if step >= 0 {
                items.iter().position(|i| i.enabled)
            } else {
                items.iter().rposition(|i| i.enabled)
            };
        }
    };
    for offset in 1..=len {
        let candidate = if step >= 0 {
            (start + offset) % len
        } else {
            (start + len - (offset % len)) % len
        };
        if items[candidate].enabled {
            return Some(candidate);
        }
    }
    None
}

pub fn handle_context_menu_key(
    state: &mut TimelineClipOpsState,
    project: &Project,
    key: ContextMenuNavKey,
    playhead_tick: u64,
) -> ContextMenuKeyOutcome {
    if !state.context_menu.open {
        return ContextMenuKeyOutcome::Ignored;
    }
    match key {
        ContextMenuNavKey::Escape => {
            state.context_menu.close();
            state.status_message = COPY_STATUS_IDLE.to_string();
            ContextMenuKeyOutcome::Closed
        }
        ContextMenuNavKey::Down => {
            if let Some(next) = find_next_enabled(
                &state.context_menu.items,
                state.context_menu.focused_index,
                1,
            ) {
                state.context_menu.focused_index = Some(next);
                ContextMenuKeyOutcome::MovedFocus(next)
            } else {
                ContextMenuKeyOutcome::Ignored
            }
        }
        ContextMenuNavKey::Up => {
            if let Some(prev) = find_next_enabled(
                &state.context_menu.items,
                state.context_menu.focused_index,
                -1,
            ) {
                state.context_menu.focused_index = Some(prev);
                ContextMenuKeyOutcome::MovedFocus(prev)
            } else {
                ContextMenuKeyOutcome::Ignored
            }
        }
        ContextMenuNavKey::Home => {
            if let Some(first) = state.context_menu.items.iter().position(|i| i.enabled) {
                state.context_menu.focused_index = Some(first);
                ContextMenuKeyOutcome::MovedFocus(first)
            } else {
                ContextMenuKeyOutcome::Ignored
            }
        }
        ContextMenuNavKey::End => {
            if let Some(last) = state.context_menu.items.iter().rposition(|i| i.enabled) {
                state.context_menu.focused_index = Some(last);
                ContextMenuKeyOutcome::MovedFocus(last)
            } else {
                ContextMenuKeyOutcome::Ignored
            }
        }
        ContextMenuNavKey::Enter => {
            let Some(action_id) = state.context_menu.focused_action() else {
                return ContextMenuKeyOutcome::Ignored;
            };
            match dispatch_context_menu_action(state, project, action_id, playhead_tick) {
                Some(commit) => ContextMenuKeyOutcome::Activated(commit),
                None => ContextMenuKeyOutcome::Ignored,
            }
        }
    }
}

pub fn build_clip_context_menu_view(state: &TimelineClipOpsState, view: &mut ViewBuilder<'_>) {
    if !state.context_menu.open {
        return;
    }
    let rect = state.context_menu.popup_rect;
    let menu_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x.max(180.0)))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            CONTEXT_MENU_PADDING_PX,
            CONTEXT_MENU_PADDING_PX,
            CONTEXT_MENU_PADDING_PX,
            CONTEXT_MENU_PADDING_PX,
        ))
        .gap(3.0);

    view.container(KEY_CLIP_CTX_MENU_ROOT, menu_desc, |menu| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        menu.container(KEY_CLIP_CTX_MENU_HEADER, header_desc, |header| {
            header.text(
                KEY_CLIP_CTX_MENU_HEADER ^ 1,
                COPY_MENU_TITLE,
                TextStyle::sized(12.0),
            );
            header.badge(
                KEY_CLIP_CTX_MENU_HEADER ^ 2,
                BadgeDesc::label(format!("{} 项", state.context_menu.target_clips.len())),
            );
        });

        for (idx, item) in state.context_menu.items.iter().enumerate() {
            if item.separator_before {
                menu.divider(
                    KEY_CLIP_CTX_MENU_ITEM_BASE ^ ((idx as u64 + 1) << 8),
                    DividerDesc::rule(),
                );
            }
            let focused = state.context_menu.focused_index == Some(idx);
            let display_text = match (item.checked, item.shortcut_hint) {
                (true, Some(sc)) => format!("✓ {}  [{}]", item.label, sc),
                (true, None) => format!("✓ {}", item.label),
                (false, Some(sc)) => format!("{}  [{}]", item.label, sc),
                (false, None) => item.label.clone(),
            };
            let btn_key = item.id.widget_key();
            let variant = if focused && item.enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            };
            let btn = ButtonDesc::new(Rect::ZERO, display_text)
                .with_variant(variant)
                .compact()
                .with_accessible_name(item.accessible_label);
            menu.button_action(btn_key, btn, item.id);
            menu.declare_semantic(btn_key, Role::Button, item.accessible_label);
        }
    });
    view.declare_semantic(KEY_CLIP_CTX_MENU_ROOT, Role::Group, COPY_ACC_CONTEXT_MENU);
}
