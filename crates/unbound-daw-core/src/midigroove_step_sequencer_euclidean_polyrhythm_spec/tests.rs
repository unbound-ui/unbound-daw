use super::*;

#[test]
fn bjorklund_classic_patterns_match_expected_distributions() -> Result<(), EuclideanPolyrhythmError>
{
    let tresillo = bjorklund_distribution("kick", 8, 3)?;
    assert_eq!(
        tresillo,
        vec![true, false, false, true, false, false, true, false]
    );

    let cinquillo = bjorklund_distribution("snare", 8, 5)?;
    assert_eq!(
        cinquillo,
        vec![true, false, true, true, false, true, true, false]
    );

    let e5_13 = bjorklund_distribution("rim", 13, 5)?;
    assert_eq!(e5_13.iter().filter(|v| **v).count(), 5);
    assert_eq!(e5_13.len(), 13);

    let pattern = EuclideanPattern::new("rim", 13, 5, 0)?;
    assert!(pattern.is_maximally_even());
    assert_eq!(pattern.inter_onset_intervals(), vec![3, 2, 3, 2, 3]);
    Ok(())
}

#[test]
fn bjorklund_handles_boundaries_and_rejects_invalid_counts() -> Result<(), EuclideanPolyrhythmError>
{
    assert_eq!(bjorklund_distribution("empty", 8, 0)?, vec![false; 8]);
    assert_eq!(bjorklund_distribution("full", 4, 4)?, vec![true; 4]);

    let zero_steps = bjorklund_distribution("bad", 0, 0);
    assert!(matches!(
        zero_steps,
        Err(EuclideanPolyrhythmError::InvalidStepCount { .. })
    ));

    let too_many_steps = bjorklund_distribution("bad", 257, 1);
    assert!(matches!(
        too_many_steps,
        Err(EuclideanPolyrhythmError::InvalidStepCount { .. })
    ));

    let overflow_pulses = bjorklund_distribution("bad", 5, 6);
    assert!(matches!(
        overflow_pulses,
        Err(EuclideanPolyrhythmError::InvalidPulseCount { .. })
    ));
    Ok(())
}

#[test]
fn pattern_rotation_complement_and_density_work() -> Result<(), EuclideanPolyrhythmError> {
    let base = EuclideanPattern::new("hat", 8, 3, 0)?;
    assert_eq!(base.active_indices(), vec![0, 3, 6]);
    assert_eq!(base.density_permille(), 375);

    let rotated_pos = base.rotate(2);
    assert_eq!(rotated_pos.active_indices(), vec![0, 2, 5]);
    assert!(rotated_pos.is_maximally_even());

    let rotated_neg = base.rotate(-1);
    assert_eq!(rotated_neg.active_indices(), vec![2, 5, 7]);

    let comp = base.complement();
    assert_eq!(comp.pulses(), 5);
    assert_eq!(comp.steps(), 8);
    assert_eq!(comp.active_indices(), vec![1, 2, 4, 5, 7]);
    Ok(())
}

#[test]
fn polyrhythm_lcm_periods_and_alignment_ticks() -> Result<(), EuclideanPolyrhythmError> {
    let mut config = PolyrhythmConfig::new(480, 42)?;
    let kick = PolyrhythmLane::new("kick", 36, 9, 110, StepDivision::sixteenth(), 4, 1, 0)?;
    let snare = PolyrhythmLane::new("snare", 38, 9, 100, StepDivision::sixteenth(), 3, 1, 0)?;
    let clap = PolyrhythmLane::new("clap", 39, 9, 90, StepDivision::sixteenth(), 5, 2, 0)?;

    config.add_lane(kick)?;
    config.add_lane(snare)?;
    config.add_lane(clap)?;

    assert_eq!(config.lcm_step_period()?, 60);
    assert_eq!(config.lcm_tick_period()?, 60 * 120);

    let report = config.compile_cycle(0)?;
    assert_eq!(report.total_cycle_steps, 60);
    assert_eq!(report.lane_cycles_in_master.get("kick"), Some(&15));
    assert_eq!(report.lane_cycles_in_master.get("snare"), Some(&20));
    assert_eq!(report.lane_cycles_in_master.get("clap"), Some(&12));
    assert!(report.poly_alignment_ticks.contains(&0));
    assert_eq!(report.hits_per_lane.get("kick"), Some(&15));
    assert_eq!(report.hits_per_lane.get("snare"), Some(&20));
    assert_eq!(report.hits_per_lane.get("clap"), Some(&24));
    assert_eq!(report.total_hits, 59);
    Ok(())
}

#[test]
fn probability_ratchet_accent_and_micro_offset_are_applied() -> Result<(), EuclideanPolyrhythmError>
{
    let mut config = PolyrhythmConfig::new(480, 777)?;
    config.max_micro_offset_ticks = 60;

    let mut lane = PolyrhythmLane::new("hat", 42, 9, 80, StepDivision::sixteenth(), 4, 4, 0)?;
    lane.set_modifier(
        0,
        StepModifier {
            probability_permille: 1000,
            ratchet_count: 3,
            ratchet_decay_permille: 750,
            micro_offset_ticks: 15,
            velocity_override: Some(100),
            accent: true,
            muted: false,
        },
        60,
    )?;
    lane.set_modifier(
        1,
        StepModifier {
            probability_permille: 0,
            ..StepModifier::default()
        },
        60,
    )?;
    lane.set_modifier(
        2,
        StepModifier {
            muted: true,
            ..StepModifier::default()
        },
        60,
    )?;
    lane.set_modifier(
        3,
        StepModifier {
            probability_permille: 500,
            micro_offset_ticks: -20,
            ..StepModifier::default()
        },
        60,
    )?;

    config.add_lane(lane)?;
    let report_a = config.compile_cycle(5)?;
    let report_b = config.compile_cycle(5)?;
    assert_eq!(report_a, report_b);

    let step0_hits: Vec<&TriggeredHit> = report_a
        .events
        .iter()
        .filter(|e| e.lane_step == 0)
        .collect();
    assert_eq!(step0_hits.len(), 3);
    assert_eq!(step0_hits[0].tick, 15);
    assert_eq!(step0_hits[1].tick, 55);
    assert_eq!(step0_hits[2].tick, 95);
    assert_eq!(step0_hits[0].velocity, 120);
    assert_eq!(step0_hits[1].velocity, 90);
    assert_eq!(step0_hits[2].velocity, 67);
    assert!(step0_hits[0].accented);

    assert!(report_a.events.iter().all(|e| e.lane_step != 1));
    assert!(report_a.events.iter().all(|e| e.lane_step != 2));
    Ok(())
}

#[test]
fn swing_and_mute_solo_semantics_work() -> Result<(), EuclideanPolyrhythmError> {
    let mut config = PolyrhythmConfig::new(480, 1)?;
    config.swing_permille = 550;

    let mut kick = PolyrhythmLane::new("kick", 36, 9, 100, StepDivision::eighth(), 2, 2, 0)?;
    let mut bass = PolyrhythmLane::new("bass", 36, 1, 100, StepDivision::eighth(), 2, 1, 0)?;
    bass.solo = true;
    kick.muted = false;

    config.add_lane(kick)?;
    config.add_lane(bass)?;

    let report = config.compile_cycle(0)?;
    assert_eq!(report.active_lane_count, 1);
    assert_eq!(report.hits_per_lane.get("kick"), Some(&0));
    assert_eq!(report.hits_per_lane.get("bass"), Some(&1));

    if let Some(bass_lane) = config.lanes.get_mut("bass") {
        bass_lane.solo = false;
    }
    let full = config.compile_cycle(0)?;
    assert_eq!(full.active_lane_count, 2);
    let swung_kick = full
        .events
        .iter()
        .find(|e| e.lane_id == "kick" && e.lane_step == 1);
    assert_eq!(swung_kick.map(|e| e.tick), Some(240 + 24));
    Ok(())
}

#[test]
fn phase_collision_matrix_counts_shared_ticks() -> Result<(), EuclideanPolyrhythmError> {
    let mut config = PolyrhythmConfig::new(480, 99)?;
    let a = PolyrhythmLane::new("a", 36, 9, 100, StepDivision::sixteenth(), 4, 2, 0)?;
    let b = PolyrhythmLane::new("b", 38, 9, 100, StepDivision::sixteenth(), 6, 3, 0)?;
    config.add_lane(a)?;
    config.add_lane(b)?;

    let matrix = config.phase_collision_matrix()?;
    assert_eq!(
        matrix.get(&(String::from("a"), String::from("b"))),
        Some(&6)
    );
    Ok(())
}

#[test]
fn validation_rejects_bad_modifiers_duplicates_and_chinese_errors()
-> Result<(), EuclideanPolyrhythmError> {
    let mut config = PolyrhythmConfig::new(480, 123)?;
    let empty_err = config.validate();
    assert!(matches!(
        empty_err,
        Err(EuclideanPolyrhythmError::EmptySequencer)
    ));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("泳道"));
    }

    let mut lane = PolyrhythmLane::new("lead", 60, 0, 90, StepDivision::sixteenth(), 8, 3, 0)?;
    let bad_prob = lane.set_modifier(
        0,
        StepModifier {
            probability_permille: 1200,
            ..StepModifier::default()
        },
        60,
    );
    assert!(matches!(
        bad_prob,
        Err(EuclideanPolyrhythmError::InvalidProbability { .. })
    ));

    let bad_ratchet = lane.set_modifier(
        0,
        StepModifier {
            ratchet_count: 0,
            ..StepModifier::default()
        },
        60,
    );
    assert!(matches!(
        bad_ratchet,
        Err(EuclideanPolyrhythmError::InvalidRatchetCount { .. })
    ));

    let bad_offset = lane.set_modifier(
        0,
        StepModifier {
            micro_offset_ticks: 90,
            ..StepModifier::default()
        },
        60,
    );
    assert!(matches!(
        bad_offset,
        Err(EuclideanPolyrhythmError::InvalidMicroOffset { .. })
    ));

    let dup_a = lane.clone();
    config.add_lane(lane)?;
    let dup_err = config.add_lane(dup_a);
    assert!(matches!(
        dup_err,
        Err(EuclideanPolyrhythmError::DuplicateLaneId { .. })
    ));
    Ok(())
}

#[test]
fn compile_range_and_deterministic_probability_variance() -> Result<(), EuclideanPolyrhythmError> {
    let mut config = PolyrhythmConfig::new(480, 2027)?;
    let mut lane = PolyrhythmLane::new("perc", 50, 9, 95, StepDivision::sixteenth(), 8, 5, 1)?;
    for step in 0..8 {
        lane.set_modifier(
            step,
            StepModifier {
                probability_permille: 500,
                ..StepModifier::default()
            },
            240,
        )?;
    }
    config.add_lane(lane)?;
    let range = config.compile_range(0, 6)?;
    assert_eq!(range.len(), 6);
    assert!(range.iter().any(|r| r.total_hits > 0));
    assert!(range.iter().any(|r| r.total_hits < 5));
    Ok(())
}

#[test]
fn math_helpers_gcd_lcm_and_divisions() -> Result<(), EuclideanPolyrhythmError> {
    assert_eq!(gcd_u64(12, 18), 6);
    assert_eq!(checked_lcm_u64(12, 18)?, 36);
    assert_eq!(checked_lcm_u64(0, 5)?, 0);

    let div = StepDivision::new(2, 4)?;
    assert_eq!(div.numerator, 1);
    assert_eq!(div.denominator, 2);
    assert_eq!(div.ticks_per_step(480, "test")?, 240);
    assert_eq!(
        StepDivision::triplet_eighth().ticks_per_step(480, "test")?,
        160
    );
    Ok(())
}
