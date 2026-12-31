use super::{
    FdnConfig, FdnError, FdnMatrixKind, FdnPreset, FdnReverbMatrix, apply_matrix,
    compute_line_gains, matrix_is_orthonormal,
};

#[test]
fn matrices_are_orthonormal_and_energy_preserving() {
    assert!(matrix_is_orthonormal(FdnMatrixKind::Hadamard4x4, 1.0e-6));
    assert!(matrix_is_orthonormal(FdnMatrixKind::Householder4x4, 1.0e-6));

    let v = [0.4_f32, -0.7, 0.25, 0.9];
    let energy_in: f32 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2] + v[3] * v[3];

    let h_out = apply_matrix(FdnMatrixKind::Hadamard4x4, v);
    let h_energy: f32 =
        h_out[0] * h_out[0] + h_out[1] * h_out[1] + h_out[2] * h_out[2] + h_out[3] * h_out[3];
    assert!((h_energy - energy_in).abs() < 1.0e-5);

    let hh_out = apply_matrix(FdnMatrixKind::Householder4x4, v);
    let hh_energy: f32 = hh_out[0] * hh_out[0]
        + hh_out[1] * hh_out[1]
        + hh_out[2] * hh_out[2]
        + hh_out[3] * hh_out[3];
    assert!((hh_energy - energy_in).abs() < 1.0e-5);
}

#[test]
fn line_gains_decrease_with_longer_delay_and_shorter_rt60() {
    let delays = [500, 1000, 1500, 2000];
    let short_gains = compute_line_gains(48_000.0, 0.5, delays);
    let long_gains = compute_line_gains(48_000.0, 2.5, delays);

    assert!(short_gains[0] > short_gains[1]);
    assert!(short_gains[1] > short_gains[2]);
    assert!(short_gains[2] > short_gains[3]);
    assert!(long_gains[0] > short_gains[0]);
    assert!(long_gains[3] < 1.0);
    assert!(long_gains[3] > 0.0);
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = FdnConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = FdnReverbMatrix::new(cfg).err();
    assert_eq!(err, Some(FdnError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message().contains("采样率无效"));
    }

    let mut cfg = FdnConfig::default();
    cfg.rt60_sec = 0.01;
    let err = FdnReverbMatrix::new(cfg).err();
    assert_eq!(err, Some(FdnError::InvalidRt60));
    if let Some(e) = err {
        assert!(e.message().contains("混响衰减时间无效"));
    }

    let mut cfg = FdnConfig::default();
    cfg.damping = 1.0;
    let err = FdnReverbMatrix::new(cfg).err();
    assert_eq!(err, Some(FdnError::InvalidDamping));
    if let Some(e) = err {
        assert!(e.message().contains("高频阻尼参数无效"));
    }

    let mut cfg = FdnConfig::default();
    cfg.wet_mix = 1.5;
    let err = FdnReverbMatrix::new(cfg).err();
    assert_eq!(err, Some(FdnError::InvalidMix));
    if let Some(e) = err {
        assert!(e.message().contains("干湿比参数无效"));
    }

    let mut cfg = FdnConfig::default();
    cfg.delay_samples[2] = 4;
    let err = FdnReverbMatrix::new(cfg).err();
    assert_eq!(err, Some(FdnError::InvalidDelayLength));
    if let Some(e) = err {
        assert!(e.message().contains("延迟线长度无效"));
    }
}

#[test]
fn presets_are_valid_across_sample_rates() {
    let presets = [
        FdnPreset::Room,
        FdnPreset::Plate,
        FdnPreset::Hall,
        FdnPreset::Chamber,
    ];
    let rates = [44_100.0_f32, 48_000.0, 96_000.0];
    let mut p_idx = 0;
    while p_idx < presets.len() {
        let mut r_idx = 0;
        while r_idx < rates.len() {
            let cfg = FdnConfig::from_preset(presets[p_idx], rates[r_idx]);
            assert!(cfg.is_ok());
            r_idx += 1;
        }
        p_idx += 1;
    }
}

#[test]
fn impulse_response_decays_and_reset_clears_state() {
    let cfg = FdnConfig {
        sample_rate_hz: 48_000.0,
        rt60_sec: 0.4,
        damping: 0.25,
        wet_mix: 1.0,
        dry_mix: 0.0,
        delay_samples: [113, 151, 193, 241],
        matrix_kind: FdnMatrixKind::Hadamard4x4,
    };
    let created = FdnReverbMatrix::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut reverb) = created {
        let _ = reverb.process_sample(1.0, -0.5);
        let initial_energy = reverb.total_energy();
        assert!(initial_energy > 0.0);

        let mut i = 0;
        while i < 8_000 {
            let (yl, yr) = reverb.process_sample(0.0, 0.0);
            assert!(yl.is_finite());
            assert!(yr.is_finite());
            i += 1;
        }
        let mid_energy = reverb.total_energy();
        assert!(mid_energy < initial_energy);

        i = 0;
        while i < 16_000 {
            let _ = reverb.process_sample(0.0, 0.0);
            i += 1;
        }
        let late_energy = reverb.total_energy();
        assert!(late_energy < mid_energy);

        reverb.reset();
        assert_eq!(reverb.total_energy(), 0.0);
        let (zl, zr) = reverb.process_sample(0.0, 0.0);
        assert_eq!(zl, 0.0);
        assert_eq!(zr, 0.0);
    }
}

#[test]
fn process_block_checks_length_and_finiteness() {
    let mut reverb = FdnReverbMatrix::with_default_48k();
    let in_l = [0.25_f32; 8];
    let in_r = [-0.25_f32; 7];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];

    let err = reverb
        .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
        .err();
    assert_eq!(err, Some(FdnError::BufferLengthMismatch));
    if let Some(e) = err {
        assert!(e.message().contains("缓冲长度不匹配"));
    }

    let bad_l = [f32::NAN; 8];
    let good_r = [0.0_f32; 8];
    let err = reverb
        .process_block(&bad_l, &good_r, &mut out_l, &mut out_r)
        .err();
    assert_eq!(err, Some(FdnError::NonFiniteSample));
    if let Some(e) = err {
        assert!(e.message().contains("非有限音频采样值"));
    }
}

#[test]
fn dry_only_passthrough_and_set_config() {
    let mut cfg = FdnConfig::default();
    cfg.dry_mix = 1.0;
    cfg.wet_mix = 0.0;
    let created = FdnReverbMatrix::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut reverb) = created {
        let (yl, yr) = reverb.process_sample(0.3, -0.6);
        assert!((yl - 0.3).abs() < 1.0e-6);
        assert!((yr + 0.6).abs() < 1.0e-6);

        let mut next_cfg = cfg;
        next_cfg.rt60_sec = 3.0;
        let updated = reverb.set_config(next_cfg);
        assert!(updated.is_ok());
        assert_eq!(reverb.config().rt60_sec, 3.0);
    }
}
