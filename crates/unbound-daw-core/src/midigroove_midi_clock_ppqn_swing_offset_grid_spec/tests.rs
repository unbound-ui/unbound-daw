use super::{
    BoundaryPolicy, MidiNoteEvent, SwingAdjustmentReason, SwingClockGrid, SwingGridDivision,
    SwingGridEngine, SwingGridError, SwingProfile, TimeSignature,
};

#[test]
fn validates_ppqn_and_time_signature() {
    assert!(matches!(
        SwingClockGrid::new(0, TimeSignature::four_four(), SwingGridDivision::Sixteenth),
        Err(SwingGridError::InvalidPpqn { ppqn: 0 })
    ));
    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(SwingGridError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4
        })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(SwingGridError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
    assert!(matches!(
        SwingClockGrid::new(
            481,
            TimeSignature::four_four(),
            SwingGridDivision::Sixteenth
        ),
        Err(SwingGridError::GridNotDivisible {
            ppqn: 481,
            division: SwingGridDivision::Sixteenth
        })
    ));
}

#[test]
fn validates_swing_percent_and_strength() {
    assert!(matches!(
        SwingProfile::new(
            SwingGridDivision::Sixteenth,
            49.5,
            1.0,
            BoundaryPolicy::PinBoundaryDownbeat,
            None,
            0
        ),
        Err(SwingGridError::InvalidSwingPercent { .. })
    ));
    assert!(matches!(
        SwingProfile::new(
            SwingGridDivision::Eighth,
            75.1,
            1.0,
            BoundaryPolicy::PinBoundaryDownbeat,
            None,
            0
        ),
        Err(SwingGridError::InvalidSwingPercent { .. })
    ));
    assert!(matches!(
        SwingProfile::new(
            SwingGridDivision::Eighth,
            60.0,
            1.2,
            BoundaryPolicy::PinBoundaryDownbeat,
            None,
            0
        ),
        Err(SwingGridError::InvalidStrength { .. })
    ));
    assert!(matches!(
        SwingProfile::new(
            SwingGridDivision::Sixteenth,
            f64::NAN,
            0.5,
            BoundaryPolicy::PinBoundaryDownbeat,
            None,
            0
        ),
        Err(SwingGridError::InvalidSwingPercent { .. })
    ));
}

#[test]
fn computes_triplet_swing_delay_for_sixteenth_and_eighth() {
    let profile16 = SwingProfile::triplet(SwingGridDivision::Sixteenth);
    let engine16 = SwingGridEngine::new(480, TimeSignature::four_four(), profile16);
    assert!(engine16.is_ok());
    if let Ok(engine) = engine16 {
        let onbeat = MidiNoteEvent {
            note_id: 1,
            channel: 0,
            pitch: 36,
            tick: 240,
            duration_ticks: 120,
        };
        let offbeat = MidiNoteEvent {
            note_id: 2,
            channel: 0,
            pitch: 42,
            tick: 120,
            duration_ticks: 120,
        };
        let res_on = engine.evaluate_note(&onbeat);
        let res_off = engine.evaluate_note(&offbeat);
        assert!(res_on.is_ok());
        assert!(res_off.is_ok());
        if let (Ok(ev_on), Ok(ev_off)) = (res_on, res_off) {
            assert_eq!(ev_on.swung_tick, 240);
            assert_eq!(ev_on.delta_ticks, 0);
            assert_eq!(ev_on.reason, SwingAdjustmentReason::OnbeatZeroOffset);
            assert_eq!(ev_off.swung_tick, 160);
            assert_eq!(ev_off.delta_ticks, 40);
            assert_eq!(ev_off.reason, SwingAdjustmentReason::OffbeatDelayed);
        }
    }

    let profile8 = SwingProfile::triplet(SwingGridDivision::Eighth);
    let engine8 = SwingGridEngine::new(480, TimeSignature::four_four(), profile8);
    assert!(engine8.is_ok());
    if let Ok(engine) = engine8 {
        let offbeat8 = MidiNoteEvent {
            note_id: 3,
            channel: 0,
            pitch: 38,
            tick: 240,
            duration_ticks: 240,
        };
        if let Ok(ev) = engine.evaluate_note(&offbeat8) {
            assert_eq!(ev.swung_tick, 320);
            assert_eq!(ev.delta_ticks, 80);
            assert_eq!(ev.reason, SwingAdjustmentReason::OffbeatDelayed);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn applies_strength_and_max_delay_cap() {
    let profile = SwingProfile::new(
        SwingGridDivision::Sixteenth,
        75.0,
        0.5,
        BoundaryPolicy::PinBoundaryDownbeat,
        Some(20),
        0,
    );
    assert!(profile.is_ok());
    if let Ok(p) = profile {
        assert!((p.effective_percent() - 62.5).abs() < 1e-9);
        let engine = SwingGridEngine::new(480, TimeSignature::four_four(), p);
        assert!(engine.is_ok());
        if let Ok(eng) = engine {
            let offbeat = MidiNoteEvent {
                note_id: 10,
                channel: 0,
                pitch: 42,
                tick: 120,
                duration_ticks: 120,
            };
            if let Ok(ev) = eng.evaluate_note(&offbeat) {
                assert_eq!(ev.swung_tick, 140);
                assert_eq!(ev.delta_ticks, 20);
                assert_eq!(ev.reason, SwingAdjustmentReason::OffbeatDelayCapped);
            } else {
                assert!(false);
            }
        }
    }
}

#[test]
fn pins_and_snaps_notes_at_bar_boundaries() {
    let profile = SwingProfile::new(
        SwingGridDivision::Sixteenth,
        75.0,
        1.0,
        BoundaryPolicy::PinBoundaryDownbeat,
        None,
        10,
    );
    assert!(profile.is_ok());
    if let Ok(p) = profile {
        let engine = SwingGridEngine::new(480, TimeSignature::four_four(), p);
        assert!(engine.is_ok());
        if let Ok(eng) = engine {
            let exact_bar_start = MidiNoteEvent {
                note_id: 1,
                channel: 0,
                pitch: 36,
                tick: 1920,
                duration_ticks: 120,
            };
            let early_after_start = MidiNoteEvent {
                note_id: 2,
                channel: 0,
                pitch: 36,
                tick: 1928,
                duration_ticks: 120,
            };
            let late_before_end = MidiNoteEvent {
                note_id: 3,
                channel: 0,
                pitch: 36,
                tick: 1912,
                duration_ticks: 120,
            };
            if let (Ok(a), Ok(b), Ok(c)) = (
                eng.evaluate_note(&exact_bar_start),
                eng.evaluate_note(&early_after_start),
                eng.evaluate_note(&late_before_end),
            ) {
                assert_eq!(a.swung_tick, 1920);
                assert_eq!(a.reason, SwingAdjustmentReason::BarBoundaryPinned);
                assert_eq!(b.swung_tick, 1920);
                assert_eq!(b.delta_ticks, -8);
                assert_eq!(b.reason, SwingAdjustmentReason::BarBoundarySnapped);
                assert_eq!(c.swung_tick, 1920);
                assert_eq!(c.delta_ticks, 8);
                assert_eq!(c.bar_index, 1);
                assert_eq!(c.reason, SwingAdjustmentReason::BarBoundarySnapped);
            } else {
                assert!(false);
            }
        }
    }
}

#[test]
fn handles_bar_end_clamp_and_wrap_policies() {
    let clamp_profile = SwingProfile::new(
        SwingGridDivision::Sixteenth,
        75.0,
        1.0,
        BoundaryPolicy::ClampToBarEnd,
        None,
        0,
    );
    let wrap_profile = SwingProfile::new(
        SwingGridDivision::Sixteenth,
        75.0,
        1.0,
        BoundaryPolicy::WrapToBarStart,
        None,
        0,
    );
    if let (Ok(cp), Ok(wp)) = (clamp_profile, wrap_profile) {
        if let (Ok(c_eng), Ok(w_eng)) = (
            SwingGridEngine::new(480, TimeSignature::four_four(), cp),
            SwingGridEngine::new(480, TimeSignature::four_four(), wp),
        ) {
            let near_end = MidiNoteEvent {
                note_id: 7,
                channel: 0,
                pitch: 42,
                tick: 1900,
                duration_ticks: 60,
            };
            if let (Ok(c_ev), Ok(w_ev)) = (
                c_eng.evaluate_note(&near_end),
                w_eng.evaluate_note(&near_end),
            ) {
                assert_eq!(c_ev.swung_tick, 1919);
                assert_eq!(c_ev.reason, SwingAdjustmentReason::BarEndClamped);
                assert_eq!(w_ev.swung_tick, 1920);
                assert_eq!(w_ev.bar_index, 1);
                assert_eq!(w_ev.reason, SwingAdjustmentReason::WrappedToNextBarStart);
            } else {
                assert!(false);
            }
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn batch_report_aggregates_and_rejects_duplicates() {
    let profile = SwingProfile::triplet(SwingGridDivision::Sixteenth);
    let engine = SwingGridEngine::new(480, TimeSignature::four_four(), profile);
    assert!(engine.is_ok());
    if let Ok(eng) = engine {
        let events = vec![
            MidiNoteEvent {
                note_id: 1,
                channel: 0,
                pitch: 36,
                tick: 0,
                duration_ticks: 120,
            },
            MidiNoteEvent {
                note_id: 2,
                channel: 0,
                pitch: 42,
                tick: 120,
                duration_ticks: 120,
            },
            MidiNoteEvent {
                note_id: 3,
                channel: 0,
                pitch: 42,
                tick: 2040,
                duration_ticks: 120,
            },
        ];
        if let Ok(report) = eng.evaluate_batch(&events) {
            assert_eq!(report.nominal_delay_ticks, 40);
            assert_eq!(report.events.len(), 3);
            assert_eq!(report.offbeat_delayed_count, 2);
            assert_eq!(report.onbeat_zero_offset_count, 1);
            assert_eq!(report.affected_note_ids.len(), 2);
            assert!(report.affected_note_ids.contains(&2));
            assert!(report.affected_note_ids.contains(&3));
            assert_eq!(report.bar_summaries.len(), 2);
            if let Some(bar0) = report.bar_summaries.get(&0) {
                assert_eq!(bar0.total_notes, 2);
                assert_eq!(bar0.delayed_offbeat_notes, 1);
                assert_eq!(bar0.max_delay_ticks, 40);
            } else {
                assert!(false);
            }
        } else {
            assert!(false);
        }

        let dup_events = vec![events[0], events[0]];
        assert!(matches!(
            eng.evaluate_batch(&dup_events),
            Err(SwingGridError::DuplicateNoteId { note_id: 1 })
        ));
    }
}

#[test]
fn window_filtering_and_step_preview_work() {
    let profile = SwingProfile::straight(SwingGridDivision::Eighth);
    let engine = SwingGridEngine::new(
        480,
        TimeSignature::new(3, 4).unwrap_or(TimeSignature::four_four()),
        profile,
    );
    assert!(engine.is_ok());
    if let Ok(eng) = engine {
        assert_eq!(eng.grid.bar_ticks, 1440);
        assert_eq!(eng.grid.steps_per_bar(), 6);
        assert!(matches!(
            eng.evaluate_window(&[], 500, 100),
            Err(SwingGridError::InvalidTickWindow {
                start_tick: 500,
                end_tick: 100
            })
        ));
        if let Ok(preview) = eng.preview_step_delays(0) {
            assert_eq!(preview.len(), 6);
            assert!(preview.iter().all(|(_, _, delta, _)| *delta == 0));
        } else {
            assert!(false);
        }
    }
}

#[test]
fn error_messages_are_chinese() {
    let msg = format!("{}", SwingGridError::InvalidPpqn { ppqn: 0 });
    assert!(msg.contains("PPQN"));
    assert!(msg.contains("必须大于 0"));
}
