use super::{
    AllocationKind, ChannelRole, McmMessage, MpeAllocatorEngine, MpeError, MpeZoneKind,
    MpeZoneLayout, NoteOffOutcome, NoteOnOrOffOutcome, VoiceState, VoiceStealPolicy, ZoneConfig,
};

fn assert_approx(actual: f32, target: f32, tolerance: f32) -> Result<(), String> {
    if (actual - target).abs() <= tolerance {
        Ok(())
    } else {
        Err(format!(
            "数值偏差超出容差：实际={}，预期={}，容差={}",
            actual, target, tolerance
        ))
    }
}

#[test]
fn mcm_lower_and_upper_zone_basic_layout() -> Result<(), String> {
    let mut layout = MpeZoneLayout::new_disabled();

    let lower_outcome = layout
        .apply_mcm(McmMessage::new_lower(5).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(lower_outcome.configured_zone, MpeZoneKind::Lower);
    assert_eq!(lower_outcome.new_member_count, 5);
    assert!(!lower_outcome.opposite_zone_trimmed);
    assert_eq!(layout.lower.member_channels(), vec![2, 3, 4, 5, 6]);
    assert_eq!(
        layout.zone_for_channel(1).map_err(|e| e.to_string())?,
        Some((MpeZoneKind::Lower, ChannelRole::Master))
    );
    assert_eq!(
        layout.zone_for_channel(6).map_err(|e| e.to_string())?,
        Some((MpeZoneKind::Lower, ChannelRole::Member))
    );
    assert_eq!(layout.zone_for_channel(7).map_err(|e| e.to_string())?, None);

    let upper_outcome = layout
        .apply_mcm(McmMessage::new_upper(4).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(upper_outcome.configured_zone, MpeZoneKind::Upper);
    assert_eq!(upper_outcome.new_member_count, 4);
    assert!(!upper_outcome.opposite_zone_trimmed);
    assert_eq!(layout.upper.member_channels(), vec![12, 13, 14, 15]);
    assert_eq!(
        layout.zone_for_channel(16).map_err(|e| e.to_string())?,
        Some((MpeZoneKind::Upper, ChannelRole::Master))
    );
    assert_eq!(
        layout.zone_for_channel(12).map_err(|e| e.to_string())?,
        Some((MpeZoneKind::Upper, ChannelRole::Member))
    );
    Ok(())
}

#[test]
fn mcm_overlap_auto_trims_opposite_zone() -> Result<(), String> {
    let mut layout = MpeZoneLayout::new_disabled();
    layout
        .apply_mcm(McmMessage::new_lower(10).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let outcome = layout
        .apply_mcm(McmMessage::new_upper(6).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    assert!(outcome.opposite_zone_trimmed);
    assert_eq!(outcome.opposite_previous_count, 10);
    assert_eq!(outcome.opposite_new_count, 8);
    assert_eq!(layout.lower.member_channels(), vec![2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(layout.upper.member_channels(), vec![10, 11, 12, 13, 14, 15]);
    layout.validate().map_err(|e| e.to_string())?;

    let full_lower = layout
        .apply_mcm(McmMessage::new_lower(15).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!(full_lower.opposite_zone_trimmed);
    assert_eq!(full_lower.opposite_new_count, 0);
    assert!(!layout.upper.is_active());
    assert_eq!(layout.lower.member_channels().len(), 15);
    Ok(())
}

#[test]
fn mcm_and_layout_validation_errors_are_chinese() {
    let bad_master = McmMessage::from_rpn(2, 0, 6, 4);
    assert_eq!(
        bad_master,
        Err(MpeError::InvalidMcmMasterChannel { channel: 2 })
    );
    if let Err(err) = bad_master {
        assert!(err.to_string().contains("无效的配区主通道"));
    }

    let bad_rpn = McmMessage::from_rpn(1, 0, 5, 4);
    assert_eq!(bad_rpn, Err(MpeError::InvalidMcmRpn { msb: 0, lsb: 5 }));
    if let Err(err) = bad_rpn {
        assert!(err.to_string().contains("注册参数编号"));
    }

    let bad_count = McmMessage::new_lower(16);
    assert_eq!(bad_count, Err(MpeError::InvalidMemberCount { count: 16 }));
    if let Err(err) = bad_count {
        assert!(err.to_string().contains("成员通道数量"));
    }

    let invalid_layout = MpeZoneLayout {
        lower: ZoneConfig {
            zone: MpeZoneKind::Lower,
            member_count: 10,
            master_pitch_bend_range_semitones: 2.0,
            member_pitch_bend_range_semitones: 48.0,
        },
        upper: ZoneConfig {
            zone: MpeZoneKind::Upper,
            member_count: 6,
            master_pitch_bend_range_semitones: 2.0,
            member_pitch_bend_range_semitones: 48.0,
        },
    };
    let check = invalid_layout.validate();
    assert!(matches!(check, Err(MpeError::InvalidZoneLayout { .. })));
    if let Err(err) = check {
        assert!(err.to_string().contains("重叠通道"));
    }
}

#[test]
fn allocator_idle_lru_rotation_and_same_pitch_reuse() -> Result<(), String> {
    let mut engine = MpeAllocatorEngine::new(VoiceStealPolicy::OldestReleased);
    engine
        .apply_mcm(McmMessage::new_lower(3).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    let a = engine
        .note_on(MpeZoneKind::Lower, 60, 100)
        .map_err(|e| e.to_string())?;
    let b = engine
        .note_on(MpeZoneKind::Lower, 64, 90)
        .map_err(|e| e.to_string())?;
    assert_eq!(a.channel, 2);
    assert_eq!(a.kind, AllocationKind::IdleLru);
    assert_eq!(b.channel, 3);
    assert_eq!(b.kind, AllocationKind::IdleLru);

    let reused = engine
        .note_on(MpeZoneKind::Lower, 60, 115)
        .map_err(|e| e.to_string())?;
    assert_eq!(reused.channel, 2);
    assert_eq!(reused.kind, AllocationKind::SamePitchReuse);
    assert_eq!(engine.active_voice_count(MpeZoneKind::Lower), 2);

    let off_a = engine
        .note_off(MpeZoneKind::Lower, 60, 40)
        .map_err(|e| e.to_string())?;
    assert!(matches!(off_a, NoteOffOutcome::Released(_)));

    let c = engine
        .note_on(MpeZoneKind::Lower, 67, 80)
        .map_err(|e| e.to_string())?;
    assert_eq!(c.channel, 4);
    assert_eq!(c.kind, AllocationKind::IdleLru);

    let d = engine
        .note_on(MpeZoneKind::Lower, 72, 85)
        .map_err(|e| e.to_string())?;
    assert_eq!(d.channel, 2);
    assert_eq!(d.kind, AllocationKind::IdleLru);
    Ok(())
}

#[test]
fn allocator_voice_stealing_oldest_released_oldest_held_and_lowest_velocity() -> Result<(), String>
{
    let mut engine = MpeAllocatorEngine::new(VoiceStealPolicy::OldestReleased);
    engine
        .apply_mcm(McmMessage::new_lower(2).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    engine
        .set_master_sustain(MpeZoneKind::Lower, 127)
        .map_err(|e| e.to_string())?;
    engine
        .note_on(MpeZoneKind::Lower, 60, 110)
        .map_err(|e| e.to_string())?;
    engine
        .note_on(MpeZoneKind::Lower, 64, 50)
        .map_err(|e| e.to_string())?;

    let sustained = engine
        .note_off(MpeZoneKind::Lower, 64, 0)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        sustained,
        NoteOffOutcome::Sustained {
            zone: MpeZoneKind::Lower,
            channel: 3,
            note: 64
        }
    );

    let stolen_rel = engine
        .note_on(MpeZoneKind::Lower, 67, 95)
        .map_err(|e| e.to_string())?;
    assert_eq!(stolen_rel.channel, 3);
    assert_eq!(
        stolen_rel.kind,
        AllocationKind::VoiceStolen {
            stolen_note: 64,
            stolen_velocity: 50,
            stolen_was_sustained: true,
        }
    );

    engine.set_steal_policy(VoiceStealPolicy::OldestHeld);
    let stolen_old = engine
        .note_on(MpeZoneKind::Lower, 71, 40)
        .map_err(|e| e.to_string())?;
    assert_eq!(stolen_old.channel, 2);
    assert_eq!(
        stolen_old.kind,
        AllocationKind::VoiceStolen {
            stolen_note: 60,
            stolen_velocity: 110,
            stolen_was_sustained: false,
        }
    );

    engine.set_steal_policy(VoiceStealPolicy::LowestVelocity);
    let stolen_low = engine
        .note_on(MpeZoneKind::Lower, 74, 120)
        .map_err(|e| e.to_string())?;
    assert_eq!(stolen_low.channel, 2);
    assert_eq!(
        stolen_low.kind,
        AllocationKind::VoiceStolen {
            stolen_note: 71,
            stolen_velocity: 40,
            stolen_was_sustained: false,
        }
    );
    Ok(())
}

#[test]
fn sustain_pedal_master_and_member_release_semantics() -> Result<(), String> {
    let mut engine = MpeAllocatorEngine::new(VoiceStealPolicy::OldestHeld);
    engine
        .apply_mcm(McmMessage::new_upper(2).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    engine
        .set_master_sustain(MpeZoneKind::Upper, 100)
        .map_err(|e| e.to_string())?;
    let n1 = engine
        .note_on(MpeZoneKind::Upper, 72, 100)
        .map_err(|e| e.to_string())?;
    let n2 = engine
        .note_on(MpeZoneKind::Upper, 76, 90)
        .map_err(|e| e.to_string())?;

    engine
        .set_member_sustain(MpeZoneKind::Upper, n2.channel, 127)
        .map_err(|e| e.to_string())?;

    let off1 = engine
        .note_on_or_zero_off(MpeZoneKind::Upper, 72, 0)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        off1,
        NoteOnOrOffOutcome::ReleasedOrSustained(NoteOffOutcome::Sustained {
            zone: MpeZoneKind::Upper,
            channel: n1.channel,
            note: 72
        })
    );
    engine
        .note_off(MpeZoneKind::Upper, 76, 20)
        .map_err(|e| e.to_string())?;

    let released_by_master = engine
        .set_master_sustain(MpeZoneKind::Upper, 0)
        .map_err(|e| e.to_string())?;
    assert_eq!(released_by_master.len(), 1);
    assert_eq!(released_by_master[0].note, 72);
    assert_eq!(engine.active_voice_count(MpeZoneKind::Upper), 1);

    let slot2 = engine
        .slot(MpeZoneKind::Upper, n2.channel)
        .ok_or_else(|| String::from("缺少预期通道槽位"))?;
    assert_eq!(slot2.state, VoiceState::Sustained);

    let released_by_member = engine
        .set_member_sustain(MpeZoneKind::Upper, n2.channel, 0)
        .map_err(|e| e.to_string())?;
    assert!(released_by_member.is_some());
    assert_eq!(engine.active_voice_count(MpeZoneKind::Upper), 0);
    Ok(())
}

#[test]
fn three_dimensional_expression_and_master_synthesis() -> Result<(), String> {
    let mut engine = MpeAllocatorEngine::with_layout(
        MpeZoneLayout::default_lower_full(),
        VoiceStealPolicy::OldestReleased,
    )
    .map_err(|e| e.to_string())?;

    let alloc = engine
        .note_on(MpeZoneKind::Lower, 60, 100)
        .map_err(|e| e.to_string())?;

    engine
        .set_pitch_bend_range(MpeZoneKind::Lower, ChannelRole::Master, 2.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_pitch_bend_range(MpeZoneKind::Lower, ChannelRole::Member, 48.0)
        .map_err(|e| e.to_string())?;

    engine
        .set_master_pitch_bend(MpeZoneKind::Lower, 16383)
        .map_err(|e| e.to_string())?;
    engine
        .set_member_pitch_bend(MpeZoneKind::Lower, alloc.channel, 0)
        .map_err(|e| e.to_string())?;
    engine
        .set_member_timbre(MpeZoneKind::Lower, alloc.channel, 64)
        .map_err(|e| e.to_string())?;
    engine
        .set_master_timbre(MpeZoneKind::Lower, 127)
        .map_err(|e| e.to_string())?;
    engine
        .set_member_pressure(MpeZoneKind::Lower, alloc.channel, 64)
        .map_err(|e| e.to_string())?;
    engine
        .set_master_pressure(MpeZoneKind::Lower, 100)
        .map_err(|e| e.to_string())?;

    let eff = engine
        .effective_expression(MpeZoneKind::Lower, alloc.channel)
        .map_err(|e| e.to_string())?;
    assert_approx(eff.master_pitch_bend_semitones, 2.0, 0.001)?;
    assert_approx(eff.member_pitch_bend_semitones, -48.0, 0.001)?;
    assert_approx(eff.total_pitch_bend_semitones, -46.0, 0.001)?;
    let eff_note = eff
        .effective_midi_note
        .ok_or_else(|| String::from("有效音高为空"))?;
    assert_approx(eff_note, 14.0, 0.001)?;
    assert_approx(eff.effective_timbre, 1.0, 0.001)?;
    assert_approx(eff.effective_pressure, 1.0, 0.001)?;

    let center_semi =
        MpeAllocatorEngine::pitch_bend_raw_to_semitones(8192, 48.0).map_err(|e| e.to_string())?;
    assert_approx(center_semi, 0.0, 0.0001)?;
    Ok(())
}

#[test]
fn all_notes_off_and_reset_controllers_clear_state() -> Result<(), String> {
    let mut engine = MpeAllocatorEngine::new(VoiceStealPolicy::OldestReleased);
    engine
        .apply_mcm(McmMessage::new_lower(4).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    engine
        .apply_mcm(McmMessage::new_upper(3).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    engine
        .set_master_sustain(MpeZoneKind::Lower, 127)
        .map_err(|e| e.to_string())?;
    let l1 = engine
        .note_on(MpeZoneKind::Lower, 60, 100)
        .map_err(|e| e.to_string())?;
    engine
        .note_on(MpeZoneKind::Lower, 64, 90)
        .map_err(|e| e.to_string())?;
    engine
        .note_off(MpeZoneKind::Lower, 60, 0)
        .map_err(|e| e.to_string())?;
    engine
        .note_on(MpeZoneKind::Upper, 80, 110)
        .map_err(|e| e.to_string())?;

    engine
        .set_member_pitch_bend(MpeZoneKind::Lower, l1.channel, 12000)
        .map_err(|e| e.to_string())?;
    engine
        .set_master_pressure(MpeZoneKind::Lower, 90)
        .map_err(|e| e.to_string())?;

    let cleared = engine.all_notes_off_all_zones();
    assert_eq!(cleared.len(), 3);
    assert_eq!(engine.active_voice_count(MpeZoneKind::Lower), 0);
    assert_eq!(engine.active_voice_count(MpeZoneKind::Upper), 0);
    assert!(!engine.master_expression(MpeZoneKind::Lower).sustain_pedal);

    engine
        .reset_zone_controllers(MpeZoneKind::Lower)
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.master_expression(MpeZoneKind::Lower).pressure, 0);
    let slot = engine
        .slot(MpeZoneKind::Lower, l1.channel)
        .ok_or_else(|| String::from("缺少预期通道槽位"))?;
    assert_eq!(slot.expression.pitch_bend_raw, 8192);
    assert_eq!(slot.expression.timbre_cc74, 64);
    assert_eq!(slot.expression.pressure, 0);
    Ok(())
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let mut engine = MpeAllocatorEngine::new(VoiceStealPolicy::OldestReleased);
    assert_eq!(
        engine.note_on(MpeZoneKind::Lower, 60, 100),
        Err(MpeError::ZoneInactive {
            zone: MpeZoneKind::Lower
        })
    );

    if let Ok(msg) = McmMessage::new_lower(2)
        && engine.apply_mcm(msg).is_ok()
    {
        assert_eq!(
            engine.note_on(MpeZoneKind::Lower, 60, 0),
            Err(MpeError::ZeroVelocityNoteOn)
        );
        assert_eq!(
            engine.note_on(MpeZoneKind::Lower, 128, 100),
            Err(MpeError::InvalidMidiDataByte {
                field: "音高",
                value: 128
            })
        );
        assert_eq!(
            engine.set_member_pitch_bend(MpeZoneKind::Lower, 2, 16384),
            Err(MpeError::InvalidPitchBendRaw { raw: 16384 })
        );
        assert_eq!(
            engine.set_member_timbre(MpeZoneKind::Lower, 10, 64),
            Err(MpeError::ChannelNotInZone {
                zone: MpeZoneKind::Lower,
                channel: 10
            })
        );
        assert_eq!(
            engine.set_pitch_bend_range(MpeZoneKind::Lower, ChannelRole::Member, f32::NAN),
            Err(MpeError::InvalidPitchBendRange)
        );
    }
}
