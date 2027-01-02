use super::*;

#[test]
fn time_signature_validation_and_ticks() {
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(TimeSignature::new(4, 128).is_err());

    let sig_44 = match TimeSignature::new(4, 4) {
        Ok(s) => s,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(sig_44.ticks_per_beat(960), 960);
    assert_eq!(sig_44.ticks_per_bar(960), 3840);

    let sig_68 = match TimeSignature::new(6, 8) {
        Ok(s) => s,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(sig_68.ticks_per_beat(960), 480);
    assert_eq!(sig_68.ticks_per_bar(960), 2880);
}

#[test]
fn smpte_ndf_roundtrip_and_format() {
    let tc = match SmpteTimecode::new(1, 23, 45, 19, 0, SmpteFrameRate::Fps25) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(tc.format_label(), "01:23:45:19");
    let frames = match tc.to_total_frames() {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let back = SmpteTimecode::from_total_frames(frames, SmpteFrameRate::Fps25);
    assert_eq!(back, tc);
}

#[test]
fn smpte_drop_frame_2997_skips_frames_0_and_1() {
    let skipped = SmpteTimecode::new(0, 1, 0, 0, 0, SmpteFrameRate::Fps29_97Df);
    assert!(matches!(
        skipped,
        Err(RulerDualSpecError::DropFrameSkippedTimecode { .. })
    ));

    let skipped_1 = SmpteTimecode::new(0, 1, 0, 1, 0, SmpteFrameRate::Fps29_97Df);
    assert!(skipped_1.is_err());

    let allowed_tenth = SmpteTimecode::new(0, 10, 0, 0, 0, SmpteFrameRate::Fps29_97Df);
    assert!(allowed_tenth.is_ok());

    let before = match SmpteTimecode::new(0, 0, 59, 29, 0, SmpteFrameRate::Fps29_97Df) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let after = match SmpteTimecode::new(0, 1, 0, 2, 0, SmpteFrameRate::Fps29_97Df) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let f_before = match before.to_total_frames() {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    let f_after = match after.to_total_frames() {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(f_before + 1, f_after);
    assert_eq!(after.format_label(), "00:01:00;02");
}

#[test]
fn smpte_drop_frame_5994_roundtrip() {
    for sample in [0_u64, 1798, 1799, 1800, 3595, 3596, 3597, 35_964, 107_892] {
        let tc = SmpteTimecode::from_total_frames(sample, SmpteFrameRate::Fps59_94Df);
        let roundtrip = match tc.to_total_frames() {
            Ok(v) => v,
            Err(e) => return assert!(false, "{e}"),
        };
        assert_eq!(roundtrip, sample);
    }
}

#[test]
fn dual_time_map_tempo_and_sig_changes() {
    let sig_44 = TimeSignature::common_four_four();
    let sig_34 = match TimeSignature::new(3, 4) {
        Ok(s) => s,
        Err(e) => return assert!(false, "{e}"),
    };
    let map = match DualTimeMap::new(
        960,
        &[
            TempoChangePoint {
                tick: 0,
                bpm_milli: 120_000,
            },
            TempoChangePoint {
                tick: 3840,
                bpm_milli: 60_000,
            },
        ],
        &[
            TimeSigChangePoint {
                bar_index: 0,
                time_sig: sig_44,
            },
            TimeSigChangePoint {
                bar_index: 2,
                time_sig: sig_34,
            },
        ],
    ) {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };

    assert!((map.tick_to_seconds(3840) - 2.0).abs() < 1e-6);
    assert!((map.tick_to_seconds(7680) - 6.0).abs() < 1e-6);
    assert_eq!(map.seconds_to_tick(2.0), 3840);
    assert_eq!(map.seconds_to_tick(6.0), 7680);

    let bar3_start = map.bar_start_tick(2);
    assert_eq!(bar3_start, 7680);
    let pos = map.tick_to_bars_beats(bar3_start + 960);
    assert_eq!(
        pos,
        BarsBeatsPosition {
            bar: 3,
            beat: 2,
            tick: 0
        }
    );
    let tick_back = match map.bars_beats_to_tick(pos) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(tick_back, bar3_start + 960);
}

#[test]
fn build_dual_ruler_plan_and_conflict_policies() {
    let map = match DualTimeMap::constant(960, 120_000, TimeSignature::common_four_four()) {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };
    let viewport = RulerViewport {
        start_sec: 0.0,
        duration_sec: 8.0,
        width_px: 960.0,
    };

    let mut spec = DualRulerLayoutSpec::default();
    spec.layout_mode = RulerLayoutMode::DualBarsPrimary;
    spec.conflict_policy = TickConflictPolicy::StaggerVertically;
    let plan = match build_dual_ruler_plan(&spec, &map, &viewport) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(plan.total_height_px, 42);
    assert!(plan.band_summaries.contains_key(&RulerBandKind::BarsBeats));
    assert!(plan.band_summaries.contains_key(&RulerBandKind::Smpte));
    assert!(!plan.ticks.is_empty());

    let mut drop_spec = spec.clone();
    drop_spec.conflict_policy = TickConflictPolicy::DropMinor;
    let drop_plan = match build_dual_ruler_plan(&drop_spec, &map, &viewport) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(drop_plan.layout_mode, RulerLayoutMode::DualBarsPrimary);
}

#[test]
fn snap_time_prefers_configured_band() {
    let map = match DualTimeMap::constant(960, 120_000, TimeSignature::common_four_four()) {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };
    let viewport = RulerViewport {
        start_sec: 0.0,
        duration_sec: 8.0,
        width_px: 960.0,
    };
    let spec = DualRulerLayoutSpec::default();
    let plan = match build_dual_ruler_plan(&spec, &map, &viewport) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };

    let snapped_bars = match snap_time_to_ruler(
        2.02,
        &plan,
        &viewport,
        12.0,
        SyncAnchorMode::DualSnapPreferredBars,
    ) {
        Ok(Some(r)) => r,
        Ok(None) => return assert!(false, "预期命中吸附点"),
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(snapped_bars.band, RulerBandKind::BarsBeats);
    assert!((snapped_bars.time_sec - 2.0).abs() < 0.01);

    let snapped_smpte =
        match snap_time_to_ruler(2.02, &plan, &viewport, 12.0, SyncAnchorMode::TimeLocked) {
            Ok(Some(r)) => r,
            Ok(None) => return assert!(false, "预期命中 SMPTE 吸附点"),
            Err(e) => return assert!(false, "{e}"),
        };
    assert_eq!(snapped_smpte.band, RulerBandKind::Smpte);
}

#[test]
fn dual_anchor_snapshot_and_error_messages_chinese() {
    let map = match DualTimeMap::constant(960, 120_000, TimeSignature::common_four_four()) {
        Ok(m) => m,
        Err(e) => return assert!(false, "{e}"),
    };
    let snap = match map.dual_anchor_at_seconds(4.0, SmpteFrameRate::Fps30, 0) {
        Ok(s) => s,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(snap.bars_beats.bar, 3);
    assert_eq!(snap.smpte.seconds, 4);

    let err = DualTimeMap::new(
        960,
        &[],
        &[TimeSigChangePoint {
            bar_index: 0,
            time_sig: TimeSignature::common_four_four(),
        }],
    );
    let msg = match err {
        Err(e) => e.to_string(),
        Ok(_) => return assert!(false, "预期缺少初始速度报错"),
    };
    assert!(msg.contains("初始速度"));
}
