use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TempoRampId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoMonotonicityPolicy {
    TimeAxisOnly,
    StrictTimeAndTempoMonotonic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleSnapPolicy {
    NearestSample,
    FloorSample,
    CeilSample,
    BlockAligned { block_size_samples: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRampSpecConfig {
    pub ppq: u32,
    pub sample_rate_hz: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub quadrature_panels: usize,
    pub max_integration_error_samples: f64,
    pub max_sample_drift_tolerance: f64,
    pub max_roundtrip_tick_error: f64,
    pub max_segment_count: usize,
    pub monotonicity_policy: TempoMonotonicityPolicy,
    pub snap_policy: SampleSnapPolicy,
}

impl Default for TempoRampSpecConfig {
    fn default() -> Self {
        Self {
            ppq: 960,
            sample_rate_hz: 48_000,
            min_bpm: 20.0,
            max_bpm: 999.0,
            quadrature_panels: 64,
            max_integration_error_samples: 0.01,
            max_sample_drift_tolerance: 0.5,
            max_roundtrip_tick_error: 0.01,
            max_segment_count: 4_096,
            monotonicity_policy: TempoMonotonicityPolicy::TimeAxisOnly,
            snap_policy: SampleSnapPolicy::NearestSample,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BezierTempoRampSegment {
    pub id: TempoRampId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub ctrl1_x: f64,
    pub ctrl1_bpm: f64,
    pub ctrl2_x: f64,
    pub ctrl2_bpm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BezierExtremaReport {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_u: f64,
    pub max_u: f64,
    pub has_interior_extremum: bool,
    pub exceeds_endpoint_envelope: bool,
    pub exceeds_config_bounds: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClampedRampResult {
    pub segment: BezierTempoRampSegment,
    pub was_clamped: bool,
    pub before_extrema: BezierExtremaReport,
    pub after_extrema: BezierExtremaReport,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentIntegrationReport {
    pub id: TempoRampId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub duration_seconds: f64,
    pub exact_duration_samples: f64,
    pub start_sample_exact: f64,
    pub end_sample_exact: f64,
    pub snapped_start_sample: u64,
    pub snapped_end_sample: u64,
    pub boundary_drift_samples: f64,
    pub quadrature_error_samples: f64,
    pub extrema: BezierExtremaReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampTrackAuditReport {
    pub segment_count: usize,
    pub total_ticks: u64,
    pub total_duration_seconds: f64,
    pub total_exact_samples: f64,
    pub total_snapped_samples: u64,
    pub max_quadrature_error_samples: f64,
    pub max_boundary_drift_samples: f64,
    pub segment_reports: BTreeMap<TempoRampId, SegmentIntegrationReport>,
    pub clamped_ids: BTreeSet<TempoRampId>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TempoRampSpecError {
    InvalidConfig(String),
    DuplicateSegmentId {
        id: TempoRampId,
    },
    EmptyTrack,
    SegmentCountExceeded {
        actual: usize,
        limit: usize,
    },
    InvalidTickRange {
        id: TempoRampId,
        start_tick: u64,
        end_tick: u64,
    },
    NonFiniteParameter {
        id: TempoRampId,
        field: &'static str,
    },
    ControlPointXOutOfRange {
        id: TempoRampId,
        ctrl1_x: f64,
        ctrl2_x: f64,
    },
    TimeAxisNotMonotonic {
        id: TempoRampId,
        min_derivative: f64,
    },
    TempoNotMonotonic {
        id: TempoRampId,
        min_bpm: f64,
        max_bpm: f64,
    },
    BpmOutOfBounds {
        id: TempoRampId,
        value_bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    DiscontinuousTimeline {
        prev_id: TempoRampId,
        next_id: TempoRampId,
        expected_tick: u64,
        actual_tick: u64,
    },
    DiscontinuousTempoBoundary {
        prev_id: TempoRampId,
        next_id: TempoRampId,
        prev_end_bpm: f64,
        next_start_bpm: f64,
    },
    TickOutOfSegmentRange {
        id: TempoRampId,
        tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    NormalizedXOutOfRange {
        target_x: f64,
    },
    QuadratureErrorExceeded {
        id: TempoRampId,
        error_samples: f64,
        limit_samples: f64,
    },
    SampleDriftExceeded {
        id: TempoRampId,
        drift_samples: f64,
        limit_samples: f64,
    },
    InvalidSamplePosition {
        exact_sample: f64,
    },
    RoundtripErrorExceeded {
        id: TempoRampId,
        tick_error: f64,
        limit_ticks: f64,
    },
}

impl fmt::Display for TempoRampSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "变速斜坡校验配置无效：{}", msg),
            Self::DuplicateSegmentId { id } => write!(f, "变速斜坡分段编号重复：{}", id.0),
            Self::EmptyTrack => write!(f, "变速斜坡轨道不能为空"),
            Self::SegmentCountExceeded { actual, limit } => {
                write!(
                    f,
                    "变速斜坡分段数量超出上限：当前 {}，上限 {}",
                    actual, limit
                )
            }
            Self::InvalidTickRange {
                id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "分段 {} 的刻点区间无效：起始 {} 必须严格小于结束 {}",
                id.0, start_tick, end_tick
            ),
            Self::NonFiniteParameter { id, field } => {
                write!(f, "分段 {} 包含非有限数值参数：{}", id.0, field)
            }
            Self::ControlPointXOutOfRange {
                id,
                ctrl1_x,
                ctrl2_x,
            } => write!(
                f,
                "分段 {} 的时间轴控制点越界：控制点一 {:.6}，控制点二 {:.6}，均须位于 [0.0, 1.0]",
                id.0, ctrl1_x, ctrl2_x
            ),
            Self::TimeAxisNotMonotonic { id, min_derivative } => write!(
                f,
                "分段 {} 的时间轴贝塞尔曲线不满足单调递增要求：最小导数为 {:.6}",
                id.0, min_derivative
            ),
            Self::TempoNotMonotonic {
                id,
                min_bpm,
                max_bpm,
            } => write!(
                f,
                "分段 {} 的速度曲线在严格单调策略下出现回折或越界极值：最小速度 {:.4}，最大速度 {:.4}",
                id.0, min_bpm, max_bpm
            ),
            Self::BpmOutOfBounds {
                id,
                value_bpm,
                min_bpm,
                max_bpm,
            } => write!(
                f,
                "分段 {} 的速度值 {:.4} 超出允许范围 [{:.4}, {:.4}]",
                id.0, value_bpm, min_bpm, max_bpm
            ),
            Self::DiscontinuousTimeline {
                prev_id,
                next_id,
                expected_tick,
                actual_tick,
            } => write!(
                f,
                "分段 {} 与分段 {} 的时间线不连续：期望起始刻点 {}，实际为 {}",
                prev_id.0, next_id.0, expected_tick, actual_tick
            ),
            Self::DiscontinuousTempoBoundary {
                prev_id,
                next_id,
                prev_end_bpm,
                next_start_bpm,
            } => write!(
                f,
                "分段 {} 结束速度 {:.4} 与分段 {} 起始速度 {:.4} 衔接不连续",
                prev_id.0, prev_end_bpm, next_id.0, next_start_bpm
            ),
            Self::TickOutOfSegmentRange {
                id,
                tick,
                start_tick,
                end_tick,
            } => write!(
                f,
                "查询刻点 {} 超出分段 {} 的范围 [{}, {}]",
                tick, id.0, start_tick, end_tick
            ),
            Self::NormalizedXOutOfRange { target_x } => {
                write!(f, "归一化时间位置 {:.6} 超出有效范围 [0.0, 1.0]", target_x)
            }
            Self::QuadratureErrorExceeded {
                id,
                error_samples,
                limit_samples,
            } => write!(
                f,
                "分段 {} 的采样积分误差超出阈值：误差 {:.6} 采样点，上限 {:.6} 采样点",
                id.0, error_samples, limit_samples
            ),
            Self::SampleDriftExceeded {
                id,
                drift_samples,
                limit_samples,
            } => write!(
                f,
                "分段 {} 的对齐采样漂移超出阈值：漂移 {:.6} 采样点，上限 {:.6} 采样点",
                id.0, drift_samples, limit_samples
            ),
            Self::InvalidSamplePosition { exact_sample } => {
                write!(f, "计算得到的采样位置无效：{:.6}", exact_sample)
            }
            Self::RoundtripErrorExceeded {
                id,
                tick_error,
                limit_ticks,
            } => write!(
                f,
                "分段 {} 的刻点与采样双向往返误差超限：误差 {:.6} 刻点，上限 {:.6} 刻点",
                id.0, tick_error, limit_ticks
            ),
        }
    }
}

impl std::error::Error for TempoRampSpecError {}

pub fn validate_config(config: &TempoRampSpecConfig) -> Result<(), TempoRampSpecError> {
    if config.ppq == 0 {
        return Err(TempoRampSpecError::InvalidConfig(
            "每四分音符刻点数必须大于零".to_string(),
        ));
    }
    if config.sample_rate_hz == 0 {
        return Err(TempoRampSpecError::InvalidConfig(
            "采样率必须大于零".to_string(),
        ));
    }
    if !config.min_bpm.is_finite()
        || !config.max_bpm.is_finite()
        || config.min_bpm <= 0.0
        || config.min_bpm >= config.max_bpm
    {
        return Err(TempoRampSpecError::InvalidConfig(
            "最小与最大速度边界必须为正有限值且最小速度小于最大速度".to_string(),
        ));
    }
    if config.quadrature_panels < 4 || config.quadrature_panels % 2 != 0 {
        return Err(TempoRampSpecError::InvalidConfig(
            "数值积分分段数必须为不小于 4 的偶数".to_string(),
        ));
    }
    if !config.max_integration_error_samples.is_finite()
        || config.max_integration_error_samples < 0.0
    {
        return Err(TempoRampSpecError::InvalidConfig(
            "最大积分误差容限必须为非负有限值".to_string(),
        ));
    }
    if !config.max_sample_drift_tolerance.is_finite() || config.max_sample_drift_tolerance < 0.0 {
        return Err(TempoRampSpecError::InvalidConfig(
            "最大采样漂移容限必须为非负有限值".to_string(),
        ));
    }
    if !config.max_roundtrip_tick_error.is_finite() || config.max_roundtrip_tick_error < 0.0 {
        return Err(TempoRampSpecError::InvalidConfig(
            "双向往返刻点误差容限必须为非负有限值".to_string(),
        ));
    }
    if config.max_segment_count == 0 {
        return Err(TempoRampSpecError::InvalidConfig(
            "最大分段数量上限必须大于零".to_string(),
        ));
    }
    if let SampleSnapPolicy::BlockAligned { block_size_samples } = config.snap_policy
        && block_size_samples == 0
    {
        return Err(TempoRampSpecError::InvalidConfig(
            "块对齐采样大小必须大于零".to_string(),
        ));
    }
    Ok(())
}

fn validate_segment_basics(segment: &BezierTempoRampSegment) -> Result<(), TempoRampSpecError> {
    if segment.start_tick >= segment.end_tick {
        return Err(TempoRampSpecError::InvalidTickRange {
            id: segment.id,
            start_tick: segment.start_tick,
            end_tick: segment.end_tick,
        });
    }
    let checks: [(&'static str, f64); 6] = [
        ("起始速度", segment.start_bpm),
        ("结束速度", segment.end_bpm),
        ("控制点一时间", segment.ctrl1_x),
        ("控制点一速度", segment.ctrl1_bpm),
        ("控制点二时间", segment.ctrl2_x),
        ("控制点二速度", segment.ctrl2_bpm),
    ];
    for (field, value) in checks {
        if !value.is_finite() {
            return Err(TempoRampSpecError::NonFiniteParameter {
                id: segment.id,
                field,
            });
        }
    }
    if segment.ctrl1_x < 0.0
        || segment.ctrl1_x > 1.0
        || segment.ctrl2_x < 0.0
        || segment.ctrl2_x > 1.0
    {
        return Err(TempoRampSpecError::ControlPointXOutOfRange {
            id: segment.id,
            ctrl1_x: segment.ctrl1_x,
            ctrl2_x: segment.ctrl2_x,
        });
    }
    Ok(())
}

pub fn evaluate_bezier_x(ctrl1_x: f64, ctrl2_x: f64, u: f64) -> f64 {
    let one_minus_u = 1.0 - u;
    3.0 * one_minus_u * one_minus_u * u * ctrl1_x + 3.0 * one_minus_u * u * u * ctrl2_x + u * u * u
}

pub fn evaluate_bezier_x_deriv(ctrl1_x: f64, ctrl2_x: f64, u: f64) -> f64 {
    let one_minus_u = 1.0 - u;
    3.0 * one_minus_u * one_minus_u * ctrl1_x
        + 6.0 * one_minus_u * u * (ctrl2_x - ctrl1_x)
        + 3.0 * u * u * (1.0 - ctrl2_x)
}

pub fn evaluate_bezier_bpm(segment: &BezierTempoRampSegment, u: f64) -> f64 {
    let one_minus_u = 1.0 - u;
    let one_minus_u2 = one_minus_u * one_minus_u;
    let u2 = u * u;
    one_minus_u2 * one_minus_u * segment.start_bpm
        + 3.0 * one_minus_u2 * u * segment.ctrl1_bpm
        + 3.0 * one_minus_u * u2 * segment.ctrl2_bpm
        + u2 * u * segment.end_bpm
}

pub fn evaluate_bezier_bpm_deriv(segment: &BezierTempoRampSegment, u: f64) -> f64 {
    let one_minus_u = 1.0 - u;
    3.0 * one_minus_u * one_minus_u * (segment.ctrl1_bpm - segment.start_bpm)
        + 6.0 * one_minus_u * u * (segment.ctrl2_bpm - segment.ctrl1_bpm)
        + 3.0 * u * u * (segment.end_bpm - segment.ctrl2_bpm)
}

fn minimum_x_derivative(ctrl1_x: f64, ctrl2_x: f64) -> f64 {
    let a = 3.0 * (1.0 - 3.0 * ctrl2_x + 3.0 * ctrl1_x);
    let b = 6.0 * (ctrl2_x - 2.0 * ctrl1_x);
    let mut min_deriv = evaluate_bezier_x_deriv(ctrl1_x, ctrl2_x, 0.0)
        .min(evaluate_bezier_x_deriv(ctrl1_x, ctrl2_x, 1.0));
    if a.abs() > 1e-12 {
        let vertex = -b / (2.0 * a);
        if vertex > 0.0 && vertex < 1.0 {
            let v_deriv = evaluate_bezier_x_deriv(ctrl1_x, ctrl2_x, vertex);
            if v_deriv < min_deriv {
                min_deriv = v_deriv;
            }
        }
    }
    min_deriv
}

fn interior_quadratic_roots(a: f64, b: f64, c: f64) -> Vec<f64> {
    let mut roots = Vec::new();
    let eps = 1e-12;
    if a.abs() <= eps {
        if b.abs() > eps {
            let u = -c / b;
            if u > eps && u < 1.0 - eps {
                roots.push(u);
            }
        }
        return roots;
    }
    let disc = b * b - 4.0 * a * c;
    if disc < -eps {
        return roots;
    }
    let sqrt_disc = disc.max(0.0).sqrt();
    let r1 = (-b - sqrt_disc) / (2.0 * a);
    let r2 = (-b + sqrt_disc) / (2.0 * a);
    if r1 > eps && r1 < 1.0 - eps {
        roots.push(r1);
    }
    if r2 > eps && r2 < 1.0 - eps && (r2 - r1).abs() > eps {
        roots.push(r2);
    }
    roots
}

pub fn analyze_bezier_extrema(
    segment: &BezierTempoRampSegment,
    config: &TempoRampSpecConfig,
) -> Result<BezierExtremaReport, TempoRampSpecError> {
    validate_config(config)?;
    validate_segment_basics(segment)?;

    let a = 3.0
        * (segment.end_bpm - 3.0 * segment.ctrl2_bpm + 3.0 * segment.ctrl1_bpm - segment.start_bpm);
    let b = 6.0 * (segment.ctrl2_bpm - 2.0 * segment.ctrl1_bpm + segment.start_bpm);
    let c = 3.0 * (segment.ctrl1_bpm - segment.start_bpm);
    let interior_roots = interior_quadratic_roots(a, b, c);

    let mut min_bpm = segment.start_bpm;
    let mut min_u = 0.0;
    let mut max_bpm = segment.start_bpm;
    let mut max_u = 0.0;

    let mut candidates = vec![(0.0, segment.start_bpm), (1.0, segment.end_bpm)];
    for u in &interior_roots {
        candidates.push((*u, evaluate_bezier_bpm(segment, *u)));
    }
    for (u, bpm) in candidates {
        if bpm < min_bpm {
            min_bpm = bpm;
            min_u = u;
        }
        if bpm > max_bpm {
            max_bpm = bpm;
            max_u = u;
        }
    }

    let endpoint_low = segment.start_bpm.min(segment.end_bpm);
    let endpoint_high = segment.start_bpm.max(segment.end_bpm);
    let tol = 1e-9;
    let exceeds_endpoint_envelope = min_bpm < endpoint_low - tol || max_bpm > endpoint_high + tol;
    let exceeds_config_bounds = min_bpm < config.min_bpm - tol || max_bpm > config.max_bpm + tol;

    Ok(BezierExtremaReport {
        min_bpm,
        max_bpm,
        min_u,
        max_u,
        has_interior_extremum: !interior_roots.is_empty(),
        exceeds_endpoint_envelope,
        exceeds_config_bounds,
    })
}

pub fn validate_segment_monotonicity(
    segment: &BezierTempoRampSegment,
    config: &TempoRampSpecConfig,
) -> Result<BezierExtremaReport, TempoRampSpecError> {
    let extrema = analyze_bezier_extrema(segment, config)?;

    let min_dx = minimum_x_derivative(segment.ctrl1_x, segment.ctrl2_x);
    if min_dx <= 1e-12 {
        return Err(TempoRampSpecError::TimeAxisNotMonotonic {
            id: segment.id,
            min_derivative: min_dx,
        });
    }

    if extrema.min_bpm < config.min_bpm - 1e-9 {
        return Err(TempoRampSpecError::BpmOutOfBounds {
            id: segment.id,
            value_bpm: extrema.min_bpm,
            min_bpm: config.min_bpm,
            max_bpm: config.max_bpm,
        });
    }
    if extrema.max_bpm > config.max_bpm + 1e-9 {
        return Err(TempoRampSpecError::BpmOutOfBounds {
            id: segment.id,
            value_bpm: extrema.max_bpm,
            min_bpm: config.min_bpm,
            max_bpm: config.max_bpm,
        });
    }

    if config.monotonicity_policy == TempoMonotonicityPolicy::StrictTimeAndTempoMonotonic {
        let delta = segment.end_bpm - segment.start_bpm;
        let eps = 1e-9;
        let mut strict_ok = !extrema.exceeds_endpoint_envelope;
        if strict_ok {
            let sample_points = [0.0, 0.25, 0.5, 0.75, 1.0];
            for u in sample_points {
                let d = evaluate_bezier_bpm_deriv(segment, u);
                if delta > eps && d < -eps {
                    strict_ok = false;
                } else if delta < -eps && d > eps {
                    strict_ok = false;
                } else if delta.abs() <= eps && d.abs() > eps {
                    strict_ok = false;
                }
            }
        }
        if !strict_ok {
            return Err(TempoRampSpecError::TempoNotMonotonic {
                id: segment.id,
                min_bpm: extrema.min_bpm,
                max_bpm: extrema.max_bpm,
            });
        }
    }

    Ok(extrema)
}

pub fn clamp_ramp_extrema(
    segment: &BezierTempoRampSegment,
    config: &TempoRampSpecConfig,
) -> Result<ClampedRampResult, TempoRampSpecError> {
    let before_extrema = analyze_bezier_extrema(segment, config)?;

    let mut clamped = *segment;
    clamped.start_bpm = clamped.start_bpm.clamp(config.min_bpm, config.max_bpm);
    clamped.end_bpm = clamped.end_bpm.clamp(config.min_bpm, config.max_bpm);

    let (low_bound, high_bound) = match config.monotonicity_policy {
        TempoMonotonicityPolicy::TimeAxisOnly => (config.min_bpm, config.max_bpm),
        TempoMonotonicityPolicy::StrictTimeAndTempoMonotonic => (
            clamped.start_bpm.min(clamped.end_bpm),
            clamped.start_bpm.max(clamped.end_bpm),
        ),
    };

    clamped.ctrl1_bpm = clamped.ctrl1_bpm.clamp(low_bound, high_bound);
    clamped.ctrl2_bpm = clamped.ctrl2_bpm.clamp(low_bound, high_bound);

    if config.monotonicity_policy == TempoMonotonicityPolicy::StrictTimeAndTempoMonotonic {
        if clamped.end_bpm >= clamped.start_bpm && clamped.ctrl1_bpm > clamped.ctrl2_bpm {
            let mid = 0.5 * (clamped.ctrl1_bpm + clamped.ctrl2_bpm);
            clamped.ctrl1_bpm = mid;
            clamped.ctrl2_bpm = mid;
        } else if clamped.end_bpm < clamped.start_bpm && clamped.ctrl1_bpm < clamped.ctrl2_bpm {
            let mid = 0.5 * (clamped.ctrl1_bpm + clamped.ctrl2_bpm);
            clamped.ctrl1_bpm = mid;
            clamped.ctrl2_bpm = mid;
        }
    }

    let after_extrema = analyze_bezier_extrema(&clamped, config)?;
    let tol = 1e-12;
    let was_clamped = (clamped.start_bpm - segment.start_bpm).abs() > tol
        || (clamped.end_bpm - segment.end_bpm).abs() > tol
        || (clamped.ctrl1_bpm - segment.ctrl1_bpm).abs() > tol
        || (clamped.ctrl2_bpm - segment.ctrl2_bpm).abs() > tol;

    Ok(ClampedRampResult {
        segment: clamped,
        was_clamped,
        before_extrema,
        after_extrema,
    })
}

pub fn solve_u_for_normalized_x(
    ctrl1_x: f64,
    ctrl2_x: f64,
    target_x: f64,
) -> Result<f64, TempoRampSpecError> {
    if !target_x.is_finite() || target_x < 0.0 || target_x > 1.0 {
        return Err(TempoRampSpecError::NormalizedXOutOfRange { target_x });
    }
    if target_x == 0.0 {
        return Ok(0.0);
    }
    if target_x == 1.0 {
        return Ok(1.0);
    }

    let mut lo = 0.0;
    let mut hi = 1.0;
    let mut u = target_x;

    for _ in 0..32 {
        let x = evaluate_bezier_x(ctrl1_x, ctrl2_x, u);
        let diff = x - target_x;
        if diff.abs() <= 1e-12 {
            return Ok(u);
        }
        if diff < 0.0 {
            lo = u;
        } else {
            hi = u;
        }
        let dx = evaluate_bezier_x_deriv(ctrl1_x, ctrl2_x, u);
        if dx > 1e-9 {
            let next = u - diff / dx;
            if next > lo && next < hi {
                u = next;
                continue;
            }
        }
        u = 0.5 * (lo + hi);
    }

    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        let x = evaluate_bezier_x(ctrl1_x, ctrl2_x, mid);
        if (x - target_x).abs() <= 1e-12 {
            return Ok(mid);
        }
        if x < target_x {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    Ok(0.5 * (lo + hi))
}

pub fn evaluate_bpm_at_tick(
    segment: &BezierTempoRampSegment,
    tick: u64,
) -> Result<f64, TempoRampSpecError> {
    validate_segment_basics(segment)?;
    if tick < segment.start_tick || tick > segment.end_tick {
        return Err(TempoRampSpecError::TickOutOfSegmentRange {
            id: segment.id,
            tick,
            start_tick: segment.start_tick,
            end_tick: segment.end_tick,
        });
    }
    let span = (segment.end_tick - segment.start_tick) as f64;
    let target_x = (tick - segment.start_tick) as f64 / span;
    let u = solve_u_for_normalized_x(segment.ctrl1_x, segment.ctrl2_x, target_x)?;
    Ok(evaluate_bezier_bpm(segment, u))
}

fn simpson_integrate_u(
    segment: &BezierTempoRampSegment,
    u_start: f64,
    u_end: f64,
    panels: usize,
) -> f64 {
    if u_end <= u_start {
        return 0.0;
    }
    let n = if panels < 2 {
        2
    } else if panels % 2 == 1 {
        panels + 1
    } else {
        panels
    };
    let h = (u_end - u_start) / (n as f64);
    let mut sum = 0.0;
    for i in 0..=n {
        let u = u_start + (i as f64) * h;
        let dx = evaluate_bezier_x_deriv(segment.ctrl1_x, segment.ctrl2_x, u);
        let bpm = evaluate_bezier_bpm(segment, u);
        let integrand = dx / bpm;
        let weight = if i == 0 || i == n {
            1.0
        } else if i % 2 == 1 {
            4.0
        } else {
            2.0
        };
        sum += weight * integrand;
    }
    sum * (h / 3.0)
}

pub fn integrate_segment_seconds(
    segment: &BezierTempoRampSegment,
    config: &TempoRampSpecConfig,
) -> Result<(f64, f64), TempoRampSpecError> {
    validate_segment_monotonicity(segment, config)?;

    let delta_ticks = (segment.end_tick - segment.start_tick) as f64;
    let scale = 60.0 * delta_ticks / (config.ppq as f64);

    let coarse = scale * simpson_integrate_u(segment, 0.0, 1.0, config.quadrature_panels);
    let fine = scale * simpson_integrate_u(segment, 0.0, 1.0, config.quadrature_panels * 2);
    let err_samples = (fine - coarse).abs() * (config.sample_rate_hz as f64);

    if err_samples > config.max_integration_error_samples {
        return Err(TempoRampSpecError::QuadratureErrorExceeded {
            id: segment.id,
            error_samples: err_samples,
            limit_samples: config.max_integration_error_samples,
        });
    }

    Ok((fine, err_samples))
}

pub fn snap_sample_position(
    exact_sample: f64,
    policy: SampleSnapPolicy,
) -> Result<u64, TempoRampSpecError> {
    if !exact_sample.is_finite() || exact_sample < -1e-9 {
        return Err(TempoRampSpecError::InvalidSamplePosition { exact_sample });
    }
    let clamped = exact_sample.max(0.0);
    let snapped = match policy {
        SampleSnapPolicy::NearestSample => clamped.round() as u64,
        SampleSnapPolicy::FloorSample => clamped.floor() as u64,
        SampleSnapPolicy::CeilSample => clamped.ceil() as u64,
        SampleSnapPolicy::BlockAligned { block_size_samples } => {
            if block_size_samples == 0 {
                return Err(TempoRampSpecError::InvalidConfig(
                    "块对齐采样大小必须大于零".to_string(),
                ));
            }
            let block = block_size_samples as f64;
            ((clamped / block).round() as u64).saturating_mul(block_size_samples)
        }
    };
    Ok(snapped)
}

pub fn audit_tempo_ramp_track(
    segments: &[BezierTempoRampSegment],
    config: &TempoRampSpecConfig,
) -> Result<TempoRampTrackAuditReport, TempoRampSpecError> {
    validate_config(config)?;
    if segments.is_empty() {
        return Err(TempoRampSpecError::EmptyTrack);
    }
    if segments.len() > config.max_segment_count {
        return Err(TempoRampSpecError::SegmentCountExceeded {
            actual: segments.len(),
            limit: config.max_segment_count,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut segment_reports = BTreeMap::new();
    let mut clamped_ids = BTreeSet::new();

    let mut cumulative_seconds = 0.0;
    let mut max_quadrature_error_samples: f64 = 0.0;
    let mut max_boundary_drift_samples: f64 = 0.0;

    for (idx, seg) in segments.iter().enumerate() {
        if !seen_ids.insert(seg.id) {
            return Err(TempoRampSpecError::DuplicateSegmentId { id: seg.id });
        }
        if idx > 0 {
            let prev = &segments[idx - 1];
            if seg.start_tick != prev.end_tick {
                return Err(TempoRampSpecError::DiscontinuousTimeline {
                    prev_id: prev.id,
                    next_id: seg.id,
                    expected_tick: prev.end_tick,
                    actual_tick: seg.start_tick,
                });
            }
            if (seg.start_bpm - prev.end_bpm).abs() > 1e-6 {
                return Err(TempoRampSpecError::DiscontinuousTempoBoundary {
                    prev_id: prev.id,
                    next_id: seg.id,
                    prev_end_bpm: prev.end_bpm,
                    next_start_bpm: seg.start_bpm,
                });
            }
        }

        let extrema = validate_segment_monotonicity(seg, config)?;
        if extrema.exceeds_endpoint_envelope {
            clamped_ids.insert(seg.id);
        }

        let (duration_seconds, quad_err_samples) = integrate_segment_seconds(seg, config)?;
        let sample_rate = config.sample_rate_hz as f64;
        let start_sample_exact = cumulative_seconds * sample_rate;
        let exact_duration_samples = duration_seconds * sample_rate;
        let end_sample_exact = (cumulative_seconds + duration_seconds) * sample_rate;

        let snapped_start_sample = snap_sample_position(start_sample_exact, config.snap_policy)?;
        let snapped_end_sample = snap_sample_position(end_sample_exact, config.snap_policy)?;
        let boundary_drift_samples = (snapped_end_sample as f64 - end_sample_exact).abs();

        if boundary_drift_samples > config.max_sample_drift_tolerance {
            return Err(TempoRampSpecError::SampleDriftExceeded {
                id: seg.id,
                drift_samples: boundary_drift_samples,
                limit_samples: config.max_sample_drift_tolerance,
            });
        }

        if quad_err_samples > max_quadrature_error_samples {
            max_quadrature_error_samples = quad_err_samples;
        }
        if boundary_drift_samples > max_boundary_drift_samples {
            max_boundary_drift_samples = boundary_drift_samples;
        }

        segment_reports.insert(
            seg.id,
            SegmentIntegrationReport {
                id: seg.id,
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
                duration_seconds,
                exact_duration_samples,
                start_sample_exact,
                end_sample_exact,
                snapped_start_sample,
                snapped_end_sample,
                boundary_drift_samples,
                quadrature_error_samples: quad_err_samples,
                extrema,
            },
        );

        cumulative_seconds += duration_seconds;
    }

    let first = &segments[0];
    let last = &segments[segments.len() - 1];
    let total_ticks = last.end_tick.saturating_sub(first.start_tick);
    let total_exact_samples = cumulative_seconds * (config.sample_rate_hz as f64);
    let total_snapped_samples = snap_sample_position(total_exact_samples, config.snap_policy)?;

    Ok(TempoRampTrackAuditReport {
        segment_count: segments.len(),
        total_ticks,
        total_duration_seconds: cumulative_seconds,
        total_exact_samples,
        total_snapped_samples,
        max_quadrature_error_samples,
        max_boundary_drift_samples,
        segment_reports,
        clamped_ids,
    })
}

pub fn verify_tick_sample_roundtrip(
    segment: &BezierTempoRampSegment,
    tick: u64,
    config: &TempoRampSpecConfig,
) -> Result<(f64, f64), TempoRampSpecError> {
    validate_segment_monotonicity(segment, config)?;
    if tick < segment.start_tick || tick > segment.end_tick {
        return Err(TempoRampSpecError::TickOutOfSegmentRange {
            id: segment.id,
            tick,
            start_tick: segment.start_tick,
            end_tick: segment.end_tick,
        });
    }

    let delta_ticks = (segment.end_tick - segment.start_tick) as f64;
    let target_x = (tick - segment.start_tick) as f64 / delta_ticks;
    let target_u = solve_u_for_normalized_x(segment.ctrl1_x, segment.ctrl2_x, target_x)?;

    let scale = 60.0 * delta_ticks / (config.ppq as f64);
    let target_seconds =
        scale * simpson_integrate_u(segment, 0.0, target_u, config.quadrature_panels * 2);
    let target_sample = target_seconds * (config.sample_rate_hz as f64);

    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        let mid_seconds =
            scale * simpson_integrate_u(segment, 0.0, mid, config.quadrature_panels * 2);
        if (mid_seconds - target_seconds).abs() <= 1e-12 {
            lo = mid;
            hi = mid;
            break;
        }
        if mid_seconds < target_seconds {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let recovered_u = 0.5 * (lo + hi);
    let recovered_x = evaluate_bezier_x(segment.ctrl1_x, segment.ctrl2_x, recovered_u);
    let recovered_tick = (segment.start_tick as f64) + recovered_x * delta_ticks;
    let tick_error = (recovered_tick - (tick as f64)).abs();

    if tick_error > config.max_roundtrip_tick_error {
        return Err(TempoRampSpecError::RoundtripErrorExceeded {
            id: segment.id,
            tick_error,
            limit_ticks: config.max_roundtrip_tick_error,
        });
    }

    Ok((target_sample, tick_error))
}

#[cfg(test)]
mod tests;
