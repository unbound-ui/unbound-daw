use super::*;

fn sample_measure(number: usize, notes: usize) -> MeasureInput {
    MeasureInput {
        measure_number: number,
        note_events: notes,
        accidental_count: 0,
        lyric_syllables: 0,
        has_signature_change: false,
        has_rehearsal_mark: false,
        has_double_bar: false,
        has_tempo_change: false,
        is_full_measure_rest: false,
        elastic_weight: 1.0,
        break_lock: BreakLockKind::None,
    }
}

fn sample_rest(number: usize) -> MeasureInput {
    MeasureInput {
        is_full_measure_rest: true,
        ..sample_measure(number, 0)
    }
}

#[test]
fn geometry_default_validation_passes() {
    let geo = PageGeometrySpec::a4_portrait_default();
    assert!(geo.validate().is_ok());
    assert!(geo.printable_width_mm() > 170.0);
    assert!(geo.printable_height_mm() > 240.0);
    assert!(geo.max_systems_per_page() >= 6);
}

#[test]
fn geometry_rejects_invalid_paper_and_margins() {
    let mut geo = PageGeometrySpec::a4_portrait_default();
    geo.paper_width_mm = 50.0;
    let err = geo.validate().err();
    assert!(matches!(
        err,
        Some(PageBreakSpecError::InvalidPaperSize { .. })
    ));

    let mut geo2 = PageGeometrySpec::a4_portrait_default();
    geo2.margin_top_mm = 2.0;
    let err2 = geo2.validate().err();
    assert!(matches!(
        err2,
        Some(PageBreakSpecError::InvalidMargin { .. })
    ));

    let mut geo3 = PageGeometrySpec::a4_portrait_default();
    geo3.min_staff_gap_mm = 18.0;
    geo3.max_staff_gap_mm = 10.0;
    let err3 = geo3.validate().err();
    assert!(matches!(
        err3,
        Some(PageBreakSpecError::InvalidSpacingBounds { .. })
    ));

    let mut geo4 = PageGeometrySpec::a4_portrait_default();
    geo4.staves_per_system = 0;
    let err4 = geo4.validate().err();
    assert!(matches!(
        err4,
        Some(PageBreakSpecError::InvalidStavesPerSystem { .. })
    ));
}

#[test]
fn measure_ideal_width_scales_with_density_and_weight() {
    let mut m = sample_measure(1, 4);
    m.accidental_count = 2;
    m.lyric_syllables = 3;
    m.has_signature_change = true;
    m.elastic_weight = 1.25;

    let width = compute_measure_ideal_width(&m, 24.0);
    assert!(width.is_ok());
    let val = width.unwrap_or(0.0);
    assert!(val > 55.0 && val < 70.0);

    let mut bad = sample_measure(2, 1);
    bad.elastic_weight = 0.1;
    let err = compute_measure_ideal_width(&bad, 24.0).err();
    assert!(matches!(
        err,
        Some(PageBreakSpecError::InvalidElasticWeight { .. })
    ));
}

#[test]
fn multi_rest_merges_and_respects_split_rules() {
    let config = LayoutRuleConfig::default_spec();
    let mut measures = vec![
        sample_rest(1),
        sample_rest(2),
        sample_rest(3),
        sample_rest(4),
        sample_rest(5),
        sample_rest(6),
    ];
    measures[3].has_rehearsal_mark = true;

    let locks = validate_break_locks(&measures, &[]).unwrap_or_default();
    let built = build_layout_entries(&measures, &locks, &config);
    assert!(built.is_ok());
    let (entries, blocks) = built.unwrap_or((Vec::new(), 0));
    assert_eq!(blocks, 2);
    assert_eq!(entries.len(), 2);
    assert!(matches!(
        entries[0],
        LayoutEntry::MultiRestBlock {
            start_measure: 1,
            end_measure: 3,
            bar_count: 3,
            ..
        }
    ));
    assert!(matches!(
        entries[1],
        LayoutEntry::MultiRestBlock {
            start_measure: 4,
            end_measure: 6,
            bar_count: 3,
            ..
        }
    ));
}

#[test]
fn forced_system_and_page_breaks_work() {
    let config = LayoutRuleConfig::default_spec();
    let measures: Vec<MeasureInput> = (1..=6).map(|n| sample_measure(n, 4)).collect();
    let overrides = vec![
        BreakLockOverride {
            measure_number: 2,
            kind: BreakLockKind::ForceSystemBreak,
        },
        BreakLockOverride {
            measure_number: 4,
            kind: BreakLockKind::ForcePageBreak,
        },
    ];

    let plan = plan_score_pagination(&measures, &overrides, &config);
    assert!(plan.is_ok());
    let p = plan.unwrap_or(ScorePaginationPlan {
        pages: Vec::new(),
        total_measures: 0,
        total_multi_rest_blocks: 0,
        total_systems: 0,
        max_stretch_ratio: 0.0,
        warnings: Vec::new(),
    });
    assert_eq!(p.pages.len(), 2);
    assert_eq!(p.total_systems, 3);
    assert!(p.pages[0].systems[0].forced_break_after);
    assert!(p.pages[0].systems[1].forced_page_break_after);
    assert!(!p.warnings.iter().any(|w| w.is_empty()));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let samples = [
        PageBreakSpecError::EmptyMeasureSequence,
        PageBreakSpecError::InvalidBaseWidth { width_mm: 2.0 },
        PageBreakSpecError::InvalidMultiRestPolicy {
            min_bars: 1,
            max_bars: 8,
        },
        PageBreakSpecError::InvalidSystemFillRatio { ratio: 0.2 },
        PageBreakSpecError::InvalidBreakLockTarget { measure_number: 99 },
        PageBreakSpecError::ConflictingBreakLock { measure_number: 3 },
        PageBreakSpecError::SystemOverflow {
            measure_number: 1,
            required_mm: 200.0,
            available_mm: 178.0,
        },
    ];
    for err in samples {
        let text = err.to_string();
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn break_lock_validation_catches_duplicates_and_conflicts() {
    let dup = vec![sample_measure(1, 2), sample_measure(1, 2)];
    assert!(matches!(
        validate_break_locks(&dup, &[]).err(),
        Some(PageBreakSpecError::DuplicateMeasureNumber { .. })
    ));

    let mut m = vec![sample_measure(1, 2), sample_measure(2, 2)];
    m[0].break_lock = BreakLockKind::ForceSystemBreak;
    let ov = vec![BreakLockOverride {
        measure_number: 1,
        kind: BreakLockKind::ForcePageBreak,
    }];
    assert!(matches!(
        validate_break_locks(&m, &ov).err(),
        Some(PageBreakSpecError::ConflictingBreakLock { .. })
    ));
}
