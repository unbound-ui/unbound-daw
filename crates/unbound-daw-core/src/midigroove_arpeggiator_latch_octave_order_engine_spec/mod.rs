use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ_BASE: u64 = 960;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 6;
const MIN_OCTAVE_OFFSET: i8 = -4;
const MAX_OCTAVE_OFFSET: i8 = 4;
const MAX_HELD_NOTES: usize = 64;
const MAX_EXPANDED_STEPS: usize = 512;
const MAX_PATTERN_STEPS: usize = 64;
const MAX_SCHEDULE_EVENTS: usize = 4096;
const MIN_GATE_BPS: u16 = 100;
const MAX_GATE_BPS: u16 = 20000;
const MIN_SWING_BPS: u16 = 5000;
const MAX_SWING_BPS: u16 = 7500;
const DEFAULT_GATE_BPS: u16 = 8000;
const DEFAULT_SWING_BPS: u16 = 5000;
const MAX_HUMANIZE_TICKS: u16 = 120;
const MAX_HUMANIZE_VELOCITY: u16 = 40;
const MAX_TRANSPOSE_SEMITONES: i16 = 48;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArpSpecError {
    InvalidPpq {
        actual: u32,
    },
    InvalidOctaveSpan {
        span: u8,
    },
    InvalidOctaveOffset {
        offset: i8,
    },
    InvalidOctaveRange {
        min_octave: i8,
        max_octave: i8,
    },
    InvalidNotePitch {
        pitch: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidRate {
        numerator: u32,
        denominator: u32,
    },
    InvalidGateBps {
        gate_bps: u16,
    },
    InvalidSwingBps {
        swing_bps: u16,
    },
    InvalidHumanizeTicks {
        ticks: u16,
    },
    InvalidHumanizeVelocity {
        velocity: u16,
    },
    InvalidTranspose {
        semitones: i16,
    },
    InvalidPatternLength {
        length: usize,
    },
    InvalidCustomOrder {
        detail: String,
    },
    InvalidBpmMilli {
        bpm_milli: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBarTicks {
        bar_ticks: u64,
    },
    EmptyInput {
        context: String,
    },
    CapacityExceeded {
        kind: String,
        current: usize,
        limit: usize,
    },
    ClockRegression {
        previous_tick: u64,
        current_tick: u64,
    },
    ArithmeticOverflow {
        context: String,
    },
    InvalidVelocityRamp {
        min_velocity: u8,
        max_velocity: u8,
    },
}

impl fmt::Display for ArpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(f, "时间精度基准无效：要求 960 PPQ，实际为 {actual}")
            }
            Self::InvalidOctaveSpan { span } => {
                write!(
                    f,
                    "八度跨度超出范围：{span}（允许范围 {MIN_OCTAVE_SPAN}..={MAX_OCTAVE_SPAN}）"
                )
            }
            Self::InvalidOctaveOffset { offset } => {
                write!(
                    f,
                    "起始八度偏移超出范围：{offset}（允许范围 {MIN_OCTAVE_OFFSET}..={MAX_OCTAVE_OFFSET}）"
                )
            }
            Self::InvalidOctaveRange {
                min_octave,
                max_octave,
            } => {
                write!(f, "八度范围非法：下界 {min_octave} 大于上界 {max_octave}")
            }
            Self::InvalidNotePitch { pitch } => {
                write!(f, "音高编号越界：{pitch}（允许范围 0..={MAX_MIDI_NOTE}）")
            }
            Self::InvalidVelocity { velocity } => {
                write!(
                    f,
                    "力度值越界：{velocity}（允许范围 0..={MAX_MIDI_VELOCITY}）"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道号越界：{channel}（允许范围 0..={MAX_MIDI_CHANNEL}）"
                )
            }
            Self::InvalidRate {
                numerator,
                denominator,
            } => {
                write!(f, "琶音速率比例非法：{numerator}/{denominator}")
            }
            Self::InvalidGateBps { gate_bps } => {
                write!(
                    f,
                    "门限时长比例越界：{gate_bps} 基点（允许范围 {MIN_GATE_BPS}..={MAX_GATE_BPS}）"
                )
            }
            Self::InvalidSwingBps { swing_bps } => {
                write!(
                    f,
                    "摇摆比例越界：{swing_bps} 基点（允许范围 {MIN_SWING_BPS}..={MAX_SWING_BPS}）"
                )
            }
            Self::InvalidHumanizeTicks { ticks } => {
                write!(
                    f,
                    "人性化时序抖动越界：{ticks} tick（上限 {MAX_HUMANIZE_TICKS}）"
                )
            }
            Self::InvalidHumanizeVelocity { velocity } => {
                write!(
                    f,
                    "人性化力度抖动越界：{velocity}（上限 {MAX_HUMANIZE_VELOCITY}）"
                )
            }
            Self::InvalidTranspose { semitones } => {
                write!(
                    f,
                    "移调半音数越界：{semitones}（允许范围 -{MAX_TRANSPOSE_SEMITONES}..={MAX_TRANSPOSE_SEMITONES}）"
                )
            }
            Self::InvalidPatternLength { length } => {
                write!(
                    f,
                    "步进型式长度非法：{length}（允许范围 1..={MAX_PATTERN_STEPS}）"
                )
            }
            Self::InvalidCustomOrder { detail } => {
                write!(f, "自定义音序非法：{detail}")
            }
            Self::InvalidBpmMilli { bpm_milli } => {
                write!(
                    f,
                    "速度值越界：{bpm_milli} 毫拍/分（允许范围 {MIN_BPM_MILLI}..={MAX_BPM_MILLI}）"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法：{sample_rate_hz} Hz")
            }
            Self::InvalidBarTicks { bar_ticks } => {
                write!(f, "小节长度非法：{bar_ticks} tick")
            }
            Self::EmptyInput { context } => {
                write!(f, "输入为空：{context}")
            }
            Self::CapacityExceeded {
                kind,
                current,
                limit,
            } => {
                write!(f, "{kind} 容量超出上限：当前 {current}，上限 {limit}")
            }
            Self::ClockRegression {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "时钟回退异常：上一时刻 {previous_tick} tick，当前 {current_tick} tick"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "整数运算溢出：{context}")
            }
            Self::InvalidVelocityRamp {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "力度渐变范围非法：最小值 {min_velocity} 大于最大值 {max_velocity}"
                )
            }
        }
    }
}

impl Error for ArpSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpRate {
    Whole,
    Half,
    Quarter,
    DottedQuarter,
    QuarterTriplet,
    Eighth,
    DottedEighth,
    EighthTriplet,
    Sixteenth,
    DottedSixteenth,
    SixteenthTriplet,
    ThirtySecond,
    Custom { numerator: u32, denominator: u32 },
}

impl ArpRate {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        if let Self::Custom {
            numerator,
            denominator,
        } = self
            && (*numerator == 0 || *denominator == 0 || *numerator > 64 || *denominator > 64)
        {
            return Err(ArpSpecError::InvalidRate {
                numerator: *numerator,
                denominator: *denominator,
            });
        }
        Ok(())
    }

    pub fn step_ticks(&self, ppq: u32) -> Result<u64, ArpSpecError> {
        if ppq == 0 || u64::from(ppq) != PPQ_BASE {
            return Err(ArpSpecError::InvalidPpq { actual: ppq });
        }
        self.validate()?;
        let (num, den): (u128, u128) = match self {
            Self::Whole => (4, 1),
            Self::Half => (2, 1),
            Self::Quarter => (1, 1),
            Self::DottedQuarter => (3, 2),
            Self::QuarterTriplet => (2, 3),
            Self::Eighth => (1, 2),
            Self::DottedEighth => (3, 4),
            Self::EighthTriplet => (1, 3),
            Self::Sixteenth => (1, 4),
            Self::DottedSixteenth => (3, 8),
            Self::SixteenthTriplet => (1, 6),
            Self::ThirtySecond => (1, 8),
            Self::Custom {
                numerator,
                denominator,
            } => (u128::from(*numerator), u128::from(*denominator)),
        };
        let numer = u128::from(PPQ_BASE).checked_mul(num).ok_or_else(|| {
            ArpSpecError::ArithmeticOverflow {
                context: String::from("计算琶音步长分子"),
            }
        })?;
        let rounded =
            numer
                .checked_add(den / 2)
                .ok_or_else(|| ArpSpecError::ArithmeticOverflow {
                    context: String::from("计算琶音步长舍入"),
                })?
                / den;
        let ticks = u64::try_from(rounded).map_err(|_| ArpSpecError::ArithmeticOverflow {
            context: String::from("转换琶音步长为 u64"),
        })?;
        if ticks == 0 {
            return Ok(1);
        }
        Ok(ticks)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatchMode {
    Off,
    Standard,
    AddOnly,
    MomentaryRetrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OctaveSpanMode {
    Up,
    Down,
    UpDownInclusive,
    UpDownExclusive,
    Alternating,
    MirrorOutward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OctaveOverflowPolicy {
    Clamp,
    Drop,
    FoldDown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArpOrderMode {
    Up,
    Down,
    UpDownInclusive,
    UpDownExclusive,
    DownUpInclusive,
    DownUpExclusive,
    AsPlayed,
    AsPlayedReverse,
    Converge,
    Diverge,
    ConvergeDiverge,
    PinkyUp,
    PinkyUpDown,
    ThumbUp,
    ThumbUpDown,
    Chord,
    RandomDeterministic,
    CustomIndices(Vec<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetriggerMode {
    FreeRun,
    ResetOnFirstNote,
    ResetOnBar,
    ResetOnEveryPress,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VelocityMode {
    AsPlayed,
    Fixed(u8),
    AccentPattern(Vec<u16>),
    RampUp { min_velocity: u8, max_velocity: u8 },
    RampDown { min_velocity: u8, max_velocity: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepAccent {
    Normal,
    Accent,
    Tie,
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpPatternStep {
    pub active: bool,
    pub accent: StepAccent,
    pub velocity_scale_bps: u16,
    pub gate_override_bps: Option<u16>,
    pub transpose_semitones: i8,
}

impl Default for ArpPatternStep {
    fn default() -> Self {
        Self {
            active: true,
            accent: StepAccent::Normal,
            velocity_scale_bps: 10000,
            gate_override_bps: None,
            transpose_semitones: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldNote {
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub press_order: u64,
    pub press_tick: u64,
    pub note_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpNoteStep {
    pub source_pitch: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub octave_index: i8,
    pub press_order: u64,
    pub source_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArpConfig {
    pub ppq: u32,
    pub rate: ArpRate,
    pub latch_mode: LatchMode,
    pub octave_span: u8,
    pub octave_offset: i8,
    pub octave_span_mode: OctaveSpanMode,
    pub octave_overflow_policy: OctaveOverflowPolicy,
    pub order_mode: ArpOrderMode,
    pub retrigger_mode: RetriggerMode,
    pub velocity_mode: VelocityMode,
    pub gate_bps: u16,
    pub swing_bps: u16,
    pub humanize_ticks: u16,
    pub humanize_velocity: u16,
    pub global_transpose: i16,
    pub seed: u64,
    pub pattern: Vec<ArpPatternStep>,
    pub accent_boost_bps: u16,
    pub chord_emit_all: bool,
}

impl Default for ArpConfig {
    fn default() -> Self {
        Self {
            ppq: PPQ_BASE as u32,
            rate: ArpRate::Sixteenth,
            latch_mode: LatchMode::Off,
            octave_span: 1,
            octave_offset: 0,
            octave_span_mode: OctaveSpanMode::Up,
            octave_overflow_policy: OctaveOverflowPolicy::Clamp,
            order_mode: ArpOrderMode::Up,
            retrigger_mode: RetriggerMode::ResetOnFirstNote,
            velocity_mode: VelocityMode::AsPlayed,
            gate_bps: DEFAULT_GATE_BPS,
            swing_bps: DEFAULT_SWING_BPS,
            humanize_ticks: 0,
            humanize_velocity: 0,
            global_transpose: 0,
            seed: 0x5EED_2027_0102_0122,
            pattern: Vec::new(),
            accent_boost_bps: 12000,
            chord_emit_all: false,
        }
    }
}

impl ArpConfig {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        if u64::from(self.ppq) != PPQ_BASE {
            return Err(ArpSpecError::InvalidPpq { actual: self.ppq });
        }
        self.rate.validate()?;
        if self.octave_span < MIN_OCTAVE_SPAN || self.octave_span > MAX_OCTAVE_SPAN {
            return Err(ArpSpecError::InvalidOctaveSpan {
                span: self.octave_span,
            });
        }
        if self.octave_offset < MIN_OCTAVE_OFFSET || self.octave_offset > MAX_OCTAVE_OFFSET {
            return Err(ArpSpecError::InvalidOctaveOffset {
                offset: self.octave_offset,
            });
        }
        if self.gate_bps < MIN_GATE_BPS || self.gate_bps > MAX_GATE_BPS {
            return Err(ArpSpecError::InvalidGateBps {
                gate_bps: self.gate_bps,
            });
        }
        if self.swing_bps < MIN_SWING_BPS || self.swing_bps > MAX_SWING_BPS {
            return Err(ArpSpecError::InvalidSwingBps {
                swing_bps: self.swing_bps,
            });
        }
        if self.humanize_ticks > MAX_HUMANIZE_TICKS {
            return Err(ArpSpecError::InvalidHumanizeTicks {
                ticks: self.humanize_ticks,
            });
        }
        if self.humanize_velocity > MAX_HUMANIZE_VELOCITY {
            return Err(ArpSpecError::InvalidHumanizeVelocity {
                velocity: self.humanize_velocity,
            });
        }
        if self.global_transpose < -MAX_TRANSPOSE_SEMITONES
            || self.global_transpose > MAX_TRANSPOSE_SEMITONES
        {
            return Err(ArpSpecError::InvalidTranspose {
                semitones: self.global_transpose,
            });
        }
        if let ArpOrderMode::CustomIndices(indices) = &self.order_mode {
            if indices.is_empty() {
                return Err(ArpSpecError::InvalidCustomOrder {
                    detail: String::from("索引列表不能为空"),
                });
            }
            if indices.len() > MAX_EXPANDED_STEPS {
                return Err(ArpSpecError::CapacityExceeded {
                    kind: String::from("自定义音序"),
                    current: indices.len(),
                    limit: MAX_EXPANDED_STEPS,
                });
            }
        }
        match &self.velocity_mode {
            VelocityMode::AsPlayed => {}
            VelocityMode::Fixed(v) => {
                if *v > MAX_MIDI_VELOCITY {
                    return Err(ArpSpecError::InvalidVelocity { velocity: *v });
                }
            }
            VelocityMode::AccentPattern(list) => {
                if list.is_empty() {
                    return Err(ArpSpecError::EmptyInput {
                        context: String::from("力度重音模板"),
                    });
                }
                if list.len() > MAX_PATTERN_STEPS {
                    return Err(ArpSpecError::InvalidPatternLength { length: list.len() });
                }
            }
            VelocityMode::RampUp {
                min_velocity,
                max_velocity,
            }
            | VelocityMode::RampDown {
                min_velocity,
                max_velocity,
            } => {
                if *max_velocity > MAX_MIDI_VELOCITY {
                    return Err(ArpSpecError::InvalidVelocity {
                        velocity: *max_velocity,
                    });
                }
                if *min_velocity > *max_velocity {
                    return Err(ArpSpecError::InvalidVelocityRamp {
                        min_velocity: *min_velocity,
                        max_velocity: *max_velocity,
                    });
                }
            }
        }
        if self.pattern.len() > MAX_PATTERN_STEPS {
            return Err(ArpSpecError::InvalidPatternLength {
                length: self.pattern.len(),
            });
        }
        for step in &self.pattern {
            if let Some(gate) = step.gate_override_bps
                && !(MIN_GATE_BPS..=MAX_GATE_BPS).contains(&gate)
            {
                return Err(ArpSpecError::InvalidGateBps { gate_bps: gate });
            }
            if i16::from(step.transpose_semitones) < -MAX_TRANSPOSE_SEMITONES
                || i16::from(step.transpose_semitones) > MAX_TRANSPOSE_SEMITONES
            {
                return Err(ArpSpecError::InvalidTranspose {
                    semitones: i16::from(step.transpose_semitones),
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatchEngine {
    mode: LatchMode,
    physical_held: BTreeMap<u8, HeldNote>,
    latched_pool: BTreeMap<u8, HeldNote>,
    sustain_down: bool,
    awaiting_fresh_chord: bool,
    next_press_order: u64,
    next_note_id: u64,
}

impl LatchEngine {
    pub fn new(mode: LatchMode) -> Self {
        Self {
            mode,
            physical_held: BTreeMap::new(),
            latched_pool: BTreeMap::new(),
            sustain_down: false,
            awaiting_fresh_chord: false,
            next_press_order: 1,
            next_note_id: 1,
        }
    }

    pub fn mode(&self) -> LatchMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: LatchMode) {
        self.mode = mode;
        if mode == LatchMode::Off {
            self.latched_pool = self.physical_held.clone();
            self.awaiting_fresh_chord = false;
        }
    }

    pub fn sustain_pedal(&mut self, down: bool) {
        self.sustain_down = down;
        if !down && self.mode == LatchMode::MomentaryRetrigger {
            let released: Vec<u8> = self
                .latched_pool
                .keys()
                .copied()
                .filter(|pitch| !self.physical_held.contains_key(pitch))
                .collect();
            for pitch in released {
                self.latched_pool.remove(&pitch);
            }
        }
    }

    pub fn is_sustain_down(&self) -> bool {
        self.sustain_down
    }

    pub fn clear_latch(&mut self) {
        self.latched_pool.clear();
        self.awaiting_fresh_chord = false;
    }

    pub fn reset(&mut self) {
        self.physical_held.clear();
        self.latched_pool.clear();
        self.sustain_down = false;
        self.awaiting_fresh_chord = false;
        self.next_press_order = 1;
        self.next_note_id = 1;
    }

    pub fn note_on(
        &mut self,
        pitch: u8,
        velocity: u8,
        channel: u8,
        tick: u64,
    ) -> Result<bool, ArpSpecError> {
        if pitch > MAX_MIDI_NOTE {
            return Err(ArpSpecError::InvalidNotePitch { pitch });
        }
        if velocity > MAX_MIDI_VELOCITY {
            return Err(ArpSpecError::InvalidVelocity { velocity });
        }
        if channel > MAX_MIDI_CHANNEL {
            return Err(ArpSpecError::InvalidChannel { channel });
        }
        if velocity == 0 {
            self.note_off(pitch, tick)?;
            return Ok(false);
        }
        let was_empty = self.active_count() == 0;
        if self.mode == LatchMode::Standard
            && self.physical_held.is_empty()
            && self.awaiting_fresh_chord
        {
            self.latched_pool.clear();
            self.awaiting_fresh_chord = false;
        }
        if !self.physical_held.contains_key(&pitch) && self.physical_held.len() >= MAX_HELD_NOTES {
            return Err(ArpSpecError::CapacityExceeded {
                kind: String::from("物理按键池"),
                current: self.physical_held.len(),
                limit: MAX_HELD_NOTES,
            });
        }
        if !self.latched_pool.contains_key(&pitch) && self.latched_pool.len() >= MAX_HELD_NOTES {
            return Err(ArpSpecError::CapacityExceeded {
                kind: String::from("锁存音符池"),
                current: self.latched_pool.len(),
                limit: MAX_HELD_NOTES,
            });
        }
        let note = HeldNote {
            pitch,
            velocity,
            channel,
            press_order: self.next_press_order,
            press_tick: tick,
            note_id: self.next_note_id,
        };
        self.next_press_order = self.next_press_order.saturating_add(1);
        self.next_note_id = self.next_note_id.saturating_add(1);
        self.physical_held.insert(pitch, note);
        self.latched_pool.insert(pitch, note);
        Ok(was_empty)
    }

    pub fn note_off(&mut self, pitch: u8, _tick: u64) -> Result<bool, ArpSpecError> {
        if pitch > MAX_MIDI_NOTE {
            return Err(ArpSpecError::InvalidNotePitch { pitch });
        }
        let removed = self.physical_held.remove(&pitch).is_some();
        match self.mode {
            LatchMode::Off => {
                if !self.sustain_down {
                    self.latched_pool.remove(&pitch);
                }
            }
            LatchMode::Standard => {
                if self.physical_held.is_empty() && !self.latched_pool.is_empty() {
                    self.awaiting_fresh_chord = true;
                }
            }
            LatchMode::AddOnly => {}
            LatchMode::MomentaryRetrigger => {
                if !self.sustain_down {
                    self.latched_pool.remove(&pitch);
                }
            }
        }
        Ok(removed)
    }

    pub fn active_count(&self) -> usize {
        self.latched_pool.len()
    }

    pub fn physical_count(&self) -> usize {
        self.physical_held.len()
    }

    pub fn is_latched(&self) -> bool {
        self.mode != LatchMode::Off
            && self.physical_held.is_empty()
            && !self.latched_pool.is_empty()
    }

    pub fn active_notes_sorted(&self) -> Vec<HeldNote> {
        self.latched_pool.values().copied().collect()
    }

    pub fn active_notes_as_played(&self) -> Vec<HeldNote> {
        let mut notes: Vec<HeldNote> = self.latched_pool.values().copied().collect();
        notes.sort_by_key(|note| (note.press_order, note.pitch));
        notes
    }
}

pub fn splitmix64(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn deterministic_unit_hash(seed: u64, stream_tag: u64, step_index: u64, extra: u64) -> u64 {
    let mixed =
        seed ^ stream_tag.rotate_left(17) ^ step_index.rotate_left(31) ^ extra.rotate_left(47);
    splitmix64(mixed)
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for byte in value.to_le_bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

fn fnv_update_u8(hash: u64, value: u8) -> u64 {
    let mut h = hash ^ u64::from(value);
    h = h.wrapping_mul(FNV_PRIME);
    h
}

pub fn build_octave_offsets(
    span: u8,
    base_offset: i8,
    span_mode: OctaveSpanMode,
) -> Result<Vec<i8>, ArpSpecError> {
    if !(MIN_OCTAVE_SPAN..=MAX_OCTAVE_SPAN).contains(&span) {
        return Err(ArpSpecError::InvalidOctaveSpan { span });
    }
    if !(MIN_OCTAVE_OFFSET..=MAX_OCTAVE_OFFSET).contains(&base_offset) {
        return Err(ArpSpecError::InvalidOctaveOffset {
            offset: base_offset,
        });
    }
    let mut ascending = Vec::with_capacity(usize::from(span));
    for idx in 0..span {
        let shifted = i16::from(base_offset) + i16::from(idx);
        let value = i8::try_from(shifted).map_err(|_| ArpSpecError::ArithmeticOverflow {
            context: String::from("计算八度偏移"),
        })?;
        ascending.push(value);
    }
    let result = match span_mode {
        OctaveSpanMode::Up => ascending,
        OctaveSpanMode::Down => {
            ascending.reverse();
            ascending
        }
        OctaveSpanMode::UpDownInclusive => {
            if ascending.len() <= 1 {
                ascending
            } else {
                let mut seq = ascending.clone();
                for value in ascending.into_iter().rev() {
                    seq.push(value);
                }
                seq
            }
        }
        OctaveSpanMode::UpDownExclusive => {
            if ascending.len() <= 2 {
                ascending
            } else {
                let mut seq = ascending.clone();
                for idx in (1..ascending.len() - 1).rev() {
                    seq.push(ascending[idx]);
                }
                seq
            }
        }
        OctaveSpanMode::Alternating => {
            let mut seq = Vec::with_capacity(ascending.len());
            let mut lo = 0usize;
            let mut hi = ascending.len();
            while lo < hi {
                seq.push(ascending[lo]);
                lo += 1;
                if lo < hi {
                    hi -= 1;
                    seq.push(ascending[hi]);
                }
            }
            seq
        }
        OctaveSpanMode::MirrorOutward => {
            let len = ascending.len();
            let mut seq = Vec::with_capacity(len);
            let center = len / 2;
            seq.push(ascending[center]);
            let mut step = 1usize;
            while seq.len() < len {
                if center + step < len {
                    seq.push(ascending[center + step]);
                }
                if let Some(left) = center.checked_sub(step) {
                    seq.push(ascending[left]);
                }
                step += 1;
            }
            seq
        }
    };
    Ok(result)
}

pub fn shift_pitch_with_policy(
    base_pitch: u8,
    semitone_delta: i16,
    policy: OctaveOverflowPolicy,
) -> Option<u8> {
    let mut shifted = i16::from(base_pitch) + semitone_delta;
    match policy {
        OctaveOverflowPolicy::Clamp => Some(shifted.clamp(0, i16::from(MAX_MIDI_NOTE)) as u8),
        OctaveOverflowPolicy::Drop => {
            if shifted < 0 || shifted > i16::from(MAX_MIDI_NOTE) {
                None
            } else {
                Some(shifted as u8)
            }
        }
        OctaveOverflowPolicy::FoldDown => {
            while shifted > i16::from(MAX_MIDI_NOTE) {
                shifted -= 12;
            }
            while shifted < 0 {
                shifted += 12;
            }
            Some(shifted as u8)
        }
    }
}

pub fn apply_order_mode(
    notes: &[HeldNote],
    mode: &ArpOrderMode,
    seed: u64,
    cycle_index: u64,
) -> Result<Vec<HeldNote>, ArpSpecError> {
    if notes.is_empty() {
        return Ok(Vec::new());
    }
    let mut sorted = notes.to_vec();
    sorted.sort_by_key(|note| (note.pitch, note.press_order));
    let mut as_played = notes.to_vec();
    as_played.sort_by_key(|note| (note.press_order, note.pitch));

    let ordered = match mode {
        ArpOrderMode::Up | ArpOrderMode::Chord => sorted,
        ArpOrderMode::Down => {
            sorted.reverse();
            sorted
        }
        ArpOrderMode::UpDownInclusive => {
            let mut seq = sorted.clone();
            if sorted.len() > 1 {
                for note in sorted.into_iter().rev() {
                    seq.push(note);
                }
            }
            seq
        }
        ArpOrderMode::UpDownExclusive => {
            let mut seq = sorted.clone();
            if sorted.len() > 2 {
                for idx in (1..sorted.len() - 1).rev() {
                    seq.push(sorted[idx]);
                }
            }
            seq
        }
        ArpOrderMode::DownUpInclusive => {
            sorted.reverse();
            let mut seq = sorted.clone();
            if sorted.len() > 1 {
                for note in sorted.into_iter().rev() {
                    seq.push(note);
                }
            }
            seq
        }
        ArpOrderMode::DownUpExclusive => {
            sorted.reverse();
            let mut seq = sorted.clone();
            if sorted.len() > 2 {
                for idx in (1..sorted.len() - 1).rev() {
                    seq.push(sorted[idx]);
                }
            }
            seq
        }
        ArpOrderMode::AsPlayed => as_played,
        ArpOrderMode::AsPlayedReverse => {
            as_played.reverse();
            as_played
        }
        ArpOrderMode::Converge => {
            let mut seq = Vec::with_capacity(sorted.len());
            let mut lo = 0usize;
            let mut hi = sorted.len();
            while lo < hi {
                seq.push(sorted[lo]);
                lo += 1;
                if lo < hi {
                    hi -= 1;
                    seq.push(sorted[hi]);
                }
            }
            seq
        }
        ArpOrderMode::Diverge => {
            let len = sorted.len();
            let mut seq = Vec::with_capacity(len);
            let center = (len - 1) / 2;
            seq.push(sorted[center]);
            let mut offset = 1usize;
            while seq.len() < len {
                if center + offset < len {
                    seq.push(sorted[center + offset]);
                }
                if let Some(left) = center.checked_sub(offset) {
                    seq.push(sorted[left]);
                }
                offset += 1;
            }
            seq
        }
        ArpOrderMode::ConvergeDiverge => {
            let mut converge = Vec::with_capacity(sorted.len());
            let mut lo = 0usize;
            let mut hi = sorted.len();
            while lo < hi {
                converge.push(sorted[lo]);
                lo += 1;
                if lo < hi {
                    hi -= 1;
                    converge.push(sorted[hi]);
                }
            }
            let mut seq = converge.clone();
            if converge.len() > 2 {
                for idx in (1..converge.len() - 1).rev() {
                    seq.push(converge[idx]);
                }
            }
            seq
        }
        ArpOrderMode::PinkyUp => {
            if sorted.len() <= 1 {
                sorted
            } else {
                let pinky = sorted[sorted.len() - 1];
                let mut seq = Vec::with_capacity((sorted.len() - 1) * 2);
                for note in &sorted[..sorted.len() - 1] {
                    seq.push(*note);
                    seq.push(pinky);
                }
                seq
            }
        }
        ArpOrderMode::PinkyUpDown => {
            if sorted.len() <= 1 {
                sorted
            } else {
                let pinky = sorted[sorted.len() - 1];
                let body = &sorted[..sorted.len() - 1];
                let mut seq = Vec::with_capacity(body.len() * 4);
                for note in body {
                    seq.push(*note);
                    seq.push(pinky);
                }
                if body.len() > 1 {
                    for idx in (0..body.len() - 1).rev() {
                        seq.push(body[idx]);
                        seq.push(pinky);
                    }
                }
                seq
            }
        }
        ArpOrderMode::ThumbUp => {
            if sorted.len() <= 1 {
                sorted
            } else {
                let thumb = sorted[0];
                let mut seq = Vec::with_capacity((sorted.len() - 1) * 2);
                for note in &sorted[1..] {
                    seq.push(thumb);
                    seq.push(*note);
                }
                seq
            }
        }
        ArpOrderMode::ThumbUpDown => {
            if sorted.len() <= 1 {
                sorted
            } else {
                let thumb = sorted[0];
                let body = &sorted[1..];
                let mut seq = Vec::with_capacity(body.len() * 4);
                for note in body {
                    seq.push(thumb);
                    seq.push(*note);
                }
                if body.len() > 1 {
                    for idx in (0..body.len() - 1).rev() {
                        seq.push(thumb);
                        seq.push(body[idx]);
                    }
                }
                seq
            }
        }
        ArpOrderMode::RandomDeterministic => {
            let mut seq = sorted;
            let len = seq.len();
            if len > 1 {
                for idx in (1..len).rev() {
                    let h = deterministic_unit_hash(seed, 0xA101, cycle_index, idx as u64);
                    let swap_idx = (h as usize) % (idx + 1);
                    seq.swap(idx, swap_idx);
                }
            }
            seq
        }
        ArpOrderMode::CustomIndices(indices) => {
            if indices.is_empty() {
                return Err(ArpSpecError::InvalidCustomOrder {
                    detail: String::from("索引列表不能为空"),
                });
            }
            let len = sorted.len();
            let mut seq = Vec::with_capacity(indices.len());
            for idx in indices {
                if *idx >= len {
                    return Err(ArpSpecError::InvalidCustomOrder {
                        detail: format!("索引 {idx} 超出当前音符数量 {len}"),
                    });
                }
                seq.push(sorted[*idx]);
            }
            seq
        }
    };
    if ordered.len() > MAX_EXPANDED_STEPS {
        return Err(ArpSpecError::CapacityExceeded {
            kind: String::from("音序展开序列"),
            current: ordered.len(),
            limit: MAX_EXPANDED_STEPS,
        });
    }
    Ok(ordered)
}

pub fn expand_notes_with_octaves(
    base_notes: &[HeldNote],
    config: &ArpConfig,
    cycle_index: u64,
) -> Result<Vec<ArpNoteStep>, ArpSpecError> {
    if base_notes.is_empty() {
        return Ok(Vec::new());
    }
    let ordered = apply_order_mode(base_notes, &config.order_mode, config.seed, cycle_index)?;
    let offsets = build_octave_offsets(
        config.octave_span,
        config.octave_offset,
        config.octave_span_mode,
    )?;
    let mut expanded = Vec::with_capacity(ordered.len().saturating_mul(offsets.len()));
    for octave in offsets {
        for (source_index, note) in ordered.iter().enumerate() {
            let delta = i16::from(octave)
                .checked_mul(12)
                .and_then(|v| v.checked_add(config.global_transpose))
                .ok_or_else(|| ArpSpecError::ArithmeticOverflow {
                    context: String::from("计算音符八度移调"),
                })?;
            if let Some(shifted_pitch) =
                shift_pitch_with_policy(note.pitch, delta, config.octave_overflow_policy)
            {
                if expanded.len() >= MAX_EXPANDED_STEPS {
                    return Err(ArpSpecError::CapacityExceeded {
                        kind: String::from("八度展开步骤"),
                        current: expanded.len() + 1,
                        limit: MAX_EXPANDED_STEPS,
                    });
                }
                expanded.push(ArpNoteStep {
                    source_pitch: note.pitch,
                    pitch: shifted_pitch,
                    velocity: note.velocity,
                    channel: note.channel,
                    octave_index: octave,
                    press_order: note.press_order,
                    source_index,
                });
            }
        }
    }
    Ok(expanded)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScheduledEventKind {
    NoteOn,
    NoteOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledArpEvent {
    pub tick: u64,
    pub kind: ScheduledEventKind,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub step_index: u64,
    pub octave_index: i8,
    pub source_pitch: u8,
    pub tied: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArpAuditReport {
    pub active_latched_notes: usize,
    pub sounding_notes: usize,
    pub total_events_emitted: u64,
    pub current_step_index: u64,
    pub last_tick: u64,
    pub fingerprint: u64,
    pub consistent: bool,
}

#[derive(Clone, Debug)]
pub struct ArpEngine {
    config: ArpConfig,
    latch: LatchEngine,
    next_step_tick: u64,
    step_index: u64,
    cycle_index: u64,
    last_tick: u64,
    total_events_emitted: u64,
    sounding_notes: BTreeMap<(u8, u8), u64>,
    pending_offs: BTreeMap<u64, BTreeSet<(u8, u8)>>,
    step_origin_tick: u64,
    last_bar_index: Option<u64>,
}

impl ArpEngine {
    pub fn new(config: ArpConfig) -> Result<Self, ArpSpecError> {
        config.validate()?;
        let latch = LatchEngine::new(config.latch_mode);
        Ok(Self {
            config,
            latch,
            next_step_tick: 0,
            step_index: 0,
            cycle_index: 0,
            last_tick: 0,
            total_events_emitted: 0,
            sounding_notes: BTreeMap::new(),
            pending_offs: BTreeMap::new(),
            step_origin_tick: 0,
            last_bar_index: None,
        })
    }

    pub fn config(&self) -> &ArpConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: ArpConfig) -> Result<(), ArpSpecError> {
        config.validate()?;
        self.latch.set_mode(config.latch_mode);
        self.config = config;
        Ok(())
    }

    pub fn latch(&self) -> &LatchEngine {
        &self.latch
    }

    pub fn set_sustain_pedal(&mut self, down: bool) {
        self.latch.sustain_pedal(down);
    }

    pub fn clear_latch(&mut self) {
        self.latch.clear_latch();
    }

    pub fn reset_transport(&mut self, start_tick: u64) {
        self.next_step_tick = start_tick;
        self.step_origin_tick = start_tick;
        self.step_index = 0;
        self.cycle_index = 0;
        self.last_tick = start_tick;
        self.last_bar_index = None;
    }

    pub fn note_on(
        &mut self,
        pitch: u8,
        velocity: u8,
        channel: u8,
        tick: u64,
    ) -> Result<(), ArpSpecError> {
        let was_empty = self.latch.note_on(pitch, velocity, channel, tick)?;
        match self.config.retrigger_mode {
            RetriggerMode::ResetOnFirstNote if was_empty => {
                self.step_index = 0;
                self.cycle_index = 0;
                self.step_origin_tick = tick;
                self.next_step_tick = tick;
            }
            RetriggerMode::ResetOnEveryPress if velocity > 0 => {
                self.step_index = 0;
                self.cycle_index = 0;
                self.step_origin_tick = tick;
                self.next_step_tick = tick;
            }
            _ => {}
        }
        Ok(())
    }

    pub fn note_off(&mut self, pitch: u8, tick: u64) -> Result<(), ArpSpecError> {
        self.latch.note_off(pitch, tick)?;
        Ok(())
    }

    pub fn all_notes_off(&mut self, tick: u64) -> Vec<ScheduledArpEvent> {
        let mut events = Vec::with_capacity(self.sounding_notes.len());
        let active: Vec<((u8, u8), u64)> =
            self.sounding_notes.iter().map(|(k, v)| (*k, *v)).collect();
        self.sounding_notes.clear();
        self.pending_offs.clear();
        for ((channel, pitch), step_index) in active {
            events.push(ScheduledArpEvent {
                tick,
                kind: ScheduledEventKind::NoteOff,
                pitch,
                velocity: 0,
                channel,
                step_index,
                octave_index: 0,
                source_pitch: pitch,
                tied: false,
            });
            self.total_events_emitted = self.total_events_emitted.saturating_add(1);
        }
        events
    }

    fn flush_pending_offs_until(&mut self, until_tick: u64, out: &mut Vec<ScheduledArpEvent>) {
        let due_ticks: Vec<u64> = self
            .pending_offs
            .range(..=until_tick)
            .map(|(tick, _)| *tick)
            .collect();
        for off_tick in due_ticks {
            if let Some(entries) = self.pending_offs.remove(&off_tick) {
                for (channel, pitch) in entries {
                    if let Some(step_index) = self.sounding_notes.remove(&(channel, pitch)) {
                        out.push(ScheduledArpEvent {
                            tick: off_tick,
                            kind: ScheduledEventKind::NoteOff,
                            pitch,
                            velocity: 0,
                            channel,
                            step_index,
                            octave_index: 0,
                            source_pitch: pitch,
                            tied: false,
                        });
                        self.total_events_emitted = self.total_events_emitted.saturating_add(1);
                    }
                }
            }
        }
    }

    fn compute_velocity(
        &self,
        base_velocity: u8,
        step_index: u64,
        sequence_len: usize,
        accent: StepAccent,
        pattern_scale_bps: u16,
    ) -> u8 {
        let raw = match &self.config.velocity_mode {
            VelocityMode::AsPlayed => u32::from(base_velocity),
            VelocityMode::Fixed(v) => u32::from(*v),
            VelocityMode::AccentPattern(list) => {
                let scale = u32::from(list[(step_index as usize) % list.len()]);
                (u32::from(base_velocity) * scale) / 10000
            }
            VelocityMode::RampUp {
                min_velocity,
                max_velocity,
            } => {
                if sequence_len <= 1 {
                    u32::from(*max_velocity)
                } else {
                    let pos = (step_index as usize) % sequence_len;
                    let span = u32::from(*max_velocity - *min_velocity);
                    u32::from(*min_velocity) + (span * pos as u32) / (sequence_len as u32 - 1)
                }
            }
            VelocityMode::RampDown {
                min_velocity,
                max_velocity,
            } => {
                if sequence_len <= 1 {
                    u32::from(*min_velocity)
                } else {
                    let pos = (step_index as usize) % sequence_len;
                    let span = u32::from(*max_velocity - *min_velocity);
                    u32::from(*max_velocity) - (span * pos as u32) / (sequence_len as u32 - 1)
                }
            }
        };
        let mut scaled = (raw * u32::from(pattern_scale_bps)) / 10000;
        if accent == StepAccent::Accent {
            scaled = (scaled * u32::from(self.config.accent_boost_bps)) / 10000;
        }
        let mut value = scaled.min(u32::from(MAX_MIDI_VELOCITY)) as i32;
        if self.config.humanize_velocity > 0 {
            let h = deterministic_unit_hash(self.config.seed, 0xB202, step_index, 1);
            let range = i32::from(self.config.humanize_velocity) * 2 + 1;
            let jitter = (h % (range as u64)) as i32 - i32::from(self.config.humanize_velocity);
            value += jitter;
        }
        value.clamp(1, i32::from(MAX_MIDI_VELOCITY)) as u8
    }

    pub fn process_block(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        bar_ticks: u64,
    ) -> Result<Vec<ScheduledArpEvent>, ArpSpecError> {
        if end_tick < start_tick {
            return Err(ArpSpecError::ClockRegression {
                previous_tick: start_tick,
                current_tick: end_tick,
            });
        }
        if start_tick < self.last_tick {
            return Err(ArpSpecError::ClockRegression {
                previous_tick: self.last_tick,
                current_tick: start_tick,
            });
        }
        if bar_ticks == 0 {
            return Err(ArpSpecError::InvalidBarTicks { bar_ticks });
        }
        let step_ticks = self.config.rate.step_ticks(self.config.ppq)?;
        let mut events = Vec::new();
        if self.next_step_tick < start_tick {
            let delta = start_tick - self.next_step_tick;
            let skip = delta.div_ceil(step_ticks);
            self.next_step_tick = self
                .next_step_tick
                .saturating_add(skip.saturating_mul(step_ticks));
        }

        let base_notes = self.latch.active_notes_sorted();
        if base_notes.is_empty() {
            self.flush_pending_offs_until(end_tick, &mut events);
            self.last_tick = end_tick;
            return Ok(events);
        }

        while self.next_step_tick < end_tick {
            let base_tick = self.next_step_tick;
            let current_bar = base_tick / bar_ticks;
            if self.config.retrigger_mode == RetriggerMode::ResetOnBar
                && self.last_bar_index != Some(current_bar)
            {
                if self.last_bar_index.is_some() {
                    self.step_index = 0;
                    self.cycle_index = 0;
                    self.step_origin_tick = base_tick;
                }
                self.last_bar_index = Some(current_bar);
            }

            let swing_offset = if self.step_index % 2 == 1 && self.config.swing_bps > MIN_SWING_BPS
            {
                let ratio = u128::from(self.config.swing_bps - MIN_SWING_BPS);
                ((u128::from(step_ticks) * ratio) / 5000) as u64
            } else {
                0
            };

            let humanize_offset = if self.config.humanize_ticks > 0 {
                let h = deterministic_unit_hash(self.config.seed, 0xC303, self.step_index, 0);
                let range = u64::from(self.config.humanize_ticks) * 2 + 1;
                let signed = (h % range) as i64 - i64::from(self.config.humanize_ticks);
                signed
            } else {
                0
            };

            let mut fire_tick =
                (base_tick.saturating_add(swing_offset)) as i128 + i128::from(humanize_offset);
            if fire_tick < i128::from(start_tick) {
                fire_tick = i128::from(start_tick);
            }
            let fire_tick = fire_tick as u64;

            self.flush_pending_offs_until(fire_tick, &mut events);

            let pattern_step = if self.config.pattern.is_empty() {
                ArpPatternStep::default()
            } else {
                self.config.pattern[(self.step_index as usize) % self.config.pattern.len()]
            };

            if pattern_step.active && pattern_step.accent != StepAccent::Rest {
                let expanded =
                    expand_notes_with_octaves(&base_notes, &self.config, self.cycle_index)?;
                if !expanded.is_empty() {
                    let gate_bps = pattern_step
                        .gate_override_bps
                        .unwrap_or(self.config.gate_bps);
                    let duration_ticks =
                        ((u128::from(step_ticks) * u128::from(gate_bps)) / 10000).max(1) as u64;
                    let off_tick = fire_tick.saturating_add(duration_ticks);
                    let tied = pattern_step.accent == StepAccent::Tie || gate_bps > 10000;

                    if self.config.chord_emit_all || self.config.order_mode == ArpOrderMode::Chord {
                        for item in &expanded {
                            let shifted = shift_pitch_with_policy(
                                item.pitch,
                                i16::from(pattern_step.transpose_semitones),
                                self.config.octave_overflow_policy,
                            );
                            if let Some(pitch) = shifted {
                                let vel = self.compute_velocity(
                                    item.velocity,
                                    self.step_index,
                                    expanded.len(),
                                    pattern_step.accent,
                                    pattern_step.velocity_scale_bps,
                                );
                                self.emit_note(
                                    fire_tick,
                                    off_tick,
                                    pitch,
                                    vel,
                                    item.channel,
                                    item.octave_index,
                                    item.source_pitch,
                                    tied,
                                    &mut events,
                                )?;
                            }
                        }
                    } else {
                        let idx = (self.step_index as usize) % expanded.len();
                        let item = expanded[idx];
                        let shifted = shift_pitch_with_policy(
                            item.pitch,
                            i16::from(pattern_step.transpose_semitones),
                            self.config.octave_overflow_policy,
                        );
                        if let Some(pitch) = shifted {
                            let vel = self.compute_velocity(
                                item.velocity,
                                self.step_index,
                                expanded.len(),
                                pattern_step.accent,
                                pattern_step.velocity_scale_bps,
                            );
                            self.emit_note(
                                fire_tick,
                                off_tick,
                                pitch,
                                vel,
                                item.channel,
                                item.octave_index,
                                item.source_pitch,
                                tied,
                                &mut events,
                            )?;
                        }
                        if idx + 1 == expanded.len() {
                            self.cycle_index = self.cycle_index.saturating_add(1);
                        }
                    }
                }
            }

            self.step_index = self.step_index.saturating_add(1);
            self.next_step_tick = self.next_step_tick.checked_add(step_ticks).ok_or_else(|| {
                ArpSpecError::ArithmeticOverflow {
                    context: String::from("推进下一琶音步时刻"),
                }
            })?;
        }

        self.flush_pending_offs_until(end_tick, &mut events);
        self.last_tick = end_tick;
        Ok(events)
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_note(
        &mut self,
        fire_tick: u64,
        off_tick: u64,
        pitch: u8,
        velocity: u8,
        channel: u8,
        octave_index: i8,
        source_pitch: u8,
        tied: bool,
        events: &mut Vec<ScheduledArpEvent>,
    ) -> Result<(), ArpSpecError> {
        if events.len() >= MAX_SCHEDULE_EVENTS {
            return Err(ArpSpecError::CapacityExceeded {
                kind: String::from("调度事件队列"),
                current: events.len() + 1,
                limit: MAX_SCHEDULE_EVENTS,
            });
        }
        if let Some(prev_step) = self.sounding_notes.remove(&(channel, pitch)) {
            events.push(ScheduledArpEvent {
                tick: fire_tick,
                kind: ScheduledEventKind::NoteOff,
                pitch,
                velocity: 0,
                channel,
                step_index: prev_step,
                octave_index,
                source_pitch,
                tied: false,
            });
            self.total_events_emitted = self.total_events_emitted.saturating_add(1);
        }
        events.push(ScheduledArpEvent {
            tick: fire_tick,
            kind: ScheduledEventKind::NoteOn,
            pitch,
            velocity,
            channel,
            step_index: self.step_index,
            octave_index,
            source_pitch,
            tied,
        });
        self.sounding_notes
            .insert((channel, pitch), self.step_index);
        self.pending_offs
            .entry(off_tick)
            .or_default()
            .insert((channel, pitch));
        self.total_events_emitted = self.total_events_emitted.saturating_add(1);
        Ok(())
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_update_u64(h, u64::from(self.config.ppq));
        h = fnv_update_u8(h, self.config.octave_span);
        h = fnv_update_u8(h, self.config.octave_offset as u8);
        h = fnv_update_u64(h, u64::from(self.config.gate_bps));
        h = fnv_update_u64(h, u64::from(self.config.swing_bps));
        h = fnv_update_u64(h, self.config.seed);
        h = fnv_update_u64(h, self.step_index);
        h = fnv_update_u64(h, self.cycle_index);
        h = fnv_update_u64(h, self.last_tick);
        h = fnv_update_u64(h, self.total_events_emitted);
        for note in self.latch.active_notes_sorted() {
            h = fnv_update_u8(h, note.pitch);
            h = fnv_update_u8(h, note.velocity);
            h = fnv_update_u8(h, note.channel);
            h = fnv_update_u64(h, note.press_order);
        }
        for ((channel, pitch), step) in &self.sounding_notes {
            h = fnv_update_u8(h, *channel);
            h = fnv_update_u8(h, *pitch);
            h = fnv_update_u64(h, *step);
        }
        h
    }

    pub fn audit_invariants(&self) -> Result<ArpAuditReport, ArpSpecError> {
        self.config.validate()?;
        let active_latched_notes = self.latch.active_count();
        let sounding_notes = self.sounding_notes.len();
        let consistent = active_latched_notes <= MAX_HELD_NOTES
            && sounding_notes <= MAX_EXPANDED_STEPS
            && self.next_step_tick >= self.step_origin_tick;
        Ok(ArpAuditReport {
            active_latched_notes,
            sounding_notes,
            total_events_emitted: self.total_events_emitted,
            current_step_index: self.step_index,
            last_tick: self.last_tick,
            fingerprint: self.fingerprint_fnv1a64(),
            consistent,
        })
    }
}

pub fn tick_to_sample_frame(
    tick: u64,
    bpm_milli: u32,
    sample_rate_hz: u32,
) -> Result<u64, ArpSpecError> {
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
        return Err(ArpSpecError::InvalidBpmMilli { bpm_milli });
    }
    if sample_rate_hz == 0 {
        return Err(ArpSpecError::InvalidSampleRate { sample_rate_hz });
    }
    let numerator = u128::from(tick)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(60_000))
        .ok_or_else(|| ArpSpecError::ArithmeticOverflow {
            context: String::from("换算采样帧分子"),
        })?;
    let denominator = u128::from(PPQ_BASE)
        .checked_mul(u128::from(bpm_milli))
        .ok_or_else(|| ArpSpecError::ArithmeticOverflow {
            context: String::from("换算采样帧分母"),
        })?;
    let rounded =
        numerator
            .checked_add(denominator / 2)
            .ok_or_else(|| ArpSpecError::ArithmeticOverflow {
                context: String::from("换算采样帧舍入"),
            })?
            / denominator;
    u64::try_from(rounded).map_err(|_| ArpSpecError::ArithmeticOverflow {
        context: String::from("转换采样帧为 u64"),
    })
}

#[cfg(test)]
mod tests;
