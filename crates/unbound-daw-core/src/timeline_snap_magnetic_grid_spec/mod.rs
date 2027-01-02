use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_BPS: u16 = 10_000;
const MIN_RELEASE_BPS: u16 = 10_000;
const DEFAULT_THRESHOLD_PX: f64 = 10.0;
const DEFAULT_MIN_THRESHOLD_TICKS: i64 = 1;
const DEFAULT_MAX_THRESHOLD_TICKS: i64 = 1_920;
const DEFAULT_MIN_VISIBLE_GRID_PX: f64 = 16.0;
const DEFAULT_RELEASE_MULTIPLIER_BPS: u16 = 13_500;
const DEFAULT_MAGNETIC_STRENGTH_BPS: u16 = 10_000;
const DEFAULT_TIE_WINDOW_TICKS: i64 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapSpecError {
    InvalidPpq(u32),
    InvalidPixelsPerBeat,
    InvalidThresholdConfig(&'static str),
    InvalidGridDivision(&'static str),
    InvalidSwingRatio(u16),
    InvalidMagneticStrength(u16),
    InvalidReleaseMultiplier(u16),
    DuplicateTargetId(u64),
    TargetNotFound(u64),
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for SnapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => write!(f, "无效的每拍滴答数：{ppq}，必须大于 0"),
            Self::InvalidPixelsPerBeat => write!(f, "无效的每拍像素数：必须为大于 0 的有限浮点数"),
            Self::InvalidThresholdConfig(msg) => write!(f, "无效的吸附阈值配置：{msg}"),
            Self::InvalidGridDivision(msg) => write!(f, "无效的网格细分配置：{msg}"),
            Self::InvalidSwingRatio(bps) => {
                write!(f, "无效的摇摆比例基点值：{bps}，允许范围为 0..=10000")
            }
            Self::InvalidMagneticStrength(bps) => {
                write!(f, "无效的磁性吸附强度基点值：{bps}，允许范围为 0..=10000")
            }
            Self::InvalidReleaseMultiplier(bps) => {
                write!(f, "无效的滞回释放倍率基点值：{bps}，必须不小于 10000")
            }
            Self::DuplicateTargetId(id) => write!(f, "重复的吸附目标标识：{id}"),
            Self::TargetNotFound(id) => write!(f, "未找到指定的吸附目标标识：{id}"),
            Self::ArithmeticOverflow(msg) => write!(f, "时间线刻度计算溢出：{msg}"),
        }
    }
}

impl Error for SnapSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapGridMode {
    Absolute,
    Relative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapTargetKind {
    Playhead,
    Marker,
    LoopBoundary,
    RegionStart,
    RegionEnd,
    Transient,
    GridLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapPriorityMode {
    StrictPriorityThenDistance,
    NearestThenPriority,
    PriorityBandTieBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridDivisionSpec {
    pub numerator: u32,
    pub denominator: u32,
    pub triplet: bool,
    pub swing_ratio_bps: u16,
}

impl GridDivisionSpec {
    pub fn new(
        numerator: u32,
        denominator: u32,
        triplet: bool,
        swing_ratio_bps: u16,
    ) -> Result<Self, SnapSpecError> {
        if numerator == 0 {
            return Err(SnapSpecError::InvalidGridDivision("分子必须大于 0"));
        }
        if denominator == 0 {
            return Err(SnapSpecError::InvalidGridDivision("分母必须大于 0"));
        }
        if swing_ratio_bps > MAX_BPS {
            return Err(SnapSpecError::InvalidSwingRatio(swing_ratio_bps));
        }
        Ok(Self {
            numerator,
            denominator,
            triplet,
            swing_ratio_bps,
        })
    }

    pub fn quarter_note() -> Self {
        Self {
            numerator: 1,
            denominator: 4,
            triplet: false,
            swing_ratio_bps: 5_000,
        }
    }

    pub fn step_ticks(&self, ppq: u32) -> Result<i64, SnapSpecError> {
        if ppq == 0 {
            return Err(SnapSpecError::InvalidPpq(ppq));
        }
        let base_num = (ppq as u128)
            .checked_mul(4)
            .and_then(|v| v.checked_mul(self.numerator as u128))
            .ok_or(SnapSpecError::ArithmeticOverflow("计算基础网格分子溢出"))?;
        let base_den = if self.triplet {
            (self.denominator as u128)
                .checked_mul(3)
                .ok_or(SnapSpecError::ArithmeticOverflow("计算三连音分母溢出"))?
        } else {
            self.denominator as u128
        };
        let adjusted_num = if self.triplet {
            base_num
                .checked_mul(2)
                .ok_or(SnapSpecError::ArithmeticOverflow("计算三连音分子溢出"))?
        } else {
            base_num
        };
        let ticks = adjusted_num
            .checked_div(base_den)
            .ok_or(SnapSpecError::ArithmeticOverflow("网格步长除零"))?;
        if ticks == 0 {
            return Err(SnapSpecError::InvalidGridDivision(
                "计算得到的网格步长小于 1 滴答",
            ));
        }
        i64::try_from(ticks)
            .map_err(|_| SnapSpecError::ArithmeticOverflow("网格步长超出 64 位整数范围"))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveGridZoomSpec {
    pub threshold_px: f64,
    pub min_threshold_ticks: i64,
    pub max_threshold_ticks: i64,
    pub min_visible_grid_px: f64,
    pub candidate_divisions: Vec<GridDivisionSpec>,
}

impl AdaptiveGridZoomSpec {
    pub fn default_spec() -> Self {
        Self {
            threshold_px: DEFAULT_THRESHOLD_PX,
            min_threshold_ticks: DEFAULT_MIN_THRESHOLD_TICKS,
            max_threshold_ticks: DEFAULT_MAX_THRESHOLD_TICKS,
            min_visible_grid_px: DEFAULT_MIN_VISIBLE_GRID_PX,
            candidate_divisions: vec![
                GridDivisionSpec {
                    numerator: 1,
                    denominator: 32,
                    triplet: false,
                    swing_ratio_bps: 5_000,
                },
                GridDivisionSpec {
                    numerator: 1,
                    denominator: 16,
                    triplet: false,
                    swing_ratio_bps: 5_000,
                },
                GridDivisionSpec {
                    numerator: 1,
                    denominator: 8,
                    triplet: false,
                    swing_ratio_bps: 5_000,
                },
                GridDivisionSpec::quarter_note(),
                GridDivisionSpec {
                    numerator: 1,
                    denominator: 2,
                    triplet: false,
                    swing_ratio_bps: 5_000,
                },
                GridDivisionSpec {
                    numerator: 1,
                    denominator: 1,
                    triplet: false,
                    swing_ratio_bps: 5_000,
                },
            ],
        }
    }

    pub fn validate(&self) -> Result<(), SnapSpecError> {
        if !self.threshold_px.is_finite() || self.threshold_px <= 0.0 {
            return Err(SnapSpecError::InvalidThresholdConfig(
                "像素吸附阈值必须为正数",
            ));
        }
        if self.min_threshold_ticks <= 0 {
            return Err(SnapSpecError::InvalidThresholdConfig(
                "最小滴答阈值必须大于 0",
            ));
        }
        if self.max_threshold_ticks < self.min_threshold_ticks {
            return Err(SnapSpecError::InvalidThresholdConfig(
                "最大滴答阈值不能小于最小滴答阈值",
            ));
        }
        if !self.min_visible_grid_px.is_finite() || self.min_visible_grid_px <= 0.0 {
            return Err(SnapSpecError::InvalidThresholdConfig(
                "最小可见网格像素间距必须为正数",
            ));
        }
        if self.candidate_divisions.is_empty() {
            return Err(SnapSpecError::InvalidGridDivision(
                "候选网格细分列表不能为空",
            ));
        }
        for div in &self.candidate_divisions {
            let _ = GridDivisionSpec::new(
                div.numerator,
                div.denominator,
                div.triplet,
                div.swing_ratio_bps,
            )?;
        }
        Ok(())
    }

    pub fn threshold_ticks(&self, ppq: u32, pixels_per_beat: f64) -> Result<i64, SnapSpecError> {
        if ppq == 0 {
            return Err(SnapSpecError::InvalidPpq(ppq));
        }
        if !pixels_per_beat.is_finite() || pixels_per_beat <= 0.0 {
            return Err(SnapSpecError::InvalidPixelsPerBeat);
        }
        self.validate()?;
        let raw = (self.threshold_px / pixels_per_beat) * (ppq as f64);
        if !raw.is_finite() {
            return Err(SnapSpecError::ArithmeticOverflow(
                "缩放阈值计算得到非有限数值",
            ));
        }
        let rounded = raw.round();
        let clamped_f64 = rounded
            .max(self.min_threshold_ticks as f64)
            .min(self.max_threshold_ticks as f64);
        Ok(clamped_f64 as i64)
    }

    pub fn resolve_grid_step_ticks(
        &self,
        ppq: u32,
        pixels_per_beat: f64,
    ) -> Result<i64, SnapSpecError> {
        if ppq == 0 {
            return Err(SnapSpecError::InvalidPpq(ppq));
        }
        if !pixels_per_beat.is_finite() || pixels_per_beat <= 0.0 {
            return Err(SnapSpecError::InvalidPixelsPerBeat);
        }
        self.validate()?;
        let mut steps = Vec::with_capacity(self.candidate_divisions.len());
        for div in &self.candidate_divisions {
            steps.push(div.step_ticks(ppq)?);
        }
        steps.sort_unstable();
        steps.dedup();
        let mut fallback = steps[steps.len() - 1];
        for step in steps {
            let px_width = ((step as f64) / (ppq as f64)) * pixels_per_beat;
            if px_width >= self.min_visible_grid_px {
                return Ok(step);
            }
            fallback = step;
        }
        Ok(fallback)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapPriorityPolicy {
    pub priority_ranks: BTreeMap<SnapTargetKind, u16>,
    pub enabled_kinds: BTreeSet<SnapTargetKind>,
    pub mode: SnapPriorityMode,
    pub tie_window_ticks: i64,
    pub magnetic_strength_bps: u16,
    pub release_multiplier_bps: u16,
}

impl SnapPriorityPolicy {
    pub fn default_policy() -> Self {
        let mut priority_ranks = BTreeMap::new();
        priority_ranks.insert(SnapTargetKind::Playhead, 10);
        priority_ranks.insert(SnapTargetKind::Marker, 20);
        priority_ranks.insert(SnapTargetKind::LoopBoundary, 30);
        priority_ranks.insert(SnapTargetKind::RegionStart, 40);
        priority_ranks.insert(SnapTargetKind::RegionEnd, 45);
        priority_ranks.insert(SnapTargetKind::Transient, 50);
        priority_ranks.insert(SnapTargetKind::GridLine, 60);

        let mut enabled_kinds = BTreeSet::new();
        for kind in priority_ranks.keys() {
            enabled_kinds.insert(*kind);
        }

        Self {
            priority_ranks,
            enabled_kinds,
            mode: SnapPriorityMode::PriorityBandTieBreak,
            tie_window_ticks: DEFAULT_TIE_WINDOW_TICKS,
            magnetic_strength_bps: DEFAULT_MAGNETIC_STRENGTH_BPS,
            release_multiplier_bps: DEFAULT_RELEASE_MULTIPLIER_BPS,
        }
    }

    pub fn validate(&self) -> Result<(), SnapSpecError> {
        if self.tie_window_ticks < 0 {
            return Err(SnapSpecError::InvalidThresholdConfig(
                "优先级平局窗口不能为负数",
            ));
        }
        if self.magnetic_strength_bps > MAX_BPS {
            return Err(SnapSpecError::InvalidMagneticStrength(
                self.magnetic_strength_bps,
            ));
        }
        if self.release_multiplier_bps < MIN_RELEASE_BPS {
            return Err(SnapSpecError::InvalidReleaseMultiplier(
                self.release_multiplier_bps,
            ));
        }
        Ok(())
    }

    pub fn rank_of(&self, kind: SnapTargetKind) -> u16 {
        self.priority_ranks.get(&kind).copied().unwrap_or(u16::MAX)
    }

    pub fn is_enabled(&self, kind: SnapTargetKind) -> bool {
        self.enabled_kinds.contains(&kind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapTarget {
    pub id: u64,
    pub kind: SnapTargetKind,
    pub position_ticks: i64,
    pub label: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapCandidate {
    pub target_id: Option<u64>,
    pub kind: SnapTargetKind,
    pub position_ticks: i64,
    pub distance_ticks: i64,
    pub priority_rank: u16,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapLatch {
    pub target_id: Option<u64>,
    pub kind: SnapTargetKind,
    pub position_ticks: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapDecision {
    pub input_ticks: i64,
    pub snapped_ticks: i64,
    pub delta_ticks: i64,
    pub matched: Option<SnapCandidate>,
    pub effective_threshold_ticks: i64,
    pub grid_step_ticks: i64,
    pub hysteresis_held: bool,
}

#[derive(Debug, Clone)]
pub struct MagneticSnapEngine {
    pub grid_mode: SnapGridMode,
    pub zoom_spec: AdaptiveGridZoomSpec,
    pub policy: SnapPriorityPolicy,
    targets: BTreeMap<u64, SnapTarget>,
    active_latch: Option<SnapLatch>,
}

impl MagneticSnapEngine {
    pub fn new(
        grid_mode: SnapGridMode,
        zoom_spec: AdaptiveGridZoomSpec,
        policy: SnapPriorityPolicy,
    ) -> Result<Self, SnapSpecError> {
        zoom_spec.validate()?;
        policy.validate()?;
        Ok(Self {
            grid_mode,
            zoom_spec,
            policy,
            targets: BTreeMap::new(),
            active_latch: None,
        })
    }

    pub fn target_count(&self) -> usize {
        self.targets.len()
    }

    pub fn active_latch(&self) -> Option<&SnapLatch> {
        self.active_latch.as_ref()
    }

    pub fn release_latch(&mut self) {
        self.active_latch = None;
    }

    pub fn register_target(&mut self, target: SnapTarget) -> Result<(), SnapSpecError> {
        if self.targets.contains_key(&target.id) {
            return Err(SnapSpecError::DuplicateTargetId(target.id));
        }
        self.targets.insert(target.id, target);
        Ok(())
    }

    pub fn remove_target(&mut self, target_id: u64) -> Result<SnapTarget, SnapSpecError> {
        let removed = self
            .targets
            .remove(&target_id)
            .ok_or(SnapSpecError::TargetNotFound(target_id))?;
        if let Some(latch) = &self.active_latch
            && latch.target_id == Some(target_id)
        {
            self.active_latch = None;
        }
        Ok(removed)
    }

    pub fn set_target_enabled(
        &mut self,
        target_id: u64,
        enabled: bool,
    ) -> Result<(), SnapSpecError> {
        let target = self
            .targets
            .get_mut(&target_id)
            .ok_or(SnapSpecError::TargetNotFound(target_id))?;
        target.enabled = enabled;
        if !enabled
            && let Some(latch) = &self.active_latch
            && latch.target_id == Some(target_id)
        {
            self.active_latch = None;
        }
        Ok(())
    }

    pub fn compute_grid_position(
        &self,
        input_ticks: i64,
        drag_origin_ticks: i64,
        grid_step_ticks: i64,
    ) -> Result<i64, SnapSpecError> {
        if grid_step_ticks <= 0 {
            return Err(SnapSpecError::InvalidGridDivision("网格步长必须大于 0"));
        }
        let anchor = match self.grid_mode {
            SnapGridMode::Absolute => 0_i128,
            SnapGridMode::Relative => drag_origin_ticks as i128,
        };
        let step = grid_step_ticks as i128;
        let shifted = (input_ticks as i128)
            .checked_sub(anchor)
            .ok_or(SnapSpecError::ArithmeticOverflow("计算相对偏移溢出"))?;
        let remainder = shifted.rem_euclid(step);
        let snapped_shifted = if remainder * 2 >= step {
            shifted
                .checked_add(step - remainder)
                .ok_or(SnapSpecError::ArithmeticOverflow("向上对齐网格溢出"))?
        } else {
            shifted
                .checked_sub(remainder)
                .ok_or(SnapSpecError::ArithmeticOverflow("向下对齐网格溢出"))?
        };
        let result = anchor
            .checked_add(snapped_shifted)
            .ok_or(SnapSpecError::ArithmeticOverflow("还原网格刻度溢出"))?;
        i64::try_from(result)
            .map_err(|_| SnapSpecError::ArithmeticOverflow("对齐刻度超出 64 位整数范围"))
    }

    fn weighted_pull_ticks(
        &self,
        input_ticks: i64,
        target_ticks: i64,
    ) -> Result<i64, SnapSpecError> {
        let delta = (target_ticks as i128)
            .checked_sub(input_ticks as i128)
            .ok_or(SnapSpecError::ArithmeticOverflow("计算吸附差值溢出"))?;
        let scaled = delta
            .checked_mul(self.policy.magnetic_strength_bps as i128)
            .ok_or(SnapSpecError::ArithmeticOverflow("应用吸附强度溢出"))?;
        let rounded = if scaled >= 0 {
            (scaled + (MAX_BPS as i128) / 2) / (MAX_BPS as i128)
        } else {
            (scaled - (MAX_BPS as i128) / 2) / (MAX_BPS as i128)
        };
        let snapped = (input_ticks as i128)
            .checked_add(rounded)
            .ok_or(SnapSpecError::ArithmeticOverflow("计算最终吸附位置溢出"))?;
        i64::try_from(snapped)
            .map_err(|_| SnapSpecError::ArithmeticOverflow("最终刻度超出 64 位整数范围"))
    }

    fn abs_distance(a: i64, b: i64) -> Result<i64, SnapSpecError> {
        let diff = (a as i128)
            .checked_sub(b as i128)
            .ok_or(SnapSpecError::ArithmeticOverflow("计算距离溢出"))?;
        let abs = diff.abs();
        i64::try_from(abs).map_err(|_| SnapSpecError::ArithmeticOverflow("距离超出 64 位整数范围"))
    }

    fn release_threshold_ticks(&self, base_threshold: i64) -> Result<i64, SnapSpecError> {
        let scaled = (base_threshold as i128)
            .checked_mul(self.policy.release_multiplier_bps as i128)
            .ok_or(SnapSpecError::ArithmeticOverflow("计算滞回阈值溢出"))?;
        let result = scaled / (MAX_BPS as i128);
        i64::try_from(result)
            .map_err(|_| SnapSpecError::ArithmeticOverflow("滞回阈值超出 64 位整数范围"))
    }

    fn compare_candidates(&self, a: &SnapCandidate, b: &SnapCandidate) -> std::cmp::Ordering {
        let ord = match self.policy.mode {
            SnapPriorityMode::StrictPriorityThenDistance => a
                .priority_rank
                .cmp(&b.priority_rank)
                .then_with(|| a.distance_ticks.cmp(&b.distance_ticks)),
            SnapPriorityMode::NearestThenPriority => a
                .distance_ticks
                .cmp(&b.distance_ticks)
                .then_with(|| a.priority_rank.cmp(&b.priority_rank)),
            SnapPriorityMode::PriorityBandTieBreak => {
                let diff = a.distance_ticks.abs_diff(b.distance_ticks);
                if diff <= (self.policy.tie_window_ticks as u64) {
                    a.priority_rank
                        .cmp(&b.priority_rank)
                        .then_with(|| a.distance_ticks.cmp(&b.distance_ticks))
                } else {
                    a.distance_ticks
                        .cmp(&b.distance_ticks)
                        .then_with(|| a.priority_rank.cmp(&b.priority_rank))
                }
            }
        };
        ord.then_with(|| a.position_ticks.cmp(&b.position_ticks))
            .then_with(|| a.target_id.cmp(&b.target_id))
    }

    pub fn evaluate_snap(
        &mut self,
        input_ticks: i64,
        drag_origin_ticks: i64,
        ppq: u32,
        pixels_per_beat: f64,
    ) -> Result<SnapDecision, SnapSpecError> {
        self.policy.validate()?;
        let base_threshold = self.zoom_spec.threshold_ticks(ppq, pixels_per_beat)?;
        let grid_step_ticks = self
            .zoom_spec
            .resolve_grid_step_ticks(ppq, pixels_per_beat)?;
        let release_threshold = self.release_threshold_ticks(base_threshold)?;

        if let Some(latch) = self.active_latch.clone() {
            let latch_valid = match latch.target_id {
                Some(id) => self
                    .targets
                    .get(&id)
                    .is_some_and(|t| t.enabled && self.policy.is_enabled(t.kind)),
                None => self.policy.is_enabled(SnapTargetKind::GridLine),
            };
            if latch_valid {
                let dist = Self::abs_distance(input_ticks, latch.position_ticks)?;
                if dist <= release_threshold && dist > base_threshold {
                    let snapped_ticks =
                        self.weighted_pull_ticks(input_ticks, latch.position_ticks)?;
                    let delta_ticks = snapped_ticks
                        .checked_sub(input_ticks)
                        .ok_or(SnapSpecError::ArithmeticOverflow("计算滞回偏移溢出"))?;
                    let label = latch
                        .target_id
                        .and_then(|id| self.targets.get(&id).map(|t| t.label.clone()))
                        .unwrap_or_else(|| String::from("网格线"));
                    return Ok(SnapDecision {
                        input_ticks,
                        snapped_ticks,
                        delta_ticks,
                        matched: Some(SnapCandidate {
                            target_id: latch.target_id,
                            kind: latch.kind,
                            position_ticks: latch.position_ticks,
                            distance_ticks: dist,
                            priority_rank: self.policy.rank_of(latch.kind),
                            label,
                        }),
                        effective_threshold_ticks: release_threshold,
                        grid_step_ticks,
                        hysteresis_held: true,
                    });
                }
            }
        }

        let mut candidates = Vec::new();
        for target in self.targets.values() {
            if !target.enabled || !self.policy.is_enabled(target.kind) {
                continue;
            }
            let dist = Self::abs_distance(input_ticks, target.position_ticks)?;
            if dist <= base_threshold {
                candidates.push(SnapCandidate {
                    target_id: Some(target.id),
                    kind: target.kind,
                    position_ticks: target.position_ticks,
                    distance_ticks: dist,
                    priority_rank: self.policy.rank_of(target.kind),
                    label: target.label.clone(),
                });
            }
        }

        if self.policy.is_enabled(SnapTargetKind::GridLine) {
            let grid_pos =
                self.compute_grid_position(input_ticks, drag_origin_ticks, grid_step_ticks)?;
            let dist = Self::abs_distance(input_ticks, grid_pos)?;
            if dist <= base_threshold {
                let grid_label = match self.grid_mode {
                    SnapGridMode::Absolute => String::from("绝对网格"),
                    SnapGridMode::Relative => String::from("相对网格"),
                };
                candidates.push(SnapCandidate {
                    target_id: None,
                    kind: SnapTargetKind::GridLine,
                    position_ticks: grid_pos,
                    distance_ticks: dist,
                    priority_rank: self.policy.rank_of(SnapTargetKind::GridLine),
                    label: grid_label,
                });
            }
        }

        candidates.sort_by(|a, b| self.compare_candidates(a, b));
        if let Some(best) = candidates.into_iter().next() {
            let snapped_ticks = self.weighted_pull_ticks(input_ticks, best.position_ticks)?;
            let delta_ticks = snapped_ticks
                .checked_sub(input_ticks)
                .ok_or(SnapSpecError::ArithmeticOverflow("计算吸附偏移溢出"))?;
            self.active_latch = Some(SnapLatch {
                target_id: best.target_id,
                kind: best.kind,
                position_ticks: best.position_ticks,
            });
            Ok(SnapDecision {
                input_ticks,
                snapped_ticks,
                delta_ticks,
                matched: Some(best),
                effective_threshold_ticks: base_threshold,
                grid_step_ticks,
                hysteresis_held: false,
            })
        } else {
            self.active_latch = None;
            Ok(SnapDecision {
                input_ticks,
                snapped_ticks: input_ticks,
                delta_ticks: 0,
                matched: None,
                effective_threshold_ticks: base_threshold,
                grid_step_ticks,
                hysteresis_held: false,
            })
        }
    }
}

#[cfg(test)]
mod tests;
