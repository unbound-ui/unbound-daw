use super::{
    AdsrEnvelope, AdsrParams, AdsrStage, DEFAULT_SH_SEED, DENORMAL_FLUSH_THRESHOLD,
    LfoEnvelopeCore, LfoEnvelopeError, LfoParams, LfoPolarity, LfoProcessor, LfoWaveform,
    MAX_ENV_TIME_MS, MAX_LFO_RATE_HZ, MAX_SAMPLE_RATE_HZ, MAX_SMOOTHING_MS, OnePoleSmoother,
    Xorshift32, flush_denormal, sanitize_finite, sanitize_sample_bipolar, sanitize_sample_unipolar,
    wrap_phase,
};

#[test]
fn lfo_validation_rejects_invalid_sample_rate_and_params() {
    let base = LfoParams::default();
    assert_eq!(
        LfoProcessor::new(0.0, base, LfoPolarity::Bipolar, 1).err(),
        Some(LfoEnvelopeError::InvalidSampleRate(0.0))
    );
    assert!(matches!(
        LfoProcessor::new(f32::NAN, base, LfoPolarity::Bipolar, 1),
        Err(LfoEnvelopeError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        LfoProcessor::new(MAX_SAMPLE_RATE_HZ + 1.0, base, LfoPolarity::Bipolar, 1),
        Err(LfoEnvelopeError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        LfoParams {
            rate_hz: -1.0,
            ..base
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "rate_hz",
            ..
        })
    ));
    assert!(matches!(
        LfoParams {
            rate_hz: MAX_LFO_RATE_HZ + 1.0,
            ..base
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "rate_hz",
            ..
        })
    ));
    assert!(matches!(
        LfoParams {
            phase_offset: f32::INFINITY,
            ..base
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "phase_offset",
            ..
        })
    ));
    assert!(matches!(
        LfoParams { depth: 1.5, ..base }.validated(),
        Err(LfoEnvelopeError::InvalidParameter { name: "depth", .. })
    ));
    assert!(matches!(
        LfoParams {
            smoothing_ms: MAX_SMOOTHING_MS + 1.0,
            ..base
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "smoothing_ms",
            ..
        })
    ));
}

#[test]
fn adsr_validation_rejects_invalid_sample_rate_and_params() {
    let base = AdsrParams::default();
    assert!(matches!(
        AdsrEnvelope::new(-48_000.0, base),
        Err(LfoEnvelopeError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        AdsrParams {
            attack_ms: -0.1,
            ..base
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "attack_ms",
            ..
        })
    ));
    assert!(matches!(
        AdsrParams {
            decay_ms: MAX_ENV_TIME_MS + 1.0,
            ..base
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "decay_ms",
            ..
        })
    ));
    assert!(matches!(
        AdsrParams {
            sustain_level: 1.1,
            ..base
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "sustain_level",
            ..
        })
    ));
    assert!(matches!(
        AdsrParams {
            release_ms: f32::NEG_INFINITY,
            ..base
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "release_ms",
            ..
        })
    ));
}

#[test]
fn lfo_sine_triangle_saw_square_key_phase_values() -> Result<(), LfoEnvelopeError> {
    let mut sine = LfoProcessor::new(
        4.0,
        LfoParams {
            waveform: LfoWaveform::Sine,
            rate_hz: 1.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 0.0,
        },
        LfoPolarity::Bipolar,
        1,
    )?;
    let mut out = [0.0_f32; 4];
    sine.process_block(&mut out);
    assert!(out[0].abs() < 1.0e-5);
    assert!((out[1] - 1.0).abs() < 1.0e-5);
    assert!(out[2].abs() < 1.0e-5);
    assert!((out[3] + 1.0).abs() < 1.0e-5);

    let mut tri = LfoProcessor::new(
        4.0,
        LfoParams {
            waveform: LfoWaveform::Triangle,
            rate_hz: 1.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 0.0,
        },
        LfoPolarity::Bipolar,
        1,
    )?;
    tri.process_block(&mut out);
    assert!(out[0].abs() < 1.0e-5);
    assert!((out[1] - 1.0).abs() < 1.0e-5);
    assert!(out[2].abs() < 1.0e-5);
    assert!((out[3] + 1.0).abs() < 1.0e-5);

    let mut saw_up = LfoProcessor::new(
        4.0,
        LfoParams {
            waveform: LfoWaveform::SawUp,
            rate_hz: 1.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 0.0,
        },
        LfoPolarity::Bipolar,
        1,
    )?;
    saw_up.process_block(&mut out);
    assert!((out[0] + 1.0).abs() < 1.0e-5);
    assert!((out[1] + 0.5).abs() < 1.0e-5);
    assert!(out[2].abs() < 1.0e-5);
    assert!((out[3] - 0.5).abs() < 1.0e-5);

    let mut saw_down = LfoProcessor::new(
        4.0,
        LfoParams {
            waveform: LfoWaveform::SawDown,
            rate_hz: 1.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 0.0,
        },
        LfoPolarity::Bipolar,
        1,
    )?;
    saw_down.process_block(&mut out);
    assert!((out[0] - 1.0).abs() < 1.0e-5);
    assert!((out[1] - 0.5).abs() < 1.0e-5);
    assert!(out[2].abs() < 1.0e-5);
    assert!((out[3] + 0.5).abs() < 1.0e-5);

    let mut square = LfoProcessor::new(
        4.0,
        LfoParams {
            waveform: LfoWaveform::Square,
            rate_hz: 1.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 0.0,
        },
        LfoPolarity::Bipolar,
        1,
    )?;
    square.process_block(&mut out);
    assert!((out[0] - 1.0).abs() < 1.0e-5);
    assert!((out[1] - 1.0).abs() < 1.0e-5);
    assert!((out[2] + 1.0).abs() < 1.0e-5);
    assert!((out[3] + 1.0).abs() < 1.0e-5);
    Ok(())
}

#[test]
fn lfo_unipolar_output_and_depth_stay_in_bounds() -> Result<(), LfoEnvelopeError> {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
        LfoWaveform::Square,
        LfoWaveform::SampleAndHold,
    ];
    for wf in waveforms {
        let mut lfo = LfoProcessor::new(
            480.0,
            LfoParams {
                waveform: wf,
                rate_hz: 5.0,
                phase_offset: 0.125,
                depth: 0.6,
                smoothing_ms: 2.0,
            },
            LfoPolarity::Unipolar,
            42,
        )?;
        let mut buf = [0.0_f32; 257];
        lfo.process_block(&mut buf);
        for sample in buf {
            assert!(sample.is_finite());
            assert!((0.0..=1.0).contains(&sample));
        }
    }
    Ok(())
}

#[test]
fn sample_and_hold_is_deterministic_and_resets_cleanly() -> Result<(), LfoEnvelopeError> {
    let params = LfoParams {
        waveform: LfoWaveform::SampleAndHold,
        rate_hz: 2.0,
        phase_offset: 0.0,
        depth: 1.0,
        smoothing_ms: 0.0,
    };
    let mut a = LfoProcessor::new(16.0, params, LfoPolarity::Bipolar, 12_345)?;
    let mut b = LfoProcessor::new(16.0, params, LfoPolarity::Bipolar, 12_345)?;
    let mut c = LfoProcessor::new(16.0, params, LfoPolarity::Bipolar, 54_321)?;
    let mut out_a = [0.0_f32; 64];
    let mut out_b = [0.0_f32; 64];
    let mut out_c = [0.0_f32; 64];
    a.process_block(&mut out_a);
    b.process_block(&mut out_b);
    c.process_block(&mut out_c);
    assert_eq!(out_a, out_b);
    assert_ne!(out_a, out_c);

    for sample in &out_a[1..8] {
        assert_eq!(*sample, out_a[0]);
    }

    a.reset_phase();
    let mut after_reset = [0.0_f32; 64];
    a.process_block(&mut after_reset);
    assert_eq!(out_a, after_reset);

    let mut zero_seed = Xorshift32::new(0);
    let mut default_seed = Xorshift32::new(DEFAULT_SH_SEED);
    assert_eq!(zero_seed.next_u32(), default_seed.next_u32());
    Ok(())
}

#[test]
fn lfo_phase_sync_reset_and_explicit_phase_wrap() -> Result<(), LfoEnvelopeError> {
    let mut lfo = LfoProcessor::new(
        100.0,
        LfoParams {
            waveform: LfoWaveform::SawUp,
            rate_hz: 10.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 0.0,
        },
        LfoPolarity::Bipolar,
        7,
    )?;
    for _ in 0..7 {
        let _ = lfo.next_sample();
    }
    assert!(lfo.current_phase() > 0.0);
    lfo.reset_phase();
    assert_eq!(lfo.current_phase(), 0.0);
    assert!((lfo.next_sample() + 1.0).abs() < 1.0e-5);

    lfo.sync_to_phase(2.25);
    assert!((lfo.current_phase() - 0.25).abs() < 1.0e-6);
    assert!((lfo.next_sample() + 0.5).abs() < 1.0e-5);

    lfo.sync_to_phase(f32::NAN);
    assert_eq!(lfo.current_phase(), 0.0);
    Ok(())
}

#[test]
fn adsr_full_state_machine_lifecycle() -> Result<(), LfoEnvelopeError> {
    let mut env = AdsrEnvelope::new(
        1000.0,
        AdsrParams {
            attack_ms: 10.0,
            decay_ms: 10.0,
            sustain_level: 0.5,
            release_ms: 10.0,
        },
    )?;
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert!(!env.is_active());
    env.note_off();
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert_eq!(env.next_sample(), 0.0);

    env.note_on();
    assert_eq!(env.stage(), AdsrStage::Attack);
    assert!(env.is_active());

    let mut attack_buf = [0.0_f32; 10];
    env.process_block(&mut attack_buf);
    assert_eq!(env.stage(), AdsrStage::Decay);
    assert!((attack_buf[9] - 1.0).abs() < 1.0e-5);

    let mut decay_buf = [0.0_f32; 10];
    env.process_block(&mut decay_buf);
    assert_eq!(env.stage(), AdsrStage::Sustain);
    assert!((decay_buf[9] - 0.5).abs() < 1.0e-5);

    for _ in 0..5 {
        let s = env.next_sample();
        assert!((s - 0.5).abs() < 1.0e-5);
    }

    env.note_off();
    assert_eq!(env.stage(), AdsrStage::Release);
    let mut release_buf = [0.0_f32; 10];
    env.process_block(&mut release_buf);
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert!(!env.is_active());
    assert_eq!(release_buf[9], 0.0);
    Ok(())
}

#[test]
fn adsr_zero_times_transition_immediately() -> Result<(), LfoEnvelopeError> {
    let mut env = AdsrEnvelope::new(
        1000.0,
        AdsrParams {
            attack_ms: 0.0,
            decay_ms: 0.0,
            sustain_level: 0.4,
            release_ms: 0.0,
        },
    )?;
    env.note_on();
    assert_eq!(env.stage(), AdsrStage::Sustain);
    assert!((env.next_sample() - 0.4).abs() < 1.0e-6);

    env.note_off();
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert_eq!(env.next_sample(), 0.0);
    Ok(())
}

#[test]
fn sanitizers_clean_nan_inf_and_denormals() -> Result<(), LfoEnvelopeError> {
    assert_eq!(sanitize_finite(f32::NAN, 0.25), 0.25);
    assert_eq!(sanitize_finite(f32::INFINITY, -0.5), -0.5);
    assert_eq!(sanitize_finite(f32::NEG_INFINITY, 0.0), 0.0);
    assert_eq!(flush_denormal(DENORMAL_FLUSH_THRESHOLD * 0.5), 0.0);
    assert_eq!(flush_denormal(-DENORMAL_FLUSH_THRESHOLD * 0.5), 0.0);
    assert_eq!(sanitize_sample_bipolar(f32::NAN), 0.0);
    assert_eq!(sanitize_sample_bipolar(3.5), 1.0);
    assert_eq!(sanitize_sample_bipolar(-3.5), -1.0);
    assert_eq!(sanitize_sample_unipolar(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample_unipolar(-0.5), 0.0);
    assert_eq!(sanitize_sample_unipolar(2.0), 1.0);
    assert_eq!(wrap_phase(f32::NAN), 0.0);
    assert_eq!(wrap_phase(f32::INFINITY), 0.0);
    assert!((wrap_phase(-0.25) - 0.75).abs() < 1.0e-6);

    let mut lfo = LfoProcessor::new(
        48_000.0,
        LfoParams {
            waveform: LfoWaveform::Sine,
            rate_hz: 2.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 0.0,
        },
        LfoPolarity::Bipolar,
        9,
    )?;
    lfo.set_params_clamped(LfoParams {
        waveform: LfoWaveform::Sine,
        rate_hz: f32::NAN,
        phase_offset: f32::INFINITY,
        depth: f32::NEG_INFINITY,
        smoothing_ms: f32::NAN,
    });
    let s = lfo.next_sample();
    assert!(s.is_finite());
    assert_eq!(s, 0.0);

    let mut smoother = OnePoleSmoother::new(48_000.0, 5.0, 0.0);
    for _ in 0..20 {
        let v = smoother.process(1.0);
        assert!(v.is_finite());
        assert!((0.0..=1.0).contains(&v));
    }
    assert!(smoother.process(f32::NAN).is_finite());
    Ok(())
}

#[test]
fn single_frame_and_block_processing_are_bit_exact() -> Result<(), LfoEnvelopeError> {
    let block_sizes = [0usize, 1, 3, 5, 7, 13, 64, 127, 255];
    for size in block_sizes {
        let lfo_params = LfoParams {
            waveform: LfoWaveform::SampleAndHold,
            rate_hz: 11.5,
            phase_offset: 0.37,
            depth: 0.85,
            smoothing_ms: 1.5,
        };
        let adsr_params = AdsrParams {
            attack_ms: 2.0,
            decay_ms: 4.0,
            sustain_level: 0.65,
            release_ms: 3.0,
        };
        let mut single =
            LfoEnvelopeCore::new(1000.0, lfo_params, LfoPolarity::Bipolar, 99, adsr_params)?;
        let mut block =
            LfoEnvelopeCore::new(1000.0, lfo_params, LfoPolarity::Bipolar, 99, adsr_params)?;
        single.envelope.note_on();
        block.envelope.note_on();

        let mut block_buf = vec![0.0_f32; size];
        block.process_block_modulated(&mut block_buf);

        for (idx, block_sample) in block_buf.iter().enumerate() {
            let actual = single.next_modulated_sample();
            assert_eq!(
                actual.to_bits(),
                block_sample.to_bits(),
                "size={size} idx={idx}"
            );
        }
    }
    Ok(())
}

#[test]
fn hot_path_is_zero_allocation() -> Result<(), LfoEnvelopeError> {
    let mut lfo = LfoProcessor::new(
        48_000.0,
        LfoParams {
            waveform: LfoWaveform::Triangle,
            rate_hz: 3.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 2.0,
        },
        LfoPolarity::Bipolar,
        2026,
    )?;
    let mut env = AdsrEnvelope::new(48_000.0, AdsrParams::default())?;
    let mut lfo_out = [0.0_f32; 128];
    let mut env_out = [0.0_f32; 128];
    assert_no_alloc::assert_no_alloc(|| {
        env.note_on();
        lfo.process_block(&mut lfo_out);
        env.process_block(&mut env_out);
        env.note_off();
        lfo.reset_phase();
        lfo.process_block(&mut lfo_out);
        env.process_block(&mut env_out);
    });
    for sample in lfo_out {
        assert!(sample.is_finite() && (-1.0..=1.0).contains(&sample));
    }
    for sample in env_out {
        assert!(sample.is_finite() && (0.0..=1.0).contains(&sample));
    }
    Ok(())
}
