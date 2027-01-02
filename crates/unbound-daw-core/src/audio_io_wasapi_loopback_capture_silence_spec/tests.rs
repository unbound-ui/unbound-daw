use super::{
    LoopbackCaptureConfig, LoopbackPacketFlags, LoopbackPacketHeader, LoopbackRegistry,
    LoopbackStreamTracker, SilenceFillAction, SilenceReason, SilenceSpecError,
};

fn sample_header(
    sequence: u64,
    frame_count: u32,
    device_position_frames: u64,
    qpc_position_hns: u64,
    flags: LoopbackPacketFlags,
) -> LoopbackPacketHeader {
    LoopbackPacketHeader {
        sequence,
        frame_count,
        device_position_frames,
        qpc_position_hns,
        flags,
    }
}

#[test]
fn config_validation_and_conversions() {
    let cfg = LoopbackCaptureConfig::standard_48khz_stereo();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.period_frames(), 480);
    assert_eq!(cfg.frames_to_hns(480), 100_000);
    assert_eq!(cfg.hns_to_frames(100_000), 480);

    let mut bad_sr = cfg.clone();
    bad_sr.sample_rate_hz = 1_000;
    assert!(matches!(
        bad_sr.validate(),
        Err(SilenceSpecError::InvalidSampleRate { value: 1_000 })
    ));

    let mut bad_ch = cfg.clone();
    bad_ch.channels = 0;
    assert!(matches!(
        bad_ch.validate(),
        Err(SilenceSpecError::InvalidChannelCount { value: 0 })
    ));

    let mut bad_buf = cfg;
    bad_buf.endpoint_buffer_frames = 100;
    assert!(matches!(
        bad_buf.validate(),
        Err(SilenceSpecError::InvalidBufferSize {
            buffer_frames: 100,
            period_frames: 480
        })
    ));
}

#[test]
fn flags_parsing_and_rejection() {
    assert!(LoopbackPacketFlags::normal().raw() == 0);
    let silent = LoopbackPacketFlags::silent();
    assert!(silent.is_silent());
    assert!(!silent.is_data_discontinuity());
    assert!(!silent.is_timestamp_error());

    let combined = silent.combine(LoopbackPacketFlags::discontinuity());
    assert!(combined.is_silent());
    assert!(combined.is_data_discontinuity());

    let unknown = LoopbackPacketFlags::from_raw(0x8);
    assert!(matches!(
        unknown,
        Err(SilenceSpecError::UnknownBufferFlags { flags: 0x8 })
    ));
}

#[test]
fn silent_packet_zero_fills_buffer() {
    let cfg = LoopbackCaptureConfig::standard_48khz_stereo();
    let mut tracker = match LoopbackStreamTracker::new("loop-main".to_owned(), cfg) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let mut buf = [0.25_f32, -0.5_f32, 0.75_f32, -1.0_f32];
    let hdr = sample_header(1, 480, 0, 1_000_000, LoopbackPacketFlags::silent());
    let outcome = tracker.ingest_packet(&hdr, Some(&mut buf));
    assert!(outcome.is_ok());
    if let Ok((action, sample)) = outcome {
        assert_eq!(
            action,
            SilenceFillAction::ZeroFillDeclaredSilent { frame_count: 480 }
        );
        assert!(!sample.requires_resync);
    }
    assert_eq!(buf, [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(tracker.stats().total_declared_silent_frames, 480);
    assert_eq!(tracker.stats().silence_ratio(), 1.0);
}

#[test]
fn normal_packet_passthrough_and_drift_detection() {
    let cfg = LoopbackCaptureConfig::standard_48khz_stereo();
    let mut tracker = match LoopbackStreamTracker::new("loop-sync".to_owned(), cfg) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let h0 = sample_header(0, 480, 1_000, 10_000_000, LoopbackPacketFlags::normal());
    let mut b0 = [0.5_f32, -0.5_f32];
    let r0 = tracker.ingest_packet(&h0, Some(&mut b0));
    assert!(r0.is_ok());
    assert_eq!(b0, [0.5, -0.5]);

    let h1 = sample_header(1, 480, 1_480, 10_100_000, LoopbackPacketFlags::normal());
    let r1 = tracker.ingest_packet(&h1, None);
    assert!(r1.is_ok());
    if let Ok((action, sample)) = r1 {
        assert_eq!(action, SilenceFillAction::PassThrough { frame_count: 480 });
        assert_eq!(sample.offset_frames, 0);
        assert!(!sample.requires_resync);
    }

    let h2 = sample_header(2, 480, 2_000, 10_200_000, LoopbackPacketFlags::normal());
    let r2 = tracker.ingest_packet(&h2, None);
    assert!(r2.is_ok());
    if let Ok((action, sample)) = r2 {
        assert_eq!(
            action,
            SilenceFillAction::HoldAndResync {
                gap_frames: 480,
                reason: SilenceReason::ClockDriftExceeded
            }
        );
        assert!(sample.requires_resync);
    }
    assert_eq!(tracker.stats().resync_count, 1);
}

#[test]
fn discontinuity_and_timestamp_error_handling() {
    let cfg = LoopbackCaptureConfig::standard_48khz_stereo();
    let mut tracker = match LoopbackStreamTracker::new("loop-err".to_owned(), cfg) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let h0 = sample_header(0, 480, 0, 5_000_000, LoopbackPacketFlags::discontinuity());
    let r0 = tracker.ingest_packet(&h0, None);
    assert!(r0.is_ok());
    if let Ok((action, sample)) = r0 {
        assert_eq!(
            action,
            SilenceFillAction::SynthesizeGapSilence {
                gap_frames: 480,
                reason: SilenceReason::DataDiscontinuity
            }
        );
        assert!(!sample.requires_resync);
    }

    let h1 = sample_header(
        1,
        480,
        480,
        5_100_000,
        LoopbackPacketFlags::timestamp_error(),
    );
    let r1 = tracker.ingest_packet(&h1, None);
    assert!(r1.is_ok());
    if let Ok((action, sample)) = r1 {
        assert_eq!(
            action,
            SilenceFillAction::HoldAndResync {
                gap_frames: 480,
                reason: SilenceReason::TimestampError
            }
        );
        assert!(sample.requires_resync);
    }
    assert_eq!(tracker.stats().discontinuity_count, 1);
    assert_eq!(tracker.stats().timestamp_error_count, 1);
}

#[test]
fn idle_gap_synthesis_and_monotonic_checks() {
    let cfg = LoopbackCaptureConfig::standard_48khz_stereo();
    let mut tracker = match LoopbackStreamTracker::new("loop-idle".to_owned(), cfg) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let h0 = sample_header(0, 480, 0, 1_000_000, LoopbackPacketFlags::normal());
    assert!(tracker.ingest_packet(&h0, None).is_ok());

    let short_gap = tracker.fill_idle_gap(1_100_000);
    assert_eq!(
        short_gap,
        Ok(SilenceFillAction::PassThrough { frame_count: 0 })
    );

    let long_gap = tracker.fill_idle_gap(1_300_000);
    assert_eq!(
        long_gap,
        Ok(SilenceFillAction::SynthesizeGapSilence {
            gap_frames: 1_440,
            reason: SilenceReason::RenderIdleNoClient
        })
    );

    let back_qpc = tracker.fill_idle_gap(1_200_000);
    assert!(matches!(
        back_qpc,
        Err(SilenceSpecError::NonMonotonicQpcTimestamp { .. })
    ));

    let back_dev = sample_header(1, 480, 0, 1_400_000, LoopbackPacketFlags::normal());
    tracker.reset_clock_anchor(100, 1_300_000);
    assert!(matches!(
        tracker.ingest_packet(&back_dev, None),
        Err(SilenceSpecError::NonMonotonicDevicePosition { .. })
    ));
}

#[test]
fn registry_lifecycle_and_summary() {
    let mut registry = LoopbackRegistry::new();
    let cfg = LoopbackCaptureConfig::standard_48khz_stereo();
    assert!(registry.register("s1".to_owned(), cfg.clone()).is_ok());
    assert!(matches!(
        registry.register("s1".to_owned(), cfg),
        Err(SilenceSpecError::DuplicateStreamId { .. })
    ));

    let h0 = sample_header(0, 480, 0, 100_000, LoopbackPacketFlags::normal());
    assert!(registry.ingest("s1", &h0, None).is_ok());

    let h1 = sample_header(1, 480, 480, 200_000, LoopbackPacketFlags::timestamp_error());
    assert!(registry.ingest("s1", &h1, None).is_ok());
    assert!(registry.flagged_for_resync().contains("s1"));

    let summary = registry.render_summary();
    assert!(summary.contains("回环流数量=1"));
    assert!(summary.contains("待重同步流=1"));

    registry.clear_resync_flag("s1");
    assert!(registry.flagged_for_resync().is_empty());

    assert_eq!(registry.stream_ids(), vec!["s1".to_owned()]);
    assert!(registry.remove("s1").is_ok());
    assert!(matches!(
        registry.remove("s1"),
        Err(SilenceSpecError::StreamNotFound { .. })
    ));
}
