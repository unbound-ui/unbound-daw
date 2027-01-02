use super::*;
use std::collections::BTreeMap;

fn build_demo_breaker() -> Result<XrunOverloadCircuitBreaker, String> {
    let config = CircuitBreakerConfig {
        window: SlidingWindowConfig {
            window_capacity: 16,
            window_duration_us: 2_000_000,
            high_load_ratio_permille: 850,
            critical_load_ratio_permille: 950,
            recovery_load_ratio_permille: 650,
            trip_consecutive_xruns: 3,
            trip_window_xrun_count: 5,
            trip_sustained_high_load_samples: 4,
        },
        backoff: CooldownBackoffConfig {
            initial_cooldown_us: 500_000,
            max_cooldown_us: 4_000_000,
            backoff_multiplier_num: 2,
            backoff_multiplier_den: 1,
            half_open_probe_samples: 3,
            stable_reset_samples: 4,
        },
        max_transition_history: 32,
        attribution_top_n: 3,
        step_down_recovery: true,
    };

    let mut breaker = XrunOverloadCircuitBreaker::new(config).map_err(|e| e.to_string())?;

    breaker
        .register_track(TrackNodeSpec {
            track_id: String::from("master"),
            display_name: String::from("主输出总线"),
            priority: TrackPriority::MasterBus,
            is_solo: false,
            is_armed: false,
            estimated_cost_permille: 120,
        })
        .map_err(|e| e.to_string())?;

    breaker
        .register_track(TrackNodeSpec {
            track_id: String::from("vocal_lead"),
            display_name: String::from("主唱独奏轨"),
            priority: TrackPriority::SoloTrack,
            is_solo: true,
            is_armed: true,
            estimated_cost_permille: 180,
        })
        .map_err(|e| e.to_string())?;

    breaker
        .register_track(TrackNodeSpec {
            track_id: String::from("synth_pad"),
            display_name: String::from("铺底合成器轨"),
            priority: TrackPriority::StandardTrack,
            is_solo: false,
            is_armed: false,
            estimated_cost_permille: 260,
        })
        .map_err(|e| e.to_string())?;

    breaker
        .register_track(TrackNodeSpec {
            track_id: String::from("aux_reverb"),
            display_name: String::from("混响发送轨"),
            priority: TrackPriority::AuxiliarySend,
            is_solo: false,
            is_armed: false,
            estimated_cost_permille: 190,
        })
        .map_err(|e| e.to_string())?;

    breaker
        .register_effect(EffectNodeSpec {
            effect_id: String::from("fx_limiter"),
            track_id: String::from("master"),
            display_name: String::from("母带保护限幅器"),
            role: EffectRole::CriticalDynamics,
            estimated_cost_permille: 60,
            bypass_safe: false,
        })
        .map_err(|e| e.to_string())?;

    breaker
        .register_effect(EffectNodeSpec {
            effect_id: String::from("fx_conv_reverb"),
            track_id: String::from("aux_reverb"),
            display_name: String::from("大厅卷积混响"),
            role: EffectRole::NonCriticalReverb,
            estimated_cost_permille: 210,
            bypass_safe: true,
        })
        .map_err(|e| e.to_string())?;

    breaker
        .register_effect(EffectNodeSpec {
            effect_id: String::from("fx_tape_delay"),
            track_id: String::from("synth_pad"),
            display_name: String::from("磁带延迟"),
            role: EffectRole::NonCriticalDelay,
            estimated_cost_permille: 110,
            bypass_safe: true,
        })
        .map_err(|e| e.to_string())?;

    breaker
        .register_effect(EffectNodeSpec {
            effect_id: String::from("fx_spectrum"),
            track_id: String::from("master"),
            display_name: String::from("频谱计量仪"),
            role: EffectRole::MeteringAnalysis,
            estimated_cost_permille: 45,
            bypass_safe: true,
        })
        .map_err(|e| e.to_string())?;

    Ok(breaker)
}

fn make_sample(
    sequence: u64,
    timestamp_us: u64,
    dsp_elapsed_us: u32,
    xrun_count: u32,
) -> AudioCallbackSample {
    let mut track_loads_us = BTreeMap::new();
    track_loads_us.insert(String::from("synth_pad"), dsp_elapsed_us / 2);
    track_loads_us.insert(String::from("aux_reverb"), dsp_elapsed_us / 3);
    track_loads_us.insert(String::from("vocal_lead"), dsp_elapsed_us / 6);

    let mut effect_loads_us = BTreeMap::new();
    effect_loads_us.insert(String::from("fx_conv_reverb"), dsp_elapsed_us / 2);
    effect_loads_us.insert(String::from("fx_tape_delay"), dsp_elapsed_us / 4);
    effect_loads_us.insert(String::from("fx_limiter"), dsp_elapsed_us / 10);

    AudioCallbackSample {
        sequence,
        timestamp_us,
        budget_us: 1_000,
        dsp_elapsed_us,
        xrun_count,
        track_loads_us,
        effect_loads_us,
    }
}

#[test]
fn test_config_and_registration_validation() {
    let mut bad_config = CircuitBreakerConfig::default();
    bad_config.window.window_capacity = 0;
    let err = XrunOverloadCircuitBreaker::new(bad_config);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("滑动窗口容量"));
    }

    let mut bad_backoff = CircuitBreakerConfig::default();
    bad_backoff.backoff.max_cooldown_us = 100;
    bad_backoff.backoff.initial_cooldown_us = 500;
    assert!(XrunOverloadCircuitBreaker::new(bad_backoff).is_err());

    let breaker_res = build_demo_breaker();
    assert!(breaker_res.is_ok());
    if let Ok(mut breaker) = breaker_res {
        let dup_track = breaker.register_track(TrackNodeSpec {
            track_id: String::from("master"),
            display_name: String::from("重复总线"),
            priority: TrackPriority::MasterBus,
            is_solo: false,
            is_armed: false,
            estimated_cost_permille: 10,
        });
        assert!(matches!(
            dup_track,
            Err(CircuitBreakerError::DuplicateTrackId(_))
        ));

        let bad_effect = breaker.register_effect(EffectNodeSpec {
            effect_id: String::from("fx_orphan"),
            track_id: String::from("missing_track"),
            display_name: String::from("孤儿效果器"),
            role: EffectRole::NonCriticalModulation,
            estimated_cost_permille: 30,
            bypass_safe: true,
        });
        assert!(matches!(
            bad_effect,
            Err(CircuitBreakerError::UnknownTrackForEffect { .. })
        ));
    }
}

#[test]
fn test_consecutive_xruns_trip_and_stage1_shedding() -> Result<(), String> {
    let mut breaker = build_demo_breaker()?;

    let r1 = breaker
        .observe_callback(make_sample(1, 10_000, 800, 1))
        .map_err(|e| e.to_string())?;
    assert_eq!(r1.state, BreakerState::Closed);
    assert_eq!(r1.metrics.consecutive_xrun_callbacks, 1);

    let r2 = breaker
        .observe_callback(make_sample(2, 20_000, 820, 1))
        .map_err(|e| e.to_string())?;
    assert_eq!(r2.state, BreakerState::Closed);
    assert_eq!(r2.metrics.consecutive_xrun_callbacks, 2);

    let r3 = breaker
        .observe_callback(make_sample(3, 30_000, 830, 1))
        .map_err(|e| e.to_string())?;
    assert_eq!(r3.state, BreakerState::Open);
    assert_eq!(r3.shed_stage, ShedStage::Stage1BypassNonCriticalEffects);
    assert!(r3.state_changed);
    assert!(r3.stage_changed);
    assert!(matches!(
        r3.trip_reason,
        Some(TripReason::ConsecutiveXRuns {
            count: 3,
            threshold: 3
        })
    ));
    assert!(r3.action_plan.bypassed_effects.contains("fx_conv_reverb"));
    assert!(r3.action_plan.bypassed_effects.contains("fx_tape_delay"));
    assert!(r3.action_plan.bypassed_effects.contains("fx_spectrum"));
    assert!(!r3.action_plan.bypassed_effects.contains("fx_limiter"));
    assert!(r3.action_plan.muted_tracks.is_empty());
    assert!(!r3.action_plan.global_output_muted);

    Ok(())
}

#[test]
fn test_escalating_shed_stages_to_global_protective_mute() -> Result<(), String> {
    let mut breaker = build_demo_breaker()?;

    let r1 = breaker
        .observe_callback(make_sample(1, 100_000, 960, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(r1.state, BreakerState::Open);
    assert_eq!(r1.shed_stage, ShedStage::Stage1BypassNonCriticalEffects);
    assert_eq!(breaker.backoff_level(), 1);

    let r2 = breaker
        .observe_callback(make_sample(2, 200_000, 980, 1))
        .map_err(|e| e.to_string())?;
    assert_eq!(r2.state, BreakerState::Open);
    assert_eq!(r2.shed_stage, ShedStage::Stage2MuteNonSoloTracks);
    assert_eq!(breaker.backoff_level(), 2);
    assert!(r2.action_plan.muted_tracks.contains("synth_pad"));
    assert!(r2.action_plan.muted_tracks.contains("aux_reverb"));
    assert!(!r2.action_plan.muted_tracks.contains("vocal_lead"));
    assert!(!r2.action_plan.muted_tracks.contains("master"));
    assert!(!r2.action_plan.global_output_muted);

    let r3 = breaker
        .observe_callback(make_sample(3, 300_000, 1_050, 1))
        .map_err(|e| e.to_string())?;
    assert_eq!(r3.state, BreakerState::Open);
    assert_eq!(r3.shed_stage, ShedStage::Stage3GlobalProtectiveMute);
    assert_eq!(breaker.backoff_level(), 3);
    assert!(r3.action_plan.global_output_muted);
    assert!(r3.action_plan.muted_tracks.contains("master"));
    assert!(r3.action_plan.muted_tracks.contains("vocal_lead"));

    Ok(())
}

#[test]
fn test_half_open_stepwise_recovery_and_backoff_reset() -> Result<(), String> {
    let mut breaker = build_demo_breaker()?;

    let r1 = breaker
        .observe_callback(make_sample(1, 100_000, 1_250, 1))
        .map_err(|e| e.to_string())?;
    assert_eq!(r1.state, BreakerState::Open);
    assert_eq!(r1.shed_stage, ShedStage::Stage2MuteNonSoloTracks);

    let r2 = breaker
        .observe_callback(make_sample(2, 600_000, 500, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(r2.state, BreakerState::HalfOpen);
    assert_eq!(r2.shed_stage, ShedStage::Stage2MuteNonSoloTracks);

    let r3 = breaker
        .observe_callback(make_sample(3, 610_000, 480, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(r3.state, BreakerState::HalfOpen);

    let r4 = breaker
        .observe_callback(make_sample(4, 620_000, 450, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(r4.state, BreakerState::HalfOpen);
    assert_eq!(r4.shed_stage, ShedStage::Stage1BypassNonCriticalEffects);

    let _ = breaker
        .observe_callback(make_sample(5, 630_000, 420, 0))
        .map_err(|e| e.to_string())?;
    let _ = breaker
        .observe_callback(make_sample(6, 640_000, 410, 0))
        .map_err(|e| e.to_string())?;
    let r7 = breaker
        .observe_callback(make_sample(7, 650_000, 400, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(r7.state, BreakerState::Closed);
    assert_eq!(r7.shed_stage, ShedStage::None);
    assert!(r7.action_plan.bypassed_effects.is_empty());
    assert!(r7.action_plan.muted_tracks.is_empty());

    for idx in 8..=11 {
        let _ = breaker
            .observe_callback(make_sample(idx, 650_000 + (idx - 7) * 10_000, 350, 0))
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(breaker.backoff_level(), 0);

    Ok(())
}

#[test]
fn test_half_open_probe_failure_reopens_with_backoff() -> Result<(), String> {
    let mut breaker = build_demo_breaker()?;

    let _ = breaker
        .observe_callback(make_sample(1, 100_000, 960, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(breaker.state(), BreakerState::Open);
    assert_eq!(breaker.backoff_level(), 1);

    let r2 = breaker
        .observe_callback(make_sample(2, 650_000, 500, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(r2.state, BreakerState::HalfOpen);

    let r3 = breaker
        .observe_callback(make_sample(3, 660_000, 910, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(r3.state, BreakerState::Open);
    assert_eq!(r3.shed_stage, ShedStage::Stage2MuteNonSoloTracks);
    assert_eq!(breaker.backoff_level(), 2);
    assert_eq!(breaker.trip_count(), 2);
    assert!(matches!(
        r3.trip_reason,
        Some(TripReason::HalfOpenProbeFailed {
            load_permille: 910,
            xruns: 0
        })
    ));

    let report = breaker.build_diagnostic_report();
    assert_eq!(report.active_cooldown_us, 1_000_000);
    assert_eq!(report.open_until_us, Some(1_660_000));

    Ok(())
}

#[test]
fn test_sustained_high_load_and_diagnostic_attribution_report() -> Result<(), String> {
    let mut breaker = build_demo_breaker()?;

    for idx in 1..=4 {
        let outcome = breaker
            .observe_callback(make_sample(idx, idx * 50_000, 880, 0))
            .map_err(|e| e.to_string())?;
        if idx < 4 {
            assert_eq!(outcome.state, BreakerState::Closed);
        } else {
            assert_eq!(outcome.state, BreakerState::Open);
            assert!(matches!(
                outcome.trip_reason,
                Some(TripReason::SustainedDspOverload {
                    high_samples: 4,
                    ..
                })
            ));
        }
    }

    let report = breaker.build_diagnostic_report();
    assert_eq!(report.state, BreakerState::Open);
    assert_eq!(report.shed_stage, ShedStage::Stage1BypassNonCriticalEffects);
    assert!(report.headline_zh.contains("熔断开启"));
    assert!(!report.recommendations_zh.is_empty());
    assert_eq!(report.top_tracks.len(), 3);
    assert_eq!(report.top_tracks[0].entity_id, "synth_pad");
    assert_eq!(report.top_effects[0].entity_id, "fx_conv_reverb");
    assert!(report.top_effects[0].currently_shed);
    assert_eq!(report.top_tracks[0].entity_kind, AttributionKind::Track);
    assert_eq!(report.top_effects[0].entity_kind, AttributionKind::Effect);
    assert_eq!(report.recent_transitions.len(), 1);

    Ok(())
}

#[test]
fn test_monotonic_guards_solo_toggle_and_manual_reset() -> Result<(), String> {
    let mut breaker = build_demo_breaker()?;
    assert_eq!(breaker.config().attribution_top_n, 3);

    let _ = breaker
        .observe_callback(make_sample(10, 500_000, 970, 1))
        .map_err(|e| e.to_string())?;
    assert_eq!(breaker.state(), BreakerState::Open);

    let bad_seq = breaker.observe_callback(make_sample(10, 510_000, 400, 0));
    assert!(matches!(
        bad_seq,
        Err(CircuitBreakerError::NonMonotonicSequence { .. })
    ));

    let bad_ts = breaker.observe_callback(make_sample(11, 490_000, 400, 0));
    assert!(matches!(
        bad_ts,
        Err(CircuitBreakerError::NonMonotonicTimestamp { .. })
    ));

    breaker
        .set_track_solo("synth_pad", true)
        .map_err(|e| e.to_string())?;
    let plan = breaker.build_shed_action_plan(ShedStage::Stage2MuteNonSoloTracks);
    assert!(!plan.muted_tracks.contains("synth_pad"));
    assert!(plan.muted_tracks.contains("aux_reverb"));

    breaker
        .manual_reset(12, 520_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(breaker.state(), BreakerState::Closed);
    assert_eq!(breaker.shed_stage(), ShedStage::None);
    assert_eq!(breaker.backoff_level(), 0);

    let label_check = format!(
        "{}-{}-{}-{}-{}",
        BreakerState::Closed.label_zh(),
        ShedStage::None.label_zh(),
        EffectRole::CoreInstrument.label_zh(),
        TrackPriority::CriticalBus.label_zh(),
        AttributionKind::Track.label_zh()
    );
    assert!(label_check.contains("闭合正常"));

    Ok(())
}
