use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_PPQ: u32 = 960;
const DEFAULT_BAROQUE_TRILL_RATE: u32 = 120;
const DEFAULT_CLASSICAL_TRILL_RATE: u32 = 120;
const DEFAULT_ROMANTIC_TRILL_RATE: u32 = 80;
const DEFAULT_MODERN_TRILL_RATE: u32 = 120;
const DEFAULT_MIN_SLICE_TICKS: u32 = 15;
const DEFAULT_MAX_OSCILLATION_SLICES: u32 = 64;
const MIN_SUPPORTED_PPQ: u32 = 96;
const MAX_SUPPORTED_PPQ: u32 = 15_360;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrnamentSpecError {
    InvalidConfig(String),
    InvalidPitch(String),
    InvalidDuration(String),
    InvalidMeasureState(String),
    InvalidOrnament(String),
    InvalidRatio(String),
}

impl fmt::Display for OrnamentSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "装饰音配置无效：{}", msg),
            Self::InvalidPitch(msg) => write!(f, "音高参数无效：{}", msg),
            Self::InvalidDuration(msg) => write!(f, "时值细分无效：{}", msg),
            Self::InvalidMeasureState(msg) => write!(f, "小节状态无效：{}", msg),
            Self::InvalidOrnament(msg) => write!(f, "装饰音定义无效：{}", msg),
            Self::InvalidRatio(msg) => write!(f, "比例参数无效：{}", msg),
        }
    }
}

impl std::error::Error for OrnamentSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicLetter {
    pub fn from_index(index: usize) -> Result<Self, OrnamentSpecError> {
        match index % 7 {
            0 => Ok(Self::C),
            1 => Ok(Self::D),
            2 => Ok(Self::E),
            3 => Ok(Self::F),
            4 => Ok(Self::G),
            5 => Ok(Self::A),
            6 => Ok(Self::B),
            _ => Err(OrnamentSpecError::InvalidPitch(
                "自然音级索引超出有效范围".to_string(),
            )),
        }
    }

    pub fn index(self) -> usize {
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

    pub fn natural_semitone(self) -> i32 {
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

    pub fn step_up(self) -> (Self, i8) {
        match self {
            Self::C => (Self::D, 0),
            Self::D => (Self::E, 0),
            Self::E => (Self::F, 0),
            Self::F => (Self::G, 0),
            Self::G => (Self::A, 0),
            Self::A => (Self::B, 0),
            Self::B => (Self::C, 1),
        }
    }

    pub fn step_down(self) -> (Self, i8) {
        match self {
            Self::C => (Self::B, -1),
            Self::D => (Self::C, 0),
            Self::E => (Self::D, 0),
            Self::F => (Self::E, 0),
            Self::G => (Self::F, 0),
            Self::A => (Self::G, 0),
            Self::B => (Self::A, 0),
        }
    }

    pub fn symbol(self) -> &'static str {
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

    pub fn all_ordered() -> [Self; 7] {
        [
            Self::C,
            Self::D,
            Self::E,
            Self::F,
            Self::G,
            Self::A,
            Self::B,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accidental {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl Accidental {
    pub fn from_alter(alter: i8) -> Result<Self, OrnamentSpecError> {
        match alter {
            -2 => Ok(Self::DoubleFlat),
            -1 => Ok(Self::Flat),
            0 => Ok(Self::Natural),
            1 => Ok(Self::Sharp),
            2 => Ok(Self::DoubleSharp),
            _ => Err(OrnamentSpecError::InvalidPitch(format!(
                "变音升降半音数 {} 超出支持范围 [-2, 2]",
                alter
            ))),
        }
    }

    pub fn semitone_delta(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "x",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降",
            Self::Flat => "降",
            Self::Natural => "还原",
            Self::Sharp => "升",
            Self::DoubleSharp => "重升",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WrittenPitch {
    pub letter: DiatonicLetter,
    pub accidental: Accidental,
    pub octave: i8,
}

impl WrittenPitch {
    pub fn new(
        letter: DiatonicLetter,
        accidental: Accidental,
        octave: i8,
    ) -> Result<Self, OrnamentSpecError> {
        if !(-1..=9).contains(&octave) {
            return Err(OrnamentSpecError::InvalidPitch(format!(
                "八度编号 {} 超出合法范围 [-1, 9]",
                octave
            )));
        }
        let pitch = Self {
            letter,
            accidental,
            octave,
        };
        let _ = pitch.to_midi_note()?;
        Ok(pitch)
    }

    pub fn to_midi_note(self) -> Result<u8, OrnamentSpecError> {
        let base = (i32::from(self.octave) + 1) * 12;
        let semitone =
            base + self.letter.natural_semitone() + i32::from(self.accidental.semitone_delta());
        if semitone < 0 || semitone > i32::from(MAX_MIDI_PITCH) {
            return Err(OrnamentSpecError::InvalidPitch(format!(
                "音高 {}{}{} 对应 MIDI 值 {} 超出范围 [0, 127]",
                self.letter.symbol(),
                self.accidental.symbol(),
                self.octave,
                semitone
            )));
        }
        Ok(semitone as u8)
    }

    pub fn diatonic_step_index(self) -> i32 {
        i32::from(self.octave) * 7 + self.letter.index() as i32
    }

    pub fn format_name(self) -> String {
        format!(
            "{}{}{}",
            self.letter.symbol(),
            self.accidental.symbol(),
            self.octave
        )
    }

    pub fn same_letter_octave(self, other: Self) -> bool {
        self.letter == other.letter && self.octave == other.octave
    }

    pub fn with_accidental(self, accidental: Accidental) -> Result<Self, OrnamentSpecError> {
        Self::new(self.letter, accidental, self.octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignature {
    pub fifths: i8,
    pub is_minor: bool,
}

impl KeySignature {
    pub fn new(fifths: i8, is_minor: bool) -> Result<Self, OrnamentSpecError> {
        if !(-7..=7).contains(&fifths) {
            return Err(OrnamentSpecError::InvalidConfig(format!(
                "五度圈升降号数量 {} 超出合法范围 [-7, 7]",
                fifths
            )));
        }
        Ok(Self { fifths, is_minor })
    }

    pub fn c_major() -> Self {
        Self {
            fifths: 0,
            is_minor: false,
        }
    }

    pub fn accidental_for_letter(self, letter: DiatonicLetter) -> Accidental {
        let sharp_order = [
            DiatonicLetter::F,
            DiatonicLetter::C,
            DiatonicLetter::G,
            DiatonicLetter::D,
            DiatonicLetter::A,
            DiatonicLetter::E,
            DiatonicLetter::B,
        ];
        let flat_order = [
            DiatonicLetter::B,
            DiatonicLetter::E,
            DiatonicLetter::A,
            DiatonicLetter::D,
            DiatonicLetter::G,
            DiatonicLetter::C,
            DiatonicLetter::F,
        ];
        if self.fifths > 0 {
            let count = self.fifths as usize;
            if sharp_order.iter().take(count).any(|&l| l == letter) {
                return Accidental::Sharp;
            }
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            if flat_order.iter().take(count).any(|&l| l == letter) {
                return Accidental::Flat;
            }
        }
        Accidental::Natural
    }

    pub fn tonic_letter(self) -> DiatonicLetter {
        let major_idx = (self.fifths as i32 * 4).rem_euclid(7) as usize;
        let idx = if self.is_minor {
            (major_idx + 5) % 7
        } else {
            major_idx
        };
        match DiatonicLetter::from_index(idx) {
            Ok(letter) => letter,
            Err(_) => DiatonicLetter::C,
        }
    }

    pub fn harmonic_leading_tone_letter(self) -> Option<DiatonicLetter> {
        if !self.is_minor {
            return None;
        }
        let tonic = self.tonic_letter();
        let (leading, _) = tonic.step_down();
        Some(leading)
    }

    pub fn label_zh(self) -> String {
        let tonic = self.tonic_letter();
        let acc = self.accidental_for_letter(tonic);
        let mode = if self.is_minor { "小调" } else { "大调" };
        format!("{}{}{}", acc.label_zh(), tonic.symbol(), mode)
    }

    pub fn active_alterations(self) -> BTreeMap<DiatonicLetter, Accidental> {
        let mut map = BTreeMap::new();
        for letter in DiatonicLetter::all_ordered() {
            let acc = self.accidental_for_letter(letter);
            if acc != Accidental::Natural {
                map.insert(letter, acc);
            }
        }
        map
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MeasureAccidentalState {
    pub measure_index: u32,
    pub active_accidentals: BTreeMap<(i8, DiatonicLetter), Accidental>,
}

impl MeasureAccidentalState {
    pub fn new(measure_index: u32) -> Self {
        Self {
            measure_index,
            active_accidentals: BTreeMap::new(),
        }
    }

    pub fn record_explicit(&mut self, pitch: WrittenPitch) {
        self.active_accidentals
            .insert((pitch.octave, pitch.letter), pitch.accidental);
    }

    pub fn record_if_altered_from_key(&mut self, pitch: WrittenPitch, key_sig: KeySignature) {
        let key_acc = key_sig.accidental_for_letter(pitch.letter);
        if pitch.accidental != key_acc {
            self.active_accidentals
                .insert((pitch.octave, pitch.letter), pitch.accidental);
        }
    }

    pub fn resolve_accidental(
        &self,
        letter: DiatonicLetter,
        octave: i8,
        key_sig: KeySignature,
        respect_measure: bool,
    ) -> Accidental {
        if respect_measure {
            if let Some(&acc) = self.active_accidentals.get(&(octave, letter)) {
                return acc;
            }
        }
        key_sig.accidental_for_letter(letter)
    }

    pub fn advance_to_measure(&mut self, next_measure_index: u32) -> Result<(), OrnamentSpecError> {
        if next_measure_index < self.measure_index {
            return Err(OrnamentSpecError::InvalidMeasureState(format!(
                "小节编号不能回退：当前 {}，目标 {}",
                self.measure_index, next_measure_index
            )));
        }
        if next_measure_index > self.measure_index {
            self.measure_index = next_measure_index;
            self.active_accidentals.clear();
        }
        Ok(())
    }

    pub fn clear(&mut self) {
        self.active_accidentals.clear();
    }

    pub fn active_count(&self) -> usize {
        self.active_accidentals.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PerformanceEra {
    Baroque,
    Classical,
    Romantic,
    Modern,
}

impl PerformanceEra {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Baroque => "巴洛克时期",
            Self::Classical => "古典时期",
            Self::Romantic => "浪漫时期",
            Self::Modern => "现代精确模式",
        }
    }

    pub fn default_trill_start(self) -> OrnamentStartStyle {
        match self {
            Self::Baroque => OrnamentStartStyle::UpperAuxiliaryStart,
            Self::Classical => OrnamentStartStyle::MainNoteStart,
            Self::Romantic => OrnamentStartStyle::MainNoteStart,
            Self::Modern => OrnamentStartStyle::MainNoteStart,
        }
    }

    pub fn default_turn_start(self) -> OrnamentStartStyle {
        match self {
            Self::Baroque => OrnamentStartStyle::UpperAuxiliaryStart,
            Self::Classical => OrnamentStartStyle::UpperAuxiliaryStart,
            Self::Romantic => OrnamentStartStyle::MainNoteStart,
            Self::Modern => OrnamentStartStyle::UpperAuxiliaryStart,
        }
    }

    pub fn prefers_baroque_nachschlag(self) -> bool {
        matches!(self, Self::Baroque | Self::Classical)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrnamentStartStyle {
    MainNoteStart,
    UpperAuxiliaryStart,
    LowerAuxiliaryStart,
    OnBeatAccentStart,
}

impl OrnamentStartStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainNoteStart => "主音起音",
            Self::UpperAuxiliaryStart => "上方邻音起音",
            Self::LowerAuxiliaryStart => "下方邻音起音",
            Self::OnBeatAccentStart => "强拍重音主音起音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrnamentKind {
    Trill,
    ShortTrill,
    UpperMordent,
    LowerMordent,
    Turn,
    InvertedTurn,
    TurnBetweenNotes,
    TrillWithNachschlag,
}

impl OrnamentKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Trill => "颤音",
            Self::ShortTrill => "短颤音",
            Self::UpperMordent => "上波音",
            Self::LowerMordent => "下波音",
            Self::Turn => "回音",
            Self::InvertedTurn => "倒回音",
            Self::TurnBetweenNotes => "音符间回音",
            Self::TrillWithNachschlag => "带结束音颤音",
        }
    }

    pub fn is_trill_family(self) -> bool {
        matches!(
            self,
            Self::Trill | Self::ShortTrill | Self::TrillWithNachschlag
        )
    }

    pub fn is_turn_family(self) -> bool {
        matches!(
            self,
            Self::Turn | Self::InvertedTurn | Self::TurnBetweenNotes
        )
    }

    pub fn is_mordent_family(self) -> bool {
        matches!(self, Self::UpperMordent | Self::LowerMordent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxiliaryAccidentalOverride {
    DiatonicKeyAware,
    ExplicitUpper(Accidental),
    ExplicitLower(Accidental),
    ExplicitBoth {
        upper: Accidental,
        lower: Accidental,
    },
    ForceSemitoneStep,
    ForceWholeToneStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NachschlagMode {
    AnticipatoryLowerToMain,
    TrailingTurnToResolution,
    CustomTailRatio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NachschlagSpec {
    pub enabled: bool,
    pub mode: NachschlagMode,
    pub tail_fraction_num: u32,
    pub tail_fraction_den: u32,
    pub resolution_pitch: Option<WrittenPitch>,
}

impl NachschlagSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            mode: NachschlagMode::AnticipatoryLowerToMain,
            tail_fraction_num: 1,
            tail_fraction_den: 4,
            resolution_pitch: None,
        }
    }

    pub fn default_enabled() -> Self {
        Self {
            enabled: true,
            mode: NachschlagMode::AnticipatoryLowerToMain,
            tail_fraction_num: 1,
            tail_fraction_den: 4,
            resolution_pitch: None,
        }
    }

    pub fn validate(self) -> Result<(), OrnamentSpecError> {
        if !self.enabled {
            return Ok(());
        }
        if self.tail_fraction_den == 0 || self.tail_fraction_num == 0 {
            return Err(OrnamentSpecError::InvalidRatio(
                "结束音尾音比例分子与分母均必须大于 0".to_string(),
            ));
        }
        if self.tail_fraction_num >= self.tail_fraction_den {
            return Err(OrnamentSpecError::InvalidRatio(format!(
                "结束音尾音比例 {}/{} 必须小于 1",
                self.tail_fraction_num, self.tail_fraction_den
            )));
        }
        if self.tail_fraction_num * 2 > self.tail_fraction_den {
            return Err(OrnamentSpecError::InvalidRatio(format!(
                "结束音尾音比例 {}/{} 超过 50% 上限",
                self.tail_fraction_num, self.tail_fraction_den
            )));
        }
        Ok(())
    }

    pub fn compute_tail_ticks(
        self,
        total_duration_ticks: u32,
        min_slice_ticks: u32,
    ) -> Result<u32, OrnamentSpecError> {
        self.validate()?;
        if !self.enabled {
            return Ok(0);
        }
        let raw_tail = (u64::from(total_duration_ticks) * u64::from(self.tail_fraction_num)
            / u64::from(self.tail_fraction_den)) as u32;
        let min_tail = min_slice_ticks.saturating_mul(2);
        if total_duration_ticks <= min_tail {
            return Err(OrnamentSpecError::InvalidDuration(format!(
                "总时值 {} ticks 不足以容纳带结束音的最小尾音需求 {} ticks",
                total_duration_ticks, min_tail
            )));
        }
        let max_tail = total_duration_ticks.saturating_sub(min_slice_ticks);
        let clamped = raw_tail.max(min_tail).min(max_tail);
        Ok(clamped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DottedTurnSplitPolicy {
    ClassicalThreeOne,
    BaroqueTwoOne,
    BalancedFourSlice,
    AnticipatedTripletTail,
    Custom { hold_num: u32, hold_den: u32 },
}

impl DottedTurnSplitPolicy {
    pub fn validate(self) -> Result<(), OrnamentSpecError> {
        if let Self::Custom { hold_num, hold_den } = self {
            if hold_den == 0 || hold_num == 0 {
                return Err(OrnamentSpecError::InvalidRatio(
                    "附点回音自定义保持比例分子与分母均必须大于 0".to_string(),
                ));
            }
            if hold_num >= hold_den {
                return Err(OrnamentSpecError::InvalidRatio(format!(
                    "附点回音保持比例 {}/{} 必须小于 1",
                    hold_num, hold_den
                )));
            }
        }
        Ok(())
    }

    pub fn hold_fraction(self) -> (u32, u32) {
        match self {
            Self::ClassicalThreeOne => (3, 4),
            Self::BaroqueTwoOne => (2, 3),
            Self::BalancedFourSlice => (0, 1),
            Self::AnticipatedTripletTail => (2, 3),
            Self::Custom { hold_num, hold_den } => (hold_num, hold_den),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicalThreeOne => "古典三一拆分（3/4 保持 + 1/4 回音）",
            Self::BaroqueTwoOne => "巴洛克二一拆分（2/3 保持 + 1/3 回音）",
            Self::BalancedFourSlice => "四等分均匀展开",
            Self::AnticipatedTripletTail => "尾拍三连音预期回音拆分",
            Self::Custom { .. } => "自定义比例拆分",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentPlaybackConfig {
    pub era: PerformanceEra,
    pub trill_start_override: Option<OrnamentStartStyle>,
    pub base_trill_rate_ticks: u32,
    pub ppq: u32,
    pub min_slice_ticks: u32,
    pub max_oscillation_slices: u32,
    pub primary_velocity_boost: i8,
    pub auxiliary_velocity_offset: i8,
    pub nachschlag_velocity_offset: i8,
    pub use_harmonic_minor_leading_tone: bool,
    pub respect_measure_accidentals: bool,
    pub dotted_turn_policy: DottedTurnSplitPolicy,
    pub auto_speed_up_trill_tail: bool,
}

impl OrnamentPlaybackConfig {
    pub fn baroque_default() -> Self {
        Self {
            era: PerformanceEra::Baroque,
            trill_start_override: None,
            base_trill_rate_ticks: DEFAULT_BAROQUE_TRILL_RATE,
            ppq: DEFAULT_PPQ,
            min_slice_ticks: DEFAULT_MIN_SLICE_TICKS,
            max_oscillation_slices: DEFAULT_MAX_OSCILLATION_SLICES,
            primary_velocity_boost: 8,
            auxiliary_velocity_offset: -4,
            nachschlag_velocity_offset: -6,
            use_harmonic_minor_leading_tone: true,
            respect_measure_accidentals: true,
            dotted_turn_policy: DottedTurnSplitPolicy::BaroqueTwoOne,
            auto_speed_up_trill_tail: false,
        }
    }

    pub fn classical_default() -> Self {
        Self {
            era: PerformanceEra::Classical,
            trill_start_override: None,
            base_trill_rate_ticks: DEFAULT_CLASSICAL_TRILL_RATE,
            ppq: DEFAULT_PPQ,
            min_slice_ticks: DEFAULT_MIN_SLICE_TICKS,
            max_oscillation_slices: DEFAULT_MAX_OSCILLATION_SLICES,
            primary_velocity_boost: 6,
            auxiliary_velocity_offset: -6,
            nachschlag_velocity_offset: -8,
            use_harmonic_minor_leading_tone: true,
            respect_measure_accidentals: true,
            dotted_turn_policy: DottedTurnSplitPolicy::ClassicalThreeOne,
            auto_speed_up_trill_tail: true,
        }
    }

    pub fn romantic_default() -> Self {
        Self {
            era: PerformanceEra::Romantic,
            trill_start_override: None,
            base_trill_rate_ticks: DEFAULT_ROMANTIC_TRILL_RATE,
            ppq: DEFAULT_PPQ,
            min_slice_ticks: DEFAULT_MIN_SLICE_TICKS,
            max_oscillation_slices: 96,
            primary_velocity_boost: 10,
            auxiliary_velocity_offset: -8,
            nachschlag_velocity_offset: -10,
            use_harmonic_minor_leading_tone: true,
            respect_measure_accidentals: true,
            dotted_turn_policy: DottedTurnSplitPolicy::ClassicalThreeOne,
            auto_speed_up_trill_tail: true,
        }
    }

    pub fn modern_strict() -> Self {
        Self {
            era: PerformanceEra::Modern,
            trill_start_override: Some(OrnamentStartStyle::MainNoteStart),
            base_trill_rate_ticks: DEFAULT_MODERN_TRILL_RATE,
            ppq: DEFAULT_PPQ,
            min_slice_ticks: DEFAULT_MIN_SLICE_TICKS,
            max_oscillation_slices: DEFAULT_MAX_OSCILLATION_SLICES,
            primary_velocity_boost: 0,
            auxiliary_velocity_offset: 0,
            nachschlag_velocity_offset: 0,
            use_harmonic_minor_leading_tone: false,
            respect_measure_accidentals: true,
            dotted_turn_policy: DottedTurnSplitPolicy::BalancedFourSlice,
            auto_speed_up_trill_tail: false,
        }
    }

    pub fn validate(&self) -> Result<(), OrnamentSpecError> {
        if self.ppq < MIN_SUPPORTED_PPQ || self.ppq > MAX_SUPPORTED_PPQ {
            return Err(OrnamentSpecError::InvalidConfig(format!(
                "每四分音符刻度 {} 超出范围 [{}, {}]",
                self.ppq, MIN_SUPPORTED_PPQ, MAX_SUPPORTED_PPQ
            )));
        }
        if self.min_slice_ticks == 0 {
            return Err(OrnamentSpecError::InvalidConfig(
                "最小切片时值必须大于 0".to_string(),
            ));
        }
        if self.base_trill_rate_ticks < self.min_slice_ticks {
            return Err(OrnamentSpecError::InvalidConfig(format!(
                "基准颤音步长 {} 小于最小切片时值 {}",
                self.base_trill_rate_ticks, self.min_slice_ticks
            )));
        }
        if self.max_oscillation_slices < 2 {
            return Err(OrnamentSpecError::InvalidConfig(
                "最大往复震荡切片数至少为 2".to_string(),
            ));
        }
        if !(-40..=40).contains(&self.primary_velocity_boost) {
            return Err(OrnamentSpecError::InvalidConfig(
                "主音力度增益超出合法范围 [-40, 40]".to_string(),
            ));
        }
        if !(-40..=40).contains(&self.auxiliary_velocity_offset) {
            return Err(OrnamentSpecError::InvalidConfig(
                "辅助音力度偏移超出合法范围 [-40, 40]".to_string(),
            ));
        }
        if !(-40..=40).contains(&self.nachschlag_velocity_offset) {
            return Err(OrnamentSpecError::InvalidConfig(
                "结束音力度偏移超出合法范围 [-40, 40]".to_string(),
            ));
        }
        self.dotted_turn_policy.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentInputNote {
    pub note_id: u64,
    pub measure_index: u32,
    pub start_tick: u64,
    pub duration_ticks: u32,
    pub is_dotted: bool,
    pub dots_count: u8,
    pub pitch: WrittenPitch,
    pub velocity: u8,
    pub ornament_kind: OrnamentKind,
    pub aux_override: AuxiliaryAccidentalOverride,
    pub nachschlag: NachschlagSpec,
    pub start_style_override: Option<OrnamentStartStyle>,
}

impl OrnamentInputNote {
    pub fn validate(&self) -> Result<(), OrnamentSpecError> {
        if self.duration_ticks == 0 {
            return Err(OrnamentSpecError::InvalidDuration(format!(
                "音符 {} 时值必须大于 0",
                self.note_id
            )));
        }
        if self.velocity == 0 || self.velocity > MAX_MIDI_VELOCITY {
            return Err(OrnamentSpecError::InvalidOrnament(format!(
                "音符 {} 力度 {} 超出有效范围 [1, 127]",
                self.note_id, self.velocity
            )));
        }
        if self.dots_count > 3 {
            return Err(OrnamentSpecError::InvalidDuration(format!(
                "音符 {} 附点数量 {} 超出上限 3",
                self.note_id, self.dots_count
            )));
        }
        let _ = self.pitch.to_midi_note()?;
        self.nachschlag.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RealizedRole {
    MainNote,
    UpperAuxiliary,
    LowerAuxiliary,
    NachschlagPassing,
    NachschlagLanding,
    DottedHoldMain,
}

impl RealizedRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainNote => "主音",
            Self::UpperAuxiliary => "上方邻音",
            Self::LowerAuxiliary => "下方邻音",
            Self::NachschlagPassing => "结束音经过音",
            Self::NachschlagLanding => "结束音落音",
            Self::DottedHoldMain => "附点保持主音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RealizedSubNote {
    pub slice_index: u32,
    pub start_tick: u64,
    pub duration_ticks: u32,
    pub pitch: WrittenPitch,
    pub midi_note: u8,
    pub velocity: u8,
    pub role: RealizedRole,
    pub accented: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedNeighbors {
    pub upper: WrittenPitch,
    pub lower: WrittenPitch,
    pub upper_semitones: i8,
    pub lower_semitones: i8,
    pub used_harmonic_minor_leading_tone: bool,
    pub used_measure_accidental: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentRealizationReport {
    pub note_id: u64,
    pub measure_index: u32,
    pub era: PerformanceEra,
    pub ornament_kind: OrnamentKind,
    pub resolved_start_style: OrnamentStartStyle,
    pub neighbors: ResolvedNeighbors,
    pub original_start_tick: u64,
    pub total_duration_ticks: u32,
    pub sub_notes: Vec<RealizedSubNote>,
    pub diagnostics: Vec<String>,
    pub fingerprint_fnv1a64: u64,
}

impl OrnamentRealizationReport {
    pub fn total_realized_ticks(&self) -> u64 {
        self.sub_notes
            .iter()
            .map(|n| u64::from(n.duration_ticks))
            .sum()
    }

    pub fn role_counts(&self) -> BTreeMap<RealizedRole, usize> {
        let mut counts = BTreeMap::new();
        for n in &self.sub_notes {
            *counts.entry(n.role).or_insert(0) += 1;
        }
        counts
    }

    pub fn distinct_midi_pitches(&self) -> BTreeSet<u8> {
        self.sub_notes.iter().map(|n| n.midi_note).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureSequenceSummary {
    pub reports: Vec<OrnamentRealizationReport>,
    pub measure_note_counts: BTreeMap<u32, usize>,
    pub total_sub_notes: usize,
    pub total_diagnostics: usize,
    pub sequence_fingerprint_fnv1a64: u64,
}

pub struct OrnamentPlaybackEngine;

impl OrnamentPlaybackEngine {
    pub fn resolve_start_style(
        kind: OrnamentKind,
        cfg: &OrnamentPlaybackConfig,
        note_override: Option<OrnamentStartStyle>,
    ) -> OrnamentStartStyle {
        if let Some(style) = note_override {
            return style;
        }
        match kind {
            OrnamentKind::Trill | OrnamentKind::TrillWithNachschlag => {
                if let Some(style) = cfg.trill_start_override {
                    style
                } else {
                    cfg.era.default_trill_start()
                }
            }
            OrnamentKind::ShortTrill => match cfg.era {
                PerformanceEra::Baroque => OrnamentStartStyle::UpperAuxiliaryStart,
                PerformanceEra::Classical | PerformanceEra::Romantic | PerformanceEra::Modern => {
                    OrnamentStartStyle::MainNoteStart
                }
            },
            OrnamentKind::UpperMordent | OrnamentKind::LowerMordent => {
                OrnamentStartStyle::MainNoteStart
            }
            OrnamentKind::Turn | OrnamentKind::TurnBetweenNotes => cfg.era.default_turn_start(),
            OrnamentKind::InvertedTurn => OrnamentStartStyle::LowerAuxiliaryStart,
        }
    }

    pub fn resolve_neighbors(
        pitch: WrittenPitch,
        key_sig: KeySignature,
        measure_state: &MeasureAccidentalState,
        aux_override: AuxiliaryAccidentalOverride,
        cfg: &OrnamentPlaybackConfig,
    ) -> Result<ResolvedNeighbors, OrnamentSpecError> {
        let main_midi = pitch.to_midi_note()?;
        let (upper_letter, upper_oct_delta) = pitch.letter.step_up();
        let upper_octave = pitch
            .octave
            .checked_add(upper_oct_delta)
            .ok_or_else(|| OrnamentSpecError::InvalidPitch("上方邻音八度计算溢出".to_string()))?;
        let (lower_letter, lower_oct_delta) = pitch.letter.step_down();
        let lower_octave = pitch
            .octave
            .checked_add(lower_oct_delta)
            .ok_or_else(|| OrnamentSpecError::InvalidPitch("下方邻音八度计算溢出".to_string()))?;

        let mut used_measure_acc = false;
        let mut used_leading_tone = false;

        let upper_measure_hit = cfg.respect_measure_accidentals
            && measure_state
                .active_accidentals
                .contains_key(&(upper_octave, upper_letter));
        let lower_measure_hit = cfg.respect_measure_accidentals
            && measure_state
                .active_accidentals
                .contains_key(&(lower_octave, lower_letter));
        if upper_measure_hit || lower_measure_hit {
            used_measure_acc = true;
        }

        let mut upper_acc = measure_state.resolve_accidental(
            upper_letter,
            upper_octave,
            key_sig,
            cfg.respect_measure_accidentals,
        );
        let mut lower_acc = measure_state.resolve_accidental(
            lower_letter,
            lower_octave,
            key_sig,
            cfg.respect_measure_accidentals,
        );

        if cfg.use_harmonic_minor_leading_tone {
            if let Some(leading) = key_sig.harmonic_leading_tone_letter() {
                if lower_letter == leading
                    && pitch.letter == key_sig.tonic_letter()
                    && !lower_measure_hit
                {
                    let raised = lower_acc.semitone_delta() + 1;
                    if let Ok(new_acc) = Accidental::from_alter(raised) {
                        lower_acc = new_acc;
                        used_leading_tone = true;
                    }
                }
            }
        }

        match aux_override {
            AuxiliaryAccidentalOverride::DiatonicKeyAware => {}
            AuxiliaryAccidentalOverride::ExplicitUpper(acc) => {
                upper_acc = acc;
            }
            AuxiliaryAccidentalOverride::ExplicitLower(acc) => {
                lower_acc = acc;
                used_leading_tone = false;
            }
            AuxiliaryAccidentalOverride::ExplicitBoth { upper, lower } => {
                upper_acc = upper;
                lower_acc = lower;
                used_leading_tone = false;
            }
            AuxiliaryAccidentalOverride::ForceSemitoneStep => {
                upper_acc = fit_accidental_for_target_midi(
                    upper_letter,
                    upper_octave,
                    i32::from(main_midi) + 1,
                )?;
                lower_acc = fit_accidental_for_target_midi(
                    lower_letter,
                    lower_octave,
                    i32::from(main_midi) - 1,
                )?;
            }
            AuxiliaryAccidentalOverride::ForceWholeToneStep => {
                upper_acc = fit_accidental_for_target_midi(
                    upper_letter,
                    upper_octave,
                    i32::from(main_midi) + 2,
                )?;
                lower_acc = fit_accidental_for_target_midi(
                    lower_letter,
                    lower_octave,
                    i32::from(main_midi) - 2,
                )?;
            }
        }

        let upper = WrittenPitch::new(upper_letter, upper_acc, upper_octave)?;
        let lower = WrittenPitch::new(lower_letter, lower_acc, lower_octave)?;
        let upper_midi = upper.to_midi_note()?;
        let lower_midi = lower.to_midi_note()?;

        Ok(ResolvedNeighbors {
            upper,
            lower,
            upper_semitones: i8::try_from(i32::from(upper_midi) - i32::from(main_midi))
                .map_err(|_| OrnamentSpecError::InvalidPitch("上方音程差值溢出".to_string()))?,
            lower_semitones: i8::try_from(i32::from(lower_midi) - i32::from(main_midi))
                .map_err(|_| OrnamentSpecError::InvalidPitch("下方音程差值溢出".to_string()))?,
            used_harmonic_minor_leading_tone: used_leading_tone,
            used_measure_accidental: used_measure_acc,
        })
    }

    pub fn allocate_ticks_exact(
        total_ticks: u32,
        weights: &[u32],
    ) -> Result<Vec<u32>, OrnamentSpecError> {
        if weights.is_empty() {
            return Err(OrnamentSpecError::InvalidDuration(
                "权重数组不能为空".to_string(),
            ));
        }
        let weight_sum: u64 = weights.iter().map(|&w| u64::from(w)).sum();
        if weight_sum == 0 {
            return Err(OrnamentSpecError::InvalidRatio(
                "时值细分权重总和必须大于 0".to_string(),
            ));
        }
        if usize::from(total_ticks < weights.len() as u32) == 1 {
            return Err(OrnamentSpecError::InvalidDuration(format!(
                "总时值 {} ticks 小于子切片数量 {}，无法保证每个切片至少 1 tick",
                total_ticks,
                weights.len()
            )));
        }

        let mut allocated = Vec::with_capacity(weights.len());
        let mut remainders = Vec::with_capacity(weights.len());
        let mut used: u64 = 0;

        for (idx, &w) in weights.iter().enumerate() {
            let numerator = u64::from(total_ticks) * u64::from(w);
            let floor_val = numerator / weight_sum;
            let rem = numerator % weight_sum;
            allocated.push(floor_val as u32);
            remainders.push((rem, idx));
            used += floor_val;
        }

        let mut leftover = u64::from(total_ticks).saturating_sub(used) as usize;
        remainders.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let mut cursor = 0usize;
        while leftover > 0 {
            let target_idx = remainders[cursor % remainders.len()].1;
            allocated[target_idx] = allocated[target_idx].saturating_add(1);
            leftover -= 1;
            cursor += 1;
        }

        for idx in 0..allocated.len() {
            if allocated[idx] == 0 {
                if let Some((donor_idx, _)) = allocated
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| **v > 1)
                    .max_by_key(|(_, v)| **v)
                {
                    allocated[donor_idx] -= 1;
                    allocated[idx] = 1;
                }
            }
        }

        let final_sum: u64 = allocated.iter().map(|&v| u64::from(v)).sum();
        if final_sum != u64::from(total_ticks) {
            return Err(OrnamentSpecError::InvalidDuration(format!(
                "时值守恒校验失败：期望 {}，实际 {}",
                total_ticks, final_sum
            )));
        }
        Ok(allocated)
    }

    pub fn realize_note(
        input: &OrnamentInputNote,
        key_sig: KeySignature,
        measure_state: &MeasureAccidentalState,
        cfg: &OrnamentPlaybackConfig,
    ) -> Result<OrnamentRealizationReport, OrnamentSpecError> {
        cfg.validate()?;
        input.validate()?;

        let resolved_start_style =
            Self::resolve_start_style(input.ornament_kind, cfg, input.start_style_override);
        let neighbors =
            Self::resolve_neighbors(input.pitch, key_sig, measure_state, input.aux_override, cfg)?;
        let mut diagnostics = Vec::new();
        if neighbors.used_measure_accidental {
            diagnostics.push(format!(
                "小节 {} 邻音推算已应用小节内临时变音记号",
                input.measure_index
            ));
        }
        if neighbors.used_harmonic_minor_leading_tone {
            diagnostics.push("已按和声小调惯例抬高下方导音辅助音".to_string());
        }

        let effective_nachschlag = if input.ornament_kind == OrnamentKind::TrillWithNachschlag
            && !input.nachschlag.enabled
        {
            diagnostics
                .push("带结束音颤音未显式配置尾音参数，已启用默认 1/4 结束音比例".to_string());
            NachschlagSpec::default_enabled()
        } else {
            input.nachschlag
        };

        let sub_notes = match input.ornament_kind {
            OrnamentKind::Trill | OrnamentKind::TrillWithNachschlag => realize_trill(
                input,
                &neighbors,
                resolved_start_style,
                effective_nachschlag,
                cfg,
                &mut diagnostics,
            )?,
            OrnamentKind::ShortTrill => realize_short_trill(
                input,
                &neighbors,
                resolved_start_style,
                cfg,
                &mut diagnostics,
            )?,
            OrnamentKind::UpperMordent => {
                realize_mordent(input, neighbors.upper, RealizedRole::UpperAuxiliary, cfg)?
            }
            OrnamentKind::LowerMordent => {
                realize_mordent(input, neighbors.lower, RealizedRole::LowerAuxiliary, cfg)?
            }
            OrnamentKind::Turn | OrnamentKind::TurnBetweenNotes => {
                realize_turn(input, &neighbors, false, cfg, &mut diagnostics)?
            }
            OrnamentKind::InvertedTurn => {
                realize_turn(input, &neighbors, true, cfg, &mut diagnostics)?
            }
        };

        let fingerprint = compute_sub_notes_fingerprint(
            input.note_id,
            cfg.era,
            input.ornament_kind,
            resolved_start_style,
            &sub_notes,
        );

        let report = OrnamentRealizationReport {
            note_id: input.note_id,
            measure_index: input.measure_index,
            era: cfg.era,
            ornament_kind: input.ornament_kind,
            resolved_start_style,
            neighbors,
            original_start_tick: input.start_tick,
            total_duration_ticks: input.duration_ticks,
            sub_notes,
            diagnostics,
            fingerprint_fnv1a64: fingerprint,
        };
        Self::audit_realization(&report)?;
        Ok(report)
    }

    pub fn realize_measure_sequence(
        notes: &[OrnamentInputNote],
        key_sig: KeySignature,
        cfg: &OrnamentPlaybackConfig,
    ) -> Result<MeasureSequenceSummary, OrnamentSpecError> {
        cfg.validate()?;
        let initial_measure = notes.first().map(|n| n.measure_index).unwrap_or(0);
        let mut measure_state = MeasureAccidentalState::new(initial_measure);
        let mut reports = Vec::with_capacity(notes.len());
        let mut measure_note_counts = BTreeMap::new();
        let mut total_sub_notes = 0usize;
        let mut total_diagnostics = 0usize;
        let mut hash = FNV1A_OFFSET_BASIS;

        for note in notes {
            measure_state.advance_to_measure(note.measure_index)?;
            let report = Self::realize_note(note, key_sig, &measure_state, cfg)?;
            measure_state.record_if_altered_from_key(note.pitch, key_sig);
            *measure_note_counts.entry(note.measure_index).or_insert(0) += 1;
            total_sub_notes += report.sub_notes.len();
            total_diagnostics += report.diagnostics.len();
            hash = fnv1a_mix_u64(hash, report.fingerprint_fnv1a64);
            reports.push(report);
        }

        Ok(MeasureSequenceSummary {
            reports,
            measure_note_counts,
            total_sub_notes,
            total_diagnostics,
            sequence_fingerprint_fnv1a64: hash,
        })
    }

    pub fn audit_realization(report: &OrnamentRealizationReport) -> Result<(), OrnamentSpecError> {
        if report.sub_notes.is_empty() {
            return Err(OrnamentSpecError::InvalidOrnament(format!(
                "音符 {} 展开结果不能为空",
                report.note_id
            )));
        }
        let mut expected_tick = report.original_start_tick;
        let mut total: u64 = 0;

        for (idx, sub) in report.sub_notes.iter().enumerate() {
            if sub.slice_index != idx as u32 {
                return Err(OrnamentSpecError::InvalidOrnament(format!(
                    "音符 {} 子切片序号不连续：期望 {}，实际 {}",
                    report.note_id, idx, sub.slice_index
                )));
            }
            if sub.start_tick != expected_tick {
                return Err(OrnamentSpecError::InvalidDuration(format!(
                    "音符 {} 子切片 {} 起始刻度不连续：期望 {}，实际 {}",
                    report.note_id, idx, expected_tick, sub.start_tick
                )));
            }
            if sub.duration_ticks == 0 {
                return Err(OrnamentSpecError::InvalidDuration(format!(
                    "音符 {} 子切片 {} 时值为 0",
                    report.note_id, idx
                )));
            }
            let pitch_midi = sub.pitch.to_midi_note()?;
            if pitch_midi != sub.midi_note {
                return Err(OrnamentSpecError::InvalidPitch(format!(
                    "音符 {} 子切片 {} MIDI 值与音名不一致",
                    report.note_id, idx
                )));
            }
            if sub.velocity == 0 || sub.velocity > MAX_MIDI_VELOCITY {
                return Err(OrnamentSpecError::InvalidOrnament(format!(
                    "音符 {} 子切片 {} 力度 {} 越界",
                    report.note_id, idx, sub.velocity
                )));
            }
            expected_tick = expected_tick.saturating_add(u64::from(sub.duration_ticks));
            total = total.saturating_add(u64::from(sub.duration_ticks));
        }

        if total != u64::from(report.total_duration_ticks) {
            return Err(OrnamentSpecError::InvalidDuration(format!(
                "音符 {} 展开总时值不守恒：期望 {}，实际 {}",
                report.note_id, report.total_duration_ticks, total
            )));
        }
        Ok(())
    }
}

fn fit_accidental_for_target_midi(
    letter: DiatonicLetter,
    octave: i8,
    target_midi: i32,
) -> Result<Accidental, OrnamentSpecError> {
    let natural_midi = (i32::from(octave) + 1) * 12 + letter.natural_semitone();
    let delta = target_midi - natural_midi;
    let alter = i8::try_from(delta).map_err(|_| {
        OrnamentSpecError::InvalidPitch(format!("强制音程调整差值 {} 超出变音记号表示范围", delta))
    })?;
    Accidental::from_alter(alter)
}

fn adjust_velocity(base: u8, offset: i8) -> u8 {
    let shifted = i16::from(base) + i16::from(offset);
    shifted.clamp(1, i16::from(MAX_MIDI_VELOCITY)) as u8
}

fn build_sub_notes_from_slices(
    start_tick: u64,
    durations: &[u32],
    entries: &[(WrittenPitch, u8, RealizedRole, bool)],
) -> Result<Vec<RealizedSubNote>, OrnamentSpecError> {
    if durations.len() != entries.len() {
        return Err(OrnamentSpecError::InvalidDuration(
            "切片时值数量与音符序列长度不一致".to_string(),
        ));
    }
    let mut cursor = start_tick;
    let mut out = Vec::with_capacity(entries.len());
    for (idx, (&dur, &(pitch, vel, role, accented))) in
        durations.iter().zip(entries.iter()).enumerate()
    {
        let midi_note = pitch.to_midi_note()?;
        out.push(RealizedSubNote {
            slice_index: idx as u32,
            start_tick: cursor,
            duration_ticks: dur,
            pitch,
            midi_note,
            velocity: vel,
            role,
            accented,
        });
        cursor = cursor.saturating_add(u64::from(dur));
    }
    Ok(out)
}

fn realize_trill(
    input: &OrnamentInputNote,
    neighbors: &ResolvedNeighbors,
    start_style: OrnamentStartStyle,
    nachschlag: NachschlagSpec,
    cfg: &OrnamentPlaybackConfig,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<RealizedSubNote>, OrnamentSpecError> {
    let tail_ticks = if nachschlag.enabled {
        nachschlag.compute_tail_ticks(input.duration_ticks, cfg.min_slice_ticks)?
    } else {
        0
    };
    let body_ticks = input.duration_ticks.saturating_sub(tail_ticks);
    let max_body_slices = if nachschlag.enabled {
        cfg.max_oscillation_slices.saturating_sub(2).max(2)
    } else {
        cfg.max_oscillation_slices
    };

    let raw_count = (body_ticks / cfg.base_trill_rate_ticks).max(2);
    let max_by_min = (body_ticks / cfg.min_slice_ticks).max(1);
    let slice_count = raw_count.min(max_body_slices).min(max_by_min) as usize;

    let start_on_upper = matches!(start_style, OrnamentStartStyle::UpperAuxiliaryStart);
    let start_on_lower = matches!(start_style, OrnamentStartStyle::LowerAuxiliaryStart);
    let accent_first = matches!(
        start_style,
        OrnamentStartStyle::OnBeatAccentStart | OrnamentStartStyle::UpperAuxiliaryStart
    );

    let mut entries = Vec::with_capacity(slice_count + 2);
    let mut weights = Vec::with_capacity(slice_count);

    for idx in 0..slice_count {
        let (pitch, role) = if start_on_lower && idx == 0 {
            (neighbors.lower, RealizedRole::LowerAuxiliary)
        } else if (start_on_upper && idx % 2 == 0) || (!start_on_upper && idx % 2 == 1) {
            (neighbors.upper, RealizedRole::UpperAuxiliary)
        } else {
            (input.pitch, RealizedRole::MainNote)
        };
        let vel_offset = match role {
            RealizedRole::MainNote => {
                if idx == 0 && accent_first {
                    cfg.primary_velocity_boost
                } else {
                    0
                }
            }
            _ => {
                if idx == 0 && accent_first {
                    cfg.primary_velocity_boost
                        .saturating_add(cfg.auxiliary_velocity_offset)
                } else {
                    cfg.auxiliary_velocity_offset
                }
            }
        };
        let weight = if cfg.auto_speed_up_trill_tail && slice_count >= 6 {
            let split = slice_count / 2;
            if idx < split { 4 } else { 3 }
        } else {
            1
        };
        weights.push(weight);
        entries.push((
            pitch,
            adjust_velocity(input.velocity, vel_offset),
            role,
            idx == 0 && accent_first,
        ));
    }

    if cfg.auto_speed_up_trill_tail && slice_count >= 6 {
        diagnostics.push("长颤音后半段已启用渐快细分权重（4:3）".to_string());
    }

    let mut durations = OrnamentPlaybackEngine::allocate_ticks_exact(body_ticks, &weights)?;

    if nachschlag.enabled {
        let tail_durs = OrnamentPlaybackEngine::allocate_ticks_exact(tail_ticks, &[1, 1])?;
        let landing_pitch = match nachschlag.mode {
            NachschlagMode::TrailingTurnToResolution => {
                nachschlag.resolution_pitch.unwrap_or(input.pitch)
            }
            NachschlagMode::AnticipatoryLowerToMain | NachschlagMode::CustomTailRatio => {
                input.pitch
            }
        };
        let tail_vel = adjust_velocity(input.velocity, cfg.nachschlag_velocity_offset);
        entries.push((
            neighbors.lower,
            tail_vel,
            RealizedRole::NachschlagPassing,
            false,
        ));
        entries.push((
            landing_pitch,
            tail_vel,
            RealizedRole::NachschlagLanding,
            false,
        ));
        durations.extend_from_slice(&tail_durs);
        diagnostics.push(format!(
            "已分配结束音尾音 {} ticks（{}），落音 {}",
            tail_ticks,
            match nachschlag.mode {
                NachschlagMode::AnticipatoryLowerToMain => "下方邻音回主音",
                NachschlagMode::TrailingTurnToResolution => "回音式导向解决音",
                NachschlagMode::CustomTailRatio => "自定义尾音比例",
            },
            landing_pitch.format_name()
        ));
    }

    build_sub_notes_from_slices(input.start_tick, &durations, &entries)
}

fn realize_short_trill(
    input: &OrnamentInputNote,
    neighbors: &ResolvedNeighbors,
    start_style: OrnamentStartStyle,
    cfg: &OrnamentPlaybackConfig,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<RealizedSubNote>, OrnamentSpecError> {
    if input.duration_ticks < 3 {
        return Err(OrnamentSpecError::InvalidDuration(format!(
            "短颤音总时值 {} ticks 小于最小要求 3 ticks",
            input.duration_ticks
        )));
    }
    let aux_vel = adjust_velocity(input.velocity, cfg.auxiliary_velocity_offset);
    let main_vel = adjust_velocity(input.velocity, cfg.primary_velocity_boost);

    let (entries, weights) = match start_style {
        OrnamentStartStyle::UpperAuxiliaryStart => {
            diagnostics.push("短颤音按巴洛克惯例从上方邻音起音（4 切片）".to_string());
            (
                vec![
                    (
                        neighbors.upper,
                        main_vel,
                        RealizedRole::UpperAuxiliary,
                        true,
                    ),
                    (input.pitch, input.velocity, RealizedRole::MainNote, false),
                    (
                        neighbors.upper,
                        aux_vel,
                        RealizedRole::UpperAuxiliary,
                        false,
                    ),
                    (input.pitch, input.velocity, RealizedRole::MainNote, false),
                ],
                vec![1, 1, 1, 3],
            )
        }
        _ => (
            vec![
                (input.pitch, main_vel, RealizedRole::MainNote, true),
                (
                    neighbors.upper,
                    aux_vel,
                    RealizedRole::UpperAuxiliary,
                    false,
                ),
                (input.pitch, input.velocity, RealizedRole::MainNote, false),
            ],
            vec![1, 1, 4],
        ),
    };

    let durations = OrnamentPlaybackEngine::allocate_ticks_exact(input.duration_ticks, &weights)?;
    build_sub_notes_from_slices(input.start_tick, &durations, &entries)
}

fn realize_mordent(
    input: &OrnamentInputNote,
    aux_pitch: WrittenPitch,
    aux_role: RealizedRole,
    cfg: &OrnamentPlaybackConfig,
) -> Result<Vec<RealizedSubNote>, OrnamentSpecError> {
    if input.duration_ticks < 3 {
        return Err(OrnamentSpecError::InvalidDuration(format!(
            "波音总时值 {} ticks 小于最小要求 3 ticks",
            input.duration_ticks
        )));
    }
    let main_vel = adjust_velocity(input.velocity, cfg.primary_velocity_boost);
    let aux_vel = adjust_velocity(input.velocity, cfg.auxiliary_velocity_offset);
    let weights = [1u32, 1u32, 6u32];
    let durations = OrnamentPlaybackEngine::allocate_ticks_exact(input.duration_ticks, &weights)?;
    let entries = [
        (input.pitch, main_vel, RealizedRole::MainNote, true),
        (aux_pitch, aux_vel, aux_role, false),
        (input.pitch, input.velocity, RealizedRole::MainNote, false),
    ];
    build_sub_notes_from_slices(input.start_tick, &durations, &entries)
}

fn realize_turn(
    input: &OrnamentInputNote,
    neighbors: &ResolvedNeighbors,
    inverted: bool,
    cfg: &OrnamentPlaybackConfig,
    diagnostics: &mut Vec<String>,
) -> Result<Vec<RealizedSubNote>, OrnamentSpecError> {
    let (first_pitch, first_role, third_pitch, third_role) = if inverted {
        (
            neighbors.lower,
            RealizedRole::LowerAuxiliary,
            neighbors.upper,
            RealizedRole::UpperAuxiliary,
        )
    } else {
        (
            neighbors.upper,
            RealizedRole::UpperAuxiliary,
            neighbors.lower,
            RealizedRole::LowerAuxiliary,
        )
    };

    let aux_vel = adjust_velocity(input.velocity, cfg.auxiliary_velocity_offset);
    let main_vel = adjust_velocity(input.velocity, cfg.primary_velocity_boost);
    let is_dotted = input.is_dotted || input.dots_count > 0;

    if is_dotted
        && !matches!(
            cfg.dotted_turn_policy,
            DottedTurnSplitPolicy::BalancedFourSlice
        )
    {
        let (hold_num, hold_den) = cfg.dotted_turn_policy.hold_fraction();
        if hold_num > 0 {
            let hold_ticks = (u64::from(input.duration_ticks) * u64::from(hold_num)
                / u64::from(hold_den)) as u32;
            let turn_ticks = input.duration_ticks.saturating_sub(hold_ticks);
            if hold_ticks > 0 && turn_ticks >= 4 {
                let turn_weights = match cfg.dotted_turn_policy {
                    DottedTurnSplitPolicy::AnticipatedTripletTail => [1u32, 1u32, 1u32, 3u32],
                    _ => [1u32, 1u32, 1u32, 1u32],
                };
                let turn_durs =
                    OrnamentPlaybackEngine::allocate_ticks_exact(turn_ticks, &turn_weights)?;
                let mut durations = Vec::with_capacity(5);
                durations.push(hold_ticks);
                durations.extend_from_slice(&turn_durs);
                let entries = [
                    (input.pitch, main_vel, RealizedRole::DottedHoldMain, true),
                    (first_pitch, aux_vel, first_role, false),
                    (input.pitch, input.velocity, RealizedRole::MainNote, false),
                    (third_pitch, aux_vel, third_role, false),
                    (input.pitch, input.velocity, RealizedRole::MainNote, false),
                ];
                diagnostics.push(format!(
                    "附点音符回音已按 {} 拆分为保持 {} ticks + 回音 {} ticks",
                    cfg.dotted_turn_policy.label_zh(),
                    hold_ticks,
                    turn_ticks
                ));
                return build_sub_notes_from_slices(input.start_tick, &durations, &entries);
            }
        }
    }

    if input.duration_ticks < 4 {
        return Err(OrnamentSpecError::InvalidDuration(format!(
            "回音总时值 {} ticks 小于最小要求 4 ticks",
            input.duration_ticks
        )));
    }
    let durations =
        OrnamentPlaybackEngine::allocate_ticks_exact(input.duration_ticks, &[1, 1, 1, 1])?;
    let entries = [
        (first_pitch, aux_vel, first_role, true),
        (input.pitch, main_vel, RealizedRole::MainNote, false),
        (third_pitch, aux_vel, third_role, false),
        (input.pitch, input.velocity, RealizedRole::MainNote, false),
    ];
    build_sub_notes_from_slices(input.start_tick, &durations, &entries)
}

fn fnv1a_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_sub_notes_fingerprint(
    note_id: u64,
    era: PerformanceEra,
    kind: OrnamentKind,
    start_style: OrnamentStartStyle,
    sub_notes: &[RealizedSubNote],
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_mix_u64(hash, note_id);
    hash = fnv1a_mix_u64(hash, era as u64);
    hash = fnv1a_mix_u64(hash, kind as u64);
    hash = fnv1a_mix_u64(hash, start_style as u64);
    hash = fnv1a_mix_u64(hash, sub_notes.len() as u64);
    for sub in sub_notes {
        hash = fnv1a_mix_u64(hash, sub.start_tick);
        hash = fnv1a_mix_u64(hash, u64::from(sub.duration_ticks));
        hash = fnv1a_mix_u64(hash, u64::from(sub.midi_note));
        hash = fnv1a_mix_u64(hash, u64::from(sub.velocity));
        hash = fnv1a_mix_u64(hash, sub.role as u64);
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrillPresetId {
    BaroqueHarpsichord,
    ClassicalPiano,
    RomanticViolin,
    ModernStudio,
}

impl TrillPresetId {
    pub fn config(self) -> OrnamentPlaybackConfig {
        match self {
            Self::BaroqueHarpsichord => OrnamentPlaybackConfig::baroque_default(),
            Self::ClassicalPiano => OrnamentPlaybackConfig::classical_default(),
            Self::RomanticViolin => OrnamentPlaybackConfig::romantic_default(),
            Self::ModernStudio => OrnamentPlaybackConfig::modern_strict(),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BaroqueHarpsichord => "巴洛克羽管键琴预设",
            Self::ClassicalPiano => "古典钢琴预设",
            Self::RomanticViolin => "浪漫小提琴预设",
            Self::ModernStudio => "现代录音室精确预设",
        }
    }
}

pub fn batch_preview_eras(
    input: &OrnamentInputNote,
    key_sig: KeySignature,
) -> Result<BTreeMap<PerformanceEra, OrnamentRealizationReport>, OrnamentSpecError> {
    let measure_state = MeasureAccidentalState::new(input.measure_index);
    let eras = [
        PerformanceEra::Baroque,
        PerformanceEra::Classical,
        PerformanceEra::Romantic,
        PerformanceEra::Modern,
    ];
    let mut map = BTreeMap::new();
    for era in eras {
        let cfg = match era {
            PerformanceEra::Baroque => OrnamentPlaybackConfig::baroque_default(),
            PerformanceEra::Classical => OrnamentPlaybackConfig::classical_default(),
            PerformanceEra::Romantic => OrnamentPlaybackConfig::romantic_default(),
            PerformanceEra::Modern => OrnamentPlaybackConfig::modern_strict(),
        };
        let report = OrnamentPlaybackEngine::realize_note(input, key_sig, &measure_state, &cfg)?;
        map.insert(era, report);
    }
    Ok(map)
}

#[cfg(test)]
mod tests;
