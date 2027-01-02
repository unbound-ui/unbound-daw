use super::*;

fn ok_or_fail<T, E: std::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    match res {
        Ok(val) => Ok(val),
        Err(err) => Err(format!("预期成功但返回错误：{}", err)),
    }
}

fn default_request(
    secondary_mode: SecondaryTimecodeMode,
) -> Result<DualRulerRenderRequest, String> {
    let sig = ok_or_fail(TimeSignature::new(4, 4))?;
    let timebase = ok_or_fail(MusicalTimebase::new(
        960,
        vec![TempoPoint {
            tick: 0,
            bpm: 120.0,
        }],
        vec![TimeSignaturePoint {
            tick: 0,
            signature: sig,
        }],
    ))?;
    Ok(DualRulerRenderRequest {
        timebase,
        viewport: TimelineViewportSpec {
            viewport_width_px: 1200.0,
            view_start_sec: 0.0,
            pixels_per_second: 100.0,
            device_pixel_ratio: 2.0,
        },
        secondary_mode,
        grid_mode: GridSourceMode::DualOverlay,
        density_policy: RulerDensityPolicy::default(),
        geometry: DualRulerGeometrySpec::default(),
        theme: RulerThemeTokens::default(),
    })
}

#[test]
fn validation_errors_emit_simplified_chinese_messages() {
    let bad_vp = TimelineViewportSpec {
        viewport_width_px: 0.0,
        view_start_sec: 0.0,
        pixels_per_second: 100.0,
        device_pixel_ratio: 1.0,
    };
    assert!(bad_vp.validate().is_err());
    if let Err(err) = bad_vp.validate() {
        assert!(err.to_string().contains("视口宽度无效"));
    }

    let bad_pps = TimelineViewportSpec {
        viewport_width_px: 800.0,
        view_start_sec: 0.0,
        pixels_per_second: f64::NAN,
        device_pixel_ratio: 1.0,
    };
    if let Err(err) = bad_pps.validate() {
        assert!(err.to_string().contains("每秒像素缩放比例无效"));
    }

    let bad_dpr = TimelineViewportSpec {
        viewport_width_px: 800.0,
        view_start_sec: 0.0,
        pixels_per_second: 50.0,
        device_pixel_ratio: 12.0,
    };
    if let Err(err) = bad_dpr.validate() {
        assert!(err.to_string().contains("设备像素比无效"));
    }

    let bad_start = TimelineViewportSpec {
        viewport_width_px: 800.0,
        view_start_sec: -2.0,
        pixels_per_second: 50.0,
        device_pixel_ratio: 1.0,
    };
    if let Err(err) = bad_start.validate() {
        assert!(err.to_string().contains("起始时间无效"));
    }

    if let Err(err) = TimeSignature::new(4, 3) {
        assert!(err.to_string().contains("拍号无效"));
    }
    if let Err(err) = MusicalTimebase::new(0, Vec::new(), Vec::new()) {
        assert!(err.to_string().contains("PPQ 无效"));
    }
    if let Err(err) = MusicalTimebase::new(
        480,
        vec![TempoPoint {
            tick: 0,
            bpm: 1200.0,
        }],
        Vec::new(),
    ) {
        assert!(err.to_string().contains("速度 BPM 无效"));
    }
    if let Err(err) = MusicalTimebase::new(
        480,
        vec![
            TempoPoint {
                tick: 960,
                bpm: 120.0,
            },
            TempoPoint {
                tick: 960,
                bpm: 130.0,
            },
        ],
        Vec::new(),
    ) {
        assert!(err.to_string().contains("速度映射点未按脉冲位置严格递增"));
    }
    if let Ok(sig) = TimeSignature::new(4, 4) {
        if let Err(err) = MusicalTimebase::new(
            480,
            Vec::new(),
            vec![
                TimeSignaturePoint {
                    tick: 480,
                    signature: sig,
                },
                TimeSignaturePoint {
                    tick: 240,
                    signature: sig,
                },
            ],
        ) {
            assert!(err.to_string().contains("拍号映射点未按脉冲位置严格递增"));
        }
    }

    let bad_sr = SecondaryTimecodeMode::Samples {
        sample_rate_hz: 4000,
    };
    if let Err(err) = bad_sr.validate() {
        assert!(err.to_string().contains("采样率无效"));
    }

    let mut bad_policy = RulerDensityPolicy::default();
    bad_policy.min_minor_tick_px = 120.0;
    if let Err(err) = bad_policy.validate() {
        assert!(
            err.to_string()
                .contains("次刻度最小间距不能大于主刻度最小间距")
        );
    }

    let mut bad_budget = RulerDensityPolicy::default();
    bad_budget.max_grid_lines = 0;
    if let Err(err) = bad_budget.validate() {
        assert!(err.to_string().contains("帧网格线渲染预算无效"));
    }

    let mut bad_geo = DualRulerGeometrySpec::default();
    bad_geo.primary_height_px = 4.0;
    if let Err(err) = bad_geo.validate() {
        assert!(err.to_string().contains("主标尺高度"));
    }
}

#[test]
fn musical_timebase_multi_segment_conversion_and_formatting() -> Result<(), String> {
    let sig_4_4 = ok_or_fail(TimeSignature::new(4, 4))?;
    let sig_3_4 = ok_or_fail(TimeSignature::new(3, 4))?;
    let sig_6_8 = ok_or_fail(TimeSignature::new(6, 8))?;
    let tb = ok_or_fail(MusicalTimebase::new(
        960,
        vec![
            TempoPoint {
                tick: 0,
                bpm: 120.0,
            },
            TempoPoint {
                tick: 3840,
                bpm: 60.0,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: 0,
                signature: sig_4_4,
            },
            TimeSignaturePoint {
                tick: 3840,
                signature: sig_3_4,
            },
            TimeSignaturePoint {
                tick: 6720,
                signature: sig_6_8,
            },
        ],
    ))?;

    assert!((tb.tick_to_seconds(0) - 0.0).abs() < 1e-9);
    assert!((tb.tick_to_seconds(3840) - 2.0).abs() < 1e-9);
    assert!((tb.tick_to_seconds(4800) - 3.0).abs() < 1e-9);
    assert_eq!(tb.seconds_to_tick(2.0), 3840);
    assert_eq!(tb.seconds_to_tick(3.0), 4800);
    assert_eq!(tb.seconds_to_tick(-1.0), 0);

    let pos_bar1 = tb.tick_to_musical_position(0);
    assert_eq!(pos_bar1.format_full(), "1");
    assert_eq!(pos_bar1.format_compact(), "1");

    let pos_bar2 = tb.tick_to_musical_position(3840);
    assert_eq!(pos_bar2.bar, 2);
    assert_eq!(pos_bar2.beat, 1);

    let pos_bar3 = tb.tick_to_musical_position(6720);
    assert_eq!(pos_bar3.bar, 3);
    assert_eq!(pos_bar3.beat, 1);

    let pos_sub = tb.tick_to_musical_position(960 + 240 + 15);
    assert_eq!(pos_sub.bar, 1);
    assert_eq!(pos_sub.beat, 2);
    assert_eq!(pos_sub.sixteenth, 2);
    assert_eq!(pos_sub.tick_remainder, 15);
    assert_eq!(pos_sub.format_full(), "1.2.2+15");
    assert_eq!(pos_sub.format_compact(), "1.2");
    Ok(())
}

#[test]
fn smpte_29_97_drop_frame_and_59_94_drop_frame_exact_math() -> Result<(), String> {
    let df29 = SmpteFrameRate::Fps29_97DropFrame;
    let tc_before_drop = df29.frame_index_to_timecode(1799);
    assert_eq!(tc_before_drop.format_full(), "00:00:59;29");

    let tc_after_drop = df29.frame_index_to_timecode(1800);
    assert_eq!(tc_after_drop.format_full(), "00:01:00;02");
    assert!(df29.is_drop_frame_minute_boundary(1800));
    assert!(!df29.is_drop_frame_minute_boundary(1799));

    let tc_tenth_before = df29.frame_index_to_timecode(17_981);
    assert_eq!(tc_tenth_before.format_full(), "00:09:59;29");

    let tc_tenth_exact = df29.frame_index_to_timecode(17_982);
    assert_eq!(tc_tenth_exact.format_full(), "00:10:00;00");
    assert!(!df29.is_drop_frame_minute_boundary(17_982));

    let tc_one_hour = df29.frame_index_to_timecode(107_892);
    assert_eq!(tc_one_hour.format_full(), "01:00:00;00");
    assert_eq!(
        ok_or_fail(df29.timecode_to_frame_index(tc_one_hour))?,
        107_892
    );
    assert_eq!(
        ok_or_fail(df29.timecode_to_frame_index(tc_after_drop))?,
        1800
    );

    let illegal_df = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 1,
        drop_frame: true,
    };
    let illegal_err = df29.timecode_to_frame_index(illegal_df);
    assert!(illegal_err.is_err());
    if let Err(err) = illegal_err {
        assert!(err.to_string().contains("非法丢帧时间码"));
    }

    let mismatch_err = df29.timecode_to_frame_index(SmpteTimecode {
        hours: 0,
        minutes: 0,
        seconds: 1,
        frames: 0,
        drop_frame: false,
    });
    assert!(mismatch_err.is_err());

    let df59 = SmpteFrameRate::Fps59_94DropFrame;
    assert_eq!(
        df59.frame_index_to_timecode(3599).format_full(),
        "00:00:59;59"
    );
    assert_eq!(
        df59.frame_index_to_timecode(3600).format_full(),
        "00:01:00;04"
    );
    assert_eq!(
        df59.frame_index_to_timecode(35_964).format_full(),
        "00:10:00;00"
    );
    assert!(df59.is_drop_frame_minute_boundary(3600));
    let illegal_df59 = SmpteTimecode {
        hours: 0,
        minutes: 2,
        seconds: 0,
        frames: 3,
        drop_frame: true,
    };
    assert!(df59.timecode_to_frame_index(illegal_df59).is_err());

    let all_rates = [
        SmpteFrameRate::Fps23_976,
        SmpteFrameRate::Fps24,
        SmpteFrameRate::Fps25,
        SmpteFrameRate::Fps29_97NonDrop,
        SmpteFrameRate::Fps29_97DropFrame,
        SmpteFrameRate::Fps30,
        SmpteFrameRate::Fps50,
        SmpteFrameRate::Fps59_94NonDrop,
        SmpteFrameRate::Fps59_94DropFrame,
        SmpteFrameRate::Fps60,
    ];
    for rate in all_rates {
        assert!(!rate.display_name().is_empty());
        for frame in [0u64, 1, 23, 59, 1800, 17_982, 50_000] {
            let tc = rate.frame_index_to_timecode(frame);
            let roundtrip = ok_or_fail(rate.timecode_to_frame_index(tc))?;
            assert_eq!(roundtrip, frame);
            assert!(!tc.format_compact().is_empty());
        }
    }
    Ok(())
}

#[test]
fn adaptive_decimation_and_dual_track_smpte_drop_frame_markers() -> Result<(), String> {
    let mut req = default_request(SecondaryTimecodeMode::Smpte {
        frame_rate: SmpteFrameRate::Fps29_97DropFrame,
        start_offset_frames: 0,
    })?;
    req.viewport.view_start_sec = 55.0;
    req.viewport.pixels_per_second = 80.0;
    req.viewport.viewport_width_px = 1000.0;

    let plan = ok_or_fail(build_dual_ruler_render_plan(&req))?;
    assert!(!plan.layout.secondary_collapsed);
    assert!(plan.layout.secondary_rect.is_some());
    assert!(plan.audit_report.primary_labels_overlap_free);
    assert!(plan.audit_report.secondary_labels_overlap_free);
    assert!(plan.audit_report.grid_lines_within_budget);

    let has_df_marker = plan.boundary_markers.iter().any(|m| {
        m.kind == BoundaryMarkerKind::SmpteDropFrameJump && m.label.contains("00:01:00;02")
    });
    assert!(has_df_marker);

    let has_dashed_secondary = plan
        .grid_lines
        .iter()
        .any(|g| g.source == RulerTrackKind::SecondaryTimecode && g.dash_pattern.is_some());
    assert!(has_dashed_secondary);

    let mut macro_req = req.clone();
    macro_req.viewport.pixels_per_second = 0.5;
    let macro_plan = ok_or_fail(build_dual_ruler_render_plan(&macro_req))?;
    assert!(macro_plan.primary_metrics.decimation_factor >= plan.primary_metrics.decimation_factor);
    assert!(macro_plan.audit_report.primary_labels_overlap_free);
    assert!(macro_plan.audit_report.secondary_labels_overlap_free);
    Ok(())
}

#[test]
fn seconds_and_samples_modes_with_collision_avoidance_and_compact_fallback() -> Result<(), String> {
    let mut sec_req = default_request(SecondaryTimecodeMode::Seconds)?;
    sec_req.viewport.pixels_per_second = 5000.0;
    sec_req.viewport.viewport_width_px = 600.0;
    sec_req.density_policy.min_major_tick_px = 36.0;
    sec_req.density_policy.min_label_gap_px = 10.0;

    let sec_plan = ok_or_fail(build_dual_ruler_render_plan(&sec_req))?;
    assert!(sec_plan.audit_report.primary_labels_overlap_free);
    assert!(sec_plan.audit_report.secondary_labels_overlap_free);
    let sec_stats = sec_plan.secondary_collision_stats;
    assert_eq!(
        sec_stats.total_candidates,
        sec_stats.placed_full
            + sec_stats.placed_compact
            + sec_stats.culled_by_collision
            + sec_stats.culled_out_of_bounds
    );

    let mut smp_req = default_request(SecondaryTimecodeMode::Samples {
        sample_rate_hz: 48_000,
    })?;
    smp_req.viewport.view_start_sec = 25.0;
    smp_req.viewport.pixels_per_second = 120.0;
    smp_req.viewport.viewport_width_px = 900.0;
    smp_req.density_policy.min_major_tick_px = 45.0;
    smp_req.grid_mode = GridSourceMode::SecondaryTimecode;

    let smp_plan = ok_or_fail(build_dual_ruler_render_plan(&smp_req))?;
    assert!(!smp_plan.secondary_labels.is_empty());
    assert!(smp_plan.audit_report.secondary_labels_overlap_free);
    assert!(
        smp_plan
            .grid_lines
            .iter()
            .all(|g| g.source == RulerTrackKind::SecondaryTimecode)
    );
    let any_formatted = smp_plan
        .secondary_labels
        .iter()
        .any(|l| l.text.contains(',') || l.text.ends_with('M') || l.text.ends_with('k'));
    assert!(any_formatted);
    Ok(())
}

#[test]
fn track_visibility_budget_cap_hidpi_snap_and_nearest_snap_query() -> Result<(), String> {
    let mut req = default_request(SecondaryTimecodeMode::Smpte {
        frame_rate: SmpteFrameRate::Fps24,
        start_offset_frames: 86_400,
    })?;
    req.viewport.viewport_width_px = 300.0;
    req.geometry.secondary_visibility = SecondaryTrackVisibility::AutoCompact;
    req.geometry.auto_compact_width_threshold_px = 360.0;
    req.density_policy.max_grid_lines = 10;

    let compact_plan = ok_or_fail(build_dual_ruler_render_plan(&req))?;
    assert!(compact_plan.layout.secondary_collapsed);
    assert!(compact_plan.layout.secondary_rect.is_none());
    assert!(compact_plan.secondary_metrics.is_none());
    assert!(compact_plan.secondary_ticks.is_empty());
    assert!(compact_plan.audit_report.grid_lines_within_budget);
    assert!(compact_plan.grid_lines.len() <= 10);

    let snapped_1x = TimelineViewportSpec {
        viewport_width_px: 800.0,
        view_start_sec: 0.0,
        pixels_per_second: 100.0,
        device_pixel_ratio: 1.0,
    }
    .snap_stroke_x(12.3);
    assert!((snapped_1x - 12.5).abs() < 1e-9);

    let snapped_2x = req.viewport.snap_stroke_x(12.3);
    assert!((snapped_2x - 12.25).abs() < 1e-9);

    let mut snap_req = default_request(SecondaryTimecodeMode::Seconds)?;
    snap_req.grid_mode = GridSourceMode::PrimaryMusical;
    let snap_plan = ok_or_fail(build_dual_ruler_render_plan(&snap_req))?;
    let hit = find_nearest_snap_target(&snap_plan, 2.02, 8.0, &snap_req.viewport);
    assert!(hit.is_some());
    if let Some(target) = hit {
        assert!((target.time_sec - 2.0).abs() < 1e-6);
    }
    let miss = find_nearest_snap_target(&snap_plan, 2.18, 2.0, &snap_req.viewport);
    assert!(miss.is_none());
    let invalid = find_nearest_snap_target(&snap_plan, f64::NAN, 8.0, &snap_req.viewport);
    assert!(invalid.is_none());

    let mut hidden_req = default_request(SecondaryTimecodeMode::Seconds)?;
    hidden_req.geometry.secondary_visibility = SecondaryTrackVisibility::Hidden;
    hidden_req.grid_mode = GridSourceMode::SecondaryTimecode;
    let hidden_plan = ok_or_fail(build_dual_ruler_render_plan(&hidden_req))?;
    assert!(hidden_plan.layout.secondary_collapsed);
    assert!(!hidden_plan.grid_lines.is_empty());
    Ok(())
}

#[test]
fn tempo_and_time_signature_change_markers_emitted_in_viewport() -> Result<(), String> {
    let sig_4_4 = ok_or_fail(TimeSignature::new(4, 4))?;
    let sig_5_4 = ok_or_fail(TimeSignature::new(5, 4))?;
    let tb = ok_or_fail(MusicalTimebase::new(
        480,
        vec![
            TempoPoint {
                tick: 0,
                bpm: 120.0,
            },
            TempoPoint {
                tick: 1920,
                bpm: 140.0,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: 0,
                signature: sig_4_4,
            },
            TimeSignaturePoint {
                tick: 1920,
                signature: sig_5_4,
            },
        ],
    ))?;

    let req = DualRulerRenderRequest {
        timebase: tb,
        viewport: TimelineViewportSpec {
            viewport_width_px: 1000.0,
            view_start_sec: 0.0,
            pixels_per_second: 120.0,
            device_pixel_ratio: 1.5,
        },
        secondary_mode: SecondaryTimecodeMode::Seconds,
        grid_mode: GridSourceMode::DualOverlay,
        density_policy: RulerDensityPolicy::default(),
        geometry: DualRulerGeometrySpec::default(),
        theme: RulerThemeTokens::default(),
    };
    let plan = ok_or_fail(build_dual_ruler_render_plan(&req))?;
    let has_tempo = plan
        .boundary_markers
        .iter()
        .any(|m| m.kind == BoundaryMarkerKind::TempoChange && m.label == "140.0 BPM");
    let has_sig = plan
        .boundary_markers
        .iter()
        .any(|m| m.kind == BoundaryMarkerKind::TimeSignatureChange && m.label == "5/4");
    assert!(has_tempo);
    assert!(has_sig);
    Ok(())
}
