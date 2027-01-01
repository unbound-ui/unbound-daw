use super::{
    AllpassStageCount, BarberpolePhaserConfig, ChannelSide, FeedbackPolarity,
    PhaserBarberpoleAllpassDsp, PhaserBarberpoleError, SweepDirection, allpass_coeff,
    raised_cosine_window,
};

fn build_default_dsp() -> PhaserBarberpoleAllpassDsp {
    match PhaserBarberpoleAllpassDsp::new(BarberpolePhaserConfig::default()) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_params_with_zh_messages() {
    let mut cfg = BarberpolePhaserConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(
        cfg.validate(),
        Err(PhaserBarberpoleError::InvalidSampleRate)
    );
    assert!(
        !PhaserBarberpoleError::InvalidSampleRate
            .message_zh()
            .is_empty()
    );

    let mut cfg = BarberpolePhaserConfig::default();
    cfg.min_freq_hz = 4_000.0;
    cfg.max_freq_hz = 2_000.0;
    assert_eq!(
        cfg.validate(),
        Err(PhaserBarberpoleError::InvalidSweepRange)
    );

    let mut cfg = BarberpolePhaserConfig::default();
    cfg.rate_hz = 50.0;
    assert_eq!(cfg.validate(), Err(PhaserBarberpoleError::InvalidRateHz));

    let mut cfg = BarberpolePhaserConfig::default();
    cfg.depth = 1.5;
    assert_eq!(cfg.validate(), Err(PhaserBarberpoleError::InvalidDepth));

    let mut cfg = BarberpolePhaserConfig::default();
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(PhaserBarberpoleError::InvalidFeedback));

    let mut cfg = BarberpolePhaserConfig::default();
    cfg.feedback_damping_hz = 30_000.0;
    assert_eq!(
        cfg.validate(),
        Err(PhaserBarberpoleError::InvalidFeedbackDampingHz)
    );

    let mut cfg = BarberpolePhaserConfig::default();
    cfg.stereo_quadrature_offset = -0.1;
    assert_eq!(
        cfg.validate(),
        Err(PhaserBarberpoleError::InvalidStereoPhaseOffset)
    );

    let mut cfg = BarberpolePhaserConfig::default();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(PhaserBarberpoleError::InvalidMix));

    let mut cfg = BarberpolePhaserConfig::default();
    cfg.drive = 0.1;
    assert_eq!(cfg.validate(), Err(PhaserBarberpoleError::InvalidDrive));
}

#[test]
fn raised_cosine_four_voices_sum_to_constant_two() {
    for step in 0..100 {
        let base = (step as f64) / 100.0;
        let mut total = 0.0;
        for v in 0..4 {
            let p = base + (v as f64) * 0.25;
            total += raised_cosine_window(p);
        }
        assert!((total - 2.0).abs() < 1.0e-5, "权重总和偏离 2.0: {total}");
    }
}

#[test]
fn allpass_coefficients_stay_strictly_stable() {
    let freqs = [20.0, 120.0, 440.0, 1_500.0, 6_000.0, 18_000.0];
    for f in freqs {
        let c = allpass_coeff(f, 48_000.0);
        assert!(c.is_finite());
        assert!(c.abs() < 1.0, "全通系数越界: {c}");
    }
}

#[test]
fn quadrature_stereo_produces_distinct_left_right_outputs() {
    let mut cfg = BarberpolePhaserConfig::default();
    cfg.mix = 1.0;
    cfg.stereo_quadrature_offset = 0.25;
    cfg.stage_count = AllpassStageCount::Eight;
    let mut dsp = match PhaserBarberpoleAllpassDsp::new(cfg) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };

    let mut max_diff = 0.0_f64;
    for i in 0..512 {
        let x = 0.4 * ((i as f64) * 0.09).sin();
        let (l, r) = dsp.process_frame(x, x);
        assert!(l.is_finite() && r.is_finite());
        let diff = (l - r).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff > 1.0e-3, "正交立体声左右差值过小: {max_diff}");

    cfg.stereo_quadrature_offset = 0.0;
    let mut mono_dsp = match PhaserBarberpoleAllpassDsp::new(cfg) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    for i in 0..128 {
        let x = 0.4 * ((i as f64) * 0.09).sin();
        let (l, r) = mono_dsp.process_frame(x, x);
        assert_eq!(l.to_bits(), r.to_bits());
    }
}

#[test]
fn damped_feedback_remains_bounded_across_all_stage_counts() {
    let stages = [
        AllpassStageCount::Four,
        AllpassStageCount::Six,
        AllpassStageCount::Eight,
        AllpassStageCount::Twelve,
    ];
    for count in stages {
        let mut cfg = BarberpolePhaserConfig::default();
        cfg.stage_count = count;
        cfg.feedback = 0.92;
        cfg.feedback_polarity = FeedbackPolarity::Negative;
        cfg.direction = SweepDirection::Descending;
        cfg.mix = 0.85;
        let mut dsp = match PhaserBarberpoleAllpassDsp::new(cfg) {
            Ok(d) => d,
            Err(err) => {
                assert!(false, "{}", err.message_zh());
                return;
            }
        };
        let mut max_abs = 0.0_f64;
        for i in 0..2048 {
            let impulse = if i == 0 { 1.0 } else { 0.0 };
            let (l, r) = dsp.process_frame(impulse, impulse * 0.5);
            assert!(l.is_finite() && r.is_finite());
            max_abs = max_abs.max(l.abs()).max(r.abs());
        }
        assert!(max_abs < 2.0, "高反馈输出幅值过大: {max_abs}");
        assert_eq!(dsp.telemetry().processed_frames, 2048);
    }
}

#[test]
fn bypass_passes_dry_signal_and_sanitizes_non_finite_input() {
    let mut cfg = BarberpolePhaserConfig::default();
    cfg.bypass = true;
    let mut dsp = match PhaserBarberpoleAllpassDsp::new(cfg) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    let (l, r) = dsp.process_frame(0.35, -0.45);
    assert!((l - 0.35).abs() < 1.0e-12);
    assert!((r + 0.45).abs() < 1.0e-12);

    let (nl, nr) = dsp.process_frame(f64::NAN, f64::INFINITY);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
    assert!(dsp.telemetry().clamped_events >= 1);
}

#[test]
fn reset_restores_bit_exact_deterministic_output() {
    let mut dsp = build_default_dsp();
    let mut first_pass = [(0.0_f64, 0.0_f64); 64];
    for (i, slot) in first_pass.iter_mut().enumerate() {
        let s = 0.5 * ((i as f64) * 0.17).sin();
        *slot = dsp.process_frame(s, -s);
    }

    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
    assert_eq!(dsp.telemetry().clamped_events, 0);

    for (i, expected) in first_pass.iter().enumerate() {
        let s = 0.5 * ((i as f64) * 0.17).sin();
        let actual = dsp.process_frame(s, -s);
        assert_eq!(actual.0.to_bits(), expected.0.to_bits());
        assert_eq!(actual.1.to_bits(), expected.1.to_bits());
    }
}

#[test]
fn stereo_block_rejects_mismatched_lengths_and_telemetry_matches_sides() {
    let mut dsp = build_default_dsp();
    let mut left = [0.1_f64; 32];
    let mut right = [0.2_f64; 16];
    let res = dsp.process_stereo_block(&mut left, &mut right);
    assert_eq!(res, Err(PhaserBarberpoleError::InvalidChannelLayout));

    let mut right_ok = [0.2_f64; 32];
    let res_ok = dsp.process_stereo_block(&mut left, &mut right_ok);
    assert_eq!(res_ok, Ok(()));

    let tel = dsp.telemetry();
    let (lf, lw) = dsp.channel_voice_states(ChannelSide::Left);
    let (rf, rw) = dsp.channel_voice_states(ChannelSide::Right);
    assert_eq!(lf, tel.left_voice_freqs_hz);
    assert_eq!(lw, tel.left_voice_weights);
    assert_eq!(rf, tel.right_voice_freqs_hz);
    assert_eq!(rw, tel.right_voice_weights);
}
