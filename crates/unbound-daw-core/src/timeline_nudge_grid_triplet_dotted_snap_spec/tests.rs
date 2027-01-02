use super::*;

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        NudgeGridSnapError::InvalidPpq(0),
        NudgeGridSnapError::InvalidTimeSignature {
            numerator: 0,
            denominator: 3,
        },
        NudgeGridSnapError::InvalidRatio {
            numerator: 1,
            denominator: 0,
        },
        NudgeGridSnapError::InvalidSwingPermille(900),
        NudgeGridSnapError::InvalidStrengthPermille(1200),
        NudgeGridSnapError::InvalidMagneticRadius {
            capture: 100,
            release: 50,
        },
        NudgeGridSnapError::InvalidWindowRange {
            start_tick: 500,
            end_tick: 100,
        },
        NudgeGridSnapError::WindowTooDense { max_points: 10 },
        NudgeGridSnapError::InvalidStepCount(0),
        NudgeGridSnapError::InvalidSampleRate(0),
        NudgeGridSnapError::InvalidZoomScale,
        NudgeGridSnapError::InvalidTrackBounds {
            start_tick: 200,
            end_tick: 100,
        },
        NudgeGridSnapError::TickUnderflow,
        NudgeGridSnapError::TickOverflow,
        NudgeGridSnapError::EmptyMeterMap,
        NudgeGridSnapError::NonMonotonicMeterMap,
        NudgeGridSnapError::EmptyCandidates,
        NudgeGridSnapError::DuplicateClipId(7),
        NudgeGridSnapError::ClipLocked(9),
        NudgeGridSnapError::TrackOverlapDetected {
            track_id: 1,
            first_clip_id: 2,
            second_clip_id: 3,
        },
        NudgeGridSnapError::InvalidBarPosition(0),
    ];
    for err in &errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn exact_rational_ticks_prevent_triplet_and_dotted_drift() {
    let ppq = 960_u64;
    let q_trip = GridDivision::triplet(NoteValue::Quarter);
    assert_eq!(q_trip.step_ticks(ppq), Ok(640));
    assert_eq!(q_trip.is_exact_for_ppq(ppq), Ok(true));

    let e_trip = GridDivision::triplet(NoteValue::Eighth);
    assert_eq!(e_trip.step_ticks(ppq), Ok(320));
    assert_eq!(
        verify_triplet_bar_closure(ppq, NoteValue::Eighth, 12),
        Ok(true)
    );

    let e_dot = GridDivision::dotted(NoteValue::Eighth);
    assert_eq!(e_dot.step_ticks(ppq), Ok(720));
    assert_eq!(e_dot.is_exact_for_ppq(ppq), Ok(true));

    let s_dot = GridDivision::dotted(NoteValue::Sixteenth);
    assert_eq!(s_dot.step_ticks(ppq), Ok(360));

    let ppq_non_div = 1000_u64;
    let step = GridDivision::triplet(NoteValue::Quarter).step_ticks_rational(ppq_non_div);
    assert!(step.is_ok());
    if let Ok(r) = step {
        assert!(!r.is_exact_integer());
        let bar_sum = r.mul_u64(6);
        assert_eq!(bar_sum, Ok(RationalTick::from_integer(4000)));
    }
}

#[test]
fn meter_map_round_trip_and_compound_signatures() {
    let ppq = 480_u64;
    let sig_4_4 = TimeSignature::four_four();
    let sig_6_8 = TimeSignature::six_eight();
    assert!(!sig_4_4.is_compound());
    assert!(sig_6_8.is_compound());
    assert_eq!(sig_6_8.compound_dotted_beat_ticks(ppq), Ok(Some(720)));

    let map = MeterMap::from_segments(ppq, &[(1, sig_4_4), (3, sig_6_8)]);
    assert!(map.is_ok());
    if let Ok(m) = map {
        let pos = m.bar_beat_for_tick(ppq, 3840);
        assert_eq!(
            pos,
            Ok(BarBeatPosition {
                bar: 3,
                beat: 1,
                tick_in_beat: 0
            })
        );
        let tick = m.tick_for_bar_beat(
            ppq,
            BarBeatPosition {
                bar: 3,
                beat: 4,
                tick_in_beat: 60,
            },
        );
        assert_eq!(tick, Ok(3840 + 3 * 240 + 60));
    }
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(MeterMap::from_segments(ppq, &[(2, sig_4_4)]).is_err());
}

#[test]
fn dual_layer_triplet_and_dotted_grid_merges_coincident_points() {
    let ppq = 960_u64;
    let meter = match MeterMap::single(ppq, TimeSignature::four_four()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let policy = SnapPolicy::dual_triplet_dotted_magnet();
    let points = match build_grid_points_in_window(ppq, &meter, &policy, 0, 3839) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let metrics = compute_grid_density_metrics(&points);
    assert!(metrics.triplet_points > 0);
    assert!(metrics.dotted_points > 0);
    assert!(metrics.coincident_points > 0);
    assert_eq!(points[0].tick, 0);
    assert_eq!(points[0].primary_kind, SnapTargetKind::BarLine);
    assert!(points[0].layers.contains(&GridLayerKind::Triplet));
    assert!(points[0].layers.contains(&GridLayerKind::Dotted));
}

#[test]
fn snap_resolution_supports_priority_polarity_and_relative_offset() {
    let candidates = vec![
        SnapCandidate::external(960, SnapTargetKind::TripletSubdivision, "三连音"),
        SnapCandidate::external(964, SnapTargetKind::BarLine, "小节线"),
    ];
    let policy = SnapPolicy::dual_triplet_dotted_magnet();
    let res = match resolve_snap_against_candidates(961, &policy, &candidates, None, 0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(res.did_snap);
    assert_eq!(res.snapped_tick, 964);
    assert_eq!(res.matched_kind, Some(SnapTargetKind::BarLine));

    let mut floor_policy = SnapPolicy::straight_sixteenth();
    floor_policy.polarity = SnapPolarity::Floor;
    let res_floor = match resolve_snap_against_candidates(962, &floor_policy, &candidates, None, 0)
    {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(res_floor.snapped_tick, 960);

    let rel_policy = SnapPolicy::relative_bar_nudge();
    let rel_res = match resolve_snap_against_candidates(985, &rel_policy, &candidates, None, 20) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(rel_res.did_snap);
    assert_eq!(rel_res.snapped_tick, 984);
}

#[test]
fn magnetic_strength_and_hysteresis_lock_behave_deterministically() {
    let candidates = vec![SnapCandidate::external(
        1000,
        SnapTargetKind::BeatLine,
        "拍线",
    )];
    let mut soft_policy = SnapPolicy::straight_sixteenth();
    soft_policy.magnetic = match MagneticZone::new(100, 150, 500) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let soft = match resolve_snap_against_candidates(900, &soft_policy, &candidates, None, 0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(soft.did_snap);
    assert_eq!(soft.snapped_tick, 950);

    let held = match resolve_snap_against_candidates(870, &soft_policy, &candidates, Some(1000), 0)
    {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(held.hysteresis_held);
    assert_eq!(held.snapped_tick, 935);
}

#[test]
fn batch_nudge_handles_locked_clamp_overlap_and_checksum() {
    let ppq = 960_u64;
    let meter = match MeterMap::single(ppq, TimeSignature::four_four()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let div = GridDivision::triplet(NoteValue::Eighth);
    let mut config = NudgeConfig::for_division(div, 1);
    config.prevent_overlap_in_track = true;
    let clips = vec![
        NudgeClipInput {
            clip_id: 1,
            track_id: 10,
            start_tick: 100,
            length_ticks: 200,
            sync_offset_ticks: 0,
            locked: false,
        },
        NudgeClipInput {
            clip_id: 2,
            track_id: 10,
            start_tick: 1000,
            length_ticks: 200,
            sync_offset_ticks: 0,
            locked: true,
        },
    ];
    let left_report =
        match plan_nudge_batch(ppq, &meter, div, &config, NudgeDirection::Left, &clips) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "{}", e);
                return;
            }
        };
    assert_eq!(left_report.moved_count, 1);
    assert_eq!(left_report.clamped_count, 1);
    assert!(left_report.skipped_locked_ids.contains(&2));
    assert_eq!(left_report.results[0].after_start_tick, 0);
    assert_eq!(left_report.results[0].inverse_delta_ticks, 100);

    let overlap_clips = vec![
        NudgeClipInput {
            clip_id: 1,
            track_id: 10,
            start_tick: 0,
            length_ticks: 500,
            sync_offset_ticks: 0,
            locked: false,
        },
        NudgeClipInput {
            clip_id: 2,
            track_id: 10,
            start_tick: 600,
            length_ticks: 200,
            sync_offset_ticks: 0,
            locked: true,
        },
    ];
    let overlap_err = plan_nudge_batch(
        ppq,
        &meter,
        div,
        &config,
        NudgeDirection::Right,
        &overlap_clips,
    );
    assert!(matches!(
        overlap_err,
        Err(NudgeGridSnapError::TrackOverlapDetected { .. })
    ));

    let report_a = match plan_nudge_batch(ppq, &meter, div, &config, NudgeDirection::Right, &clips)
    {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let report_b = match plan_nudge_batch(ppq, &meter, div, &config, NudgeDirection::Right, &clips)
    {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(report_a.checksum_fnv1a64, report_b.checksum_fnv1a64);
}

#[test]
fn ppq_report_and_adaptive_zoom_cover_core_divisions() {
    let report = match ppq_compatibility_report(960) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert_eq!(report.len(), 10);
    for entry in &report {
        assert!(entry.exact_integer);
    }
    assert_eq!(
        adaptive_division_for_zoom(2.0),
        Ok(GridDivision::straight(NoteValue::SixtyFourth))
    );
    assert_eq!(
        adaptive_division_for_zoom(20.0),
        Ok(GridDivision::straight(NoteValue::Sixteenth))
    );
    assert_eq!(
        adaptive_division_for_zoom(100.0),
        Ok(GridDivision::straight(NoteValue::Quarter))
    );
    assert!(adaptive_division_for_zoom(0.0).is_err());
}
