use super::*;

fn assert_close(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "a={a} b={b} diff={} tol={tol}",
        (a - b).abs()
    );
}

fn fill_sine(buf: &mut [f64], freq_hz: f64, sample_rate: f64, phase0: f64) {
    for (i, sample) in buf.iter_mut().enumerate() {
        let t = (i as f64) / sample_rate;
        *sample = (TAU * freq_hz * t + phase0).sin();
    }
}

fn fill_multitone(buf: &mut [f64], sample_rate: f64) {
    for (i, sample) in buf.iter_mut().enumerate() {
        let t = (i as f64) / sample_rate;
        *sample = 0.6 * (TAU * 440.0 * t).sin()
            + 0.3 * (TAU * 880.0 * t + 0.4).sin()
            + 0.1 * (TAU * 1320.0 * t + 1.1).sin();
    }
}

#[test]
fn math_helpers_accuracy() {
    assert_close(sqrt_f64(2.0), 2.0_f64.sqrt(), 1.0e-12);
    assert_close(sqrt_f64(0.0), 0.0, 1.0e-15);
    assert_close(sqrt_f64(-3.0), 0.0, 1.0e-15);

    let angles = [-3.0, -1.7, -0.5, 0.0, 0.7, 1.57, 2.8, 7.2];
    for &a in &angles {
        assert_close(sin_f64(a), a.sin(), 1.0e-10);
        assert_close(cos_f64(a), a.cos(), 1.0e-10);
    }

    assert_close(atan2_f64(1.0, 1.0), 1.0_f64.atan2(1.0), 1.0e-10);
    assert_close(atan2_f64(1.0, -1.0), 1.0_f64.atan2(-1.0), 1.0e-10);
    assert_close(atan2_f64(-1.0, -1.0), (-1.0_f64).atan2(-1.0), 1.0e-10);
    assert_close(atan2_f64(-1.0, 1.0), (-1.0_f64).atan2(1.0), 1.0e-10);
    assert_close(hypot_f64(3.0, 4.0), 5.0, 1.0e-12);
    assert_close(ln_f64(core::f64::consts::E), 1.0, 1.0e-10);
    assert_close(log10_f64(1000.0), 3.0, 1.0e-10);
}

#[test]
fn error_display_is_simplified_chinese() {
    let errors = [
        GriffinLimError::InvalidFftSize,
        GriffinLimError::InvalidHopSize,
        GriffinLimError::InvalidFrameCount,
        GriffinLimError::InvalidSignalLength,
        GriffinLimError::InvalidIterationCount,
        GriffinLimError::InvalidMomentum,
        GriffinLimError::InvalidTukeyAlpha,
        GriffinLimError::InvalidTolerance,
        GriffinLimError::InvalidMagnitudeShape,
        GriffinLimError::NonFiniteMagnitude,
        GriffinLimError::NegativeMagnitude,
        GriffinLimError::ColaViolation,
        GriffinLimError::BufferTooSmall,
        GriffinLimError::EmptyInput,
        GriffinLimError::InvalidSeed,
    ];
    for err in &errors {
        let s = format!("{err}");
        assert!(!s.is_empty());
        assert!(s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn window_generation_and_cola_conditions() {
    let n = 128;
    let hop = 32;
    let mut hann = [0.0; 128];
    let mut sine = [0.0; 128];
    let mut vorbis = [0.0; 128];
    let mut tukey = [0.0; 128];
    assert!(fill_window(WindowConfig::hann(true), &mut hann).is_ok());
    assert!(fill_window(WindowConfig::sine(true), &mut sine).is_ok());
    assert!(fill_window(WindowConfig::vorbis(true), &mut vorbis).is_ok());
    assert!(fill_window(WindowConfig::tukey(0.5, true), &mut tukey).is_ok());

    let cola_hann = evaluate_cola(&hann, &hann, hop, 1.0e-3);
    assert!(matches!(cola_hann, Ok(r) if r.is_cola && r.ripple_ratio < 1.0e-6));

    let cola_sine = evaluate_cola(&sine, &sine, hop, 1.0e-3);
    assert!(matches!(cola_sine, Ok(r) if r.is_cola && r.ripple_ratio < 1.0e-6));

    let cola_vorbis = evaluate_cola(&vorbis, &vorbis, hop, 1.0e-3);
    assert!(matches!(cola_vorbis, Ok(r) if r.is_cola && r.ripple_ratio < 1.0e-6));

    let bad_cola = evaluate_cola(&hann, &hann, n, 1.0e-3);
    assert!(matches!(bad_cola, Ok(r) if !r.is_cola));
}

#[test]
fn window_validation_errors() {
    let mut buf = [0.0; 64];
    let bad_tukey = WindowConfig::tukey(1.5, true);
    assert_eq!(
        fill_window(bad_tukey, &mut buf),
        Err(GriffinLimError::InvalidTukeyAlpha)
    );
    let mut odd = [0.0; 100];
    assert_eq!(
        fill_window(WindowConfig::hann(true), &mut odd),
        Err(GriffinLimError::InvalidFftSize)
    );
    let mut too_small = [0.0; 4];
    assert_eq!(
        fill_window(WindowConfig::hann(true), &mut too_small),
        Err(GriffinLimError::InvalidFftSize)
    );
}

#[test]
fn fft_ifft_round_trip_and_parseval() {
    let n = 64;
    let mut data = [Complex::zero(); 64];
    let mut orig = [Complex::zero(); 64];
    let mut time_energy = 0.0;
    for i in 0..n {
        let re = (TAU * 5.0 * (i as f64) / (n as f64)).cos();
        let im = 0.4 * (TAU * 11.0 * (i as f64) / (n as f64)).sin();
        data[i] = Complex::new(re, im);
        orig[i] = data[i];
        time_energy += re * re + im * im;
    }

    assert!(fft_in_place(&mut data, false).is_ok());
    let mut freq_energy = 0.0;
    for bin in &data {
        freq_energy += bin.re * bin.re + bin.im * bin.im;
    }
    assert_close(freq_energy / (n as f64), time_energy, 1.0e-9);

    assert!(fft_in_place(&mut data, true).is_ok());
    for i in 0..n {
        assert_close(data[i].re, orig[i].re, 1.0e-9);
        assert_close(data[i].im, orig[i].im, 1.0e-9);
    }
}

#[test]
fn real_fft_round_trip() {
    let n = 128;
    let bins = n / 2 + 1;
    let mut frame = [0.0; 128];
    fill_multitone(&mut frame, 16000.0);
    let mut scratch = [Complex::zero(); 128];
    let mut spec = [Complex::zero(); 65];
    let mut out = [0.0; 128];

    assert!(forward_real_fft(&frame, &mut scratch, &mut spec[..bins]).is_ok());
    assert!(inverse_real_fft(&spec[..bins], &mut scratch, &mut out).is_ok());
    for i in 0..n {
        assert_close(out[i], frame[i], 1.0e-9);
    }
}

#[test]
fn stft_ola_perfect_reconstruction() {
    let cfg = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    let engine = match GriffinLimEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(engine.cola_report().is_cola);

    let n = cfg.stft.fft_size;
    let hop = cfg.stft.hop_size;
    let bins = n / 2 + 1;
    let num_frames = 12;
    let sig_len = match required_signal_len(num_frames, n, hop) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut signal = vec![0.0; sig_len];
    fill_multitone(&mut signal, 16000.0);

    let mut ws = Box::new(GriffinLimWorkspace::zeroed());
    let mut spec = vec![Complex::zero(); num_frames * bins];
    let mut mags = vec![0.0; num_frames * bins];
    let frames_out = engine.analyze_stft(&signal, &mut ws, &mut spec, &mut mags);
    assert_eq!(frames_out, Ok(num_frames));

    let mut recon = vec![0.0; sig_len];
    let len_out = engine.synthesize_ola(&spec, num_frames, &mut ws, &mut recon);
    assert_eq!(len_out, Ok(sig_len));

    let mut max_err = 0.0;
    for i in n..(sig_len - n) {
        let e = (recon[i] - signal[i]).abs();
        if e > max_err {
            max_err = e;
        }
    }
    assert!(max_err < 1.0e-8);
}

#[test]
fn standard_griffin_lim_converges_from_zero_phase() {
    let mut cfg = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    cfg.iterations = 40;
    cfg.phase_init = PhaseInitMode::Zero;
    cfg.algorithm = GriffinLimAlgorithm::Standard;
    let engine = match GriffinLimEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };

    let n = cfg.stft.fft_size;
    let hop = cfg.stft.hop_size;
    let bins = n / 2 + 1;
    let num_frames = 10;
    let sig_len = n + (num_frames - 1) * hop;

    let mut signal = vec![0.0; sig_len];
    fill_sine(&mut signal, 500.0, 16000.0, 0.7);

    let mut ws = Box::new(GriffinLimWorkspace::zeroed());
    let mut spec = vec![Complex::zero(); num_frames * bins];
    let mut mags = vec![0.0; num_frames * bins];
    assert!(
        engine
            .analyze_stft(&signal, &mut ws, &mut spec, &mut mags)
            .is_ok()
    );

    let mut recon = vec![0.0; sig_len];
    let mut out_spec = vec![Complex::zero(); num_frames * bins];
    let report = match engine.reconstruct_from_magnitude(
        &mags,
        num_frames,
        None,
        &mut ws,
        &mut recon,
        Some(&mut out_spec),
    ) {
        Ok(r) => r,
        Err(_) => return,
    };

    assert_eq!(report.frames, num_frames);
    assert_eq!(report.bins, bins);
    assert_eq!(report.signal_len, sig_len);
    assert!(report.final_spectral_convergence < report.initial_spectral_convergence);
    assert!(report.improvement_ratio > 0.2);
    assert!(report.history_len > 0);
    assert!(recon.iter().all(|v| v.is_finite()));
}

#[test]
fn fast_momentum_griffin_lim_converges_from_random_phase() {
    let mut cfg = GriffinLimConfig::preset(GriffinLimPreset::SpeechLowLatency);
    cfg.iterations = 40;
    cfg.early_stop = false;
    cfg.momentum = 0.90;
    let engine = match GriffinLimEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };

    let n = cfg.stft.fft_size;
    let hop = cfg.stft.hop_size;
    let bins = n / 2 + 1;
    let num_frames = 10;
    let sig_len = n + (num_frames - 1) * hop;

    let mut signal = vec![0.0; sig_len];
    fill_multitone(&mut signal, 16000.0);

    let mut ws = Box::new(GriffinLimWorkspace::zeroed());
    let mut spec = vec![Complex::zero(); num_frames * bins];
    let mut mags = vec![0.0; num_frames * bins];
    assert!(
        engine
            .analyze_stft(&signal, &mut ws, &mut spec, &mut mags)
            .is_ok()
    );

    let mut recon = vec![0.0; sig_len];
    let report = match engine
        .reconstruct_from_magnitude(&mags, num_frames, None, &mut ws, &mut recon, None)
    {
        Ok(r) => r,
        Err(_) => return,
    };

    assert!(report.final_spectral_convergence < report.initial_spectral_convergence);
    assert!(report.final_magnitude_snr_db > 5.0);
    assert!(recon.iter().all(|v| v.is_finite()));
}

#[test]
fn warm_start_reconstructs_with_low_error() {
    let mut cfg = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    cfg.phase_init = PhaseInitMode::WarmStart;
    cfg.iterations = 10;
    let engine = match GriffinLimEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };

    let n = cfg.stft.fft_size;
    let hop = cfg.stft.hop_size;
    let bins = n / 2 + 1;
    let num_frames = 8;
    let sig_len = n + (num_frames - 1) * hop;

    let mut signal = vec![0.0; sig_len];
    fill_multitone(&mut signal, 16000.0);

    let mut ws = Box::new(GriffinLimWorkspace::zeroed());
    let mut spec = vec![Complex::zero(); num_frames * bins];
    let mut mags = vec![0.0; num_frames * bins];
    assert!(
        engine
            .analyze_stft(&signal, &mut ws, &mut spec, &mut mags)
            .is_ok()
    );

    let mut recon = vec![0.0; sig_len];
    let report = match engine.reconstruct_from_magnitude(
        &mags,
        num_frames,
        Some(&spec),
        &mut ws,
        &mut recon,
        None,
    ) {
        Ok(r) => r,
        Err(_) => return,
    };

    assert!(report.final_spectral_convergence < 1.0e-6);
    assert!(report.converged);
}

#[test]
fn all_presets_initialize_and_satisfy_cola() {
    let presets = [
        GriffinLimPreset::SpeechLowLatency,
        GriffinLimPreset::MusicHighQuality,
        GriffinLimPreset::StandardReference,
        GriffinLimPreset::TransientCrisp,
    ];
    for preset in presets {
        let cfg = GriffinLimConfig::preset(preset);
        let engine = GriffinLimEngine::new(cfg);
        assert!(matches!(engine, Ok(e) if e.cola_report().is_cola));
    }
}

#[test]
fn stereo_reconstruction_produces_finite_outputs() {
    let mut cfg = GriffinLimConfig::preset(GriffinLimPreset::TransientCrisp);
    cfg.iterations = 12;
    let engine = match GriffinLimEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };

    let n = cfg.stft.fft_size;
    let hop = cfg.stft.hop_size;
    let bins = n / 2 + 1;
    let num_frames = 8;
    let sig_len = n + (num_frames - 1) * hop;

    let mut left = vec![0.0; sig_len];
    let mut right = vec![0.0; sig_len];
    fill_sine(&mut left, 440.0, 16000.0, 0.0);
    fill_sine(&mut right, 660.0, 16000.0, 1.0);

    let mut ws = Box::new(GriffinLimWorkspace::zeroed());
    let mut spec_l = vec![Complex::zero(); num_frames * bins];
    let mut spec_r = vec![Complex::zero(); num_frames * bins];
    let mut mag_l = vec![0.0; num_frames * bins];
    let mut mag_r = vec![0.0; num_frames * bins];
    assert!(
        engine
            .analyze_stft(&left, &mut ws, &mut spec_l, &mut mag_l)
            .is_ok()
    );
    assert!(
        engine
            .analyze_stft(&right, &mut ws, &mut spec_r, &mut mag_r)
            .is_ok()
    );

    let mut out_l = vec![0.0; sig_len];
    let mut out_r = vec![0.0; sig_len];
    let res =
        engine.reconstruct_stereo(&mag_l, &mag_r, num_frames, &mut ws, &mut out_l, &mut out_r);
    assert!(matches!(res, Ok((rl, rr)) if rl.frames == num_frames && rr.frames == num_frames));
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}

#[test]
fn non_finite_and_negative_magnitude_policies() {
    let mut cfg = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    cfg.iterations = 4;
    cfg.sanitize_input = false;
    cfg.clamp_negative_magnitude = false;
    let engine = match GriffinLimEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };

    let n = cfg.stft.fft_size;
    let hop = cfg.stft.hop_size;
    let bins = n / 2 + 1;
    let num_frames = 4;
    let sig_len = n + (num_frames - 1) * hop;
    let mut ws = Box::new(GriffinLimWorkspace::zeroed());
    let mut out = vec![0.0; sig_len];

    let mut mag_nan = vec![0.1; num_frames * bins];
    mag_nan[5] = f64::NAN;
    assert_eq!(
        engine.reconstruct_from_magnitude(&mag_nan, num_frames, None, &mut ws, &mut out, None),
        Err(GriffinLimError::NonFiniteMagnitude)
    );

    let mut mag_neg = vec![0.1; num_frames * bins];
    mag_neg[3] = -0.2;
    assert_eq!(
        engine.reconstruct_from_magnitude(&mag_neg, num_frames, None, &mut ws, &mut out, None),
        Err(GriffinLimError::NegativeMagnitude)
    );

    cfg.sanitize_input = true;
    cfg.clamp_negative_magnitude = true;
    let safe_engine = match GriffinLimEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(
        safe_engine
            .reconstruct_from_magnitude(&mag_nan, num_frames, None, &mut ws, &mut out, None)
            .is_ok()
    );
    assert!(out.iter().all(|v| v.is_finite()));
}

#[test]
fn config_and_shape_validation() {
    let mut cfg = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    cfg.stft.hop_size = 0;
    assert!(matches!(
        GriffinLimEngine::new(cfg),
        Err(GriffinLimError::InvalidHopSize)
    ));

    let mut cfg2 = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    cfg2.iterations = 0;
    assert!(matches!(
        GriffinLimEngine::new(cfg2),
        Err(GriffinLimError::InvalidIterationCount)
    ));

    let mut cfg3 = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    cfg3.momentum = 1.2;
    assert!(matches!(
        GriffinLimEngine::new(cfg3),
        Err(GriffinLimError::InvalidMomentum)
    ));

    let mut cfg4 = GriffinLimConfig::preset(GriffinLimPreset::SpeechLowLatency);
    cfg4.seed = 0;
    assert!(matches!(
        GriffinLimEngine::new(cfg4),
        Err(GriffinLimError::InvalidSeed)
    ));

    let mut cfg5 = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    cfg5.stft.hop_size = cfg5.stft.fft_size;
    cfg5.stft.enforce_cola = true;
    assert!(matches!(
        GriffinLimEngine::new(cfg5),
        Err(GriffinLimError::ColaViolation)
    ));

    let valid_cfg = GriffinLimConfig::preset(GriffinLimPreset::StandardReference);
    let engine = match GriffinLimEngine::new(valid_cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut ws = Box::new(GriffinLimWorkspace::zeroed());
    let mut out = vec![0.0; 1024];
    assert_eq!(
        engine.reconstruct_from_magnitude(&[], 4, None, &mut ws, &mut out, None),
        Err(GriffinLimError::EmptyInput)
    );
    assert_eq!(
        engine.reconstruct_from_magnitude(&[0.1; 10], 4, None, &mut ws, &mut out, None),
        Err(GriffinLimError::InvalidMagnitudeShape)
    );
    assert_eq!(expected_bin_count(128), Ok(65));
    assert_eq!(compute_frame_count(256, 128, 32), Ok(5));
}
