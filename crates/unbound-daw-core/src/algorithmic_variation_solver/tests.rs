use std::collections::{BTreeMap, BTreeSet};

use super::bjorklund::{bjorklund_pattern, bjorklund_rotated, compute_accent_mask, rotate_pattern};
use super::clip_baker::{
    BakedMidiEventKind, bake_to_midi_events, compile_pattern_table, fingerprint_baked_events,
};
use super::harmony_humanizer::{
    apply_velocity_jitter, expand_ratchet, fold_pitch_into_range, ms_to_tick_delta,
    snap_pitch_to_harmony, swing_offset_ticks,
};
use super::lsystem_engine::{expand_lsystem, interpret_lsystem};
use super::markov_walker::{MarkovWalker, SplitMix64, sanitize_and_scale_weights};
use super::variation_mutator::{
    derive_lane_seed, effective_evolution_bar, mutate_probability, mutate_rhythm_pattern,
    mutate_velocity,
};
use super::{
    AlgorithmicPatternSolver, ChordSlotInput, EvolutionInput, HumanizeInput, LSystemInput,
    LSystemRuleInput, MAX_LSYSTEM_EXPANDED_SYMBOLS, MarkovChainInput, MarkovOrder, PolymeterRatio,
    ScaleConstraintInput, SeedFreezeMask, SolvedNoteEvent, SolverLaneInput, SolverStudioInput,
    VariationSlotId,
};
use crate::tempo_map::TempoMap;
use crate::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

fn default_tempo_map() -> TempoMap {
    let bpm = BpmMilli::new(120_000).unwrap();
    let ts = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    TempoMap::constant(Timebase::new(bpm, ts))
}

fn bits_to_vec(bits: &[u8]) -> Vec<bool> {
    bits.iter().map(|b| *b != 0).collect()
}

#[test]
fn bjorklund_classic_world_rhythms() {
    let cases: &[(&str, usize, usize, &[u8])] = &[
        ("E(1,4)", 1, 4, &[1, 0, 0, 0]),
        ("E(2,5)", 2, 5, &[1, 0, 1, 0, 0]),
        ("E(3,4)", 3, 4, &[1, 1, 1, 0]),
        ("E(3,5)", 3, 5, &[1, 0, 1, 0, 1]),
        ("E(3,8)", 3, 8, &[1, 0, 0, 1, 0, 0, 1, 0]),
        ("E(4,12)", 4, 12, &[1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0]),
        ("E(5,8)", 5, 8, &[1, 0, 1, 1, 0, 1, 1, 0]),
        ("E(5,12)", 5, 12, &[1, 0, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0]),
        (
            "E(5,16)",
            5,
            16,
            &[1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 0],
        ),
        ("E(7,12)", 7, 12, &[1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 0]),
        (
            "E(7,16)",
            7,
            16,
            &[1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 1, 0],
        ),
        (
            "E(9,16)",
            9,
            16,
            &[1, 0, 1, 1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0],
        ),
    ];

    for (name, pulses, steps, expected) in cases {
        let got = bjorklund_pattern(*pulses, *steps).unwrap();
        assert_eq!(got, bits_to_vec(expected), "mismatch for {name}");
        assert_eq!(
            got.iter().filter(|b| **b).count(),
            *pulses,
            "count for {name}"
        );
    }
}

#[test]
fn bjorklund_zero_full_and_validation() {
    assert_eq!(bjorklund_pattern(0, 8).unwrap(), vec![false; 8]);
    assert_eq!(bjorklund_pattern(8, 8).unwrap(), vec![true; 8]);
    assert!(bjorklund_pattern(0, 0).is_err());
    assert!(bjorklund_pattern(1, 65).is_err());
    assert!(bjorklund_pattern(9, 8).is_err());
}

#[test]
fn bjorklund_rotation_invariance() {
    let base = bjorklund_pattern(5, 16).unwrap();
    let expected_count = base.iter().filter(|b| **b).count();
    for rot in 0..=32 {
        let rotated = bjorklund_rotated(5, 16, rot).unwrap();
        assert_eq!(rotated.len(), base.len());
        assert_eq!(rotated.iter().filter(|b| **b).count(), expected_count);
        assert_eq!(rotated, rotate_pattern(&base, rot % 16));
    }
    assert_eq!(bjorklund_rotated(5, 16, 16).unwrap(), base);
}

#[test]
fn bjorklund_accent_mask_includes_downbeat_and_extras() {
    let pattern = bjorklund_pattern(3, 8).unwrap();
    let mut extras = BTreeSet::new();
    extras.insert(3);
    extras.insert(1);
    let accents = compute_accent_mask(&pattern, &extras);
    assert!(accents[0]);
    assert!(accents[3]);
    assert!(!accents[1]);
    assert!(!accents[6]);
}

#[test]
fn polymeter_ratio_normalization_and_validation() {
    let r = PolymeterRatio::new(6, 8);
    assert!(r.validate().is_ok());
    assert_eq!(r.normalized(), PolymeterRatio::new(3, 4));
    assert!(PolymeterRatio::new(0, 4).validate().is_err());
    assert!(PolymeterRatio::new(4, 0).validate().is_err());
    assert!(PolymeterRatio::new(33, 4).validate().is_err());
}

#[test]
fn deterministic_replay_bitwise_and_fnv1a_identical() {
    let tempo = default_tempo_map();
    let mut lane0 = SolverLaneInput::simple(0, 16, 5, 60);
    lane0.evolution = EvolutionInput {
        mutation_amount: 0.35,
        evolution_cycle_bars: 4,
        drift_strength: 0.25,
    };
    lane0.humanize = HumanizeInput {
        swing_amount: 0.25,
        micro_timing_ms: 12.0,
        velocity_jitter: 8,
    };
    lane0.euclidean.ratchets.insert(0, 2);

    let mut lane1 = SolverLaneInput::simple(1, 12, 7, 48);
    lane1.euclidean.ratio = PolymeterRatio::new(3, 4);
    let input = SolverStudioInput::new(vec![lane0, lane1]);

    let run_a =
        AlgorithmicPatternSolver::solve_bar_range(&input, 0xCAFE_BABE_1234_5678, 0, 3, &tempo)
            .unwrap();
    let run_b =
        AlgorithmicPatternSolver::solve_bar_range(&input, 0xCAFE_BABE_1234_5678, 0, 3, &tempo)
            .unwrap();
    let baked_a = bake_to_midi_events(&run_a);
    let baked_b = bake_to_midi_events(&run_b);

    assert_eq!(run_a, run_b);
    assert_eq!(baked_a, baked_b);
    assert_eq!(
        fingerprint_baked_events(&baked_a),
        fingerprint_baked_events(&baked_b)
    );
}

#[test]
fn markov_first_order_stationary_convergence() {
    let mut matrix = BTreeMap::new();
    matrix.insert(vec![0], vec![0.2, 0.8]);
    matrix.insert(vec![1], vec![0.4, 0.6]);

    let mc = MarkovChainInput {
        order: MarkovOrder::First,
        state_values: vec![0, 7],
        transition_matrix: matrix,
        temperature: 1.0,
        locked_states: BTreeSet::new(),
    };
    let mut walker = MarkovWalker::new(&mc).unwrap();
    let mut rng = SplitMix64::new(42);
    let mut counts = [0usize; 2];
    let steps = 20_000usize;
    for _ in 0..steps {
        let s = walker.sample_next(&mut rng).unwrap();
        counts[s] += 1;
    }

    let freq0 = (counts[0] as f64) / (steps as f64);
    let freq1 = (counts[1] as f64) / (steps as f64);
    assert!((freq0 - (1.0 / 3.0)).abs() < 0.025, "freq0={freq0}");
    assert!((freq1 - (2.0 / 3.0)).abs() < 0.025, "freq1={freq1}");
}

#[test]
fn markov_second_order_transition_sampling() {
    let mut matrix = BTreeMap::new();
    matrix.insert(vec![0, 0], vec![0.0, 1.0]);
    matrix.insert(vec![0, 1], vec![0.0, 1.0]);
    matrix.insert(vec![1, 1], vec![1.0, 0.0]);
    matrix.insert(vec![1, 0], vec![1.0, 0.0]);

    let mc = MarkovChainInput {
        order: MarkovOrder::Second,
        state_values: vec![0, 5],
        transition_matrix: matrix,
        temperature: 1.0,
        locked_states: BTreeSet::new(),
    };
    let mut walker = MarkovWalker::new(&mc).unwrap();
    let mut rng = SplitMix64::new(99);
    let mut seq = Vec::new();
    for _ in 0..10 {
        seq.push(walker.sample_next(&mut rng).unwrap());
    }
    assert_eq!(seq, vec![1, 1, 0, 0, 1, 1, 0, 0, 1, 1]);
}

#[test]
fn markov_temperature_scaling_extremes() {
    let weights = vec![0.1, 0.8, 0.1];
    let cold = sanitize_and_scale_weights(&weights, 0.05).unwrap();
    let hot = sanitize_and_scale_weights(&weights, 4.0).unwrap();

    assert!(cold[1] > 0.999);
    assert!((hot[0] - hot[2]).abs() < 1e-12);
    assert!(hot[1] < 0.6 && hot[1] > 0.35);
    assert!((hot.iter().sum::<f64>() - 1.0).abs() < 1e-9);
}

#[test]
fn markov_non_finite_weights_and_locked_state() {
    let bad_weights = vec![f64::NAN, -1.0, f64::INFINITY, 0.0];
    let sanitized = sanitize_and_scale_weights(&bad_weights, 1.0).unwrap();
    for p in &sanitized {
        assert!(p.is_finite());
        assert!((*p - 0.25).abs() < 1e-12);
    }

    assert!(sanitize_and_scale_weights(&[1.0, 2.0], f64::NAN).is_err());
    assert!(sanitize_and_scale_weights(&[1.0, 2.0], 0.01).is_err());
    assert!(sanitize_and_scale_weights(&[1.0, 2.0], 5.0).is_err());

    let mut locked = BTreeSet::new();
    locked.insert(0);
    let mut matrix = BTreeMap::new();
    matrix.insert(vec![0], vec![0.0, 1.0]);
    let mc = MarkovChainInput {
        order: MarkovOrder::First,
        state_values: vec![0, 12],
        transition_matrix: matrix,
        temperature: 1.0,
        locked_states: locked,
    };
    let mut walker = MarkovWalker::new(&mc).unwrap();
    let mut rng = SplitMix64::new(7);
    for _ in 0..20 {
        assert_eq!(walker.sample_next(&mut rng).unwrap(), 0);
    }
}

#[test]
fn lsystem_fractal_expansion_depths_one_to_six() {
    let rules = vec![
        LSystemRuleInput {
            predecessor: 'A',
            successor: "AB".to_owned(),
            enabled: true,
        },
        LSystemRuleInput {
            predecessor: 'B',
            successor: "A".to_owned(),
            enabled: true,
        },
    ];
    let expected = [
        "AB",
        "ABA",
        "ABAAB",
        "ABAABABA",
        "ABAABABAABAAB",
        "ABAABABAABAABABAABABA",
    ];
    for (i, exp) in expected.iter().enumerate() {
        let got = expand_lsystem("A", &rules, i + 1).unwrap();
        assert_eq!(got, *exp);
    }
}

#[test]
fn lsystem_hard_cap_truncation_at_2048() {
    let rules = vec![LSystemRuleInput {
        predecessor: 'F',
        successor: "FFFF".to_owned(),
        enabled: true,
    }];
    let got = expand_lsystem("F", &rules, 6).unwrap();
    assert_eq!(got.chars().count(), MAX_LSYSTEM_EXPANDED_SYMBOLS);
}

#[test]
fn lsystem_turtle_stack_guard_and_unbalanced_brackets() {
    let cfg = LSystemInput {
        axiom: "F".to_owned(),
        rules: Vec::new(),
        depth: 1,
        base_pitch: 60,
        step_semitones: 2,
        base_duration_ticks: 240,
        base_velocity: 90,
        accent_boost: 20,
    };
    let mut expr = String::new();
    for _ in 0..120 {
        expr.push('[');
    }
    expr.push_str("+!F]");
    for _ in 0..200 {
        expr.push(']');
    }
    let events = interpret_lsystem(&expr, &cfg, 36, 84);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].pitch, 62);
    assert_eq!(events[0].velocity, 110);
    assert!(events[0].accented);
}

#[test]
fn lsystem_turtle_operators_duration_rest_and_pitch() {
    let cfg = LSystemInput {
        axiom: "F".to_owned(),
        rules: Vec::new(),
        depth: 1,
        base_pitch: 60,
        step_semitones: 3,
        base_duration_ticks: 240,
        base_velocity: 80,
        accent_boost: 25,
    };
    let events = interpret_lsystem("F.+>F[<-!F].F", &cfg, 24, 96);
    assert_eq!(events.len(), 4);
    assert_eq!(events[0].step_offset_ticks, 0);
    assert_eq!(events[0].pitch, 60);
    assert_eq!(events[0].duration_ticks, 240);

    assert_eq!(events[1].step_offset_ticks, 480);
    assert_eq!(events[1].pitch, 63);
    assert_eq!(events[1].duration_ticks, 480);

    assert_eq!(events[2].step_offset_ticks, 960);
    assert_eq!(events[2].pitch, 60);
    assert_eq!(events[2].duration_ticks, 240);
    assert_eq!(events[2].velocity, 105);

    assert_eq!(events[3].step_offset_ticks, 1440);
    assert_eq!(events[3].pitch, 63);
    assert_eq!(events[3].duration_ticks, 480);
}

#[test]
fn seed_derivation_determinism_and_uniqueness() {
    let s1 = derive_lane_seed(100, 0, 0, VariationSlotId::A);
    let s2 = derive_lane_seed(100, 0, 0, VariationSlotId::A);
    let s3 = derive_lane_seed(100, 1, 0, VariationSlotId::A);
    let s4 = derive_lane_seed(100, 0, 1, VariationSlotId::A);
    let s5 = derive_lane_seed(100, 0, 0, VariationSlotId::B);
    assert_eq!(s1, s2);
    assert_ne!(s1, s3);
    assert_ne!(s1, s4);
    assert_ne!(s1, s5);
}

#[test]
fn freeze_rhythm_keeps_zero_tick_drift_at_max_mutation() {
    let tempo = default_tempo_map();
    let mut base_lane = SolverLaneInput::simple(0, 16, 5, 60);
    base_lane.freeze = SeedFreezeMask {
        freeze_rhythm: true,
        freeze_pitch: false,
        freeze_velocity: false,
        freeze_probability: true,
    };
    base_lane.evolution = EvolutionInput {
        mutation_amount: 0.0,
        evolution_cycle_bars: 0,
        drift_strength: 0.0,
    };

    let mut mutated_lane = base_lane.clone();
    mutated_lane.evolution.mutation_amount = 1.0;

    let p0 = AlgorithmicPatternSolver::solve_bar(
        &SolverStudioInput::new(vec![base_lane]),
        123,
        0,
        &tempo,
    )
    .unwrap();
    let p1 = AlgorithmicPatternSolver::solve_bar(
        &SolverStudioInput::new(vec![mutated_lane]),
        123,
        0,
        &tempo,
    )
    .unwrap();

    let ticks0: Vec<u64> = p0[0].events.iter().map(|e| e.tick.get()).collect();
    let ticks1: Vec<u64> = p1[0].events.iter().map(|e| e.tick.get()).collect();
    assert_eq!(ticks0, ticks1);
    assert_eq!(p0[0].pulses, p1[0].pulses);
}

#[test]
fn freeze_pitch_keeps_pitch_set_invariant_while_rhythm_mutates() {
    let tempo = default_tempo_map();
    let mut lane = SolverLaneInput::simple(0, 16, 6, 64);
    lane.freeze = SeedFreezeMask {
        freeze_rhythm: false,
        freeze_pitch: true,
        freeze_velocity: true,
        freeze_probability: true,
    };
    lane.evolution.mutation_amount = 1.0;

    let solved =
        AlgorithmicPatternSolver::solve_bar(&SolverStudioInput::new(vec![lane]), 777, 0, &tempo)
            .unwrap();
    for ev in &solved[0].events {
        assert_eq!(ev.pitch, 64);
    }

    let base_rhythm = bjorklund_pattern(6, 16).unwrap();
    let mut rng = SplitMix64::new(777);
    let mutated = mutate_rhythm_pattern(&base_rhythm, 1.0, false, &mut rng);
    assert_ne!(mutated, base_rhythm);
}

#[test]
fn freeze_velocity_and_probability_isolation() {
    let mut rng = SplitMix64::new(55);
    assert_eq!(mutate_velocity(92, 1.0, true, &mut rng), 92);
    assert!((mutate_probability(0.75, 1.0, true, &mut rng) - 0.75).abs() < 1e-6);

    let mut changed_vel = false;
    for _ in 0..20 {
        if mutate_velocity(92, 1.0, false, &mut rng) != 92 {
            changed_vel = true;
            break;
        }
    }
    assert!(changed_vel);
}

#[test]
fn cross_bar_evolution_cycle_reproduces() {
    assert_eq!(effective_evolution_bar(0, 4), 0);
    assert_eq!(effective_evolution_bar(4, 4), 0);
    assert_eq!(effective_evolution_bar(5, 4), 1);

    let tempo = default_tempo_map();
    let mut lane = SolverLaneInput::simple(0, 16, 5, 60);
    lane.evolution = EvolutionInput {
        mutation_amount: 0.4,
        evolution_cycle_bars: 4,
        drift_strength: 0.5,
    };
    let input = SolverStudioInput::new(vec![lane]);
    let bar0 = AlgorithmicPatternSolver::solve_bar(&input, 999, 0, &tempo).unwrap();
    let bar4 = AlgorithmicPatternSolver::solve_bar(&input, 999, 4, &tempo).unwrap();
    assert_eq!(bar0[0].seed_used, bar4[0].seed_used);
    assert_eq!(bar0[0].pulses, bar4[0].pulses);
}

#[test]
fn harmony_snap_100_percent_scale_and_range_compliance() {
    let scale = ScaleConstraintInput {
        root_pitch_class: 2,
        intervals: [0, 2, 3, 5, 7, 9, 10].into_iter().collect(),
        chord_tones: [0, 3, 7].into_iter().collect(),
        chord_tone_weight: 0.7,
        enabled: true,
    };
    let allowed: BTreeSet<u8> = scale
        .intervals
        .iter()
        .map(|iv| (scale.root_pitch_class + *iv) % 12)
        .collect();
    let mut rng = SplitMix64::new(314159);
    for p in -24..=150 {
        let snapped = snap_pitch_to_harmony(p, &scale, None, 48, 72, &mut rng);
        assert!((48..=72).contains(&snapped), "out of range: {snapped}");
        assert!(
            allowed.contains(&(snapped % 12)),
            "illegal pc for {snapped}"
        );
    }
    assert_eq!(fold_pitch_into_range(12, 48, 72), 48);
    assert_eq!(fold_pitch_into_range(120, 48, 72), 72);
}

#[test]
fn chord_progression_overrides_scale_per_bar() {
    let tempo = default_tempo_map();
    let mut lane = SolverLaneInput::simple(0, 8, 5, 60);
    lane.min_pitch = 48;
    lane.max_pitch = 84;
    lane.evolution.mutation_amount = 0.8;
    lane.scale.enabled = true;

    let mut input = SolverStudioInput::new(vec![lane]);
    input.chord_progression.push(ChordSlotInput {
        bar_offset: 0,
        root_pitch_class: 0,
        intervals: [0, 4, 7].into_iter().collect(),
    });
    input.chord_progression.push(ChordSlotInput {
        bar_offset: 1,
        root_pitch_class: 5,
        intervals: [0, 3, 7].into_iter().collect(),
    });

    let bars = AlgorithmicPatternSolver::solve_bar_range(&input, 2026, 0, 1, &tempo).unwrap();
    let bar0_allowed: BTreeSet<u8> = [0, 4, 7].into_iter().collect();
    let bar1_allowed: BTreeSet<u8> = [5, 8, 0].into_iter().collect();
    for ev in &bars[0].events {
        assert!(bar0_allowed.contains(&(ev.pitch % 12)));
    }
    for ev in &bars[1].events {
        assert!(bar1_allowed.contains(&(ev.pitch % 12)));
    }
}

#[test]
fn humanize_micro_timing_clamping_swing_and_velocity() {
    let delta_pos = ms_to_tick_delta(500.0, 120.0);
    let delta_max = ms_to_tick_delta(35.0, 120.0);
    let delta_neg = ms_to_tick_delta(-500.0, 120.0);
    assert_eq!(delta_pos, delta_max);
    assert_eq!(delta_neg, -delta_max);
    assert_eq!(ms_to_tick_delta(f64::NAN, 120.0), 0);

    assert_eq!(swing_offset_ticks(0, 240, 1.0), 0);
    assert!(swing_offset_ticks(1, 240, 1.0) > 0);

    let mut rng = SplitMix64::new(11);
    for _ in 0..50 {
        let v = apply_velocity_jitter(100, 30, &mut rng);
        assert!((1..=127).contains(&v));
    }
}

#[test]
fn ratchet_expansion_two_three_four_non_overlapping() {
    let base = SolvedNoteEvent {
        lane_index: 0,
        bar_index: 0,
        step_index: 0,
        tick: Tick::new(480),
        duration_ticks: TickDuration::new(240).unwrap(),
        pitch: 60,
        velocity: 100,
        ratchet_index: 0,
        ratchet_count: 1,
        probability_hit: true,
        micro_offset_ticks: 0,
    };
    for count in [2u8, 3, 4] {
        let sub = expand_ratchet(&base, count);
        assert_eq!(sub.len(), usize::from(count));
        let mut cursor = base.tick.get();
        let mut sum_dur = 0u64;
        for (i, ev) in sub.iter().enumerate() {
            assert_eq!(ev.ratchet_index, i as u8);
            assert_eq!(ev.ratchet_count, count);
            assert_eq!(ev.tick.get(), cursor);
            cursor = cursor.saturating_add(ev.duration_ticks.get());
            sum_dur = sum_dur.saturating_add(ev.duration_ticks.get());
        }
        assert_eq!(sum_dur, 240);
    }
}

#[test]
fn bake_to_midi_events_stable_sorting_and_compiled_table() {
    let tempo = default_tempo_map();
    let mut lane0 = SolverLaneInput::simple(0, 16, 5, 60);
    lane0.euclidean.ratchets.insert(0, 2);
    let mut lane1 = SolverLaneInput::simple(1, 12, 7, 48);
    lane1.euclidean.ratio = PolymeterRatio::new(4, 6);
    let input = SolverStudioInput::new(vec![lane0, lane1]);

    let patterns = AlgorithmicPatternSolver::solve_bar(&input, 4242, 0, &tempo).unwrap();
    let baked = bake_to_midi_events(&patterns);
    assert!(!baked.is_empty());

    for pair in baked.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        let ord = a
            .tick
            .get()
            .cmp(&b.tick.get())
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.event_kind.cmp(&b.event_kind))
            .then_with(|| a.lane_index.cmp(&b.lane_index));
        assert!(ord.is_le());
    }
    let note_ons = baked
        .iter()
        .filter(|e| e.event_kind == BakedMidiEventKind::NoteOn)
        .count();
    let note_offs = baked
        .iter()
        .filter(|e| e.event_kind == BakedMidiEventKind::NoteOff)
        .count();
    assert_eq!(note_ons, note_offs);

    let table_a = compile_pattern_table(&input, &patterns, 4242);
    let table_b = compile_pattern_table(&input, &patterns, 4242);
    assert_eq!(table_a.lane_count, 2);
    assert_eq!(table_a.lanes[1].ratio_num, 2);
    assert_eq!(table_a.lanes[1].ratio_den, 3);
    assert_eq!(table_a.checksum, table_b.checksum);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("algorithmic_variation_solver");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 8);
}
