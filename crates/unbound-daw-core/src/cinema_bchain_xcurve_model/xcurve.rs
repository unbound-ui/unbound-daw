use crate::cinema_bchain_xcurve_model::types::{
    BandDeviationAudit, CINEMA_XCURVE_SCHEMA_VERSION, CinemaAuditoriumGeometry,
    CinemaBChainXCurvePlan, CinemaCurveStandard, CinemaXCurveError, ProjectionScreenKind,
    THIRD_OCTAVE_BAND_COUNT, THIRD_OCTAVE_CENTERS_HZ, ThirdOctaveBandPoint, XCurveComplianceReport,
};

const STANDARD_VOLUME_THRESHOLD_M3: f64 = 1500.0;
const SMALL_ROOM_VOLUME_SPAN_M3: f64 = 1350.0;
const MAX_RT60_SECONDS: f64 = 10.0;

pub fn auditorium_volume_m3(geometry: &CinemaAuditoriumGeometry) -> f64 {
    if !geometry.length_m.is_finite()
        || !geometry.width_m.is_finite()
        || !geometry.height_m.is_finite()
        || geometry.length_m <= 0.0
        || geometry.width_m <= 0.0
        || geometry.height_m <= 0.0
    {
        return 0.0;
    }
    geometry.length_m * geometry.width_m * geometry.height_m
}

pub fn estimate_screen_perforation_loss_db(screen_kind: ProjectionScreenKind, freq_hz: f64) -> f64 {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return 0.0;
    }
    match screen_kind {
        ProjectionScreenKind::StandardPerforatedVinyl => {
            if freq_hz <= 1000.0 {
                0.0
            } else {
                1.5 * (freq_hz / 1000.0).log2()
            }
        }
        ProjectionScreenKind::MicroPerforatedVinyl => {
            if freq_hz <= 1500.0 {
                0.0
            } else {
                0.85 * (freq_hz / 1500.0).log2()
            }
        }
        ProjectionScreenKind::WovenAcousticFabric => {
            if freq_hz <= 2000.0 {
                0.0
            } else {
                0.55 * (freq_hz / 2000.0).log2()
            }
        }
        ProjectionScreenKind::DirectViewLedScreen => 0.0,
    }
}

pub(crate) fn validate_geometry(
    geometry: &CinemaAuditoriumGeometry,
) -> Result<(), CinemaXCurveError> {
    if !geometry.length_m.is_finite() || geometry.length_m <= 0.0 {
        return Err(CinemaXCurveError::InvalidGeometry {
            field: "length_m".to_string(),
        });
    }
    if !geometry.width_m.is_finite() || geometry.width_m <= 0.0 {
        return Err(CinemaXCurveError::InvalidGeometry {
            field: "width_m".to_string(),
        });
    }
    if !geometry.height_m.is_finite() || geometry.height_m <= 0.0 {
        return Err(CinemaXCurveError::InvalidGeometry {
            field: "height_m".to_string(),
        });
    }
    if geometry.seat_count == 0 {
        return Err(CinemaXCurveError::InvalidGeometry {
            field: "seat_count".to_string(),
        });
    }
    if !geometry.screen_to_reference_m.is_finite()
        || geometry.screen_to_reference_m <= 0.0
        || geometry.screen_to_reference_m > geometry.length_m
    {
        return Err(CinemaXCurveError::InvalidGeometry {
            field: "screen_to_reference_m".to_string(),
        });
    }
    if !geometry.rt60_midband_s.is_finite()
        || geometry.rt60_midband_s <= 0.0
        || geometry.rt60_midband_s > MAX_RT60_SECONDS
    {
        return Err(CinemaXCurveError::InvalidGeometry {
            field: "rt60_midband_s".to_string(),
        });
    }
    Ok(())
}

fn compute_target_db(standard: CinemaCurveStandard, volume_m3: f64, freq_hz: f64) -> f64 {
    match standard {
        CinemaCurveStandard::SmpteSt202Standard => {
            if freq_hz <= 2000.0 {
                0.0
            } else if freq_hz <= 10000.0 {
                -3.0 * (freq_hz / 2000.0).log2()
            } else {
                let at_10k = -3.0 * (10000.0_f64 / 2000.0_f64).log2();
                at_10k - 6.0 * (freq_hz / 10000.0).log2()
            }
        }
        CinemaCurveStandard::Iso2969SmallRoom => {
            let small_room_ratio = if volume_m3 < STANDARD_VOLUME_THRESHOLD_M3 {
                ((STANDARD_VOLUME_THRESHOLD_M3 - volume_m3) / SMALL_ROOM_VOLUME_SPAN_M3)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let slope_mid_hf = 3.0 + 1.5 * small_room_ratio;
            let slope_top_hf = 6.0 + 1.5 * small_room_ratio;
            if freq_hz <= 2000.0 {
                0.0
            } else if freq_hz <= 10000.0 {
                -slope_mid_hf * (freq_hz / 2000.0).log2()
            } else {
                let at_10k = -slope_mid_hf * (10000.0_f64 / 2000.0_f64).log2();
                at_10k - slope_top_hf * (freq_hz / 10000.0).log2()
            }
        }
        CinemaCurveStandard::DolbyAtmosHomeStage => {
            if freq_hz <= 2000.0 {
                0.0
            } else if freq_hz <= 10000.0 {
                -1.5 * (freq_hz / 2000.0).log2()
            } else {
                let at_10k = -1.5 * (10000.0_f64 / 2000.0_f64).log2();
                at_10k - 3.0 * (freq_hz / 10000.0).log2()
            }
        }
        CinemaCurveStandard::FlatReferenceStudio => 0.0,
    }
}

fn compute_tolerance_offsets(standard: CinemaCurveStandard, freq_hz: f64) -> (f64, f64) {
    match standard {
        CinemaCurveStandard::FlatReferenceStudio => {
            if freq_hz < 63.0 {
                (3.0, 3.0)
            } else {
                (2.0, 2.0)
            }
        }
        CinemaCurveStandard::SmpteSt202Standard
        | CinemaCurveStandard::Iso2969SmallRoom
        | CinemaCurveStandard::DolbyAtmosHomeStage => {
            if freq_hz < 40.0 {
                (6.0, 6.0)
            } else if freq_hz < 63.0 {
                (4.0, 4.0)
            } else if freq_hz <= 10000.0 {
                (3.0, 3.0)
            } else {
                (3.0, 5.0)
            }
        }
    }
}

pub fn generate_xcurve_target_bands(
    standard: CinemaCurveStandard,
    screen_kind: ProjectionScreenKind,
    geometry: &CinemaAuditoriumGeometry,
) -> Result<[ThirdOctaveBandPoint; THIRD_OCTAVE_BAND_COUNT], CinemaXCurveError> {
    validate_geometry(geometry)?;
    let volume_m3 = auditorium_volume_m3(geometry);
    let mut points = [ThirdOctaveBandPoint {
        band_index: 0,
        center_hz: 0.0,
        target_db: 0.0,
        upper_tolerance_db: 0.0,
        lower_tolerance_db: 0.0,
        screen_loss_db: 0.0,
    }; THIRD_OCTAVE_BAND_COUNT];

    for (idx, center_hz) in THIRD_OCTAVE_CENTERS_HZ.iter().copied().enumerate() {
        let target_db = compute_target_db(standard, volume_m3, center_hz);
        let (plus_tol, minus_tol) = compute_tolerance_offsets(standard, center_hz);
        let screen_loss_db = estimate_screen_perforation_loss_db(screen_kind, center_hz);
        points[idx] = ThirdOctaveBandPoint {
            band_index: idx as u8,
            center_hz,
            target_db,
            upper_tolerance_db: target_db + plus_tol,
            lower_tolerance_db: target_db - minus_tol,
            screen_loss_db,
        };
    }

    Ok(points)
}

pub fn validate_xcurve_plan(plan: &CinemaBChainXCurvePlan) -> Result<(), CinemaXCurveError> {
    if plan.schema_version != CINEMA_XCURVE_SCHEMA_VERSION {
        return Err(CinemaXCurveError::UnsupportedSchemaVersion {
            expected: CINEMA_XCURVE_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }
    validate_geometry(&plan.geometry)?;
    if !plan.max_eq_boost_db.is_finite()
        || plan.max_eq_boost_db <= 0.0
        || !plan.max_eq_cut_db.is_finite()
        || plan.max_eq_cut_db <= 0.0
    {
        return Err(CinemaXCurveError::InvalidEqLimits);
    }
    for (channel_id, bands) in &plan.measured_channel_bands_db {
        if bands.iter().any(|value| !value.is_finite()) {
            return Err(CinemaXCurveError::NonFiniteMeasurement {
                channel_id: channel_id.clone(),
            });
        }
    }
    Ok(())
}

pub fn evaluate_channel_xcurve_compliance(
    plan: &CinemaBChainXCurvePlan,
    channel_id: &str,
) -> Result<XCurveComplianceReport, CinemaXCurveError> {
    validate_xcurve_plan(plan)?;
    let Some(measured_bands) = plan.measured_channel_bands_db.get(channel_id) else {
        return Err(CinemaXCurveError::UnknownChannel {
            channel_id: channel_id.to_string(),
        });
    };
    let targets = generate_xcurve_target_bands(plan.standard, plan.screen_kind, &plan.geometry)?;
    let mut band_audits = Vec::with_capacity(THIRD_OCTAVE_BAND_COUNT);
    let mut compliant_bands = 0usize;
    let mut max_abs_error_db = 0.0_f64;
    let mut sum_sq_error = 0.0_f64;

    for (point, measured_db) in targets.iter().zip(measured_bands.iter().copied()) {
        let error_db = measured_db - point.target_db;
        let abs_error = error_db.abs();
        if abs_error > max_abs_error_db {
            max_abs_error_db = abs_error;
        }
        sum_sq_error += error_db * error_db;
        let within_tolerance =
            measured_db >= point.lower_tolerance_db && measured_db <= point.upper_tolerance_db;
        if within_tolerance {
            compliant_bands += 1;
        }
        let suggested_eq_db = (-error_db).clamp(-plan.max_eq_cut_db, plan.max_eq_boost_db);
        band_audits.push(BandDeviationAudit {
            band_index: point.band_index,
            center_hz: point.center_hz,
            measured_db,
            target_db: point.target_db,
            error_db,
            suggested_eq_db,
            within_tolerance,
        });
    }

    let total_evaluated_bands = THIRD_OCTAVE_BAND_COUNT;
    let rms_error_db = (sum_sq_error / total_evaluated_bands as f64).sqrt();
    let overall_compliant = compliant_bands == total_evaluated_bands;

    Ok(XCurveComplianceReport {
        total_evaluated_bands,
        compliant_bands,
        max_abs_error_db,
        rms_error_db,
        overall_compliant,
        band_audits,
    })
}
