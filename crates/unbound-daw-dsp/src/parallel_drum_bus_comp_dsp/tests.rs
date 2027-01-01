use super::{DetectorMode, DrumBusCompConfig, DrumBusCompError, ParallelDrumBusComp};

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = DrumBusCompConfig::default();
    cfg.sample_rate = 1000.0;
    assert_eq!(cfg.validate(), Err(DrumBusCompError::InvalidSampleRate));
    assert!(
        DrumBusCompError::InvalidSampleRate
            .as_str()
            .contains("采样率")
    );

    let mut cfg = DrumBusCompConfig::default();
    cfg.sidechain_hpf_hz = 30_000.0;
    assert_eq!(cfg.validate(), Err(DrumBusCompError::InvalidSidechainFreq));

    let mut cfg = DrumBusCompConfig::default();
    cfg.threshold_db = 2.0;
    assert_eq!(cfg.validate(), Err(DrumBusCompError::InvalidThreshold));

    let mut cfg = DrumBusCompConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(DrumBusCompError::InvalidRatio));

    let mut cfg = DrumBusCompConfig::default();
    cfg.dry_wet_mix = 1.5;
    assert_eq!(cfg.validate(), Err(DrumBusCompError::InvalidDryWetMix));
    assert!(DrumBusCompError::InvalidDryWetMix.as_str().contains("干湿"));

    let mut cfg = DrumBusCompConfig::default();
    cfg.makeup_gain_db = f64::NAN;
    assert_eq!(cfg.validate(), Err(DrumBusCompError::InvalidMakeupGain));
}

#[test]
fn bypass_and_dry_mix_preserve_signal() {
    let mut cfg = DrumBusCompConfig::default();
    cfg.bypass = true;
    let Ok(mut comp) = ParallelDrumBusComp::new(cfg) else {
        return assert!(false);
    };
    let (l, r) = comp.process_sample(0.4, -0.35);
    assert!((l - 0.4).abs() < 1.0e-12);
    assert!((r + 0.35).abs() < 1.0e-12);
    assert_eq!(comp.telemetry().gain_reduction_left_db, 0.0);

    let mut cfg_dry = DrumBusCompConfig::default();
    cfg_dry.dry_wet_mix = 0.0;
    cfg_dry.soft_clip_enabled = false;
    let Ok(mut comp_dry) = ParallelDrumBusComp::new(cfg_dry) else {
        return assert!(false);
    };
    let (dl, dr) = comp_dry.process_sample(0.25, -0.5);
    assert!((dl - 0.25).abs() < 1.0e-12);
    assert!((dr + 0.5).abs() < 1.0e-12);
}

#[test]
fn sidechain_hpf_reduces_low_freq_pumping() {
    let sr = 48_000.0;
    let mut cfg_no_hpf = DrumBusCompConfig::default();
    cfg_no_hpf.sample_rate = sr;
    cfg_no_hpf.sidechain_hpf_enabled = false;
    cfg_no_hpf.threshold_db = -20.0;
    cfg_no_hpf.ratio = 8.0;
    cfg_no_hpf.dry_wet_mix = 1.0;
    cfg_no_hpf.makeup_gain_db = 0.0;
    cfg_no_hpf.soft_clip_enabled = false;

    let mut cfg_with_hpf = cfg_no_hpf;
    cfg_with_hpf.sidechain_hpf_enabled = true;
    cfg_with_hpf.sidechain_hpf_hz = 160.0;

    let Ok(mut no_hpf) = ParallelDrumBusComp::new(cfg_no_hpf) else {
        return assert!(false);
    };
    let Ok(mut with_hpf) = ParallelDrumBusComp::new(cfg_with_hpf) else {
        return assert!(false);
    };

    let freq = 45.0;
    let mut gr_no_hpf = 0.0_f64;
    let mut gr_with_hpf = 0.0_f64;
    for i in 0..4800 {
        let t = (i as f64) / sr;
        let sample = 0.8 * (2.0 * core::f64::consts::PI * freq * t).sin();
        let _ = no_hpf.process_sample(sample, sample);
        let _ = with_hpf.process_sample(sample, sample);
        gr_no_hpf = gr_no_hpf.min(no_hpf.telemetry().gain_reduction_left_db);
        gr_with_hpf = gr_with_hpf.min(with_hpf.telemetry().gain_reduction_left_db);
    }

    assert!(gr_no_hpf < -6.0);
    assert!(gr_with_hpf > gr_no_hpf + 3.0);
}

#[test]
fn hybrid_detector_sits_between_rms_and_peak() {
    let mut base = DrumBusCompConfig::default();
    base.sidechain_hpf_enabled = false;
    base.threshold_db = -24.0;
    base.ratio = 8.0;
    base.attack_ms = 0.5;
    base.release_ms = 80.0;
    base.rms_window_ms = 20.0;
    base.hybrid_peak_weight = 0.5;
    base.dry_wet_mix = 1.0;
    base.makeup_gain_db = 0.0;
    base.soft_clip_enabled = false;

    let mut cfg_peak = base;
    cfg_peak.detector_mode = DetectorMode::Peak;
    let mut cfg_rms = base;
    cfg_rms.detector_mode = DetectorMode::Rms;
    let mut cfg_hybrid = base;
    cfg_hybrid.detector_mode = DetectorMode::Hybrid;

    let Ok(mut peak_comp) = ParallelDrumBusComp::new(cfg_peak) else {
        return assert!(false);
    };
    let Ok(mut rms_comp) = ParallelDrumBusComp::new(cfg_rms) else {
        return assert!(false);
    };
    let Ok(mut hybrid_comp) = ParallelDrumBusComp::new(cfg_hybrid) else {
        return assert!(false);
    };

    for i in 0..200 {
        let s = if i % 40 < 3 { 0.9 } else { 0.05 };
        let _ = peak_comp.process_sample(s, s);
        let _ = rms_comp.process_sample(s, s);
        let _ = hybrid_comp.process_sample(s, s);
    }

    let gr_peak = peak_comp.telemetry().gain_reduction_left_db;
    let gr_rms = rms_comp.telemetry().gain_reduction_left_db;
    let gr_hybrid = hybrid_comp.telemetry().gain_reduction_left_db;

    assert!(gr_peak < gr_hybrid);
    assert!(gr_hybrid < gr_rms);
}

#[test]
fn sanitizes_nan_inf_and_denormals() {
    let Ok(mut comp) = ParallelDrumBusComp::new(DrumBusCompConfig::default()) else {
        return assert!(false);
    };
    let inputs = [
        (f64::NAN, 0.2),
        (f64::INFINITY, f64::NEG_INFINITY),
        (1.0e-30, -1.0e-30),
        (0.0, 0.0),
    ];
    for (l, r) in inputs {
        let (ol, or) = comp.process_sample(l, r);
        assert!(ol.is_finite());
        assert!(or.is_finite());
    }
    assert!(comp.telemetry().sanitized_samples >= 4);
}

#[test]
fn parallel_mix_and_block_length_checks() {
    let mut cfg = DrumBusCompConfig::default();
    cfg.smooth_ms = 0.0;
    cfg.dry_wet_mix = 0.5;
    cfg.makeup_gain_db = 6.0;
    cfg.soft_clip_enabled = true;
    cfg.ceiling_db = -0.3;

    let Ok(mut comp) = ParallelDrumBusComp::new(cfg) else {
        return assert!(false);
    };

    let in_l = [0.2_f32; 32];
    let in_r = [0.2_f32; 32];
    let mut out_l = [0.0_f32; 32];
    let mut out_r = [0.0_f32; 32];

    let ok = comp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert_eq!(ok, Ok(()));
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));

    let short = [0.0_f32; 16];
    let err = comp.process_stereo_block(&in_l, &short, &mut out_l, &mut out_r);
    assert_eq!(err, Err(DrumBusCompError::BufferLengthMismatch));
}

#[test]
fn presets_and_reset_work() {
    let punchy = DrumBusCompConfig::preset_punchy(48_000.0);
    let smash = DrumBusCompConfig::preset_smash(48_000.0);
    let glue = DrumBusCompConfig::preset_glue(48_000.0);
    assert_eq!(punchy.validate(), Ok(()));
    assert_eq!(smash.validate(), Ok(()));
    assert_eq!(glue.validate(), Ok(()));

    let Ok(mut comp) = ParallelDrumBusComp::new(smash) else {
        return assert!(false);
    };
    for _ in 0..500 {
        let _ = comp.process_sample(0.7, -0.7);
    }
    assert!(comp.telemetry().gain_reduction_left_db < -1.0);
    comp.reset();
    assert_eq!(comp.telemetry().gain_reduction_left_db, 0.0);
    assert_eq!(comp.telemetry().sanitized_samples, 0);
}
