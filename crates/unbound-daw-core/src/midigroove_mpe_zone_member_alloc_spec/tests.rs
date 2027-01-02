use super::{
    ControlRouteResult, GlobalControlKind, MemberControlKind, MpeAllocError, MpeChannelRole,
    MpeControlEvent, MpeZoneAllocator, MpeZoneConfig, MpeZoneId, NoteOffDecision, NoteOnDecision,
    VoicePhase, VoiceStealPolicy,
};

fn build_dual_zone(
    lower_members: u8,
    upper_members: u8,
    steal_policy: VoiceStealPolicy,
    per_channel_note_limit: u8,
) -> Result<MpeZoneAllocator, MpeAllocError> {
    MpeZoneAllocator::new(MpeZoneConfig {
        lower_member_count: lower_members,
        upper_member_count: upper_members,
        lower_pitch_bend_range_semitones: 48,
        upper_pitch_bend_range_semitones: 24,
        lower_master_pitch_bend_range_semitones: 2,
        upper_master_pitch_bend_range_semitones: 12,
        steal_policy,
        round_robin_on_tie: true,
        per_channel_note_limit,
    })
}

#[test]
fn dual_zone_config_validation_and_roles() -> Result<(), MpeAllocError> {
    let ok = build_dual_zone(7, 7, VoiceStealPolicy::Oldest, 1)?;
    assert_eq!(
        ok.config().member_channels(MpeZoneId::Lower),
        vec![1, 2, 3, 4, 5, 6, 7]
    );
    assert_eq!(
        ok.config().member_channels(MpeZoneId::Upper),
        vec![14, 13, 12, 11, 10, 9, 8]
    );
    assert_eq!(ok.config().channel_role(0)?, MpeChannelRole::LowerMaster);
    assert_eq!(ok.config().channel_role(1)?, MpeChannelRole::LowerMember);
    assert_eq!(ok.config().channel_role(7)?, MpeChannelRole::LowerMember);
    assert_eq!(ok.config().channel_role(8)?, MpeChannelRole::UpperMember);
    assert_eq!(ok.config().channel_role(14)?, MpeChannelRole::UpperMember);
    assert_eq!(ok.config().channel_role(15)?, MpeChannelRole::UpperMaster);
    ok.invariants_check()?;

    let overlap = build_dual_zone(8, 7, VoiceStealPolicy::Oldest, 1);
    assert_eq!(
        overlap,
        Err(MpeAllocError::ZoneOverlap {
            lower_members: 8,
            upper_members: 7,
        })
    );

    let full_lower = build_dual_zone(15, 0, VoiceStealPolicy::Oldest, 1)?;
    assert_eq!(
        full_lower.config().channel_role(15)?,
        MpeChannelRole::LowerMember
    );
    full_lower.invariants_check()?;

    let full_upper = build_dual_zone(0, 15, VoiceStealPolicy::Oldest, 1)?;
    assert_eq!(
        full_upper.config().channel_role(0)?,
        MpeChannelRole::UpperMember
    );
    full_upper.invariants_check()?;

    let mcm = MpeZoneAllocator::build_mcm_rpn(MpeZoneId::Upper, 7)?;
    assert_eq!(mcm.master_channel, 15);
    assert_eq!(mcm.cc101_rpn_msb, 0);
    assert_eq!(mcm.cc100_rpn_lsb, 6);
    assert_eq!(mcm.cc6_data_msb, 7);
    assert!(MpeZoneAllocator::build_mcm_rpn(MpeZoneId::Lower, 16).is_err());
    Ok(())
}

#[test]
fn free_allocation_retrigger_and_same_note_reuse() -> Result<(), MpeAllocError> {
    let mut alloc = build_dual_zone(3, 0, VoiceStealPolicy::Oldest, 1)?;
    let d1 = alloc.note_on(MpeZoneId::Lower, 60, 100, 10)?;
    let d2 = alloc.note_on(MpeZoneId::Lower, 64, 100, 11)?;
    let ch1 = match d1 {
        NoteOnDecision::AllocatedFree { channel, .. } => channel,
        _ => {
            return Err(MpeAllocError::InvariantViolation {
                detail: "预期空闲分配".to_string(),
            });
        }
    };
    let ch2 = match d2 {
        NoteOnDecision::AllocatedFree { channel, .. } => channel,
        _ => {
            return Err(MpeAllocError::InvariantViolation {
                detail: "预期空闲分配".to_string(),
            });
        }
    };
    assert_ne!(ch1, ch2);

    let retrigger = alloc.note_on(MpeZoneId::Lower, 60, 120, 12)?;
    assert!(matches!(
        retrigger,
        NoteOnDecision::RetriggeredSameNote { channel, .. } if channel == ch1
    ));

    let off = alloc.note_off(MpeZoneId::Lower, 60, 20)?;
    assert!(matches!(off, NoteOffDecision::Released { channel, note: 60, .. } if channel == ch1));

    let reused = alloc.note_on(MpeZoneId::Lower, 60, 90, 25)?;
    assert!(matches!(
        reused,
        NoteOnDecision::AllocatedFree {
            channel,
            reused_same_note_channel: true,
            ..
        } if channel == ch1
    ));
    alloc.invariants_check()?;
    Ok(())
}

#[test]
fn steal_policies_released_velocity_pitch_oldest_and_reject() -> Result<(), MpeAllocError> {
    let mut oldest = build_dual_zone(2, 0, VoiceStealPolicy::Oldest, 1)?;
    oldest.note_on(MpeZoneId::Lower, 60, 100, 1)?;
    oldest.note_on(MpeZoneId::Lower, 64, 80, 2)?;
    let s1 = oldest.note_on(MpeZoneId::Lower, 67, 90, 3)?;
    assert!(matches!(
        s1,
        NoteOnDecision::StolenAndAllocated { stolen, .. } if stolen.note == 60
    ));

    let mut vel = build_dual_zone(2, 0, VoiceStealPolicy::LowestVelocity, 1)?;
    vel.note_on(MpeZoneId::Lower, 60, 110, 1)?;
    vel.note_on(MpeZoneId::Lower, 64, 20, 2)?;
    let s2 = vel.note_on(MpeZoneId::Lower, 67, 90, 3)?;
    assert!(matches!(
        s2,
        NoteOnDecision::StolenAndAllocated { stolen, .. } if stolen.note == 64
    ));

    let mut rel = build_dual_zone(2, 0, VoiceStealPolicy::ReleasedFirstThenOldest, 1)?;
    rel.note_on(MpeZoneId::Lower, 60, 100, 1)?;
    let d_hi = rel.note_on(MpeZoneId::Lower, 64, 100, 2)?;
    let ch_hi = match d_hi {
        NoteOnDecision::AllocatedFree { channel, .. } => channel,
        _ => {
            return Err(MpeAllocError::InvariantViolation {
                detail: "预期空闲分配".to_string(),
            });
        }
    };
    assert!(rel.mark_voice_released(ch_hi, 64, 5)?);
    let s3 = rel.note_on(MpeZoneId::Lower, 72, 100, 6)?;
    assert!(matches!(
        s3,
        NoteOnDecision::StolenAndAllocated { stolen, .. }
            if stolen.note == 64 && stolen.phase == VoicePhase::Released
    ));

    let mut low = build_dual_zone(2, 0, VoiceStealPolicy::LowestPitch, 1)?;
    low.note_on(MpeZoneId::Lower, 72, 100, 1)?;
    low.note_on(MpeZoneId::Lower, 48, 100, 2)?;
    let s4 = low.note_on(MpeZoneId::Lower, 60, 100, 3)?;
    assert!(matches!(
        s4,
        NoteOnDecision::StolenAndAllocated { stolen, .. } if stolen.note == 48
    ));

    let mut high = build_dual_zone(2, 0, VoiceStealPolicy::HighestPitch, 1)?;
    high.note_on(MpeZoneId::Lower, 72, 100, 1)?;
    high.note_on(MpeZoneId::Lower, 48, 100, 2)?;
    let s5 = high.note_on(MpeZoneId::Lower, 60, 100, 3)?;
    assert!(matches!(
        s5,
        NoteOnDecision::StolenAndAllocated { stolen, .. } if stolen.note == 72
    ));

    let mut rej = build_dual_zone(2, 0, VoiceStealPolicy::Reject, 1)?;
    rej.note_on(MpeZoneId::Lower, 60, 100, 1)?;
    rej.note_on(MpeZoneId::Lower, 64, 100, 2)?;
    assert_eq!(
        rej.note_on(MpeZoneId::Lower, 67, 100, 3),
        Err(MpeAllocError::NoAvailableMemberChannel {
            zone: MpeZoneId::Lower,
        })
    );
    Ok(())
}

#[test]
fn stack_same_note_policy_respects_per_channel_limit() -> Result<(), MpeAllocError> {
    let mut alloc = build_dual_zone(2, 0, VoiceStealPolicy::StackSameNote, 2)?;
    alloc.note_on(MpeZoneId::Lower, 60, 100, 1)?;
    alloc.note_on(MpeZoneId::Lower, 64, 100, 2)?;
    let stacked = alloc.note_on(MpeZoneId::Lower, 67, 100, 3)?;
    assert!(matches!(
        stacked,
        NoteOnDecision::StackedOnMember {
            channel_voice_count: 2,
            ..
        }
    ));
    alloc.note_on(MpeZoneId::Lower, 71, 100, 4)?;
    let stolen = alloc.note_on(MpeZoneId::Lower, 72, 100, 5)?;
    assert!(matches!(stolen, NoteOnDecision::StolenAndAllocated { .. }));
    alloc.invariants_check()?;
    Ok(())
}

#[test]
fn master_channel_global_control_isolation_and_pitch_bend_sum() -> Result<(), MpeAllocError> {
    let mut alloc = build_dual_zone(3, 3, VoiceStealPolicy::Oldest, 1)?;
    let lower_n = alloc.note_on(MpeZoneId::Lower, 60, 100, 1)?;
    let lch = match lower_n {
        NoteOnDecision::AllocatedFree { channel, .. } => channel,
        _ => {
            return Err(MpeAllocError::InvariantViolation {
                detail: "预期空闲分配".to_string(),
            });
        }
    };

    let blocked_pc = alloc.route_control(
        MpeControlEvent::ProgramChange {
            channel: lch,
            program: 42,
        },
        2,
    )?;
    assert_eq!(
        blocked_pc,
        ControlRouteResult::IgnoredMasterOnlyOnMember {
            zone: MpeZoneId::Lower,
            channel: lch,
            controller_kind: GlobalControlKind::ProgramChange,
        }
    );
    assert_eq!(
        alloc.global_state(MpeZoneId::Lower).and_then(|g| g.program),
        None
    );

    let blocked_sustain = alloc.route_control(
        MpeControlEvent::ControlChange {
            channel: lch,
            controller: 64,
            value: 127,
        },
        3,
    )?;
    assert_eq!(
        blocked_sustain,
        ControlRouteResult::IgnoredMasterOnlyOnMember {
            zone: MpeZoneId::Lower,
            channel: lch,
            controller_kind: GlobalControlKind::SustainPedal,
        }
    );
    assert_eq!(
        alloc.global_state(MpeZoneId::Lower).map(|g| g.sustain_cc64),
        Some(false)
    );

    let ok_pc = alloc.route_control(
        MpeControlEvent::ProgramChange {
            channel: 0,
            program: 12,
        },
        4,
    )?;
    assert!(matches!(
        ok_pc,
        ControlRouteResult::GlobalApplied {
            zone: MpeZoneId::Lower,
            controller_kind: GlobalControlKind::ProgramChange,
            ..
        }
    ));
    assert_eq!(
        alloc.global_state(MpeZoneId::Lower).and_then(|g| g.program),
        Some(12)
    );
    assert_eq!(
        alloc.global_state(MpeZoneId::Upper).and_then(|g| g.program),
        None
    );

    alloc.route_control(
        MpeControlEvent::PitchBend {
            channel: 0,
            value: 4096,
        },
        5,
    )?;
    alloc.route_control(
        MpeControlEvent::PitchBend {
            channel: lch,
            value: 2048,
        },
        6,
    )?;
    let total = alloc.effective_pitch_bend_semitones(lch)?;
    assert!((total - 13.0).abs() < 1e-6);

    alloc.route_control(
        MpeControlEvent::ControlChange {
            channel: lch,
            controller: 74,
            value: 99,
        },
        7,
    )?;
    assert_eq!(
        alloc.member_state(lch).map(|s| s.expression.slide_cc74),
        Some(99)
    );

    let poly = alloc.route_control(
        MpeControlEvent::PolyPressure {
            channel: lch,
            note: 60,
            value: 88,
        },
        8,
    )?;
    assert_eq!(
        poly,
        ControlRouteResult::MemberApplied {
            zone: MpeZoneId::Lower,
            channel: lch,
            controller_kind: MemberControlKind::PolyPressure(60),
        }
    );

    alloc.route_control(
        MpeControlEvent::ControlChange {
            channel: 0,
            controller: 64,
            value: 127,
        },
        9,
    )?;
    let held = alloc.note_off(MpeZoneId::Lower, 60, 10)?;
    assert!(matches!(held, NoteOffDecision::HeldBySustain { .. }));
    let snap = alloc.zone_snapshot(MpeZoneId::Lower)?;
    assert_eq!(snap.sustain_held_count, 1);

    let released = alloc.route_control(
        MpeControlEvent::ControlChange {
            channel: 0,
            controller: 64,
            value: 0,
        },
        11,
    )?;
    assert_eq!(
        released,
        ControlRouteResult::SustainReleased {
            zone: MpeZoneId::Lower,
            released_notes: vec![(lch, 60)],
        }
    );

    let reset = alloc.route_control(MpeControlEvent::ResetAllControllers { channel: 0 }, 12)?;
    assert!(matches!(
        reset,
        ControlRouteResult::GlobalApplied {
            zone: MpeZoneId::Lower,
            ..
        }
    ));
    assert_eq!(
        alloc
            .global_state(MpeZoneId::Lower)
            .map(|g| g.master_pitch_bend),
        Some(0)
    );
    assert_eq!(
        alloc.member_state(lch).map(|s| s.expression.slide_cc74),
        Some(0)
    );
    alloc.invariants_check()?;
    Ok(())
}

#[test]
fn redline_error_messages_are_chinese_and_unassigned_ignored() -> Result<(), MpeAllocError> {
    let mut alloc = build_dual_zone(2, 2, VoiceStealPolicy::Oldest, 1)?;
    let ignored = alloc.route_control(
        MpeControlEvent::ControlChange {
            channel: 7,
            controller: 74,
            value: 64,
        },
        1,
    )?;
    assert_eq!(
        ignored,
        ControlRouteResult::IgnoredUnassignedChannel { channel: 7 }
    );
    let err_msg = format!(
        "{}",
        MpeAllocError::NoAvailableMemberChannel {
            zone: MpeZoneId::Upper
        }
    );
    assert!(err_msg.contains("上分区"));
    assert!(err_msg.contains("禁止抢占"));
    Ok(())
}
