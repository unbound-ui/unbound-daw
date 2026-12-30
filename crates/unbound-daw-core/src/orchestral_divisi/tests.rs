use std::collections::BTreeMap;

use crate::id::NoteId;
use crate::model::{MidiNote, MidiPitch, MidiVelocity};
use crate::timebase::{Tick, TickDuration};

use super::auditor::{DEFAULT_CROSSING_MIN_DURATION_TICKS, audit_orchestral_voicing};
use super::model::{
    ConflictSeverity, DivisiAssignedNote, DivisiError, DivisiStrategy, DivisiVoiceTarget,
    MAX_DIVISI_TARGETS, VoicingConflictKind,
};
use super::splitter::{RealtimeDivisiSolver, RealtimeSliceNote, split_chord_texture};

fn make_note(id: u64, start: u64, duration: u64, pitch: u8, velocity: u8) -> MidiNote {
    let pitch_val = match MidiPitch::new(pitch) {
        Ok(v) => v,
        Err(_) => unreachable!(),
    };
    let vel_val = match MidiVelocity::new(velocity) {
        Ok(v) => v,
        Err(_) => unreachable!(),
    };
    let dur_val = match TickDuration::new(duration) {
        Ok(v) => v,
        Err(_) => unreachable!(),
    };
    MidiNote {
        id: NoteId::new(id),
        start_offset: Tick::new(start),
        duration: dur_val,
        pitch: pitch_val,
        velocity: vel_val,
        extra_fields: BTreeMap::new(),
    }
}

fn five_part_strings() -> Vec<DivisiVoiceTarget> {
    vec![
        DivisiVoiceTarget {
            section_id: "vln1".to_string(),
            display_name_zh: "第一小提琴".to_string(),
            rank_order: 1,
            players: 14,
            desks: 7,
            playable_min: 55,
            safe_min: 57,
            safe_max: 88,
            playable_max: 96,
        },
        DivisiVoiceTarget {
            section_id: "vln2".to_string(),
            display_name_zh: "第二小提琴".to_string(),
            rank_order: 2,
            players: 12,
            desks: 6,
            playable_min: 55,
            safe_min: 57,
            safe_max: 84,
            playable_max: 91,
        },
        DivisiVoiceTarget {
            section_id: "vla".to_string(),
            display_name_zh: "中提琴".to_string(),
            rank_order: 3,
            players: 10,
            desks: 5,
            playable_min: 48,
            safe_min: 50,
            safe_max: 74,
            playable_max: 81,
        },
        DivisiVoiceTarget {
            section_id: "vc".to_string(),
            display_name_zh: "大提琴".to_string(),
            rank_order: 4,
            players: 8,
            desks: 4,
            playable_min: 36,
            safe_min: 38,
            safe_max: 64,
            playable_max: 72,
        },
        DivisiVoiceTarget {
            section_id: "cb".to_string(),
            display_name_zh: "低音提琴".to_string(),
            rank_order: 5,
            players: 6,
            desks: 3,
            playable_min: 28,
            safe_min: 31,
            safe_max: 52,
            playable_max: 55,
        },
    ]
}

fn single_vln1(players: u8, desks: u8) -> Vec<DivisiVoiceTarget> {
    vec![DivisiVoiceTarget {
        section_id: "vln1".to_string(),
        display_name_zh: "第一小提琴".to_string(),
        rank_order: 1,
        players,
        desks,
        playable_min: 55,
        safe_min: 57,
        safe_max: 88,
        playable_max: 96,
    }]
}

fn total_voice_leaps(notes: &[DivisiAssignedNote]) -> u64 {
    let mut by_voice: BTreeMap<(&str, u8), Vec<(u64, u8)>> = BTreeMap::new();
    for note in notes {
        by_voice
            .entry((note.section_id.as_str(), note.sub_part_index))
            .or_default()
            .push((note.start_tick, note.pitch));
    }
    let mut total = 0u64;
    for (_, mut events) in by_voice {
        events.sort_by_key(|&(t, _)| t);
        for pair in events.windows(2) {
            total += pair[0].1.abs_diff(pair[1].1) as u64;
        }
    }
    total
}

fn greedy_center_baseline(
    chords: &[Vec<u8>],
    targets: &[DivisiVoiceTarget],
) -> Vec<DivisiAssignedNote> {
    let mut out = Vec::new();
    for (idx, chord) in chords.iter().enumerate() {
        let tick = (idx as u64) * 960;
        let mut sorted_pitches = chord.clone();
        sorted_pitches.sort_by(|a, b| b.cmp(a));
        let mut used = vec![false; targets.len()];
        for pitch in sorted_pitches {
            let mut best_idx = None;
            let mut best_dist = i64::MAX;
            for (t_idx, target) in targets.iter().enumerate() {
                if used[t_idx] {
                    continue;
                }
                let dist = (pitch as i64 - target.safe_center() as i64).abs();
                if dist < best_dist {
                    best_dist = dist;
                    best_idx = Some(t_idx);
                }
            }
            if let Some(t_idx) = best_idx {
                used[t_idx] = true;
                out.push(DivisiAssignedNote {
                    section_id: targets[t_idx].section_id.clone(),
                    sub_part_index: 0,
                    allocated_players: targets[t_idx].players,
                    pitch,
                    velocity: 90,
                    start_tick: tick,
                    duration_ticks: 960,
                });
            }
        }
    }
    out
}

#[test]
fn determinism_100_runs_bitwise_identical() {
    let targets = five_part_strings();
    let notes = vec![
        make_note(1, 0, 960, 79, 96),
        make_note(2, 0, 960, 72, 90),
        make_note(3, 0, 960, 64, 86),
        make_note(4, 0, 960, 55, 84),
        make_note(5, 0, 960, 36, 88),
        make_note(6, 960, 960, 77, 94),
        make_note(7, 960, 960, 71, 88),
        make_note(8, 960, 960, 62, 85),
        make_note(9, 960, 960, 50, 82),
        make_note(10, 960, 960, 38, 86),
    ];

    let baseline = match split_chord_texture(&notes, &targets, DivisiStrategy::SectionAutoVoicing) {
        Ok(res) => res,
        Err(err) => panic!("{err}"),
    };
    let baseline_json = match serde_json::to_string(&baseline) {
        Ok(s) => s,
        Err(err) => panic!("{err}"),
    };
    let baseline_conflicts = audit_orchestral_voicing(
        &baseline.assigned_notes,
        &targets,
        DEFAULT_CROSSING_MIN_DURATION_TICKS,
    );

    for _ in 0..100 {
        let current =
            match split_chord_texture(&notes, &targets, DivisiStrategy::SectionAutoVoicing) {
                Ok(res) => res,
                Err(err) => panic!("{err}"),
            };
        let current_json = match serde_json::to_string(&current) {
            Ok(s) => s,
            Err(err) => panic!("{err}"),
        };
        assert_eq!(current, baseline);
        assert_eq!(current_json, baseline_json);
        let current_conflicts = audit_orchestral_voicing(
            &current.assigned_notes,
            &targets,
            DEFAULT_CROSSING_MIN_DURATION_TICKS,
        );
        assert_eq!(current_conflicts, baseline_conflicts);
    }
}

#[test]
fn five_part_strings_full_coverage_and_player_conservation() {
    let targets = five_part_strings();
    let notes = vec![
        make_note(1, 0, 1920, 81, 100),
        make_note(2, 0, 1920, 72, 92),
        make_note(3, 0, 1920, 64, 88),
        make_note(4, 0, 1920, 52, 86),
        make_note(5, 0, 1920, 33, 90),
    ];

    let res = match split_chord_texture(&notes, &targets, DivisiStrategy::SectionAutoVoicing) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res.unassignable_count, 0);
    assert_eq!(res.assigned_notes.len(), 5);

    let expected_players: BTreeMap<&str, u8> = targets
        .iter()
        .map(|t| (t.section_id.as_str(), t.players))
        .collect();
    let mut sum_by_section: BTreeMap<&str, u8> = BTreeMap::new();
    for assigned in &res.assigned_notes {
        *sum_by_section
            .entry(assigned.section_id.as_str())
            .or_insert(0) += assigned.allocated_players;
    }
    assert_eq!(sum_by_section, expected_players);
}

#[test]
fn four_part_strings_over_density_auto_divisi_conserves_players() {
    let targets: Vec<DivisiVoiceTarget> = five_part_strings().into_iter().take(4).collect();
    let notes = vec![
        make_note(1, 0, 960, 84, 96),
        make_note(2, 0, 960, 79, 92),
        make_note(3, 0, 960, 72, 90),
        make_note(4, 0, 960, 67, 88),
        make_note(5, 0, 960, 60, 86),
        make_note(6, 0, 960, 48, 84),
    ];

    let res = match split_chord_texture(&notes, &targets, DivisiStrategy::SectionAutoVoicing) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res.unassignable_count, 0);
    assert_eq!(res.assigned_notes.len(), 6);

    let target_players: BTreeMap<&str, u8> = targets
        .iter()
        .map(|t| (t.section_id.as_str(), t.players))
        .collect();
    let mut actual_players: BTreeMap<&str, u8> = BTreeMap::new();
    for note in &res.assigned_notes {
        assert!(note.allocated_players > 0);
        *actual_players.entry(note.section_id.as_str()).or_insert(0) += note.allocated_players;
    }
    for (section_id, total) in actual_players {
        assert_eq!(Some(&total), target_players.get(section_id));
    }
}

#[test]
fn unison_strategy_keeps_single_part_full_players() {
    let targets = single_vln1(14, 7);
    let notes = vec![
        make_note(1, 0, 960, 76, 95),
        make_note(2, 0, 960, 72, 90),
        make_note(3, 0, 960, 67, 88),
    ];

    let res = match split_chord_texture(&notes, &targets, DivisiStrategy::Unison) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res.assigned_notes.len(), 1);
    assert_eq!(res.unassignable_count, 2);
    assert_eq!(res.assigned_notes[0].sub_part_index, 0);
    assert_eq!(res.assigned_notes[0].allocated_players, 14);
}

#[test]
fn divisi_a2_splits_even_and_odd_players() {
    let even_targets = single_vln1(14, 7);
    let chord = vec![make_note(1, 0, 960, 79, 96), make_note(2, 0, 960, 72, 90)];
    let res_even = match split_chord_texture(&chord, &even_targets, DivisiStrategy::DivisiA2) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res_even.unassignable_count, 0);
    assert_eq!(res_even.assigned_notes.len(), 2);
    assert_eq!(res_even.assigned_notes[0].allocated_players, 7);
    assert_eq!(res_even.assigned_notes[1].allocated_players, 7);

    let odd_targets = single_vln1(15, 8);
    let res_odd = match split_chord_texture(&chord, &odd_targets, DivisiStrategy::DivisiA2) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res_odd.assigned_notes[0].allocated_players, 8);
    assert_eq!(res_odd.assigned_notes[1].allocated_players, 7);

    let single = vec![make_note(3, 0, 960, 76, 92)];
    let res_single = match split_chord_texture(&single, &odd_targets, DivisiStrategy::DivisiA2) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res_single.assigned_notes.len(), 1);
    assert_eq!(res_single.assigned_notes[0].allocated_players, 15);
}

#[test]
fn divisi_a3_splits_three_way_and_conserves_players() {
    let targets = single_vln1(14, 7);
    let notes = vec![
        make_note(1, 0, 960, 81, 98),
        make_note(2, 0, 960, 76, 94),
        make_note(3, 0, 960, 72, 90),
    ];

    let res = match split_chord_texture(&notes, &targets, DivisiStrategy::DivisiA3) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res.unassignable_count, 0);
    assert_eq!(res.assigned_notes.len(), 3);
    let allocated: Vec<u8> = res
        .assigned_notes
        .iter()
        .map(|n| n.allocated_players)
        .collect();
    assert_eq!(allocated, vec![5, 5, 4]);
    assert_eq!(allocated.iter().copied().sum::<u8>(), 14);
}

#[test]
fn divisi_by_desk_allocates_by_desk_count() {
    let targets = single_vln1(14, 7);
    let four_notes = vec![
        make_note(1, 0, 960, 84, 96),
        make_note(2, 0, 960, 79, 94),
        make_note(3, 0, 960, 76, 92),
        make_note(4, 0, 960, 72, 90),
    ];
    let res = match split_chord_texture(&four_notes, &targets, DivisiStrategy::DivisiByDesk) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res.unassignable_count, 0);
    let allocated: Vec<u8> = res
        .assigned_notes
        .iter()
        .map(|n| n.allocated_players)
        .collect();
    assert_eq!(allocated, vec![4, 4, 3, 3]);
    assert_eq!(allocated.iter().copied().sum::<u8>(), 14);

    let ten_notes: Vec<MidiNote> = (0..10u8)
        .map(|i| make_note(i as u64 + 1, 0, 960, 60 + i * 2, 90))
        .collect();
    let res_overflow = match split_chord_texture(&ten_notes, &targets, DivisiStrategy::DivisiByDesk)
    {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res_overflow.assigned_notes.len(), 7);
    assert_eq!(res_overflow.unassignable_count, 3);
    let sum: u8 = res_overflow
        .assigned_notes
        .iter()
        .map(|n| n.allocated_players)
        .sum();
    assert_eq!(sum, 14);
}

#[test]
fn voice_leading_reduces_leaps_by_at_least_15_percent_vs_greedy_with_zero_crossing() {
    let targets = five_part_strings();
    let chords: Vec<Vec<u8>> = vec![
        vec![76, 72, 67, 60],
        vec![74, 71, 65, 57],
        vec![72, 69, 64, 55],
        vec![71, 67, 62, 53],
        vec![69, 65, 60, 52],
        vec![67, 64, 59, 50],
        vec![65, 62, 57, 48],
        vec![64, 60, 55, 45],
    ];

    let mut source_notes = Vec::new();
    let mut id = 1u64;
    for (bar_idx, chord) in chords.iter().enumerate() {
        let start = (bar_idx as u64) * 960;
        for &pitch in chord {
            source_notes.push(make_note(id, start, 960, pitch, 90));
            id += 1;
        }
    }

    let dp_result =
        match split_chord_texture(&source_notes, &targets, DivisiStrategy::SectionAutoVoicing) {
            Ok(v) => v,
            Err(err) => panic!("{err}"),
        };
    let greedy_notes = greedy_center_baseline(&chords, &targets);

    let dp_leaps = total_voice_leaps(&dp_result.assigned_notes);
    let greedy_leaps = total_voice_leaps(&greedy_notes);
    assert!(greedy_leaps > 0);
    assert!(
        dp_leaps * 100 <= greedy_leaps * 85,
        "dp_leaps={dp_leaps}, greedy_leaps={greedy_leaps}"
    );

    let conflicts = audit_orchestral_voicing(
        &dp_result.assigned_notes,
        &targets,
        DEFAULT_CROSSING_MIN_DURATION_TICKS,
    );
    let crossing_count = conflicts
        .iter()
        .filter(|c| c.kind == VoicingConflictKind::VoiceCrossing)
        .count();
    assert_eq!(crossing_count, 0);
}

#[test]
fn realtime_and_offline_solvers_produce_equivalent_assignments() {
    let targets = five_part_strings();
    let slice_a = vec![
        RealtimeSliceNote {
            pitch: 79,
            velocity: 95,
            is_continuation: false,
        },
        RealtimeSliceNote {
            pitch: 72,
            velocity: 90,
            is_continuation: false,
        },
        RealtimeSliceNote {
            pitch: 64,
            velocity: 88,
            is_continuation: false,
        },
        RealtimeSliceNote {
            pitch: 48,
            velocity: 85,
            is_continuation: false,
        },
    ];
    let slice_b = vec![
        RealtimeSliceNote {
            pitch: 77,
            velocity: 94,
            is_continuation: false,
        },
        RealtimeSliceNote {
            pitch: 71,
            velocity: 89,
            is_continuation: false,
        },
        RealtimeSliceNote {
            pitch: 62,
            velocity: 86,
            is_continuation: false,
        },
        RealtimeSliceNote {
            pitch: 47,
            velocity: 84,
            is_continuation: false,
        },
    ];

    let mut rt = match RealtimeDivisiSolver::new(&targets, DivisiStrategy::SectionAutoVoicing) {
        Ok(s) => s,
        Err(err) => panic!("{err}"),
    };
    let (mut rt_notes, u1) = rt.assign_simultaneity(0, 960, &slice_a);
    let (rt_b, u2) = rt.assign_simultaneity(960, 960, &slice_b);
    rt_notes.extend(rt_b);
    assert_eq!(u1 + u2, 0);

    let offline_input = vec![
        make_note(1, 0, 960, 79, 95),
        make_note(2, 0, 960, 72, 90),
        make_note(3, 0, 960, 64, 88),
        make_note(4, 0, 960, 48, 85),
        make_note(5, 960, 960, 77, 94),
        make_note(6, 960, 960, 71, 89),
        make_note(7, 960, 960, 62, 86),
        make_note(8, 960, 960, 47, 84),
    ];
    let offline =
        match split_chord_texture(&offline_input, &targets, DivisiStrategy::SectionAutoVoicing) {
            Ok(v) => v,
            Err(err) => panic!("{err}"),
        };

    assert_eq!(rt_notes, offline.assigned_notes);

    rt.reset();
    let (rt_a_again, _) = rt.assign_simultaneity(0, 960, &slice_a);
    assert_eq!(rt_a_again, rt_notes[..4]);
}

#[test]
fn staggered_polyphony_slicing_and_tie_coalescing() {
    let targets = single_vln1(12, 6);
    let notes = vec![
        make_note(1, 0, 1920, 76, 90),
        make_note(2, 0, 960, 72, 88),
        make_note(3, 960, 960, 72, 88),
    ];

    let res = match split_chord_texture(&notes, &targets, DivisiStrategy::DivisiA2) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };

    let upper: Vec<&DivisiAssignedNote> = res
        .assigned_notes
        .iter()
        .filter(|n| n.pitch == 76)
        .collect();
    let lower: Vec<&DivisiAssignedNote> = res
        .assigned_notes
        .iter()
        .filter(|n| n.pitch == 72)
        .collect();

    assert_eq!(upper.len(), 1);
    assert_eq!(upper[0].start_tick, 0);
    assert_eq!(upper[0].duration_ticks, 1920);
    assert_eq!(lower.len(), 2);
    assert_eq!(lower[0].start_tick, 0);
    assert_eq!(lower[0].duration_ticks, 960);
    assert_eq!(lower[1].start_tick, 960);
    assert_eq!(lower[1].duration_ticks, 960);
}

#[test]
fn duplicate_pitch_in_same_slice_deduplicates_max_velocity() {
    let targets = single_vln1(10, 5);
    let notes = vec![make_note(1, 0, 480, 72, 64), make_note(2, 0, 480, 72, 112)];

    let res = match split_chord_texture(&notes, &targets, DivisiStrategy::DivisiA2) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res.assigned_notes.len(), 1);
    assert_eq!(res.assigned_notes[0].velocity, 112);
    assert_eq!(res.assigned_notes[0].allocated_players, 10);
}

#[test]
fn target_order_independence_via_rank_order() {
    let forward = five_part_strings();
    let mut reversed = forward.clone();
    reversed.reverse();

    let notes = vec![
        make_note(1, 0, 960, 81, 95),
        make_note(2, 0, 960, 72, 90),
        make_note(3, 0, 960, 62, 88),
        make_note(4, 0, 960, 50, 86),
        make_note(5, 0, 960, 36, 84),
    ];

    let res_a = match split_chord_texture(&notes, &forward, DivisiStrategy::SectionAutoVoicing) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    let res_b = match split_chord_texture(&notes, &reversed, DivisiStrategy::SectionAutoVoicing) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(res_a, res_b);
}

#[test]
fn error_empty_targets_and_duplicate_id_and_zero_players() {
    let empty_err = split_chord_texture(&[], &[], DivisiStrategy::Unison);
    assert_eq!(empty_err, Err(DivisiError::EmptyTargets));

    let mut empty_id = single_vln1(10, 5);
    empty_id[0].section_id = "   ".to_string();
    assert_eq!(
        split_chord_texture(&[], &empty_id, DivisiStrategy::Unison),
        Err(DivisiError::EmptySectionId)
    );

    let mut dup = single_vln1(10, 5);
    dup.push(dup[0].clone());
    assert_eq!(
        split_chord_texture(&[], &dup, DivisiStrategy::Unison),
        Err(DivisiError::DuplicateSectionId("vln1".to_string()))
    );

    let zero_p = single_vln1(0, 0);
    assert_eq!(
        split_chord_texture(&[], &zero_p, DivisiStrategy::Unison),
        Err(DivisiError::ZeroPlayers("vln1".to_string()))
    );
}

#[test]
fn error_invalid_range_and_too_many_targets() {
    let mut bad_range = single_vln1(10, 5);
    bad_range[0].safe_min = 80;
    bad_range[0].safe_max = 70;
    assert!(matches!(
        split_chord_texture(&[], &bad_range, DivisiStrategy::Unison),
        Err(DivisiError::InvalidRange { .. })
    ));

    let mut over_127 = single_vln1(10, 5);
    over_127[0].playable_max = 128;
    assert!(matches!(
        split_chord_texture(&[], &over_127, DivisiStrategy::Unison),
        Err(DivisiError::InvalidRange { .. })
    ));

    let too_many: Vec<DivisiVoiceTarget> = (0..=MAX_DIVISI_TARGETS)
        .map(|i| DivisiVoiceTarget {
            section_id: format!("sec_{i}"),
            display_name_zh: format!("声部 {i}"),
            rank_order: i as u16,
            players: 4,
            desks: 2,
            playable_min: 48,
            safe_min: 52,
            safe_max: 76,
            playable_max: 84,
        })
        .collect();
    assert_eq!(
        split_chord_texture(&[], &too_many, DivisiStrategy::SectionAutoVoicing),
        Err(DivisiError::TooManyTargets {
            count: MAX_DIVISI_TARGETS + 1,
            max: MAX_DIVISI_TARGETS,
        })
    );
}

#[test]
fn error_tick_overflow_rejected() {
    let targets = single_vln1(10, 5);
    let notes = vec![make_note(1, u64::MAX - 10, 20, 72, 90)];
    assert_eq!(
        split_chord_texture(&notes, &targets, DivisiStrategy::Unison),
        Err(DivisiError::TickOverflow)
    );
}

#[test]
fn empty_source_notes_returns_empty_result() {
    let targets = five_part_strings();
    let res = match split_chord_texture(&[], &targets, DivisiStrategy::SectionAutoVoicing) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert!(res.assigned_notes.is_empty());
    assert_eq!(res.unassignable_count, 0);
}

#[test]
fn audit_detects_range_out_of_bounds_error() {
    let targets = single_vln1(14, 7);
    let assigned = vec![
        DivisiAssignedNote {
            section_id: "vln1".to_string(),
            sub_part_index: 0,
            allocated_players: 14,
            pitch: 48,
            velocity: 90,
            start_tick: 0,
            duration_ticks: 960,
        },
        DivisiAssignedNote {
            section_id: "vln1".to_string(),
            sub_part_index: 0,
            allocated_players: 14,
            pitch: 102,
            velocity: 90,
            start_tick: 960,
            duration_ticks: 960,
        },
    ];

    let conflicts =
        audit_orchestral_voicing(&assigned, &targets, DEFAULT_CROSSING_MIN_DURATION_TICKS);
    assert_eq!(conflicts.len(), 2);
    assert_eq!(conflicts[0].kind, VoicingConflictKind::RangeOutOfBounds);
    assert_eq!(conflicts[0].severity, ConflictSeverity::Error);
    assert!(conflicts[0].suggestion_zh.contains("上移"));
    assert_eq!(conflicts[1].kind, VoicingConflictKind::RangeOutOfBounds);
    assert_eq!(conflicts[1].severity, ConflictSeverity::Error);
    assert!(conflicts[1].suggestion_zh.contains("下移"));
}

#[test]
fn audit_detects_range_extreme_warning() {
    let targets = single_vln1(14, 7);
    let assigned = vec![
        DivisiAssignedNote {
            section_id: "vln1".to_string(),
            sub_part_index: 0,
            allocated_players: 14,
            pitch: 56,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
        DivisiAssignedNote {
            section_id: "vln1".to_string(),
            sub_part_index: 0,
            allocated_players: 14,
            pitch: 92,
            velocity: 88,
            start_tick: 960,
            duration_ticks: 960,
        },
    ];

    let conflicts =
        audit_orchestral_voicing(&assigned, &targets, DEFAULT_CROSSING_MIN_DURATION_TICKS);
    assert_eq!(conflicts.len(), 2);
    assert!(conflicts.iter().all(|c| {
        c.kind == VoicingConflictKind::RangeExtremeWarning
            && c.severity == ConflictSeverity::Warning
    }));
}

#[test]
fn audit_detects_sustained_voice_crossing_and_filters_brief_passing_tone() {
    let targets: Vec<DivisiVoiceTarget> = five_part_strings().into_iter().take(2).collect();
    let assigned = vec![
        DivisiAssignedNote {
            section_id: "vln1".to_string(),
            sub_part_index: 0,
            allocated_players: 14,
            pitch: 67,
            velocity: 90,
            start_tick: 0,
            duration_ticks: 120,
        },
        DivisiAssignedNote {
            section_id: "vln2".to_string(),
            sub_part_index: 0,
            allocated_players: 12,
            pitch: 72,
            velocity: 90,
            start_tick: 0,
            duration_ticks: 120,
        },
        DivisiAssignedNote {
            section_id: "vln1".to_string(),
            sub_part_index: 0,
            allocated_players: 14,
            pitch: 67,
            velocity: 90,
            start_tick: 960,
            duration_ticks: 480,
        },
        DivisiAssignedNote {
            section_id: "vln2".to_string(),
            sub_part_index: 0,
            allocated_players: 12,
            pitch: 72,
            velocity: 90,
            start_tick: 960,
            duration_ticks: 480,
        },
    ];

    let conflicts =
        audit_orchestral_voicing(&assigned, &targets, DEFAULT_CROSSING_MIN_DURATION_TICKS);
    let crossings: Vec<_> = conflicts
        .iter()
        .filter(|c| c.kind == VoicingConflictKind::VoiceCrossing)
        .collect();
    assert_eq!(crossings.len(), 1);
    assert_eq!(crossings[0].tick, 960);
    assert_eq!(crossings[0].primary_section_id, "vln1");
    assert_eq!(crossings[0].secondary_section_id.as_deref(), Some("vln2"));
    assert_eq!(crossings[0].pitch_a, 67);
    assert_eq!(crossings[0].pitch_b, Some(72));
}

#[test]
fn audit_detects_low_interval_mud_below_c3() {
    let targets: Vec<DivisiVoiceTarget> = five_part_strings().into_iter().skip(3).collect();
    let muddy = vec![
        DivisiAssignedNote {
            section_id: "cb".to_string(),
            sub_part_index: 0,
            allocated_players: 6,
            pitch: 38,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
        DivisiAssignedNote {
            section_id: "vc".to_string(),
            sub_part_index: 0,
            allocated_players: 8,
            pitch: 41,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
    ];

    let conflicts = audit_orchestral_voicing(&muddy, &targets, DEFAULT_CROSSING_MIN_DURATION_TICKS);
    let muds: Vec<_> = conflicts
        .iter()
        .filter(|c| c.kind == VoicingConflictKind::LowIntervalMud)
        .collect();
    assert_eq!(muds.len(), 1);
    assert_eq!(muds[0].severity, ConflictSeverity::Warning);
    assert_eq!(muds[0].pitch_a, 38);
    assert_eq!(muds[0].pitch_b, Some(41));

    let clean_open = vec![
        DivisiAssignedNote {
            section_id: "cb".to_string(),
            sub_part_index: 0,
            allocated_players: 6,
            pitch: 36,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
        DivisiAssignedNote {
            section_id: "vc".to_string(),
            sub_part_index: 0,
            allocated_players: 8,
            pitch: 48,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
    ];
    let clean_conflicts =
        audit_orchestral_voicing(&clean_open, &targets, DEFAULT_CROSSING_MIN_DURATION_TICKS);
    assert!(
        clean_conflicts
            .iter()
            .all(|c| c.kind != VoicingConflictKind::LowIntervalMud)
    );
}

#[test]
fn audit_detects_dense_register_cluster() {
    let targets = five_part_strings();
    let cluster_four = vec![
        DivisiAssignedNote {
            section_id: "vln1".to_string(),
            sub_part_index: 0,
            allocated_players: 14,
            pitch: 67,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
        DivisiAssignedNote {
            section_id: "vln2".to_string(),
            sub_part_index: 0,
            allocated_players: 12,
            pitch: 65,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
        DivisiAssignedNote {
            section_id: "vla".to_string(),
            sub_part_index: 0,
            allocated_players: 10,
            pitch: 64,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
        DivisiAssignedNote {
            section_id: "vc".to_string(),
            sub_part_index: 0,
            allocated_players: 8,
            pitch: 60,
            velocity: 88,
            start_tick: 0,
            duration_ticks: 960,
        },
    ];

    let conflicts =
        audit_orchestral_voicing(&cluster_four, &targets, DEFAULT_CROSSING_MIN_DURATION_TICKS);
    let clusters: Vec<_> = conflicts
        .iter()
        .filter(|c| c.kind == VoicingConflictKind::DenseRegisterCluster)
        .collect();
    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].severity, ConflictSeverity::Info);
    assert_eq!(clusters[0].pitch_a, 60);
    assert_eq!(clusters[0].pitch_b, Some(67));
}

#[test]
fn audit_clean_voicing_produces_zero_conflicts() {
    let targets = five_part_strings();
    let notes = vec![
        make_note(1, 0, 1920, 84, 92),
        make_note(2, 0, 1920, 76, 88),
        make_note(3, 0, 1920, 67, 86),
        make_note(4, 0, 1920, 55, 84),
        make_note(5, 0, 1920, 36, 84),
    ];
    let res = match split_chord_texture(&notes, &targets, DivisiStrategy::SectionAutoVoicing) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    let conflicts = audit_orchestral_voicing(
        &res.assigned_notes,
        &targets,
        DEFAULT_CROSSING_MIN_DURATION_TICKS,
    );
    assert!(conflicts.is_empty());
}

#[test]
fn serde_json_roundtrip_for_all_public_models() {
    let targets = five_part_strings();
    let notes = vec![
        make_note(1, 0, 960, 79, 95),
        make_note(2, 0, 960, 72, 90),
        make_note(3, 0, 960, 64, 86),
        make_note(4, 0, 960, 48, 84),
    ];
    let split = match split_chord_texture(&notes, &targets, DivisiStrategy::SectionAutoVoicing) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    let encoded = match serde_json::to_string(&split) {
        Ok(s) => s,
        Err(err) => panic!("{err}"),
    };
    let decoded: super::model::DivisiSplitResult = match serde_json::from_str(&encoded) {
        Ok(v) => v,
        Err(err) => panic!("{err}"),
    };
    assert_eq!(decoded, split);
}

#[test]
fn all_chinese_copy_contains_no_internal_jargon() {
    let strategies = [
        DivisiStrategy::Unison,
        DivisiStrategy::DivisiA2,
        DivisiStrategy::DivisiA3,
        DivisiStrategy::DivisiByDesk,
        DivisiStrategy::SectionAutoVoicing,
    ];
    for strategy in strategies {
        let label = strategy.label_zh();
        assert!(!label.is_empty());
        assert!(!label.contains("Divisi"));
        assert!(!label.contains("SectionAutoVoicing"));
    }

    let kinds = [
        VoicingConflictKind::RangeOutOfBounds,
        VoicingConflictKind::RangeExtremeWarning,
        VoicingConflictKind::VoiceCrossing,
        VoicingConflictKind::LowIntervalMud,
        VoicingConflictKind::DenseRegisterCluster,
    ];
    for kind in kinds {
        let label = kind.label_zh();
        assert!(!label.is_empty());
        assert!(!label.contains("Range"));
        assert!(!label.contains("Voice"));
    }

    let severities = [
        ConflictSeverity::Info,
        ConflictSeverity::Warning,
        ConflictSeverity::Error,
    ];
    for severity in severities {
        assert!(!severity.label_zh().is_empty());
    }
}
