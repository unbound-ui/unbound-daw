use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MAX_MIDI_PITCH: u8 = 127;
const MIN_STRINGS: usize = 1;
const MAX_STRINGS: usize = 12;
const MIN_FRET_COUNT: u8 = 12;
const MAX_FRET_COUNT: u8 = 36;
const MAX_HAND_SPAN_LIMIT: u8 = 7;
const MAX_BEND_QUARTER_TONES: u8 = 8;
const MAX_LEGATO_FRET_SPAN: u8 = 7;
const MAX_CANDIDATES_PER_EVENT: usize = 128;
const SOFT_TECHNIQUE_VIOLATION_PENALTY: u64 = 5_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TablatureSpecError {
    InvalidStringCount {
        count: usize,
    },
    DuplicateStringNumber {
        string_number: u8,
    },
    InvalidStringNumber {
        string_number: u8,
        max_strings: usize,
    },
    NonContiguousStringNumbers {
        missing_number: u8,
    },
    InvalidMidiPitch {
        midi_pitch: u8,
    },
    InvalidFretCount {
        string_number: u8,
        max_fret: u8,
    },
    InvalidCapoFret {
        capo_fret: u8,
        min_string_max_fret: u8,
    },
    EmptyPartialCapoStrings,
    CapoPitchOverflow {
        string_number: u8,
        open_midi: u8,
        capo_fret: u8,
    },
    InvalidHandSpan {
        span: u8,
    },
    CustomPresetRequiresExplicitStrings,
    EmptyEventSequence,
    EmptyEventNotes {
        event_id: u32,
    },
    DuplicateEventId {
        event_id: u32,
    },
    DuplicateNoteId {
        note_id: u32,
    },
    NonMonotonicTick {
        event_id: u32,
        prev_tick: u64,
        current_tick: u64,
    },
    TooManySimultaneousNotes {
        event_id: u32,
        note_count: usize,
        string_count: usize,
    },
    NoteOutOfRange {
        event_id: u32,
        note_id: u32,
        midi_pitch: u8,
        lowest: u8,
        highest: u8,
    },
    PreferredStringCannotPlayPitch {
        event_id: u32,
        note_id: u32,
        string_number: u8,
        midi_pitch: u8,
    },
    NoFeasibleVoicing {
        event_id: u32,
        reason: String,
    },
    NoFeasibleSequenceTransition {
        event_id: u32,
        reason: String,
    },
    InvalidTechniqueRule {
        event_id: u32,
        note_id: u32,
        reason: String,
    },
}

impl Display for TablatureSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStringCount { count } => {
                write!(
                    f,
                    "弦数无效：当前为 {} 根弦，允许范围为 {} 至 {} 根弦",
                    count, MIN_STRINGS, MAX_STRINGS
                )
            }
            Self::DuplicateStringNumber { string_number } => {
                write!(f, "弦号重复：第 {} 弦被重复定义", string_number)
            }
            Self::InvalidStringNumber {
                string_number,
                max_strings,
            } => {
                write!(
                    f,
                    "弦号越界：第 {} 弦超出有效范围 1 至 {}",
                    string_number, max_strings
                )
            }
            Self::NonContiguousStringNumbers { missing_number } => {
                write!(f, "弦号不连续：缺少第 {} 弦的定义", missing_number)
            }
            Self::InvalidMidiPitch { midi_pitch } => {
                write!(
                    f,
                    "音高越界：MIDI 音高 {} 超出允许上限 {}",
                    midi_pitch, MAX_MIDI_PITCH
                )
            }
            Self::InvalidFretCount {
                string_number,
                max_fret,
            } => {
                write!(
                    f,
                    "第 {} 弦品数无效：当前为 {} 品，允许范围为 {} 至 {} 品",
                    string_number, max_fret, MIN_FRET_COUNT, MAX_FRET_COUNT
                )
            }
            Self::InvalidCapoFret {
                capo_fret,
                min_string_max_fret,
            } => {
                write!(
                    f,
                    "变调夹品位无效：当前为第 {} 品，必须大于 0 且严格小于最小可用总品数 {}",
                    capo_fret, min_string_max_fret
                )
            }
            Self::EmptyPartialCapoStrings => {
                write!(f, "部分变调夹覆盖弦集合不能为空")
            }
            Self::CapoPitchOverflow {
                string_number,
                open_midi,
                capo_fret,
            } => {
                write!(
                    f,
                    "变调夹音高溢出：第 {} 弦空弦 MIDI {} 叠加第 {} 品后超过上限 {}",
                    string_number, open_midi, capo_fret, MAX_MIDI_PITCH
                )
            }
            Self::InvalidHandSpan { span } => {
                write!(
                    f,
                    "手型品位跨度无效：当前为 {} 品，允许范围为 1 至 {} 品",
                    span, MAX_HAND_SPAN_LIMIT
                )
            }
            Self::CustomPresetRequiresExplicitStrings => {
                write!(f, "自定义定弦预设必须显式提供各弦音高配置")
            }
            Self::EmptyEventSequence => {
                write!(f, "输入音符事件序列不能为空")
            }
            Self::EmptyEventNotes { event_id } => {
                write!(f, "事件 {} 不包含任何音符", event_id)
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "事件编号重复：事件 {} 出现多次", event_id)
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "音符编号重复：音符 {} 出现多次", note_id)
            }
            Self::NonMonotonicTick {
                event_id,
                prev_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "事件 {} 时间戳倒退：当前节拍刻 {} 小于前一事件 {}",
                    event_id, current_tick, prev_tick
                )
            }
            Self::TooManySimultaneousNotes {
                event_id,
                note_count,
                string_count,
            } => {
                write!(
                    f,
                    "事件 {} 同时发声音符数为 {}，超过乐器总弦数 {}",
                    event_id, note_count, string_count
                )
            }
            Self::NoteOutOfRange {
                event_id,
                note_id,
                midi_pitch,
                lowest,
                highest,
            } => {
                write!(
                    f,
                    "事件 {} 的音符 {}（MIDI {}）超出当前定弦与变调夹有效音域 [{}..={}]",
                    event_id, note_id, midi_pitch, lowest, highest
                )
            }
            Self::PreferredStringCannotPlayPitch {
                event_id,
                note_id,
                string_number,
                midi_pitch,
            } => {
                write!(
                    f,
                    "事件 {} 的音符 {} 指定第 {} 弦，但该弦在当前定弦与变调夹下无法演奏 MIDI {}",
                    event_id, note_id, string_number, midi_pitch
                )
            }
            Self::NoFeasibleVoicing { event_id, reason } => {
                write!(f, "事件 {} 无可行指法配置：{}", event_id, reason)
            }
            Self::NoFeasibleSequenceTransition { event_id, reason } => {
                write!(
                    f,
                    "事件 {} 无法满足连续指法与奏法转移约束：{}",
                    event_id, reason
                )
            }
            Self::InvalidTechniqueRule {
                event_id,
                note_id,
                reason,
            } => {
                write!(
                    f,
                    "事件 {} 的音符 {} 奏法标记非法：{}",
                    event_id, note_id, reason
                )
            }
        }
    }
}

impl Error for TablatureSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstrumentPreset {
    GuitarStandard6,
    GuitarDropD6,
    GuitarDadgad6,
    GuitarOpenG6,
    GuitarSevenStringStandard,
    BassStandard4,
    BassStandard5,
    UkuleleStandardC4,
    UkuleleLowG4,
    Custom,
}

impl InstrumentPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GuitarStandard6 => "六弦标准吉他（E-A-D-G-B-E）",
            Self::GuitarDropD6 => "六弦降 D 吉他（D-A-D-G-B-E）",
            Self::GuitarDadgad6 => "六弦 DADGAD 特殊定弦吉他",
            Self::GuitarOpenG6 => "六弦开放 G 吉他（D-G-D-G-B-D）",
            Self::GuitarSevenStringStandard => "七弦标准吉他（B-E-A-D-G-B-E）",
            Self::BassStandard4 => "四弦标准贝斯（E-A-D-G）",
            Self::BassStandard5 => "五弦标准贝斯（B-E-A-D-G）",
            Self::UkuleleStandardC4 => "四弦标准尤克里里（高 G-C-E-A）",
            Self::UkuleleLowG4 => "四弦低 G 尤克里里（低 G-C-E-A）",
            Self::Custom => "自定义多弦乐器定弦",
        }
    }

    fn tag_id(self) -> u8 {
        match self {
            Self::GuitarStandard6 => 1,
            Self::GuitarDropD6 => 2,
            Self::GuitarDadgad6 => 3,
            Self::GuitarOpenG6 => 4,
            Self::GuitarSevenStringStandard => 5,
            Self::BassStandard4 => 6,
            Self::BassStandard5 => 7,
            Self::UkuleleStandardC4 => 8,
            Self::UkuleleLowG4 => 9,
            Self::Custom => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringCourseSpec {
    pub string_number: u8,
    pub open_midi_pitch: u8,
    pub max_fret: u8,
    pub is_wound: bool,
}

impl StringCourseSpec {
    pub fn new(string_number: u8, open_midi_pitch: u8, max_fret: u8, is_wound: bool) -> Self {
        Self {
            string_number,
            open_midi_pitch,
            max_fret,
            is_wound,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapoSpec {
    FullBar {
        fret: u8,
    },
    Partial {
        fret: u8,
        covered_strings: BTreeSet<u8>,
    },
}

impl CapoSpec {
    pub fn full_bar(fret: u8) -> Self {
        Self::FullBar { fret }
    }

    pub fn partial(fret: u8, covered_strings: BTreeSet<u8>) -> Self {
        Self::Partial {
            fret,
            covered_strings,
        }
    }

    pub fn fret_for_string(&self, string_number: u8) -> u8 {
        match self {
            Self::FullBar { fret } => *fret,
            Self::Partial {
                fret,
                covered_strings,
            } => {
                if covered_strings.contains(&string_number) {
                    *fret
                } else {
                    0
                }
            }
        }
    }

    pub fn primary_fret(&self) -> u8 {
        match self {
            Self::FullBar { fret } => *fret,
            Self::Partial { fret, .. } => *fret,
        }
    }

    pub fn is_partial(&self) -> bool {
        matches!(self, Self::Partial { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentRangeReport {
    pub lowest_playable_midi: u8,
    pub highest_playable_midi: u8,
    pub per_string_ranges: BTreeMap<u8, (u8, u8)>,
    pub is_reentrant: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FretboardConfig {
    pub preset: InstrumentPreset,
    pub strings: Vec<StringCourseSpec>,
    pub capo: Option<CapoSpec>,
    pub max_hand_span_frets: u8,
    pub prefer_open_strings: bool,
    pub max_bend_quarter_tones: u8,
    pub max_legato_span_frets: u8,
}

impl FretboardConfig {
    pub fn from_preset(preset: InstrumentPreset) -> Result<Self, TablatureSpecError> {
        let strings = match preset {
            InstrumentPreset::GuitarStandard6 => vec![
                StringCourseSpec::new(1, 64, 24, false),
                StringCourseSpec::new(2, 59, 24, false),
                StringCourseSpec::new(3, 55, 24, false),
                StringCourseSpec::new(4, 50, 24, true),
                StringCourseSpec::new(5, 45, 24, true),
                StringCourseSpec::new(6, 40, 24, true),
            ],
            InstrumentPreset::GuitarDropD6 => vec![
                StringCourseSpec::new(1, 64, 24, false),
                StringCourseSpec::new(2, 59, 24, false),
                StringCourseSpec::new(3, 55, 24, false),
                StringCourseSpec::new(4, 50, 24, true),
                StringCourseSpec::new(5, 45, 24, true),
                StringCourseSpec::new(6, 38, 24, true),
            ],
            InstrumentPreset::GuitarDadgad6 => vec![
                StringCourseSpec::new(1, 62, 24, false),
                StringCourseSpec::new(2, 57, 24, false),
                StringCourseSpec::new(3, 55, 24, false),
                StringCourseSpec::new(4, 50, 24, true),
                StringCourseSpec::new(5, 45, 24, true),
                StringCourseSpec::new(6, 38, 24, true),
            ],
            InstrumentPreset::GuitarOpenG6 => vec![
                StringCourseSpec::new(1, 62, 24, false),
                StringCourseSpec::new(2, 59, 24, false),
                StringCourseSpec::new(3, 55, 24, false),
                StringCourseSpec::new(4, 50, 24, true),
                StringCourseSpec::new(5, 43, 24, true),
                StringCourseSpec::new(6, 38, 24, true),
            ],
            InstrumentPreset::GuitarSevenStringStandard => vec![
                StringCourseSpec::new(1, 64, 24, false),
                StringCourseSpec::new(2, 59, 24, false),
                StringCourseSpec::new(3, 55, 24, false),
                StringCourseSpec::new(4, 50, 24, true),
                StringCourseSpec::new(5, 45, 24, true),
                StringCourseSpec::new(6, 40, 24, true),
                StringCourseSpec::new(7, 35, 24, true),
            ],
            InstrumentPreset::BassStandard4 => vec![
                StringCourseSpec::new(1, 43, 24, true),
                StringCourseSpec::new(2, 38, 24, true),
                StringCourseSpec::new(3, 33, 24, true),
                StringCourseSpec::new(4, 28, 24, true),
            ],
            InstrumentPreset::BassStandard5 => vec![
                StringCourseSpec::new(1, 43, 24, true),
                StringCourseSpec::new(2, 38, 24, true),
                StringCourseSpec::new(3, 33, 24, true),
                StringCourseSpec::new(4, 28, 24, true),
                StringCourseSpec::new(5, 23, 24, true),
            ],
            InstrumentPreset::UkuleleStandardC4 => vec![
                StringCourseSpec::new(1, 69, 18, false),
                StringCourseSpec::new(2, 64, 18, false),
                StringCourseSpec::new(3, 60, 18, false),
                StringCourseSpec::new(4, 67, 18, false),
            ],
            InstrumentPreset::UkuleleLowG4 => vec![
                StringCourseSpec::new(1, 69, 18, false),
                StringCourseSpec::new(2, 64, 18, false),
                StringCourseSpec::new(3, 60, 18, false),
                StringCourseSpec::new(4, 55, 18, true),
            ],
            InstrumentPreset::Custom => {
                return Err(TablatureSpecError::CustomPresetRequiresExplicitStrings);
            }
        };
        let cfg = Self {
            preset,
            strings,
            capo: None,
            max_hand_span_frets: 4,
            prefer_open_strings: true,
            max_bend_quarter_tones: MAX_BEND_QUARTER_TONES,
            max_legato_span_frets: MAX_LEGATO_FRET_SPAN,
        };
        let _ = cfg.validate()?;
        Ok(cfg)
    }

    pub fn custom(
        mut strings: Vec<StringCourseSpec>,
        max_hand_span_frets: u8,
        prefer_open_strings: bool,
    ) -> Result<Self, TablatureSpecError> {
        strings.sort_by_key(|s| s.string_number);
        let cfg = Self {
            preset: InstrumentPreset::Custom,
            strings,
            capo: None,
            max_hand_span_frets,
            prefer_open_strings,
            max_bend_quarter_tones: MAX_BEND_QUARTER_TONES,
            max_legato_span_frets: MAX_LEGATO_FRET_SPAN,
        };
        let _ = cfg.validate()?;
        Ok(cfg)
    }

    pub fn with_capo(mut self, capo: CapoSpec) -> Result<Self, TablatureSpecError> {
        self.capo = Some(capo);
        let _ = self.validate()?;
        Ok(self)
    }

    pub fn without_capo(mut self) -> Self {
        self.capo = None;
        self
    }

    pub fn with_open_string_preference(mut self, prefer: bool) -> Self {
        self.prefer_open_strings = prefer;
        self
    }

    pub fn with_max_hand_span(mut self, span: u8) -> Result<Self, TablatureSpecError> {
        self.max_hand_span_frets = span;
        let _ = self.validate()?;
        Ok(self)
    }

    pub fn capo_fret_on(&self, string_number: u8) -> u8 {
        match &self.capo {
            Some(capo) => capo.fret_for_string(string_number),
            None => 0,
        }
    }

    pub fn string_spec(&self, string_number: u8) -> Result<&StringCourseSpec, TablatureSpecError> {
        self.strings
            .iter()
            .find(|s| s.string_number == string_number)
            .ok_or(TablatureSpecError::InvalidStringNumber {
                string_number,
                max_strings: self.strings.len(),
            })
    }

    pub fn effective_open_midi(&self, string_number: u8) -> Result<u8, TablatureSpecError> {
        let course = self.string_spec(string_number)?;
        let capo_fret = self.capo_fret_on(string_number);
        let sum = u16::from(course.open_midi_pitch) + u16::from(capo_fret);
        if sum > u16::from(MAX_MIDI_PITCH) {
            return Err(TablatureSpecError::CapoPitchOverflow {
                string_number,
                open_midi: course.open_midi_pitch,
                capo_fret,
            });
        }
        Ok(sum as u8)
    }

    pub fn validate(&self) -> Result<InstrumentRangeReport, TablatureSpecError> {
        let count = self.strings.len();
        if count < MIN_STRINGS || count > MAX_STRINGS {
            return Err(TablatureSpecError::InvalidStringCount { count });
        }
        if self.max_hand_span_frets == 0 || self.max_hand_span_frets > MAX_HAND_SPAN_LIMIT {
            return Err(TablatureSpecError::InvalidHandSpan {
                span: self.max_hand_span_frets,
            });
        }

        let mut seen = BTreeSet::new();
        let mut min_string_max_fret = u8::MAX;
        for s in &self.strings {
            if s.string_number == 0 || usize::from(s.string_number) > count {
                return Err(TablatureSpecError::InvalidStringNumber {
                    string_number: s.string_number,
                    max_strings: count,
                });
            }
            if !seen.insert(s.string_number) {
                return Err(TablatureSpecError::DuplicateStringNumber {
                    string_number: s.string_number,
                });
            }
            if s.open_midi_pitch > MAX_MIDI_PITCH {
                return Err(TablatureSpecError::InvalidMidiPitch {
                    midi_pitch: s.open_midi_pitch,
                });
            }
            if s.max_fret < MIN_FRET_COUNT || s.max_fret > MAX_FRET_COUNT {
                return Err(TablatureSpecError::InvalidFretCount {
                    string_number: s.string_number,
                    max_fret: s.max_fret,
                });
            }
            if s.max_fret < min_string_max_fret {
                min_string_max_fret = s.max_fret;
            }
        }

        for idx in 1..=(count as u8) {
            if !seen.contains(&idx) {
                return Err(TablatureSpecError::NonContiguousStringNumbers {
                    missing_number: idx,
                });
            }
        }

        if let Some(capo) = &self.capo {
            let primary = capo.primary_fret();
            if primary == 0 || primary >= min_string_max_fret {
                return Err(TablatureSpecError::InvalidCapoFret {
                    capo_fret: primary,
                    min_string_max_fret,
                });
            }
            if let CapoSpec::Partial {
                covered_strings, ..
            } = capo
            {
                if covered_strings.is_empty() {
                    return Err(TablatureSpecError::EmptyPartialCapoStrings);
                }
                for &sn in covered_strings {
                    if sn == 0 || usize::from(sn) > count {
                        return Err(TablatureSpecError::InvalidStringNumber {
                            string_number: sn,
                            max_strings: count,
                        });
                    }
                }
            }
        }

        let mut per_string_ranges = BTreeMap::new();
        let mut lowest_playable_midi = u8::MAX;
        let mut highest_playable_midi = 0u8;
        let mut ordered_open_pitches = Vec::with_capacity(count);

        for sn in 1..=(count as u8) {
            let course = self.string_spec(sn)?;
            let eff_open = self.effective_open_midi(sn)?;
            let max_possible = u16::from(course.open_midi_pitch) + u16::from(course.max_fret);
            let capped_high = if max_possible > u16::from(MAX_MIDI_PITCH) {
                MAX_MIDI_PITCH
            } else {
                max_possible as u8
            };
            per_string_ranges.insert(sn, (eff_open, capped_high));
            ordered_open_pitches.push(eff_open);
            if eff_open < lowest_playable_midi {
                lowest_playable_midi = eff_open;
            }
            if capped_high > highest_playable_midi {
                highest_playable_midi = capped_high;
            }
        }

        let mut is_reentrant = false;
        for pair in ordered_open_pitches.windows(2) {
            if pair[0] < pair[1] {
                is_reentrant = true;
                break;
            }
        }

        Ok(InstrumentRangeReport {
            lowest_playable_midi,
            highest_playable_midi,
            per_string_ranges,
            is_reentrant,
        })
    }

    pub fn candidates_for_pitch(
        &self,
        midi_pitch: u8,
        preferred_string: Option<u8>,
    ) -> Result<Vec<FretPosition>, TablatureSpecError> {
        if midi_pitch > MAX_MIDI_PITCH {
            return Err(TablatureSpecError::InvalidMidiPitch { midi_pitch });
        }
        let mut results = Vec::new();
        let mut sorted_strings: Vec<&StringCourseSpec> = self.strings.iter().collect();
        sorted_strings.sort_by_key(|s| s.string_number);

        for course in sorted_strings {
            if let Some(pref) = preferred_string {
                if course.string_number != pref {
                    continue;
                }
            }
            let capo_fret = self.capo_fret_on(course.string_number);
            let eff_open = self.effective_open_midi(course.string_number)?;
            if midi_pitch < eff_open {
                continue;
            }
            let rel_fret = midi_pitch - eff_open;
            let phys_fret_u16 = u16::from(capo_fret) + u16::from(rel_fret);
            if phys_fret_u16 > u16::from(course.max_fret) {
                continue;
            }
            let physical_fret = phys_fret_u16 as u8;
            results.push(FretPosition {
                string_number: course.string_number,
                relative_fret: rel_fret,
                physical_fret,
                sounding_midi: midi_pitch,
                is_open: rel_fret == 0,
            });
        }
        Ok(results)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlideDirection {
    Up,
    Down,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteKind {
    PalmMute,
    DeadNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayingTechnique {
    Normal,
    HammerOn,
    PullOff,
    Slide { direction: SlideDirection },
    Bend { quarter_tones: u8 },
    Mute { kind: MuteKind },
}

impl PlayingTechnique {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "常规拨弦",
            Self::HammerOn => "击弦",
            Self::PullOff => "勾弦",
            Self::Slide {
                direction: SlideDirection::Up,
            } => "上滑音",
            Self::Slide {
                direction: SlideDirection::Down,
            } => "下滑音",
            Self::Slide {
                direction: SlideDirection::Auto,
            } => "自适应滑音",
            Self::Bend { .. } => "推弦",
            Self::Mute {
                kind: MuteKind::PalmMute,
            } => "右手掌闷音",
            Self::Mute {
                kind: MuteKind::DeadNote,
            } => "左手制音死音",
        }
    }

    fn tag_id(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::HammerOn => 1,
            Self::PullOff => 2,
            Self::Slide {
                direction: SlideDirection::Up,
            } => 3,
            Self::Slide {
                direction: SlideDirection::Down,
            } => 4,
            Self::Slide {
                direction: SlideDirection::Auto,
            } => 5,
            Self::Bend { .. } => 6,
            Self::Mute {
                kind: MuteKind::PalmMute,
            } => 7,
            Self::Mute {
                kind: MuteKind::DeadNote,
            } => 8,
        }
    }

    fn ascii_suffix(self) -> &'static str {
        match self {
            Self::Normal => "",
            Self::HammerOn => "h",
            Self::PullOff => "p",
            Self::Slide { .. } => "s",
            Self::Bend { .. } => "b",
            Self::Mute {
                kind: MuteKind::PalmMute,
            } => "m",
            Self::Mute {
                kind: MuteKind::DeadNote,
            } => "x",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreNoteInput {
    pub note_id: u32,
    pub midi_pitch: u8,
    pub preferred_string: Option<u8>,
    pub technique: PlayingTechnique,
}

impl ScoreNoteInput {
    pub fn new(
        note_id: u32,
        midi_pitch: u8,
        preferred_string: Option<u8>,
        technique: PlayingTechnique,
    ) -> Self {
        Self {
            note_id,
            midi_pitch,
            preferred_string,
            technique,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreEvent {
    pub event_id: u32,
    pub tick: u64,
    pub notes: Vec<ScoreNoteInput>,
}

impl ScoreEvent {
    pub fn new(event_id: u32, tick: u64, notes: Vec<ScoreNoteInput>) -> Self {
        Self {
            event_id,
            tick,
            notes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FretPosition {
    pub string_number: u8,
    pub relative_fret: u8,
    pub physical_fret: u8,
    pub sounding_midi: u8,
    pub is_open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignedNote {
    pub note_id: u32,
    pub midi_pitch: u8,
    pub position: FretPosition,
    pub technique: PlayingTechnique,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventFingeringAssignment {
    pub event_id: u32,
    pub tick: u64,
    pub notes: Vec<AssignedNote>,
    pub anchor_fret: u8,
    pub fret_span: u8,
    pub state_cost: u64,
    pub transition_cost: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FingeringCostWeights {
    pub fret_height_weight: u64,
    pub fretted_over_open_penalty: u64,
    pub chord_span_weight: u64,
    pub position_shift_weight: u64,
    pub string_jump_weight: u64,
    pub string_skip_in_chord_weight: u64,
    pub wound_bend_penalty: u64,
    pub legato_same_string_discount: u64,
}

impl FingeringCostWeights {
    pub fn balanced() -> Self {
        Self {
            fret_height_weight: 4,
            fretted_over_open_penalty: 14,
            chord_span_weight: 12,
            position_shift_weight: 10,
            string_jump_weight: 3,
            string_skip_in_chord_weight: 5,
            wound_bend_penalty: 8,
            legato_same_string_discount: 4,
        }
    }

    pub fn low_position_focused() -> Self {
        Self {
            fret_height_weight: 9,
            fretted_over_open_penalty: 20,
            chord_span_weight: 14,
            position_shift_weight: 6,
            string_jump_weight: 2,
            string_skip_in_chord_weight: 4,
            wound_bend_penalty: 8,
            legato_same_string_discount: 4,
        }
    }

    pub fn minimal_shift_focused() -> Self {
        Self {
            fret_height_weight: 2,
            fretted_over_open_penalty: 6,
            chord_span_weight: 10,
            position_shift_weight: 24,
            string_jump_weight: 5,
            string_skip_in_chord_weight: 5,
            wound_bend_penalty: 8,
            legato_same_string_discount: 6,
        }
    }
}

impl Default for FingeringCostWeights {
    fn default() -> Self {
        Self::balanced()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TechniqueEnforcementMode {
    Strict,
    DiagnosticFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TablatureDiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl TablatureDiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }

    fn tag_id(self) -> u8 {
        match self {
            Self::Info => 1,
            Self::Warning => 2,
            Self::Error => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TablatureDiagnosticCode {
    ReentrantTuningNotice,
    SameStringConflict,
    HandSpanExceeded,
    InvalidHammerOn,
    InvalidPullOff,
    InvalidSlide,
    OpenStringSlideWarning,
    InvalidBendOnOpenString,
    InvalidBendAmount,
    ExtremeBendTension,
    WoundStringHeavyBend,
    OpenDeadNoteWarning,
    LegatoSpanExceeded,
}

impl TablatureDiagnosticCode {
    fn tag_id(self) -> u8 {
        match self {
            Self::ReentrantTuningNotice => 1,
            Self::SameStringConflict => 2,
            Self::HandSpanExceeded => 3,
            Self::InvalidHammerOn => 4,
            Self::InvalidPullOff => 5,
            Self::InvalidSlide => 6,
            Self::OpenStringSlideWarning => 7,
            Self::InvalidBendOnOpenString => 8,
            Self::InvalidBendAmount => 9,
            Self::ExtremeBendTension => 10,
            Self::WoundStringHeavyBend => 11,
            Self::OpenDeadNoteWarning => 12,
            Self::LegatoSpanExceeded => 13,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TablatureDiagnostic {
    pub event_id: Option<u32>,
    pub note_id: Option<u32>,
    pub severity: TablatureDiagnosticSeverity,
    pub code: TablatureDiagnosticCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingeringSolution {
    pub assignments: Vec<EventFingeringAssignment>,
    pub total_cost: u64,
    pub max_observed_span: u8,
    pub total_position_shifts: u32,
    pub open_string_notes: usize,
    pub diagnostics: Vec<TablatureDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TablatureStateSnapshot {
    pub preset: InstrumentPreset,
    pub string_count: usize,
    pub capo_fret: u8,
    pub is_partial_capo: bool,
    pub lowest_playable_midi: u8,
    pub highest_playable_midi: u8,
    pub event_count: usize,
    pub note_count: usize,
    pub total_cost: u64,
    pub max_observed_span: u8,
    pub string_usage_counts: BTreeMap<u8, usize>,
    pub technique_counts: BTreeMap<String, usize>,
    pub warning_count: usize,
    pub error_count: usize,
    pub fingerprint_fnv1a64: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
struct VoicingCandidate {
    notes: Vec<AssignedNote>,
    anchor_fret: u8,
    fret_span: u8,
    state_cost: u64,
    tie_key: Vec<(u8, u8)>,
}

fn validate_event_sequence(
    config: &FretboardConfig,
    events: &[ScoreEvent],
) -> Result<InstrumentRangeReport, TablatureSpecError> {
    let range = config.validate()?;
    if events.is_empty() {
        return Err(TablatureSpecError::EmptyEventSequence);
    }

    let mut seen_events = BTreeSet::new();
    let mut seen_notes = BTreeSet::new();
    let mut prev_tick: Option<u64> = None;

    for ev in events {
        if !seen_events.insert(ev.event_id) {
            return Err(TablatureSpecError::DuplicateEventId {
                event_id: ev.event_id,
            });
        }
        if let Some(prev) = prev_tick {
            if ev.tick < prev {
                return Err(TablatureSpecError::NonMonotonicTick {
                    event_id: ev.event_id,
                    prev_tick: prev,
                    current_tick: ev.tick,
                });
            }
        }
        prev_tick = Some(ev.tick);

        if ev.notes.is_empty() {
            return Err(TablatureSpecError::EmptyEventNotes {
                event_id: ev.event_id,
            });
        }
        if ev.notes.len() > config.strings.len() {
            return Err(TablatureSpecError::TooManySimultaneousNotes {
                event_id: ev.event_id,
                note_count: ev.notes.len(),
                string_count: config.strings.len(),
            });
        }

        for note in &ev.notes {
            if !seen_notes.insert(note.note_id) {
                return Err(TablatureSpecError::DuplicateNoteId {
                    note_id: note.note_id,
                });
            }
            if note.midi_pitch > MAX_MIDI_PITCH {
                return Err(TablatureSpecError::InvalidMidiPitch {
                    midi_pitch: note.midi_pitch,
                });
            }
            if let Some(pref) = note.preferred_string {
                if pref == 0 || usize::from(pref) > config.strings.len() {
                    return Err(TablatureSpecError::InvalidStringNumber {
                        string_number: pref,
                        max_strings: config.strings.len(),
                    });
                }
            }
            if let PlayingTechnique::Bend { quarter_tones } = note.technique {
                if quarter_tones == 0 || quarter_tones > config.max_bend_quarter_tones {
                    return Err(TablatureSpecError::InvalidTechniqueRule {
                        event_id: ev.event_id,
                        note_id: note.note_id,
                        reason: format!(
                            "推弦幅度 {} 四分之一音超出允许范围 1 至 {}",
                            quarter_tones, config.max_bend_quarter_tones
                        ),
                    });
                }
            }
        }
    }

    Ok(range)
}

fn evaluate_voicing_state_cost(
    config: &FretboardConfig,
    weights: &FingeringCostWeights,
    assigned: &[AssignedNote],
) -> (u8, u8, u64) {
    let mut min_fretted = u8::MAX;
    let mut max_fretted = 0u8;
    let mut fretted_sum: u32 = 0;
    let mut fretted_count: u32 = 0;
    let mut cost: u64 = 0;
    let mut used_strings = BTreeSet::new();

    for item in assigned {
        used_strings.insert(item.position.string_number);
        if item.position.is_open {
            if !config.prefer_open_strings {
                cost = cost.saturating_add(weights.fret_height_weight);
            }
        } else {
            let rf = item.position.relative_fret;
            if rf < min_fretted {
                min_fretted = rf;
            }
            if rf > max_fretted {
                max_fretted = rf;
            }
            fretted_sum = fretted_sum.saturating_add(u32::from(rf));
            fretted_count = fretted_count.saturating_add(1);
            cost = cost.saturating_add(u64::from(rf).saturating_mul(weights.fret_height_weight));
            if config.prefer_open_strings {
                cost = cost.saturating_add(weights.fretted_over_open_penalty);
            }
        }

        if let PlayingTechnique::Bend { .. } = item.technique {
            if let Ok(course) = config.string_spec(item.position.string_number) {
                if course.is_wound {
                    cost = cost.saturating_add(weights.wound_bend_penalty);
                }
            }
        }
    }

    let (anchor_fret, fret_span) = if fretted_count == 0 {
        (0u8, 0u8)
    } else {
        let span = max_fretted.saturating_sub(min_fretted);
        let avg = ((fretted_sum + fretted_count / 2) / fretted_count) as u8;
        (avg, span)
    };

    cost = cost.saturating_add(u64::from(fret_span).saturating_mul(weights.chord_span_weight));

    if used_strings.len() >= 2 {
        let first_s = match used_strings.iter().next().copied() {
            Some(v) => v,
            None => 1,
        };
        let last_s = match used_strings.iter().next_back().copied() {
            Some(v) => v,
            None => first_s,
        };
        let total_span_strings = usize::from(last_s.saturating_sub(first_s)) + 1;
        let skips = total_span_strings.saturating_sub(used_strings.len());
        cost =
            cost.saturating_add((skips as u64).saturating_mul(weights.string_skip_in_chord_weight));
    }

    (anchor_fret, fret_span, cost)
}

fn collect_voicing_candidates_recursive(
    config: &FretboardConfig,
    weights: &FingeringCostWeights,
    per_note_candidates: &[(&ScoreNoteInput, Vec<FretPosition>)],
    note_idx: usize,
    used_strings: &mut BTreeSet<u8>,
    current: &mut Vec<AssignedNote>,
    out: &mut Vec<VoicingCandidate>,
) {
    if note_idx == per_note_candidates.len() {
        let mut min_rf = u8::MAX;
        let mut max_rf = 0u8;
        let mut has_fretted = false;
        for a in current.iter() {
            if !a.position.is_open {
                has_fretted = true;
                if a.position.relative_fret < min_rf {
                    min_rf = a.position.relative_fret;
                }
                if a.position.relative_fret > max_rf {
                    max_rf = a.position.relative_fret;
                }
            }
        }
        if has_fretted && max_rf.saturating_sub(min_rf) > config.max_hand_span_frets {
            return;
        }
        let (anchor_fret, fret_span, state_cost) =
            evaluate_voicing_state_cost(config, weights, current);
        let mut notes_sorted = current.clone();
        notes_sorted.sort_by_key(|n| n.note_id);
        let tie_key = notes_sorted
            .iter()
            .map(|n| (n.position.string_number, n.position.physical_fret))
            .collect();
        out.push(VoicingCandidate {
            notes: notes_sorted,
            anchor_fret,
            fret_span,
            state_cost,
            tie_key,
        });
        return;
    }

    let (note_input, positions) = &per_note_candidates[note_idx];
    for pos in positions {
        if used_strings.contains(&pos.string_number) {
            continue;
        }
        used_strings.insert(pos.string_number);
        current.push(AssignedNote {
            note_id: note_input.note_id,
            midi_pitch: note_input.midi_pitch,
            position: *pos,
            technique: note_input.technique,
        });
        collect_voicing_candidates_recursive(
            config,
            weights,
            per_note_candidates,
            note_idx + 1,
            used_strings,
            current,
            out,
        );
        current.pop();
        used_strings.remove(&pos.string_number);
    }
}

fn build_event_candidates(
    config: &FretboardConfig,
    weights: &FingeringCostWeights,
    range: &InstrumentRangeReport,
    event: &ScoreEvent,
    enforcement: TechniqueEnforcementMode,
) -> Result<Vec<VoicingCandidate>, TablatureSpecError> {
    let mut per_note_candidates: Vec<(&ScoreNoteInput, Vec<FretPosition>)> =
        Vec::with_capacity(event.notes.len());

    for note in &event.notes {
        let mut cands = config.candidates_for_pitch(note.midi_pitch, note.preferred_string)?;
        if cands.is_empty() {
            if let Some(pref) = note.preferred_string {
                return Err(TablatureSpecError::PreferredStringCannotPlayPitch {
                    event_id: event.event_id,
                    note_id: note.note_id,
                    string_number: pref,
                    midi_pitch: note.midi_pitch,
                });
            }
            return Err(TablatureSpecError::NoteOutOfRange {
                event_id: event.event_id,
                note_id: note.note_id,
                midi_pitch: note.midi_pitch,
                lowest: range.lowest_playable_midi,
                highest: range.highest_playable_midi,
            });
        }

        if matches!(note.technique, PlayingTechnique::Bend { .. }) {
            let non_open: Vec<FretPosition> =
                cands.iter().copied().filter(|p| !p.is_open).collect();
            if non_open.is_empty() {
                if enforcement == TechniqueEnforcementMode::Strict {
                    return Err(TablatureSpecError::InvalidTechniqueRule {
                        event_id: event.event_id,
                        note_id: note.note_id,
                        reason: "空弦或变调夹零品位无法执行推弦奏法".to_string(),
                    });
                }
            } else {
                cands = non_open;
            }
        }

        per_note_candidates.push((note, cands));
    }

    let mut out = Vec::new();
    let mut used_strings = BTreeSet::new();
    let mut current = Vec::with_capacity(event.notes.len());
    collect_voicing_candidates_recursive(
        config,
        weights,
        &per_note_candidates,
        0,
        &mut used_strings,
        &mut current,
        &mut out,
    );

    if out.is_empty() {
        return Err(TablatureSpecError::NoFeasibleVoicing {
            event_id: event.event_id,
            reason: format!(
                "在同弦互斥与最大手型跨度 {} 品约束下无法同时安排全部音符",
                config.max_hand_span_frets
            ),
        });
    }

    out.sort_by(|a, b| {
        a.state_cost
            .cmp(&b.state_cost)
            .then_with(|| a.tie_key.cmp(&b.tie_key))
    });
    if out.len() > MAX_CANDIDATES_PER_EVENT {
        out.truncate(MAX_CANDIDATES_PER_EVENT);
    }
    Ok(out)
}

fn check_technique_transition(
    config: &FretboardConfig,
    prev: &VoicingCandidate,
    curr: &VoicingCandidate,
    weights: &FingeringCostWeights,
    enforcement: TechniqueEnforcementMode,
) -> Option<u64> {
    let mut prev_by_string: BTreeMap<u8, FretPosition> = BTreeMap::new();
    for pn in &prev.notes {
        prev_by_string.insert(pn.position.string_number, pn.position);
    }

    let mut bonus: u64 = 0;
    let mut penalty: u64 = 0;

    for cn in &curr.notes {
        match cn.technique {
            PlayingTechnique::HammerOn => {
                let valid = match prev_by_string.get(&cn.position.string_number) {
                    Some(prev_pos) => {
                        cn.position.relative_fret > prev_pos.relative_fret
                            && cn.position.relative_fret - prev_pos.relative_fret
                                <= config.max_legato_span_frets
                    }
                    None => false,
                };
                if valid {
                    bonus = bonus.saturating_add(weights.legato_same_string_discount);
                } else if enforcement == TechniqueEnforcementMode::Strict {
                    return None;
                } else {
                    penalty = penalty.saturating_add(SOFT_TECHNIQUE_VIOLATION_PENALTY);
                }
            }
            PlayingTechnique::PullOff => {
                let valid = match prev_by_string.get(&cn.position.string_number) {
                    Some(prev_pos) => {
                        prev_pos.relative_fret > cn.position.relative_fret
                            && prev_pos.relative_fret - cn.position.relative_fret
                                <= config.max_legato_span_frets
                    }
                    None => false,
                };
                if valid {
                    bonus = bonus.saturating_add(weights.legato_same_string_discount);
                } else if enforcement == TechniqueEnforcementMode::Strict {
                    return None;
                } else {
                    penalty = penalty.saturating_add(SOFT_TECHNIQUE_VIOLATION_PENALTY);
                }
            }
            PlayingTechnique::Slide { direction } => {
                let valid = match prev_by_string.get(&cn.position.string_number) {
                    Some(prev_pos) => match direction {
                        SlideDirection::Up => cn.position.relative_fret > prev_pos.relative_fret,
                        SlideDirection::Down => cn.position.relative_fret < prev_pos.relative_fret,
                        SlideDirection::Auto => cn.position.relative_fret != prev_pos.relative_fret,
                    },
                    None => false,
                };
                if valid {
                    bonus = bonus.saturating_add(weights.legato_same_string_discount);
                } else if enforcement == TechniqueEnforcementMode::Strict {
                    return None;
                } else {
                    penalty = penalty.saturating_add(SOFT_TECHNIQUE_VIOLATION_PENALTY);
                }
            }
            PlayingTechnique::Normal
            | PlayingTechnique::Bend { .. }
            | PlayingTechnique::Mute { .. } => {}
        }
    }

    let shift_raw = u64::from(curr.anchor_fret.abs_diff(prev.anchor_fret));
    let shift_cost = if curr.anchor_fret == 0 || prev.anchor_fret == 0 {
        shift_raw.saturating_mul(weights.position_shift_weight) / 2
    } else {
        shift_raw.saturating_mul(weights.position_shift_weight)
    };

    let string_jump_cost = if prev.notes.len() == 1 && curr.notes.len() == 1 {
        let s_diff = u64::from(
            curr.notes[0]
                .position
                .string_number
                .abs_diff(prev.notes[0].position.string_number),
        );
        s_diff.saturating_mul(weights.string_jump_weight)
    } else {
        0
    };

    let total_trans = shift_cost
        .saturating_add(string_jump_cost)
        .saturating_add(penalty)
        .saturating_sub(bonus);
    Some(total_trans)
}

pub fn solve_fingering_sequence(
    config: &FretboardConfig,
    events: &[ScoreEvent],
    weights: &FingeringCostWeights,
    enforcement: TechniqueEnforcementMode,
) -> Result<FingeringSolution, TablatureSpecError> {
    let range = validate_event_sequence(config, events)?;

    let mut all_candidates: Vec<Vec<VoicingCandidate>> = Vec::with_capacity(events.len());
    for (idx, ev) in events.iter().enumerate() {
        if idx == 0 && enforcement == TechniqueEnforcementMode::Strict {
            for note in &ev.notes {
                if matches!(
                    note.technique,
                    PlayingTechnique::HammerOn
                        | PlayingTechnique::PullOff
                        | PlayingTechnique::Slide { .. }
                ) {
                    return Err(TablatureSpecError::InvalidTechniqueRule {
                        event_id: ev.event_id,
                        note_id: note.note_id,
                        reason: format!(
                            "首事件音符不能直接标记{}，必须存在同弦前驱音符",
                            note.technique.label_zh()
                        ),
                    });
                }
            }
        }
        let cands = build_event_candidates(config, weights, &range, ev, enforcement)?;
        all_candidates.push(cands);
    }

    let event_count = events.len();
    let mut dp_cost: Vec<Vec<Option<u64>>> = Vec::with_capacity(event_count);
    let mut dp_prev: Vec<Vec<Option<usize>>> = Vec::with_capacity(event_count);
    let mut dp_trans: Vec<Vec<u64>> = Vec::with_capacity(event_count);

    let first_len = all_candidates[0].len();
    let mut first_costs = Vec::with_capacity(first_len);
    for cand in &all_candidates[0] {
        let mut init_cost = cand.state_cost;
        if enforcement == TechniqueEnforcementMode::DiagnosticFallback {
            for n in &cand.notes {
                if matches!(
                    n.technique,
                    PlayingTechnique::HammerOn
                        | PlayingTechnique::PullOff
                        | PlayingTechnique::Slide { .. }
                ) {
                    init_cost = init_cost.saturating_add(SOFT_TECHNIQUE_VIOLATION_PENALTY);
                }
            }
        }
        first_costs.push(Some(init_cost));
    }
    dp_cost.push(first_costs);
    dp_prev.push(vec![None; first_len]);
    dp_trans.push(vec![0; first_len]);

    for t in 1..event_count {
        let curr_cands = &all_candidates[t];
        let prev_cands = &all_candidates[t - 1];
        let mut row_cost = vec![None; curr_cands.len()];
        let mut row_prev = vec![None; curr_cands.len()];
        let mut row_trans = vec![0u64; curr_cands.len()];
        let mut any_reachable = false;

        for (ci, curr) in curr_cands.iter().enumerate() {
            let mut best_total: Option<u64> = None;
            let mut best_prev: Option<usize> = None;
            let mut best_trans: u64 = 0;

            for (pi, prev) in prev_cands.iter().enumerate() {
                let Some(prev_acc) = dp_cost[t - 1][pi] else {
                    continue;
                };
                let Some(trans_cost) =
                    check_technique_transition(config, prev, curr, weights, enforcement)
                else {
                    continue;
                };
                let candidate_total = prev_acc
                    .saturating_add(curr.state_cost)
                    .saturating_add(trans_cost);
                let is_better = match best_total {
                    None => true,
                    Some(existing) => candidate_total < existing,
                };
                if is_better {
                    best_total = Some(candidate_total);
                    best_prev = Some(pi);
                    best_trans = trans_cost;
                }
            }

            if best_total.is_some() {
                any_reachable = true;
            }
            row_cost[ci] = best_total;
            row_prev[ci] = best_prev;
            row_trans[ci] = best_trans;
        }

        if !any_reachable {
            return Err(TablatureSpecError::NoFeasibleSequenceTransition {
                event_id: events[t].event_id,
                reason: "所有候选指法均无法满足同弦击弦、勾弦或滑音的合法品位方向与跨度要求"
                    .to_string(),
            });
        }

        dp_cost.push(row_cost);
        dp_prev.push(row_prev);
        dp_trans.push(row_trans);
    }

    let last_idx = event_count - 1;
    let mut best_final_ci: Option<usize> = None;
    let mut best_final_cost: Option<u64> = None;
    for (ci, cost_opt) in dp_cost[last_idx].iter().enumerate() {
        let Some(cost_val) = *cost_opt else {
            continue;
        };
        let is_better = match best_final_cost {
            None => true,
            Some(existing) => cost_val < existing,
        };
        if is_better {
            best_final_cost = Some(cost_val);
            best_final_ci = Some(ci);
        }
    }

    let Some(mut cur_ci) = best_final_ci else {
        return Err(TablatureSpecError::NoFeasibleSequenceTransition {
            event_id: events[last_idx].event_id,
            reason: "动态规划回溯未能找到有效终态".to_string(),
        });
    };
    let total_cost = match best_final_cost {
        Some(v) => v,
        None => 0,
    };

    let mut chosen_indices = vec![0usize; event_count];
    let mut t = last_idx;
    loop {
        chosen_indices[t] = cur_ci;
        if t == 0 {
            break;
        }
        let Some(prev_ci) = dp_prev[t][cur_ci] else {
            return Err(TablatureSpecError::NoFeasibleSequenceTransition {
                event_id: events[t].event_id,
                reason: "动态规划前驱指针缺失".to_string(),
            });
        };
        cur_ci = prev_ci;
        t -= 1;
    }

    let mut assignments = Vec::with_capacity(event_count);
    let mut max_observed_span = 0u8;
    let mut total_position_shifts = 0u32;
    let mut open_string_notes = 0usize;
    let mut prev_anchor: Option<u8> = None;

    for (idx, ev) in events.iter().enumerate() {
        let ci = chosen_indices[idx];
        let cand = &all_candidates[idx][ci];
        if cand.fret_span > max_observed_span {
            max_observed_span = cand.fret_span;
        }
        if let Some(pa) = prev_anchor {
            if pa > 0 && cand.anchor_fret > 0 && pa != cand.anchor_fret {
                total_position_shifts = total_position_shifts.saturating_add(1);
            }
        }
        if cand.anchor_fret > 0 {
            prev_anchor = Some(cand.anchor_fret);
        }
        for n in &cand.notes {
            if n.position.is_open {
                open_string_notes += 1;
            }
        }
        assignments.push(EventFingeringAssignment {
            event_id: ev.event_id,
            tick: ev.tick,
            notes: cand.notes.clone(),
            anchor_fret: cand.anchor_fret,
            fret_span: cand.fret_span,
            state_cost: cand.state_cost,
            transition_cost: dp_trans[idx][ci],
        });
    }

    let mut diagnostics = Vec::new();
    if range.is_reentrant {
        diagnostics.push(TablatureDiagnostic {
            event_id: None,
            note_id: None,
            severity: TablatureDiagnosticSeverity::Info,
            code: TablatureDiagnosticCode::ReentrantTuningNotice,
            message: format!(
                "当前乐器 {} 为非单调回绕定弦，求解器已按实际有效音高进行指法映射",
                config.preset.label_zh()
            ),
        });
    }
    diagnostics.extend(validate_assignments(config, &assignments));

    Ok(FingeringSolution {
        assignments,
        total_cost,
        max_observed_span,
        total_position_shifts,
        open_string_notes,
        diagnostics,
    })
}

pub fn validate_assignments(
    config: &FretboardConfig,
    assignments: &[EventFingeringAssignment],
) -> Vec<TablatureDiagnostic> {
    let mut diags = Vec::new();
    let mut prev_by_string: BTreeMap<u8, FretPosition> = BTreeMap::new();

    for ev in assignments {
        let mut seen_strings = BTreeSet::new();
        let mut min_rf = u8::MAX;
        let mut max_rf = 0u8;
        let mut has_fretted = false;

        for note in &ev.notes {
            if !seen_strings.insert(note.position.string_number) {
                diags.push(TablatureDiagnostic {
                    event_id: Some(ev.event_id),
                    note_id: Some(note.note_id),
                    severity: TablatureDiagnosticSeverity::Error,
                    code: TablatureDiagnosticCode::SameStringConflict,
                    message: format!(
                        "事件 {} 存在同弦冲突：第 {} 弦被同时分配了多个音符",
                        ev.event_id, note.position.string_number
                    ),
                });
            }
            if !note.position.is_open {
                has_fretted = true;
                if note.position.relative_fret < min_rf {
                    min_rf = note.position.relative_fret;
                }
                if note.position.relative_fret > max_rf {
                    max_rf = note.position.relative_fret;
                }
            }

            match note.technique {
                PlayingTechnique::HammerOn => {
                    match prev_by_string.get(&note.position.string_number) {
                        Some(prev_pos) => {
                            if note.position.relative_fret <= prev_pos.relative_fret {
                                diags.push(TablatureDiagnostic {
                                    event_id: Some(ev.event_id),
                                    note_id: Some(note.note_id),
                                    severity: TablatureDiagnosticSeverity::Error,
                                    code: TablatureDiagnosticCode::InvalidHammerOn,
                                    message: format!(
                                        "事件 {} 音符 {} 击弦非法：第 {} 弦目标相对品位 {} 未高于前驱品位 {}",
                                        ev.event_id,
                                        note.note_id,
                                        note.position.string_number,
                                        note.position.relative_fret,
                                        prev_pos.relative_fret
                                    ),
                                });
                            } else if note.position.relative_fret - prev_pos.relative_fret
                                > config.max_legato_span_frets
                            {
                                diags.push(TablatureDiagnostic {
                                    event_id: Some(ev.event_id),
                                    note_id: Some(note.note_id),
                                    severity: TablatureDiagnosticSeverity::Warning,
                                    code: TablatureDiagnosticCode::LegatoSpanExceeded,
                                    message: format!(
                                        "事件 {} 音符 {} 击弦跨度 {} 品超过建议连奏跨度上限 {} 品",
                                        ev.event_id,
                                        note.note_id,
                                        note.position.relative_fret - prev_pos.relative_fret,
                                        config.max_legato_span_frets
                                    ),
                                });
                            }
                        }
                        None => {
                            diags.push(TablatureDiagnostic {
                                event_id: Some(ev.event_id),
                                note_id: Some(note.note_id),
                                severity: TablatureDiagnosticSeverity::Error,
                                code: TablatureDiagnosticCode::InvalidHammerOn,
                                message: format!(
                                    "事件 {} 音符 {} 击弦非法：第 {} 弦缺少紧邻的前驱音符",
                                    ev.event_id, note.note_id, note.position.string_number
                                ),
                            });
                        }
                    }
                }
                PlayingTechnique::PullOff => {
                    match prev_by_string.get(&note.position.string_number) {
                        Some(prev_pos) => {
                            if note.position.relative_fret >= prev_pos.relative_fret {
                                diags.push(TablatureDiagnostic {
                                    event_id: Some(ev.event_id),
                                    note_id: Some(note.note_id),
                                    severity: TablatureDiagnosticSeverity::Error,
                                    code: TablatureDiagnosticCode::InvalidPullOff,
                                    message: format!(
                                        "事件 {} 音符 {} 勾弦非法：第 {} 弦目标相对品位 {} 未低于前驱品位 {}",
                                        ev.event_id,
                                        note.note_id,
                                        note.position.string_number,
                                        note.position.relative_fret,
                                        prev_pos.relative_fret
                                    ),
                                });
                            } else if prev_pos.relative_fret - note.position.relative_fret
                                > config.max_legato_span_frets
                            {
                                diags.push(TablatureDiagnostic {
                                    event_id: Some(ev.event_id),
                                    note_id: Some(note.note_id),
                                    severity: TablatureDiagnosticSeverity::Warning,
                                    code: TablatureDiagnosticCode::LegatoSpanExceeded,
                                    message: format!(
                                        "事件 {} 音符 {} 勾弦跨度 {} 品超过建议连奏跨度上限 {} 品",
                                        ev.event_id,
                                        note.note_id,
                                        prev_pos.relative_fret - note.position.relative_fret,
                                        config.max_legato_span_frets
                                    ),
                                });
                            }
                        }
                        None => {
                            diags.push(TablatureDiagnostic {
                                event_id: Some(ev.event_id),
                                note_id: Some(note.note_id),
                                severity: TablatureDiagnosticSeverity::Error,
                                code: TablatureDiagnosticCode::InvalidPullOff,
                                message: format!(
                                    "事件 {} 音符 {} 勾弦非法：第 {} 弦缺少紧邻的前驱音符",
                                    ev.event_id, note.note_id, note.position.string_number
                                ),
                            });
                        }
                    }
                }
                PlayingTechnique::Slide { direction } => {
                    match prev_by_string.get(&note.position.string_number) {
                        Some(prev_pos) => {
                            let dir_ok = match direction {
                                SlideDirection::Up => {
                                    note.position.relative_fret > prev_pos.relative_fret
                                }
                                SlideDirection::Down => {
                                    note.position.relative_fret < prev_pos.relative_fret
                                }
                                SlideDirection::Auto => {
                                    note.position.relative_fret != prev_pos.relative_fret
                                }
                            };
                            if !dir_ok {
                                diags.push(TablatureDiagnostic {
                                    event_id: Some(ev.event_id),
                                    note_id: Some(note.note_id),
                                    severity: TablatureDiagnosticSeverity::Error,
                                    code: TablatureDiagnosticCode::InvalidSlide,
                                    message: format!(
                                        "事件 {} 音符 {} 滑音方向非法：第 {} 弦从相对品位 {} 到 {} 不符合目标滑音方向",
                                        ev.event_id,
                                        note.note_id,
                                        note.position.string_number,
                                        prev_pos.relative_fret,
                                        note.position.relative_fret
                                    ),
                                });
                            } else if prev_pos.is_open || note.position.is_open {
                                diags.push(TablatureDiagnostic {
                                    event_id: Some(ev.event_id),
                                    note_id: Some(note.note_id),
                                    severity: TablatureDiagnosticSeverity::Warning,
                                    code: TablatureDiagnosticCode::OpenStringSlideWarning,
                                    message: format!(
                                        "事件 {} 音符 {} 滑音涉及空弦或变调夹零品位，建议确认实际演奏可行性",
                                        ev.event_id, note.note_id
                                    ),
                                });
                            }
                        }
                        None => {
                            diags.push(TablatureDiagnostic {
                                event_id: Some(ev.event_id),
                                note_id: Some(note.note_id),
                                severity: TablatureDiagnosticSeverity::Error,
                                code: TablatureDiagnosticCode::InvalidSlide,
                                message: format!(
                                    "事件 {} 音符 {} 滑音非法：第 {} 弦缺少紧邻的前驱音符",
                                    ev.event_id, note.note_id, note.position.string_number
                                ),
                            });
                        }
                    }
                }
                PlayingTechnique::Bend { quarter_tones } => {
                    if note.position.is_open {
                        diags.push(TablatureDiagnostic {
                            event_id: Some(ev.event_id),
                            note_id: Some(note.note_id),
                            severity: TablatureDiagnosticSeverity::Error,
                            code: TablatureDiagnosticCode::InvalidBendOnOpenString,
                            message: format!(
                                "事件 {} 音符 {} 推弦非法：第 {} 弦处于空弦或变调夹零品位，无法推弦",
                                ev.event_id, note.note_id, note.position.string_number
                            ),
                        });
                    }
                    if quarter_tones == 0 || quarter_tones > config.max_bend_quarter_tones {
                        diags.push(TablatureDiagnostic {
                            event_id: Some(ev.event_id),
                            note_id: Some(note.note_id),
                            severity: TablatureDiagnosticSeverity::Error,
                            code: TablatureDiagnosticCode::InvalidBendAmount,
                            message: format!(
                                "事件 {} 音符 {} 推弦幅度 {} 四分之一音超出上限 {}",
                                ev.event_id,
                                note.note_id,
                                quarter_tones,
                                config.max_bend_quarter_tones
                            ),
                        });
                    }
                    if note.position.relative_fret == 1 && quarter_tones >= 4 {
                        diags.push(TablatureDiagnostic {
                            event_id: Some(ev.event_id),
                            note_id: Some(note.note_id),
                            severity: TablatureDiagnosticSeverity::Warning,
                            code: TablatureDiagnosticCode::ExtremeBendTension,
                            message: format!(
                                "事件 {} 音符 {} 在第 1 相对品位执行大幅推弦，琴枕附近弦张力极高",
                                ev.event_id, note.note_id
                            ),
                        });
                    }
                    if let Ok(course) = config.string_spec(note.position.string_number) {
                        if course.is_wound && quarter_tones > 4 {
                            diags.push(TablatureDiagnostic {
                                event_id: Some(ev.event_id),
                                note_id: Some(note.note_id),
                                severity: TablatureDiagnosticSeverity::Warning,
                                code: TablatureDiagnosticCode::WoundStringHeavyBend,
                                message: format!(
                                    "事件 {} 音符 {} 在缠绕弦第 {} 弦执行超过全音的大幅推弦，演奏难度较高",
                                    ev.event_id, note.note_id, note.position.string_number
                                ),
                            });
                        }
                    }
                }
                PlayingTechnique::Mute {
                    kind: MuteKind::DeadNote,
                } => {
                    if note.position.is_open {
                        diags.push(TablatureDiagnostic {
                            event_id: Some(ev.event_id),
                            note_id: Some(note.note_id),
                            severity: TablatureDiagnosticSeverity::Warning,
                            code: TablatureDiagnosticCode::OpenDeadNoteWarning,
                            message: format!(
                                "事件 {} 音符 {} 在空弦零品位标记左手制音死音，建议明确闷音把位",
                                ev.event_id, note.note_id
                            ),
                        });
                    }
                }
                PlayingTechnique::Normal
                | PlayingTechnique::Mute {
                    kind: MuteKind::PalmMute,
                } => {}
            }
        }

        if has_fretted && max_rf.saturating_sub(min_rf) > config.max_hand_span_frets {
            diags.push(TablatureDiagnostic {
                event_id: Some(ev.event_id),
                note_id: None,
                severity: TablatureDiagnosticSeverity::Error,
                code: TablatureDiagnosticCode::HandSpanExceeded,
                message: format!(
                    "事件 {} 指法跨度 {} 品超出允许最大手型跨度 {} 品",
                    ev.event_id,
                    max_rf.saturating_sub(min_rf),
                    config.max_hand_span_frets
                ),
            });
        }

        prev_by_string.clear();
        for note in &ev.notes {
            prev_by_string.insert(note.position.string_number, note.position);
        }
    }

    diags
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, val: u64) -> u64 {
    fnv1a_update_bytes(hash, &val.to_le_bytes())
}

pub fn build_state_snapshot(
    config: &FretboardConfig,
    solution: &FingeringSolution,
) -> Result<TablatureStateSnapshot, TablatureSpecError> {
    let range = config.validate()?;
    let mut string_usage_counts: BTreeMap<u8, usize> = BTreeMap::new();
    for s in &config.strings {
        string_usage_counts.insert(s.string_number, 0);
    }
    let mut technique_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut note_count = 0usize;

    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update_bytes(hash, &[config.preset.tag_id()]);
    hash = fnv1a_update_u64(hash, config.strings.len() as u64);
    hash = fnv1a_update_bytes(
        hash,
        &[
            config.max_hand_span_frets,
            u8::from(config.prefer_open_strings),
        ],
    );

    let (capo_fret, is_partial_capo) = match &config.capo {
        Some(capo) => (capo.primary_fret(), capo.is_partial()),
        None => (0, false),
    };
    hash = fnv1a_update_bytes(hash, &[capo_fret, u8::from(is_partial_capo)]);

    let mut sorted_strings: Vec<&StringCourseSpec> = config.strings.iter().collect();
    sorted_strings.sort_by_key(|s| s.string_number);
    for s in sorted_strings {
        hash = fnv1a_update_bytes(
            hash,
            &[
                s.string_number,
                s.open_midi_pitch,
                s.max_fret,
                u8::from(s.is_wound),
                config.capo_fret_on(s.string_number),
            ],
        );
    }

    for ev in &solution.assignments {
        hash = fnv1a_update_u64(hash, u64::from(ev.event_id));
        hash = fnv1a_update_u64(hash, ev.tick);
        hash = fnv1a_update_bytes(hash, &[ev.anchor_fret, ev.fret_span]);
        hash = fnv1a_update_u64(hash, ev.state_cost);
        hash = fnv1a_update_u64(hash, ev.transition_cost);
        for n in &ev.notes {
            note_count += 1;
            if let Some(cnt) = string_usage_counts.get_mut(&n.position.string_number) {
                *cnt += 1;
            }
            let label = n.technique.label_zh().to_string();
            *technique_counts.entry(label).or_insert(0) += 1;

            hash = fnv1a_update_u64(hash, u64::from(n.note_id));
            hash = fnv1a_update_bytes(
                hash,
                &[
                    n.midi_pitch,
                    n.position.string_number,
                    n.position.relative_fret,
                    n.position.physical_fret,
                    n.position.sounding_midi,
                    n.technique.tag_id(),
                ],
            );
        }
    }

    let mut warning_count = 0usize;
    let mut error_count = 0usize;
    for d in &solution.diagnostics {
        match d.severity {
            TablatureDiagnosticSeverity::Warning => warning_count += 1,
            TablatureDiagnosticSeverity::Error => error_count += 1,
            TablatureDiagnosticSeverity::Info => {}
        }
        hash = fnv1a_update_bytes(hash, &[d.severity.tag_id(), d.code.tag_id()]);
        if let Some(eid) = d.event_id {
            hash = fnv1a_update_u64(hash, u64::from(eid));
        }
        if let Some(nid) = d.note_id {
            hash = fnv1a_update_u64(hash, u64::from(nid));
        }
    }

    let capo_desc = if capo_fret == 0 {
        "无变调夹".to_string()
    } else if is_partial_capo {
        format!("部分变调夹第 {} 品", capo_fret)
    } else {
        format!("全横按变调夹第 {} 品", capo_fret)
    };

    let summary_zh = format!(
        "六线谱指法诊断报告：乐器={}，弦数={}，{}，有效音域=MIDI {}..={}，事件数={}，音符数={}，总代价={}，最大手型跨度={}品，换把次数={}，空弦音符={}，警告={}，错误={}，指纹=0x{:016x}",
        config.preset.label_zh(),
        config.strings.len(),
        capo_desc,
        range.lowest_playable_midi,
        range.highest_playable_midi,
        solution.assignments.len(),
        note_count,
        solution.total_cost,
        solution.max_observed_span,
        solution.total_position_shifts,
        solution.open_string_notes,
        warning_count,
        error_count,
        hash
    );

    Ok(TablatureStateSnapshot {
        preset: config.preset,
        string_count: config.strings.len(),
        capo_fret,
        is_partial_capo,
        lowest_playable_midi: range.lowest_playable_midi,
        highest_playable_midi: range.highest_playable_midi,
        event_count: solution.assignments.len(),
        note_count,
        total_cost: solution.total_cost,
        max_observed_span: solution.max_observed_span,
        string_usage_counts,
        technique_counts,
        warning_count,
        error_count,
        fingerprint_fnv1a64: hash,
        summary_zh,
    })
}

pub fn render_tablature_grid(
    config: &FretboardConfig,
    solution: &FingeringSolution,
) -> Result<String, TablatureSpecError> {
    let _ = config.validate()?;
    let mut lines = Vec::with_capacity(config.strings.len());
    let mut sorted_strings: Vec<&StringCourseSpec> = config.strings.iter().collect();
    sorted_strings.sort_by_key(|s| s.string_number);

    for course in sorted_strings {
        let mut line = format!("S{:02}|", course.string_number);
        for ev in &solution.assignments {
            let mut cell = "---".to_string();
            for n in &ev.notes {
                if n.position.string_number == course.string_number {
                    let suffix = n.technique.ascii_suffix();
                    let token = format!("{}{}", n.position.relative_fret, suffix);
                    cell = format!("{:-<3}", token);
                    break;
                }
            }
            line.push_str(&cell);
            line.push('-');
        }
        line.push('|');
        lines.push(line);
    }

    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests;
