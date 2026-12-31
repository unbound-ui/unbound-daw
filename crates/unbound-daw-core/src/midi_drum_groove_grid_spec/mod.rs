use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const PPQ: u64 = 960;
pub const QUARTER_TICKS: u64 = PPQ;
pub const EIGHTH_TICKS: u64 = PPQ / 2;
pub const SIXTEENTH_TICKS: u64 = PPQ / 4;
pub const THIRTY_SECOND_TICKS: u64 = PPQ / 8;

pub const MIN_SWING_PERCENT: f64 = 50.0;
pub const MAX_SWING_PERCENT: f64 = 75.0;
pub const STRAIGHT_SWING_PERCENT: f64 = 50.0;

pub const MIN_OFFSET_TICKS: i32 = -240;
pub const MAX_OFFSET_TICKS: i32 = 240;
pub const MAX_PROBABILITY_BPS: u16 = 10_000;
pub const MAX_MIDI_VELOCITY: u8 = 127;
pub const MAX_MIDI_NOTE: u8 = 127;

pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumGrooveError {
    InvalidStepCount { actual: usize },
    StepOutOfBounds { step_index: u8, total_steps: u8 },
    SwingOutOfRange { swing_permille: i32 },
    OffsetOutOfRange { offset_ticks: i32, limit_ticks: i32 },
    InvalidVelocity { velocity: u8 },
    InvalidGhostVelocityRange { min_velocity: u8, max_velocity: u8 },
    ProbabilityOutOfRange { probability_bps: u16 },
    InvalidAccentDelta { accent_delta: i16 },
    InvalidMidiNote { midi_note: u8 },
    InvalidBarCount { bars: u32 },
    InvalidPpq { ppq: u32 },
    EmptyLaneLabel,
    TickOverflow,
    DuplicateStepHit { step_index: u8, midi_note: u8 },
}

impl fmt::Display for DrumGrooveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStepCount { actual } => {
                write!(f, "步进数量无效：仅支持 16 或 32 步，当前为 {actual} 步")
            }
            Self::StepOutOfBounds {
                step_index,
                total_steps,
            } => write!(
                f,
                "步进索引越界：索引 {step_index} 超出总步数 {total_steps} 范围"
            ),
            Self::SwingOutOfRange { swing_permille } => write!(
                f,
                "摇摆系数越界：当前 {swing_permille}‰，合法范围为 500‰ 至 750‰"
            ),
            Self::OffsetOutOfRange {
                offset_ticks,
                limit_ticks,
            } => write!(
                f,
                "乐器微时序偏移越界：当前 {offset_ticks} tick，合法范围为 ±{limit_ticks} tick"
            ),
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值无效：当前 {velocity}，合法范围为 1 至 127")
            }
            Self::InvalidGhostVelocityRange {
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "幽灵音力度区间无效：最小值 {min_velocity} 与最大值 {max_velocity} 不满足 1 <= min <= max <= 127"
            ),
            Self::ProbabilityOutOfRange { probability_bps } => write!(
                f,
                "概率值越界：当前 {probability_bps} bps，合法范围为 0 至 10000 bps"
            ),
            Self::InvalidAccentDelta { accent_delta } => write!(
                f,
                "重音力度增量无效：当前 {accent_delta}，合法范围为 -64 至 64"
            ),
            Self::InvalidMidiNote { midi_note } => {
                write!(
                    f,
                    "鼓组 MIDI 音高无效：当前 {midi_note}，合法范围为 0 至 127"
                )
            }
            Self::InvalidBarCount { bars } => {
                write!(f, "小节数量无效：当前 {bars}，必须大于 0")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "时间基准 PPQ 无效：当前 {ppq}，合法范围为 1 至 9600")
            }
            Self::EmptyLaneLabel => write!(f, "乐器轨名称不能为空或仅包含空白字符"),
            Self::TickOverflow => write!(f, "计算所得 MIDI tick 发生整数溢出"),
            Self::DuplicateStepHit {
                step_index,
                midi_note,
            } => write!(
                f,
                "存在重复触发事件：音高 {midi_note} 在步进 {step_index} 被重复定义"
            ),
        }
    }
}

impl Error for DrumGrooveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridStepCount {
    Steps16 = 16,
    Steps32 = 32,
}

impl GridStepCount {
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Steps16 => 16,
            Self::Steps32 => 32,
        }
    }

    pub const fn as_usize(self) -> usize {
        self.as_u8() as usize
    }

    pub const fn step_ticks(self) -> u64 {
        match self {
            Self::Steps16 => SIXTEENTH_TICKS,
            Self::Steps32 => THIRTY_SECOND_TICKS,
        }
    }

    pub fn from_usize(value: usize) -> Result<Self, DrumGrooveError> {
        match value {
            16 => Ok(Self::Steps16),
            32 => Ok(Self::Steps32),
            actual => Err(DrumGrooveError::InvalidStepCount { actual }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumVoice {
    Kick,
    Snare,
    SideStick,
    Clap,
    ClosedHat,
    PedalHat,
    OpenHat,
    LowTom,
    MidTom,
    HighTom,
    Ride,
    Crash,
    Percussion,
    Custom(u8),
}

impl DrumVoice {
    pub const fn midi_note(self) -> u8 {
        match self {
            Self::Kick => 36,
            Self::SideStick => 37,
            Self::Snare => 38,
            Self::Clap => 39,
            Self::LowTom => 41,
            Self::ClosedHat => 42,
            Self::PedalHat => 44,
            Self::MidTom => 45,
            Self::OpenHat => 46,
            Self::HighTom => 48,
            Self::Crash => 49,
            Self::Ride => 51,
            Self::Percussion => 56,
            Self::Custom(note) => note,
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::SideStick => "敲边",
            Self::Snare => "军鼓",
            Self::Clap => "拍手",
            Self::ClosedHat => "闭踩镲",
            Self::PedalHat => "脚踩镲",
            Self::OpenHat => "开踩镲",
            Self::LowTom => "低音桶鼓",
            Self::MidTom => "中音桶鼓",
            Self::HighTom => "高音桶鼓",
            Self::Crash => "吊镲",
            Self::Ride => "叮叮镲",
            Self::Percussion => "打击乐",
            Self::Custom(_) => "自定义鼓件",
        }
    }

    pub fn validate(self) -> Result<(), DrumGrooveError> {
        let note = self.midi_note();
        if note > MAX_MIDI_NOTE {
            return Err(DrumGrooveError::InvalidMidiNote { midi_note: note });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentLevel {
    Normal,
    Accent,
    StrongAccent,
}

impl AccentLevel {
    pub const fn default_velocity_delta(self) -> i16 {
        match self {
            Self::Normal => 0,
            Self::Accent => 14,
            Self::StrongAccent => 26,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumStepCell {
    pub step_index: u8,
    pub velocity: u8,
    pub accent: AccentLevel,
    pub probability_bps: u16,
    pub is_ghost: bool,
    pub local_offset_ticks: i16,
}

impl DrumStepCell {
    pub const fn primary(step_index: u8, velocity: u8, accent: AccentLevel) -> Self {
        Self {
            step_index,
            velocity,
            accent,
            probability_bps: MAX_PROBABILITY_BPS,
            is_ghost: false,
            local_offset_ticks: 0,
        }
    }

    pub const fn ghost(step_index: u8, velocity: u8, probability_bps: u16) -> Self {
        Self {
            step_index,
            velocity,
            accent: AccentLevel::Normal,
            probability_bps,
            is_ghost: true,
            local_offset_ticks: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumLaneSpec {
    pub label: String,
    pub voice: DrumVoice,
    pub timing_offset_ticks: i32,
    pub accent_boost: i16,
    pub swing_sensitivity_bps: u16,
    pub ghost_probability_bps: u16,
    pub ghost_min_velocity: u8,
    pub ghost_max_velocity: u8,
    pub steps: Vec<DrumStepCell>,
}

impl DrumLaneSpec {
    pub fn new(label: impl Into<String>, voice: DrumVoice) -> Self {
        Self {
            label: label.into(),
            voice,
            timing_offset_ticks: 0,
            accent_boost: 0,
            swing_sensitivity_bps: MAX_PROBABILITY_BPS,
            ghost_probability_bps: 0,
            ghost_min_velocity: 18,
            ghost_max_velocity: 42,
            steps: Vec::new(),
        }
    }

    pub fn validate(&self, grid: GridStepCount) -> Result<(), DrumGrooveError> {
        if self.label.trim().is_empty() {
            return Err(DrumGrooveError::EmptyLaneLabel);
        }
        self.voice.validate()?;
        if self.timing_offset_ticks < MIN_OFFSET_TICKS
            || self.timing_offset_ticks > MAX_OFFSET_TICKS
        {
            return Err(DrumGrooveError::OffsetOutOfRange {
                offset_ticks: self.timing_offset_ticks,
                limit_ticks: MAX_OFFSET_TICKS,
            });
        }
        if !(-64..=64).contains(&self.accent_boost) {
            return Err(DrumGrooveError::InvalidAccentDelta {
                accent_delta: self.accent_boost,
            });
        }
        if self.swing_sensitivity_bps > MAX_PROBABILITY_BPS {
            return Err(DrumGrooveError::ProbabilityOutOfRange {
                probability_bps: self.swing_sensitivity_bps,
            });
        }
        if self.ghost_probability_bps > MAX_PROBABILITY_BPS {
            return Err(DrumGrooveError::ProbabilityOutOfRange {
                probability_bps: self.ghost_probability_bps,
            });
        }
        if self.ghost_min_velocity == 0
            || self.ghost_max_velocity == 0
            || self.ghost_max_velocity > MAX_MIDI_VELOCITY
            || self.ghost_min_velocity > self.ghost_max_velocity
        {
            return Err(DrumGrooveError::InvalidGhostVelocityRange {
                min_velocity: self.ghost_min_velocity,
                max_velocity: self.ghost_max_velocity,
            });
        }

        let total_steps = grid.as_u8();
        let midi_note = self.voice.midi_note();
        let mut seen = BTreeMap::new();
        for cell in &self.steps {
            if cell.step_index >= total_steps {
                return Err(DrumGrooveError::StepOutOfBounds {
                    step_index: cell.step_index,
                    total_steps,
                });
            }
            if cell.velocity == 0 || cell.velocity > MAX_MIDI_VELOCITY {
                return Err(DrumGrooveError::InvalidVelocity {
                    velocity: cell.velocity,
                });
            }
            if cell.probability_bps > MAX_PROBABILITY_BPS {
                return Err(DrumGrooveError::ProbabilityOutOfRange {
                    probability_bps: cell.probability_bps,
                });
            }
            let local_i32 = i32::from(cell.local_offset_ticks);
            if !(MIN_OFFSET_TICKS..=MAX_OFFSET_TICKS).contains(&local_i32) {
                return Err(DrumGrooveError::OffsetOutOfRange {
                    offset_ticks: local_i32,
                    limit_ticks: MAX_OFFSET_TICKS,
                });
            }
            if seen.insert((cell.step_index, midi_note), ()).is_some() {
                return Err(DrumGrooveError::DuplicateStepHit {
                    step_index: cell.step_index,
                    midi_note,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumGrooveGridSpec {
    pub name: String,
    pub grid: GridStepCount,
    pub swing_permille: i32,
    pub seed: u64,
    pub velocity_jitter: u8,
    pub timing_jitter_ticks: u16,
    pub lanes: Vec<DrumLaneSpec>,
}

impl DrumGrooveGridSpec {
    pub fn new(
        name: impl Into<String>,
        grid: GridStepCount,
        swing_permille: i32,
        seed: u64,
    ) -> Self {
        Self {
            name: name.into(),
            grid,
            swing_permille,
            seed,
            velocity_jitter: 0,
            timing_jitter_ticks: 0,
            lanes: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), DrumGrooveError> {
        if !(500..=750).contains(&self.swing_permille) {
            return Err(DrumGrooveError::SwingOutOfRange {
                swing_permille: self.swing_permille,
            });
        }
        if i32::from(self.timing_jitter_ticks) > MAX_OFFSET_TICKS {
            return Err(DrumGrooveError::OffsetOutOfRange {
                offset_ticks: i32::from(self.timing_jitter_ticks),
                limit_ticks: MAX_OFFSET_TICKS,
            });
        }
        for lane in &self.lanes {
            lane.validate(self.grid)?;
        }
        Ok(())
    }

    pub fn swing_percent(&self) -> f64 {
        f64::from(self.swing_permille) / 10.0
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_update_bytes(h, self.name.as_bytes());
        h = fnv1a_update_u64(h, self.grid.as_u8() as u64);
        h = fnv1a_update_u64(h, self.swing_permille as u32 as u64);
        h = fnv1a_update_u64(h, self.seed);
        h = fnv1a_update_u64(h, u64::from(self.velocity_jitter));
        h = fnv1a_update_u64(h, u64::from(self.timing_jitter_ticks));
        for lane in &self.lanes {
            h = fnv1a_update_bytes(h, lane.label.as_bytes());
            h = fnv1a_update_u64(h, u64::from(lane.voice.midi_note()));
            h = fnv1a_update_u64(h, lane.timing_offset_ticks as u32 as u64);
            h = fnv1a_update_u64(h, lane.accent_boost as i32 as u32 as u64);
            h = fnv1a_update_u64(h, u64::from(lane.swing_sensitivity_bps));
            h = fnv1a_update_u64(h, u64::from(lane.ghost_probability_bps));
            h = fnv1a_update_u64(h, u64::from(lane.ghost_min_velocity));
            h = fnv1a_update_u64(h, u64::from(lane.ghost_max_velocity));
            for cell in &lane.steps {
                h = fnv1a_update_u64(h, u64::from(cell.step_index));
                h = fnv1a_update_u64(h, u64::from(cell.velocity));
                h = fnv1a_update_u64(h, u64::from(cell.probability_bps));
                h = fnv1a_update_u64(h, if cell.is_ghost { 1 } else { 0 });
                h = fnv1a_update_u64(h, cell.local_offset_ticks as i32 as u32 as u64);
            }
        }
        splitmix64(h)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDrumHit {
    pub bar_index: u32,
    pub step_index: u8,
    pub tick: u64,
    pub voice: DrumVoice,
    pub midi_note: u8,
    pub velocity: u8,
    pub is_ghost: bool,
    pub swing_shift_ticks: i32,
    pub deterministic_roll: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveResolutionSummary {
    pub bars: u32,
    pub total_hits: usize,
    pub primary_hits: usize,
    pub ghost_hits: usize,
    pub skipped_hits: usize,
    pub max_swing_shift_ticks: i32,
    pub per_voice_counts: BTreeMap<u8, usize>,
}

pub fn fnv1a_hash64(bytes: &[u8]) -> u64 {
    fnv1a_update_bytes(FNV1A_OFFSET_BASIS, bytes)
}

pub const fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
        idx += 1;
    }
    hash
}

pub const fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

pub const fn splitmix64(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn derive_event_hash(
    seed: u64,
    bar_index: u32,
    step_index: u8,
    midi_note: u8,
    domain_tag: u64,
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update_u64(h, seed);
    h = fnv1a_update_u64(h, u64::from(bar_index));
    h = fnv1a_update_u64(h, u64::from(step_index));
    h = fnv1a_update_u64(h, u64::from(midi_note));
    h = fnv1a_update_u64(h, domain_tag);
    splitmix64(h)
}

pub fn normalize_tick_to_ppq(raw_tick: i64, source_ppq: u32) -> Result<i64, DrumGrooveError> {
    if source_ppq == 0 || source_ppq > 9600 {
        return Err(DrumGrooveError::InvalidPpq { ppq: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(PPQ);
    let denominator = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    };
    i64::try_from(rounded).map_err(|_| DrumGrooveError::TickOverflow)
}

pub fn sixteenth_swing_offset_ticks(
    step_index: u8,
    grid: GridStepCount,
    swing_permille: i32,
    sensitivity_bps: u16,
) -> Result<i32, DrumGrooveError> {
    if !(500..=750).contains(&swing_permille) {
        return Err(DrumGrooveError::SwingOutOfRange { swing_permille });
    }
    if sensitivity_bps > MAX_PROBABILITY_BPS {
        return Err(DrumGrooveError::ProbabilityOutOfRange {
            probability_bps: sensitivity_bps,
        });
    }
    if step_index >= grid.as_u8() {
        return Err(DrumGrooveError::StepOutOfBounds {
            step_index,
            total_steps: grid.as_u8(),
        });
    }

    let is_offbeat_sixteenth = match grid {
        GridStepCount::Steps16 => step_index % 2 == 1,
        GridStepCount::Steps32 => (step_index / 2) % 2 == 1,
    };
    if !is_offbeat_sixteenth {
        return Ok(0);
    }

    let extra_permille = i64::from(swing_permille - 500);
    let raw_delay = (EIGHTH_TICKS as i64) * extra_permille / 1000;
    let scaled = raw_delay * i64::from(sensitivity_bps) / i64::from(MAX_PROBABILITY_BPS);
    Ok(scaled as i32)
}

pub fn map_ghost_velocity(
    hash: u64,
    min_velocity: u8,
    max_velocity: u8,
) -> Result<u8, DrumGrooveError> {
    if min_velocity == 0
        || max_velocity == 0
        || max_velocity > MAX_MIDI_VELOCITY
        || min_velocity > max_velocity
    {
        return Err(DrumGrooveError::InvalidGhostVelocityRange {
            min_velocity,
            max_velocity,
        });
    }
    let span = u64::from(max_velocity - min_velocity) + 1;
    Ok(min_velocity + (hash % span) as u8)
}

fn clamp_velocity(value: i32) -> u8 {
    value.clamp(1, i32::from(MAX_MIDI_VELOCITY)) as u8
}

fn signed_jitter(hash: u64, max_abs: i32) -> i32 {
    if max_abs <= 0 {
        return 0;
    }
    let span = (max_abs as u64) * 2 + 1;
    (hash % span) as i32 - max_abs
}

pub fn resolve_groove_grid(
    spec: &DrumGrooveGridSpec,
    bars: u32,
) -> Result<(Vec<ResolvedDrumHit>, GrooveResolutionSummary), DrumGrooveError> {
    if bars == 0 {
        return Err(DrumGrooveError::InvalidBarCount { bars });
    }
    spec.validate()?;

    let bar_ticks = u64::from(spec.grid.as_u8())
        .checked_mul(spec.grid.step_ticks())
        .ok_or(DrumGrooveError::TickOverflow)?;
    let step_ticks = spec.grid.step_ticks();

    let mut hits = Vec::new();
    let mut per_voice_counts = BTreeMap::new();
    let mut primary_hits = 0usize;
    let mut ghost_hits = 0usize;
    let mut skipped_hits = 0usize;
    let mut max_swing_shift_ticks = 0i32;

    for bar_index in 0..bars {
        let bar_start = u64::from(bar_index)
            .checked_mul(bar_ticks)
            .ok_or(DrumGrooveError::TickOverflow)?;

        for lane in &spec.lanes {
            let midi_note = lane.voice.midi_note();
            let mut explicit_steps = BTreeMap::new();

            for cell in &lane.steps {
                explicit_steps.insert(cell.step_index, cell);

                let prob_hash =
                    derive_event_hash(spec.seed, bar_index, cell.step_index, midi_note, 1);
                let roll = (prob_hash % u64::from(MAX_PROBABILITY_BPS)) as u16;
                if roll >= cell.probability_bps {
                    skipped_hits += 1;
                    continue;
                }

                let swing_shift = sixteenth_swing_offset_ticks(
                    cell.step_index,
                    spec.grid,
                    spec.swing_permille,
                    lane.swing_sensitivity_bps,
                )?;
                if swing_shift.abs() > max_swing_shift_ticks {
                    max_swing_shift_ticks = swing_shift.abs();
                }

                let time_hash =
                    derive_event_hash(spec.seed, bar_index, cell.step_index, midi_note, 2);
                let vel_hash =
                    derive_event_hash(spec.seed, bar_index, cell.step_index, midi_note, 3);

                let time_jitter = signed_jitter(time_hash, i32::from(spec.timing_jitter_ticks));
                let vel_jitter = signed_jitter(vel_hash, i32::from(spec.velocity_jitter));

                let base_tick = bar_start
                    .checked_add(u64::from(cell.step_index) * step_ticks)
                    .ok_or(DrumGrooveError::TickOverflow)?;
                let total_offset = i64::from(swing_shift)
                    + i64::from(lane.timing_offset_ticks)
                    + i64::from(cell.local_offset_ticks)
                    + i64::from(time_jitter);
                let final_tick_signed = i128::from(base_tick) + i128::from(total_offset);
                let final_tick = if final_tick_signed < 0 {
                    0
                } else {
                    u64::try_from(final_tick_signed).map_err(|_| DrumGrooveError::TickOverflow)?
                };

                let accent_delta = match cell.accent {
                    AccentLevel::Normal => 0,
                    AccentLevel::Accent => {
                        i32::from(cell.accent.default_velocity_delta())
                            + i32::from(lane.accent_boost)
                    }
                    AccentLevel::StrongAccent => {
                        i32::from(cell.accent.default_velocity_delta())
                            + i32::from(lane.accent_boost)
                    }
                };
                let velocity = if cell.is_ghost {
                    clamp_velocity(i32::from(cell.velocity) + vel_jitter)
                } else {
                    clamp_velocity(i32::from(cell.velocity) + accent_delta + vel_jitter)
                };

                if cell.is_ghost {
                    ghost_hits += 1;
                } else {
                    primary_hits += 1;
                }
                *per_voice_counts.entry(midi_note).or_insert(0) += 1;

                hits.push(ResolvedDrumHit {
                    bar_index,
                    step_index: cell.step_index,
                    tick: final_tick,
                    voice: lane.voice,
                    midi_note,
                    velocity,
                    is_ghost: cell.is_ghost,
                    swing_shift_ticks: swing_shift,
                    deterministic_roll: roll,
                });
            }

            if lane.ghost_probability_bps > 0 {
                for step_index in 0..spec.grid.as_u8() {
                    if explicit_steps.contains_key(&step_index) {
                        continue;
                    }
                    let ghost_roll_hash =
                        derive_event_hash(spec.seed, bar_index, step_index, midi_note, 11);
                    let roll = (ghost_roll_hash % u64::from(MAX_PROBABILITY_BPS)) as u16;
                    if roll >= lane.ghost_probability_bps {
                        continue;
                    }

                    let swing_shift = sixteenth_swing_offset_ticks(
                        step_index,
                        spec.grid,
                        spec.swing_permille,
                        lane.swing_sensitivity_bps,
                    )?;
                    if swing_shift.abs() > max_swing_shift_ticks {
                        max_swing_shift_ticks = swing_shift.abs();
                    }

                    let ghost_vel_hash =
                        derive_event_hash(spec.seed, bar_index, step_index, midi_note, 12);
                    let ghost_time_hash =
                        derive_event_hash(spec.seed, bar_index, step_index, midi_note, 13);

                    let velocity = map_ghost_velocity(
                        ghost_vel_hash,
                        lane.ghost_min_velocity,
                        lane.ghost_max_velocity,
                    )?;
                    let time_jitter =
                        signed_jitter(ghost_time_hash, i32::from(spec.timing_jitter_ticks));

                    let base_tick = bar_start
                        .checked_add(u64::from(step_index) * step_ticks)
                        .ok_or(DrumGrooveError::TickOverflow)?;
                    let total_offset = i64::from(swing_shift)
                        + i64::from(lane.timing_offset_ticks)
                        + i64::from(time_jitter);
                    let final_tick_signed = i128::from(base_tick) + i128::from(total_offset);
                    let final_tick = if final_tick_signed < 0 {
                        0
                    } else {
                        u64::try_from(final_tick_signed)
                            .map_err(|_| DrumGrooveError::TickOverflow)?
                    };

                    ghost_hits += 1;
                    *per_voice_counts.entry(midi_note).or_insert(0) += 1;

                    hits.push(ResolvedDrumHit {
                        bar_index,
                        step_index,
                        tick: final_tick,
                        voice: lane.voice,
                        midi_note,
                        velocity,
                        is_ghost: true,
                        swing_shift_ticks: swing_shift,
                        deterministic_roll: roll,
                    });
                }
            }
        }
    }

    hits.sort_by_key(|hit| (hit.tick, hit.midi_note, hit.is_ghost, hit.step_index));

    let summary = GrooveResolutionSummary {
        bars,
        total_hits: hits.len(),
        primary_hits,
        ghost_hits,
        skipped_hits,
        max_swing_shift_ticks,
        per_voice_counts,
    };
    Ok((hits, summary))
}

pub fn preset_classic_swing_16th(seed: u64) -> DrumGrooveGridSpec {
    let mut spec = DrumGrooveGridSpec::new("经典十六分摇摆", GridStepCount::Steps16, 580, seed);
    spec.velocity_jitter = 4;
    spec.timing_jitter_ticks = 3;

    let mut kick = DrumLaneSpec::new("底鼓", DrumVoice::Kick);
    kick.swing_sensitivity_bps = 4_000;
    kick.steps = vec![
        DrumStepCell::primary(0, 108, AccentLevel::StrongAccent),
        DrumStepCell::primary(6, 92, AccentLevel::Normal),
        DrumStepCell::primary(8, 104, AccentLevel::Accent),
        DrumStepCell::primary(14, 88, AccentLevel::Normal),
    ];

    let mut snare = DrumLaneSpec::new("军鼓", DrumVoice::Snare);
    snare.timing_offset_ticks = 12;
    snare.accent_boost = 6;
    snare.ghost_probability_bps = 2_800;
    snare.ghost_min_velocity = 22;
    snare.ghost_max_velocity = 44;
    snare.steps = vec![
        DrumStepCell::primary(4, 102, AccentLevel::Accent),
        DrumStepCell::primary(12, 106, AccentLevel::StrongAccent),
    ];

    let mut hat = DrumLaneSpec::new("闭踩镲", DrumVoice::ClosedHat);
    hat.timing_offset_ticks = -4;
    hat.swing_sensitivity_bps = 10_000;
    hat.steps = (0..16)
        .map(|s| {
            let accent = if s % 4 == 0 {
                AccentLevel::Accent
            } else {
                AccentLevel::Normal
            };
            let vel = if s % 2 == 0 { 88 } else { 64 };
            DrumStepCell::primary(s, vel, accent)
        })
        .collect();

    spec.lanes = vec![kick, snare, hat];
    spec
}

pub fn preset_funk_ghost_32nd(seed: u64) -> DrumGrooveGridSpec {
    let mut spec = DrumGrooveGridSpec::new("放克三十二分幽灵音", GridStepCount::Steps32, 620, seed);
    spec.velocity_jitter = 3;
    spec.timing_jitter_ticks = 2;

    let mut kick = DrumLaneSpec::new("底鼓", DrumVoice::Kick);
    kick.swing_sensitivity_bps = 5_000;
    kick.steps = vec![
        DrumStepCell::primary(0, 110, AccentLevel::StrongAccent),
        DrumStepCell::primary(14, 86, AccentLevel::Normal),
        DrumStepCell::primary(16, 102, AccentLevel::Accent),
        DrumStepCell::primary(22, 90, AccentLevel::Normal),
    ];

    let mut snare = DrumLaneSpec::new("军鼓", DrumVoice::Snare);
    snare.timing_offset_ticks = 10;
    snare.ghost_probability_bps = 3_500;
    snare.ghost_min_velocity = 20;
    snare.ghost_max_velocity = 40;
    snare.steps = vec![
        DrumStepCell::primary(8, 104, AccentLevel::Accent),
        DrumStepCell::ghost(11, 30, 8_500),
        DrumStepCell::primary(24, 108, AccentLevel::StrongAccent),
        DrumStepCell::ghost(27, 28, 8_000),
    ];

    spec.lanes = vec![kick, snare];
    spec
}

#[cfg(test)]
mod tests;
