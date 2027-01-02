use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_TEMPO_BPM_MILLI: u32 = 20_000;
const MAX_TEMPO_BPM_MILLI: u32 = 999_000;
const MIN_TIME_SIG_NUMERATOR: u8 = 1;
const MAX_TIME_SIG_NUMERATOR: u8 = 64;
const DEFAULT_MAX_SCENES: usize = 512;
const MAX_SCENE_NAME_CHARS: usize = 64;
const MAX_CLIP_NAME_CHARS: usize = 64;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn is_valid(self) -> bool {
        self.numerator >= MIN_TIME_SIG_NUMERATOR
            && self.numerator <= MAX_TIME_SIG_NUMERATOR
            && matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipSlotKind {
    Audio,
    Midi,
    AutomationOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackPlaybackState {
    Stopped,
    Playing,
    Queued,
    Recording,
    Bypassed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    PlayNext,
    PlayPrevious,
    PlayFirst,
    PlayLast,
    PlayAnyOther,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CaptureScope {
    PlayingOnly,
    PlayingAndQueued,
    PlayingAndRecording,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InsertPosition {
    AfterSelected,
    BeforeSelected,
    AtIndex(usize),
    AppendEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SceneFollowBehavior {
    KeepPlayingSeamlessly,
    SelectOnly,
    RetriggerNewScene,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowActionSpec {
    pub kind: FollowActionKind,
    pub wait_beats_milli: u64,
    pub probability_permille: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipSlotSnapshot {
    pub clip_id: ClipId,
    pub clip_name: String,
    pub source_scene_index: usize,
    pub kind: ClipSlotKind,
    pub length_beats_milli: u64,
    pub playhead_beats_milli: u64,
    pub loop_enabled: bool,
    pub tempo_bpm_milli: Option<u32>,
    pub time_sig: Option<TimeSignature>,
    pub gain_db_milli: i32,
    pub color: RgbColor,
    pub follow_action: FollowActionSpec,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedClipSlot {
    pub clip_id: ClipId,
    pub clip_name: String,
    pub origin_scene_index: usize,
    pub origin_scene_id: Option<SceneId>,
    pub kind: ClipSlotKind,
    pub length_beats_milli: u64,
    pub captured_playhead_beats_milli: u64,
    pub loop_enabled: bool,
    pub tempo_bpm_milli: Option<u32>,
    pub time_sig: Option<TimeSignature>,
    pub gain_db_milli: i32,
    pub color: RgbColor,
    pub follow_action: FollowActionSpec,
    pub promoted_from_queued: bool,
    pub captured_while_recording: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotCaptureDisposition {
    Captured(CapturedClipSlot),
    EmptyStopped,
    SkippedMuted,
    SkippedExcluded,
    SkippedBypassed,
    SkippedOutOfScope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackSessionState {
    pub track_id: TrackId,
    pub track_name: String,
    pub muted: bool,
    pub playback_state: TrackPlaybackState,
    pub active_slot: Option<ClipSlotSnapshot>,
    pub queued_slot: Option<ClipSlotSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneRow {
    pub scene_id: SceneId,
    pub name: String,
    pub tempo_bpm_milli: Option<u32>,
    pub time_sig: Option<TimeSignature>,
    pub slots: BTreeMap<TrackId, CapturedClipSlot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSnapshotState {
    pub tracks: BTreeMap<TrackId, TrackSessionState>,
    pub scenes: Vec<SceneRow>,
    pub selected_scene_index: Option<usize>,
    pub next_scene_id: u64,
    pub global_tempo_bpm_milli: u32,
    pub global_time_sig: TimeSignature,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureInsertPolicy {
    pub scope: CaptureScope,
    pub insert_position: InsertPosition,
    pub follow_behavior: SceneFollowBehavior,
    pub allow_empty_scene: bool,
    pub include_muted_tracks: bool,
    pub skip_bypassed_tracks: bool,
    pub derive_scene_tempo: bool,
    pub derive_scene_time_sig: bool,
    pub scene_name_override: Option<String>,
    pub excluded_tracks: BTreeSet<TrackId>,
    pub max_scenes: usize,
}

impl Default for CaptureInsertPolicy {
    fn default() -> Self {
        Self {
            scope: CaptureScope::PlayingOnly,
            insert_position: InsertPosition::AfterSelected,
            follow_behavior: SceneFollowBehavior::KeepPlayingSeamlessly,
            allow_empty_scene: false,
            include_muted_tracks: false,
            skip_bypassed_tracks: true,
            derive_scene_tempo: true,
            derive_scene_time_sig: true,
            scene_name_override: None,
            excluded_tracks: BTreeSet::new(),
            max_scenes: DEFAULT_MAX_SCENES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureWarning {
    EmptySceneCaptured,
    MixedTempo {
        candidates_bpm_milli: Vec<u32>,
        selected_bpm_milli: u32,
    },
    MixedTimeSignature {
        candidates: Vec<TimeSignature>,
        selected: TimeSignature,
    },
    DuplicateSceneNameRenamed {
        requested: String,
        resolved: String,
    },
    ExcludedTracksOmitted {
        count: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureInsertError {
    InvalidGlobalTempo {
        bpm_milli: u32,
    },
    InvalidGlobalTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidSelectedScene {
        index: usize,
        scene_count: usize,
    },
    InvalidInsertIndex {
        index: usize,
        scene_count: usize,
    },
    SceneCapacityExceeded {
        current: usize,
        max_scenes: usize,
    },
    EmptyCaptureDisallowed,
    EmptySceneName,
    SceneNameTooLong {
        char_count: usize,
        max_chars: usize,
    },
    InvalidClipLength {
        track_id: TrackId,
        clip_id: ClipId,
    },
    PlayheadOutOfBounds {
        track_id: TrackId,
        clip_id: ClipId,
        playhead_beats_milli: u64,
        length_beats_milli: u64,
    },
    InvalidClipTempo {
        track_id: TrackId,
        clip_id: ClipId,
        bpm_milli: u32,
    },
    InvalidClipTimeSignature {
        track_id: TrackId,
        clip_id: ClipId,
        numerator: u8,
        denominator: u8,
    },
    InvalidClipName {
        track_id: TrackId,
        clip_id: ClipId,
    },
    InvalidFollowActionProbability {
        track_id: TrackId,
        clip_id: ClipId,
        probability_permille: u16,
    },
    InvalidSourceSceneIndex {
        track_id: TrackId,
        clip_id: ClipId,
        source_scene_index: usize,
        scene_count: usize,
    },
    TrackIdMismatch {
        key: TrackId,
        inner: TrackId,
    },
    MissingActiveSlot {
        track_id: TrackId,
    },
    MissingQueuedSlot {
        track_id: TrackId,
    },
    DuplicateSceneId {
        scene_id: SceneId,
    },
    SceneIdExhausted,
    UndoTokenMismatch {
        expected_scene_id: SceneId,
        inserted_at_index: usize,
    },
}

impl fmt::Display for CaptureInsertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGlobalTempo { bpm_milli } => {
                write!(f, "全局速度非法：{}（毫拍/分）超出允许范围", bpm_milli)
            }
            Self::InvalidGlobalTimeSignature {
                numerator,
                denominator,
            } => write!(f, "全局拍号非法：{}/{}", numerator, denominator),
            Self::InvalidSelectedScene { index, scene_count } => write!(
                f,
                "当前选中场景索引越界：{}，现有场景总数 {}",
                index, scene_count
            ),
            Self::InvalidInsertIndex { index, scene_count } => write!(
                f,
                "目标插入索引越界：{}，允许范围 0..={}",
                index, scene_count
            ),
            Self::SceneCapacityExceeded {
                current,
                max_scenes,
            } => write!(f, "场景数量已达上限：当前 {}，最大 {}", current, max_scenes),
            Self::EmptyCaptureDisallowed => {
                write!(f, "当前没有可捕获的活动片段，策略禁止插入空场景")
            }
            Self::EmptySceneName => write!(f, "场景名称不能为空"),
            Self::SceneNameTooLong {
                char_count,
                max_chars,
            } => write!(
                f,
                "场景名称过长：{} 字符，最大允许 {} 字符",
                char_count, max_chars
            ),
            Self::InvalidClipLength { track_id, clip_id } => {
                write!(f, "轨道 {} 片段 {} 长度必须大于零", track_id.0, clip_id.0)
            }
            Self::PlayheadOutOfBounds {
                track_id,
                clip_id,
                playhead_beats_milli,
                length_beats_milli,
            } => write!(
                f,
                "轨道 {} 片段 {} 播放头越界：{} > {}",
                track_id.0, clip_id.0, playhead_beats_milli, length_beats_milli
            ),
            Self::InvalidClipTempo {
                track_id,
                clip_id,
                bpm_milli,
            } => write!(
                f,
                "轨道 {} 片段 {} 速度非法：{}",
                track_id.0, clip_id.0, bpm_milli
            ),
            Self::InvalidClipTimeSignature {
                track_id,
                clip_id,
                numerator,
                denominator,
            } => write!(
                f,
                "轨道 {} 片段 {} 拍号非法：{}/{}",
                track_id.0, clip_id.0, numerator, denominator
            ),
            Self::InvalidClipName { track_id, clip_id } => {
                write!(f, "轨道 {} 片段 {} 名称为空或过长", track_id.0, clip_id.0)
            }
            Self::InvalidFollowActionProbability {
                track_id,
                clip_id,
                probability_permille,
            } => write!(
                f,
                "轨道 {} 片段 {} 后续动作概率非法：{}‰",
                track_id.0, clip_id.0, probability_permille
            ),
            Self::InvalidSourceSceneIndex {
                track_id,
                clip_id,
                source_scene_index,
                scene_count,
            } => write!(
                f,
                "轨道 {} 片段 {} 来源场景索引越界：{}，场景总数 {}",
                track_id.0, clip_id.0, source_scene_index, scene_count
            ),
            Self::TrackIdMismatch { key, inner } => {
                write!(f, "轨道键 {} 与内部轨道编号 {} 不一致", key.0, inner.0)
            }
            Self::MissingActiveSlot { track_id } => {
                write!(f, "轨道 {} 处于活动状态但缺少活动片段槽位", track_id.0)
            }
            Self::MissingQueuedSlot { track_id } => {
                write!(f, "轨道 {} 处于排队状态但缺少排队片段槽位", track_id.0)
            }
            Self::DuplicateSceneId { scene_id } => {
                write!(f, "场景编号重复：{}", scene_id.0)
            }
            Self::SceneIdExhausted => write!(f, "场景编号已耗尽，无法分配新场景"),
            Self::UndoTokenMismatch {
                expected_scene_id,
                inserted_at_index,
            } => write!(
                f,
                "撤销令牌不匹配：期望在索引 {} 处找到场景 {}",
                inserted_at_index, expected_scene_id.0
            ),
        }
    }
}

impl std::error::Error for CaptureInsertError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureInsertPlan {
    pub new_scene_id: SceneId,
    pub new_scene_name: String,
    pub inserted_at_index: usize,
    pub shifted_scene_indices: BTreeMap<usize, usize>,
    pub slot_dispositions: BTreeMap<TrackId, SlotCaptureDisposition>,
    pub captured_count: usize,
    pub empty_count: usize,
    pub skipped_count: usize,
    pub derived_tempo_bpm_milli: Option<u32>,
    pub derived_time_sig: Option<TimeSignature>,
    pub follow_behavior: SceneFollowBehavior,
    pub warnings: Vec<CaptureWarning>,
    pub digest: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureUndoToken {
    pub inserted_scene_id: SceneId,
    pub inserted_at_index: usize,
    pub previous_selected_scene_index: Option<usize>,
    pub previous_next_scene_id: u64,
    pub previous_active_scene_indices: BTreeMap<TrackId, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureApplyResult {
    pub state: SessionSnapshotState,
    pub undo_token: CaptureUndoToken,
    pub retriggered_tracks: Vec<TrackId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneCaptureDiff {
    pub added_scene_indices: Vec<usize>,
    pub removed_scene_indices: Vec<usize>,
    pub shifted_scene_ids: BTreeMap<SceneId, (usize, usize)>,
    pub captured_track_ids: Vec<TrackId>,
    pub selected_scene_before: Option<usize>,
    pub selected_scene_after: Option<usize>,
}

pub fn validate_session_state(state: &SessionSnapshotState) -> Result<(), CaptureInsertError> {
    if state.global_tempo_bpm_milli < MIN_TEMPO_BPM_MILLI
        || state.global_tempo_bpm_milli > MAX_TEMPO_BPM_MILLI
    {
        return Err(CaptureInsertError::InvalidGlobalTempo {
            bpm_milli: state.global_tempo_bpm_milli,
        });
    }
    if !state.global_time_sig.is_valid() {
        return Err(CaptureInsertError::InvalidGlobalTimeSignature {
            numerator: state.global_time_sig.numerator,
            denominator: state.global_time_sig.denominator,
        });
    }
    if let Some(selected) = state.selected_scene_index
        && selected >= state.scenes.len()
    {
        return Err(CaptureInsertError::InvalidSelectedScene {
            index: selected,
            scene_count: state.scenes.len(),
        });
    }

    let mut seen_scene_ids = BTreeSet::new();
    for scene in &state.scenes {
        if !seen_scene_ids.insert(scene.scene_id) {
            return Err(CaptureInsertError::DuplicateSceneId {
                scene_id: scene.scene_id,
            });
        }
        if scene.name.trim().is_empty() {
            return Err(CaptureInsertError::EmptySceneName);
        }
    }

    let scene_count = state.scenes.len();
    for (track_key, track) in &state.tracks {
        if *track_key != track.track_id {
            return Err(CaptureInsertError::TrackIdMismatch {
                key: *track_key,
                inner: track.track_id,
            });
        }
        match track.playback_state {
            TrackPlaybackState::Playing | TrackPlaybackState::Recording => {
                if let Some(slot) = &track.active_slot {
                    validate_clip_slot(track.track_id, slot, scene_count)?;
                } else {
                    return Err(CaptureInsertError::MissingActiveSlot {
                        track_id: track.track_id,
                    });
                }
            }
            TrackPlaybackState::Queued => {
                if let Some(slot) = &track.queued_slot {
                    validate_clip_slot(track.track_id, slot, scene_count)?;
                } else {
                    return Err(CaptureInsertError::MissingQueuedSlot {
                        track_id: track.track_id,
                    });
                }
                if let Some(active) = &track.active_slot {
                    validate_clip_slot(track.track_id, active, scene_count)?;
                }
            }
            TrackPlaybackState::Stopped | TrackPlaybackState::Bypassed => {
                if let Some(active) = &track.active_slot {
                    validate_clip_slot(track.track_id, active, scene_count)?;
                }
            }
        }
    }

    Ok(())
}

fn validate_clip_slot(
    track_id: TrackId,
    slot: &ClipSlotSnapshot,
    scene_count: usize,
) -> Result<(), CaptureInsertError> {
    let trimmed = slot.clip_name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_CLIP_NAME_CHARS {
        return Err(CaptureInsertError::InvalidClipName {
            track_id,
            clip_id: slot.clip_id,
        });
    }
    if slot.length_beats_milli == 0 {
        return Err(CaptureInsertError::InvalidClipLength {
            track_id,
            clip_id: slot.clip_id,
        });
    }
    if slot.playhead_beats_milli > slot.length_beats_milli {
        return Err(CaptureInsertError::PlayheadOutOfBounds {
            track_id,
            clip_id: slot.clip_id,
            playhead_beats_milli: slot.playhead_beats_milli,
            length_beats_milli: slot.length_beats_milli,
        });
    }
    if let Some(bpm_milli) = slot.tempo_bpm_milli
        && !(MIN_TEMPO_BPM_MILLI..=MAX_TEMPO_BPM_MILLI).contains(&bpm_milli)
    {
        return Err(CaptureInsertError::InvalidClipTempo {
            track_id,
            clip_id: slot.clip_id,
            bpm_milli,
        });
    }
    if let Some(sig) = slot.time_sig
        && !sig.is_valid()
    {
        return Err(CaptureInsertError::InvalidClipTimeSignature {
            track_id,
            clip_id: slot.clip_id,
            numerator: sig.numerator,
            denominator: sig.denominator,
        });
    }
    if slot.follow_action.probability_permille > 1000 {
        return Err(CaptureInsertError::InvalidFollowActionProbability {
            track_id,
            clip_id: slot.clip_id,
            probability_permille: slot.follow_action.probability_permille,
        });
    }
    if slot.source_scene_index >= scene_count {
        return Err(CaptureInsertError::InvalidSourceSceneIndex {
            track_id,
            clip_id: slot.clip_id,
            source_scene_index: slot.source_scene_index,
            scene_count,
        });
    }
    Ok(())
}

fn resolve_insert_index(
    state: &SessionSnapshotState,
    position: InsertPosition,
) -> Result<usize, CaptureInsertError> {
    let scene_count = state.scenes.len();
    match position {
        InsertPosition::AfterSelected => match state.selected_scene_index {
            Some(idx) => Ok(idx.saturating_add(1)),
            None => Ok(scene_count),
        },
        InsertPosition::BeforeSelected => match state.selected_scene_index {
            Some(idx) => Ok(idx),
            None => Ok(0),
        },
        InsertPosition::AtIndex(index) => {
            if index > scene_count {
                return Err(CaptureInsertError::InvalidInsertIndex { index, scene_count });
            }
            Ok(index)
        }
        InsertPosition::AppendEnd => Ok(scene_count),
    }
}

fn allocate_scene_id(state: &SessionSnapshotState) -> Result<SceneId, CaptureInsertError> {
    let used: BTreeSet<u64> = state.scenes.iter().map(|s| s.scene_id.0).collect();
    let mut candidate = state.next_scene_id.max(1);
    while used.contains(&candidate) {
        candidate = candidate
            .checked_add(1)
            .ok_or(CaptureInsertError::SceneIdExhausted)?;
    }
    Ok(SceneId(candidate))
}

fn resolve_scene_name(
    state: &SessionSnapshotState,
    policy: &CaptureInsertPolicy,
    inserted_at_index: usize,
    warnings: &mut Vec<CaptureWarning>,
) -> Result<String, CaptureInsertError> {
    let base_name = match &policy.scene_name_override {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(CaptureInsertError::EmptySceneName);
            }
            let char_count = trimmed.chars().count();
            if char_count > MAX_SCENE_NAME_CHARS {
                return Err(CaptureInsertError::SceneNameTooLong {
                    char_count,
                    max_chars: MAX_SCENE_NAME_CHARS,
                });
            }
            trimmed.to_string()
        }
        None => format!("捕获场景 {}", inserted_at_index.saturating_add(1)),
    };

    let existing_names: BTreeSet<String> = state.scenes.iter().map(|s| s.name.clone()).collect();
    if !existing_names.contains(&base_name) {
        return Ok(base_name);
    }

    let mut suffix = 2usize;
    loop {
        let candidate = format!("{} ({})", base_name, suffix);
        if !existing_names.contains(&candidate) {
            warnings.push(CaptureWarning::DuplicateSceneNameRenamed {
                requested: base_name,
                resolved: candidate.clone(),
            });
            return Ok(candidate);
        }
        suffix = suffix.saturating_add(1);
    }
}

fn to_captured_slot(
    state: &SessionSnapshotState,
    slot: &ClipSlotSnapshot,
    promoted_from_queued: bool,
    captured_while_recording: bool,
) -> CapturedClipSlot {
    let origin_scene_id = state
        .scenes
        .get(slot.source_scene_index)
        .map(|s| s.scene_id);
    CapturedClipSlot {
        clip_id: slot.clip_id,
        clip_name: slot.clip_name.clone(),
        origin_scene_index: slot.source_scene_index,
        origin_scene_id,
        kind: slot.kind,
        length_beats_milli: slot.length_beats_milli,
        captured_playhead_beats_milli: slot.playhead_beats_milli,
        loop_enabled: slot.loop_enabled,
        tempo_bpm_milli: slot.tempo_bpm_milli,
        time_sig: slot.time_sig,
        gain_db_milli: slot.gain_db_milli,
        color: slot.color,
        follow_action: slot.follow_action.clone(),
        promoted_from_queued,
        captured_while_recording,
    }
}

fn select_dominant_tempo(
    captured: &[&CapturedClipSlot],
    warnings: &mut Vec<CaptureWarning>,
) -> Option<u32> {
    let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
    for slot in captured {
        if let Some(bpm) = slot.tempo_bpm_milli {
            let entry = counts.entry(bpm).or_insert(0);
            *entry = entry.saturating_add(1);
        }
    }
    if counts.is_empty() {
        return None;
    }
    let mut best_bpm = 0u32;
    let mut best_count = 0usize;
    for (bpm, count) in &counts {
        if *count > best_count {
            best_bpm = *bpm;
            best_count = *count;
        }
    }
    if counts.len() > 1 {
        let candidates_bpm_milli = counts.keys().copied().collect();
        warnings.push(CaptureWarning::MixedTempo {
            candidates_bpm_milli,
            selected_bpm_milli: best_bpm,
        });
    }
    Some(best_bpm)
}

fn select_dominant_time_sig(
    captured: &[&CapturedClipSlot],
    warnings: &mut Vec<CaptureWarning>,
) -> Option<TimeSignature> {
    let mut counts: BTreeMap<TimeSignature, usize> = BTreeMap::new();
    for slot in captured {
        if let Some(sig) = slot.time_sig {
            let entry = counts.entry(sig).or_insert(0);
            *entry = entry.saturating_add(1);
        }
    }
    if counts.is_empty() {
        return None;
    }
    let mut best_sig = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let mut best_count = 0usize;
    for (sig, count) in &counts {
        if *count > best_count {
            best_sig = *sig;
            best_count = *count;
        }
    }
    if counts.len() > 1 {
        let candidates = counts.keys().copied().collect();
        warnings.push(CaptureWarning::MixedTimeSignature {
            candidates,
            selected: best_sig,
        });
    }
    Some(best_sig)
}

fn fnv_write_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_write_str(hash: &mut u64, text: &str) {
    fnv_write_u64(hash, text.len() as u64);
    for byte in text.as_bytes() {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn canonical_plan_digest(
    new_scene_id: SceneId,
    new_scene_name: &str,
    inserted_at_index: usize,
    slot_dispositions: &BTreeMap<TrackId, SlotCaptureDisposition>,
    derived_tempo_bpm_milli: Option<u32>,
    derived_time_sig: Option<TimeSignature>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv_write_u64(&mut hash, new_scene_id.0);
    fnv_write_str(&mut hash, new_scene_name);
    fnv_write_u64(&mut hash, inserted_at_index as u64);
    fnv_write_u64(&mut hash, u64::from(derived_tempo_bpm_milli.unwrap_or(0)));
    if let Some(sig) = derived_time_sig {
        fnv_write_u64(&mut hash, u64::from(sig.numerator));
        fnv_write_u64(&mut hash, u64::from(sig.denominator));
    } else {
        fnv_write_u64(&mut hash, 0);
    }
    for (track_id, disp) in slot_dispositions {
        fnv_write_u64(&mut hash, track_id.0);
        match disp {
            SlotCaptureDisposition::Captured(slot) => {
                fnv_write_u64(&mut hash, 1);
                fnv_write_u64(&mut hash, slot.clip_id.0);
                fnv_write_u64(&mut hash, slot.origin_scene_index as u64);
                fnv_write_u64(&mut hash, slot.captured_playhead_beats_milli);
                fnv_write_u64(&mut hash, u64::from(slot.loop_enabled));
                fnv_write_u64(&mut hash, u64::from(slot.promoted_from_queued));
                fnv_write_u64(&mut hash, u64::from(slot.captured_while_recording));
            }
            SlotCaptureDisposition::EmptyStopped => fnv_write_u64(&mut hash, 2),
            SlotCaptureDisposition::SkippedMuted => fnv_write_u64(&mut hash, 3),
            SlotCaptureDisposition::SkippedExcluded => fnv_write_u64(&mut hash, 4),
            SlotCaptureDisposition::SkippedBypassed => fnv_write_u64(&mut hash, 5),
            SlotCaptureDisposition::SkippedOutOfScope => fnv_write_u64(&mut hash, 6),
        }
    }
    hash
}

pub fn plan_capture_insert_scene(
    state: &SessionSnapshotState,
    policy: &CaptureInsertPolicy,
) -> Result<CaptureInsertPlan, CaptureInsertError> {
    validate_session_state(state)?;

    if state.scenes.len() >= policy.max_scenes {
        return Err(CaptureInsertError::SceneCapacityExceeded {
            current: state.scenes.len(),
            max_scenes: policy.max_scenes,
        });
    }

    let inserted_at_index = resolve_insert_index(state, policy.insert_position)?;
    let new_scene_id = allocate_scene_id(state)?;
    let mut warnings = Vec::new();
    let new_scene_name = resolve_scene_name(state, policy, inserted_at_index, &mut warnings)?;

    let mut slot_dispositions = BTreeMap::new();
    let mut captured_count = 0usize;
    let mut empty_count = 0usize;
    let mut skipped_count = 0usize;
    let mut excluded_hit_count = 0usize;

    for (track_id, track) in &state.tracks {
        if policy.excluded_tracks.contains(track_id) {
            slot_dispositions.insert(*track_id, SlotCaptureDisposition::SkippedExcluded);
            skipped_count = skipped_count.saturating_add(1);
            excluded_hit_count = excluded_hit_count.saturating_add(1);
            continue;
        }
        if track.muted && !policy.include_muted_tracks {
            slot_dispositions.insert(*track_id, SlotCaptureDisposition::SkippedMuted);
            skipped_count = skipped_count.saturating_add(1);
            continue;
        }
        if track.playback_state == TrackPlaybackState::Bypassed && policy.skip_bypassed_tracks {
            slot_dispositions.insert(*track_id, SlotCaptureDisposition::SkippedBypassed);
            skipped_count = skipped_count.saturating_add(1);
            continue;
        }

        let disposition = match track.playback_state {
            TrackPlaybackState::Playing => match &track.active_slot {
                Some(slot) => {
                    captured_count = captured_count.saturating_add(1);
                    SlotCaptureDisposition::Captured(to_captured_slot(state, slot, false, false))
                }
                None => {
                    return Err(CaptureInsertError::MissingActiveSlot {
                        track_id: *track_id,
                    });
                }
            },
            TrackPlaybackState::Recording => {
                if policy.scope == CaptureScope::PlayingAndRecording {
                    match &track.active_slot {
                        Some(slot) => {
                            captured_count = captured_count.saturating_add(1);
                            SlotCaptureDisposition::Captured(to_captured_slot(
                                state, slot, false, true,
                            ))
                        }
                        None => {
                            return Err(CaptureInsertError::MissingActiveSlot {
                                track_id: *track_id,
                            });
                        }
                    }
                } else {
                    skipped_count = skipped_count.saturating_add(1);
                    SlotCaptureDisposition::SkippedOutOfScope
                }
            }
            TrackPlaybackState::Queued => {
                if policy.scope == CaptureScope::PlayingAndQueued {
                    match &track.queued_slot {
                        Some(slot) => {
                            captured_count = captured_count.saturating_add(1);
                            SlotCaptureDisposition::Captured(to_captured_slot(
                                state, slot, true, false,
                            ))
                        }
                        None => {
                            return Err(CaptureInsertError::MissingQueuedSlot {
                                track_id: *track_id,
                            });
                        }
                    }
                } else if let Some(active) = &track.active_slot {
                    captured_count = captured_count.saturating_add(1);
                    SlotCaptureDisposition::Captured(to_captured_slot(state, active, false, false))
                } else {
                    skipped_count = skipped_count.saturating_add(1);
                    SlotCaptureDisposition::SkippedOutOfScope
                }
            }
            TrackPlaybackState::Stopped | TrackPlaybackState::Bypassed => {
                empty_count = empty_count.saturating_add(1);
                SlotCaptureDisposition::EmptyStopped
            }
        };

        slot_dispositions.insert(*track_id, disposition);
    }

    if excluded_hit_count > 0 {
        warnings.push(CaptureWarning::ExcludedTracksOmitted {
            count: excluded_hit_count,
        });
    }

    if captured_count == 0 {
        if !policy.allow_empty_scene {
            return Err(CaptureInsertError::EmptyCaptureDisallowed);
        }
        warnings.push(CaptureWarning::EmptySceneCaptured);
    }

    let captured_refs: Vec<&CapturedClipSlot> = slot_dispositions
        .values()
        .filter_map(|d| match d {
            SlotCaptureDisposition::Captured(slot) => Some(slot),
            _ => None,
        })
        .collect();

    let derived_tempo_bpm_milli = if policy.derive_scene_tempo {
        select_dominant_tempo(&captured_refs, &mut warnings)
    } else {
        None
    };

    let derived_time_sig = if policy.derive_scene_time_sig {
        select_dominant_time_sig(&captured_refs, &mut warnings)
    } else {
        None
    };

    let mut shifted_scene_indices = BTreeMap::new();
    for old_idx in inserted_at_index..state.scenes.len() {
        shifted_scene_indices.insert(old_idx, old_idx.saturating_add(1));
    }

    let digest = canonical_plan_digest(
        new_scene_id,
        &new_scene_name,
        inserted_at_index,
        &slot_dispositions,
        derived_tempo_bpm_milli,
        derived_time_sig,
    );

    Ok(CaptureInsertPlan {
        new_scene_id,
        new_scene_name,
        inserted_at_index,
        shifted_scene_indices,
        slot_dispositions,
        captured_count,
        empty_count,
        skipped_count,
        derived_tempo_bpm_milli,
        derived_time_sig,
        follow_behavior: policy.follow_behavior,
        warnings,
        digest,
    })
}

pub fn apply_capture_insert_scene(
    state: &SessionSnapshotState,
    plan: &CaptureInsertPlan,
) -> Result<CaptureApplyResult, CaptureInsertError> {
    validate_session_state(state)?;

    if plan.inserted_at_index > state.scenes.len() {
        return Err(CaptureInsertError::InvalidInsertIndex {
            index: plan.inserted_at_index,
            scene_count: state.scenes.len(),
        });
    }

    if state.scenes.iter().any(|s| s.scene_id == plan.new_scene_id) {
        return Err(CaptureInsertError::DuplicateSceneId {
            scene_id: plan.new_scene_id,
        });
    }

    let mut previous_active_scene_indices = BTreeMap::new();
    for (track_id, track) in &state.tracks {
        if let Some(active) = &track.active_slot {
            previous_active_scene_indices.insert(*track_id, active.source_scene_index);
        }
    }

    let undo_token = CaptureUndoToken {
        inserted_scene_id: plan.new_scene_id,
        inserted_at_index: plan.inserted_at_index,
        previous_selected_scene_index: state.selected_scene_index,
        previous_next_scene_id: state.next_scene_id,
        previous_active_scene_indices,
    };

    let mut new_slots = BTreeMap::new();
    for (track_id, disp) in &plan.slot_dispositions {
        if let SlotCaptureDisposition::Captured(slot) = disp {
            new_slots.insert(*track_id, slot.clone());
        }
    }

    let new_scene = SceneRow {
        scene_id: plan.new_scene_id,
        name: plan.new_scene_name.clone(),
        tempo_bpm_milli: plan.derived_tempo_bpm_milli,
        time_sig: plan.derived_time_sig,
        slots: new_slots,
    };

    let mut next_state = state.clone();
    next_state.scenes.insert(plan.inserted_at_index, new_scene);
    next_state.selected_scene_index = Some(plan.inserted_at_index);
    next_state.next_scene_id = next_state
        .next_scene_id
        .max(plan.new_scene_id.0.saturating_add(1));

    let mut retriggered_tracks = Vec::new();
    for (track_id, track) in &mut next_state.tracks {
        if let Some(active) = &mut track.active_slot
            && let Some(shifted) = plan.shifted_scene_indices.get(&active.source_scene_index)
        {
            active.source_scene_index = *shifted;
        }
        if let Some(queued) = &mut track.queued_slot
            && let Some(shifted) = plan.shifted_scene_indices.get(&queued.source_scene_index)
        {
            queued.source_scene_index = *shifted;
        }

        if let Some(SlotCaptureDisposition::Captured(captured)) =
            plan.slot_dispositions.get(track_id)
        {
            match plan.follow_behavior {
                SceneFollowBehavior::KeepPlayingSeamlessly => {
                    if let Some(active) = &mut track.active_slot
                        && active.clip_id == captured.clip_id
                    {
                        active.source_scene_index = plan.inserted_at_index;
                    }
                }
                SceneFollowBehavior::RetriggerNewScene => {
                    track.playback_state = TrackPlaybackState::Playing;
                    track.active_slot = Some(ClipSlotSnapshot {
                        clip_id: captured.clip_id,
                        clip_name: captured.clip_name.clone(),
                        source_scene_index: plan.inserted_at_index,
                        kind: captured.kind,
                        length_beats_milli: captured.length_beats_milli,
                        playhead_beats_milli: 0,
                        loop_enabled: captured.loop_enabled,
                        tempo_bpm_milli: captured.tempo_bpm_milli,
                        time_sig: captured.time_sig,
                        gain_db_milli: captured.gain_db_milli,
                        color: captured.color,
                        follow_action: captured.follow_action.clone(),
                    });
                    track.queued_slot = None;
                    retriggered_tracks.push(*track_id);
                }
                SceneFollowBehavior::SelectOnly => {}
            }
        }
    }

    Ok(CaptureApplyResult {
        state: next_state,
        undo_token,
        retriggered_tracks,
    })
}

pub fn rollback_capture_insert(
    state: &SessionSnapshotState,
    undo_token: &CaptureUndoToken,
) -> Result<SessionSnapshotState, CaptureInsertError> {
    let matches_target = state
        .scenes
        .get(undo_token.inserted_at_index)
        .is_some_and(|s| s.scene_id == undo_token.inserted_scene_id);
    if !matches_target {
        return Err(CaptureInsertError::UndoTokenMismatch {
            expected_scene_id: undo_token.inserted_scene_id,
            inserted_at_index: undo_token.inserted_at_index,
        });
    }

    let mut restored = state.clone();
    restored.scenes.remove(undo_token.inserted_at_index);
    restored.selected_scene_index = undo_token.previous_selected_scene_index;
    restored.next_scene_id = undo_token.previous_next_scene_id;

    for (track_id, track) in &mut restored.tracks {
        if let Some(prev_scene_index) = undo_token.previous_active_scene_indices.get(track_id)
            && let Some(active) = &mut track.active_slot
        {
            active.source_scene_index = *prev_scene_index;
        }
    }

    Ok(restored)
}

pub fn diff_scene_snapshots(
    before: &SessionSnapshotState,
    after: &SessionSnapshotState,
) -> SceneCaptureDiff {
    let before_ids: BTreeMap<SceneId, usize> = before
        .scenes
        .iter()
        .enumerate()
        .map(|(i, s)| (s.scene_id, i))
        .collect();
    let after_ids: BTreeMap<SceneId, usize> = after
        .scenes
        .iter()
        .enumerate()
        .map(|(i, s)| (s.scene_id, i))
        .collect();

    let mut added_scene_indices = Vec::new();
    let mut removed_scene_indices = Vec::new();
    let mut shifted_scene_ids = BTreeMap::new();
    let mut captured_track_ids = Vec::new();

    for (scene_id, after_idx) in &after_ids {
        match before_ids.get(scene_id) {
            None => {
                added_scene_indices.push(*after_idx);
                if let Some(scene) = after.scenes.get(*after_idx) {
                    captured_track_ids.extend(scene.slots.keys().copied());
                }
            }
            Some(before_idx) if before_idx != after_idx => {
                shifted_scene_ids.insert(*scene_id, (*before_idx, *after_idx));
            }
            Some(_) => {}
        }
    }
    for (scene_id, before_idx) in &before_ids {
        if !after_ids.contains_key(scene_id) {
            removed_scene_indices.push(*before_idx);
        }
    }

    SceneCaptureDiff {
        added_scene_indices,
        removed_scene_indices,
        shifted_scene_ids,
        captured_track_ids,
        selected_scene_before: before.selected_scene_index,
        selected_scene_after: after.selected_scene_index,
    }
}

pub fn summarize_plan_zh(plan: &CaptureInsertPlan) -> String {
    format!(
        "已在索引 {} 规划场景「{}」（编号 {}）：捕获 {} 轨，空槽 {} 轨，跳过 {} 轨，告警 {} 条",
        plan.inserted_at_index,
        plan.new_scene_name,
        plan.new_scene_id.0,
        plan.captured_count,
        plan.empty_count,
        plan.skipped_count,
        plan.warnings.len()
    )
}

#[cfg(test)]
mod tests;
