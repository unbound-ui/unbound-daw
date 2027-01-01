use super::*;

#[test]
fn time_signature_bounds_and_denominators() {
    let valid_denoms = [1u8, 2, 4, 8, 16, 32];
    for denom in valid_denoms {
        let min_sig = TimeSignature::new(1, denom);
        assert!(min_sig.is_ok());
        let max_sig = TimeSignature::new(32, denom);
        assert!(max_sig.is_ok());
        if let Ok(sig) = max_sig {
            assert_eq!(sig.denominator.as_u8(), denom);
            assert_eq!(sig.format_label(), format!("32/{}", denom));
        }
    }

    assert_eq!(
        TimeSignature::new(0, 4),
        Err(MeterGridError::InvalidNumerator { value: 0 })
    );
    assert_eq!(
        TimeSignature::new(33, 4),
        Err(MeterGridError::InvalidNumerator { value: 33 })
    );
    assert_eq!(
        TimeSignature::new(4, 3),
        Err(MeterGridError::InvalidDenominator { value: 3 })
    );
    assert_eq!(
        TimeSignature::new(4, 64),
        Err(MeterGridError::InvalidDenominator { value: 64 })
    );
    assert_eq!(
        MeterDenominator::Quarter.beat_ticks(0),
        Err(MeterGridError::InvalidPpqn { ppqn: 0 })
    );
    assert_eq!(
        MeterDenominator::ThirtySecond.beat_ticks(10),
        Err(MeterGridError::IndivisibleBeatTicks {
            ppqn: 10,
            denominator: 32,
        })
    );
}

#[test]
fn compound_and_odd_meter_grouping_templates_and_accents() {
    let Ok(sig_7_8) = TimeSignature::new(7, 8) else {
        assert!(false);
        return;
    };
    let Ok(grp_223) =
        BeatGroupingTemplate::from_preset(BeatGroupingPreset::OddSevenTwoTwoThree, sig_7_8)
    else {
        assert!(false);
        return;
    };
    assert_eq!(grp_223.groups(), &[2, 2, 3]);
    assert_eq!(grp_223.preset(), BeatGroupingPreset::OddSevenTwoTwoThree);
    assert_eq!(grp_223.group_start_beats(), vec![1, 3, 5]);
    assert_eq!(
        grp_223.accent_for_beat(1),
        Ok(BeatAccentWeight::PrimaryDownbeat)
    );
    assert_eq!(grp_223.accent_for_beat(2), Ok(BeatAccentWeight::WeakBeat));
    assert_eq!(
        grp_223.accent_for_beat(3),
        Ok(BeatAccentWeight::SecondaryAccent)
    );
    assert_eq!(
        grp_223.accent_for_beat(5),
        Ok(BeatAccentWeight::SecondaryAccent)
    );
    assert_eq!(grp_223.accent_for_beat(7), Ok(BeatAccentWeight::WeakBeat));
    assert_eq!(
        grp_223.accent_for_beat(8),
        Err(MeterGridError::InvalidBeatIndex {
            beat: 8,
            max_beats: 7,
        })
    );

    let Ok(grp_322) =
        BeatGroupingTemplate::from_preset(BeatGroupingPreset::OddSevenThreeTwoTwo, sig_7_8)
    else {
        assert!(false);
        return;
    };
    assert_eq!(grp_322.groups(), &[3, 2, 2]);
    assert_eq!(grp_322.group_start_beats(), vec![1, 4, 6]);

    let Ok(grp_232) =
        BeatGroupingTemplate::from_preset(BeatGroupingPreset::OddSevenTwoThreeTwo, sig_7_8)
    else {
        assert!(false);
        return;
    };
    assert_eq!(grp_232.groups(), &[2, 3, 2]);
    assert_eq!(grp_232.group_start_beats(), vec![1, 3, 6]);

    let Ok(sig_5_8) = TimeSignature::new(5, 8) else {
        assert!(false);
        return;
    };
    let Ok(grp_5_23) =
        BeatGroupingTemplate::from_preset(BeatGroupingPreset::OddFiveTwoThree, sig_5_8)
    else {
        assert!(false);
        return;
    };
    assert_eq!(grp_5_23.groups(), &[2, 3]);
    let Ok(grp_5_32) =
        BeatGroupingTemplate::from_preset(BeatGroupingPreset::OddFiveThreeTwo, sig_5_8)
    else {
        assert!(false);
        return;
    };
    assert_eq!(grp_5_32.groups(), &[3, 2]);

    let Ok(sig_9_8) = TimeSignature::new(9, 8) else {
        assert!(false);
        return;
    };
    let Ok(grp_9_8) =
        BeatGroupingTemplate::from_preset(BeatGroupingPreset::CompoundTriple, sig_9_8)
    else {
        assert!(false);
        return;
    };
    assert_eq!(grp_9_8.groups(), &[3, 3, 3]);
    assert_eq!(grp_9_8.group_start_beats(), vec![1, 4, 7]);

    assert_eq!(
        BeatGroupingTemplate::new(vec![], 4),
        Err(MeterGridError::EmptyBeatGrouping)
    );
    assert_eq!(
        BeatGroupingTemplate::new(vec![2, 0, 2], 4),
        Err(MeterGridError::ZeroBeatGroupSize)
    );
    assert_eq!(
        BeatGroupingTemplate::new(vec![2, 3], 7),
        Err(MeterGridError::BeatGroupingSumMismatch {
            expected: 7,
            actual: 5,
        })
    );
    assert!(matches!(
        BeatGroupingTemplate::from_preset(BeatGroupingPreset::OddSevenTwoTwoThree, sig_5_8),
        Err(MeterGridError::IncompatibleGroupingPreset { numerator: 5, .. })
    ));
    assert!(matches!(
        BeatGroupingTemplate::from_preset(BeatGroupingPreset::Custom, sig_5_8),
        Err(MeterGridError::IncompatibleGroupingPreset { numerator: 5, .. })
    ));

    assert_eq!(BeatAccentWeight::PrimaryDownbeat.numeric_weight(), 100);
    assert_eq!(BeatAccentWeight::SecondaryAccent.numeric_weight(), 70);
    assert_eq!(BeatAccentWeight::WeakBeat.numeric_weight(), 40);
    assert_eq!(BeatAccentWeight::Subdivision.numeric_weight(), 20);
}

#[test]
fn master_timeline_round_trip_conversion_across_meter_changes() {
    let ppqn = 960u32;
    let Ok(sig_4_4) = TimeSignature::new(4, 4) else {
        assert!(false);
        return;
    };
    let Ok(sig_7_8) = TimeSignature::new(7, 8) else {
        assert!(false);
        return;
    };
    let Ok(sig_3_4) = TimeSignature::new(3, 4) else {
        assert!(false);
        return;
    };
    let Ok(spec_7_8) = MeterSpec::with_preset(sig_7_8, BeatGroupingPreset::OddSevenThreeTwoTwo)
    else {
        assert!(false);
        return;
    };

    let Ok(timeline) = MasterMeterTimeline::from_bar_changes(
        ppqn,
        MeterSpec::with_default_grouping(sig_4_4),
        vec![
            (3, spec_7_8),
            (5, MeterSpec::with_default_grouping(sig_3_4)),
        ],
    ) else {
        assert!(false);
        return;
    };

    assert_eq!(timeline.ppqn(), 960);
    assert_eq!(timeline.events().len(), 3);
    assert_eq!(timeline.events()[0].start_tick, 0);
    assert_eq!(timeline.events()[1].start_tick, 7680);
    assert_eq!(timeline.events()[2].start_tick, 7680 + 3360 * 2);

    assert_eq!(timeline.bar_range_ticks(1), Ok((0, 3840)));
    assert_eq!(timeline.bar_range_ticks(3), Ok((7680, 11040)));
    assert_eq!(timeline.bar_range_ticks(5), Ok((14400, 17280)));

    let sample_ticks = [
        0u64, 1, 959, 960, 1920, 3839, 3840, 7679, 7680, 8160, 9120, 11039, 11040, 14399, 14400,
        15360, 17280, 25000,
    ];
    for tick in sample_ticks {
        let Ok(bbt) = timeline.tick_to_bar_beat_tick(tick) else {
            assert!(false);
            return;
        };
        let Ok(back) = timeline.bar_beat_tick_to_tick(bbt) else {
            assert!(false);
            return;
        };
        assert_eq!(back, tick);
    }

    assert_eq!(
        timeline.tick_to_bar_beat_tick(7680),
        Ok(BarBeatTick {
            bar: 3,
            beat: 1,
            tick: 0,
        })
    );
    assert_eq!(
        timeline.accent_at_tick(7680),
        Ok(BeatAccentWeight::PrimaryDownbeat)
    );
    assert_eq!(
        timeline.accent_at_tick(7680 + 480 * 3),
        Ok(BeatAccentWeight::SecondaryAccent)
    );
    assert_eq!(
        timeline.accent_at_tick(7680 + 480 * 5),
        Ok(BeatAccentWeight::SecondaryAccent)
    );
    assert_eq!(
        timeline.accent_at_tick(7680 + 480 * 2),
        Ok(BeatAccentWeight::WeakBeat)
    );
    assert_eq!(
        timeline.accent_at_tick(7680 + 240),
        Ok(BeatAccentWeight::Subdivision)
    );

    let Ok(pos) = BarBeatTick::new(3, 4, 120) else {
        assert!(false);
        return;
    };
    assert_eq!(pos.format_display(), "3:4:120");
    assert_eq!(
        timeline.bar_beat_tick_to_tick(BarBeatTick {
            bar: 0,
            beat: 1,
            tick: 0,
        }),
        Err(MeterGridError::InvalidBarIndex { bar: 0 })
    );
    assert_eq!(
        timeline.bar_beat_tick_to_tick(BarBeatTick {
            bar: 5,
            beat: 4,
            tick: 0,
        }),
        Err(MeterGridError::InvalidBeatIndex {
            beat: 4,
            max_beats: 3,
        })
    );
    assert_eq!(
        timeline.bar_beat_tick_to_tick(BarBeatTick {
            bar: 3,
            beat: 1,
            tick: 480,
        }),
        Err(MeterGridError::TickWithinBeatOutOfRange {
            tick: 480,
            beat_ticks: 480,
        })
    );
}

#[test]
fn meter_change_rejects_overlap_out_of_order_and_unaligned_ticks() {
    let Ok(sig_4_4) = TimeSignature::new(4, 4) else {
        assert!(false);
        return;
    };
    let Ok(sig_3_4) = TimeSignature::new(3, 4) else {
        assert!(false);
        return;
    };
    let Ok(mut timeline) = MasterMeterTimeline::new(480, MeterSpec::with_default_grouping(sig_4_4))
    else {
        assert!(false);
        return;
    };

    assert_eq!(
        timeline.append_meter_change_at_bar(1, MeterSpec::with_default_grouping(sig_3_4)),
        Err(MeterGridError::DuplicateOrOverlappingMeterChange { bar: 1 })
    );
    assert!(
        timeline
            .append_meter_change_at_bar(4, MeterSpec::with_default_grouping(sig_3_4))
            .is_ok()
    );
    assert_eq!(
        timeline.append_meter_change_at_bar(4, MeterSpec::with_default_grouping(sig_4_4)),
        Err(MeterGridError::DuplicateOrOverlappingMeterChange { bar: 4 })
    );
    assert_eq!(
        timeline.append_meter_change_at_bar(2, MeterSpec::with_default_grouping(sig_4_4)),
        Err(MeterGridError::OutOfOrderMeterChange {
            requested_bar: 2,
            last_bar: 4,
        })
    );
    assert_eq!(
        timeline.append_meter_change_at_tick(1920, MeterSpec::with_default_grouping(sig_4_4)),
        Err(MeterGridError::OutOfOrderMeterChangeTick {
            requested_tick: 1920,
            last_tick: 5760,
        })
    );
    assert_eq!(
        timeline.append_meter_change_at_tick(5760 + 480, MeterSpec::with_default_grouping(sig_4_4)),
        Err(MeterGridError::UnalignedMeterChangeTick {
            tick: 5760 + 480,
            expected_bar_start: 5760,
        })
    );
    let Ok(aligned) = timeline
        .append_meter_change_at_tick(5760 + 1440 * 2, MeterSpec::with_default_grouping(sig_4_4))
    else {
        assert!(false);
        return;
    };
    assert_eq!(aligned.start_bar, 6);
    assert_eq!(aligned.start_tick, 8640);
}

#[test]
fn polymeter_polyrhythm_lcm_alignment_and_phase_offset() {
    let ppqn = 960u32;
    let Ok(sig_4_4) = TimeSignature::new(4, 4) else {
        assert!(false);
        return;
    };
    let Ok(sig_3_4) = TimeSignature::new(3, 4) else {
        assert!(false);
        return;
    };
    let Ok(sig_7_8) = TimeSignature::new(7, 8) else {
        assert!(false);
        return;
    };
    let Ok(master) = MasterMeterTimeline::new(ppqn, MeterSpec::with_default_grouping(sig_4_4))
    else {
        assert!(false);
        return;
    };
    let mut engine = PolymeterBarGridEngine::new(master);

    let Ok(track_3_4) =
        PolymeterTrack::polymeter("bass", MeterSpec::with_default_grouping(sig_3_4), 0, ppqn)
    else {
        assert!(false);
        return;
    };
    let Ok(track_7_8) =
        PolymeterTrack::polymeter("synth", MeterSpec::with_default_grouping(sig_7_8), 0, ppqn)
    else {
        assert!(false);
        return;
    };
    let Ok(track_poly) = PolymeterTrack::polyrhythm("perc", 3, 1920, 0) else {
        assert!(false);
        return;
    };
    let Ok(track_follow) = PolymeterTrack::follow_master("lead") else {
        assert!(false);
        return;
    };

    assert!(engine.register_track(track_3_4).is_ok());
    assert!(engine.register_track(track_7_8).is_ok());
    assert!(engine.register_track(track_poly).is_ok());
    assert!(engine.register_track(track_follow).is_ok());
    assert_eq!(engine.tracks().len(), 4);

    let Ok(report_3_4) = engine.compute_cycle_alignment(0, &["bass"]) else {
        assert!(false);
        return;
    };
    assert_eq!(report_3_4.cycle_ticks, 11520);
    assert_eq!(report_3_4.master_bars_per_cycle, 3);
    assert_eq!(report_3_4.track_cycles_per_alignment.get("bass"), Some(&4));

    let Ok(report_multi) = engine.compute_cycle_alignment(0, &["bass", "synth", "perc"]) else {
        assert!(false);
        return;
    };
    assert_eq!(report_multi.cycle_ticks, 80640);
    assert_eq!(report_multi.master_bars_per_cycle, 21);
    assert_eq!(
        report_multi.track_cycles_per_alignment.get("bass"),
        Some(&28)
    );
    assert_eq!(
        report_multi.track_cycles_per_alignment.get("synth"),
        Some(&24)
    );
    assert_eq!(
        report_multi.track_cycles_per_alignment.get("perc"),
        Some(&42)
    );

    assert_eq!(engine.next_alignment_tick(1, &["bass"]), Ok(11520));
    assert_eq!(engine.next_alignment_tick(1, &["bass", "synth"]), Ok(80640));

    for tick in [0u64, 640, 1280, 1920, 2880, 3360, 11520] {
        for tid in ["bass", "synth", "perc", "lead"] {
            let Ok(bbt) = engine.track_tick_to_bar_beat_tick(tid, tick) else {
                assert!(false);
                return;
            };
            let Ok(back) = engine.track_bar_beat_tick_to_tick(tid, bbt) else {
                assert!(false);
                return;
            };
            assert_eq!(back, tick);
        }
    }

    assert_eq!(
        engine.track_accent_at_tick("perc", 0),
        Ok(BeatAccentWeight::PrimaryDownbeat)
    );
    assert_eq!(
        engine.track_accent_at_tick("perc", 640),
        Ok(BeatAccentWeight::WeakBeat)
    );
    assert_eq!(
        engine.track_accent_at_tick("perc", 320),
        Ok(BeatAccentWeight::Subdivision)
    );

    let Ok(shifted_ok) = PolymeterTrack::polymeter(
        "shifted_ok",
        MeterSpec::with_default_grouping(sig_3_4),
        960,
        ppqn,
    ) else {
        assert!(false);
        return;
    };
    let Ok(shifted_unreachable) = PolymeterTrack::polymeter(
        "shifted_bad",
        MeterSpec::with_default_grouping(sig_3_4),
        100,
        ppqn,
    ) else {
        assert!(false);
        return;
    };
    assert!(engine.register_track(shifted_ok).is_ok());
    assert!(engine.register_track(shifted_unreachable).is_ok());
    assert_eq!(engine.next_alignment_tick(0, &["shifted_ok"]), Ok(3840));
    assert_eq!(
        engine.next_alignment_tick(0, &["shifted_bad"]),
        Err(MeterGridError::AlignmentUnreachable)
    );
    assert_eq!(
        engine.track_tick_to_bar_beat_tick("shifted_ok", 500),
        Err(MeterGridError::TickBeforePhaseOffset {
            tick: 500,
            phase_offset_ticks: 960,
        })
    );
}

#[test]
fn deterministic_grid_snapshot_and_error_handling() {
    let ppqn = 480u32;
    let Ok(sig_4_4) = TimeSignature::new(4, 4) else {
        assert!(false);
        return;
    };
    let Ok(sig_3_4) = TimeSignature::new(3, 4) else {
        assert!(false);
        return;
    };
    let Ok(master) = MasterMeterTimeline::new(ppqn, MeterSpec::with_default_grouping(sig_4_4))
    else {
        assert!(false);
        return;
    };
    let mut engine = PolymeterBarGridEngine::new(master);
    let Ok(track_3_4) =
        PolymeterTrack::polymeter("arp", MeterSpec::with_default_grouping(sig_3_4), 0, ppqn)
    else {
        assert!(false);
        return;
    };
    assert!(engine.register_track(track_3_4).is_ok());

    let Ok(snapshot_a) = engine.build_grid_snapshot(0, 5760, 2) else {
        assert!(false);
        return;
    };
    let Ok(snapshot_b) = engine.build_grid_snapshot(0, 5760, 2) else {
        assert!(false);
        return;
    };
    assert_eq!(snapshot_a, snapshot_b);
    assert_eq!(snapshot_a.ppqn, 480);
    assert_eq!(snapshot_a.downbeat_count, 4);
    assert_eq!(snapshot_a.alignment_ticks, vec![0, 5760]);
    assert_eq!(snapshot_a.alignment_count, 2);
    assert_eq!(snapshot_a.master_lines.len(), 25);
    assert_eq!(snapshot_a.track_lines.get("arp").map(|v| v.len()), Some(25));
    assert!(snapshot_a.master_lines[0].is_meter_change);
    assert!(!snapshot_a.master_lines[1].is_meter_change);

    assert_eq!(
        engine.build_grid_snapshot(100, 50, 1),
        Err(MeterGridError::InvalidTickRange {
            start_tick: 100,
            end_tick: 50,
        })
    );
    assert_eq!(
        engine.build_grid_snapshot(0, 100, 0),
        Err(MeterGridError::InvalidSubdivisionDivisor { divisor: 0 })
    );
    assert_eq!(
        engine.build_grid_snapshot(0, 100, 7),
        Err(MeterGridError::IndivisibleSubdivisionStep {
            beat_ticks: 480,
            divisor: 7,
        })
    );
    assert_eq!(
        PolymeterTrack::follow_master("   "),
        Err(MeterGridError::EmptyTrackId)
    );
    assert_eq!(
        PolymeterTrack::polyrhythm("bad", 7, 100, 0),
        Err(MeterGridError::InvalidPolyrhythmConfig)
    );
    assert_eq!(
        engine.register_track(PolymeterTrack {
            track_id: "arp".to_string(),
            mode: TrackMeterMode::FollowMaster,
        }),
        Err(MeterGridError::DuplicateTrackId {
            track_id: "arp".to_string(),
        })
    );
    assert_eq!(
        engine.track_tick_to_bar_beat_tick("missing", 0),
        Err(MeterGridError::TrackNotFound {
            track_id: "missing".to_string(),
        })
    );
    assert_eq!(checked_lcm_u64(0, 10), Ok(0));
    assert_eq!(checked_lcm_u64(12, 18), Ok(36));
    assert_eq!(
        checked_lcm_u64(u64::MAX, u64::MAX - 1),
        Err(MeterGridError::ArithmeticOverflow)
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        MeterGridError::InvalidNumerator { value: 0 },
        MeterGridError::InvalidDenominator { value: 3 },
        MeterGridError::InvalidPpqn { ppqn: 0 },
        MeterGridError::IndivisibleBeatTicks {
            ppqn: 10,
            denominator: 32,
        },
        MeterGridError::EmptyBeatGrouping,
        MeterGridError::ZeroBeatGroupSize,
        MeterGridError::BeatGroupingSumMismatch {
            expected: 7,
            actual: 5,
        },
        MeterGridError::IncompatibleGroupingPreset {
            preset_label: "七拍二加二加三分组",
            numerator: 5,
        },
        MeterGridError::InvalidBarIndex { bar: 0 },
        MeterGridError::InvalidBeatIndex {
            beat: 5,
            max_beats: 4,
        },
        MeterGridError::TickWithinBeatOutOfRange {
            tick: 960,
            beat_ticks: 960,
        },
        MeterGridError::DuplicateOrOverlappingMeterChange { bar: 2 },
        MeterGridError::OutOfOrderMeterChange {
            requested_bar: 2,
            last_bar: 4,
        },
        MeterGridError::UnalignedMeterChangeTick {
            tick: 500,
            expected_bar_start: 0,
        },
        MeterGridError::OutOfOrderMeterChangeTick {
            requested_tick: 100,
            last_tick: 960,
        },
        MeterGridError::EmptyTrackId,
        MeterGridError::DuplicateTrackId {
            track_id: "轨道一".to_string(),
        },
        MeterGridError::TrackNotFound {
            track_id: "轨道二".to_string(),
        },
        MeterGridError::InvalidPolyrhythmConfig,
        MeterGridError::InvalidPhaseOffset {
            phase_offset_ticks: 960,
            cycle_ticks: 960,
        },
        MeterGridError::TickBeforePhaseOffset {
            tick: 10,
            phase_offset_ticks: 20,
        },
        MeterGridError::InvalidTickRange {
            start_tick: 20,
            end_tick: 10,
        },
        MeterGridError::InvalidSubdivisionDivisor { divisor: 0 },
        MeterGridError::IndivisibleSubdivisionStep {
            beat_ticks: 480,
            divisor: 7,
        },
        MeterGridError::ArithmeticOverflow,
        MeterGridError::AlignmentUnreachable,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert!(!msg.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn snapshot_across_meter_change_and_polyrhythm_tracks() {
    let ppqn = 480u32;
    let Ok(sig_4_4) = TimeSignature::from_parts(4, MeterDenominator::Quarter) else {
        assert!(false);
        return;
    };
    let Ok(sig_5_8) = TimeSignature::from_parts(5, MeterDenominator::Eighth) else {
        assert!(false);
        return;
    };
    let Ok(grp_custom) = BeatGroupingTemplate::new(vec![3, 2], 5) else {
        assert!(false);
        return;
    };
    let Ok(spec_5_8) = MeterSpec::new(sig_5_8, grp_custom) else {
        assert!(false);
        return;
    };
    assert_eq!(
        MeterSpec::new(sig_4_4, sig_5_8.default_grouping()),
        Err(MeterGridError::BeatGroupingSumMismatch {
            expected: 4,
            actual: 5,
        })
    );

    let Ok(std_grp) = BeatGroupingTemplate::from_preset(BeatGroupingPreset::Standard, sig_4_4)
    else {
        assert!(false);
        return;
    };
    assert_eq!(std_grp.groups(), &[2, 2]);

    let Ok(master) = MasterMeterTimeline::from_bar_changes(
        ppqn,
        MeterSpec::with_default_grouping(sig_4_4),
        vec![(2, spec_5_8)],
    ) else {
        assert!(false);
        return;
    };
    let mut engine = PolymeterBarGridEngine::new(master);
    assert_eq!(engine.master().ppqn(), 480);

    let Ok(follow) = PolymeterTrack::follow_master("main_follow") else {
        assert!(false);
        return;
    };
    assert_eq!(follow.phase_offset_ticks(), 0);
    let Ok(poly) = PolymeterTrack::polyrhythm("triplets", 3, 1440, 240) else {
        assert!(false);
        return;
    };
    assert_eq!(poly.phase_offset_ticks(), 240);
    assert!(engine.register_track(follow).is_ok());
    assert!(engine.register_track(poly).is_ok());

    let Ok(snap) = engine.build_grid_snapshot(0, 3120, 1) else {
        assert!(false);
        return;
    };
    assert!(
        snap.master_lines
            .iter()
            .any(|l| l.tick == 1920 && l.is_meter_change)
    );
    assert_eq!(
        snap.track_lines.get("main_follow").map(|v| v.len()),
        Some(snap.master_lines.len())
    );
    assert!(match snap.track_lines.get("triplets") {
        Some(v) => !v.is_empty() && v[0].tick == 240,
        None => false,
    });
    assert_eq!(
        BarBeatTick::new(0, 1, 0),
        Err(MeterGridError::InvalidBarIndex { bar: 0 })
    );
    assert_eq!(
        BarBeatTick::new(1, 0, 0),
        Err(MeterGridError::InvalidBeatIndex {
            beat: 0,
            max_beats: 32,
        })
    );
}
