use super::*;
use std::collections::BTreeSet;

#[test]
fn test_zone_layout_and_boundary_validation() -> Result<(), MpeSpecError> {
    let full = MpeZoneLayout::default_lower_full();
    assert!(full.lower.is_enabled());
    assert!(!full.upper.is_enabled());
    assert_eq!(full.lower.member_range(), Some((1, 15)));
    assert_eq!(full.lower.member_channels().len(), 15);
    assert_eq!(full.zone_for_master(0), Some(MpeZoneId::Lower));
    assert_eq!(full.zone_for_master(15), None);
    assert_eq!(full.zone_for_member(1), Some(MpeZoneId::Lower));
    assert_eq!(full.zone_for_member(15), Some(MpeZoneId::Lower));
    assert!(full.unassigned_channels().is_empty());

    let split = MpeZoneLayout::default_split(7, 7)?;
    assert_eq!(split.lower.member_range(), Some((1, 7)));
    assert_eq!(split.upper.member_range(), Some((8, 14)));
    assert_eq!(split.zone_for_master(0), Some(MpeZoneId::Lower));
    assert_eq!(split.zone_for_master(15), Some(MpeZoneId::Upper));
    assert!(split.unassigned_channels().is_empty());

    let gap = MpeZoneLayout::default_split(5, 5)?;
    let want_unassigned: BTreeSet<u8> = [6, 7, 8, 9].into_iter().collect();
    assert_eq!(gap.unassigned_channels(), want_unassigned);

    let overlap = MpeZoneLayout::default_split(8, 7);
    assert_eq!(
        overlap,
        Err(MpeSpecError::ZoneOverlap {
            lower_end: 8,
            upper_start: 8,
        })
    );
    if let Err(err) = overlap {
        assert!(err.to_string().contains("重叠冲突"));
    }

    let invalid_count = MpeZoneSpec::new(MpeZoneId::Lower, 16, 48, 2);
    assert_eq!(
        invalid_count,
        Err(MpeSpecError::InvalidMemberCount {
            zone: MpeZoneId::Lower,
            count: 16,
        })
    );
    let invalid_bend = MpeZoneSpec::new(MpeZoneId::Upper, 4, 0, 2);
    assert_eq!(
        invalid_bend,
        Err(MpeSpecError::InvalidBendRange { semitones: 0 })
    );
    let invalid_bend_hi = MpeZoneSpec::new(MpeZoneId::Upper, 4, 97, 2);
    assert_eq!(
        invalid_bend_hi,
        Err(MpeSpecError::InvalidBendRange { semitones: 97 })
    );

    let bad_lower = MpeZoneSpec::new(MpeZoneId::Upper, 4, 48, 2)?;
    let valid_upper = MpeZoneSpec::new(MpeZoneId::Upper, 4, 48, 2)?;
    assert!(MpeZoneLayout::new(bad_lower, valid_upper).is_err());

    let valid_lower = MpeZoneSpec::new(MpeZoneId::Lower, 4, 48, 2)?;
    let bad_upper = MpeZoneSpec::new(MpeZoneId::Lower, 4, 48, 2)?;
    assert!(MpeZoneLayout::new(valid_lower, bad_upper).is_err());

    let rpn_msgs = valid_lower.to_bend_range_rpn_messages();
    assert_eq!(rpn_msgs.len(), 20);
    assert_eq!(rpn_msgs[0].channel, 0);
    assert_eq!(rpn_msgs[2].value, 2);
    assert_eq!(rpn_msgs[4].channel, 1);
    assert_eq!(rpn_msgs[6].value, 48);

    let disabled_upper = MpeZoneSpec::disabled(MpeZoneId::Upper);
    assert!(disabled_upper.to_bend_range_rpn_messages().is_empty());
    Ok(())
}

#[test]
fn test_mcm_parser_and_zone_shrinking_semantics() -> Result<(), MpeSpecError> {
    let mut parser = McmRpnParser::new();
    let mcm_lower = MpeConfigurationMessage::from_master_channel(0, 10)?;
    let seq = mcm_lower.to_cc_sequence();
    assert_eq!(parser.feed_cc(seq[0])?, None);
    assert_eq!(parser.feed_cc(seq[1])?, None);
    assert_eq!(parser.feed_cc(seq[2])?, Some(mcm_lower));
    assert_eq!(parser.feed_cc(seq[3])?, None);

    let bad_mcm = MpeConfigurationMessage::from_master_channel(3, 5);
    assert_eq!(bad_mcm, Err(MpeSpecError::InvalidMcmChannel(3)));
    if let Err(err) = bad_mcm {
        assert!(err.to_string().contains("主通道 0 或 15"));
    }

    let mut layout = MpeZoneLayout::default_split(6, 6)?;
    let shrink_upper = layout.apply_mcm(mcm_lower);
    assert_eq!(shrink_upper.applied_zone, MpeZoneId::Lower);
    assert_eq!(shrink_upper.new_member_count, 10);
    assert_eq!(
        shrink_upper.opposite_zone_adjusted,
        Some((MpeZoneId::Upper, 6, 4))
    );
    assert_eq!(layout.lower.member_range(), Some((1, 10)));
    assert_eq!(layout.upper.member_range(), Some((11, 14)));

    let full_upper = MpeConfigurationMessage::from_master_channel(15, 15)?;
    let disable_lower = layout.apply_mcm(full_upper);
    assert_eq!(
        disable_lower.opposite_zone_adjusted,
        Some((MpeZoneId::Lower, 10, 0))
    );
    assert!(!layout.lower.is_enabled());
    assert_eq!(layout.upper.member_range(), Some((0, 14)));

    let disable_upper = layout.apply_mcm(MpeConfigurationMessage::from_master_channel(15, 0)?);
    assert_eq!(disable_upper.new_member_count, 0);
    assert!(!layout.upper.is_enabled());
    assert_eq!(layout.unassigned_channels().len(), 16);

    assert_eq!(
        layout.lower.to_mcm(),
        MpeConfigurationMessage {
            target_zone: MpeZoneId::Lower,
            member_count: 0,
        }
    );
    Ok(())
}

#[test]
fn test_lru_round_robin_same_note_reuse_and_stealing() -> Result<(), MpeSpecError> {
    let layout = MpeZoneLayout::default_split(3, 0)?;
    let mut cfg = MpeAllocationConfig::default_config();
    cfg.reuse_same_note = true;
    cfg.prefer_lru_free = true;
    cfg.steal_policy = MpeStealPolicy::OldestActive;
    let mut router = MpeRouter::new(layout, cfg)?;

    let d1 = router.note_on(MpeZoneId::Lower, 60, 100, 10)?;
    let d2 = router.note_on(MpeZoneId::Lower, 64, 90, 20)?;
    let d3 = router.note_on(MpeZoneId::Lower, 67, 80, 30)?;
    assert_eq!(d1.channel, 1);
    assert_eq!(d2.channel, 2);
    assert_eq!(d3.channel, 3);

    let reuse = router.note_on(MpeZoneId::Lower, 64, 110, 40)?;
    assert_eq!(reuse.channel, 2);
    assert!(reuse.reused_same_note);
    assert_eq!(reuse.stolen_note, None);

    let stolen = router.note_on(MpeZoneId::Lower, 72, 105, 50)?;
    assert_eq!(stolen.channel, 1);
    assert!(!stolen.reused_same_note);
    assert_eq!(stolen.stolen_note, Some(60));
    assert_eq!(stolen.reclaimed_from_state, MpeChannelState::Active);

    router.note_off(MpeZoneId::Lower, 3, 60)?;
    router.reclaim_channel(3)?;
    router.note_off(MpeZoneId::Lower, 2, 70)?;
    router.reclaim_channel(2)?;

    let lru_pick = router.note_on(MpeZoneId::Lower, 76, 100, 80)?;
    assert_eq!(lru_pick.channel, 3);

    let mut cfg_low = MpeAllocationConfig::default_config();
    cfg_low.reuse_same_note = false;
    cfg_low.steal_policy = MpeStealPolicy::LowestVelocity;
    let mut router_low = MpeRouter::new(layout, cfg_low)?;
    router_low.note_on(MpeZoneId::Lower, 60, 100, 10)?;
    router_low.note_on(MpeZoneId::Lower, 64, 30, 20)?;
    router_low.note_on(MpeZoneId::Lower, 67, 90, 30)?;
    let low_stolen = router_low.note_on(MpeZoneId::Lower, 71, 80, 40)?;
    assert_eq!(low_stolen.channel, 2);
    assert_eq!(low_stolen.stolen_note, Some(64));

    let mut cfg_reject = MpeAllocationConfig::default_config();
    cfg_reject.reuse_same_note = false;
    cfg_reject.prefer_lru_free = false;
    cfg_reject.steal_policy = MpeStealPolicy::RejectWhenFull;
    let mut router_reject = MpeRouter::new(layout, cfg_reject)?;
    assert_eq!(
        router_reject.note_on(MpeZoneId::Lower, 60, 100, 1)?.channel,
        1
    );
    assert_eq!(
        router_reject.note_on(MpeZoneId::Lower, 62, 100, 2)?.channel,
        2
    );
    assert_eq!(
        router_reject.note_on(MpeZoneId::Lower, 64, 100, 3)?.channel,
        3
    );
    let full_err = router_reject.note_on(MpeZoneId::Lower, 65, 100, 4);
    assert_eq!(
        full_err,
        Err(MpeSpecError::NoAvailableChannel {
            zone: MpeZoneId::Lower,
        })
    );
    Ok(())
}

#[test]
fn test_pitch_bend_14bit_cc74_and_pressure_curve_tracking() -> Result<(), MpeSpecError> {
    let center = MpePitchBend::center();
    assert_eq!(center.raw(), 8192);
    assert!((center.semitones(48) - 0.0).abs() < 1e-9);

    let up_full = MpePitchBend::new(16383)?;
    assert!((up_full.semitones(48) - 48.0).abs() < 1e-6);

    let down_full = MpePitchBend::new(0)?;
    assert!((down_full.semitones(48) + 48.0).abs() < 1e-6);

    let plus_12 = MpePitchBend::from_semitones(12.0, 48)?;
    assert!((plus_12.semitones(48) - 12.0).abs() < 0.01);

    let minus_24 = MpePitchBend::from_semitones(-24.0, 48)?;
    assert!((minus_24.semitones(48) + 24.0).abs() < 0.01);

    assert_eq!(
        MpePitchBend::new(16384),
        Err(MpeSpecError::InvalidPitchBendValue(16384))
    );

    let layout = MpeZoneLayout::default_split(4, 0)?;
    let mut router = MpeRouter::new(layout, MpeAllocationConfig::default_config())?;
    let note_dec = router.note_on(MpeZoneId::Lower, 60, 100, 100)?;
    let ch = note_dec.channel;

    let master_shift = router.set_master_pitch_bend(MpeZoneId::Lower, 16383)?;
    assert!((master_shift - 2.0).abs() < 1e-6);

    let eff_at_200 = router.set_member_pitch_bend(ch, plus_12.raw(), 200)?;
    assert!((eff_at_200 - 74.0).abs() < 0.02);

    let timbre_norm = router.set_member_timbre_cc74(ch, 127, 200)?;
    assert!((timbre_norm - 1.0).abs() < 1e-9);

    let pressure_norm = router.set_member_channel_pressure(ch, 100, 300)?;
    assert!((pressure_norm - (100.0 / 127.0)).abs() < 1e-9);

    let eff_query = router.effective_pitch_semitones(ch)?;
    assert!((eff_query - eff_at_200).abs() < 1e-9);

    let slot = router.slot(ch)?;
    let curve = match slot.curve.as_ref() {
        Some(c) => c,
        None => return Err(MpeSpecError::NoActiveNoteOnChannel { channel: ch }),
    };
    assert_eq!(curve.samples().len(), 3);
    assert_eq!(curve.peak_pressure(), 100);

    let mid = match curve.sample_at(150, 48) {
        Some(m) => m,
        None => return Err(MpeSpecError::NoActiveNoteOnChannel { channel: ch }),
    };
    assert!((mid.pitch_offset_semitones - 6.0).abs() < 0.02);
    assert!((mid.timbre_normalized - ((64.0 / 127.0 + 1.0) * 0.5)).abs() < 1e-6);
    assert!((mid.pressure_normalized - 0.0).abs() < 1e-9);

    let (min_p, max_p) = match curve.pitch_extrema_semitones(48) {
        Some(pair) => pair,
        None => return Err(MpeSpecError::NoActiveNoteOnChannel { channel: ch }),
    };
    assert!(min_p.abs() < 1e-9);
    assert!((max_p - 12.0).abs() < 0.02);

    let back_in_time = router.set_member_timbre_cc74(ch, 80, 250);
    assert_eq!(
        back_in_time,
        Err(MpeSpecError::InvalidTimestampOrder {
            previous: 300,
            current: 250,
        })
    );

    let sample_low = MpeExpressionSample {
        tick: 0,
        pitch_bend: MpePitchBend::center(),
        timbre_cc74: 0,
        channel_pressure: 0,
    };
    assert!((sample_low.timbre_bipolar() + 1.0).abs() < 1e-9);
    let sample_hi = MpeExpressionSample {
        tick: 1,
        pitch_bend: MpePitchBend::center(),
        timbre_cc74: 127,
        channel_pressure: 127,
    };
    assert!((sample_hi.timbre_bipolar() - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_sustain_sostenuto_and_channel_reclamation_state_machine() -> Result<(), MpeSpecError> {
    let layout = MpeZoneLayout::default_split(3, 0)?;
    let mut cfg = MpeAllocationConfig::default_config();
    cfg.steal_policy = MpeStealPolicy::OldestSustainedFirst;
    let mut router = MpeRouter::new(layout, cfg)?;

    let n1 = router.note_on(MpeZoneId::Lower, 60, 100, 10)?;
    let n2 = router.note_on(MpeZoneId::Lower, 64, 100, 20)?;

    router.set_sostenuto_pedal(MpeZoneId::Lower, 127, 25)?;
    let n3 = router.note_on(MpeZoneId::Lower, 67, 100, 30)?;

    router.set_sustain_pedal(MpeZoneId::Lower, 127, 35)?;

    let off1 = router.note_off(MpeZoneId::Lower, n1.channel, 40)?;
    assert_eq!(off1.new_state, MpeChannelState::SustainedByBoth);

    let off3 = router.note_off(MpeZoneId::Lower, n3.channel, 45)?;
    assert_eq!(off3.new_state, MpeChannelState::SustainedByDamper);

    let sustain_up = router.set_sustain_pedal(MpeZoneId::Lower, 0, 50)?;
    assert_eq!(sustain_up.released_channels, vec![n3.channel]);
    assert_eq!(
        sustain_up.transitioned_channels,
        vec![(n1.channel, MpeChannelState::SustainedBySostenuto)]
    );

    let off2 = router.note_off(MpeZoneId::Lower, n2.channel, 55)?;
    assert_eq!(off2.new_state, MpeChannelState::SustainedBySostenuto);

    let snap = router.zone_snapshot(MpeZoneId::Lower)?;
    assert!(snap.active_channels.is_empty());
    assert_eq!(
        snap.sustained_channels,
        [n1.channel, n2.channel]
            .into_iter()
            .collect::<BTreeSet<u8>>()
    );
    assert_eq!(
        snap.releasing_channels,
        [n3.channel].into_iter().collect::<BTreeSet<u8>>()
    );

    let reclaimed = router.reclaim_all_releasing(MpeZoneId::Lower)?;
    assert_eq!(reclaimed, vec![n3.channel]);
    assert_eq!(router.slot(n3.channel)?.state, MpeChannelState::Free);

    let sost_up = router.set_sostenuto_pedal(MpeZoneId::Lower, 0, 60)?;
    assert_eq!(sost_up.released_channels, vec![n1.channel, n2.channel]);

    let all_reclaimed = router.reclaim_all_releasing(MpeZoneId::Lower)?;
    assert_eq!(all_reclaimed, vec![n1.channel, n2.channel]);

    router.note_on(MpeZoneId::Lower, 60, 100, 70)?;
    router.set_sustain_pedal(MpeZoneId::Lower, 127, 75)?;
    router.note_off(MpeZoneId::Lower, 1, 80)?;
    router.note_on(MpeZoneId::Lower, 64, 100, 85)?;
    router.note_on(MpeZoneId::Lower, 67, 100, 90)?;

    let steal_sustained = router.note_on(MpeZoneId::Lower, 72, 100, 95)?;
    assert_eq!(steal_sustained.channel, 1);
    assert_eq!(steal_sustained.stolen_note, Some(60));
    assert_eq!(
        steal_sustained.reclaimed_from_state,
        MpeChannelState::SustainedByDamper
    );
    Ok(())
}

#[test]
fn test_master_cc_dispatch_mcm_router_sync_and_chinese_errors() -> Result<(), MpeSpecError> {
    let layout = MpeZoneLayout::default_split(4, 4)?;
    let mut router = MpeRouter::new(layout, MpeAllocationConfig::default_config())?;

    let d_lo = router.note_on(MpeZoneId::Lower, 60, 100, 10)?;
    let d_hi = router.note_on(MpeZoneId::Upper, 72, 100, 10)?;
    assert_eq!(d_lo.channel, 1);
    assert_eq!(d_hi.channel, 11);

    router.dispatch_master_cc(
        MidiCcMessage {
            channel: 0,
            controller: 74,
            value: 96,
        },
        15,
    )?;
    router.set_master_channel_pressure(MpeZoneId::Lower, 88)?;
    let master_lo = router.master_expression(MpeZoneId::Lower)?;
    assert_eq!(master_lo.timbre_cc74, 96);
    assert_eq!(master_lo.channel_pressure, 88);

    let notes_off = router.dispatch_master_cc(
        MidiCcMessage {
            channel: 0,
            controller: 123,
            value: 0,
        },
        20,
    )?;
    assert_eq!(
        notes_off,
        Some(MpePedalEventOutcome {
            released_channels: vec![1],
            transitioned_channels: Vec::new(),
        })
    );

    let sound_off = router.dispatch_master_cc(
        MidiCcMessage {
            channel: 15,
            controller: 120,
            value: 0,
        },
        25,
    )?;
    assert_eq!(
        sound_off,
        Some(MpePedalEventOutcome {
            released_channels: vec![11],
            transitioned_channels: Vec::new(),
        })
    );
    assert_eq!(router.slot(11)?.state, MpeChannelState::Free);

    let mcm = MpeConfigurationMessage::from_master_channel(0, 12)?;
    let outcome = router.apply_mcm(mcm);
    assert_eq!(
        outcome.opposite_zone_adjusted,
        Some((MpeZoneId::Upper, 4, 2))
    );
    assert_eq!(router.layout().upper.member_range(), Some((13, 14)));
    assert_eq!(router.slot(11)?.zone, MpeZoneId::Lower);

    let err_cases: Vec<MpeSpecError> = vec![
        MpeSpecError::InvalidChannel(16),
        MpeSpecError::ZoneDisabled(MpeZoneId::Upper),
        MpeSpecError::InvalidMidiDataValue {
            field_name: "音符编号",
            value: 128,
        },
        MpeSpecError::InvalidZeroVelocity,
        MpeSpecError::ChannelNotInZone {
            zone: MpeZoneId::Lower,
            channel: 14,
        },
        MpeSpecError::UnassignedMemberChannel(0),
        MpeSpecError::NoActiveNoteOnChannel { channel: 1 },
        MpeSpecError::InvalidCurveCapacity,
    ];
    for err in err_cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
