use super::*;

fn sample_standard_plan() -> ArrangementSectionPlan {
    let mut plan = ArrangementSectionPlan::new(64);
    let intro = SectionMarker::new(
        "sec-intro",
        "前奏 1",
        SectionKind::Intro,
        0,
        8,
        SectionColorTag::for_kind(SectionKind::Intro)
            .ok()
            .unwrap_or_else(|| SectionColorTag {
                r: 0,
                g: 0,
                b: 0,
                label: "占位".to_string(),
            }),
    );
    if let Ok(marker) = intro {
        let _ = plan.add_marker(marker);
    }
    let verse = SectionMarker::new(
        "sec-verse",
        "主歌 1",
        SectionKind::Verse,
        8,
        24,
        SectionColorTag::for_kind(SectionKind::Verse)
            .ok()
            .unwrap_or_else(|| SectionColorTag {
                r: 0,
                g: 0,
                b: 0,
                label: "占位".to_string(),
            }),
    );
    if let Ok(marker) = verse {
        let _ = plan.add_marker(marker);
    }
    let chorus = SectionMarker::new(
        "sec-chorus",
        "副歌 1",
        SectionKind::Chorus,
        24,
        40,
        SectionColorTag::for_kind(SectionKind::Chorus)
            .ok()
            .unwrap_or_else(|| SectionColorTag {
                r: 0,
                g: 0,
                b: 0,
                label: "占位".to_string(),
            }),
    );
    if let Ok(marker) = chorus {
        let _ = plan.add_marker(marker);
    }
    let bridge = SectionMarker::new(
        "sec-bridge",
        "桥段 1",
        SectionKind::Bridge,
        40,
        64,
        SectionColorTag::for_kind(SectionKind::Bridge)
            .ok()
            .unwrap_or_else(|| SectionColorTag {
                r: 0,
                g: 0,
                b: 0,
                label: "占位".to_string(),
            }),
    );
    if let Ok(marker) = bridge {
        let _ = plan.add_marker(marker);
    }
    plan
}

#[test]
fn valid_continuous_plan_passes_all_checks() {
    let plan = sample_standard_plan();
    let report = plan.validate_all();
    assert!(report.is_ok());
    if let Ok(cov) = report {
        assert_eq!(cov.total_duration_ticks, 64);
        assert_eq!(cov.covered_ticks, 64);
        assert!(cov.gaps.is_empty());
        assert!(cov.overlaps.is_empty());
        assert!(cov.is_fully_continuous);
    }
    let counts = plan.count_by_kind();
    assert_eq!(counts.get(&SectionKind::Intro), Some(&1));
    assert_eq!(counts.get(&SectionKind::Verse), Some(&1));
    assert_eq!(counts.get(&SectionKind::Chorus), Some(&1));
    assert_eq!(counts.get(&SectionKind::Bridge), Some(&1));
    assert_eq!(plan.unique_colors().len(), 4);
}

#[test]
fn detects_start_gap_middle_gap_and_end_gap() {
    let mut plan = ArrangementSectionPlan::new(50);
    let m1 = SectionMarker::new(
        "v1",
        "主歌",
        SectionKind::Verse,
        4,
        16,
        SectionColorTag {
            r: 89,
            g: 161,
            b: 79,
            label: "主歌绿".to_string(),
        },
    );
    let m2 = SectionMarker::new(
        "c1",
        "副歌",
        SectionKind::Chorus,
        20,
        40,
        SectionColorTag {
            r: 225,
            g: 87,
            b: 89,
            label: "副歌红".to_string(),
        },
    );
    if let (Ok(a), Ok(b)) = (m1, m2) {
        let _ = plan.add_marker(a);
        let _ = plan.add_marker(b);
    }
    let result = plan.validate_continuous_coverage();
    assert!(result.is_err());
    if let Err(errs) = result {
        assert!(errs.iter().any(|e| matches!(
            e,
            SectionSpecError::TimelineStartUncovered {
                first_start_tick: 4
            }
        )));
        assert!(errs.iter().any(|e| matches!(
            e,
            SectionSpecError::CoverageGap {
                start_tick: 16,
                end_tick: 20
            }
        )));
        assert!(errs.iter().any(|e| matches!(
            e,
            SectionSpecError::TimelineEndUncovered {
                last_end_tick: 40,
                expected_end_tick: 50
            }
        )));
    }
}

#[test]
fn detects_section_overlap() {
    let mut plan = ArrangementSectionPlan::new(32);
    let m1 = SectionMarker::new(
        "s1",
        "前奏",
        SectionKind::Intro,
        0,
        18,
        SectionColorTag {
            r: 78,
            g: 121,
            b: 167,
            label: "前奏蓝".to_string(),
        },
    );
    let m2 = SectionMarker::new(
        "s2",
        "主歌",
        SectionKind::Verse,
        12,
        32,
        SectionColorTag {
            r: 89,
            g: 161,
            b: 79,
            label: "主歌绿".to_string(),
        },
    );
    if let (Ok(a), Ok(b)) = (m1, m2) {
        let _ = plan.add_marker(a);
        let _ = plan.add_marker(b);
    }
    let result = plan.validate_continuous_coverage();
    assert!(result.is_err());
    if let Err(errs) = result {
        assert!(errs.iter().any(|e| matches!(
            e,
            SectionSpecError::SectionOverlap {
                prev_id,
                next_id,
                overlap_ticks: 6
            } if prev_id == "s1" && next_id == "s2"
        )));
    }
}

#[test]
fn color_tag_parsing_and_conflict_validation() {
    assert!(SectionColorTag::from_hex("#ff00aa", "测试标签").is_ok());
    assert!(SectionColorTag::from_hex("ff00aa", "缺少井号").is_err());
    assert!(SectionColorTag::from_hex("#12345", "长度不足").is_err());
    assert!(SectionColorTag::from_hex("#112233", "   ").is_err());

    let c1 = SectionColorTag {
        r: 100,
        g: 100,
        b: 100,
        label: "灰".to_string(),
    };
    let c2 = SectionColorTag {
        r: 120,
        g: 110,
        b: 130,
        label: "浅灰".to_string(),
    };
    assert_eq!(c1.rgb_manhattan_distance(&c2), 60);
    assert!(c1.is_visually_distinct(&c2, 60));
    assert!(!c1.is_visually_distinct(&c2, 61));

    let mut plan = ArrangementSectionPlan::new(16);
    let m1 = SectionMarker::new("a", "前奏", SectionKind::Intro, 0, 8, c1.clone());
    let m2 = SectionMarker::new("b", "主歌", SectionKind::Verse, 8, 16, c1);
    if let (Ok(x), Ok(y)) = (m1, m2) {
        let _ = plan.add_marker(x);
        let _ = plan.add_marker(y);
    }
    let color_check = plan.validate_color_tags();
    assert!(color_check.is_err());
    if let Err(errs) = color_check {
        assert!(errs.iter().any(|e| matches!(
            e,
            SectionSpecError::DuplicateColorConflict { color_hex, .. } if color_hex == "#646464"
        )));
    }
}

#[test]
fn duplicate_section_shifts_following_and_preserves_continuity() {
    let mut plan = sample_standard_plan();
    let created = plan.duplicate_section("sec-chorus", "sec-chorus-copy", "副歌副本", 2, true);
    assert_eq!(
        created,
        Ok(vec![
            "sec-chorus-copy-1".to_string(),
            "sec-chorus-copy-2".to_string()
        ])
    );
    assert_eq!(plan.timeline_end_tick, 96);
    assert_eq!(plan.markers.len(), 6);
    assert_eq!(plan.markers[3].start_tick, 40);
    assert_eq!(plan.markers[3].end_tick, 56);
    assert_eq!(plan.markers[4].start_tick, 56);
    assert_eq!(plan.markers[4].end_tick, 72);
    assert_eq!(plan.markers[5].id, "sec-bridge");
    assert_eq!(plan.markers[5].start_tick, 72);
    assert_eq!(plan.markers[5].end_tick, 96);
    assert!(plan.validate_all().is_ok());
}

#[test]
fn duplicate_section_blocks_shifting_locked_marker() {
    let mut plan = sample_standard_plan();
    plan.markers[3].locked = true;
    let res = plan.duplicate_section("sec-chorus", "sec-chorus-2", "副歌 2", 1, true);
    assert_eq!(
        res,
        Err(SectionSpecError::LockedSectionMutation {
            id: "sec-bridge".to_string()
        })
    );
}

#[test]
fn reorder_sections_recomputes_contiguous_ticks() {
    let mut plan = sample_standard_plan();
    let res = plan.reorder_sections(&["sec-intro", "sec-chorus", "sec-verse", "sec-bridge"]);
    assert!(res.is_ok());
    assert_eq!(plan.markers[0].id, "sec-intro");
    assert_eq!(
        (plan.markers[0].start_tick, plan.markers[0].end_tick),
        (0, 8)
    );
    assert_eq!(plan.markers[1].id, "sec-chorus");
    assert_eq!(
        (plan.markers[1].start_tick, plan.markers[1].end_tick),
        (8, 24)
    );
    assert_eq!(plan.markers[2].id, "sec-verse");
    assert_eq!(
        (plan.markers[2].start_tick, plan.markers[2].end_tick),
        (24, 40)
    );
    assert_eq!(plan.markers[3].id, "sec-bridge");
    assert_eq!(
        (plan.markers[3].start_tick, plan.markers[3].end_tick),
        (40, 64)
    );
    assert!(plan.validate_all().is_ok());
}

#[test]
fn reorder_rejects_invalid_permutation_and_locked_move() {
    let mut plan = sample_standard_plan();
    assert_eq!(
        plan.reorder_sections(&["sec-intro", "sec-verse", "sec-chorus"]),
        Err(SectionSpecError::InvalidReorderPermutation)
    );
    assert_eq!(
        plan.reorder_sections(&["sec-intro", "sec-intro", "sec-chorus", "sec-bridge"]),
        Err(SectionSpecError::InvalidReorderPermutation)
    );
    plan.markers[1].locked = true;
    assert_eq!(
        plan.reorder_sections(&["sec-intro", "sec-chorus", "sec-verse", "sec-bridge"]),
        Err(SectionSpecError::LockedSectionMutation {
            id: "sec-verse".to_string()
        })
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = SectionSpecError::EmptyArrangement;
    let text = format!("{}", err);
    assert!(text.contains("为空"));
    assert!(SectionKind::Intro.is_core_structure());
    assert!(!SectionKind::Outro.is_core_structure());
}
