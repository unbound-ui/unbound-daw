use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ: u64 = 960;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_TAPS_LIMIT: u8 = 32;
const MAX_POLYPHONY_LIMIT: usize = 64;
const MIN_DECAY_PERMILLE: u16 = 1;
const MAX_DECAY_PERMILLE: u16 = 1000;
const MIN_DURATION_SCALE_PERMILLE: u16 = 100;
const MAX_DURATION_SCALE_PERMILLE: u16 = 2000;
const MIN_TRANSPOSE_STEP: i8 = -24;
const MAX_TRANSPOSE_STEP: i8 = 24;
const MIN_SWING_PERCENT: u8 = 50;
const MAX_SWING_PERCENT: u8 = 75;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteEchoError {
    InvalidVelocityDecay {
        permille: u16,
    },
    InvalidDurationScale {
        permille: u16,
    },
    InvalidFeedbackTaps {
        taps: u8,
        max_taps: u8,
    },
    InvalidMinVelocity {
        min_velocity: u8,
    },
    InvalidTransposeStep {
        semitones: i8,
        min_step: i8,
        max_step: i8,
    },
    InvalidPolyphonyLimit {
        limit: usize,
        max_limit: usize,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidNotePitch {
        pitch: u8,
    },
    InvalidNoteVelocity {
        velocity: u8,
    },
    InvalidNoteDuration {
        duration_ticks: u64,
    },
    InvalidSwingPercent {
        percent: u8,
    },
    InvalidBpmMilli {
        bpm_milli: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidCustomDivisionTicks {
        ticks: u64,
    },
    InvalidScaleMask {
        mask: u16,
    },
    TickOverflow,
    TooManyActiveVoices {
        active: usize,
        limit: usize,
    },
}

impl fmt::Display for NoteEchoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVelocityDecay { permille } => {
                write!(f, "力度衰减千分比无效：{}（允许范围 1..=1000）", permille)
            }
            Self::InvalidDurationScale { permille } => {
                write!(f, "时值缩放千分比无效：{}（允许范围 100..=2000）", permille)
            }
            Self::InvalidFeedbackTaps { taps, max_taps } => {
                write!(f, "回声反馈次数无效：{}（允许范围 0..={}）", taps, max_taps)
            }
            Self::InvalidMinVelocity { min_velocity } => {
                write!(f, "最小终止力度无效：{}（允许范围 1..=127）", min_velocity)
            }
            Self::InvalidTransposeStep {
                semitones,
                min_step,
                max_step,
            } => write!(
                f,
                "移调步长超出范围：{} 半音（允许范围 {}..={}）",
                semitones, min_step, max_step
            ),
            Self::InvalidPolyphonyLimit { limit, max_limit } => {
                write!(
                    f,
                    "最大复音上限无效：{}（允许范围 1..={}）",
                    limit, max_limit
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出范围：{}（允许范围 0..=15）", channel)
            }
            Self::InvalidNotePitch { pitch } => {
                write!(f, "MIDI 音高超出范围：{}（允许范围 0..=127）", pitch)
            }
            Self::InvalidNoteVelocity { velocity } => {
                write!(f, "MIDI 力度无效：{}（允许范围 1..=127）", velocity)
            }
            Self::InvalidNoteDuration { duration_ticks } => {
                write!(
                    f,
                    "MIDI 音符时值无效：{} ticks（必须大于 0）",
                    duration_ticks
                )
            }
            Self::InvalidSwingPercent { percent } => {
                write!(f, "摇摆比例超出范围：{}%（允许范围 50..=75）", percent)
            }
            Self::InvalidBpmMilli { bpm_milli } => {
                write!(
                    f,
                    "速度值无效：{} milli-BPM（允许范围 20000..=400000）",
                    bpm_milli
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{} Hz（允许范围 8000..=384000）",
                    sample_rate_hz
                )
            }
            Self::InvalidCustomDivisionTicks { ticks } => {
                write!(f, "自定义延迟网格无效：{} ticks（必须大于 0）", ticks)
            }
            Self::InvalidScaleMask { mask } => {
                write!(f, "音阶掩码无效：{}（必须至少包含一个音级）", mask)
            }
            Self::TickOverflow => write!(f, "延迟时间轴计算发生整数溢出"),
            Self::TooManyActiveVoices { active, limit } => {
                write!(f, "复音数已达防爆上限：当前 {}，上限 {}", active, limit)
            }
        }
    }
}

impl Error for NoteEchoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EchoDelayDivision {
    Half,
    DottedQuarter,
    Quarter,
    QuarterTriplet,
    DottedEighth,
    Eighth,
    EighthTriplet,
    DottedSixteenth,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    CustomTicks(u64),
}

impl EchoDelayDivision {
    pub fn base_ticks(self) -> Result<u64, NoteEchoError> {
        match self {
            Self::Half => Ok(PPQ * 2),
            Self::DottedQuarter => Ok(PPQ + PPQ / 2),
            Self::Quarter => Ok(PPQ),
            Self::QuarterTriplet => Ok((PPQ * 2) / 3),
            Self::DottedEighth => Ok((PPQ * 3) / 4),
            Self::Eighth => Ok(PPQ / 2),
            Self::EighthTriplet => Ok(PPQ / 3),
            Self::DottedSixteenth => Ok((PPQ * 3) / 8),
            Self::Sixteenth => Ok(PPQ / 4),
            Self::SixteenthTriplet => Ok(PPQ / 6),
            Self::ThirtySecond => Ok(PPQ / 8),
            Self::CustomTicks(ticks) => {
                if ticks == 0 {
                    Err(NoteEchoError::InvalidCustomDivisionTicks { ticks })
                } else {
                    Ok(ticks)
                }
            }
        }
    }

    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet | Self::EighthTriplet | Self::SixteenthTriplet
        )
    }

    pub fn to_milliseconds(self, bpm_milli: u32) -> Result<u64, NoteEchoError> {
        if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
            return Err(NoteEchoError::InvalidBpmMilli { bpm_milli });
        }
        let ticks = self.base_ticks()?;
        let numerator = u128::from(ticks) * 60_000_000_u128;
        let denominator = u128::from(PPQ) * u128::from(bpm_milli);
        let rounded = (numerator + denominator / 2) / denominator;
        u64::try_from(rounded).map_err(|_| NoteEchoError::TickOverflow)
    }

    pub fn to_samples(self, bpm_milli: u32, sample_rate_hz: u32) -> Result<u64, NoteEchoError> {
        if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
            return Err(NoteEchoError::InvalidBpmMilli { bpm_milli });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(NoteEchoError::InvalidSampleRate { sample_rate_hz });
        }
        let ticks = self.base_ticks()?;
        let numerator = u128::from(ticks) * 60_000_u128 * u128::from(sample_rate_hz);
        let denominator = u128::from(PPQ) * u128::from(bpm_milli);
        let rounded = (numerator + denominator / 2) / denominator;
        u64::try_from(rounded).map_err(|_| NoteEchoError::TickOverflow)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Half => "二分音符",
            Self::DottedQuarter => "附点四分音符",
            Self::Quarter => "四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::DottedEighth => "附点八分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::DottedSixteenth => "附点十六分音符",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
            Self::CustomTicks(_) => "自定义网格",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackDecayMode {
    Exponential,
    Linear,
    SoftFloor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchBoundaryPolicy {
    Clamp,
    DropOutOfRange,
    WrapOctave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolyphonyGuardPolicy {
    StealOldest,
    StealQuietest,
    RejectNew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransposeProgression {
    ConstantStep {
        semitones: i8,
    },
    Alternating {
        up_semitones: i8,
        down_semitones: i8,
    },
    PingPongOctave {
        step_semitones: i8,
        max_span: u8,
    },
    ScaleLocked {
        semitone_step: i8,
        scale_mask: u16,
        root_pc: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteEchoConfig {
    pub division: EchoDelayDivision,
    pub max_taps: u8,
    pub velocity_decay_permille: u16,
    pub duration_scale_permille: u16,
    pub min_velocity: u8,
    pub decay_mode: FeedbackDecayMode,
    pub transpose: TransposeProgression,
    pub pitch_boundary: PitchBoundaryPolicy,
    pub swing_percent: u8,
    pub gate_ticks_offset: i64,
    pub max_polyphony: usize,
    pub polyphony_policy: PolyphonyGuardPolicy,
    pub include_dry: bool,
    pub feedback_channel_offset: u8,
}

impl NoteEchoConfig {
    pub fn default_spec() -> Self {
        Self {
            division: EchoDelayDivision::DottedEighth,
            max_taps: 6,
            velocity_decay_permille: 650,
            duration_scale_permille: 900,
            min_velocity: 8,
            decay_mode: FeedbackDecayMode::Exponential,
            transpose: TransposeProgression::ConstantStep { semitones: 0 },
            pitch_boundary: PitchBoundaryPolicy::Clamp,
            swing_percent: 50,
            gate_ticks_offset: 0,
            max_polyphony: 24,
            polyphony_policy: PolyphonyGuardPolicy::StealQuietest,
            include_dry: true,
            feedback_channel_offset: 0,
        }
    }

    pub fn validate(&self) -> Result<(), NoteEchoError> {
        let _ = self.division.base_ticks()?;
        if self.max_taps > MAX_TAPS_LIMIT {
            return Err(NoteEchoError::InvalidFeedbackTaps {
                taps: self.max_taps,
                max_taps: MAX_TAPS_LIMIT,
            });
        }
        if !(MIN_DECAY_PERMILLE..=MAX_DECAY_PERMILLE).contains(&self.velocity_decay_permille) {
            return Err(NoteEchoError::InvalidVelocityDecay {
                permille: self.velocity_decay_permille,
            });
        }
        if !(MIN_DURATION_SCALE_PERMILLE..=MAX_DURATION_SCALE_PERMILLE)
            .contains(&self.duration_scale_permille)
        {
            return Err(NoteEchoError::InvalidDurationScale {
                permille: self.duration_scale_permille,
            });
        }
        if !(MIN_MIDI_VELOCITY..=MAX_MIDI_VELOCITY).contains(&self.min_velocity) {
            return Err(NoteEchoError::InvalidMinVelocity {
                min_velocity: self.min_velocity,
            });
        }
        match self.transpose {
            TransposeProgression::ConstantStep { semitones } => {
                if !(MIN_TRANSPOSE_STEP..=MAX_TRANSPOSE_STEP).contains(&semitones) {
                    return Err(NoteEchoError::InvalidTransposeStep {
                        semitones,
                        min_step: MIN_TRANSPOSE_STEP,
                        max_step: MAX_TRANSPOSE_STEP,
                    });
                }
            }
            TransposeProgression::Alternating {
                up_semitones,
                down_semitones,
            } => {
                if !(MIN_TRANSPOSE_STEP..=MAX_TRANSPOSE_STEP).contains(&up_semitones) {
                    return Err(NoteEchoError::InvalidTransposeStep {
                        semitones: up_semitones,
                        min_step: MIN_TRANSPOSE_STEP,
                        max_step: MAX_TRANSPOSE_STEP,
                    });
                }
                if !(MIN_TRANSPOSE_STEP..=MAX_TRANSPOSE_STEP).contains(&down_semitones) {
                    return Err(NoteEchoError::InvalidTransposeStep {
                        semitones: down_semitones,
                        min_step: MIN_TRANSPOSE_STEP,
                        max_step: MAX_TRANSPOSE_STEP,
                    });
                }
            }
            TransposeProgression::PingPongOctave {
                step_semitones,
                max_span: _,
            } => {
                if !(MIN_TRANSPOSE_STEP..=MAX_TRANSPOSE_STEP).contains(&step_semitones) {
                    return Err(NoteEchoError::InvalidTransposeStep {
                        semitones: step_semitones,
                        min_step: MIN_TRANSPOSE_STEP,
                        max_step: MAX_TRANSPOSE_STEP,
                    });
                }
            }
            TransposeProgression::ScaleLocked {
                semitone_step,
                scale_mask,
                root_pc: _,
            } => {
                if !(MIN_TRANSPOSE_STEP..=MAX_TRANSPOSE_STEP).contains(&semitone_step) {
                    return Err(NoteEchoError::InvalidTransposeStep {
                        semitones: semitone_step,
                        min_step: MIN_TRANSPOSE_STEP,
                        max_step: MAX_TRANSPOSE_STEP,
                    });
                }
                if (scale_mask & 0x0FFF) == 0 {
                    return Err(NoteEchoError::InvalidScaleMask { mask: scale_mask });
                }
            }
        }
        if !(MIN_SWING_PERCENT..=MAX_SWING_PERCENT).contains(&self.swing_percent) {
            return Err(NoteEchoError::InvalidSwingPercent {
                percent: self.swing_percent,
            });
        }
        if self.max_polyphony == 0 || self.max_polyphony > MAX_POLYPHONY_LIMIT {
            return Err(NoteEchoError::InvalidPolyphonyLimit {
                limit: self.max_polyphony,
                max_limit: MAX_POLYPHONY_LIMIT,
            });
        }
        if self.feedback_channel_offset > MAX_MIDI_CHANNEL {
            return Err(NoteEchoError::InvalidChannel {
                channel: self.feedback_channel_offset,
            });
        }
        Ok(())
    }

    pub fn tap_delay_ticks(&self, tap_index: u8) -> Result<u64, NoteEchoError> {
        if tap_index == 0 {
            return Ok(0);
        }
        let base = self.division.base_ticks()?;
        let raw_total = base
            .checked_mul(u64::from(tap_index))
            .ok_or(NoteEchoError::TickOverflow)?;
        let swung_total = if self.swing_percent > 50 && tap_index % 2 == 1 {
            let delta_percent = u64::from(self.swing_percent - 50);
            let swing_shift = (u128::from(base) * u128::from(delta_percent) + 50) / 100;
            let shift_u64 = u64::try_from(swing_shift).map_err(|_| NoteEchoError::TickOverflow)?;
            raw_total
                .checked_add(shift_u64)
                .ok_or(NoteEchoError::TickOverflow)?
        } else {
            raw_total
        };
        let adjusted = i128::from(swung_total) + i128::from(self.gate_ticks_offset);
        if adjusted < 0 {
            Ok(0)
        } else {
            u64::try_from(adjusted).map_err(|_| NoteEchoError::TickOverflow)
        }
    }

    pub fn tap_velocity(&self, base_velocity: u8, tap_index: u8) -> u8 {
        if tap_index == 0 {
            return base_velocity.clamp(MIN_MIDI_VELOCITY, MAX_MIDI_VELOCITY);
        }
        let decay = u128::from(self.velocity_decay_permille);
        match self.decay_mode {
            FeedbackDecayMode::Exponential => {
                let mut current = u128::from(base_velocity);
                let mut step = 0_u8;
                while step < tap_index {
                    current = (current * decay + 500) / 1000;
                    step += 1;
                }
                current.min(u128::from(MAX_MIDI_VELOCITY)) as u8
            }
            FeedbackDecayMode::Linear => {
                let drop_per_tap =
                    (u128::from(base_velocity) * (1000_u128.saturating_sub(decay)) + 500) / 1000;
                let total_drop = drop_per_tap.saturating_mul(u128::from(tap_index));
                u128::from(base_velocity).saturating_sub(total_drop) as u8
            }
            FeedbackDecayMode::SoftFloor => {
                let floor = u128::from(self.min_velocity);
                let base = u128::from(base_velocity);
                if base <= floor {
                    return 0;
                }
                let mut excess = base - floor;
                let mut step = 0_u8;
                while step < tap_index {
                    excess = (excess * decay + 500) / 1000;
                    step += 1;
                }
                if excess == 0 {
                    0
                } else {
                    (floor + excess).min(u128::from(MAX_MIDI_VELOCITY)) as u8
                }
            }
        }
    }

    pub fn tap_duration_ticks(&self, base_duration: u64, tap_index: u8) -> u64 {
        if tap_index == 0 {
            return base_duration.max(1);
        }
        let scale = u128::from(self.duration_scale_permille);
        let mut current = u128::from(base_duration.max(1));
        let mut step = 0_u8;
        while step < tap_index {
            current = (current * scale + 500) / 1000;
            if current == 0 {
                return 1;
            }
            if current > u128::from(u64::MAX) {
                return u64::MAX;
            }
            step += 1;
        }
        current.max(1) as u64
    }

    pub fn tap_pitch(&self, base_pitch: u8, tap_index: u8) -> Option<u8> {
        if tap_index == 0 {
            return Some(base_pitch.min(MAX_MIDI_PITCH));
        }
        let raw_pitch = i32::from(base_pitch) + self.cumulative_transpose_semitones(tap_index);
        let bounded = match self.pitch_boundary {
            PitchBoundaryPolicy::Clamp => Some(raw_pitch.clamp(0, i32::from(MAX_MIDI_PITCH)) as u8),
            PitchBoundaryPolicy::DropOutOfRange => {
                if (0..=i32::from(MAX_MIDI_PITCH)).contains(&raw_pitch) {
                    Some(raw_pitch as u8)
                } else {
                    None
                }
            }
            PitchBoundaryPolicy::WrapOctave => {
                let mut wrapped = raw_pitch;
                while wrapped < 0 {
                    wrapped += 12;
                }
                while wrapped > i32::from(MAX_MIDI_PITCH) {
                    wrapped -= 12;
                }
                Some(wrapped as u8)
            }
        }?;
        if let TransposeProgression::ScaleLocked {
            scale_mask,
            root_pc,
            ..
        } = self.transpose
        {
            Some(snap_pitch_to_scale(
                bounded,
                root_pc % 12,
                scale_mask & 0x0FFF,
            ))
        } else {
            Some(bounded)
        }
    }

    fn cumulative_transpose_semitones(&self, tap_index: u8) -> i32 {
        match self.transpose {
            TransposeProgression::ConstantStep { semitones } => {
                i32::from(semitones) * i32::from(tap_index)
            }
            TransposeProgression::Alternating {
                up_semitones,
                down_semitones,
            } => {
                if tap_index % 2 == 1 {
                    i32::from(up_semitones)
                } else {
                    i32::from(down_semitones)
                }
            }
            TransposeProgression::PingPongOctave {
                step_semitones,
                max_span,
            } => {
                let span = i32::from(max_span.max(1));
                let step = i32::from(step_semitones);
                if step == 0 {
                    return 0;
                }
                let mut offset = 0_i32;
                let mut direction = if step > 0 { 1_i32 } else { -1_i32 };
                let magnitude = step.abs();
                let mut i = 0_u8;
                while i < tap_index {
                    let candidate = offset + magnitude * direction;
                    if candidate > span || candidate < -span {
                        direction = -direction;
                        offset += magnitude * direction;
                        offset = offset.clamp(-span, span);
                    } else {
                        offset = candidate;
                    }
                    i += 1;
                }
                offset
            }
            TransposeProgression::ScaleLocked { semitone_step, .. } => {
                i32::from(semitone_step) * i32::from(tap_index)
            }
        }
    }
}

fn snap_pitch_to_scale(pitch: u8, root_pc: u8, scale_mask: u16) -> u8 {
    if scale_mask == 0 {
        return pitch;
    }
    let pc = (pitch % 12 + 12 - root_pc) % 12;
    if (scale_mask & (1_u16 << pc)) != 0 {
        return pitch;
    }
    let mut distance = 1_i32;
    while distance <= 6 {
        let up = i32::from(pitch) + distance;
        if up <= i32::from(MAX_MIDI_PITCH) {
            let up_pc = ((up as u8) % 12 + 12 - root_pc) % 12;
            if (scale_mask & (1_u16 << up_pc)) != 0 {
                return up as u8;
            }
        }
        let down = i32::from(pitch) - distance;
        if down >= 0 {
            let down_pc = ((down as u8) % 12 + 12 - root_pc) % 12;
            if (scale_mask & (1_u16 << down_pc)) != 0 {
                return down as u8;
            }
        }
        distance += 1;
    }
    pitch
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub event_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub source_id: u64,
    pub tap_index: u8,
    pub is_dry: bool,
}

impl MidiNoteEvent {
    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn overlaps_tick(&self, tick: u64) -> bool {
        self.start_tick <= tick && tick < self.end_tick()
    }

    pub fn validate(&self) -> Result<(), NoteEchoError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(NoteEchoError::InvalidChannel {
                channel: self.channel,
            });
        }
        if self.pitch > MAX_MIDI_PITCH {
            return Err(NoteEchoError::InvalidNotePitch { pitch: self.pitch });
        }
        if !(MIN_MIDI_VELOCITY..=MAX_MIDI_VELOCITY).contains(&self.velocity) {
            return Err(NoteEchoError::InvalidNoteVelocity {
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(NoteEchoError::InvalidNoteDuration {
                duration_ticks: self.duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EchoRenderStats {
    pub dry_count: usize,
    pub echo_count: usize,
    pub dropped_velocity_count: usize,
    pub dropped_pitch_count: usize,
    pub dropped_polyphony_count: usize,
    pub stolen_voice_count: usize,
    pub peak_polyphony: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EchoRenderResult {
    pub events: Vec<MidiNoteEvent>,
    pub stats: EchoRenderStats,
}

#[derive(Debug, Clone)]
pub struct NoteEchoEngine {
    config: NoteEchoConfig,
    active_voices: BTreeMap<u64, MidiNoteEvent>,
    next_event_id: u64,
}

impl NoteEchoEngine {
    pub fn new(config: NoteEchoConfig) -> Result<Self, NoteEchoError> {
        config.validate()?;
        Ok(Self {
            config,
            active_voices: BTreeMap::new(),
            next_event_id: 1,
        })
    }

    pub fn config(&self) -> &NoteEchoConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.active_voices.clear();
        self.next_event_id = 1;
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn active_pitch_set(&self) -> BTreeSet<(u8, u8)> {
        let mut set = BTreeSet::new();
        for voice in self.active_voices.values() {
            set.insert((voice.channel, voice.pitch));
        }
        set
    }

    pub fn channel_voice_counts(&self) -> BTreeMap<u8, usize> {
        let mut counts = BTreeMap::new();
        for voice in self.active_voices.values() {
            let entry = counts.entry(voice.channel).or_insert(0);
            *entry += 1;
        }
        counts
    }

    pub fn prune_finished_at(&mut self, tick: u64) -> usize {
        let mut finished_ids = Vec::new();
        for (id, voice) in &self.active_voices {
            if voice.end_tick() <= tick {
                finished_ids.push(*id);
            }
        }
        let removed = finished_ids.len();
        for id in finished_ids {
            self.active_voices.remove(&id);
        }
        removed
    }

    pub fn process_notes(
        &mut self,
        notes: &[MidiNoteEvent],
    ) -> Result<EchoRenderResult, NoteEchoError> {
        self.config.validate()?;
        let mut candidates = Vec::new();
        let mut stats = EchoRenderStats::default();

        for note in notes {
            note.validate()?;
            if self.config.include_dry {
                candidates.push(MidiNoteEvent {
                    event_id: 0,
                    channel: note.channel,
                    pitch: note.pitch,
                    velocity: note.velocity,
                    start_tick: note.start_tick,
                    duration_ticks: note.duration_ticks,
                    source_id: note.event_id,
                    tap_index: 0,
                    is_dry: true,
                });
            }

            let mut tap = 1_u8;
            while tap <= self.config.max_taps {
                let velocity = self.config.tap_velocity(note.velocity, tap);
                if velocity < self.config.min_velocity {
                    stats.dropped_velocity_count += 1;
                    break;
                }
                let pitch = match self.config.tap_pitch(note.pitch, tap) {
                    Some(p) => p,
                    None => {
                        stats.dropped_pitch_count += 1;
                        tap += 1;
                        continue;
                    }
                };
                let delay = self.config.tap_delay_ticks(tap)?;
                let start_tick = note
                    .start_tick
                    .checked_add(delay)
                    .ok_or(NoteEchoError::TickOverflow)?;
                let duration_ticks = self.config.tap_duration_ticks(note.duration_ticks, tap);
                let channel = if self.config.feedback_channel_offset == 0 {
                    note.channel
                } else {
                    (note.channel + self.config.feedback_channel_offset) % 16
                };

                candidates.push(MidiNoteEvent {
                    event_id: 0,
                    channel,
                    pitch,
                    velocity,
                    start_tick,
                    duration_ticks,
                    source_id: note.event_id,
                    tap_index: tap,
                    is_dry: false,
                });
                tap += 1;
            }
        }

        candidates.sort_by_key(|ev| (ev.start_tick, ev.tap_index, ev.source_id, ev.pitch));

        let mut accepted: BTreeMap<u64, MidiNoteEvent> = BTreeMap::new();
        for mut candidate in candidates {
            self.prune_finished_at(candidate.start_tick);
            if self.active_voices.len() >= self.config.max_polyphony {
                match self.config.polyphony_policy {
                    PolyphonyGuardPolicy::RejectNew => {
                        stats.dropped_polyphony_count += 1;
                        continue;
                    }
                    PolyphonyGuardPolicy::StealOldest => {
                        if let Some(victim_id) = self.find_oldest_voice_id() {
                            self.active_voices.remove(&victim_id);
                            if accepted.remove(&victim_id).is_some() {
                                stats.stolen_voice_count += 1;
                            }
                        } else {
                            return Err(NoteEchoError::TooManyActiveVoices {
                                active: self.active_voices.len(),
                                limit: self.config.max_polyphony,
                            });
                        }
                    }
                    PolyphonyGuardPolicy::StealQuietest => {
                        if let Some(victim_id) = self.find_quietest_voice_id() {
                            self.active_voices.remove(&victim_id);
                            if accepted.remove(&victim_id).is_some() {
                                stats.stolen_voice_count += 1;
                            }
                        } else {
                            return Err(NoteEchoError::TooManyActiveVoices {
                                active: self.active_voices.len(),
                                limit: self.config.max_polyphony,
                            });
                        }
                    }
                }
            }

            let id = self.next_event_id;
            self.next_event_id = self.next_event_id.saturating_add(1);
            candidate.event_id = id;
            self.active_voices.insert(id, candidate);
            accepted.insert(id, candidate);
            if self.active_voices.len() > stats.peak_polyphony {
                stats.peak_polyphony = self.active_voices.len();
            }
        }

        let mut events: Vec<MidiNoteEvent> = accepted.into_values().collect();
        events.sort_by_key(|ev| (ev.start_tick, ev.tap_index, ev.event_id));
        for ev in &events {
            if ev.is_dry {
                stats.dry_count += 1;
            } else {
                stats.echo_count += 1;
            }
        }

        Ok(EchoRenderResult { events, stats })
    }

    fn find_oldest_voice_id(&self) -> Option<u64> {
        let mut best: Option<(u64, u64)> = None;
        for (id, voice) in &self.active_voices {
            match best {
                None => best = Some((voice.start_tick, *id)),
                Some((best_start, best_id)) => {
                    if (voice.start_tick, *id) < (best_start, best_id) {
                        best = Some((voice.start_tick, *id));
                    }
                }
            }
        }
        best.map(|(_, id)| id)
    }

    fn find_quietest_voice_id(&self) -> Option<u64> {
        let mut best: Option<(u8, u64, u64)> = None;
        for (id, voice) in &self.active_voices {
            match best {
                None => best = Some((voice.velocity, voice.start_tick, *id)),
                Some((best_vel, best_start, best_id)) => {
                    if (voice.velocity, voice.start_tick, *id) < (best_vel, best_start, best_id) {
                        best = Some((voice.velocity, voice.start_tick, *id));
                    }
                }
            }
        }
        best.map(|(_, _, id)| id)
    }
}

pub fn render_note_echo_sequence(
    notes: &[MidiNoteEvent],
    config: &NoteEchoConfig,
) -> Result<EchoRenderResult, NoteEchoError> {
    let mut engine = NoteEchoEngine::new(config.clone())?;
    engine.process_notes(notes)
}

pub fn compute_peak_polyphony(events: &[MidiNoteEvent]) -> usize {
    let mut deltas: BTreeMap<u64, i64> = BTreeMap::new();
    for ev in events {
        let start = deltas.entry(ev.start_tick).or_insert(0);
        *start += 1;
        let end = deltas.entry(ev.end_tick()).or_insert(0);
        *end -= 1;
    }
    let mut active = 0_i64;
    let mut peak = 0_i64;
    for delta in deltas.values() {
        active += *delta;
        if active > peak {
            peak = active;
        }
    }
    peak.max(0) as usize
}

#[cfg(test)]
mod tests;
