use super::{
    AlsaMmapError, AlsaMmapRingConfig, AlsaMmapRingSpec, ChannelAreaBinding, MmapAccessMode,
    RingState, StreamDirection, XrunPolicy, advance_ptr, compute_recommended_boundary,
    modular_distance,
};

fn build_playback_ring(buffer_size: u64, period_size: u64, boundary: u64) -> AlsaMmapRingSpec {
    let config = AlsaMmapRingConfig {
        direction: StreamDirection::Playback,
        access_mode: MmapAccessMode::Interleaved,
        channels: 2,
        buffer_size,
        period_size,
        boundary,
        start_threshold: period_size,
        stop_threshold: buffer_size,
        silence_threshold: 0,
        silence_size: 0,
        xrun_policy: XrunPolicy::ReportAndHalt,
    };
    let result = AlsaMmapRingSpec::new(config);
    assert!(result.is_ok());
    let mut ring = match result {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty());
            loop {}
        }
    };
    assert!(ring.prepare().is_ok());
    ring
}

#[test]
fn config_validation_rejects_bad_parameters_with_chinese_errors() {
    let bad_buf = AlsaMmapRingConfig::default_playback(2, 0, 0);
    assert!(matches!(
        bad_buf,
        Err(AlsaMmapError::InvalidBufferSize { .. })
    ));
    if let Err(err) = bad_buf {
        assert!(err.to_string().contains("环形缓冲区大小无效"));
    }

    let bad_boundary = AlsaMmapRingConfig {
        direction: StreamDirection::Playback,
        access_mode: MmapAccessMode::Interleaved,
        channels: 2,
        buffer_size: 1024,
        period_size: 256,
        boundary: 2049,
        start_threshold: 256,
        stop_threshold: 1024,
        silence_threshold: 0,
        silence_size: 0,
        xrun_policy: XrunPolicy::ReportAndHalt,
    };
    let err = bad_boundary.validate();
    assert!(matches!(err, Err(AlsaMmapError::InvalidBoundary { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("指针回绕边界无效"));
    }

    let bad_ch = AlsaMmapRingConfig::default_capture(0, 1024, 256);
    assert!(matches!(
        bad_ch,
        Err(AlsaMmapError::InvalidChannelCount { .. })
    ));
    if let Err(e) = bad_ch {
        assert!(e.to_string().contains("声道数无效"));
    }
}

#[test]
fn recommended_boundary_is_exact_multiple_of_buffer_size() {
    let boundary = compute_recommended_boundary(256, 10_000);
    assert_eq!(boundary, Ok(9_984));
    if let Ok(b) = boundary {
        assert_eq!(b % 256, 0);
        assert!(b >= 512);
    }
}

#[test]
fn modular_distance_and_advance_ptr_handle_boundary_wrap() {
    let boundary = 4096;
    assert_eq!(modular_distance(3900, 100, boundary), 296);
    assert_eq!(modular_distance(100, 350, boundary), 250);
    assert_eq!(advance_ptr(4000, 200, boundary), Ok((104, true)));
    assert_eq!(advance_ptr(100, 200, boundary), Ok((300, false)));
}

#[test]
fn mmap_begin_splits_transfer_across_buffer_wrap_and_commits() {
    let mut ring = build_playback_ring(1024, 256, 4096);

    let first_plan = ring.mmap_begin(900);
    assert!(first_plan.is_ok());
    if let Ok(plan) = first_plan {
        assert_eq!(plan.first.offset_frames, 0);
        assert_eq!(plan.first.frames, 900);
        assert!(plan.second.is_none());
    }
    let receipt = ring.mmap_commit(900);
    assert!(receipt.is_ok());
    if let Ok(r) = receipt {
        assert_eq!(r.appl_ptr_after, 900);
        assert!(r.auto_started);
        assert_eq!(ring.state(), RingState::Running);
    }

    let snap = ring.avail_update(512);
    assert!(snap.is_ok());
    if let Ok(s) = snap {
        assert_eq!(s.avail_frames, 636);
        assert_eq!(s.delay_frames, 388);
    }

    let split_plan = ring.mmap_begin(300);
    assert!(split_plan.is_ok());
    if let Ok(plan) = split_plan {
        assert_eq!(plan.first.offset_frames, 900);
        assert_eq!(plan.first.frames, 124);
        assert!(!plan.first.wrapped_segment);
        let second = plan.second;
        assert!(second.is_some());
        if let Some(seg) = second {
            assert_eq!(seg.offset_frames, 0);
            assert_eq!(seg.frames, 176);
            assert!(seg.wrapped_segment);
        }
    }
    assert!(ring.mmap_commit(300).is_ok());
    assert_eq!(ring.appl_ptr(), 1200);
    assert_eq!(ring.metrics().split_transfer_count, 1);
}

#[test]
fn pointer_wrap_across_full_boundary_tracks_wrap_counts() {
    let mut ring = build_playback_ring(1024, 256, 2048);

    assert!(ring.mmap_begin(1024).is_ok());
    assert!(ring.mmap_commit(1024).is_ok());
    assert_eq!(ring.state(), RingState::Running);

    assert!(ring.avail_update(1024).is_ok());
    assert!(ring.mmap_begin(1024).is_ok());
    let commit = ring.mmap_commit(1024);
    assert!(commit.is_ok());
    if let Ok(c) = commit {
        assert_eq!(c.appl_ptr_after, 0);
        assert!(c.appl_wrapped);
    }
    assert_eq!(ring.metrics().appl_wrap_count, 1);

    assert!(ring.avail_update(1900).is_ok());
    assert!(ring.mmap_begin(512).is_ok());
    assert!(ring.mmap_commit(512).is_ok());
    let wrap_snap = ring.avail_update(100);
    assert!(wrap_snap.is_ok());
    if let Ok(s) = wrap_snap {
        assert!(s.hw_wrapped);
        assert_eq!(s.delay_frames, 412);
    }
    assert_eq!(ring.metrics().hw_wrap_count, 1);
}

#[test]
fn xrun_detection_halts_and_recovers_or_auto_recovers() {
    let mut ring = build_playback_ring(1024, 256, 4096);
    assert!(ring.mmap_begin(512).is_ok());
    assert!(ring.mmap_commit(512).is_ok());
    assert_eq!(ring.state(), RingState::Running);

    let err = ring.avail_update(700);
    assert!(matches!(err, Err(AlsaMmapError::XrunOccurred { .. })));
    assert_eq!(ring.state(), RingState::Xrun);
    assert!(ring.recover_xrun().is_ok());
    assert_eq!(ring.state(), RingState::Prepared);
    assert_eq!(ring.metrics().xrun_count, 1);
    assert_eq!(ring.metrics().recovery_count, 1);

    let auto_cfg = AlsaMmapRingConfig {
        direction: StreamDirection::Capture,
        access_mode: MmapAccessMode::NonInterleaved,
        channels: 2,
        buffer_size: 1024,
        period_size: 256,
        boundary: 4096,
        start_threshold: 1,
        stop_threshold: 1024,
        silence_threshold: 0,
        silence_size: 0,
        xrun_policy: XrunPolicy::AutoRecoverSilence,
    };
    let mut cap = match AlsaMmapRingSpec::new(auto_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(cap.prepare().is_ok());
    assert!(cap.start().is_ok());
    let snap = cap.avail_update(1024);
    assert!(snap.is_ok());
    if let Ok(s) = snap {
        assert!(s.xrun_detected);
        assert_eq!(s.state, RingState::Prepared);
    }
    assert_eq!(cap.metrics().recovery_count, 1);
}

#[test]
fn channel_area_binding_and_fingerprint_are_deterministic() {
    let mut ring = build_playback_ring(1024, 256, 4096);
    let fp_before = ring.audit_fingerprint();

    assert!(
        ring.bind_channel_area(ChannelAreaBinding {
            channel_index: 0,
            byte_offset: 0,
            byte_step: 8,
            sample_width_bytes: 4,
        })
        .is_ok()
    );
    let dup = ring.bind_channel_area(ChannelAreaBinding {
        channel_index: 0,
        byte_offset: 4,
        byte_step: 8,
        sample_width_bytes: 4,
    });
    assert!(matches!(
        dup,
        Err(AlsaMmapError::DuplicateChannelBinding { channel_index: 0 })
    ));

    let oob = ring.bind_channel_area(ChannelAreaBinding {
        channel_index: 2,
        byte_offset: 0,
        byte_step: 8,
        sample_width_bytes: 4,
    });
    assert!(matches!(
        oob,
        Err(AlsaMmapError::InvalidChannelIndex { .. })
    ));

    assert_ne!(ring.audit_fingerprint(), fp_before);
}

#[test]
fn mmap_transaction_guards_prevent_double_begin_and_oversized_commit() {
    let mut ring = build_playback_ring(1024, 256, 4096);
    assert!(matches!(
        ring.mmap_commit(64),
        Err(AlsaMmapError::MmapBeginNotActive)
    ));
    assert!(ring.mmap_begin(256).is_ok());
    assert!(matches!(
        ring.mmap_begin(64),
        Err(AlsaMmapError::MmapBeginAlreadyActive {
            pending_frames: 256
        })
    ));
    assert!(matches!(
        ring.mmap_commit(300),
        Err(AlsaMmapError::CommitSizeMismatch {
            expected: 256,
            actual: 300
        })
    ));
    let partial = ring.mmap_commit(128);
    assert!(partial.is_ok());
    assert_eq!(ring.appl_ptr(), 128);
    assert!(!ring.has_pending_begin());
}

#[test]
fn pause_resume_drain_and_drop_transitions_behave_correctly() {
    let mut ring = build_playback_ring(1024, 256, 4096);
    assert!(ring.start().is_ok());
    assert!(ring.pause(true).is_ok());
    assert_eq!(ring.state(), RingState::Paused);
    assert!(ring.pause(false).is_ok());
    assert_eq!(ring.state(), RingState::Running);
    assert!(ring.drain().is_ok());
    assert_eq!(ring.state(), RingState::Draining);
    assert!(ring.drop_stream().is_ok());
    assert_eq!(ring.state(), RingState::Setup);
    assert_eq!(ring.hw_ptr(), 0);
    assert_eq!(ring.appl_ptr(), 0);
}
