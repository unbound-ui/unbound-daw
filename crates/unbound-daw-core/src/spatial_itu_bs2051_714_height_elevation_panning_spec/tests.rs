use super::{
    DownmixMatrix, DownmixTargetLayout, ElevationPanningConfig, ElevationPanningLaw,
    HeightElevationError, HeightElevationSpec, HeightSpeakerPair, Speaker714Channel,
};

#[test]
fn channel_metadata_and_ordering_match_bs2051() {
    let all = Speaker714Channel::all();
    assert_eq!(all.len(), 12);
    let mut height_count = 0_usize;
    let mut bed_count = 0_usize;
    let mut lfe_count = 0_usize;
    for (idx, &ch) in all.iter().enumerate() {
        assert_eq!(ch.index(), idx);
        assert_eq!(Speaker714Channel::from_index(idx), Ok(ch));
        if ch.is_height() {
            height_count += 1;
            assert!((ch.nominal_elevation_deg() - 45.0).abs() < 1.0e-9);
        } else if ch.is_lfe() {
            lfe_count += 1;
        } else if ch.is_bed() {
            bed_count += 1;
            assert!((ch.nominal_elevation_deg()).abs() < 1.0e-9);
        }
        let dir = ch.unit_direction();
        let norm = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        assert!((norm - 1.0).abs() < 1.0e-9);
    }
    assert_eq!(height_count, 4);
    assert_eq!(bed_count, 7);
    assert_eq!(lfe_count, 1);
    assert_eq!(
        Speaker714Channel::from_index(12),
        Err(HeightElevationError::UnknownChannelIndex { index: 12 })
    );
    assert_eq!(
        HeightSpeakerPair::TopFront.channels(),
        [
            Speaker714Channel::TopFrontLeft,
            Speaker714Channel::TopFrontRight
        ]
    );
    assert_eq!(
        HeightSpeakerPair::TopRear.channels(),
        [
            Speaker714Channel::TopRearLeft,
            Speaker714Channel::TopRearRight
        ]
    );
}

#[test]
fn horizon_panning_keeps_height_layer_silent() {
    let spec = HeightElevationSpec::default();
    let center = spec.compute_panning(0.0, 0.0);
    assert!(center.is_ok());
    if let Ok(res) = center {
        assert!((res.gain_for(Speaker714Channel::Center) - 1.0).abs() < 1.0e-9);
        assert!(res.height_energy < 1.0e-12);
        assert!(res.is_energy_normalized(1.0e-9));
        assert!(res.top_front_gain < 1.0e-12);
        assert!(res.top_rear_gain < 1.0e-12);
    }

    let left_front = spec.compute_panning(30.0, 0.0);
    assert!(left_front.is_ok());
    if let Ok(res) = left_front {
        assert!((res.gain_for(Speaker714Channel::Left) - 1.0).abs() < 1.0e-9);
        assert!(res.height_energy < 1.0e-12);
    }
}

#[test]
fn top_front_and_rear_elevation_panning_and_energy_conservation() {
    let spec = HeightElevationSpec::default();

    let front_top = spec.compute_panning(45.0, 45.0);
    assert!(front_top.is_ok());
    if let Ok(res) = front_top {
        assert!(res.bed_energy < 1.0e-12);
        assert!(res.is_energy_normalized(1.0e-9));
        assert!((res.gain_for(Speaker714Channel::TopFrontLeft) - 1.0).abs() < 1.0e-9);
        assert!(res.top_rear_gain < 1.0e-12);
        assert!((res.elevation_ratio - 1.0).abs() < 1.0e-9);
    }

    let rear_top = spec.compute_panning(-135.0, 45.0);
    assert!(rear_top.is_ok());
    if let Ok(res) = rear_top {
        assert!(res.bed_energy < 1.0e-12);
        assert!(res.is_energy_normalized(1.0e-9));
        assert!((res.gain_for(Speaker714Channel::TopRearRight) - 1.0).abs() < 1.0e-9);
        assert!(res.top_front_gain < 1.0e-12);
    }

    let mid = spec.compute_panning(45.0, 22.5);
    assert!(mid.is_ok());
    if let Ok(res) = mid {
        assert!((res.bed_energy - 0.5).abs() < 1.0e-9);
        assert!((res.height_energy - 0.5).abs() < 1.0e-9);
        assert!(res.is_energy_normalized(1.0e-9));
        assert!((res.elevation_ratio - 0.5).abs() < 1.0e-9);
    }
}

#[test]
fn zenith_distributes_equally_across_all_four_height_channels() {
    let spec = HeightElevationSpec::default();
    let res = spec.compute_panning(0.0, 90.0);
    assert!(res.is_ok());
    if let Ok(pan) = res {
        assert!(pan.bed_energy < 1.0e-12);
        assert!(pan.is_energy_normalized(1.0e-9));
        for (&_ch, &gain) in &pan.top_layer_gains() {
            assert!((gain - 0.5).abs() < 1.0e-9);
        }
    }

    let cart = spec.compute_cartesian_panning(0.0, 0.0, 1.0);
    assert!(cart.is_ok());
    if let Ok(pan) = cart {
        assert!(pan.is_energy_normalized(1.0e-9));
        for (&_ch, &gain) in &pan.top_layer_gains() {
            assert!((gain - 0.5).abs() < 1.0e-9);
        }
    }
}

#[test]
fn linear_and_vbap3d_laws_produce_valid_results() {
    let linear_cfg = ElevationPanningConfig {
        law: ElevationPanningLaw::LinearAmplitude,
        ..ElevationPanningConfig::default()
    };
    let linear_spec = HeightElevationSpec::new(linear_cfg);
    assert!(linear_spec.is_ok());
    if let Ok(spec) = linear_spec {
        let mid = spec.compute_panning(0.0, 22.5);
        assert!(mid.is_ok());
        if let Ok(pan) = mid {
            assert!((pan.bed_energy - 0.25).abs() < 1.0e-9);
            assert!((pan.height_energy - 0.25).abs() < 1.0e-9);
        }
    }

    let vbap_cfg = ElevationPanningConfig {
        law: ElevationPanningLaw::Vbap3dCosine,
        overhead_spread: 0.25,
        lfe_send_gain: 0.1,
        ..ElevationPanningConfig::default()
    };
    let vbap_spec = HeightElevationSpec::new(vbap_cfg);
    assert!(vbap_spec.is_ok());
    if let Ok(spec) = vbap_spec {
        let res = spec.compute_panning(60.0, 30.0);
        assert!(res.is_ok());
        if let Ok(pan) = res {
            assert!(pan.is_energy_normalized(1.0e-9));
            assert!((pan.gain_for(Speaker714Channel::Lfe) - 0.1).abs() < 1.0e-9);
        }
    }
}

#[test]
fn downmix_matrices_cover_all_targets_and_normalize() {
    let spec = HeightElevationSpec::default();
    let targets = spec.supported_downmix_targets();
    assert_eq!(targets.len(), 6);

    for target in DownmixTargetLayout::all() {
        let raw_mat = DownmixMatrix::build(target, false, false);
        assert!(raw_mat.is_ok());
        let norm_mat = spec.build_downmix_matrix(target, true, true);
        assert!(norm_mat.is_ok());
        if let Ok(mat) = norm_mat {
            assert_eq!(mat.rows, target.channel_count());
            assert_eq!(mat.cols, 12);
            for r in 0..mat.rows {
                let power = mat.row_power_sum(r);
                assert!(power.is_ok());
                if let Ok(p) = power {
                    assert!((p - 1.0).abs() < 1.0e-9);
                }
            }
            let sparse = mat.to_sparse_map();
            assert_eq!(sparse.len(), target.channel_count());
        }
    }
}

#[test]
fn downmix_apply_routes_height_channels_accurately() {
    let mat_712 = DownmixMatrix::build(DownmixTargetLayout::Layout712, false, false);
    assert!(mat_712.is_ok());
    if let Ok(mat) = mat_712 {
        let mut input = [0.0_f64; 12];
        input[Speaker714Channel::TopFrontLeft.index()] = 1.0;
        input[Speaker714Channel::TopRearRight.index()] = 1.0;
        let out = mat.apply(&input);
        assert!(out.is_ok());
        if let Ok(buf) = out {
            assert!((buf[8] - core::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-9);
            assert!((buf[9] - core::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-9);
        }
    }

    let mat_20 = DownmixMatrix::build(DownmixTargetLayout::Layout20, false, false);
    assert!(mat_20.is_ok());
    if let Ok(mat) = mat_20 {
        let mut input = [0.0_f64; 12];
        input[Speaker714Channel::TopFrontLeft.index()] = 1.0;
        input[Speaker714Channel::TopRearLeft.index()] = 1.0;
        let out = mat.apply(&input);
        assert!(out.is_ok());
        if let Ok(buf) = out {
            assert!((buf[0] - 1.0).abs() < 1.0e-9);
            assert!(buf[1].abs() < 1.0e-12);
        }
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let bad_el = ElevationPanningConfig {
        top_layer_elevation_deg: 10.0,
        ..ElevationPanningConfig::default()
    };
    let err = HeightElevationSpec::new(bad_el);
    assert_eq!(err, Err(HeightElevationError::TopElevationOutOfRange));
    if let Err(e) = err {
        assert!(e.to_string().contains("仰角"));
    }

    let spec = HeightElevationSpec::default();
    assert_eq!(
        spec.compute_panning(f64::NAN, 10.0),
        Err(HeightElevationError::NonFiniteInput { field: "方位角" })
    );
    assert_eq!(
        spec.compute_panning(0.0, 95.0),
        Err(HeightElevationError::ElevationOutOfRange)
    );
    assert_eq!(
        spec.compute_cartesian_panning(0.0, 0.0, 0.0),
        Err(HeightElevationError::ZeroDirectionVector)
    );
}

#[test]
fn fingerprint_is_deterministic() {
    let a = HeightElevationSpec::default();
    let b = HeightElevationSpec::default();
    assert_eq!(a.fingerprint_fnv1a_64(), b.fingerprint_fnv1a_64());
    let modified = HeightElevationSpec::new(ElevationPanningConfig {
        top_layer_elevation_deg: 50.0,
        ..ElevationPanningConfig::default()
    });
    assert!(modified.is_ok());
    if let Ok(c) = modified {
        assert_ne!(a.fingerprint_fnv1a_64(), c.fingerprint_fnv1a_64());
    }
}
