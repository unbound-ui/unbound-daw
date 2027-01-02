use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_STEPS_PER_PATTERN: usize = 256;
const MAX_CYCLE_DENOMINATOR: u8 = 64;
const MAX_EXPAND_BARS: u32 = 256;
const MAX_PROBABILITY_PERCENT: u8 = 100;
const MAX_MIDI_VALUE: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepTrigError {
    EmptyPattern,
    TooManySteps { actual: usize, max: usize },
    DuplicateStepIndex { step_index: u16 },
    StepIndexOutOfBounds { step_index: u16, total_steps: u16 },
    InvalidRatio { numerator: u8, denominator: u8 },
    InvalidProbability { percent: u8 },
    InvalidNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidEuclidParams { steps: u8, pulses: u8 },
    InvalidBarCount { bars: u32, max: u32 },
    InvalidFillInterval { interval: u32 },
    EmptyFillBars,
    EmptyPatternId,
    InvalidStepsPerBar { steps_per_bar: u16 },
    InvalidCompositeCondition,
}

impl fmt::Display for StepTrigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPattern => write!(f, "步进音序为空，至少需要一个步进事件"),
            Self::TooManySteps { actual, max } => {
                write!(f, "步进总数超出上限：当前 {actual}，最大允许 {max}")
            }
            Self::DuplicateStepIndex { step_index } => {
                write!(f, "存在重复的步进索引：{step_index}")
            }
            Self::StepIndexOutOfBounds {
                step_index,
                total_steps,
            } => write!(
                f,
                "步进索引越界：索引 {step_index} 不在 0..{total_steps} 范围内"
            ),
            Self::InvalidRatio {
                numerator,
                denominator,
            } => write!(
                f,
                "分频循环比 A:B 非法：{numerator}:{denominator}，要求 1 <= A <= B <= {MAX_CYCLE_DENOMINATOR}"
            ),
            Self::InvalidProbability { percent } => {
                write!(f, "触发概率百分比非法：{percent}%，要求 0..=100")
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音高非法：{note}，要求 0..={MAX_MIDI_VALUE}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度非法：{velocity}，要求 0..={MAX_MIDI_VALUE}")
            }
            Self::InvalidEuclidParams { steps, pulses } => write!(
                f,
                "欧几里得节奏参数非法：steps={steps}, pulses={pulses}，要求 1 <= steps 且 pulses <= steps"
            ),
            Self::InvalidBarCount { bars, max } => {
                write!(f, "展开小节数非法：{bars}，要求 1..={max}")
            }
            Self::InvalidFillInterval { interval } => {
                write!(f, "填音周期小节间隔非法：{interval}，要求大于 0")
            }
            Self::EmptyFillBars => write!(f, "填音小节集合不能为空"),
            Self::EmptyPatternId => write!(f, "音序标识不能为空"),
            Self::InvalidStepsPerBar { steps_per_bar } => {
                write!(f, "每小节步数非法：{steps_per_bar}，要求大于 0")
            }
            Self::InvalidCompositeCondition => write!(f, "复合触发条件列表不能为空"),
        }
    }
}

impl std::error::Error for StepTrigError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrigCondition {
    Always,
    First,
    NotFirst,
    Fill,
    NotFill,
    Pre,
    NotPre,
    Ratio { numerator: u8, denominator: u8 },
    NotRatio { numerator: u8, denominator: u8 },
    Probability { percent: u8 },
    All(Vec<TrigCondition>),
    Any(Vec<TrigCondition>),
}

impl TrigCondition {
    pub fn validate(&self) -> Result<(), StepTrigError> {
        match self {
            Self::Always
            | Self::First
            | Self::NotFirst
            | Self::Fill
            | Self::NotFill
            | Self::Pre
            | Self::NotPre => Ok(()),
            Self::Ratio {
                numerator,
                denominator,
            }
            | Self::NotRatio {
                numerator,
                denominator,
            } => validate_ratio(*numerator, *denominator),
            Self::Probability { percent } => {
                if *percent > MAX_PROBABILITY_PERCENT {
                    return Err(StepTrigError::InvalidProbability { percent: *percent });
                }
                Ok(())
            }
            Self::All(items) | Self::Any(items) => {
                if items.is_empty() {
                    return Err(StepTrigError::InvalidCompositeCondition);
                }
                for item in items {
                    item.validate()?;
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillBranchMode {
    Disabled,
    ManualActive,
    BarSet(BTreeSet<u32>),
    EveryNthBar { interval: u32, offset: u32 },
}

impl FillBranchMode {
    pub fn validate(&self) -> Result<(), StepTrigError> {
        match self {
            Self::Disabled | Self::ManualActive => Ok(()),
            Self::BarSet(bars) => {
                if bars.is_empty() {
                    return Err(StepTrigError::EmptyFillBars);
                }
                Ok(())
            }
            Self::EveryNthBar { interval, .. } => {
                if *interval == 0 {
                    return Err(StepTrigError::InvalidFillInterval {
                        interval: *interval,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn is_active_for_bar(&self, bar_index: u32) -> bool {
        match self {
            Self::Disabled => false,
            Self::ManualActive => true,
            Self::BarSet(bars) => bars.contains(&bar_index),
            Self::EveryNthBar { interval, offset } => {
                if *interval == 0 || bar_index == 0 {
                    return false;
                }
                let shifted = bar_index.saturating_sub(1);
                let target = offset % interval;
                (shifted % interval) == target
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreLinkMode {
    ResetEachCycle,
    CarryAcrossCycles,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclidConfig {
    pub steps: u8,
    pub pulses: u8,
    pub rotation: u8,
}

impl EuclidConfig {
    pub fn new(steps: u8, pulses: u8, rotation: u8) -> Result<Self, StepTrigError> {
        let cfg = Self {
            steps,
            pulses,
            rotation,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), StepTrigError> {
        if self.steps == 0 || self.pulses > self.steps {
            return Err(StepTrigError::InvalidEuclidParams {
                steps: self.steps,
                pulses: self.pulses,
            });
        }
        Ok(())
    }

    pub fn hit_mask(&self) -> Result<Vec<bool>, StepTrigError> {
        compute_euclid_hits(self.steps, self.pulses, self.rotation)
    }

    pub fn active_step_indices(&self) -> Result<BTreeSet<u16>, StepTrigError> {
        let mask = self.hit_mask()?;
        let mut indices = BTreeSet::new();
        for (idx, hit) in mask.into_iter().enumerate() {
            if hit {
                indices.insert(idx as u16);
            }
        }
        Ok(indices)
    }

    pub fn density_bps(&self) -> Result<u32, StepTrigError> {
        self.validate()?;
        let bps = (u64::from(self.pulses) * 10_000) / u64::from(self.steps);
        Ok(bps as u32)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepTriggerSpec {
    pub step_index: u16,
    pub lane_id: u16,
    pub note: u8,
    pub velocity: u8,
    pub condition: TrigCondition,
    pub euclid_gated: bool,
    pub fill_velocity_override: Option<u8>,
    pub fill_note_override: Option<u8>,
    pub probability_override: Option<u8>,
    pub micro_offset_ticks: i16,
}

impl StepTriggerSpec {
    pub fn new(
        step_index: u16,
        lane_id: u16,
        note: u8,
        velocity: u8,
        condition: TrigCondition,
    ) -> Self {
        Self {
            step_index,
            lane_id,
            note,
            velocity,
            condition,
            euclid_gated: false,
            fill_velocity_override: None,
            fill_note_override: None,
            probability_override: None,
            micro_offset_ticks: 0,
        }
    }

    pub fn validate(&self, total_steps: u16) -> Result<(), StepTrigError> {
        if self.step_index >= total_steps {
            return Err(StepTrigError::StepIndexOutOfBounds {
                step_index: self.step_index,
                total_steps,
            });
        }
        if self.note > MAX_MIDI_VALUE {
            return Err(StepTrigError::InvalidNote { note: self.note });
        }
        if self.velocity > MAX_MIDI_VALUE {
            return Err(StepTrigError::InvalidVelocity {
                velocity: self.velocity,
            });
        }
        if let Some(fill_note) = self.fill_note_override
            && fill_note > MAX_MIDI_VALUE
        {
            return Err(StepTrigError::InvalidNote { note: fill_note });
        }
        if let Some(fill_vel) = self.fill_velocity_override
            && fill_vel > MAX_MIDI_VALUE
        {
            return Err(StepTrigError::InvalidVelocity { velocity: fill_vel });
        }
        if let Some(prob) = self.probability_override
            && prob > MAX_PROBABILITY_PERCENT
        {
            return Err(StepTrigError::InvalidProbability { percent: prob });
        }
        self.condition.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrigSkipReason {
    NotFirstCycle,
    FirstCycleExcluded,
    FillRequired,
    FillExcluded,
    PreNotTriggered,
    PreAlreadyTriggered,
    RatioMismatch {
        numerator: u8,
        denominator: u8,
        cycle: u32,
    },
    RatioExcluded {
        numerator: u8,
        denominator: u8,
        cycle: u32,
    },
    ProbabilitySkipped {
        percent: u8,
        roll: u8,
    },
    EuclidMuted,
    CompositeRejected,
}

impl TrigSkipReason {
    pub fn key_name(&self) -> String {
        match self {
            Self::NotFirstCycle => "not_first_cycle".to_string(),
            Self::FirstCycleExcluded => "first_cycle_excluded".to_string(),
            Self::FillRequired => "fill_required".to_string(),
            Self::FillExcluded => "fill_excluded".to_string(),
            Self::PreNotTriggered => "pre_not_triggered".to_string(),
            Self::PreAlreadyTriggered => "pre_already_triggered".to_string(),
            Self::RatioMismatch { .. } => "ratio_mismatch".to_string(),
            Self::RatioExcluded { .. } => "ratio_excluded".to_string(),
            Self::ProbabilitySkipped { .. } => "probability_skipped".to_string(),
            Self::EuclidMuted => "euclid_muted".to_string(),
            Self::CompositeRejected => "composite_rejected".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepEvalContext {
    pub bar_index: u32,
    pub cycle_index: u32,
    pub step_index: u16,
    pub lane_id: u16,
    pub fill_active: bool,
    pub prev_triggered: bool,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepEvalOutcome {
    pub triggered: bool,
    pub skip_reason: Option<TrigSkipReason>,
    pub probability_roll: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedStepEvent {
    pub bar_index: u32,
    pub cycle_index: u32,
    pub step_index: u16,
    pub lane_id: u16,
    pub note: u8,
    pub velocity: u8,
    pub fill_active: bool,
    pub micro_offset_ticks: i16,
    pub triggered: bool,
    pub skip_reason: Option<TrigSkipReason>,
    pub probability_roll: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarStats {
    pub bar_index: u32,
    pub evaluated_count: u64,
    pub triggered_count: u64,
    pub fill_active: bool,
    pub skip_counts: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneExpansionStats {
    pub lane_id: u16,
    pub evaluated_count: u64,
    pub triggered_count: u64,
    pub fill_triggered_count: u64,
    pub probability_skipped_count: u64,
    pub ratio_skipped_count: u64,
    pub pre_skipped_count: u64,
    pub euclid_muted_count: u64,
    pub trigger_rate_bps: u32,
    pub per_step_triggers: BTreeMap<u16, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceExpansionReport {
    pub pattern_id: String,
    pub bars_expanded: u32,
    pub total_cycles: u32,
    pub total_evaluated: u64,
    pub total_triggered: u64,
    pub fill_bars: BTreeSet<u32>,
    pub active_euclid_steps: BTreeSet<u16>,
    pub overall_trigger_rate_bps: u32,
    pub events: Vec<ExpandedStepEvent>,
    pub per_bar_stats: BTreeMap<u32, BarStats>,
    pub per_lane_stats: BTreeMap<u16, LaneExpansionStats>,
    pub skip_reason_counts: BTreeMap<String, u64>,
}

impl SequenceExpansionReport {
    pub fn triggered_events(&self) -> Vec<&ExpandedStepEvent> {
        self.events.iter().filter(|ev| ev.triggered).collect()
    }

    pub fn events_for_bar(&self, bar_index: u32) -> Vec<&ExpandedStepEvent> {
        self.events
            .iter()
            .filter(|ev| ev.bar_index == bar_index)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternTrigSpec {
    pub pattern_id: String,
    pub total_steps: u16,
    pub steps_per_bar: u16,
    pub seed: u64,
    pub pre_link_mode: PreLinkMode,
    pub fill_branch: FillBranchMode,
    pub euclid: Option<EuclidConfig>,
    pub steps: BTreeMap<u16, StepTriggerSpec>,
}

impl PatternTrigSpec {
    pub fn new(
        pattern_id: impl Into<String>,
        total_steps: u16,
        steps_per_bar: u16,
        seed: u64,
    ) -> Self {
        Self {
            pattern_id: pattern_id.into(),
            total_steps,
            steps_per_bar,
            seed,
            pre_link_mode: PreLinkMode::ResetEachCycle,
            fill_branch: FillBranchMode::Disabled,
            euclid: None,
            steps: BTreeMap::new(),
        }
    }

    pub fn add_step(&mut self, spec: StepTriggerSpec) -> Result<(), StepTrigError> {
        if self.steps.contains_key(&spec.step_index) {
            return Err(StepTrigError::DuplicateStepIndex {
                step_index: spec.step_index,
            });
        }
        spec.validate(self.total_steps)?;
        self.steps.insert(spec.step_index, spec);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), StepTrigError> {
        if self.pattern_id.trim().is_empty() {
            return Err(StepTrigError::EmptyPatternId);
        }
        if self.total_steps == 0 || self.steps.is_empty() {
            return Err(StepTrigError::EmptyPattern);
        }
        if usize::from(self.total_steps) > MAX_STEPS_PER_PATTERN {
            return Err(StepTrigError::TooManySteps {
                actual: usize::from(self.total_steps),
                max: MAX_STEPS_PER_PATTERN,
            });
        }
        if self.steps_per_bar == 0 {
            return Err(StepTrigError::InvalidStepsPerBar {
                steps_per_bar: self.steps_per_bar,
            });
        }
        self.fill_branch.validate()?;
        if let Some(cfg) = &self.euclid {
            cfg.validate()?;
        }
        for spec in self.steps.values() {
            spec.validate(self.total_steps)?;
        }
        Ok(())
    }

    pub fn expand_bars(&self, bar_count: u32) -> Result<SequenceExpansionReport, StepTrigError> {
        self.validate()?;
        if bar_count == 0 || bar_count > MAX_EXPAND_BARS {
            return Err(StepTrigError::InvalidBarCount {
                bars: bar_count,
                max: MAX_EXPAND_BARS,
            });
        }

        let active_euclid_steps = match &self.euclid {
            Some(cfg) => cfg.active_step_indices()?,
            None => BTreeSet::new(),
        };

        let total_global_steps = u64::from(bar_count) * u64::from(self.steps_per_bar);
        let pattern_len = u64::from(self.total_steps);

        let mut events = Vec::new();
        let mut per_bar_stats: BTreeMap<u32, BarStats> = BTreeMap::new();
        let mut per_lane_stats: BTreeMap<u16, LaneExpansionStats> = BTreeMap::new();
        let mut skip_reason_counts: BTreeMap<String, u64> = BTreeMap::new();
        let mut fill_bars = BTreeSet::new();

        let mut last_triggered_by_cycle: BTreeMap<u16, bool> = BTreeMap::new();
        let mut last_cycle_seen: u32 = 0;
        let mut total_evaluated: u64 = 0;
        let mut total_triggered: u64 = 0;
        let mut max_cycle: u32 = 0;

        for bar in 1..=bar_count {
            let fill_active = self.fill_branch.is_active_for_bar(bar);
            if fill_active {
                fill_bars.insert(bar);
            }
            per_bar_stats.insert(
                bar,
                BarStats {
                    bar_index: bar,
                    evaluated_count: 0,
                    triggered_count: 0,
                    fill_active,
                    skip_counts: BTreeMap::new(),
                },
            );
        }

        for global_step in 0..total_global_steps {
            let bar_index = (global_step / u64::from(self.steps_per_bar)) as u32 + 1;
            let cycle_index = (global_step / pattern_len) as u32 + 1;
            let step_index = (global_step % pattern_len) as u16;
            if cycle_index > max_cycle {
                max_cycle = cycle_index;
            }

            if cycle_index != last_cycle_seen {
                if self.pre_link_mode == PreLinkMode::ResetEachCycle {
                    last_triggered_by_cycle.clear();
                }
                last_cycle_seen = cycle_index;
            }

            let Some(spec) = self.steps.get(&step_index) else {
                continue;
            };

            let fill_active = fill_bars.contains(&bar_index);
            let prev_triggered = last_triggered_by_cycle
                .get(&spec.lane_id)
                .copied()
                .unwrap_or(false);

            let outcome = if spec.euclid_gated
                && !active_euclid_steps.is_empty()
                && !active_euclid_steps.contains(&step_index)
            {
                StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::EuclidMuted),
                    probability_roll: None,
                }
            } else {
                let ctx = StepEvalContext {
                    bar_index,
                    cycle_index,
                    step_index,
                    lane_id: spec.lane_id,
                    fill_active,
                    prev_triggered,
                    seed: self.seed,
                };
                let cond_outcome = evaluate_condition(&spec.condition, &ctx)?;
                if cond_outcome.triggered {
                    if let Some(prob) = spec.probability_override {
                        evaluate_probability_gate(prob, &ctx, cond_outcome.probability_roll)?
                    } else {
                        cond_outcome
                    }
                } else {
                    cond_outcome
                }
            };

            last_triggered_by_cycle.insert(spec.lane_id, outcome.triggered);

            let note = if fill_active {
                spec.fill_note_override.unwrap_or(spec.note)
            } else {
                spec.note
            };
            let velocity = if fill_active {
                spec.fill_velocity_override.unwrap_or(spec.velocity)
            } else {
                spec.velocity
            };

            total_evaluated += 1;
            if outcome.triggered {
                total_triggered += 1;
            }

            if let Some(bar_stat) = per_bar_stats.get_mut(&bar_index) {
                bar_stat.evaluated_count += 1;
                if outcome.triggered {
                    bar_stat.triggered_count += 1;
                }
                if let Some(reason) = &outcome.skip_reason {
                    let key = reason.key_name();
                    *bar_stat.skip_counts.entry(key).or_insert(0) += 1;
                }
            }

            let lane_stat =
                per_lane_stats
                    .entry(spec.lane_id)
                    .or_insert_with(|| LaneExpansionStats {
                        lane_id: spec.lane_id,
                        evaluated_count: 0,
                        triggered_count: 0,
                        fill_triggered_count: 0,
                        probability_skipped_count: 0,
                        ratio_skipped_count: 0,
                        pre_skipped_count: 0,
                        euclid_muted_count: 0,
                        trigger_rate_bps: 0,
                        per_step_triggers: BTreeMap::new(),
                    });
            lane_stat.evaluated_count += 1;
            if outcome.triggered {
                lane_stat.triggered_count += 1;
                if fill_active {
                    lane_stat.fill_triggered_count += 1;
                }
                *lane_stat.per_step_triggers.entry(step_index).or_insert(0) += 1;
            }

            if let Some(reason) = &outcome.skip_reason {
                let key = reason.key_name();
                *skip_reason_counts.entry(key).or_insert(0) += 1;
                match reason {
                    TrigSkipReason::ProbabilitySkipped { .. } => {
                        lane_stat.probability_skipped_count += 1;
                    }
                    TrigSkipReason::RatioMismatch { .. } | TrigSkipReason::RatioExcluded { .. } => {
                        lane_stat.ratio_skipped_count += 1;
                    }
                    TrigSkipReason::PreNotTriggered | TrigSkipReason::PreAlreadyTriggered => {
                        lane_stat.pre_skipped_count += 1;
                    }
                    TrigSkipReason::EuclidMuted => {
                        lane_stat.euclid_muted_count += 1;
                    }
                    TrigSkipReason::NotFirstCycle
                    | TrigSkipReason::FirstCycleExcluded
                    | TrigSkipReason::FillRequired
                    | TrigSkipReason::FillExcluded
                    | TrigSkipReason::CompositeRejected => {}
                }
            }

            events.push(ExpandedStepEvent {
                bar_index,
                cycle_index,
                step_index,
                lane_id: spec.lane_id,
                note,
                velocity,
                fill_active,
                micro_offset_ticks: spec.micro_offset_ticks,
                triggered: outcome.triggered,
                skip_reason: outcome.skip_reason,
                probability_roll: outcome.probability_roll,
            });
        }

        for lane_stat in per_lane_stats.values_mut() {
            lane_stat.trigger_rate_bps =
                compute_rate_bps(lane_stat.triggered_count, lane_stat.evaluated_count);
        }

        let overall_trigger_rate_bps = compute_rate_bps(total_triggered, total_evaluated);

        Ok(SequenceExpansionReport {
            pattern_id: self.pattern_id.clone(),
            bars_expanded: bar_count,
            total_cycles: max_cycle,
            total_evaluated,
            total_triggered,
            fill_bars,
            active_euclid_steps,
            overall_trigger_rate_bps,
            events,
            per_bar_stats,
            per_lane_stats,
            skip_reason_counts,
        })
    }
}

pub fn validate_ratio(numerator: u8, denominator: u8) -> Result<(), StepTrigError> {
    if numerator == 0
        || denominator == 0
        || numerator > denominator
        || denominator > MAX_CYCLE_DENOMINATOR
    {
        return Err(StepTrigError::InvalidRatio {
            numerator,
            denominator,
        });
    }
    Ok(())
}

pub fn ratio_matches(
    numerator: u8,
    denominator: u8,
    cycle_index: u32,
) -> Result<bool, StepTrigError> {
    validate_ratio(numerator, denominator)?;
    if cycle_index == 0 {
        return Ok(false);
    }
    let pos = (cycle_index - 1) % u32::from(denominator);
    Ok(pos == u32::from(numerator - 1))
}

pub fn compute_euclid_hits(
    steps: u8,
    pulses: u8,
    rotation: u8,
) -> Result<Vec<bool>, StepTrigError> {
    if steps == 0 || pulses > steps {
        return Err(StepTrigError::InvalidEuclidParams { steps, pulses });
    }
    let steps_u32 = u32::from(steps);
    let pulses_u32 = u32::from(pulses);
    let rot_u32 = u32::from(rotation % steps);
    let mut hits = Vec::with_capacity(usize::from(steps));
    for i in 0..steps_u32 {
        let shifted = (i + steps_u32 - rot_u32) % steps_u32;
        let hit = ((shifted * pulses_u32) % steps_u32) < pulses_u32;
        hits.push(hit);
    }
    Ok(hits)
}

fn splitmix64(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn deterministic_roll_percent(
    seed: u64,
    cycle_index: u32,
    step_index: u16,
    lane_id: u16,
) -> u8 {
    let mut h = splitmix64(seed);
    h = splitmix64(h ^ u64::from(cycle_index));
    h = splitmix64(h ^ (u64::from(step_index) << 16 | u64::from(lane_id)));
    (h % 100) as u8
}

fn evaluate_probability_gate(
    percent: u8,
    ctx: &StepEvalContext,
    existing_roll: Option<u8>,
) -> Result<StepEvalOutcome, StepTrigError> {
    if percent > MAX_PROBABILITY_PERCENT {
        return Err(StepTrigError::InvalidProbability { percent });
    }
    if percent == 0 {
        return Ok(StepEvalOutcome {
            triggered: false,
            skip_reason: Some(TrigSkipReason::ProbabilitySkipped { percent, roll: 99 }),
            probability_roll: existing_roll,
        });
    }
    if percent == 100 {
        return Ok(StepEvalOutcome {
            triggered: true,
            skip_reason: None,
            probability_roll: existing_roll,
        });
    }
    let roll = existing_roll.unwrap_or_else(|| {
        deterministic_roll_percent(ctx.seed, ctx.cycle_index, ctx.step_index, ctx.lane_id)
    });
    if roll < percent {
        Ok(StepEvalOutcome {
            triggered: true,
            skip_reason: None,
            probability_roll: Some(roll),
        })
    } else {
        Ok(StepEvalOutcome {
            triggered: false,
            skip_reason: Some(TrigSkipReason::ProbabilitySkipped { percent, roll }),
            probability_roll: Some(roll),
        })
    }
}

pub fn evaluate_condition(
    condition: &TrigCondition,
    ctx: &StepEvalContext,
) -> Result<StepEvalOutcome, StepTrigError> {
    condition.validate()?;
    match condition {
        TrigCondition::Always => Ok(StepEvalOutcome {
            triggered: true,
            skip_reason: None,
            probability_roll: None,
        }),
        TrigCondition::First => {
            if ctx.cycle_index == 1 {
                Ok(StepEvalOutcome {
                    triggered: true,
                    skip_reason: None,
                    probability_roll: None,
                })
            } else {
                Ok(StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::NotFirstCycle),
                    probability_roll: None,
                })
            }
        }
        TrigCondition::NotFirst => {
            if ctx.cycle_index > 1 {
                Ok(StepEvalOutcome {
                    triggered: true,
                    skip_reason: None,
                    probability_roll: None,
                })
            } else {
                Ok(StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::FirstCycleExcluded),
                    probability_roll: None,
                })
            }
        }
        TrigCondition::Fill => {
            if ctx.fill_active {
                Ok(StepEvalOutcome {
                    triggered: true,
                    skip_reason: None,
                    probability_roll: None,
                })
            } else {
                Ok(StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::FillRequired),
                    probability_roll: None,
                })
            }
        }
        TrigCondition::NotFill => {
            if !ctx.fill_active {
                Ok(StepEvalOutcome {
                    triggered: true,
                    skip_reason: None,
                    probability_roll: None,
                })
            } else {
                Ok(StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::FillExcluded),
                    probability_roll: None,
                })
            }
        }
        TrigCondition::Pre => {
            if ctx.prev_triggered {
                Ok(StepEvalOutcome {
                    triggered: true,
                    skip_reason: None,
                    probability_roll: None,
                })
            } else {
                Ok(StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::PreNotTriggered),
                    probability_roll: None,
                })
            }
        }
        TrigCondition::NotPre => {
            if !ctx.prev_triggered {
                Ok(StepEvalOutcome {
                    triggered: true,
                    skip_reason: None,
                    probability_roll: None,
                })
            } else {
                Ok(StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::PreAlreadyTriggered),
                    probability_roll: None,
                })
            }
        }
        TrigCondition::Ratio {
            numerator,
            denominator,
        } => {
            let matched = ratio_matches(*numerator, *denominator, ctx.cycle_index)?;
            if matched {
                Ok(StepEvalOutcome {
                    triggered: true,
                    skip_reason: None,
                    probability_roll: None,
                })
            } else {
                Ok(StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::RatioMismatch {
                        numerator: *numerator,
                        denominator: *denominator,
                        cycle: ctx.cycle_index,
                    }),
                    probability_roll: None,
                })
            }
        }
        TrigCondition::NotRatio {
            numerator,
            denominator,
        } => {
            let matched = ratio_matches(*numerator, *denominator, ctx.cycle_index)?;
            if !matched {
                Ok(StepEvalOutcome {
                    triggered: true,
                    skip_reason: None,
                    probability_roll: None,
                })
            } else {
                Ok(StepEvalOutcome {
                    triggered: false,
                    skip_reason: Some(TrigSkipReason::RatioExcluded {
                        numerator: *numerator,
                        denominator: *denominator,
                        cycle: ctx.cycle_index,
                    }),
                    probability_roll: None,
                })
            }
        }
        TrigCondition::Probability { percent } => evaluate_probability_gate(*percent, ctx, None),
        TrigCondition::All(items) => {
            let mut last_roll = None;
            for item in items {
                let res = evaluate_condition(item, ctx)?;
                if res.probability_roll.is_some() {
                    last_roll = res.probability_roll;
                }
                if !res.triggered {
                    return Ok(StepEvalOutcome {
                        triggered: false,
                        skip_reason: res.skip_reason.or(Some(TrigSkipReason::CompositeRejected)),
                        probability_roll: last_roll,
                    });
                }
            }
            Ok(StepEvalOutcome {
                triggered: true,
                skip_reason: None,
                probability_roll: last_roll,
            })
        }
        TrigCondition::Any(items) => {
            let mut last_roll = None;
            for item in items {
                let res = evaluate_condition(item, ctx)?;
                if res.probability_roll.is_some() {
                    last_roll = res.probability_roll;
                }
                if res.triggered {
                    return Ok(StepEvalOutcome {
                        triggered: true,
                        skip_reason: None,
                        probability_roll: last_roll,
                    });
                }
            }
            Ok(StepEvalOutcome {
                triggered: false,
                skip_reason: Some(TrigSkipReason::CompositeRejected),
                probability_roll: last_roll,
            })
        }
    }
}

fn compute_rate_bps(triggered: u64, evaluated: u64) -> u32 {
    if evaluated == 0 {
        return 0;
    }
    ((triggered * 10_000) / evaluated) as u32
}

#[cfg(test)]
mod tests;
