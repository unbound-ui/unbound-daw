use super::{
    McuBankState, McuFaderCurve, McuFaderError, McuFaderTarget, McuMotorAction, McuPitchBendFrame,
    McuTouchEvent, McuTouchFeedbackController,
};

#[test]
fn pitch_bend_round_trip_strip_and_master() {
    let cases = [
        (McuFaderTarget::Strip(0), 0u16),
        (McuFaderTarget::Strip(3), 8192u16),
        (McuFaderTarget::Strip(7), 12288u16),
        (McuFaderTarget::Master, 16383u16),
    ];
    for (target, raw) in cases {
        let frame = match McuPitchBendFrame::new(target, raw) {
            Ok(v) => v,
            Err(err) => return assert_eq!(format!("{err}"), ""),
        };
        let bytes = frame.encode();
        let decoded = match McuPitchBendFrame::decode(bytes) {
            Ok(v) => v,
            Err(err) => return assert_eq!(format!("{err}"), ""),
        };
        assert_eq!(decoded, frame);
    }
}

#[test]
fn pitch_bend_rejects_invalid_values_and_bytes() {
    assert!(matches!(
        McuPitchBendFrame::new(McuFaderTarget::Strip(0), 16384),
        Err(McuFaderError::InvalidRawValue(16384))
    ));
    assert!(matches!(
        McuPitchBendFrame::decode([0xE9, 0x00, 0x00]),
        Err(McuFaderError::InvalidPitchBendStatus(0xE9))
    ));
    assert!(matches!(
        McuPitchBendFrame::decode([0xE0, 0x80, 0x00]),
        Err(McuFaderError::InvalidDataByte(0x80))
    ));
    assert!(matches!(
        McuPitchBendFrame::decode([0xE0, 0x00, 0xFF]),
        Err(McuFaderError::InvalidDataByte(0xFF))
    ));
    let msg = format!("{}", McuFaderError::InvalidChannel(9));
    assert!(msg.contains("无效的 MCU 推子通道编号"));
}

#[test]
fn fader_curve_maps_unity_and_extremes() {
    let db_min = McuFaderCurve::raw_to_db(0);
    assert_eq!(db_min, Ok(f64::NEG_INFINITY));
    let db_unity = McuFaderCurve::raw_to_db(McuFaderCurve::unity_raw());
    assert_eq!(db_unity, Ok(0.0));
    let db_max = McuFaderCurve::raw_to_db(McuFaderCurve::max_raw());
    assert_eq!(db_max, Ok(10.0));

    assert_eq!(McuFaderCurve::db_to_raw(f64::NEG_INFINITY), Ok(0));
    assert_eq!(McuFaderCurve::db_to_raw(0.0), Ok(12288));
    assert_eq!(McuFaderCurve::db_to_raw(10.0), Ok(16383));
    assert_eq!(McuFaderCurve::normalized_to_raw(0.0), Ok(0));
    assert_eq!(McuFaderCurve::normalized_to_raw(1.0), Ok(16383));
    assert!(matches!(
        McuFaderCurve::normalized_to_raw(f64::NAN),
        Err(McuFaderError::NonFiniteValue)
    ));
    assert!(matches!(
        McuFaderCurve::db_to_raw(f64::INFINITY),
        Err(McuFaderError::NonFiniteValue)
    ));
}

#[test]
fn bank_navigation_and_resolution() {
    let mut bank = McuBankState::new(20);
    assert_eq!(bank.offset(), 0);
    assert_eq!(bank.max_offset(), 12);
    assert_eq!(bank.max_bank_index(), 2);
    assert_eq!(bank.resolve_track(0), Ok(0));
    assert_eq!(bank.resolve_track(7), Ok(7));
    assert_eq!(bank.resolve_strip(5), Some(5));
    assert_eq!(bank.resolve_strip(8), None);

    assert_eq!(bank.bank_right(), 8);
    assert_eq!(bank.bank_right(), 12);
    assert_eq!(bank.resolve_track(7), Ok(19));
    assert_eq!(bank.bank_left(), 4);
    assert_eq!(bank.channel_left(), 3);
    assert_eq!(bank.channel_right(), 4);
    assert_eq!(bank.jump_to_bank(2), Ok(12));
    assert!(matches!(
        bank.jump_to_bank(3),
        Err(McuFaderError::BankIndexOutOfRange {
            bank: 3,
            max_bank: 2
        })
    ));

    let mappings = bank.visible_mappings();
    assert_eq!(mappings.len(), 8);
    assert_eq!(mappings.get(&0), Some(&12));
    assert_eq!(mappings.get(&7), Some(&19));
}

#[test]
fn bank_small_project_clamps_and_reports_out_of_range() {
    let bank = McuBankState::new(5);
    assert_eq!(bank.max_offset(), 0);
    assert_eq!(bank.visible_mappings().len(), 5);
    assert!(matches!(
        bank.resolve_track(5),
        Err(McuFaderError::TrackOutOfRange {
            strip: 5,
            track: 5,
            total_tracks: 5
        })
    ));
    assert!(matches!(
        McuBankState::with_bank_size(16, 4),
        Err(McuFaderError::InvalidBankSize(4))
    ));
}

#[test]
fn touch_event_encode_decode_round_trip() {
    let press = McuTouchEvent {
        target: McuFaderTarget::Strip(2),
        touched: true,
    };
    assert_eq!(press.encode(), [0x90, 106, 127]);
    assert_eq!(McuTouchEvent::decode([0x90, 106, 64]), Ok(press));
    assert_eq!(
        McuTouchEvent::decode([0x90, 106, 0]),
        Ok(McuTouchEvent {
            target: McuFaderTarget::Strip(2),
            touched: false,
        })
    );
    let master_release = McuTouchEvent {
        target: McuFaderTarget::Master,
        touched: false,
    };
    assert_eq!(master_release.encode(), [0x80, 112, 0]);
    assert_eq!(McuTouchEvent::decode([0x80, 112, 0]), Ok(master_release));
    assert!(matches!(
        McuTouchEvent::decode([0xB0, 104, 127]),
        Err(McuFaderError::InvalidTouchStatus(0xB0))
    ));
    assert!(matches!(
        McuTouchEvent::decode([0x90, 103, 127]),
        Err(McuFaderError::InvalidTouchNote(103))
    ));
}

#[test]
fn touch_feedback_suppresses_and_recovers_motor() {
    let mut ctrl = McuTouchFeedbackController::with_default_deadband();
    let target = McuFaderTarget::Strip(1);

    let touch_down = McuTouchEvent {
        target,
        touched: true,
    };
    assert_eq!(
        ctrl.handle_touch_event(touch_down),
        Ok(McuMotorAction::Idle)
    );
    assert!(ctrl.active_touched_channels().contains(&1));

    assert_eq!(
        ctrl.apply_automation_target(target, 12000),
        Ok(McuMotorAction::SuppressedByTouch { pending_raw: 12000 })
    );

    let hw = match McuPitchBendFrame::new(target, 5000) {
        Ok(v) => v,
        Err(err) => return assert_eq!(format!("{err}"), ""),
    };
    assert_eq!(ctrl.handle_hardware_fader(hw), Ok(5000));

    let touch_up = McuTouchEvent {
        target,
        touched: false,
    };
    let expected_frame = match McuPitchBendFrame::new(target, 12000) {
        Ok(v) => v.encode(),
        Err(err) => return assert_eq!(format!("{err}"), ""),
    };
    assert_eq!(
        ctrl.handle_touch_event(touch_up),
        Ok(McuMotorAction::DriveMotor {
            target,
            raw_value: 12000,
            frame: expected_frame,
        })
    );
    assert!(ctrl.active_touched_channels().is_empty());

    assert_eq!(
        ctrl.apply_automation_target(target, 12010),
        Ok(McuMotorAction::Idle)
    );
}
