use super::*;

fn base_tempo() -> TempoGridSpec {
    TempoGridSpec {
        sample_rate_hz: 48000,
        tempo_bpm: 120.0,
        ppq: 960,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        bar_offset_ticks: 0,
    }
}

fn base_ring_config(capacity_frames: u64, channels: u16) -> RetrospectiveRingConfig {
    RetrospectiveRingConfig {
        capacity_frames,
        channels,
        sample_rate_hz: 48000,
        overflow_policy: RingOverflowPolicy::OverwriteOldest,
        truncation_policy: LoopTruncationPolicy::KeepLatestFullWindow,
        pre_roll_frames: 16,
        tail_pad_frames: 16,
        fade_in_ms: 0.0,
        fade_out_ms: 0.0,
        loop_cycle_frames: Some(128),
        silence_threshold_dbfs: -40.0,
    }
}

fn make_ramp_stereo(frames: usize, start_val: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let v = start_val + i as f32 * 0.001_f32;
        out.push(v);
        out.push(-v);
    }
    out
}

#[test]
fn schema_version_and_zh_labels_are_populated() {
    assert_eq!(
        spec_schema_version(),
        "timeline_capture_retrospective_audio_ring_buffer_spec_v1"
    );
    assert!(!beat_align_mode_label_zh(BeatAlignMode::FloorBar).is_empty());
    assert!(!truncation_policy_label_zh(LoopTruncationPolicy::KeepLatestLoopCycle).is_empty());
    assert!(!overflow_policy_label_zh(RingOverflowPolicy::OverwriteOldest).is_empty());
    assert!(!capture_state_label_zh(CaptureCommitState::Committed).is_empty());
    assert!(default_ring_capacity_frames() > 0);
    assert_eq!(default_ppq(), 960);
    assert!(default_fade_ms() > 0.0);
}

#[test]
fn ring_buffer_wrap_overwrite_preserves_latest_order() -> Result<(), RetrospectiveCaptureError> {
    let mut ring = AudioRingBuffer::new(base_ring_config(64, 2))?;
    let first = make_ramp_stereo(48, 0.1);
    let second = make_ramp_stereo(48, 0.5);
    let s1 = ring.push_interleaved(&first)?;
    assert_eq!(s1.accepted_frames, 48);
    assert_eq!(s1.dropped_frames, 0);
    let s2 = ring.push_interleaved(&second)?;
    assert_eq!(s2.accepted_frames, 48);
    assert_eq!(s2.dropped_frames, 32);
    assert_eq!(ring.retained_span(), (32, 96));
    assert_eq!(ring.retained_frames(), 64);
    assert!(ring.wrap_count() >= 1);

    let read = ring.read_frame_range(32, 96)?;
    assert_eq!(read.len(), 64 * 2);
    assert!((read[0] - 0.132_f32).abs() < 1e-5_f32);
    assert!((read[read.len() - 2] - 0.547_f32).abs() < 1e-5_f32);
    Ok(())
}

#[test]
fn ring_buffer_drop_incoming_policy_retains_oldest() -> Result<(), RetrospectiveCaptureError> {
    let mut cfg = base_ring_config(64, 1);
    cfg.overflow_policy = RingOverflowPolicy::DropIncoming;
    let mut ring = AudioRingBuffer::new(cfg)?;
    let data: Vec<f32> = (0..80).map(|i| i as f32 * 0.01_f32).collect();
    let summary = ring.push_interleaved(&data)?;
    assert_eq!(summary.accepted_frames, 64);
    assert_eq!(summary.dropped_frames, 16);
    assert_eq!(ring.retained_span(), (0, 64));
    let out = ring.read_frame_range(0, 64)?;
    assert_eq!(out.len(), 64);
    assert!((out[0] - 0.0_f32).abs() < 1e-6_f32);
    assert!((out[63] - 0.63_f32).abs() < 1e-6_f32);
    Ok(())
}

#[test]
fn ring_buffer_rejects_invalid_inputs_with_zh_errors() -> Result<(), RetrospectiveCaptureError> {
    let mut ring = AudioRingBuffer::new(base_ring_config(64, 2))?;
    let mismatch = ring.push_interleaved(&[0.1_f32, 0.2_f32, 0.3_f32]);
    assert!(matches!(
        mismatch,
        Err(RetrospectiveCaptureError::FrameLengthChannelMismatch)
    ));
    if let Err(err) = mismatch {
        assert!(err.to_string().contains("声道数"));
    }

    let nan_res = ring.push_interleaved(&[f32::NAN, 0.0_f32]);
    assert!(matches!(
        nan_res,
        Err(RetrospectiveCaptureError::NonFiniteSampleDetected)
    ));

    let empty_read = ring.read_frame_range(0, 10);
    assert!(matches!(
        empty_read,
        Err(RetrospectiveCaptureError::EmptyRingBuffer)
    ));
    Ok(())
}

#[test]
fn beat_alignment_snaps_to_bar_and_beat_boundaries() -> Result<(), RetrospectiveCaptureError> {
    let tempo = base_tempo();
    let bar_frames = 48000_u64 * 2;
    let beat_frames = 48000_u64 / 2;

    assert_eq!(
        tempo.align_frame(bar_frames + 1000, BeatAlignMode::FloorBar, 4)?,
        bar_frames
    );
    assert_eq!(
        tempo.align_frame(bar_frames + 1000, BeatAlignMode::CeilBar, 4)?,
        bar_frames * 2
    );
    assert_eq!(
        tempo.align_frame(beat_frames + 200, BeatAlignMode::FloorBeat, 4)?,
        beat_frames
    );
    assert_eq!(
        tempo.align_frame(beat_frames + 200, BeatAlignMode::CeilBeat, 4)?,
        beat_frames * 2
    );
    assert_eq!(tempo.align_frame(12345, BeatAlignMode::Off, 4)?, 12345);
    Ok(())
}

#[test]
fn silence_boundary_truncation_trims_leading_and_trailing_silence()
-> Result<(), RetrospectiveCaptureError> {
    let mut cfg = base_ring_config(256, 1);
    cfg.truncation_policy = LoopTruncationPolicy::KeepUntilSilenceBoundary;
    cfg.silence_threshold_dbfs = -40.0;
    let mut ring = AudioRingBuffer::new(cfg)?;
    let mut samples = vec![0.0_f32; 200];
    for sample in samples.iter_mut().take(150).skip(50) {
        *sample = 0.5_f32;
    }
    ring.push_interleaved(&samples)?;
    let req = CaptureTruncateRequest {
        requested_start_frame: None,
        requested_end_frame: None,
        beat_align_mode: BeatAlignMode::Off,
        subdivision_per_beat: 4,
        override_policy: None,
    };
    let plan = ring.compute_truncated_window(&req, &base_tempo())?;
    assert_eq!(plan.raw_start_frame, 50);
    assert_eq!(plan.raw_end_frame, 150);
    assert_eq!(plan.aligned_start_frame, 50);
    assert_eq!(plan.aligned_end_frame, 150);
    assert!(plan.peak_dbfs > -7.0 && plan.peak_dbfs < -5.0);
    Ok(())
}

#[test]
fn loop_cycle_truncation_keeps_latest_cycle_with_fades() -> Result<(), RetrospectiveCaptureError> {
    let mut cfg = base_ring_config(512, 2);
    cfg.truncation_policy = LoopTruncationPolicy::KeepLatestLoopCycle;
    cfg.loop_cycle_frames = Some(128);
    cfg.fade_in_ms = 1.0;
    cfg.fade_out_ms = 1.0;
    let mut ring = AudioRingBuffer::new(cfg)?;
    ring.push_interleaved(&make_ramp_stereo(400, 0.2))?;

    let req = CaptureTruncateRequest {
        requested_start_frame: None,
        requested_end_frame: None,
        beat_align_mode: BeatAlignMode::Off,
        subdivision_per_beat: 4,
        override_policy: None,
    };
    let plan = ring.compute_truncated_window(&req, &base_tempo())?;
    assert_eq!(plan.aligned_start_frame, 272);
    assert_eq!(plan.aligned_end_frame, 400);
    assert_eq!(plan.fade_in_frames, 48);
    assert_eq!(plan.fade_out_frames, 48);
    assert!(!plan.clipped_to_retained_bounds);
    Ok(())
}

#[test]
fn registry_commit_undo_redo_and_snapshot_audit() -> Result<(), RetrospectiveCaptureError> {
    let mut registry = RetrospectiveCaptureRegistry::new(RetrospectiveSessionId(7));
    let track_id = RetrospectiveTrackId(42);
    let mut cfg = base_ring_config(256, 2);
    cfg.fade_in_ms = 0.5;
    cfg.fade_out_ms = 0.5;
    registry.register_track(track_id, cfg)?;
    assert_eq!(registry.track_state(track_id)?, CaptureCommitState::Idle);

    registry.push_audio(track_id, &make_ramp_stereo(200, 0.1))?;
    assert_eq!(
        registry.track_state(track_id)?,
        CaptureCommitState::Capturing
    );

    let req = CaptureTruncateRequest {
        requested_start_frame: Some(32),
        requested_end_frame: Some(160),
        beat_align_mode: BeatAlignMode::Off,
        subdivision_per_beat: 4,
        override_policy: None,
    };
    let manifest = registry.commit_capture(track_id, &req, &base_tempo())?;
    assert_eq!(manifest.state, CaptureCommitState::Committed);
    assert_eq!(manifest.sample_count, 128 * 2);
    assert_eq!(
        registry.track_state(track_id)?,
        CaptureCommitState::Committed
    );
    let audio_before_undo = registry.take_audio_samples(manifest.take_id)?.to_vec();
    assert!((audio_before_undo[0]).abs() < 1e-6_f32);
    assert!((audio_before_undo[audio_before_undo.len() - 1]).abs() < 1e-6_f32);

    let undone = registry.undo_last_commit()?;
    assert_eq!(undone.state, CaptureCommitState::RolledBack);
    assert_eq!(
        registry.track_state(track_id)?,
        CaptureCommitState::Capturing
    );
    assert!(matches!(
        registry.take_audio_samples(manifest.take_id),
        Err(RetrospectiveCaptureError::TakeNotFound(_))
    ));

    let redone = registry.redo_last_commit()?;
    assert_eq!(redone.state, CaptureCommitState::Committed);
    assert_eq!(redone.checksum_fnv1a, manifest.checksum_fnv1a);
    let audio_after_redo = registry.take_audio_samples(manifest.take_id)?;
    assert_eq!(audio_after_redo, audio_before_undo.as_slice());

    let snapshot = registry.build_audit_snapshot();
    assert_eq!(snapshot.committed_take_count, 1);
    assert_eq!(snapshot.undo_depth, 1);
    assert_eq!(snapshot.redo_depth, 0);
    assert!(snapshot.active_tracks.contains(&track_id));
    assert_eq!(snapshot.total_retained_frames, 200);
    assert_eq!(snapshot.total_committed_samples, 128 * 2);
    Ok(())
}
