use super::*;

#[test]
fn validation_rejects_invalid_sample_rate_and_returns_chinese() {
    let low = BinauralHrtfCrossfeedProcessor::new(4_000.0);
    assert_eq!(low.err(), Some(BinauralCrossfeedError::InvalidSampleRate));
    if let Err(err) = low {
        assert!(!err.message_zh().is_empty());
        assert!(err.message_zh().contains("采样率"));
    }

    let nan_rate = BinauralHrtfCrossfeedProcessor::new(f64::NAN);
    assert_eq!(
        nan_rate.err(),
        Some(BinauralCrossfeedError::NonFiniteParameter)
    );
    if let Err(err) = nan_rate {
        assert!(err.message_zh().contains("非法数值"));
    }

    let high = BinauralHrtfCrossfeedProcessor::new(768_000.0);
    assert_eq!(high.err(), Some(BinauralCrossfeedError::InvalidSampleRate));
}

#[test]
fn auto_interlock_bypasses_crossfeed_when_binaural_active() {
    let Ok(mut proc_state) = BinauralHrtfCrossfeedProcessor::new(48_000.0) else {
        assert!(false, "有效采样率应成功创建处理器");
        return;
    };

    proc_state.set_mode(MonitorRoutingMode::AutoInterlock);
    assert!(!proc_state.crossfeed_auto_bypassed());
    assert_eq!(
        proc_state.effective_mode(),
        MonitorRoutingMode::NearFieldCrossfeed
    );

    proc_state.set_binaural_monitor_active(true);
    assert!(proc_state.crossfeed_auto_bypassed());
    assert_eq!(
        proc_state.effective_mode(),
        MonitorRoutingMode::BinauralHrtf
    );

    proc_state.set_mode(MonitorRoutingMode::BinauralHrtf);
    assert!(proc_state.crossfeed_auto_bypassed());

    proc_state.set_mode(MonitorRoutingMode::Bypass);
    assert!(!proc_state.crossfeed_auto_bypassed());
}

#[test]
fn woodworth_itd_symmetry_and_zero_center() {
    let center = woodworth_schlosberg_itd_seconds(0.0, 0.0, DEFAULT_HEAD_RADIUS_M, 343.0);
    assert!(center.abs() < 1.0e-12);

    let right_az = 45.0_f64.to_radians();
    let left_az = -45.0_f64.to_radians();
    let right_itd = woodworth_schlosberg_itd_seconds(right_az, 0.0, DEFAULT_HEAD_RADIUS_M, 343.0);
    let left_itd = woodworth_schlosberg_itd_seconds(left_az, 0.0, DEFAULT_HEAD_RADIUS_M, 343.0);
    assert!(right_itd > 0.0);
    assert!((right_itd + left_itd).abs() < 1.0e-12);

    let elevated = woodworth_schlosberg_itd_seconds(
        right_az,
        60.0_f64.to_radians(),
        DEFAULT_HEAD_RADIUS_M,
        343.0,
    );
    assert!(elevated.abs() < right_itd.abs());
}

#[test]
fn sanitize_cleans_nan_inf_denormal_and_clamps() {
    let (v_nan, flag_nan) = sanitize_sample(f64::NAN);
    assert_eq!(v_nan, 0.0);
    assert!(flag_nan);

    let (v_inf, flag_inf) = sanitize_sample(f64::INFINITY);
    assert_eq!(v_inf, 0.0);
    assert!(flag_inf);

    let (v_den, flag_den) = sanitize_sample(1.0e-25);
    assert_eq!(v_den, 0.0);
    assert!(!flag_den);

    let (v_hi, flag_hi) = sanitize_sample(99.0);
    assert_eq!(v_hi, OUTPUT_CEILING);
    assert!(!flag_hi);
}

#[test]
fn nearfield_crossfeed_produces_opposite_ear_bleed() {
    let Ok(mut proc_state) = BinauralHrtfCrossfeedProcessor::new(48_000.0) else {
        assert!(false, "有效采样率应成功创建处理器");
        return;
    };
    proc_state.set_mode(MonitorRoutingMode::NearFieldCrossfeed);
    assert!(
        proc_state
            .apply_crossfeed_preset(CrossfeedPreset::BauerBs2b)
            .is_ok()
    );

    let mut in_l = [0.0_f64; 128];
    let in_r = [0.0_f64; 128];
    in_l[0] = 1.0;

    let mut out_l = [0.0_f64; 128];
    let mut out_r = [0.0_f64; 128];
    let res = proc_state.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert!(res.is_ok());

    let mut energy_l = 0.0_f64;
    let mut energy_r = 0.0_f64;
    for i in 0..128 {
        energy_l += out_l[i] * out_l[i];
        energy_r += out_r[i] * out_r[i];
    }
    assert!(energy_l > energy_r);
    assert!(energy_r > 1.0e-4);
}

#[test]
fn binaural_hrtf_lateral_source_creates_itd_energy_difference() {
    let Ok(mut proc_state) = BinauralHrtfCrossfeedProcessor::new(48_000.0) else {
        assert!(false, "有效采样率应成功创建处理器");
        return;
    };
    proc_state.set_mode(MonitorRoutingMode::BinauralHrtf);
    assert!(
        proc_state
            .set_binaural_source(65.0, 10.0, BinauralDistanceMode::Mid)
            .is_ok()
    );

    let mut in_l = [0.0_f64; 256];
    let mut in_r = [0.0_f64; 256];
    for i in 0..256 {
        let s = (2.0 * PI * 1_000.0 * (i as f64) / 48_000.0).sin() * 0.5;
        in_l[i] = s;
        in_r[i] = s;
    }

    let mut out_l = [0.0_f64; 256];
    let mut out_r = [0.0_f64; 256];
    let res = proc_state.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert!(tel.itd_samples > 0.0);
        assert!(tel.crossfeed_auto_bypassed);
        assert!(tel.right_rms > tel.left_rms * 0.9);
        assert_eq!(tel.processed_frames, 256);
    }
}

#[test]
fn block_length_mismatch_and_in_place_parity() {
    let Ok(mut p_out) = BinauralHrtfCrossfeedProcessor::new(48_000.0) else {
        assert!(false, "有效采样率应成功创建处理器");
        return;
    };
    let Ok(mut p_inplace) = BinauralHrtfCrossfeedProcessor::new(48_000.0) else {
        assert!(false, "有效采样率应成功创建处理器");
        return;
    };

    let in_l = [0.25_f64; 64];
    let in_r = [-0.25_f64; 64];
    let mut short_out = [0.0_f64; 32];
    let mut full_out = [0.0_f64; 64];
    assert_eq!(
        p_out.process_block(&in_l, &in_r, &mut short_out, &mut full_out),
        Err(BinauralCrossfeedError::BlockLengthMismatch)
    );

    let mut out_l = [0.0_f64; 64];
    let mut out_r = [0.0_f64; 64];
    assert!(
        p_out
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let mut ip_l = in_l;
    let mut ip_r = in_r;
    assert!(
        p_inplace
            .process_block_in_place(&mut ip_l, &mut ip_r)
            .is_ok()
    );

    for i in 0..64 {
        assert!((out_l[i] - ip_l[i]).abs() < 1.0e-12);
        assert!((out_r[i] - ip_r[i]).abs() < 1.0e-12);
    }
}

#[test]
fn bypass_and_nan_injection_stay_finite() {
    let Ok(mut proc_state) = BinauralHrtfCrossfeedProcessor::new(48_000.0) else {
        assert!(false, "有效采样率应成功创建处理器");
        return;
    };
    proc_state.set_mode(MonitorRoutingMode::Bypass);

    let in_l = [0.1, f64::NAN, 0.2, f64::NEG_INFINITY, 1.0e-28, -0.3];
    let in_r = [-0.1, 0.4, f64::INFINITY, 0.0, 0.2, 0.3];
    let mut out_l = [0.0_f64; 6];
    let mut out_r = [0.0_f64; 6];

    let res = proc_state.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert!(tel.sanitized_event_count >= 3);
    }

    for i in 0..6 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
    }
    assert_eq!(out_l[4], 0.0);
}

#[test]
fn preset_and_parameter_bounds_validated() {
    let Ok(mut proc_state) = BinauralHrtfCrossfeedProcessor::new(48_000.0) else {
        assert!(false, "有效采样率应成功创建处理器");
        return;
    };

    for preset in [
        CrossfeedPreset::StudioNearField,
        CrossfeedPreset::BauerBs2b,
        CrossfeedPreset::ChuMoy,
        CrossfeedPreset::WideRoom,
    ] {
        assert!(proc_state.apply_crossfeed_preset(preset).is_ok());
    }

    assert_eq!(
        proc_state.set_binaural_source(200.0, 0.0, BinauralDistanceMode::Off),
        Err(BinauralCrossfeedError::AzimuthOutOfRange)
    );
    assert_eq!(
        proc_state.set_binaural_source(0.0, -60.0, BinauralDistanceMode::Off),
        Err(BinauralCrossfeedError::ElevationOutOfRange)
    );
    assert_eq!(
        proc_state.set_output_gain_db(20.0),
        Err(BinauralCrossfeedError::OutputGainOutOfRange)
    );
    assert!(proc_state.set_output_gain_db(-6.0).is_ok());
    assert!(
        proc_state
            .set_crossfeed_config(NearFieldCrossfeedConfig {
                speaker_angle_deg: 30.0,
                crossfeed_amount: 1.5,
                cutoff_hz: 700.0,
                allpass_compensation: true,
            })
            .is_err()
    );
}
