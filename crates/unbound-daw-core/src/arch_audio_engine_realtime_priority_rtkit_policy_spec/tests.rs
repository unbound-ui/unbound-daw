use super::{
    RealtimePlatform, RealtimeThreadRole, RtGrantMode, RtKitCapabilities, RtPolicyError,
    RtPolicyEvaluator, RtPriorityPolicy, RtThreadRequest, clamp_priority_for_rtkit,
    compute_budget_rttime_usec, default_role_priority, is_valid_nice_level,
};

fn sample_request(role: RealtimeThreadRole, requested_priority: u8) -> RtThreadRequest {
    RtThreadRequest {
        thread_name: "daw-audio-worker".to_string(),
        role,
        requested_priority,
        requested_rttime_usec: 150_000,
        require_realtime: false,
        period_ns: 2_666_666,
    }
}

#[test]
fn default_linux_rtkit_grants_clamped_priority_and_mlock() {
    let policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::LinuxRtKit);
    let caps = RtKitCapabilities::standard_linux();
    let mut evaluator = match RtPolicyEvaluator::new(policy, caps) {
        Ok(val) => val,
        Err(err) => return assert!(false, "初始化评估器失败: {}", err),
    };

    let req = sample_request(RealtimeThreadRole::AudioCallback, 92);
    let decision = match evaluator.evaluate_request(&req) {
        Ok(val) => val,
        Err(err) => return assert!(false, "评估请求失败: {}", err),
    };

    assert_eq!(decision.mode, RtGrantMode::RtKitRealtime);
    assert_eq!(decision.effective_priority, 85);
    assert_eq!(decision.effective_nice, 0);
    assert_eq!(decision.effective_rttime_usec, 150_000);
    assert!(decision.memory_locked);
    assert_eq!(evaluator.audit_log().len(), 1);
    assert!(
        evaluator
            .active_roles()
            .contains(&RealtimeThreadRole::AudioCallback)
    );
}

#[test]
fn rtkit_unavailable_falls_back_to_high_nice() {
    let mut policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::LinuxRtKit);
    policy.require_memory_lock = false;
    let caps = RtKitCapabilities::unavailable();
    let mut evaluator = match RtPolicyEvaluator::new(policy, caps) {
        Ok(val) => val,
        Err(err) => return assert!(false, "初始化评估器失败: {}", err),
    };

    let req = sample_request(RealtimeThreadRole::DiskStreaming, 40);
    let decision = match evaluator.evaluate_request(&req) {
        Ok(val) => val,
        Err(err) => return assert!(false, "降级评估失败: {}", err),
    };

    assert_eq!(decision.mode, RtGrantMode::HighPriorityNice);
    assert_eq!(decision.effective_priority, 0);
    assert_eq!(decision.effective_nice, -10);
    assert!(!decision.memory_locked);
}

#[test]
fn rtkit_unavailable_rejects_when_realtime_required() {
    let mut policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::LinuxRtKit);
    policy.require_memory_lock = false;
    let caps = RtKitCapabilities::unavailable();
    let mut evaluator = match RtPolicyEvaluator::new(policy, caps) {
        Ok(val) => val,
        Err(err) => return assert!(false, "初始化评估器失败: {}", err),
    };

    let mut req = sample_request(RealtimeThreadRole::AudioCallback, 85);
    req.require_realtime = true;
    let err = evaluator.evaluate_request(&req);
    assert_eq!(
        err,
        Err(RtPolicyError::RealtimeRequiredButUnavailable {
            thread_name: "daw-audio-worker".to_string(),
        })
    );
}

#[test]
fn mlock_required_without_capability_returns_error() {
    let policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::LinuxRtKit);
    let mut caps = RtKitCapabilities::standard_linux();
    caps.can_mlock = false;
    let mut evaluator = match RtPolicyEvaluator::new(policy, caps) {
        Ok(val) => val,
        Err(err) => return assert!(false, "初始化评估器失败: {}", err),
    };

    let req = sample_request(RealtimeThreadRole::DspWorker, 70);
    let err = evaluator.evaluate_request(&req);
    assert_eq!(
        err,
        Err(RtPolicyError::MemoryLockRequiredButUnavailable {
            thread_name: "daw-audio-worker".to_string(),
        })
    );
}

#[test]
fn priority_order_inversion_is_rejected() {
    let mut policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::LinuxRtKit);
    policy
        .role_priorities
        .insert(RealtimeThreadRole::DspWorker, 90);
    let err = policy.validate();
    assert_eq!(
        err,
        Err(RtPolicyError::PriorityOrderViolation {
            higher_role: RealtimeThreadRole::AudioCallback,
            higher_priority: 85,
            lower_role: RealtimeThreadRole::DspWorker,
            lower_priority: 90,
        })
    );
}

#[test]
fn empty_policy_id_and_invalid_nice_are_rejected() {
    let mut policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::MacOsTimeConstraint);
    policy.policy_id = "   ".to_string();
    assert_eq!(policy.validate(), Err(RtPolicyError::EmptyPolicyId));

    policy.policy_id = "macos-rt".to_string();
    policy.fallback_nice_level = -25;
    assert_eq!(
        policy.validate(),
        Err(RtPolicyError::InvalidNiceLevel { level: -25 })
    );
}

#[test]
fn denied_role_cannot_acquire_realtime_grant() {
    let mut policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::WindowsMmcss);
    policy.deny_roles.insert(RealtimeThreadRole::DiskStreaming);
    let caps = RtKitCapabilities::standard_linux();
    let mut evaluator = match RtPolicyEvaluator::new(policy, caps) {
        Ok(val) => val,
        Err(err) => return assert!(false, "初始化评估器失败: {}", err),
    };

    let req = sample_request(RealtimeThreadRole::DiskStreaming, 40);
    assert_eq!(
        evaluator.evaluate_request(&req),
        Err(RtPolicyError::RoleDenied {
            role: RealtimeThreadRole::DiskStreaming,
        })
    );
}

#[test]
fn native_platform_grants_native_realtime_mode() {
    let policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::MacOsTimeConstraint);
    let caps = RtKitCapabilities::standard_linux();
    let mut evaluator = match RtPolicyEvaluator::new(policy, caps) {
        Ok(val) => val,
        Err(err) => return assert!(false, "初始化评估器失败: {}", err),
    };

    let req = sample_request(RealtimeThreadRole::MidiInput, 72);
    let decision = match evaluator.evaluate_request(&req) {
        Ok(val) => val,
        Err(err) => return assert!(false, "原生实时授权失败: {}", err),
    };

    assert_eq!(decision.mode, RtGrantMode::NativeRealtime);
    assert_eq!(decision.effective_priority, 70);
}

#[test]
fn unsupported_platform_falls_back_to_best_effort_when_nice_disabled() {
    let mut policy = RtPriorityPolicy::default_for_platform(RealtimePlatform::Unsupported);
    policy.fallback_to_high_nice = false;
    let caps = RtKitCapabilities::unavailable();
    let mut evaluator = match RtPolicyEvaluator::new(policy, caps) {
        Ok(val) => val,
        Err(err) => return assert!(false, "初始化评估器失败: {}", err),
    };

    let req = sample_request(RealtimeThreadRole::MeteringUiBridge, 20);
    let decision = match evaluator.evaluate_request(&req) {
        Ok(val) => val,
        Err(err) => return assert!(false, "标准回退评估失败: {}", err),
    };

    assert_eq!(decision.mode, RtGrantMode::StandardBestEffort);
    assert_eq!(decision.effective_nice, 0);
}

#[test]
fn helper_functions_and_chinese_display_work() {
    assert_eq!(clamp_priority_for_rtkit(95, 88), 88);
    assert_eq!(clamp_priority_for_rtkit(0, 88), 1);
    assert_eq!(clamp_priority_for_rtkit(50, 0), 0);
    assert!(is_valid_nice_level(-20));
    assert!(is_valid_nice_level(19));
    assert!(!is_valid_nice_level(-21));
    assert!(!is_valid_nice_level(20));
    assert!(
        default_role_priority(RealtimeThreadRole::AudioCallback)
            > default_role_priority(RealtimeThreadRole::MeteringUiBridge)
    );
    assert_eq!(compute_budget_rttime_usec(5_000_000, 80), 4_000);
    assert_eq!(compute_budget_rttime_usec(0, 80), 0);

    let msg = RtPolicyError::EmptyPolicyId.to_string();
    assert_eq!(msg, "策略标识不能为空");
    assert_eq!(RealtimeThreadRole::AudioCallback.rank(), 5);
}
