use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_STEPS: usize = 1;
const MAX_STEPS: usize = 64;
const MAX_BPS: u16 = 10_000;
const MAX_OFFSET_BPS: i16 = 5_000;
const MIN_OFFSET_BPS: i16 = -5_000;
const MAX_GATE_BPS: u16 = 40_000;
const MAX_VELOCITY: u8 = 127;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolyrhythmSpecError {
    EmptyTrackList,
    InvalidTrackId {
        track_id: String,
    },
    TrackIdMismatch {
        key: String,
        track_id: String,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidStepCount {
        track_id: String,
        step_count: usize,
    },
    InvalidStepDivision {
        track_id: String,
        numerator: u32,
        denominator: u32,
    },
    StepDurationTooSmall {
        track_id: String,
        ppq: u32,
    },
    InvalidStepIndex {
        track_id: String,
        step_index: usize,
        step_count: usize,
    },
    InvalidProbabilityBps {
        track_id: String,
        step_index: usize,
        probability_bps: u16,
    },
    InvalidConditionalRatio {
        track_id: String,
        step_index: usize,
        iteration: u16,
        period: u16,
    },
    InvalidMicroOffsetBps {
        track_id: String,
        step_index: usize,
        micro_offset_bps: i16,
    },
    InvalidGateBps {
        track_id: String,
        step_index: usize,
        gate_bps: u16,
    },
    InvalidVelocity {
        track_id: String,
        step_index: usize,
        velocity: u8,
    },
    InvalidNote {
        track_id: String,
        step_index: usize,
        note: u8,
    },
    InvalidChannel {
        track_id: String,
        channel: u8,
    },
    InvalidResetBars {
        track_id: String,
        bars: u32,
    },
    InvalidEvaluationRange {
        start_tick: i64,
        end_tick: i64,
    },
    MasterLoopOverflow,
}

impl fmt::Display for PolyrhythmSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackList => write!(f, "步进音序器轨道列表不能为空"),
            Self::InvalidTrackId { track_id } => {
                write!(f, "轨道标识非法或为空: {track_id}")
            }
            Self::TrackIdMismatch { key, track_id } => {
                write!(f, "轨道映射键 {key} 与轨道标识 {track_id} 不一致")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符 tick 数非法: {ppq}，必须大于 0")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号非法: {numerator}/{denominator}")
            }
            Self::InvalidStepCount {
                track_id,
                step_count,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 步数非法: {step_count}，允许范围为 {MIN_STEPS}..={MAX_STEPS}"
                )
            }
            Self::InvalidStepDivision {
                track_id,
                numerator,
                denominator,
            } => {
                write!(f, "轨道 {track_id} 步进分频非法: {numerator}/{denominator}")
            }
            Self::StepDurationTooSmall { track_id, ppq } => {
                write!(f, "轨道 {track_id} 在 PPQ={ppq} 下单步时长不足 1 tick")
            }
            Self::InvalidStepIndex {
                track_id,
                step_index,
                step_count,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 步进索引越界: {step_index}，当前步数为 {step_count}"
                )
            }
            Self::InvalidProbabilityBps {
                track_id,
                step_index,
                probability_bps,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 第 {step_index} 步概率门限非法: {probability_bps}，允许范围为 0..={MAX_BPS}"
                )
            }
            Self::InvalidConditionalRatio {
                track_id,
                step_index,
                iteration,
                period,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 第 {step_index} 步条件循环非法: {iteration}:{period}，需满足周期 >= 1 且 1 <= 触发次序 <= 周期"
                )
            }
            Self::InvalidMicroOffsetBps {
                track_id,
                step_index,
                micro_offset_bps,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 第 {step_index} 步微偏移非法: {micro_offset_bps}，允许范围为 {MIN_OFFSET_BPS}..={MAX_OFFSET_BPS}"
                )
            }
            Self::InvalidGateBps {
                track_id,
                step_index,
                gate_bps,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 第 {step_index} 步门限时长非法: {gate_bps}，允许范围为 1..={MAX_GATE_BPS}"
                )
            }
            Self::InvalidVelocity {
                track_id,
                step_index,
                velocity,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 第 {step_index} 步力度非法: {velocity}，允许范围为 1..={MAX_VELOCITY}"
                )
            }
            Self::InvalidNote {
                track_id,
                step_index,
                note,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 第 {step_index} 步音高非法: {note}，允许范围为 0..={MAX_MIDI_NOTE}"
                )
            }
            Self::InvalidChannel { track_id, channel } => {
                write!(
                    f,
                    "轨道 {track_id} 通道非法: {channel}，允许范围为 0..={MAX_MIDI_CHANNEL}"
                )
            }
            Self::InvalidResetBars { track_id, bars } => {
                write!(f, "轨道 {track_id} 相位复位小节数非法: {bars}，必须 >= 1")
            }
            Self::InvalidEvaluationRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "求值 tick 区间非法: [{start_tick}, {end_tick})，需满足起点 >= 0 且终点 >= 起点"
                )
            }
            Self::MasterLoopOverflow => write!(f, "主循环最小公倍数 tick 长度溢出"),
        }
    }
}

impl std::error::Error for PolyrhythmSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StepDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
    Custom { numerator: u32, denominator: u32 },
}

impl StepDivision {
    pub fn ratio(self) -> (u32, u32) {
        match self {
            Self::Whole => (4, 1),
            Self::Half => (2, 1),
            Self::Quarter => (1, 1),
            Self::Eighth => (1, 2),
            Self::Sixteenth => (1, 4),
            Self::ThirtySecond => (1, 8),
            Self::QuarterTriplet => (2, 3),
            Self::EighthTriplet => (1, 3),
            Self::SixteenthTriplet => (1, 6),
            Self::Custom {
                numerator,
                denominator,
            } => (numerator, denominator),
        }
    }

    pub fn is_valid(self) -> bool {
        let (numerator, denominator) = self.ratio();
        numerator > 0 && denominator > 0
    }

    pub fn step_ticks(self, ppq: u32, track_id: &str) -> Result<i64, PolyrhythmSpecError> {
        let (numerator, denominator) = self.ratio();
        if numerator == 0 || denominator == 0 {
            return Err(PolyrhythmSpecError::InvalidStepDivision {
                track_id: track_id.to_owned(),
                numerator,
                denominator,
            });
        }
        let scaled = i128::from(ppq) * i128::from(numerator);
        let ticks = (scaled + i128::from(denominator) / 2) / i128::from(denominator);
        if ticks <= 0 {
            return Err(PolyrhythmSpecError::StepDurationTooSmall {
                track_id: track_id.to_owned(),
                ppq,
            });
        }
        i64::try_from(ticks).map_err(|_| PolyrhythmSpecError::MasterLoopOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FillCondition {
    Ignore,
    FillOnly,
    NotFill,
}

impl FillCondition {
    pub fn matches(self, fill_active: bool) -> bool {
        match self {
            Self::Ignore => true,
            Self::FillOnly => fill_active,
            Self::NotFill => !fill_active,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerCondition {
    Always,
    CycleRatio {
        iteration: u16,
        period: u16,
        invert: bool,
    },
    FirstLoopOnly,
    SkipFirstLoop,
}

impl TriggerCondition {
    pub fn matches(self, track_loop_index: u64) -> bool {
        match self {
            Self::Always => true,
            Self::CycleRatio {
                iteration,
                period,
                invert,
            } => {
                if period == 0 {
                    return false;
                }
                let current = (track_loop_index % u64::from(period)) as u16 + 1;
                let hit = current == iteration;
                if invert { !hit } else { hit }
            }
            Self::FirstLoopOnly => track_loop_index == 0,
            Self::SkipFirstLoop => track_loop_index > 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseResetPolicy {
    FreeRunning,
    ResetOnBar,
    ResetEveryNBars { bars: u32 },
    ResetOnMasterLoop,
    ResetOnTransportStart,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepCell {
    pub active: bool,
    pub note: u8,
    pub velocity: u8,
    pub gate_bps: u16,
    pub probability_bps: u16,
    pub condition: TriggerCondition,
    pub fill_condition: FillCondition,
    pub micro_offset_bps: i16,
}

impl StepCell {
    pub fn new(note: u8, velocity: u8) -> Self {
        Self {
            active: true,
            note,
            velocity,
            gate_bps: 8_000,
            probability_bps: MAX_BPS,
            condition: TriggerCondition::Always,
            fill_condition: FillCondition::Ignore,
            micro_offset_bps: 0,
        }
    }

    pub fn with_probability_bps(mut self, probability_bps: u16) -> Self {
        self.probability_bps = probability_bps;
        self
    }

    pub fn with_condition(mut self, condition: TriggerCondition) -> Self {
        self.condition = condition;
        self
    }

    pub fn with_fill_condition(mut self, fill_condition: FillCondition) -> Self {
        self.fill_condition = fill_condition;
        self
    }

    pub fn with_micro_offset_bps(mut self, micro_offset_bps: i16) -> Self {
        self.micro_offset_bps = micro_offset_bps;
        self
    }

    pub fn with_gate_bps(mut self, gate_bps: u16) -> Self {
        self.gate_bps = gate_bps;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSequencerSpec {
    pub track_id: String,
    pub channel: u8,
    pub step_count: usize,
    pub division: StepDivision,
    pub reset_policy: PhaseResetPolicy,
    pub seed_salt: u64,
    pub steps: BTreeMap<usize, StepCell>,
}

impl TrackSequencerSpec {
    pub fn new(
        track_id: impl Into<String>,
        channel: u8,
        step_count: usize,
        division: StepDivision,
    ) -> Self {
        Self {
            track_id: track_id.into(),
            channel,
            step_count,
            division,
            reset_policy: PhaseResetPolicy::FreeRunning,
            seed_salt: 0,
            steps: BTreeMap::new(),
        }
    }

    pub fn cycle_ticks(&self, ppq: u32) -> Result<i64, PolyrhythmSpecError> {
        let step_ticks = self.division.step_ticks(ppq, &self.track_id)?;
        let count =
            i64::try_from(self.step_count).map_err(|_| PolyrhythmSpecError::MasterLoopOverflow)?;
        step_ticks
            .checked_mul(count)
            .ok_or(PolyrhythmSpecError::MasterLoopOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmPatternSpec {
    pub ppq: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub master_seed: u64,
    pub fill_active: bool,
    pub tracks: BTreeMap<String, TrackSequencerSpec>,
}

impl PolyrhythmPatternSpec {
    pub fn new(ppq: u32, time_sig_num: u8, time_sig_den: u8, master_seed: u64) -> Self {
        Self {
            ppq,
            time_sig_num,
            time_sig_den,
            master_seed,
            fill_active: false,
            tracks: BTreeMap::new(),
        }
    }

    pub fn insert_track(&mut self, track: TrackSequencerSpec) {
        self.tracks.insert(track.track_id.clone(), track);
    }

    pub fn bar_ticks(&self) -> Result<i64, PolyrhythmSpecError> {
        if self.ppq == 0 {
            return Err(PolyrhythmSpecError::InvalidPpq { ppq: self.ppq });
        }
        if self.time_sig_num == 0 || !self.time_sig_den.is_power_of_two() {
            return Err(PolyrhythmSpecError::InvalidTimeSignature {
                numerator: self.time_sig_num,
                denominator: self.time_sig_den,
            });
        }
        let numerator = i128::from(self.ppq) * 4 * i128::from(self.time_sig_num);
        let ticks = numerator / i128::from(self.time_sig_den);
        if ticks <= 0 {
            return Err(PolyrhythmSpecError::InvalidTimeSignature {
                numerator: self.time_sig_num,
                denominator: self.time_sig_den,
            });
        }
        i64::try_from(ticks).map_err(|_| PolyrhythmSpecError::MasterLoopOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledStepEvent {
    pub track_id: String,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: i64,
    pub duration_ticks: i64,
    pub base_tick: i64,
    pub micro_offset_ticks: i64,
    pub step_index: usize,
    pub track_loop_index: u64,
    pub probability_roll_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPhaseSnapshot {
    pub track_id: String,
    pub step_index: usize,
    pub loop_index: u64,
    pub tick_in_step: i64,
    pub step_duration_ticks: i64,
    pub is_aligned_with_bar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternSummary {
    pub track_count: usize,
    pub active_step_count: usize,
    pub master_cycle_ticks: i64,
    pub bar_ticks: i64,
    pub has_polyrhythm: bool,
    pub has_probabilistic_steps: bool,
    pub has_conditional_steps: bool,
    pub has_micro_offsets: bool,
    pub track_cycle_ticks: BTreeMap<String, i64>,
    pub track_phase_groups: BTreeSet<i64>,
}

pub fn deterministic_roll_bps(
    master_seed: u64,
    track_salt: u64,
    track_loop_index: u64,
    step_index: usize,
) -> u16 {
    let mut state = master_seed
        ^ track_salt.rotate_left(17)
        ^ track_loop_index.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (step_index as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    state = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    state ^= state >> 31;
    (state % u64::from(MAX_BPS)) as u16
}

pub fn probability_passes(probability_bps: u16, roll_bps: u16) -> bool {
    if probability_bps >= MAX_BPS {
        return true;
    }
    if probability_bps == 0 {
        return false;
    }
    roll_bps < probability_bps
}

pub fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn lcm_i64(a: i64, b: i64) -> Result<i64, PolyrhythmSpecError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_i64(a, b);
    let reduced = a / g;
    reduced
        .checked_mul(b)
        .ok_or(PolyrhythmSpecError::MasterLoopOverflow)
}

pub fn validate_pattern(spec: &PolyrhythmPatternSpec) -> Result<(), PolyrhythmSpecError> {
    let _bar_ticks = spec.bar_ticks()?;
    if spec.tracks.is_empty() {
        return Err(PolyrhythmSpecError::EmptyTrackList);
    }
    for (key, track) in &spec.tracks {
        if track.track_id.trim().is_empty() {
            return Err(PolyrhythmSpecError::InvalidTrackId {
                track_id: track.track_id.clone(),
            });
        }
        if key != &track.track_id {
            return Err(PolyrhythmSpecError::TrackIdMismatch {
                key: key.clone(),
                track_id: track.track_id.clone(),
            });
        }
        if track.channel > MAX_MIDI_CHANNEL {
            return Err(PolyrhythmSpecError::InvalidChannel {
                track_id: track.track_id.clone(),
                channel: track.channel,
            });
        }
        if !(MIN_STEPS..=MAX_STEPS).contains(&track.step_count) {
            return Err(PolyrhythmSpecError::InvalidStepCount {
                track_id: track.track_id.clone(),
                step_count: track.step_count,
            });
        }
        let _step_ticks = track.division.step_ticks(spec.ppq, &track.track_id)?;
        if let PhaseResetPolicy::ResetEveryNBars { bars } = track.reset_policy
            && bars == 0
        {
            return Err(PolyrhythmSpecError::InvalidResetBars {
                track_id: track.track_id.clone(),
                bars,
            });
        }
        for (&step_index, cell) in &track.steps {
            if step_index >= track.step_count {
                return Err(PolyrhythmSpecError::InvalidStepIndex {
                    track_id: track.track_id.clone(),
                    step_index,
                    step_count: track.step_count,
                });
            }
            if cell.note > MAX_MIDI_NOTE {
                return Err(PolyrhythmSpecError::InvalidNote {
                    track_id: track.track_id.clone(),
                    step_index,
                    note: cell.note,
                });
            }
            if cell.active && (cell.velocity == 0 || cell.velocity > MAX_VELOCITY) {
                return Err(PolyrhythmSpecError::InvalidVelocity {
                    track_id: track.track_id.clone(),
                    step_index,
                    velocity: cell.velocity,
                });
            }
            if cell.gate_bps == 0 || cell.gate_bps > MAX_GATE_BPS {
                return Err(PolyrhythmSpecError::InvalidGateBps {
                    track_id: track.track_id.clone(),
                    step_index,
                    gate_bps: cell.gate_bps,
                });
            }
            if cell.probability_bps > MAX_BPS {
                return Err(PolyrhythmSpecError::InvalidProbabilityBps {
                    track_id: track.track_id.clone(),
                    step_index,
                    probability_bps: cell.probability_bps,
                });
            }
            if let TriggerCondition::CycleRatio {
                iteration, period, ..
            } = cell.condition
                && (period == 0 || iteration == 0 || iteration > period)
            {
                return Err(PolyrhythmSpecError::InvalidConditionalRatio {
                    track_id: track.track_id.clone(),
                    step_index,
                    iteration,
                    period,
                });
            }
            if !(MIN_OFFSET_BPS..=MAX_OFFSET_BPS).contains(&cell.micro_offset_bps) {
                return Err(PolyrhythmSpecError::InvalidMicroOffsetBps {
                    track_id: track.track_id.clone(),
                    step_index,
                    micro_offset_bps: cell.micro_offset_bps,
                });
            }
        }
    }
    let _master_ticks = compute_master_cycle_ticks(spec)?;
    Ok(())
}

pub fn compute_master_cycle_ticks(
    spec: &PolyrhythmPatternSpec,
) -> Result<i64, PolyrhythmSpecError> {
    let mut master = 1_i64;
    for track in spec.tracks.values() {
        let cycle = track.cycle_ticks(spec.ppq)?;
        master = lcm_i64(master, cycle)?;
    }
    Ok(master)
}

fn reset_span_ticks(
    policy: PhaseResetPolicy,
    bar_ticks: i64,
    master_cycle_ticks: i64,
) -> Result<Option<i64>, PolyrhythmSpecError> {
    match policy {
        PhaseResetPolicy::FreeRunning | PhaseResetPolicy::ResetOnTransportStart => Ok(None),
        PhaseResetPolicy::ResetOnBar => Ok(Some(bar_ticks)),
        PhaseResetPolicy::ResetEveryNBars { bars } => bar_ticks
            .checked_mul(i64::from(bars))
            .map(Some)
            .ok_or(PolyrhythmSpecError::MasterLoopOverflow),
        PhaseResetPolicy::ResetOnMasterLoop => Ok(Some(master_cycle_ticks)),
    }
}

fn track_phase_at_tick(
    track: &TrackSequencerSpec,
    step_ticks: i64,
    bar_ticks: i64,
    master_cycle_ticks: i64,
    tick: i64,
) -> Result<(usize, u64, i64), PolyrhythmSpecError> {
    let exact_cycle = step_ticks
        .checked_mul(
            i64::try_from(track.step_count).map_err(|_| PolyrhythmSpecError::MasterLoopOverflow)?,
        )
        .ok_or(PolyrhythmSpecError::MasterLoopOverflow)?;
    let reset_span = reset_span_ticks(track.reset_policy, bar_ticks, master_cycle_ticks)?;
    let (local_tick, loop_base) = match reset_span {
        None => (tick, 0_u64),
        Some(span) => {
            let segment_idx = (tick / span) as u64;
            let loops_per_segment = ((span + exact_cycle - 1) / exact_cycle) as u64;
            (tick % span, segment_idx.saturating_mul(loops_per_segment))
        }
    };
    let abs_step = (local_tick / step_ticks) as usize;
    let step_index = abs_step % track.step_count;
    let loop_index = loop_base + (abs_step / track.step_count) as u64;
    let tick_in_step = local_tick % step_ticks;
    Ok((step_index, loop_index, tick_in_step))
}

pub fn snapshot_track_phases(
    spec: &PolyrhythmPatternSpec,
    tick: i64,
) -> Result<BTreeMap<String, TrackPhaseSnapshot>, PolyrhythmSpecError> {
    validate_pattern(spec)?;
    if tick < 0 {
        return Err(PolyrhythmSpecError::InvalidEvaluationRange {
            start_tick: tick,
            end_tick: tick,
        });
    }
    let bar_ticks = spec.bar_ticks()?;
    let master_cycle_ticks = compute_master_cycle_ticks(spec)?;
    let mut snapshots = BTreeMap::new();
    for track in spec.tracks.values() {
        let step_ticks = track.division.step_ticks(spec.ppq, &track.track_id)?;
        let (step_index, loop_index, tick_in_step) =
            track_phase_at_tick(track, step_ticks, bar_ticks, master_cycle_ticks, tick)?;
        snapshots.insert(
            track.track_id.clone(),
            TrackPhaseSnapshot {
                track_id: track.track_id.clone(),
                step_index,
                loop_index,
                tick_in_step,
                step_duration_ticks: step_ticks,
                is_aligned_with_bar: tick % bar_ticks == 0 && step_index == 0 && tick_in_step == 0,
            },
        );
    }
    Ok(snapshots)
}

pub fn summarize_pattern(
    spec: &PolyrhythmPatternSpec,
) -> Result<PatternSummary, PolyrhythmSpecError> {
    validate_pattern(spec)?;
    let bar_ticks = spec.bar_ticks()?;
    let master_cycle_ticks = compute_master_cycle_ticks(spec)?;
    let mut active_step_count = 0_usize;
    let mut has_probabilistic_steps = false;
    let mut has_conditional_steps = false;
    let mut has_micro_offsets = false;
    let mut track_cycle_ticks = BTreeMap::new();
    let mut track_phase_groups = BTreeSet::new();
    for track in spec.tracks.values() {
        let cycle = track.cycle_ticks(spec.ppq)?;
        track_cycle_ticks.insert(track.track_id.clone(), cycle);
        track_phase_groups.insert(cycle);
        for cell in track.steps.values() {
            if cell.active {
                active_step_count += 1;
            }
            if cell.probability_bps < MAX_BPS {
                has_probabilistic_steps = true;
            }
            if cell.condition != TriggerCondition::Always
                || cell.fill_condition != FillCondition::Ignore
            {
                has_conditional_steps = true;
            }
            if cell.micro_offset_bps != 0 {
                has_micro_offsets = true;
            }
        }
    }
    Ok(PatternSummary {
        track_count: spec.tracks.len(),
        active_step_count,
        master_cycle_ticks,
        bar_ticks,
        has_polyrhythm: track_phase_groups.len() > 1,
        has_probabilistic_steps,
        has_conditional_steps,
        has_micro_offsets,
        track_cycle_ticks,
        track_phase_groups,
    })
}

pub fn evaluate_pattern(
    spec: &PolyrhythmPatternSpec,
    start_tick: i64,
    end_tick: i64,
) -> Result<Vec<ScheduledStepEvent>, PolyrhythmSpecError> {
    validate_pattern(spec)?;
    if start_tick < 0 || end_tick < start_tick {
        return Err(PolyrhythmSpecError::InvalidEvaluationRange {
            start_tick,
            end_tick,
        });
    }
    if start_tick == end_tick {
        return Ok(Vec::new());
    }
    let bar_ticks = spec.bar_ticks()?;
    let master_cycle_ticks = compute_master_cycle_ticks(spec)?;
    let mut events = Vec::new();
    for track in spec.tracks.values() {
        let step_ticks = track.division.step_ticks(spec.ppq, &track.track_id)?;
        let exact_cycle = track.cycle_ticks(spec.ppq)?;
        let reset_span = reset_span_ticks(track.reset_policy, bar_ticks, master_cycle_ticks)?;
        let max_offset = (step_ticks * i64::from(MAX_OFFSET_BPS)) / i64::from(MAX_BPS);
        let search_start = (start_tick - max_offset).max(0);
        let search_end = end_tick + max_offset;
        match reset_span {
            None => {
                let first_abs_step = (search_start / step_ticks) as u64;
                let last_abs_step = (search_end / step_ticks) as u64;
                for abs_step in first_abs_step..=last_abs_step {
                    let base_tick = (abs_step as i64) * step_ticks;
                    let step_index = (abs_step as usize) % track.step_count;
                    let loop_index = abs_step / (track.step_count as u64);
                    emit_step_if_triggered(
                        spec,
                        track,
                        step_ticks,
                        base_tick,
                        step_index,
                        loop_index,
                        start_tick,
                        end_tick,
                        &mut events,
                    );
                }
            }
            Some(span) => {
                let first_seg = search_start / span;
                let last_seg = search_end / span;
                let loops_per_segment = ((span + exact_cycle - 1) / exact_cycle) as u64;
                for seg in first_seg..=last_seg {
                    let seg_start = seg * span;
                    let seg_end = (seg_start + span).min(search_end + 1);
                    let seg_search_start = seg_start.max(search_start);
                    if seg_search_start >= seg_end {
                        continue;
                    }
                    let first_local_step = (seg_search_start - seg_start) / step_ticks;
                    let last_local_step = (seg_end - 1 - seg_start) / step_ticks;
                    for local_step in first_local_step..=last_local_step {
                        let base_tick = seg_start + local_step * step_ticks;
                        if base_tick >= seg_start + span {
                            continue;
                        }
                        let step_index = (local_step as usize) % track.step_count;
                        let loop_index = (seg as u64).saturating_mul(loops_per_segment)
                            + (local_step as u64) / (track.step_count as u64);
                        emit_step_if_triggered(
                            spec,
                            track,
                            step_ticks,
                            base_tick,
                            step_index,
                            loop_index,
                            start_tick,
                            end_tick,
                            &mut events,
                        );
                    }
                }
            }
        }
    }
    events.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.track_id.cmp(&b.track_id))
            .then_with(|| a.step_index.cmp(&b.step_index))
            .then_with(|| a.note.cmp(&b.note))
    });
    Ok(events)
}

#[allow(clippy::too_many_arguments)]
fn emit_step_if_triggered(
    spec: &PolyrhythmPatternSpec,
    track: &TrackSequencerSpec,
    step_ticks: i64,
    base_tick: i64,
    step_index: usize,
    loop_index: u64,
    range_start: i64,
    range_end: i64,
    out: &mut Vec<ScheduledStepEvent>,
) {
    let Some(cell) = track.steps.get(&step_index) else {
        return;
    };
    if !cell.active {
        return;
    }
    if !cell.fill_condition.matches(spec.fill_active) {
        return;
    }
    if !cell.condition.matches(loop_index) {
        return;
    }
    let roll = deterministic_roll_bps(spec.master_seed, track.seed_salt, loop_index, step_index);
    if !probability_passes(cell.probability_bps, roll) {
        return;
    }
    let micro_offset_ticks = (step_ticks * i64::from(cell.micro_offset_bps)) / i64::from(MAX_BPS);
    let shifted_tick = (base_tick + micro_offset_ticks).max(0);
    if shifted_tick < range_start || shifted_tick >= range_end {
        return;
    }
    let raw_duration = (step_ticks * i64::from(cell.gate_bps)) / i64::from(MAX_BPS);
    let duration_ticks = raw_duration.max(1);
    out.push(ScheduledStepEvent {
        track_id: track.track_id.clone(),
        channel: track.channel,
        note: cell.note,
        velocity: cell.velocity,
        start_tick: shifted_tick,
        duration_ticks,
        base_tick,
        micro_offset_ticks,
        step_index,
        track_loop_index: loop_index,
        probability_roll_bps: roll,
    });
}

#[cfg(test)]
mod tests;
