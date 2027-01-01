use std::collections::BTreeSet;
use std::fmt;

const MAX_MIDI_PITCH: u8 = 127;
const MAX_SUPPORTED_FRET: u8 = 36;
const DEFAULT_MAX_PLAYABLE_SPAN: u8 = 5;
const DP_BEAM_WIDTH: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrettedInstrumentKind {
    AcousticGuitar6,
    ElectricGuitar6,
    ExtendedGuitar7,
    ExtendedGuitar8,
    BassGuitar4,
    BassGuitar5,
    BassGuitar6,
}

impl FrettedInstrumentKind {
    pub fn expected_string_count(self) -> usize {
        match self {
            Self::AcousticGuitar6 | Self::ElectricGuitar6 | Self::BassGuitar6 => 6,
            Self::ExtendedGuitar7 => 7,
            Self::ExtendedGuitar8 => 8,
            Self::BassGuitar4 => 4,
            Self::BassGuitar5 => 5,
        }
    }

    pub fn default_max_fret(self) -> u8 {
        match self {
            Self::AcousticGuitar6 => 20,
            Self::ElectricGuitar6 | Self::ExtendedGuitar7 | Self::ExtendedGuitar8 => 24,
            Self::BassGuitar4 | Self::BassGuitar5 | Self::BassGuitar6 => 24,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::AcousticGuitar6 => "六弦木吉他",
            Self::ElectricGuitar6 => "六弦电吉他",
            Self::ExtendedGuitar7 => "七弦电吉他",
            Self::ExtendedGuitar8 => "八弦电吉他",
            Self::BassGuitar4 => "四弦贝斯",
            Self::BassGuitar5 => "五弦贝斯",
            Self::BassGuitar6 => "六弦贝斯",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TuningPreset {
    GuitarStandard,
    GuitarDropD,
    GuitarHalfStepDown,
    GuitarOpenG,
    GuitarOpenD,
    GuitarDadgad,
    Guitar7Standard,
    Guitar8Standard,
    Bass4Standard,
    Bass4DropD,
    Bass5Standard,
    Bass6Standard,
}

impl TuningPreset {
    pub fn instrument_kind(self) -> FrettedInstrumentKind {
        match self {
            Self::GuitarStandard
            | Self::GuitarDropD
            | Self::GuitarHalfStepDown
            | Self::GuitarOpenG
            | Self::GuitarOpenD
            | Self::GuitarDadgad => FrettedInstrumentKind::ElectricGuitar6,
            Self::Guitar7Standard => FrettedInstrumentKind::ExtendedGuitar7,
            Self::Guitar8Standard => FrettedInstrumentKind::ExtendedGuitar8,
            Self::Bass4Standard | Self::Bass4DropD => FrettedInstrumentKind::BassGuitar4,
            Self::Bass5Standard => FrettedInstrumentKind::BassGuitar5,
            Self::Bass6Standard => FrettedInstrumentKind::BassGuitar6,
        }
    }

    pub fn open_pitches(self) -> Vec<u8> {
        match self {
            Self::GuitarStandard => vec![40, 45, 50, 55, 59, 64],
            Self::GuitarDropD => vec![38, 45, 50, 55, 59, 64],
            Self::GuitarHalfStepDown => vec![39, 44, 49, 54, 58, 63],
            Self::GuitarOpenG => vec![38, 43, 50, 55, 59, 62],
            Self::GuitarOpenD => vec![38, 45, 50, 54, 57, 62],
            Self::GuitarDadgad => vec![38, 45, 50, 55, 57, 62],
            Self::Guitar7Standard => vec![35, 40, 45, 50, 55, 59, 64],
            Self::Guitar8Standard => vec![30, 35, 40, 45, 50, 55, 59, 64],
            Self::Bass4Standard => vec![28, 33, 38, 43],
            Self::Bass4DropD => vec![26, 33, 38, 43],
            Self::Bass5Standard => vec![23, 28, 33, 38, 43],
            Self::Bass6Standard => vec![23, 28, 33, 38, 43, 48],
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::GuitarStandard => "吉他标准定弦",
            Self::GuitarDropD => "吉他降 D 定弦",
            Self::GuitarHalfStepDown => "吉他降半音定弦",
            Self::GuitarOpenG => "吉他开放 G 定弦",
            Self::GuitarOpenD => "吉他开放 D 定弦",
            Self::GuitarDadgad => "吉他 DADGAD 定弦",
            Self::Guitar7Standard => "七弦吉他标准定弦",
            Self::Guitar8Standard => "八弦吉他标准定弦",
            Self::Bass4Standard => "四弦贝斯标准定弦",
            Self::Bass4DropD => "四弦贝斯降 D 定弦",
            Self::Bass5Standard => "五弦贝斯标准定弦",
            Self::Bass6Standard => "六弦贝斯标准定弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabFretSpecError {
    InvalidStringCount {
        expected: usize,
        actual: usize,
    },
    InvalidStringIndex {
        string_index: usize,
        string_count: usize,
    },
    InvalidPitch {
        pitch: u8,
    },
    CapoExceedsMaxFret {
        capo_fret: u8,
        max_fret: u8,
    },
    MaxFretOutOfRange {
        max_fret: u8,
    },
    AbsoluteFretBelowCapo {
        absolute_fret: u8,
        capo_fret: u8,
    },
    FretOutOfRange {
        fret: u8,
        max_fret: u8,
    },
    InvalidWeight,
    InvalidMaxSpan {
        max_span: u8,
    },
    InvalidMaxResults,
    EmptyEvents,
    TooManySimultaneousNotes {
        note_count: usize,
        string_count: usize,
    },
    DuplicateStringAssignment {
        string_index: usize,
    },
    PitchOutOfRange {
        pitch: u8,
    },
    NoPlayableVoicing {
        event_index: usize,
    },
    NonMonotonicEventTick {
        event_index: usize,
        previous_tick: u64,
        current_tick: u64,
    },
    TransposeOverflow {
        string_index: usize,
        base_pitch: u8,
        semitones: i8,
    },
}

impl fmt::Display for TabFretSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidStringCount { expected, actual } => {
                write!(f, "琴弦数量不匹配，期望 {expected} 弦，实际 {actual} 弦")
            }
            Self::InvalidStringIndex {
                string_index,
                string_count,
            } => {
                write!(
                    f,
                    "琴弦索引 {string_index} 越界，当前乐器共有 {string_count} 弦"
                )
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "音高编号 {pitch} 超出合法范围（0 至 {MAX_MIDI_PITCH}）")
            }
            Self::CapoExceedsMaxFret {
                capo_fret,
                max_fret,
            } => {
                write!(
                    f,
                    "变调夹品位 {capo_fret} 不得大于或等于最大品位 {max_fret}"
                )
            }
            Self::MaxFretOutOfRange { max_fret } => {
                write!(f, "最大品位 {max_fret} 超出支持上限 {MAX_SUPPORTED_FRET}")
            }
            Self::AbsoluteFretBelowCapo {
                absolute_fret,
                capo_fret,
            } => {
                write!(f, "绝对品位 {absolute_fret} 低于当前变调夹品位 {capo_fret}")
            }
            Self::FretOutOfRange { fret, max_fret } => {
                write!(f, "品位 {fret} 超出可用上限 {max_fret}")
            }
            Self::InvalidWeight => write!(f, "指法代价权重配置不合法"),
            Self::InvalidMaxSpan { max_span } => {
                write!(f, "最大品位跨度 {max_span} 超出允许范围（1 至 8）")
            }
            Self::InvalidMaxResults => write!(f, "候选指法数量上限必须大于 0"),
            Self::EmptyEvents => write!(f, "输入乐句事件列表为空，无法推演指法"),
            Self::TooManySimultaneousNotes {
                note_count,
                string_count,
            } => {
                write!(
                    f,
                    "同时发声音符数量 {note_count} 超过琴弦总数 {string_count}"
                )
            }
            Self::DuplicateStringAssignment { string_index } => {
                write!(f, "同一拍内琴弦 {string_index} 被重复分配多个音符")
            }
            Self::PitchOutOfRange { pitch } => {
                write!(f, "音高编号 {pitch} 无法在当前定弦与变调夹品位范围内演奏")
            }
            Self::NoPlayableVoicing { event_index } => {
                write!(f, "第 {event_index} 个乐句事件未找到可演奏的指法组合")
            }
            Self::NonMonotonicEventTick {
                event_index,
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "第 {event_index} 个事件时刻 {current_tick} 早于前一事件时刻 {previous_tick}"
                )
            }
            Self::TransposeOverflow {
                string_index,
                base_pitch,
                semitones,
            } => {
                write!(
                    f,
                    "第 {string_index} 弦空弦音 {base_pitch} 移调 {semitones} 半音后超出范围"
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapoConfig {
    pub capo_fret: u8,
    pub max_fret: u8,
}

impl CapoConfig {
    pub fn new(capo_fret: u8, max_fret: u8) -> Result<Self, TabFretSpecError> {
        if max_fret == 0 || max_fret > MAX_SUPPORTED_FRET {
            return Err(TabFretSpecError::MaxFretOutOfRange { max_fret });
        }
        if capo_fret >= max_fret {
            return Err(TabFretSpecError::CapoExceedsMaxFret {
                capo_fret,
                max_fret,
            });
        }
        Ok(Self {
            capo_fret,
            max_fret,
        })
    }

    pub fn none_for(instrument: FrettedInstrumentKind) -> Self {
        Self {
            capo_fret: 0,
            max_fret: instrument.default_max_fret(),
        }
    }

    pub fn effective_max_relative_fret(self) -> u8 {
        self.max_fret.saturating_sub(self.capo_fret)
    }

    pub fn relative_to_absolute(self, relative_fret: u8) -> Result<u8, TabFretSpecError> {
        let max_rel = self.effective_max_relative_fret();
        if relative_fret > max_rel {
            return Err(TabFretSpecError::FretOutOfRange {
                fret: relative_fret,
                max_fret: max_rel,
            });
        }
        Ok(self.capo_fret.saturating_add(relative_fret))
    }

    pub fn absolute_to_relative(self, absolute_fret: u8) -> Result<u8, TabFretSpecError> {
        if absolute_fret > self.max_fret {
            return Err(TabFretSpecError::FretOutOfRange {
                fret: absolute_fret,
                max_fret: self.max_fret,
            });
        }
        if absolute_fret < self.capo_fret {
            return Err(TabFretSpecError::AbsoluteFretBelowCapo {
                absolute_fret,
                capo_fret: self.capo_fret,
            });
        }
        Ok(absolute_fret.saturating_sub(self.capo_fret))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTuning {
    pub instrument: FrettedInstrumentKind,
    pub open_pitches: Vec<u8>,
}

impl StringTuning {
    pub fn new(
        instrument: FrettedInstrumentKind,
        open_pitches: Vec<u8>,
    ) -> Result<Self, TabFretSpecError> {
        let expected = instrument.expected_string_count();
        if open_pitches.len() != expected {
            return Err(TabFretSpecError::InvalidStringCount {
                expected,
                actual: open_pitches.len(),
            });
        }
        for &pitch in &open_pitches {
            if pitch > MAX_MIDI_PITCH {
                return Err(TabFretSpecError::InvalidPitch { pitch });
            }
        }
        Ok(Self {
            instrument,
            open_pitches,
        })
    }

    pub fn from_preset(preset: TuningPreset) -> Result<Self, TabFretSpecError> {
        Self::new(preset.instrument_kind(), preset.open_pitches())
    }

    pub fn string_count(&self) -> usize {
        self.open_pitches.len()
    }

    pub fn tab_line_index(&self, string_index: usize) -> Result<usize, TabFretSpecError> {
        let count = self.open_pitches.len();
        if string_index >= count {
            return Err(TabFretSpecError::InvalidStringIndex {
                string_index,
                string_count: count,
            });
        }
        Ok(count.saturating_sub(1).saturating_sub(string_index))
    }

    pub fn sounding_pitch(
        &self,
        string_index: usize,
        relative_fret: u8,
        capo: CapoConfig,
    ) -> Result<u8, TabFretSpecError> {
        let open = self.open_pitches.get(string_index).copied().ok_or(
            TabFretSpecError::InvalidStringIndex {
                string_index,
                string_count: self.open_pitches.len(),
            },
        )?;
        let abs_fret = capo.relative_to_absolute(relative_fret)?;
        let pitch = u16::from(open).saturating_add(u16::from(abs_fret));
        if pitch > u16::from(MAX_MIDI_PITCH) {
            return Err(TabFretSpecError::InvalidPitch {
                pitch: MAX_MIDI_PITCH,
            });
        }
        Ok(pitch as u8)
    }

    pub fn shifted(&self, semitones: i8) -> Result<Self, TabFretSpecError> {
        let mut next = Vec::with_capacity(self.open_pitches.len());
        for (idx, &base) in self.open_pitches.iter().enumerate() {
            let shifted = i16::from(base).saturating_add(i16::from(semitones));
            if shifted < 0 || shifted > i16::from(MAX_MIDI_PITCH) {
                return Err(TabFretSpecError::TransposeOverflow {
                    string_index: idx,
                    base_pitch: base,
                    semitones,
                });
            }
            next.push(shifted as u8);
        }
        Self::new(self.instrument, next)
    }

    pub fn effective_open_pitches(&self, capo: CapoConfig) -> Result<Vec<u8>, TabFretSpecError> {
        let mut out = Vec::with_capacity(self.open_pitches.len());
        for idx in 0..self.open_pitches.len() {
            out.push(self.sounding_pitch(idx, 0, capo)?);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FingerNumber {
    Open,
    Index,
    Middle,
    Ring,
    Pinky,
    Thumb,
}

impl FingerNumber {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "空弦",
            Self::Index => "食指",
            Self::Middle => "中指",
            Self::Ring => "无名指",
            Self::Pinky => "小指",
            Self::Thumb => "拇指",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TechniqueTag {
    Normal,
    HammerOn,
    PullOff,
    SlideUp,
    SlideDown,
    Bend,
    Vibrato,
    NaturalHarmonic,
    PalmMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpanComfortLevel {
    Comfortable,
    Moderate,
    Stretched,
    Extreme,
}

impl SpanComfortLevel {
    pub fn from_span(span_frets: u8) -> Self {
        match span_frets {
            0..=3 => Self::Comfortable,
            4 => Self::Moderate,
            5 => Self::Stretched,
            _ => Self::Extreme,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FretPosition {
    pub string_index: usize,
    pub relative_fret: u8,
    pub sounding_pitch: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignedNote {
    pub position: FretPosition,
    pub finger: FingerNumber,
    pub technique: TechniqueTag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandPosture {
    pub anchor_fret: u8,
    pub span_frets: u8,
    pub uses_open_strings: bool,
    pub uses_barre: bool,
    pub barre_fret: Option<u8>,
}

impl HandPosture {
    pub fn comfort_level(self) -> SpanComfortLevel {
        SpanComfortLevel::from_span(self.span_frets)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostWeights {
    pub span_per_fret: u32,
    pub stretch_bonus_penalty: u32,
    pub high_position_per_fret: u32,
    pub shift_per_fret: u32,
    pub string_spread_per_gap: u32,
    pub barre_penalty: u32,
    pub open_string_bonus: u32,
}

impl CostWeights {
    pub fn balanced() -> Self {
        Self {
            span_per_fret: 120,
            stretch_bonus_penalty: 350,
            high_position_per_fret: 18,
            shift_per_fret: 90,
            string_spread_per_gap: 24,
            barre_penalty: 160,
            open_string_bonus: 70,
        }
    }

    pub fn validate(self) -> Result<(), TabFretSpecError> {
        if self.span_per_fret == 0 && self.high_position_per_fret == 0 && self.shift_per_fret == 0 {
            return Err(TabFretSpecError::InvalidWeight);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FingeringCostBreakdown {
    pub span_cost: u32,
    pub position_cost: u32,
    pub shift_cost: u32,
    pub string_spread_cost: u32,
    pub barre_cost: u32,
    pub open_bonus_applied: u32,
    pub total_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordVoicing {
    pub assignments: Vec<AssignedNote>,
    pub posture: HandPosture,
    pub cost: FingeringCostBreakdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabEvent {
    pub event_index: usize,
    pub tick: u64,
    pub pitches: Vec<u8>,
    pub technique: TechniqueTag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapoConversionCandidate {
    pub source_position: FretPosition,
    pub target_position: FretPosition,
    pub fret_delta: i16,
    pub is_same_string: bool,
}

pub fn candidate_positions_for_pitch(
    tuning: &StringTuning,
    capo: CapoConfig,
    pitch: u8,
) -> Result<Vec<FretPosition>, TabFretSpecError> {
    if pitch > MAX_MIDI_PITCH {
        return Err(TabFretSpecError::InvalidPitch { pitch });
    }
    let max_rel = capo.effective_max_relative_fret();
    let mut positions = Vec::new();
    for (string_index, &open_pitch) in tuning.open_pitches.iter().enumerate() {
        let capo_open = u16::from(open_pitch).saturating_add(u16::from(capo.capo_fret));
        if u16::from(pitch) < capo_open {
            continue;
        }
        let rel = u16::from(pitch).saturating_sub(capo_open);
        if rel <= u16::from(max_rel) {
            positions.push(FretPosition {
                string_index,
                relative_fret: rel as u8,
                sounding_pitch: pitch,
            });
        }
    }
    if positions.is_empty() {
        return Err(TabFretSpecError::PitchOutOfRange { pitch });
    }
    Ok(positions)
}

pub fn convert_position_with_capo(
    source_tuning: &StringTuning,
    source_capo: CapoConfig,
    source_position: FretPosition,
    target_tuning: &StringTuning,
    target_capo: CapoConfig,
) -> Result<Vec<CapoConversionCandidate>, TabFretSpecError> {
    let sounding = source_tuning.sounding_pitch(
        source_position.string_index,
        source_position.relative_fret,
        source_capo,
    )?;
    let normalized_source = FretPosition {
        string_index: source_position.string_index,
        relative_fret: source_position.relative_fret,
        sounding_pitch: sounding,
    };
    let targets = candidate_positions_for_pitch(target_tuning, target_capo, sounding)?;
    let mut results = Vec::with_capacity(targets.len());
    for target_position in targets {
        let fret_delta =
            i16::from(target_position.relative_fret) - i16::from(normalized_source.relative_fret);
        let is_same_string = target_position.string_index == normalized_source.string_index;
        results.push(CapoConversionCandidate {
            source_position: normalized_source,
            target_position,
            fret_delta,
            is_same_string,
        });
    }
    results.sort_by_key(|item| {
        (
            !item.is_same_string,
            item.fret_delta.unsigned_abs(),
            item.target_position.relative_fret,
            item.target_position.string_index,
        )
    });
    Ok(results)
}

pub fn recommend_capo_fret(
    tuning: &StringTuning,
    max_fret: u8,
    pitches: &[u8],
) -> Result<u8, TabFretSpecError> {
    if pitches.is_empty() {
        return Err(TabFretSpecError::EmptyEvents);
    }
    if max_fret == 0 || max_fret > MAX_SUPPORTED_FRET {
        return Err(TabFretSpecError::MaxFretOutOfRange { max_fret });
    }
    let mut unique_pitches = BTreeSet::new();
    for &pitch in pitches {
        if pitch > MAX_MIDI_PITCH {
            return Err(TabFretSpecError::InvalidPitch { pitch });
        }
        unique_pitches.insert(pitch);
    }
    let weights = CostWeights::balanced();
    let max_capo = max_fret.saturating_sub(1).min(12);
    let mut best: Option<(u32, u32, u8)> = None;
    for capo_fret in 0..=max_capo {
        let capo = CapoConfig::new(capo_fret, max_fret)?;
        let mut open_hits: u32 = 0;
        let mut total_min_fret: u32 = 0;
        let mut feasible = true;
        for &pitch in &unique_pitches {
            match candidate_positions_for_pitch(tuning, capo, pitch) {
                Ok(cands) => {
                    let min_rel = cands
                        .iter()
                        .map(|p| p.relative_fret)
                        .min()
                        .unwrap_or(max_fret);
                    if min_rel == 0 {
                        open_hits = open_hits.saturating_add(1);
                    }
                    total_min_fret = total_min_fret.saturating_add(u32::from(min_rel));
                }
                Err(_) => {
                    feasible = false;
                    break;
                }
            }
        }
        if !feasible {
            continue;
        }
        let penalty = total_min_fret
            .saturating_mul(weights.high_position_per_fret)
            .saturating_add(u32::from(capo_fret).saturating_mul(8))
            .saturating_sub(open_hits.saturating_mul(weights.open_string_bonus));
        let candidate_key = (penalty, total_min_fret, capo_fret);
        if best.is_none_or(|current| candidate_key < current) {
            best = Some(candidate_key);
        }
    }
    best.map(|(_, _, capo)| capo)
        .ok_or(TabFretSpecError::NoPlayableVoicing { event_index: 0 })
}

pub fn assign_fingers_for_positions(
    positions: &[FretPosition],
    technique: TechniqueTag,
) -> Result<(Vec<AssignedNote>, HandPosture), TabFretSpecError> {
    let mut seen_strings = BTreeSet::new();
    let mut sorted = positions.to_vec();
    for pos in &sorted {
        if !seen_strings.insert(pos.string_index) {
            return Err(TabFretSpecError::DuplicateStringAssignment {
                string_index: pos.string_index,
            });
        }
    }
    sorted.sort_by_key(|p| (p.string_index, p.relative_fret));

    let uses_open_strings = sorted.iter().any(|p| p.relative_fret == 0);
    let fretted: Vec<&FretPosition> = sorted.iter().filter(|p| p.relative_fret > 0).collect();

    if fretted.is_empty() {
        let assignments = sorted
            .into_iter()
            .map(|position| AssignedNote {
                position,
                finger: FingerNumber::Open,
                technique,
            })
            .collect();
        let posture = HandPosture {
            anchor_fret: 0,
            span_frets: 0,
            uses_open_strings,
            uses_barre: false,
            barre_fret: None,
        };
        return Ok((assignments, posture));
    }

    let min_fret = fretted.iter().map(|p| p.relative_fret).min().unwrap_or(0);
    let max_fret = fretted
        .iter()
        .map(|p| p.relative_fret)
        .max()
        .unwrap_or(min_fret);
    let span_frets = max_fret.saturating_sub(min_fret);
    let count_on_min = fretted
        .iter()
        .filter(|p| p.relative_fret == min_fret)
        .count();
    let uses_barre = count_on_min >= 2 && (fretted.len() >= 4 || count_on_min >= 3);
    let barre_fret = if uses_barre { Some(min_fret) } else { None };

    let mut assignments = Vec::with_capacity(sorted.len());
    for position in sorted {
        let finger = if position.relative_fret == 0 {
            FingerNumber::Open
        } else if uses_barre && position.relative_fret == min_fret {
            FingerNumber::Index
        } else {
            let offset = position.relative_fret.saturating_sub(min_fret);
            match offset {
                0 => FingerNumber::Index,
                1 => FingerNumber::Middle,
                2 => FingerNumber::Ring,
                3 => FingerNumber::Pinky,
                _ => FingerNumber::Pinky,
            }
        };
        assignments.push(AssignedNote {
            position,
            finger,
            technique,
        });
    }

    let posture = HandPosture {
        anchor_fret: min_fret,
        span_frets,
        uses_open_strings,
        uses_barre,
        barre_fret,
    };
    Ok((assignments, posture))
}

pub fn evaluate_voicing_cost(
    assignments: &[AssignedNote],
    posture: HandPosture,
    prev_posture: Option<HandPosture>,
    weights: CostWeights,
) -> Result<FingeringCostBreakdown, TabFretSpecError> {
    weights.validate()?;

    let mut span_cost = u32::from(posture.span_frets).saturating_mul(weights.span_per_fret);
    if posture.span_frets > 3 {
        let extra = u32::from(posture.span_frets.saturating_sub(3));
        span_cost = span_cost.saturating_add(extra.saturating_mul(weights.stretch_bonus_penalty));
    }

    let position_cost =
        u32::from(posture.anchor_fret).saturating_mul(weights.high_position_per_fret);

    let shift_cost = match prev_posture {
        Some(prev) if prev.anchor_fret > 0 && posture.anchor_fret > 0 => {
            let delta = prev.anchor_fret.abs_diff(posture.anchor_fret);
            u32::from(delta).saturating_mul(weights.shift_per_fret)
        }
        _ => 0,
    };

    let mut string_spread_cost = 0u32;
    if assignments.len() >= 2 {
        let mut strings: Vec<usize> = assignments
            .iter()
            .map(|a| a.position.string_index)
            .collect();
        strings.sort_unstable();
        for pair in strings.windows(2) {
            let gap = pair[1].saturating_sub(pair[0]);
            if gap > 1 {
                string_spread_cost = string_spread_cost.saturating_add(
                    (gap.saturating_sub(1) as u32).saturating_mul(weights.string_spread_per_gap),
                );
            }
        }
    }

    let barre_cost = if posture.uses_barre {
        weights.barre_penalty
    } else {
        0
    };

    let open_count = assignments
        .iter()
        .filter(|a| a.position.relative_fret == 0)
        .count() as u32;
    let open_bonus_applied = open_count.saturating_mul(weights.open_string_bonus);

    let raw_total = span_cost
        .saturating_add(position_cost)
        .saturating_add(shift_cost)
        .saturating_add(string_spread_cost)
        .saturating_add(barre_cost);
    let total_cost = raw_total.saturating_sub(open_bonus_applied);

    Ok(FingeringCostBreakdown {
        span_cost,
        position_cost,
        shift_cost,
        string_spread_cost,
        barre_cost,
        open_bonus_applied,
        total_cost,
    })
}

fn voicing_signature(assignments: &[AssignedNote]) -> Vec<(usize, u8)> {
    assignments
        .iter()
        .map(|a| (a.position.string_index, a.position.relative_fret))
        .collect()
}

fn backtrack_voicings(
    note_candidates: &[Vec<FretPosition>],
    depth: usize,
    used_strings: &mut BTreeSet<usize>,
    current: &mut Vec<FretPosition>,
    max_span: u8,
    technique: TechniqueTag,
    prev_posture: Option<HandPosture>,
    weights: CostWeights,
    results: &mut Vec<ChordVoicing>,
) -> Result<(), TabFretSpecError> {
    if depth == note_candidates.len() {
        let (assignments, posture) = assign_fingers_for_positions(current, technique)?;
        if posture.span_frets > max_span {
            return Ok(());
        }
        let cost = evaluate_voicing_cost(&assignments, posture, prev_posture, weights)?;
        results.push(ChordVoicing {
            assignments,
            posture,
            cost,
        });
        return Ok(());
    }

    for &pos in &note_candidates[depth] {
        if used_strings.contains(&pos.string_index) {
            continue;
        }
        if pos.relative_fret > 0 {
            let mut min_f = pos.relative_fret;
            let mut max_f = pos.relative_fret;
            for existing in current.iter() {
                if existing.relative_fret > 0 {
                    min_f = min_f.min(existing.relative_fret);
                    max_f = max_f.max(existing.relative_fret);
                }
            }
            if max_f.saturating_sub(min_f) > max_span {
                continue;
            }
        }
        used_strings.insert(pos.string_index);
        current.push(pos);
        backtrack_voicings(
            note_candidates,
            depth + 1,
            used_strings,
            current,
            max_span,
            technique,
            prev_posture,
            weights,
            results,
        )?;
        current.pop();
        used_strings.remove(&pos.string_index);
    }
    Ok(())
}

pub fn infer_chord_voicings(
    tuning: &StringTuning,
    capo: CapoConfig,
    pitches: &[u8],
    technique: TechniqueTag,
    prev_posture: Option<HandPosture>,
    weights: CostWeights,
    max_span: u8,
    max_results: usize,
) -> Result<Vec<ChordVoicing>, TabFretSpecError> {
    weights.validate()?;
    if max_span == 0 || max_span > 8 {
        return Err(TabFretSpecError::InvalidMaxSpan { max_span });
    }
    if max_results == 0 {
        return Err(TabFretSpecError::InvalidMaxResults);
    }
    let mut unique_pitches = BTreeSet::new();
    for &pitch in pitches {
        if pitch > MAX_MIDI_PITCH {
            return Err(TabFretSpecError::InvalidPitch { pitch });
        }
        unique_pitches.insert(pitch);
    }
    if unique_pitches.is_empty() {
        return Err(TabFretSpecError::EmptyEvents);
    }
    if unique_pitches.len() > tuning.string_count() {
        return Err(TabFretSpecError::TooManySimultaneousNotes {
            note_count: unique_pitches.len(),
            string_count: tuning.string_count(),
        });
    }

    let mut note_candidates = Vec::with_capacity(unique_pitches.len());
    for pitch in unique_pitches {
        note_candidates.push(candidate_positions_for_pitch(tuning, capo, pitch)?);
    }

    let mut used_strings = BTreeSet::new();
    let mut current = Vec::with_capacity(note_candidates.len());
    let mut results = Vec::new();
    backtrack_voicings(
        &note_candidates,
        0,
        &mut used_strings,
        &mut current,
        max_span,
        technique,
        prev_posture,
        weights,
        &mut results,
    )?;

    if results.is_empty() {
        return Err(TabFretSpecError::NoPlayableVoicing { event_index: 0 });
    }

    results.sort_by(|a, b| {
        a.cost
            .total_cost
            .cmp(&b.cost.total_cost)
            .then_with(|| a.posture.anchor_fret.cmp(&b.posture.anchor_fret))
            .then_with(|| voicing_signature(&a.assignments).cmp(&voicing_signature(&b.assignments)))
    });
    results.truncate(max_results);
    Ok(results)
}

pub fn infer_phrase_fingering(
    tuning: &StringTuning,
    capo: CapoConfig,
    events: &[TabEvent],
    weights: CostWeights,
) -> Result<Vec<ChordVoicing>, TabFretSpecError> {
    weights.validate()?;
    if events.is_empty() {
        return Err(TabFretSpecError::EmptyEvents);
    }

    let mut previous_tick: Option<u64> = None;
    for event in events {
        if let Some(prev) = previous_tick
            && event.tick < prev
        {
            return Err(TabFretSpecError::NonMonotonicEventTick {
                event_index: event.event_index,
                previous_tick: prev,
                current_tick: event.tick,
            });
        }
        previous_tick = Some(event.tick);
    }

    let mut layers: Vec<Vec<ChordVoicing>> = Vec::with_capacity(events.len());
    for event in events {
        let candidates = infer_chord_voicings(
            tuning,
            capo,
            &event.pitches,
            event.technique,
            None,
            weights,
            DEFAULT_MAX_PLAYABLE_SPAN,
            DP_BEAM_WIDTH,
        )
        .map_err(|err| match err {
            TabFretSpecError::NoPlayableVoicing { .. } => TabFretSpecError::NoPlayableVoicing {
                event_index: event.event_index,
            },
            other => other,
        })?;
        layers.push(candidates);
    }

    let mut dp_costs: Vec<Vec<u32>> = Vec::with_capacity(layers.len());
    let mut dp_back: Vec<Vec<Option<usize>>> = Vec::with_capacity(layers.len());

    let first_costs: Vec<u32> = layers[0].iter().map(|v| v.cost.total_cost).collect();
    let first_back: Vec<Option<usize>> = vec![None; layers[0].len()];
    dp_costs.push(first_costs);
    dp_back.push(first_back);

    for step in 1..layers.len() {
        let prev_layer = &layers[step - 1];
        let prev_costs = &dp_costs[step - 1];
        let curr_layer = &layers[step];
        let mut curr_costs = Vec::with_capacity(curr_layer.len());
        let mut curr_back = Vec::with_capacity(curr_layer.len());

        for curr_voicing in curr_layer {
            let mut best_cost = u32::MAX;
            let mut best_prev = 0usize;
            for (prev_idx, prev_voicing) in prev_layer.iter().enumerate() {
                let eval = evaluate_voicing_cost(
                    &curr_voicing.assignments,
                    curr_voicing.posture,
                    Some(prev_voicing.posture),
                    weights,
                )?;
                let total = prev_costs[prev_idx].saturating_add(eval.total_cost);
                if total < best_cost {
                    best_cost = total;
                    best_prev = prev_idx;
                }
            }
            curr_costs.push(best_cost);
            curr_back.push(Some(best_prev));
        }

        dp_costs.push(curr_costs);
        dp_back.push(curr_back);
    }

    let last_step = layers.len() - 1;
    let mut best_last_idx = 0usize;
    let mut best_last_cost = u32::MAX;
    for (idx, &cost) in dp_costs[last_step].iter().enumerate() {
        if cost < best_last_cost {
            best_last_cost = cost;
            best_last_idx = idx;
        }
    }

    let mut chosen_indices = vec![0usize; layers.len()];
    let mut cursor = best_last_idx;
    for step in (0..layers.len()).rev() {
        chosen_indices[step] = cursor;
        if let Some(prev_idx) = dp_back[step][cursor] {
            cursor = prev_idx;
        }
    }

    let mut path = Vec::with_capacity(layers.len());
    let mut prev_posture: Option<HandPosture> = None;
    for (step, &idx) in chosen_indices.iter().enumerate() {
        let mut voicing = layers[step][idx].clone();
        voicing.cost =
            evaluate_voicing_cost(&voicing.assignments, voicing.posture, prev_posture, weights)?;
        prev_posture = Some(voicing.posture);
        path.push(voicing);
    }
    Ok(path)
}

#[cfg(test)]
mod tests;
