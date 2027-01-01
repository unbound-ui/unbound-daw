use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OttavaClefError {
    EmptySpanRange,
    InvalidMeasureNumber {
        measure: u32,
    },
    InvalidTickPosition {
        tick: u32,
        ticks_per_measure: u32,
    },
    InvalidTicksPerMeasure,
    SpanTooLong {
        measures: u32,
        max_measures: u32,
    },
    OverlappingOttava {
        voice_id: u32,
        first_id: u32,
        second_id: u32,
    },
    DuplicateOttavaId {
        id: u32,
    },
    InvalidClefChangePosition,
    MidiPitchOutOfRange {
        midi: i32,
    },
    InvalidDiatonicLetter {
        letter: u8,
    },
    InvalidAccidental {
        accidental: i8,
    },
    InvalidTransposition {
        semitones: i32,
        diatonic_steps: i32,
    },
}

impl fmt::Display for OttavaClefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySpanRange => write!(f, "八度记号跨度为空或起止位置倒置"),
            Self::InvalidMeasureNumber { measure } => {
                write!(f, "小节编号无效：{measure}，必须从 1 开始")
            }
            Self::InvalidTickPosition {
                tick,
                ticks_per_measure,
            } => write!(
                f,
                "小节内拍点位置 {tick} 超出小节总长度 {ticks_per_measure}"
            ),
            Self::InvalidTicksPerMeasure => write!(f, "每小节拍点数必须大于 0"),
            Self::SpanTooLong {
                measures,
                max_measures,
            } => write!(
                f,
                "八度记号虚线括号跨越 {measures} 小节，超过允许上限 {max_measures}"
            ),
            Self::OverlappingOttava {
                voice_id,
                first_id,
                second_id,
            } => write!(
                f,
                "声部 {voice_id} 的八度记号 {first_id} 与 {second_id} 存在范围重叠"
            ),
            Self::DuplicateOttavaId { id } => write!(f, "八度记号编号 {id} 重复"),
            Self::InvalidClefChangePosition => write!(f, "谱号切换位置无效或已存在同位置谱号"),
            Self::MidiPitchOutOfRange { midi } => {
                write!(f, "音高 {midi} 超出有效 MIDI 范围 0..=127")
            }
            Self::InvalidDiatonicLetter { letter } => {
                write!(f, "自然音级索引 {letter} 无效，仅支持 0..=6")
            }
            Self::InvalidAccidental { accidental } => {
                write!(f, "变音记号偏移 {accidental} 无效，仅支持 -2..=2")
            }
            Self::InvalidTransposition {
                semitones,
                diatonic_steps,
            } => write!(
                f,
                "移调乐器参数无效：半音偏移 {semitones}，自然音级偏移 {diatonic_steps}"
            ),
        }
    }
}

impl Error for OttavaClefError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScorePosition {
    pub measure: u32,
    pub tick: u32,
}

impl ScorePosition {
    pub fn new(measure: u32, tick: u32) -> Self {
        Self { measure, tick }
    }

    pub fn validate(self, ticks_per_measure: u32) -> Result<(), OttavaClefError> {
        if ticks_per_measure == 0 {
            return Err(OttavaClefError::InvalidTicksPerMeasure);
        }
        if self.measure == 0 {
            return Err(OttavaClefError::InvalidMeasureNumber {
                measure: self.measure,
            });
        }
        if self.tick >= ticks_per_measure {
            return Err(OttavaClefError::InvalidTickPosition {
                tick: self.tick,
                ticks_per_measure,
            });
        }
        Ok(())
    }

    pub fn to_absolute_tick(self, ticks_per_measure: u32) -> Result<u64, OttavaClefError> {
        self.validate(ticks_per_measure)?;
        let measure_offset = u64::from(self.measure - 1);
        Ok(measure_offset * u64::from(ticks_per_measure) + u64::from(self.tick))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OttavaAlta8va,
    OttavaBassa8vb,
    QuindicesimaAlta15ma,
    QuindicesimaBassa15mb,
}

impl OttavaKind {
    pub fn semitone_offset(self) -> i32 {
        match self {
            Self::OttavaAlta8va => 12,
            Self::OttavaBassa8vb => -12,
            Self::QuindicesimaAlta15ma => 24,
            Self::QuindicesimaBassa15mb => -24,
        }
    }

    pub fn diatonic_offset(self) -> i32 {
        match self {
            Self::OttavaAlta8va => 7,
            Self::OttavaBassa8vb => -7,
            Self::QuindicesimaAlta15ma => 14,
            Self::QuindicesimaBassa15mb => -14,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::OttavaAlta8va => "8va",
            Self::OttavaBassa8vb => "8vb",
            Self::QuindicesimaAlta15ma => "15ma",
            Self::QuindicesimaBassa15mb => "15mb",
        }
    }

    pub fn is_above_staff(self) -> bool {
        matches!(self, Self::OttavaAlta8va | Self::QuindicesimaAlta15ma)
    }

    pub fn apply_to_written_midi(self, written_midi: i32) -> Result<u8, OttavaClefError> {
        clamp_midi(written_midi + self.semitone_offset())
    }

    pub fn remove_from_sounding_midi(self, sounding_midi: i32) -> Result<u8, OttavaClefError> {
        clamp_midi(sounding_midi - self.semitone_offset())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OttavaValidationConfig {
    pub ticks_per_measure: u32,
    pub max_span_measures: u32,
}

impl Default for OttavaValidationConfig {
    fn default() -> Self {
        Self {
            ticks_per_measure: 1920,
            max_span_measures: 32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaBracketSegment {
    pub ottava_id: u32,
    pub measure: u32,
    pub start_tick: u32,
    pub end_tick: u32,
    pub kind: OttavaKind,
    pub is_first_segment: bool,
    pub is_last_segment: bool,
    pub draw_label: bool,
    pub draw_end_hook: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaSpan {
    pub id: u32,
    pub voice_id: u32,
    pub kind: OttavaKind,
    pub start: ScorePosition,
    pub end: ScorePosition,
    pub has_end_hook: bool,
}

impl OttavaSpan {
    pub fn is_cross_measure(&self) -> bool {
        if self.end.measure > self.start.measure {
            !(self.end.measure == self.start.measure + 1 && self.end.tick == 0)
        } else {
            false
        }
    }

    pub fn spanned_measure_count(&self) -> u32 {
        if self.end <= self.start {
            return 0;
        }
        let effective_end_measure = if self.end.tick == 0 && self.end.measure > self.start.measure {
            self.end.measure - 1
        } else {
            self.end.measure
        };
        effective_end_measure - self.start.measure + 1
    }

    pub fn contains(&self, pos: ScorePosition) -> bool {
        pos >= self.start && pos < self.end
    }

    pub fn validate(&self, config: OttavaValidationConfig) -> Result<(), OttavaClefError> {
        self.start.validate(config.ticks_per_measure)?;
        self.end.validate(config.ticks_per_measure)?;
        if self.end <= self.start {
            return Err(OttavaClefError::EmptySpanRange);
        }
        let measures = self.spanned_measure_count();
        if measures > config.max_span_measures {
            return Err(OttavaClefError::SpanTooLong {
                measures,
                max_measures: config.max_span_measures,
            });
        }
        Ok(())
    }

    pub fn dashed_bracket_segments(
        &self,
        config: OttavaValidationConfig,
    ) -> Result<Vec<OttavaBracketSegment>, OttavaClefError> {
        self.validate(config)?;
        let last_measure = if self.end.tick == 0 && self.end.measure > self.start.measure {
            self.end.measure - 1
        } else {
            self.end.measure
        };
        let mut segments = Vec::new();
        for measure in self.start.measure..=last_measure {
            let start_tick = if measure == self.start.measure {
                self.start.tick
            } else {
                0
            };
            let end_tick = if measure == last_measure && self.end.tick > 0 {
                self.end.tick
            } else {
                config.ticks_per_measure
            };
            let is_first_segment = measure == self.start.measure;
            let is_last_segment = measure == last_measure;
            segments.push(OttavaBracketSegment {
                ottava_id: self.id,
                measure,
                start_tick,
                end_tick,
                kind: self.kind,
                is_first_segment,
                is_last_segment,
                draw_label: is_first_segment,
                draw_end_hook: is_last_segment && self.has_end_hook,
            });
        }
        Ok(segments)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaLedger {
    config: OttavaValidationConfig,
    ids: BTreeSet<u32>,
    by_voice: BTreeMap<u32, Vec<OttavaSpan>>,
}

impl OttavaLedger {
    pub fn new(config: OttavaValidationConfig) -> Self {
        Self {
            config,
            ids: BTreeSet::new(),
            by_voice: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, span: OttavaSpan) -> Result<(), OttavaClefError> {
        span.validate(self.config)?;
        if self.ids.contains(&span.id) {
            return Err(OttavaClefError::DuplicateOttavaId { id: span.id });
        }
        let voice_spans = self.by_voice.entry(span.voice_id).or_default();
        for existing in voice_spans.iter() {
            if span.start < existing.end && existing.start < span.end {
                return Err(OttavaClefError::OverlappingOttava {
                    voice_id: span.voice_id,
                    first_id: existing.id,
                    second_id: span.id,
                });
            }
        }
        self.ids.insert(span.id);
        voice_spans.push(span);
        voice_spans.sort_by_key(|item| (item.start, item.end, item.id));
        Ok(())
    }

    pub fn active_at(&self, voice_id: u32, pos: ScorePosition) -> Option<&OttavaSpan> {
        let spans = self.by_voice.get(&voice_id)?;
        spans.iter().find(|span| span.contains(pos))
    }

    pub fn spans_for_voice(&self, voice_id: u32) -> &[OttavaSpan] {
        match self.by_voice.get(&voice_id) {
            Some(spans) => spans.as_slice(),
            None => &[],
        }
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for (voice_id, spans) in &self.by_voice {
            hash = fnv1a_update_u32(hash, *voice_id);
            for span in spans {
                hash = fnv1a_update_u32(hash, span.id);
                hash = fnv1a_update_u32(hash, span.start.measure);
                hash = fnv1a_update_u32(hash, span.start.tick);
                hash = fnv1a_update_u32(hash, span.end.measure);
                hash = fnv1a_update_u32(hash, span.end.tick);
                hash = fnv1a_update_u32(hash, span.kind.semitone_offset() as u32);
                hash = fnv1a_update_u8(hash, u8::from(span.has_end_hook));
            }
        }
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefKind {
    Treble,
    Alto,
    Bass,
}

impl ClefKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Alto => "中音谱号",
            Self::Bass => "低音谱号",
        }
    }

    pub fn bottom_line_diatonic(self) -> i32 {
        match self {
            Self::Treble => 30,
            Self::Alto => 24,
            Self::Bass => 18,
        }
    }

    pub fn middle_line_diatonic(self) -> i32 {
        self.bottom_line_diatonic() + 4
    }

    pub fn reference_diatonic(self) -> i32 {
        match self {
            Self::Treble => 32,
            Self::Alto => 28,
            Self::Bass => 24,
        }
    }

    pub fn reference_staff_position(self) -> i32 {
        match self {
            Self::Treble => 2,
            Self::Alto => 4,
            Self::Bass => 6,
        }
    }

    pub fn offset_from_treble(self) -> i32 {
        self.bottom_line_diatonic() - Self::Treble.bottom_line_diatonic()
    }

    pub fn diatonic_to_staff_position(self, diatonic_step: i32) -> i32 {
        diatonic_step - self.bottom_line_diatonic()
    }

    pub fn staff_position_to_diatonic(self, staff_position: i32) -> i32 {
        staff_position + self.bottom_line_diatonic()
    }

    pub fn ledger_line_count(self, diatonic_step: i32) -> u32 {
        let pos = self.diatonic_to_staff_position(diatonic_step);
        if pos < 0 {
            ((-pos) as u32) / 2
        } else if pos > 8 {
            ((pos - 8) as u32) / 2
        } else {
            0
        }
    }

    pub fn recommend_for_average_diatonic(avg_diatonic: i32) -> Self {
        let treble_dist = (avg_diatonic - Self::Treble.middle_line_diatonic()).abs();
        let alto_dist = (avg_diatonic - Self::Alto.middle_line_diatonic()).abs();
        let bass_dist = (avg_diatonic - Self::Bass.middle_line_diatonic()).abs();
        if bass_dist <= alto_dist && bass_dist <= treble_dist {
            Self::Bass
        } else if alto_dist <= treble_dist {
            Self::Alto
        } else {
            Self::Treble
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClefChangeEvent {
    pub position: ScorePosition,
    pub clef: ClefKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClefMap {
    ticks_per_measure: u32,
    changes: BTreeMap<ScorePosition, ClefKind>,
}

impl ClefMap {
    pub fn new(initial_clef: ClefKind, ticks_per_measure: u32) -> Result<Self, OttavaClefError> {
        if ticks_per_measure == 0 {
            return Err(OttavaClefError::InvalidTicksPerMeasure);
        }
        let mut changes = BTreeMap::new();
        changes.insert(ScorePosition::new(1, 0), initial_clef);
        Ok(Self {
            ticks_per_measure,
            changes,
        })
    }

    pub fn insert_change(&mut self, event: ClefChangeEvent) -> Result<(), OttavaClefError> {
        event.position.validate(self.ticks_per_measure)?;
        if self.changes.contains_key(&event.position) {
            return Err(OttavaClefError::InvalidClefChangePosition);
        }
        self.changes.insert(event.position, event.clef);
        Ok(())
    }

    pub fn clef_at(&self, pos: ScorePosition) -> ClefKind {
        match self.changes.range(..=pos).next_back() {
            Some((_, clef)) => *clef,
            None => ClefKind::Treble,
        }
    }

    pub fn resolve_written_staff_position(
        &self,
        pos: ScorePosition,
        sounding_diatonic: i32,
        ottava: Option<OttavaKind>,
    ) -> i32 {
        let clef = self.clef_at(pos);
        let written_diatonic = match ottava {
            Some(mark) => sounding_diatonic - mark.diatonic_offset(),
            None => sounding_diatonic,
        };
        clef.diatonic_to_staff_position(written_diatonic)
    }

    pub fn change_count(&self) -> usize {
        self.changes.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpelledPitch {
    pub diatonic_letter: u8,
    pub accidental: i8,
    pub octave: i8,
}

impl SpelledPitch {
    pub fn new(diatonic_letter: u8, accidental: i8, octave: i8) -> Result<Self, OttavaClefError> {
        if diatonic_letter > 6 {
            return Err(OttavaClefError::InvalidDiatonicLetter {
                letter: diatonic_letter,
            });
        }
        if !(-2..=2).contains(&accidental) {
            return Err(OttavaClefError::InvalidAccidental { accidental });
        }
        let pitch = Self {
            diatonic_letter,
            accidental,
            octave,
        };
        pitch.to_midi()?;
        Ok(pitch)
    }

    pub fn to_diatonic_step(self) -> i32 {
        i32::from(self.octave) * 7 + i32::from(self.diatonic_letter)
    }

    pub fn to_midi(self) -> Result<u8, OttavaClefError> {
        let natural = natural_semitone(self.diatonic_letter)?;
        let midi = (i32::from(self.octave) + 1) * 12 + natural + i32::from(self.accidental);
        clamp_midi(midi)
    }

    pub fn from_diatonic_and_midi(
        diatonic_step: i32,
        target_midi: i32,
    ) -> Result<Self, OttavaClefError> {
        clamp_midi(target_midi)?;
        let octave = diatonic_step.div_euclid(7);
        let letter_idx = diatonic_step.rem_euclid(7) as u8;
        let natural = natural_semitone(letter_idx)?;
        let natural_midi = (octave + 1) * 12 + natural;
        let accidental_i32 = target_midi - natural_midi;
        if !(-2..=2).contains(&accidental_i32) {
            return Err(OttavaClefError::InvalidAccidental {
                accidental: accidental_i32.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8,
            });
        }
        Ok(Self {
            diatonic_letter: letter_idx,
            accidental: accidental_i32 as i8,
            octave: octave as i8,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranspositionInterval {
    pub semitones: i32,
    pub diatonic_steps: i32,
}

impl TranspositionInterval {
    pub fn new(semitones: i32, diatonic_steps: i32) -> Result<Self, OttavaClefError> {
        if !(-36..=36).contains(&semitones) || !(-21..=21).contains(&diatonic_steps) {
            return Err(OttavaClefError::InvalidTransposition {
                semitones,
                diatonic_steps,
            });
        }
        Ok(Self {
            semitones,
            diatonic_steps,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransposingInstrument {
    ConcertC,
    ClarinetBb,
    TrumpetBb,
    AltoSaxEb,
    FrenchHornF,
    ClarinetA,
    PiccoloC,
    DoubleBassC,
    Custom { semitones: i32, diatonic_steps: i32 },
}

impl TransposingInstrument {
    pub fn interval(self) -> Result<TranspositionInterval, OttavaClefError> {
        match self {
            Self::ConcertC => TranspositionInterval::new(0, 0),
            Self::ClarinetBb | Self::TrumpetBb => TranspositionInterval::new(-2, -1),
            Self::AltoSaxEb => TranspositionInterval::new(-9, -5),
            Self::FrenchHornF => TranspositionInterval::new(-7, -4),
            Self::ClarinetA => TranspositionInterval::new(-3, -2),
            Self::PiccoloC => TranspositionInterval::new(12, 7),
            Self::DoubleBassC => TranspositionInterval::new(-12, -7),
            Self::Custom {
                semitones,
                diatonic_steps,
            } => TranspositionInterval::new(semitones, diatonic_steps),
        }
    }

    pub fn written_to_concert_midi(self, written_midi: u8) -> Result<u8, OttavaClefError> {
        let interval = self.interval()?;
        clamp_midi(i32::from(written_midi) + interval.semitones)
    }

    pub fn concert_to_written_midi(self, concert_midi: u8) -> Result<u8, OttavaClefError> {
        let interval = self.interval()?;
        clamp_midi(i32::from(concert_midi) - interval.semitones)
    }

    pub fn written_to_concert_pitch(
        self,
        written: SpelledPitch,
    ) -> Result<SpelledPitch, OttavaClefError> {
        let interval = self.interval()?;
        let concert_midi = i32::from(written.to_midi()?) + interval.semitones;
        let concert_diatonic = written.to_diatonic_step() + interval.diatonic_steps;
        SpelledPitch::from_diatonic_and_midi(concert_diatonic, concert_midi)
    }

    pub fn concert_to_written_pitch(
        self,
        concert: SpelledPitch,
    ) -> Result<SpelledPitch, OttavaClefError> {
        let interval = self.interval()?;
        let written_midi = i32::from(concert.to_midi()?) - interval.semitones;
        let written_diatonic = concert.to_diatonic_step() - interval.diatonic_steps;
        SpelledPitch::from_diatonic_and_midi(written_diatonic, written_midi)
    }

    pub fn resolve_sounding_midi(
        self,
        written_midi: u8,
        ottava: Option<OttavaKind>,
    ) -> Result<u8, OttavaClefError> {
        let concert = i32::from(self.written_to_concert_midi(written_midi)?);
        match ottava {
            Some(mark) => mark.apply_to_written_midi(concert),
            None => clamp_midi(concert),
        }
    }

    pub fn resolve_written_midi(
        self,
        sounding_midi: u8,
        ottava: Option<OttavaKind>,
    ) -> Result<u8, OttavaClefError> {
        let concert = match ottava {
            Some(mark) => mark.remove_from_sounding_midi(i32::from(sounding_midi))?,
            None => sounding_midi,
        };
        self.concert_to_written_midi(concert)
    }
}

fn clamp_midi(midi: i32) -> Result<u8, OttavaClefError> {
    if (0..=127).contains(&midi) {
        Ok(midi as u8)
    } else {
        Err(OttavaClefError::MidiPitchOutOfRange { midi })
    }
}

fn natural_semitone(letter: u8) -> Result<i32, OttavaClefError> {
    match letter {
        0 => Ok(0),
        1 => Ok(2),
        2 => Ok(4),
        3 => Ok(5),
        4 => Ok(7),
        5 => Ok(9),
        6 => Ok(11),
        _ => Err(OttavaClefError::InvalidDiatonicLetter { letter }),
    }
}

fn fnv1a_update_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(0x0000_0100_0000_01b3)
}

fn fnv1a_update_u32(hash: u64, value: u32) -> u64 {
    let mut current = hash;
    for byte in value.to_le_bytes() {
        current = fnv1a_update_u8(current, byte);
    }
    current
}

#[cfg(test)]
mod tests;
