use std::f32::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use super::SyncAuditionEngine;
use super::bar_quantizer::compute_countdown_frames;
use super::loudness_trim::{
    compute_loudness_gain_linear, db_to_linear, equal_power_fade_in, equal_power_fade_out,
};
use super::types::{
    DEFAULT_LIMITER_CEILING_DBFS, LaunchQuantizeMode, SyncAuditionError, SyncAuditionParams,
    shortest_semitone_distance,
};

fn make_stereo_sine(
    frames: usize,
    freq_l: f32,
    freq_r: f32,
    amp: f32,
    sr: f32,
) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f32) / sr;
        left.push((TAU * freq_l * t).sin() * amp);
        right.push((TAU * freq_r * t).sin() * amp);
    }
    (left, right)
}

fn goertzel_energy(samples: &[f32], freq_hz: f32, sr: f32) -> f32 {
    let omega = TAU * freq_hz / sr;
    let coeff = 2.0 * omega.cos();
    let mut s_prev = 0.0_f32;
    let mut s_prev2 = 0.0_f32;
    for &x in samples {
        let s = x + coeff * s_prev - s_prev2;
        s_prev2 = s_prev;
        s_prev = s;
    }
    s_prev2 * s_prev2 + s_prev * s_prev - coeff * s_prev * s_prev2
}

fn estimate_dominant_freq_hz(
    samples: &[f32],
    min_hz: f32,
    max_hz: f32,
    step_hz: f32,
    sr: f32,
) -> f32 {
    let mut best_freq = min_hz;
    let mut best_energy = -1.0_f32;
    let mut freq = min_hz;
    while freq <= max_hz {
        let energy = goertzel_energy(samples, freq, sr);
        if energy > best_energy {
            best_energy = energy;
            best_freq = freq;
        }
        freq += step_hz;
    }
    best_freq
}

fn max_adjacent_delta(samples: &[f32]) -> f32 {
    let mut max_d = 0.0_f32;
    for pair in samples.windows(2) {
        let d = (pair[1] - pair[0]).abs();
        if d > max_d {
            max_d = d;
        }
    }
    max_d
}

#[test]
fn hot_path_zero_allocations_under_assert_no_alloc() {
    let sr = 44_100.0_f32;
    let source_len = 8_192;
    let (src_l, src_r) = make_stereo_sine(source_len, 220.0, 330.0, 0.4, sr);
    let (src2_l, src2_r) = make_stereo_sine(source_len, 440.0, 550.0, 0.4, sr);

    let mut engine = SyncAuditionEngine::new(512, source_len, sr);
    let load_res = engine.load_stereo_slice(&src_l, &src_r);
    assert!(load_res.is_ok());

    let mut out_l = vec![0.0_f32; 256];
    let mut out_r = vec![0.0_f32; 256];
    let mut off_l = vec![0.0_f32; 512];
    let mut off_r = vec![0.0_f32; 512];

    let mut params = SyncAuditionParams {
        sync_bpm_enabled: true,
        sync_key_enabled: true,
        source_bpm: 120.0,
        project_bpm: 132.0,
        source_key_pc: 0,
        project_key_pc: 3,
        source_lufs: -18.0,
        target_lufs: -14.0,
        gain_trim_db: -1.5,
        loudness_match_enabled: true,
        loop_enabled: true,
        fade_ms: 8.0,
        quantize_mode: LaunchQuantizeMode::NextBeat,
    };

    assert_no_alloc(|| {
        engine.trigger(params, 1.75, 4.0);
        let _ = engine.process_block(&mut out_l, &mut out_r);
        params.project_bpm = 128.0;
        engine.update_params(params);
        engine.set_manual_semitone_offset(2.0);
        engine.set_fine_pitch_cents(-15.0);
        engine.set_limiter_ceiling_dbfs(-1.0);
        let _ = engine.process_block(&mut out_l, &mut out_r);
        let _ = engine.load_stereo_slice(&src2_l, &src2_r);
        params.quantize_mode = LaunchQuantizeMode::Immediate;
        engine.trigger(params, 2.0, 4.0);
        let _ = engine.process_block(&mut out_l, &mut out_r);
        engine.stop();
        let _ = engine.process_block(&mut out_l, &mut out_r);
        engine.render_offline(512, 64, &mut off_l, &mut off_r);
    });
}

#[test]
fn multi_block_sizes_match_offline_sample_by_sample_within_1e_6() {
    let sr = 48_000.0_f32;
    let source_len = 16_384;
    let total_frames = 6_144;
    let (src_l, src_r) = make_stereo_sine(source_len, 261.63, 329.63, 0.45, sr);

    let params = SyncAuditionParams {
        sync_bpm_enabled: true,
        sync_key_enabled: true,
        source_bpm: 110.0,
        project_bpm: 126.5,
        source_key_pc: 2,
        project_key_pc: 5,
        source_lufs: -17.0,
        target_lufs: -14.0,
        gain_trim_db: -2.0,
        loudness_match_enabled: true,
        loop_enabled: true,
        fade_ms: 10.0,
        quantize_mode: LaunchQuantizeMode::NextBeat,
    };

    let mut ref_engine = SyncAuditionEngine::new(512, source_len, sr);
    assert!(ref_engine.load_stereo_slice(&src_l, &src_r).is_ok());
    ref_engine.set_fine_pitch_cents(25.0);
    ref_engine.trigger(params, 0.985, 4.0);
    let mut ref_l = vec![0.0_f32; total_frames];
    let mut ref_r = vec![0.0_f32; total_frames];
    ref_engine.render_offline(total_frames, 1, &mut ref_l, &mut ref_r);

    for &block_size in &[32usize, 64, 128, 256, 512] {
        let mut rt_engine = SyncAuditionEngine::new(512, source_len, sr);
        assert!(rt_engine.load_stereo_slice(&src_l, &src_r).is_ok());
        rt_engine.set_fine_pitch_cents(25.0);
        rt_engine.trigger(params, 0.985, 4.0);

        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        let mut offset = 0;
        while offset < total_frames {
            let end = (offset + block_size).min(total_frames);
            let _ = rt_engine.process_block(&mut rt_l[offset..end], &mut rt_r[offset..end]);
            offset = end;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            let dl = (rt_l[i] - ref_l[i]).abs();
            let dr = (rt_r[i] - ref_r[i]).abs();
            if dl > max_diff {
                max_diff = dl;
            }
            if dr > max_diff {
                max_diff = dr;
            }
        }
        assert!(
            max_diff <= 1e-6,
            "block_size={block_size} max_abs_diff={max_diff} exceeded 1e-6"
        );
    }
}

#[test]
fn unity_tempo_and_pitch_preserves_waveform_after_fade_in() {
    let sr = 44_100.0_f32;
    let source_len = 8_192;
    let (src_l, src_r) = make_stereo_sine(source_len, 440.0, 660.0, 0.4, sr);

    let mut engine = SyncAuditionEngine::new(256, source_len, sr);
    assert!(engine.load_stereo_slice(&src_l, &src_r).is_ok());

    let params = SyncAuditionParams {
        fade_ms: 4.0,
        loop_enabled: false,
        ..SyncAuditionParams::default()
    };
    engine.trigger(params, 0.0, 4.0);

    let mut out_l = vec![0.0_f32; source_len];
    let mut out_r = vec![0.0_f32; source_len];
    engine.render_offline(source_len, 128, &mut out_l, &mut out_r);

    let steady_start = 512;
    let mut max_err = 0.0_f32;
    for i in steady_start..4_096 {
        let el = (out_l[i] - src_l[i]).abs();
        let er = (out_r[i] - src_r[i]).abs();
        if el > max_err {
            max_err = el;
        }
        if er > max_err {
            max_err = er;
        }
    }
    assert!(max_err <= 1e-5, "unity error too high: {max_err}");
}

#[test]
fn independent_time_stretch_and_pitch_shift_work_orthogonally() {
    let sr = 44_100.0_f32;
    let source_len = 22_050;
    let base_freq = 220.0_f32;
    let (src_l, src_r) = make_stereo_sine(source_len, base_freq, base_freq, 0.35, sr);

    let mut stretch_engine = SyncAuditionEngine::new(256, source_len, sr);
    assert!(stretch_engine.load_stereo_slice(&src_l, &src_r).is_ok());
    let stretch_params = SyncAuditionParams {
        sync_bpm_enabled: true,
        source_bpm: 100.0,
        project_bpm: 150.0,
        loop_enabled: false,
        fade_ms: 4.0,
        ..SyncAuditionParams::default()
    };
    stretch_engine.trigger(stretch_params, 0.0, 4.0);

    let mut out_l = vec![0.0_f32; 256];
    let mut out_r = vec![0.0_f32; 256];
    let mut frames_rendered = 0usize;
    let mut last_tel = stretch_engine.process_block(&mut out_l, &mut out_r);
    frames_rendered += 256;
    while last_tel.is_playing && frames_rendered < source_len * 2 {
        last_tel = stretch_engine.process_block(&mut out_l, &mut out_r);
        frames_rendered += 256;
    }
    let expected_frames = ((source_len as f32) / 1.5).round() as usize;
    let diff = frames_rendered.abs_diff(expected_frames);
    assert!(
        diff <= 512,
        "expected ~{expected_frames} frames at 1.5x tempo, got {frames_rendered}"
    );
    assert!((last_tel.applied_tempo_ratio - 1.5).abs() < 1e-5);
    assert!(last_tel.applied_semitone_shift.abs() < 1e-5);

    let mut pitch_engine = SyncAuditionEngine::new(256, source_len, sr);
    assert!(pitch_engine.load_stereo_slice(&src_l, &src_r).is_ok());
    let pitch_params = SyncAuditionParams {
        sync_bpm_enabled: false,
        sync_key_enabled: true,
        source_key_pc: 0,
        project_key_pc: 7,
        loop_enabled: true,
        fade_ms: 4.0,
        ..SyncAuditionParams::default()
    };
    pitch_engine.set_manual_semitone_offset(12.0);
    pitch_engine.trigger(pitch_params, 0.0, 4.0);

    let mut pitched_l = vec![0.0_f32; 16_384];
    let mut pitched_r = vec![0.0_f32; 16_384];
    pitch_engine.render_offline(16_384, 256, &mut pitched_l, &mut pitched_r);

    let est_freq = estimate_dominant_freq_hz(&pitched_l[2_048..14_336], 150.0, 500.0, 1.0, sr);
    let expected_semitones = shortest_semitone_distance(0, 7) + 12.0;
    let expected_freq = base_freq * 2.0_f32.powf(expected_semitones / 12.0);
    let rel_err = (est_freq - expected_freq).abs() / expected_freq;
    assert!(
        rel_err < 0.05,
        "expected ~{expected_freq} Hz, measured {est_freq} Hz"
    );
}

#[test]
fn equal_power_crossfade_and_click_free_switch_and_stop() {
    for step in 0..=20 {
        let t = (step as f32) / 20.0;
        let a = equal_power_fade_in(t);
        let b = equal_power_fade_out(t);
        let power = a * a + b * b;
        assert!(
            (power - 1.0).abs() < 1e-5,
            "equal power violated at t={t}: {power}"
        );
    }

    let sr = 44_100.0_f32;
    let source_len = 8_192;
    let (src_a_l, src_a_r) = make_stereo_sine(source_len, 220.0, 220.0, 0.4, sr);
    let (src_b_l, src_b_r) = make_stereo_sine(source_len, 330.0, 330.0, 0.4, sr);

    let mut engine = SyncAuditionEngine::new(256, source_len, sr);
    assert!(engine.load_stereo_slice(&src_a_l, &src_a_r).is_ok());

    let params = SyncAuditionParams {
        loop_enabled: true,
        fade_ms: 8.0,
        ..SyncAuditionParams::default()
    };
    engine.trigger(params, 0.0, 4.0);

    let mut full_l = Vec::new();
    let mut full_r = Vec::new();
    let mut buf_l = vec![0.0_f32; 256];
    let mut buf_r = vec![0.0_f32; 256];

    for _ in 0..8 {
        let _ = engine.process_block(&mut buf_l, &mut buf_r);
        full_l.extend_from_slice(&buf_l);
        full_r.extend_from_slice(&buf_r);
    }

    assert!(engine.load_stereo_slice(&src_b_l, &src_b_r).is_ok());
    engine.trigger(params, 0.0, 4.0);

    for _ in 0..8 {
        let _ = engine.process_block(&mut buf_l, &mut buf_r);
        full_l.extend_from_slice(&buf_l);
        full_r.extend_from_slice(&buf_r);
    }

    engine.stop();
    let mut final_tel = engine.process_block(&mut buf_l, &mut buf_r);
    full_l.extend_from_slice(&buf_l);
    full_r.extend_from_slice(&buf_r);
    for _ in 0..8 {
        final_tel = engine.process_block(&mut buf_l, &mut buf_r);
        full_l.extend_from_slice(&buf_l);
        full_r.extend_from_slice(&buf_r);
    }

    assert!(!final_tel.is_playing);
    let max_step_l = max_adjacent_delta(&full_l);
    let max_step_r = max_adjacent_delta(&full_r);
    assert!(
        max_step_l < 0.06 && max_step_r < 0.06,
        "click detected during switch/stop: max_step_l={max_step_l}, max_step_r={max_step_r}"
    );
}

#[test]
fn loudness_trim_and_soft_peak_limiter_protect_ceiling() {
    let sr = 44_100.0_f32;
    let source_len = 4_096;
    let (src_l, src_r) = make_stereo_sine(source_len, 440.0, 440.0, 0.5, sr);

    let params = SyncAuditionParams {
        source_lufs: -26.0,
        target_lufs: -14.0,
        gain_trim_db: 12.0,
        loudness_match_enabled: true,
        loop_enabled: true,
        fade_ms: 2.0,
        ..SyncAuditionParams::default()
    };
    let expected_gain = compute_loudness_gain_linear(&params);
    assert!((expected_gain - db_to_linear(24.0)).abs() < 1e-3);

    let mut engine = SyncAuditionEngine::new(256, source_len, sr);
    assert!(engine.load_stereo_slice(&src_l, &src_r).is_ok());
    engine.trigger(params, 0.0, 4.0);

    let mut out_l = vec![0.0_f32; 4_096];
    let mut out_r = vec![0.0_f32; 4_096];
    engine.render_offline(4_096, 128, &mut out_l, &mut out_r);

    let ceiling = db_to_linear(DEFAULT_LIMITER_CEILING_DBFS);
    let mut peak = 0.0_f32;
    for i in 0..4_096 {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
        peak = peak.max(out_l[i].abs()).max(out_r[i].abs());
    }
    assert!(
        peak <= ceiling + 1e-6,
        "limiter ceiling exceeded: peak={peak} > ceiling={ceiling}"
    );
    assert!(
        peak > ceiling * 0.85,
        "limiter over-attenuated signal: peak={peak}"
    );
}

#[test]
fn bar_and_beat_quantized_launch_triggers_on_exact_boundary_frame() {
    let sr = 48_000.0_f32;
    let bpm = 120.0_f32;
    let samples_per_beat = 24_000usize;

    assert_eq!(
        compute_countdown_frames(LaunchQuantizeMode::Immediate, 1.37, 4.0, bpm, sr),
        0
    );
    assert_eq!(
        compute_countdown_frames(LaunchQuantizeMode::NextBeat, 1.75, 4.0, bpm, sr),
        samples_per_beat / 4
    );
    assert_eq!(
        compute_countdown_frames(LaunchQuantizeMode::NextBar, 3.5, 4.0, bpm, sr),
        samples_per_beat / 2
    );
    assert_eq!(
        compute_countdown_frames(LaunchQuantizeMode::NextBar, 4.0, 4.0, bpm, sr),
        0
    );

    let source_len = 4_096;
    let src_l = vec![0.5_f32; source_len];
    let src_r = vec![-0.5_f32; source_len];

    let mut engine = SyncAuditionEngine::new(256, source_len, sr);
    assert!(engine.load_stereo_slice(&src_l, &src_r).is_ok());

    let params = SyncAuditionParams {
        project_bpm: bpm,
        fade_ms: 2.0,
        quantize_mode: LaunchQuantizeMode::NextBar,
        ..SyncAuditionParams::default()
    };
    let beat_pos = 3.98_f64;
    let expected_wait =
        compute_countdown_frames(LaunchQuantizeMode::NextBar, beat_pos, 4.0, bpm, sr);
    assert!(expected_wait > 256 && expected_wait < 1_000);

    engine.trigger(params, beat_pos, 4.0);
    assert_eq!(engine.quantizer_remaining_frames(), expected_wait);

    let mut out_l = vec![0.0_f32; expected_wait + 256];
    let mut out_r = vec![0.0_f32; expected_wait + 256];

    let mut tel_mid = engine.process_block(&mut out_l[..128], &mut out_r[..128]);
    assert!(tel_mid.waiting_for_boundary);
    assert!(!tel_mid.is_playing);

    let mut offset = 128;
    while offset < out_l.len() {
        let end = (offset + 128).min(out_l.len());
        tel_mid = engine.process_block(&mut out_l[offset..end], &mut out_r[offset..end]);
        offset = end;
    }
    assert!(!tel_mid.waiting_for_boundary);
    assert!(tel_mid.is_playing);

    for (i, &sample) in out_l.iter().enumerate().take(expected_wait) {
        assert_eq!(sample, 0.0, "non-zero sample before boundary at frame {i}");
    }
    let first_non_zero = out_l.iter().position(|&s| s.abs() > 0.0);
    assert_eq!(first_non_zero, Some(expected_wait));
}

#[test]
fn denormal_nan_and_inf_inputs_stay_finite_and_bounded() {
    let source_len = 512;
    let mut poisoned_l = vec![0.0_f32; source_len];
    let mut poisoned_r = vec![0.0_f32; source_len];
    for i in 0..source_len {
        poisoned_l[i] = match i % 5 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            3 => 1e-40_f32,
            _ => 500.0_f32,
        };
        poisoned_r[i] = match i % 4 {
            0 => -1e-41_f32,
            1 => f32::NAN,
            2 => -999.0_f32,
            _ => f32::INFINITY,
        };
    }

    let mut engine = SyncAuditionEngine::new(128, source_len, f32::NAN);
    assert!(engine.load_stereo_slice(&poisoned_l, &poisoned_r).is_ok());

    let bad_params = SyncAuditionParams {
        sync_bpm_enabled: true,
        sync_key_enabled: true,
        source_bpm: f32::NAN,
        project_bpm: f32::INFINITY,
        source_key_pc: 255,
        project_key_pc: 200,
        source_lufs: f32::NEG_INFINITY,
        target_lufs: f32::NAN,
        gain_trim_db: f32::INFINITY,
        loudness_match_enabled: true,
        loop_enabled: true,
        fade_ms: f32::NAN,
        quantize_mode: LaunchQuantizeMode::NextBar,
    };
    engine.set_manual_semitone_offset(f32::NAN);
    engine.set_fine_pitch_cents(f32::INFINITY);
    engine.set_limiter_ceiling_dbfs(f32::NAN);
    engine.trigger(bad_params, f64::NAN, f64::NEG_INFINITY);

    let mut out_l = vec![0.0_f32; 1_024];
    let mut out_r = vec![0.0_f32; 1_024];
    let tel = engine.process_block(&mut out_l, &mut out_r);
    let ceiling = engine.limiter_ceiling_linear();

    assert!(tel.peak_l.is_finite() && tel.peak_r.is_finite());
    assert!(tel.playhead_norm.is_finite());
    assert!(tel.applied_tempo_ratio.is_finite());
    assert!(tel.applied_semitone_shift.is_finite());
    assert!(tel.applied_gain_linear.is_finite());

    for i in 0..1_024 {
        assert!(out_l[i].is_finite() && !out_l[i].is_subnormal());
        assert!(out_r[i].is_finite() && !out_r[i].is_subnormal());
        assert!(out_l[i].abs() <= ceiling + 1e-6);
        assert!(out_r[i].abs() <= ceiling + 1e-6);
    }
}

#[test]
fn load_validation_and_shortest_key_distance_behave_deterministically() {
    let mut engine = SyncAuditionEngine::new(128, 64, 44_100.0);

    assert_eq!(
        engine.load_stereo_slice(&[0.0; 10], &[0.0; 12]),
        Err(SyncAuditionError::ChannelLengthMismatch {
            left: 10,
            right: 12
        })
    );
    assert_eq!(
        engine.load_stereo_slice(&[], &[]),
        Err(SyncAuditionError::EmptySource)
    );
    assert_eq!(
        engine.load_stereo_slice(&[0.0; 65], &[0.0; 65]),
        Err(SyncAuditionError::SourceExceedsCapacity {
            frames: 65,
            max_frames: 64
        })
    );

    let mut short_l = [1.0_f32; 4];
    let mut long_r = [1.0_f32; 8];
    let tel = engine.process_block(&mut short_l, &mut long_r);
    assert!(!tel.is_playing);
    assert!(long_r[4..].iter().all(|&s| s == 0.0));

    assert_eq!(shortest_semitone_distance(0, 0), 0.0);
    assert_eq!(shortest_semitone_distance(0, 6), 6.0);
    assert_eq!(shortest_semitone_distance(0, 7), -5.0);
    assert_eq!(shortest_semitone_distance(11, 1), 2.0);
    assert_eq!(shortest_semitone_distance(1, 11), -2.0);
}
