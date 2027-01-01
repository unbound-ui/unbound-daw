use super::*;

fn rms(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f64;
    for &s in buf {
        let d = s as f64;
        sum += d * d;
    }
    sqrt_f64(sum / (buf.len() as f64))
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate: f32, amp: f32, phase: f64) {
    let mut i = 0usize;
    while i < buf.len() {
        let t = (i as f64) / (sample_rate as f64);
        let (s, _) = sin_cos_f64(TAU_F64 * (freq_hz as f64) * t + phase);
        buf[i] = (s * (amp as f64)) as f32;
        i += 1;
    }
}

#[test]
fn test_ms_power_conservation_and_mono_fold() {
    let mut left = [0.0f32; 256];
    let mut right = [0.0f32; 256];
    fill_sine(&mut left, 440.0, 48_000.0, 0.7, 0.2);
    fill_sine(&mut right, 660.0, 48_000.0, 0.5, 1.1);

    let report = verify_matrix_conservation(&left, &right, MatrixMode::PowerConserving);
    let Ok(r) = report else {
        assert!(false);
        return;
    };
    assert!(r.energy_conserved);
    assert!(r.mono_fold_compatible);
    assert!(r.max_energy_error < 1.0e-5);
    assert!(r.max_roundtrip_error < 1.0e-5);
    assert!(r.mono_fold_side_peak < 1.0e-6);
}

#[test]
fn test_ms_amplitude_conserving_roundtrip() {
    let mut left = [0.0f32; 128];
    let mut right = [0.0f32; 128];
    fill_sine(&mut left, 180.0, 48_000.0, 0.6, 0.0);
    fill_sine(&mut right, 320.0, 48_000.0, 0.4, 0.7);

    let report = verify_matrix_conservation(&left, &right, MatrixMode::AmplitudeConserving);
    let Ok(r) = report else {
        assert!(false);
        return;
    };
    assert!(r.energy_conserved);
    assert!(r.mono_fold_compatible);
    assert!(r.max_roundtrip_error < 1.0e-5);
}

#[test]
fn test_elliptic_highpass_attenuates_low_freq_side_more_than_high_freq() {
    let sr = 48_000.0;
    let cfg_low = MidSideMonoMakerConfig {
        sample_rate: sr,
        topology: CrossoverTopology::LinkwitzRiley,
        slope: SlopeOrder::Slope24Db,
        cutoff_hz: 150.0,
        mono_blend: 1.0,
        width_percent: 100.0,
        dynamic_enabled: false,
        limiter_enabled: false,
        ..MidSideMonoMakerConfig::default()
    };
    let Ok(mut dsp_low) = MidSideEllipticMonoMaker::new(cfg_low) else {
        assert!(false);
        return;
    };
    let mut left_low = [0.0f32; 4096];
    let mut right_low = [0.0f32; 4096];
    fill_sine(&mut left_low, 40.0, sr, 0.5, 0.0);
    fill_sine(&mut right_low, 40.0, sr, -0.5, 0.0);
    let res_low = dsp_low.process_block(&mut left_low, &mut right_low);
    assert!(res_low.is_ok());

    let mut side_low = [0.0f32; 1024];
    for i in 0..1024 {
        let idx = 3072 + i;
        side_low[i] = encode_mid_side(left_low[idx], right_low[idx], cfg_low.matrix_mode).side;
    }

    let Ok(mut dsp_high) = MidSideEllipticMonoMaker::new(cfg_low) else {
        assert!(false);
        return;
    };
    let mut left_high = [0.0f32; 4096];
    let mut right_high = [0.0f32; 4096];
    fill_sine(&mut left_high, 1_500.0, sr, 0.5, 0.0);
    fill_sine(&mut right_high, 1_500.0, sr, -0.5, 0.0);
    let res_high = dsp_high.process_block(&mut left_high, &mut right_high);
    assert!(res_high.is_ok());

    let mut side_high = [0.0f32; 1024];
    for i in 0..1024 {
        let idx = 3072 + i;
        side_high[i] = encode_mid_side(left_high[idx], right_high[idx], cfg_low.matrix_mode).side;
    }

    let rms_low = rms(&side_low);
    let rms_high = rms(&side_high);
    assert!(rms_low < 0.05);
    assert!(rms_high > rms_low * 8.0);
}

#[test]
fn test_butterworth_and_all_slopes_are_stable() {
    let slopes = [
        SlopeOrder::Slope6Db,
        SlopeOrder::Slope12Db,
        SlopeOrder::Slope24Db,
    ];
    let topologies = [
        CrossoverTopology::Butterworth,
        CrossoverTopology::LinkwitzRiley,
    ];
    for &topo in &topologies {
        for &slope in &slopes {
            let cfg = MidSideMonoMakerConfig {
                topology: topo,
                slope,
                cutoff_hz: 120.0,
                phase_compensation: true,
                dynamic_enabled: false,
                limiter_enabled: false,
                ..MidSideMonoMakerConfig::default()
            };
            let Ok(mut dsp) = MidSideEllipticMonoMaker::new(cfg) else {
                assert!(false);
                return;
            };
            let mut left = [0.0f32; 512];
            let mut right = [0.0f32; 512];
            fill_sine(&mut left, 90.0, 48_000.0, 0.6, 0.0);
            fill_sine(&mut right, 90.0, 48_000.0, -0.6, 0.3);
            let out = dsp.process_block(&mut left, &mut right);
            assert!(out.is_ok());
            for i in 0..512 {
                assert!(left[i].is_finite());
                assert!(right[i].is_finite());
            }
        }
    }
}

#[test]
fn test_width_control_zero_produces_mono_and_200_expands_side() {
    let base_cfg = MidSideMonoMakerConfig {
        mono_blend: 0.0,
        dynamic_enabled: false,
        limiter_enabled: false,
        phase_compensation: false,
        ..MidSideMonoMakerConfig::default()
    };

    let Ok(mut dsp_mono) = MidSideEllipticMonoMaker::new(MidSideMonoMakerConfig {
        width_percent: 0.0,
        ..base_cfg
    }) else {
        assert!(false);
        return;
    };
    let mut l0 = [0.5f32; 64];
    let mut r0 = [-0.5f32; 64];
    let res0 = dsp_mono.process_block(&mut l0, &mut r0);
    assert!(res0.is_ok());
    for i in 0..64 {
        assert!((l0[i] - r0[i]).abs() < 1.0e-5);
    }

    let Ok(mut dsp_wide) = MidSideEllipticMonoMaker::new(MidSideMonoMakerConfig {
        width_percent: 200.0,
        ..base_cfg
    }) else {
        assert!(false);
        return;
    };
    let mut l1 = [0.5f32; 64];
    let mut r1 = [-0.25f32; 64];
    let in_side = encode_mid_side(0.5, -0.25, base_cfg.matrix_mode).side.abs();
    let res1 = dsp_wide.process_block(&mut l1, &mut r1);
    assert!(res1.is_ok());
    let out_side = encode_mid_side(l1[32], r1[32], base_cfg.matrix_mode)
        .side
        .abs();
    assert!((out_side - in_side * 2.0).abs() < 1.0e-4);
}

#[test]
fn test_correlation_estimator_mono_vs_antiphase() {
    let cfg = MidSideMonoMakerConfig {
        mono_blend: 0.0,
        dynamic_enabled: false,
        limiter_enabled: false,
        correlation_window_ms: 20.0,
        ..MidSideMonoMakerConfig::default()
    };
    let Ok(mut dsp) = MidSideEllipticMonoMaker::new(cfg) else {
        assert!(false);
        return;
    };
    let mut l = [0.0f32; 2048];
    let mut r = [0.0f32; 2048];
    fill_sine(&mut l, 300.0, 48_000.0, 0.5, 0.0);
    fill_sine(&mut r, 300.0, 48_000.0, 0.5, 0.0);
    let Ok(rep_mono) = dsp.process_block(&mut l, &mut r) else {
        assert!(false);
        return;
    };
    assert!(rep_mono.correlation > 0.95);

    dsp.reset();
    fill_sine(&mut l, 300.0, 48_000.0, 0.5, 0.0);
    fill_sine(&mut r, 300.0, 48_000.0, -0.5, 0.0);
    let Ok(rep_anti) = dsp.process_block(&mut l, &mut r) else {
        assert!(false);
        return;
    };
    assert!(rep_anti.correlation < -0.95);
}

#[test]
fn test_dynamic_ms_trim_and_soft_limiter() {
    let cfg = MidSideMonoMakerConfig {
        dynamic_enabled: true,
        dynamic_shape: DynamicFilterShape::Peak,
        dynamic_target_hz: 2_000.0,
        dynamic_threshold_db: -24.0,
        dynamic_ratio: 4.0,
        dynamic_max_trim_db: 6.0,
        attack_ms: 2.0,
        release_ms: 40.0,
        limiter_enabled: true,
        limiter_ceiling_db: -1.0,
        limiter_drive_db: 9.0,
        ..MidSideMonoMakerConfig::default()
    };
    let Ok(mut dsp) = MidSideEllipticMonoMaker::new(cfg) else {
        assert!(false);
        return;
    };
    let mut l = [0.0f32; 2048];
    let mut r = [0.0f32; 2048];
    fill_sine(&mut l, 2_000.0, 48_000.0, 0.9, 0.0);
    fill_sine(&mut r, 2_000.0, 48_000.0, -0.9, 0.0);
    let Ok(rep) = dsp.process_block(&mut l, &mut r) else {
        assert!(false);
        return;
    };
    assert!(rep.dynamic_side_trim_db < -0.5);
    assert!(rep.limiter_engaged);
    let ceil_lin = db_to_linear_f64(-1.0) as f32;
    assert!(rep.peak_output_linear <= ceil_lin + 1.0e-4);
}

#[test]
fn test_nan_inf_denormal_sanitization_and_reset() {
    let cfg = MidSideMonoMakerConfig::default();
    let Ok(mut dsp) = MidSideEllipticMonoMaker::new(cfg) else {
        assert!(false);
        return;
    };
    let mut l = [f32::NAN, f32::INFINITY, 1.0e-30, 0.25];
    let mut r = [f32::NEG_INFINITY, f32::NAN, -1.0e-30, -0.25];
    let Ok(rep) = dsp.process_block(&mut l, &mut r) else {
        assert!(false);
        return;
    };
    assert!(rep.sanitized_samples >= 6);
    for i in 0..4 {
        assert!(l[i].is_finite());
        assert!(r[i].is_finite());
    }
    dsp.reset();
    assert_eq!(dsp.sanitized_samples(), 0);
    assert_eq!(dsp.correlation(), 0.0);
    assert_eq!(dsp.dynamic_side_trim_db(), 0.0);
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let bad_sr = MidSideMonoMakerConfig {
        sample_rate: 1_000.0,
        ..MidSideMonoMakerConfig::default()
    };
    assert_eq!(
        MidSideEllipticMonoMaker::new(bad_sr).err(),
        Some(MonoMakerError::InvalidSampleRate)
    );
    assert!(
        MonoMakerError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let bad_fc = MidSideMonoMakerConfig {
        cutoff_hz: 500.0,
        ..MidSideMonoMakerConfig::default()
    };
    assert_eq!(
        MidSideEllipticMonoMaker::new(bad_fc).err(),
        Some(MonoMakerError::InvalidCutoffHz)
    );
    assert!(
        MonoMakerError::InvalidCutoffHz
            .message()
            .contains("截止频率")
    );

    let bad_width = MidSideMonoMakerConfig {
        width_percent: 250.0,
        ..MidSideMonoMakerConfig::default()
    };
    assert_eq!(
        MidSideEllipticMonoMaker::new(bad_width).err(),
        Some(MonoMakerError::InvalidWidthPercent)
    );
    assert!(
        MonoMakerError::InvalidWidthPercent
            .message()
            .contains("立体声宽度")
    );

    let bad_blend = MidSideMonoMakerConfig {
        mono_blend: 1.5,
        ..MidSideMonoMakerConfig::default()
    };
    assert_eq!(
        MidSideEllipticMonoMaker::new(bad_blend).err(),
        Some(MonoMakerError::InvalidMonoBlend)
    );
    assert!(
        MonoMakerError::BufferLengthMismatch
            .message()
            .contains("缓冲区")
    );
    assert!(MonoMakerError::EmptyBuffer.message().contains("为空"));
}
