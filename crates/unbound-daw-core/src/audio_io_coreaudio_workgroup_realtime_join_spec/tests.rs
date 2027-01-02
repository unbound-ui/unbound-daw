use super::*;

#[test]
fn config_validation_rejects_invalid_bounds() {
    let mut cfg = WorkgroupConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000;
    assert_eq!(
        cfg.validate(),
        Err(CoreAudioWorkgroupError::InvalidSampleRate { rate_hz: 1_000 })
    );

    cfg = WorkgroupConfig::default();
    cfg.buffer_frames = 8;
    assert_eq!(
        cfg.validate(),
        Err(CoreAudioWorkgroupError::InvalidBufferFrames { frames: 8 })
    );

    cfg = WorkgroupConfig::default();
    cfg.max_aux_workers = 0;
    assert_eq!(
        cfg.validate(),
        Err(CoreAudioWorkgroupError::InvalidWorkerLimit { limit: 0 })
    );

    cfg = WorkgroupConfig::default();
    cfg.max_spin_budget_ns = cfg.period_ns();
    assert!(matches!(
        cfg.validate(),
        Err(CoreAudioWorkgroupError::InvalidDeadlineBudget { .. })
    ));
}

#[test]
fn invalid_port_rejected_on_new() {
    let err = CoreAudioWorkgroupCoordinator::new(WorkgroupConfig::default(), 0);
    assert!(matches!(
        err,
        Err(CoreAudioWorkgroupError::InvalidWorkgroupPort)
    ));
}

#[test]
fn register_join_sync_and_leave_lifecycle() {
    let cfg = WorkgroupConfig::default();
    let mut coord = match CoreAudioWorkgroupCoordinator::new(cfg, 42) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    assert!(
        coord
            .register_worker("io-main", WorkgroupThreadRole::PrimaryIoCallback)
            .is_ok()
    );
    assert!(
        coord
            .register_worker("dsp-1", WorkgroupThreadRole::AuxDspWorker)
            .is_ok()
    );
    assert!(
        coord
            .register_worker("synth-1", WorkgroupThreadRole::AuxSynthVoiceWorker)
            .is_ok()
    );

    let tok_main = match coord.join_worker("io-main") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "主线程加入失败：{e}");
            return;
        }
    };
    let tok_dsp = match coord.join_worker("dsp-1") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "DSP 线程加入失败：{e}");
            return;
        }
    };
    let tok_synth = match coord.join_worker("synth-1") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "合成线程加入失败：{e}");
            return;
        }
    };

    assert_eq!(
        coord.join_worker("dsp-1"),
        Err(CoreAudioWorkgroupError::WorkerAlreadyJoined)
    );

    assert_eq!(
        coord.leave_worker("io-main", tok_main),
        Err(CoreAudioWorkgroupError::PrimaryCallbackCannotBeRemovedFirst)
    );

    assert!(
        coord
            .mark_worker_cycle_ready("io-main", tok_main, 200_000)
            .is_ok()
    );
    assert!(
        coord
            .mark_worker_cycle_ready("dsp-1", tok_dsp, 450_000)
            .is_ok()
    );
    assert!(
        coord
            .mark_worker_cycle_ready("synth-1", tok_synth, 300_000)
            .is_ok()
    );

    let report = match coord.finalize_cycle() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "周期结算失败：{e}");
            return;
        }
    };
    assert_eq!(report.cycle_index, 1);
    assert_eq!(report.synced_workers, 3);
    assert_eq!(report.max_worker_elapsed_ns, 450_000);
    assert!(!report.deadline_missed);

    assert!(coord.leave_worker("dsp-1", tok_dsp).is_ok());
    assert!(coord.leave_worker("synth-1", tok_synth).is_ok());
    assert!(coord.leave_worker("io-main", tok_main).is_ok());

    let snap = coord.snapshot();
    assert_eq!(snap.joined_workers, 0);
    assert_eq!(snap.total_workers, 3);
}

#[test]
fn token_refresh_invalidates_old_tokens_and_resyncs() {
    let mut coord = match CoreAudioWorkgroupCoordinator::new(WorkgroupConfig::default(), 100) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(
        coord
            .register_worker("io-main", WorkgroupThreadRole::PrimaryIoCallback)
            .is_ok()
    );
    assert!(
        coord
            .register_worker("dsp-1", WorkgroupThreadRole::AuxDspWorker)
            .is_ok()
    );

    let old_main = match coord.join_worker("io-main") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "主线程加入失败：{e}");
            return;
        }
    };
    let old_dsp = match coord.join_worker("dsp-1") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "辅助线程加入失败：{e}");
            return;
        }
    };

    let event = match coord.trigger_token_refresh(
        TokenRefreshReason::SampleRateChanged,
        200,
        96_000,
        256,
    ) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "触发刷新失败：{e}");
            return;
        }
    };
    assert_eq!(event.old_port_id, 100);
    assert_eq!(event.new_port_id, 200);
    assert_eq!(event.affected_workers, 2);
    assert_eq!(coord.refresh_history().len(), 1);

    assert_eq!(
        coord.mark_worker_cycle_ready("io-main", old_main, 100_000),
        Err(CoreAudioWorkgroupError::TokenRefreshRequired)
    );
    assert_eq!(
        coord.finalize_cycle(),
        Err(CoreAudioWorkgroupError::TokenRefreshRequired)
    );

    let new_main = match coord.refresh_worker_token("io-main", old_main) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "主线程令牌刷新失败：{e}");
            return;
        }
    };
    let new_dsp = match coord.refresh_worker_token("dsp-1", old_dsp) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "辅助线程令牌刷新失败：{e}");
            return;
        }
    };
    assert!(new_main.token_epoch > old_main.token_epoch);
    assert_eq!(new_dsp.port_id, 200);

    assert_eq!(
        coord.mark_worker_cycle_ready("io-main", old_main, 100_000),
        Err(CoreAudioWorkgroupError::MismatchDeviceEpoch {
            expected: 2,
            actual: 1
        })
    );
    assert_eq!(
        coord.refresh_worker_token("io-main", old_main),
        Err(CoreAudioWorkgroupError::StaleTokenSequence)
    );

    assert!(
        coord
            .mark_worker_cycle_ready("io-main", new_main, 120_000)
            .is_ok()
    );
    assert!(
        coord
            .mark_worker_cycle_ready("dsp-1", new_dsp, 220_000)
            .is_ok()
    );
    let report = match coord.finalize_cycle() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "刷新后周期结算失败：{e}");
            return;
        }
    };
    assert!(!report.deadline_missed);
    assert_eq!(report.synced_workers, 2);

    let entry = coord.worker_entry("dsp-1");
    assert_eq!(entry.map(|e| e.refresh_count), Some(1));
}

#[test]
fn deadline_timeout_and_aux_worker_limit_are_enforced() {
    let mut cfg = WorkgroupConfig::default();
    cfg.max_aux_workers = 1;
    let mut coord = match CoreAudioWorkgroupCoordinator::new(cfg, 77) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };

    assert!(
        coord
            .register_worker("aux-a", WorkgroupThreadRole::AuxDspWorker)
            .is_ok()
    );
    assert_eq!(
        coord.register_worker("aux-b", WorkgroupThreadRole::AuxMeteringBridge),
        Err(CoreAudioWorkgroupError::WorkerLimitReached { limit: 1 })
    );
    assert_eq!(
        coord.register_worker("   ", WorkgroupThreadRole::AuxDspWorker),
        Err(CoreAudioWorkgroupError::EmptyWorkerId)
    );
    assert_eq!(
        coord.register_worker("aux-a", WorkgroupThreadRole::AuxDspWorker),
        Err(CoreAudioWorkgroupError::DuplicateWorkerId)
    );

    let tok = match coord.join_worker("aux-a") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "辅助线程加入失败：{e}");
            return;
        }
    };
    let budget = cfg.compute_budget_ns();
    assert_eq!(
        coord.mark_worker_cycle_ready("aux-a", tok, budget + 1),
        Err(CoreAudioWorkgroupError::BarrierTimeoutExceeded {
            elapsed_ns: budget + 1,
            budget_ns: budget
        })
    );
    assert_eq!(coord.snapshot().missed_deadline_total, 1);

    let report = match coord.finalize_cycle() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "周期结算失败：{e}");
            return;
        }
    };
    assert!(report.deadline_missed);
    assert_eq!(report.synced_workers, 0);

    coord.shutdown();
    assert!(!coord.is_active());
    assert_eq!(
        coord.join_worker("aux-a"),
        Err(CoreAudioWorkgroupError::WorkgroupInactive)
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = [
        CoreAudioWorkgroupError::InvalidSampleRate { rate_hz: 1 },
        CoreAudioWorkgroupError::InvalidBufferFrames { frames: 2 },
        CoreAudioWorkgroupError::InvalidWorkerLimit { limit: 0 },
        CoreAudioWorkgroupError::InvalidWorkgroupPort,
        CoreAudioWorkgroupError::EmptyWorkerId,
        CoreAudioWorkgroupError::DuplicateWorkerId,
        CoreAudioWorkgroupError::WorkerNotFound,
        CoreAudioWorkgroupError::WorkerAlreadyJoined,
        CoreAudioWorkgroupError::WorkerNotJoined,
        CoreAudioWorkgroupError::TokenRefreshRequired,
        CoreAudioWorkgroupError::StaleTokenSequence,
        CoreAudioWorkgroupError::PrimaryCallbackCannotBeRemovedFirst,
        CoreAudioWorkgroupError::WorkgroupInactive,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
