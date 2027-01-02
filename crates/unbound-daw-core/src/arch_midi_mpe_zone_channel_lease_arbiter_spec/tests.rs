use super::{
    AllocationOutcome, ArbiterError, ChannelResetCommand, LeaseState, MpeZoneChannelLeaseArbiter,
    MpeZoneConfig, MpeZoneKind, NoteOffOutcome, SamePitchReusePolicy, VoiceState, VoiceStealPolicy,
};

#[test]
fn zone_registration_and_conflict_validation() -> Result<(), ArbiterError> {
    let mut arbiter = MpeZoneChannelLeaseArbiter::new();

    let lower_channels = arbiter.register_zone(MpeZoneConfig::lower_default(1, 7))?;
    assert_eq!(lower_channels, vec![1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(MpeZoneKind::Lower.manager_channel(), 0);

    let upper_channels = arbiter.register_zone(MpeZoneConfig::upper_default(2, 7))?;
    assert_eq!(upper_channels, vec![14, 13, 12, 11, 10, 9, 8]);
    assert_eq!(MpeZoneKind::Upper.manager_channel(), 15);

    let dup_err = arbiter.register_zone(MpeZoneConfig::lower_default(1, 2));
    assert!(matches!(
        dup_err,
        Err(ArbiterError::DuplicateZoneId { zone_id: 1 })
    ));

    let same_kind_err = arbiter.register_zone(MpeZoneConfig::lower_default(9, 1));
    assert!(matches!(
        same_kind_err,
        Err(ArbiterError::InvalidZoneConfiguration(_))
    ));

    let mut conflict_arbiter = MpeZoneChannelLeaseArbiter::new();
    conflict_arbiter.register_zone(MpeZoneConfig::lower_default(10, 10))?;
    let overlap_err = conflict_arbiter.register_zone(MpeZoneConfig::upper_default(20, 6));
    assert!(matches!(
        overlap_err,
        Err(ArbiterError::MemberChannelConflict {
            channel: 10,
            existing_zone_id: 10,
            requested_zone_id: 20,
        })
    ));

    let mut bad_cfg = MpeZoneConfig::lower_default(30, 0);
    assert!(matches!(
        bad_cfg.validate(),
        Err(ArbiterError::InvalidZoneConfiguration(_))
    ));
    bad_cfg.member_channel_count = 4;
    bad_cfg.member_pitch_bend_range_semitones = 0;
    assert!(matches!(
        bad_cfg.validate(),
        Err(ArbiterError::InvalidPitchBendRange { semitones: 0 })
    ));

    let audit = arbiter.audit_invariants();
    assert!(audit.is_healthy());
    assert_eq!(audit.zone_count, 2);
    assert_eq!(audit.channel_count, 14);
    assert_eq!(audit.idle_channel_count, 14);
    Ok(())
}

#[test]
fn fresh_allocation_and_same_pitch_reuse_policies() -> Result<(), ArbiterError> {
    let mut arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut cfg = MpeZoneConfig::lower_default(1, 3);
    cfg.release_tail_ticks = 100;
    cfg.same_pitch_reuse = SamePitchReusePolicy::RetriggerActiveOrReleasing;
    arbiter.register_zone(cfg)?;

    let first = arbiter.note_on(1, 60, 90, 10)?;
    let (v1, ch1) = match first {
        AllocationOutcome::FreshChannel {
            voice_id,
            channel,
            lease_epoch,
            ..
        } => {
            assert_eq!(lease_epoch, 1);
            (voice_id, channel)
        }
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    };

    arbiter.set_pitch_bend(ch1, 12000, 12)?;
    arbiter.set_cc(ch1, 74, 110, 12)?;

    let reused_active = arbiter.note_on(1, 60, 105, 20)?;
    match reused_active {
        AllocationOutcome::ReusedSamePitch {
            voice_id,
            previous_voice_id,
            channel,
            lease_epoch,
            previous_state,
            reset_plan,
        } => {
            assert_eq!(previous_voice_id, v1);
            assert_eq!(channel, ch1);
            assert_eq!(lease_epoch, 2);
            assert_eq!(previous_state, VoiceState::Active);
            assert!(
                reset_plan
                    .commands
                    .iter()
                    .any(|c| matches!(c, ChannelResetCommand::PitchBendCenter { .. }))
            );
            assert!(reset_plan.commands.iter().any(|c| matches!(
                c,
                ChannelResetCommand::ControlChange {
                    controller: 74,
                    value: 64,
                    ..
                }
            )));
            assert_ne!(voice_id, v1);
        }
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    }

    let slot = match arbiter.channel_slot(ch1) {
        Some(s) => s,
        None => return Err(ArbiterError::ChannelNotAssigned { channel: ch1 }),
    };
    assert_eq!(slot.expression.pitch_bend_14bit, 8192);
    assert_eq!(slot.expression.timbre_cc74, 64);

    let off = arbiter.note_off(1, 60, 30)?;
    assert!(matches!(off, NoteOffOutcome::EnteredReleaseTail { .. }));

    let reused_tail = arbiter.note_on(1, 60, 88, 40)?;
    assert!(matches!(
        reused_tail,
        AllocationOutcome::ReusedSamePitch {
            channel,
            previous_state: VoiceState::ReleasingTail,
            ..
        } if channel == ch1
    ));

    let mut disabled_arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut disabled_cfg = MpeZoneConfig::lower_default(2, 3);
    disabled_cfg.same_pitch_reuse = SamePitchReusePolicy::Disabled;
    disabled_arbiter.register_zone(disabled_cfg)?;
    let d1 = disabled_arbiter.note_on(2, 60, 80, 1)?;
    let d2 = disabled_arbiter.note_on(2, 60, 85, 2)?;
    let ch_d1 = match d1 {
        AllocationOutcome::FreshChannel { channel, .. } => channel,
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    };
    let ch_d2 = match d2 {
        AllocationOutcome::FreshChannel { channel, .. } => channel,
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    };
    assert_ne!(ch_d1, ch_d2);
    assert!(arbiter.audit_invariants().is_healthy());
    assert!(disabled_arbiter.audit_invariants().is_healthy());
    Ok(())
}

#[test]
fn voice_stealing_oldest_and_quietest_strategies() -> Result<(), ArbiterError> {
    let mut oldest_arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut oldest_cfg = MpeZoneConfig::lower_default(1, 2);
    oldest_cfg.steal_policy = VoiceStealPolicy::OldestActiveFirst;
    oldest_cfg.same_pitch_reuse = SamePitchReusePolicy::Disabled;
    oldest_arbiter.register_zone(oldest_cfg)?;

    let a1 = oldest_arbiter.note_on(1, 60, 120, 10)?;
    let _a2 = oldest_arbiter.note_on(1, 64, 30, 20)?;
    let a1_id = match a1 {
        AllocationOutcome::FreshChannel { voice_id, .. } => voice_id,
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    };
    let stolen_oldest = oldest_arbiter.note_on(1, 67, 100, 30)?;
    assert!(matches!(
        stolen_oldest,
        AllocationOutcome::StolenVoice {
            stolen_voice_id,
            stolen_note: 60,
            stolen_velocity: 120,
            ..
        } if stolen_voice_id == a1_id
    ));
    assert!(oldest_arbiter.audit_invariants().is_healthy());

    let mut quiet_arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut quiet_cfg = MpeZoneConfig::lower_default(1, 2);
    quiet_cfg.steal_policy = VoiceStealPolicy::QuietVelocityFirst;
    quiet_cfg.same_pitch_reuse = SamePitchReusePolicy::Disabled;
    quiet_arbiter.register_zone(quiet_cfg)?;

    let _q1 = quiet_arbiter.note_on(1, 60, 110, 10)?;
    let q2 = quiet_arbiter.note_on(1, 64, 25, 20)?;
    let q2_id = match q2 {
        AllocationOutcome::FreshChannel { voice_id, .. } => voice_id,
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    };
    let stolen_quiet = quiet_arbiter.note_on(1, 67, 95, 30)?;
    assert!(matches!(
        stolen_quiet,
        AllocationOutcome::StolenVoice {
            stolen_voice_id,
            stolen_note: 64,
            stolen_velocity: 25,
            ..
        } if stolen_voice_id == q2_id
    ));

    let mut reject_arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut reject_cfg = MpeZoneConfig::lower_default(1, 1);
    reject_cfg.steal_policy = VoiceStealPolicy::RejectWhenFull;
    reject_cfg.same_pitch_reuse = SamePitchReusePolicy::Disabled;
    reject_arbiter.register_zone(reject_cfg)?;
    reject_arbiter.note_on(1, 60, 80, 1)?;
    let full_err = reject_arbiter.note_on(1, 62, 80, 2);
    assert!(matches!(
        full_err,
        Err(ArbiterError::PoolExhausted {
            zone_id: 1,
            active_voices: 1,
            max_voices: 1,
        })
    ));

    let mut weighted_arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut weighted_cfg = MpeZoneConfig::lower_default(1, 2);
    weighted_cfg.steal_policy = VoiceStealPolicy::WeightedScore {
        age_weight_bps: 10,
        velocity_weight_bps: 100,
        releasing_bonus_bps: 500,
    };
    weighted_cfg.same_pitch_reuse = SamePitchReusePolicy::Disabled;
    weighted_arbiter.register_zone(weighted_cfg)?;
    let _w1 = weighted_arbiter.note_on(1, 60, 120, 1)?;
    let w2 = weighted_arbiter.note_on(1, 64, 15, 2)?;
    let w2_id = match w2 {
        AllocationOutcome::FreshChannel { voice_id, .. } => voice_id,
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    };
    let stolen_weighted = weighted_arbiter.note_on(1, 67, 90, 5)?;
    assert!(matches!(
        stolen_weighted,
        AllocationOutcome::StolenVoice {
            stolen_voice_id,
            ..
        } if stolen_weighted_matches(stolen_voice_id, w2_id)
    ));
    Ok(())
}

fn stolen_weighted_matches(actual: u64, target: u64) -> bool {
    actual == target
}

#[test]
fn delayed_release_tail_reclaim_and_expression_reset() -> Result<(), ArbiterError> {
    let mut arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut cfg = MpeZoneConfig::lower_default(1, 2);
    cfg.release_tail_ticks = 200;
    arbiter.register_zone(cfg)?;

    let alloc = arbiter.note_on(1, 60, 100, 100)?;
    let (v1, ch1) = match alloc {
        AllocationOutcome::FreshChannel {
            voice_id, channel, ..
        } => (voice_id, channel),
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    };

    arbiter.set_pitch_bend(ch1, 15000, 110)?;
    arbiter.set_channel_pressure(ch1, 90, 110)?;
    arbiter.set_cc(ch1, 74, 120, 110)?;
    arbiter.set_cc(ch1, 11, 80, 110)?;
    arbiter.set_cc(ch1, 19, 55, 110)?;

    let off = arbiter.note_off(1, 60, 150)?;
    assert!(matches!(
        off,
        NoteOffOutcome::EnteredReleaseTail {
            voice_id,
            tail_expires_at_tick: 350,
            ..
        } if voice_id == v1
    ));

    let early_report = arbiter.advance_tick(349)?;
    assert!(early_report.retired_voice_ids.is_empty());
    assert!(early_report.reclaimed_channels.is_empty());
    let slot_mid = match arbiter.channel_slot(ch1) {
        Some(s) => s,
        None => return Err(ArbiterError::ChannelNotAssigned { channel: ch1 }),
    };
    assert_eq!(slot_mid.state, LeaseState::ReleasingTail);

    let final_report = arbiter.advance_tick(350)?;
    assert_eq!(final_report.retired_voice_ids, vec![v1]);
    assert_eq!(final_report.reclaimed_channels, vec![ch1]);
    assert_eq!(final_report.reset_plans.len(), 1);
    let cmds = &final_report.reset_plans[0].commands;
    assert!(
        cmds.iter()
            .any(|c| matches!(c, ChannelResetCommand::AllNotesOff { channel } if *channel == ch1))
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        ChannelResetCommand::ResetAllControllers { channel } if *channel == ch1
    )));
    assert!(
        cmds.iter()
            .any(|c| matches!(c, ChannelResetCommand::PitchBendCenter { value: 8192, .. }))
    );
    assert!(
        cmds.iter()
            .any(|c| matches!(c, ChannelResetCommand::ChannelPressureZero { .. }))
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        ChannelResetCommand::ControlChange {
            controller: 74,
            value: 64,
            ..
        }
    )));
    assert!(cmds.iter().any(|c| matches!(
        c,
        ChannelResetCommand::ControlChange {
            controller: 19,
            value: 0,
            ..
        }
    )));

    let slot_after = match arbiter.channel_slot(ch1) {
        Some(s) => s,
        None => return Err(ArbiterError::ChannelNotAssigned { channel: ch1 }),
    };
    assert_eq!(slot_after.state, LeaseState::Idle);
    assert!(slot_after.expression.is_neutral(64));
    assert!(arbiter.audit_invariants().is_healthy());
    Ok(())
}

#[test]
fn sustain_pedal_holds_until_release() -> Result<(), ArbiterError> {
    let mut arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut cfg = MpeZoneConfig::lower_default(1, 2);
    cfg.release_tail_ticks = 0;
    arbiter.register_zone(cfg)?;

    let alloc = arbiter.note_on(1, 62, 95, 10)?;
    let (v1, ch1) = match alloc {
        AllocationOutcome::FreshChannel {
            voice_id, channel, ..
        } => (voice_id, channel),
        other => return Err(ArbiterError::InvalidZoneConfiguration(format!("{other:?}"))),
    };

    arbiter.set_cc(ch1, 64, 127, 15)?;
    let held = arbiter.note_off(1, 62, 20)?;
    assert!(matches!(
        held,
        NoteOffOutcome::HeldBySustainPedal { voice_id, .. } if voice_id == v1
    ));

    let released = arbiter.set_cc(ch1, 64, 0, 30)?;
    assert_eq!(released.len(), 1);
    assert!(matches!(
        released[0],
        NoteOffOutcome::ImmediatelyReclaimed { voice_id, .. } if voice_id == v1
    ));

    let slot = match arbiter.channel_slot(ch1) {
        Some(s) => s,
        None => return Err(ArbiterError::ChannelNotAssigned { channel: ch1 }),
    };
    assert_eq!(slot.state, LeaseState::Idle);
    assert_eq!(arbiter.metrics().total_sustain_holds, 1);
    assert_eq!(arbiter.metrics().total_pedal_releases, 1);
    assert!(arbiter.audit_invariants().is_healthy());
    Ok(())
}

#[test]
fn shared_channel_quarantine_and_chinese_error_messages() -> Result<(), ArbiterError> {
    let mut arbiter = MpeZoneChannelLeaseArbiter::new();
    let mut cfg = MpeZoneConfig::lower_default(1, 1);
    cfg.max_voices_per_channel = 2;
    cfg.same_pitch_reuse = SamePitchReusePolicy::Disabled;
    arbiter.register_zone(cfg)?;

    let first = arbiter.note_on(1, 60, 80, 1)?;
    let second = arbiter.note_on(1, 64, 82, 2)?;
    assert!(matches!(first, AllocationOutcome::FreshChannel { .. }));
    assert!(matches!(
        second,
        AllocationOutcome::SharedChannel {
            channel: 1,
            channel_voice_count: 2,
            ..
        }
    ));

    let reg_err = arbiter.advance_tick(0);
    assert!(matches!(
        reg_err,
        Err(ArbiterError::TimestampRegression {
            current_tick: 2,
            requested_tick: 0,
        })
    ));
    if let Err(err) = reg_err {
        let msg = err.to_string();
        assert!(msg.contains("不可回退"));
    }

    let q_plan = arbiter.quarantine_channel(1, "异常卡音隔离测试", 5)?;
    assert!(q_plan.hard_cut_sound);
    let blocked = arbiter.set_pitch_bend(1, 9000, 6);
    assert!(matches!(
        blocked,
        Err(ArbiterError::ChannelQuarantined { channel: 1 })
    ));
    if let Err(err) = blocked {
        assert!(err.to_string().contains("隔离保护"));
    }

    arbiter.clear_quarantine(1, 10)?;
    let report = arbiter.render_status_report();
    assert!(report.contains("健康状态=正常"));

    let remove_plans = arbiter.remove_zone(1)?;
    assert_eq!(remove_plans.len(), 1);
    assert!(arbiter.audit_invariants().is_healthy());
    Ok(())
}
