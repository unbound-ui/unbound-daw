use super::*;

#[test]
fn delta_decode_clockwise_and_counter_clockwise() {
    let cw = decode_vpot_delta(0x10, 0x05);
    assert_eq!(
        cw,
        Ok(VPotDelta {
            strip_index: 0,
            direction: VPotDirection::Clockwise,
            speed: 5,
        })
    );
    let ccw = decode_vpot_delta(0x17, 0x40 | 12);
    assert_eq!(
        ccw,
        Ok(VPotDelta {
            strip_index: 7,
            direction: VPotDirection::CounterClockwise,
            speed: 12,
        })
    );
    assert_eq!(cw.map(|d| d.signed_raw()), Ok(5));
    assert_eq!(ccw.map(|d| d.signed_raw()), Ok(-12));
}

#[test]
fn delta_decode_rejects_invalid_cc_data_and_zero_speed() {
    assert_eq!(
        decode_vpot_delta(0x0F, 0x01),
        Err(VPotSpecError::InvalidDeltaCcNumber { cc_number: 0x0F })
    );
    assert_eq!(
        decode_vpot_delta(0x18, 0x01),
        Err(VPotSpecError::InvalidDeltaCcNumber { cc_number: 0x18 })
    );
    assert_eq!(
        decode_vpot_delta(0x12, 0x80),
        Err(VPotSpecError::MidiDataOutOfRange { value: 0x80 })
    );
    assert_eq!(
        decode_vpot_delta(0x13, 0x40),
        Err(VPotSpecError::ZeroStepSpeed { strip_index: 3 })
    );
    assert_eq!(
        decode_vpot_delta(0x13, 0x00),
        Err(VPotSpecError::ZeroStepSpeed { strip_index: 3 })
    );
}

#[test]
fn delta_encode_roundtrip() {
    let delta = VPotDelta {
        strip_index: 4,
        direction: VPotDirection::CounterClockwise,
        speed: 63,
    };
    let encoded = encode_vpot_delta(&delta);
    assert_eq!(
        encoded,
        Ok(MidiCcMessage {
            status: 0xB0,
            cc_number: 0x14,
            data: 0x7F,
        })
    );
    if let Ok(msg) = encoded {
        assert_eq!(decode_vpot_delta(msg.cc_number, msg.data), Ok(delta));
    }
}

#[test]
fn acceleration_curve_monotonic_and_touch_scaling() {
    let config = VPotAccelerationConfig::standard();
    let slow = VPotDelta {
        strip_index: 0,
        direction: VPotDirection::Clockwise,
        speed: 1,
    };
    let fast = VPotDelta {
        strip_index: 0,
        direction: VPotDirection::Clockwise,
        speed: 10,
    };
    let slow_step = apply_acceleration_curve(&slow, &config, false, Some(100));
    let fast_step = apply_acceleration_curve(&fast, &config, false, Some(100));
    let touched_step = apply_acceleration_curve(&fast, &config, true, Some(100));
    let boosted_step = apply_acceleration_curve(&fast, &config, false, Some(10));
    assert!(slow_step > 0.0);
    assert!(fast_step > slow_step * 10.0);
    assert!(touched_step < fast_step);
    assert!(boosted_step > fast_step);

    let fine_cfg = VPotAccelerationConfig {
        curve: VPotAccelerationCurve::FineTouch,
        base_step: 1.0 / 127.0,
        touch_precision_factor: 0.25,
        fast_turn_window_ms: 40,
    };
    let fine_touched = apply_acceleration_curve(&fast, &fine_cfg, true, None);
    let fine_released = apply_acceleration_curve(&fast, &fine_cfg, false, None);
    assert!(fine_touched < fine_released);
}

#[test]
fn led_ring_encode_decode_all_four_modes() {
    let cases = [
        (0, VPotLedMode::SingleDot, 1, false, 0x01),
        (1, VPotLedMode::BoostCut, 6, true, 0x56),
        (2, VPotLedMode::Wrap, 11, false, 0x2B),
        (7, VPotLedMode::Spread, 6, true, 0x76),
    ];
    for (strip, mode, value, center_led, byte_val) in cases {
        let state = VPotLedRingState::new(strip, mode, value, center_led);
        assert!(state.is_ok());
        if let Ok(s) = state {
            let msg = encode_vpot_led_ring(&s);
            assert_eq!(
                msg,
                Ok(MidiCcMessage {
                    status: 0xB0,
                    cc_number: 0x30 + strip,
                    data: byte_val,
                })
            );
            if let Ok(m) = msg {
                assert_eq!(decode_vpot_led_ring(m), Ok(s));
            }
        }
    }
}

#[test]
fn led_ring_segment_masks_match_mcu_spec() {
    if let Ok(s) = VPotLedRingState::new(0, VPotLedMode::SingleDot, 6, false) {
        assert_eq!(s.ring_segment_mask(), 0b000_0010_0000);
    }
    if let Ok(s) = VPotLedRingState::new(0, VPotLedMode::BoostCut, 4, false) {
        assert_eq!(s.ring_segment_mask(), 0b000_0011_1000);
    }
    if let Ok(s) = VPotLedRingState::new(0, VPotLedMode::BoostCut, 8, false) {
        assert_eq!(s.ring_segment_mask(), 0b000_1110_0000);
    }
    if let Ok(s) = VPotLedRingState::new(0, VPotLedMode::Wrap, 4, false) {
        assert_eq!(s.ring_segment_mask(), 0b000_0000_1111);
    }
    if let Ok(s) = VPotLedRingState::new(0, VPotLedMode::Spread, 1, true) {
        assert_eq!(s.ring_segment_mask(), 0b000_0010_0000);
    }
    if let Ok(s) = VPotLedRingState::new(0, VPotLedMode::Spread, 3, true) {
        assert_eq!(s.ring_segment_mask(), 0b000_1111_1000);
    }
    if let Ok(s) = VPotLedRingState::new(0, VPotLedMode::Spread, 6, false) {
        assert_eq!(s.ring_segment_mask(), 0b111_1111_1111);
    }
    if let Ok(s) = VPotLedRingState::new(0, VPotLedMode::SingleDot, 0, false) {
        assert_eq!(s.ring_segment_mask(), 0);
    }
}

#[test]
fn led_ring_validation_and_normalized_mapping() {
    assert_eq!(
        VPotLedRingState::new(8, VPotLedMode::SingleDot, 1, false),
        Err(VPotSpecError::InvalidStripIndex { strip_index: 8 })
    );
    assert_eq!(
        VPotLedRingState::new(0, VPotLedMode::Spread, 7, false),
        Err(VPotSpecError::LedValueOutOfRange {
            mode: VPotLedMode::Spread,
            value: 7,
        })
    );
    assert_eq!(normalized_to_ring_value(VPotLedMode::SingleDot, 0.0), Ok(1));
    assert_eq!(normalized_to_ring_value(VPotLedMode::SingleDot, 0.5), Ok(6));
    assert_eq!(
        normalized_to_ring_value(VPotLedMode::SingleDot, 1.0),
        Ok(11)
    );
    assert_eq!(normalized_to_ring_value(VPotLedMode::Spread, 1.0), Ok(6));
    assert_eq!(
        normalized_to_ring_value(VPotLedMode::Wrap, f64::NAN),
        Err(VPotSpecError::InvalidNormalizedValue)
    );
}

#[test]
fn cache_differential_dirty_refresh_and_throttling() {
    let cache_res = VPotLedRingCache::new(20);
    assert!(cache_res.is_ok());
    let Ok(mut cache) = cache_res else {
        return;
    };
    let mut frame = BTreeMap::new();
    if let Ok(s0) = VPotLedRingState::new(0, VPotLedMode::BoostCut, 6, true) {
        frame.insert(0, s0);
    }
    if let Ok(s1) = VPotLedRingState::new(1, VPotLedMode::Wrap, 3, false) {
        frame.insert(1, s1);
    }

    let first = cache.plan_updates(&frame, 100);
    assert_eq!(first.as_ref().map(Vec::len), Ok(2));
    assert_eq!(cache.dirty_strip_count(), 0);

    let same = cache.plan_updates(&frame, 105);
    assert_eq!(same.as_ref().map(Vec::len), Ok(0));

    if let Ok(s0_new) = VPotLedRingState::new(0, VPotLedMode::BoostCut, 9, true) {
        frame.insert(0, s0_new);
    }
    let throttled = cache.plan_updates(&frame, 110);
    assert_eq!(throttled.as_ref().map(Vec::len), Ok(0));
    assert_eq!(cache.dirty_strip_count(), 1);

    let not_due = cache.flush_dirty_due(119);
    assert_eq!(not_due.as_ref().map(Vec::len), Ok(0));
    assert_eq!(cache.dirty_strip_count(), 1);

    let due = cache.flush_dirty_due(120);
    assert_eq!(
        due,
        Ok(vec![MidiCcMessage {
            status: 0xB0,
            cc_number: 0x30,
            data: 0x59,
        }])
    );
    assert_eq!(cache.dirty_strip_count(), 0);

    assert_eq!(cache.invalidate_strip(0), Ok(()));
    let resend = cache.plan_updates(&frame, 121);
    assert_eq!(resend.as_ref().map(Vec::len), Ok(1));

    cache.invalidate_all();
    let resend_all = cache.plan_updates(&frame, 122);
    assert_eq!(resend_all.as_ref().map(Vec::len), Ok(2));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = VPotSpecError::InvalidDeltaCcNumber { cc_number: 0x05 };
    let text = format!("{err}");
    assert!(text.contains("无效"));
    assert!(text.contains("0x05"));
}
