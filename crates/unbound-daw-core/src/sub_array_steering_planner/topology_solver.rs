use std::collections::BTreeMap;

use super::polar_sim::{
    compute_beamwidth_minus6db_deg, compute_front_to_back_ratio_db, compute_stage_bleed_avg_db,
    evaluate_polar_response,
};
use super::types::{
    MAX_SUB_ELEMENTS, PolaritySign, SUB_ARRAY_SCHEMA_VERSION, SubArrayPlanRequest,
    SubArrayPlannerError, SubArraySteeringPlan, SubArrayTopology, SubElementNode,
};

const FBR_SAMPLE_FREQS_HZ: [u32; 7] = [32, 40, 50, 63, 80, 100, 125];

pub fn speed_of_sound_mps(temperature_c: f64) -> f64 {
    331.3 + 0.606 * temperature_c
}

fn validate_request(request: &SubArrayPlanRequest) -> Result<(), SubArrayPlannerError> {
    if request.schema_version != SUB_ARRAY_SCHEMA_VERSION {
        return Err(SubArrayPlannerError::SchemaVersionMismatch {
            expected: SUB_ARRAY_SCHEMA_VERSION,
            found: request.schema_version,
        });
    }
    if !request.spacing_m.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter("spacing_m"));
    }
    if !request.center_freq_hz.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter("center_freq_hz"));
    }
    if !request.arc_opening_deg.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter("arc_opening_deg"));
    }
    if !request.temperature_c.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter("temperature_c"));
    }
    if !request.rear_rejection_target_db.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter(
            "rear_rejection_target_db",
        ));
    }

    let min_elements = match request.topology {
        SubArrayTopology::BroadsideLine | SubArrayTopology::ElectronicArc => 1,
        SubArrayTopology::EndFireLine
        | SubArrayTopology::CardioidCsa
        | SubArrayTopology::GradientCardioid => 2,
    };
    if request.element_count < min_elements || request.element_count > MAX_SUB_ELEMENTS {
        return Err(SubArrayPlannerError::InvalidElementCount(
            request.element_count,
        ));
    }

    if !(0.25..=6.0).contains(&request.spacing_m) {
        return Err(SubArrayPlannerError::InvalidSpacing(request.spacing_m));
    }
    if !(25.0..=160.0).contains(&request.center_freq_hz) {
        return Err(SubArrayPlannerError::InvalidCenterFrequency(
            request.center_freq_hz,
        ));
    }
    if !(0.0..=150.0).contains(&request.arc_opening_deg) {
        return Err(SubArrayPlannerError::InvalidArcOpening(
            request.arc_opening_deg,
        ));
    }

    Ok(())
}

fn build_broadside_line(count: usize, spacing_m: f64) -> Vec<SubElementNode> {
    let center = ((count.saturating_sub(1)) as f64) * 0.5;
    let mut elements = Vec::with_capacity(count);
    for idx in 0..count {
        let pos_x_m = ((idx as f64) - center) * spacing_m;
        elements.push(SubElementNode {
            element_id: idx as u8,
            pos_x_m,
            pos_y_m: 0.0,
            delay_ms: 0.0,
            gain_db: 0.0,
            polarity: PolaritySign::Normal,
            rear_facing: false,
        });
    }
    elements
}

fn build_electronic_arc(
    count: usize,
    spacing_m: f64,
    arc_opening_deg: f64,
    speed_mps: f64,
) -> Vec<SubElementNode> {
    if count <= 1 || arc_opening_deg <= 0.0 {
        return build_broadside_line(count, spacing_m);
    }

    let half_width_m = (((count - 1) as f64) * spacing_m) * 0.5;
    let half_angle_rad = (arc_opening_deg * 0.5).to_radians();
    let virtual_radius_m = half_width_m / half_angle_rad.tan();
    let center = ((count - 1) as f64) * 0.5;

    let mut elements = Vec::with_capacity(count);
    for idx in 0..count {
        let pos_x_m = ((idx as f64) - center) * spacing_m;
        let path_delta_m = pos_x_m.hypot(virtual_radius_m) - virtual_radius_m;
        let delay_ms = (path_delta_m / speed_mps) * 1000.0;
        elements.push(SubElementNode {
            element_id: idx as u8,
            pos_x_m,
            pos_y_m: 0.0,
            delay_ms,
            gain_db: 0.0,
            polarity: PolaritySign::Normal,
            rear_facing: false,
        });
    }
    elements
}

fn build_end_fire_line(count: usize, spacing_m: f64, speed_mps: f64) -> Vec<SubElementNode> {
    let mut elements = Vec::with_capacity(count);
    for idx in 0..count {
        let pos_y_m = (idx as f64) * spacing_m;
        let delay_ms = (pos_y_m / speed_mps) * 1000.0;
        elements.push(SubElementNode {
            element_id: idx as u8,
            pos_x_m: 0.0,
            pos_y_m,
            delay_ms,
            gain_db: 0.0,
            polarity: PolaritySign::Normal,
            rear_facing: false,
        });
    }
    elements
}

fn build_cardioid_pair_array(
    count: usize,
    spacing_m: f64,
    speed_mps: f64,
    rear_count: usize,
    rear_facing_flag: bool,
) -> Vec<SubElementNode> {
    let clamped_rear = rear_count.clamp(1, count.saturating_sub(1));
    let front_count = count - clamped_rear;
    let rear_gain_db = 20.0 * ((front_count as f64) / (clamped_rear as f64)).log10();
    let rear_delay_ms = (spacing_m / speed_mps) * 1000.0;

    let mut elements = Vec::with_capacity(count);
    for idx in 0..front_count {
        let center_x = ((front_count.saturating_sub(1)) as f64) * 0.5;
        elements.push(SubElementNode {
            element_id: idx as u8,
            pos_x_m: ((idx as f64) - center_x) * spacing_m,
            pos_y_m: spacing_m,
            delay_ms: 0.0,
            gain_db: 0.0,
            polarity: PolaritySign::Normal,
            rear_facing: false,
        });
    }
    for r_idx in 0..clamped_rear {
        let center_x = ((clamped_rear.saturating_sub(1)) as f64) * 0.5;
        elements.push(SubElementNode {
            element_id: (front_count + r_idx) as u8,
            pos_x_m: ((r_idx as f64) - center_x) * spacing_m,
            pos_y_m: 0.0,
            delay_ms: rear_delay_ms,
            gain_db: rear_gain_db,
            polarity: PolaritySign::Inverted,
            rear_facing: rear_facing_flag,
        });
    }
    elements
}

fn build_elements_for_topology(
    request: &SubArrayPlanRequest,
    speed_mps: f64,
) -> Vec<SubElementNode> {
    match request.topology {
        SubArrayTopology::BroadsideLine => {
            build_broadside_line(request.element_count, request.spacing_m)
        }
        SubArrayTopology::ElectronicArc => build_electronic_arc(
            request.element_count,
            request.spacing_m,
            request.arc_opening_deg,
            speed_mps,
        ),
        SubArrayTopology::EndFireLine => {
            build_end_fire_line(request.element_count, request.spacing_m, speed_mps)
        }
        SubArrayTopology::CardioidCsa => {
            let rear_count = if request.element_count.is_multiple_of(3) {
                request.element_count / 3
            } else {
                (request.element_count / 2).max(1)
            };
            build_cardioid_pair_array(
                request.element_count,
                request.spacing_m,
                speed_mps,
                rear_count,
                true,
            )
        }
        SubArrayTopology::GradientCardioid => {
            let rear_count = (request.element_count / 2).max(1);
            build_cardioid_pair_array(
                request.element_count,
                request.spacing_m,
                speed_mps,
                rear_count,
                false,
            )
        }
    }
}

pub fn synthesize_sub_array_plan(
    request: &SubArrayPlanRequest,
) -> Result<SubArraySteeringPlan, SubArrayPlannerError> {
    validate_request(request)?;

    let speed_mps = speed_of_sound_mps(request.temperature_c);
    if !speed_mps.is_finite() || speed_mps <= 0.0 {
        return Err(SubArrayPlannerError::NonFiniteParameter("temperature_c"));
    }

    let elements = build_elements_for_topology(request, speed_mps);
    let polar_bins = evaluate_polar_response(&elements, request.center_freq_hz, speed_mps)?;
    let front_to_back_ratio_db = compute_front_to_back_ratio_db(&polar_bins);
    let beamwidth_minus6db_deg = compute_beamwidth_minus6db_deg(&polar_bins);
    let stage_bleed_avg_db = compute_stage_bleed_avg_db(&polar_bins);

    let mut freq_fbr_curve_db = BTreeMap::new();
    for freq_hz in FBR_SAMPLE_FREQS_HZ {
        let bins = evaluate_polar_response(&elements, freq_hz as f64, speed_mps)?;
        let fbr = compute_front_to_back_ratio_db(&bins);
        freq_fbr_curve_db.insert(freq_hz, fbr);
    }

    Ok(SubArraySteeringPlan {
        schema_version: SUB_ARRAY_SCHEMA_VERSION,
        topology: request.topology,
        center_freq_hz: request.center_freq_hz,
        speed_of_sound_mps: speed_mps,
        elements,
        polar_bins,
        front_to_back_ratio_db,
        beamwidth_minus6db_deg,
        stage_bleed_avg_db,
        freq_fbr_curve_db,
    })
}
