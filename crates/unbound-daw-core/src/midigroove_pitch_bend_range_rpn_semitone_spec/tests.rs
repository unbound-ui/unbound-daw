use super::{
    CenterDeadzoneSpec, ChannelRpnRegistry, GlideCurve, GlidePlan, PitchBendRaw,
    PitchBendSpecError, Rpn00Range, RpnCcOutcome, RpnDecoderState, interpolate_glide,
};

#[test]
fn raw_roundtrip_and_bounds() {
    let center = PitchBendRaw::center();
    assert_eq!(center.value(), 8192);
    assert_eq!(center.lsb(), 0);
    assert_eq!(center.msb(), 64);
    assert_eq!(center.signed_offset(), 0);
    assert!(center.is_center());

    let rebuilt = PitchBendRaw::from_data_bytes(center.lsb(), center.msb()).ok();
    assert_eq!(rebuilt, Some(center));

    let min = PitchBendRaw::min();
    assert_eq!(min.value(), 0);
    assert_eq!(min.signed_offset(), -8192);

    let max = PitchBendRaw::max();
    assert_eq!(max.value(), 16383);
    assert_eq!(max.lsb(), 127);
    assert_eq!(max.msb(), 127);
    assert_eq!(max.signed_offset(), 8191);

    assert!(matches!(
        PitchBendRaw::from_u16(16384),
        Err(PitchBendSpecError::InvalidRawValue { value: 16384 })
    ));
    assert!(matches!(
        PitchBendRaw::from_data_bytes(128, 64),
        Err(PitchBendSpecError::InvalidDataByte {
            field: "LSB",
            value: 128
        })
    ));
    assert!(matches!(
        PitchBendRaw::from_data_bytes(0, 128),
        Err(PitchBendSpecError::InvalidDataByte {
            field: "MSB",
            value: 128
        })
    ));
    assert!(PitchBendRaw::from_signed_offset(-8193).is_err());
    assert!(PitchBendRaw::from_signed_offset(8192).is_err());
}

#[test]
fn deadzone_normalization_and_hysteresis() {
    let spec = match CenterDeadzoneSpec::new(100, 20) {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };

    assert_eq!(spec.lower_bound(), 8092);
    assert_eq!(spec.upper_bound(), 8292);

    if let Ok(inside) = PitchBendRaw::from_u16(8250) {
        let norm = spec.normalize(inside);
        assert!(norm.in_deadzone);
        assert_eq!(norm.normalized, 0.0);
        assert_eq!(norm.snapped_raw, PitchBendRaw::center());
    }

    if let Ok(just_above) = PitchBendRaw::from_u16(8293) {
        let norm = spec.normalize(just_above);
        assert!(!norm.in_deadzone);
        assert!(norm.normalized > 0.0 && norm.normalized < 0.001);
    }

    if let Ok(hyst_band) = PitchBendRaw::from_u16(8280) {
        let stay_in = spec.normalize_with_hysteresis(hyst_band, true);
        assert!(stay_in.in_deadzone);
        let stay_out = spec.normalize_with_hysteresis(hyst_band, false);
        assert!(!stay_out.in_deadzone);
        assert!(stay_out.normalized > 0.0);
    }

    assert_eq!(spec.denormalize(0.0), PitchBendRaw::center());
    assert_eq!(spec.denormalize(1.0), PitchBendRaw::max());
    assert_eq!(spec.denormalize(-1.0), PitchBendRaw::min());

    let msg = PitchBendSpecError::InvalidDeadzoneRadius {
        radius: 3000,
        max: 2048,
    }
    .to_string();
    assert!(msg.contains("中心死区半径越界"));
}

#[test]
fn rpn_00_decoder_and_null_close() {
    let mut decoder = RpnDecoderState::default();
    assert_eq!(
        decoder.apply_cc(6, 12).ok(),
        Some(RpnCcOutcome::IgnoredInactiveRpn)
    );

    assert_eq!(
        decoder.apply_cc(101, 0).ok(),
        Some(RpnCcOutcome::ParameterSelected { msb: 0, lsb: 127 })
    );
    assert_eq!(
        decoder.apply_cc(100, 0).ok(),
        Some(RpnCcOutcome::ParameterSelected { msb: 0, lsb: 0 })
    );
    assert_eq!(decoder.active_parameter(), Some((0, 0)));

    let r1 = decoder.apply_cc(6, 12).ok();
    assert_eq!(
        r1,
        Some(RpnCcOutcome::RangeUpdated(match Rpn00Range::new(12, 0) {
            Ok(r) => r,
            Err(_) => Rpn00Range::default(),
        }))
    );
    assert!(decoder.apply_cc(38, 50).is_ok());
    assert!((decoder.range().total_semitones() - 12.5).abs() < 1e-9);
    assert!((decoder.range().frequency_ratio(1.0) - 2.0_f64.powf(12.5 / 12.0)).abs() < 1e-9);

    assert!(decoder.apply_cc(96, 0).is_ok());
    assert_eq!(decoder.range().semitones(), 13);
    assert!(decoder.apply_cc(97, 0).is_ok());
    assert_eq!(decoder.range().semitones(), 12);

    assert!(decoder.apply_cc(101, 127).is_ok());
    assert_eq!(
        decoder.apply_cc(100, 127).ok(),
        Some(RpnCcOutcome::ParameterClosed)
    );
    assert_eq!(decoder.active_parameter(), None);
    assert_eq!(
        decoder.apply_cc(6, 24).ok(),
        Some(RpnCcOutcome::IgnoredInactiveRpn)
    );
    assert_eq!(decoder.range().semitones(), 12);
    assert!(decoder.apply_cc(38, 100).is_err() || decoder.active_parameter().is_none());
}

#[test]
fn channel_rpn_registry_isolation() {
    let mut registry = ChannelRpnRegistry::new();
    assert!(registry.apply_cc(0, 101, 0).is_ok());
    assert!(registry.apply_cc(0, 100, 0).is_ok());
    assert!(registry.apply_cc(0, 6, 48).is_ok());
    assert!(registry.apply_cc(0, 38, 25).is_ok());

    let ch0 = registry.range_for(0).ok();
    let ch1 = registry.range_for(1).ok();
    assert_eq!(ch0.map(Rpn00Range::semitones), Some(48));
    assert_eq!(ch0.map(Rpn00Range::cents), Some(25));
    assert_eq!(ch1.map(Rpn00Range::semitones), Some(2));
    assert!(registry.customized_channels().contains(&0));
    assert!(!registry.customized_channels().contains(&1));

    let summary = registry.summary_map();
    assert_eq!(
        summary.get("customized_count").map(String::as_str),
        Some("1")
    );
    assert_eq!(summary.get("ch_00").map(String::as_str), Some("48.25st"));
    assert!(matches!(
        registry.range_for(16),
        Err(PitchBendSpecError::InvalidChannel { channel: 16 })
    ));
}

#[test]
fn glide_interpolation_curves_and_rate_limit() {
    let deadzone = CenterDeadzoneSpec::default();
    let range = match Rpn00Range::new(12, 0) {
        Ok(r) => r,
        Err(_) => Rpn00Range::default(),
    };
    let plan = GlidePlan {
        start_raw: PitchBendRaw::center(),
        end_raw: PitchBendRaw::max(),
        start_tick: 480,
        end_tick: 960,
        steps: 8,
        curve: GlideCurve::SCurve,
        max_step_delta: None,
        deduplicate_raw: false,
    };

    let steps = match interpolate_glide(&plan, deadzone, range) {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(steps.len(), 9);
    assert_eq!(steps.first().map(|s| s.raw), Some(PitchBendRaw::center()));
    assert_eq!(steps.last().map(|s| s.raw), Some(PitchBendRaw::max()));
    assert_eq!(steps.last().map(|s| s.tick), Some(960));
    for pair in steps.windows(2) {
        assert!(pair[1].raw.value() >= pair[0].raw.value());
        assert!(pair[1].tick >= pair[0].tick);
    }

    let limited = GlidePlan {
        max_step_delta: Some(500),
        curve: GlideCurve::Linear,
        deduplicate_raw: true,
        ..plan
    };
    if let Ok(limited_steps) = interpolate_glide(&limited, deadzone, range) {
        for pair in limited_steps.windows(2) {
            let diff = pair[1].raw.value().abs_diff(pair[0].raw.value());
            assert!(diff <= 500);
        }
    }

    assert!(interpolate_glide(&GlidePlan { steps: 0, ..plan }, deadzone, range).is_err());
    assert!(
        interpolate_glide(
            &GlidePlan {
                start_tick: 1000,
                end_tick: 900,
                ..plan
            },
            deadzone,
            range
        )
        .is_err()
    );
}
