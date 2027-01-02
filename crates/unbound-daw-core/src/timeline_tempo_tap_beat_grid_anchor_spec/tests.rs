use super::{
    AnchorSnapMode, ConfidenceGrade, TapAnchorError, TapAnchorRegistry, TapSample, TapTempoRule,
    classify_confidence, compute_intervals, estimate_bpm_x100, evaluate_tap_anchors,
    filter_outlier_intervals, mean_abs_deviation_u64, median_u64, snap_beat_index, validate_rule,
    validate_samples,
};

fn build_steady_samples(start_ms: u64, period_ms: u64, count: usize) -> Vec<TapSample> {
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        out.push(TapSample {
            timestamp_ms: start_ms + period_ms * idx as u64,
            velocity: 100,
            is_accent: idx % 4 == 0,
        });
    }
    out
}

#[test]
fn steady_120_bpm_high_confidence() -> Result<(), TapAnchorError> {
    let rule = TapTempoRule::standard("tap-120");
    let samples = build_steady_samples(1000, 500, 8);
    let report = evaluate_tap_anchors(&rule, &samples, 0)?;

    assert_eq!(report.rule_id, "tap-120");
    assert_eq!(report.sample_count, 8);
    assert_eq!(report.estimated_bpm_x100, 12_000);
    assert_eq!(report.median_interval_ms, 500);
    assert_eq!(report.jitter_ms, 0);
    assert_eq!(report.confidence_bps, 10_000);
    assert_eq!(report.confidence_grade, ConfidenceGrade::High);
    assert_eq!(report.aligned_count, 8);
    assert_eq!(report.out_of_tolerance_count, 0);
    assert_eq!(report.anchor_origin_ms, 1000);
    assert_eq!(report.anchor_tick, 0);
    assert_eq!(report.anchors.len(), 8);
    assert!(report.anchors[0].is_downbeat);
    assert!(report.anchors[4].is_downbeat);
    assert_eq!(report.anchors[4].bar_index, 1);
    assert_eq!(report.anchors[4].grid_tick, 1920);
    Ok(())
}

#[test]
fn rule_validation_errors_in_chinese() {
    let mut bad = TapTempoRule::standard("  ");
    let err = validate_rule(&bad);
    assert_eq!(err, Err(TapAnchorError::EmptyRuleId));
    if let Err(e) = err {
        assert!(e.to_string().contains("规则标识"));
    }

    bad = TapTempoRule::standard("r1");
    bad.min_taps = 1;
    assert_eq!(
        validate_rule(&bad),
        Err(TapAnchorError::InsufficientTapSamples {
            required: 2,
            actual: 1
        })
    );

    bad = TapTempoRule::standard("r2");
    bad.min_bpm = 120;
    bad.max_bpm = 100;
    assert_eq!(
        validate_rule(&bad),
        Err(TapAnchorError::InvalidBpmRange {
            min_bpm: 120,
            max_bpm: 100
        })
    );

    bad = TapTempoRule::standard("r3");
    bad.min_confidence_bps = 10_001;
    assert_eq!(
        validate_rule(&bad),
        Err(TapAnchorError::InvalidConfidenceThreshold { value_bps: 10_001 })
    );

    bad = TapTempoRule::standard("r4");
    bad.max_jitter_ms = 0;
    assert_eq!(
        validate_rule(&bad),
        Err(TapAnchorError::InvalidJitterLimit { max_jitter_ms: 0 })
    );

    bad = TapTempoRule::standard("r5");
    bad.anchor_tolerance_ms = 0;
    assert_eq!(
        validate_rule(&bad),
        Err(TapAnchorError::InvalidAnchorTolerance { tolerance_ms: 0 })
    );

    bad = TapTempoRule::standard("r6");
    bad.ticks_per_beat = 0;
    assert_eq!(
        validate_rule(&bad),
        Err(TapAnchorError::InvalidGridSubdivision {
            beats_per_bar: 4,
            ticks_per_beat: 0
        })
    );

    bad = TapTempoRule::standard("r7");
    bad.outlier_reject_pct = 50;
    assert_eq!(
        validate_rule(&bad),
        Err(TapAnchorError::InvalidOutlierRejectPct { reject_pct: 50 })
    );
}

#[test]
fn sample_validation_checks() {
    assert_eq!(
        validate_samples(&[], 4),
        Err(TapAnchorError::EmptyTapSamples)
    );
    let short = build_steady_samples(0, 500, 2);
    assert_eq!(
        validate_samples(&short, 4),
        Err(TapAnchorError::InsufficientTapSamples {
            required: 4,
            actual: 2
        })
    );
    let non_mono = vec![
        TapSample {
            timestamp_ms: 500,
            velocity: 90,
            is_accent: true,
        },
        TapSample {
            timestamp_ms: 500,
            velocity: 90,
            is_accent: false,
        },
        TapSample {
            timestamp_ms: 1000,
            velocity: 90,
            is_accent: false,
        },
        TapSample {
            timestamp_ms: 1500,
            velocity: 90,
            is_accent: false,
        },
    ];
    assert_eq!(
        validate_samples(&non_mono, 4),
        Err(TapAnchorError::NonMonotonicTimestamp {
            index: 1,
            previous_ms: 500,
            current_ms: 500
        })
    );
}

#[test]
fn outlier_trimming_and_stats() {
    let samples = vec![
        TapSample {
            timestamp_ms: 0,
            velocity: 100,
            is_accent: true,
        },
        TapSample {
            timestamp_ms: 500,
            velocity: 95,
            is_accent: false,
        },
        TapSample {
            timestamp_ms: 1000,
            velocity: 95,
            is_accent: false,
        },
        TapSample {
            timestamp_ms: 1500,
            velocity: 95,
            is_accent: false,
        },
        TapSample {
            timestamp_ms: 2000,
            velocity: 95,
            is_accent: false,
        },
        TapSample {
            timestamp_ms: 2900,
            velocity: 95,
            is_accent: false,
        },
        TapSample {
            timestamp_ms: 3400,
            velocity: 95,
            is_accent: false,
        },
    ];
    let intervals = compute_intervals(&samples);
    assert_eq!(intervals, vec![500, 500, 500, 500, 900, 500]);
    let (kept, removed) = filter_outlier_intervals(&intervals, 20);
    assert_eq!(removed, 2);
    assert_eq!(kept, vec![500, 500, 500, 500]);
    assert_eq!(median_u64(&kept), 500);
    assert_eq!(mean_abs_deviation_u64(&kept, 500), 0);
    assert_eq!(estimate_bpm_x100(500), 12_000);
}

#[test]
fn snap_modes_align_properly() {
    assert_eq!(
        snap_beat_index(1260, 1000, 500, 4, AnchorSnapMode::NearestBeat),
        1
    );
    assert_eq!(
        snap_beat_index(1260, 1000, 500, 4, AnchorSnapMode::FloorBeat),
        0
    );
    assert_eq!(
        snap_beat_index(1260, 1000, 500, 4, AnchorSnapMode::CeilBeat),
        1
    );
    assert_eq!(
        snap_beat_index(2800, 1000, 500, 4, AnchorSnapMode::DownbeatOnly),
        4
    );
}

#[test]
fn confidence_grade_thresholds() {
    assert_eq!(classify_confidence(9500, 6500), ConfidenceGrade::High);
    assert_eq!(classify_confidence(8000, 6500), ConfidenceGrade::Medium);
    assert_eq!(classify_confidence(7000, 6500), ConfidenceGrade::Low);
    assert_eq!(classify_confidence(6000, 6500), ConfidenceGrade::Rejected);
}

#[test]
fn registry_lifecycle_and_duplicate_guard() -> Result<(), TapAnchorError> {
    let mut registry = TapAnchorRegistry::new();
    let rule = TapTempoRule::standard("main-tap");
    registry.register_rule(rule.clone())?;
    assert_eq!(registry.rule_count(), 1);
    assert_eq!(registry.rule_ids(), vec!["main-tap".to_owned()]);
    assert!(registry.get_rule("main-tap").is_some());
    assert_eq!(
        registry.register_rule(rule),
        Err(TapAnchorError::DuplicateRuleId {
            rule_id: "main-tap".to_owned()
        })
    );
    let samples = build_steady_samples(200, 500, 6);
    let report = registry.evaluate_rule("main-tap", &samples, 0)?;
    assert_eq!(report.confidence_grade, ConfidenceGrade::High);
    assert!(registry.accepted_rule_ids().contains("main-tap"));
    assert_eq!(
        registry.evaluate_rule("missing", &samples, 0),
        Err(TapAnchorError::RuleNotFound {
            rule_id: "missing".to_owned()
        })
    );
    Ok(())
}

#[test]
fn bpm_out_of_range_rejected() {
    let rule = TapTempoRule::standard("range-check");
    let too_fast = build_steady_samples(0, 100, 5);
    let err = evaluate_tap_anchors(&rule, &too_fast, 0);
    assert_eq!(
        err,
        Err(TapAnchorError::InvalidEstimatedBpm {
            bpm_x100: 60_000,
            min_bpm: 30,
            max_bpm: 300
        })
    );
}
