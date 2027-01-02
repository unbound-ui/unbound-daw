use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MorphCorner {
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
}

impl MorphCorner {
    pub fn all() -> [MorphCorner; 4] {
        [
            MorphCorner::BottomLeft,
            MorphCorner::BottomRight,
            MorphCorner::TopLeft,
            MorphCorner::TopRight,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            MorphCorner::BottomLeft => "左下角",
            MorphCorner::BottomRight => "右下角",
            MorphCorner::TopLeft => "左上角",
            MorphCorner::TopRight => "右上角",
        }
    }

    pub fn index(self) -> usize {
        match self {
            MorphCorner::BottomLeft => 0,
            MorphCorner::BottomRight => 1,
            MorphCorner::TopLeft => 2,
            MorphCorner::TopRight => 3,
        }
    }

    pub fn unit_coord(self) -> MorphCoord {
        match self {
            MorphCorner::BottomLeft => MorphCoord { x: 0.0, y: 0.0 },
            MorphCorner::BottomRight => MorphCoord { x: 1.0, y: 0.0 },
            MorphCorner::TopLeft => MorphCoord { x: 0.0, y: 1.0 },
            MorphCorner::TopRight => MorphCoord { x: 1.0, y: 1.0 },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MorphPadError {
    NonFiniteInput {
        field: &'static str,
    },
    InvalidBounds {
        axis: &'static str,
        min: String,
        max: String,
    },
    OutOfBounds {
        axis: &'static str,
        value: String,
        min: String,
        max: String,
    },
    InvalidDeadZone {
        value: String,
    },
    MissingCorner {
        corner: &'static str,
    },
    DuplicateCorner {
        corner: &'static str,
    },
    EmptyParameterName,
    UnknownParameter {
        name: String,
    },
    InconsistentCornerParameter {
        corner: &'static str,
        name: String,
    },
    NegativeWeight {
        corner: &'static str,
        weight: String,
    },
    WeightSumMismatch {
        sum: String,
    },
    InvalidStepCount {
        axis: &'static str,
        steps: usize,
    },
    InvalidTolerance {
        value: String,
    },
}

impl fmt::Display for MorphPadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MorphPadError::NonFiniteInput { field } => {
                write!(f, "字段「{field}」必须为有限实数")
            }
            MorphPadError::InvalidBounds { axis, min, max } => {
                write!(f, "轴「{axis}」边界无效：最小值 {min} 必须小于最大值 {max}")
            }
            MorphPadError::OutOfBounds {
                axis,
                value,
                min,
                max,
            } => {
                write!(f, "轴「{axis}」取值 {value} 超出允许范围 [{min}, {max}]")
            }
            MorphPadError::InvalidDeadZone { value } => {
                write!(f, "边缘死区阈值 {value} 无效，必须在 [0, 0.5) 内")
            }
            MorphPadError::MissingCorner { corner } => {
                write!(f, "缺少角点预设：{corner}")
            }
            MorphPadError::DuplicateCorner { corner } => {
                write!(f, "存在重复角点预设：{corner}")
            }
            MorphPadError::EmptyParameterName => {
                write!(f, "参数名称不能为空或仅含空白字符")
            }
            MorphPadError::UnknownParameter { name } => {
                write!(f, "未在形变控制板中定义参数「{name}」")
            }
            MorphPadError::InconsistentCornerParameter { corner, name } => {
                write!(
                    f,
                    "角点「{corner}」的参数集合与其他角点不一致，差异项：「{name}」"
                )
            }
            MorphPadError::NegativeWeight { corner, weight } => {
                write!(f, "角点「{corner}」的双线性权重不能为负数：{weight}")
            }
            MorphPadError::WeightSumMismatch { sum } => {
                write!(f, "双线性权重总和异常：{sum}（应等于 1）")
            }
            MorphPadError::InvalidStepCount { axis, steps } => {
                write!(f, "轴「{axis}」采样步数 {steps} 无效，至少需要 2 步")
            }
            MorphPadError::InvalidTolerance { value } => {
                write!(f, "校验容差 {value} 无效，必须为非负有限实数")
            }
        }
    }
}

impl std::error::Error for MorphPadError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPolicy {
    Reject,
    Clamp,
    Reflect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisBounds {
    pub min: f64,
    pub max: f64,
}

impl AxisBounds {
    pub fn unit() -> Self {
        Self { min: 0.0, max: 1.0 }
    }

    pub fn new(axis: &'static str, min: f64, max: f64) -> Result<Self, MorphPadError> {
        let bounds = Self { min, max };
        bounds.validate(axis)?;
        Ok(bounds)
    }

    pub fn validate(&self, axis: &'static str) -> Result<(), MorphPadError> {
        if !self.min.is_finite() {
            return Err(MorphPadError::NonFiniteInput { field: axis });
        }
        if !self.max.is_finite() {
            return Err(MorphPadError::NonFiniteInput { field: axis });
        }
        if self.min >= self.max {
            return Err(MorphPadError::InvalidBounds {
                axis,
                min: format!("{:.6}", self.min),
                max: format!("{:.6}", self.max),
            });
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        self.max - self.min
    }

    pub fn contains(&self, value: f64) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }

    pub fn normalize(
        &self,
        axis: &'static str,
        value: f64,
        policy: BoundaryPolicy,
    ) -> Result<f64, MorphPadError> {
        self.validate(axis)?;
        if !value.is_finite() {
            return Err(MorphPadError::NonFiniteInput { field: axis });
        }
        let raw_t = (value - self.min) / self.span();
        match policy {
            BoundaryPolicy::Reject => {
                if value < self.min || value > self.max {
                    return Err(MorphPadError::OutOfBounds {
                        axis,
                        value: format!("{:.6}", value),
                        min: format!("{:.6}", self.min),
                        max: format!("{:.6}", self.max),
                    });
                }
                Ok(raw_t.clamp(0.0, 1.0))
            }
            BoundaryPolicy::Clamp => Ok(raw_t.clamp(0.0, 1.0)),
            BoundaryPolicy::Reflect => Ok(reflect_unit(raw_t)),
        }
    }

    pub fn denormalize(&self, t: f64) -> Result<f64, MorphPadError> {
        if !t.is_finite() {
            return Err(MorphPadError::NonFiniteInput { field: "t" });
        }
        Ok(self.min + t.clamp(0.0, 1.0) * self.span())
    }
}

fn reflect_unit(raw: f64) -> f64 {
    let period = raw.rem_euclid(2.0);
    if period <= 1.0 {
        period
    } else {
        (2.0 - period).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MorphCoord {
    pub x: f64,
    pub y: f64,
}

impl MorphCoord {
    pub fn new(x: f64, y: f64) -> Result<Self, MorphPadError> {
        let coord = Self { x, y };
        coord.validate()?;
        Ok(coord)
    }

    pub fn validate(&self) -> Result<(), MorphPadError> {
        if !self.x.is_finite() {
            return Err(MorphPadError::NonFiniteInput { field: "x" });
        }
        if !self.y.is_finite() {
            return Err(MorphPadError::NonFiniteInput { field: "y" });
        }
        if self.x < 0.0 || self.x > 1.0 {
            return Err(MorphPadError::OutOfBounds {
                axis: "x",
                value: format!("{:.6}", self.x),
                min: "0.000000".to_string(),
                max: "1.000000".to_string(),
            });
        }
        if self.y < 0.0 || self.y > 1.0 {
            return Err(MorphPadError::OutOfBounds {
                axis: "y",
                value: format!("{:.6}", self.y),
                min: "0.000000".to_string(),
                max: "1.000000".to_string(),
            });
        }
        Ok(())
    }

    pub fn apply_dead_zone(self, dead_zone: f64) -> Result<Self, MorphPadError> {
        self.validate()?;
        validate_dead_zone(dead_zone)?;
        if dead_zone == 0.0 {
            return Ok(self);
        }
        Ok(Self {
            x: apply_axis_dead_zone(self.x, dead_zone),
            y: apply_axis_dead_zone(self.y, dead_zone),
        })
    }
}

fn validate_dead_zone(dead_zone: f64) -> Result<(), MorphPadError> {
    if !dead_zone.is_finite() {
        return Err(MorphPadError::NonFiniteInput { field: "dead_zone" });
    }
    if dead_zone < 0.0 || dead_zone >= 0.5 {
        return Err(MorphPadError::InvalidDeadZone {
            value: format!("{:.6}", dead_zone),
        });
    }
    Ok(())
}

fn apply_axis_dead_zone(value: f64, dead_zone: f64) -> f64 {
    if value <= dead_zone {
        0.0
    } else if value >= 1.0 - dead_zone {
        1.0
    } else {
        ((value - dead_zone) / (1.0 - 2.0 * dead_zone)).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MorphPadBounds {
    pub x: AxisBounds,
    pub y: AxisBounds,
    pub dead_zone: f64,
}

impl MorphPadBounds {
    pub fn unit() -> Self {
        Self {
            x: AxisBounds::unit(),
            y: AxisBounds::unit(),
            dead_zone: 0.0,
        }
    }

    pub fn new(x: AxisBounds, y: AxisBounds, dead_zone: f64) -> Result<Self, MorphPadError> {
        let bounds = Self { x, y, dead_zone };
        bounds.validate()?;
        Ok(bounds)
    }

    pub fn validate(&self) -> Result<(), MorphPadError> {
        self.x.validate("x")?;
        self.y.validate("y")?;
        validate_dead_zone(self.dead_zone)?;
        Ok(())
    }

    pub fn normalize_xy(
        &self,
        raw_x: f64,
        raw_y: f64,
        policy: BoundaryPolicy,
    ) -> Result<MorphCoord, MorphPadError> {
        self.validate()?;
        let nx = self.x.normalize("x", raw_x, policy)?;
        let ny = self.y.normalize("y", raw_y, policy)?;
        MorphCoord { x: nx, y: ny }.apply_dead_zone(self.dead_zone)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BilinearWeights {
    pub bottom_left: f64,
    pub bottom_right: f64,
    pub top_left: f64,
    pub top_right: f64,
}

impl BilinearWeights {
    pub fn from_coord(coord: MorphCoord) -> Result<Self, MorphPadError> {
        coord.validate()?;
        let inv_x = 1.0 - coord.x;
        let inv_y = 1.0 - coord.y;
        let weights = Self {
            bottom_left: inv_x * inv_y,
            bottom_right: coord.x * inv_y,
            top_left: inv_x * coord.y,
            top_right: coord.x * coord.y,
        };
        weights.validate(1e-9)?;
        Ok(weights)
    }

    pub fn sum(&self) -> f64 {
        self.bottom_left + self.bottom_right + self.top_left + self.top_right
    }

    pub fn as_entries(&self) -> [(MorphCorner, f64); 4] {
        [
            (MorphCorner::BottomLeft, self.bottom_left),
            (MorphCorner::BottomRight, self.bottom_right),
            (MorphCorner::TopLeft, self.top_left),
            (MorphCorner::TopRight, self.top_right),
        ]
    }

    pub fn validate(&self, tolerance: f64) -> Result<(), MorphPadError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(MorphPadError::InvalidTolerance {
                value: format!("{:.9}", tolerance),
            });
        }
        for (corner, weight) in self.as_entries() {
            if !weight.is_finite() {
                return Err(MorphPadError::NonFiniteInput {
                    field: corner.label(),
                });
            }
            if weight < -tolerance {
                return Err(MorphPadError::NegativeWeight {
                    corner: corner.label(),
                    weight: format!("{:.9}", weight),
                });
            }
        }
        let sum = self.sum();
        if !sum.is_finite() || (sum - 1.0).abs() > tolerance {
            return Err(MorphPadError::WeightSumMismatch {
                sum: format!("{:.9}", sum),
            });
        }
        Ok(())
    }

    pub fn dominant_corner(&self) -> MorphCorner {
        let mut best = MorphCorner::BottomLeft;
        let mut best_weight = self.bottom_left;
        for (corner, weight) in self.as_entries() {
            if weight > best_weight {
                best = corner;
                best_weight = weight;
            }
        }
        best
    }

    pub fn interpolate_scalar(&self, values: [f64; 4]) -> Result<f64, MorphPadError> {
        for val in values {
            if !val.is_finite() {
                return Err(MorphPadError::NonFiniteInput { field: "value" });
            }
        }
        let blended = self.bottom_left * values[0]
            + self.bottom_right * values[1]
            + self.top_left * values[2]
            + self.top_right * values[3];
        if !blended.is_finite() {
            return Err(MorphPadError::NonFiniteInput { field: "blended" });
        }
        Ok(blended)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphCornerPreset {
    pub corner: MorphCorner,
    pub params: BTreeMap<String, f64>,
}

impl MorphCornerPreset {
    pub fn new(corner: MorphCorner, params: BTreeMap<String, f64>) -> Self {
        Self { corner, params }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphEvaluation {
    pub coord: MorphCoord,
    pub weights: BilinearWeights,
    pub values: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphPadAuditReport {
    pub corner_count: usize,
    pub parameter_count: usize,
    pub corners_exact: bool,
    pub max_weight_sum_error: f64,
    pub sampled_points: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphPadSpec {
    bounds: MorphPadBounds,
    parameter_names: BTreeSet<String>,
    corners: BTreeMap<MorphCorner, BTreeMap<String, f64>>,
}

impl MorphPadSpec {
    pub fn new(
        bounds: MorphPadBounds,
        presets: Vec<MorphCornerPreset>,
    ) -> Result<Self, MorphPadError> {
        bounds.validate()?;
        let mut corners: BTreeMap<MorphCorner, BTreeMap<String, f64>> = BTreeMap::new();
        for preset in presets {
            if corners.contains_key(&preset.corner) {
                return Err(MorphPadError::DuplicateCorner {
                    corner: preset.corner.label(),
                });
            }
            for (name, value) in &preset.params {
                if name.trim().is_empty() {
                    return Err(MorphPadError::EmptyParameterName);
                }
                if !value.is_finite() {
                    return Err(MorphPadError::NonFiniteInput {
                        field: preset.corner.label(),
                    });
                }
            }
            corners.insert(preset.corner, preset.params);
        }
        for corner in MorphCorner::all() {
            if !corners.contains_key(&corner) {
                return Err(MorphPadError::MissingCorner {
                    corner: corner.label(),
                });
            }
        }
        let reference = match corners.get(&MorphCorner::BottomLeft) {
            Some(map) => map,
            None => {
                return Err(MorphPadError::MissingCorner {
                    corner: MorphCorner::BottomLeft.label(),
                });
            }
        };
        let parameter_names: BTreeSet<String> = reference.keys().cloned().collect();
        for corner in MorphCorner::all() {
            let map = match corners.get(&corner) {
                Some(m) => m,
                None => {
                    return Err(MorphPadError::MissingCorner {
                        corner: corner.label(),
                    });
                }
            };
            for name in &parameter_names {
                if !map.contains_key(name) {
                    return Err(MorphPadError::InconsistentCornerParameter {
                        corner: corner.label(),
                        name: name.clone(),
                    });
                }
            }
            for name in map.keys() {
                if !parameter_names.contains(name) {
                    return Err(MorphPadError::InconsistentCornerParameter {
                        corner: corner.label(),
                        name: name.clone(),
                    });
                }
            }
        }
        Ok(Self {
            bounds,
            parameter_names,
            corners,
        })
    }

    pub fn bounds(&self) -> &MorphPadBounds {
        &self.bounds
    }

    pub fn parameter_names(&self) -> &BTreeSet<String> {
        &self.parameter_names
    }

    pub fn evaluate(
        &self,
        raw_x: f64,
        raw_y: f64,
        policy: BoundaryPolicy,
    ) -> Result<MorphEvaluation, MorphPadError> {
        let coord = self.bounds.normalize_xy(raw_x, raw_y, policy)?;
        self.evaluate_normalized(coord)
    }

    pub fn evaluate_normalized(&self, coord: MorphCoord) -> Result<MorphEvaluation, MorphPadError> {
        let weights = BilinearWeights::from_coord(coord)?;
        let mut values = BTreeMap::new();
        for name in &self.parameter_names {
            let corner_vals = self.corner_values(name)?;
            let blended = weights.interpolate_scalar(corner_vals)?;
            values.insert(name.clone(), blended);
        }
        Ok(MorphEvaluation {
            coord,
            weights,
            values,
        })
    }

    pub fn corner_values(&self, param: &str) -> Result<[f64; 4], MorphPadError> {
        if !self.parameter_names.contains(param) {
            return Err(MorphPadError::UnknownParameter {
                name: param.to_string(),
            });
        }
        let mut out = [0.0; 4];
        for corner in MorphCorner::all() {
            let val = self
                .corners
                .get(&corner)
                .and_then(|map| map.get(param))
                .copied();
            match val {
                Some(v) => out[corner.index()] = v,
                None => {
                    return Err(MorphPadError::InconsistentCornerParameter {
                        corner: corner.label(),
                        name: param.to_string(),
                    });
                }
            }
        }
        Ok(out)
    }

    pub fn parameter_range(&self, param: &str) -> Result<(f64, f64), MorphPadError> {
        let vals = self.corner_values(param)?;
        let mut min_v = vals[0];
        let mut max_v = vals[0];
        for v in vals.iter().copied().skip(1) {
            if v < min_v {
                min_v = v;
            }
            if v > max_v {
                max_v = v;
            }
        }
        Ok((min_v, max_v))
    }

    pub fn sample_grid(
        &self,
        steps_x: usize,
        steps_y: usize,
    ) -> Result<Vec<MorphEvaluation>, MorphPadError> {
        if steps_x < 2 {
            return Err(MorphPadError::InvalidStepCount {
                axis: "x",
                steps: steps_x,
            });
        }
        if steps_y < 2 {
            return Err(MorphPadError::InvalidStepCount {
                axis: "y",
                steps: steps_y,
            });
        }
        let mut samples = Vec::with_capacity(steps_x * steps_y);
        let denom_x = (steps_x - 1) as f64;
        let denom_y = (steps_y - 1) as f64;
        for iy in 0..steps_y {
            let y = (iy as f64) / denom_y;
            for ix in 0..steps_x {
                let x = (ix as f64) / denom_x;
                samples.push(self.evaluate_normalized(MorphCoord { x, y })?);
            }
        }
        Ok(samples)
    }

    pub fn audit_corner_reproduction(&self, tolerance: f64) -> Result<bool, MorphPadError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(MorphPadError::InvalidTolerance {
                value: format!("{:.9}", tolerance),
            });
        }
        for corner in MorphCorner::all() {
            let eval = self.evaluate_normalized(corner.unit_coord())?;
            let preset = match self.corners.get(&corner) {
                Some(map) => map,
                None => {
                    return Err(MorphPadError::MissingCorner {
                        corner: corner.label(),
                    });
                }
            };
            for (name, expected) in preset {
                let actual = match eval.values.get(name) {
                    Some(v) => *v,
                    None => {
                        return Err(MorphPadError::InconsistentCornerParameter {
                            corner: corner.label(),
                            name: name.clone(),
                        });
                    }
                };
                if (actual - expected).abs() > tolerance {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    pub fn audit_grid(
        &self,
        steps_x: usize,
        steps_y: usize,
        tolerance: f64,
    ) -> Result<MorphPadAuditReport, MorphPadError> {
        let corners_exact = self.audit_corner_reproduction(tolerance)?;
        let samples = self.sample_grid(steps_x, steps_y)?;
        let mut max_err = 0.0;
        for sample in &samples {
            sample.weights.validate(tolerance)?;
            let err = (sample.weights.sum() - 1.0).abs();
            if err > max_err {
                max_err = err;
            }
        }
        Ok(MorphPadAuditReport {
            corner_count: self.corners.len(),
            parameter_count: self.parameter_names.len(),
            corners_exact,
            max_weight_sum_error: max_err,
            sampled_points: samples.len(),
        })
    }
}

#[cfg(test)]
mod tests;
