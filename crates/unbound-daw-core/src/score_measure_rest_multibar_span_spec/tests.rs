use super::*;

fn full_rest_range(start: u32, end: u32) -> Vec<MeasureRestEntry> {
    (start..=end).map(MeasureRestEntry::full_rest).collect()
}

#[test]
fn merges_basic_contiguous_full_rests() {
    let measures = full_rest_range(1, 8);
    let policy = MultiBarRestPolicy::default();
    let plan = MultiBarRestSpec::build_plan(&measures, &policy);
    assert!(plan.is_ok());
    let Ok(plan) = plan else { return };
    assert_eq!(plan.spans.len(), 1);
    assert_eq!(plan.spans[0].start_measure, 1);
    assert_eq!(plan.spans[0].end_measure, 8);
    assert_eq!(plan.spans[0].bar_count, 8);
    assert_eq!(plan.total_merged_bars, 8);
    assert_eq!(plan.total_unmerged_rest_bars, 0);
    assert_eq!(plan.saved_bar_slots, 7);
    assert!(MultiBarRestSpec::validate_plan(&plan, &measures, &policy).is_ok());
}

#[test]
fn splits_at_rehearsal_mark_and_keeps_label() {
    let mut measures = full_rest_range(1, 8);
    measures[4] = MeasureRestEntry::full_rest(5).with_rehearsal("A");
    let policy = MultiBarRestPolicy::default();
    let plan = MultiBarRestSpec::build_plan(&measures, &policy);
    assert!(plan.is_ok());
    let Ok(plan) = plan else { return };
    assert_eq!(plan.spans.len(), 2);
    assert_eq!(plan.spans[0].start_measure, 1);
    assert_eq!(plan.spans[0].end_measure, 4);
    assert_eq!(plan.spans[0].bar_count, 4);
    assert_eq!(plan.spans[1].start_measure, 5);
    assert_eq!(plan.spans[1].end_measure, 8);
    assert_eq!(plan.spans[1].bar_count, 4);
    assert_eq!(plan.spans[1].leading_rehearsal_label.as_deref(), Some("A"));
    assert_eq!(
        MultiBarRestSpec::format_span_label(&plan.spans[1]),
        "[A] 4 小节休止"
    );
    let markers = MultiBarRestSpec::rehearsal_split_measures(&measures, &policy);
    assert!(markers.contains(&5));
    assert_eq!(markers.len(), 1);
    assert!(MultiBarRestSpec::validate_plan(&plan, &measures, &policy).is_ok());
}

#[test]
fn splits_on_key_time_tempo_and_double_barline() {
    let mut measures = full_rest_range(1, 10);
    measures[2] =
        MeasureRestEntry::full_rest(3).with_break_before(BarBreakKind::KeySignatureChange);
    measures[4] =
        MeasureRestEntry::full_rest(5).with_break_before(BarBreakKind::TimeSignatureChange);
    measures[6] = MeasureRestEntry::full_rest(7).with_break_after(BarBreakKind::DoubleBarline);
    measures[7] = MeasureRestEntry::full_rest(8).with_break_before(BarBreakKind::TempoChange);
    let policy = MultiBarRestPolicy::default();
    let plan = MultiBarRestSpec::build_plan(&measures, &policy);
    assert!(plan.is_ok());
    let Ok(plan) = plan else { return };
    assert_eq!(plan.spans.len(), 4);
    assert_eq!(plan.spans[0].start_measure, 1);
    assert_eq!(plan.spans[0].end_measure, 2);
    assert_eq!(plan.spans[1].start_measure, 3);
    assert_eq!(plan.spans[1].end_measure, 4);
    assert_eq!(plan.spans[2].start_measure, 5);
    assert_eq!(plan.spans[2].end_measure, 7);
    assert_eq!(plan.spans[3].start_measure, 8);
    assert_eq!(plan.spans[3].end_measure, 10);
    assert_eq!(plan.total_merged_bars, 10);
    assert_eq!(plan.total_unmerged_rest_bars, 0);
    assert!(plan.spans.iter().all(|s| s.bar_count >= 2));
    assert!(MultiBarRestSpec::validate_plan(&plan, &measures, &policy).is_ok());
}

#[test]
fn isolates_single_rest_below_minimum_and_disallowed_features() {
    let mut measures = full_rest_range(1, 6);
    measures[1] = MeasureRestEntry::full_rest(2).with_fermata();
    measures[3] = MeasureRestEntry::full_rest(4).with_cue_notes();
    measures[5] = MeasureRestEntry::full_rest(6).with_anacrusis();
    let policy = MultiBarRestPolicy::default();
    let plan = MultiBarRestSpec::build_plan(&measures, &policy);
    assert!(plan.is_ok());
    let Ok(plan) = plan else { return };
    assert!(plan.spans.is_empty());
    assert_eq!(plan.single_rests.len(), 6);
    assert_eq!(plan.total_merged_bars, 0);
    assert_eq!(plan.total_unmerged_rest_bars, 6);
    assert_eq!(plan.saved_bar_slots, 0);
}

#[test]
fn chunks_long_rests_by_max_merge_bars_and_step() {
    let measures = full_rest_range(1, 10);
    let policy = MultiBarRestPolicy {
        max_merge_bars: 8,
        split_even_multiples_only: Some(4),
        ..MultiBarRestPolicy::default()
    };
    let plan = MultiBarRestSpec::build_plan(&measures, &policy);
    assert!(plan.is_ok());
    let Ok(plan) = plan else { return };
    assert_eq!(plan.spans.len(), 3);
    assert_eq!(plan.spans[0].bar_count, 4);
    assert_eq!(plan.spans[1].bar_count, 4);
    assert_eq!(plan.spans[2].bar_count, 2);
    assert_eq!(plan.total_merged_bars, 10);
    assert_eq!(plan.saved_bar_slots, 7);
    assert!(MultiBarRestSpec::validate_plan(&plan, &measures, &policy).is_ok());
}

#[test]
fn rejects_invalid_policy_and_bad_sequences() {
    let bad_min = MultiBarRestPolicy {
        min_merge_bars: 1,
        ..MultiBarRestPolicy::default()
    };
    assert!(matches!(
        MultiBarRestSpec::validate_policy(&bad_min),
        Err(SpanSpecError::InvalidPolicy(_))
    ));

    let bad_max = MultiBarRestPolicy {
        min_merge_bars: 4,
        max_merge_bars: 3,
        ..MultiBarRestPolicy::default()
    };
    assert!(matches!(
        MultiBarRestSpec::validate_policy(&bad_max),
        Err(SpanSpecError::InvalidPolicy(_))
    ));

    assert_eq!(
        MultiBarRestSpec::validate_measures(&[]),
        Err(SpanSpecError::EmptyMeasureSequence)
    );
    assert_eq!(
        MultiBarRestSpec::validate_measures(&[MeasureRestEntry::full_rest(0)]),
        Err(SpanSpecError::ZeroMeasureNumber)
    );
    assert_eq!(
        MultiBarRestSpec::validate_measures(&[
            MeasureRestEntry::full_rest(2),
            MeasureRestEntry::full_rest(2),
        ]),
        Err(SpanSpecError::DuplicateMeasure { measure: 2 })
    );
    assert_eq!(
        MultiBarRestSpec::validate_measures(&[
            MeasureRestEntry::full_rest(3),
            MeasureRestEntry::full_rest(2),
        ]),
        Err(SpanSpecError::NonMonotonicMeasureOrder {
            previous: 3,
            current: 2,
        })
    );
    let empty_label = MeasureRestEntry::full_rest(1).with_rehearsal("   ");
    assert_eq!(
        MultiBarRestSpec::validate_measures(&[empty_label]),
        Err(SpanSpecError::EmptyRehearsalLabel { measure: 1 })
    );
}

#[test]
fn validate_span_catches_cross_boundary_and_active_measure() {
    let mut measures = full_rest_range(1, 6);
    measures[3] = MeasureRestEntry::full_rest(4).with_rehearsal("B");
    let policy = MultiBarRestPolicy::default();
    let bad_span = MultiBarRestSpan {
        start_measure: 1,
        end_measure: 6,
        bar_count: 6,
        leading_rehearsal_label: None,
        split_reason_before: None,
        split_reason_after: None,
    };
    assert_eq!(
        MultiBarRestSpec::validate_span(&bad_span, &measures, &policy),
        Err(SpanSpecError::SpanCrossesSplitBoundary {
            start: 1,
            end: 6,
            measure: 4,
            kind: BarBreakKind::RehearsalMark,
        })
    );

    let mut active_seq = full_rest_range(1, 4);
    active_seq[2] = MeasureRestEntry::active_measure(3);
    let span_with_note = MultiBarRestSpan {
        start_measure: 1,
        end_measure: 4,
        bar_count: 4,
        leading_rehearsal_label: None,
        split_reason_before: None,
        split_reason_after: None,
    };
    assert_eq!(
        MultiBarRestSpec::validate_span(&span_with_note, &active_seq, &policy),
        Err(SpanSpecError::SpanContainsNonRestMeasure {
            start: 1,
            end: 4,
            measure: 3,
        })
    );
}

#[test]
fn display_messages_are_simplified_chinese() {
    let err = SpanSpecError::SpanCrossesSplitBoundary {
        start: 1,
        end: 8,
        measure: 5,
        kind: BarBreakKind::RehearsalMark,
    };
    let text = err.to_string();
    assert!(text.contains("排练号"));
    assert!(text.contains("跨越切分边界"));
}
