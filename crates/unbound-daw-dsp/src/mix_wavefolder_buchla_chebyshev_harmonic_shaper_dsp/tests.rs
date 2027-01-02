use super::*;

#[test]
fn default_config_is_valid() {
    let cfg = BuchlaChebyshevConfig::default();
    assert!(cfg.validate().is_ok());
    assert!(WavefolderShaperMono::new(cfg).is_ok());
    assert!(WavefolderShaperStereo::new(cfg).is_ok());
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.sample_rate = 100.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(WavefolderError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message().contains("采样率"));
    }

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.drive_db = 99.0;
    assert_eq!(cfg.validate().err(), Some(WavefolderError::InvalidDrive));

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.fold_threshold = 0.0;
    assert_eq!(
        cfg.validate().err(),
        Some(WavefolderError::InvalidThreshold)
    );

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.fold_stages = 0;
    assert_eq!(cfg.validate().err(), Some(WavefolderError::InvalidStages));

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.asymmetry = 1.5;
    assert_eq!(
        cfg.validate().err(),
        Some(WavefolderError::InvalidAsymmetry)
    );

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.even_gain = 3.0;
    assert_eq!(
        cfg.validate().err(),
        Some(WavefolderError::InvalidHarmonicGain)
    );

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.chebyshev_blend = -0.1;
    assert_eq!(cfg.validate().err(), Some(WavefolderError::InvalidBlend));

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.wet_mix = 1.2;
    assert_eq!(cfg.validate().err(), Some(WavefolderError::InvalidMix));

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.output_trim = -1.0;
    assert_eq!(
        cfg.validate().err(),
        Some(WavefolderError::InvalidOutputTrim)
    );

    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.dc_block_hz = cfg.sample_rate * 0.5;
    assert_eq!(cfg.validate().err(), Some(WavefolderError::InvalidCutoff));
}

#[test]
fn pure_math_helpers_accuracy() {
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(FRAC_PI_2) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(PI) + 1.0) < 1.0e-10);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(LN_2) - 2.0) < 1.0e-10);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(tanh_f64(10.0) - 1.0) < 1.0e-8);
    assert!(abs_f64(tanh_f64(-10.0) + 1.0) < 1.0e-8);
    assert!(abs_f64(sqrt_f64(9.0) - 3.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(20.0) - 10.0) < 1.0e-8);
}

#[test]
fn antiderivatives_match_numerical_derivatives() {
    let h = 1.0e-5;
    let points = [-1.8, -0.75, -0.1, 0.0, 0.15, 0.65, 1.5];
    let topologies = [
        FoldTopology::BuchlaParallel,
        FoldTopology::TriangleFold,
        FoldTopology::SineFold,
    ];
    for topo in topologies {
        for &x in &points {
            let f_num = (eval_folder_antideriv(x + h, topo, 5, 0.75)
                - eval_folder_antideriv(x - h, topo, 5, 0.75))
                / (2.0 * h);
            let f_exact = eval_folder(x, topo, 5, 0.75);
            assert!(abs_f64(f_num - f_exact) < 1.0e-4);
        }
    }

    let weights = [0.6, 0.5, 0.4, 0.3, 0.25, 0.15, 0.1];
    let c_points = [-0.85, -0.4, -0.05, 0.1, 0.45, 0.85];
    for &x in &c_points {
        let f_num = (chebyshev_antideriv(x + h, &weights, 0.7, 0.8, true)
            - chebyshev_antideriv(x - h, &weights, 0.7, 0.8, true))
            / (2.0 * h);
        let f_exact = chebyshev_eval(x, &weights, 0.7, 0.8, true);
        assert!(abs_f64(f_num - f_exact) < 1.0e-4);
    }
}

#[test]
fn chebyshev_even_and_odd_harmonic_separation() {
    let sr = 48_000.0;
    let freq = 1_000.0;
    let n = 480usize;

    let mut cfg_even = BuchlaChebyshevConfig::default();
    cfg_even.sample_rate = sr;
    cfg_even.drive_db = 0.0;
    cfg_even.even_gain = 1.0;
    cfg_even.odd_gain = 0.0;
    cfg_even.harmonic_weights = [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    cfg_even.chebyshev_blend = 1.0;
    cfg_even.dc_block_hz = 0.0;
    cfg_even.adaa_enabled = false;
    cfg_even.output_trim = 1.0;

    let mut proc_even = match WavefolderShaperMono::new(cfg_even) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut buf_even = [0.0; 480];
    let mut i = 0usize;
    while i < n {
        buf_even[i] = sin_f64(TAU * freq * (i as f64) / sr);
        i += 1;
    }
    assert!(proc_even.process_block(&mut buf_even).is_ok());
    let h2_even = measure_harmonic_ratio(&buf_even, sr, freq, 2);
    let h3_even = measure_harmonic_ratio(&buf_even, sr, freq, 3);
    assert!(h2_even > 0.25);
    assert!(h3_even < 0.05);

    let mut cfg_odd = cfg_even;
    cfg_odd.even_gain = 0.0;
    cfg_odd.odd_gain = 1.0;
    cfg_odd.harmonic_weights = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    let mut proc_odd = match WavefolderShaperMono::new(cfg_odd) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut buf_odd = [0.0; 480];
    let mut j = 0usize;
    while j < n {
        buf_odd[j] = sin_f64(TAU * freq * (j as f64) / sr);
        j += 1;
    }
    assert!(proc_odd.process_block(&mut buf_odd).is_ok());
    let h2_odd = measure_harmonic_ratio(&buf_odd, sr, freq, 2);
    let h3_odd = measure_harmonic_ratio(&buf_odd, sr, freq, 3);
    assert!(h3_odd > 0.25);
    assert!(h2_odd < 0.05);
}

#[test]
fn buchla_wavefolder_adds_rich_harmonics_and_dc_blocker_controls_offset() {
    let sr = 48_000.0;
    let freq = 400.0;
    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.sample_rate = sr;
    cfg.drive_db = 14.0;
    cfg.fold_topology = FoldTopology::BuchlaParallel;
    cfg.chebyshev_blend = 0.0;
    cfg.asymmetry = 0.6;
    cfg.dc_block_hz = 25.0;
    cfg.adaa_enabled = true;

    let mut proc = match WavefolderShaperMono::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut buf = [0.0; 4800];
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = 0.8 * sin_f64(TAU * freq * (i as f64) / sr);
        i += 1;
    }
    assert!(proc.process_block(&mut buf).is_ok());
    let tail = &buf[2400..];
    let metrics = match analyze_signal(tail) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(metrics.rms > 0.05);
    assert!(abs_f64(metrics.dc_offset) < 0.05);
    let h3 = measure_harmonic_ratio(tail, sr, freq, 3);
    assert!(h3 > 0.01);
}

#[test]
fn stereo_processor_and_error_guards() {
    let cfg = BuchlaChebyshevConfig::default();
    let mut stereo = match WavefolderShaperStereo::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut left = [0.1, 0.3, -0.2, 0.5];
    let mut right = [0.1, 0.3, -0.2, 0.5];
    assert!(stereo.process_block(&mut left, &mut right).is_ok());
    let mut i = 0usize;
    while i < left.len() {
        assert!(abs_f64(left[i] - right[i]) < 1.0e-12);
        i += 1;
    }

    let mut short_right = [0.1, 0.2];
    assert_eq!(
        stereo.process_block(&mut left, &mut short_right).err(),
        Some(WavefolderError::ChannelMismatch)
    );
    assert_eq!(
        stereo.process_frame(f64::NAN, 0.0).err(),
        Some(WavefolderError::NonFiniteInput)
    );

    let mut mono = match WavefolderShaperMono::new(cfg) {
        Ok(m) => m,
        Err(_) => return,
    };
    let mut buf_f32 = [0.0f32, 0.25, -0.5, 0.75];
    assert!(mono.process_block_f32(&mut buf_f32).is_ok());
    for &s in &buf_f32 {
        assert!(s.is_finite());
    }
}

#[test]
fn adaa_handles_constant_and_tiny_steps_without_nan() {
    let mut cfg = BuchlaChebyshevConfig::default();
    cfg.adaa_enabled = true;
    cfg.fold_topology = FoldTopology::TriangleFold;
    cfg.chebyshev_blend = 0.5;
    let mut proc = match WavefolderShaperMono::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let samples = [0.5, 0.5, 0.5 + 1.0e-7, 0.5 - 1.0e-7, 0.5, -0.5, -0.5, 0.0];
    for &s in &samples {
        let y = match proc.process_sample(s) {
            Ok(v) => v,
            Err(_) => return,
        };
        assert!(y.is_finite());
    }
}
