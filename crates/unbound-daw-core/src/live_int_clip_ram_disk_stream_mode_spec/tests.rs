use super::*;

fn default_policy() -> StreamPolicySpec {
    StreamPolicySpec {
        ram_budget_bytes: 64 * 1024 * 1024,
        ram_preload_threshold_bytes: 8 * 1024 * 1024,
        hysteresis_margin_bytes: 1 * 1024 * 1024,
        disk_ring_buffer_frames: 10_000,
        warning_watermark_bps: 4_000,
        critical_watermark_bps: 1_500,
        recovery_watermark_bps: 7_500,
        max_consecutive_underruns: 3,
        recovery_stable_cycles: 2,
        min_preload_frames_before_stream: 2_000,
        allow_live_switch_when_playing: true,
        default_switch_timing: SwitchTiming::QuantizedBarBoundary,
    }
}

fn sample_clip(id: &str, mode: ClipStreamMode, size_bytes: u64) -> ClipProfile {
    ClipProfile {
        clip_id: id.to_string(),
        size_bytes,
        total_frames: 48_000,
        sample_rate_hz: 48_000,
        channels: 2,
        active_mode: mode,
        is_playing: false,
        preload_ready_frames: 4_000,
        ring_buffered_frames: 8_000,
        consecutive_underruns: 0,
        stable_cycles: 0,
        ram_fallback_active: false,
        muted_by_protection: false,
    }
}

#[test]
fn validate_policy_accepts_valid_spec() {
    let policy = default_policy();
    assert_eq!(validate_policy(&policy), Ok(()));
}

#[test]
fn validate_policy_rejects_invalid_watermarks_in_chinese() {
    let mut policy = default_policy();
    policy.warning_watermark_bps = 1_000;
    let err = validate_policy(&policy);
    assert!(matches!(err, Err(SpecError::InvalidWatermarks { .. })));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("缓冲水位配置无效"));
    }
}

#[test]
fn recommend_mode_applies_hysteresis_and_budget() {
    let policy = default_policy();
    let in_band_ram = recommend_mode(
        8 * 1024 * 1024 + 512 * 1024,
        ClipStreamMode::RamPreload,
        10 * 1024 * 1024,
        &policy,
    );
    assert_eq!(in_band_ram, Ok(ClipStreamMode::RamPreload));

    let above_upper = recommend_mode(
        9 * 1024 * 1024 + 1,
        ClipStreamMode::RamPreload,
        10 * 1024 * 1024,
        &policy,
    );
    assert_eq!(above_upper, Ok(ClipStreamMode::DiskStream));

    let in_band_disk = recommend_mode(
        7 * 1024 * 1024 + 512 * 1024,
        ClipStreamMode::DiskStream,
        10 * 1024 * 1024,
        &policy,
    );
    assert_eq!(in_band_disk, Ok(ClipStreamMode::DiskStream));

    let below_lower = recommend_mode(
        7 * 1024 * 1024,
        ClipStreamMode::DiskStream,
        10 * 1024 * 1024,
        &policy,
    );
    assert_eq!(below_lower, Ok(ClipStreamMode::RamPreload));

    let over_budget = recommend_mode(
        4 * 1024 * 1024,
        ClipStreamMode::DiskStream,
        62 * 1024 * 1024,
        &policy,
    );
    assert_eq!(over_budget, Ok(ClipStreamMode::DiskStream));
}

#[test]
fn switch_to_disk_stream_requires_preload_frames() {
    let policy = default_policy();
    let mut clip = sample_clip("clip_a", ClipStreamMode::RamPreload, 12 * 1024 * 1024);
    clip.preload_ready_frames = 500;
    let req = SwitchRequest {
        clip_id: "clip_a".to_string(),
        target_mode: ClipStreamMode::DiskStream,
        timing: SwitchTiming::Immediate,
        projected_ram_used_bytes: 0,
        quantize_bar_ready: true,
        force_on_underrun: false,
    };
    let err = validate_and_plan_switch(&clip, &req, &policy);
    assert!(matches!(
        err,
        Err(SpecError::StreamPreloadInsufficient { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("预读不足"));
    }
}

#[test]
fn switch_to_disk_stream_succeeds_and_returns_negative_delta() {
    let policy = default_policy();
    let clip = sample_clip("clip_b", ClipStreamMode::RamPreload, 10 * 1024 * 1024);
    let req = SwitchRequest {
        clip_id: "clip_b".to_string(),
        target_mode: ClipStreamMode::DiskStream,
        timing: SwitchTiming::QuantizedBarBoundary,
        projected_ram_used_bytes: 0,
        quantize_bar_ready: true,
        force_on_underrun: false,
    };
    let decision = validate_and_plan_switch(&clip, &req, &policy);
    assert_eq!(
        decision,
        Ok(SwitchDecision {
            clip_id: "clip_b".to_string(),
            previous_mode: ClipStreamMode::RamPreload,
            target_mode: ClipStreamMode::DiskStream,
            applied_timing: SwitchTiming::QuantizedBarBoundary,
            effective_immediately: true,
            ram_delta_bytes: -(10 * 1024 * 1024),
            reason_code: "switch_to_disk_stream",
        })
    );
}

#[test]
fn switch_blocks_live_playing_when_policy_disallows() {
    let mut policy = default_policy();
    policy.allow_live_switch_when_playing = false;
    let mut clip = sample_clip("clip_c", ClipStreamMode::DiskStream, 4 * 1024 * 1024);
    clip.is_playing = true;
    let req = SwitchRequest {
        clip_id: "clip_c".to_string(),
        target_mode: ClipStreamMode::RamPreload,
        timing: SwitchTiming::Immediate,
        projected_ram_used_bytes: 8 * 1024 * 1024,
        quantize_bar_ready: true,
        force_on_underrun: false,
    };
    let err = validate_and_plan_switch(&clip, &req, &policy);
    assert!(matches!(err, Err(SpecError::LiveSwitchDisallowed(_))));

    let mut forced_req = req;
    forced_req.force_on_underrun = true;
    let ok = validate_and_plan_switch(&clip, &forced_req, &policy);
    assert!(ok.is_ok());
}

#[test]
fn switch_rejects_ram_budget_exceeded_and_quantize_not_ready() {
    let policy = default_policy();
    let mut clip = sample_clip("clip_d", ClipStreamMode::DiskStream, 16 * 1024 * 1024);
    clip.is_playing = true;

    let over_budget_req = SwitchRequest {
        clip_id: "clip_d".to_string(),
        target_mode: ClipStreamMode::RamPreload,
        timing: SwitchTiming::Immediate,
        projected_ram_used_bytes: 70 * 1024 * 1024,
        quantize_bar_ready: true,
        force_on_underrun: false,
    };
    assert!(matches!(
        validate_and_plan_switch(&clip, &over_budget_req, &policy),
        Err(SpecError::RamBudgetExceeded { .. })
    ));

    let unready_bar_req = SwitchRequest {
        clip_id: "clip_d".to_string(),
        target_mode: ClipStreamMode::RamPreload,
        timing: SwitchTiming::QuantizedBarBoundary,
        projected_ram_used_bytes: 20 * 1024 * 1024,
        quantize_bar_ready: false,
        force_on_underrun: false,
    };
    assert!(matches!(
        validate_and_plan_switch(&clip, &unready_bar_req, &policy),
        Err(SpecError::QuantizedBoundaryNotReady(_))
    ));
}

#[test]
fn underrun_protection_escalates_and_recovers() {
    let policy = default_policy();
    let mut clip = sample_clip("clip_stream", ClipStreamMode::DiskStream, 12 * 1024 * 1024);

    clip.ring_buffered_frames = 3_000;
    let eval_warn = evaluate_underrun_protection(&mut clip, &policy);
    assert_eq!(
        eval_warn.as_ref().map(|e| (e.severity, e.action)),
        Ok((UnderrunSeverity::Warning, ProtectionAction::BoostReadAhead))
    );

    clip.ring_buffered_frames = 1_000;
    let _ = evaluate_underrun_protection(&mut clip, &policy);
    let _ = evaluate_underrun_protection(&mut clip, &policy);
    let eval_crit = evaluate_underrun_protection(&mut clip, &policy);
    assert_eq!(
        eval_crit
            .as_ref()
            .map(|e| (e.severity, e.action, e.escalated)),
        Ok((
            UnderrunSeverity::Critical,
            ProtectionAction::PromoteToRamFallback,
            true
        ))
    );
    assert!(clip.ram_fallback_active);

    clip.ring_buffered_frames = 0;
    let eval_starved = evaluate_underrun_protection(&mut clip, &policy);
    assert_eq!(
        eval_starved.as_ref().map(|e| (e.severity, e.action)),
        Ok((UnderrunSeverity::Starved, ProtectionAction::FadeOutAndMute))
    );
    assert!(clip.muted_by_protection);

    clip.ring_buffered_frames = 8_000;
    let eval_rec1 = evaluate_underrun_protection(&mut clip, &policy);
    assert_eq!(eval_rec1.as_ref().map(|e| e.recovered), Ok(false));
    let eval_rec2 = evaluate_underrun_protection(&mut clip, &policy);
    assert_eq!(eval_rec2.as_ref().map(|e| e.recovered), Ok(true));
    assert!(!clip.ram_fallback_active);
    assert!(!clip.muted_by_protection);
    assert_eq!(clip.consecutive_underruns, 0);
}

#[test]
fn audit_clip_set_aggregates_and_detects_duplicates() {
    let policy = default_policy();
    let ram_clip = sample_clip("clip_1", ClipStreamMode::RamPreload, 4 * 1024 * 1024);
    let mut warn_clip = sample_clip("clip_2", ClipStreamMode::DiskStream, 12 * 1024 * 1024);
    warn_clip.ring_buffered_frames = 3_000;
    let mut crit_clip = sample_clip("clip_3", ClipStreamMode::DiskStream, 16 * 1024 * 1024);
    crit_clip.ring_buffered_frames = 1_000;
    crit_clip.ram_fallback_active = true;

    let report = audit_clip_set(&[ram_clip.clone(), warn_clip, crit_clip], &policy);
    let Ok(report) = report else {
        assert!(report.is_ok());
        return;
    };
    assert_eq!(report.total_clips, 3);
    assert_eq!(report.total_ram_used_bytes, 20 * 1024 * 1024);
    assert_eq!(report.remaining_ram_bytes, 44 * 1024 * 1024);
    assert!(!report.ram_budget_exceeded);
    assert_eq!(
        report.mode_counts.get(&ClipStreamMode::RamPreload),
        Some(&1)
    );
    assert_eq!(
        report.mode_counts.get(&ClipStreamMode::DiskStream),
        Some(&2)
    );
    assert!(report.warning_clip_ids.contains("clip_2"));
    assert!(report.critical_clip_ids.contains("clip_3"));
    assert!(report.fallback_clip_ids.contains("clip_3"));

    let dup = audit_clip_set(&[ram_clip.clone(), ram_clip], &policy);
    assert!(matches!(dup, Err(SpecError::DuplicateClipId(_))));
}
