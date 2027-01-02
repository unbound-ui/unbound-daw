use super::*;

fn build_demo_machine(policy: ResyncPolicy) -> SampleRateResyncMachine {
    let rate_48 = SampleRateHz::new(48_000)
        .ok()
        .unwrap_or(SampleRateHz(48_000));
    let block_256 = BlockSize::new(256).ok().unwrap_or(BlockSize(256));
    let clock = ClockDomainState::new(ClockDomainKind::InternalCrystal, rate_48, block_256, true);
    let mut machine = SampleRateResyncMachine::new(clock, policy, FadeConfig::studio_default());
    let _ = machine.register_plugin(PluginNode::new(
        10,
        "均衡器",
        0,
        rate_48,
        block_256,
        32,
        true,
    ));
    let _ = machine.register_plugin(PluginNode::new(
        20,
        "压缩器",
        1,
        rate_48,
        block_256,
        64,
        false,
    ));
    let _ = machine.register_plugin(PluginNode::new(
        30,
        "限幅器",
        2,
        rate_48,
        block_256,
        128,
        false,
    ));
    machine.register_resampler(ResamplerSlot::new(1, rate_48, rate_48, 64));
    machine.register_filter(FilterSlot::new(1, 20_000.0, 0.707, rate_48));
    machine
}

#[test]
fn full_resync_commit_and_fade_in_lifecycle() {
    let mut m = build_demo_machine(ResyncPolicy::strict_studio());
    let rate_96 = SampleRateHz::new(96_000);
    assert!(rate_96.is_ok());
    let rate_96 = match rate_96 {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let block_512 = match BlockSize::new(512) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let target =
        ClockDomainState::new(ClockDomainKind::ExternalWordClock, rate_96, block_512, true);
    let tx_id = match m.begin_resync(target, TransitionReason::UserSelection, 100) {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(tx_id, 1);
    assert_eq!(m.phase(), ResyncPhase::FadingOut);
    assert!(!m.is_audio_muted());

    assert_eq!(m.advance_fade_out(240, 105), Ok(false));
    assert!(m.verify_suspended().is_err());
    assert_eq!(m.advance_fade_out(240, 110), Ok(true));
    assert_eq!(m.phase(), ResyncPhase::Suspended);
    assert!(m.is_audio_muted());

    assert!(m.switch_clock_domain(115).is_ok());
    assert_eq!(m.phase(), ResyncPhase::SwitchingClock);
    assert_eq!(m.invalidate_coefficients(120), Ok((1, 1)));
    assert_eq!(m.resampler(1).map(|r| r.valid), Some(false));
    assert_eq!(m.filter(1).map(|f| f.valid), Some(false));

    assert!(m.begin_pipeline_rebuild(125).is_ok());
    assert_eq!(m.phase(), ResyncPhase::RebuildingPipeline);
    assert!(m.prepare_next_plugin(20, 64, Ok(()), 130).is_err());
    assert!(m.prepare_next_plugin(10, 48, Ok(()), 131).is_ok());
    assert!(m.prepare_next_plugin(20, 96, Ok(()), 132).is_ok());
    assert!(m.prepare_next_plugin(30, 192, Ok(()), 133).is_ok());

    let report = match m.commit_pipeline(140) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(report.committed);
    assert!(!report.rolled_back);
    assert_eq!(report.final_rate_hz, 96_000);
    assert_eq!(report.final_block_size, 512);
    assert_eq!(report.prepared_count, 3);
    assert_eq!(report.total_latency_samples, 336);
    assert_eq!(m.phase(), ResyncPhase::FadingIn);
    assert_eq!(m.resampler(1).map(|r| r.valid), Some(true));
    assert_eq!(m.filter(1).map(|f| f.valid), Some(true));

    assert_eq!(m.advance_fade_in(2_000, 155), Ok(true));
    assert_eq!(m.phase(), ResyncPhase::Idle);
    assert!(!m.is_audio_muted());
    assert!(m.audit_invariants().is_ok());
}

#[test]
fn prepare_failure_triggers_reverse_sequential_rollback() {
    let mut m = build_demo_machine(ResyncPolicy::strict_studio());
    let before_checksum = m.compute_state_checksum();
    let rate_44 = match SampleRateHz::new(44_100) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let block_128 = match BlockSize::new(128) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let target = ClockDomainState::new(ClockDomainKind::InternalCrystal, rate_44, block_128, true);
    assert!(
        m.begin_resync(target, TransitionReason::HardwareHotPlug, 200)
            .is_ok()
    );
    assert_eq!(m.advance_fade_out(1_000, 210), Ok(true));
    assert!(m.switch_clock_domain(215).is_ok());
    assert_eq!(m.invalidate_coefficients(220), Ok((1, 1)));
    assert!(m.begin_pipeline_rebuild(225).is_ok());

    assert!(m.prepare_next_plugin(10, 32, Ok(()), 230).is_ok());
    assert!(m.prepare_next_plugin(20, 64, Ok(()), 231).is_ok());
    let fail = m.prepare_next_plugin(30, 128, Err("缓冲区重分配超时".to_string()), 232);
    assert!(fail.is_err());
    assert_eq!(m.phase(), ResyncPhase::RollingBack);

    assert_eq!(m.step_rollback(235), Ok(Some(20)));
    assert_eq!(m.step_rollback(236), Ok(Some(10)));
    assert_eq!(m.step_rollback(237), Ok(None));

    let report = match m.finalize_rollback(240) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(!report.committed);
    assert!(report.rolled_back);
    assert_eq!(report.final_rate_hz, 48_000);
    assert_eq!(report.rolled_back_count, 2);
    assert_eq!(m.phase(), ResyncPhase::Idle);
    assert_eq!(m.plugin(10).map(|p| p.active_rate.get()), Some(48_000));
    assert_eq!(m.plugin(20).map(|p| p.active_rate.get()), Some(48_000));
    assert_eq!(m.plugin(30).map(|p| p.state), Some(PluginState::Failed));
    assert!(m.verify_checksum(before_checksum).is_err());
    assert_eq!(m.resampler(1).map(|r| r.valid), Some(true));
    assert_eq!(m.filter(1).map(|f| f.valid), Some(true));
    assert!(m.audit_invariants().is_ok());
}

#[test]
fn live_resilient_policy_bypasses_optional_plugin_failure() {
    let mut m = build_demo_machine(ResyncPolicy::live_resilient());
    let rate_48 = match SampleRateHz::new(48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let block_128 = match BlockSize::new(128) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let target = ClockDomainState::new(ClockDomainKind::UsbIsochronous, rate_48, block_128, false);
    assert!(
        m.begin_resync(target, TransitionReason::DriverRecovery, 300)
            .is_ok()
    );
    assert_eq!(m.advance_fade_out(1_000, 310), Ok(true));
    assert!(m.switch_clock_domain(315).is_ok());
    assert_eq!(m.invalidate_coefficients(320), Ok((1, 1)));
    assert!(m.begin_pipeline_rebuild(325).is_ok());

    assert!(
        m.prepare_next_plugin(10, 32, Err("临时分配失败".to_string()), 330)
            .is_ok()
    );
    assert_eq!(m.plugin(10).map(|p| p.state), Some(PluginState::Bypassed));
    assert!(m.prepare_next_plugin(20, 64, Ok(()), 331).is_ok());
    assert!(m.prepare_next_plugin(30, 128, Ok(()), 332).is_ok());

    let report = match m.commit_pipeline(340) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(report.committed);
    assert_eq!(report.bypassed_count, 1);
    assert_eq!(report.prepared_count, 2);
    assert_eq!(report.total_latency_samples, 192);
}

#[test]
fn nyquist_clamping_and_validation_guards() {
    assert!(SampleRateHz::new(100).is_err());
    assert!(BlockSize::new(4).is_err());
    assert!(FadeConfig::new(0, 10, FadeCurve::Linear, true).is_err());

    let rate_96 = match SampleRateHz::new(96_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let rate_22 = match SampleRateHz::new(22_050) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut filter = FilterSlot::new(99, 20_000.0, 1.2, rate_96);
    assert!(!filter.nyquist_clamped);
    filter.rebuild_for_rate(rate_22);
    assert!(filter.nyquist_clamped);
    assert!(filter.cutoff_hz <= rate_22.nyquist());

    let mut m = build_demo_machine(ResyncPolicy::strict_studio());
    let unlocked = ClockDomainState::new(
        ClockDomainKind::ExternalWordClock,
        rate_96,
        BlockSize(256),
        false,
    );
    assert!(matches!(
        m.begin_resync(unlocked, TransitionReason::ExternalClockDrift, 400),
        Err(ResyncError::ClockDomainLocked { .. })
    ));

    m.mark_faulted(405, "检测到异常时钟跳变");
    assert_eq!(m.phase(), ResyncPhase::Faulted);
    assert!(m.is_audio_muted());
    assert!(m.clear_fault(410).is_ok());
    assert_eq!(m.phase(), ResyncPhase::Idle);
    assert!(!m.is_audio_muted());
}
