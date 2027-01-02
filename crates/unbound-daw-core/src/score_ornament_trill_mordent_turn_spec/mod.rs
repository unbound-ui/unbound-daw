use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SCHEMA_VERSION: u32 = 1;
const DEFAULT_PPQ: u32 = 960;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15360;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_AUDIBLE_MS_FLOOR: f64 = 10.0;
const MIN_AUDIBLE_MS_CEIL: f64 = 500.0;
const MIN_TRILL_HZ: f64 = 2.0;
const MAX_TRILL_HZ: f64 = 30.0;
const MIN_MORDENT_RATIO_BPS: u16 = 500;
const MAX_MORDENT_RATIO_BPS: u16 = 7500;
const MIN_TURN_DELAY_RATIO_BPS: u16 = 1000;
const MAX_TURN_DELAY_RATIO_BPS: u16 = 8000;
const MAX_PRE_BEAT_MS_CEIL: f64 = 400.0;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;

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
    pub fn semitone_offset(&self) -> i16 {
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

    pub fn diatonic_index(&self) -> usize {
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

    pub fn from_diatonic_index(index: usize) -> Self {
        match index % 7 {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }

    pub fn step_up(&self) -> (Self, i8) {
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

    pub fn step_down(&self) -> (Self, i8) {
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

    pub fn label_zh(&self) -> &'static str {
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

    fn tag_byte(&self) -> u8 {
        self.diatonic_index() as u8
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
    pub fn semitone_delta(&self) -> i16 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub fn from_semitone_delta(delta: i16) -> Option<Self> {
        match delta {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }

    pub fn raise_one_semitone(&self) -> Self {
        match self {
            Self::DoubleFlat => Self::Flat,
            Self::Flat => Self::Natural,
            Self::Natural => Self::Sharp,
            Self::Sharp => Self::DoubleSharp,
            Self::DoubleSharp => Self::DoubleSharp,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::DoubleFlat => "重降",
            Self::Flat => "降",
            Self::Natural => "还原",
            Self::Sharp => "升",
            Self::DoubleSharp => "重升",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::DoubleFlat => 0,
            Self::Flat => 1,
            Self::Natural => 2,
            Self::Sharp => 3,
            Self::DoubleSharp => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinorAscending,
    MelodicMinorDescending,
}

impl KeyMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinorAscending => "旋律小调上行",
            Self::MelodicMinorDescending => "旋律小调下行",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, OrnamentError> {
        if !(-7..=7).contains(&fifths) {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidKeySignature,
                "E_KEY_FIFTHS_RANGE",
                format!("调号五度圈编号超出范围：{}（合法范围为 -7 至 7）", fifths),
            ));
        }
        Ok(Self { fifths, mode })
    }

    pub fn c_major() -> Self {
        Self {
            fifths: 0,
            mode: KeyMode::Major,
        }
    }

    pub fn a_minor() -> Self {
        Self {
            fifths: 0,
            mode: KeyMode::NaturalMinor,
        }
    }

    pub fn g_major() -> Self {
        Self {
            fifths: 1,
            mode: KeyMode::Major,
        }
    }

    pub fn f_major() -> Self {
        Self {
            fifths: -1,
            mode: KeyMode::Major,
        }
    }

    pub fn d_minor_harmonic() -> Self {
        Self {
            fifths: -1,
            mode: KeyMode::HarmonicMinor,
        }
    }

    pub fn tonic_letter(&self) -> NoteLetter {
        let major_idx = (self.fifths as i32 * 4).rem_euclid(7) as usize;
        match self.mode {
            KeyMode::Major => NoteLetter::from_diatonic_index(major_idx),
            KeyMode::NaturalMinor
            | KeyMode::HarmonicMinor
            | KeyMode::MelodicMinorAscending
            | KeyMode::MelodicMinorDescending => {
                NoteLetter::from_diatonic_index((major_idx + 5) % 7)
            }
        }
    }

    pub fn base_accidental_for(&self, letter: NoteLetter) -> Accidental {
        let sharp_order = [
            NoteLetter::F,
            NoteLetter::C,
            NoteLetter::G,
            NoteLetter::D,
            NoteLetter::A,
            NoteLetter::E,
            NoteLetter::B,
        ];
        let flat_order = [
            NoteLetter::B,
            NoteLetter::E,
            NoteLetter::A,
            NoteLetter::D,
            NoteLetter::G,
            NoteLetter::C,
            NoteLetter::F,
        ];
        if self.fifths > 0 {
            let count = self.fifths as usize;
            if sharp_order[..count].contains(&letter) {
                return Accidental::Sharp;
            }
        } else if self.fifths < 0 {
            let count = (-self.fifths) as usize;
            if flat_order[..count].contains(&letter) {
                return Accidental::Flat;
            }
        }
        Accidental::Natural
    }

    pub fn accidental_for_in_mode(&self, letter: NoteLetter) -> Accidental {
        let base = self.base_accidental_for(letter);
        let tonic_idx = self.tonic_letter().diatonic_index();
        let degree = (letter.diatonic_index() + 7 - tonic_idx) % 7;
        match self.mode {
            KeyMode::Major | KeyMode::NaturalMinor | KeyMode::MelodicMinorDescending => base,
            KeyMode::HarmonicMinor => {
                if degree == 6 {
                    base.raise_one_semitone()
                } else {
                    base
                }
            }
            KeyMode::MelodicMinorAscending => {
                if degree == 5 || degree == 6 {
                    base.raise_one_semitone()
                } else {
                    base
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitch {
    pub letter: NoteLetter,
    pub accidental: Accidental,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(
        letter: NoteLetter,
        accidental: Accidental,
        octave: i8,
    ) -> Result<Self, OrnamentError> {
        let pitch = Self {
            letter,
            accidental,
            octave,
        };
        let _ = pitch.to_midi()?;
        Ok(pitch)
    }

    pub fn to_midi(&self) -> Result<u8, OrnamentError> {
        let raw = (self.octave as i16 + 1) * 12
            + self.letter.semitone_offset()
            + self.accidental.semitone_delta();
        if !(0..=127).contains(&raw) {
            return Err(OrnamentError::new(
                ErrorCategory::PitchOutOfRange,
                "E_MIDI_PITCH_RANGE",
                format!(
                    "音高 {} 换算得到的 MIDI 音高值 {} 超出合法范围 0 至 127",
                    self.label_zh(),
                    raw
                ),
            ));
        }
        Ok(raw as u8)
    }

    pub fn label_zh(&self) -> String {
        format!(
            "{}{}{}",
            self.accidental.label_zh(),
            self.letter.label_zh(),
            self.octave
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuxiliaryDirection {
    Upper,
    Lower,
}

impl AuxiliaryDirection {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Upper => "上方辅助音",
            Self::Lower => "下方辅助音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccidentalOverride {
    pub upper: Option<Accidental>,
    pub lower: Option<Accidental>,
}

impl AccidentalOverride {
    pub fn none() -> Self {
        Self {
            upper: None,
            lower: None,
        }
    }

    pub fn with_upper(accidental: Accidental) -> Self {
        Self {
            upper: Some(accidental),
            lower: None,
        }
    }

    pub fn with_lower(accidental: Accidental) -> Self {
        Self {
            upper: None,
            lower: Some(accidental),
        }
    }

    pub fn with_both(upper: Accidental, lower: Accidental) -> Self {
        Self {
            upper: Some(upper),
            lower: Some(lower),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IntervalQuality {
    Unison,
    DiminishedSecond,
    MinorSecond,
    MajorSecond,
    AugmentedSecond,
    CustomSemitones(i16),
}

impl IntervalQuality {
    pub fn from_abs_semitones(abs_semitones: i16) -> Self {
        match abs_semitones {
            0 => Self::Unison,
            1 => Self::MinorSecond,
            2 => Self::MajorSecond,
            3 => Self::AugmentedSecond,
            other => Self::CustomSemitones(other),
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Unison => "同度",
            Self::DiminishedSecond => "减二度",
            Self::MinorSecond => "小二度",
            Self::MajorSecond => "大二度",
            Self::AugmentedSecond => "增二度",
            Self::CustomSemitones(_) => "非常规音程",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DerivedAuxiliary {
    pub principal: SpelledPitch,
    pub principal_midi: u8,
    pub auxiliary: SpelledPitch,
    pub auxiliary_midi: u8,
    pub direction: AuxiliaryDirection,
    pub signed_semitones: i16,
    pub interval: IntervalQuality,
    pub overridden: bool,
}

pub fn derive_auxiliary_pitch(
    principal: SpelledPitch,
    key: KeySignature,
    direction: AuxiliaryDirection,
    override_acc: Option<Accidental>,
) -> Result<DerivedAuxiliary, OrnamentError> {
    let principal_midi = principal.to_midi()?;
    let (target_letter, octave_delta) = match direction {
        AuxiliaryDirection::Upper => principal.letter.step_up(),
        AuxiliaryDirection::Lower => principal.letter.step_down(),
    };
    let target_octave = principal.octave.checked_add(octave_delta).ok_or_else(|| {
        OrnamentError::new(
            ErrorCategory::PitchOutOfRange,
            "E_OCTAVE_OVERFLOW",
            format!("推导{}时八度值溢出", direction.label_zh()),
        )
    })?;
    let (accidental, overridden) = match override_acc {
        Some(acc) => (acc, true),
        None => (key.accidental_for_in_mode(target_letter), false),
    };
    let auxiliary = SpelledPitch::new(target_letter, accidental, target_octave)?;
    let auxiliary_midi = auxiliary.to_midi()?;
    let signed_semitones = auxiliary_midi as i16 - principal_midi as i16;
    let abs_semitones = signed_semitones.abs();
    let interval = if abs_semitones == 0 {
        IntervalQuality::DiminishedSecond
    } else {
        IntervalQuality::from_abs_semitones(abs_semitones)
    };
    Ok(DerivedAuxiliary {
        principal,
        principal_midi,
        auxiliary,
        auxiliary_midi,
        direction,
        signed_semitones,
        interval,
        overridden,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrnamentKind {
    Trill,
    UpperMordent,
    LowerMordent,
    Turn,
    InvertedTurn,
}

impl OrnamentKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Trill => "颤音",
            Self::UpperMordent => "上波音",
            Self::LowerMordent => "下波音",
            Self::Turn => "顺回音",
            Self::InvertedTurn => "逆回音",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Trill => 1,
            Self::UpperMordent => 2,
            Self::LowerMordent => 3,
            Self::Turn => 4,
            Self::InvertedTurn => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PerformanceStyle {
    Baroque,
    Romantic,
}

impl PerformanceStyle {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Baroque => "巴洛克拍上起风格",
            Self::Romantic => "浪漫派提前起风格",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Baroque => 1,
            Self::Romantic => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrillStartPolicy {
    StyleDefault,
    ForceUpperAuxiliary,
    ForcePrincipal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TerminationKind {
    Auto,
    None,
    Nachschlag,
    AnticipatedResolution,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrnamentSpec {
    pub kind: OrnamentKind,
    pub style: PerformanceStyle,
    pub accidental_override: AccidentalOverride,
    pub trill_start_policy: TrillStartPolicy,
    pub termination: TerminationKind,
    pub turn_delayed: bool,
    pub allow_pre_beat: bool,
    pub velocity_accent_delta: i8,
}

impl OrnamentSpec {
    pub fn new(kind: OrnamentKind, style: PerformanceStyle) -> Self {
        let allow_pre_beat = matches!(style, PerformanceStyle::Romantic);
        Self {
            kind,
            style,
            accidental_override: AccidentalOverride::none(),
            trill_start_policy: TrillStartPolicy::StyleDefault,
            termination: TerminationKind::Auto,
            turn_delayed: false,
            allow_pre_beat,
            velocity_accent_delta: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoContext {
    pub bpm: f64,
    pub ppq: u32,
    pub min_audible_ms: f64,
    pub target_trill_hz: f64,
    pub max_oscillation_hz: f64,
    pub mordent_max_ratio_bps: u16,
    pub turn_delay_ratio_bps: u16,
    pub max_pre_beat_ms: f64,
}

impl TempoContext {
    pub fn standard(bpm: f64) -> Result<Self, OrnamentError> {
        let ctx = Self {
            bpm,
            ppq: DEFAULT_PPQ,
            min_audible_ms: 35.0,
            target_trill_hz: 9.5,
            max_oscillation_hz: 14.0,
            mordent_max_ratio_bps: 2500,
            turn_delay_ratio_bps: 5000,
            max_pre_beat_ms: 90.0,
        };
        ctx.validate()?;
        Ok(ctx)
    }

    pub fn validate(&self) -> Result<(), OrnamentError> {
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidTempoContext,
                "E_TEMPO_BPM_RANGE",
                format!(
                    "速度 BPM 数值非法：{}（必须为有限数值且位于 {} 至 {} 之间）",
                    self.bpm, MIN_BPM, MAX_BPM
                ),
            ));
        }
        if self.ppq < MIN_PPQ || self.ppq > MAX_PPQ {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidTempoContext,
                "E_TEMPO_PPQ_RANGE",
                format!(
                    "四分音符分辨率 PPQ 超出合法范围：{}（必须位于 {} 至 {} 之间）",
                    self.ppq, MIN_PPQ, MAX_PPQ
                ),
            ));
        }
        if !self.min_audible_ms.is_finite()
            || self.min_audible_ms < MIN_AUDIBLE_MS_FLOOR
            || self.min_audible_ms > MIN_AUDIBLE_MS_CEIL
        {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidTempoContext,
                "E_MIN_AUDIBLE_MS_RANGE",
                format!(
                    "最小可听时值非法：{} 毫秒（必须位于 {} 至 {} 毫秒之间）",
                    self.min_audible_ms, MIN_AUDIBLE_MS_FLOOR, MIN_AUDIBLE_MS_CEIL
                ),
            ));
        }
        if !self.target_trill_hz.is_finite()
            || self.target_trill_hz < MIN_TRILL_HZ
            || self.target_trill_hz > MAX_TRILL_HZ
        {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidTempoContext,
                "E_TARGET_TRILL_HZ_RANGE",
                format!(
                    "目标颤音振荡频率非法：{} 赫兹（必须位于 {} 至 {} 赫兹之间）",
                    self.target_trill_hz, MIN_TRILL_HZ, MAX_TRILL_HZ
                ),
            ));
        }
        if !self.max_oscillation_hz.is_finite()
            || self.max_oscillation_hz < self.target_trill_hz
            || self.max_oscillation_hz > MAX_TRILL_HZ
        {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidTempoContext,
                "E_MAX_OSC_HZ_RANGE",
                format!(
                    "最高振荡频率上限非法：{} 赫兹（须不低于目标频率 {} 且不超过 {} 赫兹）",
                    self.max_oscillation_hz, self.target_trill_hz, MAX_TRILL_HZ
                ),
            ));
        }
        if self.mordent_max_ratio_bps < MIN_MORDENT_RATIO_BPS
            || self.mordent_max_ratio_bps > MAX_MORDENT_RATIO_BPS
        {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidTempoContext,
                "E_MORDENT_RATIO_RANGE",
                format!(
                    "波音时值占比上限非法：{} 万分比（合法范围为 {} 至 {}）",
                    self.mordent_max_ratio_bps, MIN_MORDENT_RATIO_BPS, MAX_MORDENT_RATIO_BPS
                ),
            ));
        }
        if self.turn_delay_ratio_bps < MIN_TURN_DELAY_RATIO_BPS
            || self.turn_delay_ratio_bps > MAX_TURN_DELAY_RATIO_BPS
        {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidTempoContext,
                "E_TURN_DELAY_RATIO_RANGE",
                format!(
                    "延迟回音前置占比非法：{} 万分比（合法范围为 {} 至 {}）",
                    self.turn_delay_ratio_bps, MIN_TURN_DELAY_RATIO_BPS, MAX_TURN_DELAY_RATIO_BPS
                ),
            ));
        }
        if !self.max_pre_beat_ms.is_finite()
            || self.max_pre_beat_ms < 0.0
            || self.max_pre_beat_ms > MAX_PRE_BEAT_MS_CEIL
        {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidTempoContext,
                "E_MAX_PRE_BEAT_MS_RANGE",
                format!(
                    "提前起最大时长非法：{} 毫秒（必须位于 0 至 {} 毫秒之间）",
                    self.max_pre_beat_ms, MAX_PRE_BEAT_MS_CEIL
                ),
            ));
        }
        Ok(())
    }

    pub fn ticks_from_ms(&self, ms: f64) -> u64 {
        if !ms.is_finite() || ms <= 0.0 {
            return 0;
        }
        let ticks_per_sec = (self.bpm / 60.0) * (self.ppq as f64);
        let raw = (ticks_per_sec * (ms / 1000.0)).round();
        if raw < 1.0 { 1 } else { raw as u64 }
    }

    pub fn ms_from_ticks(&self, ticks: u64) -> f64 {
        if ticks == 0 {
            return 0.0;
        }
        let ticks_per_sec = (self.bpm / 60.0) * (self.ppq as f64);
        (ticks as f64 / ticks_per_sec) * 1000.0
    }

    pub fn min_audible_ticks(&self) -> u64 {
        self.ticks_from_ms(self.min_audible_ms).max(1)
    }

    pub fn max_pre_beat_ticks(&self) -> u64 {
        if self.max_pre_beat_ms <= 0.0 {
            0
        } else {
            self.ticks_from_ms(self.max_pre_beat_ms)
        }
    }

    pub fn adaptive_trill_step_ticks(&self) -> (u64, f64, bool) {
        let tempo_scale = (self.bpm / 120.0).clamp(0.75, 1.35);
        let desired_hz = (self.target_trill_hz * tempo_scale).min(self.max_oscillation_hz);
        let min_step_ms_by_hz = 1000.0 / self.max_oscillation_hz;
        let ideal_step_ms = (1000.0 / desired_hz).max(min_step_ms_by_hz);
        let clamped_to_min = ideal_step_ms < self.min_audible_ms;
        let final_step_ms = if clamped_to_min {
            self.min_audible_ms
        } else {
            ideal_step_ms
        };
        let step_ticks = self
            .ticks_from_ms(final_step_ms)
            .max(self.min_audible_ticks());
        let actual_ms = self.ms_from_ticks(step_ticks);
        let effective_hz = if actual_ms > 0.0 {
            1000.0 / actual_ms
        } else {
            desired_hz
        };
        (step_ticks, effective_hz, clamped_to_min)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostNote {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: SpelledPitch,
    pub velocity: u8,
    pub next_pitch: Option<SpelledPitch>,
}

impl HostNote {
    pub fn validate(&self) -> Result<(), OrnamentError> {
        if self.duration_ticks == 0 {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidHostNote,
                "E_NOTE_ZERO_DURATION",
                format!("宿主音符 {} 时值为 0 刻，无法展开装饰音", self.note_id),
            ));
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(OrnamentError::new(
                ErrorCategory::InvalidHostNote,
                "E_NOTE_VELOCITY_RANGE",
                format!(
                    "宿主音符 {} 力度值 {} 超出合法范围 1 至 127",
                    self.note_id, self.velocity
                ),
            ));
        }
        let _ = self.pitch.to_midi()?;
        if let Some(next_p) = self.next_pitch {
            let _ = next_p.to_midi()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrnamentEventRole {
    Principal,
    UpperAuxiliary,
    LowerAuxiliary,
    TerminationLower,
    TerminationMain,
    PreBeatGrace,
}

impl OrnamentEventRole {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Principal => "主音",
            Self::UpperAuxiliary => "上方辅助音",
            Self::LowerAuxiliary => "下方辅助音",
            Self::TerminationLower => "尾音下邻音",
            Self::TerminationMain => "尾音主音收束",
            Self::PreBeatGrace => "拍前倚音",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Principal => 1,
            Self::UpperAuxiliary => 2,
            Self::LowerAuxiliary => 3,
            Self::TerminationLower => 4,
            Self::TerminationMain => 5,
            Self::PreBeatGrace => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpandedNoteEvent {
    pub sequence_index: usize,
    pub source_note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch_midi: u8,
    pub spelled_pitch: SpelledPitch,
    pub velocity: u8,
    pub role: OrnamentEventRole,
    pub is_pre_beat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Degraded,
}

impl DiagnosticSeverity {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Degraded => "降级",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticCode {
    TempoClampedToMinAudible,
    DurationTooShortForFullOrnament,
    TerminationOmittedDueToShortDuration,
    PreBeatClampedAtTimelineOrigin,
    EnharmonicUnisonAuxiliary,
    AugmentedSecondAuxiliary,
    AccidentalOverrideApplied,
    BaroqueOnBeatStartApplied,
    RomanticPreBeatApplied,
    RomanticMainNoteStartApplied,
}

impl DiagnosticCode {
    pub fn code_str(&self) -> &'static str {
        match self {
            Self::TempoClampedToMinAudible => "D_TEMPO_CLAMPED_MIN_AUDIBLE",
            Self::DurationTooShortForFullOrnament => "D_DURATION_TOO_SHORT",
            Self::TerminationOmittedDueToShortDuration => "D_TERMINATION_OMITTED",
            Self::PreBeatClampedAtTimelineOrigin => "D_PRE_BEAT_CLAMPED_ORIGIN",
            Self::EnharmonicUnisonAuxiliary => "D_ENHARMONIC_UNISON_AUX",
            Self::AugmentedSecondAuxiliary => "D_AUGMENTED_SECOND_AUX",
            Self::AccidentalOverrideApplied => "D_ACCIDENTAL_OVERRIDE",
            Self::BaroqueOnBeatStartApplied => "D_BAROQUE_ON_BEAT",
            Self::RomanticPreBeatApplied => "D_ROMANTIC_PRE_BEAT",
            Self::RomanticMainNoteStartApplied => "D_ROMANTIC_MAIN_START",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::TempoClampedToMinAudible => 1,
            Self::DurationTooShortForFullOrnament => 2,
            Self::TerminationOmittedDueToShortDuration => 3,
            Self::PreBeatClampedAtTimelineOrigin => 4,
            Self::EnharmonicUnisonAuxiliary => 5,
            Self::AugmentedSecondAuxiliary => 6,
            Self::AccidentalOverrideApplied => 7,
            Self::BaroqueOnBeatStartApplied => 8,
            Self::RomanticPreBeatApplied => 9,
            Self::RomanticMainNoteStartApplied => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentDiagnostic {
    pub note_id: u64,
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ErrorCategory {
    PitchOutOfRange,
    InvalidKeySignature,
    InvalidTempoContext,
    InvalidHostNote,
    SnapshotMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentError {
    pub category: ErrorCategory,
    pub code: &'static str,
    pub message_zh: String,
}

impl OrnamentError {
    pub fn new(category: ErrorCategory, code: &'static str, message_zh: String) -> Self {
        Self {
            category,
            code,
            message_zh,
        }
    }
}

impl fmt::Display for OrnamentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message_zh)
    }
}

impl std::error::Error for OrnamentError {}

#[derive(Debug, Clone, PartialEq)]
pub struct OrnamentExpansionResult {
    pub note_id: u64,
    pub ornament_kind: OrnamentKind,
    pub style: PerformanceStyle,
    pub upper_auxiliary: Option<DerivedAuxiliary>,
    pub lower_auxiliary: Option<DerivedAuxiliary>,
    pub effective_oscillation_hz: f64,
    pub termination_applied: bool,
    pub pre_beat_ticks_used: u64,
    pub on_beat_duration_ticks: u64,
    pub events: Vec<ExpandedNoteEvent>,
    pub diagnostics: Vec<OrnamentDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentStateSnapshot {
    pub schema_version: u32,
    pub total_host_notes: usize,
    pub total_expanded_events: usize,
    pub total_pre_beat_events: usize,
    pub total_on_beat_ticks: u64,
    pub events_by_role: BTreeMap<OrnamentEventRole, usize>,
    pub notes_by_ornament: BTreeMap<OrnamentKind, usize>,
    pub diagnostics_by_code: BTreeMap<DiagnosticCode, usize>,
    pub touched_midi_pitches: BTreeSet<u8>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchExpansionReport {
    pub results: Vec<OrnamentExpansionResult>,
    pub diagnostics: Vec<OrnamentDiagnostic>,
    pub snapshot: OrnamentStateSnapshot,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrnamentExpansionEngine {
    pub key: KeySignature,
    pub tempo: TempoContext,
}

impl OrnamentExpansionEngine {
    pub fn new(key: KeySignature, tempo: TempoContext) -> Result<Self, OrnamentError> {
        let _ = KeySignature::new(key.fifths, key.mode)?;
        tempo.validate()?;
        Ok(Self { key, tempo })
    }

    pub fn expand_note(
        &self,
        note: &HostNote,
        spec: &OrnamentSpec,
    ) -> Result<OrnamentExpansionResult, OrnamentError> {
        note.validate()?;
        match spec.kind {
            OrnamentKind::Trill => self.expand_trill(note, spec),
            OrnamentKind::UpperMordent => {
                self.expand_mordent(note, spec, AuxiliaryDirection::Upper)
            }
            OrnamentKind::LowerMordent => {
                self.expand_mordent(note, spec, AuxiliaryDirection::Lower)
            }
            OrnamentKind::Turn => self.expand_turn(note, spec, false),
            OrnamentKind::InvertedTurn => self.expand_turn(note, spec, true),
        }
    }

    pub fn expand_batch(
        &self,
        items: &[(HostNote, OrnamentSpec)],
    ) -> Result<BatchExpansionReport, OrnamentError> {
        let mut results = Vec::with_capacity(items.len());
        let mut all_diagnostics = Vec::new();
        for (note, spec) in items {
            let res = self.expand_note(note, spec)?;
            all_diagnostics.extend(res.diagnostics.iter().cloned());
            results.push(res);
        }
        let snapshot = Self::build_snapshot(&results);
        let summary_zh = format!(
            "已完成 {} 个宿主音符的装饰音展开，共生成 {} 个音符事件（含 {} 个拍前倚音事件），累计拍内时值 {} 刻，诊断条目 {} 条，确定性指纹 {:016x}。",
            snapshot.total_host_notes,
            snapshot.total_expanded_events,
            snapshot.total_pre_beat_events,
            snapshot.total_on_beat_ticks,
            all_diagnostics.len(),
            snapshot.fingerprint_fnv1a64
        );
        Ok(BatchExpansionReport {
            results,
            diagnostics: all_diagnostics,
            snapshot,
            summary_zh,
        })
    }

    pub fn build_snapshot(results: &[OrnamentExpansionResult]) -> OrnamentStateSnapshot {
        let mut total_expanded_events = 0usize;
        let mut total_pre_beat_events = 0usize;
        let mut total_on_beat_ticks = 0u64;
        let mut events_by_role: BTreeMap<OrnamentEventRole, usize> = BTreeMap::new();
        let mut notes_by_ornament: BTreeMap<OrnamentKind, usize> = BTreeMap::new();
        let mut diagnostics_by_code: BTreeMap<DiagnosticCode, usize> = BTreeMap::new();
        let mut touched_midi_pitches: BTreeSet<u8> = BTreeSet::new();

        let mut hash = FNV1A_64_OFFSET_BASIS;
        fnv1a_update(&mut hash, &SCHEMA_VERSION.to_le_bytes());
        fnv1a_update(&mut hash, &(results.len() as u64).to_le_bytes());

        for res in results {
            *notes_by_ornament.entry(res.ornament_kind).or_insert(0) += 1;
            total_on_beat_ticks = total_on_beat_ticks.saturating_add(res.on_beat_duration_ticks);

            fnv1a_update(&mut hash, &res.note_id.to_le_bytes());
            fnv1a_update(&mut hash, &[res.ornament_kind.tag_byte()]);
            fnv1a_update(&mut hash, &[res.style.tag_byte()]);
            fnv1a_update(&mut hash, &[u8::from(res.termination_applied)]);
            fnv1a_update(&mut hash, &res.pre_beat_ticks_used.to_le_bytes());
            fnv1a_update(&mut hash, &res.on_beat_duration_ticks.to_le_bytes());
            fnv1a_update(&mut hash, &(res.events.len() as u64).to_le_bytes());

            for ev in &res.events {
                total_expanded_events += 1;
                if ev.is_pre_beat {
                    total_pre_beat_events += 1;
                }
                *events_by_role.entry(ev.role).or_insert(0) += 1;
                touched_midi_pitches.insert(ev.pitch_midi);

                fnv1a_update(&mut hash, &(ev.sequence_index as u64).to_le_bytes());
                fnv1a_update(&mut hash, &ev.source_note_id.to_le_bytes());
                fnv1a_update(&mut hash, &ev.start_tick.to_le_bytes());
                fnv1a_update(&mut hash, &ev.duration_ticks.to_le_bytes());
                fnv1a_update(&mut hash, &[ev.pitch_midi]);
                fnv1a_update(&mut hash, &[ev.spelled_pitch.letter.tag_byte()]);
                fnv1a_update(&mut hash, &[ev.spelled_pitch.accidental.tag_byte()]);
                fnv1a_update(&mut hash, &ev.spelled_pitch.octave.to_le_bytes());
                fnv1a_update(&mut hash, &[ev.velocity]);
                fnv1a_update(&mut hash, &[ev.role.tag_byte()]);
                fnv1a_update(&mut hash, &[u8::from(ev.is_pre_beat)]);
            }

            for diag in &res.diagnostics {
                *diagnostics_by_code.entry(diag.code).or_insert(0) += 1;
                fnv1a_update(&mut hash, &diag.note_id.to_le_bytes());
                fnv1a_update(&mut hash, &[diag.code.tag_byte()]);
            }
        }

        OrnamentStateSnapshot {
            schema_version: SCHEMA_VERSION,
            total_host_notes: results.len(),
            total_expanded_events,
            total_pre_beat_events,
            total_on_beat_ticks,
            events_by_role,
            notes_by_ornament,
            diagnostics_by_code,
            touched_midi_pitches,
            fingerprint_fnv1a64: hash,
        }
    }

    pub fn verify_snapshot(
        results: &[OrnamentExpansionResult],
        snapshot: &OrnamentStateSnapshot,
    ) -> Result<(), OrnamentError> {
        let recomputed = Self::build_snapshot(results);
        if &recomputed != snapshot {
            return Err(OrnamentError::new(
                ErrorCategory::SnapshotMismatch,
                "E_SNAPSHOT_MISMATCH",
                format!(
                    "状态快照校验失败：重算指纹为 {:016x}，传入指纹为 {:016x}",
                    recomputed.fingerprint_fnv1a64, snapshot.fingerprint_fnv1a64
                ),
            ));
        }
        Ok(())
    }

    fn record_auxiliary_diagnostics(
        note_id: u64,
        aux: &DerivedAuxiliary,
        diagnostics: &mut Vec<OrnamentDiagnostic>,
    ) {
        if aux.overridden {
            diagnostics.push(OrnamentDiagnostic {
                note_id,
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::AccidentalOverrideApplied,
                message_zh: format!(
                    "已对{}应用临时升降号覆写，推导音高为 {}（音程：{}）",
                    aux.direction.label_zh(),
                    aux.auxiliary.label_zh(),
                    aux.interval.label_zh()
                ),
            });
        }
        if aux.signed_semitones == 0 {
            diagnostics.push(OrnamentDiagnostic {
                note_id,
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::EnharmonicUnisonAuxiliary,
                message_zh: format!(
                    "{} {} 与主音 {} 形成等音同度（0 半音），颤动辨识度可能受限",
                    aux.direction.label_zh(),
                    aux.auxiliary.label_zh(),
                    aux.principal.label_zh()
                ),
            });
        } else if matches!(aux.interval, IntervalQuality::AugmentedSecond) {
            diagnostics.push(OrnamentDiagnostic {
                note_id,
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::AugmentedSecondAuxiliary,
                message_zh: format!(
                    "{} {} 与主音 {} 构成增二度（3 半音），符合当前调式导音或临时变音特征",
                    aux.direction.label_zh(),
                    aux.auxiliary.label_zh(),
                    aux.principal.label_zh()
                ),
            });
        }
    }

    fn expand_trill(
        &self,
        note: &HostNote,
        spec: &OrnamentSpec,
    ) -> Result<OrnamentExpansionResult, OrnamentError> {
        let mut diagnostics = Vec::new();
        let principal_midi = note.pitch.to_midi()?;
        let upper = derive_auxiliary_pitch(
            note.pitch,
            self.key,
            AuxiliaryDirection::Upper,
            spec.accidental_override.upper,
        )?;
        Self::record_auxiliary_diagnostics(note.note_id, &upper, &mut diagnostics);

        let want_termination = match spec.termination {
            TerminationKind::None => TerminationKind::None,
            TerminationKind::Nachschlag => TerminationKind::Nachschlag,
            TerminationKind::AnticipatedResolution => TerminationKind::AnticipatedResolution,
            TerminationKind::Auto => match note.next_pitch {
                Some(next_p) => {
                    let next_midi = next_p.to_midi()?;
                    if next_midi > principal_midi {
                        TerminationKind::Nachschlag
                    } else {
                        TerminationKind::AnticipatedResolution
                    }
                }
                None => TerminationKind::Nachschlag,
            },
        };

        let lower = if matches!(want_termination, TerminationKind::Nachschlag) {
            let derived = derive_auxiliary_pitch(
                note.pitch,
                self.key,
                AuxiliaryDirection::Lower,
                spec.accidental_override.lower,
            )?;
            Self::record_auxiliary_diagnostics(note.note_id, &derived, &mut diagnostics);
            Some(derived)
        } else {
            None
        };

        let min_ticks = self.tempo.min_audible_ticks();
        let (step_ticks, effective_hz, clamped_to_min) = self.tempo.adaptive_trill_step_ticks();
        if clamped_to_min {
            diagnostics.push(OrnamentDiagnostic {
                note_id: note.note_id,
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::TempoClampedToMinAudible,
                message_zh: format!(
                    "当前速度 {} BPM 下理想颤音步长低于最小可听时值 {} 毫秒，已钳制至 {} 刻",
                    self.tempo.bpm, self.tempo.min_audible_ms, step_ticks
                ),
            });
        }

        let max_steps = (note.duration_ticks / min_ticks) as usize;
        if max_steps < 2 {
            diagnostics.push(OrnamentDiagnostic {
                note_id: note.note_id,
                severity: DiagnosticSeverity::Degraded,
                code: DiagnosticCode::DurationTooShortForFullOrnament,
                message_zh: format!(
                    "宿主音符 {} 时值仅 {} 刻，不足以容纳至少 2 个可听颤音步长（最小步长 {} 刻），已降级为主音直出",
                    note.note_id, note.duration_ticks, min_ticks
                ),
            });
            let ev = ExpandedNoteEvent {
                sequence_index: 0,
                source_note_id: note.note_id,
                start_tick: note.start_tick,
                duration_ticks: note.duration_ticks,
                pitch_midi: principal_midi,
                spelled_pitch: note.pitch,
                velocity: note.velocity,
                role: OrnamentEventRole::Principal,
                is_pre_beat: false,
            };
            return Ok(OrnamentExpansionResult {
                note_id: note.note_id,
                ornament_kind: OrnamentKind::Trill,
                style: spec.style,
                upper_auxiliary: Some(upper),
                lower_auxiliary: lower,
                effective_oscillation_hz: effective_hz,
                termination_applied: false,
                pre_beat_ticks_used: 0,
                on_beat_duration_ticks: note.duration_ticks,
                events: vec![ev],
                diagnostics,
            });
        }

        let raw_steps = ((note.duration_ticks / step_ticks) as usize).clamp(2, max_steps);
        let start_on_upper = match spec.trill_start_policy {
            TrillStartPolicy::ForceUpperAuxiliary => true,
            TrillStartPolicy::ForcePrincipal => false,
            TrillStartPolicy::StyleDefault => matches!(spec.style, PerformanceStyle::Baroque),
        };

        let mut pre_beat_events = Vec::new();
        let mut pre_beat_ticks_used = 0u64;
        if matches!(spec.style, PerformanceStyle::Romantic) && spec.allow_pre_beat {
            let max_pre = self.tempo.max_pre_beat_ticks();
            if note.start_tick == 0 {
                diagnostics.push(OrnamentDiagnostic {
                    note_id: note.note_id,
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::PreBeatClampedAtTimelineOrigin,
                    message_zh: String::from(
                        "宿主音符位于时间轴起点 0 刻，无法生成拍前倚音，已改为拍上主音起奏",
                    ),
                });
            } else if max_pre >= min_ticks {
                let grace_dur = step_ticks.min(max_pre).min(note.start_tick);
                if grace_dur >= min_ticks {
                    pre_beat_ticks_used = grace_dur;
                    pre_beat_events.push((
                        note.start_tick - grace_dur,
                        grace_dur,
                        upper.auxiliary_midi,
                        upper.auxiliary,
                        adjust_velocity(note.velocity, -6),
                        OrnamentEventRole::PreBeatGrace,
                    ));
                    diagnostics.push(OrnamentDiagnostic {
                        note_id: note.note_id,
                        severity: DiagnosticSeverity::Info,
                        code: DiagnosticCode::RomanticPreBeatApplied,
                        message_zh: format!(
                            "已按浪漫派风格在主拍前生成 {} 刻上方倚音引导",
                            grace_dur
                        ),
                    });
                }
            }
        } else if matches!(spec.style, PerformanceStyle::Baroque) {
            diagnostics.push(OrnamentDiagnostic {
                note_id: note.note_id,
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::BaroqueOnBeatStartApplied,
                message_zh: String::from("已按巴洛克风格从主拍上方辅助音起奏颤音"),
            });
        } else {
            diagnostics.push(OrnamentDiagnostic {
                note_id: note.note_id,
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::RomanticMainNoteStartApplied,
                message_zh: String::from("已按浪漫派主音起奏方式展开颤音"),
            });
        }

        let mut termination_applied = false;
        let mut pattern: Vec<(u8, SpelledPitch, OrnamentEventRole)> = Vec::with_capacity(raw_steps);

        let (osc_steps, tail_kind) = match want_termination {
            TerminationKind::Nachschlag => {
                if raw_steps >= 4 {
                    termination_applied = true;
                    (raw_steps - 2, TerminationKind::Nachschlag)
                } else {
                    diagnostics.push(OrnamentDiagnostic {
                        note_id: note.note_id,
                        severity: DiagnosticSeverity::Warning,
                        code: DiagnosticCode::TerminationOmittedDueToShortDuration,
                        message_zh: format!(
                            "可用颤音步数为 {}，少于带下邻音尾音收束所需的 4 步，已省略尾音收束",
                            raw_steps
                        ),
                    });
                    (raw_steps, TerminationKind::None)
                }
            }
            TerminationKind::AnticipatedResolution => {
                if raw_steps >= 3 {
                    termination_applied = true;
                    (raw_steps - 1, TerminationKind::AnticipatedResolution)
                } else {
                    diagnostics.push(OrnamentDiagnostic {
                        note_id: note.note_id,
                        severity: DiagnosticSeverity::Warning,
                        code: DiagnosticCode::TerminationOmittedDueToShortDuration,
                        message_zh: format!(
                            "可用颤音步数为 {}，少于提前主音收束所需的 3 步，已省略尾音收束",
                            raw_steps
                        ),
                    });
                    (raw_steps, TerminationKind::None)
                }
            }
            TerminationKind::None | TerminationKind::Auto => (raw_steps, TerminationKind::None),
        };

        for idx in 0..osc_steps {
            let is_upper = if start_on_upper {
                idx % 2 == 0
            } else {
                idx % 2 == 1
            };
            if is_upper {
                pattern.push((
                    upper.auxiliary_midi,
                    upper.auxiliary,
                    OrnamentEventRole::UpperAuxiliary,
                ));
            } else {
                pattern.push((principal_midi, note.pitch, OrnamentEventRole::Principal));
            }
        }

        match tail_kind {
            TerminationKind::Nachschlag => {
                if let Some(low) = lower {
                    pattern.push((
                        low.auxiliary_midi,
                        low.auxiliary,
                        OrnamentEventRole::TerminationLower,
                    ));
                    pattern.push((
                        principal_midi,
                        note.pitch,
                        OrnamentEventRole::TerminationMain,
                    ));
                }
            }
            TerminationKind::AnticipatedResolution => {
                pattern.push((
                    principal_midi,
                    note.pitch,
                    OrnamentEventRole::TerminationMain,
                ));
            }
            TerminationKind::None | TerminationKind::Auto => {}
        }

        let durations = partition_ticks_last_heavy(note.duration_ticks, pattern.len());
        let mut events = Vec::with_capacity(pre_beat_events.len() + pattern.len());
        for (start, dur, midi, spelled, vel, role) in pre_beat_events {
            events.push(ExpandedNoteEvent {
                sequence_index: events.len(),
                source_note_id: note.note_id,
                start_tick: start,
                duration_ticks: dur,
                pitch_midi: midi,
                spelled_pitch: spelled,
                velocity: vel,
                role,
                is_pre_beat: true,
            });
        }

        let mut cursor = note.start_tick;
        for (idx, ((midi, spelled, role), dur)) in pattern.into_iter().zip(durations).enumerate() {
            let vel = if idx == 0 {
                adjust_velocity(note.velocity, spec.velocity_accent_delta)
            } else {
                note.velocity
            };
            events.push(ExpandedNoteEvent {
                sequence_index: events.len(),
                source_note_id: note.note_id,
                start_tick: cursor,
                duration_ticks: dur,
                pitch_midi: midi,
                spelled_pitch: spelled,
                velocity: vel,
                role,
                is_pre_beat: false,
            });
            cursor += dur;
        }

        Ok(OrnamentExpansionResult {
            note_id: note.note_id,
            ornament_kind: OrnamentKind::Trill,
            style: spec.style,
            upper_auxiliary: Some(upper),
            lower_auxiliary: lower,
            effective_oscillation_hz: effective_hz,
            termination_applied,
            pre_beat_ticks_used,
            on_beat_duration_ticks: note.duration_ticks,
            events,
            diagnostics,
        })
    }

    fn expand_mordent(
        &self,
        note: &HostNote,
        spec: &OrnamentSpec,
        direction: AuxiliaryDirection,
    ) -> Result<OrnamentExpansionResult, OrnamentError> {
        let mut diagnostics = Vec::new();
        let principal_midi = note.pitch.to_midi()?;
        let override_acc = match direction {
            AuxiliaryDirection::Upper => spec.accidental_override.upper,
            AuxiliaryDirection::Lower => spec.accidental_override.lower,
        };
        let aux = derive_auxiliary_pitch(note.pitch, self.key, direction, override_acc)?;
        Self::record_auxiliary_diagnostics(note.note_id, &aux, &mut diagnostics);

        let aux_role = match direction {
            AuxiliaryDirection::Upper => OrnamentEventRole::UpperAuxiliary,
            AuxiliaryDirection::Lower => OrnamentEventRole::LowerAuxiliary,
        };
        let (upper_aux, lower_aux) = match direction {
            AuxiliaryDirection::Upper => (Some(aux), None),
            AuxiliaryDirection::Lower => (None, Some(aux)),
        };

        let min_ticks = self.tempo.min_audible_ticks();
        let (step_ticks, effective_hz, _) = self.tempo.adaptive_trill_step_ticks();

        if matches!(spec.style, PerformanceStyle::Romantic) && spec.allow_pre_beat {
            let max_pre = self.tempo.max_pre_beat_ticks();
            if note.start_tick == 0 {
                diagnostics.push(OrnamentDiagnostic {
                    note_id: note.note_id,
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::PreBeatClampedAtTimelineOrigin,
                    message_zh: String::from(
                        "波音宿主音符位于时间轴起点 0 刻，无法执行浪漫派提前起，已回退至拍上展开",
                    ),
                });
            } else {
                let avail_pre = max_pre.min(note.start_tick);
                if avail_pre >= min_ticks * 2 {
                    let quick = (avail_pre / 2).min(step_ticks).max(min_ticks);
                    let total_pre = quick * 2;
                    let pre_start = note.start_tick - total_pre;
                    diagnostics.push(OrnamentDiagnostic {
                        note_id: note.note_id,
                        severity: DiagnosticSeverity::Info,
                        code: DiagnosticCode::RomanticPreBeatApplied,
                        message_zh: format!(
                            "已按浪漫派提前起风格在主拍前展开 {} 刻两音波音前导",
                            total_pre
                        ),
                    });
                    let events = vec![
                        ExpandedNoteEvent {
                            sequence_index: 0,
                            source_note_id: note.note_id,
                            start_tick: pre_start,
                            duration_ticks: quick,
                            pitch_midi: principal_midi,
                            spelled_pitch: note.pitch,
                            velocity: adjust_velocity(note.velocity, -4),
                            role: OrnamentEventRole::PreBeatGrace,
                            is_pre_beat: true,
                        },
                        ExpandedNoteEvent {
                            sequence_index: 1,
                            source_note_id: note.note_id,
                            start_tick: pre_start + quick,
                            duration_ticks: quick,
                            pitch_midi: aux.auxiliary_midi,
                            spelled_pitch: aux.auxiliary,
                            velocity: adjust_velocity(note.velocity, -4),
                            role: OrnamentEventRole::PreBeatGrace,
                            is_pre_beat: true,
                        },
                        ExpandedNoteEvent {
                            sequence_index: 2,
                            source_note_id: note.note_id,
                            start_tick: note.start_tick,
                            duration_ticks: note.duration_ticks,
                            pitch_midi: principal_midi,
                            spelled_pitch: note.pitch,
                            velocity: adjust_velocity(note.velocity, spec.velocity_accent_delta),
                            role: OrnamentEventRole::Principal,
                            is_pre_beat: false,
                        },
                    ];
                    return Ok(OrnamentExpansionResult {
                        note_id: note.note_id,
                        ornament_kind: spec.kind,
                        style: spec.style,
                        upper_auxiliary: upper_aux,
                        lower_auxiliary: lower_aux,
                        effective_oscillation_hz: effective_hz,
                        termination_applied: false,
                        pre_beat_ticks_used: total_pre,
                        on_beat_duration_ticks: note.duration_ticks,
                        events,
                        diagnostics,
                    });
                }
            }
        } else if matches!(spec.style, PerformanceStyle::Baroque) {
            diagnostics.push(OrnamentDiagnostic {
                note_id: note.note_id,
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::BaroqueOnBeatStartApplied,
                message_zh: format!("已按巴洛克拍上起风格展开{}", spec.kind.label_zh()),
            });
        }

        if note.duration_ticks < min_ticks * 3 {
            diagnostics.push(OrnamentDiagnostic {
                note_id: note.note_id,
                severity: DiagnosticSeverity::Degraded,
                code: DiagnosticCode::DurationTooShortForFullOrnament,
                message_zh: format!(
                    "宿主音符 {} 时值仅 {} 刻，不足以容纳 3 个最小可听波音音符（需至少 {} 刻），已降级为主音直出",
                    note.note_id,
                    note.duration_ticks,
                    min_ticks * 3
                ),
            });
            let ev = ExpandedNoteEvent {
                sequence_index: 0,
                source_note_id: note.note_id,
                start_tick: note.start_tick,
                duration_ticks: note.duration_ticks,
                pitch_midi: principal_midi,
                spelled_pitch: note.pitch,
                velocity: note.velocity,
                role: OrnamentEventRole::Principal,
                is_pre_beat: false,
            };
            return Ok(OrnamentExpansionResult {
                note_id: note.note_id,
                ornament_kind: spec.kind,
                style: spec.style,
                upper_auxiliary: upper_aux,
                lower_auxiliary: lower_aux,
                effective_oscillation_hz: effective_hz,
                termination_applied: false,
                pre_beat_ticks_used: 0,
                on_beat_duration_ticks: note.duration_ticks,
                events: vec![ev],
                diagnostics,
            });
        }

        let max_quick_budget = (note
            .duration_ticks
            .saturating_mul(self.tempo.mordent_max_ratio_bps as u64))
            / 10_000;
        let ideal_quick = (max_quick_budget / 2).min(step_ticks).max(min_ticks);
        let max_allowed_quick = (note.duration_ticks - min_ticks) / 2;
        let quick = ideal_quick.min(max_allowed_quick).max(min_ticks);
        let sustain = note.duration_ticks - quick * 2;

        let events = vec![
            ExpandedNoteEvent {
                sequence_index: 0,
                source_note_id: note.note_id,
                start_tick: note.start_tick,
                duration_ticks: quick,
                pitch_midi: principal_midi,
                spelled_pitch: note.pitch,
                velocity: adjust_velocity(note.velocity, spec.velocity_accent_delta),
                role: OrnamentEventRole::Principal,
                is_pre_beat: false,
            },
            ExpandedNoteEvent {
                sequence_index: 1,
                source_note_id: note.note_id,
                start_tick: note.start_tick + quick,
                duration_ticks: quick,
                pitch_midi: aux.auxiliary_midi,
                spelled_pitch: aux.auxiliary,
                velocity: note.velocity,
                role: aux_role,
                is_pre_beat: false,
            },
            ExpandedNoteEvent {
                sequence_index: 2,
                source_note_id: note.note_id,
                start_tick: note.start_tick + quick * 2,
                duration_ticks: sustain,
                pitch_midi: principal_midi,
                spelled_pitch: note.pitch,
                velocity: note.velocity,
                role: OrnamentEventRole::Principal,
                is_pre_beat: false,
            },
        ];

        Ok(OrnamentExpansionResult {
            note_id: note.note_id,
            ornament_kind: spec.kind,
            style: spec.style,
            upper_auxiliary: upper_aux,
            lower_auxiliary: lower_aux,
            effective_oscillation_hz: effective_hz,
            termination_applied: false,
            pre_beat_ticks_used: 0,
            on_beat_duration_ticks: note.duration_ticks,
            events,
            diagnostics,
        })
    }

    fn expand_turn(
        &self,
        note: &HostNote,
        spec: &OrnamentSpec,
        inverted: bool,
    ) -> Result<OrnamentExpansionResult, OrnamentError> {
        let mut diagnostics = Vec::new();
        let principal_midi = note.pitch.to_midi()?;
        let upper = derive_auxiliary_pitch(
            note.pitch,
            self.key,
            AuxiliaryDirection::Upper,
            spec.accidental_override.upper,
        )?;
        let lower = derive_auxiliary_pitch(
            note.pitch,
            self.key,
            AuxiliaryDirection::Lower,
            spec.accidental_override.lower,
        )?;
        Self::record_auxiliary_diagnostics(note.note_id, &upper, &mut diagnostics);
        Self::record_auxiliary_diagnostics(note.note_id, &lower, &mut diagnostics);

        let min_ticks = self.tempo.min_audible_ticks();
        let (step_ticks, effective_hz, _) = self.tempo.adaptive_trill_step_ticks();

        let figure = if inverted {
            [
                (
                    lower.auxiliary_midi,
                    lower.auxiliary,
                    OrnamentEventRole::LowerAuxiliary,
                ),
                (principal_midi, note.pitch, OrnamentEventRole::Principal),
                (
                    upper.auxiliary_midi,
                    upper.auxiliary,
                    OrnamentEventRole::UpperAuxiliary,
                ),
                (principal_midi, note.pitch, OrnamentEventRole::Principal),
            ]
        } else {
            [
                (
                    upper.auxiliary_midi,
                    upper.auxiliary,
                    OrnamentEventRole::UpperAuxiliary,
                ),
                (principal_midi, note.pitch, OrnamentEventRole::Principal),
                (
                    lower.auxiliary_midi,
                    lower.auxiliary,
                    OrnamentEventRole::LowerAuxiliary,
                ),
                (principal_midi, note.pitch, OrnamentEventRole::Principal),
            ]
        };

        if matches!(spec.style, PerformanceStyle::Romantic)
            && spec.allow_pre_beat
            && !spec.turn_delayed
        {
            let max_pre = self.tempo.max_pre_beat_ticks();
            if note.start_tick == 0 {
                diagnostics.push(OrnamentDiagnostic {
                    note_id: note.note_id,
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::PreBeatClampedAtTimelineOrigin,
                    message_zh: String::from(
                        "回音宿主音符位于时间轴起点 0 刻，无法执行浪漫派提前起，已回退至拍上展开",
                    ),
                });
            } else {
                let avail_pre = max_pre.min(note.start_tick);
                if avail_pre >= min_ticks * 3 {
                    let quick = (avail_pre / 3).min(step_ticks).max(min_ticks);
                    let total_pre = quick * 3;
                    let pre_start = note.start_tick - total_pre;
                    diagnostics.push(OrnamentDiagnostic {
                        note_id: note.note_id,
                        severity: DiagnosticSeverity::Info,
                        code: DiagnosticCode::RomanticPreBeatApplied,
                        message_zh: format!(
                            "已按浪漫派提前起风格在主拍前展开 {} 刻三音回音前导",
                            total_pre
                        ),
                    });
                    let mut events = Vec::with_capacity(4);
                    for (idx, (midi, spelled, _)) in figure[..3].iter().enumerate() {
                        events.push(ExpandedNoteEvent {
                            sequence_index: idx,
                            source_note_id: note.note_id,
                            start_tick: pre_start + quick * (idx as u64),
                            duration_ticks: quick,
                            pitch_midi: *midi,
                            spelled_pitch: *spelled,
                            velocity: adjust_velocity(note.velocity, -4),
                            role: OrnamentEventRole::PreBeatGrace,
                            is_pre_beat: true,
                        });
                    }
                    events.push(ExpandedNoteEvent {
                        sequence_index: 3,
                        source_note_id: note.note_id,
                        start_tick: note.start_tick,
                        duration_ticks: note.duration_ticks,
                        pitch_midi: principal_midi,
                        spelled_pitch: note.pitch,
                        velocity: adjust_velocity(note.velocity, spec.velocity_accent_delta),
                        role: OrnamentEventRole::Principal,
                        is_pre_beat: false,
                    });
                    return Ok(OrnamentExpansionResult {
                        note_id: note.note_id,
                        ornament_kind: spec.kind,
                        style: spec.style,
                        upper_auxiliary: Some(upper),
                        lower_auxiliary: Some(lower),
                        effective_oscillation_hz: effective_hz,
                        termination_applied: false,
                        pre_beat_ticks_used: total_pre,
                        on_beat_duration_ticks: note.duration_ticks,
                        events,
                        diagnostics,
                    });
                }
            }
        } else if matches!(spec.style, PerformanceStyle::Baroque) {
            diagnostics.push(OrnamentDiagnostic {
                note_id: note.note_id,
                severity: DiagnosticSeverity::Info,
                code: DiagnosticCode::BaroqueOnBeatStartApplied,
                message_zh: format!("已按巴洛克拍上起风格展开{}", spec.kind.label_zh()),
            });
        }

        if note.duration_ticks < min_ticks * 4 {
            diagnostics.push(OrnamentDiagnostic {
                note_id: note.note_id,
                severity: DiagnosticSeverity::Degraded,
                code: DiagnosticCode::DurationTooShortForFullOrnament,
                message_zh: format!(
                    "宿主音符 {} 时值仅 {} 刻，不足以容纳 4 音回音序列（需至少 {} 刻），已降级为主音直出",
                    note.note_id,
                    note.duration_ticks,
                    min_ticks * 4
                ),
            });
            let ev = ExpandedNoteEvent {
                sequence_index: 0,
                source_note_id: note.note_id,
                start_tick: note.start_tick,
                duration_ticks: note.duration_ticks,
                pitch_midi: principal_midi,
                spelled_pitch: note.pitch,
                velocity: note.velocity,
                role: OrnamentEventRole::Principal,
                is_pre_beat: false,
            };
            return Ok(OrnamentExpansionResult {
                note_id: note.note_id,
                ornament_kind: spec.kind,
                style: spec.style,
                upper_auxiliary: Some(upper),
                lower_auxiliary: Some(lower),
                effective_oscillation_hz: effective_hz,
                termination_applied: false,
                pre_beat_ticks_used: 0,
                on_beat_duration_ticks: note.duration_ticks,
                events: vec![ev],
                diagnostics,
            });
        }

        let mut events = Vec::with_capacity(5);
        let mut cursor = note.start_tick;
        let figure_budget = if spec.turn_delayed {
            let desired_delay = (note
                .duration_ticks
                .saturating_mul(self.tempo.turn_delay_ratio_bps as u64))
                / 10_000;
            let max_delay = note.duration_ticks.saturating_sub(min_ticks * 4);
            let delay = desired_delay.min(max_delay);
            if delay >= min_ticks {
                events.push(ExpandedNoteEvent {
                    sequence_index: 0,
                    source_note_id: note.note_id,
                    start_tick: cursor,
                    duration_ticks: delay,
                    pitch_midi: principal_midi,
                    spelled_pitch: note.pitch,
                    velocity: adjust_velocity(note.velocity, spec.velocity_accent_delta),
                    role: OrnamentEventRole::Principal,
                    is_pre_beat: false,
                });
                cursor += delay;
                note.duration_ticks - delay
            } else {
                note.duration_ticks
            }
        } else {
            note.duration_ticks
        };

        let durations = partition_ticks_last_heavy(figure_budget, 4);
        for (idx, ((midi, spelled, role), dur)) in figure.into_iter().zip(durations).enumerate() {
            let vel = if events.is_empty() && idx == 0 {
                adjust_velocity(note.velocity, spec.velocity_accent_delta)
            } else {
                note.velocity
            };
            events.push(ExpandedNoteEvent {
                sequence_index: events.len(),
                source_note_id: note.note_id,
                start_tick: cursor,
                duration_ticks: dur,
                pitch_midi: midi,
                spelled_pitch: spelled,
                velocity: vel,
                role,
                is_pre_beat: false,
            });
            cursor += dur;
        }

        Ok(OrnamentExpansionResult {
            note_id: note.note_id,
            ornament_kind: spec.kind,
            style: spec.style,
            upper_auxiliary: Some(upper),
            lower_auxiliary: Some(lower),
            effective_oscillation_hz: effective_hz,
            termination_applied: false,
            pre_beat_ticks_used: 0,
            on_beat_duration_ticks: note.duration_ticks,
            events,
            diagnostics,
        })
    }
}

fn partition_ticks_last_heavy(total: u64, count: usize) -> Vec<u64> {
    if count == 0 {
        return Vec::new();
    }
    let count_u64 = count as u64;
    let base = total / count_u64;
    let rem = total % count_u64;
    let mut out = vec![base; count];
    if let Some(last) = out.last_mut() {
        *last += rem;
    }
    out
}

fn adjust_velocity(base: u8, delta: i8) -> u8 {
    let val = (base as i16 + delta as i16).clamp(1, 127);
    val as u8
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

#[cfg(test)]
mod tests;
