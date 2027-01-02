use std::collections::BTreeMap;

use super::{
    AccelerationCurve, CenterLedPolicy, EncoderDirection, EncoderStepConfig, VpotAssignPage,
    VpotBankController, VpotChannelSlot, VpotLedFrame, VpotLedRingMode, VpotPushEvent,
    VpotRelativeDelta, VpotSpecError, compute_ring_illumination_mask, normalized_to_ring_position,
};

#[test]
fn ring_mode_code_roundtrip_and_invalid_rejected() {
    let modes = [
        (0u8, VpotLedRingMode::SingleDot, 11u8, false),
        (1u8, VpotLedRingMode::BoostCut, 11u8, true),
        (2u8, VpotLedRingMode::Wrap, 11u8, false),
        (3u8, VpotLedRingMode::Spread, 6u8, false),
    ];
    for (code, mode, max_pos, bipolar) in modes {
        assert_eq!(mode.to_code(), code);
        assert_eq!(VpotLedRingMode::from_code(code), Ok(mode));
        assert_eq!(mode.max_ring_position(), max_pos);
        assert_eq!(mode.is_bipolar(), bipolar);
        assert!(!mode.label_zh().is_empty());
    }
    assert!(VpotLedRingMode::from_code(4).is_err());
}

#[test]
fn led_frame_midi_roundtrip_for_cc_0x30_to_0x37() {
    let modes = [
        VpotLedRingMode::SingleDot,
        VpotLedRingMode::BoostCut,
        VpotLedRingMode::Wrap,
        VpotLedRingMode::Spread,
    ];
    for strip in 0u8..8u8 {
        for mode in modes {
            for pos in 0u8..=mode.max_ring_position() {
                for center_led in [false, true] {
                    let frame = match VpotLedFrame::new(strip, mode, pos, center_led) {
                        Ok(f) => f,
                        Err(err) => {
                            assert!(false, "意外失败：{err}");
                            return;
                        }
                    };
                    assert_eq!(frame.cc_number(), 0x30 + strip);
                    let packet = frame.to_midi_packet();
                    assert_eq!(packet[0], 0xB0);
                    assert_eq!(packet[1], 0x30 + strip);
                    assert!(packet[2] <= 0x7F);
                    let decoded = match VpotLedFrame::from_midi_packet(&packet) {
                        Ok(d) => d,
                        Err(err) => {
                            assert!(false, "解码失败：{err}");
                            return;
                        }
                    };
                    assert_eq!(decoded, frame);
                }
            }
        }
    }
}

#[test]
fn ring_illumination_masks_match_mcu_spec() {
    let single = match VpotLedFrame::new(0, VpotLedRingMode::SingleDot, 6, true) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(single.lit_led_positions(), vec![6]);

    let boost_left = match VpotLedFrame::new(1, VpotLedRingMode::BoostCut, 3, false) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(boost_left.lit_led_positions(), vec![3, 4, 5, 6]);

    let boost_right = match VpotLedFrame::new(2, VpotLedRingMode::BoostCut, 9, false) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(boost_right.lit_led_positions(), vec![6, 7, 8, 9]);

    let wrap = match VpotLedFrame::new(3, VpotLedRingMode::Wrap, 4, false) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(wrap.lit_led_positions(), vec![1, 2, 3, 4]);

    let spread_min = match VpotLedFrame::new(4, VpotLedRingMode::Spread, 1, false) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(spread_min.lit_led_positions(), vec![6]);

    let spread_mid = match VpotLedFrame::new(5, VpotLedRingMode::Spread, 3, false) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(spread_mid.lit_led_positions(), vec![4, 5, 6, 7, 8]);

    let spread_full = match VpotLedFrame::new(6, VpotLedRingMode::Spread, 6, true) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        spread_full.lit_led_positions(),
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
    );

    assert_eq!(
        compute_ring_illumination_mask(VpotLedRingMode::SingleDot, 0),
        0
    );
    assert_eq!(
        compute_ring_illumination_mask(VpotLedRingMode::BoostCut, 12),
        0
    );
    assert_eq!(compute_ring_illumination_mask(VpotLedRingMode::Wrap, 12), 0);
    assert_eq!(
        compute_ring_illumination_mask(VpotLedRingMode::Spread, 7),
        0
    );
}

#[test]
fn center_led_policy_and_normalized_mapping() {
    assert_eq!(
        normalized_to_ring_position(VpotLedRingMode::SingleDot, 0.0),
        1
    );
    assert_eq!(
        normalized_to_ring_position(VpotLedRingMode::SingleDot, 0.5),
        6
    );
    assert_eq!(
        normalized_to_ring_position(VpotLedRingMode::SingleDot, 1.0),
        11
    );
    assert_eq!(normalized_to_ring_position(VpotLedRingMode::Spread, 0.0), 1);
    assert_eq!(normalized_to_ring_position(VpotLedRingMode::Spread, 1.0), 6);

    assert!(CenterLedPolicy::AtCenterOnly.resolve(VpotLedRingMode::BoostCut, 0.51, 0.02));
    assert!(!CenterLedPolicy::AtCenterOnly.resolve(VpotLedRingMode::BoostCut, 0.55, 0.02));
    assert!(CenterLedPolicy::WhenBipolarMode.resolve(VpotLedRingMode::BoostCut, 0.1, 0.0));
    assert!(!CenterLedPolicy::WhenBipolarMode.resolve(VpotLedRingMode::Wrap, 0.5, 0.0));
    assert!(CenterLedPolicy::AlwaysOn.resolve(VpotLedRingMode::SingleDot, 0.0, 0.0));
    assert!(!CenterLedPolicy::AlwaysOff.resolve(VpotLedRingMode::BoostCut, 0.5, 0.5));
    assert!(CenterLedPolicy::Explicit(true).resolve(VpotLedRingMode::Wrap, 0.2, 0.0));
    assert!(!CenterLedPolicy::Explicit(false).resolve(VpotLedRingMode::Wrap, 0.5, 0.5));
}

#[test]
fn relative_encoder_delta_and_push_event_roundtrip() {
    let cw = match VpotRelativeDelta::new(3, EncoderDirection::Clockwise, 5) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(cw.signed_ticks(), 5);
    assert_eq!(cw.cc_number(), 0x13);
    assert_eq!(cw.to_midi_packet(), [0xB0, 0x13, 0x05]);
    assert_eq!(
        VpotRelativeDelta::from_midi_packet(&cw.to_midi_packet()),
        Ok(cw)
    );

    let ccw = match VpotRelativeDelta::new(7, EncoderDirection::CounterClockwise, 12) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(ccw.signed_ticks(), -12);
    assert_eq!(ccw.to_midi_packet(), [0xB0, 0x17, 0x4C]);
    assert_eq!(
        VpotRelativeDelta::from_midi_packet(&ccw.to_midi_packet()),
        Ok(ccw)
    );

    let press = match VpotPushEvent::new(2, true) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(press.to_midi_packet(), [0x90, 0x22, 0x7F]);
    assert_eq!(
        VpotPushEvent::from_midi_packet(&press.to_midi_packet()),
        Ok(press)
    );

    let release = match VpotPushEvent::new(2, false) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(release.to_midi_packet(), [0x90, 0x22, 0x00]);
    assert_eq!(
        VpotPushEvent::from_midi_packet(&release.to_midi_packet()),
        Ok(release)
    );
}

#[test]
fn acceleration_curves_polarity_and_wrap_behavior() {
    let mut table = BTreeMap::new();
    table.insert(1u8, 1.0);
    table.insert(4u8, 2.5);
    let cfg = EncoderStepConfig {
        coarse_step: 0.05,
        fine_step: 0.01,
        invert_polarity: false,
        wrap_around: true,
        acceleration: AccelerationCurve::StepTable { multipliers: table },
    };
    let delta = match VpotRelativeDelta::new(0, EncoderDirection::Clockwise, 4) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let wrapped = match cfg.apply_delta(0.8, delta, false) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!((wrapped - 0.3).abs() < 1e-9);

    let quad = EncoderStepConfig {
        coarse_step: 0.01,
        fine_step: 0.005,
        invert_polarity: true,
        wrap_around: false,
        acceleration: AccelerationCurve::Quadratic { gain: 0.5 },
    };
    let fine = match quad.apply_delta(0.5, delta, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(fine < 0.5);
    assert!(fine >= 0.0);

    let invalid_curve = AccelerationCurve::Quadratic { gain: 0.0 };
    assert!(invalid_curve.validate().is_err());
    let empty_table = AccelerationCurve::StepTable {
        multipliers: BTreeMap::new(),
    };
    assert!(empty_table.validate().is_err());
}

#[test]
fn bank_paging_dirty_sync_and_trailing_blank_clear() {
    let mut controller = match VpotBankController::new(12, VpotAssignPage::Pan, 0.03) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for ch in 0..12 {
        let val = f64::from(ch as u8) / 11.0;
        let slot = match VpotChannelSlot::new(
            ch,
            format!("轨道{ch}"),
            VpotLedRingMode::BoostCut,
            CenterLedPolicy::AtCenterOnly,
            val,
            0.5,
        ) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        let slot = match slot.with_physical_range(-100.0, 100.0) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        if let Err(err) = controller.register_slot(slot) {
            assert!(false, "{err}");
            return;
        }
    }

    let first = match controller.sync_bank(false) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(first.bank_offset, 0);
    assert_eq!(first.active_strips, 8);
    assert_eq!(first.blank_strips, 0);
    assert_eq!(first.packets_emitted.len(), 8);
    assert!(first.state_fingerprint.starts_with("vpot-bank-v1:"));

    let idle = match controller.sync_bank(false) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(idle.packets_emitted.len(), 0);
    assert_eq!(idle.state_fingerprint, first.state_fingerprint);

    let paged = match controller.bank_right() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(paged.bank_offset, 4);
    assert_eq!(paged.active_strips, 8);

    let mut small = match VpotBankController::new(5, VpotAssignPage::Send, 0.02) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for ch in 0..5 {
        let slot = match VpotChannelSlot::new(
            ch,
            format!("发送{ch}"),
            VpotLedRingMode::Wrap,
            CenterLedPolicy::AlwaysOff,
            0.4,
            0.0,
        ) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        if let Err(err) = small.register_slot(slot) {
            assert!(false, "{err}");
            return;
        }
    }
    let sync = match small.sync_bank(true) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(sync.active_strips, 5);
    assert_eq!(sync.blank_strips, 3);
    assert_eq!(sync.packets_emitted[5], [0xB0, 0x35, 0x00]);
    assert_eq!(sync.packets_emitted[7], [0xB0, 0x37, 0x00]);
}

#[test]
fn encoder_and_push_packets_update_slot_and_focus_channel() {
    let mut controller = match VpotBankController::new(16, VpotAssignPage::Track, 0.02) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for ch in 0..16 {
        let slot = match VpotChannelSlot::new(
            ch,
            format!("Ch{ch}"),
            VpotLedRingMode::SingleDot,
            CenterLedPolicy::AtCenterOnly,
            0.5,
            0.5,
        ) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        if let Err(err) = controller.register_slot(slot) {
            assert!(false, "{err}");
            return;
        }
    }
    let focused = match controller.focus_channel(12) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(focused.bank_offset, 5);

    let updated = match controller.handle_encoder_packet(&[0xB0, 0x17, 0x04], false) {
        Ok(Some(f)) => f,
        Ok(None) => {
            assert!(false, "应当命中可见通道");
            return;
        }
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(updated.strip_index, 7);
    let ch12 = match controller.slot(12) {
        Some(s) => s,
        None => {
            assert!(false, "缺失通道 12");
            return;
        }
    };
    assert!(ch12.normalized_value > 0.5);

    let reset_frame = match controller.handle_push_packet(&[0x90, 0x27, 0x7F]) {
        Ok(Some(f)) => f,
        Ok(None) => {
            assert!(false, "按下重置应返回帧");
            return;
        }
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(reset_frame.center_led);
    let ch12_after = match controller.slot(12) {
        Some(s) => s,
        None => {
            assert!(false, "缺失通道 12");
            return;
        }
    };
    assert!((ch12_after.normalized_value - 0.5).abs() < 1e-12);
}

#[test]
fn chinese_error_messages_and_boundary_validation() {
    let cases = [
        VpotLedFrame::new(8, VpotLedRingMode::SingleDot, 1, false).err(),
        VpotLedFrame::new(0, VpotLedRingMode::Spread, 7, false).err(),
        VpotLedFrame::from_midi_packet(&[0xB1, 0x30, 0x01]).err(),
        VpotLedFrame::from_midi_packet(&[0xB0, 0x2F, 0x01]).err(),
        VpotLedFrame::from_midi_packet(&[0xB0, 0x30, 0x80]).err(),
        VpotRelativeDelta::from_midi_packet(&[0xB0, 0x18, 0x01]).err(),
        VpotPushEvent::from_midi_packet(&[0x90, 0x20, 0x80]).err(),
        VpotChannelSlot::new(
            0,
            "   ".to_string(),
            VpotLedRingMode::Wrap,
            CenterLedPolicy::AlwaysOff,
            0.5,
            0.5,
        )
        .err(),
        VpotBankController::new(0, VpotAssignPage::Eq, 0.01).err(),
    ];
    for err_opt in cases {
        let err = match err_opt {
            Some(e) => e,
            None => {
                assert!(false, "边界输入应当报错");
                return;
            }
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    let bad_len = VpotLedFrame::from_midi_packet(&[0xB0, 0x30]);
    assert_eq!(
        bad_len,
        Err(VpotSpecError::InvalidMidiPacketLength { length: 2 })
    );
}
