use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpecError {
    InvalidAlter(i8),
    InvalidOctave(i8),
    InvalidMidi(i16),
    InvalidKeyFifths(i8),
    EmptyAllowedClefs,
    InitialClefNotAllowed(ClefKind),
    EmptyWindow,
    NumericOverflow(&'static str),
    InvalidPolicy(&'static str),
    UnsupportedInterval(i8, i8),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAlter(alter) => write!(f, "变音记号偏移超出支持范围：{}", alter),
            Self::InvalidOctave(octave) => write!(f, "八度编号超出支持范围：{}", octave),
            Self::InvalidMidi(midi) => write!(f, "音高对应的 MIDI 编号越界：{}", midi),
            Self::InvalidKeyFifths(fifths) => {
                write!(f, "调号五度圈索引超出支持范围：{}", fifths)
            }
            Self::EmptyAllowedClefs => write!(f, "允许的谱号集合不能为空"),
            Self::InitialClefNotAllowed(clef) => {
                write!(f, "初始谱号不在允许的谱号集合中：{}", clef.display_name())
            }
            Self::EmptyWindow => write!(f, "谱号评估窗口至少需要包含一个音高"),
            Self::NumericOverflow(label) => write!(f, "数值计算发生溢出：{}", label),
            Self::InvalidPolicy(reason) => write!(f, "谱号切换策略无效：{}", reason),
            Self::UnsupportedInterval(diatonic, semitones) => {
                write!(
                    f,
                    "无法识别的移调音程（自然音级偏移={}，半音偏移={}）",
                    diatonic, semitones
                )
            }
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl NoteLetter {
    pub fn index(self) -> i32 {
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

    pub fn from_index(index: i32) -> Self {
        match index.rem_euclid(7) {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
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

    pub fn fifths_value(self) -> i8 {
        match self {
            Self::F => -1,
            Self::C => 0,
            Self::G => 1,
            Self::D => 2,
            Self::A => 3,
            Self::E => 4,
            Self::B => 5,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpelledPitch {
    letter: NoteLetter,
    alter: i8,
    octave: i8,
}

impl SpelledPitch {
    pub fn new(letter: NoteLetter, alter: i8, octave: i8) -> Result<Self, SpecError> {
        if !(-2..=2).contains(&alter) {
            return Err(SpecError::InvalidAlter(alter));
        }
        if !(-1..=10).contains(&octave) {
            return Err(SpecError::InvalidOctave(octave));
        }
        let pitch = Self {
            letter,
            alter,
            octave,
        };
        let _ = pitch.midi_number()?;
        Ok(pitch)
    }

    pub fn letter(self) -> NoteLetter {
        self.letter
    }

    pub fn alter(self) -> i8 {
        self.alter
    }

    pub fn octave(self) -> i8 {
        self.octave
    }

    pub fn diatonic_position(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.index()
    }

    pub fn midi_number(self) -> Result<i16, SpecError> {
        let base = (i16::from(self.octave) + 1) * 12;
        let midi = base + self.letter.semitone_offset() + i16::from(self.alter);
        if !(0..=127).contains(&midi) {
            return Err(SpecError::InvalidMidi(midi));
        }
        Ok(midi)
    }

    pub fn format_label(self) -> String {
        let accidental = match self.alter {
            -2 => "bb",
            -1 => "b",
            0 => "",
            1 => "#",
            2 => "##",
            _ => "?",
        };
        format!("{}{}{}", self.letter.label(), accidental, self.octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeySignature {
    fifths: i8,
}

impl KeySignature {
    pub fn new(fifths: i8) -> Result<Self, SpecError> {
        if !(-7..=7).contains(&fifths) {
            return Err(SpecError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths })
    }

    pub fn new_extended(fifths: i8) -> Result<Self, SpecError> {
        if !(-15..=15).contains(&fifths) {
            return Err(SpecError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn enharmonic_normalize(self) -> Result<Self, SpecError> {
        let mut normalized = self.fifths;
        while normalized > 7 {
            normalized -= 12;
        }
        while normalized < -7 {
            normalized += 12;
        }
        Self::new(normalized)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchMode {
    Concert,
    Written,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TranspositionOffset {
    diatonic_steps: i8,
    semitones: i8,
    concert_minus_written_fifths: i8,
}

impl TranspositionOffset {
    pub fn new(diatonic_steps: i8, semitones: i8) -> Result<Self, SpecError> {
        let base_pos = 4 * 7;
        let target_pos = base_pos + i32::from(diatonic_steps);
        let target_octave = target_pos.div_euclid(7);
        let target_letter = NoteLetter::from_index(target_pos.rem_euclid(7));
        let natural_midi = (target_octave + 1) * 12 + i32::from(target_letter.semitone_offset());
        let expected_midi = 60 + i32::from(semitones);
        let alter_i32 = expected_midi - natural_midi;
        if !(-2..=2).contains(&alter_i32) {
            return Err(SpecError::UnsupportedInterval(diatonic_steps, semitones));
        }
        let alter = alter_i32 as i8;
        let concert_minus_written_fifths = target_letter.fifths_value() + 7 * alter;
        Ok(Self {
            diatonic_steps,
            semitones,
            concert_minus_written_fifths,
        })
    }

    pub fn diatonic_steps(self) -> i8 {
        self.diatonic_steps
    }

    pub fn semitones(self) -> i8 {
        self.semitones
    }

    pub fn concert_minus_written_fifths(self) -> i8 {
        self.concert_minus_written_fifths
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransposingInstrument {
    CConcert,
    BbClarinet,
    BbTrumpet,
    BbSopranoSax,
    BbTenorSax,
    BbBassClarinet,
    EbClarinet,
    EbAltoSax,
    EbBaritoneSax,
    EbHorn,
    FHorn,
    FEnglishHorn,
    AClarinet,
    GAltoFlute,
}

impl TransposingInstrument {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::CConcert => "C 调实音乐器",
            Self::BbClarinet => "降 B 调单簧管",
            Self::BbTrumpet => "降 B 调小号",
            Self::BbSopranoSax => "降 B 调高音萨克斯",
            Self::BbTenorSax => "降 B 调次中音萨克斯",
            Self::BbBassClarinet => "降 B 调低音单簧管",
            Self::EbClarinet => "降 E 调单簧管",
            Self::EbAltoSax => "降 E 调中音萨克斯",
            Self::EbBaritoneSax => "降 E 调上低音萨克斯",
            Self::EbHorn => "降 E 调圆号",
            Self::FHorn => "F 调圆号",
            Self::FEnglishHorn => "F 调英国管",
            Self::AClarinet => "A 调单簧管",
            Self::GAltoFlute => "G 调中音长笛",
        }
    }

    pub fn key_family(self) -> &'static str {
        match self {
            Self::CConcert => "C",
            Self::BbClarinet
            | Self::BbTrumpet
            | Self::BbSopranoSax
            | Self::BbTenorSax
            | Self::BbBassClarinet => "Bb",
            Self::EbClarinet | Self::EbAltoSax | Self::EbBaritoneSax | Self::EbHorn => "Eb",
            Self::FHorn | Self::FEnglishHorn => "F",
            Self::AClarinet => "A",
            Self::GAltoFlute => "G",
        }
    }

    pub fn offset(self) -> TranspositionOffset {
        match self {
            Self::CConcert => TranspositionOffset {
                diatonic_steps: 0,
                semitones: 0,
                concert_minus_written_fifths: 0,
            },
            Self::BbClarinet | Self::BbTrumpet | Self::BbSopranoSax => TranspositionOffset {
                diatonic_steps: -1,
                semitones: -2,
                concert_minus_written_fifths: -2,
            },
            Self::BbTenorSax | Self::BbBassClarinet => TranspositionOffset {
                diatonic_steps: -8,
                semitones: -14,
                concert_minus_written_fifths: -2,
            },
            Self::EbClarinet => TranspositionOffset {
                diatonic_steps: 2,
                semitones: 3,
                concert_minus_written_fifths: -3,
            },
            Self::EbAltoSax | Self::EbHorn => TranspositionOffset {
                diatonic_steps: -5,
                semitones: -9,
                concert_minus_written_fifths: -3,
            },
            Self::EbBaritoneSax => TranspositionOffset {
                diatonic_steps: -12,
                semitones: -21,
                concert_minus_written_fifths: -3,
            },
            Self::FHorn | Self::FEnglishHorn => TranspositionOffset {
                diatonic_steps: -4,
                semitones: -7,
                concert_minus_written_fifths: -1,
            },
            Self::AClarinet => TranspositionOffset {
                diatonic_steps: -2,
                semitones: -3,
                concert_minus_written_fifths: 3,
            },
            Self::GAltoFlute => TranspositionOffset {
                diatonic_steps: -3,
                semitones: -5,
                concert_minus_written_fifths: 1,
            },
        }
    }

    pub fn default_clef(self) -> ClefKind {
        match self {
            Self::EbBaritoneSax => ClefKind::Treble,
            Self::BbBassClarinet => ClefKind::Treble,
            _ => ClefKind::Treble,
        }
    }

    pub fn all_presets() -> Vec<Self> {
        vec![
            Self::CConcert,
            Self::BbClarinet,
            Self::BbTrumpet,
            Self::BbSopranoSax,
            Self::BbTenorSax,
            Self::BbBassClarinet,
            Self::EbClarinet,
            Self::EbAltoSax,
            Self::EbBaritoneSax,
            Self::EbHorn,
            Self::FHorn,
            Self::FEnglishHorn,
            Self::AClarinet,
            Self::GAltoFlute,
        ]
    }
}

fn shift_pitch(
    pitch: SpelledPitch,
    diatonic_delta: i8,
    semitone_delta: i8,
) -> Result<SpelledPitch, SpecError> {
    let target_pos = pitch.diatonic_position() + i32::from(diatonic_delta);
    let target_octave_i32 = target_pos.div_euclid(7);
    let target_letter = NoteLetter::from_index(target_pos.rem_euclid(7));
    if !(-1..=10).contains(&target_octave_i32) {
        return Err(SpecError::InvalidOctave(
            target_octave_i32.clamp(-128, 127) as i8
        ));
    }
    let source_midi = i32::from(pitch.midi_number()?);
    let target_midi = source_midi + i32::from(semitone_delta);
    if !(0..=127).contains(&target_midi) {
        return Err(SpecError::InvalidMidi(
            target_midi.clamp(-32768, 32767) as i16
        ));
    }
    let natural_midi = (target_octave_i32 + 1) * 12 + i32::from(target_letter.semitone_offset());
    let alter_i32 = target_midi - natural_midi;
    if !(-2..=2).contains(&alter_i32) {
        return Err(SpecError::InvalidAlter(alter_i32.clamp(-128, 127) as i8));
    }
    SpelledPitch::new(target_letter, alter_i32 as i8, target_octave_i32 as i8)
}

pub fn written_to_concert(
    written: SpelledPitch,
    instrument: TransposingInstrument,
) -> Result<SpelledPitch, SpecError> {
    let offset = instrument.offset();
    shift_pitch(written, offset.diatonic_steps, offset.semitones)
}

pub fn concert_to_written(
    concert: SpelledPitch,
    instrument: TransposingInstrument,
) -> Result<SpelledPitch, SpecError> {
    let offset = instrument.offset();
    let neg_diatonic = offset
        .diatonic_steps
        .checked_neg()
        .ok_or(SpecError::NumericOverflow("自然音级偏移取反"))?;
    let neg_semitones = offset
        .semitones
        .checked_neg()
        .ok_or(SpecError::NumericOverflow("半音偏移取反"))?;
    shift_pitch(concert, neg_diatonic, neg_semitones)
}

pub fn convert_pitch(
    pitch: SpelledPitch,
    from: PitchMode,
    to: PitchMode,
    instrument: TransposingInstrument,
) -> Result<SpelledPitch, SpecError> {
    match (from, to) {
        (PitchMode::Concert, PitchMode::Concert) | (PitchMode::Written, PitchMode::Written) => {
            Ok(pitch)
        }
        (PitchMode::Written, PitchMode::Concert) => written_to_concert(pitch, instrument),
        (PitchMode::Concert, PitchMode::Written) => concert_to_written(pitch, instrument),
    }
}

pub fn convert_key_written_to_concert(
    written_key: KeySignature,
    instrument: TransposingInstrument,
) -> Result<KeySignature, SpecError> {
    let delta = instrument.offset().concert_minus_written_fifths;
    let concert_fifths = written_key
        .fifths()
        .checked_add(delta)
        .ok_or(SpecError::NumericOverflow("调号实音转换"))?;
    KeySignature::new_extended(concert_fifths)
}

pub fn convert_key_concert_to_written(
    concert_key: KeySignature,
    instrument: TransposingInstrument,
) -> Result<KeySignature, SpecError> {
    let delta = instrument.offset().concert_minus_written_fifths;
    let written_fifths = concert_key
        .fifths()
        .checked_sub(delta)
        .ok_or(SpecError::NumericOverflow("调号记谱转换"))?;
    KeySignature::new_extended(written_fifths)
}

pub fn convert_key_written_to_concert_normalized(
    written_key: KeySignature,
    instrument: TransposingInstrument,
) -> Result<KeySignature, SpecError> {
    convert_key_written_to_concert(written_key, instrument)?.enharmonic_normalize()
}

pub fn convert_key_concert_to_written_normalized(
    concert_key: KeySignature,
    instrument: TransposingInstrument,
) -> Result<KeySignature, SpecError> {
    convert_key_concert_to_written(concert_key, instrument)?.enharmonic_normalize()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    Treble8va,
    Treble8vb,
    Bass8va,
    Bass8vb,
}

impl ClefKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Bass => "低音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Treble8va => "高八度高音谱号",
            Self::Treble8vb => "低八度高音谱号",
            Self::Bass8va => "高八度低音谱号",
            Self::Bass8vb => "低八度低音谱号",
        }
    }

    pub fn bottom_line_diatonic(self) -> i32 {
        match self {
            Self::Treble => 4 * 7 + 2,
            Self::Bass => 2 * 7 + 4,
            Self::Alto => 3 * 7 + 3,
            Self::Tenor => 3 * 7 + 1,
            Self::Treble8va => 5 * 7 + 2,
            Self::Treble8vb => 3 * 7 + 2,
            Self::Bass8va => 3 * 7 + 4,
            Self::Bass8vb => 1 * 7 + 4,
        }
    }

    pub fn middle_line_diatonic(self) -> i32 {
        self.bottom_line_diatonic() + 4
    }

    pub fn is_octave_clef(self) -> bool {
        matches!(
            self,
            Self::Treble8va | Self::Treble8vb | Self::Bass8va | Self::Bass8vb
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedgerLineCount {
    staff_step: i32,
    above: u8,
    below: u8,
    total: u8,
}

impl LedgerLineCount {
    pub fn staff_step(self) -> i32 {
        self.staff_step
    }

    pub fn above(self) -> u8 {
        self.above
    }

    pub fn below(self) -> u8 {
        self.below
    }

    pub fn total(self) -> u8 {
        self.total
    }
}

pub fn calculate_ledger_lines(pitch: SpelledPitch, clef: ClefKind) -> LedgerLineCount {
    let staff_step = pitch.diatonic_position() - clef.bottom_line_diatonic();
    let above_i32 = if staff_step >= 10 {
        (staff_step - 8) / 2
    } else {
        0
    };
    let below_i32 = if staff_step <= -2 {
        (-staff_step) / 2
    } else {
        0
    };
    let above = above_i32.clamp(0, 255) as u8;
    let below = below_i32.clamp(0, 255) as u8;
    let total = above.saturating_add(below);
    LedgerLineCount {
        staff_step,
        above,
        below,
        total,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefSwitchPolicy {
    pub allowed_clefs: BTreeSet<ClefKind>,
    pub switch_hysteresis_cost: u32,
    pub switch_transition_cost: u32,
    pub min_hold_windows: usize,
    pub max_preferred_ledger_lines: u8,
    pub ledger_cost_linear: u32,
    pub ledger_cost_excess: u32,
    pub octave_clef_penalty: u32,
    pub distance_weight: u32,
    pub hard_override_ledger_lines: Option<u8>,
    pub clef_preference_penalty: BTreeMap<ClefKind, u32>,
}

impl ClefSwitchPolicy {
    pub fn default_orchestral() -> Self {
        let mut allowed_clefs = BTreeSet::new();
        allowed_clefs.insert(ClefKind::Treble);
        allowed_clefs.insert(ClefKind::Bass);
        allowed_clefs.insert(ClefKind::Alto);
        allowed_clefs.insert(ClefKind::Tenor);
        allowed_clefs.insert(ClefKind::Treble8va);
        allowed_clefs.insert(ClefKind::Treble8vb);
        allowed_clefs.insert(ClefKind::Bass8va);
        allowed_clefs.insert(ClefKind::Bass8vb);

        Self {
            allowed_clefs,
            switch_hysteresis_cost: 6,
            switch_transition_cost: 4,
            min_hold_windows: 2,
            max_preferred_ledger_lines: 2,
            ledger_cost_linear: 4,
            ledger_cost_excess: 8,
            octave_clef_penalty: 3,
            distance_weight: 1,
            hard_override_ledger_lines: Some(5),
            clef_preference_penalty: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.allowed_clefs.is_empty() {
            return Err(SpecError::EmptyAllowedClefs);
        }
        if self.ledger_cost_linear == 0 {
            return Err(SpecError::InvalidPolicy("基础加线成本必须大于 0"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefCostBreakdown {
    pub clef: ClefKind,
    pub total_cost: u32,
    pub ledger_cost: u32,
    pub distance_cost: u32,
    pub preference_cost: u32,
    pub total_ledger_lines: u32,
    pub max_ledger_lines: u8,
}

pub fn evaluate_clef_cost(
    pitches: &[SpelledPitch],
    clef: ClefKind,
    policy: &ClefSwitchPolicy,
) -> Result<ClefCostBreakdown, SpecError> {
    if pitches.is_empty() {
        return Err(SpecError::EmptyWindow);
    }
    let middle = clef.middle_line_diatonic();
    let mut ledger_cost = 0u32;
    let mut distance_cost = 0u32;
    let mut total_ledger_lines = 0u32;
    let mut max_ledger_lines = 0u8;

    for &pitch in pitches {
        let count = calculate_ledger_lines(pitch, clef);
        let total = count.total();
        total_ledger_lines = total_ledger_lines.saturating_add(u32::from(total));
        if total > max_ledger_lines {
            max_ledger_lines = total;
        }
        let linear_lines = total.min(policy.max_preferred_ledger_lines);
        let excess_lines = total.saturating_sub(policy.max_preferred_ledger_lines);
        let note_ledger_cost = u32::from(linear_lines)
            .saturating_mul(policy.ledger_cost_linear)
            .saturating_add(u32::from(excess_lines).saturating_mul(policy.ledger_cost_excess));
        ledger_cost = ledger_cost.saturating_add(note_ledger_cost);

        let dist = pitch.diatonic_position().abs_diff(middle);
        distance_cost = distance_cost.saturating_add(dist.saturating_mul(policy.distance_weight));
    }

    let octave_bias = if clef.is_octave_clef() {
        policy
            .octave_clef_penalty
            .saturating_mul(pitches.len() as u32)
    } else {
        0
    };
    let custom_bias = policy
        .clef_preference_penalty
        .get(&clef)
        .copied()
        .unwrap_or(0);
    let preference_cost = octave_bias.saturating_add(custom_bias);
    let total_cost = ledger_cost
        .saturating_add(distance_cost)
        .saturating_add(preference_cost);

    Ok(ClefCostBreakdown {
        clef,
        total_cost,
        ledger_cost,
        distance_cost,
        preference_cost,
        total_ledger_lines,
        max_ledger_lines,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreWindow {
    pub measure_index: usize,
    pub pitches: Vec<SpelledPitch>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefSwitchEvent {
    pub measure_index: usize,
    pub from_clef: ClefKind,
    pub to_clef: ClefKind,
    pub stayed_cost: u32,
    pub switched_cost: u32,
    pub cost_saving: u32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowClefDecision {
    pub measure_index: usize,
    pub chosen_clef: ClefKind,
    pub chosen_cost: u32,
    pub ledger_lines: u32,
    pub max_ledger_lines: u8,
    pub switched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefSwitchPlan {
    pub decisions: Vec<WindowClefDecision>,
    pub switches: Vec<ClefSwitchEvent>,
    pub total_cost: u32,
    pub total_ledger_lines: u32,
    pub suppressed_switch_count: usize,
}

pub fn recommend_clef_switches(
    windows: &[ScoreWindow],
    initial_clef: ClefKind,
    policy: &ClefSwitchPolicy,
) -> Result<ClefSwitchPlan, SpecError> {
    policy.validate()?;
    if !policy.allowed_clefs.contains(&initial_clef) {
        return Err(SpecError::InitialClefNotAllowed(initial_clef));
    }

    let mut current_clef = initial_clef;
    let mut windows_since_switch = policy.min_hold_windows;
    let mut decisions = Vec::with_capacity(windows.len());
    let mut switches = Vec::new();
    let mut total_cost = 0u32;
    let mut total_ledger_lines = 0u32;
    let mut suppressed_switch_count = 0usize;

    for window in windows {
        let mut candidate_costs = BTreeMap::new();
        for &clef in &policy.allowed_clefs {
            let breakdown = evaluate_clef_cost(&window.pitches, clef, policy)?;
            candidate_costs.insert(clef, breakdown);
        }

        let Some(current_breakdown) = candidate_costs.get(&current_clef) else {
            return Err(SpecError::InitialClefNotAllowed(current_clef));
        };

        let mut best_breakdown = current_breakdown;
        for breakdown in candidate_costs.values() {
            if breakdown.total_cost < best_breakdown.total_cost {
                best_breakdown = breakdown;
            }
        }

        let mut switched = false;
        let mut chosen_breakdown = current_breakdown;

        if best_breakdown.clef != current_clef {
            let raw_saving = current_breakdown
                .total_cost
                .saturating_sub(best_breakdown.total_cost);
            let required_saving = policy
                .switch_hysteresis_cost
                .saturating_add(policy.switch_transition_cost);
            let hard_override = policy
                .hard_override_ledger_lines
                .is_some_and(|limit| current_breakdown.max_ledger_lines >= limit);
            let hold_satisfied = windows_since_switch >= policy.min_hold_windows;

            if hard_override && best_breakdown.max_ledger_lines < current_breakdown.max_ledger_lines
            {
                let from_clef = current_clef;
                let to_clef = best_breakdown.clef;
                switches.push(ClefSwitchEvent {
                    measure_index: window.measure_index,
                    from_clef,
                    to_clef,
                    stayed_cost: current_breakdown.total_cost,
                    switched_cost: best_breakdown.total_cost,
                    cost_saving: raw_saving,
                    reason: format!(
                        "触发超限加线保护（{} 条）强制切换",
                        current_breakdown.max_ledger_lines
                    ),
                });
                current_clef = to_clef;
                chosen_breakdown = best_breakdown;
                windows_since_switch = 0;
                switched = true;
            } else if hold_satisfied && raw_saving >= required_saving {
                let from_clef = current_clef;
                let to_clef = best_breakdown.clef;
                switches.push(ClefSwitchEvent {
                    measure_index: window.measure_index,
                    from_clef,
                    to_clef,
                    stayed_cost: current_breakdown.total_cost,
                    switched_cost: best_breakdown.total_cost,
                    cost_saving: raw_saving,
                    reason: format!("净收益 {} 达到滞回阈值 {}", raw_saving, required_saving),
                });
                current_clef = to_clef;
                chosen_breakdown = best_breakdown;
                windows_since_switch = 0;
                switched = true;
            } else {
                suppressed_switch_count += 1;
            }
        }

        if !switched {
            windows_since_switch = windows_since_switch.saturating_add(1);
        }

        let step_cost = if switched {
            chosen_breakdown
                .total_cost
                .saturating_add(policy.switch_transition_cost)
        } else {
            chosen_breakdown.total_cost
        };
        total_cost = total_cost.saturating_add(step_cost);
        total_ledger_lines = total_ledger_lines.saturating_add(chosen_breakdown.total_ledger_lines);

        decisions.push(WindowClefDecision {
            measure_index: window.measure_index,
            chosen_clef: current_clef,
            chosen_cost: step_cost,
            ledger_lines: chosen_breakdown.total_ledger_lines,
            max_ledger_lines: chosen_breakdown.max_ledger_lines,
            switched,
        });
    }

    Ok(ClefSwitchPlan {
        decisions,
        switches,
        total_cost,
        total_ledger_lines,
        suppressed_switch_count,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertedPartPlan {
    pub instrument: TransposingInstrument,
    pub target_mode: PitchMode,
    pub converted_key: KeySignature,
    pub converted_windows: Vec<ScoreWindow>,
    pub clef_plan: ClefSwitchPlan,
}

pub fn convert_part_and_plan_clefs(
    instrument: TransposingInstrument,
    source_mode: PitchMode,
    target_mode: PitchMode,
    source_key: KeySignature,
    source_windows: &[ScoreWindow],
    initial_clef: ClefKind,
    policy: &ClefSwitchPolicy,
) -> Result<ConvertedPartPlan, SpecError> {
    let converted_key = match (source_mode, target_mode) {
        (PitchMode::Concert, PitchMode::Concert) | (PitchMode::Written, PitchMode::Written) => {
            source_key
        }
        (PitchMode::Written, PitchMode::Concert) => {
            convert_key_written_to_concert_normalized(source_key, instrument)?
        }
        (PitchMode::Concert, PitchMode::Written) => {
            convert_key_concert_to_written_normalized(source_key, instrument)?
        }
    };

    let mut converted_windows = Vec::with_capacity(source_windows.len());
    for window in source_windows {
        let mut pitches = Vec::with_capacity(window.pitches.len());
        for &pitch in &window.pitches {
            pitches.push(convert_pitch(pitch, source_mode, target_mode, instrument)?);
        }
        converted_windows.push(ScoreWindow {
            measure_index: window.measure_index,
            pitches,
        });
    }

    let clef_plan = recommend_clef_switches(&converted_windows, initial_clef, policy)?;
    Ok(ConvertedPartPlan {
        instrument,
        target_mode,
        converted_key,
        converted_windows,
        clef_plan,
    })
}

#[cfg(test)]
mod tests;
