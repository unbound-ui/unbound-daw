use super::*;

fn rms_energy(buf: &[f64]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut idx = 0;
    while idx < buf.len() {
        sum += buf[idx] * buf[idx];
        idx += 1;
    }
    sum / (buf.len() as f64)
}

fn fill_sine(buf: &mut [f64], freq_hz: f64, sample_rate: f64, amp: f64) {
    let mut idx = 0;
    while idx < buf.len() {
        let phase = TWO_PI_F64 * freq_hz * (idx as f64) / sample_rate;
        let (s, _) = sin_cos_f64(phase);
        buf[idx] = amp * s;
        idx += 1;
    }
}

fn fill_dual_sine(
    buf: &mut [f64],
    low_hz: f64,
    low_amp: f64,
    high_hz: f64,
    high_amp: f64,
    sample_rate: f64,
) {
    let mut idx = 0;
    while idx < buf.len() {
        let t = (idx as f64) / sample_rate;
        let (s_lo, _) = sin_cos_f64(TWO_PI_F64 * low_hz * t);
        let (s_hi, _) = sin_cos_f64(TWO_PI_F64 * high_hz * t);
        buf[idx] = low_amp * s_lo + high_amp * s_hi;
        idx += 1;
    }
}

#[test]
fn test_math_helpers_accuracy() {
    let s2 = SplitBandDeEsser::approx_sqrt(2.0);
    assert!(abs_f64(s2 - SQRT_2_F64) < 1.0e-12);
    assert_eq!(SplitBandDeEsser::approx_sqrt(0.0), 0.0);
    assert_eq!(SplitBandDeEsser::approx_sqrt(-5.0), 0.0);

    let (sn0, cs0) = SplitBandDeEsser::approx_sin_cos(0.0);
    assert!(abs_f64(sn0) < 1.0e-12);
    assert!(abs_f64(cs0 - 1.0) < 1.0e-12);

    let (sn_p, cs_p) = SplitBandDeEsser::approx_sin_cos(HALF_PI_F64);
    assert!(abs_f64(sn_p - 1.0) < 1.0e-10);
    assert!(abs_f64(cs_p) < 1.0e-10);

    assert!(abs_f64(SplitBandDeEsser::approx_db_to_linear(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(SplitBandDeEsser::approx_db_to_linear(-6.0) - 0.501_187_233_6) < 1.0e-6);
    assert!(abs_f64(SplitBandDeEsser::approx_db_to_linear(-20.0) - 0.1) < 1.0e-9);
    assert!(abs_f64(SplitBandDeEsser::approx_energy_to_db(0.01) + 20.0) < 1.0e-9);
    assert_eq!(SplitBandDeEsser::approx_energy_to_db(0.0), LEVEL_DB_FLOOR);
    assert!(SplitBandDeEsser::is_biquad_unity_helper_ok());
}

#[test]
fn test_config_validation_and_zh_errors() {
    let base = DeEsserConfig::default();
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate = 4_000.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidSampleRate));
    assert!(!DeEsserError::InvalidSampleRate.message_zh().is_empty());

    let mut bad = base;
    bad.detector_freq_hz = 1_500.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidDetectorFrequency));

    let mut bad = base;
    bad.sample_rate = 16_000.0;
    bad.detector_freq_hz = 7_500.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidDetectorFrequency));

    let mut bad = base;
    bad.detector_q = 0.1;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidDetectorQ));

    let mut bad = base;
    bad.split_freq_hz = 500.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidSplitFrequency));

    let mut bad = base;
    bad.relative_threshold_db = -30.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidRelativeThreshold));

    let mut bad = base;
    bad.max_reduction_db = 30.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidMaxReduction));

    let mut bad = base;
    bad.ratio = 0.5;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidRatio));

    let mut bad = base;
    bad.attack_ms = 0.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidAttackMs));

    let mut bad = base;
    bad.release_ms = 600.0;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidReleaseMs));

    let mut bad = base;
    bad.energy_window_ms = 0.2;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidEnergyWindowMs));

    let mut bad = base;
    bad.mix = 1.5;
    assert_eq!(bad.validate(), Err(DeEsserError::InvalidMix));

    assert_eq!(AttenuationMode::Wideband.label_zh(), "宽带衰减");
    assert_eq!(AttenuationMode::SplitBand.label_zh(), "分频段衰减");
    assert_eq!(SidechainListenMode::Normal.label_zh(), "正常输出");
    assert_eq!(SidechainListenMode::Sidechain.label_zh(), "监听侧链");
    assert_eq!(SidechainListenMode::Delta.label_zh(), "监听差值");
}

#[test]
fn test_relative_threshold_and_max_reduction_clamp() {
    assert_eq!(
        SplitBandDeEsser::compute_relative_ratio_db(0.5, 0.0),
        LEVEL_DB_FLOOR
    );
    let ratio_0db = SplitBandDeEsser::compute_relative_ratio_db(0.5, 0.5);
    assert!(abs_f64(ratio_0db) < 1.0e-9);

    let ratio_neg10 = SplitBandDeEsser::compute_relative_ratio_db(0.05, 0.5);
    assert!(abs_f64(ratio_neg10 + 10.0) < 1.0e-8);

    let (gr_none, clamped_none) =
        SplitBandDeEsser::compute_target_reduction_db(-8.0, -6.0, 4.0, 10.0);
    assert_eq!(gr_none, 0.0);
    assert!(!clamped_none);

    let (gr_mid, clamped_mid) = SplitBandDeEsser::compute_target_reduction_db(0.0, -6.0, 4.0, 10.0);
    assert!(abs_f64(gr_mid - 4.5) < 1.0e-9);
    assert!(!clamped_mid);

    let (gr_cap, clamped_cap) =
        SplitBandDeEsser::compute_target_reduction_db(10.0, -14.0, 20.0, 6.0);
    assert_eq!(gr_cap, 6.0);
    assert!(clamped_cap);
}

#[test]
fn test_vowel_immunity_vs_sibilance_attenuation() {
    let cfg = DeEsserConfig {
        sample_rate: 48_000.0,
        detector_freq_hz: 6_500.0,
        detector_q: 2.2,
        split_freq_hz: 4_200.0,
        relative_threshold_db: -6.0,
        max_reduction_db: 12.0,
        ratio: 6.0,
        attack_ms: 0.5,
        release_ms: 40.0,
        energy_window_ms: 6.0,
        mix: 1.0,
        mode: AttenuationMode::SplitBand,
        listen: SidechainListenMode::Normal,
        bypassed: false,
    };

    let Ok(mut ds_vowel) = SplitBandDeEsser::new(cfg) else {
        assert!(false);
        return;
    };
    let mut vowel = [0.0f64; 2400];
    fill_sine(&mut vowel, 300.0, 48_000.0, 0.5);
    let vowel_in_energy = rms_energy(&vowel[1200..]);
    let t_vowel = ds_vowel.process_mono_block(&mut vowel);
    let vowel_out_energy = rms_energy(&vowel[1200..]);
    assert!(!t_vowel.sibilance_detected);
    assert!(t_vowel.active_reduction_db < 0.01);
    assert!(vowel_out_energy > vowel_in_energy * 0.98);

    let Ok(mut ds_sib) = SplitBandDeEsser::new(cfg) else {
        assert!(false);
        return;
    };
    let mut sib = [0.0f64; 2400];
    fill_sine(&mut sib, 6_500.0, 48_000.0, 0.5);
    let sib_in_energy = rms_energy(&sib[1200..]);
    let t_sib = ds_sib.process_mono_block(&mut sib);
    let sib_out_energy = rms_energy(&sib[1200..]);
    assert!(t_sib.sibilance_detected);
    assert!(t_sib.active_reduction_db > 3.5);
    assert!(sib_out_energy < sib_in_energy * 0.45);
}

#[test]
fn test_relative_threshold_volume_invariance() {
    let cfg = DeEsserConfig {
        sample_rate: 48_000.0,
        detector_freq_hz: 6_500.0,
        detector_q: 2.0,
        split_freq_hz: 4_000.0,
        relative_threshold_db: -6.0,
        max_reduction_db: 12.0,
        ratio: 4.0,
        attack_ms: 0.5,
        release_ms: 30.0,
        energy_window_ms: 5.0,
        mix: 1.0,
        mode: AttenuationMode::Wideband,
        listen: SidechainListenMode::Normal,
        bypassed: false,
    };

    let Ok(mut ds_loud) = SplitBandDeEsser::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut ds_quiet) = SplitBandDeEsser::new(cfg) else {
        assert!(false);
        return;
    };

    let mut loud = [0.0f64; 2400];
    let mut quiet = [0.0f64; 2400];
    fill_sine(&mut loud, 6_500.0, 48_000.0, 0.8);
    fill_sine(&mut quiet, 6_500.0, 48_000.0, 0.05);

    let t_loud = ds_loud.process_mono_block(&mut loud);
    let t_quiet = ds_quiet.process_mono_block(&mut quiet);

    assert!(t_loud.sibilance_detected);
    assert!(t_quiet.sibilance_detected);
    assert!(abs_f64(t_loud.active_reduction_db - t_quiet.active_reduction_db) < 0.05);
}

#[test]
fn test_split_band_preserves_lows_vs_wideband() {
    let mut cfg_split = DeEsserConfig::default_vocal_48k();
    cfg_split.relative_threshold_db = -10.0;
    cfg_split.ratio = 10.0;
    cfg_split.max_reduction_db = 12.0;
    cfg_split.attack_ms = 0.4;
    cfg_split.energy_window_ms = 5.0;
    cfg_split.mode = AttenuationMode::SplitBand;

    let mut cfg_wide = cfg_split;
    cfg_wide.mode = AttenuationMode::Wideband;

    let Ok(mut ds_split) = SplitBandDeEsser::new(cfg_split) else {
        assert!(false);
        return;
    };
    let Ok(mut ds_wide) = SplitBandDeEsser::new(cfg_wide) else {
        assert!(false);
        return;
    };

    let mut buf_split = [0.0f64; 3200];
    let mut buf_wide = [0.0f64; 3200];
    fill_dual_sine(&mut buf_split, 250.0, 0.3, 6_500.0, 0.5, 48_000.0);
    fill_dual_sine(&mut buf_wide, 250.0, 0.3, 6_500.0, 0.5, 48_000.0);

    let t_split = ds_split.process_mono_block(&mut buf_split);
    let t_wide = ds_wide.process_mono_block(&mut buf_wide);

    assert!(t_split.active_reduction_db > 5.0);
    assert!(t_wide.active_reduction_db > 5.0);

    let e_split = rms_energy(&buf_split[2000..]);
    let e_wide = rms_energy(&buf_wide[2000..]);
    assert!(e_split > e_wide * 1.4);
}

#[test]
fn test_max_reduction_depth_clamp_runtime() {
    let cfg = DeEsserConfig {
        sample_rate: 48_000.0,
        detector_freq_hz: 6_500.0,
        detector_q: 2.0,
        split_freq_hz: 4_000.0,
        relative_threshold_db: -20.0,
        max_reduction_db: 4.5,
        ratio: 20.0,
        attack_ms: 0.2,
        release_ms: 30.0,
        energy_window_ms: 4.0,
        mix: 1.0,
        mode: AttenuationMode::Wideband,
        listen: SidechainListenMode::Normal,
        bypassed: false,
    };

    let Ok(mut ds) = SplitBandDeEsser::new(cfg) else {
        assert!(false);
        return;
    };
    let mut buf = [0.0f64; 2400];
    fill_sine(&mut buf, 6_500.0, 48_000.0, 0.7);
    let t = ds.process_mono_block(&mut buf);
    assert!(t.reduction_clamped);
    assert!(t.clamped_frames > 100);
    assert!(t.active_reduction_db <= 4.5 + 1.0e-9);
    assert!(t.active_reduction_db > 4.2);
}

#[test]
fn test_listen_modes_bypass_and_stereo_block() {
    let mut cfg = DeEsserConfig::default_vocal_48k();
    cfg.bypassed = true;
    let Ok(mut ds) = SplitBandDeEsser::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left_f32 = [0.2f32, -0.3f32, 0.4f32];
    let mut right_f32 = [0.1f32, -0.2f32, 0.3f32];
    let orig_l = left_f32;
    let orig_r = right_f32;
    assert!(
        ds.process_stereo_block_f32(&mut left_f32, &mut right_f32)
            .is_ok()
    );
    assert_eq!(left_f32, orig_l);
    assert_eq!(right_f32, orig_r);

    let mut mismatch_l = [0.0f64; 2];
    let mut mismatch_r = [0.0f64; 3];
    assert_eq!(
        ds.process_stereo_block(&mut mismatch_l, &mut mismatch_r),
        Err(DeEsserError::BlockLengthMismatch)
    );
    let mut mismatch_l32 = [0.0f32; 2];
    let mut mismatch_r32 = [0.0f32; 1];
    assert_eq!(
        ds.process_stereo_block_f32(&mut mismatch_l32, &mut mismatch_r32),
        Err(DeEsserError::BlockLengthMismatch)
    );

    cfg.bypassed = false;
    cfg.listen = SidechainListenMode::Delta;
    cfg.relative_threshold_db = -12.0;
    cfg.ratio = 8.0;
    assert!(ds.update_config(cfg).is_ok());

    let mut l_delta = [0.0f64; 1800];
    let mut r_delta = [0.0f64; 1800];
    fill_sine(&mut l_delta, 6_500.0, 48_000.0, 0.5);
    fill_sine(&mut r_delta, 6_500.0, 48_000.0, 0.5);
    assert!(ds.process_stereo_block(&mut l_delta, &mut r_delta).is_ok());
    assert!(rms_energy(&l_delta[900..]) > 0.01);

    cfg.listen = SidechainListenMode::Sidechain;
    assert!(ds.update_config(cfg).is_ok());
    ds.reset();
    let mut l_sc = [0.0f64; 1200];
    let mut r_sc = [0.0f64; 1200];
    fill_sine(&mut l_sc, 6_500.0, 48_000.0, 0.5);
    fill_sine(&mut r_sc, 6_500.0, 48_000.0, 0.5);
    assert!(ds.process_stereo_block(&mut l_sc, &mut r_sc).is_ok());
    assert!(rms_energy(&l_sc[600..]) > 0.08);
}

#[test]
fn test_update_config_rate_change_and_nan_safety() {
    let cfg = DeEsserConfig::default_vocal_48k();
    let Ok(mut ds) = SplitBandDeEsser::new(cfg) else {
        assert!(false);
        return;
    };

    let (yl, yr) = ds.process_frame(f64::NAN, f64::INFINITY);
    assert!(yl.is_finite());
    assert!(yr.is_finite());
    assert_eq!(yl, 0.0);
    assert_eq!(yr, 0.0);
    assert_eq!(ds.telemetry().processed_frames, 1);

    let mut cfg_96k = cfg;
    cfg_96k.sample_rate = 96_000.0;
    assert!(ds.update_config(cfg_96k).is_ok());
    assert_eq!(ds.config().sample_rate, 96_000.0);
    assert_eq!(ds.telemetry().processed_frames, 0);

    let mut bad = cfg_96k;
    bad.detector_freq_hz = 20_000.0;
    assert_eq!(
        ds.update_config(bad),
        Err(DeEsserError::InvalidDetectorFrequency)
    );
    assert_eq!(ds.config().sample_rate, 96_000.0);
}
