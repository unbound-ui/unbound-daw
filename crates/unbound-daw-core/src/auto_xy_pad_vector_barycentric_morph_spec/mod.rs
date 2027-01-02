use core::fmt;
use std::collections::BTreeMap;
use std::error::Error;

const EPSILON: f64 = 1e-12;
const BOUNDARY_TOLERANCE: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuadCorner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl QuadCorner {
    pub fn all() -> [Self; 4] {
        [
            Self::TopLeft,
            Self::TopRight,
            Self::BottomRight,
            Self::BottomLeft,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TopLeft => "左上角 A",
            Self::TopRight => "右上角 B",
            Self::BottomRight => "右下角 C",
            Self::BottomLeft => "左下角 D",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XyPoint {
    pub x: f64,
    pub y: f64,
}

impl XyPoint {
    pub fn new_unbounded(x: f64, y: f64) -> Result<Self, XyPadMorphError> {
        if !x.is_finite() {
            return Err(XyPadMorphError::NonFiniteCoordinate {
                axis: "横轴 X",
                value: x,
            });
        }
        if !y.is_finite() {
            return Err(XyPadMorphError::NonFiniteCoordinate {
                axis: "纵轴 Y",
                value: y,
            });
        }
        Ok(Self { x, y })
    }

    pub fn new_unit(x: f64, y: f64) -> Result<Self, XyPadMorphError> {
        let point = Self::new_unbounded(x, y)?;
        if !(0.0..=1.0).contains(&point.x) {
            return Err(XyPadMorphError::CoordinateOutOfBounds {
                axis: "横轴 X",
                value: point.x,
            });
        }
        if !(0.0..=1.0).contains(&point.y) {
            return Err(XyPadMorphError::CoordinateOutOfBounds {
                axis: "纵轴 Y",
                value: point.y,
            });
        }
        Ok(point)
    }

    pub fn clamped_unit(self) -> Self {
        let x = if self.x.is_finite() {
            self.x.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let y = if self.y.is_finite() {
            self.y.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self { x, y }
    }

    pub fn distance_to(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    pub fn lerp(self, other: Self, t: f64) -> Result<Self, XyPadMorphError> {
        if !t.is_finite() {
            return Err(XyPadMorphError::NonFiniteCoordinate {
                axis: "插值因子",
                value: t,
            });
        }
        let clamped = t.clamp(0.0, 1.0);
        Self::new_unbounded(
            self.x + (other.x - self.x) * clamped,
            self.y + (other.y - self.y) * clamped,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum XyPadMorphError {
    NonFiniteCoordinate {
        axis: &'static str,
        value: f64,
    },
    CoordinateOutOfBounds {
        axis: &'static str,
        value: f64,
    },
    InvalidQuadGeometry {
        reason: String,
    },
    PointOutsideQuad {
        x: f64,
        y: f64,
    },
    EmptyCornerPreset {
        corner: QuadCorner,
    },
    MissingCornerParameter {
        corner: QuadCorner,
        parameter_id: String,
    },
    InvalidParameterValue {
        parameter_id: String,
        value: f64,
    },
    InvalidMorphCurve {
        exponent: f64,
    },
    InvalidSmoothingRate {
        factor: f64,
    },
    EmptyTrajectory,
    InvalidTrajectoryOrder {
        previous_beat: f64,
        current_beat: f64,
    },
    UnknownSnapshotName {
        name: String,
    },
    InvalidWeightSum {
        sum: f64,
    },
}

impl fmt::Display for XyPadMorphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteCoordinate { axis, value } => {
                write!(f, "{axis}坐标不是有限实数：{value}")
            }
            Self::CoordinateOutOfBounds { axis, value } => {
                write!(f, "{axis}坐标超出单位区间 [0.0, 1.0]：{value}")
            }
            Self::InvalidQuadGeometry { reason } => {
                write!(f, "四边形控制面几何非法：{reason}")
            }
            Self::PointOutsideQuad { x, y } => {
                write!(f, "触控点 ({x:.6}, {y:.6}) 位于四边形控制面外部")
            }
            Self::EmptyCornerPreset { corner } => {
                write!(f, "缺少{}的参数预设定义", corner.label_zh())
            }
            Self::MissingCornerParameter {
                corner,
                parameter_id,
            } => {
                write!(
                    f,
                    "{}预设缺少已绑定参数「{parameter_id}」",
                    corner.label_zh()
                )
            }
            Self::InvalidParameterValue {
                parameter_id,
                value,
            } => {
                write!(f, "参数「{parameter_id}」的取值非法或越界：{value}")
            }
            Self::InvalidMorphCurve { exponent } => {
                write!(f, "混合曲线指数必须为正有限实数：{exponent}")
            }
            Self::InvalidSmoothingRate { factor } => {
                write!(f, "手势平滑系数必须位于区间 (0.0, 1.0]：{factor}")
            }
            Self::EmptyTrajectory => {
                write!(f, "自动化轨迹关键帧列表不能为空")
            }
            Self::InvalidTrajectoryOrder {
                previous_beat,
                current_beat,
            } => {
                write!(
                    f,
                    "自动化轨迹拍位必须非递减：前一拍位 {previous_beat:.6} 大于当前拍位 {current_beat:.6}"
                )
            }
            Self::UnknownSnapshotName { name } => {
                write!(f, "未找到名为「{name}」的坐标快照")
            }
            Self::InvalidWeightSum { sum } => {
                write!(f, "四角重心权重之和异常：{sum}")
            }
        }
    }
}

impl Error for XyPadMorphError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadGeometry {
    pub top_left: XyPoint,
    pub top_right: XyPoint,
    pub bottom_right: XyPoint,
    pub bottom_left: XyPoint,
}

impl QuadGeometry {
    pub fn unit_square() -> Self {
        Self {
            top_left: XyPoint { x: 0.0, y: 1.0 },
            top_right: XyPoint { x: 1.0, y: 1.0 },
            bottom_right: XyPoint { x: 1.0, y: 0.0 },
            bottom_left: XyPoint { x: 0.0, y: 0.0 },
        }
    }

    pub fn diamond_vector() -> Self {
        Self {
            top_left: XyPoint { x: 0.5, y: 1.0 },
            top_right: XyPoint { x: 1.0, y: 0.5 },
            bottom_right: XyPoint { x: 0.5, y: 0.0 },
            bottom_left: XyPoint { x: 0.0, y: 0.5 },
        }
    }

    pub fn from_vertices(
        top_left: XyPoint,
        top_right: XyPoint,
        bottom_right: XyPoint,
        bottom_left: XyPoint,
    ) -> Result<Self, XyPadMorphError> {
        let vertices = [top_left, top_right, bottom_right, bottom_left];
        for vertex in vertices {
            XyPoint::new_unbounded(vertex.x, vertex.y)?;
        }

        let mut positive_count = 0usize;
        let mut negative_count = 0usize;
        for idx in 0..4 {
            let a = vertices[idx];
            let b = vertices[(idx + 1) % 4];
            let c = vertices[(idx + 2) % 4];
            if a.distance_to(b) <= EPSILON {
                return Err(XyPadMorphError::InvalidQuadGeometry {
                    reason: String::from("存在重合顶点，边长为零"),
                });
            }
            let cross = cross_2d(a, b, c);
            if cross.abs() <= EPSILON {
                return Err(XyPadMorphError::InvalidQuadGeometry {
                    reason: String::from("存在三点共线，四边形退化"),
                });
            }
            if cross > 0.0 {
                positive_count += 1;
            } else {
                negative_count += 1;
            }
        }

        if positive_count != 4 && negative_count != 4 {
            return Err(XyPadMorphError::InvalidQuadGeometry {
                reason: String::from("四边形不是严格凸多边形，存在凹角或自相交"),
            });
        }

        let quad = Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        };
        if quad.area() <= EPSILON {
            return Err(XyPadMorphError::InvalidQuadGeometry {
                reason: String::from("四边形面积过小或为零"),
            });
        }

        Ok(quad)
    }

    pub fn vertices(self) -> [XyPoint; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }

    pub fn vertex_for(self, corner: QuadCorner) -> XyPoint {
        match corner {
            QuadCorner::TopLeft => self.top_left,
            QuadCorner::TopRight => self.top_right,
            QuadCorner::BottomRight => self.bottom_right,
            QuadCorner::BottomLeft => self.bottom_left,
        }
    }

    pub fn signed_area(self) -> f64 {
        let v = self.vertices();
        let mut sum = 0.0;
        for idx in 0..4 {
            let next = (idx + 1) % 4;
            sum += v[idx].x * v[next].y - v[next].x * v[idx].y;
        }
        0.5 * sum
    }

    pub fn area(self) -> f64 {
        self.signed_area().abs()
    }

    pub fn contains_point(self, point: XyPoint) -> bool {
        let v = self.vertices();
        let orientation = if self.signed_area() >= 0.0 { 1.0 } else { -1.0 };
        for idx in 0..4 {
            let a = v[idx];
            let b = v[(idx + 1) % 4];
            let signed = cross_2d(a, b, point) * orientation;
            if signed < -BOUNDARY_TOLERANCE {
                return false;
            }
        }
        true
    }

    pub fn project_to_boundary(self, point: XyPoint) -> XyPoint {
        let v = self.vertices();
        let mut best_point = v[0];
        let mut best_dist_sq = f64::INFINITY;
        for idx in 0..4 {
            let a = v[idx];
            let b = v[(idx + 1) % 4];
            let candidate = project_onto_segment(point, a, b);
            let dx = candidate.x - point.x;
            let dy = candidate.y - point.y;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq < best_dist_sq {
                best_dist_sq = dist_sq;
                best_point = candidate;
            }
        }
        best_point
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerWeights {
    pub top_left: f64,
    pub top_right: f64,
    pub bottom_right: f64,
    pub bottom_left: f64,
}

impl CornerWeights {
    pub fn from_array(values: [f64; 4]) -> Self {
        Self {
            top_left: values[0],
            top_right: values[1],
            bottom_right: values[2],
            bottom_left: values[3],
        }
    }

    pub fn as_array(self) -> [f64; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }

    pub fn weight_for(self, corner: QuadCorner) -> f64 {
        match corner {
            QuadCorner::TopLeft => self.top_left,
            QuadCorner::TopRight => self.top_right,
            QuadCorner::BottomRight => self.bottom_right,
            QuadCorner::BottomLeft => self.bottom_left,
        }
    }

    pub fn sum(self) -> f64 {
        self.top_left + self.top_right + self.bottom_right + self.bottom_left
    }

    pub fn validate(self) -> Result<(), XyPadMorphError> {
        let arr = self.as_array();
        for w in arr {
            if !w.is_finite() || w < -BOUNDARY_TOLERANCE {
                return Err(XyPadMorphError::InvalidWeightSum { sum: self.sum() });
            }
        }
        let total = self.sum();
        if !total.is_finite() || (total - 1.0).abs() > 1e-6 {
            return Err(XyPadMorphError::InvalidWeightSum { sum: total });
        }
        Ok(())
    }

    pub fn normalized(self) -> Result<Self, XyPadMorphError> {
        let clamped = [
            self.top_left.max(0.0),
            self.top_right.max(0.0),
            self.bottom_right.max(0.0),
            self.bottom_left.max(0.0),
        ];
        let total = clamped[0] + clamped[1] + clamped[2] + clamped[3];
        if !total.is_finite() || total <= EPSILON {
            return Err(XyPadMorphError::InvalidWeightSum { sum: total });
        }
        Ok(Self::from_array([
            clamped[0] / total,
            clamped[1] / total,
            clamped[2] / total,
            clamped[3] / total,
        ]))
    }

    pub fn dominant_corner(self) -> QuadCorner {
        let pairs = [
            (QuadCorner::TopLeft, self.top_left),
            (QuadCorner::TopRight, self.top_right),
            (QuadCorner::BottomRight, self.bottom_right),
            (QuadCorner::BottomLeft, self.bottom_left),
        ];
        let mut best_corner = QuadCorner::TopLeft;
        let mut best_weight = f64::NEG_INFINITY;
        for (corner, weight) in pairs {
            if weight > best_weight {
                best_weight = weight;
                best_corner = corner;
            }
        }
        best_corner
    }

    pub fn reconstruct_point(self, quad: QuadGeometry) -> XyPoint {
        let v = quad.vertices();
        let w = self.as_array();
        let mut x = 0.0;
        let mut y = 0.0;
        for idx in 0..4 {
            x += w[idx] * v[idx].x;
            y += w[idx] * v[idx].y;
        }
        XyPoint { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MorphWeightModel {
    BilinearUnit,
    WachspressBarycentric,
    MeanValueBarycentric,
    DiagonalTriangulatedBarycentric { split_tl_br: bool },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WeightShapingCurve {
    Linear,
    EqualPower,
    PowerFocus { exponent: f64 },
}

impl WeightShapingCurve {
    pub fn validate(self) -> Result<(), XyPadMorphError> {
        match self {
            Self::Linear | Self::EqualPower => Ok(()),
            Self::PowerFocus { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    Err(XyPadMorphError::InvalidMorphCurve { exponent })
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn apply(self, weights: CornerWeights) -> Result<CornerWeights, XyPadMorphError> {
        self.validate()?;
        match self {
            Self::Linear => weights.normalized(),
            Self::EqualPower => {
                let norm = weights.normalized()?;
                Ok(CornerWeights {
                    top_left: norm.top_left.sqrt(),
                    top_right: norm.top_right.sqrt(),
                    bottom_right: norm.bottom_right.sqrt(),
                    bottom_left: norm.bottom_left.sqrt(),
                })
            }
            Self::PowerFocus { exponent } => {
                let norm = weights.normalized()?;
                let shaped = CornerWeights {
                    top_left: norm.top_left.powf(exponent),
                    top_right: norm.top_right.powf(exponent),
                    bottom_right: norm.bottom_right.powf(exponent),
                    bottom_left: norm.bottom_left.powf(exponent),
                };
                shaped.normalized()
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterBlendMode {
    Linear,
    Logarithmic,
    EqualPowerGain,
    DiscreteDominant,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterBinding {
    pub parameter_id: String,
    pub blend_mode: ParameterBlendMode,
    pub min_value: f64,
    pub max_value: f64,
}

impl ParameterBinding {
    pub fn new(
        parameter_id: impl Into<String>,
        blend_mode: ParameterBlendMode,
        min_value: f64,
        max_value: f64,
    ) -> Result<Self, XyPadMorphError> {
        let id = parameter_id.into();
        if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value {
            return Err(XyPadMorphError::InvalidParameterValue {
                parameter_id: id,
                value: min_value,
            });
        }
        if matches!(blend_mode, ParameterBlendMode::Logarithmic) && min_value <= 0.0 {
            return Err(XyPadMorphError::InvalidParameterValue {
                parameter_id: id,
                value: min_value,
            });
        }
        Ok(Self {
            parameter_id: id,
            blend_mode,
            min_value,
            max_value,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CornerPreset {
    pub label: String,
    pub values: BTreeMap<String, f64>,
}

impl CornerPreset {
    pub fn new(label: impl Into<String>, values: BTreeMap<String, f64>) -> Self {
        Self {
            label: label.into(),
            values,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphEvaluationResult {
    pub effective_point: XyPoint,
    pub clamped_to_boundary: bool,
    pub geometric_weights: CornerWeights,
    pub shaped_weights: CornerWeights,
    pub parameter_values: BTreeMap<String, f64>,
    pub dominant_corner: QuadCorner,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XyPadDiagnosticReport {
    pub summary_zh: String,
    pub dominant_corner_zh: &'static str,
    pub geometric_weight_sum: f64,
    pub partition_of_unity_error: f64,
    pub linear_precision_error: f64,
    pub equal_power_energy_sum: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XyPadMorphSpec {
    pub quad: QuadGeometry,
    pub model: MorphWeightModel,
    pub curve: WeightShapingCurve,
    pub clamp_outside_to_boundary: bool,
    pub bindings: BTreeMap<String, ParameterBinding>,
    pub corners: BTreeMap<QuadCorner, CornerPreset>,
    pub snapshots: BTreeMap<String, XyPoint>,
}

impl XyPadMorphSpec {
    pub fn new(
        quad: QuadGeometry,
        model: MorphWeightModel,
        curve: WeightShapingCurve,
        clamp_outside_to_boundary: bool,
    ) -> Result<Self, XyPadMorphError> {
        QuadGeometry::from_vertices(
            quad.top_left,
            quad.top_right,
            quad.bottom_right,
            quad.bottom_left,
        )?;
        curve.validate()?;
        Ok(Self {
            quad,
            model,
            curve,
            clamp_outside_to_boundary,
            bindings: BTreeMap::new(),
            corners: BTreeMap::new(),
            snapshots: BTreeMap::new(),
        })
    }

    pub fn add_binding(&mut self, binding: ParameterBinding) {
        self.bindings.insert(binding.parameter_id.clone(), binding);
    }

    pub fn set_corner_preset(&mut self, corner: QuadCorner, preset: CornerPreset) {
        self.corners.insert(corner, preset);
    }

    pub fn register_snapshot(
        &mut self,
        name: impl Into<String>,
        point: XyPoint,
    ) -> Result<(), XyPadMorphError> {
        let valid_point = XyPoint::new_unbounded(point.x, point.y)?;
        if !self.clamp_outside_to_boundary && !self.quad.contains_point(valid_point) {
            return Err(XyPadMorphError::PointOutsideQuad {
                x: valid_point.x,
                y: valid_point.y,
            });
        }
        let stored = if self.quad.contains_point(valid_point) {
            valid_point
        } else {
            self.quad.project_to_boundary(valid_point)
        };
        self.snapshots.insert(name.into(), stored);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), XyPadMorphError> {
        QuadGeometry::from_vertices(
            self.quad.top_left,
            self.quad.top_right,
            self.quad.bottom_right,
            self.quad.bottom_left,
        )?;
        self.curve.validate()?;
        for corner in QuadCorner::all() {
            let Some(preset) = self.corners.get(&corner) else {
                return Err(XyPadMorphError::EmptyCornerPreset { corner });
            };
            for (param_id, binding) in &self.bindings {
                let Some(&val) = preset.values.get(param_id) else {
                    return Err(XyPadMorphError::MissingCornerParameter {
                        corner,
                        parameter_id: param_id.clone(),
                    });
                };
                if !val.is_finite() || val < binding.min_value || val > binding.max_value {
                    return Err(XyPadMorphError::InvalidParameterValue {
                        parameter_id: param_id.clone(),
                        value: val,
                    });
                }
                if matches!(binding.blend_mode, ParameterBlendMode::Logarithmic) && val <= 0.0 {
                    return Err(XyPadMorphError::InvalidParameterValue {
                        parameter_id: param_id.clone(),
                        value: val,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn compute_geometric_weights(
        &self,
        point: XyPoint,
    ) -> Result<(XyPoint, bool, CornerWeights), XyPadMorphError> {
        let input = XyPoint::new_unbounded(point.x, point.y)?;
        let (effective, clamped) = if self.quad.contains_point(input) {
            (input, false)
        } else if self.clamp_outside_to_boundary {
            (self.quad.project_to_boundary(input), true)
        } else {
            return Err(XyPadMorphError::PointOutsideQuad {
                x: input.x,
                y: input.y,
            });
        };

        let weights = match self.model {
            MorphWeightModel::BilinearUnit => compute_bilinear_unit(effective)?,
            MorphWeightModel::WachspressBarycentric => {
                compute_wachspress_weights(self.quad, effective)?
            }
            MorphWeightModel::MeanValueBarycentric => {
                compute_mean_value_weights(self.quad, effective)?
            }
            MorphWeightModel::DiagonalTriangulatedBarycentric { split_tl_br } => {
                compute_triangulated_weights(self.quad, effective, split_tl_br)?
            }
        };
        weights.validate()?;
        Ok((effective, clamped, weights))
    }

    pub fn evaluate(&self, point: XyPoint) -> Result<MorphEvaluationResult, XyPadMorphError> {
        self.validate()?;
        let (effective_point, clamped_to_boundary, geometric_weights) =
            self.compute_geometric_weights(point)?;
        let shaped_weights = self.curve.apply(geometric_weights)?;
        let dominant_corner = geometric_weights.dominant_corner();

        let mut parameter_values = BTreeMap::new();
        for (param_id, binding) in &self.bindings {
            let corner_vals = [
                corner_param_value(&self.corners, QuadCorner::TopLeft, param_id)?,
                corner_param_value(&self.corners, QuadCorner::TopRight, param_id)?,
                corner_param_value(&self.corners, QuadCorner::BottomRight, param_id)?,
                corner_param_value(&self.corners, QuadCorner::BottomLeft, param_id)?,
            ];
            let blended = match binding.blend_mode {
                ParameterBlendMode::Linear => {
                    let w = match self.curve {
                        WeightShapingCurve::EqualPower => geometric_weights.as_array(),
                        WeightShapingCurve::Linear | WeightShapingCurve::PowerFocus { .. } => {
                            shaped_weights.as_array()
                        }
                    };
                    w[0] * corner_vals[0]
                        + w[1] * corner_vals[1]
                        + w[2] * corner_vals[2]
                        + w[3] * corner_vals[3]
                }
                ParameterBlendMode::Logarithmic => {
                    let w = match self.curve {
                        WeightShapingCurve::EqualPower => geometric_weights.as_array(),
                        WeightShapingCurve::Linear | WeightShapingCurve::PowerFocus { .. } => {
                            shaped_weights.as_array()
                        }
                    };
                    let log_sum = w[0] * corner_vals[0].ln()
                        + w[1] * corner_vals[1].ln()
                        + w[2] * corner_vals[2].ln()
                        + w[3] * corner_vals[3].ln();
                    log_sum.exp()
                }
                ParameterBlendMode::EqualPowerGain => {
                    let eq = WeightShapingCurve::EqualPower
                        .apply(geometric_weights)?
                        .as_array();
                    eq[0] * corner_vals[0]
                        + eq[1] * corner_vals[1]
                        + eq[2] * corner_vals[2]
                        + eq[3] * corner_vals[3]
                }
                ParameterBlendMode::DiscreteDominant => {
                    corner_param_value(&self.corners, dominant_corner, param_id)?
                }
            };
            parameter_values.insert(
                param_id.clone(),
                blended.clamp(binding.min_value, binding.max_value),
            );
        }

        Ok(MorphEvaluationResult {
            effective_point,
            clamped_to_boundary,
            geometric_weights,
            shaped_weights,
            parameter_values,
            dominant_corner,
        })
    }

    pub fn evaluate_snapshot(&self, name: &str) -> Result<MorphEvaluationResult, XyPadMorphError> {
        let Some(&point) = self.snapshots.get(name) else {
            return Err(XyPadMorphError::UnknownSnapshotName {
                name: String::from(name),
            });
        };
        self.evaluate(point)
    }

    pub fn interpolate_snapshots(
        &self,
        from_name: &str,
        to_name: &str,
        t: f64,
    ) -> Result<MorphEvaluationResult, XyPadMorphError> {
        let Some(&start) = self.snapshots.get(from_name) else {
            return Err(XyPadMorphError::UnknownSnapshotName {
                name: String::from(from_name),
            });
        };
        let Some(&end) = self.snapshots.get(to_name) else {
            return Err(XyPadMorphError::UnknownSnapshotName {
                name: String::from(to_name),
            });
        };
        let interpolated = start.lerp(end, t)?;
        self.evaluate(interpolated)
    }

    pub fn diagnose_zh(&self, point: XyPoint) -> Result<XyPadDiagnosticReport, XyPadMorphError> {
        let result = self.evaluate(point)?;
        let geometric_weight_sum = result.geometric_weights.sum();
        let partition_of_unity_error = (geometric_weight_sum - 1.0).abs();
        let reconstructed = result.geometric_weights.reconstruct_point(self.quad);
        let linear_precision_error = reconstructed.distance_to(result.effective_point);
        let eq_weights = WeightShapingCurve::EqualPower
            .apply(result.geometric_weights)?
            .as_array();
        let equal_power_energy_sum = eq_weights.iter().map(|g| g * g).sum();
        let dominant_corner_zh = result.dominant_corner.label_zh();
        let clamp_note = if result.clamped_to_boundary {
            "（已钳位至控制面边界）"
        } else {
            "（位于控制面内部）"
        };
        let summary_zh = format!(
            "当前触控坐标 ({:.4}, {:.4}){clamp_note}，主导角点：{}，几何权重和：{:.6}，线性复现误差：{:.3e}，等功率能量和：{:.6}",
            result.effective_point.x,
            result.effective_point.y,
            dominant_corner_zh,
            geometric_weight_sum,
            linear_precision_error,
            equal_power_energy_sum
        );
        Ok(XyPadDiagnosticReport {
            summary_zh,
            dominant_corner_zh,
            geometric_weight_sum,
            partition_of_unity_error,
            linear_precision_error,
            equal_power_energy_sum,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XyGestureSmoother {
    current: XyPoint,
    alpha: f64,
}

impl XyGestureSmoother {
    pub fn new(initial: XyPoint, alpha: f64) -> Result<Self, XyPadMorphError> {
        let valid_initial = XyPoint::new_unbounded(initial.x, initial.y)?;
        if !alpha.is_finite() || alpha <= 0.0 || alpha > 1.0 {
            return Err(XyPadMorphError::InvalidSmoothingRate { factor: alpha });
        }
        Ok(Self {
            current: valid_initial,
            alpha,
        })
    }

    pub fn current(&self) -> XyPoint {
        self.current
    }

    pub fn reset(&mut self, point: XyPoint) -> Result<(), XyPadMorphError> {
        self.current = XyPoint::new_unbounded(point.x, point.y)?;
        Ok(())
    }

    pub fn step(&mut self, target: XyPoint) -> Result<XyPoint, XyPadMorphError> {
        let valid_target = XyPoint::new_unbounded(target.x, target.y)?;
        self.current = XyPoint {
            x: self.current.x + (valid_target.x - self.current.x) * self.alpha,
            y: self.current.y + (valid_target.y - self.current.y) * self.alpha,
        };
        Ok(self.current)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XyTrajectoryKeyframe {
    pub beat_position: f64,
    pub point: XyPoint,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XyMorphTrajectory {
    keyframes: Vec<XyTrajectoryKeyframe>,
}

impl XyMorphTrajectory {
    pub fn new(keyframes: Vec<XyTrajectoryKeyframe>) -> Result<Self, XyPadMorphError> {
        if keyframes.is_empty() {
            return Err(XyPadMorphError::EmptyTrajectory);
        }
        let mut prev_beat = f64::NEG_INFINITY;
        for frame in &keyframes {
            if !frame.beat_position.is_finite() {
                return Err(XyPadMorphError::NonFiniteCoordinate {
                    axis: "轨迹拍位",
                    value: frame.beat_position,
                });
            }
            XyPoint::new_unbounded(frame.point.x, frame.point.y)?;
            if frame.beat_position < prev_beat {
                return Err(XyPadMorphError::InvalidTrajectoryOrder {
                    previous_beat: prev_beat,
                    current_beat: frame.beat_position,
                });
            }
            prev_beat = frame.beat_position;
        }
        Ok(Self { keyframes })
    }

    pub fn keyframes(&self) -> &[XyTrajectoryKeyframe] {
        &self.keyframes
    }

    pub fn sample_point_at_beat(&self, beat: f64) -> Result<XyPoint, XyPadMorphError> {
        if !beat.is_finite() {
            return Err(XyPadMorphError::NonFiniteCoordinate {
                axis: "采样拍位",
                value: beat,
            });
        }
        let first = self.keyframes[0];
        if beat <= first.beat_position {
            return Ok(first.point);
        }
        let last = self.keyframes[self.keyframes.len() - 1];
        if beat >= last.beat_position {
            return Ok(last.point);
        }
        for pair in self.keyframes.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if beat >= left.beat_position && beat <= right.beat_position {
                let span = right.beat_position - left.beat_position;
                if span <= EPSILON {
                    return Ok(right.point);
                }
                let ratio = (beat - left.beat_position) / span;
                return left.point.lerp(right.point, ratio);
            }
        }
        Ok(last.point)
    }

    pub fn evaluate_at_beat(
        &self,
        spec: &XyPadMorphSpec,
        beat: f64,
    ) -> Result<MorphEvaluationResult, XyPadMorphError> {
        let point = self.sample_point_at_beat(beat)?;
        spec.evaluate(point)
    }
}

fn corner_param_value(
    corners: &BTreeMap<QuadCorner, CornerPreset>,
    corner: QuadCorner,
    parameter_id: &str,
) -> Result<f64, XyPadMorphError> {
    let Some(preset) = corners.get(&corner) else {
        return Err(XyPadMorphError::EmptyCornerPreset { corner });
    };
    let Some(&val) = preset.values.get(parameter_id) else {
        return Err(XyPadMorphError::MissingCornerParameter {
            corner,
            parameter_id: String::from(parameter_id),
        });
    };
    Ok(val)
}

fn cross_2d(origin: XyPoint, a: XyPoint, b: XyPoint) -> f64 {
    (a.x - origin.x) * (b.y - origin.y) - (a.y - origin.y) * (b.x - origin.x)
}

fn triangle_area_abs(a: XyPoint, b: XyPoint, c: XyPoint) -> f64 {
    0.5 * cross_2d(a, b, c).abs()
}

fn project_onto_segment(point: XyPoint, a: XyPoint, b: XyPoint) -> XyPoint {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len_sq = abx * abx + aby * aby;
    if len_sq <= EPSILON {
        return a;
    }
    let apx = point.x - a.x;
    let apy = point.y - a.y;
    let t = ((apx * abx + apy * aby) / len_sq).clamp(0.0, 1.0);
    XyPoint {
        x: a.x + abx * t,
        y: a.y + aby * t,
    }
}

fn boundary_weights_if_on_edge(quad: QuadGeometry, point: XyPoint) -> Option<CornerWeights> {
    let v = quad.vertices();
    for (idx, vertex) in v.iter().enumerate() {
        if point.distance_to(*vertex) <= BOUNDARY_TOLERANCE {
            let mut weights = [0.0; 4];
            weights[idx] = 1.0;
            return Some(CornerWeights::from_array(weights));
        }
    }
    for idx in 0..4 {
        let next = (idx + 1) % 4;
        let a = v[idx];
        let b = v[next];
        let projected = project_onto_segment(point, a, b);
        if point.distance_to(projected) <= BOUNDARY_TOLERANCE {
            let edge_len = a.distance_to(b);
            if edge_len > EPSILON {
                let t = (a.distance_to(projected) / edge_len).clamp(0.0, 1.0);
                let mut weights = [0.0; 4];
                weights[idx] = 1.0 - t;
                weights[next] = t;
                return Some(CornerWeights::from_array(weights));
            }
        }
    }
    None
}

fn compute_bilinear_unit(point: XyPoint) -> Result<CornerWeights, XyPadMorphError> {
    let p = XyPoint::new_unit(point.x, point.y)?;
    let w_tl = (1.0 - p.x) * p.y;
    let w_tr = p.x * p.y;
    let w_br = p.x * (1.0 - p.y);
    let w_bl = (1.0 - p.x) * (1.0 - p.y);
    CornerWeights {
        top_left: w_tl,
        top_right: w_tr,
        bottom_right: w_br,
        bottom_left: w_bl,
    }
    .normalized()
}

fn compute_wachspress_weights(
    quad: QuadGeometry,
    point: XyPoint,
) -> Result<CornerWeights, XyPadMorphError> {
    if let Some(edge_weights) = boundary_weights_if_on_edge(quad, point) {
        return Ok(edge_weights);
    }
    let v = quad.vertices();
    let mut raw = [0.0; 4];
    for idx in 0..4 {
        let prev = v[(idx + 3) % 4];
        let curr = v[idx];
        let next = v[(idx + 1) % 4];
        let corner_area = triangle_area_abs(prev, curr, next);
        let prev_area = triangle_area_abs(point, prev, curr);
        let next_area = triangle_area_abs(point, curr, next);
        if prev_area <= EPSILON || next_area <= EPSILON {
            return Err(XyPadMorphError::InvalidWeightSum { sum: 0.0 });
        }
        raw[idx] = corner_area / (prev_area * next_area);
    }
    CornerWeights::from_array(raw).normalized()
}

fn compute_mean_value_weights(
    quad: QuadGeometry,
    point: XyPoint,
) -> Result<CornerWeights, XyPadMorphError> {
    if let Some(edge_weights) = boundary_weights_if_on_edge(quad, point) {
        return Ok(edge_weights);
    }
    let v = quad.vertices();
    let mut distances = [0.0; 4];
    let mut dirs = [(0.0, 0.0); 4];
    for idx in 0..4 {
        let dx = v[idx].x - point.x;
        let dy = v[idx].y - point.y;
        let dist = dx.hypot(dy);
        if dist <= EPSILON {
            let mut weights = [0.0; 4];
            weights[idx] = 1.0;
            return Ok(CornerWeights::from_array(weights));
        }
        distances[idx] = dist;
        dirs[idx] = (dx / dist, dy / dist);
    }

    let mut half_tans = [0.0; 4];
    for idx in 0..4 {
        let next = (idx + 1) % 4;
        let (ax, ay) = dirs[idx];
        let (bx, by) = dirs[next];
        let dot = (ax * bx + ay * by).clamp(-1.0, 1.0);
        let cross = (ax * by - ay * bx).abs();
        let denom = 1.0 + dot;
        if denom <= EPSILON {
            return Err(XyPadMorphError::InvalidWeightSum { sum: 0.0 });
        }
        half_tans[idx] = cross / denom;
    }

    let mut raw = [0.0; 4];
    for idx in 0..4 {
        let prev = (idx + 3) % 4;
        raw[idx] = (half_tans[prev] + half_tans[idx]) / distances[idx];
    }
    CornerWeights::from_array(raw).normalized()
}

fn triangle_barycentric(p: XyPoint, a: XyPoint, b: XyPoint, c: XyPoint) -> Option<[f64; 3]> {
    let denom = cross_2d(a, b, c);
    if denom.abs() <= EPSILON {
        return None;
    }
    let u = cross_2d(p, b, c) / denom;
    let v = cross_2d(p, c, a) / denom;
    let w = 1.0 - u - v;
    if u >= -BOUNDARY_TOLERANCE && v >= -BOUNDARY_TOLERANCE && w >= -BOUNDARY_TOLERANCE {
        Some([u.max(0.0), v.max(0.0), w.max(0.0)])
    } else {
        None
    }
}

fn compute_triangulated_weights(
    quad: QuadGeometry,
    point: XyPoint,
    split_tl_br: bool,
) -> Result<CornerWeights, XyPadMorphError> {
    if let Some(edge_weights) = boundary_weights_if_on_edge(quad, point) {
        return Ok(edge_weights);
    }
    let v = quad.vertices();
    let (tri_a, tri_b) = if split_tl_br {
        ([0usize, 1usize, 2usize], [0usize, 2usize, 3usize])
    } else {
        ([0usize, 1usize, 3usize], [1usize, 2usize, 3usize])
    };

    for tri in [tri_a, tri_b] {
        if let Some(bary) = triangle_barycentric(point, v[tri[0]], v[tri[1]], v[tri[2]]) {
            let mut weights = [0.0; 4];
            weights[tri[0]] = bary[0];
            weights[tri[1]] = bary[1];
            weights[tri[2]] = bary[2];
            return CornerWeights::from_array(weights).normalized();
        }
    }
    Err(XyPadMorphError::PointOutsideQuad {
        x: point.x,
        y: point.y,
    })
}

#[cfg(test)]
mod tests;
