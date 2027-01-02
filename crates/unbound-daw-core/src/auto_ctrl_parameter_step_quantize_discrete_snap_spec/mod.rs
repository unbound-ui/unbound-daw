use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepQuantizeSpecError {
    EmptyParameterId,
    EmptyDisplayName,
    DuplicateParameterId(String),
    ParameterNotFound(String),
    ParameterLocked(String),
    TooFewEnumItems(usize),
    InvalidItemIndex { expected: usize, actual: usize },
    EmptyItemLabel(usize),
    DuplicateItemCode(i64),
    DuplicateItemLabel(String),
    NonFiniteValue(&'static str),
    CenterOutOfRange { index: usize, value: String },
    CentersNotStrictlyAscending { index: usize },
    InputOutOfRange { value: String },
    InvalidHysteresisRatio(String),
    InvalidThresholdRatio(&'static str, String),
    ThresholdOrderInvalid,
    InvalidStepCount(usize),
    InvalidStepIndex { index: usize, len: usize },
    NonMonotonicFrame { previous: u64, current: u64 },
    InvalidMaxHistory,
}

impl fmt::Display for StepQuantizeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyParameterId => write!(f, "参数标识不能为空"),
            Self::EmptyDisplayName => write!(f, "参数显示名称不能为空"),
            Self::DuplicateParameterId(id) => write!(f, "参数标识重复：{id}"),
            Self::ParameterNotFound(id) => write!(f, "未找到参数：{id}"),
            Self::ParameterLocked(id) => write!(f, "参数已锁定，拒绝修改：{id}"),
            Self::TooFewEnumItems(n) => write!(f, "离散枚举至少需要 2 个阶梯项，当前：{n}"),
            Self::InvalidItemIndex { expected, actual } => {
                write!(f, "枚举索引不连续：期望 {expected}，实际 {actual}")
            }
            Self::EmptyItemLabel(idx) => write!(f, "第 {idx} 个枚举项标签不能为空"),
            Self::DuplicateItemCode(code) => write!(f, "枚举编码重复：{code}"),
            Self::DuplicateItemLabel(label) => write!(f, "枚举标签重复：{label}"),
            Self::NonFiniteValue(field) => write!(f, "字段 {field} 包含非有限浮点数"),
            Self::CenterOutOfRange { index, value } => {
                write!(
                    f,
                    "第 {index} 项归一化中心值越界：{value}（要求 0.0..=1.0）"
                )
            }
            Self::CentersNotStrictlyAscending { index } => {
                write!(f, "第 {index} 项归一化中心值必须严格大于前一项")
            }
            Self::InputOutOfRange { value } => {
                write!(f, "输入归一化值越界：{value}（要求 0.0..=1.0）")
            }
            Self::InvalidHysteresisRatio(value) => {
                write!(f, "迟滞死区比例无效：{value}（要求 0.0..0.45）")
            }
            Self::InvalidThresholdRatio(field, value) => {
                write!(f, "阈值比例 {field} 无效：{value}（要求严格位于 0.0..1.0）")
            }
            Self::ThresholdOrderInvalid => {
                write!(f, "上行跳变阈值比例不能小于下行跳变阈值比例")
            }
            Self::InvalidStepCount(n) => write!(f, "均匀阶梯数量至少为 2，当前：{n}"),
            Self::InvalidStepIndex { index, len } => {
                write!(f, "阶梯索引越界：{index}（有效范围 0..{len}）")
            }
            Self::NonMonotonicFrame { previous, current } => {
                write!(f, "采样帧序号未单调递增：前值 {previous}，当前 {current}")
            }
            Self::InvalidMaxHistory => write!(f, "历史记录容量必须大于 0"),
        }
    }
}

impl Error for StepQuantizeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapDirection {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThresholdMode {
    SymmetricMidpoint,
    CustomMidpoint(f64),
    Asymmetric {
        up_threshold_ratio: f64,
        down_threshold_ratio: f64,
    },
}

impl ThresholdMode {
    pub fn resolve_ratios(self) -> Result<(f64, f64), StepQuantizeSpecError> {
        match self {
            Self::SymmetricMidpoint => Ok((0.5, 0.5)),
            Self::CustomMidpoint(ratio) => {
                if !ratio.is_finite() {
                    return Err(StepQuantizeSpecError::NonFiniteValue("midpoint_ratio"));
                }
                if ratio <= 0.0 || ratio >= 1.0 {
                    return Err(StepQuantizeSpecError::InvalidThresholdRatio(
                        "midpoint_ratio",
                        format!("{ratio:.6}"),
                    ));
                }
                Ok((ratio, ratio))
            }
            Self::Asymmetric {
                up_threshold_ratio,
                down_threshold_ratio,
            } => {
                if !up_threshold_ratio.is_finite() {
                    return Err(StepQuantizeSpecError::NonFiniteValue("up_threshold_ratio"));
                }
                if !down_threshold_ratio.is_finite() {
                    return Err(StepQuantizeSpecError::NonFiniteValue(
                        "down_threshold_ratio",
                    ));
                }
                if up_threshold_ratio <= 0.0 || up_threshold_ratio >= 1.0 {
                    return Err(StepQuantizeSpecError::InvalidThresholdRatio(
                        "up_threshold_ratio",
                        format!("{up_threshold_ratio:.6}"),
                    ));
                }
                if down_threshold_ratio <= 0.0 || down_threshold_ratio >= 1.0 {
                    return Err(StepQuantizeSpecError::InvalidThresholdRatio(
                        "down_threshold_ratio",
                        format!("{down_threshold_ratio:.6}"),
                    ));
                }
                if up_threshold_ratio < down_threshold_ratio {
                    return Err(StepQuantizeSpecError::ThresholdOrderInvalid);
                }
                Ok((up_threshold_ratio, down_threshold_ratio))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepDistribution {
    Uniform,
    ExplicitCenters,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumStepItem {
    pub index: usize,
    pub code: i64,
    pub label: String,
    pub normalized_center: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscreteEnumSpec {
    param_id: String,
    display_name: String,
    items: Vec<EnumStepItem>,
    by_code: BTreeMap<i64, usize>,
    by_label: BTreeMap<String, usize>,
    distribution: StepDistribution,
}

impl DiscreteEnumSpec {
    pub fn from_uniform_labels(
        param_id: impl Into<String>,
        display_name: impl Into<String>,
        entries: Vec<(i64, String)>,
    ) -> Result<Self, StepQuantizeSpecError> {
        let count = entries.len();
        if count < 2 {
            return Err(StepQuantizeSpecError::InvalidStepCount(count));
        }
        let denom = (count - 1) as f64;
        let items = entries
            .into_iter()
            .enumerate()
            .map(|(index, (code, label))| EnumStepItem {
                index,
                code,
                label,
                normalized_center: (index as f64) / denom,
            })
            .collect();
        Self::build(
            param_id.into(),
            display_name.into(),
            items,
            StepDistribution::Uniform,
        )
    }

    pub fn from_explicit_items(
        param_id: impl Into<String>,
        display_name: impl Into<String>,
        items: Vec<EnumStepItem>,
    ) -> Result<Self, StepQuantizeSpecError> {
        Self::build(
            param_id.into(),
            display_name.into(),
            items,
            StepDistribution::ExplicitCenters,
        )
    }

    fn build(
        param_id: String,
        display_name: String,
        items: Vec<EnumStepItem>,
        distribution: StepDistribution,
    ) -> Result<Self, StepQuantizeSpecError> {
        if param_id.trim().is_empty() {
            return Err(StepQuantizeSpecError::EmptyParameterId);
        }
        if display_name.trim().is_empty() {
            return Err(StepQuantizeSpecError::EmptyDisplayName);
        }
        if items.len() < 2 {
            return Err(StepQuantizeSpecError::TooFewEnumItems(items.len()));
        }

        let mut by_code = BTreeMap::new();
        let mut by_label = BTreeMap::new();
        let mut prev_center: Option<f64> = None;

        for (expected_idx, item) in items.iter().enumerate() {
            if item.index != expected_idx {
                return Err(StepQuantizeSpecError::InvalidItemIndex {
                    expected: expected_idx,
                    actual: item.index,
                });
            }
            if item.label.trim().is_empty() {
                return Err(StepQuantizeSpecError::EmptyItemLabel(expected_idx));
            }
            if !item.normalized_center.is_finite() {
                return Err(StepQuantizeSpecError::NonFiniteValue("normalized_center"));
            }
            if item.normalized_center < 0.0 || item.normalized_center > 1.0 {
                return Err(StepQuantizeSpecError::CenterOutOfRange {
                    index: expected_idx,
                    value: format!("{:.6}", item.normalized_center),
                });
            }
            if let Some(prev) = prev_center
                && item.normalized_center <= prev
            {
                return Err(StepQuantizeSpecError::CentersNotStrictlyAscending {
                    index: expected_idx,
                });
            }
            if by_code.insert(item.code, expected_idx).is_some() {
                return Err(StepQuantizeSpecError::DuplicateItemCode(item.code));
            }
            if by_label.insert(item.label.clone(), expected_idx).is_some() {
                return Err(StepQuantizeSpecError::DuplicateItemLabel(
                    item.label.clone(),
                ));
            }
            prev_center = Some(item.normalized_center);
        }

        Ok(Self {
            param_id,
            display_name,
            items,
            by_code,
            by_label,
            distribution,
        })
    }

    pub fn param_id(&self) -> &str {
        &self.param_id
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub fn distribution(&self) -> StepDistribution {
        self.distribution
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[EnumStepItem] {
        &self.items
    }

    pub fn item_at(&self, index: usize) -> Result<&EnumStepItem, StepQuantizeSpecError> {
        self.items
            .get(index)
            .ok_or(StepQuantizeSpecError::InvalidStepIndex {
                index,
                len: self.items.len(),
            })
    }

    pub fn index_by_code(&self, code: i64) -> Option<usize> {
        self.by_code.get(&code).copied()
    }

    pub fn index_by_label(&self, label: &str) -> Option<usize> {
        self.by_label.get(label).copied()
    }

    pub fn segment_midpoint(
        &self,
        lower_index: usize,
        ratio: f64,
    ) -> Result<f64, StepQuantizeSpecError> {
        if lower_index + 1 >= self.items.len() {
            return Err(StepQuantizeSpecError::InvalidStepIndex {
                index: lower_index,
                len: self.items.len() - 1,
            });
        }
        if !ratio.is_finite() {
            return Err(StepQuantizeSpecError::NonFiniteValue("ratio"));
        }
        let low = self.items[lower_index].normalized_center;
        let high = self.items[lower_index + 1].normalized_center;
        Ok(low + (high - low) * ratio)
    }

    pub fn snap_static(
        &self,
        raw_normalized: f64,
        direction: SnapDirection,
        midpoint_ratio: f64,
        clamp_input: bool,
    ) -> Result<usize, StepQuantizeSpecError> {
        let val = normalize_input(raw_normalized, clamp_input)?;
        if !midpoint_ratio.is_finite() {
            return Err(StepQuantizeSpecError::NonFiniteValue("midpoint_ratio"));
        }
        if midpoint_ratio <= 0.0 || midpoint_ratio >= 1.0 {
            return Err(StepQuantizeSpecError::InvalidThresholdRatio(
                "midpoint_ratio",
                format!("{midpoint_ratio:.6}"),
            ));
        }

        match direction {
            SnapDirection::Floor => {
                let mut selected = 0usize;
                for (i, item) in self.items.iter().enumerate() {
                    if val >= item.normalized_center {
                        selected = i;
                    } else {
                        break;
                    }
                }
                Ok(selected)
            }
            SnapDirection::Ceil => {
                for (i, item) in self.items.iter().enumerate() {
                    if val <= item.normalized_center {
                        return Ok(i);
                    }
                }
                Ok(self.items.len() - 1)
            }
            SnapDirection::Nearest => {
                for i in 0..(self.items.len() - 1) {
                    let low = self.items[i].normalized_center;
                    let high = self.items[i + 1].normalized_center;
                    let mid = low + (high - low) * midpoint_ratio;
                    if val < mid {
                        return Ok(i);
                    }
                }
                Ok(self.items.len() - 1)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HysteresisDebounceConfig {
    pub hysteresis_ratio: f64,
    pub threshold_mode: ThresholdMode,
    pub debounce_min_frames: u64,
    pub debounce_min_hits: u32,
    pub snap_direction: SnapDirection,
    pub clamp_input: bool,
    pub reset_debounce_on_return: bool,
}

impl Default for HysteresisDebounceConfig {
    fn default() -> Self {
        Self {
            hysteresis_ratio: 0.08,
            threshold_mode: ThresholdMode::SymmetricMidpoint,
            debounce_min_frames: 0,
            debounce_min_hits: 1,
            snap_direction: SnapDirection::Nearest,
            clamp_input: true,
            reset_debounce_on_return: true,
        }
    }
}

impl HysteresisDebounceConfig {
    pub fn validate(&self) -> Result<(f64, f64), StepQuantizeSpecError> {
        if !self.hysteresis_ratio.is_finite() {
            return Err(StepQuantizeSpecError::NonFiniteValue("hysteresis_ratio"));
        }
        if self.hysteresis_ratio < 0.0 || self.hysteresis_ratio >= 0.45 {
            return Err(StepQuantizeSpecError::InvalidHysteresisRatio(format!(
                "{:.6}",
                self.hysteresis_ratio
            )));
        }
        self.threshold_mode.resolve_ratios()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantizeSampleInput {
    pub raw_normalized: f64,
    pub sample_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapDecisionReason {
    InitialLock,
    WithinCurrentStep,
    HeldByHysteresis,
    HeldByDebounceFrames,
    HeldByDebounceHits,
    SnappedUp,
    SnappedDown,
    DirectJumpMultiStep,
    ForcedSync,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeDecision {
    pub param_id: String,
    pub input_normalized: f64,
    pub clamped_normalized: f64,
    pub raw_nearest_index: usize,
    pub active_index: usize,
    pub active_code: i64,
    pub active_label: String,
    pub snapped_normalized: f64,
    pub changed: bool,
    pub reason: SnapDecisionReason,
    pub distance_to_midpoint: f64,
    pub sample_frame: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepTransitionRecord {
    pub sequence: u64,
    pub sample_frame: u64,
    pub from_index: usize,
    pub to_index: usize,
    pub trigger_normalized: f64,
    pub reason: SnapDecisionReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuantizeStats {
    pub total_samples: u64,
    pub accepted_transitions: u64,
    pub suppressed_by_hysteresis: u64,
    pub suppressed_by_debounce_frames: u64,
    pub suppressed_by_debounce_hits: u64,
    pub up_transitions: u64,
    pub down_transitions: u64,
    pub multi_step_jumps: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterQuantizeLane {
    spec: DiscreteEnumSpec,
    config: HysteresisDebounceConfig,
    up_ratio: f64,
    down_ratio: f64,
    active_index: usize,
    last_frame: Option<u64>,
    last_transition_frame: u64,
    pending_target: Option<usize>,
    pending_hits: u32,
    transition_seq: u64,
    max_history: usize,
    history: Vec<StepTransitionRecord>,
    stats: QuantizeStats,
    locked: bool,
}

impl ParameterQuantizeLane {
    pub fn new(
        spec: DiscreteEnumSpec,
        config: HysteresisDebounceConfig,
        initial_index: usize,
        max_history: usize,
    ) -> Result<Self, StepQuantizeSpecError> {
        let (up_ratio, down_ratio) = config.validate()?;
        if initial_index >= spec.len() {
            return Err(StepQuantizeSpecError::InvalidStepIndex {
                index: initial_index,
                len: spec.len(),
            });
        }
        if max_history == 0 {
            return Err(StepQuantizeSpecError::InvalidMaxHistory);
        }
        Ok(Self {
            spec,
            config,
            up_ratio,
            down_ratio,
            active_index: initial_index,
            last_frame: None,
            last_transition_frame: 0,
            pending_target: None,
            pending_hits: 0,
            transition_seq: 0,
            max_history,
            history: Vec::new(),
            stats: QuantizeStats::default(),
            locked: false,
        })
    }

    pub fn spec(&self) -> &DiscreteEnumSpec {
        &self.spec
    }

    pub fn config(&self) -> &HysteresisDebounceConfig {
        &self.config
    }

    pub fn active_index(&self) -> usize {
        self.active_index
    }

    pub fn current_item(&self) -> &EnumStepItem {
        &self.spec.items[self.active_index]
    }

    pub fn stats(&self) -> &QuantizeStats {
        &self.stats
    }

    pub fn history(&self) -> &[StepTransitionRecord] {
        &self.history
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn update_config(
        &mut self,
        config: HysteresisDebounceConfig,
    ) -> Result<(), StepQuantizeSpecError> {
        if self.locked {
            return Err(StepQuantizeSpecError::ParameterLocked(
                self.spec.param_id.clone(),
            ));
        }
        let (up_ratio, down_ratio) = config.validate()?;
        self.config = config;
        self.up_ratio = up_ratio;
        self.down_ratio = down_ratio;
        self.pending_target = None;
        self.pending_hits = 0;
        Ok(())
    }

    pub fn reset(&mut self, initial_index: usize) -> Result<(), StepQuantizeSpecError> {
        if self.locked {
            return Err(StepQuantizeSpecError::ParameterLocked(
                self.spec.param_id.clone(),
            ));
        }
        if initial_index >= self.spec.len() {
            return Err(StepQuantizeSpecError::InvalidStepIndex {
                index: initial_index,
                len: self.spec.len(),
            });
        }
        self.active_index = initial_index;
        self.last_frame = None;
        self.last_transition_frame = 0;
        self.pending_target = None;
        self.pending_hits = 0;
        self.transition_seq = 0;
        self.history.clear();
        self.stats = QuantizeStats::default();
        Ok(())
    }

    pub fn active_bounds(&self) -> (Option<f64>, Option<f64>) {
        let lower = if self.active_index > 0 {
            let low = self.spec.items[self.active_index - 1].normalized_center;
            let cur = self.spec.items[self.active_index].normalized_center;
            let span = cur - low;
            let mid = low + span * self.down_ratio;
            let h = span * self.config.hysteresis_ratio;
            Some((mid - h).max(low))
        } else {
            None
        };
        let upper = if self.active_index + 1 < self.spec.len() {
            let cur = self.spec.items[self.active_index].normalized_center;
            let high = self.spec.items[self.active_index + 1].normalized_center;
            let span = high - cur;
            let mid = cur + span * self.up_ratio;
            let h = span * self.config.hysteresis_ratio;
            Some((mid + h).min(high))
        } else {
            None
        };
        (lower, upper)
    }

    pub fn force_step(
        &mut self,
        target_index: usize,
        sample_frame: u64,
    ) -> Result<QuantizeDecision, StepQuantizeSpecError> {
        if self.locked {
            return Err(StepQuantizeSpecError::ParameterLocked(
                self.spec.param_id.clone(),
            ));
        }
        if target_index >= self.spec.len() {
            return Err(StepQuantizeSpecError::InvalidStepIndex {
                index: target_index,
                len: self.spec.len(),
            });
        }
        if let Some(prev) = self.last_frame
            && sample_frame < prev
        {
            return Err(StepQuantizeSpecError::NonMonotonicFrame {
                previous: prev,
                current: sample_frame,
            });
        }

        let from = self.active_index;
        let changed = from != target_index;
        self.active_index = target_index;
        self.last_frame = Some(sample_frame);
        self.pending_target = None;
        self.pending_hits = 0;

        let snapped = self.spec.items[target_index].normalized_center;
        if changed {
            self.last_transition_frame = sample_frame;
            self.stats.accepted_transitions += 1;
            self.record_transition(
                sample_frame,
                from,
                target_index,
                snapped,
                SnapDecisionReason::ForcedSync,
            );
        }

        let item = &self.spec.items[self.active_index];
        Ok(QuantizeDecision {
            param_id: self.spec.param_id.clone(),
            input_normalized: snapped,
            clamped_normalized: snapped,
            raw_nearest_index: target_index,
            active_index: self.active_index,
            active_code: item.code,
            active_label: item.label.clone(),
            snapped_normalized: item.normalized_center,
            changed,
            reason: SnapDecisionReason::ForcedSync,
            distance_to_midpoint: 0.0,
            sample_frame,
        })
    }

    pub fn process_sample(
        &mut self,
        input: QuantizeSampleInput,
    ) -> Result<QuantizeDecision, StepQuantizeSpecError> {
        let clamped = normalize_input(input.raw_normalized, self.config.clamp_input)?;
        if let Some(prev) = self.last_frame
            && input.sample_frame < prev
        {
            return Err(StepQuantizeSpecError::NonMonotonicFrame {
                previous: prev,
                current: input.sample_frame,
            });
        }

        let is_first = self.last_frame.is_none();
        self.last_frame = Some(input.sample_frame);
        self.stats.total_samples += 1;

        let mid_ratio = 0.5 * (self.up_ratio + self.down_ratio);
        let raw_nearest_index =
            self.spec
                .snap_static(clamped, self.config.snap_direction, mid_ratio, true)?;
        let distance_to_midpoint = self.nearest_midpoint_distance(clamped);

        if self.locked {
            let item = &self.spec.items[self.active_index];
            return Ok(QuantizeDecision {
                param_id: self.spec.param_id.clone(),
                input_normalized: input.raw_normalized,
                clamped_normalized: clamped,
                raw_nearest_index,
                active_index: self.active_index,
                active_code: item.code,
                active_label: item.label.clone(),
                snapped_normalized: item.normalized_center,
                changed: false,
                reason: SnapDecisionReason::WithinCurrentStep,
                distance_to_midpoint,
                sample_frame: input.sample_frame,
            });
        }

        let (lower_bound, upper_bound) = self.active_bounds();
        let candidate = self.evaluate_hysteresis_candidate(clamped, lower_bound, upper_bound);

        let (changed, reason) = match candidate {
            None => {
                if self.config.reset_debounce_on_return {
                    self.pending_target = None;
                    self.pending_hits = 0;
                }
                if raw_nearest_index != self.active_index {
                    self.stats.suppressed_by_hysteresis += 1;
                    (false, SnapDecisionReason::HeldByHysteresis)
                } else if is_first {
                    (false, SnapDecisionReason::InitialLock)
                } else {
                    (false, SnapDecisionReason::WithinCurrentStep)
                }
            }
            Some(target_index) => {
                if self.pending_target == Some(target_index) {
                    self.pending_hits = self.pending_hits.saturating_add(1);
                } else {
                    self.pending_target = Some(target_index);
                    self.pending_hits = 1;
                }

                let min_hits = self.config.debounce_min_hits.max(1);
                let elapsed = input
                    .sample_frame
                    .saturating_sub(self.last_transition_frame);
                let frame_ok = self.stats.accepted_transitions == 0
                    || elapsed >= self.config.debounce_min_frames;

                if !frame_ok {
                    self.stats.suppressed_by_debounce_frames += 1;
                    (false, SnapDecisionReason::HeldByDebounceFrames)
                } else if self.pending_hits < min_hits {
                    self.stats.suppressed_by_debounce_hits += 1;
                    (false, SnapDecisionReason::HeldByDebounceHits)
                } else {
                    let from = self.active_index;
                    let delta = target_index.abs_diff(from);
                    let snap_reason = if delta > 1 {
                        self.stats.multi_step_jumps += 1;
                        SnapDecisionReason::DirectJumpMultiStep
                    } else if target_index > from {
                        self.stats.up_transitions += 1;
                        SnapDecisionReason::SnappedUp
                    } else {
                        self.stats.down_transitions += 1;
                        SnapDecisionReason::SnappedDown
                    };

                    self.active_index = target_index;
                    self.last_transition_frame = input.sample_frame;
                    self.pending_target = None;
                    self.pending_hits = 0;
                    self.stats.accepted_transitions += 1;
                    self.record_transition(
                        input.sample_frame,
                        from,
                        target_index,
                        clamped,
                        snap_reason,
                    );
                    (true, snap_reason)
                }
            }
        };

        let item = &self.spec.items[self.active_index];
        Ok(QuantizeDecision {
            param_id: self.spec.param_id.clone(),
            input_normalized: input.raw_normalized,
            clamped_normalized: clamped,
            raw_nearest_index,
            active_index: self.active_index,
            active_code: item.code,
            active_label: item.label.clone(),
            snapped_normalized: item.normalized_center,
            changed,
            reason,
            distance_to_midpoint,
            sample_frame: input.sample_frame,
        })
    }

    fn evaluate_hysteresis_candidate(
        &self,
        val: f64,
        lower_bound: Option<f64>,
        upper_bound: Option<f64>,
    ) -> Option<usize> {
        if let Some(upper) = upper_bound
            && val >= upper
        {
            let mut target = self.active_index + 1;
            while target + 1 < self.spec.len() {
                let cur = self.spec.items[target].normalized_center;
                let high = self.spec.items[target + 1].normalized_center;
                let span = high - cur;
                let threshold =
                    (cur + span * (self.up_ratio + self.config.hysteresis_ratio)).min(high);
                if val >= threshold {
                    target += 1;
                } else {
                    break;
                }
            }
            return Some(target);
        }

        if let Some(lower) = lower_bound
            && val <= lower
        {
            let mut target = self.active_index - 1;
            while target > 0 {
                let low = self.spec.items[target - 1].normalized_center;
                let cur = self.spec.items[target].normalized_center;
                let span = cur - low;
                let threshold =
                    (low + span * (self.down_ratio - self.config.hysteresis_ratio)).max(low);
                if val <= threshold {
                    target -= 1;
                } else {
                    break;
                }
            }
            return Some(target);
        }

        None
    }

    fn nearest_midpoint_distance(&self, val: f64) -> f64 {
        let mut best = f64::INFINITY;
        for i in 0..(self.spec.len() - 1) {
            let low = self.spec.items[i].normalized_center;
            let high = self.spec.items[i + 1].normalized_center;
            let span = high - low;
            let ratio = if self.active_index <= i {
                self.up_ratio
            } else {
                self.down_ratio
            };
            let mid = low + span * ratio;
            let dist = (val - mid).abs();
            if dist < best {
                best = dist;
            }
        }
        best
    }

    fn record_transition(
        &mut self,
        sample_frame: u64,
        from_index: usize,
        to_index: usize,
        trigger_normalized: f64,
        reason: SnapDecisionReason,
    ) {
        self.transition_seq = self.transition_seq.saturating_add(1);
        if self.history.len() == self.max_history {
            self.history.remove(0);
        }
        self.history.push(StepTransitionRecord {
            sequence: self.transition_seq,
            sample_frame,
            from_index,
            to_index,
            trigger_normalized,
            reason,
        });
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        for b in self.spec.param_id.as_bytes() {
            hash = fnv1a_byte(hash, *b);
        }
        for item in &self.spec.items {
            for b in item.code.to_le_bytes() {
                hash = fnv1a_byte(hash, b);
            }
            for b in item.normalized_center.to_bits().to_le_bytes() {
                hash = fnv1a_byte(hash, b);
            }
        }
        for b in (self.active_index as u64).to_le_bytes() {
            hash = fnv1a_byte(hash, b);
        }
        for b in self.up_ratio.to_bits().to_le_bytes() {
            hash = fnv1a_byte(hash, b);
        }
        for b in self.down_ratio.to_bits().to_le_bytes() {
            hash = fnv1a_byte(hash, b);
        }
        for b in self.config.hysteresis_ratio.to_bits().to_le_bytes() {
            hash = fnv1a_byte(hash, b);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySummary {
    pub lane_count: usize,
    pub locked_count: usize,
    pub total_samples: u64,
    pub total_transitions: u64,
    pub total_suppressed: u64,
    pub fingerprint: u64,
}

#[derive(Debug, Default)]
pub struct DiscreteSnapRegistry {
    lanes: BTreeMap<String, ParameterQuantizeLane>,
    locked_ids: BTreeSet<String>,
}

impl DiscreteSnapRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_lane(
        &mut self,
        lane: ParameterQuantizeLane,
    ) -> Result<(), StepQuantizeSpecError> {
        let id = lane.spec().param_id().to_string();
        if self.lanes.contains_key(&id) {
            return Err(StepQuantizeSpecError::DuplicateParameterId(id));
        }
        if lane.is_locked() {
            self.locked_ids.insert(id.clone());
        }
        self.lanes.insert(id, lane);
        Ok(())
    }

    pub fn unregister_lane(
        &mut self,
        param_id: &str,
    ) -> Result<ParameterQuantizeLane, StepQuantizeSpecError> {
        if self.locked_ids.contains(param_id) {
            return Err(StepQuantizeSpecError::ParameterLocked(param_id.to_string()));
        }
        self.lanes
            .remove(param_id)
            .ok_or_else(|| StepQuantizeSpecError::ParameterNotFound(param_id.to_string()))
    }

    pub fn lane(&self, param_id: &str) -> Option<&ParameterQuantizeLane> {
        self.lanes.get(param_id)
    }

    pub fn lane_mut(
        &mut self,
        param_id: &str,
    ) -> Result<&mut ParameterQuantizeLane, StepQuantizeSpecError> {
        self.lanes
            .get_mut(param_id)
            .ok_or_else(|| StepQuantizeSpecError::ParameterNotFound(param_id.to_string()))
    }

    pub fn set_lock(&mut self, param_id: &str, locked: bool) -> Result<(), StepQuantizeSpecError> {
        let lane = self
            .lanes
            .get_mut(param_id)
            .ok_or_else(|| StepQuantizeSpecError::ParameterNotFound(param_id.to_string()))?;
        lane.set_locked(locked);
        if locked {
            self.locked_ids.insert(param_id.to_string());
        } else {
            self.locked_ids.remove(param_id);
        }
        Ok(())
    }

    pub fn process_batch(
        &mut self,
        events: &[(String, QuantizeSampleInput)],
    ) -> Result<Vec<QuantizeDecision>, StepQuantizeSpecError> {
        let mut results = Vec::with_capacity(events.len());
        for (id, input) in events {
            let lane = self
                .lanes
                .get_mut(id)
                .ok_or_else(|| StepQuantizeSpecError::ParameterNotFound(id.clone()))?;
            results.push(lane.process_sample(*input)?);
        }
        Ok(results)
    }

    pub fn summary(&self) -> RegistrySummary {
        let mut total_samples = 0u64;
        let mut total_transitions = 0u64;
        let mut total_suppressed = 0u64;
        let mut hash: u64 = 0xcbf29ce484222325;

        for lane in self.lanes.values() {
            let st = lane.stats();
            total_samples = total_samples.saturating_add(st.total_samples);
            total_transitions = total_transitions.saturating_add(st.accepted_transitions);
            total_suppressed = total_suppressed
                .saturating_add(st.suppressed_by_hysteresis)
                .saturating_add(st.suppressed_by_debounce_frames)
                .saturating_add(st.suppressed_by_debounce_hits);
            for b in lane.fingerprint_fnv1a64().to_le_bytes() {
                hash = fnv1a_byte(hash, b);
            }
        }

        RegistrySummary {
            lane_count: self.lanes.len(),
            locked_count: self.locked_ids.len(),
            total_samples,
            total_transitions,
            total_suppressed,
            fingerprint: hash,
        }
    }
}

fn normalize_input(value: f64, clamp_input: bool) -> Result<f64, StepQuantizeSpecError> {
    if !value.is_finite() {
        return Err(StepQuantizeSpecError::NonFiniteValue("raw_normalized"));
    }
    if clamp_input {
        return Ok(value.clamp(0.0, 1.0));
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(StepQuantizeSpecError::InputOutOfRange {
            value: format!("{value:.6}"),
        });
    }
    Ok(value)
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ (byte as u64)).wrapping_mul(0x100000001b3)
}

#[cfg(test)]
mod tests;
