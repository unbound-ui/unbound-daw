use super::{
    CacheEvictionPolicy, DiskCacheSpecError, DiskStreamCacheConfig, LruBlockKey, LruCachePlanner,
    RingOffsetSnapshot, ThroughputAlertLevel, compute_dropout_budget, evaluate_throughput_budget,
};

#[test]
fn commercial_default_config_validates_and_computes_metrics() {
    let cfg = DiskStreamCacheConfig::commercial_default();
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(cfg.bytes_per_frame(), Ok(8));
    assert_eq!(cfg.block_bytes(), Ok(32_768));
    assert_eq!(cfg.ring_capacity_frames(), Ok(131_072));
    assert_eq!(cfg.ring_capacity_bytes(), Ok(1_048_576));
    assert!(cfg.should_trigger_prefetch(8));
    assert!(!cfg.should_trigger_prefetch(9));
    assert!(cfg.should_stop_prefetch(24));
    assert!(!cfg.should_stop_prefetch(23));
}

#[test]
fn rejects_invalid_config_with_chinese_errors() {
    let mut cfg = DiskStreamCacheConfig::commercial_default();
    cfg.block_frames = 3_000;
    let err = cfg.validate();
    assert!(matches!(
        err,
        Err(DiskCacheSpecError::InvalidBlockFrames { value: 3_000 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("缓存块帧数"));
    }

    let mut wm = DiskStreamCacheConfig::commercial_default();
    wm.low_watermark_blocks = 24;
    wm.high_watermark_blocks = 8;
    assert!(matches!(
        wm.validate(),
        Err(DiskCacheSpecError::InvalidWatermarkRange { .. })
    ));

    let mut sr = DiskStreamCacheConfig::commercial_default();
    sr.sample_rate_hz = 22_050;
    assert!(matches!(
        sr.validate(),
        Err(DiskCacheSpecError::InvalidSampleRate { value: 22_050 })
    ));
}

#[test]
fn validates_concurrent_ring_offsets_and_read_windows() {
    let snapshot = RingOffsetSnapshot {
        read_frame: 100_000,
        write_frame: 132_768,
        total_frames: 1_000_000,
        capacity_frames: 65_536,
    };
    let health = snapshot.validate_concurrent_offsets();
    assert!(health.is_ok());
    if let Ok(h) = health {
        assert_eq!(h.buffered_frames, 32_768);
        assert_eq!(h.free_frames, 32_768);
        assert_eq!(h.occupancy_percent, 50);
    }
    assert_eq!(snapshot.validate_read_window(100_000, 4_096), Ok(()));
    assert!(matches!(
        snapshot.validate_read_window(130_000, 4_096),
        Err(DiskCacheSpecError::ReaderOvertookWriter { .. })
    ));

    let lapped = RingOffsetSnapshot {
        read_frame: 0,
        write_frame: 70_000,
        total_frames: 1_000_000,
        capacity_frames: 65_536,
    };
    assert!(matches!(
        lapped.validate_concurrent_offsets(),
        Err(DiskCacheSpecError::WriterLappedReader { .. })
    ));
}

#[test]
fn throughput_budget_alerts_escalate_properly() {
    let mut cfg = DiskStreamCacheConfig::commercial_default();
    cfg.disk_bandwidth_bps = 10_000_000;
    cfg.seek_overhead_us = 100;

    let ok_report = evaluate_throughput_budget(&cfg, 8, 16);
    assert!(ok_report.is_ok());
    if let Ok(r) = ok_report {
        assert_eq!(r.alert_level, ThroughputAlertLevel::Healthy);
    }

    let warn_report = evaluate_throughput_budget(&cfg, 19, 16);
    assert!(warn_report.is_ok());
    if let Ok(r) = warn_report {
        assert_eq!(r.alert_level, ThroughputAlertLevel::Warning);
    }

    let crit_report = evaluate_throughput_budget(&cfg, 22, 16);
    assert!(crit_report.is_ok());
    if let Ok(r) = crit_report {
        assert_eq!(r.alert_level, ThroughputAlertLevel::Critical);
    }

    let risk_report = evaluate_throughput_budget(&cfg, 32, 4);
    assert!(risk_report.is_ok());
    if let Ok(r) = risk_report {
        assert_eq!(r.alert_level, ThroughputAlertLevel::DropoutRisk);
    }
}

#[test]
fn lru_planner_evicts_oldest_unpinned_and_protects_pinned() {
    let planner_res = LruCachePlanner::new(262_144, CacheEvictionPolicy::LruWithReadAheadPin);
    assert!(planner_res.is_ok());
    if let Ok(mut planner) = planner_res {
        let k1 = LruBlockKey {
            track_id: 1,
            block_index: 0,
        };
        let k2 = LruBlockKey {
            track_id: 1,
            block_index: 1,
        };
        let k3 = LruBlockKey {
            track_id: 2,
            block_index: 0,
        };
        assert!(planner.insert_block(k1, 131_072, true).is_ok());
        assert!(planner.insert_block(k2, 131_072, false).is_ok());
        let outcome = planner.insert_block(k3, 131_072, false);
        assert!(outcome.is_ok());
        if let Ok(out) = outcome {
            assert_eq!(out.evicted, vec![k2]);
            assert_eq!(out.reclaimed_bytes, 131_072);
            assert_eq!(out.remaining_bytes, 262_144);
        }
        assert!(planner.contains(k1));
        assert!(!planner.contains(k2));
        assert!(planner.contains(k3));
        assert!(planner.set_pinned(k3, true).is_ok());
        let k4 = LruBlockKey {
            track_id: 3,
            block_index: 0,
        };
        assert!(matches!(
            planner.insert_block(k4, 131_072, false),
            Err(DiskCacheSpecError::PinnedBlockCannotEvict { .. })
        ));
    }
}

#[test]
fn strict_lru_evicts_touched_order_and_computes_summary() {
    let planner_res = LruCachePlanner::new(262_144, CacheEvictionPolicy::StrictLru);
    assert!(planner_res.is_ok());
    if let Ok(mut planner) = planner_res {
        let k1 = LruBlockKey {
            track_id: 10,
            block_index: 0,
        };
        let k2 = LruBlockKey {
            track_id: 10,
            block_index: 1,
        };
        let k3 = LruBlockKey {
            track_id: 10,
            block_index: 2,
        };
        assert!(planner.insert_block(k1, 131_072, true).is_ok());
        assert!(planner.insert_block(k2, 131_072, false).is_ok());
        assert!(planner.touch(k1).is_ok());
        let ev = planner.insert_block(k3, 131_072, false);
        assert!(ev.is_ok());
        if let Ok(out) = ev {
            assert_eq!(out.evicted, vec![k2]);
        }
    }

    let cfg = DiskStreamCacheConfig::commercial_default();
    let summary = compute_dropout_budget(&cfg, 16, 12);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert!(s.is_safe_for_realtime);
        assert_eq!(s.ring_capacity_frames, 131_072);
    }
}
