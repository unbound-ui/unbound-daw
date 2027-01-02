use super::*;

fn sample_entry(
    id: u64,
    measure: u32,
    tick: u64,
    figures: Vec<FiguredBassFigure>,
) -> FiguredBassStackEntry {
    FiguredBassStackEntry {
        id,
        measure,
        tick,
        bass_midi_note: 48,
        lowest_y_staff_spaces: 4.5,
        figures,
        extender_end_tick: None,
        tasto_solo: false,
        lyrics_bottom_sp: None,
    }
}

#[test]
fn validate_default_config_succeeds() {
    let config = FiguredBassStackConfig::default();
    assert_eq!(FiguredBassStackEngine::validate_config(&config), Ok(()));
}

#[test]
fn validate_config_rejects_invalid_values() {
    let mut bad_height = FiguredBassStackConfig::default();
    bad_height.digit_height_sp = 0.0;
    assert!(FiguredBassStackEngine::validate_config(&bad_height).is_err());

    let mut bad_rows = FiguredBassStackConfig::default();
    bad_rows.max_stack_rows = 0;
    assert!(FiguredBassStackEngine::validate_config(&bad_rows).is_err());

    let mut bad_nan = FiguredBassStackConfig::default();
    bad_nan.row_gap_sp = f64::NAN;
    assert!(matches!(
        FiguredBassStackEngine::validate_config(&bad_nan),
        Err(FiguredBassStackError::NonFiniteMetric { .. })
    ));

    let mut bad_staff = FiguredBassStackConfig::default();
    bad_staff.staff_bottom_y_sp = bad_staff.staff_top_y_sp;
    assert!(matches!(
        FiguredBassStackEngine::validate_config(&bad_staff),
        Err(FiguredBassStackError::InvalidConfig { .. })
    ));
}

#[test]
fn sort_figures_orders_correctly() {
    let figs = vec![
        FiguredBassFigure::from_interval(4),
        FiguredBassFigure::standalone_accidental(FiguredBassAccidental::Sharp),
        FiguredBassFigure::from_interval(6),
    ];

    let desc =
        FiguredBassStackEngine::sort_figures(&figs, FiguredBassStackSortOrder::DescendingNumeric);
    assert_eq!(desc[0].interval, Some(6));
    assert_eq!(desc[1].interval, Some(4));
    assert_eq!(desc[2].interval, None);

    let asc =
        FiguredBassStackEngine::sort_figures(&figs, FiguredBassStackSortOrder::AscendingNumeric);
    assert_eq!(asc[0].interval, Some(4));
    assert_eq!(asc[1].interval, Some(6));
    assert_eq!(asc[2].interval, None);

    let keep =
        FiguredBassStackEngine::sort_figures(&figs, FiguredBassStackSortOrder::PreserveInput);
    assert_eq!(keep, figs);
}

#[test]
fn format_figure_text_handles_accidentals_and_wrappers() {
    let f1 =
        FiguredBassFigure::from_interval(6).with_accidental(FiguredBassAccidental::Sharp, true);
    assert_eq!(FiguredBassStackEngine::format_figure_text(&f1), "♯6");

    let mut f2 = FiguredBassFigure::from_interval(4)
        .with_accidental(FiguredBassAccidental::SlashRaised, false);
    f2.parenthesized = true;
    assert_eq!(FiguredBassStackEngine::format_figure_text(&f2), "(4/)");

    let mut f3 = FiguredBassFigure::standalone_accidental(FiguredBassAccidental::Natural);
    f3.bracketed = true;
    assert_eq!(FiguredBassStackEngine::format_figure_text(&f3), "[♮]");

    let mut custom = FiguredBassFigure::from_interval(3);
    custom.display_label = "t.s.".to_owned();
    assert_eq!(FiguredBassStackEngine::format_figure_text(&custom), "t.s.");
}

#[test]
fn inversion_recognition_identifies_common_chords() {
    let six = vec![FiguredBassFigure::from_interval(6)];
    assert_eq!(
        FiguredBassStackEngine::is_standard_inversion(&six),
        Some("第一转位六和弦")
    );

    let six_four = vec![
        FiguredBassFigure::from_interval(6),
        FiguredBassFigure::from_interval(4),
    ];
    assert_eq!(
        FiguredBassStackEngine::is_standard_inversion(&six_four),
        Some("第二转位四六和弦")
    );

    let four_two = vec![
        FiguredBassFigure::from_interval(4),
        FiguredBassFigure::from_interval(2),
    ];
    assert_eq!(
        FiguredBassStackEngine::is_standard_inversion(&four_two),
        Some("第三转位二和弦")
    );

    let exotic = vec![
        FiguredBassFigure::from_interval(11),
        FiguredBassFigure::from_interval(2),
    ];
    assert_eq!(FiguredBassStackEngine::is_standard_inversion(&exotic), None);
}

#[test]
fn compute_stack_layout_handles_alignment_histograms_and_extenders() {
    let config = FiguredBassStackConfig::default();
    let entries = vec![
        sample_entry(
            1,
            1,
            0,
            vec![
                FiguredBassFigure::from_interval(6)
                    .with_extender(480, FiguredBassExtenderKind::HorizontalLine),
                FiguredBassFigure::from_interval(4)
                    .with_accidental(FiguredBassAccidental::Sharp, true),
            ],
        ),
        sample_entry(
            2,
            1,
            960,
            vec![
                FiguredBassFigure::from_interval(7),
                FiguredBassFigure::from_interval(5),
                FiguredBassFigure::from_interval(3)
                    .with_accidental(FiguredBassAccidental::Natural, true),
            ],
        ),
    ];

    let report = match FiguredBassStackEngine::compute_stack_layout(&entries, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    assert_eq!(report.layouts.len(), 2);
    assert_eq!(report.extenders.len(), 1);
    assert_eq!(report.extenders[0].end_tick, 480);
    assert_eq!(report.by_measure.get(&1), Some(&vec![1, 2]));
    assert_eq!(report.interval_histogram.get(&6), Some(&1));
    assert_eq!(report.interval_histogram.get(&7), Some(&1));
    assert_eq!(
        report
            .accidental_histogram
            .get(&FiguredBassAccidental::Sharp),
        Some(&1)
    );
    assert_eq!(
        report
            .accidental_histogram
            .get(&FiguredBassAccidental::Natural),
        Some(&1)
    );
    assert!(report.collisions.is_empty());

    let heights = FiguredBassStackEngine::compute_measure_heights(&report);
    let h1 = match heights.get(&1) {
        Some(v) => *v,
        None => 0.0,
    };
    assert!(h1 > config.digit_height_sp * 3.0);
}

#[test]
fn compute_stack_layout_detects_horizontal_overlap_and_row_limit() {
    let config = FiguredBassStackConfig {
        max_stack_rows: 2,
        min_horizontal_gap_sp: 1.0,
        ..FiguredBassStackConfig::default()
    };
    let entries = vec![
        sample_entry(
            10,
            2,
            0,
            vec![
                FiguredBassFigure::from_interval(9),
                FiguredBassFigure::from_interval(7),
                FiguredBassFigure::from_interval(5),
            ],
        ),
        sample_entry(11, 2, 120, vec![FiguredBassFigure::from_interval(6)]),
    ];

    let report = match FiguredBassStackEngine::compute_stack_layout(&entries, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    let has_row_limit = report
        .collisions
        .iter()
        .any(|c| c.kind == FiguredBassCollisionKind::RowLimitExceeded);
    let has_overlap = report
        .collisions
        .iter()
        .any(|c| c.kind == FiguredBassCollisionKind::HorizontalOverlap);
    assert!(has_row_limit);
    assert!(has_overlap);
}

#[test]
fn compute_stack_layout_handles_tasto_solo_and_lyrics_floor() {
    let config = FiguredBassStackConfig::default();
    let mut entry = sample_entry(20, 3, 480, vec![]);
    entry.tasto_solo = true;
    entry.lyrics_bottom_sp = Some(8.0);

    let report = match FiguredBassStackEngine::compute_stack_layout(&[entry], &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    assert_eq!(report.layouts[0].rows.len(), 1);
    assert_eq!(report.layouts[0].rows[0].text, "t.s.");
    assert!(report.layouts[0].top_y_sp >= 8.0 + config.lyrics_clearance_sp);
}

#[test]
fn compute_stack_layout_rejects_bad_entries() {
    let config = FiguredBassStackConfig::default();
    assert_eq!(
        FiguredBassStackEngine::compute_stack_layout(&[], &config),
        Err(FiguredBassStackError::EmptyEntries)
    );

    let dup = vec![
        sample_entry(1, 1, 0, vec![FiguredBassFigure::from_interval(6)]),
        sample_entry(1, 1, 240, vec![FiguredBassFigure::from_interval(5)]),
    ];
    assert_eq!(
        FiguredBassStackEngine::compute_stack_layout(&dup, &config),
        Err(FiguredBassStackError::DuplicateEntryId { id: 1 })
    );

    let non_mono = vec![
        sample_entry(1, 1, 480, vec![FiguredBassFigure::from_interval(6)]),
        sample_entry(2, 1, 240, vec![FiguredBassFigure::from_interval(5)]),
    ];
    assert!(matches!(
        FiguredBassStackEngine::compute_stack_layout(&non_mono, &config),
        Err(FiguredBassStackError::NonMonotonicTick { .. })
    ));

    let bad_interval = vec![sample_entry(
        3,
        1,
        0,
        vec![FiguredBassFigure::from_interval(18)],
    )];
    assert!(matches!(
        FiguredBassStackEngine::compute_stack_layout(&bad_interval, &config),
        Err(FiguredBassStackError::InvalidInterval { .. })
    ));

    let mut bad_ext = sample_entry(4, 1, 240, vec![FiguredBassFigure::from_interval(6)]);
    bad_ext.extender_end_tick = Some(240);
    assert!(matches!(
        FiguredBassStackEngine::compute_stack_layout(&[bad_ext], &config),
        Err(FiguredBassStackError::InvalidExtenderRange { .. })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let msg = FiguredBassStackError::EmptyEntries.to_string();
    assert!(msg.contains("不能为空"));
    let msg2 = FiguredBassStackError::DuplicateEntryId { id: 9 }.to_string();
    assert!(msg2.contains("重复"));
}
