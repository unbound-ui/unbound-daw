use super::*;

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn error_messages_are_chinese_and_validation_rejects_bad_inputs() {
    let cases = [
        TransportClockError::InvalidSampleRate { value: 100 },
        TransportClockError::InvalidBpm {
            value_bits: f64::NAN.to_bits(),
        },
        TransportClockError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        },
        TransportClockError::EmptyTempoMap,
        TransportClockError::EmptyTimeSignatureMap,
        TransportClockError::NonMonotonicTick {
            previous: 960,
            current: 960,
        },
        TransportClockError::NonMonotonicBar {
            previous: 2,
            current: 1,
        },
        TransportClockError::MissingInitialAnchor,
        TransportClockError::InvalidLoopRange {
            start_tick: 960,
            end_tick: 960,
        },
        TransportClockError::InvalidBlockFrames,
        TransportClockError::InvalidSubdivision { value: 0 },
        TransportClockError::InvalidCountInBars { bars: 99 },
        TransportClockError::InvalidBeatIndex {
            beat: 4,
            numerator: 4,
        },
        TransportClockError::InvalidTickInBeat {
            tick_in_beat: 960,
            ticks_per_beat: 960,
        },
        TransportClockError::InvalidStateTransition {
            from: "已停止",
            to: "已暂停",
        },
        TransportClockError::NumericOverflow,
    ];
    for err in &cases {
        let msg = err.to_string();
        assert!(has_cjk(&msg));
    }

    assert!(TempoMap::new(vec![]).is_err());
    assert!(TempoMap::new(vec![TempoPoint::step(960, 120.0)]).is_err());
    assert!(TempoMap::new(vec![TempoPoint::step(0, 120.0), TempoPoint::step(0, 140.0)]).is_err());
    assert!(TempoMap::constant(0.0).is_err());
    assert!(TempoMap::constant(f64::INFINITY).is_err());
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(LoopRegion::new(true, 960, 480).is_err());
    assert!(MetronomeConfig::new(true, 0, true, 0).is_err());
    assert!(MetronomeConfig::new(true, 1, true, 17).is_err());
}

#[test]
fn constant_tempo_dual_timebase_roundtrip() -> Result<(), TransportClockError> {
    let map = TempoMap::constant(120.0)?;
    assert_eq!(map.segment_count(), 1);
    assert!((map.ticks_to_seconds(PPQ_F64) - 0.5).abs() < 1e-12);
    assert_eq!(map.ticks_to_sample_round(PPQ_F64, 48_000), 24_000);
    assert_eq!(map.ticks_to_sample_round(PPQ_F64 * 4.0, 44_100), 88_200);
    assert_eq!(map.ticks_to_sample_round(PPQ_F64 * 2.0, 96_000), 96_000);
    let back = map.samples_to_ticks(24_000.0, 48_000);
    assert!((back - PPQ_F64).abs() < 1e-9);
    Ok(())
}

#[test]
fn piecewise_linear_and_step_tempo_integral_is_invertible() -> Result<(), TransportClockError> {
    let map = TempoMap::new(vec![
        TempoPoint::step(0, 120.0),
        TempoPoint::linear(3840, 100.0),
        TempoPoint::step(7680, 160.0),
        TempoPoint::linear(11_520, 160.0),
        TempoPoint::step(15_360, 80.0),
    ])?;

    assert!((map.bpm_at_tick(1920.0) - 120.0).abs() < 1e-9);
    assert!((map.bpm_at_tick(5760.0) - 130.0).abs() < 1e-9);
    assert!((map.bpm_at_tick(9000.0) - 160.0).abs() < 1e-9);
    assert!((map.bpm_at_tick(13_440.0) - 120.0).abs() < 1e-9);

    let expected_ramp = (60.0 / (PPQ_F64 * (60.0 / 3840.0))) * (160.0_f64 / 100.0_f64).ln();
    let seg_dur = map.ticks_to_seconds(7680.0) - map.ticks_to_seconds(3840.0);
    assert!((seg_dur - expected_ramp).abs() < 1e-11);

    for tick in [
        0.0, 480.0, 3840.0, 4500.5, 7679.9, 7680.0, 10_000.0, 13_111.25, 18_000.0,
    ] {
        let secs = map.ticks_to_seconds(tick);
        let recovered = map.seconds_to_ticks(secs);
        assert!((recovered - tick).abs() < 1e-6);

        let samples = map.ticks_to_samples_f64(tick, 48_000);
        let from_samples = map.samples_to_ticks(samples, 48_000);
        assert!((from_samples - tick).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn time_signature_changes_and_boundary_alignment() -> Result<(), TransportClockError> {
    let ts_map = TimeSignatureMap::new(vec![
        TimeSignaturePoint {
            bar: 0,
            signature: TimeSignature::new(4, 4)?,
        },
        TimeSignaturePoint {
            bar: 2,
            signature: TimeSignature::new(3, 4)?,
        },
        TimeSignaturePoint {
            bar: 4,
            signature: TimeSignature::new(6, 8)?,
        },
    ])?;

    let b2 = ts_map.position_to_tick(2, 0, 0)?;
    assert_eq!(b2, 7680);
    let b4 = ts_map.position_to_tick(4, 0, 0)?;
    assert_eq!(b4, 7680 + 2 * 2880);
    let b5 = ts_map.position_to_tick(5, 0, 0)?;
    assert_eq!(b5, b4 + 6 * 480);

    let pos = ts_map.tick_to_position(b4 + 3 * 480 + 120);
    assert_eq!(pos.bar, 4);
    assert_eq!(pos.beat, 3);
    assert_eq!(pos.tick_in_beat, 120);

    assert_eq!(ts_map.align_to_bar_floor(b2 + 500), b2);
    assert_eq!(ts_map.align_to_bar_ceil(b2 + 500), b2 + 2880);
    assert_eq!(ts_map.align_to_beat_floor(b4 + 500), b4 + 480);
    assert_eq!(ts_map.align_to_beat_ceil(b4 + 500), b4 + 960);
    assert_eq!(ts_map.segment_end_bar_for_tick(0), Some(2));
    assert_eq!(ts_map.segment_end_bar_for_tick(b4), None);

    let boundaries = ts_map.bar_boundary_ticks(0, b5 + 1);
    assert_eq!(boundaries, vec![0, 3840, 7680, 10_560, 13_440, 16_320]);

    assert!(ts_map.position_to_tick(2, 3, 0).is_err());
    assert!(ts_map.position_to_tick(4, 0, 480).is_err());
    Ok(())
}

#[test]
fn beat_accent_classification_covers_simple_and_compound() -> Result<(), TransportClockError> {
    let four_four = TimeSignature::new(4, 4)?;
    assert_eq!(
        classify_beat_accent(four_four, 0, 0, true),
        BeatAccent::Downbeat
    );
    assert_eq!(
        classify_beat_accent(four_four, 1, 0, true),
        BeatAccent::WeakBeat
    );
    assert_eq!(
        classify_beat_accent(four_four, 2, 0, true),
        BeatAccent::SecondaryAccent
    );
    assert_eq!(
        classify_beat_accent(four_four, 2, 0, false),
        BeatAccent::WeakBeat
    );
    assert_eq!(
        classify_beat_accent(four_four, 0, 1, true),
        BeatAccent::Subdivision
    );

    let six_eight = TimeSignature::new(6, 8)?;
    assert!(six_eight.is_compound());
    assert_eq!(
        classify_beat_accent(six_eight, 0, 0, true),
        BeatAccent::Downbeat
    );
    assert_eq!(
        classify_beat_accent(six_eight, 1, 0, true),
        BeatAccent::WeakBeat
    );
    assert_eq!(
        classify_beat_accent(six_eight, 3, 0, true),
        BeatAccent::SecondaryAccent
    );
    assert_eq!(
        classify_beat_accent(six_eight, 5, 0, true),
        BeatAccent::WeakBeat
    );
    Ok(())
}

#[test]
fn loop_wrap_is_drift_free_over_many_iterations() -> Result<(), TransportClockError> {
    let sr = 48_000u32;
    let tempo = TempoMap::constant(127.3)?;
    let sig = TimeSignatureMap::constant(TimeSignature::new(4, 4)?)?;
    let loop_region = LoopRegion::new(true, 960, 960 + 3840)?;
    let metro = MetronomeConfig::default_enabled();
    let mut clock = TransportClock::new(sr, tempo.clone(), sig, loop_region, metro)?;

    clock.locate_tick(960);
    clock.start_play()?;

    let loop_start_s = tempo.ticks_to_samples_f64(960.0, sr);
    let loop_end_s = tempo.ticks_to_samples_f64(960.0 + 3840.0, sr);
    let loop_len_s = loop_end_s - loop_start_s;

    let total_blocks = 12_000u64;
    let block_frames = 256u64;
    let mut saw_wrap_span = false;

    for _ in 0..total_blocks {
        let out = clock.advance(block_frames)?;
        let span_sum: u64 = out.spans.iter().map(|s| s.frame_count).sum();
        assert_eq!(span_sum, block_frames);
        if out.spans.iter().any(|s| s.wrapped_before) {
            saw_wrap_span = true;
        }
        for ev in &out.events {
            assert!(ev.frame_offset < block_frames);
            assert!(!ev.is_count_in);
        }
    }

    assert!(saw_wrap_span);
    assert!(clock.loop_wrap_count() > 25);

    let total_played = (total_blocks * block_frames) as f64;
    let expected_sample = loop_start_s + (total_played % loop_len_s);
    let actual_sample = clock.current_sample_f64();
    let diff = (actual_sample - expected_sample).abs();
    let wrapped_diff = diff.min((diff - loop_len_s).abs());
    assert!(wrapped_diff < 1e-6);
    Ok(())
}

#[test]
fn count_in_transitions_mid_block_into_recording() -> Result<(), TransportClockError> {
    let sr = 48_000u32;
    let tempo = TempoMap::constant(120.0)?;
    let sig = TimeSignatureMap::constant(TimeSignature::new(4, 4)?)?;
    let metro = MetronomeConfig::new(true, 1, true, 1)?;
    let mut clock = TransportClock::new(sr, tempo, sig, LoopRegion::disabled(), metro)?;

    clock.start_record()?;
    assert_eq!(clock.state(), TransportState::CountIn);
    assert_eq!(clock.count_in_bpm(), Some(120.0));

    let mut all_events = Vec::new();
    let mut transitioned = false;
    let block = 10_000u64;

    for _ in 0..12 {
        let out = clock.advance(block)?;
        let span_sum: u64 = out.spans.iter().map(|s| s.frame_count).sum();
        assert_eq!(span_sum, block);
        if out.spans.len() == 2 && out.spans[0].is_count_in && !out.spans[1].is_count_in {
            transitioned = true;
            assert_eq!(out.spans[0].frame_count + out.spans[1].frame_count, block);
        }
        all_events.extend(out.events);
    }

    assert!(transitioned);
    assert_eq!(clock.state(), TransportState::Recording);

    let ci_events: Vec<_> = all_events.iter().filter(|e| e.is_count_in).collect();
    assert_eq!(ci_events.len(), 4);
    assert_eq!(ci_events[0].accent, BeatAccent::Downbeat);
    assert_eq!(ci_events[1].accent, BeatAccent::WeakBeat);
    assert_eq!(ci_events[2].accent, BeatAccent::SecondaryAccent);
    assert_eq!(ci_events[3].accent, BeatAccent::WeakBeat);
    assert_eq!(ci_events[0].global_sample, 0);
    assert_eq!(ci_events[1].global_sample, 24_000);
    assert_eq!(ci_events[2].global_sample, 48_000);
    assert_eq!(ci_events[3].global_sample, 72_000);

    let rec_first = all_events.iter().find(|e| !e.is_count_in);
    assert!(rec_first.is_some());
    if let Some(ev) = rec_first {
        assert_eq!(ev.global_sample, 96_000);
        assert_eq!(ev.accent, BeatAccent::Downbeat);
    }
    Ok(())
}

#[test]
fn transport_state_machine_and_subdivisions() -> Result<(), TransportClockError> {
    let sr = 48_000u32;
    let tempo = TempoMap::constant(120.0)?;
    let sig = TimeSignatureMap::constant(TimeSignature::new(4, 4)?)?;
    let metro = MetronomeConfig::new(true, 2, true, 0)?;
    let mut clock = TransportClock::new(sr, tempo, sig, LoopRegion::disabled(), metro)?;

    assert!(clock.pause().is_err());
    assert!(clock.advance(0).is_err());

    let idle_out = clock.advance(512)?;
    assert!(idle_out.spans.is_empty());
    assert!(idle_out.events.is_empty());

    clock.start_play()?;
    assert!(clock.start_record().is_err());
    assert_eq!(clock.state(), TransportState::Playing);

    let out = clock.advance(48_000)?;
    assert_eq!(out.events.len(), 4);
    assert_eq!(out.events[0].accent, BeatAccent::Downbeat);
    assert_eq!(out.events[1].accent, BeatAccent::Subdivision);
    assert_eq!(out.events[2].accent, BeatAccent::WeakBeat);
    assert_eq!(out.events[3].accent, BeatAccent::Subdivision);
    assert_eq!(out.events[1].frame_offset, 12_000);
    assert_eq!(out.events[2].frame_offset, 24_000);
    assert_eq!(out.events[3].frame_offset, 36_000);

    clock.pause()?;
    assert_eq!(clock.state(), TransportState::Paused);
    let paused_pos = clock.current_musical_position();
    assert_eq!(paused_pos.bar, 0);
    assert_eq!(paused_pos.beat, 2);

    clock.start_record()?;
    assert_eq!(clock.state(), TransportState::Recording);
    clock.stop_and_rewind(0);
    assert_eq!(clock.state(), TransportState::Stopped);
    assert_eq!(clock.current_tick_f64(), 0.0);
    Ok(())
}

#[test]
fn loop_wrap_with_non_integer_boundary_keeps_downbeat() -> Result<(), TransportClockError> {
    let sr = 48_000u32;
    let tempo = TempoMap::constant(127.3)?;
    let sig = TimeSignatureMap::constant(TimeSignature::new(4, 4)?)?;
    let loop_region = LoopRegion::new(true, 0, 3840)?;
    let metro = MetronomeConfig::default_enabled();
    let mut clock = TransportClock::new(sr, tempo.clone(), sig, loop_region, metro)?;

    clock.start_play()?;
    let loop_len_frames = tempo.ticks_to_sample_round(3840.0, sr);
    let mut downbeats = 0usize;
    let mut total = 0u64;
    while total < loop_len_frames * 4 + 512 {
        let out = clock.advance(256)?;
        downbeats += out
            .events
            .iter()
            .filter(|e| e.accent == BeatAccent::Downbeat && e.tick == 0)
            .count();
        total += 256;
    }
    assert!(downbeats >= 4);
    Ok(())
}
