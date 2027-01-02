use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum PointSnapError {
    InvalidPpq(u32),
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidSnapRadius {
        radius_ticks: u64,
    },
    InvalidSwingPercent(f64),
    InvalidValueRange {
        min: f64,
        max: f64,
    },
    InvalidStepSize {
        label: &'static str,
        step: f64,
    },
    InvalidMagnetStrength(f64),
    InvalidZeroEpsilon(f64),
    InvalidDetentAnchor {
        value: f64,
    },
    NonFiniteValue {
        label: &'static str,
    },
    UnitMismatch {
        expected: ValueUnit,
        actual: ValueUnit,
    },
    EmptyPointBatch,
    DuplicatePointId(u64),
    ArithmeticOverflow,
}

impl fmt::Display for PointSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => {
                write!(f, "每四分音符刻度数（PPQ）必须为正整数，当前值：{ppq}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号无效：{numerator}/{denominator}")
            }
            Self::InvalidSnapRadius { radius_ticks } => {
                write!(f, "时间吸附半径必须为正数，当前值：{radius_ticks}")
            }
            Self::InvalidSwingPercent(swing) => {
                write!(f, "摇摆偏移百分比必须在 0.0 到 100.0 之间，当前值：{swing}")
            }
            Self::InvalidValueRange { min, max } => {
                write!(f, "参数值范围无效：下限 {min} 必须小于上限 {max}")
            }
            Self::InvalidStepSize { label, step } => {
                write!(f, "{label}量化步长必须为有限正数，当前值：{step}")
            }
            Self::InvalidMagnetStrength(strength) => {
                write!(f, "磁吸强度必须在 0.0 到 1.0 之间，当前值：{strength}")
            }
            Self::InvalidZeroEpsilon(epsilon) => {
                write!(f, "零点吸附阈值不能为负数或非有限值，当前值：{epsilon}")
            }
            Self::InvalidDetentAnchor { value } => {
                write!(f, "阻尼定位锚点必须为有限数值，当前值：{value}")
            }
            Self::NonFiniteValue { label } => {
                write!(f, "{label}不能为 NaN 或无穷大")
            }
            Self::UnitMismatch { expected, actual } => {
                write!(
                    f,
                    "参数单位不匹配：期望 {}，实际 {}",
                    expected.label_zh(),
                    actual.label_zh()
                )
            }
            Self::EmptyPointBatch => write!(f, "待对齐的自动化控制点集合不能为空"),
            Self::DuplicatePointId(id) => write!(f, "存在重复的控制点编号：{id}"),
            Self::ArithmeticOverflow => write!(f, "时间网格刻度计算发生数值溢出"),
        }
    }
}

impl Error for PointSnapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeGridUnit {
    Off,
    Bar,
    Half,
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    SixtyFourth,
    CustomTicks(u64),
}

impl TimeGridUnit {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Bar => "小节",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
            Self::SixtyFourth => "六十四分音符",
            Self::CustomTicks(_) => "自定义刻度",
        }
    }

    pub fn step_ticks(
        self,
        ppq: u32,
        time_signature: TimeSignature,
    ) -> Result<u64, PointSnapError> {
        if ppq == 0 {
            return Err(PointSnapError::InvalidPpq(ppq));
        }
        time_signature.validate()?;
        let base = u64::from(ppq);
        let ticks = match self {
            Self::Off => 0,
            Self::Bar => {
                let numerator = u64::from(time_signature.numerator);
                let denominator = u64::from(time_signature.denominator);
                base.checked_mul(4)
                    .and_then(|v| v.checked_mul(numerator))
                    .map(|v| v / denominator)
                    .ok_or(PointSnapError::ArithmeticOverflow)?
            }
            Self::Half => base
                .checked_mul(2)
                .ok_or(PointSnapError::ArithmeticOverflow)?,
            Self::Quarter => base,
            Self::Eighth => (base / 2).max(1),
            Self::EighthTriplet => (base / 3).max(1),
            Self::Sixteenth => (base / 4).max(1),
            Self::SixteenthTriplet => (base / 6).max(1),
            Self::ThirtySecond => (base / 8).max(1),
            Self::SixtyFourth => (base / 16).max(1),
            Self::CustomTicks(custom) => {
                if custom == 0 {
                    return Err(PointSnapError::InvalidSnapRadius {
                        radius_ticks: custom,
                    });
                }
                custom
            }
        };
        Ok(ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn validate(self) -> Result<(), PointSnapError> {
        let valid_denominator =
            self.denominator != 0 && self.denominator <= 64 && self.denominator.is_power_of_two();
        if self.numerator == 0 || !valid_denominator {
            return Err(PointSnapError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeSnapMode {
    Nearest,
    Floor,
    Ceil,
    AdaptiveNearest { threshold_ticks: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeSnapConfig {
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub unit: TimeGridUnit,
    pub mode: TimeSnapMode,
    pub swing_percent: f64,
    pub magnet_strength: f64,
    pub snap_radius_ticks: Option<u64>,
    pub relative_offset_ticks: i64,
}

impl Default for TimeSnapConfig {
    fn default() -> Self {
        Self {
            ppq: 960,
            time_signature: TimeSignature::default(),
            unit: TimeGridUnit::Sixteenth,
            mode: TimeSnapMode::Nearest,
            swing_percent: 50.0,
            magnet_strength: 1.0,
            snap_radius_ticks: None,
            relative_offset_ticks: 0,
        }
    }
}

impl TimeSnapConfig {
    pub fn validate(&self) -> Result<(), PointSnapError> {
        if self.ppq == 0 {
            return Err(PointSnapError::InvalidPpq(self.ppq));
        }
        self.time_signature.validate()?;
        if !self.swing_percent.is_finite() || !(0.0..=100.0).contains(&self.swing_percent) {
            return Err(PointSnapError::InvalidSwingPercent(self.swing_percent));
        }
        if !self.magnet_strength.is_finite() || !(0.0..=1.0).contains(&self.magnet_strength) {
            return Err(PointSnapError::InvalidMagnetStrength(self.magnet_strength));
        }
        if let Some(radius) = self.snap_radius_ticks
            && radius == 0
        {
            return Err(PointSnapError::InvalidSnapRadius {
                radius_ticks: radius,
            });
        }
        if matches!(self.unit, TimeGridUnit::CustomTicks(0)) {
            return Err(PointSnapError::InvalidSnapRadius { radius_ticks: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSnapResult {
    pub original_ticks: u64,
    pub snapped_ticks: u64,
    pub delta_ticks: i64,
    pub grid_step_ticks: u64,
    pub grid_index: u64,
    pub beat_index: u64,
    pub was_snapped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValueUnit {
    Decibel,
    Semitone,
    Percent,
    Normalized,
}

impl ValueUnit {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Decibel => "分贝（dB）",
            Self::Semitone => "半音（st）",
            Self::Percent => "百分比（%）",
            Self::Normalized => "归一化（0-1）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValueRoundingMode {
    Nearest,
    Floor,
    Ceil,
    TowardZero,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ValueQuantMode {
    Off,
    UniformStep {
        step: f64,
    },
    DetentAnchors {
        step: f64,
        anchors: Vec<f64>,
        anchor_capture_radius: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueRange {
    pub min: f64,
    pub max: f64,
    pub unit: ValueUnit,
}

impl ValueRange {
    pub fn decibel_default() -> Self {
        Self {
            min: -96.0,
            max: 12.0,
            unit: ValueUnit::Decibel,
        }
    }

    pub fn semitone_default() -> Self {
        Self {
            min: -24.0,
            max: 24.0,
            unit: ValueUnit::Semitone,
        }
    }

    pub fn percent_default() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            unit: ValueUnit::Percent,
        }
    }

    pub fn normalized_default() -> Self {
        Self {
            min: 0.0,
            max: 1.0,
            unit: ValueUnit::Normalized,
        }
    }

    pub fn validate(self) -> Result<(), PointSnapError> {
        if !self.min.is_finite() || !self.max.is_finite() {
            return Err(PointSnapError::NonFiniteValue {
                label: "参数值范围边界",
            });
        }
        if self.min >= self.max {
            return Err(PointSnapError::InvalidValueRange {
                min: self.min,
                max: self.max,
            });
        }
        Ok(())
    }

    pub fn clamp(self, value: f64) -> f64 {
        value.clamp(self.min, self.max)
    }

    pub fn normalize(self, value: f64) -> f64 {
        let span = self.max - self.min;
        ((value - self.min) / span).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValueQuantConfig {
    pub range: ValueRange,
    pub mode: ValueQuantMode,
    pub rounding: ValueRoundingMode,
    pub magnet_strength: f64,
    pub clamp_to_range: bool,
    pub zero_snap_epsilon: f64,
}

impl ValueQuantConfig {
    pub fn decibel_step(step_db: f64) -> Self {
        Self {
            range: ValueRange::decibel_default(),
            mode: ValueQuantMode::DetentAnchors {
                step: step_db,
                anchors: vec![0.0],
                anchor_capture_radius: step_db * 0.45,
            },
            rounding: ValueRoundingMode::Nearest,
            magnet_strength: 1.0,
            clamp_to_range: true,
            zero_snap_epsilon: 0.05,
        }
    }

    pub fn semitone_step(step_st: f64) -> Self {
        Self {
            range: ValueRange::semitone_default(),
            mode: ValueQuantMode::DetentAnchors {
                step: step_st,
                anchors: vec![-12.0, 0.0, 12.0],
                anchor_capture_radius: step_st * 0.45,
            },
            rounding: ValueRoundingMode::Nearest,
            magnet_strength: 1.0,
            clamp_to_range: true,
            zero_snap_epsilon: 0.05,
        }
    }

    pub fn percent_step(step_pct: f64) -> Self {
        Self {
            range: ValueRange::percent_default(),
            mode: ValueQuantMode::DetentAnchors {
                step: step_pct,
                anchors: vec![0.0, 50.0, 100.0],
                anchor_capture_radius: step_pct * 0.45,
            },
            rounding: ValueRoundingMode::Nearest,
            magnet_strength: 1.0,
            clamp_to_range: true,
            zero_snap_epsilon: 0.1,
        }
    }

    pub fn validate(&self) -> Result<(), PointSnapError> {
        self.range.validate()?;
        if !self.magnet_strength.is_finite() || !(0.0..=1.0).contains(&self.magnet_strength) {
            return Err(PointSnapError::InvalidMagnetStrength(self.magnet_strength));
        }
        if !self.zero_snap_epsilon.is_finite() || self.zero_snap_epsilon < 0.0 {
            return Err(PointSnapError::InvalidZeroEpsilon(self.zero_snap_epsilon));
        }
        match &self.mode {
            ValueQuantMode::Off => {}
            ValueQuantMode::UniformStep { step } => {
                if !step.is_finite() || *step <= 0.0 {
                    return Err(PointSnapError::InvalidStepSize {
                        label: self.range.unit.label_zh(),
                        step: *step,
                    });
                }
            }
            ValueQuantMode::DetentAnchors {
                step,
                anchors,
                anchor_capture_radius,
            } => {
                if !step.is_finite() || *step <= 0.0 {
                    return Err(PointSnapError::InvalidStepSize {
                        label: self.range.unit.label_zh(),
                        step: *step,
                    });
                }
                if !anchor_capture_radius.is_finite() || *anchor_capture_radius < 0.0 {
                    return Err(PointSnapError::InvalidZeroEpsilon(*anchor_capture_radius));
                }
                for anchor in anchors {
                    if !anchor.is_finite() {
                        return Err(PointSnapError::InvalidDetentAnchor { value: *anchor });
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValueQuantResult {
    pub original_value: f64,
    pub quantized_value: f64,
    pub delta_value: f64,
    pub normalized_value: f64,
    pub step_index: Option<i64>,
    pub was_quantized: bool,
    pub hit_detent_anchor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CurveShape {
    Linear,
    Hold,
    Smooth,
    FastStart,
    FastEnd,
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AxisLock {
    Both,
    TimeOnly,
    ValueOnly,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CollisionPolicy {
    KeepBoth,
    KeepFirst,
    KeepLast,
    AverageValues,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPoint {
    pub id: u64,
    pub ticks: u64,
    pub value: f64,
    pub unit: ValueUnit,
    pub shape: CurveShape,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualAxisConfig {
    pub time: TimeSnapConfig,
    pub value: ValueQuantConfig,
    pub axis_lock: AxisLock,
    pub collision_policy: CollisionPolicy,
}

impl DualAxisConfig {
    pub fn validate(&self) -> Result<(), PointSnapError> {
        self.time.validate()?;
        self.value.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedPointResult {
    pub id: u64,
    pub unit: ValueUnit,
    pub shape: CurveShape,
    pub locked: bool,
    pub time_result: TimeSnapResult,
    pub value_result: ValueQuantResult,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualAxisAlignmentReport {
    pub points: Vec<AlignedPointResult>,
    pub time_snapped_count: usize,
    pub value_quantized_count: usize,
    pub detent_anchor_hit_count: usize,
    pub locked_skipped_count: usize,
    pub collisions_resolved: usize,
    pub ticks_to_point_ids: BTreeMap<u64, Vec<u64>>,
    pub touched_grid_indices: BTreeSet<u64>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone)]
pub struct DualAxisSnapEngine {
    config: DualAxisConfig,
}

impl DualAxisSnapEngine {
    pub fn new(config: DualAxisConfig) -> Result<Self, PointSnapError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &DualAxisConfig {
        &self.config
    }

    pub fn snap_time(&self, ticks: u64) -> Result<TimeSnapResult, PointSnapError> {
        snap_time_to_grid(ticks, &self.config.time)
    }

    pub fn quantize_value(&self, value: f64) -> Result<ValueQuantResult, PointSnapError> {
        quantize_value_step(value, &self.config.value)
    }

    pub fn snap_point(
        &self,
        point: &AutomationPoint,
    ) -> Result<AlignedPointResult, PointSnapError> {
        if point.unit != self.config.value.range.unit {
            return Err(PointSnapError::UnitMismatch {
                expected: self.config.value.range.unit,
                actual: point.unit,
            });
        }
        if !point.value.is_finite() {
            return Err(PointSnapError::NonFiniteValue {
                label: "自动化控制点参数值",
            });
        }

        let allow_time =
            !point.locked && matches!(self.config.axis_lock, AxisLock::Both | AxisLock::TimeOnly);
        let allow_value =
            !point.locked && matches!(self.config.axis_lock, AxisLock::Both | AxisLock::ValueOnly);

        let time_result = if allow_time {
            snap_time_to_grid(point.ticks, &self.config.time)?
        } else {
            let beat = point.ticks / u64::from(self.config.time.ppq);
            TimeSnapResult {
                original_ticks: point.ticks,
                snapped_ticks: point.ticks,
                delta_ticks: 0,
                grid_step_ticks: 0,
                grid_index: point.ticks,
                beat_index: beat,
                was_snapped: false,
            }
        };

        let value_result = if allow_value {
            quantize_value_step(point.value, &self.config.value)?
        } else {
            let val = if self.config.value.clamp_to_range {
                self.config.value.range.clamp(point.value)
            } else {
                point.value
            };
            ValueQuantResult {
                original_value: point.value,
                quantized_value: val,
                delta_value: val - point.value,
                normalized_value: self.config.value.range.normalize(val),
                step_index: None,
                was_quantized: false,
                hit_detent_anchor: false,
            }
        };

        Ok(AlignedPointResult {
            id: point.id,
            unit: point.unit,
            shape: point.shape,
            locked: point.locked,
            time_result,
            value_result,
        })
    }

    pub fn align_batch(
        &self,
        points: &[AutomationPoint],
    ) -> Result<DualAxisAlignmentReport, PointSnapError> {
        if points.is_empty() {
            return Err(PointSnapError::EmptyPointBatch);
        }

        let mut seen_ids = BTreeSet::new();
        let mut grouped: BTreeMap<u64, Vec<AlignedPointResult>> = BTreeMap::new();
        let mut time_snapped_count = 0usize;
        let mut value_quantized_count = 0usize;
        let mut detent_anchor_hit_count = 0usize;
        let mut locked_skipped_count = 0usize;

        for point in points {
            if !seen_ids.insert(point.id) {
                return Err(PointSnapError::DuplicatePointId(point.id));
            }
            let aligned = self.snap_point(point)?;
            if aligned.locked {
                locked_skipped_count += 1;
            }
            if aligned.time_result.was_snapped {
                time_snapped_count += 1;
            }
            if aligned.value_result.was_quantized {
                value_quantized_count += 1;
            }
            if aligned.value_result.hit_detent_anchor {
                detent_anchor_hit_count += 1;
            }
            grouped
                .entry(aligned.time_result.snapped_ticks)
                .or_default()
                .push(aligned);
        }

        let mut resolved_points = Vec::with_capacity(points.len());
        let mut collisions_resolved = 0usize;
        let mut ticks_to_point_ids: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        let mut touched_grid_indices = BTreeSet::new();

        for (ticks, mut bucket) in grouped {
            if bucket.len() > 1 {
                match self.config.collision_policy {
                    CollisionPolicy::KeepBoth => {
                        for item in bucket {
                            ticks_to_point_ids.entry(ticks).or_default().push(item.id);
                            touched_grid_indices.insert(item.time_result.grid_index);
                            resolved_points.push(item);
                        }
                    }
                    CollisionPolicy::KeepFirst => {
                        collisions_resolved += bucket.len() - 1;
                        if let Some(first) = bucket.into_iter().next() {
                            ticks_to_point_ids.entry(ticks).or_default().push(first.id);
                            touched_grid_indices.insert(first.time_result.grid_index);
                            resolved_points.push(first);
                        }
                    }
                    CollisionPolicy::KeepLast => {
                        collisions_resolved += bucket.len() - 1;
                        if let Some(last) = bucket.pop() {
                            ticks_to_point_ids.entry(ticks).or_default().push(last.id);
                            touched_grid_indices.insert(last.time_result.grid_index);
                            resolved_points.push(last);
                        }
                    }
                    CollisionPolicy::AverageValues => {
                        let count = bucket.len();
                        collisions_resolved += count - 1;
                        let avg_value = bucket
                            .iter()
                            .map(|item| item.value_result.quantized_value)
                            .sum::<f64>()
                            / count as f64;
                        if let Some(mut first) = bucket.into_iter().next() {
                            first.value_result.quantized_value = avg_value;
                            first.value_result.delta_value =
                                avg_value - first.value_result.original_value;
                            first.value_result.normalized_value =
                                self.config.value.range.normalize(avg_value);
                            ticks_to_point_ids.entry(ticks).or_default().push(first.id);
                            touched_grid_indices.insert(first.time_result.grid_index);
                            resolved_points.push(first);
                        }
                    }
                }
            } else if let Some(item) = bucket.pop() {
                ticks_to_point_ids.entry(ticks).or_default().push(item.id);
                touched_grid_indices.insert(item.time_result.grid_index);
                resolved_points.push(item);
            }
        }

        let digest_fnv1a64 = compute_report_digest(&resolved_points);

        Ok(DualAxisAlignmentReport {
            points: resolved_points,
            time_snapped_count,
            value_quantized_count,
            detent_anchor_hit_count,
            locked_skipped_count,
            collisions_resolved,
            ticks_to_point_ids,
            touched_grid_indices,
            digest_fnv1a64,
        })
    }
}

pub fn snap_time_to_grid(
    ticks: u64,
    config: &TimeSnapConfig,
) -> Result<TimeSnapResult, PointSnapError> {
    config.validate()?;
    let beat_index = ticks / u64::from(config.ppq);
    if config.unit == TimeGridUnit::Off || config.magnet_strength == 0.0 {
        return Ok(TimeSnapResult {
            original_ticks: ticks,
            snapped_ticks: ticks,
            delta_ticks: 0,
            grid_step_ticks: 0,
            grid_index: ticks,
            beat_index,
            was_snapped: false,
        });
    }

    let step = config.unit.step_ticks(config.ppq, config.time_signature)?;
    let offset = config.relative_offset_ticks;
    let shifted = (i128::from(ticks))
        .checked_sub(i128::from(offset))
        .ok_or(PointSnapError::ArithmeticOverflow)?;
    let step_i128 = i128::from(step);
    let base_index = shifted.div_euclid(step_i128);
    let lower_shifted = base_index
        .checked_mul(step_i128)
        .ok_or(PointSnapError::ArithmeticOverflow)?;
    let upper_shifted = lower_shifted
        .checked_add(step_i128)
        .ok_or(PointSnapError::ArithmeticOverflow)?;

    let apply_swing = |idx: i128, pos: i128| -> i128 {
        if idx.rem_euclid(2) == 1 && (config.swing_percent - 50.0).abs() > f64::EPSILON {
            let ratio = (config.swing_percent - 50.0) / 50.0;
            let swing_shift = (step as f64 * ratio * 0.5).round() as i128;
            pos.saturating_add(swing_shift)
        } else {
            pos
        }
    };

    let lower_candidate = apply_swing(base_index, lower_shifted)
        .saturating_add(i128::from(offset))
        .max(0) as u64;
    let upper_candidate = apply_swing(base_index + 1, upper_shifted)
        .saturating_add(i128::from(offset))
        .max(0) as u64;

    let dist_lower = ticks.abs_diff(lower_candidate);
    let dist_upper = ticks.abs_diff(upper_candidate);

    let (target_ticks, target_index) = match config.mode {
        TimeSnapMode::Floor => (lower_candidate, base_index.max(0) as u64),
        TimeSnapMode::Ceil => {
            if ticks == lower_candidate {
                (lower_candidate, base_index.max(0) as u64)
            } else {
                (upper_candidate, (base_index + 1).max(0) as u64)
            }
        }
        TimeSnapMode::Nearest => {
            if dist_lower <= dist_upper {
                (lower_candidate, base_index.max(0) as u64)
            } else {
                (upper_candidate, (base_index + 1).max(0) as u64)
            }
        }
        TimeSnapMode::AdaptiveNearest { threshold_ticks } => {
            let best_dist = dist_lower.min(dist_upper);
            if best_dist > threshold_ticks {
                (ticks, base_index.max(0) as u64)
            } else if dist_lower <= dist_upper {
                (lower_candidate, base_index.max(0) as u64)
            } else {
                (upper_candidate, (base_index + 1).max(0) as u64)
            }
        }
    };

    let raw_dist = ticks.abs_diff(target_ticks);
    let within_radius = config
        .snap_radius_ticks
        .is_none_or(|radius| raw_dist <= radius);

    let snapped_ticks = if !within_radius {
        ticks
    } else if (config.magnet_strength - 1.0).abs() <= f64::EPSILON {
        target_ticks
    } else {
        let delta = target_ticks as f64 - ticks as f64;
        let pulled = ticks as f64 + delta * config.magnet_strength;
        pulled.round().max(0.0) as u64
    };

    let delta_ticks = (i128::from(snapped_ticks) - i128::from(ticks))
        .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    let snapped_beat = snapped_ticks / u64::from(config.ppq);

    Ok(TimeSnapResult {
        original_ticks: ticks,
        snapped_ticks,
        delta_ticks,
        grid_step_ticks: step,
        grid_index: target_index,
        beat_index: snapped_beat,
        was_snapped: snapped_ticks != ticks,
    })
}

pub fn quantize_value_step(
    value: f64,
    config: &ValueQuantConfig,
) -> Result<ValueQuantResult, PointSnapError> {
    config.validate()?;
    if !value.is_finite() {
        return Err(PointSnapError::NonFiniteValue {
            label: "输入参数值",
        });
    }

    let base_value = if config.clamp_to_range {
        config.range.clamp(value)
    } else {
        value
    };

    let (target_value, step_index, hit_detent_anchor) = match &config.mode {
        ValueQuantMode::Off => (base_value, None, false),
        ValueQuantMode::UniformStep { step } => {
            let scaled = base_value / *step;
            let rounded_steps = apply_rounding(scaled, config.rounding);
            let quantized = rounded_steps * *step;
            (quantized, Some(rounded_steps as i64), false)
        }
        ValueQuantMode::DetentAnchors {
            step,
            anchors,
            anchor_capture_radius,
        } => {
            let mut closest_anchor: Option<(f64, f64)> = None;
            for anchor in anchors {
                let dist = (base_value - *anchor).abs();
                if dist <= *anchor_capture_radius {
                    match closest_anchor {
                        Some((_, best_dist)) if dist >= best_dist => {}
                        _ => closest_anchor = Some((*anchor, dist)),
                    }
                }
            }
            if let Some((anchor_val, _)) = closest_anchor {
                let idx = (anchor_val / *step).round() as i64;
                (anchor_val, Some(idx), true)
            } else {
                let scaled = base_value / *step;
                let rounded_steps = apply_rounding(scaled, config.rounding);
                let quantized = rounded_steps * *step;
                (quantized, Some(rounded_steps as i64), false)
            }
        }
    };

    let blended = if config.magnet_strength == 0.0 || matches!(config.mode, ValueQuantMode::Off) {
        base_value
    } else if (config.magnet_strength - 1.0).abs() <= f64::EPSILON {
        target_value
    } else {
        base_value + (target_value - base_value) * config.magnet_strength
    };

    let zero_snapped = if config.zero_snap_epsilon > 0.0
        && blended.abs() <= config.zero_snap_epsilon
        && config.range.min <= 0.0
        && config.range.max >= 0.0
    {
        0.0
    } else {
        blended
    };

    let final_value = if config.clamp_to_range {
        config.range.clamp(zero_snapped)
    } else {
        zero_snapped
    };

    let normalized_value = config.range.normalize(final_value);
    let delta_value = final_value - value;
    let was_quantized = (final_value - value).abs() > 1e-12;

    Ok(ValueQuantResult {
        original_value: value,
        quantized_value: final_value,
        delta_value,
        normalized_value,
        step_index,
        was_quantized,
        hit_detent_anchor,
    })
}

fn apply_rounding(value: f64, mode: ValueRoundingMode) -> f64 {
    match mode {
        ValueRoundingMode::Nearest => value.round(),
        ValueRoundingMode::Floor => value.floor(),
        ValueRoundingMode::Ceil => value.ceil(),
        ValueRoundingMode::TowardZero => value.trunc(),
    }
}

fn compute_report_digest(points: &[AlignedPointResult]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    for item in points {
        for byte in item.id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in item.time_result.snapped_ticks.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in item.value_result.quantized_value.to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    }
    hash
}

#[cfg(test)]
mod tests;
