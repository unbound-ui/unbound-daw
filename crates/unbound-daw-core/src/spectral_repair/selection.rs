use crate::spectral_repair::error::SpectralRepairError;
use crate::spectral_repair::types::{
    MAX_FREQ_HZ, MAX_HARMONIC_PARTIALS, MAX_LASSO_VERTICES, MIN_FREQ_HZ, SpectralSelectionShape,
    TimeFreqPoint,
};

fn ensure_finite(value: f64, field: &str) -> Result<(), SpectralRepairError> {
    if !value.is_finite() {
        return Err(SpectralRepairError::NonFiniteValue {
            field: field.to_owned(),
        });
    }
    Ok(())
}

pub fn validate_selection(selection: &SpectralSelectionShape) -> Result<(), SpectralRepairError> {
    match selection {
        SpectralSelectionShape::Rectangle {
            start_ms,
            end_ms,
            low_hz,
            high_hz,
        } => {
            ensure_finite(*start_ms, "rectangle.start_ms")?;
            ensure_finite(*end_ms, "rectangle.end_ms")?;
            ensure_finite(*low_hz, "rectangle.low_hz")?;
            ensure_finite(*high_hz, "rectangle.high_hz")?;
            if *start_ms < 0.0 || *start_ms >= *end_ms {
                return Err(SpectralRepairError::InvalidTimeRange {
                    start_ms: *start_ms,
                    end_ms: *end_ms,
                });
            }
            if *low_hz < MIN_FREQ_HZ || *high_hz > MAX_FREQ_HZ || *low_hz >= *high_hz {
                return Err(SpectralRepairError::InvalidFrequencyRange {
                    low_hz: *low_hz,
                    high_hz: *high_hz,
                    min_hz: MIN_FREQ_HZ,
                    max_hz: MAX_FREQ_HZ,
                });
            }
            Ok(())
        }
        SpectralSelectionShape::FreeLasso { vertices } => {
            if vertices.len() < 3 || vertices.len() > MAX_LASSO_VERTICES {
                return Err(SpectralRepairError::InvalidLassoVertexCount {
                    count: vertices.len(),
                    max: MAX_LASSO_VERTICES,
                });
            }
            for vertex in vertices {
                ensure_finite(vertex.time_ms, "lasso.vertex.time_ms")?;
                ensure_finite(vertex.freq_hz, "lasso.vertex.freq_hz")?;
                if vertex.time_ms < 0.0 {
                    return Err(SpectralRepairError::InvalidTimeRange {
                        start_ms: vertex.time_ms,
                        end_ms: 0.0,
                    });
                }
                if vertex.freq_hz < MIN_FREQ_HZ || vertex.freq_hz > MAX_FREQ_HZ {
                    return Err(SpectralRepairError::InvalidFrequencyRange {
                        low_hz: vertex.freq_hz,
                        high_hz: vertex.freq_hz,
                        min_hz: MIN_FREQ_HZ,
                        max_hz: MAX_FREQ_HZ,
                    });
                }
            }
            Ok(())
        }
        SpectralSelectionShape::HarmonicComb {
            start_ms,
            end_ms,
            fundamental_hz,
            partial_count,
            bandwidth_cents,
        } => {
            ensure_finite(*start_ms, "harmonic_comb.start_ms")?;
            ensure_finite(*end_ms, "harmonic_comb.end_ms")?;
            ensure_finite(*fundamental_hz, "harmonic_comb.fundamental_hz")?;
            ensure_finite(*bandwidth_cents, "harmonic_comb.bandwidth_cents")?;
            if *start_ms < 0.0 || *start_ms >= *end_ms {
                return Err(SpectralRepairError::InvalidTimeRange {
                    start_ms: *start_ms,
                    end_ms: *end_ms,
                });
            }
            let invalid_fundamental = !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(fundamental_hz);
            let invalid_partials = *partial_count == 0 || *partial_count > MAX_HARMONIC_PARTIALS;
            let invalid_bandwidth = *bandwidth_cents <= 0.0 || *bandwidth_cents > 1200.0;
            if invalid_fundamental || invalid_partials || invalid_bandwidth {
                return Err(SpectralRepairError::InvalidHarmonicComb {
                    fundamental_hz: *fundamental_hz,
                    partial_count: *partial_count,
                    bandwidth_cents: *bandwidth_cents,
                });
            }
            Ok(())
        }
    }
}

pub fn harmonic_partial_frequencies(
    fundamental_hz: f64,
    partial_count: u8,
    bandwidth_cents: f64,
) -> Result<Vec<(f64, f64)>, SpectralRepairError> {
    ensure_finite(fundamental_hz, "harmonic_comb.fundamental_hz")?;
    ensure_finite(bandwidth_cents, "harmonic_comb.bandwidth_cents")?;
    if !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&fundamental_hz)
        || partial_count == 0
        || partial_count > MAX_HARMONIC_PARTIALS
        || bandwidth_cents <= 0.0
        || bandwidth_cents > 1200.0
    {
        return Err(SpectralRepairError::InvalidHarmonicComb {
            fundamental_hz,
            partial_count,
            bandwidth_cents,
        });
    }
    let ratio = 2.0_f64.powf(bandwidth_cents / 2400.0);
    let mut bands = Vec::with_capacity(usize::from(partial_count));
    for partial in 1..=partial_count {
        let center = fundamental_hz * f64::from(partial);
        if center > MAX_FREQ_HZ {
            break;
        }
        let low = (center / ratio).max(MIN_FREQ_HZ);
        let high = (center * ratio).min(MAX_FREQ_HZ);
        bands.push((low, high));
    }
    Ok(bands)
}

pub fn selection_bounding_box(
    selection: &SpectralSelectionShape,
) -> Result<(f64, f64, f64, f64), SpectralRepairError> {
    validate_selection(selection)?;
    match selection {
        SpectralSelectionShape::Rectangle {
            start_ms,
            end_ms,
            low_hz,
            high_hz,
        } => Ok((*start_ms, *end_ms, *low_hz, *high_hz)),
        SpectralSelectionShape::FreeLasso { vertices } => {
            let mut min_t = f64::INFINITY;
            let mut max_t = f64::NEG_INFINITY;
            let mut min_f = f64::INFINITY;
            let mut max_f = f64::NEG_INFINITY;
            for vertex in vertices {
                min_t = min_t.min(vertex.time_ms);
                max_t = max_t.max(vertex.time_ms);
                min_f = min_f.min(vertex.freq_hz);
                max_f = max_f.max(vertex.freq_hz);
            }
            Ok((min_t, max_t, min_f, max_f))
        }
        SpectralSelectionShape::HarmonicComb {
            start_ms,
            end_ms,
            fundamental_hz,
            partial_count,
            bandwidth_cents,
        } => {
            let bands =
                harmonic_partial_frequencies(*fundamental_hz, *partial_count, *bandwidth_cents)?;
            let Some((first_low, _)) = bands.first().copied() else {
                return Err(SpectralRepairError::InvalidHarmonicComb {
                    fundamental_hz: *fundamental_hz,
                    partial_count: *partial_count,
                    bandwidth_cents: *bandwidth_cents,
                });
            };
            let Some((_, last_high)) = bands.last().copied() else {
                return Err(SpectralRepairError::InvalidHarmonicComb {
                    fundamental_hz: *fundamental_hz,
                    partial_count: *partial_count,
                    bandwidth_cents: *bandwidth_cents,
                });
            };
            Ok((*start_ms, *end_ms, first_low, last_high))
        }
    }
}

pub fn point_in_selection(
    selection: &SpectralSelectionShape,
    point: TimeFreqPoint,
) -> Result<bool, SpectralRepairError> {
    validate_selection(selection)?;
    ensure_finite(point.time_ms, "point.time_ms")?;
    ensure_finite(point.freq_hz, "point.freq_hz")?;
    match selection {
        SpectralSelectionShape::Rectangle {
            start_ms,
            end_ms,
            low_hz,
            high_hz,
        } => Ok(point.time_ms >= *start_ms
            && point.time_ms <= *end_ms
            && point.freq_hz >= *low_hz
            && point.freq_hz <= *high_hz),
        SpectralSelectionShape::FreeLasso { vertices } => {
            let mut inside = false;
            let mut j = vertices.len() - 1;
            for (i, pi) in vertices.iter().enumerate() {
                let pj = vertices[j];
                let crosses = (pi.freq_hz > point.freq_hz) != (pj.freq_hz > point.freq_hz);
                if crosses {
                    let denom = pj.freq_hz - pi.freq_hz;
                    let intersect_t = (pj.time_ms - pi.time_ms) * (point.freq_hz - pi.freq_hz)
                        / denom
                        + pi.time_ms;
                    if point.time_ms < intersect_t {
                        inside = !inside;
                    }
                }
                j = i;
            }
            Ok(inside)
        }
        SpectralSelectionShape::HarmonicComb {
            start_ms,
            end_ms,
            fundamental_hz,
            partial_count,
            bandwidth_cents,
        } => {
            if point.time_ms < *start_ms || point.time_ms > *end_ms {
                return Ok(false);
            }
            let bands =
                harmonic_partial_frequencies(*fundamental_hz, *partial_count, *bandwidth_cents)?;
            Ok(bands
                .iter()
                .any(|(low, high)| point.freq_hz >= *low && point.freq_hz <= *high))
        }
    }
}
