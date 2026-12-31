use super::{
    MAX_PAUT_ELEMENTS, MAX_SECTORIAL_BEAMS, PautProbeModelError, ULTRASONIC_PAUT_EXTRA_KEY,
    ULTRASONIC_PAUT_SCHEMA_VERSION, UltrasonicPautProbeModel, WavePropagationMode,
    compute_sectorial_focal_laws, fnv1a_64, snell_refracted_angle_deg,
};
use std::fs;
use std::path::Path;

fn is_ident_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn contains_standalone_word(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return false;
    }
    let mut i = 0usize;
    while i + n.len() <= h.len() {
        if &h[i..i + n.len()] == n {
            let left_ok = i == 0 || !is_ident_char(h[i - 1]);
            let right_ok = i + n.len() == h.len() || !is_ident_char(h[i + n.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn snell_refraction_and_critical_angle() {
    let angle_res = snell_refracted_angle_deg(36.0, 2337.0, 3240.0);
    assert!(angle_res.is_ok());
    let Ok(refracted_deg) = angle_res else {
        return;
    };
    assert!((refracted_deg - 54.578).abs() <= 0.05);

    let zero_res = snell_refracted_angle_deg(0.0, 2337.0, 3240.0);
    assert!(zero_res.is_ok());
    if let Ok(zero_deg) = zero_res {
        assert!(zero_deg.abs() <= 1.0e-12);
    }

    assert_eq!(
        snell_refracted_angle_deg(46.2, 2337.0, 3240.0),
        Err(PautProbeModelError::CriticalAngleExceeded)
    );
    assert_eq!(
        snell_refracted_angle_deg(60.0, 2337.0, 3240.0),
        Err(PautProbeModelError::CriticalAngleExceeded)
    );
    assert_eq!(
        snell_refracted_angle_deg(-5.0, 2337.0, 3240.0),
        Err(PautProbeModelError::InvalidAcousticParameter)
    );
    assert_eq!(
        snell_refracted_angle_deg(90.0, 2337.0, 3240.0),
        Err(PautProbeModelError::InvalidAcousticParameter)
    );
    assert_eq!(
        snell_refracted_angle_deg(36.0, 0.0, 3240.0),
        Err(PautProbeModelError::InvalidAcousticParameter)
    );
}

#[test]
fn sectorial_focal_law_symmetry() {
    let mut flat_model = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    flat_model.wedge.nominal_angle_deg = 0.0;
    flat_model.wedge.first_element_height_mm = 10.0;
    flat_model.scan_plan.start_angle_deg = -30.0;
    flat_model.scan_plan.end_angle_deg = 30.0;
    flat_model.scan_plan.angle_step_deg = 15.0;
    flat_model.scan_plan.focus_depth_mm = 25.0;
    flat_model.scan_plan.wave_mode = WavePropagationMode::Longitudinal;

    let laws_res = compute_sectorial_focal_laws(&flat_model);
    assert!(laws_res.is_ok());
    let Ok(laws) = laws_res else {
        return;
    };
    assert_eq!(laws.len(), 5);

    let center_beam = &laws[2];
    assert!(center_beam.refracted_angle_deg.abs() <= 1.0e-12);
    assert!(center_beam.wedge_incident_angle_deg.abs() <= 1.0e-12);
    assert_eq!(center_beam.element_delays_ns.len(), 16);
    for idx in 0..8 {
        let left = center_beam.element_delays_ns[idx];
        let right = center_beam.element_delays_ns[15 - idx];
        assert!((left - right).abs() <= 1.0e-6);
    }
    assert!(center_beam.element_delays_ns[0].abs() <= 1.0e-6);
    assert!(center_beam.element_delays_ns[7] > center_beam.element_delays_ns[0]);

    let neg_beam = &laws[0];
    let pos_beam = &laws[4];
    assert!((neg_beam.refracted_angle_deg + pos_beam.refracted_angle_deg).abs() <= 1.0e-9);
    assert!((neg_beam.total_tof_offset_ns - pos_beam.total_tof_offset_ns).abs() <= 1.0e-6);
    for idx in 0..16 {
        let left = neg_beam.element_delays_ns[idx];
        let right = pos_beam.element_delays_ns[15 - idx];
        assert!((left - right).abs() <= 1.0e-6);
    }

    let default_model = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    let default_laws_res = compute_sectorial_focal_laws(&default_model);
    assert!(default_laws_res.is_ok());
    if let Ok(default_laws) = default_laws_res {
        assert_eq!(default_laws.len(), 31);
        for (idx, beam) in default_laws.iter().enumerate() {
            assert_eq!(usize::from(beam.beam_index), idx);
            assert_eq!(beam.element_delays_ns.len(), 16);
            assert!(beam.total_tof_offset_ns > 0.0);
            assert!(
                beam.element_delays_ns
                    .iter()
                    .all(|d| d.is_finite() && *d >= 0.0)
            );
        }
    }
}

#[test]
fn invalid_probe_and_velocity_errors() {
    let mut bad_aperture = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    bad_aperture.probe.active_aperture = 32;
    assert_eq!(
        bad_aperture.validate(),
        Err(PautProbeModelError::InvalidElementAperture)
    );

    let mut too_many_elements = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    too_many_elements.probe.element_count = (MAX_PAUT_ELEMENTS + 1) as u16;
    assert_eq!(
        too_many_elements.validate(),
        Err(PautProbeModelError::InvalidElementAperture)
    );

    let mut bad_velocity = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    bad_velocity.material.shear_velocity_m_s = -100.0;
    assert_eq!(
        bad_velocity.validate(),
        Err(PautProbeModelError::InvalidAcousticParameter)
    );

    let mut bad_pitch = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    bad_pitch.probe.pitch_mm = f64::NAN;
    assert_eq!(
        bad_pitch.validate(),
        Err(PautProbeModelError::InvalidAcousticParameter)
    );

    let mut bad_plan = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    bad_plan.scan_plan.start_angle_deg = 70.0;
    bad_plan.scan_plan.end_angle_deg = 40.0;
    assert_eq!(
        bad_plan.validate(),
        Err(PautProbeModelError::InvalidSectorialPlan)
    );

    let mut too_many_beams = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    too_many_beams.scan_plan.start_angle_deg = 10.0;
    too_many_beams.scan_plan.end_angle_deg = 74.0;
    too_many_beams.scan_plan.angle_step_deg = 1.0;
    assert_eq!(
        compute_sectorial_focal_laws(&too_many_beams),
        Err(PautProbeModelError::BeamCapacityExceeded)
    );
    assert_eq!(MAX_SECTORIAL_BEAMS, 64);

    let mut critical_plan = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    critical_plan.wedge.wedge_velocity_m_s = 6000.0;
    critical_plan.material.shear_velocity_m_s = 3240.0;
    critical_plan.scan_plan.start_angle_deg = 40.0;
    critical_plan.scan_plan.end_angle_deg = 50.0;
    assert_eq!(
        compute_sectorial_focal_laws(&critical_plan),
        Err(PautProbeModelError::CriticalAngleExceeded)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() {
    assert_eq!(ULTRASONIC_PAUT_EXTRA_KEY, "ultrasonic_paut_probe_model_v1");
    assert_eq!(ULTRASONIC_PAUT_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_ne!(fnv1a_64(b"paut-a"), fnv1a_64(b"paut-b"));

    let mut model = UltrasonicPautProbeModel::default_carbon_steel_5mhz_16e();
    model
        .calibration_notes_zh
        .insert(String::from("试块"), String::from("标准碳钢对比试块"));
    let digest_res = model.recompute_checksum();
    assert!(digest_res.is_ok());
    let Ok(digest) = digest_res else {
        return;
    };
    assert_eq!(model.checksum_fnv1a_64, digest);
    assert!(model.verify_checksum().is_ok());

    let encoded_res = model.to_extra_field_json();
    assert!(encoded_res.is_ok());
    let Ok(encoded) = encoded_res else {
        return;
    };

    let decoded_res = UltrasonicPautProbeModel::from_extra_field_json(&encoded);
    assert!(decoded_res.is_ok());
    if let Ok(decoded) = decoded_res {
        assert_eq!(decoded, model);
    }

    let tampered = encoded.replacen("5L16-A10", "5L16-A11", 1);
    assert_ne!(tampered, encoded);
    let tamper_res = UltrasonicPautProbeModel::from_extra_field_json(&tampered);
    assert!(matches!(
        tamper_res,
        Err(PautProbeModelError::ChecksumMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("ultrasonic_paut_probe_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let line_comment = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let banned_tokens = [
        line_comment,
        block_open,
        block_close,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["Draw2dColor", "::Rgba"].concat(),
    ];
    let banned_word = ["g", "en"].concat();

    let mut checked_files = 0usize;
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            continue;
        };
        for token in &banned_tokens {
            assert!(
                !content.contains(token.as_str()),
                "文件 {} 命中禁用标记 {}",
                path.display(),
                token
            );
        }
        assert!(
            !contains_standalone_word(&content, &banned_word),
            "文件 {} 命中保留字标识符 {}",
            path.display(),
            banned_word
        );
        checked_files += 1;
    }
    assert_eq!(checked_files, 5);
}
