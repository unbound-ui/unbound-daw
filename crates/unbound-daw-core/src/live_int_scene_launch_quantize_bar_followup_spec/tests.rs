use super::*;

fn make_clip(
    track_id: u32,
    slot_index: usize,
    name: &str,
    length_beats: f64,
    local_quantize: Option<LaunchQuantize>,
    legato: bool,
    follow_action: FollowActionRule,
) -> ClipSlotSpec {
    ClipSlotSpec {
        track_id,
        slot_index,
        name: name.to_string(),
        length_beats,
        looping: true,
        local_quantize,
        legato,
        launch_mode: LaunchMode::Trigger,
        follow_action,
    }
}

#[test]
fn quantize_grid_all_variants_and_labels() {
    let sig_4_4 = TimeSignature::four_four();
    let sig_3_4 = match TimeSignature::new(3, 4) {
        Ok(s) => s,
        Err(e) => panic_free_fail(e),
    };

    assert!(LaunchQuantize::None.is_immediate());
    assert!(!LaunchQuantize::OneBeat.is_immediate());
    assert_eq!(LaunchQuantize::None.label_zh(), "无量化");
    assert_eq!(LaunchQuantize::OneBeat.label_zh(), "1拍");
    assert_eq!(LaunchQuantize::OneBar.label_zh(), "1小节");
    assert_eq!(LaunchQuantize::FourBars.label_zh(), "4小节");

    assert_eq!(
        next_launch_beat(1.37, LaunchQuantize::None, sig_4_4, 1.0e-9),
        Ok(1.37)
    );
    assert_eq!(
        next_launch_beat(1.37, LaunchQuantize::OneBeat, sig_4_4, 1.0e-9),
        Ok(2.0)
    );
    assert_eq!(
        next_launch_beat(2.0, LaunchQuantize::OneBeat, sig_4_4, 1.0e-9),
        Ok(2.0)
    );
    assert_eq!(
        next_launch_beat(1.37, LaunchQuantize::OneBar, sig_4_4, 1.0e-9),
        Ok(4.0)
    );
    assert_eq!(
        next_launch_beat(4.0, LaunchQuantize::OneBar, sig_4_4, 1.0e-9),
        Ok(4.0)
    );
    assert_eq!(
        next_launch_beat(1.37, LaunchQuantize::FourBars, sig_4_4, 1.0e-9),
        Ok(16.0)
    );
    assert_eq!(
        next_launch_beat(1.37, LaunchQuantize::OneBar, sig_3_4, 1.0e-9),
        Ok(3.0)
    );
    assert_eq!(
        next_launch_beat(1.37, LaunchQuantize::FourBars, sig_3_4, 1.0e-9),
        Ok(12.0)
    );
    assert_eq!(
        next_launch_beat(3.999_999_999_5, LaunchQuantize::OneBar, sig_4_4, 1.0e-9),
        Ok(4.0)
    );
}

#[test]
fn time_signature_and_error_messages_zh() {
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(33, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(TimeSignature::new(6, 8).is_ok());
    let sig_6_8 = match TimeSignature::new(6, 8) {
        Ok(s) => s,
        Err(e) => panic_free_fail(e),
    };
    assert!((sig_6_8.beats_per_bar() - 3.0).abs() < 1.0e-9);

    let err_ts = LaunchSpecError::InvalidTimeSignature {
        numerator: 0,
        denominator: 4,
    };
    assert!(err_ts.to_string().contains("无效拍号"));
    assert!(
        LaunchSpecError::InvalidBeatPosition { value: -1.0 }
            .to_string()
            .contains("无效拍位")
    );
    assert!(
        LaunchSpecError::InvalidFollowActionWeight
            .to_string()
            .contains("权重之和")
    );
    assert!(
        LaunchSpecError::ZeroStepSize
            .to_string()
            .contains("步长不能为零")
    );
    assert!(
        next_launch_beat(
            -0.5,
            LaunchQuantize::OneBar,
            TimeSignature::four_four(),
            1.0e-9
        )
        .is_err()
    );
    assert!(
        next_launch_beat(
            f64::NAN,
            LaunchQuantize::OneBeat,
            TimeSignature::four_four(),
            1.0e-9
        )
        .is_err()
    );
}

#[test]
fn global_and_local_quantize_override_in_scene_and_clip() {
    let mut sched =
        match SessionMatrixScheduler::new(LaunchQuantize::OneBar, TimeSignature::four_four(), 42) {
            Ok(s) => s,
            Err(e) => panic_free_fail(e),
        };
    assert!(sched.register_track(1).is_ok());
    assert!(sched.register_track(2).is_ok());
    assert!(sched.register_track(3).is_ok());
    assert!(sched.register_track(1).is_err());

    assert!(
        sched
            .register_clip(make_clip(
                1,
                0,
                "鼓组主段",
                8.0,
                None,
                false,
                FollowActionRule::disabled()
            ))
            .is_ok()
    );
    assert!(
        sched
            .register_clip(make_clip(
                2,
                0,
                "贝斯抢拍",
                4.0,
                Some(LaunchQuantize::OneBeat),
                false,
                FollowActionRule::disabled(),
            ))
            .is_ok()
    );
    assert!(
        sched
            .register_clip(make_clip(
                3,
                1,
                "其他场景片段",
                4.0,
                None,
                false,
                FollowActionRule::disabled()
            ))
            .is_ok()
    );
    assert!(
        sched
            .register_scene(SceneSpec {
                scene_index: 0,
                name: "副歌".to_string(),
                local_quantize: Some(LaunchQuantize::FourBars),
                stop_unassigned_tracks: true,
                tempo_override_bpm: Some(128.0),
            })
            .is_ok()
    );

    assert!(sched.advance_to(1.5).is_ok());
    let events = match sched.launch_scene(0) {
        Ok(ev) => ev,
        Err(e) => panic_free_fail(e),
    };
    assert_eq!(events.len(), 3);

    assert_eq!(events[0].execute_at_beat, 16.0);
    assert_eq!(events[1].execute_at_beat, 2.0);
    assert_eq!(events[2].execute_at_beat, 16.0);
    assert!(matches!(
        events[2].kind,
        ScheduledEventKind::StopTrack {
            track_id: 3,
            quantize_used: LaunchQuantize::FourBars
        }
    ));

    let rep_mid = match sched.advance_to(2.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    assert_eq!(rep_mid.launched_clips.len(), 1);
    assert_eq!(rep_mid.launched_clips[0].0, 2);

    let rep_end = match sched.advance_to(16.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    assert_eq!(rep_end.launched_clips.len(), 1);
    assert_eq!(rep_end.launched_clips[0].0, 1);
    assert!(rep_end.stopped_tracks.contains(&3));
}

#[test]
fn legato_offset_continuation_across_clip_switch() {
    let mut sched =
        match SessionMatrixScheduler::new(LaunchQuantize::OneBeat, TimeSignature::four_four(), 7) {
            Ok(s) => s,
            Err(e) => panic_free_fail(e),
        };
    assert!(
        sched
            .register_clip(make_clip(
                1,
                0,
                "铺底甲",
                8.0,
                Some(LaunchQuantize::None),
                true,
                FollowActionRule::disabled()
            ))
            .is_ok()
    );
    assert!(
        sched
            .register_clip(make_clip(
                1,
                1,
                "铺底乙",
                4.0,
                Some(LaunchQuantize::OneBeat),
                true,
                FollowActionRule::disabled()
            ))
            .is_ok()
    );
    assert!(
        sched
            .register_clip(make_clip(
                1,
                2,
                "非连奏丙",
                4.0,
                Some(LaunchQuantize::OneBeat),
                false,
                FollowActionRule::disabled()
            ))
            .is_ok()
    );

    assert!(sched.launch_clip(1, 0).is_ok());
    let rep0 = match sched.advance_to(0.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    assert_eq!(rep0.launched_clips, vec![(1, 0, 0.0)]);

    assert!(sched.advance_to(5.2).is_ok());
    let ev1 = match sched.launch_clip(1, 1) {
        Ok(e) => e,
        Err(e) => panic_free_fail(e),
    };
    assert_eq!(ev1.execute_at_beat, 6.0);
    match ev1.kind {
        ScheduledEventKind::LaunchClip {
            start_offset_beats,
            legato_applied,
            ..
        } => {
            assert!(legato_applied);
            assert!((start_offset_beats - 2.0).abs() < 1.0e-9);
        }
        _ => assert!(false),
    }

    let rep1 = match sched.advance_to(6.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    assert_eq!(rep1.launched_clips, vec![(1, 1, 2.0)]);

    let ev2 = match sched.launch_clip(1, 2) {
        Ok(e) => e,
        Err(e) => panic_free_fail(e),
    };
    match ev2.kind {
        ScheduledEventKind::LaunchClip {
            start_offset_beats,
            legato_applied,
            ..
        } => {
            assert!(!legato_applied);
            assert!((start_offset_beats - 0.0).abs() < 1.0e-9);
        }
        _ => assert!(false),
    }
}

#[test]
fn deterministic_weighted_follow_action_and_stop_slot() {
    let rule = match FollowActionRule::weighted(
        FollowActionKind::NextClip,
        80,
        FollowActionKind::StopSlot,
        20,
        4.0,
    ) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };

    let mut primary_hits = 0usize;
    let mut secondary_hits = 0usize;
    for i in 0..200u64 {
        let a = match rule.select_action(i) {
            Ok(v) => v,
            Err(e) => panic_free_fail(e),
        };
        let b = match rule.select_action(i) {
            Ok(v) => v,
            Err(e) => panic_free_fail(e),
        };
        assert_eq!(a, b);
        match a {
            FollowActionKind::NextClip => primary_hits += 1,
            FollowActionKind::StopSlot => secondary_hits += 1,
            _ => assert!(false),
        }
    }
    assert!(primary_hits > secondary_hits);
    assert!(secondary_hits > 0);

    let mut sched =
        match SessionMatrixScheduler::new(LaunchQuantize::None, TimeSignature::four_four(), 100) {
            Ok(s) => s,
            Err(e) => panic_free_fail(e),
        };
    let next_rule = match FollowActionRule::single(FollowActionKind::NextClip, 4.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    let stop_rule = match FollowActionRule::single(FollowActionKind::StopSlot, 2.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    assert!(
        sched
            .register_clip(make_clip(1, 0, "段落一", 4.0, None, false, next_rule))
            .is_ok()
    );
    assert!(
        sched
            .register_clip(make_clip(1, 1, "段落二", 2.0, None, false, stop_rule))
            .is_ok()
    );

    assert!(sched.launch_clip(1, 0).is_ok());
    let rep = match sched.advance_to(10.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    assert_eq!(rep.launched_clips, vec![(1, 0, 0.0), (1, 1, 0.0)]);
    assert_eq!(
        rep.follow_actions_resolved,
        vec![
            (1, 0, FollowActionKind::NextClip),
            (1, 1, FollowActionKind::StopSlot),
        ]
    );
    assert!(rep.stopped_tracks.contains(&1));
    assert!(sched.active_clip(1).is_none());
}

#[test]
fn follow_action_resolution_all_variants_and_errors() {
    let mut sched =
        match SessionMatrixScheduler::new(LaunchQuantize::OneBar, TimeSignature::four_four(), 13) {
            Ok(s) => s,
            Err(e) => panic_free_fail(e),
        };
    assert!(sched.register_track(10).is_ok());
    assert!(sched.register_track(20).is_ok());
    assert!(
        sched
            .resolve_follow_target(10, 0, FollowActionKind::FirstClip, 1)
            .is_err()
    );
    assert!(
        sched
            .resolve_follow_target(99, 0, FollowActionKind::FirstClip, 1)
            .is_err()
    );

    assert!(
        sched
            .register_clip(make_clip(
                20,
                0,
                "甲",
                4.0,
                None,
                false,
                FollowActionRule::disabled()
            ))
            .is_ok()
    );
    assert!(
        sched
            .register_clip(make_clip(
                20,
                2,
                "乙",
                4.0,
                None,
                false,
                FollowActionRule::disabled()
            ))
            .is_ok()
    );
    assert!(
        sched
            .register_clip(make_clip(
                20,
                5,
                "丙",
                4.0,
                None,
                false,
                FollowActionRule::disabled()
            ))
            .is_ok()
    );

    assert_eq!(
        sched.resolve_follow_target(20, 0, FollowActionKind::NoAction, 1),
        Ok(FollowResolution::NoChange)
    );
    assert_eq!(
        sched.resolve_follow_target(20, 0, FollowActionKind::StopSlot, 1),
        Ok(FollowResolution::StopTrack)
    );
    assert_eq!(
        sched.resolve_follow_target(20, 2, FollowActionKind::PlayAgain, 1),
        Ok(FollowResolution::LaunchSlot(2))
    );
    assert_eq!(
        sched.resolve_follow_target(20, 2, FollowActionKind::FirstClip, 1),
        Ok(FollowResolution::LaunchSlot(0))
    );
    assert_eq!(
        sched.resolve_follow_target(20, 0, FollowActionKind::LastClip, 1),
        Ok(FollowResolution::LaunchSlot(5))
    );
    assert_eq!(
        sched.resolve_follow_target(20, 5, FollowActionKind::NextClip, 1),
        Ok(FollowResolution::LaunchSlot(0))
    );
    assert_eq!(
        sched.resolve_follow_target(20, 0, FollowActionKind::PreviousClip, 1),
        Ok(FollowResolution::LaunchSlot(5))
    );
    assert_eq!(
        sched.resolve_follow_target(20, 0, FollowActionKind::JumpToSlot(2), 1),
        Ok(FollowResolution::LaunchSlot(2))
    );
    assert!(
        sched
            .resolve_follow_target(20, 0, FollowActionKind::JumpToSlot(99), 1)
            .is_err()
    );

    let other = sched.resolve_follow_target(20, 2, FollowActionKind::OtherClip, 77);
    assert!(matches!(
        other,
        Ok(FollowResolution::LaunchSlot(0)) | Ok(FollowResolution::LaunchSlot(5))
    ));
    let any = sched.resolve_follow_target(20, 2, FollowActionKind::AnyClip, 77);
    assert!(matches!(
        any,
        Ok(FollowResolution::LaunchSlot(0))
            | Ok(FollowResolution::LaunchSlot(2))
            | Ok(FollowResolution::LaunchSlot(5))
    ));
}

#[test]
fn manual_stop_track_cancels_pending_follow_action() {
    let mut sched =
        match SessionMatrixScheduler::new(LaunchQuantize::OneBeat, TimeSignature::four_four(), 5) {
            Ok(s) => s,
            Err(e) => panic_free_fail(e),
        };
    let follow = match FollowActionRule::single(FollowActionKind::PlayAgain, 8.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    assert!(
        sched
            .register_clip(make_clip(
                1,
                0,
                "循环",
                4.0,
                Some(LaunchQuantize::None),
                false,
                follow
            ))
            .is_ok()
    );
    assert!(sched.launch_clip(1, 0).is_ok());
    assert!(sched.advance_to(1.0).is_ok());
    assert_eq!(sched.pending_count(), 1);

    assert!(sched.stop_track(1).is_ok());
    let rep = match sched.advance_to(12.0) {
        Ok(r) => r,
        Err(e) => panic_free_fail(e),
    };
    assert!(rep.stopped_tracks.contains(&1));
    assert!(rep.follow_actions_resolved.is_empty());
    assert!(sched.active_clip(1).is_none());
}

fn panic_free_fail<T>(err: LaunchSpecError) -> T {
    let msg = err.to_string();
    assert!(msg.is_empty(), "{msg}");
    loop {}
}
