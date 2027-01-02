use super::{
    CorrelationMonitor, FractionalDelayLine, HaasBranch, HaasPrecedenceWidener, HaasWidenerConfig,
    HaasWidenerError, InterpolationMode,
};

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize) -> f32 {
    let phase = core::f64::consts::TAU * freq_hz * (index as f64) / sample_rate_hz;
    phase.sin() as f32
}

#[test]
fn rejects_out_of_range_parameters_with_chinese_messages() {
    let mut cfg = HaasWidenerConfig::default();
    cfg.sample_rate_hz = 1000.0;
    let err = HaasPrecedenceWidener::new(cfg);
    assert!(matches!(err, Err(HaasWidenerError::InvalidSampleRate(_))));
    if let Err(e) = err {
        assert!(format!("{e}").contains("采样率无效"));
    }

    let mut cfg = HaasWidenerConfig::default();
    cfg.delay_ms = 0.5;
    let err = HaasPrecedenceWidener::new(cfg);
    assert!(matches!(err, Err(HaasWidenerError::InvalidDelayMs(_))));
    if let Err(e) = err {
        assert!(format!("{e}").contains("哈斯延迟时间无效"));
    }

    let mut cfg = HaasWidenerConfig::default();
    cfg.delay_ms = 40.0;
    assert!(matches!(
        HaasPrecedenceWidener::new(cfg),
        Err(HaasWidenerError::InvalidDelayMs(_))
    ));

    let mut cfg = HaasWidenerConfig::default();
    cfg.crossover_hz = 20.0;
    let err = HaasPrecedenceWidener::new(cfg);
    assert!(matches!(err, Err(HaasWidenerError::InvalidCrossoverHz(_))));
    if let Err(e) = err {
        assert!(format!("{e}").contains("低频分频点无效"));
    }

    let mut cfg = HaasWidenerConfig::default();
    cfg.mix = 1.5;
    assert!(matches!(
        HaasPrecedenceWidener::new(cfg),
        Err(HaasWidenerError::InvalidMix(_))
    ));

    let mut cfg = HaasWidenerConfig::default();
    cfg.output_trim_db = 20.0;
    assert!(matches!(
        HaasPrecedenceWidener::new(cfg),
        Err(HaasWidenerError::InvalidOutputTrimDb(_))
    ));

    let mut cfg = HaasWidenerConfig::default();
    cfg.correlation_window_ms = 1.0;
    assert!(matches!(
        HaasPrecedenceWidener::new(cfg),
        Err(HaasWidenerError::InvalidCorrelationWindowMs(_))
    ));

    let mut cfg = HaasWidenerConfig::default();
    cfg.warning_threshold = 2.0;
    assert!(matches!(
        HaasPrecedenceWidener::new(cfg),
        Err(HaasWidenerError::InvalidWarningThreshold(_))
    ));
}

#[test]
fn rejects_mismatched_buffer_lengths() {
    let Ok(mut widener) = HaasPrecedenceWidener::with_sample_rate(48_000.0) else {
        assert!(false);
        return;
    };
    let mut left = [0.0f32; 8];
    let mut right = [0.0f32; 7];
    let res = widener.process_buffers(&mut left, &mut right);
    assert!(matches!(
        res,
        Err(HaasWidenerError::BufferLengthMismatch {
            left_len: 8,
            right_len: 7
        })
    ));
    if let Err(e) = res {
        assert!(format!("{e}").contains("左右声道缓冲长度不一致"));
    }
}

#[test]
fn linear_delay_line_hits_exact_integer_and_fractional_impulse() {
    let mut dl = FractionalDelayLine::new();
    let mut out = [0.0f32; 16];
    for (idx, slot) in out.iter_mut().enumerate() {
        let inp = if idx == 0 { 1.0 } else { 0.0 };
        *slot = dl.process_sample(inp, 5.0, InterpolationMode::Linear);
    }
    assert!((out[5] - 1.0).abs() < 1.0e-6);
    assert!(out[4].abs() < 1.0e-6);
    assert!(out[6].abs() < 1.0e-6);

    dl.reset();
    for (idx, slot) in out.iter_mut().enumerate() {
        let inp = if idx == 0 { 1.0 } else { 0.0 };
        *slot = dl.process_sample(inp, 5.25, InterpolationMode::Linear);
    }
    assert!((out[5] - 0.75).abs() < 1.0e-6);
    assert!((out[6] - 0.25).abs() < 1.0e-6);
}

#[test]
fn allpass_delay_line_preserves_dc_unity_and_integer_delay() {
    let mut dl = FractionalDelayLine::new();
    let mut last = 0.0f32;
    for _ in 0..256 {
        last = dl.process_sample(1.0, 12.37, InterpolationMode::AllPass);
    }
    assert!((last - 1.0).abs() < 1.0e-5);

    dl.reset();
    let mut out = [0.0f32; 16];
    for (idx, slot) in out.iter_mut().enumerate() {
        let inp = if idx == 0 { 1.0 } else { 0.0 };
        *slot = dl.process_sample(inp, 6.0, InterpolationMode::AllPass);
    }
    assert!((out[6] - 1.0).abs() < 1.0e-6);
}

#[test]
fn bass_mono_bypass_keeps_sub_bass_centered_and_in_phase() {
    let cfg = HaasWidenerConfig {
        sample_rate_hz: 48_000.0,
        delay_ms: 15.0,
        branch: HaasBranch::Right,
        interpolation: InterpolationMode::Linear,
        bass_mono_enabled: true,
        crossover_hz: 200.0,
        mix: 1.0,
        output_trim_db: 0.0,
        invert_delayed_polarity: false,
        correlation_window_ms: 40.0,
        warning_threshold: 0.0,
    };
    let Ok(mut widener) = HaasPrecedenceWidener::new(cfg) else {
        assert!(false);
        return;
    };

    let mut diff_energy = 0.0f64;
    let mut left_energy = 0.0f64;
    for i in 0..4800 {
        let s = sine_sample(50.0, 48_000.0, i);
        let (l, r) = widener.process_frame(s, s);
        if i >= 2400 {
            let d = (l - r) as f64;
            diff_energy += d * d;
            left_energy += (l as f64) * (l as f64);
        }
    }
    let ratio = diff_energy / left_energy.max(1.0e-12);
    assert!(ratio < 0.01);
    let snap = widener.correlation_snapshot();
    assert!(snap.correlation > 0.99);
    assert!(!snap.phase_warning);
}

#[test]
fn haas_widens_high_frequency_signal_on_selected_branch() {
    let cfg = HaasWidenerConfig {
        sample_rate_hz: 48_000.0,
        delay_ms: 10.0,
        branch: HaasBranch::Left,
        interpolation: InterpolationMode::Linear,
        bass_mono_enabled: true,
        crossover_hz: 120.0,
        mix: 1.0,
        output_trim_db: 0.0,
        invert_delayed_polarity: false,
        correlation_window_ms: 50.0,
        warning_threshold: 0.0,
    };
    let Ok(mut widener) = HaasPrecedenceWidener::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left = [0.0f32; 1200];
    let mut right = [0.0f32; 1200];
    left[0] = 1.0;
    right[0] = 1.0;
    let res = widener.process_buffers(&mut left, &mut right);
    assert!(res.is_ok());

    let mut peak_l_idx = 0usize;
    let mut peak_l_val = 0.0f32;
    let mut peak_r_idx = 0usize;
    let mut peak_r_val = 0.0f32;
    for i in 0..1200 {
        if left[i].abs() > peak_l_val {
            peak_l_val = left[i].abs();
            peak_l_idx = i;
        }
        if right[i].abs() > peak_r_val {
            peak_r_val = right[i].abs();
            peak_r_idx = i;
        }
    }
    assert!(peak_r_idx < 5);
    assert!((470..=490).contains(&peak_l_idx));
}

#[test]
fn correlation_monitor_detects_in_phase_and_out_of_phase_signals() {
    let mut mon = CorrelationMonitor::new(48_000.0, 20.0, 0.0);
    for i in 0..4800 {
        let s = sine_sample(440.0, 48_000.0, i);
        mon.push(s, s);
    }
    let in_phase = mon.snapshot();
    assert!((in_phase.correlation - 1.0).abs() < 1.0e-4);
    assert!(!in_phase.phase_warning);

    mon.reset();
    for i in 0..4800 {
        let s = sine_sample(440.0, 48_000.0, i);
        mon.push(s, -s);
    }
    let out_phase = mon.snapshot();
    assert!((out_phase.correlation + 1.0).abs() < 1.0e-4);
    assert!(out_phase.phase_warning);
    assert!(out_phase.min_correlation < -0.99);
}

#[test]
fn high_sample_rate_35ms_delay_stays_within_buffer_capacity() {
    let cfg = HaasWidenerConfig {
        sample_rate_hz: 192_000.0,
        delay_ms: 35.0,
        branch: HaasBranch::Right,
        interpolation: InterpolationMode::AllPass,
        bass_mono_enabled: true,
        crossover_hz: 120.0,
        mix: 0.85,
        output_trim_db: -1.0,
        invert_delayed_polarity: false,
        correlation_window_ms: 50.0,
        warning_threshold: 0.0,
    };
    let Ok(mut widener) = HaasPrecedenceWidener::new(cfg) else {
        assert!(false);
        return;
    };
    assert!((widener.delay_samples() - 6720.0).abs() < 1.0e-6);
    let (l, r) = widener.process_frame(0.5, 0.5);
    assert!(l.is_finite() && r.is_finite());
    widener.reset();
    assert_eq!(widener.correlation_snapshot().correlation, 0.0);
}

#[test]
fn sanitizes_non_finite_inputs() {
    let Ok(mut widener) = HaasPrecedenceWidener::with_sample_rate(48_000.0) else {
        assert!(false);
        return;
    };
    let (l, r) = widener.process_frame(f32::NAN, f32::INFINITY);
    assert!(l.is_finite() && r.is_finite());
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
}
