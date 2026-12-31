use super::{
    DENORMAL_FLUSH_THRESHOLD, InputRoutingMode, MAX_FEEDBACK, NoteDivision, PingPongDelay,
    PingPongDelayConfig, PingPongDelayError, bpm_to_delay_ms, bpm_to_delay_samples, flush_denormal,
    sanitize_sample,
};

fn base_config() -> PingPongDelayConfig {
    PingPongDelayConfig {
        sample_rate_hz: 10_000.0,
        delay_left_ms: 10.0,
        delay_right_ms: 10.0,
        feedback: 0.5,
        cross_feed: 1.0,
        low_pass_hz: 4_500.0,
        high_pass_hz: 20.0,
        dry: 0.0,
        wet: 1.0,
        stereo_width: 1.0,
        smooth_time_ms: 0.0,
        input_mode: InputRoutingMode::MonoToLeft,
    }
}

#[test]
fn ping_pong_alternates_between_left_and_right() {
    let mut fx = match PingPongDelay::<512>::new(base_config()) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut out_l = [0.0_f32; 450];
    let mut out_r = [0.0_f32; 450];
    for i in 0..450 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = fx.process_frame(inp, inp);
        out_l[i] = l;
        out_r[i] = r;
    }

    assert!(out_l[100] > 0.5, "首拍应出现在左声道");
    assert!(out_r[100].abs() < 1.0e-5, "首拍不应出现在右声道");

    assert!(out_r[200] > 0.1, "第二拍应乒乓反弹到右声道");
    assert!(out_l[200].abs() < 1.0e-4, "第二拍不应出现在左声道");

    assert!(out_l[300] > 0.02, "第三拍应乒乓反弹回左声道");
    assert!(
        out_r[300].abs() < out_l[300].abs() * 0.1,
        "第三拍右声道残留应远小于左声道主峰"
    );

    assert!(out_r[400] > 0.005, "第四拍应乒乓反弹到右声道");
    assert!(out_l[200].abs() < out_r[200].abs());
    assert!(out_r[200] < out_l[100]);
    assert!(out_l[300] < out_r[200]);
}

#[test]
fn cross_feed_zero_behaves_as_dual_mono_delay() {
    let mut cfg = base_config();
    cfg.cross_feed = 0.0;
    cfg.input_mode = InputRoutingMode::Stereo;
    let mut fx = match PingPongDelay::<512>::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut l_buf = [0.0_f32; 250];
    let mut r_buf = [0.0_f32; 250];
    l_buf[0] = 1.0;
    fx.process_block(&mut l_buf, &mut r_buf);

    assert!(l_buf[100] > 0.5);
    assert!(l_buf[200] > 0.1);
    assert!(r_buf[100].abs() < 1.0e-6);
    assert!(r_buf[200].abs() < 1.0e-6);
}

#[test]
fn damping_low_pass_attenuates_high_frequency_repeats() {
    let mut bright_cfg = base_config();
    bright_cfg.low_pass_hz = 4_900.0;
    bright_cfg.high_pass_hz = 20.0;
    bright_cfg.feedback = 0.8;

    let mut dark_cfg = bright_cfg;
    dark_cfg.low_pass_hz = 400.0;

    let mut bright = match PingPongDelay::<256>::new(bright_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut dark = match PingPongDelay::<256>::new(dark_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    let mut bright_energy = 0.0_f32;
    let mut dark_energy = 0.0_f32;
    for i in 0..500 {
        let inp = if i == 0 {
            1.0
        } else if i == 1 {
            -1.0
        } else {
            0.0
        };
        let (bl, br) = bright.process_frame(inp, inp);
        let (dl, dr) = dark.process_frame(inp, inp);
        if i >= 150 {
            bright_energy += bl * bl + br * br;
            dark_energy += dl * dl + dr * dr;
        }
    }
    assert!(dark_energy < bright_energy);
}

#[test]
fn damping_high_pass_attenuates_dc_offset_repeats() {
    let mut low_hp_cfg = base_config();
    low_hp_cfg.high_pass_hz = 20.0;
    low_hp_cfg.low_pass_hz = 4_500.0;
    low_hp_cfg.feedback = 0.85;

    let mut high_hp_cfg = low_hp_cfg;
    high_hp_cfg.high_pass_hz = 800.0;

    let mut low_hp = match PingPongDelay::<256>::new(low_hp_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut high_hp = match PingPongDelay::<256>::new(high_hp_cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    let mut low_hp_energy = 0.0_f32;
    let mut high_hp_energy = 0.0_f32;
    for i in 0..600 {
        let inp = if i < 100 { 0.5 } else { 0.0 };
        let (ll, lr) = low_hp.process_frame(inp, inp);
        let (hl, hr) = high_hp.process_frame(inp, inp);
        if i >= 200 {
            low_hp_energy += ll * ll + lr * lr;
            high_hp_energy += hl * hl + hr * hr;
        }
    }
    assert!(high_hp_energy < low_hp_energy * 0.5);
}

#[test]
fn bpm_tempo_sync_conversions_are_exact() {
    let q_ms = match bpm_to_delay_ms(120.0, NoteDivision::Quarter) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "四分音符计算失败");
            return;
        }
    };
    assert!((q_ms - 500.0).abs() < 1.0e-4);

    let d8_ms = match bpm_to_delay_ms(120.0, NoteDivision::DottedEighth) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "附点八分音符计算失败");
            return;
        }
    };
    assert!((d8_ms - 375.0).abs() < 1.0e-4);

    let t8_samples = match bpm_to_delay_samples(120.0, 48_000.0, NoteDivision::EighthTriplet) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "八分三连音计算失败");
            return;
        }
    };
    assert!((t8_samples - 8_000.0).abs() < 0.5);

    assert_eq!(
        bpm_to_delay_ms(0.0, NoteDivision::Quarter),
        Err(PingPongDelayError::InvalidBpm)
    );
    assert_eq!(
        bpm_to_delay_ms(f32::NAN, NoteDivision::Eighth),
        Err(PingPongDelayError::InvalidBpm)
    );
    assert_eq!(
        bpm_to_delay_samples(120.0, 1_000.0, NoteDivision::Quarter),
        Err(PingPongDelayError::InvalidSampleRate)
    );
    assert!(!NoteDivision::DottedEighth.label().is_empty());
}

#[test]
fn parameter_smoothing_transitions_gradually() {
    let mut cfg = base_config();
    cfg.smooth_time_ms = 20.0;
    cfg.delay_left_ms = 5.0;
    cfg.delay_right_ms = 5.0;
    let mut fx = match PingPongDelay::<512>::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let start_l = fx.current_delay_left_samples();
    assert!((start_l - 50.0).abs() < 1.0e-3);
    assert!(fx.set_delay_ms(20.0, 15.0).is_ok());
    assert!((fx.target_delay_left_samples() - 200.0).abs() < 1.0e-3);

    let _ = fx.process_frame(0.0, 0.0);
    let mid_l = fx.current_delay_left_samples();
    assert!(mid_l > start_l && mid_l < 200.0);

    for _ in 0..3_000 {
        let _ = fx.process_frame(0.0, 0.0);
    }
    assert!((fx.current_delay_left_samples() - 200.0).abs() < 0.05);
    assert!((fx.current_delay_right_samples() - 150.0).abs() < 0.05);
}

#[test]
fn nan_inf_and_denormal_inputs_are_sanitized() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(DENORMAL_FLUSH_THRESHOLD * 0.1), 0.0);
    assert_eq!(flush_denormal(1.0e-40_f32), 0.0);
    assert_eq!(sanitize_sample(100.0), 16.0);

    let mut fx = match PingPongDelay::<256>::new(base_config()) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let bad_inputs = [
        (f32::NAN, 0.0),
        (f32::INFINITY, f32::NEG_INFINITY),
        (1.0e-42_f32, -1.0e-42_f32),
        (0.5, -0.5),
    ];
    for &(l, r) in &bad_inputs {
        let (ol, or) = fx.process_frame(l, r);
        assert!(ol.is_finite() && !ol.is_subnormal());
        assert!(or.is_finite() && !or.is_subnormal());
    }
    for _ in 0..300 {
        let (ol, or) = fx.process_frame(0.0, 0.0);
        assert!(ol.is_finite() && !ol.is_subnormal());
        assert!(or.is_finite() && !or.is_subnormal());
    }
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let cases = [
        PingPongDelayError::InvalidSampleRate,
        PingPongDelayError::InvalidBpm,
        PingPongDelayError::InvalidDelayTime,
        PingPongDelayError::InvalidFeedback,
        PingPongDelayError::InvalidCrossFeed,
        PingPongDelayError::InvalidMix,
        PingPongDelayError::InvalidStereoWidth,
        PingPongDelayError::InvalidLowPassCutoff,
        PingPongDelayError::InvalidHighPassCutoff,
        PingPongDelayError::InvalidDampingOrder,
        PingPongDelayError::InvalidSmoothTime,
        PingPongDelayError::InvalidBufferCapacity,
        PingPongDelayError::DelayExceedsBuffer,
    ];
    for err in cases {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }

    let mut cfg = base_config();
    cfg.feedback = MAX_FEEDBACK + 0.05;
    assert_eq!(
        PingPongDelay::<256>::new(cfg).err(),
        Some(PingPongDelayError::InvalidFeedback)
    );

    cfg = base_config();
    cfg.high_pass_hz = 2_000.0;
    cfg.low_pass_hz = 1_000.0;
    assert_eq!(
        PingPongDelay::<256>::new(cfg).err(),
        Some(PingPongDelayError::InvalidDampingOrder)
    );

    cfg = base_config();
    cfg.delay_left_ms = 500.0;
    assert_eq!(
        PingPongDelay::<256>::new(cfg).err(),
        Some(PingPongDelayError::DelayExceedsBuffer)
    );
}
