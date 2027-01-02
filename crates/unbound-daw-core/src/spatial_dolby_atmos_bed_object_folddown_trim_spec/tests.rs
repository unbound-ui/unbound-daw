use super::{
    AtmosChannelId, AtmosNodeCategory, AtmosSourceLayout, FolddownTargetLayout, FolddownTrimError,
    PhaseCorrelationInput, PhaseWarningSeverity, RenderFolddownMode, TargetChannelId,
    build_folddown_matrix, db_to_linear, default_metadata, evaluate_energy_conservation,
    evaluate_phase_warnings, folddown_samples, linear_to_db, validate_and_summarize,
    validate_metadata,
};
use std::collections::BTreeMap;

#[test]
fn db_and_linear_roundtrip() -> Result<(), FolddownTrimError> {
    let linear = db_to_linear(-6.0)?;
    assert!((linear - 0.5011872336).abs() < 1e-6);
    let db = linear_to_db(linear)?;
    assert!((db + 6.0).abs() < 1e-6);
    assert!(db_to_linear(f64::NAN).is_err());
    assert!(linear_to_db(0.0).is_err());
    Ok(())
}

#[test]
fn metadata_validation_catches_invalid_ranges() {
    let mut meta = default_metadata(
        AtmosSourceLayout::Bed714,
        FolddownTargetLayout::StereoLoRo,
        RenderFolddownMode::Standard,
        AtmosNodeCategory::Bed,
    );
    meta.trim.height_trim_db = -30.0;
    assert!(matches!(
        validate_metadata(&meta),
        Err(FolddownTrimError::InvalidTrimRange { .. })
    ));

    let mut meta2 = default_metadata(
        AtmosSourceLayout::Bed714,
        FolddownTargetLayout::Surround512,
        RenderFolddownMode::ProLogicIIx,
        AtmosNodeCategory::Bed,
    );
    assert!(matches!(
        validate_metadata(&meta2),
        Err(FolddownTrimError::UnsupportedModeForTarget { .. })
    ));
    meta2.mode = RenderFolddownMode::Standard;
    meta2.phase_critical_threshold = 0.5;
    meta2.phase_warning_threshold = 0.1;
    assert!(matches!(
        validate_metadata(&meta2),
        Err(FolddownTrimError::InvalidPhaseThresholdOrder { .. })
    ));
}

#[test]
fn all_valid_layouts_build_and_conserve_energy_with_auto_balance() -> Result<(), FolddownTrimError>
{
    let sources = [AtmosSourceLayout::Bed714, AtmosSourceLayout::Bed712];
    let targets = [
        FolddownTargetLayout::Surround512,
        FolddownTargetLayout::Surround51,
        FolddownTargetLayout::StereoLoRo,
        FolddownTargetLayout::StereoLtRt,
    ];
    let modes = [
        RenderFolddownMode::Direct,
        RenderFolddownMode::Standard,
        RenderFolddownMode::ProLogicIIx,
    ];

    for source in sources {
        for target in targets {
            for mode in modes {
                if mode == RenderFolddownMode::ProLogicIIx
                    && target == FolddownTargetLayout::Surround512
                {
                    continue;
                }
                let mut meta = default_metadata(source, target, mode, AtmosNodeCategory::Bed);
                meta.trim.auto_balance_enabled = true;
                let matrix = build_folddown_matrix(&meta)?;
                let report = evaluate_energy_conservation(&matrix)?;
                assert!(report.all_channels_conserved);
                assert!(report.max_channel_delta_db < 1e-6);
            }
        }
    }
    Ok(())
}

#[test]
fn independent_trim_without_auto_balance_shifts_energy() -> Result<(), FolddownTrimError> {
    let mut meta = default_metadata(
        AtmosSourceLayout::Bed714,
        FolddownTargetLayout::Surround512,
        RenderFolddownMode::Direct,
        AtmosNodeCategory::Object,
    );
    meta.trim.auto_balance_enabled = false;
    meta.trim.height_trim_db = -6.0;
    meta.trim.surround_trim_db = -3.0;
    meta.trim.object_diffuse_weight = 0.0;

    let matrix = build_folddown_matrix(&meta)?;
    let report = evaluate_energy_conservation(&matrix)?;
    assert!(!report.all_channels_conserved);
    let ltf = match report.per_channel.get(&AtmosChannelId::Ltf) {
        Some(v) => v,
        None => return Err(FolddownTrimError::EmptyMatrix),
    };
    assert!((ltf.delta_db + 6.0).abs() < 1e-4);
    let ls = match report.per_channel.get(&AtmosChannelId::Ls) {
        Some(v) => v,
        None => return Err(FolddownTrimError::EmptyMatrix),
    };
    assert!((ls.delta_db + 3.0).abs() < 1e-4);
    Ok(())
}

#[test]
fn ltrt_pro_logic_phase_warning_detects_collapse() -> Result<(), FolddownTrimError> {
    let meta = default_metadata(
        AtmosSourceLayout::Bed714,
        FolddownTargetLayout::StereoLtRt,
        RenderFolddownMode::ProLogicIIx,
        AtmosNodeCategory::Bed,
    );
    let matrix = build_folddown_matrix(&meta)?;
    let inputs = [
        PhaseCorrelationInput {
            source_a: AtmosChannelId::L,
            source_b: AtmosChannelId::Ls,
            correlation: 0.9,
        },
        PhaseCorrelationInput {
            source_a: AtmosChannelId::Ls,
            source_b: AtmosChannelId::Rs,
            correlation: 0.85,
        },
    ];
    let warnings = evaluate_phase_warnings(&matrix, &inputs)?;
    assert!(!warnings.is_empty());
    let has_critical = warnings
        .iter()
        .any(|w| w.severity == PhaseWarningSeverity::Critical);
    assert!(has_critical);
    let has_lt = warnings.iter().any(|w| w.target == TargetChannelId::Lt);
    assert!(has_lt);
    Ok(())
}

#[test]
fn folddown_samples_and_missing_channel_error() -> Result<(), FolddownTrimError> {
    let meta = default_metadata(
        AtmosSourceLayout::Bed714,
        FolddownTargetLayout::StereoLoRo,
        RenderFolddownMode::Standard,
        AtmosNodeCategory::Bed,
    );
    let summary = validate_and_summarize(&meta, &[])?;
    assert!(summary.energy_report.all_channels_conserved);

    let mut frame = BTreeMap::new();
    for &ch in AtmosSourceLayout::Bed714.channels() {
        frame.insert(ch, if ch == AtmosChannelId::L { 1.0 } else { 0.0 });
    }
    let out = folddown_samples(&summary.matrix, &frame)?;
    let l_val = match out.get(&TargetChannelId::L) {
        Some(v) => *v,
        None => return Err(FolddownTrimError::EmptyMatrix),
    };
    let r_val = match out.get(&TargetChannelId::R) {
        Some(v) => *v,
        None => return Err(FolddownTrimError::EmptyMatrix),
    };
    assert!((l_val - 1.0).abs() < 1e-6);
    assert!(r_val.abs() < 1e-6);

    frame.remove(&AtmosChannelId::L);
    assert!(matches!(
        folddown_samples(&summary.matrix, &frame),
        Err(FolddownTrimError::MissingInputChannel(AtmosChannelId::L))
    ));
    Ok(())
}

#[test]
fn chinese_error_messages_are_present() {
    let err = FolddownTrimError::MissingInputChannel(AtmosChannelId::Ltf);
    let msg = err.to_string();
    assert!(msg.contains("左前上方"));
    assert!(msg.contains("缺少"));
}
