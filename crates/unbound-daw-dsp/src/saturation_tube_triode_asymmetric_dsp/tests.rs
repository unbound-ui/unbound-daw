use core::fmt::Write;

use super::{
    OversamplingFactor, StereoTubeTriodeSaturator, TriodeSaturationError, TubeTriodeConfig,
    TubeTriodeSaturator, estimate_harmonic_distortion, evaluate_triode_transfer, sin_cos_f64,
};

struct FixedTextBuffer {
    bytes: [u8; 256],
    len: usize,
}

impl FixedTextBuffer {
    fn new() -> Self {
        Self {
            bytes: [0; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for FixedTextBuffer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let take = if src.len() < avail { src.len() } else { avail };
        let mut i = 0;
        while i < take {
            self.bytes[self.len + i] = src[i];
            i += 1;
        }
        self.len += take;
        Ok(())
    }
}

fn fill_sine(buf: &mut [f32], sample_rate_hz: f32, freq_hz: f32, amplitude: f32) {
    let tau = 6.283_185_307_179_586_f64;
    let mut i = 0;
    while i < buf.len() {
        let phase = tau * (freq_hz as f64) * (i as f64) / (sample_rate_hz as f64);
        let (s, _) = sin_cos_f64(phase);
        buf[i] = (s * (amplitude as f64)) as f32;
        i += 1;
    }
}

fn assert_chinese_error(err: TriodeSaturationError) {
    let mut buf = FixedTextBuffer::new();
    let res = write!(&mut buf, "{}", err);
    assert!(res.is_ok());
    let text = buf.as_str();
    assert!(!text.is_empty());
    let mut has_cjk = false;
    for ch in text.chars() {
        let code = ch as u32;
        if (0x4E00..=0x9FFF).contains(&code) {
            has_cjk = true;
            break;
        }
    }
    assert!(has_cjk);
}

#[test]
fn test_config_validation_and_chinese_error_messages() {
    let valid = TubeTriodeConfig::default();
    assert!(TubeTriodeSaturator::new(valid).is_ok());

    let mut bad_sr = valid;
    bad_sr.sample_rate_hz = 4_000.0;
    match TubeTriodeSaturator::new(bad_sr) {
        Err(err @ TriodeSaturationError::InvalidSampleRate { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_drive = valid;
    bad_drive.drive_db = 48.0;
    match TubeTriodeSaturator::new(bad_drive) {
        Err(err @ TriodeSaturationError::InvalidDriveDb { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_bias = valid;
    bad_bias.cathode_bias = f32::NAN;
    match TubeTriodeSaturator::new(bad_bias) {
        Err(err @ TriodeSaturationError::InvalidCathodeBias { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_grid = valid;
    bad_grid.grid_conduction = 1.5;
    match TubeTriodeSaturator::new(bad_grid) {
        Err(err @ TriodeSaturationError::InvalidGridConduction { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_plate = valid;
    bad_plate.plate_cutoff_softness = -0.1;
    match TubeTriodeSaturator::new(bad_plate) {
        Err(err @ TriodeSaturationError::InvalidPlateCutoffSoftness { .. }) => {
            assert_chinese_error(err)
        }
        _ => assert!(false),
    }

    let mut bad_balance = valid;
    bad_balance.even_odd_balance = -0.2;
    match TubeTriodeSaturator::new(bad_balance) {
        Err(err @ TriodeSaturationError::InvalidEvenOddBalance { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_sag = valid;
    bad_sag.sag_amount = 1.2;
    match TubeTriodeSaturator::new(bad_sag) {
        Err(err @ TriodeSaturationError::InvalidSagAmount { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_attack = valid;
    bad_attack.sag_attack_ms = 0.1;
    match TubeTriodeSaturator::new(bad_attack) {
        Err(err @ TriodeSaturationError::InvalidSagAttackMs { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_release = valid;
    bad_release.sag_release_ms = 3_000.0;
    match TubeTriodeSaturator::new(bad_release) {
        Err(err @ TriodeSaturationError::InvalidSagReleaseMs { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_dc = valid;
    bad_dc.dc_blocker_hz = 2.0;
    match TubeTriodeSaturator::new(bad_dc) {
        Err(err @ TriodeSaturationError::InvalidDcBlockerHz { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_out = valid;
    bad_out.output_gain_db = 30.0;
    match TubeTriodeSaturator::new(bad_out) {
        Err(err @ TriodeSaturationError::InvalidOutputGainDb { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut bad_mix = valid;
    bad_mix.dry_wet_mix = f32::INFINITY;
    match TubeTriodeSaturator::new(bad_mix) {
        Err(err @ TriodeSaturationError::InvalidDryWetMix { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }

    match StereoTubeTriodeSaturator::new(valid, 1.5) {
        Err(err @ TriodeSaturationError::InvalidStereoSagLink { .. }) => assert_chinese_error(err),
        _ => assert!(false),
    }
}

#[test]
fn test_asymmetric_even_harmonics_and_even_odd_balance_control() {
    let pos = evaluate_triode_transfer(1.2, 0.25, 0.85, 0.7, 1.0, 1.0);
    let neg = evaluate_triode_transfer(-1.2, 0.25, 0.85, 0.7, 1.0, 1.0);
    assert!(pos > 0.0);
    assert!(neg < 0.0);
    assert!((pos + neg).abs() > 0.05);

    let sym_pos = evaluate_triode_transfer(1.2, 0.25, 0.85, 0.7, 0.0, 1.0);
    let sym_neg = evaluate_triode_transfer(-1.2, 0.25, 0.85, 0.7, 0.0, 1.0);
    assert!((sym_pos + sym_neg).abs() < 1.0e-5);

    let sr = 48_000.0_f32;
    let freq = 1_000.0_f32;
    let mut input = [0.0_f32; 4_800];
    fill_sine(&mut input, sr, freq, 0.75);

    let mut cfg_odd = TubeTriodeConfig::default();
    cfg_odd.sample_rate_hz = sr;
    cfg_odd.drive_db = 14.0;
    cfg_odd.cathode_bias = 0.25;
    cfg_odd.grid_conduction = 0.85;
    cfg_odd.plate_cutoff_softness = 0.75;
    cfg_odd.even_odd_balance = 0.0;
    cfg_odd.sag_amount = 0.0;
    cfg_odd.oversampling = OversamplingFactor::X2;

    let mut cfg_even = cfg_odd;
    cfg_even.even_odd_balance = 1.0;

    let mut sat_odd = match TubeTriodeSaturator::new(cfg_odd) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut sat_even = match TubeTriodeSaturator::new(cfg_even) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut out_odd = [0.0_f32; 4_800];
    let mut out_even = [0.0_f32; 4_800];
    assert!(sat_odd.process_block(&input, &mut out_odd).is_ok());
    assert!(sat_even.process_block(&input, &mut out_even).is_ok());

    let rep_odd = match estimate_harmonic_distortion(&out_odd[960..], sr, freq) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let rep_even = match estimate_harmonic_distortion(&out_even[960..], sr, freq) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(rep_odd.fundamental_magnitude > 0.05);
    assert!(rep_odd.harmonic_3_magnitude > rep_odd.harmonic_2_magnitude * 5.0);
    assert!(rep_even.harmonic_2_magnitude > rep_odd.harmonic_2_magnitude * 5.0);
    assert!(rep_even.even_to_odd_ratio > rep_odd.even_to_odd_ratio * 5.0);
    assert!(rep_even.thd_percent > 1.0);
}

#[test]
fn test_dc_blocker_removes_asymmetric_rectification_offset() {
    let sr = 48_000.0_f32;
    let freq = 500.0_f32;

    let mut cfg = TubeTriodeConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.drive_db = 18.0;
    cfg.cathode_bias = 0.45;
    cfg.grid_conduction = 0.95;
    cfg.plate_cutoff_softness = 0.85;
    cfg.even_odd_balance = 1.0;
    cfg.sag_amount = 0.4;
    cfg.dc_blocker_hz = 25.0;
    cfg.oversampling = OversamplingFactor::X2;

    let mut sat = match TubeTriodeSaturator::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut warmup = [0.0_f32; 4_800];
    fill_sine(&mut warmup, sr, freq, 0.8);
    assert!(sat.process_block_in_place(&mut warmup).is_ok());

    let mut steady = [0.0_f32; 2_400];
    fill_sine(&mut steady, sr, freq, 0.8);
    let metrics = match sat.process_block_in_place(&mut steady) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(metrics.output_dc_mean.abs() < 2.0e-3);
    assert!(metrics.asymmetry_index > 0.02);

    let report = match estimate_harmonic_distortion(&steady, sr, freq) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(report.dc_component.abs() < 2.0e-3);
}

#[test]
fn test_dynamic_bias_sag_attack_and_release_envelope() {
    let sr = 48_000.0_f32;
    let mut cfg = TubeTriodeConfig::default();
    cfg.sample_rate_hz = sr;
    cfg.cathode_bias = 0.30;
    cfg.sag_amount = 0.85;
    cfg.sag_attack_ms = 5.0;
    cfg.sag_release_ms = 30.0;
    cfg.oversampling = OversamplingFactor::X1;

    let mut sat = match TubeTriodeSaturator::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut loud = [0.0_f32; 2_400];
    fill_sine(&mut loud, sr, 400.0, 0.95);
    let loud_metrics = match sat.process_block_in_place(&mut loud) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let sag_after_loud = sat.current_bias_sag_shift();
    let bias_after_loud = sat.current_effective_bias();
    assert!(loud_metrics.max_bias_sag_shift > 0.15);
    assert!(sag_after_loud > 0.10);
    assert!(bias_after_loud < cfg.cathode_bias - 0.10);

    let mut silence = [0.0_f32; 4_800];
    assert!(sat.process_block_in_place(&mut silence).is_ok());

    let sag_after_silence = sat.current_bias_sag_shift();
    assert!(sag_after_silence < sag_after_loud * 0.25);
}

#[test]
fn test_oversampling_x1_x2_x4_stability_and_aliasing_reduction() {
    let sr = 48_000.0_f32;
    let freq = 11_000.0_f32;
    let mut input = [0.0_f32; 2_400];
    fill_sine(&mut input, sr, freq, 0.85);

    let mut base_cfg = TubeTriodeConfig::default();
    base_cfg.sample_rate_hz = sr;
    base_cfg.drive_db = 20.0;
    base_cfg.cathode_bias = 0.25;
    base_cfg.even_odd_balance = 0.8;
    base_cfg.sag_amount = 0.0;

    let mut cfg_x1 = base_cfg;
    cfg_x1.oversampling = OversamplingFactor::X1;
    let mut cfg_x2 = base_cfg;
    cfg_x2.oversampling = OversamplingFactor::X2;
    let mut cfg_x4 = base_cfg;
    cfg_x4.oversampling = OversamplingFactor::X4;

    let mut sat_x1 = match TubeTriodeSaturator::new(cfg_x1) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut sat_x2 = match TubeTriodeSaturator::new(cfg_x2) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut sat_x4 = match TubeTriodeSaturator::new(cfg_x4) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert_eq!(sat_x1.latency_samples(), 0);
    assert_eq!(sat_x2.latency_samples(), 7);
    assert_eq!(sat_x4.latency_samples(), 10);
    assert_eq!(OversamplingFactor::X1.multiplier(), 1);
    assert_eq!(OversamplingFactor::X2.multiplier(), 2);
    assert_eq!(OversamplingFactor::X4.multiplier(), 4);

    let mut out_x1 = [0.0_f32; 2_400];
    let mut out_x2 = [0.0_f32; 2_400];
    let mut out_x4 = [0.0_f32; 2_400];
    assert!(sat_x1.process_block(&input, &mut out_x1).is_ok());
    assert!(sat_x2.process_block(&input, &mut out_x2).is_ok());
    assert!(sat_x4.process_block(&input, &mut out_x4).is_ok());

    let mut i = 0;
    while i < out_x4.len() {
        assert!(out_x1[i].is_finite());
        assert!(out_x2[i].is_finite());
        assert!(out_x4[i].is_finite());
        i += 1;
    }

    let alias_3f_hz = 15_000.0_f64;
    let alias_x1 = super::measure_tone_magnitude(&out_x1[480..], sr as f64, alias_3f_hz);
    let alias_x2 = super::measure_tone_magnitude(&out_x2[480..], sr as f64, alias_3f_hz);
    let alias_x4 = super::measure_tone_magnitude(&out_x4[480..], sr as f64, alias_3f_hz);

    assert!(alias_x2 < alias_x1);
    assert!(alias_x4 < alias_x1);
}

#[test]
fn test_output_gain_compensation_and_dry_wet_mix() {
    let sr = 48_000.0_f32;
    let mut input = [0.0_f32; 512];
    fill_sine(&mut input, sr, 1_000.0, 0.5);

    let mut cfg_dry = TubeTriodeConfig::default();
    cfg_dry.dry_wet_mix = 0.0;
    cfg_dry.oversampling = OversamplingFactor::X1;
    let mut sat_dry = match TubeTriodeSaturator::new(cfg_dry) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut out_dry = [0.0_f32; 512];
    assert!(sat_dry.process_block(&input, &mut out_dry).is_ok());
    let mut i = 0;
    while i < input.len() {
        assert!((out_dry[i] - input[i]).abs() < 1.0e-6);
        i += 1;
    }

    let mut cfg_0db = TubeTriodeConfig::default();
    cfg_0db.drive_db = 12.0;
    cfg_0db.output_gain_db = 0.0;
    cfg_0db.auto_gain_comp = true;
    cfg_0db.dry_wet_mix = 1.0;

    let mut cfg_6db = cfg_0db;
    cfg_6db.output_gain_db = 6.0;

    let mut sat_0db = match TubeTriodeSaturator::new(cfg_0db) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut sat_6db = match TubeTriodeSaturator::new(cfg_6db) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut out_0db = [0.0_f32; 512];
    let mut out_6db = [0.0_f32; 512];
    let m0 = match sat_0db.process_block(&input, &mut out_0db) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let m6 = match sat_6db.process_block(&input, &mut out_6db) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let gain_ratio = m6.output_rms / m0.output_rms;
    assert!((gain_ratio - 1.995_26).abs() < 0.02);
}

#[test]
fn test_block_processing_errors_and_sample_equivalence() {
    let cfg = TubeTriodeConfig::default();
    let mut sat_a = match TubeTriodeSaturator::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut sat_b = match TubeTriodeSaturator::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut empty: [f32; 0] = [];
    match sat_a.process_block_in_place(&mut empty) {
        Err(err @ TriodeSaturationError::EmptyAudioBuffer) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let src = [0.1_f32; 16];
    let mut dst_short = [0.0_f32; 8];
    match sat_a.process_block(&src, &mut dst_short) {
        Err(
            err @ TriodeSaturationError::BufferLengthMismatch {
                expected: 16,
                actual: 8,
            },
        ) => assert_chinese_error(err),
        _ => assert!(false),
    }

    let mut signal = [0.0_f32; 195];
    fill_sine(&mut signal, cfg.sample_rate_hz, 750.0, 0.65);

    let mut by_sample = [0.0_f32; 195];
    let mut i = 0;
    while i < signal.len() {
        by_sample[i] = sat_a.process_sample(signal[i]);
        i += 1;
    }

    let mut in_place = signal;
    let metrics = match sat_b.process_block_in_place(&mut in_place) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(metrics.processed_samples, 195);

    let mut j = 0;
    while j < signal.len() {
        assert!((by_sample[j] - in_place[j]).abs() < 1.0e-6);
        j += 1;
    }
}

#[test]
fn test_stereo_sag_link_and_non_finite_sanitization_and_reset() {
    let mut cfg = TubeTriodeConfig::default();
    cfg.sag_amount = 0.8;
    cfg.sag_attack_ms = 2.0;
    cfg.oversampling = OversamplingFactor::X1;

    let mut linked = match StereoTubeTriodeSaturator::new(cfg, 1.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut unlinked = match StereoTubeTriodeSaturator::new(cfg, 0.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left_a = [0.0_f32; 512];
    fill_sine(&mut left_a, cfg.sample_rate_hz, 600.0, 0.9);
    let mut right_a = [0.0_f32; 512];
    let mut left_b = left_a;
    let mut right_b = [0.0_f32; 512];

    assert!(
        linked
            .process_stereo_block(&mut left_a, &mut right_a)
            .is_ok()
    );
    assert!(
        unlinked
            .process_stereo_block(&mut left_b, &mut right_b)
            .is_ok()
    );

    assert!(linked.right_bias_sag_shift() > 0.1);
    assert!(unlinked.right_bias_sag_shift() < 1.0e-6);

    let mut mono = match TubeTriodeSaturator::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let dirty = [
        0.2_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.3_f32,
    ];
    let mut cleaned = [0.0_f32; 5];
    let metrics = match mono.process_block(&dirty, &mut cleaned) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(metrics.non_finite_sanitized_count, 3);
    for sample in cleaned {
        assert!(sample.is_finite());
    }

    mono.reset();
    let y1 = mono.process_sample(0.45);
    mono.reset();
    let y2 = mono.process_sample(0.45);
    assert!((y1 - y2).abs() < 1.0e-7);
}

#[test]
fn test_harmonic_analyzer_accuracy_and_error_paths() {
    let sr = 48_000.0_f32;
    let f0 = 1_000.0_f32;
    let mut wave = [0.0_f32; 960];
    let tau = 6.283_185_307_179_586_f64;
    let mut i = 0;
    while i < wave.len() {
        let t = (i as f64) / (sr as f64);
        let (s1, _) = sin_cos_f64(tau * (f0 as f64) * t);
        let (s2, _) = sin_cos_f64(tau * (f0 as f64 * 2.0) * t);
        let (s3, _) = sin_cos_f64(tau * (f0 as f64 * 3.0) * t);
        wave[i] = (0.05 + 1.0 * s1 + 0.2 * s2 + 0.1 * s3) as f32;
        i += 1;
    }

    let report = match estimate_harmonic_distortion(&wave, sr, f0) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((report.dc_component - 0.05).abs() < 1.0e-3);
    assert!((report.fundamental_magnitude - 1.0).abs() < 1.0e-2);
    assert!((report.harmonic_2_magnitude - 0.2).abs() < 1.0e-2);
    assert!((report.harmonic_3_magnitude - 0.1).abs() < 1.0e-2);
    assert!((report.even_to_odd_ratio - 2.0).abs() < 0.05);

    let short = [0.0_f32; 16];
    match estimate_harmonic_distortion(&short, sr, f0) {
        Err(err @ TriodeSaturationError::InsufficientAnalysisSamples { .. }) => {
            assert_chinese_error(err)
        }
        _ => assert!(false),
    }

    match estimate_harmonic_distortion(&wave, sr, 12_000.0) {
        Err(err @ TriodeSaturationError::InvalidFundamentalFrequency { .. }) => {
            assert_chinese_error(err)
        }
        _ => assert!(false),
    }
}
