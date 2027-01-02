use super::*;

fn sample_discrete_range(rates: &[u32]) -> NominalRateRange {
    let mut set = BTreeSet::new();
    for rate in rates {
        set.insert(*rate);
    }
    match NominalRateRange::new_discrete(set) {
        Ok(range) => range,
        Err(err) => core::hint::black_box(unreachable_fallback_range(err)),
    }
}

fn unreachable_fallback_range(_err: CoreAudioSpecError) -> NominalRateRange {
    let mut set = BTreeSet::new();
    set.insert(48_000);
    NominalRateRange {
        min_hz: 48_000,
        max_hz: 48_000,
        discrete_rates_hz: set,
    }
}

fn base_config() -> CoreAudioNegotiationConfig {
    CoreAudioNegotiationConfig {
        self_pid: 4242,
        device_id: 101,
        requested_rate_hz: 96_000,
        current_rate_hz: 48_000,
        supported_ranges: vec![sample_discrete_range(&[44_100, 48_000, 88_200, 96_000])],
        hog_policy: HogModeRequestPolicy::PreferExclusiveFallbackShared,
        rate_policy: RateNegotiationPolicy::PreferExactFallbackNearest,
        max_rate_retries: 2,
        hog_permission_granted: true,
        rate_change_permission_granted: true,
        initial_hog_owner_pid: -1,
    }
}

#[test]
fn test_exclusive_hog_and_exact_rate_success() {
    let config = base_config();
    let mut machine = match CoreAudioHogModeStateMachine::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let report = match machine.run_default_negotiation() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协商失败：{err}");
            return;
        }
    };

    assert!(report.hog_mode_active);
    assert_eq!(report.effective_rate_hz, Some(96_000));
    assert!(report.fallback_reasons.is_empty());
    assert!(matches!(
        report.final_state,
        CoreAudioState::Ready {
            effective_rate_hz: 96_000,
            hog_mode: true,
            fallback_reason: None
        }
    ));
    assert!(machine.should_release_on_drop());

    let released = match machine.release() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "释放失败：{err}");
            return;
        }
    };
    assert!(!released.hog_mode_active);
    assert_eq!(released.final_state, CoreAudioState::Released);
}

#[test]
fn test_hog_permission_denied_falls_back_to_shared() {
    let mut config = base_config();
    config.hog_permission_granted = false;
    let mut machine = match CoreAudioHogModeStateMachine::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let report = match machine.run_default_negotiation() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协商失败：{err}");
            return;
        }
    };

    assert!(!report.hog_mode_active);
    assert_eq!(report.effective_rate_hz, Some(96_000));
    assert_eq!(
        report.fallback_reasons,
        vec![CoreAudioFallbackReason::PermissionDenied]
    );
}

#[test]
fn test_strict_hog_policy_fails_when_owned_by_other_process() {
    let mut config = base_config();
    config.hog_policy = HogModeRequestPolicy::StrictExclusive;
    config.initial_hog_owner_pid = 8888;
    let mut machine = match CoreAudioHogModeStateMachine::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let result = machine.run_default_negotiation();
    assert_eq!(
        result,
        Err(CoreAudioSpecError::HogModeDenied {
            reason: CoreAudioFallbackReason::HogOwnedByAnotherProcess { owner_pid: 8888 }
        })
    );
    assert!(!machine.hog_mode_active());
}

#[test]
fn test_unsupported_rate_falls_back_to_nearest_discrete() {
    let mut config = base_config();
    config.requested_rate_hz = 192_000;
    let mut machine = match CoreAudioHogModeStateMachine::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let report = match machine.run_default_negotiation() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协商失败：{err}");
            return;
        }
    };

    assert_eq!(report.effective_rate_hz, Some(96_000));
    assert!(
        report
            .fallback_reasons
            .contains(&CoreAudioFallbackReason::RequestedRateUnsupported {
                requested_hz: 192_000
            })
    );
}

#[test]
fn test_rate_change_permission_denied_keeps_current_rate() {
    let mut config = base_config();
    config.rate_change_permission_granted = false;
    let mut machine = match CoreAudioHogModeStateMachine::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let report = match machine.run_default_negotiation() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协商失败：{err}");
            return;
        }
    };

    assert!(report.hog_mode_active);
    assert_eq!(report.effective_rate_hz, Some(48_000));
    assert_eq!(
        report.fallback_reasons,
        vec![CoreAudioFallbackReason::PermissionDenied]
    );
}

#[test]
fn test_exact_rate_policy_rejects_unsupported_rate() {
    let mut config = base_config();
    config.rate_policy = RateNegotiationPolicy::ExactOrFail;
    config.requested_rate_hz = 176_400;
    let mut machine = match CoreAudioHogModeStateMachine::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let result = machine.run_default_negotiation();
    assert_eq!(
        result,
        Err(CoreAudioSpecError::RateNegotiationFailed {
            requested_hz: 176_400,
            reason: CoreAudioFallbackReason::RequestedRateUnsupported {
                requested_hz: 176_400
            }
        })
    );
}

#[test]
fn test_continuous_range_and_nearest_clamping() {
    let range = match NominalRateRange::new_continuous(44_100, 192_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "连续范围创建失败：{err}");
            return;
        }
    };
    assert!(range.supports(96_000));
    assert!(!range.supports(22_050));
    assert_eq!(range.nearest_supported(22_050), Some(44_100));
    assert_eq!(range.nearest_supported(384_000), Some(192_000));
    assert!(NominalRateRange::new_continuous(96_000, 48_000).is_err());
}

#[test]
fn test_shared_only_policy_and_rate_timeout_retries() {
    let mut config = base_config();
    config.hog_policy = HogModeRequestPolicy::SharedOnly;
    config.max_rate_retries = 2;
    let mut machine = match CoreAudioHogModeStateMachine::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert!(machine.apply(CoreAudioTransitionEvent::BeginProbe).is_ok());
    assert!(
        machine
            .apply(CoreAudioTransitionEvent::ProbeSucceeded {
                current_rate_hz: 48_000,
                hog_owner_pid: -1
            })
            .is_ok()
    );
    assert_eq!(
        machine.state(),
        &CoreAudioState::NegotiatingRate {
            target_hz: 96_000,
            attempt: 1
        }
    );
    assert!(
        machine
            .apply(CoreAudioTransitionEvent::RateChangeTimedOut)
            .is_ok()
    );
    assert_eq!(
        machine.state(),
        &CoreAudioState::NegotiatingRate {
            target_hz: 96_000,
            attempt: 2
        }
    );
    assert!(
        machine
            .apply(CoreAudioTransitionEvent::RateChangeTimedOut)
            .is_ok()
    );
    assert_eq!(
        machine.state(),
        &CoreAudioState::Faulted {
            reason: CoreAudioFallbackReason::RateChangeTimeout
        }
    );
}

#[test]
fn test_device_lost_and_reset_cycle() {
    let mut machine = match CoreAudioHogModeStateMachine::new(base_config()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(machine.apply(CoreAudioTransitionEvent::BeginProbe).is_ok());
    assert!(machine.apply(CoreAudioTransitionEvent::DeviceLost).is_ok());
    assert_eq!(
        machine.state(),
        &CoreAudioState::Faulted {
            reason: CoreAudioFallbackReason::DeviceDisconnected
        }
    );
    assert!(machine.apply(CoreAudioTransitionEvent::Reset).is_ok());
    assert_eq!(machine.state(), &CoreAudioState::Idle);
}

#[test]
fn test_registry_ownership_conflicts_and_release() {
    let mut registry = CoreAudioDeviceRegistry::new();
    let config = base_config();
    assert!(registry.register(config).is_ok());
    assert_eq!(registry.device_count(), 1);
    assert_eq!(registry.owner_of(101), -1);

    let report = match registry.negotiate_device(101) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "设备协商失败：{err}");
            return;
        }
    };
    assert!(report.hog_mode_active);
    assert_eq!(registry.owner_of(101), 4242);

    assert_eq!(
        registry.claim_hog_mode(101, 9000),
        Err(CoreAudioSpecError::HogModeDenied {
            reason: CoreAudioFallbackReason::HogOwnedByAnotherProcess { owner_pid: 4242 }
        })
    );
    assert!(registry.release_hog_mode(101, 9000).is_err());
    assert!(registry.release_hog_mode(101, 4242).is_ok());
    assert_eq!(registry.owner_of(101), -1);
    assert!(registry.unregister(101).is_some());
    assert_eq!(registry.device_count(), 0);
}

#[test]
fn test_config_validation_and_os_status_classification() {
    let mut bad = base_config();
    bad.self_pid = 0;
    assert_eq!(
        bad.validate(),
        Err(CoreAudioSpecError::InvalidProcessId { pid: 0 })
    );

    assert_eq!(classify_os_status(0), None);
    assert_eq!(
        classify_os_status(-50),
        Some(CoreAudioFallbackReason::PermissionDenied)
    );
    assert_eq!(
        classify_os_status(-60),
        Some(CoreAudioFallbackReason::RateChangeTimeout)
    );
    assert_eq!(
        classify_os_status(12345),
        Some(CoreAudioFallbackReason::UnknownOsStatus { code: 12345 })
    );

    let device = CoreAudioDeviceId::new(7);
    assert_eq!(device.raw(), 7);
    let pid = CoreAudioProcessId::unowned();
    assert!(pid.is_unowned());
}

#[test]
fn test_chinese_error_display_messages() {
    let err = CoreAudioSpecError::InvalidProcessId { pid: -5 };
    assert!(err.to_string().contains("无效的进程编号"));
    let reason = CoreAudioFallbackReason::HogOwnedByAnotherProcess { owner_pid: 77 };
    assert!(reason.to_string().contains("其他进程持有"));
    let state = CoreAudioState::Ready {
        effective_rate_hz: 48_000,
        hog_mode: true,
        fallback_reason: None,
    };
    assert!(state.to_string().contains("独占模式"));
}
