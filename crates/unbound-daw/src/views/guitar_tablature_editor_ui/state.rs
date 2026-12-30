use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use unbound_ui::math::Rect;

use crate::views::guitar_tablature_editor_ui::copy::{
    COPY_PICK_ALTERNATE, COPY_PICK_DOWNSTROKE, COPY_PICK_FINGERSTYLE, COPY_PICK_UPSTROKE,
    COPY_STATUS_EXPORTED, COPY_STATUS_IMPORTED, COPY_STATUS_OPTIMIZED, COPY_STATUS_READY,
    COPY_STYLE_BALANCED, COPY_STYLE_BASS_GROOVE, COPY_STYLE_HIGH_FRET_LEAD,
    COPY_STYLE_OPEN_POSITION, COPY_STYLE_SHRED_ECONOMY, COPY_TECH_BEND, COPY_TECH_HAMMER_ON,
    COPY_TECH_HARMONIC, COPY_TECH_LET_RING, COPY_TECH_PALM_MUTE, COPY_TECH_PULL_OFF,
    COPY_TECH_SLIDE, COPY_TECH_TAP, COPY_TECH_VIBRATO,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_GUITAR_TABLATURE_PRIMITIVES: usize = 1050;
pub const MAX_GUITAR_FRETBOARD_BUDGET_REF: usize = 1300;
pub const MAX_COMBINED_GUITAR_STUDIO_PRIMITIVES: usize = 2350;
pub const MIN_TAB_STRINGS: u8 = 4;
pub const MAX_TAB_STRINGS: u8 = 8;
pub const MAX_TAB_FRET: u8 = 24;
pub const TICKS_PER_MEASURE_4_4: u64 = 1920;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FretPosition {
    pub string_index: u8,
    pub fret: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HarmonicKind {
    Natural,
    Artificial,
    Pinch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SlideKind {
    LegatoUp,
    LegatoDown,
    ShiftUp,
    ShiftDown,
    IntoFromBelow,
    OutDownward,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BendPoint {
    pub normalized_time: f32,
    pub semitone_offset: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GuitarTechnique {
    HammerOn,
    PullOff,
    Slide(SlideKind),
    Bend {
        points: Vec<BendPoint>,
        pre_bend: bool,
    },
    Vibrato {
        depth_cents: f32,
        rate_hz: f32,
    },
    PalmMute {
        depth: f32,
    },
    Harmonic {
        kind: HarmonicKind,
        touch_fret: u8,
    },
    Tap,
    LetRing,
}

impl GuitarTechnique {
    #[must_use]
    pub const fn kind(&self) -> GuitarTechniqueKind {
        match self {
            Self::HammerOn => GuitarTechniqueKind::HammerOn,
            Self::PullOff => GuitarTechniqueKind::PullOff,
            Self::Slide(_) => GuitarTechniqueKind::Slide,
            Self::Bend { .. } => GuitarTechniqueKind::Bend,
            Self::Vibrato { .. } => GuitarTechniqueKind::Vibrato,
            Self::PalmMute { .. } => GuitarTechniqueKind::PalmMute,
            Self::Harmonic { .. } => GuitarTechniqueKind::Harmonic,
            Self::Tap => GuitarTechniqueKind::Tap,
            Self::LetRing => GuitarTechniqueKind::LetRing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GuitarTechniqueKind {
    HammerOn,
    PullOff,
    Slide,
    Bend,
    Vibrato,
    PalmMute,
    Harmonic,
    Tap,
    LetRing,
}

impl GuitarTechniqueKind {
    pub const ALL: [Self; 9] = [
        Self::HammerOn,
        Self::PullOff,
        Self::Slide,
        Self::Bend,
        Self::Vibrato,
        Self::PalmMute,
        Self::Harmonic,
        Self::Tap,
        Self::LetRing,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::HammerOn => COPY_TECH_HAMMER_ON,
            Self::PullOff => COPY_TECH_PULL_OFF,
            Self::Slide => COPY_TECH_SLIDE,
            Self::Bend => COPY_TECH_BEND,
            Self::Vibrato => COPY_TECH_VIBRATO,
            Self::PalmMute => COPY_TECH_PALM_MUTE,
            Self::Harmonic => COPY_TECH_HARMONIC,
            Self::Tap => COPY_TECH_TAP,
            Self::LetRing => COPY_TECH_LET_RING,
        }
    }

    #[must_use]
    pub fn default_technique(self, articulation: &ArticulationModulatorParams) -> GuitarTechnique {
        match self {
            Self::HammerOn => GuitarTechnique::HammerOn,
            Self::PullOff => GuitarTechnique::PullOff,
            Self::Slide => GuitarTechnique::Slide(SlideKind::LegatoUp),
            Self::Bend => GuitarTechnique::Bend {
                points: vec![
                    BendPoint {
                        normalized_time: 0.0,
                        semitone_offset: 0.0,
                    },
                    BendPoint {
                        normalized_time: 0.55,
                        semitone_offset: articulation.bend_semitones.clamp(0.5, 2.5),
                    },
                    BendPoint {
                        normalized_time: 1.0,
                        semitone_offset: articulation.bend_semitones.clamp(0.5, 2.5),
                    },
                ],
                pre_bend: false,
            },
            Self::Vibrato => GuitarTechnique::Vibrato {
                depth_cents: articulation.vibrato_depth_cents.clamp(5.0, 80.0),
                rate_hz: articulation.vibrato_rate_hz.clamp(2.0, 10.0),
            },
            Self::PalmMute => GuitarTechnique::PalmMute {
                depth: articulation.palm_mute_depth.clamp(0.0, 1.0),
            },
            Self::Harmonic => GuitarTechnique::Harmonic {
                kind: HarmonicKind::Natural,
                touch_fret: 12,
            },
            Self::Tap => GuitarTechnique::Tap,
            Self::LetRing => GuitarTechnique::LetRing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PickDirection {
    Downstroke,
    Upstroke,
    Alternate,
    Fingerstyle,
}

impl PickDirection {
    pub const ALL: [Self; 4] = [
        Self::Downstroke,
        Self::Upstroke,
        Self::Alternate,
        Self::Fingerstyle,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Downstroke => COPY_PICK_DOWNSTROKE,
            Self::Upstroke => COPY_PICK_UPSTROKE,
            Self::Alternate => COPY_PICK_ALTERNATE,
            Self::Fingerstyle => COPY_PICK_FINGERSTYLE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FingeringStylePreset {
    Balanced,
    OpenPosition,
    HighFretLead,
    ShredEconomy,
    BassGroove,
}

impl FingeringStylePreset {
    pub const ALL: [Self; 5] = [
        Self::Balanced,
        Self::OpenPosition,
        Self::HighFretLead,
        Self::ShredEconomy,
        Self::BassGroove,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Balanced => COPY_STYLE_BALANCED,
            Self::OpenPosition => COPY_STYLE_OPEN_POSITION,
            Self::HighFretLead => COPY_STYLE_HIGH_FRET_LEAD,
            Self::ShredEconomy => COPY_STYLE_SHRED_ECONOMY,
            Self::BassGroove => COPY_STYLE_BASS_GROOVE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrumHumanizeParams {
    pub strum_spread_ms: f32,
    pub acceleration_curve: f32,
    pub timing_jitter_ms: f32,
    pub velocity_jitter: f32,
    pub pick_angle_brightness: f32,
    pub pick_direction: PickDirection,
}

impl Default for StrumHumanizeParams {
    fn default() -> Self {
        Self {
            strum_spread_ms: 28.0,
            acceleration_curve: 1.25,
            timing_jitter_ms: 3.5,
            velocity_jitter: 0.12,
            pick_angle_brightness: 0.65,
            pick_direction: PickDirection::Downstroke,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ArticulationModulatorParams {
    pub sympathetic_resonance_mix: f32,
    pub sympathetic_decay_seconds: f32,
    pub palm_mute_depth: f32,
    pub bend_semitones: f32,
    pub vibrato_depth_cents: f32,
    pub vibrato_rate_hz: f32,
    pub slide_glide_ms: f32,
}

impl Default for ArticulationModulatorParams {
    fn default() -> Self {
        Self {
            sympathetic_resonance_mix: 0.34,
            sympathetic_decay_seconds: 1.8,
            palm_mute_depth: 0.45,
            bend_semitones: 2.0,
            vibrato_depth_cents: 24.0,
            vibrato_rate_hz: 5.5,
            slide_glide_ms: 48.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabNoteDuration {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
}

impl TabNoteDuration {
    #[must_use]
    pub const fn beam_count(self) -> u8 {
        match self {
            Self::Whole | Self::Half | Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabStrumStroke {
    Down,
    Up,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabNoteItem {
    pub note_id: u64,
    pub measure_index: u16,
    pub beat_slot: u8,
    pub tick: u64,
    pub pos: FretPosition,
    pub duration: TabNoteDuration,
    pub dotted: bool,
    pub triplet_group: Option<u8>,
    pub techniques: Vec<GuitarTechnique>,
    pub strum: Option<TabStrumStroke>,
    pub connect_to_next_on_string: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MiniChordDiagram {
    pub measure_index: u16,
    pub symbol: String,
    pub base_fret: u8,
    pub frets: Vec<Option<u8>>,
    pub barre_fret: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabMeasureView {
    pub index: u16,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub tempo_bpm: u16,
    pub has_palm_mute_span: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuitarTablatureEditorState {
    pub scroll_x: f32,
    pub zoom_scale: f32,
    pub follow_playhead: bool,
    pub playhead_tick: u64,
    pub selected_note_ids: BTreeSet<u64>,
    pub active_strum_params: StrumHumanizeParams,
    pub active_articulation_params: ArticulationModulatorParams,
    pub fingering_style: FingeringStylePreset,
    pub theme: DawThemeId,
    pub string_count: u8,
    pub string_labels: Vec<String>,
    pub capo_fret: u8,
    pub measures: Vec<TabMeasureView>,
    pub notes: Vec<TabNoteItem>,
    pub chord_diagrams: Vec<MiniChordDiagram>,
    pub active_techniques: BTreeSet<GuitarTechniqueKind>,
    pub status_message: String,
}

impl GuitarTablatureEditorState {
    #[must_use]
    pub fn studio_demo(theme: DawThemeId) -> Self {
        let mut selected = BTreeSet::new();
        selected.insert(104);
        selected.insert(105);

        let mut active_techniques = BTreeSet::new();
        active_techniques.insert(GuitarTechniqueKind::HammerOn);
        active_techniques.insert(GuitarTechniqueKind::Bend);
        active_techniques.insert(GuitarTechniqueKind::PalmMute);

        let measures = vec![
            TabMeasureView {
                index: 0,
                time_sig_num: 4,
                time_sig_den: 4,
                tempo_bpm: 120,
                has_palm_mute_span: true,
            },
            TabMeasureView {
                index: 1,
                time_sig_num: 4,
                time_sig_den: 4,
                tempo_bpm: 120,
                has_palm_mute_span: false,
            },
            TabMeasureView {
                index: 2,
                time_sig_num: 4,
                time_sig_den: 4,
                tempo_bpm: 120,
                has_palm_mute_span: false,
            },
            TabMeasureView {
                index: 3,
                time_sig_num: 4,
                time_sig_den: 4,
                tempo_bpm: 120,
                has_palm_mute_span: true,
            },
            TabMeasureView {
                index: 4,
                time_sig_num: 4,
                time_sig_den: 4,
                tempo_bpm: 120,
                has_palm_mute_span: false,
            },
        ];

        let chord_diagrams = vec![
            MiniChordDiagram {
                measure_index: 0,
                symbol: "Em7".to_string(),
                base_fret: 1,
                frets: vec![Some(0), Some(2), Some(2), Some(0), Some(3), Some(0)],
                barre_fret: None,
            },
            MiniChordDiagram {
                measure_index: 1,
                symbol: "Cadd9".to_string(),
                base_fret: 1,
                frets: vec![None, Some(3), Some(2), Some(0), Some(3), Some(3)],
                barre_fret: None,
            },
            MiniChordDiagram {
                measure_index: 2,
                symbol: "G".to_string(),
                base_fret: 1,
                frets: vec![Some(3), Some(2), Some(0), Some(0), Some(3), Some(3)],
                barre_fret: None,
            },
            MiniChordDiagram {
                measure_index: 3,
                symbol: "D/F#".to_string(),
                base_fret: 1,
                frets: vec![Some(2), Some(0), Some(0), Some(2), Some(3), Some(2)],
                barre_fret: None,
            },
        ];

        let notes = vec![
            TabNoteItem {
                note_id: 101,
                measure_index: 0,
                beat_slot: 0,
                tick: 0,
                pos: FretPosition {
                    string_index: 5,
                    fret: 0,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::PalmMute { depth: 0.55 }],
                strum: Some(TabStrumStroke::Down),
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 102,
                measure_index: 0,
                beat_slot: 0,
                tick: 0,
                pos: FretPosition {
                    string_index: 4,
                    fret: 2,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::PalmMute { depth: 0.55 }],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 103,
                measure_index: 0,
                beat_slot: 2,
                tick: 240,
                pos: FretPosition {
                    string_index: 3,
                    fret: 2,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::HammerOn],
                strum: None,
                connect_to_next_on_string: true,
            },
            TabNoteItem {
                note_id: 104,
                measure_index: 0,
                beat_slot: 4,
                tick: 480,
                pos: FretPosition {
                    string_index: 3,
                    fret: 4,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::LetRing],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 105,
                measure_index: 0,
                beat_slot: 6,
                tick: 720,
                pos: FretPosition {
                    string_index: 2,
                    fret: 5,
                },
                duration: TabNoteDuration::Eighth,
                dotted: true,
                triplet_group: None,
                techniques: vec![GuitarTechnique::Slide(SlideKind::LegatoUp)],
                strum: Some(TabStrumStroke::Up),
                connect_to_next_on_string: true,
            },
            TabNoteItem {
                note_id: 106,
                measure_index: 0,
                beat_slot: 8,
                tick: 960,
                pos: FretPosition {
                    string_index: 2,
                    fret: 7,
                },
                duration: TabNoteDuration::Quarter,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::Vibrato {
                    depth_cents: 26.0,
                    rate_hz: 5.5,
                }],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 107,
                measure_index: 1,
                beat_slot: 0,
                tick: 1920,
                pos: FretPosition {
                    string_index: 4,
                    fret: 3,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::LetRing],
                strum: Some(TabStrumStroke::Down),
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 108,
                measure_index: 1,
                beat_slot: 0,
                tick: 1920,
                pos: FretPosition {
                    string_index: 1,
                    fret: 3,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 109,
                measure_index: 1,
                beat_slot: 3,
                tick: 2280,
                pos: FretPosition {
                    string_index: 2,
                    fret: 7,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::Bend {
                    points: vec![
                        BendPoint {
                            normalized_time: 0.0,
                            semitone_offset: 0.0,
                        },
                        BendPoint {
                            normalized_time: 0.6,
                            semitone_offset: 2.0,
                        },
                        BendPoint {
                            normalized_time: 1.0,
                            semitone_offset: 2.0,
                        },
                    ],
                    pre_bend: false,
                }],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 110,
                measure_index: 1,
                beat_slot: 6,
                tick: 2640,
                pos: FretPosition {
                    string_index: 1,
                    fret: 8,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: Some(1),
                techniques: vec![GuitarTechnique::PullOff],
                strum: None,
                connect_to_next_on_string: true,
            },
            TabNoteItem {
                note_id: 111,
                measure_index: 1,
                beat_slot: 8,
                tick: 2880,
                pos: FretPosition {
                    string_index: 1,
                    fret: 7,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: Some(1),
                techniques: vec![],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 112,
                measure_index: 1,
                beat_slot: 10,
                tick: 3120,
                pos: FretPosition {
                    string_index: 2,
                    fret: 9,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: Some(1),
                techniques: vec![GuitarTechnique::Vibrato {
                    depth_cents: 22.0,
                    rate_hz: 5.0,
                }],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 113,
                measure_index: 2,
                beat_slot: 0,
                tick: 3840,
                pos: FretPosition {
                    string_index: 5,
                    fret: 3,
                },
                duration: TabNoteDuration::Quarter,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::LetRing],
                strum: Some(TabStrumStroke::Down),
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 114,
                measure_index: 2,
                beat_slot: 0,
                tick: 3840,
                pos: FretPosition {
                    string_index: 0,
                    fret: 3,
                },
                duration: TabNoteDuration::Quarter,
                dotted: false,
                triplet_group: None,
                techniques: vec![],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 115,
                measure_index: 2,
                beat_slot: 4,
                tick: 4320,
                pos: FretPosition {
                    string_index: 0,
                    fret: 12,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::Harmonic {
                    kind: HarmonicKind::Natural,
                    touch_fret: 12,
                }],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 116,
                measure_index: 2,
                beat_slot: 7,
                tick: 4680,
                pos: FretPosition {
                    string_index: 1,
                    fret: 15,
                },
                duration: TabNoteDuration::Sixteenth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::Tap],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 117,
                measure_index: 2,
                beat_slot: 9,
                tick: 4920,
                pos: FretPosition {
                    string_index: 1,
                    fret: 12,
                },
                duration: TabNoteDuration::Sixteenth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::PullOff],
                strum: Some(TabStrumStroke::Up),
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 118,
                measure_index: 3,
                beat_slot: 0,
                tick: 5760,
                pos: FretPosition {
                    string_index: 5,
                    fret: 2,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::PalmMute { depth: 0.65 }],
                strum: Some(TabStrumStroke::Down),
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 119,
                measure_index: 3,
                beat_slot: 3,
                tick: 6120,
                pos: FretPosition {
                    string_index: 2,
                    fret: 2,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::HammerOn],
                strum: None,
                connect_to_next_on_string: true,
            },
            TabNoteItem {
                note_id: 120,
                measure_index: 3,
                beat_slot: 6,
                tick: 6480,
                pos: FretPosition {
                    string_index: 2,
                    fret: 4,
                },
                duration: TabNoteDuration::Eighth,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::Bend {
                    points: vec![
                        BendPoint {
                            normalized_time: 0.0,
                            semitone_offset: 0.0,
                        },
                        BendPoint {
                            normalized_time: 0.5,
                            semitone_offset: 1.0,
                        },
                    ],
                    pre_bend: false,
                }],
                strum: None,
                connect_to_next_on_string: false,
            },
            TabNoteItem {
                note_id: 121,
                measure_index: 3,
                beat_slot: 9,
                tick: 6840,
                pos: FretPosition {
                    string_index: 1,
                    fret: 3,
                },
                duration: TabNoteDuration::Quarter,
                dotted: false,
                triplet_group: None,
                techniques: vec![GuitarTechnique::LetRing],
                strum: Some(TabStrumStroke::Up),
                connect_to_next_on_string: false,
            },
        ];

        Self {
            scroll_x: 0.0,
            zoom_scale: 1.0,
            follow_playhead: true,
            playhead_tick: 2280,
            selected_note_ids: selected,
            active_strum_params: StrumHumanizeParams::default(),
            active_articulation_params: ArticulationModulatorParams::default(),
            fingering_style: FingeringStylePreset::Balanced,
            theme,
            string_count: 6,
            string_labels: vec![
                "e".to_string(),
                "B".to_string(),
                "G".to_string(),
                "D".to_string(),
                "A".to_string(),
                "E".to_string(),
            ],
            capo_fret: 0,
            measures,
            notes,
            chord_diagrams,
            active_techniques,
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub fn dense_eight_string_stress_demo(theme: DawThemeId) -> Self {
        let mut state = Self::studio_demo(theme);
        state.string_count = 8;
        state.capo_fret = 2;
        state.string_labels = vec![
            "e".to_string(),
            "B".to_string(),
            "G".to_string(),
            "D".to_string(),
            "A".to_string(),
            "E".to_string(),
            "B".to_string(),
            "F#".to_string(),
        ];
        state.notes.clear();
        let mut next_id = 1u64;
        for m in 0..6u16 {
            for beat in 0..12u8 {
                let s = beat % 8;
                let fret = ((m as u8) * 3 + beat) % 22;
                let tech = match beat % 6 {
                    0 => vec![GuitarTechnique::HammerOn],
                    1 => vec![GuitarTechnique::Slide(SlideKind::LegatoUp)],
                    2 => vec![GuitarTechnique::Bend {
                        points: vec![
                            BendPoint {
                                normalized_time: 0.0,
                                semitone_offset: 0.0,
                            },
                            BendPoint {
                                normalized_time: 0.6,
                                semitone_offset: 2.0,
                            },
                        ],
                        pre_bend: false,
                    }],
                    3 => vec![GuitarTechnique::Vibrato {
                        depth_cents: 25.0,
                        rate_hz: 5.5,
                    }],
                    4 => vec![GuitarTechnique::PalmMute { depth: 0.7 }],
                    _ => vec![GuitarTechnique::Harmonic {
                        kind: HarmonicKind::Natural,
                        touch_fret: 12,
                    }],
                };
                state.notes.push(TabNoteItem {
                    note_id: next_id,
                    measure_index: m,
                    beat_slot: beat,
                    tick: u64::from(m) * TICKS_PER_MEASURE_4_4 + u64::from(beat) * 160,
                    pos: FretPosition {
                        string_index: s,
                        fret,
                    },
                    duration: if beat % 2 == 0 {
                        TabNoteDuration::Sixteenth
                    } else {
                        TabNoteDuration::Eighth
                    },
                    dotted: beat % 5 == 0,
                    triplet_group: None,
                    techniques: tech,
                    strum: if beat == 0 {
                        Some(TabStrumStroke::Down)
                    } else {
                        None
                    },
                    connect_to_next_on_string: beat % 4 == 0,
                });
                next_id += 1;
            }
        }
        state.selected_note_ids.clear();
        state.selected_note_ids.insert(1);
        state.selected_note_ids.insert(5);
        state
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GuitarTablatureUiAction {
    SelectNote {
        note_id: u64,
        additive: bool,
    },
    SetNoteFret {
        note_id: u64,
        pos: FretPosition,
    },
    ApplyTechnique {
        note_id: u64,
        technique: GuitarTechnique,
    },
    ToggleTechniqueKind(GuitarTechniqueKind),
    UpdateStrumParams(StrumHumanizeParams),
    UpdateArticulationParams(ArticulationModulatorParams),
    RequestAutoOptimizeFingering(FingeringStylePreset),
    RequestExportAsciiTab,
    RequestImportTab,
    SetFollowPlayhead(bool),
    SetScrollX(f32),
    SetZoomScale(f32),
}

pub fn apply_guitar_tablature_action(
    state: &mut GuitarTablatureEditorState,
    action: &GuitarTablatureUiAction,
) {
    match action {
        GuitarTablatureUiAction::SelectNote { note_id, additive } => {
            if !additive {
                state.selected_note_ids.clear();
            }
            if state.selected_note_ids.contains(note_id) && *additive {
                state.selected_note_ids.remove(note_id);
            } else {
                state.selected_note_ids.insert(*note_id);
            }
            if let Some(note) = state.notes.iter().find(|n| n.note_id == *note_id) {
                state.active_techniques.clear();
                for tech in &note.techniques {
                    state.active_techniques.insert(tech.kind());
                }
            }
        }
        GuitarTablatureUiAction::SetNoteFret { note_id, pos } => {
            let max_string = state.string_count.saturating_sub(1);
            let clamped = FretPosition {
                string_index: pos.string_index.min(max_string),
                fret: pos.fret.min(MAX_TAB_FRET),
            };
            if let Some(note) = state.notes.iter_mut().find(|n| n.note_id == *note_id) {
                note.pos = clamped;
            }
        }
        GuitarTablatureUiAction::ApplyTechnique { note_id, technique } => {
            let kind = technique.kind();
            if let Some(note) = state.notes.iter_mut().find(|n| n.note_id == *note_id) {
                note.techniques.retain(|t| t.kind() != kind);
                note.techniques.push(technique.clone());
            }
            state.active_techniques.insert(kind);
        }
        GuitarTablatureUiAction::ToggleTechniqueKind(kind) => {
            let turning_on = !state.active_techniques.contains(kind);
            if turning_on {
                state.active_techniques.insert(*kind);
                let tech = kind.default_technique(&state.active_articulation_params);
                for note in &mut state.notes {
                    if state.selected_note_ids.contains(&note.note_id) {
                        note.techniques.retain(|t| t.kind() != *kind);
                        note.techniques.push(tech.clone());
                    }
                }
            } else {
                state.active_techniques.remove(kind);
                for note in &mut state.notes {
                    if state.selected_note_ids.contains(&note.note_id) {
                        note.techniques.retain(|t| t.kind() != *kind);
                    }
                }
            }
        }
        GuitarTablatureUiAction::UpdateStrumParams(params) => {
            state.active_strum_params = StrumHumanizeParams {
                strum_spread_ms: sanitize_f32(params.strum_spread_ms, 0.0, 120.0, 28.0),
                acceleration_curve: sanitize_f32(params.acceleration_curve, 0.4, 2.5, 1.25),
                timing_jitter_ms: sanitize_f32(params.timing_jitter_ms, 0.0, 25.0, 3.5),
                velocity_jitter: sanitize_f32(params.velocity_jitter, 0.0, 0.5, 0.12),
                pick_angle_brightness: sanitize_f32(params.pick_angle_brightness, 0.0, 1.0, 0.65),
                pick_direction: params.pick_direction,
            };
        }
        GuitarTablatureUiAction::UpdateArticulationParams(params) => {
            state.active_articulation_params = ArticulationModulatorParams {
                sympathetic_resonance_mix: sanitize_f32(
                    params.sympathetic_resonance_mix,
                    0.0,
                    1.0,
                    0.34,
                ),
                sympathetic_decay_seconds: sanitize_f32(
                    params.sympathetic_decay_seconds,
                    0.2,
                    6.0,
                    1.8,
                ),
                palm_mute_depth: sanitize_f32(params.palm_mute_depth, 0.0, 1.0, 0.45),
                bend_semitones: sanitize_f32(params.bend_semitones, 0.0, 3.0, 2.0),
                vibrato_depth_cents: sanitize_f32(params.vibrato_depth_cents, 0.0, 80.0, 24.0),
                vibrato_rate_hz: sanitize_f32(params.vibrato_rate_hz, 1.0, 10.0, 5.5),
                slide_glide_ms: sanitize_f32(params.slide_glide_ms, 10.0, 200.0, 48.0),
            };
        }
        GuitarTablatureUiAction::RequestAutoOptimizeFingering(style) => {
            state.fingering_style = *style;
            state.status_message = COPY_STATUS_OPTIMIZED.to_string();
        }
        GuitarTablatureUiAction::RequestExportAsciiTab => {
            state.status_message = COPY_STATUS_EXPORTED.to_string();
        }
        GuitarTablatureUiAction::RequestImportTab => {
            state.status_message = COPY_STATUS_IMPORTED.to_string();
        }
        GuitarTablatureUiAction::SetFollowPlayhead(follow) => {
            state.follow_playhead = *follow;
        }
        GuitarTablatureUiAction::SetScrollX(scroll) => {
            state.scroll_x = sanitize_f32(*scroll, 0.0, 4000.0, 0.0);
        }
        GuitarTablatureUiAction::SetZoomScale(zoom) => {
            state.zoom_scale = sanitize_f32(*zoom, 0.5, 2.5, 1.0);
        }
    }
}

#[must_use]
fn sanitize_f32(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GuitarTablatureRenderStats {
    pub header_primitives: usize,
    pub chord_strip_primitives: usize,
    pub staff_primitives: usize,
    pub inspector_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct GuitarTablatureLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub btn_follow_rect: Rect,
    pub btn_auto_optimize_rect: Rect,
    pub btn_export_rect: Rect,
    pub btn_import_rect: Rect,
    pub left_panel_rect: Rect,
    pub chord_strip_rect: Rect,
    pub staff_card_rect: Rect,
    pub staff_grid_rect: Rect,
    pub footer_rect: Rect,
    pub inspector_rect: Rect,
    pub technique_rects: [Rect; 9],
    pub pick_direction_rects: [Rect; 4],
    pub fingering_style_rects: [Rect; 5],
    pub slider_rects: [Rect; 6],
    pub summary_card_rect: Rect,
    pub measure_width_px: f32,
}

impl GuitarTablatureLayoutMetrics {
    #[must_use]
    pub fn compute(root_rect: Rect, zoom_scale: f32) -> Self {
        let pad = 12.0;
        let gap = 12.0;
        let header_h = 48.0;
        let footer_h = 34.0;

        let header_rect = Rect::new(
            root_rect.origin.x,
            root_rect.origin.y,
            root_rect.size.x,
            header_h,
        );

        let btn_h = 28.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let btn_gap = 8.0;
        let import_w = 96.0;
        let export_w = 120.0;
        let optimize_w = 108.0;
        let follow_w = 120.0;

        let mut cursor_x = header_rect.origin.x + header_rect.size.x - pad;
        cursor_x -= import_w;
        let btn_import_rect = Rect::new(cursor_x, btn_y, import_w, btn_h);
        cursor_x -= btn_gap + export_w;
        let btn_export_rect = Rect::new(cursor_x, btn_y, export_w, btn_h);
        cursor_x -= btn_gap + optimize_w;
        let btn_auto_optimize_rect = Rect::new(cursor_x, btn_y, optimize_w, btn_h);
        cursor_x -= btn_gap + follow_w;
        let btn_follow_rect = Rect::new(cursor_x, btn_y, follow_w, btn_h);

        let body_y = header_rect.origin.y + header_h + pad;
        let body_h = (root_rect.size.y - header_h - pad * 2.0).max(260.0);
        let inspector_w = (root_rect.size.x * 0.29).clamp(296.0, 376.0);
        let left_w = (root_rect.size.x - pad * 2.0 - gap - inspector_w).max(320.0);

        let left_panel_rect = Rect::new(root_rect.origin.x + pad, body_y, left_w, body_h);
        let inspector_rect = Rect::new(
            left_panel_rect.origin.x + left_w + gap,
            body_y,
            inspector_w,
            body_h,
        );

        let chord_strip_h = 112.0;
        let chord_strip_rect = Rect::new(
            left_panel_rect.origin.x,
            left_panel_rect.origin.y,
            left_panel_rect.size.x,
            chord_strip_h,
        );

        let staff_y = chord_strip_rect.origin.y + chord_strip_h + gap;
        let staff_h = (left_panel_rect.size.y - chord_strip_h - footer_h - gap * 2.0).max(160.0);
        let staff_card_rect = Rect::new(
            left_panel_rect.origin.x,
            staff_y,
            left_panel_rect.size.x,
            staff_h,
        );

        let clef_gutter = 54.0;
        let staff_grid_rect = Rect::new(
            staff_card_rect.origin.x + clef_gutter,
            staff_card_rect.origin.y + 62.0,
            (staff_card_rect.size.x - clef_gutter - 16.0).max(200.0),
            (staff_card_rect.size.y - 134.0).max(96.0),
        );

        let footer_rect = Rect::new(
            left_panel_rect.origin.x,
            staff_card_rect.origin.y + staff_card_rect.size.y + gap,
            left_panel_rect.size.x,
            footer_h,
        );

        let ins_pad = 12.0;
        let ins_inner_x = inspector_rect.origin.x + ins_pad;
        let ins_inner_w = (inspector_rect.size.x - ins_pad * 2.0).max(180.0);
        let mut ins_y = inspector_rect.origin.y + 38.0;

        ins_y += 20.0;
        let tech_cols = 3usize;
        let tech_gap = 6.0;
        let tech_w = (ins_inner_w - tech_gap * 2.0) / 3.0;
        let tech_h = 28.0;
        let mut technique_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 9];
        for (idx, slot) in technique_rects.iter_mut().enumerate() {
            let row = idx / tech_cols;
            let col = idx % tech_cols;
            *slot = Rect::new(
                ins_inner_x + (col as f32) * (tech_w + tech_gap),
                ins_y + (row as f32) * (tech_h + tech_gap),
                tech_w,
                tech_h,
            );
        }
        ins_y += 3.0 * tech_h + 2.0 * tech_gap + 14.0;

        ins_y += 20.0;
        let pick_gap = 6.0;
        let pick_w = (ins_inner_w - pick_gap * 3.0) / 4.0;
        let pick_h = 26.0;
        let mut pick_direction_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 4];
        for (idx, slot) in pick_direction_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                ins_inner_x + (idx as f32) * (pick_w + pick_gap),
                ins_y,
                pick_w,
                pick_h,
            );
        }
        ins_y += pick_h + 14.0;

        ins_y += 20.0;
        let style_gap = 6.0;
        let style_h = 24.0;
        let style_w_top = (ins_inner_w - style_gap * 2.0) / 3.0;
        let style_w_bot = (ins_inner_w - style_gap) / 2.0;
        let fingering_style_rects = [
            Rect::new(ins_inner_x, ins_y, style_w_top, style_h),
            Rect::new(
                ins_inner_x + style_w_top + style_gap,
                ins_y,
                style_w_top,
                style_h,
            ),
            Rect::new(
                ins_inner_x + (style_w_top + style_gap) * 2.0,
                ins_y,
                style_w_top,
                style_h,
            ),
            Rect::new(
                ins_inner_x,
                ins_y + style_h + style_gap,
                style_w_bot,
                style_h,
            ),
            Rect::new(
                ins_inner_x + style_w_bot + style_gap,
                ins_y + style_h + style_gap,
                style_w_bot,
                style_h,
            ),
        ];
        ins_y += style_h * 2.0 + style_gap + 14.0;

        ins_y += 20.0;
        let remaining_for_sliders =
            (inspector_rect.origin.y + inspector_rect.size.y - ins_y - 76.0).max(168.0);
        let slider_row_h = (remaining_for_sliders / 6.0).clamp(28.0, 42.0);
        let mut slider_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
        for (idx, slot) in slider_rects.iter_mut().enumerate() {
            let row_y = ins_y + (idx as f32) * slider_row_h;
            *slot = Rect::new(ins_inner_x, row_y + 16.0, ins_inner_w, 10.0);
        }
        ins_y += 6.0 * slider_row_h + 8.0;

        let summary_h =
            (inspector_rect.origin.y + inspector_rect.size.y - ins_y - ins_pad).clamp(48.0, 74.0);
        let summary_card_rect = Rect::new(ins_inner_x, ins_y, ins_inner_w, summary_h);

        let zoom = if zoom_scale.is_finite() {
            zoom_scale.clamp(0.5, 2.5)
        } else {
            1.0
        };
        let measure_width_px = ((staff_grid_rect.size.x / 4.0) * zoom).max(140.0);

        Self {
            root_rect,
            header_rect,
            btn_follow_rect,
            btn_auto_optimize_rect,
            btn_export_rect,
            btn_import_rect,
            left_panel_rect,
            chord_strip_rect,
            staff_card_rect,
            staff_grid_rect,
            footer_rect,
            inspector_rect,
            technique_rects,
            pick_direction_rects,
            fingering_style_rects,
            slider_rects,
            summary_card_rect,
            measure_width_px,
        }
    }

    #[must_use]
    pub fn string_y(&self, string_index: u8, string_count: u8) -> f32 {
        let count = string_count.clamp(MIN_TAB_STRINGS, MAX_TAB_STRINGS);
        let idx = string_index.min(count.saturating_sub(1));
        let span = self.staff_grid_rect.size.y;
        let step = span / f32::from(count.saturating_sub(1).max(1));
        self.staff_grid_rect.origin.y + f32::from(idx) * step
    }

    #[must_use]
    pub fn tick_to_x(&self, tick: u64, scroll_x: f32) -> f32 {
        let measures_f = (tick as f32) / (TICKS_PER_MEASURE_4_4 as f32);
        self.staff_grid_rect.origin.x + 22.0 + measures_f * self.measure_width_px - scroll_x
    }
}
