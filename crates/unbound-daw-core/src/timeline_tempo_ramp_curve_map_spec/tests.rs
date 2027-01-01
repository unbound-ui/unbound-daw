use super::*;

fn assert_approx(actual: f64, expected: f64, tol: f64) -> Result<(), String> {
    let diff = (actual - expected).abs();
    if diff <= tol {
        Ok(())
    } else {
        Err(format!(
            "数值偏差超限：实际 {actual}，期望 {expected}，差值 {diff} > 容差 {tol}"
        ))
    }
}

fn map_err_str(err: TimelineTempoError) -> String {
    format!("{err}")
}

#[test]
fn test_constants_accessors() {
    assert_eq!(min_bpm(), 20.0);
    assert_eq!(max_bpm(), 999.0);
    assert_eq!(min_sample_rate(), 8_000);
    assert_eq!(max_sample_rate(), 768_000);
    assert_eq!(default_ppq(), 960);
}

#[test]
fn test_tempo_node_validation_errors_in_chinese() {
    let err_empty = TempoMap::new(vec![]);
    assert!(matches!(
        err_empty,
        Err(TimelineTempoError::EmptyTempoNodes)
    ));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("不能为空"));
    }

    let err_first = TempoMap::new(vec![TempoNode::new(1.0, 120.0, TempoCurveKind::Step)]);
    assert!(matches!(
        err_first,
        Err(TimelineTempoError::FirstTempoNodeNotZero { .. })
    ));
    if let Err(err) = err_first {
        assert!(err.to_string().contains("0.0 拍"));
    }

    let err_neg = TempoMap::new(vec![TempoNode::new(-0.5, 120.0, TempoCurveKind::Step)]);
    assert!(matches!(
        err_neg,
        Err(TimelineTempoError::NegativeBeat { .. })
    ));

    let err_nan_beat = TempoMap::new(vec![TempoNode::new(f64::NAN, 120.0, TempoCurveKind::Step)]);
    assert!(matches!(
        err_nan_beat,
        Err(TimelineTempoError::NonFiniteValue { .. })
    ));

    let err_inf_bpm = TempoMap::new(vec![TempoNode::new(
        0.0,
        f64::INFINITY,
        TempoCurveKind::Step,
    )]);
    assert!(matches!(
        err_inf_bpm,
        Err(TimelineTempoError::NonFiniteValue { .. })
    ));

    let err_low_bpm = TempoMap::constant(10.0);
    assert!(matches!(
        err_low_bpm,
        Err(TimelineTempoError::BpmOutOfRange { .. })
    ));

    let err_high_bpm = TempoMap::constant(1200.0);
    assert!(matches!(
        err_high_bpm,
        Err(TimelineTempoError::BpmOutOfRange { .. })
    ));

    let err_mono = TempoMap::new(vec![
        TempoNode::new(0.0, 120.0, TempoCurveKind::LinearRamp),
        TempoNode::new(4.0, 140.0, TempoCurveKind::Step),
        TempoNode::new(4.0, 160.0, TempoCurveKind::Step),
    ]);
    assert!(matches!(
        err_mono,
        Err(TimelineTempoError::NonMonotonicTempoBeat { .. })
    ));
}

#[test]
fn test_step_tempo_exact_bijection() -> Result<(), String> {
    let map = TempoMap::new(vec![
        TempoNode::new(0.0, 120.0, TempoCurveKind::Step),
        TempoNode::new(4.0, 60.0, TempoCurveKind::Step),
        TempoNode::new(8.0, 240.0, TempoCurveKind::Step),
    ])
    .map_err(map_err_str)?;

    assert_eq!(map.nodes().len(), 3);
    assert_approx(map.beat_to_seconds(0.0).map_err(map_err_str)?, 0.0, 1e-12)?;
    assert_approx(map.beat_to_seconds(4.0).map_err(map_err_str)?, 2.0, 1e-12)?;
    assert_approx(map.beat_to_seconds(8.0).map_err(map_err_str)?, 6.0, 1e-12)?;
    assert_approx(map.beat_to_seconds(12.0).map_err(map_err_str)?, 7.0, 1e-12)?;

    for beat in [0.0, 1.5, 4.0, 5.25, 8.0, 15.75] {
        let sec = map.beat_to_seconds(beat).map_err(map_err_str)?;
        let back = map.seconds_to_beat(sec).map_err(map_err_str)?;
        assert_approx(back, beat, 1e-12)?;
    }
    assert_approx(map.bpm_at_seconds(1.0).map_err(map_err_str)?, 120.0, 1e-12)?;
    assert_approx(map.bpm_at_seconds(3.0).map_err(map_err_str)?, 60.0, 1e-12)?;
    assert_approx(map.bpm_at_seconds(6.5).map_err(map_err_str)?, 240.0, 1e-12)?;
    Ok(())
}

#[test]
fn test_linear_ramp_analytical_log_integral_and_inverse() -> Result<(), String> {
    let map = TempoMap::new(vec![
        TempoNode::new(0.0, 60.0, TempoCurveKind::LinearRamp),
        TempoNode::new(4.0, 120.0, TempoCurveKind::LinearRamp),
        TempoNode::new(8.0, 60.0, TempoCurveKind::Step),
    ])
    .map_err(map_err_str)?;

    let expected_at_4 = (60.0 * 4.0 / 60.0) * (120.0_f64 / 60.0_f64).ln();
    let t4 = map.beat_to_seconds(4.0).map_err(map_err_str)?;
    assert_approx(t4, expected_at_4, 1e-12)?;

    let expected_at_8 = 2.0 * expected_at_4;
    let t8 = map.beat_to_seconds(8.0).map_err(map_err_str)?;
    assert_approx(t8, expected_at_8, 1e-12)?;

    assert_approx(map.bpm_at_beat(2.0).map_err(map_err_str)?, 90.0, 1e-12)?;
    assert_approx(map.bpm_at_beat(6.0).map_err(map_err_str)?, 90.0, 1e-12)?;

    for step in 0..=80 {
        let beat = f64::from(step) * 0.125;
        let sec = map.beat_to_seconds(beat).map_err(map_err_str)?;
        let recovered = map.seconds_to_beat(sec).map_err(map_err_str)?;
        assert_approx(recovered, beat, 1e-11)?;
    }

    let flat_linear = TempoMap::new(vec![
        TempoNode::new(0.0, 120.0, TempoCurveKind::LinearRamp),
        TempoNode::new(4.0, 120.0, TempoCurveKind::Step),
    ])
    .map_err(map_err_str)?;
    assert_approx(
        flat_linear.beat_to_seconds(4.0).map_err(map_err_str)?,
        2.0,
        1e-12,
    )?;
    assert_approx(
        flat_linear.seconds_to_beat(1.0).map_err(map_err_str)?,
        2.0,
        1e-12,
    )?;
    Ok(())
}

#[test]
fn test_exponential_ramp_analytical_integral_and_inverse() -> Result<(), String> {
    let map = TempoMap::new(vec![
        TempoNode::new(0.0, 60.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(4.0, 240.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(8.0, 60.0, TempoCurveKind::Step),
    ])
    .map_err(map_err_str)?;

    assert_approx(map.bpm_at_beat(2.0).map_err(map_err_str)?, 120.0, 1e-11)?;

    let expected_at_4 = (60.0 * 4.0 / (240.0_f64 / 60.0_f64).ln()) * (1.0 / 60.0 - 1.0 / 240.0);
    let t4 = map.beat_to_seconds(4.0).map_err(map_err_str)?;
    assert_approx(t4, expected_at_4, 1e-12)?;

    let expected_at_8 = 2.0 * expected_at_4;
    let t8 = map.beat_to_seconds(8.0).map_err(map_err_str)?;
    assert_approx(t8, expected_at_8, 1e-12)?;

    for step in 0..=80 {
        let beat = f64::from(step) * 0.125;
        let sec = map.beat_to_seconds(beat).map_err(map_err_str)?;
        let recovered = map.seconds_to_beat(sec).map_err(map_err_str)?;
        assert_approx(recovered, beat, 1e-11)?;
    }

    let flat_exp = TempoMap::new(vec![
        TempoNode::new(0.0, 100.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(4.0, 100.0, TempoCurveKind::Step),
    ])
    .map_err(map_err_str)?;
    assert_approx(
        flat_exp.beat_to_seconds(2.0).map_err(map_err_str)?,
        1.2,
        1e-12,
    )?;
    assert_approx(
        flat_exp.seconds_to_beat(1.2).map_err(map_err_str)?,
        2.0,
        1e-12,
    )?;
    assert_approx(
        flat_exp.bpm_at_beat(2.0).map_err(map_err_str)?,
        100.0,
        1e-12,
    )?;
    Ok(())
}

#[test]
fn test_sample_conversions_and_validation() -> Result<(), String> {
    let map = TempoMap::new(vec![
        TempoNode::new(0.0, 120.0, TempoCurveKind::LinearRamp),
        TempoNode::new(8.0, 180.0, TempoCurveKind::Step),
    ])
    .map_err(map_err_str)?;

    let sr = 48_000;
    let s_f64 = map.beat_to_sample_f64(3.5, sr).map_err(map_err_str)?;
    let back_f64 = map.sample_f64_to_beat(s_f64, sr).map_err(map_err_str)?;
    assert_approx(back_f64, 3.5, 1e-11)?;

    let sample = map.beat_to_sample(8.0, sr).map_err(map_err_str)?;
    let beat_from_int = map.sample_to_beat(sample, sr).map_err(map_err_str)?;
    assert_approx(beat_from_int, 8.0, 1e-4)?;

    assert!(matches!(
        map.beat_to_sample(1.0, 4_000),
        Err(TimelineTempoError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        map.seconds_to_beat(-1.0),
        Err(TimelineTempoError::NegativeSeconds { .. })
    ));
    assert!(matches!(
        map.seconds_to_beat(f64::NAN),
        Err(TimelineTempoError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        map.sample_f64_to_beat(-1.0, sr),
        Err(TimelineTempoError::NegativeSeconds { .. })
    ));
    assert!(matches!(
        map.sample_f64_to_beat(f64::INFINITY, sr),
        Err(TimelineTempoError::NonFiniteValue { .. })
    ));
    Ok(())
}

#[test]
fn test_time_signature_map_compound_and_bbt_roundtrip() -> Result<(), String> {
    let sig_4_4 = TimeSignature::new(4, 4).map_err(map_err_str)?;
    let sig_6_8 = TimeSignature::new(6, 8).map_err(map_err_str)?;
    let sig_3_4 = TimeSignature::new(3, 4).map_err(map_err_str)?;

    assert!(!sig_4_4.is_compound());
    assert_eq!(sig_4_4.compound_pulses_per_bar(), None);
    assert!(sig_6_8.is_compound());
    assert_eq!(sig_6_8.compound_pulses_per_bar(), Some(2));
    assert_approx(sig_6_8.quarter_notes_per_bar(), 3.0, 1e-12)?;

    let ts_map = TimeSignatureMap::new(vec![
        TimeSignatureChange::new(0, sig_4_4),
        TimeSignatureChange::new(2, sig_6_8),
        TimeSignatureChange::new(4, sig_3_4),
    ])
    .map_err(map_err_str)?;

    assert_eq!(ts_map.changes().len(), 3);
    assert_approx(ts_map.bar_to_start_beat(0), 0.0, 1e-12)?;
    assert_approx(ts_map.bar_to_start_beat(2), 8.0, 1e-12)?;
    assert_approx(ts_map.bar_to_start_beat(4), 14.0, 1e-12)?;
    assert_approx(ts_map.bar_to_start_beat(5), 17.0, 1e-12)?;

    assert_eq!(ts_map.signature_at_beat(7.5).map_err(map_err_str)?, sig_4_4);
    assert_eq!(ts_map.signature_at_beat(8.0).map_err(map_err_str)?, sig_6_8);
    assert_eq!(
        ts_map.signature_at_beat(14.0).map_err(map_err_str)?,
        sig_3_4
    );

    assert!(ts_map.is_bar_boundary(8.0).map_err(map_err_str)?);
    assert!(!ts_map.is_bar_boundary(8.5).map_err(map_err_str)?);
    assert_approx(
        ts_map.align_to_next_bar(8.0).map_err(map_err_str)?,
        8.0,
        1e-12,
    )?;
    assert_approx(
        ts_map.align_to_next_bar(8.5).map_err(map_err_str)?,
        11.0,
        1e-12,
    )?;

    let ppq = 960;
    let samples = [
        BarBeatTick::new(0, 0, 0),
        BarBeatTick::new(1, 3, 480),
        BarBeatTick::new(2, 0, 0),
        BarBeatTick::new(2, 5, 240),
        BarBeatTick::new(3, 5, 959),
        BarBeatTick::new(4, 0, 0),
        BarBeatTick::new(6, 2, 720),
    ];
    for bbt in samples {
        let beat = ts_map.bbt_to_beat(bbt, ppq).map_err(map_err_str)?;
        let roundtrip = ts_map.beat_to_bbt(beat, ppq).map_err(map_err_str)?;
        assert_eq!(roundtrip, bbt);
    }
    assert_eq!(BarBeatTick::new(2, 3, 45).display_one_based(), "3:4:045");

    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(TimelineTempoError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(TimelineTempoError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignatureMap::new(vec![]),
        Err(TimelineTempoError::EmptyTimeSignatures)
    ));
    assert!(matches!(
        TimeSignatureMap::new(vec![TimeSignatureChange::new(1, sig_4_4)]),
        Err(TimelineTempoError::FirstTimeSignatureNotZero { .. })
    ));
    assert!(matches!(
        TimeSignatureMap::new(vec![
            TimeSignatureChange::new(0, sig_4_4),
            TimeSignatureChange::new(2, sig_6_8),
            TimeSignatureChange::new(2, sig_3_4),
        ]),
        Err(TimelineTempoError::NonMonotonicTimeSignatureBar { .. })
    ));
    assert!(matches!(
        ts_map.bbt_to_beat(BarBeatTick::new(0, 4, 0), ppq),
        Err(TimelineTempoError::InvalidBbt { .. })
    ));
    assert!(matches!(
        ts_map.bbt_to_beat(BarBeatTick::new(0, 0, 0), 0),
        Err(TimelineTempoError::InvalidPpq { .. })
    ));
    Ok(())
}

#[test]
fn test_timeline_tempo_map_bbt_seconds_samples_and_grid_iter() -> Result<(), String> {
    let tempo = TempoMap::new(vec![
        TempoNode::new(0.0, 120.0, TempoCurveKind::LinearRamp),
        TempoNode::new(8.0, 180.0, TempoCurveKind::Step),
    ])
    .map_err(map_err_str)?;
    let ts = TimeSignatureMap::new(vec![
        TimeSignatureChange::new(0, TimeSignature::new(4, 4).map_err(map_err_str)?),
        TimeSignatureChange::new(1, TimeSignature::new(3, 4).map_err(map_err_str)?),
    ])
    .map_err(map_err_str)?;

    let timeline = TimelineTempoMap::new(tempo, ts, 48_000, 960).map_err(map_err_str)?;
    assert_eq!(timeline.sample_rate(), 48_000);
    assert_eq!(timeline.ppq(), 960);
    assert_eq!(timeline.tempo_map().nodes().len(), 2);
    assert_eq!(timeline.time_signatures().changes().len(), 2);

    let bbt = BarBeatTick::new(1, 2, 480);
    let sec = timeline.bbt_to_seconds(bbt).map_err(map_err_str)?;
    let bbt_from_sec = timeline.seconds_to_bbt(sec).map_err(map_err_str)?;
    assert_eq!(bbt_from_sec, bbt);

    let sample = timeline.bbt_to_sample(bbt).map_err(map_err_str)?;
    let bbt_from_sample = timeline.sample_to_bbt(sample).map_err(map_err_str)?;
    assert_eq!(bbt_from_sample, bbt);

    let grid: Vec<GridPoint> = timeline
        .iter_grid(0.0, 7.0, 2)
        .map_err(map_err_str)?
        .collect();
    assert_eq!(grid.len(), 15);
    assert_eq!(grid[0].kind, GridKind::Bar);
    assert_eq!(grid[0].bbt, BarBeatTick::new(0, 0, 0));
    assert_eq!(grid[1].kind, GridKind::Subdivision);
    assert_eq!(grid[2].kind, GridKind::Beat);
    assert_eq!(grid[8].kind, GridKind::Bar);
    assert_eq!(grid[8].bbt, BarBeatTick::new(1, 0, 0));
    assert_eq!(grid[14].kind, GridKind::Bar);
    assert_eq!(grid[14].bbt, BarBeatTick::new(2, 0, 0));
    assert!(grid[14].seconds > grid[0].seconds);
    assert!(grid[14].sample > grid[0].sample);
    assert!(grid[8].bpm > grid[0].bpm);

    assert!(matches!(
        timeline.iter_grid(5.0, 2.0, 1),
        Err(TimelineTempoError::InvalidRange { .. })
    ));
    assert!(matches!(
        timeline.iter_grid(0.0, 4.0, 0),
        Err(TimelineTempoError::InvalidSubdivision { .. })
    ));
    Ok(())
}

#[test]
fn test_reanchor_events_musical_and_linear_modes() -> Result<(), String> {
    let old_map = TimelineTempoMap::new(
        TempoMap::constant(120.0).map_err(map_err_str)?,
        TimeSignatureMap::common_time().map_err(map_err_str)?,
        48_000,
        960,
    )
    .map_err(map_err_str)?;

    let new_map = TimelineTempoMap::new(
        TempoMap::new(vec![
            TempoNode::new(0.0, 60.0, TempoCurveKind::LinearRamp),
            TempoNode::new(4.0, 120.0, TempoCurveKind::Step),
        ])
        .map_err(map_err_str)?,
        TimeSignatureMap::common_time().map_err(map_err_str)?,
        48_000,
        960,
    )
    .map_err(map_err_str)?;

    let events = vec![
        TimelineEvent::new(1, TimeAnchorMode::MusicalBeats, 4.0, 2.0),
        TimelineEvent::new(2, TimeAnchorMode::LinearSeconds, 4.0, 2.0),
    ];

    let batch = reanchor_events(&old_map, &new_map, &events).map_err(map_err_str)?;
    assert_eq!(batch.events.len(), 2);
    assert_eq!(
        batch.counts_by_mode.get(&TimeAnchorMode::MusicalBeats),
        Some(&1)
    );
    assert_eq!(
        batch.counts_by_mode.get(&TimeAnchorMode::LinearSeconds),
        Some(&1)
    );
    assert!(batch.touched_bars.contains(&1));

    let Some(midi) = batch.events.get(&1) else {
        return Err("缺少音乐节拍锚定事件 1".to_string());
    };
    assert_eq!(midi.event_id, 1);
    assert_eq!(midi.anchor_mode, TimeAnchorMode::MusicalBeats);
    assert_approx(midi.start_beat, 4.0, 1e-12)?;
    assert_approx(midi.duration_beats, 2.0, 1e-12)?;
    assert_approx(midi.duration_seconds, 1.0, 1e-12)?;
    assert_eq!(midi.duration_samples, 48_000);
    assert_eq!(midi.start_bbt, BarBeatTick::new(1, 0, 0));

    let Some(audio) = batch.events.get(&2) else {
        return Err("缺少线性时间锚定事件 2".to_string());
    };
    assert_eq!(audio.event_id, 2);
    assert_eq!(audio.anchor_mode, TimeAnchorMode::LinearSeconds);
    assert_approx(audio.start_seconds, 2.0, 1e-12)?;
    assert_approx(audio.duration_seconds, 1.0, 1e-12)?;
    assert_eq!(audio.start_sample, 96_000);
    assert_eq!(audio.duration_samples, 48_000);
    let expected_new_beat = new_map.seconds_to_beat(2.0).map_err(map_err_str)?;
    assert_approx(audio.start_beat, expected_new_beat, 1e-12)?;
    assert!(audio.duration_beats > 0.0);

    let err_dup = reanchor_events(
        &old_map,
        &new_map,
        &[
            TimelineEvent::new(9, TimeAnchorMode::MusicalBeats, 0.0, 1.0),
            TimelineEvent::new(9, TimeAnchorMode::LinearSeconds, 1.0, 1.0),
        ],
    );
    assert!(matches!(
        err_dup,
        Err(TimelineTempoError::DuplicateEventId { event_id: 9 })
    ));

    let err_dur = reanchor_events(
        &old_map,
        &new_map,
        &[TimelineEvent::new(
            10,
            TimeAnchorMode::MusicalBeats,
            0.0,
            -1.0,
        )],
    );
    assert!(matches!(
        err_dur,
        Err(TimelineTempoError::InvalidEventDuration { event_id: 10, .. })
    ));
    Ok(())
}

#[test]
fn test_all_error_variants_display_non_empty_chinese() {
    let errors = [
        TimelineTempoError::EmptyTempoNodes,
        TimelineTempoError::FirstTempoNodeNotZero { beat: 1.0 },
        TimelineTempoError::NonFiniteValue { field: "测试" },
        TimelineTempoError::NegativeBeat { beat: -1.0 },
        TimelineTempoError::NonMonotonicTempoBeat {
            prev_beat: 2.0,
            next_beat: 1.0,
        },
        TimelineTempoError::BpmOutOfRange {
            bpm: 5.0,
            min: 20.0,
            max: 999.0,
        },
        TimelineTempoError::InvalidSampleRate { sample_rate: 100 },
        TimelineTempoError::NegativeSeconds { seconds: -0.5 },
        TimelineTempoError::EmptyTimeSignatures,
        TimelineTempoError::FirstTimeSignatureNotZero { bar: 2 },
        TimelineTempoError::NonMonotonicTimeSignatureBar {
            prev_bar: 3,
            next_bar: 2,
        },
        TimelineTempoError::InvalidTimeSignature {
            numerator: 0,
            denominator: 3,
        },
        TimelineTempoError::InvalidPpq { ppq: 0 },
        TimelineTempoError::InvalidBbt {
            bar: 0,
            beat_in_bar: 5,
            tick: 0,
            max_beats: 4,
            ppq: 960,
        },
        TimelineTempoError::InvalidRange {
            start: 4.0,
            end: 2.0,
        },
        TimelineTempoError::InvalidSubdivision {
            subdivisions_per_beat: 0,
        },
        TimelineTempoError::InvalidEventDuration {
            event_id: 1,
            duration: -1.0,
        },
        TimelineTempoError::DuplicateEventId { event_id: 1 },
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}
