use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::{
    BLOCK_FRAMES, CrossfadeConfig, DEFAULT_LOG_STEEPNESS, ElasticStretchConfig,
    ElasticStretchEngine, FadeCurveKind, FadeShapeConfig, StretchError, TransientDetectorConfig,
    WarpMap, WarpMarker, apply_fade_envelope_in_place, detect_transients, evaluate_clip_envelope,
    evaluate_crossfade_gains, evaluate_curve_gain, render_crossfade_block, render_elastic_offline,
    splice_clips_with_crossfade,
};

fn synth_percussive_and_harmonic(
    sr_hz: u32,
    len: usize,
    hits: &[usize],
    dc_bias: f64,
) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for i in 0..len {
        let t = (i as f64) / f64::from(sr_hz);
        let pad_l = 0.22 * (TAU * 220.0 * t).sin() + 0.12 * (TAU * 330.0 * t + 0.3).sin();
        let pad_r = 0.22 * (TAU * 220.0 * t + 0.15).sin() + 0.12 * (TAU * 440.0 * t + 0.6).sin();
        left.push((pad_l + dc_bias) as f32);
        right.push((pad_r + dc_bias) as f32);
    }
    for &hit in hits {
        for k in 0..1_200usize {
            if hit + k >= len {
                break;
            }
            let t = (k as f64) / f64::from(sr_hz);
            let click = (TAU * 2_400.0 * t).sin() * (-t * 480.0).exp();
            let body = (TAU * 115.0 * t).sin() * (-t * 110.0).exp();
            let sample = (0.45 * click + 0.35 * body) as f32;
            left[hit + k] += sample;
            right[hit + k] += sample * 0.94;
        }
    }
    (left, right)
}

fn synth_constant_tone(sr_hz: u32, len: usize, freq_hz: f64, phase: f64) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for i in 0..len {
        let t = (i as f64) / f64::from(sr_hz);
        let v = (0.6 * (TAU * freq_hz * t + phase).sin()) as f32;
        left.push(v);
        right.push(v);
    }
    (left, right)
}

fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn mean(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&s| f64::from(s)).sum();
    sum / (samples.len() as f64)
}

fn max_abs(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()))
}

fn max_adjacent_delta(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0_f32, |acc, w| acc.max((w[1] - w[0]).abs()))
}

#[test]
fn stretch_fade_curves_linear_log_equal_power_and_zero_pop_crossfade() {
    let curves = [
        FadeCurveKind::Linear,
        FadeCurveKind::Logarithmic,
        FadeCurveKind::EqualPower,
    ];

    for curve in curves {
        assert!((evaluate_curve_gain(0.0, curve, DEFAULT_LOG_STEEPNESS) - 0.0).abs() < 1e-12);
        assert!((evaluate_curve_gain(1.0, curve, DEFAULT_LOG_STEEPNESS) - 1.0).abs() < 1e-12);
        let mut prev = -1.0_f64;
        for step in 0..=100 {
            let t = (step as f64) / 100.0;
            let g = evaluate_curve_gain(t, curve, DEFAULT_LOG_STEEPNESS);
            assert!(g.is_finite() && g >= prev - 1e-12 && g <= 1.0 + 1e-12);
            prev = g;
        }

        let fade_cfg = FadeShapeConfig::symmetric(256, 256, curve);
        assert!(evaluate_clip_envelope(0, 2048, &fade_cfg).abs() < 1e-12);
        assert!(evaluate_clip_envelope(2047, 2048, &fade_cfg).abs() < 1e-12);
        assert!((evaluate_clip_envelope(1024, 2048, &fade_cfg) - 1.0).abs() < 1e-12);

        let xfade_cfg = CrossfadeConfig::with_default_steepness(512, curve);
        let (start_out, start_in) = evaluate_crossfade_gains(0, &xfade_cfg);
        let (end_out, end_in) = evaluate_crossfade_gains(511, &xfade_cfg);
        assert!((start_out - 1.0).abs() < 1e-12 && start_in.abs() < 1e-12);
        assert!(end_out.abs() < 1e-12 && (end_in - 1.0).abs() < 1e-12);

        for i in 0..512 {
            let (g_out, g_in) = evaluate_crossfade_gains(i, &xfade_cfg);
            match curve {
                FadeCurveKind::Linear => assert!((g_out + g_in - 1.0).abs() < 1e-12),
                FadeCurveKind::EqualPower => {
                    assert!((g_out * g_out + g_in * g_in - 1.0).abs() < 1e-12)
                }
                FadeCurveKind::Logarithmic => {
                    assert!(g_out >= 0.0 && g_in >= 0.0 && g_out <= 1.0 && g_in <= 1.0)
                }
            }
        }
    }

    let sr_hz = 48_000_u32;
    let (mut clip_a_l, mut clip_a_r) = synth_constant_tone(sr_hz, 2048, 220.0, 0.0);
    let (clip_b_l, clip_b_r) = synth_constant_tone(sr_hz, 2048, 220.0, std::f64::consts::PI);

    let hard_join_delta = (clip_b_l[0] - clip_a_l[clip_a_l.len() - 1]).abs();
    let xfade = CrossfadeConfig::with_default_steepness(512, FadeCurveKind::EqualPower);
    let (spliced_l, spliced_r) =
        splice_clips_with_crossfade(&clip_a_l, &clip_a_r, &clip_b_l, &clip_b_r, &xfade);
    assert_eq!(spliced_l.len(), 2048 + 2048 - 512);
    assert_eq!(spliced_r.len(), spliced_l.len());
    let splice_region_delta = max_adjacent_delta(&spliced_l[1500..2100]);
    assert!(
        splice_region_delta < 0.05,
        "expected pop-free crossfade, got delta {splice_region_delta} (hard join {hard_join_delta})"
    );

    let mut streamed_l = clip_a_l.clone();
    let mut streamed_r = clip_a_r.clone();
    let fade_cfg = FadeShapeConfig::symmetric(256, 256, FadeCurveKind::Logarithmic);
    apply_fade_envelope_in_place(&mut clip_a_l, &mut clip_a_r, 0, 2048, &fade_cfg);
    for block_start in (0..2048).step_by(BLOCK_FRAMES) {
        let block_end = (block_start + BLOCK_FRAMES).min(2048);
        apply_fade_envelope_in_place(
            &mut streamed_l[block_start..block_end],
            &mut streamed_r[block_start..block_end],
            block_start,
            2048,
            &fade_cfg,
        );
    }
    for i in 0..2048 {
        assert_eq!(clip_a_l[i].to_bits(), streamed_l[i].to_bits());
        assert_eq!(clip_a_r[i].to_bits(), streamed_r[i].to_bits());
    }
    assert_eq!(clip_a_l[0], 0.0);
    assert_eq!(clip_a_l[2047], 0.0);
}

#[test]
fn stretch_transient_detection_and_piecewise_warp_determinism() {
    let sr_hz = 48_000_u32;
    let src_len = 48_000usize;
    let hits = [4_800usize, 14_400, 24_000, 33_600];
    let (src_l, src_r) = synth_percussive_and_harmonic(sr_hz, src_len, &hits, 0.0);

    let det_cfg = TransientDetectorConfig::new(sr_hz).unwrap();
    let markers_a = detect_transients(&src_l, &src_r, &det_cfg).unwrap();
    let markers_b = detect_transients(&src_l, &src_r, &det_cfg).unwrap();
    assert_eq!(markers_a, markers_b);
    assert!(
        markers_a.len() >= hits.len(),
        "expected >= {} transients, found {}",
        hits.len(),
        markers_a.len()
    );

    for &expected_hit in &hits {
        let closest = markers_a
            .iter()
            .map(|m| m.sample_frame.abs_diff(expected_hit))
            .min()
            .unwrap_or(usize::MAX);
        assert!(
            closest <= 384,
            "transient near {expected_hit} missed; closest diff {closest}"
        );
    }

    let silence = vec![0.0_f32; 8_192];
    let silent_markers = detect_transients(&silence, &silence, &det_cfg).unwrap();
    assert!(silent_markers.is_empty());

    let warp_grid =
        WarpMap::from_transients_aligned_to_grid(src_len, &markers_a, 12_000.0, 1.25, 1_500.0)
            .unwrap();
    assert_eq!(warp_grid.source_len(), src_len);
    assert_eq!(warp_grid.target_len(), 60_000);
    assert!(warp_grid.markers().len() >= 3);

    for m in warp_grid.markers() {
        let mapped_t = warp_grid.map_source_to_target(m.source_frame);
        assert!((mapped_t - m.target_frame).abs() < 1e-6);
        let (mapped_s, ratio) = warp_grid.map_target_to_source(m.target_frame);
        assert!((mapped_s - m.source_frame).abs() < 1e-6);
        assert!((0.25..=4.0).contains(&ratio));
    }

    assert!(matches!(
        WarpMap::from_uniform_ratio(0, 1.0),
        Err(StretchError::EmptySource)
    ));
    assert!(matches!(
        WarpMap::from_uniform_ratio(1024, 9.0),
        Err(StretchError::InvalidRatio { .. })
    ));
    assert!(matches!(
        WarpMap::from_markers(
            1024,
            vec![
                WarpMarker {
                    source_frame: 0.0,
                    target_frame: 0.0,
                },
                WarpMarker {
                    source_frame: 500.0,
                    target_frame: 600.0,
                },
                WarpMarker {
                    source_frame: 400.0,
                    target_frame: 700.0,
                },
            ],
        ),
        Err(StretchError::InvalidWarpMarkers { .. })
    ));
}

#[test]
fn stretch_realtime_offline_parity_and_assert_no_alloc_gate() {
    let sr_hz = 48_000_u32;
    let src_len = 24_000usize;
    let hits = [3_600usize, 10_800, 18_000];
    let (src_l, src_r) = synth_percussive_and_harmonic(sr_hz, src_len, &hits, 0.0);

    let det_cfg = TransientDetectorConfig::new(sr_hz).unwrap();
    let transients = detect_transients(&src_l, &src_r, &det_cfg).unwrap();
    let warp_map =
        WarpMap::from_transients_aligned_to_grid(src_len, &transients, 6_000.0, 1.25, 800.0)
            .unwrap();

    let mut cfg = ElasticStretchConfig::new(sr_hz).unwrap();
    cfg.fade_config = Some(FadeShapeConfig::symmetric(
        256,
        256,
        FadeCurveKind::EqualPower,
    ));

    let (off_l, off_r) =
        render_elastic_offline(&src_l, &src_r, cfg, warp_map.clone(), &transients).unwrap();
    let out_len = off_l.len();
    assert_eq!(out_len, warp_map.target_len());

    let mut engine = ElasticStretchEngine::new(cfg, warp_map.clone(), &transients).unwrap();
    let mut rt_l = vec![0.0_f32; out_len];
    let mut rt_r = vec![0.0_f32; out_len];
    let mut offset = 0usize;
    while offset < out_len {
        let end = (offset + BLOCK_FRAMES).min(out_len);
        let written = engine.render_block(
            &src_l,
            &src_r,
            &mut rt_l[offset..end],
            &mut rt_r[offset..end],
        );
        assert_eq!(written, end - offset);
        offset = end;
    }

    let mut max_diff = 0.0_f32;
    for i in 0..out_len {
        max_diff = max_diff
            .max((off_l[i] - rt_l[i]).abs())
            .max((off_r[i] - rt_r[i]).abs());
        assert_eq!(off_l[i].to_bits(), rt_l[i].to_bits());
        assert_eq!(off_r[i].to_bits(), rt_r[i].to_bits());
    }
    assert!(max_diff <= 1e-6);

    let mut blk_l = [0.0_f32; BLOCK_FRAMES];
    let mut blk_r = [0.0_f32; BLOCK_FRAMES];
    let mut xfade_dst_l = [0.0_f32; BLOCK_FRAMES];
    let mut xfade_dst_r = [0.0_f32; BLOCK_FRAMES];
    let fade_cfgs = [
        FadeShapeConfig::symmetric(256, 256, FadeCurveKind::Linear),
        FadeShapeConfig::symmetric(256, 256, FadeCurveKind::Logarithmic),
        FadeShapeConfig::symmetric(256, 256, FadeCurveKind::EqualPower),
    ];
    let xfade_cfgs = [
        CrossfadeConfig::with_default_steepness(512, FadeCurveKind::Linear),
        CrossfadeConfig::with_default_steepness(512, FadeCurveKind::Logarithmic),
        CrossfadeConfig::with_default_steepness(512, FadeCurveKind::EqualPower),
    ];

    assert_no_alloc(|| {
        engine.reset();
        for block_idx in 0..1_024usize {
            let written = engine.render_block(&src_l, &src_r, &mut blk_l, &mut blk_r);
            debug_assert_eq!(written, BLOCK_FRAMES);
            let curve_idx = block_idx % 3;
            apply_fade_envelope_in_place(
                &mut blk_l,
                &mut blk_r,
                (block_idx * BLOCK_FRAMES) % out_len,
                out_len,
                &fade_cfgs[curve_idx],
            );
            render_crossfade_block(
                &src_l[..BLOCK_FRAMES],
                &src_r[..BLOCK_FRAMES],
                &src_l[BLOCK_FRAMES..(BLOCK_FRAMES * 2)],
                &src_r[BLOCK_FRAMES..(BLOCK_FRAMES * 2)],
                (block_idx * BLOCK_FRAMES) % 512,
                &xfade_cfgs[curve_idx],
                &mut xfade_dst_l,
                &mut xfade_dst_r,
            );
            let _ = warp_map.map_target_to_source((block_idx * BLOCK_FRAMES) as f64);
            let _ = warp_map.map_source_to_target(((block_idx * BLOCK_FRAMES) % src_len) as f64);
            if engine.output_cursor() >= out_len {
                engine.reset();
            }
        }
    });
}

#[test]
fn stretch_headless_acoustic_gate_075x_to_150x_and_transient_alignment() {
    let sr_hz = 48_000_u32;
    let src_len = 36_000usize;
    let hits = [6_000usize, 15_000, 24_000];
    let (src_l, src_r) = synth_percussive_and_harmonic(sr_hz, src_len, &hits, 0.04);

    let det_cfg = TransientDetectorConfig::new(sr_hz).unwrap();
    let transients = detect_transients(&src_l, &src_r, &det_cfg).unwrap();
    assert!(transients.len() >= hits.len());

    let ratios = [0.75_f64, 0.90, 1.00, 1.25, 1.50];
    for &ratio in &ratios {
        let warp_map =
            WarpMap::from_transients_aligned_to_grid(src_len, &transients, 6_000.0, ratio, 600.0)
                .unwrap();
        let mut cfg = ElasticStretchConfig::new(sr_hz).unwrap();
        cfg.fade_config = Some(FadeShapeConfig::symmetric(
            256,
            256,
            FadeCurveKind::EqualPower,
        ));
        cfg.dc_block_enabled = true;

        let (out_l, out_r) =
            render_elastic_offline(&src_l, &src_r, cfg, warp_map.clone(), &transients).unwrap();
        assert_eq!(out_l.len(), warp_map.target_len());
        assert_eq!(out_r.len(), warp_map.target_len());

        for i in 0..out_l.len() {
            assert!(
                out_l[i].is_finite() && out_r[i].is_finite(),
                "non-finite sample at ratio {ratio}, frame {i}"
            );
        }

        let peak_l = max_abs(&out_l);
        let peak_r = max_abs(&out_r);
        assert!(
            peak_l > 0.1 && peak_l < 1.0,
            "unexpected peak_l {peak_l} at ratio {ratio}"
        );
        assert!(
            peak_r > 0.1 && peak_r < 1.0,
            "unexpected peak_r {peak_r} at ratio {ratio}"
        );

        let body_start = out_l.len() / 6;
        let body_end = out_l.len() - body_start;
        let rms_l = rms(&out_l[body_start..body_end]);
        let rms_r = rms(&out_r[body_start..body_end]);
        assert!(rms_l > 0.05, "too quiet rms_l {rms_l} at ratio {ratio}");
        assert!(rms_r > 0.05, "too quiet rms_r {rms_r} at ratio {ratio}");

        let dc_l = mean(&out_l[body_start..body_end]).abs();
        let dc_r = mean(&out_r[body_start..body_end]).abs();
        assert!(dc_l < 0.01, "dc offset {dc_l} too high at ratio {ratio}");
        assert!(dc_r < 0.01, "dc offset {dc_r} too high at ratio {ratio}");

        for &hit in &hits {
            let expected_target = warp_map.map_source_to_target(hit as f64).round() as usize;
            let win_start = expected_target.saturating_sub(1_200);
            let win_end = (expected_target + 1_600).min(out_l.len());
            let transient_peak = max_abs(&out_l[win_start..win_end]);
            assert!(
                transient_peak > 0.35,
                "transient attack smeared at ratio {ratio}, target {expected_target}, peak {transient_peak}"
            );
        }
    }
}
