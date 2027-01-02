use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TouchSurfaceKind {
    RibbonHorizontal,
    RibbonVertical,
    XyPad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AxisId {
    X,
    Y,
}

impl AxisId {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X => "X 轴",
            Self::Y => "Y 轴",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadzoneShape {
    PerAxis,
    Radial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpringReturnMode {
    HoldLast,
    ReturnToCenter,
    SnapImmediate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpringDampingRegime {
    Underdamped,
    CriticallyDamped,
    Overdamped,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MappingCurve {
    Linear,
    Exponential { exponent: f64 },
    Logarithmic { base: f64 },
    SCurve { steepness: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisSpringConfig {
    pub mode: SpringReturnMode,
    pub rest_normalized: f64,
    pub stiffness_omega: f64,
    pub damping_ratio: f64,
    pub settle_pos_eps: f64,
    pub settle_vel_eps: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualAxisDeadzoneConfig {
    pub shape: DeadzoneShape,
    pub inner_x: f64,
    pub outer_x: f64,
    pub inner_y: f64,
    pub outer_y: f64,
    pub radial_inner: f64,
    pub radial_outer: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualAxisSpec {
    pub surface: TouchSurfaceKind,
    pub deadzone: DualAxisDeadzoneConfig,
    pub spring_x: AxisSpringConfig,
    pub spring_y: AxisSpringConfig,
    pub hysteresis_margin: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawTouchPoint {
    pub x: f64,
    pub y: f64,
    pub pressure: f64,
    pub touching: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessedAxisState {
    pub position: f64,
    pub velocity: f64,
    pub in_deadzone: bool,
    pub settled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessedTouchState {
    pub x: ProcessedAxisState,
    pub y: ProcessedAxisState,
    pub pressure: f64,
    pub touching: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamMappingTarget {
    pub param_id: String,
    pub min_value: f64,
    pub max_value: f64,
    pub invert: bool,
    pub curve: MappingCurve,
    pub bipolar: bool,
    pub source_weight_x: f64,
    pub source_weight_y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualParamMapSpec {
    pub bindings: BTreeMap<String, ParamMappingTarget>,
    pub clamp_output: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringDampingReport {
    pub axis: AxisId,
    pub regime: SpringDampingRegime,
    pub damping_ratio: f64,
    pub natural_omega: f64,
    pub estimated_overshoot_pct: f64,
    pub estimated_settle_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DualAxisError {
    InvalidCoordinate { axis: &'static str, detail: String },
    InvalidDeadzone { detail: String },
    InvalidSpringConfig { axis: &'static str, detail: String },
    InvalidTimeStep { detail: String },
    InvalidMappingConfig { param_id: String, detail: String },
    EmptyParamId,
    MismatchedBindingKey { key: String, param_id: String },
}

impl fmt::Display for DualAxisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate { axis, detail } => {
                write!(f, "{axis}坐标非法：{detail}")
            }
            Self::InvalidDeadzone { detail } => {
                write!(f, "死区配置非法：{detail}")
            }
            Self::InvalidSpringConfig { axis, detail } => {
                write!(f, "{axis}回中弹簧配置非法：{detail}")
            }
            Self::InvalidTimeStep { detail } => {
                write!(f, "时间步长非法：{detail}")
            }
            Self::InvalidMappingConfig { param_id, detail } => {
                write!(f, "参数映射[{param_id}]配置非法：{detail}")
            }
            Self::EmptyParamId => write!(f, "参数标识不能为空"),
            Self::MismatchedBindingKey { key, param_id } => {
                write!(f, "映射键[{key}]与目标参数标识[{param_id}]不一致")
            }
        }
    }
}

impl std::error::Error for DualAxisError {}

pub fn default_xy_pad_spec() -> DualAxisSpec {
    DualAxisSpec {
        surface: TouchSurfaceKind::XyPad,
        deadzone: DualAxisDeadzoneConfig {
            shape: DeadzoneShape::Radial,
            inner_x: 0.05,
            outer_x: 0.98,
            inner_y: 0.05,
            outer_y: 0.98,
            radial_inner: 0.06,
            radial_outer: 0.98,
        },
        spring_x: AxisSpringConfig {
            mode: SpringReturnMode::ReturnToCenter,
            rest_normalized: 0.0,
            stiffness_omega: 18.0,
            damping_ratio: 1.0,
            settle_pos_eps: 0.001,
            settle_vel_eps: 0.002,
        },
        spring_y: AxisSpringConfig {
            mode: SpringReturnMode::ReturnToCenter,
            rest_normalized: 0.0,
            stiffness_omega: 18.0,
            damping_ratio: 1.0,
            settle_pos_eps: 0.001,
            settle_vel_eps: 0.002,
        },
        hysteresis_margin: 0.015,
    }
}

pub fn default_ribbon_spec(horizontal: bool) -> DualAxisSpec {
    let surface = if horizontal {
        TouchSurfaceKind::RibbonHorizontal
    } else {
        TouchSurfaceKind::RibbonVertical
    };
    DualAxisSpec {
        surface,
        deadzone: DualAxisDeadzoneConfig {
            shape: DeadzoneShape::PerAxis,
            inner_x: 0.04,
            outer_x: 0.98,
            inner_y: 0.04,
            outer_y: 0.98,
            radial_inner: 0.04,
            radial_outer: 0.98,
        },
        spring_x: AxisSpringConfig {
            mode: if horizontal {
                SpringReturnMode::ReturnToCenter
            } else {
                SpringReturnMode::HoldLast
            },
            rest_normalized: 0.0,
            stiffness_omega: 22.0,
            damping_ratio: 1.0,
            settle_pos_eps: 0.001,
            settle_vel_eps: 0.002,
        },
        spring_y: AxisSpringConfig {
            mode: if horizontal {
                SpringReturnMode::HoldLast
            } else {
                SpringReturnMode::ReturnToCenter
            },
            rest_normalized: 0.0,
            stiffness_omega: 22.0,
            damping_ratio: 1.0,
            settle_pos_eps: 0.001,
            settle_vel_eps: 0.002,
        },
        hysteresis_margin: 0.01,
    }
}

fn validate_spring_axis(axis: AxisId, cfg: &AxisSpringConfig) -> Result<(), DualAxisError> {
    let label = axis.label_zh();
    if !cfg.rest_normalized.is_finite() || !(-1.0..=1.0).contains(&cfg.rest_normalized) {
        return Err(DualAxisError::InvalidSpringConfig {
            axis: label,
            detail: String::from("静止位置必须位于 -1.0 到 1.0 之间"),
        });
    }
    if !cfg.stiffness_omega.is_finite() || cfg.stiffness_omega <= 0.0 {
        return Err(DualAxisError::InvalidSpringConfig {
            axis: label,
            detail: String::from("固有角频率必须为大于 0 的有限值"),
        });
    }
    if !cfg.damping_ratio.is_finite() || cfg.damping_ratio < 0.0 {
        return Err(DualAxisError::InvalidSpringConfig {
            axis: label,
            detail: String::from("阻尼比必须为非负有限值"),
        });
    }
    if !cfg.settle_pos_eps.is_finite() || cfg.settle_pos_eps <= 0.0 {
        return Err(DualAxisError::InvalidSpringConfig {
            axis: label,
            detail: String::from("位置收敛阈值必须为大于 0 的有限值"),
        });
    }
    if !cfg.settle_vel_eps.is_finite() || cfg.settle_vel_eps <= 0.0 {
        return Err(DualAxisError::InvalidSpringConfig {
            axis: label,
            detail: String::from("速度收敛阈值必须为大于 0 的有限值"),
        });
    }
    Ok(())
}

fn validate_deadzone_pair(inner: f64, outer: f64, label: &str) -> Result<(), DualAxisError> {
    if !inner.is_finite() || !outer.is_finite() {
        return Err(DualAxisError::InvalidDeadzone {
            detail: format!("{label}阈值必须为有限数值"),
        });
    }
    if !(0.0..0.9).contains(&inner) {
        return Err(DualAxisError::InvalidDeadzone {
            detail: format!("{label}内死区必须位于 [0.0, 0.9) 范围内"),
        });
    }
    if outer <= inner || outer > 1.0 {
        return Err(DualAxisError::InvalidDeadzone {
            detail: format!("{label}外饱和边界必须大于内死区且不超过 1.0"),
        });
    }
    Ok(())
}

pub fn validate_dual_axis_spec(spec: &DualAxisSpec) -> Result<(), DualAxisError> {
    validate_deadzone_pair(spec.deadzone.inner_x, spec.deadzone.outer_x, "X 轴")?;
    validate_deadzone_pair(spec.deadzone.inner_y, spec.deadzone.outer_y, "Y 轴")?;
    validate_deadzone_pair(
        spec.deadzone.radial_inner,
        spec.deadzone.radial_outer,
        "径向",
    )?;
    if !spec.hysteresis_margin.is_finite() || !(0.0..=0.2).contains(&spec.hysteresis_margin) {
        return Err(DualAxisError::InvalidDeadzone {
            detail: String::from("迟滞回差必须位于 [0.0, 0.2] 范围内"),
        });
    }
    validate_spring_axis(AxisId::X, &spec.spring_x)?;
    validate_spring_axis(AxisId::Y, &spec.spring_y)?;
    Ok(())
}

pub fn validate_dual_param_map(map: &DualParamMapSpec) -> Result<(), DualAxisError> {
    for (key, target) in &map.bindings {
        if key.trim().is_empty() || target.param_id.trim().is_empty() {
            return Err(DualAxisError::EmptyParamId);
        }
        if key != &target.param_id {
            return Err(DualAxisError::MismatchedBindingKey {
                key: key.clone(),
                param_id: target.param_id.clone(),
            });
        }
        if !target.min_value.is_finite() || !target.max_value.is_finite() {
            return Err(DualAxisError::InvalidMappingConfig {
                param_id: target.param_id.clone(),
                detail: String::from("最小值与最大值必须为有限数值"),
            });
        }
        if target.max_value < target.min_value {
            return Err(DualAxisError::InvalidMappingConfig {
                param_id: target.param_id.clone(),
                detail: String::from("最大值不能小于最小值"),
            });
        }
        if !target.source_weight_x.is_finite() || !target.source_weight_y.is_finite() {
            return Err(DualAxisError::InvalidMappingConfig {
                param_id: target.param_id.clone(),
                detail: String::from("双轴权重必须为有限数值"),
            });
        }
        let weight_sum = target.source_weight_x.abs() + target.source_weight_y.abs();
        if weight_sum <= 0.0 {
            return Err(DualAxisError::InvalidMappingConfig {
                param_id: target.param_id.clone(),
                detail: String::from("双轴权重绝对值之和必须大于 0"),
            });
        }
        match target.curve {
            MappingCurve::Linear => {}
            MappingCurve::Exponential { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    return Err(DualAxisError::InvalidMappingConfig {
                        param_id: target.param_id.clone(),
                        detail: String::from("指数曲线幂次必须为大于 0 的有限值"),
                    });
                }
            }
            MappingCurve::Logarithmic { base } => {
                if !base.is_finite() || base <= 1.0 {
                    return Err(DualAxisError::InvalidMappingConfig {
                        param_id: target.param_id.clone(),
                        detail: String::from("对数曲线底数必须大于 1.0"),
                    });
                }
            }
            MappingCurve::SCurve { steepness } => {
                if !steepness.is_finite() || steepness <= 0.0 {
                    return Err(DualAxisError::InvalidMappingConfig {
                        param_id: target.param_id.clone(),
                        detail: String::from("S 曲线陡度必须为大于 0 的有限值"),
                    });
                }
            }
        }
    }
    Ok(())
}

pub fn apply_axis_deadzone(
    raw: f64,
    inner: f64,
    outer: f64,
    prev_in_deadzone: bool,
    hysteresis: f64,
) -> (f64, bool) {
    let clamped = raw.clamp(-1.0, 1.0);
    let mag = clamped.abs();
    let effective_inner = if prev_in_deadzone {
        (inner + hysteresis).min(outer - 1e-6)
    } else {
        (inner - hysteresis).max(0.0)
    };
    if mag <= effective_inner {
        return (0.0, true);
    }
    if mag >= outer {
        return (clamped.signum(), false);
    }
    let span = outer - effective_inner;
    let scaled = ((mag - effective_inner) / span).clamp(0.0, 1.0);
    (scaled * clamped.signum(), false)
}

pub fn apply_dual_axis_deadzone(
    x: f64,
    y: f64,
    surface: TouchSurfaceKind,
    cfg: &DualAxisDeadzoneConfig,
    prev_in_x: bool,
    prev_in_y: bool,
    hysteresis: f64,
) -> Result<(f64, f64, bool, bool), DualAxisError> {
    if !x.is_finite() {
        return Err(DualAxisError::InvalidCoordinate {
            axis: "X 轴",
            detail: String::from("坐标不是有限数值"),
        });
    }
    if !y.is_finite() {
        return Err(DualAxisError::InvalidCoordinate {
            axis: "Y 轴",
            detail: String::from("坐标不是有限数值"),
        });
    }
    validate_deadzone_pair(cfg.inner_x, cfg.outer_x, "X 轴")?;
    validate_deadzone_pair(cfg.inner_y, cfg.outer_y, "Y 轴")?;
    validate_deadzone_pair(cfg.radial_inner, cfg.radial_outer, "径向")?;

    match surface {
        TouchSurfaceKind::RibbonHorizontal => {
            let (out_x, in_x) =
                apply_axis_deadzone(x, cfg.inner_x, cfg.outer_x, prev_in_x, hysteresis);
            Ok((out_x, 0.0, in_x, true))
        }
        TouchSurfaceKind::RibbonVertical => {
            let (out_y, in_y) =
                apply_axis_deadzone(y, cfg.inner_y, cfg.outer_y, prev_in_y, hysteresis);
            Ok((0.0, out_y, true, in_y))
        }
        TouchSurfaceKind::XyPad => match cfg.shape {
            DeadzoneShape::PerAxis => {
                let (out_x, in_x) =
                    apply_axis_deadzone(x, cfg.inner_x, cfg.outer_x, prev_in_x, hysteresis);
                let (out_y, in_y) =
                    apply_axis_deadzone(y, cfg.inner_y, cfg.outer_y, prev_in_y, hysteresis);
                Ok((out_x, out_y, in_x, in_y))
            }
            DeadzoneShape::Radial => {
                let cx = x.clamp(-1.0, 1.0);
                let cy = y.clamp(-1.0, 1.0);
                let r = (cx * cx + cy * cy).sqrt();
                let prev_in = prev_in_x && prev_in_y;
                let effective_inner = if prev_in {
                    (cfg.radial_inner + hysteresis).min(cfg.radial_outer - 1e-6)
                } else {
                    (cfg.radial_inner - hysteresis).max(0.0)
                };
                if r <= effective_inner || r <= 1e-12 {
                    return Ok((0.0, 0.0, true, true));
                }
                let scaled_r = if r >= cfg.radial_outer {
                    1.0
                } else {
                    ((r - effective_inner) / (cfg.radial_outer - effective_inner)).clamp(0.0, 1.0)
                };
                let factor = scaled_r / r;
                Ok((
                    (cx * factor).clamp(-1.0, 1.0),
                    (cy * factor).clamp(-1.0, 1.0),
                    false,
                    false,
                ))
            }
        },
    }
}

pub fn classify_damping_regime(damping_ratio: f64) -> SpringDampingRegime {
    if (damping_ratio - 1.0).abs() <= 0.02 {
        SpringDampingRegime::CriticallyDamped
    } else if damping_ratio < 1.0 {
        SpringDampingRegime::Underdamped
    } else {
        SpringDampingRegime::Overdamped
    }
}

pub fn analyze_spring_damping(
    axis: AxisId,
    cfg: &AxisSpringConfig,
) -> Result<SpringDampingReport, DualAxisError> {
    validate_spring_axis(axis, cfg)?;
    let z = cfg.damping_ratio;
    let w = cfg.stiffness_omega;
    let regime = classify_damping_regime(z);
    let overshoot = if z < 1.0 && z > 0.0 {
        let denom = (1.0 - z * z).sqrt();
        100.0 * (-core::f64::consts::PI * z / denom).exp()
    } else if z == 0.0 {
        100.0
    } else {
        0.0
    };
    let settle_sec = if z == 0.0 {
        f64::INFINITY
    } else if z < 1.0 {
        4.6 / (z * w)
    } else {
        let slow_pole = w * (z - (z * z - 1.0).max(0.0).sqrt());
        if slow_pole > 1e-9 {
            4.6 / slow_pole
        } else {
            f64::INFINITY
        }
    };
    Ok(SpringDampingReport {
        axis,
        regime,
        damping_ratio: z,
        natural_omega: w,
        estimated_overshoot_pct: overshoot,
        estimated_settle_ms: settle_sec * 1000.0,
    })
}

pub fn step_spring_axis(
    state: &ProcessedAxisState,
    cfg: &AxisSpringConfig,
    dt_sec: f64,
) -> Result<ProcessedAxisState, DualAxisError> {
    if !dt_sec.is_finite() || dt_sec < 0.0 || dt_sec > 1.0 {
        return Err(DualAxisError::InvalidTimeStep {
            detail: String::from("时间步长必须位于 [0.0, 1.0] 秒范围内"),
        });
    }
    match cfg.mode {
        SpringReturnMode::HoldLast => Ok(ProcessedAxisState {
            position: state.position.clamp(-1.0, 1.0),
            velocity: 0.0,
            in_deadzone: state.in_deadzone,
            settled: true,
        }),
        SpringReturnMode::SnapImmediate => Ok(ProcessedAxisState {
            position: cfg.rest_normalized,
            velocity: 0.0,
            in_deadzone: true,
            settled: true,
        }),
        SpringReturnMode::ReturnToCenter => {
            if dt_sec == 0.0 {
                let err = (state.position - cfg.rest_normalized).abs();
                let settled =
                    err <= cfg.settle_pos_eps && state.velocity.abs() <= cfg.settle_vel_eps;
                return Ok(ProcessedAxisState {
                    position: state.position,
                    velocity: state.velocity,
                    in_deadzone: err <= cfg.settle_pos_eps,
                    settled,
                });
            }
            let max_substep = 0.002_f64;
            let steps = ((dt_sec / max_substep).ceil() as usize).max(1);
            let h = dt_sec / (steps as f64);
            let w = cfg.stiffness_omega;
            let z = cfg.damping_ratio;
            let target = cfg.rest_normalized;
            let mut pos = state.position;
            let mut vel = state.velocity;

            for _ in 0..steps {
                let accel = -2.0 * z * w * vel - w * w * (pos - target);
                vel += accel * h;
                pos += vel * h;
            }
            pos = pos.clamp(-1.0, 1.0);
            let err = (pos - target).abs();
            if err <= cfg.settle_pos_eps && vel.abs() <= cfg.settle_vel_eps {
                Ok(ProcessedAxisState {
                    position: target,
                    velocity: 0.0,
                    in_deadzone: true,
                    settled: true,
                })
            } else {
                Ok(ProcessedAxisState {
                    position: pos,
                    velocity: vel,
                    in_deadzone: err <= cfg.settle_pos_eps,
                    settled: false,
                })
            }
        }
    }
}

pub fn evaluate_curve(t: f64, curve: MappingCurve) -> Result<f64, DualAxisError> {
    if !t.is_finite() {
        return Err(DualAxisError::InvalidCoordinate {
            axis: "映射输入",
            detail: String::from("输入不是有限数值"),
        });
    }
    let u = t.clamp(0.0, 1.0);
    let out = match curve {
        MappingCurve::Linear => u,
        MappingCurve::Exponential { exponent } => {
            if !exponent.is_finite() || exponent <= 0.0 {
                return Err(DualAxisError::InvalidMappingConfig {
                    param_id: String::from("curve"),
                    detail: String::from("指数曲线幂次必须为大于 0 的有限值"),
                });
            }
            u.powf(exponent)
        }
        MappingCurve::Logarithmic { base } => {
            if !base.is_finite() || base <= 1.0 {
                return Err(DualAxisError::InvalidMappingConfig {
                    param_id: String::from("curve"),
                    detail: String::from("对数曲线底数必须大于 1.0"),
                });
            }
            ((1.0 + (base - 1.0) * u).ln()) / base.ln()
        }
        MappingCurve::SCurve { steepness } => {
            if !steepness.is_finite() || steepness <= 0.0 {
                return Err(DualAxisError::InvalidMappingConfig {
                    param_id: String::from("curve"),
                    detail: String::from("S 曲线陡度必须为大于 0 的有限值"),
                });
            }
            let raw = 1.0 / (1.0 + (-steepness * (u - 0.5)).exp());
            let low = 1.0 / (1.0 + (steepness * 0.5).exp());
            let high = 1.0 - low;
            ((raw - low) / (high - low)).clamp(0.0, 1.0)
        }
    };
    Ok(out.clamp(0.0, 1.0))
}

pub fn evaluate_dual_param_map(
    x: f64,
    y: f64,
    map: &DualParamMapSpec,
) -> Result<BTreeMap<String, f64>, DualAxisError> {
    if !x.is_finite() {
        return Err(DualAxisError::InvalidCoordinate {
            axis: "X 轴",
            detail: String::from("坐标不是有限数值"),
        });
    }
    if !y.is_finite() {
        return Err(DualAxisError::InvalidCoordinate {
            axis: "Y 轴",
            detail: String::from("坐标不是有限数值"),
        });
    }
    validate_dual_param_map(map)?;

    let mut out = BTreeMap::new();
    for (key, target) in &map.bindings {
        let norm_weight = target.source_weight_x.abs() + target.source_weight_y.abs();
        let combined = ((x * target.source_weight_x + y * target.source_weight_y) / norm_weight)
            .clamp(-1.0, 1.0);
        let mapped_unit = if target.bipolar {
            let sign = combined.signum();
            let mag = evaluate_curve(combined.abs(), target.curve)?;
            0.5 + 0.5 * sign * mag
        } else {
            let unipolar = 0.5 * (combined + 1.0);
            evaluate_curve(unipolar, target.curve)?
        };
        let shaped = if target.invert {
            1.0 - mapped_unit
        } else {
            mapped_unit
        };
        let raw_value = target.min_value + (target.max_value - target.min_value) * shaped;
        let final_value = if map.clamp_output {
            raw_value.clamp(target.min_value, target.max_value)
        } else {
            raw_value
        };
        out.insert(key.clone(), final_value);
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct DualAxisController {
    spec: DualAxisSpec,
    map: DualParamMapSpec,
    state: ProcessedTouchState,
}

impl DualAxisController {
    pub fn new(spec: DualAxisSpec, map: DualParamMapSpec) -> Result<Self, DualAxisError> {
        validate_dual_axis_spec(&spec)?;
        validate_dual_param_map(&map)?;
        let state = ProcessedTouchState {
            x: ProcessedAxisState {
                position: spec.spring_x.rest_normalized,
                velocity: 0.0,
                in_deadzone: true,
                settled: true,
            },
            y: ProcessedAxisState {
                position: spec.spring_y.rest_normalized,
                velocity: 0.0,
                in_deadzone: true,
                settled: true,
            },
            pressure: 0.0,
            touching: false,
        };
        Ok(Self { spec, map, state })
    }

    pub fn state(&self) -> &ProcessedTouchState {
        &self.state
    }

    pub fn active_bindings(&self) -> BTreeSet<String> {
        self.map.bindings.keys().cloned().collect()
    }

    pub fn reset_to_rest(&mut self) {
        self.state = ProcessedTouchState {
            x: ProcessedAxisState {
                position: self.spec.spring_x.rest_normalized,
                velocity: 0.0,
                in_deadzone: true,
                settled: true,
            },
            y: ProcessedAxisState {
                position: self.spec.spring_y.rest_normalized,
                velocity: 0.0,
                in_deadzone: true,
                settled: true,
            },
            pressure: 0.0,
            touching: false,
        };
    }

    pub fn update(
        &mut self,
        input: RawTouchPoint,
        dt_sec: f64,
    ) -> Result<BTreeMap<String, f64>, DualAxisError> {
        if !input.pressure.is_finite() || !(0.0..=1.0).contains(&input.pressure) {
            return Err(DualAxisError::InvalidCoordinate {
                axis: "压感",
                detail: String::from("压感必须位于 [0.0, 1.0] 范围内"),
            });
        }
        if !dt_sec.is_finite() || dt_sec < 0.0 || dt_sec > 1.0 {
            return Err(DualAxisError::InvalidTimeStep {
                detail: String::from("时间步长必须位于 [0.0, 1.0] 秒范围内"),
            });
        }
        if input.touching {
            let (nx, ny, in_x, in_y) = apply_dual_axis_deadzone(
                input.x,
                input.y,
                self.spec.surface,
                &self.spec.deadzone,
                self.state.x.in_deadzone,
                self.state.y.in_deadzone,
                self.spec.hysteresis_margin,
            )?;
            let vx = if dt_sec > 0.0 {
                (nx - self.state.x.position) / dt_sec
            } else {
                0.0
            };
            let vy = if dt_sec > 0.0 {
                (ny - self.state.y.position) / dt_sec
            } else {
                0.0
            };
            self.state = ProcessedTouchState {
                x: ProcessedAxisState {
                    position: nx,
                    velocity: vx,
                    in_deadzone: in_x,
                    settled: false,
                },
                y: ProcessedAxisState {
                    position: ny,
                    velocity: vy,
                    in_deadzone: in_y,
                    settled: false,
                },
                pressure: input.pressure,
                touching: true,
            };
        } else {
            let next_x = step_spring_axis(&self.state.x, &self.spec.spring_x, dt_sec)?;
            let next_y = step_spring_axis(&self.state.y, &self.spec.spring_y, dt_sec)?;
            self.state = ProcessedTouchState {
                x: next_x,
                y: next_y,
                pressure: 0.0,
                touching: false,
            };
        }
        evaluate_dual_param_map(self.state.x.position, self.state.y.position, &self.map)
    }
}

#[cfg(test)]
mod tests;
