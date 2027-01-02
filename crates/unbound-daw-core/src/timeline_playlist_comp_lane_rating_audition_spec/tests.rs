use super::*;

fn sample_range(start_tick: u64, end_tick: u64) -> CompLaneRange {
    CompLaneRange {
        start_tick,
        end_tick,
    }
}

fn build_demo_spec() -> TrackPlaylistCompSpec {
    let mut spec = match TrackPlaylistCompSpec::new("trk_vocal".to_string(), "主唱".to_string()) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            loop {}
        }
    };
    let take1 = match CompLaneEntry::new(
        "lane_01".to_string(),
        "pl_main".to_string(),
        "主唱 Take 1".to_string(),
        1,
        sample_range(0, 3840),
        -32,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构建 Take 1 失败: {err}");
            loop {}
        }
    };
    let take2 = match CompLaneEntry::new(
        "lane_02".to_string(),
        "pl_alt_1".to_string(),
        "主唱 Take 2".to_string(),
        2,
        sample_range(0, 3840),
        -18,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构建 Take 2 失败: {err}");
            loop {}
        }
    };
    let take3 = match CompLaneEntry::new(
        "lane_03".to_string(),
        "pl_alt_2".to_string(),
        "主唱 Take 3".to_string(),
        3,
        sample_range(960, 2880),
        -24,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构建 Take 3 失败: {err}");
            loop {}
        }
    };
    assert!(spec.register_lane(take1).is_ok());
    assert!(spec.register_lane(take2).is_ok());
    assert!(spec.register_lane(take3).is_ok());
    spec
}

#[test]
fn rating_roundtrip_and_ordering() {
    for raw in 0u8..=6u8 {
        let parsed = CompLaneRating::from_stars(raw);
        assert!(parsed.is_ok());
        if let Ok(rating) = parsed {
            assert_eq!(rating.score(), raw);
            assert_eq!(rating.is_rated(), raw > 0);
        }
    }
    assert_eq!(
        CompLaneRating::from_stars(7),
        Err(CompLaneSpecError::InvalidRatingScore { score: 7 })
    );
    assert!(CompLaneRating::FlaggedBest > CompLaneRating::FiveStar);
    assert!(CompLaneRating::ThreeStar > CompLaneRating::Unrated);
}

#[test]
fn range_validation_and_queries() {
    assert_eq!(
        CompLaneRange::new(100, 100),
        Err(CompLaneSpecError::InvalidTickRange {
            start_tick: 100,
            end_tick: 100
        })
    );
    let outer = match CompLaneRange::new(0, 1920) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "外层区间应合法");
            return;
        }
    };
    let inner = match CompLaneRange::new(480, 960) {
        Ok(r) => r,
        Err(_) => {
            assert!(false, "内层区间应合法");
            return;
        }
    };
    assert_eq!(outer.duration_ticks(), 1920);
    assert!(outer.overlaps(&inner));
    assert!(outer.contains_range(&inner));
    assert!(!inner.contains_range(&outer));
    assert!(inner.contains_tick(480));
    assert!(!inner.contains_tick(960));
}

#[test]
fn register_lane_sets_first_as_main_and_rejects_duplicate() {
    let mut spec = build_demo_spec();
    assert_eq!(spec.main_lane_id.as_deref(), Some("lane_01"));
    let dup = match CompLaneEntry::new(
        "lane_01".to_string(),
        "pl_dup".to_string(),
        "重复轨".to_string(),
        9,
        sample_range(0, 480),
        -10,
    ) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "构造测试数据失败");
            return;
        }
    };
    assert_eq!(
        spec.register_lane(dup),
        Err(CompLaneSpecError::DuplicateLaneId {
            lane_id: "lane_01".to_string()
        })
    );
    assert!(spec.validate_invariants().is_ok());
}

#[test]
fn exclusive_and_additive_audition_solo_behavior() {
    let mut spec = build_demo_spec();
    assert_eq!(
        spec.toggle_audition_solo("lane_02", true),
        Ok(vec!["lane_02".to_string()])
    );
    assert_eq!(
        spec.toggle_audition_solo("lane_03", true),
        Ok(vec!["lane_03".to_string()])
    );
    assert_eq!(spec.active_solo_ids.len(), 1);
    assert_eq!(spec.effective_audition_lanes().len(), 1);
    assert_eq!(spec.effective_audition_lanes()[0].lane_id, "lane_03");

    spec.set_solo_mode(AuditionSoloMode::Additive);
    assert_eq!(
        spec.toggle_audition_solo("lane_02", true),
        Ok(vec!["lane_02".to_string(), "lane_03".to_string()])
    );
    assert_eq!(spec.effective_audition_lanes().len(), 2);

    spec.set_solo_mode(AuditionSoloMode::Exclusive);
    assert_eq!(spec.active_solo_ids.len(), 1);
    assert!(spec.validate_invariants().is_ok());

    spec.set_solo_mode(AuditionSoloMode::Off);
    assert!(spec.active_solo_ids.is_empty());
    assert_eq!(
        spec.toggle_audition_solo("lane_02", true),
        Err(CompLaneSpecError::AuditionSoloDisabled)
    );
}

#[test]
fn locked_lane_guards_and_rating_filter() {
    let mut spec = build_demo_spec();
    assert!(spec.set_rating("lane_02", CompLaneRating::FiveStar).is_ok());
    assert!(
        spec.set_rating("lane_03", CompLaneRating::FlaggedBest)
            .is_ok()
    );
    assert!(spec.set_lane_locked("lane_02", true).is_ok());
    assert_eq!(
        spec.set_rating("lane_02", CompLaneRating::OneStar),
        Err(CompLaneSpecError::LaneLocked {
            lane_id: "lane_02".to_string()
        })
    );
    assert_eq!(
        spec.remove_lane("lane_02"),
        Err(CompLaneSpecError::LaneLocked {
            lane_id: "lane_02".to_string()
        })
    );
    assert_eq!(
        spec.remove_lane("lane_01"),
        Err(CompLaneSpecError::CannotRemoveMainLane {
            lane_id: "lane_01".to_string()
        })
    );
    let filtered = spec.lanes_with_min_rating(CompLaneRating::FiveStar);
    assert_eq!(filtered.len(), 2);
    assert_eq!(filtered[0].lane_id, "lane_03");
    assert_eq!(filtered[1].lane_id, "lane_02");
}

#[test]
fn best_candidate_excludes_clipping_and_muted_lanes() {
    let mut spec = build_demo_spec();
    assert!(spec.set_rating("lane_02", CompLaneRating::FiveStar).is_ok());
    assert!(
        spec.set_rating("lane_03", CompLaneRating::FlaggedBest)
            .is_ok()
    );
    if let Some(entry) = spec.lanes.get_mut("lane_03") {
        entry.peak_dbfs_tenths = 5;
    }
    let range = sample_range(0, 1920);
    let best = spec.best_candidate_lane(&range);
    assert_eq!(best.map(|l| l.lane_id.as_str()), Some("lane_02"));

    assert!(spec.set_lane_muted("lane_02", true).is_ok());
    let fallback = spec.best_candidate_lane(&range);
    assert_eq!(fallback.map(|l| l.lane_id.as_str()), Some("lane_01"));
}

#[test]
fn promote_to_main_and_rollback_cycle() {
    let mut spec = build_demo_spec();
    assert!(spec.toggle_audition_solo("lane_02", true).is_ok());
    let promoted = spec.promote_to_main(
        "lane_02",
        LanePromotionPolicy::PreserveSourceAsBackup,
        Some(sample_range(0, 1920)),
        4800,
    );
    assert!(promoted.is_ok());
    assert_eq!(spec.main_lane_id.as_deref(), Some("lane_02"));
    assert!(spec.active_solo_ids.is_empty());
    assert_eq!(spec.promotion_history.len(), 1);
    assert!(spec.validate_invariants().is_ok());

    assert_eq!(
        spec.promote_to_main(
            "lane_02",
            LanePromotionPolicy::ReplaceMainInPlace,
            None,
            5000
        ),
        Err(CompLaneSpecError::MainLaneAlreadySelected {
            lane_id: "lane_02".to_string()
        })
    );

    assert_eq!(
        spec.promote_to_main(
            "lane_03",
            LanePromotionPolicy::CopyRangeOnly,
            Some(sample_range(0, 3840)),
            5100
        ),
        Err(CompLaneSpecError::PromotionRangeOutOfBounds {
            lane_id: "lane_03".to_string(),
            requested_start: 0,
            requested_end: 3840
        })
    );

    let rolled_back = spec.rollback_last_promotion();
    assert!(rolled_back.is_ok());
    assert_eq!(spec.main_lane_id.as_deref(), Some("lane_01"));
    assert!(spec.promotion_history.is_empty());
    assert_eq!(
        spec.rollback_last_promotion(),
        Err(CompLaneSpecError::PromotionHistoryEmpty)
    );
    assert!(spec.validate_invariants().is_ok());
}

#[test]
fn tags_summary_and_chinese_error_messages() {
    let mut spec = build_demo_spec();
    assert!(spec.add_tag("lane_02", "情绪饱满".to_string()).is_ok());
    assert!(spec.set_rating("lane_02", CompLaneRating::FourStar).is_ok());
    assert!(spec.set_lane_locked("lane_03", true).is_ok());
    let summary = spec.build_summary();
    assert_eq!(summary.total_lanes, 3);
    assert_eq!(summary.rated_lanes, 1);
    assert_eq!(summary.unrated_lanes, 2);
    assert_eq!(summary.locked_lanes, 1);
    assert_eq!(summary.highest_rating_score, 4);
    assert_eq!(summary.main_lane_id.as_deref(), Some("lane_01"));
    assert_eq!(spec.remove_tag("lane_02", "情绪饱满"), Ok(true));

    let msg = CompLaneSpecError::MainLaneMissing.to_string();
    assert!(msg.contains("主轨"));
}
