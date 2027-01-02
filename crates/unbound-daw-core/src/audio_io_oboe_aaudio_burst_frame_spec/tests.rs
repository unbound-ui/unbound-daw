use super::{
    BufferTuningAction, ModeSwitchRequest, OboeAudioApi, OboeBurstSpecError, PerformanceMode,
    SharingMode, StreamDirection, StreamProfile, SwitchDecision, align_buffer_to_burst,
    audit_stream_batch, compute_latency_ms, default_oboe_burst_policy, evaluate_burst_alignment,
    plan_sharing_mode_switch, validate_policy, validate_stream_profile,
};

fn make_aaudio_profile(id: &str) -> StreamProfile {
    StreamProfile {
        stream_id: id.to_string(),
        api: OboeAudioApi::AAudio,
        android_api_level: 33,
        direction: StreamDirection::Output,
        sharing_mode: SharingMode::Shared,
        performance_mode: PerformanceMode::LowLatency,
        sample_rate_hz: 48_000,
        channel_count: 2,
        frames_per_burst: 192,
        buffer_size_frames: 384,
        buffer_capacity_frames: 3_840,
        xrun_count: 0,
        mmap_supported: true,
        exclusive_supported: true,
    }
}

#[test]
fn valid_default_policy_and_profile_pass() {
    let policy = default_oboe_burst_policy();
    assert!(validate_policy(&policy).is_ok());
    let profile = make_aaudio_profile("out-main");
    assert!(validate_stream_profile(&profile, &policy).is_ok());
}

#[test]
fn reject_exclusive_mode_on_opensl_es() {
    let policy = default_oboe_burst_policy();
    let mut profile = make_aaudio_profile("out-legacy");
    profile.api = OboeAudioApi::OpenSlEs;
    profile.sharing_mode = SharingMode::Exclusive;
    let err = validate_stream_profile(&profile, &policy).err();
    assert_eq!(
        err,
        Some(OboeBurstSpecError::ExclusiveRequiresAAudio {
            api: OboeAudioApi::OpenSlEs,
        })
    );
    if let Some(e) = err {
        assert!(e.message_zh().contains("独占模式"));
    }
}

#[test]
fn reject_aaudio_below_min_api_level() {
    let policy = default_oboe_burst_policy();
    let mut profile = make_aaudio_profile("out-old-api");
    profile.android_api_level = 25;
    let err = validate_stream_profile(&profile, &policy).err();
    assert_eq!(
        err,
        Some(OboeBurstSpecError::AAudioRequiresNewerApi {
            api_level: 25,
            min_api_level: 26,
        })
    );
}

#[test]
fn align_buffer_rounds_up_and_caps_to_capacity() {
    assert_eq!(align_buffer_to_burst(200, 192, 1_920), Ok(384));
    assert_eq!(align_buffer_to_burst(384, 192, 1_920), Ok(384));
    assert_eq!(align_buffer_to_burst(900, 192, 700), Ok(576));
}

#[test]
fn evaluate_alignment_handles_unaligned_and_xrun_bump() {
    let policy = default_oboe_burst_policy();
    let mut profile = make_aaudio_profile("out-xrun");
    profile.buffer_size_frames = 250;
    profile.xrun_count = 3;
    let report = evaluate_burst_alignment(&profile, &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.is_burst_aligned);
        assert_eq!(r.recommended_buffer_frames, 576);
        assert_eq!(r.burst_count, 3);
        assert_eq!(r.action, BufferTuningAction::IncreaseToMinimum);
        assert!(r.estimated_latency_ms > 11.9 && r.estimated_latency_ms < 12.1);
    }
}

#[test]
fn evaluate_alignment_reduces_excessive_low_latency_buffer() {
    let policy = default_oboe_burst_policy();
    let mut profile = make_aaudio_profile("out-large");
    profile.buffer_size_frames = 1_920;
    let report = evaluate_burst_alignment(&profile, &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.recommended_buffer_frames, 1_536);
        assert_eq!(r.action, BufferTuningAction::ReduceForLowLatency);
        assert!(r.notes_zh.iter().any(|n| n.contains("低延迟")));
    }
}

#[test]
fn switch_to_exclusive_allows_immediate_when_supported() {
    let policy = default_oboe_burst_policy();
    let req = ModeSwitchRequest {
        current: make_aaudio_profile("out-ex"),
        target_sharing_mode: SharingMode::Exclusive,
        target_performance_mode: PerformanceMode::LowLatency,
        target_buffer_bursts: 2,
        elapsed_since_last_switch_ms: 500,
        allow_shared_fallback: true,
    };
    let plan = plan_sharing_mode_switch(&req, &policy);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.decision, SwitchDecision::AllowImmediate);
        assert_eq!(p.effective_sharing_mode, SharingMode::Exclusive);
        assert_eq!(p.target_buffer_frames, 384);
    }
}

#[test]
fn switch_to_exclusive_falls_back_or_rejects_when_mmap_missing() {
    let policy = default_oboe_burst_policy();
    let mut current = make_aaudio_profile("out-nommap");
    current.mmap_supported = false;

    let fallback_req = ModeSwitchRequest {
        current: current.clone(),
        target_sharing_mode: SharingMode::Exclusive,
        target_performance_mode: PerformanceMode::LowLatency,
        target_buffer_bursts: 2,
        elapsed_since_last_switch_ms: 300,
        allow_shared_fallback: true,
    };
    let fallback_plan = plan_sharing_mode_switch(&fallback_req, &policy);
    assert!(fallback_plan.is_ok());
    if let Ok(p) = fallback_plan {
        assert_eq!(p.decision, SwitchDecision::AllowWithFallbackToShared);
        assert_eq!(p.effective_sharing_mode, SharingMode::Shared);
    }

    let strict_req = ModeSwitchRequest {
        current,
        target_sharing_mode: SharingMode::Exclusive,
        target_performance_mode: PerformanceMode::LowLatency,
        target_buffer_bursts: 2,
        elapsed_since_last_switch_ms: 300,
        allow_shared_fallback: false,
    };
    let strict_plan = plan_sharing_mode_switch(&strict_req, &policy);
    assert!(strict_plan.is_ok());
    if let Ok(p) = strict_plan {
        assert_eq!(p.decision, SwitchDecision::RejectUnsupportedApi);
    }
}

#[test]
fn switch_rejects_when_cooldown_active_or_capacity_exceeded() {
    let policy = default_oboe_burst_policy();
    let mut current = make_aaudio_profile("out-cool");
    current.buffer_capacity_frames = 576;

    let cooldown_req = ModeSwitchRequest {
        current: current.clone(),
        target_sharing_mode: SharingMode::Exclusive,
        target_performance_mode: PerformanceMode::LowLatency,
        target_buffer_bursts: 2,
        elapsed_since_last_switch_ms: 100,
        allow_shared_fallback: true,
    };
    let cooldown_plan = plan_sharing_mode_switch(&cooldown_req, &policy);
    assert!(cooldown_plan.is_ok());
    if let Ok(p) = cooldown_plan {
        assert_eq!(p.decision, SwitchDecision::RejectCooldownActive);
    }

    let cap_req = ModeSwitchRequest {
        current,
        target_sharing_mode: SharingMode::Shared,
        target_performance_mode: PerformanceMode::LowLatency,
        target_buffer_bursts: 4,
        elapsed_since_last_switch_ms: 500,
        allow_shared_fallback: true,
    };
    let cap_plan = plan_sharing_mode_switch(&cap_req, &policy);
    assert!(cap_plan.is_ok());
    if let Ok(p) = cap_plan {
        assert_eq!(p.decision, SwitchDecision::RejectInvalidBuffer);
    }
}

#[test]
fn batch_audit_summarizes_and_detects_duplicates() {
    let policy = default_oboe_burst_policy();
    let p1 = make_aaudio_profile("s1");
    let mut p2 = make_aaudio_profile("s2");
    p2.api = OboeAudioApi::OpenSlEs;
    p2.sample_rate_hz = 44_100;
    p2.buffer_size_frames = 250;
    let mut p3 = make_aaudio_profile("s3");
    p3.buffer_size_frames = 0;

    let summary = audit_stream_batch(&[p1.clone(), p2, p3], &policy);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.total_streams, 3);
        assert_eq!(s.valid_streams, 2);
        assert_eq!(s.invalid_streams, 1);
        assert_eq!(s.aligned_streams, 1);
        assert_eq!(s.exclusive_ready_streams, 1);
        assert_eq!(s.unique_sample_rates.len(), 2);
        assert!(s.invalid_reasons.contains_key("s3"));
    }

    let dup_err = audit_stream_batch(&[p1.clone(), p1], &policy).err();
    assert_eq!(
        dup_err,
        Some(OboeBurstSpecError::DuplicateStreamId {
            stream_id: "s1".to_string(),
        })
    );
    assert!(compute_latency_ms(480, 48_000).is_ok());
}
