use super::*;

fn sample_source(id: u64, label: &str, available: bool) -> KeyInputSourceSpec {
    KeyInputSourceSpec {
        id: KeyInputSourceId(id),
        label: label.to_string(),
        kind: KeySourceKind::TrackPostFader,
        channel_count: 2,
        sample_rate_hz: 48_000,
        tap_mode: ChannelTapMode::StereoLinkedMax,
        input_trim_db: 0.0,
        polarity_invert: false,
        priority: 100,
        available,
        backup_source_id: None,
        tags: BTreeSet::new(),
    }
}

fn sample_target(id: u64, label: &str, max_latency: usize) -> DuckingTargetSpec {
    DuckingTargetSpec {
        id: DuckingTargetId(id),
        label: label.to_string(),
        channel_count: 2,
        sample_rate_hz: 48_000,
        max_allowed_latency_samples: max_latency,
        bypass_when_silent: false,
        group_tag: "主混音".to_string(),
    }
}

#[test]
fn test_math_helpers_and_sanitization() {
    assert_eq!(sanitize_sample(f64::NAN), 0.0);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
    assert_eq!(sanitize_sample(1e-15), 0.0);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-9);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1e-6);
    assert!((linear_to_db(0.1) + 20.0).abs() < 1e-4);
    assert_eq!(ms_to_samples(10.0, 48_000), 480);
    assert_eq!(ms_to_samples(0.0, 48_000), 0);
    let coeff = ms_to_coeff(5.0, 48_000);
    assert!(coeff > 0.0 && coeff < 1.0);
}

#[test]
fn test_key_source_kind_and_tap_mode_codes() {
    let kinds = [
        KeySourceKind::TrackPreFader,
        KeySourceKind::TrackPostFader,
        KeySourceKind::TrackPostFx,
        KeySourceKind::BusGroup,
        KeySourceKind::AuxSend,
        KeySourceKind::ExternalHardwareInput,
        KeySourceKind::InternalOscillatorTrigger,
        KeySourceKind::MidiGateTrigger,
    ];
    for kind in kinds {
        assert_eq!(KeySourceKind::from_code(kind.as_code()), Some(kind));
        assert!(!kind.label_zh().is_empty());
    }
    let taps = [
        ChannelTapMode::StereoSum,
        ChannelTapMode::StereoLinkedMax,
        ChannelTapMode::StereoLinkedRms,
        ChannelTapMode::LeftOnly,
        ChannelTapMode::RightOnly,
        ChannelTapMode::MidOnly,
        ChannelTapMode::SideOnly,
    ];
    for tap in taps {
        assert_eq!(ChannelTapMode::from_code(tap.as_code()), Some(tap));
    }
}

#[test]
fn test_extract_key_sample_modes() {
    let sum = extract_key_sample(0.6, 0.2, ChannelTapMode::StereoSum, 0.0, false);
    assert!((sum - 0.4).abs() < 1e-9);
    let max_v = extract_key_sample(-0.8, 0.3, ChannelTapMode::StereoLinkedMax, 0.0, false);
    assert!((max_v + 0.8).abs() < 1e-9);
    let rms_v = extract_key_sample(0.6, 0.8, ChannelTapMode::StereoLinkedRms, 0.0, false);
    assert!((rms_v - (0.5_f64 * (0.36 + 0.64)).sqrt()).abs() < 1e-9);
    let left_v = extract_key_sample(0.5, -0.5, ChannelTapMode::LeftOnly, 0.0, true);
    assert!((left_v + 0.5).abs() < 1e-9);
    let right_v = extract_key_sample(0.5, -0.5, ChannelTapMode::RightOnly, 0.0, false);
    assert!((right_v + 0.5).abs() < 1e-9);
    let mid_v = extract_key_sample(0.4, 0.8, ChannelTapMode::MidOnly, 0.0, false);
    assert!((mid_v - 0.6).abs() < 1e-9);
    let side_v = extract_key_sample(0.4, 0.8, ChannelTapMode::SideOnly, 0.0, false);
    assert!((side_v + 0.2).abs() < 1e-9);
}

#[test]
fn test_validation_error_messages_are_chinese() {
    let sr_err = validate_sample_rate(4_000).err();
    assert!(sr_err.is_some());
    if let Some(err) = sr_err {
        assert!(err.to_string().contains("采样率"));
    }

    let mut bad_src = sample_source(0, "底鼓", true);
    assert!(validate_key_source(&bad_src).is_err());
    bad_src.id = KeyInputSourceId(1);
    bad_src.label = "   ".to_string();
    assert!(validate_key_source(&bad_src).is_err());
    bad_src.label = "底鼓".to_string();
    bad_src.channel_count = 0;
    assert!(validate_key_source(&bad_src).is_err());
    bad_src.channel_count = 2;
    bad_src.input_trim_db = 80.0;
    assert!(validate_key_source(&bad_src).is_err());

    let bad_tgt = DuckingTargetSpec {
        id: DuckingTargetId(0),
        label: "".to_string(),
        channel_count: 9,
        sample_rate_hz: 48_000,
        max_allowed_latency_samples: 0,
        bypass_when_silent: false,
        group_tag: "".to_string(),
    };
    assert!(validate_target_spec(&bad_tgt).is_err());
}

#[test]
fn test_biquad_coefficients_and_filter_bank() {
    let shapes = [
        FilterShape::HighPass,
        FilterShape::LowPass,
        FilterShape::BandPass,
        FilterShape::Notch,
        FilterShape::LowShelf,
        FilterShape::HighShelf,
        FilterShape::Bell,
    ];
    for shape in shapes {
        assert_eq!(FilterShape::from_code(shape.as_code()), Some(shape));
        let band = SidechainFilterBandSpec {
            id: FilterBandId(1),
            shape,
            freq_hz: 1_000.0,
            q_factor: 0.707,
            gain_db: 6.0,
            slope: FilterSlope::Slope24DbPerOct,
            enabled: true,
        };
        let coeffs = compute_biquad_coefficients(&band, 48_000);
        assert!(coeffs.is_ok());
        if let Ok(c) = coeffs {
            assert!(c.is_stable());
        }
    }

    let chain = SidechainFilterChainSpec {
        bands: vec![
            SidechainFilterBandSpec {
                id: FilterBandId(1),
                shape: FilterShape::HighPass,
                freq_hz: 200.0,
                q_factor: 0.707,
                gain_db: 0.0,
                slope: FilterSlope::Slope24DbPerOct,
                enabled: true,
            },
            SidechainFilterBandSpec {
                id: FilterBandId(2),
                shape: FilterShape::LowPass,
                freq_hz: 4_000.0,
                q_factor: 0.707,
                gain_db: 0.0,
                slope: FilterSlope::Slope12DbPerOct,
                enabled: true,
            },
        ],
        band_split_mode: BandSplitMode::MidBandOnly,
        crossover_low_hz: 180.0,
        crossover_high_hz: 3_500.0,
        listen_band_only: false,
    };
    let bank_res = SidechainFilterBank::compile(&chain, 48_000);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        assert_eq!(bank.estimate_phase_delay_samples(), 3);
        let low_db = bank.frequency_response_db(40.0);
        let mid_db = bank.frequency_response_db(1_000.0);
        let high_db = bank.frequency_response_db(16_000.0);
        assert!(mid_db > low_db + 20.0);
        assert!(mid_db > high_db + 10.0);

        let curve = bank.frequency_response_curve(&[100.0, 1_000.0, 10_000.0]);
        assert_eq!(curve.len(), 3);

        let input = vec![0.5, -0.5, 0.25, -0.25];
        let mut output = vec![0.0; 4];
        bank.process_block(&input, &mut output);
        assert!(output.iter().all(|v| v.is_finite()));
        bank.reset();
    }
}

#[test]
fn test_filter_slope_and_validation_limits() {
    assert_eq!(FilterSlope::Slope12DbPerOct.stages(), 1);
    assert_eq!(FilterSlope::Slope24DbPerOct.stages(), 2);
    assert_eq!(FilterSlope::Slope36DbPerOct.stages(), 3);
    assert_eq!(FilterSlope::Slope48DbPerOct.stages(), 4);
    assert_eq!(
        FilterSlope::from_code(FilterSlope::Slope36DbPerOct.as_code()),
        Some(FilterSlope::Slope36DbPerOct)
    );

    let bad_chain = SidechainFilterChainSpec {
        bands: Vec::new(),
        band_split_mode: BandSplitMode::FullBand,
        crossover_low_hz: 3_000.0,
        crossover_high_hz: 200.0,
        listen_band_only: false,
    };
    assert!(validate_filter_chain(&bad_chain, 48_000).is_err());

    let mut too_many = SidechainFilterChainSpec::default();
    for i in 1..=9 {
        too_many.bands.push(SidechainFilterBandSpec {
            id: FilterBandId(i),
            shape: FilterShape::Bell,
            freq_hz: 1_000.0,
            q_factor: 1.0,
            gain_db: 0.0,
            slope: FilterSlope::Slope12DbPerOct,
            enabled: true,
        });
    }
    assert!(validate_filter_chain(&too_many, 48_000).is_err());
}

#[test]
fn test_lookahead_metrics_and_delay_line() {
    let full = LookaheadSpec {
        lookahead_ms: 4.0,
        compensation_mode: LookaheadCompensationMode::PdcFullDelay,
        max_pdc_budget_ms: 10.0,
        pre_open_ms: 1.0,
        hold_ms: 2.0,
        hysteresis_db: 2.0,
    };
    let m_full = compute_lookahead_metrics(&full, 48_000);
    assert_eq!(m_full.lookahead_samples, 192);
    assert_eq!(m_full.reported_pdc_samples, 192);
    assert!(!m_full.exceeds_budget);

    let clamped = LookaheadSpec {
        lookahead_ms: 12.0,
        compensation_mode: LookaheadCompensationMode::PartialClamped,
        max_pdc_budget_ms: 5.0,
        pre_open_ms: 2.0,
        hold_ms: 1.0,
        hysteresis_db: 1.0,
    };
    let m_clamped = compute_lookahead_metrics(&clamped, 48_000);
    assert_eq!(m_clamped.lookahead_samples, 240);
    assert_eq!(m_clamped.dropped_for_budget_samples, 336);
    assert!(m_clamped.exceeds_budget);

    let zero = LookaheadSpec {
        lookahead_ms: 3.0,
        compensation_mode: LookaheadCompensationMode::LowLatencyZeroLookahead,
        max_pdc_budget_ms: 10.0,
        pre_open_ms: 1.0,
        hold_ms: 1.0,
        hysteresis_db: 1.0,
    };
    let m_zero = compute_lookahead_metrics(&zero, 48_000);
    assert_eq!(m_zero.reported_pdc_samples, 0);

    let over_budget = LookaheadSpec {
        lookahead_ms: 25.0,
        compensation_mode: LookaheadCompensationMode::PdcFullDelay,
        max_pdc_budget_ms: 10.0,
        pre_open_ms: 1.0,
        hold_ms: 1.0,
        hysteresis_db: 1.0,
    };
    assert!(validate_lookahead_spec(&over_budget).is_err());

    let mut line = LookaheadDelayLine::new(3);
    assert_eq!(line.delay_samples(), 3);
    assert_eq!(line.push_and_pop(1.0), 0.0);
    assert_eq!(line.push_and_pop(2.0), 0.0);
    assert_eq!(line.push_and_pop(3.0), 0.0);
    assert_eq!(line.push_and_pop(4.0), 1.0);
    assert_eq!(line.peek_newest(), 4.0);
    line.resize_for_latency(1);
    assert_eq!(line.delay_samples(), 1);
}

#[test]
fn test_transient_pre_trigger_detector() {
    let det_res = TransientPreTriggerDetector::new(48_000, -18.0, 3.0, 64, 5.0);
    assert!(det_res.is_ok());
    if let Ok(mut det) = det_res {
        let mut fired = 0usize;
        for _ in 0..30 {
            if det.process_sample(0.01).is_some() {
                fired += 1;
            }
        }
        assert_eq!(fired, 0);
        for _ in 0..40 {
            if let Some(evt) = det.process_sample(0.9) {
                fired += 1;
                assert_eq!(evt.lead_samples, 64);
                assert!(evt.confidence_ratio > 0.0 && evt.confidence_ratio <= 1.0);
            }
        }
        assert!(fired >= 1);
        det.reset();
    }
}

#[test]
fn test_envelope_static_curve_and_follower() {
    let spec = DuckingEnvelopeSpec {
        threshold_db: -20.0,
        ratio: 4.0,
        knee_db: 0.0,
        range_max_reduction_db: 12.0,
        attack_ms: 1.0,
        hold_ms: 2.0,
        release_ms: 40.0,
        curve_shape: DuckingCurveShape::LinearDb,
        makeup_gain_db: 0.0,
        dry_wet_mix: 1.0,
        stereo_link_ratio: 1.0,
        auto_release_enabled: true,
    };
    assert_eq!(compute_static_reduction_db(-30.0, &spec), 0.0);
    assert!((compute_static_reduction_db(-12.0, &spec) - 6.0).abs() < 1e-6);
    assert!((compute_static_reduction_db(10.0, &spec) - 12.0).abs() < 1e-6);

    let shaped_exp = apply_curve_shape(6.0, 12.0, DuckingCurveShape::ExponentialSmooth);
    let shaped_log = apply_curve_shape(6.0, 12.0, DuckingCurveShape::LogarithmicPunch);
    let shaped_s = apply_curve_shape(6.0, 12.0, DuckingCurveShape::SCurveTransparent);
    assert!(shaped_exp < 6.0);
    assert!(shaped_log > 6.0);
    assert!((shaped_s - 6.0).abs() < 1e-6);

    let fol_res = DuckingEnvelopeFollower::new(spec, DetectionTopology::HybridTransientRms, 48_000);
    assert!(fol_res.is_ok());
    if let Ok(mut fol) = fol_res {
        for _ in 0..400 {
            let t = fol.process_frame(0.8);
            assert!(t.applied_gain_linear > 0.0 && t.applied_gain_linear <= 1.001);
        }
        assert!(fol.current_reduction_db() > 5.0);
        for _ in 0..2500 {
            let _ = fol.process_frame(0.0);
        }
        assert!(fol.current_reduction_db() < 6.0);
        fol.reset();
        assert_eq!(fol.current_reduction_db(), 0.0);
    }
}

#[test]
fn test_routing_graph_cycles_topology_and_conflicts() {
    let g_res = SidechainRoutingGraph::new(48_000, ConflictResolutionPolicy::RejectDuplicate);
    assert!(g_res.is_ok());
    if let Ok(mut graph) = g_res {
        assert!(
            graph
                .register_source(sample_source(1, "底鼓", true))
                .is_ok()
        );
        assert!(
            graph
                .register_source(sample_source(2, "贝斯总线", true))
                .is_ok()
        );
        assert!(
            graph
                .register_target(sample_target(2, "贝斯总线", 500))
                .is_ok()
        );
        assert!(
            graph
                .register_target(sample_target(3, "合成铺底", 500))
                .is_ok()
        );

        let r1 = build_preset_route(
            PresetCategory::KickBassElectronic,
            SidechainRouteId(10),
            KeyInputSourceId(1),
            DuckingTargetId(2),
        );
        assert!(graph.add_route(r1).is_ok());

        let dup = build_preset_route(
            PresetCategory::SubBassTighten,
            SidechainRouteId(11),
            KeyInputSourceId(1),
            DuckingTargetId(2),
        );
        assert!(matches!(
            graph.add_route(dup),
            Err(SidechainRoutingError::ConflictRejected { .. })
        ));

        let r2 = build_preset_route(
            PresetCategory::PadRhythmicPump,
            SidechainRouteId(12),
            KeyInputSourceId(2),
            DuckingTargetId(3),
        );
        assert!(graph.add_route(r2).is_ok());

        let order = graph.topological_evaluation_order();
        assert!(order.is_ok());
        if let Ok(ord) = order {
            assert_eq!(ord, vec![1, 2, 3]);
        }

        let health = graph.summarize_health();
        assert!(health.is_healthy);
        assert_eq!(health.active_route_count, 2);
        assert_eq!(health.cycle_count, 0);
    }

    let cyc_res = SidechainRoutingGraph::new(48_000, ConflictResolutionPolicy::AllowParallelSum);
    assert!(cyc_res.is_ok());
    if let Ok(mut cg) = cyc_res {
        assert!(cg.register_source(sample_source(1, "总线A", true)).is_ok());
        assert!(cg.register_source(sample_source(2, "总线B", true)).is_ok());
        assert!(cg.register_target(sample_target(1, "总线A", 1_000)).is_ok());
        assert!(cg.register_target(sample_target(2, "总线B", 1_000)).is_ok());

        let forward = build_preset_route(
            PresetCategory::KickBassElectronic,
            SidechainRouteId(1),
            KeyInputSourceId(1),
            DuckingTargetId(2),
        );
        let back = build_preset_route(
            PresetCategory::KickBassElectronic,
            SidechainRouteId(2),
            KeyInputSourceId(2),
            DuckingTargetId(1),
        );
        assert!(cg.add_route(forward).is_ok());
        assert!(matches!(
            cg.add_route(back),
            Err(SidechainRoutingError::FeedbackCycleDetected(_))
        ));
    }
}

#[test]
fn test_backup_source_fallback_and_solo_audition() {
    let g_res = SidechainRoutingGraph::new(48_000, ConflictResolutionPolicy::AllowParallelSum);
    assert!(g_res.is_ok());
    if let Ok(mut graph) = g_res {
        let mut primary = sample_source(1, "主播麦克风", false);
        primary.backup_source_id = Some(KeyInputSourceId(2));
        let backup = sample_source(2, "备份麦克风", true);
        assert!(graph.register_source(primary).is_ok());
        assert!(graph.register_source(backup).is_ok());
        assert!(
            graph
                .register_target(sample_target(10, "背景音乐", 1_000))
                .is_ok()
        );

        let route = build_preset_route(
            PresetCategory::VocalMusicBroadcast,
            SidechainRouteId(50),
            KeyInputSourceId(1),
            DuckingTargetId(10),
        );
        assert!(graph.add_route(route).is_ok());
        assert_eq!(
            graph.resolve_effective_source(SidechainRouteId(50)),
            Ok(KeyInputSourceId(2))
        );
        assert!(
            graph
                .set_solo_audition(Some(SidechainRouteId(50)), AuditionMonitorMode::KeyFiltered)
                .is_ok()
        );
        assert!(graph.active_audition_route().is_some());
    }
}

#[test]
fn test_runtime_block_simulation() {
    let src = sample_source(1, "底鼓", true);
    let mut route = build_preset_route(
        PresetCategory::KickBassElectronic,
        SidechainRouteId(100),
        KeyInputSourceId(1),
        DuckingTargetId(2),
    );
    route.audition = AuditionMonitorMode::GainReductionDelta;
    let rt_res = SidechainRouteRuntime::build(route, &src, 48_000);
    assert!(rt_res.is_ok());
    if let Ok(mut runtime) = rt_res {
        let len = 512;
        let mut key_l = vec![0.0; len];
        let mut key_r = vec![0.0; len];
        for i in 0..len {
            let phase = 2.0 * PI * 100.0 * (i as f64) / 48_000.0;
            let val = 0.85 * phase.sin();
            key_l[i] = val;
            key_r[i] = val;
        }
        let prog_l = vec![0.5; len];
        let prog_r = vec![0.5; len];
        let input = SimulationBlockInput {
            key_left: &key_l,
            key_right: &key_r,
            program_left: &prog_l,
            program_right: &prog_r,
        };
        let out_res = runtime.process_block(&input);
        assert!(out_res.is_ok());
        if let Ok(out) = out_res {
            assert_eq!(out.out_left.len(), len);
            assert!(out.peak_reduction_db > 1.0);
            assert!(out.average_reduction_db > 0.0);
            assert!(out.triggered_count >= 1);
            assert!(out.audition_left.iter().any(|v| v.abs() > 1e-4));
        }
        runtime.reset();
    }
}

#[test]
fn test_diff_routes_and_snapshot_roundtrip() {
    let before = build_preset_route(
        PresetCategory::KickBassElectronic,
        SidechainRouteId(1),
        KeyInputSourceId(1),
        DuckingTargetId(2),
    );
    let mut after = before.clone();
    after.envelope.threshold_db = -14.0;
    after.priority = 200;
    let diffs = diff_routes(&before, &after);
    assert_eq!(diffs.len(), 2);

    let g_res = SidechainRoutingGraph::new(48_000, ConflictResolutionPolicy::AllowParallelSum);
    assert!(g_res.is_ok());
    if let Ok(mut graph) = g_res {
        assert!(
            graph
                .register_source(sample_source(1, "底鼓|A", true))
                .is_ok()
        );
        assert!(
            graph
                .register_target(sample_target(2, "贝斯=主轨", 2_000))
                .is_ok()
        );
        assert!(graph.add_route(before).is_ok());

        let snap = encode_graph_snapshot(&graph);
        let decoded_res = decode_graph_snapshot(&snap);
        assert!(decoded_res.is_ok());
        if let Ok(decoded) = decoded_res {
            assert_eq!(decoded.sample_rate_hz, 48_000);
            assert_eq!(decoded.sources().len(), 1);
            assert_eq!(decoded.targets().len(), 1);
            assert_eq!(decoded.routes().len(), 1);
            assert_eq!(
                decoded
                    .sources()
                    .get(&KeyInputSourceId(1))
                    .map(|s| s.label.as_str()),
                Some("底鼓|A")
            );
            assert_eq!(
                decoded
                    .targets()
                    .get(&DuckingTargetId(2))
                    .map(|t| t.label.as_str()),
                Some("贝斯=主轨")
            );
        }

        let mut corrupted = snap;
        corrupted.checksum_fnv1a64 ^= 1;
        assert!(matches!(
            decode_graph_snapshot(&corrupted),
            Err(SidechainRoutingError::SnapshotChecksumMismatch { .. })
        ));
    }
}
