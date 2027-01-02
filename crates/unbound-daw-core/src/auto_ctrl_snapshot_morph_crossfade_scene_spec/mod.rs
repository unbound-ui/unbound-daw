use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const WEIGHT_EPS: f64 = 1e-9;
const GEOM_EPS: f64 = 1e-9;
const NEG_INF_DB: f64 = -144.0;
const BEZIER_ITER: usize = 16;

fn opt_or<T>(opt: Option<T>, fallback: T) -> T {
    match opt {
        Some(v) => v,
        None => fallback,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub enum SnapshotMorphError {
    EmptyName(&'static str),
    InvalidNumeric(&'static str, f64),
    OutOfRange(&'static str, f64, f64, f64),
    DuplicateParameter(ParameterId),
    UnknownParameter(ParameterId),
    DuplicateScene(SceneId),
    UnknownScene(SceneId),
    SceneLocked(SceneId),
    TypeMismatch(ParameterId, &'static str),
    ValueOutOfDomain(ParameterId, &'static str),
    MissingSceneParameter(SceneId, ParameterId),
    EmptySceneSet,
    InsufficientScenes(&'static str, usize, usize),
    DegenerateSimplex(&'static str),
    InvalidConfig(&'static str),
    InvalidTransitionState(&'static str),
}

fn check_finite(field: &'static str, v: f64) -> Result<(), SnapshotMorphError> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(SnapshotMorphError::InvalidNumeric(field, v))
    }
}

fn check_range(field: &'static str, v: f64, lo: f64, hi: f64) -> Result<(), SnapshotMorphError> {
    check_finite(field, v)?;
    if v >= lo && v <= hi {
        Ok(())
    } else {
        Err(SnapshotMorphError::OutOfRange(field, v, lo, hi))
    }
}

fn check_unit(field: &'static str, v: f64) -> Result<(), SnapshotMorphError> {
    check_range(field, v, 0.0, 1.0)
}

impl fmt::Display for SnapshotMorphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName(e) => write!(f, "{}名称不能为空", e),
            Self::InvalidNumeric(k, v) => write!(f, "字段「{}」数值无效（非有限实数）：{}", k, v),
            Self::OutOfRange(k, v, lo, hi) => {
                write!(f, "字段「{}」超出范围 [{}, {}]：{}", k, lo, hi, v)
            }
            Self::DuplicateParameter(id) => {
                write!(f, "自动化参数编号 {} 已存在，禁止重复注册", id.0)
            }
            Self::UnknownParameter(id) => write!(f, "未找到编号为 {} 的自动化参数", id.0),
            Self::DuplicateScene(id) => write!(f, "场景快照编号 {} 已存在，禁止重复注册", id.0),
            Self::UnknownScene(id) => write!(f, "未找到编号为 {} 的场景快照", id.0),
            Self::SceneLocked(id) => write!(f, "场景快照 {} 已锁定，不允许修改参数值", id.0),
            Self::TypeMismatch(id, exp) => write!(f, "参数 {} 数值类型不匹配，期望：{}", id.0, exp),
            Self::ValueOutOfDomain(id, d) => write!(f, "参数 {} 取值超出定义域：{}", id.0, d),
            Self::MissingSceneParameter(s, p) => write!(f, "场景快照 {} 缺少必填参数 {}", s.0, p.0),
            Self::EmptySceneSet => write!(f, "场景快照集合为空，无法计算多点插值权重"),
            Self::InsufficientScenes(m, req, act) => write!(
                f,
                "空间模式「{}」至少需要 {} 个场景，当前仅有 {} 个",
                m, req, act
            ),
            Self::DegenerateSimplex(d) => write!(f, "二维单纯形或网格退化：{}", d),
            Self::InvalidConfig(r) => write!(f, "过渡规范配置非法：{}", r),
            Self::InvalidTransitionState(r) => write!(f, "过渡状态机操作非法：{}", r),
        }
    }
}

impl Error for SnapshotMorphError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    pub fn validate(&self) -> Result<(), SnapshotMorphError> {
        check_unit("坐标X", self.x)?;
        check_unit("坐标Y", self.y)
    }

    pub fn dist_sq(&self, o: &Self) -> f64 {
        let (dx, dy) = (self.x - o.x, self.y - o.y);
        dx * dx + dy * dy
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterKind {
    ContinuousLinear(f64, f64),
    ContinuousLogarithmic(f64, f64),
    ContinuousDecibel {
        min_db: f64,
        max_db: f64,
        allow_neg_inf: bool,
    },
    DiscreteEnum(usize),
    SteppedInteger {
        min: i64,
        max: i64,
        step: i64,
    },
    BooleanToggle,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterValue {
    Continuous(f64),
    Discrete(usize),
    Stepped(i64),
    Toggle(bool),
}

impl ParameterValue {
    pub fn approx_eq(&self, other: &Self, tol: f64) -> bool {
        match (self, other) {
            (Self::Continuous(a), Self::Continuous(b)) => {
                (a.is_infinite() && b.is_infinite() && a.is_sign_negative() == b.is_sign_negative())
                    || (a - b).abs() <= tol
            }
            (Self::Discrete(a), Self::Discrete(b)) => a == b,
            (Self::Stepped(a), Self::Stepped(b)) => a == b,
            (Self::Toggle(a), Self::Toggle(b)) => a == b,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DiscreteSwitchMode {
    ImmediateAtStart,
    MidpointThreshold,
    CustomThreshold(f64),
    AtEndCommit,
    HysteresisThreshold {
        rise: f64,
        fall: f64,
    },
    DominantWeightWinner {
        min_dominance: f64,
        tie_break: DiscreteTieBreakPolicy,
    },
    HoldUntilSettled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscreteTieBreakPolicy {
    PreferCurrent,
    PreferSource,
    PreferTarget,
    LowestSceneId,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiscreteSwitchRule {
    pub mode: DiscreteSwitchMode,
    pub min_dwell_ms: f64,
}

impl DiscreteSwitchRule {
    pub fn midpoint_default() -> Self {
        Self {
            mode: DiscreteSwitchMode::MidpointThreshold,
            min_dwell_ms: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), SnapshotMorphError> {
        check_range("离散最小驻留时间", self.min_dwell_ms, 0.0, f64::MAX)?;
        match self.mode {
            DiscreteSwitchMode::CustomThreshold(t) => check_unit("自定义跳变阈值", t),
            DiscreteSwitchMode::HysteresisThreshold { rise, fall } => {
                check_unit("迟滞上升阈值", rise)?;
                check_unit("迟滞下降阈值", fall)?;
                if fall > rise {
                    return Err(SnapshotMorphError::InvalidConfig(
                        "迟滞下降阈值不得高于上升阈值",
                    ));
                }
                Ok(())
            }
            DiscreteSwitchMode::DominantWeightWinner { min_dominance, .. } => {
                check_unit("主权重门槛", min_dominance)
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransitionCurveKind {
    Linear,
    EqualPowerSinCos,
    EaseInOutCubic,
    SCurveSmoothstep,
    Exponential(f64),
    Logarithmic(f64),
    CubicBezier(f64, f64, f64, f64),
    SteppedHold(u16),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionCurveConfig {
    pub kind: TransitionCurveKind,
    pub clamp_output: bool,
}

impl TransitionCurveConfig {
    pub fn linear() -> Self {
        Self {
            kind: TransitionCurveKind::Linear,
            clamp_output: true,
        }
    }
    pub fn smooth_s_curve() -> Self {
        Self {
            kind: TransitionCurveKind::SCurveSmoothstep,
            clamp_output: true,
        }
    }
    pub fn equal_power() -> Self {
        Self {
            kind: TransitionCurveKind::EqualPowerSinCos,
            clamp_output: true,
        }
    }

    pub fn validate(&self) -> Result<(), SnapshotMorphError> {
        match self.kind {
            TransitionCurveKind::Exponential(k) => check_range("指数陡度", k, 1e-6, 20.0),
            TransitionCurveKind::Logarithmic(c) => check_range("对数曲率", c, 1e-6, 200.0),
            TransitionCurveKind::CubicBezier(x1, y1, x2, y2) => {
                check_unit("贝塞尔x1", x1)?;
                check_unit("贝塞尔x2", x2)?;
                check_finite("贝塞尔y1", y1)?;
                check_finite("贝塞尔y2", y2)
            }
            TransitionCurveKind::SteppedHold(0) => {
                Err(SnapshotMorphError::InvalidConfig("阶梯保持步数必须大于 0"))
            }
            _ => Ok(()),
        }
    }

    pub fn evaluate(&self, progress: f64) -> Result<f64, SnapshotMorphError> {
        self.validate()?;
        check_unit("曲线输入进度", progress)?;
        if progress <= 0.0 {
            return Ok(0.0);
        }
        if progress >= 1.0 {
            return Ok(1.0);
        }
        let w = progress;
        let raw = match self.kind {
            TransitionCurveKind::Linear => w,
            TransitionCurveKind::EqualPowerSinCos => (w * FRAC_PI_2).sin().powi(2),
            TransitionCurveKind::EaseInOutCubic => {
                if w < 0.5 {
                    4.0 * w * w * w
                } else {
                    1.0 - (-2.0 * w + 2.0).powi(3) / 2.0
                }
            }
            TransitionCurveKind::SCurveSmoothstep => w * w * (3.0 - 2.0 * w),
            TransitionCurveKind::Exponential(k) => ((k * w).exp() - 1.0) / (k.exp() - 1.0),
            TransitionCurveKind::Logarithmic(c) => (1.0 + c * w).ln() / (1.0 + c).ln(),
            TransitionCurveKind::CubicBezier(x1, y1, x2, y2) => eval_bezier(w, x1, y1, x2, y2),
            TransitionCurveKind::SteppedHold(s) => {
                ((w * f64::from(s)).floor() / f64::from(s)).clamp(0.0, 1.0)
            }
        };
        Ok(if self.clamp_output {
            raw.clamp(0.0, 1.0)
        } else {
            raw
        })
    }

    pub fn sample_lut(&self, steps: usize) -> Result<Vec<f64>, SnapshotMorphError> {
        self.validate()?;
        if steps < 2 {
            return Err(SnapshotMorphError::InvalidConfig(
                "查找表采样点数不得少于 2",
            ));
        }
        let d = (steps - 1) as f64;
        (0..steps).map(|i| self.evaluate(i as f64 / d)).collect()
    }
}

pub fn equal_power_crossfade_gains(progress: f64) -> Result<(f64, f64), SnapshotMorphError> {
    check_unit("等功率交叉淡变进度", progress)?;
    let a = progress * FRAC_PI_2;
    Ok((a.cos(), a.sin()))
}

fn bezier_at(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn eval_bezier(tx: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let (mut lo, mut hi, mut u) = (0.0_f64, 1.0_f64, tx);
    for _ in 0..BEZIER_ITER {
        let diff = bezier_at(u, x1, x2) - tx;
        if diff.abs() <= GEOM_EPS {
            return bezier_at(u, y1, y2);
        }
        if diff < 0.0 {
            lo = u;
        } else {
            hi = u;
        }
        let inv = 1.0 - u;
        let dx = 3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2);
        let next = if dx.abs() > 1e-6 {
            u - diff / dx
        } else {
            0.5 * (lo + hi)
        };
        u = if next > lo && next < hi {
            next
        } else {
            0.5 * (lo + hi)
        };
    }
    bezier_at(u, y1, y2)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterDescriptor {
    pub id: ParameterId,
    pub name: String,
    pub kind: ParameterKind,
    pub default_value: ParameterValue,
    pub discrete_rule: DiscreteSwitchRule,
    pub curve_override: Option<TransitionCurveConfig>,
}

impl ParameterDescriptor {
    pub fn validate(&self) -> Result<(), SnapshotMorphError> {
        if self.name.trim().is_empty() {
            return Err(SnapshotMorphError::EmptyName("自动化参数"));
        }
        match self.kind {
            ParameterKind::ContinuousLinear(lo, hi)
            | ParameterKind::ContinuousDecibel {
                min_db: lo,
                max_db: hi,
                ..
            } => {
                check_finite("参数下界", lo)?;
                check_finite("参数上界", hi)?;
                if lo >= hi {
                    return Err(SnapshotMorphError::ValueOutOfDomain(
                        self.id,
                        "下界必须小于上界",
                    ));
                }
            }
            ParameterKind::ContinuousLogarithmic(lo, hi) => {
                check_finite("对数下界", lo)?;
                check_finite("对数上界", hi)?;
                if lo <= 0.0 || lo >= hi {
                    return Err(SnapshotMorphError::ValueOutOfDomain(
                        self.id,
                        "对数下界须大于0且小于上界",
                    ));
                }
            }
            ParameterKind::DiscreteEnum(0) => {
                return Err(SnapshotMorphError::ValueOutOfDomain(
                    self.id,
                    "枚举候选数须大于0",
                ));
            }
            ParameterKind::SteppedInteger { min, max, step }
                if step <= 0 || min > max || (max - min) % step != 0 =>
            {
                return Err(SnapshotMorphError::ValueOutOfDomain(
                    self.id,
                    "步进整数网格非法",
                ));
            }
            _ => {}
        }
        self.discrete_rule.validate()?;
        if let Some(c) = self.curve_override {
            c.validate()?;
        }
        self.validate_value(&self.default_value)
    }

    pub fn is_discrete_like(&self) -> bool {
        matches!(
            self.kind,
            ParameterKind::DiscreteEnum(_)
                | ParameterKind::SteppedInteger { .. }
                | ParameterKind::BooleanToggle
        )
    }

    pub fn validate_value(&self, val: &ParameterValue) -> Result<(), SnapshotMorphError> {
        match (&self.kind, val) {
            (
                ParameterKind::ContinuousLinear(lo, hi)
                | ParameterKind::ContinuousLogarithmic(lo, hi),
                ParameterValue::Continuous(v),
            ) => check_range("连续参数值", *v, *lo, *hi),
            (
                ParameterKind::ContinuousDecibel {
                    min_db,
                    max_db,
                    allow_neg_inf,
                },
                ParameterValue::Continuous(v),
            ) => {
                if v.is_infinite() && v.is_sign_negative() && *allow_neg_inf {
                    Ok(())
                } else {
                    check_range("分贝参数值", *v, *min_db, *max_db)
                }
            }
            (ParameterKind::DiscreteEnum(n), ParameterValue::Discrete(i)) => {
                if *i < *n {
                    Ok(())
                } else {
                    Err(SnapshotMorphError::ValueOutOfDomain(
                        self.id,
                        "枚举索引越界",
                    ))
                }
            }
            (ParameterKind::SteppedInteger { min, max, step }, ParameterValue::Stepped(v)) => {
                if *v >= *min && *v <= *max && (*v - *min) % *step == 0 {
                    Ok(())
                } else {
                    Err(SnapshotMorphError::ValueOutOfDomain(
                        self.id,
                        "步进整数不在合法网格内",
                    ))
                }
            }
            (ParameterKind::BooleanToggle, ParameterValue::Toggle(_)) => Ok(()),
            (ParameterKind::DiscreteEnum(_), _) => {
                Err(SnapshotMorphError::TypeMismatch(self.id, "离散枚举索引"))
            }
            (ParameterKind::SteppedInteger { .. }, _) => {
                Err(SnapshotMorphError::TypeMismatch(self.id, "步进整数值"))
            }
            (ParameterKind::BooleanToggle, _) => {
                Err(SnapshotMorphError::TypeMismatch(self.id, "布尔开关值"))
            }
            _ => Err(SnapshotMorphError::TypeMismatch(self.id, "连续浮点数值")),
        }
    }

    pub fn to_normalized(&self, val: &ParameterValue) -> Result<f64, SnapshotMorphError> {
        self.validate_value(val)?;
        let n = match (&self.kind, val) {
            (ParameterKind::ContinuousLinear(lo, hi), ParameterValue::Continuous(v)) => {
                (*v - *lo) / (*hi - *lo)
            }
            (ParameterKind::ContinuousLogarithmic(lo, hi), ParameterValue::Continuous(v)) => {
                (v.ln() - lo.ln()) / (hi.ln() - lo.ln())
            }
            (
                ParameterKind::ContinuousDecibel {
                    min_db,
                    max_db,
                    allow_neg_inf,
                },
                ParameterValue::Continuous(v),
            ) => {
                if v.is_infinite() && v.is_sign_negative() && *allow_neg_inf {
                    0.0
                } else {
                    let fl = if *allow_neg_inf {
                        min_db.min(NEG_INF_DB)
                    } else {
                        *min_db
                    };
                    (*v - fl) / (*max_db - fl)
                }
            }
            (ParameterKind::DiscreteEnum(c), ParameterValue::Discrete(i)) => {
                if *c <= 1 {
                    0.0
                } else {
                    *i as f64 / (*c - 1) as f64
                }
            }
            (ParameterKind::SteppedInteger { min, max, .. }, ParameterValue::Stepped(v)) => {
                if *max == *min {
                    0.0
                } else {
                    (*v - *min) as f64 / (*max - *min) as f64
                }
            }
            (ParameterKind::BooleanToggle, ParameterValue::Toggle(b)) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        Ok(n.clamp(0.0, 1.0))
    }

    pub fn from_normalized(&self, norm: f64) -> ParameterValue {
        let t = norm.clamp(0.0, 1.0);
        match self.kind {
            ParameterKind::ContinuousLinear(lo, hi) => {
                ParameterValue::Continuous(lo + (hi - lo) * t)
            }
            ParameterKind::ContinuousLogarithmic(lo, hi) => {
                ParameterValue::Continuous((lo.ln() + (hi.ln() - lo.ln()) * t).exp().clamp(lo, hi))
            }
            ParameterKind::ContinuousDecibel {
                min_db,
                max_db,
                allow_neg_inf,
            } => {
                if allow_neg_inf && t <= GEOM_EPS {
                    return ParameterValue::Continuous(f64::NEG_INFINITY);
                }
                let fl = if allow_neg_inf {
                    min_db.min(NEG_INF_DB)
                } else {
                    min_db
                };
                let raw = fl + (max_db - fl) * t;
                if allow_neg_inf && raw < min_db {
                    ParameterValue::Continuous(f64::NEG_INFINITY)
                } else {
                    ParameterValue::Continuous(raw.clamp(min_db, max_db))
                }
            }
            ParameterKind::DiscreteEnum(c) => ParameterValue::Discrete(
                if c <= 1 {
                    0
                } else {
                    (t * (c - 1) as f64).round() as usize
                }
                .min(c.saturating_sub(1)),
            ),
            ParameterKind::SteppedInteger { min, max, step } => {
                let cnt = (max - min) / step;
                ParameterValue::Stepped(
                    (min + ((t * cnt as f64).round() as i64).clamp(0, cnt) * step).clamp(min, max),
                )
            }
            ParameterKind::BooleanToggle => ParameterValue::Toggle(t >= 0.5),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneSnapshot {
    pub id: SceneId,
    pub name: String,
    pub position_1d: f64,
    pub position_2d: Point2D,
    pub values: BTreeMap<ParameterId, ParameterValue>,
    pub locked: bool,
}

impl SceneSnapshot {
    pub fn validate(&self) -> Result<(), SnapshotMorphError> {
        if self.name.trim().is_empty() {
            return Err(SnapshotMorphError::EmptyName("场景快照"));
        }
        check_unit("一维锚点位置", self.position_1d)?;
        self.position_2d.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MorphSpaceMode {
    Linear1D {
        wrap_loop: bool,
    },
    BilinearQuad2D(SceneId, SceneId, SceneId, SceneId),
    SimplexBarycentric2D {
        a: SceneId,
        b: SceneId,
        c: SceneId,
        clamp_to_triangle: bool,
    },
    InverseDistanceWeighting2D {
        power: f64,
        epsilon: f64,
    },
    GaussianRbf2D {
        sigma: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MorphCoordinate {
    Line1D(f64),
    Plane2D(Point2D),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneWeightVector {
    pub weights: BTreeMap<SceneId, f64>,
    pub dominant_scene: SceneId,
    pub dominant_weight: f64,
}

impl SceneWeightVector {
    pub fn from_raw(raw: BTreeMap<SceneId, f64>) -> Result<Self, SnapshotMorphError> {
        if raw.is_empty() {
            return Err(SnapshotMorphError::InvalidConfig("权重映射表不能为空"));
        }
        let mut sum = 0.0;
        for &w in raw.values() {
            if !w.is_finite() || w < -WEIGHT_EPS {
                return Err(SnapshotMorphError::InvalidConfig(
                    "存在非法负权重或非有限数",
                ));
            }
            sum += w.max(0.0);
        }
        if sum <= WEIGHT_EPS {
            return Err(SnapshotMorphError::InvalidConfig("有效权重总和必须大于 0"));
        }
        let (mut norm, mut dom_s, mut dom_w) = (BTreeMap::new(), SceneId(0), -1.0);
        for (sid, w) in raw {
            let nw = w.max(0.0) / sum;
            if nw > WEIGHT_EPS {
                norm.insert(sid, nw);
            }
            if nw > dom_w || ((nw - dom_w).abs() <= WEIGHT_EPS && sid < dom_s) {
                dom_s = sid;
                dom_w = nw;
            }
        }
        if norm.is_empty() {
            norm.insert(dom_s, 1.0);
            dom_w = 1.0;
        }
        Ok(Self {
            weights: norm,
            dominant_scene: dom_s,
            dominant_weight: dom_w,
        })
    }

    pub fn single(sid: SceneId) -> Result<Self, SnapshotMorphError> {
        Self::from_raw(BTreeMap::from([(sid, 1.0)]))
    }
    pub fn weight_of(&self, sid: SceneId) -> f64 {
        opt_or(self.weights.get(&sid).copied(), 0.0)
    }
    pub fn sum(&self) -> f64 {
        self.weights.values().copied().sum()
    }

    pub fn blend_with(&self, target: &Self, alpha: f64) -> Result<Self, SnapshotMorphError> {
        check_unit("权重混合系数", alpha)?;
        let ids: BTreeSet<SceneId> = self
            .weights
            .keys()
            .chain(target.weights.keys())
            .copied()
            .collect();
        let mut raw = BTreeMap::new();
        for id in ids {
            let w = self.weight_of(id) * (1.0 - alpha) + target.weight_of(id) * alpha;
            if w > WEIGHT_EPS {
                raw.insert(id, w);
            }
        }
        Self::from_raw(raw)
    }

    pub fn l1_distance(&self, other: &Self) -> f64 {
        let ids: BTreeSet<SceneId> = self
            .weights
            .keys()
            .chain(other.weights.keys())
            .copied()
            .collect();
        0.5 * ids
            .into_iter()
            .map(|id| (self.weight_of(id) - other.weight_of(id)).abs())
            .sum::<f64>()
    }

    pub fn is_pure_scene(&self, tol: f64) -> Option<SceneId> {
        if (self.dominant_weight - 1.0).abs() <= tol {
            Some(self.dominant_scene)
        } else {
            None
        }
    }
}

pub struct MorphWeightSolver;

impl MorphWeightSolver {
    pub fn solve_1d(
        scenes: &BTreeMap<SceneId, SceneSnapshot>,
        pos: f64,
        wrap: bool,
    ) -> Result<SceneWeightVector, SnapshotMorphError> {
        check_unit("一维插值坐标", pos)?;
        if scenes.is_empty() {
            return Err(SnapshotMorphError::EmptySceneSet);
        }
        let mut ord: Vec<(f64, SceneId)> = scenes.values().map(|s| (s.position_1d, s.id)).collect();
        ord.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        if ord.len() == 1 {
            return SceneWeightVector::single(ord[0].1);
        }
        for &(p, sid) in &ord {
            if (p - pos).abs() <= GEOM_EPS {
                return SceneWeightVector::single(sid);
            }
        }
        let (first, last) = (ord[0], ord[ord.len() - 1]);
        if pos < first.0 || pos > last.0 {
            if !wrap {
                return SceneWeightVector::single(if pos < first.0 { first.1 } else { last.1 });
            }
            let span = (1.0 - last.0) + first.0;
            if span <= GEOM_EPS {
                return SceneWeightVector::single(first.1);
            }
            let a = if pos < first.0 {
                ((1.0 - last.0) + pos) / span
            } else {
                (pos - last.0) / span
            };
            return SceneWeightVector::from_raw(BTreeMap::from([(last.1, 1.0 - a), (first.1, a)]));
        }
        for pair in ord.windows(2) {
            let ((p0, id0), (p1, id1)) = (pair[0], pair[1]);
            if pos >= p0 && pos <= p1 {
                if p1 - p0 <= GEOM_EPS {
                    return SceneWeightVector::single(id0);
                }
                let a = (pos - p0) / (p1 - p0);
                return SceneWeightVector::from_raw(BTreeMap::from([(id0, 1.0 - a), (id1, a)]));
            }
        }
        SceneWeightVector::single(last.1)
    }

    pub fn solve_bilinear_quad_2d(
        scenes: &BTreeMap<SceneId, SceneSnapshot>,
        pt: Point2D,
        bl: SceneId,
        br: SceneId,
        tl: SceneId,
        tr: SceneId,
    ) -> Result<SceneWeightVector, SnapshotMorphError> {
        pt.validate()?;
        for sid in [bl, br, tl, tr] {
            if !scenes.contains_key(&sid) {
                return Err(SnapshotMorphError::UnknownScene(sid));
            }
        }
        let mut raw = BTreeMap::new();
        for (sid, w) in [
            (bl, (1.0 - pt.x) * (1.0 - pt.y)),
            (br, pt.x * (1.0 - pt.y)),
            (tl, (1.0 - pt.x) * pt.y),
            (tr, pt.x * pt.y),
        ] {
            *raw.entry(sid).or_insert(0.0) += w;
        }
        SceneWeightVector::from_raw(raw)
    }

    pub fn solve_barycentric_triangle_2d(
        scenes: &BTreeMap<SceneId, SceneSnapshot>,
        pt: Point2D,
        va: SceneId,
        vb: SceneId,
        vc: SceneId,
        clamp: bool,
    ) -> Result<SceneWeightVector, SnapshotMorphError> {
        pt.validate()?;
        let a = scenes
            .get(&va)
            .ok_or(SnapshotMorphError::UnknownScene(va))?
            .position_2d;
        let b = scenes
            .get(&vb)
            .ok_or(SnapshotMorphError::UnknownScene(vb))?
            .position_2d;
        let c = scenes
            .get(&vc)
            .ok_or(SnapshotMorphError::UnknownScene(vc))?
            .position_2d;
        let det = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
        if det.abs() <= GEOM_EPS {
            return Err(SnapshotMorphError::DegenerateSimplex(
                "三个场景锚点共线或重合",
            ));
        }
        let wa = ((b.y - c.y) * (pt.x - c.x) + (c.x - b.x) * (pt.y - c.y)) / det;
        let wb = ((c.y - a.y) * (pt.x - c.x) + (a.x - c.x) * (pt.y - c.y)) / det;
        let wc = 1.0 - wa - wb;
        let (fa, fb, fc) = if wa >= -GEOM_EPS && wb >= -GEOM_EPS && wc >= -GEOM_EPS {
            (wa.max(0.0), wb.max(0.0), wc.max(0.0))
        } else if !clamp {
            return Err(SnapshotMorphError::DegenerateSimplex(
                "目标坐标位于三角形外部且未开启钳制",
            ));
        } else {
            project_to_triangle(pt, a, b, c)
        };
        let mut raw = BTreeMap::new();
        for (sid, w) in [(va, fa), (vb, fb), (vc, fc)] {
            *raw.entry(sid).or_insert(0.0) += w;
        }
        SceneWeightVector::from_raw(raw)
    }

    pub fn solve_idw_2d(
        scenes: &BTreeMap<SceneId, SceneSnapshot>,
        pt: Point2D,
        power: f64,
        eps: f64,
    ) -> Result<SceneWeightVector, SnapshotMorphError> {
        pt.validate()?;
        check_range("反距离幂次", power, 1e-6, 16.0)?;
        check_unit("反距离平滑常数", eps)?;
        if scenes.is_empty() {
            return Err(SnapshotMorphError::EmptySceneSet);
        }
        let mut raw = BTreeMap::new();
        for (&sid, s) in scenes {
            let d = pt.dist_sq(&s.position_2d).sqrt();
            if d <= GEOM_EPS && eps <= GEOM_EPS {
                return SceneWeightVector::single(sid);
            }
            raw.insert(sid, 1.0 / (d + eps).powf(power));
        }
        SceneWeightVector::from_raw(raw)
    }

    pub fn solve_gaussian_rbf_2d(
        scenes: &BTreeMap<SceneId, SceneSnapshot>,
        pt: Point2D,
        sigma: f64,
    ) -> Result<SceneWeightVector, SnapshotMorphError> {
        pt.validate()?;
        check_range("高斯带宽", sigma, 1e-6, 10.0)?;
        if scenes.is_empty() {
            return Err(SnapshotMorphError::EmptySceneSet);
        }
        let denom = 2.0 * sigma * sigma;
        SceneWeightVector::from_raw(
            scenes
                .iter()
                .map(|(&sid, s)| (sid, (-pt.dist_sq(&s.position_2d) / denom).exp().max(1e-12)))
                .collect(),
        )
    }

    pub fn solve(
        mode: MorphSpaceMode,
        scenes: &BTreeMap<SceneId, SceneSnapshot>,
        coord: MorphCoordinate,
    ) -> Result<SceneWeightVector, SnapshotMorphError> {
        match (mode, coord) {
            (MorphSpaceMode::Linear1D { wrap_loop }, MorphCoordinate::Line1D(p)) => {
                Self::solve_1d(scenes, p, wrap_loop)
            }
            (MorphSpaceMode::BilinearQuad2D(bl, br, tl, tr), MorphCoordinate::Plane2D(pt)) => {
                if scenes.len() < 4 {
                    return Err(SnapshotMorphError::InsufficientScenes(
                        "二维双线性四象限",
                        4,
                        scenes.len(),
                    ));
                }
                Self::solve_bilinear_quad_2d(scenes, pt, bl, br, tl, tr)
            }
            (
                MorphSpaceMode::SimplexBarycentric2D {
                    a,
                    b,
                    c,
                    clamp_to_triangle,
                },
                MorphCoordinate::Plane2D(pt),
            ) => {
                if scenes.len() < 3 {
                    return Err(SnapshotMorphError::InsufficientScenes(
                        "二维单纯形重心插值",
                        3,
                        scenes.len(),
                    ));
                }
                Self::solve_barycentric_triangle_2d(scenes, pt, a, b, c, clamp_to_triangle)
            }
            (
                MorphSpaceMode::InverseDistanceWeighting2D { power, epsilon },
                MorphCoordinate::Plane2D(pt),
            ) => Self::solve_idw_2d(scenes, pt, power, epsilon),
            (MorphSpaceMode::GaussianRbf2D { sigma }, MorphCoordinate::Plane2D(pt)) => {
                Self::solve_gaussian_rbf_2d(scenes, pt, sigma)
            }
            _ => Err(SnapshotMorphError::InvalidConfig(
                "空间模式与坐标维度不匹配",
            )),
        }
    }
}

fn project_segment(p: Point2D, a: Point2D, b: Point2D) -> (f64, f64) {
    let (abx, aby) = (b.x - a.x, b.y - a.y);
    let len_sq = abx * abx + aby * aby;
    if len_sq <= GEOM_EPS {
        return (0.0, p.dist_sq(&a));
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len_sq).clamp(0.0, 1.0);
    (
        t,
        p.dist_sq(&Point2D {
            x: a.x + abx * t,
            y: a.y + aby * t,
        }),
    )
}

fn project_to_triangle(p: Point2D, a: Point2D, b: Point2D, c: Point2D) -> (f64, f64, f64) {
    let ((tab, dab), (tbc, dbc), (tca, dca)) = (
        project_segment(p, a, b),
        project_segment(p, b, c),
        project_segment(p, c, a),
    );
    if dab <= dbc && dab <= dca {
        (1.0 - tab, tab, 0.0)
    } else if dbc <= dca {
        (0.0, 1.0 - tbc, tbc)
    } else {
        (tca, 0.0, 1.0 - tca)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscreteSwitchReason {
    Unchanged,
    ImmediateStartCommit,
    ThresholdReached,
    EndCommit,
    HysteresisRose,
    HysteresisFell,
    DominantWeightWon,
    SettledCommit,
    BlockedByMinDwell,
}

impl DiscreteSwitchReason {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::Unchanged => "保持当前值未跳变",
            Self::ImmediateStartCommit => "过渡起始立即切换至目标值",
            Self::ThresholdReached => "达到跳变进度阈值切换",
            Self::EndCommit => "过渡终点提交目标值",
            Self::HysteresisRose => "越过迟滞上升阈值切换至目标值",
            Self::HysteresisFell => "回落至迟滞下降阈值以下恢复源值",
            Self::DominantWeightWon => "主权重场景胜出触发离散切换",
            Self::SettledCommit => "过渡完全稳定后提交目标值",
            Self::BlockedByMinDwell => "处于最小驻留防抖窗口内暂缓切换",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscreteParameterTrackState {
    pub current_value: ParameterValue,
    pub last_switch_time_ms: f64,
    pub hysteresis_high_latched: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscreteSwitchDecision {
    pub value: ParameterValue,
    pub switched: bool,
    pub reason: DiscreteSwitchReason,
}

pub struct DiscreteEvalContext<'a> {
    pub src_val: &'a ParameterValue,
    pub dst_val: &'a ParameterValue,
    pub shaped_p: f64,
    pub settled: bool,
    pub weights: &'a SceneWeightVector,
    pub scene_vals: &'a BTreeMap<SceneId, ParameterValue>,
    pub src_scene: Option<SceneId>,
    pub dst_scene: Option<SceneId>,
    pub now_ms: f64,
}

pub fn evaluate_discrete_transition(
    desc: &ParameterDescriptor,
    ctx: &DiscreteEvalContext<'_>,
    track: &mut DiscreteParameterTrackState,
) -> Result<DiscreteSwitchDecision, SnapshotMorphError> {
    desc.validate()?;
    desc.validate_value(ctx.src_val)?;
    desc.validate_value(ctx.dst_val)?;
    check_unit("离散评估进度", ctx.shaped_p)?;
    check_finite("离散评估时钟", ctx.now_ms)?;
    let rule = desc.discrete_rule;
    let within_dwell = rule.min_dwell_ms > 0.0
        && (ctx.now_ms - track.last_switch_time_ms) < rule.min_dwell_ms - GEOM_EPS;
    let mut next_latch: Option<bool> = None;

    let (cand, reason) = match rule.mode {
        DiscreteSwitchMode::ImmediateAtStart if ctx.shaped_p > 0.0 || ctx.settled => (
            ctx.dst_val.clone(),
            DiscreteSwitchReason::ImmediateStartCommit,
        ),
        DiscreteSwitchMode::MidpointThreshold if ctx.shaped_p >= 0.5 || ctx.settled => {
            (ctx.dst_val.clone(), DiscreteSwitchReason::ThresholdReached)
        }
        DiscreteSwitchMode::CustomThreshold(t) if ctx.shaped_p >= t || ctx.settled => {
            (ctx.dst_val.clone(), DiscreteSwitchReason::ThresholdReached)
        }
        DiscreteSwitchMode::AtEndCommit if ctx.shaped_p >= 1.0 - GEOM_EPS || ctx.settled => {
            (ctx.dst_val.clone(), DiscreteSwitchReason::EndCommit)
        }
        DiscreteSwitchMode::HoldUntilSettled if ctx.settled => {
            (ctx.dst_val.clone(), DiscreteSwitchReason::SettledCommit)
        }
        DiscreteSwitchMode::HysteresisThreshold { rise, fall } => {
            if ctx.settled {
                next_latch = Some(true);
                (ctx.dst_val.clone(), DiscreteSwitchReason::EndCommit)
            } else if !track.hysteresis_high_latched && ctx.shaped_p >= rise {
                next_latch = Some(true);
                (ctx.dst_val.clone(), DiscreteSwitchReason::HysteresisRose)
            } else if track.hysteresis_high_latched && ctx.shaped_p <= fall {
                next_latch = Some(false);
                (ctx.src_val.clone(), DiscreteSwitchReason::HysteresisFell)
            } else {
                (track.current_value.clone(), DiscreteSwitchReason::Unchanged)
            }
        }
        DiscreteSwitchMode::DominantWeightWinner {
            min_dominance,
            tie_break,
        } => {
            match select_dominant_scene(ctx, min_dominance, tie_break, &track.current_value)
                .and_then(|sid| ctx.scene_vals.get(&sid))
            {
                Some(v) => (v.clone(), DiscreteSwitchReason::DominantWeightWon),
                None => (track.current_value.clone(), DiscreteSwitchReason::Unchanged),
            }
        }
        _ => (track.current_value.clone(), DiscreteSwitchReason::Unchanged),
    };

    if cand == track.current_value {
        if let Some(l) = next_latch {
            track.hysteresis_high_latched = l;
        }
        return Ok(DiscreteSwitchDecision {
            value: track.current_value.clone(),
            switched: false,
            reason: DiscreteSwitchReason::Unchanged,
        });
    }
    if within_dwell && !ctx.settled {
        return Ok(DiscreteSwitchDecision {
            value: track.current_value.clone(),
            switched: false,
            reason: DiscreteSwitchReason::BlockedByMinDwell,
        });
    }
    if let Some(l) = next_latch {
        track.hysteresis_high_latched = l;
    }
    track.current_value = cand.clone();
    track.last_switch_time_ms = ctx.now_ms;
    Ok(DiscreteSwitchDecision {
        value: cand,
        switched: true,
        reason,
    })
}

fn select_dominant_scene(
    ctx: &DiscreteEvalContext<'_>,
    min_dom: f64,
    tie: DiscreteTieBreakPolicy,
    cur_val: &ParameterValue,
) -> Option<SceneId> {
    let (mut best_w, mut tied) = (-1.0, Vec::new());
    for (&sid, &w) in &ctx.weights.weights {
        if w > best_w + WEIGHT_EPS {
            best_w = w;
            tied.clear();
            tied.push(sid);
        } else if (w - best_w).abs() <= WEIGHT_EPS {
            tied.push(sid);
        }
    }
    if best_w < min_dom - WEIGHT_EPS || tied.is_empty() {
        return None;
    }
    if tied.len() == 1 {
        return Some(tied[0]);
    }
    match tie {
        DiscreteTieBreakPolicy::PreferCurrent => tied
            .iter()
            .copied()
            .find(|sid| ctx.scene_vals.get(sid) == Some(cur_val))
            .or(Some(tied[0])),
        DiscreteTieBreakPolicy::PreferSource => {
            ctx.src_scene.filter(|s| tied.contains(s)).or(Some(tied[0]))
        }
        DiscreteTieBreakPolicy::PreferTarget => {
            ctx.dst_scene.filter(|t| tied.contains(t)).or(Some(tied[0]))
        }
        DiscreteTieBreakPolicy::LowestSceneId => Some(tied[0]),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransitionDurationSpec {
    FixedMs(f64),
    TempoSyncedBeats {
        beats: f64,
        bpm: f64,
    },
    ProportionalToDistance {
        ms_per_unit: f64,
        min_ms: f64,
        max_ms: f64,
    },
}

impl TransitionDurationSpec {
    pub fn resolve_ms(&self, dist: f64) -> Result<f64, SnapshotMorphError> {
        check_finite("权重距离", dist)?;
        match *self {
            Self::FixedMs(ms) => {
                check_range("固定过渡时长", ms, 0.0, f64::MAX)?;
                Ok(ms)
            }
            Self::TempoSyncedBeats { beats, bpm } => {
                check_range("节拍数", beats, 0.0, f64::MAX)?;
                check_range("速度BPM", bpm, 1e-6, 9999.0)?;
                Ok(beats * (60_000.0 / bpm))
            }
            Self::ProportionalToDistance {
                ms_per_unit,
                min_ms,
                max_ms,
            } => {
                check_range("单位距离毫秒", ms_per_unit, 0.0, f64::MAX)?;
                check_range("最短时长", min_ms, 0.0, f64::MAX)?;
                check_range("最长时长", max_ms, min_ms, f64::MAX)?;
                Ok((dist.max(0.0) * ms_per_unit).clamp(min_ms, max_ms))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterruptionPolicy {
    IgnoreWhileActive,
    RetargetFromCurrentSmooth,
    RetargetWithRemainingTime,
    JumpToPreviousThenStart,
    QueueLatestAfterCurrent,
    CancelAndSnapToTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionPhase {
    Idle,
    Running,
    Paused,
    Settled,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveTransition {
    pub transition_id: u64,
    pub source_weights: SceneWeightVector,
    pub target_weights: SceneWeightVector,
    pub source_values: BTreeMap<ParameterId, ParameterValue>,
    pub target_values: BTreeMap<ParameterId, ParameterValue>,
    pub duration_ms: f64,
    pub elapsed_ms: f64,
    pub curve: TransitionCurveConfig,
    pub interrupt_count: u32,
}

impl ActiveTransition {
    pub fn normalized_elapsed(&self) -> f64 {
        if self.duration_ms <= GEOM_EPS {
            1.0
        } else {
            (self.elapsed_ms / self.duration_ms).clamp(0.0, 1.0)
        }
    }
    pub fn remaining_ms(&self) -> f64 {
        (self.duration_ms - self.elapsed_ms).max(0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueuedTransitionRequest {
    pub target_weights: SceneWeightVector,
    pub duration_spec: TransitionDurationSpec,
    pub curve: TransitionCurveConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransitionEvent {
    Started(u64, f64, f64),
    InterruptedRetargeted(u64, u64, f64, InterruptionPolicy),
    InterruptionIgnored(u64, f64),
    QueuedPending(u64, f64),
    Paused(u64, f64),
    Resumed(u64, f64),
    Cancelled(u64, f64),
    Reverted(u64, f64),
    Completed(u64, f64),
    DiscreteParameterSwitched(ParameterId, f64, DiscreteSwitchReason),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionTriggerOutcome {
    pub accepted: bool,
    pub phase: TransitionPhase,
    pub active_transition_id: Option<u64>,
    pub queued: bool,
    pub event: TransitionEvent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphStepOutput {
    pub clock_ms: f64,
    pub phase: TransitionPhase,
    pub raw_progress: f64,
    pub shaped_progress: f64,
    pub active_weights: Option<SceneWeightVector>,
    pub values: BTreeMap<ParameterId, ParameterValue>,
    pub discrete_decisions: BTreeMap<ParameterId, DiscreteSwitchDecision>,
    pub events: Vec<TransitionEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphTrajectorySample {
    pub time_ms: f64,
    pub shaped_progress: f64,
    pub equal_power_gains: (f64, f64),
    pub weights: SceneWeightVector,
    pub values: BTreeMap<ParameterId, ParameterValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MorphEngineTelemetry {
    pub total_transitions_started: u64,
    pub total_transitions_completed: u64,
    pub total_interruptions_handled: u64,
    pub total_interruptions_ignored: u64,
    pub total_cancellations: u64,
    pub total_reverts: u64,
    pub total_discrete_switches: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MorphAuditReport {
    pub parameter_count: usize,
    pub scene_count: usize,
    pub locked_scene_count: usize,
    pub fingerprint_fnv1a64: u64,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SnapshotMorphEngine {
    pub space_mode: MorphSpaceMode,
    pub default_curve: TransitionCurveConfig,
    pub fill_missing_defaults: bool,
    parameters: BTreeMap<ParameterId, ParameterDescriptor>,
    scenes: BTreeMap<SceneId, SceneSnapshot>,
    current_values: BTreeMap<ParameterId, ParameterValue>,
    current_weights: Option<SceneWeightVector>,
    discrete_tracks: BTreeMap<ParameterId, DiscreteParameterTrackState>,
    phase: TransitionPhase,
    active_transition: Option<ActiveTransition>,
    queued_request: Option<QueuedTransitionRequest>,
    clock_ms: f64,
    next_transition_id: u64,
    telemetry: MorphEngineTelemetry,
}

impl SnapshotMorphEngine {
    pub fn new(
        space_mode: MorphSpaceMode,
        default_curve: TransitionCurveConfig,
    ) -> Result<Self, SnapshotMorphError> {
        default_curve.validate()?;
        Ok(Self {
            space_mode,
            default_curve,
            fill_missing_defaults: true,
            parameters: BTreeMap::new(),
            scenes: BTreeMap::new(),
            current_values: BTreeMap::new(),
            current_weights: None,
            discrete_tracks: BTreeMap::new(),
            phase: TransitionPhase::Idle,
            active_transition: None,
            queued_request: None,
            clock_ms: 0.0,
            next_transition_id: 1,
            telemetry: MorphEngineTelemetry::default(),
        })
    }

    pub fn phase(&self) -> TransitionPhase {
        self.phase
    }
    pub fn active_transition(&self) -> Option<&ActiveTransition> {
        self.active_transition.as_ref()
    }
    pub fn queued_request(&self) -> Option<&QueuedTransitionRequest> {
        self.queued_request.as_ref()
    }
    pub fn current_values(&self) -> &BTreeMap<ParameterId, ParameterValue> {
        &self.current_values
    }
    pub fn telemetry(&self) -> &MorphEngineTelemetry {
        &self.telemetry
    }

    pub fn register_parameter(
        &mut self,
        desc: ParameterDescriptor,
    ) -> Result<(), SnapshotMorphError> {
        desc.validate()?;
        if self.parameters.contains_key(&desc.id) {
            return Err(SnapshotMorphError::DuplicateParameter(desc.id));
        }
        let (id, def) = (desc.id, desc.default_value.clone());
        if desc.is_discrete_like() {
            self.discrete_tracks.insert(
                id,
                DiscreteParameterTrackState {
                    current_value: def.clone(),
                    last_switch_time_ms: -1e9,
                    hysteresis_high_latched: false,
                },
            );
        }
        self.current_values.insert(id, def.clone());
        if self.fill_missing_defaults {
            for s in self.scenes.values_mut() {
                s.values.entry(id).or_insert_with(|| def.clone());
            }
        }
        self.parameters.insert(id, desc);
        Ok(())
    }

    pub fn register_scene(&mut self, mut snap: SceneSnapshot) -> Result<(), SnapshotMorphError> {
        snap.validate()?;
        if self.scenes.contains_key(&snap.id) {
            return Err(SnapshotMorphError::DuplicateScene(snap.id));
        }
        for (&pid, val) in &snap.values {
            self.parameters
                .get(&pid)
                .ok_or(SnapshotMorphError::UnknownParameter(pid))?
                .validate_value(val)?;
        }
        for (&pid, desc) in &self.parameters {
            if !snap.values.contains_key(&pid) {
                if self.fill_missing_defaults {
                    snap.values.insert(pid, desc.default_value.clone());
                } else {
                    return Err(SnapshotMorphError::MissingSceneParameter(snap.id, pid));
                }
            }
        }
        let (sid, init) = (snap.id, self.scenes.is_empty());
        self.scenes.insert(sid, snap);
        if init {
            if let Some(s) = self.scenes.get(&sid) {
                for (&pid, val) in &s.values {
                    self.current_values.insert(pid, val.clone());
                    if let Some(t) = self.discrete_tracks.get_mut(&pid) {
                        t.current_value = val.clone();
                    }
                }
            }
            self.current_weights = Some(SceneWeightVector::single(sid)?);
        }
        Ok(())
    }

    pub fn lock_scene(&mut self, sid: SceneId, locked: bool) -> Result<(), SnapshotMorphError> {
        self.scenes
            .get_mut(&sid)
            .ok_or(SnapshotMorphError::UnknownScene(sid))?
            .locked = locked;
        Ok(())
    }

    pub fn update_scene_value(
        &mut self,
        sid: SceneId,
        pid: ParameterId,
        val: ParameterValue,
    ) -> Result<(), SnapshotMorphError> {
        self.parameters
            .get(&pid)
            .ok_or(SnapshotMorphError::UnknownParameter(pid))?
            .validate_value(&val)?;
        let s = self
            .scenes
            .get_mut(&sid)
            .ok_or(SnapshotMorphError::UnknownScene(sid))?;
        if s.locked {
            return Err(SnapshotMorphError::SceneLocked(sid));
        }
        s.values.insert(pid, val);
        Ok(())
    }

    pub fn evaluate_static_at(
        &mut self,
        coord: MorphCoordinate,
    ) -> Result<MorphStepOutput, SnapshotMorphError> {
        let weights = MorphWeightSolver::solve(self.space_mode, &self.scenes, coord)?;
        let vals = self.interpolate_values_from_weights(&weights)?;
        self.current_weights = Some(weights);
        self.current_values = vals;
        Ok(self.make_step_output(1.0, 1.0, BTreeMap::new(), Vec::new()))
    }

    pub fn trigger_scene(
        &mut self,
        target: SceneId,
        dur: TransitionDurationSpec,
        curve: Option<TransitionCurveConfig>,
        policy: InterruptionPolicy,
    ) -> Result<TransitionTriggerOutcome, SnapshotMorphError> {
        if !self.scenes.contains_key(&target) {
            return Err(SnapshotMorphError::UnknownScene(target));
        }
        self.trigger_transition(SceneWeightVector::single(target)?, dur, curve, policy)
    }

    pub fn trigger_transition(
        &mut self,
        target_w: SceneWeightVector,
        dur: TransitionDurationSpec,
        curve: Option<TransitionCurveConfig>,
        policy: InterruptionPolicy,
    ) -> Result<TransitionTriggerOutcome, SnapshotMorphError> {
        for &sid in target_w.weights.keys() {
            if !self.scenes.contains_key(&sid) {
                return Err(SnapshotMorphError::UnknownScene(sid));
            }
        }
        let eff_curve = opt_or(curve, self.default_curve);
        eff_curve.validate()?;
        let cur_w = self.resolve_active_weights()?;
        let dur_ms = dur.resolve_ms(cur_w.l1_distance(&target_w))?;

        if matches!(
            self.phase,
            TransitionPhase::Running | TransitionPhase::Paused
        ) && let Some(active) = self.active_transition.clone()
        {
            return self.handle_interruption(active, target_w, dur, eff_curve, policy);
        }
        let sv = self.current_values.clone();
        let nid = self.install_transition(cur_w, sv, target_w, dur_ms, eff_curve, 0)?;
        Ok(self.make_outcome(
            true,
            Some(nid),
            false,
            TransitionEvent::Started(nid, self.clock_ms, dur_ms),
        ))
    }

    fn handle_interruption(
        &mut self,
        active: ActiveTransition,
        target_w: SceneWeightVector,
        dur: TransitionDurationSpec,
        eff_curve: TransitionCurveConfig,
        policy: InterruptionPolicy,
    ) -> Result<TransitionTriggerOutcome, SnapshotMorphError> {
        match policy {
            InterruptionPolicy::IgnoreWhileActive => {
                self.telemetry.total_interruptions_ignored += 1;
                Ok(self.make_outcome(
                    false,
                    Some(active.transition_id),
                    false,
                    TransitionEvent::InterruptionIgnored(active.transition_id, self.clock_ms),
                ))
            }
            InterruptionPolicy::QueueLatestAfterCurrent => {
                self.telemetry.total_interruptions_handled += 1;
                self.queued_request = Some(QueuedTransitionRequest {
                    target_weights: target_w,
                    duration_spec: dur,
                    curve: eff_curve,
                });
                Ok(self.make_outcome(
                    true,
                    Some(active.transition_id),
                    true,
                    TransitionEvent::QueuedPending(active.transition_id, self.clock_ms),
                ))
            }
            InterruptionPolicy::CancelAndSnapToTarget => {
                self.telemetry.total_interruptions_handled += 1;
                self.queued_request = None;
                self.active_transition = None;
                self.commit_target_immediately(&target_w)?;
                let nid = self.alloc_id();
                self.telemetry.total_transitions_started += 1;
                self.telemetry.total_transitions_completed += 1;
                Ok(self.make_outcome(
                    true,
                    Some(nid),
                    false,
                    TransitionEvent::InterruptedRetargeted(
                        active.transition_id,
                        nid,
                        self.clock_ms,
                        policy,
                    ),
                ))
            }
            _ => {
                self.telemetry.total_interruptions_handled += 1;
                if policy == InterruptionPolicy::JumpToPreviousThenStart {
                    self.commit_target_immediately(&active.target_weights)?;
                }
                let (sw, sv) = (self.resolve_active_weights()?, self.current_values.clone());
                let next_d = if policy == InterruptionPolicy::RetargetWithRemainingTime {
                    active.remaining_ms()
                } else {
                    dur.resolve_ms(sw.l1_distance(&target_w))?
                };
                let nid = self.install_transition(
                    sw,
                    sv,
                    target_w,
                    next_d,
                    eff_curve,
                    active.interrupt_count + 1,
                )?;
                Ok(self.make_outcome(
                    true,
                    Some(nid),
                    self.queued_request.is_some(),
                    TransitionEvent::InterruptedRetargeted(
                        active.transition_id,
                        nid,
                        self.clock_ms,
                        policy,
                    ),
                ))
            }
        }
    }

    pub fn advance(&mut self, delta_ms: f64) -> Result<MorphStepOutput, SnapshotMorphError> {
        check_range("推进时间步长", delta_ms, 0.0, f64::MAX)?;
        self.clock_ms += delta_ms;
        if self.phase != TransitionPhase::Running {
            let rp = opt_or(
                self.active_transition
                    .as_ref()
                    .map(|a| a.normalized_elapsed()),
                1.0,
            );
            let sp = if self.phase == TransitionPhase::Settled {
                1.0
            } else {
                0.0
            };
            return Ok(self.make_step_output(rp, sp, BTreeMap::new(), Vec::new()));
        }
        let Some(mut active) = self.active_transition.take() else {
            self.phase = TransitionPhase::Idle;
            return Ok(self.make_step_output(1.0, 1.0, BTreeMap::new(), Vec::new()));
        };
        active.elapsed_ms += delta_ms;
        let (raw_p, settled) = (
            active.normalized_elapsed(),
            active.normalized_elapsed() >= 1.0 - GEOM_EPS,
        );
        let shaped_p = active.curve.evaluate(raw_p)?;
        let active_w = active
            .source_weights
            .blend_with(&active.target_weights, shaped_p)?;
        let mut tracks = std::mem::take(&mut self.discrete_tracks);
        let (next_vals, decisions, mut step_ev) = self.eval_all_params(
            &active.source_values,
            &active.target_values,
            raw_p,
            shaped_p,
            settled,
            &active_w,
            active.source_weights.is_pure_scene(1e-6),
            active.target_weights.is_pure_scene(1e-6),
            self.clock_ms,
            &mut tracks,
        )?;
        self.discrete_tracks = tracks;
        self.telemetry.total_discrete_switches += step_ev.len() as u64;
        self.current_weights = Some(active_w.clone());
        self.current_values = next_vals.clone();

        if settled {
            self.telemetry.total_transitions_completed += 1;
            step_ev.push(TransitionEvent::Completed(
                active.transition_id,
                self.clock_ms,
            ));
            if let Some(q) = self.queued_request.take() {
                let d_ms = q
                    .duration_spec
                    .resolve_ms(active_w.l1_distance(&q.target_weights))?;
                let nid = self.install_transition(
                    active_w,
                    next_vals,
                    q.target_weights,
                    d_ms,
                    q.curve,
                    0,
                )?;
                step_ev.push(TransitionEvent::Started(nid, self.clock_ms, d_ms));
            } else {
                self.phase = TransitionPhase::Settled;
            }
        } else {
            self.active_transition = Some(active);
            self.phase = TransitionPhase::Running;
        }
        Ok(self.make_step_output(raw_p, shaped_p, decisions, step_ev))
    }

    pub fn pause_transition(&mut self) -> Result<TransitionEvent, SnapshotMorphError> {
        if self.phase != TransitionPhase::Running {
            return Err(SnapshotMorphError::InvalidTransitionState(
                "仅在运行中允许暂停",
            ));
        }
        let tid = self
            .active_transition
            .as_ref()
            .map(|a| a.transition_id)
            .ok_or(SnapshotMorphError::InvalidTransitionState("不存在活跃过渡"))?;
        self.phase = TransitionPhase::Paused;
        Ok(TransitionEvent::Paused(tid, self.clock_ms))
    }

    pub fn resume_transition(&mut self) -> Result<TransitionEvent, SnapshotMorphError> {
        if self.phase != TransitionPhase::Paused {
            return Err(SnapshotMorphError::InvalidTransitionState(
                "仅在暂停状态允许恢复",
            ));
        }
        let tid = self
            .active_transition
            .as_ref()
            .map(|a| a.transition_id)
            .ok_or(SnapshotMorphError::InvalidTransitionState(
                "不存在可恢复过渡",
            ))?;
        self.phase = TransitionPhase::Running;
        Ok(TransitionEvent::Resumed(tid, self.clock_ms))
    }

    pub fn cancel_freeze_current(&mut self) -> Result<TransitionEvent, SnapshotMorphError> {
        if !matches!(
            self.phase,
            TransitionPhase::Running | TransitionPhase::Paused
        ) {
            return Err(SnapshotMorphError::InvalidTransitionState(
                "当前无可取消过渡",
            ));
        }
        let tid = self
            .active_transition
            .take()
            .map(|a| a.transition_id)
            .ok_or(SnapshotMorphError::InvalidTransitionState("活跃过渡缺失"))?;
        self.queued_request = None;
        self.phase = TransitionPhase::Cancelled;
        self.telemetry.total_cancellations += 1;
        Ok(TransitionEvent::Cancelled(tid, self.clock_ms))
    }

    pub fn revert_to_source(
        &mut self,
        duration_ms: f64,
        curve: Option<TransitionCurveConfig>,
    ) -> Result<TransitionEvent, SnapshotMorphError> {
        check_range("回退时长", duration_ms, 0.0, f64::MAX)?;
        let active =
            self.active_transition
                .clone()
                .ok_or(SnapshotMorphError::InvalidTransitionState(
                    "当前无活跃过渡可回退",
                ))?;
        let eff = opt_or(curve, active.curve);
        eff.validate()?;
        let (cw, cv) = (self.resolve_active_weights()?, self.current_values.clone());
        self.queued_request = None;
        let nid = self.install_transition(
            cw,
            cv,
            active.source_weights,
            duration_ms,
            eff,
            active.interrupt_count + 1,
        )?;
        self.telemetry.total_reverts += 1;
        Ok(TransitionEvent::Reverted(nid, self.clock_ms))
    }

    pub fn evaluate_automation_trajectory(
        &self,
        src_w: &SceneWeightVector,
        dst_w: &SceneWeightVector,
        duration_ms: f64,
        curve: TransitionCurveConfig,
        samples: usize,
    ) -> Result<Vec<MorphTrajectorySample>, SnapshotMorphError> {
        curve.validate()?;
        check_range("轨迹时长", duration_ms, 0.0, f64::MAX)?;
        if samples < 2 {
            return Err(SnapshotMorphError::InvalidConfig("轨迹采样点数不得少于 2"));
        }
        let (src_vals, dst_vals) = (
            self.interpolate_values_from_weights(src_w)?,
            self.interpolate_values_from_weights(dst_w)?,
        );
        let mut tracks: BTreeMap<ParameterId, DiscreteParameterTrackState> = self
            .parameters
            .iter()
            .filter(|(_, d)| d.is_discrete_like())
            .map(|(&pid, d)| {
                (
                    pid,
                    DiscreteParameterTrackState {
                        current_value: opt_or(src_vals.get(&pid).cloned(), d.default_value.clone()),
                        last_switch_time_ms: -1e9,
                        hysteresis_high_latched: false,
                    },
                )
            })
            .collect();
        let d = (samples - 1) as f64;
        let mut out = Vec::with_capacity(samples);
        for i in 0..samples {
            let (raw_p, settled) = (i as f64 / d, i + 1 == samples);
            let (time_ms, shaped_p) = (raw_p * duration_ms, curve.evaluate(raw_p)?);
            let w = src_w.blend_with(dst_w, shaped_p)?;
            let (values, _, _) = self.eval_all_params(
                &src_vals,
                &dst_vals,
                raw_p,
                shaped_p,
                settled,
                &w,
                src_w.is_pure_scene(1e-6),
                dst_w.is_pure_scene(1e-6),
                time_ms,
                &mut tracks,
            )?;
            out.push(MorphTrajectorySample {
                time_ms,
                shaped_progress: shaped_p,
                equal_power_gains: equal_power_crossfade_gains(shaped_p)?,
                weights: w,
                values,
            });
        }
        Ok(out)
    }

    pub fn audit_integrity(&self) -> MorphAuditReport {
        let (mut issues, mut locked) = (Vec::new(), 0usize);
        for (&sid, s) in &self.scenes {
            if s.locked {
                locked += 1;
            }
            for &pid in self.parameters.keys() {
                if !s.values.contains_key(&pid) {
                    issues.push(format!("场景 {} 缺失参数 {}", sid.0, pid.0));
                }
            }
        }
        if let Some(ref w) = self.current_weights
            && (w.sum() - 1.0).abs() > 1e-6
        {
            issues.push(format!("当前权重和偏离 1.0：{}", w.sum()));
        }
        MorphAuditReport {
            parameter_count: self.parameters.len(),
            scene_count: self.scenes.len(),
            locked_scene_count: locked,
            fingerprint_fnv1a64: self.compute_fingerprint(),
            issues,
        }
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn eval_all_params(
        &self,
        src_vals: &BTreeMap<ParameterId, ParameterValue>,
        dst_vals: &BTreeMap<ParameterId, ParameterValue>,
        raw_p: f64,
        shaped_p: f64,
        settled: bool,
        active_w: &SceneWeightVector,
        src_s: Option<SceneId>,
        dst_s: Option<SceneId>,
        now_ms: f64,
        tracks: &mut BTreeMap<ParameterId, DiscreteParameterTrackState>,
    ) -> Result<
        (
            BTreeMap<ParameterId, ParameterValue>,
            BTreeMap<ParameterId, DiscreteSwitchDecision>,
            Vec<TransitionEvent>,
        ),
        SnapshotMorphError,
    > {
        let (mut vals, mut decs, mut evs) = (BTreeMap::new(), BTreeMap::new(), Vec::new());
        for (&pid, desc) in &self.parameters {
            let sv = opt_or(src_vals.get(&pid).cloned(), desc.default_value.clone());
            let dv = opt_or(dst_vals.get(&pid).cloned(), desc.default_value.clone());
            let ps = match desc.curve_override {
                Some(ov) => ov.evaluate(raw_p)?,
                None => shaped_p,
            };
            let val = if desc.is_discrete_like() {
                let svals = self.collect_scene_values(pid, desc);
                let tr = tracks.entry(pid).or_insert(DiscreteParameterTrackState {
                    current_value: sv.clone(),
                    last_switch_time_ms: -1e9,
                    hysteresis_high_latched: false,
                });
                let ctx = DiscreteEvalContext {
                    src_val: &sv,
                    dst_val: &dv,
                    shaped_p: ps,
                    settled,
                    weights: active_w,
                    scene_vals: &svals,
                    src_scene: src_s,
                    dst_scene: dst_s,
                    now_ms,
                };
                let dec = evaluate_discrete_transition(desc, &ctx, tr)?;
                if dec.switched {
                    evs.push(TransitionEvent::DiscreteParameterSwitched(
                        pid, now_ms, dec.reason,
                    ));
                }
                let out_v = dec.value.clone();
                decs.insert(pid, dec);
                out_v
            } else {
                desc.from_normalized(
                    desc.to_normalized(&sv)? * (1.0 - ps) + desc.to_normalized(&dv)? * ps,
                )
            };
            vals.insert(pid, val);
        }
        Ok((vals, decs, evs))
    }

    fn make_outcome(
        &self,
        accepted: bool,
        active_transition_id: Option<u64>,
        queued: bool,
        event: TransitionEvent,
    ) -> TransitionTriggerOutcome {
        TransitionTriggerOutcome {
            accepted,
            phase: self.phase,
            active_transition_id,
            queued,
            event,
        }
    }

    fn make_step_output(
        &self,
        raw_progress: f64,
        shaped_progress: f64,
        discrete_decisions: BTreeMap<ParameterId, DiscreteSwitchDecision>,
        events: Vec<TransitionEvent>,
    ) -> MorphStepOutput {
        MorphStepOutput {
            clock_ms: self.clock_ms,
            phase: self.phase,
            raw_progress,
            shaped_progress,
            active_weights: self.current_weights.clone(),
            values: self.current_values.clone(),
            discrete_decisions,
            events,
        }
    }

    fn collect_scene_values(
        &self,
        pid: ParameterId,
        desc: &ParameterDescriptor,
    ) -> BTreeMap<SceneId, ParameterValue> {
        self.scenes
            .iter()
            .map(|(&sid, s)| {
                (
                    sid,
                    opt_or(s.values.get(&pid).cloned(), desc.default_value.clone()),
                )
            })
            .collect()
    }

    fn interpolate_values_from_weights(
        &self,
        weights: &SceneWeightVector,
    ) -> Result<BTreeMap<ParameterId, ParameterValue>, SnapshotMorphError> {
        let mut out = BTreeMap::new();
        for (&pid, desc) in &self.parameters {
            let svals = self.collect_scene_values(pid, desc);
            let v = if desc.is_discrete_like() {
                opt_or(
                    svals.get(&weights.dominant_scene).cloned(),
                    desc.default_value.clone(),
                )
            } else {
                let (mut acc, mut used) = (0.0, 0.0);
                for (&sid, &w) in &weights.weights {
                    acc += desc.to_normalized(&opt_or(
                        svals.get(&sid).cloned(),
                        desc.default_value.clone(),
                    ))? * w;
                    used += w;
                }
                desc.from_normalized(if used > WEIGHT_EPS { acc / used } else { 0.0 })
            };
            out.insert(pid, v);
        }
        Ok(out)
    }

    fn install_transition(
        &mut self,
        src_w: SceneWeightVector,
        src_v: BTreeMap<ParameterId, ParameterValue>,
        dst_w: SceneWeightVector,
        dur_ms: f64,
        curve: TransitionCurveConfig,
        interrupts: u32,
    ) -> Result<u64, SnapshotMorphError> {
        let dst_v = self.interpolate_values_from_weights(&dst_w)?;
        let tid = self.alloc_id();
        self.telemetry.total_transitions_started += 1;
        for t in self.discrete_tracks.values_mut() {
            t.hysteresis_high_latched = false;
        }
        if dur_ms <= GEOM_EPS {
            self.active_transition = None;
            self.commit_target_immediately(&dst_w)?;
            self.telemetry.total_transitions_completed += 1;
            return Ok(tid);
        }
        self.active_transition = Some(ActiveTransition {
            transition_id: tid,
            source_weights: src_w,
            target_weights: dst_w,
            source_values: src_v,
            target_values: dst_v,
            duration_ms: dur_ms,
            elapsed_ms: 0.0,
            curve,
            interrupt_count: interrupts,
        });
        self.phase = TransitionPhase::Running;
        Ok(tid)
    }

    fn commit_target_immediately(
        &mut self,
        dst_w: &SceneWeightVector,
    ) -> Result<(), SnapshotMorphError> {
        let vals = self.interpolate_values_from_weights(dst_w)?;
        for (&pid, val) in &vals {
            if let Some(t) = self.discrete_tracks.get_mut(&pid)
                && t.current_value != *val
            {
                t.current_value = val.clone();
                t.last_switch_time_ms = self.clock_ms;
                t.hysteresis_high_latched = true;
                self.telemetry.total_discrete_switches += 1;
            }
        }
        self.current_weights = Some(dst_w.clone());
        self.current_values = vals;
        self.phase = TransitionPhase::Settled;
        Ok(())
    }

    fn resolve_active_weights(&self) -> Result<SceneWeightVector, SnapshotMorphError> {
        if let Some(ref w) = self.current_weights {
            return Ok(w.clone());
        }
        let (&sid, _) = self
            .scenes
            .iter()
            .next()
            .ok_or(SnapshotMorphError::EmptySceneSet)?;
        SceneWeightVector::single(sid)
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_transition_id;
        self.next_transition_id = self.next_transition_id.saturating_add(1);
        id
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for (&pid, val) in &self.current_values {
            h = fnv_mix(h, u64::from(pid.0));
            let bits = match val {
                ParameterValue::Continuous(v) => {
                    if v.is_finite() {
                        v.to_bits()
                    } else {
                        0xdead
                    }
                }
                ParameterValue::Discrete(d) => *d as u64,
                ParameterValue::Stepped(s) => *s as u64,
                ParameterValue::Toggle(b) => u64::from(*b),
            };
            h = fnv_mix(h, bits);
        }
        h
    }
}

fn fnv_mix(mut state: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        state ^= u64::from(b);
        state = state.wrapping_mul(0x100000001b3);
    }
    state
}

#[cfg(test)]
mod tests;
