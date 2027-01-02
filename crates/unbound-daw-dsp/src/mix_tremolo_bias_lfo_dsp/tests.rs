use super::*;

#[test]
fn default_config_is_valid_and_initializes() {
    let cfg = TremoloConfig::default();
    assert!(cfg.validate().is_ok());
    let dsp = StereoBiasTremolo::new(cfg);
    assert!(dsp.is_ok());
}

#[test]
fn rejects_invalid_parameters_with_chinese_errors() {
    let cases = [
        (
            TremoloConfig {
                sample_rate_hz: 0.0,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidSampleRate,
        ),
        (
            TremoloConfig {
                rate_hz: -1.0,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidRateHz,
        ),
        (
            TremoloConfig {
                depth: f32::NAN,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidDepth,
        ),
        (
            TremoloConfig {
                bias: f32::INFINITY,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidBias,
        ),
        (
            TremoloConfig {
                stereo_phase_deg: f32::NEG_INFINITY,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidPhaseOffset,
        ),
        (
            TremoloConfig {
                smooth_ms: -2.0,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidSmoothMs,
        ),
        (
            TremoloConfig {
                opto_release_ms: 0.0,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidReleaseMs,
        ),
        (
            TremoloConfig {
                square_softness: 0.0,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidSoftness,
        ),
        (
            TremoloConfig {
                drive: f32::NAN,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidDrive,
        ),
        (
            TremoloConfig {
                mix: f32::INFINITY,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidMix,
        ),
        (
            TremoloConfig {
                output_gain_db: f32::NAN,
                ..TremoloConfig::default()
            },
            TremoloError::InvalidGainDb,
        ),
    ];

    for (cfg, expected) in cases {
        let res = StereoBiasTremolo::new(cfg);
        assert_eq!(res.err(), Some(expected));
        assert!(!expected.as_zh_str().is_empty());
        assert!(!expected.as_zh_str().is_ascii());
    }
}

#[test]
fn stereo_phase_offset_creates_distinct_channel_gains() {
    let cfg = TremoloConfig {
        sample_rate_hz: 48_000.0,
        rate_hz: 5.0,
        depth: 0.9,
        bias: 0.0,
        waveform: LfoWaveform::BiasSine,
        stereo_phase_deg: 90.0,
        stereo_mode: StereoMode::Normal,
        smooth_ms: 2.0,
        opto_release_ms: 10.0,
        square_softness: 0.1,
        drive: 0.0,
        mix: 1.0,
        output_gain_db: 0.0,
        bypass: false,
    };
    let Ok(mut dsp) = StereoBiasTremolo::new(cfg) else {
        assert!(false);
        return;
    };

    let mut max_diff = 0.0f32;
    for _ in 0..4_800 {
        let (l, r) = dsp.process_sample(1.0, 1.0);
        let diff = (l - r).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff > 0.35);
}

#[test]
fn mono_mode_keeps_left_and_right_identical() {
    let cfg = TremoloConfig {
        stereo_phase_deg: 120.0,
        stereo_mode: StereoMode::Mono,
        waveform: LfoWaveform::BiasSquare,
        depth: 0.85,
        bias: 0.3,
        ..TremoloConfig::default()
    };
    let Ok(mut dsp) = StereoBiasTremolo::new(cfg) else {
        assert!(false);
        return;
    };

    for _ in 0..1_024 {
        let (l, r) = dsp.process_sample(0.6, 0.6);
        assert!((l - r).abs() < 1e-6);
    }
}

#[test]
fn inverted_mode_alternates_channels_in_antiphase() {
    let cfg = TremoloConfig {
        rate_hz: 4.0,
        depth: 1.0,
        bias: 0.0,
        stereo_mode: StereoMode::Inverted,
        smooth_ms: 1.0,
        opto_release_ms: 4.0,
        drive: 0.0,
        ..TremoloConfig::default()
    };
    let Ok(mut dsp) = StereoBiasTremolo::new(cfg) else {
        assert!(false);
        return;
    };

    let mut max_diff = 0.0f32;
    for _ in 0..6_000 {
        let (l, r) = dsp.process_sample(1.0, 1.0);
        let d = (l - r).abs();
        if d > max_diff {
            max_diff = d;
        }
    }
    assert!(max_diff > 0.6);
}

#[test]
fn bias_shifts_average_tremolo_gain_upward_and_downward() {
    let make_avg = |bias: f32| -> f32 {
        let cfg = TremoloConfig {
            sample_rate_hz: 48_000.0,
            rate_hz: 4.0,
            depth: 0.8,
            bias,
            waveform: LfoWaveform::BiasSine,
            stereo_mode: StereoMode::Mono,
            smooth_ms: 1.0,
            opto_release_ms: 5.0,
            drive: 0.0,
            ..TremoloConfig::default()
        };
        let Ok(mut dsp) = StereoBiasTremolo::new(cfg) else {
            return 0.0;
        };
        let frames = 12_000usize;
        let mut sum = 0.0f32;
        for _ in 0..frames {
            let (l, _) = dsp.process_sample(1.0, 1.0);
            sum += l;
        }
        sum / frames as f32
    };

    let avg_neg = make_avg(-0.8);
    let avg_zero = make_avg(0.0);
    let avg_pos = make_avg(0.8);
    assert!(avg_pos > avg_zero);
    assert!(avg_zero > avg_neg);
}

#[test]
fn square_waveform_produces_steeper_transitions_than_sine() {
    let max_delta = |waveform: LfoWaveform| -> f32 {
        let cfg = TremoloConfig {
            sample_rate_hz: 48_000.0,
            rate_hz: 6.0,
            depth: 1.0,
            bias: 0.0,
            waveform,
            stereo_mode: StereoMode::Mono,
            smooth_ms: 0.5,
            opto_release_ms: 3.0,
            square_softness: 0.05,
            drive: 0.0,
            ..TremoloConfig::default()
        };
        let Ok(mut dsp) = StereoBiasTremolo::new(cfg) else {
            return 0.0;
        };
        let mut prev = 0.0f32;
        for _ in 0..256 {
            let (l, _) = dsp.process_sample(1.0, 1.0);
            prev = l;
        }
        let mut peak_step = 0.0f32;
        for _ in 0..8_000 {
            let (l, _) = dsp.process_sample(1.0, 1.0);
            let step = (l - prev).abs();
            if step > peak_step {
                peak_step = step;
            }
            prev = l;
        }
        peak_step
    };

    assert!(max_delta(LfoWaveform::BiasSquare) > max_delta(LfoWaveform::BiasSine));
}

#[test]
fn smooth_ramp_prevents_instant_step_jumps_on_depth_change() {
    let cfg = TremoloConfig {
        depth: 0.0,
        smooth_ms: 20.0,
        drive: 0.0,
        ..TremoloConfig::default()
    };
    let Ok(mut dsp) = StereoBiasTremolo::new(cfg) else {
        assert!(false);
        return;
    };

    let (before_l, _) = dsp.process_sample(1.0, 1.0);
    assert!(dsp.set_depth(1.0).is_ok());
    let (after_l, _) = dsp.process_sample(1.0, 1.0);
    assert!((after_l - before_l).abs() < 0.05);
}

#[test]
fn bypass_returns_dry_input_and_sanitizes_non_finite() {
    let cfg = TremoloConfig {
        bypass: true,
        output_gain_db: 12.0,
        ..TremoloConfig::default()
    };
    let Ok(mut dsp) = StereoBiasTremolo::new(cfg) else {
        assert!(false);
        return;
    };

    let (l, r) = dsp.process_sample(0.25, -0.5);
    assert_eq!(l, 0.25);
    assert_eq!(r, -0.5);

    let (nl, nr) = dsp.process_sample(f32::NAN, f32::INFINITY);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
}

#[test]
fn block_and_interleaved_validation_and_processing() {
    let Ok(mut dsp) = StereoBiasTremolo::new(TremoloConfig::default()) else {
        assert!(false);
        return;
    };

    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    assert_eq!(
        dsp.process_block(&mut empty_l, &mut empty_r).err(),
        Some(TremoloError::BufferEmpty)
    );

    let mut mismatch_l = [0.5f32; 4];
    let mut mismatch_r = [0.5f32; 3];
    assert_eq!(
        dsp.process_block(&mut mismatch_l, &mut mismatch_r).err(),
        Some(TremoloError::ChannelLengthMismatch)
    );

    let mut odd = [0.1f32; 3];
    assert_eq!(
        dsp.process_interleaved(&mut odd).err(),
        Some(TremoloError::InterleavedLengthOdd)
    );

    let mut left = [0.5f32; 32];
    let mut right = [0.5f32; 32];
    let count = dsp.process_block(&mut left, &mut right);
    assert_eq!(count, Ok(32));
    assert_eq!(dsp.processed_frames(), 32);

    let mut interleaved = [0.4f32; 64];
    let frames = dsp.process_interleaved(&mut interleaved);
    assert_eq!(frames, Ok(32));
    assert_eq!(dsp.processed_frames(), 64);

    dsp.reset();
    assert_eq!(dsp.processed_frames(), 0);
    assert_eq!(dsp.phase(), 0.0);
    assert_eq!(dsp.last_gain_pair(), (1.0, 1.0));
}

#[test]
fn core_math_helpers_stay_bounded_and_accurate() {
    assert!((sin_turn(0.0)).abs() < 1e-5);
    assert!((sin_turn(0.25) - 1.0).abs() < 1e-3);
    assert!((sin_turn(0.5)).abs() < 1e-5);
    assert!((sin_turn(0.75) + 1.0).abs() < 1e-3);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-5);
    assert!(db_to_linear(6.0) > 1.9 && db_to_linear(6.0) < 2.1);
    assert!(db_to_linear(-6.0) > 0.45 && db_to_linear(-6.0) < 0.55);
}
