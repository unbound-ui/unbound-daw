use super::*;

fn sample_planner() -> CueOssiaLayoutPlanner {
    let mut planner = match CueOssiaLayoutPlanner::new(CueOssiaScaleSpec::standard()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    };
    assert!(
        planner
            .register_host_staff("violin_1".to_owned(), 5)
            .is_ok()
    );
    assert!(
        planner
            .register_host_staff("piano_rh".to_owned(), 5)
            .is_ok()
    );
    planner
}

fn sample_cue(cue_id: &str, visibility: CueVisibilityMode, kind: CueKind) -> CuePassage {
    CuePassage {
        cue_id: cue_id.to_owned(),
        host_staff_id: "violin_1".to_owned(),
        source_instrument_name: "长笛".to_owned(),
        kind,
        visibility,
        rest_policy: CueRestSuppressionPolicy::OffsetRestAwayFromCue,
        start_bar: 4,
        end_bar: 5,
        start_tick: 11520,
        end_tick: 19200,
        scale_override: None,
        show_cue_clef: true,
        show_source_label: true,
        show_restore_clef: true,
        octave_shift_semitones: 0,
    }
}

fn sample_ossia(
    ossia_id: &str,
    host_staff_id: &str,
    placement: OssiaPlacement,
    start_bar: u32,
    end_bar: u32,
    visibility: OssiaVisibilityMode,
) -> OssiaStaffPassage {
    OssiaStaffPassage {
        ossia_id: ossia_id.to_owned(),
        host_staff_id: host_staff_id.to_owned(),
        label: "Ossia（简化版）".to_owned(),
        kind: OssiaKind::SimplifiedVersion,
        placement,
        visibility,
        size_preset: OssiaStaffSizePreset::Standard66,
        bracket_style: OssiaBracketStyle::ThinBrace,
        label_placement: OssiaLabelPlacement::AboveOpeningBar,
        alignment_mode: AnchorAlignmentMode::SnapToBarline,
        staff_lines: 5,
        start_bar,
        end_bar,
        start_tick: u64::from(start_bar) * 3840,
        end_tick: u64::from(end_bar + 1) * 3840,
        has_notated_content: true,
        show_opening_clef: true,
        show_opening_key_sig: true,
        show_opening_time_sig: false,
        connect_barlines_to_host: true,
        extra_top_clearance_sp: 0.4,
        extra_bottom_clearance_sp: 0.5,
        manual_gap_override_sp: None,
    }
}

fn sample_system(system_index: u32, start_bar: u32, end_bar: u32) -> SystemBarWindow {
    let mut bar_x_spans_sp = BTreeMap::new();
    let mut x = 10.0;
    for bar in start_bar..=end_bar {
        bar_x_spans_sp.insert(bar, (x, x + 22.0));
        x += 22.0;
    }
    SystemBarWindow {
        system_index,
        start_bar,
        end_bar,
        start_tick: u64::from(start_bar) * 3840,
        end_tick: u64::from(end_bar + 1) * 3840,
        bar_x_spans_sp,
    }
}

#[test]
fn test_scale_spec_validation_rejects_out_of_range_values() {
    let mut spec = CueOssiaScaleSpec::standard();
    assert!(spec.validate().is_ok());

    spec.cue_note_scale = 0.20;
    let err = match spec.validate() {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("提示小音符"));
    assert!(err.contains("缩放比例无效"));

    spec = CueOssiaScaleSpec::standard();
    spec.min_ossia_host_gap_sp = 6.0;
    spec.preferred_ossia_host_gap_sp = 3.0;
    let err_gap = match spec.validate() {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(err_gap.contains("最小间距"));
    assert!(err_gap.contains("推荐间距"));

    spec = CueOssiaScaleSpec::standard();
    spec.staff_space_mm = 4.2;
    let err_mm = match spec.validate() {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(err_mm.contains("毫米"));
}

#[test]
fn test_cue_and_grace_optical_compensation_metrics() {
    let planner = sample_planner();
    let cue_metrics = match planner.compute_cue_glyph_metrics(Some(0.50)) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((cue_metrics.effective_scale - 0.50).abs() < 1e-9);
    assert!(cue_metrics.stem_thickness_sp >= 0.085);
    assert!(cue_metrics.beam_thickness_sp >= 0.34);
    assert!(cue_metrics.staff_line_thickness_sp >= 0.095);
    assert!((cue_metrics.physical_staff_space_mm - 0.875).abs() < 1e-9);

    let grace_metrics = planner.compute_grace_glyph_metrics();
    assert!((grace_metrics.effective_scale - 0.60).abs() < 1e-9);
    assert!(grace_metrics.notehead_width_sp < 1.18);
}

#[test]
fn test_cue_visibility_matrix_across_output_targets() {
    let mut planner = sample_planner();
    assert!(
        planner
            .add_cue_passage(sample_cue(
                "cue_auto_entry",
                CueVisibilityMode::AutoScoreAndPart,
                CueKind::InstrumentalEntry
            ))
            .is_ok()
    );
    assert!(
        planner
            .add_cue_passage(sample_cue(
                "cue_auto_solo",
                CueVisibilityMode::AutoScoreAndPart,
                CueKind::SmallSoloOverlay
            ))
            .is_ok()
    );
    assert!(
        planner
            .add_cue_passage(sample_cue(
                "cue_parts_only",
                CueVisibilityMode::PartsOnly,
                CueKind::VocalEntry
            ))
            .is_ok()
    );
    assert!(
        planner
            .add_cue_passage(sample_cue(
                "cue_hidden",
                CueVisibilityMode::AlwaysHidden,
                CueKind::EditorialHint
            ))
            .is_ok()
    );

    let part_summary = planner.plan_summary(OutputTargetKind::ExtractedPart);
    assert_eq!(part_summary.total_cues, 4);
    assert_eq!(part_summary.visible_cues, 3);

    let score_summary = planner.plan_summary(OutputTargetKind::FullScore);
    assert_eq!(score_summary.visible_cues, 1);

    let condensed = planner.plan_summary(OutputTargetKind::CondensedScore);
    assert_eq!(condensed.visible_cues, 0);

    let decisions = planner.evaluate_cue_visibility(OutputTargetKind::ExtractedPart);
    let entry = match decisions.iter().find(|d| d.cue_id == "cue_auto_entry") {
        Some(d) => d,
        None => {
            assert!(false, "未找到 cue_auto_entry");
            return;
        }
    };
    assert!(entry.visible);
    assert!(entry.show_cue_clef);
    assert!(!entry.suppress_underlying_rest);
    assert!(entry.rest_vertical_offset_sp > 1.0);
}

#[test]
fn test_ossia_validation_and_duplicate_guards() {
    let mut planner = sample_planner();
    let ossia = sample_ossia(
        "ossia_1",
        "piano_rh",
        OssiaPlacement::AboveHost,
        1,
        3,
        OssiaVisibilityMode::AutoWhenNonEmpty,
    );
    assert!(planner.add_ossia_passage(ossia.clone()).is_ok());

    let dup_err = match planner.add_ossia_passage(ossia) {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(dup_err.contains("重复"));

    let missing_host = sample_ossia(
        "ossia_2",
        "unknown_staff",
        OssiaPlacement::AboveHost,
        1,
        2,
        OssiaVisibilityMode::AlwaysVisible,
    );
    let host_err = match planner.add_ossia_passage(missing_host) {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(host_err.contains("宿主谱表"));

    let mut bad_preset = sample_ossia(
        "ossia_3",
        "piano_rh",
        OssiaPlacement::BelowHost,
        1,
        2,
        OssiaVisibilityMode::AlwaysVisible,
    );
    bad_preset.size_preset = OssiaStaffSizePreset::CustomBasisPoints(9500);
    let preset_err = match planner.add_ossia_passage(bad_preset) {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(preset_err.contains("备选谱表"));
}

#[test]
fn test_ossia_system_split_and_courtesy_clefs() {
    let mut planner = sample_planner();
    assert!(
        planner
            .add_ossia_passage(sample_ossia(
                "ossia_long",
                "piano_rh",
                OssiaPlacement::AboveHost,
                2,
                9,
                OssiaVisibilityMode::AlwaysVisible
            ))
            .is_ok()
    );

    let systems = vec![
        sample_system(0, 0, 3),
        sample_system(1, 4, 7),
        sample_system(2, 8, 11),
    ];
    let slices = match planner.split_ossia_across_systems("ossia_long", &systems) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(slices.len(), 3);

    assert!(!slices[0].is_continuation_from_prev);
    assert!(slices[0].continues_to_next);
    assert!(slices[0].show_label);
    assert_eq!(slices[0].start_bar, 2);
    assert_eq!(slices[0].end_bar, 3);

    assert!(slices[1].is_continuation_from_prev);
    assert!(slices[1].continues_to_next);
    assert!(!slices[1].show_label);
    assert!(slices[1].show_courtesy_clef);
    assert!(slices[1].show_courtesy_key_sig);

    assert!(slices[2].is_continuation_from_prev);
    assert!(!slices[2].continues_to_next);
    assert_eq!(slices[2].start_bar, 8);
    assert_eq!(slices[2].end_bar, 9);
}

#[test]
fn test_stacked_ossia_above_and_below_zero_overlap() {
    let mut planner = sample_planner();
    let mut o1 = sample_ossia(
        "ossia_a1",
        "piano_rh",
        OssiaPlacement::AboveHost,
        1,
        3,
        OssiaVisibilityMode::AutoWhenNonEmpty,
    );
    o1.size_preset = OssiaStaffSizePreset::Standard66;
    let mut o2 = sample_ossia(
        "ossia_a2",
        "piano_rh",
        OssiaPlacement::AboveHost,
        1,
        4,
        OssiaVisibilityMode::AutoWhenNonEmpty,
    );
    o2.size_preset = OssiaStaffSizePreset::Compact55;
    let o3 = sample_ossia(
        "ossia_b1",
        "piano_rh",
        OssiaPlacement::BelowHost,
        2,
        4,
        OssiaVisibilityMode::AutoWhenNonEmpty,
    );
    let mut o4_empty = sample_ossia(
        "ossia_hidden_empty",
        "piano_rh",
        OssiaPlacement::BelowHost,
        1,
        2,
        OssiaVisibilityMode::AutoWhenNonEmpty,
    );
    o4_empty.has_notated_content = false;

    assert!(planner.add_ossia_passage(o1).is_ok());
    assert!(planner.add_ossia_passage(o2).is_ok());
    assert!(planner.add_ossia_passage(o3).is_ok());
    assert!(planner.add_ossia_passage(o4_empty).is_ok());
    assert!(
        planner
            .add_cue_passage(sample_cue(
                "cue_in_sys",
                CueVisibilityMode::PartsOnly,
                CueKind::InstrumentalEntry
            ))
            .is_ok()
    );

    let mut hosts = BTreeMap::new();
    hosts.insert(
        "piano_rh".to_owned(),
        HostStaffEnvelope {
            staff_id: "piano_rh".to_owned(),
            staff_lines: 5,
            top_y_sp: 20.0,
            bottom_y_sp: 24.0,
            highest_content_above_sp: 1.0,
            lowest_content_below_sp: 1.2,
        },
    );

    let sys = sample_system(0, 0, 5);
    let report = match planner.compute_system_layout(OutputTargetKind::ExtractedPart, &sys, &hosts)
    {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(report.ossia_layouts.len(), 3);
    assert_eq!(report.visible_cue_ids, vec!["cue_in_sys".to_owned()]);

    let above_a1 = match report
        .ossia_layouts
        .iter()
        .find(|o| o.ossia_id == "ossia_a1")
    {
        Some(x) => x,
        None => {
            assert!(false, "未找到 ossia_a1");
            return;
        }
    };
    let above_a2 = match report
        .ossia_layouts
        .iter()
        .find(|o| o.ossia_id == "ossia_a2")
    {
        Some(x) => x,
        None => {
            assert!(false, "未找到 ossia_a2");
            return;
        }
    };
    let below_b1 = match report
        .ossia_layouts
        .iter()
        .find(|o| o.ossia_id == "ossia_b1")
    {
        Some(x) => x,
        None => {
            assert!(false, "未找到 ossia_b1");
            return;
        }
    };

    assert!(above_a1.bottom_y_sp <= 20.0 - 1.0 - 2.2);
    assert!(above_a2.bottom_y_sp < above_a1.top_y_sp);
    assert!(below_b1.top_y_sp >= 24.0 + 1.2 + 2.2);

    let exp = match report.host_expansions.get("piano_rh") {
        Some(e) => e,
        None => {
            assert!(false, "缺少宿主谱表扩展信息");
            return;
        }
    };
    assert!(exp.extra_above_sp > 8.0);
    assert!(exp.extra_below_sp > 6.0);
    assert_eq!(exp.active_ossia_ids.len(), 3);
}

#[test]
fn test_anchor_alignment_snapping_modes() {
    assert_eq!(
        CueOssiaLayoutPlanner::snap_tick_to_alignment(
            4100,
            3840,
            7680,
            960,
            AnchorAlignmentMode::ExactTick
        ),
        4100
    );
    assert_eq!(
        CueOssiaLayoutPlanner::snap_tick_to_alignment(
            4100,
            3840,
            7680,
            960,
            AnchorAlignmentMode::SnapToBarline
        ),
        3840
    );
    assert_eq!(
        CueOssiaLayoutPlanner::snap_tick_to_alignment(
            7000,
            3840,
            7680,
            960,
            AnchorAlignmentMode::SnapToBarline
        ),
        7680
    );
    assert_eq!(
        CueOssiaLayoutPlanner::snap_tick_to_alignment(
            5200,
            3840,
            7680,
            960,
            AnchorAlignmentMode::SnapToBeat
        ),
        4800
    );
    assert_eq!(
        CueOssiaLayoutPlanner::snap_tick_to_alignment(
            4000,
            3840,
            7680,
            960,
            AnchorAlignmentMode::CenteredInMeasure
        ),
        5760
    );
}
