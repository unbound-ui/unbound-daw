use super::*;

#[test]
fn config_validation_rejects_out_of_bounds_with_zh_messages() {
    let mut cfg = WidenerConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(WidenerError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    cfg = WidenerConfig::default();
    cfg.bass_mono_freq_hz = 25_000.0;
    assert_eq!(
        cfg.validate().err(),
        Some(WidenerError::InvalidCrossoverFreq)
    );

    cfg = WidenerConfig::default();
    cfg.harmonic_high_cut_hz = 100.0;
    assert_eq!(
        cfg.validate().err(),
        Some(WidenerError::InvalidHarmonicCutoff)
    );

    cfg = WidenerConfig::default();
    cfg.width = 3.0;
    assert_eq!(cfg.validate().err(), Some(WidenerError::InvalidWidth));

    cfg = WidenerConfig::default();
    cfg.even_drive = f32::NAN;
    assert_eq!(cfg.validate().err(), Some(WidenerError::InvalidDrive));

    cfg = WidenerConfig::default();
    cfg.min_correlation = -1.5;
    assert_eq!(
        cfg.validate().err(),
        Some(WidenerError::InvalidCorrelationThreshold)
    );
}

#[test]
fn ms_encode_decode_roundtrip_is_accurate() {
    let samples = [(0.5_f32, -0.25_f32), (0.8, 0.8), (-0.7, 0.3), (0.0, 0.0)];
    for (l, r) in samples {
        let (m, s) = encode_ms(l, r);
        let (dl, dr) = decode_ms(m, s);
        assert!(abs_f32(dl - l) < 1.0e-5);
        assert!(abs_f32(dr - r) < 1.0e-5);
    }
}

#[test]
fn even_harmonic_widener_creates_stereo_energy_from_mono_high_signal() {
    let cfg = WidenerConfig {
        harmonic_mix: 0.65,
        even_drive: 0.75,
        width: 1.5,
        smoothing_ms: 0.0,
        harmonic_mode: HarmonicMode::EvenAsymmetric,
        ..WidenerConfig::default()
    };
    let mut proc_unit = match StereoHarmonicWidener::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    let sr = 48_000.0_f32;
    let freq = 2_000.0_f32;
    for i in 0..left.len() {
        let phase = (i as f32 * freq / sr) % 1.0;
        let tri = if phase < 0.5 {
            4.0 * phase - 1.0
        } else {
            3.0 - 4.0 * phase
        };
        let v = 0.45 * tri;
        left[i] = v;
        right[i] = v;
    }
    let tel = match proc_unit.process_block(&mut left, &mut right) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    assert!(tel.side_rms > 0.005);
    assert!(tel.harmonic_energy > 0.005);
    assert_eq!(tel.processed_frames, 512);
}

#[test]
fn mono_sum_preserves_mid_and_cancels_side() {
    let cfg = WidenerConfig {
        harmonic_mix: 0.5,
        even_drive: 0.5,
        width: 1.6,
        output_gain_db: 0.0,
        smoothing_ms: 0.0,
        mono_guard_mode: MonoGuardMode::Off,
        ..WidenerConfig::default()
    };
    let mut proc_unit = match StereoHarmonicWidener::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let (ol, or) = proc_unit.process_frame(0.4, 0.4);
    let mono_out = (ol + or) * 0.5;
    let target_mid = soft_tanh(0.4);
    assert!(abs_f32(mono_out - target_mid) < 0.05);
}

#[test]
fn bass_mono_crossover_suppresses_low_frequency_side() {
    let cfg = WidenerConfig {
        bass_mono_freq_hz: 200.0,
        harmonic_mix: 0.0,
        width: 1.8,
        smoothing_ms: 0.0,
        mono_guard_mode: MonoGuardMode::Off,
        ..WidenerConfig::default()
    };
    let mut proc_unit = match StereoHarmonicWidener::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut max_diff = 0.0_f32;
    for _ in 0..4000 {
        let (ol, or) = proc_unit.process_frame(0.5, -0.5);
        max_diff = abs_f32(ol - or);
    }
    assert!(max_diff < 0.05);
}

#[test]
fn mono_guard_narrows_out_of_phase_material() {
    let cfg = WidenerConfig {
        bass_mono_freq_hz: 40.0,
        harmonic_mix: 0.0,
        width: 2.0,
        smoothing_ms: 0.0,
        mono_guard_mode: MonoGuardMode::HardFoldSafe,
        min_correlation: 0.2,
        guard_strength: 1.0,
        ..WidenerConfig::default()
    };
    let mut proc_unit = match StereoHarmonicWidener::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut left = [0.0_f32; 4096];
    let mut right = [0.0_f32; 4096];
    for i in 0..left.len() {
        let s = if (i / 12) % 2 == 0 { 0.4_f32 } else { -0.4_f32 };
        left[i] = s;
        right[i] = -s;
    }
    let tel = match proc_unit.process_block(&mut left, &mut right) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    assert!(tel.correlation < 0.0);
    assert!(tel.guard_attenuation > 0.9);
    assert!(tel.effective_width < 0.2);
}

#[test]
fn non_finite_inputs_are_sanitized_and_counted() {
    let cfg = WidenerConfig::default();
    let mut proc_unit = match StereoHarmonicWidener::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let (l, r) = proc_unit.process_frame(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert_eq!(proc_unit.telemetry().non_finite_sanitized, 2);
}

#[test]
fn bypass_and_buffer_errors_behave_correctly() {
    let cfg = WidenerConfig {
        bypass: true,
        smoothing_ms: 0.0,
        ..WidenerConfig::default()
    };
    let mut proc_unit = match StereoHarmonicWidener::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let (l, r) = proc_unit.process_frame(0.25, -0.35);
    assert!(abs_f32(l - 0.25) < 1.0e-6);
    assert!(abs_f32(r + 0.35) < 1.0e-6);

    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    assert_eq!(
        proc_unit.process_block(&mut empty_l, &mut empty_r).err(),
        Some(WidenerError::EmptyBuffer)
    );

    let mut short_l = [0.1_f32; 4];
    let mut long_r = [0.1_f32; 8];
    assert_eq!(
        proc_unit.process_block(&mut short_l, &mut long_r).err(),
        Some(WidenerError::BufferLengthMismatch)
    );
}
