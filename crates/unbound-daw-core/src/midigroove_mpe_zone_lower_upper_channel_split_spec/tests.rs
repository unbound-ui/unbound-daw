use super::{
    MpeChannelRole, MpeMessageKind, MpeRouteTarget, MpeRoutingMode, MpeVoiceAllocator, MpeZoneId,
    MpeZoneSplitConfig, MpeZoneSplitError, MpeZoneSplitRouter,
};

#[test]
fn single_lower_full_15_channels_and_master() {
    let cfg = match MpeZoneSplitConfig::single_lower(15) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(cfg.mode(), MpeRoutingMode::SingleLower);
    let members = cfg.member_channels(MpeZoneId::Lower);
    assert_eq!(members.len(), 15);
    assert!(members.contains(&2));
    assert!(members.contains(&16));
    assert!(!members.contains(&1));
    assert!(cfg.member_channels(MpeZoneId::Upper).is_empty());
    assert_eq!(cfg.classify_channel(1), Ok(MpeChannelRole::LowerMaster));
    assert_eq!(cfg.classify_channel(16), Ok(MpeChannelRole::LowerMember));
    assert_eq!(cfg.member_channel_mask(MpeZoneId::Lower), 0xFFFE);
    assert_eq!(cfg.member_channel_mask(MpeZoneId::Upper), 0x0000);
}

#[test]
fn single_upper_full_15_channels_and_master() {
    let cfg = match MpeZoneSplitConfig::single_upper(15) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(cfg.mode(), MpeRoutingMode::SingleUpper);
    let members = cfg.member_channels(MpeZoneId::Upper);
    assert_eq!(members.len(), 15);
    assert!(members.contains(&1));
    assert!(members.contains(&15));
    assert!(!members.contains(&16));
    assert_eq!(cfg.classify_channel(16), Ok(MpeChannelRole::UpperMaster));
    assert_eq!(cfg.classify_channel(1), Ok(MpeChannelRole::UpperMember));
    assert_eq!(cfg.member_channel_mask(MpeZoneId::Upper), 0x7FFF);
}

#[test]
fn dual_split_valid_and_overflow_rejected() {
    let cfg = match MpeZoneSplitConfig::dual_split(7, 7) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(cfg.mode(), MpeRoutingMode::DualSplit);
    assert_eq!(cfg.classify_channel(1), Ok(MpeChannelRole::LowerMaster));
    assert_eq!(cfg.classify_channel(8), Ok(MpeChannelRole::LowerMember));
    assert_eq!(cfg.classify_channel(9), Ok(MpeChannelRole::UpperMember));
    assert_eq!(cfg.classify_channel(16), Ok(MpeChannelRole::UpperMaster));

    let err = MpeZoneSplitConfig::dual_split(8, 7);
    assert_eq!(
        err,
        Err(MpeZoneSplitError::DualZoneMemberOverflow {
            lower: 8,
            upper: 7,
            limit: 14,
        })
    );
    let text = match err {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(text.contains("双分区成员通道总数超出上限"));
}

#[test]
fn unassigned_middle_channels_pass_through() {
    let cfg = match MpeZoneSplitConfig::dual_split(3, 4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(cfg.classify_channel(4), Ok(MpeChannelRole::LowerMember));
    assert_eq!(cfg.classify_channel(5), Ok(MpeChannelRole::Unassigned));
    assert_eq!(cfg.classify_channel(11), Ok(MpeChannelRole::Unassigned));
    assert_eq!(cfg.classify_channel(12), Ok(MpeChannelRole::UpperMember));

    let router = match MpeZoneSplitRouter::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let decision = match router.route_incoming_message(7, MpeMessageKind::NoteOn { note: 60 }) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(decision.target, MpeRouteTarget::PassThrough { channel: 7 });
    assert_eq!(decision.effective_pitch_bend_range, None);
}

#[test]
fn master_channel_drops_notes_and_routes_globals() {
    let cfg = match MpeZoneSplitConfig::dual_split(5, 5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let router = match MpeZoneSplitRouter::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    let dropped_lower = match router.route_incoming_message(1, MpeMessageKind::NoteOn { note: 64 })
    {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(
        dropped_lower.target,
        MpeRouteTarget::Dropped {
            zone: MpeZoneId::Lower,
            channel: 1,
        }
    );

    let global_upper = match router.route_incoming_message(16, MpeMessageKind::SustainPedal) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(
        global_upper.target,
        MpeRouteTarget::ZoneMaster {
            zone: MpeZoneId::Upper,
            master_channel: 16,
        }
    );
    assert_eq!(global_upper.effective_pitch_bend_range, Some(2));
}

#[test]
fn allocator_round_robin_and_voice_stealing() {
    let cfg = match MpeZoneSplitConfig::dual_split(2, 2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let mut alloc = match MpeVoiceAllocator::new(cfg) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let a1 = match alloc.allocate_note(10, MpeZoneId::Lower, 60) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let a2 = match alloc.allocate_note(20, MpeZoneId::Lower, 64) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(a1.channel, 2);
    assert_eq!(a2.channel, 3);
    assert_eq!(alloc.free_count(MpeZoneId::Lower), 0);

    let a3 = match alloc.allocate_note(30, MpeZoneId::Lower, 67) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(a3.stolen_note_id, Some(10));
    assert_eq!(a3.channel, 2);
    assert!(alloc.active_binding(10).is_none());

    let a4 = match alloc.allocate_note(40, MpeZoneId::Lower, 64) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(a4.stolen_note_id, Some(20));
    assert_eq!(a4.channel, 3);
}

#[test]
fn mcm_apply_shrinks_opposite_zone_and_evicts_notes() {
    let cfg = match MpeZoneSplitConfig::dual_split(6, 6) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let mut router = match MpeZoneSplitRouter::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let _ = router.route_note_on(1, MpeZoneId::Upper, 72);
    let _ = router.route_note_on(2, MpeZoneId::Upper, 74);
    let (report, evicted) = match router.apply_mcm(MpeZoneId::Lower, 10) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(report.applied_count, 10);
    assert_eq!(report.shrunk_opposite_zone, Some(MpeZoneId::Upper));
    assert_eq!(report.shrunk_opposite_to, 4);
    assert_eq!(router.config().upper_member_count, 4);
    assert_eq!(evicted.len(), 2);

    let rpn = router.config().build_mcm_rpn_sequence(MpeZoneId::Lower);
    assert_eq!(rpn[0].controller, 101);
    assert_eq!(rpn[0].value, 0);
    assert_eq!(rpn[1].controller, 100);
    assert_eq!(rpn[1].value, 6);
    assert_eq!(rpn[2].controller, 6);
    assert_eq!(rpn[2].value, 10);
}

#[test]
fn route_note_lifecycle_and_zone_expression() {
    let cfg = match MpeZoneSplitConfig::single_lower(4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let mut router = match MpeZoneSplitRouter::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let on = match router.route_note_on(100, MpeZoneId::Lower, 60) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(on.effective_pitch_bend_range, Some(48));

    let expr = match router.route_zone_expression(100, MpeMessageKind::TimbreCc74) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(expr.target, on.target);

    let off = match router.route_note_off(100) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(off.message_kind, MpeMessageKind::NoteOff { note: 60 });
    assert_eq!(
        router.route_note_off(100),
        Err(MpeZoneSplitError::NoteNotFound { note_id: 100 })
    );
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let cfg = MpeZoneSplitConfig::disabled();
    assert_eq!(cfg.mode(), MpeRoutingMode::NonMpeStandard);
    let err_ch = cfg.classify_channel(0);
    assert_eq!(
        err_ch,
        Err(MpeZoneSplitError::InvalidChannel { channel: 0 })
    );

    let err_pb = MpeZoneSplitConfig::new(4, 0, 97, 48, 2, 2);
    assert_eq!(
        err_pb,
        Err(MpeZoneSplitError::PitchBendRangeOutOfRange {
            semitones: 97,
            max_semitones: 96,
        })
    );

    let router = match MpeZoneSplitRouter::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(
        router.route_master_broadcast(MpeZoneId::Upper, MpeMessageKind::ProgramChange),
        Err(MpeZoneSplitError::ZoneDisabled {
            zone: MpeZoneId::Upper,
        })
    );
}
