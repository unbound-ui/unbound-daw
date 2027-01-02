use super::*;

#[test]
fn test_config_validation_and_chinese_errors() {
    let base = FlangerConfig::preset_classic_jet(48_000.0);
    assert!(base.validate().is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1000.0;
    let err = bad_sr.validate().err();
    assert_eq!(err, Some(FlangerError::InvalidSampleRate));
    assert!(
        FlangerError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_fb = base;
    bad_fb.feedback_gain = 1.05;
    assert_eq!(
        bad_fb.validate().err(),
        Some(FlangerError::InvalidFeedbackGain)
    );
    assert!(
        FlangerError::InvalidFeedbackGain
            .message_zh()
            .contains("反馈增益")
    );

    let mut bad_delay = base;
    bad_delay.sample_rate_hz = 384_000.0;
    bad_delay.base_delay_ms = 20.0;
    bad_delay.depth_ms = 10.0;
    assert_eq!(
        bad_delay.validate().err(),
        Some(FlangerError::DelayOutOfBounds)
    );
    assert!(
        FlangerError::DelayOutOfBounds
            .message_zh()
            .contains("容量上限")
    );

    let mut bad_hp = base;
    bad_hp.highpass_cutoff_hz = 5.0;
    assert_eq!(
        bad_hp.validate().err(),
        Some(FlangerError::InvalidHighpassCutoffHz)
    );
    assert!(
        FlangerError::InvalidHighpassCutoffHz
            .message_zh()
            .contains("高通")
    );

    let mut bad_ch = base;
    bad_ch.channels = 0;
    assert_eq!(bad_ch.validate().err(), Some(FlangerError::InvalidChannels));
}

#[test]
fn test_presets_all_valid_and_distinct_checksums() {
    let sr = 48_000.0;
    let presets = [
        FlangerConfig::preset_classic_jet(sr),
        FlangerConfig::preset_subtle_tape(sr),
        FlangerConfig::preset_through_zero(sr),
        FlangerConfig::preset_metallic_resonator(sr),
        FlangerConfig::preset_allpass_phaser_comb(sr),
    ];
    let mut checksums = [0u64; 5];
    let mut i = 0;
    while i < presets.len() {
        assert!(presets[i].validate().is_ok());
        let report = audit_flanger_config(&presets[i]);
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert!(r.is_bibo_stable);
            assert!(r.peak_gain_linear > 0.0);
            checksums[i] = r.config_checksum;
        }
        i += 1;
    }
    let mut a = 0;
    while a < checksums.len() {
        let mut b = a + 1;
        while b < checksums.len() {
            assert_ne!(checksums[a], checksums[b]);
            b += 1;
        }
        a += 1;
    }
}

#[test]
fn test_feedforward_comb_notches_and_peaks() {
    let cfg = FlangerConfig {
        topology: FlangerTopology::Feedforward,
        polarity: PolarityMode::Positive,
        feedforward_gain: 1.0,
        feedback_gain: 0.0,
        ..FlangerConfig::preset_subtle_tape(48_000.0)
    };
    let delay_samples = 48.0;
    let mut notches = [0.0f64; 8];
    let count = comb_notch_frequencies(
        48_000.0,
        delay_samples,
        PolarityMode::Positive,
        &mut notches,
    );
    assert!(count >= 4);
    assert!((notches[0] - 500.0).abs() < 1.0e-6);
    assert!((notches[1] - 1500.0).abs() < 1.0e-6);

    let at_notch = evaluate_comb_response(&cfg, delay_samples, notches[0]);
    assert!(at_notch.is_ok());
    if let Ok(pt) = at_notch {
        assert!(pt.magnitude_linear < 1.0e-4);
        assert!(pt.magnitude_db < -60.0);
    }

    let at_peak = evaluate_comb_response(&cfg, delay_samples, 1000.0);
    assert!(at_peak.is_ok());
    if let Ok(pt) = at_peak {
        assert!((pt.magnitude_linear - 2.0).abs() < 1.0e-3);
    }
}

#[test]
fn test_allpass_comb_flat_magnitude_response() {
    let cfg = FlangerConfig::preset_allpass_phaser_comb(48_000.0);
    let freqs = [120.0, 440.0, 1234.0, 3500.0, 9800.0, 18000.0];
    let mut i = 0;
    while i < freqs.len() {
        let pt = evaluate_comb_response(&cfg, 72.0, freqs[i]);
        assert!(pt.is_ok());
        if let Ok(resp) = pt {
            assert!((resp.magnitude_linear - 1.0).abs() < 1.0e-4);
        }
        i += 1;
    }
}

#[test]
fn test_feedback_comb_impulse_stability_and_decay() {
    let cfg = FlangerConfig {
        topology: FlangerTopology::Feedback,
        polarity: PolarityMode::Positive,
        base_delay_ms: 2.0,
        depth_ms: 0.0,
        feedback_gain: 0.85,
        feedforward_gain: 0.0,
        wet_dry_mix: 1.0,
        output_gain_db: 0.0,
        soft_clip_feedback: false,
        ..FlangerConfig::preset_metallic_resonator(48_000.0)
    };
    let mut proc = match CombFlangerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let first = proc.process_sample(0, 1.0);
    assert!((first - 1.0).abs() < 1.0e-6);

    let mut max_early = 0.0f64;
    let mut max_late = 0.0f64;
    let mut n = 1usize;
    while n < 4096 {
        let y = proc.process_sample(0, 0.0);
        assert!(y.is_finite());
        let ay = if y < 0.0 { -y } else { y };
        if n <= 300 && ay > max_early {
            max_early = ay;
        }
        if n >= 3000 && ay > max_late {
            max_late = ay;
        }
        n += 1;
    }
    assert!(max_early > 0.4);
    assert!(max_late < max_early);
}

#[test]
fn test_nan_inf_sanitization_and_soft_clip() {
    let cfg = FlangerConfig {
        soft_clip_feedback: true,
        feedback_gain: 0.96,
        ..FlangerConfig::preset_classic_jet(48_000.0)
    };
    let mut proc = match CombFlangerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let out_nan = proc.process_sample(0, f64::NAN);
    let out_inf = proc.process_sample(0, f64::INFINITY);
    let out_ninf = proc.process_sample(0, f64::NEG_INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert!(out_ninf.is_finite());
    assert_eq!(out_nan, 0.0);

    let mut k = 0;
    while k < 2000 {
        let y = proc.process_sample(0, 10.0);
        assert!(y.is_finite());
        assert!(y.abs() < 20.0);
        k += 1;
    }
}

#[test]
fn test_stereo_phase_offset_and_block_processing() {
    let cfg = FlangerConfig::preset_classic_jet(48_000.0);
    let mut proc = match CombFlangerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let phase_l0 = proc.current_lfo_phase(0);
    let phase_r0 = proc.current_lfo_phase(1);
    assert!((phase_r0 - phase_l0 - 0.25).abs() < 1.0e-6);

    let in_l = [0.2f64; 128];
    let in_r = [0.2f64; 128];
    let mut out_l = [0.0f64; 128];
    let mut out_r = [0.0f64; 128];
    let res = proc.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r);
    assert!(res.is_ok());

    let mut any_diff = false;
    let mut i = 0;
    while i < 128 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
        if (out_l[i] - out_r[i]).abs() > 1.0e-5 {
            any_diff = true;
        }
        i += 1;
    }
    assert!(any_diff);

    assert_eq!(
        proc.process_block_mono(&[], &mut []).err(),
        Some(FlangerError::ZeroBlockSize)
    );
    assert_eq!(
        proc.process_block_mono(&in_l, &mut out_l[..64]).err(),
        Some(FlangerError::BufferLengthMismatch)
    );
    let mut buf_f32 = [0.1f32; 64];
    assert!(proc.process_block_f32(0, &mut buf_f32).is_ok());
    assert_eq!(
        proc.process_block_f32(5, &mut buf_f32).err(),
        Some(FlangerError::InvalidChannels)
    );
}

#[test]
fn test_all_interpolation_modes_and_through_zero() {
    let modes = [
        InterpolationMode::Linear,
        InterpolationMode::CubicHermite,
        InterpolationMode::Lagrange4,
        InterpolationMode::ThiranAllpass,
    ];
    let mut m = 0;
    while m < modes.len() {
        let cfg = FlangerConfig {
            interpolation: modes[m],
            ..FlangerConfig::preset_through_zero(48_000.0)
        };
        let mut proc = match CombFlangerProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => return assert!(false),
        };
        let mut energy = 0.0f64;
        let mut i = 0;
        while i < 512 {
            let x = if i == 0 {
                1.0
            } else {
                0.25 * (i as f64 * 0.1).sin()
            };
            let y = proc.process_sample(0, x);
            assert!(y.is_finite());
            energy += y * y;
            i += 1;
        }
        assert!(energy > 0.0);
        m += 1;
    }
}

#[test]
fn test_lfo_waveforms_bounds_and_reset() {
    let waves = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::RaisedCosine,
        LfoWaveform::SineCubed,
    ];
    let mut w = 0;
    while w < waves.len() {
        let mut step = 0;
        while step <= 100 {
            let p = (step as f64) / 100.0;
            let v = waves[w].evaluate_bipolar(p);
            assert!(v.is_finite());
            assert!(v >= -1.000_001 && v <= 1.000_001);
            step += 1;
        }
        w += 1;
    }

    let mut proc = match CombFlangerProcessor::new(FlangerConfig::preset_classic_jet(48_000.0)) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut i = 0;
    while i < 200 {
        let _ = proc.process_sample(0, 0.5);
        i += 1;
    }
    assert!(proc.flush_tail_energy() > 0.0);
    proc.reset();
    assert_eq!(proc.flush_tail_energy(), 0.0);
    assert_eq!(proc.current_lfo_phase(0), 0.0);
}
