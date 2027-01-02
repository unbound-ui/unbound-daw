use super::{
    CompFragment, CompFragmentId, SoloToggleMode, TakeLaneEntry, TakeLaneId, TakeLaneRankSpecError,
    TakeLaneState, TrackId, TrackTakeLaneRankSpec,
};

fn make_lane(id: u64, rank: u32, label_zh: &str, state: TakeLaneState) -> TakeLaneEntry {
    TakeLaneEntry {
        lane_id: TakeLaneId(id),
        rank,
        label_zh: label_zh.to_string(),
        state,
        locked: false,
    }
}

fn make_fragment(id: u64, lane_id: u64, start_tick: u64, end_tick: u64) -> CompFragment {
    CompFragment {
        fragment_id: CompFragmentId(id),
        lane_id: TakeLaneId(lane_id),
        start_tick,
        end_tick,
        crossfade_in_ticks: 0,
        crossfade_out_ticks: 0,
    }
}

#[test]
fn register_and_rank_ordering_works() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(1), SoloToggleMode::Exclusive);
    spec.register_lane(make_lane(10, 2, "录制轨三", TakeLaneState::Active))?;
    spec.register_lane(make_lane(11, 0, "录制轨一", TakeLaneState::Active))?;
    spec.register_lane(make_lane(12, 1, "录制轨二", TakeLaneState::Active))?;

    let ordered: Vec<u64> = spec
        .lanes_by_rank()
        .into_iter()
        .map(|entry| entry.lane_id.0)
        .collect();
    assert_eq!(ordered, vec![11, 12, 10]);
    assert_eq!(spec.primary_active_lane()?, TakeLaneId(11));
    assert_eq!(spec.revision(), 3);
    Ok(())
}

#[test]
fn register_rejects_empty_label_and_duplicates() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(2), SoloToggleMode::Exclusive);
    let empty_err = spec.register_lane(make_lane(1, 0, "   ", TakeLaneState::Active));
    assert_eq!(
        empty_err,
        Err(TakeLaneRankSpecError::EmptyLaneLabel {
            lane_id: TakeLaneId(1)
        })
    );

    spec.register_lane(make_lane(1, 0, "主唱一", TakeLaneState::Active))?;
    assert_eq!(
        spec.register_lane(make_lane(1, 1, "主唱二", TakeLaneState::Active)),
        Err(TakeLaneRankSpecError::DuplicateLaneId {
            lane_id: TakeLaneId(1)
        })
    );
    assert_eq!(
        spec.register_lane(make_lane(2, 0, "主唱二", TakeLaneState::Active)),
        Err(TakeLaneRankSpecError::DuplicateRank { rank: 0 })
    );
    Ok(())
}

#[test]
fn move_lane_rank_reorders_contiguously() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(3), SoloToggleMode::Exclusive);
    spec.register_lane(make_lane(1, 0, "第一遍", TakeLaneState::Active))?;
    spec.register_lane(make_lane(2, 1, "第二遍", TakeLaneState::Active))?;
    spec.register_lane(make_lane(3, 2, "第三遍", TakeLaneState::Active))?;

    spec.move_lane_rank(TakeLaneId(3), 0)?;
    let ordered: Vec<(u64, u32)> = spec
        .lanes_by_rank()
        .into_iter()
        .map(|entry| (entry.lane_id.0, entry.rank))
        .collect();
    assert_eq!(ordered, vec![(3, 0), (1, 1), (2, 2)]);
    assert_eq!(spec.primary_active_lane()?, TakeLaneId(3));

    assert_eq!(
        spec.move_lane_rank(TakeLaneId(1), 5),
        Err(TakeLaneRankSpecError::RankOutOfBounds {
            requested: 5,
            max_rank: 2
        })
    );
    Ok(())
}

#[test]
fn exclusive_and_additive_solo_toggle() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(4), SoloToggleMode::Exclusive);
    spec.register_lane(make_lane(1, 0, "轨一", TakeLaneState::Active))?;
    spec.register_lane(make_lane(2, 1, "轨二", TakeLaneState::Active))?;
    spec.register_lane(make_lane(3, 2, "轨三", TakeLaneState::Active))?;

    assert!(spec.toggle_solo(TakeLaneId(2))?);
    assert_eq!(spec.effective_ranked_lanes(), vec![TakeLaneId(2)]);

    assert!(spec.toggle_solo(TakeLaneId(3))?);
    assert_eq!(spec.effective_ranked_lanes(), vec![TakeLaneId(3)]);

    spec.set_solo_mode(SoloToggleMode::Additive);
    assert!(spec.toggle_solo(TakeLaneId(1))?);
    assert_eq!(
        spec.effective_ranked_lanes(),
        vec![TakeLaneId(1), TakeLaneId(3)]
    );

    assert!(!spec.toggle_solo(TakeLaneId(1))?);
    assert_eq!(spec.effective_ranked_lanes(), vec![TakeLaneId(3)]);
    Ok(())
}

#[test]
fn locked_and_archived_lanes_are_protected() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(5), SoloToggleMode::Exclusive);
    spec.register_lane(TakeLaneEntry {
        lane_id: TakeLaneId(1),
        rank: 0,
        label_zh: "锁定轨".to_string(),
        state: TakeLaneState::Active,
        locked: true,
    })?;
    spec.register_lane(make_lane(2, 1, "归档轨", TakeLaneState::Archived))?;

    assert_eq!(
        spec.toggle_solo(TakeLaneId(1)),
        Err(TakeLaneRankSpecError::LaneLocked {
            lane_id: TakeLaneId(1)
        })
    );
    assert_eq!(
        spec.move_lane_rank(TakeLaneId(1), 1),
        Err(TakeLaneRankSpecError::LaneLocked {
            lane_id: TakeLaneId(1)
        })
    );
    assert_eq!(
        spec.toggle_solo(TakeLaneId(2)),
        Err(TakeLaneRankSpecError::LaneArchived {
            lane_id: TakeLaneId(2)
        })
    );
    assert_eq!(
        spec.add_fragment(make_fragment(100, 2, 0, 480)),
        Err(TakeLaneRankSpecError::LaneArchived {
            lane_id: TakeLaneId(2)
        })
    );
    Ok(())
}

#[test]
fn seamless_coverage_passes_when_contiguous() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(6), SoloToggleMode::Exclusive);
    spec.register_lane(make_lane(1, 0, "轨一", TakeLaneState::Active))?;
    spec.register_lane(make_lane(2, 1, "轨二", TakeLaneState::Active))?;
    spec.add_fragment(make_fragment(10, 1, 0, 480))?;
    spec.add_fragment(make_fragment(11, 2, 480, 960))?;
    spec.add_fragment(make_fragment(12, 1, 960, 1440))?;

    let report = spec.assert_seamless_coverage(0, 1440)?;
    assert!(report.is_seamless);
    assert_eq!(report.covered_ticks, 1440);
    assert!(report.gaps.is_empty());
    assert!(report.overlaps.is_empty());
    Ok(())
}

#[test]
fn coverage_detects_gaps_and_overlaps() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(7), SoloToggleMode::Exclusive);
    spec.register_lane(make_lane(1, 0, "轨一", TakeLaneState::Active))?;
    spec.register_lane(make_lane(2, 1, "轨二", TakeLaneState::Active))?;
    spec.add_fragment(make_fragment(10, 1, 0, 400))?;
    spec.add_fragment(make_fragment(11, 2, 500, 960))?;
    spec.add_fragment(make_fragment(12, 1, 900, 1200))?;

    let report = spec.validate_seamless_coverage(0, 1200)?;
    assert!(!report.is_seamless);
    assert_eq!(report.gaps.len(), 1);
    assert_eq!(report.gaps[0].start_tick, 400);
    assert_eq!(report.gaps[0].end_tick, 500);
    assert_eq!(report.overlaps.len(), 1);
    assert_eq!(report.overlaps[0].start_tick, 900);
    assert_eq!(report.overlaps[0].end_tick, 960);

    assert_eq!(
        spec.assert_seamless_coverage(0, 1200),
        Err(TakeLaneRankSpecError::CoverageGapDetected {
            start_tick: 400,
            end_tick: 500
        })
    );
    Ok(())
}

#[test]
fn resolve_active_timeline_prefers_higher_rank() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(8), SoloToggleMode::Exclusive);
    spec.register_lane(make_lane(1, 0, "主优轨", TakeLaneState::Active))?;
    spec.register_lane(make_lane(2, 1, "备选轨", TakeLaneState::Active))?;
    spec.add_fragment(make_fragment(1, 2, 0, 1000))?;
    spec.add_fragment(make_fragment(2, 1, 300, 700))?;

    let segments = spec.resolve_active_timeline(0, 1000)?;
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[0].start_tick, 0);
    assert_eq!(segments[0].end_tick, 300);
    assert_eq!(segments[0].lane_id, TakeLaneId(2));
    assert_eq!(segments[1].start_tick, 300);
    assert_eq!(segments[1].end_tick, 700);
    assert_eq!(segments[1].lane_id, TakeLaneId(1));
    assert_eq!(segments[2].start_tick, 700);
    assert_eq!(segments[2].end_tick, 1000);
    assert_eq!(segments[2].lane_id, TakeLaneId(2));
    Ok(())
}

#[test]
fn crossfade_validation_and_chinese_errors() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(9), SoloToggleMode::Exclusive);
    spec.register_lane(make_lane(1, 0, "人声轨", TakeLaneState::Active))?;
    let err = spec.add_fragment(CompFragment {
        fragment_id: CompFragmentId(77),
        lane_id: TakeLaneId(1),
        start_tick: 0,
        end_tick: 100,
        crossfade_in_ticks: 60,
        crossfade_out_ticks: 60,
    });
    assert_eq!(
        err,
        Err(TakeLaneRankSpecError::InvalidCrossfadeLength {
            fragment_id: CompFragmentId(77),
            duration: 100,
            fade_sum: 120
        })
    );
    if let Err(msg) = err {
        let rendered = msg.to_string();
        assert!(rendered.contains("剪辑碎片"));
        assert!(rendered.contains("淡化总长度"));
    }
    assert_eq!(TrackTakeLaneRankSpec::max_take_lanes(), 64);
    assert_eq!(TrackTakeLaneRankSpec::max_comp_fragments(), 4096);
    Ok(())
}

#[test]
fn muted_lanes_excluded_and_solo_overrides_rank() -> Result<(), Box<dyn std::error::Error>> {
    let mut spec = TrackTakeLaneRankSpec::new(TrackId(10), SoloToggleMode::Exclusive);
    spec.register_lane(make_lane(1, 0, "静音轨", TakeLaneState::Muted))?;
    spec.register_lane(make_lane(2, 1, "活跃轨", TakeLaneState::Active))?;
    spec.register_lane(make_lane(3, 2, "低优独奏轨", TakeLaneState::Active))?;

    assert_eq!(spec.primary_active_lane()?, TakeLaneId(2));
    spec.toggle_solo(TakeLaneId(3))?;
    assert_eq!(spec.primary_active_lane()?, TakeLaneId(3));

    spec.set_lane_state(TakeLaneId(1), TakeLaneState::Muted)?;
    spec.set_lane_state(TakeLaneId(2), TakeLaneState::Muted)?;
    spec.set_lane_state(TakeLaneId(3), TakeLaneState::Muted)?;
    assert_eq!(
        spec.primary_active_lane(),
        Err(TakeLaneRankSpecError::NoActiveLaneAvailable)
    );
    Ok(())
}
