use super::{
    BlinkDivision, BlinkMode, ColorEncoding, LedFeedbackError, MatrixDimensions, PadCoord,
    PadFeedbackTarget, PadLedController, PadState, RgbColor, ThrottleConfig, TransportClock,
};

#[test]
fn color_scaling_blending_and_encoding() {
    let base = RgbColor::new(200, 100, 50);
    let half = base.scaled_brightness(500);
    assert_eq!(half, RgbColor::new(100, 50, 25));

    let blended = RgbColor::new(0, 100, 200).blend(RgbColor::new(200, 200, 0), 500);
    assert_eq!(blended, RgbColor::new(100, 150, 100));

    assert_eq!(RgbColor::new(255, 255, 255).to_rgb565(), 0xFFFF);
    assert_eq!(RgbColor::new(255, 128, 1).to_midi_7bit(), (127, 64, 0));
    assert_eq!(
        ColorEncoding::MidiSevenBitRgb.normalize_color(RgbColor::new(255, 129, 3)),
        RgbColor::new(254, 128, 2)
    );
    assert!(RgbColor::new(255, 255, 255).to_indexed_7bit() <= 127);
    assert_eq!(
        RgbColor::new(10, 20, 30).manhattan_distance(RgbColor::new(14, 15, 40)),
        19
    );
}

#[test]
fn matrix_dimensions_and_coordinate_validation() {
    assert!(matches!(
        MatrixDimensions::new(0, 8),
        Err(LedFeedbackError::InvalidMatrixDimensions { rows: 0, cols: 8 })
    ));
    assert!(matches!(
        MatrixDimensions::new(17, 4),
        Err(LedFeedbackError::InvalidMatrixDimensions { rows: 17, cols: 4 })
    ));

    let dims = match MatrixDimensions::new(8, 8) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(dims.total_pads(), 64);
    assert_eq!(dims.to_linear_index(PadCoord::new(2, 3)), Ok(19));
    assert_eq!(dims.from_linear_index(19), Some(PadCoord::new(2, 3)));
    assert_eq!(dims.from_linear_index(64), None);
    assert!(matches!(
        dims.validate_coord(PadCoord::new(8, 0)),
        Err(LedFeedbackError::CoordOutOfBounds {
            row: 8,
            col: 0,
            rows: 8,
            cols: 8
        })
    ));
}

#[test]
fn pulse_and_breathe_sync_to_tempo_beat_phase() {
    let coord = PadCoord::new(0, 0);
    let pulse_target = PadFeedbackTarget {
        coord,
        state: PadState::QueuedPlay,
        base_color: RgbColor::new(0, 200, 0),
        blink_mode: BlinkMode::Pulse {
            division: BlinkDivision::Quarter,
            duty_permille: 500,
        },
        brightness_permille: 1000,
        flash_started_ms: None,
        dirty_seq: 1,
    };

    let c_on = match TransportClock::new(120.0, 1.2, 600, true) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let c_off = match TransportClock::new(120.0, 1.7, 850, true) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let c_stopped = match TransportClock::new(120.0, 1.7, 850, false) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };

    assert_eq!(
        pulse_target.evaluate_frame(&c_on, 1000),
        Ok(RgbColor::new(0, 200, 0))
    );
    assert_eq!(
        pulse_target.evaluate_frame(&c_off, 1000),
        Ok(RgbColor::black())
    );
    assert_eq!(
        pulse_target.evaluate_frame(&c_stopped, 1000),
        Ok(RgbColor::new(0, 200, 0))
    );

    let breathe_target = PadFeedbackTarget {
        coord,
        state: PadState::Playing,
        base_color: RgbColor::new(0, 200, 0),
        blink_mode: BlinkMode::Breathe {
            division: BlinkDivision::Quarter,
            min_permille: 200,
            max_permille: 1000,
        },
        brightness_permille: 1000,
        flash_started_ms: None,
        dirty_seq: 2,
    };
    let c_trough = match TransportClock::new(120.0, 0.0, 0, true) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let c_peak = match TransportClock::new(120.0, 0.5, 250, true) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(
        breathe_target.evaluate_frame(&c_trough, 1000),
        Ok(RgbColor::new(0, 40, 0))
    );
    assert_eq!(
        breathe_target.evaluate_frame(&c_peak, 1000),
        Ok(RgbColor::new(0, 200, 0))
    );
}

#[test]
fn strobe_and_one_shot_flash_timing() {
    let coord = PadCoord::new(1, 2);
    let strobe = PadFeedbackTarget {
        coord,
        state: PadState::ErrorFault,
        base_color: RgbColor::new(255, 0, 100),
        blink_mode: BlinkMode::Strobe {
            hz: 5.0,
            duty_permille: 500,
        },
        brightness_permille: 1000,
        flash_started_ms: None,
        dirty_seq: 1,
    };
    let t0 = match TransportClock::new(120.0, 0.0, 50, false) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let t1 = match TransportClock::new(120.0, 0.0, 150, false) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(
        strobe.evaluate_frame(&t0, 1000),
        Ok(RgbColor::new(255, 0, 100))
    );
    assert_eq!(strobe.evaluate_frame(&t1, 1000), Ok(RgbColor::black()));

    let flash = PadFeedbackTarget {
        coord,
        state: PadState::Playing,
        base_color: RgbColor::new(200, 200, 200),
        blink_mode: BlinkMode::OneShotFlash { duration_ms: 200 },
        brightness_permille: 1000,
        flash_started_ms: Some(1000),
        dirty_seq: 2,
    };
    let f_mid = match TransportClock::new(120.0, 0.0, 1100, false) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let f_done = match TransportClock::new(120.0, 0.0, 1250, false) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(
        flash.evaluate_frame(&f_mid, 1000),
        Ok(RgbColor::new(100, 100, 100))
    );
    assert_eq!(flash.evaluate_frame(&f_done, 1000), Ok(RgbColor::black()));
}

#[test]
fn throttle_interval_priority_and_deferred_flush() {
    let dims = match MatrixDimensions::new(4, 4) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let throttle = ThrottleConfig {
        max_bytes_per_sec: 100,
        max_frames_per_sec: 20,
        min_interval_ms: 50,
        delta_threshold: 4,
        batch_header_bytes: 4,
        per_pad_addr_bytes: 1,
        max_batch_pads: 2,
        allow_keyframe_refresh: true,
        keyframe_interval_ms: 1000,
    };
    let mut ctrl = match PadLedController::new(dims, ColorEncoding::RawRgb24, throttle) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };

    assert_eq!(
        ctrl.set_pad_state(PadCoord::new(0, 0), PadState::Loaded),
        Ok(())
    );
    assert_eq!(
        ctrl.set_pad_state(PadCoord::new(0, 1), PadState::Recording),
        Ok(())
    );
    assert_eq!(
        ctrl.set_pad_state(PadCoord::new(0, 2), PadState::ErrorFault),
        Ok(())
    );

    let c0 = match TransportClock::new(120.0, 0.0, 0, true) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let pkt1 = match ctrl.sync_tick(&c0) {
        Ok(Some(p)) => p,
        Ok(None) => panic_free_fail("预期首帧发包非空"),
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(pkt1.updates.len(), 2);
    assert!(pkt1.updates.contains_key(&PadCoord::new(0, 2)));
    assert!(pkt1.updates.contains_key(&PadCoord::new(0, 1)));
    assert_eq!(ctrl.pending_deferred_count(), 1);

    let c_too_soon = match TransportClock::new(120.0, 0.05, 25, true) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(ctrl.sync_tick(&c_too_soon), Ok(None));

    let c_next = match TransportClock::new(120.0, 0.12, 60, true) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let pkt2 = match ctrl.sync_tick(&c_next) {
        Ok(Some(p)) => p,
        Ok(None) => panic_free_fail("预期第二帧补发延后打击垫"),
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert!(pkt2.updates.contains_key(&PadCoord::new(0, 0)));
    assert_eq!(ctrl.pending_deferred_count(), 0);
}

#[test]
fn clear_pad_keyframe_and_timestamp_regression() {
    let dims = match MatrixDimensions::new(2, 2) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let mut ctrl = match PadLedController::new(
        dims,
        ColorEncoding::MidiSevenBitRgb,
        ThrottleConfig::usb_midi_safe(),
    ) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };

    assert_eq!(
        ctrl.set_pad_state(PadCoord::new(0, 0), PadState::Selected),
        Ok(())
    );
    let c0 = match TransportClock::new(128.0, 0.0, 100, false) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let kf = match ctrl.force_keyframe(&c0) {
        Ok(p) => p,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert!(kf.is_keyframe);
    assert_eq!(kf.updates.len(), 1);

    assert_eq!(ctrl.clear_pad(PadCoord::new(0, 0)), Ok(()));
    let c1 = match TransportClock::new(128.0, 0.0, 200, false) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    let pkt_clear = match ctrl.sync_tick(&c1) {
        Ok(Some(p)) => p,
        Ok(None) => panic_free_fail("预期清除打击垫后下发熄灭更新"),
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert_eq!(
        pkt_clear.updates.get(&PadCoord::new(0, 0)),
        Some(&RgbColor::black())
    );

    let c_back = match TransportClock::new(128.0, 0.0, 150, false) {
        Ok(val) => val,
        Err(err) => panic_free_fail(&err.to_string()),
    };
    assert!(matches!(
        ctrl.sync_tick(&c_back),
        Err(LedFeedbackError::TimestampRegression {
            previous_ms: 200,
            current_ms: 150
        })
    ));

    let summary = ctrl.format_summary_zh();
    assert!(summary.contains("打击垫矩阵=2x2"));
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let err_bpm = match TransportClock::new(500.0, 0.0, 0, true) {
        Err(e) => e,
        Ok(_) => panic_free_fail("预期非法 BPM 报错"),
    };
    assert!(err_bpm.to_string().contains("BPM 无效"));

    let err_duty = match (BlinkMode::Pulse {
        division: BlinkDivision::Eighth,
        duty_permille: 0,
    })
    .validate()
    {
        Err(e) => e,
        Ok(()) => panic_free_fail("预期非法占空比报错"),
    };
    assert!(err_duty.to_string().contains("占空比"));

    let err_breathe = match (BlinkMode::Breathe {
        division: BlinkDivision::Quarter,
        min_permille: 800,
        max_permille: 400,
    })
    .validate()
    {
        Err(e) => e,
        Ok(()) => panic_free_fail("预期非法呼吸范围报错"),
    };
    assert!(err_breathe.to_string().contains("呼吸亮度范围"));

    let err_strobe = match (BlinkMode::Strobe {
        hz: 60.0,
        duty_permille: 500,
    })
    .validate()
    {
        Err(e) => e,
        Ok(()) => panic_free_fail("预期非法频闪频率报错"),
    };
    assert!(err_strobe.to_string().contains("频闪频率"));

    let bad_throttle = ThrottleConfig {
        max_bytes_per_sec: 0,
        ..ThrottleConfig::din_midi_low_bandwidth()
    };
    assert!(matches!(
        bad_throttle.validate(),
        Err(LedFeedbackError::InvalidThrottleBandwidth)
    ));
}

fn panic_free_fail(message: &str) -> ! {
    eprintln!("测试断言失败：{}", message);
    std::process::exit(1);
}
