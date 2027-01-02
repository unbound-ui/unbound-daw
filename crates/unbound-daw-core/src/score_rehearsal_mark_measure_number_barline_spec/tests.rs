use super::*;

#[test]
fn test_letter_sequence_modes() {
    assert_eq!(format_letter_sequence(0, false, false), "A");
    assert_eq!(format_letter_sequence(25, false, false), "Z");
    assert_eq!(format_letter_sequence(26, false, false), "AA");
    assert_eq!(format_letter_sequence(27, false, false), "AB");

    assert_eq!(format_letter_sequence(7, true, false), "H");
    assert_eq!(format_letter_sequence(8, true, false), "J");
    assert_eq!(format_letter_sequence(13, true, false), "P");
    assert_eq!(format_letter_sequence(23, true, false), "Z");
    assert_eq!(format_letter_sequence(24, true, false), "AA");

    assert_eq!(format_letter_sequence(0, false, true), "A");
    assert_eq!(format_letter_sequence(25, false, true), "Z");
    assert_eq!(format_letter_sequence(26, false, true), "AA");
    assert_eq!(format_letter_sequence(27, false, true), "BB");
}

#[test]
fn test_roman_numeral_conversion() {
    assert_eq!(to_roman_numeral(1, true).ok().as_deref(), Some("I"));
    assert_eq!(to_roman_numeral(4, true).ok().as_deref(), Some("IV"));
    assert_eq!(to_roman_numeral(9, true).ok().as_deref(), Some("IX"));
    assert_eq!(to_roman_numeral(42, true).ok().as_deref(), Some("XLII"));
    assert_eq!(
        to_roman_numeral(1999, true).ok().as_deref(),
        Some("MCMXCIX")
    );
    assert_eq!(to_roman_numeral(14, false).ok().as_deref(), Some("xiv"));
    assert!(to_roman_numeral(0, true).is_err());
    assert!(to_roman_numeral(4000, true).is_err());
}

#[test]
fn test_rehearsal_engine_crud_and_resequence() {
    let config = RehearsalSequenceConfig {
        style: RehearsalSequenceStyle::LettersSkipIO,
        auto_resequence: true,
        min_gap_measures: 4,
        ..RehearsalSequenceConfig::default()
    };
    let mut engine = match RehearsalSequenceEngine::new(config) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let empty_labels = BTreeMap::new();

    assert!(
        engine
            .add_mark(
                MeasureIndex(4),
                None,
                Some(String::from("呈示部")),
                &empty_labels
            )
            .is_ok()
    );
    assert!(
        engine
            .add_mark(
                MeasureIndex(12),
                None,
                Some(String::from("副部")),
                &empty_labels
            )
            .is_ok()
    );
    assert!(
        engine
            .add_mark(
                MeasureIndex(20),
                Some(String::from("Coda")),
                None,
                &empty_labels
            )
            .is_ok()
    );
    assert!(
        engine
            .add_mark(MeasureIndex(28), None, None, &empty_labels)
            .is_ok()
    );

    let marks = engine.marks();
    assert_eq!(
        marks
            .get(&MeasureIndex(4))
            .map(|m| m.resolved_label.as_str()),
        Some("A")
    );
    assert_eq!(
        marks
            .get(&MeasureIndex(12))
            .map(|m| m.resolved_label.as_str()),
        Some("B")
    );
    assert_eq!(
        marks
            .get(&MeasureIndex(20))
            .map(|m| m.resolved_label.as_str()),
        Some("Coda")
    );
    assert_eq!(
        marks
            .get(&MeasureIndex(28))
            .map(|m| m.resolved_label.as_str()),
        Some("C")
    );

    let dup_err = engine.add_mark(MeasureIndex(4), None, None, &empty_labels);
    assert!(dup_err.is_err());
    assert_eq!(
        dup_err.err().map(|e| e.kind),
        Some(RehearsalSpecErrorKind::DuplicateRehearsalAnchor)
    );

    assert!(
        engine
            .clear_manual_override(MeasureIndex(20), &empty_labels)
            .is_ok()
    );
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(20))
            .map(|m| m.resolved_label.as_str()),
        Some("C")
    );
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(28))
            .map(|m| m.resolved_label.as_str()),
        Some("D")
    );

    assert!(
        engine
            .remove_mark_at(MeasureIndex(12), &empty_labels)
            .is_ok()
    );
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(20))
            .map(|m| m.resolved_label.as_str()),
        Some("B")
    );
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(28))
            .map(|m| m.resolved_label.as_str()),
        Some("C")
    );

    assert!(
        engine
            .move_mark(MeasureIndex(20), MeasureIndex(16), &empty_labels)
            .is_ok()
    );
    assert!(engine.marks().contains_key(&MeasureIndex(16)));
    assert!(!engine.marks().contains_key(&MeasureIndex(20)));
}

#[test]
fn test_rehearsal_shift_insert_and_delete() {
    let mut engine = match RehearsalSequenceEngine::new(RehearsalSequenceConfig::default()) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let labels = BTreeMap::new();
    assert!(
        engine
            .add_mark(MeasureIndex(2), None, None, &labels)
            .is_ok()
    );
    assert!(
        engine
            .add_mark(MeasureIndex(6), None, None, &labels)
            .is_ok()
    );
    assert!(
        engine
            .add_mark(MeasureIndex(10), None, None, &labels)
            .is_ok()
    );

    engine.shift_on_insert_measures(MeasureIndex(5), 4, &labels);
    assert!(engine.marks().contains_key(&MeasureIndex(2)));
    assert!(engine.marks().contains_key(&MeasureIndex(10)));
    assert!(engine.marks().contains_key(&MeasureIndex(14)));

    let removed = engine.shift_on_delete_measures(MeasureIndex(9), 3, &labels);
    assert_eq!(removed, 1);
    assert!(engine.marks().contains_key(&MeasureIndex(2)));
    assert!(engine.marks().contains_key(&MeasureIndex(11)));
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(11))
            .map(|m| m.resolved_label.as_str()),
        Some("B")
    );
}

#[test]
fn test_rehearsal_measure_number_style_and_prefix() {
    let mut labels = BTreeMap::new();
    labels.insert(MeasureIndex(0), String::from("1"));
    labels.insert(MeasureIndex(8), String::from("9"));
    labels.insert(MeasureIndex(16), String::from("16a"));

    let config = RehearsalSequenceConfig {
        style: RehearsalSequenceStyle::MeasureNumbers,
        ..RehearsalSequenceConfig::default()
    };
    let mut engine = match RehearsalSequenceEngine::new(config) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(
        engine
            .add_mark(MeasureIndex(8), None, None, &labels)
            .is_ok()
    );
    assert!(
        engine
            .add_mark(MeasureIndex(16), None, None, &labels)
            .is_ok()
    );
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(8))
            .map(|m| m.resolved_label.as_str()),
        Some("9")
    );
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(16))
            .map(|m| m.resolved_label.as_str()),
        Some("16a")
    );

    let prefix_cfg = RehearsalSequenceConfig {
        style: RehearsalSequenceStyle::PrefixLetters {
            prefix: String::from("Ref-"),
        },
        ..RehearsalSequenceConfig::default()
    };
    assert!(engine.set_config(prefix_cfg, &labels).is_ok());
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(8))
            .map(|m| m.resolved_label.as_str()),
        Some("Ref-A")
    );
    assert_eq!(
        engine
            .marks()
            .get(&MeasureIndex(16))
            .map(|m| m.resolved_label.as_str()),
        Some("Ref-B")
    );
}

#[test]
fn test_measure_number_regions_and_skip_breaks() {
    let mut resolver = MeasureNumberResolver::new(true);
    let mut main_region = match MeasureNumberRegion::default_region(NumberingRegionId(1), 16) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    main_region.visibility = MeasureNumberVisibility::EveryMeasure;
    assert!(resolver.add_region(main_region).is_ok());

    assert!(
        resolver
            .add_break(MeasureNumberBreak {
                measure: MeasureIndex(0),
                rule: SkippedMeasureRule::PickupMeasure,
                reason: String::from("弱起拍"),
            })
            .is_ok()
    );
    assert!(
        resolver
            .add_break(MeasureNumberBreak {
                measure: MeasureIndex(3),
                rule: SkippedMeasureRule::SubMeasureSuffix {
                    suffix: String::from("a"),
                },
                reason: String::from("华彩插入"),
            })
            .is_ok()
    );
    assert!(
        resolver
            .add_break(MeasureNumberBreak {
                measure: MeasureIndex(5),
                rule: SkippedMeasureRule::ExcludedFromCount,
                reason: String::from("空白间隔"),
            })
            .is_ok()
    );
    assert!(
        resolver
            .add_break(MeasureNumberBreak {
                measure: MeasureIndex(7),
                rule: SkippedMeasureRule::CutJumpTo { next_number: 10 },
                reason: String::from("删节跳号"),
            })
            .is_ok()
    );
    assert!(
        resolver
            .add_break(MeasureNumberBreak {
                measure: MeasureIndex(8),
                rule: SkippedMeasureRule::RepeatedRangeLabel {
                    range_end_number: 24
                },
                reason: String::from("反复区间标注"),
            })
            .is_ok()
    );

    let rehearsal_measures: BTreeSet<MeasureIndex> = [MeasureIndex(2)].into_iter().collect();
    let system_starts: BTreeSet<MeasureIndex> =
        [MeasureIndex(0), MeasureIndex(6)].into_iter().collect();
    let mut multi_bar_rests = BTreeMap::new();
    multi_bar_rests.insert(MeasureIndex(10), 4);

    let resolved =
        match resolver.resolve_all(16, &system_starts, &rehearsal_measures, &multi_bar_rests) {
            Ok(r) => r,
            Err(err) => return assert!(false, "{err}"),
        };
    assert_eq!(resolved[0].numeric_value, Some(0));
    assert!(resolved[0].is_excluded);
    assert!(!resolved[0].is_visible);

    assert_eq!(resolved[1].display_text, "1");
    assert_eq!(resolved[2].display_text, "2");
    assert!(resolved[2].is_suppressed_by_rehearsal);
    assert!(!resolved[2].is_visible);

    assert_eq!(resolved[3].display_text, "2a");
    assert!(resolved[3].is_excluded);

    assert_eq!(resolved[4].display_text, "3");
    assert!(resolved[5].is_excluded);
    assert!(!resolved[5].is_visible);

    assert_eq!(resolved[6].display_text, "4");
    assert_eq!(resolved[7].display_text, "10");
    assert_eq!(resolved[8].display_text, "11(24)");
    assert_eq!(resolved[10].display_text, "13");
    assert_eq!(resolved[10].multi_bar_rest_span_end.as_deref(), Some("16"));
}

#[test]
fn test_region_split_and_overlap_rejection() {
    let mut resolver = MeasureNumberResolver::new(false);
    let r1 = match MeasureNumberRegion::default_region(NumberingRegionId(1), 20) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(resolver.add_region(r1).is_ok());

    let overlap = MeasureNumberRegion {
        id: NumberingRegionId(2),
        name: String::from("重叠区"),
        start_measure: MeasureIndex(10),
        end_measure: MeasureIndex(15),
        ..match MeasureNumberRegion::default_region(NumberingRegionId(2), 20) {
            Ok(r) => r,
            Err(err) => return assert!(false, "{err}"),
        }
    };
    assert_eq!(
        resolver.add_region(overlap).err().map(|e| e.kind),
        Some(RehearsalSpecErrorKind::OverlappingRegion)
    );

    let new_id = match resolver.split_region_at(MeasureIndex(12), 1, "第二乐章") {
        Ok(id) => id,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(new_id.0 >= 2);
    assert_eq!(resolver.regions().len(), 2);

    let resolved =
        match resolver.resolve_all(20, &BTreeSet::new(), &BTreeSet::new(), &BTreeMap::new()) {
            Ok(r) => r,
            Err(err) => return assert!(false, "{err}"),
        };
    assert_eq!(resolved[11].display_text, "12");
    assert_eq!(resolved[12].display_text, "1");
    assert_eq!(resolved[19].display_text, "8");
}

#[test]
fn test_roman_region_formatting() {
    let mut resolver = MeasureNumberResolver::new(false);
    let mut region = match MeasureNumberRegion::default_region(NumberingRegionId(1), 5) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    region.format = MeasureNumberFormat::RomanUpper;
    region.prefix = String::from("[");
    region.suffix = String::from("]");
    region.visibility = MeasureNumberVisibility::EveryN(2);
    assert!(resolver.add_region(region).is_ok());

    let resolved =
        match resolver.resolve_all(5, &BTreeSet::new(), &BTreeSet::new(), &BTreeMap::new()) {
            Ok(r) => r,
            Err(err) => return assert!(false, "{err}"),
        };
    assert_eq!(resolved[0].display_text, "[I]");
    assert!(!resolved[0].is_visible);
    assert_eq!(resolved[1].display_text, "[II]");
    assert!(resolved[1].is_visible);
    assert_eq!(resolved[3].display_text, "[IV]");
    assert!(resolved[3].is_visible);
}

#[test]
fn test_barline_geometry_and_auto_rules() {
    let geom = BarlineGeometrySpec::default();
    assert!(geom.validate().is_ok());
    assert_eq!(geom.barline_width_sp(BarlineKind::Invisible), 0.0);
    assert!(
        geom.barline_width_sp(BarlineKind::Double) > geom.barline_width_sp(BarlineKind::Single)
    );
    assert!(geom.barline_width_sp(BarlineKind::Final) > geom.barline_width_sp(BarlineKind::Double));
    assert!(
        geom.barline_width_sp(BarlineKind::RepeatBoth)
            > geom.barline_width_sp(BarlineKind::RepeatStart)
    );

    let mut engine = match BarlineLayoutEngine::new(BarlineRuleConfig::default()) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let rehearsal_measures: BTreeSet<MeasureIndex> = [MeasureIndex(8)].into_iter().collect();
    let mut events = ScoreBoundaryEvents::default();
    events.key_change_measures.insert(MeasureIndex(4));
    events.time_change_measures.insert(MeasureIndex(12));

    let (barlines, splits) =
        match engine.resolve_barlines(16, &rehearsal_measures, &events, &BTreeSet::new()) {
            Ok(res) => res,
            Err(err) => return assert!(false, "{err}"),
        };
    assert_eq!(barlines.len(), 16);
    assert!(splits.is_empty());
    assert_eq!(barlines[0].kind, BarlineKind::Single);
    assert_eq!(barlines[3].kind, BarlineKind::Double);
    assert!(
        barlines[3]
            .auto_reasons
            .contains(&BarlineAutoReason::KeySignatureChange)
    );
    assert_eq!(barlines[7].kind, BarlineKind::Double);
    assert!(
        barlines[7]
            .auto_reasons
            .contains(&BarlineAutoReason::RehearsalMark)
    );
    assert_eq!(barlines[11].kind, BarlineKind::Double);
    assert!(
        barlines[11]
            .auto_reasons
            .contains(&BarlineAutoReason::TimeSignatureChange)
    );
    assert_eq!(barlines[15].kind, BarlineKind::Final);
    assert!(
        barlines[15]
            .auto_reasons
            .contains(&BarlineAutoReason::ScoreEnd)
    );
}

#[test]
fn test_barline_system_break_split_and_repeat_audit() {
    let mut engine = match BarlineLayoutEngine::new(BarlineRuleConfig::default()) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(
        engine
            .set_manual_barline(
                MeasureIndex(3),
                BarlineKind::RepeatBoth,
                BarlineSpanPolicy::FullSystem,
                BTreeSet::new(),
            )
            .is_ok()
    );
    assert!(
        engine
            .set_manual_barline(
                MeasureIndex(7),
                BarlineKind::RepeatStart,
                BarlineSpanPolicy::FullSystem,
                BTreeSet::new(),
            )
            .is_ok()
    );

    let mut events = ScoreBoundaryEvents::default();
    events.key_change_measures.insert(MeasureIndex(4));
    let system_ends: BTreeSet<MeasureIndex> =
        [MeasureIndex(3), MeasureIndex(7)].into_iter().collect();

    let (barlines, splits) =
        match engine.resolve_barlines(12, &BTreeSet::new(), &events, &system_ends) {
            Ok(res) => res,
            Err(err) => return assert!(false, "{err}"),
        };
    assert_eq!(splits.len(), 2);
    assert_eq!(splits[0].after_measure, MeasureIndex(3));
    assert_eq!(splits[0].end_of_prev_system, BarlineKind::RepeatEnd);
    assert_eq!(
        splits[0].start_of_next_system,
        Some(BarlineKind::RepeatStart)
    );
    assert!(splits[0].needs_cautionary_header);

    assert_eq!(splits[1].after_measure, MeasureIndex(7));
    assert_eq!(splits[1].end_of_prev_system, BarlineKind::Single);
    assert_eq!(
        splits[1].start_of_next_system,
        Some(BarlineKind::RepeatStart)
    );

    let mut report = RehearsalAuditReport::default();
    BarlineLayoutEngine::audit_repeats(&barlines, &mut report);
    assert!(report.has_errors());
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "REPEAT_UNCLOSED_START")
    );
}

#[test]
fn test_manual_barline_span_validation() {
    let mut engine = match BarlineLayoutEngine::new(BarlineRuleConfig::default()) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let err = engine.set_manual_barline(
        MeasureIndex(2),
        BarlineKind::Double,
        BarlineSpanPolicy::ThroughGroup,
        BTreeSet::new(),
    );
    assert_eq!(
        err.err().map(|e| e.kind),
        Some(RehearsalSpecErrorKind::InvalidBarlineSpan)
    );
    let groups: BTreeSet<StaffGroupId> = [StaffGroupId(1)].into_iter().collect();
    assert!(
        engine
            .set_manual_barline(
                MeasureIndex(2),
                BarlineKind::Double,
                BarlineSpanPolicy::ThroughGroup,
                groups,
            )
            .is_ok()
    );
    assert!(engine.remove_manual_barline(MeasureIndex(2)));
}

#[test]
fn test_collision_resolution_lifts_overlapping_labels() {
    let mut boxes = vec![
        EngravedLabelBox {
            kind: EngravedLabelKind::RehearsalMark,
            system_id: SystemId(1),
            measure: MeasureIndex(4),
            text: String::from("A"),
            x_sp: 10.0,
            y_sp: -3.0,
            width_sp: 4.0,
            height_sp: 2.5,
            lift_iterations: 0,
        },
        EngravedLabelBox {
            kind: EngravedLabelKind::MeasureNumber,
            system_id: SystemId(1),
            measure: MeasureIndex(4),
            text: String::from("5"),
            x_sp: 10.5,
            y_sp: -2.8,
            width_sp: 2.2,
            height_sp: 1.8,
            lift_iterations: 0,
        },
    ];
    let mut report = RehearsalAuditReport::default();
    let lifts = resolve_label_collisions(&mut boxes, 0.3, 0.5, &mut report);
    assert!(lifts > 0);
    assert!(boxes[1].lift_iterations > 0);
    assert!(!boxes[0].intersects_with_gap(&boxes[1], 0.3));
}

#[test]
fn test_coordinator_full_plan_and_snapshot_checksum() {
    let mut reh_engine = match RehearsalSequenceEngine::new(RehearsalSequenceConfig::default()) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let empty_labels = BTreeMap::new();
    assert!(
        reh_engine
            .add_mark(
                MeasureIndex(4),
                None,
                Some(String::from("主题")),
                &empty_labels
            )
            .is_ok()
    );
    assert!(
        reh_engine
            .add_mark(MeasureIndex(8), None, None, &empty_labels)
            .is_ok()
    );

    let mut numbering = MeasureNumberResolver::new(true);
    let region = match MeasureNumberRegion::default_region(NumberingRegionId(1), 12) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(numbering.add_region(region).is_ok());

    let mut bar_engine = match BarlineLayoutEngine::new(BarlineRuleConfig::default()) {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let mut events = ScoreBoundaryEvents::default();
    events.key_change_measures.insert(MeasureIndex(8));

    let mut offsets_1 = BTreeMap::new();
    for m in 0..6 {
        offsets_1.insert(MeasureIndex(m), f64::from(m) * 14.0);
    }
    let mut offsets_2 = BTreeMap::new();
    for m in 6..12 {
        offsets_2.insert(MeasureIndex(m), f64::from(m - 6) * 14.0);
    }
    let systems = vec![
        SystemLayoutSpan {
            system_id: SystemId(1),
            start_measure: MeasureIndex(0),
            end_measure: MeasureIndex(5),
            measure_x_offsets_sp: offsets_1,
            base_top_y_sp: 0.0,
            width_sp: 84.0,
        },
        SystemLayoutSpan {
            system_id: SystemId(2),
            start_measure: MeasureIndex(6),
            end_measure: MeasureIndex(11),
            measure_x_offsets_sp: offsets_2,
            base_top_y_sp: 18.0,
            width_sp: 84.0,
        },
    ];

    let mut plan = match ScoreTypographyCoordinator::build_plan(
        12,
        &mut reh_engine,
        &numbering,
        &mut bar_engine,
        &systems,
        &events,
        &BTreeMap::new(),
    ) {
        Ok(p) => p,
        Err(err) => return assert!(false, "{err}"),
    };

    assert_eq!(plan.total_measures, 12);
    assert_eq!(plan.rehearsal_marks.len(), 2);
    assert_eq!(plan.barlines.len(), 12);
    assert!(plan.total_barline_clearance_sp() > 0.0);
    assert!(plan.verify_checksum().is_ok());
    assert!(plan.audit_report.is_clean());

    let snapshot = plan.export_snapshot_text();
    assert!(snapshot.contains("SCORE_W93_V1 total_measures=12"));
    assert!(snapshot.contains("REH m=4 label=A"));

    plan.checksum ^= 0x55;
    assert_eq!(
        plan.verify_checksum().err().map(|e| e.kind),
        Some(RehearsalSpecErrorKind::ChecksumMismatch)
    );
}
