use super::*;

fn sample_configs(layout: SurroundLayout) -> BTreeMap<ChannelRole, ChannelConfig> {
    layout
        .channel_roles()
        .into_iter()
        .map(|r| (r, ChannelConfig::default_for_role(r)))
        .collect()
}

#[test]
fn layout_counts_and_roles() {
    assert_eq!(SurroundLayout::Stereo20.sub_count(), 0);
    assert!(!SurroundLayout::Stereo20.has_lfe());
    assert_eq!(SurroundLayout::Layout51.bed_count(), 5);
    assert_eq!(SurroundLayout::Atmos514.height_count(), 4);
    assert_eq!(SurroundLayout::Atmos724.sub_count(), 2);
    assert_eq!(SurroundLayout::Atmos916.height_count(), 6);
    assert_eq!(ChannelRole::all_roles().len(), 18);
    assert!(ChannelRole::Lfe.is_lfe());
    assert!(ChannelRole::AuxSub1.is_sub_output());
    assert!(ChannelRole::Ltf.is_height());
    assert!(ChannelRole::C.is_front());
    assert!(ChannelRole::Ls.is_surround());
}

#[test]
fn speaker_size_and_slope_metadata() {
    let classes = [
        SpeakerSizeClass::LargeFullRange,
        SpeakerSizeClass::MediumBookshelf,
        SpeakerSizeClass::SmallSatellite,
        SpeakerSizeClass::CompactCeiling,
    ];
    for w in classes.windows(2) {
        assert!(w[0].recommended_crossover_hz() < w[1].recommended_crossover_hz());
        assert!(w[0].natural_rolloff_hz() < w[1].natural_rolloff_hz());
        assert!(w[0].requires_redirection());
    }
    assert!(!SpeakerSizeClass::Subwoofer.requires_redirection());
    assert_eq!(SlopeOrder::Db18PerOct.order(), 3);
    assert_eq!(SlopeOrder::Db18PerOct.biquad_stages(), 2);
    assert!(SlopeOrder::Db18PerOct.has_first_order_stage());
    assert!(SlopeOrder::Db12PerOct.requires_polarity_flip_for_lr());
    assert!(!SlopeOrder::Db24PerOct.requires_polarity_flip_for_lr());
    assert!((SlopeOrder::Db24PerOct.phase_shift_at_fc_deg() - 360.0).abs() < 1.0e-9);
}

#[test]
fn presets_and_crossover_validation() {
    for p in [
        StandardPreset::CinemaSmpte,
        StandardPreset::DolbyAtmosHome,
        StandardPreset::Thx80Hz,
        StandardPreset::MusicMastering,
        StandardPreset::BroadcastItu,
        StandardPreset::CompactNearfield,
    ] {
        let s = p.build_crossover_spec();
        assert!(s.validate(48000.0).is_ok());
        assert!(s.estimated_group_delay_ms() > 0.0);
        assert!(!p.label_zh().is_empty());
    }
    let mut bad = StandardPreset::CinemaSmpte.build_crossover_spec();
    assert!(matches!(
        bad.validate(4000.0).err(),
        Some(BassManagementError::InvalidSampleRate { .. })
    ));
    bad.frequency_hz = 10.0;
    let err = bad.validate(48000.0).err();
    assert!(matches!(
        err,
        Some(BassManagementError::InvalidCrossoverFrequency { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("无效分频频率"));
    }
    bad.frequency_hz = 80.0;
    bad.lfe_low_pass_hz = 320.0;
    assert!(matches!(
        bad.validate(48000.0).err(),
        Some(BassManagementError::InvalidLfeLowPassFrequency { .. })
    ));
    bad.lfe_low_pass_hz = 120.0;
    bad.subsonic_filter_hz = 95.0;
    assert!(matches!(
        bad.validate(48000.0).err(),
        Some(BassManagementError::InvalidSubsonicFrequency { .. })
    ));
    bad.subsonic_filter_hz = 20.0;
    bad.high_pass_slope = SlopeOrder::Db12PerOct;
    assert!(matches!(
        bad.validate(48000.0).err(),
        Some(BassManagementError::AsymmetricSlopeNotAllowed { .. })
    ));
}

#[test]
fn channel_config_validation() {
    let mut c = ChannelConfig::default_for_role(ChannelRole::L);
    assert!(c.validate().is_ok());
    c.distance_m = 60.0;
    assert!(c.validate().is_err());
    c.distance_m = 3.0;
    c.trim_db = 30.0;
    assert!(c.validate().is_err());
    c.trim_db = 0.0;
    c.delay_offset_ms = 120.0;
    assert!(c.validate().is_err());
    c.delay_offset_ms = 0.0;
    c.custom_crossover_hz = Some(12.0);
    assert!(c.validate().is_err());
}

#[test]
fn filter_sections_and_linkwitz_riley_flat_sum() {
    let sr = 48000.0;
    let fc = 80.0;
    let hp = design_crossover_cascade(
        true,
        CrossoverTopology::LinkwitzRiley,
        SlopeOrder::Db24PerOct,
        fc,
        0.5,
        sr,
        false,
    );
    let lp = design_crossover_cascade(
        false,
        CrossoverTopology::LinkwitzRiley,
        SlopeOrder::Db24PerOct,
        fc,
        0.5,
        sr,
        false,
    );
    assert!(hp.is_ok() && lp.is_ok());
    if let (Ok(h), Ok(l)) = (hp, lp) {
        assert!(h.is_stable() && l.is_stable());
        assert!((h.magnitude_db(fc, sr) + 6.02).abs() < 0.25);
        assert!((l.magnitude_db(fc, sr) + 6.02).abs() < 0.25);
        let grid = build_log_frequency_grid(20.0, 400.0, 65);
        let ripple = magnitude_ripple_db(&h, &l, &grid, sr);
        assert!(matches!(ripple, Ok(r) if r < 0.5));
        let mut impulse = vec![0.0_f64; 16];
        impulse[0] = 1.0;
        let out = l.process_buffer(&impulse);
        assert_eq!(out.len(), 16);
        assert!(out[0] > 0.0);
    }
    let ap = design_all_pass_cascade(SlopeOrder::Db24PerOct, fc, 0.707, sr);
    assert!(matches!(ap, Ok(c) if c.is_stable() && c.stage_count() == 1));
    assert!(
        design_second_order_filter(FilterSectionKind::SecondOrderLowPass, fc, 0.01, sr).is_err()
    );
    assert!(design_first_order_filter(FilterSectionKind::FirstOrderAllPass, fc, sr).is_ok());
}

#[test]
fn butterworth_12db_polarity_and_all_topologies_stability() {
    let sr = 48000.0;
    let hp = design_crossover_cascade(
        true,
        CrossoverTopology::Butterworth,
        SlopeOrder::Db12PerOct,
        80.0,
        0.5,
        sr,
        false,
    );
    let lp_n = design_crossover_cascade(
        false,
        CrossoverTopology::Butterworth,
        SlopeOrder::Db12PerOct,
        80.0,
        0.5,
        sr,
        false,
    );
    let lp_i = design_crossover_cascade(
        false,
        CrossoverTopology::Butterworth,
        SlopeOrder::Db12PerOct,
        80.0,
        0.5,
        sr,
        true,
    );
    if let (Ok(h), Ok(n), Ok(i)) = (hp, lp_n, lp_i) {
        assert!(sum_magnitude_db(&h, &n, 80.0, sr) < -15.0);
        assert!(sum_magnitude_db(&h, &i, 80.0, sr) > 2.5);
    }
    for topo in [
        CrossoverTopology::Butterworth,
        CrossoverTopology::LinkwitzRiley,
        CrossoverTopology::Bessel,
        CrossoverTopology::ChebyshevType1,
        CrossoverTopology::LinearPhaseFir,
    ] {
        for slope in [
            SlopeOrder::Db6PerOct,
            SlopeOrder::Db12PerOct,
            SlopeOrder::Db18PerOct,
            SlopeOrder::Db24PerOct,
            SlopeOrder::Db36PerOct,
            SlopeOrder::Db48PerOct,
        ] {
            let l = design_crossover_cascade(false, topo, slope, 80.0, 0.5, sr, false);
            assert!(
                matches!(l, Ok(c) if c.is_stable() && c.stage_count() == slope.biquad_stages())
            );
        }
    }
}

#[test]
fn redirection_matrix_routing_and_error_checks() {
    let spec = StandardPreset::CinemaSmpte.build_crossover_spec();
    let stereo_err = RedirectionMatrix::build_from_configs(
        SurroundLayout::Stereo20,
        RedirectionMode::FullRedirection,
        SummingLaw::PowerSum,
        LfeBoostPolicy::StandardPlus10Db,
        &spec,
        &sample_configs(SurroundLayout::Stereo20),
        true,
    );
    assert!(matches!(
        stereo_err.err(),
        Some(BassManagementError::NoSubwooferAvailable { .. })
    ));

    let m = RedirectionMatrix::build_from_configs(
        SurroundLayout::Atmos724,
        RedirectionMode::FullRedirection,
        SummingLaw::HybridWeighted,
        LfeBoostPolicy::CinemaTrimCustom { gain_db: 6.0 },
        &spec,
        &sample_configs(SurroundLayout::Atmos724),
        true,
    );
    assert!(m.is_ok());
    if let Ok(mat) = m {
        assert_eq!(mat.routes_for_sub(ChannelRole::AuxSub1).len(), 11);
        assert!(mat.headroom_protection_db <= 0.0);
        assert!(mat.total_sub_contributions(ChannelRole::Lfe) == 12);
    }

    let mut bad_routes = BTreeMap::new();
    bad_routes.insert(
        ChannelRole::Lfe,
        vec![RedirectRouteEntry {
            source: ChannelRole::Lfe,
            target_sub: ChannelRole::Lfe,
            crossover_hz: 80.0,
            gain_db: 0.0,
            invert_polarity: false,
        }],
    );
    let bad = RedirectionMatrix {
        mode: RedirectionMode::FullRedirection,
        summing_law: SummingLaw::PowerSum,
        lfe_policy: LfeBoostPolicy::StandardPlus10Db,
        routes: bad_routes,
        headroom_protection_db: 0.0,
    };
    assert!(matches!(
        bad.validate().err(),
        Some(BassManagementError::FeedbackRouteDetected { .. })
    ));
}

#[test]
fn environment_alignment_and_room_modes() {
    let env = EnvironmentParams::default();
    assert!(env.validate().is_ok());
    assert!((env.speed_of_sound_mps() - 344.04).abs() < 0.2);
    assert!(evaluate_comb_notch_db(0.0).abs() < 0.01);
    assert!(evaluate_comb_notch_db(180.0) < -50.0);

    let spec = StandardPreset::CinemaSmpte.build_crossover_spec();
    let mut cfgs = sample_configs(SurroundLayout::Layout51);
    if let Some(l) = cfgs.get_mut(&ChannelRole::L) {
        l.distance_m = 4.0;
    }
    if let Some(s) = cfgs.get_mut(&ChannelRole::Lfe) {
        s.distance_m = 2.5;
    }
    let plan = compute_alignment_plan(
        PhaseAlignmentPolicy::HybridDelayAndAllPass,
        ChannelRole::C,
        &spec,
        &cfgs,
        &env,
        ChannelRole::Lfe,
        20.0,
    );
    assert!(matches!(plan, Ok(p) if p.global_sub_delay_ms > 4.0 && p.passed_phase_tolerance));
    let miss = compute_alignment_plan(
        PhaseAlignmentPolicy::DelayOnly,
        ChannelRole::Ltm,
        &spec,
        &cfgs,
        &env,
        ChannelRole::Lfe,
        20.0,
    );
    assert!(matches!(
        miss.err(),
        Some(BassManagementError::ReferenceChannelMissing { .. })
    ));

    let room = RoomDimensions::default();
    assert!(room.validate().is_ok());
    assert_eq!(room.axial_modes_hz(344.0, 3).len(), 9);
    assert!(room.schroeder_frequency_hz(0.35) > 100.0);
}

#[test]
fn end_to_end_system_audit_and_manifest() {
    let sys = BassManagementSystem::preset_system(
        SurroundLayout::Atmos714,
        StandardPreset::CinemaSmpte,
        RedirectionMode::FullRedirection,
        48000.0,
    );
    assert!(sys.is_ok());
    if let Ok(mut s) = sys {
        assert!(s.validate_all().is_ok());
        assert!(
            matches!(s.evaluate_lfe_headroom_report(), Ok(h) if h.safe && h.total_contributions == 12)
        );
        assert!(s.compute_system_alignment(30.0).is_ok());
        assert!(matches!(s.run_compliance_audit(), Ok(r) if r.passed));
        assert_eq!(s.export_route_manifest().len(), 11);
        s.crossover.subsonic_enabled = false;
        s.limiter.enabled = false;
        s.crossover.frequency_hz = 140.0;
        let report = s.run_compliance_audit();
        assert!(
            matches!(report, Ok(r) if r.has_code("BM-NO-SUBSONIC") && r.has_code("BM-LIMITER-OFF") && r.has_code("BM-HIGH-XO"))
        );
    }
}

#[test]
fn chinese_error_messages_cover_all_key_variants() {
    let cases = vec![
        BassManagementError::InvalidSampleRate { rate_hz: 1000.0 },
        BassManagementError::InvalidCrossoverFrequency {
            freq_hz: 10.0,
            min_hz: 30.0,
            max_hz: 250.0,
        },
        BassManagementError::InvalidLfeLowPassFrequency { freq_hz: 300.0 },
        BassManagementError::InvalidSubsonicFrequency {
            subsonic_hz: 90.0,
            crossover_hz: 80.0,
        },
        BassManagementError::AsymmetricSlopeNotAllowed {
            hp_db_per_oct: 12,
            lp_db_per_oct: 24,
        },
        BassManagementError::InvalidChannelParam {
            channel: ChannelRole::L,
            field: "距离(distance_m)",
            value: 99.0,
        },
        BassManagementError::InvalidEnvironment {
            field: "温度(temperature_c)",
            value: 100.0,
        },
        BassManagementError::InvalidRoomDimension {
            axis: "高度",
            meters: 0.2,
        },
        BassManagementError::InvalidLimiterConfig {
            reason: String::from("上限电平越界"),
        },
        BassManagementError::MissingChannelConfig {
            channel: ChannelRole::C,
        },
        BassManagementError::NoSubwooferAvailable {
            layout: SurroundLayout::Stereo20,
        },
        BassManagementError::InvalidRouteTarget {
            source: ChannelRole::L,
            target: ChannelRole::C,
        },
        BassManagementError::DuplicateRoute {
            source: ChannelRole::L,
            target: ChannelRole::Lfe,
        },
        BassManagementError::FeedbackRouteDetected {
            channel: ChannelRole::Lfe,
        },
        BassManagementError::UnstableFilter {
            label: String::from("测试级联"),
        },
        BassManagementError::InvalidQFactor { q_factor: 0.01 },
        BassManagementError::EmptyFrequencyGrid,
        BassManagementError::ReferenceChannelMissing {
            channel: ChannelRole::Ltm,
        },
    ];
    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ch as u32 >= 0x4E00 && ch as u32 <= 0x9FFF)
        );
    }
}

#[test]
fn biquad_group_delay_and_phase_difference_metrics() {
    let sr = 48000.0;
    let fc = 80.0;
    let hp = design_crossover_cascade(
        true,
        CrossoverTopology::LinkwitzRiley,
        SlopeOrder::Db24PerOct,
        fc,
        0.5,
        sr,
        false,
    );
    let lp = design_crossover_cascade(
        false,
        CrossoverTopology::LinkwitzRiley,
        SlopeOrder::Db24PerOct,
        fc,
        0.5,
        sr,
        false,
    );
    assert!(hp.is_ok() && lp.is_ok());
    if let (Ok(h), Ok(l)) = (hp, lp) {
        let gd_h = h.group_delay_ms(fc, sr);
        let gd_l = l.group_delay_ms(fc, sr);
        assert!(gd_h > 0.0 && gd_l > 0.0);
        assert!((gd_h - gd_l).abs() < 0.5);
        let diff = phase_difference_deg(&h, &l, fc, sr).abs();
        assert!(diff < 1.0);
    }
}

#[test]
fn room_mode_collision_and_limiter_error_paths() {
    let room = RoomDimensions {
        length_m: 6.45,
        width_m: 4.30,
        height_m: 2.80,
    };
    let collisions = room.detect_crossover_mode_collision(80.0, 344.0, 2.0);
    assert!(!collisions.is_empty());
    let mut bad_room = room;
    bad_room.length_m = 0.4;
    assert!(matches!(
        bad_room.validate().err(),
        Some(BassManagementError::InvalidRoomDimension { .. })
    ));
    let mut bad_lim = LimiterGuardConfig::default();
    bad_lim.ceiling_dbfs = 1.5;
    assert!(matches!(
        bad_lim.validate().err(),
        Some(BassManagementError::InvalidLimiterConfig { .. })
    ));
    bad_lim.ceiling_dbfs = -1.0;
    bad_lim.attack_ms = 0.01;
    assert!(matches!(
        bad_lim.validate().err(),
        Some(BassManagementError::InvalidLimiterConfig { .. })
    ));
}

#[test]
fn custom_crossover_override_and_bypass_channels() {
    let spec = StandardPreset::CinemaSmpte.build_crossover_spec();
    let mut cfgs = sample_configs(SurroundLayout::Atmos514);
    if let Some(l) = cfgs.get_mut(&ChannelRole::L) {
        l.bypass_bass_management = true;
    }
    if let Some(ltf) = cfgs.get_mut(&ChannelRole::Ltf) {
        ltf.custom_crossover_hz = Some(120.0);
    }
    let mat = RedirectionMatrix::build_from_configs(
        SurroundLayout::Atmos514,
        RedirectionMode::FullRedirection,
        SummingLaw::PowerSum,
        LfeBoostPolicy::StandardPlus10Db,
        &spec,
        &cfgs,
        true,
    );
    assert!(mat.is_ok());
    if let Ok(m) = mat {
        let active = m.active_source_channels();
        assert!(!active.contains(&ChannelRole::L));
        assert!(active.contains(&ChannelRole::Ltf));
        assert_eq!(m.routes_for_sub(ChannelRole::Lfe).len(), 8);
        let ltf_entry = m.routes.get(&ChannelRole::Ltf).and_then(|v| v.first());
        assert!(matches!(ltf_entry, Some(e) if (e.crossover_hz - 120.0).abs() < 1.0e-6));
    }
}

#[test]
fn empty_frequency_grid_and_single_point_grid_behavior() {
    assert!(build_log_frequency_grid(20.0, 200.0, 0).is_empty());
    assert!(build_log_frequency_grid(200.0, 20.0, 5).is_empty());
    assert_eq!(build_log_frequency_grid(80.0, 200.0, 1), vec![80.0]);
    let lp = design_crossover_cascade(
        false,
        CrossoverTopology::LinkwitzRiley,
        SlopeOrder::Db24PerOct,
        80.0,
        0.5,
        48000.0,
        false,
    );
    let hp = design_crossover_cascade(
        true,
        CrossoverTopology::LinkwitzRiley,
        SlopeOrder::Db24PerOct,
        80.0,
        0.5,
        48000.0,
        false,
    );
    if let (Ok(l), Ok(h)) = (lp, hp) {
        assert!(matches!(
            magnitude_ripple_db(&h, &l, &[], 48000.0).err(),
            Some(BassManagementError::EmptyFrequencyGrid)
        ));
    }
}
