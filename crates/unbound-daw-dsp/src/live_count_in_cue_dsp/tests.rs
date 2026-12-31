use super::{
    CountInCueConfig, CountInCueEngine, CountInCueError, CountInState, CueBeatKind, DENORMAL_FLOOR,
    FNV1A_OFFSET_BASIS, Subdivision, compute_fnv1a_digest, sanitize_sample, soft_limit_sample,
};

#[test]
fn config_validation_rejects_invalid_values_with_chinese_errors() {
    let cases = [
        CountInCueConfig {
            sample_rate_hz: 0.0,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            sample_rate_hz: f32::NAN,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            bpm: 10.0,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            bpm: f32::INFINITY,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            beats_per_bar: 0,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            count_in_bars: 0,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            accent_freq_hz: 30_000.0,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            normal_freq_hz: 50.0,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            subdivision_freq_hz: f32::NAN,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            attack_ms: 0.0,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            decay_ms: 1_000.0,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            accent_gain: -0.1,
            ..CountInCueConfig::default()
        },
        CountInCueConfig {
            limiter_ceiling: 1.5,
            ..CountInCueConfig::default()
        },
    ];

    for cfg in cases {
        let err = CountInCueEngine::new(cfg).err();
        assert!(err.is_some());
        if let Some(error) = err {
            let msg = error.to_string();
            assert!(!msg.is_empty());
            assert!(msg.chars().any(|ch| ch as u32 >= 0x4E00));
        }
    }
}

#[test]
fn state_machine_runs_one_bar_count_in_and_completes() -> Result<(), CountInCueError> {
    let cfg = CountInCueConfig {
        sample_rate_hz: 48_000.0,
        bpm: 120.0,
        beats_per_bar: 4,
        count_in_bars: 1,
        subdivision: Subdivision::Quarter,
        ..CountInCueConfig::default()
    };
    let mut engine = CountInCueEngine::new(cfg)?;
    assert_eq!(engine.state(), CountInState::Idle);

    engine.start()?;
    assert_eq!(engine.state(), CountInState::CountingIn);
    assert_eq!(
        engine.start().err(),
        Some(CountInCueError::InvalidStateForStart)
    );

    let mut total_events = 0_usize;
    let mut accent_count = 0_usize;
    let mut normal_count = 0_usize;
    let mut block = [0.0_f32; 512];
    let mut completed = false;

    for _ in 0..220 {
        let report = engine.process_block(&mut block);
        for event in report.emitted_events() {
            total_events += 1;
            match event.kind {
                CueBeatKind::Accent => accent_count += 1,
                CueBeatKind::Normal => normal_count += 1,
                CueBeatKind::Subdivision => {}
            }
        }
        assert!(block.iter().all(|s| s.is_finite()));
        assert!(report.peak_output <= cfg.limiter_ceiling);
        if report.completed_in_block {
            completed = true;
            break;
        }
    }

    assert!(completed);
    assert_eq!(engine.state(), CountInState::Completed);
    assert_eq!(total_events, 4);
    assert_eq!(accent_count, 1);
    assert_eq!(normal_count, 3);
    Ok(())
}

#[test]
fn cancel_and_reset_silence_output_immediately() -> Result<(), CountInCueError> {
    let mut engine = CountInCueEngine::new(CountInCueConfig::default())?;
    engine.start()?;
    let mut first = [0.0_f32; 256];
    let r1 = engine.process_block(&mut first);
    assert!(r1.peak_output > 0.05);

    engine.cancel();
    assert_eq!(engine.state(), CountInState::Cancelled);
    let mut after_cancel = [0.0_f32; 256];
    let r2 = engine.process_block(&mut after_cancel);
    assert_eq!(r2.peak_output, 0.0);
    assert!(after_cancel.iter().all(|&s| s == 0.0));

    engine.reset();
    assert_eq!(engine.state(), CountInState::Idle);
    assert_eq!(engine.telemetry().emitted_steps, 0);
    Ok(())
}

#[test]
fn accent_peak_exceeds_normal_and_subdivision() -> Result<(), CountInCueError> {
    let cfg = CountInCueConfig {
        sample_rate_hz: 48_000.0,
        bpm: 120.0,
        beats_per_bar: 2,
        count_in_bars: 1,
        subdivision: Subdivision::Eighth,
        emit_subdivision_pulses: true,
        accent_gain: 0.9,
        normal_gain: 0.5,
        subdivision_gain: 0.25,
        decay_ms: 30.0,
        ..CountInCueConfig::default()
    };
    let mut engine = CountInCueEngine::new(cfg)?;
    engine.start()?;

    let mut accent_buf = [0.0_f32; 12_000];
    let mut sub_buf = [0.0_f32; 12_000];
    let mut normal_buf = [0.0_f32; 12_000];

    let r_acc = engine.process_block(&mut accent_buf);
    let r_sub = engine.process_block(&mut sub_buf);
    let r_norm = engine.process_block(&mut normal_buf);

    assert!(r_acc.peak_output > r_norm.peak_output);
    assert!(r_norm.peak_output > r_sub.peak_output);
    Ok(())
}

#[test]
fn sanitizer_and_soft_limiter_handle_nan_inf_denormal_and_overload() -> Result<(), CountInCueError>
{
    assert_eq!(sanitize_sample(f32::NAN), (0.0, true));
    assert_eq!(sanitize_sample(f32::INFINITY), (0.0, true));
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_sample(DENORMAL_FLOOR * 0.1), (0.0, true));
    assert_eq!(sanitize_sample(-0.0), (0.0, false));

    let (val, sanitized, limited) = soft_limit_sample(5.0, 0.9);
    assert!(!sanitized);
    assert!(limited);
    assert!(val.is_finite());
    assert!(val <= 0.9 && val >= 0.85);

    let mut engine = CountInCueEngine::new(CountInCueConfig::default())?;
    let mut buf = [
        f32::NAN,
        f32::INFINITY,
        -f32::INFINITY,
        DENORMAL_FLOOR * 0.5,
        4.0,
        -4.0,
        0.1,
    ];
    let (sanitized_count, limited_count, digest) = engine.sanitize_and_limit_in_place(&mut buf);
    assert_eq!(sanitized_count, 4);
    assert_eq!(limited_count, 2);
    assert_ne!(digest, FNV1A_OFFSET_BASIS);
    assert!(
        buf.iter()
            .all(|s| s.is_finite() && s.abs() <= engine.config().limiter_ceiling)
    );
    Ok(())
}

#[test]
fn stereo_block_matches_mono_and_checks_length() -> Result<(), CountInCueError> {
    let mut engine = CountInCueEngine::new(CountInCueConfig::default())?;
    let mut short_left = [0.0_f32; 16];
    let mut long_right = [0.0_f32; 32];
    let err = engine
        .process_stereo_block(&mut short_left, &mut long_right)
        .err();
    assert_eq!(
        err,
        Some(CountInCueError::StereoLengthMismatch {
            left_len: 16,
            right_len: 32,
        })
    );

    engine.start()?;
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    let report = engine.process_stereo_block(&mut left, &mut right)?;
    assert_eq!(left, right);
    assert_eq!(report.block_digest, compute_fnv1a_digest(&left));
    Ok(())
}

#[test]
fn deterministic_fnv1a_digest_across_44k_48k_96k() -> Result<(), CountInCueError> {
    let sample_rates = [44_100.0_f32, 48_000.0_f32, 96_000.0_f32];
    let mut digests = [0_u64; 3];

    for (idx, &sr) in sample_rates.iter().enumerate() {
        let cfg = CountInCueConfig {
            sample_rate_hz: sr,
            bpm: 128.0,
            beats_per_bar: 4,
            count_in_bars: 1,
            subdivision: Subdivision::Quarter,
            ..CountInCueConfig::default()
        };
        let mut engine_a = CountInCueEngine::new(cfg)?;
        let mut engine_b = CountInCueEngine::new(cfg)?;
        engine_a.start()?;
        engine_b.start()?;

        let mut buf_a = [0.0_f32; 1024];
        let mut buf_b = [0.0_f32; 256];
        let total_frames = (sr * 2.0) as usize;

        let mut done_a = 0_usize;
        while done_a < total_frames {
            let chunk = (total_frames - done_a).min(buf_a.len());
            engine_a.process_block(&mut buf_a[..chunk]);
            done_a += chunk;
        }

        let mut done_b = 0_usize;
        while done_b < total_frames {
            let chunk = (total_frames - done_b).min(buf_b.len());
            engine_b.process_block(&mut buf_b[..chunk]);
            done_b += chunk;
        }

        let digest_a = engine_a.telemetry().stream_digest;
        let digest_b = engine_b.telemetry().stream_digest;
        assert_eq!(digest_a, digest_b);
        assert_ne!(digest_a, FNV1A_OFFSET_BASIS);
        digests[idx] = digest_a;
    }

    assert_ne!(digests[0], digests[1]);
    assert_ne!(digests[1], digests[2]);
    assert_ne!(digests[0], digests[2]);
    Ok(())
}
