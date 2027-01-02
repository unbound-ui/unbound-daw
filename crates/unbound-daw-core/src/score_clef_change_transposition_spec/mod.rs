use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    TrebleOctaveUp,
    TrebleOctaveDown,
    BassOctaveUp,
    BassOctaveDown,
}

impl ClefKind {
    pub fn all() -> [ClefKind; 8] {
        [
            ClefKind::Treble,
            ClefKind::Bass,
            ClefKind::Alto,
            ClefKind::Tenor,
            ClefKind::TrebleOctaveUp,
            ClefKind::TrebleOctaveDown,
            ClefKind::BassOctaveUp,
            ClefKind::BassOctaveDown,
        ]
    }

    pub fn base_clef(self) -> ClefKind {
        match self {
            ClefKind::Treble | ClefKind::TrebleOctaveUp | ClefKind::TrebleOctaveDown => {
                ClefKind::Treble
            }
            ClefKind::Bass | ClefKind::BassOctaveUp | ClefKind::BassOctaveDown => ClefKind::Bass,
            ClefKind::Alto => ClefKind::Alto,
            ClefKind::Tenor => ClefKind::Tenor,
        }
    }

    pub fn octave_shift(self) -> i8 {
        match self {
            ClefKind::Treble | ClefKind::Bass | ClefKind::Alto | ClefKind::Tenor => 0,
            ClefKind::TrebleOctaveUp | ClefKind::BassOctaveUp => 1,
            ClefKind::TrebleOctaveDown | ClefKind::BassOctaveDown => -1,
        }
    }

    pub fn is_transposing(self) -> bool {
        self.octave_shift() != 0
    }

    pub fn anchor_line(self) -> u8 {
        match self.base_clef() {
            ClefKind::Treble => 2,
            ClefKind::Bass => 4,
            ClefKind::Alto => 3,
            ClefKind::Tenor => 4,
            _ => 2,
        }
    }

    pub fn anchor_step_from_bottom(self) -> i32 {
        i32::from(self.anchor_line() - 1) * 2
    }

    pub fn anchor_written_diatonic_step(self) -> i32 {
        match self.base_clef() {
            ClefKind::Treble => 4 * 7 + 4,
            ClefKind::Bass => 3 * 7 + 3,
            ClefKind::Alto | ClefKind::Tenor => 4 * 7,
            _ => 4 * 7 + 4,
        }
    }

    pub fn anchor_diatonic_step(self) -> i32 {
        self.anchor_written_diatonic_step() + i32::from(self.octave_shift()) * 7
    }

    pub fn bottom_line_diatonic_step(self) -> i32 {
        self.anchor_diatonic_step() - self.anchor_step_from_bottom()
    }

    pub fn bottom_line_written_diatonic_step(self) -> i32 {
        self.anchor_written_diatonic_step() - self.anchor_step_from_bottom()
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            ClefKind::Treble => "高音谱号",
            ClefKind::Bass => "低音谱号",
            ClefKind::Alto => "中音谱号",
            ClefKind::Tenor => "次中音谱号",
            ClefKind::TrebleOctaveUp => "高音上移八度谱号",
            ClefKind::TrebleOctaveDown => "高音下移八度谱号",
            ClefKind::BassOctaveUp => "低音上移八度谱号",
            ClefKind::BassOctaveDown => "低音下移八度谱号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicNote {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicNote {
    pub fn step_index(self) -> i32 {
        match self {
            DiatonicNote::C => 0,
            DiatonicNote::D => 1,
            DiatonicNote::E => 2,
            DiatonicNote::F => 3,
            DiatonicNote::G => 4,
            DiatonicNote::A => 5,
            DiatonicNote::B => 6,
        }
    }

    pub fn semitone_offset(self) -> i32 {
        match self {
            DiatonicNote::C => 0,
            DiatonicNote::D => 2,
            DiatonicNote::E => 4,
            DiatonicNote::F => 5,
            DiatonicNote::G => 7,
            DiatonicNote::A => 9,
            DiatonicNote::B => 11,
        }
    }

    pub fn from_step_index(index: i32) -> Result<DiatonicNote, ClefSpecError> {
        match index {
            0 => Ok(DiatonicNote::C),
            1 => Ok(DiatonicNote::D),
            2 => Ok(DiatonicNote::E),
            3 => Ok(DiatonicNote::F),
            4 => Ok(DiatonicNote::G),
            5 => Ok(DiatonicNote::A),
            6 => Ok(DiatonicNote::B),
            _ => Err(ClefSpecError::InvalidDiatonicStep { step: index }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiatonicPitch {
    pub note: DiatonicNote,
    pub octave: i8,
    pub alteration: i8,
}

impl DiatonicPitch {
    pub fn new(note: DiatonicNote, octave: i8, alteration: i8) -> Result<Self, ClefSpecError> {
        if !(-1..=10).contains(&octave) {
            return Err(ClefSpecError::InvalidOctave { octave });
        }
        if !(-2..=2).contains(&alteration) {
            return Err(ClefSpecError::InvalidAlteration { alteration });
        }
        Ok(Self {
            note,
            octave,
            alteration,
        })
    }

    pub fn diatonic_step(self) -> i32 {
        i32::from(self.octave) * 7 + self.note.step_index()
    }

    pub fn from_diatonic_step(step: i32, alteration: i8) -> Result<Self, ClefSpecError> {
        let octave_i32 = step.div_euclid(7);
        let note_index = step.rem_euclid(7);
        let octave =
            i8::try_from(octave_i32).map_err(|_| ClefSpecError::InvalidDiatonicStep { step })?;
        let note = DiatonicNote::from_step_index(note_index)?;
        Self::new(note, octave, alteration)
    }

    pub fn midi_note(self) -> Result<u8, ClefSpecError> {
        let raw = (i32::from(self.octave) + 1) * 12
            + self.note.semitone_offset()
            + i32::from(self.alteration);
        if !(0..=127).contains(&raw) {
            return Err(ClefSpecError::MidiOutOfRange { value: raw });
        }
        u8::try_from(raw).map_err(|_| ClefSpecError::MidiOutOfRange { value: raw })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StaffPosition {
    pub step_from_bottom_line: i32,
}

impl StaffPosition {
    pub fn is_on_line(self) -> bool {
        self.step_from_bottom_line.rem_euclid(2) == 0
    }

    pub fn line_number(self) -> Option<u8> {
        if self.is_on_line() && (0..=8).contains(&self.step_from_bottom_line) {
            u8::try_from(self.step_from_bottom_line / 2 + 1).ok()
        } else {
            None
        }
    }

    pub fn ledger_line_count(self) -> u8 {
        let count = if self.step_from_bottom_line <= -2 {
            (-self.step_from_bottom_line) / 2
        } else if self.step_from_bottom_line >= 10 {
            (self.step_from_bottom_line - 8) / 2
        } else {
            0
        };
        u8::try_from(count).unwrap_or(u8::MAX)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StaffPositionRemap {
    pub pitch: DiatonicPitch,
    pub from_clef: ClefKind,
    pub to_clef: ClefKind,
    pub old_position: StaffPosition,
    pub new_position: StaffPosition,
    pub step_delta: i32,
    pub ledger_delta: i8,
}

pub fn pitch_to_staff_position(clef: ClefKind, pitch: DiatonicPitch) -> StaffPosition {
    StaffPosition {
        step_from_bottom_line: pitch.diatonic_step() - clef.bottom_line_diatonic_step(),
    }
}

pub fn staff_position_to_pitch(
    clef: ClefKind,
    position: StaffPosition,
    alteration: i8,
) -> Result<DiatonicPitch, ClefSpecError> {
    let step = clef.bottom_line_diatonic_step() + position.step_from_bottom_line;
    DiatonicPitch::from_diatonic_step(step, alteration)
}

pub fn written_pitch_to_sounding_pitch(
    clef: ClefKind,
    written: DiatonicPitch,
) -> Result<DiatonicPitch, ClefSpecError> {
    let shifted_step = written.diatonic_step() + i32::from(clef.octave_shift()) * 7;
    DiatonicPitch::from_diatonic_step(shifted_step, written.alteration)
}

pub fn sounding_pitch_to_written_pitch(
    clef: ClefKind,
    sounding: DiatonicPitch,
) -> Result<DiatonicPitch, ClefSpecError> {
    let shifted_step = sounding.diatonic_step() - i32::from(clef.octave_shift()) * 7;
    DiatonicPitch::from_diatonic_step(shifted_step, sounding.alteration)
}

pub fn remap_staff_position_for_clef_change(
    from_clef: ClefKind,
    to_clef: ClefKind,
    pitch: DiatonicPitch,
) -> StaffPositionRemap {
    let old_position = pitch_to_staff_position(from_clef, pitch);
    let new_position = pitch_to_staff_position(to_clef, pitch);
    let old_ledger = i16::from(old_position.ledger_line_count());
    let new_ledger = i16::from(new_position.ledger_line_count());
    let ledger_delta = i8::try_from(new_ledger - old_ledger).unwrap_or(0);
    StaffPositionRemap {
        pitch,
        from_clef,
        to_clef,
        old_position,
        new_position,
        step_delta: new_position.step_from_bottom_line - old_position.step_from_bottom_line,
        ledger_delta,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClefRecommendation {
    pub clef: ClefKind,
    pub total_ledger_lines: u32,
    pub max_ledger_lines: u8,
}

pub fn recommend_clef_for_range(
    min_pitch: DiatonicPitch,
    max_pitch: DiatonicPitch,
) -> Result<ClefRecommendation, ClefSpecError> {
    if min_pitch.diatonic_step() > max_pitch.diatonic_step() {
        return Err(ClefSpecError::InvalidPitchRange {
            min_step: min_pitch.diatonic_step(),
            max_step: max_pitch.diatonic_step(),
        });
    }
    let min_step = min_pitch.diatonic_step();
    let max_step = max_pitch.diatonic_step();
    let mut best: Option<ClefRecommendation> = None;
    for clef in ClefKind::all() {
        let mut total: u32 = 0;
        let mut peak: u8 = 0;
        for step in min_step..=max_step {
            let pos = StaffPosition {
                step_from_bottom_line: step - clef.bottom_line_diatonic_step(),
            };
            let ledger = pos.ledger_line_count();
            total = total.saturating_add(u32::from(ledger));
            if ledger > peak {
                peak = ledger;
            }
        }
        let candidate = ClefRecommendation {
            clef,
            total_ledger_lines: total,
            max_ledger_lines: peak,
        };
        let replace = match best {
            None => true,
            Some(current) => {
                (candidate.total_ledger_lines, candidate.max_ledger_lines)
                    < (current.total_ledger_lines, current.max_ledger_lines)
            }
        };
        if replace {
            best = Some(candidate);
        }
    }
    best.ok_or(ClefSpecError::EmptyClefCatalog)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeasureTick {
    pub measure: u32,
    pub tick_in_measure: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefChangePlacement {
    MeasureStart,
    MidMeasure,
    CourtesyEndOfMeasure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClefChangeEvent {
    pub staff_id: u32,
    pub position: MeasureTick,
    pub measure_length_ticks: u32,
    pub clef: ClefKind,
    pub placement: ClefChangePlacement,
    pub scale_percent: u8,
    pub is_courtesy: bool,
    pub target_measure: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClefTransitionSummary {
    pub position: MeasureTick,
    pub from_clef: ClefKind,
    pub to_clef: ClefKind,
    pub placement: ClefChangePlacement,
    pub octave_shift_delta: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefTimelineReport {
    pub staff_count: usize,
    pub effective_change_count: usize,
    pub courtesy_clef_count: usize,
    pub final_clefs: BTreeMap<u32, ClefKind>,
    pub changes_by_staff: BTreeMap<u32, Vec<ClefTransitionSummary>>,
    pub verified_courtesy_measures: BTreeSet<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClefSpecError {
    InvalidDiatonicStep {
        step: i32,
    },
    InvalidOctave {
        octave: i8,
    },
    InvalidAlteration {
        alteration: i8,
    },
    MidiOutOfRange {
        value: i32,
    },
    InvalidPitchRange {
        min_step: i32,
        max_step: i32,
    },
    EmptyClefCatalog,
    UnknownStaff {
        staff_id: u32,
    },
    InvalidMeasureNumber {
        measure: u32,
    },
    ZeroMeasureLength {
        staff_id: u32,
        measure: u32,
    },
    InvalidScalePercent {
        staff_id: u32,
        measure: u32,
        scale_percent: u8,
    },
    InvalidPlacementTick {
        staff_id: u32,
        measure: u32,
        tick: u32,
        measure_length_ticks: u32,
        placement: ClefChangePlacement,
    },
    CourtesyFlagMismatch {
        staff_id: u32,
        measure: u32,
        placement: ClefChangePlacement,
        is_courtesy: bool,
    },
    InvalidCourtesyTarget {
        staff_id: u32,
        measure: u32,
        expected_measure: u32,
        actual_measure: Option<u32>,
    },
    UnexpectedTargetMeasure {
        staff_id: u32,
        measure: u32,
    },
    DuplicateClefEvent {
        staff_id: u32,
        measure: u32,
        tick: u32,
        placement: ClefChangePlacement,
    },
    RedundantClefChange {
        staff_id: u32,
        measure: u32,
        tick: u32,
        clef: ClefKind,
    },
    CourtesyClefTargetMismatch {
        staff_id: u32,
        courtesy_measure: u32,
        courtesy_clef: ClefKind,
        next_measure_clef: Option<ClefKind>,
    },
    MissingCourtesyClefAtSystemBreak {
        staff_id: u32,
        system_end_measure: u32,
        next_measure: u32,
        expected_clef: ClefKind,
    },
}

impl fmt::Display for ClefSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClefSpecError::InvalidDiatonicStep { step } => {
                write!(f, "无效的音级索引：{}", step)
            }
            ClefSpecError::InvalidOctave { octave } => {
                write!(f, "无效的八度值：{}，允许范围为 -1..=10", octave)
            }
            ClefSpecError::InvalidAlteration { alteration } => {
                write!(f, "无效的变音记号偏移：{}，允许范围为 -2..=2", alteration)
            }
            ClefSpecError::MidiOutOfRange { value } => {
                write!(f, "MIDI 音高超出范围：{}，允许范围为 0..=127", value)
            }
            ClefSpecError::InvalidPitchRange { min_step, max_step } => {
                write!(
                    f,
                    "无效的音域范围：最低音级 {} 高于最高音级 {}",
                    min_step, max_step
                )
            }
            ClefSpecError::EmptyClefCatalog => {
                write!(f, "谱号目录为空，无法推荐谱号")
            }
            ClefSpecError::UnknownStaff { staff_id } => {
                write!(f, "未注册的谱表编号：{}", staff_id)
            }
            ClefSpecError::InvalidMeasureNumber { measure } => {
                write!(f, "无效的小节号：{}，必须从 1 开始", measure)
            }
            ClefSpecError::ZeroMeasureLength { staff_id, measure } => {
                write!(f, "谱表 {} 第 {} 小节长度不能为 0 刻", staff_id, measure)
            }
            ClefSpecError::InvalidScalePercent {
                staff_id,
                measure,
                scale_percent,
            } => {
                write!(
                    f,
                    "谱表 {} 第 {} 小节谱号缩放比例 {}% 无效，允许范围为 50..=100",
                    staff_id, measure, scale_percent
                )
            }
            ClefSpecError::InvalidPlacementTick {
                staff_id,
                measure,
                tick,
                measure_length_ticks,
                placement,
            } => {
                write!(
                    f,
                    "谱表 {} 第 {} 小节谱号位置 {:?} 的刻值 {} 与小节长度 {} 不匹配",
                    staff_id, measure, placement, tick, measure_length_ticks
                )
            }
            ClefSpecError::CourtesyFlagMismatch {
                staff_id,
                measure,
                placement,
                is_courtesy,
            } => {
                write!(
                    f,
                    "谱表 {} 第 {} 小节谱号位置 {:?} 与预告标记 {} 不一致",
                    staff_id, measure, placement, is_courtesy
                )
            }
            ClefSpecError::InvalidCourtesyTarget {
                staff_id,
                measure,
                expected_measure,
                actual_measure,
            } => {
                write!(
                    f,
                    "谱表 {} 第 {} 小节末预告谱号目标小节应为 {}，实际为 {:?}",
                    staff_id, measure, expected_measure, actual_measure
                )
            }
            ClefSpecError::UnexpectedTargetMeasure { staff_id, measure } => {
                write!(
                    f,
                    "谱表 {} 第 {} 小节非预告谱号不应指定目标小节",
                    staff_id, measure
                )
            }
            ClefSpecError::DuplicateClefEvent {
                staff_id,
                measure,
                tick,
                placement,
            } => {
                write!(
                    f,
                    "谱表 {} 第 {} 小节第 {} 刻存在重复谱号事件（{:?}）",
                    staff_id, measure, tick, placement
                )
            }
            ClefSpecError::RedundantClefChange {
                staff_id,
                measure,
                tick,
                clef,
            } => {
                write!(
                    f,
                    "谱表 {} 第 {} 小节第 {} 刻存在冗余谱号切换：与当前 {} 相同",
                    staff_id,
                    measure,
                    tick,
                    clef.display_name_zh()
                )
            }
            ClefSpecError::CourtesyClefTargetMismatch {
                staff_id,
                courtesy_measure,
                courtesy_clef,
                next_measure_clef,
            } => {
                write!(
                    f,
                    "谱表 {} 第 {} 小节末预告谱号为 {}，但下一小节首有效谱号为 {:?}",
                    staff_id,
                    courtesy_measure,
                    courtesy_clef.display_name_zh(),
                    next_measure_clef.map(ClefKind::display_name_zh)
                )
            }
            ClefSpecError::MissingCourtesyClefAtSystemBreak {
                staff_id,
                system_end_measure,
                next_measure,
                expected_clef,
            } => {
                write!(
                    f,
                    "谱表 {} 在系统换行处（第 {} 小节末 -> 第 {} 小节首）缺少 {} 预告谱号",
                    staff_id,
                    system_end_measure,
                    next_measure,
                    expected_clef.display_name_zh()
                )
            }
        }
    }
}

impl Error for ClefSpecError {}

fn validate_event_shape(event: &ClefChangeEvent) -> Result<(), ClefSpecError> {
    if event.position.measure == 0 {
        return Err(ClefSpecError::InvalidMeasureNumber { measure: 0 });
    }
    if event.measure_length_ticks == 0 {
        return Err(ClefSpecError::ZeroMeasureLength {
            staff_id: event.staff_id,
            measure: event.position.measure,
        });
    }
    if !(50..=100).contains(&event.scale_percent) {
        return Err(ClefSpecError::InvalidScalePercent {
            staff_id: event.staff_id,
            measure: event.position.measure,
            scale_percent: event.scale_percent,
        });
    }
    match event.placement {
        ClefChangePlacement::MeasureStart => {
            if event.position.tick_in_measure != 0 {
                return Err(ClefSpecError::InvalidPlacementTick {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                    tick: event.position.tick_in_measure,
                    measure_length_ticks: event.measure_length_ticks,
                    placement: event.placement,
                });
            }
            if event.is_courtesy {
                return Err(ClefSpecError::CourtesyFlagMismatch {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                    placement: event.placement,
                    is_courtesy: event.is_courtesy,
                });
            }
            if event.target_measure.is_some() {
                return Err(ClefSpecError::UnexpectedTargetMeasure {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                });
            }
        }
        ClefChangePlacement::MidMeasure => {
            if event.position.tick_in_measure == 0
                || event.position.tick_in_measure >= event.measure_length_ticks
            {
                return Err(ClefSpecError::InvalidPlacementTick {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                    tick: event.position.tick_in_measure,
                    measure_length_ticks: event.measure_length_ticks,
                    placement: event.placement,
                });
            }
            if event.is_courtesy {
                return Err(ClefSpecError::CourtesyFlagMismatch {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                    placement: event.placement,
                    is_courtesy: event.is_courtesy,
                });
            }
            if event.target_measure.is_some() {
                return Err(ClefSpecError::UnexpectedTargetMeasure {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                });
            }
        }
        ClefChangePlacement::CourtesyEndOfMeasure => {
            if event.position.tick_in_measure != event.measure_length_ticks {
                return Err(ClefSpecError::InvalidPlacementTick {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                    tick: event.position.tick_in_measure,
                    measure_length_ticks: event.measure_length_ticks,
                    placement: event.placement,
                });
            }
            if !event.is_courtesy {
                return Err(ClefSpecError::CourtesyFlagMismatch {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                    placement: event.placement,
                    is_courtesy: event.is_courtesy,
                });
            }
            let expected = event.position.measure.saturating_add(1);
            if event.target_measure != Some(expected) {
                return Err(ClefSpecError::InvalidCourtesyTarget {
                    staff_id: event.staff_id,
                    measure: event.position.measure,
                    expected_measure: expected,
                    actual_measure: event.target_measure,
                });
            }
        }
    }
    Ok(())
}

pub fn validate_clef_timeline(
    initial_clefs: &BTreeMap<u32, ClefKind>,
    events: &[ClefChangeEvent],
    system_end_measures: &BTreeSet<u32>,
) -> Result<ClefTimelineReport, ClefSpecError> {
    let mut seen_slots: BTreeSet<(u32, u32, u32, ClefChangePlacement)> = BTreeSet::new();
    let mut effective_by_staff: BTreeMap<u32, Vec<ClefChangeEvent>> = BTreeMap::new();
    let mut courtesy_by_staff: BTreeMap<u32, BTreeMap<u32, ClefChangeEvent>> = BTreeMap::new();

    for event in events {
        if !initial_clefs.contains_key(&event.staff_id) {
            return Err(ClefSpecError::UnknownStaff {
                staff_id: event.staff_id,
            });
        }
        validate_event_shape(event)?;
        let slot = (
            event.staff_id,
            event.position.measure,
            event.position.tick_in_measure,
            event.placement,
        );
        if !seen_slots.insert(slot) {
            return Err(ClefSpecError::DuplicateClefEvent {
                staff_id: event.staff_id,
                measure: event.position.measure,
                tick: event.position.tick_in_measure,
                placement: event.placement,
            });
        }
        match event.placement {
            ClefChangePlacement::MeasureStart | ClefChangePlacement::MidMeasure => {
                effective_by_staff
                    .entry(event.staff_id)
                    .or_default()
                    .push(*event);
            }
            ClefChangePlacement::CourtesyEndOfMeasure => {
                courtesy_by_staff
                    .entry(event.staff_id)
                    .or_default()
                    .insert(event.position.measure, *event);
            }
        }
    }

    let mut final_clefs: BTreeMap<u32, ClefKind> = BTreeMap::new();
    let mut changes_by_staff: BTreeMap<u32, Vec<ClefTransitionSummary>> = BTreeMap::new();
    let mut verified_courtesy_measures: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut effective_change_count: usize = 0;
    let mut courtesy_clef_count: usize = 0;

    for (&staff_id, &initial_clef) in initial_clefs {
        let mut current = initial_clef;
        let mut measure_start_clefs: BTreeMap<u32, ClefKind> = BTreeMap::new();
        let mut staff_transitions: Vec<ClefTransitionSummary> = Vec::new();
        let mut sorted_events = effective_by_staff.remove(&staff_id).unwrap_or_default();
        sorted_events.sort_by_key(|item| (item.position.measure, item.position.tick_in_measure));

        for event in &sorted_events {
            if event.clef == current {
                return Err(ClefSpecError::RedundantClefChange {
                    staff_id,
                    measure: event.position.measure,
                    tick: event.position.tick_in_measure,
                    clef: event.clef,
                });
            }
            let transition = ClefTransitionSummary {
                position: event.position,
                from_clef: current,
                to_clef: event.clef,
                placement: event.placement,
                octave_shift_delta: event.clef.octave_shift() - current.octave_shift(),
            };
            staff_transitions.push(transition);
            current = event.clef;
            if event.placement == ClefChangePlacement::MeasureStart {
                measure_start_clefs.insert(event.position.measure, event.clef);
            }
            effective_change_count = effective_change_count.saturating_add(1);
        }

        if let Some(courtesy_map) = courtesy_by_staff.get(&staff_id) {
            for (&courtesy_measure, event) in courtesy_map {
                let next_measure = courtesy_measure.saturating_add(1);
                let next_clef = measure_start_clefs.get(&next_measure).copied();
                if next_clef != Some(event.clef) {
                    return Err(ClefSpecError::CourtesyClefTargetMismatch {
                        staff_id,
                        courtesy_measure,
                        courtesy_clef: event.clef,
                        next_measure_clef: next_clef,
                    });
                }
                verified_courtesy_measures.insert((staff_id, courtesy_measure));
                courtesy_clef_count = courtesy_clef_count.saturating_add(1);
            }
        }

        for (&measure, &target_clef) in &measure_start_clefs {
            if measure > 1 {
                let prev_measure = measure - 1;
                if system_end_measures.contains(&prev_measure) {
                    let has_matching = courtesy_by_staff
                        .get(&staff_id)
                        .and_then(|map| map.get(&prev_measure))
                        .map(|event| event.clef == target_clef)
                        .unwrap_or(false);
                    if !has_matching {
                        return Err(ClefSpecError::MissingCourtesyClefAtSystemBreak {
                            staff_id,
                            system_end_measure: prev_measure,
                            next_measure: measure,
                            expected_clef: target_clef,
                        });
                    }
                }
            }
        }

        final_clefs.insert(staff_id, current);
        changes_by_staff.insert(staff_id, staff_transitions);
    }

    Ok(ClefTimelineReport {
        staff_count: initial_clefs.len(),
        effective_change_count,
        courtesy_clef_count,
        final_clefs,
        changes_by_staff,
        verified_courtesy_measures,
    })
}

pub fn effective_clef_at(
    initial_clefs: &BTreeMap<u32, ClefKind>,
    events: &[ClefChangeEvent],
    staff_id: u32,
    position: MeasureTick,
) -> Result<ClefKind, ClefSpecError> {
    let initial = initial_clefs
        .get(&staff_id)
        .copied()
        .ok_or(ClefSpecError::UnknownStaff { staff_id })?;
    let mut matching: Vec<&ClefChangeEvent> = events
        .iter()
        .filter(|event| {
            event.staff_id == staff_id
                && matches!(
                    event.placement,
                    ClefChangePlacement::MeasureStart | ClefChangePlacement::MidMeasure
                )
                && event.position <= position
        })
        .collect();
    matching.sort_by_key(|item| (item.position.measure, item.position.tick_in_measure));
    Ok(matching.last().map(|item| item.clef).unwrap_or(initial))
}

#[cfg(test)]
mod tests;
