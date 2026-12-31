use thiserror::Error;
use unbound_daw_core::timebase::PPQ;

use super::copy::{
    COPY_ERR_BUDGET_EXCEEDED, COPY_ERR_INVALID_SEGMENT, COPY_ERR_OFFSET_RANGE,
    COPY_ERR_UNSUPPORTED_PPQ, COPY_PRESET_LAID_BACK, COPY_PRESET_MPC_57, COPY_PRESET_STRAIGHT,
    COPY_PRESET_SWING_16, COPY_PRESET_TRIPLET,
};

pub const AUTHORITATIVE_PPQ: u64 = PPQ;
pub const MAX_LEGACY_PPQ: u32 = 9600;
pub const MAX_GROOVE_OFFSET_TICKS: i64 = (PPQ / 2) as i64;
pub const COMPILED_MPE_POINTS: usize = 64;
pub const MAIN_ROLL_MAX_DRAW_COMMANDS: usize = 1150;
pub const MPE_LANES_MAX_DRAW_COMMANDS: usize = 950;
pub const MIDI_GROOVE_CHORD_MAX_DRAW_COMMANDS: usize =
    MAIN_ROLL_MAX_DRAW_COMMANDS + MPE_LANES_MAX_DRAW_COMMANDS;
pub const DEFAULT_VIEW_WIDTH: f32 = 1280.0;
pub const DEFAULT_VIEW_HEIGHT: f32 = 760.0;
pub const DEFAULT_PITCH_LOW: u8 = 55;
pub const DEFAULT_PITCH_HIGH: u8 = 79;
pub const DEFAULT_VIEW_START_TICK: u64 = 0;
pub const DEFAULT_VIEW_SPAN_TICKS: u64 = PPQ * 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GrooveChordUiError {
    #[error("{COPY_ERR_UNSUPPORTED_PPQ}: {actual}")]
    UnsupportedLegacyPpq { actual: u32 },
    #[error("{COPY_ERR_OFFSET_RANGE}: {offset_ticks}（上限 ±{limit_ticks}）")]
    OffsetOutOfRange { offset_ticks: i64, limit_ticks: i64 },
    #[error("{COPY_ERR_INVALID_SEGMENT}: {start_tick}..{end_tick}")]
    InvalidChordSegment { start_tick: u64, end_tick: u64 },
    #[error("{COPY_ERR_BUDGET_EXCEEDED}: {actual} > {limit}")]
    BudgetExceeded { actual: usize, limit: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantizeGridKind {
    Quarter,
    QuarterTriplet,
    Eighth,
    EighthTriplet,
    #[default]
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
    SixtyFourthTriplet,
}

impl QuantizeGridKind {
    pub const ALL: [Self; 10] = [
        Self::Quarter,
        Self::QuarterTriplet,
        Self::Eighth,
        Self::EighthTriplet,
        Self::Sixteenth,
        Self::SixteenthTriplet,
        Self::ThirtySecond,
        Self::ThirtySecondTriplet,
        Self::SixtyFourth,
        Self::SixtyFourthTriplet,
    ];

    #[must_use]
    pub const fn step_ticks(self) -> u64 {
        match self {
            Self::Quarter => AUTHORITATIVE_PPQ,
            Self::QuarterTriplet => (AUTHORITATIVE_PPQ * 2) / 3,
            Self::Eighth => AUTHORITATIVE_PPQ / 2,
            Self::EighthTriplet => AUTHORITATIVE_PPQ / 3,
            Self::Sixteenth => AUTHORITATIVE_PPQ / 4,
            Self::SixteenthTriplet => AUTHORITATIVE_PPQ / 6,
            Self::ThirtySecond => AUTHORITATIVE_PPQ / 8,
            Self::ThirtySecondTriplet => AUTHORITATIVE_PPQ / 12,
            Self::SixtyFourth => AUTHORITATIVE_PPQ / 16,
            Self::SixtyFourthTriplet => AUTHORITATIVE_PPQ / 24,
        }
    }

    #[must_use]
    pub const fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
                | Self::SixtyFourthTriplet
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GrooveGridDisplayMode {
    RawOnly,
    GrooveOnly,
    #[default]
    DualOverlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroovePresetKind {
    Straight,
    #[default]
    ClassicSwing16,
    Mpc57,
    LaidBackPocket,
    TripletFeel,
}

impl GroovePresetKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Straight => COPY_PRESET_STRAIGHT,
            Self::ClassicSwing16 => COPY_PRESET_SWING_16,
            Self::Mpc57 => COPY_PRESET_MPC_57,
            Self::LaidBackPocket => COPY_PRESET_LAID_BACK,
            Self::TripletFeel => COPY_PRESET_TRIPLET,
        }
    }

    #[must_use]
    pub const fn default_swing_percent(self) -> f32 {
        match self {
            Self::Straight => 50.0,
            Self::ClassicSwing16 => 58.0,
            Self::Mpc57 => 57.0,
            Self::LaidBackPocket => 54.0,
            Self::TripletFeel => 66.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FollowConstraintMode {
    Off,
    HighlightOnly,
    #[default]
    SnapToScale,
    ChordToneFollow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MpeLaneKind {
    #[default]
    PitchBend,
    Slide,
    Pressure,
}

impl MpeLaneKind {
    pub const ALL: [Self; 3] = [Self::PitchBend, Self::Slide, Self::Pressure];

    #[must_use]
    pub const fn default_value(self) -> f32 {
        match self {
            Self::PitchBend => 0.0,
            Self::Slide => 0.5,
            Self::Pressure => 0.0,
        }
    }

    #[must_use]
    pub const fn value_bounds(self) -> (f32, f32) {
        match self {
            Self::PitchBend => (-48.0, 48.0),
            Self::Slide => (0.0, 1.0),
            Self::Pressure => (0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MpeCurveMode {
    Linear,
    Exponential,
    #[default]
    SCurve,
    Step,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrackSegmentVm {
    pub segment_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub root_pc: u8,
    pub bass_pc: u8,
    pub chord_mask: u16,
    pub scale_mask: u16,
    pub label: String,
}

impl ChordTrackSegmentVm {
    pub fn validate(&self) -> Result<(), GrooveChordUiError> {
        if self.end_tick <= self.start_tick {
            return Err(GrooveChordUiError::InvalidChordSegment {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveNoteVm {
    pub note_id: u64,
    pub pitch: u8,
    pub raw_start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub groove_offset_ticks: i64,
    pub selected: bool,
}

impl GrooveNoteVm {
    #[must_use]
    pub const fn effective_start_tick(&self) -> u64 {
        if self.groove_offset_ticks >= 0 {
            self.raw_start_tick
                .saturating_add(self.groove_offset_ticks.unsigned_abs())
        } else {
            self.raw_start_tick
                .saturating_sub(self.groove_offset_ticks.unsigned_abs())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledMpeLanePreview {
    pub kind: MpeLaneKind,
    pub curve_mode: MpeCurveMode,
    pub samples: [f32; COMPILED_MPE_POINTS],
    pub default_value: f32,
    pub active: bool,
}

impl CompiledMpeLanePreview {
    #[must_use]
    pub fn flat(kind: MpeLaneKind, curve_mode: MpeCurveMode) -> Self {
        let default_value = kind.default_value();
        Self {
            kind,
            curve_mode,
            samples: [default_value; COMPILED_MPE_POINTS],
            default_value,
            active: false,
        }
    }

    #[must_use]
    pub fn sample_normalized(&self, time_norm: f32) -> f32 {
        if !self.active {
            return self.default_value;
        }
        let clamped = if time_norm.is_finite() {
            time_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let max_idx = COMPILED_MPE_POINTS - 1;
        let scaled = clamped * (max_idx as f32);
        let base_idx = (scaled as usize).min(max_idx);
        let next_idx = (base_idx + 1).min(max_idx);
        let frac = scaled - (base_idx as f32);
        let a = self.samples[base_idx];
        let b = self.samples[next_idx];
        a + (b - a) * frac
    }

    #[must_use]
    pub fn normalized_height(&self, raw_value: f32) -> f32 {
        let (min_v, max_v) = self.kind.value_bounds();
        let span = (max_v - min_v).max(f32::EPSILON);
        let safe = if raw_value.is_finite() {
            raw_value
        } else {
            self.default_value
        };
        ((safe - min_v) / span).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveChordViewport {
    pub width: f32,
    pub height: f32,
    pub start_tick: u64,
    pub span_ticks: u64,
    pub pitch_low: u8,
    pub pitch_high: u8,
}

impl Default for GrooveChordViewport {
    fn default() -> Self {
        Self {
            width: DEFAULT_VIEW_WIDTH,
            height: DEFAULT_VIEW_HEIGHT,
            start_tick: DEFAULT_VIEW_START_TICK,
            span_ticks: DEFAULT_VIEW_SPAN_TICKS,
            pitch_low: DEFAULT_PITCH_LOW,
            pitch_high: DEFAULT_PITCH_HIGH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GrooveChordRenderStats {
    pub main_commands: usize,
    pub lane_commands: usize,
    pub total_commands: usize,
    pub clamped: bool,
    pub visible_chords: usize,
    pub visible_notes: usize,
    pub visible_rows: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiGrooveChordViewState {
    pub grid: QuantizeGridKind,
    pub preset: GroovePresetKind,
    pub display_mode: GrooveGridDisplayMode,
    pub follow_mode: FollowConstraintMode,
    pub fold_in_scale: bool,
    pub swing_percent: f32,
    pub strength_percent: f32,
    pub humanize_seed: u64,
    pub playhead_tick: u64,
    pub active_lane: MpeLaneKind,
    pub chord_segments: Vec<ChordTrackSegmentVm>,
    pub notes: Vec<GrooveNoteVm>,
    pub mpe_lanes: [CompiledMpeLanePreview; 3],
}

impl MidiGrooveChordViewState {
    #[must_use]
    pub fn sample_default() -> Self {
        let major_scale: u16 = 0b0000_1010_1011_0101;
        let d_dorian: u16 = 0b0000_1011_0101_0101;
        let g_mixolydian: u16 = 0b0000_1010_1011_0101;
        let chords = vec![
            ChordTrackSegmentVm {
                segment_id: 1,
                start_tick: 0,
                end_tick: AUTHORITATIVE_PPQ * 4,
                root_pc: 0,
                bass_pc: 0,
                chord_mask: (1_u16 << 0) | (1_u16 << 4) | (1_u16 << 7) | (1_u16 << 11),
                scale_mask: major_scale,
                label: String::from("Cmaj7"),
            },
            ChordTrackSegmentVm {
                segment_id: 2,
                start_tick: AUTHORITATIVE_PPQ * 4,
                end_tick: AUTHORITATIVE_PPQ * 8,
                root_pc: 2,
                bass_pc: 2,
                chord_mask: (1_u16 << 2) | (1_u16 << 5) | (1_u16 << 9) | (1_u16 << 0),
                scale_mask: d_dorian,
                label: String::from("Dm7"),
            },
            ChordTrackSegmentVm {
                segment_id: 3,
                start_tick: AUTHORITATIVE_PPQ * 8,
                end_tick: AUTHORITATIVE_PPQ * 12,
                root_pc: 7,
                bass_pc: 7,
                chord_mask: (1_u16 << 7) | (1_u16 << 11) | (1_u16 << 2) | (1_u16 << 5),
                scale_mask: g_mixolydian,
                label: String::from("G7"),
            },
            ChordTrackSegmentVm {
                segment_id: 4,
                start_tick: AUTHORITATIVE_PPQ * 12,
                end_tick: AUTHORITATIVE_PPQ * 16,
                root_pc: 0,
                bass_pc: 0,
                chord_mask: (1_u16 << 0) | (1_u16 << 4) | (1_u16 << 7),
                scale_mask: major_scale,
                label: String::from("C"),
            },
        ];

        let notes = vec![
            GrooveNoteVm {
                note_id: 101,
                pitch: 60,
                raw_start_tick: 0,
                duration_ticks: AUTHORITATIVE_PPQ,
                velocity: 104,
                groove_offset_ticks: 0,
                selected: true,
            },
            GrooveNoteVm {
                note_id: 102,
                pitch: 64,
                raw_start_tick: AUTHORITATIVE_PPQ / 2,
                duration_ticks: AUTHORITATIVE_PPQ / 2,
                velocity: 92,
                groove_offset_ticks: 28,
                selected: false,
            },
            GrooveNoteVm {
                note_id: 103,
                pitch: 67,
                raw_start_tick: AUTHORITATIVE_PPQ,
                duration_ticks: AUTHORITATIVE_PPQ,
                velocity: 98,
                groove_offset_ticks: -12,
                selected: false,
            },
            GrooveNoteVm {
                note_id: 104,
                pitch: 62,
                raw_start_tick: AUTHORITATIVE_PPQ * 4,
                duration_ticks: AUTHORITATIVE_PPQ * 2,
                velocity: 100,
                groove_offset_ticks: 16,
                selected: false,
            },
            GrooveNoteVm {
                note_id: 105,
                pitch: 65,
                raw_start_tick: AUTHORITATIVE_PPQ * 6,
                duration_ticks: AUTHORITATIVE_PPQ,
                velocity: 88,
                groove_offset_ticks: 24,
                selected: false,
            },
            GrooveNoteVm {
                note_id: 106,
                pitch: 67,
                raw_start_tick: AUTHORITATIVE_PPQ * 8,
                duration_ticks: AUTHORITATIVE_PPQ * 2,
                velocity: 108,
                groove_offset_ticks: 0,
                selected: false,
            },
            GrooveNoteVm {
                note_id: 107,
                pitch: 71,
                raw_start_tick: AUTHORITATIVE_PPQ * 10,
                duration_ticks: AUTHORITATIVE_PPQ,
                velocity: 94,
                groove_offset_ticks: 18,
                selected: false,
            },
            GrooveNoteVm {
                note_id: 108,
                pitch: 72,
                raw_start_tick: AUTHORITATIVE_PPQ * 12,
                duration_ticks: AUTHORITATIVE_PPQ * 3,
                velocity: 112,
                groove_offset_ticks: 0,
                selected: false,
            },
        ];

        let mut pitch_samples = [0.0_f32; COMPILED_MPE_POINTS];
        let mut slide_samples = [0.5_f32; COMPILED_MPE_POINTS];
        let mut pressure_samples = [0.0_f32; COMPILED_MPE_POINTS];
        let denom = (COMPILED_MPE_POINTS - 1) as f32;
        for idx in 0..COMPILED_MPE_POINTS {
            let t = (idx as f32) / denom;
            pitch_samples[idx] = (t * std::f32::consts::TAU).sin() * 6.0;
            slide_samples[idx] = (0.2 + 0.6 * t).clamp(0.0, 1.0);
            pressure_samples[idx] = (t * std::f32::consts::PI).sin().clamp(0.0, 1.0);
        }

        Self {
            grid: QuantizeGridKind::Sixteenth,
            preset: GroovePresetKind::ClassicSwing16,
            display_mode: GrooveGridDisplayMode::DualOverlay,
            follow_mode: FollowConstraintMode::SnapToScale,
            fold_in_scale: false,
            swing_percent: 58.0,
            strength_percent: 85.0,
            humanize_seed: 0x51A7_9C3E_1234_5678,
            playhead_tick: AUTHORITATIVE_PPQ * 5,
            active_lane: MpeLaneKind::PitchBend,
            chord_segments: chords,
            notes,
            mpe_lanes: [
                CompiledMpeLanePreview {
                    kind: MpeLaneKind::PitchBend,
                    curve_mode: MpeCurveMode::SCurve,
                    samples: pitch_samples,
                    default_value: 0.0,
                    active: true,
                },
                CompiledMpeLanePreview {
                    kind: MpeLaneKind::Slide,
                    curve_mode: MpeCurveMode::Linear,
                    samples: slide_samples,
                    default_value: 0.5,
                    active: true,
                },
                CompiledMpeLanePreview {
                    kind: MpeLaneKind::Pressure,
                    curve_mode: MpeCurveMode::Exponential,
                    samples: pressure_samples,
                    default_value: 0.0,
                    active: true,
                },
            ],
        }
    }

    #[must_use]
    pub fn active_chord_at(&self, tick: u64) -> Option<&ChordTrackSegmentVm> {
        lookup_active_segment(&self.chord_segments, tick)
    }
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, GrooveChordUiError> {
    if source_ppq == 0 || source_ppq > MAX_LEGACY_PPQ {
        return Err(GrooveChordUiError::UnsupportedLegacyPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(AUTHORITATIVE_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| GrooveChordUiError::OffsetOutOfRange {
        offset_ticks: raw_tick,
        limit_ticks: MAX_GROOVE_OFFSET_TICKS,
    })
}

#[must_use]
pub fn lookup_active_segment(
    segments: &[ChordTrackSegmentVm],
    tick: u64,
) -> Option<&ChordTrackSegmentVm> {
    let idx = segments.partition_point(|seg| seg.end_tick <= tick);
    segments
        .get(idx)
        .filter(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

#[must_use]
pub fn pitch_class_allowed(
    segment: &ChordTrackSegmentVm,
    midi_note: u8,
    mode: FollowConstraintMode,
) -> bool {
    let pc = midi_note % 12;
    let bit = 1_u16 << pc;
    match mode {
        FollowConstraintMode::Off | FollowConstraintMode::HighlightOnly => true,
        FollowConstraintMode::SnapToScale => (segment.scale_mask & bit) != 0,
        FollowConstraintMode::ChordToneFollow => (segment.chord_mask & bit) != 0,
    }
}

#[must_use]
pub fn deterministic_splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[must_use]
pub fn groove_offset_for_step(
    seed: u64,
    step_index: u64,
    swing_percent: f32,
    strength_percent: f32,
    grid: QuantizeGridKind,
) -> i64 {
    let step = grid.step_ticks() as f64;
    let swing = f64::from(swing_percent.clamp(0.0, 100.0)) - 50.0;
    let strength = f64::from(strength_percent.clamp(0.0, 100.0)) / 100.0;
    let base_swing = if step_index % 2 == 1 {
        step * (swing / 100.0) * strength
    } else {
        0.0
    };
    let hash = deterministic_splitmix64(seed ^ step_index.wrapping_mul(0xD1B5_4A32_D192_ED03));
    let jitter = ((hash % 9) as i64 - 4) * 2;
    let raw = (base_swing.round() as i64).saturating_add(jitter);
    raw.clamp(-MAX_GROOVE_OFFSET_TICKS, MAX_GROOVE_OFFSET_TICKS)
}
