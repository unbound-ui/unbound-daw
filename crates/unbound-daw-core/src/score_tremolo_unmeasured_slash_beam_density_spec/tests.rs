use super::*;

fn sample_single_input(slash_count: u8, tempo_bpm: f64) -> SingleNoteTremoloInput {
    SingleNoteTremoloInput {
        midi_pitch: 64,
        written_ticks: 480,
        ppq: 480,
        tempo_bpm,
        slash_count,
        stem_direction: StemDirection::Up,
        notehead_x_sp: 4.0,
        notehead_y_sp: 0.0,
        force_unmeasured: false,
        has_flag: false,
    }
}

fn sample_fingered_input(
    connection_mode: BeamConnectionMode,
    slash_count: u8,
) -> FingeredTremoloInput {
    FingeredTremoloInput {
        first: ChordVoiceGroup {
            side: TremoloSide::First,
            pitches: vec![60, 64],
            written_ticks: 480,
            notehead_x_sp: 2.0,
            anchor_y_sp: 0.0,
        },
        second: ChordVoiceGroup {
            side: TremoloSide::Second,
            pitches: vec![67, 71],
            written_ticks: 480,
            notehead_x_sp: 8.0,
            anchor_y_sp: 1.0,
        },
        target_span_ticks: 960,
        ppq: 480,
        tempo_bpm: 120.0,
        slash_count,
        stem_direction: StemDirection::Up,
        connection_mode,
    }
}

#[test]
fn single_note_measured_slashes_map_to_subdivisions() {
    let metrics = EngravingMetrics::default();
    for (count, expected_div) in [(1_u8, 2_u32), (2, 4), (3, 8)] {
        let input = sample_single_input(count, 60.0);
        let layout = layout_single_note_tremolo(&input, &metrics);
        assert!(layout.is_ok());
        if let Ok(item) = layout {
            assert_eq!(item.mode, TremoloMode::Measured);
            assert_eq!(item.effective_slashes, count);
            assert_eq!(item.subdivision.divisor_per_quarter(), expected_div);
            assert_eq!(item.slashes.len(), usize::from(count));
        }
    }
}

#[test]
fn single_note_unmeasured_threshold_switches_mode() {
    let metrics = EngravingMetrics::default();
    let fast_input = sample_single_input(3, 120.0);
    let layout = layout_single_note_tremolo(&fast_input, &metrics);
    assert!(layout.is_ok());
    if let Ok(item) = layout {
        assert_eq!(item.mode, TremoloMode::Unmeasured);
        assert!(item.exceeds_unmeasured_threshold);
        assert!((item.effective_hits_per_sec - 16.0).abs() < 1e-6);
    }

    let forced_input = SingleNoteTremoloInput {
        force_unmeasured: true,
        ..sample_single_input(1, 60.0)
    };
    let forced_layout = layout_single_note_tremolo(&forced_input, &metrics);
    assert!(forced_layout.is_ok());
    if let Ok(item) = forced_layout {
        assert_eq!(item.mode, TremoloMode::Unmeasured);
        assert_eq!(item.effective_slashes, 3);
    }
}

#[test]
fn single_note_stem_extension_and_slash_tilt_geometry() {
    let metrics = EngravingMetrics::default();
    let flagged = SingleNoteTremoloInput {
        has_flag: true,
        stem_direction: StemDirection::Down,
        ..sample_single_input(3, 60.0)
    };
    let layout = layout_single_note_tremolo(&flagged, &metrics);
    assert!(layout.is_ok());
    if let Ok(item) = layout {
        assert!(item.stem_extension_sp > 0.0);
        assert!(item.stem_extension_pt > 0.0);
        assert_eq!(item.slashes.len(), 3);
        let first = &item.slashes[0];
        let last = &item.slashes[2];
        assert!(first.end_y_sp > first.start_y_sp);
        assert!(last.center_y_sp > first.center_y_sp);
        assert!((first.angle_deg - metrics.slash_angle_deg).abs() < 1e-6);
    }
}

#[test]
fn fingered_tremolo_half_and_full_beam_segments() {
    let metrics = EngravingMetrics::default();
    let full = layout_fingered_tremolo(
        &sample_fingered_input(BeamConnectionMode::FullyConnected, 3),
        &metrics,
    );
    assert!(full.is_ok());
    if let Ok(item) = full {
        assert_eq!(item.segments.len(), 3);
        assert!(item.segments.iter().all(|seg| seg.is_full_connected));
        assert!(item.halving_check.is_halved_notation);
    }

    let half = layout_fingered_tremolo(
        &sample_fingered_input(BeamConnectionMode::HalfConnected, 3),
        &metrics,
    );
    assert!(half.is_ok());
    if let Ok(item) = half {
        assert_eq!(item.segments.len(), 5);
        assert!(item.segments[0].is_full_connected);
        assert!(
            item.segments
                .iter()
                .skip(1)
                .all(|seg| !seg.is_full_connected)
        );
        assert!(item.inner_clear_gap_sp < 0.55);
    }
}

#[test]
fn duration_halving_validation_checks_both_notations() {
    let halved = verify_duration_halving(480, 480, 960);
    assert!(halved.is_ok());
    if let Ok(check) = halved {
        assert!(check.is_balanced);
        assert!(check.is_halved_notation);
        assert_eq!(check.target_half_ticks, 480);
    }

    let full = verify_duration_halving(960, 960, 960);
    assert!(full.is_ok());
    if let Ok(check) = full {
        assert!(check.is_balanced);
        assert!(!check.is_halved_notation);
    }

    let mismatch = verify_duration_halving(240, 480, 960);
    assert!(matches!(
        mismatch,
        Err(TremoloSpecError::DurationHalvingMismatch { .. })
    ));
}

#[test]
fn expand_single_and_fingered_density_reports() {
    let metrics = EngravingMetrics::default();
    let single = sample_single_input(2, 120.0);
    let single_report = expand_single_note_tremolo(&single, &metrics);
    assert!(single_report.is_ok());
    if let Ok(report) = single_report {
        assert_eq!(report.total_events, 4);
        assert!((report.events_per_beat - 4.0).abs() < 1e-6);
        assert!((report.events_per_second - 8.0).abs() < 1e-6);
        assert_eq!(report.density_level, TremoloDensityLevel::Moderate);
        assert_eq!(report.pitch_hit_counts.get(&64).copied(), Some(4));
        assert_eq!(report.unique_pitches.len(), 1);
    }

    let fingered = sample_fingered_input(BeamConnectionMode::FullyConnected, 2);
    let fingered_report = expand_fingered_tremolo(&fingered, &metrics);
    assert!(fingered_report.is_ok());
    if let Ok(report) = fingered_report {
        assert_eq!(report.total_events, 8);
        assert_eq!(report.events[0].source_side, TremoloSide::First);
        assert_eq!(report.events[1].source_side, TremoloSide::Second);
        assert_eq!(report.unique_pitches.len(), 4);
        assert_eq!(report.pitch_hit_counts.get(&60).copied(), Some(4));
        assert_eq!(report.pitch_hit_counts.get(&71).copied(), Some(4));
    }
}

#[test]
fn expand_fingered_rejects_excessive_density() {
    let metrics = EngravingMetrics::default();
    let input = FingeredTremoloInput {
        tempo_bpm: 240.0,
        ..sample_fingered_input(BeamConnectionMode::FullyConnected, 3)
    };
    let result = expand_fingered_tremolo(&input, &metrics);
    assert!(matches!(
        result,
        Err(TremoloSpecError::DensityLimitExceeded { .. })
    ));
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let err = TremoloSpecError::InvalidSlashCount { count: 4 };
    let msg = err.to_string();
    assert!(msg.contains("震音斜杠数量无效"));

    let err_empty = TremoloSpecError::EmptyChordPitches {
        side: TremoloSide::Second,
    };
    assert!(err_empty.to_string().contains("目标音组"));

    let metrics = EngravingMetrics {
        slash_angle_deg: 60.0,
        ..EngravingMetrics::default()
    };
    let angle_err = metrics.validate();
    assert!(matches!(
        angle_err,
        Err(TremoloSpecError::InvalidSlashAngle { .. })
    ));
}

#[test]
fn density_histogram_aggregates_reports() {
    let metrics = EngravingMetrics::default();
    let r1 = expand_single_note_tremolo(&sample_single_input(1, 60.0), &metrics);
    let r2 = expand_single_note_tremolo(&sample_single_input(2, 120.0), &metrics);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok(first), Ok(second)) = (r1, r2) {
        let hist = summarize_density_histogram(&[first, second]);
        assert_eq!(hist.get(&TremoloDensityLevel::Sparse).copied(), Some(1));
        assert_eq!(hist.get(&TremoloDensityLevel::Moderate).copied(), Some(1));
    }
}
