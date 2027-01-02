use super::*;
use std::collections::BTreeMap;

#[test]
fn preset_tresillo_ioi_and_binary() -> Result<(), TimelineRhythmError> {
    let p = TimelinePattern::from_family(TimelineFamily::Tresillo)?;
    assert_eq!(p.steps, 8);
    assert_eq!(p.onsets, vec![0, 3, 6]);
    assert_eq!(p.inter_onset_intervals(), vec![3, 3, 2]);
    assert_eq!(p.to_binary_string(), "x..x..x.");
    Ok(())
}

#[test]
fn preset_cinquillo_and_bembe() -> Result<(), TimelineRhythmError> {
    let cin = TimelinePattern::from_family(TimelineFamily::Cinquillo)?;
    assert_eq!(cin.steps, 8);
    assert_eq!(cin.inter_onset_intervals(), vec![2, 1, 2, 1, 2]);
    assert_eq!(cin.to_binary_string(), "x.xx.xx.");

    let bembe = TimelinePattern::from_family(TimelineFamily::BembeStandard)?;
    assert_eq!(bembe.steps, 12);
    assert_eq!(bembe.onsets, vec![0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(bembe.inter_onset_intervals(), vec![2, 2, 1, 2, 2, 2, 1]);
    Ok(())
}

#[test]
fn clave_32_and_23_rotational_equivalence() -> Result<(), TimelineRhythmError> {
    let son32 = TimelinePattern::from_family(TimelineFamily::SonClave32)?;
    let son23 = TimelinePattern::from_family(TimelineFamily::SonClave23)?;
    assert_eq!(son32.is_rotational_equivalent(&son23), Some(8));
    assert_eq!(son32.rotate_right(8).onsets, son23.onsets);
    assert_eq!(son23.rotate_left(8).onsets, son32.onsets);

    let rumba32 = TimelinePattern::from_family(TimelineFamily::RumbaClave32)?;
    let rumba23 = TimelinePattern::from_family(TimelineFamily::RumbaClave23)?;
    assert_eq!(rumba32.is_rotational_equivalent(&rumba23), Some(8));
    assert_eq!(rumba32.is_rotational_equivalent(&son32), None);
    Ok(())
}

#[test]
fn binary_string_roundtrip_and_invalid_chars() -> Result<(), TimelineRhythmError> {
    let p = TimelinePattern::from_binary_string("自定义 Son", "x..x | ..x. | ..x. | x...")?;
    assert_eq!(p.steps, 16);
    assert_eq!(p.onsets, vec![0, 3, 6, 10, 12]);
    assert_eq!(p.to_binary_string(), "x..x..x...x.x...");

    assert_eq!(
        TimelinePattern::from_binary_string("空", " | _ "),
        Err(TimelineRhythmError::EmptyPattern)
    );
    assert_eq!(
        TimelinePattern::from_binary_string("非法", "x.z."),
        Err(TimelineRhythmError::InvalidBinarySymbol { ch: 'z' })
    );
    Ok(())
}

#[test]
fn signed_rotation_and_anchor_alignment() -> Result<(), TimelineRhythmError> {
    let p = TimelinePattern::from_family(TimelineFamily::Tresillo)?;
    let left2 = p.rotate_left(2);
    let signed_left2 = p.rotate_signed(-2);
    assert_eq!(left2.onsets, signed_left2.onsets);
    assert_eq!(signed_left2.rotation, -2);

    let aligned = p.shift_to_anchor(1, 0)?;
    assert_eq!(aligned.onsets, vec![0, 3, 5]);
    assert_eq!(aligned.inter_onset_intervals(), vec![3, 2, 3]);

    assert_eq!(
        p.shift_to_anchor(9, 0),
        Err(TimelineRhythmError::InvalidOnsetSelection {
            index: 9,
            onset_count: 3,
        })
    );
    assert_eq!(
        p.shift_to_anchor(0, 8),
        Err(TimelineRhythmError::InvalidStepIndex { index: 8, steps: 8 })
    );
    Ok(())
}

#[test]
fn toggle_step_and_complement() -> Result<(), TimelineRhythmError> {
    let p = TimelinePattern::from_family(TimelineFamily::Tresillo)?;
    let toggled = p.toggle_step(2)?;
    assert_eq!(toggled.onsets, vec![0, 2, 3, 6]);
    let reverted = toggled.toggle_step(2)?;
    assert_eq!(reverted.onsets, p.onsets);

    let comp = p.invert_complement()?;
    assert_eq!(comp.onsets, vec![1, 2, 4, 5, 7]);
    assert_eq!(comp.steps, 8);

    let single = TimelinePattern::new("单脉冲", 4, vec![0])?;
    assert_eq!(single.toggle_step(0), Err(TimelineRhythmError::ZeroOnsets));
    let full = TimelinePattern::new("全满", 4, vec![0, 1, 2, 3])?;
    assert_eq!(
        full.invert_complement(),
        Err(TimelineRhythmError::ZeroOnsets)
    );
    Ok(())
}

#[test]
fn necklace_canonical_matches_across_rotations() -> Result<(), TimelineRhythmError> {
    let base = TimelinePattern::from_family(TimelineFamily::BembeStandard)?;
    let (canon_a, _) = base.necklace_canonical();
    let rotated = base.rotate_right(5);
    let (canon_b, _) = rotated.necklace_canonical();
    assert_eq!(canon_a.onsets, canon_b.onsets);
    assert_eq!(canon_a.to_binary_string(), canon_b.to_binary_string());
    Ok(())
}

#[test]
fn syncopation_metrics_for_tresillo_and_bembe() -> Result<(), TimelineRhythmError> {
    let tresillo = TimelinePattern::from_family(TimelineFamily::Tresillo)?;
    let metrics = analyze_syncopation(&tresillo, 2)?;
    assert_eq!(metrics.step_count, 8);
    assert_eq!(metrics.onset_count, 3);
    assert_eq!(metrics.offbeat_count, 2);
    assert!(metrics.is_asymmetric);
    assert!(metrics.is_maximally_even);
    assert!(metrics.has_odd_cardinality);
    assert_eq!(metrics.metric_strong_steps, vec![0, 4]);
    assert_eq!(metrics.max_syncopation_distance, 2);
    assert!(metrics.lhl_syncopation_score > 0);

    let bembe = TimelinePattern::from_family(TimelineFamily::BembeStandard)?;
    let bembe_metrics = analyze_syncopation(&bembe, 4)?;
    assert!(bembe_metrics.is_maximally_even);
    assert!(bembe_metrics.is_asymmetric);
    assert_eq!(bembe_metrics.metric_strong_steps, vec![0, 3, 6, 9]);
    Ok(())
}

#[test]
fn enumerate_rotations_count_and_alignment() -> Result<(), TimelineRhythmError> {
    let son = TimelinePattern::from_family(TimelineFamily::SonClave32)?;
    let rotations = son.enumerate_rotations(4)?;
    assert_eq!(rotations.len(), 16);
    let aligned_count = rotations.iter().filter(|r| r.anchor_aligned).count();
    assert_eq!(aligned_count, son.onsets.len());
    assert_eq!(rotations[0].rotation_steps, 0);
    assert!(rotations[0].anchor_aligned);
    Ok(())
}

#[test]
fn compare_son_and_rumba_claves() -> Result<(), TimelineRhythmError> {
    let son = TimelinePattern::from_family(TimelineFamily::SonClave32)?;
    let rumba = TimelinePattern::from_family(TimelineFamily::RumbaClave32)?;
    let cmp = compare_patterns(&son, &rumba)?;
    assert_eq!(cmp.steps, 16);
    assert_eq!(cmp.hamming_distance, 2);
    assert_eq!(cmp.circular_min_hamming, 2);
    assert_eq!(cmp.shared_onsets, vec![0, 3, 10, 12]);
    assert_eq!(cmp.only_in_first, vec![6]);
    assert_eq!(cmp.only_in_second, vec![7]);
    assert!((cmp.jaccard_similarity - (4.0 / 6.0)).abs() < 1e-9);

    let tresillo = TimelinePattern::from_family(TimelineFamily::Tresillo)?;
    assert_eq!(
        compare_patterns(&son, &tresillo),
        Err(TimelineRhythmError::IncompatiblePatternLengths {
            first: 16,
            second: 8,
        })
    );
    Ok(())
}

#[test]
fn emit_midi_pulses_timing_swing_and_jitter() -> Result<(), TimelineRhythmError> {
    let son = TimelinePattern::from_family(TimelineFamily::SonClave32)?;
    let mut jitter = BTreeMap::new();
    jitter.insert(3usize, 10i64);
    let cfg = MidiPulseConfig {
        channel: 9,
        note: 75,
        accent_note: Some(76),
        tempo_bpm: 120.0,
        ticks_per_quarter: 480,
        steps_per_quarter: 4,
        cycles: 2,
        base_velocity: 90,
        accent_velocity: 120,
        ghost_velocity: 64,
        gate_ratio: 0.5,
        swing_offset_ratio: 0.1,
        humanize_tick_jitter: jitter,
    };
    let report = emit_midi_pulses(&son, &cfg, 4)?;
    assert_eq!(report.events_per_cycle, 5);
    assert_eq!(report.events.len(), 10);
    assert_eq!(report.total_ticks, 120 * 16 * 2);
    assert!((report.total_duration_ms - 4000.0).abs() < 1e-6);
    assert_eq!(report.accented_event_count, 2);

    let e0 = &report.events[0];
    assert_eq!(e0.start_tick, 0);
    assert_eq!(e0.duration_ticks, 60);
    assert_eq!(e0.velocity, 120);
    assert_eq!(e0.note, 76);
    assert!(e0.is_downbeat_anchor);
    assert!(!e0.is_syncopated);

    let e1 = &report.events[1];
    assert_eq!(e1.step_index, 3);
    assert_eq!(e1.start_tick, 360 + 12 + 10);
    assert_eq!(e1.velocity, 64);
    assert!(e1.is_syncopated);
    assert_eq!(e1.distance_to_strong_beat, 1);

    let sum_hist: usize = report.velocity_histogram.values().sum();
    assert_eq!(sum_hist, report.events.len());
    Ok(())
}

#[test]
fn config_validation_and_chinese_errors() -> Result<(), TimelineRhythmError> {
    let mut cfg = MidiPulseConfig::default();
    cfg.channel = 16;
    let err = cfg
        .validate()
        .err()
        .ok_or(TimelineRhythmError::ZeroOnsets)?;
    assert_eq!(err, TimelineRhythmError::InvalidMidiChannel { value: 16 });
    assert!(err.to_string().contains("MIDI 通道"));

    cfg = MidiPulseConfig::default();
    cfg.tempo_bpm = 0.0;
    assert_eq!(cfg.validate(), Err(TimelineRhythmError::InvalidTempoBpm));

    cfg = MidiPulseConfig::default();
    cfg.base_velocity = 0;
    assert_eq!(
        cfg.validate(),
        Err(TimelineRhythmError::InvalidVelocity { value: 0 })
    );

    cfg = MidiPulseConfig::default();
    cfg.gate_ratio = 1.5;
    assert_eq!(cfg.validate(), Err(TimelineRhythmError::InvalidGateRatio));

    cfg = MidiPulseConfig::default();
    cfg.swing_offset_ratio = 0.3;
    assert_eq!(cfg.validate(), Err(TimelineRhythmError::InvalidSwingRatio));

    assert_eq!(
        compute_metric_weights(12, 5),
        Err(TimelineRhythmError::InvalidMetricGrouping {
            steps: 12,
            group_count: 5,
        })
    );
    Ok(())
}

#[test]
fn summary_map_and_circular_distance_symmetry() -> Result<(), TimelineRhythmError> {
    assert_eq!(circular_distance(1, 7, 8), 2);
    assert_eq!(circular_distance(7, 1, 8), 2);
    assert_eq!(circular_distance(0, 4, 8), 4);
    assert_eq!(circular_distance(0, 0, 0), 0);

    let bossa = TimelinePattern::from_family(TimelineFamily::BossaNovaClave)?;
    let map = timeline_summary_map(&bossa, 4)?;
    assert_eq!(map.get("steps").map(String::as_str), Some("16"));
    assert_eq!(map.get("onsets").map(String::as_str), Some("5"));
    assert_eq!(map.get("ioi").map(String::as_str), Some("3-3-4-3-3"));
    Ok(())
}
