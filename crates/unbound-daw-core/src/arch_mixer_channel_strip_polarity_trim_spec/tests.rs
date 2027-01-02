use super::{
    ChannelLayout, ChannelPolarity, ChannelStripPolarityTrimSpec, InsertSlotSpec, InsertStage,
    MonoFoldMode, PolarityState, RoutingIssueCode, db_to_linear, validate_channel_strip,
    validate_mixer_strip_batch,
};

fn base_stereo_spec() -> ChannelStripPolarityTrimSpec {
    ChannelStripPolarityTrimSpec {
        channel_id: "ch-stereo-1".to_string(),
        layout: ChannelLayout::Stereo,
        input_trim_db: 0.0,
        polarity: ChannelPolarity::normal(),
        mono_fold: MonoFoldMode::Off,
        stereo_correlation: None,
        inserts: Vec::new(),
    }
}

#[test]
fn valid_stereo_strip_with_ordered_inserts() {
    let mut spec = base_stereo_spec();
    spec.input_trim_db = -6.0;
    spec.inserts = vec![
        InsertSlotSpec {
            slot_id: "pre-hpf".to_string(),
            stage: InsertStage::PreTrimPolarity,
            order_index: 0,
            bypassed: false,
        },
        InsertSlotSpec {
            slot_id: "post-eq".to_string(),
            stage: InsertStage::PostTrimPreFader,
            order_index: 0,
            bypassed: false,
        },
        InsertSlotSpec {
            slot_id: "post-comp".to_string(),
            stage: InsertStage::PostTrimPreFader,
            order_index: 1,
            bypassed: true,
        },
        InsertSlotSpec {
            slot_id: "fader-limit".to_string(),
            stage: InsertStage::PostFader,
            order_index: 0,
            bypassed: false,
        },
    ];

    let report = validate_channel_strip(&spec);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_valid());
        assert!(r.warnings.is_empty());
        assert_eq!(r.seen_insert_ids.len(), 4);
        assert_eq!(r.active_stage_counts.get(&0).copied(), Some(1));
        assert_eq!(r.active_stage_counts.get(&1).copied(), Some(2));
        assert_eq!(r.active_stage_counts.get(&2).copied(), Some(1));
        assert!((r.effective_gain_left - db_to_linear(-6.0)).abs() < 1e-4);
        assert_eq!(r.mono_fold_sum_gain, None);
    }
}

#[test]
fn trim_db_bounds_and_non_finite_rejected() {
    let mut too_low = base_stereo_spec();
    too_low.input_trim_db = -24.1;
    let res_low = validate_channel_strip(&too_low);
    assert!(res_low.is_err());
    if let Err(errs) = res_low {
        assert!(
            errs.iter()
                .any(|e| e.code == RoutingIssueCode::TrimDbOutOfRange)
        );
    }

    let mut too_high = base_stereo_spec();
    too_high.input_trim_db = 24.5;
    let res_high = validate_channel_strip(&too_high);
    assert!(res_high.is_err());
    if let Err(errs) = res_high {
        assert!(
            errs.iter()
                .any(|e| e.code == RoutingIssueCode::TrimDbOutOfRange)
        );
    }

    let mut nan_trim = base_stereo_spec();
    nan_trim.input_trim_db = f32::NAN;
    let res_nan = validate_channel_strip(&nan_trim);
    assert!(res_nan.is_err());
    if let Err(errs) = res_nan {
        assert!(
            errs.iter()
                .any(|e| e.code == RoutingIssueCode::TrimDbNonFinite)
        );
    }
}

#[test]
fn stereo_opposite_polarity_mono_fold_triggers_cancellation_warning() {
    let mut spec = base_stereo_spec();
    spec.polarity = ChannelPolarity {
        left: PolarityState::Normal,
        right: PolarityState::Inverted,
    };
    spec.mono_fold = MonoFoldMode::SumMid;

    let res = validate_channel_strip(&spec);
    assert!(res.is_ok());
    if let Ok(report) = res {
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.code == RoutingIssueCode::MonoFoldPhaseCancellation)
        );
        assert_eq!(report.mono_fold_sum_gain, Some(0.0));
    }
}

#[test]
fn stereo_both_inverted_mono_fold_preserves_phase_without_cancel_warning() {
    let mut spec = base_stereo_spec();
    spec.polarity = ChannelPolarity {
        left: PolarityState::Inverted,
        right: PolarityState::Inverted,
    };
    spec.mono_fold = MonoFoldMode::SumMid;

    let res = validate_channel_strip(&spec);
    assert!(res.is_ok());
    if let Ok(report) = res {
        assert!(report.polarity_check_absent(&spec));
        assert!(
            !report
                .warnings
                .iter()
                .any(|w| w.code == RoutingIssueCode::MonoFoldPhaseCancellation)
        );
        assert_eq!(report.mono_fold_sum_gain, Some(-1.0));
    }
}

trait ReportExt {
    fn polarity_check_absent(&self, spec: &ChannelStripPolarityTrimSpec) -> bool;
}

impl ReportExt for super::ChannelStripValidationReport {
    fn polarity_check_absent(&self, spec: &ChannelStripPolarityTrimSpec) -> bool {
        spec.polarity.both_inverted()
            && self.effective_gain_left < 0.0
            && self.effective_gain_right < 0.0
    }
}

#[test]
fn mono_channel_rejects_right_polarity_inversion_and_warns_single_side_fold() {
    let spec = ChannelStripPolarityTrimSpec {
        channel_id: "ch-mono-1".to_string(),
        layout: ChannelLayout::Mono,
        input_trim_db: 3.0,
        polarity: ChannelPolarity {
            left: PolarityState::Normal,
            right: PolarityState::Inverted,
        },
        mono_fold: MonoFoldMode::RightOnly,
        stereo_correlation: None,
        inserts: Vec::new(),
    };
    let res = validate_channel_strip(&spec);
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == RoutingIssueCode::MonoChannelStereoOnlyControl)
        );
    }

    let valid_mono_warn = ChannelStripPolarityTrimSpec {
        channel_id: "ch-mono-2".to_string(),
        layout: ChannelLayout::Mono,
        input_trim_db: 0.0,
        polarity: ChannelPolarity::normal(),
        mono_fold: MonoFoldMode::LeftOnly,
        stereo_correlation: None,
        inserts: Vec::new(),
    };
    let res_warn = validate_channel_strip(&valid_mono_warn);
    assert!(res_warn.is_ok());
    if let Ok(report) = res_warn {
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.code == RoutingIssueCode::MonoChannelStereoOnlyControl)
        );
    }
}

#[test]
fn low_correlation_warns_and_out_of_range_correlation_errors() {
    let mut warn_spec = base_stereo_spec();
    warn_spec.mono_fold = MonoFoldMode::SumMid;
    warn_spec.stereo_correlation = Some(-0.72);
    let res = validate_channel_strip(&warn_spec);
    assert!(res.is_ok());
    if let Ok(report) = res {
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.code == RoutingIssueCode::LowCorrelationMonoFoldWarning)
        );
    }

    let mut err_spec = base_stereo_spec();
    err_spec.stereo_correlation = Some(1.5);
    let res_err = validate_channel_strip(&err_spec);
    assert!(res_err.is_err());
    if let Err(errs) = res_err {
        assert!(
            errs.iter()
                .any(|e| e.code == RoutingIssueCode::CorrelationOutOfRange)
        );
    }
}

#[test]
fn insert_stage_order_violation_and_duplicate_id_rejected() {
    let mut order_spec = base_stereo_spec();
    order_spec.inserts = vec![
        InsertSlotSpec {
            slot_id: "slot-a".to_string(),
            stage: InsertStage::PostFader,
            order_index: 0,
            bypassed: false,
        },
        InsertSlotSpec {
            slot_id: "slot-b".to_string(),
            stage: InsertStage::PreTrimPolarity,
            order_index: 0,
            bypassed: false,
        },
    ];
    let res_order = validate_channel_strip(&order_spec);
    assert!(res_order.is_err());
    if let Err(errs) = res_order {
        assert!(
            errs.iter()
                .any(|e| e.code == RoutingIssueCode::InsertStageOrderViolation)
        );
    }

    let mut dup_spec = base_stereo_spec();
    dup_spec.inserts = vec![
        InsertSlotSpec {
            slot_id: "eq-1".to_string(),
            stage: InsertStage::PostTrimPreFader,
            order_index: 0,
            bypassed: false,
        },
        InsertSlotSpec {
            slot_id: "eq-1".to_string(),
            stage: InsertStage::PostTrimPreFader,
            order_index: 1,
            bypassed: false,
        },
    ];
    let res_dup = validate_channel_strip(&dup_spec);
    assert!(res_dup.is_err());
    if let Err(errs) = res_dup {
        assert!(
            errs.iter()
                .any(|e| e.code == RoutingIssueCode::DuplicateInsertSlot)
        );
    }
}

#[test]
fn insert_stage_capacity_limit_and_batch_duplicate_channel_rejected() {
    let mut cap_spec = base_stereo_spec();
    cap_spec.inserts = (0..9)
        .map(|i| InsertSlotSpec {
            slot_id: format!("slot-{}", i),
            stage: InsertStage::PostTrimPreFader,
            order_index: i,
            bypassed: false,
        })
        .collect();
    let res_cap = validate_channel_strip(&cap_spec);
    assert!(res_cap.is_err());
    if let Err(errs) = res_cap {
        assert!(
            errs.iter()
                .any(|e| e.code == RoutingIssueCode::InsertStageCapacityExceeded)
        );
    }

    let ch1 = base_stereo_spec();
    let mut ch2 = base_stereo_spec();
    ch2.channel_id = "ch-stereo-2".to_string();
    let batch_ok = validate_mixer_strip_batch(&[ch1.clone(), ch2]);
    assert!(batch_ok.is_ok());
    if let Ok(map) = batch_ok {
        assert_eq!(map.len(), 2);
    }

    let batch_dup = validate_mixer_strip_batch(&[ch1.clone(), ch1]);
    assert!(batch_dup.is_err());
}
