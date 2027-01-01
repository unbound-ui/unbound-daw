use super::{
    GainNormalizationMode, Mat3, SpeakerId, SpeakerLayoutPreset, SpeakerNode, VbapConfig,
    VbapTripletError, VbapTripletSet, Vec3, normalize_triplet_gains, preset_speakers,
};

#[test]
fn spherical_roundtrip_and_basis_operations() -> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        (0.0, 0.0),
        (90.0, 0.0),
        (-90.0, 0.0),
        (35.0, 42.5),
        (-135.0, -25.0),
        (0.0, 90.0),
    ];
    for (az, el) in cases {
        let v = Vec3::from_spherical_deg(az, el)?;
        assert!((v.norm() - 1.0).abs() < 1.0e-11);
        let (az_out, el_out) = v.to_spherical_deg()?;
        assert!((el_out - el).abs() < 1.0e-9);
        if el.abs() < 89.9 {
            assert!((az_out - az).abs() < 1.0e-9);
        }
    }

    let c0 = Vec3::new(1.0, 0.0, 0.0)?;
    let c1 = Vec3::new(0.0, 1.0, 0.0)?;
    let c2 = Vec3::new(0.0, 0.0, 1.0)?;
    let mat = Mat3::from_columns(c0, c1, c2);
    let (inv, det) = mat.inverse(1.0e-3)?;
    assert!((det - 1.0).abs() < 1.0e-12);
    let prod = inv.mul_vec(Vec3::new(0.2, 0.3, 0.5)?);
    assert!((prod[0] - 0.2).abs() < 1.0e-12);
    assert!((prod[1] - 0.3).abs() < 1.0e-12);
    assert!((prod[2] - 0.5).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn preset_layouts_build_and_pan_accurately() -> Result<(), Box<dyn std::error::Error>> {
    let presets = [
        SpeakerLayoutPreset::Atmos514,
        SpeakerLayoutPreset::Atmos712,
        SpeakerLayoutPreset::Atmos714,
        SpeakerLayoutPreset::Atmos916,
        SpeakerLayoutPreset::Octahedron6,
        SpeakerLayoutPreset::Cube8,
    ];
    for preset in presets {
        let set = VbapTripletSet::from_preset(preset, VbapConfig::default())?;
        assert!(!set.triplets.is_empty());
        let src = Vec3::from_spherical_deg(15.0, 22.0)?;
        let res = set.select_triplet(src)?;
        assert!(!res.used_fallback);
        assert!((res.energy_norm - 1.0).abs() < 1.0e-9);
        assert!(res.angular_error_deg < 1.0e-6);
        assert!(res.raw_gains[0] >= -1.0e-6);
        assert!(res.raw_gains[1] >= -1.0e-6);
        assert!(res.raw_gains[2] >= -1.0e-6);
    }
    Ok(())
}

#[test]
fn normalization_modes_and_spread_energy_conservation() -> Result<(), Box<dyn std::error::Error>> {
    let raw = [0.6, 0.8, 0.5];
    let l2 = normalize_triplet_gains(raw, GainNormalizationMode::EnergyL2)?;
    assert!((l2[0] * l2[0] + l2[1] * l2[1] + l2[2] * l2[2] - 1.0).abs() < 1.0e-12);

    let l1 = normalize_triplet_gains(raw, GainNormalizationMode::AmplitudeL1)?;
    assert!((l1[0] + l1[1] + l1[2] - 1.0).abs() < 1.0e-12);

    let peak = normalize_triplet_gains(raw, GainNormalizationMode::PeakUnit)?;
    assert!((peak[0].max(peak[1]).max(peak[2]) - 1.0).abs() < 1.0e-12);

    let mut cfg = VbapConfig::default();
    cfg.normalization = GainNormalizationMode::AmplitudeL1;
    let set_l1 = VbapTripletSet::from_preset(SpeakerLayoutPreset::Atmos714, cfg)?;
    let res_l1 = set_l1.select_triplet(Vec3::from_spherical_deg(-45.0, 18.0)?)?;
    assert!((res_l1.amplitude_sum - 1.0).abs() < 1.0e-9);

    let set_l2 = VbapTripletSet::from_preset(SpeakerLayoutPreset::Atmos714, VbapConfig::default())?;
    let spread_map = set_l2.pan_with_spread(Vec3::from_spherical_deg(0.0, 20.0)?, 25.0, 8)?;
    let total_energy: f64 = spread_map.values().map(|g| g * g).sum();
    assert!((total_energy - 1.0).abs() < 1.0e-9);
    assert!(spread_map.len() >= 3);
    Ok(())
}

#[test]
fn fallback_and_strict_mode_for_outside_hull_direction() -> Result<(), Box<dyn std::error::Error>> {
    let below_floor = Vec3::from_spherical_deg(0.0, -45.0)?;

    let set_fallback =
        VbapTripletSet::from_preset(SpeakerLayoutPreset::Atmos714, VbapConfig::default())?;
    let res = set_fallback.select_triplet(below_floor)?;
    assert!(res.used_fallback);
    assert!((res.energy_norm - 1.0).abs() < 1.0e-9);

    let mut strict_cfg = VbapConfig::default();
    strict_cfg.allow_fallback = false;
    let set_strict = VbapTripletSet::from_preset(SpeakerLayoutPreset::Atmos714, strict_cfg)?;
    let err = set_strict.select_triplet(below_floor);
    assert_eq!(err, Err(VbapTripletError::NoEnclosingTriplet));
    Ok(())
}

#[test]
fn deterministic_ordering_batch_and_fingerprint() -> Result<(), Box<dyn std::error::Error>> {
    let mut forward = preset_speakers(SpeakerLayoutPreset::Atmos514)?;
    let mut reversed = forward.clone();
    reversed.reverse();

    let set_a = VbapTripletSet::from_speakers(forward.drain(..).collect(), VbapConfig::default())?;
    let set_b = VbapTripletSet::from_speakers(reversed, VbapConfig::default())?;
    assert_eq!(set_a.fingerprint_fnv1a64(), set_b.fingerprint_fnv1a64());

    let sources = [
        Vec3::from_spherical_deg(0.0, 0.0)?,
        Vec3::from_spherical_deg(60.0, 30.0)?,
        Vec3::from_spherical_deg(-120.0, 20.0)?,
    ];
    let batch_a = set_a.evaluate_batch(&sources)?;
    let batch_b = set_b.evaluate_batch(&sources)?;
    assert_eq!(batch_a.len(), 3);
    assert_eq!(batch_a, batch_b);
    assert!(batch_a[0].speaker_ids.contains(&SpeakerId(3)));
    Ok(())
}

#[test]
fn error_validation_and_simplified_chinese_messages() {
    let bad_empty = VbapTripletSet::from_speakers(Vec::new(), VbapConfig::default());
    assert_eq!(bad_empty, Err(VbapTripletError::EmptySpeakers));

    let s1 = SpeakerNode::from_spherical_deg(1, 0.0, 0.0, 1.0, "前");
    let s2 = SpeakerNode::from_spherical_deg(2, 90.0, 0.0, 1.0, "右");
    if let (Ok(n1), Ok(n2)) = (s1, s2) {
        let too_few =
            VbapTripletSet::from_speakers(vec![n1.clone(), n2.clone()], VbapConfig::default());
        assert_eq!(too_few, Err(VbapTripletError::TooFewSpeakers { count: 2 }));

        let dup = SpeakerNode::from_spherical_deg(1, 180.0, 0.0, 1.0, "后");
        if let Ok(n3) = dup {
            let err = VbapTripletSet::from_speakers(vec![n1, n2, n3], VbapConfig::default());
            assert_eq!(err, Err(VbapTripletError::DuplicateSpeakerId { id: 1 }));
        }
    }

    let zero_err = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    }
    .normalized("test_zero");
    assert_eq!(
        zero_err,
        Err(VbapTripletError::ZeroLengthVector { field: "test_zero" })
    );

    let nan_err = Vec3::new(f64::NAN, 0.0, 1.0);
    assert_eq!(
        nan_err,
        Err(VbapTripletError::NonFiniteValue { field: "x" })
    );

    let angle_err = Vec3::from_spherical_deg(200.0, 0.0);
    assert_eq!(
        angle_err,
        Err(VbapTripletError::InvalidAngle {
            field: "azimuth_deg",
            value_deg: 200.0,
        })
    );

    let trim_err = SpeakerNode::from_spherical_deg(1, 0.0, 0.0, 0.0, "坏");
    assert_eq!(
        trim_err,
        Err(VbapTripletError::InvalidGainTrim { id: 1, value: 0.0 })
    );

    let coplanar = [
        SpeakerNode::from_spherical_deg(1, 0.0, 0.0, 1.0, "前"),
        SpeakerNode::from_spherical_deg(2, 90.0, 0.0, 1.0, "右"),
        SpeakerNode::from_spherical_deg(3, 180.0, 0.0, 1.0, "后"),
    ];
    if let (Ok(a), Ok(b), Ok(c)) = (
        coplanar[0].clone(),
        coplanar[1].clone(),
        coplanar[2].clone(),
    ) {
        let singular = VbapTripletSet::from_speakers(vec![a, b, c], VbapConfig::default());
        assert_eq!(singular, Err(VbapTripletError::NoValidTriplets));
    }

    if let Ok(set) =
        VbapTripletSet::from_preset(SpeakerLayoutPreset::Atmos514, VbapConfig::default())
    {
        assert_eq!(set.evaluate_batch(&[]), Err(VbapTripletError::EmptyBatch));
        if let Ok(src) = Vec3::from_spherical_deg(0.0, 0.0) {
            assert_eq!(
                set.pan_with_spread(src, 120.0, 4),
                Err(VbapTripletError::InvalidSpreadParameters)
            );
        }
    }

    let sample_errors = [
        VbapTripletError::EmptySpeakers,
        VbapTripletError::TooFewSpeakers { count: 2 },
        VbapTripletError::TooManySpeakers {
            count: 65,
            max_allowed: 64,
        },
        VbapTripletError::DuplicateSpeakerId { id: 7 },
        VbapTripletError::NonFiniteValue { field: "x" },
        VbapTripletError::ZeroLengthVector { field: "x" },
        VbapTripletError::InvalidAngle {
            field: "azimuth_deg",
            value_deg: 200.0,
        },
        VbapTripletError::InvalidGainTrim { id: 1, value: -1.0 },
        VbapTripletError::InvalidConfig {
            field: "max_speakers",
        },
        VbapTripletError::NoValidTriplets,
        VbapTripletError::NoEnclosingTriplet,
        VbapTripletError::InvalidSpreadParameters,
        VbapTripletError::SingularTripletMatrix,
        VbapTripletError::EmptyBatch,
    ];
    for e in sample_errors {
        let text = e.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
