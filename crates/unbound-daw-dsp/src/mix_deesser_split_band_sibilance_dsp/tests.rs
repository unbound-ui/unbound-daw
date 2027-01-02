use super::{
    DeEsserConfig, DeEsserError, DeEsserMonitorMode, SplitBandDeEsserMono, SplitBandDeEsserStereo,
    compute_gain_reduction_db, db_to_linear, linear_to_db,
};

fn sine_sample(sample_idx: usize, freq_hz: f64, sample_rate_hz: f64, amp: f64) -> f64 {
    amp * (core::f64::consts::TAU * freq_hz * (sample_idx as f64) / sample_rate_hz).sin()
}

fn rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|s| s * s).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

#[test]
fn validates_config_and_returns_chinese_errors() {
    let valid = DeEsserConfig::default();
    assert_eq!(valid.validate(48_000.0), Ok(()));

    let bad_sr = valid.validate(0.0);
    assert_eq!(bad_sr, Err(DeEsserError::InvalidSampleRate));
    assert!(
        bad_sr
            .err()
            .is_some_and(|e| e.message_zh().contains("采样率"))
    );

    let mut cfg = valid;
    cfg.detect_freq_hz = cfg.crossover_freq_hz;
    let bad_det = cfg.validate(48_000.0);
    assert_eq!(bad_det, Err(DeEsserError::InvalidDetectFreq));
    assert!(
        bad_det
            .err()
            .is_some_and(|e| e.message_zh().contains("齿音检测"))
    );

    let mut cfg_lookahead = valid;
    cfg_lookahead.lookahead_samples = 512;
    assert_eq!(
        cfg_lookahead.validate(48_000.0),
        Err(DeEsserError::InvalidLookaheadSamples)
    );
}

#[test]
fn db_linear_roundtrip_is_accurate() {
    for db in [-60.0, -24.0, -12.0, -6.0, -1.0, 0.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1.0e-3);
    }
    assert_eq!(db_to_linear(-200.0), 0.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
}

#[test]
fn gain_computer_respects_soft_knee_and_max_reduction() {
    let cfg = DeEsserConfig {
        threshold_db: -20.0,
        ratio: 5.0,
        knee_db: 6.0,
        max_reduction_db: 12.0,
        ..DeEsserConfig::default()
    };
    assert_eq!(compute_gain_reduction_db(-30.0, &cfg), 0.0);
    let mid = compute_gain_reduction_db(-20.0, &cfg);
    assert!(mid > 0.0 && mid < 2.0);
    assert_eq!(compute_gain_reduction_db(0.0, &cfg), 12.0);
}

#[test]
fn attenuates_sibilance_band_while_preserving_low_band() {
    let sr = 48_000.0;
    let cfg = DeEsserConfig {
        crossover_freq_hz: 3_000.0,
        detect_freq_hz: 6_500.0,
        detect_q: 1.5,
        threshold_db: -24.0,
        ratio: 8.0,
        knee_db: 2.0,
        max_reduction_db: 18.0,
        attack_ms: 0.5,
        release_ms: 30.0,
        ..DeEsserConfig::default()
    };

    let Ok(mut low_proc) = SplitBandDeEsserMono::new(sr, cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    let mut low_in = [0.0_f64; 4096];
    let mut low_out = [0.0_f64; 4096];
    for i in 0..low_in.len() {
        low_in[i] = sine_sample(i, 300.0, sr, 0.5);
        low_out[i] = low_proc.process_sample(low_in[i]);
    }
    let low_ratio = rms(&low_out[2048..]) / rms(&low_in[2048..]);
    assert!((low_ratio - 1.0).abs() < 0.05);
    assert!(low_proc.telemetry().peak_reduction_db < 0.2);

    let Ok(mut sib_proc) = SplitBandDeEsserMono::new(sr, cfg) else {
        assert!(false, "初始化失败");
        return;
    };
    let mut sib_in = [0.0_f64; 4096];
    let mut sib_out = [0.0_f64; 4096];
    for i in 0..sib_in.len() {
        sib_in[i] = sine_sample(i, 6_500.0, sr, 0.5);
        sib_out[i] = sib_proc.process_sample(sib_in[i]);
    }
    let sib_ratio = rms(&sib_out[2048..]) / rms(&sib_in[2048..]);
    assert!(sib_ratio < 0.45);
    assert!(sib_proc.telemetry().peak_reduction_db > 6.0);
}

#[test]
fn monitor_modes_expose_sidechain_and_removed_sibilance() {
    let sr = 48_000.0;
    let base = DeEsserConfig {
        threshold_db: -28.0,
        ratio: 10.0,
        max_reduction_db: 18.0,
        attack_ms: 0.5,
        ..DeEsserConfig::default()
    };

    let Ok(mut sc_proc) = SplitBandDeEsserMono::new(
        sr,
        DeEsserConfig {
            monitor_mode: DeEsserMonitorMode::SidechainListen,
            ..base
        },
    ) else {
        assert!(false, "初始化失败");
        return;
    };
    let Ok(mut rem_proc) = SplitBandDeEsserMono::new(
        sr,
        DeEsserConfig {
            monitor_mode: DeEsserMonitorMode::RemovedSibilance,
            ..base
        },
    ) else {
        assert!(false, "初始化失败");
        return;
    };

    let mut sc_buf = [0.0_f64; 2048];
    let mut rem_buf = [0.0_f64; 2048];
    for i in 0..2048 {
        let x = sine_sample(i, 6_500.0, sr, 0.5);
        sc_buf[i] = sc_proc.process_sample(x);
        rem_buf[i] = rem_proc.process_sample(x);
    }
    assert!(rms(&sc_buf[1024..]) > 0.25);
    assert!(rms(&rem_buf[1024..]) > 0.15);
}

#[test]
fn sanitizes_non_finite_samples_and_tracks_events() {
    let Ok(mut proc_mono) = SplitBandDeEsserMono::new(48_000.0, DeEsserConfig::default()) else {
        assert!(false, "初始化失败");
        return;
    };
    assert!(proc_mono.process_sample(f64::NAN).is_finite());
    assert!(proc_mono.process_sample(f64::INFINITY).is_finite());
    assert!(proc_mono.process_sample(f64::NEG_INFINITY).is_finite());
    assert_eq!(proc_mono.telemetry().sanitized_events, 3);
}

#[test]
fn stereo_link_and_buffer_length_check_work() {
    let sr = 48_000.0;
    let cfg = DeEsserConfig {
        stereo_link: true,
        threshold_db: -24.0,
        ratio: 8.0,
        max_reduction_db: 18.0,
        attack_ms: 0.5,
        lookahead_samples: 16,
        ..DeEsserConfig::default()
    };
    let Ok(mut stereo) = SplitBandDeEsserStereo::new(sr, cfg) else {
        assert!(false, "初始化失败");
        return;
    };

    let mut left_bad = [0.0_f64; 4];
    let mut right_bad = [0.0_f64; 3];
    assert_eq!(
        stereo.process_block_f64(&mut left_bad, &mut right_bad),
        Err(DeEsserError::BufferLengthMismatch)
    );

    let mut left = [0.0_f64; 2048];
    let mut right = [0.0_f64; 2048];
    for i in 0..2048 {
        left[i] = sine_sample(i, 6_500.0, sr, 0.5);
        right[i] = sine_sample(i, 6_500.0, sr, 0.05);
    }
    assert_eq!(stereo.process_block_f64(&mut left, &mut right), Ok(()));
    assert!(rms(&right[1024..]) < 0.02);
    assert!(stereo.telemetry().peak_reduction_db > 6.0);
}
