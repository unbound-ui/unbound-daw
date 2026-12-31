use std::error::Error;
use std::fmt;

const STANDARD_PPQ: u64 = 960;
const MIN_MIDI_PITCH: i16 = 0;
const MAX_MIDI_PITCH: i16 = 127;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_KEY_FIFTHS: i8 = 7;
const DEFAULT_TRILL_CYCLE_TICKS: u64 = 120;
const DEFAULT_MORDENT_STEP_TICKS: u64 = 60;
const DEFAULT_TURN_STEP_TICKS: u64 = 80;
const DEFAULT_ACCIACCATURA_TICKS: u64 = 60;
const DEFAULT_APPOGGIATURA_NUM: u64 = 1;
const DEFAULT_APPOGGIATURA_DEN: u64 = 2;
const MAX_TRILL_ALTERNATIONS: u32 = 256;
const MAX_GRACE_NOTES: usize = 8;

const MAJOR_SCALE_OFFSETS: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const NATURAL_MINOR_OFFSETS: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
const HARMONIC_MINOR_OFFSETS: [u8; 7] = [0, 2, 3, 5, 7, 8, 11];
const MELODIC_MINOR_ASC_OFFSETS: [u8; 7] = [0, 2, 3, 5, 7, 9, 11];
const SHARP_ORDER: [usize; 7] = [3, 0, 4, 1, 5, 2, 6];
const FLAT_ORDER: [usize; 7] = [6, 2, 5, 1, 4, 0, 3];
const WHITE_KEY_PITCH_CLASSES: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrnamentError {
    InvalidKeySignature {
        fifths: i8,
    },
    InvalidPitch {
        pitch: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    ZeroDuration {
        note_id: u64,
    },
    PitchOutOfRange {
        candidate: i16,
    },
    InvalidStepDelta {
        step_delta: i8,
    },
    InvalidTrillRate {
        rate_ticks: u64,
    },
    TooManyAlternations {
        requested: u64,
        max: u32,
    },
    InvalidGraceRatio {
        numerator: u64,
        denominator: u64,
    },
    TooManyGraceNotes {
        count: usize,
        max: usize,
    },
    InvalidTurnDelay {
        delay_ticks: u64,
        duration_ticks: u64,
    },
    InsufficientDuration {
        note_id: u64,
        required_ticks: u64,
        available_ticks: u64,
    },
    SequenceOverlap {
        prev_end_tick: u64,
        next_start_tick: u64,
    },
    DurationConservationViolated {
        note_id: u64,
        expected_ticks: u64,
        actual_ticks: u64,
    },
    InvalidVelocityScale {
        percent: u8,
    },
    ZeroStepTicks {
        ornament_name: &'static str,
    },
}

impl fmt::Display for OrnamentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKeySignature { fifths } => {
                write!(f, "调号五度圈索引超出范围：{fifths}（有效范围为 -7..=7）")
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "音高超出 MIDI 有效范围：{pitch}（有效范围为 0..=127）")
            }
            Self::InvalidVelocity { velocity } => {
                write!(
                    f,
                    "力度超出 MIDI 有效范围：{velocity}（有效范围为 1..=127）"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "通道超出 MIDI 有效范围：{channel}（有效范围为 0..=15）")
            }
            Self::ZeroDuration { note_id } => {
                write!(f, "音符 {note_id} 的时值必须大于 0")
            }
            Self::PitchOutOfRange { candidate } => {
                write!(
                    f,
                    "解析后的装饰音音高超出 MIDI 范围：{candidate}（有效范围为 0..=127）"
                )
            }
            Self::InvalidStepDelta { step_delta } => {
                write!(f, "调内音级偏移无效：{step_delta}（不能为 0）")
            }
            Self::InvalidTrillRate { rate_ticks } => {
                write!(f, "颤音交替周期无效：{rate_ticks}（必须大于 0）")
            }
            Self::TooManyAlternations { requested, max } => {
                write!(f, "颤音交替次数 {requested} 超过上限 {max}")
            }
            Self::InvalidGraceRatio {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "倚音时值比例无效：{numerator}/{denominator}（须满足 0 < 分子 < 分母）"
                )
            }
            Self::TooManyGraceNotes { count, max } => {
                write!(f, "倚音数量 {count} 超过上限 {max}")
            }
            Self::InvalidTurnDelay {
                delay_ticks,
                duration_ticks,
            } => {
                write!(
                    f,
                    "延迟回音起始偏移 {delay_ticks} 不合法（主音时值为 {duration_ticks}）"
                )
            }
            Self::InsufficientDuration {
                note_id,
                required_ticks,
                available_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 时值不足以展开装饰音：需要 {required_ticks} tick，实际仅 {available_ticks} tick"
                )
            }
            Self::SequenceOverlap {
                prev_end_tick,
                next_start_tick,
            } => {
                write!(
                    f,
                    "音符序列存在时间重叠：前一音符结束于 {prev_end_tick}，后一音符开始于 {next_start_tick}"
                )
            }
            Self::DurationConservationViolated {
                note_id,
                expected_ticks,
                actual_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 时值守恒校验失败：期望 {expected_ticks} tick，实际 {actual_ticks} tick"
                )
            }
            Self::InvalidVelocityScale { percent } => {
                write!(f, "倚音力度缩放百分比无效：{percent}（有效范围为 1..=200）")
            }
            Self::ZeroStepTicks { ornament_name } => {
                write!(f, "{ornament_name} 的单步时值必须大于 0")
            }
        }
    }
}

impl Error for OrnamentError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinorAscending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn c_major() -> Self {
        Self {
            fifths: 0,
            mode: KeyMode::Major,
        }
    }

    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, OrnamentError> {
        let key = Self { fifths, mode };
        validate_key_signature(&key)?;
        Ok(key)
    }

    pub fn tonic_pitch_class(&self) -> u8 {
        let base = match self.mode {
            KeyMode::Major => (i16::from(self.fifths) * 7).rem_euclid(12),
            KeyMode::NaturalMinor | KeyMode::HarmonicMinor | KeyMode::MelodicMinorAscending => {
                (i16::from(self.fifths) * 7 - 3).rem_euclid(12)
            }
        };
        base as u8
    }

    pub fn scale_offsets(&self) -> &'static [u8; 7] {
        match self.mode {
            KeyMode::Major => &MAJOR_SCALE_OFFSETS,
            KeyMode::NaturalMinor => &NATURAL_MINOR_OFFSETS,
            KeyMode::HarmonicMinor => &HARMONIC_MINOR_OFFSETS,
            KeyMode::MelodicMinorAscending => &MELODIC_MINOR_ASC_OFFSETS,
        }
    }
}

impl Default for KeySignature {
    fn default() -> Self {
        Self::c_major()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalOverride {
    Diatonic,
    Natural,
    Sharp,
    Flat,
    DoubleSharp,
    DoubleFlat,
    SemitoneOffset(i8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrillAuxiliary {
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrillStyle {
    ModernPrincipalStart,
    BaroqueAuxiliaryStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MordentKind {
    UpperSingle,
    UpperDouble,
    LowerSingle,
    LowerDouble,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnKind {
    Standard,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraceKind {
    Acciaccatura,
    Appoggiatura,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GracePlacement {
    PreBeat,
    OnBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrillSpec {
    pub auxiliary: TrillAuxiliary,
    pub style: TrillStyle,
    pub cycle_ticks: u64,
    pub accidental: AccidentalOverride,
    pub termination: bool,
}

impl Default for TrillSpec {
    fn default() -> Self {
        Self {
            auxiliary: TrillAuxiliary::Upper,
            style: TrillStyle::ModernPrincipalStart,
            cycle_ticks: DEFAULT_TRILL_CYCLE_TICKS,
            accidental: AccidentalOverride::Diatonic,
            termination: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MordentSpec {
    pub kind: MordentKind,
    pub step_ticks: u64,
    pub accidental: AccidentalOverride,
}

impl Default for MordentSpec {
    fn default() -> Self {
        Self {
            kind: MordentKind::UpperSingle,
            step_ticks: DEFAULT_MORDENT_STEP_TICKS,
            accidental: AccidentalOverride::Diatonic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnSpec {
    pub kind: TurnKind,
    pub step_ticks: u64,
    pub delay_ticks: u64,
    pub upper_accidental: AccidentalOverride,
    pub lower_accidental: AccidentalOverride,
}

impl Default for TurnSpec {
    fn default() -> Self {
        Self {
            kind: TurnKind::Standard,
            step_ticks: DEFAULT_TURN_STEP_TICKS,
            delay_ticks: 0,
            upper_accidental: AccidentalOverride::Diatonic,
            lower_accidental: AccidentalOverride::Diatonic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraceNoteEntry {
    pub pitch: u8,
    pub velocity_scale_percent: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceNoteSpec {
    pub kind: GraceKind,
    pub placement: GracePlacement,
    pub notes: Vec<GraceNoteEntry>,
    pub acciaccatura_ticks: u64,
    pub appoggiatura_numerator: u64,
    pub appoggiatura_denominator: u64,
}

impl GraceNoteSpec {
    pub fn acciaccatura_pre_beat(pitch: u8) -> Self {
        Self {
            kind: GraceKind::Acciaccatura,
            placement: GracePlacement::PreBeat,
            notes: vec![GraceNoteEntry {
                pitch,
                velocity_scale_percent: 85,
            }],
            acciaccatura_ticks: DEFAULT_ACCIACCATURA_TICKS,
            appoggiatura_numerator: DEFAULT_APPOGGIATURA_NUM,
            appoggiatura_denominator: DEFAULT_APPOGGIATURA_DEN,
        }
    }

    pub fn appoggiatura_on_beat(pitch: u8) -> Self {
        Self {
            kind: GraceKind::Appoggiatura,
            placement: GracePlacement::OnBeat,
            notes: vec![GraceNoteEntry {
                pitch,
                velocity_scale_percent: 95,
            }],
            acciaccatura_ticks: DEFAULT_ACCIACCATURA_TICKS,
            appoggiatura_numerator: DEFAULT_APPOGGIATURA_NUM,
            appoggiatura_denominator: DEFAULT_APPOGGIATURA_DEN,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrnamentSpec {
    None,
    Trill(TrillSpec),
    Mordent(MordentSpec),
    Turn(TurnSpec),
    GraceNote(GraceNoteSpec),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreNoteInput {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub prev_available_ticks: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpandedNoteRole {
    Principal,
    AuxiliaryUpper,
    AuxiliaryLower,
    GraceAcciaccatura,
    GraceAppoggiatura,
    Termination,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpandedPlaybackNote {
    pub source_note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub role: ExpandedNoteRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrnamentPlaybackOptions {
    pub key: KeySignature,
    pub ppq: u64,
    pub allow_short_fallback: bool,
}

impl Default for OrnamentPlaybackOptions {
    fn default() -> Self {
        Self {
            key: KeySignature::c_major(),
            ppq: STANDARD_PPQ,
            allow_short_fallback: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentExpansionResult {
    pub notes: Vec<ExpandedPlaybackNote>,
    pub principal_duration_ticks: u64,
    pub emitted_duration_ticks: u64,
    pub stolen_prev_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrnamentedNoteEvent {
    pub note: ScoreNoteInput,
    pub ornament: OrnamentSpec,
}

pub fn validate_key_signature(key: &KeySignature) -> Result<(), OrnamentError> {
    if key.fifths < -MAX_KEY_FIFTHS || key.fifths > MAX_KEY_FIFTHS {
        return Err(OrnamentError::InvalidKeySignature { fifths: key.fifths });
    }
    Ok(())
}

pub fn validate_note_input(note: &ScoreNoteInput) -> Result<(), OrnamentError> {
    if i16::from(note.pitch) < MIN_MIDI_PITCH || i16::from(note.pitch) > MAX_MIDI_PITCH {
        return Err(OrnamentError::InvalidPitch { pitch: note.pitch });
    }
    if note.velocity < MIN_VELOCITY || note.velocity > MAX_VELOCITY {
        return Err(OrnamentError::InvalidVelocity {
            velocity: note.velocity,
        });
    }
    if note.channel > MAX_MIDI_CHANNEL {
        return Err(OrnamentError::InvalidChannel {
            channel: note.channel,
        });
    }
    if note.duration_ticks == 0 {
        return Err(OrnamentError::ZeroDuration {
            note_id: note.note_id,
        });
    }
    Ok(())
}

fn checked_midi_pitch(candidate: i16) -> Result<u8, OrnamentError> {
    if candidate < MIN_MIDI_PITCH || candidate > MAX_MIDI_PITCH {
        return Err(OrnamentError::PitchOutOfRange { candidate });
    }
    Ok(candidate as u8)
}

fn key_letter_alteration(fifths: i8, letter_index: usize) -> i8 {
    if fifths > 0 {
        let count = fifths as usize;
        for &idx in SHARP_ORDER.iter().take(count) {
            if idx == letter_index {
                return 1;
            }
        }
    } else if fifths < 0 {
        let count = (-fifths) as usize;
        for &idx in FLAT_ORDER.iter().take(count) {
            if idx == letter_index {
                return -1;
            }
        }
    }
    0
}

fn tonic_letter_index(key: &KeySignature) -> usize {
    let major_letter = (i16::from(key.fifths) * 4).rem_euclid(7) as usize;
    match key.mode {
        KeyMode::Major => major_letter,
        KeyMode::NaturalMinor | KeyMode::HarmonicMinor | KeyMode::MelodicMinorAscending => {
            (major_letter + 5) % 7
        }
    }
}

fn degree_natural_delta(key: &KeySignature, degree_index: usize) -> i8 {
    let letter_idx = (tonic_letter_index(key) + degree_index) % 7;
    let base_alt = key_letter_alteration(key.fifths, letter_idx);
    let mode_raise = match key.mode {
        KeyMode::HarmonicMinor if degree_index == 6 => 1,
        KeyMode::MelodicMinorAscending if degree_index == 5 || degree_index == 6 => 1,
        _ => 0,
    };
    let expected_pc =
        (WHITE_KEY_PITCH_CLASSES[letter_idx] as i16 + i16::from(base_alt) + i16::from(mode_raise))
            .rem_euclid(12);
    let actual_pc = (i16::from(key.tonic_pitch_class())
        + i16::from(key.scale_offsets()[degree_index]))
    .rem_euclid(12);
    let diff = (expected_pc - actual_pc + 6).rem_euclid(12) - 6;
    if diff == 0 {
        -(base_alt + mode_raise)
    } else {
        -base_alt
    }
}

pub fn resolve_diatonic_neighbor(
    pitch: u8,
    step_delta: i8,
    key: &KeySignature,
    override_acc: AccidentalOverride,
) -> Result<u8, OrnamentError> {
    validate_key_signature(key)?;
    if i16::from(pitch) > MAX_MIDI_PITCH {
        return Err(OrnamentError::InvalidPitch { pitch });
    }
    if step_delta == 0 {
        return Err(OrnamentError::InvalidStepDelta { step_delta });
    }

    if let AccidentalOverride::SemitoneOffset(offset) = override_acc {
        return checked_midi_pitch(i16::from(pitch) + i16::from(offset));
    }

    let tonic_pc = i16::from(key.tonic_pitch_class());
    let offsets = key.scale_offsets();
    let pc = i16::from(pitch % 12);
    let raw_rel = (pc - tonic_pc).rem_euclid(12) as u8;
    let tonic_midi = i16::from(pitch) - i16::from(raw_rel);

    let (target_oct_shift, target_degree) =
        if let Some(idx) = offsets.iter().position(|&off| off == raw_rel) {
            let abs_deg = idx as i16 + i16::from(step_delta);
            (abs_deg.div_euclid(7), abs_deg.rem_euclid(7) as usize)
        } else if step_delta > 0 {
            let (first_oct, first_idx) = match offsets.iter().position(|&off| off > raw_rel) {
                Some(pos) => (0_i16, pos as i16),
                None => (1_i16, 0_i16),
            };
            let abs_deg = first_oct * 7 + first_idx + i16::from(step_delta) - 1;
            (abs_deg.div_euclid(7), abs_deg.rem_euclid(7) as usize)
        } else {
            let (first_oct, first_idx) = match offsets.iter().rposition(|&off| off < raw_rel) {
                Some(pos) => (0_i16, pos as i16),
                None => (-1_i16, 6_i16),
            };
            let abs_deg = first_oct * 7 + first_idx + i16::from(step_delta) + 1;
            (abs_deg.div_euclid(7), abs_deg.rem_euclid(7) as usize)
        };

    let diatonic_candidate = tonic_midi + target_oct_shift * 12 + i16::from(offsets[target_degree]);
    let adjustment = match override_acc {
        AccidentalOverride::Diatonic => 0,
        AccidentalOverride::Natural => i16::from(degree_natural_delta(key, target_degree)),
        AccidentalOverride::Sharp => 1,
        AccidentalOverride::Flat => -1,
        AccidentalOverride::DoubleSharp => 2,
        AccidentalOverride::DoubleFlat => -2,
        AccidentalOverride::SemitoneOffset(offset) => i16::from(offset),
    };

    checked_midi_pitch(diatonic_candidate + adjustment)
}

fn scaled_velocity(base_velocity: u8, percent: u8) -> Result<u8, OrnamentError> {
    if percent == 0 || percent > 200 {
        return Err(OrnamentError::InvalidVelocityScale { percent });
    }
    let val = (u32::from(base_velocity) * u32::from(percent) + 50) / 100;
    let clamped = val.clamp(u32::from(MIN_VELOCITY), u32::from(MAX_VELOCITY));
    Ok(clamped as u8)
}

fn make_plain_result(note: &ScoreNoteInput) -> OrnamentExpansionResult {
    OrnamentExpansionResult {
        notes: vec![ExpandedPlaybackNote {
            source_note_id: note.note_id,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
            pitch: note.pitch,
            velocity: note.velocity,
            channel: note.channel,
            role: ExpandedNoteRole::Principal,
        }],
        principal_duration_ticks: note.duration_ticks,
        emitted_duration_ticks: note.duration_ticks,
        stolen_prev_ticks: 0,
    }
}

fn expand_trill(
    note: &ScoreNoteInput,
    spec: &TrillSpec,
    options: &OrnamentPlaybackOptions,
) -> Result<OrnamentExpansionResult, OrnamentError> {
    if spec.cycle_ticks == 0 {
        return Err(OrnamentError::InvalidTrillRate {
            rate_ticks: spec.cycle_ticks,
        });
    }

    let (step_delta, aux_role) = match spec.auxiliary {
        TrillAuxiliary::Upper => (1_i8, ExpandedNoteRole::AuxiliaryUpper),
        TrillAuxiliary::Lower => (-1_i8, ExpandedNoteRole::AuxiliaryLower),
    };
    let aux_pitch =
        resolve_diatonic_neighbor(note.pitch, step_delta, &options.key, spec.accidental)?;

    let term_count = if spec.termination { 2_u64 } else { 0_u64 };
    let term_step = spec.cycle_ticks.max(1);
    let term_total = term_count * term_step;

    if note.duration_ticks <= spec.cycle_ticks
        || (spec.termination && note.duration_ticks <= term_total)
    {
        if options.allow_short_fallback {
            return Ok(make_plain_result(note));
        }
        let required = if spec.termination {
            term_total + spec.cycle_ticks
        } else {
            spec.cycle_ticks * 2
        };
        return Err(OrnamentError::InsufficientDuration {
            note_id: note.note_id,
            required_ticks: required,
            available_ticks: note.duration_ticks,
        });
    }

    let body_duration = if spec.termination {
        note.duration_ticks - term_total
    } else {
        note.duration_ticks
    };

    let full_steps = body_duration / spec.cycle_ticks;
    let remainder = body_duration % spec.cycle_ticks;
    let total_steps = full_steps + u64::from(remainder > 0 && full_steps == 0);
    if total_steps > u64::from(MAX_TRILL_ALTERNATIONS) {
        return Err(OrnamentError::TooManyAlternations {
            requested: total_steps,
            max: MAX_TRILL_ALTERNATIONS,
        });
    }

    let start_with_aux = matches!(spec.style, TrillStyle::BaroqueAuxiliaryStart);
    let mut notes = Vec::with_capacity((total_steps + term_count) as usize);
    let mut cursor = note.start_tick;
    let mut emitted_sum = 0_u64;

    if full_steps == 0 {
        notes.push(ExpandedPlaybackNote {
            source_note_id: note.note_id,
            start_tick: cursor,
            duration_ticks: body_duration,
            pitch: if start_with_aux {
                aux_pitch
            } else {
                note.pitch
            },
            velocity: note.velocity,
            channel: note.channel,
            role: if start_with_aux {
                aux_role
            } else {
                ExpandedNoteRole::Principal
            },
        });
        cursor += body_duration;
        emitted_sum += body_duration;
    } else {
        for idx in 0..full_steps {
            let is_last = idx + 1 == full_steps;
            let step_dur = if is_last {
                spec.cycle_ticks + remainder
            } else {
                spec.cycle_ticks
            };
            let use_aux = (idx % 2 == 0) == start_with_aux;
            notes.push(ExpandedPlaybackNote {
                source_note_id: note.note_id,
                start_tick: cursor,
                duration_ticks: step_dur,
                pitch: if use_aux { aux_pitch } else { note.pitch },
                velocity: note.velocity,
                channel: note.channel,
                role: if use_aux {
                    aux_role
                } else {
                    ExpandedNoteRole::Principal
                },
            });
            cursor += step_dur;
            emitted_sum += step_dur;
        }
    }

    if spec.termination {
        let lower_pitch =
            resolve_diatonic_neighbor(note.pitch, -1, &options.key, AccidentalOverride::Diatonic)?;
        let term_pitches = [lower_pitch, note.pitch];
        for p in term_pitches {
            notes.push(ExpandedPlaybackNote {
                source_note_id: note.note_id,
                start_tick: cursor,
                duration_ticks: term_step,
                pitch: p,
                velocity: note.velocity,
                channel: note.channel,
                role: ExpandedNoteRole::Termination,
            });
            cursor += term_step;
            emitted_sum += term_step;
        }
    }

    if emitted_sum != note.duration_ticks {
        return Err(OrnamentError::DurationConservationViolated {
            note_id: note.note_id,
            expected_ticks: note.duration_ticks,
            actual_ticks: emitted_sum,
        });
    }

    Ok(OrnamentExpansionResult {
        notes,
        principal_duration_ticks: note.duration_ticks,
        emitted_duration_ticks: emitted_sum,
        stolen_prev_ticks: 0,
    })
}

fn expand_mordent(
    note: &ScoreNoteInput,
    spec: &MordentSpec,
    options: &OrnamentPlaybackOptions,
) -> Result<OrnamentExpansionResult, OrnamentError> {
    if spec.step_ticks == 0 {
        return Err(OrnamentError::ZeroStepTicks {
            ornament_name: "波音",
        });
    }

    let (step_delta, aux_role, pairs) = match spec.kind {
        MordentKind::UpperSingle => (1_i8, ExpandedNoteRole::AuxiliaryUpper, 1_u64),
        MordentKind::UpperDouble => (1_i8, ExpandedNoteRole::AuxiliaryUpper, 2_u64),
        MordentKind::LowerSingle => (-1_i8, ExpandedNoteRole::AuxiliaryLower, 1_u64),
        MordentKind::LowerDouble => (-1_i8, ExpandedNoteRole::AuxiliaryLower, 2_u64),
    };
    let aux_pitch =
        resolve_diatonic_neighbor(note.pitch, step_delta, &options.key, spec.accidental)?;
    let ornament_ticks = pairs * 2 * spec.step_ticks;

    if note.duration_ticks <= ornament_ticks {
        if options.allow_short_fallback {
            return Ok(make_plain_result(note));
        }
        return Err(OrnamentError::InsufficientDuration {
            note_id: note.note_id,
            required_ticks: ornament_ticks + 1,
            available_ticks: note.duration_ticks,
        });
    }

    let mut notes = Vec::with_capacity((pairs * 2 + 1) as usize);
    let mut cursor = note.start_tick;
    let mut emitted_sum = 0_u64;

    for _ in 0..pairs {
        notes.push(ExpandedPlaybackNote {
            source_note_id: note.note_id,
            start_tick: cursor,
            duration_ticks: spec.step_ticks,
            pitch: note.pitch,
            velocity: note.velocity,
            channel: note.channel,
            role: ExpandedNoteRole::Principal,
        });
        cursor += spec.step_ticks;
        emitted_sum += spec.step_ticks;

        notes.push(ExpandedPlaybackNote {
            source_note_id: note.note_id,
            start_tick: cursor,
            duration_ticks: spec.step_ticks,
            pitch: aux_pitch,
            velocity: note.velocity,
            channel: note.channel,
            role: aux_role,
        });
        cursor += spec.step_ticks;
        emitted_sum += spec.step_ticks;
    }

    let tail_duration = note.duration_ticks - ornament_ticks;
    notes.push(ExpandedPlaybackNote {
        source_note_id: note.note_id,
        start_tick: cursor,
        duration_ticks: tail_duration,
        pitch: note.pitch,
        velocity: note.velocity,
        channel: note.channel,
        role: ExpandedNoteRole::Principal,
    });
    emitted_sum += tail_duration;

    if emitted_sum != note.duration_ticks {
        return Err(OrnamentError::DurationConservationViolated {
            note_id: note.note_id,
            expected_ticks: note.duration_ticks,
            actual_ticks: emitted_sum,
        });
    }

    Ok(OrnamentExpansionResult {
        notes,
        principal_duration_ticks: note.duration_ticks,
        emitted_duration_ticks: emitted_sum,
        stolen_prev_ticks: 0,
    })
}

fn expand_turn(
    note: &ScoreNoteInput,
    spec: &TurnSpec,
    options: &OrnamentPlaybackOptions,
) -> Result<OrnamentExpansionResult, OrnamentError> {
    if spec.step_ticks == 0 {
        return Err(OrnamentError::ZeroStepTicks {
            ornament_name: "回音",
        });
    }
    if spec.delay_ticks >= note.duration_ticks {
        return Err(OrnamentError::InvalidTurnDelay {
            delay_ticks: spec.delay_ticks,
            duration_ticks: note.duration_ticks,
        });
    }

    let upper_pitch =
        resolve_diatonic_neighbor(note.pitch, 1, &options.key, spec.upper_accidental)?;
    let lower_pitch =
        resolve_diatonic_neighbor(note.pitch, -1, &options.key, spec.lower_accidental)?;
    let turn_ticks = spec.step_ticks * 4;
    let remaining_after_delay = note.duration_ticks - spec.delay_ticks;

    if remaining_after_delay < turn_ticks {
        if options.allow_short_fallback {
            return Ok(make_plain_result(note));
        }
        return Err(OrnamentError::InsufficientDuration {
            note_id: note.note_id,
            required_ticks: spec.delay_ticks + turn_ticks,
            available_ticks: note.duration_ticks,
        });
    }

    let mut notes = Vec::with_capacity(6);
    let mut cursor = note.start_tick;
    let mut emitted_sum = 0_u64;

    if spec.delay_ticks > 0 {
        notes.push(ExpandedPlaybackNote {
            source_note_id: note.note_id,
            start_tick: cursor,
            duration_ticks: spec.delay_ticks,
            pitch: note.pitch,
            velocity: note.velocity,
            channel: note.channel,
            role: ExpandedNoteRole::Principal,
        });
        cursor += spec.delay_ticks;
        emitted_sum += spec.delay_ticks;
    }

    let pattern = match spec.kind {
        TurnKind::Standard => [
            (upper_pitch, ExpandedNoteRole::AuxiliaryUpper),
            (note.pitch, ExpandedNoteRole::Principal),
            (lower_pitch, ExpandedNoteRole::AuxiliaryLower),
            (note.pitch, ExpandedNoteRole::Principal),
        ],
        TurnKind::Inverted => [
            (lower_pitch, ExpandedNoteRole::AuxiliaryLower),
            (note.pitch, ExpandedNoteRole::Principal),
            (upper_pitch, ExpandedNoteRole::AuxiliaryUpper),
            (note.pitch, ExpandedNoteRole::Principal),
        ],
    };

    let tail_duration = remaining_after_delay - turn_ticks;
    for (idx, (pitch, role)) in pattern.iter().copied().enumerate() {
        let dur = if idx == 3 {
            spec.step_ticks + tail_duration
        } else {
            spec.step_ticks
        };
        notes.push(ExpandedPlaybackNote {
            source_note_id: note.note_id,
            start_tick: cursor,
            duration_ticks: dur,
            pitch,
            velocity: note.velocity,
            channel: note.channel,
            role,
        });
        cursor += dur;
        emitted_sum += dur;
    }

    if emitted_sum != note.duration_ticks {
        return Err(OrnamentError::DurationConservationViolated {
            note_id: note.note_id,
            expected_ticks: note.duration_ticks,
            actual_ticks: emitted_sum,
        });
    }

    Ok(OrnamentExpansionResult {
        notes,
        principal_duration_ticks: note.duration_ticks,
        emitted_duration_ticks: emitted_sum,
        stolen_prev_ticks: 0,
    })
}

fn expand_grace_note(
    note: &ScoreNoteInput,
    spec: &GraceNoteSpec,
) -> Result<OrnamentExpansionResult, OrnamentError> {
    if spec.notes.is_empty() {
        return Ok(make_plain_result(note));
    }
    if spec.notes.len() > MAX_GRACE_NOTES {
        return Err(OrnamentError::TooManyGraceNotes {
            count: spec.notes.len(),
            max: MAX_GRACE_NOTES,
        });
    }
    for entry in &spec.notes {
        if i16::from(entry.pitch) > MAX_MIDI_PITCH {
            return Err(OrnamentError::InvalidPitch { pitch: entry.pitch });
        }
        if entry.velocity_scale_percent == 0 || entry.velocity_scale_percent > 200 {
            return Err(OrnamentError::InvalidVelocityScale {
                percent: entry.velocity_scale_percent,
            });
        }
    }

    let count = spec.notes.len() as u64;
    let role = match spec.kind {
        GraceKind::Acciaccatura => ExpandedNoteRole::GraceAcciaccatura,
        GraceKind::Appoggiatura => ExpandedNoteRole::GraceAppoggiatura,
    };

    let desired_total = match spec.kind {
        GraceKind::Acciaccatura => {
            if spec.acciaccatura_ticks == 0 {
                return Err(OrnamentError::ZeroStepTicks {
                    ornament_name: "短倚音",
                });
            }
            spec.acciaccatura_ticks * count
        }
        GraceKind::Appoggiatura => {
            if spec.appoggiatura_denominator == 0
                || spec.appoggiatura_numerator == 0
                || spec.appoggiatura_numerator >= spec.appoggiatura_denominator
            {
                return Err(OrnamentError::InvalidGraceRatio {
                    numerator: spec.appoggiatura_numerator,
                    denominator: spec.appoggiatura_denominator,
                });
            }
            (note.duration_ticks * spec.appoggiatura_numerator) / spec.appoggiatura_denominator
        }
    };

    match spec.placement {
        GracePlacement::PreBeat => {
            let max_steal = match note.prev_available_ticks {
                Some(avail) => avail.min(note.start_tick),
                None => note.start_tick,
            };
            let actual_total = desired_total.min(max_steal);
            if actual_total < count {
                let actual_on_beat = desired_total.min(note.duration_ticks.saturating_sub(1));
                if actual_on_beat < count {
                    return Ok(make_plain_result(note));
                }
                return build_on_beat_grace(note, spec, role, actual_on_beat);
            }

            let base_step = actual_total / count;
            let rem = actual_total % count;
            let mut cursor = note.start_tick - actual_total;
            let mut notes = Vec::with_capacity(spec.notes.len() + 1);
            let mut emitted_sum = 0_u64;

            for (idx, entry) in spec.notes.iter().enumerate() {
                let dur = if idx as u64 + 1 == count {
                    base_step + rem
                } else {
                    base_step
                };
                notes.push(ExpandedPlaybackNote {
                    source_note_id: note.note_id,
                    start_tick: cursor,
                    duration_ticks: dur,
                    pitch: entry.pitch,
                    velocity: scaled_velocity(note.velocity, entry.velocity_scale_percent)?,
                    channel: note.channel,
                    role,
                });
                cursor += dur;
                emitted_sum += dur;
            }

            notes.push(ExpandedPlaybackNote {
                source_note_id: note.note_id,
                start_tick: note.start_tick,
                duration_ticks: note.duration_ticks,
                pitch: note.pitch,
                velocity: note.velocity,
                channel: note.channel,
                role: ExpandedNoteRole::Principal,
            });
            emitted_sum += note.duration_ticks;

            Ok(OrnamentExpansionResult {
                notes,
                principal_duration_ticks: note.duration_ticks,
                emitted_duration_ticks: emitted_sum,
                stolen_prev_ticks: actual_total,
            })
        }
        GracePlacement::OnBeat => {
            if note.duration_ticks <= count {
                return Ok(make_plain_result(note));
            }
            let max_grace = note.duration_ticks - 1;
            let actual_total = desired_total.min(max_grace).max(count);
            build_on_beat_grace(note, spec, role, actual_total)
        }
    }
}

fn build_on_beat_grace(
    note: &ScoreNoteInput,
    spec: &GraceNoteSpec,
    role: ExpandedNoteRole,
    actual_total: u64,
) -> Result<OrnamentExpansionResult, OrnamentError> {
    let count = spec.notes.len() as u64;
    let base_step = actual_total / count;
    let rem = actual_total % count;
    let mut cursor = note.start_tick;
    let mut notes = Vec::with_capacity(spec.notes.len() + 1);
    let mut emitted_sum = 0_u64;

    for (idx, entry) in spec.notes.iter().enumerate() {
        let dur = if idx as u64 + 1 == count {
            base_step + rem
        } else {
            base_step
        };
        notes.push(ExpandedPlaybackNote {
            source_note_id: note.note_id,
            start_tick: cursor,
            duration_ticks: dur,
            pitch: entry.pitch,
            velocity: scaled_velocity(note.velocity, entry.velocity_scale_percent)?,
            channel: note.channel,
            role,
        });
        cursor += dur;
        emitted_sum += dur;
    }

    let principal_dur = note.duration_ticks - actual_total;
    notes.push(ExpandedPlaybackNote {
        source_note_id: note.note_id,
        start_tick: cursor,
        duration_ticks: principal_dur,
        pitch: note.pitch,
        velocity: note.velocity,
        channel: note.channel,
        role: ExpandedNoteRole::Principal,
    });
    emitted_sum += principal_dur;

    if emitted_sum != note.duration_ticks {
        return Err(OrnamentError::DurationConservationViolated {
            note_id: note.note_id,
            expected_ticks: note.duration_ticks,
            actual_ticks: emitted_sum,
        });
    }

    Ok(OrnamentExpansionResult {
        notes,
        principal_duration_ticks: note.duration_ticks,
        emitted_duration_ticks: emitted_sum,
        stolen_prev_ticks: 0,
    })
}

pub fn expand_ornament_note(
    note: &ScoreNoteInput,
    ornament: &OrnamentSpec,
    options: &OrnamentPlaybackOptions,
) -> Result<OrnamentExpansionResult, OrnamentError> {
    validate_key_signature(&options.key)?;
    validate_note_input(note)?;

    match ornament {
        OrnamentSpec::None => Ok(make_plain_result(note)),
        OrnamentSpec::Trill(spec) => expand_trill(note, spec, options),
        OrnamentSpec::Mordent(spec) => expand_mordent(note, spec, options),
        OrnamentSpec::Turn(spec) => expand_turn(note, spec, options),
        OrnamentSpec::GraceNote(spec) => expand_grace_note(note, spec),
    }
}

pub fn expand_ornament_sequence(
    events: &[OrnamentedNoteEvent],
    options: &OrnamentPlaybackOptions,
) -> Result<Vec<ExpandedPlaybackNote>, OrnamentError> {
    validate_key_signature(&options.key)?;

    let mut ordered: Vec<&OrnamentedNoteEvent> = events.iter().collect();
    ordered.sort_by_key(|ev| (ev.note.start_tick, ev.note.pitch, ev.note.note_id));

    let mut prev_end: Option<u64> = None;
    for ev in &ordered {
        validate_note_input(&ev.note)?;
        if let Some(end) = prev_end
            && ev.note.start_tick < end
        {
            return Err(OrnamentError::SequenceOverlap {
                prev_end_tick: end,
                next_start_tick: ev.note.start_tick,
            });
        }
        prev_end = Some(ev.note.start_tick + ev.note.duration_ticks);
    }

    let mut out: Vec<ExpandedPlaybackNote> = Vec::new();
    for ev in ordered {
        let mut adjusted_note = ev.note;
        if adjusted_note.prev_available_ticks.is_none()
            && let Some(last) = out.last()
        {
            let last_end = last.start_tick + last.duration_ticks;
            let gap = adjusted_note.start_tick.saturating_sub(last_end);
            let stealable_from_prev = last.duration_ticks / 2;
            adjusted_note.prev_available_ticks = Some(gap + stealable_from_prev);
        }

        let expanded = expand_ornament_note(&adjusted_note, &ev.ornament, options)?;
        if expanded.stolen_prev_ticks > 0
            && let Some(last) = out.last_mut()
        {
            let last_end = last.start_tick + last.duration_ticks;
            let target_grace_start = adjusted_note.start_tick - expanded.stolen_prev_ticks;
            if last_end > target_grace_start {
                let trim = last_end - target_grace_start;
                if last.duration_ticks > trim {
                    last.duration_ticks -= trim;
                }
            }
        }
        out.extend(expanded.notes);
    }

    out.sort_by_key(|n| (n.start_tick, n.pitch, n.source_note_id));
    Ok(out)
}
