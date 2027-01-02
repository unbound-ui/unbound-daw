use super::*;
use core::f32::consts::PI;

fn dft_magnitude(samples: &[f32], sample_rate: f32, target_hz: f32) -> f32 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let omega = 2.0 * (PI as f64) * (target_hz as f64) / (sample_rate as f64);
    for (idx, sample) in samples.iter().enumerate() {
        let angle = omega * (idx as f64);
        re += (*sample as f64) * angle.cos();
        im -= (*sample as f64) * angle.sin();
    }
    let scale = 2.0 / (n as f64);
    ((re * re + im * im).sqrt() * scale) as f32
}

fn measure_mean(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|v| *v as f64).sum();
    (sum / (samples.len() as f64)) as f32
}

fn render_sine_wave(
    processor: &mut TapeHysteresisBiasProcessor,
    freq_hz: f32,
    amp: f32,
    total_frames: usize,
    settle_frames: usize,
) -> Vec<f32> {
    let sr = processor.config().sample_rate_hz;
    let mut out = Vec::with_capacity(total_frames.saturating_sub(settle_frames));
    for i in 0..total_frames {
        let phase = 2.0 * PI * freq_hz * (i as f32) / sr;
        let y = processor.process_sample_mono(phase.sin() * amp);
        if i >= settle_frames {
            out.push(y);
        }
    }
    out
}

#[test]
fn config_validation_and_chinese_errors() {
    let mut cfg = TapeHysteresisConfig::default();
    assert!(cfg.validate().is_ok());

    let cases: [fn(&mut TapeHysteresisConfig); 11] = [
        |c| c.sample_rate_hz = 100.0,
        |c| c.drive_db = 99.0,
        |c| c.bias = 2.0,
        |c| c.hysteresis = -0.1,
        |c| c.even_harmonic = 1.5,
        |c| c.head_bump_hz = 10.0,
        |c| c.head_bump_db = 20.0,
        |c| c.hf_rolloff_hz = 30000.0,
        |c| c.output_trim_db = -40.0,
        |c| c.mix = 1.2,
        |c| c.oversampling = 3,
    ];

    for mutate in cases {
        let mut bad = TapeHysteresisConfig::default();
        mutate(&mut bad);
        let err = match bad.validate() {
            Ok(()) => {
                assert!(false);
                continue;
            }
            Err(e) => e,
        };
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert_eq!(format!("{err}"), msg);
    }

    cfg.sample_rate_hz = f32::NAN;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidSampleRate));
}

#[test]
fn speed_presets_have_ordered_hf_rolloff() {
    let s75 = TapeHysteresisConfig::from_speed(48000.0, TapeSpeed::Ips7_5);
    let s15 = TapeHysteresisConfig::from_speed(48000.0, TapeSpeed::Ips15);
    let s30 = TapeHysteresisConfig::from_speed(48000.0, TapeSpeed::Ips30);
    assert!(s75.validate().is_ok());
    assert!(s15.validate().is_ok());
    assert!(s30.validate().is_ok());
    assert!(s75.hf_rolloff_hz < s15.hf_rolloff_hz);
    assert!(s15.hf_rolloff_hz < s30.hf_rolloff_hz);
}

#[test]
fn silence_stays_silent_and_nan_sanitizes() {
    let mut proc = match TapeHysteresisBiasProcessor::new(TapeHysteresisConfig::default()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for _ in 0..256 {
        let y = proc.process_sample_mono(0.0);
        assert!(y.is_finite());
        assert!(y.abs() < 1e-6);
    }
    let y_nan = proc.process_sample_mono(f32::NAN);
    let y_inf = proc.process_sample_mono(f32::INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert_eq!(proc.telemetry().nan_sanitized_count, 2);
}

#[test]
fn bias_and_even_harmonic_boost_second_harmonic() {
    let sr = 48000.0;
    let base_cfg = TapeHysteresisConfig {
        sample_rate_hz: sr,
        drive_db: 10.0,
        bias: 0.0,
        hysteresis: 0.4,
        even_harmonic: 0.0,
        head_bump_hz: 80.0,
        head_bump_db: 0.0,
        hf_rolloff_hz: 20000.0,
        output_trim_db: 0.0,
        mix: 1.0,
        oversampling: 2,
    };
    let biased_cfg = TapeHysteresisConfig {
        bias: 0.55,
        even_harmonic: 0.75,
        ..base_cfg
    };

    let mut p_sym = match TapeHysteresisBiasProcessor::new(base_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p_bias = match TapeHysteresisBiasProcessor::new(biased_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let sym_out = render_sine_wave(&mut p_sym, 1000.0, 0.55, 4800, 960);
    let bias_out = render_sine_wave(&mut p_bias, 1000.0, 0.55, 4800, 960);

    let h2_sym = dft_magnitude(&sym_out, sr, 2000.0);
    let h2_bias = dft_magnitude(&bias_out, sr, 2000.0);
    let h3_bias = dft_magnitude(&bias_out, sr, 3000.0);

    assert!(h2_bias > h2_sym * 3.0);
    assert!(h2_bias > 0.02);
    assert!(h3_bias > 0.005);
    assert!(measure_mean(&bias_out).abs() < 0.02);
}

#[test]
fn hysteresis_produces_path_dependent_loop() {
    let cfg = TapeHysteresisConfig {
        sample_rate_hz: 48000.0,
        drive_db: 12.0,
        bias: 0.0,
        hysteresis: 0.85,
        even_harmonic: 0.0,
        head_bump_db: 0.0,
        hf_rolloff_hz: 20000.0,
        oversampling: 1,
        ..TapeHysteresisConfig::default()
    };
    let mut proc = match TapeHysteresisBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for i in 0..64 {
        let _ = proc.process_sample_mono((i as f32) / 64.0);
    }
    let mag_after_up = proc.telemetry().max_magnetization;
    let out_falling = proc.process_sample_mono(0.0);

    proc.reset();
    for i in 0..64 {
        let _ = proc.process_sample_mono(-((i as f32) / 64.0));
    }
    let out_rising = proc.process_sample_mono(0.0);

    assert!(mag_after_up > 0.5);
    assert!((out_falling - out_rising).abs() > 0.05);
}

#[test]
fn hf_rolloff_and_head_bump_shape_spectrum() {
    let sr = 48000.0;
    let cfg = TapeHysteresisConfig {
        sample_rate_hz: sr,
        drive_db: 0.0,
        bias: 0.0,
        hysteresis: 0.1,
        even_harmonic: 0.0,
        head_bump_hz: 85.0,
        head_bump_db: 5.0,
        hf_rolloff_hz: 6000.0,
        output_trim_db: 0.0,
        mix: 1.0,
        oversampling: 2,
    };
    let mut proc = match TapeHysteresisBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let low_out = render_sine_wave(&mut proc, 85.0, 0.2, 12000, 2400);
    proc.reset();
    let mid_out = render_sine_wave(&mut proc, 1000.0, 0.2, 4800, 960);
    proc.reset();
    let high_out = render_sine_wave(&mut proc, 16000.0, 0.2, 4800, 960);

    let low_mag = dft_magnitude(&low_out, sr, 85.0);
    let mid_mag = dft_magnitude(&mid_out, sr, 1000.0);
    let high_mag = dft_magnitude(&high_out, sr, 16000.0);

    assert!(low_mag > mid_mag * 1.25);
    assert!(high_mag < mid_mag * 0.25);
}

#[test]
fn mix_zero_bypasses_and_buffers_match() {
    let cfg = TapeHysteresisConfig {
        mix: 0.0,
        ..TapeHysteresisConfig::default()
    };
    let mut proc = match TapeHysteresisBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.0, 0.25, -0.5, 0.75, -0.1, 0.33];
    let mut output = [0.0; 6];
    assert!(proc.process_mono_buffer(&input, &mut output).is_ok());
    for (a, b) in input.iter().zip(output.iter()) {
        assert!((*a - *b).abs() < 1e-6);
    }

    let mut short_out = [0.0; 4];
    assert_eq!(
        proc.process_mono_buffer(&input, &mut short_out),
        Err(TapeHysteresisError::BufferMismatch)
    );
    assert_eq!(
        proc.process_interleaved(3, &input, &mut output),
        Err(TapeHysteresisError::InvalidChannelCount)
    );
    let mut odd = [0.0; 5];
    assert_eq!(
        proc.process_stereo_interleaved_in_place(&mut odd),
        Err(TapeHysteresisError::BufferMismatch)
    );
}

#[test]
fn stereo_planar_and_interleaved_replay_deterministically() {
    let cfg = TapeHysteresisConfig::from_speed(48000.0, TapeSpeed::Ips7_5);
    let mut p1 = match TapeHysteresisBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p2 = match TapeHysteresisBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let in_l = [0.1, 0.4, -0.3, 0.6];
    let in_r = [-0.2, 0.3, 0.5, -0.4];
    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 4];
    assert!(
        p1.process_stereo_planar(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let interleaved = [0.1, -0.2, 0.4, 0.3, -0.3, 0.5, 0.6, -0.4];
    let mut out_inter = [0.0; 8];
    assert!(
        p2.process_stereo_interleaved(&interleaved, &mut out_inter)
            .is_ok()
    );

    for i in 0..4 {
        assert!((out_l[i] - out_inter[i * 2]).abs() < 1e-6);
        assert!((out_r[i] - out_inter[i * 2 + 1]).abs() < 1e-6);
    }

    p1.reset();
    let mut out_l2 = [0.0; 4];
    let mut out_r2 = [0.0; 4];
    assert!(
        p1.process_stereo_planar(&in_l, &in_r, &mut out_l2, &mut out_r2)
            .is_ok()
    );
    assert_eq!(out_l, out_l2);
    assert_eq!(out_r, out_r2);
}

#[test]
fn oversampling_modes_all_bounded_and_valid() {
    for os in [1_u8, 2_u8, 4_u8] {
        let cfg = TapeHysteresisConfig {
            oversampling: os,
            drive_db: 18.0,
            bias: 0.4,
            hysteresis: 0.7,
            even_harmonic: 0.6,
            ..TapeHysteresisConfig::default()
        };
        let mut proc = match TapeHysteresisBiasProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let out = render_sine_wave(&mut proc, 1000.0, 0.9, 2048, 256);
        assert!(out.iter().all(|s| s.is_finite() && s.abs() < 4.0));
        assert_eq!(proc.telemetry().processed_frames, 2048);
    }
}
