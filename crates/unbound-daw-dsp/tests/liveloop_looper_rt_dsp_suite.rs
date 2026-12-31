#[path = "../src/liveloop_looper_rt_dsp/mod.rs"]
mod liveloop_looper_rt_dsp;

use assert_no_alloc::assert_no_alloc;
use liveloop_looper_rt_dsp::sanitize::{
    LOOPER_DENORMAL_EPS, clamp_safety_ceiling, sanitize_gain, sanitize_sample,
};
use liveloop_looper_rt_dsp::seam::{
    LOOPER_DEFAULT_CROSSFADE_SAMPLES, compute_seam_span, seam_blend_sample,
};
use liveloop_looper_rt_dsp::{
    LOOPER_MAX_CHANNELS, LOOPER_MAX_SAMPLE_RATE_HZ, LOOPER_MIN_SAMPLE_RATE_HZ, LiveLoopRtEngine,
    LooperDspError, LooperParams, LooperTransportMode,
};

#[cfg(debug_assertions)]
#[global_allocator]
static RT_ALLOC_GUARD: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn base_params() -> LooperParams {
    LooperParams {
        feedback: 0.75,
        dry_mix: 1.0,
        wet_mix: 1.0,
        reverse: false,
        safety_ceiling: 0.98,
        crossfade_samples: LOOPER_DEFAULT_CROSSFADE_SAMPLES,
    }
}

fn wet_only_params(crossfade_samples: usize, feedback: f32) -> LooperParams {
    LooperParams {
        feedback,
        dry_mix: 0.0,
        wet_mix: 1.0,
        reverse: false,
        safety_ceiling: 1.0,
        crossfade_samples,
    }
}

fn make_engine(max_frames: usize, params: LooperParams) -> Result<LiveLoopRtEngine, LooperDspError> {
    LiveLoopRtEngine::with_capacity(48_000, max_frames, params)
}

fn assert_approx(actual: f32, target: f32, eps: f32) {
    assert!(
        (actual - target).abs() <= eps,
        "actual={actual} target={target} eps={eps}"
    );
}

#[test]
fn suite_constants_and_error_display_contracts() {
    assert_eq!(LOOPER_MAX_CHANNELS, 2);
    assert_eq!(LOOPER_MIN_SAMPLE_RATE_HZ, 8_000);
    assert_eq!(LOOPER_MAX_SAMPLE_RATE_HZ, 384_000);
    assert_eq!(LOOPER_DEFAULT_CROSSFADE_SAMPLES, 128);
    assert!(LOOPER_DENORMAL_EPS > 0.0 && LOOPER_DENORMAL_EPS < 1.0e-12);

    let variants = [
        LooperDspError::InvalidSampleRate {
            sample_rate_hz: 4_000,
        },
        LooperDspError::InvalidCapacity {
            max_frames: 64,
            crossfade_frames: 128,
        },
        LooperDspError::BufferLengthMismatch {
            left_len: 16,
            right_len: 8,
        },
        LooperDspError::InvalidFeedback {
            feedback_bits: 1.25_f32.to_bits(),
        },
        LooperDspError::EmptyLoopBuffer,
    ];
    for err in &variants {
        let text = format!("{err}");
        assert!(!text.is_empty());
    }
}

#[test]
fn suite_capacity_and_set_params_validation_guards() -> Result<(), LooperDspError> {
    let params = base_params();
    assert!(LiveLoopRtEngine::with_capacity(LOOPER_MIN_SAMPLE_RATE_HZ, 129, params).is_ok());
    assert!(LiveLoopRtEngine::with_capacity(LOOPER_MAX_SAMPLE_RATE_HZ, 129, params).is_ok());
    assert_eq!(
        LiveLoopRtEngine::with_capacity(LOOPER_MIN_SAMPLE_RATE_HZ - 1, 256, params).err(),
        Some(LooperDspError::InvalidSampleRate {
            sample_rate_hz: LOOPER_MIN_SAMPLE_RATE_HZ - 1,
        })
    );
    assert_eq!(
        LiveLoopRtEngine::with_capacity(LOOPER_MAX_SAMPLE_RATE_HZ + 1, 256, params).err(),
        Some(LooperDspError::InvalidSampleRate {
            sample_rate_hz: LOOPER_MAX_SAMPLE_RATE_HZ + 1,
        })
    );
    assert_eq!(
        LiveLoopRtEngine::with_capacity(48_000, params.crossfade_samples, params).err(),
        Some(LooperDspError::InvalidCapacity {
            max_frames: params.crossfade_samples,
            crossfade_frames: params.crossfade_samples,
        })
    );

    for bad_fb in [-0.01_f32, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut p = params;
        p.feedback = bad_fb;
        assert_eq!(
            LiveLoopRtEngine::with_capacity(48_000, 512, p).err(),
            Some(LooperDspError::InvalidFeedback {
                feedback_bits: bad_fb.to_bits(),
            })
        );
    }

    let mut engine = make_engine(256, wet_only_params(16, 0.5))?;
    let mut bad_cap = base_params();
    bad_cap.crossfade_samples = 256;
    assert_eq!(
        engine.set_params(bad_cap),
        Err(LooperDspError::InvalidCapacity {
            max_frames: 256,
            crossfade_frames: 256,
        })
    );
    let mut bad_fb = wet_only_params(16, 1.5);
    bad_fb.safety_ceiling = 0.5;
    assert!(matches!(
        engine.set_params(bad_fb),
        Err(LooperDspError::InvalidFeedback { .. })
    ));

    let in_l = [0.6_f32; 16];
    let in_r = [0.6_f32; 16];
    let mut out_l = [0.0_f32; 16];
    let mut out_r = [0.0_f32; 16];
    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    engine.schedule_mode(LooperTransportMode::Overdubbing, 16);
    engine.process_stereo_block(&[0.1_f32; 16], &[0.1_f32; 16], &mut out_l, &mut out_r)?;
    for &s in &out_l {
        assert_approx(s, 0.4, 1.0e-5);
    }
    Ok(())
}

#[test]
fn suite_buffer_mismatch_and_zero_length_block() -> Result<(), LooperDspError> {
    let mut engine = make_engine(512, base_params())?;
    let empty: [f32; 0] = [];
    let mut empty_out: [f32; 0] = [];
    let tel = engine.process_stereo_block(&empty, &empty, &mut empty_out, &mut empty_out)?;
    assert_eq!(tel.mode, LooperTransportMode::Idle);
    assert_eq!(tel.peak_out_linear, 0.0);

    let in_l = [0.1_f32; 16];
    let in_r_bad = [0.1_f32; 12];
    let in_r_ok = [0.1_f32; 16];
    let mut out_l = [0.0_f32; 16];
    let mut out_r_bad = [0.0_f32; 8];
    let mut out_l_bad = [0.0_f32; 10];
    let mut out_r = [0.0_f32; 16];

    assert_eq!(
        engine.process_stereo_block(&in_l, &in_r_bad, &mut out_l, &mut out_r),
        Err(LooperDspError::BufferLengthMismatch {
            left_len: 16,
            right_len: 12,
        })
    );
    assert_eq!(
        engine.process_stereo_block(&in_l, &in_r_ok, &mut out_l, &mut out_r_bad),
        Err(LooperDspError::BufferLengthMismatch {
            left_len: 16,
            right_len: 8,
        })
    );
    assert_eq!(
        engine.process_stereo_block(&in_l, &in_r_ok, &mut out_l_bad, &mut out_r),
        Err(LooperDspError::BufferLengthMismatch {
            left_len: 10,
            right_len: 16,
        })
    );
    Ok(())
}

#[test]
fn suite_empty_loop_rejects_playback_and_overdub_modes() -> Result<(), LooperDspError> {
    let modes = [
        LooperTransportMode::Playing,
        LooperTransportMode::Overdubbing,
        LooperTransportMode::PunchInOverdub,
    ];
    let in_l = [0.2_f32; 16];
    let in_r = [-0.2_f32; 16];
    let mut out_l = [0.0_f32; 16];
    let mut out_r = [0.0_f32; 16];

    for mode in modes {
        let mut engine = make_engine(512, base_params())?;
        engine.schedule_mode(mode, 0);
        assert_eq!(
            engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
            Err(LooperDspError::EmptyLoopBuffer)
        );
    }
    Ok(())
}

#[test]
fn suite_zero_heap_alloc_across_all_modes_and_sanitization() -> Result<(), LooperDspError> {
    let params = LooperParams {
        feedback: 0.8,
        dry_mix: 0.5,
        wet_mix: 0.75,
        reverse: false,
        safety_ceiling: 0.9,
        crossfade_samples: 32,
    };
    let mut engine = make_engine(1024, params)?;
    let mut rev_params = params;
    rev_params.reverse = true;

    let mut in_l = [0.0_f32; 128];
    let mut in_r = [0.0_f32; 128];
    for i in 0..128 {
        in_l[i] = ((i as f32) * 0.1).sin() * 0.4;
        in_r[i] = ((i as f32) * 0.1).cos() * 0.4;
    }
    in_l[7] = f32::NAN;
    in_l[19] = f32::INFINITY;
    in_r[23] = f32::NEG_INFINITY;
    in_r[41] = 1.0e-35;

    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    assert_no_alloc(|| {
        engine.schedule_mode(LooperTransportMode::Recording, 0);
        let _ = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        engine.schedule_mode(LooperTransportMode::Playing, 128);
        let _ = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        engine.schedule_mode(LooperTransportMode::Overdubbing, 256);
        let _ = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        engine.schedule_mode(LooperTransportMode::PunchInOverdub, 400);
        let _ = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        let _ = engine.set_params(rev_params);
        for _ in 0..64 {
            let _ = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        }
        engine.schedule_mode(LooperTransportMode::Idle, engine.telemetry().playhead_frame as u64);
        let _ = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
    });

    let tel = engine.telemetry();
    assert!(tel.peak_out_linear.is_finite());
    assert!(tel.peak_out_linear <= params.safety_ceiling);
    assert!(tel.sanitized_count >= 4);
    for (&l, &r) in out_l.iter().zip(out_r.iter()) {
        assert!(l.is_finite() && l.abs() <= params.safety_ceiling);
        assert!(r.is_finite() && r.abs() <= params.safety_ceiling);
    }
    Ok(())
}

#[test]
fn suite_sample_accurate_mid_block_triggers_and_pending_override() -> Result<(), LooperDspError> {
    let mut engine = make_engine(512, wet_only_params(0, 1.0))?;
    let mut in_l = [0.0_f32; 64];
    let mut in_r = [0.0_f32; 64];
    for i in 0..64 {
        in_l[i] = (i as f32 + 1.0) * 0.01;
        in_r[i] = -(i as f32 + 1.0) * 0.01;
    }
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];

    engine.schedule_mode(LooperTransportMode::Idle, 5);
    engine.schedule_mode(LooperTransportMode::Recording, 10);
    let t1 = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(t1.mode, LooperTransportMode::Recording);
    assert_eq!(t1.loop_length_frames, 54);
    assert_eq!(t1.playhead_frame, 54);

    engine.schedule_mode(LooperTransportMode::Playing, 84);
    let zeros = [0.0_f32; 64];
    let t2 = engine.process_stereo_block(&zeros, &zeros, &mut out_l, &mut out_r)?;
    assert_eq!(t2.mode, LooperTransportMode::Playing);
    assert_eq!(t2.loop_length_frames, 74);
    assert_eq!(t2.playhead_frame, 44);
    for &s in &out_l[0..20] {
        assert_approx(s, 0.0, 1.0e-7);
    }
    for i in 0..44 {
        assert_approx(out_l[20 + i], in_l[10 + i], 1.0e-6);
        assert_approx(out_r[20 + i], in_r[10 + i], 1.0e-6);
    }

    engine.schedule_mode(LooperTransportMode::Idle, 100);
    let t3 = engine.process_stereo_block(&zeros[0..1], &zeros[0..1], &mut out_l[0..1], &mut out_r[0..1])?;
    assert_eq!(t3.mode, LooperTransportMode::Idle);
    assert_approx(out_l[0], 0.0, 1.0e-7);
    Ok(())
}

#[test]
fn suite_mid_block_trigger_at_first_and_last_sample() -> Result<(), LooperDspError> {
    let mut engine = make_engine(256, wet_only_params(0, 1.0))?;
    let in_l = [0.25_f32; 16];
    let in_r = [0.5_f32; 16];
    let mut out_l = [0.0_f32; 16];
    let mut out_r = [0.0_f32; 16];

    engine.schedule_mode(LooperTransportMode::Recording, 15);
    let t1 = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(t1.mode, LooperTransportMode::Recording);
    assert_eq!(t1.loop_length_frames, 1);

    engine.schedule_mode(LooperTransportMode::Playing, 16);
    let zeros = [0.0_f32; 4];
    let mut p_l = [0.0_f32; 4];
    let mut p_r = [0.0_f32; 4];
    let t2 = engine.process_stereo_block(&zeros, &zeros, &mut p_l, &mut p_r)?;
    assert_eq!(t2.mode, LooperTransportMode::Playing);
    assert_eq!(t2.loop_length_frames, 1);
    for i in 0..4 {
        assert_approx(p_l[i], 0.25, 1.0e-6);
        assert_approx(p_r[i], 0.5, 1.0e-6);
    }
    Ok(())
}

#[test]
fn suite_overdub_feedback_decay_and_channel_isolation() -> Result<(), LooperDspError> {
    let mut engine = make_engine(256, wet_only_params(0, 0.5))?;
    let rec_l = [0.8_f32; 16];
    let rec_r = [-0.4_f32; 16];
    let mut out_l = [0.0_f32; 16];
    let mut out_r = [0.0_f32; 16];

    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&rec_l, &rec_r, &mut out_l, &mut out_r)?;

    engine.schedule_mode(LooperTransportMode::Overdubbing, 16);
    engine.process_stereo_block(&[0.2_f32; 16], &[0.1_f32; 16], &mut out_l, &mut out_r)?;
    for i in 0..16 {
        assert_approx(out_l[i], 0.6, 1.0e-5);
        assert_approx(out_r[i], -0.1, 1.0e-5);
    }

    let zeros = [0.0_f32; 16];
    engine.process_stereo_block(&zeros, &zeros, &mut out_l, &mut out_r)?;
    for i in 0..16 {
        assert_approx(out_l[i], 0.3, 1.0e-5);
        assert_approx(out_r[i], -0.05, 1.0e-5);
    }

    engine.set_params(wet_only_params(0, 0.0))?;
    engine.process_stereo_block(&[0.15_f32; 16], &[-0.25_f32; 16], &mut out_l, &mut out_r)?;
    for i in 0..16 {
        assert_approx(out_l[i], 0.15, 1.0e-5);
        assert_approx(out_r[i], -0.25, 1.0e-5);
    }

    engine.set_params(wet_only_params(0, 1.0))?;
    engine.process_stereo_block(&[0.2_f32; 16], &[-0.1_f32; 16], &mut out_l, &mut out_r)?;
    for i in 0..16 {
        assert_approx(out_l[i], 0.35, 1.0e-5);
        assert_approx(out_r[i], -0.35, 1.0e-5);
    }
    Ok(())
}

#[test]
fn suite_punch_in_overdub_window_and_wrap_boundary() -> Result<(), LooperDspError> {
    let mut engine = make_engine(256, wet_only_params(0, 1.0))?;
    let base_l = [0.1_f32; 32];
    let base_r = [0.2_f32; 32];
    let mut out_l = [0.0_f32; 32];
    let mut out_r = [0.0_f32; 32];

    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&base_l, &base_r, &mut out_l, &mut out_r)?;

    engine.schedule_mode(LooperTransportMode::Playing, 32);
    let mut seg_l = [0.0_f32; 24];
    let mut seg_r = [0.0_f32; 24];
    engine.process_stereo_block(&[0.0_f32; 24], &[0.0_f32; 24], &mut seg_l, &mut seg_r)?;

    engine.schedule_mode(LooperTransportMode::PunchInOverdub, 56);
    engine.process_stereo_block(&[0.4_f32; 12], &[0.3_f32; 12], &mut seg_l[0..12], &mut seg_r[0..12])?;

    engine.schedule_mode(LooperTransportMode::Playing, 68);
    engine.process_stereo_block(&[0.0_f32; 28], &[0.0_f32; 28], &mut out_l[0..28], &mut out_r[0..28])?;

    let zeros = [0.0_f32; 32];
    engine.process_stereo_block(&zeros, &zeros, &mut out_l, &mut out_r)?;
    for i in 0..32 {
        let punched = i >= 24 || i < 4;
        let target_l = if punched { 0.5 } else { 0.1 };
        let target_r = if punched { 0.5 } else { 0.2 };
        assert_approx(out_l[i], target_l, 1.0e-5);
        assert_approx(out_r[i], target_r, 1.0e-5);
    }
    Ok(())
}

#[test]
fn suite_reverse_playback_and_reverse_overdub_wraparound() -> Result<(), LooperDspError> {
    let mut params = wet_only_params(0, 1.0);
    let mut engine = make_engine(128, params)?;
    let rec_l: [f32; 8] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
    let rec_r: [f32; 8] = [-0.1, -0.2, -0.3, -0.4, -0.5, -0.6, -0.7, -0.8];
    let mut rec_out_l = [0.0_f32; 8];
    let mut rec_out_r = [0.0_f32; 8];

    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&rec_l, &rec_r, &mut rec_out_l, &mut rec_out_r)?;

    params.reverse = true;
    engine.set_params(params)?;
    engine.schedule_mode(LooperTransportMode::Playing, 8);

    let zeros = [0.0_f32; 24];
    let mut play_l = [0.0_f32; 24];
    let mut play_r = [0.0_f32; 24];
    engine.process_stereo_block(&zeros, &zeros, &mut play_l, &mut play_r)?;
    for i in 0..24 {
        let src_idx = 7 - (i % 8);
        assert_approx(play_l[i], rec_l[src_idx], 1.0e-5);
        assert_approx(play_r[i], rec_r[src_idx], 1.0e-5);
    }

    let mut dub_in_l = [0.0_f32; 8];
    let dub_in_r = [0.0_f32; 8];
    dub_in_l[0] = 0.1;
    dub_in_l[7] = 0.05;
    let mut dub_out_l = [0.0_f32; 8];
    let mut dub_out_r = [0.0_f32; 8];
    engine.schedule_mode(LooperTransportMode::Overdubbing, 32);
    engine.process_stereo_block(&dub_in_l, &dub_in_r, &mut dub_out_l, &mut dub_out_r)?;
    assert_approx(dub_out_l[0], 0.9, 1.0e-5);
    assert_approx(dub_out_l[7], 0.15, 1.0e-5);

    params.reverse = false;
    engine.set_params(params)?;
    engine.schedule_mode(LooperTransportMode::Playing, 40);
    engine.process_stereo_block(&zeros[0..8], &zeros[0..8], &mut rec_out_l, &mut rec_out_r)?;
    assert_approx(rec_out_l[0], 0.15, 1.0e-5);
    assert_approx(rec_out_l[7], 0.9, 1.0e-5);
    for i in 1..7 {
        assert_approx(rec_out_l[i], rec_l[i], 1.0e-5);
    }
    Ok(())
}

#[test]
fn suite_seam_math_and_crossfade_telemetry_lifecycle() -> Result<(), LooperDspError> {
    assert_eq!(compute_seam_span(0, 64), 0);
    assert_eq!(compute_seam_span(64, 0), 0);
    assert_eq!(compute_seam_span(128, 32), 32);
    assert_eq!(compute_seam_span(16, 64), 16);

    assert_approx(seam_blend_sample(-1.0, 1.0, 0, 16), 1.0, 1.0e-7);
    assert_approx(seam_blend_sample(-1.0, 1.0, 16, 0), 1.0, 1.0e-7);
    assert_approx(seam_blend_sample(-1.0, 1.0, 2, 3), 0.0, 1.0e-6);

    let s1 = seam_blend_sample(0.0, 1.0, 3, 3);
    let s2 = seam_blend_sample(0.0, 1.0, 2, 3);
    let s3 = seam_blend_sample(0.0, 1.0, 1, 3);
    assert!(s1 > 0.0 && s1 < s2 && s2 < s3 && s3 < 1.0);

    let mut engine = make_engine(256, wet_only_params(16, 1.0))?;
    let mut ramp = [0.0_f32; 64];
    for i in 0..64 {
        ramp[i] = -0.8 + 1.6 * (i as f32) / 63.0;
    }
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    engine.schedule_mode(LooperTransportMode::Recording, 0);
    let t_rec = engine.process_stereo_block(&ramp, &ramp, &mut out_l, &mut out_r)?;
    assert!(!t_rec.seam_fade_active);

    engine.schedule_mode(LooperTransportMode::Playing, 64);
    let t_mid = engine.process_stereo_block(&[0.0_f32; 8], &[0.0_f32; 8], &mut out_l[0..8], &mut out_r[0..8])?;
    assert!(t_mid.seam_fade_active);

    let t_end = engine.process_stereo_block(&[0.0_f32; 8], &[0.0_f32; 8], &mut out_l[8..16], &mut out_r[8..16])?;
    assert!(!t_end.seam_fade_active);

    let t_wrap = engine.process_stereo_block(&[0.0_f32; 48], &[0.0_f32; 48], &mut out_l[16..64], &mut out_r[16..64])?;
    assert!(t_wrap.seam_fade_active);
    assert_eq!(t_wrap.playhead_frame, 0);

    let mut max_step = 0.0_f32;
    for w in out_l.windows(2) {
        let diff = (w[1] - w[0]).abs();
        if diff > max_step {
            max_step = diff;
        }
    }
    assert!(max_step <= 0.15, "max_step={max_step}");
    Ok(())
}

#[test]
fn suite_sanitize_helpers_non_finite_denormal_and_ceiling_clamp() -> Result<(), LooperDspError> {
    let mut count = 0_u64;
    assert_eq!(sanitize_sample(f32::NAN, &mut count), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY, &mut count), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY, &mut count), 0.0);
    assert_eq!(sanitize_sample(LOOPER_DENORMAL_EPS * 0.5, &mut count), 0.0);
    assert_eq!(sanitize_sample(-LOOPER_DENORMAL_EPS * 0.5, &mut count), 0.0);
    assert_eq!(count, 5);

    assert_eq!(sanitize_sample(0.0, &mut count), 0.0);
    assert_eq!(sanitize_sample(LOOPER_DENORMAL_EPS, &mut count), LOOPER_DENORMAL_EPS);
    assert_eq!(sanitize_sample(-LOOPER_DENORMAL_EPS, &mut count), -LOOPER_DENORMAL_EPS);
    assert_eq!(count, 5);

    assert_eq!(sanitize_gain(f32::NAN, 0.25), 0.25);
    assert_eq!(sanitize_gain(f32::INFINITY, 0.25), 0.25);
    assert_eq!(sanitize_gain(1.0e-30, 0.25), 0.25);
    assert_eq!(sanitize_gain(0.75, 0.25), 0.75);

    assert_eq!(clamp_safety_ceiling(1.5, 0.8), 0.8);
    assert_eq!(clamp_safety_ceiling(-1.5, 0.8), -0.8);
    assert_eq!(clamp_safety_ceiling(2.0, -0.5), 1.0);
    assert_eq!(clamp_safety_ceiling(-2.0, f32::NAN), -1.0);
    assert_eq!(clamp_safety_ceiling(2.0, f32::INFINITY), 1.0);
    assert_eq!(clamp_safety_ceiling(0.5, 0.0), 0.0);

    let params = LooperParams {
        feedback: 1.0,
        dry_mix: f32::NAN,
        wet_mix: 1.0,
        reverse: false,
        safety_ceiling: f32::NEG_INFINITY,
        crossfade_samples: 0,
    };
    let mut engine = make_engine(128, params)?;
    let huge = [f32::MAX; 4];
    let neg_huge = [-f32::MAX; 4];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];

    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&huge, &neg_huge, &mut out_l, &mut out_r)?;
    engine.schedule_mode(LooperTransportMode::Overdubbing, 4);
    let tel = engine.process_stereo_block(&huge, &neg_huge, &mut out_l, &mut out_r)?;
    assert_eq!(tel.sanitized_count, 8);
    for (&l, &r) in out_l.iter().zip(out_r.iter()) {
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
    }

    let clamp_params = LooperParams {
        feedback: 0.0,
        dry_mix: 3.0,
        wet_mix: f32::INFINITY,
        reverse: false,
        safety_ceiling: 0.42,
        crossfade_samples: 0,
    };
    engine.set_params(clamp_params)?;
    let t_clamp = engine.process_stereo_block(
        &[1.0, -1.0, f32::NAN, f32::INFINITY],
        &[-1.0, 1.0, f32::NEG_INFINITY, 1.0e-30],
        &mut out_l,
        &mut out_r,
    )?;
    assert_approx(out_l[0], 0.42, 1.0e-6);
    assert_approx(out_r[0], -0.42, 1.0e-6);
    assert_approx(out_l[1], -0.42, 1.0e-6);
    assert_approx(out_r[1], 0.42, 1.0e-6);
    assert_eq!(out_l[2], 0.0);
    assert_eq!(out_r[2], 0.0);
    assert_eq!(out_l[3], 0.0);
    assert_eq!(out_r[3], 0.0);
    assert_approx(t_clamp.peak_out_linear, 0.42, 1.0e-6);
    Ok(())
}

#[test]
fn suite_recording_capacity_auto_wrap_and_clear_loop() -> Result<(), LooperDspError> {
    let mut engine = make_engine(16, wet_only_params(4, 1.0))?;
    let in_l = [0.3_f32; 20];
    let in_r = [-0.3_f32; 20];
    let mut out_l = [0.0_f32; 20];
    let mut out_r = [0.0_f32; 20];

    engine.schedule_mode(LooperTransportMode::Recording, 0);
    let tel = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(tel.mode, LooperTransportMode::Playing);
    assert_eq!(tel.loop_length_frames, 16);
    assert_eq!(tel.playhead_frame, 4);
    assert!(!tel.seam_fade_active);
    assert!(out_l[19].abs() > 0.0);

    engine.clear_loop();
    let cleared = engine.telemetry();
    assert_eq!(cleared.mode, LooperTransportMode::Idle);
    assert_eq!(cleared.loop_length_frames, 0);
    assert_eq!(cleared.playhead_frame, 0);
    assert_eq!(cleared.peak_out_linear, 0.0);
    assert!(!cleared.seam_fade_active);
    assert_eq!(
        {
            engine.schedule_mode(LooperTransportMode::Playing, 20);
            engine.process_stereo_block(&[0.0_f32; 1], &[0.0_f32; 1], &mut out_l[0..1], &mut out_r[0..1])
        },
        Err(LooperDspError::EmptyLoopBuffer)
    );
    Ok(())
}
