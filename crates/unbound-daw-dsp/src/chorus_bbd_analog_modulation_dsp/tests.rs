use super::{
    BbdChorusConfig, BbdChorusError, BbdChorusMode, BbdDualTapChorusDsp, QuadratureTopology,
    sanitize_finite_sample,
};

#[test]
fn rejects_invalid_sample_rate_and_config_parameters() {
    let valid = BbdChorusConfig::default();
    assert_eq!(
        BbdDualTapChorusDsp::new(4000.0, valid).err(),
        Some(BbdChorusError::InvalidSampleRate)
    );
    assert_eq!(
        BbdDualTapChorusDsp::new(f32::NAN, valid).err(),
        Some(BbdChorusError::InvalidSampleRate)
    );

    let mut cfg = valid;
    cfg.rate_hz = 0.0;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidRateHz)
    );

    let mut cfg = valid;
    cfg.depth = 1.2;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidDepth)
    );

    let mut cfg = valid;
    cfg.base_delay_ms = 1.0;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidBaseDelayMs)
    );

    let mut cfg = valid;
    cfg.tap_spread_ms = 15.0;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidTapSpreadMs)
    );

    let mut cfg = valid;
    cfg.feedback = 0.9;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidFeedback)
    );

    let mut cfg = valid;
    cfg.mix = -0.1;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidMix)
    );

    let mut cfg = valid;
    cfg.anti_alias_cutoff_hz = 22000.0;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidAntiAliasCutoffHz)
    );

    let mut cfg = valid;
    cfg.clock_noise_db = -10.0;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidClockNoiseDb)
    );

    let mut cfg = valid;
    cfg.compander_amount = 1.5;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidCompanderAmount)
    );

    let mut cfg = valid;
    cfg.drive = 0.2;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidDrive)
    );

    let mut cfg = valid;
    cfg.output_gain_db = 24.0;
    assert_eq!(
        BbdDualTapChorusDsp::new(48000.0, cfg).err(),
        Some(BbdChorusError::InvalidOutputGainDb)
    );

    let err_msg = BbdChorusError::InvalidFeedback.message_zh();
    assert!(err_msg.contains("反馈系数"));
    assert!(BbdChorusMode::VintageStereo.label_zh().contains("合唱"));
    assert!(QuadratureTopology::Orthogonal90.label_zh().contains("正交"));
}

#[test]
fn all_presets_produce_finite_stereo_modulation() {
    let modes = [
        BbdChorusMode::VintageStereo,
        BbdChorusMode::WideQuadrature,
        BbdChorusMode::EnsembleShimmer,
        BbdChorusMode::AnalogVibrato,
        BbdChorusMode::DualTapDimension,
    ];

    for mode in modes {
        let dsp = BbdDualTapChorusDsp::from_mode(48000.0, mode);
        assert!(dsp.is_ok());
        if let Ok(mut proc) = dsp {
            let mut diff_energy = 0.0_f32;
            for i in 0..2400 {
                let t = (i as f32) / 48000.0;
                let s = 0.35 * ((core::f32::consts::TAU * 220.0 * t).sin());
                let (out_l, out_r) = proc.process_sample_stereo(s, s);
                assert!(out_l.is_finite());
                assert!(out_r.is_finite());
                let d = out_l - out_r;
                diff_energy += d * d;
            }
            assert!(diff_energy > 1.0e-3);
            let tel = proc.telemetry();
            assert_eq!(tel.frames_processed, 2400);
            assert_eq!(tel.sanitized_input_samples, 0);
            assert_eq!(tel.sanitized_output_samples, 0);
        }
    }
}

#[test]
fn reset_restores_bit_exact_deterministic_output() {
    let cfg = BbdChorusConfig::for_mode(BbdChorusMode::WideQuadrature);
    let dsp = BbdDualTapChorusDsp::new(48000.0, cfg);
    assert!(dsp.is_ok());
    if let Ok(mut proc) = dsp {
        let mut first_l = [0.0_f32; 512];
        let mut first_r = [0.0_f32; 512];
        let mut second_l = [0.0_f32; 512];
        let mut second_r = [0.0_f32; 512];

        for i in 0..512 {
            let x = 0.25 * ((i as f32) * 0.07).sin();
            first_l[i] = x;
            first_r[i] = x * 0.8;
            second_l[i] = x;
            second_r[i] = x * 0.8;
        }

        assert!(
            proc.process_stereo_block(&mut first_l, &mut first_r)
                .is_ok()
        );
        proc.reset();
        assert_eq!(proc.telemetry().frames_processed, 0);
        assert!(
            proc.process_stereo_block(&mut second_l, &mut second_r)
                .is_ok()
        );

        for i in 0..512 {
            assert_eq!(first_l[i].to_bits(), second_l[i].to_bits());
            assert_eq!(first_r[i].to_bits(), second_r[i].to_bits());
        }
    }
}

#[test]
fn anti_alias_cutoff_attenuates_high_frequency_content() {
    let mut cfg = BbdChorusConfig::for_mode(BbdChorusMode::VintageStereo);
    cfg.mix = 1.0;
    cfg.depth = 0.0;
    cfg.feedback = 0.0;
    cfg.drive = 1.0;
    cfg.compander_amount = 0.0;
    cfg.clock_noise_db = -120.0;
    cfg.anti_alias_cutoff_hz = 1200.0;
    cfg.base_delay_ms = 6.0;
    cfg.tap_spread_ms = 0.0;

    let dsp = BbdDualTapChorusDsp::new(48000.0, cfg);
    assert!(dsp.is_ok());
    if let Ok(mut proc) = dsp {
        let mut low_rms = 0.0_f32;
        for i in 0..4000 {
            let t = (i as f32) / 48000.0;
            let s = 0.4 * (core::f32::consts::TAU * 300.0 * t).sin();
            let out = proc.process_sample_mono(s);
            if i >= 2000 {
                low_rms += out * out;
            }
        }

        proc.reset();
        let mut high_rms = 0.0_f32;
        for i in 0..4000 {
            let t = (i as f32) / 48000.0;
            let s = 0.4 * (core::f32::consts::TAU * 10000.0 * t).sin();
            let out = proc.process_sample_mono(s);
            if i >= 2000 {
                high_rms += out * out;
            }
        }

        assert!(low_rms > high_rms * 20.0);
    }
}

#[test]
fn sanitizes_non_finite_and_denormal_inputs() {
    let (s_nan, bad_nan) = sanitize_finite_sample(f32::NAN);
    assert_eq!(s_nan, 0.0);
    assert!(bad_nan);

    let (s_inf, bad_inf) = sanitize_finite_sample(f32::INFINITY);
    assert_eq!(s_inf, 0.0);
    assert!(bad_inf);

    let (s_denorm, bad_denorm) = sanitize_finite_sample(1.0e-30);
    assert_eq!(s_denorm, 0.0);
    assert!(!bad_denorm);

    let dsp = BbdDualTapChorusDsp::new(48000.0, BbdChorusConfig::default());
    assert!(dsp.is_ok());
    if let Ok(mut proc) = dsp {
        let (o1, o2) = proc.process_sample_stereo(f32::NAN, f32::NEG_INFINITY);
        assert!(o1.is_finite());
        assert!(o2.is_finite());
        assert_eq!(proc.telemetry().sanitized_input_samples, 2);
        assert_eq!(proc.telemetry().sanitized_output_samples, 0);
    }
}

#[test]
fn bypass_and_block_length_mismatch_behave_correctly() {
    let mut cfg = BbdChorusConfig::default();
    cfg.bypassed = true;
    let dsp = BbdDualTapChorusDsp::new(48000.0, cfg);
    assert!(dsp.is_ok());
    if let Ok(mut proc) = dsp {
        let (out_l, out_r) = proc.process_sample_stereo(0.42, -0.37);
        assert!((out_l - 0.42).abs() < 1.0e-6);
        assert!((out_r + 0.37).abs() < 1.0e-6);

        let mut left = [0.0_f32; 8];
        let mut right = [0.0_f32; 7];
        assert_eq!(
            proc.process_stereo_block(&mut left, &mut right).err(),
            Some(BbdChorusError::BlockLengthMismatch)
        );
    }
}
