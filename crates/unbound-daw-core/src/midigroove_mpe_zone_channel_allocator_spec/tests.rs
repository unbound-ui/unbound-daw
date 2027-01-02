use super::{
    AllocationReason, ChannelOverflowPolicy, EmittedMpeMessage, McmDecodeOutcome, McmOverlapPolicy,
    MemberChannelState, MpeAllocatorError, MpeAllocatorPolicy, MpeZoneChannelAllocator,
    MpeZoneConfig, MpeZoneKind, MpeZoneLayout, MpeZoneRole, PitchBendNegotiationEndpoint,
    PitchBendRange, SamePitchRetriggerPolicy, VoiceLifecycleState, encode_rpn_mcm,
    encode_rpn_pitch_bend_range, negotiate_pitch_bend_ranges,
};

fn send_rpn_sequence(
    allocator: &mut MpeZoneChannelAllocator,
    messages: &[EmittedMpeMessage],
    start_tick: u64,
) -> Result<Vec<McmDecodeOutcome>, MpeAllocatorError> {
    let mut outcomes = Vec::new();
    for (idx, msg) in messages.iter().enumerate() {
        if let EmittedMpeMessage::ControlChange(channel, controller, value) = *msg {
            let (outcome, _) = allocator.process_control_change(
                channel,
                controller,
                value,
                start_tick + idx as u64,
            )?;
            if let Some(item) = outcome {
                outcomes.push(item);
            }
        }
    }
    Ok(outcomes)
}

#[test]
fn zone_layout_boundary_and_channel_classification() -> Result<(), MpeAllocatorError> {
    let single_lower = MpeZoneLayout::single_lower(15)?;
    assert_eq!(single_lower.lower.member_channels().len(), 15);
    assert_eq!(single_lower.lower.member_channels()[0], 1);
    assert_eq!(single_lower.lower.member_channels()[14], 15);
    assert_eq!(
        single_lower.classify_channel(0)?,
        (Some(MpeZoneKind::Lower), MpeZoneRole::Master)
    );
    assert_eq!(
        single_lower.classify_channel(15)?,
        (Some(MpeZoneKind::Lower), MpeZoneRole::Member)
    );
    assert!(single_lower.unassigned_channels().is_empty());

    let single_upper = MpeZoneLayout::single_upper(15)?;
    assert_eq!(single_upper.upper.member_channels()[0], 14);
    assert_eq!(single_upper.upper.member_channels()[14], 0);
    assert_eq!(
        single_upper.classify_channel(15)?,
        (Some(MpeZoneKind::Upper), MpeZoneRole::Master)
    );

    let dual = MpeZoneLayout::dual(7, 5)?;
    assert_eq!(dual.lower.member_channels(), vec![1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(dual.upper.member_channels(), vec![14, 13, 12, 11, 10]);
    assert_eq!(dual.unassigned_channels(), vec![8, 9]);

    assert!(matches!(
        MpeZoneLayout::dual(8, 7),
        Err(MpeAllocatorError::ZoneChannelOverlap(8, 7))
    ));

    let bad_master = MpeZoneConfig {
        zone: MpeZoneKind::Lower,
        master_channel: 3,
        member_count: 4,
        master_pitch_bend_range: PitchBendRange::default_master(),
        member_pitch_bend_range: PitchBendRange::default_member(),
    };
    assert!(matches!(
        bad_master.validate(),
        Err(MpeAllocatorError::InvalidZoneMasterChannel(
            MpeZoneKind::Lower,
            3
        ))
    ));

    assert!(matches!(
        MpeZoneLayout::single_lower(16),
        Err(MpeAllocatorError::InvalidZoneMemberCount(
            MpeZoneKind::Lower,
            16,
            15
        ))
    ));
    Ok(())
}

#[test]
fn rpn_mcm_decode_and_peer_zone_auto_trim_or_reject() -> Result<(), MpeAllocatorError> {
    let layout = MpeZoneLayout::dual(7, 7)?;
    let mut allocator = MpeZoneChannelAllocator::new(layout, MpeAllocatorPolicy::default())?;

    let mcm_msgs = encode_rpn_mcm(MpeZoneKind::Lower, 10)?;
    let outcomes = send_rpn_sequence(&mut allocator, &mcm_msgs, 10)?;
    assert!(outcomes.iter().any(|item| {
        matches!(
            item,
            McmDecodeOutcome::ZoneConfigured {
                zone: MpeZoneKind::Lower,
                member_count: 10,
                auto_trimmed_peer: Some((MpeZoneKind::Upper, 4)),
                ..
            }
        )
    }));
    assert_eq!(allocator.layout().lower.member_count, 10);
    assert_eq!(allocator.layout().upper.member_count, 4);
    assert_eq!(allocator.metrics().mcm_reconfigurations, 1);

    let full_lower = encode_rpn_mcm(MpeZoneKind::Lower, 15)?;
    let full_outcomes = send_rpn_sequence(&mut allocator, &full_lower, 30)?;
    assert!(full_outcomes.iter().any(|item| {
        matches!(
            item,
            McmDecodeOutcome::ZoneConfigured {
                zone: MpeZoneKind::Lower,
                member_count: 15,
                auto_trimmed_peer: Some((MpeZoneKind::Upper, 0)),
                ..
            }
        )
    }));
    assert!(!allocator.layout().upper.is_enabled());

    let mut strict_policy = MpeAllocatorPolicy::default();
    strict_policy.mcm_overlap_policy = McmOverlapPolicy::RejectOnOverlap;
    let mut strict_alloc = MpeZoneChannelAllocator::new(MpeZoneLayout::dual(7, 7)?, strict_policy)?;
    let conflict_msgs = encode_rpn_mcm(MpeZoneKind::Upper, 9)?;
    assert!(matches!(
        send_rpn_sequence(&mut strict_alloc, &conflict_msgs, 50),
        Err(MpeAllocatorError::ZoneChannelOverlap(7, 9))
    ));

    let bad_channel_rpn = vec![
        EmittedMpeMessage::ControlChange(2, 100, 6),
        EmittedMpeMessage::ControlChange(2, 101, 0),
        EmittedMpeMessage::ControlChange(2, 6, 4),
    ];
    assert!(matches!(
        send_rpn_sequence(&mut strict_alloc, &bad_channel_rpn, 80),
        Err(MpeAllocatorError::InvalidRpnSequence(2, _))
    ));
    Ok(())
}

#[test]
fn pitch_bend_range_negotiation_and_combined_master_member_offset() -> Result<(), MpeAllocatorError>
{
    let layout = MpeZoneLayout::single_lower(4)?;
    let sender = PitchBendNegotiationEndpoint {
        zone: MpeZoneKind::Lower,
        master_range: PitchBendRange::new(2, 0)?,
        member_range: PitchBendRange::new(48, 0)?,
    };
    let receiver = PitchBendNegotiationEndpoint {
        zone: MpeZoneKind::Lower,
        master_range: PitchBendRange::new(2, 0)?,
        member_range: PitchBendRange::new(24, 0)?,
    };

    assert!(matches!(
        negotiate_pitch_bend_ranges(&layout, &sender, &receiver, true),
        Err(MpeAllocatorError::PitchBendRangeMismatch(
            MpeZoneKind::Lower,
            MpeZoneRole::Member,
            48,
            24
        ))
    ));

    let report = negotiate_pitch_bend_ranges(&layout, &sender, &receiver, false)?;
    assert!(report.master_matched);
    assert!(!report.member_matched);
    assert_eq!(report.negotiated_master_range.semitones, 2);
    assert_eq!(report.negotiated_member_range.semitones, 24);
    assert_eq!(report.sync_messages.len(), 5 * 6);
    assert!(report.summary_zh.contains("保守交集"));

    let mut allocator = MpeZoneChannelAllocator::new(layout, MpeAllocatorPolicy::default())?;
    let _ = send_rpn_sequence(&mut allocator, &report.sync_messages, 10)?;
    assert_eq!(
        allocator.layout().lower.member_pitch_bend_range.semitones,
        24
    );

    let decision = allocator.allocate_note_on(MpeZoneKind::Lower, 1001, 60, 100, 100, None)?;
    let ch = decision.assigned_channel;
    let _ = allocator.process_pitch_bend(0, 16_383, 110)?;
    let _ = allocator.process_pitch_bend(ch, 16_383, 120)?;
    let effective = allocator.effective_voice_pitch_cents(decision.voice_id)?;
    assert!((effective - 8_600.0).abs() < 0.01);

    let range_msgs = encode_rpn_pitch_bend_range(0, PitchBendRange::new(12, 50)?)?;
    assert_eq!(range_msgs.len(), 6);
    let _ = send_rpn_sequence(&mut allocator, &range_msgs, 130)?;
    assert_eq!(
        allocator.layout().lower.master_pitch_bend_range.semitones,
        12
    );
    assert_eq!(allocator.layout().lower.master_pitch_bend_range.cents, 50);
    Ok(())
}

#[test]
fn longest_idle_round_robin_allocation_and_load_balance() -> Result<(), MpeAllocatorError> {
    let layout = MpeZoneLayout::single_lower(4)?;
    let mut allocator = MpeZoneChannelAllocator::new(layout, MpeAllocatorPolicy::default())?;

    let d1 = allocator.allocate_note_on(MpeZoneKind::Lower, 1, 60, 100, 10, Some(100))?;
    let d2 = allocator.allocate_note_on(MpeZoneKind::Lower, 2, 64, 100, 20, Some(100))?;
    let d3 = allocator.allocate_note_on(MpeZoneKind::Lower, 3, 67, 100, 30, Some(100))?;
    let d4 = allocator.allocate_note_on(MpeZoneKind::Lower, 4, 72, 100, 40, Some(100))?;

    assert_eq!(d1.assigned_channel, 1);
    assert_eq!(d2.assigned_channel, 2);
    assert_eq!(d3.assigned_channel, 3);
    assert_eq!(d4.assigned_channel, 4);
    assert_eq!(d1.reason, AllocationReason::LongestIdleChannel);

    let _ = allocator.release_note_off(MpeZoneKind::Lower, Some(2), 64, 64, 50)?;
    let _ = allocator.release_note_off(MpeZoneKind::Lower, Some(1), 60, 64, 70)?;
    let reclaim1 = allocator.advance_clock(160)?;
    assert_eq!(reclaim1.reclaimed_voice_ids, vec![d2.voice_id]);
    assert_eq!(reclaim1.newly_idle_channels, vec![2]);

    let reclaim2 = allocator.advance_clock(180)?;
    assert_eq!(reclaim2.reclaimed_voice_ids, vec![d1.voice_id]);
    assert_eq!(reclaim2.newly_idle_channels, vec![1]);

    let d5 = allocator.allocate_note_on(MpeZoneKind::Lower, 5, 65, 90, 200, Some(100))?;
    assert_eq!(d5.assigned_channel, 2);
    assert_eq!(d5.reason, AllocationReason::LongestIdleChannel);
    Ok(())
}

#[test]
fn same_pitch_retrigger_policies_prevent_conflict() -> Result<(), MpeAllocatorError> {
    let mut reuse_policy = MpeAllocatorPolicy::default();
    reuse_policy.same_pitch_policy = SamePitchRetriggerPolicy::ReuseSameChannelAndCutPrevious;
    let mut reuse_alloc =
        MpeZoneChannelAllocator::new(MpeZoneLayout::single_lower(4)?, reuse_policy)?;

    let first = reuse_alloc.allocate_note_on(MpeZoneKind::Lower, 11, 60, 100, 10, None)?;
    let second = reuse_alloc.allocate_note_on(MpeZoneKind::Lower, 12, 60, 115, 20, None)?;
    assert_eq!(first.assigned_channel, second.assigned_channel);
    assert_eq!(second.reason, AllocationReason::SamePitchReuseCutPrevious);
    assert_eq!(second.preempted_voices.len(), 1);
    assert_eq!(second.preempted_voices[0].voice_id, first.voice_id);

    let mut fresh_policy = MpeAllocatorPolicy::default();
    fresh_policy.same_pitch_policy =
        SamePitchRetriggerPolicy::AllocateFreshChannelAndReleasePrevious;
    let mut fresh_alloc =
        MpeZoneChannelAllocator::new(MpeZoneLayout::single_lower(4)?, fresh_policy)?;

    let f1 = fresh_alloc.allocate_note_on(MpeZoneKind::Lower, 21, 62, 95, 10, Some(200))?;
    let f2 = fresh_alloc.allocate_note_on(MpeZoneKind::Lower, 22, 62, 110, 30, Some(200))?;
    assert_ne!(f1.assigned_channel, f2.assigned_channel);
    assert_eq!(f2.reason, AllocationReason::SamePitchFreshChannel);
    let prev_state = match fresh_alloc.member_state(f1.assigned_channel) {
        Some(st) => st,
        None => return Err(MpeAllocatorError::VoiceNotFound(f1.voice_id)),
    };
    assert_eq!(prev_state.releasing_count(), 1);

    let mut stack_policy = MpeAllocatorPolicy::default();
    stack_policy.same_pitch_policy = SamePitchRetriggerPolicy::AllowStackedOnDistinctChannel;
    let mut stack_alloc =
        MpeZoneChannelAllocator::new(MpeZoneLayout::single_lower(3)?, stack_policy)?;
    let s1 = stack_alloc.allocate_note_on(MpeZoneKind::Lower, 31, 69, 90, 10, None)?;
    let s2 = stack_alloc.allocate_note_on(MpeZoneKind::Lower, 32, 69, 95, 20, None)?;
    assert_ne!(s1.assigned_channel, s2.assigned_channel);
    assert_eq!(s2.reason, AllocationReason::SamePitchFreshChannel);
    Ok(())
}

#[test]
fn overflow_stealing_strategies_and_saturation_rejection() -> Result<(), MpeAllocatorError> {
    let mut steal_rel_policy = MpeAllocatorPolicy::default();
    steal_rel_policy.overflow_policy = ChannelOverflowPolicy::StealQuietestReleasingFirst;
    let mut alloc =
        MpeZoneChannelAllocator::new(MpeZoneLayout::single_lower(2)?, steal_rel_policy)?;

    let a1 = alloc.allocate_note_on(MpeZoneKind::Lower, 1, 60, 100, 10, Some(500))?;
    let a2 = alloc.allocate_note_on(MpeZoneKind::Lower, 2, 64, 100, 20, Some(500))?;
    let _ = alloc.release_note_off(MpeZoneKind::Lower, Some(2), 64, 0, 30)?;
    let a3 = alloc.allocate_note_on(MpeZoneKind::Lower, 3, 67, 100, 100, Some(500))?;
    assert_eq!(a3.assigned_channel, a2.assigned_channel);
    assert_eq!(a3.reason, AllocationReason::LeastLoadedReleasingChannel);
    assert_eq!(a3.preempted_voices[0].voice_id, a2.voice_id);

    let a4 = alloc.allocate_note_on(MpeZoneKind::Lower, 4, 71, 100, 120, Some(500))?;
    assert_eq!(a4.assigned_channel, a1.assigned_channel);
    assert_eq!(a4.reason, AllocationReason::OverflowStoleOldestVoice);

    let mut lowest_vel_policy = MpeAllocatorPolicy::default();
    lowest_vel_policy.overflow_policy = ChannelOverflowPolicy::StealLowestVelocity;
    let mut lv_alloc =
        MpeZoneChannelAllocator::new(MpeZoneLayout::single_lower(2)?, lowest_vel_policy)?;
    let _ = lv_alloc.allocate_note_on(MpeZoneKind::Lower, 1, 60, 120, 10, None)?;
    let quiet = lv_alloc.allocate_note_on(MpeZoneKind::Lower, 2, 64, 25, 20, None)?;
    let steal = lv_alloc.allocate_note_on(MpeZoneKind::Lower, 3, 67, 110, 30, None)?;
    assert_eq!(steal.assigned_channel, quiet.assigned_channel);
    assert_eq!(
        steal.reason,
        AllocationReason::OverflowStoleLowestVelocityVoice
    );

    let mut share_policy = MpeAllocatorPolicy::default();
    share_policy.overflow_policy = ChannelOverflowPolicy::ShareLeastLoadedChannel;
    let mut sh_alloc = MpeZoneChannelAllocator::new(MpeZoneLayout::single_lower(2)?, share_policy)?;
    let _ = sh_alloc.allocate_note_on(MpeZoneKind::Lower, 1, 60, 100, 10, None)?;
    let _ = sh_alloc.allocate_note_on(MpeZoneKind::Lower, 2, 64, 100, 20, None)?;
    let shared = sh_alloc.allocate_note_on(MpeZoneKind::Lower, 3, 67, 100, 30, None)?;
    assert_eq!(
        shared.reason,
        AllocationReason::OverflowSharedLeastLoadedChannel
    );
    assert_eq!(sh_alloc.metrics().overflow_shares, 1);

    let mut reject_policy = MpeAllocatorPolicy::default();
    reject_policy.overflow_policy = ChannelOverflowPolicy::RejectOnSaturation;
    let mut rj_alloc =
        MpeZoneChannelAllocator::new(MpeZoneLayout::single_lower(2)?, reject_policy)?;
    let _ = rj_alloc.allocate_note_on(MpeZoneKind::Lower, 1, 60, 100, 10, None)?;
    let _ = rj_alloc.allocate_note_on(MpeZoneKind::Lower, 2, 64, 100, 20, None)?;
    assert!(matches!(
        rj_alloc.allocate_note_on(MpeZoneKind::Lower, 3, 67, 100, 30, None),
        Err(MpeAllocatorError::VoicePoolExhausted(MpeZoneKind::Lower, 2))
    ));
    Ok(())
}

#[test]
fn sustain_pedal_lifecycle_and_release_tail_reclamation() -> Result<(), MpeAllocatorError> {
    let mut allocator = MpeZoneChannelAllocator::new(
        MpeZoneLayout::single_lower(3)?,
        MpeAllocatorPolicy::default(),
    )?;

    let _ = allocator.process_control_change(0, 64, 127, 10)?;
    let d1 = allocator.allocate_note_on(MpeZoneKind::Lower, 101, 60, 100, 20, Some(300))?;
    let off = allocator.release_note_off(MpeZoneKind::Lower, Some(101), 60, 40, 50)?;
    assert_eq!(off.transitioned_to_sustained, vec![d1.voice_id]);
    assert!(off.transitioned_to_releasing.is_empty());
    assert!(off.emitted_messages.is_empty());

    let no_reclaim_yet = allocator.advance_clock(500)?;
    assert!(no_reclaim_yet.reclaimed_voice_ids.is_empty());

    let (_, pedal_emitted) = allocator.process_control_change(0, 64, 0, 600)?;
    assert!(pedal_emitted.iter().any(|msg| matches!(
        msg,
        EmittedMpeMessage::NoteOff(channel, 60, _) if *channel == d1.assigned_channel
    )));

    let mid_reclaim = allocator.advance_clock(750)?;
    assert!(mid_reclaim.reclaimed_voice_ids.is_empty());
    assert_eq!(mid_reclaim.remaining_releasing_voices, 1);

    if let Some(st) = allocator.member_state(d1.assigned_channel) {
        assert_eq!(st.voices[0].tail_energy_permille(750), 500);
        assert!(matches!(
            st.voices[0].state,
            VoiceLifecycleState::Releasing(600, 900)
        ));
    }

    let final_reclaim = allocator.advance_clock(900)?;
    assert_eq!(final_reclaim.reclaimed_voice_ids, vec![d1.voice_id]);
    assert_eq!(final_reclaim.newly_idle_channels, vec![d1.assigned_channel]);
    assert_eq!(final_reclaim.remaining_releasing_voices, 0);
    Ok(())
}

#[test]
fn dual_zone_isolation_expression_controllers_and_diagnostics() -> Result<(), MpeAllocatorError> {
    let mut allocator =
        MpeZoneChannelAllocator::new(MpeZoneLayout::dual(4, 4)?, MpeAllocatorPolicy::default())?;

    let low = allocator.allocate_note_on(MpeZoneKind::Lower, 1, 48, 100, 10, Some(200))?;
    let high = allocator.allocate_note_on(MpeZoneKind::Upper, 2, 76, 105, 15, Some(200))?;
    assert!(low.assigned_channel >= 1 && low.assigned_channel <= 4);
    assert!(high.assigned_channel >= 11 && high.assigned_channel <= 14);

    let _ = allocator.process_control_change(low.assigned_channel, 74, 99, 20)?;
    let _ = allocator.process_channel_pressure(high.assigned_channel, 88, 25)?;
    let _ = allocator.process_control_change(15, 74, 72, 30)?;
    let _ = allocator.process_channel_pressure(0, 44, 35)?;

    if let Some(low_st) = allocator.member_state(low.assigned_channel) {
        assert_eq!(low_st.current_timbre_cc74, 99);
    }
    if let Some(high_st) = allocator.member_state(high.assigned_channel) {
        assert_eq!(high_st.current_pressure, 88);
    }
    if let Some(upper_master) = allocator.master_state(MpeZoneKind::Upper) {
        assert_eq!(upper_master.timbre_cc74, 72);
    }

    let (_, all_off_emitted) = allocator.process_control_change(0, 120, 0, 40)?;
    assert_eq!(all_off_emitted.len(), 1);
    assert!(
        allocator
            .member_state(low.assigned_channel)
            .is_some_and(MemberChannelState::is_completely_idle)
    );
    assert!(
        allocator
            .member_state(high.assigned_channel)
            .is_some_and(|s| s.active_count() == 1)
    );

    let (_, reset_emitted) = allocator.process_control_change(15, 121, 0, 45)?;
    assert_eq!(reset_emitted.len(), 1);
    let (_, notes_off_emitted) = allocator.process_control_change(15, 123, 0, 50)?;
    assert_eq!(notes_off_emitted.len(), 1);

    let report = allocator.diagnostics_report();
    assert_eq!(report.lower_member_count, 4);
    assert_eq!(report.upper_member_count, 4);
    assert_eq!(report.channel_snapshots.len(), 8);
    assert!(report.summary_zh.contains("MPE 声道分配器诊断"));
    Ok(())
}

#[test]
fn error_validation_and_simplified_chinese_messages() -> Result<(), MpeAllocatorError> {
    let mut allocator = MpeZoneChannelAllocator::new(
        MpeZoneLayout::single_lower(3)?,
        MpeAllocatorPolicy::default(),
    )?;

    let _ = allocator.advance_clock(100)?;
    let reg_err = allocator.advance_clock(99);
    assert!(matches!(
        reg_err,
        Err(MpeAllocatorError::TimestampRegression(100, 99))
    ));
    if let Err(err) = reg_err {
        assert!(err.to_string().contains("时间戳发生回退"));
    }

    assert!(matches!(
        allocator.allocate_note_on(MpeZoneKind::Lower, 1, 128, 100, 100, None),
        Err(MpeAllocatorError::InvalidParameter("pitch", 128, _))
    ));
    assert!(matches!(
        allocator.allocate_note_on(MpeZoneKind::Lower, 2, 60, 0, 100, None),
        Err(MpeAllocatorError::InvalidParameter("velocity", 0, _))
    ));

    let disabled_err = allocator.allocate_note_on(MpeZoneKind::Upper, 3, 60, 100, 100, None);
    assert!(matches!(
        disabled_err,
        Err(MpeAllocatorError::ZoneDisabled(MpeZoneKind::Upper))
    ));
    if let Err(err) = disabled_err {
        assert!(err.to_string().contains("未启用"));
    }

    assert!(matches!(
        allocator.process_pitch_bend(1, 20_000, 100),
        Err(MpeAllocatorError::InvalidParameter("pitch_bend", 20_000, _))
    ));
    assert!(matches!(
        allocator.effective_voice_pitch_cents(999_999),
        Err(MpeAllocatorError::VoiceNotFound(999_999))
    ));
    Ok(())
}

#[test]
fn mcm_reconfiguration_reclaims_removed_channel_voices() -> Result<(), MpeAllocatorError> {
    let mut allocator =
        MpeZoneChannelAllocator::new(MpeZoneLayout::dual(6, 6)?, MpeAllocatorPolicy::default())?;
    let v1 = allocator.allocate_note_on(MpeZoneKind::Lower, 1, 60, 100, 10, None)?;
    let v2 = allocator.allocate_note_on(MpeZoneKind::Lower, 2, 64, 100, 15, None)?;
    let v3 = allocator.allocate_note_on(MpeZoneKind::Lower, 3, 67, 100, 20, None)?;
    let v4 = allocator.allocate_note_on(MpeZoneKind::Lower, 4, 71, 100, 25, None)?;
    assert_eq!(v1.assigned_channel, 1);
    assert_eq!(v4.assigned_channel, 4);

    let shrink = encode_rpn_mcm(MpeZoneKind::Lower, 2)?;
    let outcomes = send_rpn_sequence(&mut allocator, &shrink, 40)?;
    let mut reclaimed = Vec::new();
    for item in outcomes {
        if let McmDecodeOutcome::ZoneConfigured {
            reclaimed_voice_ids,
            ..
        } = item
        {
            reclaimed = reclaimed_voice_ids;
        }
    }
    assert!(reclaimed.contains(&v3.voice_id));
    assert!(reclaimed.contains(&v4.voice_id));
    assert!(!reclaimed.contains(&v2.voice_id));
    assert!(allocator.member_state(4).is_none());
    Ok(())
}

#[test]
fn sostenuto_pedal_and_non_mpe_rpn_handling() -> Result<(), MpeAllocatorError> {
    let mut allocator = MpeZoneChannelAllocator::new(
        MpeZoneLayout::single_lower(3)?,
        MpeAllocatorPolicy::default(),
    )?;
    let _ = allocator.process_control_change(0, 66, 127, 10)?;
    let d1 = allocator.allocate_note_on(MpeZoneKind::Lower, 501, 65, 95, 20, Some(150))?;
    let off = allocator.release_note_off(MpeZoneKind::Lower, Some(501), 65, 20, 40)?;
    assert_eq!(off.transitioned_to_sustained, vec![d1.voice_id]);

    let _ = allocator.process_control_change(0, 66, 0, 100)?;
    let done = allocator.advance_clock(250)?;
    assert_eq!(done.reclaimed_voice_ids, vec![d1.voice_id]);

    let non_mpe = vec![
        EmittedMpeMessage::ControlChange(0, 100, 2),
        EmittedMpeMessage::ControlChange(0, 101, 0),
        EmittedMpeMessage::ControlChange(0, 6, 64),
    ];
    let outcomes = send_rpn_sequence(&mut allocator, &non_mpe, 260)?;
    assert!(outcomes.contains(&McmDecodeOutcome::IgnoredNonMpeRpn(0, 0, 2)));
    Ok(())
}
