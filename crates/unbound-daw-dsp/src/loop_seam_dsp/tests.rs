use std::f64::consts::PI;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::{DeterministicRng, RenderSeed};

use super::{
    CrossfadeCurve, DENORMAL_FLOOR_F32, EqualPowerLoopReader, LoopSeamDspError, LoopSeamWorkspace,
    LoopSearchConfig, MAX_XCORR_WINDOW_FRAMES, MIN_LOOP_LENGTH_FRAMES, SEAM_OVERLAY_PREVIEW_POINTS,
    ZeroCrossSlope, bake_loop_region, build_seam_overlay_snapshot,
    build_seam_overlay_snapshot_with_curve, evaluate_loop_crossfade_gains,
    find_nearest_zero_crossing, find_nearest_zero_crossing_detail,
    find_nearest_zero_crossing_stereo, measure_seam_discontinuity, sanitize_f32, sanitize_f64,
    trim_silence_bounds,
};

fn synth_harmonic_wave(freq_hz: f64, sample_rate_hz: f64, len: usize, phase: f64) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    for n in 0..len {
        let t = (n as f64) / sample_rate_hz;
        let w = 2.0 * PI * freq_hz * t + phase;
        let v = 0.55 * w.sin()
            + 0.25 * (2.0 * w).sin()
            + 0.12 * (3.0 * w).sin()
            + 0.05 * (4.0 * w).sin();
        out.push(v as f32);
    }
    out
}

fn synth_sawtooth(freq_hz: f64, sample_rate_hz: f64, len: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    let nyquist = sample_rate_hz * 0.45;
    let max_harmonic = ((nyquist / freq_hz).floor() as usize).clamp(1, 16);
    for n in 0..len {
        let t = (n as f64) / sample_rate_hz;
        let mut sum = 0.0_f64;
        for h in 1..=max_harmonic {
            let k = h as f64;
            let sign = if h % 2 == 0 { -1.0 } else { 1.0 };
            sum += sign * (2.0 * PI * freq_hz * k * t).sin() / k;
        }
        out.push((sum * 0.5) as f32);
    }
    out
}

fn synth_pink_noise(seed: u64, len: usize) -> Vec<f32> {
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed));
    let mut out = Vec::with_capacity(len);
    let mut b0 = 0.0_f64;
    let mut b1 = 0.0_f64;
    let mut b2 = 0.0_f64;
    let mut b3 = 0.0_f64;
    let mut b4 = 0.0_f64;
    let mut b5 = 0.0_f64;
    let mut b6 = 0.0_f64;
    for _ in 0..len {
        let white = rng.next_f64_bipolar();
        b0 = 0.99886 * b0 + white * 0.0555179;
        b1 = 0.99332 * b1 + white * 0.0750759;
        b2 = 0.96900 * b2 + white * 0.1538520;
        b3 = 0.86650 * b3 + white * 0.3104856;
        b4 = 0.55000 * b4 + white * 0.5329522;
        b5 = -0.7616 * b5 - white * 0.0168980;
        let pink = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362) * 0.08;
        b6 = white * 0.115926;
        out.push(pink as f32);
    }
    out
}

fn rms_db(samples: &[f32]) -> f64 {
    let mut sum = 0.0_f64;
    for &s in samples {
        let v = s as f64;
        sum += v * v;
    }
    let rms = (sum / (samples.len().max(1) as f64)).sqrt();
    20.0 * rms.max(1.0e-12).log10()
}

#[test]
fn zero_crossing_mono_rising_falling_and_fractional() {
    let sr = 48_000.0;
    let wave = synth_harmonic_wave(240.0, sr, 2000, 0.0);
    let rising = find_nearest_zero_crossing_detail(&wave, 405, 80, ZeroCrossSlope::Rising)
        .expect("rising zero crossing");
    assert_eq!(rising.slope_sign, 1);
    assert!(wave[rising.frame - 1] <= 0.0 && wave[rising.frame] >= 0.0);
    assert!((0.0..=1.0).contains(&rising.fractional_offset));

    let falling = find_nearest_zero_crossing_detail(&wave, 505, 80, ZeroCrossSlope::Falling)
        .expect("falling zero crossing");
    assert_eq!(falling.slope_sign, -1);
    assert!(wave[falling.frame - 1] >= 0.0 && wave[falling.frame] <= 0.0);

    let either = find_nearest_zero_crossing(&wave, 505, 80, ZeroCrossSlope::Either)
        .expect("either zero crossing");
    assert!(either.abs_diff(505) <= falling.frame.abs_diff(505));
}

#[test]
fn zero_crossing_stereo_and_fallbacks() {
    let sr = 48_000.0;
    let left = synth_harmonic_wave(200.0, sr, 2000, 0.0);
    let right = synth_harmonic_wave(200.0, sr, 2000, 0.05);
    let cand = find_nearest_zero_crossing_stereo(&left, &right, 480, 120, ZeroCrossSlope::Rising)
        .expect("stereo zero crossing");
    assert_eq!(cand.slope_sign, 1);
    assert!(cand.frame.abs_diff(480) <= 120);

    let dc = vec![0.42_f32; 128];
    let fb = find_nearest_zero_crossing(&dc, 64, 16, ZeroCrossSlope::Rising).expect("dc fallback");
    assert!((48..=80).contains(&fb));

    assert!(matches!(
        find_nearest_zero_crossing(&[], 0, 8, ZeroCrossSlope::Either),
        Err(LoopSeamDspError::EmptyBuffer)
    ));
    assert!(matches!(
        find_nearest_zero_crossing(&[0.1], 0, 8, ZeroCrossSlope::Either),
        Err(LoopSeamDspError::BufferTooShort { .. })
    ));
    assert!(matches!(
        find_nearest_zero_crossing(&dc, 128, 8, ZeroCrossSlope::Either),
        Err(LoopSeamDspError::InvalidSearchTarget { .. })
    ));
    assert!(matches!(
        find_nearest_zero_crossing_stereo(
            &left[..100],
            &right[..99],
            50,
            10,
            ZeroCrossSlope::Rising
        ),
        Err(LoopSeamDspError::StereoLengthMismatch { .. })
    ));
}

#[test]
fn best_loop_harmonic_220hz_locks_phase_and_low_step_delta() {
    let sr = 48_000.0;
    let wave = synth_harmonic_wave(220.0, sr, 16_384, 0.0);
    let mut ws = LoopSeamWorkspace::new();
    let cfg = LoopSearchConfig {
        desired_start_frame: 2_000,
        desired_end_frame: 8_537,
        search_radius_frames: 400,
        xcorr_half_window: 256,
        crossfade_frames: 128,
        slope: ZeroCrossSlope::Rising,
    };

    let res = ws.find_best_loop(&wave, &cfg).expect("find_best_loop");
    assert!(res.loop_end_frame > res.loop_start_frame + MIN_LOOP_LENGTH_FRAMES);
    assert!(
        res.seam_correlation >= 0.99,
        "expected seam_correlation >= 0.99, got {}",
        res.seam_correlation
    );
    assert!(
        res.slope_match >= 0.99,
        "expected slope_match >= 0.99, got {}",
        res.slope_match
    );
    assert!(
        res.seam_step_delta < 0.015,
        "expected seam_step_delta < 0.015, got {}",
        res.seam_step_delta
    );

    let metrics = measure_seam_discontinuity(&wave, res.loop_start_frame, res.loop_end_frame)
        .expect("discontinuity metrics");
    assert!(metrics.step_amplitude < 0.015);
    assert!(metrics.slope_jump < 0.015);
    assert!(metrics.rms_ratio_db.abs() < 0.5);
}

#[test]
fn best_loop_stereo_joint_scoring() {
    let sr = 48_000.0;
    let left = synth_harmonic_wave(220.0, sr, 16_384, 0.0);
    let right = synth_harmonic_wave(220.0, sr, 16_384, 0.35);
    let mut ws = LoopSeamWorkspace::new();
    let cfg = LoopSearchConfig {
        desired_start_frame: 2_200,
        desired_end_frame: 8_911,
        search_radius_frames: 400,
        xcorr_half_window: 256,
        crossfade_frames: 128,
        slope: ZeroCrossSlope::Rising,
    };

    let res = ws
        .find_best_loop_stereo(&left, &right, &cfg)
        .expect("find_best_loop_stereo");
    assert!(res.seam_correlation >= 0.99);
    assert!(res.seam_step_delta < 0.02);

    let silent_r = vec![0.0_f32; left.len()];
    let res_mono_in_stereo = ws
        .find_best_loop_stereo(&left, &silent_r, &cfg)
        .expect("stereo with silent right");
    assert!(res_mono_in_stereo.seam_correlation >= 0.99);
}

#[test]
fn equal_power_crossfade_constant_loudness_over_16_wraps() {
    let len = 48_000;
    let mut rng = DeterministicRng::from_seed(RenderSeed::new(0xA070_5A49_u64));
    let mut pad = Vec::with_capacity(len);
    for _ in 0..len {
        pad.push((rng.next_f64_bipolar() * 0.35) as f32);
    }

    let loop_start = 4_096;
    let loop_end = 16_384;
    let crossfade = 2_048;
    let loop_len = loop_end - loop_start;

    let mut reader =
        EqualPowerLoopReader::new(loop_start, loop_end, crossfade).expect("reader init");
    reader.reset(loop_start);

    let total_frames = loop_len * 16;
    let mut rendered = vec![0.0_f32; total_frames];
    reader
        .render_offline(&pad, total_frames, &mut rendered)
        .expect("render 16 wraps");

    let body_rms = rms_db(&rendered[loop_len / 4..loop_len / 2]);
    let mut seam_sq_sum = 0.0_f64;
    let mut seam_count = 0usize;
    let mut max_abs_out = 0.0_f32;
    for &s in &rendered {
        assert!(s.is_finite());
        max_abs_out = max_abs_out.max(s.abs());
    }
    for wrap in 0..16 {
        let seam_start = wrap * loop_len + (loop_len - crossfade);
        let seam_end = seam_start + crossfade;
        for &s in &rendered[seam_start..seam_end] {
            seam_sq_sum += (s as f64) * (s as f64);
            seam_count += 1;
        }
    }
    let seam_rms = 20.0 * (seam_sq_sum / (seam_count as f64)).sqrt().log10();
    let delta_db = (seam_rms - body_rms).abs();
    assert!(
        delta_db <= 0.15,
        "expected equal-power seam RMS fluctuation <= 0.15 dB, got {delta_db:.4} dB (seam={seam_rms:.3}, body={body_rms:.3})"
    );
    assert!(max_abs_out < 1.0);

    let pink = synth_pink_noise(0x5EED_1234_u64, len);
    reader.reset(loop_start);
    reader
        .render_offline(&pink, total_frames, &mut rendered)
        .expect("render pink 16 wraps");
    assert!(rendered.iter().all(|s| s.is_finite()));
}

#[test]
fn crossfade_curves_identities_and_bake() {
    for step in 0..=100 {
        let u = (step as f64) / 100.0;
        let (ep_out, ep_in) = evaluate_loop_crossfade_gains(CrossfadeCurve::EqualPower, u);
        assert!((ep_out * ep_out + ep_in * ep_in - 1.0).abs() <= 1.0e-12);

        let (lin_out, lin_in) = evaluate_loop_crossfade_gains(CrossfadeCurve::Linear, u);
        assert!((lin_out + lin_in - 1.0).abs() <= 1.0e-12);

        let (cos_out, cos_in) = evaluate_loop_crossfade_gains(CrossfadeCurve::Cosine, u);
        assert!((cos_out + cos_in - 1.0).abs() <= 1.0e-12);
    }

    let wave = synth_harmonic_wave(240.0, 48_000.0, 8_192, 0.0);
    let loop_start = 1_000;
    let loop_end = 3_000;
    let mut baked = vec![0.0_f32; loop_end - loop_start];
    bake_loop_region(
        &wave,
        loop_start,
        loop_end,
        128,
        CrossfadeCurve::Cosine,
        &mut baked,
    )
    .expect("bake_loop_region");
    assert!(baked.iter().all(|s| s.is_finite()));
}

#[test]
fn rt_vs_offline_exact_parity_across_block_sizes_and_curves() {
    let sr = 48_000.0;
    let left = synth_harmonic_wave(220.0, sr, 8_192, 0.0);
    let right = synth_harmonic_wave(330.0, sr, 8_192, 0.7);
    let loop_start = 1_024;
    let loop_end = 4_096;
    let crossfade = 256;
    let total_frames = 9_600;

    for curve in [
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::Linear,
        CrossfadeCurve::Cosine,
    ] {
        let mut offline_reader =
            EqualPowerLoopReader::with_curve(loop_start, loop_end, crossfade, curve)
                .expect("offline reader");
        let mut offline_l = vec![0.0_f32; total_frames];
        let mut offline_r = vec![0.0_f32; total_frames];
        offline_reader
            .render_offline_stereo(&left, &right, total_frames, &mut offline_l, &mut offline_r)
            .expect("offline stereo");

        let mut offline_mono = vec![0.0_f32; total_frames];
        offline_reader.reset(0);
        offline_reader
            .render_offline(&left, total_frames, &mut offline_mono)
            .expect("offline mono");

        for block_size in [32usize, 64, 128, 256, 512] {
            let mut rt_reader =
                EqualPowerLoopReader::with_curve(loop_start, loop_end, crossfade, curve)
                    .expect("rt reader");
            let mut rt_mono = vec![0.0_f32; total_frames];
            let mut pos = 0;
            while pos < total_frames {
                let end = (pos + block_size).min(total_frames);
                rt_reader
                    .process_block(&left, &mut rt_mono[pos..end])
                    .expect("rt mono block");
                pos = end;
            }
            let max_diff_mono = rt_mono
                .iter()
                .zip(offline_mono.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(
                max_diff_mono <= 1.0e-6,
                "mono parity failed for block_size={block_size}, curve={curve:?}: {max_diff_mono}"
            );

            rt_reader.reset(0);
            let mut rt_l = vec![0.0_f32; total_frames];
            let mut rt_r = vec![0.0_f32; total_frames];
            let mut s_pos = 0;
            while s_pos < total_frames {
                let end = (s_pos + block_size).min(total_frames);
                rt_reader
                    .process_block_stereo(
                        &left,
                        &right,
                        &mut rt_l[s_pos..end],
                        &mut rt_r[s_pos..end],
                    )
                    .expect("rt stereo block");
                s_pos = end;
            }
            let max_diff_l = rt_l
                .iter()
                .zip(offline_l.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            let max_diff_r = rt_r
                .iter()
                .zip(offline_r.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(max_diff_l <= 1.0e-6);
            assert!(max_diff_r <= 1.0e-6);
        }
    }
}

#[test]
fn yin_pitch_accuracy_a1_to_c6_with_detune_and_silence() {
    let sr = 48_000.0;
    let mut ws = LoopSeamWorkspace::new();

    let cases: [(u8, i16, bool); 8] = [
        (33, 0, false),
        (33, 17, false),
        (45, -23, true),
        (57, 17, false),
        (60, -23, true),
        (69, 0, false),
        (76, 17, true),
        (84, -23, false),
    ];

    for (midi, detune_cents, use_saw) in cases {
        let target_hz =
            440.0 * 2.0_f64.powf(((midi as f64) - 69.0 + (detune_cents as f64) / 100.0) / 12.0);
        let buf = if use_saw {
            synth_sawtooth(target_hz, sr, 4_096)
        } else {
            synth_harmonic_wave(target_hz, sr, 4_096, 0.2)
        };
        let res = ws
            .detect_pitch_yin(&buf, sr, 40.0, 1_500.0)
            .expect("yin detect");
        assert!(res.voiced, "expected voiced for midi={midi}");
        assert_eq!(
            res.nearest_midi_key, midi,
            "midi mismatch for target {target_hz:.2} Hz, got {:.2} Hz",
            res.detected_hz
        );
        let cents_err = (1200.0 * (res.detected_hz / target_hz).log2()).abs();
        assert!(
            cents_err <= 1.5,
            "YIN error {cents_err:.3} cents > 1.5 cents for midi={midi} detune={detune_cents}"
        );
        assert!((res.fine_tune_cents - (-detune_cents)).abs() <= 2);
        assert!(res.confidence >= 0.85);
    }

    let silence = vec![0.0_f32; 4_096];
    let silent_res = ws
        .detect_pitch_yin(&silence, sr, 40.0, 1_500.0)
        .expect("yin silence");
    assert!(!silent_res.voiced);
    assert_eq!(silent_res.detected_hz, 0.0);
}

#[test]
fn silence_trim_bounds_and_zero_cross_snap() {
    let sr = 48_000.0;
    let head_sil = 1_500usize;
    let body_len = 4_800usize;
    let tail_sil = 2_000usize;
    let mut buf = vec![0.0_f32; head_sil + body_len + tail_sil];
    let body = synth_harmonic_wave(440.0, sr, body_len, 0.0);
    buf[head_sil..head_sil + body_len].copy_from_slice(&body);

    let bounds = trim_silence_bounds(&buf, sr, -60.0, -72.0, 48).expect("trim silence");
    assert!(bounds.start_frame <= head_sil);
    assert!(bounds.start_frame >= head_sil.saturating_sub(200));
    assert!(bounds.end_frame >= head_sil + body_len);
    assert!(bounds.end_frame <= head_sil + body_len + 200);
    assert!(bounds.peak_dbfs > -6.0 && bounds.peak_dbfs <= 0.5);
    assert_eq!(bounds.trimmed_head_frames, bounds.start_frame);
    assert_eq!(bounds.trimmed_tail_frames, buf.len() - bounds.end_frame);

    let all_silence = vec![0.0_f32; 1_024];
    let empty_bounds =
        trim_silence_bounds(&all_silence, sr, -60.0, -72.0, 16).expect("all silence");
    assert_eq!(empty_bounds.start_frame, 0);
    assert_eq!(empty_bounds.end_frame, 0);
    assert_eq!(empty_bounds.trimmed_head_frames, 1_024);
}

#[test]
fn seam_overlay_snapshot_preview_data() {
    let sr = 48_000.0;
    let wave = synth_harmonic_wave(220.0, sr, 12_000, 0.0);
    let mut ws = LoopSeamWorkspace::new();
    let best = ws
        .find_best_loop(
            &wave,
            &LoopSearchConfig {
                desired_start_frame: 2_000,
                desired_end_frame: 6_500,
                search_radius_frames: 350,
                xcorr_half_window: 256,
                crossfade_frames: 128,
                slope: ZeroCrossSlope::Rising,
            },
        )
        .expect("best loop");

    let snap = build_seam_overlay_snapshot(
        &wave,
        best.loop_start_frame,
        best.loop_end_frame,
        best.crossfade_frames,
    )
    .expect("seam overlay");
    assert_eq!(snap.pre_seam_tail.len(), SEAM_OVERLAY_PREVIEW_POINTS);
    assert_eq!(snap.post_seam_head.len(), SEAM_OVERLAY_PREVIEW_POINTS);
    assert_eq!(snap.blended_seam.len(), SEAM_OVERLAY_PREVIEW_POINTS);
    assert!(snap.seam_correlation >= 0.98);
    assert!(snap.blended_seam.iter().all(|v| v.is_finite()));

    let snap_lin = build_seam_overlay_snapshot_with_curve(
        &wave,
        best.loop_start_frame,
        best.loop_end_frame,
        best.crossfade_frames,
        CrossfadeCurve::Linear,
    )
    .expect("linear seam overlay");
    assert!(snap_lin.blended_seam.iter().all(|v| v.is_finite()));
}

#[test]
fn extreme_inputs_nan_inf_denormal_and_short_buffers() {
    assert_eq!(sanitize_f32(f32::NAN), 0.0);
    assert_eq!(sanitize_f32(f32::INFINITY), 0.0);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_f32(1.0e-30_f32), 0.0);
    assert_eq!(sanitize_f32(-1.0e-30_f32), 0.0);
    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(1.0e-30_f64), 0.0);

    let mut dirty = synth_harmonic_wave(220.0, 48_000.0, 4_096, 0.0);
    dirty[500] = f32::NAN;
    dirty[1_000] = f32::INFINITY;
    dirty[1_500] = f32::NEG_INFINITY;
    dirty[2_000] = 1.0e-32_f32;
    dirty[2_500] = -1.0e-32_f32;

    let mut ws = LoopSeamWorkspace::new();
    let best = ws
        .find_best_loop(
            &dirty,
            &LoopSearchConfig {
                desired_start_frame: 600,
                desired_end_frame: 2_600,
                search_radius_frames: 250,
                xcorr_half_window: 128,
                crossfade_frames: 64,
                slope: ZeroCrossSlope::Either,
            },
        )
        .expect("dirty loop search");
    assert!(best.seam_correlation.is_finite());
    assert!(best.slope_match.is_finite());
    assert!(best.seam_step_delta.is_finite());

    let mut reader = EqualPowerLoopReader::new(
        best.loop_start_frame,
        best.loop_end_frame,
        best.crossfade_frames,
    )
    .expect("dirty reader");
    let mut out = vec![0.0_f32; 2_048];
    reader.process_block(&dirty, &mut out).expect("dirty block");
    for &s in &out {
        assert!(s.is_finite());
        assert!(s == 0.0 || s.abs() >= DENORMAL_FLOOR_F32);
    }

    let yin = ws
        .detect_pitch_yin(&dirty, 48_000.0, 50.0, 1_000.0)
        .expect("dirty yin");
    assert!(yin.detected_hz.is_finite());
    assert!(yin.confidence.is_finite());

    let trim = trim_silence_bounds(&dirty, 48_000.0, -60.0, -72.0, 16).expect("dirty trim");
    assert!(trim.peak_dbfs.is_finite());

    let short = vec![0.1_f32; MIN_LOOP_LENGTH_FRAMES - 1];
    assert!(matches!(
        ws.find_best_loop(
            &short,
            &LoopSearchConfig {
                desired_start_frame: 0,
                desired_end_frame: short.len(),
                search_radius_frames: 4,
                xcorr_half_window: 4,
                crossfade_frames: 0,
                slope: ZeroCrossSlope::Rising,
            }
        ),
        Err(LoopSeamDspError::BufferTooShort { .. })
    ));
    assert!(matches!(
        ws.find_best_loop(
            &dirty,
            &LoopSearchConfig {
                desired_start_frame: 600,
                desired_end_frame: 2_600,
                search_radius_frames: 100,
                xcorr_half_window: MAX_XCORR_WINDOW_FRAMES + 1,
                crossfade_frames: 64,
                slope: ZeroCrossSlope::Rising,
            }
        ),
        Err(LoopSeamDspError::InvalidWindowSize { .. })
    ));
    assert!(matches!(
        EqualPowerLoopReader::new(100, 120, 4),
        Err(LoopSeamDspError::InvalidLoopBounds { .. })
    ));
    assert!(matches!(
        EqualPowerLoopReader::new(100, 200, 60),
        Err(LoopSeamDspError::InvalidCrossfadeLength { .. })
    ));
    assert!(matches!(
        ws.detect_pitch_yin(&dirty, 0.0, 50.0, 1_000.0),
        Err(LoopSeamDspError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        ws.detect_pitch_yin(&dirty, 48_000.0, 500.0, 100.0),
        Err(LoopSeamDspError::InvalidFrequencyRange { .. })
    ));
}

#[test]
fn rt_hot_paths_strictly_zero_heap_alloc() {
    let sr = 48_000.0;
    let left = synth_harmonic_wave(220.0, sr, 8_192, 0.0);
    let right = synth_harmonic_wave(220.0, sr, 8_192, 0.25);
    let mut ws = LoopSeamWorkspace::new();
    let cfg = LoopSearchConfig {
        desired_start_frame: 1_500,
        desired_end_frame: 5_500,
        search_radius_frames: 256,
        xcorr_half_window: 128,
        crossfade_frames: 128,
        slope: ZeroCrossSlope::Rising,
    };

    let mut reader = EqualPowerLoopReader::new(1_500, 5_500, 128).expect("reader");
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];

    let (best_mono, best_stereo, yin_res, trim_res, snap_res, disc_res) = assert_no_alloc(|| {
        let zc =
            LoopSeamWorkspace::find_nearest_zero_crossing(&left, 1_500, 64, ZeroCrossSlope::Rising);
        let zc_s = LoopSeamWorkspace::find_nearest_zero_crossing_stereo(
            &left,
            &right,
            1_500,
            64,
            ZeroCrossSlope::Rising,
        );
        let bm = ws.find_best_loop(&left, &cfg);
        let bs = ws.find_best_loop_stereo(&left, &right, &cfg);
        let yr = ws.detect_pitch_yin(&left, sr, 50.0, 1_200.0);
        let tr = LoopSeamWorkspace::trim_silence_bounds(&left, sr, -60.0, -72.0, 32);
        let sn = LoopSeamWorkspace::build_seam_overlay_snapshot(&left, 1_500, 5_500, 128);
        let dc = LoopSeamWorkspace::measure_seam_discontinuity(&left, 1_500, 5_500);
        let _ = reader.process_block(&left, &mut out_l);
        let _ = reader.process_block_stereo(&left, &right, &mut out_l, &mut out_r);
        let _ = (zc, zc_s);
        (bm, bs, yr, tr, sn, dc)
    });

    assert!(best_mono.is_ok());
    assert!(best_stereo.is_ok());
    assert!(yin_res.is_ok());
    assert!(trim_res.is_ok());
    assert!(snap_res.is_ok());
    assert!(disc_res.is_ok());
}

#[test]
fn module_source_hygiene_and_safety_audit() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("loop_seam_dsp");

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    let entries = fs::read_dir(&dir).expect("read loop_seam_dsp dir");
    let mut file_count = 0usize;
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let content = fs::read_to_string(&path).expect("read rs file");

        assert!(
            !content.contains(line_comment),
            "line comment found in {name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment found in {name}"
        );
        assert!(!content.contains(kw_u), "forbidden token in {name}");
        assert!(!content.contains(kw_e), "forbidden token in {name}");
        assert!(!content.contains(kw_hm), "forbidden token in {name}");
        assert!(!content.contains(kw_hs), "forbidden token in {name}");

        if name != "tests.rs" {
            for pat in prod_forbidden {
                assert!(
                    !content.contains(pat),
                    "forbidden production pattern '{pat}' found in {name}"
                );
            }
        }
    }
    assert!(file_count >= 7);
}
