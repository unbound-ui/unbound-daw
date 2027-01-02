use super::{
    ActiveNoteWindow, AftertouchEvent, ChannelThinOverride, NoteKey, NoteThinOverride,
    PolyphonicAftertouchThinFilter, PressureResolution, SameTickMergePolicy, ThinFilterConfig,
    ThinFilterError, ThinFilterMode, ThinFilterPreset, audit_result, diff_results,
    render_summary_zh, verify_snapshot_integrity,
};

fn ev7(tick: u64, ch: u8, note: u8, pressure: u8, seq: u64) -> AftertouchEvent {
    AftertouchEvent {
        tick,
        channel: ch,
        note,
        pressure: u32::from(pressure),
        resolution: PressureResolution::Midi7Bit,
        seq,
    }
}

#[test]
fn preset_configs_are_valid_and_chinese_errors() {
    let presets = [
        ThinFilterPreset::Transparent,
        ThinFilterPreset::Balanced,
        ThinFilterPreset::AggressiveBandwidth,
        ThinFilterPreset::LivePerformance,
        ThinFilterPreset::MpeHardwareSafe,
        ThinFilterPreset::RdpHighFidelity,
    ];
    for preset in presets {
        let cfg = preset.build_config();
        assert!(cfg.validate().is_ok());
        assert!(!preset.label_zh().is_empty());
        assert!(!cfg.mode.label_zh().is_empty());
        assert!(!cfg.same_tick_policy.label_zh().is_empty());
    }

    let bad_ppq = ThinFilterConfig {
        ppq: 8,
        ..ThinFilterConfig::default()
    };
    let err = bad_ppq.validate();
    assert!(matches!(err, Err(ThinFilterError::InvalidPpq { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("PPQ"));
    }

    let bad_bpm = ThinFilterConfig {
        bpm_milli: 500_000,
        ..ThinFilterConfig::default()
    };
    let err_bpm = bad_bpm.validate();
    assert!(matches!(
        err_bpm,
        Err(ThinFilterError::InvalidBpmMilli { .. })
    ));

    let bad_rate = ThinFilterConfig {
        mode: ThinFilterMode::RateLimited,
        max_events_per_beat: 0,
        ..ThinFilterConfig::default()
    };
    assert!(matches!(
        bad_rate.validate(),
        Err(ThinFilterError::InvalidRateLimit { .. })
    ));

    assert!(matches!(
        AftertouchEvent::midi7(0, 16, 60, 64, 0),
        Err(ThinFilterError::ChannelOutOfRange { channel: 16 })
    ));
    assert!(matches!(
        AftertouchEvent::midi7(0, 0, 128, 64, 0),
        Err(ThinFilterError::NoteOutOfRange { note: 128 })
    ));
    assert!(matches!(
        AftertouchEvent::new(0, 0, 60, 128, PressureResolution::Midi7Bit, 0),
        Err(ThinFilterError::PressureOutOfRange { .. })
    ));
    assert!(matches!(
        ActiveNoteWindow::new(0, 60, 100, 50),
        Err(ThinFilterError::InvalidNoteWindow { .. })
    ));
}

#[test]
fn same_tick_dedup_policies() {
    let events = vec![
        ev7(120, 0, 60, 20, 1),
        ev7(120, 0, 60, 80, 2),
        ev7(120, 0, 60, 50, 3),
        ev7(240, 0, 60, 0, 4),
    ];

    let cfg_last = ThinFilterConfig {
        dedup_same_tick: true,
        same_tick_policy: SameTickMergePolicy::KeepLast,
        min_pressure_delta: 0,
        min_tick_spacing: 0,
        ..ThinFilterConfig::default()
    };
    let filter_last = PolyphonicAftertouchThinFilter::new(cfg_last);
    assert!(filter_last.is_ok());
    if let Ok(f) = filter_last {
        let res = f.filter_stream(&events, &[]);
        assert!(res.is_ok());
        if let Ok(r) = res {
            assert_eq!(r.stats.dedup_merged_count, 2);
            assert_eq!(r.kept_events.len(), 2);
            assert_eq!(r.kept_events[0].pressure, 50);
        }
    }

    let cfg_max = ThinFilterConfig {
        dedup_same_tick: true,
        same_tick_policy: SameTickMergePolicy::KeepMax,
        min_pressure_delta: 0,
        min_tick_spacing: 0,
        ..ThinFilterConfig::default()
    };
    if let Ok(f) = PolyphonicAftertouchThinFilter::new(cfg_max)
        && let Ok(r) = f.filter_stream(&events, &[])
    {
        assert_eq!(r.kept_events[0].pressure, 80);
    }

    let cfg_avg = ThinFilterConfig {
        dedup_same_tick: true,
        same_tick_policy: SameTickMergePolicy::KeepAverage,
        min_pressure_delta: 0,
        min_tick_spacing: 0,
        ..ThinFilterConfig::default()
    };
    if let Ok(f) = PolyphonicAftertouchThinFilter::new(cfg_avg)
        && let Ok(r) = f.filter_stream(&events, &[])
    {
        assert_eq!(r.kept_events[0].pressure, 50);
    }
}

#[test]
fn delta_threshold_hysteresis_and_zero_release() {
    let events = vec![
        ev7(0, 0, 64, 10, 0),
        ev7(20, 0, 64, 12, 1),
        ev7(40, 0, 64, 14, 2),
        ev7(60, 0, 64, 18, 3),
        ev7(80, 0, 64, 19, 4),
        ev7(100, 0, 64, 0, 5),
        ev7(120, 0, 64, 5, 6),
    ];

    let cfg = ThinFilterConfig {
        mode: ThinFilterMode::DeltaThreshold,
        min_pressure_delta: 4,
        hysteresis_band: 2,
        min_tick_spacing: 0,
        max_hold_ticks: 0,
        preserve_first_last: true,
        preserve_extrema: false,
        preserve_zero: true,
        preserve_note_boundaries: false,
        ..ThinFilterConfig::default()
    };

    if let Ok(f) = PolyphonicAftertouchThinFilter::new(cfg)
        && let Ok(r) = f.filter_stream(&events, &[])
    {
        let ticks: Vec<u64> = r.kept_events.iter().map(|ev| ev.tick).collect();
        assert_eq!(ticks, vec![0, 60, 100, 120]);
        assert!(
            r.kept_events
                .iter()
                .any(|ev| ev.tick == 100 && ev.pressure == 0)
        );
    } else {
        assert!(false);
    }
}

#[test]
fn per_key_isolation_and_overrides() {
    let mut events = Vec::new();
    let mut seq = 0u64;
    for i in 0..10u64 {
        let p = u8::try_from(10 + i * 2).unwrap_or(100);
        events.push(ev7(i * 20, 0, 60, p, seq));
        seq += 1;
        events.push(ev7(i * 20, 1, 64, p, seq));
        seq += 1;
    }

    let mut cfg = ThinFilterConfig {
        mode: ThinFilterMode::DeltaThreshold,
        min_pressure_delta: 8,
        min_tick_spacing: 0,
        max_hold_ticks: 0,
        preserve_extrema: false,
        preserve_first_last: true,
        preserve_zero: true,
        preserve_note_boundaries: false,
        ..ThinFilterConfig::default()
    };

    let ov_ch1 = ChannelThinOverride {
        bypass: true,
        mode: None,
        min_pressure_delta: None,
        min_tick_spacing: None,
        rdp_tolerance: None,
        max_events_per_beat: None,
    };
    assert!(cfg.set_channel_override(1, ov_ch1).is_ok());

    let key60 = NoteKey {
        channel: 0,
        note: 60,
    };
    let ov_note = NoteThinOverride {
        bypass: false,
        min_pressure_delta: Some(4),
        min_tick_spacing: None,
        rdp_tolerance: None,
        preserve_extrema: None,
    };
    assert!(cfg.set_note_override(key60, ov_note).is_ok());

    if let Ok(f) = PolyphonicAftertouchThinFilter::new(cfg)
        && let Ok(r) = f.filter_stream(&events, &[])
    {
        let key64 = NoteKey {
            channel: 1,
            note: 64,
        };
        let m64 = r.stats.per_key_metrics.get(&key64);
        assert!(m64.is_some());
        if let Some(m) = m64 {
            assert!(m.bypassed);
            assert_eq!(m.input_count, 10);
            assert_eq!(m.output_count, 10);
        }
        let m60 = r.stats.per_key_metrics.get(&key60);
        assert!(m60.is_some());
        if let Some(m) = m60 {
            assert!(!m.bypassed);
            assert!(m.output_count < m.input_count);
            assert!(m.output_count >= 5);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn ramer_douglas_peucker_respects_tolerance_bound() {
    let mut events = Vec::new();
    for i in 0..=40u64 {
        let p = if i <= 20 { i * 5 } else { (40 - i) * 5 };
        let wobble = if i % 2 == 0 { 1 } else { 0 };
        let val = u8::try_from((p + wobble).min(127)).unwrap_or(127);
        events.push(ev7(i * 24, 0, 62, val, i));
    }

    let cfg = ThinFilterConfig {
        mode: ThinFilterMode::RamerDouglasPeucker,
        rdp_tolerance: 2,
        preserve_first_last: true,
        preserve_extrema: false,
        preserve_zero: false,
        preserve_note_boundaries: false,
        ..ThinFilterConfig::default()
    };

    if let Ok(f) = PolyphonicAftertouchThinFilter::new(cfg)
        && let Ok(r) = f.filter_stream(&events, &[])
    {
        assert!(r.stats.output_count < r.stats.input_count / 2);
        assert!(r.stats.max_linear_error <= 2);
        assert!(r.stats.compression_ratio_bps > 5000);
    } else {
        assert!(false);
    }
}

#[test]
fn hybrid_heartbeat_and_extrema_preservation() {
    let events = vec![
        ev7(0, 0, 60, 50, 0),
        ev7(100, 0, 60, 50, 1),
        ev7(240, 0, 60, 50, 2),
        ev7(300, 0, 60, 52, 3),
        ev7(360, 0, 60, 90, 4),
        ev7(420, 0, 60, 40, 5),
        ev7(500, 0, 60, 55, 6),
    ];

    let cfg = ThinFilterConfig {
        mode: ThinFilterMode::HybridDeltaAndTime,
        min_pressure_delta: 20,
        min_tick_spacing: 200,
        max_hold_ticks: 240,
        preserve_first_last: true,
        preserve_extrema: true,
        preserve_zero: true,
        preserve_note_boundaries: false,
        ..ThinFilterConfig::default()
    };

    if let Ok(f) = PolyphonicAftertouchThinFilter::new(cfg)
        && let Ok(r) = f.filter_stream(&events, &[])
    {
        let ticks: Vec<u64> = r.kept_events.iter().map(|ev| ev.tick).collect();
        assert!(ticks.contains(&0));
        assert!(ticks.contains(&240));
        assert!(ticks.contains(&360));
        assert!(ticks.contains(&420));
        assert!(ticks.contains(&500));
    } else {
        assert!(false);
    }
}

#[test]
fn rate_limiter_and_note_boundary_preservation() {
    let mut events = Vec::new();
    for i in 0..32u64 {
        let p = u8::try_from((i * 4) % 120).unwrap_or(0);
        events.push(ev7(i * 30, 0, 67, p, i));
    }
    let windows = vec![ActiveNoteWindow {
        channel: 0,
        note: 67,
        note_on_tick: 210,
        note_off_tick: 750,
    }];

    let cfg = ThinFilterConfig {
        ppq: 960,
        mode: ThinFilterMode::RateLimited,
        min_pressure_delta: 1,
        min_tick_spacing: 0,
        max_hold_ticks: 0,
        max_events_per_beat: 6,
        preserve_first_last: true,
        preserve_extrema: false,
        preserve_zero: true,
        preserve_note_boundaries: true,
        ..ThinFilterConfig::default()
    };

    if let Ok(f) = PolyphonicAftertouchThinFilter::new(cfg)
        && let Ok(r) = f.filter_stream(&events, &windows)
    {
        let ticks: Vec<u64> = r.kept_events.iter().map(|ev| ev.tick).collect();
        assert!(ticks.contains(&210));
        assert!(ticks.contains(&750));
        let beat0_count = r.kept_events.iter().filter(|ev| ev.tick < 960).count();
        assert!(beat0_count <= 6);
    } else {
        assert!(false);
    }
}

#[test]
fn snapshot_integrity_audit_diff_and_summary() {
    let events: Vec<AftertouchEvent> = (0..25u64)
        .map(|i| {
            let p = u8::try_from((i * 5).min(127)).unwrap_or(127);
            ev7(i * 40, 0, 60, p, i)
        })
        .collect();

    let transparent = PolyphonicAftertouchThinFilter::from_preset(ThinFilterPreset::Transparent);
    let aggressive =
        PolyphonicAftertouchThinFilter::from_preset(ThinFilterPreset::AggressiveBandwidth);

    let r_left = transparent.filter_stream(&events, &[]);
    let r_right = aggressive.filter_stream(&events, &[]);
    assert!(r_left.is_ok());
    assert!(r_right.is_ok());

    if let (Ok(left), Ok(right)) = (r_left, r_right) {
        let r_repeat = aggressive.filter_stream(&events, &[]);
        if let Ok(repeat) = r_repeat {
            assert_eq!(right.fingerprint, repeat.fingerprint);
        }

        let snapshot = aggressive.build_snapshot(&right);
        assert!(verify_snapshot_integrity(&snapshot).is_ok());

        let mut tampered = snapshot.clone();
        tampered.output_count = tampered.output_count.saturating_add(1);
        assert!(matches!(
            verify_snapshot_integrity(&tampered),
            Err(ThinFilterError::SnapshotChecksumMismatch { .. })
        ));

        let mut bad_schema = snapshot.clone();
        bad_schema.schema = "WRONG_SCHEMA".to_string();
        assert!(matches!(
            verify_snapshot_integrity(&bad_schema),
            Err(ThinFilterError::SnapshotSchemaMismatch { .. })
        ));

        let diff = diff_results(&left, &right);
        assert!(diff.output_count_delta <= 0);
        assert!(diff.bytes_saved_delta >= 0);

        let audit_ok = audit_result(&left, 5, 1000);
        assert!(audit_ok.passed);
        assert_eq!(audit_ok.health_score_bps, 10_000);

        let audit_fail = audit_result(&right, 0, 1);
        assert!(!audit_fail.passed);
        assert!(audit_fail.health_score_bps < 10_000);
        assert!(!audit_fail.warnings_zh.is_empty());

        let summary = render_summary_zh(&right);
        assert!(summary.contains("复音触后抽稀报告"));
        assert!(summary.contains("MIDI 1.0"));
    }
}

#[test]
fn high_resolution_conversion_and_mixed_resolution_rejection() {
    let p14 = PressureResolution::Midi7Bit.convert(127, PressureResolution::Midi14Bit);
    assert_eq!(p14, Ok(16_383));

    let ppm = PressureResolution::Midi7Bit.convert(127, PressureResolution::UmpNormPpm);
    assert_eq!(ppm, Ok(1_000_000));

    let back7 = PressureResolution::UmpNormPpm.convert(500_000, PressureResolution::Midi7Bit);
    assert_eq!(back7, Ok(64));

    let mixed = vec![
        AftertouchEvent {
            tick: 0,
            channel: 0,
            note: 60,
            pressure: 64,
            resolution: PressureResolution::Midi7Bit,
            seq: 0,
        },
        AftertouchEvent {
            tick: 100,
            channel: 0,
            note: 60,
            pressure: 8192,
            resolution: PressureResolution::Midi14Bit,
            seq: 1,
        },
    ];
    let filter = PolyphonicAftertouchThinFilter::from_preset(ThinFilterPreset::Balanced);
    assert!(matches!(
        filter.filter_stream(&mixed, &[]),
        Err(ThinFilterError::MixedResolutionForKey { .. })
    ));
}

#[test]
fn empty_stream_and_single_event_behave_cleanly() {
    let filter = PolyphonicAftertouchThinFilter::from_preset(ThinFilterPreset::Balanced);
    let empty_res = filter.filter_stream(&[], &[]);
    assert!(empty_res.is_ok());
    if let Ok(r) = empty_res {
        assert_eq!(r.stats.input_count, 0);
        assert_eq!(r.stats.output_count, 0);
        assert_eq!(r.stats.compression_ratio_bps, 0);
        assert_eq!(r.stats.estimated_midi1_bytes_saved, 0);
    }

    let single = vec![ev7(480, 2, 72, 100, 7)];
    let single_res = filter.filter_stream(&single, &[]);
    assert!(single_res.is_ok());
    if let Ok(r) = single_res {
        assert_eq!(r.stats.input_count, 1);
        assert_eq!(r.stats.output_count, 1);
        assert_eq!(r.stats.max_linear_error, 0);
    }
}
