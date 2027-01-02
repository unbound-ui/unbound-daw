use super::{
    AllpassError, AllpassPhaseRotatorConfig, AllpassPhaseRotatorDsp, AllpassStageCoeffs,
    AllpassTopology, FrequencySpread, PhaseRotatorPreset, measure_crest_factor,
    measure_crest_factor_f32,
};

fn build_asymmetric_brass_wave(sample_rate: f64, len: usize, freq_hz: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(len);
    let tau = core::f64::consts::TAU;
    for n in 0..len {
        let t = (n as f64) / sample_rate;
        let w = tau * freq_hz * t;
        let mut sample = 0.0_f64;
        for k in 1..=8_u32 {
            sample += ((k as f64) * w).cos() / (k as f64);
        }
        out.push(sample * 0.45);
    }
    out
}

#[test]
fn validation_rejects_out_of_range_parameters_with_chinese_messages() {
    let base = AllpassPhaseRotatorConfig::default();

    let mut bad_sr = base;
    bad_sr.sample_rate = 100.0;
    let err = AllpassPhaseRotatorDsp::new(bad_sr).err();
    assert_eq!(err, Some(AllpassError::InvalidSampleRate));
    assert!(err.map_or(false, |e| e.message_zh().contains("采样率")));

    let mut bad_stages = base;
    bad_stages.stages = 0;
    assert_eq!(
        AllpassPhaseRotatorDsp::new(bad_stages).err(),
        Some(AllpassError::InvalidStageCount)
    );
    bad_stages.stages = 17;
    assert_eq!(
        AllpassPhaseRotatorDsp::new(bad_stages).err(),
        Some(AllpassError::InvalidStageCount)
    );

    let mut bad_freq = base;
    bad_freq.center_hz = 25_000.0;
    assert_eq!(
        AllpassPhaseRotatorDsp::new(bad_freq).err(),
        Some(AllpassError::InvalidFrequency)
    );

    let mut bad_q = base;
    bad_q.q = 0.05;
    assert_eq!(
        AllpassPhaseRotatorDsp::new(bad_q).err(),
        Some(AllpassError::InvalidQ)
    );

    let mut bad_spread = base;
    bad_spread.spread_octaves = -0.5;
    assert_eq!(
        AllpassPhaseRotatorDsp::new(bad_spread).err(),
        Some(AllpassError::InvalidSpreadOctaves)
    );

    let mut bad_mix = base;
    bad_mix.wet_mix = 1.5;
    assert_eq!(
        AllpassPhaseRotatorDsp::new(bad_mix).err(),
        Some(AllpassError::InvalidMix)
    );

    let mut bad_gain = base;
    bad_gain.output_gain_db = 30.0;
    assert_eq!(
        AllpassPhaseRotatorDsp::new(bad_gain).err(),
        Some(AllpassError::InvalidGainDb)
    );

    let mut bad_denorm = base;
    bad_denorm.denormal_threshold = 1.0e-3;
    assert_eq!(
        AllpassPhaseRotatorDsp::new(bad_denorm).err(),
        Some(AllpassError::InvalidDenormalThreshold)
    );
}

#[test]
fn first_and_second_order_allpass_stages_preserve_unit_magnitude() {
    let sample_rate = 48_000.0;
    let first = AllpassStageCoeffs::design_first_order(sample_rate, 300.0);
    assert!(first.is_ok());
    if let Ok(c) = first {
        for freq in [20.0_f64, 100.0, 300.0, 1_000.0, 8_000.0, 18_000.0] {
            let omega = core::f64::consts::TAU * freq / sample_rate;
            let (mag, _) = c.frequency_response(omega);
            assert!((mag - 1.0).abs() < 1.0e-10);
        }
        let (_, phase_at_fc) = c.frequency_response(core::f64::consts::TAU * 300.0 / sample_rate);
        assert!((phase_at_fc + core::f64::consts::FRAC_PI_2).abs() < 1.0e-6);
    }

    let second = AllpassStageCoeffs::design_second_order(sample_rate, 440.0, 2.5);
    assert!(second.is_ok());
    if let Ok(c) = second {
        for freq in [20.0_f64, 120.0, 440.0, 1_500.0, 6_000.0, 20_000.0] {
            let omega = core::f64::consts::TAU * freq / sample_rate;
            let (mag, _) = c.frequency_response(omega);
            assert!((mag - 1.0).abs() < 1.0e-10);
        }
        let (_, phase_at_fc) = c.frequency_response(core::f64::consts::TAU * 440.0 / sample_rate);
        assert!((phase_at_fc.abs() - core::f64::consts::PI).abs() < 1.0e-5);
    }
}

#[test]
fn cascade_1_to_16_stages_maintains_unit_magnitude_and_scales_group_delay() {
    let sample_rate = 48_000.0;
    let mut prev_delay = 0.0_f64;
    for stages in [1_usize, 4, 8, 12, 16] {
        let cfg = AllpassPhaseRotatorConfig {
            sample_rate,
            stages,
            topology: AllpassTopology::SecondOrder,
            center_hz: 180.0,
            q: 2.0,
            spread: FrequencySpread::Unison,
            spread_octaves: 0.0,
            wet_mix: 1.0,
            invert_phase: false,
            output_gain_db: 0.0,
            denormal_threshold: 1.0e-24,
        };
        let dsp = AllpassPhaseRotatorDsp::new(cfg);
        assert!(dsp.is_ok());
        if let Ok(engine) = dsp {
            for freq in [40.0_f64, 180.0, 1_000.0, 10_000.0] {
                let mag = engine.cascade_magnitude_at_hz(freq);
                assert!(mag.is_ok());
                if let Ok(m) = mag {
                    assert!((m - 1.0).abs() < 1.0e-8);
                }
            }
            let delay = engine.cascade_group_delay_samples_at_hz(180.0);
            assert!(delay.is_ok());
            if let Ok(d) = delay {
                assert!(d > prev_delay);
                prev_delay = d;
            }
            let delay_ms = engine.cascade_group_delay_ms_at_hz(180.0);
            assert!(delay_ms.is_ok());
            if let Ok(ms) = delay_ms {
                assert!(ms > 0.0);
            }
        }
    }
}

#[test]
fn phase_rotator_reduces_crest_factor_of_asymmetric_waveform() {
    let sample_rate = 48_000.0;
    let input = build_asymmetric_brass_wave(sample_rate, 4096, 150.0);
    let mut output = vec![0.0_f64; input.len()];
    let before = measure_crest_factor(&input);
    assert!(before.crest_db > 6.0);

    let cfg = AllpassPhaseRotatorConfig {
        sample_rate,
        stages: 6,
        topology: AllpassTopology::SecondOrder,
        center_hz: 150.0,
        q: 0.85,
        spread: FrequencySpread::Logarithmic,
        spread_octaves: 1.0,
        wet_mix: 1.0,
        invert_phase: false,
        output_gain_db: 0.0,
        denormal_threshold: 1.0e-24,
    };
    let created = AllpassPhaseRotatorDsp::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        assert_eq!(dsp.process_block_mono(&input, &mut output), Ok(()));
        let settled_in = &input[1024..];
        let settled_out = &output[1024..];
        let stats_in = measure_crest_factor(settled_in);
        let stats_out = measure_crest_factor(settled_out);
        assert!(stats_out.crest_db < stats_in.crest_db - 1.0);
        assert!((stats_out.rms - stats_in.rms).abs() < 0.05);
    }
}

#[test]
fn drum_disperser_smears_unit_impulse_while_preserving_energy() {
    let sample_rate = 48_000.0;
    let mut input = vec![0.0_f64; 4096];
    input[0] = 1.0;
    let mut output = vec![0.0_f64; input.len()];

    let cfg = AllpassPhaseRotatorConfig {
        sample_rate,
        stages: 12,
        topology: AllpassTopology::SecondOrder,
        center_hz: 1_500.0,
        q: 0.707,
        spread: FrequencySpread::Logarithmic,
        spread_octaves: 2.0,
        wet_mix: 1.0,
        invert_phase: false,
        output_gain_db: 0.0,
        denormal_threshold: 1.0e-24,
    };
    let created = AllpassPhaseRotatorDsp::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        assert_eq!(dsp.process_block_mono(&input, &mut output), Ok(()));
        let energy: f64 = output.iter().map(|s| s * s).sum();
        assert!((energy - 1.0).abs() < 0.02);
        let stats = measure_crest_factor(&output);
        assert!(stats.peak_abs < 0.6);
        assert!(output[10..400].iter().any(|s| s.abs() > 0.05));
    }
}

#[test]
fn denormal_suppression_flushes_subnormal_tails_to_zero() {
    let cfg = AllpassPhaseRotatorConfig {
        sample_rate: 48_000.0,
        stages: 4,
        topology: AllpassTopology::SecondOrder,
        center_hz: 120.0,
        q: 1.5,
        spread: FrequencySpread::Logarithmic,
        spread_octaves: 1.5,
        wet_mix: 1.0,
        invert_phase: false,
        output_gain_db: 0.0,
        denormal_threshold: 1.0e-20,
    };
    let created = AllpassPhaseRotatorDsp::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        let _ = dsp.process_sample_mono(1.0e-22);
        let mut last = 0.0;
        for _ in 0..64 {
            last = dsp.process_sample_mono(0.0);
        }
        assert_eq!(last, 0.0);
        assert!(dsp.last_denormal_flush_count() > 0);
    }
}

#[test]
fn stereo_f32_and_in_place_paths_match_and_guard_lengths() {
    let cfg = AllpassPhaseRotatorConfig::from_preset(PhaseRotatorPreset::GentleMastering, 48_000.0);
    let created_a = AllpassPhaseRotatorDsp::new(cfg);
    let created_b = AllpassPhaseRotatorDsp::new(cfg);
    assert!(created_a.is_ok() && created_b.is_ok());
    if let (Ok(mut dsp_a), Ok(mut dsp_b)) = (created_a, created_b) {
        let mut l = vec![0.4_f32, -0.3, 0.2, 0.1, -0.5, 0.25];
        let mut r = vec![0.4_f32, -0.3, 0.2, 0.1, -0.5, 0.25];
        assert_eq!(
            dsp_a.process_block_stereo_f32_in_place(&mut l, &mut r),
            Ok(())
        );
        for i in 0..l.len() {
            assert!((l[i] - r[i]).abs() < 1.0e-7);
        }
        let stats_f32 = measure_crest_factor_f32(&l);
        assert!(stats_f32.peak_abs > 0.0);
        assert_eq!(dsp_a.processed_frames(), 6);

        let short = vec![0.1_f64; 3];
        let mut long = vec![0.0_f64; 5];
        assert_eq!(
            dsp_b.process_block_mono(&short, &mut long),
            Err(AllpassError::BufferLengthMismatch)
        );
        let nan_in = vec![f64::NAN];
        let mut one_out = vec![0.0_f64; 1];
        assert_eq!(
            dsp_b.process_block_mono(&nan_in, &mut one_out),
            Err(AllpassError::NonFiniteInput)
        );
        assert_eq!(
            dsp_b.stage_coeffs(cfg.stages),
            Err(AllpassError::StageIndexOutOfBounds)
        );
    }
}

#[test]
fn reconfigure_and_harmonic_spread_behave_deterministically() {
    let cfg = AllpassPhaseRotatorConfig {
        sample_rate: 48_000.0,
        stages: 4,
        topology: AllpassTopology::SecondOrder,
        center_hz: 100.0,
        q: 1.0,
        spread: FrequencySpread::Harmonic,
        spread_octaves: 0.0,
        wet_mix: 1.0,
        invert_phase: true,
        output_gain_db: 0.0,
        denormal_threshold: 1.0e-24,
    };
    let created = AllpassPhaseRotatorDsp::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        assert_eq!(dsp.stage_frequency_hz(0), Ok(100.0));
        assert_eq!(dsp.stage_frequency_hz(1), Ok(200.0));
        assert_eq!(dsp.stage_frequency_hz(2), Ok(300.0));
        assert_eq!(dsp.stage_frequency_hz(3), Ok(400.0));
        let mut next = cfg;
        next.stages = 2;
        next.topology = AllpassTopology::FirstOrder;
        next.invert_phase = false;
        assert_eq!(dsp.reconfigure(next), Ok(()));
        assert_eq!(dsp.config().stages, 2);
        assert_eq!(
            dsp.stage_frequency_hz(2),
            Err(AllpassError::StageIndexOutOfBounds)
        );
    }
}
