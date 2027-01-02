use super::*;

fn must_ok<T, E: fmt::Debug>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "操作返回意外错误: {:?}", e);
            loop {}
        }
    }
}

fn make_transient(
    id: u64,
    track_id: u64,
    pos: u64,
    peak: u16,
    conf: u16,
    sharp: u16,
    locked: bool,
) -> TransientMarker {
    TransientMarker {
        id: TransientId::new(id),
        track_id: TrackId::new(track_id),
        sample_pos: pos,
        peak_amplitude_permille: peak,
        confidence_permille: conf,
        sharpness_permille: sharp,
        is_user_locked: locked,
        band_energy_low_permille: 400,
        band_energy_mid_permille: 350,
        band_energy_high_permille: 250,
    }
}

fn build_standard_kit() -> PhaseLockedDrumGroup {
    let mut group = must_ok(PhaseLockedDrumGroup::new(GroupId::new(1), "摇滚真鼓主组"));
    let take = TakeId::new(1);

    let mut kick = must_ok(DrumTrackMember::new(
        TrackId::new(1),
        "底鼓内麦",
        DrumMicRole::KickIn,
        take,
    ));
    must_ok(SampleSpan::new(0, 96_000).and_then(|s| {
        kick.clips
            .push(DrumClipRegion::new(ClipId::new(11), kick.id, take, s, 0)?);
        Ok(())
    }));
    kick.transients
        .push(make_transient(101, 1, 12_000, 920, 940, 880, false));
    kick.transients
        .push(make_transient(102, 1, 36_000, 900, 910, 860, false));
    kick.transients
        .push(make_transient(103, 1, 60_000, 930, 950, 900, false));

    let mut snare_top = must_ok(DrumTrackMember::new(
        TrackId::new(2),
        "军鼓上麦",
        DrumMicRole::SnareTop,
        take,
    ));
    must_ok(SampleSpan::new(0, 96_000).and_then(|s| {
        snare_top.clips.push(DrumClipRegion::new(
            ClipId::new(21),
            snare_top.id,
            take,
            s,
            0,
        )?);
        Ok(())
    }));
    snare_top
        .transients
        .push(make_transient(201, 2, 12_000, 960, 980, 950, false));
    snare_top
        .transients
        .push(make_transient(202, 2, 24_000, 940, 960, 930, false));
    snare_top
        .transients
        .push(make_transient(203, 2, 48_000, 970, 990, 960, true));
    snare_top
        .transients
        .push(make_transient(204, 2, 72_000, 930, 920, 910, false));

    let mut snare_bot = must_ok(DrumTrackMember::new(
        TrackId::new(3),
        "军鼓下麦",
        DrumMicRole::SnareBottom,
        take,
    ));
    snare_bot.phase_calibration.polarity = PolarityMode::Inverted;
    must_ok(SampleSpan::new(0, 96_000).and_then(|s| {
        snare_bot.clips.push(DrumClipRegion::new(
            ClipId::new(31),
            snare_bot.id,
            take,
            s,
            0,
        )?);
        Ok(())
    }));
    snare_bot
        .transients
        .push(make_transient(301, 3, 12_012, 780, 820, 770, false));
    snare_bot
        .transients
        .push(make_transient(302, 3, 24_012, 790, 810, 760, false));
    snare_bot
        .transients
        .push(make_transient(303, 3, 48_012, 810, 840, 790, false));

    let mut oh_l = must_ok(DrumTrackMember::new(
        TrackId::new(4),
        "顶置左麦",
        DrumMicRole::OverheadLeft,
        take,
    ));
    must_ok(SampleSpan::new(0, 96_000).and_then(|s| {
        oh_l.clips
            .push(DrumClipRegion::new(ClipId::new(41), oh_l.id, take, s, 0)?);
        Ok(())
    }));
    oh_l.transients
        .push(make_transient(401, 4, 12_080, 700, 760, 720, false));
    oh_l.transients
        .push(make_transient(402, 4, 24_080, 710, 780, 730, false));
    oh_l.transients
        .push(make_transient(403, 4, 48_080, 720, 790, 740, false));

    let mut oh_r = must_ok(DrumTrackMember::new(
        TrackId::new(5),
        "顶置右麦",
        DrumMicRole::OverheadRight,
        take,
    ));
    must_ok(SampleSpan::new(0, 96_000).and_then(|s| {
        oh_r.clips
            .push(DrumClipRegion::new(ClipId::new(51), oh_r.id, take, s, 0)?);
        Ok(())
    }));
    oh_r.transients
        .push(make_transient(501, 5, 12_084, 705, 765, 725, false));
    oh_r.transients
        .push(make_transient(502, 5, 48_084, 715, 775, 735, false));

    must_ok(group.add_track(kick));
    must_ok(group.add_track(snare_top));
    must_ok(group.add_track(snare_bot));
    must_ok(group.add_track(oh_l));
    must_ok(group.add_track(oh_r));
    must_ok(group.add_stereo_pair(StereoPairConstraint {
        left_track: TrackId::new(4),
        right_track: TrackId::new(5),
        max_interchannel_drift_samples: 8,
        require_identical_edits: true,
        require_matching_polarity: true,
    }));
    group
}

#[test]
fn test_id_types_and_role_metadata() {
    assert_eq!(GroupId::new(7).to_string(), "G7");
    assert_eq!(TrackId::new(3).to_string(), "T3");
    assert_eq!(ClipId::new(15).to_string(), "C15");
    assert_eq!(TakeId::new(2).to_string(), "TK2");
    assert_eq!(SliceId::new(9).to_string(), "S9");
    assert_eq!(TransientId::new(44).to_string(), "TR44");

    assert_eq!(DrumMicRole::all_roles().len(), 16);
    for role in DrumMicRole::all_roles() {
        assert!(!role.label_zh().is_empty());
        assert!(role.default_guide_priority() > 0);
        assert!(role.default_bleed_sensitivity_permille() <= 1000);
    }
    assert!(DrumMicRole::SnareTop.is_close_mic());
    assert!(DrumMicRole::RoomLeft.is_overhead_or_room());
    assert!(DrumMicRole::SnareTop.recommended_polarity_invert_with(DrumMicRole::SnareBottom));
    assert!(DrumMicRole::KickIn.is_phase_critical_pair_with(DrumMicRole::KickOut));
    assert!(DrumMicRole::OverheadLeft.is_phase_critical_pair_with(DrumMicRole::OverheadRight));
}

#[test]
fn test_enums_labels_and_helpers() {
    assert_eq!(PolarityMode::Normal.flipped(), PolarityMode::Inverted);
    assert_eq!(PolarityMode::Inverted.flipped(), PolarityMode::Normal);
    assert_eq!(
        PolarityMode::AutoEvaluated.flipped(),
        PolarityMode::Inverted
    );
    assert!(!PolarityMode::Normal.label_zh().is_empty());
    assert!(!GuideSelectionStrategy::PriorityRank.label_zh().is_empty());
    assert!(
        !GuideSelectionStrategy::HighestTransientConfidence
            .label_zh()
            .is_empty()
    );
    assert!(
        !GuideSelectionStrategy::WeightedComposite
            .label_zh()
            .is_empty()
    );
    assert!(!GuideSelectionStrategy::ManualPinned.label_zh().is_empty());
    assert!(!SyncSliceMode::HardLock.label_zh().is_empty());
    assert!(!SyncSliceMode::FollowWithOffset.label_zh().is_empty());
    assert!(!SyncSliceMode::QuantizeToGrid.label_zh().is_empty());
    assert!(!SyncSliceMode::TransientSnapOnly.label_zh().is_empty());
    assert!(!CrossfadeShape::EqualPower.label_zh().is_empty());
    assert!(!CrossfadeShape::SCurve.label_zh().is_empty());
    assert!(!TimeStretchPolicy::GapFillSilence.label_zh().is_empty());
    assert!(
        !AlignmentAnchorKind::CoincidenceCluster
            .label_zh()
            .is_empty()
    );
    assert!(!EditOperationKind::Split.label_zh().is_empty());
    assert!(GroupLockState::PhaseLocked.allows_mutation());
    assert!(GroupLockState::PhaseLocked.requires_sync_edit());
    assert!(!GroupLockState::ReadOnlyFrozen.allows_mutation());
    assert!(!HealthSeverity::Critical.label_zh().is_empty());
    assert!(!DriftClassification::InPhase.label_zh().is_empty());
    assert_eq!(
        GridResolution::EighthTriplet.subdivisions_per_beat(),
        (3, 1)
    );
    assert!(!GridResolution::SixteenthTriplet.label_zh().is_empty());
}

#[test]
fn test_math_and_crossfade_helpers() {
    assert_eq!(phase_degrees_normalize(190), -170);
    assert_eq!(phase_degrees_normalize(-190), 170);
    assert!(is_close_to_phase_inversion(175, 10));
    assert!(!is_close_to_phase_inversion(45, 15));

    assert_eq!(ms_to_samples(10.0, 48_000), 480);
    assert_eq!(ms_to_samples(-5.0, 48_000), 0);
    assert!((samples_to_ms(480, 48_000) - 10.0).abs() < 0.001);
    assert_eq!(samples_to_ms(100, 0), 0.0);

    assert_eq!(clamp_crossfade_length(500, 1000, 400, 400), 160);
    assert_eq!(clamp_crossfade_length(100, 1000, 1000, 450), 100);

    assert_eq!(compute_swing_offset_samples(0, 1000, 600), 0);
    assert!(compute_swing_offset_samples(1, 1000, 600) > 0);
    assert!(compute_swing_offset_samples(1, 1000, 400) < 0);

    let (o0, i0) = compute_equal_power_gains_permille(0, CrossfadeShape::EqualPower);
    let (o5, i5) = compute_equal_power_gains_permille(500, CrossfadeShape::EqualPower);
    let (o1, i1) = compute_equal_power_gains_permille(1000, CrossfadeShape::EqualPower);
    assert_eq!((o0, i0), (1000, 0));
    assert_eq!((o1, i1), (0, 1000));
    assert!(o5 > 690 && i5 > 690);
    let _ = compute_equal_power_gains_permille(500, CrossfadeShape::Linear);
    let _ = compute_equal_power_gains_permille(500, CrossfadeShape::FastStart);
    let _ = compute_equal_power_gains_permille(500, CrossfadeShape::SlowStart);
    let _ = compute_equal_power_gains_permille(500, CrossfadeShape::SCurve);

    let h1 = compute_fnv1a_64_step(0xcbf2_9ce4_8422_2325, b"drum");
    let h2 = compute_fnv1a_64_step(0xcbf2_9ce4_8422_2325, b"drum");
    assert_eq!(h1, h2);
}

#[test]
fn test_sample_span_and_calibration() {
    assert!(SampleSpan::new(100, 100).is_err());
    let span = must_ok(SampleSpan::new(100, 500));
    assert_eq!(span.len(), 400);
    assert!(!span.is_empty());
    assert!(span.contains_point(100));
    assert!(span.contains_strict_interior(250));
    assert!(!span.contains_strict_interior(100));
    assert!(span.overlaps(must_ok(SampleSpan::new(400, 600))));
    assert!(
        span.intersection(must_ok(SampleSpan::new(400, 600)))
            .is_some()
    );
    assert!(
        span.intersection(must_ok(SampleSpan::new(600, 700)))
            .is_none()
    );

    let (l, r) = must_ok(span.split_at(300));
    assert_eq!((l.start, l.end, r.start, r.end), (100, 300, 300, 500));
    assert!(span.split_at(100).is_err());
    assert_eq!(span.shift_clamped(-200).start, 0);

    let cal = PhaseCalibration {
        acoustic_delay_samples: 12,
        phase_degrees: 175,
        correlation_permille: -400,
        polarity: PolarityMode::Normal,
        calibrated_by_reference: Some(TrackId::new(2)),
    };
    assert!(cal.validate().is_ok());
    assert!(cal.is_polarity_suspect(-200));
    assert_eq!(
        cal.classify_drift(350, -200),
        DriftClassification::PolarityInverted
    );
}

#[test]
fn test_guide_selection_strategies() {
    let mut group = build_standard_kit();
    assert_eq!(group.id(), GroupId::new(1));
    assert_eq!(group.name(), "摇滚真鼓主组");
    assert_eq!(group.total_clip_count(), 5);
    assert_eq!(group.total_transient_count(), 15);
    assert_eq!(group.track_ids().len(), 5);

    let guide = must_ok(group.select_guide_track());
    assert_eq!(guide, TrackId::new(2));
    assert_eq!(group.selected_guide_track(), Some(TrackId::new(2)));
    assert!(group.explain_guide_selection_zh().contains("T2"));

    must_ok(group.set_guide_strategy(GuideSelectionStrategy::PriorityRank));
    assert_eq!(must_ok(group.select_guide_track()), TrackId::new(2));

    must_ok(group.set_track_guide_pinned(TrackId::new(1), true));
    must_ok(group.set_guide_strategy(GuideSelectionStrategy::ManualPinned));
    assert_eq!(must_ok(group.select_guide_track()), TrackId::new(1));

    must_ok(group.set_track_guide_pinned(TrackId::new(2), true));
    assert!(group.select_guide_track().is_err());

    must_ok(group.set_track_guide_pinned(TrackId::new(1), false));
    must_ok(group.set_track_guide_pinned(TrackId::new(2), false));
    must_ok(group.set_track_guide_eligible(TrackId::new(3), false));
    assert!(group.set_track_guide_pinned(TrackId::new(3), true).is_err());
    must_ok(group.set_guide_strategy(GuideSelectionStrategy::HighestTransientConfidence));
    assert_eq!(must_ok(group.select_guide_track()), TrackId::new(2));
}

#[test]
fn test_coincidence_clusters_and_delay_estimation() {
    let mut group = build_standard_kit();
    must_ok(group.select_guide_track());

    let clusters = must_ok(group.detect_coincidence_clusters());
    assert!(clusters.len() >= 3);
    assert!(
        clusters
            .iter()
            .any(|c| c.anchor_kind == AlignmentAnchorKind::ManualOverride)
    );

    let delay_snare_bot = must_ok(group.estimate_acoustic_delay_from_transients(TrackId::new(3)));
    assert_eq!(delay_snare_bot, Some(12));
    let delay_oh_l = must_ok(group.estimate_acoustic_delay_from_transients(TrackId::new(4)));
    assert_eq!(delay_oh_l, Some(80));
    let delay_self = must_ok(group.estimate_acoustic_delay_from_transients(TrackId::new(2)));
    assert_eq!(delay_self, Some(0));

    let applied = must_ok(group.apply_estimated_delays_from_guide());
    assert!(applied.contains_key(&TrackId::new(3)));
    assert!(applied.contains_key(&TrackId::new(4)));
    assert_eq!(
        group
            .track(TrackId::new(3))
            .map(|t| t.phase_calibration.acoustic_delay_samples),
        Some(12)
    );
}

#[test]
fn test_slice_boundaries_and_alignment_plan() {
    let mut group = build_standard_kit();
    must_ok(group.select_guide_track());
    let created = must_ok(group.build_slice_boundaries_from_guide());
    assert_eq!(created, 4);

    let manual_id = must_ok(group.add_manual_slice_boundary(30_000, "手动补切"));
    assert_eq!(group.slice_boundaries().len(), 5);
    assert!(group.add_manual_slice_boundary(30_000, "重复").is_err());

    let plan_hard = must_ok(group.build_alignment_plan());
    assert_eq!(plan_hard.segments.len(), 4);
    assert!(plan_hard.summary_zh.contains("主参考轨=T2"));

    must_ok(group.set_slice_mode(SyncSliceMode::QuantizeToGrid));
    let mut q = group.config().quantize.clone();
    q.bpm_milli = 120_000;
    q.resolution = GridResolution::Sixteenth;
    q.strength_permille = 1000;
    q.preserve_groove_pocket_samples = 0;
    must_ok(group.update_quantize(q));
    assert_eq!(must_ok(group.compute_grid_step_samples()), 6_000);
    assert_eq!(must_ok(group.nearest_grid_sample(12_100)), 12_000);

    let plan_q = must_ok(group.build_alignment_plan());
    assert_eq!(plan_q.segments.len(), 4);
    let _gaps = PhaseLockedDrumGroup::resolve_gap_fill_spans(&plan_q);

    must_ok(group.remove_slice_boundary(manual_id));
    assert_eq!(group.slice_boundaries().len(), 4);
}

#[test]
fn test_sync_edit_operations_and_snapshot_rollback() {
    let mut group = build_standard_kit();
    let base_rev = group.revision();
    let base_checksum = group.compute_deterministic_checksum();

    let split_res = must_ok(group.apply_group_split(24_000));
    assert_eq!(split_res.affected_tracks.len(), 5);
    assert_eq!(split_res.created_clip_ids.len(), 5);
    assert_eq!(group.total_clip_count(), 10);

    let move_res = must_ok(group.apply_group_move(1_000));
    assert_eq!(move_res.affected_tracks.len(), 5);
    assert_eq!(
        group
            .track(TrackId::new(1))
            .and_then(|t| t.clips.first())
            .map(|c| c.timeline_span.start),
        Some(1_000)
    );

    let slip_res = must_ok(group.apply_group_slip(500));
    assert_eq!(slip_res.affected_clips.len(), 10);

    let trim_s = must_ok(group.apply_group_trim_start(2_000));
    assert_eq!(trim_s.operation, EditOperationKind::TrimStart);
    let trim_e = must_ok(group.apply_group_trim_end(90_000));
    assert_eq!(trim_e.operation, EditOperationKind::TrimEnd);

    let mute_res =
        must_ok(group.apply_group_mute_toggle(must_ok(SampleSpan::new(0, 30_000)), true));
    assert_eq!(mute_res.operation, EditOperationKind::MuteToggle);

    let mut filter = BTreeSet::new();
    filter.insert(TrackId::new(3));
    let flip_res = must_ok(group.apply_group_polarity_flip(Some(&filter)));
    assert_eq!(flip_res.affected_tracks.len(), 1);
    assert_eq!(
        group
            .track(TrackId::new(3))
            .map(|t| t.phase_calibration.polarity),
        Some(PolarityMode::Normal)
    );

    let del_res = must_ok(group.apply_group_delete_span(must_ok(SampleSpan::new(10_000, 15_000))));
    assert_eq!(del_res.operation, EditOperationKind::Delete);
    assert_eq!(del_res.affected_tracks.len(), 5);

    let cmd = SyncEditCommand {
        operation: EditOperationKind::GainTrim,
        primary_sample: 0,
        secondary_sample: 0,
        delta_samples: -15,
        target_slice_id: None,
        target_track_filter: None,
        description_zh: "全组衰减1.5dB".to_string(),
    };
    let cmd_res = must_ok(group.execute_command(&cmd));
    assert_eq!(cmd_res.operation, EditOperationKind::GainTrim);

    let cf_cmd = SyncEditCommand {
        operation: EditOperationKind::CrossfadeAdjust,
        primary_sample: 120,
        secondary_sample: 0,
        delta_samples: 0,
        target_slice_id: None,
        target_track_filter: None,
        description_zh: "统一淡变".to_string(),
    };
    let cf_res = must_ok(group.execute_command(&cf_cmd));
    assert_eq!(cf_res.operation, EditOperationKind::CrossfadeAdjust);

    must_ok(group.rollback_to_revision_snapshot(base_rev));
    assert_eq!(group.total_clip_count(), 5);
    assert_ne!(group.compute_deterministic_checksum(), base_checksum);
}

#[test]
fn test_audit_stereo_pairs_and_errors() {
    let mut group = build_standard_kit();
    must_ok(group.select_guide_track());
    must_ok(group.set_track_correlation(TrackId::new(3), -450, 178));
    let recs = group.recommend_polarity_inversions();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].0, TrackId::new(3));

    must_ok(group.set_track_acoustic_delay(TrackId::new(4), 0));
    must_ok(group.set_track_acoustic_delay(TrackId::new(5), 50));
    let report = group.run_audit();
    assert!(!report.passed);
    assert!(report.error_count >= 2);
    assert!(PhaseLockedDrumGroup::format_audit_summary_zh(&report).contains("未通过"));
    assert!(group.validate_all().is_err());

    must_ok(group.set_track_correlation(TrackId::new(3), 900, 0));
    must_ok(group.set_track_acoustic_delay(TrackId::new(5), 2));
    must_ok(group.set_track_polarity(TrackId::new(4), PolarityMode::Normal));
    let clean_report = group.run_audit();
    assert!(clean_report.passed);
    assert!(group.validate_all().is_ok());

    must_ok(group.switch_group_take(TakeId::new(2)));
    assert_eq!(
        group.track(TrackId::new(1)).map(|t| t.active_take_id),
        Some(TakeId::new(2))
    );

    group.set_lock_state(GroupLockState::ReadOnlyFrozen);
    assert!(group.apply_group_move(10).is_err());
    group.set_lock_state(GroupLockState::PhaseLocked);

    let err_cases = vec![
        DrumGroupSpecError::EmptyName("name".to_string()),
        DrumGroupSpecError::InvalidSampleRate(100),
        DrumGroupSpecError::InvalidTempo(5),
        DrumGroupSpecError::InvalidTimeSignature(0, 4),
        DrumGroupSpecError::InvalidPermille("p".to_string(), 1500),
        DrumGroupSpecError::InvalidCorrelation(2000),
        DrumGroupSpecError::DuplicateTrack(TrackId::new(1)),
        DrumGroupSpecError::TrackNotFound(TrackId::new(99)),
        DrumGroupSpecError::DuplicateClip(ClipId::new(1)),
        DrumGroupSpecError::ClipNotFound(ClipId::new(99)),
        DrumGroupSpecError::DuplicateTransient(TransientId::new(1)),
        DrumGroupSpecError::TransientNotFound(TransientId::new(99)),
        DrumGroupSpecError::DuplicateSlice(SliceId::new(1)),
        DrumGroupSpecError::SliceNotFound(SliceId::new(99)),
        DrumGroupSpecError::InvalidSampleSpan(10, 5),
        DrumGroupSpecError::SpanOutOfBounds(20, 0, 10),
        DrumGroupSpecError::OverlappingClips(TrackId::new(1), ClipId::new(1), ClipId::new(2)),
        DrumGroupSpecError::GroupFrozen(GroupId::new(1)),
        DrumGroupSpecError::PhaseLockViolation("锁冲突".to_string()),
        DrumGroupSpecError::MissingGuideTrack(GroupId::new(1)),
        DrumGroupSpecError::MultipleManualGuides(vec![TrackId::new(1), TrackId::new(2)]),
        DrumGroupSpecError::GuideTrackIneligible(TrackId::new(3)),
        DrumGroupSpecError::InvalidCrossfadePolicy("淡变".to_string()),
        DrumGroupSpecError::InvalidCoincidenceWindow(0),
        DrumGroupSpecError::InvalidClusterSupport(0),
        DrumGroupSpecError::InvalidStereoPair(TrackId::new(1), TrackId::new(1)),
        DrumGroupSpecError::DuplicateStereoPair(TrackId::new(4), TrackId::new(5)),
        DrumGroupSpecError::ExcessiveAcousticDelay(TrackId::new(1), 9999, 2400),
        DrumGroupSpecError::SnapshotRevisionNotFound(999),
        DrumGroupSpecError::EmptyGroup(GroupId::new(1)),
        DrumGroupSpecError::TakeMismatch(TrackId::new(1), TakeId::new(1), TakeId::new(2)),
        DrumGroupSpecError::NonPositiveGridStep,
    ];
    for e in err_cases {
        assert!(!e.to_string().is_empty());
    }
}

#[test]
fn test_track_clip_transient_lifecycle() {
    let mut group = build_standard_kit();
    let new_clip = must_ok(DrumClipRegion::new(
        ClipId::new(901),
        TrackId::new(1),
        TakeId::new(1),
        must_ok(SampleSpan::new(96_000, 144_000)),
        0,
    ));
    must_ok(group.add_clip(new_clip));
    must_ok(group.remove_clip(TrackId::new(1), ClipId::new(901)));

    let tr = make_transient(999, 1, 80_000, 880, 900, 870, false);
    assert!(tr.composite_score() > 0);
    must_ok(group.add_transient(tr));
    must_ok(group.remove_transient(TrackId::new(1), TransientId::new(999)));
    assert_eq!(must_ok(group.clear_transients(TrackId::new(1))), 3);

    must_ok(group.remove_stereo_pair(TrackId::new(4), TrackId::new(5)));
    must_ok(group.remove_track(TrackId::new(5)));
    assert!(group.stereo_pairs().is_empty());

    let mut cf = CrossfadePolicy::default();
    cf.default_fade_samples = 160;
    cf.min_fade_samples = 16;
    must_ok(group.update_crossfade_policy(cf));
    assert!(group.track_mut(TrackId::new(1)).is_some());
}
