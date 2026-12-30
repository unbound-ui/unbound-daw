use super::types::{
    CabinetWorldPose, LINE_ARRAY_SCHEMA_VERSION, LineArrayRiggingDocument, LineArrayRiggingError,
    MAX_ARRAY_CABINETS, MAX_AUDIENCE_PLANES, RiggingMechanicalReport, RiggingSuspensionMode,
};

pub(crate) const MIN_SPLAY_DEG: f64 = 0.0;
pub(crate) const MAX_SPLAY_DEG: f64 = 15.0;
const BUMPER_PICK_SPAN_M: f64 = 1.6;
const BUMPER_FRONT_PICK_X_M: f64 = BUMPER_PICK_SPAN_M * 0.5;
const BUMPER_REAR_PICK_X_M: f64 = -BUMPER_PICK_SPAN_M * 0.5;

pub(crate) fn ensure_finite(value: f64, field: &'static str) -> Result<(), LineArrayRiggingError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(LineArrayRiggingError::NonFiniteParameter(field))
    }
}

pub(crate) fn validate_document_basic(
    doc: &LineArrayRiggingDocument,
) -> Result<(), LineArrayRiggingError> {
    if doc.schema_version != LINE_ARRAY_SCHEMA_VERSION {
        return Err(LineArrayRiggingError::SchemaVersionMismatch {
            expected: LINE_ARRAY_SCHEMA_VERSION,
            found: doc.schema_version,
        });
    }
    let cab_count = doc.cabinets.len();
    if cab_count == 0 || cab_count > MAX_ARRAY_CABINETS {
        return Err(LineArrayRiggingError::InvalidCabinetCount(cab_count));
    }
    let plane_count = doc.audience_planes.len();
    if plane_count == 0 || plane_count > MAX_AUDIENCE_PLANES {
        return Err(LineArrayRiggingError::InvalidAudiencePlaneCount(
            plane_count,
        ));
    }

    ensure_finite(doc.trim_height_m, "trim_height_m")?;
    ensure_finite(doc.bumper_tilt_deg, "bumper_tilt_deg")?;
    ensure_finite(doc.bumper_weight_kg, "bumper_weight_kg")?;
    ensure_finite(doc.max_rated_load_kg, "max_rated_load_kg")?;
    ensure_finite(doc.safety_factor_min, "safety_factor_min")?;
    ensure_finite(doc.atmosphere.temperature_c, "atmosphere.temperature_c")?;
    ensure_finite(
        doc.atmosphere.relative_humidity_pct,
        "atmosphere.relative_humidity_pct",
    )?;
    ensure_finite(doc.atmosphere.pressure_kpa, "atmosphere.pressure_kpa")?;

    if doc.bumper_weight_kg < 0.0 {
        return Err(LineArrayRiggingError::NonFiniteParameter(
            "bumper_weight_kg",
        ));
    }
    if doc.max_rated_load_kg <= 0.0 {
        return Err(LineArrayRiggingError::RiggingOverload);
    }
    if doc.safety_factor_min <= 0.0 {
        return Err(LineArrayRiggingError::NonFiniteParameter(
            "safety_factor_min",
        ));
    }

    for cab in &doc.cabinets {
        ensure_finite(cab.splay_deg, "cabinets.splay_deg")?;
        if !(MIN_SPLAY_DEG..=MAX_SPLAY_DEG).contains(&cab.splay_deg) {
            return Err(LineArrayRiggingError::InvalidSplayAngle(cab.splay_deg));
        }
        ensure_finite(cab.weight_kg, "cabinets.weight_kg")?;
        ensure_finite(cab.height_m, "cabinets.height_m")?;
        ensure_finite(
            cab.nominal_dispersion_v_deg,
            "cabinets.nominal_dispersion_v_deg",
        )?;
        ensure_finite(cab.max_spl_1m_db, "cabinets.max_spl_1m_db")?;
        ensure_finite(cab.gain_trim_db, "cabinets.gain_trim_db")?;
        ensure_finite(cab.hf_compensation_db, "cabinets.hf_compensation_db")?;
        if cab.weight_kg <= 0.0 {
            return Err(LineArrayRiggingError::NonFiniteParameter(
                "cabinets.weight_kg",
            ));
        }
        if cab.height_m <= 0.0 {
            return Err(LineArrayRiggingError::NonFiniteParameter(
                "cabinets.height_m",
            ));
        }
        if cab.nominal_dispersion_v_deg <= 0.0 {
            return Err(LineArrayRiggingError::NonFiniteParameter(
                "cabinets.nominal_dispersion_v_deg",
            ));
        }
    }

    for plane in &doc.audience_planes {
        ensure_finite(plane.start_x_m, "audience_planes.start_x_m")?;
        ensure_finite(plane.start_z_m, "audience_planes.start_z_m")?;
        ensure_finite(plane.end_x_m, "audience_planes.end_x_m")?;
        ensure_finite(plane.end_z_m, "audience_planes.end_z_m")?;
        ensure_finite(plane.ear_height_m, "audience_planes.ear_height_m")?;
    }

    Ok(())
}

pub fn solve_rigging_mechanics(
    doc: &LineArrayRiggingDocument,
) -> Result<RiggingMechanicalReport, LineArrayRiggingError> {
    validate_document_basic(doc)?;

    let mut poses = Vec::with_capacity(doc.cabinets.len());
    let mut cumulative_tilt_deg = doc.bumper_tilt_deg;
    let mut cursor_x = 0.0_f64;
    let mut cursor_z = doc.trim_height_m;

    let mut total_weight_kg = doc.bumper_weight_kg;
    let mut weighted_x = 0.0_f64;
    let mut weighted_z = doc.bumper_weight_kg * doc.trim_height_m;
    let mut lowest_cabinet_trim_m = doc.trim_height_m;

    for (idx, cab) in doc.cabinets.iter().enumerate() {
        if idx > 0 {
            cumulative_tilt_deg += cab.splay_deg;
        }
        let tilt_rad = cumulative_tilt_deg.to_radians();
        let dir_x = -tilt_rad.sin();
        let dir_z = -tilt_rad.cos();

        let half_h = cab.height_m * 0.5;
        let center_x = cursor_x + dir_x * half_h;
        let center_z = cursor_z + dir_z * half_h;

        let bottom_z = cursor_z + dir_z * cab.height_m;
        if bottom_z < lowest_cabinet_trim_m {
            lowest_cabinet_trim_m = bottom_z;
        }
        if center_z < lowest_cabinet_trim_m {
            lowest_cabinet_trim_m = center_z;
        }

        total_weight_kg += cab.weight_kg;
        weighted_x += cab.weight_kg * center_x;
        weighted_z += cab.weight_kg * center_z;

        poses.push(CabinetWorldPose {
            cabinet_index: cab.cabinet_index,
            pos_x_m: center_x,
            pos_z_m: center_z,
            cumulative_tilt_deg,
        });

        cursor_x += dir_x * cab.height_m;
        cursor_z += dir_z * cab.height_m;
    }

    let center_of_gravity_x_m = weighted_x / total_weight_kg;
    let center_of_gravity_z_m = weighted_z / total_weight_kg;

    let (front_motor_load_kg, rear_motor_load_kg) = match doc.suspension_mode {
        RiggingSuspensionMode::SinglePointPick => (total_weight_kg, 0.0),
        RiggingSuspensionMode::GroundStackBase => (0.0, 0.0),
        RiggingSuspensionMode::DualPointFrontRear => {
            let front_ratio = (center_of_gravity_x_m - BUMPER_REAR_PICK_X_M)
                / (BUMPER_FRONT_PICK_X_M - BUMPER_REAR_PICK_X_M);
            let raw_front = total_weight_kg * front_ratio;
            let front_clamped = raw_front.clamp(0.0, total_weight_kg);
            let rear_balanced = total_weight_kg - front_clamped;
            (front_clamped, rear_balanced)
        }
    };

    let achieved_safety_factor = doc.max_rated_load_kg / total_weight_kg;
    let load_compliant =
        total_weight_kg <= doc.max_rated_load_kg && achieved_safety_factor >= doc.safety_factor_min;

    if !load_compliant {
        return Err(LineArrayRiggingError::RiggingOverload);
    }

    Ok(RiggingMechanicalReport {
        total_weight_kg,
        front_motor_load_kg,
        rear_motor_load_kg,
        center_of_gravity_x_m,
        center_of_gravity_z_m,
        lowest_cabinet_trim_m,
        achieved_safety_factor,
        load_compliant,
        poses,
    })
}
