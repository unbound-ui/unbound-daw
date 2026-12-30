use super::{
    DMX_FRAME_SIZE, DMX_TARGET_HZ, DimmerReactiveConfig, DspFadeCurve, ShowDmxFrameEngine,
};

fn default_config() -> DimmerReactiveConfig {
    DimmerReactiveConfig {
        sample_rate_hz: 48_000.0,
        attack_ms: 0.0,
        release_ms: 20.0,
        transient_threshold: 0.5,
        gamma: 2.2,
        floor_u8: 0,
        ceiling_u8: 255,
    }
}

#[test]
fn frame_cadence_44hz_at_48khz_within_one_sample() {
    let config = default_config();
    let mut engine = ShowDmxFrameEngine::new(config);
    let expected_period = 48_000.0_f64 / DMX_TARGET_HZ as f64;
    let total_samples = 480_000_usize;
    let mut last_trigger_sample = None;
    let mut trigger_count = 0_usize;
    let mut max_interval_err = 0.0_f64;

    for sample_idx in 0..total_samples {
        if engine.process_audio_block(&[0.0], config).is_some() {
            trigger_count += 1;
            if let Some(prev) = last_trigger_sample {
                let interval = (sample_idx - prev) as f64;
                let err = (interval - expected_period).abs();
                if err > max_interval_err {
                    max_interval_err = err;
                }
            }
            last_trigger_sample = Some(sample_idx);
        }
    }

    assert_eq!(trigger_count, 440);
    assert!(max_interval_err <= 1.0);
}

#[test]
fn all_fade_curves_align_endpoints_and_clamp() {
    let curves = [
        DspFadeCurve::Linear,
        DspFadeCurve::SCurve,
        DspFadeCurve::Exponential,
        DspFadeCurve::Logarithmic,
        DspFadeCurve::Snap,
    ];
    for curve in curves {
        assert_eq!(
            ShowDmxFrameEngine::interpolate_fade(12, 240, 0.0, curve),
            12
        );
        assert_eq!(
            ShowDmxFrameEngine::interpolate_fade(12, 240, 1.0, curve),
            240
        );
        assert_eq!(
            ShowDmxFrameEngine::interpolate_fade(240, 12, 0.0, curve),
            240
        );
        assert_eq!(
            ShowDmxFrameEngine::interpolate_fade(240, 12, 1.0, curve),
            12
        );
        assert_eq!(
            ShowDmxFrameEngine::interpolate_fade(30, 200, -1.5, curve),
            30
        );
        assert_eq!(
            ShowDmxFrameEngine::interpolate_fade(30, 200, 2.5, curve),
            200
        );
        assert_eq!(
            ShowDmxFrameEngine::interpolate_fade(30, 200, f32::NAN, curve),
            30
        );
    }

    let exp_mid = ShowDmxFrameEngine::interpolate_fade(0, 255, 0.5, DspFadeCurve::Exponential);
    let lin_mid = ShowDmxFrameEngine::interpolate_fade(0, 255, 0.5, DspFadeCurve::Linear);
    let log_mid = ShowDmxFrameEngine::interpolate_fade(0, 255, 0.5, DspFadeCurve::Logarithmic);
    let s_mid = ShowDmxFrameEngine::interpolate_fade(0, 255, 0.5, DspFadeCurve::SCurve);
    assert!(exp_mid < lin_mid);
    assert!(lin_mid < log_mid);
    assert_eq!(s_mid, lin_mid);
    assert_eq!(
        ShowDmxFrameEngine::interpolate_fade(0, 255, 0.49, DspFadeCurve::Snap),
        0
    );
    assert_eq!(
        ShowDmxFrameEngine::interpolate_fade(0, 255, 0.5, DspFadeCurve::Snap),
        255
    );
}

#[test]
fn gamma_lut_is_monotonically_non_decreasing() {
    let gammas = [0.4, 1.0, 2.2, 3.5, f32::NAN, -2.0, 20.0];
    for gamma in gammas {
        let mut config = default_config();
        config.release_ms = 0.0;
        let mut engine = ShowDmxFrameEngine::new(config);
        engine.set_gamma(gamma);
        let mut prev_peak = 0_u8;
        for step in 0..=255_usize {
            let level = step as f32 / 255.0;
            let mut last_metrics = None;
            for _ in 0..1100 {
                if let Some(m) = engine.process_audio_block(&[level], config) {
                    last_metrics = Some(m);
                }
            }
            let metrics = match last_metrics {
                Some(m) => m,
                None => {
                    assert!(false);
                    return;
                }
            };
            assert!(metrics.peak_dimmer_u8 >= prev_peak);
            prev_peak = metrics.peak_dimmer_u8;
            if step == 0 {
                assert_eq!(metrics.peak_dimmer_u8, 0);
            }
            if step == 255 {
                assert_eq!(metrics.peak_dimmer_u8, 255);
            }
        }
    }
}

#[test]
fn transient_trigger_hysteresis_prevents_chatter() {
    let config = DimmerReactiveConfig {
        sample_rate_hz: 48_000.0,
        attack_ms: 0.0,
        release_ms: 0.0,
        transient_threshold: 0.5,
        gamma: 1.0,
        floor_u8: 0,
        ceiling_u8: 255,
    };
    let mut engine = ShowDmxFrameEngine::new(config);
    let mut triggers = 0_usize;

    let chatter = [0.6_f32, 0.4, 0.55, 0.36, 0.52, 0.45, 0.6];
    for _ in 0..10 {
        for &s in &chatter {
            if let Some(m) = engine.process_audio_block(&[s], config)
                && m.transient_triggered
            {
                triggers += 1;
            }
        }
    }
    for _ in 0..1100 {
        if let Some(m) = engine.process_audio_block(&[0.4], config)
            && m.transient_triggered
        {
            triggers += 1;
        }
    }
    assert_eq!(triggers, 1);

    for _ in 0..1100 {
        if let Some(m) = engine.process_audio_block(&[0.1], config)
            && m.transient_triggered
        {
            triggers += 1;
        }
    }
    assert_eq!(triggers, 1);

    for _ in 0..1100 {
        if let Some(m) = engine.process_audio_block(&[0.7], config)
            && m.transient_triggered
        {
            triggers += 1;
        }
    }
    assert_eq!(triggers, 2);
}

#[test]
fn channel_target_bounds_and_reset_behavior() {
    let config = default_config();
    let mut engine = ShowDmxFrameEngine::new(config);
    engine.apply_channel_target(0, 128);
    engine.apply_channel_target(DMX_FRAME_SIZE - 1, 255);
    engine.apply_channel_target(DMX_FRAME_SIZE, 99);
    engine.apply_channel_target(usize::MAX, 42);

    assert_eq!(engine.current_frame()[0], 128);
    assert_eq!(engine.current_frame()[DMX_FRAME_SIZE - 1], 255);

    let mut first_metrics = None;
    for _ in 0..1100 {
        if let Some(m) = engine.process_audio_block(&[0.0], config) {
            first_metrics = Some(m);
            break;
        }
    }
    let m = match first_metrics {
        Some(v) => v,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(m.frame_seq, 1);
    assert_eq!(m.active_channels, 2);
    assert_eq!(m.changed_slots, 2);
    assert_eq!(m.peak_dimmer_u8, 255);

    engine.reset();
    assert_eq!(engine.current_frame()[0], 0);
    assert_eq!(engine.current_frame()[DMX_FRAME_SIZE - 1], 0);
}
