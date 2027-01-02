use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn sample_config(
    action_a: FollowActionKind,
    action_b: FollowActionKind,
    weight_a: u32,
    weight_b: u32,
    bars: u32,
) -> FollowActionConfig {
    FollowActionConfig {
        enabled: true,
        action_a,
        action_b,
        weight_a,
        weight_b,
        trigger_time: FollowActionTime::new(bars, 0, 0),
        linked_to_clip_length: false,
        chain_group: None,
    }
}

fn sample_track(
    slots: &[usize],
    configs: BTreeMap<usize, FollowActionConfig>,
) -> FollowActionTrackSpec {
    let mut occupied_slots = BTreeSet::new();
    for &s in slots {
        occupied_slots.insert(s);
    }
    FollowActionTrackSpec {
        track_id: String::from("track-synth-01"),
        beats_per_bar: 4,
        total_slots: 8,
        occupied_slots,
        configs,
    }
}

#[test]
fn valid_time_conversion_roundtrip() {
    let t = FollowActionTime::new(2, 3, 2);
    let total = t.to_sixteenths(0, 4);
    assert_eq!(total, Ok(46));
    let back = FollowActionTime::from_total_sixteenths(46, 4);
    assert_eq!(back, Ok(t));
}

#[test]
fn invalid_time_components_return_zh_error() {
    let bad_beat = FollowActionTime::new(0, 4, 0).to_sixteenths(1, 4);
    assert!(matches!(
        bad_beat,
        Err(FollowActionError::InvalidBeatComponent {
            slot: 1,
            beats: 4,
            beats_per_bar: 4
        })
    ));
    if let Err(err) = bad_beat {
        assert!(err.to_string().contains("拍数分量"));
    }

    let bad_sixteenth = FollowActionTime::new(0, 1, 5).to_sixteenths(2, 4);
    assert!(matches!(
        bad_sixteenth,
        Err(FollowActionError::InvalidSixteenthComponent {
            slot: 2,
            sixteenths: 5
        })
    ));
}

#[test]
fn countdown_snapshot_tracks_progress_and_due_state() {
    let cfg = sample_config(FollowActionKind::NextClip, FollowActionKind::Stop, 1, 0, 2);
    let snap_mid = evaluate_countdown(0, &cfg, 16, 0, 4);
    assert_eq!(
        snap_mid,
        Ok(CountdownSnapshot {
            total_sixteenths: 32,
            elapsed_sixteenths: 16,
            remaining_sixteenths: 16,
            remaining_time: FollowActionTime::new(1, 0, 0),
            progress_bps: 5_000,
            is_due: false,
        })
    );

    let snap_due = evaluate_countdown(0, &cfg, 40, 0, 4);
    assert_eq!(
        snap_due,
        Ok(CountdownSnapshot {
            total_sixteenths: 32,
            elapsed_sixteenths: 40,
            remaining_sixteenths: 0,
            remaining_time: FollowActionTime::new(0, 0, 0),
            progress_bps: 10_000,
            is_due: true,
        })
    );
}

#[test]
fn linked_to_clip_length_requires_nonzero_length() {
    let mut cfg = sample_config(
        FollowActionKind::NextClip,
        FollowActionKind::NoAction,
        1,
        0,
        0,
    );
    cfg.linked_to_clip_length = true;
    assert_eq!(
        countdown_sixteenths(3, &cfg, 0, 4),
        Err(FollowActionError::ZeroClipLength { slot: 3 })
    );
    assert_eq!(countdown_sixteenths(3, &cfg, 24, 4), Ok(24));
}

#[test]
fn ab_branch_selection_respects_weights_and_modulo() {
    let cfg = sample_config(
        FollowActionKind::NextClip,
        FollowActionKind::JumpToSlot(4),
        3,
        1,
        1,
    );
    assert_eq!(cfg.chance_a_bps(), 7_500);
    assert_eq!(cfg.chance_b_bps(), 2_500);

    let r0 = select_ab_branch(0, &cfg, 0);
    assert_eq!(r0.map(|s| s.branch), Ok(FollowActionBranchKind::BranchA));
    let r2 = select_ab_branch(0, &cfg, 2);
    assert_eq!(r2.map(|s| s.branch), Ok(FollowActionBranchKind::BranchA));
    let r3 = select_ab_branch(0, &cfg, 3);
    assert_eq!(
        r3.map(|s| (s.branch, s.action)),
        Ok((
            FollowActionBranchKind::BranchB,
            FollowActionKind::JumpToSlot(4)
        ))
    );
    let r4 = select_ab_branch(0, &cfg, 4);
    assert_eq!(
        r4.map(|s| (s.branch, s.normalized_roll)),
        Ok((FollowActionBranchKind::BranchA, 0))
    );
}

#[test]
fn zero_weight_is_rejected() {
    let cfg = sample_config(FollowActionKind::NextClip, FollowActionKind::Stop, 0, 0, 1);
    assert_eq!(
        select_ab_branch(2, &cfg, 0),
        Err(FollowActionError::ZeroTotalWeight { slot: 2 })
    );
    let mut configs = BTreeMap::new();
    configs.insert(0, cfg);
    let track = sample_track(&[0], configs);
    assert_eq!(
        validate_track_spec(&track),
        Err(FollowActionError::ZeroTotalWeight { slot: 0 })
    );
}

#[test]
fn validate_track_rejects_unoccupied_jump_target() {
    let mut configs = BTreeMap::new();
    configs.insert(
        0,
        sample_config(
            FollowActionKind::JumpToSlot(5),
            FollowActionKind::Stop,
            1,
            0,
            1,
        ),
    );
    let track = sample_track(&[0, 1, 2], configs);
    assert_eq!(
        validate_track_spec(&track),
        Err(FollowActionError::TargetSlotUnoccupied { slot: 0, target: 5 })
    );
}

#[test]
fn resolve_transition_variants_work_on_sparse_slots() {
    let track = sample_track(&[1, 3, 6], BTreeMap::new());
    assert_eq!(
        resolve_transition(&track, 3, FollowActionKind::PreviousClip, 0),
        Ok(ResolvedTransition::PlaySlot(1))
    );
    assert_eq!(
        resolve_transition(&track, 1, FollowActionKind::PreviousClip, 0),
        Ok(ResolvedTransition::Stop)
    );
    assert_eq!(
        resolve_transition(&track, 3, FollowActionKind::NextClip, 0),
        Ok(ResolvedTransition::PlaySlot(6))
    );
    assert_eq!(
        resolve_transition(&track, 6, FollowActionKind::NextClip, 0),
        Ok(ResolvedTransition::Stop)
    );
    assert_eq!(
        resolve_transition(&track, 3, FollowActionKind::FirstClip, 0),
        Ok(ResolvedTransition::PlaySlot(1))
    );
    assert_eq!(
        resolve_transition(&track, 3, FollowActionKind::LastClip, 0),
        Ok(ResolvedTransition::PlaySlot(6))
    );
    assert_eq!(
        resolve_transition(&track, 3, FollowActionKind::AnyClip, 4),
        Ok(ResolvedTransition::PlaySlot(3))
    );
    assert_eq!(
        resolve_transition(&track, 3, FollowActionKind::OtherClip, 0),
        Ok(ResolvedTransition::PlaySlot(1))
    );
    assert_eq!(
        resolve_transition(&track, 3, FollowActionKind::OtherClip, 1),
        Ok(ResolvedTransition::PlaySlot(6))
    );
    assert_eq!(
        resolve_transition(&track, 3, FollowActionKind::PlayAgain, 0),
        Ok(ResolvedTransition::PlaySlot(3))
    );
}

#[test]
fn detect_cycles_finds_canonical_jump_loop() {
    let mut configs = BTreeMap::new();
    configs.insert(
        0,
        sample_config(
            FollowActionKind::JumpToSlot(2),
            FollowActionKind::Stop,
            1,
            0,
            1,
        ),
    );
    configs.insert(
        2,
        sample_config(
            FollowActionKind::JumpToSlot(4),
            FollowActionKind::Stop,
            1,
            0,
            1,
        ),
    );
    configs.insert(
        4,
        sample_config(
            FollowActionKind::JumpToSlot(2),
            FollowActionKind::Stop,
            1,
            0,
            1,
        ),
    );
    let track = sample_track(&[0, 2, 4], configs);
    assert_eq!(detect_deterministic_cycles(&track), vec![vec![2, 4]]);
}

#[test]
fn trace_deterministic_chain_stops_on_cycle_and_accumulates_duration() {
    let mut configs = BTreeMap::new();
    configs.insert(
        0,
        sample_config(FollowActionKind::NextClip, FollowActionKind::Stop, 1, 0, 1),
    );
    configs.insert(
        1,
        sample_config(
            FollowActionKind::JumpToSlot(3),
            FollowActionKind::Stop,
            1,
            0,
            2,
        ),
    );
    configs.insert(
        3,
        sample_config(
            FollowActionKind::JumpToSlot(1),
            FollowActionKind::Stop,
            1,
            0,
            1,
        ),
    );
    let track = sample_track(&[0, 1, 3], configs);
    let report = trace_deterministic_chain(&track, 0, &BTreeMap::new(), 8);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.visited_slots, vec![0, 1, 3]);
        assert_eq!(r.total_sixteenths, 64);
        assert_eq!(
            r.stop_reason,
            ChainStopReason::CycleDetected { repeated_slot: 1 }
        );
    }
}

#[test]
fn trace_chain_stops_on_nondeterministic_ab_branch() {
    let mut configs = BTreeMap::new();
    configs.insert(
        0,
        sample_config(
            FollowActionKind::NextClip,
            FollowActionKind::JumpToSlot(2),
            1,
            1,
            1,
        ),
    );
    let track = sample_track(&[0, 1, 2], configs);
    let report = trace_deterministic_chain(&track, 0, &BTreeMap::new(), 5);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(
            r.stop_reason,
            ChainStopReason::NonDeterministicBranch { slot: 0 }
        );
        assert_eq!(r.steps.len(), 0);
    }
}

#[test]
fn summarize_track_action_links_merges_weighted_targets() {
    let mut configs = BTreeMap::new();
    configs.insert(
        0,
        sample_config(
            FollowActionKind::NextClip,
            FollowActionKind::JumpToSlot(4),
            1,
            1,
            1,
        ),
    );
    configs.insert(
        1,
        sample_config(
            FollowActionKind::FirstClip,
            FollowActionKind::JumpToSlot(4),
            1,
            0,
            1,
        ),
    );
    let track = sample_track(&[0, 1, 4], configs);
    let links = summarize_track_action_links(&track);
    assert!(links.is_ok());
    if let Ok(map) = links {
        assert_eq!(map.get(&0), Some(&vec![1, 4]));
        assert_eq!(map.get(&1), Some(&vec![0]));
    }
}
