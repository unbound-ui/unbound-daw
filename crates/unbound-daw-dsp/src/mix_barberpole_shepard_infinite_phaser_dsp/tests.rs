use super::{
    BarberpolePhaserConfig, BarberpoleShepardPhaserDsp, FeedbackPolarity, PhaserError,
    SweepDirection, allpass_coeff, exp_approx, exp2_approx, gaussian_shepard_weight, sin_approx,
    tanh_approx,
};

#[test]
fn default_config_is_valid_and_initializes() {
    let cfg = BarberpolePhaserConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    let dsp = BarberpoleShepardPhaserDsp::new(cfg);
    assert!(dsp.is_ok());
}

#[test]
fn validation_rejects_out_of_range_parameters_with_chinese_errors() {
    let base = BarberpolePhaserConfig::default();

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    let err = bad_sr.validate().err();
    assert_eq!(err, Some(PhaserError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let mut bad_lanes = base;
    bad_lanes.lane_count = 1;
    assert_eq!(bad_lanes.validate(), Err(PhaserError::InvalidLaneCount));

    let mut bad_stages = base;
    bad_stages.stages_per_lane = 12;
    assert_eq!(
        bad_stages.validate(),
        Err(PhaserError::InvalidStagesPerLane)
    );

    let mut bad_base = base;
    bad_base.base_freq_hz = 5.0;
    assert_eq!(bad_base.validate(), Err(PhaserError::InvalidBaseFrequency));

    let mut bad_span = base;
    bad_span.span_octaves = 10.0;
    assert_eq!(bad_span.validate(), Err(PhaserError::InvalidSpanOctaves));

    let mut bad_nyquist = base;
    bad_nyquist.sample_rate_hz = 44_100.0;
    bad_nyquist.base_freq_hz = 2_000.0;
    bad_nyquist.span_octaves = 6.0;
    assert_eq!(
        bad_nyquist.validate(),
        Err(PhaserError::InvalidFrequencyBound)
    );

    let mut bad_rate = base;
    bad_rate.rate_hz = 0.0;
    assert_eq!(bad_rate.validate(), Err(PhaserError::InvalidRateHz));

    let mut bad_sigma = base;
    bad_sigma.window_sigma = 0.9;
    assert_eq!(bad_sigma.validate(), Err(PhaserError::InvalidWindowSigma));

    let mut bad_fb = base;
    bad_fb.feedback_amount = 0.99;
    assert_eq!(bad_fb.validate(), Err(PhaserError::InvalidFeedbackAmount));

    let mut bad_stereo = base;
    bad_stereo.stereo_phase_offset = 1.5;
    assert_eq!(bad_stereo.validate(), Err(PhaserError::InvalidStereoOffset));

    let mut bad_dw = base;
    bad_dw.dry_wet = -0.1;
    assert_eq!(bad_dw.validate(), Err(PhaserError::InvalidDryWet));

    let mut bad_gain = base;
    bad_gain.output_gain_linear = 5.0;
    assert_eq!(bad_gain.validate(), Err(PhaserError::InvalidOutputGain));
}

#[test]
fn pure_core_math_approximations_are_accurate() {
    let exp0 = exp_approx(0.0);
    assert!((exp0 - 1.0).abs() < 1.0e-6);
    let exp1 = exp_approx(1.0);
    assert!((exp1 - core::f64::consts::E).abs() < 1.0e-5);
    let exp_neg = exp_approx(-2.0);
    assert!((exp_neg - (-2.0_f64).exp()).abs() < 1.0e-5);

    assert!((exp2_approx(3.0) - 8.0).abs() < 1.0e-4);
    assert!((exp2_approx(0.5) - core::f64::consts::SQRT_2).abs() < 1.0e-4);

    assert!(sin_approx(0.0).abs() < 1.0e-7);
    assert!((sin_approx(core::f64::consts::FRAC_PI_2) - 1.0).abs() < 1.0e-6);
    assert!((sin_approx(core::f64::consts::PI)).abs() < 1.0e-6);

    assert!(tanh_approx(0.0).abs() < 1.0e-7);
    assert!((tanh_approx(10.0) - 1.0).abs() < 1.0e-7);
    assert!((tanh_approx(-10.0) + 1.0).abs() < 1.0e-7);
    assert!((tanh_approx(0.5) - 0.5_f64.tanh()).abs() < 1.0e-5);
}

#[test]
fn gaussian_shepard_window_peaks_at_center_and_vanishes_at_edges() {
    let edge_low = gaussian_shepard_weight(0.0, 0.28);
    let edge_high = gaussian_shepard_weight(0.9999, 0.28);
    let center = gaussian_shepard_weight(0.5, 0.28);
    let side = gaussian_shepard_weight(0.25, 0.28);

    assert!(edge_low < 1.0e-6);
    assert!(edge_high < 1.0e-3);
    assert!((center - 1.0).abs() < 1.0e-5);
    assert!(side > 0.0 && side < center);
}

#[test]
fn allpass_coeff_remains_strictly_inside_unit_circle() {
    for &freq in &[20.0, 120.0, 440.0, 2_000.0, 10_000.0, 20_000.0] {
        let coeff = allpass_coeff(freq, 48_000.0);
        assert!(coeff.is_finite());
        assert!(coeff > -1.0 && coeff < 1.0);
    }
}

#[test]
fn rising_and_falling_directions_advance_phase_in_opposite_ways() {
    let mut cfg_up = BarberpolePhaserConfig::default();
    cfg_up.direction = SweepDirection::Rising;
    let mut dsp_up = BarberpoleShepardPhaserDsp::with_default_config();
    assert_eq!(dsp_up.update_config(cfg_up), Ok(()));
    let _ = dsp_up.process_sample(0.1, 0.1);
    let p_up_after = dsp_up.process_sample(0.1, 0.1);
    assert!(p_up_after.0.is_finite());
    assert!(dsp_up.telemetry().master_phase > 0.0);

    let mut cfg_down = BarberpolePhaserConfig::default();
    cfg_down.direction = SweepDirection::Falling;
    let mut dsp_down = BarberpoleShepardPhaserDsp::with_default_config();
    assert_eq!(dsp_down.update_config(cfg_down), Ok(()));
    let _ = dsp_down.process_sample(0.1, 0.1);
    let p_down_after = dsp_down.process_sample(0.1, 0.1);
    assert!(p_down_after.0.is_finite());
    assert!(dsp_down.telemetry().master_phase > 0.99);
}

#[test]
fn positive_and_negative_feedback_produce_distinct_resonant_responses() {
    let mut cfg_pos = BarberpolePhaserConfig::default();
    cfg_pos.feedback_amount = 0.72;
    cfg_pos.feedback_polarity = FeedbackPolarity::Positive;
    cfg_pos.dry_wet = 1.0;

    let mut cfg_neg = cfg_pos;
    cfg_neg.feedback_polarity = FeedbackPolarity::Negative;

    let mut dsp_pos = match BarberpoleShepardPhaserDsp::new(cfg_pos) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut dsp_neg = match BarberpoleShepardPhaserDsp::new(cfg_neg) {
        Ok(d) => d,
        Err(_) => return,
    };

    assert!(dsp_pos.effective_feedback() > 0.0);
    assert!(dsp_neg.effective_feedback() < 0.0);

    let mut max_diff = 0.0_f64;
    for i in 0..256 {
        let inp = if i == 0 { 0.8 } else { 0.0 };
        let (pl, _) = dsp_pos.process_sample(inp, inp);
        let (nl, _) = dsp_neg.process_sample(inp, inp);
        assert!(pl.is_finite() && nl.is_finite());
        let diff = (pl - nl).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff > 1.0e-3);
}

#[test]
fn stereo_phase_offset_creates_decorrelated_left_and_right_outputs() {
    let mut cfg = BarberpolePhaserConfig::default();
    cfg.stereo_phase_offset = 0.125;
    cfg.dry_wet = 1.0;
    let mut dsp = match BarberpoleShepardPhaserDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut diff_energy = 0.0_f64;
    for i in 0..512 {
        let t = (i as f64) / 48_000.0;
        let x = sin_approx(2.0 * core::f64::consts::PI * 330.0 * t) * 0.5;
        let (l, r) = dsp.process_sample(x, x);
        assert!(l.is_finite() && r.is_finite());
        diff_energy += (l - r) * (l - r);
    }
    assert!(diff_energy > 1.0e-3);
}

#[test]
fn stereo_block_rejects_mismatched_lengths_and_processes_valid_blocks() {
    let mut dsp = BarberpoleShepardPhaserDsp::with_default_config();
    let mut left = [0.2_f64; 16];
    let mut right_bad = [0.2_f64; 8];
    assert_eq!(
        dsp.process_stereo_block(&mut left, &mut right_bad),
        Err(PhaserError::InvalidBufferLength)
    );

    let mut right_ok = [0.2_f64; 16];
    assert_eq!(dsp.process_stereo_block(&mut left, &mut right_ok), Ok(()));
    assert_eq!(dsp.telemetry().processed_frames, 16);
}

#[test]
fn non_finite_inputs_are_sanitized_and_reset_clears_state() {
    let mut dsp = BarberpoleShepardPhaserDsp::with_default_config();
    let (l1, r1) = dsp.process_sample(f64::NAN, f64::INFINITY);
    assert!(l1.is_finite() && r1.is_finite());

    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
    assert_eq!(dsp.telemetry().master_phase, 0.0);
    assert_eq!(dsp.telemetry().left_peak, 0.0);
    assert_eq!(dsp.telemetry().right_peak, 0.0);
}
