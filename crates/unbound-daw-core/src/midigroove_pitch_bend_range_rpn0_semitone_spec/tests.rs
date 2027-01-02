use super::{
    ActiveParameter, CcApplyOutcome, ChannelRpn0State, DataEntryMsbPolicy, MappedPitchBend,
    MidiCcMessage, PitchBendRange, PitchBendRpn0Error, Rpn0ChannelMap, map_raw_pitch_bend,
    normalize_pitch_bend_raw,
};

#[test]
fn default_range_and_roundtrip_cc_encoding() {
    let default_range = PitchBendRange::default();
    assert_eq!(default_range.semitones(), 2);
    assert_eq!(default_range.cents(), 0);
    assert_eq!(default_range.total_cents(), 200);

    let custom = PitchBendRange::new(12, 50).unwrap_or_default();
    assert_eq!(custom.total_cents(), 1250);
    assert!((custom.as_semitones_f64() - 12.5).abs() < 1e-12);

    let encoded = custom.to_cc_sequence(3, true).unwrap_or_default();
    assert_eq!(encoded.len(), 6);

    let mut map = Rpn0ChannelMap::default();
    let outcomes = map.apply_messages(&encoded).unwrap_or_default();
    assert_eq!(outcomes.len(), 6);
    assert_eq!(
        outcomes[1],
        CcApplyOutcome::ParameterSelected(ActiveParameter::Rpn { msb: 0, lsb: 0 })
    );
    assert_eq!(
        outcomes[3],
        CcApplyOutcome::RangeUpdated {
            channel: 3,
            range: custom,
            revision: 2,
        }
    );
    assert_eq!(outcomes[5], CcApplyOutcome::ParameterDeselected);
    assert_eq!(map.range_for_channel(3), Ok(custom));
    assert_eq!(map.range_for_channel(0), Ok(default_range));
}

#[test]
fn multi_channel_independent_mapping_and_reset() {
    let mut map = Rpn0ChannelMap::default();
    let ch1_range = PitchBendRange::new(24, 0).unwrap_or_default();
    let ch2_range = PitchBendRange::new(7, 25).unwrap_or_default();

    let ch1_seq = ch1_range.to_cc_sequence(1, true).unwrap_or_default();
    let ch2_seq = ch2_range.to_cc_sequence(2, false).unwrap_or_default();
    assert!(map.apply_messages(&ch1_seq).is_ok());
    assert!(map.apply_messages(&ch2_seq).is_ok());

    let active = map.active_channels();
    assert!(active.contains(&1));
    assert!(active.contains(&2));
    assert!(!active.contains(&4));

    let bend_ch1 = map.map_pitch_bend(1, 16383).unwrap_or(MappedPitchBend {
        channel: 0,
        raw: 8192,
        normalized: 0.0,
        offset_semitones: 0.0,
        offset_cents: 0.0,
        frequency_ratio: 1.0,
    });
    assert!((bend_ch1.offset_semitones - 24.0).abs() < 1e-12);
    assert!((bend_ch1.frequency_ratio - 4.0).abs() < 1e-12);

    let bend_ch2 = map.map_pitch_bend(2, 0).unwrap_or(bend_ch1);
    assert!((bend_ch2.offset_semitones + 7.25).abs() < 1e-12);
    assert!((bend_ch2.offset_cents + 725.0).abs() < 1e-12);

    let snapshot = map.snapshot_ranges();
    assert_eq!(snapshot.get(&1), Some(&ch1_range));
    assert_eq!(snapshot.get(&2), Some(&ch2_range));

    assert!(map.reset_channel(1).is_ok());
    assert_eq!(map.range_for_channel(1), Ok(PitchBendRange::default()));
    assert_eq!(map.range_for_channel(2), Ok(ch2_range));

    map.reset_all();
    assert!(map.active_channels().is_empty());
}

#[test]
fn nrpn_and_other_rpn_do_not_overwrite_rpn0() {
    let mut state = match ChannelRpn0State::new(0) {
        Ok(s) => s,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        state.apply_cc(101, 0, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::Ignored)
    );
    assert_eq!(
        state.apply_cc(100, 0, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::ParameterSelected(ActiveParameter::Rpn {
            msb: 0,
            lsb: 0
        }))
    );
    assert!(
        state
            .apply_cc(6, 5, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );
    assert!(
        state
            .apply_cc(38, 40, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );

    assert_eq!(
        state.apply_cc(99, 0, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::Ignored)
    );
    assert_eq!(
        state.apply_cc(98, 0, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::ParameterSelected(ActiveParameter::Nrpn {
            msb: 0,
            lsb: 0
        }))
    );
    assert_eq!(
        state.apply_cc(6, 48, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::IgnoredNonRpn0)
    );
    assert_eq!(
        state.apply_cc(38, 99, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::IgnoredNonRpn0)
    );
    assert_eq!(
        state.range(),
        PitchBendRange::new(5, 40).unwrap_or_default()
    );

    assert_eq!(
        state.apply_cc(101, 0, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::Ignored)
    );
    assert_eq!(
        state.apply_cc(100, 2, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::ParameterSelected(ActiveParameter::Rpn {
            msb: 0,
            lsb: 2
        }))
    );
    assert_eq!(
        state.apply_cc(6, 12, DataEntryMsbPolicy::PreserveCents),
        Ok(CcApplyOutcome::IgnoredNonRpn0)
    );
    assert_eq!(
        state.range(),
        PitchBendRange::new(5, 40).unwrap_or_default()
    );
}

#[test]
fn data_entry_policy_and_increment_decrement() {
    let mut state = match ChannelRpn0State::new(5) {
        Ok(s) => s,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(
        state
            .apply_cc(101, 0, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );
    assert!(
        state
            .apply_cc(100, 0, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );
    assert!(
        state
            .apply_cc(6, 4, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );
    assert!(
        state
            .apply_cc(38, 35, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );

    assert!(
        state
            .apply_cc(6, 6, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );
    assert_eq!(
        state.range(),
        PitchBendRange::new(6, 35).unwrap_or_default()
    );

    assert!(
        state
            .apply_cc(6, 8, DataEntryMsbPolicy::ResetCentsToZero)
            .is_ok()
    );
    assert_eq!(state.range(), PitchBendRange::new(8, 0).unwrap_or_default());

    assert!(
        state
            .apply_cc(96, 0, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );
    assert_eq!(state.range().total_cents(), 801);
    assert!(
        state
            .apply_cc(97, 0, DataEntryMsbPolicy::PreserveCents)
            .is_ok()
    );
    assert_eq!(state.range().total_cents(), 800);
}

#[test]
fn boundary_normalization_frequency_and_chinese_errors() {
    assert_eq!(normalize_pitch_bend_raw(0), Ok(-1.0));
    assert_eq!(normalize_pitch_bend_raw(8192), Ok(0.0));
    assert_eq!(normalize_pitch_bend_raw(16383), Ok(1.0));
    assert_eq!(
        normalize_pitch_bend_raw(16384),
        Err(PitchBendRpn0Error::PitchBendRawOutOfRange { raw: 16384 })
    );

    let octave = PitchBendRange::new(12, 0).unwrap_or_default();
    let up = map_raw_pitch_bend(0, 16383, octave);
    assert!(up.is_ok());
    if let Ok(mapped) = up {
        let hz = mapped.apply_to_hz(440.0);
        assert!(hz.is_ok());
        if let Ok(val) = hz {
            assert!((val - 880.0).abs() < 1e-9);
        }
        assert!(matches!(
            mapped.apply_to_hz(0.0),
            Err(PitchBendRpn0Error::InvalidBaseFrequency { .. })
        ));
    }

    let err_ch = MidiCcMessage::new(16, 6, 12);
    assert_eq!(
        err_ch,
        Err(PitchBendRpn0Error::ChannelOutOfRange { channel: 16 })
    );
    if let Err(err) = err_ch {
        assert!(err.to_string().contains("通道"));
    }

    let err_cents = PitchBendRange::new(2, 100);
    assert_eq!(
        err_cents,
        Err(PitchBendRpn0Error::CentsOutOfRange { cents: 100 })
    );
    if let Err(err) = err_cents {
        assert!(err.to_string().contains("音分"));
    }

    let from_total = PitchBendRange::from_total_cents(12799);
    assert_eq!(from_total, PitchBendRange::new(127, 99));
    assert_eq!(
        PitchBendRange::from_total_cents(12800),
        Err(PitchBendRpn0Error::SemitonesOutOfRange { semitones: 128 })
    );
}
