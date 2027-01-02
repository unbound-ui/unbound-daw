use super::{
    BeatPosition, ClefKind, CueClefBehavior, CueLabelPosition, CueNoteRegion, CueOssiaLayoutError,
    CueOssiaLayoutInput, CuePlaybackPolicy, CueScaleSpec, CueVisibilityOverride, DiagnosticCode,
    DiagnosticSeverity, LayoutPolicyConfig, MultiMeasureRestSpan, OssiaBarlineAlignment,
    OssiaConnectorStyle, OssiaPlacement, OssiaStaffRegion, RestFragmentKind, ScoreViewMode,
    StaffLayoutProfile, SystemBreakRule, VerticalEnvelope, format_audit_report_zh,
    plan_cue_and_ossia_layout,
};

fn base_staves() -> Vec<StaffLayoutProfile> {
    vec![
        StaffLayoutProfile::standard("vln1", "第一小提琴", ClefKind::Treble),
        StaffLayoutProfile::standard("vc1", "大提琴", ClefKind::Bass),
    ]
}

fn sample_cue(cue_id: &str, staff_id: &str, start_measure: u32, end_measure: u32) -> CueNoteRegion {
    CueNoteRegion {
        cue_id: cue_id.to_string(),
        target_staff_id: staff_id.to_string(),
        source_instrument_label: "长笛 1".to_string(),
        resume_play_label: "演奏".to_string(),
        start_measure,
        end_measure,
        visibility_override: CueVisibilityOverride::Auto,
        playback_policy: CuePlaybackPolicy::AlwaysMuted,
        clef_behavior: CueClefBehavior::AdoptSourceClef,
        source_clef: ClefKind::Treble,
        label_position: CueLabelPosition::AboveStaffStart,
        source_track_present_in_mix: true,
        scale_override_percent: None,
    }
}

fn sample_ossia(
    ossia_id: &str,
    host_staff_id: &str,
    placement: OssiaPlacement,
    start_measure: u32,
    end_measure: u32,
) -> OssiaStaffRegion {
    OssiaStaffRegion {
        ossia_id: ossia_id.to_string(),
        host_staff_id: host_staff_id.to_string(),
        label: "Ossia 华彩".to_string(),
        placement,
        start_position: BeatPosition::measure_start(start_measure),
        end_position: BeatPosition::measure_end(end_measure),
        barline_alignment: OssiaBarlineAlignment::AlignBothEnds,
        connector_style: OssiaConnectorStyle::LocalBracket,
        scale_percent: LayoutPolicyConfig::default_ossia_scale_percent(),
        clef: ClefKind::Treble,
        key_fifths: 2,
        show_initial_clef: true,
        show_initial_key_signature: true,
        show_initial_time_signature: false,
        ossia_envelope: VerticalEnvelope::balanced(10),
        host_local_envelope: VerticalEnvelope::balanced(12),
    }
}

#[test]
fn part_score_shows_cue_splits_rest_and_mutes_playback() {
    let input = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves: base_staves(),
        cue_regions: vec![sample_cue("cue-fl-1", "vc1", 5, 6)],
        multi_measure_rests: vec![MultiMeasureRestSpan {
            staff_id: "vc1".to_string(),
            start_measure: 1,
            end_measure: 10,
        }],
        ossia_regions: Vec::new(),
        system_breaks: Vec::new(),
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.cues.len(), 1);
        let cue = &plan.cues[0];
        assert!(cue.visible);
        assert_eq!(cue.effective_scale_percent, 70);
        assert_eq!(cue.source_label_text, "长笛 1");
        assert_eq!(cue.resume_label_text, "演奏");
        assert_eq!(cue.display_clef, Some(ClefKind::Treble));
        assert!(cue.playback_muted);

        assert_eq!(plan.rest_fragments.len(), 3);
        assert_eq!(plan.rest_fragments[0].start_measure, 1);
        assert_eq!(plan.rest_fragments[0].end_measure, 4);
        assert_eq!(
            plan.rest_fragments[0].kind,
            RestFragmentKind::MultiMeasureRest
        );
        assert_eq!(plan.rest_fragments[1].start_measure, 5);
        assert_eq!(plan.rest_fragments[1].end_measure, 6);
        assert_eq!(
            plan.rest_fragments[1].kind,
            RestFragmentKind::CueOccupiedSpan
        );
        assert_eq!(
            plan.rest_fragments[1].covering_cue_id.as_deref(),
            Some("cue-fl-1")
        );
        assert_eq!(plan.rest_fragments[2].start_measure, 7);
        assert_eq!(plan.rest_fragments[2].end_measure, 10);
        assert_eq!(
            plan.rest_fragments[2].kind,
            RestFragmentKind::MultiMeasureRest
        );
    }
}

#[test]
fn full_score_auto_hides_cue_and_preserves_multi_measure_rest() {
    let input = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::FullScore),
        staves: base_staves(),
        cue_regions: vec![sample_cue("cue-fl-2", "vc1", 3, 4)],
        multi_measure_rests: vec![MultiMeasureRestSpan {
            staff_id: "vc1".to_string(),
            start_measure: 1,
            end_measure: 8,
        }],
        ossia_regions: Vec::new(),
        system_breaks: Vec::new(),
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert!(!plan.cues[0].visible);
        assert_eq!(plan.audit.hidden_cue_regions, 1);
        assert_eq!(plan.audit.visible_cue_regions, 0);
        assert_eq!(plan.rest_fragments.len(), 1);
        assert_eq!(plan.rest_fragments[0].start_measure, 1);
        assert_eq!(plan.rest_fragments[0].end_measure, 8);
        assert_eq!(plan.rest_fragments[0].measure_count, 8);
        assert!(
            plan.audit
                .diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::CueHiddenInFullScore)
        );
    }
}

#[test]
fn force_show_override_reveals_cue_in_full_score() {
    let mut cue = sample_cue("cue-force", "vln1", 2, 2);
    cue.visibility_override = CueVisibilityOverride::ForceShow;
    let input = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::FullScore),
        staves: base_staves(),
        cue_regions: vec![cue],
        multi_measure_rests: vec![MultiMeasureRestSpan {
            staff_id: "vln1".to_string(),
            start_measure: 1,
            end_measure: 3,
        }],
        ossia_regions: Vec::new(),
        system_breaks: Vec::new(),
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert!(plan.cues[0].visible);
        assert_eq!(plan.rest_fragments.len(), 3);
        assert_eq!(
            plan.rest_fragments[0].kind,
            RestFragmentKind::SingleMeasureRest
        );
        assert_eq!(
            plan.rest_fragments[1].kind,
            RestFragmentKind::CueOccupiedSpan
        );
        assert_eq!(
            plan.rest_fragments[2].kind,
            RestFragmentKind::SingleMeasureRest
        );
    }
}

#[test]
fn cue_playback_policies_cover_audition_and_absent_source() {
    let mut cue_audition = sample_cue("cue-aud", "vln1", 1, 2);
    cue_audition.playback_policy = CuePlaybackPolicy::AuditionOnly;

    let mut cue_absent = sample_cue("cue-abs", "vc1", 3, 4);
    cue_absent.playback_policy = CuePlaybackPolicy::PlayWhenSourceAbsent;
    cue_absent.source_track_present_in_mix = false;

    let mut policy = LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore);
    policy.audition_mode_active = true;

    let input = CueOssiaLayoutInput {
        policy,
        staves: base_staves(),
        cue_regions: vec![cue_audition, cue_absent],
        multi_measure_rests: Vec::new(),
        ossia_regions: Vec::new(),
        system_breaks: Vec::new(),
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert!(!plan.cues[0].playback_muted);
        assert!(!plan.cues[1].playback_muted);
        assert_eq!(plan.audit.audible_cue_regions, 2);
        assert_eq!(plan.audit.muted_cue_regions, 0);
    }
}

#[test]
fn cue_scale_outside_recommended_range_emits_chinese_warning() {
    let mut cue = sample_cue("cue-big", "vln1", 1, 2);
    cue.scale_override_percent = Some(82);

    let input = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves: base_staves(),
        cue_regions: vec![cue],
        multi_measure_rests: Vec::new(),
        ossia_regions: Vec::new(),
        system_breaks: Vec::new(),
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.cues[0].effective_scale_percent, 82);
        assert!(plan.audit.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::CueScaleOutOfRecommendedRange
                && d.severity == DiagnosticSeverity::Warning
                && d.message_zh.contains("超出默认推荐区间")
        }));
    }
}

#[test]
fn ossia_cross_system_and_page_break_generates_continuation_clef_and_key() {
    let ossia = sample_ossia("ossia-cadenza", "vln1", OssiaPlacement::Above, 3, 10);
    let input = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves: base_staves(),
        cue_regions: Vec::new(),
        multi_measure_rests: Vec::new(),
        ossia_regions: vec![ossia],
        system_breaks: vec![
            SystemBreakRule {
                first_measure_of_new_system: 5,
                is_page_break: false,
            },
            SystemBreakRule {
                first_measure_of_new_system: 8,
                is_page_break: true,
            },
        ],
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.ossia_segments.len(), 3);
        assert_eq!(plan.audit.system_break_continuations, 1);
        assert_eq!(plan.audit.page_break_continuations, 1);

        let s0 = &plan.ossia_segments[0];
        assert_eq!(s0.start_measure, 3);
        assert_eq!(s0.end_measure, 4);
        assert!(!s0.header.is_continuation);
        assert_eq!(s0.header.rendered_label, "Ossia 华彩");

        let s1 = &plan.ossia_segments[1];
        assert_eq!(s1.start_measure, 5);
        assert_eq!(s1.end_measure, 7);
        assert!(s1.header.is_continuation);
        assert!(!s1.header.is_page_continuation);
        assert_eq!(s1.header.continuation_clef, Some(ClefKind::Treble));
        assert_eq!(s1.header.continuation_key_fifths, Some(2));
        assert_eq!(s1.header.rendered_label, "Ossia 华彩（续）");
        assert!(s1.barline_anchor.align_left_barline);
        assert!(s1.barline_anchor.align_right_barline);

        let s2 = &plan.ossia_segments[2];
        assert_eq!(s2.start_measure, 8);
        assert_eq!(s2.end_measure, 10);
        assert!(s2.header.is_continuation);
        assert!(s2.header.is_page_continuation);
        assert_eq!(s2.page_index, 2);
        assert_eq!(s2.header.continuation_clef, Some(ClefKind::Treble));
        assert_eq!(s2.header.continuation_key_fifths, Some(2));
    }
}

#[test]
fn ossia_below_placement_triggers_collision_avoidance_shift() {
    let mut staves = base_staves();
    staves[0].adjacent_lower_clearance_tenths = 70;
    let mut ossia = sample_ossia("ossia-low", "vln1", OssiaPlacement::Below, 2, 4);
    ossia.host_local_envelope = VerticalEnvelope {
        top_protrusion_tenths: 5,
        bottom_protrusion_tenths: 20,
    };
    ossia.ossia_envelope = VerticalEnvelope {
        top_protrusion_tenths: 15,
        bottom_protrusion_tenths: 10,
    };

    let input = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves,
        cue_regions: Vec::new(),
        multi_measure_rests: Vec::new(),
        ossia_regions: vec![ossia],
        system_breaks: Vec::new(),
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        let seg = &plan.ossia_segments[0];
        assert!(seg.vertical.collision_avoided);
        assert!(!seg.vertical.overlap_unresolved);
        assert!(seg.vertical.avoidance_shift_tenths > 0);
        assert_eq!(seg.vertical.remaining_adjacent_clearance_tenths, 25);
        assert_eq!(plan.audit.collision_avoided_count, 1);
        assert_eq!(plan.audit.unresolved_overlap_count, 0);
    }
}

#[test]
fn ossia_exceeding_max_shift_reports_unresolved_overlap_error_diagnostic() {
    let mut staves = base_staves();
    staves[0].adjacent_upper_clearance_tenths = 20;

    let mut policy = LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore);
    policy.max_avoidance_shift_tenths = 30;

    let ossia = sample_ossia("ossia-tight", "vln1", OssiaPlacement::Above, 1, 2);
    let input = CueOssiaLayoutInput {
        policy,
        staves,
        cue_regions: Vec::new(),
        multi_measure_rests: Vec::new(),
        ossia_regions: vec![ossia],
        system_breaks: Vec::new(),
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        let seg = &plan.ossia_segments[0];
        assert!(seg.vertical.overlap_unresolved);
        assert_eq!(plan.audit.unresolved_overlap_count, 1);
        assert!(plan.audit.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::OssiaOverlapUnresolved
                && d.severity == DiagnosticSeverity::Error
                && d.message_zh.contains("触及最大避让上限")
        }));
    }
}

#[test]
fn ossia_barline_alignment_snaps_non_boundary_beats_with_warning() {
    let mut ossia = sample_ossia("ossia-snap", "vln1", OssiaPlacement::Above, 4, 6);
    ossia.start_position = BeatPosition {
        measure: 4,
        beat_numerator: 1,
        beat_denominator: 4,
    };
    ossia.end_position = BeatPosition {
        measure: 6,
        beat_numerator: 3,
        beat_denominator: 4,
    };
    ossia.barline_alignment = OssiaBarlineAlignment::AlignBothEnds;

    let input = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves: base_staves(),
        cue_regions: Vec::new(),
        multi_measure_rests: Vec::new(),
        ossia_regions: vec![ossia],
        system_breaks: Vec::new(),
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        let anchor = &plan.ossia_segments[0].barline_anchor;
        assert!(anchor.align_left_barline);
        assert!(anchor.align_right_barline);
        assert_eq!(anchor.start_beat_offset_ratio_bp, 0);
        assert_eq!(anchor.end_beat_offset_ratio_bp, 10_000);
        let mismatch_count = plan
            .audit
            .diagnostics
            .iter()
            .filter(|d| d.code == DiagnosticCode::OssiaBarlineAlignmentMismatch)
            .count();
        assert_eq!(mismatch_count, 2);
    }
}

#[test]
fn validation_rejects_invalid_cue_scale_and_empty_label_in_chinese() {
    let mut policy = LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore);
    policy.cue_scale.scale_percent = 40;
    let input = CueOssiaLayoutInput {
        policy,
        staves: base_staves(),
        cue_regions: Vec::new(),
        multi_measure_rests: Vec::new(),
        ossia_regions: Vec::new(),
        system_breaks: Vec::new(),
    };
    let err_scale = plan_cue_and_ossia_layout(&input);
    assert!(matches!(
        err_scale,
        Err(CueOssiaLayoutError::InvalidCueScalePercent(..))
    ));
    if let Err(err) = err_scale {
        assert!(err.to_string().contains("提示小音符缩放比例"));
    }

    let mut bad_cue = sample_cue("cue-empty", "vln1", 1, 2);
    bad_cue.source_instrument_label = "   ".to_string();
    let input2 = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves: base_staves(),
        cue_regions: vec![bad_cue],
        multi_measure_rests: Vec::new(),
        ossia_regions: Vec::new(),
        system_breaks: Vec::new(),
    };
    let err_label = plan_cue_and_ossia_layout(&input2);
    assert!(matches!(
        err_label,
        Err(CueOssiaLayoutError::EmptySourceInstrumentLabel(..))
    ));
    if let Err(err) = err_label {
        assert!(err.to_string().contains("缺少源乐器标签标注"));
    }
}

#[test]
fn validation_rejects_overlapping_rests_and_non_monotonic_breaks() {
    let input_rest = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves: base_staves(),
        cue_regions: Vec::new(),
        multi_measure_rests: vec![
            MultiMeasureRestSpan {
                staff_id: "vc1".to_string(),
                start_measure: 1,
                end_measure: 5,
            },
            MultiMeasureRestSpan {
                staff_id: "vc1".to_string(),
                start_measure: 5,
                end_measure: 8,
            },
        ],
        ossia_regions: Vec::new(),
        system_breaks: Vec::new(),
    };
    assert!(matches!(
        plan_cue_and_ossia_layout(&input_rest),
        Err(CueOssiaLayoutError::OverlappingMultiMeasureRests(..))
    ));

    let input_breaks = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves: base_staves(),
        cue_regions: Vec::new(),
        multi_measure_rests: Vec::new(),
        ossia_regions: Vec::new(),
        system_breaks: vec![
            SystemBreakRule {
                first_measure_of_new_system: 6,
                is_page_break: false,
            },
            SystemBreakRule {
                first_measure_of_new_system: 4,
                is_page_break: true,
            },
        ],
    };
    assert!(matches!(
        plan_cue_and_ossia_layout(&input_breaks),
        Err(CueOssiaLayoutError::NonMonotonicSystemBreaks(..))
    ));
}

#[test]
fn format_audit_report_outputs_complete_chinese_digest() {
    let input = CueOssiaLayoutInput {
        policy: LayoutPolicyConfig::default_for_view(ScoreViewMode::PartScore),
        staves: base_staves(),
        cue_regions: vec![sample_cue("cue-audit", "vc1", 2, 3)],
        multi_measure_rests: vec![MultiMeasureRestSpan {
            staff_id: "vc1".to_string(),
            start_measure: 1,
            end_measure: 6,
        }],
        ossia_regions: vec![sample_ossia(
            "ossia-audit",
            "vln1",
            OssiaPlacement::Above,
            1,
            6,
        )],
        system_breaks: vec![SystemBreakRule {
            first_measure_of_new_system: 4,
            is_page_break: false,
        }],
    };

    let result = plan_cue_and_ossia_layout(&input);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        let text = format_audit_report_zh(&plan.audit);
        assert!(text.contains("提示小音符与替代声部小谱表排版审计报告"));
        assert!(text.contains("分谱视图"));
        assert!(text.contains("跨行延续 1 次"));
        assert!(text.contains("诊断明细"));
        let (min_rec, max_rec) = CueScaleSpec::recommended_bounds_percent();
        assert_eq!((min_rec, max_rec), (65, 75));
    }
}
