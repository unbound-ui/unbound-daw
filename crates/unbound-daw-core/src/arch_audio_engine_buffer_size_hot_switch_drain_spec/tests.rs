use super::{
    BufferSwitchConfig, ChannelDrainState, DrainPolicy, DrainSpecError, FadeCurve,
    HotSwitchDrainCoordinator, NodeDrainCategory, SwitchPhase, SwitchRequest, SwitchTrigger,
};

fn build_sample_request(target_buffer_size: u32, policy: DrainPolicy) -> SwitchRequest {
    SwitchRequest {
        request_id: 42,
        target_buffer_size,
        sample_rate_hz: 48_000,
        channel_count: 2,
        policy,
        fade_curve: FadeCurve::RaisedCosine,
        fade_out_frames: 128,
        fade_in_frames: 128,
        trigger: SwitchTrigger::UserPreference,
        requested_at_ms: 100,
    }
}

#[test]
fn presets_and_validation_work() {
    assert!(BufferSwitchConfig::studio_low_jitter().validate().is_ok());
    assert!(BufferSwitchConfig::live_zero_dropout().validate().is_ok());
    assert!(BufferSwitchConfig::mastering_tail_safe().validate().is_ok());
    assert!(BufferSwitchConfig::emergency_recovery().validate().is_ok());

    let mut bad = BufferSwitchConfig::studio_low_jitter();
    bad.allowed_sizes.clear();
    let err = bad.validate();
    assert_eq!(err, Err(DrainSpecError::EmptyAllowedSizes));
    if let Err(e) = err {
        assert!(e.to_string().contains("不能为空"));
    }

    let mut bad_pow2 = BufferSwitchConfig::studio_low_jitter();
    bad_pow2.allowed_sizes.insert(300);
    assert_eq!(
        bad_pow2.validate(),
        Err(DrainSpecError::NonPowerOfTwoBufferSize(300))
    );
}

#[test]
fn full_lifecycle_tail_preserve_completes_cleanly() {
    let config = BufferSwitchConfig::studio_low_jitter();
    let mut coord = match HotSwitchDrainCoordinator::new(config, 256, 48_000, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(
        coord
            .register_node(ChannelDrainState::new(
                "inst-1".to_string(),
                NodeDrainCategory::InstrumentPlugin,
                128,
                -110.0,
                0,
            ))
            .is_ok()
    );
    assert!(
        coord
            .register_node(ChannelDrainState::new(
                "reverb-1".to_string(),
                NodeDrainCategory::AuxBus,
                256,
                -42.0,
                1,
            ))
            .is_ok()
    );

    let ordered = coord.ordered_drain_node_ids();
    assert_eq!(ordered, vec!["inst-1".to_string(), "reverb-1".to_string()]);

    let req = build_sample_request(512, DrainPolicy::TailPreserveSwitch);
    assert!(coord.request_switch(req).is_ok());
    assert_eq!(coord.phase(), SwitchPhase::QuiescingInputs);

    assert_eq!(coord.advance_frame(64, 102, 0), Ok(SwitchPhase::FadingOut));
    assert_eq!(
        coord.advance_frame(128, 105, 0),
        Ok(SwitchPhase::DrainingPdc)
    );
    assert_eq!(
        coord.advance_frame(256, 110, 0),
        Ok(SwitchPhase::DrainingReverbTails)
    );

    assert!(coord.update_node_progress("reverb-1", 0, -108.0, 0).is_ok());
    assert_eq!(
        coord.advance_frame(64, 112, 0),
        Ok(SwitchPhase::SwappingBuffers)
    );
    assert_eq!(
        coord.advance_frame(64, 114, 0),
        Ok(SwitchPhase::PrimingNewBuffer)
    );
    assert_eq!(coord.current_buffer_size(), 512);
    assert_eq!(coord.advance_frame(512, 125, 0), Ok(SwitchPhase::FadingIn));
    assert_eq!(coord.advance_frame(128, 128, 0), Ok(SwitchPhase::Completed));

    let report = match coord.audit_report() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.final_phase, SwitchPhase::Completed);
    assert_eq!(report.previous_buffer_size, 256);
    assert_eq!(report.active_buffer_size, 512);
    assert_eq!(report.drained_nodes, 2);
    assert_eq!(report.bypassed_nodes, 0);
    assert!(!report.click_risk_detected);
    assert_ne!(report.fingerprint_fnv1a64, 0);
}

#[test]
fn fade_curves_and_block_gain_behave_monotonically() {
    for curve in [
        FadeCurve::Linear,
        FadeCurve::EqualPower,
        FadeCurve::RaisedCosine,
        FadeCurve::Exponential,
    ] {
        assert!((curve.evaluate(0.0) - 0.0).abs() < 1e-6);
        assert!((curve.evaluate(1.0) - 1.0).abs() < 1e-6);
        let a = curve.evaluate(0.25);
        let b = curve.evaluate(0.5);
        let c = curve.evaluate(0.75);
        assert!(a <= b && b <= c);
    }

    let config = BufferSwitchConfig::studio_low_jitter();
    let mut coord = match HotSwitchDrainCoordinator::new(config, 256, 48_000, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        coord
            .request_switch(build_sample_request(128, DrainPolicy::FadeOutAndZero))
            .is_ok()
    );

    let mut samples = [1.0_f32; 8];
    coord.apply_fade_gain_to_block(&mut samples, false);
    assert!(samples[0] >= samples[7]);
    assert!(
        samples
            .iter()
            .all(|s| s.is_finite() && *s >= 0.0 && *s <= 1.0)
    );
}

#[test]
fn xrun_overload_triggers_auto_rollback() {
    let config = BufferSwitchConfig::live_zero_dropout();
    let mut coord = match HotSwitchDrainCoordinator::new(config, 128, 48_000, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(
        coord
            .request_switch(build_sample_request(64, DrainPolicy::FadeOutAndZero))
            .is_ok()
    );
    let phase = coord.advance_frame(32, 102, 5);
    assert_eq!(phase, Ok(SwitchPhase::RolledBack));
    assert_eq!(coord.current_buffer_size(), 128);

    let report = match coord.audit_report() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.final_phase, SwitchPhase::RolledBack);
    assert!(report.warning_flags.contains("欠载超限自动回滚"));
}

#[test]
fn timeout_bypasses_stalled_nodes_and_flags_click_risk() {
    let config = BufferSwitchConfig::live_zero_dropout();
    let mut coord = match HotSwitchDrainCoordinator::new(config, 256, 48_000, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(
        coord
            .register_node(ChannelDrainState::new(
                "stalled-fx".to_string(),
                NodeDrainCategory::EffectPlugin,
                1024,
                -20.0,
                4,
            ))
            .is_ok()
    );
    assert!(
        coord
            .request_switch(build_sample_request(512, DrainPolicy::WaitFullSilence))
            .is_ok()
    );
    let phase = coord.advance_frame(32, 900, 0);
    assert_eq!(phase, Ok(SwitchPhase::SwappingBuffers));

    let report = match coord.audit_report() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.bypassed_nodes, 1);
    assert!(report.click_risk_detected);
    assert!(report.warning_flags.contains("排空超时强制旁路未完成节点"));
}

#[test]
fn immediate_cut_policy_is_controlled_and_metrics_calculated() {
    let strict_cfg = BufferSwitchConfig::studio_low_jitter();
    let mut strict = match HotSwitchDrainCoordinator::new(strict_cfg, 256, 48_000, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        strict.request_switch(build_sample_request(512, DrainPolicy::ImmediateMuteCut)),
        Err(DrainSpecError::PolicyForbidden(
            DrainPolicy::ImmediateMuteCut
        ))
    );

    let emergency_cfg = BufferSwitchConfig::emergency_recovery();
    let mut emergency = match HotSwitchDrainCoordinator::new(emergency_cfg, 256, 48_000, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        emergency
            .request_switch(build_sample_request(512, DrainPolicy::ImmediateMuteCut))
            .is_ok()
    );
    assert_eq!(emergency.phase(), SwitchPhase::SwappingBuffers);

    let metrics = match emergency.compute_latency_metrics() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(metrics.new_block_duration_ms > metrics.old_block_duration_ms);
    assert!(metrics.estimated_peak_memory_bytes > 0);
}

#[test]
fn clock_regression_and_abort_are_handled_safely() {
    let config = BufferSwitchConfig::studio_low_jitter();
    let mut coord = match HotSwitchDrainCoordinator::new(config, 256, 48_000, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        coord
            .request_switch(build_sample_request(512, DrainPolicy::FadeOutAndZero))
            .is_ok()
    );
    let err = coord.advance_frame(64, 50, 0);
    assert_eq!(
        err,
        Err(DrainSpecError::NonMonotonicElapsedClock {
            previous: 100,
            current: 50,
        })
    );
    assert!(coord.abort("用户主动取消切换").is_ok());
    assert_eq!(coord.phase(), SwitchPhase::Aborted);
    assert!(coord.abort("重复取消").is_err());
}
