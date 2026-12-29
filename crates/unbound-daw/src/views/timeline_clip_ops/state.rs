use std::collections::BTreeSet;

use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::id::{AudioClipId, ClipId, TrackId};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::timeline::TIMELINE_RULER_HEIGHT_PX;
use crate::views::timeline_clip_ops::context_menu::ContextMenuState;
use crate::views::timeline_clip_ops::copy::{
    format_fade_capsule, format_gain_capsule, format_loop_capsule,
};
use crate::views::viewmodel::TimelineViewState;

pub const CLIP_VERTICAL_INSET_PX: f32 = 4.0;
pub const EXTRA_FIELD_LOOP_ENABLED: &str = "loop_enabled";
pub const EXTRA_FIELD_LOOP_SOURCE_TICKS: &str = "loop_source_ticks";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipSelectionKey {
    Midi {
        track_id: TrackId,
        clip_id: ClipId,
    },
    Audio {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
}

impl ClipSelectionKey {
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

    pub const fn stable_id(self) -> u64 {
        match self {
            Self::Midi { clip_id, .. } => clip_id.get(),
            Self::Audio { clip_id, .. } => clip_id.get() | (1_u64 << 63),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipSelectionSet {
    items: BTreeSet<ClipSelectionKey>,
    primary: Option<ClipSelectionKey>,
}

impl ClipSelectionSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: ClipSelectionKey) -> bool {
        let inserted = self.items.insert(key);
        self.primary = Some(key);
        inserted
    }

    pub fn remove(&mut self, key: &ClipSelectionKey) -> bool {
        let removed = self.items.remove(key);
        if self.primary.as_ref() == Some(key) {
            self.primary = self.items.iter().next_back().copied();
        }
        removed
    }

    pub fn toggle(&mut self, key: ClipSelectionKey) -> bool {
        if self.items.contains(&key) {
            self.remove(&key);
            false
        } else {
            self.insert(key);
            true
        }
    }

    pub fn replace_single(&mut self, key: ClipSelectionKey) {
        self.items.clear();
        self.items.insert(key);
        self.primary = Some(key);
    }

    pub fn replace_all(&mut self, keys: BTreeSet<ClipSelectionKey>) {
        self.primary = self
            .primary
            .filter(|p| keys.contains(p))
            .or_else(|| keys.iter().next_back().copied());
        self.items = keys;
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.primary = None;
    }

    pub fn contains(&self, key: &ClipSelectionKey) -> bool {
        self.items.contains(key)
    }

    pub fn primary(&self) -> Option<ClipSelectionKey> {
        self.primary
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ClipSelectionKey> {
        self.items.iter()
    }

    pub fn snapshot(&self) -> BTreeSet<ClipSelectionKey> {
        self.items.clone()
    }

    pub fn midi_clips(&self) -> Vec<(TrackId, ClipId)> {
        self.items
            .iter()
            .filter_map(|k| match *k {
                ClipSelectionKey::Midi { track_id, clip_id } => Some((track_id, clip_id)),
                ClipSelectionKey::Audio { .. } => None,
            })
            .collect()
    }

    pub fn audio_clips(&self) -> Vec<(TrackId, AudioClipId)> {
        self.items
            .iter()
            .filter_map(|k| match *k {
                ClipSelectionKey::Audio { track_id, clip_id } => Some((track_id, clip_id)),
                ClipSelectionKey::Midi { .. } => None,
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipBoundsEntry {
    pub key: ClipSelectionKey,
    pub track_index: usize,
    pub rect: Rect,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub source_phrase_ticks: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub fade_curve: AudioFadeCurve,
    pub gain_db: f64,
    pub muted: bool,
    pub loop_enabled: bool,
    pub color_index: u8,
    pub name: String,
}

pub fn collect_clip_bounds(
    project: &Project,
    view_state: &TimelineViewState,
) -> Vec<ClipBoundsEntry> {
    let mut entries = Vec::new();
    let clip_h = (view_state.track_height_px - CLIP_VERTICAL_INSET_PX * 2.0).max(16.0);

    for (track_index, track) in project.tracks.values().enumerate() {
        let lane_y = TIMELINE_RULER_HEIGHT_PX
            + (track_index as f32 * view_state.track_height_px - view_state.scroll_y_px);
        let clip_y = lane_y + CLIP_VERTICAL_INSET_PX;

        for clip in track.clips.values() {
            let start_tick = clip.start.get();
            let duration_ticks = clip.duration.get();
            let x0 = view_state.tick_to_x(start_tick);
            let x1 = view_state.tick_to_x(start_tick.saturating_add(duration_ticks));
            let width = (x1 - x0).max(6.0);
            let loop_enabled = clip
                .extra_fields
                .get(EXTRA_FIELD_LOOP_ENABLED)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let source_phrase_ticks = clip
                .extra_fields
                .get(EXTRA_FIELD_LOOP_SOURCE_TICKS)
                .and_then(serde_json::Value::as_u64)
                .filter(|v| *v > 0)
                .unwrap_or(duration_ticks.max(1));

            entries.push(ClipBoundsEntry {
                key: ClipSelectionKey::Midi {
                    track_id: track.id,
                    clip_id: clip.id,
                },
                track_index,
                rect: Rect::new(x0, clip_y, width, clip_h),
                start_tick,
                duration_ticks,
                source_phrase_ticks,
                fade_in_ticks: 0,
                fade_out_ticks: 0,
                fade_curve: AudioFadeCurve::Linear,
                gain_db: 0.0,
                muted: false,
                loop_enabled,
                color_index: track.color_index,
                name: clip.name.as_str().to_string(),
            });
        }

        for clip in track.audio_clips.values() {
            let start_tick = clip.start.get();
            let duration_ticks = clip.duration.get();
            let x0 = view_state.tick_to_x(start_tick);
            let x1 = view_state.tick_to_x(start_tick.saturating_add(duration_ticks));
            let width = (x1 - x0).max(6.0);
            let loop_enabled = clip
                .extra_fields
                .get(EXTRA_FIELD_LOOP_ENABLED)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let source_phrase_ticks = clip
                .extra_fields
                .get(EXTRA_FIELD_LOOP_SOURCE_TICKS)
                .and_then(serde_json::Value::as_u64)
                .filter(|v| *v > 0)
                .unwrap_or(duration_ticks.max(1));

            entries.push(ClipBoundsEntry {
                key: ClipSelectionKey::Audio {
                    track_id: track.id,
                    clip_id: clip.id,
                },
                track_index,
                rect: Rect::new(x0, clip_y, width, clip_h),
                start_tick,
                duration_ticks,
                source_phrase_ticks,
                fade_in_ticks: clip.fade_in_ticks,
                fade_out_ticks: clip.fade_out_ticks,
                fade_curve: clip.fade_curve,
                gain_db: clip.gain_db.get(),
                muted: clip.muted,
                loop_enabled,
                color_index: track.color_index,
                name: clip.name.as_str().to_string(),
            });
        }
    }

    entries
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarqueeSelectionMode {
    Replace,
    Add,
    Toggle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarqueeDragState {
    pub anchor: Vec2,
    pub current: Vec2,
    pub mode: MarqueeSelectionMode,
    pub baseline: BTreeSet<ClipSelectionKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClipHandleKind {
    FadeIn,
    FadeOut,
    GainLine,
    LoopExtend,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActiveHandleDrag {
    FadeIn {
        target: ClipSelectionKey,
        origin_ticks: u64,
        preview_ticks: u64,
        other_fade_ticks: u64,
        clip_duration_ticks: u64,
        curve: AudioFadeCurve,
    },
    FadeOut {
        target: ClipSelectionKey,
        origin_ticks: u64,
        preview_ticks: u64,
        other_fade_ticks: u64,
        clip_duration_ticks: u64,
        curve: AudioFadeCurve,
    },
    GainLine {
        target: ClipSelectionKey,
        anchor_y: f32,
        origin_gain_db: f64,
        preview_gain_db: f64,
    },
    LoopExtend {
        target: ClipSelectionKey,
        origin_duration_ticks: u64,
        source_phrase_ticks: u64,
        preview_duration_ticks: u64,
        repetitions: u32,
    },
}

impl ActiveHandleDrag {
    pub const fn target(&self) -> ClipSelectionKey {
        match *self {
            Self::FadeIn { target, .. }
            | Self::FadeOut { target, .. }
            | Self::GainLine { target, .. }
            | Self::LoopExtend { target, .. } => target,
        }
    }

    pub const fn kind(&self) -> ClipHandleKind {
        match self {
            Self::FadeIn { .. } => ClipHandleKind::FadeIn,
            Self::FadeOut { .. } => ClipHandleKind::FadeOut,
            Self::GainLine { .. } => ClipHandleKind::GainLine,
            Self::LoopExtend { .. } => ClipHandleKind::LoopExtend,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRenameRequest {
    pub target: ClipSelectionKey,
    pub current_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipColorRequest {
    pub target: ClipSelectionKey,
    pub current_color_index: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineClipOpsState {
    pub selection: ClipSelectionSet,
    pub marquee: Option<MarqueeDragState>,
    pub active_handle: Option<ActiveHandleDrag>,
    pub hovered_handle: Option<(ClipSelectionKey, ClipHandleKind)>,
    pub context_menu: Option<ContextMenuState>,
    pub pending_rename: Option<ClipRenameRequest>,
    pub pending_color: Option<ClipColorRequest>,
    pub theme: ThemeKind,
    pub scale_factor: f32,
    pub last_gain_click_ms: Option<(ClipSelectionKey, u64)>,
    pub status_capsule: Option<String>,
}

impl Default for TimelineClipOpsState {
    fn default() -> Self {
        Self {
            selection: ClipSelectionSet::new(),
            marquee: None,
            active_handle: None,
            hovered_handle: None,
            context_menu: None,
            pending_rename: None,
            pending_color: None,
            theme: ThemeKind::Dark,
            scale_factor: 1.0,
            last_gain_click_ms: None,
            status_capsule: None,
        }
    }
}

impl TimelineClipOpsState {
    pub fn with_theme(theme: ThemeKind, scale_factor: f32) -> Self {
        Self {
            theme,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            ..Self::default()
        }
    }

    pub fn selection_count(&self) -> usize {
        self.selection.len()
    }

    pub fn is_selected(&self, key: &ClipSelectionKey) -> bool {
        self.selection.contains(key)
    }

    pub fn has_active_interaction(&self) -> bool {
        self.marquee.is_some()
            || self.active_handle.is_some()
            || self.context_menu.as_ref().is_some_and(|m| m.open)
    }

    pub fn live_readout_capsule(&self, bpm_milli: u32) -> Option<String> {
        if let Some(drag) = &self.active_handle {
            return Some(match *drag {
                ActiveHandleDrag::FadeIn { preview_ticks, .. } => {
                    format_fade_capsule(true, preview_ticks, bpm_milli)
                }
                ActiveHandleDrag::FadeOut { preview_ticks, .. } => {
                    format_fade_capsule(false, preview_ticks, bpm_milli)
                }
                ActiveHandleDrag::GainLine {
                    preview_gain_db, ..
                } => format_gain_capsule(preview_gain_db),
                ActiveHandleDrag::LoopExtend {
                    preview_duration_ticks,
                    repetitions,
                    ..
                } => format_loop_capsule(repetitions, preview_duration_ticks),
            });
        }
        self.status_capsule.clone()
    }
}
