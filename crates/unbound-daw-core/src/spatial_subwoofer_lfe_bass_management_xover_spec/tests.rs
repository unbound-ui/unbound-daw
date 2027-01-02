use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use super::{
    BassManagementConfig, BassManagementError, BassManagementProcessor, BedChannelId, BiquadCoeffs,
    BiquadState, CrossoverTopology, LfeChannelConfig, LfeStandard, SpeakerBassClass,
    SubwooferAlignment, SubwooferArrayTopology, SubwooferBusId, SummingLaw, SurroundLayout,
    active_subwoofer_buses, build_routing_matrix, channel_name_zh, compute_spec_fingerprint,
    db_to_linear, default_bass_class, design_crossover_pair, evaluate_headroom_audit,
    flush_denormal, generate_diagnostic_summary_zh, layout_channels, layout_name_zh, linear_to_db,
    subwoofer_bus_name_zh,
};

#[test]
fn test_layout_channel_catalog_and_defaults() {
    let cases = [
        (SurroundLayout::Stereo20, 2usize),
        (SurroundLayout::Surround21, 3),
        (SurroundLayout::Surround51, 6),
        (SurroundLayout::Surround71, 8),
        (SurroundLayout::Atmos712, 10),
        (SurroundLayout::Atmos714, 12),
        (SurroundLayout::Atmos914, 14),
        (SurroundLayout::Atmos916, 16),
    ];
    for (layout, count) in cases {
        let channels = layout_channels(layout);
        assert_eq!(channels.len(), count);
        let unique: BTreeSet<BedChannelId> = channels.iter().copied().collect();
        assert_eq!(unique.len(), count);
        assert!(!layout_name_zh(layout).is_empty());
        for ch in channels {
            assert!(!channel_name_zh(ch).is_empty());
        }
    }
    assert_eq!(
        default_bass_class(BedChannelId::Lfe),
        SpeakerBassClass::LfeDedicated
    );
    assert_eq!(
        default_bass_class(BedChannelId::Ltf),
        SpeakerBassClass::HeightManaged
    );
    assert_eq!(
        default_bass_class(BedChannelId::L),
        SpeakerBassClass::SmallManaged
    );
    assert_eq!(
        active_subwoofer_buses(SubwooferArrayTopology::QuadCorner).len(),
        4
    );
    assert!(!subwoofer_bus_name_zh(SubwooferBusId::SubLfeDedicated).is_empty());
}

#[test]
fn test_lr4_crossover_flat_magnitude_and_zero_phase_sum() {
    let pair = match design_crossover_pair(CrossoverTopology::LinkwitzRiley4, 80.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!(!pair.invert_lowpass_polarity);
    assert_eq!(pair.lowpass.stages.len(), 2);
    assert_eq!(pair.highpass.stages.len(), 2);

    let at_fc = pair.evaluate_at(80.0);
    assert!((at_fc.lowpass_db - (-6.0206)).abs() < 0.05);
    assert!((at_fc.highpass_db - (-6.0206)).abs() < 0.05);
    assert!(at_fc.combined_sum_db.abs() < 0.02);
    assert!(at_fc.phase_diff_deg.abs() < 0.1);

    for freq in [25.0, 40.0, 60.0, 80.0, 120.0, 250.0, 1000.0] {
        let eval = pair.evaluate_at(freq);
        assert!(eval.combined_sum_db.abs() < 0.05);
    }

    let lp_phase = pair.lowpass.phase_rad_at(80.0, 48_000.0);
    assert!(lp_phase.is_finite());
    let id = BiquadCoeffs::identity();
    assert!(id.is_stable());
    assert!(id.magnitude_db_at(100.0, 48_000.0).abs() < 1.0e-9);
    let mut st = BiquadState::default();
    assert!((st.process_sample(&id, 0.5) - 0.5).abs() < 1.0e-12);
}

#[test]
fn test_lr2_lr8_and_butterworth_crossover_characteristics() {
    let lr2 = match design_crossover_pair(CrossoverTopology::LinkwitzRiley2, 80.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!(lr2.invert_lowpass_polarity);
    let lr2_fc = lr2.evaluate_at(80.0);
    assert!(lr2_fc.combined_sum_db.abs() < 0.05);

    let lr4 = match design_crossover_pair(CrossoverTopology::LinkwitzRiley4, 80.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let lr8 = match design_crossover_pair(CrossoverTopology::LinkwitzRiley8, 80.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!(lr8.evaluate_at(80.0).combined_sum_db.abs() < 0.05);
    assert!(
        lr8.lowpass.magnitude_db_at(320.0, 48_000.0)
            < lr4.lowpass.magnitude_db_at(320.0, 48_000.0) - 20.0
    );

    let bw2 = match design_crossover_pair(CrossoverTopology::Butterworth2, 80.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!((bw2.lowpass.magnitude_db_at(80.0, 48_000.0) - (-3.0103)).abs() < 0.05);

    let bw4 = match design_crossover_pair(CrossoverTopology::Butterworth4, 80.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!((bw4.lowpass.magnitude_db_at(80.0, 48_000.0) - (-3.0103)).abs() < 0.05);
}

#[test]
fn test_lfe_standards_and_subsonic_protection() {
    let atmos = LfeChannelConfig::for_standard(LfeStandard::DolbyAtmosHome);
    let cinema = LfeChannelConfig::for_standard(LfeStandard::DolbyCinemaSmpteRp200);
    let broadcast = LfeChannelConfig::for_standard(LfeStandard::ItuRBs775Broadcast);
    let nearfield = LfeChannelConfig::for_standard(LfeStandard::StudioNearfieldFlat);

    assert!((atmos.in_band_gain_db - 10.0).abs() < 1.0e-9);
    assert!((cinema.in_band_gain_db - 10.0).abs() < 1.0e-9);
    assert!((broadcast.in_band_gain_db - 10.0).abs() < 1.0e-9);
    assert!(nearfield.in_band_gain_db.abs() < 1.0e-9);
    assert!((atmos.effective_lfe_linear_gain() - db_to_linear(10.0)).abs() < 1.0e-9);

    let cfg = BassManagementConfig::preset_atmos_studio(SurroundLayout::Atmos714, 48_000.0);
    let matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let pass_db = matrix.lfe_lowpass.magnitude_db_at(50.0, 48_000.0)
        + matrix.lfe_subsonic_highpass.magnitude_db_at(50.0, 48_000.0);
    let high_db = matrix.lfe_lowpass.magnitude_db_at(240.0, 48_000.0);
    let subsonic_db = matrix.lfe_subsonic_highpass.magnitude_db_at(10.0, 48_000.0);
    assert!(pass_db > -1.0);
    assert!(high_db < -20.0);
    assert!(subsonic_db < -10.0);
}

#[test]
fn test_mono_dual_quad_and_dedicated_lfe_routing_matrices() {
    let mut cfg = BassManagementConfig::preset_atmos_studio(SurroundLayout::Atmos714, 48_000.0);
    cfg.array_topology = SubwooferArrayTopology::DualFrontPlusDedicatedLfe;
    cfg.summing_law = SummingLaw::VoltageLinear;

    let matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_eq!(matrix.active_subwoofers.len(), 3);
    let lfe_rule = match matrix.channel_rules.get(&BedChannelId::Lfe) {
        Some(r) => r,
        None => {
            assert!(false, "缺少 LFE 路由规则");
            return;
        }
    };
    assert_eq!(lfe_rule.sub_send_weights.len(), 1);
    assert_eq!(
        lfe_rule
            .sub_send_weights
            .get(&SubwooferBusId::SubLfeDedicated),
        Some(&1.0)
    );
    let left_rule = match matrix.channel_rules.get(&BedChannelId::L) {
        Some(r) => r,
        None => {
            assert!(false, "缺少 L 路由规则");
            return;
        }
    };
    assert!(
        !left_rule
            .sub_send_weights
            .contains_key(&SubwooferBusId::SubLfeDedicated)
    );

    cfg.array_topology = SubwooferArrayTopology::QuadCorner;
    cfg.summing_law = SummingLaw::EqualPowerRms;
    let quad_matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let quad_lfe = match quad_matrix.channel_rules.get(&BedChannelId::Lfe) {
        Some(r) => r,
        None => {
            assert!(false, "缺少四角阵 LFE 规则");
            return;
        }
    };
    assert_eq!(quad_lfe.sub_send_weights.len(), 4);
    let power_sum: f64 = quad_lfe.sub_send_weights.values().map(|w| w * w).sum();
    assert!((power_sum - 1.0).abs() < 1.0e-12);

    cfg.array_topology = SubwooferArrayTopology::DualStereo;
    cfg.summing_law = SummingLaw::UnityDirect;
    let dual_matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let center_rule = match dual_matrix.channel_rules.get(&BedChannelId::C) {
        Some(r) => r,
        None => {
            assert!(false, "缺少中置路由规则");
            return;
        }
    };
    assert_eq!(center_rule.sub_send_weights.len(), 2);
}

#[test]
fn test_headroom_audit_coherent_vs_uncorrelated_and_diagnostics_zh() {
    let cfg = BassManagementConfig::preset_atmos_studio(SurroundLayout::Atmos714, 48_000.0);
    let matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let audit = evaluate_headroom_audit(&matrix);
    assert_eq!(audit.managed_channel_count, 11);
    assert_eq!(audit.full_range_channel_count, 0);
    assert!(audit.has_active_lfe);

    let peak_db = match audit
        .worst_case_coherent_peak_db
        .get(&SubwooferBusId::SubPrimary)
    {
        Some(v) => *v,
        None => {
            assert!(false, "缺少主超低音峰值审计");
            return;
        }
    };
    let rms_db = match audit
        .uncorrelated_rms_sum_db
        .get(&SubwooferBusId::SubPrimary)
    {
        Some(v) => *v,
        None => {
            assert!(false, "缺少主超低音均方根审计");
            return;
        }
    };
    assert!(peak_db > rms_db);
    assert!(audit.recommended_headroom_trim_db < 0.0);
    assert!(!audit.warnings_zh.is_empty());

    let summary = generate_diagnostic_summary_zh(&matrix, &audit);
    assert!(summary.contains("低音管理矩阵审计"));
    assert!(summary.contains("全景声 7.1.4"));
    assert!(summary.contains("告警："));
}

#[test]
fn test_realtime_processor_sine_split_and_lfe_gain() {
    let mut cfg = BassManagementConfig::preset_atmos_studio(SurroundLayout::Surround51, 48_000.0);
    cfg.summing_law = SummingLaw::UnityDirect;
    let matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mut proc_low = BassManagementProcessor::new(matrix.clone());
    let mut main_energy_40 = 0.0;
    let mut sub_energy_40 = 0.0;
    for n in 0..4800usize {
        let s = (2.0 * PI * 40.0 * (n as f64) / 48_000.0).sin();
        let mut frame = BTreeMap::new();
        frame.insert(BedChannelId::L, s);
        let out = match proc_low.process_frame(&frame) {
            Ok(o) => o,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        if n >= 2400 {
            let m = match out.main_outputs.get(&BedChannelId::L) {
                Some(v) => *v,
                None => 0.0,
            };
            let sub = match out.sub_outputs.get(&SubwooferBusId::SubPrimary) {
                Some(v) => *v,
                None => 0.0,
            };
            main_energy_40 += m * m;
            sub_energy_40 += sub * sub;
        }
    }
    assert!(sub_energy_40 > main_energy_40 * 100.0);

    let mut proc_high = BassManagementProcessor::new(matrix.clone());
    let mut main_energy_400 = 0.0;
    let mut sub_energy_400 = 0.0;
    for n in 0..4800usize {
        let s = (2.0 * PI * 400.0 * (n as f64) / 48_000.0).sin();
        let mut frame = BTreeMap::new();
        frame.insert(BedChannelId::L, s);
        let out = match proc_high.process_frame(&frame) {
            Ok(o) => o,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        if n >= 2400 {
            let m = match out.main_outputs.get(&BedChannelId::L) {
                Some(v) => *v,
                None => 0.0,
            };
            let sub = match out.sub_outputs.get(&SubwooferBusId::SubPrimary) {
                Some(v) => *v,
                None => 0.0,
            };
            main_energy_400 += m * m;
            sub_energy_400 += sub * sub;
        }
    }
    assert!(main_energy_400 > sub_energy_400 * 1000.0);

    let mut proc_lfe = BassManagementProcessor::new(matrix);
    let mut lfe_sub_rms_sq = 0.0;
    let mut ref_rms_sq = 0.0;
    for n in 0..4800usize {
        let s = (2.0 * PI * 50.0 * (n as f64) / 48_000.0).sin();
        let mut frame = BTreeMap::new();
        frame.insert(BedChannelId::Lfe, s);
        let out = match proc_lfe.process_frame(&frame) {
            Ok(o) => o,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        if n >= 2400 {
            let sub = match out.sub_outputs.get(&SubwooferBusId::SubPrimary) {
                Some(v) => *v,
                None => 0.0,
            };
            lfe_sub_rms_sq += sub * sub;
            ref_rms_sq += s * s;
        }
    }
    let measured_db = linear_to_db((lfe_sub_rms_sq / ref_rms_sq).sqrt());
    assert!((measured_db - 10.0).abs() < 0.8);
}

#[test]
fn test_subwoofer_delay_alignment_and_polarity_inversion() {
    let mut cfg = BassManagementConfig::preset_atmos_studio(SurroundLayout::Surround21, 48_000.0);
    cfg.summing_law = SummingLaw::UnityDirect;
    let align = SubwooferAlignment {
        trim_db: 0.0,
        delay_ms: 2.5,
        polarity_inverted: true,
        allpass_phase_deg: 0.0,
    };
    assert!((align.acoustic_distance_meters() - 0.858).abs() < 0.005);
    assert_eq!(align.delay_samples(48_000.0), 120);
    cfg.subwoofer_alignments
        .insert(SubwooferBusId::SubPrimary, align);

    let matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mut proc_delayed = BassManagementProcessor::new(matrix);
    let mut first_nonzero_idx: Option<usize> = None;
    let mut first_sign_negative = false;
    for n in 0..300usize {
        let mut frame = BTreeMap::new();
        frame.insert(BedChannelId::L, if n == 0 { 1.0 } else { 0.0 });
        let out = match proc_delayed.process_frame(&frame) {
            Ok(o) => o,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        let sub = match out.sub_outputs.get(&SubwooferBusId::SubPrimary) {
            Some(v) => *v,
            None => 0.0,
        };
        if first_nonzero_idx.is_none() && sub.abs() > 1.0e-12 {
            first_nonzero_idx = Some(n);
            first_sign_negative = sub < 0.0;
        }
    }
    assert_eq!(first_nonzero_idx, Some(120));
    assert!(first_sign_negative);
}

#[test]
fn test_full_range_bypass_and_height_higher_crossover() {
    let mut cfg = BassManagementConfig::preset_atmos_studio(SurroundLayout::Atmos714, 48_000.0);
    cfg.channel_overrides
        .insert(BedChannelId::L, SpeakerBassClass::FullRange);
    cfg.channel_overrides
        .insert(BedChannelId::R, SpeakerBassClass::FullRange);
    cfg.bed_crossover_hz = 80.0;
    cfg.height_crossover_hz = 120.0;

    let matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let audit = evaluate_headroom_audit(&matrix);
    assert_eq!(audit.full_range_channel_count, 2);
    assert_eq!(audit.managed_channel_count, 9);

    let height_rule = match matrix.channel_rules.get(&BedChannelId::Ltf) {
        Some(r) => r,
        None => {
            assert!(false, "缺少顶置声道规则");
            return;
        }
    };
    assert_eq!(height_rule.crossover_hz, Some(120.0));

    let mut processor = BassManagementProcessor::new(matrix);
    let mut frame = BTreeMap::new();
    frame.insert(BedChannelId::L, 0.75);
    let out = match processor.process_frame(&frame) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_eq!(out.main_outputs.get(&BedChannelId::L), Some(&0.75));
    assert_eq!(out.sub_outputs.get(&SubwooferBusId::SubPrimary), Some(&0.0));
}

#[test]
fn test_non_finite_rejection_and_denormal_flush() {
    assert_eq!(flush_denormal(1.0e-30), 0.0);
    assert_eq!(flush_denormal(-1.0e-25), 0.0);
    assert_eq!(flush_denormal(f64::NAN), 0.0);
    assert_eq!(flush_denormal(f64::INFINITY), 0.0);
    assert_eq!(flush_denormal(0.25), 0.25);

    let cfg = BassManagementConfig::preset_atmos_studio(SurroundLayout::Surround51, 48_000.0);
    let matrix = match build_routing_matrix(&cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mut processor = BassManagementProcessor::new(matrix);
    let mut bad_frame = BTreeMap::new();
    bad_frame.insert(BedChannelId::C, f64::NAN);
    let err = processor.process_frame(&bad_frame);
    assert!(matches!(
        err,
        Err(BassManagementError::NonFiniteValue { .. })
    ));

    let mut wrong_ch_frame = BTreeMap::new();
    wrong_ch_frame.insert(BedChannelId::Ltf, 0.5);
    let err2 = processor.process_frame(&wrong_ch_frame);
    assert!(matches!(
        err2,
        Err(BassManagementError::ChannelNotInLayout { .. })
    ));
}

#[test]
fn test_validation_error_paths_zh() {
    let mut bad_sr = BassManagementConfig::preset_atmos_studio(SurroundLayout::Surround51, 8_000.0);
    let e1 = build_routing_matrix(&bad_sr);
    assert!(matches!(
        e1,
        Err(BassManagementError::InvalidSampleRate { .. })
    ));
    if let Err(err) = e1 {
        assert!(err.to_string().contains("采样率"));
    }

    bad_sr.sample_rate_hz = 48_000.0;
    bad_sr.bed_crossover_hz = 500.0;
    let e2 = build_routing_matrix(&bad_sr);
    assert!(matches!(
        e2,
        Err(BassManagementError::InvalidCutoffFrequency { .. })
    ));

    let mut bad_lfe =
        BassManagementConfig::preset_atmos_studio(SurroundLayout::Surround51, 48_000.0);
    bad_lfe.lfe_config.in_band_gain_db = 30.0;
    let e3 = build_routing_matrix(&bad_lfe);
    assert!(matches!(
        e3,
        Err(BassManagementError::OutOfRangeGainDb { .. })
    ));

    let mut bad_delay =
        BassManagementConfig::preset_atmos_studio(SurroundLayout::Surround51, 48_000.0);
    bad_delay.subwoofer_alignments.insert(
        SubwooferBusId::SubPrimary,
        SubwooferAlignment {
            trim_db: 0.0,
            delay_ms: 80.0,
            polarity_inverted: false,
            allpass_phase_deg: 0.0,
        },
    );
    let e4 = build_routing_matrix(&bad_delay);
    assert!(matches!(
        e4,
        Err(BassManagementError::InvalidDelayMs { .. })
    ));

    let mut bad_phase =
        BassManagementConfig::preset_atmos_studio(SurroundLayout::Surround51, 48_000.0);
    bad_phase.subwoofer_alignments.insert(
        SubwooferBusId::SubPrimary,
        SubwooferAlignment {
            trim_db: 0.0,
            delay_ms: 0.0,
            polarity_inverted: false,
            allpass_phase_deg: 210.0,
        },
    );
    let e5 = build_routing_matrix(&bad_phase);
    assert!(matches!(
        e5,
        Err(BassManagementError::InvalidPhaseDegrees { .. })
    ));

    let mut bad_override =
        BassManagementConfig::preset_atmos_studio(SurroundLayout::Stereo20, 48_000.0);
    bad_override
        .channel_overrides
        .insert(BedChannelId::Lfe, SpeakerBassClass::LfeDedicated);
    let e6 = build_routing_matrix(&bad_override);
    assert!(matches!(
        e6,
        Err(BassManagementError::ChannelNotInLayout { .. })
    ));

    let direct_errs = [
        BassManagementError::SubsonicAboveLfeCutoff {
            subsonic_millihz: 80_000,
            lfe_lpf_millihz: 60_000,
        },
        BassManagementError::EmptyActiveSubwoofers,
        BassManagementError::UnstableFilterCoefficients { stage_index: 1 },
    ];
    for err in direct_errs {
        assert!(!err.message_zh().is_empty());
    }
}

#[test]
fn test_deterministic_fnv1a_fingerprint_and_reset_reproducibility() {
    let cfg_a = BassManagementConfig::preset_atmos_studio(SurroundLayout::Atmos916, 96_000.0);
    let mut cfg_b = cfg_a.clone();
    cfg_b.bed_crossover_hz = 90.0;

    let mat_a1 = match build_routing_matrix(&cfg_a) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mat_a2 = match build_routing_matrix(&cfg_a) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mat_b = match build_routing_matrix(&cfg_b) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_eq!(
        compute_spec_fingerprint(&mat_a1),
        compute_spec_fingerprint(&mat_a2)
    );
    assert_ne!(
        compute_spec_fingerprint(&mat_a1),
        compute_spec_fingerprint(&mat_b)
    );

    let mut proc1 = BassManagementProcessor::new(mat_a1);
    assert_eq!(proc1.matrix().layout, SurroundLayout::Atmos916);
    let mut first_run = Vec::new();
    for n in 0..64usize {
        let mut frame = BTreeMap::new();
        frame.insert(
            BedChannelId::L,
            (2.0 * PI * 60.0 * (n as f64) / 96_000.0).sin(),
        );
        frame.insert(BedChannelId::Lfe, 0.25);
        if let Ok(out) = proc1.process_frame(&frame) {
            first_run.push(out);
        }
    }
    proc1.reset();
    let mut second_run = Vec::new();
    for n in 0..64usize {
        let mut frame = BTreeMap::new();
        frame.insert(
            BedChannelId::L,
            (2.0 * PI * 60.0 * (n as f64) / 96_000.0).sin(),
        );
        frame.insert(BedChannelId::Lfe, 0.25);
        if let Ok(out) = proc1.process_frame(&frame) {
            second_run.push(out);
        }
    }
    assert_eq!(first_run, second_run);
}
