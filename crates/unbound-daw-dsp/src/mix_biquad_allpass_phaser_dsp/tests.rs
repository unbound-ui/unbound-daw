use super::{
    BiquadAllpassCoeffs, BiquadAllpassPhaser, LfoWaveform, PhaserConfig, PhaserError, PhaserLfo,
    PhaserStageCount, sin_f64,
};
use core::f64::consts::{PI, TAU};

fn make_sine_sample(index: usize, freq_hz: f64, sample_rate_hz: f64, amp: f64) -> f32 {
    (sin_f64(TAU * freq_hz * (index as f64) / sample_rate_hz) * amp) as f32
}

#[test]
fn config_validation_rejects_invalid_values() {
    let base = PhaserConfig::default();
    assert!(base.validate().is_ok());

    let mut cfg = base;
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidSampleRate));

    cfg = base;
    cfg.min_freq_hz = 2_000.0;
    cfg.max_freq_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFrequencyRange));

    cfg = base;
    cfg.q_factor = 0.01;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidQFactor));

    cfg = base;
    cfg.lfo_rate_hz = 50.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidLfoRate));

    cfg = base;
    cfg.depth = 1.5;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidDepth));

    cfg = base;
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFeedback));

    cfg = base;
    cfg.wet_mix = -0.1;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidMix));

    cfg = base;
    cfg.stereo_phase_offset = 1.2;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidStereoPhaseOffset));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        PhaserError::InvalidSampleRate,
        PhaserError::InvalidFrequencyRange,
        PhaserError::InvalidQFactor,
        PhaserError::InvalidLfoRate,
        PhaserError::InvalidDepth,
        PhaserError::InvalidFeedback,
        PhaserError::InvalidMix,
        PhaserError::InvalidStereoPhaseOffset,
        PhaserError::BufferLengthMismatch,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn allpass_coeffs_have_unity_magnitude_across_spectrum() {
    let sr = 48_000.0_f32;
    let coeffs = BiquadAllpassCoeffs::from_freq_q(1_000.0, 1.2, sr);
    let probes = [50.0, 200.0, 500.0, 1_000.0, 2_500.0, 8_000.0, 16_000.0];
    for freq in probes {
        let mag2 = coeffs.magnitude_response_squared(freq, sr);
        assert!((mag2 - 1.0).abs() < 1.0e-5);
    }
}

#[test]
fn allpass_phase_crosses_pi_at_center_frequency() {
    let sr = 48_000.0_f32;
    let coeffs = BiquadAllpassCoeffs::from_freq_q(1_000.0, 0.707, sr);
    let phase = coeffs.phase_response_rad(1_000.0, sr).abs();
    assert!((phase - PI).abs() < 0.05);
}

#[test]
fn stages_four_six_eight_produce_valid_finite_output() {
    let stages_list = [
        PhaserStageCount::Four,
        PhaserStageCount::Six,
        PhaserStageCount::Eight,
    ];
    for stages in stages_list {
        let cfg = PhaserConfig {
            stages,
            feedback: 0.65,
            wet_mix: 0.5,
            ..PhaserConfig::default()
        };
        let mut phaser = match BiquadAllpassPhaser::new(cfg) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut energy = 0.0_f64;
        for i in 0..2_048 {
            let input = make_sine_sample(i, 440.0, 48_000.0, 0.4);
            let out = phaser.process_mono_sample(input);
            assert!(out.is_finite());
            energy += (out as f64) * (out as f64);
        }
        assert!(energy > 0.1);
        let telem = phaser.telemetry();
        assert_eq!(telem.active_stages, stages.as_usize());
        assert_eq!(telem.processed_frames, 2_048);
    }
}

#[test]
fn dry_mix_zero_passes_input_unchanged() {
    let cfg = PhaserConfig {
        wet_mix: 0.0,
        feedback: 0.8,
        ..PhaserConfig::default()
    };
    let mut phaser = match BiquadAllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..128 {
        let x = make_sine_sample(i, 880.0, 48_000.0, 0.5);
        let y = phaser.process_mono_sample(x);
        assert!((y - x).abs() < 1.0e-6);
    }
}

#[test]
fn lfo_waveforms_stay_bounded_and_advance() {
    let forms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::RampUp,
        LfoWaveform::RampDown,
    ];
    for form in forms {
        let mut lfo = PhaserLfo::new();
        let mut min_v = 2.0_f64;
        let mut max_v = -1.0_f64;
        for _ in 0..480 {
            let v = lfo.value_at_offset(form, 0.0);
            assert!(v >= 0.0 && v <= 1.0);
            if v < min_v {
                min_v = v;
            }
            if v > max_v {
                max_v = v;
            }
            lfo.advance(100.0, 48_000.0);
        }
        assert!(min_v < 0.05);
        assert!(max_v > 0.95);
    }
}

#[test]
fn stereo_phase_offset_creates_channel_difference() {
    let cfg = PhaserConfig {
        stereo_phase_offset: 0.25,
        depth: 1.0,
        wet_mix: 0.5,
        feedback: 0.3,
        lfo_rate_hz: 2.0,
        ..PhaserConfig::default()
    };
    let mut phaser = match BiquadAllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut max_diff = 0.0_f32;
    for i in 0..2_048 {
        let x = make_sine_sample(i, 660.0, 48_000.0, 0.4);
        let (l, r) = phaser.process_stereo_frame(x, x);
        let d = (l - r).abs();
        if d > max_diff {
            max_diff = d;
        }
    }
    assert!(max_diff > 0.05);
    let telem = phaser.telemetry();
    assert!((telem.current_left_freq_hz - telem.current_right_freq_hz).abs() > 1.0);
}

#[test]
fn high_feedback_remains_bounded_with_soft_clip() {
    let cfg = PhaserConfig {
        stages: PhaserStageCount::Eight,
        feedback: 0.95,
        feedback_soft_clip: true,
        wet_mix: 0.7,
        ..PhaserConfig::default()
    };
    let mut phaser = match BiquadAllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..8_000 {
        let x = if i == 0 {
            1.0
        } else {
            make_sine_sample(i, 500.0, 48_000.0, 0.8)
        };
        let y = phaser.process_mono_sample(x);
        assert!(y.is_finite());
        assert!(y.abs() <= 2.0);
    }
}

#[test]
fn buffer_apis_check_lengths_and_process_consistently() {
    let cfg = PhaserConfig::default();
    let mut p_buf = match BiquadAllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p_smp = match BiquadAllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut input = [0.0_f32; 64];
    for (i, slot) in input.iter_mut().enumerate() {
        *slot = make_sine_sample(i, 1_000.0, 48_000.0, 0.3);
    }
    let mut short_out = [0.0_f32; 32];
    assert_eq!(
        p_buf.process_mono_buffer(&input, &mut short_out),
        Err(PhaserError::BufferLengthMismatch)
    );

    let mut mono_out = [0.0_f32; 64];
    assert!(p_buf.process_mono_buffer(&input, &mut mono_out).is_ok());
    for i in 0..64 {
        let expected = p_smp.process_mono_sample(input[i]);
        assert!((mono_out[i] - expected).abs() < 1.0e-7);
    }

    let mut left_out = [0.0_f32; 64];
    let mut right_out = [0.0_f32; 32];
    assert_eq!(
        p_buf.process_stereo_buffers(&input, &input, &mut left_out, &mut right_out),
        Err(PhaserError::BufferLengthMismatch)
    );

    let mut right_full = [0.0_f32; 64];
    assert!(
        p_buf
            .process_stereo_buffers(&input, &input, &mut left_out, &mut right_full)
            .is_ok()
    );
    p_buf.reset();
    let telem = p_buf.telemetry();
    assert_eq!(telem.processed_frames, 0);
    assert_eq!(telem.peak_output_abs, 0.0);
}
