use super::*;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn stereo_center_is_equal_power_symmetric() {
    let array = DbapArray::from_preset(SpeakerArrayPreset::StereoPair, 2.0)
        .ok()
        .unwrap_or_default();
    let cfg = RolloffConfig::free_field_default();
    let src = SourceState::new(1, Vec3::origin());
    let res = array.evaluate_source(&src, &cfg);
    assert!(res.is_ok());
    if let Ok(frame) = res {
        assert_eq!(frame.active_speaker_count, 2);
        assert!(approx_eq(frame.energy_sum, 1.0, 1.0e-9));
        let gl = frame
            .speaker_gains
            .get(&1)
            .map(|g| g.final_gain)
            .unwrap_or(-1.0);
        let gr = frame
            .speaker_gains
            .get(&2)
            .map(|g| g.final_gain)
            .unwrap_or(-1.0);
        assert!(approx_eq(gl, gr, 1.0e-9));
        assert!(approx_eq(gl, core::f64::consts::FRAC_1_SQRT_2, 1.0e-6));
        assert!(approx_eq(frame.spatial_spread_index, 1.0, 1.0e-6));
    }
}

#[test]
fn source_near_speaker_dominates_and_matches_inverse_distance() {
    let array = match DbapArray::from_preset(SpeakerArrayPreset::QuadHorizontal, 3.0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let cfg = RolloffConfig::free_field_default();
    let src = SourceState::new(
        7,
        Vec3 {
            x: -2.9,
            y: 2.9,
            z: 0.0,
        },
    );
    let frame = match array.evaluate_source(&src, &cfg) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(frame.dominant_speaker_id, 1);
    assert!(frame.dominant_gain > 0.9);
    assert!(approx_eq(frame.energy_sum, 1.0, 1.0e-9));
    assert!(frame.spatial_spread_index < 0.25);
}

#[test]
fn rolloff_laws_produce_monotonic_decay_with_distance() {
    let mut array = DbapArray::new();
    let sp1 = SpeakerNode::new(1, "S1", Vec3::origin(), 1.0);
    let sp2 = SpeakerNode::new(
        2,
        "S2",
        Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
        1.0,
    );
    assert!(sp1.is_ok() && sp2.is_ok());
    if let (Ok(a), Ok(b)) = (sp1, sp2) {
        assert!(array.add_speaker(a).is_ok());
        assert!(array.add_speaker(b).is_ok());
    }

    let laws = [
        RolloffLaw::InverseDistance,
        RolloffLaw::SoftClampedInverse,
        RolloffLaw::RaisedCosineHorizon,
        RolloffLaw::LogarithmicAttenuation,
        RolloffLaw::PowerLawBlended,
    ];

    for law in laws {
        let mut cfg = RolloffConfig::free_field_default();
        cfg.law = law;
        cfg.normalization = NormalizationMode::Unnormalized;
        cfg.enable_exterior_decay = false;
        cfg.diffuse_floor = 0.1;

        let near = SourceState::new(
            1,
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
        );
        let far = SourceState::new(
            1,
            Vec3 {
                x: 4.0,
                y: 0.0,
                z: 0.0,
            },
        );
        let f_near = array.evaluate_source(&near, &cfg);
        let f_far = array.evaluate_source(&far, &cfg);
        assert!(f_near.is_ok() && f_far.is_ok());
        if let (Ok(n), Ok(f)) = (f_near, f_far) {
            let gn = n
                .speaker_gains
                .get(&1)
                .map(|g| g.final_gain)
                .unwrap_or(-1.0);
            let gf = f
                .speaker_gains
                .get(&1)
                .map(|g| g.final_gain)
                .unwrap_or(-1.0);
            assert!(gn >= gf, "expected near >= far for {law:?}: {gn} vs {gf}");
        }
    }
}

#[test]
fn solo_and_mute_filter_active_speakers_deterministically() {
    let mut array = match DbapArray::from_preset(SpeakerArrayPreset::Pentagon5_0, 2.0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut cfg = RolloffConfig::free_field_default();
    let src = SourceState::new(1, Vec3::origin());

    assert!(array.set_muted(1, true).is_ok());
    if let Ok(f) = array.evaluate_source(&src, &cfg) {
        assert_eq!(f.active_speaker_count, 4);
        assert!(!f.speaker_gains.contains_key(&1));
    }

    assert!(array.set_solo(3, true).is_ok());
    if let Ok(f) = array.evaluate_source(&src, &cfg) {
        assert_eq!(f.active_speaker_count, 1);
        assert_eq!(f.dominant_speaker_id, 3);
        let norm_g = f
            .speaker_gains
            .get(&3)
            .map(|g| g.normalized_gain)
            .unwrap_or(-1.0);
        assert!(approx_eq(norm_g, 1.0, 1.0e-9));
        assert!(f.exterior_gain < 1.0);
    }

    cfg.enable_exterior_decay = false;
    if let Ok(f) = array.evaluate_source(&src, &cfg) {
        assert_eq!(f.active_speaker_count, 1);
        assert!(approx_eq(f.dominant_gain, 1.0, 1.0e-9));
    }
}

#[test]
fn exterior_decay_attenuates_far_source_beyond_hull() {
    let array = match DbapArray::from_preset(SpeakerArrayPreset::Cube8_3D, 2.0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let cfg = RolloffConfig::free_field_default();
    let inside = SourceState::new(
        1,
        Vec3 {
            x: 0.5,
            y: 0.5,
            z: 0.5,
        },
    );
    let outside = SourceState::new(
        1,
        Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
    );
    let fi = array.evaluate_source(&inside, &cfg);
    let fo = array.evaluate_source(&outside, &cfg);
    assert!(fi.is_ok() && fo.is_ok());
    if let (Ok(a), Ok(b)) = (fi, fo) {
        assert!(approx_eq(a.exterior_distance, 0.0, 1.0e-9));
        assert!(approx_eq(a.exterior_gain, 1.0, 1.0e-9));
        assert!(b.exterior_distance > 0.0);
        assert!(b.exterior_gain < 1.0);
        assert!(b.energy_sum < a.energy_sum);
    }
}

#[test]
fn trajectory_and_audit_fingerprint_verify_cleanly() {
    let mut array = match DbapArray::from_preset(SpeakerArrayPreset::Dome12_3D, 3.0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let cfg = RolloffConfig::diffuse_room_preset();
    let mut path = Vec::new();
    for i in 0..9_u32 {
        let angle = (f64::from(i) * 45.0).to_radians();
        path.push(SourceState::new(
            42,
            Vec3 {
                x: 2.5 * angle.sin(),
                y: 2.5 * angle.cos(),
                z: 0.5,
            },
        ));
    }

    let metrics = match array.evaluate_trajectory(&path, &cfg) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(metrics.frame_count, 9);
    assert!(metrics.visited_dominant_speakers.len() >= 4);
    assert!(metrics.max_step_gain_delta > 0.0);

    let report = match array.build_audit_report(&cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.schema_tag, "SPATIAL_DBAP_ROLLOFF_SPEC_V1");
    assert!(report.summary_zh.contains("DBAP 阵列审计"));
    assert!(array.verify_audit_report(&cfg, &report).is_ok());

    assert!(array.set_nominal_weight(1, 2.5).is_ok());
    let mismatch = array.verify_audit_report(&cfg, &report);
    assert!(matches!(
        mismatch,
        Err(DbapError::FingerprintMismatch { .. })
    ));
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let empty = DbapArray::new();
    let cfg = RolloffConfig::free_field_default();
    let err = empty.evaluate_source(&SourceState::new(1, Vec3::origin()), &cfg);
    assert!(matches!(err, Err(DbapError::EmptySpeakerArray)));
    if let Err(e) = err {
        assert!(e.message_zh().contains("扬声器阵列为空"));
    }

    let mut bad_cfg = cfg;
    bad_cfg.rolloff_db_per_doubling = 99.0;
    let cfg_err = bad_cfg.validate();
    assert!(matches!(cfg_err, Err(DbapError::InvalidRolloffDb { .. })));
    if let Err(e) = cfg_err {
        assert!(e.message_zh().contains("距离滚降斜率非法"));
    }
}
