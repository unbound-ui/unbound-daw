use super::*;

#[test]
fn layout_channel_counts_and_labels_zh() {
    assert_eq!(FolddownLayoutKind::Stereo20.channel_count(), 2);
    assert_eq!(FolddownLayoutKind::Surround51.channel_count(), 6);
    assert_eq!(FolddownLayoutKind::Atmos712.channel_count(), 10);
    assert_eq!(FolddownLayoutKind::Atmos714.channel_count(), 12);
    assert_eq!(FolddownLayoutKind::Atmos914.channel_count(), 14);
    assert_eq!(FolddownLayoutKind::Atmos916.channel_count(), 16);
    assert_eq!(FolddownLayoutKind::Atmos714.label_zh(), "全景声 7.1.4");
    assert_eq!(FolddownChannelId::Lfe.label_zh(), "低频效果");
    assert!(FolddownChannelId::Ltf.is_height());
    assert!(FolddownChannelId::Lw.is_wide());
    assert!(FolddownChannelId::Ls.is_surround());
}

#[test]
fn reject_upmix_and_custom_preset() {
    let cfg = FolddownConfig::default();
    let upmix = build_standard_matrix(
        FolddownLayoutKind::Stereo20,
        FolddownLayoutKind::Surround51,
        FolddownMode::LoRo,
        &cfg,
    );
    assert!(matches!(
        upmix,
        Err(FolddownError::UpmixNotSupported { .. })
    ));
    if let Err(err) = upmix {
        assert!(!err.message_zh().is_empty());
    }

    let custom = build_standard_matrix(
        FolddownLayoutKind::Surround51,
        FolddownLayoutKind::Stereo20,
        FolddownMode::CustomNormalized,
        &cfg,
    );
    assert!(matches!(
        custom,
        Err(FolddownError::UnsupportedCustomPreset)
    ));
}

#[test]
fn bs775_51_to_20_loro_raw_and_normalized_power() {
    let cfg_raw = FolddownConfig {
        center_level: CenterMixLevel::Minus3Db,
        surround_level: SurroundMixLevel::Minus3Db,
        lfe_mode: LfeInclusionMode::Exclude,
        auto_power_normalize: false,
        ..FolddownConfig::default()
    };
    let matrix_raw = build_standard_matrix(
        FolddownLayoutKind::Surround51,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg_raw,
    );
    assert!(matrix_raw.is_ok());
    if let Ok(m) = matrix_raw {
        let report = analyze_energy_conservation(&m, 1.0, 3.0);
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert!(r.is_power_conserved);
            assert!(!r.exceeds_peak_budget);
            assert!((r.total_input_power - 5.0).abs() < 1.0e-6);
            assert!((r.total_output_power - 4.0).abs() < 1.0e-6);
            assert!((r.power_ratio - 0.8).abs() < 1.0e-6);
        }
    }

    let cfg_norm = FolddownConfig {
        auto_power_normalize: true,
        ..cfg_raw
    };
    let matrix_norm = build_standard_matrix(
        FolddownLayoutKind::Surround51,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg_norm,
    );
    assert!(matrix_norm.is_ok());
    if let Ok(m) = matrix_norm {
        let report = analyze_energy_conservation(&m, 0.01, 3.0);
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert!(r.is_power_conserved);
            assert!((r.power_ratio - 1.0).abs() < 1.0e-6);
            assert!(r.loudness_delta_db.abs() < 0.01);
        }
    }
}

#[test]
fn ltrt_matrix_assigns_opposite_phase_shifts() {
    let cfg = FolddownConfig::default();
    let matrix = build_standard_matrix(
        FolddownLayoutKind::Surround51,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LtRt,
        &cfg,
    );
    assert!(matrix.is_ok());
    if let Ok(m) = matrix {
        let l_ls = m
            .entries
            .get(&(FolddownChannelId::L, FolddownChannelId::Ls));
        let r_ls = m
            .entries
            .get(&(FolddownChannelId::R, FolddownChannelId::Ls));
        assert_eq!(l_ls.map(|e| e.phase), Some(LtRtPhaseShift::Minus90Deg));
        assert_eq!(r_ls.map(|e| e.phase), Some(LtRtPhaseShift::Plus90Deg));
    }
}

#[test]
fn atmos_714_to_51_to_20_composition_matches_direct() {
    let cfg = FolddownConfig {
        height_preset: HeightFolddownPreset::Standard,
        ..FolddownConfig::default()
    };
    let step1 = build_standard_matrix(
        FolddownLayoutKind::Atmos714,
        FolddownLayoutKind::Surround51,
        FolddownMode::DirectBs775,
        &cfg,
    );
    let step2 = build_standard_matrix(
        FolddownLayoutKind::Surround51,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg,
    );
    let direct = build_standard_matrix(
        FolddownLayoutKind::Atmos714,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg,
    );
    assert!(step1.is_ok() && step2.is_ok() && direct.is_ok());
    if let (Ok(m1), Ok(m2), Ok(md)) = (step1, step2, direct) {
        let composed = compose_matrices(&m1, &m2);
        assert!(composed.is_ok());
        if let Ok(mc) = composed {
            assert_eq!(
                matrix_fingerprint_fnv1a64(&mc),
                matrix_fingerprint_fnv1a64(&md)
            );
        }
    }
}

#[test]
fn atmos_916_auto_power_normalize_and_peak_safety() {
    let cfg = FolddownConfig {
        auto_power_normalize: true,
        height_preset: HeightFolddownPreset::WideBlend,
        ..FolddownConfig::default()
    };
    let matrix = build_standard_matrix(
        FolddownLayoutKind::Atmos916,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg,
    );
    assert!(matrix.is_ok());
    if let Ok(mut m) = matrix {
        let report = analyze_energy_conservation(&m, 0.01, 4.0);
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert!(r.is_power_conserved);
            assert!(r.loudness_delta_db.abs() < 0.01);
        }
        let gain = normalize_for_peak_safety(&mut m, 1.5);
        assert!(gain.is_ok());
        let report_after = analyze_energy_conservation(&m, 12.0, 1.5);
        assert!(report_after.is_ok());
        if let Ok(r2) = report_after {
            assert!(!r2.exceeds_peak_budget);
        }
    }
}

#[test]
fn apply_frame_and_sanitize_errors() {
    let cfg = FolddownConfig::default();
    let matrix = build_standard_matrix(
        FolddownLayoutKind::Surround51,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg,
    );
    assert!(matrix.is_ok());
    if let Ok(m) = matrix {
        let mut frame = BTreeMap::new();
        frame.insert(FolddownChannelId::L, 0.5);
        frame.insert(FolddownChannelId::R, -0.5);
        frame.insert(FolddownChannelId::C, 1.0);
        frame.insert(FolddownChannelId::Lfe, 0.8);
        frame.insert(FolddownChannelId::Ls, 0.0);
        frame.insert(FolddownChannelId::Rs, 0.0);
        let out = apply_frame(&m, &frame);
        assert!(out.is_ok());
        if let Ok(o) = out {
            let l = o.get(&FolddownChannelId::L).copied().unwrap_or(0.0);
            let r = o.get(&FolddownChannelId::R).copied().unwrap_or(0.0);
            assert!((l - (0.5 + 0.7071067811865476)).abs() < 1.0e-6);
            assert!((r - (-0.5 + 0.7071067811865476)).abs() < 1.0e-6);
        }

        frame.insert(FolddownChannelId::L, f64::NAN);
        assert!(matches!(
            apply_frame(&m, &frame),
            Err(FolddownError::NonFiniteValue { .. })
        ));

        frame.remove(&FolddownChannelId::L);
        assert!(matches!(
            apply_frame(&m, &frame),
            Err(FolddownError::MissingInputChannel { .. })
        ));
    }
}

#[test]
fn rms_delta_and_delivery_headroom_verdict() {
    let cfg = FolddownConfig {
        auto_power_normalize: true,
        ..FolddownConfig::default()
    };
    let matrix = build_standard_matrix(
        FolddownLayoutKind::Surround51,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg,
    );
    assert!(matrix.is_ok());
    if let Ok(m) = matrix {
        let mut rms = BTreeMap::new();
        for ch in FolddownLayoutKind::Surround51.channels() {
            rms.insert(*ch, if ch.is_lfe() { 0.0 } else { 0.25 });
        }
        let delta = compute_uncorrelated_rms_delta_db(&m, &rms);
        assert!(delta.is_ok());
        if let Ok(d) = delta {
            assert!(d.abs() < 0.01);
        }

        let verdict = verify_atmos_delivery_headroom(&m, -19.0, -10.0, -18.0, -1.0);
        assert!(verdict.is_ok());
        if let Ok(v) = verdict {
            assert!(v.passed);
            assert!(v.loudness_compliant);
            assert!(v.true_peak_compliant);
        }

        let over = verify_atmos_delivery_headroom(&m, -17.0, -1.5, -18.0, -1.0);
        assert!(over.is_ok());
        if let Ok(v) = over {
            assert!(!v.passed);
        }
    }
}

#[test]
fn fingerprint_is_deterministic_across_rebuilds() {
    let cfg = FolddownConfig::default();
    let m1 = build_standard_matrix(
        FolddownLayoutKind::Atmos714,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg,
    );
    let m2 = build_standard_matrix(
        FolddownLayoutKind::Atmos714,
        FolddownLayoutKind::Stereo20,
        FolddownMode::LoRo,
        &cfg,
    );
    assert!(m1.is_ok() && m2.is_ok());
    if let (Ok(a), Ok(b)) = (m1, m2) {
        assert_eq!(
            matrix_fingerprint_fnv1a64(&a),
            matrix_fingerprint_fnv1a64(&b)
        );
    }
}

#[test]
fn validate_rejects_negative_weight_and_mismatched_channel() {
    let mut entries = BTreeMap::new();
    entries.insert(
        (FolddownChannelId::L, FolddownChannelId::C),
        CoeffEntry {
            weight: -0.5,
            phase: LtRtPhaseShift::Zero,
        },
    );
    let bad = FolddownMatrix {
        source_layout: FolddownLayoutKind::Surround51,
        target_layout: FolddownLayoutKind::Stereo20,
        mode: FolddownMode::CustomNormalized,
        entries,
        normalization_gain: 1.0,
    };
    assert!(matches!(
        validate_matrix(&bad),
        Err(FolddownError::NegativeWeight { .. })
    ));

    let mut entries2 = BTreeMap::new();
    entries2.insert(
        (FolddownChannelId::L, FolddownChannelId::Ltf),
        CoeffEntry {
            weight: 0.5,
            phase: LtRtPhaseShift::Zero,
        },
    );
    let bad2 = FolddownMatrix {
        source_layout: FolddownLayoutKind::Surround51,
        target_layout: FolddownLayoutKind::Stereo20,
        mode: FolddownMode::CustomNormalized,
        entries: entries2,
        normalization_gain: 1.0,
    };
    assert!(matches!(
        validate_matrix(&bad2),
        Err(FolddownError::ChannelNotInLayout { .. })
    ));
}

#[test]
fn atmos_712_and_914_downmix_paths_are_valid() {
    let cfg = FolddownConfig::default();
    let pairs = [
        (FolddownLayoutKind::Atmos916, FolddownLayoutKind::Atmos914),
        (FolddownLayoutKind::Atmos916, FolddownLayoutKind::Atmos714),
        (FolddownLayoutKind::Atmos914, FolddownLayoutKind::Atmos714),
        (FolddownLayoutKind::Atmos714, FolddownLayoutKind::Atmos712),
        (FolddownLayoutKind::Atmos712, FolddownLayoutKind::Surround51),
        (FolddownLayoutKind::Atmos712, FolddownLayoutKind::Stereo20),
    ];
    for (src, dst) in pairs {
        let m = build_standard_matrix(src, dst, FolddownMode::DirectBs775, &cfg);
        assert!(m.is_ok());
        if let Ok(mat) = m {
            assert!(validate_matrix(&mat).is_ok());
        }
    }
}
