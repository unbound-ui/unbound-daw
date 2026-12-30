#[path = "../src/lfo_envelope_dsp/mod.rs"]
mod lfo_envelope_dsp;

use lfo_envelope_dsp::{
    AdsrEnvelope, AdsrParams, AdsrStage, DEFAULT_SH_SEED, DENORMAL_FLUSH_THRESHOLD,
    LfoEnvelopeCore, LfoEnvelopeError, LfoParams, LfoPolarity, LfoProcessor, LfoWaveform,
    MAX_ENV_TIME_MS, MAX_LFO_RATE_HZ, MAX_SAMPLE_RATE_HZ, MAX_SMOOTHING_MS, MIN_SAMPLE_RATE_HZ,
    OnePoleSmoother, Xorshift32, flush_denormal, sanitize_finite, sanitize_sample_bipolar,
    sanitize_sample_unipolar, wrap_phase,
};

const ALL_WAVEFORMS: [LfoWaveform; 6] = [
    LfoWaveform::Sine,
    LfoWaveform::Triangle,
    LfoWaveform::SawUp,
    LfoWaveform::SawDown,
    LfoWaveform::Square,
    LfoWaveform::SampleAndHold,
];

#[test]
fn suite_all_waveforms_bipolar_key_phases() -> Result<(), LfoEnvelopeError> {
    let base = LfoParams {
        waveform: LfoWaveform::Sine,
        rate_hz: 1.0,
        phase_offset: 0.0,
        depth: 1.0,
        smoothing_ms: 0.0,
    };

    let mut sine = LfoProcessor::new(4.0, base, LfoPolarity::Bipolar, 1)?;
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
            ..base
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
            ..base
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
            ..base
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
            ..base
        },
        LfoPolarity::Bipolar,
        1,
    )?;
    square.process_block(&mut out);
    assert!((out[0] - 1.0).abs() < 1.0e-5);
    assert!((out[1] - 1.0).abs() < 1.0e-5);
    assert!((out[2] + 1.0).abs() < 1.0e-5);
    assert!((out[3] + 1.0).abs() < 1.0e-5);

    let mut sh = LfoProcessor::new(
        4.0,
        LfoParams {
            waveform: LfoWaveform::SampleAndHold,
            ..base
        },
        LfoPolarity::Bipolar,
        77,
    )?;
    sh.process_block(&mut out);
    assert_eq!(out[0], out[1]);
    assert_eq!(out[1], out[2]);
    assert_eq!(out[2], out[3]);
    let next_cycle = sh.next_sample();
    assert_ne!(next_cycle, out[0]);
    Ok(())
}

#[test]
fn suite_all_waveforms_polarities_depth_and_smoothing_bounds() -> Result<(), LfoEnvelopeError> {
    let polarities = [LfoPolarity::Bipolar, LfoPolarity::Unipolar];
    let depths = [0.0_f32, 0.5, 1.0];
    let smoothings = [0.0_f32, 3.0];

    for waveform in ALL_WAVEFORMS {
        for polarity in polarities {
            for depth in depths {
                for smoothing_ms in smoothings {
                    let params = LfoParams {
                        waveform,
                        rate_hz: 7.5,
                        phase_offset: 0.25,
                        depth,
                        smoothing_ms,
                    };
                    let mut lfo = LfoProcessor::new(480.0, params, polarity, 2026)?;
                    assert_eq!(lfo.params(), params);
                    assert_eq!(lfo.polarity(), polarity);

                    let mut buf = [0.0_f32; 192];
                    lfo.process_block(&mut buf);
                    for sample in buf {
                        assert!(sample.is_finite());
                        match polarity {
                            LfoPolarity::Bipolar => {
                                assert!((-1.0..=1.0).contains(&sample));
                                if depth == 0.0 {
                                    assert_eq!(sample, 0.0);
                                }
                            }
                            LfoPolarity::Unipolar => {
                                assert!((0.0..=1.0).contains(&sample));
                                if depth == 0.0 {
                                    assert!((sample - 0.5).abs() < 1.0e-5);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn suite_lfo_phase_controls_rate_zero_and_sample_rate_update() -> Result<(), LfoEnvelopeError> {
    let params = LfoParams {
        waveform: LfoWaveform::SawUp,
        rate_hz: 0.0,
        phase_offset: 0.0,
        depth: 1.0,
        smoothing_ms: 0.0,
    };
    let mut lfo = LfoProcessor::new(100.0, params, LfoPolarity::Bipolar, 0)?;
    let first = lfo.next_sample();
    let second = lfo.next_sample();
    assert_eq!(first.to_bits(), second.to_bits());
    assert_eq!(lfo.current_phase(), 0.0);

    lfo.sync_to_phase(1.5);
    assert!((lfo.current_phase() - 0.5).abs() < 1.0e-6);
    assert!(lfo.next_sample().abs() < 1.0e-5);

    lfo.sync_to_phase(-0.25);
    assert!((lfo.current_phase() - 0.75).abs() < 1.0e-6);
    assert!((lfo.next_sample() - 0.5).abs() < 1.0e-5);

    lfo.set_params(LfoParams {
        rate_hz: 10.0,
        ..params
    })?;
    lfo.set_sample_rate(40.0)?;
    lfo.set_polarity(LfoPolarity::Unipolar);
    lfo.reset_phase();
    assert_eq!(lfo.current_phase(), 0.0);
    assert_eq!(lfo.polarity(), LfoPolarity::Unipolar);
    let u0 = lfo.next_sample();
    let u1 = lfo.next_sample();
    assert!(u0.abs() < 1.0e-5);
    assert!((u1 - 0.25).abs() < 1.0e-5);

    let mut zero_rng = Xorshift32::new(0);
    let mut default_rng = Xorshift32::new(DEFAULT_SH_SEED);
    for _ in 0..8 {
        assert_eq!(zero_rng.next_u32(), default_rng.next_u32());
    }
    zero_rng.reset(0);
    default_rng.reset(DEFAULT_SH_SEED);
    let a = zero_rng.next_bipolar_f32();
    let b = default_rng.next_bipolar_f32();
    assert_eq!(a.to_bits(), b.to_bits());
    assert!((-1.0..=1.0).contains(&a));
    Ok(())
}

#[test]
fn suite_adsr_full_state_machine_and_monotonic_stages() -> Result<(), LfoEnvelopeError> {
    let params = AdsrParams {
        attack_ms: 10.0,
        decay_ms: 20.0,
        sustain_level: 0.4,
        release_ms: 10.0,
    };
    let mut env = AdsrEnvelope::new(1000.0, params)?;
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert!(!env.is_active());
    assert_eq!(env.current_value(), 0.0);

    env.note_off();
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert_eq!(env.next_sample(), 0.0);

    env.note_on();
    assert_eq!(env.stage(), AdsrStage::Attack);
    assert!(env.is_active());

    let mut prev = 0.0_f32;
    for _ in 0..10 {
        let s = env.next_sample();
        assert!(s >= prev);
        prev = s;
    }
    assert_eq!(env.stage(), AdsrStage::Decay);
    assert!((env.current_value() - 1.0).abs() < 1.0e-5);

    prev = env.current_value();
    for _ in 0..20 {
        let s = env.next_sample();
        assert!(s <= prev);
        prev = s;
    }
    assert_eq!(env.stage(), AdsrStage::Sustain);
    assert!((env.current_value() - 0.4).abs() < 1.0e-5);

    for _ in 0..8 {
        assert!((env.next_sample() - 0.4).abs() < 1.0e-5);
    }

    env.note_off();
    assert_eq!(env.stage(), AdsrStage::Release);
    prev = env.current_value();
    for _ in 0..10 {
        let s = env.next_sample();
        assert!(s <= prev);
        prev = s;
    }
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert!(!env.is_active());
    assert_eq!(env.current_value(), 0.0);
    Ok(())
}

#[test]
fn suite_adsr_zero_times_early_release_retrigger_and_reset() -> Result<(), LfoEnvelopeError> {
    let mut env = AdsrEnvelope::new(
        1000.0,
        AdsrParams {
            attack_ms: 0.0,
            decay_ms: 10.0,
            sustain_level: 0.3,
            release_ms: 0.0,
        },
    )?;
    env.note_on();
    assert_eq!(env.stage(), AdsrStage::Decay);
    assert!((env.current_value() - 1.0).abs() < 1.0e-6);

    env.note_off();
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert_eq!(env.current_value(), 0.0);

    env.set_params(AdsrParams {
        attack_ms: 10.0,
        decay_ms: 10.0,
        sustain_level: 0.5,
        release_ms: 10.0,
    })?;
    env.note_on();
    for _ in 0..5 {
        let _ = env.next_sample();
    }
    let mid_attack = env.current_value();
    assert!(mid_attack > 0.0 && mid_attack < 1.0);

    env.note_off();
    assert_eq!(env.stage(), AdsrStage::Release);
    let after_release_step = env.next_sample();
    assert!(after_release_step < mid_attack);

    env.note_on();
    assert_eq!(env.stage(), AdsrStage::Attack);
    assert!(env.next_sample() > after_release_step);

    env.set_sample_rate(2000.0)?;
    env.reset();
    assert_eq!(env.stage(), AdsrStage::Idle);
    assert!(!env.is_active());
    assert_eq!(env.current_value(), 0.0);
    Ok(())
}

#[test]
fn suite_nan_inf_subnormal_sanitization_and_validation() -> Result<(), LfoEnvelopeError> {
    let subnormal_pos = 1.0e-40_f32;
    let subnormal_neg = -1.0e-40_f32;

    assert_eq!(sanitize_finite(f32::NAN, 0.5), 0.5);
    assert_eq!(sanitize_finite(f32::INFINITY, -0.5), -0.5);
    assert_eq!(sanitize_finite(f32::NEG_INFINITY, 0.0), 0.0);
    assert_eq!(sanitize_finite(0.75, 0.0), 0.75);

    assert_eq!(flush_denormal(0.0), 0.0);
    assert_eq!(flush_denormal(subnormal_pos), 0.0);
    assert_eq!(flush_denormal(subnormal_neg), 0.0);
    assert_eq!(flush_denormal(DENORMAL_FLUSH_THRESHOLD * 0.5), 0.0);
    assert_eq!(flush_denormal(-DENORMAL_FLUSH_THRESHOLD * 0.5), 0.0);
    assert_eq!(
        flush_denormal(DENORMAL_FLUSH_THRESHOLD * 2.0),
        DENORMAL_FLUSH_THRESHOLD * 2.0
    );

    assert_eq!(sanitize_sample_bipolar(f32::NAN), 0.0);
    assert_eq!(sanitize_sample_bipolar(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample_bipolar(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample_bipolar(subnormal_pos), 0.0);
    assert_eq!(sanitize_sample_bipolar(2.5), 1.0);
    assert_eq!(sanitize_sample_bipolar(-2.5), -1.0);

    assert_eq!(sanitize_sample_unipolar(f32::NAN), 0.0);
    assert_eq!(sanitize_sample_unipolar(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample_unipolar(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample_unipolar(subnormal_neg), 0.0);
    assert_eq!(sanitize_sample_unipolar(-0.1), 0.0);
    assert_eq!(sanitize_sample_unipolar(1.5), 1.0);

    assert_eq!(wrap_phase(f32::NAN), 0.0);
    assert_eq!(wrap_phase(f32::INFINITY), 0.0);
    assert_eq!(wrap_phase(f32::NEG_INFINITY), 0.0);
    assert_eq!(wrap_phase(subnormal_pos), 0.0);
    assert_eq!(wrap_phase(1.0), 0.0);
    assert!((wrap_phase(-0.25) - 0.75).abs() < 1.0e-6);

    let dirty_lfo = LfoParams {
        waveform: LfoWaveform::Sine,
        rate_hz: f32::NAN,
        phase_offset: f32::INFINITY,
        depth: f32::NEG_INFINITY,
        smoothing_ms: f32::NAN,
    }
    .sanitized();
    assert_eq!(dirty_lfo.rate_hz, 0.0);
    assert_eq!(dirty_lfo.phase_offset, 0.0);
    assert_eq!(dirty_lfo.depth, 0.0);
    assert_eq!(dirty_lfo.smoothing_ms, 0.0);

    let dirty_adsr = AdsrParams {
        attack_ms: f32::INFINITY,
        decay_ms: -5.0,
        sustain_level: 3.0,
        release_ms: MAX_ENV_TIME_MS * 2.0,
    }
    .sanitized();
    assert_eq!(dirty_adsr.attack_ms, 0.0);
    assert_eq!(dirty_adsr.decay_ms, 0.0);
    assert_eq!(dirty_adsr.sustain_level, 1.0);
    assert_eq!(dirty_adsr.release_ms, MAX_ENV_TIME_MS);

    assert!(matches!(
        LfoProcessor::new(
            MIN_SAMPLE_RATE_HZ - 0.5,
            LfoParams::default(),
            LfoPolarity::Bipolar,
            1
        ),
        Err(LfoEnvelopeError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        LfoProcessor::new(
            MAX_SAMPLE_RATE_HZ + 1.0,
            LfoParams::default(),
            LfoPolarity::Bipolar,
            1
        ),
        Err(LfoEnvelopeError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        LfoParams {
            rate_hz: MAX_LFO_RATE_HZ + 1.0,
            ..LfoParams::default()
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "rate_hz",
            ..
        })
    ));
    assert!(matches!(
        LfoParams {
            smoothing_ms: MAX_SMOOTHING_MS + 1.0,
            ..LfoParams::default()
        }
        .validated(),
        Err(LfoEnvelopeError::InvalidParameter {
            name: "smoothing_ms",
            ..
        })
    ));

    let mut lfo = LfoProcessor::new(48_000.0, LfoParams::default(), LfoPolarity::Bipolar, 9)?;
    lfo.set_params_clamped(LfoParams {
        waveform: LfoWaveform::Sine,
        rate_hz: f32::NAN,
        phase_offset: f32::INFINITY,
        depth: 5.0,
        smoothing_ms: f32::NEG_INFINITY,
    });
    lfo.sync_to_phase(f32::INFINITY);
    assert_eq!(lfo.current_phase(), 0.0);
    assert!(lfo.next_sample().is_finite());

    let mut env = AdsrEnvelope::new(48_000.0, AdsrParams::default())?;
    env.set_params_clamped(AdsrParams {
        attack_ms: f32::NAN,
        decay_ms: f32::INFINITY,
        sustain_level: f32::NEG_INFINITY,
        release_ms: f32::NAN,
    });
    env.note_on();
    let v = env.next_sample();
    assert!(v.is_finite() && (0.0..=1.0).contains(&v));

    let mut smoother = OnePoleSmoother::new(f32::NAN, f32::INFINITY, subnormal_pos);
    smoother.set_smoothing_ms(48_000.0, 2.0);
    smoother.reset(f32::NEG_INFINITY);
    assert_eq!(smoother.process(f32::NAN), 0.0);
    assert_eq!(smoother.process(f32::INFINITY), 0.0);
    assert_eq!(smoother.process(subnormal_neg), 0.0);
    Ok(())
}

#[test]
fn suite_single_frame_and_block_processing_bit_exact() -> Result<(), LfoEnvelopeError> {
    let block_sizes = [0_usize, 1, 2, 3, 7, 16, 31, 64, 127, 256];
    let polarities = [LfoPolarity::Bipolar, LfoPolarity::Unipolar];

    for waveform in ALL_WAVEFORMS {
        for polarity in polarities {
            let lfo_params = LfoParams {
                waveform,
                rate_hz: 13.25,
                phase_offset: 0.37,
                depth: 0.85,
                smoothing_ms: 1.5,
            };
            let adsr_params = AdsrParams {
                attack_ms: 3.0,
                decay_ms: 5.0,
                sustain_level: 0.6,
                release_ms: 4.0,
            };
            for size in block_sizes {
                let mut single =
                    LfoEnvelopeCore::new(1000.0, lfo_params, polarity, 1234, adsr_params)?;
                let mut block =
                    LfoEnvelopeCore::new(1000.0, lfo_params, polarity, 1234, adsr_params)?;

                single.envelope.note_on();
                block.envelope.note_on();

                let mut block_buf = vec![0.0_f32; size];
                block.process_block_modulated(&mut block_buf);

                for (idx, block_sample) in block_buf.iter().enumerate() {
                    let single_sample = single.next_modulated_sample();
                    assert_eq!(
                        single_sample.to_bits(),
                        block_sample.to_bits(),
                        "size={size} idx={idx}"
                    );
                }

                single.envelope.note_off();
                block.envelope.note_off();

                let mut rel_buf = vec![0.0_f32; size];
                block.process_block_modulated(&mut rel_buf);
                for (idx, block_sample) in rel_buf.iter().enumerate() {
                    let single_sample = single.next_modulated_sample();
                    assert_eq!(
                        single_sample.to_bits(),
                        block_sample.to_bits(),
                        "release size={size} idx={idx}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn suite_core_reset_and_hot_path_zero_allocation() -> Result<(), LfoEnvelopeError> {
    let lfo_params = LfoParams {
        waveform: LfoWaveform::SampleAndHold,
        rate_hz: 6.0,
        phase_offset: 0.1,
        depth: 0.9,
        smoothing_ms: 1.0,
    };
    let adsr_params = AdsrParams {
        attack_ms: 5.0,
        decay_ms: 10.0,
        sustain_level: 0.5,
        release_ms: 10.0,
    };
    let mut core = LfoEnvelopeCore::new(1000.0, lfo_params, LfoPolarity::Bipolar, 99, adsr_params)?;

    let mut first = [0.0_f32; 64];
    let mut second = [0.0_f32; 64];
    assert_no_alloc::assert_no_alloc(|| {
        core.envelope.note_on();
        core.process_block_modulated(&mut first);
        core.reset();
        core.envelope.note_on();
        core.process_block_modulated(&mut second);
    });
    for idx in 0..64 {
        assert_eq!(first[idx].to_bits(), second[idx].to_bits());
        assert!(first[idx].is_finite());
        assert!((-1.0..=1.0).contains(&first[idx]));
    }
    Ok(())
}
