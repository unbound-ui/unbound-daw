use super::*;

fn default_ctx() -> TimelineContext {
    TimelineContext {
        sample_rate_hz: 48_000,
        tempo_bpm: 120.0,
        beats_per_bar: 4,
        max_timeline_samples: 48_000 * 60,
    }
}

fn sample_region(
    id: u64,
    name: &str,
    start_beat: f64,
    end_beat: f64,
    start_sample: u64,
    end_sample: u64,
    priority: i32,
) -> RegionEntry {
    RegionEntry {
        id,
        name: name.to_string(),
        category: "cue".to_string(),
        color_tag: "blue".to_string(),
        start_beat,
        end_beat,
        start_sample,
        end_sample,
        priority,
        enabled: true,
    }
}

#[test]
fn builds_sorted_plan_with_placeholders_and_tail() {
    let ctx = default_ctx();
    let regions = vec![
        sample_region(20, "副歌", 8.0, 12.0, 192_000, 288_000, 2),
        sample_region(10, "前奏", 0.0, 4.0, 0, 96_000, 1),
    ];
    let config = ExportPlanConfig {
        overlap_policy: OverlapPolicy::Reject,
        queue_order: QueueOrder::StartSampleAsc,
        tail_policy: TailPolicy {
            mode: TailMode::FixedMs(500.0),
            max_tail_ms: 5_000.0,
            fade_out_ms: 100.0,
            clamp_to_timeline_end: true,
        },
        naming_template: NamingTemplate {
            pattern: "{index}_{start_bar}_{name}_{tail_ms}ms".to_string(),
            extension: "wav".to_string(),
            index_padding: 2,
            replacement_char: '_',
            collapse_replacements: true,
            max_filename_bytes: 128,
        },
        beat_sample_tolerance_samples: Some(2),
    };

    let plan = build_batch_render_plan(&ctx, &regions, &config);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.items.len(), 2);
    assert_eq!(plan.overlap_count, 0);
    assert_eq!(plan.deduplicated_count, 0);
    assert_eq!(plan.items[0].region_id, 10);
    assert_eq!(plan.items[0].output_filename, "01_1_前奏_500ms.wav");
    assert_eq!(plan.items[0].tail_samples, 24_000);
    assert_eq!(plan.items[0].fade_out_samples, 4_800);
    assert_eq!(plan.items[1].region_id, 20);
    assert_eq!(plan.items[1].output_filename, "02_3_副歌_500ms.wav");
    assert_eq!(plan.items[1].render_end_sample, 312_000);
    assert_ne!(plan.digest_fnv1a64, 0);
}

#[test]
fn validates_region_bounds_and_beat_sample_mismatch() {
    let ctx = default_ctx();
    let bad_bounds = vec![sample_region(
        1,
        "越界",
        0.0,
        4.0,
        0,
        ctx.max_timeline_samples + 10,
        0,
    )];
    let err = build_batch_render_plan(&ctx, &bad_bounds, &ExportPlanConfig::default());
    assert!(matches!(
        err,
        Err(ExportSpecError::RegionOutOfBounds { .. })
    ));

    let mismatch = vec![sample_region(2, "偏差", 0.0, 4.0, 0, 100_000, 0)];
    let cfg = ExportPlanConfig {
        beat_sample_tolerance_samples: Some(10),
        ..ExportPlanConfig::default()
    };
    let err = build_batch_render_plan(&ctx, &mismatch, &cfg);
    assert!(matches!(
        err,
        Err(ExportSpecError::BeatSampleMismatch { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("不一致"));
    }
}

#[test]
fn handles_overlap_policies_consistently() {
    let ctx = default_ctx();
    let r1 = sample_region(1, "A", 0.0, 4.0, 0, 100_000, 1);
    let r2 = sample_region(2, "B", 2.0, 6.0, 50_000, 150_000, 10);
    let r3 = sample_region(3, "C", 2.0, 3.0, 60_000, 80_000, 5);
    let regions = vec![r1.clone(), r2.clone(), r3.clone()];

    let reject_err = build_batch_render_plan(&ctx, &regions, &ExportPlanConfig::default());
    assert!(matches!(
        reject_err,
        Err(ExportSpecError::OverlappingRegions { .. })
    ));

    let keep_earlier = ExportPlanConfig {
        overlap_policy: OverlapPolicy::KeepEarlierStart,
        ..ExportPlanConfig::default()
    };
    let Ok(plan_earlier) = build_batch_render_plan(&ctx, &regions, &keep_earlier) else {
        assert!(false);
        return;
    };
    assert_eq!(plan_earlier.items.len(), 1);
    assert_eq!(plan_earlier.items[0].region_id, 1);
    assert_eq!(plan_earlier.skipped.len(), 2);

    let keep_prio = ExportPlanConfig {
        overlap_policy: OverlapPolicy::KeepHigherPriority,
        ..ExportPlanConfig::default()
    };
    let Ok(plan_prio) = build_batch_render_plan(&ctx, &regions, &keep_prio) else {
        assert!(false);
        return;
    };
    assert_eq!(plan_prio.items.len(), 1);
    assert_eq!(plan_prio.items[0].region_id, 2);

    let trim_cfg = ExportPlanConfig {
        overlap_policy: OverlapPolicy::TrimLaterStart,
        ..ExportPlanConfig::default()
    };
    let Ok(plan_trim) = build_batch_render_plan(&ctx, &regions, &trim_cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(plan_trim.items.len(), 2);
    assert_eq!(plan_trim.items[1].region_id, 2);
    assert_eq!(plan_trim.items[1].start_sample, 100_000);
    assert!(plan_trim.items[1].was_trimmed);
    assert_eq!(plan_trim.skipped.len(), 1);
    assert_eq!(plan_trim.skipped[0].region_id, 3);
}

#[test]
fn sanitizes_illegal_chars_reserved_names_and_deduplicates() {
    let ctx = default_ctx();
    let regions = vec![
        sample_region(1, "CON", 0.0, 2.0, 0, 48_000, 0),
        sample_region(2, "a/b:c*d?e\"f<g>h|i", 2.0, 4.0, 48_000, 96_000, 0),
        sample_region(3, "a/b:c*d?e\"f<g>h|i", 4.0, 6.0, 96_000, 144_000, 0),
    ];
    let config = ExportPlanConfig {
        naming_template: NamingTemplate {
            pattern: "{name}".to_string(),
            extension: "flac".to_string(),
            index_padding: 2,
            replacement_char: '_',
            collapse_replacements: true,
            max_filename_bytes: 64,
        },
        ..ExportPlanConfig::default()
    };
    let Ok(plan) = build_batch_render_plan(&ctx, &regions, &config) else {
        assert!(false);
        return;
    };
    assert_eq!(plan.items[0].output_filename, "CON_.flac");
    assert_eq!(plan.items[1].output_filename, "a_b_c_d_e_f_g_h_i.flac");
    assert_eq!(plan.items[2].output_filename, "a_b_c_d_e_f_g_h_i_2.flac");
    assert_eq!(plan.deduplicated_count, 1);
    assert!(plan.items[2].was_deduplicated);
}

#[test]
fn rejects_unknown_placeholder_and_invalid_tail_fade() {
    let ctx = default_ctx();
    let regions = vec![sample_region(1, "主歌", 0.0, 4.0, 0, 96_000, 0)];

    let bad_tpl = ExportPlanConfig {
        naming_template: NamingTemplate {
            pattern: "{index}_{unknown}".to_string(),
            ..NamingTemplate::default()
        },
        ..ExportPlanConfig::default()
    };
    let err = build_batch_render_plan(&ctx, &regions, &bad_tpl);
    assert!(matches!(err, Err(ExportSpecError::UnknownPlaceholder(ref s)) if s == "unknown"));

    let bad_tail = ExportPlanConfig {
        tail_policy: TailPolicy {
            mode: TailMode::FixedMs(20_000.0),
            max_tail_ms: 5_000.0,
            fade_out_ms: 0.0,
            clamp_to_timeline_end: false,
        },
        ..ExportPlanConfig::default()
    };
    let err = build_batch_render_plan(&ctx, &regions, &bad_tail);
    assert!(matches!(err, Err(ExportSpecError::TailExceedsLimit { .. })));

    let bad_fade = ExportPlanConfig {
        tail_policy: TailPolicy {
            mode: TailMode::FixedMs(200.0),
            max_tail_ms: 5_000.0,
            fade_out_ms: 500.0,
            clamp_to_timeline_end: false,
        },
        ..ExportPlanConfig::default()
    };
    let err = build_batch_render_plan(&ctx, &regions, &bad_fade);
    assert!(matches!(err, Err(ExportSpecError::InvalidFadeOut { .. })));
}

#[test]
fn supports_priority_and_name_ordering_with_timeline_clamp() {
    let ctx = TimelineContext {
        sample_rate_hz: 48_000,
        tempo_bpm: 120.0,
        beats_per_bar: 4,
        max_timeline_samples: 100_000,
    };
    let regions = vec![
        sample_region(1, "zeta", 0.0, 1.0, 0, 24_000, 1),
        sample_region(2, "alpha", 1.0, 2.0, 24_000, 48_000, 5),
        sample_region(3, "beta", 2.0, 4.0, 48_000, 96_000, 5),
    ];
    let config = ExportPlanConfig {
        queue_order: QueueOrder::PriorityDesc,
        tail_policy: TailPolicy {
            mode: TailMode::FixedSamples(10_000),
            max_tail_ms: 2_000.0,
            fade_out_ms: 0.0,
            clamp_to_timeline_end: true,
        },
        ..ExportPlanConfig::default()
    };
    let Ok(plan) = build_batch_render_plan(&ctx, &regions, &config) else {
        assert!(false);
        return;
    };
    assert_eq!(plan.items[0].region_id, 2);
    assert_eq!(plan.items[1].region_id, 3);
    assert!(plan.items[1].clamped_to_timeline);
    assert_eq!(plan.items[1].render_end_sample, 100_000);
    assert_eq!(plan.items[1].tail_samples, 4_000);
    assert_eq!(plan.items[2].region_id, 1);

    let name_cfg = ExportPlanConfig {
        queue_order: QueueOrder::NameAsc,
        ..ExportPlanConfig::default()
    };
    let Ok(name_plan) = build_batch_render_plan(&ctx, &regions, &name_cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(name_plan.items[0].region_name, "alpha");
    assert_eq!(name_plan.items[1].region_name, "beta");
    assert_eq!(name_plan.items[2].region_name, "zeta");
}

#[test]
fn skips_disabled_regions_and_produces_deterministic_digest() {
    let ctx = default_ctx();
    let mut disabled = sample_region(99, "静音段", 8.0, 12.0, 192_000, 288_000, 0);
    disabled.enabled = false;
    let regions = vec![disabled, sample_region(1, "有效段", 0.0, 4.0, 0, 96_000, 0)];
    let cfg = ExportPlanConfig::default();
    let Ok(plan1) = build_batch_render_plan(&ctx, &regions, &cfg) else {
        assert!(false);
        return;
    };
    let Ok(plan2) = build_batch_render_plan(&ctx, &regions, &cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(plan1.items.len(), 1);
    assert_eq!(plan1.skipped.len(), 1);
    assert_eq!(plan1.skipped[0].reason, SkipReason::Disabled);
    assert_eq!(plan1.digest_fnv1a64, plan2.digest_fnv1a64);
}
