use super::*;

#[test]
fn basic_multi_bar_rest_consolidation() {
    let mut measures = Vec::new();
    measures.push(MeasureAttributes::music_bar(1));
    for n in 2..=7 {
        measures.push(MeasureAttributes::empty_rest(n));
    }
    measures.push(MeasureAttributes::music_bar(8));

    let policy = ConsolidationPolicy::default();
    let report = consolidate_part_rests("horn_1", &measures, &policy);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };

    assert_eq!(report.total_measures, 8);
    assert_eq!(report.total_rest_measures, 6);
    assert_eq!(report.multi_bar_rest_count, 1);
    assert_eq!(report.saved_bar_slots, 5);
    assert_eq!(report.items.len(), 3);
    assert_eq!(
        report.items[1],
        ConsolidatedItem::MultiBarRest {
            start_measure: 2,
            end_measure: 7,
            bar_count: 6,
            style: MultiBarRestStyle::HBar,
            active_time_signature: None,
            active_key_signature: None,
            break_reasons_before: BTreeSet::from([RestBreakReason::HasMusicContent]),
            break_reasons_after: BTreeSet::from([RestBreakReason::HasMusicContent]),
        }
    );
}

#[test]
fn rehearsal_mark_breaks_multi_bar_rest() {
    let mut measures: Vec<MeasureAttributes> = (1..=8).map(MeasureAttributes::empty_rest).collect();
    measures[4].rehearsal_mark = Some(RehearsalMark::new("A", true));

    let policy = ConsolidationPolicy::default();
    let report = match consolidate_part_rests("violin_2", &measures, &policy) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(report.multi_bar_rest_count, 2);
    assert_eq!(report.saved_bar_slots, 6);
    assert_eq!(
        report
            .break_reason_counts
            .get(&RestBreakReason::RehearsalMark)
            .copied(),
        Some(1)
    );
    match &report.items[0] {
        ConsolidatedItem::MultiBarRest {
            start_measure,
            end_measure,
            bar_count,
            ..
        } => {
            assert_eq!((*start_measure, *end_measure, *bar_count), (1, 4, 4));
        }
        _ => assert!(false),
    }
    match &report.items[1] {
        ConsolidatedItem::MultiBarRest {
            start_measure,
            end_measure,
            bar_count,
            ..
        } => {
            assert_eq!((*start_measure, *end_measure, *bar_count), (5, 8, 4));
        }
        _ => assert!(false),
    }
}

#[test]
fn time_and_key_signature_change_split_rests() {
    let ts_44 = match TimeSignature::new(4, 4) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let ts_34 = match TimeSignature::new(3, 4) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let ks_c = match KeySignature::new(0, KeyMode::Major) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let ks_g = match KeySignature::new(1, KeyMode::Major) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut measures: Vec<MeasureAttributes> = (1..=9).map(MeasureAttributes::empty_rest).collect();
    measures[0].time_signature = Some(ts_44);
    measures[0].key_signature = Some(ks_c);
    measures[3].time_signature = Some(ts_34);
    measures[6].key_signature = Some(ks_g);

    let policy = ConsolidationPolicy::default();
    let report = match consolidate_part_rests("oboe_1", &measures, &policy) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(report.multi_bar_rest_count, 3);
    assert_eq!(
        report
            .break_reason_counts
            .get(&RestBreakReason::TimeSignatureChange)
            .copied(),
        Some(1)
    );
    assert_eq!(
        report
            .break_reason_counts
            .get(&RestBreakReason::KeySignatureChange)
            .copied(),
        Some(1)
    );
    match &report.items[1] {
        ConsolidatedItem::MultiBarRest {
            start_measure,
            end_measure,
            active_time_signature,
            active_key_signature,
            ..
        } => {
            assert_eq!((*start_measure, *end_measure), (4, 6));
            assert_eq!(*active_time_signature, Some(ts_34));
            assert_eq!(*active_key_signature, Some(ks_c));
        }
        _ => assert!(false),
    }
    match &report.items[2] {
        ConsolidatedItem::MultiBarRest {
            start_measure,
            end_measure,
            active_time_signature,
            active_key_signature,
            ..
        } => {
            assert_eq!((*start_measure, *end_measure), (7, 9));
            assert_eq!(*active_time_signature, Some(ts_34));
            assert_eq!(*active_key_signature, Some(ks_g));
        }
        _ => assert!(false),
    }
}

#[test]
fn fermata_and_repeat_barlines_isolate_or_split() {
    let mut measures: Vec<MeasureAttributes> = (1..=6).map(MeasureAttributes::empty_rest).collect();
    measures[2].has_fermata = true;
    measures[4].barline_end = BarlineKind::RepeatEnd;

    let policy = ConsolidationPolicy::default();
    let report = match consolidate_part_rests("timpani", &measures, &policy) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(report.multi_bar_rest_count, 2);
    assert_eq!(report.items.len(), 4);
    assert!(matches!(
        report.items[0],
        ConsolidatedItem::MultiBarRest {
            start_measure: 1,
            end_measure: 2,
            bar_count: 2,
            style: MultiBarRestStyle::OldChurch,
            ..
        }
    ));
    assert!(matches!(
        report.items[1],
        ConsolidatedItem::SingleRest {
            measure_number: 3,
            ..
        }
    ));
    assert!(matches!(
        report.items[2],
        ConsolidatedItem::MultiBarRest {
            start_measure: 4,
            end_measure: 5,
            ..
        }
    ));
    assert!(matches!(
        report.items[3],
        ConsolidatedItem::SingleRest {
            measure_number: 6,
            ..
        }
    ));
}

#[test]
fn max_bars_cap_splits_long_rest() {
    let measures: Vec<MeasureAttributes> = (1..=10).map(MeasureAttributes::empty_rest).collect();
    let policy = ConsolidationPolicy {
        max_bars: Some(4),
        ..ConsolidationPolicy::default()
    };

    let report = match consolidate_part_rests("tuba", &measures, &policy) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(report.multi_bar_rest_count, 3);
    assert_eq!(report.saved_bar_slots, 7);
    assert_eq!(
        report
            .break_reason_counts
            .get(&RestBreakReason::MaxBarsLimit)
            .copied(),
        Some(2)
    );
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let policy = ConsolidationPolicy {
        min_bars: 1,
        ..ConsolidationPolicy::default()
    };
    let err = consolidate_part_rests("flute", &[MeasureAttributes::empty_rest(1)], &policy);
    assert!(matches!(err, Err(MultiBarRestError::InvalidMinBars { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("最小合并小节数"));
    }

    let ok_policy = ConsolidationPolicy::default();
    let err2 = consolidate_part_rests(
        "flute",
        &[
            MeasureAttributes::empty_rest(1),
            MeasureAttributes::empty_rest(3),
        ],
        &ok_policy,
    );
    assert!(matches!(
        err2,
        Err(MultiBarRestError::NonContiguousMeasureNumber {
            expected: 2,
            actual: 3
        })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("不连续"));
    }

    let mut bad_mark = MeasureAttributes::empty_rest(1);
    bad_mark.rehearsal_mark = Some(RehearsalMark::new("   ", true));
    let err3 = consolidate_part_rests("flute", &[bad_mark], &ok_policy);
    assert!(matches!(
        err3,
        Err(MultiBarRestError::EmptyRehearsalLabel { measure_number: 1 })
    ));

    let bad_ts = TimeSignature::new(4, 3);
    assert!(matches!(
        bad_ts,
        Err(MultiBarRestError::InvalidTimeSignature { .. })
    ));

    let bad_ks = KeySignature::new(8, KeyMode::Major);
    assert!(matches!(
        bad_ks,
        Err(MultiBarRestError::InvalidKeySignature { .. })
    ));
}

#[test]
fn registry_lock_unlock_and_reconsolidate() {
    let mut reg = MultiBarRestRegistry::new();
    let policy = ConsolidationPolicy::default();
    let m1: Vec<MeasureAttributes> = (1..=6).map(MeasureAttributes::empty_rest).collect();
    let m2: Vec<MeasureAttributes> = (1..=4).map(MeasureAttributes::empty_rest).collect();

    assert!(reg.register_part("cello", m1.clone(), &policy).is_ok());
    assert!(reg.register_part("bass", m2, &policy).is_ok());
    assert_eq!(reg.part_count(), 2);
    assert_eq!(reg.total_saved_bar_slots(), 8);

    assert!(reg.lock_part("cello").is_ok());
    assert!(reg.is_locked("cello"));
    let locked_update = reg.update_part("cello", m1.clone(), &policy);
    assert!(matches!(
        locked_update,
        Err(MultiBarRestError::PartLocked { .. })
    ));

    let capped = ConsolidationPolicy {
        max_bars: Some(2),
        ..ConsolidationPolicy::default()
    };
    let updated_count = match reg.reconsolidate_all(&capped) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(updated_count, 1);
    assert_eq!(
        reg.get_report("cello").map(|r| r.multi_bar_rest_count),
        Some(1)
    );
    assert_eq!(
        reg.get_report("bass").map(|r| r.multi_bar_rest_count),
        Some(2)
    );

    assert!(reg.unlock_part("cello").is_ok());
    assert!(!reg.is_locked("cello"));
    assert!(reg.update_part("cello", m1, &capped).is_ok());
    assert_eq!(
        reg.get_report("cello").map(|r| r.multi_bar_rest_count),
        Some(3)
    );
}
