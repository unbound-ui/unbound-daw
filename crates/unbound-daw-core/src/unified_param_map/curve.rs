use super::types::{
    PhysicalDomainMode, SUBNORMAL_FLUSH_THRESHOLD, UnifiedCurveKind, UnifiedParamMapError,
    UnifiedParamRange,
};

pub fn flush_subnormal(value: f64) -> f64 {
    if value.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn sanitize_finite(value: f64, fallback: f64) -> (f64, bool) {
    if !value.is_finite() {
        let safe_fallback = if fallback.is_finite() {
            flush_subnormal(fallback)
        } else {
            0.0
        };
        (safe_fallback, true)
    } else {
        (flush_subnormal(value), false)
    }
}

pub fn clamp_unit_f64(value: f64) -> f64 {
    let (safe, _) = sanitize_finite(value, 0.0);
    flush_subnormal(safe.clamp(0.0, 1.0))
}

pub fn validate_curve(curve: UnifiedCurveKind) -> Result<(), UnifiedParamMapError> {
    match curve {
        UnifiedCurveKind::Linear => Ok(()),
        UnifiedCurveKind::Logarithmic { skew } => {
            if !skew.is_finite() || skew <= 0.0 {
                return Err(UnifiedParamMapError::InvalidCurveParam {
                    message: "对数曲线偏移系数必须为有限正数".to_string(),
                });
            }
            Ok(())
        }
        UnifiedCurveKind::Exponential { tension } => {
            if !tension.is_finite() || tension <= 0.0 {
                return Err(UnifiedParamMapError::InvalidCurveParam {
                    message: "指数曲线张力必须为有限正数".to_string(),
                });
            }
            Ok(())
        }
        UnifiedCurveKind::SCurve { steepness } => {
            if !steepness.is_finite() || steepness <= 0.0 {
                return Err(UnifiedParamMapError::InvalidCurveParam {
                    message: "S 形曲线陡峭度必须为有限正数".to_string(),
                });
            }
            Ok(())
        }
        UnifiedCurveKind::Bipolar { center } => {
            if !center.is_finite() || !(0.0..=1.0).contains(&center) {
                return Err(UnifiedParamMapError::InvalidCurveParam {
                    message: "双极曲线中心点必须位于 [0.0, 1.0]".to_string(),
                });
            }
            Ok(())
        }
        UnifiedCurveKind::Stepped { levels } => {
            if levels < 2 {
                return Err(UnifiedParamMapError::InvalidCurveParam {
                    message: "阶梯曲线分级数必须至少为 2".to_string(),
                });
            }
            Ok(())
        }
    }
}

pub fn validate_param_range(range: &UnifiedParamRange) -> Result<(), UnifiedParamMapError> {
    if !range.norm_start.is_finite() || !range.norm_end.is_finite() {
        return Err(UnifiedParamMapError::InvalidRange {
            message: "归一化起止值必须为有限数值".to_string(),
        });
    }
    if !range.clamp_min.is_finite()
        || !range.clamp_max.is_finite()
        || range.clamp_min > range.clamp_max
    {
        return Err(UnifiedParamMapError::InvalidRange {
            message: "钳位上下界必须为有限数值且满足 clamp_min <= clamp_max".to_string(),
        });
    }
    if let Some(physical) = range.physical {
        if !physical.min.is_finite() || !physical.max.is_finite() || physical.min >= physical.max {
            return Err(UnifiedParamMapError::InvalidPhysicalRange {
                message: "物理值域上下界必须为有限数值且满足 min < max".to_string(),
            });
        }
        if physical.mode == PhysicalDomainMode::LogarithmicFrequency && physical.min <= 0.0 {
            return Err(UnifiedParamMapError::InvalidPhysicalRange {
                message: "对数频率域物理下界必须大于 0".to_string(),
            });
        }
    }
    Ok(())
}

fn s_curve_eval(u: f64, steepness: f64) -> f64 {
    let k = if steepness.is_finite() && steepness > 0.0 {
        steepness
    } else {
        1.0
    };
    let s = 1.0 / (1.0 + (-k * (u - 0.5)).exp());
    let s0 = 1.0 / (1.0 + (0.5 * k).exp());
    let s1 = 1.0 / (1.0 + (-0.5 * k).exp());
    let denom = s1 - s0;
    if denom.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        u
    } else {
        clamp_unit_f64((s - s0) / denom)
    }
}

pub fn shape_curve(u: f64, curve: UnifiedCurveKind) -> f64 {
    let x = clamp_unit_f64(u);
    let shaped = match curve {
        UnifiedCurveKind::Linear => x,
        UnifiedCurveKind::Logarithmic { skew } => {
            let k = if skew.is_finite() && skew > 0.0 {
                skew
            } else {
                9.0
            };
            (1.0 + k * x).ln() / (1.0 + k).ln()
        }
        UnifiedCurveKind::Exponential { tension } => {
            let p = if tension.is_finite() && tension > 0.0 {
                tension
            } else {
                1.0
            };
            x.powf(p)
        }
        UnifiedCurveKind::SCurve { steepness } => s_curve_eval(x, steepness),
        UnifiedCurveKind::Bipolar { center } => {
            let c = clamp_unit_f64(center);
            if x <= c {
                if c <= SUBNORMAL_FLUSH_THRESHOLD {
                    0.5
                } else {
                    0.5 * (x / c)
                }
            } else {
                let tail = 1.0 - c;
                if tail <= SUBNORMAL_FLUSH_THRESHOLD {
                    1.0
                } else {
                    0.5 + 0.5 * ((x - c) / tail)
                }
            }
        }
        UnifiedCurveKind::Stepped { levels } => {
            if levels < 2 {
                x
            } else {
                let steps = f64::from(levels - 1);
                (x * steps).round() / steps
            }
        }
    };
    clamp_unit_f64(shaped)
}

pub fn inverse_shape_curve(y: f64, curve: UnifiedCurveKind) -> f64 {
    let target = clamp_unit_f64(y);
    let raw = match curve {
        UnifiedCurveKind::Linear => target,
        UnifiedCurveKind::Logarithmic { skew } => {
            let k = if skew.is_finite() && skew > 0.0 {
                skew
            } else {
                9.0
            };
            ((1.0 + k).powf(target) - 1.0) / k
        }
        UnifiedCurveKind::Exponential { tension } => {
            let p = if tension.is_finite() && tension > 0.0 {
                tension
            } else {
                1.0
            };
            target.powf(1.0 / p)
        }
        UnifiedCurveKind::SCurve { steepness } => {
            let mut low = 0.0;
            let mut high = 1.0;
            let mut step = 0;
            while step < 32 {
                let mid = 0.5 * (low + high);
                if s_curve_eval(mid, steepness) < target {
                    low = mid;
                } else {
                    high = mid;
                }
                step += 1;
            }
            0.5 * (low + high)
        }
        UnifiedCurveKind::Bipolar { center } => {
            let c = clamp_unit_f64(center);
            if target <= 0.5 {
                2.0 * target * c
            } else {
                c + 2.0 * (target - 0.5) * (1.0 - c)
            }
        }
        UnifiedCurveKind::Stepped { levels } => {
            if levels < 2 {
                target
            } else {
                let steps = f64::from(levels - 1);
                (target * steps).round() / steps
            }
        }
    };
    clamp_unit_f64(raw)
}

pub fn map_norm_to_output(
    u: f64,
    curve: UnifiedCurveKind,
    range: &UnifiedParamRange,
) -> (f64, bool) {
    let curved = shape_curve(u, curve);
    let (start, start_bad) = sanitize_finite(range.norm_start, 0.0);
    let (end, end_bad) = sanitize_finite(range.norm_end, 1.0);
    let (min_v, min_bad) = sanitize_finite(range.clamp_min, 0.0);
    let (max_v, max_bad) = sanitize_finite(range.clamp_max, 1.0);
    let lo = min_v.min(max_v);
    let hi = min_v.max(max_v);
    let raw = start + (end - start) * curved;
    let (safe_raw, raw_bad) = sanitize_finite(raw, lo);
    let clamped_val = flush_subnormal(safe_raw.clamp(lo, hi));
    let clamped = (clamped_val - safe_raw).abs() > 0.0
        || start_bad
        || end_bad
        || min_bad
        || max_bad
        || raw_bad;
    (clamped_val, clamped)
}

pub fn map_norm_to_physical(
    u: f64,
    curve: UnifiedCurveKind,
    range: &UnifiedParamRange,
) -> Option<(f64, bool)> {
    let physical = range.physical?;
    let (norm_out, norm_clamped) = map_norm_to_output(u, curve, range);
    let t = clamp_unit_f64(norm_out);
    let (p_min, min_bad) = sanitize_finite(physical.min, 0.0);
    let (p_max, max_bad) = sanitize_finite(physical.max, 1.0);
    let value = match physical.mode {
        PhysicalDomainMode::Linear => p_min + (p_max - p_min) * t,
        PhysicalDomainMode::LogarithmicFrequency => {
            if p_min <= 0.0 || p_max <= 0.0 {
                return None;
            }
            p_min * (p_max / p_min).powf(t)
        }
    };
    let (safe_val, val_bad) = sanitize_finite(value, p_min);
    let lo = p_min.min(p_max);
    let hi = p_min.max(p_max);
    let final_val = flush_subnormal(safe_val.clamp(lo, hi));
    let clamped =
        norm_clamped || min_bad || max_bad || val_bad || (final_val - safe_val).abs() > 0.0;
    Some((final_val, clamped))
}

pub fn map_physical_to_norm(physical_value: f64, range: &UnifiedParamRange) -> Option<f64> {
    let physical = range.physical?;
    let (p_min, _) = sanitize_finite(physical.min, 0.0);
    let (p_max, _) = sanitize_finite(physical.max, 1.0);
    if (p_max - p_min).abs() < SUBNORMAL_FLUSH_THRESHOLD {
        return None;
    }
    let (val, _) = sanitize_finite(physical_value, p_min);
    let t = match physical.mode {
        PhysicalDomainMode::Linear => (val - p_min) / (p_max - p_min),
        PhysicalDomainMode::LogarithmicFrequency => {
            if p_min <= 0.0 || p_max <= 0.0 || val <= 0.0 {
                return None;
            }
            (val / p_min).ln() / (p_max / p_min).ln()
        }
    };
    Some(clamp_unit_f64(t))
}

pub fn map_output_to_f32(value: f64) -> f32 {
    let (safe, _) = sanitize_finite(value, 0.0);
    let out = safe as f32;
    if !out.is_finite() || out.abs() < 1e-24_f32 {
        0.0_f32
    } else {
        out
    }
}
