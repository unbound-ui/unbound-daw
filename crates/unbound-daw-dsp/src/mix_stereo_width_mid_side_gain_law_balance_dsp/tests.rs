use super::{
    GainLawMode, MidSideNormMode, OnePoleSmoother, StereoWidthConfig, StereoWidthError,
    StereoWidthMidSideDsp, compensated_width_ms_gains, decode_mid_side, encode_mid_side,
    width_scale_from_percent,
};

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    let diff = a - b;
    let mag = if diff < 0.0 { -diff } else { diff };
    mag <= eps
}

#[test]
fn mid_side_round_trip_unity_and_equal_power() {
    let samples = [
        (0.0_f32, 0.0_f32),
        (1.0, 1.0),
        (1.0, -1.0),
        (0.75, -0.25),
        (-0.4, 0.85),
    ];
    for &(left, right) in &samples {
        let ms_unity = encode_mid_side(left, right, MidSideNormMode::UnityRoundTrip);
        let back_unity =
            decode_mid_side(ms_unity.mid, ms_unity.side, MidSideNormMode::UnityRoundTrip);
        assert!(approx_eq(back_unity.left, left, 1.0e-6));
        assert!(approx_eq(back_unity.right, right, 1.0e-6));

        let ms_ep = encode_mid_side(left, right, MidSideNormMode::EqualPower);
        let energy_in = left * left + right * right;
        let energy_ms = ms_ep.mid * ms_ep.mid + ms_ep.side * ms_ep.side;
        assert!(approx_eq(energy_in, energy_ms, 1.0e-5));
        let back_ep = decode_mid_side(ms_ep.mid, ms_ep.side, MidSideNormMode::EqualPower);
        assert!(approx_eq(back_ep.left, left, 1.0e-5));
        assert!(approx_eq(back_ep.right, right, 1.0e-5));
    }
}

#[test]
fn gain_law_modes_center_and_extremes() {
    let (l3, r3) = GainLawMode::Minus3Db.balance_gains(0.0);
    assert!(approx_eq(l3, 0.70710677, 1.0e-5));
    assert!(approx_eq(r3, 0.70710677, 1.0e-5));
    assert!(approx_eq(l3 * l3 + r3 * r3, 1.0, 1.0e-5));

    let (l3_left, r3_left) = GainLawMode::Minus3Db.balance_gains(-1.0);
    assert!(approx_eq(l3_left, 1.0, 1.0e-6));
    assert!(approx_eq(r3_left, 0.0, 1.0e-6));

    let (l3_right, r3_right) = GainLawMode::Minus3Db.balance_gains(1.0);
    assert!(approx_eq(l3_right, 0.0, 1.0e-6));
    assert!(approx_eq(r3_right, 1.0, 1.0e-6));

    let (l45, r45) = GainLawMode::Minus4_5Db.balance_gains(0.0);
    assert!(approx_eq(
        l45,
        GainLawMode::Minus4_5Db.center_gain(),
        1.0e-5
    ));
    assert!(approx_eq(
        r45,
        GainLawMode::Minus4_5Db.center_gain(),
        1.0e-5
    ));

    let (l0, r0) = GainLawMode::ZeroDb.balance_gains(0.0);
    assert!(approx_eq(l0, 1.0, 1.0e-6));
    assert!(approx_eq(r0, 1.0, 1.0e-6));

    let (l0_left, r0_left) = GainLawMode::ZeroDb.balance_gains(-0.5);
    assert!(approx_eq(l0_left, 1.0, 1.0e-6));
    assert!(approx_eq(r0_left, 0.5, 1.0e-6));

    let (l0_right, r0_right) = GainLawMode::ZeroDb.balance_gains(0.25);
    assert!(approx_eq(l0_right, 0.75, 1.0e-6));
    assert!(approx_eq(r0_right, 1.0, 1.0e-6));

    assert_eq!(GainLawMode::Minus3Db.label_zh(), "等功率 -3 dB 法则");
    assert_eq!(GainLawMode::Minus4_5Db.label_zh(), "折中补偿 -4.5 dB 法则");
    assert_eq!(GainLawMode::ZeroDb.label_zh(), "线性 0 dB 法则");
}

#[test]
fn width_percent_scaling_and_compensated_curve() {
    assert_eq!(width_scale_from_percent(0.0), Ok((1.0, 0.0)));
    assert_eq!(width_scale_from_percent(100.0), Ok((1.0, 1.0)));
    assert_eq!(width_scale_from_percent(200.0), Ok((1.0, 2.0)));
    assert_eq!(
        width_scale_from_percent(-1.0),
        Err(StereoWidthError::InvalidWidthPercent)
    );
    assert_eq!(
        width_scale_from_percent(201.0),
        Err(StereoWidthError::InvalidWidthPercent)
    );

    let comp0 = compensated_width_ms_gains(0.0);
    assert!(
        matches!(comp0, Ok((m, s)) if approx_eq(m, 1.4142135, 1.0e-5) && approx_eq(s, 0.0, 1.0e-5))
    );
    let comp100 = compensated_width_ms_gains(100.0);
    assert!(
        matches!(comp100, Ok((m, s)) if approx_eq(m, 1.0, 1.0e-4) && approx_eq(s, 1.0, 1.0e-4))
    );
    let comp200 = compensated_width_ms_gains(200.0);
    assert!(
        matches!(comp200, Ok((m, s)) if approx_eq(m, 0.0, 1.0e-5) && approx_eq(s, 1.4142135, 1.0e-5))
    );
}

#[test]
fn mono_fold_and_wide_stereo_processing() {
    let config_mono = StereoWidthConfig {
        width_percent: 0.0,
        gain_law: GainLawMode::ZeroDb,
        smoothing_ms: 0.0,
        ..StereoWidthConfig::default()
    };
    let dsp_mono_res = StereoWidthMidSideDsp::new(config_mono);
    assert!(dsp_mono_res.is_ok());
    if let Ok(mut dsp) = dsp_mono_res {
        let out_res = dsp.process_sample(0.8, -0.2);
        assert!(out_res.is_ok());
        if let Ok(out) = out_res {
            assert!(approx_eq(out.left, 0.3, 1.0e-5));
            assert!(approx_eq(out.right, 0.3, 1.0e-5));
        }
    }

    let config_wide = StereoWidthConfig {
        width_percent: 200.0,
        gain_law: GainLawMode::ZeroDb,
        smoothing_ms: 0.0,
        ..StereoWidthConfig::default()
    };
    let dsp_wide_res = StereoWidthMidSideDsp::new(config_wide);
    assert!(dsp_wide_res.is_ok());
    if let Ok(mut dsp) = dsp_wide_res {
        let out_res = dsp.process_sample(0.8, -0.2);
        assert!(out_res.is_ok());
        if let Ok(out) = out_res {
            assert!(approx_eq(out.left, 1.3, 1.0e-5));
            assert!(approx_eq(out.right, -0.7, 1.0e-5));
        }
    }
}

#[test]
fn parameter_smoothing_is_click_free_and_converges() {
    let mut smoother = OnePoleSmoother::new(1.0);
    smoother.set_time_ms(10.0, 48000.0);
    smoother.set_target(2.0);
    let mut prev = smoother.current();
    let mut max_step = 0.0_f32;
    let mut idx = 0usize;
    while idx < 4800 {
        let cur = smoother.next();
        let step = cur - prev;
        assert!(step >= 0.0);
        if step > max_step {
            max_step = step;
        }
        prev = cur;
        idx += 1;
    }
    assert!(max_step < 0.01);
    assert!(smoother.is_settled(1.0e-3));

    let dsp_res = StereoWidthMidSideDsp::from_sample_rate(48000.0);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        assert_eq!(dsp.set_width_percent(180.0), Ok(()));
        let mut last_ratio = dsp.telemetry().effective_width_ratio;
        let mut frame = 0usize;
        while frame < 4000 {
            let processed = dsp.process_sample(0.5, -0.5);
            assert!(processed.is_ok());
            let cur_ratio = dsp.telemetry().effective_width_ratio;
            assert!(cur_ratio >= last_ratio - 1.0e-6);
            last_ratio = cur_ratio;
            frame += 1;
        }
        assert!(approx_eq(dsp.telemetry().effective_width_ratio, 1.8, 0.02));
        dsp.snap_parameters();
        assert!(approx_eq(
            dsp.telemetry().effective_width_ratio,
            1.8,
            1.0e-6
        ));
    }
}

#[test]
fn block_interleaved_swap_polarity_and_bypass() {
    let config = StereoWidthConfig {
        gain_law: GainLawMode::ZeroDb,
        smoothing_ms: 0.0,
        swap_lr: true,
        invert_left: true,
        ..StereoWidthConfig::default()
    };
    let dsp_res = StereoWidthMidSideDsp::new(config);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut left = [0.25_f32, 0.5];
        let mut right = [0.75_f32, -0.25];
        assert_eq!(dsp.process_block(&mut left, &mut right), Ok(()));
        assert!(approx_eq(left[0], -0.75, 1.0e-5));
        assert!(approx_eq(right[0], 0.25, 1.0e-5));
        assert!(approx_eq(left[1], 0.25, 1.0e-5));
        assert!(approx_eq(right[1], 0.5, 1.0e-5));

        dsp.set_swap_lr(false);
        dsp.set_polarity(false, false);
        dsp.set_bypass(true);
        let mut inter = [0.3_f32, -0.6, 0.9, -0.1];
        assert_eq!(dsp.process_interleaved(&mut inter), Ok(()));
        assert!(approx_eq(inter[0], 0.3, 1.0e-6));
        assert!(approx_eq(inter[1], -0.6, 1.0e-6));
        assert!(approx_eq(inter[2], 0.9, 1.0e-6));
        assert!(approx_eq(inter[3], -0.1, 1.0e-6));
    }
}

#[test]
fn validation_and_error_messages_are_chinese() {
    assert_eq!(
        StereoWidthMidSideDsp::from_sample_rate(1000.0).err(),
        Some(StereoWidthError::InvalidSampleRate)
    );
    assert_eq!(
        StereoWidthMidSideDsp::from_sample_rate(f32::NAN).err(),
        Some(StereoWidthError::InvalidSampleRate)
    );
    assert_eq!(
        StereoWidthError::InvalidBalance.message_zh(),
        "左右微调平衡值必须为有限值且位于 -1.0 至 +1.0 之间"
    );
    assert_eq!(
        StereoWidthError::NonFiniteSample.message_zh(),
        "输入音频采样包含非有限值"
    );

    let dsp_res = StereoWidthMidSideDsp::from_sample_rate(48000.0);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        assert_eq!(dsp.set_balance(1.5), Err(StereoWidthError::InvalidBalance));
        assert_eq!(
            dsp.set_mid_gain_db(30.0),
            Err(StereoWidthError::InvalidMidSideGainDb)
        );
        assert_eq!(
            dsp.set_output_trim_db(-30.0),
            Err(StereoWidthError::InvalidOutputTrimDb)
        );
        assert_eq!(
            dsp.set_smoothing_ms(-5.0),
            Err(StereoWidthError::InvalidSmoothingMs)
        );
        assert_eq!(
            dsp.process_sample(f32::INFINITY, 0.0),
            Err(StereoWidthError::NonFiniteSample)
        );
        let mut l = [0.0_f32; 2];
        let mut r = [0.0_f32; 3];
        assert_eq!(
            dsp.process_block(&mut l, &mut r),
            Err(StereoWidthError::ChannelLengthMismatch)
        );
        let mut odd = [0.0_f32; 3];
        assert_eq!(
            dsp.process_interleaved(&mut odd),
            Err(StereoWidthError::InvalidInterleavedLength)
        );
        dsp.reset_state();
        assert!(approx_eq(dsp.telemetry().smoothed_correlation, 1.0, 1.0e-6));
    }
}
