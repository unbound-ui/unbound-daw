use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn sample_clip(id: &str, start_tick: u64, end_tick: u64) -> ClipState {
    let mut tags = BTreeSet::new();
    tags.insert("vocal".to_string());
    let mut metadata = BTreeMap::new();
    metadata.insert("take".to_string(), "1".to_string());
    ClipState {
        clip_id: id.to_string(),
        name: format!("片段-{id}"),
        kind: ClipKind::Audio,
        start_tick,
        end_tick,
        source_asset_id: format!("asset-{id}"),
        source_offset_tick: 0,
        gain_db_millibels: 0,
        fade_in_tick: 10,
        fade_out_tick: 10,
        muted: false,
        locked: false,
        pitch_semitones_cents: 0,
        tags,
        metadata,
    }
}

fn sample_playlist(
    track_id: &str,
    playlist_id: &str,
    version: u32,
    active: bool,
) -> TrackPlaylistVersion {
    TrackPlaylistVersion::new(
        track_id.to_string(),
        playlist_id.to_string(),
        version,
        format!("版本-{version}"),
        active,
        None,
        1_700_000_000_000 + u64::from(version),
    )
}

#[test]
fn test_clip_validation_rules() {
    let ok = sample_clip("c1", 0, 480);
    assert!(ok.validate().is_ok());
    assert_eq!(ok.duration_tick(), 480);

    let mut bad_id = sample_clip("", 0, 480);
    assert!(matches!(
        bad_id.validate(),
        Err(PlaylistDiffError::EmptyIdentifier { field: "clip_id" })
    ));
    bad_id.clip_id = "c1".to_string();
    bad_id.source_asset_id = " ".to_string();
    assert!(matches!(
        bad_id.validate(),
        Err(PlaylistDiffError::EmptyIdentifier {
            field: "source_asset_id"
        })
    ));

    let bad_time = sample_clip("c2", 480, 480);
    assert!(matches!(
        bad_time.validate(),
        Err(PlaylistDiffError::InvalidTimeRange { .. })
    ));

    let mut bad_gain = sample_clip("c3", 0, 480);
    bad_gain.gain_db_millibels = 30_000;
    assert!(matches!(
        bad_gain.validate(),
        Err(PlaylistDiffError::InvalidGainMillibels { .. })
    ));

    let mut bad_pitch = sample_clip("c4", 0, 480);
    bad_pitch.pitch_semitones_cents = -3_000;
    assert!(matches!(
        bad_pitch.validate(),
        Err(PlaylistDiffError::InvalidPitchCents { .. })
    ));

    let mut bad_fade = sample_clip("c5", 0, 100);
    bad_fade.fade_in_tick = 60;
    bad_fade.fade_out_tick = 60;
    assert!(matches!(
        bad_fade.validate(),
        Err(PlaylistDiffError::InvalidFade { .. })
    ));
}

#[test]
fn test_playlist_overlaps_and_counts() {
    let mut pl = sample_playlist("trk-1", "pl-1", 1, true);
    assert!(pl.insert_clip(sample_clip("c1", 0, 200)).is_ok());
    let mut c2 = sample_clip("c2", 150, 350);
    c2.kind = ClipKind::Midi;
    assert!(pl.insert_clip(c2).is_ok());
    let mut c3 = sample_clip("c3", 400, 600);
    c3.kind = ClipKind::Automation;
    assert!(pl.insert_clip(c3).is_ok());
    let mut c4 = sample_clip("c4", 600, 800);
    c4.kind = ClipKind::TempoMarker;
    assert!(pl.insert_clip(c4).is_ok());

    assert_eq!(pl.total_duration_tick(), 800);
    assert_eq!(
        pl.overlapping_pairs(),
        vec![("c1".to_string(), "c2".to_string())]
    );
    let counts = pl.clip_count_by_kind();
    assert_eq!(counts.get(&ClipKind::Audio).copied(), Some(1));
    assert_eq!(counts.get(&ClipKind::Midi).copied(), Some(1));
    assert_eq!(counts.get(&ClipKind::Automation).copied(), Some(1));
    assert_eq!(counts.get(&ClipKind::TempoMarker).copied(), Some(1));

    let dup = pl.insert_clip(sample_clip("c1", 0, 100));
    assert!(matches!(
        dup,
        Err(PlaylistDiffError::DuplicateClipId { .. })
    ));

    assert_eq!(ClipKind::Audio.label_zh(), "音频");
    assert_eq!(ClipKind::Midi.label_zh(), "MIDI");
    assert_eq!(ClipKind::Automation.label_zh(), "自动化");
    assert_eq!(ClipKind::TempoMarker.label_zh(), "速度标记");
}

#[test]
fn test_diff_playlists_full_lifecycle() {
    let mut base = sample_playlist("trk-1", "pl-base", 1, true);
    assert!(base.insert_clip(sample_clip("keep", 0, 240)).is_ok());
    assert!(base.insert_clip(sample_clip("rem", 240, 480)).is_ok());
    assert!(base.insert_clip(sample_clip("mod", 480, 960)).is_ok());

    let mut target = sample_playlist("trk-1", "pl-target", 2, false);
    assert!(target.insert_clip(sample_clip("keep", 0, 240)).is_ok());
    assert!(target.insert_clip(sample_clip("add", 960, 1200)).is_ok());
    let mut mod_clip = sample_clip("mod", 520, 1020);
    mod_clip.name = "新名称".to_string();
    mod_clip.kind = ClipKind::Midi;
    mod_clip.source_asset_id = "asset-mod-v2".to_string();
    mod_clip.source_offset_tick = 40;
    mod_clip.gain_db_millibels = -1_500;
    mod_clip.fade_in_tick = 25;
    mod_clip.fade_out_tick = 30;
    mod_clip.muted = true;
    mod_clip.locked = true;
    mod_clip.pitch_semitones_cents = 100;
    mod_clip.tags.insert("edited".to_string());
    mod_clip
        .metadata
        .insert("take".to_string(), "2".to_string());
    mod_clip
        .metadata
        .insert("note".to_string(), "微调".to_string());
    assert!(target.insert_clip(mod_clip).is_ok());

    let report_res = diff_playlists(&base, &target, &DiffTolerance::strict());
    assert!(report_res.is_ok());
    let report = match report_res {
        Ok(r) => r,
        Err(_) => return,
    };

    assert!(!report.summary.is_identical);
    assert_eq!(report.summary.added_count, 1);
    assert_eq!(report.summary.removed_count, 1);
    assert_eq!(report.summary.modified_count, 1);
    assert_eq!(report.summary.unchanged_count, 1);
    assert_eq!(report.summary.timing_change_count, 1);
    assert_eq!(report.summary.gain_change_count, 1);
    assert_eq!(report.summary.source_change_count, 1);
    assert_eq!(report.summary.mute_toggle_count, 1);
    assert_eq!(report.summary.span_delta_tick, 240);

    assert!(report.added_ids().contains("add"));
    assert!(report.removed_ids().contains("rem"));
    assert!(report.modified_ids().contains("mod"));
    assert_eq!(report.entries_by_status(ClipDiffStatus::Unchanged).len(), 1);
    assert_eq!(report.filter_by_field(FieldChangeKind::Gain).len(), 1);
    assert_eq!(report.filter_by_field(FieldChangeKind::Metadata).len(), 1);

    let summary_text = report.format_chinese_summary();
    assert!(summary_text.contains("新增 1"));
    assert!(summary_text.contains("删除 1"));
    assert!(summary_text.contains("修改 1"));

    let window = diff_range_window(&report, 950, 1250);
    assert!(window.is_ok());
    assert_eq!(window.map(|v| v.len()).unwrap_or(0), 2);
    assert!(matches!(
        diff_range_window(&report, 500, 100),
        Err(PlaylistDiffError::InvalidWindowRange { .. })
    ));

    let reversed = reverse_diff_report(&report);
    assert_eq!(reversed.summary.added_count, 1);
    assert_eq!(reversed.summary.removed_count, 1);
    assert_eq!(reversed.summary.span_delta_tick, -240);
    assert!(reversed.added_ids().contains("rem"));
    assert!(reversed.removed_ids().contains("add"));
}

#[test]
fn test_diff_tolerance_and_ignore_flags() {
    let mut base = sample_playlist("trk-1", "pl-1", 1, true);
    assert!(base.insert_clip(sample_clip("c1", 100, 500)).is_ok());
    let mut muted_clip = sample_clip("c2", 600, 900);
    muted_clip.muted = true;
    assert!(base.insert_clip(muted_clip).is_ok());

    let mut target = sample_playlist("trk-1", "pl-2", 2, false);
    let mut moved = sample_clip("c1", 104, 503);
    moved.gain_db_millibels = 150;
    moved.fade_in_tick = 12;
    moved.fade_out_tick = 12;
    moved.pitch_semitones_cents = 5;
    moved.name = "忽略名称".to_string();
    moved.tags.insert("extra".to_string());
    moved
        .metadata
        .insert("transient".to_string(), "x".to_string());
    assert!(target.insert_clip(moved).is_ok());

    let mut tol = DiffTolerance::strict();
    tol.tick_tolerance = 5;
    tol.gain_tolerance_mb = 200;
    tol.fade_tolerance_tick = 3;
    tol.pitch_tolerance_cents = 10;
    tol.ignore_muted_clips = true;
    tol.ignore_name_changes = true;
    tol.ignore_tags = true;
    tol.ignore_metadata_keys.insert("transient".to_string());

    let report_res = diff_playlists(&base, &target, &tol);
    assert!(report_res.is_ok());
    let report = match report_res {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(report.summary.is_identical);

    tol.gain_tolerance_mb = -1;
    assert!(matches!(
        tol.validate(),
        Err(PlaylistDiffError::InvalidTolerance {
            field: "gain_tolerance_mb"
        })
    ));
    tol.gain_tolerance_mb = 0;
    tol.pitch_tolerance_cents = -1;
    assert!(matches!(
        tol.validate(),
        Err(PlaylistDiffError::InvalidTolerance {
            field: "pitch_tolerance_cents"
        })
    ));
}

#[test]
fn test_three_way_diff_and_merge_resolutions() {
    let mut ancestor = sample_playlist("trk-1", "anc", 1, false);
    assert!(ancestor.insert_clip(sample_clip("same", 0, 100)).is_ok());
    assert!(
        ancestor
            .insert_clip(sample_clip("base_mod", 100, 200))
            .is_ok()
    );
    assert!(
        ancestor
            .insert_clip(sample_clip("tgt_mod", 200, 300))
            .is_ok()
    );
    assert!(
        ancestor
            .insert_clip(sample_clip("conflict", 300, 400))
            .is_ok()
    );
    assert!(
        ancestor
            .insert_clip(sample_clip("del_both", 400, 500))
            .is_ok()
    );
    assert!(
        ancestor
            .insert_clip(sample_clip("mod_del", 500, 600))
            .is_ok()
    );
    assert!(
        ancestor
            .insert_clip(sample_clip("del_mod", 600, 700))
            .is_ok()
    );

    let mut base = sample_playlist("trk-1", "base", 2, true);
    assert!(base.insert_clip(sample_clip("same", 0, 100)).is_ok());
    let mut bm = sample_clip("base_mod", 100, 220);
    bm.gain_db_millibels = 500;
    assert!(base.insert_clip(bm).is_ok());
    assert!(base.insert_clip(sample_clip("tgt_mod", 200, 300)).is_ok());
    let mut cb = sample_clip("conflict", 300, 400);
    cb.gain_db_millibels = 1_000;
    assert!(base.insert_clip(cb).is_ok());
    let mut md = sample_clip("mod_del", 500, 600);
    md.gain_db_millibels = 300;
    assert!(base.insert_clip(md).is_ok());
    assert!(base.insert_clip(sample_clip("add_base", 700, 800)).is_ok());
    assert!(base.insert_clip(sample_clip("add_div", 800, 900)).is_ok());

    let mut target = sample_playlist("trk-1", "target", 3, false);
    assert!(target.insert_clip(sample_clip("same", 0, 100)).is_ok());
    assert!(
        target
            .insert_clip(sample_clip("base_mod", 100, 200))
            .is_ok()
    );
    let mut tm = sample_clip("tgt_mod", 200, 310);
    tm.gain_db_millibels = -500;
    assert!(target.insert_clip(tm).is_ok());
    let mut ct = sample_clip("conflict", 300, 400);
    ct.gain_db_millibels = -1_000;
    assert!(target.insert_clip(ct).is_ok());
    let mut dm = sample_clip("del_mod", 600, 700);
    dm.gain_db_millibels = -300;
    assert!(target.insert_clip(dm).is_ok());
    assert!(
        target
            .insert_clip(sample_clip("add_tgt", 900, 1000))
            .is_ok()
    );
    let mut ad = sample_clip("add_div", 800, 950);
    ad.gain_db_millibels = 200;
    assert!(target.insert_clip(ad).is_ok());

    let three_res = diff_three_way(&ancestor, &base, &target, &DiffTolerance::strict());
    assert!(three_res.is_ok());
    let three = match three_res {
        Ok(r) => r,
        Err(_) => return,
    };

    assert!(three.has_conflicts);
    assert_eq!(three.conflicts.len(), 4);
    assert!(three.deleted_clip_ids.contains("del_both"));
    assert!(three.auto_merged_clips.contains_key("base_mod"));
    assert!(three.auto_merged_clips.contains_key("tgt_mod"));
    assert!(three.auto_merged_clips.contains_key("add_base"));
    assert!(three.auto_merged_clips.contains_key("add_tgt"));

    let empty_res = BTreeMap::new();
    assert!(matches!(
        apply_merge_resolutions(
            &three,
            &empty_res,
            "merged".to_string(),
            4,
            "合并".to_string(),
            1_700_000_001_000,
        ),
        Err(PlaylistDiffError::MergeConflict { .. })
    ));

    let mut bad_sel = BTreeMap::new();
    bad_sel.insert("conflict".to_string(), MergeResolution::TakeBase);
    bad_sel.insert("mod_del".to_string(), MergeResolution::TakeTarget);
    bad_sel.insert("del_mod".to_string(), MergeResolution::TakeTarget);
    bad_sel.insert("add_div".to_string(), MergeResolution::TakeBase);
    assert!(matches!(
        apply_merge_resolutions(
            &three,
            &bad_sel,
            "merged".to_string(),
            4,
            "合并".to_string(),
            1_700_000_001_000,
        ),
        Err(PlaylistDiffError::InvalidMergeSelection { .. })
    ));

    let mut good_sel = BTreeMap::new();
    good_sel.insert("conflict".to_string(), MergeResolution::TakeAncestor);
    good_sel.insert("mod_del".to_string(), MergeResolution::TakeBase);
    good_sel.insert("del_mod".to_string(), MergeResolution::TakeTarget);
    good_sel.insert("add_div".to_string(), MergeResolution::DropClip);
    let merged_res = apply_merge_resolutions(
        &three,
        &good_sel,
        "merged".to_string(),
        4,
        "合并版本".to_string(),
        1_700_000_001_000,
    );
    assert!(merged_res.is_ok());
    let merged = match merged_res {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(merged.clips.contains_key("conflict"));
    assert!(merged.clips.contains_key("mod_del"));
    assert!(merged.clips.contains_key("del_mod"));
    assert!(!merged.clips.contains_key("add_div"));
    assert!(!merged.clips.contains_key("del_both"));
}

#[test]
fn test_registry_and_error_display_chinese() {
    let mut reg = TrackPlaylistRegistry::new();
    let mut v1 = sample_playlist("trk-a", "v1", 1, true);
    assert!(v1.insert_clip(sample_clip("c1", 0, 200)).is_ok());
    let mut v2 = sample_playlist("trk-a", "v2", 2, true);
    assert!(v2.insert_clip(sample_clip("c1", 0, 240)).is_ok());
    let other_trk = sample_playlist("trk-b", "vb1", 1, true);

    assert!(reg.register_version(v1.clone()).is_ok());
    assert!(matches!(
        reg.register_version(v1),
        Err(PlaylistDiffError::DuplicatePlaylistId { .. })
    ));
    assert!(reg.register_version(v2).is_ok());
    assert!(reg.register_version(other_trk).is_ok());

    let active = reg.active_version("trk-a");
    assert!(active.is_ok());
    assert_eq!(
        active.ok().flatten().map(|v| v.playlist_id.as_str()),
        Some("v2")
    );

    let all_diffs = reg.diff_all_against_active("trk-a", &DiffTolerance::strict());
    assert!(all_diffs.is_ok());
    assert_eq!(all_diffs.map(|m| m.len()).unwrap_or(0), 1);

    let pairwise = reg.diff_versions("trk-a", "v1", "v2", &DiffTolerance::strict());
    assert!(pairwise.is_ok());

    let three_way = reg.diff_three_way("trk-a", "v1", "v1", "v2", &DiffTolerance::strict());
    assert!(three_way.is_ok());

    let mismatch = reg.diff_versions("trk-a", "v1", "vb1", &DiffTolerance::strict());
    assert!(matches!(
        mismatch,
        Err(PlaylistDiffError::PlaylistNotFound { .. })
    ));

    let cross_track = diff_playlists(
        match reg.get_version("trk-a", "v1") {
            Ok(v) => v,
            Err(_) => return,
        },
        match reg.get_version("trk-b", "vb1") {
            Ok(v) => v,
            Err(_) => return,
        },
        &DiffTolerance::strict(),
    );
    assert!(matches!(
        cross_track,
        Err(PlaylistDiffError::TrackMismatch { .. })
    ));

    let missing_track = reg.active_version("trk-missing");
    assert!(matches!(
        missing_track,
        Err(PlaylistDiffError::TrackNotFound { .. })
    ));

    let err_msg = PlaylistDiffError::TrackMismatch {
        base_track_id: "a".to_string(),
        target_track_id: "b".to_string(),
    }
    .to_string();
    assert!(err_msg.contains("轨道不一致"));

    assert_eq!(ClipDiffStatus::Added.label_zh(), "新增");
    assert_eq!(ClipDiffStatus::Removed.label_zh(), "删除");
    assert_eq!(ClipDiffStatus::Modified.label_zh(), "修改");
    assert_eq!(ClipDiffStatus::Unchanged.label_zh(), "未变更");
    assert_eq!(MergeConflictKind::ModifyVsModify.label_zh(), "双方同时修改");
    assert_eq!(
        MergeConflictKind::ModifyVsDelete.label_zh(),
        "源侧修改而目标侧删除"
    );
    assert_eq!(
        MergeConflictKind::DeleteVsModify.label_zh(),
        "源侧删除而目标侧修改"
    );
    assert_eq!(
        MergeConflictKind::AddVsAddDivergent.label_zh(),
        "双方新增内容不一致"
    );
    assert_eq!(FieldChangeKind::Timing.label_zh(), "时间范围");
    assert_eq!(FieldChangeKind::SourceAsset.label_zh(), "源素材");
    assert_eq!(FieldChangeKind::SourceOffset.label_zh(), "源偏移");
    assert_eq!(FieldChangeKind::Gain.label_zh(), "增益");
    assert_eq!(FieldChangeKind::FadeIn.label_zh(), "淡入");
    assert_eq!(FieldChangeKind::FadeOut.label_zh(), "淡出");
    assert_eq!(FieldChangeKind::Muted.label_zh(), "静音");
    assert_eq!(FieldChangeKind::Locked.label_zh(), "锁定");
    assert_eq!(FieldChangeKind::Pitch.label_zh(), "音高");
    assert_eq!(FieldChangeKind::Tags.label_zh(), "标签");
    assert_eq!(FieldChangeKind::Metadata.label_zh(), "元数据");
    assert_eq!(FieldChangeKind::Name.label_zh(), "名称");
    assert_eq!(FieldChangeKind::ClipKind.label_zh(), "类型");
}
