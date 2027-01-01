use super::{
    GateExpanderError, GateExpanderHysteresisLookaheadDsp, GateExpanderParams, GatePhase,
    db_to_linear, linear_to_db, sanitize_sample,
};

fn build_default_dsp() -> Result<GateExpanderHysteresisLookaheadDsp, GateExpanderError> {
    GateExpanderHysteresisLookaheadDsp::new(GateExpanderParams::default())
}

#[test]
fn validate_rejects_invalid_params_with_chinese_messages() {
    let mut bad_sr = GateExpanderParams::default();
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(GateExpanderError::InvalidSampleRate));
    assert!(
        GateExpanderError::InvalidSampleRate
            .as_str()
            .contains("采样率")
    );

    let mut bad_order = GateExpanderParams::default();
    bad_order.open_threshold_db = -40.0;
    bad_order.close_threshold_db = -20.0;
    assert_eq!(
        bad_order.validate(),
        Err(GateExpanderError::InvalidThresholdOrder)
    );
    assert!(
        GateExpanderError::InvalidThresholdOrder
            .as_str()
            .contains("关闭门限")
    );

    let mut bad_ratio = GateExpanderParams::default();
    bad_ratio.ratio = 0.5;
    assert_eq!(
        bad_ratio.validate(),
        Err(GateExpanderError::InvalidRatioRange)
    );
    assert!(
        GateExpanderError::InvalidRatioRange
            .as_str()
            .contains("扩展比率")
    );

    let mut bad_sc = GateExpanderParams::default();
    bad_sc.sidechain_low_hz = 5_000.0;
    bad_sc.sidechain_high_hz = 3_000.0;
    assert_eq!(
        bad_sc.validate(),
        Err(GateExpanderError::InvalidSidechainRange)
    );
    assert!(
        GateExpanderError::InvalidSidechainRange
            .as_str()
            .contains("侧链带通")
    );

    let mut bad_la = GateExpanderParams::default();
    bad_la.sample_rate_hz = 192_000.0;
    bad_la.lookahead_ms = 20.0;
    assert_eq!(
        bad_la.validate(),
        Err(GateExpanderError::InvalidLookaheadRange)
    );
}

#[test]
fn db_and_linear_conversion_round_trip() {
    for &db in &[-90.0_f32, -60.0, -36.0, -18.0, -6.0, 0.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        let diff = if back > db { back - db } else { db - back };
        assert!(diff < 0.25, "分贝往返误差过大: db={db}, back={back}");
    }
    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(linear_to_db(f32::NAN), -144.0);
    assert_eq!(sanitize_sample(1.0e-30), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
}

#[test]
fn hysteresis_band_prevents_chattering() {
    let params = GateExpanderParams {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -20.0,
        close_threshold_db: -30.0,
        floor_db: -60.0,
        ratio: 10.0,
        attack_ms: 0.2,
        hold_ms: 0.0,
        release_ms: 10.0,
        lookahead_ms: 0.0,
        sidechain_bp_enabled: false,
        sidechain_low_hz: 120.0,
        sidechain_high_hz: 8_000.0,
    };
    let dsp_res = GateExpanderHysteresisLookaheadDsp::new(params);
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    let mid_amp = db_to_linear(-25.0);
    for _ in 0..200 {
        let _ = dsp.process_sample_mono(mid_amp);
    }
    assert!(
        !dsp.is_gate_open(),
        "迟滞带内信号不应使关闭状态的噪声门开启"
    );

    let loud_amp = db_to_linear(-10.0);
    for _ in 0..400 {
        let _ = dsp.process_sample_mono(loud_amp);
    }
    assert!(dsp.is_gate_open(), "高于开启门限的信号应开启噪声门");
    assert_eq!(dsp.phase(), GatePhase::Open);

    for _ in 0..400 {
        let _ = dsp.process_sample_mono(mid_amp);
    }
    assert!(dsp.is_gate_open(), "迟滞带内信号不应使已开启的噪声门关闭");

    let quiet_amp = db_to_linear(-50.0);
    for _ in 0..5_000 {
        let _ = dsp.process_sample_mono(quiet_amp);
    }
    assert!(!dsp.is_gate_open(), "低于关闭门限的信号应最终关闭噪声门");
}

#[test]
fn hold_timer_keeps_gate_open_before_release() {
    let params = GateExpanderParams {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -20.0,
        close_threshold_db: -26.0,
        floor_db: -60.0,
        ratio: 10.0,
        attack_ms: 0.1,
        hold_ms: 20.0,
        release_ms: 30.0,
        lookahead_ms: 0.0,
        sidechain_bp_enabled: false,
        sidechain_low_hz: 120.0,
        sidechain_high_hz: 8_000.0,
    };
    let dsp_res = GateExpanderHysteresisLookaheadDsp::new(params);
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    let loud = db_to_linear(-6.0);
    for _ in 0..200 {
        let _ = dsp.process_sample_mono(loud);
    }
    assert_eq!(dsp.phase(), GatePhase::Open);

    let mut entered_hold = false;
    for _ in 0..3_000 {
        let _ = dsp.process_sample_mono(0.0);
        if dsp.phase() == GatePhase::Hold {
            entered_hold = true;
            break;
        }
    }
    assert!(entered_hold, "信号低于关闭门限后应先进入 Hold 状态");
    for _ in 0..250 {
        let _ = dsp.process_sample_mono(0.0);
    }
    assert_eq!(dsp.phase(), GatePhase::Hold, "保持时间内应维持 Hold 状态");
    assert!(dsp.current_gain_linear() > 0.99);

    for _ in 0..20_000 {
        let _ = dsp.process_sample_mono(0.0);
    }
    assert_eq!(
        dsp.phase(),
        GatePhase::Closed,
        "保持期结束后应进入释放并关闭"
    );
}

#[test]
fn lookahead_delay_line_matches_expected_latency() {
    let params = GateExpanderParams {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -12.0,
        close_threshold_db: -18.0,
        floor_db: 0.0,
        ratio: 1.0,
        attack_ms: 0.5,
        hold_ms: 10.0,
        release_ms: 50.0,
        lookahead_ms: 1.0,
        sidechain_bp_enabled: false,
        sidechain_low_hz: 120.0,
        sidechain_high_hz: 8_000.0,
    };
    let dsp_res = GateExpanderHysteresisLookaheadDsp::new(params);
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    let latency = dsp.lookahead_latency_samples();
    assert_eq!(latency, 48);

    let first = dsp.process_sample_mono(0.75);
    assert_eq!(first, 0.0, "前瞻延迟线首样本应为 0");

    let mut seen_impulse_at = None;
    for idx in 1..128 {
        let out = dsp.process_sample_mono(0.0);
        if out > 0.5 && seen_impulse_at.is_none() {
            seen_impulse_at = Some(idx);
        }
    }
    assert_eq!(
        seen_impulse_at,
        Some(latency),
        "脉冲延迟采样数应与前瞻延迟一致"
    );
}

#[test]
fn downward_expander_respects_ratio_and_floor() {
    let params = GateExpanderParams {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -20.0,
        close_threshold_db: -20.0,
        floor_db: -24.0,
        ratio: 3.0,
        attack_ms: 0.1,
        hold_ms: 0.0,
        release_ms: 5.0,
        lookahead_ms: 0.0,
        sidechain_bp_enabled: false,
        sidechain_low_hz: 120.0,
        sidechain_high_hz: 8_000.0,
    };
    let dsp_res = GateExpanderHysteresisLookaheadDsp::new(params);
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    let amp = db_to_linear(-25.0);
    for _ in 0..4_000 {
        let _ = dsp.process_sample_mono(amp);
    }
    let gr_db = dsp.current_gain_reduction_db();
    assert!(
        gr_db < -8.0 && gr_db > -12.5,
        "向下扩展 5 dB * (3 - 1) 应产生约 -10 dB 衰减，实际 {gr_db}"
    );

    let very_quiet = db_to_linear(-80.0);
    for _ in 0..6_000 {
        let _ = dsp.process_sample_mono(very_quiet);
    }
    let floor_gr = dsp.current_gain_reduction_db();
    assert!(
        floor_gr >= -24.5 && floor_gr <= -23.0,
        "衰减应被最大衰减深度 -24 dB 钳制，实际 {floor_gr}"
    );
}

#[test]
fn sidechain_bandpass_attenuates_out_of_band_trigger() {
    let params = GateExpanderParams {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -18.0,
        close_threshold_db: -24.0,
        floor_db: -60.0,
        ratio: 10.0,
        attack_ms: 0.2,
        hold_ms: 5.0,
        release_ms: 20.0,
        lookahead_ms: 0.0,
        sidechain_bp_enabled: true,
        sidechain_low_hz: 800.0,
        sidechain_high_hz: 3_000.0,
    };
    let dsp_res = GateExpanderHysteresisLookaheadDsp::new(params);
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    let dc_trigger = db_to_linear(-10.0);
    for _ in 0..2_000 {
        let _ = dsp.process_frame_stereo_sidechain(0.5, 0.5, dc_trigger);
    }
    assert!(
        !dsp.is_gate_open(),
        "启用侧链带通滤波后，直流分量不应触发噪声门开启"
    );

    for i in 0..2_000 {
        let sign = if (i / 12) % 2 == 0 { 1.0 } else { -1.0 };
        let _ = dsp.process_frame_stereo_sidechain(0.5, 0.5, sign * 0.5);
    }
    assert!(
        dsp.is_gate_open(),
        "带内 2 kHz 左右侧链信号应能顺利触发噪声门开启"
    );
}

#[test]
fn nan_inf_denormal_protection_and_reset_work() {
    let dsp_res = build_default_dsp();
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    for _ in 0..200 {
        let (l, r) = dsp.process_frame_stereo(f32::NAN, f32::INFINITY);
        assert!(l.is_finite() && r.is_finite());
    }
    for _ in 0..100 {
        let (l, r) = dsp.process_frame_stereo(1.0e-32, -1.0e-35);
        assert!(l == 0.0 && r == 0.0);
    }

    for _ in 0..500 {
        let _ = dsp.process_frame_stereo(0.8, 0.8);
    }
    assert!(dsp.is_gate_open());

    dsp.reset();
    assert_eq!(dsp.phase(), GatePhase::Closed);
    assert_eq!(dsp.envelope_db(), -144.0);
}

#[test]
fn block_stereo_checks_length_mismatch() {
    let dsp_res = build_default_dsp();
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    let in_l = [0.1_f32; 4];
    let in_r = [0.1_f32; 4];
    let mut out_l = [0.0_f32; 3];
    let mut out_r = [0.0_f32; 4];
    assert_eq!(
        dsp.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(GateExpanderError::BufferLengthMismatch)
    );
}
