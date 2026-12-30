use super::{
    BearingFaultKind, BearingGeometrySpec, DetectedSpectralPeak, INDUSTRIAL_FAULT_MODEL_EXTRA_KEY,
    INDUSTRIAL_FAULT_SCHEMA_VERSION, IndustrialMachineFaultModel, MAX_MACHINE_ASSETS,
    MAX_SPECTRUM_PEAKS, MachineAssetSpec, MachineClass, MachineFaultModelError,
    compute_fault_frequencies, fnv1a_64,
};
use std::fs;
use std::path::Path;

fn bearing_6205() -> BearingGeometrySpec {
    BearingGeometrySpec {
        rolling_element_count: 9,
        ball_diameter_mm: 7.938,
        pitch_diameter_mm: 39.04,
        contact_angle_deg: 0.0,
    }
}

fn sample_asset(asset_id: &str, gear_tooth_count: Option<u32>) -> MachineAssetSpec {
    MachineAssetSpec {
        asset_id: asset_id.to_string(),
        display_name: "一号主泵电机".to_string(),
        machine_class: MachineClass::NuclearMainPump,
        rated_rpm: 1800.0,
        bearing: bearing_6205(),
        gear_tooth_count,
        harmonic_tolerance_pct: 2.0,
    }
}

#[test]
fn bearing_kinematics_exactness() -> Result<(), MachineFaultModelError> {
    let bearing = bearing_6205();
    let freqs = compute_fault_frequencies(1800.0, &bearing, Some(24))?;
    let ratio = 7.938_f64 / 39.04_f64;
    let shaft = 30.0_f64;
    let expected_bpfo = 4.5 * shaft * (1.0 - ratio);
    let expected_bpfi = 4.5 * shaft * (1.0 + ratio);
    let expected_bsf = 0.5 * (39.04_f64 / 7.938_f64) * shaft * (1.0 - ratio * ratio);
    let expected_ftf = 0.5 * shaft * (1.0 - ratio);
    let expected_gmf = 720.0_f64;
    assert!((freqs.shaft_hz - shaft).abs() <= 1e-4);
    assert!((freqs.bpfo_hz - expected_bpfo).abs() <= 1e-4);
    assert!((freqs.bpfi_hz - expected_bpfi).abs() <= 1e-4);
    assert!((freqs.bsf_hz - expected_bsf).abs() <= 1e-4);
    assert!((freqs.ftf_hz - expected_ftf).abs() <= 1e-4);
    assert!(
        freqs
            .gmf_hz
            .is_some_and(|v| (v - expected_gmf).abs() <= 1e-4)
    );
    assert_eq!(
        INDUSTRIAL_FAULT_MODEL_EXTRA_KEY,
        "industrial_machine_fault_model_v1"
    );
    assert_eq!(INDUSTRIAL_FAULT_SCHEMA_VERSION, 1);
    Ok(())
}

#[test]
fn invalid_geometry_rejection() {
    assert_eq!(
        compute_fault_frequencies(0.0, &bearing_6205(), None),
        Err(MachineFaultModelError::InvalidRpm)
    );
    assert_eq!(
        compute_fault_frequencies(f64::NAN, &bearing_6205(), None),
        Err(MachineFaultModelError::InvalidRpm)
    );
    let too_few_balls = BearingGeometrySpec {
        rolling_element_count: 2,
        ..bearing_6205()
    };
    assert!(matches!(
        compute_fault_frequencies(1800.0, &too_few_balls, None),
        Err(MachineFaultModelError::InvalidBearingGeometry(_))
    ));
    let inverted_diameters = BearingGeometrySpec {
        ball_diameter_mm: 40.0,
        pitch_diameter_mm: 39.04,
        ..bearing_6205()
    };
    assert!(matches!(
        compute_fault_frequencies(1800.0, &inverted_diameters, None),
        Err(MachineFaultModelError::InvalidBearingGeometry(_))
    ));
    let bad_angle = BearingGeometrySpec {
        contact_angle_deg: 90.0,
        ..bearing_6205()
    };
    assert!(matches!(
        compute_fault_frequencies(1800.0, &bad_angle, None),
        Err(MachineFaultModelError::InvalidBearingGeometry(_))
    ));
    assert!(matches!(
        compute_fault_frequencies(1800.0, &bearing_6205(), Some(0)),
        Err(MachineFaultModelError::InvalidBearingGeometry(_))
    ));
}

#[test]
fn harmonic_peak_matching() -> Result<(), MachineFaultModelError> {
    let mut model = IndustrialMachineFaultModel::default_nuclear_pump_fleet();
    model
        .assets
        .insert("pump-01".to_string(), sample_asset("pump-01", Some(24)));
    let freqs = compute_fault_frequencies(1800.0, &bearing_6205(), Some(24))?;
    let peaks = vec![
        DetectedSpectralPeak {
            frequency_hz: freqs.bpfo_hz * 1.01,
            amplitude_dbfs: -18.5,
        },
        DetectedSpectralPeak {
            frequency_hz: freqs.bpfo_hz * 2.0 * 0.99,
            amplitude_dbfs: -24.0,
        },
        DetectedSpectralPeak {
            frequency_hz: 720.0 * 1.005,
            amplitude_dbfs: -12.0,
        },
        DetectedSpectralPeak {
            frequency_hz: 30.0,
            amplitude_dbfs: -10.0,
        },
        DetectedSpectralPeak {
            frequency_hz: 60.0,
            amplitude_dbfs: -15.0,
        },
        DetectedSpectralPeak {
            frequency_hz: 500.0,
            amplitude_dbfs: -45.0,
        },
        DetectedSpectralPeak {
            frequency_hz: f64::NAN,
            amplitude_dbfs: -10.0,
        },
    ];
    let matches = model.match_spectral_peaks("pump-01", &peaks, 3)?;
    assert!(matches.iter().any(|m| {
        m.fault_kind == BearingFaultKind::OuterRaceBpfo
            && m.harmonic_order == 1
            && m.error_pct <= 2.0
    }));
    assert!(matches.iter().any(|m| {
        m.fault_kind == BearingFaultKind::OuterRaceBpfo
            && m.harmonic_order == 2
            && m.error_pct <= 2.0
    }));
    assert!(
        matches
            .iter()
            .any(|m| { m.fault_kind == BearingFaultKind::GearMeshGmf && m.harmonic_order == 1 })
    );
    assert!(
        matches.iter().any(|m| {
            m.fault_kind == BearingFaultKind::ShaftUnbalance1x && m.harmonic_order == 1
        })
    );
    assert!(matches.iter().any(|m| {
        m.fault_kind == BearingFaultKind::ShaftMisalignment2x && m.harmonic_order == 1
    }));
    assert!(!matches.iter().any(|m| (m.observed_hz - 500.0).abs() < 1e-6));
    assert!(!matches.iter().any(|m| !m.observed_hz.is_finite()));

    let overflow_peaks = vec![
        DetectedSpectralPeak {
            frequency_hz: 30.0,
            amplitude_dbfs: -20.0,
        };
        MAX_SPECTRUM_PEAKS + 1
    ];
    assert_eq!(
        model.match_spectral_peaks("pump-01", &overflow_peaks, 2),
        Err(MachineFaultModelError::PeakCapacityExceeded)
    );
    assert_eq!(
        model.match_spectral_peaks("missing", &peaks, 2),
        Err(MachineFaultModelError::AssetNotFound("missing".to_string()))
    );
    Ok(())
}

#[test]
fn fnv1a_64_roundtrip_and_tamper() -> Result<(), MachineFaultModelError> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    let mut model = IndustrialMachineFaultModel::default_nuclear_pump_fleet();
    model.plant_name = "大亚湾一号机组".to_string();
    model
        .assets
        .insert("pump-01".to_string(), sample_asset("pump-01", Some(24)));
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    let json = model.to_extra_field_json()?;
    let decoded = IndustrialMachineFaultModel::from_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let tampered = json.replacen("大亚湾一号机组", "大亚湾二号机组", 1);
    assert_ne!(tampered, json);
    assert!(matches!(
        IndustrialMachineFaultModel::from_extra_field_json(&tampered),
        Err(MachineFaultModelError::ChecksumMismatch { .. })
    ));

    let mut oversized = IndustrialMachineFaultModel::default_nuclear_pump_fleet();
    for idx in 0..=MAX_MACHINE_ASSETS {
        let id = format!("pump-{idx:02}");
        oversized.assets.insert(id.clone(), sample_asset(&id, None));
    }
    assert_eq!(
        oversized.validate(),
        Err(MachineFaultModelError::AssetCapacityExceeded)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("industrial_machine_fault_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let banned_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];
    let mut file_count = 0usize;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        if content.contains(line_comment) || content.contains(block_comment) {
            return Err(format!("检测到禁止的注释：{path:?}"));
        }
        for token in banned_tokens {
            if content.contains(token) {
                return Err(format!("检测到禁用词 {token}：{path:?}"));
            }
        }
        for word in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            if word == concat!("g", "en") {
                return Err(format!("检测到保留字：{path:?}"));
            }
        }
    }
    assert!(file_count >= 6);
    Ok(())
}
