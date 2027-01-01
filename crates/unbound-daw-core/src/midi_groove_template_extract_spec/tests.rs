use super::{
    ExtractQuantizeGrid, ExtractedGrooveTemplate, GrooveExtractError, GrooveQuantizeBlend,
    GrooveSourceNote, GrooveTemplateExtractConfig, TimingAggregateMode, VelocityPoolStrategy,
    authoritative_ppq, blend_groove_batch, blend_groove_note, deterministic_unit_signed,
    extract_groove_template, max_timing_offset_ticks, normalize_legacy_tick, splitmix64,
    validate_extracted_template,
};

fn sample_note(id: u64, onset: u64, duration: u64, velocity: u8, weight: u16) -> GrooveSourceNote {
    GrooveSourceNote {
        note_id: id,
        onset_tick: onset,
        duration_ticks: duration,
        velocity,
        source_weight: weight,
    }
}

#[test]
fn grid_step_ticks_and_labels_cover_all_ten_grids() {
    assert_eq!(authoritative_ppq(), 960);
    assert_eq!(max_timing_offset_ticks(), 480);

    let cases = [
        (ExtractQuantizeGrid::Quarter, 960, false, "四分音符"),
        (ExtractQuantizeGrid::QuarterTriplet, 640, true, "四分三连音"),
        (ExtractQuantizeGrid::Eighth, 480, false, "八分音符"),
        (ExtractQuantizeGrid::EighthTriplet, 320, true, "八分三连音"),
        (ExtractQuantizeGrid::Sixteenth, 240, false, "十六分音符"),
        (
            ExtractQuantizeGrid::SixteenthTriplet,
            160,
            true,
            "十六分三连音",
        ),
        (
            ExtractQuantizeGrid::ThirtySecond,
            120,
            false,
            "三十二分音符",
        ),
        (
            ExtractQuantizeGrid::ThirtySecondTriplet,
            80,
            true,
            "三十二分三连音",
        ),
        (ExtractQuantizeGrid::SixtyFourth, 60, false, "六十四分音符"),
        (
            ExtractQuantizeGrid::SixtyFourthTriplet,
            40,
            true,
            "六十四分三连音",
        ),
    ];

    for (grid, ticks, triplet, name) in cases {
        assert_eq!(grid.step_ticks(), ticks);
        assert_eq!(grid.is_triplet(), triplet);
        assert_eq!(grid.display_name(), name);
    }
}

#[test]
fn legacy_ppq_normalization_rounds_accurately_and_rejects_invalid() {
    assert_eq!(normalize_legacy_tick(240, 480), Ok(480));
    assert_eq!(normalize_legacy_tick(-120, 480), Ok(-240));
    assert_eq!(normalize_legacy_tick(1, 3), Ok(320));
    assert_eq!(normalize_legacy_tick(960, 960), Ok(960));
    assert_eq!(
        normalize_legacy_tick(10, 0),
        Err(GrooveExtractError::UnsupportedLegacyPpq { actual: 0 })
    );
    assert_eq!(
        normalize_legacy_tick(10, 9601),
        Err(GrooveExtractError::UnsupportedLegacyPpq { actual: 9601 })
    );
    assert_eq!(
        normalize_legacy_tick(i64::MAX, 1),
        Err(GrooveExtractError::LegacyTickOverflow {
            raw_tick: i64::MAX,
            source_ppq: 1,
        })
    );
}

#[test]
fn extract_template_computes_weighted_pool_and_discards_outliers() {
    let notes = vec![
        sample_note(1, 0, 240, 100, 1),
        sample_note(2, 260, 240, 120, 3),
        sample_note(3, 250, 240, 80, 1),
        sample_note(4, 595, 240, 90, 1),
    ];
    let config = GrooveTemplateExtractConfig {
        grid: ExtractQuantizeGrid::Sixteenth,
        step_count: 4,
        timing_mode: TimingAggregateMode::WeightedMean,
        velocity_strategy: VelocityPoolStrategy::WeightedMean,
        reference_velocity: 100,
        reference_duration_ticks: 240,
        timing_capture_limit_ticks: 60,
        min_step_weight: 0.0,
    };

    let template = match extract_groove_template(&notes, &config) {
        Ok(value) => value,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(template.ppq, 960);
    assert_eq!(template.total_source_notes, 4);
    assert_eq!(template.matched_notes, 3);
    assert_eq!(template.discarded_outliers, 1);
    assert_eq!(template.occupied_step_count(), 2);

    let Some(step1) = template.step_at(1) else {
        panic_free_fail("缺少步进 1");
    };
    assert_eq!(step1.timing_offset_ticks, 18);
    assert_eq!(step1.sample_count, 2);
    assert!((step1.hit_weight - 4.0).abs() < 1e-9);
    assert!((step1.velocity_scale - 1.1).abs() < 1e-9);
    assert!(template.mean_abs_timing_offset_ticks > 10.0);
}

#[test]
fn extract_template_supports_median_and_peak_preserve_and_min_weight_filter() {
    let notes = vec![
        sample_note(1, 244, 180, 60, 1),
        sample_note(2, 260, 300, 100, 1),
        sample_note(3, 250, 240, 80, 1),
        sample_note(4, 240 + 480, 240, 90, 1),
    ];
    let config = GrooveTemplateExtractConfig {
        grid: ExtractQuantizeGrid::Sixteenth,
        step_count: 4,
        timing_mode: TimingAggregateMode::ClampedMedian,
        velocity_strategy: VelocityPoolStrategy::PeakPreserve,
        reference_velocity: 100,
        reference_duration_ticks: 240,
        timing_capture_limit_ticks: 100,
        min_step_weight: 2.0,
    };

    let template = match extract_groove_template(&notes, &config) {
        Ok(value) => value,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(template.occupied_step_count(), 1);
    let Some(step1) = template.step_at(1) else {
        panic_free_fail("缺少步进 1");
    };
    assert_eq!(step1.timing_offset_ticks, 10);
    assert!((step1.velocity_scale - 1.0).abs() < 1e-9);
    let Some(step3) = template.step_at(3) else {
        panic_free_fail("缺少步进 3");
    };
    assert_eq!(step3.sample_count, 0);

    let median_config = GrooveTemplateExtractConfig {
        velocity_strategy: VelocityPoolStrategy::Median,
        ..config
    };
    let median_tpl = match extract_groove_template(&notes[..2], &median_config) {
        Ok(value) => value,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let Some(median_step1) = median_tpl.step_at(1) else {
        panic_free_fail("缺少步进 1");
    };
    assert_eq!(median_step1.timing_offset_ticks, 12);
    assert!((median_step1.velocity_scale - 0.8).abs() < 1e-9);
}

#[test]
fn blend_groove_note_and_batch_are_deterministic_and_non_destructive() {
    let source = vec![
        sample_note(10, 12, 240, 100, 1),
        sample_note(11, 255, 240, 90, 1),
    ];
    let config = GrooveTemplateExtractConfig::default();
    let template = match extract_groove_template(&source, &config) {
        Ok(value) => value,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let blend = GrooveQuantizeBlend {
        quantize_strength: 1.0,
        timing_strength: 0.5,
        velocity_strength: 0.5,
        duration_strength: 0.5,
        humanize_ticks: 6,
        humanize_velocity: 4,
        seed: 20270101,
    };

    let run_a = match blend_groove_batch(&source, &template, &blend) {
        Ok(value) => value,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let run_b = match blend_groove_batch(&source, &template, &blend) {
        Ok(value) => value,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(run_a, run_b);
    assert_eq!(run_a.len(), 2);
    assert_eq!(run_a[0].original_onset_tick, 12);
    assert_eq!(run_a[0].original_duration_ticks, 240);
    assert_eq!(run_a[0].original_velocity, 100);
    assert_eq!(run_a[1].step_index, 1);
    assert!(run_a[1].applied_velocity >= 1 && run_a[1].applied_velocity <= 127);
    assert!(run_a[1].applied_duration_ticks >= 1);

    let single = match blend_groove_note(&source[0], &template, &blend) {
        Ok(value) => value,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(single, run_a[0]);
    assert_eq!(splitmix64(1), splitmix64(1));
    let unit = deterministic_unit_signed(42, 7, 3, 0x11);
    assert!((-1.0..=1.0).contains(&unit));
}

#[test]
fn validation_and_chinese_error_messages_cover_all_error_variants() {
    let default_tpl = ExtractedGrooveTemplate {
        ppq: 960,
        grid: ExtractQuantizeGrid::Sixteenth,
        step_count: 1,
        steps: vec![super::GrooveOffsetStep {
            step_index: 0,
            timing_offset_ticks: 0,
            velocity_scale: 1.0,
            duration_scale: 1.0,
            sample_count: 0,
            hit_weight: 0.0,
        }],
        total_source_notes: 0,
        matched_notes: 0,
        discarded_outliers: 0,
        mean_abs_timing_offset_ticks: 0.0,
    };
    assert_eq!(validate_extracted_template(&default_tpl), Ok(()));
    assert_eq!(
        extract_groove_template(&[], &GrooveTemplateExtractConfig::default()),
        Err(GrooveExtractError::EmptySourceNotes)
    );
    assert_eq!(
        extract_groove_template(
            &vec![sample_note(1, 0, 240, 100, 1); 8193],
            &GrooveTemplateExtractConfig::default(),
        ),
        Err(GrooveExtractError::TooManySourceNotes {
            count: 8193,
            max_allowed: 8192,
        })
    );

    let bad_cfg = GrooveTemplateExtractConfig {
        step_count: 0,
        ..GrooveTemplateExtractConfig::default()
    };
    assert!(bad_cfg.validate().is_err());

    let bad_vel_cfg = GrooveTemplateExtractConfig {
        reference_velocity: 0,
        ..GrooveTemplateExtractConfig::default()
    };
    assert!(bad_vel_cfg.validate().is_err());

    let bad_dur_cfg = GrooveTemplateExtractConfig {
        reference_duration_ticks: 0,
        ..GrooveTemplateExtractConfig::default()
    };
    assert!(bad_dur_cfg.validate().is_err());

    let bad_limit_cfg = GrooveTemplateExtractConfig {
        timing_capture_limit_ticks: 200,
        ..GrooveTemplateExtractConfig::default()
    };
    assert!(bad_limit_cfg.validate().is_err());

    let bad_weight_cfg = GrooveTemplateExtractConfig {
        min_step_weight: -1.0,
        ..GrooveTemplateExtractConfig::default()
    };
    assert!(bad_weight_cfg.validate().is_err());

    let bad_blend = GrooveQuantizeBlend {
        quantize_strength: 1.5,
        ..GrooveQuantizeBlend::default()
    };
    assert!(bad_blend.validate().is_err());

    let bad_human_t = GrooveQuantizeBlend {
        humanize_ticks: 121,
        ..GrooveQuantizeBlend::default()
    };
    assert!(bad_human_t.validate().is_err());

    let bad_human_v = GrooveQuantizeBlend {
        humanize_velocity: 41,
        ..GrooveQuantizeBlend::default()
    };
    assert!(bad_human_v.validate().is_err());

    let errors = vec![
        GrooveExtractError::EmptySourceNotes,
        GrooveExtractError::TooManySourceNotes {
            count: 10,
            max_allowed: 8,
        },
        GrooveExtractError::UnsupportedLegacyPpq { actual: 0 },
        GrooveExtractError::LegacyTickOverflow {
            raw_tick: 1,
            source_ppq: 1,
        },
        GrooveExtractError::InvalidStepCount {
            steps: 0,
            min: 1,
            max: 64,
        },
        GrooveExtractError::InvalidReferenceVelocity { velocity: 0 },
        GrooveExtractError::InvalidReferenceDuration { duration_ticks: 0 },
        GrooveExtractError::TimingLimitOutOfRange {
            limit_ticks: 200,
            max_ticks: 120,
        },
        GrooveExtractError::InvalidMinStepWeight { detail: "无效" },
        GrooveExtractError::InvalidBlendStrength {
            field: "量化强度",
            detail: "越界",
        },
        GrooveExtractError::InvalidHumanizeRange {
            field: "人性化时序抖动",
            actual: 121,
            max: 120,
        },
        GrooveExtractError::InvalidTemplatePpq {
            actual: 480,
            expected: 960,
        },
        GrooveExtractError::InvalidTemplateStepLength {
            actual: 2,
            expected: 4,
        },
        GrooveExtractError::NoteVelocityOutOfRange {
            note_id: 1,
            velocity: 0,
        },
        GrooveExtractError::NoteDurationZero { note_id: 1 },
        GrooveExtractError::TimingOffsetOutOfRange {
            step_index: 0,
            offset_ticks: 500,
            limit_ticks: 480,
        },
        GrooveExtractError::ScaleOutOfRange {
            step_index: 0,
            field: "力度缩放系数",
        },
        GrooveExtractError::NonFiniteWeight {
            step_index: 0,
            field: "命中权重",
        },
    ];

    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

fn panic_free_fail(message: &str) -> ! {
    assert!(false, "{message}");
    std::process::abort()
}
