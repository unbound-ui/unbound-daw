use super::types::{
    FocalLawBeam, MAX_SECTORIAL_BEAMS, PautProbeModelError, UltrasonicPautProbeModel,
    WavePropagationMode,
};

const MM_PER_M_TO_NS: f64 = 1.0e6;
const FERMAT_BISECTION_STEPS: usize = 64;

pub fn snell_refracted_angle_deg(
    incident_deg: f64,
    v_wedge_m_s: f64,
    v_material_m_s: f64,
) -> Result<f64, PautProbeModelError> {
    if !incident_deg.is_finite()
        || !v_wedge_m_s.is_finite()
        || !v_material_m_s.is_finite()
        || v_wedge_m_s <= 0.0
        || v_material_m_s <= 0.0
        || !(0.0..90.0).contains(&incident_deg)
    {
        return Err(PautProbeModelError::InvalidAcousticParameter);
    }
    let sin_r = incident_deg.to_radians().sin() * (v_material_m_s / v_wedge_m_s);
    if !sin_r.is_finite() || sin_r >= 1.0 {
        return Err(PautProbeModelError::CriticalAngleExceeded);
    }
    Ok(sin_r.asin().to_degrees())
}

fn material_velocity_m_s(model: &UltrasonicPautProbeModel) -> f64 {
    match model.scan_plan.wave_mode {
        WavePropagationMode::Longitudinal | WavePropagationMode::CreepingWave => {
            model.material.longitudinal_velocity_m_s
        }
        WavePropagationMode::ShearVertical => model.material.shear_velocity_m_s,
    }
}

fn active_element_indices(model: &UltrasonicPautProbeModel) -> Vec<u16> {
    let aperture = usize::from(model.probe.active_aperture);
    let mut selected: Vec<u16> = model
        .probe
        .enabled_elements
        .iter()
        .copied()
        .filter(|&idx| idx < model.probe.element_count)
        .take(aperture)
        .collect();
    if selected.len() < aperture {
        selected.clear();
        for idx in 0..model.probe.active_aperture {
            selected.push(idx);
        }
    }
    selected
}

fn solve_fermat_refraction_tof_ns(
    elem_x_mm: f64,
    elem_height_mm: f64,
    focus_x_mm: f64,
    focus_depth_mm: f64,
    v_wedge_m_s: f64,
    v_mat_m_s: f64,
) -> f64 {
    if elem_height_mm <= 1.0e-12 {
        let dist_mat = (focus_x_mm - elem_x_mm).hypot(focus_depth_mm);
        return (dist_mat * MM_PER_M_TO_NS) / v_mat_m_s;
    }
    let mut lo = elem_x_mm.min(focus_x_mm);
    let mut hi = elem_x_mm.max(focus_x_mm);
    if (hi - lo).abs() > 1.0e-15 {
        for _ in 0..FERMAT_BISECTION_STEPS {
            let mid = 0.5 * (lo + hi);
            let dx1 = mid - elem_x_mm;
            let dx2 = focus_x_mm - mid;
            let sin1 = dx1 / dx1.hypot(elem_height_mm);
            let sin2 = dx2 / dx2.hypot(focus_depth_mm);
            let deriv = (sin1 / v_wedge_m_s) - (sin2 / v_mat_m_s);
            if deriv < 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }
    let x_int = 0.5 * (lo + hi);
    let dist_wedge = (x_int - elem_x_mm).hypot(elem_height_mm);
    let dist_mat = (focus_x_mm - x_int).hypot(focus_depth_mm);
    (dist_wedge * MM_PER_M_TO_NS) / v_wedge_m_s + (dist_mat * MM_PER_M_TO_NS) / v_mat_m_s
}

pub fn compute_sectorial_focal_laws(
    model: &UltrasonicPautProbeModel,
) -> Result<Vec<FocalLawBeam>, PautProbeModelError> {
    model.validate()?;

    let span = model.scan_plan.end_angle_deg - model.scan_plan.start_angle_deg;
    let step_count = (span / model.scan_plan.angle_step_deg + 1.0e-9).floor() as usize;
    let beam_count = step_count + 1;
    if beam_count > MAX_SECTORIAL_BEAMS {
        return Err(PautProbeModelError::BeamCapacityExceeded);
    }

    let v_wedge = model.wedge.wedge_velocity_m_s;
    let v_mat = material_velocity_m_s(model);
    let active_indices = active_element_indices(model);
    if active_indices.is_empty() {
        return Err(PautProbeModelError::InvalidElementAperture);
    }

    let alpha_rad = model.wedge.nominal_angle_deg.to_radians();
    let cos_alpha = alpha_rad.cos();
    let sin_alpha = alpha_rad.sin();

    let first_idx = f64::from(active_indices[0]);
    let last_idx = f64::from(active_indices[active_indices.len() - 1]);
    let center_idx = 0.5 * (first_idx + last_idx);

    let mut elem_coords: Vec<(f64, f64)> = Vec::with_capacity(active_indices.len());
    let mut height_sum = 0.0_f64;
    for &idx in &active_indices {
        let idx_f = f64::from(idx);
        let x_mm = (idx_f - center_idx) * model.probe.pitch_mm * cos_alpha;
        let h_mm = model.wedge.first_element_height_mm + idx_f * model.probe.pitch_mm * sin_alpha;
        if !x_mm.is_finite() || !h_mm.is_finite() || h_mm < 0.0 {
            return Err(PautProbeModelError::InvalidAcousticParameter);
        }
        elem_coords.push((x_mm, h_mm));
        height_sum += h_mm;
    }
    let center_height_mm = height_sum / (elem_coords.len() as f64);
    let focus_depth_mm = model.scan_plan.focus_depth_mm;

    let mut beams = Vec::with_capacity(beam_count);
    for beam_idx in 0..beam_count {
        let raw_angle =
            model.scan_plan.start_angle_deg + (beam_idx as f64) * model.scan_plan.angle_step_deg;
        let refracted_angle_deg = raw_angle.min(model.scan_plan.end_angle_deg);
        let refracted_rad = refracted_angle_deg.to_radians();

        let sin_incident = refracted_rad.sin() * (v_wedge / v_mat);
        if !sin_incident.is_finite() || sin_incident.abs() >= 1.0 {
            return Err(PautProbeModelError::CriticalAngleExceeded);
        }
        let incident_rad = sin_incident.asin();
        let wedge_incident_angle_deg = incident_rad.to_degrees();

        let entry_x_mm = center_height_mm * incident_rad.tan();
        let focus_x_mm = entry_x_mm + focus_depth_mm * refracted_rad.tan();

        let mut tofs_ns = Vec::with_capacity(elem_coords.len());
        let mut max_tof_ns = 0.0_f64;
        for &(x_mm, h_mm) in &elem_coords {
            let tof_ns = solve_fermat_refraction_tof_ns(
                x_mm,
                h_mm,
                focus_x_mm,
                focus_depth_mm,
                v_wedge,
                v_mat,
            );
            if !tof_ns.is_finite() || tof_ns < 0.0 {
                return Err(PautProbeModelError::InvalidAcousticParameter);
            }
            if tof_ns > max_tof_ns {
                max_tof_ns = tof_ns;
            }
            tofs_ns.push(tof_ns);
        }

        let element_delays_ns: Vec<f64> = tofs_ns
            .into_iter()
            .map(|tof_ns| (max_tof_ns - tof_ns).max(0.0))
            .collect();

        beams.push(FocalLawBeam {
            beam_index: beam_idx as u16,
            refracted_angle_deg,
            wedge_incident_angle_deg,
            element_delays_ns,
            total_tof_offset_ns: max_tof_ns,
        });
    }

    Ok(beams)
}
