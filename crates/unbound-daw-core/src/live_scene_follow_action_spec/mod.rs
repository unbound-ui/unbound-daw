use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::fmt;

const MAX_PROBABILITY_WEIGHT: u16 = 10_000;
const MAX_LOOP_COUNT: u32 = 999;
const DEFAULT_HISTORY_CAPACITY: usize = 64;
const MAX_HISTORY_CAPACITY: usize = 1024;
const MAX_SIMULATION_STEPS: usize = 4096;
const SPLITMIX_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX_MUL_1: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX_MUL_2: u64 = 0x94D0_49BB_1331_11EB;

pub fn max_probability_weight() -> u16 {
    MAX_PROBABILITY_WEIGHT
}

pub fn max_loop_count() -> u32 {
    MAX_LOOP_COUNT
}

pub fn default_history_capacity() -> usize {
    DEFAULT_HISTORY_CAPACITY
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FollowActionKind {
    Stop,
    Again,
    Next,
    Previous,
    First,
    Last,
    Any,
    Other,
    JumpToIndex(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FollowActionBoundary {
    StopAtEdge,
    WrapAround,
    ClampAtEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FollowActionTriggerMode {
    Disabled,
    FixedBarsBeats,
    LoopCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoopLimitMode {
    Unlimited,
    Finite(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionChance {
    pub weight_a: u16,
    pub weight_b: u16,
}

impl FollowActionChance {
    pub fn new(weight_a: u16, weight_b: u16) -> Self {
        Self { weight_a, weight_b }
    }

    pub fn only_a() -> Self {
        Self {
            weight_a: MAX_PROBABILITY_WEIGHT,
            weight_b: 0,
        }
    }

    pub fn only_b() -> Self {
        Self {
            weight_a: 0,
            weight_b: MAX_PROBABILITY_WEIGHT,
        }
    }

    pub fn total_weight(&self) -> u32 {
        u32::from(self.weight_a) + u32::from(self.weight_b)
    }

    pub fn probability_a(&self) -> Option<f64> {
        let total = self.total_weight();
        if total == 0 {
            return None;
        }
        Some(f64::from(self.weight_a) / f64::from(total))
    }

    pub fn probability_b(&self) -> Option<f64> {
        let total = self.total_weight();
        if total == 0 {
            return None;
        }
        Some(f64::from(self.weight_b) / f64::from(total))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneDurationSpec {
    pub bars: u32,
    pub beats: u32,
    pub sixteenths: u32,
    pub time_signature_numerator: u8,
    pub time_signature_denominator: u8,
}

impl SceneDurationSpec {
    pub fn bars_4_4(bars: u32) -> Self {
        Self {
            bars,
            beats: 0,
            sixteenths: 0,
            time_signature_numerator: 4,
            time_signature_denominator: 4,
        }
    }

    pub fn total_sixteenths(&self) -> Option<u64> {
        if !is_valid_time_signature(
            self.time_signature_numerator,
            self.time_signature_denominator,
        ) {
            return None;
        }
        let sixteenths_per_beat = 16_u64 / u64::from(self.time_signature_denominator);
        let sixteenths_per_bar =
            u64::from(self.time_signature_numerator).checked_mul(sixteenths_per_beat)?;
        let from_bars = u64::from(self.bars).checked_mul(sixteenths_per_bar)?;
        let from_beats = u64::from(self.beats).checked_mul(sixteenths_per_beat)?;
        from_bars
            .checked_add(from_beats)?
            .checked_add(u64::from(self.sixteenths))
    }

    pub fn total_beats(&self) -> Option<f64> {
        let total_16 = self.total_sixteenths()?;
        let sixteenths_per_beat = 16_f64 / f64::from(self.time_signature_denominator);
        Some(total_16 as f64 / sixteenths_per_beat)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneFollowActionSpec {
    pub scene_index: usize,
    pub scene_count: usize,
    pub trigger_mode: FollowActionTriggerMode,
    pub duration: SceneDurationSpec,
    pub loop_limit: LoopLimitMode,
    pub action_a: FollowActionKind,
    pub action_b: FollowActionKind,
    pub chance: FollowActionChance,
    pub boundary: FollowActionBoundary,
    pub linked_to_scene_length: bool,
    pub prevent_consecutive_repeat: bool,
}

impl SceneFollowActionSpec {
    pub fn simple(
        scene_index: usize,
        scene_count: usize,
        bars: u32,
        action_a: FollowActionKind,
    ) -> Self {
        Self {
            scene_index,
            scene_count,
            trigger_mode: FollowActionTriggerMode::FixedBarsBeats,
            duration: SceneDurationSpec::bars_4_4(bars),
            loop_limit: LoopLimitMode::Unlimited,
            action_a,
            action_b: FollowActionKind::Stop,
            chance: FollowActionChance::only_a(),
            boundary: FollowActionBoundary::WrapAround,
            linked_to_scene_length: true,
            prevent_consecutive_repeat: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectedBranch {
    ActionA,
    ActionB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolutionOutcome {
    Stop,
    LaunchScene(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionDecision {
    pub source_scene: usize,
    pub selected_branch: SelectedBranch,
    pub chosen_action: FollowActionKind,
    pub outcome: ResolutionOutcome,
    pub roll_value: u64,
    pub roll_bucket: u32,
    pub completed_loops: u32,
    pub next_seed: u64,
    pub avoided_repeat: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionScheduleEntry {
    pub step_index: usize,
    pub source_scene: usize,
    pub selected_branch: SelectedBranch,
    pub chosen_action: FollowActionKind,
    pub outcome: ResolutionOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionPlanSummary {
    pub entries: Vec<FollowActionScheduleEntry>,
    pub stopped_at_step: Option<usize>,
    pub scene_visit_counts: BTreeMap<usize, u32>,
    pub action_a_count: u32,
    pub action_b_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistributionEstimate {
    pub sample_count: u32,
    pub action_a_hits: u32,
    pub action_b_hits: u32,
    pub stop_hits: u32,
    pub scene_hits: BTreeMap<usize, u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionValidationError {
    EmptySceneList,
    SceneIndexOutOfRange {
        index: usize,
        scene_count: usize,
    },
    TargetIndexOutOfRange {
        target: usize,
        scene_count: usize,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    ZeroTriggerDuration,
    DurationOverflow,
    InvalidLoopCount {
        count: u32,
        max_allowed: u32,
    },
    ZeroProbabilitySum,
    WeightOutOfRange {
        weight_a: u16,
        weight_b: u16,
        max_weight: u16,
    },
    InvalidHistoryCapacity {
        capacity: usize,
        max_capacity: usize,
    },
    InvalidMaxSteps {
        steps: usize,
        max_steps: usize,
    },
    SceneCountMismatch {
        required: usize,
        actual: usize,
        scene_index: usize,
    },
    SceneIndexMismatch {
        required: usize,
        actual: usize,
    },
    MissingSceneSpec {
        index: usize,
        scene_count: usize,
    },
}

impl fmt::Display for FollowActionValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySceneList => write!(f, "场景列表不能为空"),
            Self::SceneIndexOutOfRange { index, scene_count } => {
                write!(f, "当前场景索引 {index} 超出范围（总数 {scene_count}）")
            }
            Self::TargetIndexOutOfRange {
                target,
                scene_count,
            } => {
                write!(f, "目标场景索引 {target} 超出范围（总数 {scene_count}）")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "无效拍号 {numerator}/{denominator}")
            }
            Self::ZeroTriggerDuration => write!(f, "触发时长必须大于零"),
            Self::DurationOverflow => write!(f, "场景时长计算溢出"),
            Self::InvalidLoopCount { count, max_allowed } => {
                write!(f, "循环次数 {count} 无效（允许范围 1..={max_allowed}）")
            }
            Self::ZeroProbabilitySum => write!(f, "动作 A 与动作 B 概率权重之和不能为零"),
            Self::WeightOutOfRange {
                weight_a,
                weight_b,
                max_weight,
            } => {
                write!(
                    f,
                    "概率权重超出上限（A={weight_a}，B={weight_b}，上限={max_weight}）"
                )
            }
            Self::InvalidHistoryCapacity {
                capacity,
                max_capacity,
            } => {
                write!(
                    f,
                    "历史记录容量 {capacity} 无效（允许范围 1..={max_capacity}）"
                )
            }
            Self::InvalidMaxSteps { steps, max_steps } => {
                write!(f, "模拟步数 {steps} 无效（允许范围 1..={max_steps}）")
            }
            Self::SceneCountMismatch {
                required,
                actual,
                scene_index,
            } => {
                write!(
                    f,
                    "场景 {scene_index} 规范中的场景总数不匹配（期望 {required}，实际 {actual}）"
                )
            }
            Self::SceneIndexMismatch { required, actual } => {
                write!(f, "场景索引不匹配（期望 {required}，实际 {actual}）")
            }
            Self::MissingSceneSpec { index, scene_count } => {
                write!(f, "缺少场景 {index} 的规范定义（总数 {scene_count}）")
            }
        }
    }
}

impl Error for FollowActionValidationError {}

fn is_valid_time_signature(numerator: u8, denominator: u8) -> bool {
    numerator > 0 && matches!(denominator, 1 | 2 | 4 | 8 | 16)
}

fn splitmix64_next(state: u64) -> (u64, u64) {
    let next_state = state.wrapping_add(SPLITMIX_INCREMENT);
    let mut z = next_state;
    z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_MUL_1);
    z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_MUL_2);
    z ^= z >> 31;
    (z, next_state)
}

pub fn validate_spec(spec: &SceneFollowActionSpec) -> Result<(), FollowActionValidationError> {
    if spec.scene_count == 0 {
        return Err(FollowActionValidationError::EmptySceneList);
    }
    if spec.scene_index >= spec.scene_count {
        return Err(FollowActionValidationError::SceneIndexOutOfRange {
            index: spec.scene_index,
            scene_count: spec.scene_count,
        });
    }
    if !is_valid_time_signature(
        spec.duration.time_signature_numerator,
        spec.duration.time_signature_denominator,
    ) {
        return Err(FollowActionValidationError::InvalidTimeSignature {
            numerator: spec.duration.time_signature_numerator,
            denominator: spec.duration.time_signature_denominator,
        });
    }
    let total_16 = spec
        .duration
        .total_sixteenths()
        .ok_or(FollowActionValidationError::DurationOverflow)?;
    if spec.trigger_mode == FollowActionTriggerMode::FixedBarsBeats && total_16 == 0 {
        return Err(FollowActionValidationError::ZeroTriggerDuration);
    }
    if let LoopLimitMode::Finite(count) = spec.loop_limit
        && (count == 0 || count > MAX_LOOP_COUNT)
    {
        return Err(FollowActionValidationError::InvalidLoopCount {
            count,
            max_allowed: MAX_LOOP_COUNT,
        });
    }
    if spec.chance.weight_a > MAX_PROBABILITY_WEIGHT
        || spec.chance.weight_b > MAX_PROBABILITY_WEIGHT
    {
        return Err(FollowActionValidationError::WeightOutOfRange {
            weight_a: spec.chance.weight_a,
            weight_b: spec.chance.weight_b,
            max_weight: MAX_PROBABILITY_WEIGHT,
        });
    }
    if spec.chance.total_weight() == 0 {
        return Err(FollowActionValidationError::ZeroProbabilitySum);
    }
    validate_action_target(spec.action_a, spec.scene_count)?;
    validate_action_target(spec.action_b, spec.scene_count)?;
    Ok(())
}

fn validate_action_target(
    action: FollowActionKind,
    scene_count: usize,
) -> Result<(), FollowActionValidationError> {
    if let FollowActionKind::JumpToIndex(target) = action
        && target >= scene_count
    {
        return Err(FollowActionValidationError::TargetIndexOutOfRange {
            target,
            scene_count,
        });
    }
    Ok(())
}

pub fn select_branch(
    chance: FollowActionChance,
    seed: u64,
) -> Result<(SelectedBranch, u64, u32, u64), FollowActionValidationError> {
    if chance.weight_a > MAX_PROBABILITY_WEIGHT || chance.weight_b > MAX_PROBABILITY_WEIGHT {
        return Err(FollowActionValidationError::WeightOutOfRange {
            weight_a: chance.weight_a,
            weight_b: chance.weight_b,
            max_weight: MAX_PROBABILITY_WEIGHT,
        });
    }
    let total = chance.total_weight();
    if total == 0 {
        return Err(FollowActionValidationError::ZeroProbabilitySum);
    }
    let (roll_value, next_seed) = splitmix64_next(seed);
    let bucket = (roll_value % u64::from(total)) as u32;
    let branch = if bucket < u32::from(chance.weight_a) {
        SelectedBranch::ActionA
    } else {
        SelectedBranch::ActionB
    };
    Ok((branch, roll_value, bucket, next_seed))
}

pub fn resolve_action_target(
    action: FollowActionKind,
    current_scene: usize,
    scene_count: usize,
    boundary: FollowActionBoundary,
    seed: u64,
) -> Result<(ResolutionOutcome, u64), FollowActionValidationError> {
    if scene_count == 0 {
        return Err(FollowActionValidationError::EmptySceneList);
    }
    if current_scene >= scene_count {
        return Err(FollowActionValidationError::SceneIndexOutOfRange {
            index: current_scene,
            scene_count,
        });
    }
    validate_action_target(action, scene_count)?;

    match action {
        FollowActionKind::Stop => Ok((ResolutionOutcome::Stop, seed)),
        FollowActionKind::Again => Ok((ResolutionOutcome::LaunchScene(current_scene), seed)),
        FollowActionKind::First => Ok((ResolutionOutcome::LaunchScene(0), seed)),
        FollowActionKind::Last => Ok((ResolutionOutcome::LaunchScene(scene_count - 1), seed)),
        FollowActionKind::JumpToIndex(target) => Ok((ResolutionOutcome::LaunchScene(target), seed)),
        FollowActionKind::Next => {
            if current_scene + 1 < scene_count {
                Ok((ResolutionOutcome::LaunchScene(current_scene + 1), seed))
            } else {
                match boundary {
                    FollowActionBoundary::StopAtEdge => Ok((ResolutionOutcome::Stop, seed)),
                    FollowActionBoundary::WrapAround => {
                        Ok((ResolutionOutcome::LaunchScene(0), seed))
                    }
                    FollowActionBoundary::ClampAtEdge => {
                        Ok((ResolutionOutcome::LaunchScene(scene_count - 1), seed))
                    }
                }
            }
        }
        FollowActionKind::Previous => {
            if current_scene > 0 {
                Ok((ResolutionOutcome::LaunchScene(current_scene - 1), seed))
            } else {
                match boundary {
                    FollowActionBoundary::StopAtEdge => Ok((ResolutionOutcome::Stop, seed)),
                    FollowActionBoundary::WrapAround => {
                        Ok((ResolutionOutcome::LaunchScene(scene_count - 1), seed))
                    }
                    FollowActionBoundary::ClampAtEdge => {
                        Ok((ResolutionOutcome::LaunchScene(0), seed))
                    }
                }
            }
        }
        FollowActionKind::Any => {
            let (roll, next_seed) = splitmix64_next(seed);
            let target = (roll as usize) % scene_count;
            Ok((ResolutionOutcome::LaunchScene(target), next_seed))
        }
        FollowActionKind::Other => {
            if scene_count <= 1 {
                return Ok((ResolutionOutcome::Stop, seed));
            }
            let (roll, next_seed) = splitmix64_next(seed);
            let raw = (roll as usize) % (scene_count - 1);
            let target = if raw >= current_scene { raw + 1 } else { raw };
            Ok((ResolutionOutcome::LaunchScene(target), next_seed))
        }
    }
}

pub fn evaluate_follow_action(
    spec: &SceneFollowActionSpec,
    completed_loops: u32,
    seed: u64,
    previous_scene: Option<usize>,
) -> Result<FollowActionDecision, FollowActionValidationError> {
    validate_spec(spec)?;

    let (branch, roll_value, roll_bucket, seed_after_branch) = select_branch(spec.chance, seed)?;
    let chosen_action = match branch {
        SelectedBranch::ActionA => spec.action_a,
        SelectedBranch::ActionB => spec.action_b,
    };

    let (mut outcome, mut next_seed) = resolve_action_target(
        chosen_action,
        spec.scene_index,
        spec.scene_count,
        spec.boundary,
        seed_after_branch,
    )?;

    let mut avoided_repeat = false;
    if spec.prevent_consecutive_repeat
        && spec.scene_count > 1
        && matches!(
            chosen_action,
            FollowActionKind::Any | FollowActionKind::Other
        )
        && let (ResolutionOutcome::LaunchScene(target), Some(prev)) = (outcome, previous_scene)
        && target == prev
        && spec.scene_count > 2
    {
        let (reroll, reroll_seed) = splitmix64_next(next_seed);
        next_seed = reroll_seed;
        let offset = 1 + ((reroll as usize) % (spec.scene_count - 2));
        let mut candidate = (prev + offset) % spec.scene_count;
        if candidate == spec.scene_index {
            candidate = (candidate + 1) % spec.scene_count;
            if candidate == prev {
                candidate = (candidate + 1) % spec.scene_count;
            }
        }
        outcome = ResolutionOutcome::LaunchScene(candidate);
        avoided_repeat = true;
    }

    Ok(FollowActionDecision {
        source_scene: spec.scene_index,
        selected_branch: branch,
        chosen_action,
        outcome,
        roll_value,
        roll_bucket,
        completed_loops,
        next_seed,
        avoided_repeat,
    })
}

#[derive(Debug, Clone)]
pub struct FollowActionRuntimeState {
    current_scene: usize,
    completed_loops: u32,
    total_transitions: u64,
    rng_state: u64,
    previous_scene: Option<usize>,
    stopped: bool,
    history: VecDeque<FollowActionDecision>,
    history_capacity: usize,
}

impl FollowActionRuntimeState {
    pub fn new(
        initial_scene: usize,
        initial_seed: u64,
        history_capacity: usize,
    ) -> Result<Self, FollowActionValidationError> {
        if history_capacity == 0 || history_capacity > MAX_HISTORY_CAPACITY {
            return Err(FollowActionValidationError::InvalidHistoryCapacity {
                capacity: history_capacity,
                max_capacity: MAX_HISTORY_CAPACITY,
            });
        }
        Ok(Self {
            current_scene: initial_scene,
            completed_loops: 0,
            total_transitions: 0,
            rng_state: initial_seed,
            previous_scene: None,
            stopped: false,
            history: VecDeque::with_capacity(history_capacity.min(64)),
            history_capacity,
        })
    }

    pub fn current_scene(&self) -> usize {
        self.current_scene
    }

    pub fn completed_loops(&self) -> u32 {
        self.completed_loops
    }

    pub fn total_transitions(&self) -> u64 {
        self.total_transitions
    }

    pub fn rng_state(&self) -> u64 {
        self.rng_state
    }

    pub fn previous_scene(&self) -> Option<usize> {
        self.previous_scene
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    pub fn history(&self) -> &VecDeque<FollowActionDecision> {
        &self.history
    }

    pub fn last_decision(&self) -> Option<&FollowActionDecision> {
        self.history.back()
    }

    pub fn record_loop_completed(&mut self) -> u32 {
        self.completed_loops = self.completed_loops.saturating_add(1);
        self.completed_loops
    }

    pub fn reset_for_scene(&mut self, scene_index: usize) {
        self.previous_scene = Some(self.current_scene);
        self.current_scene = scene_index;
        self.completed_loops = 0;
        self.stopped = false;
    }

    pub fn should_trigger(
        &self,
        spec: &SceneFollowActionSpec,
        elapsed_sixteenths: u64,
    ) -> Result<bool, FollowActionValidationError> {
        validate_spec(spec)?;
        if self.current_scene != spec.scene_index {
            return Err(FollowActionValidationError::SceneIndexMismatch {
                required: self.current_scene,
                actual: spec.scene_index,
            });
        }
        if self.stopped {
            return Ok(false);
        }
        match spec.trigger_mode {
            FollowActionTriggerMode::Disabled => Ok(false),
            FollowActionTriggerMode::FixedBarsBeats => {
                let target = spec
                    .duration
                    .total_sixteenths()
                    .ok_or(FollowActionValidationError::DurationOverflow)?;
                Ok(elapsed_sixteenths >= target)
            }
            FollowActionTriggerMode::LoopCount => match spec.loop_limit {
                LoopLimitMode::Unlimited => Ok(false),
                LoopLimitMode::Finite(limit) => Ok(self.completed_loops >= limit),
            },
        }
    }

    pub fn step(
        &mut self,
        spec: &SceneFollowActionSpec,
        elapsed_sixteenths: u64,
    ) -> Result<Option<FollowActionDecision>, FollowActionValidationError> {
        if !self.should_trigger(spec, elapsed_sixteenths)? {
            return Ok(None);
        }
        let decision = self.force_evaluate(spec)?;
        Ok(Some(decision))
    }

    pub fn force_evaluate(
        &mut self,
        spec: &SceneFollowActionSpec,
    ) -> Result<FollowActionDecision, FollowActionValidationError> {
        validate_spec(spec)?;
        if self.current_scene != spec.scene_index {
            return Err(FollowActionValidationError::SceneIndexMismatch {
                required: self.current_scene,
                actual: spec.scene_index,
            });
        }
        let decision = evaluate_follow_action(
            spec,
            self.completed_loops,
            self.rng_state,
            self.previous_scene,
        )?;
        self.rng_state = decision.next_seed;
        self.total_transitions = self.total_transitions.saturating_add(1);
        match decision.outcome {
            ResolutionOutcome::Stop => {
                self.stopped = true;
            }
            ResolutionOutcome::LaunchScene(target) => {
                self.previous_scene = Some(self.current_scene);
                self.current_scene = target;
                self.completed_loops = 0;
                self.stopped = false;
            }
        }
        if self.history.len() == self.history_capacity {
            self.history.pop_front();
        }
        self.history.push_back(decision);
        Ok(decision)
    }
}

pub fn simulate_scene_sequence(
    specs: &[SceneFollowActionSpec],
    initial_scene: usize,
    initial_seed: u64,
    max_steps: usize,
) -> Result<FollowActionPlanSummary, FollowActionValidationError> {
    if specs.is_empty() {
        return Err(FollowActionValidationError::EmptySceneList);
    }
    if max_steps == 0 || max_steps > MAX_SIMULATION_STEPS {
        return Err(FollowActionValidationError::InvalidMaxSteps {
            steps: max_steps,
            max_steps: MAX_SIMULATION_STEPS,
        });
    }
    let scene_count = specs.len();
    if initial_scene >= scene_count {
        return Err(FollowActionValidationError::SceneIndexOutOfRange {
            index: initial_scene,
            scene_count,
        });
    }
    for (idx, spec) in specs.iter().enumerate() {
        if spec.scene_count != scene_count {
            return Err(FollowActionValidationError::SceneCountMismatch {
                required: scene_count,
                actual: spec.scene_count,
                scene_index: idx,
            });
        }
        if spec.scene_index != idx {
            return Err(FollowActionValidationError::SceneIndexMismatch {
                required: idx,
                actual: spec.scene_index,
            });
        }
        validate_spec(spec)?;
    }

    let mut state =
        FollowActionRuntimeState::new(initial_scene, initial_seed, DEFAULT_HISTORY_CAPACITY)?;
    let mut entries = Vec::with_capacity(max_steps.min(128));
    let mut scene_visit_counts = BTreeMap::new();
    let mut stopped_at_step = None;
    let mut action_a_count = 0_u32;
    let mut action_b_count = 0_u32;

    *scene_visit_counts.entry(initial_scene).or_insert(0) += 1;

    for step_index in 0..max_steps {
        let current = state.current_scene();
        let spec = specs
            .get(current)
            .ok_or(FollowActionValidationError::MissingSceneSpec {
                index: current,
                scene_count,
            })?;
        let decision = state.force_evaluate(spec)?;
        match decision.selected_branch {
            SelectedBranch::ActionA => action_a_count = action_a_count.saturating_add(1),
            SelectedBranch::ActionB => action_b_count = action_b_count.saturating_add(1),
        }
        entries.push(FollowActionScheduleEntry {
            step_index,
            source_scene: decision.source_scene,
            selected_branch: decision.selected_branch,
            chosen_action: decision.chosen_action,
            outcome: decision.outcome,
        });
        match decision.outcome {
            ResolutionOutcome::Stop => {
                stopped_at_step = Some(step_index);
                break;
            }
            ResolutionOutcome::LaunchScene(target) => {
                *scene_visit_counts.entry(target).or_insert(0) += 1;
            }
        }
    }

    Ok(FollowActionPlanSummary {
        entries,
        stopped_at_step,
        scene_visit_counts,
        action_a_count,
        action_b_count,
    })
}

pub fn estimate_distribution(
    spec: &SceneFollowActionSpec,
    initial_seed: u64,
    sample_count: u32,
) -> Result<DistributionEstimate, FollowActionValidationError> {
    validate_spec(spec)?;
    let mut seed = initial_seed;
    let mut action_a_hits = 0_u32;
    let mut action_b_hits = 0_u32;
    let mut stop_hits = 0_u32;
    let mut scene_hits = BTreeMap::new();

    for _ in 0..sample_count {
        let decision = evaluate_follow_action(spec, 0, seed, None)?;
        seed = decision.next_seed;
        match decision.selected_branch {
            SelectedBranch::ActionA => action_a_hits = action_a_hits.saturating_add(1),
            SelectedBranch::ActionB => action_b_hits = action_b_hits.saturating_add(1),
        }
        match decision.outcome {
            ResolutionOutcome::Stop => stop_hits = stop_hits.saturating_add(1),
            ResolutionOutcome::LaunchScene(target) => {
                *scene_hits.entry(target).or_insert(0) += 1;
            }
        }
    }

    Ok(DistributionEstimate {
        sample_count,
        action_a_hits,
        action_b_hits,
        stop_hits,
        scene_hits,
    })
}

#[cfg(test)]
mod tests;
