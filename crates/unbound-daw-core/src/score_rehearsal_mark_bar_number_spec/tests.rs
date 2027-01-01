use std::collections::BTreeSet;

use super::{
    BarNumberRegion, BarNumberVisibility, BarTimeSignature, MeasureKind, PhysicalMeasureSpec,
    RehearsalBarNumberError, RehearsalMarkConfig, RehearsalMarkEnclosure, RehearsalMarkInput,
    RehearsalMarkLetterMode, RehearsalMarkStyle, build_score_rehearsal_and_bar_plan,
    detect_pickup_complement_pairs, format_rehearsal_sequence_label, resolve_bar_numbers,
    resolve_rehearsal_marks,
};

fn sig_4_4() -> BarTimeSignature {
    match BarTimeSignature::new(4, 4) {
        Ok(sig) => sig,
        Err(_) => BarTimeSignature {
            numerator: 4,
            denominator: 4,
        },
    }
}

fn normal_measure(index: usize) -> PhysicalMeasureSpec {
    PhysicalMeasureSpec {
        index,
        time_sig: sig_4_4(),
        kind: MeasureKind::Normal,
        is_multi_rest: false,
    }
}

#[test]
fn pickup_and_normal_bar_numbering() -> Result<(), RehearsalBarNumberError> {
    let measures = vec![
        PhysicalMeasureSpec {
            index: 0,
            time_sig: sig_4_4(),
            kind: MeasureKind::Pickup { actual_ticks: 960 },
            is_multi_rest: false,
        },
        normal_measure(1),
        normal_measure(2),
        normal_measure(3),
    ];
    let systems = BTreeSet::from([1usize]);
    let plan = resolve_bar_numbers(960, &measures, &[], &systems)?;
    assert_eq!(plan.pickup_count, 1);
    assert_eq!(plan.total_logical_bars, 3);
    let m0 = plan.get(0);
    assert!(m0.is_some());
    if let Some(entry) = m0 {
        assert!(entry.is_pickup);
        assert_eq!(entry.logical_number, 0);
        assert!(!entry.is_visible);
    }
    if let Some(entry) = plan.get(1) {
        assert_eq!(entry.logical_number, 1);
        assert_eq!(entry.display_text, "1");
        assert!(entry.is_visible);
    }
    if let Some(entry) = plan.get(3) {
        assert_eq!(entry.logical_number, 3);
        assert_eq!(entry.display_text, "3");
    }
    Ok(())
}

#[test]
fn split_measure_complement_and_sub_labels() -> Result<(), RehearsalBarNumberError> {
    let measures = vec![
        normal_measure(0),
        PhysicalMeasureSpec {
            index: 1,
            time_sig: sig_4_4(),
            kind: MeasureKind::SplitPartA { actual_ticks: 1920 },
            is_multi_rest: false,
        },
        PhysicalMeasureSpec {
            index: 2,
            time_sig: sig_4_4(),
            kind: MeasureKind::SplitPartB { actual_ticks: 1920 },
            is_multi_rest: false,
        },
        normal_measure(3),
    ];
    let pairs = detect_pickup_complement_pairs(960, &measures)?;
    assert_eq!(pairs, vec![(1, 2)]);
    let plan = resolve_bar_numbers(960, &measures, &[], &BTreeSet::new())?;
    assert_eq!(plan.split_pair_count, 1);
    assert_eq!(plan.total_logical_bars, 3);
    if let Some(entry) = plan.get(1) {
        assert_eq!(entry.display_text, "2a");
        assert!(entry.is_split_pair);
    }
    if let Some(entry) = plan.get(2) {
        assert_eq!(entry.display_text, "2b");
        assert!(entry.is_split_pair);
    }
    if let Some(entry) = plan.get(3) {
        assert_eq!(entry.display_text, "3");
    }
    Ok(())
}

#[test]
fn region_restart_prefix_and_visibility() -> Result<(), RehearsalBarNumberError> {
    let measures: Vec<PhysicalMeasureSpec> = (0..6).map(normal_measure).collect();
    let r1 = BarNumberRegion {
        name: String::from("引子"),
        start_measure_index: 0,
        first_number: 1,
        show_on_pickup: false,
        include_pickup_in_count: false,
        subordinate_suffix_mode: true,
        visibility: BarNumberVisibility::EveryN(2),
        prefix: String::from("I-"),
        suffix: String::new(),
        restart_on_split_pair: true,
    };
    let r2 = BarNumberRegion {
        name: String::from("快板"),
        start_measure_index: 3,
        first_number: 10,
        show_on_pickup: false,
        include_pickup_in_count: false,
        subordinate_suffix_mode: true,
        visibility: BarNumberVisibility::SystemStartOnly,
        prefix: String::new(),
        suffix: String::from("."),
        restart_on_split_pair: true,
    };
    let systems = BTreeSet::from([3usize]);
    let plan = resolve_bar_numbers(960, &measures, &[r1, r2], &systems)?;
    if let Some(entry) = plan.get(0) {
        assert_eq!(entry.display_text, "I-1");
        assert!(!entry.is_visible);
    }
    if let Some(entry) = plan.get(1) {
        assert_eq!(entry.display_text, "I-2");
        assert!(entry.is_visible);
    }
    if let Some(entry) = plan.get(3) {
        assert_eq!(entry.display_text, "10.");
        assert!(entry.is_visible);
    }
    if let Some(entry) = plan.get(4) {
        assert_eq!(entry.display_text, "11.");
        assert!(!entry.is_visible);
    }
    assert_eq!(plan.visible_entries().len(), 2);
    Ok(())
}

#[test]
fn rehearsal_sequence_styles_and_skip_io() -> Result<(), RehearsalBarNumberError> {
    assert_eq!(
        format_rehearsal_sequence_label(
            1,
            RehearsalMarkStyle::Letters,
            RehearsalMarkLetterMode::Spreadsheet,
            "1"
        )?,
        "A"
    );
    assert_eq!(
        format_rehearsal_sequence_label(
            27,
            RehearsalMarkStyle::Letters,
            RehearsalMarkLetterMode::Spreadsheet,
            "27"
        )?,
        "AA"
    );
    assert_eq!(
        format_rehearsal_sequence_label(
            27,
            RehearsalMarkStyle::Letters,
            RehearsalMarkLetterMode::Doubled,
            "27"
        )?,
        "AA"
    );
    assert_eq!(
        format_rehearsal_sequence_label(
            28,
            RehearsalMarkStyle::Letters,
            RehearsalMarkLetterMode::Doubled,
            "28"
        )?,
        "BB"
    );
    assert_eq!(
        format_rehearsal_sequence_label(
            9,
            RehearsalMarkStyle::LettersSkipIO,
            RehearsalMarkLetterMode::Spreadsheet,
            "9"
        )?,
        "J"
    );
    assert_eq!(
        format_rehearsal_sequence_label(
            14,
            RehearsalMarkStyle::LettersSkipIO,
            RehearsalMarkLetterMode::Spreadsheet,
            "14"
        )?,
        "P"
    );
    assert_eq!(
        format_rehearsal_sequence_label(
            5,
            RehearsalMarkStyle::Numbers,
            RehearsalMarkLetterMode::Spreadsheet,
            "17"
        )?,
        "5"
    );
    assert_eq!(
        format_rehearsal_sequence_label(
            5,
            RehearsalMarkStyle::BarNumbers,
            RehearsalMarkLetterMode::Spreadsheet,
            "17"
        )?,
        "17"
    );
    Ok(())
}

#[test]
fn rehearsal_mark_navigation_and_renumbering() -> Result<(), RehearsalBarNumberError> {
    let measures: Vec<PhysicalMeasureSpec> = (0..10).map(normal_measure).collect();
    let cfg = RehearsalMarkConfig::default();
    let inputs = vec![
        RehearsalMarkInput {
            measure_index: 6,
            override_label: None,
            enclosure: RehearsalMarkEnclosure::Boxed,
            prefix: String::new(),
            suffix: String::new(),
            note_text: String::from("再现"),
        },
        RehearsalMarkInput {
            measure_index: 2,
            override_label: None,
            enclosure: RehearsalMarkEnclosure::Circled,
            prefix: String::from("["),
            suffix: String::from("]"),
            note_text: String::from("主题"),
        },
    ];
    let bundle =
        build_score_rehearsal_and_bar_plan(960, &measures, &[], &BTreeSet::new(), &cfg, &inputs)?;
    assert_eq!(bundle.mark_plan.marks.len(), 2);
    if let Some(first) = bundle.mark_plan.find_at_measure(2) {
        assert_eq!(first.label, "A");
        assert_eq!(first.full_text, "[A]");
    }
    if let Some(second) = bundle.mark_plan.find_by_label("B") {
        assert_eq!(second.measure_index, 6);
        assert_eq!(second.bar_display_text, "7");
    }
    assert_eq!(
        bundle
            .mark_plan
            .next_after(2)
            .map(|mark| mark.measure_index),
        Some(6)
    );
    assert_eq!(
        bundle
            .mark_plan
            .previous_before(6)
            .map(|mark| mark.measure_index),
        Some(2)
    );

    let bar_num_cfg = RehearsalMarkConfig {
        style: RehearsalMarkStyle::BarNumbers,
        ..RehearsalMarkConfig::default()
    };
    let renumbered = bundle
        .mark_plan
        .renumber_with_style(&bundle.bar_plan, &bar_num_cfg)?;
    if let Some(mark) = renumbered.find_at_measure(6) {
        assert_eq!(mark.label, "7");
    }
    assert_ne!(bundle.mark_plan.digest_fnv1a64, renumbered.digest_fnv1a64);
    Ok(())
}

#[test]
fn error_paths_and_chinese_messages() {
    let err_empty = resolve_bar_numbers(960, &[], &[], &BTreeSet::new());
    assert!(err_empty.is_err());
    if let Err(err) = err_empty {
        assert!(err.message_zh().contains("不能为空"));
    }

    let bad_split = vec![
        PhysicalMeasureSpec {
            index: 0,
            time_sig: sig_4_4(),
            kind: MeasureKind::SplitPartA { actual_ticks: 1000 },
            is_multi_rest: false,
        },
        PhysicalMeasureSpec {
            index: 1,
            time_sig: sig_4_4(),
            kind: MeasureKind::SplitPartB { actual_ticks: 1000 },
            is_multi_rest: false,
        },
    ];
    let err_split = detect_pickup_complement_pairs(960, &bad_split);
    assert!(matches!(
        err_split,
        Err(RehearsalBarNumberError::InvalidSplitComplement { .. })
    ));

    let measures = vec![
        PhysicalMeasureSpec {
            index: 0,
            time_sig: sig_4_4(),
            kind: MeasureKind::Pickup { actual_ticks: 960 },
            is_multi_rest: false,
        },
        normal_measure(1),
    ];
    if let Ok(bar_plan) = resolve_bar_numbers(960, &measures, &[], &BTreeSet::new()) {
        let pickup_mark = vec![RehearsalMarkInput {
            measure_index: 0,
            override_label: None,
            enclosure: RehearsalMarkEnclosure::Boxed,
            prefix: String::new(),
            suffix: String::new(),
            note_text: String::new(),
        }];
        let err_pickup =
            resolve_rehearsal_marks(&bar_plan, &RehearsalMarkConfig::default(), &pickup_mark);
        assert!(matches!(
            err_pickup,
            Err(RehearsalBarNumberError::MarkOnPickupDisallowed { bar_index: 0 })
        ));
    }

    let err_seq = format_rehearsal_sequence_label(
        0,
        RehearsalMarkStyle::Letters,
        RehearsalMarkLetterMode::Spreadsheet,
        "1",
    );
    assert!(matches!(
        err_seq,
        Err(RehearsalBarNumberError::InvalidSequenceIndex { index: 0 })
    ));
}
