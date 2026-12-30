use std::collections::BTreeMap;
use std::fmt::Write;

use super::codec::compute_spl_plan_checksum;
use super::types::{
    CINEMA_SPL_LFE_SCHEMA_VERSION, ChannelCalibrationSolution, CinemaChannelCalibrationSpec,
    CinemaChannelRole, CinemaSpeakerLayout, CinemaSplCalibrationError,
    CinemaSplCertificationSummary, CinemaSplLfeCalibrationPlan, MAX_CINEMA_CHANNELS,
    MAX_MEASUREMENT_SEATS, REFERENCE_LFE_INBAND_OFFSET_DB, REFERENCE_SCREEN_SPL_DBC,
    REFERENCE_SURROUND_ARRAY_SPL_DBC,
};

const DEFAULT_ROOM_TEMP_CELSIUS: f64 = 20.0;
const DEFAULT_SPL_TOLERANCE_DB: f64 = 1.0;
const DEFAULT_LFE_OFFSET_TOLERANCE_DB: f64 = 1.5;
const DEFAULT_SURROUND_HAAS_DELAY_MS: f64 = 15.0;

fn default_channel_spec(
    role: CinemaChannelRole,
    distance_to_ref_m: f64,
    target_spl_dbc: f64,
    haas_extra_delay_ms: f64,
    lfe_inband_offset_db: Option<f64>,
) -> CinemaChannelCalibrationSpec {
    CinemaChannelCalibrationSpec {
        role,
        distance_to_ref_m,
        target_spl_dbc,
        measured_spl_dbc: target_spl_dbc,
        current_trim_db: 0.0,
        haas_extra_delay_ms,
        lfe_inband_offset_db,
    }
}

pub fn default_cinema_calibration_plan(
    theater_name: impl Into<String>,
    hall_number: impl Into<String>,
    layout: CinemaSpeakerLayout,
) -> CinemaSplLfeCalibrationPlan {
    let mut channels = BTreeMap::new();
    channels.insert(
        CinemaChannelRole::LeftScreen,
        default_channel_spec(
            CinemaChannelRole::LeftScreen,
            14.2,
            REFERENCE_SCREEN_SPL_DBC,
            0.0,
            None,
        ),
    );
    channels.insert(
        CinemaChannelRole::CenterScreen,
        default_channel_spec(
            CinemaChannelRole::CenterScreen,
            14.0,
            REFERENCE_SCREEN_SPL_DBC,
            0.0,
            None,
        ),
    );
    channels.insert(
        CinemaChannelRole::RightScreen,
        default_channel_spec(
            CinemaChannelRole::RightScreen,
            14.2,
            REFERENCE_SCREEN_SPL_DBC,
            0.0,
            None,
        ),
    );
    channels.insert(
        CinemaChannelRole::LfeSubwoofer,
        default_channel_spec(
            CinemaChannelRole::LfeSubwoofer,
            14.0,
            REFERENCE_SCREEN_SPL_DBC,
            0.0,
            Some(REFERENCE_LFE_INBAND_OFFSET_DB),
        ),
    );
    channels.insert(
        CinemaChannelRole::LeftSurround,
        default_channel_spec(
            CinemaChannelRole::LeftSurround,
            7.5,
            REFERENCE_SURROUND_ARRAY_SPL_DBC,
            DEFAULT_SURROUND_HAAS_DELAY_MS,
            None,
        ),
    );
    channels.insert(
        CinemaChannelRole::RightSurround,
        default_channel_spec(
            CinemaChannelRole::RightSurround,
            7.5,
            REFERENCE_SURROUND_ARRAY_SPL_DBC,
            DEFAULT_SURROUND_HAAS_DELAY_MS,
            None,
        ),
    );

    if matches!(
        layout,
        CinemaSpeakerLayout::Surround71 | CinemaSpeakerLayout::Atmos714
    ) {
        channels.insert(
            CinemaChannelRole::LeftRearSurround,
            default_channel_spec(
                CinemaChannelRole::LeftRearSurround,
                9.2,
                REFERENCE_SURROUND_ARRAY_SPL_DBC,
                DEFAULT_SURROUND_HAAS_DELAY_MS,
                None,
            ),
        );
        channels.insert(
            CinemaChannelRole::RightRearSurround,
            default_channel_spec(
                CinemaChannelRole::RightRearSurround,
                9.2,
                REFERENCE_SURROUND_ARRAY_SPL_DBC,
                DEFAULT_SURROUND_HAAS_DELAY_MS,
                None,
            ),
        );
    }

    if layout == CinemaSpeakerLayout::Atmos714 {
        channels.insert(
            CinemaChannelRole::LeftTopFront,
            default_channel_spec(
                CinemaChannelRole::LeftTopFront,
                6.8,
                REFERENCE_SURROUND_ARRAY_SPL_DBC,
                DEFAULT_SURROUND_HAAS_DELAY_MS,
                None,
            ),
        );
        channels.insert(
            CinemaChannelRole::RightTopFront,
            default_channel_spec(
                CinemaChannelRole::RightTopFront,
                6.8,
                REFERENCE_SURROUND_ARRAY_SPL_DBC,
                DEFAULT_SURROUND_HAAS_DELAY_MS,
                None,
            ),
        );
        channels.insert(
            CinemaChannelRole::LeftTopRear,
            default_channel_spec(
                CinemaChannelRole::LeftTopRear,
                8.4,
                REFERENCE_SURROUND_ARRAY_SPL_DBC,
                DEFAULT_SURROUND_HAAS_DELAY_MS,
                None,
            ),
        );
        channels.insert(
            CinemaChannelRole::RightTopRear,
            default_channel_spec(
                CinemaChannelRole::RightTopRear,
                8.4,
                REFERENCE_SURROUND_ARRAY_SPL_DBC,
                DEFAULT_SURROUND_HAAS_DELAY_MS,
                None,
            ),
        );
    }

    let mut plan = CinemaSplLfeCalibrationPlan {
        schema_version: CINEMA_SPL_LFE_SCHEMA_VERSION,
        theater_name: theater_name.into(),
        hall_number: hall_number.into(),
        layout,
        room_temp_celsius: DEFAULT_ROOM_TEMP_CELSIUS,
        spl_tolerance_db: DEFAULT_SPL_TOLERANCE_DB,
        lfe_offset_tolerance_db: DEFAULT_LFE_OFFSET_TOLERANCE_DB,
        channels,
        seat_probes: Vec::new(),
        checksum_fnv1a_64: 0,
    };
    plan.checksum_fnv1a_64 = compute_spl_plan_checksum(&plan);
    plan
}

fn validate_plan(plan: &CinemaSplLfeCalibrationPlan) -> Result<(), CinemaSplCalibrationError> {
    if !plan.room_temp_celsius.is_finite()
        || plan.room_temp_celsius < 0.0
        || plan.room_temp_celsius > 45.0
    {
        return Err(CinemaSplCalibrationError::InvalidTemperature);
    }

    if !plan.spl_tolerance_db.is_finite()
        || plan.spl_tolerance_db <= 0.0
        || !plan.lfe_offset_tolerance_db.is_finite()
        || plan.lfe_offset_tolerance_db <= 0.0
    {
        return Err(CinemaSplCalibrationError::InvalidTolerance);
    }

    let has_screen_trio = plan.channels.contains_key(&CinemaChannelRole::LeftScreen)
        && plan.channels.contains_key(&CinemaChannelRole::CenterScreen)
        && plan.channels.contains_key(&CinemaChannelRole::RightScreen);
    if plan.channels.len() > MAX_CINEMA_CHANNELS || !has_screen_trio {
        return Err(CinemaSplCalibrationError::InvalidChannelSet);
    }

    if plan.seat_probes.len() > MAX_MEASUREMENT_SEATS {
        return Err(CinemaSplCalibrationError::TooManySeatProbes);
    }

    for spec in plan.channels.values() {
        let lfe_valid = spec.lfe_inband_offset_db.is_none_or(f64::is_finite);
        if !spec.distance_to_ref_m.is_finite()
            || spec.distance_to_ref_m < 0.0
            || !spec.target_spl_dbc.is_finite()
            || !spec.measured_spl_dbc.is_finite()
            || !spec.current_trim_db.is_finite()
            || !spec.haas_extra_delay_ms.is_finite()
            || spec.haas_extra_delay_ms < 0.0
            || !lfe_valid
        {
            return Err(CinemaSplCalibrationError::NonFiniteChannelParam);
        }
    }

    for probe in &plan.seat_probes {
        for value in probe.channel_spl_dbc.values() {
            if !value.is_finite() {
                return Err(CinemaSplCalibrationError::NonFiniteChannelParam);
            }
        }
    }

    Ok(())
}

fn speed_of_sound_m_per_s(room_temp_celsius: f64) -> f64 {
    331.3 + 0.606 * room_temp_celsius
}

fn compute_seat_to_seat_spread_db(plan: &CinemaSplLfeCalibrationPlan) -> f64 {
    let mut role_bounds: BTreeMap<CinemaChannelRole, (f64, f64, usize)> = BTreeMap::new();
    for probe in &plan.seat_probes {
        for (&role, &spl_dbc) in &probe.channel_spl_dbc {
            role_bounds
                .entry(role)
                .and_modify(|(min_v, max_v, count)| {
                    if spl_dbc < *min_v {
                        *min_v = spl_dbc;
                    }
                    if spl_dbc > *max_v {
                        *max_v = spl_dbc;
                    }
                    *count += 1;
                })
                .or_insert((spl_dbc, spl_dbc, 1));
        }
    }

    let mut max_spread = 0.0_f64;
    for (min_v, max_v, count) in role_bounds.values() {
        if *count >= 2 {
            let spread = *max_v - *min_v;
            if spread > max_spread {
                max_spread = spread;
            }
        }
    }
    max_spread
}

pub fn solve_cinema_spl_and_delays(
    plan: &CinemaSplLfeCalibrationPlan,
) -> Result<CinemaSplCertificationSummary, CinemaSplCalibrationError> {
    validate_plan(plan)?;

    let sound_speed = speed_of_sound_m_per_s(plan.room_temp_celsius);
    let mut max_distance_m = 0.0_f64;
    for spec in plan.channels.values() {
        if spec.distance_to_ref_m > max_distance_m {
            max_distance_m = spec.distance_to_ref_m;
        }
    }

    let mut solutions = BTreeMap::new();
    let mut compliant_channels = 0usize;
    let mut max_spl_deviation_db = 0.0_f64;
    let mut lfe_inband_passed = true;

    for (&role, spec) in &plan.channels {
        let spl_error_db = spec.measured_spl_dbc - spec.target_spl_dbc;
        let abs_error = spl_error_db.abs();
        if abs_error > max_spl_deviation_db {
            max_spl_deviation_db = abs_error;
        }
        let recommended_trim_db = spec.current_trim_db - spl_error_db;
        let geometric_delay_ms = (max_distance_m - spec.distance_to_ref_m) / sound_speed * 1000.0;
        let total_delay_ms = geometric_delay_ms + spec.haas_extra_delay_ms;
        let spl_compliant = abs_error <= plan.spl_tolerance_db;
        let lfe_inband_compliant = if role == CinemaChannelRole::LfeSubwoofer {
            match spec.lfe_inband_offset_db {
                Some(offset) => {
                    (offset - REFERENCE_LFE_INBAND_OFFSET_DB).abs() <= plan.lfe_offset_tolerance_db
                }
                None => false,
            }
        } else {
            true
        };

        if role == CinemaChannelRole::LfeSubwoofer && !lfe_inband_compliant {
            lfe_inband_passed = false;
        }
        if spl_compliant && lfe_inband_compliant {
            compliant_channels += 1;
        }

        solutions.insert(
            role,
            ChannelCalibrationSolution {
                role,
                spl_error_db,
                recommended_trim_db,
                geometric_delay_ms,
                total_delay_ms,
                spl_compliant,
                lfe_inband_compliant,
            },
        );
    }

    let total_channels = solutions.len();
    let seat_to_seat_spread_db = compute_seat_to_seat_spread_db(plan);
    let certified_pass = compliant_channels == total_channels && lfe_inband_passed;

    Ok(CinemaSplCertificationSummary {
        layout: plan.layout,
        total_channels,
        compliant_channels,
        max_spl_deviation_db,
        seat_to_seat_spread_db,
        lfe_inband_passed,
        certified_pass,
        solutions,
    })
}

pub fn export_bchain_certification_csv(
    plan: &CinemaSplLfeCalibrationPlan,
) -> Result<String, CinemaSplCalibrationError> {
    let summary = solve_cinema_spl_and_delays(plan)?;
    let mut csv = String::from(
        "声道角色,距参考位米,目标声压dBC,实测声压dBC,声压误差dB,当前增益dB,建议增益dB,几何延时ms,Haas附加延时ms,总延时ms,LFE带内偏移dB,声压合规,LFE合规\n",
    );

    for (role, solution) in &summary.solutions {
        let Some(spec) = plan.channels.get(role) else {
            continue;
        };
        let lfe_text = match spec.lfe_inband_offset_db {
            Some(v) => format!("{v:.2}"),
            None => "-".to_string(),
        };
        let spl_status = if solution.spl_compliant {
            "合格"
        } else {
            "越界"
        };
        let lfe_status = if solution.lfe_inband_compliant {
            "合格"
        } else {
            "越界"
        };
        let _ = writeln!(
            csv,
            "{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.4},{:.4},{:.4},{},{},{}",
            role.label_zh(),
            spec.distance_to_ref_m,
            spec.target_spl_dbc,
            spec.measured_spl_dbc,
            solution.spl_error_db,
            spec.current_trim_db,
            solution.recommended_trim_db,
            solution.geometric_delay_ms,
            spec.haas_extra_delay_ms,
            solution.total_delay_ms,
            lfe_text,
            spl_status,
            lfe_status
        );
    }

    Ok(csv)
}
