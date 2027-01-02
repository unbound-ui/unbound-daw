use super::{
    ClipAnchorMode, ClipId, ClipStretchPolicy, RoundingStrategy, TempoCurveKind, TempoMap,
    TimebaseMode, TrackId, TrackTimebaseEngine, TrackTimebaseError,
};

#[test]
fn constant_tempo_roundtrip_exact() {
    let map = match TempoMap::constant(120_000) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    let s1 = map.tick_to_sample(960, 48_000, 960, RoundingStrategy::Nearest);
    assert_eq!(s1, Ok(24_000));
    let t1 = map.sample_to_tick(24_000, 48_000, 960, RoundingStrategy::Nearest);
    assert_eq!(t1, Ok(960));
    let s4 = map.tick_to_sample(3840, 48_000, 960, RoundingStrategy::Nearest);
    assert_eq!(s4, Ok(96_000));
    let t4 = map.sample_to_tick(96_000, 48_000, 960, RoundingStrategy::Nearest);
    assert_eq!(t4, Ok(3840));
}

#[test]
fn rounding_strategies_behave_deterministically() {
    let map = match TempoMap::constant(127_000) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    let floor_s = match map.tick_to_sample(500, 44_100, 960, RoundingStrategy::Floor) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let near_s = match map.tick_to_sample(500, 44_100, 960, RoundingStrategy::Nearest) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let ceil_s = match map.tick_to_sample(500, 44_100, 960, RoundingStrategy::Ceil) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(floor_s <= near_s);
    assert!(near_s <= ceil_s);
    assert!(ceil_s - floor_s <= 1);
}

#[test]
fn tempo_validation_errors_are_simplified_chinese() {
    let err_bpm = TempoMap::constant(10_000);
    assert!(matches!(
        err_bpm,
        Err(TrackTimebaseError::InvalidBpmMilli(10_000))
    ));
    if let Err(err) = err_bpm {
        assert!(err.to_string().contains("速度值"));
    }
    let err_empty = TempoMap::from_nodes(Vec::new());
    assert_eq!(err_empty, Err(TrackTimebaseError::EmptyTempoMap));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("速度映射不能为空"));
    }
    let err_zero = TempoMap::from_nodes(vec![(960, 120_000, TempoCurveKind::Step)]);
    assert_eq!(err_zero, Err(TrackTimebaseError::TempoMapMissingZeroTick));
    if let Err(err) = err_zero {
        assert!(err.to_string().contains("零刻度"));
    }
}

#[test]
fn step_tempo_map_piecewise_conversion() {
    let map = match TempoMap::from_nodes(vec![
        (0, 120_000, TempoCurveKind::Step),
        (1920, 60_000, TempoCurveKind::Step),
    ]) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    let s_mid = map.tick_to_sample(1920, 48_000, 960, RoundingStrategy::Nearest);
    assert_eq!(s_mid, Ok(48_000));
    let s_end = map.tick_to_sample(3840, 48_000, 960, RoundingStrategy::Nearest);
    assert_eq!(s_end, Ok(144_000));
    let t_back = map.sample_to_tick(144_000, 48_000, 960, RoundingStrategy::Nearest);
    assert_eq!(t_back, Ok(3840));
    assert_eq!(map.bpm_milli_at_tick(1000), Ok(120_000));
    assert_eq!(map.bpm_milli_at_tick(2000), Ok(60_000));
}

#[test]
fn linear_ramp_tempo_map_roundtrip() {
    let map = match TempoMap::from_nodes(vec![
        (0, 60_000, TempoCurveKind::LinearRamp),
        (3840, 120_000, TempoCurveKind::Step),
    ]) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    let mid_bpm = match map.bpm_milli_at_tick(1920) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(mid_bpm, 90_000);
    let samples = match map.tick_to_sample(3840, 48_000, 960, RoundingStrategy::Nearest) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(samples > 96_000 && samples < 192_000);
    let tick_back = match map.sample_to_tick(samples, 48_000, 960, RoundingStrategy::Nearest) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(tick_back.abs_diff(3840) <= 1);
    let s_half = match map.tick_to_sample(1920, 48_000, 960, RoundingStrategy::Nearest) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let t_half = match map.sample_to_tick(s_half, 48_000, 960, RoundingStrategy::Nearest) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(t_half.abs_diff(1920) <= 1);
}

#[test]
fn switch_track_timebase_is_non_destructive_at_current_tempo() {
    let mut engine = match TrackTimebaseEngine::new(48_000, 960, 120_000, RoundingStrategy::Nearest)
    {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let track_id = TrackId(1);
    let clip_id = ClipId(10);
    assert!(
        engine
            .add_track(track_id, String::from("主唱轨"), TimebaseMode::Musical)
            .is_ok()
    );
    assert!(
        engine
            .add_clip_from_ticks(
                track_id,
                clip_id,
                String::from("主歌第一句"),
                960,
                2880,
                ClipAnchorMode::InheritTrack,
                ClipStretchPolicy::FollowTimebaseStretch,
            )
            .is_ok()
    );
    let report = match engine.switch_track_timebase(track_id, TimebaseMode::Linear) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(report.reanchored_linear_count, 1);
    assert_eq!(report.moved_clip_count, 0);
    let clip = engine
        .tracks()
        .get(&track_id)
        .and_then(|t| t.clips.get(&clip_id));
    assert!(clip.is_some());
    if let Some(c) = clip {
        assert_eq!(c.tick_start, 960);
        assert_eq!(c.tick_end, 2880);
        assert_eq!(c.sample_start, 24_000);
        assert_eq!(c.sample_end, 72_000);
    }
    let noop_report = engine.switch_track_timebase(track_id, TimebaseMode::Linear);
    assert_eq!(noop_report.map(|r| r.records.len()), Ok(0));
}

#[test]
fn tempo_change_reanchors_musical_and_linear_tracks_correctly() {
    let mut engine = match TrackTimebaseEngine::new(48_000, 960, 120_000, RoundingStrategy::Nearest)
    {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let musical_track = TrackId(1);
    let linear_track = TrackId(2);
    let locked_track = TrackId(3);

    assert!(
        engine
            .add_track(musical_track, String::from("鼓组"), TimebaseMode::Musical)
            .is_ok()
    );
    assert!(
        engine
            .add_track(linear_track, String::from("旁白"), TimebaseMode::Linear)
            .is_ok()
    );
    assert!(
        engine
            .add_track(
                locked_track,
                String::from("锁定参考轨"),
                TimebaseMode::Musical
            )
            .is_ok()
    );

    assert!(
        engine
            .add_clip_from_ticks(
                musical_track,
                ClipId(101),
                String::from("副歌鼓循环"),
                1920,
                3840,
                ClipAnchorMode::InheritTrack,
                ClipStretchPolicy::FollowTimebaseStretch,
            )
            .is_ok()
    );
    assert!(
        engine
            .add_clip_from_ticks(
                musical_track,
                ClipId(102),
                String::from("底鼓单发"),
                1920,
                2880,
                ClipAnchorMode::InheritTrack,
                ClipStretchPolicy::PreserveSourceDuration,
            )
            .is_ok()
    );
    assert!(
        engine
            .add_clip_from_samples(
                linear_track,
                ClipId(201),
                String::from("环境对白"),
                48_000,
                96_000,
                ClipAnchorMode::InheritTrack,
                ClipStretchPolicy::FollowTimebaseStretch,
            )
            .is_ok()
    );
    assert!(
        engine
            .add_clip_from_ticks(
                locked_track,
                ClipId(301),
                String::from("参考节拍"),
                1920,
                3840,
                ClipAnchorMode::InheritTrack,
                ClipStretchPolicy::FollowTimebaseStretch,
            )
            .is_ok()
    );
    assert!(engine.set_track_locked(locked_track, true).is_ok());

    let new_map = match TempoMap::constant(60_000) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    let report = match engine.apply_tempo_map_change(String::from("全局降速至 60 BPM"), new_map)
    {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(report.reanchored_musical_count, 2);
    assert_eq!(report.reanchored_linear_count, 1);
    assert_eq!(report.skipped_locked_clip_count, 1);
    assert!(report.skipped_locked_tracks.contains(&locked_track));

    if let Some(c) = engine
        .tracks()
        .get(&musical_track)
        .and_then(|t| t.clips.get(&ClipId(101)))
    {
        assert_eq!(c.tick_start, 1920);
        assert_eq!(c.tick_end, 3840);
        assert_eq!(c.sample_start, 96_000);
        assert_eq!(c.sample_end, 192_000);
    } else {
        assert!(false, "缺少片段 101");
    }

    if let Some(c) = engine
        .tracks()
        .get(&musical_track)
        .and_then(|t| t.clips.get(&ClipId(102)))
    {
        assert_eq!(c.tick_start, 1920);
        assert_eq!(c.sample_start, 96_000);
        assert_eq!(c.sample_duration(), 24_000);
        assert_eq!(c.tick_end, 2400);
    } else {
        assert!(false, "缺少片段 102");
    }

    if let Some(c) = engine
        .tracks()
        .get(&linear_track)
        .and_then(|t| t.clips.get(&ClipId(201)))
    {
        assert_eq!(c.sample_start, 48_000);
        assert_eq!(c.sample_end, 96_000);
        assert_eq!(c.tick_start, 960);
        assert_eq!(c.tick_end, 1920);
    } else {
        assert!(false, "缺少片段 201");
    }

    if let Some(c) = engine
        .tracks()
        .get(&locked_track)
        .and_then(|t| t.clips.get(&ClipId(301)))
    {
        assert_eq!(c.sample_start, 48_000);
        assert_eq!(c.sample_end, 96_000);
        assert_eq!(c.tick_start, 1920);
        assert_eq!(c.tick_end, 3840);
    } else {
        assert!(false, "缺少片段 301");
    }

    assert!(engine.verify_invariants().is_ok());
}

#[test]
fn clip_anchor_override_and_pinned_take_precedence() {
    let mut engine = match TrackTimebaseEngine::new(48_000, 960, 120_000, RoundingStrategy::Nearest)
    {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let track_id = TrackId(1);
    assert!(
        engine
            .add_track(track_id, String::from("混合轨"), TimebaseMode::Musical)
            .is_ok()
    );
    assert!(
        engine
            .add_clip_from_ticks(
                track_id,
                ClipId(1),
                String::from("强制线性音效"),
                1920,
                3840,
                ClipAnchorMode::ForceLinear,
                ClipStretchPolicy::FollowTimebaseStretch,
            )
            .is_ok()
    );
    assert!(
        engine
            .add_clip_from_ticks(
                track_id,
                ClipId(2),
                String::from("固定位置片头"),
                960,
                1920,
                ClipAnchorMode::InheritTrack,
                ClipStretchPolicy::FollowTimebaseStretch,
            )
            .is_ok()
    );
    assert!(engine.set_clip_pinned(track_id, ClipId(2), true).is_ok());

    let new_map = match TempoMap::constant(240_000) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    let report = match engine.apply_tempo_map_change(String::from("倍速测试"), new_map) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(report.reanchored_linear_count, 1);
    assert_eq!(report.skipped_locked_clip_count, 1);

    if let Some(c) = engine
        .tracks()
        .get(&track_id)
        .and_then(|t| t.clips.get(&ClipId(1)))
    {
        assert_eq!(c.sample_start, 48_000);
        assert_eq!(c.sample_end, 96_000);
        assert_eq!(c.tick_start, 3840);
        assert_eq!(c.tick_end, 7680);
    }
    if let Some(c) = engine
        .tracks()
        .get(&track_id)
        .and_then(|t| t.clips.get(&ClipId(2)))
    {
        assert_eq!(c.tick_start, 960);
        assert_eq!(c.sample_start, 24_000);
    }
}

#[test]
fn undo_redo_tempo_change_is_byte_exact() {
    let mut engine = match TrackTimebaseEngine::new(48_000, 960, 120_000, RoundingStrategy::Nearest)
    {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let track_id = TrackId(7);
    assert!(
        engine
            .add_track(track_id, String::from("贝斯"), TimebaseMode::Musical)
            .is_ok()
    );
    assert!(
        engine
            .add_clip_from_ticks(
                track_id,
                ClipId(77),
                String::from("低音走线"),
                960,
                4800,
                ClipAnchorMode::InheritTrack,
                ClipStretchPolicy::FollowTimebaseStretch,
            )
            .is_ok()
    );
    let initial_tracks = engine.tracks().clone();
    let initial_map = engine.tempo_map().clone();

    let fast_map = match TempoMap::constant(150_000) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(
        engine
            .apply_tempo_map_change(String::from("提速至 150 BPM"), fast_map.clone())
            .is_ok()
    );
    assert_eq!(engine.undo_len(), 1);
    assert_eq!(engine.redo_len(), 0);
    let changed_tracks = engine.tracks().clone();
    assert_ne!(changed_tracks, initial_tracks);

    let undone = engine.undo_last_tempo_change();
    assert_eq!(undone, Ok(String::from("提速至 150 BPM")));
    assert_eq!(engine.tracks(), &initial_tracks);
    assert_eq!(engine.tempo_map(), &initial_map);

    let redone = engine.redo_last_tempo_change();
    assert_eq!(redone, Ok(String::from("提速至 150 BPM")));
    assert_eq!(engine.tracks(), &changed_tracks);
    assert_eq!(engine.tempo_map(), &fast_map);
}

#[test]
fn scale_region_bpm_and_labels_zh() {
    let mut map = match TempoMap::from_nodes(vec![
        (0, 120_000, TempoCurveKind::Step),
        (960, 100_000, TempoCurveKind::Step),
        (3840, 140_000, TempoCurveKind::Step),
    ]) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    let updated = map.scale_region_bpm(960, 3840, 3, 2);
    assert_eq!(updated, Ok(1));
    assert_eq!(map.bpm_milli_at_tick(0), Ok(120_000));
    assert_eq!(map.bpm_milli_at_tick(960), Ok(150_000));
    assert_eq!(map.bpm_milli_at_tick(3840), Ok(140_000));

    assert_eq!(
        map.remove_node(0),
        Err(TrackTimebaseError::CannotRemoveZeroTempoNode)
    );
    assert!(map.remove_node(960).is_ok());
    assert_eq!(map.node_count(), 2);

    assert_eq!(TimebaseMode::Musical.label_zh(), "音乐时间基准");
    assert_eq!(TimebaseMode::Linear.label_zh(), "线性时间基准");
    assert_eq!(ClipAnchorMode::ForceLinear.label_zh(), "强制线性基准");
    assert_eq!(
        ClipStretchPolicy::PreserveSourceDuration.label_zh(),
        "保持源时长"
    );
    assert_eq!(TempoCurveKind::LinearRamp.label_zh(), "线性渐变变速");
    assert_eq!(RoundingStrategy::Nearest.label_zh(), "四舍五入");
}

#[test]
fn preview_does_not_mutate_engine_state() {
    let mut engine = match TrackTimebaseEngine::new(48_000, 960, 120_000, RoundingStrategy::Nearest)
    {
        Ok(e) => e,
        Err(err) => return assert!(false, "{err}"),
    };
    let track_id = TrackId(1);
    assert!(
        engine
            .add_track(track_id, String::from("合成器"), TimebaseMode::Musical)
            .is_ok()
    );
    assert!(
        engine
            .add_clip_from_ticks(
                track_id,
                ClipId(1),
                String::from("主旋律"),
                1920,
                3840,
                ClipAnchorMode::InheritTrack,
                ClipStretchPolicy::FollowTimebaseStretch,
            )
            .is_ok()
    );
    let before = engine.tracks().clone();
    let new_map = match TempoMap::constant(90_000) {
        Ok(m) => m,
        Err(err) => return assert!(false, "{err}"),
    };
    let preview = match engine.preview_tempo_map_change(&new_map) {
        Ok(r) => r,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(preview.moved_clip_count, 1);
    assert_eq!(engine.tracks(), &before);
    assert_eq!(engine.undo_len(), 0);
}
