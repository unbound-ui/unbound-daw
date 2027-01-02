use super::*;

fn must_ok<T, E: fmt::Debug>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期成功但返回错误: {:?}", err);
            loop {}
        }
    }
}

#[test]
fn layout_channel_counts_and_object_budgets() {
    assert_eq!(BedLayoutKind::Stereo20.channel_count(), 2);
    assert_eq!(BedLayoutKind::Stereo20.max_dynamic_objects(), 126);
    assert_eq!(BedLayoutKind::Surround51.channel_count(), 6);
    assert_eq!(BedLayoutKind::Surround51.max_dynamic_objects(), 122);
    assert_eq!(BedLayoutKind::Atmos712.channel_count(), 10);
    assert_eq!(BedLayoutKind::Atmos712.max_dynamic_objects(), 118);
    assert_eq!(BedLayoutKind::Atmos714.channel_count(), 12);
    assert_eq!(BedLayoutKind::Atmos714.max_dynamic_objects(), 116);
    assert_eq!(BedLayoutKind::Atmos914.channel_count(), 14);
    assert_eq!(BedLayoutKind::Atmos914.max_dynamic_objects(), 114);
    assert_eq!(BedLayoutKind::Atmos916.channel_count(), 16);
    assert_eq!(BedLayoutKind::Atmos916.max_dynamic_objects(), 112);
    assert_eq!(BedLayoutKind::Atmos916.speakers().len(), 16);
    assert_eq!(BedLayoutKind::Atmos916.non_lfe_speakers().len(), 15);
}

#[test]
fn constant_power_energy_is_conserved_across_layouts() {
    let layouts = [
        BedLayoutKind::Stereo20,
        BedLayoutKind::Surround51,
        BedLayoutKind::Atmos712,
        BedLayoutKind::Atmos714,
        BedLayoutKind::Atmos914,
        BedLayoutKind::Atmos916,
    ];
    let pos = must_ok(CartesianPos::new(0.35, 0.72, 0.4));
    let params = DivergenceParams {
        front_back_divergence: 0.45,
        width_spread: 0.6,
        depth_spread: 0.4,
        height_spread: 0.5,
        focus: 0.5,
        size: 0.35,
        law: SpreadLawKind::ConstantPower,
        p_exponent: 2.0,
        lfe_exclusion: true,
    };
    for layout in layouts {
        let report = must_ok(compute_spread_gains(layout, pos, params, 0.8, 1.0e-6));
        assert!(report.is_conserved);
        assert!((report.l2_energy - 0.64).abs() <= 1.0e-6);
        assert_eq!(report.lfe_gain, 0.0);
        assert!(report.error_db.abs() <= 1.0e-4);
    }
}

#[test]
fn linear_and_hybrid_laws_conserve_target_norm() {
    let pos = must_ok(CartesianPos::new(-0.2, 0.9, 0.1));
    let linear_params = DivergenceParams {
        width_spread: 0.5,
        size: 0.3,
        law: SpreadLawKind::LinearAmplitude,
        p_exponent: 1.0,
        lfe_exclusion: true,
        ..DivergenceParams::default()
    };
    let linear = must_ok(compute_spread_gains(
        BedLayoutKind::Atmos714,
        pos,
        linear_params,
        1.25,
        1.0e-6,
    ));
    assert!(linear.is_conserved);
    assert!((linear.l1_sum - 1.25).abs() <= 1.0e-6);

    let hybrid_params = DivergenceParams {
        width_spread: 0.5,
        depth_spread: 0.4,
        law: SpreadLawKind::HybridPowerBlend,
        p_exponent: 1.5,
        lfe_exclusion: true,
        ..DivergenceParams::default()
    };
    let hybrid = must_ok(compute_spread_gains(
        BedLayoutKind::Atmos714,
        pos,
        hybrid_params,
        0.9,
        1.0e-6,
    ));
    assert!(hybrid.is_conserved);
    assert!((hybrid.lp_norm - 0.9).abs() <= 1.0e-6);
}

#[test]
fn higher_spread_increases_diffuse_ratio() {
    let pos = must_ok(CartesianPos::new(0.0, 1.0, 0.0));
    let focused = DivergenceParams {
        width_spread: 0.0,
        depth_spread: 0.0,
        height_spread: 0.0,
        size: 0.0,
        focus: 1.0,
        law: SpreadLawKind::ConstantPower,
        ..DivergenceParams::default()
    };
    let wide = DivergenceParams {
        width_spread: 1.0,
        depth_spread: 0.9,
        height_spread: 0.8,
        size: 0.9,
        focus: 0.0,
        law: SpreadLawKind::ConstantPower,
        ..DivergenceParams::default()
    };
    let r_focus = must_ok(compute_spread_gains(
        BedLayoutKind::Atmos916,
        pos,
        focused,
        1.0,
        1.0e-6,
    ));
    let r_wide = must_ok(compute_spread_gains(
        BedLayoutKind::Atmos916,
        pos,
        wide,
        1.0,
        1.0e-6,
    ));
    assert!(r_wide.diffuse_ratio > r_focus.diffuse_ratio);
    assert!(r_focus.peak_gain > r_wide.peak_gain);
}

#[test]
fn binaural_safe_and_max_re_laws_conserve_power() {
    let pos = must_ok(CartesianPos::new(0.5, 0.5, 0.6));
    let max_re = DivergenceParams {
        width_spread: 0.4,
        size: 0.25,
        law: SpreadLawKind::MaxReWeighted,
        ..DivergenceParams::default()
    };
    let r1 = must_ok(compute_spread_gains(
        BedLayoutKind::Atmos916,
        pos,
        max_re,
        1.0,
        1.0e-6,
    ));
    assert!(r1.is_conserved);

    let safe = DivergenceParams {
        width_spread: 0.9,
        depth_spread: 0.8,
        size: 0.8,
        law: SpreadLawKind::BinauralSafeSpread,
        ..DivergenceParams::default()
    };
    let r2 = must_ok(compute_spread_gains(
        BedLayoutKind::Atmos714,
        pos,
        safe,
        1.0,
        1.0e-6,
    ));
    assert!(r2.is_conserved);
    assert_eq!(r2.lfe_gain, 0.0);
}

#[test]
fn bed_direct_and_divergence_behave_accurately() {
    let zero_params = DivergenceParams::default();
    let direct = must_ok(compute_bed_direct_gains(
        BedLayoutKind::Atmos714,
        SpeakerChannelId::C,
        zero_params,
        0.75,
        1.0e-6,
    ));
    assert!(direct.is_conserved);
    assert_eq!(direct.active_channel_count, 1);
    assert_eq!(direct.channel_gains.get(&SpeakerChannelId::C), Some(&0.75));

    let div_params = DivergenceParams {
        front_back_divergence: 0.6,
        ..DivergenceParams::default()
    };
    let diverged = must_ok(compute_bed_direct_gains(
        BedLayoutKind::Atmos714,
        SpeakerChannelId::C,
        div_params,
        1.0,
        1.0e-6,
    ));
    assert!(diverged.is_conserved);
    let l_gain = match diverged.channel_gains.get(&SpeakerChannelId::L) {
        Some(v) => *v,
        None => 0.0,
    };
    let r_gain = match diverged.channel_gains.get(&SpeakerChannelId::R) {
        Some(v) => *v,
        None => 0.0,
    };
    assert!(l_gain > 0.0);
    assert!((l_gain - r_gain).abs() <= 1.0e-6);
}

#[test]
fn scene_audit_energy_sum_and_fingerprint_are_deterministic() {
    let mut scene = DivergenceSceneSpec::new(BedLayoutKind::Atmos712);
    let bed_source = SpatialSourceSpec {
        source_id: 1,
        label: String::from("主床左声道"),
        route: SourceRouteKind::BedDirect {
            channel: SpeakerChannelId::L,
        },
        position: must_ok(CartesianPos::new(-0.5, 0.86, 0.0)),
        divergence: DivergenceParams::default(),
        gain_linear: 0.7,
        binaural_mode: BinauralDistanceMode::Near,
        muted: false,
    };
    let obj_source = SpatialSourceSpec {
        source_id: 2,
        label: String::from("动态对象人声"),
        route: SourceRouteKind::DynamicObject { object_id: 10 },
        position: must_ok(CartesianPos::new(0.25, 0.8, 0.3)),
        divergence: DivergenceParams {
            width_spread: 0.4,
            depth_spread: 0.2,
            height_spread: 0.3,
            size: 0.2,
            law: SpreadLawKind::ConstantPower,
            ..DivergenceParams::default()
        },
        gain_linear: 0.5,
        binaural_mode: BinauralDistanceMode::Mid,
        muted: false,
    };
    must_ok(scene.add_source(bed_source));
    must_ok(scene.add_source(obj_source));

    let audit_a = must_ok(evaluate_scene_energy(&scene));
    let audit_b = must_ok(evaluate_scene_energy(&scene));
    assert!(audit_a.all_sources_conserved);
    assert!(!audit_a.lfe_leakage_detected);
    assert_eq!(audit_a.total_bed_channels, 10);
    assert_eq!(audit_a.total_dynamic_objects, 1);
    assert_eq!(audit_a.evaluated_sources, 2);
    assert!((audit_a.total_output_energy - audit_a.total_input_energy).abs() <= 1.0e-6);
    assert_eq!(
        audit_a.deterministic_fingerprint,
        audit_b.deterministic_fingerprint
    );
}

#[test]
fn channel_budget_overflow_and_invalid_inputs_return_chinese_errors() {
    let mut scene = DivergenceSceneSpec::new(BedLayoutKind::Atmos916);
    let pos = must_ok(CartesianPos::new(0.0, 1.0, 0.0));
    for i in 0..112u32 {
        let src = SpatialSourceSpec {
            source_id: i,
            label: String::from("动态对象"),
            route: SourceRouteKind::DynamicObject { object_id: i },
            position: pos,
            divergence: DivergenceParams::default(),
            gain_linear: 0.2,
            binaural_mode: BinauralDistanceMode::Off,
            muted: false,
        };
        must_ok(scene.add_source(src));
    }
    let overflow = scene.add_source(SpatialSourceSpec {
        source_id: 999,
        label: String::from("越界对象"),
        route: SourceRouteKind::DynamicObject { object_id: 999 },
        position: pos,
        divergence: DivergenceParams::default(),
        gain_linear: 0.2,
        binaural_mode: BinauralDistanceMode::Off,
        muted: false,
    });
    assert!(matches!(
        overflow,
        Err(DivergenceSpecError::ChannelBudgetExceeded {
            requested: 129,
            max_allowed: 128
        })
    ));
    if let Err(err) = overflow {
        assert!(err.message_zh().contains("128"));
    }

    let nan_res = CartesianPos::new(f64::NAN, 0.0, 0.0);
    assert!(matches!(
        nan_res,
        Err(DivergenceSpecError::NonFiniteValue { .. })
    ));

    let neg_gain = compute_spread_gains(
        BedLayoutKind::Stereo20,
        pos,
        DivergenceParams::default(),
        -0.5,
        1.0e-6,
    );
    assert!(matches!(
        neg_gain,
        Err(DivergenceSpecError::NegativeGain { .. })
    ));
}

#[test]
fn interpolation_and_adm_metadata_mapping() {
    let a = DivergenceParams {
        front_back_divergence: 0.0,
        width_spread: 0.2,
        depth_spread: 0.0,
        height_spread: 0.0,
        focus: 1.0,
        size: 0.0,
        law: SpreadLawKind::LinearAmplitude,
        p_exponent: 1.0,
        lfe_exclusion: true,
    };
    let b = DivergenceParams {
        front_back_divergence: 0.8,
        width_spread: 0.6,
        depth_spread: 0.4,
        height_spread: 0.2,
        focus: 0.2,
        size: 0.8,
        law: SpreadLawKind::ConstantPower,
        p_exponent: 2.0,
        lfe_exclusion: true,
    };
    let mid = must_ok(interpolate_divergence_params(a, b, 0.5));
    assert!((mid.front_back_divergence - 0.4).abs() <= 1.0e-12);
    assert!((mid.width_spread - 0.4).abs() <= 1.0e-12);
    assert!((mid.p_exponent - 1.5).abs() <= 1.0e-12);
    assert_eq!(mid.law, SpreadLawKind::ConstantPower);

    let adm = must_ok(derive_adm_spread_metadata(mid, BinauralDistanceMode::Far));
    assert!((adm.width - 0.4).abs() <= 1.0e-12);
    assert!((adm.divergence - 0.4).abs() <= 1.0e-12);
    assert!((adm.externalization_weight - 0.85).abs() <= 1.0e-12);
}
