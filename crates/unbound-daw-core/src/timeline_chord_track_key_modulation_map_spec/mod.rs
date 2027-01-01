use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
}

impl ScaleMode {
    pub fn intervals(self) -> [u8; 7] {
        match self {
            Self::Major => [0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => [0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => [0, 2, 3, 5, 7, 9, 11],
            Self::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => [0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => [0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => [0, 1, 3, 5, 6, 8, 10],
        }
    }

    pub fn relative_major_offset(self) -> u8 {
        match self {
            Self::Major => 0,
            Self::Dorian => 10,
            Self::Phrygian => 8,
            Self::Lydian => 7,
            Self::Mixolydian => 5,
            Self::NaturalMinor | Self::HarmonicMinor | Self::MelodicMinor => 3,
            Self::Locrian => 1,
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Major => 1,
            Self::NaturalMinor => 2,
            Self::HarmonicMinor => 3,
            Self::MelodicMinor => 4,
            Self::Dorian => 5,
            Self::Phrygian => 6,
            Self::Lydian => 7,
            Self::Mixolydian => 8,
            Self::Locrian => 9,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里吉亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
        }
    }

    pub fn all_modes() -> [ScaleMode; 9] {
        [
            Self::Major,
            Self::NaturalMinor,
            Self::HarmonicMinor,
            Self::MelodicMinor,
            Self::Dorian,
            Self::Phrygian,
            Self::Lydian,
            Self::Mixolydian,
            Self::Locrian,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalPreference {
    Auto,
    Sharp,
    Flat,
}

impl AccidentalPreference {
    pub fn code_id(self) -> u8 {
        match self {
            Self::Auto => 0,
            Self::Sharp => 1,
            Self::Flat => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineGridConfig {
    pub ticks_per_beat: u32,
    pub beats_per_bar: u16,
    pub timeline_end_tick: u64,
}

impl TimelineGridConfig {
    pub fn new(
        ticks_per_beat: u32,
        beats_per_bar: u16,
        timeline_end_tick: u64,
    ) -> Result<Self, ChordTrackError> {
        if ticks_per_beat == 0 {
            return Err(ChordTrackError::InvalidGridConfig(String::from(
                "每拍刻度数必须大于零",
            )));
        }
        if beats_per_bar == 0 {
            return Err(ChordTrackError::InvalidGridConfig(String::from(
                "每小节拍数必须大于零",
            )));
        }
        if timeline_end_tick == 0 {
            return Err(ChordTrackError::InvalidGridConfig(String::from(
                "时间轴总长度必须大于零",
            )));
        }
        Ok(Self {
            ticks_per_beat,
            beats_per_bar,
            timeline_end_tick,
        })
    }

    pub fn ticks_per_bar(self) -> u64 {
        u64::from(self.ticks_per_beat).saturating_mul(u64::from(self.beats_per_bar))
    }

    pub fn bar_beat_to_tick(
        self,
        bar: u32,
        beat: u16,
        sub_tick: u32,
    ) -> Result<u64, ChordTrackError> {
        if bar == 0 {
            return Err(ChordTrackError::InvalidMusicalPosition(String::from(
                "小节编号必须从 1 开始",
            )));
        }
        if beat == 0 || beat > self.beats_per_bar {
            return Err(ChordTrackError::InvalidMusicalPosition(String::from(
                "拍号编号超出每小节拍数范围",
            )));
        }
        if sub_tick >= self.ticks_per_beat {
            return Err(ChordTrackError::InvalidMusicalPosition(String::from(
                "细分刻度超出每拍刻度数范围",
            )));
        }
        let bar_offset = u64::from(bar - 1).checked_mul(self.ticks_per_bar());
        let beat_offset = u64::from(beat - 1).checked_mul(u64::from(self.ticks_per_beat));
        let combined = bar_offset
            .and_then(|b| beat_offset.and_then(|bt| b.checked_add(bt)))
            .and_then(|v| v.checked_add(u64::from(sub_tick)));
        match combined {
            Some(tick) => Ok(tick),
            None => Err(ChordTrackError::InvalidMusicalPosition(String::from(
                "小节与拍号换算刻度发生溢出",
            ))),
        }
    }

    pub fn tick_to_bar_beat(self, tick: u64) -> MusicalPosition {
        let tpb = u64::from(self.ticks_per_beat);
        let bar_ticks = self.ticks_per_bar();
        let bar_idx = tick / bar_ticks;
        let rem_bar = tick % bar_ticks;
        let beat_idx = rem_bar / tpb;
        let sub_tick = (rem_bar % tpb) as u32;
        MusicalPosition {
            bar: (bar_idx as u32).saturating_add(1),
            beat: (beat_idx as u16).saturating_add(1),
            sub_tick,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u16,
    pub sub_tick: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordTrackError {
    InvalidGridConfig(String),
    InvalidMusicalPosition(String),
    InvalidPitchClass {
        value: u8,
    },
    InvalidMidiNote {
        value: u8,
    },
    InvalidTimeRange {
        start_tick: u64,
        end_tick: u64,
    },
    OutOfBounds {
        start_tick: u64,
        end_tick: u64,
        timeline_end_tick: u64,
    },
    OverlappingKeySegment {
        existing_id: u64,
        new_start_tick: u64,
        new_end_tick: u64,
    },
    OverlappingChordEvent {
        existing_id: u64,
        new_start_tick: u64,
        new_end_tick: u64,
    },
    DuplicateIdentifier {
        id: u64,
    },
    NoActiveKeyAtTick {
        tick: u64,
    },
}

impl fmt::Display for ChordTrackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGridConfig(msg) => write!(f, "时间轴网格配置无效：{}", msg),
            Self::InvalidMusicalPosition(msg) => write!(f, "小节拍位参数无效：{}", msg),
            Self::InvalidPitchClass { value } => {
                write!(f, "音级数值 {} 超出有效范围，必须位于 0 至 11 之间", value)
            }
            Self::InvalidMidiNote { value } => {
                write!(f, "音符编号 {} 超出有效范围，必须位于 0 至 127 之间", value)
            }
            Self::InvalidTimeRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间区间无效：起始时刻 {} 必须严格小于结束时刻 {}",
                start_tick, end_tick
            ),
            Self::OutOfBounds {
                start_tick,
                end_tick,
                timeline_end_tick,
            } => write!(
                f,
                "时间区间 [{}, {}) 超出时间轴边界 {}",
                start_tick, end_tick, timeline_end_tick
            ),
            Self::OverlappingKeySegment {
                existing_id,
                new_start_tick,
                new_end_tick,
            } => write!(
                f,
                "调性区间 [{}, {}) 与既有调性节点 {} 存在重叠",
                new_start_tick, new_end_tick, existing_id
            ),
            Self::OverlappingChordEvent {
                existing_id,
                new_start_tick,
                new_end_tick,
            } => write!(
                f,
                "和弦区间 [{}, {}) 与既有和弦事件 {} 存在重叠",
                new_start_tick, new_end_tick, existing_id
            ),
            Self::DuplicateIdentifier { id } => {
                write!(f, "节点编号 {} 已存在，不允许重复注册", id)
            }
            Self::NoActiveKeyAtTick { tick } => {
                write!(f, "时刻 {} 处不存在有效的调性区间", tick)
            }
        }
    }
}

impl std::error::Error for ChordTrackError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyModulationSegment {
    pub id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub tonic: u8,
    pub mode: ScaleMode,
    pub accidental_preference: AccidentalPreference,
    pub label: String,
}

impl KeyModulationSegment {
    pub fn resolved_prefer_flat(&self) -> bool {
        match self.accidental_preference {
            AccidentalPreference::Sharp => false,
            AccidentalPreference::Flat => true,
            AccidentalPreference::Auto => {
                let rel_major = (self.tonic + self.mode.relative_major_offset()) % 12;
                let fifths = circle_of_fifths_index(rel_major);
                fifths >= 7
            }
        }
    }

    pub fn scale_pitch_classes(&self) -> [u8; 7] {
        let intervals = self.mode.intervals();
        let mut pcs = [0_u8; 7];
        for (idx, interval) in intervals.iter().enumerate() {
            pcs[idx] = (self.tonic + *interval) % 12;
        }
        pcs
    }

    pub fn scale_pitch_class_set(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        for pc in self.scale_pitch_classes() {
            set.insert(pc);
        }
        set
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn format_key_name(&self) -> String {
        let tonic_name = pitch_class_name(self.tonic, self.resolved_prefer_flat());
        format!("{} {}", tonic_name, self.mode.display_name_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Power5,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Augmented7,
    Add9,
    Sixth,
    MinorSixth,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Power5 => &[0, 7],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::MinorMajor7 => &[0, 3, 7, 11],
            Self::Augmented7 => &[0, 4, 8, 10],
            Self::Add9 => &[0, 2, 4, 7],
            Self::Sixth => &[0, 4, 7, 9],
            Self::MinorSixth => &[0, 3, 7, 9],
        }
    }

    pub fn symbol_suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Power5 => "5",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::MinorMajor7 => "mMaj7",
            Self::Augmented7 => "aug7",
            Self::Add9 => "add9",
            Self::Sixth => "6",
            Self::MinorSixth => "m6",
        }
    }

    pub fn roman_suffix(self) -> &'static str {
        match self {
            Self::Major | Self::Minor => "",
            Self::Diminished => "o",
            Self::Augmented => "+",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Power5 => "5",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "7",
            Self::HalfDiminished7 => "o7b5",
            Self::Diminished7 => "o7",
            Self::MinorMajor7 => "maj7",
            Self::Augmented7 => "+7",
            Self::Add9 => "add9",
            Self::Sixth => "6",
            Self::MinorSixth => "6",
        }
    }

    pub fn is_lowercase_roman(self) -> bool {
        matches!(
            self,
            Self::Minor
                | Self::Diminished
                | Self::Minor7
                | Self::HalfDiminished7
                | Self::Diminished7
                | Self::MinorMajor7
                | Self::MinorSixth
        )
    }

    pub fn is_dominant_function(self) -> bool {
        matches!(self, Self::Major | Self::Dominant7 | Self::Augmented7)
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Major => 1,
            Self::Minor => 2,
            Self::Diminished => 3,
            Self::Augmented => 4,
            Self::Sus2 => 5,
            Self::Sus4 => 6,
            Self::Power5 => 7,
            Self::Dominant7 => 8,
            Self::Major7 => 9,
            Self::Minor7 => 10,
            Self::HalfDiminished7 => 11,
            Self::Diminished7 => 12,
            Self::MinorMajor7 => 13,
            Self::Augmented7 => 14,
            Self::Add9 => 15,
            Self::Sixth => 16,
            Self::MinorSixth => 17,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordEvent {
    pub id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub root: u8,
    pub quality: ChordQuality,
    pub bass: Option<u8>,
}

impl ChordEvent {
    pub fn chord_pitch_classes(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        for interval in self.quality.intervals() {
            set.insert((self.root + *interval) % 12);
        }
        if let Some(bass_pc) = self.bass {
            set.insert(bass_pc);
        }
        set
    }

    pub fn inversion_position(&self) -> ChordInversion {
        let Some(bass_pc) = self.bass else {
            return ChordInversion::RootPosition;
        };
        if bass_pc == self.root {
            return ChordInversion::RootPosition;
        }
        let rel = (bass_pc + 12 - self.root) % 12;
        for (idx, interval) in self.quality.intervals().iter().enumerate() {
            if *interval == rel {
                return match idx {
                    0 => ChordInversion::RootPosition,
                    1 => ChordInversion::FirstInversion,
                    2 => ChordInversion::SecondInversion,
                    _ => ChordInversion::ThirdInversion,
                };
            }
        }
        ChordInversion::SlashNonChordBass
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn format_symbol(&self, prefer_flat: bool) -> String {
        let root_name = pitch_class_name(self.root, prefer_flat);
        let suffix = self.quality.symbol_suffix();
        match self.bass {
            Some(bass_pc) if bass_pc != self.root => {
                let bass_name = pitch_class_name(bass_pc, prefer_flat);
                format!("{}{}/{}", root_name, suffix, bass_name)
            }
            _ => format!("{}{}", root_name, suffix),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordInversion {
    RootPosition,
    FirstInversion,
    SecondInversion,
    ThirdInversion,
    SlashNonChordBass,
}

impl ChordInversion {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RootPosition => "原位",
            Self::FirstInversion => "第一转位",
            Self::SecondInversion => "第二转位",
            Self::ThirdInversion => "第三转位",
            Self::SlashNonChordBass => "和弦外低音斜线和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordDiatonicStatus {
    Diatonic,
    BorrowedModal { source_mode: ScaleMode },
    SecondaryDominant { target_degree: u8 },
    ChromaticNonDiatonic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomanNumeralAnalysis {
    pub chord_id: u64,
    pub key_id: u64,
    pub chord_symbol: String,
    pub roman_numeral: String,
    pub scale_degree: u8,
    pub degree_alteration: i8,
    pub status: ChordDiatonicStatus,
    pub inversion: ChordInversion,
    pub out_of_scale_tones: Vec<u8>,
}

impl RomanNumeralAnalysis {
    pub fn is_non_diatonic(&self) -> bool {
        !matches!(self.status, ChordDiatonicStatus::Diatonic)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TieBreakDirection {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteAlignmentPolicy {
    NearestScaleTone {
        tie_break: TieBreakDirection,
    },
    ChordTonePriority {
        max_chord_pull_semitones: u8,
        tie_break: TieBreakDirection,
    },
    PreserveChromaticPassing {
        chord_tone_priority: bool,
        max_chord_pull_semitones: u8,
        tie_break: TieBreakDirection,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InputNoteEvent {
    pub tick: u64,
    pub midi_note: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AlignedNoteResult {
    pub tick: u64,
    pub original_midi: u8,
    pub mapped_midi: u8,
    pub semitone_delta: i8,
    pub was_modified: bool,
    pub preserved_passing: bool,
    pub used_chord_tone: bool,
    pub used_scale_tone: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModulationRelationship {
    Identical,
    Relative,
    Parallel,
    CloselyRelated,
    MediantOrSubmediant,
    Distant,
}

impl ModulationRelationship {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Identical => "同调延续",
            Self::Relative => "关系大小调转调",
            Self::Parallel => "同主音转调",
            Self::CloselyRelated => "近关系调转调",
            Self::MediantOrSubmediant => "三度中音关系转调",
            Self::Distant => "远关系调转调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CircleOfFifthsDistance {
    pub tonic_fifths_distance: u8,
    pub tonic_signed_fifths: i8,
    pub key_signature_fifths_distance: u8,
    pub key_signature_signed_fifths: i8,
    pub common_tone_count: u8,
    pub relationship: ModulationRelationship,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModulationTransition {
    pub from_key_id: u64,
    pub to_key_id: u64,
    pub boundary_tick: u64,
    pub gap_ticks: u64,
    pub distance: CircleOfFifthsDistance,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RejectionStats {
    pub out_of_bounds_count: u64,
    pub overlap_count: u64,
    pub invalid_range_count: u64,
    pub invalid_pitch_count: u64,
    pub duplicate_id_count: u64,
}

impl RejectionStats {
    pub fn total_rejections(self) -> u64 {
        self.out_of_bounds_count
            .saturating_add(self.overlap_count)
            .saturating_add(self.invalid_range_count)
            .saturating_add(self.invalid_pitch_count)
            .saturating_add(self.duplicate_id_count)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticReport {
    pub key_segment_count: usize,
    pub modulation_count: usize,
    pub chord_event_count: usize,
    pub diatonic_chord_count: usize,
    pub borrowed_chord_count: usize,
    pub secondary_dominant_count: usize,
    pub chromatic_chord_count: usize,
    pub non_diatonic_chord_count: usize,
    pub unmapped_chord_count: usize,
    pub rejection_stats: RejectionStats,
    pub max_fifths_distance: u8,
    pub cumulative_fifths_distance: u32,
    pub fingerprint: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrackKeyModulationMap {
    grid: TimelineGridConfig,
    keys_by_start: BTreeMap<u64, KeyModulationSegment>,
    chords_by_start: BTreeMap<u64, ChordEvent>,
    key_ids: BTreeSet<u64>,
    chord_ids: BTreeSet<u64>,
    rejections: RejectionStats,
}

impl ChordTrackKeyModulationMap {
    pub fn new(grid: TimelineGridConfig) -> Self {
        Self {
            grid,
            keys_by_start: BTreeMap::new(),
            chords_by_start: BTreeMap::new(),
            key_ids: BTreeSet::new(),
            chord_ids: BTreeSet::new(),
            rejections: RejectionStats::default(),
        }
    }

    pub fn grid(&self) -> TimelineGridConfig {
        self.grid
    }

    pub fn rejection_stats(&self) -> RejectionStats {
        self.rejections
    }

    pub fn key_segments(&self) -> Vec<&KeyModulationSegment> {
        self.keys_by_start.values().collect()
    }

    pub fn chord_events(&self) -> Vec<&ChordEvent> {
        self.chords_by_start.values().collect()
    }

    pub fn add_key_segment(
        &mut self,
        segment: KeyModulationSegment,
    ) -> Result<(), ChordTrackError> {
        if segment.tonic > 11 {
            self.rejections.invalid_pitch_count =
                self.rejections.invalid_pitch_count.saturating_add(1);
            return Err(ChordTrackError::InvalidPitchClass {
                value: segment.tonic,
            });
        }
        if segment.start_tick >= segment.end_tick {
            self.rejections.invalid_range_count =
                self.rejections.invalid_range_count.saturating_add(1);
            return Err(ChordTrackError::InvalidTimeRange {
                start_tick: segment.start_tick,
                end_tick: segment.end_tick,
            });
        }
        if segment.end_tick > self.grid.timeline_end_tick {
            self.rejections.out_of_bounds_count =
                self.rejections.out_of_bounds_count.saturating_add(1);
            return Err(ChordTrackError::OutOfBounds {
                start_tick: segment.start_tick,
                end_tick: segment.end_tick,
                timeline_end_tick: self.grid.timeline_end_tick,
            });
        }
        if self.key_ids.contains(&segment.id) {
            self.rejections.duplicate_id_count =
                self.rejections.duplicate_id_count.saturating_add(1);
            return Err(ChordTrackError::DuplicateIdentifier { id: segment.id });
        }
        if let Some((_, prev)) = self.keys_by_start.range(..=segment.start_tick).next_back() {
            if prev.end_tick > segment.start_tick {
                self.rejections.overlap_count = self.rejections.overlap_count.saturating_add(1);
                return Err(ChordTrackError::OverlappingKeySegment {
                    existing_id: prev.id,
                    new_start_tick: segment.start_tick,
                    new_end_tick: segment.end_tick,
                });
            }
        }
        if let Some((_, next)) = self.keys_by_start.range(segment.start_tick..).next() {
            if segment.end_tick > next.start_tick {
                self.rejections.overlap_count = self.rejections.overlap_count.saturating_add(1);
                return Err(ChordTrackError::OverlappingKeySegment {
                    existing_id: next.id,
                    new_start_tick: segment.start_tick,
                    new_end_tick: segment.end_tick,
                });
            }
        }
        self.key_ids.insert(segment.id);
        self.keys_by_start.insert(segment.start_tick, segment);
        Ok(())
    }

    pub fn add_key_segment_by_bars(
        &mut self,
        id: u64,
        start_pos: MusicalPosition,
        end_pos: MusicalPosition,
        tonic: u8,
        mode: ScaleMode,
        accidental_preference: AccidentalPreference,
        label: String,
    ) -> Result<(), ChordTrackError> {
        let start_tick =
            self.grid
                .bar_beat_to_tick(start_pos.bar, start_pos.beat, start_pos.sub_tick)?;
        let end_tick = self
            .grid
            .bar_beat_to_tick(end_pos.bar, end_pos.beat, end_pos.sub_tick)?;
        self.add_key_segment(KeyModulationSegment {
            id,
            start_tick,
            end_tick,
            tonic,
            mode,
            accidental_preference,
            label,
        })
    }

    pub fn add_chord_event(&mut self, event: ChordEvent) -> Result<(), ChordTrackError> {
        if event.root > 11 {
            self.rejections.invalid_pitch_count =
                self.rejections.invalid_pitch_count.saturating_add(1);
            return Err(ChordTrackError::InvalidPitchClass { value: event.root });
        }
        if let Some(bass_pc) = event.bass {
            if bass_pc > 11 {
                self.rejections.invalid_pitch_count =
                    self.rejections.invalid_pitch_count.saturating_add(1);
                return Err(ChordTrackError::InvalidPitchClass { value: bass_pc });
            }
        }
        if event.start_tick >= event.end_tick {
            self.rejections.invalid_range_count =
                self.rejections.invalid_range_count.saturating_add(1);
            return Err(ChordTrackError::InvalidTimeRange {
                start_tick: event.start_tick,
                end_tick: event.end_tick,
            });
        }
        if event.end_tick > self.grid.timeline_end_tick {
            self.rejections.out_of_bounds_count =
                self.rejections.out_of_bounds_count.saturating_add(1);
            return Err(ChordTrackError::OutOfBounds {
                start_tick: event.start_tick,
                end_tick: event.end_tick,
                timeline_end_tick: self.grid.timeline_end_tick,
            });
        }
        if self.chord_ids.contains(&event.id) {
            self.rejections.duplicate_id_count =
                self.rejections.duplicate_id_count.saturating_add(1);
            return Err(ChordTrackError::DuplicateIdentifier { id: event.id });
        }
        if let Some((_, prev)) = self.chords_by_start.range(..=event.start_tick).next_back() {
            if prev.end_tick > event.start_tick {
                self.rejections.overlap_count = self.rejections.overlap_count.saturating_add(1);
                return Err(ChordTrackError::OverlappingChordEvent {
                    existing_id: prev.id,
                    new_start_tick: event.start_tick,
                    new_end_tick: event.end_tick,
                });
            }
        }
        if let Some((_, next)) = self.chords_by_start.range(event.start_tick..).next() {
            if event.end_tick > next.start_tick {
                self.rejections.overlap_count = self.rejections.overlap_count.saturating_add(1);
                return Err(ChordTrackError::OverlappingChordEvent {
                    existing_id: next.id,
                    new_start_tick: event.start_tick,
                    new_end_tick: event.end_tick,
                });
            }
        }
        self.chord_ids.insert(event.id);
        self.chords_by_start.insert(event.start_tick, event);
        Ok(())
    }

    pub fn active_key_at(&self, tick: u64) -> Option<&KeyModulationSegment> {
        let (_, candidate) = self.keys_by_start.range(..=tick).next_back()?;
        if candidate.contains_tick(tick) {
            Some(candidate)
        } else {
            None
        }
    }

    pub fn active_chord_at(&self, tick: u64) -> Option<&ChordEvent> {
        let (_, candidate) = self.chords_by_start.range(..=tick).next_back()?;
        if candidate.contains_tick(tick) {
            Some(candidate)
        } else {
            None
        }
    }

    pub fn analyze_chord_at(
        &self,
        tick: u64,
    ) -> Result<Option<RomanNumeralAnalysis>, ChordTrackError> {
        let Some(chord) = self.active_chord_at(tick) else {
            return Ok(None);
        };
        let Some(key) = self.active_key_at(chord.start_tick) else {
            return Err(ChordTrackError::NoActiveKeyAtTick {
                tick: chord.start_tick,
            });
        };
        Ok(Some(analyze_chord_in_key(chord, key)))
    }

    pub fn analyze_all_chords(&self) -> Vec<Result<RomanNumeralAnalysis, ChordTrackError>> {
        let mut results = Vec::with_capacity(self.chords_by_start.len());
        for chord in self.chords_by_start.values() {
            match self.active_key_at(chord.start_tick) {
                Some(key) => results.push(Ok(analyze_chord_in_key(chord, key))),
                None => results.push(Err(ChordTrackError::NoActiveKeyAtTick {
                    tick: chord.start_tick,
                })),
            }
        }
        results
    }

    pub fn modulation_transitions(&self) -> Vec<ModulationTransition> {
        let segments: Vec<&KeyModulationSegment> = self.keys_by_start.values().collect();
        let mut transitions = Vec::new();
        for pair in segments.windows(2) {
            let from_seg = pair[0];
            let to_seg = pair[1];
            let distance = compute_circle_of_fifths_distance(
                from_seg.tonic,
                from_seg.mode,
                to_seg.tonic,
                to_seg.mode,
            );
            transitions.push(ModulationTransition {
                from_key_id: from_seg.id,
                to_key_id: to_seg.id,
                boundary_tick: to_seg.start_tick,
                gap_ticks: to_seg.start_tick.saturating_sub(from_seg.end_tick),
                distance,
            });
        }
        transitions
    }

    pub fn align_note(
        &self,
        tick: u64,
        midi_note: u8,
        policy: NoteAlignmentPolicy,
    ) -> Result<AlignedNoteResult, ChordTrackError> {
        if midi_note > 127 {
            return Err(ChordTrackError::InvalidMidiNote { value: midi_note });
        }
        let Some(key) = self.active_key_at(tick) else {
            return Err(ChordTrackError::NoActiveKeyAtTick { tick });
        };
        let chord = self.active_chord_at(tick);
        let (use_chord, max_pull, tie_break) = match policy {
            NoteAlignmentPolicy::NearestScaleTone { tie_break } => (false, 0_u8, tie_break),
            NoteAlignmentPolicy::ChordTonePriority {
                max_chord_pull_semitones,
                tie_break,
            } => (true, max_chord_pull_semitones, tie_break),
            NoteAlignmentPolicy::PreserveChromaticPassing {
                chord_tone_priority,
                max_chord_pull_semitones,
                tie_break,
            } => (chord_tone_priority, max_chord_pull_semitones, tie_break),
        };
        Ok(align_single_note_with_context(
            tick, midi_note, key, chord, use_chord, max_pull, tie_break,
        ))
    }

    pub fn align_note_sequence(
        &self,
        notes: &[InputNoteEvent],
        policy: NoteAlignmentPolicy,
    ) -> Result<Vec<AlignedNoteResult>, ChordTrackError> {
        let mut results = Vec::with_capacity(notes.len());
        let preserve_passing =
            matches!(policy, NoteAlignmentPolicy::PreserveChromaticPassing { .. });
        for (idx, note) in notes.iter().enumerate() {
            if note.midi_note > 127 {
                return Err(ChordTrackError::InvalidMidiNote {
                    value: note.midi_note,
                });
            }
            let Some(key) = self.active_key_at(note.tick) else {
                return Err(ChordTrackError::NoActiveKeyAtTick { tick: note.tick });
            };
            if preserve_passing && idx > 0 && idx + 1 < notes.len() {
                let prev = notes[idx - 1];
                let next = notes[idx + 1];
                if prev.midi_note <= 127
                    && next.midi_note <= 127
                    && is_chromatic_passing_tone(
                        prev.midi_note,
                        note.midi_note,
                        next.midi_note,
                        key,
                    )
                {
                    results.push(AlignedNoteResult {
                        tick: note.tick,
                        original_midi: note.midi_note,
                        mapped_midi: note.midi_note,
                        semitone_delta: 0,
                        was_modified: false,
                        preserved_passing: true,
                        used_chord_tone: false,
                        used_scale_tone: false,
                    });
                    continue;
                }
            }
            let aligned = self.align_note(note.tick, note.midi_note, policy)?;
            results.push(aligned);
        }
        Ok(results)
    }

    pub fn snapshot_fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        fnv1a_mix_u32(&mut hash, self.grid.ticks_per_beat);
        fnv1a_mix_u16(&mut hash, self.grid.beats_per_bar);
        fnv1a_mix_u64(&mut hash, self.grid.timeline_end_tick);
        fnv1a_mix_u64(&mut hash, self.keys_by_start.len() as u64);
        for seg in self.keys_by_start.values() {
            fnv1a_mix_u64(&mut hash, seg.id);
            fnv1a_mix_u64(&mut hash, seg.start_tick);
            fnv1a_mix_u64(&mut hash, seg.end_tick);
            fnv1a_mix_u8(&mut hash, seg.tonic);
            fnv1a_mix_u8(&mut hash, seg.mode.code_id());
            fnv1a_mix_u8(&mut hash, seg.accidental_preference.code_id());
            fnv1a_mix_bytes(&mut hash, seg.label.as_bytes());
        }
        fnv1a_mix_u64(&mut hash, self.chords_by_start.len() as u64);
        for chord in self.chords_by_start.values() {
            fnv1a_mix_u64(&mut hash, chord.id);
            fnv1a_mix_u64(&mut hash, chord.start_tick);
            fnv1a_mix_u64(&mut hash, chord.end_tick);
            fnv1a_mix_u8(&mut hash, chord.root);
            fnv1a_mix_u8(&mut hash, chord.quality.code_id());
            match chord.bass {
                Some(b) => {
                    fnv1a_mix_u8(&mut hash, 1);
                    fnv1a_mix_u8(&mut hash, b);
                }
                None => fnv1a_mix_u8(&mut hash, 0),
            }
        }
        fnv1a_mix_u64(&mut hash, self.rejections.out_of_bounds_count);
        fnv1a_mix_u64(&mut hash, self.rejections.overlap_count);
        fnv1a_mix_u64(&mut hash, self.rejections.invalid_range_count);
        fnv1a_mix_u64(&mut hash, self.rejections.invalid_pitch_count);
        fnv1a_mix_u64(&mut hash, self.rejections.duplicate_id_count);
        hash
    }

    pub fn diagnostic_report(&self) -> DiagnosticReport {
        let transitions = self.modulation_transitions();
        let mut modulation_count = 0_usize;
        let mut max_fifths_distance = 0_u8;
        let mut cumulative_fifths_distance = 0_u32;
        for tr in &transitions {
            if tr.distance.relationship != ModulationRelationship::Identical {
                modulation_count = modulation_count.saturating_add(1);
                if tr.distance.key_signature_fifths_distance > max_fifths_distance {
                    max_fifths_distance = tr.distance.key_signature_fifths_distance;
                }
                cumulative_fifths_distance = cumulative_fifths_distance
                    .saturating_add(u32::from(tr.distance.key_signature_fifths_distance));
            }
        }

        let mut diatonic_chord_count = 0_usize;
        let mut borrowed_chord_count = 0_usize;
        let mut secondary_dominant_count = 0_usize;
        let mut chromatic_chord_count = 0_usize;
        let mut unmapped_chord_count = 0_usize;

        for chord in self.chords_by_start.values() {
            match self.active_key_at(chord.start_tick) {
                Some(key) => {
                    let analysis = analyze_chord_in_key(chord, key);
                    match analysis.status {
                        ChordDiatonicStatus::Diatonic => {
                            diatonic_chord_count = diatonic_chord_count.saturating_add(1);
                        }
                        ChordDiatonicStatus::BorrowedModal { .. } => {
                            borrowed_chord_count = borrowed_chord_count.saturating_add(1);
                        }
                        ChordDiatonicStatus::SecondaryDominant { .. } => {
                            secondary_dominant_count = secondary_dominant_count.saturating_add(1);
                        }
                        ChordDiatonicStatus::ChromaticNonDiatonic => {
                            chromatic_chord_count = chromatic_chord_count.saturating_add(1);
                        }
                    }
                }
                None => {
                    unmapped_chord_count = unmapped_chord_count.saturating_add(1);
                }
            }
        }

        let non_diatonic_chord_count = borrowed_chord_count
            .saturating_add(secondary_dominant_count)
            .saturating_add(chromatic_chord_count);
        let fingerprint = self.snapshot_fingerprint_fnv1a64();
        let summary_zh = format!(
            "调性区间 {} 个，转调 {} 次（最大五度圈距离 {}，累计 {}）；和弦事件 {} 个（调内 {}，离调 {}：借用 {}、副属 {}、变化 {}，无调性归属 {}）；拒绝统计共 {} 次（越界 {}、重叠 {}、无效区间 {}、无效音级 {}、重复编号 {}）；快照指纹 {:016x}。",
            self.keys_by_start.len(),
            modulation_count,
            max_fifths_distance,
            cumulative_fifths_distance,
            self.chords_by_start.len(),
            diatonic_chord_count,
            non_diatonic_chord_count,
            borrowed_chord_count,
            secondary_dominant_count,
            chromatic_chord_count,
            unmapped_chord_count,
            self.rejections.total_rejections(),
            self.rejections.out_of_bounds_count,
            self.rejections.overlap_count,
            self.rejections.invalid_range_count,
            self.rejections.invalid_pitch_count,
            self.rejections.duplicate_id_count,
            fingerprint
        );

        DiagnosticReport {
            key_segment_count: self.keys_by_start.len(),
            modulation_count,
            chord_event_count: self.chords_by_start.len(),
            diatonic_chord_count,
            borrowed_chord_count,
            secondary_dominant_count,
            chromatic_chord_count,
            non_diatonic_chord_count,
            unmapped_chord_count,
            rejection_stats: self.rejections,
            max_fifths_distance,
            cumulative_fifths_distance,
            fingerprint,
            summary_zh,
        }
    }
}

pub fn circle_of_fifths_index(pitch_class: u8) -> u8 {
    ((u16::from(pitch_class % 12) * 7) % 12) as u8
}

pub fn signed_fifths_step(from_pc: u8, to_pc: u8) -> i8 {
    let from_idx = circle_of_fifths_index(from_pc);
    let to_idx = circle_of_fifths_index(to_pc);
    let raw = (to_idx + 12 - from_idx) % 12;
    if raw <= 6 {
        raw as i8
    } else {
        (raw as i8) - 12
    }
}

pub fn compute_circle_of_fifths_distance(
    from_tonic: u8,
    from_mode: ScaleMode,
    to_tonic: u8,
    to_mode: ScaleMode,
) -> CircleOfFifthsDistance {
    let from_t = from_tonic % 12;
    let to_t = to_tonic % 12;
    let tonic_signed_fifths = signed_fifths_step(from_t, to_t);
    let tonic_fifths_distance = tonic_signed_fifths.unsigned_abs();

    let from_rel = (from_t + from_mode.relative_major_offset()) % 12;
    let to_rel = (to_t + to_mode.relative_major_offset()) % 12;
    let key_signature_signed_fifths = signed_fifths_step(from_rel, to_rel);
    let key_signature_fifths_distance = key_signature_signed_fifths.unsigned_abs();

    let mut from_set = BTreeSet::new();
    for interval in from_mode.intervals() {
        from_set.insert((from_t + interval) % 12);
    }
    let mut common_tone_count = 0_u8;
    for interval in to_mode.intervals() {
        if from_set.contains(&((to_t + interval) % 12)) {
            common_tone_count = common_tone_count.saturating_add(1);
        }
    }

    let semitone_gap = (to_t + 12 - from_t) % 12;
    let relationship = if from_t == to_t && from_mode == to_mode {
        ModulationRelationship::Identical
    } else if from_t == to_t {
        ModulationRelationship::Parallel
    } else if key_signature_fifths_distance == 0 {
        ModulationRelationship::Relative
    } else if key_signature_fifths_distance == 1 {
        ModulationRelationship::CloselyRelated
    } else if matches!(semitone_gap, 3 | 4 | 8 | 9) {
        ModulationRelationship::MediantOrSubmediant
    } else {
        ModulationRelationship::Distant
    };

    CircleOfFifthsDistance {
        tonic_fifths_distance,
        tonic_signed_fifths,
        key_signature_fifths_distance,
        key_signature_signed_fifths,
        common_tone_count,
        relationship,
    }
}

pub fn pitch_class_name(pitch_class: u8, prefer_flat: bool) -> &'static str {
    let sharp_names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let flat_names = [
        "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
    ];
    let idx = (pitch_class % 12) as usize;
    if prefer_flat {
        flat_names[idx]
    } else {
        sharp_names[idx]
    }
}

pub fn analyze_chord_in_key(
    chord: &ChordEvent,
    key: &KeyModulationSegment,
) -> RomanNumeralAnalysis {
    let prefer_flat = key.resolved_prefer_flat();
    let chord_symbol = chord.format_symbol(prefer_flat);
    let inversion = chord.inversion_position();
    let scale_set = key.scale_pitch_class_set();
    let chord_pcs = chord.chord_pitch_classes();
    let out_of_scale_tones: Vec<u8> = chord_pcs
        .iter()
        .copied()
        .filter(|pc| !scale_set.contains(pc))
        .collect();

    let rel_semitone = (chord.root + 12 - key.tonic) % 12;
    let (scale_degree, degree_alteration) = resolve_scale_degree(rel_semitone, key.mode);

    let status = if out_of_scale_tones.is_empty() {
        ChordDiatonicStatus::Diatonic
    } else if let Some(target_degree) = detect_secondary_dominant(chord, key) {
        ChordDiatonicStatus::SecondaryDominant { target_degree }
    } else if let Some(source_mode) = detect_borrowed_parallel_mode(&chord_pcs, key) {
        ChordDiatonicStatus::BorrowedModal { source_mode }
    } else {
        ChordDiatonicStatus::ChromaticNonDiatonic
    };

    let roman_numeral =
        format_roman_numeral(scale_degree, degree_alteration, chord, status, prefer_flat);

    RomanNumeralAnalysis {
        chord_id: chord.id,
        key_id: key.id,
        chord_symbol,
        roman_numeral,
        scale_degree,
        degree_alteration,
        status,
        inversion,
        out_of_scale_tones,
    }
}

fn resolve_scale_degree(rel_semitone: u8, mode: ScaleMode) -> (u8, i8) {
    let intervals = mode.intervals();
    for (idx, interval) in intervals.iter().enumerate() {
        if *interval == rel_semitone {
            return ((idx as u8) + 1, 0);
        }
    }
    let major_ref = [0_u8, 2, 4, 5, 7, 9, 11];
    for (idx, interval) in major_ref.iter().enumerate() {
        if *interval == rel_semitone {
            return ((idx as u8) + 1, 0);
        }
    }
    match rel_semitone {
        1 => (2, -1),
        3 => (3, -1),
        6 => (4, 1),
        8 => (6, -1),
        10 => (7, -1),
        _ => (1, 0),
    }
}

fn detect_secondary_dominant(chord: &ChordEvent, key: &KeyModulationSegment) -> Option<u8> {
    if !chord.quality.is_dominant_function() {
        return None;
    }
    let resolved_root = (chord.root + 5) % 12;
    let rel_target = (resolved_root + 12 - key.tonic) % 12;
    if rel_target == 0 {
        return None;
    }
    let intervals = key.mode.intervals();
    for (idx, interval) in intervals.iter().enumerate() {
        if *interval == rel_target {
            return Some((idx as u8) + 1);
        }
    }
    None
}

fn detect_borrowed_parallel_mode(
    chord_pcs: &BTreeSet<u8>,
    key: &KeyModulationSegment,
) -> Option<ScaleMode> {
    for candidate_mode in ScaleMode::all_modes() {
        if candidate_mode == key.mode {
            continue;
        }
        let mut parallel_set = BTreeSet::new();
        for interval in candidate_mode.intervals() {
            parallel_set.insert((key.tonic + interval) % 12);
        }
        if chord_pcs.iter().all(|pc| parallel_set.contains(pc)) {
            return Some(candidate_mode);
        }
    }
    None
}

fn format_roman_numeral(
    scale_degree: u8,
    degree_alteration: i8,
    chord: &ChordEvent,
    status: ChordDiatonicStatus,
    prefer_flat: bool,
) -> String {
    let upper = ["I", "II", "III", "IV", "V", "VI", "VII"];
    let lower = ["i", "ii", "iii", "iv", "v", "vi", "vii"];
    if let ChordDiatonicStatus::SecondaryDominant { target_degree } = status {
        let target_idx = usize::from(target_degree.saturating_sub(1).min(6));
        let base = if matches!(chord.quality, ChordQuality::Dominant7) {
            "V7"
        } else {
            "V"
        };
        return format!("{}/{}", base, upper[target_idx]);
    }
    let deg_idx = usize::from(scale_degree.saturating_sub(1).min(6));
    let prefix = if degree_alteration < 0 {
        "b"
    } else if degree_alteration > 0 {
        "#"
    } else {
        ""
    };
    let numeral = if chord.quality.is_lowercase_roman() {
        lower[deg_idx]
    } else {
        upper[deg_idx]
    };
    let suffix = chord.quality.roman_suffix();
    match chord.bass {
        Some(bass_pc) if bass_pc != chord.root => {
            let bass_name = pitch_class_name(bass_pc, prefer_flat);
            format!("{}{}{}/{}", prefix, numeral, suffix, bass_name)
        }
        _ => format!("{}{}{}", prefix, numeral, suffix),
    }
}

fn is_chromatic_passing_tone(
    prev_midi: u8,
    curr_midi: u8,
    next_midi: u8,
    key: &KeyModulationSegment,
) -> bool {
    let scale_set = key.scale_pitch_class_set();
    if scale_set.contains(&(curr_midi % 12)) {
        return false;
    }
    let ascending =
        prev_midi.checked_add(1) == Some(curr_midi) && curr_midi.checked_add(1) == Some(next_midi);
    let descending =
        next_midi.checked_add(1) == Some(curr_midi) && curr_midi.checked_add(1) == Some(prev_midi);
    if !(ascending || descending) {
        return false;
    }
    scale_set.contains(&(prev_midi % 12)) && scale_set.contains(&(next_midi % 12))
}

fn align_single_note_with_context(
    tick: u64,
    midi_note: u8,
    key: &KeyModulationSegment,
    chord: Option<&ChordEvent>,
    use_chord_priority: bool,
    max_chord_pull_semitones: u8,
    tie_break: TieBreakDirection,
) -> AlignedNoteResult {
    if use_chord_priority {
        if let Some(active_chord) = chord {
            let chord_pcs = active_chord.chord_pitch_classes();
            if let Some((mapped, dist)) =
                find_nearest_midi_in_pitch_set(midi_note, &chord_pcs, tie_break)
            {
                if dist <= max_chord_pull_semitones {
                    let delta = (mapped as i16 - midi_note as i16) as i8;
                    return AlignedNoteResult {
                        tick,
                        original_midi: midi_note,
                        mapped_midi: mapped,
                        semitone_delta: delta,
                        was_modified: mapped != midi_note,
                        preserved_passing: false,
                        used_chord_tone: true,
                        used_scale_tone: key.scale_pitch_class_set().contains(&(mapped % 12)),
                    };
                }
            }
        }
    }

    let scale_pcs = key.scale_pitch_class_set();
    let mapped = match find_nearest_midi_in_pitch_set(midi_note, &scale_pcs, tie_break) {
        Some((m, _)) => m,
        None => midi_note,
    };
    let delta = (mapped as i16 - midi_note as i16) as i8;
    let in_chord = chord.is_some_and(|c| c.chord_pitch_classes().contains(&(mapped % 12)));
    AlignedNoteResult {
        tick,
        original_midi: midi_note,
        mapped_midi: mapped,
        semitone_delta: delta,
        was_modified: mapped != midi_note,
        preserved_passing: false,
        used_chord_tone: in_chord,
        used_scale_tone: true,
    }
}

fn find_nearest_midi_in_pitch_set(
    midi_note: u8,
    pitch_classes: &BTreeSet<u8>,
    tie_break: TieBreakDirection,
) -> Option<(u8, u8)> {
    if pitch_classes.is_empty() {
        return None;
    }
    if pitch_classes.contains(&(midi_note % 12)) {
        return Some((midi_note, 0));
    }
    for offset in 1_u8..=12_u8 {
        let down = midi_note.checked_sub(offset);
        let up = midi_note.checked_add(offset).filter(|v| *v <= 127);
        let down_ok = down.filter(|m| pitch_classes.contains(&(m % 12)));
        let up_ok = up.filter(|m| pitch_classes.contains(&(m % 12)));
        match (down_ok, up_ok) {
            (Some(d), Some(u)) => {
                let chosen = match tie_break {
                    TieBreakDirection::Down => d,
                    TieBreakDirection::Up => u,
                };
                return Some((chosen, offset));
            }
            (Some(d), None) => return Some((d, offset)),
            (None, Some(u)) => return Some((u, offset)),
            (None, None) => {}
        }
    }
    None
}

fn fnv1a_mix_u8(hash: &mut u64, byte: u8) {
    let prime: u64 = 0x100000001b3;
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(prime);
}

fn fnv1a_mix_u16(hash: &mut u64, val: u16) {
    for b in val.to_le_bytes() {
        fnv1a_mix_u8(hash, b);
    }
}

fn fnv1a_mix_u32(hash: &mut u64, val: u32) {
    for b in val.to_le_bytes() {
        fnv1a_mix_u8(hash, b);
    }
}

fn fnv1a_mix_u64(hash: &mut u64, val: u64) {
    for b in val.to_le_bytes() {
        fnv1a_mix_u8(hash, b);
    }
}

fn fnv1a_mix_bytes(hash: &mut u64, bytes: &[u8]) {
    fnv1a_mix_u64(hash, bytes.len() as u64);
    for b in bytes {
        fnv1a_mix_u8(hash, *b);
    }
}

#[cfg(test)]
mod tests;
