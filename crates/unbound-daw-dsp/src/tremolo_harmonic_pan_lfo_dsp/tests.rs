use super::{
    LfoWaveform, TremoloConfig, TremoloError, TremoloHarmonicPanProcessor, TremoloMode, cos_turns,
    sin_turns,
};

#[test]
fn default_config_valid_and_resets_cleanly() {
    let proc_res = TremoloHarmonicPanProcessor::default_for_sample_rate(48_000.0);
    assert!(proc_res.is_ok());
    let Ok(mut proc) = proc_res else {
        return;
    };

    let (first_l, first_r) = proc.process_frame(0.5, -0.5);
    assert!(first_l.is_finite() && first_r.is_finite());

    for _ in 0..256 {
        let _ = proc.process_frame(0.25, -0.25);
    }
    proc.reset();
    assert_eq!(proc.current_phase(), 0.0);
    assert_eq!(proc.last_lfo_pair(), (0.0, 0.0));

    let (after_l, after_r) = proc.process_frame(0.5, -0.5);
    assert!((after_l - first_l).abs() < 1.0e-6);
    assert!((after_r - first_r).abs() < 1.0e-6);
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let bad_sr = TremoloConfig {
        sample_rate_hz: 1_000.0,
        ..TremoloConfig::default()
    };
    assert_eq!(bad_sr.validate(), Err(TremoloError::InvalidSampleRate));
    assert!(TremoloError::InvalidSampleRate.message().contains("采样率"));

    let bad_rate = TremoloConfig {
        rate_hz: f32::NAN,
        ..TremoloConfig::default()
    };
    assert_eq!(bad_rate.validate(), Err(TremoloError::InvalidRateHz));
    assert!(TremoloError::InvalidRateHz.message().contains("调制速率"));

    let bad_depth = TremoloConfig {
        depth: 1.5,
        ..TremoloConfig::default()
    };
    assert_eq!(bad_depth.validate(), Err(TremoloError::InvalidDepth));
    assert!(TremoloError::InvalidDepth.message().contains("调制深度"));

    let bad_xo = TremoloConfig {
        crossover_hz: 50.0,
        ..TremoloConfig::default()
    };
    assert_eq!(bad_xo.validate(), Err(TremoloError::InvalidCrossoverHz));
    assert!(TremoloError::InvalidCrossoverHz.message().contains("分频"));

    let bad_phase = TremoloConfig {
        stereo_phase_deg: 400.0,
        ..TremoloConfig::default()
    };
    assert_eq!(
        bad_phase.validate(),
        Err(TremoloError::InvalidStereoPhaseDeg)
    );
    assert!(
        TremoloError::InvalidStereoPhaseDeg
            .message()
            .contains("相位")
    );

    let bad_mix = TremoloConfig {
        mix: -0.1,
        ..TremoloConfig::default()
    };
    assert_eq!(bad_mix.validate(), Err(TremoloError::InvalidMix));
    assert!(TremoloError::InvalidMix.message().contains("干湿"));

    let bad_skew = TremoloConfig {
        shape_skew: 0.99,
        ..TremoloConfig::default()
    };
    assert_eq!(bad_skew.validate(), Err(TremoloError::InvalidShapeSkew));
    assert!(TremoloError::InvalidShapeSkew.message().contains("偏置"));

    let bad_ramp = TremoloConfig {
        square_ramp_ms: 80.0,
        ..TremoloConfig::default()
    };
    assert_eq!(bad_ramp.validate(), Err(TremoloError::InvalidSmoothingMs));
    assert!(TremoloError::InvalidSmoothingMs.message().contains("平滑"));
}

#[test]
fn all_lfo_waveforms_bounded_and_finite() {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SquareRamp,
        LfoWaveform::SkewedSine,
    ];
    for wf in waveforms {
        let cfg = TremoloConfig {
            sample_rate_hz: 48_000.0,
            waveform: wf,
            rate_hz: 12.0,
            shape_skew: 0.4,
            square_ramp_ms: 4.0,
            ..TremoloConfig::default()
        };
        let Ok(mut proc) = TremoloHarmonicPanProcessor::new(cfg) else {
            assert!(false);
            return;
        };
        for _ in 0..4_800 {
            let (out_l, out_r) = proc.process_frame(0.7, -0.7);
            assert!(out_l.is_finite() && out_r.is_finite());
            let (lfo_l, lfo_r) = proc.last_lfo_pair();
            assert!((-1.0..=1.0).contains(&lfo_l));
            assert!((-1.0..=1.0).contains(&lfo_r));
        }
    }
}

#[test]
fn square_ramp_smooths_transitions() {
    let cfg = TremoloConfig {
        sample_rate_hz: 48_000.0,
        waveform: LfoWaveform::SquareRamp,
        mode: TremoloMode::Amplitude,
        rate_hz: 2.0,
        square_ramp_ms: 10.0,
        stereo_phase_deg: 0.0,
        ..TremoloConfig::default()
    };
    let Ok(mut proc) = TremoloHarmonicPanProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let _ = proc.process_frame(1.0, 1.0);
    let (lfo_first, _) = proc.last_lfo_pair();
    assert!(lfo_first > 0.0 && lfo_first < 0.5);
    for _ in 0..2_000 {
        let _ = proc.process_frame(1.0, 1.0);
    }
    let (lfo_settled, _) = proc.last_lfo_pair();
    assert!(lfo_settled > 0.99);
}

#[test]
fn skewed_sine_shifts_duty_balance() {
    let cfg_neg = TremoloConfig {
        waveform: LfoWaveform::SkewedSine,
        rate_hz: 10.0,
        shape_skew: -0.7,
        stereo_phase_deg: 0.0,
        ..TremoloConfig::default()
    };
    let cfg_pos = TremoloConfig {
        shape_skew: 0.7,
        ..cfg_neg
    };
    let (Ok(mut p_neg), Ok(mut p_pos)) = (
        TremoloHarmonicPanProcessor::new(cfg_neg),
        TremoloHarmonicPanProcessor::new(cfg_pos),
    ) else {
        assert!(false);
        return;
    };
    let mut pos_count_neg = 0usize;
    let mut pos_count_pos = 0usize;
    for _ in 0..4_800 {
        let _ = p_neg.process_frame(0.5, 0.5);
        let _ = p_pos.process_frame(0.5, 0.5);
        if p_neg.last_lfo_pair().0 > 0.0 {
            pos_count_neg += 1;
        }
        if p_pos.last_lfo_pair().0 > 0.0 {
            pos_count_pos += 1;
        }
    }
    assert!(pos_count_pos > pos_count_neg + 1_000);
}

#[test]
fn harmonic_mode_cross_modulates_low_and_high_bands() {
    let cfg = TremoloConfig {
        sample_rate_hz: 48_000.0,
        mode: TremoloMode::Harmonic,
        waveform: LfoWaveform::Sine,
        rate_hz: 5.0,
        depth: 1.0,
        crossover_hz: 800.0,
        stereo_phase_deg: 0.0,
        mix: 1.0,
        ..TremoloConfig::default()
    };
    let (Ok(mut low_proc), Ok(mut high_proc)) = (
        TremoloHarmonicPanProcessor::new(cfg),
        TremoloHarmonicPanProcessor::new(cfg),
    ) else {
        assert!(false);
        return;
    };

    let mut low_first_half = 0.0_f32;
    let mut high_first_half = 0.0_f32;
    let mut low_second_half = 0.0_f32;
    let mut high_second_half = 0.0_f32;
    let total = 9_600usize;
    for i in 0..total {
        let t = i as f32 / 48_000.0;
        let low_in = sin_turns(t * 100.0);
        let high_in = sin_turns(t * 5_000.0);
        let (low_out, _) = low_proc.process_frame(low_in, low_in);
        let (high_out, _) = high_proc.process_frame(high_in, high_in);
        if i < total / 2 {
            low_first_half += low_out * low_out;
            high_first_half += high_out * high_out;
        } else {
            low_second_half += low_out * low_out;
            high_second_half += high_out * high_out;
        }
    }
    assert!(low_first_half > low_second_half * 2.0);
    assert!(high_second_half > high_first_half * 2.0);
}

#[test]
fn amplitude_mode_stereo_phase_offset_creates_stereo_difference() {
    let cfg = TremoloConfig {
        mode: TremoloMode::Amplitude,
        waveform: LfoWaveform::Sine,
        rate_hz: 4.0,
        depth: 1.0,
        stereo_phase_deg: 180.0,
        mix: 1.0,
        ..TremoloConfig::default()
    };
    let Ok(mut proc) = TremoloHarmonicPanProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    for _ in 0..3_000 {
        let _ = proc.process_frame(1.0, 1.0);
    }
    let (out_l, out_r) = proc.process_frame(1.0, 1.0);
    assert!((out_l + out_r - 1.0).abs() < 0.01);
    assert!((out_l - out_r).abs() > 0.5);
}

#[test]
fn autopan_mode_preserves_equal_power() {
    let cfg = TremoloConfig {
        mode: TremoloMode::AutoPan,
        waveform: LfoWaveform::Sine,
        rate_hz: 2.0,
        depth: 1.0,
        mix: 1.0,
        ..TremoloConfig::default()
    };
    let Ok(mut proc) = TremoloHarmonicPanProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    for _ in 0..24_000 {
        let (out_l, out_r) = proc.process_frame(1.0, 1.0);
        let power = out_l * out_l + out_r * out_r;
        assert!((power - 1.0).abs() < 1.0e-4);
    }
    let s = sin_turns(0.125);
    let c = cos_turns(0.125);
    assert!((s * s + c * c - 1.0).abs() < 1.0e-4);
}

#[test]
fn dry_wet_mix_zero_is_passthrough() {
    let cfg = TremoloConfig {
        mode: TremoloMode::Harmonic,
        depth: 1.0,
        mix: 0.0,
        ..TremoloConfig::default()
    };
    let Ok(mut proc) = TremoloHarmonicPanProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let (out_l, out_r) = proc.process_frame(0.37, -0.81);
    assert!((out_l - 0.37).abs() < 1.0e-6);
    assert!((out_r - (-0.81)).abs() < 1.0e-6);
}

#[test]
fn nan_inf_and_denormal_inputs_are_sanitized() {
    let Ok(mut proc) = TremoloHarmonicPanProcessor::default_for_sample_rate(48_000.0) else {
        assert!(false);
        return;
    };
    let bad_inputs = [
        (f32::NAN, f32::INFINITY),
        (f32::NEG_INFINITY, 1.0e-38),
        (-1.0e-35, f32::NAN),
    ];
    for (l, r) in bad_inputs {
        let (out_l, out_r) = proc.process_frame(l, r);
        assert_eq!(out_l, 0.0);
        assert_eq!(out_r, 0.0);
    }
    let (recovered_l, recovered_r) = proc.process_frame(0.5, -0.5);
    assert!(recovered_l.is_finite() && recovered_r.is_finite());
}

#[test]
fn process_stereo_slices_matches_frame_by_frame() {
    let Ok(mut a) = TremoloHarmonicPanProcessor::default_for_sample_rate(48_000.0) else {
        assert!(false);
        return;
    };
    let Ok(mut b) = TremoloHarmonicPanProcessor::default_for_sample_rate(48_000.0) else {
        assert!(false);
        return;
    };
    let mut left_a = [0.1, -0.2, 0.3, -0.4, 0.5, -0.6, 0.7, -0.8];
    let mut right_a = [-0.1, 0.2, -0.3, 0.4, -0.5, 0.6, -0.7, 0.8];
    let mut left_b = left_a;
    let mut right_b = right_a;

    a.process_stereo_slices(&mut left_a, &mut right_a);
    for i in 0..left_b.len() {
        let (l, r) = b.process_frame(left_b[i], right_b[i]);
        left_b[i] = l;
        right_b[i] = r;
    }
    assert_eq!(left_a, left_b);
    assert_eq!(right_a, right_b);
}
