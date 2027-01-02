use super::*;

fn sample_channel(id: &str, rms_dbfs: f64, peak_dbfs: f64, trim_db: f64) -> ChannelGainStage {
    ChannelGainStage {
        channel_id: id.to_string(),
        label: format!("通道-{}", id),
        trim: InputTrimConfig {
            trim_db,
            pad: InputPad::Off,
            polarity_inverted: false,
            bypassed: false,
        },
        fader_db: 0.0,
        measured_rms_dbfs: rms_dbfs,
        measured_true_peak_dbfs: peak_dbfs,
        locked: false,
        tags: BTreeSet::new(),
    }
}

#[test]
fn reference_config_validation_rejects_bad_bounds() {
    let mut cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::AnalogZeroVuMinus18Dbfs);
    assert!(cfg.validate().is_ok());

    cfg.min_trim_db = 6.0;
    cfg.max_trim_db = 6.0;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(InputTrimSpecError::InvalidTrimRange { .. })
    ));

    let mut cfg2 = ReferenceLevelConfig::from_standard(CalibrationStandard::K20System);
    cfg2.reference_dbfs = 0.0;
    cfg2.true_peak_ceiling_dbfs = -1.0;
    assert!(matches!(
        cfg2.validate().err(),
        Some(InputTrimSpecError::InvalidReferenceLevel(_))
    ));
}

#[test]
fn trim_gain_pad_polarity_and_bypass_math() {
    let mut trim = InputTrimConfig {
        trim_db: -6.0,
        pad: InputPad::Minus10Db,
        polarity_inverted: true,
        bypassed: false,
    };
    assert!((trim.effective_gain_db() - (-16.0)).abs() < 1e-9);
    assert!(trim.effective_linear_gain() < 0.0);

    trim.bypassed = true;
    assert!((trim.effective_gain_db() - 0.0).abs() < 1e-9);
    assert!((trim.effective_linear_gain() - 1.0).abs() < 1e-9);
}

#[test]
fn auto_trim_aligns_to_reference_and_respects_peak_ceiling() {
    let cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::AnalogZeroVuMinus18Dbfs);
    let ch_normal = sample_channel("vocal", -24.0, -10.0, 0.0);
    let act = compute_recommended_trim(&ch_normal, &cfg);
    assert!(!act.peak_limited);
    assert!((act.recommended_trim_db - 6.0).abs() < 1e-6);
    assert_eq!(act.resulting_status, GainStageStatus::Optimal);

    let ch_dynamic = sample_channel("snare", -24.0, -2.0, 0.0);
    let act_dyn = compute_recommended_trim(&ch_dynamic, &cfg);
    assert!(act_dyn.peak_limited);
    assert!((act_dyn.recommended_trim_db - 1.0).abs() < 1e-6);
}

#[test]
fn auto_trim_respects_max_step_limit() {
    let mut cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::K20System);
    cfg.max_auto_step_db = 4.0;
    let ch = sample_channel("ambient", -38.0, -24.0, 0.0);
    let act = compute_recommended_trim(&ch, &cfg);
    assert!(act.step_limited);
    assert!((act.recommended_trim_db - 4.0).abs() < 1e-6);
}

#[test]
fn registry_lock_protects_channel_and_skips_in_plan() {
    let cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::K14System);
    let mut reg = match MixerInputTrimRegistry::new(cfg, 4) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };
    assert!(
        reg.register_channel(sample_channel("kick", -18.0, -6.0, 0.0))
            .is_ok()
    );
    assert!(
        reg.register_channel(sample_channel("bass", -20.0, -8.0, 0.0))
            .is_ok()
    );
    assert!(reg.set_channel_lock("kick", true).is_ok());

    let err = reg.set_input_trim("kick", -3.0).err();
    assert!(matches!(err, Some(InputTrimSpecError::ChannelLocked(_))));

    let plan = reg.build_auto_trim_plan();
    assert!(plan.skipped_locked.contains("kick"));
    assert!(plan.actions.contains_key("bass"));
    assert_eq!(reg.apply_auto_trim_plan(&plan).ok(), Some(1));
    assert!(reg.audit_log().len() <= 4);
}

#[test]
fn bus_summary_computes_uncorrelated_and_coherent_sums() {
    let cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::AnalogZeroVuMinus18Dbfs);
    let mut reg = match MixerInputTrimRegistry::with_default_audit(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            return;
        }
    };
    assert!(
        reg.register_channel(sample_channel("ch_a", -18.0, -6.0, 0.0))
            .is_ok()
    );
    assert!(
        reg.register_channel(sample_channel("ch_b", -18.0, -6.0, 0.0))
            .is_ok()
    );
    let summary = reg.summarize_bus();
    assert_eq!(summary.channel_count, 2);
    assert_eq!(summary.optimal_count, 2);
    assert!((summary.uncorrelated_rms_sum_dbfs - (-18.0 + 3.0103)).abs() < 0.01);
    assert!((summary.coherent_peak_sum_dbfs - (-6.0 + 6.0206)).abs() < 0.01);
    assert!(reg.verify_invariants().is_ok());
    assert_ne!(summary.fingerprint, 0);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = InputTrimSpecError::ChannelLocked("ch1".to_string());
    assert!(err.to_string().contains("已锁定"));
    let err2 = InputTrimSpecError::InvalidAuditCapacity;
    assert!(err2.to_string().contains("审计日志容量"));
    let err3 = InputTrimSpecError::NonFiniteValue {
        field: "trim_db".to_string(),
    };
    assert!(err3.to_string().contains("非有限数值"));
}

#[test]
fn status_classification_covers_all_variants() {
    let cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::AnalogZeroVuMinus18Dbfs);
    assert_eq!(
        sample_channel("c1", -18.0, -8.0, 0.0).evaluate_status(&cfg),
        GainStageStatus::Optimal
    );
    assert_eq!(
        sample_channel("c2", -25.0, -10.0, 0.0).evaluate_status(&cfg),
        GainStageStatus::BelowReferenceFloor
    );
    assert_eq!(
        sample_channel("c3", -18.0, -2.5, 0.0).evaluate_status(&cfg),
        GainStageStatus::HeadroomWarning
    );
    assert_eq!(
        sample_channel("c4", -18.0, -0.5, 0.0).evaluate_status(&cfg),
        GainStageStatus::TruePeakExceeded
    );
    assert_eq!(
        sample_channel("c5", -18.0, 0.2, 0.0).evaluate_status(&cfg),
        GainStageStatus::Clipped
    );
}
