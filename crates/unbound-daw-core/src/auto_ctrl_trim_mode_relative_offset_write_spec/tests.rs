use super::{
    AbsoluteEnvelope, OverlayMergeMode, TrimAutomationMode, TrimCommitPolicy, TrimOffsetBuffer,
    TrimOverlayPlan, TrimSpecError, ValueRangeSpec, commit_trim_pass, rollback_commit,
};
use std::collections::BTreeMap;

fn assert_close(actual: f64, expected: f64, eps: f64) {
    assert!(
        (actual - expected).abs() <= eps,
        "actual={actual}, expected={expected}, eps={eps}"
    );
}

#[test]
fn mode_properties_and_labels() {
    assert!(!TrimAutomationMode::Read.is_trim_writing());
    assert!(TrimAutomationMode::TrimTouch.is_trim_writing());
    assert!(TrimAutomationMode::TrimLatch.is_trim_writing());
    assert!(TrimAutomationMode::TrimWrite.is_trim_writing());

    assert!(TrimAutomationMode::TrimTouch.returns_to_zero_on_release());
    assert!(!TrimAutomationMode::TrimLatch.returns_to_zero_on_release());
    assert!(!TrimAutomationMode::TrimWrite.returns_to_zero_on_release());

    assert!(!TrimAutomationMode::TrimTouch.requires_latch_hold());
    assert!(TrimAutomationMode::TrimLatch.requires_latch_hold());
    assert!(TrimAutomationMode::TrimWrite.requires_latch_hold());

    assert_eq!(TrimAutomationMode::Read.label_zh(), "只读模式");
    assert_eq!(TrimAutomationMode::TrimTouch.label_zh(), "微调触控模式");
    assert_eq!(TrimAutomationMode::TrimLatch.label_zh(), "微调锁定模式");
    assert_eq!(TrimAutomationMode::TrimWrite.label_zh(), "微调覆写模式");
}

#[test]
fn range_validation_and_clamping() {
    assert!(ValueRangeSpec::new(1.0, 1.0, 1.0, 1e-6).is_err());
    assert!(ValueRangeSpec::new(0.0, 1.0, 1.5, 1e-6).is_err());
    assert!(ValueRangeSpec::new(0.0, 1.0, 0.5, 0.0).is_err());
    assert!(ValueRangeSpec::new(f64::NAN, 1.0, 0.5, 1e-6).is_err());

    let norm = match ValueRangeSpec::normalized() {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    let low = match norm.clamp_and_track(-0.25) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert_close(low.value, 0.0, 1e-9);
    assert!(low.was_clamped && low.clamped_low && !low.clamped_high);
    assert_close(low.overflow_delta, -0.25, 1e-9);

    let high = match norm.clamp_and_track(1.4) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert_close(high.value, 1.0, 1e-9);
    assert!(high.was_clamped && !high.clamped_low && high.clamped_high);
    assert_close(high.overflow_delta, 0.4, 1e-9);

    let db = match ValueRangeSpec::decibel_fader() {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert_close(db.min_value, -96.0, 1e-9);
    assert_close(db.max_value, 12.0, 1e-9);
}

#[test]
fn absolute_envelope_interpolation_and_upsert() {
    let range = match ValueRangeSpec::normalized() {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    let env = AbsoluteEnvelope::new();
    assert!(env.is_empty());
    assert_eq!(env.len(), 0);
    assert_eq!(env.sample_at(0), Err(TrimSpecError::EmptyBaseEnvelope));

    let mut raw = BTreeMap::new();
    raw.insert(0, -0.1);
    raw.insert(100, 0.2);
    raw.insert(200, 0.8);
    let (mut env, clamped) = match AbsoluteEnvelope::from_points(raw, range) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert_eq!(clamped, 1);
    assert_eq!(env.len(), 3);
    assert!(!env.is_empty());

    assert_close(sample_ok(&env, 0), 0.0, 1e-9);
    assert_close(sample_ok(&env, 150), 0.5, 1e-9);
    assert_close(sample_ok(&env, 500), 0.8, 1e-9);

    let up = match env.upsert_point(300, 1.2, range) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert!(up.was_clamped && up.clamped_high);
    assert_close(sample_ok(&env, 300), 1.0, 1e-9);
}

fn sample_ok(env: &AbsoluteEnvelope, tick: u64) -> f64 {
    match env.sample_at(tick) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    }
}

#[test]
fn trim_touch_returns_to_zero_and_commits_with_clamp() {
    let range = match ValueRangeSpec::decibel_fader() {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    let mut env = AbsoluteEnvelope::new();
    assert!(env.upsert_point(0, 0.0, range).is_ok());
    assert!(env.upsert_point(200, 8.0, range).is_ok());
    assert!(env.upsert_point(400, 2.0, range).is_ok());

    assert_eq!(
        TrimOffsetBuffer::begin_pass(TrimAutomationMode::Read, 0),
        Err(TrimSpecError::ModeDoesNotAllowWrite {
            mode: TrimAutomationMode::Read,
        })
    );

    let mut pass = match TrimOffsetBuffer::begin_pass(TrimAutomationMode::TrimTouch, 0) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert!(pass.is_active());
    assert_eq!(pass.mode(), TrimAutomationMode::TrimTouch);
    assert!(pass.touch_offset(100, 6.0).is_ok());
    assert!(pass.is_touching());
    assert_close(pass.current_offset(), 6.0, 1e-9);
    assert!(pass.touch_offset(200, 10.0).is_ok());
    assert!(pass.release_touch(300).is_ok());
    assert!(!pass.is_touching());
    assert!(!pass.is_latched());
    assert_close(pass.current_offset(), 0.0, 1e-9);
    assert_close(pass.sample_offset_at(400), 0.0, 1e-9);
    pass.finish_pass();
    assert!(!pass.is_active());
    assert_eq!(
        pass.touch_offset(350, 1.0),
        Err(TrimSpecError::PassNotActive)
    );

    let policy = TrimCommitPolicy {
        coalesce_tolerance: 0.01,
        min_tick_spacing: 1,
        preserve_endpoints: true,
        keep_clamped_peaks: true,
        reject_if_all_zero_offset: true,
        max_commit_points: 16,
    };

    let result = match commit_trim_pass(
        &env,
        &pass,
        range,
        OverlayMergeMode::DecibelAdditive,
        policy,
        7,
    ) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };

    assert_eq!(result.receipt.commit_id, 7);
    assert_eq!(result.receipt.clamped_high_count, 1);
    assert_close(result.receipt.max_overflow_abs, 6.0, 1e-9);
    assert_close(sample_ok(&result.updated_envelope, 200), 12.0, 1e-9);
    assert_close(sample_ok(&result.updated_envelope, 300), 5.0, 1e-9);

    let restored = rollback_commit(&result.updated_envelope, &result.undo_snapshot);
    assert_eq!(restored.points(), env.points());
}

#[test]
fn trim_latch_holds_offset_and_multiplicative_overlay() {
    let range = match ValueRangeSpec::normalized() {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    let mut env = AbsoluteEnvelope::new();
    assert!(env.upsert_point(0, 0.5, range).is_ok());
    assert!(env.upsert_point(100, 0.5, range).is_ok());
    assert!(env.upsert_point(200, 0.5, range).is_ok());
    assert!(env.upsert_point(300, 0.5, range).is_ok());

    let mut pass = match TrimOffsetBuffer::begin_pass(TrimAutomationMode::TrimLatch, 0) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert!(pass.touch_offset(100, 0.5).is_ok());
    assert!(pass.release_touch(200).is_ok());
    assert!(pass.is_latched());
    assert_close(pass.current_offset(), 0.5, 1e-9);
    assert_close(pass.sample_offset_at(250), 0.5, 1e-9);
    assert_close(pass.sample_offset_at(500), 0.5, 1e-9);

    let plan =
        match TrimOverlayPlan::evaluate(&env, &pass, range, OverlayMergeMode::MultiplicativeGain) {
            Ok(val) => val,
            Err(_err) => std::process::abort(),
        };
    assert!(!plan.touches_boundary);
    let mid = plan.points.iter().find(|p| p.tick == 200);
    assert!(mid.is_some());
    if let Some(pt) = mid {
        assert_close(pt.final_value, 0.75, 1e-9);
    }

    pass.clear();
    assert!(pass.offsets().is_empty());
    assert!(!pass.is_latched());
    assert_close(pass.current_offset(), 0.0, 1e-9);
}

#[test]
fn coalesce_removes_collinear_points_and_enforces_limits() {
    let range = match ValueRangeSpec::normalized() {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    let mut env = AbsoluteEnvelope::new();
    for tick in [0u64, 100, 200, 300, 400] {
        assert!(env.upsert_point(tick, 0.2, range).is_ok());
    }

    let mut pass = match TrimOffsetBuffer::begin_pass(TrimAutomationMode::TrimWrite, 0) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert!(pass.touch_offset(0, 0.1).is_ok());
    assert!(pass.touch_offset(100, 0.1).is_ok());
    assert!(pass.touch_offset(200, 0.1).is_ok());
    assert!(pass.touch_offset(300, 0.1).is_ok());
    assert!(pass.touch_offset(400, 0.1).is_ok());

    let policy = TrimCommitPolicy {
        coalesce_tolerance: 1e-5,
        min_tick_spacing: 1,
        preserve_endpoints: true,
        keep_clamped_peaks: true,
        reject_if_all_zero_offset: true,
        max_commit_points: 4,
    };

    let res = match commit_trim_pass(
        &env,
        &pass,
        range,
        OverlayMergeMode::AdditiveLinear,
        policy,
        1,
    ) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert_eq!(res.receipt.evaluated_points, 5);
    assert_eq!(res.receipt.committed_points, 2);
    assert_eq!(res.receipt.coalesced_removed_points, 3);

    let tight_policy = TrimCommitPolicy {
        max_commit_points: 1,
        ..policy
    };
    assert_eq!(
        commit_trim_pass(
            &env,
            &pass,
            range,
            OverlayMergeMode::AdditiveLinear,
            tight_policy,
            2,
        ),
        Err(TrimSpecError::TooManyCommitPoints { count: 2, limit: 1 })
    );
}

#[test]
fn error_paths_and_zh_display_messages() {
    let range = match ValueRangeSpec::normalized() {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    let mut env = AbsoluteEnvelope::new();
    assert!(env.upsert_point(100, 0.5, range).is_ok());

    let mut pass = match TrimOffsetBuffer::begin_pass(TrimAutomationMode::TrimTouch, 100) {
        Ok(val) => val,
        Err(_err) => std::process::abort(),
    };
    assert_eq!(
        pass.touch_offset(50, 0.1),
        Err(TrimSpecError::InvalidTickOrder {
            start_tick: 100,
            end_tick: 50,
        })
    );
    assert_eq!(
        TrimOverlayPlan::evaluate(&env, &pass, range, OverlayMergeMode::AdditiveLinear),
        Err(TrimSpecError::NoOffsetRecorded)
    );
    assert!(pass.touch_offset(150, 0.0).is_ok());
    let policy = TrimCommitPolicy {
        coalesce_tolerance: 0.0,
        min_tick_spacing: 0,
        preserve_endpoints: true,
        keep_clamped_peaks: true,
        reject_if_all_zero_offset: true,
        max_commit_points: 10,
    };
    assert_eq!(
        commit_trim_pass(
            &env,
            &pass,
            range,
            OverlayMergeMode::AdditiveLinear,
            policy,
            99,
        ),
        Err(TrimSpecError::AllZeroOffset)
    );

    let bad_policy = TrimCommitPolicy {
        coalesce_tolerance: -0.1,
        ..policy
    };
    assert!(bad_policy.validate().is_err());

    let samples = vec![
        TrimSpecError::InvalidRange {
            detail: "测试范围".to_string(),
        },
        TrimSpecError::NonFiniteValue {
            field: "offset",
            value: f64::INFINITY,
        },
        TrimSpecError::EmptyBaseEnvelope,
        TrimSpecError::InvalidTickOrder {
            start_tick: 10,
            end_tick: 5,
        },
        TrimSpecError::ModeDoesNotAllowWrite {
            mode: TrimAutomationMode::Read,
        },
        TrimSpecError::NoOffsetRecorded,
        TrimSpecError::AllZeroOffset,
        TrimSpecError::InvalidPolicy {
            detail: "测试策略".to_string(),
        },
        TrimSpecError::TooManyCommitPoints { count: 5, limit: 2 },
        TrimSpecError::PassNotActive,
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch as u32 >= 0x4E00));
    }
}
