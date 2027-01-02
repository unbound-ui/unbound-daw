use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicStep {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicStep {
    pub fn step_index(self) -> i32 {
        match self {
            Self::C => 0,
            Self::D => 1,
            Self::E => 2,
            Self::F => 3,
            Self::G => 4,
            Self::A => 5,
            Self::B => 6,
        }
    }

    pub fn from_step_index(index: i32) -> Result<Self, ClefOttavaSpecError> {
        match index.rem_euclid(7) {
            0 => Ok(Self::C),
            1 => Ok(Self::D),
            2 => Ok(Self::E),
            3 => Ok(Self::F),
            4 => Ok(Self::G),
            5 => Ok(Self::A),
            6 => Ok(Self::B),
            _ => Err(ClefOttavaSpecError::InvalidDiatonicStep { index }),
        }
    }

    pub fn semitone_offset(self) -> i16 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WrittenPitch {
    pub step: DiatonicStep,
    pub octave: i8,
    pub alter_semitones: i8,
}

impl WrittenPitch {
    pub fn new(
        step: DiatonicStep,
        octave: i8,
        alter_semitones: i8,
    ) -> Result<Self, ClefOttavaSpecError> {
        if !(-2..=10).contains(&octave) {
            return Err(ClefOttavaSpecError::OctaveOutOfRange { octave });
        }
        if !(-2..=2).contains(&alter_semitones) {
            return Err(ClefOttavaSpecError::AlterOutOfRange { alter_semitones });
        }
        Ok(Self {
            step,
            octave,
            alter_semitones,
        })
    }

    pub fn diatonic_index(self) -> i32 {
        i32::from(self.octave) * 7 + self.step.step_index()
    }

    pub fn midi_note(self) -> Result<u8, ClefOttavaSpecError> {
        let raw = (i16::from(self.octave) + 1) * 12
            + self.step.semitone_offset()
            + i16::from(self.alter_semitones);
        if !(0..=127).contains(&raw) {
            return Err(ClefOttavaSpecError::MidiPitchOutOfRange { midi_value: raw });
        }
        Ok(raw as u8)
    }

    pub fn from_midi_spelling(midi: u8, prefer_flats: bool) -> Self {
        let octave = (i16::from(midi) / 12) - 1;
        let pc = midi % 12;
        let (step, alter) = if prefer_flats {
            match pc {
                0 => (DiatonicStep::C, 0),
                1 => (DiatonicStep::D, -1),
                2 => (DiatonicStep::D, 0),
                3 => (DiatonicStep::E, -1),
                4 => (DiatonicStep::E, 0),
                5 => (DiatonicStep::F, 0),
                6 => (DiatonicStep::G, -1),
                7 => (DiatonicStep::G, 0),
                8 => (DiatonicStep::A, -1),
                9 => (DiatonicStep::A, 0),
                10 => (DiatonicStep::B, -1),
                _ => (DiatonicStep::B, 0),
            }
        } else {
            match pc {
                0 => (DiatonicStep::C, 0),
                1 => (DiatonicStep::C, 1),
                2 => (DiatonicStep::D, 0),
                3 => (DiatonicStep::D, 1),
                4 => (DiatonicStep::E, 0),
                5 => (DiatonicStep::F, 0),
                6 => (DiatonicStep::F, 1),
                7 => (DiatonicStep::G, 0),
                8 => (DiatonicStep::G, 1),
                9 => (DiatonicStep::A, 0),
                10 => (DiatonicStep::A, 1),
                _ => (DiatonicStep::B, 0),
            }
        };
        Self {
            step,
            octave: octave as i8,
            alter_semitones: alter,
        }
    }

    pub fn shift_octaves(self, octave_delta: i8) -> Result<Self, ClefOttavaSpecError> {
        let next = i16::from(self.octave) + i16::from(octave_delta);
        if !(-2..=10).contains(&next) {
            return Err(ClefOttavaSpecError::OctaveOutOfRange {
                octave: next.clamp(i16::from(i8::MIN), i16::from(i8::MAX)) as i8,
            });
        }
        Ok(Self {
            step: self.step,
            octave: next as i8,
            alter_semitones: self.alter_semitones,
        })
    }

    pub fn shift_semitones(
        self,
        semitones: i16,
        prefer_flats: bool,
    ) -> Result<Self, ClefOttavaSpecError> {
        let current = i16::from(self.midi_note()?);
        let target = current + semitones;
        if !(0..=127).contains(&target) {
            return Err(ClefOttavaSpecError::MidiPitchOutOfRange { midi_value: target });
        }
        Ok(Self::from_midi_spelling(target as u8, prefer_flats))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScoreClefType {
    Treble,
    Treble8vb,
    Treble8va,
    Treble15ma,
    Bass,
    Bass8vb,
    Bass8va,
    Bass15mb,
    Alto,
    Tenor,
    Soprano,
    MezzoSoprano,
    BaritoneC,
    BaritoneF,
    FrenchViolin,
    Percussion,
}

impl ScoreClefType {
    pub fn bottom_line_diatonic_index(self) -> i32 {
        match self {
            Self::Treble | Self::Treble8vb | Self::Treble8va | Self::Treble15ma => 30,
            Self::Bass | Self::Bass8vb | Self::Bass8va | Self::Bass15mb => 18,
            Self::Alto => 24,
            Self::Tenor => 22,
            Self::Soprano => 28,
            Self::MezzoSoprano => 26,
            Self::BaritoneC => 20,
            Self::BaritoneF => 20,
            Self::FrenchViolin => 32,
            Self::Percussion => 30,
        }
    }

    pub fn clef_octave_change(self) -> i8 {
        match self {
            Self::Treble8vb | Self::Bass8vb => -1,
            Self::Treble8va | Self::Bass8va => 1,
            Self::Treble15ma => 2,
            Self::Bass15mb => -2,
            _ => 0,
        }
    }

    pub fn staff_line_position(self, written: WrittenPitch) -> i32 {
        written.diatonic_index() - self.bottom_line_diatonic_index()
    }

    pub fn ledger_line_count(self, written: WrittenPitch) -> u8 {
        let pos = self.staff_line_position(written);
        if pos < -1 {
            ((-pos) / 2) as u8
        } else if pos > 9 {
            ((pos - 8) / 2) as u8
        } else {
            0
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Treble8vb => "高音谱号低八度",
            Self::Treble8va => "高音谱号高八度",
            Self::Treble15ma => "高音谱号高十五度",
            Self::Bass => "低音谱号",
            Self::Bass8vb => "低音谱号低八度",
            Self::Bass8va => "低音谱号高八度",
            Self::Bass15mb => "低音谱号低十五度",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Soprano => "女高音谱号",
            Self::MezzoSoprano => "次女高音谱号",
            Self::BaritoneC => "男中音C谱号",
            Self::BaritoneF => "男中音F谱号",
            Self::FrenchViolin => "法国小提琴谱号",
            Self::Percussion => "打击乐中性谱号",
        }
    }

    pub fn musicxml_sign_line_octave(self) -> (&'static str, u8, i8) {
        match self {
            Self::Treble => ("G", 2, 0),
            Self::Treble8vb => ("G", 2, -1),
            Self::Treble8va => ("G", 2, 1),
            Self::Treble15ma => ("G", 2, 2),
            Self::Bass => ("F", 4, 0),
            Self::Bass8vb => ("F", 4, -1),
            Self::Bass8va => ("F", 4, 1),
            Self::Bass15mb => ("F", 4, -2),
            Self::Alto => ("C", 3, 0),
            Self::Tenor => ("C", 4, 0),
            Self::Soprano => ("C", 1, 0),
            Self::MezzoSoprano => ("C", 2, 0),
            Self::BaritoneC => ("C", 5, 0),
            Self::BaritoneF => ("F", 3, 0),
            Self::FrenchViolin => ("G", 1, 0),
            Self::Percussion => ("percussion", 3, 0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OttavaAlta8va,
    OttavaBassa8vb,
    QuindicesimaAlta15ma,
    QuindicesimaBassa15mb,
    VentiduesimaAlta22ma,
    VentiduesimaBassa22mb,
}

impl OttavaKind {
    pub fn sounding_octave_delta(self) -> i8 {
        match self {
            Self::OttavaAlta8va => 1,
            Self::OttavaBassa8vb => -1,
            Self::QuindicesimaAlta15ma => 2,
            Self::QuindicesimaBassa15mb => -2,
            Self::VentiduesimaAlta22ma => 3,
            Self::VentiduesimaBassa22mb => -3,
        }
    }

    pub fn written_shift_from_sounding(self) -> i8 {
        -self.sounding_octave_delta()
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::OttavaAlta8va => "8va",
            Self::OttavaBassa8vb => "8vb",
            Self::QuindicesimaAlta15ma => "15ma",
            Self::QuindicesimaBassa15mb => "15mb",
            Self::VentiduesimaAlta22ma => "22ma",
            Self::VentiduesimaBassa22mb => "22mb",
        }
    }

    pub fn place_above_staff(self) -> bool {
        self.sounding_octave_delta() > 0
    }

    pub fn from_octave_delta(delta: i8) -> Option<Self> {
        match delta {
            1 => Some(Self::OttavaAlta8va),
            -1 => Some(Self::OttavaBassa8vb),
            2 => Some(Self::QuindicesimaAlta15ma),
            -2 => Some(Self::QuindicesimaBassa15mb),
            3 => Some(Self::VentiduesimaAlta22ma),
            -3 => Some(Self::VentiduesimaBassa22mb),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaSpan {
    pub id: u64,
    pub staff_index: u8,
    pub voice_index: Option<u8>,
    pub kind: OttavaKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub show_loco_at_end: bool,
    pub priority: u16,
    pub label_override: Option<String>,
}

impl OttavaSpan {
    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn matches_voice(&self, voice_index: Option<u8>) -> bool {
        match (self.voice_index, voice_index) {
            (None, _) => true,
            (Some(target), Some(actual)) => target == actual,
            (Some(_), None) => false,
        }
    }

    pub fn effective_label(&self) -> &str {
        self.label_override
            .as_deref()
            .unwrap_or_else(|| self.kind.symbol())
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        if self.staff_index != other.staff_index {
            return false;
        }
        let voice_conflict = match (self.voice_index, other.voice_index) {
            (None, _) | (_, None) => true,
            (Some(a), Some(b)) => a == b,
        };
        voice_conflict && self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefChangeEvent {
    pub id: u64,
    pub staff_index: u8,
    pub tick: u64,
    pub clef: ScoreClefType,
    pub is_courtesy: bool,
    pub scale_percent: u8,
    pub show_before_barline: bool,
    pub cancel_active_ottava: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    RejectOverlap,
    HighestPriorityWins,
    StackAdditive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingDirection {
    WrittenToSounding,
    SoundingToWritten,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreNoteQuery {
    pub note_id: u64,
    pub staff_index: u8,
    pub voice_index: Option<u8>,
    pub tick: u64,
    pub pitch: WrittenPitch,
    pub direction: MappingDirection,
    pub prefer_flats: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedPitchResult {
    pub note_id: u64,
    pub staff_index: u8,
    pub tick: u64,
    pub active_clef: ScoreClefType,
    pub written_pitch: WrittenPitch,
    pub sounding_pitch: WrittenPitch,
    pub written_midi: u8,
    pub sounding_midi: u8,
    pub written_staff_position: i32,
    pub ledger_lines: u8,
    pub applied_ottava_kinds: Vec<OttavaKind>,
    pub total_octave_shift: i8,
    pub instrument_transpose_semitones: i8,
    pub requires_loco_hint: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OttavaSegmentPhase {
    Single,
    Start,
    Continue,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaContinuationSegment {
    pub span_id: u64,
    pub staff_index: u8,
    pub kind: OttavaKind,
    pub segment_start_tick: u64,
    pub segment_end_tick: u64,
    pub phase: OttavaSegmentPhase,
    pub show_bracket_hook_end: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuggestionAction {
    SwitchClef(ScoreClefType),
    ApplyOttava(OttavaKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefOrOttavaSuggestion {
    pub staff_index: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub peak_ledger_lines: u8,
    pub action: SuggestionAction,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineAuditReport {
    pub staff_count: usize,
    pub clef_change_count: usize,
    pub ottava_span_count: usize,
    pub cancelled_ottava_count: usize,
    pub max_abs_stacked_octave_shift: u8,
    pub overlap_policy: OverlapPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClefOttavaSpecError {
    InvalidDiatonicStep {
        index: i32,
    },
    OctaveOutOfRange {
        octave: i8,
    },
    AlterOutOfRange {
        alter_semitones: i8,
    },
    MidiPitchOutOfRange {
        midi_value: i16,
    },
    DuplicateClefAtTick {
        staff_index: u8,
        tick: u64,
    },
    InvalidClefScalePercent {
        scale_percent: u8,
    },
    InvalidOttavaRange {
        span_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateOttavaId {
        span_id: u64,
    },
    OverlappingOttavaSpan {
        staff_index: u8,
        existing_id: u64,
        new_id: u64,
    },
    InstrumentTransposeOutOfRange {
        semitones: i8,
    },
    MissingInitialClef {
        staff_index: u8,
        tick: u64,
    },
    StackedOctaveShiftOverflow {
        staff_index: u8,
        tick: u64,
        total_octaves: i16,
    },
}

impl fmt::Display for ClefOttavaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDiatonicStep { index } => {
                write!(f, "无效的音级索引: {index}")
            }
            Self::OctaveOutOfRange { octave } => {
                write!(f, "八度值超出允许范围 (-2..=10): {octave}")
            }
            Self::AlterOutOfRange { alter_semitones } => {
                write!(f, "变音记号半音数超出允许范围 (-2..=2): {alter_semitones}")
            }
            Self::MidiPitchOutOfRange { midi_value } => {
                write!(f, "移调后 MIDI 音高超出允许范围 (0..=127): {midi_value}")
            }
            Self::DuplicateClefAtTick { staff_index, tick } => {
                write!(
                    f,
                    "谱表 {staff_index} 在时间点 {tick} 已存在重复的谱号切换事件"
                )
            }
            Self::InvalidClefScalePercent { scale_percent } => {
                write!(f, "谱号缩放百分比超出允许范围 (40..=120): {scale_percent}")
            }
            Self::InvalidOttavaRange {
                span_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "八度记号 {span_id} 的时间区间无效: 起始 {start_tick} 必须小于结束 {end_tick}"
                )
            }
            Self::DuplicateOttavaId { span_id } => {
                write!(f, "八度记号编号重复: {span_id}")
            }
            Self::OverlappingOttavaSpan {
                staff_index,
                existing_id,
                new_id,
            } => {
                write!(
                    f,
                    "谱表 {staff_index} 上的八度记号 {new_id} 与既有记号 {existing_id} 存在区间重叠"
                )
            }
            Self::InstrumentTransposeOutOfRange { semitones } => {
                write!(f, "乐器移调半音数超出允许范围 (-36..=36): {semitones}")
            }
            Self::MissingInitialClef { staff_index, tick } => {
                write!(f, "谱表 {staff_index} 在时间点 {tick} 没有可用的生效谱号")
            }
            Self::StackedOctaveShiftOverflow {
                staff_index,
                tick,
                total_octaves,
            } => {
                write!(
                    f,
                    "谱表 {staff_index} 在时间点 {tick} 的叠加八度偏移溢出: {total_octaves}"
                )
            }
        }
    }
}

impl Error for ClefOttavaSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefOttavaTimelineSpec {
    pub overlap_policy: OverlapPolicy,
    clef_changes: BTreeMap<u8, BTreeMap<u64, ClefChangeEvent>>,
    ottava_spans: BTreeMap<u8, BTreeMap<u64, OttavaSpan>>,
    instrument_transposes: BTreeMap<u8, i8>,
}

impl Default for ClefOttavaTimelineSpec {
    fn default() -> Self {
        Self::new(OverlapPolicy::RejectOverlap)
    }
}

impl ClefOttavaTimelineSpec {
    pub fn new(overlap_policy: OverlapPolicy) -> Self {
        Self {
            overlap_policy,
            clef_changes: BTreeMap::new(),
            ottava_spans: BTreeMap::new(),
            instrument_transposes: BTreeMap::new(),
        }
    }

    pub fn set_instrument_transpose(
        &mut self,
        staff_index: u8,
        semitones: i8,
    ) -> Result<(), ClefOttavaSpecError> {
        if !(-36..=36).contains(&semitones) {
            return Err(ClefOttavaSpecError::InstrumentTransposeOutOfRange { semitones });
        }
        self.instrument_transposes.insert(staff_index, semitones);
        Ok(())
    }

    pub fn instrument_transpose(&self, staff_index: u8) -> i8 {
        self.instrument_transposes
            .get(&staff_index)
            .copied()
            .unwrap_or(0)
    }

    pub fn insert_clef_change(
        &mut self,
        event: ClefChangeEvent,
    ) -> Result<(), ClefOttavaSpecError> {
        if !(40..=120).contains(&event.scale_percent) {
            return Err(ClefOttavaSpecError::InvalidClefScalePercent {
                scale_percent: event.scale_percent,
            });
        }
        let staff_map = self.clef_changes.entry(event.staff_index).or_default();
        if staff_map.contains_key(&event.tick) {
            return Err(ClefOttavaSpecError::DuplicateClefAtTick {
                staff_index: event.staff_index,
                tick: event.tick,
            });
        }
        staff_map.insert(event.tick, event);
        Ok(())
    }

    pub fn insert_ottava_span(&mut self, span: OttavaSpan) -> Result<(), ClefOttavaSpecError> {
        if span.end_tick <= span.start_tick {
            return Err(ClefOttavaSpecError::InvalidOttavaRange {
                span_id: span.id,
                start_tick: span.start_tick,
                end_tick: span.end_tick,
            });
        }
        for existing_map in self.ottava_spans.values() {
            if existing_map.contains_key(&span.id) {
                return Err(ClefOttavaSpecError::DuplicateOttavaId { span_id: span.id });
            }
        }
        let staff_map = self.ottava_spans.entry(span.staff_index).or_default();
        if self.overlap_policy == OverlapPolicy::RejectOverlap {
            for existing in staff_map.values() {
                if existing.overlaps(&span) {
                    return Err(ClefOttavaSpecError::OverlappingOttavaSpan {
                        staff_index: span.staff_index,
                        existing_id: existing.id,
                        new_id: span.id,
                    });
                }
            }
        }
        staff_map.insert(span.id, span);
        Ok(())
    }

    pub fn active_clef_at(&self, staff_index: u8, tick: u64) -> Option<&ClefChangeEvent> {
        let staff_map = self.clef_changes.get(&staff_index)?;
        staff_map.range(..=tick).next_back().map(|(_, event)| event)
    }

    pub fn clef_change_points_in_range(
        &self,
        staff_index: u8,
        start_tick: u64,
        end_tick: u64,
    ) -> Vec<&ClefChangeEvent> {
        if end_tick <= start_tick {
            return Vec::new();
        }
        match self.clef_changes.get(&staff_index) {
            Some(staff_map) => staff_map
                .range(start_tick..end_tick)
                .map(|(_, event)| event)
                .collect(),
            None => Vec::new(),
        }
    }

    fn is_ottava_cancelled_before_tick(&self, span: &OttavaSpan, tick: u64) -> bool {
        if tick <= span.start_tick {
            return false;
        }
        if let Some(staff_clefs) = self.clef_changes.get(&span.staff_index) {
            for (clef_tick, event) in staff_clefs.range((span.start_tick + 1)..=tick) {
                if *clef_tick < span.end_tick && event.cancel_active_ottava {
                    return true;
                }
            }
        }
        false
    }

    pub fn active_ottava_spans_at(
        &self,
        staff_index: u8,
        voice_index: Option<u8>,
        tick: u64,
    ) -> Vec<&OttavaSpan> {
        let mut active: Vec<&OttavaSpan> = match self.ottava_spans.get(&staff_index) {
            Some(staff_map) => staff_map
                .values()
                .filter(|span| {
                    span.contains_tick(tick)
                        && span.matches_voice(voice_index)
                        && !self.is_ottava_cancelled_before_tick(span, tick)
                })
                .collect(),
            None => return Vec::new(),
        };
        active.sort_by_key(|span| (std::cmp::Reverse(span.priority), span.start_tick, span.id));
        match self.overlap_policy {
            OverlapPolicy::HighestPriorityWins => {
                active.truncate(1);
                active
            }
            OverlapPolicy::RejectOverlap | OverlapPolicy::StackAdditive => active,
        }
    }

    pub fn effective_octave_shift_at(
        &self,
        staff_index: u8,
        voice_index: Option<u8>,
        tick: u64,
    ) -> Result<(ScoreClefType, Vec<OttavaKind>, i8, bool), ClefOttavaSpecError> {
        let active_clef = self
            .active_clef_at(staff_index, tick)
            .ok_or(ClefOttavaSpecError::MissingInitialClef { staff_index, tick })?;
        let spans = self.active_ottava_spans_at(staff_index, voice_index, tick);
        let mut total: i16 = i16::from(active_clef.clef.clef_octave_change());
        let mut kinds = Vec::with_capacity(spans.len());
        let mut loco_hint = false;
        for span in spans {
            total += i16::from(span.kind.sounding_octave_delta());
            kinds.push(span.kind);
            if span.show_loco_at_end {
                loco_hint = true;
            }
        }
        if !(-6..=6).contains(&total) {
            return Err(ClefOttavaSpecError::StackedOctaveShiftOverflow {
                staff_index,
                tick,
                total_octaves: total,
            });
        }
        Ok((active_clef.clef, kinds, total as i8, loco_hint))
    }

    pub fn map_written_to_sounding(
        &self,
        note_id: u64,
        staff_index: u8,
        voice_index: Option<u8>,
        tick: u64,
        written: WrittenPitch,
        prefer_flats: bool,
    ) -> Result<MappedPitchResult, ClefOttavaSpecError> {
        let (clef, kinds, total_octaves, loco_hint) =
            self.effective_octave_shift_at(staff_index, voice_index, tick)?;
        let inst_transpose = self.instrument_transpose(staff_index);
        let written_midi = written.midi_note()?;
        let semitone_delta = i16::from(total_octaves) * 12 + i16::from(inst_transpose);
        let sounding_pitch = if inst_transpose == 0 {
            written.shift_octaves(total_octaves)?
        } else {
            written.shift_semitones(semitone_delta, prefer_flats)?
        };
        let sounding_midi = sounding_pitch.midi_note()?;
        let staff_pos = clef.staff_line_position(written);
        let ledger_lines = clef.ledger_line_count(written);
        Ok(MappedPitchResult {
            note_id,
            staff_index,
            tick,
            active_clef: clef,
            written_pitch: written,
            sounding_pitch,
            written_midi,
            sounding_midi,
            written_staff_position: staff_pos,
            ledger_lines,
            applied_ottava_kinds: kinds,
            total_octave_shift: total_octaves,
            instrument_transpose_semitones: inst_transpose,
            requires_loco_hint: loco_hint,
        })
    }

    pub fn map_sounding_to_written(
        &self,
        note_id: u64,
        staff_index: u8,
        voice_index: Option<u8>,
        tick: u64,
        sounding: WrittenPitch,
        prefer_flats: bool,
    ) -> Result<MappedPitchResult, ClefOttavaSpecError> {
        let (clef, kinds, total_octaves, loco_hint) =
            self.effective_octave_shift_at(staff_index, voice_index, tick)?;
        let inst_transpose = self.instrument_transpose(staff_index);
        let sounding_midi = sounding.midi_note()?;
        let semitone_delta = -(i16::from(total_octaves) * 12 + i16::from(inst_transpose));
        let written_pitch = if inst_transpose == 0 {
            sounding.shift_octaves(-total_octaves)?
        } else {
            sounding.shift_semitones(semitone_delta, prefer_flats)?
        };
        let written_midi = written_pitch.midi_note()?;
        let staff_pos = clef.staff_line_position(written_pitch);
        let ledger_lines = clef.ledger_line_count(written_pitch);
        Ok(MappedPitchResult {
            note_id,
            staff_index,
            tick,
            active_clef: clef,
            written_pitch,
            sounding_pitch: sounding,
            written_midi,
            sounding_midi,
            written_staff_position: staff_pos,
            ledger_lines,
            applied_ottava_kinds: kinds,
            total_octave_shift: total_octaves,
            instrument_transpose_semitones: inst_transpose,
            requires_loco_hint: loco_hint,
        })
    }

    pub fn batch_map_notes(
        &self,
        queries: &[ScoreNoteQuery],
    ) -> Result<Vec<MappedPitchResult>, ClefOttavaSpecError> {
        let mut results = Vec::with_capacity(queries.len());
        for q in queries {
            let mapped = match q.direction {
                MappingDirection::WrittenToSounding => self.map_written_to_sounding(
                    q.note_id,
                    q.staff_index,
                    q.voice_index,
                    q.tick,
                    q.pitch,
                    q.prefer_flats,
                )?,
                MappingDirection::SoundingToWritten => self.map_sounding_to_written(
                    q.note_id,
                    q.staff_index,
                    q.voice_index,
                    q.tick,
                    q.pitch,
                    q.prefer_flats,
                )?,
            };
            results.push(mapped);
        }
        Ok(results)
    }

    pub fn compute_system_break_continuations(
        &self,
        staff_index: u8,
        system_break_ticks: &BTreeSet<u64>,
    ) -> Vec<OttavaContinuationSegment> {
        let mut segments = Vec::new();
        let staff_map = match self.ottava_spans.get(&staff_index) {
            Some(map) => map,
            None => return segments,
        };
        for span in staff_map.values() {
            let mut internal_breaks: Vec<u64> = system_break_ticks
                .range((span.start_tick + 1)..span.end_tick)
                .copied()
                .collect();
            if internal_breaks.is_empty() {
                segments.push(OttavaContinuationSegment {
                    span_id: span.id,
                    staff_index: span.staff_index,
                    kind: span.kind,
                    segment_start_tick: span.start_tick,
                    segment_end_tick: span.end_tick,
                    phase: OttavaSegmentPhase::Single,
                    show_bracket_hook_end: true,
                });
                continue;
            }
            internal_breaks.push(span.end_tick);
            let mut cursor = span.start_tick;
            let total_parts = internal_breaks.len();
            for (idx, next_tick) in internal_breaks.into_iter().enumerate() {
                let phase = if idx == 0 {
                    OttavaSegmentPhase::Start
                } else if idx + 1 == total_parts {
                    OttavaSegmentPhase::End
                } else {
                    OttavaSegmentPhase::Continue
                };
                segments.push(OttavaContinuationSegment {
                    span_id: span.id,
                    staff_index: span.staff_index,
                    kind: span.kind,
                    segment_start_tick: cursor,
                    segment_end_tick: next_tick,
                    phase,
                    show_bracket_hook_end: idx + 1 == total_parts,
                });
                cursor = next_tick;
            }
        }
        segments
    }

    pub fn suggest_clef_or_ottava(
        &self,
        staff_index: u8,
        notes: &[(u64, Option<u8>, WrittenPitch)],
        max_ledger_lines: u8,
    ) -> Result<Vec<ClefOrOttavaSuggestion>, ClefOttavaSpecError> {
        let mut suggestions = Vec::new();
        let mut run_start: Option<u64> = None;
        let mut run_end: u64 = 0;
        let mut run_peak: u8 = 0;
        let mut run_above = false;
        let mut run_count: usize = 0;

        for &(tick, voice, pitch) in notes {
            let (clef, _, _, _) = self.effective_octave_shift_at(staff_index, voice, tick)?;
            let pos = clef.staff_line_position(pitch);
            let ledgers = clef.ledger_line_count(pitch);
            if ledgers > max_ledger_lines {
                let is_above = pos > 9;
                match run_start {
                    Some(_) if run_above == is_above => {
                        run_end = tick;
                        run_peak = run_peak.max(ledgers);
                        run_count += 1;
                    }
                    Some(start) => {
                        if run_count >= 2 {
                            suggestions.push(build_suggestion(
                                staff_index,
                                clef,
                                start,
                                run_end,
                                run_peak,
                                run_above,
                            ));
                        }
                        run_start = Some(tick);
                        run_end = tick;
                        run_peak = ledgers;
                        run_above = is_above;
                        run_count = 1;
                    }
                    None => {
                        run_start = Some(tick);
                        run_end = tick;
                        run_peak = ledgers;
                        run_above = is_above;
                        run_count = 1;
                    }
                }
            } else if let Some(start) = run_start.take() {
                if run_count >= 2 {
                    suggestions.push(build_suggestion(
                        staff_index,
                        clef,
                        start,
                        run_end,
                        run_peak,
                        run_above,
                    ));
                }
                run_count = 0;
                run_peak = 0;
            }
        }

        if let Some(start) = run_start
            && run_count >= 2
            && let Some(active) = self.active_clef_at(staff_index, start)
        {
            suggestions.push(build_suggestion(
                staff_index,
                active.clef,
                start,
                run_end,
                run_peak,
                run_above,
            ));
        }
        Ok(suggestions)
    }

    pub fn validate_timeline(&self) -> Result<TimelineAuditReport, ClefOttavaSpecError> {
        let mut staves = BTreeSet::new();
        let mut clef_change_count = 0usize;
        let mut ottava_span_count = 0usize;
        let mut cancelled_ottava_count = 0usize;
        let mut max_abs_shift = 0u8;

        for (&staff_index, map) in &self.clef_changes {
            staves.insert(staff_index);
            clef_change_count += map.len();
            for event in map.values() {
                if !(40..=120).contains(&event.scale_percent) {
                    return Err(ClefOttavaSpecError::InvalidClefScalePercent {
                        scale_percent: event.scale_percent,
                    });
                }
            }
        }

        for (&staff_index, map) in &self.ottava_spans {
            staves.insert(staff_index);
            ottava_span_count += map.len();
            for span in map.values() {
                if span.end_tick <= span.start_tick {
                    return Err(ClefOttavaSpecError::InvalidOttavaRange {
                        span_id: span.id,
                        start_tick: span.start_tick,
                        end_tick: span.end_tick,
                    });
                }
                if self.is_ottava_cancelled_before_tick(span, span.end_tick - 1) {
                    cancelled_ottava_count += 1;
                }
                let (_, _, total_shift, _) =
                    self.effective_octave_shift_at(staff_index, span.voice_index, span.start_tick)?;
                let abs_shift = total_shift.unsigned_abs();
                if abs_shift > max_abs_shift {
                    max_abs_shift = abs_shift;
                }
            }
        }

        Ok(TimelineAuditReport {
            staff_count: staves.len(),
            clef_change_count,
            ottava_span_count,
            cancelled_ottava_count,
            max_abs_stacked_octave_shift: max_abs_shift,
            overlap_policy: self.overlap_policy,
        })
    }

    pub fn deterministic_digest(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let policy_byte = match self.overlap_policy {
            OverlapPolicy::RejectOverlap => 1u8,
            OverlapPolicy::HighestPriorityWins => 2u8,
            OverlapPolicy::StackAdditive => 3u8,
        };
        hash = fnv1a_byte(hash, policy_byte);
        for (&staff, &transpose) in &self.instrument_transposes {
            hash = fnv1a_byte(hash, staff);
            hash = fnv1a_byte(hash, transpose as u8);
        }
        for (&staff, map) in &self.clef_changes {
            hash = fnv1a_byte(hash, staff);
            for (&tick, event) in map {
                hash = fnv1a_u64(hash, tick);
                hash = fnv1a_u64(hash, event.id);
                let (sign, line, oct) = event.clef.musicxml_sign_line_octave();
                for b in sign.as_bytes() {
                    hash = fnv1a_byte(hash, *b);
                }
                hash = fnv1a_byte(hash, line);
                hash = fnv1a_byte(hash, oct as u8);
                hash = fnv1a_byte(hash, event.scale_percent);
                hash = fnv1a_byte(hash, u8::from(event.cancel_active_ottava));
            }
        }
        for (&staff, map) in &self.ottava_spans {
            hash = fnv1a_byte(hash, staff);
            for (&id, span) in map {
                hash = fnv1a_u64(hash, id);
                hash = fnv1a_u64(hash, span.start_tick);
                hash = fnv1a_u64(hash, span.end_tick);
                hash = fnv1a_byte(hash, span.kind.sounding_octave_delta() as u8);
                hash = fnv1a_byte(hash, u8::from(span.show_loco_at_end));
            }
        }
        hash
    }
}

fn build_suggestion(
    staff_index: u8,
    current_clef: ScoreClefType,
    start_tick: u64,
    end_tick: u64,
    peak_ledger_lines: u8,
    above: bool,
) -> ClefOrOttavaSuggestion {
    let (action, reason) = if above {
        match current_clef {
            ScoreClefType::Bass => (
                SuggestionAction::SwitchClef(ScoreClefType::Treble),
                format!("连续音符上加线达到 {peak_ledger_lines} 线，建议切换为高音谱号"),
            ),
            _ if peak_ledger_lines >= 5 => (
                SuggestionAction::ApplyOttava(OttavaKind::QuindicesimaAlta15ma),
                format!("连续高音上加线达到 {peak_ledger_lines} 线，建议启用 15ma 记号"),
            ),
            _ => (
                SuggestionAction::ApplyOttava(OttavaKind::OttavaAlta8va),
                format!("连续高音上加线达到 {peak_ledger_lines} 线，建议启用 8va 记号"),
            ),
        }
    } else {
        match current_clef {
            ScoreClefType::Treble => (
                SuggestionAction::SwitchClef(ScoreClefType::Bass),
                format!("连续音符下加线达到 {peak_ledger_lines} 线，建议切换为低音谱号"),
            ),
            _ if peak_ledger_lines >= 5 => (
                SuggestionAction::ApplyOttava(OttavaKind::QuindicesimaBassa15mb),
                format!("连续低音下加线达到 {peak_ledger_lines} 线，建议启用 15mb 记号"),
            ),
            _ => (
                SuggestionAction::ApplyOttava(OttavaKind::OttavaBassa8vb),
                format!("连续低音下加线达到 {peak_ledger_lines} 线，建议启用 8vb 记号"),
            ),
        }
    };
    ClefOrOttavaSuggestion {
        staff_index,
        start_tick,
        end_tick,
        peak_ledger_lines,
        action,
        reason,
    }
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;
