use super::{OpticalLa2aCompressor, OptoConfig, OptoError, OptoMode, db_to_lin, lin_to_db};

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = OptoConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(OptoError::InvalidSampleRate));
    assert!(OptoError::InvalidSampleRate.as_str().contains("采样率"));

    cfg = OptoConfig::default();
    cfg.peak_reduction = 120.0;
    assert_eq!(cfg.validate(), Err(OptoError::InvalidPeakReduction));

    cfg = OptoConfig::default();
    cfg.gain_db = 45.0;
    assert_eq!(cfg.validate(), Err(OptoError::InvalidGainDb));

    cfg = OptoConfig::default();
    cfg.r37_emphasis = -0.1;
    assert_eq!(cfg.validate(), Err(OptoError::InvalidR37Emphasis));

    cfg = OptoConfig::default();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(OptoError::InvalidMix));

    cfg = OptoConfig::default();
    cfg.output_drive = f32::NAN;
    assert_eq!(cfg.validate(), Err(OptoError::InvalidOutputDrive));
}

#[test]
fn db_lin_roundtrip_accuracy() {
    let levels = [-48.0_f32, -24.0, -6.0, 0.0, 6.0, 18.0];
    for db in levels {
        let lin = db_to_lin(db);
        let back = lin_to_db(lin);
        assert!((back - db).abs() < 0.01);
    }
    assert_eq!(lin_to_db(0.0), -240.0);
}

#[test]
fn bypass_passes_signal_unchanged() {
    let cfg = OptoConfig {
        bypass: true,
        peak_reduction: 90.0,
        gain_db: 12.0,
        ..OptoConfig::default()
    };
    let Ok(mut comp) = OpticalLa2aCompressor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(out) = comp.process_mono_sample(0.42) else {
        assert!(false);
        return;
    };
    assert!((out - 0.42).abs() < 1.0e-6);
    assert_eq!(comp.meter().gr_db, 0.0);
}

#[test]
fn non_finite_input_returns_chinese_error() {
    let Ok(mut comp) = OpticalLa2aCompressor::new(OptoConfig::default()) else {
        assert!(false);
        return;
    };
    let err = comp.process_mono_sample(f32::INFINITY);
    assert_eq!(err, Err(OptoError::NonFiniteSample));
    assert!(OptoError::NonFiniteSample.as_str().contains("非有限"));
}

#[test]
fn limit_mode_reduces_more_than_compress_mode() {
    let base = OptoConfig {
        sample_rate_hz: 48_000.0,
        peak_reduction: 75.0,
        gain_db: 0.0,
        r37_emphasis: 0.0,
        mix: 1.0,
        output_drive: 0.0,
        ..OptoConfig::default()
    };
    let Ok(mut compress) = OpticalLa2aCompressor::new(OptoConfig {
        mode: OptoMode::Compress,
        ..base
    }) else {
        assert!(false);
        return;
    };
    let Ok(mut limit) = OpticalLa2aCompressor::new(OptoConfig {
        mode: OptoMode::Limit,
        ..base
    }) else {
        assert!(false);
        return;
    };

    let mut i = 0;
    while i < 4_800 {
        let s = if i % 2 == 0 { 0.85 } else { -0.85 };
        assert!(compress.process_mono_sample(s).is_ok());
        assert!(limit.process_mono_sample(s).is_ok());
        i += 1;
    }

    assert!(limit.meter().gr_db > compress.meter().gr_db);
    assert!(limit.meter().gr_db > 5.0);
}

#[test]
fn t4_dual_stage_release_exhibits_memory_tail() {
    let cfg = OptoConfig {
        sample_rate_hz: 48_000.0,
        mode: OptoMode::Compress,
        peak_reduction: 85.0,
        gain_db: 0.0,
        r37_emphasis: 0.0,
        mix: 1.0,
        output_drive: 0.0,
        ..OptoConfig::default()
    };
    let Ok(mut short_burst) = OpticalLa2aCompressor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut long_hold) = OpticalLa2aCompressor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut i = 0;
    while i < 1_200 {
        assert!(short_burst.process_mono_sample(0.9).is_ok());
        i += 1;
    }
    let mut j = 0;
    while j < 48_000 {
        assert!(long_hold.process_mono_sample(0.9).is_ok());
        j += 1;
    }

    let short_mem = short_burst.meter().memory_charge;
    let long_mem = long_hold.meter().memory_charge;
    assert!(long_mem > short_mem + 0.25);

    let mut k = 0;
    while k < 9_600 {
        assert!(short_burst.process_mono_sample(0.0).is_ok());
        assert!(long_hold.process_mono_sample(0.0).is_ok());
        k += 1;
    }

    assert!(long_hold.meter().gr_db > short_burst.meter().gr_db);
    assert!(long_hold.meter().slow_stage > short_burst.meter().slow_stage);
    assert!(
        long_hold.meter().photocell_resistance_norm < short_burst.meter().photocell_resistance_norm
    );
}

#[test]
fn stereo_link_matches_left_and_right_attenuation() {
    let cfg = OptoConfig {
        sample_rate_hz: 48_000.0,
        peak_reduction: 70.0,
        gain_db: 0.0,
        r37_emphasis: 0.0,
        mix: 1.0,
        output_drive: 0.0,
        stereo_link: true,
        ..OptoConfig::default()
    };
    let Ok(mut comp) = OpticalLa2aCompressor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut out_l = 0.0_f32;
    let mut out_r = 0.0_f32;
    let mut i = 0;
    while i < 2_400 {
        let Ok((l, r)) = comp.process_stereo_sample(0.9, 0.3) else {
            assert!(false);
            return;
        };
        out_l = l;
        out_r = r;
        i += 1;
    }
    let ratio = out_l / out_r;
    assert!((ratio - 3.0).abs() < 0.05);
}

#[test]
fn stereo_block_rejects_mismatched_lengths() {
    let Ok(mut comp) = OpticalLa2aCompressor::new(OptoConfig::default()) else {
        assert!(false);
        return;
    };
    let mut left = [0.1_f32; 8];
    let mut right = [0.1_f32; 7];
    assert_eq!(
        comp.process_stereo_block(&mut left, &mut right),
        Err(OptoError::InvalidBlockLength)
    );
}

#[test]
fn reset_clears_photocell_and_meter_state() {
    let Ok(mut comp) = OpticalLa2aCompressor::new(OptoConfig {
        peak_reduction: 80.0,
        ..OptoConfig::default()
    }) else {
        assert!(false);
        return;
    };
    let mut i = 0;
    while i < 4_800 {
        assert!(comp.process_mono_sample(0.8).is_ok());
        i += 1;
    }
    assert!(comp.meter().gr_db > 1.0);
    comp.reset();
    let m = comp.meter();
    assert_eq!(m.gr_db, 0.0);
    assert_eq!(m.fast_stage, 0.0);
    assert_eq!(m.slow_stage, 0.0);
    assert_eq!(m.memory_charge, 0.0);
    assert_eq!(m.photocell_resistance_norm, 1.0);
}
