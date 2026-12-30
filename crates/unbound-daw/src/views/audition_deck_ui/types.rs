use unbound_ui::math::{Rect, Vec2};

use crate::views::audition_deck_ui::copy::{
    COPY_QUANTIZE_HALF_BEAT, COPY_QUANTIZE_IMMEDIATE, COPY_QUANTIZE_ONE_BAR,
    COPY_QUANTIZE_ONE_BEAT, COPY_SEND_SAMPLER, COPY_SEND_TRACK,
};

pub type Rect2d = Rect;

pub const AUDITION_DECK_MAX_FRAME_PRIMITIVES: usize = 1000;
pub const LIBRARY_BROWSER_MAX_FRAME_PRIMITIVES: usize = 1350;
pub const LIBRARY_COMBINED_MAX_FRAME_PRIMITIVES: usize = 2350;
pub const DAW_FRAME_PRIMITIVE_CEILING: usize = 2400;

pub const MIN_LOOP_SLICE_SPAN_NORM: f32 = 0.04;
pub const MIN_AUDITION_VOLUME_DB: f32 = -60.0;
pub const MAX_AUDITION_VOLUME_DB: f32 = 6.0;
pub const DEFAULT_AUDITION_VOLUME_DB: f32 = -3.0;
pub const DEFAULT_TARGET_LUFS: f32 = -14.0;
pub const MAX_WAVEFORM_BAR_BINS: usize = 140;
pub const MAX_BEAT_GRID_LINES: usize = 64;
pub const MAX_TRANSIENT_MARKERS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AuditionQuantizeMode {
    Immediate,
    HalfBeat,
    #[default]
    OneBeat,
    OneBar,
}

impl AuditionQuantizeMode {
    pub const ALL: [Self; 4] = [Self::Immediate, Self::HalfBeat, Self::OneBeat, Self::OneBar];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Immediate => COPY_QUANTIZE_IMMEDIATE,
            Self::HalfBeat => COPY_QUANTIZE_HALF_BEAT,
            Self::OneBeat => COPY_QUANTIZE_ONE_BEAT,
            Self::OneBar => COPY_QUANTIZE_ONE_BAR,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Immediate => Self::HalfBeat,
            Self::HalfBeat => Self::OneBeat,
            Self::OneBeat => Self::OneBar,
            Self::OneBar => Self::Immediate,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopHandleKind {
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopSliceRange {
    pub start_norm: f32,
    pub end_norm: f32,
}

impl Default for LoopSliceRange {
    fn default() -> Self {
        Self {
            start_norm: 0.0,
            end_norm: 1.0,
        }
    }
}

impl LoopSliceRange {
    #[must_use]
    pub fn new(start_norm: f32, end_norm: f32) -> Self {
        let mut s = sanitize_unit(start_norm);
        let mut e = sanitize_unit(end_norm);
        if s > e {
            core::mem::swap(&mut s, &mut e);
        }
        if e - s < MIN_LOOP_SLICE_SPAN_NORM {
            if s + MIN_LOOP_SLICE_SPAN_NORM <= 1.0 {
                e = s + MIN_LOOP_SLICE_SPAN_NORM;
            } else {
                e = 1.0;
                s = (1.0 - MIN_LOOP_SLICE_SPAN_NORM).max(0.0);
            }
        }
        Self {
            start_norm: s,
            end_norm: e,
        }
    }

    #[must_use]
    pub fn span(self) -> f32 {
        (self.end_norm - self.start_norm).max(0.0)
    }

    #[must_use]
    pub fn contains(self, norm: f32) -> bool {
        let x = sanitize_unit(norm);
        x >= self.start_norm && x <= self.end_norm
    }

    #[must_use]
    pub fn with_handle_moved(self, handle: LoopHandleKind, target_norm: f32) -> Self {
        let target = sanitize_unit(target_norm);
        match handle {
            LoopHandleKind::Start => {
                let max_start = (self.end_norm - MIN_LOOP_SLICE_SPAN_NORM).max(0.0);
                Self {
                    start_norm: target.clamp(0.0, max_start),
                    end_norm: self.end_norm,
                }
            }
            LoopHandleKind::End => {
                let min_end = (self.start_norm + MIN_LOOP_SLICE_SPAN_NORM).min(1.0);
                Self {
                    start_norm: self.start_norm,
                    end_norm: target.clamp(min_end, 1.0),
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AuditionSendTarget {
    #[default]
    AudioTrack,
    Sampler,
}

impl AuditionSendTarget {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AudioTrack => COPY_SEND_TRACK,
            Self::Sampler => COPY_SEND_SAMPLER,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuditionDeckAction {
    TogglePlay,
    Stop,
    ToggleAutoAudition,
    ToggleLoop,
    ToggleSyncBpm,
    ToggleSyncKey,
    ToggleLoudnessMatch,
    SetVolumeDb(f32),
    AdjustVolumeDb(f32),
    SetQuantizeMode(AuditionQuantizeMode),
    CycleQuantizeMode,
    SeekPlayhead(f32),
    BeginLoopHandleDrag(LoopHandleKind),
    UpdateLoopHandleDrag(f32),
    EndLoopHandleDrag,
    ResetLoopRange,
    SelectTransient(usize),
    SendToAudioTrack,
    SendToSampler,
    BeginDragToTrack(Option<String>),
    EndDragToTrack,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuditionDeckViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub canvas_size: Vec2,
}

impl AuditionDeckViewportMetrics {
    #[must_use]
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1280.0
        };
        let h = if height.is_finite() {
            height.max(220.0)
        } else {
            800.0
        };
        let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let compact = w < 1120.0;
        let canvas_w = (w - 32.0).max(580.0);
        let canvas_h = (h - 156.0).clamp(180.0, 420.0);
        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale,
            compact,
            canvas_size: Vec2::new(canvas_w, canvas_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuditionDeckHitRegions {
    pub waveform_rect: Rect,
    pub start_handle_rect: Rect,
    pub end_handle_rect: Rect,
    pub volume_track_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AuditionWaveformHit {
    LoopHandle(LoopHandleKind),
    Transient(usize),
    WaveformSeek(f32),
    VolumeFader(f32),
    None,
}

#[must_use]
pub fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub fn sanitize_volume_db(db: f32) -> f32 {
    if db.is_finite() {
        db.clamp(MIN_AUDITION_VOLUME_DB, MAX_AUDITION_VOLUME_DB)
    } else {
        DEFAULT_AUDITION_VOLUME_DB
    }
}
