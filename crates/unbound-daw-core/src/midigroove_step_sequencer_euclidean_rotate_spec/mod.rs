use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_STEPS: usize = 1;
const MAX_STEPS: usize = 64;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_GRID_DIVISION: u8 = 1;
const MAX_GRID_DIVISION: u8 = 64;
const MIN_SWING_PERCENT_BP: u16 = 5000;
const MAX_SWING_PERCENT_BP: u16 = 7500;
const MAX_GATE_PERMILLE: u16 = 1000;
const MAX_PROBABILITY_PERMILLE: u16 = 1000;
const DEFAULT_ACCENT_VELOCITY: u8 = 112;
const DEFAULT_NORMAL_VELOCITY: u8 = 84;
const DEFAULT_GHOST_VELOCITY: u8 = 48;
const DEFAULT_GATE_PERMILLE: u16 = 500;
const DEFAULT_GRID_DIVISION: u8 = 16;
const DEFAULT_SWING_PERCENT_BP: u16 = 5000;
const DEFAULT_PPQ: u64 = 960;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuclideanRotateError {
    InvalidStepCount { steps: usize },
    PulsesExceedSteps { pulses: usize, steps: usize },
    InvalidVelocity { velocity: u8 },
    InvalidPitch { pitch: u8 },
    InvalidGridDivision { division: u8 },
    InvalidSwingPercentBp { swing_bp: u16 },
    InvalidGatePermille { gate_permille: u16 },
    InvalidProbabilityPermille { probability_permille: u16 },
    InvalidAccentInterval { interval: usize },
    InvalidPpq { ppq: u64 },
    DuplicateLaneId { lane_id: u32 },
    MissingLane { lane_id: u32 },
    StepIndexOutOfRange { index: usize, steps: usize },
    TickOverflow,
}

impl fmt::Display for EuclideanRotateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStepCount { steps } => {
                write!(f, "步数 {steps} 超出有效范围（1..=64）")
            }
            Self::PulsesExceedSteps { pulses, steps } => {
                write!(f, "脉冲数 {pulses} 不能大于总步数 {steps}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值 {velocity} 超出 MIDI 有效范围（0..=127）")
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "音高值 {pitch} 超出 MIDI 有效范围（0..=127）")
            }
            Self::InvalidGridDivision { division } => {
                write!(f, "网格细分 {division} 无效，必须在 1..=64 范围内")
            }
            Self::InvalidSwingPercentBp { swing_bp } => {
                write!(f, "摇摆基点 {swing_bp} 超出有效范围（5000..=7500）")
            }
            Self::InvalidGatePermille { gate_permille } => {
                write!(f, "门限千分比 {gate_permille} 超出有效范围（1..=1000）")
            }
            Self::InvalidProbabilityPermille {
                probability_permille,
            } => {
                write!(
                    f,
                    "触发概率千分比 {probability_permille} 超出有效范围（0..=1000）"
                )
            }
            Self::InvalidAccentInterval { interval } => {
                write!(f, "重音间隔 {interval} 无效，必须大于零")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "时间基准 PPQ {ppq} 无效，必须大于零")
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "轨道编号 {lane_id} 已存在，不能重复添加")
            }
            Self::MissingLane { lane_id } => {
                write!(f, "未找到编号为 {lane_id} 的欧几里得音序轨道")
            }
            Self::StepIndexOutOfRange { index, steps } => {
                write!(f, "步进索引 {index} 超出轨道长度 {steps}")
            }
            Self::TickOverflow => write!(f, "绝对时间 tick 计算发生整数溢出"),
        }
    }
}

impl Error for EuclideanRotateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepRole {
    Rest,
    Ghost,
    Normal,
    Accent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationDirection {
    Right,
    Left,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanPatternSpec {
    pub steps: usize,
    pub pulses: usize,
    pub rotation: i32,
    pub pitch: u8,
    pub accent_velocity: u8,
    pub normal_velocity: u8,
    pub ghost_velocity: u8,
    pub gate_permille: u16,
    pub grid_division: u8,
    pub swing_percent_bp: u16,
    pub accent_every: Option<usize>,
}

impl EuclideanPatternSpec {
    pub fn new(steps: usize, pulses: usize, pitch: u8) -> Result<Self, EuclideanRotateError> {
        let spec = Self {
            steps,
            pulses,
            rotation: 0,
            pitch,
            accent_velocity: DEFAULT_ACCENT_VELOCITY,
            normal_velocity: DEFAULT_NORMAL_VELOCITY,
            ghost_velocity: DEFAULT_GHOST_VELOCITY,
            gate_permille: DEFAULT_GATE_PERMILLE,
            grid_division: DEFAULT_GRID_DIVISION,
            swing_percent_bp: DEFAULT_SWING_PERCENT_BP,
            accent_every: Some(4),
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), EuclideanRotateError> {
        if self.steps < MIN_STEPS || self.steps > MAX_STEPS {
            return Err(EuclideanRotateError::InvalidStepCount { steps: self.steps });
        }
        if self.pulses > self.steps {
            return Err(EuclideanRotateError::PulsesExceedSteps {
                pulses: self.pulses,
                steps: self.steps,
            });
        }
        if self.pitch > MAX_MIDI_PITCH {
            return Err(EuclideanRotateError::InvalidPitch { pitch: self.pitch });
        }
        for velocity in [
            self.accent_velocity,
            self.normal_velocity,
            self.ghost_velocity,
        ] {
            if velocity > MAX_MIDI_VELOCITY {
                return Err(EuclideanRotateError::InvalidVelocity { velocity });
            }
        }
        if self.gate_permille == 0 || self.gate_permille > MAX_GATE_PERMILLE {
            return Err(EuclideanRotateError::InvalidGatePermille {
                gate_permille: self.gate_permille,
            });
        }
        if self.grid_division < MIN_GRID_DIVISION || self.grid_division > MAX_GRID_DIVISION {
            return Err(EuclideanRotateError::InvalidGridDivision {
                division: self.grid_division,
            });
        }
        if self.swing_percent_bp < MIN_SWING_PERCENT_BP
            || self.swing_percent_bp > MAX_SWING_PERCENT_BP
        {
            return Err(EuclideanRotateError::InvalidSwingPercentBp {
                swing_bp: self.swing_percent_bp,
            });
        }
        if let Some(interval) = self.accent_every
            && interval == 0
        {
            return Err(EuclideanRotateError::InvalidAccentInterval { interval });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanStep {
    pub index: usize,
    pub active: bool,
    pub role: StepRole,
    pub velocity: u8,
    pub probability_permille: u16,
    pub offset_ticks: i64,
    pub gate_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledStepEvent {
    pub lane_id: u32,
    pub step_index: usize,
    pub pulse_ordinal: usize,
    pub pitch: u8,
    pub velocity: u8,
    pub role: StepRole,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub probability_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanPatternMetrics {
    pub steps: usize,
    pub pulses: usize,
    pub rests: usize,
    pub density_permille: u16,
    pub min_gap: usize,
    pub max_gap: usize,
    pub maximally_even: bool,
    pub period_steps: usize,
    pub inter_onset_intervals: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanLane {
    pub lane_id: u32,
    pub name: String,
    pub spec: EuclideanPatternSpec,
    pub steps: Vec<EuclideanStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanSequencerBank {
    lanes: BTreeMap<u32, EuclideanLane>,
    muted_lanes: BTreeSet<u32>,
    ppq: u64,
}

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

pub fn bjorklund_pattern(steps: usize, pulses: usize) -> Result<Vec<bool>, EuclideanRotateError> {
    if steps < MIN_STEPS || steps > MAX_STEPS {
        return Err(EuclideanRotateError::InvalidStepCount { steps });
    }
    if pulses > steps {
        return Err(EuclideanRotateError::PulsesExceedSteps { pulses, steps });
    }
    if pulses == 0 {
        return Ok(vec![false; steps]);
    }
    if pulses == steps {
        return Ok(vec![true; steps]);
    }

    let mut groups: Vec<Vec<bool>> = Vec::with_capacity(steps);
    for _ in 0..pulses {
        groups.push(vec![true]);
    }
    for _ in 0..(steps - pulses) {
        groups.push(vec![false]);
    }

    let mut front_count = pulses;
    let mut back_count = steps - pulses;

    while back_count > 1 {
        let pair_count = front_count.min(back_count);
        let mut next_groups: Vec<Vec<bool>> = Vec::with_capacity(groups.len() - pair_count);
        for i in 0..pair_count {
            let mut combined = groups[i].clone();
            let tail = &groups[front_count + i];
            combined.extend_from_slice(tail);
            next_groups.push(combined);
        }
        if front_count > back_count {
            for item in groups.iter().take(front_count).skip(pair_count) {
                next_groups.push(item.clone());
            }
            let new_back = front_count - back_count;
            front_count = pair_count;
            back_count = new_back;
        } else {
            for item in groups.iter().skip(front_count + pair_count) {
                next_groups.push(item.clone());
            }
            let new_back = back_count - front_count;
            front_count = pair_count;
            back_count = new_back;
        }
        groups = next_groups;
    }

    let mut flat = Vec::with_capacity(steps);
    for group in groups {
        flat.extend(group);
    }

    if let Some(first_active) = flat.iter().position(|bit| *bit)
        && first_active > 0
    {
        flat.rotate_left(first_active);
    }

    Ok(flat)
}

pub fn rotate_pattern(pattern: &[bool], rotation: i32) -> Vec<bool> {
    if pattern.is_empty() {
        return Vec::new();
    }
    let len = pattern.len() as i64;
    let shift = (i64::from(rotation)).rem_euclid(len) as usize;
    let mut rotated = pattern.to_vec();
    rotated.rotate_right(shift);
    rotated
}

pub fn rotate_pattern_with_direction(
    pattern: &[bool],
    amount: usize,
    direction: RotationDirection,
) -> Vec<bool> {
    if pattern.is_empty() {
        return Vec::new();
    }
    let shift = amount % pattern.len();
    let mut rotated = pattern.to_vec();
    match direction {
        RotationDirection::Right => rotated.rotate_right(shift),
        RotationDirection::Left => rotated.rotate_left(shift),
    }
    rotated
}

pub fn canonical_rotation(pattern: &[bool]) -> (i32, Vec<bool>) {
    if pattern.is_empty() {
        return (0, Vec::new());
    }
    let len = pattern.len();
    let mut best_shift = 0_usize;
    let mut best_pattern = pattern.to_vec();
    for shift in 1..len {
        let mut candidate = pattern.to_vec();
        candidate.rotate_right(shift);
        if candidate > best_pattern {
            best_pattern = candidate;
            best_shift = shift;
        }
    }
    (best_shift as i32, best_pattern)
}

pub fn are_rotation_equivalent(lhs: &[bool], rhs: &[bool]) -> bool {
    if lhs.len() != rhs.len() {
        return false;
    }
    let (_, left_canon) = canonical_rotation(lhs);
    let (_, right_canon) = canonical_rotation(rhs);
    left_canon == right_canon
}

pub fn pattern_inter_onset_intervals(pattern: &[bool]) -> Vec<usize> {
    let active_indices: Vec<usize> = pattern
        .iter()
        .enumerate()
        .filter_map(|(idx, &active)| if active { Some(idx) } else { None })
        .collect();
    if active_indices.is_empty() {
        return Vec::new();
    }
    if active_indices.len() == 1 {
        return vec![pattern.len()];
    }
    let mut intervals = Vec::with_capacity(active_indices.len());
    for pair in active_indices.windows(2) {
        intervals.push(pair[1] - pair[0]);
    }
    let wrap = pattern.len() - active_indices[active_indices.len() - 1] + active_indices[0];
    intervals.push(wrap);
    intervals
}

pub fn is_maximally_even(pattern: &[bool]) -> bool {
    let intervals = pattern_inter_onset_intervals(pattern);
    if intervals.len() <= 1 {
        return true;
    }
    let mut min_gap = intervals[0];
    let mut max_gap = intervals[0];
    for &gap in &intervals[1..] {
        if gap < min_gap {
            min_gap = gap;
        }
        if gap > max_gap {
            max_gap = gap;
        }
    }
    max_gap - min_gap <= 1
}

pub fn minimal_period(pattern: &[bool]) -> usize {
    let len = pattern.len();
    if len == 0 {
        return 0;
    }
    for divisor in 1..=len {
        if !len.is_multiple_of(divisor) {
            continue;
        }
        let mut matches = true;
        for idx in divisor..len {
            if pattern[idx] != pattern[idx % divisor] {
                matches = false;
                break;
            }
        }
        if matches {
            return divisor;
        }
    }
    len
}

pub fn analyze_pattern(pattern: &[bool]) -> EuclideanPatternMetrics {
    let steps = pattern.len();
    let pulses = pattern.iter().filter(|&&active| active).count();
    let rests = steps.saturating_sub(pulses);
    let density_permille = if steps == 0 {
        0
    } else {
        ((pulses as u128 * 1000_u128) / (steps as u128)) as u16
    };
    let inter_onset_intervals = pattern_inter_onset_intervals(pattern);
    let (min_gap, max_gap) = if let Some(&first) = inter_onset_intervals.first() {
        let mut min_v = first;
        let mut max_v = first;
        for &gap in &inter_onset_intervals[1..] {
            if gap < min_v {
                min_v = gap;
            }
            if gap > max_v {
                max_v = gap;
            }
        }
        (min_v, max_v)
    } else {
        (0, 0)
    };
    let maximally_even = max_gap.saturating_sub(min_gap) <= 1;
    let period_steps = minimal_period(pattern);
    EuclideanPatternMetrics {
        steps,
        pulses,
        rests,
        density_permille,
        min_gap,
        max_gap,
        maximally_even,
        period_steps,
        inter_onset_intervals,
    }
}

pub fn pattern_to_bitmask(pattern: &[bool]) -> Result<u64, EuclideanRotateError> {
    if pattern.len() < MIN_STEPS || pattern.len() > MAX_STEPS {
        return Err(EuclideanRotateError::InvalidStepCount {
            steps: pattern.len(),
        });
    }
    let mut mask = 0_u64;
    for (idx, &active) in pattern.iter().enumerate() {
        if active {
            mask |= 1_u64 << idx;
        }
    }
    Ok(mask)
}

pub fn pattern_from_bitmask(mask: u64, steps: usize) -> Result<Vec<bool>, EuclideanRotateError> {
    if steps < MIN_STEPS || steps > MAX_STEPS {
        return Err(EuclideanRotateError::InvalidStepCount { steps });
    }
    let mut pattern = Vec::with_capacity(steps);
    for idx in 0..steps {
        pattern.push(((mask >> idx) & 1_u64) == 1_u64);
    }
    Ok(pattern)
}

pub fn pattern_to_string(pattern: &[bool]) -> String {
    let mut out = String::with_capacity(pattern.len());
    for &active in pattern {
        out.push(if active { 'x' } else { '.' });
    }
    out
}

pub fn step_duration_ticks(ppq: u64, grid_division: u8) -> Result<u64, EuclideanRotateError> {
    if ppq == 0 {
        return Err(EuclideanRotateError::InvalidPpq { ppq });
    }
    if grid_division < MIN_GRID_DIVISION || grid_division > MAX_GRID_DIVISION {
        return Err(EuclideanRotateError::InvalidGridDivision {
            division: grid_division,
        });
    }
    let whole_note = u128::from(ppq) * 4_u128;
    let denom = u128::from(grid_division);
    let rounded = (whole_note + denom / 2_u128) / denom;
    u64::try_from(rounded).map_err(|_| EuclideanRotateError::TickOverflow)
}

pub fn swing_offset_ticks(
    step_index: usize,
    base_step_ticks: u64,
    swing_percent_bp: u16,
) -> Result<i64, EuclideanRotateError> {
    if !(MIN_SWING_PERCENT_BP..=MAX_SWING_PERCENT_BP).contains(&swing_percent_bp) {
        return Err(EuclideanRotateError::InvalidSwingPercentBp {
            swing_bp: swing_percent_bp,
        });
    }
    if step_index.is_multiple_of(2) || swing_percent_bp == MIN_SWING_PERCENT_BP {
        return Ok(0);
    }
    let delta_bp = u128::from(swing_percent_bp - MIN_SWING_PERCENT_BP);
    let numerator = u128::from(base_step_ticks) * 2_u128 * delta_bp;
    let offset = (numerator + 5000_u128) / 10_000_u128;
    i64::try_from(offset).map_err(|_| EuclideanRotateError::TickOverflow)
}

pub fn build_euclidean_steps(
    spec: &EuclideanPatternSpec,
    ppq: u64,
) -> Result<Vec<EuclideanStep>, EuclideanRotateError> {
    spec.validate()?;
    let base_pattern = bjorklund_pattern(spec.steps, spec.pulses)?;
    let rotated = rotate_pattern(&base_pattern, spec.rotation);
    let base_step_ticks = step_duration_ticks(ppq, spec.grid_division)?;
    let gate_ticks =
        ((u128::from(base_step_ticks) * u128::from(spec.gate_permille)) / 1000_u128).max(1) as u64;

    let mut steps = Vec::with_capacity(spec.steps);
    let mut pulse_count = 0_usize;
    for (idx, &active) in rotated.iter().enumerate() {
        let offset_ticks = swing_offset_ticks(idx, base_step_ticks, spec.swing_percent_bp)?;
        if active {
            let role = match spec.accent_every {
                Some(interval) if pulse_count.is_multiple_of(interval) => StepRole::Accent,
                _ => StepRole::Normal,
            };
            let velocity = match role {
                StepRole::Accent => spec.accent_velocity,
                StepRole::Normal => spec.normal_velocity,
                StepRole::Ghost => spec.ghost_velocity,
                StepRole::Rest => 0,
            };
            pulse_count += 1;
            steps.push(EuclideanStep {
                index: idx,
                active: true,
                role,
                velocity,
                probability_permille: MAX_PROBABILITY_PERMILLE,
                offset_ticks,
                gate_ticks,
            });
        } else {
            steps.push(EuclideanStep {
                index: idx,
                active: false,
                role: StepRole::Rest,
                velocity: 0,
                probability_permille: MAX_PROBABILITY_PERMILLE,
                offset_ticks,
                gate_ticks: 0,
            });
        }
    }
    Ok(steps)
}

pub fn deterministic_should_trigger(
    seed: u64,
    lane_id: u32,
    step_index: usize,
    cycle: usize,
    probability_permille: u16,
) -> bool {
    if probability_permille == 0 {
        return false;
    }
    if probability_permille >= MAX_PROBABILITY_PERMILLE {
        return true;
    }
    let mut state = seed
        ^ (u64::from(lane_id).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        ^ ((step_index as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        ^ ((cycle as u64).wrapping_mul(0x94D0_49BB_1331_11EB));
    state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let bucket = (z % 1000_u64) as u16;
    bucket < probability_permille
}

pub fn preset_pattern_specs() -> BTreeMap<String, EuclideanPatternSpec> {
    let mut presets = BTreeMap::new();
    let entries: [(&str, usize, usize, u8, i32, u8); 7] = [
        ("tresillo_3_8", 8, 3, 36, 0, 8),
        ("cinquillo_5_8", 8, 5, 38, 0, 8),
        ("bossa_nova_5_16", 16, 5, 37, 0, 16),
        ("samba_7_16", 16, 7, 39, 0, 16),
        ("west_african_bell_7_12", 12, 7, 56, 0, 12),
        ("afro_cuban_4_12", 12, 4, 42, 0, 12),
        ("four_on_floor_4_16", 16, 4, 36, 0, 16),
    ];
    for (name, steps, pulses, pitch, rotation, grid_division) in entries {
        if let Ok(mut spec) = EuclideanPatternSpec::new(steps, pulses, pitch) {
            spec.rotation = rotation;
            spec.grid_division = grid_division;
            presets.insert(name.to_owned(), spec);
        }
    }
    presets
}

impl EuclideanSequencerBank {
    pub fn new(ppq: u64) -> Result<Self, EuclideanRotateError> {
        if ppq == 0 {
            return Err(EuclideanRotateError::InvalidPpq { ppq });
        }
        Ok(Self {
            lanes: BTreeMap::new(),
            muted_lanes: BTreeSet::new(),
            ppq,
        })
    }

    pub fn ppq(&self) -> u64 {
        self.ppq
    }

    pub fn insert_lane(
        &mut self,
        lane_id: u32,
        name: String,
        spec: EuclideanPatternSpec,
    ) -> Result<(), EuclideanRotateError> {
        if self.lanes.contains_key(&lane_id) {
            return Err(EuclideanRotateError::DuplicateLaneId { lane_id });
        }
        let steps = build_euclidean_steps(&spec, self.ppq)?;
        self.lanes.insert(
            lane_id,
            EuclideanLane {
                lane_id,
                name,
                spec,
                steps,
            },
        );
        Ok(())
    }

    pub fn lane(&self, lane_id: u32) -> Option<&EuclideanLane> {
        self.lanes.get(&lane_id)
    }

    pub fn rotate_lane(&mut self, lane_id: u32, delta: i32) -> Result<(), EuclideanRotateError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(EuclideanRotateError::MissingLane { lane_id })?;
        let new_rotation = lane.spec.rotation.wrapping_add(delta);
        lane.spec.rotation = new_rotation;
        let old_probs: Vec<u16> = lane.steps.iter().map(|s| s.probability_permille).collect();
        let rebuilt = build_euclidean_steps(&lane.spec, self.ppq)?;
        let len = rebuilt.len() as i64;
        let shift = i64::from(delta).rem_euclid(len) as usize;
        lane.steps = rebuilt
            .into_iter()
            .enumerate()
            .map(|(idx, mut step)| {
                let src = (idx + old_probs.len() - shift) % old_probs.len();
                step.probability_permille = old_probs[src];
                step
            })
            .collect();
        Ok(())
    }

    pub fn set_lane_muted(
        &mut self,
        lane_id: u32,
        muted: bool,
    ) -> Result<(), EuclideanRotateError> {
        if !self.lanes.contains_key(&lane_id) {
            return Err(EuclideanRotateError::MissingLane { lane_id });
        }
        if muted {
            self.muted_lanes.insert(lane_id);
        } else {
            self.muted_lanes.remove(&lane_id);
        }
        Ok(())
    }

    pub fn set_step_probability(
        &mut self,
        lane_id: u32,
        step_index: usize,
        probability_permille: u16,
    ) -> Result<(), EuclideanRotateError> {
        if probability_permille > MAX_PROBABILITY_PERMILLE {
            return Err(EuclideanRotateError::InvalidProbabilityPermille {
                probability_permille,
            });
        }
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(EuclideanRotateError::MissingLane { lane_id })?;
        let step_count = lane.steps.len();
        let step =
            lane.steps
                .get_mut(step_index)
                .ok_or(EuclideanRotateError::StepIndexOutOfRange {
                    index: step_index,
                    steps: step_count,
                })?;
        step.probability_permille = probability_permille;
        Ok(())
    }

    pub fn active_lane_ids(&self) -> Vec<u32> {
        self.lanes
            .keys()
            .copied()
            .filter(|id| !self.muted_lanes.contains(id))
            .collect()
    }

    pub fn muted_lane_ids(&self) -> BTreeSet<u32> {
        self.muted_lanes.clone()
    }

    pub fn render_cycle_events(
        &self,
        start_tick: u64,
        cycles: usize,
    ) -> Result<Vec<ScheduledStepEvent>, EuclideanRotateError> {
        let mut events = Vec::new();
        for (&lane_id, lane) in &self.lanes {
            if self.muted_lanes.contains(&lane_id) {
                continue;
            }
            let base_step_ticks = step_duration_ticks(self.ppq, lane.spec.grid_division)?;
            let cycle_ticks = base_step_ticks
                .checked_mul(lane.steps.len() as u64)
                .ok_or(EuclideanRotateError::TickOverflow)?;
            let mut pulse_ordinal = 0_usize;
            for cycle_idx in 0..cycles {
                let cycle_offset = cycle_ticks
                    .checked_mul(cycle_idx as u64)
                    .ok_or(EuclideanRotateError::TickOverflow)?;
                let cycle_start = start_tick
                    .checked_add(cycle_offset)
                    .ok_or(EuclideanRotateError::TickOverflow)?;
                for step in &lane.steps {
                    if !step.active {
                        continue;
                    }
                    let step_pos = base_step_ticks
                        .checked_mul(step.index as u64)
                        .ok_or(EuclideanRotateError::TickOverflow)?;
                    let raw_tick = cycle_start
                        .checked_add(step_pos)
                        .ok_or(EuclideanRotateError::TickOverflow)?;
                    let adjusted = i128::from(raw_tick) + i128::from(step.offset_ticks);
                    let final_tick = if adjusted < 0 {
                        0_u64
                    } else {
                        u64::try_from(adjusted).map_err(|_| EuclideanRotateError::TickOverflow)?
                    };
                    events.push(ScheduledStepEvent {
                        lane_id,
                        step_index: step.index,
                        pulse_ordinal,
                        pitch: lane.spec.pitch,
                        velocity: step.velocity,
                        role: step.role,
                        start_tick: final_tick,
                        duration_ticks: step.gate_ticks,
                        probability_permille: step.probability_permille,
                    });
                    pulse_ordinal += 1;
                }
            }
        }
        events.sort_by_key(|ev| (ev.start_tick, ev.lane_id, ev.step_index));
        Ok(events)
    }

    pub fn collision_ticks(
        &self,
        start_tick: u64,
        cycles: usize,
    ) -> Result<BTreeMap<u64, Vec<u32>>, EuclideanRotateError> {
        let events = self.render_cycle_events(start_tick, cycles)?;
        let mut by_tick: BTreeMap<u64, Vec<u32>> = BTreeMap::new();
        for ev in events {
            by_tick.entry(ev.start_tick).or_default().push(ev.lane_id);
        }
        let collisions: BTreeMap<u64, Vec<u32>> = by_tick
            .into_iter()
            .filter(|(_, lanes)| lanes.len() > 1)
            .collect();
        Ok(collisions)
    }

    pub fn summary_by_lane(&self) -> BTreeMap<u32, EuclideanPatternMetrics> {
        let mut summary = BTreeMap::new();
        for (&lane_id, lane) in &self.lanes {
            let bits: Vec<bool> = lane.steps.iter().map(|step| step.active).collect();
            summary.insert(lane_id, analyze_pattern(&bits));
        }
        summary
    }
}

#[cfg(test)]
mod tests;
