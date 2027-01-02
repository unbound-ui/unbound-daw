use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn base_crossfade() -> CrossfadeConfig {
    CrossfadeConfig {
        duration_ms: 100,
        curve: CrossfadeCurve::EqualPower,
        pre_delay_ms: 10,
        sample_rate_hz: 48_000,
        min_samples_guard: 64,
    }
}

fn base_policy() -> RecallPolicy {
    RecallPolicy {
        global_mask: RecallFilterMask::all(),
        track_mask_overrides: BTreeMap::new(),
        safe_locked_tracks: BTreeSet::new(),
        safe_locked_params: BTreeSet::new(),
        conflict_policy: ConflictResolution::KeepCurrent,
        allow_discrete_instant_fallback: true,
    }
}

fn sample_entry(
    id: &str,
    track_id: u32,
    scope: RecallScope,
    kind: ParamValueKind,
) -> SnapshotParamEntry {
    SnapshotParamEntry {
        param_id: id.to_string(),
        track_id,
        scope,
        kind,
        value: 0.5,
        safe_locked: false,
        automation_active: false,
        min_value: 0.0,
        max_value: 1.0,
    }
}

#[test]
fn filter_mask_roundtrip_and_invalid_bits() {
    let mask = RecallFilterMask::from_scopes(&[
        RecallScope::Volume,
        RecallScope::Eq,
        RecallScope::Routing,
    ]);
    assert_eq!(mask.count(), 3);
    assert!(mask.contains(RecallScope::Volume));
    assert!(mask.contains(RecallScope::Eq));
    assert!(mask.contains(RecallScope::Routing));
    assert!(!mask.contains(RecallScope::Pan));
    assert_eq!(mask.scopes().len(), 3);

    let toggled = mask
        .without_scope(RecallScope::Eq)
        .with_scope(RecallScope::Pan);
    assert!(!toggled.contains(RecallScope::Eq));
    assert!(toggled.contains(RecallScope::Pan));
    assert_eq!(mask.intersection(toggled).count(), 2);
    assert_eq!(mask.union(toggled).count(), 4);

    let err = RecallFilterMask::from_raw(1 << 15);
    assert!(err.is_err());
    assert_eq!(err.unwrap_err().code, "MASK_INVALID_BITS");
}

#[test]
fn crossfade_curves_and_validation() {
    let (out_g, in_g) = CrossfadeCurve::EqualPower.gain_pair(0.5).unwrap();
    let power = out_g * out_g + in_g * in_g;
    assert!((power - 1.0).abs() < 1e-12);

    assert!(CrossfadeCurve::Linear.gain_pair(-0.1).is_err());
    assert!(CrossfadeCurve::SCurve.gain_pair(1.2).is_err());
    assert!(CrossfadeCurve::Exponential.gain_pair(f64::NAN).is_err());
    assert_eq!(
        CrossfadeCurve::StepInstant.gain_pair(0.99).unwrap(),
        (1.0, 0.0)
    );
    assert_eq!(
        CrossfadeCurve::StepInstant.gain_pair(1.0).unwrap(),
        (0.0, 1.0)
    );

    let cfg = base_crossfade();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.duration_samples().unwrap(), 4_800);
    assert_eq!(cfg.pre_delay_samples().unwrap(), 480);
    assert_eq!(cfg.total_samples().unwrap(), 5_280);

    let mut bad_step = cfg;
    bad_step.curve = CrossfadeCurve::StepInstant;
    assert_eq!(
        bad_step.validate().unwrap_err().code,
        "STEP_CURVE_NONZERO_DURATION"
    );

    let mut bad_zero = cfg;
    bad_zero.duration_ms = 0;
    assert_eq!(
        bad_zero.validate().unwrap_err().code,
        "FADE_CURVE_ZERO_DURATION"
    );

    let mut bad_guard = cfg;
    bad_guard.duration_ms = 1;
    bad_guard.min_samples_guard = 100;
    assert_eq!(
        bad_guard.validate().unwrap_err().code,
        "CROSSFADE_BELOW_MIN_SAMPLES"
    );
}

#[test]
fn plan_filters_by_track_override_and_handles_conflicts() {
    let mut policy = base_policy();
    policy
        .track_mask_overrides
        .insert(2, RecallFilterMask::from_scopes(&[RecallScope::Volume]));
    policy.safe_locked_tracks.insert(3);
    policy.safe_locked_params.insert("t1.pan".to_string());

    let mut auto_entry = sample_entry(
        "t1.send",
        1,
        RecallScope::SendLevel,
        ParamValueKind::Continuous,
    );
    auto_entry.automation_active = true;

    let req = RecallRequest {
        snapshot_id: "chorus-v1".to_string(),
        crossfade: base_crossfade(),
        policy,
        entries: vec![
            sample_entry("t1.vol", 1, RecallScope::Volume, ParamValueKind::Continuous),
            sample_entry("t1.pan", 1, RecallScope::Pan, ParamValueKind::Continuous),
            auto_entry,
            sample_entry("t2.vol", 2, RecallScope::Volume, ParamValueKind::Continuous),
            sample_entry("t2.eq", 2, RecallScope::Eq, ParamValueKind::Continuous),
            sample_entry("t3.vol", 3, RecallScope::Volume, ParamValueKind::Continuous),
            sample_entry("t1.mute", 1, RecallScope::Mute, ParamValueKind::Boolean),
        ],
    };

    let plan = validate_and_plan_recall(&req).unwrap();
    assert_eq!(plan.snapshot_id, "chorus-v1");
    assert_eq!(plan.effective_duration_samples, 4_800);
    assert_eq!(plan.effective_pre_delay_samples, 480);
    assert!(plan.applied_params.contains_key("t1.vol"));
    assert!(plan.applied_params.contains_key("t2.vol"));
    assert!(plan.applied_params.contains_key("t1.mute"));
    assert!(plan.instant_params.contains("t1.mute"));
    assert!(plan.skipped_by_mask.contains("t2.eq"));
    assert!(plan.skipped_by_policy.contains("t1.pan"));
    assert!(plan.skipped_by_policy.contains("t1.send"));
    assert!(plan.skipped_by_policy.contains("t3.vol"));
    assert_eq!(plan.conflicts.len(), 4);
}

#[test]
fn plan_rejects_on_conflict_and_invalid_entries() {
    let mut policy = base_policy();
    policy.conflict_policy = ConflictResolution::Reject;
    let mut locked = sample_entry("t1.vol", 1, RecallScope::Volume, ParamValueKind::Continuous);
    locked.safe_locked = true;

    let req = RecallRequest {
        snapshot_id: "snap-reject".to_string(),
        crossfade: base_crossfade(),
        policy: policy.clone(),
        entries: vec![locked],
    };
    let err = validate_and_plan_recall(&req).unwrap_err();
    assert_eq!(err.code, "CONFLICT_SAFE_LOCKED");

    let dup_req = RecallRequest {
        snapshot_id: "snap-dup".to_string(),
        crossfade: base_crossfade(),
        policy: base_policy(),
        entries: vec![
            sample_entry("dup", 1, RecallScope::Volume, ParamValueKind::Continuous),
            sample_entry("dup", 1, RecallScope::Volume, ParamValueKind::Continuous),
        ],
    };
    assert_eq!(
        validate_and_plan_recall(&dup_req).unwrap_err().code,
        "DUPLICATE_PARAM_ID"
    );

    let mut oor = sample_entry("oor", 1, RecallScope::Volume, ParamValueKind::Continuous);
    oor.value = 2.0;
    let oor_req = RecallRequest {
        snapshot_id: "snap-oor".to_string(),
        crossfade: base_crossfade(),
        policy: base_policy(),
        entries: vec![oor],
    };
    assert_eq!(
        validate_and_plan_recall(&oor_req).unwrap_err().code,
        "PARAM_OUT_OF_RANGE"
    );

    let mut non_finite = sample_entry("nf", 1, RecallScope::Volume, ParamValueKind::Continuous);
    non_finite.value = f64::INFINITY;
    let nf_req = RecallRequest {
        snapshot_id: "snap-nf".to_string(),
        crossfade: base_crossfade(),
        policy: base_policy(),
        entries: vec![non_finite],
    };
    assert_eq!(
        validate_and_plan_recall(&nf_req).unwrap_err().code,
        "PARAM_NON_FINITE"
    );
}

#[test]
fn plan_instant_mode_marks_all_applied_as_instant() {
    let req = RecallRequest {
        snapshot_id: "snap-instant".to_string(),
        crossfade: CrossfadeConfig {
            duration_ms: 0,
            curve: CrossfadeCurve::StepInstant,
            pre_delay_ms: 0,
            sample_rate_hz: 44_100,
            min_samples_guard: 0,
        },
        policy: base_policy(),
        entries: vec![
            sample_entry("t1.vol", 1, RecallScope::Volume, ParamValueKind::Continuous),
            sample_entry("t1.solo", 1, RecallScope::Solo, ParamValueKind::Boolean),
        ],
    };
    let plan = validate_and_plan_recall(&req).unwrap();
    assert_eq!(plan.effective_duration_samples, 0);
    assert_eq!(plan.instant_params.len(), 2);
    assert!(plan.conflicts.is_empty());
}
