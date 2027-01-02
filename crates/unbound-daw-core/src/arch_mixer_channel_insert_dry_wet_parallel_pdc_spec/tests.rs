use super::*;
use std::collections::BTreeMap;

#[test]
fn test_sample_rate_validation_and_ms_conversion() {
    let valid = SampleRateHz(48_000);
    assert_eq!(valid.validate(), Ok(48_000));
    assert!((valid.samples_to_ms(480) - 10.0).abs() < 1e-9);

    let low = SampleRateHz(4_000).validate();
    assert!(matches!(
        low,
        Err(ParallelInsertError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    ));
    if let Err(err) = low {
        assert!(err.to_string().contains("采样率无效"));
    }

    let high = SampleRateHz(1_000_000).validate();
    assert!(matches!(
        high,
        Err(ParallelInsertError::InvalidSampleRate {
            sample_rate_hz: 1_000_000
        })
    ));
}

#[test]
fn test_mix_gain_laws_and_bypass() {
    let linear = compute_mix_gains(0.3, MixLaw::Linear, 0.0, PhasePolarity::Normal, false);
    assert!(linear.is_ok());
    if let Ok(g) = linear {
        assert!((g.dry_gain - 0.7).abs() < 1e-12);
        assert!((g.wet_gain - 0.3).abs() < 1e-12);
        assert!((g.coherent_sum_gain - 1.0).abs() < 1e-12);
    }

    let eq_pow = compute_mix_gains(0.5, MixLaw::EqualPower, 0.0, PhasePolarity::Normal, false);
    assert!(eq_pow.is_ok());
    if let Ok(g) = eq_pow {
        let energy = g.dry_gain * g.dry_gain + g.wet_gain * g.wet_gain;
        assert!((energy - 1.0).abs() < 1e-12);
    }

    let const_gain = compute_mix_gains(
        0.5,
        MixLaw::ConstantGainDb,
        0.0,
        PhasePolarity::Normal,
        false,
    );
    assert!(const_gain.is_ok());
    if let Ok(g) = const_gain {
        assert!((g.coherent_sum_gain - 1.0).abs() < 1e-12);
    }

    let dry_through = compute_mix_gains(
        0.25,
        MixLaw::DryThroughWetAdd,
        0.0,
        PhasePolarity::Normal,
        false,
    );
    assert!(dry_through.is_ok());
    if let Ok(g) = dry_through {
        assert!((g.dry_gain - 1.0).abs() < 1e-12);
        assert!((g.wet_gain - 0.25).abs() < 1e-12);
    }

    let bypassed = compute_mix_gains(0.8, MixLaw::Linear, 6.0, PhasePolarity::Inverted, true);
    assert!(bypassed.is_ok());
    if let Ok(g) = bypassed {
        assert!((g.dry_gain - 1.0).abs() < 1e-12);
        assert!((g.wet_gain - 0.0).abs() < 1e-12);
    }
}

#[test]
fn test_invalid_mix_and_trim_errors_are_chinese() {
    let bad_mix = compute_mix_gains(1.5, MixLaw::Linear, 0.0, PhasePolarity::Normal, false);
    if let Err(err) = bad_mix {
        assert!(err.to_string().contains("干湿混合比无效"));
    } else {
        assert!(false);
    }

    let bad_nan = compute_mix_gains(f64::NAN, MixLaw::Linear, 0.0, PhasePolarity::Normal, false);
    assert!(matches!(
        bad_nan,
        Err(ParallelInsertError::InvalidWetMix { .. })
    ));

    let bad_trim = compute_mix_gains(0.5, MixLaw::Linear, 30.0, PhasePolarity::Normal, false);
    if let Err(err) = bad_trim {
        assert!(err.to_string().contains("湿声微调增益无效"));
    } else {
        assert!(false);
    }
}

#[test]
fn test_slot_alignment_zero_phase_and_negative_offset() {
    let cfg = ParallelInsertConfig {
        wet_mix: 0.5,
        reported_wet_latency_samples: 256,
        manual_wet_offset_samples: 0,
        alignment_mode: AlignmentMode::ZeroPhaseSampleAccurate,
        ..ParallelInsertConfig::default()
    };
    let plan = plan_slot_alignment(&cfg, SampleRateHz(48_000));
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.dry_delay_samples, 256);
        assert_eq!(p.wet_delay_samples, 0);
        assert_eq!(p.external_reported_latency_samples, 256);
        assert!(p.zero_phase_aligned);
        assert!(p.bypass_latency_preserved);
        assert!(!p.comb_risk.is_severe);
        assert!(p.warnings.is_empty());
    }

    let neg_cfg = ParallelInsertConfig {
        wet_mix: 0.5,
        reported_wet_latency_samples: 32,
        manual_wet_offset_samples: -64,
        alignment_mode: AlignmentMode::ZeroPhaseSampleAccurate,
        ..ParallelInsertConfig::default()
    };
    let neg_plan = plan_slot_alignment(&neg_cfg, SampleRateHz(48_000));
    assert!(neg_plan.is_ok());
    if let Ok(p) = neg_plan {
        assert_eq!(p.dry_delay_samples, 0);
        assert_eq!(p.wet_delay_samples, 32);
        assert_eq!(p.external_reported_latency_samples, 0);
        assert!(p.zero_phase_aligned);
        assert!(p.warnings.contains("W_NEGATIVE_NET_WET_OFFSET_ABSORBED"));
    }
}

#[test]
fn test_uncompensated_comb_filter_and_polarity_cancellation() {
    let legacy = ParallelInsertConfig {
        wet_mix: 0.5,
        reported_wet_latency_samples: 48,
        alignment_mode: AlignmentMode::UncompensatedLegacy,
        ..ParallelInsertConfig::default()
    };
    let legacy_plan = plan_slot_alignment(&legacy, SampleRateHz(48_000));
    assert!(legacy_plan.is_ok());
    if let Ok(p) = legacy_plan {
        assert!(!p.zero_phase_aligned);
        assert!(!p.bypass_latency_preserved);
        assert!(p.comb_risk.is_severe);
        assert!(p.warnings.contains("W_UNCOMPENSATED_PARALLEL_PATH"));
        assert!(p.warnings.contains("W_SEVERE_COMB_FILTER_RISK"));
        if let Some(null_hz) = p.comb_risk.first_null_hz {
            assert!((null_hz - 500.0).abs() < 1e-6);
        } else {
            assert!(false);
        }
    }

    let cancel = ParallelInsertConfig {
        wet_mix: 0.5,
        mix_law: MixLaw::Linear,
        wet_polarity: PhasePolarity::Inverted,
        reported_wet_latency_samples: 64,
        ..ParallelInsertConfig::default()
    };
    let cancel_plan = plan_slot_alignment(&cancel, SampleRateHz(48_000));
    assert!(cancel_plan.is_ok());
    if let Ok(p) = cancel_plan {
        assert!(p.zero_phase_aligned);
        assert!(p.warnings.contains("W_POLARITY_FULL_CANCELLATION"));
    }
}

#[test]
fn test_bypass_aligned_preserves_latency() {
    let cfg = ParallelInsertConfig {
        wet_mix: 0.4,
        reported_wet_latency_samples: 512,
        alignment_mode: AlignmentMode::BypassAligned,
        bypassed: true,
        ..ParallelInsertConfig::default()
    };
    let plan = plan_slot_alignment(&cfg, SampleRateHz(48_000));
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.dry_delay_samples, 512);
        assert_eq!(p.external_reported_latency_samples, 512);
        assert!(p.bypass_latency_preserved);
        assert!((p.gains.dry_gain - 1.0).abs() < 1e-12);
        assert!((p.gains.wet_gain - 0.0).abs() < 1e-12);
    }
}

#[test]
fn test_realtime_immediate_policy_rejected() {
    let cfg = ParallelInsertConfig {
        is_realtime: true,
        latency_change_policy: LatencyChangePolicy::Immediate,
        ..ParallelInsertConfig::default()
    };
    let res = plan_slot_alignment(&cfg, SampleRateHz(48_000));
    assert!(matches!(
        res,
        Err(ParallelInsertError::RealtimeImmediateSwitchForbidden)
    ));
    if let Err(err) = res {
        assert!(err.to_string().contains("实时音频线程禁止使用立即切换"));
    }
}

#[test]
fn test_channel_chain_and_audit_snapshot() {
    let mut ch1_slots = BTreeMap::new();
    ch1_slots.insert(
        InsertSlotId(0),
        ParallelInsertConfig {
            wet_mix: 0.5,
            reported_wet_latency_samples: 128,
            ..ParallelInsertConfig::default()
        },
    );
    ch1_slots.insert(
        InsertSlotId(1),
        ParallelInsertConfig {
            wet_mix: 0.4,
            reported_wet_latency_samples: 256,
            ..ParallelInsertConfig::default()
        },
    );

    let mut ch2_slots = BTreeMap::new();
    ch2_slots.insert(
        InsertSlotId(0),
        ParallelInsertConfig {
            wet_mix: 0.5,
            reported_wet_latency_samples: 64,
            alignment_mode: AlignmentMode::UncompensatedLegacy,
            ..ParallelInsertConfig::default()
        },
    );

    let ch1 = plan_channel_parallel_chain(ChannelId(1), SampleRateHz(48_000), &ch1_slots, 1024);
    let ch2 = plan_channel_parallel_chain(ChannelId(2), SampleRateHz(48_000), &ch2_slots, 1024);
    assert!(ch1.is_ok());
    assert!(ch2.is_ok());

    if let (Ok(p1), Ok(p2)) = (ch1, ch2) {
        assert_eq!(p1.total_external_latency_samples, 384);
        assert!(p1.all_slots_zero_phase);
        assert!(!p2.all_slots_zero_phase);

        let audit = build_spec_audit_snapshot(&[p1, p2]);
        assert_eq!(audit.channel_count, 2);
        assert_eq!(audit.total_slot_count, 3);
        assert_eq!(audit.max_channel_latency_samples, 384);
        assert_eq!(audit.min_channel_latency_samples, 64);
        assert_eq!(audit.inter_channel_skew_samples, 320);
        assert!(audit.compliant_channels.contains(&ChannelId(1)));
        assert!(audit.non_compliant_channels.contains(&ChannelId(2)));
        assert!(
            audit
                .global_warning_codes
                .contains("W_INTER_CHANNEL_LATENCY_SKEW")
        );
    }

    let over_budget =
        plan_channel_parallel_chain(ChannelId(3), SampleRateHz(48_000), &ch1_slots, 300);
    assert!(matches!(
        over_budget,
        Err(ParallelInsertError::ChainLatencyBudgetExceeded { .. })
    ));
}

#[test]
fn test_impulse_zero_phase_exactness() {
    for latency in [0_u32, 1, 17, 64, 513] {
        for law in [
            MixLaw::Linear,
            MixLaw::EqualPower,
            MixLaw::ConstantGainDb,
            MixLaw::DryThroughWetAdd,
        ] {
            let report = verify_zero_phase_impulse(SampleRateHz(48_000), latency, 0.35, law);
            assert!(report.is_ok());
            if let Ok(r) = report {
                assert!(r.is_zero_phase_exact);
                assert_eq!(r.peak_error_samples, 0);
                assert!(r.amplitude_error < 1e-12);
                assert!(r.secondary_peak_magnitude < 1e-12);
            }
        }
    }
}

#[test]
fn test_processor_stereo_reconfigure_and_non_finite_guard() {
    let cfg = ParallelInsertConfig {
        wet_mix: 0.5,
        reported_wet_latency_samples: 8,
        ..ParallelInsertConfig::default()
    };
    let created = ParallelInsertProcessor::new(SampleRateHz(48_000), 2, 64, cfg);
    assert!(created.is_ok());
    if let Ok(mut proc_unit) = created {
        let mut dry_l = vec![0.0_f64; 32];
        let mut dry_r = vec![0.0_f64; 32];
        let mut wet_l = vec![0.0_f64; 32];
        let mut wet_r = vec![0.0_f64; 32];
        dry_l[0] = 1.0;
        dry_r[0] = -1.0;
        wet_l[8] = 1.0;
        wet_r[8] = -1.0;
        let mut out_l = vec![0.0_f64; 32];
        let mut out_r = vec![0.0_f64; 32];

        let dry_refs: [&[f64]; 2] = [&dry_l, &dry_r];
        let wet_refs: [&[f64]; 2] = [&wet_l, &wet_r];
        let mut out_refs: [&mut [f64]; 2] = [&mut out_l, &mut out_r];
        let res = proc_unit.process_block(&dry_refs, &wet_refs, &mut out_refs);
        assert!(res.is_ok());
        assert!((out_l[8] - 1.0).abs() < 1e-12);
        assert!((out_r[8] + 1.0).abs() < 1e-12);

        let reconf = proc_unit.reconfigure_latency(16, 0, true, LatencyChangePolicy::MuteRamp);
        assert!(reconf.is_ok());
        if let Ok(plan) = reconf {
            assert_eq!(plan.dry_delay_samples, 16);
        }

        let mut bad_dry_l = vec![0.0_f64; 8];
        bad_dry_l[3] = f64::INFINITY;
        let bad_dry_r = vec![0.0_f64; 8];
        let wet_ok_l = vec![0.0_f64; 8];
        let wet_ok_r = vec![0.0_f64; 8];
        let mut out_s_l = vec![0.0_f64; 8];
        let mut out_s_r = vec![0.0_f64; 8];
        let bad_dry_refs: [&[f64]; 2] = [&bad_dry_l, &bad_dry_r];
        let wet_ok_refs: [&[f64]; 2] = [&wet_ok_l, &wet_ok_r];
        let mut out_s_refs: [&mut [f64]; 2] = [&mut out_s_l, &mut out_s_r];
        let err_res = proc_unit.process_block(&bad_dry_refs, &wet_ok_refs, &mut out_s_refs);
        assert!(matches!(
            err_res,
            Err(ParallelInsertError::NonFiniteSampleDetected {
                channel_index: 0,
                sample_index: 3,
                ..
            })
        ));
    }
}

#[test]
fn test_processor_dimension_validation() {
    let cfg = ParallelInsertConfig::default();
    let created = ParallelInsertProcessor::new(SampleRateHz(48_000), 2, 16, cfg);
    assert!(created.is_ok());
    if let Ok(mut proc_unit) = created {
        let dry_l = vec![0.0_f64; 8];
        let wet_l = vec![0.0_f64; 8];
        let wet_r = vec![0.0_f64; 8];
        let mut out_l = vec![0.0_f64; 8];
        let mut out_r = vec![0.0_f64; 8];
        let dry_refs: [&[f64]; 1] = [&dry_l];
        let wet_refs: [&[f64]; 2] = [&wet_l, &wet_r];
        let mut out_refs: [&mut [f64]; 2] = [&mut out_l, &mut out_r];
        assert!(matches!(
            proc_unit.process_block(&dry_refs, &wet_refs, &mut out_refs),
            Err(ParallelInsertError::ChannelMismatch {
                expected: 2,
                actual: 1,
                ..
            })
        ));

        let dry_big = vec![0.0_f64; 32];
        let wet_big = vec![0.0_f64; 32];
        let mut out_big_l = vec![0.0_f64; 32];
        let mut out_big_r = vec![0.0_f64; 32];
        let dry_big_refs: [&[f64]; 2] = [&dry_big, &dry_big];
        let wet_big_refs: [&[f64]; 2] = [&wet_big, &wet_big];
        let mut out_big_refs: [&mut [f64]; 2] = [&mut out_big_l, &mut out_big_r];
        assert!(matches!(
            proc_unit.process_block(&dry_big_refs, &wet_big_refs, &mut out_big_refs),
            Err(ParallelInsertError::BlockExceedsCapacity {
                block_len: 32,
                max_block_size: 16
            })
        ));
    }
}
