use super::*;

fn build_demo_score(measure_count: u32) -> FullScoreInput {
    let mut staff_names = BTreeMap::new();
    staff_names.insert(1, "第一小提琴".to_string());
    staff_names.insert(2, "降B调单簧管".to_string());
    staff_names.insert(3, "通奏低音大提琴".to_string());

    let mut vln = Vec::new();
    let mut cl = Vec::new();
    let mut bc = Vec::new();

    for m in 1..=measure_count {
        let mut vm = MeasureContent::active_measure(m, 4, 4, 1, 120.0, 8, 1.4);
        if m == 17 {
            vm.markers.rehearsal_mark = Some("A".to_string());
        }
        if m == 33 {
            vm.markers.rehearsal_mark = Some("B".to_string());
        }
        if m % 16 == 0 {
            vm.barline_end = BarlineKind::Double;
        }
        if m == measure_count {
            vm.barline_end = BarlineKind::Final;
        }
        vln.push(vm);

        let cm = if (5..=14).contains(&m) || (21..=30).contains(&m) {
            let mut r = MeasureContent::rest_measure(m, 4, 4, 1, 120.0);
            if m == 25 {
                r.markers.rehearsal_mark = Some("A2".to_string());
            }
            r
        } else {
            let mut a = MeasureContent::active_measure(m, 4, 4, 1, 120.0, 6, 1.1);
            if m == 17 {
                a.markers.rehearsal_mark = Some("A".to_string());
            }
            if m == 33 {
                a.markers.rehearsal_mark = Some("B".to_string());
            }
            if m == measure_count {
                a.barline_end = BarlineKind::Final;
            }
            a
        };
        cl.push(cm);

        let mut bm = if (10..=15).contains(&m) {
            MeasureContent::rest_measure(m, 4, 4, 1, 120.0)
        } else {
            MeasureContent::active_measure(m, 4, 4, 1, 120.0, 4, 0.9)
        };
        if m == 12 {
            bm.figured_bass_tokens.push(FiguredBassToken {
                beat_offset_ticks: 0,
                intervals: vec![6, 4],
                accidentals_code: "#".to_string(),
                continuation_line: true,
            });
        }
        if m == measure_count {
            bm.barline_end = BarlineKind::Final;
        }
        bc.push(bm);
    }

    let mut measures_by_staff = BTreeMap::new();
    measures_by_staff.insert(1, vln);
    measures_by_staff.insert(2, cl);
    measures_by_staff.insert(3, bc);

    FullScoreInput {
        score_title: "降B大调室内乐协奏曲".to_string(),
        movement_index: 1,
        default_tempo_bpm: 120.0,
        staff_names,
        measures_by_staff,
    }
}

fn clarinet_rule() -> PartExtractionRule {
    PartExtractionRule {
        part_id: "cl_bb".to_string(),
        display_name: "降B调单簧管".to_string(),
        family: InstrumentFamily::Woodwinds,
        source_staves: vec![2],
        target_clef: ClefKind::Treble,
        transposition: TranspositionSpec::b_flat_instrument(),
        allow_divisi_split: false,
        divisi_split_threshold: 2,
        figured_bass_policy: FiguredBassRetentionPolicy::Exclude,
        include_tempo_markings: true,
        include_rehearsal_marks: true,
    }
}

fn continuo_rule() -> PartExtractionRule {
    PartExtractionRule {
        part_id: "continuo".to_string(),
        display_name: "通奏低音".to_string(),
        family: InstrumentFamily::Continuo,
        source_staves: vec![3],
        target_clef: ClefKind::Bass,
        transposition: TranspositionSpec::concert_pitch(),
        allow_divisi_split: false,
        divisi_split_threshold: 2,
        figured_bass_policy: FiguredBassRetentionPolicy::PreserveWithRealizationCue,
        include_tempo_markings: true,
        include_rehearsal_marks: true,
    }
}

#[test]
fn transposition_key_signature_enharmonic_folding() {
    let bb = TranspositionSpec::b_flat_instrument();
    assert_eq!(bb.transpose_key_fifths(0), 2);
    assert_eq!(bb.transpose_key_fifths(5), 7);
    assert_eq!(bb.transpose_key_fifths(6), -4);

    let mut bb_flats = TranspositionSpec::b_flat_instrument();
    bb_flats.prefer_enharmonic_flats = true;
    assert_eq!(bb_flats.transpose_key_fifths(5), -5);
    assert_eq!(bb_flats.transpose_key_fifths(4), -6);

    assert_eq!(TranspositionSpec::f_horn().transpose_key_fifths(-1), 0);
    assert_eq!(
        TranspositionSpec::e_flat_alto_sax().transpose_key_fifths(0),
        3
    );
}

#[test]
fn extract_part_handles_transposition_and_figured_bass_policy() {
    let score = build_demo_score(20);
    let cl_data = extract_part_measures(&score, &clarinet_rule());
    assert!(cl_data.is_ok());
    if let Ok(part) = cl_data {
        assert_eq!(part.summary.total_measures, 20);
        assert_eq!(part.summary.rest_measures, 10);
        assert_eq!(part.summary.active_measures, 10);
        assert_eq!(part.measures[0].written_key_fifths, 3);
        assert_eq!(part.summary.retained_figured_bass_measures, 0);
    }

    let bc_data = extract_part_measures(&score, &continuo_rule());
    assert!(bc_data.is_ok());
    if let Ok(part) = bc_data {
        assert_eq!(part.summary.retained_figured_bass_measures, 1);
        assert!(part.measures[11].needs_realization_cue);
        assert_eq!(part.measures[11].retained_figured_bass.len(), 1);
    }
}

#[test]
fn multi_staff_merge_and_divisi_detection() {
    let mut score = build_demo_score(8);
    if let Some(s1) = score.measures_by_staff.get_mut(&1) {
        s1[3].divisi_voice_count = 3;
        s1[3].barline_end = BarlineKind::RepeatEnd;
    }
    if let Some(s2) = score.measures_by_staff.get_mut(&2) {
        s2[3].barline_end = BarlineKind::RepeatStart;
    }
    let rule = PartExtractionRule {
        part_id: "vln_cl_combo".to_string(),
        display_name: "合并测试声部".to_string(),
        family: InstrumentFamily::Strings,
        source_staves: vec![1, 2],
        target_clef: ClefKind::Treble,
        transposition: TranspositionSpec::concert_pitch(),
        allow_divisi_split: true,
        divisi_split_threshold: 2,
        figured_bass_policy: FiguredBassRetentionPolicy::Exclude,
        include_tempo_markings: true,
        include_rehearsal_marks: true,
    };
    let extracted = extract_part_measures(&score, &rule);
    assert!(extracted.is_ok());
    if let Ok(data) = extracted {
        assert_eq!(data.measures[3].divisi_mode, DivisiMode::DivisiA3);
        assert!(data.measures[3].requires_split_staff);
        assert_eq!(data.measures[3].barline_end, BarlineKind::RepeatBoth);
        assert_eq!(data.summary.divisi_split_measures, 8);
    }
}

#[test]
fn multirest_breaks_at_rehearsal_marks_and_injects_cue() {
    let score = build_demo_score(36);
    let Ok(part) = extract_part_measures(&score, &clarinet_rule()) else {
        return;
    };
    let res = build_multirest_layout(
        &part,
        Some(&score),
        &MultirestConfig::default(),
        &CueConfig::default(),
    );
    assert!(res.is_ok());
    if let Ok(layout) = res {
        assert!(layout.multirest_block_count >= 3);
        assert_eq!(layout.cue_plans.len(), 1);
        let cue = &layout.cue_plans[0];
        assert_eq!(cue.start_measure, 13);
        assert_eq!(cue.end_measure, 14);
        assert_eq!(cue.source_staff_id, 1);
        assert_eq!(cue.preceding_rest_bars, 8);
        assert!(
            layout
                .break_reason_histogram
                .contains_key(&MultirestBreakReason::RehearsalMark)
        );
    }
}

#[test]
fn multirest_respects_figured_bass_and_fermata_breaks() {
    let mut score = build_demo_score(20);
    if let Some(bc) = score.measures_by_staff.get_mut(&3) {
        bc[13].markers.has_fermata = true;
    }
    let Ok(part) = extract_part_measures(&score, &continuo_rule()) else {
        return;
    };
    let mr_cfg = MultirestConfig {
        glyph_style: MultirestGlyphStyle::HybridThreshold,
        church_rest_max_bars: 6,
        ..MultirestConfig::default()
    };
    let cue_cfg = CueConfig {
        enabled: false,
        ..CueConfig::default()
    };
    let res = build_multirest_layout(&part, None, &mr_cfg, &cue_cfg);
    assert!(res.is_ok());
    if let Ok(layout) = res {
        assert!(
            layout
                .break_reason_histogram
                .contains_key(&MultirestBreakReason::FiguredBassPresence)
        );
        assert!(
            layout
                .break_reason_histogram
                .contains_key(&MultirestBreakReason::FermataOnRest)
        );
        let has_church = layout.units.iter().any(|u| {
            matches!(
                u.kind,
                LayoutUnitKind::MultirestBlock {
                    glyph_style: MultirestGlyphStyle::ClassicalChurchRest,
                    ..
                }
            )
        });
        assert!(has_church);
    }
}

#[test]
fn multirest_span_capacity_balanced_splitting() {
    let mut measures = Vec::new();
    for m in 1..=25 {
        measures.push(MeasureContent::rest_measure(m, 4, 4, 0, 100.0));
    }
    let mut by_staff = BTreeMap::new();
    by_staff.insert(1, measures);
    let score = FullScoreInput {
        score_title: "长休止分段测试".to_string(),
        movement_index: 1,
        default_tempo_bpm: 100.0,
        staff_names: BTreeMap::new(),
        measures_by_staff: by_staff,
    };
    let rule = PartExtractionRule {
        part_id: "timp".to_string(),
        display_name: "定音鼓".to_string(),
        family: InstrumentFamily::Percussion,
        source_staves: vec![1],
        target_clef: ClefKind::Bass,
        transposition: TranspositionSpec::concert_pitch(),
        allow_divisi_split: false,
        divisi_split_threshold: 2,
        figured_bass_policy: FiguredBassRetentionPolicy::Exclude,
        include_tempo_markings: true,
        include_rehearsal_marks: true,
    };
    let Ok(part) = extract_part_measures(&score, &rule) else {
        return;
    };
    let mr_cfg = MultirestConfig {
        max_rest_bars_per_span: 12,
        ..MultirestConfig::default()
    };
    let cue_cfg = CueConfig {
        enabled: false,
        ..CueConfig::default()
    };
    let res = build_multirest_layout(&part, None, &mr_cfg, &cue_cfg);
    assert!(res.is_ok());
    if let Ok(layout) = res {
        assert_eq!(layout.multirest_block_count, 3);
        assert_eq!(layout.collapsed_measure_count, 25);
        let counts: Vec<usize> = layout.units.iter().map(|u| u.measure_count).collect();
        assert_eq!(counts, vec![12, 6, 7]);
    }
}

#[test]
fn church_rest_decomposition_covers_all_remainders() {
    let b7 = decompose_church_rest(7);
    assert_eq!(
        (
            b7.longa_four_bar_count,
            b7.breve_two_bar_count,
            b7.whole_one_bar_count
        ),
        (1, 1, 1)
    );
    let b8 = decompose_church_rest(8);
    assert_eq!(
        (
            b8.longa_four_bar_count,
            b8.breve_two_bar_count,
            b8.whole_one_bar_count
        ),
        (2, 0, 0)
    );
    let b3 = decompose_church_rest(3);
    assert_eq!(
        (
            b3.longa_four_bar_count,
            b3.breve_two_bar_count,
            b3.whole_one_bar_count
        ),
        (0, 1, 1)
    );
}

#[test]
fn dp_page_turn_optimizer_prefers_rest_gap_on_recto() {
    let mut measures = Vec::new();
    for m in 1..=96 {
        let mut item = if (41..=44).contains(&m) || (81..=84).contains(&m) {
            MeasureContent::rest_measure(m, 4, 4, 0, 120.0)
        } else {
            MeasureContent::active_measure(m, 4, 4, 0, 120.0, 8, 1.3)
        };
        if m == 96 {
            item.barline_end = BarlineKind::Final;
        }
        measures.push(item);
    }
    let mut by_staff = BTreeMap::new();
    by_staff.insert(1, measures);
    let score = FullScoreInput {
        score_title: "翻页优化交响乐章".to_string(),
        movement_index: 2,
        default_tempo_bpm: 120.0,
        staff_names: BTreeMap::new(),
        measures_by_staff: by_staff,
    };
    let rule = PartExtractionRule {
        part_id: "vln1".to_string(),
        display_name: "第一小提琴".to_string(),
        family: InstrumentFamily::Strings,
        source_staves: vec![1],
        target_clef: ClefKind::Treble,
        transposition: TranspositionSpec::concert_pitch(),
        allow_divisi_split: false,
        divisi_split_threshold: 2,
        figured_bass_policy: FiguredBassRetentionPolicy::Exclude,
        include_tempo_markings: true,
        include_rehearsal_marks: true,
    };
    let mut cfg = PartLayoutPipelineConfig::default();
    cfg.cue.enabled = false;
    cfg.page_turn.usable_page_height_sp = 88.0;
    cfg.page_turn.first_page_header_height_sp = 14.0;
    cfg.page_turn.min_systems_per_page = 3;
    cfg.page_turn.max_systems_per_page = 7;

    let compiled = compile_part_layout_spec(&score, &rule, &cfg);
    assert!(compiled.is_ok());
    if let Ok(artifact) = compiled {
        assert!(artifact.pagination.pages.len() >= 2);
        assert_eq!(artifact.pagination.pages[0].side, PageSide::RectoRight);
        assert_eq!(artifact.pagination.pages[1].side, PageSide::VersoLeft);
        assert_eq!(
            artifact.pagination.pages[1].turn_quality,
            TurnWindowQuality::SpreadNoTurn
        );
        assert!(artifact.summary_headline().contains("第一小提琴"));
    }
}

#[test]
fn forced_turn_triggers_audit_warnings_and_volti_subito() {
    let mut measures = Vec::new();
    for m in 1..=84 {
        measures.push(MeasureContent::active_measure(m, 4, 4, 0, 132.0, 10, 1.6));
    }
    let mut by_staff = BTreeMap::new();
    by_staff.insert(1, measures);
    let score = FullScoreInput {
        score_title: "无休止快板练习曲".to_string(),
        movement_index: 1,
        default_tempo_bpm: 132.0,
        staff_names: BTreeMap::new(),
        measures_by_staff: by_staff,
    };
    let rule = PartExtractionRule {
        part_id: "solo".to_string(),
        display_name: "独奏小提琴".to_string(),
        family: InstrumentFamily::Strings,
        source_staves: vec![1],
        target_clef: ClefKind::Treble,
        transposition: TranspositionSpec::concert_pitch(),
        allow_divisi_split: false,
        divisi_split_threshold: 2,
        figured_bass_policy: FiguredBassRetentionPolicy::Exclude,
        include_tempo_markings: true,
        include_rehearsal_marks: true,
    };
    let mut cfg = PartLayoutPipelineConfig::default();
    cfg.page_turn.usable_page_height_sp = 75.0;
    cfg.page_turn.first_page_header_height_sp = 10.0;
    cfg.page_turn.min_systems_per_page = 3;
    cfg.page_turn.max_systems_per_page = 5;

    let res = compile_part_layout_spec(&score, &rule, &cfg);
    assert!(res.is_ok());
    if let Ok(artifact) = res {
        assert!(artifact.pagination.forced_mid_play_turns >= 1);
        assert_eq!(
            artifact.pagination.pages[0].volti_subito,
            VoltiSubitoFlag::VoltiSubitoUrgent
        );
        assert!(!artifact.audit.warnings_zh.is_empty());
        assert!(artifact.audit.overall_readability_score < 100.0);
    }
}

#[test]
fn batch_compilation_and_multirest_disabled_mode() {
    let score = build_demo_score(48);
    let rules = vec![clarinet_rule(), continuo_rule()];
    let cfg = PartLayoutPipelineConfig::default();
    let batch = compile_all_parts_layout_specs(&score, &rules, &cfg);
    assert!(batch.is_ok());
    if let Ok(map) = batch {
        assert_eq!(map.len(), 2);
        assert!(map.contains_key("cl_bb"));
        assert!(map.contains_key("continuo"));
    }

    let mut no_mr_cfg = PartLayoutPipelineConfig::default();
    no_mr_cfg.multirest.enabled = false;
    let compiled = compile_part_layout_spec(&score, &clarinet_rule(), &no_mr_cfg);
    assert!(compiled.is_ok());
    if let Ok(artifact) = compiled {
        assert_eq!(artifact.multirest.multirest_block_count, 0);
        assert_eq!(artifact.audit.total_layout_units, 48);
    }
}

#[test]
fn verso_first_page_avoids_turn_on_first_spread() {
    let mut measures = Vec::new();
    for m in 1..=72 {
        measures.push(MeasureContent::active_measure(m, 4, 4, 0, 120.0, 8, 1.2));
    }
    let mut by_staff = BTreeMap::new();
    by_staff.insert(1, measures);
    let score = FullScoreInput {
        score_title: "左页起印奏鸣曲".to_string(),
        movement_index: 1,
        default_tempo_bpm: 120.0,
        staff_names: BTreeMap::new(),
        measures_by_staff: by_staff,
    };
    let rule = PartExtractionRule {
        part_id: "flute".to_string(),
        display_name: "长笛".to_string(),
        family: InstrumentFamily::Woodwinds,
        source_staves: vec![1],
        target_clef: ClefKind::Treble,
        transposition: TranspositionSpec::concert_pitch(),
        allow_divisi_split: false,
        divisi_split_threshold: 2,
        figured_bass_policy: FiguredBassRetentionPolicy::Exclude,
        include_tempo_markings: true,
        include_rehearsal_marks: true,
    };
    let mut cfg = PartLayoutPipelineConfig::default();
    cfg.page_turn.first_page_side = PageSide::VersoLeft;
    cfg.page_turn.usable_page_height_sp = 80.0;
    cfg.page_turn.first_page_header_height_sp = 10.0;
    cfg.page_turn.min_systems_per_page = 3;
    cfg.page_turn.max_systems_per_page = 5;

    let res = compile_part_layout_spec(&score, &rule, &cfg);
    assert!(res.is_ok());
    if let Ok(artifact) = res {
        assert_eq!(artifact.pagination.pages[0].side, PageSide::VersoLeft);
        assert_eq!(
            artifact.pagination.pages[0].turn_quality,
            TurnWindowQuality::SpreadNoTurn
        );
        assert_eq!(artifact.pagination.pages[1].side, PageSide::RectoRight);
    }
}

#[test]
fn error_paths_produce_chinese_diagnostics() {
    let mut bad_score = build_demo_score(4);
    bad_score.score_title = "   ".to_string();
    if let Err(e) = bad_score.validate() {
        assert!(e.to_string().contains("总谱标题不能为空"));
    } else {
        assert!(false);
    }

    let score = build_demo_score(4);
    let mut bad_rule = clarinet_rule();
    bad_rule.source_staves = vec![99];
    if let Err(e) = extract_part_measures(&score, &bad_rule) {
        assert!(e.to_string().contains("不存在"));
    } else {
        assert!(false);
    }

    let bad_mr = MultirestConfig {
        min_rest_bars: 1,
        ..MultirestConfig::default()
    };
    if let Err(e) = bad_mr.validate() {
        assert!(e.to_string().contains("多小节休止"));
    } else {
        assert!(false);
    }

    let bad_pt = PageTurnConfig {
        ideal_turn_window_ms: 500.0,
        min_comfortable_turn_ms: 1500.0,
        marginal_turn_window_ms: 800.0,
        ..PageTurnConfig::default()
    };
    if let Err(e) = bad_pt.validate() {
        assert!(e.to_string().contains("翻页分页"));
    } else {
        assert!(false);
    }
}
