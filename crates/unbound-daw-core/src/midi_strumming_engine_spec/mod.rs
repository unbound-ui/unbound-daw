use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_MIDI_PITCH: u8 = 127;
const MIN_NOTE_VELOCITY: u8 = 1;
const MAX_NOTE_VELOCITY: u8 = 127;
const MIN_STRINGS_PER_STRUM: usize = 1;
const MAX_STRINGS_PER_STRUM: usize = 64;
const MAX_STRUM_SPREAD_TICKS: u64 = DEFAULT_PPQ * 4;
const MIN_CURVE_EXPONENT: f64 = 1.0;
const MAX_CURVE_EXPONENT: f64 = 6.0;
const MIN_DECAY_PER_STRING: f64 = 0.0;
const MAX_DECAY_PER_STRING: f64 = 1.0;
const MAX_TIMELINE_TICKS: u64 = 1_000_000_000;
const MIN_GATE_TICKS: u64 = 1;
const DEFAULT_GUITAR_SPREAD_TICKS: u64 = 90;
const DEFAULT_GUITAR_DECAY: f64 = 0.06;
const DEFAULT_GUITAR_MIN_VELOCITY: u8 = 24;
const DEFAULT_HARP_SPREAD_TICKS: u64 = 240;
const DEFAULT_HARP_CURVE_EXPONENT: f64 = 1.8;
const DEFAULT_HARP_DECAY: f64 = 0.03;
const DEFAULT_HARP_MIN_VELOCITY: u8 = 28;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentProfile {
    Guitar,
    Harp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumDirection {
    Down,
    Up,
    Alternating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedStrumDirection {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StrumTimeCurve {
    Linear,
    Accelerating { exponent: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateAlignmentMode {
    PreserveDuration,
    AlignToLatestNoteEnd,
    AlignToClipEnd { clip_end_tick: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumInputNote {
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrummedNote {
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub string_order: usize,
    pub delay_ticks: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumConfig {
    pub profile: InstrumentProfile,
    pub direction: StrumDirection,
    pub curve: StrumTimeCurve,
    pub spread_ticks: u64,
    pub velocity_decay_per_string: f64,
    pub min_velocity: u8,
    pub gate_alignment: GateAlignmentMode,
    pub alternating_start_up: bool,
}

impl StrumConfig {
    pub fn guitar_default() -> Self {
        Self {
            profile: InstrumentProfile::Guitar,
            direction: StrumDirection::Alternating,
            curve: StrumTimeCurve::Linear,
            spread_ticks: DEFAULT_GUITAR_SPREAD_TICKS,
            velocity_decay_per_string: DEFAULT_GUITAR_DECAY,
            min_velocity: DEFAULT_GUITAR_MIN_VELOCITY,
            gate_alignment: GateAlignmentMode::AlignToLatestNoteEnd,
            alternating_start_up: false,
        }
    }

    pub fn harp_default() -> Self {
        Self {
            profile: InstrumentProfile::Harp,
            direction: StrumDirection::Up,
            curve: StrumTimeCurve::Accelerating {
                exponent: DEFAULT_HARP_CURVE_EXPONENT,
            },
            spread_ticks: DEFAULT_HARP_SPREAD_TICKS,
            velocity_decay_per_string: DEFAULT_HARP_DECAY,
            min_velocity: DEFAULT_HARP_MIN_VELOCITY,
            gate_alignment: GateAlignmentMode::AlignToLatestNoteEnd,
            alternating_start_up: false,
        }
    }

    pub fn resolve_direction(&self, strum_index: usize) -> ResolvedStrumDirection {
        match self.direction {
            StrumDirection::Down => ResolvedStrumDirection::Down,
            StrumDirection::Up => ResolvedStrumDirection::Up,
            StrumDirection::Alternating => {
                let is_even = strum_index.is_multiple_of(2);
                if is_even != self.alternating_start_up {
                    ResolvedStrumDirection::Down
                } else {
                    ResolvedStrumDirection::Up
                }
            }
        }
    }

    pub fn validate(&self) -> Result<(), StrummingError> {
        if self.spread_ticks > MAX_STRUM_SPREAD_TICKS {
            return Err(StrummingError::SpreadOutOfRange {
                ticks: self.spread_ticks,
                max_ticks: MAX_STRUM_SPREAD_TICKS,
            });
        }
        if let StrumTimeCurve::Accelerating { exponent } = self.curve {
            if !exponent.is_finite()
                || !(MIN_CURVE_EXPONENT..=MAX_CURVE_EXPONENT).contains(&exponent)
            {
                return Err(StrummingError::InvalidCurveExponent { exponent });
            }
        }
        if !self.velocity_decay_per_string.is_finite()
            || !(MIN_DECAY_PER_STRING..=MAX_DECAY_PER_STRING)
                .contains(&self.velocity_decay_per_string)
        {
            return Err(StrummingError::InvalidVelocityDecay {
                decay: self.velocity_decay_per_string,
            });
        }
        if !(MIN_NOTE_VELOCITY..=MAX_NOTE_VELOCITY).contains(&self.min_velocity) {
            return Err(StrummingError::VelocityOutOfRange {
                velocity: self.min_velocity,
            });
        }
        if let GateAlignmentMode::AlignToClipEnd { clip_end_tick } = self.gate_alignment {
            if clip_end_tick == 0 || clip_end_tick > MAX_TIMELINE_TICKS {
                return Err(StrummingError::TickOutOfRange {
                    tick: clip_end_tick,
                    max_tick: MAX_TIMELINE_TICKS,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumPlan {
    pub direction_used: ResolvedStrumDirection,
    pub strum_index: usize,
    pub notes: Vec<StrummedNote>,
    pub max_delay_ticks: u64,
    pub chord_end_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StrummingError {
    EmptyNoteList,
    TooManyNotes {
        count: usize,
        max_count: usize,
    },
    PitchOutOfRange {
        pitch: u8,
    },
    VelocityOutOfRange {
        velocity: u8,
    },
    DurationZero {
        pitch: u8,
    },
    TickOutOfRange {
        tick: u64,
        max_tick: u64,
    },
    TickOverflow {
        pitch: u8,
    },
    SpreadOutOfRange {
        ticks: u64,
        max_ticks: u64,
    },
    InvalidCurveExponent {
        exponent: f64,
    },
    InvalidVelocityDecay {
        decay: f64,
    },
    ClipEndBeforeNoteStart {
        pitch: u8,
        start_tick: u64,
        clip_end_tick: u64,
    },
}

impl fmt::Display for StrummingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNoteList => write!(f, "扫弦音符列表不能为空"),
            Self::TooManyNotes { count, max_count } => {
                write!(
                    f,
                    "扫弦琴弦数量超出上限：当前 {count}，最大允许 {max_count}"
                )
            }
            Self::PitchOutOfRange { pitch } => {
                write!(f, "音高超出 MIDI 有效范围 0..=127：{pitch}")
            }
            Self::VelocityOutOfRange { velocity } => {
                write!(f, "力度超出 MIDI 有效范围 1..=127：{velocity}")
            }
            Self::DurationZero { pitch } => {
                write!(f, "音符时值不能为零：音高 {pitch}")
            }
            Self::TickOutOfRange { tick, max_tick } => {
                write!(f, "时间刻超出有效范围：{tick}，最大允许 {max_tick}")
            }
            Self::TickOverflow { pitch } => {
                write!(f, "扫弦时间计算发生整数溢出：音高 {pitch}")
            }
            Self::SpreadOutOfRange { ticks, max_ticks } => {
                write!(f, "扫弦展开时长超出上限：{ticks}，最大允许 {max_ticks}")
            }
            Self::InvalidCurveExponent { exponent } => {
                write!(f, "加速曲线指数无效，须位于 1.0..=6.0：{exponent}")
            }
            Self::InvalidVelocityDecay { decay } => {
                write!(f, "琴弦力度衰减系数无效，须位于 0.0..=1.0：{decay}")
            }
            Self::ClipEndBeforeNoteStart {
                pitch,
                start_tick,
                clip_end_tick,
            } => {
                write!(
                    f,
                    "片段结束刻早于扫弦起音刻：音高 {pitch}，起音 {start_tick}，结束 {clip_end_tick}"
                )
            }
        }
    }
}

impl std::error::Error for StrummingError {}

fn validate_input_notes(notes: &[StrumInputNote]) -> Result<(), StrummingError> {
    if notes.len() < MIN_STRINGS_PER_STRUM {
        return Err(StrummingError::EmptyNoteList);
    }
    if notes.len() > MAX_STRINGS_PER_STRUM {
        return Err(StrummingError::TooManyNotes {
            count: notes.len(),
            max_count: MAX_STRINGS_PER_STRUM,
        });
    }
    for note in notes {
        if note.pitch > MAX_MIDI_PITCH {
            return Err(StrummingError::PitchOutOfRange { pitch: note.pitch });
        }
        if !(MIN_NOTE_VELOCITY..=MAX_NOTE_VELOCITY).contains(&note.velocity) {
            return Err(StrummingError::VelocityOutOfRange {
                velocity: note.velocity,
            });
        }
        if note.duration_ticks < MIN_GATE_TICKS {
            return Err(StrummingError::DurationZero { pitch: note.pitch });
        }
        if note.start_tick > MAX_TIMELINE_TICKS {
            return Err(StrummingError::TickOutOfRange {
                tick: note.start_tick,
                max_tick: MAX_TIMELINE_TICKS,
            });
        }
        let end_tick = note
            .start_tick
            .checked_add(note.duration_ticks)
            .ok_or(StrummingError::TickOverflow { pitch: note.pitch })?;
        if end_tick > MAX_TIMELINE_TICKS {
            return Err(StrummingError::TickOutOfRange {
                tick: end_tick,
                max_tick: MAX_TIMELINE_TICKS,
            });
        }
    }
    Ok(())
}

fn compute_delay_ticks(
    order: usize,
    total_strings: usize,
    spread_ticks: u64,
    curve: StrumTimeCurve,
) -> u64 {
    if total_strings <= 1 || spread_ticks == 0 || order == 0 {
        return 0;
    }
    let last_index = (total_strings - 1) as f64;
    let progress = (order as f64) / last_index;
    let shaped = match curve {
        StrumTimeCurve::Linear => progress,
        StrumTimeCurve::Accelerating { exponent } => 1.0 - (1.0 - progress).powf(exponent),
    };
    let clamped = shaped.clamp(0.0, 1.0);
    (clamped * (spread_ticks as f64)).round() as u64
}

fn compute_string_velocity(
    base_velocity: u8,
    order: usize,
    decay_per_string: f64,
    min_velocity: u8,
) -> u8 {
    let attenuation = (1.0 - decay_per_string).powi(order as i32);
    let scaled = ((base_velocity as f64) * attenuation).round();
    let bounded = scaled.clamp(f64::from(min_velocity), f64::from(MAX_NOTE_VELOCITY));
    bounded as u8
}

pub fn build_strum_plan(
    notes: &[StrumInputNote],
    config: &StrumConfig,
    strum_index: usize,
) -> Result<StrumPlan, StrummingError> {
    config.validate()?;
    validate_input_notes(notes)?;

    let direction_used = config.resolve_direction(strum_index);
    let mut ordered = notes.to_vec();
    match direction_used {
        ResolvedStrumDirection::Down => {
            ordered.sort_by_key(|note| (note.pitch, note.start_tick));
        }
        ResolvedStrumDirection::Up => {
            ordered.sort_by_key(|note| (std::cmp::Reverse(note.pitch), note.start_tick));
        }
    }

    let total_strings = ordered.len();
    let mut latest_end_tick = 0_u64;
    for note in &ordered {
        let note_end = note
            .start_tick
            .checked_add(note.duration_ticks)
            .ok_or(StrummingError::TickOverflow { pitch: note.pitch })?;
        if note_end > latest_end_tick {
            latest_end_tick = note_end;
        }
    }

    let mut strummed = Vec::with_capacity(total_strings);
    let mut max_delay_ticks = 0_u64;
    let mut chord_end_tick = 0_u64;

    for (order, note) in ordered.iter().enumerate() {
        let delay_ticks =
            compute_delay_ticks(order, total_strings, config.spread_ticks, config.curve);
        let start_tick = note
            .start_tick
            .checked_add(delay_ticks)
            .ok_or(StrummingError::TickOverflow { pitch: note.pitch })?;
        if start_tick > MAX_TIMELINE_TICKS {
            return Err(StrummingError::TickOutOfRange {
                tick: start_tick,
                max_tick: MAX_TIMELINE_TICKS,
            });
        }

        let duration_ticks = match config.gate_alignment {
            GateAlignmentMode::PreserveDuration => note.duration_ticks,
            GateAlignmentMode::AlignToLatestNoteEnd => {
                if latest_end_tick > start_tick {
                    latest_end_tick - start_tick
                } else {
                    MIN_GATE_TICKS
                }
            }
            GateAlignmentMode::AlignToClipEnd { clip_end_tick } => {
                if clip_end_tick <= start_tick {
                    return Err(StrummingError::ClipEndBeforeNoteStart {
                        pitch: note.pitch,
                        start_tick,
                        clip_end_tick,
                    });
                }
                clip_end_tick - start_tick
            }
        };

        let end_tick = start_tick
            .checked_add(duration_ticks)
            .ok_or(StrummingError::TickOverflow { pitch: note.pitch })?;
        if end_tick > MAX_TIMELINE_TICKS {
            return Err(StrummingError::TickOutOfRange {
                tick: end_tick,
                max_tick: MAX_TIMELINE_TICKS,
            });
        }

        let velocity = compute_string_velocity(
            note.velocity,
            order,
            config.velocity_decay_per_string,
            config.min_velocity,
        );

        if delay_ticks > max_delay_ticks {
            max_delay_ticks = delay_ticks;
        }
        if end_tick > chord_end_tick {
            chord_end_tick = end_tick;
        }

        strummed.push(StrummedNote {
            pitch: note.pitch,
            velocity,
            start_tick,
            duration_ticks,
            string_order: order,
            delay_ticks,
        });
    }

    Ok(StrumPlan {
        direction_used,
        strum_index,
        notes: strummed,
        max_delay_ticks,
        chord_end_tick,
    })
}

pub fn build_strum_sequence(
    chords: &[Vec<StrumInputNote>],
    config: &StrumConfig,
) -> Result<Vec<StrumPlan>, StrummingError> {
    config.validate()?;
    let mut plans = Vec::with_capacity(chords.len());
    for (idx, chord) in chords.iter().enumerate() {
        plans.push(build_strum_plan(chord, config, idx)?);
    }
    Ok(plans)
}

#[cfg(test)]
mod tests;
