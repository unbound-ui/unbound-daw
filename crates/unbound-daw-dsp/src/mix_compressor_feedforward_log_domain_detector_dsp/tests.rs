use super::{
    CompressorConfig, CompressorError, CompressorPreset, DetectorMode, FeedforwardLogCompressor,
    StereoLinkMode, compute_auto_makeup_db, db_to_linear, linear_to_db,
    static_curve_gain_reduction_db,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    let diff = a - b;
    let mag = if diff < 0.0 { -diff } else { diff };
    mag <= tol
}

#[test]
fn db_linear_roundtrip_is_accurate() {
    let levels = [-96.0, -48.0, -24.0, -12.0, -6.0, -1.0, 0.0, 6.0, 18.0];
    for db in levels {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(approx_eq(back, db, 1.0e-6));
    }
    assert!(linear_to_db(0.0) <= -119.9);
    assert!(approx_eq(db_to_linear(-120.0), 0.0, 1.0e-12));
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(CompressorError::InvalidSampleRate));
    assert!(
        CompressorError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.threshold_db = 3.0;
    assert_eq!(cfg.validate(), Err(CompressorError::InvalidThresholdDb));

    cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(CompressorError::InvalidRatio));

    cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.knee_width_db = 30.0;
    assert_eq!(cfg.validate(), Err(CompressorError::InvalidKneeWidthDb));

    cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(CompressorError::InvalidAttackMs));

    cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.release_ms = 0.1;
    assert_eq!(cfg.validate(), Err(CompressorError::InvalidReleaseMs));

    cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.dry_wet_mix = 1.5;
    assert_eq!(cfg.validate(), Err(CompressorError::InvalidDryWetMix));
}

#[test]
fn hard_and_soft_knee_static_curve_continuity() {
    let (gr_below, in_knee_b) = static_curve_gain_reduction_db(-20.0, -18.0, 4.0, 0.0);
    assert!(approx_eq(gr_below, 0.0, 1.0e-9));
    assert!(!in_knee_b);

    let (gr_above, in_knee_a) = static_curve_gain_reduction_db(-10.0, -18.0, 4.0, 0.0);
    assert!(approx_eq(gr_above, 6.0, 1.0e-9));
    assert!(!in_knee_a);

    let (gr_low_edge, _) = static_curve_gain_reduction_db(-21.0, -18.0, 4.0, 6.0);
    assert!(approx_eq(gr_low_edge, 0.0, 1.0e-9));

    let (gr_mid, in_knee_mid) = static_curve_gain_reduction_db(-18.0, -18.0, 4.0, 6.0);
    assert!(in_knee_mid);
    assert!(approx_eq(gr_mid, 0.5625, 1.0e-9));

    let (gr_high_edge, _) = static_curve_gain_reduction_db(-15.0, -18.0, 4.0, 6.0);
    let (gr_past_edge, _) = static_curve_gain_reduction_db(-14.999, -18.0, 4.0, 6.0);
    assert!(approx_eq(gr_high_edge, 2.25, 1.0e-9));
    assert!(approx_eq(gr_high_edge, gr_past_edge, 0.01));
}

#[test]
fn attack_and_release_ballistics_smooth_in_db_domain() {
    let mut cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.threshold_db = -20.0;
    cfg.ratio = 4.0;
    cfg.knee_width_db = 0.0;
    cfg.attack_ms = 5.0;
    cfg.release_ms = 50.0;
    cfg.auto_makeup = false;
    cfg.makeup_gain_db = 0.0;

    let mut comp = match FeedforwardLogCompressor::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };

    let loud = db_to_linear(-8.0);
    let mut prev_gr = 0.0;
    for _ in 0..480 {
        let _ = comp.process_mono_sample(loud);
        let gr = comp.telemetry().smoothed_gain_reduction_db;
        assert!(gr >= prev_gr - 1.0e-12);
        prev_gr = gr;
    }
    assert!(prev_gr > 5.0);
    assert!(prev_gr < 9.1);

    for _ in 0..4_800 {
        let _ = comp.process_mono_sample(loud);
    }
    let steady_gr = comp.telemetry().smoothed_gain_reduction_db;
    assert!(approx_eq(steady_gr, 9.0, 0.1));

    let mut rel_prev = steady_gr;
    for _ in 0..2_400 {
        let _ = comp.process_mono_sample(0.0);
        let gr = comp.telemetry().smoothed_gain_reduction_db;
        assert!(gr <= rel_prev + 1.0e-12);
        rel_prev = gr;
    }
    assert!(rel_prev < steady_gr * 0.5);
}

#[test]
fn hold_phase_keeps_gain_reduction_steady() {
    let mut cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.threshold_db = -24.0;
    cfg.ratio = 8.0;
    cfg.knee_width_db = 0.0;
    cfg.attack_ms = 0.5;
    cfg.release_ms = 40.0;
    cfg.hold_ms = 10.0;
    cfg.auto_makeup = false;

    let mut comp = match FeedforwardLogCompressor::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };

    let loud = db_to_linear(-6.0);
    for _ in 0..1_000 {
        let _ = comp.process_mono_sample(loud);
    }
    let held_gr = comp.telemetry().smoothed_gain_reduction_db;
    for _ in 0..200 {
        let _ = comp.process_mono_sample(0.0);
        assert!(comp.telemetry().hold_active);
        assert!(approx_eq(
            comp.telemetry().smoothed_gain_reduction_db,
            held_gr,
            1.0e-9
        ));
    }
}

#[test]
fn auto_makeup_gain_increases_output_level() {
    let makeup = compute_auto_makeup_db(-18.0, 4.0, 6.0, 0.8);
    assert!(makeup > 0.0);
    assert!(makeup < 12.0);
    assert!(approx_eq(
        compute_auto_makeup_db(-18.0, 1.0, 6.0, 0.8),
        0.0,
        1.0e-9
    ));
    assert!(approx_eq(
        compute_auto_makeup_db(-18.0, 4.0, 6.0, 0.0),
        0.0,
        1.0e-9
    ));

    let mut cfg_off = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg_off.auto_makeup = false;
    cfg_off.makeup_gain_db = 0.0;
    let mut cfg_on = cfg_off;
    cfg_on.auto_makeup = true;
    cfg_on.auto_makeup_strength = 0.8;

    let mut comp_off = match FeedforwardLogCompressor::new(cfg_off) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut comp_on = match FeedforwardLogCompressor::new(cfg_on) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };

    let sample = db_to_linear(-10.0);
    let mut out_off = 0.0;
    let mut out_on = 0.0;
    for _ in 0..2_000 {
        out_off = comp_off.process_mono_sample(sample);
        out_on = comp_on.process_mono_sample(sample);
    }
    assert!(out_on > out_off);
}

#[test]
fn stereo_link_and_dual_mono_behave_distinctly() {
    let mut cfg_link = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg_link.stereo_link_mode = StereoLinkMode::LinkedMax;
    cfg_link.stereo_link_amount = 1.0;
    cfg_link.auto_makeup = false;

    let mut cfg_dual = cfg_link;
    cfg_dual.stereo_link_mode = StereoLinkMode::DualMono;

    let mut comp_link = match FeedforwardLogCompressor::new(cfg_link) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut comp_dual = match FeedforwardLogCompressor::new(cfg_dual) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };

    let left_loud = db_to_linear(-6.0);
    let right_quiet = db_to_linear(-30.0);
    let mut out_r_link = 0.0;
    let mut out_r_dual = 0.0;
    for _ in 0..2_000 {
        let (_, rl) = comp_link.process_stereo_sample(left_loud, right_quiet);
        let (_, rd) = comp_dual.process_stereo_sample(left_loud, right_quiet);
        out_r_link = rl;
        out_r_dual = rd;
    }
    assert!(out_r_link < out_r_dual);
    assert!(approx_eq(out_r_dual, right_quiet, 1.0e-6));
}

#[test]
fn sidechain_block_and_rms_mode_and_nan_safety() {
    let mut cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.detector_mode = DetectorMode::Rms;
    cfg.rms_window_ms = 15.0;
    cfg.sc_hpf_enabled = true;
    cfg.sc_hpf_hz = 100.0;
    cfg.auto_makeup = false;

    let mut comp = match FeedforwardLogCompressor::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };

    let mut left = [0.25; 64];
    let mut right = [0.25; 64];
    let sc_l = [0.8; 64];
    let sc_r = [0.8; 64];
    assert!(
        comp.process_stereo_sidechain_block(&mut left, &mut right, &sc_l, &sc_r)
            .is_ok()
    );
    assert!(comp.telemetry().processed_frames == 64);

    let short = [0.1; 16];
    assert_eq!(
        comp.process_stereo_sidechain_block(&mut left, &mut right, &short, &sc_r),
        Err(CompressorError::BufferLengthMismatch)
    );

    let (safe_l, safe_r) = comp.process_stereo_sample(f64::NAN, f64::INFINITY);
    assert!(safe_l.is_finite());
    assert!(safe_r.is_finite());
}

#[test]
fn bypass_and_presets_and_labels_work() {
    let presets = [
        CompressorPreset::VocalSmooth,
        CompressorPreset::DrumBusPunch,
        CompressorPreset::MasterGlue,
        CompressorPreset::BroadcastLeveler,
        CompressorPreset::BrickwallSafety,
    ];
    for p in presets {
        let comp = FeedforwardLogCompressor::from_preset(p, 48_000.0);
        assert!(comp.is_ok());
        assert!(!p.label_zh().is_empty());
    }

    assert!(!DetectorMode::Peak.label_zh().is_empty());
    assert!(!DetectorMode::Rms.label_zh().is_empty());
    assert!(!DetectorMode::HybridPeakRms.label_zh().is_empty());
    assert!(!StereoLinkMode::LinkedMax.label_zh().is_empty());
    assert!(!StereoLinkMode::LinkedAverage.label_zh().is_empty());
    assert!(!StereoLinkMode::LinkedRms.label_zh().is_empty());
    assert!(!StereoLinkMode::DualMono.label_zh().is_empty());

    let mut cfg = CompressorConfig::default_for_sample_rate(48_000.0);
    cfg.bypass = true;
    let mut comp = match FeedforwardLogCompressor::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let (l, r) = comp.process_stereo_sample(0.42, -0.31);
    assert!(approx_eq(l, 0.42, 1.0e-12));
    assert!(approx_eq(r, -0.31, 1.0e-12));

    comp.reset_peak_meters();
    assert!(approx_eq(
        comp.telemetry().gain_reduction_peak_db,
        0.0,
        1.0e-12
    ));
    comp.reset();
    assert_eq!(comp.telemetry().processed_frames, 0);
}
