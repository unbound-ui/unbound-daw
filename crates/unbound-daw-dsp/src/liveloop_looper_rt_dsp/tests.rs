use assert_no_alloc::assert_no_alloc;

use super::{
    LOOPER_DEFAULT_CROSSFADE_SAMPLES, LOOPER_MAX_SAMPLE_RATE_HZ, LOOPER_MIN_SAMPLE_RATE_HZ,
    LiveLoopRtEngine, LooperDspError, LooperParams, LooperTransportMode,
};

fn default_params() -> LooperParams {
    LooperParams {
        feedback: 0.75,
        dry_mix: 1.0,
        wet_mix: 1.0,
        reverse: false,
        safety_ceiling: 0.98,
        crossfade_samples: LOOPER_DEFAULT_CROSSFADE_SAMPLES,
    }
}

fn new_engine(max_frames: usize, params: LooperParams) -> Result<LiveLoopRtEngine, LooperDspError> {
    LiveLoopRtEngine::with_capacity(48_000, max_frames, params)
}

#[test]
fn with_capacity_validates_sample_rate_and_capacity_bounds() -> Result<(), LooperDspError> {
    let params = default_params();
    assert!(matches!(
        LiveLoopRtEngine::with_capacity(LOOPER_MIN_SAMPLE_RATE_HZ - 1, 2048, params),
        Err(LooperDspError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        LiveLoopRtEngine::with_capacity(LOOPER_MAX_SAMPLE_RATE_HZ + 1, 2048, params),
        Err(LooperDspError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        LiveLoopRtEngine::with_capacity(48_000, params.crossfade_samples, params),
        Err(LooperDspError::InvalidCapacity { .. })
    ));
    let mut bad_feedback = params;
    bad_feedback.feedback = 1.5;
    assert!(matches!(
        LiveLoopRtEngine::with_capacity(48_000, 2048, bad_feedback),
        Err(LooperDspError::InvalidFeedback { .. })
    ));
    let engine = LiveLoopRtEngine::with_capacity(48_000, 2048, params)?;
    assert_eq!(engine.telemetry().mode, LooperTransportMode::Idle);
    assert_eq!(engine.telemetry().loop_length_frames, 0);
    Ok(())
}

#[test]
fn empty_loop_rejects_playing_overdub_and_punch_in() -> Result<(), LooperDspError> {
    for mode in [
        LooperTransportMode::Playing,
        LooperTransportMode::Overdubbing,
        LooperTransportMode::PunchInOverdub,
    ] {
        let mut engine = new_engine(1024, default_params())?;
        let in_l = [0.1_f32; 32];
        let in_r = [0.1_f32; 32];
        let mut out_l = [0.0_f32; 32];
        let mut out_r = [0.0_f32; 32];
        engine.schedule_mode(mode, 0);
        assert_eq!(
            engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
            Err(LooperDspError::EmptyLoopBuffer)
        );
    }
    Ok(())
}

#[test]
fn initial_recording_sets_exact_loop_length_frames() -> Result<(), LooperDspError> {
    let mut engine = new_engine(2048, default_params())?;
    let in_l = [0.25_f32; 300];
    let in_r = [-0.25_f32; 300];
    let mut out_l = [0.0_f32; 300];
    let mut out_r = [0.0_f32; 300];
    engine.schedule_mode(LooperTransportMode::Recording, 0);
    let t1 = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(t1.mode, LooperTransportMode::Recording);
    assert_eq!(t1.loop_length_frames, 300);

    let extra_l = [0.5_f32; 120];
    let extra_r = [-0.5_f32; 120];
    let mut out2_l = [0.0_f32; 120];
    let mut out2_r = [0.0_f32; 120];
    let t2 = engine.process_stereo_block(&extra_l, &extra_r, &mut out2_l, &mut out2_r)?;
    assert_eq!(t2.loop_length_frames, 420);
    Ok(())
}

#[test]
fn process_stereo_block_zero_heap_allocations_under_assert_no_alloc() -> Result<(), LooperDspError>
{
    let mut params = default_params();
    params.crossfade_samples = 64;
    let mut engine = new_engine(4096, params)?;
    let in_l = [0.2_f32; 256];
    let in_r = [-0.2_f32; 256];
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];

    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    engine.schedule_mode(LooperTransportMode::Overdubbing, 256);

    assert_no_alloc(|| {
        for _ in 0..1000 {
            let _ = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        }
    });
    assert!(engine.telemetry().peak_out_linear.is_finite());
    Ok(())
}

#[test]
fn sample_accurate_mid_block_trigger_switches_mode_precisely() -> Result<(), LooperDspError> {
    let mut params = default_params();
    params.crossfade_samples = 0;
    params.dry_mix = 0.0;
    params.wet_mix = 1.0;
    let mut engine = new_engine(1024, params)?;
    let in_l = [0.5_f32; 100];
    let in_r = [0.5_f32; 100];
    let mut out_l = [0.0_f32; 100];
    let mut out_r = [0.0_f32; 100];

    engine.schedule_mode(LooperTransportMode::Recording, 25);
    let tel = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(tel.mode, LooperTransportMode::Recording);
    assert_eq!(tel.loop_length_frames, 75);

    engine.schedule_mode(LooperTransportMode::Playing, 140);
    let zeros = [0.0_f32; 100];
    let tel2 = engine.process_stereo_block(&zeros, &zeros, &mut out_l, &mut out_r)?;
    assert_eq!(tel2.mode, LooperTransportMode::Playing);
    assert_eq!(tel2.loop_length_frames, 115);
    assert_eq!(tel2.playhead_frame, 60);
    Ok(())
}

#[test]
fn overdub_feedback_decay_matches_formula_without_overflow() -> Result<(), LooperDspError> {
    let mut params = default_params();
    params.feedback = 0.5;
    params.dry_mix = 0.0;
    params.wet_mix = 1.0;
    params.crossfade_samples = 0;
    params.safety_ceiling = 1.0;
    let mut engine = new_engine(256, params)?;

    let rec_l = [0.4_f32; 64];
    let rec_r = [0.4_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&rec_l, &rec_r, &mut out_l, &mut out_r)?;

    engine.schedule_mode(LooperTransportMode::Overdubbing, 64);
    let dub_l = [0.2_f32; 64];
    let dub_r = [0.2_f32; 64];
    engine.process_stereo_block(&dub_l, &dub_r, &mut out_l, &mut out_r)?;
    for &s in &out_l {
        assert!((s - 0.4).abs() < 1.0e-5);
    }

    let zeros = [0.0_f32; 64];
    engine.process_stereo_block(&zeros, &zeros, &mut out_l, &mut out_r)?;
    for &s in &out_l {
        assert!((s - 0.2).abs() < 1.0e-5);
    }
    Ok(())
}

#[test]
fn punch_in_overdub_only_modifies_triggered_region() -> Result<(), LooperDspError> {
    let mut params = default_params();
    params.feedback = 1.0;
    params.dry_mix = 0.0;
    params.wet_mix = 1.0;
    params.crossfade_samples = 0;
    params.safety_ceiling = 1.0;
    let mut engine = new_engine(256, params)?;

    let base_l = [0.2_f32; 64];
    let base_r = [0.2_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&base_l, &base_r, &mut out_l, &mut out_r)?;

    engine.schedule_mode(LooperTransportMode::Playing, 64);
    let zeros = [0.0_f32; 16];
    let mut seg_l = [0.0_f32; 16];
    let mut seg_r = [0.0_f32; 16];
    engine.process_stereo_block(&zeros, &zeros, &mut seg_l, &mut seg_r)?;

    engine.schedule_mode(LooperTransportMode::PunchInOverdub, 80);
    let punch = [0.3_f32; 16];
    engine.process_stereo_block(&punch, &punch, &mut seg_l, &mut seg_r)?;

    engine.schedule_mode(LooperTransportMode::Playing, 96);
    let zeros32 = [0.0_f32; 32];
    let mut seg32_l = [0.0_f32; 32];
    let mut seg32_r = [0.0_f32; 32];
    engine.process_stereo_block(&zeros32, &zeros32, &mut seg32_l, &mut seg32_r)?;

    let zeros64 = [0.0_f32; 64];
    engine.process_stereo_block(&zeros64, &zeros64, &mut out_l, &mut out_r)?;
    for &s in &out_l[0..16] {
        assert!((s - 0.2).abs() < 1.0e-5);
    }
    for &s in &out_l[16..32] {
        assert!((s - 0.5).abs() < 1.0e-5);
    }
    for &s in &out_l[32..64] {
        assert!((s - 0.2).abs() < 1.0e-5);
    }
    Ok(())
}

#[test]
fn reverse_playback_wraps_without_out_of_bounds() -> Result<(), LooperDspError> {
    let mut params = default_params();
    params.dry_mix = 0.0;
    params.wet_mix = 1.0;
    params.crossfade_samples = 0;
    params.safety_ceiling = 1.0;
    let mut engine = new_engine(256, params)?;

    let in_l: [f32; 8] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
    let in_r = in_l;
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];
    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;

    let mut rev_params = params;
    rev_params.reverse = true;
    engine.set_params(rev_params)?;
    engine.schedule_mode(LooperTransportMode::Playing, 8);
    let zeros = [0.0_f32; 16];
    let mut rev_out_l = [0.0_f32; 16];
    let mut rev_out_r = [0.0_f32; 16];
    engine.process_stereo_block(&zeros, &zeros, &mut rev_out_l, &mut rev_out_r)?;

    for i in 0..8 {
        assert!((rev_out_l[i] - in_l[7 - i]).abs() < 1.0e-5);
        assert!((rev_out_l[8 + i] - in_l[7 - i]).abs() < 1.0e-5);
    }
    Ok(())
}

#[test]
fn seam_crossfade_eliminates_boundary_clicks() -> Result<(), LooperDspError> {
    let mut params = default_params();
    params.dry_mix = 0.0;
    params.wet_mix = 1.0;
    params.crossfade_samples = 64;
    params.safety_ceiling = 1.0;
    let mut engine = new_engine(1024, params)?;

    let mut in_l = [0.0_f32; 256];
    let mut in_r = [0.0_f32; 256];
    for i in 0..256 {
        let v = -0.8 + (1.6 * i as f32) / 255.0;
        in_l[i] = v;
        in_r[i] = v;
    }
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];
    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;

    engine.schedule_mode(LooperTransportMode::Playing, 256);
    let zeros = [0.0_f32; 512];
    let mut play_l = [0.0_f32; 512];
    let mut play_r = [0.0_f32; 512];
    let tel = engine.process_stereo_block(&zeros, &zeros, &mut play_l, &mut play_r)?;
    assert_eq!(tel.mode, LooperTransportMode::Playing);

    let mut max_diff = 0.0_f32;
    for w in play_l.windows(2) {
        let d = (w[1] - w[0]).abs();
        if d > max_diff {
            max_diff = d;
        }
    }
    assert!(max_diff <= 0.15, "seam diff too large: {max_diff}");
    Ok(())
}

#[test]
fn non_finite_inputs_are_sanitized_and_counted() -> Result<(), LooperDspError> {
    let mut engine = new_engine(512, default_params())?;
    let in_l = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.25];
    let in_r = [0.1, f32::NAN, 0.2, f32::INFINITY];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];
    let tel = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert!(tel.sanitized_count >= 5);
    for s in out_l.iter().chain(out_r.iter()) {
        assert!(s.is_finite());
    }
    Ok(())
}

#[test]
fn denormal_inputs_are_flushed_to_zero() -> Result<(), LooperDspError> {
    let mut engine = new_engine(512, default_params())?;
    let in_l = [1.0e-30_f32; 64];
    let in_r = [-1.0e-30_f32; 64];
    let mut out_l = [1.0_f32; 64];
    let mut out_r = [1.0_f32; 64];
    let tel = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(tel.sanitized_count, 128);
    for (&l, &r) in out_l.iter().zip(out_r.iter()) {
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
    }
    Ok(())
}

#[test]
fn safety_ceiling_strictly_clamps_output() -> Result<(), LooperDspError> {
    let mut params = default_params();
    params.safety_ceiling = 0.65;
    params.dry_mix = 2.5;
    params.wet_mix = 0.0;
    let mut engine = new_engine(512, params)?;
    let in_l = [1.0_f32; 32];
    let in_r = [-1.0_f32; 32];
    let mut out_l = [0.0_f32; 32];
    let mut out_r = [0.0_f32; 32];
    let tel = engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert!(tel.peak_out_linear <= params.safety_ceiling);
    for (&l, &r) in out_l.iter().zip(out_r.iter()) {
        assert!(l.abs() <= params.safety_ceiling);
        assert!(r.abs() <= params.safety_ceiling);
    }
    Ok(())
}

#[test]
fn buffer_length_mismatch_returns_error() -> Result<(), LooperDspError> {
    let mut engine = new_engine(512, default_params())?;
    let in_l = [0.0_f32; 16];
    let in_r = [0.0_f32; 8];
    let mut out_l = [0.0_f32; 16];
    let mut out_r = [0.0_f32; 16];
    assert_eq!(
        engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(LooperDspError::BufferLengthMismatch {
            left_len: 16,
            right_len: 8,
        })
    );
    Ok(())
}

#[test]
fn clear_loop_resets_mode_and_length() -> Result<(), LooperDspError> {
    let mut engine = new_engine(512, default_params())?;
    let in_l = [0.3_f32; 64];
    let in_r = [0.3_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    engine.schedule_mode(LooperTransportMode::Recording, 0);
    engine.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(engine.telemetry().loop_length_frames, 64);

    engine.clear_loop();
    let tel = engine.telemetry();
    assert_eq!(tel.mode, LooperTransportMode::Idle);
    assert_eq!(tel.loop_length_frames, 0);
    assert_eq!(tel.playhead_frame, 0);
    assert!(!tel.seam_fade_active);
    Ok(())
}
