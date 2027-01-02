use super::*;

fn make_spec(stream_id: u32, fill_pattern: SilenceFillPattern) -> AlsaStreamSpec {
    let mut config = AlsaRecoveryConfig::default_low_latency(48_000, 2);
    config.fill_pattern = fill_pattern;
    AlsaStreamSpec {
        stream_id,
        device_name: "hw:0,0".to_owned(),
        direction: PcmStreamDirection::Playback,
        config,
    }
}

#[test]
fn config_validation_rejects_bad_bounds() {
    let mut cfg = AlsaRecoveryConfig::default_low_latency(48_000, 2);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000;
    let err = cfg.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率无效"));
    }

    let mut cfg2 = AlsaRecoveryConfig::default_low_latency(48_000, 2);
    cfg2.buffer_frames = 128;
    let err2 = cfg2.validate().err();
    assert!(err2.is_some());
    if let Some(e) = err2 {
        assert!(e.to_string().contains("缓冲区帧数不足"));
    }
}

#[test]
fn epipe_prepare_silence_prefill_and_restart_cycle() {
    let spec = make_spec(1, SilenceFillPattern::Zero);
    let mut machine = match AlsaRecoveryMachine::new(spec) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    assert!(machine.configure_hw_params().is_ok());
    let plan = machine.prepare();
    assert!(plan.is_ok());
    let mut buf = vec![0.75_f32; 256 * 2];
    let fill = machine.prefill_silence(&mut buf, 256);
    assert!(fill.is_ok());
    if let Ok(report) = fill {
        assert_eq!(report.frames_filled, 256);
        assert_eq!(report.samples_written, 512);
        assert_eq!(report.max_abs_sample, 0.0_f32);
    }
    assert!(buf.iter().all(|s| *s == 0.0_f32));
    assert!(machine.start().is_ok());
    assert!(machine.write_frames(128).is_ok());

    let dec = machine.handle_pcm_error(AlsaErrorCode::Epipe, 10_000);
    assert!(dec.is_ok());
    if let Ok(d) = dec {
        assert_eq!(d.previous_state, PcmState::Running);
        assert_eq!(d.next_state, PcmState::Xrun);
        assert_eq!(d.action, RecoveryAction::CallPrepare);
    }
    assert!(machine.write_frames(64).is_err());

    assert!(machine.prepare().is_ok());
    assert!(machine.prefill_silence(&mut buf, 256).is_ok());
    assert!(machine.start().is_ok());
    assert!(machine.write_frames(128).is_ok());

    let snap = machine.snapshot();
    assert_eq!(snap.state, PcmState::Running);
    assert_eq!(snap.total_xruns, 1);
    assert_eq!(snap.total_epipe, 1);
    assert_eq!(snap.consecutive_xruns, 0);
    assert_eq!(snap.total_prepare_calls, 2);
    assert_eq!(snap.total_silence_frames_filled, 512);
}

#[test]
fn consecutive_epipe_overflow_disconnects_stream() {
    let mut spec = make_spec(2, SilenceFillPattern::Zero);
    spec.config.max_consecutive_xruns = 2;
    let mut machine = match AlsaRecoveryMachine::new(spec) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(machine.configure_hw_params().is_ok());
    assert!(machine.prepare().is_ok());
    assert!(machine.start().is_ok());

    let d1 = machine.handle_pcm_error(AlsaErrorCode::Epipe, 1_000);
    assert!(matches!(d1, Ok(ref d) if d.action == RecoveryAction::CallPrepare));
    let d2 = machine.handle_pcm_error(AlsaErrorCode::Epipe, 2_000);
    assert!(matches!(d2, Ok(ref d) if d.action == RecoveryAction::CallPrepare));
    let d3 = machine.handle_pcm_error(AlsaErrorCode::Epipe, 3_000);
    assert!(matches!(
        d3,
        Ok(ref d) if d.next_state == PcmState::Disconnected && d.action == RecoveryAction::FailDisconnect
    ));
    assert!(
        machine
            .handle_pcm_error(AlsaErrorCode::Epipe, 4_000)
            .is_err()
    );
}

#[test]
fn estrpipe_suspend_resume_and_retry_exhaustion() {
    let mut spec = make_spec(3, SilenceFillPattern::DitheredZero);
    spec.config.max_suspend_resume_retries = 2;
    let mut machine = match AlsaRecoveryMachine::new(spec) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(machine.configure_hw_params().is_ok());
    assert!(machine.prepare().is_ok());
    assert!(machine.start().is_ok());

    let d = machine.handle_pcm_error(AlsaErrorCode::Estrpipe, 5_000);
    assert!(matches!(
        d,
        Ok(ref x) if x.next_state == PcmState::Suspended && x.action == RecoveryAction::WaitResumeThenPrepare
    ));
    let r1 = machine.complete_suspend_resume(false);
    assert!(matches!(r1, Ok(RecoveryAction::WaitResumeThenPrepare)));
    let r_ok = machine.complete_suspend_resume(true);
    assert!(matches!(r_ok, Ok(RecoveryAction::CallPrepare)));
    assert_eq!(machine.state(), PcmState::Xrun);

    assert!(machine.prepare().is_ok());
    let mut buf = vec![0.0_f32; 4 * 2];
    let fill = machine.prefill_silence(&mut buf, 4);
    assert!(fill.is_ok());
    assert!(buf.iter().all(|s| s.abs() <= 1.0e-6_f32));
}

#[test]
fn ramp_down_silence_fill_and_non_finite_guard() {
    let spec = make_spec(4, SilenceFillPattern::RampDownThenZero);
    let mut machine = match AlsaRecoveryMachine::new(spec) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(machine.configure_hw_params().is_ok());
    assert!(machine.prepare().is_ok());

    let mut buf = vec![1.0_f32; 4 * 2];
    let fill = machine.prefill_silence(&mut buf, 4);
    assert!(fill.is_ok());
    assert!((buf[0] - 1.0_f32).abs() < 1.0e-6_f32);
    assert!((buf[6] - 0.0_f32).abs() < 1.0e-6_f32);

    let mut bad = vec![0.0_f32; 4 * 2];
    bad[3] = f32::NAN;
    let err = machine.prefill_silence(&mut bad, 4);
    assert!(matches!(
        err,
        Err(AlsaXrunError::NonFiniteSample { index: 3 })
    ));
}

#[test]
fn drain_completion_and_timeout_transition() {
    let spec = make_spec(5, SilenceFillPattern::Zero);
    let mut machine = match AlsaRecoveryMachine::new(spec) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(machine.configure_hw_params().is_ok());
    assert!(machine.prepare().is_ok());
    assert!(machine.start().is_ok());
    assert!(machine.begin_drain(256).is_ok());

    let p1 = machine.poll_drain(5_000, 128);
    assert!(matches!(
        p1,
        Ok(DrainPollStatus::InProgress {
            remaining_frames: 128
        })
    ));
    let p2 = machine.poll_drain(10_000, 128);
    assert!(matches!(p2, Ok(DrainPollStatus::Completed)));
    assert_eq!(machine.state(), PcmState::Setup);

    assert!(machine.prepare().is_ok());
    assert!(machine.start().is_ok());
    assert!(machine.begin_drain(512).is_ok());
    let pt = machine.poll_drain(25_000, 64);
    assert!(matches!(
        pt,
        Ok(DrainPollStatus::TimedOut { elapsed_us: 25_000 })
    ));
    assert_eq!(machine.state(), PcmState::Xrun);
}

#[test]
fn registry_tracks_fleet_health_and_audit() {
    let mut registry = AlsaRecoveryRegistry::new();
    assert!(
        registry
            .register_stream(make_spec(10, SilenceFillPattern::Zero))
            .is_ok()
    );
    assert!(
        registry
            .register_stream(make_spec(20, SilenceFillPattern::Zero))
            .is_ok()
    );
    assert!(matches!(
        registry.register_stream(make_spec(10, SilenceFillPattern::Zero)),
        Err(AlsaXrunError::DuplicateStreamId { stream_id: 10 })
    ));

    if let Ok(m1) = registry.get_mut(10) {
        assert!(m1.configure_hw_params().is_ok());
        assert!(m1.prepare().is_ok());
        assert!(m1.start().is_ok());
        assert!(m1.handle_pcm_error(AlsaErrorCode::Epipe, 100).is_ok());
        assert!(m1.prepare().is_ok());
        assert!(m1.start().is_ok());
    }
    if let Ok(m2) = registry.get_mut(20) {
        assert!(m2.configure_hw_params().is_ok());
        assert!(m2.prepare().is_ok());
        assert!(m2.start().is_ok());
        assert!(m2.handle_pcm_error(AlsaErrorCode::Enodev, 200).is_ok());
    }

    assert_eq!(registry.healthy_stream_ids().len(), 1);
    assert_eq!(registry.disconnected_stream_ids().len(), 1);
    let summary = registry.audit_summary();
    assert_eq!(summary.stream_count, 2);
    assert_eq!(summary.running_count, 1);
    assert_eq!(summary.disconnected_count, 1);
    assert_eq!(summary.total_xruns, 1);
    assert_eq!(summary.total_prepare_calls, 3);
}
