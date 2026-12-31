use super::*;

fn sample_lane(
    lane_id: u16,
    base_note: u8,
    division: StepDivision,
    steps: Vec<StepCell>,
) -> SequencerLaneSpec {
    SequencerLaneSpec {
        lane_id,
        midi_channel: 0,
        base_note,
        division,
        swing_percent: 50,
        accent_boost: 20,
        ghost_scale_percent: 55,
        loop_mode: PolyrhythmLoopMode::Independent,
        muted: false,
        steps,
    }
}

#[test]
fn division_ticks_match_canonical_ppq() -> Result<(), StepSeqGateError> {
    assert_eq!(StepDivision::Quarter.ticks_at_ppq(960)?, 960);
    assert_eq!(StepDivision::Eighth.ticks_at_ppq(960)?, 480);
    assert_eq!(StepDivision::EighthTriplet.ticks_at_ppq(960)?, 320);
    assert_eq!(StepDivision::Sixteenth.ticks_at_ppq(960)?, 240);
    assert_eq!(StepDivision::SixteenthTriplet.ticks_at_ppq(960)?, 160);
    assert_eq!(StepDivision::ThirtySecond.ticks_at_ppq(960)?, 120);
    assert_eq!(StepDivision::ThirtySecondTriplet.ticks_at_ppq(960)?, 80);
    assert_eq!(StepDivision::SixtyFourth.ticks_at_ppq(960)?, 60);
    Ok(())
}

#[test]
fn polyrhythm_three_against_four_lcm() -> Result<(), StepSeqGateError> {
    let lane_a = sample_lane(
        1,
        36,
        StepDivision::Sixteenth,
        vec![StepCell::hit(100, 80), StepCell::rest(), StepCell::rest()],
    );
    let lane_b = sample_lane(
        2,
        42,
        StepDivision::Sixteenth,
        vec![
            StepCell::hit(90, 50),
            StepCell::rest(),
            StepCell::hit(80, 50),
            StepCell::rest(),
        ],
    );
    let lcm = compute_pattern_lcm_ticks(&[lane_a, lane_b], 960)?;
    assert_eq!(lcm, Some(2880));
    Ok(())
}

#[test]
fn tie_chain_extends_duration_without_retrigger() -> Result<(), StepSeqGateError> {
    let steps = vec![
        StepCell::hit(100, 100),
        StepCell::tied(100),
        StepCell::tied(50),
        StepCell::rest(),
    ];
    let lane = sample_lane(1, 60, StepDivision::Sixteenth, steps);
    let pattern = SequencerPatternSpec::canonical(1, 42, vec![lane]);
    let result = evaluate_pattern(&pattern)?;
    assert_eq!(result.lane_summaries[0].triggered_steps, 4);
    assert_eq!(result.lane_summaries[0].merged_tie_steps, 8);
    assert_eq!(result.notes[0].start_tick, 0);
    assert_eq!(result.notes[0].duration_ticks, 600);
    assert_eq!(result.notes[0].tied_steps, 2);
    Ok(())
}

#[test]
fn accent_and_ghost_velocity_clamp_correctly() {
    assert_eq!(
        compute_accented_velocity(100, AccentLevel::Normal, 20, 55),
        100
    );
    assert_eq!(
        compute_accented_velocity(100, AccentLevel::Accent, 20, 55),
        120
    );
    assert_eq!(
        compute_accented_velocity(115, AccentLevel::Accent, 20, 55),
        127
    );
    assert_eq!(
        compute_accented_velocity(100, AccentLevel::SuperAccent, 20, 55),
        127
    );
    assert_eq!(
        compute_accented_velocity(100, AccentLevel::Ghost, 20, 55),
        55
    );
    assert_eq!(compute_accented_velocity(1, AccentLevel::Ghost, 20, 10), 1);
    assert_eq!(
        compute_accented_velocity(10, AccentLevel::Accent, -30, 55),
        1
    );
}

#[test]
fn probability_and_cycle_conditions_are_deterministic() -> Result<(), StepSeqGateError> {
    let mut c_chance = StepCell::hit(100, 80);
    c_chance.probability = StepProbabilityCondition::Chance { percent: 50 };

    let mut c_every_2 = StepCell::hit(100, 80);
    c_every_2.probability = StepProbabilityCondition::EveryNCycles {
        cycle_index: 2,
        cycle_total: 2,
    };

    let mut c_fill = StepCell::hit(110, 80);
    c_fill.probability = StepProbabilityCondition::FillOnly;

    let lane = sample_lane(
        1,
        38,
        StepDivision::Quarter,
        vec![c_chance, c_every_2, c_fill],
    );
    let mut pattern = SequencerPatternSpec::canonical(3, 12345, vec![lane]);
    let run_a = evaluate_pattern(&pattern)?;
    let run_b = evaluate_pattern(&pattern)?;
    assert_eq!(run_a, run_b);

    let fill_count_off = run_a
        .notes
        .iter()
        .filter(|n| n.source_step_index == 2)
        .count();
    assert_eq!(fill_count_off, 0);

    let every_2_count = run_a
        .notes
        .iter()
        .filter(|n| n.source_step_index == 1)
        .count();
    assert_eq!(every_2_count, 2);

    pattern.fill_active = true;
    let run_fill = evaluate_pattern(&pattern)?;
    let fill_count_on = run_fill
        .notes
        .iter()
        .filter(|n| n.source_step_index == 2)
        .count();
    assert!(fill_count_on > 0);
    Ok(())
}

#[test]
fn swing_and_ratchet_emit_expected_sub_notes() -> Result<(), StepSeqGateError> {
    let mut hit_ratchet = StepCell::hit(96, 50);
    hit_ratchet.ratchet = 3;
    let mut lane = sample_lane(
        1,
        42,
        StepDivision::Sixteenth,
        vec![hit_ratchet, StepCell::hit(96, 50)],
    );
    lane.swing_percent = 66;
    let pattern = SequencerPatternSpec::canonical(1, 7, vec![lane]);
    let result = evaluate_pattern(&pattern)?;
    assert_eq!(result.notes[0].start_tick, 0);
    assert_eq!(result.notes[1].start_tick, 80);
    assert_eq!(result.notes[2].start_tick, 160);
    assert_eq!(result.notes[3].start_tick, 316);
    Ok(())
}

#[test]
fn reset_on_bar_restarts_polymetric_lane() -> Result<(), StepSeqGateError> {
    let mut lane = sample_lane(
        1,
        36,
        StepDivision::Quarter,
        vec![StepCell::hit(100, 80), StepCell::rest(), StepCell::rest()],
    );
    lane.loop_mode = PolyrhythmLoopMode::ResetOnBar;
    let pattern = SequencerPatternSpec::canonical(2, 1, vec![lane]);
    let result = evaluate_pattern(&pattern)?;
    let starts: Vec<u64> = result.notes.iter().map(|n| n.start_tick).collect();
    assert_eq!(starts, vec![0, 2880, 3840, 6720]);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let mut bad_lane = sample_lane(
        1,
        128,
        StepDivision::Sixteenth,
        vec![StepCell::hit(100, 80)],
    );
    let err = bad_lane.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("基准 MIDI 音高无效"));
    }

    bad_lane.base_note = 60;
    bad_lane.steps[0].gate_percent = 500;
    let err_gate = bad_lane.validate();
    assert!(err_gate.is_err());
    if let Err(e) = err_gate {
        assert!(e.to_string().contains("门限比例无效"));
    }

    bad_lane.steps[0].gate_percent = 100;
    bad_lane.steps[0].probability = StepProbabilityCondition::Chance { percent: 101 };
    let err_prob = bad_lane.validate();
    assert!(err_prob.is_err());
    if let Err(e) = err_prob {
        assert!(e.to_string().contains("触发概率无效"));
    }

    bad_lane.steps[0].probability = StepProbabilityCondition::Always;
    let bad_pattern = SequencerPatternSpec {
        ppq: 0,
        time_signature: TimeSignatureSpec::common_four_four(),
        master_bars: 1,
        seed: 0,
        fill_active: false,
        lanes: vec![bad_lane],
    };
    let err_ppq = evaluate_pattern(&bad_pattern);
    assert!(err_ppq.is_err());
    if let Err(e) = err_ppq {
        assert!(e.to_string().contains("无效的 PPQ 精度"));
    }
}

#[test]
fn legato_overlap_extends_beyond_step_boundary() -> Result<(), StepSeqGateError> {
    let mut cell = StepCell::hit(100, 80);
    cell.tie_mode = TieMode::LegatoOverlap;
    let lane = sample_lane(1, 64, StepDivision::Quarter, vec![cell, StepCell::rest()]);
    let pattern = SequencerPatternSpec::canonical(1, 9, vec![lane]);
    let result = evaluate_pattern(&pattern)?;
    assert_eq!(result.notes[0].duration_ticks, 1008);
    Ok(())
}

#[test]
fn muted_lane_produces_no_notes() -> Result<(), StepSeqGateError> {
    let mut lane = sample_lane(1, 60, StepDivision::Quarter, vec![StepCell::hit(100, 80)]);
    lane.muted = true;
    let pattern = SequencerPatternSpec::canonical(1, 1, vec![lane]);
    let result = evaluate_pattern(&pattern)?;
    assert!(result.notes.is_empty());
    assert_eq!(result.polymetric_lcm_ticks, None);
    Ok(())
}
