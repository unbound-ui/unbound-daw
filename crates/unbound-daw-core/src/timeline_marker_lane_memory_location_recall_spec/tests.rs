use std::collections::BTreeSet;

use super::{
    MarkerForm, MemoryLocation, MemoryLocationError, MemoryLocationRegistry, MemoryLocationSlot,
    RecallMask, RenumberConflictPolicy, TempoMap, TempoPoint, TimebaseAnchor,
    TrackVisibilityBinding, ViewportZoomState,
};

fn sample_zoom() -> ViewportZoomState {
    ViewportZoomState {
        scroll_start_samples: 48_000,
        visible_duration_samples: 480_000,
        pixels_per_second_milli: 120_000,
        vertical_scroll_px: 24,
    }
}

fn sample_tracks() -> TrackVisibilityBinding {
    let mut visible_track_ids = BTreeSet::new();
    visible_track_ids.insert(1);
    visible_track_ids.insert(2);
    visible_track_ids.insert(5);
    let mut collapsed_track_ids = BTreeSet::new();
    collapsed_track_ids.insert(2);
    TrackVisibilityBinding {
        visible_track_ids,
        collapsed_track_ids,
        lane_height_px: 72,
    }
}

#[test]
fn slot_bounds_are_enforced_from_1_to_999() {
    assert_eq!(
        MemoryLocationSlot::new(0),
        Err(MemoryLocationError::InvalidSlotNumber {
            value: 0,
            min: 1,
            max: 999,
        })
    );
    assert_eq!(
        MemoryLocationSlot::new(1000),
        Err(MemoryLocationError::InvalidSlotNumber {
            value: 1000,
            min: 1,
            max: 999,
        })
    );
    assert_eq!(MemoryLocationSlot::new(1).map(|s| s.number()), Ok(1));
    assert_eq!(MemoryLocationSlot::new(999).map(|s| s.number()), Ok(999));
    assert_eq!(MemoryLocationSlot::min_number(), 1);
    assert_eq!(MemoryLocationSlot::max_number(), 999);
}

#[test]
fn duplicate_slot_insertion_is_rejected() -> Result<(), MemoryLocationError> {
    let mut registry = MemoryLocationRegistry::new();
    let slot = MemoryLocationSlot::new(12)?;
    let first = MemoryLocation::new(
        slot,
        "前奏".to_string(),
        TimebaseAnchor::MusicalTicks,
        0,
        0,
        MarkerForm::Point,
        None,
        None,
    )?;
    let duplicate = MemoryLocation::new(
        slot,
        "副歌".to_string(),
        TimebaseAnchor::AbsoluteSamples,
        96_000,
        1_920,
        MarkerForm::Point,
        None,
        None,
    )?;
    registry.insert(first)?;
    assert_eq!(
        registry.insert(duplicate),
        Err(MemoryLocationError::SlotAlreadyOccupied { slot: 12 })
    );
    assert_eq!(registry.len(), 1);
    Ok(())
}

#[test]
fn point_and_range_markers_recall_with_viewport_and_tracks() -> Result<(), MemoryLocationError> {
    let tempo = TempoMap::constant(48_000, 960, 120_000)?;
    let mut registry = MemoryLocationRegistry::new();
    let point_slot = MemoryLocationSlot::new(5)?;
    let range_slot = MemoryLocationSlot::new(6)?;

    let point = MemoryLocation::new(
        point_slot,
        "进唱点".to_string(),
        TimebaseAnchor::MusicalTicks,
        96_000,
        3_840,
        MarkerForm::Point,
        Some(sample_zoom()),
        Some(sample_tracks()),
    )?;
    let range_form = MarkerForm::range_from_ticks(3_840, 1_920, &tempo)?;
    let range = MemoryLocation::new(
        range_slot,
        "主歌段落".to_string(),
        TimebaseAnchor::MusicalTicks,
        96_000,
        3_840,
        range_form,
        Some(sample_zoom()),
        Some(sample_tracks()),
    )?;
    registry.insert(point)?;
    registry.insert(range)?;

    let point_outcome = registry.recall(point_slot, RecallMask::all())?;
    assert_eq!(point_outcome.playhead_samples, Some(96_000));
    assert_eq!(point_outcome.range_selection_samples, None);
    assert_eq!(point_outcome.viewport_zoom, Some(sample_zoom()));
    assert_eq!(point_outcome.track_visibility, Some(sample_tracks()));

    let range_outcome = registry.recall(range_slot, RecallMask::all())?;
    assert_eq!(range_outcome.playhead_samples, Some(96_000));
    assert_eq!(
        range_outcome.range_selection_samples,
        Some((96_000, 144_000))
    );
    assert_eq!(range_outcome.viewport_zoom, Some(sample_zoom()));
    assert_eq!(range_outcome.track_visibility, Some(sample_tracks()));

    let pos_only = registry.recall(range_slot, RecallMask::position_only())?;
    assert_eq!(pos_only.playhead_samples, Some(96_000));
    assert_eq!(pos_only.range_selection_samples, None);
    assert_eq!(pos_only.viewport_zoom, None);
    assert_eq!(pos_only.track_visibility, None);
    Ok(())
}

#[test]
fn invalid_metadata_and_bindings_return_chinese_errors() -> Result<(), MemoryLocationError> {
    let tempo = TempoMap::constant(48_000, 960, 120_000)?;
    let slot = MemoryLocationSlot::new(1)?;

    assert_eq!(
        MarkerForm::range_from_samples(0, 0, &tempo),
        Err(MemoryLocationError::ZeroLengthRange)
    );
    assert_eq!(
        MarkerForm::range_from_ticks(0, 0, &tempo),
        Err(MemoryLocationError::ZeroLengthRange)
    );

    let err_empty = MemoryLocation::new(
        slot,
        "   ".to_string(),
        TimebaseAnchor::MusicalTicks,
        0,
        0,
        MarkerForm::Point,
        None,
        None,
    );
    assert_eq!(err_empty, Err(MemoryLocationError::EmptyName));

    let mut bad_tracks = sample_tracks();
    bad_tracks.collapsed_track_ids.insert(99);
    let err_track = MemoryLocation::new(
        slot,
        "无效轨道绑定".to_string(),
        TimebaseAnchor::MusicalTicks,
        0,
        0,
        MarkerForm::Point,
        None,
        Some(bad_tracks),
    );
    assert_eq!(
        err_track,
        Err(MemoryLocationError::CollapsedTrackNotVisible { track_id: 99 })
    );

    let mut bad_zoom = sample_zoom();
    bad_zoom.visible_duration_samples = 0;
    let err_zoom = MemoryLocation::new(
        slot,
        "无效缩放".to_string(),
        TimebaseAnchor::MusicalTicks,
        0,
        0,
        MarkerForm::Point,
        Some(bad_zoom),
        None,
    );
    assert_eq!(err_zoom, Err(MemoryLocationError::InvalidViewportDuration));

    let display_msg = format!("{}", MemoryLocationError::ZeroLengthRange);
    assert!(display_msg.contains("区间标记长度"));
    Ok(())
}

#[test]
fn tempo_change_follows_anchor_policy_for_musical_vs_absolute() -> Result<(), MemoryLocationError> {
    let mut tempo = TempoMap::constant(48_000, 960, 120_000)?;
    let mut registry = MemoryLocationRegistry::new();

    let musical_slot = MemoryLocationSlot::new(10)?;
    let absolute_slot = MemoryLocationSlot::new(20)?;

    let musical_form = MarkerForm::range_from_ticks(3_840, 1_920, &tempo)?;
    let musical_loc = MemoryLocation::new(
        musical_slot,
        "音乐拍锚定".to_string(),
        TimebaseAnchor::MusicalTicks,
        tempo.ticks_to_samples(3_840),
        3_840,
        musical_form,
        None,
        None,
    )?;

    let abs_form = MarkerForm::range_from_samples(96_000, 48_000, &tempo)?;
    let abs_loc = MemoryLocation::new(
        absolute_slot,
        "绝对采样锚定".to_string(),
        TimebaseAnchor::AbsoluteSamples,
        96_000,
        tempo.samples_to_ticks(96_000),
        abs_form,
        None,
        None,
    )?;

    registry.insert(musical_loc)?;
    registry.insert(abs_loc)?;

    tempo.set_tempo_point(TempoPoint::new(0, 60_000)?);
    registry.reconcile_all_with_tempo(&tempo);

    let m_after = registry
        .get(musical_slot)
        .ok_or(MemoryLocationError::SlotNotFound { slot: 10 })?;
    assert_eq!(m_after.position_ticks, 3_840);
    assert_eq!(m_after.position_samples, 192_000);
    assert_eq!(m_after.end_samples(), 288_000);

    let a_after = registry
        .get(absolute_slot)
        .ok_or(MemoryLocationError::SlotNotFound { slot: 20 })?;
    assert_eq!(a_after.position_samples, 96_000);
    assert_eq!(a_after.end_samples(), 144_000);
    assert_eq!(a_after.position_ticks, 1_920);
    assert_eq!(a_after.end_ticks(), 2_880);
    Ok(())
}

#[test]
fn piecewise_tempo_map_and_anchor_switching_stay_consistent() -> Result<(), MemoryLocationError> {
    let mut tempo = TempoMap::constant(48_000, 960, 120_000)?;
    tempo.set_tempo_point(TempoPoint::new(1_920, 60_000)?);

    assert_eq!(tempo.ticks_to_samples(1_920), 48_000);
    assert_eq!(tempo.ticks_to_samples(3_840), 144_000);
    assert_eq!(tempo.samples_to_ticks(48_000), 1_920);
    assert_eq!(tempo.samples_to_ticks(144_000), 3_840);
    assert_eq!(
        tempo.remove_tempo_point(0),
        Err(MemoryLocationError::CannotRemoveInitialTempo)
    );

    let mut registry = MemoryLocationRegistry::new();
    let slot = MemoryLocationSlot::new(30)?;
    let form = MarkerForm::range_from_ticks(1_920, 1_920, &tempo)?;
    let loc = MemoryLocation::new(
        slot,
        "变速点".to_string(),
        TimebaseAnchor::MusicalTicks,
        tempo.ticks_to_samples(1_920),
        1_920,
        form,
        None,
        None,
    )?;
    registry.insert(loc)?;

    registry.switch_anchor(slot, TimebaseAnchor::AbsoluteSamples, &tempo)?;
    let switched = registry
        .get(slot)
        .ok_or(MemoryLocationError::SlotNotFound { slot: 30 })?;
    assert_eq!(switched.anchor, TimebaseAnchor::AbsoluteSamples);
    assert_eq!(switched.position_samples, 48_000);
    assert_eq!(switched.end_samples(), 144_000);
    Ok(())
}

#[test]
fn renumber_conflict_policies_behave_deterministically() -> Result<(), MemoryLocationError> {
    let mut registry = MemoryLocationRegistry::new();
    for num in [1u16, 2, 3, 5] {
        let slot = MemoryLocationSlot::new(num)?;
        registry.insert(MemoryLocation::new(
            slot,
            format!("标记{}", num),
            TimebaseAnchor::MusicalTicks,
            u64::from(num) * 1_000,
            u64::from(num) * 100,
            MarkerForm::Point,
            None,
            None,
        )?)?;
    }

    let s1 = MemoryLocationSlot::new(1)?;
    let s2 = MemoryLocationSlot::new(2)?;
    let s3 = MemoryLocationSlot::new(3)?;
    let s5 = MemoryLocationSlot::new(5)?;

    assert_eq!(
        registry.renumber(s1, s2, RenumberConflictPolicy::Reject),
        Err(MemoryLocationError::RenumberConflict { from: 1, to: 2 })
    );

    let swap_res = registry.renumber(s1, s2, RenumberConflictPolicy::Swap)?;
    assert_eq!(swap_res.swapped_with, Some(s2));
    assert_eq!(registry.get(s2).map(|m| m.name.as_str()), Some("标记1"));
    assert_eq!(registry.get(s1).map(|m| m.name.as_str()), Some("标记2"));

    let shift_res = registry.renumber(s5, s2, RenumberConflictPolicy::ShiftUp)?;
    assert_eq!(shift_res.resolved_to_slot, s2);
    assert_eq!(
        shift_res.shifted_slots,
        vec![(s2, s3), (s3, MemoryLocationSlot::new(4)?)]
    );
    assert_eq!(registry.get(s2).map(|m| m.name.as_str()), Some("标记5"));
    assert_eq!(registry.get(s3).map(|m| m.name.as_str()), Some("标记1"));
    assert_eq!(
        registry
            .get(MemoryLocationSlot::new(4)?)
            .map(|m| m.name.as_str()),
        Some("标记3")
    );

    let assign_res = registry.renumber(s1, s2, RenumberConflictPolicy::AssignNextFree)?;
    assert_eq!(assign_res.resolved_to_slot, MemoryLocationSlot::new(5)?);
    assert_eq!(
        registry
            .get(MemoryLocationSlot::new(5)?)
            .map(|m| m.name.as_str()),
        Some("标记2")
    );

    let overwrite_res = registry.renumber(
        MemoryLocationSlot::new(5)?,
        s2,
        RenumberConflictPolicy::Overwrite,
    )?;
    assert_eq!(overwrite_res.overwritten_slot, Some(s2));
    assert_eq!(registry.get(s2).map(|m| m.name.as_str()), Some("标记2"));
    assert_eq!(registry.len(), 3);
    Ok(())
}

#[test]
fn shift_up_at_999_returns_overflow_error() -> Result<(), MemoryLocationError> {
    let mut registry = MemoryLocationRegistry::new();
    let s1 = MemoryLocationSlot::new(1)?;
    let s999 = MemoryLocationSlot::new(999)?;
    registry.insert(MemoryLocation::new(
        s1,
        "起点".to_string(),
        TimebaseAnchor::AbsoluteSamples,
        0,
        0,
        MarkerForm::Point,
        None,
        None,
    )?)?;
    registry.insert(MemoryLocation::new(
        s999,
        "末端".to_string(),
        TimebaseAnchor::AbsoluteSamples,
        10_000,
        100,
        MarkerForm::Point,
        None,
        None,
    )?)?;

    assert_eq!(
        registry.renumber(s1, s999, RenumberConflictPolicy::ShiftUp),
        Err(MemoryLocationError::ShiftOverflow { target: 999 })
    );
    assert_eq!(registry.ordered_slots(), vec![s1, s999]);
    Ok(())
}
