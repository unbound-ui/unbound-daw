use super::{
    BallisticsState, DisplayScaleRange, OctaveSmoothingMode, SmoothingKernel,
    SpectrumAnalyzerPreset, SpectrumTiltConfig, SpectrumTiltError, TiltSlopePreset, diff_configs,
};

fn build_pink_spectrum_db(config: &SpectrumTiltConfig, db_at_ref: f64) -> Vec<f64> {
    let ref_hz = config.scale_range.reference_hz;
    let count = config.bin_count();
    let mut bins = Vec::with_capacity(count);
    for idx in 0..count {
        let freq = config.bin_frequency_hz(idx);
        if freq <= 0.0 {
            bins.push(config.floor_clamp_db);
        } else {
            let octaves = (freq / ref_hz).log2();
            bins.push(db_at_ref - 3.0 * octaves);
        }
    }
    bins
}

#[test]
fn presets_validate_and_match_fingerprints() {
    let presets = [
        SpectrumAnalyzerPreset::MixingStandard,
        SpectrumAnalyzerPreset::MasteringPrecision,
        SpectrumAnalyzerPreset::SoundDesignDetail,
        SpectrumAnalyzerPreset::LiveFastOverview,
    ];
    for preset in presets {
        let cfg = SpectrumTiltConfig::from_preset(preset);
        assert!(cfg.validate().is_ok());
        let fp1 = cfg.config_fingerprint_fnv1a();
        let fp2 = cfg.config_fingerprint_fnv1a();
        assert_eq!(fp1, fp2);
    }
    let mix = SpectrumTiltConfig::from_preset(SpectrumAnalyzerPreset::MixingStandard);
    let master = SpectrumTiltConfig::from_preset(SpectrumAnalyzerPreset::MasteringPrecision);
    assert_ne!(
        mix.config_fingerprint_fnv1a(),
        master.config_fingerprint_fnv1a()
    );
}

#[test]
fn octave_smoothing_bandwidth_ratios_and_validation() {
    let mode = OctaveSmoothingMode::Octave1Over3;
    let ratio = match mode.half_bandwidth_ratio() {
        Some(r) => r,
        None => 0.0,
    };
    let expected = 2.0_f64.powf(1.0 / 6.0);
    assert!((ratio - expected).abs() < 1e-12);
    assert!(OctaveSmoothingMode::Off.half_bandwidth_ratio().is_none());

    let bad_zero = OctaveSmoothingMode::CustomFraction {
        numerator: 0,
        denominator: 3,
    };
    assert!(matches!(
        bad_zero.validate(),
        Err(SpectrumTiltError::InvalidCustomFraction { .. })
    ));

    let bad_wide = OctaveSmoothingMode::CustomFraction {
        numerator: 5,
        denominator: 1,
    };
    assert!(matches!(
        bad_wide.validate(),
        Err(SpectrumTiltError::InvalidCustomFraction { .. })
    ));

    let valid_custom = OctaveSmoothingMode::CustomFraction {
        numerator: 1,
        denominator: 8,
    };
    assert!(valid_custom.validate().is_ok());
    assert_eq!(valid_custom.display_label_zh(), "1/8 倍频程");
}

#[test]
fn log_frequency_mapping_roundtrips_accurately() {
    let scale = DisplayScaleRange::standard_studio();
    let test_freqs = [20.0, 63.0, 250.0, 1_000.0, 4_000.0, 12_500.0, 20_000.0];
    for freq in test_freqs {
        let norm = match scale.log_freq_position(freq) {
            Ok(v) => v,
            Err(_) => -1.0,
        };
        assert!((0.0..=1.0).contains(&norm));
        let restored = match scale.freq_from_log_position(norm) {
            Ok(v) => v,
            Err(_) => 0.0,
        };
        assert!((restored - freq).abs() < 1e-6);
    }
    let out_of_range = scale.log_freq_position(25_000.0);
    assert!(matches!(
        out_of_range,
        Err(SpectrumTiltError::InvalidFrequency { .. })
    ));
}

#[test]
fn pink_noise_tilt_compensation_flattens_spectrum() {
    let mut cfg = SpectrumTiltConfig::from_preset(SpectrumAnalyzerPreset::MixingStandard);
    cfg.smoothing_mode = OctaveSmoothingMode::Octave1Over6;
    cfg.smoothing_kernel = SmoothingKernel::PowerAverage;
    cfg.tilt_slope = TiltSlopePreset::PinkNoise3Db;
    cfg.max_render_points = 128;

    let offset_at_ref = match cfg.tilt_offset_db(1_000.0) {
        Ok(v) => v,
        Err(_) => 999.0,
    };
    assert!(offset_at_ref.abs() < 1e-12);

    let offset_one_oct_up = match cfg.tilt_offset_db(2_000.0) {
        Ok(v) => v,
        Err(_) => 999.0,
    };
    assert!((offset_one_oct_up - 3.0).abs() < 1e-12);

    let plan = match cfg.build_plan() {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建分析计划失败：{err}");
            return;
        }
    };
    let bins = build_pink_spectrum_db(&cfg, -24.0);
    let points = match plan.evaluate_magnitudes_db(&bins) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "评估频谱失败：{err}");
            return;
        }
    };
    assert_eq!(points.len(), 128);
    for pt in &points {
        if pt.freq_hz >= 120.0 && pt.freq_hz <= 16_000.0 {
            assert!((pt.tilted_db - (-24.0)).abs() < 0.75);
        }
    }
}

#[test]
fn smoothing_kernels_respect_energy_and_peak_ordering() {
    let mut cfg = SpectrumTiltConfig::from_preset(SpectrumAnalyzerPreset::MixingStandard);
    cfg.max_render_points = 64;
    cfg.tilt_slope = TiltSlopePreset::Flat;
    cfg.smoothing_mode = OctaveSmoothingMode::Octave1Over3;

    let mut bins = vec![-90.0_f64; cfg.bin_count()];
    bins[100] = -12.0;

    let eval_with = |kernel: SmoothingKernel| -> f64 {
        let mut local = cfg.clone();
        local.smoothing_kernel = kernel;
        let plan = match local.build_plan() {
            Ok(p) => p,
            Err(_) => return f64::NAN,
        };
        let pts = match plan.evaluate_magnitudes_db(&bins) {
            Ok(p) => p,
            Err(_) => return f64::NAN,
        };
        let mut max_val = f64::NEG_INFINITY;
        for pt in pts {
            if pt.smoothed_db > max_val {
                max_val = pt.smoothed_db;
            }
        }
        max_val
    };

    let peak_hold = eval_with(SmoothingKernel::PeakHoldEnvelope);
    let power_avg = eval_with(SmoothingKernel::PowerAverage);
    let db_avg = eval_with(SmoothingKernel::DbArithmeticAverage);
    assert!(peak_hold >= power_avg);
    assert!(power_avg >= db_avg);
    assert!((peak_hold - (-12.0)).abs() < 1e-9);
}

#[test]
fn ballistics_state_moves_monotonically_and_resets() {
    let mut state = match BallisticsState::new(16, -96.0) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建弹道状态失败：{err}");
            return;
        }
    };
    let loud = vec![-12.0_f64; 16];
    let step1 = match state.step_frame(&loud, 10.0, 20.0, 200.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let step2 = match state.step_frame(&loud, 10.0, 20.0, 200.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(step1[0] > -96.0 && step1[0] < -12.0);
    assert!(step2[0] > step1[0] && step2[0] < -12.0);

    let quiet = vec![-96.0_f64; 16];
    let drop1 = match state.step_frame(&quiet, 10.0, 20.0, 200.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(drop1[0] < step2[0] && drop1[0] > -96.0);

    state.reset();
    let after_reset = state.current_values();
    assert!(after_reset.iter().all(|&v| (v - (-96.0)).abs() < 1e-12));
}

#[test]
fn band_summary_and_config_diff_report_expected_entries() {
    let mut mix = SpectrumTiltConfig::from_preset(SpectrumAnalyzerPreset::MixingStandard);
    mix.max_render_points = 128;
    let plan = match mix.build_plan() {
        Ok(p) => p,
        Err(_) => return,
    };
    let bins = build_pink_spectrum_db(&mix, -18.0);
    let points = match plan.evaluate_magnitudes_db(&bins) {
        Ok(p) => p,
        Err(_) => return,
    };
    let bands = match plan.summarize_bands(&points) {
        Ok(b) => b,
        Err(_) => return,
    };
    assert_eq!(bands.len(), 6);
    assert!(bands.contains_key("低频"));
    assert!(bands.contains_key("中频"));
    assert!(bands.contains_key("高频"));

    let mut modified = mix.clone();
    modified.tilt_slope = TiltSlopePreset::Custom { db_per_octave: 2.5 };
    modified.max_render_points = 256;
    let diff = match diff_configs(&mix, &modified) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(!diff.is_empty());
    assert!(diff.changed_fields.contains_key("tilt_slope"));
    assert!(diff.changed_fields.contains_key("max_render_points"));
    assert!(diff.impact_tags.contains("需要重建弹道状态"));
}
