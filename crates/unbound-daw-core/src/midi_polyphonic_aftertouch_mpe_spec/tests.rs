use super::{
    AftertouchMappingSpec, ChannelPressureAggregation, MpeZoneConfig, MpeZoneKind, MpeZoneLayout,
    PitchBend14, PolyAftertouchMpeError, PolyAftertouchMpeRouter, ResponseCurve,
    RpnPitchBendSensitivity, VoiceStealPolicy, pitch_bend_to_semitones, semitones_to_pitch_bend,
};

#[test]
fn mpe_zone_layout_validation_and_lookup() -> Result<(), PolyAftertouchMpeError> {
    let layout = MpeZoneLayout::dual_split(7, 7)?;
    assert_eq!(layout.lower.master_channel(), 0);
    assert_eq!(layout.lower.member_channels(), vec![1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(layout.upper.master_channel(), 15);
    assert_eq!(
        layout.upper.member_channels(),
        vec![8, 9, 10, 11, 12, 13, 14]
    );
    assert_eq!(layout.used_channels().len(), 16);
    assert_eq!(
        layout.zone_for_channel(0)?,
        Some((MpeZoneKind::Lower, true))
    );
    assert_eq!(
        layout.zone_for_channel(3)?,
        Some((MpeZoneKind::Lower, false))
    );
    assert_eq!(
        layout.zone_for_channel(15)?,
        Some((MpeZoneKind::Upper, true))
    );
    assert_eq!(
        layout.zone_for_channel(10)?,
        Some((MpeZoneKind::Upper, false))
    );

    let overlap = MpeZoneLayout::dual_split(8, 7);
    assert!(matches!(
        overlap,
        Err(PolyAftertouchMpeError::OverlappingZones {
            lower_members: 8,
            upper_members: 7
        })
    ));

    let bad_ch = layout.zone_for_channel(16);
    assert!(matches!(
        bad_ch,
        Err(PolyAftertouchMpeError::InvalidChannel { channel: 16 })
    ));

    let bad_cfg = MpeZoneConfig::default_lower(16);
    assert!(matches!(
        bad_cfg,
        Err(PolyAftertouchMpeError::InvalidMemberCount { count: 16 })
    ));
    Ok(())
}

#[test]
fn pitch_bend_14_and_semitone_roundtrip() -> Result<(), PolyAftertouchMpeError> {
    let center = PitchBend14::center();
    assert_eq!(center.raw(), 8192);
    assert_eq!(center.to_lsb_msb(), (0, 64));
    assert!((center.to_normalized()).abs() < 1.0e-9);

    let bend = semitones_to_pitch_bend(12.0, 48.0)?;
    let (lsb, msb) = bend.to_lsb_msb();
    let decoded = PitchBend14::from_lsb_msb(lsb, msb)?;
    assert_eq!(decoded, bend);
    let recovered = pitch_bend_to_semitones(decoded, 48.0)?;
    assert!((recovered - 12.0).abs() < 0.01);

    let neg = semitones_to_pitch_bend(-24.0, 48.0)?;
    let neg_semi = pitch_bend_to_semitones(neg, 48.0)?;
    assert!((neg_semi + 24.0).abs() < 0.01);

    let rpn = RpnPitchBendSensitivity::from_semitones(48.5)?;
    assert_eq!(rpn.semitones_coarse, 48);
    assert_eq!(rpn.cents_fine, 50);
    assert!((rpn.to_semitones() - 48.5).abs() < 1.0e-6);

    assert!(PitchBend14::from_raw(16384).is_err());
    assert!(PitchBend14::from_lsb_msb(128, 0).is_err());
    Ok(())
}

#[test]
fn aftertouch_curve_mapping_and_lut() -> Result<(), PolyAftertouchMpeError> {
    let spec = AftertouchMappingSpec::new(ResponseCurve::SCurve, 0.1, 0.9, 0.05, 0.95)?;
    assert!((spec.evaluate_normalized(0.05)? - 0.05).abs() < 1.0e-9);
    assert!((spec.evaluate_normalized(0.5)? - 0.5).abs() < 1.0e-9);
    assert!((spec.evaluate_normalized(0.95)? - 0.95).abs() < 1.0e-9);

    let lut = spec.build_u7_lut()?;
    assert_eq!(lut[0], 6);
    assert_eq!(lut[127], 121);
    for pair in lut.windows(2) {
        assert!(pair[0] <= pair[1]);
    }

    let convex = AftertouchMappingSpec::new(ResponseCurve::Convex, 0.0, 1.0, 0.0, 1.0)?;
    let concave = AftertouchMappingSpec::new(ResponseCurve::Concave, 0.0, 1.0, 0.0, 1.0)?;
    assert!(convex.evaluate_normalized(0.5)? < concave.evaluate_normalized(0.5)?);

    assert!(AftertouchMappingSpec::new(ResponseCurve::Linear, 0.6, 1.0, 0.0, 1.0).is_err());
    assert!(AftertouchMappingSpec::new(ResponseCurve::Linear, 0.0, 1.0, 0.8, 0.4).is_err());
    Ok(())
}

#[test]
fn router_allocation_expression_and_steal() -> Result<(), PolyAftertouchMpeError> {
    let layout = MpeZoneLayout::single_lower(2)?;
    let mut router = PolyAftertouchMpeRouter::new(
        layout,
        AftertouchMappingSpec::identity(),
        AftertouchMappingSpec::identity(),
        VoiceStealPolicy::QuietMostReleased,
    )?;

    let ch1 = router.note_on(MpeZoneKind::Lower, 60, 100, 0)?;
    let ch2 = router.note_on(MpeZoneKind::Lower, 64, 110, 10)?;
    assert_eq!((ch1, ch2), (1, 2));
    assert_eq!(router.active_count(), 2);

    let f1 = router.apply_poly_aftertouch(MpeZoneKind::Lower, 60, 100, 20)?;
    assert!(f1.is_some());
    let f2 = router.apply_poly_aftertouch(MpeZoneKind::Lower, 64, 20, 25)?;
    assert!(f2.is_some());
    let f3 = router.apply_pitch_bend_semitones(MpeZoneKind::Lower, 60, 7.0, 30)?;
    assert!(f3.is_some());
    let f4 = router.apply_slide_cc74(MpeZoneKind::Lower, 60, 96, 35)?;
    assert!(f4.is_some());

    assert_eq!(
        router.fallback_channel_pressure(MpeZoneKind::Lower, ChannelPressureAggregation::Max),
        100
    );
    assert_eq!(
        router.fallback_channel_pressure(MpeZoneKind::Lower, ChannelPressureAggregation::Average),
        60
    );
    assert_eq!(
        router
            .fallback_channel_pressure(MpeZoneKind::Lower, ChannelPressureAggregation::LastUpdated),
        100
    );

    let ch3 = router.note_on(MpeZoneKind::Lower, 67, 90, 40)?;
    assert_eq!(ch3, 2);
    assert!(router.note_state(MpeZoneKind::Lower, 64).is_none());
    assert!(router.note_state(MpeZoneKind::Lower, 60).is_some());
    assert_eq!(router.note_by_channel(1).map(|s| s.note), Some(60));
    assert_eq!(router.note_by_channel(2).map(|s| s.note), Some(67));

    let released = router.note_off(MpeZoneKind::Lower, 60)?;
    assert_eq!(released, Some(1));
    assert_eq!(router.active_count(), 1);
    Ok(())
}

#[test]
fn router_reject_when_full_and_fingerprint_determinism() -> Result<(), PolyAftertouchMpeError> {
    let layout = MpeZoneLayout::single_lower(1)?;
    let mut r1 = PolyAftertouchMpeRouter::new(
        layout.clone(),
        AftertouchMappingSpec::identity(),
        AftertouchMappingSpec::identity(),
        VoiceStealPolicy::RejectWhenFull,
    )?;
    let mut r2 = PolyAftertouchMpeRouter::new(
        layout,
        AftertouchMappingSpec::identity(),
        AftertouchMappingSpec::identity(),
        VoiceStealPolicy::RejectWhenFull,
    )?;

    r1.note_on(MpeZoneKind::Lower, 60, 100, 0)?;
    r2.note_on(MpeZoneKind::Lower, 60, 100, 0)?;
    r1.apply_poly_aftertouch(MpeZoneKind::Lower, 60, 80, 10)?;
    r2.apply_poly_aftertouch(MpeZoneKind::Lower, 60, 80, 10)?;
    assert_eq!(r1.snapshot_fingerprint(), r2.snapshot_fingerprint());

    let err = r1.note_on(MpeZoneKind::Lower, 62, 100, 20);
    assert!(matches!(
        err,
        Err(PolyAftertouchMpeError::VoiceLimitReached {
            zone: MpeZoneKind::Lower
        })
    ));

    let disabled_err = r1.note_on(MpeZoneKind::Upper, 72, 100, 30);
    assert!(matches!(
        disabled_err,
        Err(PolyAftertouchMpeError::ZoneDisabled {
            zone: MpeZoneKind::Upper
        })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let samples = [
        PolyAftertouchMpeError::InvalidChannel { channel: 99 },
        PolyAftertouchMpeError::InvalidNote { note: 200 },
        PolyAftertouchMpeError::InvalidDataByte {
            label: "力度",
            value: 128,
        },
        PolyAftertouchMpeError::InvalidPitchBend { value: 20000 },
        PolyAftertouchMpeError::InvalidMemberCount { count: 20 },
        PolyAftertouchMpeError::OverlappingZones {
            lower_members: 10,
            upper_members: 10,
        },
        PolyAftertouchMpeError::InvalidBendRange { semitones: -1.0 },
        PolyAftertouchMpeError::InvalidNormalizedValue {
            label: "触后压力",
            value: 2.0,
        },
        PolyAftertouchMpeError::InvalidMappingRange {
            deadzone: 0.7,
            input_ceiling: 0.9,
        },
        PolyAftertouchMpeError::InvalidOutputRange {
            floor: 0.9,
            ceiling: 0.2,
        },
        PolyAftertouchMpeError::ZoneDisabled {
            zone: MpeZoneKind::Upper,
        },
        PolyAftertouchMpeError::ChannelNotInZone {
            channel: 5,
            zone: MpeZoneKind::Upper,
        },
        PolyAftertouchMpeError::VoiceLimitReached {
            zone: MpeZoneKind::Lower,
        },
        PolyAftertouchMpeError::NoteOutOfRange {
            note: 20,
            low: 36,
            high: 96,
        },
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
