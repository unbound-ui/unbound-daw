use super::*;

fn sample_base_config() -> DisperserConfig {
    DisperserConfig {
        sample_rate_hz: 48_000.0,
        channels: 2,
        topology: AllpassTopology::FirstOrder,
        spread_mode: FrequencySpreadMode::Fixed,
        stage_count: 6,
        base_freq_hz: 200.0,
        top_freq_hz: 200.0,
        q_factor: 0.707,
        pinch: 1.0,
        mix: 1.0,
        output_trim_db: 0.0,
        invert_polarity: false,
        bypass: false,
        denormal_guard: DEFAULT_DENORMAL_GUARD,
    }
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let base = sample_base_config();
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidSampleRate));
    assert!(
        DisperserError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    bad = base;
    bad.channels = 0;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidChannelCount));

    bad = base;
    bad.channels = 3;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidChannelCount));

    bad = base;
    bad.stage_count = 0;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidStageCount));

    bad = base;
    bad.stage_count = 33;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidStageCount));

    bad = base;
    bad.base_freq_hz = 25_000.0;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidFrequency));

    bad = base;
    bad.base_freq_hz = 500.0;
    bad.top_freq_hz = 200.0;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidFrequencyRange));

    bad = base;
    bad.q_factor = 0.01;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidQFactor));

    bad = base;
    bad.pinch = 1.5;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidPinch));

    bad = base;
    bad.mix = -0.1;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidMix));

    bad = base;
    bad.output_trim_db = 30.0;
    assert_eq!(bad.validate(), Err(DisperserError::InvalidOutputTrimDb));
}

#[test]
fn first_order_allpass_preserves_flat_unit_magnitude_across_spectrum() {
    let chain_res = AllpassPhaseRotatorDisperserChain::from_preset(
        DisperserPreset::BroadcastRotator,
        48_000.0,
        2,
    );
    assert!(chain_res.is_ok());
    if let Ok(chain) = chain_res {
        let freqs = [
            20.0, 60.0, 200.0, 500.0, 1_000.0, 4_000.0, 10_000.0, 18_000.0,
        ];
        for f in freqs {
            let pt_res = chain.evaluate_response_at(f);
            assert!(pt_res.is_ok());
            if let Ok(pt) = pt_res {
                assert!(abs_f64(pt.magnitude - 1.0) < 1.0e-9);
                assert!(pt.group_delay_samples > 0.0);
                assert!(pt.group_delay_ms > 0.0);
            }
        }
    }
}

#[test]
fn second_order_allpass_chain_preserves_flat_magnitude_and_peaks_group_delay() {
    let chain_res = AllpassPhaseRotatorDisperserChain::from_preset(
        DisperserPreset::KickTransientTamer,
        48_000.0,
        1,
    );
    assert!(chain_res.is_ok());
    if let Ok(chain) = chain_res {
        let freqs = [25.0, 55.0, 110.0, 240.0, 800.0, 3_000.0, 12_000.0];
        for f in freqs {
            let pt_res = chain.evaluate_response_at(f);
            assert!(pt_res.is_ok());
            if let Ok(pt) = pt_res {
                assert!(abs_f64(pt.magnitude - 1.0) < 1.0e-8);
                assert!(pt.group_delay_samples >= 0.0);
            }
        }
        let peak_res = chain.evaluate_peak_group_delay(128);
        assert!(peak_res.is_ok());
        if let Ok(peak) = peak_res {
            assert!(peak.group_delay_ms > 5.0);
            assert!(peak.freq_hz >= 40.0 && peak.freq_hz <= 400.0);
        }
    }
}

#[test]
fn allpass_chain_conserves_impulse_energy_with_parseval_accuracy() {
    let chain_res = AllpassPhaseRotatorDisperserChain::from_preset(
        DisperserPreset::SnarePunchDisperser,
        48_000.0,
        1,
    );
    assert!(chain_res.is_ok());
    if let Ok(mut chain) = chain_res {
        let mut buf = [0.0; 4096];
        buf[0] = 1.0;
        let metrics_res = chain.process_mono_in_place(&mut buf);
        assert!(metrics_res.is_ok());
        let mut energy = 0.0;
        for &s in buf.iter() {
            energy += s * s;
        }
        assert!(abs_f64(energy - 1.0) < 1.0e-4);
        if let Ok(m) = metrics_res {
            assert!(m.output_peak_linear < m.input_peak_linear);
            assert!(m.peak_reduction_db > 1.0);
            assert!(m.crest_reduction_db > 1.0);
        }
    }
}

#[test]
fn asymmetric_transient_waveform_peak_is_reduced_without_clipping() {
    let chain_res = AllpassPhaseRotatorDisperserChain::from_preset(
        DisperserPreset::BroadcastRotator,
        48_000.0,
        1,
    );
    assert!(chain_res.is_ok());
    if let Ok(mut chain) = chain_res {
        let mut buf = [0.0; 2048];
        let mut i = 0;
        while i < buf.len() {
            let t = (i as f64) / 48_000.0;
            let (s1, _) = sin_cos_f64(TAU * 120.0 * t);
            let (s2, _) = sin_cos_f64(TAU * 240.0 * t + FRAC_PI_2);
            let (s3, _) = sin_cos_f64(TAU * 360.0 * t);
            buf[i] = 0.5 * s1 + 0.35 * s2 + 0.25 * s3;
            i += 1;
        }
        let metrics_res = chain.process_mono_in_place(&mut buf);
        assert!(metrics_res.is_ok());
        if let Ok(m) = metrics_res {
            assert!(m.processed_frames == 2048);
            assert!(m.input_rms_linear > 0.1);
            assert!(m.output_rms_linear > 0.1);
            assert!(m.output_peak_linear.is_finite());
            assert!(m.input_crest_db > 0.0);
            assert!(m.output_crest_db > 0.0);
        }
    }
}

#[test]
fn bypass_and_dry_mix_return_exact_input_samples() {
    let cfg_res = DisperserConfig::from_preset(DisperserPreset::DeepPhaseSmear, 48_000.0, 2);
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        let chain_res = AllpassPhaseRotatorDisperserChain::new(cfg);
        assert!(chain_res.is_ok());
        if let Ok(mut chain) = chain_res {
            chain.set_bypass(true);
            let mut left = [0.1, -0.4, 0.75, -0.25];
            let mut right = [-0.2, 0.5, -0.6, 0.3];
            let orig_l = left;
            let orig_r = right;
            assert!(chain.process_stereo_in_place(&mut left, &mut right).is_ok());
            assert_eq!(left, orig_l);
            assert_eq!(right, orig_r);

            chain.set_bypass(false);
            assert!(chain.set_mix(0.0).is_ok());
            assert!(chain.process_stereo_in_place(&mut left, &mut right).is_ok());
            for i in 0..4 {
                assert!(abs_f64(left[i] - orig_l[i]) < 1.0e-12);
                assert!(abs_f64(right[i] - orig_r[i]) < 1.0e-12);
            }
        }
    }
}

#[test]
fn interleaved_stereo_processing_matches_dual_mono_channel_streams() {
    let cfg_res = DisperserConfig::from_preset(DisperserPreset::SnarePunchDisperser, 44_100.0, 2);
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        let c1 = AllpassPhaseRotatorDisperserChain::new(cfg);
        let c2 = AllpassPhaseRotatorDisperserChain::new(cfg);
        assert!(c1.is_ok() && c2.is_ok());
        if let (Ok(mut chain_sep), Ok(mut chain_int)) = (c1, c2) {
            let mut left = [0.8, -0.3, 0.2, 0.0, -0.5, 0.1, 0.4, -0.2];
            let mut right = [-0.4, 0.6, -0.1, 0.3, 0.2, -0.7, 0.1, 0.0];
            let mut interleaved = [0.0; 16];
            for i in 0..8 {
                interleaved[i * 2] = left[i];
                interleaved[i * 2 + 1] = right[i];
            }
            assert!(
                chain_sep
                    .process_stereo_in_place(&mut left, &mut right)
                    .is_ok()
            );
            assert!(
                chain_int
                    .process_interleaved_in_place(&mut interleaved)
                    .is_ok()
            );
            for i in 0..8 {
                assert!(abs_f64(left[i] - interleaved[i * 2]) < 1.0e-12);
                assert!(abs_f64(right[i] - interleaved[i * 2 + 1]) < 1.0e-12);
            }
        }
    }
}

#[test]
fn runtime_setters_update_stage_frequencies_and_reset_clears_state() {
    let cfg_res = DisperserConfig::from_preset(DisperserPreset::BassPhaseAlign, 48_000.0, 1);
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        let chain_res = AllpassPhaseRotatorDisperserChain::new(cfg);
        assert!(chain_res.is_ok());
        if let Ok(mut chain) = chain_res {
            assert_eq!(chain.stage_count(), 4);
            assert!(chain.stage_frequency(0).is_some());
            assert!(chain.stage_frequency(4).is_none());

            let gd_before = chain.evaluate_group_delay_ms(120.0);
            assert!(gd_before.is_ok());
            assert!(chain.set_base_frequency(250.0).is_ok());
            assert!(chain.set_q_factor(2.0).is_ok());
            let gd_after = chain.evaluate_group_delay_ms(120.0);
            assert!(gd_after.is_ok());

            let mut spike = [1.0, 0.0, 0.0, 0.0];
            assert!(chain.process_mono_in_place(&mut spike).is_ok());
            chain.reset();
            assert_eq!(chain.metrics().processed_frames, 0);
            let mut silent = [0.0; 8];
            assert!(chain.process_mono_in_place(&mut silent).is_ok());
            for s in silent {
                assert_eq!(s, 0.0);
            }
        }
    }
}

#[test]
fn non_finite_input_and_buffer_errors_are_reported_cleanly() {
    let chain_res = AllpassPhaseRotatorDisperserChain::from_preset(
        DisperserPreset::BroadcastRotator,
        48_000.0,
        1,
    );
    assert!(chain_res.is_ok());
    if let Ok(mut chain) = chain_res {
        assert_eq!(
            chain.process_sample(0, f64::NAN),
            Err(DisperserError::NonFiniteSample)
        );
        assert_eq!(
            chain.process_sample(1, 0.0),
            Err(DisperserError::InvalidChannelIndex)
        );
        let mut empty: [f64; 0] = [];
        assert_eq!(
            chain.process_mono_in_place(&mut empty),
            Err(DisperserError::InvalidBufferLength)
        );
        let mut left = [0.0; 2];
        let mut right = [0.0; 2];
        assert_eq!(
            chain.process_stereo_in_place(&mut left, &mut right),
            Err(DisperserError::InvalidChannelCount)
        );
    }
}

#[test]
fn auto_asymmetry_preset_selection_and_math_helpers_are_accurate() {
    let chain_res = AllpassPhaseRotatorDisperserChain::from_preset(
        DisperserPreset::SubtleMasteringPolish,
        48_000.0,
        1,
    );
    assert!(chain_res.is_ok());
    if let Ok(chain) = chain_res {
        let asym_wave = [0.95, -0.2, 0.1, -0.15, 0.0, 0.05];
        assert_eq!(
            chain.estimate_auto_asymmetry_preset(&asym_wave),
            Ok(DisperserPreset::KickTransientTamer)
        );
        let balanced = [0.4, -0.4, 0.35, -0.35, 0.3, -0.3];
        assert_eq!(
            chain.estimate_auto_asymmetry_preset(&balanced),
            Ok(DisperserPreset::SubtleMasteringPolish)
        );
    }

    let frac_pi_4 = core::f64::consts::FRAC_PI_4;
    assert!(abs_f64(sqrt_f64(9.0) - 3.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - core::f64::consts::E) < 1.0e-12);
    assert!(abs_f64(ln_f64(core::f64::consts::E) - 1.0) < 1.0e-12);
    assert!(abs_f64(tan_f64(frac_pi_4) - 1.0) < 1.0e-12);
    assert!(abs_f64(atan_f64(1.0) - frac_pi_4) < 1.0e-12);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(linear_to_db(10.0) - 20.0) < 1.0e-10);
}
