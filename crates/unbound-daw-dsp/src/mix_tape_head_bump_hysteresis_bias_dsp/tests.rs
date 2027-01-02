use super::{
    BiasSelfErasureModel, BumpContourMode, EmphasisStandard, HysteresisSolver, JilesAthertonCore,
    MATH_PI, MATH_TAU, TapeFormulation, TapeHeadBumpHysteresisBiasDsp, TapeHeadConfig,
    TapeHeadError, TapeSpeed, abs_f64, cos_f64, db_to_lin, exp_f64, langevin, langevin_deriv,
    lin_to_db, ln_f64, sin_f64, sinc_normalized, sqrt_f64, tanh_f64,
};

fn build_dsp_or_fail(cfg: TapeHeadConfig) -> TapeHeadBumpHysteresisBiasDsp {
    match TapeHeadBumpHysteresisBiasDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{}", e.message());
            loop {}
        }
    }
}

fn measure_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &s in samples {
        sum += s * s;
    }
    sqrt_f64(sum / (samples.len() as f64))
}

fn measure_sine_response_db(
    dsp: &mut TapeHeadBumpHysteresisBiasDsp,
    freq_hz: f64,
    amp: f64,
    total_frames: usize,
    settle_frames: usize,
) -> f64 {
    let sr = dsp.config().sample_rate;
    let mut in_sq = 0.0;
    let mut out_sq = 0.0;
    let mut count = 0usize;
    for n in 0..total_frames {
        let phase = MATH_TAU * freq_hz * (n as f64) / sr;
        let x = amp * sin_f64(phase);
        let y = dsp.process_sample(x);
        if n >= settle_frames {
            in_sq += x * x;
            out_sq += y * y;
            count += 1;
        }
    }
    let in_rms = sqrt_f64(in_sq / (count.max(1) as f64));
    let out_rms = sqrt_f64(out_sq / (count.max(1) as f64));
    lin_to_db(out_rms / in_rms.max(1.0e-9))
}

#[test]
fn math_core_accuracy_checks() {
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-10);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(sin_f64(MATH_PI * 0.5) - 1.0) < 1.0e-9);
    assert!(abs_f64(cos_f64(MATH_PI) + 1.0) < 1.0e-9);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(ln_f64(exp_f64(2.25)) - 2.25) < 1.0e-7);
    assert!(abs_f64(sqrt_f64(144.0) - 12.0) < 1.0e-9);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-10);
    assert!(abs_f64(tanh_f64(12.0) - 1.0) < 1.0e-6);
    assert!(abs_f64(tanh_f64(-12.0) + 1.0) < 1.0e-6);
    assert!(abs_f64(db_to_lin(0.0) - 1.0) < 1.0e-9);
    assert!(abs_f64(lin_to_db(db_to_lin(-12.0)) + 12.0) < 1.0e-6);
}

#[test]
fn langevin_and_sinc_continuity_checks() {
    assert!(abs_f64(langevin(0.0)) < 1.0e-12);
    assert!(abs_f64(langevin(1.0e-5) - (1.0e-5 / 3.0)) < 1.0e-12);
    assert!(abs_f64(langevin_deriv(0.0) - (1.0 / 3.0)) < 1.0e-10);
    assert!(langevin(5.0) > 0.7 && langevin(5.0) < 1.0);
    assert!(abs_f64(langevin(-3.0) + langevin(3.0)) < 1.0e-9);
    assert!(langevin_deriv(10.0) > 0.0 && langevin_deriv(10.0) < 0.02);
    assert!(abs_f64(sinc_normalized(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(sinc_normalized(1.0)) < 1.0e-9);
    assert!(sinc_normalized(0.5) > 0.6 && sinc_normalized(0.5) < 0.65);
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        TapeHeadError::InvalidSampleRate,
        TapeHeadError::InvalidDriveDb,
        TapeHeadError::InvalidHeadBumpDb,
        TapeHeadError::InvalidHeadGapMicrons,
        TapeHeadError::InvalidSpacingMicrons,
        TapeHeadError::InvalidBiasRatio,
        TapeHeadError::InvalidAzimuthSamples,
        TapeHeadError::InvalidWetDry,
        TapeHeadError::InvalidOutputTrimDb,
        TapeHeadError::InvalidOversampleFactor,
        TapeHeadError::InvalidHysteresisParam,
        TapeHeadError::InvalidBufferLength,
        TapeHeadError::InvalidNoiseFloorDb,
        TapeHeadError::InvalidChannelCount,
        TapeHeadError::NonFiniteParameter,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.bytes().any(|b| b >= 0x80));
    }
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut cfg = TapeHeadConfig::studio_master_15ips(48000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 4000.0;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidSampleRate));
    cfg.sample_rate = 48000.0;

    cfg.drive_db = 40.0;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidDriveDb));
    cfg.drive_db = 0.0;

    cfg.head_bump_db = 15.0;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidHeadBumpDb));
    cfg.head_bump_db = 2.0;

    cfg.head_gap_microns = 0.2;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidHeadGapMicrons));
    cfg.head_gap_microns = 3.2;

    cfg.spacing_microns = 6.0;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidSpacingMicrons));
    cfg.spacing_microns = 0.3;

    cfg.bias_ratio = 3.0;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidBiasRatio));
    cfg.bias_ratio = 1.0;

    cfg.azimuth_samples = -15.0;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidAzimuthSamples));
    cfg.azimuth_samples = 0.0;

    cfg.wet_dry = 1.5;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidWetDry));
    cfg.wet_dry = 1.0;

    cfg.output_trim_db = -30.0;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidOutputTrimDb));
    cfg.output_trim_db = 0.0;

    cfg.oversample_factor = 3;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidOversampleFactor));
    cfg.oversample_factor = 2;

    cfg.hysteresis_amount = 1.2;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidHysteresisParam));
    cfg.hysteresis_amount = 0.5;

    cfg.noise_floor_db = -20.0;
    assert_eq!(cfg.validate(), Err(TapeHeadError::InvalidNoiseFloorDb));
    cfg.noise_floor_db = -72.0;

    cfg.drive_db = f64::NAN;
    assert_eq!(cfg.validate(), Err(TapeHeadError::NonFiniteParameter));
}

#[test]
fn tape_speed_head_bump_frequency_ordering() {
    let mut cfg7 = TapeHeadConfig::studio_master_15ips(48000.0);
    cfg7.speed = TapeSpeed::Ips7_5;
    cfg7.head_gap_microns = TapeSpeed::Ips7_5.default_head_gap_microns();
    let dsp7 = build_dsp_or_fail(cfg7);

    let mut cfg15 = TapeHeadConfig::studio_master_15ips(48000.0);
    cfg15.speed = TapeSpeed::Ips15;
    cfg15.head_gap_microns = TapeSpeed::Ips15.default_head_gap_microns();
    let dsp15 = build_dsp_or_fail(cfg15);

    let mut cfg30 = TapeHeadConfig::studio_master_15ips(48000.0);
    cfg30.speed = TapeSpeed::Ips30;
    cfg30.head_gap_microns = TapeSpeed::Ips30.default_head_gap_microns();
    let dsp30 = build_dsp_or_fail(cfg30);

    let c7 = dsp7.telemetry().bump_center_hz;
    let c15 = dsp15.telemetry().bump_center_hz;
    let c30 = dsp30.telemetry().bump_center_hz;
    assert!(c7 < c15);
    assert!(c15 < c30);
    assert!(dsp7.estimate_magnitude_db_at_hz(c7) > dsp7.estimate_magnitude_db_at_hz(1000.0));
    assert!(dsp15.estimate_magnitude_db_at_hz(c15) > dsp15.estimate_magnitude_db_at_hz(1000.0));
    assert!(dsp30.estimate_magnitude_db_at_hz(c30) > dsp30.estimate_magnitude_db_at_hz(1000.0));
}

#[test]
fn nab_and_ccir_emphasis_pairs_are_reciprocal() {
    for speed in [TapeSpeed::Ips7_5, TapeSpeed::Ips15, TapeSpeed::Ips30] {
        for standard in [
            EmphasisStandard::Nab,
            EmphasisStandard::Ccir,
            EmphasisStandard::AesIec2,
            EmphasisStandard::Flat,
        ] {
            let mut cfg = TapeHeadConfig::studio_master_15ips(48000.0);
            cfg.speed = speed;
            cfg.emphasis = standard;
            cfg.head_bump_db = 0.0;
            cfg.hysteresis_amount = 0.0;
            cfg.spacing_microns = 0.0;
            cfg.bias_ratio = 0.8;
            let dsp = build_dsp_or_fail(cfg);
            let low = dsp.channels[0].emphasis.net_magnitude_at(48000.0, 120.0);
            let mid = dsp.channels[0].emphasis.net_magnitude_at(48000.0, 1000.0);
            let high = dsp.channels[0].emphasis.net_magnitude_at(48000.0, 10000.0);
            assert!(abs_f64(low - 1.0) < 0.02);
            assert!(abs_f64(mid - 1.0) < 0.02);
            assert!(abs_f64(high - 1.0) < 0.02);
        }
    }
}

#[test]
fn bias_self_erasure_increases_with_bias_and_lower_speed() {
    let loss_low_bias = BiasSelfErasureModel::physical_loss_db(
        12000.0,
        TapeSpeed::Ips15,
        3.2,
        0.3,
        0.85,
        TapeFormulation::Type456StudioMaster,
    );
    let loss_high_bias = BiasSelfErasureModel::physical_loss_db(
        12000.0,
        TapeSpeed::Ips15,
        3.2,
        0.3,
        1.8,
        TapeFormulation::Type456StudioMaster,
    );
    assert!(loss_high_bias < loss_low_bias);

    let loss_30ips = BiasSelfErasureModel::physical_loss_db(
        12000.0,
        TapeSpeed::Ips30,
        2.4,
        0.3,
        1.4,
        TapeFormulation::Type456StudioMaster,
    );
    let loss_7_5ips = BiasSelfErasureModel::physical_loss_db(
        12000.0,
        TapeSpeed::Ips7_5,
        4.2,
        0.3,
        1.4,
        TapeFormulation::Type456StudioMaster,
    );
    assert!(loss_7_5ips < loss_30ips);
}

#[test]
fn jiles_atherton_hysteresis_loop_and_solvers() {
    for solver in [
        HysteresisSolver::Euler,
        HysteresisSolver::Rk2,
        HysteresisSolver::Rk4,
    ] {
        let mut core = JilesAthertonCore::new();
        core.configure(TapeFormulation::Type456StudioMaster, 0.85, 1.0, solver);
        let mut up_at_zero = 0.0;
        let mut down_at_zero = 0.0;
        let steps = 256;
        for i in 0..steps {
            let phase = MATH_TAU * (i as f64) / (steps as f64);
            let h = 1.4 * sin_f64(phase);
            let m = core.process_sample(h, 0.9);
            assert!(m.is_finite());
            if i == steps / 2 {
                down_at_zero = m;
            }
            if i == steps - 1 {
                up_at_zero = m;
            }
        }
        assert!(down_at_zero > up_at_zero);
        assert!(core.peak_m_ratio > 0.2);
    }
}

#[test]
fn bypass_and_dry_mix_preserve_signal() {
    let cfg = TapeHeadConfig::bypass_flat(48000.0);
    let mut dsp = build_dsp_or_fail(cfg);
    for i in 0..128 {
        let x = 0.5 * sin_f64(MATH_TAU * 440.0 * (i as f64) / 48000.0);
        let y = dsp.process_sample(x);
        assert!(abs_f64(y - x) < 1.0e-12);
    }

    let mut wet0 = TapeHeadConfig::studio_master_15ips(48000.0);
    wet0.wet_dry = 0.0;
    let mut dsp_dry = build_dsp_or_fail(wet0);
    let x = 0.35;
    let y = dsp_dry.process_sample(x);
    assert!(abs_f64(y - x) < 1.0e-12);
}

#[test]
fn non_finite_input_is_sanitized_and_counted() {
    let mut dsp = build_dsp_or_fail(TapeHeadConfig::studio_master_15ips(48000.0));
    let out_nan = dsp.process_sample(f64::NAN);
    let out_inf = dsp.process_sample(f64::INFINITY);
    let out_neg = dsp.process_sample(f64::NEG_INFINITY);
    assert_eq!(out_nan, 0.0);
    assert_eq!(out_inf, 0.0);
    assert_eq!(out_neg, 0.0);
    assert!(dsp.telemetry().protected_sample_count >= 3);

    let after = dsp.process_sample(0.2);
    assert!(after.is_finite());
}

#[test]
fn stereo_azimuth_creates_inter_channel_difference() {
    let mut cfg = TapeHeadConfig::studio_master_15ips(48000.0);
    cfg.azimuth_samples = 4.0;
    cfg.enable_noise = false;
    let mut dsp = build_dsp_or_fail(cfg);
    let mut max_diff = 0.0;
    for i in 0..512 {
        let x = 0.4 * sin_f64(MATH_TAU * 4000.0 * (i as f64) / 48000.0);
        let (l, r) = dsp.process_frame_stereo(x, x);
        let d = abs_f64(l - r);
        if d > max_diff {
            max_diff = d;
        }
    }
    assert!(max_diff > 0.05);
}

#[test]
fn block_processing_apis_and_validation() {
    let mut dsp = build_dsp_or_fail(TapeHeadConfig::mastering_30ips(48000.0));
    let mut mono = [0.1, 0.2, -0.15, 0.05, 0.3, -0.25];
    dsp.process_block_mono(&mut mono);
    for &s in &mono {
        assert!(s.is_finite());
    }

    let mut left = [0.1; 8];
    let mut right = [0.2; 7];
    assert_eq!(
        dsp.process_block_stereo(&mut left, &mut right),
        Err(TapeHeadError::InvalidBufferLength)
    );

    let mut right_ok = [0.15; 8];
    assert!(dsp.process_block_stereo(&mut left, &mut right_ok).is_ok());

    let mut interleaved_bad = [0.0; 5];
    assert_eq!(
        dsp.process_block_interleaved(&mut interleaved_bad, 2),
        Err(TapeHeadError::InvalidBufferLength)
    );
    assert_eq!(
        dsp.process_block_interleaved(&mut interleaved_bad, 3),
        Err(TapeHeadError::InvalidChannelCount)
    );
    let mut interleaved_ok = [0.1, -0.1, 0.2, -0.2, 0.05, -0.05];
    assert!(
        dsp.process_block_interleaved(&mut interleaved_ok, 2)
            .is_ok()
    );
}

#[test]
fn dynamic_setters_update_state_and_reject_invalid() {
    let mut dsp = build_dsp_or_fail(TapeHeadConfig::studio_master_15ips(48000.0));
    assert!(dsp.set_drive_db(6.0).is_ok());
    assert!(dsp.set_head_bump_db(4.0).is_ok());
    assert!(dsp.set_head_gap_microns(5.0).is_ok());
    assert!(dsp.set_spacing_microns(1.0).is_ok());
    assert!(dsp.set_bias_ratio(1.3).is_ok());
    assert!(dsp.set_azimuth_samples(-2.0).is_ok());
    assert!(dsp.set_wet_dry(0.75).is_ok());
    assert!(dsp.set_output_trim_db(-1.5).is_ok());
    assert!(dsp.set_hysteresis_amount(0.8).is_ok());
    assert!(dsp.set_oversample_factor(4).is_ok());
    assert!(dsp.set_noise_enabled(true, -70.0).is_ok());

    dsp.set_speed(TapeSpeed::Ips7_5);
    dsp.set_emphasis(EmphasisStandard::Ccir);
    dsp.set_formulation(TapeFormulation::Type250VintageOxide);
    dsp.set_contour(BumpContourMode::ExtendedBass);
    dsp.set_solver(HysteresisSolver::Rk4);
    dsp.set_bypass(false);

    assert_eq!(dsp.set_drive_db(99.0), Err(TapeHeadError::InvalidDriveDb));
    assert_eq!(
        dsp.set_oversample_factor(8),
        Err(TapeHeadError::InvalidOversampleFactor)
    );
    assert_eq!(dsp.set_wet_dry(-0.1), Err(TapeHeadError::InvalidWetDry));
    assert_eq!(
        dsp.set_bias_ratio(0.1),
        Err(TapeHeadError::InvalidBiasRatio)
    );

    let y = dsp.process_sample(0.25);
    assert!(y.is_finite());
}

#[test]
fn tape_noise_generator_produces_nonzero_floor_when_enabled() {
    let mut cfg = TapeHeadConfig::studio_master_15ips(48000.0);
    cfg.enable_noise = true;
    cfg.noise_floor_db = -54.0;
    cfg.auto_makeup = false;
    let mut dsp = build_dsp_or_fail(cfg);
    let mut buf = [0.0; 256];
    dsp.process_block_mono(&mut buf);
    let rms = measure_rms(&buf);
    assert!(rms > 1.0e-5);
}

#[test]
fn end_to_end_bump_boost_visible_in_sine_measurement() {
    let mut cfg = TapeHeadConfig::studio_master_15ips(48000.0);
    cfg.head_bump_db = 6.0;
    cfg.drive_db = 0.0;
    cfg.hysteresis_amount = 0.05;
    cfg.auto_makeup = false;
    let mut dsp_bump = build_dsp_or_fail(cfg);
    let bump_hz = dsp_bump.telemetry().bump_center_hz;
    let db_bump = measure_sine_response_db(&mut dsp_bump, bump_hz, 0.12, 4096, 1024);

    dsp_bump.reset();
    let db_mid = measure_sine_response_db(&mut dsp_bump, 1000.0, 0.12, 4096, 1024);
    assert!(db_bump > db_mid + 2.0);
}

#[test]
fn reset_clears_state_and_telemetry() {
    let mut dsp = build_dsp_or_fail(TapeHeadConfig::vintage_warm_7_5ips(48000.0));
    for _ in 0..128 {
        let _ = dsp.process_sample(0.5);
    }
    assert!(dsp.telemetry().input_peak_db > -20.0);
    dsp.reset();
    assert!(dsp.telemetry().peak_flux_ratio < 1.0e-12);
    assert_eq!(dsp.telemetry().protected_sample_count, 0);
}

#[test]
fn all_formulations_produce_bounded_output() {
    let formulations = [
        TapeFormulation::Type900HighOutput,
        TapeFormulation::Type456StudioMaster,
        TapeFormulation::Type250VintageOxide,
        TapeFormulation::CustomMetalParticle,
    ];
    for f in formulations {
        let mut cfg = TapeHeadConfig::studio_master_15ips(48000.0);
        cfg.formulation = f;
        cfg.drive_db = 12.0;
        let mut dsp = build_dsp_or_fail(cfg);
        for i in 0..256 {
            let x = 0.9 * sin_f64(MATH_TAU * 330.0 * (i as f64) / 48000.0);
            let y = dsp.process_sample(x);
            assert!(y.is_finite());
            assert!(abs_f64(y) <= 16.0);
        }
    }
}

#[test]
fn oversampling_modes_all_compile_and_process_cleanly() {
    for factor in [1usize, 2, 4] {
        let mut cfg = TapeHeadConfig::studio_master_15ips(48000.0);
        cfg.oversample_factor = factor;
        cfg.drive_db = 4.0;
        let mut dsp = build_dsp_or_fail(cfg);
        let mut buf = [0.0; 128];
        for (i, s) in buf.iter_mut().enumerate() {
            *s = 0.3 * sin_f64(MATH_TAU * 2500.0 * (i as f64) / 48000.0);
        }
        dsp.process_block_mono(&mut buf);
        for &s in &buf {
            assert!(s.is_finite());
        }
    }
}
