use super::*;

fn sample_timebase() -> TimebaseConfig {
    TimebaseConfig {
        sample_rate_hz: 48_000,
        bpm_millis: 120_000,
        ppq: 480,
        default_fade_ms: 10,
        min_fade_ms: 0,
        max_fade_ms: 500,
    }
}

fn sample_policy() -> CompMergePolicy {
    CompMergePolicy {
        target_mode: MergeTargetMode::NewVersion,
        boundary_mode: BoundaryMode::Crossfade,
        default_curve: FadeCurve::EqualPower,
        conflict_resolution: ConflictResolution::HighestPriority,
        auto_heal_micro_gaps_ticks: 16,
        snap_zero_crossing: true,
        require_backup_on_overwrite: true,
        preserve_source_mute_state: false,
    }
}

fn make_region(
    region_id: &str,
    version_id: &str,
    start_tick: u64,
    end_tick: u64,
    priority: u32,
    modified_seq: u64,
) -> PlaylistRegion {
    PlaylistRegion {
        region_id: region_id.to_string(),
        version_id: version_id.to_string(),
        start_tick,
        end_tick,
        source_offset_samples: 0,
        gain_mdb: 0,
        muted: false,
        priority,
        modified_seq,
    }
}

fn make_version(
    version_id: &str,
    track_id: &str,
    label: &str,
    lock_state: RegionLockState,
    regions: Vec<PlaylistRegion>,
) -> TrackVersionPlaylist {
    let mut map = BTreeMap::new();
    for region in regions {
        map.insert(region.region_id.clone(), region);
    }
    TrackVersionPlaylist {
        version_id: version_id.to_string(),
        track_id: track_id.to_string(),
        label: label.to_string(),
        lock_state,
        regions: map,
    }
}

#[test]
fn test_timebase_conversions_and_validation() {
    let tb = sample_timebase();
    assert_eq!(tb.validate(), Ok(()));
    assert_eq!(tb.ms_to_samples(10), Ok(480));
    assert_eq!(tb.ticks_to_samples(480), Ok(24_000));

    let bad_sr = TimebaseConfig {
        sample_rate_hz: 4_000,
        ..tb.clone()
    };
    assert!(matches!(
        bad_sr.validate(),
        Err(CompMergeError::InvalidSampleRate(4_000))
    ));

    let bad_bpm = TimebaseConfig {
        bpm_millis: 0,
        ..tb.clone()
    };
    assert!(matches!(
        bad_bpm.validate(),
        Err(CompMergeError::InvalidBpmMillis(0))
    ));

    let bad_fade = TimebaseConfig {
        default_fade_ms: 800,
        ..tb
    };
    assert!(matches!(
        bad_fade.validate(),
        Err(CompMergeError::InvalidFadeDuration { .. })
    ));
}

#[test]
fn test_fade_curve_evaluation_monotonic_and_bounded() {
    assert_eq!(evaluate_fade_gain_permille(FadeCurve::Linear, 0, true), 0);
    assert_eq!(
        evaluate_fade_gain_permille(FadeCurve::Linear, 500, true),
        500
    );
    assert_eq!(
        evaluate_fade_gain_permille(FadeCurve::Linear, 1_000, true),
        1_000
    );
    assert_eq!(
        evaluate_fade_gain_permille(FadeCurve::Linear, 0, false),
        1_000
    );
    assert_eq!(
        evaluate_fade_gain_permille(FadeCurve::Linear, 1_000, false),
        0
    );

    let eq_mid = evaluate_fade_gain_permille(FadeCurve::EqualPower, 500, true);
    assert!((700..=715).contains(&eq_mid));

    let s_low = evaluate_fade_gain_permille(FadeCurve::SCurve, 250, true);
    let s_mid = evaluate_fade_gain_permille(FadeCurve::SCurve, 500, true);
    let s_high = evaluate_fade_gain_permille(FadeCurve::SCurve, 750, true);
    assert!(s_low < s_mid && s_mid < s_high);

    let exp_mid = evaluate_fade_gain_permille(FadeCurve::Exponential, 500, true);
    assert_eq!(exp_mid, 125);
}

#[test]
fn test_plan_comp_merge_basic_two_versions_with_crossfade() {
    let mut versions = BTreeMap::new();
    versions.insert(
        "v1".to_string(),
        make_version(
            "v1",
            "trk_vocal",
            "版本一",
            RegionLockState::Unlocked,
            vec![make_region("r1", "v1", 0, 1_920, 10, 1)],
        ),
    );
    versions.insert(
        "v2".to_string(),
        make_version(
            "v2",
            "trk_vocal",
            "版本二",
            RegionLockState::Unlocked,
            vec![make_region("r2", "v2", 1_920, 3_840, 20, 2)],
        ),
    );

    let request = CompMergeRequest {
        track_id: "trk_vocal".to_string(),
        target_version_id: "v_comp".to_string(),
        target_label: "精选合并版".to_string(),
        timebase: sample_timebase(),
        policy: sample_policy(),
        versions,
        selections: vec![
            CompSelectionSlice {
                slice_id: "s1".to_string(),
                version_id: "v1".to_string(),
                region_id: "r1".to_string(),
                start_tick: 0,
                end_tick: 1_920,
                fade_in_override_ms: None,
                fade_out_override_ms: Some(20),
                curve: FadeCurve::EqualPower,
            },
            CompSelectionSlice {
                slice_id: "s2".to_string(),
                version_id: "v2".to_string(),
                region_id: "r2".to_string(),
                start_tick: 1_920,
                end_tick: 3_840,
                fade_in_override_ms: Some(20),
                fade_out_override_ms: None,
                curve: FadeCurve::EqualPower,
            },
        ],
    };

    let plan = plan_comp_merge(&request);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.report.segments.len(), 2);
        assert_eq!(plan.report.boundary_fades.len(), 1);
        assert_eq!(plan.report.boundary_fades[0].fade_in_samples, 960);
        assert_eq!(plan.report.boundary_fades[0].fade_out_samples, 960);
        assert_eq!(plan.report.boundary_fades[0].overlap_samples, 960);
        assert!(plan.report.boundary_fades[0].zero_crossing_aligned);
        assert_eq!(plan.report.source_versions_used.len(), 2);
        assert_eq!(plan.report.total_duration_ticks, 3_840);
        assert_eq!(plan.report.total_duration_samples, 192_000);
        assert_eq!(plan.materialized_playlist.regions.len(), 2);
    }
}

#[test]
fn test_micro_gap_healing_and_hard_cut() {
    let mut versions = BTreeMap::new();
    versions.insert(
        "v1".to_string(),
        make_version(
            "v1",
            "trk_gtr",
            "吉他一",
            RegionLockState::Unlocked,
            vec![
                make_region("r1", "v1", 0, 960, 5, 1),
                make_region("r2", "v1", 970, 1_920, 5, 2),
            ],
        ),
    );

    let mut policy = sample_policy();
    policy.boundary_mode = BoundaryMode::HardCut;
    policy.auto_heal_micro_gaps_ticks = 16;

    let request = CompMergeRequest {
        track_id: "trk_gtr".to_string(),
        target_version_id: "v_comp_gtr".to_string(),
        target_label: "吉他合并".to_string(),
        timebase: sample_timebase(),
        policy,
        versions,
        selections: vec![
            CompSelectionSlice {
                slice_id: "s1".to_string(),
                version_id: "v1".to_string(),
                region_id: "r1".to_string(),
                start_tick: 0,
                end_tick: 960,
                fade_in_override_ms: None,
                fade_out_override_ms: None,
                curve: FadeCurve::Linear,
            },
            CompSelectionSlice {
                slice_id: "s2".to_string(),
                version_id: "v1".to_string(),
                region_id: "r2".to_string(),
                start_tick: 970,
                end_tick: 1_920,
                fade_in_override_ms: None,
                fade_out_override_ms: None,
                curve: FadeCurve::Linear,
            },
        ],
    };

    let plan = plan_comp_merge(&request);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.report.micro_gaps_healed, 1);
        assert_eq!(plan.report.segments[0].end_tick, 965);
        assert_eq!(plan.report.segments[1].start_tick, 965);
        assert_eq!(plan.report.boundary_fades.len(), 1);
        assert_eq!(plan.report.boundary_fades[0].fade_in_samples, 0);
        assert_eq!(plan.report.boundary_fades[0].fade_out_samples, 0);
    }
}

#[test]
fn test_conflict_resolution_modes() {
    let mut versions = BTreeMap::new();
    versions.insert(
        "v1".to_string(),
        make_version(
            "v1",
            "trk_drum",
            "鼓组一",
            RegionLockState::Unlocked,
            vec![make_region("r1", "v1", 0, 1_000, 10, 1)],
        ),
    );
    versions.insert(
        "v2".to_string(),
        make_version(
            "v2",
            "trk_drum",
            "鼓组二",
            RegionLockState::Unlocked,
            vec![make_region("r2", "v2", 800, 1_800, 30, 2)],
        ),
    );

    let slices = vec![
        CompSelectionSlice {
            slice_id: "s1".to_string(),
            version_id: "v1".to_string(),
            region_id: "r1".to_string(),
            start_tick: 0,
            end_tick: 1_000,
            fade_in_override_ms: None,
            fade_out_override_ms: None,
            curve: FadeCurve::Linear,
        },
        CompSelectionSlice {
            slice_id: "s2".to_string(),
            version_id: "v2".to_string(),
            region_id: "r2".to_string(),
            start_tick: 800,
            end_tick: 1_800,
            fade_in_override_ms: None,
            fade_out_override_ms: None,
            curve: FadeCurve::Linear,
        },
    ];

    let manual =
        resolve_comp_conflicts(&slices, &versions, ConflictResolution::ManualSelectionOnly);
    assert!(matches!(
        manual,
        Err(CompMergeError::UnresolvedConflict { .. })
    ));

    let by_prio = resolve_comp_conflicts(&slices, &versions, ConflictResolution::HighestPriority);
    assert!(by_prio.is_ok());
    if let Ok((resolved, count)) = by_prio {
        assert_eq!(count, 1);
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].end_tick, 800);
        assert_eq!(resolved[1].start_tick, 800);
    }
}

#[test]
fn test_overwrite_requires_backup_and_rejects_locked() {
    let mut versions = BTreeMap::new();
    versions.insert(
        "v_target".to_string(),
        make_version(
            "v_target",
            "trk_bass",
            "贝斯主轨",
            RegionLockState::Locked,
            vec![make_region("r1", "v_target", 0, 960, 10, 1)],
        ),
    );

    let mut policy = sample_policy();
    policy.target_mode = MergeTargetMode::OverwriteTargetWithBackup;
    policy.require_backup_on_overwrite = false;

    let request_no_backup = CompMergeRequest {
        track_id: "trk_bass".to_string(),
        target_version_id: "v_target".to_string(),
        target_label: "贝斯覆盖".to_string(),
        timebase: sample_timebase(),
        policy: policy.clone(),
        versions: versions.clone(),
        selections: vec![CompSelectionSlice {
            slice_id: "s1".to_string(),
            version_id: "v_target".to_string(),
            region_id: "r1".to_string(),
            start_tick: 0,
            end_tick: 960,
            fade_in_override_ms: None,
            fade_out_override_ms: None,
            curve: FadeCurve::Linear,
        }],
    };
    assert!(matches!(
        plan_comp_merge(&request_no_backup),
        Err(CompMergeError::ArchiveRequiredForOverwrite(_))
    ));

    policy.require_backup_on_overwrite = true;
    let request_locked = CompMergeRequest {
        policy,
        ..request_no_backup
    };
    assert!(matches!(
        plan_comp_merge(&request_locked),
        Err(CompMergeError::LockedTargetVersion(_))
    ));
}

#[test]
fn test_muted_source_and_out_of_bounds_rejection() {
    let mut muted_region = make_region("r_muted", "v1", 0, 960, 5, 1);
    muted_region.muted = true;
    let mut versions = BTreeMap::new();
    versions.insert(
        "v1".to_string(),
        make_version(
            "v1",
            "trk_vox",
            "人声静音",
            RegionLockState::Unlocked,
            vec![muted_region],
        ),
    );

    let request_muted = CompMergeRequest {
        track_id: "trk_vox".to_string(),
        target_version_id: "v_new".to_string(),
        target_label: "合并".to_string(),
        timebase: sample_timebase(),
        policy: sample_policy(),
        versions: versions.clone(),
        selections: vec![CompSelectionSlice {
            slice_id: "s1".to_string(),
            version_id: "v1".to_string(),
            region_id: "r_muted".to_string(),
            start_tick: 0,
            end_tick: 960,
            fade_in_override_ms: None,
            fade_out_override_ms: None,
            curve: FadeCurve::Linear,
        }],
    };
    assert!(matches!(
        plan_comp_merge(&request_muted),
        Err(CompMergeError::MutedSourceRejected { .. })
    ));

    let request_oob = CompMergeRequest {
        selections: vec![CompSelectionSlice {
            slice_id: "s1".to_string(),
            version_id: "v1".to_string(),
            region_id: "r_muted".to_string(),
            start_tick: 0,
            end_tick: 1_200,
            fade_in_override_ms: None,
            fade_out_override_ms: None,
            curve: FadeCurve::Linear,
        }],
        ..request_muted
    };
    assert!(matches!(
        plan_comp_merge(&request_oob),
        Err(CompMergeError::SelectionOutOfRegion { .. })
    ));
}

#[test]
fn test_error_messages_are_chinese() {
    let err = CompMergeError::EmptySelection;
    assert_eq!(err.to_string(), "精选合并请求未包含任何有效切片");
    let err_lock = CompMergeError::LockedTargetVersion("v1".to_string());
    assert!(err_lock.to_string().contains("锁定"));
}
