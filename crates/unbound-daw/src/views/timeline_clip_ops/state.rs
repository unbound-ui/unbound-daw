use std::collections::BTreeSet;

use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::id::{AudioClipId, ClipId, TrackId};
use unbound_ui::math::{Rect, Vec2};

use crate::views::timeline_clip_ops::context_menu::{ContextMenuActionId, ContextMenuItem};
use crate::views::timeline_clip_ops::copy::COPY_STATUS_IDLE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipRef {
    Midi {
        track_id: TrackId,
        clip_id: ClipId,
    },
    Audio {
        track_id: TrackId,
        audio_clip_id: AudioClipId,
    },
}

impl ClipRef {
    pub const fn track_id(self) -> TrackId {
        match self {
            Self::Midi { track_id, .. } | Self::Audio { track_id, .. } => track_id,
        }
    }

    pub const fn is_audio(self) -> bool {
        matches!(self, Self::Audio { .. })
    }

    pub const fn is_midi(self) -> bool {
        matches!(self, Self::Midi { .. })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipSelectionSet {
    clips: BTreeSet<ClipRef>,
    primary: Option<ClipRef>,
}

impl ClipSelectionSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    pub fn len(&self) -> usize {
        self.clips.len()
    }

    pub fn contains(&self, clip: ClipRef) -> bool {
        self.clips.contains(&clip)
    }

    pub fn primary(&self) -> Option<ClipRef> {
        self.primary
    }

    pub fn iter(&self) -> impl Iterator<Item = ClipRef> + '_ {
        self.clips.iter().copied()
    }

    pub fn clips(&self) -> &BTreeSet<ClipRef> {
        &self.clips
    }

    pub fn clear(&mut self) {
        self.clips.clear();
        self.primary = None;
    }

    pub fn select_single(&mut self, clip: ClipRef) {
        self.clips.clear();
        self.clips.insert(clip);
        self.primary = Some(clip);
    }

    pub fn insert(&mut self, clip: ClipRef) {
        self.clips.insert(clip);
        self.primary = Some(clip);
    }

    pub fn toggle(&mut self, clip: ClipRef) {
        if !self.clips.remove(&clip) {
            self.clips.insert(clip);
            self.primary = Some(clip);
        } else if self.primary == Some(clip) {
            self.primary = self.clips.iter().next().copied();
        }
    }

    pub fn replace_all(&mut self, clips: BTreeSet<ClipRef>) {
        self.primary = clips.iter().next().copied();
        self.clips = clips;
    }

    pub fn audio_count(&self) -> usize {
        self.clips.iter().filter(|c| c.is_audio()).count()
    }

    pub fn midi_count(&self) -> usize {
        self.clips.iter().filter(|c| c.is_midi()).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarqueeSelectionMode {
    Replace,
    AdditiveShift,
    ToggleShift,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveMarqueeRect {
    pub anchor: Vec2,
    pub current: Vec2,
    pub mode: MarqueeSelectionMode,
    pub base_selection: BTreeSet<ClipRef>,
    pub hit_clips: BTreeSet<ClipRef>,
}

impl ActiveMarqueeRect {
    pub fn normalized_rect(&self) -> Rect {
        let x0 = self.anchor.x.min(self.current.x);
        let y0 = self.anchor.y.min(self.current.y);
        let x1 = self.anchor.x.max(self.current.x);
        let y1 = self.anchor.y.max(self.current.y);
        Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClipHandleKind {
    FadeIn,
    FadeOut,
    GainLine,
    LoopExtend,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipHandleHit {
    pub clip: ClipRef,
    pub kind: ClipHandleKind,
    pub anchor: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveHandleDrag {
    pub clip: ClipRef,
    pub kind: ClipHandleKind,
    pub origin_pointer: Vec2,
    pub current_pointer: Vec2,
    pub clip_start_tick: u64,
    pub clip_duration_ticks: u64,
    pub origin_fade_in_ticks: u64,
    pub origin_fade_out_ticks: u64,
    pub preview_fade_in_ticks: u64,
    pub preview_fade_out_ticks: u64,
    pub fade_curve: AudioFadeCurve,
    pub origin_gain_db: f64,
    pub preview_gain_db: f64,
    pub loop_source_ticks: u64,
    pub preview_loop_total_ticks: u64,
    pub preview_loop_repeats: usize,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextMenuState {
    pub open: bool,
    pub anchor: Vec2,
    pub popup_rect: Rect,
    pub target_clips: Vec<ClipRef>,
    pub items: Vec<ContextMenuItem>,
    pub focused_index: Option<usize>,
}

impl Default for ContextMenuState {
    fn default() -> Self {
        Self {
            open: false,
            anchor: Vec2::ZERO,
            popup_rect: Rect::ZERO,
            target_clips: Vec::new(),
            items: Vec::new(),
            focused_index: None,
        }
    }
}

impl ContextMenuState {
    pub fn close(&mut self) {
        self.open = false;
        self.focused_index = None;
        self.items.clear();
        self.target_clips.clear();
    }

    pub fn focused_item(&self) -> Option<&ContextMenuItem> {
        self.focused_index.and_then(|idx| self.items.get(idx))
    }

    pub fn focused_action(&self) -> Option<ContextMenuActionId> {
        self.focused_item()
            .filter(|item| item.enabled)
            .map(|item| item.id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipBatchCommit {
    BatchMoveClips {
        clips: Vec<ClipRef>,
        delta_ticks: i64,
        track_delta: i32,
    },
    BatchDeleteClips {
        clips: Vec<ClipRef>,
    },
    BatchDuplicateClips {
        clips: Vec<ClipRef>,
    },
    BatchSetMuted {
        clips: Vec<ClipRef>,
        muted: bool,
    },
    SplitAtPlayhead {
        clips: Vec<ClipRef>,
        playhead_tick: u64,
    },
    SetAudioClipFades {
        track_id: TrackId,
        audio_clip_id: AudioClipId,
        fade_in_ticks: u64,
        fade_out_ticks: u64,
    },
    SetAudioFadeCurve {
        clips: Vec<ClipRef>,
        curve: AudioFadeCurve,
    },
    SetAudioClipGainDb {
        clips: Vec<ClipRef>,
        gain_db: f64,
    },
    ConvertAudioToMidiDrums {
        clips: Vec<ClipRef>,
    },
    ConvertAudioToMidiMelody {
        clips: Vec<ClipRef>,
    },
    ConvertAudioToMidiHarmony {
        clips: Vec<ClipRef>,
    },
    AnalyzeAudioClipHarmony {
        clips: Vec<ClipRef>,
    },
    SetClipLoopDuration {
        clip: ClipRef,
        source_duration_ticks: u64,
        total_duration_ticks: u64,
        repeats: usize,
    },
    RequestRecolorClips {
        clips: Vec<ClipRef>,
    },
    RequestRenameClip {
        clip: ClipRef,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineClipOpsState {
    pub selection: ClipSelectionSet,
    pub marquee: Option<ActiveMarqueeRect>,
    pub active_handle: Option<ActiveHandleDrag>,
    pub hovered_handle: Option<ClipHandleHit>,
    pub context_menu: ContextMenuState,
    pub bpm_milli: u32,
    pub status_message: String,
    pub last_commit: Option<ClipBatchCommit>,
}

impl Default for TimelineClipOpsState {
    fn default() -> Self {
        Self {
            selection: ClipSelectionSet::default(),
            marquee: None,
            active_handle: None,
            hovered_handle: None,
            context_menu: ContextMenuState::default(),
            bpm_milli: 120_000,
            status_message: COPY_STATUS_IDLE.to_string(),
            last_commit: None,
        }
    }
}

impl TimelineClipOpsState {
    pub fn new(bpm_milli: u32) -> Self {
        Self {
            bpm_milli: bpm_milli.max(1_000),
            ..Self::default()
        }
    }

    pub fn is_dragging(&self) -> bool {
        self.marquee.is_some() || self.active_handle.is_some()
    }

    pub fn cancel_active_interactions(&mut self) {
        self.marquee = None;
        self.active_handle = None;
        self.context_menu.close();
        self.status_message = COPY_STATUS_IDLE.to_string();
    }
}
