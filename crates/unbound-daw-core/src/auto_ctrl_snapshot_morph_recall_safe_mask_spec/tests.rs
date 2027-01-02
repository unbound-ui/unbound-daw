use super::{
    ChannelSnapshot, MixSnapshot, MorphConfig, MorphCurve, ParamMorphAction, ParameterBlendMode,
    RecallDomain, RecallSafeMask, RecallSafePolicy, SnapshotMorphMaskError, SnapshotParamValue,
    diff_recall_safe_impact, evaluate_curve, morph_snapshots, sample_morph_timeline,
};
use std::collections::BTreeMap;

fn make_snapshot_pair() -> (MixSnapshot, MixSnapshot) {
    let mut src = match MixSnapshot::new("snap_a".to_string(), "主歌混音".to_string()) {
        Ok(s) => s,
        Err(_) => MixSnapshot {
            snapshot_id: String::new(),
            label: String::new(),
            channels: BTreeMap::new(),
        },
    };
    let mut dst = match MixSnapshot::new("snap_b".to_string(), "副歌混音".to_string()) {
        Ok(s) => s,
        Err(_) => MixSnapshot {
            snapshot_id: String::new(),
            label: String::new(),
            channels: BTreeMap::new(),
        },
    };

    let _ = src.insert_param(
        1,
        10,
        SnapshotParamValue {
            domain: RecallDomain::Volume,
            blend_mode: ParameterBlendMode::Continuous,
            value: 0.2,
        },
    );
    let _ = dst.insert_param(
        1,
        10,
        SnapshotParamValue {
            domain: RecallDomain::Volume,
            blend_mode: ParameterBlendMode::Continuous,
            value: 0.8,
        },
    );

    let _ = src.insert_param(
        1,
        11,
        SnapshotParamValue {
            domain: RecallDomain::Pan,
            blend_mode: ParameterBlendMode::Continuous,
            value: 0.5,
        },
    );
    let _ = dst.insert_param(
        1,
        11,
        SnapshotParamValue {
            domain: RecallDomain::Pan,
            blend_mode: ParameterBlendMode::Continuous,
            value: 0.9,
        },
    );

    let _ = src.insert_param(
        2,
        20,
        SnapshotParamValue {
            domain: RecallDomain::Mute,
            blend_mode: ParameterBlendMode::DiscreteMidpoint,
            value: 0.0,
        },
    );
    let _ = dst.insert_param(
        2,
        20,
        SnapshotParamValue {
            domain: RecallDomain::Mute,
            blend_mode: ParameterBlendMode::DiscreteMidpoint,
            value: 1.0,
        },
    );

    (src, dst)
}

#[test]
fn mask_operations_cover_all_domains() {
    let all = RecallSafeMask::all();
    assert_eq!(all.protected_count(), 10);
    for domain in RecallDomain::all() {
        assert!(all.is_protected(domain));
        assert!(!domain.label_zh().is_empty());
    }

    let mut mask = RecallSafeMask::from_domains(&[RecallDomain::Volume, RecallDomain::Pan]);
    assert!(mask.is_protected(RecallDomain::Volume));
    assert!(!mask.is_protected(RecallDomain::Mute));
    mask.set_protected(RecallDomain::Mute, true);
    assert!(mask.is_protected(RecallDomain::Mute));
    mask.set_protected(RecallDomain::Volume, false);
    assert!(!mask.is_protected(RecallDomain::Volume));

    let extra = RecallSafeMask::from_domains(&[RecallDomain::Mute, RecallDomain::Eq]);
    let u = mask.union(extra);
    assert_eq!(u.protected_count(), 3);
    let i = mask.intersect(extra);
    assert_eq!(i.protected_count(), 1);
    assert!(i.is_protected(RecallDomain::Mute));
}

#[test]
fn curve_endpoints_and_monotonicity() {
    let curves = [
        MorphCurve::Linear,
        MorphCurve::EqualPower,
        MorphCurve::SCurve,
        MorphCurve::Exponential,
        MorphCurve::Logarithmic,
        MorphCurve::Stepped,
    ];
    for curve in curves {
        assert_eq!(evaluate_curve(curve, 0.0, 0.0), Ok(0.0));
        assert_eq!(evaluate_curve(curve, 1.0, 0.0), Ok(1.0));
        let mid = evaluate_curve(curve, 0.5, 0.0);
        assert!(mid.is_ok());
        if let Ok(v) = mid {
            assert!((0.0..=1.0).contains(&v));
        }
    }

    assert_eq!(evaluate_curve(MorphCurve::Linear, 0.5, 0.0), Ok(0.5));
    assert_eq!(evaluate_curve(MorphCurve::Stepped, 0.49, 0.0), Ok(0.0));
    assert_eq!(evaluate_curve(MorphCurve::Stepped, 0.5, 0.0), Ok(1.0));

    let err_factor = evaluate_curve(MorphCurve::Linear, 1.2, 0.0);
    assert_eq!(
        err_factor,
        Err(SnapshotMorphMaskError::InvalidMorphFactor(1.2))
    );
    let err_tension = evaluate_curve(MorphCurve::Linear, 0.5, -1.5);
    assert_eq!(
        err_tension,
        Err(SnapshotMorphMaskError::InvalidCurveTension(-1.5))
    );
}

#[test]
fn linear_morph_and_recall_safe_precedence() {
    let (src, dst) = make_snapshot_pair();
    let mut policy = RecallSafePolicy::new();
    policy.set_global_mask(RecallSafeMask::from_domains(&[RecallDomain::Volume]));
    let _ = policy.set_channel_mask(1, RecallSafeMask::from_domains(&[RecallDomain::Pan]));
    let _ = policy.lock_parameter(2, 20);

    let cfg = MorphConfig::default_linear();
    let report = morph_snapshots(&src, &dst, &policy, &cfg, 0.5);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.protected_count, 3);
        assert_eq!(rep.morphed_count, 0);
        assert_eq!(rep.snapshot.param(1, 10).map(|p| p.value), Some(0.2));
        assert_eq!(rep.snapshot.param(1, 11).map(|p| p.value), Some(0.5));
        assert_eq!(rep.snapshot.param(2, 20).map(|p| p.value), Some(0.0));

        assert_eq!(
            rep.records[0].action,
            ParamMorphAction::ProtectedByGlobalMask
        );
        assert_eq!(
            rep.records[1].action,
            ParamMorphAction::ProtectedByChannelMask
        );
        assert_eq!(
            rep.records[2].action,
            ParamMorphAction::ProtectedByParameterLock
        );
    }

    let mut ignore_safe = cfg;
    ignore_safe.respect_recall_safe = false;
    let rep2 = morph_snapshots(&src, &dst, &policy, &ignore_safe, 0.5);
    assert!(rep2.is_ok());
    if let Ok(rep) = rep2 {
        assert_eq!(rep.morphed_count, 3);
        assert_eq!(rep.protected_count, 0);
        if let Some(vol) = rep.snapshot.param(1, 10) {
            assert!((vol.value - 0.5).abs() < 1e-9);
        } else {
            assert!(false);
        }
        assert_eq!(rep.snapshot.param(2, 20).map(|p| p.value), Some(1.0));
    }
}

#[test]
fn timeline_sampling_and_impact_diff() {
    let (src, dst) = make_snapshot_pair();
    let mut policy = RecallSafePolicy::new();
    let _ = policy.set_channel_mask(1, RecallSafeMask::from_domains(&[RecallDomain::Pan]));

    let impact = diff_recall_safe_impact(&src, &dst, &policy);
    assert!(impact.is_ok());
    if let Ok(map) = impact {
        assert_eq!(map.get(&RecallDomain::Volume), Some(&1));
        assert_eq!(map.get(&RecallDomain::Pan), None);
        assert_eq!(map.get(&RecallDomain::Mute), Some(&1));
    }

    let cfg = MorphConfig {
        curve: MorphCurve::SCurve,
        tension: 0.25,
        duration_ms: 1000,
        sample_rate_hz: 48_000,
        respect_recall_safe: true,
        clamp_normalized: true,
    };
    assert_eq!(cfg.total_frames(), Ok(48_000));

    let tl = sample_morph_timeline(&src, &dst, &policy, &cfg, 5);
    assert!(tl.is_ok());
    if let Ok(samples) = tl {
        assert_eq!(samples.len(), 5);
        assert_eq!(samples[0].raw_factor, 0.0);
        assert_eq!(samples[4].raw_factor, 1.0);
        assert_eq!(samples[0].snapshot.param(1, 10).map(|p| p.value), Some(0.2));
        assert_eq!(samples[4].snapshot.param(1, 10).map(|p| p.value), Some(0.8));
    }

    assert_eq!(
        sample_morph_timeline(&src, &dst, &policy, &cfg, 1),
        Err(SnapshotMorphMaskError::InvalidStepCount(1))
    );
}

#[test]
fn validation_rejects_bad_inputs_in_chinese() {
    let empty_err = MixSnapshot::new("   ".to_string(), "空".to_string());
    assert_eq!(empty_err, Err(SnapshotMorphMaskError::EmptySnapshotId));
    if let Err(e) = empty_err {
        assert!(e.to_string().contains("快照"));
    }

    let mut snap = ChannelSnapshot {
        channel_id: 1,
        params: BTreeMap::new(),
    };
    snap.params.insert(
        1,
        SnapshotParamValue {
            domain: RecallDomain::Volume,
            blend_mode: ParameterBlendMode::Continuous,
            value: f64::NAN,
        },
    );
    let mut bad = MixSnapshot {
        snapshot_id: "bad".to_string(),
        label: "异常".to_string(),
        channels: BTreeMap::new(),
    };
    bad.channels.insert(1, snap);
    assert!(bad.validate().is_err());

    let mut policy = RecallSafePolicy::new();
    assert_eq!(
        policy.set_channel_mask(0, RecallSafeMask::all()),
        Err(SnapshotMorphMaskError::InvalidChannelId(0))
    );
    assert_eq!(
        policy.lock_parameter(1, 0),
        Err(SnapshotMorphMaskError::InvalidParameterId(0))
    );
    policy.unlock_parameter(1, 2);
}

#[test]
fn handles_missing_params_and_discrete_end_mode() {
    let mut src = match MixSnapshot::new("s1".to_string(), "源".to_string()) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut dst = match MixSnapshot::new("s2".to_string(), "目标".to_string()) {
        Ok(s) => s,
        Err(_) => return,
    };

    let _ = src.insert_param(
        3,
        1,
        SnapshotParamValue {
            domain: RecallDomain::Routing,
            blend_mode: ParameterBlendMode::DiscreteEnd,
            value: 0.0,
        },
    );
    let _ = dst.insert_param(
        3,
        1,
        SnapshotParamValue {
            domain: RecallDomain::Routing,
            blend_mode: ParameterBlendMode::DiscreteEnd,
            value: 1.0,
        },
    );
    let _ = src.insert_param(
        4,
        1,
        SnapshotParamValue {
            domain: RecallDomain::Sends,
            blend_mode: ParameterBlendMode::HoldSource,
            value: 0.35,
        },
    );
    let _ = dst.insert_param(
        4,
        1,
        SnapshotParamValue {
            domain: RecallDomain::Sends,
            blend_mode: ParameterBlendMode::HoldSource,
            value: 0.9,
        },
    );
    let _ = dst.insert_param(
        5,
        1,
        SnapshotParamValue {
            domain: RecallDomain::Eq,
            blend_mode: ParameterBlendMode::Continuous,
            value: 0.65,
        },
    );

    let policy = RecallSafePolicy::new();
    let cfg = MorphConfig::default_linear();

    let mid = morph_snapshots(&src, &dst, &policy, &cfg, 0.75);
    assert!(mid.is_ok());
    if let Ok(rep) = mid {
        assert_eq!(rep.snapshot.param(3, 1).map(|p| p.value), Some(0.0));
        assert_eq!(rep.snapshot.param(4, 1).map(|p| p.value), Some(0.35));
        assert_eq!(rep.snapshot.param(5, 1).map(|p| p.value), Some(0.65));
        assert_eq!(rep.records[1].action, ParamMorphAction::HeldByBlendMode);
        assert_eq!(rep.records[2].action, ParamMorphAction::MissingInSource);
    }

    let end = morph_snapshots(&src, &dst, &policy, &cfg, 1.0);
    assert!(end.is_ok());
    if let Ok(rep) = end {
        assert_eq!(rep.snapshot.param(3, 1).map(|p| p.value), Some(1.0));
        assert_eq!(rep.snapshot.param(4, 1).map(|p| p.value), Some(0.35));
    }
}
