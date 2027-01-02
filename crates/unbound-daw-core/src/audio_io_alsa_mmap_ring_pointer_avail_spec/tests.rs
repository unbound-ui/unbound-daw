use super::*;

fn playback_config(buffer_size: u64, period_size: u64, boundary: u64) -> AlsaRingConfig {
    AlsaRingConfig {
        direction: AlsaPcmDirection::Playback,
        mode: AlsaRingMode::Interleaved,
        channels: 2,
        buffer_size,
        period_size,
        boundary,
        start_threshold: period_size * 2,
        stop_threshold: buffer_size,
        avail_min: period_size,
        sample_rate_hz: 48_000,
        bytes_per_sample: 4,
    }
}

fn capture_config(buffer_size: u64, period_size: u64, boundary: u64) -> AlsaRingConfig {
    AlsaRingConfig {
        direction: AlsaPcmDirection::Capture,
        mode: AlsaRingMode::NonInterleaved,
        channels: 2,
        buffer_size,
        period_size,
        boundary,
        start_threshold: period_size,
        stop_threshold: buffer_size,
        avail_min: period_size,
        sample_rate_hz: 48_000,
        bytes_per_sample: 4,
    }
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let mut cfg = playback_config(1024, 256, 4096);
    assert!(cfg.validate().is_ok());

    cfg.boundary = 4000;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(AlsaError::InvalidBoundary(_))));
    let msg = err.map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("整数倍"));

    cfg.boundary = 4096;
    cfg.period_size = 2048;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(AlsaError::InvalidBufferGeometry(_))));
    let msg = err.map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("缓冲区几何参数无效"));
}

#[test]
fn test_pointer_wrap_and_distance_arithmetic() {
    assert_eq!(advance_pointer(4000, 200, 4096).ok(), Some((104, true)));
    assert_eq!(advance_pointer(100, 50, 4096).ok(), Some((150, false)));
    assert_eq!(pointer_distance(4000, 104, 4096).ok(), Some(200));
    assert_eq!(pointer_distance(100, 350, 4096).ok(), Some(250));
    assert_eq!(
        pointer_to_ring_offset(3072 + 128, 1024, 4096).ok(),
        Some(128)
    );
    assert_eq!(wrap_pointer(4096 + 42, 4096).ok(), Some(42));
}

#[test]
fn test_playback_avail_and_boundary_wrap() {
    assert_eq!(calc_playback_avail(0, 0, 1024, 4096).ok(), Some(1024));
    assert_eq!(calc_playback_avail(0, 256, 1024, 4096).ok(), Some(768));
    assert_eq!(calc_playback_avail(4000, 4050, 1024, 4096).ok(), Some(974));
    assert_eq!(calc_playback_avail(4000, 100, 1024, 4096).ok(), Some(828));
    assert_eq!(calc_playback_avail(120, 0, 1024, 4096).ok(), Some(1144));
}

#[test]
fn test_capture_avail_and_boundary_wrap() {
    assert_eq!(calc_capture_avail(0, 0, 4096).ok(), Some(0));
    assert_eq!(calc_capture_avail(300, 0, 4096).ok(), Some(300));
    assert_eq!(calc_capture_avail(120, 4000, 4096).ok(), Some(216));
}

#[test]
fn test_mmap_begin_commit_ring_wrap_and_auto_start() {
    let cfg = playback_config(1024, 256, 4096);
    let mut ring = match AlsaMmapRing::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(ring.prepare().is_ok());

    let b1 = match ring.mmap_begin(256) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "首次映射失败: {}", e);
            return;
        }
    };
    assert_eq!(b1.offset_frames, 0);
    assert_eq!(b1.frames, 256);
    assert!(!b1.wrapped_tail);
    assert_eq!(b1.areas.len(), 2);
    assert_eq!(b1.areas[0].step_bit, 64);
    assert_eq!(b1.areas[1].first_bit, 32);

    let c1 = match ring.mmap_commit(0, 256) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "首次提交失败: {}", e);
            return;
        }
    };
    assert!(!c1.auto_started);
    assert_eq!(c1.new_state, AlsaPcmState::Prepared);

    let b2 = match ring.mmap_begin(256) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "二次映射失败: {}", e);
            return;
        }
    };
    assert_eq!(b2.offset_frames, 256);
    let c2 = match ring.mmap_commit(256, 256) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "二次提交失败: {}", e);
            return;
        }
    };
    assert!(c2.auto_started);
    assert_eq!(c2.new_state, AlsaPcmState::Running);
    assert_eq!(ring.telemetry().auto_start_count, 1);

    let err = ring.mmap_begin(128).and_then(|_| ring.mmap_commit(999, 64));
    assert!(matches!(
        err,
        Err(AlsaError::InvalidCommitOffset {
            expected: 512,
            actual: 999
        })
    ));
    assert!(ring.abort_mapping().is_ok());

    assert!(ring.set_pointers_for_test(3840, 3968).is_ok());
    let b3 = match ring.mmap_begin(512) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "回绕映射失败: {}", e);
            return;
        }
    };
    assert_eq!(b3.offset_frames, 896);
    assert_eq!(b3.frames, 128);
    assert!(b3.wrapped_tail);
    let c3 = match ring.mmap_commit(896, 128) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "回绕提交失败: {}", e);
            return;
        }
    };
    assert!(c3.wrapped_ring);
    assert!(c3.wrapped_boundary);
    assert_eq!(c3.new_appl_ptr, 0);
    assert_eq!(ring.telemetry().ring_wraps, 1);
    assert_eq!(ring.telemetry().boundary_wraps, 1);
}

#[test]
fn test_xrun_and_recovery_and_capture_areas() {
    let cfg = playback_config(1024, 256, 4096);
    let mut ring = match AlsaMmapRing::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(ring.prepare().is_ok());
    assert!(ring.start().is_ok());
    let err = ring.advance_hw_ptr(100);
    assert!(matches!(
        err,
        Err(AlsaError::XrunDetected {
            direction: AlsaPcmDirection::Playback,
            avail_frames: 1124,
            stop_threshold: 1024
        })
    ));
    assert_eq!(ring.state(), AlsaPcmState::Xrun);
    assert!(ring.prepare().is_ok());
    assert_eq!(ring.state(), AlsaPcmState::Prepared);

    let cap_cfg = capture_config(1024, 256, 4096);
    let mut cap = match AlsaMmapRing::new(cap_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "采集初始化失败: {}", e);
            return;
        }
    };
    assert!(cap.prepare().is_ok());
    assert!(cap.set_pointers_for_test(256, 0).is_ok());
    let ready = match cap.poll_readiness() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "就绪检查失败: {}", e);
            return;
        }
    };
    assert!(ready.ready);
    assert_eq!(ready.missing_frames, 0);

    let b = match cap.mmap_begin(512) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "采集映射失败: {}", e);
            return;
        }
    };
    assert_eq!(b.frames, 256);
    assert_eq!(b.areas[0].step_bit, 32);
    assert_eq!(b.areas[1].first_bit, 0);
}

#[test]
fn test_plan_full_transfer_splits_at_ring_boundary() {
    let cfg = playback_config(1024, 256, 4096);
    let mut ring = match AlsaMmapRing::new(cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(ring.prepare().is_ok());
    assert!(ring.set_pointers_for_test(900, 900).is_ok());
    let slices = match ring.plan_full_transfer(1500) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "切片规划失败: {}", e);
            return;
        }
    };
    assert_eq!(slices, vec![(900, 124), (0, 1024), (0, 352)]);
}

#[test]
fn test_default_boundary_is_multiple() {
    let boundary = match AlsaRingConfig::default_boundary(1024) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "默认边界计算失败: {}", e);
            return;
        }
    };
    assert!(boundary.is_multiple_of(1024));
    assert!(boundary <= u64::MAX / 2);
}
