use super::{
    BiquadCoeffs, DetectorTopology, DynamicEqBellConfig, DynamicEqBellError,
    DynamicEqBellProcessor, DynamicEqMode, SidechainFilterMode, SidechainSource, StereoLinkMode,
    synthesize_sine_sample,
};

fn rms_of(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut i = 0;
    while i < buf.len() {
        let v = buf[i] as f64;
        sum += v * v;
        i += 1;
    }
    (sum / (buf.len() as f64)).sqrt()
}

fn db_from_rms(rms: f64) -> f64 {
    let clamped = if rms < 1.0e-9 { 1.0e-9 } else { rms };
    20.0 * clamped.log10()
}

#[test]
fn test_default_config_validates_and_creates_processor() {
    let cfg = DynamicEqBellConfig::default();
    assert!(cfg.validate().is_ok());
    let proc = DynamicEqBellProcessor::new(cfg);
    assert!(proc.is_ok());
}

#[test]
fn test_config_validation_rejects_invalid_params_with_zh_errors() {
    let mut cfg = DynamicEqBellConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidSampleRate));
    assert!(
        !DynamicEqBellError::InvalidSampleRate
            .message_zh()
            .is_empty()
    );

    let mut cfg = DynamicEqBellConfig::default();
    cfg.center_freq_hz = 30_000.0;
    assert_eq!(
        cfg.validate(),
        Err(DynamicEqBellError::InvalidCenterFrequency)
    );

    let mut cfg = DynamicEqBellConfig::default();
    cfg.q_factor = 0.01;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidQFactor));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.threshold_db = -120.0;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidThresholdDb));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidRatio));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.knee_db = 90.0;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidKneeDb));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.max_dynamic_gain_db = -40.0;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidMaxGainDb));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.static_gain_db = 42.0;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidStaticGainDb));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidAttackMs));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.hold_ms = 2_000.0;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidHoldMs));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.release_ms = 0.1;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidReleaseMs));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.rms_window_ms = 0.01;
    assert_eq!(cfg.validate(), Err(DynamicEqBellError::InvalidRmsWindowMs));

    let mut cfg = DynamicEqBellConfig::default();
    cfg.sidechain_gain_db = 30.0;
    assert_eq!(
        cfg.validate(),
        Err(DynamicEqBellError::InvalidSidechainGainDb)
    );

    let mut cfg = DynamicEqBellConfig::default();
    cfg.sidechain_filter_freq_hz = 5.0;
    assert_eq!(
        cfg.validate(),
        Err(DynamicEqBellError::InvalidSidechainFilterFreq)
    );

    let mut cfg = DynamicEqBellConfig::default();
    cfg.sidechain_filter_q = 64.0;
    assert_eq!(
        cfg.validate(),
        Err(DynamicEqBellError::InvalidSidechainFilterQ)
    );
}

#[test]
fn test_bell_eq_magnitude_response_matches_target_gain() {
    let cfg = DynamicEqBellConfig {
        sample_rate_hz: 48_000.0,
        center_freq_hz: 1_000.0,
        q_factor: 2.0,
        ..DynamicEqBellConfig::default()
    };
    let proc = match DynamicEqBellProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let at_center_cut = proc.compute_bell_magnitude_db(1_000.0, -9.0);
    assert!((at_center_cut + 9.0).abs() < 0.25);

    let at_center_boost = proc.compute_bell_magnitude_db(1_000.0, 6.0);
    assert!((at_center_boost - 6.0).abs() < 0.25);

    let far_low = proc.compute_bell_magnitude_db(60.0, -9.0);
    assert!(far_low.abs() < 0.25);

    let far_high = proc.compute_bell_magnitude_db(15_000.0, -9.0);
    assert!(far_high.abs() < 0.25);
}

#[test]
fn test_gain_computer_soft_knee_compress_and_expand() {
    let mut cfg = DynamicEqBellConfig {
        threshold_db: -20.0,
        ratio: 4.0,
        knee_db: 6.0,
        max_dynamic_gain_db: -12.0,
        mode: DynamicEqMode::Compress,
        ..DynamicEqBellConfig::default()
    };
    let proc = match DynamicEqBellProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(proc.compute_gain_computer_db(-30.0), 0.0);
    let mid_knee = proc.compute_gain_computer_db(-20.0);
    assert!(mid_knee < 0.0 && mid_knee > -2.0);
    let above = proc.compute_gain_computer_db(-12.0);
    assert!((above + 6.0).abs() < 0.15);
    assert_eq!(proc.compute_gain_computer_db(10.0), -12.0);

    cfg.mode = DynamicEqMode::Expand;
    cfg.max_dynamic_gain_db = 9.0;
    let proc_exp = match DynamicEqBellProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(proc_exp.compute_gain_computer_db(-30.0), 0.0);
    assert!(proc_exp.compute_gain_computer_db(-18.0) > 0.0);
    assert_eq!(proc_exp.compute_gain_computer_db(10.0), 9.0);
}

#[test]
fn test_internal_sidechain_dynamic_cut_attenuates_target_band() {
    let fs = 48_000.0;
    let cfg = DynamicEqBellConfig {
        sample_rate_hz: fs,
        center_freq_hz: 1_000.0,
        q_factor: 1.5,
        threshold_db: -24.0,
        ratio: 6.0,
        knee_db: 3.0,
        max_dynamic_gain_db: -12.0,
        attack_ms: 1.0,
        hold_ms: 5.0,
        release_ms: 30.0,
        sidechain_filter_mode: SidechainFilterMode::BandPass,
        sidechain_filter_freq_hz: 1_000.0,
        sidechain_filter_q: 1.2,
        mode: DynamicEqMode::Compress,
        sidechain_source: SidechainSource::Internal,
        detector_topology: DetectorTopology::HybridPeakRms,
        stereo_link_mode: StereoLinkMode::Max,
        ..DynamicEqBellConfig::default()
    };
    let mut proc = match DynamicEqBellProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let n = 4800usize;
    let mut input = [0.0f32; 4800];
    let mut output = [0.0f32; 4800];
    let mut i = 0;
    while i < n {
        input[i] = (0.5 * synthesize_sine_sample(1_000.0, fs, i)) as f32;
        i += 1;
    }

    assert!(proc.process_mono_block(&input, &mut output, None).is_ok());
    let in_db = db_from_rms(rms_of(&input[2400..]));
    let out_db = db_from_rms(rms_of(&output[2400..]));
    assert!(out_db < in_db - 4.0);
    let tel = proc.telemetry();
    assert!(tel.is_active);
    assert!(tel.dynamic_gain_db < -4.0);
    assert!(tel.peak_reduction_db > 4.0);
}

#[test]
fn test_external_sidechain_ducks_program_signal() {
    let fs = 48_000.0;
    let cfg = DynamicEqBellConfig {
        sample_rate_hz: fs,
        center_freq_hz: 800.0,
        q_factor: 1.0,
        threshold_db: -24.0,
        ratio: 8.0,
        knee_db: 2.0,
        max_dynamic_gain_db: -15.0,
        attack_ms: 1.0,
        hold_ms: 10.0,
        release_ms: 50.0,
        sidechain_filter_mode: SidechainFilterMode::Bypass,
        sidechain_source: SidechainSource::External,
        mode: DynamicEqMode::Duck,
        ..DynamicEqBellConfig::default()
    };
    let mut proc = match DynamicEqBellProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let n = 2400usize;
    let mut prog = [0.0f32; 2400];
    let mut out_quiet = [0.0f32; 2400];
    let mut out_ducked = [0.0f32; 2400];
    let sc_quiet = [0.0f32; 2400];
    let mut sc_loud = [0.0f32; 2400];
    let mut i = 0;
    while i < n {
        prog[i] = (0.25 * synthesize_sine_sample(800.0, fs, i)) as f32;
        sc_loud[i] = (0.8 * synthesize_sine_sample(200.0, fs, i)) as f32;
        i += 1;
    }

    assert!(
        proc.process_mono_block(&prog, &mut out_quiet, Some(&sc_quiet))
            .is_ok()
    );
    let quiet_db = db_from_rms(rms_of(&out_quiet[1200..]));

    proc.reset();
    assert!(
        proc.process_mono_block(&prog, &mut out_ducked, Some(&sc_loud))
            .is_ok()
    );
    let ducked_db = db_from_rms(rms_of(&out_ducked[1200..]));
    assert!(ducked_db < quiet_db - 6.0);
}

#[test]
fn test_sidechain_filter_attenuates_out_of_band_trigger() {
    let fs = 48_000.0;
    let hp = BiquadCoeffs::sidechain_filter(SidechainFilterMode::HighPass, fs, 4_000.0, 0.707);
    assert!(hp.magnitude_db(fs, 100.0) < -40.0);
    assert!(hp.magnitude_db(fs, 10_000.0).abs() < 1.0);

    let lp = BiquadCoeffs::sidechain_filter(SidechainFilterMode::LowPass, fs, 500.0, 0.707);
    assert!(lp.magnitude_db(fs, 10_000.0) < -40.0);
    assert!(lp.magnitude_db(fs, 100.0).abs() < 1.0);

    let bp = BiquadCoeffs::sidechain_filter(SidechainFilterMode::BandPass, fs, 2_000.0, 2.0);
    assert!(bp.magnitude_db(fs, 2_000.0).abs() < 0.5);
    assert!(bp.magnitude_db(fs, 200.0) < -20.0);
}

#[test]
fn test_bypass_and_listen_sidechain_and_error_guards() {
    let cfg = DynamicEqBellConfig {
        bypass: true,
        ..DynamicEqBellConfig::default()
    };
    let mut proc = match DynamicEqBellProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let res = proc.process_stereo_sample(0.25, -0.5, None);
    assert_eq!(res, Ok((0.25, -0.5)));

    let err_nan = proc.process_stereo_sample(f64::NAN, 0.0, None);
    assert_eq!(err_nan, Err(DynamicEqBellError::NonFiniteSample));

    let in_l = [0.0f32; 4];
    let in_r = [0.0f32; 4];
    let mut out_l = [0.0f32; 2];
    let mut out_r = [0.0f32; 4];
    assert_eq!(
        proc.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r, None),
        Err(DynamicEqBellError::LengthMismatch)
    );

    let mut cfg_listen = DynamicEqBellConfig::default();
    cfg_listen.listen_sidechain = true;
    cfg_listen.sidechain_filter_mode = SidechainFilterMode::Bypass;
    assert!(proc.update_config(cfg_listen).is_ok());
    proc.reset();
    let listen_out = proc.process_stereo_sample(0.3, -0.3, None);
    assert_eq!(listen_out, Ok((0.3, -0.3)));
}

#[test]
fn test_stereo_link_modes_and_reset() {
    let fs = 48_000.0;
    let modes = [
        StereoLinkMode::Unlinked,
        StereoLinkMode::Max,
        StereoLinkMode::Average,
        StereoLinkMode::MidSide,
    ];
    let mut m = 0;
    while m < modes.len() {
        let cfg = DynamicEqBellConfig {
            sample_rate_hz: fs,
            threshold_db: -24.0,
            ratio: 4.0,
            max_dynamic_gain_db: -10.0,
            attack_ms: 1.0,
            release_ms: 20.0,
            stereo_link_mode: modes[m],
            sidechain_filter_mode: SidechainFilterMode::Bypass,
            ..DynamicEqBellConfig::default()
        };
        let mut proc = match DynamicEqBellProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => return,
        };
        let mut i = 0;
        while i < 1000 {
            let s = 0.6 * synthesize_sine_sample(1_000.0, fs, i);
            let out = proc.process_stereo_sample(s, 0.0, None);
            assert!(out.is_ok());
            i += 1;
        }
        assert!(proc.telemetry().is_active);
        proc.reset();
        assert!(!proc.telemetry().is_active);
        assert_eq!(proc.telemetry().peak_reduction_db, 0.0);
        m += 1;
    }
}
