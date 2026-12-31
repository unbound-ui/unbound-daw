use super::*;

#[test]
fn validate_rejects_out_of_range_parameters_with_zh_messages() {
    assert!(TapeFlutterWowProcessor::default_stereo(7_999.0).is_err());
    if let Err(err) = TapeFlutterWowProcessor::default_stereo(400_000.0) {
        assert!(err.message_zh().contains("采样率"));
    }

    let mut cfg = TapeFlutterWowConfig::default();
    cfg.wow_rate_hz = 0.01;
    assert_eq!(cfg.validate(), Err(TapeFlutterWowError::InvalidWowRate));

    cfg = TapeFlutterWowConfig::default();
    cfg.wow_depth = 1.5;
    assert_eq!(cfg.validate(), Err(TapeFlutterWowError::InvalidWowDepth));

    cfg = TapeFlutterWowConfig::default();
    cfg.flutter_rate_hz = 2.0;
    assert_eq!(cfg.validate(), Err(TapeFlutterWowError::InvalidFlutterRate));

    cfg = TapeFlutterWowConfig::default();
    cfg.flutter_depth = f32::NAN;
    assert_eq!(
        cfg.validate(),
        Err(TapeFlutterWowError::InvalidFlutterDepth)
    );

    cfg = TapeFlutterWowConfig::default();
    cfg.drift_amount = -0.1;
    assert_eq!(cfg.validate(), Err(TapeFlutterWowError::InvalidDriftAmount));

    cfg = TapeFlutterWowConfig::default();
    cfg.scrape_amount = 1.2;
    assert_eq!(
        cfg.validate(),
        Err(TapeFlutterWowError::InvalidScrapeAmount)
    );

    cfg = TapeFlutterWowConfig::default();
    cfg.stereo_phase_offset = 0.75;
    assert_eq!(
        cfg.validate(),
        Err(TapeFlutterWowError::InvalidStereoPhaseOffset)
    );

    cfg = TapeFlutterWowConfig::default();
    cfg.stereo_spread = 1.1;
    assert_eq!(
        cfg.validate(),
        Err(TapeFlutterWowError::InvalidStereoSpread)
    );

    cfg = TapeFlutterWowConfig::default();
    cfg.mix = -0.01;
    assert_eq!(cfg.validate(), Err(TapeFlutterWowError::InvalidMix));

    cfg = TapeFlutterWowConfig::default();
    cfg.smoothing_ms = 600.0;
    assert_eq!(cfg.validate(), Err(TapeFlutterWowError::InvalidSmoothingMs));
}

#[test]
fn presets_are_all_valid_and_labeled_in_zh() {
    let presets = [
        TapeTransportPreset::MasterStudio,
        TapeTransportPreset::VintageReel,
        TapeTransportPreset::CassetteDeck,
        TapeTransportPreset::WornLoop,
    ];
    for preset in presets {
        let cfg = preset.to_config();
        assert!(cfg.validate().is_ok());
        assert!(!preset.label_zh().is_empty());
        assert!(!cfg.speed_profile.label_zh().is_empty());
        assert!(!cfg.interpolation.label_zh().is_empty());
    }
}

#[test]
fn dry_mix_zero_passes_input_unchanged() {
    let mut cfg = TapeFlutterWowConfig::default();
    cfg.mix = 0.0;
    let proc_res = TapeFlutterWowProcessor::new(48_000.0, cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut idx = 0usize;
        while idx < 128 {
            let x = (idx as f32 * 0.05).sin_approx_test();
            let (l, r) = proc.process_sample(x, -x);
            assert!((l - x).abs() < 1e-6);
            assert!((r + x).abs() < 1e-6);
            idx += 1;
        }
        assert_eq!(proc.telemetry().processed_frames, 128);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_and_never_produce_nan() {
    let proc_res = TapeFlutterWowProcessor::default_stereo(48_000.0);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let samples = [
            (f32::NAN, 0.25),
            (f32::INFINITY, f32::NEG_INFINITY),
            (0.5, -0.5),
            (0.0, 0.0),
        ];
        for (l_in, r_in) in samples {
            let (l_out, r_out) = proc.process_sample(l_in, r_in);
            assert!(l_out.is_finite());
            assert!(r_out.is_finite());
        }
        let mut blk_l = [0.25_f32; 512];
        let mut blk_r = [-0.25_f32; 512];
        proc.process_stereo_block(&mut blk_l, &mut blk_r);
        for v in blk_l {
            assert!(v.is_finite());
        }
        for v in blk_r {
            assert!(v.is_finite());
        }
    }
}

#[test]
fn stereo_spread_and_phase_offset_diverge_channels() {
    let cfg = TapeTransportPreset::WornLoop.to_config();
    let proc_res = TapeFlutterWowProcessor::new(48_000.0, cfg);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut diff_acc = 0.0_f32;
        let mut idx = 0usize;
        while idx < 4_000 {
            let t = idx as f64 / 48_000.0;
            let sig = sin_tau(t * 440.0) as f32 * 0.6;
            let (l, r) = proc.process_sample(sig, sig);
            diff_acc += (l - r).abs();
            idx += 1;
        }
        let tel = proc.telemetry();
        assert!(diff_acc > 1.0);
        assert!(tel.total_delay_ms_l >= 0.25 && tel.total_delay_ms_l <= MAX_MOD_DELAY_MS);
        assert!(tel.total_delay_ms_r >= 0.25 && tel.total_delay_ms_r <= MAX_MOD_DELAY_MS);
        assert!(tel.pitch_deviation_cents_l.is_finite());
        assert!(tel.pitch_deviation_cents_r.is_finite());
    }
}

#[test]
fn linear_and_cubic_interpolation_both_stay_bounded() {
    let mut cfg_lin = TapeTransportPreset::CassetteDeck.to_config();
    cfg_lin.interpolation = InterpolationMode::Linear;
    let mut cfg_cub = cfg_lin;
    cfg_cub.interpolation = InterpolationMode::CubicHermite;

    let res_l = TapeFlutterWowProcessor::new(44_100.0, cfg_lin);
    let res_c = TapeFlutterWowProcessor::new(44_100.0, cfg_cub);
    assert!(res_l.is_ok() && res_c.is_ok());
    if let (Ok(mut p_lin), Ok(mut p_cub)) = (res_l, res_c) {
        let mut buf_lin = [0.0_f32; 1_024];
        let mut buf_cub = [0.0_f32; 1_024];
        let mut idx = 0usize;
        while idx < buf_lin.len() {
            let s = sin_tau(idx as f64 * 330.0 / 44_100.0) as f32 * 0.5;
            buf_lin[idx] = s;
            buf_cub[idx] = s;
            idx += 1;
        }
        p_lin.process_mono_block(&mut buf_lin);
        p_cub.process_mono_block(&mut buf_cub);
        for v in buf_lin {
            assert!(v.is_finite() && v.abs() <= 1.0);
        }
        for v in buf_cub {
            assert!(v.is_finite() && v.abs() <= 1.0);
        }
    }
}

#[test]
fn deterministic_seed_reproduces_identical_output() {
    let cfg = TapeTransportPreset::VintageReel.to_config();
    let r1 = TapeFlutterWowProcessor::new(48_000.0, cfg);
    let r2 = TapeFlutterWowProcessor::new(48_000.0, cfg);
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(mut p1), Ok(mut p2)) = (r1, r2) {
        p1.seed(42);
        p2.seed(42);
        let mut idx = 0usize;
        while idx < 512 {
            let s = sin_tau(idx as f64 * 220.0 / 48_000.0) as f32 * 0.4;
            let o1 = p1.process_sample(s, -s);
            let o2 = p2.process_sample(s, -s);
            assert_eq!(o1.0.to_bits(), o2.0.to_bits());
            assert_eq!(o1.1.to_bits(), o2.1.to_bits());
            idx += 1;
        }
    }
}

#[test]
fn reset_and_set_sample_rate_clear_state() {
    let proc_res = TapeFlutterWowProcessor::default_stereo(48_000.0);
    assert!(proc_res.is_ok());
    if let Ok(mut proc) = proc_res {
        let mut buf = [0.5_f32; 256];
        proc.process_mono_block(&mut buf);
        assert!(proc.telemetry().processed_frames == 256);

        proc.reset();
        assert_eq!(proc.telemetry().processed_frames, 0);
        assert_eq!(proc.telemetry().peak_output_abs, 0.0);

        let sr_res = proc.set_sample_rate(96_000.0);
        assert!(sr_res.is_ok());
        assert_eq!(proc.sample_rate_hz(), 96_000.0);
        assert!(proc.latency_samples() > 100.0);
    }
}

trait TestSinHelper {
    fn sin_approx_test(self) -> f32;
}

impl TestSinHelper for f32 {
    fn sin_approx_test(self) -> f32 {
        sin_tau((self as f64) / TAU_F64) as f32
    }
}

#[test]
fn pure_core_trig_and_exp_helpers_match_expected_values() {
    assert!((sin_tau(0.0)).abs() < 1e-12);
    assert!((sin_tau(0.25) - 1.0).abs() < 1e-7);
    assert!((sin_tau(0.5)).abs() < 1e-7);
    assert!((sin_tau(0.75) + 1.0).abs() < 1e-7);
    assert!((exp_neg_unit(0.0) - 1.0).abs() < 1e-12);
    assert!(exp_neg_unit(1.0) > 0.36 && exp_neg_unit(1.0) < 0.38);
}
