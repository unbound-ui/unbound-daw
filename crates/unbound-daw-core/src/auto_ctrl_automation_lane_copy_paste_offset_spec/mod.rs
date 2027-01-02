use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationCopyPasteError {
    InvalidSourceRange {
        start_tick: u64,
        end_tick: u64,
    },
    EmptySelection,
    InvalidParameterRange {
        min_value: f64,
        max_value: f64,
    },
    NonFiniteValue {
        value: f64,
    },
    InvalidPasteTargetTick,
    InvalidGridDivision {
        grid_ticks: u64,
    },
    InvalidTension {
        tension: f64,
    },
    ScaleFactorOutOfRange {
        scale: f64,
    },
    PointCountExceeded {
        count: usize,
        limit: usize,
    },
    DuplicatePointConflict {
        tick: u64,
    },
    TargetLaneMismatch {
        source_lane_id: String,
        target_lane_id: String,
    },
    TargetParameterMismatch {
        source_parameter_id: String,
        target_parameter_id: String,
    },
    NegativeOffsetUnderflow {
        source_tick: u64,
        offset_ticks: i64,
    },
    InvalidScalingExponent {
        exponent: f64,
    },
    InvalidDecibelFloor {
        floor_db: f64,
    },
}

impl fmt::Display for AutomationCopyPasteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "源时间范围无效：起始时间 {start_tick} 大于结束时间 {end_tick}"
            ),
            Self::EmptySelection => write!(f, "选区内未包含可复制的自动化包络点"),
            Self::InvalidParameterRange {
                min_value,
                max_value,
            } => write!(
                f,
                "参数范围无效：最小值 {min_value} 与最大值 {max_value} 必须有限且上限大于下限"
            ),
            Self::NonFiniteValue { value } => {
                write!(f, "包络点数值无效：检测到非有限浮点数 {value}")
            }
            Self::InvalidPasteTargetTick => {
                write!(f, "粘贴目标起始时间溢出，无法完成偏移对齐")
            }
            Self::InvalidGridDivision { grid_ticks } => {
                write!(f, "对齐网格间隔无效：{grid_ticks} 必须大于零")
            }
            Self::InvalidTension { tension } => {
                write!(
                    f,
                    "曲线张力无效：{tension} 必须为 -1.0 至 1.0 之间的有限数值"
                )
            }
            Self::ScaleFactorOutOfRange { scale } => {
                write!(f, "时间缩放倍率无效：{scale} 必须为大于零的有限数值")
            }
            Self::PointCountExceeded { count, limit } => {
                write!(
                    f,
                    "粘贴点数超出上限：实际 {count} 点超过允许上限 {limit} 点"
                )
            }
            Self::DuplicatePointConflict { tick } => {
                write!(f, "目标轨道在时间点 {tick} 存在冲突包络点")
            }
            Self::TargetLaneMismatch {
                source_lane_id,
                target_lane_id,
            } => write!(
                f,
                "跨轨粘贴被拒绝：源轨道 {source_lane_id} 与目标轨道 {target_lane_id} 不匹配"
            ),
            Self::TargetParameterMismatch {
                source_parameter_id,
                target_parameter_id,
            } => write!(
                f,
                "跨轨粘贴被拒绝：源参数 {source_parameter_id} 与目标参数 {target_parameter_id} 不匹配"
            ),
            Self::NegativeOffsetUnderflow {
                source_tick,
                offset_ticks,
            } => write!(
                f,
                "时间偏移下溢：源时间点 {source_tick} 叠加偏移 {offset_ticks} 后小于零"
            ),
            Self::InvalidScalingExponent { exponent } => {
                write!(f, "参数缩放指数无效：{exponent} 必须为大于零的有限数值")
            }
            Self::InvalidDecibelFloor { floor_db } => {
                write!(f, "分贝下限无效：{floor_db} 必须为有限数值且小于最大值")
            }
        }
    }
}

impl core::error::Error for AutomationCopyPasteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveShape {
    Linear,
    StepHold,
    Bezier,
    Exponential,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParameterUnit {
    Normalized,
    Decibel,
    Hertz,
    Semitone,
    Percent,
    Milliseconds,
    Custom(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParameterScaling {
    Linear,
    Logarithmic,
    Exponential { exponent: f64 },
    DecibelFloor { floor_db: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDomain {
    pub min_value: f64,
    pub max_value: f64,
    pub unit: ParameterUnit,
    pub scaling: ParameterScaling,
}

impl ParameterDomain {
    pub fn validate(&self) -> Result<(), AutomationCopyPasteError> {
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.max_value <= self.min_value
        {
            return Err(AutomationCopyPasteError::InvalidParameterRange {
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        match self.scaling {
            ParameterScaling::Linear => Ok(()),
            ParameterScaling::Logarithmic => {
                if self.min_value <= 0.0 {
                    Err(AutomationCopyPasteError::InvalidParameterRange {
                        min_value: self.min_value,
                        max_value: self.max_value,
                    })
                } else {
                    Ok(())
                }
            }
            ParameterScaling::Exponential { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    Err(AutomationCopyPasteError::InvalidScalingExponent { exponent })
                } else {
                    Ok(())
                }
            }
            ParameterScaling::DecibelFloor { floor_db } => {
                if !floor_db.is_finite() || floor_db >= self.max_value {
                    Err(AutomationCopyPasteError::InvalidDecibelFloor { floor_db })
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn to_normalized(&self, raw: f64) -> Result<f64, AutomationCopyPasteError> {
        self.validate()?;
        if !raw.is_finite() {
            return Err(AutomationCopyPasteError::NonFiniteValue { value: raw });
        }
        let clamped = raw.clamp(self.min_value, self.max_value);
        let norm = match self.scaling {
            ParameterScaling::Linear => {
                (clamped - self.min_value) / (self.max_value - self.min_value)
            }
            ParameterScaling::Logarithmic => {
                (clamped.ln() - self.min_value.ln()) / (self.max_value.ln() - self.min_value.ln())
            }
            ParameterScaling::Exponential { exponent } => {
                let ratio = (clamped - self.min_value) / (self.max_value - self.min_value);
                ratio.powf(1.0 / exponent)
            }
            ParameterScaling::DecibelFloor { floor_db } => {
                let effective_min = self.min_value.max(floor_db);
                if clamped <= effective_min {
                    0.0
                } else {
                    (clamped - effective_min) / (self.max_value - effective_min)
                }
            }
        };
        Ok(norm.clamp(0.0, 1.0))
    }

    pub fn from_normalized(&self, norm: f64) -> Result<f64, AutomationCopyPasteError> {
        self.validate()?;
        if !norm.is_finite() {
            return Err(AutomationCopyPasteError::NonFiniteValue { value: norm });
        }
        let t = norm.clamp(0.0, 1.0);
        let raw = match self.scaling {
            ParameterScaling::Linear => self.min_value + t * (self.max_value - self.min_value),
            ParameterScaling::Logarithmic => {
                let span = self.max_value.ln() - self.min_value.ln();
                (self.min_value.ln() + t * span).exp()
            }
            ParameterScaling::Exponential { exponent } => {
                self.min_value + t.powf(exponent) * (self.max_value - self.min_value)
            }
            ParameterScaling::DecibelFloor { floor_db } => {
                let effective_min = self.min_value.max(floor_db);
                effective_min + t * (self.max_value - effective_min)
            }
        };
        Ok(raw.clamp(self.min_value, self.max_value))
    }

    pub fn remap_value(
        &self,
        raw: f64,
        target: &ParameterDomain,
    ) -> Result<f64, AutomationCopyPasteError> {
        let norm = self.to_normalized(raw)?;
        target.from_normalized(norm)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPoint {
    pub point_id: u64,
    pub tick: u64,
    pub value: f64,
    pub shape: CurveShape,
    pub tension: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    pub lane_id: String,
    pub track_id: u64,
    pub parameter_id: String,
    pub domain: ParameterDomain,
    pub points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSnapMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetAlignMode {
    AbsoluteRelativeToSelectionStart,
    AlignFirstPointToCursor,
    GridQuantize { grid_ticks: u64, mode: GridSnapMode },
    FixedSignedOffset { offset_ticks: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteConflictPolicy {
    OverwriteRange,
    MergeKeepTarget,
    MergeKeepSource,
    RejectOnConflict,
    ReplaceWholeLane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossTrackPolicy {
    AllowAnyTrack,
    RequireSameParameter,
    RequireSameLaneId,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RangeRemapMode {
    PreserveNormalized,
    PreserveRawClamped,
    PreserveNormalizedInverted,
    ScaleAndBias { scale: f64, bias: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PasteOptions {
    pub target_tick: u64,
    pub align_mode: OffsetAlignMode,
    pub conflict_policy: PasteConflictPolicy,
    pub cross_track_policy: CrossTrackPolicy,
    pub remap_mode: RangeRemapMode,
    pub time_scale: f64,
    pub include_boundary_hold_points: bool,
    pub max_points: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationClipboardItem {
    pub relative_tick: u64,
    pub normalized_value: f64,
    pub raw_value: f64,
    pub shape: CurveShape,
    pub tension: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationClipboard {
    pub source_lane_id: String,
    pub source_track_id: u64,
    pub source_parameter_id: String,
    pub source_domain: ParameterDomain,
    pub selection_start_tick: u64,
    pub selection_end_tick: u64,
    pub items: Vec<AutomationClipboardItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PasteReport {
    pub inserted_count: usize,
    pub replaced_count: usize,
    pub skipped_count: usize,
    pub clamped_count: usize,
    pub resolved_start_tick: u64,
    pub resolved_end_tick: u64,
    pub per_track_counts: BTreeMap<u64, usize>,
    pub touched_ticks: BTreeSet<u64>,
    pub resulting_points: Vec<AutomationPoint>,
}

fn validate_tension(tension: f64) -> Result<(), AutomationCopyPasteError> {
    if !tension.is_finite() || !(-1.0..=1.0).contains(&tension) {
        Err(AutomationCopyPasteError::InvalidTension { tension })
    } else {
        Ok(())
    }
}

fn interpolate_boundary_value(sorted_points: &[&AutomationPoint], target_tick: u64) -> Option<f64> {
    let mut prev: Option<&AutomationPoint> = None;
    let mut next: Option<&AutomationPoint> = None;
    for point in sorted_points {
        if point.tick < target_tick {
            prev = Some(*point);
        } else if point.tick > target_tick {
            next = Some(*point);
            break;
        } else {
            return Some(point.value);
        }
    }
    match (prev, next) {
        (Some(p0), Some(p1)) => {
            if p0.shape == CurveShape::StepHold || p1.tick == p0.tick {
                Some(p0.value)
            } else {
                let ratio = (target_tick - p0.tick) as f64 / (p1.tick - p0.tick) as f64;
                Some(p0.value + (p1.value - p0.value) * ratio)
            }
        }
        (Some(p0), None) => Some(p0.value),
        (None, Some(p1)) => Some(p1.value),
        (None, None) => None,
    }
}

pub fn copy_lane_selection(
    lane: &AutomationLane,
    start_tick: u64,
    end_tick: u64,
    include_boundary_hold_points: bool,
) -> Result<AutomationClipboard, AutomationCopyPasteError> {
    lane.domain.validate()?;
    if start_tick > end_tick {
        return Err(AutomationCopyPasteError::InvalidSourceRange {
            start_tick,
            end_tick,
        });
    }

    let mut sorted: Vec<&AutomationPoint> = lane.points.iter().collect();
    sorted.sort_by_key(|p| (p.tick, p.point_id));

    for point in &sorted {
        if !point.value.is_finite() {
            return Err(AutomationCopyPasteError::NonFiniteValue { value: point.value });
        }
        validate_tension(point.tension)?;
    }

    let mut items = Vec::new();
    let mut has_start = false;
    let mut has_end = false;

    for point in &sorted {
        if point.tick >= start_tick && point.tick <= end_tick {
            if point.tick == start_tick {
                has_start = true;
            }
            if point.tick == end_tick {
                has_end = true;
            }
            let normalized_value = lane.domain.to_normalized(point.value)?;
            items.push(AutomationClipboardItem {
                relative_tick: point.tick - start_tick,
                normalized_value,
                raw_value: point.value,
                shape: point.shape,
                tension: point.tension,
            });
        }
    }

    if include_boundary_hold_points {
        if !has_start && let Some(val) = interpolate_boundary_value(&sorted, start_tick) {
            let normalized_value = lane.domain.to_normalized(val)?;
            items.push(AutomationClipboardItem {
                relative_tick: 0,
                normalized_value,
                raw_value: val,
                shape: CurveShape::Linear,
                tension: 0.0,
            });
        }
        if end_tick > start_tick
            && !has_end
            && let Some(val) = interpolate_boundary_value(&sorted, end_tick)
        {
            let normalized_value = lane.domain.to_normalized(val)?;
            items.push(AutomationClipboardItem {
                relative_tick: end_tick - start_tick,
                normalized_value,
                raw_value: val,
                shape: CurveShape::Linear,
                tension: 0.0,
            });
        }
        items.sort_by_key(|item| item.relative_tick);
    }

    if items.is_empty() {
        return Err(AutomationCopyPasteError::EmptySelection);
    }

    Ok(AutomationClipboard {
        source_lane_id: lane.lane_id.clone(),
        source_track_id: lane.track_id,
        source_parameter_id: lane.parameter_id.clone(),
        source_domain: lane.domain.clone(),
        selection_start_tick: start_tick,
        selection_end_tick: end_tick,
        items,
    })
}

pub fn snap_tick_to_grid(
    tick: u64,
    grid_ticks: u64,
    mode: GridSnapMode,
) -> Result<u64, AutomationCopyPasteError> {
    if grid_ticks == 0 {
        return Err(AutomationCopyPasteError::InvalidGridDivision { grid_ticks });
    }
    let rem = tick % grid_ticks;
    if rem == 0 {
        return Ok(tick);
    }
    let base = tick - rem;
    match mode {
        GridSnapMode::Floor => Ok(base),
        GridSnapMode::Ceil => base
            .checked_add(grid_ticks)
            .ok_or(AutomationCopyPasteError::InvalidPasteTargetTick),
        GridSnapMode::Nearest => {
            if rem.saturating_mul(2) >= grid_ticks {
                base.checked_add(grid_ticks)
                    .ok_or(AutomationCopyPasteError::InvalidPasteTargetTick)
            } else {
                Ok(base)
            }
        }
    }
}

fn scale_relative_tick(relative_tick: u64, scale: f64) -> Result<u64, AutomationCopyPasteError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(AutomationCopyPasteError::ScaleFactorOutOfRange { scale });
    }
    let scaled = (relative_tick as f64) * scale;
    if !scaled.is_finite() || scaled < 0.0 || scaled > (u64::MAX as f64) {
        return Err(AutomationCopyPasteError::InvalidPasteTargetTick);
    }
    Ok(scaled.round() as u64)
}

pub fn resolve_destination_tick(
    clipboard: &AutomationClipboard,
    item: &AutomationClipboardItem,
    options: &PasteOptions,
) -> Result<u64, AutomationCopyPasteError> {
    match options.align_mode {
        OffsetAlignMode::AbsoluteRelativeToSelectionStart => {
            let scaled = scale_relative_tick(item.relative_tick, options.time_scale)?;
            options
                .target_tick
                .checked_add(scaled)
                .ok_or(AutomationCopyPasteError::InvalidPasteTargetTick)
        }
        OffsetAlignMode::AlignFirstPointToCursor => {
            let first_rel = clipboard
                .items
                .first()
                .map(|entry| entry.relative_tick)
                .unwrap_or(0);
            let shifted = item.relative_tick.saturating_sub(first_rel);
            let scaled = scale_relative_tick(shifted, options.time_scale)?;
            options
                .target_tick
                .checked_add(scaled)
                .ok_or(AutomationCopyPasteError::InvalidPasteTargetTick)
        }
        OffsetAlignMode::GridQuantize { grid_ticks, mode } => {
            let scaled = scale_relative_tick(item.relative_tick, options.time_scale)?;
            let raw_dest = options
                .target_tick
                .checked_add(scaled)
                .ok_or(AutomationCopyPasteError::InvalidPasteTargetTick)?;
            snap_tick_to_grid(raw_dest, grid_ticks, mode)
        }
        OffsetAlignMode::FixedSignedOffset { offset_ticks } => {
            let scaled = scale_relative_tick(item.relative_tick, options.time_scale)?;
            let source_tick = clipboard
                .selection_start_tick
                .checked_add(scaled)
                .ok_or(AutomationCopyPasteError::InvalidPasteTargetTick)?;
            if offset_ticks >= 0 {
                source_tick
                    .checked_add(offset_ticks as u64)
                    .ok_or(AutomationCopyPasteError::InvalidPasteTargetTick)
            } else {
                let mag = offset_ticks.unsigned_abs();
                source_tick.checked_sub(mag).ok_or(
                    AutomationCopyPasteError::NegativeOffsetUnderflow {
                        source_tick,
                        offset_ticks,
                    },
                )
            }
        }
    }
}

pub fn remap_clipboard_value(
    item: &AutomationClipboardItem,
    target_domain: &ParameterDomain,
    mode: RangeRemapMode,
) -> Result<(f64, bool), AutomationCopyPasteError> {
    target_domain.validate()?;
    if !item.normalized_value.is_finite() {
        return Err(AutomationCopyPasteError::NonFiniteValue {
            value: item.normalized_value,
        });
    }
    if !item.raw_value.is_finite() {
        return Err(AutomationCopyPasteError::NonFiniteValue {
            value: item.raw_value,
        });
    }
    match mode {
        RangeRemapMode::PreserveNormalized => {
            let norm = item.normalized_value.clamp(0.0, 1.0);
            let mapped = target_domain.from_normalized(norm)?;
            let clamped = (item.normalized_value - norm).abs() > f64::EPSILON;
            Ok((mapped, clamped))
        }
        RangeRemapMode::PreserveRawClamped => {
            let clamped_val = item
                .raw_value
                .clamp(target_domain.min_value, target_domain.max_value);
            let clamped = (item.raw_value - clamped_val).abs() > f64::EPSILON;
            Ok((clamped_val, clamped))
        }
        RangeRemapMode::PreserveNormalizedInverted => {
            let norm = (1.0 - item.normalized_value.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let mapped = target_domain.from_normalized(norm)?;
            let clamped = !(0.0..=1.0).contains(&item.normalized_value);
            Ok((mapped, clamped))
        }
        RangeRemapMode::ScaleAndBias { scale, bias } => {
            if !scale.is_finite() {
                return Err(AutomationCopyPasteError::NonFiniteValue { value: scale });
            }
            if !bias.is_finite() {
                return Err(AutomationCopyPasteError::NonFiniteValue { value: bias });
            }
            let transformed = item.normalized_value * scale + bias;
            let norm = transformed.clamp(0.0, 1.0);
            let clamped = (transformed - norm).abs() > f64::EPSILON;
            let mapped = target_domain.from_normalized(norm)?;
            Ok((mapped, clamped))
        }
    }
}

pub fn paste_clipboard_to_lane(
    clipboard: &AutomationClipboard,
    target: &AutomationLane,
    options: &PasteOptions,
    next_point_id_start: u64,
) -> Result<PasteReport, AutomationCopyPasteError> {
    if clipboard.items.is_empty() {
        return Err(AutomationCopyPasteError::EmptySelection);
    }
    clipboard.source_domain.validate()?;
    target.domain.validate()?;
    if !options.time_scale.is_finite() || options.time_scale <= 0.0 {
        return Err(AutomationCopyPasteError::ScaleFactorOutOfRange {
            scale: options.time_scale,
        });
    }

    match options.cross_track_policy {
        CrossTrackPolicy::AllowAnyTrack => {}
        CrossTrackPolicy::RequireSameParameter => {
            if clipboard.source_parameter_id != target.parameter_id {
                return Err(AutomationCopyPasteError::TargetParameterMismatch {
                    source_parameter_id: clipboard.source_parameter_id.clone(),
                    target_parameter_id: target.parameter_id.clone(),
                });
            }
        }
        CrossTrackPolicy::RequireSameLaneId => {
            if clipboard.source_lane_id != target.lane_id {
                return Err(AutomationCopyPasteError::TargetLaneMismatch {
                    source_lane_id: clipboard.source_lane_id.clone(),
                    target_lane_id: target.lane_id.clone(),
                });
            }
        }
    }

    if clipboard.items.len() > options.max_points {
        return Err(AutomationCopyPasteError::PointCountExceeded {
            count: clipboard.items.len(),
            limit: options.max_points,
        });
    }

    let mut mapped_items: Vec<(u64, f64, CurveShape, f64, bool)> =
        Vec::with_capacity(clipboard.items.len());
    let mut resolved_start = u64::MAX;
    let mut resolved_end = 0u64;

    for item in &clipboard.items {
        validate_tension(item.tension)?;
        let dest_tick = resolve_destination_tick(clipboard, item, options)?;
        let (mapped_value, was_clamped) =
            remap_clipboard_value(item, &target.domain, options.remap_mode)?;
        if dest_tick < resolved_start {
            resolved_start = dest_tick;
        }
        if dest_tick > resolved_end {
            resolved_end = dest_tick;
        }
        mapped_items.push((
            dest_tick,
            mapped_value,
            item.shape,
            item.tension,
            was_clamped,
        ));
    }

    let mut timeline: BTreeMap<u64, AutomationPoint> = BTreeMap::new();
    if options.conflict_policy != PasteConflictPolicy::ReplaceWholeLane {
        for point in &target.points {
            if options.conflict_policy == PasteConflictPolicy::OverwriteRange
                && point.tick >= resolved_start
                && point.tick <= resolved_end
            {
                continue;
            }
            timeline.insert(point.tick, point.clone());
        }
    }

    let mut inserted_count = 0usize;
    let mut replaced_count = 0usize;
    let mut skipped_count = 0usize;
    let mut clamped_count = 0usize;
    let mut touched_ticks = BTreeSet::new();
    let mut next_id = next_point_id_start;

    for (dest_tick, mapped_value, shape, tension, was_clamped) in mapped_items {
        if was_clamped {
            clamped_count += 1;
        }
        let exists = timeline.contains_key(&dest_tick);
        match options.conflict_policy {
            PasteConflictPolicy::RejectOnConflict if exists => {
                return Err(AutomationCopyPasteError::DuplicatePointConflict { tick: dest_tick });
            }
            PasteConflictPolicy::MergeKeepTarget if exists => {
                skipped_count += 1;
                continue;
            }
            PasteConflictPolicy::MergeKeepSource
            | PasteConflictPolicy::MergeKeepTarget
            | PasteConflictPolicy::OverwriteRange
            | PasteConflictPolicy::ReplaceWholeLane
            | PasteConflictPolicy::RejectOnConflict => {
                if exists {
                    replaced_count += 1;
                } else {
                    inserted_count += 1;
                }
                let new_point = AutomationPoint {
                    point_id: next_id,
                    tick: dest_tick,
                    value: mapped_value,
                    shape,
                    tension,
                };
                next_id = next_id.saturating_add(1);
                timeline.insert(dest_tick, new_point);
                touched_ticks.insert(dest_tick);
            }
        }
    }

    if timeline.len() > options.max_points {
        return Err(AutomationCopyPasteError::PointCountExceeded {
            count: timeline.len(),
            limit: options.max_points,
        });
    }

    if options.conflict_policy == PasteConflictPolicy::OverwriteRange {
        let removed_in_range = target
            .points
            .iter()
            .filter(|p| p.tick >= resolved_start && p.tick <= resolved_end)
            .count();
        replaced_count = replaced_count.saturating_add(removed_in_range);
    }

    let resulting_points: Vec<AutomationPoint> = timeline.into_values().collect();
    let mut per_track_counts = BTreeMap::new();
    per_track_counts.insert(target.track_id, inserted_count + replaced_count);

    Ok(PasteReport {
        inserted_count,
        replaced_count,
        skipped_count,
        clamped_count,
        resolved_start_tick: resolved_start,
        resolved_end_tick: resolved_end,
        per_track_counts,
        touched_ticks,
        resulting_points,
    })
}

pub fn paste_clipboard_to_lanes(
    clipboard: &AutomationClipboard,
    targets: &[AutomationLane],
    options: &PasteOptions,
    next_point_id_start: u64,
) -> Result<BTreeMap<String, PasteReport>, AutomationCopyPasteError> {
    let mut reports = BTreeMap::new();
    let mut cursor_id = next_point_id_start;
    for target in targets {
        let report = paste_clipboard_to_lane(clipboard, target, options, cursor_id)?;
        let consumed = (report.inserted_count + report.replaced_count) as u64;
        cursor_id = cursor_id.saturating_add(consumed.max(1));
        reports.insert(target.lane_id.clone(), report);
    }
    Ok(reports)
}

pub fn compute_lane_checksum(points: &[AutomationPoint]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let prime: u64 = 0x0000_0100_0000_01b3;
    for point in points {
        for byte in point.tick.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in point.value.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in point.tension.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        let shape_byte = match point.shape {
            CurveShape::Linear => 1u8,
            CurveShape::StepHold => 2u8,
            CurveShape::Bezier => 3u8,
            CurveShape::Exponential => 4u8,
            CurveShape::Logarithmic => 5u8,
        };
        hash ^= u64::from(shape_byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

#[cfg(test)]
mod tests;
