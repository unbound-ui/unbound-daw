use super::*;

fn sample_polyrhythm_pattern() -> PolyrhythmPatternSpec {
    let mut pattern = PolyrhythmPatternSpec::new(480, 4, 4, 42);
    let mut kick = TrackSequencerSpec::new("kick", 9, 4, StepDivision::Quarter);
    kick.steps.insert(0, StepCell::new(36, 120));
    kick.steps.insert(2, StepCell::new(36, 110));
    let mut hat = TrackSequencerSpec::new("hat", 9, 3, StepDivision::Eighth);
    hat.steps.insert(0, StepCell::new(42, 90));
    pattern.insert_track(kick);
    pattern.insert_track(hat);
    pattern
}

#[test]
fn validates_polyrhythm_master_cycle_lcm() {
    let pattern = sample_polyrhythm_pattern();
    let summary = match summarize_pattern(&pattern) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外校验失败: {err}");
            return;
        }
    };
    assert_eq!(summary.track_count, 2);
    assert_eq!(summary.active_step_count, 3);
    assert_eq!(summary.bar_ticks, 1920);
    assert_eq!(summary.master_cycle_ticks, 5760);
    assert!(summary.has_polyrhythm);
    assert!(!summary.has_probabilistic_steps);
    assert!(!summary.has_conditional_steps);
    assert!(!summary.has_micro_offsets);
}

#[test]
fn evaluates_polyrhythm_events_independently() {
    let pattern = sample_polyrhythm_pattern();
    let events = match evaluate_pattern(&pattern, 0, 1920) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "求值失败: {err}");
            return;
        }
    };
    let hat_ticks: Vec<i64> = events
        .iter()
        .filter(|e| e.track_id == "hat")
        .map(|e| e.start_tick)
        .collect();
    assert_eq!(hat_ticks, vec![0, 720, 1440]);
    let kick_ticks: Vec<i64> = events
        .iter()
        .filter(|e| e.track_id == "kick")
        .map(|e| e.start_tick)
        .collect();
    assert_eq!(kick_ticks, vec![0, 960]);
}

#[test]
fn deterministic_probability_is_reproducible() {
    let mut pattern = PolyrhythmPatternSpec::new(480, 4, 4, 999);
    let mut snare = TrackSequencerSpec::new("snare", 9, 4, StepDivision::Quarter);
    snare.seed_salt = 17;
    snare
        .steps
        .insert(0, StepCell::new(38, 100).with_probability_bps(5000));
    snare
        .steps
        .insert(1, StepCell::new(38, 100).with_probability_bps(0));
    snare
        .steps
        .insert(2, StepCell::new(38, 100).with_probability_bps(10000));
    pattern.insert_track(snare);

    let first_run = evaluate_pattern(&pattern, 0, 1920 * 4);
    let second_run = evaluate_pattern(&pattern, 0, 1920 * 4);
    assert_eq!(first_run, second_run);

    let events = match first_run {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "概率求值失败: {err}");
            return;
        }
    };
    assert!(events.iter().all(|e| e.step_index != 1));
    assert_eq!(events.iter().filter(|e| e.step_index == 2).count(), 4);
}

#[test]
fn conditional_n_of_m_and_invert_and_fill_work() {
    let mut pattern = PolyrhythmPatternSpec::new(480, 4, 4, 7);
    let mut perc = TrackSequencerSpec::new("perc", 9, 1, StepDivision::Quarter);
    perc.steps.insert(
        0,
        StepCell::new(60, 100).with_condition(TriggerCondition::CycleRatio {
            iteration: 2,
            period: 3,
            invert: false,
        }),
    );
    pattern.insert_track(perc);

    let events = match evaluate_pattern(&pattern, 0, 480 * 6) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "条件求值失败: {err}");
            return;
        }
    };
    let loops: Vec<u64> = events.iter().map(|e| e.track_loop_index).collect();
    assert_eq!(loops, vec![1, 4]);

    if let Some(track) = pattern.tracks.get_mut("perc")
        && let Some(cell) = track.steps.get_mut(&0)
    {
        cell.condition = TriggerCondition::CycleRatio {
            iteration: 2,
            period: 3,
            invert: true,
        };
    }
    let inverted = match evaluate_pattern(&pattern, 0, 480 * 6) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "反向条件求值失败: {err}");
            return;
        }
    };
    let inv_loops: Vec<u64> = inverted.iter().map(|e| e.track_loop_index).collect();
    assert_eq!(inv_loops, vec![0, 2, 3, 5]);

    if let Some(track) = pattern.tracks.get_mut("perc")
        && let Some(cell) = track.steps.get_mut(&0)
    {
        cell.condition = TriggerCondition::Always;
        cell.fill_condition = FillCondition::FillOnly;
    }
    pattern.fill_active = false;
    assert_eq!(evaluate_pattern(&pattern, 0, 480 * 2), Ok(Vec::new()));
    pattern.fill_active = true;
    let fill_events = match evaluate_pattern(&pattern, 0, 480 * 2) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "Fill 求值失败: {err}");
            return;
        }
    };
    assert_eq!(fill_events.len(), 2);
}

#[test]
fn micro_offset_shifts_within_plus_minus_50_percent() {
    let mut pattern = PolyrhythmPatternSpec::new(480, 4, 4, 1);
    let mut clap = TrackSequencerSpec::new("clap", 9, 4, StepDivision::Quarter);
    clap.steps
        .insert(0, StepCell::new(39, 100).with_micro_offset_bps(-5000));
    clap.steps
        .insert(1, StepCell::new(39, 100).with_micro_offset_bps(5000));
    clap.steps
        .insert(2, StepCell::new(39, 100).with_micro_offset_bps(-2500));
    pattern.insert_track(clap);

    let events = match evaluate_pattern(&pattern, 0, 1920) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "微偏移求值失败: {err}");
            return;
        }
    };
    assert_eq!(events.len(), 4);
    assert_eq!(events[0].start_tick, 0);
    assert_eq!(events[0].micro_offset_ticks, -240);
    assert_eq!(events[1].start_tick, 720);
    assert_eq!(events[1].micro_offset_ticks, 240);
    assert_eq!(events[2].start_tick, 840);
    assert_eq!(events[2].micro_offset_ticks, -120);
    assert_eq!(events[3].start_tick, 1680);
    assert_eq!(events[3].base_tick, 1920);
    assert_eq!(events[3].track_loop_index, 1);
    assert_eq!(events[3].micro_offset_ticks, -240);
}

#[test]
fn phase_reset_on_bar_realigns_odd_length_track() {
    let mut pattern = PolyrhythmPatternSpec::new(480, 4, 4, 1);
    let mut bass = TrackSequencerSpec::new("bass", 0, 5, StepDivision::Quarter);
    bass.reset_policy = PhaseResetPolicy::ResetOnBar;
    bass.steps.insert(0, StepCell::new(48, 100));
    bass.steps.insert(4, StepCell::new(50, 100));
    pattern.insert_track(bass);

    let events = match evaluate_pattern(&pattern, 0, 1920 * 2) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "复位求值失败: {err}");
            return;
        }
    };
    let ticks: Vec<(i64, usize)> = events
        .iter()
        .map(|e| (e.start_tick, e.step_index))
        .collect();
    assert_eq!(ticks, vec![(0, 0), (1920, 0)]);

    let snap = match snapshot_track_phases(&pattern, 1920) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "快照失败: {err}");
            return;
        }
    };
    let bass_snap = &snap["bass"];
    assert_eq!(bass_snap.step_index, 0);
    assert!(bass_snap.is_aligned_with_bar);
}

#[test]
fn rejects_out_of_range_configurations_with_chinese_errors() {
    let mut empty = PolyrhythmPatternSpec::new(480, 4, 4, 1);
    assert_eq!(
        validate_pattern(&empty),
        Err(PolyrhythmSpecError::EmptyTrackList)
    );
    assert!(
        PolyrhythmSpecError::EmptyTrackList
            .to_string()
            .contains("轨道列表")
    );

    let bad_len = TrackSequencerSpec::new("bad", 0, 65, StepDivision::Sixteenth);
    empty.insert_track(bad_len);
    assert!(matches!(
        validate_pattern(&empty),
        Err(PolyrhythmSpecError::InvalidStepCount { step_count: 65, .. })
    ));

    let mut pattern = sample_polyrhythm_pattern();
    if let Some(track) = pattern.tracks.get_mut("kick")
        && let Some(cell) = track.steps.get_mut(&0)
    {
        cell.micro_offset_bps = 5001;
    }
    assert!(matches!(
        validate_pattern(&pattern),
        Err(PolyrhythmSpecError::InvalidMicroOffsetBps {
            micro_offset_bps: 5001,
            ..
        })
    ));

    let mut bad_ratio = sample_polyrhythm_pattern();
    if let Some(track) = bad_ratio.tracks.get_mut("kick")
        && let Some(cell) = track.steps.get_mut(&0)
    {
        cell.condition = TriggerCondition::CycleRatio {
            iteration: 4,
            period: 3,
            invert: false,
        };
    }
    assert!(matches!(
        validate_pattern(&bad_ratio),
        Err(PolyrhythmSpecError::InvalidConditionalRatio {
            iteration: 4,
            period: 3,
            ..
        })
    ));
}

#[test]
fn max_64_steps_and_custom_division_work() {
    let mut pattern = PolyrhythmPatternSpec::new(480, 4, 4, 123);
    let mut seq = TrackSequencerSpec::new(
        "seq64",
        1,
        64,
        StepDivision::Custom {
            numerator: 1,
            denominator: 4,
        },
    );
    seq.steps.insert(63, StepCell::new(64, 96));
    pattern.insert_track(seq);

    let events = match evaluate_pattern(&pattern, 0, 120 * 64) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "64步求值失败: {err}");
            return;
        }
    };
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].start_tick, 120 * 63);
    assert_eq!(events[0].step_index, 63);
}
