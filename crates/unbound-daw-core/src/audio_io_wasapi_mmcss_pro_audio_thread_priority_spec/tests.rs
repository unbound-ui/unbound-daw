use super::{
    AudioQuantumSpec, AvrtPriorityLevel, CallbackBudgetVerdict, DegradationAction, FallbackReason,
    HandleLifecycleState, MmcssRegistrationConfig, MmcssSpecError, MmcssTaskClass,
    MmcssThreadScheduler, compute_system_responsiveness_headroom_us,
};

#[test]
fn task_class_parse_and_metadata() {
    assert_eq!(
        MmcssTaskClass::parse_task_name("Pro Audio"),
        Ok(MmcssTaskClass::ProAudio)
    );
    assert_eq!(
        MmcssTaskClass::parse_task_name("  Audio "),
        Ok(MmcssTaskClass::Audio)
    );
    assert!(MmcssTaskClass::ProAudio.is_realtime_audio_class());
    assert!(!MmcssTaskClass::Games.is_realtime_audio_class());
    assert_eq!(MmcssTaskClass::ProAudio.base_priority_floor(), 25);
    assert_eq!(
        MmcssTaskClass::parse_task_name("Unknown"),
        Err(MmcssSpecError::InvalidTaskName("Unknown".to_string()))
    );
}

#[test]
fn priority_level_steps_and_effective_os_priority() {
    let p = AvrtPriorityLevel::Critical;
    assert_eq!(p.effective_os_priority(MmcssTaskClass::ProAudio), 27);
    assert_eq!(p.step_down(), Some(AvrtPriorityLevel::High));
    assert_eq!(AvrtPriorityLevel::Low.step_down(), None);
    assert_eq!(AvrtPriorityLevel::Critical.step_up(), None);
    assert_eq!(
        AvrtPriorityLevel::from_offset(1),
        Ok(AvrtPriorityLevel::High)
    );
    assert_eq!(
        AvrtPriorityLevel::from_offset(5),
        Err(MmcssSpecError::InvalidPriorityLevel(5))
    );
}

#[test]
fn quantum_spec_and_headroom_computation() {
    let q = match AudioQuantumSpec::new(48_000, 128) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    let deadline = match q.deadline_us() {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    assert_eq!(deadline, 2_666);
    assert_eq!(q.safe_fallback_frames(), 256);

    let headroom = match compute_system_responsiveness_headroom_us(2_667, 20) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    assert_eq!(headroom, 2_133);

    assert_eq!(
        AudioQuantumSpec::new(4_000, 128),
        Err(MmcssSpecError::InvalidSampleRate(4_000))
    );
    assert_eq!(
        compute_system_responsiveness_headroom_us(1_000, 101),
        Err(MmcssSpecError::InvalidResponsivenessPercent(101))
    );
}

#[test]
fn registration_elevate_and_revert_lifecycle() {
    let mut sched = match MmcssThreadScheduler::new(8) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    let cfg = match MmcssRegistrationConfig::default_pro_audio(2_667) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };

    let hid = match sched.register_thread(101, cfg.clone(), 1_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    assert_eq!(sched.active_handle_for_thread(101), Some(hid));
    assert_eq!(
        sched.register_thread(101, cfg, 1_100),
        Err(MmcssSpecError::DuplicateThreadRegistration(101))
    );

    assert_eq!(
        sched.elevate_priority(hid, AvrtPriorityLevel::Critical, 1_200),
        Ok(())
    );
    let h = match sched.get_handle(hid) {
        Some(v) => v,
        None => return assert!(false, "应存在句柄"),
    };
    assert_eq!(h.state, HandleLifecycleState::Elevated);
    assert_eq!(h.active_priority, AvrtPriorityLevel::Critical);

    assert_eq!(sched.begin_revert(hid, 2_000), Ok(()));
    assert_eq!(sched.complete_revert(hid, 2_100), Ok(()));
    assert_eq!(sched.active_handle_for_thread(101), None);
    assert_eq!(
        sched.elevate_priority(hid, AvrtPriorityLevel::High, 2_200),
        Err(MmcssSpecError::HandleAlreadyTerminal(hid))
    );
}

#[test]
fn registration_timeout_triggers_degraded_or_faulted() {
    let mut sched = match MmcssThreadScheduler::new(4) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    let mut cfg_fallback = match MmcssRegistrationConfig::default_pro_audio(2_667) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    cfg_fallback.registration_timeout_us = 10_000;
    cfg_fallback.allow_non_mmcss_fallback = true;

    let h_deg = match sched.register_thread_with_latency(201, cfg_fallback, 15_000, 1_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    let d = match sched.get_handle(h_deg) {
        Some(v) => v,
        None => return assert!(false, "应存在降级句柄"),
    };
    assert_eq!(d.state, HandleLifecycleState::Degraded);
    assert_eq!(d.fallback_reason, Some(FallbackReason::RegistrationTimeout));
    assert_eq!(
        d.active_action,
        DegradationAction::FallbackToOrdinaryHighPriority
    );

    let mut cfg_strict = match MmcssRegistrationConfig::default_pro_audio(2_667) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    cfg_strict.registration_timeout_us = 10_000;
    cfg_strict.allow_non_mmcss_fallback = false;
    let h_fault = match sched.register_thread_with_latency(202, cfg_strict, 20_000, 1_100) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    let f = match sched.get_handle(h_fault) {
        Some(v) => v,
        None => return assert!(false, "应存在故障句柄"),
    };
    assert_eq!(f.state, HandleLifecycleState::Faulted);
    assert!(sched.faulted_threads().contains(&202));
}

#[test]
fn overrun_burst_degrades_and_cooldown_recovery_works() {
    let mut sched = match MmcssThreadScheduler::new(4) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    let mut cfg = match MmcssRegistrationConfig::default_pro_audio(2_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    cfg.overrun_burst_limit = 2;
    cfg.cooldown_window_us = 50_000;
    cfg.max_retry_attempts = 1;

    let hid = match sched.register_thread(301, cfg, 1_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    assert_eq!(
        sched.elevate_priority(hid, AvrtPriorityLevel::Critical, 1_100),
        Ok(())
    );

    let e_ok = match sched.record_callback(hid, 500, 2_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    assert_eq!(e_ok.verdict, CallbackBudgetVerdict::WithinBudget);

    let e1 = match sched.record_callback(hid, 1_900, 3_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    assert_eq!(e1.verdict, CallbackBudgetVerdict::Overrun);

    let e2 = match sched.record_callback(hid, 2_200, 4_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    assert_eq!(e2.verdict, CallbackBudgetVerdict::Degraded);
    assert_eq!(e2.new_state, HandleLifecycleState::Degraded);
    assert_eq!(e2.new_priority, AvrtPriorityLevel::High);

    assert!(matches!(
        sched.attempt_recovery(hid, 10_000),
        Err(MmcssSpecError::CooldownNotElapsed { .. })
    ));
    assert_eq!(sched.attempt_recovery(hid, 60_000), Ok(true));

    assert_eq!(
        sched.degrade_handle(hid, FallbackReason::ManualSafetyDemotion, 70_000),
        Ok(DegradationAction::LowerAvrtPriority)
    );
    assert_eq!(
        sched.attempt_recovery(hid, 200_000),
        Err(MmcssSpecError::RetryLimitExceeded {
            handle_id: hid,
            max_attempts: 1
        })
    );
}

#[test]
fn watchdog_and_audit_report_accuracy() {
    let mut sched = match MmcssThreadScheduler::new(4) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    let cfg = match MmcssRegistrationConfig::default_pro_audio(2_667) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };

    let h1 = match sched.register_thread(401, cfg.clone(), 1_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    let h2 = match sched.register_thread(402, cfg, 1_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "意外错误：{e}"),
    };
    assert_eq!(
        sched.elevate_priority(h1, AvrtPriorityLevel::Critical, 1_200),
        Ok(())
    );
    assert_eq!(
        sched.check_watchdog(h1, 5_000, 4_000),
        Ok(DegradationAction::None)
    );
    assert_eq!(
        sched.check_watchdog(h2, 5_000, 10_000),
        Ok(DegradationAction::LowerAvrtPriority)
    );

    let report = sched.audit_report();
    assert_eq!(report.active_handle_count, 2);
    assert_eq!(report.elevated_count, 1);
    assert_eq!(report.degraded_count, 1);
    assert!(report.degraded_thread_ids.contains(&402));
    assert_eq!(report.per_class_active.get("Pro Audio"), Some(&2));
    assert!(!sched.transitions().is_empty());

    assert_eq!(sched.revert_all_active(20_000), Ok(2));
    let after = sched.audit_report();
    assert_eq!(after.active_handle_count, 0);
    assert_eq!(after.reverted_count, 2);
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        MmcssSpecError::InvalidThreadId,
        MmcssSpecError::DuplicateThreadRegistration(7),
        MmcssSpecError::CapacityExceeded(4),
        MmcssSpecError::HandleNotFound(9),
        MmcssSpecError::InvalidTimeoutBudget(0),
        MmcssSpecError::InvalidDeadlineBudget(0),
        MmcssSpecError::InvalidSilenceThreshold(0),
        MmcssSpecError::FallbackDisabled(3),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
