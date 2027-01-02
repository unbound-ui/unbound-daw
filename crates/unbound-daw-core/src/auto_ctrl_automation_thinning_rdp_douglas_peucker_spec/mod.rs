use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub time_tick: f64,
    pub value: f64,
}

impl AutomationPoint {
    pub fn new(time_tick: f64, value: f64) -> Result<Self, ThinningError> {
        if !time_tick.is_finite() || !value.is_finite() {
            return Err(ThinningError::new(
                ThinningErrorCode::NonFinitePoint,
                "自动化控制点包含非有限数值",
            ));
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(ThinningError::new(
                ThinningErrorCode::ValueOutOfRange,
                "自动化控制点归一化数值必须位于 0.0 到 1.0 之间",
            ));
        }
        Ok(Self { time_tick, value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorKind {
    Endpoint,
    StepJump,
    LocalMinimum,
    LocalMaximum,
    Pinned,
    RdpCritical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PerceptualModel {
    Linear,
    DbFader {
        min_db: f64,
        max_db: f64,
        unity_focus_weight: f64,
    },
    LogFrequency {
        min_hz: f64,
        max_hz: f64,
        sensitivity_weight: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningConfig {
    pub tolerance: f64,
    pub perceptual_model: PerceptualModel,
    pub preserve_step_jumps: bool,
    pub step_jump_delta: f64,
    pub step_jump_max_dt: f64,
    pub preserve_local_extrema: bool,
    pub extremum_prominence: f64,
    pub max_stack_limit: usize,
    pub pinned_indices: BTreeSet<usize>,
}

impl Default for ThinningConfig {
    fn default() -> Self {
        Self {
            tolerance: 0.01,
            perceptual_model: PerceptualModel::Linear,
            preserve_step_jumps: true,
            step_jump_delta: 0.25,
            step_jump_max_dt: 1.0,
            preserve_local_extrema: true,
            extremum_prominence: 0.02,
            max_stack_limit: 65_536,
            pinned_indices: BTreeSet::new(),
        }
    }
}

impl ThinningConfig {
    pub fn validate(&self) -> Result<(), ThinningError> {
        if !self.tolerance.is_finite() || self.tolerance < 0.0 {
            return Err(ThinningError::new(
                ThinningErrorCode::InvalidTolerance,
                "抽稀误差容限必须为非负有限数值",
            ));
        }
        validate_perceptual_model(self.perceptual_model)?;
        if !self.step_jump_delta.is_finite()
            || self.step_jump_delta <= 0.0
            || self.step_jump_delta > 1.0
        {
            return Err(ThinningError::new(
                ThinningErrorCode::InvalidStepThreshold,
                "阶跃跳变幅度阈值必须位于 (0.0, 1.0] 范围内",
            ));
        }
        if !self.step_jump_max_dt.is_finite() || self.step_jump_max_dt < 0.0 {
            return Err(ThinningError::new(
                ThinningErrorCode::InvalidStepThreshold,
                "阶跃跳变最大时间间隔必须为非负有限数值",
            ));
        }
        if !self.extremum_prominence.is_finite() || self.extremum_prominence < 0.0 {
            return Err(ThinningError::new(
                ThinningErrorCode::InvalidExtremumThreshold,
                "局部极值显著度阈值必须为非负有限数值",
            ));
        }
        if self.max_stack_limit == 0 {
            return Err(ThinningError::new(
                ThinningErrorCode::InvalidStackLimit,
                "迭代栈深度上限必须大于零",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThinningErrorCode {
    EmptyInput,
    NonFinitePoint,
    ValueOutOfRange,
    NonMonotonicTime,
    InvalidTolerance,
    InvalidPerceptualParams,
    InvalidStepThreshold,
    InvalidExtremumThreshold,
    InvalidStackLimit,
    PinnedIndexOutOfBounds,
    StackLimitExceeded,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningError {
    pub code: ThinningErrorCode,
    pub message: String,
}

impl ThinningError {
    fn new(code: ThinningErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for ThinningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for ThinningError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningStats {
    pub original_count: usize,
    pub kept_count: usize,
    pub removed_count: usize,
    pub forced_anchor_count: usize,
    pub step_jump_anchor_count: usize,
    pub extremum_anchor_count: usize,
    pub pinned_anchor_count: usize,
    pub rdp_critical_count: usize,
    pub compression_ratio: f64,
    pub reduction_ratio: f64,
    pub max_raw_deviation: f64,
    pub max_weighted_deviation: f64,
    pub mean_raw_deviation: f64,
    pub mean_weighted_deviation: f64,
    pub worst_point_index: Option<usize>,
    pub max_stack_depth: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThinningResult {
    pub points: Vec<AutomationPoint>,
    pub kept_indices: Vec<usize>,
    pub anchors: BTreeMap<usize, BTreeSet<AnchorKind>>,
    pub stats: ThinningStats,
}

fn validate_perceptual_model(model: PerceptualModel) -> Result<(), ThinningError> {
    match model {
        PerceptualModel::Linear => Ok(()),
        PerceptualModel::DbFader {
            min_db,
            max_db,
            unity_focus_weight,
        } => {
            if !min_db.is_finite()
                || !max_db.is_finite()
                || min_db >= max_db
                || !unity_focus_weight.is_finite()
                || unity_focus_weight < 1.0
            {
                return Err(ThinningError::new(
                    ThinningErrorCode::InvalidPerceptualParams,
                    "推子分贝感知参数非法：需满足 min_db < max_db 且 unity_focus_weight >= 1.0",
                ));
            }
            Ok(())
        }
        PerceptualModel::LogFrequency {
            min_hz,
            max_hz,
            sensitivity_weight,
        } => {
            if !min_hz.is_finite()
                || !max_hz.is_finite()
                || min_hz <= 0.0
                || min_hz >= max_hz
                || !sensitivity_weight.is_finite()
                || sensitivity_weight < 1.0
            {
                return Err(ThinningError::new(
                    ThinningErrorCode::InvalidPerceptualParams,
                    "对数频率感知参数非法：需满足 0 < min_hz < max_hz 且 sensitivity_weight >= 1.0",
                ));
            }
            Ok(())
        }
    }
}

pub fn validate_curve(points: &[AutomationPoint]) -> Result<(), ThinningError> {
    if points.is_empty() {
        return Err(ThinningError::new(
            ThinningErrorCode::EmptyInput,
            "自动化曲线采样点不能为空",
        ));
    }
    let mut prev_time: Option<f64> = None;
    for pt in points {
        if !pt.time_tick.is_finite() || !pt.value.is_finite() {
            return Err(ThinningError::new(
                ThinningErrorCode::NonFinitePoint,
                "自动化曲线包含非有限时间戳或数值",
            ));
        }
        if !(0.0..=1.0).contains(&pt.value) {
            return Err(ThinningError::new(
                ThinningErrorCode::ValueOutOfRange,
                "自动化曲线归一化数值超出 [0.0, 1.0] 范围",
            ));
        }
        if let Some(prev) = prev_time
            && pt.time_tick < prev
        {
            return Err(ThinningError::new(
                ThinningErrorCode::NonMonotonicTime,
                "自动化曲线时间戳必须保持非递减顺序",
            ));
        }
        prev_time = Some(pt.time_tick);
    }
    Ok(())
}

pub fn evaluate_perceptual_weight(
    model: PerceptualModel,
    value: f64,
) -> Result<f64, ThinningError> {
    validate_perceptual_model(model)?;
    if !value.is_finite() {
        return Err(ThinningError::new(
            ThinningErrorCode::NonFinitePoint,
            "感知权重计算收到非有限数值",
        ));
    }
    let norm = value.clamp(0.0, 1.0);
    let weight = match model {
        PerceptualModel::Linear => 1.0,
        PerceptualModel::DbFader {
            min_db,
            max_db,
            unity_focus_weight,
        } => {
            let span = max_db - min_db;
            let db = min_db + norm * span;
            let normalized_dist = (db.abs() / span).clamp(0.0, 1.0);
            let proximity = (1.0 - normalized_dist * 4.0).clamp(0.0, 1.0);
            1.0 + (unity_focus_weight - 1.0) * proximity
        }
        PerceptualModel::LogFrequency {
            min_hz,
            max_hz,
            sensitivity_weight,
        } => {
            let log_span = (max_hz / min_hz).ln();
            let hz = min_hz * (log_span * norm).exp();
            let octave_pos = ((hz / min_hz).ln() / log_span).clamp(0.0, 1.0);
            let mid_focus = (1.0 - (octave_pos - 0.5).abs() * 2.0).clamp(0.0, 1.0);
            1.0 + (sensitivity_weight - 1.0) * (0.35 + 0.65 * mid_focus)
        }
    };
    Ok(weight)
}

pub fn interpolate_vertical_value(
    left: AutomationPoint,
    right: AutomationPoint,
    time_tick: f64,
) -> Result<f64, ThinningError> {
    if !left.time_tick.is_finite()
        || !left.value.is_finite()
        || !right.time_tick.is_finite()
        || !right.value.is_finite()
        || !time_tick.is_finite()
    {
        return Err(ThinningError::new(
            ThinningErrorCode::NonFinitePoint,
            "垂直插值输入包含非有限数值",
        ));
    }
    let dt = right.time_tick - left.time_tick;
    if dt <= 0.0 {
        return Ok(left.value);
    }
    let ratio = ((time_tick - left.time_tick) / dt).clamp(0.0, 1.0);
    Ok(left.value + ratio * (right.value - left.value))
}

pub fn vertical_deviation(
    left: AutomationPoint,
    right: AutomationPoint,
    sample: AutomationPoint,
    model: PerceptualModel,
) -> Result<(f64, f64), ThinningError> {
    let interp = interpolate_vertical_value(left, right, sample.time_tick)?;
    let dt = right.time_tick - left.time_tick;
    let raw_err = if dt <= 0.0 {
        (sample.value - left.value)
            .abs()
            .min((sample.value - right.value).abs())
    } else {
        (sample.value - interp).abs()
    };
    let w_sample = evaluate_perceptual_weight(model, sample.value)?;
    let w_interp = evaluate_perceptual_weight(model, interp)?;
    let weight = 0.5 * (w_sample + w_interp);
    Ok((raw_err, raw_err * weight))
}

fn insert_anchor(
    anchors: &mut BTreeMap<usize, BTreeSet<AnchorKind>>,
    index: usize,
    kind: AnchorKind,
) {
    anchors.entry(index).or_default().insert(kind);
}

pub fn detect_protected_anchors(
    points: &[AutomationPoint],
    config: &ThinningConfig,
) -> Result<BTreeMap<usize, BTreeSet<AnchorKind>>, ThinningError> {
    validate_curve(points)?;
    config.validate()?;
    let len = points.len();
    let mut anchors: BTreeMap<usize, BTreeSet<AnchorKind>> = BTreeMap::new();
    insert_anchor(&mut anchors, 0, AnchorKind::Endpoint);
    if len > 1 {
        insert_anchor(&mut anchors, len - 1, AnchorKind::Endpoint);
    }

    for &idx in &config.pinned_indices {
        if idx >= len {
            return Err(ThinningError::new(
                ThinningErrorCode::PinnedIndexOutOfBounds,
                format!("固定锚点索引 {idx} 超出曲线长度 {len}"),
            ));
        }
        insert_anchor(&mut anchors, idx, AnchorKind::Pinned);
    }

    if config.preserve_step_jumps && len >= 2 {
        for i in 1..len {
            let dt = points[i].time_tick - points[i - 1].time_tick;
            let dv = (points[i].value - points[i - 1].value).abs();
            if dt <= config.step_jump_max_dt && dv >= config.step_jump_delta {
                insert_anchor(&mut anchors, i - 1, AnchorKind::StepJump);
                insert_anchor(&mut anchors, i, AnchorKind::StepJump);
            }
        }
    }

    if config.preserve_local_extrema && len >= 3 {
        let mut i = 1;
        while i + 1 < len {
            let mut run_end = i;
            while run_end + 1 < len
                && (points[run_end + 1].value - points[i].value).abs() <= f64::EPSILON
            {
                run_end += 1;
            }
            if run_end + 1 < len {
                let left_diff = points[i].value - points[i - 1].value;
                let right_diff = points[run_end].value - points[run_end + 1].value;
                let min_leg = left_diff.abs().min(right_diff.abs());
                let mid_idx = i + (run_end - i) / 2;
                if left_diff > 0.0 && right_diff > 0.0 && min_leg >= config.extremum_prominence {
                    insert_anchor(&mut anchors, mid_idx, AnchorKind::LocalMaximum);
                } else if left_diff < 0.0
                    && right_diff < 0.0
                    && min_leg >= config.extremum_prominence
                {
                    insert_anchor(&mut anchors, mid_idx, AnchorKind::LocalMinimum);
                }
            }
            i = run_end + 1;
        }
    }

    Ok(anchors)
}

pub fn thin_automation_curve(
    points: &[AutomationPoint],
    config: &ThinningConfig,
) -> Result<ThinningResult, ThinningError> {
    let mut anchors = detect_protected_anchors(points, config)?;
    let len = points.len();
    let mut keep = vec![false; len];
    for &idx in anchors.keys() {
        keep[idx] = true;
    }

    let forced_indices: Vec<usize> = anchors.keys().copied().collect();
    let mut max_stack_depth = 0usize;
    let mut stack: Vec<(usize, usize)> = Vec::new();

    if forced_indices.len() >= 2 {
        for pair in forced_indices.windows(2) {
            let start = pair[0];
            let end = pair[1];
            if end > start + 1 {
                stack.push((start, end));
                if stack.len() > max_stack_depth {
                    max_stack_depth = stack.len();
                }
                if stack.len() > config.max_stack_limit {
                    return Err(ThinningError::new(
                        ThinningErrorCode::StackLimitExceeded,
                        format!("迭代抽稀栈深度超出上限 {}", config.max_stack_limit),
                    ));
                }
            }
        }
    }

    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let left = points[start];
        let right = points[end];
        let mut best_idx: Option<usize> = None;
        let mut best_weighted_err = -1.0;

        for (idx, sample) in points.iter().enumerate().take(end).skip(start + 1) {
            let (_, weighted_err) =
                vertical_deviation(left, right, *sample, config.perceptual_model)?;
            if weighted_err > best_weighted_err {
                best_weighted_err = weighted_err;
                best_idx = Some(idx);
            }
        }

        if let Some(split_idx) = best_idx
            && best_weighted_err > config.tolerance
        {
            keep[split_idx] = true;
            insert_anchor(&mut anchors, split_idx, AnchorKind::RdpCritical);
            if end > split_idx + 1 {
                stack.push((split_idx, end));
            }
            if split_idx > start + 1 {
                stack.push((start, split_idx));
            }
            if stack.len() > max_stack_depth {
                max_stack_depth = stack.len();
            }
            if stack.len() > config.max_stack_limit {
                return Err(ThinningError::new(
                    ThinningErrorCode::StackLimitExceeded,
                    format!("迭代抽稀栈深度超出上限 {}", config.max_stack_limit),
                ));
            }
        }
    }

    let mut kept_indices = Vec::new();
    let mut kept_points = Vec::new();
    for (idx, &is_kept) in keep.iter().enumerate() {
        if is_kept {
            kept_indices.push(idx);
            kept_points.push(points[idx]);
        }
    }

    let stats = measure_reconstruction_stats(
        points,
        &kept_indices,
        &anchors,
        config.perceptual_model,
        max_stack_depth,
    )?;

    Ok(ThinningResult {
        points: kept_points,
        kept_indices,
        anchors,
        stats,
    })
}

pub fn measure_reconstruction_stats(
    original: &[AutomationPoint],
    kept_indices: &[usize],
    anchors: &BTreeMap<usize, BTreeSet<AnchorKind>>,
    model: PerceptualModel,
    max_stack_depth: usize,
) -> Result<ThinningStats, ThinningError> {
    validate_curve(original)?;
    validate_perceptual_model(model)?;
    let original_count = original.len();
    let kept_count = kept_indices.len();
    if kept_count == 0 {
        return Err(ThinningError::new(
            ThinningErrorCode::EmptyInput,
            "保留控制点列表不能为空",
        ));
    }

    let mut max_raw_deviation = 0.0;
    let mut max_weighted_deviation = 0.0;
    let mut sum_raw = 0.0;
    let mut sum_weighted = 0.0;
    let mut worst_point_index: Option<usize> = None;

    for pair in kept_indices.windows(2) {
        let start = pair[0];
        let end = pair[1];
        if start >= original_count || end >= original_count || end < start {
            return Err(ThinningError::new(
                ThinningErrorCode::PinnedIndexOutOfBounds,
                "保留控制点索引越界或未保持递增顺序",
            ));
        }
        let left = original[start];
        let right = original[end];
        for (idx, sample) in original.iter().enumerate().take(end).skip(start + 1) {
            let (raw_err, weighted_err) = vertical_deviation(left, right, *sample, model)?;
            sum_raw += raw_err;
            sum_weighted += weighted_err;
            if raw_err > max_raw_deviation {
                max_raw_deviation = raw_err;
            }
            if weighted_err > max_weighted_deviation {
                max_weighted_deviation = weighted_err;
                worst_point_index = Some(idx);
            }
        }
    }

    let mut forced_anchor_count = 0usize;
    let mut step_jump_anchor_count = 0usize;
    let mut extremum_anchor_count = 0usize;
    let mut pinned_anchor_count = 0usize;
    let mut rdp_critical_count = 0usize;

    for kinds in anchors.values() {
        let is_forced = kinds.contains(&AnchorKind::Endpoint)
            || kinds.contains(&AnchorKind::StepJump)
            || kinds.contains(&AnchorKind::LocalMinimum)
            || kinds.contains(&AnchorKind::LocalMaximum)
            || kinds.contains(&AnchorKind::Pinned);
        if is_forced {
            forced_anchor_count += 1;
        }
        if kinds.contains(&AnchorKind::StepJump) {
            step_jump_anchor_count += 1;
        }
        if kinds.contains(&AnchorKind::LocalMinimum) || kinds.contains(&AnchorKind::LocalMaximum) {
            extremum_anchor_count += 1;
        }
        if kinds.contains(&AnchorKind::Pinned) {
            pinned_anchor_count += 1;
        }
        if kinds.contains(&AnchorKind::RdpCritical) {
            rdp_critical_count += 1;
        }
    }

    let removed_count = original_count.saturating_sub(kept_count);
    let compression_ratio = original_count as f64 / kept_count as f64;
    let reduction_ratio = removed_count as f64 / original_count as f64;
    let mean_raw_deviation = sum_raw / original_count as f64;
    let mean_weighted_deviation = sum_weighted / original_count as f64;

    Ok(ThinningStats {
        original_count,
        kept_count,
        removed_count,
        forced_anchor_count,
        step_jump_anchor_count,
        extremum_anchor_count,
        pinned_anchor_count,
        rdp_critical_count,
        compression_ratio,
        reduction_ratio,
        max_raw_deviation,
        max_weighted_deviation,
        mean_raw_deviation,
        mean_weighted_deviation,
        worst_point_index,
        max_stack_depth,
    })
}

#[cfg(test)]
mod tests;
